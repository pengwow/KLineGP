---
title: Axes et formatage
description: Plusieurs axes Y par panneau, modes d’échelle de prix, options de disposition des axes, précision et fuseau horaire d’affichage, formateurs de graduations et d’infobulle.
---

# Axes et formatage

Chaque panneau possède une liste ordonnée d’axes Y et un axe temporel inférieur partagé. Un panneau peut afficher un axe principal plus des axes externes ou internes supplémentaires de chaque côté, chacun avec son mode d’échelle de prix, sa direction et sa plage fixe. Le formatage vient par-dessus : `DisplayOptions` contrôle la précision, le regroupement et les zéros finaux, la `ChartTimeZone` au niveau du graphique contrôle par horodatage les libellés de l’axe temporel, les bulles et les heures des infobulles, tandis que des callbacks facultatifs remplacent les libellés de graduations d’axe et les lignes de l’infobulle OHLC.

## Plusieurs axes Y

Une valeur `YAxis` configure un axe. Les panneaux les stockent dans `y_axes` dans l’ordre de dessin.

| Champ | Type | Signification |
|---|---|---|
| `id` | `YAxisId` | Identifiant stable local au panneau. `YAxisId::PRIMARY` vaut `YAxisId(0)` et constitue le défaut. |
| `side` | `YAxisSide` | `Left` ou `Right`. Pour les axes externes, il choisit le côté ; pour les axes internes, il choisit le bord de la zone de tracé qui porte la bande de libellés. |
| `inside` | `bool` | Dessine l’axe dans une bande de libellés à l’intérieur de la zone de tracé au lieu de réserver une largeur externe. |
| `mode` | `PriceScaleMode` | Mode de correspondance des prix : `Linear`, `Log` ou `Percent`. |
| `reverse` | `bool` | Inverse la direction verticale des prix quand `true` (les prix élevés apparaissent plus bas). |
| `range` | `AxisRange` | `Auto` ou une plage de prix bruts fixe. |

`YAxis::right_linear()` est le défaut et le modèle utilisé par chaque panneau créé par les dispositions par défaut : id `YAxisId::PRIMARY`, côté `Right`, externe (`inside = false`), `Linear`, `reverse = false` et `AxisRange::Auto`. `YAxis::new(id, side, mode)` crée un axe supplémentaire avec les mêmes défauts sauf l’id, le côté et le mode indiqués. Enchaînez `with_inside`, `with_reverse`, `with_range` et `with_auto_range` pour l’ajuster.

## Sémantique des axes

- Dans un même panneau, la première entrée de `y_axes` est l’axe principal. Un indicateur lié avec `None`, ou lié à un id inexistant, revient à cet axe principal.
- Un axe avec `inside = true` occupe seulement une bande de libellés à l’intérieur de la zone de tracé et ne réduit pas la largeur de celle-ci.
- Chaque axe externe du même côté prend sa propre copie de la largeur d’axe Y configurée ; les axes externes gauche et droit consomment la largeur de leur côté respectif.
- La disposition des axes est recalculée dès que les axes, les liaisons, les modes ou les options de disposition changent ; les liaisons d’indicateurs sont stockées séparément des définitions d’axes.

## Plages d’axes

- `AxisRange` a deux formes : `Auto` (le défaut) et `Fixed { min, max }`. Auto met à l’échelle à partir des données liées visibles ; Fixed utilise le domaine de prix bruts fourni et désactive le calcul automatique de plage.
- Une plage fixe ne prend effet que si ses deux bornes sont finies et `min < max`. Toute autre plage fixe revient à `Auto`.
- Combiner une plage fixe avec `PriceScaleMode::Log` exige en plus `min > 0`.
- `Percent` exécute toujours la mise à l’échelle automatique pour obtenir un prix de référence positif, puis applique les bornes inférieure et supérieure fixes à l’échelle résultante.

## Modes d’échelle de prix

| Mode | Correspondance et sémantique des libellés |
|---|---|
| `PriceScaleMode::Linear` | Associe linéairement le prix brut à la hauteur de la zone de tracé. Les graduations et infobulles affichent les prix bruts. |
| `PriceScaleMode::Log` | Associe linéairement le logarithme naturel du prix. Les prix nuls ou négatifs ne peuvent pas être associés et la plage fixe exige `min > 0`. |
| `PriceScaleMode::Percent` | La correspondance de position est identique à `Linear`. `reference_price` est la clôture de la première barre visible et sert aux libellés en pourcentage et aux conversions. |

`ChartConfig.price_scale_mode` remplace le mode de l’axe principal du panneau principal ; tous les autres axes continuent d’utiliser leur propre `YAxis.mode`. Utilisez `update_y_axis` pour modifier un axe non principal ou un axe d’un autre panneau.

## API de la vue pour les axes

| Méthode | Comportement |
|---|---|
| `y_axes(pane)` | Axes Y configurés du panneau dans l’ordre de dessin ; le premier est l’axe principal. `None` pour un panneau inconnu. |
| `y_axis(pane, axis_id)` | Recherche un axe configuré par son id stable. |
| `y_axis_layouts(pane)` | Rectangles résolus de chaque axe du panneau dans la dernière disposition ; `None` avant la première disposition ou pour un panneau inconnu. |
| `axis_scales(pane)` | Échelles de prix résolues par axe à partir de la scène la plus récemment construite ; `None` quand rien n’a été construit ou que le cache de scène est périmé. |
| `price_scale(pane)` | `PriceScale` résolue de l’axe principal du panneau. |
| `add_y_axis(pane, axis, cx)` | Ajoute un axe à l’exécution. Un id en double ou un panneau inconnu renvoie `false`. Si `y_axes` était vide, le nouvel axe devient principal. |
| `update_y_axis(pane, axis, cx)` | Remplace l’axe de même id. Un id inconnu ou une valeur égale renvoie `false`. |
| `remove_y_axis(pane, axis_id, cx)` | Supprime un axe. Les indicateurs explicitement liés à l’axe supprimé sont réinitialisés sur l’axe principal (`None`). Quand l’axe principal est supprimé, les liaisons `None` suivent automatiquement le nouveau premier axe ; quand aucun axe ne reste, le panneau réutilise l’axe implicite `YAxisId::PRIMARY`. |
| `set_indicator_axis(id, y_axis_id, cx)` | Lie un indicateur à un axe de son panneau ; `None` ou un id inconnu signifie l’axe principal. Renvoie `false` quand la liaison est inchangée. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | Convertit un index de données continu et un prix brut en pixels logiques locaux à la scène avec l’axe indiqué. Il n’y a pas de repli sur un axe inconnu : un axe inconnu, une scène non dessinée, un cache invalidé ou une entrée non finie renvoient `None`. |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | Même conversion en partant d’un horodatage en millisecondes UTC sur l’axe indiqué. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | Conversion inverse sur l’axe indiqué. |

Les conversions `*_on_axis` utilisent l’échelle résolue de cet axe, ainsi `reverse` et une plage fixe se reflètent dans la coordonnée y renvoyée. Les méthodes simples `convert_to_pixel` et `convert_from_pixel` utilisent toujours l’axe principal du panneau.

## Options de disposition des axes

`AxisLayoutOptions` contient les trois dimensions partagées utilisées par la résolution de disposition. Ses valeurs par défaut sont les constantes de disposition :

| Champ | Type | Constante par défaut |
|---|---|---|
| `x_axis_height` | `f64` | `DEFAULT_TIME_AXIS_HEIGHT` (28 px logiques) |
| `y_axis_width` | `f64` | `DEFAULT_PRICE_AXIS_WIDTH` (76 px logiques) |
| `gap` | `f64` | `DEFAULT_PANE_GAP` (0 px logique) |

- `AxisLayoutOptions::new(x_axis_height, y_axis_width, gap)` construit une valeur sans validation ; `is_valid()` exige que les trois valeurs soient finies et non négatives (zéro est autorisé).
- Enchaînez `with_x_axis_height`, `with_y_axis_width` et `with_gap` pour ajuster des champs individuels.
- `axis_layout_options()` lit les options courantes et `set_axis_layout_options(options, cx)` les remplace atomiquement. Une valeur invalide ou inchangée renvoie `false` sans modifier la disposition, le cache ni l’état ; un appel réussi résout à nouveau la disposition avec le rectangle disponible le plus récent et demande un nouveau rendu.
- `x_axis_height` est partagé par l’axe temporel inférieur, `y_axis_width` est la largeur de chaque axe de prix externe et `gap` sépare les panneaux adjacents.

## Options d’affichage

`DisplayOptions` contrôle la présentation numérique et les suffixes de fuseau horaire et reste `Copy`. Ses valeurs par défaut sont `price_precision = None`, `volume_precision = None`, `group_thousands = true`, `trim_trailing_zeros = true` et `show_timezone_suffix = false`. Les règles de fuseau horaire résident dans la `ChartTimeZone` au niveau du graphique, pas dans `DisplayOptions` ; le champ `timezone` et la méthode `format_tooltip_time` supprimés sont décrits dans [Versions et compatibilité](migration.md).

| Champ | Type | Défaut | Signification |
|---|---|---|---|
| `price_precision` | `Option<u8>` | `None` | `None` adapte 2..=12 décimales selon le pas de graduation ou la valeur de l’infobulle ; `Some` impose ce nombre de décimales, borné à `0..=MAX_PRICE_PRECISION`. |
| `volume_precision` | `Option<u8>` | `None` | `None` conserve le format historique à deux décimales pour le volume ; `Some` impose ce nombre de décimales, limité à `0..=MAX_PRICE_PRECISION`. |
| `group_thousands` | `bool` | `true` | Insère des séparateurs de milliers `,` uniquement dans la partie entière. |
| `trim_trailing_zeros` | `bool` | `true` | Supprime les zéros fractionnaires finaux et un point décimal final. |
| `show_timezone_suffix` | `bool` | `false` | Ajoute aux heures des infobulles le libellé de fuseau horaire résolu (par exemple ` UTC+8`, ou ` UTC-5` / ` UTC-4` de part et d’autre d’un changement d’heure). |

Les deux champs de précision sont limités à `0..=MAX_PRICE_PRECISION` (12) : par exemple, `Some(255)` formate avec 12 décimales. `SymbolMeta` prime sur les `DisplayOptions` globaux ; une précision par symbole non définie retombe sur la valeur globale. `DisplayOptions::with_symbol_meta(meta)` est le seul point de fusion et applique `meta.price_precision.or(display.price_precision)` et `meta.volume_precision.or(display.volume_precision)`. Les vues fusionnent les métadonnées courantes du symbole dans leurs options d’affichage effectives ; les hôtes définissent donc normalement l’un ou l’autre plutôt que de les combiner manuellement.

## Fuseaux horaires du graphique

Le fuseau horaire est une `ChartTimeZone` au niveau du graphique, ce n’est plus un champ de `DisplayOptions`. `DisplayOptions` reste `Copy` ; `ChartTimeZone` est `Clone` mais pas `Copy` et prend deux formes : un décalage fixe (`ChartTimeZone::fixed(offset)`) ou un résolveur hôte (`ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)`). `ChartTimeZone::default()` vaut `ChartTimeZone::fixed(TimeZoneOffset::UTC)`.

| Méthode | Comportement |
|---|---|
| `fixed(offset)` | Enveloppe un `TimeZoneOffset` ; chaque horodatage se résout au même décalage. |
| `resolver(Arc<dyn TimeZoneResolver>)` | Résout chaque horodatage via le résolveur hôte. |
| `iana(identifier)` | Constructeur conditionné par la feature, renvoyant `Result<ChartTimeZone, IanaTimeZoneError>` ; nécessite la feature `iana-timezone`. |
| `offset_at(utc_ms)` | `TimeZoneOffset` résolu à cet horodatage UTC. |
| `label_at(utc_ms)` | Libellé d’affichage pour cet horodatage : libellé de décalage pour les zones fixes ou `label_at` du résolveur. |
| `format_tooltip_time(ts_ms, show_suffix)` | Formate `YYYY-MM-DD HH:mm` dans la zone et ajoute un espace puis `label_at(ts_ms)` si `show_suffix` est vrai. |
| `fixed_offset()` | Renvoie `Some(TimeZoneOffset)` pour les zones fixes et `None` pour les résolveurs. |
| `identifier()` | Renvoie l’identifiant IANA du résolveur lorsqu’il existe ; `None` pour les zones fixes et les résolveurs personnalisés sans identifiant. |

`TimeZoneResolver` est un trait implémenté par l’hôte (`Send + Sync + 'static`) : `offset_at(&self, utc_ms: i64) -> TimeZoneOffset` est requis, `label_at(&self, utc_ms: i64) -> String` renvoie par défaut le libellé de décalage, et `identifier(&self) -> Option<&str>` vaut `None` par défaut. Le résolveur est interrogé une fois par horodatage affiché lors du formatage ; il doit donc être déterministe et peu coûteux. La bibliothèque ne lit jamais le fuseau horaire système ni l’heure courante. `TimeZoneOffset` garantit que le décalage renvoyé est dans `-840..=840`.

Les libellés de graduations de l’axe temporel, les bulles temporelles du réticule, les heures des infobulles OHLC, les libellés de `show_timezone_suffix` et `TimeLabelContext.timezone` se résolvent tous à l’horodatage de la barre ou de la graduation affichée. Une plage visible traversant un changement d’heure formate donc chaque côté avec son propre décalage : pour `America/New_York`, le 2024-03-10 à 07:00Z passe de `UTC-5` à `UTC-4` (les libellés locaux affichent 01:xx puis 03:xx, sans 02:xx) et le 2024-11-03 à 06:00Z repasse de `UTC-4` à `UTC-5` (l’heure locale 01:xx se répète pendant deux heures UTC consécutives ; les barres conservent leurs propres horodatages et ne sont ni dédoublonnées ni réordonnées). Les libellés `Period::Day1` et plus longs utilisent la date locale de l’horodatage de chaque barre.

### Fuseaux IANA et heure d’été

La feature facultative `iana-timezone` est désactivée par défaut sur `klinegp-core`, `klinegp-gpui`, `klinegp-tui` et `klinegp`. Activée, elle ajoute `IanaTimeZone`, `IanaTimeZoneError` et `ChartTimeZone::iana(identifier)` en s’appuyant sur la base de fuseaux horaires intégrée à `jiff 0.2.46`. Aucun accès à zoneinfo système ni au réseau n’est utilisé, et les builds par défaut ne compilent ni ne dépendent de `jiff`.

```toml
[dependencies]
klinegp = { version = "0.8.0", features = ["iana-timezone"] }
# ou, pour le noyau de calcul uniquement :
# klinegp-core = { version = "0.8.0", features = ["iana-timezone"] }
```

```rust
use klinegp::{ChartConfig, ChartTimeZone, DisplayOptions};

let zone = ChartTimeZone::iana("America/New_York")?;
let options = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
// 06:45Z = 01:45 local (UTC-5) ; 07:00Z = 03:00 local (UTC-4).
assert_eq!(zone.format_tooltip_time(1_710_053_100_000, options.show_timezone_suffix), "2024-03-10 01:45 UTC-5");
assert_eq!(zone.format_tooltip_time(1_710_054_000_000, options.show_timezone_suffix), "2024-03-10 03:00 UTC-4");
let config = ChartConfig {
    time_zone: zone.clone(),
    display: options,
    ..ChartConfig::single_pane()
};
// Modification à l’exécution ; renvoie false si la zone est inchangée.
view.set_time_zone(zone, cx);
```

- `IanaTimeZone::new(identifier)` et `ChartTimeZone::iana(identifier)` valident le nom et renvoient `IanaTimeZoneError::UnknownIdentifier` pour un identifiant vide ou inconnu ; `IanaTimeZone::identifier()` et `ChartTimeZone::identifier()` renvoient le nom IANA.
- Les libellés par défaut sont des décalages numériques comme `UTC-5` ou `UTC+5:30`, pas des abréviations ambiguës comme EST/EDT. Surchargez `TimeZoneResolver::label_at` sur un résolveur personnalisé si des abréviations sont nécessaires.
- `IanaTimeZone` tronque vers zéro les décalages historiques à la seconde près (uniquement pertinent pour l’heure locale moyenne du XIXe siècle) et retombe sur UTC pour les horodatages hors de la plage représentable ; il ne panique jamais.
- La feature ne fournit que des règles IANA. Calendriers personnalisés, sessions de trading, alignement des barres sur l’heure locale et mises à jour tzdb en ligne sont hors périmètre ; `Bar.ts` reste en millisecondes UTC.

Dans GPUI, définissez `ChartConfig.time_zone` à la construction ou appelez `view.set_time_zone(zone, cx)` à l’exécution ; la TUI expose `TuiApp::time_zone()` et `set_time_zone(zone)`. Les deux moteurs résolvent le fuseau par horodatage et n’ajoutent pas de sélecteur de fuseau interactif.

## Formateurs de graduations et d’infobulle

`AxisTickFormatters` porte jusqu’à deux callbacks facultatifs et est vide par défaut ; les callbacks non définis conservent les libellés intégrés. Les callbacks remplacent uniquement le texte affiché et ne changent jamais les positions de graduation, les plages, les lignes de grille, le réticule ni les valeurs des données.

- `AxisTickFormatters::with_price(F)` installe un callback `Fn(PriceLabelContext, &str) -> String` qui reçoit le contexte en lecture seule et le texte du libellé intégré.
- `AxisTickFormatters::with_time(F)` installe un callback `Fn(TimeLabelContext, &str) -> String`.
- Un résultat de callback vide, composé uniquement d’espaces ou contenant des caractères de contrôle revient au libellé intégré.

`PriceLabelContext` décrit une graduation de prix :

| Champ | Type | Signification |
|---|---|---|
| `pane` | `PaneId` | Panneau auquel appartient la graduation. |
| `axis_id` | `YAxisId` | Axe auquel appartient la graduation ; l’axe principal implicite est `YAxisId::PRIMARY`. |
| `mode` | `PriceScaleMode` | Mode d’échelle final utilisé par cet axe. |
| `value` | `f64` | Valeur de prix brute ; le mode `Percent` transmet aussi le prix brut, pas le pourcentage. |

`TimeLabelContext` décrit une graduation temporelle :

| Champ | Type | Signification |
|---|---|---|
| `period` | `Period` | Période courante de la série. |
| `index` | `usize` | Index global de barre basé sur zéro pour la graduation. |
| `timestamp_ms` | `i64` | Horodatage en millisecondes UTC de cette barre. |
| `timezone` | `TimeZoneOffset` | Décalage local résolu à l’horodatage de cette graduation selon le fuseau du graphique. |

`TooltipFormatter` enveloppe le callback du contenu de l’infobulle OHLC. `TooltipFormatter::new()` démarre vide et conserve les sept lignes intégrées ; `with_lines(F)` installe un callback `Fn(TooltipContext, &[String]) -> Vec<String>` qui reçoit le contexte et les lignes intégrées courantes.

| Champ | Type | Signification |
|---|---|---|
| `pane` | `PaneId` | Panneau touché ; les constructeurs à panneau unique utilisent `PaneId(0)`. |
| `index` | `usize` | Index basé sur zéro de la barre aimantée. |
| `period` | `Period` | Période courante de la série. |
| `bar` | `Bar` | Barre aimantée avec les valeurs OHLCV brutes. |
| `previous_close` | `Option<f64>` | Clôture de la barre précédente quand elle existe et est finie. |
| `change_percent` | `Option<f64>` | Pourcentage de variation par rapport à la clôture précédente quand il est calculable et fini. |

- Un `Vec` vide renvoyé masque l’infobulle ; un résultat non vide conserve au plus `MAX_TOOLTIP_LINES` (32) lignes.
- Si une ligne conservée est vide ou contient des caractères de contrôle, le résultat entier revient aux sept lignes intégrées.
- Le formateur ne change ni le réticule, ni les bulles d’axe, ni le panneau touché, ni les données, ni la fenêtre d’affichage.

| Méthode de la vue | Comportement |
|---|---|
| `tick_formatters()` | Formateurs de graduations d’axe courants. |
| `set_tick_formatters(formatters, cx)` | Remplace les formateurs de graduations ; renvoie `false` pour une valeur égale ou les mêmes callbacks partagés. |
| `tooltip_formatter()` | Formateur d’infobulle OHLC courant. |
| `set_tooltip_formatter(formatter, cx)` | Remplace le formateur d’infobulle ; renvoie `false` pour une valeur égale ou le même callback partagé. |
| `display_options()` | Options d’affichage courantes. |
| `set_display_options(options, cx)` | Remplace les options d’affichage ; renvoie `false` quand rien n’a changé. |

```rust
use klinegp_core::{
    AxisTickFormatters, PriceLabelContext, PriceScaleMode, TooltipContext, TooltipFormatter,
};

let tick_formatters = AxisTickFormatters::new()
    .with_price(|context: PriceLabelContext, text| match context.mode {
        PriceScaleMode::Percent => text.to_owned(),
        PriceScaleMode::Linear | PriceScaleMode::Log => format!("{text} CNY"),
    })
    .with_time(|_context, text| text.to_owned());

view.set_tick_formatters(tick_formatters, cx);

let tooltip_formatter = TooltipFormatter::new().with_lines(|context: TooltipContext, lines| {
    let mut next = lines.to_vec();
    next.push(format!("Range: {:.2}-{:.2}", context.bar.low, context.bar.high));
    next
});

view.set_tooltip_formatter(tooltip_formatter, cx);
```

## Formatage des grands nombres

`format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String` abrège les grandes valeurs avec des suffixes selon `BigNumberStyle::{International, Chinese}` (`Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`). `format_decimal` reste le formateur décimal classique (séparateurs et zéros finaux optionnels).

- `decimals` est plafonné à `MAX_PRICE_PRECISION` (`12`). `NaN`, `inf` et `-inf` suivent `format_decimal` (`"NaN"`, `"inf"`, `"-inf"`). Zéro, `-0.0` et les petits négatifs arrondis à zéro s’affichent sans signe moins en décimales fixes (`"0.00"`), sans virgule de milliers.
- Le suffixe n’apparaît que si la valeur absolue atteint le seuil : `International` `K` (1e3) / `M` (1e6) / `B` (1e9) / `T` (1e12) ; `Chinese` `万` (1e4) / `亿` (1e8) / `万亿` (1e12). En dessous, on obtient la valeur décimale simple, ex. `format_big_number(999.0, 2, BigNumberStyle::International) == "999.00"`.
- Le passage de palier se juge sur la **valeur arrondie affichée** (ratio voisin 1000 en `International`, 10000 en `Chinese`, plusieurs paliers sautés possibles) et le palier maximal ne monte plus : `99_999_996.0` (2, `Chinese`) donne `"1.00亿"` et `1.5e16` (`Chinese`) donne `"15000.00万亿"`. Les négatifs gardent `-` et montent selon leur valeur absolue (`-1234.5` -> `"-1.23K"`).

```rust
use klinegp_core::{BigNumberStyle, format_big_number};

assert_eq!(format_big_number(999_999.6, 2, BigNumberStyle::International), "1.00M");
assert_eq!(format_big_number(99_999_996.0, 2, BigNumberStyle::Chinese), "1.00亿");
assert_eq!(format_big_number(1.5e15, 2, BigNumberStyle::International), "1500.00T");
assert_eq!(format_big_number(-1234.5, 2, BigNumberStyle::International), "-1.23K");
```

## Limites

- Les fuseaux horaires ne modifient pas les données : `Bar.ts` est toujours en millisecondes UTC, et les fuseaux n’affectent que le texte d’affichage, les bulles du réticule, les infobulles et `TimeLabelContext.timezone`. Le découpage en barres, le tri et la sémantique de `Period` restent en UTC, et les motifs de date propres à une locale ne sont pas pris en charge.
- L’affichage IANA/DST nécessite la feature `iana-timezone` ou un `TimeZoneResolver` hôte ; les builds par défaut ne prennent en charge que les décalages fixes. Les règles DST historiques viennent de la tzdb intégrée ; zoneinfo système, bases de fuseaux en ligne, sessions de trading et alignement des barres sur l’heure locale ne sont pas utilisés. Lors du retour à l’heure d’hiver, une heure locale se répète, si bien que deux barres UTC distinctes peuvent afficher le même libellé local ; le positionnement du réticule et les index de données utilisent toujours les horodatages UTC et les indices de série.
- Les formateurs remplacent uniquement le texte affiché ; ils ne peuvent pas changer les positions de graduation, les échelles, les plages, les lignes de grille, le réticule, le test de collision, les données ni la fenêtre d’affichage.
- Tant qu’une carte de détail de marqueur est visible, l’infobulle OHLC est supprimée ; le `TooltipFormatter` d’origine revient après la fermeture de la carte.
- `MAX_TOOLTIP_LINES` plafonne les lignes personnalisées de l’infobulle, et toute ligne vide ou contenant un caractère de contrôle écarte tout le résultat personnalisé au profit des lignes intégrées.
- `DisplayOptions.price_precision` est borné par `MAX_PRICE_PRECISION` ; une précision forcée ne peut dépasser 12 décimales, et les axes `Log` ne peuvent pas associer des prix nuls ou négatifs.

## Voir aussi

- [Référence de l’API View](api-view.md) — tableaux de méthodes groupées pour les réglages d’axes, d’affichage et de formateurs.
- [Configuration et mise en page](api-config.md) — champs `ChartConfig` et disposition de panneaux par défaut.
- [Types de données de base](api-types.md) — référence au niveau des champs pour `YAxis`, `DisplayOptions`, `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset` et les contextes de formateurs.
- [Thèmes et apparence](theming.md) — jetons de thème qui colorent les axes, les lignes de grille, les infobulles et le réticule.
