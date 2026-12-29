---
title: Lokale Entwicklung
description: Repository-Layout, lokale Prüfkommandos, Vorschau-Builds, Leistungsgates, Workflow der Dokumentationssite und Commit-Konventionen.
---

# Lokale Entwicklung

Diese Seite beschreibt, wie Sie im Repository arbeiten: das Layout von Crates und Demos, die lokalen Prüfkommandos, die CI spiegeln, den Workflow der Dokumentationssite, wie Sie die Vorschauen bauen, wie Sie die Leistungsgates ausführen und die Commit-Konventionen für Änderungen.

## Repository-Layout

| Pfad | Rolle |
|---|---|
| `crates/klinegp-core` | Reiner Rechenkern; darf nicht von GPUI abhängen. |
| `crates/klinegp-gpui` | GPUI-0.3-Adapter: `KLineChartView`, das eigene Element, Painter, Text-Cache und Eingabe. |
| `crates/klinegp` | Einheitliche Fassade plus `overlay_store`. |
| `demo/preview-web` | Statische GPUI-Web-Vorschau in eigenem Cargo-Workspace. |
| `demo/preview-tui-web` | Browser-TUI-Vorschau in eigenem Cargo-Workspace, aus `klinegp-tui` (mit dem `app`-Feature) zu WebAssembly gebaut. |
| `demo/preview-desktop` | Desktop-Vorschau in eigenem Cargo-Workspace. |
| `demo/preview-data` | Deterministische synthetische Marktdaten und der `CHANNEL`-Indikator, die beide Vorschauen teilen. |
| `docs/site` | VitePress-Dokumentationszentrum; unabhängiges npm-Unterprojekt ohne npm-Dateien im Repository-Stamm. |
| `scripts` | `bench_gate.sh`, `frame_gate.sh`, `fullview_gate.sh`, `bump_version.py`, `publish_crates.sh` und `p17b_workloads.sh`. |
| `.github/workflows` | CI-, Pages- und Release-Workflows. |

## Lokale Prüfungen

Führen Sie diese Befehle vor dem Einreichen von Änderungen im Repository-Stamm aus:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
cargo run --release -p klinegp-gpui --example basic_candles
```

Die ersten vier Befehle spiegeln den CI-Job; der feature-aktivierte Testlauf deckt GPUI-Tests ab, die `gpui-test-support` benötigen; der letzte Befehl öffnet das Echtfenster-Beispiel `basic_candles`.

## Tests und Beschränkungen

- `klinegp-core` muss von GPUI entkoppelt bleiben, erzwungen durch einen CI-Abhängigkeitswächter; nur ein einzelnes `gpui 0.3.0` ist zulässig, und doppelte Versionen werden abgelehnt; `gpui-test-support` ist nur für Tests.
- Die Prüfungen der Dokumentationssite bestehen aus den Unit-Tests (einschließlich i18n- und Inhaltswächter in `docs-content.test.mjs`), der Site-Prüfung (`check:site`) und den Browser-Tests (`test:browser`, Playwright, das ein lokales Chrome braucht); dies sind parallele npm-Skripte.
- Browser-Tests nutzen die zusammengeführte `_site`-Ausgabe; `assemble` führt den Dokumentations-Build mit `demo/preview-web/dist` und `demo/preview-tui-web/dist` zusammen.
- Die beiden `cargo clippy`-Befehle verwenden `-D warnings`; `cargo fmt --all -- --check` ist eine Formatprüfung, und `cargo test` lehnt Warnungen nicht ab. Dieselben Schritte laufen auch im Release-Workflow erneut.

## Dokumentationssite

Die Dokumentationssite unter `docs/site` ist ein unabhängiges npm-Unterprojekt, das mit `Node 22` und `VitePress 1.6.4` gebaut wird. Installieren Sie zuerst ihre gesperrten Abhängigkeiten (`npm ci` in `docs/site`) und nutzen Sie dann diese Befehle im Repository-Stamm:

```sh
npm --prefix docs/site ci
npm --prefix docs/site run docs:dev
npm --prefix docs/site run docs:build
npm --prefix docs/site run test:unit
npm --prefix docs/site run test:browser
npm --prefix docs/site run assemble
npm --prefix docs/site run check:site
```

Um eine Seite zur Dokumentationssite hinzuzufügen:

1. Fügen Sie den Slug zu `SECTIONS` in `docs/site/docs-map.mjs` hinzu und halten Sie `allSlugs()` in einer einzigen eindeutigen Reihenfolge.
2. Fügen Sie isomorphes Markdown in den 8 Sprachverzeichnissen hinzu: Titel und H1 entsprechen dem i18n-Titel, `description` ist nicht leer, Fence-Anzahlen und Codeblöcke stimmen überein, und relative Links zeigen nur auf vorhandene Slugs.
3. Fügen Sie den Titel zu `site.guideTopics` in `.vitepress/theme/i18n/*.mjs` in `allSlugs()`-Reihenfolge hinzu.
4. Fügen Sie die Seiten-Tokens zu `tests/unit/docs-content.test.mjs` hinzu.
5. Führen Sie `test:unit`, `docs:build` und `test:browser` aus; Startseiten-Einträge und Theme-Labels leiten sich von `UI` ab, sodass End-to-End-Konstanten nicht geändert werden müssen.

## Vorschau-Builds

- Desktop-Vorschau: `cargo run --manifest-path demo/preview-desktop/Cargo.toml`.
- Eigenständige Entwicklung der Web- und TUI-Vorschau: `cd demo/preview-web && trunk serve` oder `cd demo/preview-tui-web && trunk serve`, was Trunk `0.22.2`, `wasm-bindgen-cli 0.2.130`, das Ziel `wasm32-unknown-unknown` und Rust `1.100.0` benötigt. Die Release-Builds sind `trunk build --release --public-url /KLineGP/preview-web/` und `trunk build --release --public-url /KLineGP/preview-tui/`; ihre Ausgaben landen im jeweiligen `dist/`-Verzeichnis (nicht eingecheckt).
- Um die Startseite der Dokumentation und das gleichursprüngliche iframe zu prüfen, nutzen Sie den einheitlichen `_site`-Zusammenführungsablauf; starten Sie die VitePress- und Trunk-Entwicklungsserver nicht gleichzeitig.

## Leistungsgates

Fest-Workload-Baselines werden von den Skripten erzeugt und unter `docs/benchmarks/` von Git ignoriert. Sie dürfen nur auf der festen Basismaschine nach einer Änderung an Maschine, OS oder Hardware aktualisiert werden.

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

Die P7/P8/P10-Regel ist eine `15%`-P95-Regressionsschwelle; die vollständigen Definitionen stehen in [Leistung](performance.md) und `docs/benchmark.md`. P8 und P10 brauchen eine entsperrte GUI-Sitzung.

## Commit und Zusammenarbeit

- Verwenden Sie Conventional-Commit-Präfixe (`feat`, `fix`, `docs`, `refactor`, `test`, `chore`) und teilen Sie Änderungen in 2–4 logische Commits.
- Lokale Engineering-Aufzeichnungen (Planungsnotizen, Architecture Decision Records, Recherchenotizen und maschinenspezifische Baseline-Dateien) werden nicht eingecheckt; veröffentlichte Dateien wie `docs/site/**` gehören in Git.
- Release-Workflow und Versionserhöhung sind in `docs/releasing.md` und `CHANGELOG.md` beschrieben; es gibt keine separate Contributor-Vereinbarung, daher sind README und CI die Referenz.

## Grenzen

- Lokale Tests und Gates hängen von der festen `macOS arm64`-Umgebung ab.
- Browser-Tests erfordern ein lokales Chrome und die zusammengeführte Ausgabe.
- Die Node-Abhängigkeiten der Dokumentationssite werden nur zur Build-Zeit genutzt.

## Verwandte Themen

- [Erste Schritte](getting-started.md) — Crate installieren und ein erstes Fenster öffnen.
- [Umgebung & Plattformen](environment.md) — Anforderungen an Toolchain, Feature-Flags und Build-Werkzeuge.
- [Leistung](performance.md) — Gate-Workloads und die 15%-P95-Regel.
- [Beispiele & Rezepte](examples.md) — ausführbare Beispiele und Host-Rezepte.
- [Funktionen](capabilities.md) — die Funktionsfläche und globale Grenzen.
- [`CHANGELOG.md`](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) — Versionshistorie.
- [`docs/benchmark.md`](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md) — vollständige Benchmark-Hinweise.
- [`docs/releasing.md`](https://github.com/pengwow/KLineGP/blob/main/docs/releasing.md) — Release-Workflow.
- [`demo/preview-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) — Web-Vorschau-Anleitung.
 - [`demo/preview-tui-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-tui-web/README.md) — Browser-TUI-Vorschau-Anleitung.
- [`demo/preview-desktop/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — Desktop-Vorschau-Anleitung.
