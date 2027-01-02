---
title: Entorno y plataformas
description: Requisitos de versión de la cadena de herramientas y GPUI, plataformas verificadas, indicadores de funcionalidades, requisitos de navegador de la vista previa web y herramientas de construcción.
---

# Entorno y plataformas

Esta página reúne los requisitos de entorno para usar y compilar KLineGP: las versiones fijadas de Rust y GPUI, las plataformas realmente verificadas, los indicadores de funcionalidades opcionales, los requisitos de navegador para la vista previa web y las herramientas de construcción que usan el sitio de documentación y las vistas previas.

## Cadena de herramientas y versiones de dependencias

- Rust `1.101.0` está fijado por `rust-toolchain.toml`, con edition 2024 y los componentes rustfmt y clippy incluidos.
- GPUI está fijado exactamente: `gpui = "=0.3.0"`. Un anfitrión que dependa directamente de la biblioteca de gráficos debe usar la misma versión de GPUI.
- Un anfitrión de ventana nativa también necesita `gpui_platform` fijado a `=0.3.0` con el mismo conjunto de funcionalidades que los ejemplos del repositorio: `default-features = false` y funcionalidades `["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"]`.
- Las guardas de dependencias de CI imponen que el árbol de dependencias de `klinegp-core` no contiene gpui, que hay un solo `gpui 0.3.0` y que no existe ninguna versión duplicada de gpui.

## Dependencias

Para un anfitrión que depende de la fachada y abre una ventana nativa, el bloque de dependencias es así:

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }
```

Los anfitriones que solo necesitan datos, indicadores y construcción de escenas pueden depender de `klinegp-core` sin GPUI y sin anfitrión de ventana nativa.

## Plataformas y sesiones de escritorio

- Las comprobaciones de lanzamiento y la publicación en crates.io se ejecutan en Linux x86_64 (`ubuntu-latest`) con las mismas comprobaciones de formato, clippy, pruebas del workspace, pruebas headless de GPUI, guardias de dependencias y documentación que la puerta principal de CI; la verificación de ventanas reales y las líneas base de rendimiento siguen limitadas a `macOS arm64`.
- La compuerta principal de CI (`fmt-clippy-tests-deps`) se ejecuta en Linux x86_64 (`ubuntu-latest`): `cargo fmt --all -- --check`, clippy para el workspace y para `klinegp-gpui` con `gpui-test-support`, `cargo test --workspace --all-targets`, los objetivos de prueba headless de GPUI con `gpui-test-support`, las guardas de dependencias y las pruebas unitarias del script de release.
- La CI incluye además una matriz multiplataforma para Linux x86_64 (`ubuntu-latest`) y Windows x86_64 (`windows-latest`): `cargo check --workspace --all-targets`, `cargo test -p klinegp-core --all-targets` y pruebas headless con `cargo test -p klinegp-gpui --features gpui-test-support` (el mismo conjunto de objetivos headless de GPUI que la compuerta principal).
- El ejecutor de Linux instala las dependencias de compilación de GPUI `build-essential`, `pkg-config`, `libfontconfig-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libxcb1-dev`, `libxkbcommon-x11-dev`, `libx11-xcb-dev`, `libxcb-randr0-dev`, `libxcb-xfixes0-dev`, `libvulkan1` y `mesa-vulkan-drivers`; el ejecutor de Windows usa las herramientas MSVC C++ y el SDK de Windows preinstalados.
- Las ventanas reales y las puertas de rendimiento no se ejecutan en Linux/Windows.
- Los ejemplos de ventana real y las puertas de rendimiento P8/P10 requieren una sesión de escritorio iniciada y desbloqueada.
- Los números medidos en ejecutores de CI alojados no se pueden comparar directamente con las líneas base de máquina fija.

## Indicadores de funcionalidades

| Funcionalidad | Efecto | Predeterminado |
|---|---|---|
| `gpui-test-support` | Solo para pruebas: habilita el soporte de GPUI `TestAppContext` a través de `gpui/test-support`. | Desactivado; nunca forma parte del árbol de dependencias de producción. |
| `p17-present-probe` | Sonda de diagnóstico opcional de intervalo de fotograma present/vsync de P17A; habilita `gpui/profiler`. | Desactivado; no lo habilitan las puertas P7/P8/P10 y no cambia la salida de producción ni de las puertas. |

## Entorno de la vista previa web

- La vista previa web es una compilación estática de GPUI Web para `wasm32-unknown-unknown`.
- Se dirige a navegadores de escritorio que admitan `WebGPU` o `WebGL2`.
- Todos los datos de mercado son datos sintéticos deterministas; la vista previa no necesita backend ni clave de API.
- La primera pantalla solo muestra un póster; tras hacer clic en lanzar, el script de vista previa y el WASM se cargan bajo demanda.
- El modo incrustado `?embed=1&lang=en|zh` oculta la barra superior original y fija un viewport lógico de `1280×596`.
- Por debajo de 960 px o con un puntero grueso, la terminal de la página de inicio de la documentación y la vista previa integrada cambian al diseño táctil; la Demo completa en sí no tiene diseño táctil y está en `/preview-web/`.

## Herramientas de construcción

- El sitio de documentación usa `Node 22` y `VitePress 1.6.4` solo en tiempo de compilación. La raíz del repositorio no tiene `package.json` ni `node_modules`, y Node nunca entra en el tiempo de ejecución ni en el grafo de dependencias de Cargo.
- Compilar la vista previa web necesita el objetivo `wasm32-unknown-unknown`, `Trunk 0.22.2` y `wasm-bindgen-cli 0.2.130`, alineados con `Cargo.lock`.
- La vista previa de escritorio es un workspace de Cargo independiente, iniciado con `cargo run --manifest-path demo/preview-desktop/Cargo.toml`.

## Entorno de línea base de rendimiento

Las puertas de regresión usan una máquina de línea base fija `macOS arm64` (`Apple M4`) y la regla `15%` P95: una puerta bloquea cuando el P95 actual supera el P95 de línea base multiplicado por 1.15. Las definiciones completas de medición están en [Rendimiento](performance.md) y en `docs/benchmark.md` del repositorio.

## Límites

- Las comprobaciones de lanzamiento se ejecutan en Linux x86_64 (`ubuntu-latest`); la verificación de ventanas reales y rendimiento sigue limitada a `macOS arm64`, y la CI de Linux/Windows no representa verificación de ventanas reales ni rendimiento.
- La vista previa web se dirige a navegadores de escritorio y no promete ningún SLA móvil o táctil.
- La primera carga del WASM es relativamente grande, por lo que una red lenta puede tardar un tiempo notable.

## Relacionado

- [Primeros pasos](getting-started.md) — instalar el crate y compilar la primera ventana.
- [Rendimiento](performance.md) — cargas de trabajo, la regla 15% P95 y los comandos de puerta.
- [Demo web](web-demo.md) — la vista previa en el navegador y el modo incrustado.
- [Desarrollo local](local-development.md) — comprobaciones locales, compilaciones de vista previa y comandos del sitio de documentación.
- [Versiones y compatibilidad](migration.md) — historial de versiones y notas de compatibilidad.
