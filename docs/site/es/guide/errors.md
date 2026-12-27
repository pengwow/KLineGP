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
| `IndicatorRegistry::register`; `IndicatorRegistry::build` y la creación o actualización de indicadores personalizados de la vista (`create_registered_indicator`, `set_registered_indicator_params`) | `IndicatorDefinitionError`; `IndicatorBuildError` |
| `KLineChartView::export_svg` | `SvgExportError` |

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

### Overlays y persistencia

- `OverlayError::{WrongAnchorCount { kind, expected, got }, NonFiniteAnchor { index, field }, InvalidColorIndex { color_index }, InvalidLineWidth { line_width }, DuplicateId { index, id }, TooManyAnchors { kind, maximum, got }, InvalidText { kind }, TextTooLong { kind, maximum, length }, UnexpectedText { kind }, IdExhausted}`. `InvalidLineWidth` rechaza los valores fuera de `0.5..=8.0`, e `InvalidColorIndex` rechaza los índices de 8 o más.
- `OverlayEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidOverlay { index, source }, DuplicateId { index, id }}`, y `OVERLAY_FORMAT_VERSION = 1`. `InvalidOverlay` transporta el `index` basado en cero y el `OverlayError` del núcleo como `source`; las versiones desconocidas se informan en lugar de actualizarse silenciosamente.

### Marcadores

- `MarkerError::{DuplicateId { id }, InvalidLabel, InvalidDetail, TextTooLong { field, max_chars }, InvalidColorIndex { color_index }, NonFiniteAnchor { field }}`; `validate_markers` también comprueba la unicidad de los ids en toda la lista.
- Límites de texto de los marcadores: `label` como máximo 32 caracteres, `title` de detalle como máximo 64, `summary` como máximo 120, como máximo 8 líneas de detalle con 160 caracteres cada una, y `color_index` menor que 8. El texto no se recorta; el texto compuesto solo por espacios y los caracteres de control se rechazan.

### Carga, escalas y SVG

- `LoadError { message, retryable }`; el mismo par aparece en `LoadStatus::Error { message, retryable }`. `retry_load` solo reintenta cuando `retryable` es verdadero, y un reintento se rechaza si no hay cargador.
- `ScaleError::{NonFinite, InvalidRange, InvalidPadding, NonPositiveLogRange, InvalidPercentReference}`; `ScaleWarning::{NonPositiveForLog { observed_min }, PercentReferenceFallback}`. Los avisos se devuelven junto con la escala degradada, no como error.
- `SvgExportError::{InvalidWidth, InvalidHeight, InvalidScale, NotRendered}`; `NotRendered` solo lo produce el punto de entrada de la vista cuando todavía no existe una caché de escena pintada.

## Reglas de degradación y respaldo

- **Formateadores:** una devolución de llamada de etiqueta de eje que devuelva texto vacío, solo con espacios o con caracteres de control vuelve a la etiqueta integrada. Un `TooltipFormatter` que devuelve una lista vacía oculta el tooltip; si alguna línea conservada está vacía o contiene caracteres de control, todo el resultado vuelve a las siete filas integradas; se conservan como máximo las primeras `MAX_TOOLTIP_LINES = 32` líneas.
- **Marcadores:** un anclaje Bar que no se impacta exactamente, un anclaje Point fuera del área de trazado, un globo más ancho que el área de trazado o un lado sin espacio de evitación hacen que ese marcador se omita solo para el fotograma actual; la lista del anfitrión no cambia. Los ids de hover o fijados obsoletos se limpian automáticamente.
- **Carga:** un desajuste de generación descarta toda la respuesta como `LoadApply::Stale`; una respuesta duplicada o falsificada sin una solicitud en curso coincidente es `LoadApply::Ignored` sin efectos secundarios; `Failed { retryable }` determina si `retry_load` puede reintentar.
- **Ejes:** un `AxisRange::Fixed` inválido vuelve a `Auto`; un límite inferior Log no positivo o una escala Percent sin referencia positiva se degrada a Linear con un `ScaleWarning`. `add_y_axis` devuelve `false` para un id duplicado o un panel desconocido; `create_indicator_on_axis` normaliza un id de eje desconocido al eje principal; `convert_*_on_axis` devuelve `None` para un eje desconocido sin respaldo.
- **Persistencia:** `overlay_store` rechaza versiones desconocidas, Overlays inválidos, ids duplicados y JSON mal formado. `replace_overlays` y `replace_markers` validan primero toda la lista, por lo que un fallo deja el estado anterior intacto.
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
