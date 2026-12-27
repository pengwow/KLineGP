---
title: Marcadores de eventos
description: Marcadores de eventos de solo lectura propiedad del anfitrión — modelo de datos ChartMarker, validación, diseño, interacción y límites.
---

# Marcadores de eventos

La capa de marcadores de eventos dibuja anotaciones opcionales de solo lectura que el anfitrión posee y proporciona. Los marcadores son datos de visualización dibujados en el panel de precio principal. Están completamente separados de `Overlay`, de la barra de herramientas de dibujo y de `overlay_store`, y no llevan semántica integrada de compra, venta, orden ni estrategia.

## Posicionamiento

- El anfitrión posee los datos de marcadores y pasa una lista completa a la vista. No se muestra nada hasta que el anfitrión llama a `replace_markers`.
- Los marcadores son datos de visualización puros y nunca entran en la lista de `Overlay`, las herramientas de dibujo ni `overlay_store`.
- Los marcadores se dibujan solo en el panel de precio principal. Los paneles de indicadores, los paneles de volumen y los demás paneles no renderizan marcadores.
- La vista nunca asigna ids de marcador, reescribe la lista, la ordena ni la persiste; el anfitrión asigna los ids y conserva su propio orden.

## Modelo de datos

`ChartMarker` es la unidad de datos. Sus campos son:

| Campo | Tipo | Significado |
|---|---|---|
| `id` | `MarkerId` | Identificador estable asignado por el anfitrión (`MarkerId(pub u64)`); debe ser único dentro de la lista. |
| `anchor` | `MarkerAnchor` | Dónde se adhiere el globo: el punto alto o bajo de una barra, o un punto exacto de tiempo y precio. |
| `label` | `String` | Texto corto mostrado dentro del globo. |
| `style` | `MarkerStyle` | Selección de color de la paleta del tema. |
| `detail` | `Option<MarkerDetail>` | Texto estructurado opcional para la vista previa al pasar el puntero y el detalle fijado; los marcadores sin detalle no son interactivos. |

`MarkerAnchor` elige uno de dos modos de adhesión:

| Variante | Campos | Significado |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | Se adhiere al máximo o al mínimo de la barra cuyo timestamp es exactamente `time_ms`. Si ninguna barra de la `Series` actual tiene ese timestamp exacto, el marcador se omite solo para ese fotograma. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | Se adhiere a un punto exacto de tiempo continuo y precio usando la escala de precio principal. |

Tipos de apoyo:

- `MarkerSide::{Above, Below}` coloca el globo por encima o por debajo del ancla; un ancla `Bar` usa el máximo de la barra para `Above` y su mínimo para `Below`.
- `MarkerStyle { color_index: u8 }` indexa la `series_palette` de 8 colores del tema y debe estar en `0..8`; el valor predeterminado es 0.
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` contiene el texto de la tarjeta. Un `title` ausente recurre al `label` del marcador; un `summary` ausente usa la primera entrada de `lines`; debe haber al menos un elemento de texto.

`ChartMarker::new(id, anchor, label)` construye y valida un marcador con el estilo predeterminado y sin detalle. `with_style` y `with_detail` adjuntan estilo y detalle; `validate()` comprueba cada campo.

## Límites de validación

| Regla | Límite |
|---|---|
| Id de marcador | Único dentro de la lista; los ids duplicados fallan con `MarkerError::DuplicateId`. |
| Etiqueta del globo | Texto de una sola línea, no vacío y sin caracteres de control, como máximo 32 caracteres. |
| Título del detalle | Como máximo 64 caracteres. |
| Resumen del detalle | Como máximo 120 caracteres. |
| Líneas del detalle | Como máximo 8 entradas, cada una como máximo 160 caracteres. |
| Índice de color | `color_index < 8`; en caso contrario, `MarkerError::InvalidColorIndex`. |
| Números del ancla | `time_ms` y `price` deben ser finitos; en caso contrario, `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` valida cada marcador y rechaza los ids duplicados, devolviendo el primer error. Los errores pueden identificar campos mediante `MarkerTextField::{Label, Title, Summary, DetailLine}` y `MarkerAnchorField::{TimeMs, Price}`.

| Variante de `MarkerError` | Significado |
|---|---|
| `DuplicateId { id }` | El mismo `MarkerId` aparece más de una vez en la lista. |
| `InvalidLabel` | La etiqueta está vacía, solo tiene espacios, ocupa varias líneas o contiene caracteres de control. |
| `InvalidDetail` | El detalle no contiene texto, tiene una línea en blanco o con caracteres de control, o tiene demasiadas líneas. |
| `TextTooLong { field, max_chars }` | Un campo de texto supera su límite de caracteres. |
| `InvalidColorIndex { color_index }` | El índice de paleta es 8 o mayor. |
| `NonFiniteAnchor { field }` | Una coordenada del ancla no es finita. |

## Envío y validación

| Método de la vista | Comportamiento |
|---|---|
| `replace_markers(markers, cx)` | Valida primero la lista completa con `validate_markers` y devuelve `Result<(), MarkerError>`. Ante un fallo, los marcadores antiguos, el estado de interacción, la caché y los eventos quedan sin cambios. Una lista idéntica no hace nada. En caso de éxito, la revisión de marcadores aumenta; los ids con foco o fijados sobreviven solo si el id aún existe y aún tiene un `MarkerDetail`, y un marcador fijado existente borra el marcador con foco. |
| `clear_markers(cx)` | Borra todos los marcadores junto con el estado de foco y fijado; devuelve `false` cuando la lista ya está vacía. |
| `markers()` | Devuelve los marcadores actuales en el orden del anfitrión; vacío hasta que se llama a `replace_markers`. |
| `hovered_marker()` | Id del marcador que muestra actualmente un resumen al pasar el puntero, o `None`. |
| `active_marker()` | Id del marcador cuya tarjeta de detalle está fijada, o `None`. |
| `dismiss_marker_detail(cx)` | Cierra solo la tarjeta de detalle fijada; devuelve `false` cuando no hay ningún marcador fijado. No modifica la lista de marcadores ni establece un marcador con foco. |

- La validación es transaccional: la vista calcula y valida toda la lista antes de tocar ningún estado, por lo que un solo marcador inválido rechaza todo el envío.
- La vista conserva el orden del anfitrión y nunca reasigna ni reordena los ids.
- Un envío correcto invalida la caché de la escena, solicita un repintado y emite los eventos de marcadores apropiados.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerSide, MarkerStyle};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_style(MarkerStyle { color_index: 3 })
.with_detail(MarkerDetail {
    title: Some("Q4 earnings".to_owned()),
    summary: Some("Revenue beat guidance".to_owned()),
    lines: vec![
        "Revenue +12% year over year".to_owned(),
        "Guidance raised".to_owned(),
    ],
});

view.replace_markers(vec![marker], cx).expect("valid markers");
```

## Diseño y evitación de colisiones

- Las métricas de los globos son fijas: fuente de 12px, altura de 22px, relleno izquierdo y derecho de 8px, radio de esquina de 11px, un espacio de 8px hasta el ancla, un espacio de apilado de 4px en el mismo lado, un margen interior de 4px desde los bordes del área de trazado y una línea guía de 1px.
- Los globos del mismo lado se disponen de forma determinista en el orden del anfitrión; cuando un globo colisionaría, los globos posteriores de la lista se desplazan más hacia fuera.
- Un marcador se omite para el fotograma actual cuando no hay una posición válida, la barra exacta no existe, el ancla cae fuera del área de trazado o el globo es más ancho que el área de trazado. Omitirlo nunca muta la lista del anfitrión.
- Los globos evitan solo a otros globos. Pueden superponerse a velas, líneas de indicadores, ticks de los ejes o la leyenda.
- La tarjeta de detalle usa anchos de texto estimados con ajuste y truncado; no se desplaza. Su ancho máximo es `MARKER_CARD_MAX_WIDTH` (320 px lógicos), limitado además por el ancho del área de trazado.

## Interacción

- Solo los marcadores con un `MarkerDetail` son interactivos. Los marcadores sin detalle siguen dibujando sus globos pero ignoran el paso del puntero y el clic.
- Pasar el puntero sobre un globo interactivo muestra una tarjeta de resumen. Un clic izquierdo fija el marcador y abre la tarjeta completa con título, resumen y cada línea de detalle.
- Hacer clic en otro globo interactivo cambia el marcador fijado. Hacer clic en el globo fijado actualmente lo desfija y vuelve al estado de paso del puntero.
- Un clic dentro de la tarjeta se consume y mantiene la tarjeta abierta. Un clic fuera o `Escape` cierra la tarjeta fijada.
- Mientras una tarjeta de marcador está visible, se suprime el tooltip OHLC; tras cerrarse la tarjeta vuelve el `TooltipFormatter` original.
- Salir con el puntero o perder el foco borra solo el estado de paso del puntero y conserva el marcador fijado.
- Cuando un marcador se elimina, pierde su detalle o no se puede dibujar, el estado inválido de foco o fijado se borra sin reescribir la lista del anfitrión.

## Reglas de cesión

La interacción de los marcadores cede ante interacciones de mayor prioridad:

- Una herramienta de dibujo activa, objetos o manejadores de Overlay y cualquier sesión activa de dibujo o arrastre.
- Arrastre de divisores entre paneles, un diálogo de parámetros abierto y el panel de estilo de Overlays.
- Un menú de barra de herramientas agrupada desplegado.

Mientras cualquiera de ellos esté activo, se borra el estado de paso del puntero y los clics pasan a la ruta normal de prueba de impacto.

## Eventos

Los cambios de marcadores se informan mediante dos variantes de `ChartEvent`:

- `MarkersChanged { markers: Vec<ChartMarker> }` se dispara cuando `replace_markers` o `clear_markers` cambia realmente la lista.
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` se dispara cuando cambia el estado de foco o fijado.

Consulte [Eventos](events.md) para las cargas útiles, el orden de despacho y las API de suscripción. Los anfitriones que nunca llaman a `replace_markers` no reciben eventos de marcadores.

## Límites

- Los marcadores son de solo lectura: no se pueden crear, editar, arrastrar ni eliminar desde el gráfico.
- Los marcadores se dibujan solo en el panel de precio principal; los paneles de indicadores y otros paneles no son compatibles.
- No se admiten iconos ni imágenes, formas personalizadas, colores RGB arbitrarios, texto enriquecido ni animaciones; solo está disponible el índice de la paleta de 8 colores.
- No se proporcionan navegación por teclado por marcador, foco con Tab ni semántica de accesibilidad, y los marcadores no se pueden abrir ni seleccionar de forma programática.
- Los marcadores no se escriben en `overlay_store`. Después de que cambie la `Series`, el anfitrión debe volver a enviar los marcadores según la semántica temporal; las anclas obsoletas se omiten para el fotograma.
- El texto de las tarjetas usa anchos estimados y truncado, sin desplazamiento; los marcadores densos pueden omitirse en los bordes del área de trazado.

## Relacionado

- [Eventos](events.md) — los siete eventos del gráfico y cómo se despachan los eventos de marcadores.
- [Dibujo y Overlays](overlays.md) — objetos dibujados por el usuario, separados de los marcadores de solo lectura.
- [Capacidades](capabilities.md) — la superficie completa de funcionalidades y los límites globales.
- [Referencia de la API de View](api-view.md) — los métodos de marcadores agrupados en `KLineChartView`.
