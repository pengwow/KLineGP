---
title: Premiers pas
description: Installer KLineGP, aligner les versions de Rust et de GPUI épinglées, créer la première fenêtre ou un graphique terminal et parcourir les exemples.
---

# Premiers pas

KLineGP est un moteur de graphiques financiers natif en Rust haute performance, avec des rendus GPUI et terminal TUI. C’est une bibliothèque que vous intégrez à votre propre application : l’hôte possède la fenêtre ou le terminal, les données et la disposition, tandis que KLineGP fournit la vue graphique, les indicateurs, les outils de dessin et la construction de scène.

L’espace de travail contient six crates :

- `klinegp` — la façade unifiée. Elle réexporte les couches core et GPUI et fournit la persistance versionnée des Overlays au format JSON.
- `klinegp-core` — le noyau de calcul pur : données, coordonnées, indicateurs, outils de dessin et construction de scène. Il ne dépend pas de GPUI et peut être utilisé seul pour les données, les indicateurs et le travail de scène.
- `klinegp-agg` — le crate indépendant d’agrégation des ticks en OHLCV : entrée `TradeTick`, seaux `Period` multi-périodes, frontières calendaires facultatives avec fuseau horaire/DST et historique amorcé. Il ne dépend que de `klinegp-core` et n’a aucune dépendance GPUI, TUI ou réseau ; voir [Agrégation des ticks](aggregation.md).
- `klinegp-gpui` — l’adaptateur GPUI 0.3 : préparation hors écran, dessin, mise en cache du texte et adaptation des entrées.
- `klinegp-tui` — le rastériseur ratatui des scènes core partagées, avec palettes truecolor/256/16/mono et géométrie en sous-cellules Braille ; la fonctionnalité optionnelle `app` fournit l’état terminal indépendant de la plateforme, les actions clavier et la lecture de ticks synthétiques au CLI natif et à la démo navigateur.
- `klinegp-cli` — la boucle terminal native installée sous le binaire `klinegp`, avec entrées CSV/synthétiques et instantanés `--once` / `--ansi`.

## Prérequis

- **Rust 1.101.0** — le dépôt épingle la chaîne d’outils dans [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml), utilise l’édition 2024 et inclut rustfmt ainsi que clippy.
- **GPUI 0.3.0, exactement** — un hôte qui dépend directement de la bibliothèque de graphiques doit utiliser le même `gpui 0.3.0` que `klinegp-gpui` ; épinglez-le avec `gpui = "=0.3.0"`.
- **Une session de bureau** — les exemples à fenêtre réelle nécessitent une session de bureau disponible.

## Installation

KLineGP est publié sur [crates.io](https://crates.io/crates/klinegp) sous licence Apache-2.0. Ajoutez la façade et la dépendance GPUI correspondante au fichier `Cargo.toml` de votre hôte :

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

Pour utiliser uniquement les données, les indicateurs et la construction de scène sans GPUI, dépendez uniquement de `klinegp-core` :

```toml
[dependencies]
klinegp-core = "0.10.0"
```

Pour l’agrégation ticks→OHLCV indépendante des moteurs de rendu, dépendez de `klinegp-agg = "0.10.0"` ; activez sa fonctionnalité `iana-timezone` lorsque les seaux calendaires doivent suivre les zones IANA et les règles DST. Voir [Agrégation des ticks](aggregation.md).

Référence de l’API : [docs.rs/klinegp](https://docs.rs/klinegp), [docs.rs/klinegp-core](https://docs.rs/klinegp-core) et [docs.rs/klinegp-agg](https://docs.rs/klinegp-agg). Historique des versions : [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

## La première fenêtre

Un hôte minimal construit une `Series` à partir de quelques `Bar` valides, crée le graphique dans `gpui_platform::application()` et le monte dans une entité hôte qui implémente `Render`. Les horodatages des barres sont en millisecondes UTC et strictement croissants ; chaque barre doit satisfaire `high >= max(open, close)`, `low <= min(open, close)` et `volume >= 0` :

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

Une vraie fenêtre native a aussi besoin de `gpui_platform` épinglé à la même version avec les fonctionnalités utilisées par les exemples : `gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }`. Les exemples de `klinegp-gpui` importent depuis `klinegp_core` et `klinegp_gpui` ; un hôte qui dépend de la façade `klinegp` importe les mêmes types depuis `klinegp`. Pour le point d’entrée complet à fenêtre réelle (barre de titre, données synthétiques et modes CLI), voir [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) et lancez-le avec `cargo run --release -p klinegp-gpui --example basic_candles`.

## Compilation et tests

Depuis la racine du dépôt :

```sh
# Compile checks and full tests
cargo check --workspace
cargo test --workspace --all-targets

# Full test suite with GPUI test support
cargo test -p klinegp-gpui --features gpui-test-support --tests

# Run a real-window example
cargo run --release -p klinegp-gpui --example basic_candles
```

## Exemples

Les exemples exécutables se trouvent dans `crates/klinegp-gpui/examples/`. Lancez-en un avec `cargo run --release -p klinegp-gpui --example <name>` ; la section précédente exécute `basic_candles`.

| Exemple | Rôle | Commande |
| --- | --- | --- |
| [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) | Point d’entrée à fenêtre réelle ; il fournit aussi des modes tels que `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check` et `--frame-bench`. | `cargo run --release -p klinegp-gpui --example basic_candles` |
| [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) | Chargement asynchrone de l’historique, pagination automatique et nouvelle tentative après échec. | `cargo run --release -p klinegp-gpui --example loader_demo` |
| [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) | Envoi de ticks en temps réel. | `cargo run --release -p klinegp-gpui --example realtime_feed` |
| [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) | Dessin et édition d’Overlays. | `cargo run --release -p klinegp-gpui --example p6_overlay_demo` |
| [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) | Plus petit indicateur personnalisé Rust défini à la compilation. | `cargo run --release -p klinegp-gpui --example custom_indicator` |
| [`p0_spike`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p0_spike.rs) | Prototype initial et validation. | `cargo run --release -p klinegp-gpui --example p0_spike` |
| [`p7_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs) | Benchmark hors ligne de construction de scène sur le core pur. | `cargo run --release -p klinegp-gpui --example p7_bench` |
| [`p8_scale_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p8_scale_bench.rs) | Exemple de charge de travail à l’échelle 100k. | `cargo run --release -p klinegp-gpui --example p8_scale_bench` |
| [`p10_fullview_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs) | Benchmark de vue complète à 1M. | `cargo run --release -p klinegp-gpui --example p10_fullview_bench` |
| [`p17b_workloads`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p17b_workloads.rs) | Exemple correspondant aux scripts de charge supplémentaires. | `cargo run --release -p klinegp-gpui --example p17b_workloads` |

## Étapes suivantes

- [Intégration](embedding.md) — montez `KLineChartView` dans un hôte GPUI, choisissez une disposition, injectez des données et connectez les événements ainsi que la persistance des Overlays.
- [Intégration des données](data-integration.md) — alimentez le graphique avec `Series`, `DataLoader` et `Tick`, envoyez des ticks et changez de symbole ou de période.
- [Indicateurs personnalisés](custom-indicators.md) — implémentez, enregistrez et configurez des indicateurs personnalisés Rust à la compilation.
- [Fonctionnalités](capabilities.md) — chargement des données, styles de graphique, indicateurs, Overlays, axes, événements et limites actuelles.
- [Démo Web](web-demo.md) — l’aperçu dans le navigateur et comment le lancer localement.
- <a href="../../preview-web/" target="_blank" rel="noopener">Démo Web complète</a> — l’aperçu complet avec l’en-tête GPUI et ses propres contrôles.
