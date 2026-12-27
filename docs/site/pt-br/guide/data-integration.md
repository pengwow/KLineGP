---
title: Integração de dados
description: Modelo de dados, períodos, paginação assíncrona com DataLoader, push_tick, troca de símbolo e período, e armadilhas comuns.
---

# Integração de dados

Todos os dados de mercado são fornecidos pelo host. O KLineGP armazena, valida, agrega e desenha barras e ticks, mas não inclui feed de dados de mercado, cliente de rede nem ciclo de vida de assinatura em tempo real. Esta página cobre o modelo de dados (`Bar`, `Tick`, `Series`, `Period`), o carregamento assíncrono de histórico por `DataLoader`, o `push_tick` em tempo real, a troca de símbolo e período e as armadilhas que mais bloqueiam as integrações do host. Para montar a própria visualização, comece por [Incorporação](embedding.md).

## Modelo de dados

### Bar

Uma `Bar` é uma vela OHLCV em unidades numéricas brutas; seu layout de memória é fixo em 48 bytes.

| Campo | Tipo | Unidade e regra |
|---|---|---|
| `ts` | `i64` | Horário de início da barra em milissegundos UTC. O aumento estrito é verificado por `Series`, não por `Bar` isoladamente. |
| `open` | `f64` | Preço de abertura em unidades de preço brutas. |
| `high` | `f64` | Preço máximo em unidades de preço brutas. |
| `low` | `f64` | Preço mínimo em unidades de preço brutas. |
| `close` | `f64` | Preço de fechamento em unidades de preço brutas. |
| `volume` | `f64` | Volume em unidades de volume brutas; deve ser não negativo. |

`Bar::validate` (também executado sempre que uma barra entra em `Series`) impõe:

- todo campo de ponto flutuante (`open`, `high`, `low`, `close`, `volume`) deve ser finito;
- `volume >= 0`;
- `high >= max(open, close)` e `low <= min(open, close)`.

Os preços não precisam ser positivos. `ts` deve crescer estritamente dentro de uma série; essa regra pertence a `Series`, então uma barra isolada ainda pode ser construída antes de suas vizinhas serem conhecidas.

### Tick

Um `Tick` é um incremento de mercado que o feed upstream já alinhou a um intervalo de barra.

| Campo | Tipo | Unidade e regra |
|---|---|---|
| `ts` | `i64` | Horário de início do intervalo da barra em milissegundos UTC, alinhado upstream. |
| `price` | `f64` | Preço negociado em unidades de preço brutas; deve ser finito. |
| `volume_delta` | `f64` | Incremento de volume deste tick; deve ser finito e não negativo. |

`Tick::validate` rejeita preços não finitos, incrementos de volume não finitos e incrementos negativos. A biblioteca nunca arredonda o horário de um tick para o limite de período; veja as armadilhas no fim desta página.

### Series

`Series` é o contêiner do qual a visualização desenha: um vetor de barras fechadas estritamente crescente no tempo mais no máximo uma barra em formação (a mais recente, ainda aberta).

- Construção: `Series::new(symbol, period)` cria uma série vazia (`revision = 0`, `epoch = 0`); `Series::from_closed(symbol, period, bars)` constrói a partir de barras fechadas; `Series::from_closed_with_turnover(symbol, period, bars, turnover)` também anexa a coluna de volume financeiro alinhada. Ambos os construtores são atômicos: qualquer barra ou valor de volume financeiro inválido faz a chamada inteira falhar e nenhuma série parcial é retornada.
- Leitura: `len()` conta barras fechadas mais a barra em formação, `len_closed()` conta apenas as fechadas, `is_empty()` é verdadeiro quando nenhuma das duas existe; `get(index)` indexa primeiro as barras fechadas e depois a barra em formação, `last()` prefere a barra em formação, `closed()` retorna a fatia das fechadas e `forming()` retorna a barra em formação opcional.
- Coluna lateral de volume financeiro: uma coluna opcional por barra alinhada a cada barra (fechadas + em formação). Posições desconhecidas são armazenadas como `NaN`; valores conhecidos são lidos com `turnover_at(index)`, que retorna `None` para índices fora do intervalo, coluna ausente ou posição desconhecida. `set_turnover(Option<Vec<f64>>)` define ou limpa a coluna; os valores fornecidos devem ser finitos e não negativos, e o comprimento deve coincidir com a contagem de barras.
- Versionamento: `revision()` aumenta a cada mutação efetiva (anexar, atualizar tick, prefixar, alterar volume financeiro). `epoch()` é a origem histórica: aumenta quando histórico mais antigo é prefixado ou quando a coluna de volume financeiro muda (incluindo a primeira chamada `append_closed_with_turnover` que estabelece a coluna lateral), o que indica aos indicadores que reconstruam do zero. Anexar apenas barras mais recentes nunca altera `epoch()`, a menos que esse anexo seja a primeira chamada `append_closed_with_turnover` que estabelece a coluna lateral.
- O período é metadado: `Series` guarda `Period` apenas para semântica de exibição e requisição; não agrega ticks em intervalos.

## Períodos

`Period` é um enum `#[non_exhaustive]`. Além dos originais `Min1`, `Min5`, `Min15`, `Min30`, `Hour1`, `Hour4`, `Day1`, `Week1` e `Month1`, ele define `Second1`, `Second5`, `Second15`, `Second30`, `Year1` e `Custom(PeriodSpec)`. Todos os horários da biblioteca estão em milissegundos UTC. `Period` é apenas metadado para a semântica de requisição e exibição: `Series` não alinha ticks aos limites do período nem agrega ticks em barras; o host fornece barras já agrupadas para o período solicitado.

`PeriodSpec { unit: PeriodUnit, span: u32 }` combina um intervalo com `PeriodUnit::{Second, Minute, Hour, Day, Week, Month, Year}`. Por exemplo, `Period::Custom(PeriodSpec { unit: PeriodUnit::Minute, span: 2 }).label()` retorna `2m`, enquanto `Period::Custom(PeriodSpec { unit: PeriodUnit::Second, span: 5 })` formata rótulos de hora UTC como `HH:mm:ss`.

| Variantes | Exemplos de `label()` | `nominal_ms()` |
|---|---|---|
| `Min1`..`Day1` | `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d` | `Some(...)` com duração fixa em milissegundos |
| `Week1`, `Month1`, `Year1` | `1w`, `1M`, `1Y` | `None`; depende do calendário |
| `Second1`, `Second5`, `Second15`, `Second30` | `1s`, `5s`, `15s`, `30s` | `Some(1000)`..`Some(30000)` |
| `Custom(PeriodSpec)` | `{span}` mais o sufixo da unidade (`s`, `m`, `h`, `d`, `w`, `M`, `Y`) | `Some(...)` apenas para Second/Minute/Hour/Day com span diferente de zero e sem overflow; `None` para Week/Month/Year, span 0 ou overflow |

`nominal_ms()` retorna `None` para `Week1` / `Month1` / `Year1` e para unidades personalizadas `Week` / `Month` / `Year`, span 0 e overflow. `is_intraday()` é verdadeiro para todas as variantes de segundos, minutos e horas e para intervalos personalizados cuja unidade seja Second, Minute ou Hour com `span >= 1`. `label()` retorna o rótulo curto da tabela, como `15s`, `1Y` ou `2m`. Períodos personalizados são serializados no formato externo com tag padrão `{"Custom":{"unit":"Minute","span":2}}`; valores JSON existentes como `"Min1"` continuam legíveis.

## Carregamento de histórico

### O trait DataLoader

```rust
pub trait DataLoader: Send + Sync {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>;
}
```

`BoxFuture<T>` é `Pin<Box<dyn Future<Output = T> + Send + 'static>>`. A biblioteca não depende de nenhum runtime assíncrono: o host pode implementar `load` com um pool de threads, um temporizador de executor ou um fake síncrono que retorna um future já pronto.

`LoadRequest` descreve uma página:

| Campo | Tipo | Significado |
|---|---|---|
| `symbol` | `SymbolId` | Símbolo a carregar. |
| `period` | `Period` | Período de barra a carregar. |
| `before_ts` | `Option<i64>` | Solicitar apenas barras estritamente anteriores a este horário em milissegundos UTC; `None` pede a página mais recente. |
| `limit` | `usize` | Número máximo de barras nesta página. |

`LoadResponse` devolve a página:

| Campo | Tipo | Significado |
|---|---|---|
| `bars` | `Vec<Bar>` | Uma página de barras fechadas, estritamente crescentes no tempo. |
| `turnover` | `Option<Vec<f64>>` | Coluna opcional de volume financeiro, do mesmo comprimento que `bars`, cada valor finito e não negativo; `None` significa que esta página não traz coluna. |
| `has_more_older` | `bool` | Se existe histórico mais antigo para continuar paginando. |

`LoadError { message, retryable }` distingue falhas de transporte repetíveis de falhas permanentes (por exemplo, um símbolo desconhecido). `LoadResponse::new(bars, has_more_older)` é um atalho para uma resposta sem volume financeiro.

### Geração, tickets, status e resultados de aplicação

- `LoadKind` é `Latest` (a página mais recente substitui toda a série) ou `Older` (uma página mais antiga é prefixada ao início da série).
- Um `RequestTicket { generation, kind, request }` é emitido para cada requisição. A resposta deve ser devolvida com o mesmo ticket.
- `LoadStatus` é `Idle` (nenhuma requisição feita ainda), `Loading`, `Loaded` ou `Error { message, retryable }`; `is_loading()` e `error()` são acessores de conveniência.
- `LoadApply` é o resultado de aplicar uma resposta: `Stale` (geração incompatível: a resposta inteira é descartada e nada muda), `Ignored` (geração compatível mas nenhuma requisição em andamento correspondente, por exemplo uma resposta duplicada ou forjada: sem efeitos colaterais), `Replaced { has_more_older }`, `Prepended { count, has_more_older }` ou `Failed { retryable }`.
- Semântica de geração: `load_latest`, `switch_symbol`, `switch_period` e uma nova tentativa Latest avançam cada um a geração. Uma nova tentativa Older mantém a geração quando consegue repetir a mesma página antiga. Qualquer resposta cujo ticket de geração não corresponda mais é descartada como `Stale`, então uma página atrasada de um símbolo ou período anterior nunca pode reaparecer no gráfico. Uma resposta com geração compatível mas sem requisição em andamento é ignorada sem efeitos colaterais.

O host nunca deve chamar `DataLoader::load` por conta própria e empurrar as barras para `Series`. Deixe a visualização conduzir a requisição e devolva o resultado por `apply_load_result`, o único lugar que respeita os tickets e atualiza juntos série, indicadores, status e viewport. Ao aplicar uma resposta Latest, `Series` é reconstruída a partir da página (com `turnover` quando fornecido); barras inválidas fazem o carregamento falhar como um `Error` repetível e deixam a série existente intacta. Ao aplicar uma resposta Older, apenas barras estritamente mais antigas que a barra mais antiga atual são mantidas e prefixadas; prefixar `count` barras desloca o viewport em `count` para a direita para que o conteúdo visível permaneça no lugar.

### Paginação, nova tentativa e métodos da visualização

- `DEFAULT_LOAD_LIMIT = 500` barras por página. `ChartConfig::load_page_size` sobrescreve isso; `0` volta ao padrão.
- `AUTO_LOAD_OLDER_EDGE_BARS = 1.0`: quando a borda direita do viewport chega a menos de uma barra da posição de rolagem mais à esquerda permitida, a visualização solicita automaticamente uma página mais antiga, desde que o status seja `Loaded`, `has_more_older` seja verdadeiro, não haja requisição antiga em andamento e o acompanhamento automático esteja desligado. A solicitação automática é rearmada assim que o viewport sai novamente da borda esquerda.
- Métodos da visualização: `set_loader(Arc<dyn DataLoader>)` instala o carregador; `load_latest(cx)` solicita a página mais recente; `load_older(cx)` solicita uma página mais antiga; `retry_load(cx)` repete a última falha repetível; `switch_symbol(symbol, cx)` e `switch_period(period, cx)` trocam a sessão; `has_more_older()`, `load_status()`, `loader_generation()`, `is_loading_latest()` e `is_loading_older()` relatam o estado do controlador.
- `load_latest` retorna `false` quando nenhum carregador está instalado. `load_older` retorna `true` apenas quando o status é `Loaded`, `has_more_older` é verdadeiro, a série não está vazia e nenhuma requisição antiga está em andamento. `retry_load` retorna `false` quando nenhum carregador está instalado ou o erro atual não é repetível.
- Enquanto uma requisição Latest está em andamento, o gráfico desenha um banner de carregamento. Uma falha repetível desenha um banner de nova tentativa; `load_retry_rect()` e `load_banner_layout()` expõem sua geometria (a área de acerto da nova tentativa não é `None`). Clicar no banner chama `retry_load`.

### Exemplo mínimo de carregador

```rust
use std::sync::Arc;
use klinegp_core::Bar;
use klinegp_core::loader::{BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse};

struct StaticLoader {
    bars: Vec<Bar>,
}

impl DataLoader for StaticLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // Move the request parameters and data into the `'static` future first;
        // a real implementation queries the feed by symbol/period/before_ts.
        let mut bars = self.bars.clone();
        let limit = req.limit;
        let has_more_older = req.before_ts.is_some();
        Box::pin(async move {
            bars.truncate(limit);
            Ok(LoadResponse::new(bars, has_more_older))
        })
    }
}

// Inside a host update closure once the view exists:
view.set_loader(Arc::new(StaticLoader { bars }));
view.load_latest(cx);
```

A visualização dispara a requisição, mantém o ticket e aplica a resposta quando o future é resolvido. Se o host depois trocar de símbolo ou período enquanto esta requisição ainda está em andamento, a resposta chega com uma geração obsoleta e é descartada como `Stale`.

## Ticks em tempo real

`push_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError>` encaminha para `Series::apply_tick`:

| `TickOutcome` | Significado |
|---|---|
| `UpdatedForming` | Mesmo intervalo da barra em formação atual: `high = max`, `low = min`, `close = price`, `volume += volume_delta`; `open` e `ts` permanecem inalterados. |
| `RolledForming` | O tick é mais tarde que a barra em formação atual: a barra em formação antiga fecha e passa para o vetor de fechadas, e o tick inicia uma nova barra em formação com `open = high = low = close = price`. |
| `StartedForming` | Não havia barra em formação e o tick é mais tarde que a última barra fechada (ou não há barras fechadas): o tick cria a primeira barra em formação. |
| `Dropped(DropReason)` | O tick é descartado e a série não muda. |

`DropReason` explica um descarte:

- `StaleLowerTs { tick_ts, forming_ts }`: o horário do tick é anterior ao horário de início do intervalo em formação atual.
- `AlreadyClosed { tick_ts, last_closed_ts }`: não há barra em formação e o horário do tick não é mais tarde que o horário de início da última barra fechada.

Duas regras importam para o host:

1. **`push_tick` não redesenha.** Um tick válido apenas marca a visualização como suja e incrementa o contador de atualizações em tempo real pendentes; não chama `cx.notify()`. O host dispara o redesenho sozinho, normalmente chamando `cx.notify()` em sua própria entidade logo após empurrar ticks no mesmo callback de atualização ou temporizador. O próximo prepaint consome a marca de suja, sincroniza indicadores de forma incremental e reconstrói a cena apenas quando necessário. `is_realtime_dirty()` expõe a marca.
2. **Ticks descartados e inválidos não mudam nada.** Um tick descartado deixa `revision` e todos os dados de barras intactos. Um tick com preço não finito, ou com `volume_delta` não finito ou negativo, retorna `Err(SeriesError::InvalidTick)` e também deixa a série intacta.

```rust
use klinegp_core::{Tick, TickOutcome};

// `ts` must already be aligned to the start of the bar bucket by the feed adapter.
let tick = Tick {
    ts: 1_704_067_260_000,
    price: 101.25,
    volume_delta: 12.0,
};
match view.push_tick(tick) {
    Ok(TickOutcome::UpdatedForming) => { /* same bucket: forming bar merged */ }
    Ok(TickOutcome::RolledForming) => { /* previous forming bar closed, new one started */ }
    Ok(TickOutcome::StartedForming) => { /* first forming bar created */ }
    Ok(TickOutcome::Dropped(reason)) => { /* stale or already-closed tick; state unchanged */ }
    Err(error) => { /* invalid tick; series unchanged */ }
}

// push_tick never notifies the view. The host schedules the repaint itself:
cx.notify();
```

## Troca de símbolo e período

`switch_symbol(symbol, cx)` e `switch_period(period, cx)` exigem um carregador instalado com `set_loader`; sem ele retornam `false` e deixam a visualização inalterada. Quando têm sucesso, a visualização:

- avança a geração para que qualquer resposta em andamento seja descartada (sem reaparecimento de dados antigos);
- substitui a série imediatamente por uma `Series::new(symbol, period)` vazia — as barras antigas somem, não existe modo de «manter dados obsoletos até a nova página chegar»;
- reconstrói todos os indicadores contra a série vazia;
- redefine o viewport para o acompanhamento automático na borda direita, limpa o cursor em cruz e o estado transitório de interação e fecha qualquer diálogo de parâmetros aberto;
- inicia a requisição Latest para o novo símbolo ou período.

Nenhuma API adicional é exposta para seletores de símbolos ricos; o host decide de onde vêm símbolos e períodos e chama esses dois métodos.

## Limites e armadilhas comuns

- **Ticks não estão alinhados a intervalos.** `Series` nunca arredonda o horário de um tick para o limite de período. Alinhe `ts` ao início do intervalo upstream; caso contrário, um tick alguns segundos após o início de uma barra de um minuto abrirá um segundo intervalo.
- **Respostas obsoletas ou fora de ordem.** Respeite `generation` e `RequestTicket`; não contorne `apply_load_result` e não escreva resultados diretamente em `Series`. Respostas atrasadas após uma troca são `Stale` por design. Respostas duplicadas ou forjadas sem requisição em andamento são `Ignored` sem efeitos colaterais.
- **Começar de uma série vazia.** Use `Series::new` com `set_data(series, cx)`, ou comece vazia e chame `load_latest`. `set_data` redefine o controlador de carregamento para `Idle` mantendo a geração monotônica, então uma resposta antiga em andamento nunca pode ser aplicada aos dados novos.
- **Números não finitos e volume negativo são rejeitados.** NaN ou infinito no OHLCV, volume negativo, incrementos de tick negativos e horários não crescentes são rejeitados em vez de reparados. Valide os dados do host antes de entregá-los à biblioteca; páginas Latest inválidas aparecem como um `Error` repetível.
- **Fuso horário.** Apenas deslocamentos UTC fixos são suportados para exibição (`DisplayOptions`); não há zonas IANA nem transições de horário de verão.
- **Páginas mais antigas são filtradas por tempo.** Uma resposta Older só contribui com barras estritamente mais antigas que a barra mais antiga atual. Se nada mais antigo retornar, `has_more_older` fica falso e nenhuma barra é prefixada.
- **Sem feed, sem ciclo de vida de assinatura, sem temporizadores.** A biblioteca nunca abre sockets, não faz polling nem reassina. O host é dono da conectividade, das novas tentativas na camada de transporte (exponha-as como `LoadError { retryable: true }` para usar a nova tentativa integrada do banner) e da distribuição de ticks.

## Relacionado

- [Incorporação](embedding.md) — montagem da visualização e ciclo de vida de atualização do host.
- [Indicadores](indicators.md) — como as instâncias de indicador são reconstruídas quando os dados da série mudam.
- [Referência da API View](api-view.md) — assinaturas agrupadas para os métodos de dados e carregamento.
