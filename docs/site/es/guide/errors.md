---
title: Errores y validación
description: Enumeraciones de errores públicas, puntos de entrada de validación, indicadores de reintento y reglas de respaldo cuando las devoluciones de llamada o los datos del anfitrión son inválidos.
---

# Errores y validación

Esta página es una referencia rápida de los tipos de error públicos y los puntos de entrada de validación. KLineGP expresa los fallos mediante valores de retorno `Result`, `bool` y `Option`; no hay una devolución de llamada global de errores ni un sistema de registro a nivel de biblioteca. El anfitrión registra o muestra el error y reintenta cuando el error está marcado como reintentable. Para las definiciones completas de tipos y su documentación, consulte [docs.rs/klinegp](https://docs.rs/klinegp) y [docs.rs/klinegp-core](https://docs.rs/klinegp-core).

## Puntos de entrada de validación

| Punto de entrada | Tipo de error |
|---|---|
| `Bar::validate()` y `Tick::validate()` | `BarError`, `TickError` |
| `Series::{from_closed, from_closed_with_turnover, append_closed, prepend_closed, apply_tick}` | `SeriesError` |
| `IndicatorKey::validate()` | `IndicatorParamError` |
| `Overlay::validate()` y `validate_overlays(&[Overlay])` | `OverlayError` |
| `ChartMarker::validate()` y `validate_markers(&[ChartMarker])` | `MarkerError` |
| `OverlayEnvelope::validate()`, `serialize_overlays`, `deserialize_overlays` | `OverlayEnvelopeError` |
| `PriceScale::validate()` | `ScaleError` |
| `IndicatorRegistry::register`, `IndicatorCatalogBuilder::register`, `IndicatorRegistry::build` y creación o actualización de indicadores personalizados en View (`create_registered_indicator`, `set_registered_indicator_params`) | `IndicatorDefinitionError`; `IndicatorBuildError` |
| `KLineChartView::export_svg` | `SvgExportError` |
| `parse_hex_color(&str)`, `KLineChartView::set_selected_overlay_hex_color(hex, cx)` | `HexColorError` |
| `CustomHotkeyBinding::new(id, key, modifiers)` | `HotkeyBindingError` |

## Tipos de error por dominio

### Barras, ticks y series

| Tipo de error | Variantes |
|---|---|
| `BarError` | `NonFinite { field }`, `InvalidOhlc { open, high, low, close }`, `NegativeVolume { volume }` |
| `TickError` | `NonFinitePrice`, `NonFiniteVolume`, `NegativeVolumeDelta` |
| `SeriesError` | `Bar`, `NonIncreasingTimestamp { previous, got }`, `PrependNotOlder { existing_ts, got_ts }`, `InvalidTick`, `TurnoverLength { expected, got }`, `InvalidTurnover { index }` |

`BarError::NonFinite { field }` nombra el campo infractor (`open`, `high`, `low`, `close` o `volume`). `InvalidOhlc` informa los cuatro precios cuando `high < max(open, close)` o `low > min(open, close)`. `SeriesError` envuelve `Bar` e `InvalidTick` de forma transparente e informa los desajustes de marca de tiempo y facturación con los valores infractores.

### Indicadores

| Tipo de error | Variantes |
|---|---|
| `IndicatorParamError` | `WrongCount { expected, got }`, `NonFinite`, `NotInteger { index }`, `OutOfRange { index }`, `InvalidRelation(&'static str)` |
| `IndicatorDefinitionError` | `Invalid(String)`, `Duplicate(IndicatorDefId)` |
| `IndicatorBuildError` | `UnknownDefinition(IndicatorDefId)`, `Invalid(String)` |

Las restricciones de relación que transporta `InvalidRelation` incluyen MACD `fast < slow`, SMA `weight <= period`, AO `short < long` y un factor inicial de SAR que no supera el factor máximo. Llame a `IndicatorParamError::localized_message(locale)` para obtener un mensaje localizado adecuado para mostrar en el diálogo de parámetros.

La validación de `Band` se ejecuta tanto al registrar (`IndicatorRegistry` / `IndicatorCatalogBuilder`) como al construir en tiempo de ejecución: un `other` fuera de rango, autorreferencia (`other` igual al propio `OutputId` de la banda) o un destino cuyo `draw` no sea `Line` ni `Step` falla con `IndicatorDefinitionError::Invalid` al registrar y `IndicatorBuildError::Invalid` al construir. `IndicatorOutputStyle::validate()` devuelve `bool`: `line_width` debe ser `None` o un valor finito en `0.5..=8.0`.

### Overlays y persistencia

- `OverlayError::{WrongAnchorCount { kind, expected, got }, NonFiniteAnchor { index, field }, InvalidColorIndex { color_index }, InvalidLineWidth { line_width }, DuplicateId { index, id }, TooManyAnchors { kind, maximum, got }, InvalidText { kind }, TextTooLong { kind, maximum, length }, UnexpectedText { kind }, IdExhausted}`. `InvalidLineWidth` rechaza valores fuera de `0.5..=8.0`. `InvalidColorIndex` lo devuelve `OverlayColor::validate()` para `OverlayColor::Palette` con índice >= 8 (el campo del error sigue llamándose `color_index`); `OverlayColor::Custom` nunca falla la validación de color.
- `OverlayEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidOverlay { index, source }, DuplicateId { index, id }}`, con `OVERLAY_FORMAT_VERSION = 2`. La lectura acepta `1..=2` (`1` y `2`); `0` o `> 2` produce `UnsupportedVersion { found, expected: 2 }`. Los Overlays semánticamente inválidos (anclas erróneas, índice de paleta >= 8, ancho fuera de `0.5..=8.0`) devuelven `InvalidOverlay { index, source }` con el `OverlayError` del núcleo como `source`, no un error de análisis JSON.
- `HexColorError` es un enum de error de `thiserror` con una sola variante, `HexColorError::InvalidFormat`. `parse_hex_color` la devuelve para cualquier entrada que no sea hex ASCII `#RRGGBB` o `#RRGGBBAA` recortado. `set_selected_overlay_hex_color` la propaga como `Err` sin modificar el estado.
- `HotkeyBindingError` implementa `std::error::Error` mediante `thiserror`: `CustomHotkeyBinding::new` devuelve `HotkeyBindingError::EmptyId` si `id.trim()` está vacío y `HotkeyBindingError::IdTooLong` si `id.len() > 128` bytes (exactamente 128 bytes es válido). `with_custom_binding` recibe un `CustomHotkeyBinding` ya construido.

### Marcadores

- `MarkerError::{DuplicateId { id }, InvalidLabel, InvalidDetail, TextTooLong { field, max_chars }, InvalidColorIndex { color_index }, NonFiniteAnchor { field }}`; `validate_markers` también comprueba la unicidad de los ids en toda la lista.
- Límites de texto de los marcadores: `label` como máximo 32 caracteres, `title` de detalle como máximo 64, `summary` como máximo 120, como máximo 8 líneas de detalle con 160 caracteres cada una, y un índice de paleta menor que 8 en `MarkerStyle.color` (los colores RGBA personalizados no están restringidos). El texto no se recorta; el texto compuesto solo por espacios y los caracteres de control se rechazan. `MarkerError` no valida `ChartMarker.pane`.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`, con `MARKER_FORMAT_VERSION = 1`. Solo se acepta la versión 1; los campos desconocidos se rechazan en todos los niveles (sobre, marcador, estilo, detalle y dentro de las cargas de `MarkerAnchor`), igual que las etiquetas de enum desconocidas y los campos faltantes. La validación es de una sola pasada tras comprobar la versión: cada marcador se valida en su índice y después se comprueba si su id ya se vio antes; los fallos no devuelven ninguna lista ni JSON parciales.

### Carga, escalas y SVG

- `LoadError { message, retryable }`; el mismo par aparece en `LoadStatus::Error { message, retryable }`. `retry_load` solo reintenta cuando `retryable` es verdadero, y un reintento se rechaza si no hay cargador.
- `ScaleError::{NonFinite, InvalidRange, InvalidPadding, NonPositiveLogRange, InvalidPercentReference}`; `ScaleWarning::{NonPositiveForLog { observed_min }, PercentReferenceFallback}`. Los avisos se devuelven junto con la escala degradada, no como error.
- `SvgExportError::{InvalidWidth, InvalidHeight, InvalidScale, NotRendered}`; `NotRendered` solo lo produce el punto de entrada de la vista cuando todavía no existe una caché de escena pintada.

## Reglas de degradación y respaldo

- **Formateadores:** una devolución de llamada de etiqueta de eje que devuelva texto vacío, solo con espacios o con caracteres de control vuelve a la etiqueta integrada. Un `TooltipFormatter` que devuelve una lista vacía oculta el tooltip; si alguna línea conservada está vacía o contiene caracteres de control, todo el resultado vuelve a las siete filas integradas; se conservan como máximo las primeras `MAX_TOOLTIP_LINES = 32` líneas.
- **Marcadores:** un panel ausente del diseño efectivo o sin escala de precio primaria (`skipped_unknown_pane`), un anclaje Bar que no se impacta exactamente (`skipped_missing_bar`), una proyección no finita (`skipped_non_finite_anchor`), un anclaje Point fuera del área de trazado (`skipped_outside_plot`), una forma de etiqueta más ancha que el área de trazado (`skipped_too_wide`) o un lado sin espacio de evitación (`skipped_no_slot`) hacen que ese marcador se omita solo para el fotograma actual; la lista del anfitrión no cambia y `MarkerLayoutStats` cuenta cada categoría. Los ids de hover o fijados obsoletos se limpian automáticamente.
- **Carga:** un desajuste de generación descarta toda la respuesta como `LoadApply::Stale`; una respuesta duplicada o falsificada sin una solicitud en curso coincidente es `LoadApply::Ignored` sin efectos secundarios; `Failed { retryable }` determina si `retry_load` puede reintentar.
- **Ejes:** un `AxisRange::Fixed` inválido vuelve a `Auto`; un límite inferior Log no positivo o una escala Percent sin referencia positiva se degrada a Linear con un `ScaleWarning`. `add_y_axis` devuelve `false` para un id duplicado o un panel desconocido; `create_indicator_on_axis` normaliza un id de eje desconocido al eje principal; `convert_*_on_axis` devuelve `None` para un eje desconocido sin respaldo.
- **Persistencia:** `overlay_store` acepta versiones `1..=2` y rechaza versiones fuera de `1..=2`, Overlays inválidos, ids duplicados y JSON mal formado. `marker_store` acepta solo la versión `1` y rechaza campos desconocidos, marcadores inválidos, ids duplicados y JSON mal formado. `replace_overlays` y `replace_markers` validan primero la lista completa, por lo que un fallo deja intacto el estado anterior.
- **Puntos de entrada sin `Result`:** `set_overlay_style`, `set_overlay_text` y setters similares devuelven `bool` y dejan el estado sin cambios en caso de fallo; `create_indicator` devuelve `None` para una clave inválida o un panel desconocido.

## Guía de manejo del anfitrión

- Compruebe `retryable` antes de ofrecer un reintento; un `LoadError` no reintentable debe mostrarse como un error permanente.
- Use `IndicatorParamError::localized_message(locale)` para mostrar los errores de parámetros en el diálogo de parámetros del indicador.
- En `UnsupportedVersion`, no sobrescriba silenciosamente el archivo antiguo del usuario; informe la versión encontrada y la esperada.
- Registre el contexto del error (`index`, `id`, `field`, `kind`) para poder identificar el elemento infractor.
- Trate los errores de datos del anfitrión como fallos de validación de entrada: rechace el lote antes de confirmarlo. No dependa del registro de la biblioteca ni de ganchos de pánico.

## Límites

- Esta página solo enumera los tipos de error públicos y las convenciones de validación o respaldo; no reemplaza la documentación de la API en docs.rs.
- Algunas API en tiempo de ejecución devuelven `bool` u `Option` en lugar de un error tipado.
- `LoadError` solo transporta `message` y `retryable`.
- La biblioteca no proporciona una enumeración de códigos de error ni un sistema de registro centralizado.

## Relacionado

- [Tipos de datos base](api-types.md) — `Bar`, `Tick`, `Series`, `Overlay`, `ChartMarker` y los tipos de sobre.
- [Referencia de la API de View](api-view.md) — tipos de retorno de los métodos en tiempo de ejecución.
- [Integración de datos](data-integration.md) — carga, tickets de generación y resultados de `LoadApply`.
- [Marcadores de eventos](markers.md) — límites de texto y validación de marcadores.
- [Dibujo y Overlays](overlays.md) — validación de Overlays y persistencia de `overlay_store`.
