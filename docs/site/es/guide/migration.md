---
title: Versiones y compatibilidad
description: Política de versiones y guía de actualización del anfitrión que cubre los cambios de 0.9.0, 0.8.0, 0.7.0, 0.4.0, 0.3.0 y 0.2.0, notas de compatibilidad y pasos de migración.
---

# Versiones y compatibilidad

KLineGP sigue el versionado semántico. La versión actual es `0.9.0`; la primera versión pública fue `0.1.0` (2026-12-22). Como la versión sigue por debajo de 1.0, una versión menor puede incluir cambios disruptivos de API. Esta página explica la política de versiones y los cambios a nivel de código fuente introducidos por las versiones menores recientes.

Los pines de instalación de la versión actual están en [Primeros pasos](getting-started.md) y se mantienen alineados con el manifiesto Cargo del workspace. Las secciones siguientes se conservan como notas de versión permanentes para que los anfitriones puedan actualizar desde la versión menor anterior o desde versiones más antiguas.

## Política de versiones

- Las versiones siguen `SemVer`. Antes de `1.0.0`, las versiones menores pueden incluir cambios disruptivos de API, y las versiones de parche se reservan para correcciones.
- La versión actual es `0.9.0`; la primera versión pública es `0.1.0` (publicada el 2026-12-22).
- La versión `0.2.0` (2026-12-25) añadió la capa de marcadores de eventos de solo lectura; sus cambios se documentan abajo para los anfitriones que actualizan desde versiones anteriores.
- El historial de versiones y las notas por versión están en el [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) del repositorio.
- Las firmas de API de la versión publicada se publican en [docs.rs/klinegp](https://docs.rs/klinegp) y [docs.rs/klinegp-core](https://docs.rs/klinegp-core).
- Las versiones de los crates siguen SemVer de forma independiente de la versión del formato JSON de `overlay_store`; una versión de formato sin cambios significa que los Overlays guardados no necesitan migración.
- GPUI está fijado de forma exacta; al actualizar KLineGP, usa el pin de GPUI correspondiente indicado en Primeros pasos en lugar de mezclar versiones de GPUI.

Cada sección de versión a continuación es un registro permanente agrupado por la versión que introdujo un cambio. Las notas de actualización publicadas no se reescriben cuando salen versiones nuevas.

Cuando omitas una o más versiones menores durante una actualización, lee cada sección intermedia en orden para no perderte ningún paso de migración de dependencias, enums o structs.

## Añadido en 0.10.0

0.10.0 añade el crate opcional `klinegp-agg` para la agregación de ticks de negociación en barras OHLCV multiperiodo. Es un crate independiente publicado junto a los existentes; los crates existentes no tienen cambios disruptivos y conservan sus API públicas y su comportamiento, por lo que actualizar desde `0.9.0` no requiere cambios en el código fuente. Para agregar ticks, añade `klinegp-agg = "0.9.0"` y lee [Agregación de ticks](aggregation.md); los pines de instalación de la versión actual están en [Primeros pasos](getting-started.md). La versión del espacio de trabajo pasa de `0.9.0` a `0.10.0` mediante el flujo de publicación, no con ediciones manuales.

## Cambios incompatibles y novedades en 0.9.0

0.9.0 es la versión de hora de mercado: las zonas horarias pasan de `DisplayOptions` a una `ChartTimeZone` a nivel de gráfico, resuelta por cada marca de tiempo, con soporte opcional de IANA/DST. Como versión menor anterior a 1.0, incluye cambios de código fuente y de formato de cable; actualizar desde `0.8.0` requiere estas modificaciones:

1. **`DisplayOptions` ya no contiene la zona horaria:** se eliminan el campo `timezone: TimeZoneOffset` y el método `format_tooltip_time(ts_ms)`. `DisplayOptions` sigue siendo `Copy`; `show_timezone_suffix` permanece. Actualiza los literales de estructura completos y define la zona horaria a nivel de gráfico (`ChartConfig.time_zone`, `view.set_time_zone`, `TuiApp::set_time_zone` o `ChartSceneInput.time_zone`). Formatea las horas del tooltip con `ChartTimeZone::format_tooltip_time(ts_ms, options.show_timezone_suffix)`.
2. **Nuevo contrato de zona horaria:** `ChartTimeZone` (`Fixed(TimeZoneOffset)` o `Resolver(Arc<dyn TimeZoneResolver>)`; `Clone` pero no `Copy`; por defecto `Fixed(UTC)`; `fixed`, `resolver`, `offset_at`, `label_at`, `format_tooltip_time`, `fixed_offset`, `identifier`; `iana` activado por feature) y `TimeZoneResolver` (`offset_at`, `label_at` e `identifier` predeterminados) se exportan desde `klinegp-core` y la fachada `klinegp`. `TimeZoneOffset`, `format_time_label_in_zone`, `format_tooltip_time_in_zone` y `time_ticks` conservan su firma y la salida con desplazamiento fijo. Las marcas de los ejes, las burbujas del cursor, las horas del tooltip, los sufijos y `TimeLabelContext.timezone` se resuelven por marca de tiempo; `TimeLabelContext.timezone` ahora significa el desplazamiento resuelto en esa marca.
3. **Se elimina `time_ticks_with_options`:** usa `time_ticks_with_zone(series, viewport, plot, min_spacing_px, &options, &time_zone)`. El parámetro `options` se mantiene por compatibilidad de llamadas; la zona horaria solo proviene de `ChartTimeZone`.
4. **Entradas de escena y constructores:** `ChartSceneInput` añade el campo prestado obligatorio `time_zone: &ChartTimeZone`. `build_pane_crosshair_with_options_and_tooltip_formatter_and_style` y `build_crosshair_with_options_and_tooltip_formatter` añaden un parámetro `time_zone: &ChartTimeZone` justo después de `options`. Las variantes simples conservan su firma y formatean en UTC fijo. Actualiza los literales de estructura externos y las llamadas.
5. **API de host GPUI y TUI:** `ChartConfig` añade `time_zone: ChartTimeZone` (por defecto `Fixed(UTC)`; `ChartConfig` sigue siendo `Clone`). `KLineChartView::time_zone()` y `set_time_zone(zone, cx) -> bool`; un cambio invalida la caché de escena, incrementa `ui_revision` y notifica, mientras que un valor igual devuelve `false` (los desplazamientos fijos se comparan por valor, los resolutores por `Arc::ptr_eq`). `set_display_options` ya no toca las zonas horarias. `TuiApp::time_zone()` / `set_time_zone(zone) -> bool` hacen lo mismo y reconstruyen la escena en el siguiente fotograma. Ninguno de los dos motores añade un selector interactivo de zona horaria.
6. **Feature opcional `iana-timezone`:** desactivada por defecto en `klinegp-core`, `klinegp-gpui`, `klinegp-tui` y `klinegp`; añade `IanaTimeZone`, `IanaTimeZoneError`, `ChartTimeZone::iana(&str) -> Result<_, IanaTimeZoneError>` y reenvía la feature a los demás crates, respaldada por `jiff 0.2.46` con tzdb integrada. Las compilaciones predeterminadas mantienen su conjunto de dependencias. `klinegp` reenvía la feature a core y gpui para que el espacio de trabajo pueda leer y escribir IANA.
7. **Formato de espacio de trabajo v2:** `WORKSPACE_FORMAT_VERSION` es `2`; `WorkspaceEnvelope` añade `time_zone: WorkspaceTimeZone` y `display` elimina `timezone_minutes` (conservando `show_timezone_suffix`). `capture_workspace(&view)` ahora devuelve `Result<WorkspaceEnvelope, WorkspaceError>`; los resolutores personalizados devuelven `WorkspaceError::UnsupportedTimeZone`. El formato de cable v2 usa `"time_zone":{"kind":"fixed","offset_minutes":480}` o `{"kind":"iana","identifier":"Asia/Shanghai"}`. Los documentos v1 se siguen leyendo (`display.timezone_minutes` se asigna a una zona fija, se conserva `show_timezone_suffix`) y se reescriben como v2. Leer o aplicar un espacio de trabajo IANA requiere la feature `iana-timezone`; un identificador vacío o desconocido, un desplazamiento inválido y un `kind` desconocido fallan explícitamente, y `apply_workspace` deja la vista sin cambios ante un fallo. `WorkspaceError` añade `UnsupportedTimeZone { reason }`; los desplazamientos inválidos usan `InvalidDisplay` con el campo `timezone_minutes` (v1) o `time_zone.offset_minutes` (v2).
8. **Sin cambios:** `ChartEvent` sigue teniendo 16 variantes, los formatos `overlay_store` y `marker_store` no cambian, `TimeZoneOffset` y la salida del formato con desplazamiento fijo tampoco, y no se añade interfaz de zona horaria ni opción de CLI. `Bar.ts` sigue en milisegundos UTC; las zonas horarias solo cambian el texto mostrado y `TimeLabelContext.timezone`.

Ejemplos de migración:

```rust
use klinegp_core::{ChartTimeZone, DisplayOptions, TimeZoneOffset, time_ticks_with_zone};

// 0.8: the fixed offset lived in DisplayOptions.
let old_display = DisplayOptions {
    timezone: TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC),
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let old_tooltip = old_display.format_tooltip_time(bar.ts);

// 0.9: the zone is chart-level; DisplayOptions stays Copy without a zone.
let zone = ChartTimeZone::fixed(TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC));
let display = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let ticks = time_ticks_with_zone(&series, &viewport, plot, 80.0, &display, &zone);
let tooltip = zone.format_tooltip_time(bar.ts, display.show_timezone_suffix);

// GPUI: set ChartConfig.time_zone at construction or call view.set_time_zone(zone, cx).
// TUI: app.set_time_zone(zone); workspace: capture_workspace(&view)? now returns a Result.
```

## Cambios incompatibles y novedades en 0.8.0

0.8.0 es la versión de los marcadores de eventos multipanel y la vinculación de gráficos. Al ser una versión menor anterior a 1.0, contiene cambios a nivel de código fuente; actualizar desde `0.7.1` requiere estas actualizaciones:

1. **`ChartMarker` gana un panel:** `ChartMarker` ahora tiene `pub pane: PaneId` después de `id`. `ChartMarker::new` establece `PaneId(0)` (el panel principal de precios) y `with_pane(pane)` lo cambia. Añade `pane: PaneId(0)` a los literales de estructura completos (o construye con `ChartMarker::new(...).with_pane(...)`), e incluye el campo en la desestructuración exhaustiva o usa `..`. `MarkerError` no valida `pane`; el diseño omite los paneles que no están en el diseño efectivo.
2. **`MarkerStyle` cambia sus campos:** `{ color: OverlayColor, shape: MarkerShape }` sustituye a `{ color_index: u8 }`. `MarkerStyle::default()` es `OverlayColor::Palette(0)` más `MarkerShape::Bubble`, así que el antiguo `MarkerStyle { color_index: n }` pasa a ser `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }` (o `MarkerStyle::default()` donde se pretenda la paleta 0 y Bubble). Los índices de paleta fuera de rango siguen devolviendo `MarkerError::InvalidColorIndex { color_index }`, y `OverlayColor::Custom(Color)` ahora se acepta. `MarkerShape::{Bubble, Dot, Flag}` se serializa como snake_case `bubble`/`dot`/`flag`.
3. **Las estructuras de diseño cambian:** `MarkerBubbleLayout` sustituye `color_index` por `color: OverlayColor` y añade `pane: PaneId` y `shape: MarkerShape`; `MarkerCardLayout.color_index` pasa a `color: OverlayColor`; `MarkerFrameLayout` añade `stats: MarkerLayoutStats` (un nuevo tipo público exportado desde `klinegp-core` y `klinegp`). Actualiza los literales de estructura externos y la desestructuración (incluidos los mocks de diseño). Nueva entrada multipanel `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)`; `layout_marker_frame`/`layout_marker_bubbles` siguen siendo envoltorios de un solo panel para `PaneId(0)`, y `layout_marker_card` conserva su firma.
4. **`HotkeyAction` añade acciones de marcador:** `PreviousMarker` y `NextMarker` son variantes nuevas. El enum es `#[non_exhaustive]`, por lo que los `match` externos necesitan brazos nuevos o el brazo comodín. Las vinculaciones predeterminadas `[`/`]` sin modificar forman parte de `HotkeyBindings::default_bindings()` y de `default_action_for`, condicionadas por `builtin_enabled` igual que los demás valores predeterminados; un `with_binding` explícito las sobrescribe. La navegación emite solo el `MarkerInteractionChanged` existente y no consume la tecla cuando no hay destino.
5. **Nueva fachada `marker_store`:** `klinegp::marker_store` (funciones y tipos reexportados en la raíz del crate) añade `MARKER_FORMAT_VERSION = 1`, `MarkerEnvelope`, `MarkerEnvelopeError`, `serialize_markers` y `deserialize_markers`. El formato v1 es nuevo y no tiene versión anterior que leer; `overlay_store` v1/v2 y `workspace_store` v1 no cambian y los marcadores no se añaden a las instantáneas del espacio de trabajo.
6. **Nueva API GPUI `ChartLinkGroup`:** `ChartLinkGroup` (definido en `klinegp-gpui`, reexportado por `klinegp`), `KLineChartView::link_group()` y `set_link_group(Option<ChartLinkGroup>, cx) -> bool`. Es opcional por vista, lo crea el anfitrión y se conserva mediante handles clonados, guarda solo miembros débiles y sincroniza solo la ventana de tiempo del panel principal y la retícula. La TUI no lo admite.
7. **Estabilidad de eventos y formatos:** `ChartEvent` sigue teniendo 16 variantes —no se añade ninguna variante para la navegación de marcadores ni la vinculación. `MarkersChanged` transporta los nuevos campos de `ChartMarker`; `ChartConfig` no cambia; no se añaden dependencias en tiempo de ejecución.

Ejemplos de migración: `let style = MarkerStyle { color: OverlayColor::Palette(3), shape: MarkerShape::Bubble };` sustituye a `let style = MarkerStyle { color_index: 3 };`; un literal de marcador pasa a `ChartMarker { id, pane: PaneId(0), anchor, label, style, detail }` o, preferiblemente, `ChartMarker::new(id, anchor, label)?.with_pane(PaneId(0)).with_style(style)`; `view.replace_markers(markers, cx)` no cambia. Acceder a `bubble.color_index` pasa a ser `bubble.color`, y `bubble.shape` / `bubble.pane` están disponibles como nuevos campos para inspección.

## Cambios incompatibles y novedades en 0.7.0

0.7.0 es la versión del espacio de trabajo creativo. Actualizar desde `0.6.0` introduce estos cambios y adiciones a nivel de código fuente:

1. **Carga útil y variantes de `ChartEvent`:** `SelectionChanged` ahora lleva `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` (la selección completa en orden de dibujo). Se añadieron tres variantes: `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `OverlayTextEditRequested { overlay, current_text }` y `OverlayTextEditClosed { overlay, committed }` (16 variantes en total). Actualiza la desestructuración exhaustiva de `SelectionChanged` y conserva ramas `_` de respaldo para el enum `#[non_exhaustive]`.
2. **Campos de `ChartSceneInput`:** añade `selected_overlays: &[OverlayId]` y `marquee: Option<Rect>` prestados; actualiza los literales de estructura externos.
3. **Campo de `ChartConfig`:** añade `history_capacity: usize` (predeterminado `DEFAULT_HISTORY_CAPACITY = 100`; `0` desactiva el registro del historial). Actualiza los literales de estructura completos o usa `..Default::default()` / `..ChartConfig::single_pane()`.
4. **`HotkeyAction` y valores predeterminados:** añade `CopySelectedOverlays`, `CutSelectedOverlays`, `PasteOverlays`, `DuplicateSelectedOverlays`, `SelectAllOverlays` y `DeleteSelectedOverlays`; los `match` exhaustivos externos necesitan brazos nuevos. Delete/Backspace predeterminados ahora activan `DeleteSelectedOverlays` (todos los Overlays seleccionados y desbloqueados, una entrada de historial) en lugar del antiguo `DeleteSelectedOverlay` (solo el principal). La variante heredada sigue disponible para las vinculaciones del anfitrión, pero no tiene vinculación predeterminada. Los valores predeterminados de edición con primario de plataforma+C/X/V/D/A se resuelven como una capa implícita (no devuelta por `bindings()`), después de `with_binding` explícitos y las vinculaciones personalizadas y antes de la navegación integrada; `default_action_for` las consulta, y `HotkeyBindings::with_builtin_enabled(false)` las desactiva (aplique las vinculaciones mediante `set_hotkeys` o `ChartConfig.hotkeys`).
5. **Persistencia del espacio de trabajo:** el nuevo `klinegp::workspace_store` (`WORKSPACE_FORMAT_VERSION = 1`, documento de Overlays anidado v2) añade `WorkspaceEnvelope`, `WorkspaceOverlays`, `WorkspacePane`, `WorkspaceIndicator`, `RestoreOptions`, `RestoreStrategy::{Strict, SkipUnknown}`, `RestoreReport`, `SkippedIndicator`, `WorkspaceError`, `capture_workspace`, `serialize_workspace`, `deserialize_workspace` y `apply_workspace`. Captura Overlays, indicadores, paneles/ejes Y, estilo de gráfico, opciones de visualización y sustituciones de tema; no persiste datos, viewport, selección, idioma, atajos ni la estructura de ventanas. `overlay_store` sigue siendo la versión de formato 2, así que el JSON de Overlays existente no necesita migración.
6. **Portapapeles y duplicación de Overlays:** añade `OverlayClipboard` (`OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`), `OverlayClipboardError`, `PasteOffset::{Auto, None, Data}`, la fachada `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` con `ClipboardEnvelopeError`, y los métodos de View `copy_selected_overlays`, `cut_selected_overlays`, `paste_overlays`, `duplicate_selected_overlays`.
7. **Edición de texto (respaldo con modal del anfitrión):** el spike de IME de 0.7.0 no completó la verificación real de IME para CJK, así que la puerta de IME no pasó y no se incluye ningún editor en línea dentro del lienzo ni editor solo ASCII. Añade `validate_overlay_text`, `editing_overlay_text`, `begin_overlay_text_edit`, `commit_overlay_text_edit`, `cancel_overlay_text_edit` y los eventos `OverlayTextEditRequested`/`OverlayTextEditClosed`. Los anfitriones editan el texto en su propio control de entrada modal (incluido IME) y llaman a commit/cancel; las reglas del texto no cambian (no vacío, una sola línea, sin caracteres de control y como máximo 160 escalares Unicode).
8. **API aditivas de selección e historial:** `selected_overlays`, `select_overlays`, `toggle_overlay_selection`, `clear_overlay_selection`, `select_all_overlays`, `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected`, `delete_selected_overlays`, `history_depth`, `can_undo`, `can_redo`, `undo`, `redo`, `clear_edit_history`, `begin_edit_transaction`, `commit_edit_transaction` y `cancel_edit_transaction`. Un clic con el primario de plataforma alterna la selección; Mayús+arrastrar sobre el trazado vacío inicia la selección por recuadro; arrastrar un objeto seleccionado y desbloqueado mueve todo el grupo.

## Cambios incompatibles y novedades en 0.4.0

La versión 0.4.0 se publicó el 2026-12-29; al actualizar de `0.3.0` a `0.4.0` hay estos cambios de código fuente y serialización:

1. **Campo de color de `OverlayStyle`:** `color_index: u8` se sustituye por `color: OverlayColor` (`OverlayColor::Palette(i)` para `0..8` u `OverlayColor::Custom(color)` para RGBA arbitrario; el antiguo `color_index: 0` equivale a `OverlayColor::Palette(0)`). El `color_index` JSON antiguo todavía se deserializa mapeándolo a `Palette`.
2. **`OverlayLineStyle`:** pasa a ser `#[non_exhaustive]` y añade `Dotted`, así que los `match` externos necesitan rama `_`. El JSON escribe snake_case `"solid"`/`"dashed"` (y `"dotted"`) en vez de `"Solid"`/`"Dashed"`; la lectura acepta ambas formas mediante alias.
3. **Versión de `overlay_store`:** `OVERLAY_FORMAT_VERSION` y el `"version"` escrito pasan a `2` (los estilos escriben `"color"` y `line_style` en snake_case). `deserialize_overlays` sigue leyendo `1` y `2` (`1..=2`), y la próxima vez que `serialize_overlays` guarde convertirá v1 en v2.
4. **Variantes de `OutputDraw`:** este enum que ya era `#[non_exhaustive]` gana `Step` y `Band { other: OutputId }`; las ramas `_` existentes siguen funcionando.
5. **`ChartEvent::CustomHotkey`:** se añade tras `PaneDividerDragged` en `ChartEvent`, que ya era `#[non_exhaustive]` (13 variantes en total). Mantenga las ramas `_` fuera del crate. Como se explica en [Eventos](events.md), `CustomHotkey` se despacha por separado y no entra en el lote de instantáneas de los 12 eventos de estado.
6. **Estructura de diseño del panel:** `OverlayStyleEditorLayout` añade `hex_input_rect` (literales/desestructuraciones completas: añadir campo o `..`) y altura fija `132`→`166` (zona mínima `332×148`→`332×182`). `controls` pasa de 17 a 18 con índices desplazados: estilos `8..11`, anchuras `11..14`, relleno/etiquetas/restablecer/cerrar `14..18`. Prefiera `layout.control(...)` a índices fijos.
7. **Enum de acciones del panel:** `OverlayStyleEditorAction` no es `#[non_exhaustive]` y añade `SetCustomColor(Color)`; los `match` exhaustivos externos necesitan un brazo nuevo o `_`. `SetLineWidth` ahora acepta cualquier valor finito `0.5..=8.0` (preajustes siguen siendo `1.5`/`3.0`/`6.0`).

```rust
use klinegp_core::{Color, OverlayColor, OverlayLineStyle, OverlayStyle};

let style = OverlayStyle {
    color: OverlayColor::Palette(3), // or OverlayColor::Custom(Color { r: 51, g: 102, b: 204, a: 255 })
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
let name = match style.line_style {
    OverlayLineStyle::Solid => "solid",
    OverlayLineStyle::Dashed => "dashed",
    OverlayLineStyle::Dotted => "dotted",
    _ => "other", // required outside crate: OverlayLineStyle is now #[non_exhaustive]
};
let _ = name;
```

Novedades de `0.4.0` (véase [Indicadores personalizados](custom-indicators.md), [Dibujo y Overlays](overlays.md), [Interacción](interaction.md) y [Ejes y formato](axes-and-formatting.md)):
- Indicadores personalizados: `IndicatorCatalog` compartido de solo lectura, salidas `Step`/`Band`, sobrescrituras `IndicatorOutputStyle` por salida y captura `IndicatorSnapshot` con `view.indicator_snapshots()` (solo captura; restauración por lotes y persistencia `workspace_store` aplazadas a la 0.5).
- Overlays y atajos: RVBA `OverlayColor::Custom`, líneas `Dotted`, entrada hex (`parse_hex_color`, `set_selected_overlay_hex_color`), consulta y borrado por lotes (`OverlayFilter`, `overlay_ids`, `remove_overlays`, `remove_overlays_matching`), atajos personalizados (`CustomHotkeyBinding`, `with_custom_binding` emitiendo `ChartEvent::CustomHotkey`) y `format_big_number` con `BigNumberStyle`.

## Cambios disruptivos y adiciones en 0.3.0

0.3.0 se publicó el 2026-12-28; actualizar desde 0.2.0 introduce los siguientes cambios a nivel de código fuente.

- `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` y `Period` ahora son `#[non_exhaustive]`. Las coincidencias exhaustivas en código descendente deben añadir una rama comodín (`_`).
- `Period` añade `Second1`, `Second5`, `Second15`, `Second30`, `Year1` y `Custom(PeriodSpec)`, junto con los nuevos tipos públicos `PeriodSpec { unit: PeriodUnit, span: u32 }` y `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`. Los valores JSON de período existentes como `"Min1"` siguen siendo legibles; los períodos personalizados usan la forma etiquetada externa `{"Custom":{"unit":"Minute","span":2}}`. Como `Custom(PeriodSpec)` transporta datos, `Period` ya no es un enum sin campos: las conversiones enteras como `period as u8` dejan de compilar. Sustitúyelas por un `match` explícito (como el mapeo `tag` de abajo), `label()` o serde.
- `DisplayOptions` añade `volume_precision: Option<u8>` entre `price_precision` y `group_thousands`. Cualquier literal de estructura completo debe añadir el campo o usar `..Default::default()`. Lo mismo se aplica a los patrones de desestructuración exhaustivos: añade el campo o usa `..`.
- `SymbolMeta` se exporta desde el crate core y la fachada, y la vista añade `set_symbol_meta(meta, cx)` y `symbol_meta()`. `set_symbol_meta` limita ambos campos de precisión a `0..=12`; un valor normalizado igual devuelve `false` sin invalidar la caché de escena, incrementar `ui_revision` ni notificar. Un cambio invalida la caché, incrementa `ui_revision` y notifica. `set_data` y un `switch_symbol` exitoso borran los metadatos, `switch_period` los conserva y un cambio de símbolo fallido por falta de cargador los deja intactos. `SymbolMeta::display_name` solo afecta al resumen de accesibilidad. `DisplayOptions::with_symbol_meta` es el único punto de fusión: la precisión del símbolo tiene prioridad y las opciones globales sirven de respaldo.
- `ChartConfig` añade dos campos `bool` al final: `zoom_enabled` y `scroll_enabled`, ambos con valor predeterminado `true`. Los literales de estructura completos deben añadir ambos campos o usar `..Default::default()` (u otra base como `ChartConfig::single_pane()`); los patrones de desestructuración exhaustivos deben añadirlos o usar `..`. Ambos pueden alternarse en tiempo de ejecución mediante los getters y setters de la vista sin repintar. `PaneInsert` y los nuevos métodos de panel, Overlay y ventana de visualización son API aditivas; la versión JSON de `overlay_store` no cambia.
- `ChartEvent` (ya `#[non_exhaustive]`) añade cuatro variantes después de `RealtimeStatusChanged`: `PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`, `ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`, `CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }` y `PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`, junto con el nuevo tipo público `ViewportActionKind { Zoom, Scroll }`. Las coincidencias existentes con una rama comodín siguen compilando, y los siete tipos de evento existentes más `RealtimeStatusChanged` conservan su semántica y orden relativo. `set_pane_height_ratio` ahora emite `PanesChanged` con éxito. Las llamadas programáticas `zoom_at_*` y `scroll_*` (incluida `scroll_to_real_time`) ahora emiten `ViewportAction` después de `VisibleRangeChanged` cuando el viewport cambia realmente; `set_viewport` sigue emitiendo solo `VisibleRangeChanged`. Sin cambios en Cargo, versión ni `overlay_store`.

Ejemplo de migración:

```rust
match event {
    ChartEvent::VisibleRangeChanged { .. } => {}
    _ => {}
}

let display = DisplayOptions {
    volume_precision: None,
    ..Default::default()
};
let effective = display.with_symbol_meta(Some(&SymbolMeta {
    price_precision: Some(4),
    ..Default::default()
}));
let period = Period::Custom(PeriodSpec {
    unit: PeriodUnit::Minute,
    span: 2,
});
let label = period.label();
let tag = match period {
    Period::Min1 => 0,
    Period::Day1 => 6,
    _ => 255,
};
let config = ChartConfig {
    zoom_enabled: false,
    scroll_enabled: false,
    ..ChartConfig::single_pane()
};
```

## Cambios disruptivos en 0.2.0

La versión `0.2.0` añade la capa de marcadores de eventos de solo lectura, lo que introduce dos cambios disruptivos a nivel de código fuente para el código descendente que hace coincidir de forma exhaustiva:

- `ChartEvent` gana dos variantes nuevas, `MarkersChanged` y `MarkerInteractionChanged`. Un `match` exhaustivo descendente sobre `ChartEvent` debe añadir ramas para ambas variantes o una rama comodín.
- `Layer` gana una variante nueva `Marker`. Un `match` exhaustivo descendente sobre `Layer` debe añadir una rama `Layer::Marker`. Los globos de marcador se dibujan en `Layer::Marker`, mientras que las líneas guía permanecen en `Layer::Overlay` y las tarjetas de detalle en `Layer::Tooltip`.
- El orden de despacho de eventos se extiende, no se reordena: los cinco tipos de evento originales conservan su orden relativo, y los dos eventos de marcadores se añaden después de `OverlayToolChanged`, primero `MarkersChanged` y luego `MarkerInteractionChanged`. La instantánea de eventos solo guarda la revisión de marcadores y los ids de interacción de marcadores.

## Añadido en 0.2.0

- Tipos y ayudantes de marcadores de solo lectura exportados tanto desde `klinegp-core` como desde la fachada `klinegp`: `ChartMarker`, `MarkerId`, `MarkerAnchor` (`Bar` y `Point`), `MarkerSide` (`Above` y `Below`), `MarkerStyle` (índice de paleta del tema 0..8), `MarkerDetail` y `MarkerError`, además de `validate_markers` y los ayudantes de diseño y prueba de impacto para globos, tarjetas y fotogramas.
- Nuevas API de marcadores de la vista:

| Método de la vista | Comportamiento |
|---|---|
| `markers` | Devuelve los marcadores actuales en el orden del anfitrión; vacío hasta que el anfitrión envía una lista. |
| `replace_markers` | Valida y reemplaza de forma transaccional la lista completa de marcadores; una lista idéntica no hace nada. |
| `clear_markers` | Borra los marcadores junto con el estado de paso del puntero y de detalle fijado. |
| `hovered_marker` | Id del marcador que muestra actualmente un resumen al pasar el puntero, si existe. |
| `active_marker` | Id del marcador cuya tarjeta de detalle está fijada, si existe. |
| `dismiss_marker_detail` | Cierra solo la tarjeta de detalle fijada sin cambiar la lista de marcadores. |

- El banco de trabajo de gráfico único de `preview-web` muestra marcadores de ejemplo sintéticos propiedad del anfitrión, etiquetados como «Example markers · not strategy signals» / «示例标记，非策略信号». La vista matricial y la vista previa de escritorio no cambian.
- `0.2.0` también añade elementos públicos del eje de precio para viewports estrechos, incluidos `COMPACT_PRICE_AXIS_BREAKPOINT`, `COMPACT_PRICE_AXIS_WIDTH`, `PriceAxisStyle` y ayudantes de construcción de escena con el sufijo `_with_style`. La lista completa está en el CHANGELOG y en docs.rs.

## Pasos de actualización

1. Actualiza las versiones de dependencia. Usa `klinegp = "0.9.0"` y fija `gpui = "=0.3.0"`; un anfitrión que solo necesite el núcleo de cálculo puede depender únicamente de `klinegp-core = "0.9.0"`.
2. Para la actualización a 0.9.0, elimina `timezone` de los literales `DisplayOptions` y sustituye las llamadas `DisplayOptions::format_tooltip_time` por `ChartTimeZone::format_tooltip_time`, añade `time_zone` a `ChartSceneInput` y a los dos constructores completos de retícula, reemplaza `time_ticks_with_options` por `time_ticks_with_zone`, maneja el `Result` de `capture_workspace` y mueve la zona horaria a `ChartConfig.time_zone` / `set_time_zone`. El JSON v1 del espacio de trabajo se sigue leyendo y se reescribe como v2; activa `iana-timezone` solo si necesitas zonas IANA.
3. Para la actualización a 0.8.0, añade `pane` a los literales de estructura de `ChartMarker`, reescribe los valores de `MarkerStyle` como `{ color, shape }` (en el código de ejemplo `MarkerStyle { color_index: n }` pasa a `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }`), actualiza los literales y la desestructuración de `MarkerBubbleLayout`/`MarkerCardLayout`/`MarkerFrameLayout`, y cubre `PreviousMarker`/`NextMarker` en los `match` exhaustivos de `HotkeyAction` (el enum es `#[non_exhaustive]`). `marker_store` y `ChartLinkGroup` son opcionales de adoptar.
4. Añade ramas comodín (`_`) a las coincidencias exhaustivas en código descendente sobre los enums `#[non_exhaustive]`: `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` y `Period`.
5. Sustituye las conversiones enteras sobre `Period` como `period as u8` por un `match` explícito, `label()` o serde. Los períodos personalizados usan `PeriodSpec` (`unit: PeriodUnit, span`) y la forma JSON etiquetada externa `{"Custom": ...}`, mientras que valores existentes como `"Min1"` siguen siendo legibles.
6. Actualiza los literales de estructura completos y la desestructuración exhaustiva: añade `volume_precision` en `DisplayOptions`, `zoom_enabled`, `scroll_enabled` y `history_capacity` en `ChartConfig` y `selected_overlays`/`marquee` en `ChartSceneInput`, o usa `..Default::default()` (o una base como `ChartConfig::single_pane()`) y `..` en los patrones donde corresponda. Para la actualización a 0.7.0, actualiza también la desestructuración de `SelectionChanged` y los `match` exhaustivos de `HotkeyAction`/`ChartEvent`. El nuevo `SymbolMeta` y los métodos de la vista son opcionales de adoptar.
7. Revisa el cambio de comportamiento de Delete/Backspace en 0.7.0: el borrado masivo predeterminado sustituye al borrado solo del principal. Si un anfitrión necesita el antiguo comportamiento de un solo objetivo, vincula `HotkeyAction::DeleteSelectedOverlay` explícitamente o llama a `delete_selected_overlay`; la acción heredada no tiene vinculación predeterminada.
8. Si actualizas desde una versión anterior a `0.2.0` (como `0.1.0`), aplica también la sección `0.2.0` de arriba: maneja `Layer::Marker` en coincidencias explícitas de `Layer` y cubre `MarkersChanged` y `MarkerInteractionChanged` en `ChartEvent` (ramas explícitas o rama comodín). Consulta [Marcadores de eventos](markers.md) para `replace_markers` y el modelo de marcadores de solo lectura.
9. Los anfitriones que no llaman a las nuevas API no necesitan cambios de comportamiento; el JSON v1 de `overlay_store` se sigue leyendo y se actualiza a v2 en el siguiente guardado. Consulta el CHANGELOG y docs.rs para la lista completa de adiciones, incluidas las nuevas variantes de `ChartEvent` y las API de paneles, Overlays y viewport.

Para manejar explícitamente los eventos de marcadores de 0.2.0 y al mismo tiempo tolerar variantes adicionales de `ChartEvent`, conserva una rama comodín como esta:

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Compatibilidad y plataforma

- Conjunto de herramientas: Rust 1.101.0 con edition 2024. GPUI está fijado a `gpui = "=0.3.0"`.
- Verificación del entorno de publicación: las comprobaciones de lanzamiento y la publicación se ejecutan en Linux x86_64 (`ubuntu-latest`); la CI ejecuta compilaciones del workspace junto con pruebas headless de `klinegp-core` y GPUI en Linux x86_64 y Windows x86_64; la verificación de ventanas reales y las líneas base de presupuesto de rendimiento siguen limitadas a macOS arm64.
- Licencia: Apache-2.0.
- Persistencia: el JSON v1 de `overlay_store` se sigue leyendo y se actualiza a v2 en el siguiente guardado; la versión 0.4 escribe el formato `2`. `workspace_store` escribe la versión de formato `2` y sigue leyendo v1 (`display.timezone_minutes` se asigna a una zona fija); `marker_store` es un nuevo formato v1 separado para los marcadores de eventos y no forma parte de las instantáneas del espacio de trabajo.

## Antes de 0.1.0

No existía una API pública anterior, por lo que no hay compromiso de migración para versiones anteriores a `0.1.0`.

## Relacionado

- [Primeros pasos](getting-started.md) — instalar la versión actual y coincidir con el conjunto de herramientas fijado.
- [Capacidades](capabilities.md) — la superficie completa de funcionalidades y los límites conocidos.
- [Marcadores de eventos](markers.md) — modelo de datos, validación, interacción y límites de los marcadores.
- [Eventos](events.md) — cargas útiles de `ChartEvent`, orden de despacho y suscripciones.
