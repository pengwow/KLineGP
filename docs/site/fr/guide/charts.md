---
title: Graphiques et panneaux
description: Styles de graphique, disposition multi-panneaux, ligne de dernier prix, infobulles du réticule et seuils de rendu LOD.
---

# Graphiques et panneaux

Cette page décrit ce que dessine le panneau de prix principal et comment le graphique est décomposé en panneaux : les six formes de `ChartStyle`, la configuration `ChartLayout` et `Pane`, la ligne de dernier prix facultative, le réticule et son infobulle OHLC, ainsi que les seuils de niveau de détail qui gardent les grandes séries fluides. Les données, les indicateurs et les échelles d’axes ont leurs propres guides ; voir les liens associés à la fin.

## Styles de graphique

`ChartStyle` choisit le mode de dessin de la série principale. Il n’affecte que la série de bougies principale : les sorties d’indicateurs, les axes, le panneau de volume et les données sous-jacentes restent inchangés. `ChartStyle::CandleSolid` est le défaut et correspond au rendu historique.

| Style | Dessin |
|---|---|
| `ChartStyle::CandleSolid` | Bougies pleines avec mèches sur toute la hauteur ; le défaut. |
| `ChartStyle::CandleStroke` | Toutes les bougies sont des contours creux, les mèches supérieure et inférieure étant dessinées séparément autour du corps. |
| `ChartStyle::CandleUpStroke` | Les bougies en hausse (`close > open`) sont creuses, les autres pleines. |
| `ChartStyle::CandleDownStroke` | Les bougies en baisse (`close < open`) sont creuses, les autres pleines. |
| `ChartStyle::Ohlc` | Barre verticale haut-bas avec un trait d’ouverture à gauche et un trait de clôture à droite, sans remplissage du corps. |
| `ChartStyle::Area` | Ligne brisée de clôture avec remplissage translucide jusqu’au bas de la zone de tracé ; les points isolés dessinent un petit point. |

- Les couleurs viennent du thème : `close >= open` utilise `Theme::up` (les barres à plat sont traitées comme en hausse), sinon `Theme::down` ; `Area` utilise `Theme::series_palette[0]` pour sa ligne. Il n’y a pas de réglages distincts pour la bordure, la mèche, la barre à plat ou le dégradé.
- `ChartStyle::ALL` liste les six styles dans un ordre fixe : plein, entièrement creux, hausse creuse, baisse creuse, OHLC, aire.
- `ChartStyle::as_str()` renvoie le nom snake_case stable (`candle_solid`, `candle_stroke`, `candle_up_stroke`, `candle_down_stroke`, `ohlc`, `area`), identique à la forme sérialisée, pour l’affichage ou la persistance côté hôte.
- À l’exécution, `chart_style()` lit le style courant et `set_chart_style(style, cx) -> bool` le bascule. Un vrai changement invalide seulement le cache de scène et demande un nouveau rendu ; il ne touche ni aux données ni au viewport. `ChartConfig.chart_style` définit le style initial.

## Panneaux et disposition

`ChartLayout { panes, x_axis_height, y_axis_width, gap }` décrit les panneaux empilés de haut en bas, plus l’axe temporel partagé en bas, la largeur de l’axe des prix externe et l’espace entre panneaux. La résolution de la disposition est une fonction pure ; elle ne panique jamais et ramène à zéro un espace dégénéré.

| Constante | Défaut | Signification |
|---|---|---|
| `DEFAULT_TIME_AXIS_HEIGHT` | 28.0 | Hauteur de l’axe temporel partagé en bas, px logiques. |
| `DEFAULT_PRICE_AXIS_WIDTH` | 76.0 | Largeur de chaque axe des prix externe, px logiques. |
| `DEFAULT_PANE_GAP` | 0.0 | Espace entre panneaux adjacents, px logiques. |
| `MIN_PANE_HEIGHT` | 60.0 | Hauteur minimale de chaque panneau, px logiques. |
| `DIVIDER_HIT_TOLERANCE` | 4.0 | Demi-hauteur de la bande de ciblage du séparateur, px logiques. |

- `Pane { id: PaneId, kind: PaneKind, height_ratio, y_axes, indicators }` contient l’identifiant de panneau, son type sémantique, son poids de hauteur avant normalisation, ses axes des prix et les identifiants d’instances d’indicateur qu’il affiche (dans l’ordre de la légende).
- `PaneKind` a trois variantes : `Main` (bougies et indicateurs du graphique principal), `Volume` (sous-panneau de volume) et `Indicator(IndicatorId)` (sous-panneau d’indicateur lié à cette instance). `PaneId` est un identifiant opaque basé sur zéro. Les dispositions initiales l’attribuent dans l’ordre, un panneau créé à l’exécution prend l’identifiant maximal courant plus un (vérifié pour le débordement), et supprimer un panneau ne renumérote jamais les autres.
- `ChartLayout::analysis_default()` construit la disposition d’analyse à quatre panneaux avec les ratios `[0.52, 0.16, 0.16, 0.16]` : `PaneId(0)` est `Main` lié à MA20/MA60, `PaneId(1)` est `Volume` lié à VOL, `PaneId(2)` est le panneau MACD et `PaneId(3)` le panneau RSI. Chaque panneau utilise un seul axe `YAxis::right_linear()`.
- `ChartLayout::single_main()` construit un seul panneau `Main` de ratio 1.0 et sans indicateur ; `ChartConfig::single_pane()` l’utilise avec une liste d’indicateurs vide.
- Glisser un séparateur : un appui à moins de `DIVIDER_HIT_TOLERANCE` (4.0 px logiques) de la frontière entre deux panneaux démarre un glissement qui n’ajuste que les ratios de hauteur de ces deux panneaux adjacents. Chaque panneau garde au moins `MIN_PANE_HEIGHT` (60 px logiques) ; une paire dont la hauteur combinée est trop faible est divisée également.
- La vue expose `layout()`, `solved_layout()` (la disposition résolue depuis l’image la plus récente, `None` avant le premier rendu) et `resizing_divider()` (l’index du séparateur en cours de glissement).
- Panneaux à l’exécution : `create_indicator_pane(key, PaneInsert, cx)` et `create_registered_indicator_pane(key, PaneInsert, cx)` ajoutent atomiquement un panneau d’indicateur et son instance. `PaneInsert::After(PaneId)` insère après un panneau existant et échoue sans changement si la cible est inconnue ; `PaneInsert::End` ajoute en fin de disposition complète. Un nouveau panneau prend par défaut un ratio de hauteur de 0.16 et un seul axe linéaire à droite ; les ratios existants ne bougent pas, et tout échec de validation ne laisse ni panneau vide ni changement d’ensemble d’indicateurs, de disposition ou de cache.
- Les identifiants de panneau sont stables : les dispositions initiales les attribuent dans l’ordre, un panneau créé à l’exécution prend l’identifiant maximal courant plus un (vérifié pour le débordement), et supprimer un panneau ne renumérote jamais les autres. `remove_pane(pane, cx)` supprime un panneau non principal et ses indicateurs (le panneau principal est refusé) ; `remove_indicator` supprime toujours un panneau non principal dès que son dernier indicateur a disparu. Supprimer le panneau maximisé, y compris via cette suppression automatique, restaure d’abord la disposition complète.
- `set_pane_height_ratio(pane, ratio, cx)` ne modifie que le poids configuré (fini et `> 0`) ; il ne recalcule pas la géométrie et ne réinitialise pas l’interaction. `set_pane_maximized(pane, cx)` / `maximized_pane()` maximisent un panneau ou restaurent la disposition complète avec `None` : seule une disposition temporaire à un seul panneau est résolue, tandis que `layout()` conserve la configuration complète. Les panneaux masqués renvoient `None` pour `visible_range`, la conversion en pixels, `y_axis_layouts`, `axis_scales` et `price_scale`, et `x_axis` suit le bas du panneau maximisé.
- Quand le panneau principal est masqué par la maximisation d’un autre panneau, les Overlays du panneau principal, les marqueurs d’événements du panneau principal, les cartes de détail des marqueurs et la ligne/bulle de dernier prix ne sont ni dessinés ni testés au ciblage (`overlay_hit_at` et `overlay_handle_rects` renvoient vide, et un outil Overlay actif ne peut pas commencer sur un panneau d’indicateur) ; les marqueurs dont le `pane` est le panneau maximisé sont disposés et testés au ciblage dans la zone de tracé de ce panneau, et restaurer le panneau principal ou annuler la maximisation reconstruit ces couches.
- `PanesChanged` est émis lorsque la disposition configurée change réellement : nombre ou ordre des panneaux, `id`, `kind` ou `height_ratio` d’un panneau, ou panneau maximisé ; la charge utile transporte la disposition configurée complète même en mode maximisé et signale `maximized` séparément, tandis que les changements portant uniquement sur `y_axes` ou `indicators` sont ignorés. `set_pane_height_ratio` l’émet en cas de succès, tout comme la création/suppression de panneaux, `set_pane_maximized`, `remove_indicator` lorsqu’il supprime un panneau, et la fin d’un glisser de séparateur lorsqu’un ratio a changé.
- Un glisser de séparateur n’émet aucun `PanesChanged` pendant le glissement ; au relâchement, à la sortie de la souris qui termine le glisser ou à la perte de focus, il émet d’abord `PanesChanged` uniquement si un ratio a réellement changé, puis exactement un `PaneDividerDragged` (`divider_index` correspond à `resizing_divider()` et gauche/droite sont les ids des panneaux adjacents au début du glisser). Un relâchement sans mouvement n’émet que `PaneDividerDragged` ; une fin ou une annulation programmatique n’émet aucun `PaneDividerDragged` (un changement de ratio pendant le glissement peut encore apparaître dans un `PanesChanged` ultérieur ou immédiat).

`ChartConfig.responsive_price_axis` (défaut `false`) bascule l’axe des prix vers un style compact quand la largeur du viewport est inférieure à 1280 px logiques, y compris une largeur d’axe de 56 px et des textes de graduation et de bulle plus petits ; le `layout.y_axis_width` configuré reste la base grand écran. Voir [Configuration et mise en page](api-config.md) pour les seuils et tailles exacts.

## Ligne de dernier prix

`ChartConfig.show_last_price_line` vaut `false` par défaut. Activée, le panneau principal dessine une ligne horizontale en pointillés au dernier cours de clôture et affiche une étiquette de même couleur sur l’axe des prix droit.

- La ligne suit la clôture de la dernière barre et est mise à jour par `push_tick` et `set_data` ; quand le prix quitte la plage visible, la ligne et l’étiquette sont masquées au lieu d’être ramenées à un bord.
- C’est une primitive d’affichage dessinée sur la zone de tracé, et non un Overlay modifiable : elle ne figure pas dans la liste des Overlays et ne peut être ni sélectionnée, ni glissée, ni restylée, ni supprimée.
- Le bord droit de la bulle d’étiquette coïncide avec le bord droit de l’axe des prix et sa largeur n’est jamais inférieure à la largeur de l’axe. Quand l’axe est trop étroit, la bulle s’étend vers la gauche dans la zone de tracé principale ; sa largeur est estimée à partir du texte réservé avant le repli des zéros finaux, de sorte qu’elle ne vacille pas entre graduations dans une même plage de valeurs.
- Les étiquettes de graduation de l’axe des prix qui croisent verticalement la bulle ne sont pas dessinées, afin que la bulle n’affiche jamais de valeurs partielles ou dupliquées.

## Réticule et infobulles

Le déplacement du pointeur met à jour le réticule, qui s’aimante à la barre la plus proche et émet `CrosshairChanged`. Survoler une barre affiche l’infobulle OHLC, par défaut sur sept lignes.

- `TooltipFormatter` remplace uniquement le texte et le nombre de lignes de l’infobulle ; il ne change ni le réticule, ni les bulles d’axe, ni le panneau ciblé, ni les données, ni le viewport.
- Un formateur peut renvoyer au plus `MAX_TOOLTIP_LINES = 32` lignes ; les lignes en trop sont tronquées aux 32 premières. Renvoyer une liste vide masque l’infobulle. Si l’une des lignes conservées est vide ou contient des caractères de contrôle (y compris des sauts de ligne ou des tabulations), tout le résultat revient aux sept lignes intégrées.
- Tant que la carte de détail épinglée d’un marqueur d’événement est visible, l’infobulle OHLC est supprimée ; fermer la carte restaure le comportement d’origine du `TooltipFormatter`.

## LOD et grandes données

`LodLevel` choisit une stratégie de dessin à partir de `bar_width` (px logiques par barre). `decide_lod(bar_width)` mappe la valeur vers un niveau ; NaN, les valeurs négatives et 0 donnent `Column`.

| Niveau | `bar_width` (px logiques par barre) | Dessin |
|---|---|---|
| `LodLevel::Full` | `>= 3.0` | Quad de corps plus ligne de mèche par barre. |
| `LodLevel::Thin` | `[1.5, 3.0)` | Corps d’un pixel plus ligne de mèche. |
| `LodLevel::Line` | `[0.6, 1.5)` | Ligne verticale haut-bas uniquement. |
| `LodLevel::Column` | `< 0.6` (aussi NaN, négatif ou 0) | Agrégation par colonne de pixels ; une ligne verticale par colonne. |

- Repli de `ChartStyle` : tous les styles sauf `Area` reviennent au corps fin en `Thin` ; tous les styles reviennent aux lignes verticales haut-bas ou à l’agrégation par colonne en `Line` et `Column`.
- `Area` dessine la ligne brisée de clôture et le remplissage en `Full` et `Thin`, et utilise le même repli dense en `Line` et `Column` afin qu’une forte densité n’entraîne jamais de coût de contour ou de remplissage par barre.
- `Series` conserve des résumés de blocs de `64-bar` pour les barres clôturées (extrêmes globaux et minimum/maximum/ouverture/clôture par bloc). Avec la synchronisation incrémentale des indicateurs et l’agrégation exacte par colonne, ils gardent les grandes séries rapides ; voir [Performances](performance.md) pour les charges fixes et les portes.

## Exemple : style initial, bascule à l’exécution et requêtes

Définissez la forme initiale dans `ChartConfig`, puis basculez-la à l’exécution une fois la vue créée :

```rust
let config = ChartConfig {
    chart_style: ChartStyle::CandleStroke,
    show_last_price_line: true,
    ..ChartConfig::default()
};
// Switch styles at runtime: only the scene cache is invalidated and a repaint requested.
view.set_chart_style(ChartStyle::Ohlc, cx);
```

`chart_style()` renvoie la valeur courante, `set_chart_style` renvoie `false` quand le style est inchangé, et aucun des deux appels ne change les données, les indicateurs, les Overlays ou le viewport. La géométrie des panneaux peut être interrogée via `layout()` et `solved_layout()`, et les glissements de séparateur via `resizing_divider()`.

## Limites

- Les couleurs des bougies sont fixées à `Theme::up` et `Theme::down`, et `Area` à `Theme::series_palette[0]` ; il n’y a pas de réglages distincts pour la bordure, la mèche, la barre à plat ou le dégradé.
- La ligne de dernier prix est uniquement d’affichage : ce n’est pas un Overlay, elle ne peut pas être modifiée et disparaît quand le dernier prix sort de la plage visible de l’axe.
- La hauteur minimale d’un panneau est de 60 px logiques ; quand la hauteur disponible est trop faible, les panneaux retombent sur une division égale au lieu de paniquer.
- Tant qu’une carte de détail de marqueur est épinglée, l’infobulle OHLC est supprimée.

## Voir aussi

- [Configuration et mise en page](api-config.md) — champs `ChartConfig` dont `chart_style`, `show_last_price_line`, `layout` et `single_pane`.
- [Axes et formatage](axes-and-formatting.md) — `YAxis`, modes d’échelle de prix et formateurs d’étiquettes.
- [Thèmes et apparence](theming.md) — les jetons de thème qui colorent les bougies, le remplissage d’aire et la ligne de dernier prix.
- [Performances](performance.md) — les paliers LOD, les résumés de blocs `64-bar` et les portes de régression.
- [Dessin et Overlays](overlays.md) — en quoi la ligne de dernier prix diffère des Overlays modifiables.
- [Référence de l’API View](api-view.md) — la liste complète des méthodes pour les requêtes de disposition, de style et d’export.
