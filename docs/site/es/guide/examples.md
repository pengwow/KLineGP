---
title: Ejemplos y recetas
description: Índice de ejemplos ejecutables y recetas copiables para carga de datos, Overlays, indicadores personalizados, eventos, temas y exportación SVG.
---

# Ejemplos y recetas

Esta página indexa los ejemplos ejecutables del repositorio y reúne recetas breves y copiables para tareas comunes del anfitrión. Los ejemplos se encuentran en `crates/klinegp-gpui/examples/` y suelen lanzarse con `cargo run --release -p klinegp-gpui --example <name>` (omita `--release` para depuración en desarrollo). Se ejecutan por completo con datos sintéticos deterministas; ninguno se conecta a un feed de mercado ni implementa un terminal de trading.

## Índice de ejemplos

| Ejemplo | Qué muestra | Banderas comunes y notas |
|---|---|---|
| `basic_candles` | Punto de entrada de ventana real con 100.000 barras sintéticas de un minuto. | Admite `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check`, `--frame-bench` (puerta de fotograma en ventana real P8) y otros modos. |
| `loader_demo` | Carga asíncrona de historial con `DataLoader`, paginación automática y reintento tras fallo. | `--delay-ms`, `--run-secs`, `--auto-retry`. |
| `realtime_feed` | Envíos de ticks en tiempo real a 100 tick/s de datos sintéticos. | `--duration-secs`, `--ticks-per-sec`. |
| `p6_overlay_demo` | Dibujo y edición de Overlays. | `basic_candles --p6-demo --showcase` es la combinación de demostración. |
| `custom_indicator` | Indicador personalizado en tiempo de compilación más pequeño (`HighLowChannelDef` / `CHANNEL`, ventana predeterminada 20, rango 2–240). | `cargo run -p klinegp-gpui --example custom_indicator`. |
| `p0_spike` | Sonda GPUI temprana autocontenida para 100.000 velas sintéticas; no llama a la API pública de la biblioteca y no es código de producción. | `--autodrive`, `--probes`. |
| `p7_bench` | Benchmark sin conexión de construcción de escena de núcleo puro (P7). | `--json`, `--write-baseline`, `--baseline`. |
| `p8_scale_bench` | Sonda de estrés de escena sin interfaz de 1M barras (no conectada a las puertas de CI). | `--json`, `--write-baseline`, `--baseline` opcional. |
| `p10_fullview_bench` | Benchmark de trabajo de fotograma de vista completa de 1M (P10). | `--present-probe` requiere la funcionalidad `p17-present-probe`. |
| `p17b_workloads` | Cargas de trabajo complementarias de ventana real: zoom, tiempo real y ancho. | `--workload` con `zoom`, `realtime` o `wide`. |
| `realtime_subscription` | Demostración en ventana real de `DataLoader::subscribe` tras `set_loader` + `load_latest`, envíos `RealtimeUpdate::Bar`, llamadas a `stop_realtime` e impresión de transiciones `RealtimeStatusChanged` mediante `subscribe_chart_events`. | `--run-secs`, `--interval-ms`; termina solo tras unos segundos. |
| `showcase_0_3` | Recorrido por las capacidades del anfitrión 0.3 en ventana real: `Period` personalizado (`PeriodSpec`/`PeriodUnit`), suscripción de ticks con `restart_realtime`/`stop_realtime`, `SymbolMeta` mediante `set_symbol_meta`, `create_overlay`/`remove_overlay`, `create_indicator_pane` con altura/maximización/eliminación de paneles, interruptores de zoom/scroll, `push_bar` y recuento de eventos `RealtimeStatusChanged`, `PanesChanged`, `ViewportAction`, `CandleBarClicked` y `PaneDividerDragged`. | Termina solo tras unos cinco segundos e imprime registros `[showcase-0.3]`. Sin acceso a la red. |
| `custom_extensions_0_4` | Dos `KLineChartView` que comparten un `IndicatorCatalog`: estilos por salida, dibujo `Step`/`Band`, instantáneas de indicadores, eventos de atajos personalizados, filtrado por lotes de dibujos y formato de números grandes. | `cargo run -p klinegp-gpui --example custom_extensions_0_4`; usa datos sintéticos integrados; enfoca un gráfico antes de pulsar `b` / `Ctrl+C`. |

Tenga en cuenta que la puerta de regresión P8 ejecuta la carga de trabajo de ventana real `basic_candles --frame-bench`; `p8_scale_bench` es una sonda de estrés de escena sin interfaz de 1M barras independiente y no está conectada a las puertas de CI.

## Recetas

Los fragmentos siguientes son esbozos del lado del anfitrión: `view` es un `KLineChartView` creado con un `ChartConfig` dentro de una entidad GPUI, `cx` es su contexto, y `loaded_series` / `tick` son variables ilustrativas. Las firmas coinciden con el código fuente del crate; la semántica completa de datos está en [Integración de datos](data-integration.md).

### 1. Inicio con serie vacía, inyección de datos y ticks

```rust
let series = Series::new("DEMO", Period::Min1);
// Create the view from an empty Series; replace it when data arrives.
view.set_data(loaded_series, cx);
// Realtime tick: a valid update only marks the view dirty and never calls cx.notify();
// the host triggers the redraw after applying the tick.
let outcome = view.push_tick(tick)?;
cx.notify();
```

`Series::new("DEMO", Period::Min1)` crea una serie vacía, `set_data` intercambia la serie cargada y `tick` es un valor `Tick`. `push_tick` devuelve `Result<TickOutcome, SeriesError>`; las actualizaciones válidas solo marcan la vista como sucia (dirty), por lo que el anfitrión llama a `cx.notify()` después de aplicar el tick.

### 2. Guardar y restaurar Overlays

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

`serialize_overlays` y `deserialize_overlays` provienen de la fachada `overlay_store` (reexportada por el crate `klinegp`) y envuelven la lista en un documento versionado con `OVERLAY_FORMAT_VERSION = 2`. `serialize_overlays` escribe v2; `deserialize_overlays` acepta las versiones `1` y `2` (`1..=2`) y convierte los datos v1 a v2 en el siguiente guardado. `replace_overlays` valida toda la lista antes de reemplazarla, por lo que un sobre o un Overlay inválido deja intacto el estado actual del gráfico.

### 3. Registrar y crear un indicador personalizado

```rust
view.register_indicator(Arc::new(HighLowChannelDef))
    .expect("valid custom indicator definition");
let id = view
    .create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered indicator");
```

`register_indicator` almacena la definición en el registro de esta vista y rechaza ids duplicados o metadatos inválidos; `create_registered_indicator` construye una instancia en el panel indicado y devuelve su `IndicatorId`. La implementación de `HighLowChannelDef` se muestra en [Indicadores personalizados](custom-indicators.md) y en `examples/custom_indicator.rs`.

### 4. Suscribirse a eventos del gráfico

```rust
let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::VisibleRangeChanged { bar_count, .. } = event {
        println!("bars: {bar_count}");
    }
});
view.unsubscribe_chart_events(subscription);
```

`subscribe_chart_events` agrega una devolución de llamada y devuelve un `ChartEventSubscriptionId` que `unsubscribe_chart_events` acepta de vuelta. Las devoluciones de llamada se ejecutan de forma síncrona y no deben modificar la vista; consulte [Eventos](events.md) para todas las variantes de evento y su orden.

### 5. Sobrescrituras de tema y formateadores

```rust
let overrides = ThemeOverrides {
    up: Some(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF }),
    ..ThemeOverrides::new()
};
view.set_theme_overrides(overrides, cx);
```

`ThemeOverrides` solo transporta los tokens que desea cambiar; `..ThemeOverrides::new()` deja todos los demás tokens en el tema base. `set_theme_overrides` devuelve `false` cuando el valor es igual. `set_tick_formatters` y `set_tooltip_formatter` aceptan `AxisTickFormatters` y `TooltipFormatter`; consulte [Ejes y formato](axes-and-formatting.md) y [Temas y apariencia](theming.md).

### 6. Exportar SVG, cambiar estilo y tema

```rust
let svg = view
    .export_svg(&SvgExportOptions::default())
    .expect("rendered scene");
std::fs::write("chart.svg", svg).expect("write svg");
view.set_chart_style(ChartStyle::CandleStroke, cx);
view.toggle_theme(cx);
```

`export_svg` convierte la escena pintada más recientemente en una cadena SVG independiente y devuelve `SvgExportError::NotRendered` antes del primer dibujo. `set_chart_style` cambia la forma del gráfico principal y `toggle_theme` alterna entre los temas base oscuro y claro; ninguno reconstruye la entidad ni descarta datos.

## Límites

- Los ejemplos usan solo datos sintéticos deterministas; no son un feed de mercado en tiempo real ni un terminal de trading.
- Los ejemplos de benchmark sirven a puertas de regresión locales del repositorio, no a comparaciones entre bibliotecas.
- Solo los ejemplos de ventana real y las puertas P8/P10 requieren una sesión de escritorio disponible (y líneas base de máquina fija); `p7_bench` y `p8_scale_bench` son sin interfaz y no necesitan sesión de escritorio.

## Relacionado

- [Primeros pasos](getting-started.md) — instalar el crate y abrir una primera ventana.
- [Integración de datos](data-integration.md) — semántica completa de `Series`, `DataLoader` y `Tick`.
- [Indicadores personalizados](custom-indicators.md) — la definición completa de `HighLowChannelDef`.
- [Dibujo y Overlays](overlays.md) — creación, edición y persistencia de Overlays.
- [Temas y apariencia](theming.md) — tokens de tema y sobrescrituras.
- [Eventos](events.md) — suscripción a eventos y variantes.
- [Referencia de la API de View](api-view.md) — lista de métodos y tipos de retorno.
