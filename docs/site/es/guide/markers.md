---
title: Marcadores de eventos
description: Marcadores de eventos de solo lectura propiedad del anfitrión — paneles de ChartMarker, formas Bubble/Dot/Flag, JSON de marker_store, estadísticas de diseño, validación y navegación por teclado.
---

# Marcadores de eventos

La capa de marcadores de eventos dibuja anotaciones opcionales de solo lectura que el anfitrión posee y proporciona. Los marcadores son datos de visualización: cada `ChartMarker` nombra el panel al que pertenece mediante `pane` (predeterminado `PaneId(0)`, el panel principal de precios), por lo que un marcador puede adherirse al panel principal o a cualquier panel de indicador/volumen del diseño efectivo. Están completamente separados de `Overlay`, de la barra de herramientas de dibujo y de `overlay_store`, y no llevan semántica integrada de compra, venta, orden ni estrategia.

## Posicionamiento

- El anfitrión posee los datos de marcadores y pasa una lista completa a la vista. No se muestra nada hasta que el anfitrión llama a `replace_markers`.
- Los marcadores son datos de visualización puros y nunca entran en la lista de `Overlay`, las herramientas de dibujo, `overlay_store` ni `workspace_store`.
- Un marcador se dibuja solo cuando su `pane` existe en el diseño efectivo, tiene un área de trazado válida y tiene una `PriceScale` principal. Los paneles desconocidos, los paneles ocultos al maximizar otro panel y los paneles sin escala de precio principal se omiten para ese fotograma (consulte [Estadísticas de diseño](#estadisticas-de-diseno)).
- La vista nunca asigna ids de marcador, reescribe la lista, la ordena ni la persiste; el anfitrión asigna los ids y conserva su propio orden.

## Modelo de datos

`ChartMarker` es la unidad de datos. Sus campos son:

| Campo | Tipo | Significado |
|---|---|---|
| `id` | `MarkerId` | Identificador estable asignado por el anfitrión (`MarkerId(pub u64)`); debe ser único dentro de la lista. |
| `pane` | `PaneId` | Panel al que pertenece el marcador; `PaneId(0)` es el panel principal de precios. `ChartMarker::new` establece `PaneId(0)`; `with_pane(pane)` lo cambia. |
| `anchor` | `MarkerAnchor` | Dónde se adhiere el marcador: el punto alto o bajo de una barra, o un punto exacto de tiempo y precio. |
| `label` | `String` | Texto corto mostrado dentro de las formas Bubble/Flag; para Dot no se dibuja, pero sigue siendo el respaldo del título de la tarjeta de detalle. |
| `style` | `MarkerStyle` | Color (`OverlayColor`) y forma (`MarkerShape`). |
| `detail` | `Option<MarkerDetail>` | Texto estructurado opcional para la vista previa al pasar el puntero y el detalle fijado; los marcadores sin detalle no son interactivos. |

`MarkerAnchor` elige uno de dos modos de adhesión:

| Variante | Campos | Significado |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | Se adhiere al máximo o al mínimo de la barra cuyo timestamp es exactamente `time_ms`. Si ninguna barra de la `Series` actual tiene ese timestamp exacto, el marcador se omite solo para ese fotograma. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | Se adhiere a un punto exacto de tiempo continuo y precio usando la escala de precio primaria del panel. |

Tipos de apoyo:

- `MarkerSide::{Above, Below}` coloca el marcador por encima o por debajo del ancla; un ancla `Bar` usa el máximo de la barra para `Above` y su mínimo para `Below`.
- `MarkerStyle { color: OverlayColor, shape: MarkerShape }` selecciona el color y la forma. `MarkerStyle::default()` es `OverlayColor::Palette(0)` con `MarkerShape::Bubble`. `MarkerStyle::validate()` acepta `OverlayColor::Palette(index)` con `index < 8` y cualquier RGBA `OverlayColor::Custom(Color)`; un índice de paleta fuera de rango se asigna a `MarkerError::InvalidColorIndex { color_index }`. El antiguo campo `color_index: u8` se eliminó en 0.8.0 — use `color: OverlayColor::Palette(n)` en su lugar.
- `MarkerShape::{Bubble, Dot, Flag}`: `Bubble` (predeterminada) es la etiqueta de cápsula redondeada; `Dot` es un punto fijo de 8×8 en el ancla; `Flag` es una etiqueta rectangular compacta con relleno. Consulte [Diseño y evitación de colisiones](#diseno-y-evitacion-de-colisiones) para las reglas de geometría y evitación.
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` contiene el texto de la tarjeta. Un `title` ausente recurre al `label` del marcador; un `summary` ausente usa la primera entrada de `lines`; debe haber al menos un elemento de texto.

`ChartMarker::new(id, anchor, label)` construye y valida un marcador con `pane: PaneId(0)`, el estilo predeterminado y sin detalle. `with_pane`, `with_style` y `with_detail` adjuntan esos valores; `validate()` comprueba cada campo.

## Límites de validación

| Regla | Límite |
|---|---|
| Id de marcador | Único dentro de la lista; los ids duplicados fallan con `MarkerError::DuplicateId`. |
| Etiqueta del globo | Texto de una sola línea, no vacío y sin caracteres de control, como máximo 32 caracteres. |
| Título del detalle | Como máximo 64 caracteres. |
| Resumen del detalle | Como máximo 120 caracteres. |
| Líneas del detalle | Como máximo 8 entradas, cada una como máximo 160 caracteres. |
| Color | `MarkerStyle::color` debe pasar `OverlayColor::validate()`: `Palette(index)` requiere `index < 8`; en caso contrario, `MarkerError::InvalidColorIndex { color_index }`; el RGBA `Custom` siempre se acepta. |
| Números del ancla | `time_ms` y `price` deben ser finitos; en caso contrario, `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` valida cada marcador y rechaza los ids duplicados, devolviendo el primer error. Los errores pueden identificar campos mediante `MarkerTextField::{Label, Title, Summary, DetailLine}` y `MarkerAnchorField::{TimeMs, Price}`. El campo `pane` no lo valida `validate_markers`: `MarkerError` no añade ninguna variante de panel y el diseño omite los paneles que no están disponibles en el diseño efectivo.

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
| `marker_layout_stats()` | Devuelve `MarkerLayoutStats` de la escena construida más recientemente; valores predeterminados antes de que se construya cualquier escena (`KLineChartView` de GPUI). |
| `hovered_marker()` | Id del marcador que muestra actualmente un resumen al pasar el puntero, o `None`. |
| `active_marker()` | Id del marcador cuya tarjeta de detalle está fijada, o `None`. |
| `dismiss_marker_detail(cx)` | Cierra solo la tarjeta de detalle fijada; devuelve `false` cuando no hay ningún marcador fijado. No modifica la lista de marcadores ni establece un marcador con foco. |

- La validación es transaccional: la vista calcula y valida toda la lista antes de tocar ningún estado, por lo que un solo marcador inválido rechaza todo el envío.
- La vista conserva el orden del anfitrión y nunca reasigna ni reordena los ids.
- Un envío correcto invalida la caché de la escena, solicita un repintado y emite los eventos de marcadores apropiados.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide, MarkerStyle, OverlayColor, PaneId};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_pane(PaneId(1))
.with_style(MarkerStyle {
    color: OverlayColor::Palette(3),
    shape: MarkerShape::Flag,
})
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

`layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)` dispone todos los paneles efectivos; `layout_marker_frame` y `layout_marker_bubbles` siguen siendo envoltorios de un solo panel para `PaneId(0)`. Todas las coordenadas son píxeles lógicos locales a la escena.

- **Bubble** (predeterminada): texto de 12px, altura de 22px, relleno izquierdo/derecho de 8px, radio de esquina de 11px, un espacio de 8px hasta el ancla y una línea guía de 1px. La etiqueta se centra en la x del ancla y se fija a 4px dentro del área de trazado horizontalmente; la parte superior de Above es `anchor.y - 8 - 22`, la de Below es `anchor.y + 8`. Bubble es una forma de etiqueta y participa en la evitación.
- **Dot**: un punto fijo de `8 × 8` (radio 4) centrado en la proyección del ancla. No dibuja texto ni línea guía, no evita ni empuja otras formas, y su rectángulo de impacto es el cuadro delimitador del punto. Su `label` sigue siendo obligatorio y se usa como respaldo del título de la tarjeta de detalle.
- **Flag**: una etiqueta rectangular compacta, de 18px de alto, relleno izquierdo/derecho de 6px, radio de esquina de 2px, centrada en la x del ancla y fijada a 4px dentro del área de trazado horizontalmente; usa el mismo espacio de 8px y la misma línea guía de 1px del ancla a la etiqueta que Bubble. Flag es una forma de etiqueta y participa en la evitación.
- Constantes de geometría exportadas por `klinegp-core`: `MARKER_DOT_DIAMETER` (8.0), `MARKER_FLAG_HEIGHT` (18.0), `MARKER_FLAG_PAD_X` (6.0), `MARKER_FLAG_RADIUS` (2.0), `MARKER_BUBBLE_HEIGHT` (22.0), `MARKER_BUBBLE_PAD_X` (8.0), `MARKER_BUBBLE_RADIUS` (11.0), `MARKER_ANCHOR_GAP` (8.0), `MARKER_STACK_GAP` (4.0), `MARKER_EDGE_MARGIN` (4.0) y `MARKER_LEADER_WIDTH` (1.0).
- La evitación se agrupa por `(pane, side)`: los marcadores de paneles distintos nunca colisionan, y cada panel se divide en grupos `Above` y `Below`. Las formas de etiqueta (Bubble y Flag) se colocan una a una en **orden de la lista del anfitrión**; cuando un rectángulo se interseca con uno ya colocado, se empuja lejos del ancla hasta que queda libre o supera el margen interior de 4px del área de trazado. Con alturas iguales, cada paso equivale a la altura de la propia forma más `MARKER_STACK_GAP` (26px para Bubble, 22px para Flag); con alturas mixtas, el borde exterior del bloqueador es la base: parte superior de Above = `blocker.top - MARKER_STACK_GAP - own height`, parte superior de Below = `blocker.bottom + MARKER_STACK_GAP`, manteniendo al menos 4px entre vecinos. Un marcador sin espacio se omite para ese fotograma (`no_slot`); nunca cambia de lado ni mueve una forma ya colocada. Dot ni evita ni bloquea otras formas, así que los puntos y las etiquetas pueden superponerse.
- Una etiqueta más ancha que `plot.width - 2 × 4px` se omite y se cuenta como `too_wide`.
- `MarkerFrameLayout.bubbles` conserva su nombre y contiene todas las formas de marcador colocadas: ordenadas por el orden de paneles efectivo y después por el orden de la lista del anfitrión dentro de cada panel (la forma no reordena los marcadores). `hit_marker_bubble` recorre esa lista en sentido inverso, así que gana la forma visualmente superior. La prueba de impacto usa el diseño final, por lo que los rectángulos de dibujo y de impacto nunca se desalinean.
- Como máximo se dispone una tarjeta de detalle por fotograma; la activa gana a la que está bajo el puntero. La tarjeta se posiciona dentro del área de trazado del panel propietario con las reglas existentes (14px a la derecha de la forma, a la izquierda cuando no cabe, luego fijada a un margen de 6px), y su color de acento/borde usa el `OverlayColor` resuelto del marcador; el dimensionamiento y truncado del texto no cambian.
- Los motivos de omisión son por fotograma y nunca mutan la lista del anfitrión. Prioridad por marcador: `unknown_pane` (panel no presente en el diseño efectivo o sin `PriceScale` primaria) → `missing_bar` (el ancla Bar no tiene un timestamp exacto / faltan datos) → `non_finite_anchor` (proyección no finita) → `outside_plot` (ancla fuera del área de trazado del panel) → solo formas de etiqueta: `too_wide` → `no_slot`.

## Estadísticas de diseño

`MarkerLayoutStats` se produce en cada fotograma y se expone como `MarkerFrameLayout.stats`; `KLineChartView::marker_layout_stats()` devuelve las estadísticas de la escena construida más recientemente (valores predeterminados antes de cualquier escena).

| Campo | Significado |
|---|---|
| `total` | Marcadores en la lista del anfitrión. |
| `placed` | Formas colocadas en este fotograma. |
| `skipped` | Marcadores omitidos en este fotograma. |
| `bubbles` / `dots` / `flags` | Formas colocadas por forma. |
| `skipped_unknown_pane` | Panel ausente del diseño efectivo o sin escala primaria. |
| `skipped_missing_bar` | Ancla Bar sin un timestamp exacto o con datos faltantes. |
| `skipped_non_finite_anchor` | Proyección/conversión no finita (incluido un viewport no finito). |
| `skipped_outside_plot` | Ancla fuera del área de trazado de su panel; un `bar_width` finito no positivo también se clasifica aquí. |
| `skipped_too_wide` | Forma de etiqueta más ancha de lo que permite el margen interior del área de trazado. |
| `skipped_no_slot` | Ninguna posición de evitación dentro del área de trazado. |
| `max_stack_depth` | Mayor número de formas de etiqueta colocadas con éxito en un `(pane, side)`, incluida la primera; 0 si no hay formas de etiqueta. Es un recuento de colocaciones, no una afirmación sobre la profundidad de la cadena de colisiones. |

- Invariantes para cada fotograma: `total == placed + skipped`, `skipped == sum of skipped_* fields`, y `placed == bubbles + dots + flags`.
- Ciclo de vida: `layout_marker_frame*` adjunta las estadísticas a `MarkerFrameLayout.stats`; `BuiltScene.marker_layout` las almacena en caché con la escena. `replace_markers`/`clear_markers` y los cambios de viewport no reinician las estadísticas; se actualizan tras el siguiente prepintado correcto. Un cambio de diseño que limpia la caché de escena devuelve los valores predeterminados hasta que se reconstruya esa escena.

## Interacción

- Solo los marcadores con un `MarkerDetail` son interactivos. Los marcadores sin detalle siguen dibujando pero ignoran el paso del puntero y el clic.
- Pasar el puntero sobre un marcador colocado e interactivo muestra una tarjeta de resumen; el rectángulo de impacto es el rectángulo final de la forma (el cuadro delimitador de Dot para Dot). Un clic izquierdo fija el marcador y abre la tarjeta completa con título, resumen y cada línea de detalle.
- Hacer clic en otro marcador interactivo cambia el marcador fijado. Hacer clic en el marcador fijado actualmente lo desfija y vuelve al estado de paso del puntero.
- Un clic dentro de la tarjeta se consume y mantiene la tarjeta abierta. Un clic fuera o `Escape` cierra la tarjeta fijada.
- Mientras una tarjeta de marcador está visible, se suprime el tooltip OHLC; tras cerrarse la tarjeta vuelve el `TooltipFormatter` original.
- Salir con el puntero o perder el foco borra solo el estado de paso del puntero y conserva el marcador fijado.
- Cuando un marcador se elimina, pierde su detalle o no se puede dibujar (omitido, fuera de pantalla o sin espacio), el estado inválido de foco o fijado se borra sin reescribir la lista del anfitrión.
- **Navegación por teclado** (GPUI): `HotkeyAction::PreviousMarker` y `HotkeyAction::NextMarker` se vinculan a `[` y `]` por defecto entre las teclas sin modificar. El conjunto navegable son los marcadores colocados en el diseño actual (cualquier forma, cualquier panel) que llevan un `MarkerDetail`; se ordenan por tiempo de ancla ascendente, con los empates siguiendo el orden de la lista del anfitrión, con ajuste circular en ambos extremos. Con un marcador activo dentro del conjunto, Previous/Next se mueve a su vecino; sin uno (o cuando el marcador activo está obsoleto o no está en el conjunto), Next selecciona el primero y Previous el último. Seleccionar establece `active_marker`, borra `hovered_marker` y emite una vez el evento `MarkerInteractionChanged` existente; no escribe el historial ni cambia el viewport o los Overlays. Sin destino, la tecla no se consume. Las tarjetas fijadas siguen las reglas existentes de tarjeta/cesión de entrada (`marker_cards_allowed`); consulte [Interacción y atajos](interaction.md).

## Persistencia: `marker_store`

`klinegp::marker_store` (también reexportado en la raíz del crate `klinegp`) convierte una lista completa de marcadores en JSON versionado y viceversa. Es un códec puro: no realiza E/S de archivos, no carga automáticamente y nunca llama a `replace_markers` en una vista.

- `MARKER_FORMAT_VERSION = 1`; el documento es `{"version":1,"markers":[...]}` con un objeto por `ChartMarker` usando los campos `id`, `pane`, `anchor`, `label`, `style` y `detail`. Formas JSON: anclas `{"bar":{"time_ms":...,"side":"above"}}` o `{"point":{"time_ms":...,"price":...,"side":"below"}}`; estilo `{"color":{"palette":2},"shape":"bubble"}` o `{"color":{"custom":{"r":...,"g":...,"b":...,"a":...}},"shape":"dot"}`; los lados y las formas usan snake_case (`above`/`below`, `bubble`/`dot`/`flag`).
- API pública: `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }` con `new` y `validate`, `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` y `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`; `index` es la posición basada en cero en `markers`.
- Rigor: solo se acepta `version == 1` (`0` y `2+` devuelven `UnsupportedVersion`); los campos desconocidos se rechazan en todos los niveles (sobre, marcador, estilo, detalle y dentro de las cargas de `MarkerAnchor`), igual que las etiquetas de enum desconocidas y los campos faltantes. La validación coincide con `overlay_store`: primero la versión, luego una sola pasada sobre `markers` que valida el marcador en su índice basado en cero y comprueba su id contra entradas anteriores; gana el primer fallo (`InvalidMarker { index, source }` o `DuplicateId { index, id }` para la entrada posterior). `serialize_markers` valida primero; cualquier fallo devuelve `Err` y ninguna lista ni JSON parcial.
- `marker_store` v1 es un formato nuevo sin versiones anteriores que migrar. `overlay_store` v1/v2 no cambian, `workspace_store` escribe v2 y sigue leyendo v1, y los marcadores no forman parte de las instantáneas del espacio de trabajo.

## Reglas de cesión

La interacción de los marcadores cede ante interacciones de mayor prioridad:

- Una herramienta de dibujo activa, objetos o manejadores de Overlay y cualquier sesión activa de dibujo o arrastre.
- Arrastre de divisores entre paneles, un diálogo de parámetros abierto y el panel de estilo de Overlays.
- Un menú de barra de herramientas agrupada desplegado.

Mientras cualquiera de ellos esté activo, se borra el estado de paso del puntero y los clics pasan a la ruta normal de prueba de impacto. El diálogo de parámetros y la entrada hex del panel de estilo consumen la entrada de teclado antes que los atajos, así que `[`/`]` no navegan mientras están activos; con el menú agrupado de la barra de herramientas desplegado, la navegación de marcadores sigue seleccionando un marcador activo cuando existe un destino, pero la tarjeta fijada permanece oculta mientras `marker_cards_allowed` es false (diálogo de parámetros, menú agrupado o panel de estilo abierto), de acuerdo con las reglas existentes de cesión de tarjetas.

## Eventos

Los cambios de marcadores se informan mediante dos variantes de `ChartEvent`:

- `MarkersChanged { markers: Vec<ChartMarker> }` se dispara cuando `replace_markers` o `clear_markers` cambia realmente la lista; la carga útil transporta los nuevos campos (`pane`, `style.color`, `style.shape`).
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` se dispara cuando cambia el estado de foco o fijado, incluida la navegación por teclado.

Consulte [Eventos](events.md) para las cargas útiles, el orden de despacho y las API de suscripción. Los anfitriones que nunca llaman a `replace_markers` no reciben eventos de marcadores. Los grupos de vinculación nunca intercambian marcadores, marcadores activos ni tarjetas.

## Límites

- Los marcadores son de solo lectura: no se pueden crear, editar, arrastrar ni eliminar desde el gráfico.
- Los marcadores pueden apuntar a cualquier panel del diseño efectivo, pero el anclaje usa solo el eje de precio primario de ese panel; los ejes Y secundarios no anclan marcadores. Los paneles ocultos al maximizar otro panel se omiten para el fotograma.
- Solo están disponibles las tres formas integradas (`Bubble`, `Dot`, `Flag`); no hay formas personalizadas, iconos, imágenes, texto enriquecido ni animaciones, y Dot no dibuja texto de etiqueta de forma intencionada.
- Los colores son `OverlayColor::Palette(index)` para la `series_palette` de 8 colores o `OverlayColor::Custom(Color)` RGBA.
- La navegación por teclado (`[`/`]`), las tarjetas de resumen de hover y las tarjetas de detalle fijadas son exclusivas de GPUI; la TUI rastrea el estado de hover de marcadores sin dibujar ninguna tarjeta de resumen de hover, y no tiene tarjeta de detalle fija, navegación de marcadores por teclado ni vinculación con `ChartLinkGroup` (consulte [TUI de terminal](terminal.md)). No hay foco con Tab, semántica de accesibilidad por marcador ni API programática para abrir/seleccionar.
- Los marcadores no se escriben en `overlay_store` ni en `workspace_store`. Después de que cambie la `Series`, el anfitrión debe volver a enviar los marcadores según la semántica temporal; las anclas obsoletas se omiten para el fotograma. Use `marker_store` (del lado del anfitrión) si se necesita persistencia.
- El texto de las tarjetas usa anchos estimados y truncado, sin desplazamiento; los marcadores densos pueden omitirse en los bordes del área de trazado.

## Relacionado

- [Eventos](events.md) — los 16 eventos del gráfico y cómo se despachan los eventos de marcadores.
- [Dibujo y Overlays](overlays.md) — objetos dibujados por el usuario, separados de los marcadores de solo lectura.
- [Capacidades](capabilities.md) — la superficie completa de funcionalidades y los límites globales.
- [Referencia de la API de View](api-view.md) — los métodos de marcadores agrupados y `marker_layout_stats()` en `KLineChartView`.
- [Interacción y atajos](interaction.md) — vinculaciones predeterminadas `[`/`]` y vinculación con `ChartLinkGroup`.
