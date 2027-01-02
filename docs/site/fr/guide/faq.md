---
title: FAQ et dépannage
description: Dépannage des questions courantes sur l’installation, les données, les indicateurs, les Overlays, les marqueurs, la démo Web et les performances.
---

# FAQ et dépannage

Réponses aux questions courantes sur l’installation, les données, les indicateurs, les Overlays, les marqueurs, la démo Web et les performances. Chaque réponse indique les pages de guide pertinentes pour consulter tous les détails.

## Installation et versions

### Pourquoi la compilation échoue-t-elle avec une incompatibilité de version GPUI ?

Un hôte qui dépend de la bibliothèque de graphique doit utiliser la même version de GPUI que `klinegp-gpui`. Fixez-la exactement à `gpui = "=0.3.0"` et utilisez Rust 1.101 avec edition 2024. Le dépôt fixe la chaîne d’outils, et une autre version de GPUI produit des incompatibilités de types et de traits.

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

**Voir aussi :** [Premiers pas](getting-started.md), [Versions et compatibilité](migration.md).

### Quelle version dois-je utiliser ?

Utilisez la dernière version publiée sur crates.io ; la version indiquée dans l’extrait d’installation ci-dessus est la version actuelle et sert de base à cette documentation. Elle inclut le modèle de marqueurs d’événements 0.8 (`ChartMarker` multipanneau, `MarkerShape::{Bubble, Dot, Flag}`, `MarkerStyle { color, shape }`, `MarkerLayoutStats`, la navigation clavier `[`/`]` et le JSON `marker_store` v1) et le chaînage de vues GPUI `ChartLinkGroup`, la persistance d’espace de travail et les API créatives de 0.7, les fonctionnalités 0.4 telles que le catalogue partagé d’indicateurs avec sorties `Step`/`Band`, les remplacements de style par sortie, la capture d’`IndicatorSnapshot`, les styles d’Overlay RGBA personnalisés et pointillés avec saisie hex, la suppression par lot d’Overlays, les raccourcis personnalisés et `format_big_number`, ainsi que les fonctionnalités antérieures telles que les abonnements en temps réel (`DataLoader::subscribe` et `push_bar`), les périodes en secondes et personnalisées avec `SymbolMeta`, les panneaux d’indicateurs à l’exécution et la suppression d’un Overlay par id. Les changements de version sont listés dans [Versions et compatibilité](migration.md) et dans le CHANGELOG du dépôt.

**Voir aussi :** [Versions et compatibilité](migration.md), [Premiers pas](getting-started.md).

## Données

### Pourquoi le graphique est-il vide ou n’affiche-t-il qu’une seule ligne ?

Vérifiez que la `Series` n’est pas vide après `set_data` ou `load_latest`, que chaque `Bar` passe la validation (valeurs finies, `high >= max(open, close)`, `low <= min(open, close)`, `volume >= 0`) et que les horodatages sont strictement croissants. Déclenchez aussi un nouveau rendu depuis l’hôte avec `cx.notify()` après le changement de série. Si la série ne contient qu’une barre, le graphique dessine légitimement une seule bougie.

**Voir aussi :** [Intégration des données](data-integration.md), [Types de données de base](api-types.md).

### Pourquoi un tick poussé n’actualise-t-il pas le graphique ?

`Tick.ts` doit être aligné sur le compartiment de période par le flux amont. Un appel `push_tick` valide marque seulement la vue comme modifiée et n’appelle pas `cx.notify()`, l’hôte doit donc planifier lui-même le redessin. Un tick périmé ou en double renvoie `Dropped` sans changer l’état, et un tick invalide renvoie une erreur.

**Voir aussi :** [Intégration des données](data-integration.md).

### Pourquoi le chargement ou la pagination de l’historique ne se déclenche-t-il pas ?

Appelez `set_loader` avant `load_latest`. `load_older` ne démarre que lorsque la vue est déjà chargée, que `has_more_older` est vrai et qu’aucune requête older n’est en cours. Sans chargeur, `switch_symbol` et `switch_period` renvoient `false`. Les réponses arrivées après un changement de génération sont écartées via leur `RequestTicket`.

**Voir aussi :** [Intégration des données](data-integration.md), [Référence de l’API View](api-view.md).

### Pourquoi le fuseau horaire est-il incorrect ?

Depuis 0.9.0, le fuseau horaire est au niveau du graphique : `DisplayOptions` n’a plus de champ `timezone` ni de méthode `format_tooltip_time` ; activez `show_timezone_suffix` dans `DisplayOptions` pour que les heures des infobulles portent le libellé. Définissez `ChartConfig.time_zone` (ou appelez `view.set_time_zone(zone, cx)` en GPUI, `app.set_time_zone(zone)` en TUI) sur `ChartTimeZone::fixed(TimeZoneOffset::new(minutes)?)` ; le décalage accepte `-840..=840` minutes. Pour les zones IANA et l’heure d’été, activez la feature `iana-timezone` et utilisez `ChartTimeZone::iana("America/New_York")`, ou fournissez un `TimeZoneResolver`. Les libellés et infobulles se résolvent à l’horodatage de chaque barre : une plage traversant un changement d’heure affiche donc des décalages différents de part et d’autre, et l’heure répétée au retour à l’heure d’hiver peut afficher la même heure locale pour deux barres distinctes. Les horodatages de données sont toujours en millisecondes UTC.

**Voir aussi :** [Axes et formatage](axes-and-formatting.md).

## Indicateurs

### Pourquoi mon indicateur personnalisé ne s’affiche-t-il pas ?

Vérifiez que la définition a été enregistrée avec `register_indicator`, que `create_registered_indicator` cible un panneau présent dans la disposition et que l’indicateur déclare au moins une sortie aux noms uniques. Les sorties valent `NaN` pendant les barres de `warmup`, ce qui est normal. Une définition inconnue ou des paramètres invalides renvoient `IndicatorBuildError`.

**Voir aussi :** [Indicateurs personnalisés](custom-indicators.md), [Indicateurs](indicators.md).

### Pourquoi la modification des paramètres échoue-t-elle ou la boîte de dialogue ne s’ouvre-t-elle pas ?

Pour les indicateurs personnalisés, mettez à jour les paramètres avec `set_registered_indicator_params` ; seule la même définition est acceptée, et des paramètres invalides renvoient une erreur tout en conservant l’ancienne instance. Un indicateur intégré sans paramètres, comme VOL, renvoie `false` depuis `open_param_dialog`.

**Voir aussi :** [Indicateurs personnalisés](custom-indicators.md), [Indicateurs](indicators.md).

## Overlays et dessin

### Pourquoi la barre d’outils de dessin ou le panneau de style n’apparaît-il pas ?

`overlay_toolbar`, `overlay_toolbar_groups` et `overlay_style_editor` valent tous `false` par défaut et doivent être activés dans `ChartConfig`. Le panneau de style est aussi masqué quand la zone de graphique disponible est inférieure à 332×148 px logiques ou quand une boîte de dialogue de paramètres est ouverte, et il exige un Overlay sélectionné.

**Voir aussi :** [Dessin et Overlays](overlays.md), [Configuration et mise en page](api-config.md).

### Pourquoi la restauration du JSON `overlay_store` échoue-t-elle ?

La désérialisation accepte les versions de format `1` et `2` (`1..=2`, le format courant est v2) et rejette les versions hors de cette plage (`0` ou supérieure à `2`), les données d’Overlay invalides, les ids en double et le JSON mal formé. Les champs `color_index` et `"Solid"` / `"Dashed"` de la v1 sont encore lus ; `serialize_overlays` enregistre en v2. Validez la version du document et chaque Overlay avant la restauration, et gardez les ids uniques dans la liste.

**Voir aussi :** [Dessin et Overlays](overlays.md), [Types de données de base](api-types.md).

## Événements et marqueurs

### Pourquoi les marqueurs manquent-ils ou les cartes ne sont-elles pas interactives ?

Appelez d’abord `replace_markers`. L’horodatage d’un ancrage `Bar` doit correspondre exactement à une barre de la série courante ; un marqueur dont le `pane` n’est pas dans la disposition effective (y compris un panneau masqué par la maximisation d’un autre panneau), un `Point` hors de la zone de tracé, une étiquette plus large que la zone de tracé ou un amas dense sans emplacement disponible est ignoré pour l’image courante seulement. `MarkerLayoutStats` obtenu via `marker_layout_stats()` ventile les ignorances par raison. Les marqueurs peuvent cibler tout panneau effectif (par défaut `PaneId(0)`), les formes sont `Bubble`/`Dot`/`Flag` avec des couleurs de palette ou RGBA personnalisées, et seuls les marqueurs dotés d’un `MarkerDetail` sont interactifs. Le survol et le clic cèdent tant qu’un outil de dessin, un Overlay, une session de glissement, une boîte de dialogue ou un menu déployé est actif, et les marqueurs ne sont pas écrits dans `overlay_store` ni `workspace_store`.

**Voir aussi :** [Marqueurs d’événements](markers.md), [Événements](events.md).

### Pourquoi la navigation des marqueurs `[`/`]` ne fait-elle rien ?

La navigation n’a de cibles que lorsque la scène la plus récente contient des marqueurs placés portant un `MarkerDetail` ; les marqueurs ignorés par la disposition, sans détail ou des panneaux masqués sont exclus. Elle est réservée à GPUI et activée uniquement via la couche de raccourcis par défaut : `with_builtin_enabled(false)` désactive les liaisons par défaut `[`/`]` (un `with_binding` explicite fonctionne encore), et les boîtes de dialogue ou menus de priorité plus élevée s’exécutent d’abord. Sans cible, la touche n’est pas consommée et aucun événement n’est envoyé. Voir [Interaction et raccourcis](interaction.md).

**Voir aussi :** [Marqueurs d’événements](markers.md), [Interaction et raccourcis](interaction.md).

### Pourquoi le JSON marker_store échoue-t-il à charger ou enregistrer ?

`klinegp::marker_store` n’accepte que la version de format `1` (les autres versions renvoient `UnsupportedVersion`), rejette les champs inconnus à chaque niveau (y compris à l’intérieur des charges utiles d’ancrage), les libellés d’énumération inconnus et les champs manquants, valide chaque marqueur par index avant de vérifier les identifiants en double, et ne renvoie aucune liste partielle en cas d’échec. `serialize_markers` valide d’abord. Le codec n’effectue aucune E/S de fichiers et n’appelle jamais `replace_markers` ; `overlay_store` et `workspace_store` sont des formats distincts qui ne contiennent jamais de marqueurs.

**Voir aussi :** [Marqueurs d’événements](markers.md), [Types de données de base](api-types.md).

### Pourquoi un graphique lié ne suit-il pas le mien ?

Les vues doivent partager un même handle `ChartLinkGroup` via `set_link_group` ; la jointure est passive, la première synchronisation a donc lieu au prochain changement local de la fenêtre temporelle visible ou du réticule du panneau principal, et non au moment de l’attache. Seuls la fenêtre temporelle et le réticule du panneau principal (`PaneId(0)`) sont liés — les autres panneaux, Overlays, marqueurs, sélection, outils, thèmes et indicateurs ne se synchronisent jamais. Un membre est ignoré pour une manche lorsqu’il n’a pas de zone de tracé principale effective, une `Series` vide ou un `bar_width` cible hors de `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]` ; un réticule avant la première barre de la cible ou hors de sa zone de tracé visible est effacé au lieu d’être laissé périmé. `ChartLinkGroup` est réservé à GPUI et n’a pas de prise en charge TUI.

**Voir aussi :** [Interaction et raccourcis](interaction.md), [Référence de l’API View](api-view.md).

### Pourquoi mon callback d’événement ne reçoit-il rien ?

Vérifiez qu’un écouteur ou un abonnement est installé, et rappelez-vous que la première installation utilise l’état courant comme référence sans rejouer l’historique. Un hôte qui n’appelle jamais `replace_markers` ne reçoit aucun événement de marqueur, et les callbacks ne doivent pas modifier la vue de façon synchrone. Une seule opération peut aussi produire plusieurs événements dans un ordre fixe.

**Voir aussi :** [Événements](events.md), [Référence de l’API View](api-view.md).

## Démo Web

### De quoi la démo Web a-t-elle besoin et comment l’intégrer ?

La démo Web nécessite un navigateur de bureau compatible WebGPU ou WebGL2. Le WASM n’est pas chargé au premier rendu ; il est téléchargé à la demande après le clic sur démarrer par l’utilisateur, et toutes les données sont synthétiques. Les viewports inférieurs à 960px ou avec un pointeur grossier utilisent une disposition tactile. Une iframe garde une taille logique fixe et ne pilote pas directement le graphique interne, tandis que `embed=1` masque la barre supérieure de l’aperçu. La démo complète se trouve sous `/preview-web/`.

**Voir aussi :** [Démo Web](web-demo.md), [Intégration](embedding.md).

## Performances

### Que garantissent réellement les seuils de performance ?

P7, P8 et P10 sont des seuils de régression pour des charges de travail fixes utilisant un seuil de 15% P95. Ils ne constituent ni une promesse de FPS, ni une comparaison entre bibliothèques, ni un SLA mobile. Les références proviennent d’une machine macOS arm64 fixe, les résultats sur un runner hébergé ne sont donc pas directement comparables. Ils exigent aussi que la mesure `p95` reste proche de la référence enregistrée plutôt que d’égaler des temps absolus.

**Voir aussi :** [Performances](performance.md), [Notes de benchmark](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).

## Limites d’extension

### Qu’est-ce qui n’est pas pris en charge ?

L’enregistrement d’Overlays personnalisés, les indicateurs en script, DSL ou Python, l’export PNG ou JPEG et les sources de données de marché personnalisées ne sont pas pris en charge. `export_svg` renvoie seulement une chaîne SVG au niveau scène de la scène la plus récemment construite, pas une image bitmap rendue. Les indicateurs personnalisés sont exclusivement du Rust à la compilation.

**Voir aussi :** [Fonctionnalités](capabilities.md), [Référence de l’API View](api-view.md).

## Voir aussi

- [Premiers pas](getting-started.md) — installer les crates et exécuter les premiers exemples.
- [Fonctionnalités](capabilities.md) — la surface complète des fonctionnalités et les limites connues.
- [Versions et compatibilité](migration.md) — politique de version et étapes de mise à niveau.
- [Démo Web](web-demo.md) — aperçu navigateur et comportement d’intégration.
