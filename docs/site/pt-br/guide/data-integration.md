---
title: Integração de dados
description: Modelo de dados, períodos, paginação assíncrona com DataLoader, push_tick, assinaturas em tempo real, troca de símbolo e período, e armadilhas comuns.
---

# Integração de dados

Todos os dados de mercado são fornecidos pelo host. O KLineGP armazena, valida, agrega e desenha barras e ticks, mas não inclui feed de dados de mercado nem cliente de rede. O `DataLoader` pode implementar opcionalmente `subscribe` para atualizações em tempo real; a visualização então gerencia a sessão de assinatura e aplica os ticks e barras completas recebidos. Esta página cobre o modelo de dados (`Bar`, `Tick`, `Series`, `Period`), o carregamento assíncrono de histórico por `DataLoader`, o `push_tick` e as assinaturas em tempo real, a troca de símbolo e período e as armadilhas que mais bloqueiam as integrações do host. Para montar a própria visualização, comece por [Incorporação](embedding.md).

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

    // Optional: the default returns None, meaning real-time subscription is unsupported.
    fn subscribe(
        &self,
        req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        None
    }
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

## Assinaturas em tempo real

`DataLoader::subscribe` é um contrato opcional em tempo real. Sua implementação padrão retorna `None`, então carregadores existentes que só implementam `load` continuam compilando e se comportando como antes. Um carregador que deseja enviar atualizações ao vivo implementa `subscribe`; a visualização o chama com o símbolo e o período atuais quando precisa de uma assinatura.

| Tipo | Papel |
|---|---|
| `SubscribeRequest` | Parâmetros de assinatura `{ symbol, period }` para o símbolo e o período exibidos no momento. |
| `RealtimeSink` | Emissor seguro para threads criado pela visualização. O carregador chama `send(update)` da sua thread de feed; `send` não bloqueia a interface e retorna `Err(RealtimeSinkClosed)` quando a assinatura foi interrompida ou substituída. |
| `RealtimeUpdate` | Uma atualização: `Tick(Tick)` para um tick alinhado ao intervalo, ou `Bar(RealtimeBar)` para uma barra completa. |
| `RealtimeBar` | `{ bar: Bar, turnover: Option<f64> }`. Com `Some`, o volume financeiro é escrito para a barra em formação (criando a coluna se necessário); com `None`, a posição atual do volume financeiro fica inalterada. |
| `RealtimeSubscription` | Handle retornado quando o future de assinatura conclui. `unsubscribe(&self)` interrompe o feed, é idempotente, pode ser chamado de qualquer thread e não deve bloquear em E/S de rede. |
| `RealtimeSubscribeFuture` | Future boxeado retornado por `subscribe`; resolve para `Result<Box<dyn RealtimeSubscription>, LoadError>`. |

`RealtimeStatus` é um enum `#[non_exhaustive]` com cinco estados: `Idle` (sem sessão de assinatura), `Unsupported` (`subscribe` do carregador retornou `None`), `Subscribing` (o future de assinatura está pendente), `Subscribed` (as atualizações fluem pelo sink) e `Error { message, retryable }` (a assinatura falhou ou o canal de atualizações fechou).

### Controle manual e ciclo de vida automático

`realtime_status()` retorna o `RealtimeStatus` atual. `restart_realtime(cx)` desmonta qualquer sessão atual e inicia uma nova assinatura para o símbolo e o período atuais; retorna `true` quando o carregador aceitou a solicitação. Sem carregador ou com a série vazia, termina em `Idle` e retorna `false`; quando o carregador não implementa `subscribe`, passa a `Unsupported` e retorna `false`. `stop_realtime(cx)` interrompe a sessão, libera seus recursos e retorna se algo foi realmente interrompido.

A visualização também gerencia assinaturas automaticamente:

- Um carregamento Latest bem-sucedido inicia uma assinatura para os novos dados quando a série não está vazia e o carregador implementa `subscribe`. `load_latest`, `switch_symbol`, `switch_period`, `set_data`, `set_loader`, um `retry_load` Latest e descartar a visualização desmontam primeiro a sessão anterior. `load_older` e uma nova tentativa Older deixam a assinatura atual intacta.
- Uma assinatura com falha ou sem suporte nunca altera `LoadStatus` nem os dados de `Series`. Um erro de assinatura ou um canal de atualizações fechado passa a `Error { message, retryable }`; chame `restart_realtime(cx)` para assinar novamente.
- Após desmontar ou substituir, sinks antigos falham com `RealtimeSinkClosed` e não podem contaminar a nova sessão. Um future de assinatura que conclui depois que sua sessão foi substituída é cancelado imediatamente e não sobrescreve o status atual.
- `Unsupported` não é repetido automaticamente; chame `restart_realtime(cx)` depois de instalar um carregador que suporte `subscribe`.

### Aplicação de atualizações e semântica das barras

A visualização drena as atualizações enfileiradas em lotes no executor da interface. Dentro de um lote, as atualizações são aplicadas na ordem de chegada via `Series::apply_tick` ou `Series::apply_bar`; apenas atualizações válidas e não descartadas marcam a visualização como suja e incrementam o contador de atualizações em tempo real pendentes. Um lote termina com uma única emissão de eventos e no máximo uma notificação de redesenho; atualizações inválidas, obsoletas ou descartadas não mudam nada e não causam pânico. O sink nunca bloqueia a interface: os envios são enfileirados sem esperar um quadro, o host controla a taxa de envio e um envio bem-sucedido não é descartado silenciosamente.

`push_bar(&mut self, bar: Bar, turnover: Option<f64>) -> Result<BarOutcome, SeriesError>` encaminha para `Series::apply_bar` e, como `push_tick`, não notifica a visualização; o host agenda o próximo redesenho. Semântica de `Series::apply_bar`:

- Com uma barra em formação: uma barra com o mesmo `ts` substitui totalmente a barra em formação (`UpdatedForming`, sem mescla `max`/`min`); uma barra com `ts` posterior fecha a antiga barra em formação sem alterações e inicia uma nova (`RolledForming`); uma barra com `ts` anterior é descartada com `StaleLowerTs { bar_ts, forming_ts }`.
- Sem barra em formação: uma barra cujo `ts` não é posterior à última barra fechada é descartada com `AlreadyClosed { bar_ts, last_closed_ts }`; caso contrário, inicia a primeira barra em formação (`StartedForming`).
- `BarOutcome` é `UpdatedForming`, `RolledForming`, `StartedForming` ou `Dropped(BarDropReason)`. A barra e o `turnover` explícito são validados antes da mutação; uma barra descartada ou inválida deixa a série e sua `revision` inalteradas.
- A coluna lateral de volume financeiro acompanha a barra em formação: o primeiro valor `Some` cria a coluna para as barras históricas (posições desconhecidas são `NaN`) e avança `epoch`; valores `Some` posteriores sobrescrevem a posição de formação atual, `None` mantém o valor existente e uma nova barra em formação acrescenta uma posição desconhecida. Barras fechadas nunca são reescritas.

Uma implementação mínima de `subscribe` sem nenhum runtime assíncrono:

```rust
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use klinegp_core::loader::{
    BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse, RealtimeSink,
    RealtimeSubscribeFuture, RealtimeSubscription, RealtimeUpdate, SubscribeRequest,
};
use klinegp_core::{Bar, RealtimeBar};

struct DemoLoader;

struct DemoSubscription {
    stop: Arc<AtomicBool>,
}

impl RealtimeSubscription for DemoSubscription {
    fn unsubscribe(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl DataLoader for DemoLoader {
    fn load(&self, _req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // A non-empty Latest page lets the view start the subscription automatically.
        let bars = vec![Bar {
            ts: 1_704_067_200_000,
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: 10.0,
        }];
        Box::pin(async move { Ok(LoadResponse::new(bars, false)) })
    }

    fn subscribe(
        &self,
        _req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        std::thread::spawn(move || {
            let mut ts = 1_704_067_260_000_i64;
            while !thread_stop.load(Ordering::SeqCst) {
                let update = RealtimeUpdate::Bar(RealtimeBar {
                    bar: Bar {
                        ts,
                        open: 100.0,
                        high: 101.0,
                        low: 99.0,
                        close: 100.5,
                        volume: 10.0,
                    },
                    turnover: Some(1_000.0),
                });
                if sink.send(update).is_err() {
                    break; // Unsubscribed or replaced: the sink is closed.
                }
                ts += 60_000;
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let subscription: Box<dyn RealtimeSubscription> = Box::new(DemoSubscription { stop });
        Some(Box::pin(async move { Ok(subscription) }))
    }
}
```

Com este carregador instalado, `view.set_loader(Arc::new(DemoLoader)); view.load_latest(cx);` carrega a primeira página e inicia a assinatura automaticamente quando a resposta Latest tem sucesso com uma série não vazia. A thread de feed envia atualizações pelo sink até `unsubscribe` ativar a marca de parada ou `send` retornar `RealtimeSinkClosed`.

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
- **Fuso horário.** `Bar.ts` e `Tick.ts` são sempre milissegundos UTC; os fusos afetam apenas o texto exibido e `TimeLabelContext.timezone`. Defina um `ChartTimeZone` no nível do gráfico (deslocamento fixo, resolvedor do host ou IANA com a feature `iana-timezone`) e ative `show_timezone_suffix` em `DisplayOptions` para sufixos do tooltip. Rótulos e tooltips são resolvidos por timestamp, então as transições de horário de verão e a hora repetida no fim do horário de verão aparecem por barra; não há alinhamento das barras à hora local nem tratamento de sessões de negociação.
- **Páginas mais antigas são filtradas por tempo.** Uma resposta Older só contribui com barras estritamente mais antigas que a barra mais antiga atual. Se nada mais antigo retornar, `has_more_older` fica falso e nenhuma barra é prefixada.
- **Sem feed, sem cliente de rede, sem temporizadores.** A biblioteca nunca abre sockets, não faz polling nem reassina por conta própria. O host é dono da conectividade, das novas tentativas na camada de transporte (exponha-as como `LoadError { retryable: true }` para usar a nova tentativa integrada do banner) e da implementação real de `subscribe`; a visualização só gerencia a sessão de assinatura quando `DataLoader::subscribe` está implementado.

## Relacionado

- [Incorporação](embedding.md) — montagem da visualização e ciclo de vida de atualização do host.
- [Indicadores](indicators.md) — como as instâncias de indicador são reconstruídas quando os dados da série mudam.
- [Referência da API View](api-view.md) — assinaturas agrupadas para os métodos de dados e carregamento.
