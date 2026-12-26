---
title: Premiers pas
description: Installer KLineGP 0.1.0, aligner les versions de Rust et de GPUI épinglées, puis lancer les premiers exemples.
---

# Premiers pas

KLineGP est un moteur de graphiques en chandeliers natif en Rust pour les applications de bureau construites avec GPUI. C’est une bibliothèque que vous intégrez à votre propre application : l’hôte possède la fenêtre, les données et la disposition, tandis que KLineGP fournit la vue graphique, les indicateurs, les outils de dessin et la construction de scène.

L’espace de travail contient trois crates :

- `klinegp` — la façade unifiée. Elle réexporte les couches core et GPUI et fournit la persistance versionnée des Overlays au format JSON.
- `klinegp-core` — le noyau de calcul pur : données, coordonnées, indicateurs, outils de dessin et construction de scène. Il ne dépend pas de GPUI et peut être utilisé seul pour les données, les indicateurs et le travail de scène.
- `klinegp-gpui` — l’adaptateur GPUI 0.3 : préparation hors écran, dessin, mise en cache du texte et adaptation des entrées.

## Prérequis

- **Rust 1.100.0** — le dépôt épingle la chaîne d’outils dans [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml), utilise l’édition 2024 et inclut rustfmt ainsi que clippy.
- **GPUI 0.3.0, exactement** — un hôte qui dépend directement de la bibliothèque de graphiques doit utiliser le même `gpui 0.3.0` que `klinegp-gpui` ; épinglez-le avec `gpui = "=0.3.0"`.
- **Une session de bureau** — les exemples à fenêtre réelle nécessitent une session de bureau disponible.

## Installation

KLineGP `0.1.0` est publié sur [crates.io](https://crates.io/crates/klinegp) sous licence Apache-2.0. Ajoutez la façade et la dépendance GPUI correspondante au fichier `Cargo.toml` de votre hôte :

```toml
[dependencies]
klinegp = "0.1.0"
gpui = "=0.3.0"
```

Pour utiliser uniquement les données, les indicateurs et la construction de scène sans GPUI, dépendez uniquement de `klinegp-core` :

```toml
[dependencies]
klinegp-core = "0.1.0"
```

Référence de l’API : [docs.rs/klinegp](https://docs.rs/klinegp) et [docs.rs/klinegp-core](https://docs.rs/klinegp-core). Historique des versions : [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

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

- [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) — le point d’entrée à fenêtre réelle ; il fournit aussi des modes CLI tels que `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check` et `--frame-bench`.
- [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) — chargement de l’historique et pagination automatique.
- [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) — ticks en temps réel.
- [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) — dessin et édition d’Overlays.
- [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) — l’exemple exécutable minimal d’indicateur personnalisé Rust défini à la compilation.

## Étapes suivantes

- [Intégration](embedding.md) — montez `KLineChartView` dans un hôte GPUI, choisissez une disposition, injectez des données et connectez les événements ainsi que la persistance des Overlays.
- [Fonctionnalités](capabilities.md) — chargement des données, styles de graphique, indicateurs, Overlays, axes, événements et limites actuelles.
- [Démo Web](web-demo.md) — l’aperçu dans le navigateur et comment le lancer localement.
- <a href="../../preview-web/" target="_blank" rel="noopener">Démo Web complète</a> — l’aperçu complet avec l’en-tête GPUI et ses propres contrôles.
