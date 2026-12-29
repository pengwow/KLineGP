---
title: Desarrollo local
description: Estructura del repositorio, comandos de verificación local, compilaciones de vistas previas, puertas de rendimiento, flujo del sitio de documentación y convenciones de commit.
---

# Desarrollo local

Esta página describe cómo trabajar en el repositorio: la estructura de crates y demos, los comandos de verificación local que reflejan CI, el flujo del sitio de documentación, cómo compilar las vistas previas, cómo ejecutar las puertas de rendimiento y las convenciones de commit utilizadas para los cambios.

## Estructura del repositorio

| Ruta | Rol |
|---|---|
| `crates/klinegp-core` | Núcleo de cálculo puro; no debe depender de GPUI. |
| `crates/klinegp-gpui` | Adaptador de GPUI 0.3: `KLineChartView`, el elemento personalizado, pintor, caché de texto y entrada. |
| `crates/klinegp` | Fachada unificada más `overlay_store`. |
| `demo/preview-web` | Vista previa estática de GPUI Web en su propio workspace de Cargo. |
| `demo/preview-tui-web` | Vista previa TUI de navegador en su propio workspace de Cargo, compilada desde `klinegp-tui` (con la característica `app`) a WebAssembly. |
| `demo/preview-desktop` | Vista previa de escritorio en su propio workspace de Cargo. |
| `demo/preview-data` | Datos de mercado sintéticos deterministas y el indicador `CHANNEL` compartidos por ambas vistas previas. |
| `docs/site` | Centro de documentación VitePress; subproyecto npm independiente sin archivos npm en la raíz del repositorio. |
| `scripts` | `bench_gate.sh`, `frame_gate.sh`, `fullview_gate.sh`, `bump_version.py`, `publish_crates.sh` y `p17b_workloads.sh`. |
| `.github/workflows` | Flujos de CI, Pages y release. |

## Comprobaciones locales

Ejecute estos comandos desde la raíz del repositorio antes de enviar cambios:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
cargo run --release -p klinegp-gpui --example basic_candles
```

Los cuatro primeros comandos reflejan el trabajo de CI; la ejecución de pruebas con funcionalidades cubre las pruebas de GPUI que necesitan `gpui-test-support`; el último comando abre el ejemplo de ventana real `basic_candles`.

## Pruebas y restricciones

- `klinegp-core` debe permanecer desacoplado de GPUI, impuesto por una guarda de dependencias de CI; solo se permite un `gpui 0.3.0` y se rechazan las versiones duplicadas; `gpui-test-support` es solo para pruebas.
- Las comprobaciones del sitio de documentación consisten en pruebas unitarias (incluida la guarda de i18n y contenido en `docs-content.test.mjs`), la comprobación del sitio (`check:site`) y las pruebas de navegador (`test:browser`, Playwright, que necesita un Chrome local); son scripts npm paralelos.
- Las pruebas de navegador usan la salida fusionada `_site`; `assemble` fusiona la compilación de la documentación con `demo/preview-web/dist` y `demo/preview-tui-web/dist`.
- Los dos comandos `cargo clippy` usan `-D warnings`; `cargo fmt --all -- --check` es una comprobación de formato y `cargo test` no deniega los avisos. Los mismos pasos se ejecutan de nuevo en el flujo de release.

## Sitio de documentación

El sitio de documentación en `docs/site` es un subproyecto npm independiente construido con `Node 22` y `VitePress 1.6.4`. Instale primero sus dependencias bloqueadas (`npm ci` dentro de `docs/site`) y luego use estos comandos desde la raíz del repositorio:

```sh
npm --prefix docs/site ci
npm --prefix docs/site run docs:dev
npm --prefix docs/site run docs:build
npm --prefix docs/site run test:unit
npm --prefix docs/site run test:browser
npm --prefix docs/site run assemble
npm --prefix docs/site run check:site
```

Para agregar una página al sitio de documentación:

1. Agregue el slug a `SECTIONS` en `docs/site/docs-map.mjs` manteniendo `allSlugs()` en un orden único.
2. Agregue Markdown isomorfo en los 8 directorios de idioma: el título y el H1 coinciden con el título de i18n, `description` no está vacío, las cantidades de vallas y bloques de código coinciden, y los enlaces relativos solo apuntan a slugs existentes.
3. Agregue el título a `site.guideTopics` en `.vitepress/theme/i18n/*.mjs` en el orden de `allSlugs()`.
4. Agregue los tokens de la página a `tests/unit/docs-content.test.mjs`.
5. Ejecute `test:unit`, `docs:build` y `test:browser`; las entradas de la página de inicio y las etiquetas de tema derivan de `UI`, por lo que las constantes de extremo a extremo no necesitan cambios.

## Compilaciones de vistas previas

- Vista previa de escritorio: `cargo run --manifest-path demo/preview-desktop/Cargo.toml`.
- Desarrollo independiente de las vistas previas web y TUI: `cd demo/preview-web && trunk serve` o `cd demo/preview-tui-web && trunk serve`, que necesitan Trunk `0.22.2`, `wasm-bindgen-cli 0.2.130`, el objetivo `wasm32-unknown-unknown` y Rust `1.100.0`. Las compilaciones de release son `trunk build --release --public-url /KLineGP/preview-web/` y `trunk build --release --public-url /KLineGP/preview-tui/`, con salidas en el `dist/` de cada demo (no se confirman).
- Para verificar la página de inicio de la documentación y el iframe del mismo origen, use el flujo de fusión unificado `_site`; no ejecute los servidores de desarrollo de VitePress y Trunk al mismo tiempo.

## Puertas de rendimiento

Las líneas base de cargas de trabajo fijas las generan los scripts y Git las ignora en `docs/benchmarks/`. Solo pueden actualizarse en la máquina de línea base fija después de un cambio de máquina, sistema operativo o hardware.

```sh
# Update baselines (only on the fixed machine after an OS or hardware change)
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

La regla P7/P8/P10 es un umbral de regresión `15%` P95; consulte [Rendimiento](performance.md) y `docs/benchmark.md` para las definiciones completas. P8 y P10 necesitan una sesión GUI desbloqueada.

## Commit y colaboración

- Use prefijos Conventional Commit (`feat`, `fix`, `docs`, `refactor`, `test`, `chore`) y divida los cambios en 2 a 4 commits lógicos.
- Los registros de ingeniería solo locales (notas de planificación, decisiones de arquitectura, notas de investigación y archivos de línea base específicos de la máquina) no se confirman; los archivos publicados como `docs/site/**` van a Git.
- El flujo de release y el incremento de versión se describen en `docs/releasing.md` y `CHANGELOG.md`; no hay un acuerdo de colaboradores separado, por lo que el README y CI son la referencia.

## Límites

- Las pruebas y puertas locales dependen del entorno fijo `macOS arm64`.
- Las pruebas de navegador necesitan un Chrome local y la salida fusionada.
- Las dependencias Node del sitio de documentación se usan solo en tiempo de compilación.

## Relacionado

- [Primeros pasos](getting-started.md) — instalar el crate y abrir una primera ventana.
- [Entorno y plataformas](environment.md) — requisitos de cadena de herramientas, indicadores de funcionalidades y herramientas de construcción.
- [Rendimiento](performance.md) — cargas de trabajo de las puertas y la regla 15% P95.
- [Ejemplos y recetas](examples.md) — ejemplos ejecutables y recetas para el anfitrión.
- [Capacidades](capabilities.md) — la superficie de funcionalidades y los límites globales.
- [`CHANGELOG.md`](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) — historial de versiones.
- [`docs/benchmark.md`](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md) — notas completas de benchmark.
- [`docs/releasing.md`](https://github.com/pengwow/KLineGP/blob/main/docs/releasing.md) — flujo de release.
- [`demo/preview-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) — guía de la vista previa web.
 - [`demo/preview-tui-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-tui-web/README.md) — guía de la vista previa TUI del navegador.
- [`demo/preview-desktop/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — guía de la vista previa de escritorio.
