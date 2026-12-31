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
| `ChartMarker` | `{ id: MarkerId, anchor: MarkerAnchor, label: String, style: MarkerStyle, detail: Option<MarkerDetail> }` ; données de marqueur en lecture seule appartenant à l’hôte. |
| `MarkerId` | `pub struct MarkerId(pub u64)`, attribué par l’hôte et unique dans une liste de marqueurs. |
| `MarkerAnchor` | `Bar { time_ms: f64, side: MarkerSide }` ou `Point { time_ms: f64, price: f64, side: MarkerSide }`. |
| `MarkerSide` | `{ Above, Below }`. |
| `MarkerStyle` | `{ color_index: u8 }`, un index dans `Theme::series_palette` de `0..8`. |
| `MarkerDetail` | `{ title: Option<String>, summary: Option<String>, lines: Vec<String> }` ; au moins un élément de texte est requis. |
| `MarkerError` | Échec de validation : `DuplicateId`, `InvalidLabel`, `InvalidDetail`, `TextTooLong`, `InvalidColorIndex` ou `NonFiniteAnchor`. |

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
| `ChartSceneInput` | Entrée publique de composition de scène ; depuis 0.7.0, elle inclut `selected_overlays: &[OverlayId]` (sélection multiple dans l’ordre de dessin) et `marquee: Option<Rect>` (rectangle de sélection actif). Mettez à jour les littéraux de structure externes ; les deux champs sont des références empruntées. |

## Types de thème, d’affichage et de formatage

| Type | Champs et sémantique |
|---|---|
| `Theme` | Douze jetons : `bg`, `grid`, `axis_line`, `axis_text`, `up`, `down`, `volume_up`, `volume_down`, `crosshair`, `tooltip_bg`, `tooltip_text` et `series_palette: [Color; 8]`. |
| `ThemeOverrides` | Les mêmes douze jetons en champs `Option` ; les jetons non définis suivent le thème de base. |
| `Color` | `{ r: u8, g: u8, b: u8, a: u8 }` en sRGB avec alpha droit (non prémultiplié). |
| `DisplayOptions` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, group_thousands: bool, trim_trailing_zeros: bool, timezone: TimeZoneOffset, show_timezone_suffix: bool }`. `volume_precision` vaut `None` par défaut et conserve deux décimales de volume. `with_symbol_meta(Option<&SymbolMeta>)` est le seul point de fusion : les valeurs du symbole priment sur les valeurs globales. |
| `TimeZoneOffset` | Décalage UTC fixe en minutes (`-840..=840`, est positif) avec `UTC` et `new(minutes)` renvoyant `Option<Self>`. |
| `Locale` | `{ ZhCn, EnUs }` ; `Locale::ALL` liste les deux et `ZhCn` est le défaut. |
| `AxisTickFormatters` | Callbacks facultatifs de libellés de graduations de prix et de temps, construits avec `new`, `with_price` et `with_time`. |
| `PriceLabelContext` | `{ pane: PaneId, axis_id: YAxisId, mode: PriceScaleMode, value: f64 }` ; `value` est toujours le prix brut. |
| `TimeLabelContext` | `{ period: Period, index: usize, timestamp_ms: i64, timezone: TimeZoneOffset }`. |
| `TooltipFormatter` | Callback facultatif de lignes d’infobulle OHLC, construit avec `new` et `with_lines`. |
| `TooltipContext` | `{ pane: PaneId, index: usize, period: Period, bar: Bar, previous_close: Option<f64>, change_percent: Option<f64> }`. |
| `MAX_TOOLTIP_LINES` | `32` : nombre maximal de lignes personnalisées d’infobulle. |
| `BigNumberStyle` | `{ International, Chinese }` (`Clone, Copy, Debug, PartialEq, Eq`) pour `format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String` : suffixes `K`/`M`/`B`/`T` ou `万`/`亿`/`万亿`, passage de palier sur valeur arrondie, `decimals` plafonné à `MAX_PRICE_PRECISION` (12). |

## Types d’événements

| Type | Champs et sémantique |
|---|---|
| `ChartEvent` | Seize variantes : `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged { selected_overlay, selected_overlays }`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`, `PanesChanged`, `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `CustomHotkey`, `OverlayTextEditRequested { overlay, current_text }` et `OverlayTextEditClosed { overlay, committed }`. |
| `RestoreOptions` / `RestoreStrategy` | `RestoreOptions { strategy }` ; `RestoreStrategy` vaut `{ Strict, SkipUnknown }` (défaut `Strict`). `SkipUnknown` n’ignore que les définitions d’indicateurs personnalisés non enregistrées et enregistre `SkippedIndicator { index, id, definition, reason }` dans `RestoreReport`. |
| `WorkspaceEnvelope` | `{ version: u32, overlays: WorkspaceOverlays, indicators: Vec<WorkspaceIndicator>, panes: Vec<WorkspacePane>, chart_style: ChartStyle, display: DisplayOptions, theme_overrides: ThemeOverrides }` ; `WORKSPACE_FORMAT_VERSION = 1`, version du document d’Overlay imbriqué `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`. `WorkspacePane` contient `{ pane, kind, height_ratio, y_axes }`. |
| `WorkspaceError` | Variantes d’échec strictes du codec/de la restauration, dont `Json`, `UnsupportedVersion`, `UnsupportedOverlayVersion`, `InvalidOverlay`, `DuplicateOverlayId`, `DuplicateIndicatorId`, `DuplicatePaneId`, `UnknownPane`, `UnknownIndicatorInPane`, `UnknownIndicator` et des erreurs de paramètres/plages ; tout échec laisse la vue intacte. |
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
