---
title: Primeros pasos
description: Instala KLineGP 0.1.0, usa las versiones fijadas de Rust y GPUI y ejecuta los primeros ejemplos.
---

# Primeros pasos

KLineGP es un motor de gráficos de velas K nativo de Rust para aplicaciones de escritorio creadas con GPUI. Es una biblioteca que se integra en tu propia aplicación: el anfitrión posee la ventana, los datos y el diseño, mientras que KLineGP proporciona la vista del gráfico, los indicadores, las herramientas de dibujo y la construcción de la escena.

El espacio de trabajo contiene tres crates:

- `klinegp`: la fachada unificada. Reexporta las capas core y GPUI y ofrece persistencia de Overlay en JSON con versiones.
- `klinegp-core`: el núcleo de cálculo puro: datos, coordenadas, indicadores, herramientas de dibujo y construcción de escenas. No depende de GPUI y puede usarse por sí solo para datos, indicadores y escenas.
- `klinegp-gpui`: el adaptador de GPUI 0.3: preparación fuera de pantalla, pintura, caché de texto y adaptación de entrada.

## Requisitos

- **Rust 1.100.0**: el repositorio fija la cadena de herramientas en [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml), usa la edición 2024 e incluye rustfmt y clippy.
- **GPUI 0.3.0, exactamente**: un anfitrión que dependa directamente de la biblioteca de gráficos debe usar el mismo `gpui 0.3.0` que `klinegp-gpui`; fíjalo con `gpui = "=0.3.0"`.
- **Una sesión de escritorio**: los ejemplos de ventana real requieren una sesión de escritorio disponible.

## Instalación

KLineGP `0.1.0` está publicado en [crates.io](https://crates.io/crates/klinegp) con licencia Apache-2.0. Añade la fachada y la dependencia de GPUI correspondiente al `Cargo.toml` de tu anfitrión:

```toml
[dependencies]
klinegp = "0.1.0"
gpui = "=0.3.0"
```

Para trabajar con datos, indicadores y construcción de escenas sin GPUI, depende solo de `klinegp-core`:

```toml
[dependencies]
klinegp-core = "0.1.0"
```

Referencia de la API: [docs.rs/klinegp](https://docs.rs/klinegp) y [docs.rs/klinegp-core](https://docs.rs/klinegp-core). Historial de versiones: [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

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

- [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs): el punto de entrada con ventana real; también ofrece modos de CLI como `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check` y `--frame-bench`.
- [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs): carga de historial y paginación automática.
- [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs): ticks en tiempo real.
- [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs): dibujo y edición de Overlay.
- [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs): el ejemplo mínimo ejecutable de un indicador personalizado en Rust en tiempo de compilación.

## Próximos pasos

- [Integración](embedding.md): monta `KLineChartView` en un anfitrión de GPUI, elige un diseño, inyecta datos y conecta eventos y la persistencia de Overlay.
- [Capacidades](capabilities.md): carga de datos, estilos de gráfico, indicadores, Overlays, ejes, eventos y los límites actuales.
- [Demo web](web-demo.md): la vista previa en el navegador y cómo ejecutarla localmente.
- <a href="../../preview-web/" target="_blank" rel="noopener">Demo web completa</a>: la vista previa completa con el encabezado de GPUI y sus propios controles.
