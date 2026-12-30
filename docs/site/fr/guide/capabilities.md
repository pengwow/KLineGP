---
title: Fonctionnalités
description: Carte des fonctionnalités de KLineGP couvrant les données, les graphiques, les indicateurs, le dessin, les axes, les événements, les thèmes, l’export, les performances et les limites globales.
---

# Fonctionnalités

Cette page organise les fonctionnalités de KLineGP par domaine et renvoie au guide qui traite chaque domaine en détail. Elle précise aussi ce que possède l’hôte, ce que fournit la bibliothèque et les limites globales valables pour toute intégration.

## Carte des fonctionnalités

| Domaine | Ce que vous pouvez faire | Guides |
| --- | --- | --- |
| Données et chargement | Alimenter `Series` avec des barres clôturées et en formation sur des variantes `Period` fixes, seconde/année et personnalisées, fusionner les mises à jour en direct avec `push_tick` et `Tick`, appliquer des barres complètes avec `push_bar`, ou s’abonner automatiquement aux mises à jour `Tick`/`Bar` en direct via `DataLoader::subscribe`, et paginer l’historique de façon asynchrone avec `DataLoader`, les générations de requête et les états de nouvelle tentative. | [Intégration des données](data-integration.md), [Types de données de base](api-types.md) |
| Graphiques et panneaux | Utiliser la disposition d’analyse à quatre panneaux ou un seul panneau, basculer entre 6 styles de graphique principal via `ChartStyle`, créer et supprimer des panneaux d’indicateur à l’exécution, définir les ratios de hauteur des panneaux et maximiser ou restaurer un panneau, afficher la ligne du dernier prix, survoler l’infobulle du réticule, conditionner le zoom et le défilement de l’utilisateur avec `zoom_enabled` / `scroll_enabled` et rester fluide grâce aux `LOD` et aux résumés par blocs de `64-bar`. | [Configuration et mise en page](api-config.md), [Référence de l’API View](api-view.md), [Performances](performance.md) |
| Terminal TUI | Rendre la même scène core dans un terminal avec le crate public `klinegp-tui` (palettes truecolor, 256, 16 ou monochrome, géométrie en sous-cellules Braille et texte compatible CJK), ou lancer la CLI `klinegp` avec des données CSV/synthétiques et le clavier pour déplacer, zoomer, suivre le dernier bar et réinitialiser. Réticule clavier, infobulle et valeurs de légende, Overlays et Marker en lecture seule fournis par l’hôte (survol/clic ou sélection clavier), lecture/vitesse/thème/période/réinitialisation et mises à jour `apply_tick`/`apply_bar` pilotées par l’hôte sont décrits dans [Terminal TUI](terminal.md) ; la CLI offre `--play`, `--speed` et `--theme`, et les instantanés `--once`/`--ansi` restent stables. La TUI est un moteur de rendu d’analyse en lecture seule : les Overlays et Marker appartiennent à l’hôte, sans édition, boîtes de dialogue de paramètres, carte de détail Marker fixe ni flux de données en temps réel. | [Terminal TUI](terminal.md), [Premiers pas](getting-started.md), [Démo Web](web-demo.md) |
| Indicateurs | 27 indicateurs intégrés ou indicateurs personnalisés Rust à la compilation (partageables entre vues via un `IndicatorCatalog` en lecture seule), avec sorties Step/Band, surcharges de style par sortie, capture d’instantanés, bascules de légende, boîte de paramètres et rattachement à un axe Y. | [Indicateurs](indicators.md), [Indicateurs personnalisés](custom-indicators.md) |
| Dessin et Overlays | 18 outils intégrés, aimantation des ancrages, verrouillage/masquage, suppression unitaire avec `remove_overlay` ou par lot avec `remove_overlays` (ignore les objets verrouillés), couleurs de palette ou RVBA personnalisées, pointillés et saisie hex, barre d’outils groupée et JSON `overlay_store` v2 (lecture v1 comprise). | [Dessin et Overlays](overlays.md), [Référence de l’API View](api-view.md) |
| Axes et affichage | Plusieurs axes Y Linear, Log ou Percent dans une même pane, réglage de `AxisLayoutOptions` et `DisplayOptions`, formatage via `AxisTickFormatters` et `TooltipFormatter`, et formatage de grands nombres avec `format_big_number` (`BigNumberStyle`). | [Axes et formatage](axes-and-formatting.md) |
| Événements et marqueurs | Souscription aux 13 variantes de `ChartEvent` via `ChartEventListener` (dont `CustomHotkey` pour les raccourcis applicatifs), et bulles `ChartMarker` en lecture seule appartenant à l’hôte avec résumé au survol et fiches épinglées. | [Événements](events.md), [Marqueurs d’événements](markers.md) |
| Thèmes et langue | Basculer entre les préréglages sombre et clair de `Theme`, surcharger des jetons individuels avec `ThemeOverrides`, choisir une `Locale` et associer `ChartStyle` à une famille de polices. | [Thèmes et apparence](theming.md) |
| Export et accessibilité | Exporter la scène résolue avec `export_svg`, lire `accessibility_summary` et piloter le graphique au clavier avec les raccourcis. | [Référence de l’API View](api-view.md) |
| Performances et échelle | Travailler de 100k à 1M de barres avec quatre niveaux de `LOD`, des résumés par blocs de `64-bar`, la synchronisation incrémentielle des indicateurs et les portes de régression P7/P8/P10 avec leurs budgets `P95`. | [Performances](performance.md) |

## Responsabilités de l’hôte

- L’hôte possède la fenêtre, l’entité GPUI, la disposition et toutes les données de marché. Il crée l’`Entity<KLineChartView>`, la conserve dans son propre état et décide de l’emplacement du graphique.
- KLineGP fournit la vue graphique, la construction de scène, le traitement des entrées et le dessin dans les limites qu’il reçoit ; il n’ouvre pas de fenêtre et n’organise pas la disposition de l’hôte.
- Aucun flux de données de marché ni client réseau n’est intégré. L’hôte injecte les données via `Series`, `DataLoader` et `Tick` ; il appelle `push_tick` ou `push_bar` pour les mises à jour en direct, et peut éventuellement implémenter `DataLoader::subscribe` pour que la vue pilote automatiquement la session d’abonnement temps réel.
- Les aperçus Web et bureau de ce dépôt n’utilisent que des données synthétiques.

## Limites globales

- **Fuseaux horaires :** les libellés de temps ne prennent en charge que des décalages UTC fixes, pas les fuseaux IANA ni l’heure d’été ; voir [Axes et formatage](axes-and-formatting.md).
- **Données :** il n’existe aucune source réelle de données de marché ni client réseau ; l’hôte intègre le flux et implémente `DataLoader::subscribe` pour les mises à jour temps réel. La vue peut alors piloter automatiquement le cycle de vie de l’abonnement ; voir [Intégration des données](data-integration.md).
- **Extensibilité :** les indicateurs personnalisés sont uniquement disponibles à la compilation. Il n’y a ni script/DSL/Python, ni bibliothèque dynamique, ni rechargement à chaud, ni graphiques personnalisés, et l’enregistrement d’Overlays/graphiques personnalisés n’est pas disponible. `indicator_snapshots()` ne fait que capturer (pas d’API de restauration groupée) ; stockage et restauration restent du code hôte ; voir [Indicateurs personnalisés](custom-indicators.md).
- **Export :** `export_svg` ne renvoie qu’une chaîne SVG au niveau de la scène ; il n’y a pas d’export bitmap PNG/JPEG/BMP ; voir [Référence de l’API View](api-view.md).
- **Événements :** `ChartEvent` compte 13 variantes : `ChartEventListener` couvre douze types d’événements d’état (lot à ordre fixe) plus l’événement d’action `CustomHotkey` diffusé séparément, sans domaines supplémentaires, priorité, filtrage ni file asynchrone ; les écouteurs diffusent de manière synchrone dans l’ordre d’inscription ; voir [Événements](events.md).
- **Marqueurs d’événements :** la couche de marqueurs est en lecture seule et ne se dessine que sur le panneau de prix principal. Elle n’offre ni navigation clavier par marqueur ni focus Tab, les marqueurs denses peuvent être ignorés au bord de la zone de dessin et les marqueurs n’entrent jamais dans `overlay_store` ; voir [Marqueurs d’événements](markers.md).
- **Plateforme :** les contrôles de publication et la publication s’exécutent sur Linux x86_64 (`ubuntu-latest`) ; la CI exécute les builds de l’espace de travail ainsi que les tests headless de `klinegp-core` et de GPUI sur Linux x86_64 et Windows x86_64 ; la vérification des fenêtres réelles et les références de budgets de performance restent limitées à `macOS arm64`.

## Étapes suivantes

- [Premiers pas](getting-started.md) — installer le crate et ouvrir une première fenêtre.
- [Intégration](embedding.md) — monter l’entité graphique, injecter des données et s’abonner aux événements.
- [Référence de l’API View](api-view.md) — méthodes d’exécution pour chaque fonctionnalité de cette carte.
- [Performances](performance.md) — charges de travail, méthode de mesure et portes de régression.
