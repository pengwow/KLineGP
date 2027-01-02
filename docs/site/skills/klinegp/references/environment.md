# Environment & Platforms

This page collects the environment requirements for using and building KLineGP: the pinned Rust and GPUI versions, the platforms that are actually verified, optional feature flags, browser requirements for the Web preview and the build tooling used by the docs site and previews.

## Toolchain and dependency versions

- Rust `1.101.0` is pinned by `rust-toolchain.toml`, with edition 2024 and the rustfmt and clippy components included.
- GPUI is pinned exactly: `gpui = "=0.3.0"`. A host that depends on the chart library directly must use the same GPUI version.
- A native window host also needs `gpui_platform` pinned to `=0.3.0` with the same feature set as the repository examples: `default-features = false` and features `["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"]`.
- CI dependency guards enforce that the `klinegp-core` dependency tree contains no gpui, that there is a single `gpui 0.3.0`, and that no duplicate gpui version exists.

## Dependencies

For a host that depends on the facade and opens a native window, the dependency block looks like this:

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }
```

Hosts that only need data, indicators and scene construction can depend on `klinegp-core` without GPUI and without the native window host.

## Platforms and desktop sessions

- Release checks and crates.io publication run on Linux x86_64 (`ubuntu-latest`) with the same format, clippy, workspace test, GPUI headless test, dependency guard and docs checks as the primary CI gate; real-window verification and performance baselines remain macOS arm64 only.
- The primary CI gate (`fmt-clippy-tests-deps`) runs on Linux x86_64 (`ubuntu-latest`): `cargo fmt --all -- --check`, clippy for the workspace and for `klinegp-gpui` with `gpui-test-support`, `cargo test --workspace --all-targets`, the GPUI `gpui-test-support` headless test targets, the dependency guards and the release-script unit tests.
- CI also runs a cross-platform matrix for Linux x86_64 (`ubuntu-latest`) and Windows x86_64 (`windows-latest`): `cargo check --workspace --all-targets`, `cargo test -p klinegp-core --all-targets`, and headless tests with `cargo test -p klinegp-gpui --features gpui-test-support` (the same GPUI headless target set as the primary gate).
- The Linux runner installs the GPUI build dependencies `build-essential`, `pkg-config`, `libfontconfig-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libxcb1-dev`, `libxkbcommon-x11-dev`, `libx11-xcb-dev`, `libxcb-randr0-dev`, `libxcb-xfixes0-dev`, `libvulkan1` and `mesa-vulkan-drivers`; the Windows runner uses the pre-installed MSVC C++ tools and Windows SDK.
- Real windows and performance gates do not run on Linux/Windows.
- Real-window examples and the P8/P10 performance gates require a logged-in, unlocked desktop session.
- Numbers measured on hosted CI runners cannot be compared directly with fixed-machine baselines.

## Feature flags

| Feature | Effect | Default |
|---|---|---|
| `gpui-test-support` | Test-only: enables GPUI `TestAppContext` support through `gpui/test-support`. | Off; never part of the production dependency tree. |
| `p17-present-probe` | Optional P17A present/vsync frame-interval diagnostic probe; enables `gpui/profiler`. | Off; not enabled by the P7/P8/P10 gates and does not change production or gate output. |

## Web preview environment

- The Web preview is a static GPUI Web build for `wasm32-unknown-unknown`.
- It targets desktop browsers that support `WebGPU` or `WebGL2`.
- All market data is deterministic synthetic data; the preview needs no backend and no API key.
- The first screen shows only a poster; after clicking launch, the preview script and WASM load on demand.
- Embed mode `?embed=1&lang=en|zh` hides the original top bar and fixes a `1280×596` logical viewport.
- Below 960 px or with a coarse pointer, the documentation homepage terminal and embedded preview switch to the touch layout; the full Demo itself has no touch layout and lives at `/preview-web/`.

## Build tooling

- The documentation site uses `Node 22` and `VitePress 1.6.4` at build time only. The repository root has no `package.json` or `node_modules`, and Node never enters the runtime or the Cargo dependency graph.
- Building the Web preview needs the `wasm32-unknown-unknown` target, `Trunk 0.22.2` and `wasm-bindgen-cli 0.2.130`, aligned with `Cargo.lock`.
- The desktop preview is an independent Cargo workspace, started with `cargo run --manifest-path demo/preview-desktop/Cargo.toml`.

## Performance baseline environment

The regression gates use a fixed `macOS arm64` baseline machine (`Apple M4`) and the `15%` P95 rule: a gate blocks when the current P95 is above the baseline P95 multiplied by 1.15. The complete measurement definitions are in [Performance](https://pengwow.github.io/KLineGP/guide/performance.html) and in the repository's `docs/benchmark.md`.

## Limits

- Release checks run on Linux x86_64 (`ubuntu-latest`); real-window and performance verification remain limited to `macOS arm64`, and Linux/Windows CI does not represent real-window or performance verification.
- The Web preview targets desktop browsers and promises no mobile or touch SLA.
- The first WASM load is relatively large, so a slow network can take noticeable time.

## Related

- [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) — install the crate and build the first window.
- [Performance](https://pengwow.github.io/KLineGP/guide/performance.html) — workloads, the 15% P95 rule and gate commands.
- [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html) — the browser preview and the embedded mode.
- [Local Development](https://pengwow.github.io/KLineGP/guide/local-development.html) — local checks, preview builds and docs site commands.
- [Versions & Compatibility](https://pengwow.github.io/KLineGP/guide/migration.html) — version history and compatibility notes.

---

Source: https://pengwow.github.io/KLineGP/guide/environment.html
