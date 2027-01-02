---
title: Configuration et mise en page
description: Chaque champ ChartConfig et sa valeur par défaut, ainsi que la disposition d’analyse par défaut, les types de panneaux et les liaisons d’indicateurs.
---

# Configuration et mise en page

`ChartConfig` est la configuration de construction de `KLineChartView`. Elle porte le style initial du graphique principal, la substitution du mode de prix pour l’axe principal du panneau principal, les paramètres de viewport, la disposition des panneaux, les liaisons d’indicateurs, les options d’affichage, le fuseau horaire du graphique, l’option d’axe de prix réactif, les surcharges de thème, les formateurs et les raccourcis clavier. Cette page liste chaque champ avec sa valeur par défaut, puis décrit la disposition d’analyse par défaut et la façon dont la configuration se partage entre la construction et les setters d’exécution.

## Champs de ChartConfig

| Champ | Type | Défaut | Rôle |
|---|---|---|---|
| `chart_style` | `ChartStyle` | `ChartStyle::CandleSolid` | Forme de dessin de la série principale. |
| `price_scale_mode` | `PriceScaleMode` | `PriceScaleMode::Linear` | Remplace le mode d’échelle de prix de l’axe principal du panneau principal ; les autres axes gardent leur propre `YAxis.mode`. |
| `bar_width` | `f64` | `DEFAULT_BAR_WIDTH` (8.0) | Espacement initial des barres en px logiques par barre. |
| `right_padding_ratio` | `f64` | `DEFAULT_RIGHT_PADDING_RATIO` (0.08) | Marge droite en proportion de la largeur de la zone de tracé. |
| `font_family` | `Option<SharedString>` | `None` | Famille de polices ; `None` utilise la valeur GPUI par défaut `.SystemUIFont`. |
| `diagnostics` | `bool` | `false` | Affiche des diagnostics de rendu pour la première image et toutes les 60 images ; il ne change pas la sémantique de rendu. |
| `layout` | `ChartLayout` | `ChartLayout::analysis_default()` | Disposition initiale des panneaux, y compris les ids d’indicateur référencés par chaque panneau. |
| `indicators` | `Vec<IndicatorBinding>` | `default_analysis_indicators()` | Liaisons d’indicateurs initiales consommées à la construction. |
| `load_page_size` | `usize` | `DEFAULT_LOAD_LIMIT` (500) | Nombre de barres demandées par `load_latest` et les requêtes de pages plus anciennes. |
| `overlay_toolbar` | `bool` | `false` | Rend la barre d’outils des Overlays qui passe à la ligne au-dessus du graphique quand `true`. |
| `display` | `DisplayOptions` | `DisplayOptions::default()` | Précision globale des prix et des volumes, regroupement, zéros finaux et suffixe d’infobulle ; la précision par symbole est une surcharge d’exécution et non un champ de `ChartConfig`. |
| `time_zone` | `ChartTimeZone` | `ChartTimeZone::default()` (`Fixed(TimeZoneOffset::UTC)`) | Fuseau horaire au niveau du graphique pour les libellés de l’axe temporel, les bulles du réticule, les heures et suffixes d’infobulle. À définir via `ChartTimeZone::fixed(offset)`, `ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)` ou, avec la feature `iana-timezone`, `ChartTimeZone::iana(identifier)`. |
| `theme_toggle` | `bool` | `false` | Ajoute un bouton de thème quand `overlay_toolbar` vaut aussi `true`. |
| `overlay_toolbar_groups` | `bool` | `false` | Replie les 18 outils de dessin dans quatre menus groupés quand la barre d’outils est affichée. |
| `overlay_style_editor` | `bool` | `false` | Affiche le panneau de style de l’Overlay sélectionné (`316 × 166`) en haut à droite du graphique (8 pastilles, Solid / Dashed / Dotted, préréglages d’épaisseur, saisie hex de couleur, remplissage, étiquettes, réinitialisation, fermeture). |
| `show_last_price_line` | `bool` | `false` | Dessine une ligne horizontale en pointillés au dernier cours de clôture avec une étiquette de prix correspondante sur l’axe droit. |
| `responsive_price_axis` | `bool` | `false` | Active le basculement réactif de l’axe des prix selon la largeur du viewport de la fenêtre. Quand la largeur du viewport est inférieure à `COMPACT_PRICE_AXIS_BREAKPOINT` (1280 px logiques), l’axe des prix utilise le style compact : `COMPACT_PRICE_AXIS_WIDTH` (56 px logiques), texte de graduation de prix et de bulle de 11 px, retrait des libellés de 6 px et hauteur de bulle de 18 px ; sinon `layout.y_axis_width` et le style standard (12 px/8 px/20 px) sont conservés. Seuls les graduations de prix, l’étiquette de dernier prix et la bulle de prix du réticule changent ; l’axe temporel, l’infobulle OHLC, les lignes de grille et les autres primitives sont inchangés. `layout.y_axis_width` reste la base grand écran, et `axis_layout_options()` renvoie la valeur configurée plutôt que la largeur compacte. |
| `locale` | `Locale` | `Locale::ZhCn` | Langue de l’interface. |
| `tick_formatters` | `AxisTickFormatters` | vide | Callbacks facultatifs de libellés de graduations des axes de prix et de temps. |
| `tooltip_formatter` | `TooltipFormatter` | vide | Callback facultatif des lignes de l’infobulle OHLC. |
| `theme_overrides` | `ThemeOverrides` | vide | Surcharges partielles de jetons appliquées par-dessus le thème de base. |
| `hotkeys` | `HotkeyBindings` | default | Touches de navigation intégrées activées, sans remplacement `with_binding` ni raccourci applicatif `with_custom_binding`. La couche par défaut implicite inclut les touches non modifiées `[` (PreviousMarker) et `]` (NextMarker) de navigation des marqueurs ; `with_builtin_enabled(false)` les désactive avec les autres valeurs par défaut intégrées, tandis qu’un `with_binding` explicite pour ces touches l’emporte toujours. |
| `zoom_enabled` | `bool` | `true` | Autorise les gestes et raccourcis de l’utilisateur à zoomer (molette, zoom clavier et `ZoomIn`/`ZoomOut`) ; le `zoom_at_*` programmatique reste disponible. |
| `scroll_enabled` | `bool` | `true` | Autorise les gestes et raccourcis de l’utilisateur à défiler (glissement gauche, navigation clavier et `Scroll*`) ; le `scroll_*` programmatique et `set_viewport` restent disponibles. |
| `history_capacity` | `usize` | `DEFAULT_HISTORY_CAPACITY` (100) | Capacité de l’historique d’édition des Overlays ; `0` désactive l’enregistrement de l’historique. Voir [Dessin et Overlays](overlays.md). |

`display` reste le repli global, y compris pour `price_precision` et `volume_precision`. `SymbolMeta` ne fait pas partie de `ChartConfig` ; installez-le à l’exécution avec `set_symbol_meta(meta, cx)`. La précision du symbole remplace la précision globale correspondante, tandis que les champs du symbole non définis retombent sur `display`.

## Constructeurs

| Constructeur | Résultat |
|---|---|
| `ChartConfig::default()` | La disposition d’analyse à quatre panneaux avec les cinq liaisons d’indicateurs par défaut et tous les autres champs à leur valeur par défaut. |
| `ChartConfig::single_pane()` | Un seul panneau principal sans indicateur ; tous les autres champs sont égaux à ceux de `ChartConfig::default()`. |

## Disposition d’analyse par défaut

`ChartLayout` contient `panes: Vec<Pane>` ainsi que les valeurs partagées `x_axis_height`, `y_axis_width` et `gap`. Ses valeurs par défaut sont `DEFAULT_TIME_AXIS_HEIGHT` (28 px logiques), `DEFAULT_PRICE_AXIS_WIDTH` (76 px logiques) et `DEFAULT_PANE_GAP` (0 px logique) ; `MIN_PANE_HEIGHT` vaut 60 px logiques. `AxisLayoutOptions` utilise les mêmes trois défauts.

`ChartLayout::analysis_default()` construit quatre panneaux avec les ratios de hauteur `[0.52, 0.16, 0.16, 0.16]` :

| Panneau | Type | Ratio de hauteur | Indicateurs | Axes Y |
|---|---|---|---|---|
| `PaneId(0)` | `PaneKind::Main` | 0.52 | `IndicatorId(0)`, `IndicatorId(1)` | `vec![YAxis::right_linear()]` |
| `PaneId(1)` | `PaneKind::Volume` | 0.16 | `IndicatorId(2)` | `vec![YAxis::right_linear()]` |
| `PaneId(2)` | `PaneKind::Indicator(IndicatorId(3))` | 0.16 | `IndicatorId(3)` | `vec![YAxis::right_linear()]` |
| `PaneId(3)` | `PaneKind::Indicator(IndicatorId(4))` | 0.16 | `IndicatorId(4)` | `vec![YAxis::right_linear()]` |

`ChartLayout::single_main()` construit un seul panneau principal `PaneId(0)` de ratio 1.0 et sans indicateur. `PaneKind` a trois variantes : `Main` pour le panneau en chandeliers, `Volume` pour le panneau de volume, et `Indicator(IndicatorId)` pour un sous-panneau d’indicateur portant son id d’indicateur principal.

Chaque `Pane` possède les champs suivants :

| Champ | Type | Signification |
|---|---|---|
| `id` | `PaneId` | Identifiant de panneau basé sur zéro. |
| `kind` | `PaneKind` | Type sémantique du panneau. |
| `height_ratio` | `f64` | Poids de hauteur normalisé lors de la résolution de la disposition. |
| `y_axes` | `Vec<YAxis>` | Axes de prix du panneau ; le premier est l’axe principal. |
| `indicators` | `Vec<IndicatorId>` | Ids d’instances d’indicateur référencés par le panneau, dans l’ordre de la légende. |

`default_analysis_indicators()` renvoie les cinq entrées `IndicatorBinding` utilisées par la disposition par défaut. Chaque liaison est `{ id, pane, key, y_axis_id }` ; chaque liaison par défaut a `y_axis_id = None`.

| Id de liaison | Clé d’indicateur | Panneau | Axe Y |
|---|---|---|---|
| `IndicatorId(0)` | MA(20) | `PaneId(0)` | `None` |
| `IndicatorId(1)` | MA(60) | `PaneId(0)` | `None` |
| `IndicatorId(2)` | VOL() | `PaneId(1)` | `None` |
| `IndicatorId(3)` | MACD(12,26,9) | `PaneId(2)` | `None` |
| `IndicatorId(4)` | RSI([6,12,24]) | `PaneId(3)` | `None` |

## Construction ou exécution

Certains champs ne prennent effet qu’à la construction ou doivent être modifiés par une méthode dédiée :

- `font_family` n’a pas de setter à l’exécution ; il est fixe pour la durée de vie de la vue.
- `bar_width` et le viewport sont mis à jour via `set_viewport` et les API de zoom plutôt que par `ChartConfig` à nouveau.
- `price_scale_mode` remplace le mode de l’axe principal du panneau principal ; chaque autre axe utilise son propre `YAxis.mode`. Modifiez les autres axes individuellement avec `update_y_axis`.
- `responsive_price_axis` est une option de construction sans setter à l’exécution, choisissez-la donc lors de la création de la vue.
- `load_page_size` est consommé à la construction par le contrôleur de chargement.
- `layout` peut être ajusté à l’exécution avec `add_y_axis`, `update_y_axis`, `remove_y_axis` et les méthodes de création/suppression d’indicateurs.
- `chart_style`, `display`, `time_zone`, `locale`, `tick_formatters`, `tooltip_formatter`, `theme_overrides` et `hotkeys` ont des setters à l’exécution ; voir les tableaux de méthodes groupées dans la [Référence de l’API View](api-view.md). `set_time_zone(zone, cx)` invalide la scène et notifie seulement lorsque le fuseau change réellement.
- `zoom_enabled` et `scroll_enabled` peuvent être basculés à l’exécution via les getters et setters de la vue (`zoom_enabled()`, `set_zoom_enabled(enabled)`, `scroll_enabled()`, `set_scroll_enabled(enabled)`) ; une modification ne redessine pas et ne conditionne que les gestes et raccourcis de l’utilisateur, laissant intactes les API programmatiques, le réticule, la sélection et le cache de scène.

## Marqueurs et chaînage de vues

`ChartConfig` ne porte ni liste de marqueurs ni groupe de chaînage ; les deux sont un état d’exécution appartenant à l’hôte et partagé entre les vues :

- Les marqueurs sont fournis avec `view.replace_markers(list, cx)` et effacés avec `clear_markers(cx)` ; `ChartMarker::pane` vaut par défaut `PaneId(0)`, de sorte que les hôtes monopanneau conservent le comportement de 0.7 sans champs supplémentaires. Les listes de marqueurs ne font pas partie de `workspace_store` ni de `ChartConfig` ; utilisez `klinegp::marker_store` si une persistance côté hôte est nécessaire.
- `ChartLinkGroup` est créé par l’hôte (`ChartLinkGroup::new()`) et partagé en clonant le handle vers chaque vue via `view.set_link_group(Some(group), cx)` ; ce n’est pas un champ de `ChartConfig`, il n’est pas sérialisé et n’entre pas dans les instantanés d’espace de travail. Seules les vues GPUI le prennent en charge.
- La navigation clavier des marqueurs utilise la configuration `hotkeys` ci-dessus : les liaisons par défaut `[`/`]` peuvent être remplacées avec `with_binding`, désactivées avec `with_builtin_enabled(false)` ou modifiées à l’exécution avec `set_hotkeys`.

## Limites

- Les types de champs et les valeurs par défaut suivent le code source ; cette page ne liste pas les signatures de méthodes de `KLineChartView`.
- `diagnostics` contrôle uniquement l’impression de diagnostics et ne change pas la sémantique de rendu.
- `load_page_size` affecte le contrôleur de chargement propre à la vue ; un hôte qui applique les résultats manuellement décide de sa propre taille de page.
- `single_pane()` ne change que `layout` et `indicators` ; tous les autres champs sont égaux à `ChartConfig::default()`.
- Les `theme_overrides` se superposent au thème passé à `KLineChartView::new` et restent effectifs au travers de `set_theme`.
- Les listes de marqueurs, l’état d’interaction des marqueurs et l’appartenance au groupe de chaînage ne sont pas de la configuration et ne sont pas restaurés par `workspace_store` ; voir [Marqueurs d’événements](markers.md) et [Interaction et raccourcis](interaction.md).

## Voir aussi

- [Référence de l’API View](api-view.md) — setters d’exécution et tableaux de méthodes complets.
- [Types de données de base](api-types.md) — référence au niveau des champs pour `ChartLayout`, `Pane`, `YAxis` et les liaisons d’indicateurs.
- [Axes et formatage](axes-and-formatting.md) — modes d’axes, options de disposition et options d’affichage.
- [Thèmes et apparence](theming.md) — jetons de thème, surcharges et styles de graphique.
