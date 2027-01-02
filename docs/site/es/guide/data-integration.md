---
title: Integración de datos
description: Modelo de datos, períodos, paginación asíncrona con DataLoader, push_tick, suscripciones en tiempo real, cambio de símbolo y período, y trampas comunes.
---

# Integración de datos

Todos los datos de mercado los suministra el anfitrión. KLineGP almacena, valida, agrega y dibuja barras y ticks, pero no incluye ningún feed de datos de mercado ni cliente de red. `DataLoader` puede implementar opcionalmente `subscribe` para actualizaciones en tiempo real; la vista gestiona entonces la sesión de suscripción y aplica los ticks y las barras completas recibidos. Esta página cubre el modelo de datos (`Bar`, `Tick`, `Series`, `Period`), la carga asíncrona de histórico mediante `DataLoader`, `push_tick` y suscripciones en tiempo real, el cambio de símbolo y período, y las trampas que más a menudo bloquean las integraciones del anfitrión. Para montar la vista en sí, empieza por [Integración](embedding.md).

## Modelo de datos

### Bar

Una `Bar` es una vela OHLCV en unidades numéricas brutas; su diseño de memoria está fijado en 48 bytes.

| Campo | Tipo | Unidad y regla |
|---|---|---|
| `ts` | `i64` | Hora de inicio de la barra en milisegundos UTC. El aumento estricto lo comprueba `Series`, no `Bar` por sí sola. |
| `open` | `f64` | Precio de apertura en unidades de precio brutas. |
| `high` | `f64` | Precio máximo en unidades de precio brutas. |
| `low` | `f64` | Precio mínimo en unidades de precio brutas. |
| `close` | `f64` | Precio de cierre en unidades de precio brutas. |
| `volume` | `f64` | Volumen en unidades de volumen brutas; debe ser no negativo. |

`Bar::validate` (también se ejecuta cada vez que una barra entra en `Series`) exige:

- todos los campos de coma flotante (`open`, `high`, `low`, `close`, `volume`) deben ser finitos;
- `volume >= 0`;
- `high >= max(open, close)` y `low <= min(open, close)`.

Los precios no tienen que ser positivos. `ts` debe crecer estrictamente dentro de una serie; esa regla pertenece a `Series`, así que una barra individual puede construirse antes de conocer a sus vecinas.

### Tick

Un `Tick` es un incremento de mercado que el feed aguas arriba ya ha alineado con un intervalo de barra.

| Campo | Tipo | Unidad y regla |
|---|---|---|
| `ts` | `i64` | Hora de inicio del intervalo de barra en milisegundos UTC, alineada aguas arriba. |
| `price` | `f64` | Precio de negociación en unidades de precio brutas; debe ser finito. |
| `volume_delta` | `f64` | Incremento de volumen de este tick; debe ser finito y no negativo. |

`Tick::validate` rechaza precios no finitos, incrementos de volumen no finitos e incrementos negativos. La biblioteca nunca redondea la marca de tiempo de un tick a un límite de período; consulta las trampas al final de esta página.

### Series

`Series` es el contenedor del que dibuja la vista: un arreglo de barras cerradas estrictamente creciente en el tiempo más como máximo una barra en formación (la más reciente, aún abierta).

- Construcción: `Series::new(symbol, period)` crea una serie vacía (`revision = 0`, `epoch = 0`); `Series::from_closed(symbol, period, bars)` la construye desde barras cerradas; `Series::from_closed_with_turnover(symbol, period, bars, turnover)` además adjunta la columna de importe negociado alineada. Ambos constructores son atómicos: cualquier barra o valor de importe inválido hace fallar toda la llamada y no se devuelve ninguna serie parcial.
- Lectura: `len()` cuenta barras cerradas más la barra en formación, `len_closed()` cuenta solo las cerradas, `is_empty()` es verdadero cuando no existe ninguna de las dos; `get(index)` indexa primero las barras cerradas y luego la barra en formación, `last()` prefiere la barra en formación, `closed()` devuelve la porción de cerradas y `forming()` devuelve la barra en formación opcional.
- Columna lateral de importe: una columna opcional de importe por barra alineada con cada barra (cerradas + en formación). Las posiciones desconocidas se guardan como `NaN`; los valores conocidos se leen con `turnover_at(index)`, que devuelve `None` para índices fuera de rango, una columna ausente o una posición desconocida. `set_turnover(Option<Vec<f64>>)` establece o borra la columna; los valores suministrados deben ser finitos y no negativos, y la longitud debe coincidir con el número de barras.
- Versionado: `revision()` se incrementa en cada mutación efectiva (anexar, actualizar tick, anteponer, cambio de importe). `epoch()` es el origen histórico: se incrementa cuando se antepone histórico más antiguo o cuando cambia la columna de importe (incluida la primera llamada a `append_closed_with_turnover` que establece la columna lateral), lo que indica a los indicadores que reconstruyan desde cero. Anexar solo barras más recientes nunca cambia `epoch()`, salvo que ese anexado sea la primera llamada a `append_closed_with_turnover` que establece la columna lateral.
- El período es metadato: `Series` guarda `Period` solo para la semántica de visualización y solicitudes; no agrega ticks en intervalos.

## Períodos

`Period` es un enum `#[non_exhaustive]`. Además de los originales `Min1`, `Min5`, `Min15`, `Min30`, `Hour1`, `Hour4`, `Day1`, `Week1` y `Month1`, define `Second1`, `Second5`, `Second15`, `Second30`, `Year1` y `Custom(PeriodSpec)`. Todas las marcas de tiempo de la biblioteca están en milisegundos UTC. `Period` es solo metadato para la semántica de solicitudes y visualización: `Series` no alinea los ticks a los límites del período ni los agrega en barras; el anfitrión entrega barras ya agrupadas para el período solicitado.

`PeriodSpec { unit: PeriodUnit, span: u32 }` combina un tramo con `PeriodUnit::{Second, Minute, Hour, Day, Week, Month, Year}`. Por ejemplo, `Period::Custom(PeriodSpec { unit: PeriodUnit::Minute, span: 2 }).label()` devuelve `2m`, mientras que `Period::Custom(PeriodSpec { unit: PeriodUnit::Second, span: 5 })` formatea las etiquetas de tiempo UTC como `HH:mm:ss`.

| Variantes | Ejemplos de `label()` | `nominal_ms()` |
|---|---|---|
| `Min1`..`Day1` | `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d` | `Some(...)` con longitudes fijas en milisegundos |
| `Week1`, `Month1`, `Year1` | `1w`, `1M`, `1Y` | `None`; dependen del calendario |
| `Second1`, `Second5`, `Second15`, `Second30` | `1s`, `5s`, `15s`, `30s` | `Some(1000)`..`Some(30000)` |
| `Custom(PeriodSpec)` | `{span}` más el sufijo de unidad (`s`, `m`, `h`, `d`, `w`, `M`, `Y`) | `Some(...)` solo para Second/Minute/Hour/Day con span distinto de cero y sin desbordamiento; `None` para Week/Month/Year, span 0 o desbordamiento |

`nominal_ms()` devuelve `None` para `Week1` / `Month1` / `Year1` y para unidades personalizadas `Week` / `Month` / `Year`, span 0 y desbordamiento. `is_intraday()` es verdadero para todas las variantes de segundos, minutos y horas, y para los tramos personalizados cuya unidad sea Second, Minute o Hour con `span >= 1`. `label()` devuelve la etiqueta corta de la tabla, por ejemplo `15s`, `1Y` o `2m`. Los períodos personalizados se serializan con la forma etiquetada externa predeterminada `{"Custom":{"unit":"Minute","span":2}}`; los valores JSON existentes como `"Min1"` siguen siendo legibles.

## Carga de histórico

### El trait DataLoader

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

`BoxFuture<T>` es `Pin<Box<dyn Future<Output = T> + Send + 'static>>`. La biblioteca no depende de ningún runtime asíncrono: el anfitrión puede implementar `load` con un grupo de hilos, un temporizador de ejecutor o un falso síncrono que devuelva un futuro ya listo.

`LoadRequest` describe una página:

| Campo | Tipo | Significado |
|---|---|---|
| `symbol` | `SymbolId` | Símbolo a cargar. |
| `period` | `Period` | Período de barra a cargar. |
| `before_ts` | `Option<i64>` | Solicitar solo barras estrictamente anteriores a esta marca de tiempo en milisegundos UTC; `None` pide la página más reciente. |
| `limit` | `usize` | Número máximo de barras en esta página. |

`LoadResponse` devuelve la página:

| Campo | Tipo | Significado |
|---|---|---|
| `bars` | `Vec<Bar>` | Una página de barras cerradas, estrictamente crecientes en el tiempo. |
| `turnover` | `Option<Vec<f64>>` | Columna opcional de importe, de la misma longitud que `bars`, con cada valor finito y no negativo; `None` significa que esta página no trae columna. |
| `has_more_older` | `bool` | Indica si existe histórico más antiguo para seguir paginando. |

`LoadError { message, retryable }` distingue los fallos de transporte reintentables de los permanentes (por ejemplo, un símbolo desconocido). `LoadResponse::new(bars, has_more_older)` es un atajo para una respuesta sin importe.

### Generación, tickets, estado y resultados de aplicación

- `LoadKind` es `Latest` (la página más reciente reemplaza toda la serie) u `Older` (una página más antigua se antepone al comienzo de la serie).
- Se emite un `RequestTicket { generation, kind, request }` para cada solicitud. La respuesta debe devolverse con el mismo ticket.
- `LoadStatus` es `Idle` (aún no se ha hecho ninguna solicitud), `Loading`, `Loaded` o `Error { message, retryable }`; `is_loading()` y `error()` son accesores de conveniencia.
- `LoadApply` es el resultado de aplicar una respuesta: `Stale` (generación no coincidente: se descarta toda la respuesta y no cambia nada), `Ignored` (generación coincidente pero ninguna solicitud en curso correspondiente, por ejemplo una respuesta duplicada o falsificada: sin efectos secundarios), `Replaced { has_more_older }`, `Prepended { count, has_more_older }` o `Failed { retryable }`.
- Semántica de generación: `load_latest`, `switch_symbol`, `switch_period` y un reintento de Latest avanzan cada uno la generación. Un reintento de Older conserva la generación cuando puede reintentar la misma página antigua. Cualquier respuesta cuyo ticket de generación ya no coincida se descarta como `Stale`, de modo que una página tardía de un símbolo o período anterior nunca puede volver a aparecer en el gráfico. Una respuesta con generación coincidente pero sin solicitud en curso se ignora sin efectos secundarios.

El anfitrión nunca debe llamar por su cuenta a `DataLoader::load` y empujar las barras a `Series`. Deja que la vista dirija la solicitud y devuelve el resultado a través de `apply_load_result`, el único lugar que respeta los tickets y actualiza a la vez la serie, los indicadores, el estado y la ventana de visualización. Al aplicar una respuesta Latest, `Series` se reconstruye desde la página (con `turnover` si se suministra); las barras inválidas hacen fallar la carga como un `Error` reintentable y dejan la serie existente intacta. Al aplicar una respuesta Older, solo se conservan y anteponen las barras estrictamente más antiguas que la barra más antigua actual; anteponer `count` barras desplaza la ventana de visualización `count` hacia la derecha para que el contenido visible se quede en su sitio.

### Paginación, reintento y métodos de la vista

- `DEFAULT_LOAD_LIMIT = 500` barras por página. `ChartConfig::load_page_size` lo sobrescribe; `0` vuelve al valor predeterminado.
- `AUTO_LOAD_OLDER_EDGE_BARS = 1.0`: cuando el borde derecho de la ventana de visualización se acerca a menos de una barra de la posición de desplazamiento permitida más a la izquierda, la vista solicita automáticamente una página más antigua, siempre que el estado sea `Loaded`, `has_more_older` sea verdadero, no haya ninguna solicitud antigua en curso y el seguimiento automático esté desactivado. La solicitud automática se rearma en cuanto la ventana de visualización vuelve a salir del borde izquierdo.
- Métodos de la vista: `set_loader(Arc<dyn DataLoader>)` instala el cargador; `load_latest(cx)` solicita la página más reciente; `load_older(cx)` solicita una página más antigua; `retry_load(cx)` reintenta el último fallo reintentable; `switch_symbol(symbol, cx)` y `switch_period(period, cx)` cambian la sesión; `has_more_older()`, `load_status()`, `loader_generation()`, `is_loading_latest()` e `is_loading_older()` informan del estado del controlador.
- `load_latest` devuelve `false` cuando no hay cargador instalado. `load_older` devuelve `true` solo cuando el estado es `Loaded`, `has_more_older` es verdadero, la serie no está vacía y no hay ninguna solicitud antigua en curso. `retry_load` devuelve `false` cuando no hay cargador instalado o el error actual no es reintentable.
- Mientras hay una solicitud Latest en curso, el gráfico dibuja un cartel de carga. Un fallo reintentable dibuja un cartel de reintento; `load_retry_rect()` y `load_banner_layout()` exponen su geometría (el área de clic de reintento no es `None`). Hacer clic en el cartel llama a `retry_load`.

### Ejemplo mínimo de cargador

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

La vista lanza la solicitud, conserva el ticket y aplica la respuesta cuando el futuro se resuelve. Si el anfitrión cambia después de símbolo o período mientras esta solicitud sigue en curso, la respuesta llega con una generación obsoleta y se descarta como `Stale`.

## Ticks en tiempo real

`push_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError>` reenvía a `Series::apply_tick`:

| `TickOutcome` | Significado |
|---|---|
| `UpdatedForming` | Mismo intervalo que la barra en formación actual: `high = max`, `low = min`, `close = price`, `volume += volume_delta`; `open` y `ts` permanecen sin cambios. |
| `RolledForming` | El tick es posterior a la barra en formación actual: la antigua barra en formación se cierra y pasa al arreglo de cerradas, y el tick inicia una nueva barra en formación con `open = high = low = close = price`. |
| `StartedForming` | No había barra en formación y el tick es posterior a la última barra cerrada (o no hay barras cerradas): el tick crea la primera barra en formación. |
| `Dropped(DropReason)` | El tick se descarta y la serie no cambia. |

`DropReason` explica un descarte:

- `StaleLowerTs { tick_ts, forming_ts }`: la marca de tiempo del tick es anterior a la hora de inicio del intervalo en formación actual.
- `AlreadyClosed { tick_ts, last_closed_ts }`: no hay barra en formación y la marca de tiempo del tick no es posterior a la hora de inicio de la última barra cerrada.

Dos reglas importan para el anfitrión:

1. **`push_tick` no redibuja.** Un tick válido solo marca la vista como sucia e incrementa el contador de actualizaciones en tiempo real pendientes; no llama a `cx.notify()`. El anfitrión desencadena el redibujo por sí mismo, normalmente llamando a `cx.notify()` en su propia entidad justo después de empujar ticks en la misma llamada de actualización o de temporizador. El siguiente prepaint consume la marca de sucio, sincroniza los indicadores de forma incremental y reconstruye la escena solo cuando es necesario. `is_realtime_dirty()` expone la marca.
2. **Los ticks descartados e inválidos no cambian nada.** Un tick descartado deja `revision` y todos los datos de barras intactos. Un tick con un precio no finito, o con un `volume_delta` no finito o negativo, devuelve `Err(SeriesError::InvalidTick)` y también deja la serie intacta.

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

## Suscripciones en tiempo real

`DataLoader::subscribe` es un contrato opcional en tiempo real. Su implementación predeterminada devuelve `None`, así que los cargadores existentes que solo implementan `load` siguen compilando y comportándose como antes. Un cargador que quiera empujar actualizaciones en vivo implementa `subscribe`; la vista lo llama con el símbolo y el período actuales cuando necesita una suscripción.

| Tipo | Papel |
|---|---|
| `SubscribeRequest` | Parámetros de suscripción `{ symbol, period }` para el símbolo y período que se muestran actualmente. |
| `RealtimeSink` | Emisor seguro para hilos creado por la vista. El cargador llama a `send(update)` desde su hilo de flujo; `send` no bloquea la interfaz y devuelve `Err(RealtimeSinkClosed)` cuando la suscripción se ha detenido o reemplazado. |
| `RealtimeUpdate` | Una actualización: `Tick(Tick)` para un tick alineado con el intervalo, o `Bar(RealtimeBar)` para una barra completa. |
| `RealtimeBar` | `{ bar: Bar, turnover: Option<f64> }`. Con `Some`, el importe se escribe para la barra en formación (creando la columna si hace falta); con `None`, la posición actual del importe queda sin cambios. |
| `RealtimeSubscription` | Handle devuelto al completarse el futuro de suscripción. `unsubscribe(&self)` detiene el flujo, es idempotente, se puede llamar desde cualquier hilo y no debe bloquear esperando E/S de red. |
| `RealtimeSubscribeFuture` | Futuro boxeado que devuelve `subscribe`; se resuelve en `Result<Box<dyn RealtimeSubscription>, LoadError>`. |

`RealtimeStatus` es una enumeración `#[non_exhaustive]` con cinco estados: `Idle` (sin sesión de suscripción), `Unsupported` (`subscribe` del cargador devolvió `None`), `Subscribing` (el futuro de suscripción está pendiente), `Subscribed` (las actualizaciones fluyen por el sink) y `Error { message, retryable }` (la suscripción falló o el canal de actualizaciones se cerró).

### Control manual y ciclo de vida automático

`realtime_status()` devuelve el `RealtimeStatus` actual. `restart_realtime(cx)` desmonta la sesión actual e inicia una nueva suscripción para el símbolo y el período actuales; devuelve `true` cuando el cargador aceptó la solicitud. Sin cargador o con la serie vacía termina en `Idle` y devuelve `false`; cuando el cargador no implementa `subscribe` pasa a `Unsupported` y devuelve `false`. `stop_realtime(cx)` detiene la sesión, libera sus recursos y devuelve si se detuvo algo realmente.

La vista también gestiona las suscripciones automáticamente:

- Una carga Latest correcta inicia una suscripción para los nuevos datos cuando la serie no está vacía y el cargador implementa `subscribe`. `load_latest`, `switch_symbol`, `switch_period`, `set_data`, `set_loader`, un `retry_load` Latest y destruir la vista desmontan primero la sesión anterior. `load_older` y un reintento Older dejan intacta la suscripción actual.
- Una suscripción fallida o no admitida nunca cambia `LoadStatus` ni los datos de `Series`. Un error de suscripción o un canal de actualizaciones cerrado pasa a `Error { message, retryable }`; llama a `restart_realtime(cx)` para volver a suscribirte.
- Tras desmontar o reemplazar, los sinks antiguos fallan con `RealtimeSinkClosed` y no pueden contaminar la sesión nueva. Un futuro de suscripción que se completa después de reemplazarse su sesión se desuscribe de inmediato y no sobrescribe el estado actual.
- `Unsupported` no se reintenta automáticamente; llama a `restart_realtime(cx)` después de instalar un cargador que admita `subscribe`.

### Aplicación de actualizaciones y semántica de barras

La vista drena las actualizaciones en cola por lotes en el ejecutor de la interfaz. Dentro de un lote, las actualizaciones se aplican en orden de llegada mediante `Series::apply_tick` o `Series::apply_bar`; solo las actualizaciones válidas y no descartadas marcan la vista como sucia e incrementan el contador de actualizaciones en tiempo real pendientes. Un lote termina con una sola emisión de eventos y como máximo una notificación de redibujo; las actualizaciones inválidas, obsoletas o descartadas no cambian nada ni provocan pánico. El sink nunca bloquea la interfaz: los envíos se encolan sin esperar una trama, el anfitrión controla la tasa de envío y un envío correcto no se descarta silenciosamente.

`push_bar(&mut self, bar: Bar, turnover: Option<f64>) -> Result<BarOutcome, SeriesError>` reenvía a `Series::apply_bar` y, igual que `push_tick`, no notifica a la vista; el anfitrión programa el siguiente redibujo. Semántica de `Series::apply_bar`:

- Con una barra en formación: una barra con el mismo `ts` reemplaza por completo la barra en formación (`UpdatedForming`, sin fusión `max`/`min`); una barra con un `ts` posterior cierra la antigua barra en formación sin cambios e inicia una nueva (`RolledForming`); una barra con un `ts` anterior se descarta con `StaleLowerTs { bar_ts, forming_ts }`.
- Sin barra en formación: una barra cuyo `ts` no es posterior a la última barra cerrada se descarta con `AlreadyClosed { bar_ts, last_closed_ts }`; en caso contrario inicia la primera barra en formación (`StartedForming`).
- `BarOutcome` es `UpdatedForming`, `RolledForming`, `StartedForming` o `Dropped(BarDropReason)`. La barra y el `turnover` explícito se validan antes de la mutación; una barra descartada o inválida deja la serie y su `revision` intactas.
- La columna lateral de importe sigue a la barra en formación: el primer valor `Some` crea la columna para las barras históricas (las posiciones desconocidas son `NaN`) y avanza `epoch`; los siguientes `Some` sobrescriben la posición en formación actual, `None` conserva el valor existente y una nueva barra en formación añade una posición desconocida. Las barras cerradas nunca se reescriben.

Una implementación mínima de `subscribe` sin ninguna runtime asíncrona:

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

Con este cargador instalado, `view.set_loader(Arc::new(DemoLoader)); view.load_latest(cx);` carga la primera página e inicia automáticamente la suscripción cuando la respuesta Latest tiene éxito con una serie no vacía. El hilo de flujo envía actualizaciones por el sink hasta que `unsubscribe` activa la marca de parada o `send` devuelve `RealtimeSinkClosed`.

## Cambio de símbolo y período

`switch_symbol(symbol, cx)` y `switch_period(period, cx)` requieren un cargador instalado con `set_loader`; sin él devuelven `false` y dejan la vista sin cambios. Cuando tienen éxito, la vista:

- avanza la generación para que se descarte cualquier respuesta en curso (sin reaparición de datos antiguos);
- reemplaza la serie inmediatamente por una `Series::new(symbol, period)` vacía: las barras antiguas desaparecen, no existe ningún modo de «conservar datos obsoletos hasta que llegue la nueva página»;
- reconstruye todos los indicadores contra la serie vacía;
- restablece la ventana de visualización al seguimiento automático en el borde derecho, borra la retícula y el estado transitorio de interacción y cierra cualquier diálogo de parámetros abierto;
- inicia la solicitud Latest para el nuevo símbolo o período.

No se expone ninguna API adicional para selectores de símbolos ricos; el anfitrión decide de dónde vienen los símbolos y los períodos y llama a estos dos métodos.

## Límites y trampas comunes

- **Los ticks no están alineados con intervalos.** `Series` nunca redondea la marca de tiempo de un tick a un límite de período. Alinea `ts` al inicio del intervalo aguas arriba; de lo contrario, un tick unos segundos después de empezar una barra de un minuto abrirá un segundo intervalo.
- **Respuestas obsoletas o desordenadas.** Respeta `generation` y `RequestTicket`; no sortees `apply_load_result` y no escribas los resultados directamente en `Series`. Las respuestas tardías tras un cambio son `Stale` por diseño. Las respuestas duplicadas o falsificadas sin solicitud en curso son `Ignored` sin efectos secundarios.
- **Empezar desde una serie vacía.** Usa `Series::new` con `set_data(series, cx)`, o empieza vacío y llama a `load_latest`. `set_data` restablece el controlador de carga a `Idle` manteniendo la generación monótona, así que una respuesta antigua en curso nunca puede aplicarse a los datos nuevos.
- **Los números no finitos y el volumen negativo se rechazan.** NaN o infinito en OHLCV, volumen negativo, incrementos de tick negativos y marcas de tiempo no crecientes se rechazan en lugar de repararse. Valida los datos del anfitrión antes de entregarlos a la biblioteca; las páginas Latest inválidas se manifiestan como un `Error` reintentable.
- **Zona horaria.** `Bar.ts` y `Tick.ts` siempre son milisegundos UTC; las zonas horarias solo afectan el texto mostrado y `TimeLabelContext.timezone`. Define un `ChartTimeZone` a nivel de gráfico (desplazamiento fijo, resolutor del host o IANA con la feature `iana-timezone`) y activa `show_timezone_suffix` en `DisplayOptions` para los sufijos del tooltip. Las etiquetas y los tooltips se resuelven por marca de tiempo, por lo que los cambios de horario y la hora repetida al volver al horario de invierno se muestran por barra; no hay alineación de barras a la hora local ni gestión de sesiones de negociación.
- **Las páginas antiguas se filtran por tiempo.** Una respuesta Older solo aporta barras estrictamente más antiguas que la barra más antigua actual. Si no vuelve nada más antiguo, `has_more_older` pasa a falso y no se antepone ninguna barra.
- **Sin feed, sin cliente de red y sin temporizadores.** La biblioteca nunca abre sockets, no sondea ni se vuelve a suscribir por sí misma. El anfitrión posee la conectividad, los reintentos de nivel de transporte (expónlos como `LoadError { retryable: true }` para poder usar el reintento integrado del cartel) y la implementación real de `subscribe`; la vista solo gestiona la sesión de suscripción cuando se implementa `DataLoader::subscribe`.

## Relacionado

- [Integración](embedding.md) — montaje de la vista y ciclo de vida de actualización del anfitrión.
- [Indicadores](indicators.md) — cómo se reconstruyen las instancias de indicador cuando cambian los datos de la serie.
- [Referencia de la API de View](api-view.md) — firmas agrupadas para los métodos de datos y carga.
