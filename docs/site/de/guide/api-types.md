---
title: Kern-Datentypen
description: Feldebene-Referenz für die Kern-Daten-, Indikator-, Overlay-, Marker-, Layout-, Theme- und Ereignistypen, die von klinegp-core exportiert werden.
---

# Kern-Datentypen

Diese Seite ist eine Kurzreferenz auf Feldebene für die zentralen Typen, die `klinegp-core` exportiert und über die `klinegp`-Fassade re-exportiert. Daten-, Indikator-, Overlay-, Marker-, Layout-, Skalen-, Theme-, Anzeige- und Ereignistypen sind in Tabellen mit ihren Feldern und Kernsemantiken gruppiert. Vollständige Signaturen und jede Methode stehen auf [docs.rs/klinegp-core](https://docs.rs/klinegp-core) und [docs.rs/klinegp](https://docs.rs/klinegp).

## Fassade und Modulaufbau

- `klinegp::core` re-exportiert das Crate `klinegp-core`, einschließlich seiner Module und obersten Typen.
- `klinegp::gpui_adapter` stellt die GPUI-0.3-Adapterschicht bereit (`KLineChartView`, das Chart-Element, Painter und Text-Cache).
- Gängige Kern- und GPUI-Typen werden direkt aus der Wurzel des Crates `klinegp` re-exportiert, sodass Host-Code normalerweise nur von `klinegp` abhängt.
- Die Fassade `overlay_store` bietet versionierte Overlay-JSON-Persistenz: `serialize_overlays`, `deserialize_overlays`, `OVERLAY_FORMAT_VERSION` und `OverlayEnvelope`.
- Die Fassade `marker_store` (neu in 0.8.0) bietet versionierte JSON-Persistenz für Ereignismarkierungen: `serialize_markers`, `deserialize_markers`, `MARKER_FORMAT_VERSION` (1) und `MarkerEnvelope`; sie ist ein reiner Codec, schreibt keine Dateien und berührt keine Ansicht. `ChartLinkGroup` ist im GPUI-Adapter definiert und wird von `klinegp` re-exportiert. Die Zeitzonenverträge `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset` und – mit dem Feature `iana-timezone` – `IanaTimeZone`/`IanaTimeZoneError` werden aus `klinegp-core` und der Wurzel des Crates `klinegp` exportiert; `WorkspaceTimeZone` ist in `workspace_store` definiert und wird von `klinegp` re-exportiert.

```rust
use klinegp::core::{Bar, ChartMarker, DataLoader, IndicatorKey, Overlay, Period, Series};
use klinegp::{ChartConfig, KLineChartView, Theme, overlay_store};
```

## Daten- und Ladetypen

| Typ | Felder und Semantik |
|---|---|
| `Bar` | `{ ts: i64, open, high, low, close, volume: f64 }`. `ts` ist in UTC-Millisekunden. Die Validierung erfordert endliche Werte, `volume >= 0`, `high >= max(open, close)` und `low <= min(open, close)`. Das Speicherlayout beträgt 48 Bytes. |
| `Tick` | `{ ts: i64, price: f64, volume_delta: f64 }`. `ts` ist der vom Upstream-Feed ausgerichtete Bucket-Startzeitstempel; `volume_delta` muss endlich und nicht negativ sein. |
| `Period` | `#[non_exhaustive]`-Enum: `{ Min1, Min5, Min15, Min30, Hour1, Hour4, Day1, Week1, Month1, Second1, Second5, Second15, Second30, Year1, Custom(PeriodSpec) }`. `PeriodSpec` ist `{ unit: PeriodUnit, span: u32 }`; `PeriodUnit` ist `{ Second, Minute, Hour, Day, Week, Month, Year }`. `nominal_ms()` liefert `Some(ms)` für Perioden fester Länge (`Second*`, `Min*`, `Hour*`, `Day1` und benutzerdefinierte Spannen mit festen Einheiten) sowie `None` für `Week1` / `Month1` / `Year1`, kalenderbasierte benutzerdefinierte Einheiten, Span 0 und Überlauf. `is_intraday()` ist für Sekunden-, Minuten- und Stundenperioden sowie für benutzerdefinierte Spannen dieser Einheiten mit `span >= 1` wahr; `label()` liefert kurze Labels wie `1m`, `15s`, `1Y` und `2m`. Benutzerdefiniertes JSON nutzt die standardmäßige extern getaggte Form `{"Custom":{"unit":"Minute","span":2}}`; ältere JSON-Werte wie `"Min1"` bleiben lesbar. |
| `SymbolId` | Von einer `Series` gespeicherte Instrumentenkennung. |
| `SymbolMeta` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, display_name: Option<SmolStr> }`. Anzeigeüberschreibungen je Symbol für Preisgenauigkeit, Volumengenauigkeit und zugängliche Benennung. Nicht gesetzte Genauigkeiten fallen auf `DisplayOptions` zurück; `display_name` beeinflusst nur Barrierefreiheits-Zusammenfassungen. Wird nicht als Teil von `Series` serialisiert und nicht von Loadern verwendet. |
| `Series` | Zeitlich aufsteigende Balken mit höchstens einem optionalen entstehenden Balken und optionalem Umsatz-Seitenwert. Mit `new`, `from_closed` oder `from_closed_with_turnover` bauen; mit `len`, `get`, `last`, `closed`, `forming` und `turnover_at` lesen. |
| `TickOutcome` | Ergebnis eines Tick-Push: `UpdatedForming`, `RolledForming`, `StartedForming` oder `Dropped(DropReason)`. |
| `DropReason` | Warum ein Tick verworfen wurde: `StaleLowerTs` oder `AlreadyClosed` (beide tragen die verglichenen Zeitstempel). |
| `DataLoader` | Vom Host implementiertes Trait: `load(&self, LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>`. |
| `LoadRequest` | `{ symbol: SymbolId, period: Period, before_ts: Option<i64>, limit: usize }`. `before_ts` ist `None` für die neueste Seite. |
| `LoadResponse` | `{ bars: Vec<Bar>, turnover: Option<Vec<f64>>, has_more_older: bool }`. `turnover` muss, wenn vorhanden, dieselbe Länge wie `bars` haben und endliche nicht negative Werte enthalten. |
| `LoadError` | `{ message: String, retryable: bool }`. |
| `LoadKind` | `{ Latest, Older }`: Ersetzung der neuesten Seite oder Voranstellen älterer Historie. |
| `LoadStatus` | `{ Idle, Loading, Loaded, Error { message, retryable } }`. |
| `RequestTicket` | `{ generation: u64, kind: LoadKind, request: LoadRequest }`, um ein asynchrones Ergebnis an den Controller zurückzugeben. |
| `LoadApply` | `Stale` und `Ignored` tragen keine Felder; `Replaced { has_more_older: bool }`, `Prepended { count: usize, has_more_older: bool }` und `Failed { retryable: bool }` tragen ihre Ergebnissdetails. |
| `DEFAULT_LOAD_LIMIT` | `500`: standardmäßige Anzahl der pro Seite angeforderten Balken. |

## Indikatortypen

| Typ | Felder und Semantik |
|---|---|
| `IndicatorKind` | Aufzählung der 27 integrierten Indikatoren; `IndicatorKind::ALL` listet sie in Tabellenreihenfolge. |
| `IndicatorId` | `pub struct IndicatorId(pub u32)`, von der Ansicht oder `IndicatorSet` vergeben. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. `default_for` baut die Standardparameter; Kurzkonstruktoren erstellen gängige Schlüssel; `validate()` prüft Anzahl, Endlichkeit, Ganzzahligkeit, Bereiche und Beziehungen. |
| `IndicatorBinding` | `{ id: IndicatorId, pane: PaneId, key: IndicatorKey, y_axis_id: Option<YAxisId> }`, bei der Erstellung der Ansicht konsumiert. |
| `IndicatorSpec` | Instanzidentität: `Builtin(IndicatorKey)` oder `Custom(CustomIndicatorKey)`. |
| `CustomIndicatorKey` | `{ definition: IndicatorDefId, params: IndicatorParams }`, gebaut mit `CustomIndicatorKey::new(def_id, params)`. |
| `IndicatorDefinition` | Trait für eigene Indikatoren zur Kompilierzeit: `id`, `name`, `parameters` und `build`. |
| `Indicator` | Trait für Berechnungsdefinitionen: `outputs`, `warmup`, `create_state` und ein Standard-`recompute_all`. |
| `IndicatorState` | Trait für inkrementellen Zustand: `step`, optionales `step_with_turnover` und ein `snapshot` fester Größe. |
| `IndicatorParamSpec` | `{ label: &'static str, default: f64, min: f64, max: f64, integer: bool }`; bauen mit `new`, `integer` oder `decimal`. |
| `OutputSpec` | `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. |
| `OutputDraw` | `#[non_exhaustive]` `{ Line, Step, Histogram, Circle, Band { other: OutputId } }`; `Step` zeichnet Treppenlinien, `Band` füllt zwischen eigener und `other`-`Line`/`Step`-Grenze. |
| `OutputColor` | `{ Palette(u8), Volume, Sign, Midpoint, Rising }` als Theme-Farbsemantik. |
| `IndicatorCatalog` / `IndicatorCatalogBuilder` | Gemeinsamer schreibgeschützter Definitionskatalog (`register(Arc<dyn IndicatorDefinition>) -> Result<(), IndicatorDefinitionError>` auf `&mut self`, `build()`, `get`, `len`, `is_empty`, `ids`, `catalog.build(&CustomIndicatorKey)`); pro View per `set_indicator_catalog` eingehängt. |
| `IndicatorOutputStyle` | Stilüberschreibung je Ausgabe `{ color: Option<Color>, line_width: Option<f64> }` (`Default` alles `None`; `validate()` erlaubt `line_width` in `0.5..=8.0`); verwaltet über `set_indicator_output_style`, `clear_indicator_output_style`, `indicator_output_style`. |
| `IndicatorSnapshot` / `IndicatorSnapshotSpec` / `IndicatorOutputSnapshot` | Nur zur Erfassung gedacht: `{ spec, pane, y_axis_id, outputs }` aus `view.indicator_snapshots()` / `IndicatorSet::snapshots()`; `spec`-Tag `"type"` = `"builtin"` (`kind`, `params`) oder `"custom"` (`definition`, `params`), Ausgabe `{ visible: bool (default true), style: Option<IndicatorOutputStyle> }` (Standardstil ausgelassen); `to_indicator_spec()`, `builtin_key()`. |
| `OutputId` | `pub struct OutputId(pub usize)`, der nullbasierte Ausgabeindex. |

## Overlay- und Markertypen

| Typ | Felder und Semantik |
|---|---|
| `Overlay` | `{ id: OverlayId, kind: OverlayKind, anchors: SmallVec<[DataPoint; 2]>, text: Option<String>, style: OverlayStyle, locked: bool, visible: bool }`. |
| `OverlayId` | `pub struct OverlayId(pub u32)`; neue IDs werden ab 1 vergeben. |
| `OverlayKind` | 18 integrierte Werkzeuge: `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation`, `SimpleTag`. |
| `OverlayStyle` | `{ color: OverlayColor, line_width: f64, line_style: OverlayLineStyle, fill: bool, show_labels: bool }` (Feld `color_index` entfernt; stattdessen `OverlayColor::Palette(i)`). |
| `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }`; JSON snake_case `"solid"`/`"dashed"`/`"dotted"` (Aliase `"Solid"`/`"Dashed"`/`"Dotted"` ebenfalls gelesen); `Dotted` nutzt `Dash { on: 1.5, off: 3.0 }`. |
| `OverlayColor` | `Palette(u8)` (`0..8` Palettenindex, `index >= 8` lässt `validate()` mit `OverlayError::InvalidColorIndex` scheitern) oder `Custom(Color)` (beliebiges RGBA); serde `{"palette":3}` oder `{"custom":{"r":1,"g":2,"b":3,"a":128}}`; `resolve(theme)`. |
| `parse_hex_color` / `format_hex_color` | `parse_hex_color(&str) -> Result<Color, HexColorError>` parst getrimmtes `#RRGGBB`/`#RRGGBBAA` oder liefert `HexColorError::InvalidFormat`; `format_hex_color(Color) -> String` liefert großes `#RRGGBB` ohne Alpha. |
| `OverlayFilter` / `OverlayRemoval` | Filter `{ kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` (`Default` alles `None`, `matches(&Overlay)`); Ergebnis `{ removed, skipped_locked, skipped_unknown }` von `remove_overlays` / `remove_overlays_matching` (IDs aus `overlay_ids`). |
| `DataPoint` | `{ time_ms: f64, price: f64 }`: kontinuierliche UTC-Millisekunden-Zeit und Rohpreis. |
| `SnapOptions` | `{ snap_ohlc, price_step, bar_center, crosshair, tolerance_px }` mit einer Standardtoleranz von 8 logischen px. |
| `OverlayEnvelope` | `{ version: u32, overlays: Vec<Overlay> }`; `OVERLAY_FORMAT_VERSION` ist beim Schreiben `2`, und `deserialize_overlays` akzeptiert `1..=2` (`1` und `2`). |
| `OverlayClipboard` | `{ version: u32, overlays: Vec<Overlay> }`; `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`; `OverlayClipboard::new(overlays)` validiert Nichtleere, jedes Overlay und eindeutige IDs und bewahrt die ursprünglichen IDs in der Nutzlast auf. |
| `OverlayClipboardError` | GPUI-Fehler beim Einfügen/Vervielfältigen: `InvalidClipboard`, `InvalidOffset`, `InsufficientBarSpacing`, `Overlay(OverlayError)` oder `IdExhausted`; jeder Fehlerpfad hat keine Nebenwirkungen. |
| `ClipboardEnvelopeError` | JSON-Fehler der Fassade: `Json`, `UnsupportedVersion { found, expected }`, `Empty`, `InvalidOverlay { index, source }` oder `DuplicateId { index, id }`; `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` stellen den v1-Umschlag bereit. |
| `PasteOffset` | `{ Auto, None, Data { time_ms, price } }` für `paste_overlays`; `Auto` bildet den Mittelpunkt des Begrenzungsrahmens der Zwischenablage auf das Fadenkreuz ab oder fällt auf einen Zeitversatz im Gegenwert von zehn Balken zurück, `None` behält Anker, `Data` addiert ein gleichmäßiges endliches Delta. |
| `validate_overlay_text` | `validate_overlay_text(kind, text) -> Result<(), OverlayError>`; gemeinsame Textregel für `Overlay::validate` und Host-Modal-Commits (nicht leer, keine Steuerzeichen/Zeilenumbrüche, höchstens `OVERLAY_TEXT_MAX_CHARS = 160` Unicode-Skalare; nichttextuelle Arten liefern `UnexpectedText`). |
| `ChartMarker` | `{ id: MarkerId, pane: PaneId, anchor: MarkerAnchor, label: String, style: MarkerStyle, detail: Option<MarkerDetail> }`; schreibgeschützte, vom Host verwaltete Markerdaten. `ChartMarker::new` setzt `pane` standardmäßig auf `PaneId(0)` (Hauptpreisbereich), mit den Buildern `with_pane`, `with_style` und `with_detail`; `pane` wird nicht von `validate_markers` validiert, und das Layout überspringt Bereiche, die im wirksamen Layout fehlen. |
| `MarkerId` | `pub struct MarkerId(pub u64)`, vom Host vergeben und innerhalb einer Markerliste eindeutig. |
| `MarkerAnchor` | `Bar { time_ms: f64, side: MarkerSide }` oder `Point { time_ms: f64, price: f64, side: MarkerSide }`. |
| `MarkerSide` | `{ Above, Below }`. |
| `MarkerStyle` | `{ color: OverlayColor, shape: MarkerShape }`; `Default` ist `OverlayColor::Palette(0)` + `MarkerShape::Bubble`. `validate()` akzeptiert Palettenindizes `0..8` und jedes `Custom`-RGBA und bildet einen Palettenindex außerhalb des Bereichs auf `MarkerError::InvalidColorIndex { color_index }` ab. Das frühere Feld `color_index: u8` wurde entfernt (0.8.0). |
| `MarkerShape` | `{ Bubble, Dot, Flag }` (`Clone, Copy, Debug, Default, PartialEq, Eq, Hash`; JSON snake_case `bubble`/`dot`/`flag`). `Bubble` ist die standardmäßige Kapselbeschriftung, `Dot` ein 8×8-Ankerpunkt ohne Text/Hinweislinie/Ausweichen, `Flag` eine kompakte gepolsterte Beschriftung, die am Ausweichen teilnimmt. |
| `MarkerDetail` | `{ title: Option<String>, summary: Option<String>, lines: Vec<String> }`; mindestens ein Textelement ist erforderlich. |
| `MarkerError` | Validierungsfehler: `DuplicateId`, `InvalidLabel`, `InvalidDetail`, `TextTooLong`, `InvalidColorIndex` oder `NonFiniteAnchor`. |
| `MarkerBubbleLayout` | `{ id: MarkerId, pane: PaneId, shape: MarkerShape, anchor: Point, bubble_rect: Rect, leader_end: Point, color: OverlayColor }`; eine platzierte Form im endgültigen Layout. `bubble_rect` ist auch das Trefferrechteck (bei Dot der Begrenzungsrahmen des Punkts); `leader_end` entspricht bei Dot dem Anker. |
| `MarkerCardLayout` | `{ marker_id: MarkerId, kind: MarkerCardKind, rect: Rect, lines: Vec<String>, color: OverlayColor }`; `MarkerCardKind` ist `{ Hover, Active }`. |
| `MarkerFrameLayout` | `{ bubbles: Vec<MarkerBubbleLayout>, card: Option<MarkerCardLayout>, stats: MarkerLayoutStats }`; `bubbles` enthält alle platzierten Formen, geordnet nach wirksamer Bereichsreihenfolge und dann nach Host-Listenreihenfolge. |
| `MarkerLayoutStats` | Layoutstatistik pro Frame: `total`, `placed`, `skipped`, `bubbles`, `dots`, `flags`, `skipped_unknown_pane`, `skipped_missing_bar`, `skipped_non_finite_anchor`, `skipped_outside_plot`, `skipped_too_wide`, `skipped_no_slot` und `max_stack_depth` (größte Anzahl platzierter Label-Formen an einem `(pane, side)`, 0 ohne). Invarianten: `total == placed + skipped`, `skipped == sum(skipped_*)`, `placed == bubbles + dots + flags`. |
| `layout_marker_frame_panes` | Mehrbereichs-Layouteinstieg: `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active) -> MarkerFrameLayout`. `layout_marker_frame` / `layout_marker_bubbles` bleiben Ein-Bereich-Wrapper für `PaneId(0)`; `layout_marker_card` behält seine Signatur. |
| `MarkerEnvelope` / `MarkerEnvelopeError` | `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }` mit `new` und `validate`; `MARKER_FORMAT_VERSION = 1`. Fehlervarianten: `Json(serde_json::Error)`, `UnsupportedVersion { found, expected }`, `InvalidMarker { index, source }` und `DuplicateId { index, id }` (0-basierte Indizes). Fassadenfunktionen `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` und `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`. Strenges JSON: nur Version 1 (`0`/`2+` nicht unterstützt), unbekannte Felder überall abgelehnt und ein einzelner Validierungsdurchlauf (zuerst Version, dann Marker-Validierung pro Index gefolgt von der Prüfung auf doppelte IDs gegen frühere Einträge), ohne Teilausgabe. |

## Layout- und Skalentypen

| Typ | Felder und Semantik |
|---|---|
| `Viewport` | `{ right: f64, bar_width: f64, right_padding_ratio: f64 }`. `right` ist der kontinuierliche Index am rechten Rand der Zeichenfläche. |
| `PaneId` | `pub struct PaneId(pub u32)`, nullbasiert. Anfangslayouts vergeben IDs in Reihenfolge; ein zur Laufzeit erstellter Bereich nimmt die aktuelle maximale ID plus eins (mit Überlaufprüfung), und das Löschen eines Bereichs nummeriert die übrigen nicht neu. |
| `PaneInsert` | `{ After(PaneId), End }`; Position, an der ein neuer Laufzeit-Indikatorbereich eingefügt wird: nach dem angegebenen Bereich oder am Ende des vollständigen Layouts. |
| `PaneKind` | `{ Main, Volume, Indicator(IndicatorId) }`. |
| `ChartLayout` | `{ panes: Vec<Pane>, x_axis_height: f64, y_axis_width: f64, gap: f64 }`; `analysis_default()` und `single_main()` bauen die Standardlayouts. |
| `Pane` | `{ id: PaneId, kind: PaneKind, height_ratio: f64, y_axes: Vec<YAxis>, indicators: Vec<IndicatorId> }`. |
| `YAxis` | `{ id: YAxisId, side: YAxisSide, inside: bool, mode: PriceScaleMode, reverse: bool, range: AxisRange }`. |
| `YAxisId` | `pub struct YAxisId(pub u32)`; `YAxisId::PRIMARY` ist `YAxisId(0)`. |
| `YAxisSide` | `{ Left, Right }`. |
| `AxisRange` | `{ Auto, Fixed { min: f64, max: f64 } }`. |
| `AxisLayoutOptions` | `{ x_axis_height: f64, y_axis_width: f64, gap: f64 }` in logischen px. |
| `PriceScaleMode` | `{ Linear, Log, Percent }`. |
| `PriceScale` | `{ mode: PriceScaleMode, min: f64, max: f64, top_pad_ratio: f64, bottom_pad_ratio: f64, reference_price: Option<f64>, reverse: bool }`. |
| `ChartSceneInput` | Öffentliche Eingabe der Szenenzusammensetzung; enthält `time_zone: &ChartTimeZone` (seit 0.9.0 erforderlich), `selected_overlays: &[OverlayId]` (Mehrfachauswahl in Zeichenreihenfolge) und `marquee: Option<Rect>` (aktives Auswahlrechteck). Externe Struct-Literale sind zu aktualisieren; diese Felder sind geborgte Referenzen. |

## Theme-, Anzeige- und Formatierungstypen

| Typ | Felder und Semantik |
|---|---|
| `Theme` | Zwölf Tokens: `bg`, `grid`, `axis_line`, `axis_text`, `up`, `down`, `volume_up`, `volume_down`, `crosshair`, `tooltip_bg`, `tooltip_text` und `series_palette: [Color; 8]`. |
| `ThemeOverrides` | Dieselben zwölf Tokens als `Option`-Felder; nicht gesetzte Tokens folgen dem Basis-Theme. |
| `Color` | `{ r: u8, g: u8, b: u8, a: u8 }` in sRGB mit Straight-Alpha (nicht vormultipliziert). |
| `DisplayOptions` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, group_thousands: bool, trim_trailing_zeros: bool, show_timezone_suffix: bool }` (`Clone, Copy, Debug, PartialEq`; das 0.9.0-Feld `timezone` und die Methode `format_tooltip_time` wurden entfernt). `volume_precision` ist standardmäßig `None` und behält zwei Volumen-Nachkommastellen. `with_symbol_meta(Option<&SymbolMeta>)` ist der einzige Zusammenführungspunkt: Symbolwerte haben Vorrang vor globalen Werten. |
| `TimeZoneOffset` | Fester UTC-Versatz in Minuten (`-840..=840`, Osten positiv) mit `UTC`, `new(minutes) -> Option<Self>` und `label()`, das Beschriftungen der Art `UTC` / `UTC+8` / `UTC+5:30` liefert; wird von festen `ChartTimeZone`-Werten verwendet. |
| `ChartTimeZone` | Chartweite Zeitzone: `Fixed(TimeZoneOffset)` oder `Resolver(Arc<dyn TimeZoneResolver>)`; `Clone`, aber nicht `Copy`, `Default` = `Fixed(TimeZoneOffset::UTC)`. `fixed(offset)`, `resolver(Arc<dyn TimeZoneResolver>)`, `offset_at(utc_ms) -> TimeZoneOffset`, `label_at(utc_ms) -> String`, `format_tooltip_time(ts_ms, show_suffix) -> String`, `fixed_offset() -> Option<TimeZoneOffset>` und `identifier() -> Option<&str>`; die Gleichheit vergleicht feste Versätze nach Wert und Resolver über `Arc::ptr_eq`. Das feature-gebundene `iana(identifier) -> Result<Self, IanaTimeZoneError>` erfordert `iana-timezone`. |
| `TimeZoneResolver` | Host-Trait (`Send + Sync + 'static`): erforderlich ist `offset_at(&self, utc_ms: i64) -> TimeZoneOffset`, standardmäßig `label_at(&self, utc_ms: i64) -> String` (das Versatz-Label) und `identifier(&self) -> Option<&str>` (`None`). Wird einmal pro angezeigtem Zeitstempel aufgerufen; muss deterministisch sein und darf weder Systemzeitzone noch aktuelle Zeit lesen. |
| `IanaTimeZone` / `IanaTimeZoneError` | Nur Feature `iana-timezone`: `IanaTimeZone::new(identifier) -> Result<Self, IanaTimeZoneError>` löst IANA-Regeln aus der mit `jiff 0.2.46` gebündelten tzdb auf; `UnknownIdentifier(String)` deckt leere und unbekannte Namen ab; `identifier()` liefert den gespeicherten Namen; Labels sind numerische Versätze wie `UTC-5`; Zeitstempel außerhalb des jiff-Bereichs fallen auf UTC zurück. |
| `Locale` | `{ ZhCn, EnUs }`; `Locale::ALL` listet beide und `ZhCn` ist der Standard. |
| `AxisTickFormatters` | Optionale Callbacks für Preis- und Zeit-Tick-Beschriftungen, gebaut mit `new`, `with_price` und `with_time`. |
| `PriceLabelContext` | `{ pane: PaneId, axis_id: YAxisId, mode: PriceScaleMode, value: f64 }`; `value` ist immer der Rohpreis. |
| `TimeLabelContext` | `{ period: Period, index: usize, timestamp_ms: i64, timezone: TimeZoneOffset }`; `timezone` ist der am `timestamp_ms` dieses Ticks unter der Chart-Zeitzone aufgelöste lokale Versatz. |
| `TooltipFormatter` | Optionaler Callback für OHLC-Tooltip-Zeilen, gebaut mit `new` und `with_lines`. |
| `TooltipContext` | `{ pane: PaneId, index: usize, period: Period, bar: Bar, previous_close: Option<f64>, change_percent: Option<f64> }`. |
| `MAX_TOOLTIP_LINES` | `32`: maximale Anzahl benutzerdefinierter Tooltip-Zeilen. |
| `BigNumberStyle` | `{ International, Chinese }` (`Clone, Copy, Debug, PartialEq, Eq`) für `format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String`: Suffixe `K`/`M`/`B`/`T` oder `万`/`亿`/`万亿`, Stufenwechsel nach gerundetem Anzeigewert, `decimals` begrenzt auf `MAX_PRICE_PRECISION` (12). |

## Ereignistypen

| Typ | Felder und Semantik |
|---|---|
| `ChartEvent` | Sechzehn Varianten: `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged { selected_overlay, selected_overlays }`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`, `PanesChanged`, `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `CustomHotkey`, `OverlayTextEditRequested { overlay, current_text }` und `OverlayTextEditClosed { overlay, committed }`. |
| `ChartLinkGroup` | GPUI-Handle zur Ansichtsverknüpfung (`klinegp_gpui::ChartLinkGroup`, re-exportiert von `klinegp`): `#[derive(Clone)]`, geteilte `Rc<RefCell<...>>`-Mitgliedschaftstabelle (nicht `Send`/`Sync`; nur GPUI-Hauptthread), `new()` und `member_count()` (lebende schwache Mitglieder; bereinigt freigegebene Ansichten lazy). Mitglieder sind nur `WeakEntity<KLineChartView>`. Ansichten treten mit `link_group()` / `set_link_group(Option<ChartLinkGroup>, cx) -> bool` bei; dieselbe Gruppe liefert `false`, der Beitritt synchronisiert nicht sofort, ein Wechsel meldet die alte Gruppe ab und `None` verlässt sie. Verknüpft nur das sichtbare Zeitfenster und Fadenkreuz des Hauptbereichs; nicht in `ChartEvent`, nicht serialisiert und nicht in `workspace_store`; die TUI unterstützt es nicht. |
| `HotkeyAction` (Marker-Aktionen) | 0.8.0 hängt `PreviousMarker` und `NextMarker` an das `#[non_exhaustive]`-Enum an; standardmäßige unveränderte Bindungen sind `[` (vorher) und `]` (nächste), Teil von `HotkeyBindings::default_bindings()` und über `default_action_for` abgefragt, solange `builtin_enabled` aktiv ist. Die Navigation umfasst platzierte Marker mit Detail über alle Bereiche, geordnet nach Ankerzeit und dann Host-Reihenfolge, mit Umlauf. |
| `RestoreOptions` / `RestoreStrategy` | `RestoreOptions { strategy }`; `RestoreStrategy` ist `{ Strict, SkipUnknown }` (Standard `Strict`). `SkipUnknown` überspringt nur nicht registrierte benutzerdefinierte Indikatordefinitionen und vermerkt `SkippedIndicator { index, id, definition, reason }` in `RestoreReport`. |
| `WorkspaceEnvelope` | `{ version: u32, overlays: WorkspaceOverlays, indicators: Vec<WorkspaceIndicator>, panes: Vec<WorkspacePane>, chart_style: ChartStyle, display: DisplayOptions, time_zone: WorkspaceTimeZone, theme_overrides: ThemeOverrides }`; `WORKSPACE_FORMAT_VERSION = 2`, verschachtelte Overlay-Version `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`. `WorkspacePane` trägt `{ pane, kind, height_ratio, y_axes }`. |
| `WorkspaceTimeZone` | `{ Fixed(TimeZoneOffset), Iana(String) }`. Das v2-Wire lautet `{"kind":"fixed","offset_minutes":480}` oder `{"kind":"iana","identifier":"Asia/Shanghai"}`; v1-Dokumente (`display.timezone_minutes`) werden beim Lesen auf `Fixed` abgebildet und immer als v2 geschrieben; eigene Resolver sind nicht serialisierbar. |
| `WorkspaceError` | Strenge Codec-/Wiederherstellungsfehlervarianten, darunter `Json`, `UnsupportedVersion`, `UnsupportedOverlayVersion`, `UnsupportedTimeZone { reason }` (Erfassen eines eigenen Resolvers, IANA-Lesen ohne Feature, leere oder unbekannte Kennungen), `InvalidDisplay { field, reason }` (zum Beispiel `timezone_minutes` in v1 oder `time_zone.offset_minutes` in v2), `InvalidOverlay`, `DuplicateOverlayId`, `DuplicateIndicatorId`, `DuplicatePaneId`, `UnknownPane`, `UnknownIndicatorInPane`, `UnknownIndicator` sowie Parameter-/Bereichsfehler; jeder Fehler lässt die Ansicht unverändert. |
| `CustomHotkeyBinding` / `HotkeyBindingError` | `{ pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }`; `new` lehnt leere ID (`EmptyId`) oder `> 128` Byte (`IdTooLong`) ab. Gebunden über `HotkeyBindings::with_custom_binding` (anders als eingebautes `with_binding`); sendet `ChartEvent::CustomHotkey { id: SmolStr }`. |
| `ViewportActionKind` | `{ Zoom, Scroll }`: Art einer `ViewportAction`. |
| `ChartEventListener` | Klonbare Callback-Tabelle mit `new`, `with_handler`, `add_handler`, `remove_handler`, `clear_handlers`, `handler_count`, `has_handler` und `dispatch`. |
| `ChartEventSubscriptionId` | Monotone Abonnement-ID, von einem `ChartEventListener` vergeben; nach dem Entfernen nie wiederverwendet. |

## Grenzen

- Diese Seite ist eine Kurzreferenz zu Feldern und Semantik, keine vollständige API-Referenz. Detaillierte Signaturen, Trait-Grenzen und jede Methodenkette stehen auf docs.rs.
- Einige Typen stellen zusätzliche Hilfsmethoden bereit, die hier absichtlich ausgelassen werden; Verhalten finden Sie in den Leitfäden, Signaturen auf docs.rs.
- Crate-übergreifende Re-Exports sind in `klinegp/src/lib.rs` definiert; die Fassade hebt Kernmodule und eindeutige GPUI-Typen in die Crate-Wurzel, während GPUI-Module unter `gpui_adapter` bleiben.
- Die hier dokumentierten Felder beschreiben das aktuelle Release; Ergänzungen späterer Versionen finden Sie im CHANGELOG.

## Verwandte Themen

- [View-API-Referenz](api-view.md) — gruppierte Methoden an `KLineChartView`.
- [Konfiguration & Layout](api-config.md) — `ChartConfig`-Felder und Standardlayouts.
- [Datenanbindung](data-integration.md) — praktischer Einsatz von `Series`, `DataLoader` und `Tick`.
- [Indikatoren](indicators.md) — Katalog der integrierten Indikatoren und Parameterregeln.
- [Zeichnen & Overlays](overlays.md) — Overlay-Werkzeuge, Styling und `overlay_store`-Persistenz.
- [Ereignismarkierungen](markers.md) — Validierung, Layout und Interaktion von Markern.
- [Ereignisse](events.md) — `ChartEvent`-Nutzlasten und Dispatch-Reihenfolge.
- [Erste Schritte](getting-started.md) — die Crates installieren und die Beispiele ausführen.
