---
title: Environnement et plateformes
description: Exigences de version de la chaîne d’outils et de GPUI, plateformes vérifiées, indicateurs de fonctionnalités, besoins navigateur de l’aperçu Web et outils de construction.
---

# Environnement et plateformes

Cette page rassemble les exigences d’environnement pour utiliser et construire KLineGP : les versions épinglées de Rust et de GPUI, les plateformes réellement vérifiées, les indicateurs de fonctionnalités facultatifs, les exigences de navigateur pour l’aperçu Web et les outils de construction utilisés par le site de documentation et les aperçus.

## Chaîne d’outils et versions des dépendances

- Rust `1.101.0` est épinglé par `rust-toolchain.toml`, avec edition 2024 et les composants rustfmt et clippy inclus.
- GPUI est épinglé exactement : `gpui = "=0.3.0"`. Un hôte qui dépend directement de la bibliothèque de graphiques doit utiliser la même version de GPUI.
- Un hôte en fenêtre native a aussi besoin de `gpui_platform` épinglé à `=0.3.0` avec le même ensemble de fonctionnalités que les exemples du dépôt : `default-features = false` et les fonctionnalités `["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"]`.
- Les gardes de dépendances CI imposent que l’arbre de dépendances de `klinegp-core` ne contienne aucun gpui, qu’il y ait un seul `gpui 0.3.0` et qu’aucune version gpui en double n’existe.

## Dépendances

Pour un hôte qui dépend de la façade et ouvre une fenêtre native, le bloc de dépendances se présente ainsi :

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }
```

Les hôtes qui n’ont besoin que des données, des indicateurs et de la construction de scènes peuvent dépendre de `klinegp-core` sans GPUI et sans hôte en fenêtre native.

## Plateformes et sessions de bureau

- Les contrôles de publication et la publication sur crates.io s’exécutent sur Linux x86_64 (`ubuntu-latest`) avec les mêmes vérifications de format, clippy, tests de l’espace de travail, tests headless GPUI, garde-fous de dépendances et documentation que la porte CI principale ; la vérification des fenêtres réelles et les références de performance restent limitées à `macOS arm64`.
- La porte CI principale (`fmt-clippy-tests-deps`) s’exécute sur Linux x86_64 (`ubuntu-latest`) : `cargo fmt --all -- --check`, clippy pour le workspace et pour `klinegp-gpui` avec `gpui-test-support`, `cargo test --workspace --all-targets`, les cibles de test headless GPUI avec `gpui-test-support`, les gardes de dépendances et les tests unitaires du script de release.
- La CI comporte aussi une matrice multiplateforme pour Linux x86_64 (`ubuntu-latest`) et Windows x86_64 (`windows-latest`) : `cargo check --workspace --all-targets`, `cargo test -p klinegp-core --all-targets`, et des tests headless via `cargo test -p klinegp-gpui --features gpui-test-support` (même ensemble de cibles headless GPUI que la porte principale).
- L’exécuteur Linux installe les dépendances de construction GPUI `build-essential`, `pkg-config`, `libfontconfig-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libxcb1-dev`, `libxkbcommon-x11-dev`, `libx11-xcb-dev`, `libxcb-randr0-dev`, `libxcb-xfixes0-dev`, `libvulkan1` et `mesa-vulkan-drivers` ; l’exécuteur Windows utilise les outils C++ MSVC et le SDK Windows préinstallés.
- Les fenêtres réelles et les portes de performance ne s’exécutent pas sous Linux/Windows.
- Les exemples en fenêtre réelle et les portes de performance P8/P10 nécessitent une session de bureau connectée et déverrouillée.
- Les chiffres mesurés sur les exécuteurs CI hébergés ne peuvent pas être comparés directement aux références de machine fixe.

## Indicateurs de fonctionnalités

| Fonctionnalité | Effet | Défaut |
|---|---|---|
| `gpui-test-support` | Test uniquement : active la prise en charge GPUI `TestAppContext` via `gpui/test-support`. | Désactivé ; jamais dans l’arbre de dépendances de production. |
| `p17-present-probe` | Sonde de diagnostic facultative d’intervalle d’image present/vsync P17A ; active `gpui/profiler`. | Désactivé ; non activé par les portes P7/P8/P10 et ne change ni la production ni la sortie des portes. |

## Environnement de l’aperçu Web

- L’aperçu Web est une construction statique GPUI Web pour `wasm32-unknown-unknown`.
- Il cible les navigateurs de bureau prenant en charge `WebGPU` ou `WebGL2`.
- Toutes les données de marché sont des données synthétiques déterministes ; l’aperçu n’a besoin ni de backend ni de clé API.
- Le premier écran n’affiche qu’une affiche ; après un clic sur lancer, le script d’aperçu et le WASM se chargent à la demande.
- Le mode intégré `?embed=1&lang=en|zh` masque la barre supérieure d’origine et fixe un viewport logique `1280×596`.
- Sous 960 px ou avec un pointeur grossier, le terminal de la page d’accueil de la documentation et l’aperçu intégré passent à la disposition tactile ; la démo complète elle-même n’a pas de disposition tactile et se trouve à `/preview-web/`.

## Outils de construction

- Le site de documentation utilise `Node 22` et `VitePress 1.6.4` uniquement à la construction. La racine du dépôt n’a ni `package.json` ni `node_modules`, et Node n’entre jamais dans l’exécution ni dans le graphe de dépendances Cargo.
- La construction de l’aperçu Web nécessite la cible `wasm32-unknown-unknown`, `Trunk 0.22.2` et `wasm-bindgen-cli 0.2.130`, alignés sur `Cargo.lock`.
- L’aperçu de bureau est un workspace Cargo indépendant, lancé avec `cargo run --manifest-path demo/preview-desktop/Cargo.toml`.

## Environnement de référence des performances

Les portes de régression utilisent une machine de référence fixe `macOS arm64` (`Apple M4`) et la règle `15%` P95 : une porte bloque quand la P95 courante dépasse la P95 de référence multipliée par 1,15. Les définitions complètes de mesure sont dans [Performances](performance.md) et dans `docs/benchmark.md` du dépôt.

## Limites

- Les contrôles de publication s’exécutent sur Linux x86_64 (`ubuntu-latest`) ; la vérification des fenêtres réelles et des performances reste limitée à `macOS arm64`, et la CI Linux/Windows ne représente pas une vérification des fenêtres réelles ou des performances.
- L’aperçu Web cible les navigateurs de bureau et ne promet aucun SLA mobile ou tactile.
- Le premier chargement WASM est relativement volumineux, de sorte qu’un réseau lent peut prendre un temps notable.

## Voir aussi

- [Premiers pas](getting-started.md) — installer le crate et construire la première fenêtre.
- [Performances](performance.md) — charges de travail, règle 15% P95 et commandes de porte.
- [Démo Web](web-demo.md) — l’aperçu navigateur et le mode intégré.
- [Développement local](local-development.md) — vérifications locales, constructions d’aperçu et commandes du site de documentation.
- [Versions et compatibilité](migration.md) — historique des versions et notes de compatibilité.
