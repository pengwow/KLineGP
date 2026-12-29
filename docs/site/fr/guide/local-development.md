---
title: Développement local
description: Organisation du dépôt, commandes de vérification locales, builds des aperçus, portes de performance, workflow du site de documentation et conventions de commit.
---

# Développement local

Cette page décrit comment travailler dans le dépôt : l’organisation des crates et des démos, les commandes de vérification locales qui imitent la CI, le workflow du site de documentation, comment construire les aperçus, comment exécuter les portes de performance et les conventions de commit utilisées pour les modifications.

## Organisation du dépôt

| Chemin | Rôle |
|---|---|
| `crates/klinegp-core` | Noyau de calcul pur ; ne doit pas dépendre de GPUI. |
| `crates/klinegp-gpui` | Adaptateur GPUI 0.3 : `KLineChartView`, l’élément personnalisé, le peintre, le cache de texte et l’entrée. |
| `crates/klinegp` | Façade unifiée plus `overlay_store`. |
| `demo/preview-web` | Aperçu statique GPUI Web dans son propre workspace Cargo. |
| `demo/preview-tui-web` | Aperçu TUI navigateur dans son propre workspace Cargo, construit depuis `klinegp-tui` (avec la fonctionnalité `app`) vers WebAssembly. |
| `demo/preview-desktop` | Aperçu de bureau dans son propre workspace Cargo. |
| `demo/preview-data` | Données de marché synthétiques déterministes et indicateur `CHANNEL` partagés par les deux aperçus. |
| `docs/site` | Centre de documentation VitePress ; sous-projet npm indépendant sans fichiers npm à la racine du dépôt. |
| `scripts` | `bench_gate.sh`, `frame_gate.sh`, `fullview_gate.sh`, `bump_version.py`, `publish_crates.sh` et `p17b_workloads.sh`. |
| `.github/workflows` | Workflows CI, Pages et release. |

## Vérifications locales

Exécutez ces commandes depuis la racine du dépôt avant de soumettre des modifications :

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
cargo run --release -p klinegp-gpui --example basic_candles
```

Les quatre premières commandes imitent la tâche CI ; l’exécution des tests avec fonctionnalités couvre les tests GPUI qui nécessitent `gpui-test-support` ; la dernière commande ouvre l’exemple en fenêtre réelle `basic_candles`.

## Tests et contraintes

- `klinegp-core` doit rester découplé de GPUI, imposé par une garde de dépendances CI ; un seul `gpui 0.3.0` est autorisé et les versions en double sont rejetées ; `gpui-test-support` est réservé aux tests.
- Les vérifications du site de documentation consistent en tests unitaires (y compris la garde i18n et contenu dans `docs-content.test.mjs`), la vérification du site (`check:site`) et les tests navigateur (`test:browser`, Playwright, qui nécessite un Chrome local) ; ce sont des scripts npm parallèles.
- Les tests navigateur utilisent la sortie fusionnée `_site` ; `assemble` fusionne la construction de la documentation avec `demo/preview-web/dist` et `demo/preview-tui-web/dist`.
- Les deux commandes `cargo clippy` utilisent `-D warnings` ; `cargo fmt --all -- --check` est une vérification de formatage et `cargo test` ne refuse pas les avertissements. Les mêmes étapes s’exécutent à nouveau dans le workflow de release.

## Site de documentation

Le site de documentation sous `docs/site` est un sous-projet npm indépendant construit avec `Node 22` et `VitePress 1.6.4`. Installez d’abord ses dépendances verrouillées (`npm ci` dans `docs/site`), puis utilisez ces commandes depuis la racine du dépôt :

```sh
npm --prefix docs/site ci
npm --prefix docs/site run docs:dev
npm --prefix docs/site run docs:build
npm --prefix docs/site run test:unit
npm --prefix docs/site run test:browser
npm --prefix docs/site run assemble
npm --prefix docs/site run check:site
```

Pour ajouter une page au site de documentation :

1. Ajoutez le slug à `SECTIONS` dans `docs/site/docs-map.mjs` tout en gardant `allSlugs()` dans un ordre unique.
2. Ajoutez un Markdown isomorphe dans les 8 répertoires de langue : le titre et le H1 correspondent au titre i18n, `description` n’est pas vide, le nombre de clôtures de code et les blocs de code correspondent, et les liens relatifs ne pointent que vers des slugs existants.
3. Ajoutez le titre à `site.guideTopics` dans `.vitepress/theme/i18n/*.mjs` dans l’ordre de `allSlugs()`.
4. Ajoutez les jetons de la page à `tests/unit/docs-content.test.mjs`.
5. Exécutez `test:unit`, `docs:build` et `test:browser` ; les entrées de la page d’accueil et les libellés de thème dérivent de `UI`, donc les constantes de bout en bout n’ont pas besoin d’être modifiées.

## Constructions des aperçus

- Aperçu de bureau : `cargo run --manifest-path demo/preview-desktop/Cargo.toml`.
- Développement autonome des aperçus Web et TUI : `cd demo/preview-web && trunk serve` ou `cd demo/preview-tui-web && trunk serve`, qui nécessitent Trunk `0.22.2`, `wasm-bindgen-cli 0.2.130`, la cible `wasm32-unknown-unknown` et Rust `1.100.0`. Les constructions de release sont `trunk build --release --public-url /KLineGP/preview-web/` et `trunk build --release --public-url /KLineGP/preview-tui/`, avec des sorties dans le `dist/` de chaque démo (non versionné).
- Pour vérifier la page d’accueil de la documentation et l’iframe de même origine, utilisez le flux de fusion unifié `_site` ; ne lancez pas en même temps les serveurs de développement VitePress et Trunk.

## Portes de performance

Les références de charges fixes sont générées par les scripts et ignorées par Git sous `docs/benchmarks/`. Elles ne peuvent être mises à jour que sur la machine de référence fixe après un changement de machine, de système ou de matériel.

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

La règle P7/P8/P10 est un seuil de régression `15%` P95 ; voir [Performances](performance.md) et `docs/benchmark.md` pour les définitions complètes. P8 et P10 nécessitent une session GUI déverrouillée.

## Commit et collaboration

- Utilisez les préfixes Conventional Commit (`feat`, `fix`, `docs`, `refactor`, `test`, `chore`) et découpez les modifications en 2 à 4 commits logiques.
- Les enregistrements d’ingénierie locaux uniquement (notes de planification, décisions d’architecture, notes de recherche et fichiers de référence spécifiques à la machine) ne sont pas commités ; les fichiers publiés comme `docs/site/**` vont dans Git.
- Le workflow de release et l’incrément de version sont décrits dans `docs/releasing.md` et `CHANGELOG.md` ; il n’y a pas d’accord de contributeur séparé, le README et la CI font référence.

## Limites

- Les tests et portes locaux dépendent de l’environnement fixe `macOS arm64`.
- Les tests navigateur nécessitent un Chrome local et la sortie fusionnée.
- Les dépendances Node du site de documentation ne servent qu’à la construction.

## Voir aussi

- [Premiers pas](getting-started.md) — installer le crate et ouvrir une première fenêtre.
- [Environnement et plateformes](environment.md) — exigences de chaîne d’outils, d’indicateurs de fonctionnalités et d’outils de construction.
- [Performances](performance.md) — charges de travail des portes et règle 15% P95.
- [Exemples et recettes](examples.md) — exemples exécutables et recettes côté hôte.
- [Fonctionnalités](capabilities.md) — la surface de fonctionnalités et les limites globales.
- [`CHANGELOG.md`](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) — historique des versions.
- [`docs/benchmark.md`](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md) — notes de benchmark complètes.
- [`docs/releasing.md`](https://github.com/pengwow/KLineGP/blob/main/docs/releasing.md) — workflow de release.
- [`demo/preview-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) — guide de l’aperçu Web.
 - [`demo/preview-tui-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-tui-web/README.md) — guide de l’aperçu TUI navigateur.
- [`demo/preview-desktop/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — guide de l’aperçu de bureau.
