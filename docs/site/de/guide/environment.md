---
title: Umgebung & Plattformen
description: Toolchain- und GPUI-Versionsanforderungen, verifizierte Plattformen, Feature-Flags, Browseranforderungen der Web-Vorschau und Build-Werkzeuge.
---

# Umgebung & Plattformen

Diese Seite sammelt die Umgebungsanforderungen für die Nutzung und den Build von KLineGP: die festgelegten Rust- und GPUI-Versionen, die tatsächlich verifizierten Plattformen, optionale Feature-Flags, Browseranforderungen für die Web-Vorschau und die Build-Werkzeuge für Dokumentationssite und Vorschauen.

## Toolchain und Abhängigkeitsversionen

- Rust `1.101.0` wird durch `rust-toolchain.toml` festgelegt, mit edition 2024 sowie rustfmt und clippy.
- GPUI wird exakt festgelegt: `gpui = "=0.3.0"`. Ein Host, der direkt von der Chart-Bibliothek abhängt, muss dieselbe GPUI-Version verwenden.
- Ein natives Fenster-Host braucht außerdem `gpui_platform`, festgelegt auf `=0.3.0` mit derselben Feature-Menge wie die Repository-Beispiele: `default-features = false` und Features `["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"]`.
- CI-Abhängigkeitswächter erzwingen, dass der Abhängigkeitsbaum von `klinegp-core` kein gpui enthält, dass es genau ein `gpui 0.3.0` gibt und dass keine doppelte gpui-Version existiert.

## Abhängigkeiten

Für einen Host, der von der Fassade abhängt und ein natives Fenster öffnet, sieht der Abhängigkeitsblock so aus:

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }
```

Hosts, die nur Daten, Indikatoren und Szenenkonstruktion brauchen, können von `klinegp-core` ohne GPUI und ohne nativen Fenster-Host abhängen.

## Plattformen und Desktop-Sitzungen

- Release-Prüfungen und die Veröffentlichung auf crates.io laufen auf Linux x86_64 (`ubuntu-latest`) mit denselben Format-, Clippy-, Workspace-Test-, GPUI-Headless-Test-, Abhängigkeits- und Dokumentationsprüfungen wie das primäre CI-Gate; Echtfenster-Verifizierung und Leistungsbaselines bleiben auf `macOS arm64` beschränkt.
- Das primäre CI-Gate (`fmt-clippy-tests-deps`) läuft auf Linux x86_64 (`ubuntu-latest`): `cargo fmt --all -- --check`, Clippy für den Workspace und für `klinegp-gpui` mit `gpui-test-support`, `cargo test --workspace --all-targets`, die GPUI-Headless-Testziele mit `gpui-test-support`, die Abhängigkeitsprüfungen und die Unit-Tests des Release-Skripts.
- CI enthält zusätzlich eine plattformübergreifende Matrix für Linux x86_64 (`ubuntu-latest`) und Windows x86_64 (`windows-latest`): `cargo check --workspace --all-targets`, `cargo test -p klinegp-core --all-targets` und Headless-Tests mit `cargo test -p klinegp-gpui --features gpui-test-support` (dieselbe GPUI-Headless-Testzielmenge wie das primäre Gate).
- Der Linux-Runner installiert die GPUI-Build-Abhängigkeiten `build-essential`, `pkg-config`, `libfontconfig-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libxcb1-dev`, `libxkbcommon-x11-dev`, `libx11-xcb-dev`, `libxcb-randr0-dev`, `libxcb-xfixes0-dev`, `libvulkan1` und `mesa-vulkan-drivers`; der Windows-Runner nutzt die vorinstallierten MSVC-C++-Tools und das Windows SDK.
- Echte Fenster und Performance-Gates laufen nicht auf Linux/Windows.
- Echtfenster-Beispiele und die P8/P10-Performance-Gates erfordern eine angemeldete, entsperrte Desktop-Sitzung.
- Auf gehosteten CI-Runnern gemessene Zahlen sind mit Festmaschinen-Baselines nicht direkt vergleichbar.

## Feature-Flags

| Feature | Wirkung | Standard |
|---|---|---|
| `gpui-test-support` | Nur für Tests: aktiviert GPUI-`TestAppContext`-Unterstützung über `gpui/test-support`. | Aus; nie Teil des Produktions-Abhängigkeitsbaums. |
| `p17-present-probe` | Optionale P17A-Diagnosesonde für present/vsync-Frame-Intervalle; aktiviert `gpui/profiler`. | Aus; nicht von den P7/P8/P10-Gates aktiviert und ändert weder Produktions- noch Gate-Ausgabe. |

## Web-Vorschau-Umgebung

- Die Web-Vorschau ist ein statischer GPUI-Web-Build für `wasm32-unknown-unknown`.
- Sie zielt auf Desktop-Browser, die `WebGPU` oder `WebGL2` unterstützen.
- Alle Marktdaten sind deterministische synthetische Daten; die Vorschau braucht kein Backend und keinen API-Schlüssel.
- Der erste Bildschirm zeigt nur ein Poster; nach dem Klick auf Start laden Vorschauskript und WASM bei Bedarf.
- Der Einbettungsmodus `?embed=1&lang=en|zh` blendet die ursprüngliche obere Leiste aus und legt einen logischen Viewport von `1280×596` fest.
- Unter 960 px oder bei grobem Zeiger schalten das Terminal der Dokumentationsstartseite und die eingebettete Vorschau auf das Touch-Layout um; die vollständige Demo selbst hat kein Touch-Layout und liegt unter `/preview-web/`.

## Build-Werkzeuge

- Die Dokumentationssite nutzt `Node 22` und `VitePress 1.6.4` nur zur Build-Zeit. Das Repository-Stammverzeichnis hat keine `package.json` und kein `node_modules`, und Node gelangt nie in die Laufzeit oder den Cargo-Abhängigkeitsgraphen.
- Für den Build der Web-Vorschau werden das Ziel `wasm32-unknown-unknown`, `Trunk 0.22.2` und `wasm-bindgen-cli 0.2.130` benötigt, abgestimmt mit `Cargo.lock`.
- Die Desktop-Vorschau ist ein unabhängiger Cargo-Workspace und wird mit `cargo run --manifest-path demo/preview-desktop/Cargo.toml` gestartet.

## Performance-Baseline-Umgebung

Die Regressions-Gates nutzen eine feste `macOS arm64`-Basismaschine (`Apple M4`) und die `15%`-P95-Regel: Ein Gate blockiert, wenn die aktuelle P95 über der Baseline-P95 mal 1.15 liegt. Die vollständigen Messdefinitionen stehen in [Leistung](performance.md) und in `docs/benchmark.md` des Repositorys.

## Grenzen

- Release-Prüfungen laufen auf Linux x86_64 (`ubuntu-latest`); Echtfenster- und Leistungsverifizierung bleiben auf `macOS arm64` beschränkt, und CI unter Linux/Windows steht nicht für Echtfenster- oder Leistungsverifizierung.
- Die Web-Vorschau zielt auf Desktop-Browser und verspricht kein Mobile- oder Touch-SLA.
- Der erste WASM-Ladevorgang ist relativ groß, sodass ein langsames Netz spürbare Zeit brauchen kann.

## Verwandte Themen

- [Erste Schritte](getting-started.md) — Crate installieren und das erste Fenster bauen.
- [Leistung](performance.md) — Workloads, die 15%-P95-Regel und Gate-Befehle.
- [Web-Demo](web-demo.md) — die Browser-Vorschau und der Einbettungsmodus.
- [Lokale Entwicklung](local-development.md) — lokale Prüfungen, Vorschau-Builds und Befehle der Dokumentationssite.
- [Versionen & Kompatibilität](migration.md) — Versionshistorie und Kompatibilitätshinweise.
