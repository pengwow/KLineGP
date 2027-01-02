---
title: Tipos de datos base
description: Referencia a nivel de campo para los tipos de datos, indicadores, Overlays, marcadores, diseño, tema y eventos exportados por klinegp-core.
---

# Tipos de datos base

Esta página es una referencia rápida a nivel de campo de los tipos clave exportados por `klinegp-core` y reexportados mediante la fachada `klinegp`. Los tipos de datos, indicadores, Overlays, marcadores, diseño, escala, tema, visualización y eventos se agrupan en tablas con sus campos y semántica básica. Las firmas completas y cada método están en [docs.rs/klinegp-core](https://docs.rs/klinegp-core) y [docs.rs/klinegp](https://docs.rs/klinegp).

## Fachada y organización de módulos

- `klinegp::core` reexporta el crate `klinegp-core`, incluidos sus módulos y tipos de nivel superior.
- `klinegp::gpui_adapter` expone la capa adaptadora de GPUI 0.3 (`KLineChartView`, el elemento de gráfico, el painter y la caché de texto).
- Los tipos comunes de core y GPUI se reexportan directamente desde la raíz del crate `klinegp`, por lo que el código del anfitrión normalmente solo depende de `klinegp`.
- La fachada `overlay_store` proporciona persistencia versionada de Overlays en JSON: `serialize_overlays`, `deserialize_overlays`, `OVERLAY_FORMAT_VERSION` y `OverlayEnvelope`.
- La fachada `marker_store` (nueva en 0.8.0) proporciona persistencia JSON versionada de marcadores de eventos: `serialize_markers`, `deserialize_markers`, `MARKER_FORMAT_VERSION` (1) y `MarkerEnvelope`; es un códec puro y no escribe archivos ni toca una vista. `ChartLinkGroup` se define en el adaptador GPUI y lo reexporta `klinegp`. Los contratos de zona horaria `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset` y, con la feature `iana-timezone`, `IanaTimeZone`/`IanaTimeZoneError` se exportan desde `klinegp-core` y la raíz del crate `klinegp`; `WorkspaceTimeZone` se define en `workspace_store` y `klinegp` lo reexporta.

```rust
use klinegp::core::{Bar, ChartMarker, DataLoader, IndicatorKey, Overlay, Period, Series};
use klinegp::{ChartConfig, KLineChartView, Theme, overlay_store};
```

## Tipos de datos y de carga

| Tipo | Campos y semántica |
|---|---|
| `Bar` | `{ ts: i64, open, high, low, close, volume: f64 }`. `ts` está en milisegundos UTC. La validación exige valores finitos, `volume >= 0`, `high >= max(open, close)` y `low <= min(open, close)`. La disposición en memoria es de 48 bytes. |
| `Tick` | `{ ts: i64, price: f64, volume_delta: f64 }`. `ts` es el timestamp de inicio del bucket alineado por el feed ascendente; `volume_delta` debe ser finito y no negativo. |
| `Period` | Enum `#[non_exhaustive]`: `{ Min1, Min5, Min15, Min30, Hour1, Hour4, Day1, Week1, Month1, Second1, Second5, Second15, Second30, Year1, Custom(PeriodSpec) }`. `PeriodSpec` es `{ unit: PeriodUnit, span: u32 }`; `PeriodUnit` es `{ Second, Minute, Hour, Day, Week, Month, Year }`. `nominal_ms()` devuelve `Some(ms)` para períodos de longitud fija (`Second*`, `Min*`, `Hour*`, `Day1` y tramos personalizados con unidades fijas) y `None` para `Week1` / `Month1` / `Year1`, unidades de calendario personalizadas, span 0 y desbordamiento. `is_intraday()` es verdadero para períodos de segundos, minutos y horas y para tramos personalizados con esas unidades cuando `span >= 1`; `label()` devuelve etiquetas cortas como `1m`, `15s`, `1Y` y `2m`. El JSON personalizado usa la forma etiquetada externa predeterminada `{"Custom":{"unit":"Minute","span":2}}`; los valores JSON anteriores como `"Min1"` siguen siendo legibles. |
| `SymbolId` | Identificador de instrumento almacenado por una `Series`. |
| `SymbolMeta` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, display_name: Option<SmolStr> }`. Sobrescrituras de visualización por símbolo para precisión de precio, precisión de volumen y nombre accesible. La precisión no definida recurre a `DisplayOptions`; `display_name` solo afecta al resumen de accesibilidad. No se serializa como parte de `Series` ni lo consumen los cargadores. |
| `Series` | Barras en orden ascendente de tiempo con como máximo una barra en formación opcional y un turnover opcional. Construya con `new`, `from_closed` o `from_closed_with_turnover`; lea con `len`, `get`, `last`, `closed`, `forming` y `turnover_at`. |
| `TickOutcome` | Resultado de enviar un tick: `UpdatedForming`, `RolledForming`, `StartedForming` o `Dropped(DropReason)`. |
| `DropReason` | Por qué se descartó un tick: `StaleLowerTs` o `AlreadyClosed` (ambos llevan los timestamps comparados). |
| `DataLoader` | Trait implementado por el anfitrión: `load(&self, LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>`. |
| `LoadRequest` | `{ symbol: SymbolId, period: Period, before_ts: Option<i64>, limit: usize }`. `before_ts` es `None` para la página más reciente. |
| `LoadResponse` | `{ bars: Vec<Bar>, turnover: Option<Vec<f64>>, has_more_older: bool }`. `turnover`, cuando existe, debe tener la misma longitud que `bars` y contener valores finitos no negativos. |
| `LoadError` | `{ message: String, retryable: bool }`. |
| `LoadKind` | `{ Latest, Older }`: reemplazo de la página más reciente o anteposición de histórico más antiguo. |
| `LoadStatus` | `{ Idle, Loading, Loaded, Error { message, retryable } }`. |
| `RequestTicket` | `{ generation: u64, kind: LoadKind, request: LoadRequest }` usado para devolver un resultado asíncrono al controlador. |
| `LoadApply` | `Stale` e `Ignored` no llevan campos; `Replaced { has_more_older: bool }`, `Prepended { count: usize, has_more_older: bool }` y `Failed { retryable: bool }` llevan los detalles del resultado. |
| `DEFAULT_LOAD_LIMIT` | `500`: número predeterminado de barras solicitadas por página. |

## Tipos de indicadores

| Tipo | Campos y semántica |
|---|---|
| `IndicatorKind` | Enumeración de los 27 indicadores integrados; `IndicatorKind::ALL` los enumera en el orden de la tabla. |
| `IndicatorId` | `pub struct IndicatorId(pub u32)`, asignado por la vista o `IndicatorSet`. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. `default_for` construye los parámetros predeterminados; los constructores abreviados crean claves comunes; `validate()` comprueba el número, la finitud, los enteros, los rangos y las relaciones. |
| `IndicatorBinding` | `{ id: IndicatorId, pane: PaneId, key: IndicatorKey, y_axis_id: Option<YAxisId> }`, consumido al construir la vista. |
| `IndicatorSpec` | Identidad de instancia: `Builtin(IndicatorKey)` o `Custom(CustomIndicatorKey)`. |
| `CustomIndicatorKey` | `{ definition: IndicatorDefId, params: IndicatorParams }`, construido con `CustomIndicatorKey::new(def_id, params)`. |
| `IndicatorDefinition` | Trait para indicadores personalizados en tiempo de compilación: `id`, `name`, `parameters` y `build`. |
| `Indicator` | Trait para definiciones de cálculo: `outputs`, `warmup`, `create_state` y un `recompute_all` predeterminado. |
| `IndicatorState` | Trait de estado incremental: `step`, un `step_with_turnover` opcional y un `snapshot` de tamaño constante. |
| `IndicatorParamSpec` | `{ label: &'static str, default: f64, min: f64, max: f64, integer: bool }`; construya con `new`, `integer` o `decimal`. |
| `OutputSpec` | `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. |
| `OutputDraw` | `#[non_exhaustive]` `{ Line, Step, Histogram, Circle, Band { other: OutputId } }`; `Step` dibuja escalones y `Band` rellena entre su límite y el de `other` (`Line`/`Step`). |
| `OutputColor` | Semánticas de color de tema `{ Palette(u8), Volume, Sign, Midpoint, Rising }`. |
| `IndicatorCatalog` / `IndicatorCatalogBuilder` | Directorio de definiciones compartido de solo lectura (`register(Arc<dyn IndicatorDefinition>) -> Result<(), IndicatorDefinitionError>` en `&mut self`, `build()`, `get`, `len`, `is_empty`, `ids`, `catalog.build(&CustomIndicatorKey)`); se monta en la vista con `set_indicator_catalog`. |
| `IndicatorOutputStyle` | Sobrescritura de estilo por salida `{ color: Option<Color>, line_width: Option<f64> }` (`Default` todo `None`; `validate()` limita `line_width` a `0.5..=8.0`); gestionado con `set_indicator_output_style`, `clear_indicator_output_style`, `indicator_output_style`. |
| `IndicatorSnapshot` / `IndicatorSnapshotSpec` / `IndicatorOutputSnapshot` | Instantánea de solo captura `{ spec, pane, y_axis_id, outputs }` desde `view.indicator_snapshots()` / `IndicatorSet::snapshots()`; `spec` con tag serde `"type"` = `"builtin"` (`kind`, `params`) o `"custom"` (`definition`, `params`), salida `{ visible: bool (default true), style: Option<IndicatorOutputStyle> }` (el estilo se omite si es el predeterminado); auxiliares `to_indicator_spec()`, `builtin_key()`. |
| `OutputId` | `pub struct OutputId(pub usize)`, el índice de salida basado en cero. |

## Tipos de Overlay y marcadores

| Tipo | Campos y semántica |
|---|---|
| `Overlay` | `{ id: OverlayId, kind: OverlayKind, anchors: SmallVec<[DataPoint; 2]>, text: Option<String>, style: OverlayStyle, locked: bool, visible: bool }`. |
| `OverlayId` | `pub struct OverlayId(pub u32)`; los ids nuevos se asignan a partir de 1. |
| `OverlayKind` | 18 herramientas integradas: `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation`, `SimpleTag`. |
| `OverlayStyle` | `{ color: OverlayColor, line_width: f64, line_style: OverlayLineStyle, fill: bool, show_labels: bool }` (campo `color_index` eliminado; usar `OverlayColor::Palette(i)`). |
| `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }`; JSON snake_case `"solid"`/`"dashed"`/`"dotted"` (también lee alias `"Solid"`/`"Dashed"`/`"Dotted"`); `Dotted` usa `Dash { on: 1.5, off: 3.0 }`. |
| `OverlayColor` | `Palette(u8)` (índice `0..8`, `index >= 8` hace fallar `validate()` con `OverlayError::InvalidColorIndex`) o `Custom(Color)` (cualquier RGBA); serde `{"palette":3}` o `{"custom":{"r":1,"g":2,"b":3,"a":128}}`; `resolve(theme)`. |
| `parse_hex_color` / `format_hex_color` | `parse_hex_color(&str) -> Result<Color, HexColorError>` analiza `#RRGGBB`/`#RRGGBBAA` recortado o devuelve `HexColorError::InvalidFormat`; `format_hex_color(Color) -> String` devuelve `#RRGGBB` en mayúsculas sin alfa. |
| `OverlayFilter` / `OverlayRemoval` | Filtro `{ kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` (`Default` todo `None`, `matches(&Overlay)`); resultado `{ removed, skipped_locked, skipped_unknown }` de `remove_overlays` / `remove_overlays_matching` (ids vía `overlay_ids`). |
| `DataPoint` | `{ time_ms: f64, price: f64 }`: tiempo continuo en milisegundos UTC y precio bruto. |
| `SnapOptions` | `{ snap_ohlc, price_step, bar_center, crosshair, tolerance_px }` con una tolerancia predeterminada de 8 px lógicos. |
| `OverlayEnvelope` | `{ version: u32, overlays: Vec<Overlay> }`; `OVERLAY_FORMAT_VERSION` es `2` al escribir y `deserialize_overlays` acepta `1..=2` (`1` y `2`). |
| `OverlayClipboard` | `{ version: u32, overlays: Vec<Overlay> }`; `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`; `OverlayClipboard::new(overlays)` valida que no esté vacío, cada Overlay y que los ids sean únicos, conservando los ids originales en la carga útil. |
| `OverlayClipboardError` | Fallo de pegado/duplicación en GPUI: `InvalidClipboard`, `InvalidOffset`, `InsufficientBarSpacing`, `Overlay(OverlayError)` o `IdExhausted`; toda ruta de fallo tiene cero efectos secundarios. |
| `ClipboardEnvelopeError` | Error JSON de la fachada: `Json`, `UnsupportedVersion { found, expected }`, `Empty`, `InvalidOverlay { index, source }` o `DuplicateId { index, id }`; `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` exponen el sobre v1. |
| `PasteOffset` | `{ Auto, None, Data { time_ms, price } }` para `paste_overlays`; `Auto` asigna el centro del cuadro delimitador del portapapeles a la retícula o recurre a un desplazamiento temporal equivalente a diez barras, `None` conserva las anclas, `Data` añade un delta uniforme finito. |
| `validate_overlay_text` | `validate_overlay_text(kind, text) -> Result<(), OverlayError>`; regla textual compartida usada por `Overlay::validate` y las confirmaciones del modal del anfitrión (no vacío, sin caracteres de control/saltos de línea, como máximo `OVERLAY_TEXT_MAX_CHARS = 160` escalares Unicode; los tipos no textuales devuelven `UnexpectedText`). |
| `ChartMarker` | `{ id: MarkerId, pane: PaneId, anchor: MarkerAnchor, label: String, style: MarkerStyle, detail: Option<MarkerDetail> }`; datos de marcador de solo lectura propiedad del anfitrión. `ChartMarker::new` tiene como valor predeterminado `pane` en `PaneId(0)` (panel principal de precios), con constructores `with_pane`, `with_style` y `with_detail`; `validate_markers` no valida `pane` y el diseño omite los paneles ausentes del diseño efectivo. |
| `MarkerId` | `pub struct MarkerId(pub u64)`, asignado por el anfitrión y único dentro de una lista de marcadores. |
| `MarkerAnchor` | `Bar { time_ms: f64, side: MarkerSide }` o `Point { time_ms: f64, price: f64, side: MarkerSide }`. |
| `MarkerSide` | `{ Above, Below }`. |
| `MarkerStyle` | `{ color: OverlayColor, shape: MarkerShape }`; `Default` es `OverlayColor::Palette(0)` + `MarkerShape::Bubble`. `validate()` acepta índices de paleta `0..8` y cualquier `Custom` RGBA, asignando un índice de paleta fuera de rango a `MarkerError::InvalidColorIndex { color_index }`. El antiguo campo `color_index: u8` se elimina (0.8.0). |
| `MarkerShape` | `{ Bubble, Dot, Flag }` (`Clone, Copy, Debug, Default, PartialEq, Eq, Hash`; JSON snake_case `bubble`/`dot`/`flag`). `Bubble` es la etiqueta de cápsula predeterminada, `Dot` un punto de anclaje de 8×8 sin texto/línea guía/evitación, `Flag` una etiqueta compacta con relleno que participa en la evitación. |
| `MarkerDetail` | `{ title: Option<String>, summary: Option<String>, lines: Vec<String> }`; se requiere al menos un elemento de texto. |
| `MarkerError` | Fallo de validación: `DuplicateId`, `InvalidLabel`, `InvalidDetail`, `TextTooLong`, `InvalidColorIndex` o `NonFiniteAnchor`. |
| `MarkerBubbleLayout` | `{ id: MarkerId, pane: PaneId, shape: MarkerShape, anchor: Point, bubble_rect: Rect, leader_end: Point, color: OverlayColor }`; una forma colocada en el diseño final. `bubble_rect` es también el rectángulo de impacto (el cuadro delimitador del punto para Dot); `leader_end` es igual al ancla para Dot. |
| `MarkerCardLayout` | `{ marker_id: MarkerId, kind: MarkerCardKind, rect: Rect, lines: Vec<String>, color: OverlayColor }`; `MarkerCardKind` es `{ Hover, Active }`. |
| `MarkerFrameLayout` | `{ bubbles: Vec<MarkerBubbleLayout>, card: Option<MarkerCardLayout>, stats: MarkerLayoutStats }`; `bubbles` contiene todas las formas colocadas ordenadas por el orden de paneles efectivo y después por el orden de la lista del anfitrión. |
| `MarkerLayoutStats` | Estadísticas de diseño por fotograma: `total`, `placed`, `skipped`, `bubbles`, `dots`, `flags`, `skipped_unknown_pane`, `skipped_missing_bar`, `skipped_non_finite_anchor`, `skipped_outside_plot`, `skipped_too_wide`, `skipped_no_slot` y `max_stack_depth` (mayor número de formas de etiqueta colocadas en un `(pane, side)`, 0 si no hay ninguna). Invariantes: `total == placed + skipped`, `skipped == sum(skipped_*)`, `placed == bubbles + dots + flags`. |
| `layout_marker_frame_panes` | Entrada de diseño multipanel: `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active) -> MarkerFrameLayout`. `layout_marker_frame` / `layout_marker_bubbles` siguen siendo envoltorios de un solo panel para `PaneId(0)`; `layout_marker_card` conserva su firma. |
| `MarkerEnvelope` / `MarkerEnvelopeError` | `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }` con `new` y `validate`; `MARKER_FORMAT_VERSION = 1`. Variantes de error: `Json(serde_json::Error)`, `UnsupportedVersion { found, expected }`, `InvalidMarker { index, source }` y `DuplicateId { index, id }` (índices basados en cero). Funciones de la fachada `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` y `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`. JSON estricto: solo versión 1 (`0`/`2+` no admitidas), campos desconocidos rechazados en todas partes y una sola pasada de validación (primero la versión, luego la validación de cada marcador por índice seguida de la comprobación de id duplicado contra entradas anteriores), sin salida parcial. |

## Tipos de diseño y escala

| Tipo | Campos y semántica |
|---|---|
| `Viewport` | `{ right: f64, bar_width: f64, right_padding_ratio: f64 }`. `right` es el índice continuo en el borde derecho del área de trazado. |
| `PaneId` | `pub struct PaneId(pub u32)`, basado en cero. Los diseños iniciales asignan identificadores en orden; un panel creado en tiempo de ejecución toma el identificador máximo actual más uno (comprobado para desbordamiento), y eliminar un panel no renumera los demás. |
| `PaneInsert` | `{ After(PaneId), End }`; posición donde se inserta un nuevo panel de indicador en tiempo de ejecución: después del panel indicado o al final del diseño completo. |
| `PaneKind` | `{ Main, Volume, Indicator(IndicatorId) }`. |
| `ChartLayout` | `{ panes: Vec<Pane>, x_axis_height: f64, y_axis_width: f64, gap: f64 }`; `analysis_default()` y `single_main()` construyen los diseños estándar. |
| `Pane` | `{ id: PaneId, kind: PaneKind, height_ratio: f64, y_axes: Vec<YAxis>, indicators: Vec<IndicatorId> }`. |
| `YAxis` | `{ id: YAxisId, side: YAxisSide, inside: bool, mode: PriceScaleMode, reverse: bool, range: AxisRange }`. |
| `YAxisId` | `pub struct YAxisId(pub u32)`; `YAxisId::PRIMARY` es `YAxisId(0)`. |
| `YAxisSide` | `{ Left, Right }`. |
| `AxisRange` | `{ Auto, Fixed { min: f64, max: f64 } }`. |
| `AxisLayoutOptions` | `{ x_axis_height: f64, y_axis_width: f64, gap: f64 }` en px lógicos. |
| `PriceScaleMode` | `{ Linear, Log, Percent }`. |
| `PriceScale` | `{ mode: PriceScaleMode, min: f64, max: f64, top_pad_ratio: f64, bottom_pad_ratio: f64, reference_price: Option<f64>, reverse: bool }`. |
| `ChartSceneInput` | Entrada pública de composición de escena; incluye `time_zone: &ChartTimeZone` (obligatoria desde 0.9.0), `selected_overlays: &[OverlayId]` (selección múltiple en orden de dibujo) y `marquee: Option<Rect>` (rectángulo de selección activo). Actualiza los literales de struct externos; estos campos son referencias prestadas. |

## Tipos de tema, visualización y formato

| Tipo | Campos y semántica |
|---|---|
| `Theme` | Doce tokens: `bg`, `grid`, `axis_line`, `axis_text`, `up`, `down`, `volume_up`, `volume_down`, `crosshair`, `tooltip_bg`, `tooltip_text` y `series_palette: [Color; 8]`. |
| `ThemeOverrides` | Los mismos doce tokens como campos `Option`; los tokens no establecidos siguen el tema base. |
| `Color` | `{ r: u8, g: u8, b: u8, a: u8 }` en sRGB con alfa directo (no premultiplicado). |
| `DisplayOptions` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, group_thousands: bool, trim_trailing_zeros: bool, show_timezone_suffix: bool }` (`Clone, Copy, Debug, PartialEq`; en 0.9.0 se eliminaron el campo `timezone` y el método `format_tooltip_time`). `volume_precision` es `None` por defecto y conserva dos decimales de volumen. `with_symbol_meta(Option<&SymbolMeta>)` es el único punto de fusión: los valores del símbolo tienen prioridad sobre los globales. |
| `TimeZoneOffset` | Desplazamiento UTC fijo en minutos (`-840..=840`, positivo al este) con `UTC`, `new(minutes) -> Option<Self>` y `label()` que devuelve etiquetas con estilo `UTC` / `UTC+8` / `UTC+5:30`; lo usan los valores fijos de `ChartTimeZone`. |
| `ChartTimeZone` | Zona horaria a nivel de gráfico: `Fixed(TimeZoneOffset)` o `Resolver(Arc<dyn TimeZoneResolver>)`; `Clone` pero no `Copy`, `Default` = `Fixed(TimeZoneOffset::UTC)`. `fixed(offset)`, `resolver(Arc<dyn TimeZoneResolver>)`, `offset_at(utc_ms) -> TimeZoneOffset`, `label_at(utc_ms) -> String`, `format_tooltip_time(ts_ms, show_suffix) -> String`, `fixed_offset() -> Option<TimeZoneOffset>` e `identifier() -> Option<&str>`; la igualdad compara los desplazamientos fijos por valor y los resolutores por `Arc::ptr_eq`. El `iana(identifier) -> Result<Self, IanaTimeZoneError>`, condicionado por la feature, requiere `iana-timezone`. |
| `TimeZoneResolver` | Trait del host (`Send + Sync + 'static`): `offset_at(&self, utc_ms: i64) -> TimeZoneOffset` es obligatorio, `label_at(&self, utc_ms: i64) -> String` (la etiqueta del desplazamiento) e `identifier(&self) -> Option<&str>` (`None`) tienen implementación predeterminada. Se llama una vez por marca de tiempo mostrada; debe ser determinista y no leer la zona horaria del sistema ni la hora actual. |
| `IanaTimeZone` / `IanaTimeZoneError` | Solo con la feature `iana-timezone`: `IanaTimeZone::new(identifier) -> Result<Self, IanaTimeZoneError>` resuelve reglas IANA desde la tzdb incluida en `jiff 0.2.46`; `UnknownIdentifier(String)` cubre nombres vacíos y desconocidos; `identifier()` devuelve el nombre guardado; las etiquetas son desplazamientos numéricos como `UTC-5`; las marcas de tiempo fuera del rango de jiff recurren a UTC. |
| `Locale` | `{ ZhCn, EnUs }`; `Locale::ALL` enumera ambos y `ZhCn` es el predeterminado. |
| `AxisTickFormatters` | Callbacks opcionales de etiquetas de ticks de precio y tiempo, construidos con `new`, `with_price` y `with_time`. |
| `PriceLabelContext` | `{ pane: PaneId, axis_id: YAxisId, mode: PriceScaleMode, value: f64 }`; `value` es siempre el precio bruto. |
| `TimeLabelContext` | `{ period: Period, index: usize, timestamp_ms: i64, timezone: TimeZoneOffset }`; `timezone` es el desplazamiento local resuelto en el `timestamp_ms` de este tick según la zona horaria del gráfico. |
| `TooltipFormatter` | Callback opcional de líneas del tooltip OHLC, construido con `new` y `with_lines`. |
| `TooltipContext` | `{ pane: PaneId, index: usize, period: Period, bar: Bar, previous_close: Option<f64>, change_percent: Option<f64> }`. |
| `MAX_TOOLTIP_LINES` | `32`: número máximo de líneas personalizadas del tooltip. |
| `BigNumberStyle` | `{ International, Chinese }` (`Clone, Copy, Debug, PartialEq, Eq`) para `format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String`: sufijos `K`/`M`/`B`/`T` o `万`/`亿`/`万亿`, promoción de visualización redondeada, `decimals` limitado a `MAX_PRICE_PRECISION` (12). |

## Tipos de eventos

| Tipo | Campos y semántica |
|---|---|
| `ChartEvent` | Dieciséis variantes: `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged { selected_overlay, selected_overlays }`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`, `PanesChanged`, `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `CustomHotkey`, `OverlayTextEditRequested { overlay, current_text }` y `OverlayTextEditClosed { overlay, committed }`. |
| `ChartLinkGroup` | Handle de vinculación de vistas de GPUI (`klinegp_gpui::ChartLinkGroup`, reexportado por `klinegp`): `#[derive(Clone)]`, tabla de pertenencia compartida `Rc<RefCell<...>>` (no es `Send`/`Sync`; solo hilo principal de GPUI), `new()` y `member_count()` (miembros débiles vivos; purga perezosamente las vistas liberadas). Los miembros son solo `WeakEntity<KLineChartView>`. Las vistas se unen con `link_group()` / `set_link_group(Option<ChartLinkGroup>, cx) -> bool`; el mismo grupo devuelve `false`, la unión no sincroniza de inmediato, el cambio da de baja el grupo antiguo y `None` sale. Solo vincula la ventana de tiempo visible y la retícula del panel principal; no está en `ChartEvent`, no se serializa ni está en `workspace_store`; la TUI no lo admite. |
| `HotkeyAction` (acciones de marcador) | 0.8.0 añade `PreviousMarker` y `NextMarker` al enum `#[non_exhaustive]`; las vinculaciones predeterminadas sin modificar son `[` (anterior) y `]` (siguiente), forman parte de `HotkeyBindings::default_bindings()` y se consultan mediante `default_action_for` mientras `builtin_enabled` está activado. La navegación cubre los marcadores colocados con detalle de todos los paneles, ordenados por tiempo de ancla y después por orden del anfitrión, con ajuste circular. |
| `RestoreOptions` / `RestoreStrategy` | `RestoreOptions { strategy }`; `RestoreStrategy` es `{ Strict, SkipUnknown }` (predeterminado `Strict`). `SkipUnknown` omite solo definiciones de indicadores personalizados no registradas y registra `SkippedIndicator { index, id, definition, reason }` en `RestoreReport`. |
| `WorkspaceEnvelope` | `{ version: u32, overlays: WorkspaceOverlays, indicators: Vec<WorkspaceIndicator>, panes: Vec<WorkspacePane>, chart_style: ChartStyle, display: DisplayOptions, time_zone: WorkspaceTimeZone, theme_overrides: ThemeOverrides }`; `WORKSPACE_FORMAT_VERSION = 2`, versión de Overlays anidada `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`. `WorkspacePane` contiene `{ pane, kind, height_ratio, y_axes }`. |
| `WorkspaceTimeZone` | `{ Fixed(TimeZoneOffset), Iana(String) }`. El wire v2 es `{"kind":"fixed","offset_minutes":480}` o `{"kind":"iana","identifier":"Asia/Shanghai"}`; los documentos v1 (`display.timezone_minutes`) se asignan a `Fixed` al leer y siempre se escriben como v2; los resolutores personalizados no se pueden serializar. |
| `WorkspaceError` | Variantes de fallo estricto de códec/restauración, incluidas `Json`, `UnsupportedVersion`, `UnsupportedOverlayVersion`, `UnsupportedTimeZone { reason }` (captura de un resolutor personalizado, lectura IANA sin feature, identificadores vacíos o desconocidos), `InvalidDisplay { field, reason }` (por ejemplo `timezone_minutes` en v1 o `time_zone.offset_minutes` en v2), `InvalidOverlay`, `DuplicateOverlayId`, `DuplicateIndicatorId`, `DuplicatePaneId`, `UnknownPane`, `UnknownIndicatorInPane`, `UnknownIndicator` y errores de parámetro/rango; cualquier fallo deja la vista sin cambios. |
| `CustomHotkeyBinding` / `HotkeyBindingError` | `{ pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }`; `new` rechaza id vacío (`EmptyId`) o `> 128` bytes (`IdTooLong`). Se vincula con `HotkeyBindings::with_custom_binding` (distinto del `with_binding` integrado); emite `ChartEvent::CustomHotkey { id: SmolStr }`. |
| `ViewportActionKind` | `{ Zoom, Scroll }`: tipo de una `ViewportAction`. |
| `ChartEventListener` | Tabla de callbacks clonable con `new`, `with_handler`, `add_handler`, `remove_handler`, `clear_handlers`, `handler_count`, `has_handler` y `dispatch`. |
| `ChartEventSubscriptionId` | Id de suscripción monótono asignado por un `ChartEventListener`; nunca se reutiliza tras eliminarse. |

## Límites

- Esta página es una referencia rápida de campos y semántica, no una referencia completa de la API. Las firmas detalladas, los límites de traits y cada cadena de métodos están en docs.rs.
- Algunos tipos exponen métodos auxiliares adicionales omitidos aquí de forma intencionada; consulte las guías para el comportamiento y docs.rs para las firmas.
- Las reexportaciones entre crates se definen en `klinegp/src/lib.rs`; la fachada promueve los módulos de core y los tipos de GPUI no ambiguos a la raíz del crate, mientras que los módulos de GPUI permanecen bajo `gpui_adapter`.
- Los campos documentados aquí describen la versión actual; consulta el CHANGELOG para ver las adiciones de versiones posteriores.

## Relacionado

- [Referencia de la API de View](api-view.md) — métodos agrupados en `KLineChartView`.
- [Configuración y diseño](api-config.md) — campos de `ChartConfig` y diseños predeterminados.
- [Integración de datos](data-integration.md) — uso práctico de `Series`, `DataLoader` y `Tick`.
- [Indicadores](indicators.md) — catálogo de indicadores integrados y reglas de parámetros.
- [Dibujo y Overlays](overlays.md) — herramientas de Overlay, estilos y persistencia de `overlay_store`.
- [Marcadores de eventos](markers.md) — validación, diseño e interacción de marcadores.
- [Eventos](events.md) — cargas útiles de `ChartEvent` y orden de despacho.
- [Primeros pasos](getting-started.md) — instalar los crates y ejecutar los ejemplos.
