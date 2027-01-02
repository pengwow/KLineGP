---
title: Primeros pasos
description: Instala KLineGP, usa las versiones fijadas de Rust y GPUI, crea la primera ventana o gráfico de terminal y explora los ejemplos.
---

# Primeros pasos

KLineGP es un motor de gráficos financieros nativo de Rust de alto rendimiento, con renderizado para GPUI y terminal TUI. Es una biblioteca que se integra en tu propia aplicación: el anfitrión posee la ventana o terminal, los datos y el diseño, mientras que KLineGP proporciona la vista del gráfico, los indicadores, las herramientas de dibujo y la construcción de la escena.

El espacio de trabajo contiene seis crates:

- `klinegp`: la fachada unificada. Reexporta las capas core y GPUI y ofrece persistencia de Overlay en JSON con versiones.
- `klinegp-core`: el núcleo de cálculo puro: datos, coordenadas, indicadores, herramientas de dibujo y construcción de escenas. No depende de GPUI y puede usarse por sí solo para datos, indicadores y escenas.
- `klinegp-agg`: el crate independiente de agregación de ticks a OHLCV: entrada `TradeTick`, cubos multiperiodo `Period`, límites de calendario opcionales con zona horaria/DST e historial sembrado. Solo depende de `klinegp-core` y no tiene dependencia de GPUI, TUI ni red; consulta [Agregación de ticks](aggregation.md).
- `klinegp-gpui`: el adaptador de GPUI 0.3: preparación fuera de pantalla, pintura, caché de texto y adaptación de entrada.
- `klinegp-tui`: el rasterizador ratatui para las escenas core compartidas, con paletas truecolor/256/16/mono y geometría de subceldas Braille; la característica opcional `app` ofrece el estado de terminal independiente de la plataforma, las acciones de teclado y la reproducción de ticks sintéticos al CLI nativo y a la demo del navegador.
- `klinegp-cli`: el bucle de terminal nativo instalado como binario `klinegp`, con entrada CSV/sintética e instantáneas `--once` / `--ansi`.

## Requisitos

- **Rust 1.101.0**: el repositorio fija la cadena de herramientas en [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml), usa la edición 2024 e incluye rustfmt y clippy.
- **GPUI 0.3.0, exactamente**: un anfitrión que dependa directamente de la biblioteca de gráficos debe usar el mismo `gpui 0.3.0` que `klinegp-gpui`; fíjalo con `gpui = "=0.3.0"`.
- **Una sesión de escritorio**: los ejemplos de ventana real requieren una sesión de escritorio disponible.

## Instalación

KLineGP está publicado en [crates.io](https://crates.io/crates/klinegp) con licencia Apache-2.0. Añade la fachada y la dependencia de GPUI correspondiente al `Cargo.toml` de tu anfitrión:

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

Para trabajar con datos, indicadores y construcción de escenas sin GPUI, depende solo de `klinegp-core`:

```toml
[dependencies]
klinegp-core = "0.10.0"
```

Para la agregación de ticks a OHLCV independiente de los renderizadores, depende de `klinegp-agg = "0.10.0"`; activa su feature `iana-timezone` cuando los cubos de calendario deban seguir zonas IANA y reglas DST. Consulta [Agregación de ticks](aggregation.md).

Referencia de la API: [docs.rs/klinegp](https://docs.rs/klinegp), [docs.rs/klinegp-core](https://docs.rs/klinegp-core) y [docs.rs/klinegp-agg](https://docs.rs/klinegp-agg). Historial de versiones: [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

## La primera ventana

Un anfitrión mínimo construye una `Series` a partir de unos cuantos `Bar` válidos, crea el gráfico dentro de `gpui_platform::application()` y lo monta en una entidad anfitriona que implementa `Render`. Las marcas de tiempo de las barras están en milisegundos UTC y aumentan estrictamente; cada barra debe cumplir `high >= max(open, close)`, `low <= min(open, close)` y `volume >= 0`:

```rust
use gpui::{
    Bounds, Context, Entity, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use klinegp_core::{Bar, Period, Series, Theme};
use klinegp_gpui::{ChartConfig, KLineChartView};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl Render for ChartHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}

fn main() {
    // ts in UTC milliseconds, strictly increasing; high >= max(open, close), low <= min(open, close), volume >= 0.
    let bars = [
        Bar { ts: 1_704_067_200_000, open: 100.0, high: 101.2, low: 99.4, close: 100.8, volume: 1_200.0 },
        Bar { ts: 1_704_067_260_000, open: 100.8, high: 102.0, low: 100.1, close: 101.5, volume: 980.0 },
        Bar { ts: 1_704_067_320_000, open: 101.5, high: 101.9, low: 100.6, close: 101.0, volume: 1_450.0 },
    ];
    let series = Series::from_closed("DEMO", Period::Min1, bars).expect("valid bars");

    gpui_platform::application().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(960.0), px(600.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_window, cx| {
                // Hand the series and single-pane config to the view and mount it in the Render host.
                let chart = cx.new(|cx| {
                    KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
                });
                cx.new(|_cx| ChartHost { chart })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
```

Una ventana nativa real también necesita `gpui_platform` fijado a la misma versión con las características que usan los ejemplos: `gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }`. Los ejemplos de `klinegp-gpui` importan de `klinegp_core` y `klinegp_gpui`; un anfitrión que depende de la fachada `klinegp` importa los mismos tipos desde `klinegp`. Para el punto de entrada completo de ventana real (barra de título, datos sintéticos y modos de CLI), consulta [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) y ejecútalo con `cargo run --release -p klinegp-gpui --example basic_candles`.

## Compilación y pruebas

Desde la raíz del repositorio:

```sh
# Compile checks and full tests
cargo check --workspace
cargo test --workspace --all-targets

# Full test suite with GPUI test support
cargo test -p klinegp-gpui --features gpui-test-support --tests

# Run a real-window example
cargo run --release -p klinegp-gpui --example basic_candles
```

## Ejemplos

Los ejemplos ejecutables están en `crates/klinegp-gpui/examples/`. Ejecuta cualquiera de ellos con `cargo run --release -p klinegp-gpui --example <name>`; la sección anterior ejecuta `basic_candles`.

| Ejemplo | Propósito | Comando |
| --- | --- | --- |
| [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) | Punto de entrada con ventana real; también ofrece modos como `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check` y `--frame-bench`. | `cargo run --release -p klinegp-gpui --example basic_candles` |
| [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) | Carga asíncrona del historial, paginación automática y reintento tras fallos. | `cargo run --release -p klinegp-gpui --example loader_demo` |
| [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) | Envío de ticks en tiempo real. | `cargo run --release -p klinegp-gpui --example realtime_feed` |
| [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) | Dibujo y edición de Overlays. | `cargo run --release -p klinegp-gpui --example p6_overlay_demo` |
| [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) | El indicador personalizado en Rust en tiempo de compilación más pequeño. | `cargo run --release -p klinegp-gpui --example custom_indicator` |
| [`p0_spike`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p0_spike.rs) | Prototipo inicial y validación. | `cargo run --release -p klinegp-gpui --example p0_spike` |
| [`p7_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs) | Referencia sin conexión de construcción de escena sobre el core puro. | `cargo run --release -p klinegp-gpui --example p7_bench` |
| [`p8_scale_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p8_scale_bench.rs) | Ejemplo de carga de trabajo a escala de 100k. | `cargo run --release -p klinegp-gpui --example p8_scale_bench` |
| [`p10_fullview_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs) | Referencia de vista completa de 1M. | `cargo run --release -p klinegp-gpui --example p10_fullview_bench` |
| [`p17b_workloads`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p17b_workloads.rs) | Ejemplo correspondiente a los scripts de carga complementarios. | `cargo run --release -p klinegp-gpui --example p17b_workloads` |

## Próximos pasos

- [Integración](embedding.md): monta `KLineChartView` en un anfitrión de GPUI, elige un diseño, inyecta datos y conecta eventos y la persistencia de Overlay.
- [Integración de datos](data-integration.md): alimenta el gráfico con `Series`, `DataLoader` y `Tick`, envía ticks y cambia de símbolo o periodo.
- [Indicadores personalizados](custom-indicators.md): implementa, registra y configura indicadores personalizados en Rust en tiempo de compilación.
- [Capacidades](capabilities.md): carga de datos, estilos de gráfico, indicadores, Overlays, ejes, eventos y los límites actuales.
- [Demo web](web-demo.md): la vista previa en el navegador y cómo ejecutarla localmente.
- <a href="../../preview-web/" target="_blank" rel="noopener">Demo web completa</a>: la vista previa completa con el encabezado de GPUI y sus propios controles.
