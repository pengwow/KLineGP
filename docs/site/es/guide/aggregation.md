---
title: Agregación de ticks
description: "Agrega ticks de negociación en barras OHLCV multiperiodo con klinegp-agg: cubos fijos y de calendario, zonas horarias, incidencias, seed, turnover e instantáneas."
---

# Agregación de ticks

`klinegp-agg` es un crate opcional e independiente que convierte operaciones individuales `TradeTick` en valores `Bar` OHLCV para uno o varios `Period` configurados. Está separado de los crates de gráficos: no renderiza nada, no abre ninguna conexión de red y no escribe nada en `Series`; el anfitrión decide cómo usar su salida.

## Resumen

`TickAggregator` aplica cada tick válido de forma atómica a todos los periodos configurados y devuelve un `AggregationBatch` con un `PeriodUpdate` por periodo, en el orden configurado. Cada actualización lleva la nueva barra en formación, su turnover acumulado y la barra anterior cerrada por un rollover (`closed`). Un tick ignorado informa de un `TickIssue` y no cambia ningún estado.

- Determinista: los mismos ticks, la misma configuración y la misma zona horaria producen siempre las mismas barras e incidencias.
- Multiperiodo: un tick puede actualizar o hacer rodar varios periodos a la vez.
- Cubos fijos y de calendario: las duraciones nominales fijas se alinean con la época UTC; las semanas, los meses y los años siguen los límites del calendario local en un `ChartTimeZone`.
- Incidencias explícitas: los ticks inválidos, fuera de horario de negociación, duplicados y fuera de orden no tienen efectos secundarios.
- Seed e instantánea: carga historial cerrado con `seed` antes del primer `push` y lee la barra en formación o la última barra cerrada con `snapshot`.
- El turnover se registra por separado de `Bar`; no se añaden campos a `Bar`.

## Instalación

```toml
[dependencies]
klinegp-agg = "0.10.0"
```

Las dependencias directas del crate son `klinegp-core` y `thiserror`. Su compilación predeterminada no incorpora GPUI, TUI, `jiff` ni ninguna otra dependencia de zona horaria; las dependencias transitivas de `klinegp-core` (como `serde`) sí se aplican.

## Inicio rápido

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

`AggregationConfig::new(periods)` usa por defecto `ChartTimeZone::fixed(TimeZoneOffset::UTC)` y ninguna sesión; usa `with_timezone` para cambiar los cubos de calendario y `with_session` para filtrar las marcas de tiempo de los ticks. El ejemplo del repositorio cubre el rollover multiperiodo, el historial sembrado, un tick rechazado fuera de horario de negociación y la semana con DST de IANA:

```sh
cargo run -p klinegp-agg --example synthetic_ticks
cargo run -p klinegp-agg --features iana-timezone --example synthetic_ticks
```

## API

Todos los elementos públicos se exportan desde la raíz del crate (`klinegp_agg`).

| Elemento | Tipo | Propósito |
| --- | --- | --- |
| `TradeTick { ts_ms, price, volume, turnover }` | struct | Una operación. `ts_ms` está en milisegundos UTC; `price` y `volume` deben ser finitos y no negativos; `turnover: Some(_)` debe ser finito y no negativo, y `None` recurre a `price * volume`. |
| `TradingSession` | trait | `is_open(&self, utc_ms: i64) -> bool` filtra las marcas de tiempo de los ticks; `None` significa siempre abierto. No cambia los límites de los cubos. |
| `AggregationConfig` | struct | Campos públicos `periods`, `timezone` y `session`; `new(periods)` usa por defecto UTC sin sesión, con los constructores `with_timezone` y `with_session`. |
| `TickAggregator` | struct | `new(config)` valida los periodos; `config()`, `seed(period, bars)`, `push(tick)` y `snapshot(period)`. |
| `AggregationBatch` | struct | `updates: Vec<PeriodUpdate>` en el orden configurado (vacío cuando se ignora) e `issued: TickDisposition`. |
| `PeriodUpdate` | struct | `period`, la `bar` actual en formación, su `turnover`, y `closed: Option<ClosedBar>`. |
| `ClosedBar` | struct | La `bar` final y el `turnover` de una barra cerrada por un rollover. |
| `TickDisposition` | enum | `Applied` o `Ignored(TickIssue)`. |
| `TickIssue` | enum | `OutOfOrder`, `Duplicate`, `NotTradingTime` o `InvalidTick(TickField)`. |
| `TickField` | enum | `Price`, `Volume` o `Turnover`. |
| `AggregationConfigError` | enum | `EmptyPeriods`, `DuplicatePeriod(period)` o `InvalidPeriod(period)` desde `TickAggregator::new`. |
| `SeedError` | enum | `UnknownPeriod`, `AlreadyStarted`, `AlreadySeeded`, `InvalidBar`, `NotAligned` o `NotIncreasing`. |

`TickIssue`, `TickField`, `TickDisposition`, `AggregationConfigError` y `SeedError` son `#[non_exhaustive]`, por lo que las coincidencias externas necesitan un brazo comodín.

## Semántica de los cubos

### Duraciones nominales fijas

Los periodos con una duración nominal positiva (`Second1`/`Second5`/`Second15`/`Second30`, `Min1`/`Min5`/`Min15`/`Min30`, `Hour1`/`Hour4`, `Day1` y tramos `Custom` de segundos/minutos/horas/días) se alinean con la época UTC: el inicio del cubo es `ts_ms.div_euclid(nominal_ms) * nominal_ms`. La zona horaria configurada nunca cambia estos cubos. `Day1` es un cubo fijo de 24 horas UTC, no un día local ni un día de negociación.

### Periodos de calendario

`Week1`, `Month1`, `Year1` y los tramos `Custom` de semana/mes/año de al menos una unidad siguen los límites del calendario local en el `ChartTimeZone` configurado (por defecto, UTC fijo). Las semanas empiezan el lunes a las 00:00 local, los meses el día 1 a las 00:00 local y los años el 1 de enero a las 00:00 local.

### DST e instante más temprano

El `bar.ts` de un cubo de calendario es el instante UTC más temprano cuya hora local de reloj cae dentro del cubo. Cuando el inicio de un cubo no existe localmente debido a un salto de primavera, el cubo empieza en el primer instante posterior al salto; cuando una hora local se repite durante un retroceso de otoño, se usa la primera aparición. Por ello, un cubo `Week1` puede durar 167 o 169 horas a través de una transición.

### Anclas personalizadas

Los tramos de calendario `Custom` agrupan unidades consecutivas desde anclas fijas: las semanas se cuentan desde 1969-12-29 (el lunes de la semana que contiene 1970-01-01), los meses desde 1970-01 y los años desde 1970. Un tramo de `0`, un tramo fijo que desborda o un periodo sin semántica fija ni de calendario se rechaza con `AggregationConfigError::InvalidPeriod`.

La aritmética de cubos usa intermediarios `i128` y se limita al rango `i64`, de modo que marcas de tiempo `i64` arbitrarias ni entran en pánico ni desbordan. Los cubos vacíos no producen barras: una barra solo se crea cuando un tick cae por primera vez en ese cubo.

## Incidencias

`push` comprueba en un orden fijo: validación de campos, sesión, duplicado, fuera de orden o cubo cerrado, y después la aplicación. Cualquier fallo devuelve `TickDisposition::Ignored(issue)` con `updates` vacío y deja intacto cada componente del estado, incluida la última marca de tiempo y el último tick aplicados, las barras en formación y el turnover. Los ticks válidos posteriores siguen funcionando con normalidad.

| Incidencia | Cuándo |
| --- | --- |
| `InvalidTick(TickField)` | Un campo no es finito o es negativo. Se informa del primer campo inválido en el orden `Price`, luego `Volume` y luego `Turnover`. |
| `NotTradingTime` | El `TradingSession::is_open` configurado devolvió `false` para la marca de tiempo del tick. |
| `Duplicate` | El tick repite exactamente el tick aplicado anterior en `ts_ms`, `price`, `volume` y `turnover`. Los ticks del mismo milisegundo con campos diferentes son operaciones distintas. |
| `OutOfOrder` | `ts_ms` es anterior a la última marca de tiempo aplicada, o el cubo de cualquier periodo configurado es anterior al último cubo de ese periodo, o es igual a su cubo cerrado o sembrado mientras no existe una barra en formación. |

Cualquier `push`, incluso uno ignorado, inicia el agregador: un `seed` posterior devuelve `SeedError::AlreadyStarted`.

## Seed

`seed(period, bars)` carga barras históricas cerradas antes del primer `push`, como máximo una vez por cada periodo configurado. Cada barra se valida en orden: `Bar::validate`, después `ts` estrictamente creciente y, por último, `ts == bucket_start` para el periodo y la zona horaria configurados. El primer fallo devuelve un `SeedError` y no escribe nada.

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

Tras un seed correcto, la última barra se trata como la barra cerrada más reciente. `snapshot(period)` la devuelve hasta que se abra una nueva barra en formación, y los ticks de ese cubo sembrado son `OutOfOrder`; un tick en un cubo más nuevo abre una barra en formación con `closed = None`. Un slice vacío marca el periodo como sembrado sin cambiar su estado.

`snapshot(period)` devuelve la barra en formación actual o, en su defecto, la barra cerrada o sembrada más reciente. Un periodo desconocido o no sembrado devuelve `None`.

## Turnover y conexión con Series

Cada tick aporta `turnover = tick.turnover.unwrap_or(tick.price * tick.volume)` a la barra en formación de cada periodo configurado. `PeriodUpdate.turnover` es el total actual de la barra en formación y `ClosedBar.turnover` es el total final de la barra cerrada; una nueva barra en formación empieza de nuevo desde el tick que la abrió.

Los valores de turnover no son negativos y nunca son NaN. Son finitos para magnitudes normales, pero entradas finitas extremas cuyo producto o suma acumulada desborda `f64` producen `+infinity` sin entrar en pánico; la finitud no es una garantía estricta.

`Bar` conserva sus campos actuales. El crate nunca llama a las API de GPUI, TUI ni `Series`: el anfitrión decide si escribe `PeriodUpdate.bar` en su `Series` y guarda `turnover` en la columna lateral de turnover de `Series` (por ejemplo con `Series::set_turnover`). Las barras y el turnover son, por lo demás, propiedad del anfitrión.

## Feature `iana-timezone`

La feature `iana-timezone` está desactivada por defecto y reenvía `klinegp-core/iana-timezone`; el crate en sí no depende de `jiff`. Actívala cuando los cubos de calendario deban seguir zonas IANA y reglas DST:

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

En la semana DST del 2024-03-10, el primer tick del ejemplo anterior cae en un cubo `Week1` que empieza el lunes local 2024-03-04 a las 00:00 EST, es decir, 2024-03-04T05:00:00Z (`1_709_528_400_000`). La semana siguiente empieza el lunes local 2024-03-11 a las 00:00 EDT, 2024-03-11T04:00:00Z (`1_710_129_600_000`), por lo que la semana dura 167 horas. Las transiciones pasadas y futuras usan la misma regla del instante más temprano.

Sin la feature, los desplazamientos fijos y las implementaciones personalizadas de `TimeZoneResolver` siguen gobernando los cubos de calendario, pero `ChartTimeZone::iana` no está disponible y las compilaciones predeterminadas no añaden ninguna dependencia de `jiff`.

## Limitaciones y objetivos no cubiertos

- No hay calendario de negociación integrado, tabla de festivos, atribución de días de negociación ni agrupación de sesiones nocturnas. `TradingSession` solo filtra marcas de tiempo individuales de ticks y nunca redefine los límites de los cubos.
- No hay feed de datos de mercado, cliente de red, protocolo de intercambio ni actualización en línea de la base de datos de zonas horarias.
- No hay persistencia, serialización ni puntos de control del estado del agregador, ni enrutamiento multi-símbolo o multi-feed.
- No hay integración, renderizado ni interfaz GPUI/TUI; el agregador es headless.
- No hay escrituras en `Series`: el anfitrión es dueño del almacenamiento de barras y turnover.
- No hay casación de órdenes, posiciones ni controles de riesgo.
- Los cubos vacíos no se rellenan con barras sintéticas, y cada periodo expone solo una barra en formación; `snapshot` devuelve una barra sin turnover.

Relacionado: [Capacidades](capabilities.md), [Primeros pasos](getting-started.md), [Integración de datos](data-integration.md), [Ejes y formato](axes-and-formatting.md), [Versiones y compatibilidad](migration.md).
