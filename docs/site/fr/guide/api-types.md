---
title: Types de données de base
description: Référence au niveau des champs pour les types de données, d’indicateur, d’Overlay, de marqueur, de disposition, de thème et d’événement exportés par klinegp-core.
---

# Types de données de base

Cette page est une référence rapide au niveau des champs pour les types clés exportés par `klinegp-core` et réexportés via la façade `klinegp`. Les types de données, d’indicateur, d’Overlay, de marqueur, de disposition, d’échelle, de thème, d’affichage et d’événement sont regroupés en tableaux avec leurs champs et sémantiques de base. Les signatures complètes et chaque méthode se trouvent sur [docs.rs/klinegp-core](https://docs.rs/klinegp-core) et [docs.rs/klinegp](https://docs.rs/klinegp).

## Façade et organisation des modules

- `klinegp::core` réexporte le crate `klinegp-core`, y compris ses modules et ses types de premier niveau.
- `klinegp::gpui_adapter` expose la couche d’adaptateur GPUI 0.3 (`KLineChartView`, l’élément de graphique, le painter et le cache de texte).
- Les types centraux et GPUI courants sont réexportés directement à la racine du crate `klinegp`, le code de l’hôte ne dépend donc généralement que de `klinegp`.
- La façade `overlay_store` fournit la persistance JSON versionnée des Overlays : `serialize_overlays`, `deserialize_overlays`, `OVERLAY_FORMAT_VERSION` et `OverlayEnvelope`.
- La façade `marker_store` (nouvelle en 0.8.0) fournit la persistance JSON versionnée des marqueurs d’événements : `serialize_markers`, `deserialize_markers`, `MARKER_FORMAT_VERSION` (1) et `MarkerEnvelope` ; c’est un codec pur qui n’écrit pas de fichiers et ne touche pas une vue. `ChartLinkGroup` est défini dans l’adaptateur GPUI et réexporté par `klinegp`. Les contrats de fuseau horaire `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset` et, avec la feature `iana-timezone`, `IanaTimeZone`/`IanaTimeZoneError` sont exportés par `klinegp-core` et la racine du crate `klinegp` ; `WorkspaceTimeZone` est défini dans `workspace_store` et réexporté par `klinegp`.

```rust
use klinegp::core::{Bar, ChartMarker, DataLoader, IndicatorKey, Overlay, Period, Series};
use klinegp::{ChartConfig, KLineChartView, Theme, overlay_store};
```

## Types de données et de chargement

| Type | Champs et sémantique |
|---|---|
| `Bar` | `{ ts: i64, open, high, low, close, volume: f64 }`. `ts` est en millisecondes UTC. La validation exige des valeurs finies, `volume >= 0`, `high >= max(open, close)` et `low <= min(open, close)`. La disposition en mémoire est de 48 octets. |
| `Tick` | `{ ts: i64, price: f64, volume_delta: f64 }`. `ts` est l’horodatage de début de compartiment aligné par le flux amont ; `volume_delta` doit être fini et non négatif. |
| `Period` | Enum `#[non_exhaustive]` : `{ Min1, Min5, Min15, Min30, Hour1, Hour4, Day1, Week1, Month1, Second1, Second5, Second15, Second30, Year1, Custom(PeriodSpec) }`. `PeriodSpec` vaut `{ unit: PeriodUnit, span: u32 }` ; `PeriodUnit` vaut `{ Second, Minute, Hour, Day, Week, Month, Year }`. `nominal_ms()` renvoie `Some(ms)` pour les périodes de longueur fixe (`Second*`, `Min*`, `Hour*`, `Day1` et les plages personnalisées à unité fixe) et `None` pour `Week1` / `Month1` / `Year1`, les unités calendaires personnalisées, une plage nulle et un débordement. `is_intraday()` est vrai pour les périodes en secondes, minutes et heures, ainsi que pour les plages personnalisées de ces unités lorsque `span >= 1` ; `label()` renvoie des libellés courts tels que `1m`, `15s`, `1Y` et `2m`. Les périodes personnalisées sont sérialisées dans la forme externe étiquetée par défaut `{"Custom":{"unit":"Minute","span":2}}` ; les anciennes valeurs JSON telles que `"Min1"` restent lisibles. |
| `SymbolId` | Identifiant d’instrument stocké par une `Series`. |
| `SymbolMeta` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, display_name: Option<SmolStr> }`. Surcharges d’affichage par symbole pour la précision du prix, la précision du volume et le nom accessible. Une précision non définie retombe sur `DisplayOptions` ; `display_name` n’affecte que le résumé d’accessibilité. Non sérialisé dans `Series` et non consommé par les chargeurs. |
| `Series` | Barres croissantes dans le temps avec au plus une barre en formation facultative et un appoint de chiffre d’affaires facultatif. Construisez avec `new`, `from_closed` ou `from_closed_with_turnover` ; lisez avec `len`, `get`, `last`, `closed`, `forming` et `turnover_at`. |
| `TickOutcome` | Résultat d’un push de tick : `UpdatedForming`, `RolledForming`, `StartedForming` ou `Dropped(DropReason)`. |
| `DropReason` | Pourquoi un tick a été écarté : `StaleLowerTs` ou `AlreadyClosed` (les deux portent les horodatages comparés). |
| `DataLoader` | Trait implémenté par l’hôte : `load(&self, LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>`. |
| `LoadRequest` | `{ symbol: SymbolId, period: Period, before_ts: Option<i64>, limit: usize }`. `before_ts` vaut `None` pour la page la plus récente. |
| `LoadResponse` | `{ bars: Vec<Bar>, turnover: Option<Vec<f64>>, has_more_older: bool }`. `turnover`, quand il est présent, doit avoir la même longueur que `bars` et contenir des valeurs finies non négatives. |
| `LoadError` | `{ message: String, retryable: bool }`. |
| `LoadKind` | `{ Latest, Older }` : remplacement de la page la plus récente ou ajout d’un historique plus ancien. |
| `LoadStatus` | `{ Idle, Loading, Loaded, Error { message, retryable } }`. |
| `RequestTicket` | `{ generation: u64, kind: LoadKind, request: LoadRequest }` utilisé pour renvoyer un résultat asynchrone au contrôleur. |
| `LoadApply` | `Stale` et `Ignored` ne portent aucun champ ; `Replaced { has_more_older: bool }`, `Prepended { count: usize, has_more_older: bool }` et `Failed { retryable: bool }` portent les détails du résultat. |
| `DEFAULT_LOAD_LIMIT` | `500` : nombre par défaut de barres demandées par page. |

## Types d’indicateurs

| Type | Champs et sémantique |
|---|---|
| `IndicatorKind` | Énumération des 27 indicateurs intégrés ; `IndicatorKind::ALL` les liste dans l’ordre du tableau. |
| `IndicatorId` | `pub struct IndicatorId(pub u32)`, attribué par la vue ou `IndicatorSet`. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. `default_for` construit les paramètres par défaut ; des constructeurs raccourcis créent des clés courantes ; `validate()` vérifie le nombre, la finitude, les entiers, les plages et les relations. |
| `IndicatorBinding` | `{ id: IndicatorId, pane: PaneId, key: IndicatorKey, y_axis_id: Option<YAxisId> }`, consommé à la construction de la vue. |
| `IndicatorSpec` | Identité d’instance : `Builtin(IndicatorKey)` ou `Custom(CustomIndicatorKey)`. |
| `CustomIndicatorKey` | `{ definition: IndicatorDefId, params: IndicatorParams }`, construit avec `CustomIndicatorKey::new(def_id, params)`. |
| `IndicatorDefinition` | Trait pour les indicateurs personnalisés à la compilation : `id`, `name`, `parameters` et `build`. |
| `Indicator` | Trait pour les définitions de calcul : `outputs`, `warmup`, `create_state` et un `recompute_all` par défaut. |
| `IndicatorState` | Trait d’état incrémental : `step`, un `step_with_turnover` facultatif et un `snapshot` de taille constante. |
| `IndicatorParamSpec` | `{ label: &'static str, default: f64, min: f64, max: f64, integer: bool }` ; construisez avec `new`, `integer` ou `decimal`. |
| `OutputSpec` | `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. |
| `OutputDraw` | `#[non_exhaustive]` `{ Line, Step, Histogram, Circle, Band { other: OutputId } }` ; `Step` trace l’escalier, `Band` remplit entre sa frontière et celle de `other` (`Line`/`Step`). |
| `OutputColor` | Sémantiques de couleur de thème `{ Palette(u8), Volume, Sign, Midpoint, Rising }`. |
| `IndicatorCatalog` / `IndicatorCatalogBuilder` | Répertoire de définitions partagé en lecture seule (`register(Arc<dyn IndicatorDefinition>) -> Result<(), IndicatorDefinitionError>` sur `&mut self`, `build()`, `get`, `len`, `is_empty`, `ids`, `catalog.build(&CustomIndicatorKey)`), attaché à une vue via `set_indicator_catalog`. |
| `IndicatorOutputStyle` | Surcharge de style par sortie `{ color: Option<Color>, line_width: Option<f64> }` (`Default` tout `None` ; `validate()` borne `line_width` à `0.5..=8.0`), gérée par `set_indicator_output_style`, `clear_indicator_output_style`, `indicator_output_style`. |
| `IndicatorSnapshot` / `IndicatorSnapshotSpec` / `IndicatorOutputSnapshot` | Instantané de capture seule `{ spec, pane, y_axis_id, outputs }` depuis `view.indicator_snapshots()` / `IndicatorSet::snapshots()` ; `spec` a pour tag serde `"type"` = `"builtin"` (`kind`, `params`) ou `"custom"` (`definition`, `params`), sortie `{ visible: bool (default true), style: Option<IndicatorOutputStyle> }` (style omis au défaut) ; aides `to_indicator_spec()`, `builtin_key()`. |
| `OutputId` | `pub struct OutputId(pub usize)`, l’index de sortie basé sur zéro. |

## Types d’Overlay et de marqueurs

| Type | Champs et sémantique |
|---|---|
| `Overlay` | `{ id: OverlayId, kind: OverlayKind, anchors: SmallVec<[DataPoint; 2]>, text: Option<String>, style: OverlayStyle, locked: bool, visible: bool }`. |
| `OverlayId` | `pub struct OverlayId(pub u32)` ; les nouveaux ids sont attribués à partir de 1. |
| `OverlayKind` | 18 outils intégrés : `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation`, `SimpleTag`. |
| `OverlayStyle` | `{ color: OverlayColor, line_width: f64, line_style: OverlayLineStyle, fill: bool, show_labels: bool }` (champ `color_index` supprimé ; utiliser `OverlayColor::Palette(i)`). |
| `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }` ; JSON snake_case `"solid"`/`"dashed"`/`"dotted"` (alias `"Solid"`/`"Dashed"`/`"Dotted"` aussi lus) ; `Dotted` utilise `Dash { on: 1.5, off: 3.0 }`. |
| `OverlayColor` | `Palette(u8)` (indice de palette `0..8`, `index >= 8` fait échouer `validate()` avec `OverlayError::InvalidColorIndex`) ou `Custom(Color)` (tout RVBA) ; serde `{"palette":3}` ou `{"custom":{"r":1,"g":2,"b":3,"a":128}}` ; `resolve(theme)`. |
| `parse_hex_color` / `format_hex_color` | `parse_hex_color(&str) -> Result<Color, HexColorError>` analyse `#RRGGBB`/`#RRGGBBAA` rogné ou renvoie `HexColorError::InvalidFormat` ; `format_hex_color(Color) -> String` renvoie `#RRGGBB` en majuscules sans alpha. |
| `OverlayFilter` / `OverlayRemoval` | Filtre `{ kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` (`Default` tout `None`, `matches(&Overlay)`) ; résultat `{ removed, skipped_locked, skipped_unknown }` de `remove_overlays` / `remove_overlays_matching` (ids via `overlay_ids`). |
| `DataPoint` | `{ time_ms: f64, price: f64 }` : temps continu en millisecondes UTC et prix brut. |
| `SnapOptions` | `{ snap_ohlc, price_step, bar_center, crosshair, tolerance_px }` avec une tolérance par défaut de 8 px logiques. |
| `OverlayEnvelope` | `{ version: u32, overlays: Vec<Overlay> }` ; `OVERLAY_FORMAT_VERSION` en écriture vaut `2` et `deserialize_overlays` accepte `1..=2` (`1` et `2`). |
| `OverlayClipboard` | `{ version: u32, overlays: Vec<Overlay> }` ; `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1` ; `OverlayClipboard::new(overlays)` valide la liste non vide, chaque Overlay et l’unicité des ids, en conservant les ids d’origine dans la charge utile. |
| `OverlayClipboardError` | Échec de collage/duplication GPUI : `InvalidClipboard`, `InvalidOffset`, `InsufficientBarSpacing`, `Overlay(OverlayError)` ou `IdExhausted` ; chaque chemin d’échec a zéro effet de bord. |
| `ClipboardEnvelopeError` | Erreur JSON de la façade : `Json`, `UnsupportedVersion { found, expected }`, `Empty`, `InvalidOverlay { index, source }` ou `DuplicateId { index, id }` ; `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` exposent l’enveloppe v1. |
| `PasteOffset` | `{ Auto, None, Data { time_ms, price } }` pour `paste_overlays` ; `Auto` associe le centre de la boîte englobante du presse-papiers au réticule ou retombe sur un décalage temporel équivalent à dix barres, `None` conserve les ancrages, `Data` ajoute un delta fini uniforme. |
| `validate_overlay_text` | `validate_overlay_text(kind, text) -> Result<(), OverlayError>` ; règle textuelle partagée par `Overlay::validate` et les commits par fenêtre modale de l’hôte (non vide, sans caractères de contrôle/sauts de ligne, au plus `OVERLAY_TEXT_MAX_CHARS = 160` scalaires Unicode ; les types non textuels renvoient `UnexpectedText`). |
| `ChartMarker` | `{ id: MarkerId, pane: PaneId, anchor: MarkerAnchor, label: String, style: MarkerStyle, detail: Option<MarkerDetail> }` ; données de marqueur en lecture seule appartenant à l’hôte. `ChartMarker::new` utilise `pane` par défaut `PaneId(0)` (panneau de prix principal), avec les constructeurs `with_pane`, `with_style` et `with_detail` ; `pane` n’est pas validé par `validate_markers` et la disposition ignore les panneaux absents de la disposition effective. |
| `MarkerId` | `pub struct MarkerId(pub u64)`, attribué par l’hôte et unique dans une liste de marqueurs. |
| `MarkerAnchor` | `Bar { time_ms: f64, side: MarkerSide }` ou `Point { time_ms: f64, price: f64, side: MarkerSide }`. |
| `MarkerSide` | `{ Above, Below }`. |
| `MarkerStyle` | `{ color: OverlayColor, shape: MarkerShape }` ; `Default` est `OverlayColor::Palette(0)` + `MarkerShape::Bubble`. `validate()` accepte les indices de palette `0..8` et tout `Custom` RGBA, en associant un indice de palette hors plage à `MarkerError::InvalidColorIndex { color_index }`. L’ancien champ `color_index: u8` est supprimé (0.8.0). |
| `MarkerShape` | `{ Bubble, Dot, Flag }` (`Clone, Copy, Debug, Default, PartialEq, Eq, Hash` ; JSON snake_case `bubble`/`dot`/`flag`). `Bubble` est l’étiquette en capsule par défaut, `Dot` un point d’ancrage 8×8 sans texte/ligne de rappel/évitement, `Flag` une étiquette compacte avec marge intérieure qui participe à l’évitement. |
| `MarkerDetail` | `{ title: Option<String>, summary: Option<String>, lines: Vec<String> }` ; au moins un élément de texte est requis. |
| `MarkerError` | Échec de validation : `DuplicateId`, `InvalidLabel`, `InvalidDetail`, `TextTooLong`, `InvalidColorIndex` ou `NonFiniteAnchor`. |
| `MarkerBubbleLayout` | `{ id: MarkerId, pane: PaneId, shape: MarkerShape, anchor: Point, bubble_rect: Rect, leader_end: Point, color: OverlayColor }` ; une forme placée dans la disposition finale. `bubble_rect` est aussi le rectangle de collision (la boîte englobante du point pour Dot) ; `leader_end` est égal à l’ancre pour Dot. |
| `MarkerCardLayout` | `{ marker_id: MarkerId, kind: MarkerCardKind, rect: Rect, lines: Vec<String>, color: OverlayColor }` ; `MarkerCardKind` est `{ Hover, Active }`. |
| `MarkerFrameLayout` | `{ bubbles: Vec<MarkerBubbleLayout>, card: Option<MarkerCardLayout>, stats: MarkerLayoutStats }` ; `bubbles` contient toutes les formes placées, ordonnées par ordre effectif de panneau puis par ordre de la liste de l’hôte. |
| `MarkerLayoutStats` | Statistiques de disposition par image : `total`, `placed`, `skipped`, `bubbles`, `dots`, `flags`, `skipped_unknown_pane`, `skipped_missing_bar`, `skipped_non_finite_anchor`, `skipped_outside_plot`, `skipped_too_wide`, `skipped_no_slot` et `max_stack_depth` (plus grand nombre de formes d’étiquette placées sur un `(pane, side)`, 0 s’il n’y en a aucune). Invariants : `total == placed + skipped`, `skipped == sum(skipped_*)`, `placed == bubbles + dots + flags`. |
| `layout_marker_frame_panes` | Entrée de disposition multipanneau : `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active) -> MarkerFrameLayout`. `layout_marker_frame` / `layout_marker_bubbles` restent des enveloppes monopanneau pour `PaneId(0)` ; `layout_marker_card` conserve sa signature. |
| `MarkerEnvelope` / `MarkerEnvelopeError` | `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }` avec `new` et `validate` ; `MARKER_FORMAT_VERSION = 1`. Variantes d’erreur : `Json(serde_json::Error)`, `UnsupportedVersion { found, expected }`, `InvalidMarker { index, source }` et `DuplicateId { index, id }` (index basés sur zéro). Fonctions de façade `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` et `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`. JSON strict : version 1 seulement (`0`/`2+` non pris en charge), champs inconnus rejetés partout, et une seule passe de validation (version d’abord, puis validation du marqueur par index suivie de la vérification d’identifiant en double par rapport aux entrées précédentes), sans sortie partielle. |

## Types de disposition et d’échelle

| Type | Champs et sémantique |
|---|---|
| `Viewport` | `{ right: f64, bar_width: f64, right_padding_ratio: f64 }`. `right` est l’index continu au bord droit de la zone de tracé. |
| `PaneId` | `pub struct PaneId(pub u32)`, basé sur zéro. Les dispositions initiales attribuent les identifiants dans l’ordre ; un panneau créé à l’exécution prend l’identifiant maximal courant plus un (vérifié pour le débordement), et supprimer un panneau ne renumérote pas les autres. |
| `PaneInsert` | `{ After(PaneId), End }` ; position d’insertion d’un nouveau panneau d’indicateur à l’exécution : après le panneau donné ou en fin de disposition complète. |
| `PaneKind` | `{ Main, Volume, Indicator(IndicatorId) }`. |
| `ChartLayout` | `{ panes: Vec<Pane>, x_axis_height: f64, y_axis_width: f64, gap: f64 }` ; `analysis_default()` et `single_main()` construisent les dispositions standard. |
| `Pane` | `{ id: PaneId, kind: PaneKind, height_ratio: f64, y_axes: Vec<YAxis>, indicators: Vec<IndicatorId> }`. |
| `YAxis` | `{ id: YAxisId, side: YAxisSide, inside: bool, mode: PriceScaleMode, reverse: bool, range: AxisRange }`. |
| `YAxisId` | `pub struct YAxisId(pub u32)` ; `YAxisId::PRIMARY` vaut `YAxisId(0)`. |
| `YAxisSide` | `{ Left, Right }`. |
| `AxisRange` | `{ Auto, Fixed { min: f64, max: f64 } }`. |
| `AxisLayoutOptions` | `{ x_axis_height: f64, y_axis_width: f64, gap: f64 }` en px logiques. |
| `PriceScaleMode` | `{ Linear, Log, Percent }`. |
| `PriceScale` | `{ mode: PriceScaleMode, min: f64, max: f64, top_pad_ratio: f64, bottom_pad_ratio: f64, reference_price: Option<f64>, reverse: bool }`. |
| `ChartSceneInput` | Entrée publique de composition de scène ; inclut `time_zone: &ChartTimeZone` (requis depuis 0.9.0), `selected_overlays: &[OverlayId]` (sélection multiple dans l’ordre de dessin) et `marquee: Option<Rect>` (rectangle de sélection actif). Mettez à jour les littéraux de struct externes ; ces champs sont des références empruntées. |

## Types de thème, d’affichage et de formatage

| Type | Champs et sémantique |
|---|---|
| `Theme` | Douze jetons : `bg`, `grid`, `axis_line`, `axis_text`, `up`, `down`, `volume_up`, `volume_down`, `crosshair`, `tooltip_bg`, `tooltip_text` et `series_palette: [Color; 8]`. |
| `ThemeOverrides` | Les mêmes douze jetons en champs `Option` ; les jetons non définis suivent le thème de base. |
| `Color` | `{ r: u8, g: u8, b: u8, a: u8 }` en sRGB avec alpha droit (non prémultiplié). |
| `DisplayOptions` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, group_thousands: bool, trim_trailing_zeros: bool, show_timezone_suffix: bool }` (`Clone, Copy, Debug, PartialEq` ; le champ `timezone` et la méthode `format_tooltip_time` ont été supprimés en 0.9.0). `volume_precision` vaut `None` par défaut et conserve deux décimales de volume. `with_symbol_meta(Option<&SymbolMeta>)` est le seul point de fusion : les valeurs du symbole priment sur les valeurs globales. |
| `TimeZoneOffset` | Décalage UTC fixe en minutes (`-840..=840`, est positif) avec `UTC`, `new(minutes) -> Option<Self>` et `label()` renvoyant des libellés de style `UTC` / `UTC+8` / `UTC+5:30` ; utilisé par les valeurs fixes de `ChartTimeZone`. |
| `ChartTimeZone` | Fuseau horaire au niveau du graphique : `Fixed(TimeZoneOffset)` ou `Resolver(Arc<dyn TimeZoneResolver>)` ; `Clone` mais pas `Copy`, `Default` = `Fixed(TimeZoneOffset::UTC)`. `fixed(offset)`, `resolver(Arc<dyn TimeZoneResolver>)`, `offset_at(utc_ms) -> TimeZoneOffset`, `label_at(utc_ms) -> String`, `format_tooltip_time(ts_ms, show_suffix) -> String`, `fixed_offset() -> Option<TimeZoneOffset>` et `identifier() -> Option<&str>` ; l’égalité compare les décalages fixes par valeur et les résolveurs par `Arc::ptr_eq`. Le constructeur `iana(identifier) -> Result<Self, IanaTimeZoneError>`, conditionné par la feature, exige `iana-timezone`. |
| `TimeZoneResolver` | Trait hôte (`Send + Sync + 'static`) : `offset_at(&self, utc_ms: i64) -> TimeZoneOffset` est requis, `label_at(&self, utc_ms: i64) -> String` (libellé du décalage) et `identifier(&self) -> Option<&str>` (`None`) ont des implémentations par défaut. Appelé une fois par horodatage affiché ; doit être déterministe et ne doit pas lire le fuseau horaire système ni l’heure courante. |
| `IanaTimeZone` / `IanaTimeZoneError` | Feature `iana-timezone` uniquement : `IanaTimeZone::new(identifier) -> Result<Self, IanaTimeZoneError>` résout les règles IANA depuis la tzdb intégrée à `jiff 0.2.46` ; `UnknownIdentifier(String)` couvre les noms vides et inconnus ; `identifier()` renvoie le nom enregistré ; les libellés sont des décalages numériques comme `UTC-5` ; les horodatages hors de la plage jiff retombent sur UTC. |
| `Locale` | `{ ZhCn, EnUs }` ; `Locale::ALL` liste les deux et `ZhCn` est le défaut. |
| `AxisTickFormatters` | Callbacks facultatifs de libellés de graduations de prix et de temps, construits avec `new`, `with_price` et `with_time`. |
| `PriceLabelContext` | `{ pane: PaneId, axis_id: YAxisId, mode: PriceScaleMode, value: f64 }` ; `value` est toujours le prix brut. |
| `TimeLabelContext` | `{ period: Period, index: usize, timestamp_ms: i64, timezone: TimeZoneOffset }` ; `timezone` est le décalage local résolu au `timestamp_ms` de cette graduation selon le fuseau du graphique. |
| `TooltipFormatter` | Callback facultatif de lignes d’infobulle OHLC, construit avec `new` et `with_lines`. |
| `TooltipContext` | `{ pane: PaneId, index: usize, period: Period, bar: Bar, previous_close: Option<f64>, change_percent: Option<f64> }`. |
| `MAX_TOOLTIP_LINES` | `32` : nombre maximal de lignes personnalisées d’infobulle. |
| `BigNumberStyle` | `{ International, Chinese }` (`Clone, Copy, Debug, PartialEq, Eq`) pour `format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String` : suffixes `K`/`M`/`B`/`T` ou `万`/`亿`/`万亿`, passage de palier sur valeur arrondie, `decimals` plafonné à `MAX_PRICE_PRECISION` (12). |

## Types d’événements

| Type | Champs et sémantique |
|---|---|
| `ChartEvent` | Seize variantes : `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged { selected_overlay, selected_overlays }`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`, `PanesChanged`, `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `CustomHotkey`, `OverlayTextEditRequested { overlay, current_text }` et `OverlayTextEditClosed { overlay, committed }`. |
| `ChartLinkGroup` | Handle de chaînage de vues GPUI (`klinegp_gpui::ChartLinkGroup`, réexporté par `klinegp`) : `#[derive(Clone)]`, table d’appartenance partagée `Rc<RefCell<...>>` (non `Send`/`Sync` ; thread principal GPUI uniquement), `new()` et `member_count()` (membres faibles vivants ; élague paresseusement les vues libérées). Les membres sont uniquement des `WeakEntity<KLineChartView>`. Les vues rejoignent via `link_group()` / `set_link_group(Option<ChartLinkGroup>, cx) -> bool` ; le même groupe renvoie `false`, l’attache ne synchronise pas immédiatement, changer désenregistre l’ancien groupe et `None` quitte. Ne lie que la fenêtre temporelle visible et le réticule du panneau principal ; absent de `ChartEvent`, non sérialisé et hors de `workspace_store` ; la TUI ne le prend pas en charge. |
| `HotkeyAction` (actions de marqueur) | 0.8.0 ajoute `PreviousMarker` et `NextMarker` à l’énumération `#[non_exhaustive]` ; les liaisons non modifiées par défaut sont `[` (précédent) et `]` (suivant), font partie de `HotkeyBindings::default_bindings()` et sont interrogées via `default_action_for` tant que `builtin_enabled` est actif. La navigation couvre les marqueurs placés dotés d’un détail sur tous les panneaux, ordonnés par heure d’ancrage puis par ordre de l’hôte, avec bouclage. |
| `RestoreOptions` / `RestoreStrategy` | `RestoreOptions { strategy }` ; `RestoreStrategy` vaut `{ Strict, SkipUnknown }` (défaut `Strict`). `SkipUnknown` n’ignore que les définitions d’indicateurs personnalisés non enregistrées et enregistre `SkippedIndicator { index, id, definition, reason }` dans `RestoreReport`. |
| `WorkspaceEnvelope` | `{ version: u32, overlays: WorkspaceOverlays, indicators: Vec<WorkspaceIndicator>, panes: Vec<WorkspacePane>, chart_style: ChartStyle, display: DisplayOptions, time_zone: WorkspaceTimeZone, theme_overrides: ThemeOverrides }` ; `WORKSPACE_FORMAT_VERSION = 2`, version du document d’Overlay imbriqué `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`. `WorkspacePane` contient `{ pane, kind, height_ratio, y_axes }`. |
| `WorkspaceTimeZone` | `{ Fixed(TimeZoneOffset), Iana(String) }`. Le wire v2 est `{"kind":"fixed","offset_minutes":480}` ou `{"kind":"iana","identifier":"Asia/Shanghai"}` ; les documents v1 (`display.timezone_minutes`) sont mappés sur `Fixed` à la lecture et toujours écrits en v2 ; les résolveurs personnalisés ne sont pas sérialisables. |
| `WorkspaceError` | Variantes d’échec strictes du codec/de la restauration, dont `Json`, `UnsupportedVersion`, `UnsupportedOverlayVersion`, `UnsupportedTimeZone { reason }` (capture d’un résolveur personnalisé, lecture IANA sans feature, identifiants vides ou inconnus), `InvalidDisplay { field, reason }` (par exemple `timezone_minutes` en v1 ou `time_zone.offset_minutes` en v2), `InvalidOverlay`, `DuplicateOverlayId`, `DuplicateIndicatorId`, `DuplicatePaneId`, `UnknownPane`, `UnknownIndicatorInPane`, `UnknownIndicator` et des erreurs de paramètres/plages ; tout échec laisse la vue intacte. |
| `CustomHotkeyBinding` / `HotkeyBindingError` | `{ pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }` ; `new` refuse un id vide (`EmptyId`) ou `> 128` octets (`IdTooLong`). Lié via `HotkeyBindings::with_custom_binding` (différent du `with_binding` intégré) ; émet `ChartEvent::CustomHotkey { id: SmolStr }`. |
| `ViewportActionKind` | `{ Zoom, Scroll }` : type d’une `ViewportAction`. |
| `ChartEventListener` | Table de callbacks clonable avec `new`, `with_handler`, `add_handler`, `remove_handler`, `clear_handlers`, `handler_count`, `has_handler` et `dispatch`. |
| `ChartEventSubscriptionId` | Id d’abonnement monotone attribué par un `ChartEventListener` ; jamais réutilisé après suppression. |

## Limites

- Cette page est une référence rapide des champs et sémantiques, pas une référence API complète. Les signatures détaillées, les bornes de traits et chaque chaîne de méthodes se trouvent sur docs.rs.
- Certains types exposent des méthodes auxiliaires supplémentaires volontairement omises ici ; consultez les guides pour le comportement et docs.rs pour les signatures.
- Les réexportations entre crates sont définies par `klinegp/src/lib.rs` ; la façade promeut les modules centraux et les types GPUI non ambigus à la racine du crate, tandis que les modules GPUI restent sous `gpui_adapter`.
- Les champs documentés ici décrivent la version actuelle ; vérifiez le CHANGELOG pour les ajouts des versions ultérieures.

## Voir aussi

- [Référence de l’API View](api-view.md) — méthodes groupées sur `KLineChartView`.
- [Configuration et mise en page](api-config.md) — champs `ChartConfig` et dispositions par défaut.
- [Intégration des données](data-integration.md) — utilisation pratique de `Series`, `DataLoader` et `Tick`.
- [Indicateurs](indicators.md) — catalogue des indicateurs intégrés et règles de paramètres.
- [Dessin et Overlays](overlays.md) — outils d’Overlay, style et persistance `overlay_store`.
- [Marqueurs d’événements](markers.md) — validation, disposition et interaction des marqueurs.
- [Événements](events.md) — charges utiles de `ChartEvent` et ordre de diffusion.
- [Premiers pas](getting-started.md) — installer les crates et exécuter les exemples.
