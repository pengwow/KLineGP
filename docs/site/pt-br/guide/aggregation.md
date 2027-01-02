---
title: Agregação de ticks
description: "Agregue ticks de negociação em barras OHLCV de múltiplos períodos com o klinegp-agg: buckets fixos e de calendário, fusos horários, issues, seed, volume financeiro e instantâneos."
---

# Agregação de ticks

`klinegp-agg` é um crate opcional e independente que transforma negociações individuais `TradeTick` em valores `Bar` OHLCV para um ou mais `Period`s configurados. Ele é separado dos crates de gráfico: não renderiza nada, não abre conexão de rede e não grava nada em `Series`; o host decide como usar sua saída.

## Visão geral

`TickAggregator` aplica cada tick válido atomicamente a todos os períodos configurados e retorna um `AggregationBatch` com um `PeriodUpdate` por período, na ordem configurada. Cada atualização carrega a nova barra em formação, seu volume financeiro acumulado e a barra anterior fechada por uma rotação (`closed`). Um tick ignorado informa um `TickIssue` e não altera nenhum estado.

- Determinístico: os mesmos ticks, configuração e fuso horário sempre produzem as mesmas barras e issues.
- Múltiplos períodos: um tick pode atualizar ou girar vários períodos de uma vez.
- Buckets fixos e de calendário: durações nominais fixas se alinham à época UTC; semanas, meses e anos seguem os limites do calendário local em um `ChartTimeZone`.
- Issues explícitas: ticks inválidos, fora do horário de negociação, duplicados e fora de ordem não têm efeitos colaterais.
- Seed e instantâneo: carregue o histórico fechado com `seed` antes do primeiro `push` e leia a barra em formação ou a última barra fechada com `snapshot`.
- O volume financeiro é rastreado separadamente de `Bar`; nenhum campo é adicionado a `Bar`.

## Instalação

```toml
[dependencies]
klinegp-agg = "0.10.0"
```

As dependências diretas do crate são `klinegp-core` e `thiserror`. Sua compilação padrão não traz GPUI, TUI, `jiff` nem outra dependência de fuso horário; as dependências transitivas do próprio `klinegp-core` (como `serde`) continuam valendo.

## Início rápido

```rust
use std::sync::Arc;

use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick, TradingSession};
use klinegp_core::Period;

struct RegularSession;

impl TradingSession for RegularSession {
    fn is_open(&self, utc_ms: i64) -> bool {
        const OPEN: i64 = 9 * 3_600_000 + 30 * 60_000;
        const CLOSE: i64 = 16 * 3_600_000;
        let time_of_day = utc_ms.rem_euclid(24 * 3_600_000);
        (OPEN..CLOSE).contains(&time_of_day)
    }
}

fn main() {
    let config = AggregationConfig::new([Period::Min1, Period::Min5, Period::Hour1])
        .with_session(Arc::new(RegularSession));
    let mut agg = TickAggregator::new(config).expect("valid periods");

    let batch = agg.push(TradeTick {
        ts_ms: 1_704_188_400_000, // 2024-01-02T09:40:00Z
        price: 102.0,
        volume: 10.0,
        turnover: None, // falls back to price * volume
    });
    assert_eq!(batch.updates.len(), 3);
    let min5 = batch
        .updates
        .iter()
        .find(|update| update.period == Period::Min5)
        .expect("Min5 is configured");
    println!("Min5 ts={} close={} turnover={}", min5.bar.ts, min5.bar.close, min5.turnover);
}
```

`AggregationConfig::new(periods)` usa por padrão `ChartTimeZone::fixed(TimeZoneOffset::UTC)` e nenhuma sessão; use `with_timezone` para alterar os buckets de calendário e `with_session` para filtrar os carimbos de tempo dos ticks. O exemplo do repositório cobre a rotação de múltiplos períodos, o histórico carregado por seed, um tick fora do horário de negociação rejeitado e a semana de horário de verão com IANA:

```sh
cargo run -p klinegp-agg --example synthetic_ticks
cargo run -p klinegp-agg --features iana-timezone --example synthetic_ticks
```

## API

Todos os itens públicos são exportados da raiz do crate (`klinegp_agg`).

| Item | Tipo | Finalidade |
| --- | --- | --- |
| `TradeTick { ts_ms, price, volume, turnover }` | struct | Uma negociação. `ts_ms` está em milissegundos UTC; `price` e `volume` devem ser finitos e não negativos; `turnover: Some(_)` deve ser finito e não negativo, e `None` recorre a `price * volume`. |
| `TradingSession` | trait | `is_open(&self, utc_ms: i64) -> bool` filtra os carimbos de tempo dos ticks; `None` significa sempre aberto. Não altera os limites dos buckets. |
| `AggregationConfig` | struct | Campos públicos `periods`, `timezone` e `session`; `new(periods)` usa por padrão UTC sem sessão, com os construtores `with_timezone` e `with_session`. |
| `TickAggregator` | struct | `new(config)` valida os períodos; `config()`, `seed(period, bars)`, `push(tick)` e `snapshot(period)`. |
| `AggregationBatch` | struct | `updates: Vec<PeriodUpdate>` na ordem configurada (vazio quando ignorado) e `issued: TickDisposition`. |
| `PeriodUpdate` | struct | `period`, a `bar` em formação atual, seu `turnover` e `closed: Option<ClosedBar>`. |
| `ClosedBar` | struct | A `bar` final e o `turnover` de uma barra fechada por uma rotação. |
| `TickDisposition` | enum | `Applied` ou `Ignored(TickIssue)`. |
| `TickIssue` | enum | `OutOfOrder`, `Duplicate`, `NotTradingTime` ou `InvalidTick(TickField)`. |
| `TickField` | enum | `Price`, `Volume` ou `Turnover`. |
| `AggregationConfigError` | enum | `EmptyPeriods`, `DuplicatePeriod(period)` ou `InvalidPeriod(period)` vindos de `TickAggregator::new`. |
| `SeedError` | enum | `UnknownPeriod`, `AlreadyStarted`, `AlreadySeeded`, `InvalidBar`, `NotAligned` ou `NotIncreasing`. |

`TickIssue`, `TickField`, `TickDisposition`, `AggregationConfigError` e `SeedError` são `#[non_exhaustive]`, então correspondências externas precisam de um braço curinga.

## Semântica dos buckets

### Durações nominais fixas

Períodos com duração nominal positiva (`Second1`/`Second5`/`Second15`/`Second30`, `Min1`/`Min5`/`Min15`/`Min30`, `Hour1`/`Hour4`, `Day1` e intervalos `Custom` de segundos/minutos/horas/dias) se alinham à época UTC: o início do bucket é `ts_ms.div_euclid(nominal_ms) * nominal_ms`. O fuso horário configurado nunca altera esses buckets. `Day1` é um bucket fixo de 24 horas UTC, não um dia local nem um dia de negociação.

### Períodos de calendário

`Week1`, `Month1`, `Year1` e intervalos `Custom` de semana/mês/ano de pelo menos uma unidade seguem os limites do calendário local no `ChartTimeZone` configurado (UTC fixo por padrão). As semanas começam na segunda-feira 00:00 local, os meses no dia 1 às 00:00 local e os anos em 1º de janeiro às 00:00 local.

### Horário de verão e primeiro instante

O `bar.ts` de um bucket de calendário é o primeiro instante UTC cujo horário de parede local cai no bucket. Quando o início de um bucket não existe localmente por causa de um salto de primavera, o bucket começa no primeiro instante após o salto; quando um horário local se repete durante o retorno, a ocorrência anterior é usada. Um bucket `Week1` pode, portanto, durar 167 ou 169 horas ao longo de uma transição.

### Âncoras personalizadas

Intervalos de calendário `Custom` agrupam unidades consecutivas a partir de âncoras fixas: semanas contam a partir de 1969-12-29 (a segunda-feira da semana que contém 1970-01-01), meses a partir de 1970-01 e anos a partir de 1970. Um intervalo de `0`, um intervalo fixo que estoura ou um período sem semântica fixa ou de calendário é rejeitado com `AggregationConfigError::InvalidPeriod`.

A aritmética de buckets usa intermediários `i128` e limita ao intervalo `i64`, de modo que carimbos de tempo `i64` arbitrários não entram em pânico nem estouram. Buckets vazios não produzem barras: uma barra só é criada quando um tick cai pela primeira vez nesse bucket.

## Issues

`push` verifica em uma ordem fixa: validação de campos, sessão, duplicata, fora de ordem ou bucket fechado, e então aplicação. Qualquer falha retorna `TickDisposition::Ignored(issue)` com `updates` vazio e deixa intocado todo componente de estado, incluindo o último carimbo de tempo e tick aplicados, as barras em formação e o volume financeiro. Ticks válidos posteriores continuam funcionando normalmente.

| Issue | Quando |
| --- | --- |
| `InvalidTick(TickField)` | Um campo não é finito ou é negativo. O primeiro campo inválido na ordem `Price`, depois `Volume`, depois `Turnover` é reportado. |
| `NotTradingTime` | O `TradingSession::is_open` configurado retornou `false` para o carimbo de tempo do tick. |
| `Duplicate` | O tick repete exatamente o tick aplicado anterior em `ts_ms`, `price`, `volume` e `turnover`. Ticks no mesmo milissegundo com campos diferentes são negociações distintas. |
| `OutOfOrder` | `ts_ms` é anterior ao último carimbo de tempo aplicado, ou o bucket de qualquer período configurado é anterior ao último bucket desse período, ou é igual ao seu bucket fechado ou carregado por seed enquanto não existe barra em formação. |

Qualquer `push`, mesmo um ignorado, inicia o agregador: um `seed` posterior retorna `SeedError::AlreadyStarted`.

## Seed

`seed(period, bars)` carrega barras históricas fechadas antes do primeiro `push`, no máximo uma vez por período configurado. Cada barra é validada em ordem: `Bar::validate`, depois `ts` estritamente crescente, depois `ts == bucket_start` para o período e o fuso horário configurado. A primeira falha retorna um `SeedError` e não grava nada.

```rust
use klinegp_agg::{AggregationConfig, TickAggregator};
use klinegp_core::{Bar, Period};

let mut agg = TickAggregator::new(AggregationConfig::new([Period::Min5]))
    .expect("valid aggregation config");
agg.seed(
    Period::Min5,
    &[Bar {
        ts: 1_704_188_100_000, // 2024-01-02T09:35:00Z, aligned to a 5-minute bucket
        open: 100.5,
        high: 102.0,
        low: 100.0,
        close: 101.5,
        volume: 120.0,
    }],
)
.expect("aligned seed bars");
```

Depois de um seed bem-sucedido, a última barra é tratada como a barra fechada mais recente. `snapshot(period)` a retorna até que uma nova barra em formação se abra, e ticks nesse bucket carregado por seed são `OutOfOrder`; um tick em um bucket mais novo abre uma barra em formação com `closed = None`. Uma fatia vazia marca o período como carregado por seed sem alterar seu estado.

`snapshot(period)` retorna a barra em formação atual, ou então a barra fechada ou carregada por seed mais recente. Um período desconhecido ou sem seed retorna `None`.

## Volume financeiro e integração com Series

Cada tick contribui com `turnover = tick.turnover.unwrap_or(tick.price * tick.volume)` para a barra em formação de cada período configurado. `PeriodUpdate.turnover` é o total em formação atual e `ClosedBar.turnover` é o total final da barra fechada; uma nova barra em formação recomeça a partir do tick que a abriu.

Os valores de volume financeiro são não negativos e nunca NaN. Eles são finitos para magnitudes normais, mas entradas finitas extremas cujo produto ou soma acumulada estoura `f64` produzem `+infinity` sem entrar em pânico; a finitude não é uma garantia rígida.

`Bar` mantém seus campos existentes. O crate nunca chama APIs de GPUI, TUI ou `Series`: o host decide se grava `PeriodUpdate.bar` em sua `Series` e armazena `turnover` na coluna lateral de volume financeiro da `Series` (por exemplo, com `Series::set_turnover`). Barras e volume financeiro são, fora isso, de propriedade do host.

## Feature `iana-timezone`

A feature `iana-timezone` vem desativada por padrão e encaminha `klinegp-core/iana-timezone`; o crate em si não depende de `jiff`. Ative-a quando os buckets de calendário devem seguir fusos IANA e regras de horário de verão:

```sh
cargo add klinegp-agg --features iana-timezone
```

```rust
use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick};
use klinegp_core::{ChartTimeZone, Period};

let zone = ChartTimeZone::iana("America/New_York").expect("bundled IANA zone");
let mut agg = TickAggregator::new(
    AggregationConfig::new([Period::Week1]).with_timezone(zone),
)
.expect("valid aggregation config");
let batch = agg.push(TradeTick {
    ts_ms: 1_710_054_000_000, // 2024-03-10T07:00:00Z, Sunday 03:00 EDT
    price: 100.0,
    volume: 1.0,
    turnover: None,
});
assert_eq!(batch.updates[0].bar.ts, 1_709_528_400_000);
```

Na semana de horário de verão de 2024-03-10, o primeiro tick acima cai em um bucket `Week1` que começa na segunda-feira local 2024-03-04 00:00 EST, que é 2024-03-04T05:00:00Z (`1_709_528_400_000`). A semana seguinte começa na segunda-feira local 2024-03-11 00:00 EDT, 2024-03-11T04:00:00Z (`1_710_129_600_000`), então a semana tem 167 horas. Transições passadas/futuras usam a mesma regra do primeiro instante.

Sem a feature, deslocamentos fixos e implementações `TimeZoneResolver` personalizadas ainda conduzem os buckets de calendário, mas `ChartTimeZone::iana` fica indisponível e builds padrão não adicionam dependência de `jiff`.

## Limitações e não objetivos

- Sem calendário de negociação integrado, tabela de feriados, atribuição de dias de negociação ou agrupamento em buckets de sessões noturnas. `TradingSession` apenas filtra carimbos de tempo individuais de ticks e nunca redefine os limites dos buckets.
- Sem feed de dados de mercado, cliente de rede, protocolo de bolsa ou atualização online do banco de fusos horários.
- Sem persistência, serialização ou checkpoint do estado do agregador, e sem roteamento multi-símbolo ou multi-feed.
- Sem integração GPUI/TUI, renderização ou UI; o agregador não tem interface gráfica.
- Sem gravações em `Series`: o host é dono do armazenamento de barras e volume financeiro.
- Sem correspondência de ordens, posições ou controles de risco.
- Buckets vazios não são preenchidos com barras sintéticas, e cada período expõe apenas uma barra em formação; `snapshot` retorna uma barra sem volume financeiro.

Relacionado: [Capacidades](capabilities.md), [Primeiros passos](getting-started.md), [Integração de dados](data-integration.md), [Eixos e formatação](axes-and-formatting.md), [Versões e compatibilidade](migration.md).
