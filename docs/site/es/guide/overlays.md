---
title: Dibujo y Overlays
description: Los 18 Overlays integrados, semántica de anclas, edición y ajuste, opciones de estilo, barras de herramientas y persistencia JSON versionada de overlay_store.
---

# Dibujo y Overlays

KLineGP incluye 18 herramientas Overlay integradas para dibujar sobre el gráfico. Cada Overlay se almacena como anclas en coordenadas de datos (tiempo en milisegundos UTC más precio en unidades brutas), nunca como píxeles de pantalla, de modo que permanece unido a las barras correctas al desplazar, hacer zoom, cambiar el tamaño y anteponer histórico. La barra de herramientas de dibujo y el panel de estilo del Overlay seleccionado se activan explícitamente mediante `ChartConfig` y están desactivados por defecto. Los marcadores de eventos son una capa separada de solo lectura y no son Overlays; nunca se escriben en `overlay_store`.

## Herramientas integradas

`OverlayKind::ALL` lista las 18 herramientas en el orden de la barra de herramientas. Los recuentos de anclas coinciden con `OverlayKind::anchor_count()`; `Brush` es de longitud variable (`is_freehand()`), el resto son fijas.

| Kind | Anclas | Descripción |
|---|---|---|
| `TrendLine` | 2 | Segmento de tendencia entre dos anclas. |
| `Ray` | 2 | Rayo que empieza en la primera ancla y se prolonga a través de la segunda. |
| `HorizontalLine` | 1 | Línea horizontal al precio del ancla a través del trazado principal. |
| `VerticalLine` | 1 | Línea vertical al tiempo del ancla a través del trazado principal. |
| `Rect` | 2 | Rectángulo alineado con los ejes; admite `fill`. |
| `Fibonacci` | 2 | Niveles de extensión de Fibonacci (0, 0.618, 1, 1.272, 1.618, 2.618); admite `fill` y etiquetas de porcentaje. |
| `FibRetracement` | 2 | Niveles de retroceso de Fibonacci (0, 0.236, 0.382, 0.5, 0.618, 0.786, 1); admite `fill` y etiquetas de porcentaje. |
| `HorizontalRay` | 2 | Rayo horizontal: empieza en la primera ancla, la segunda ancla elige izquierda o derecha. |
| `HorizontalSegment` | 2 | Segmento horizontal: precio de la primera ancla, extensión horizontal entre los tiempos de ambas anclas. |
| `VerticalRay` | 2 | Rayo vertical: empieza en la primera ancla, la segunda ancla elige arriba o abajo. |
| `VerticalSegment` | 2 | Segmento vertical: tiempo de la primera ancla, extensión vertical entre los precios de ambas anclas. |
| `StraightLine` | 2 | Línea infinita en ambas direcciones, recortada al trazado principal. |
| `PriceLine` | 1 | Línea de precio a través del trazado principal con una etiqueta de valor formateada en el eje de precios. |
| `ParallelChannel` | 3 | Canal paralelo: las dos primeras anclas fijan la línea base, la tercera fija la línea paralela; admite `fill`. |
| `ParallelStraightLine` | 3 | Líneas rectas paralelas: las dos primeras anclas fijan la primera línea infinita, la tercera fija la paralela. |
| `Brush` | 1..=1024 | Pincel a mano alzada: una secuencia continua de anclas de tiempo/precio, sin manejadores por punto; el trazo completo se puede arrastrar, bloquear, ocultar o eliminar. |
| `SimpleAnnotation` | 1 | Anotación de texto: punto de ancla, línea guía y texto plano; una sola línea, hasta 160 caracteres. |
| `SimpleTag` | 1 | Etiqueta: punto de ancla, línea guía y una etiqueta redondeada con fondo del color del tema; una sola línea, hasta 160 caracteres. |

En `HorizontalRay` y `VerticalRay`, la segunda ancla solo elige la dirección (a la derecha o coincidente significa derecha para los rayos horizontales; por debajo o coincidente significa abajo para los rayos verticales). `ParallelChannel` y `ParallelStraightLine` toman sus tres anclas en orden: las dos primeras definen la dirección, la tercera coloca la línea paralela.

## Creación y edición

### Interruptores de la barra de herramientas

Toda la interfaz de barra de herramientas y paneles se activa explícitamente mediante `ChartConfig`:

| Campo | Valor por defecto | Efecto |
|---|---|---|
| `overlay_toolbar` | `false` | Dibuja sobre el gráfico la barra de herramientas Overlay con salto de línea (30 px lógicos por fila). |
| `overlay_toolbar_groups` | `false` | Junto con `overlay_toolbar`, pliega las 18 herramientas de dibujo en cuatro grupos desplegables. |
| `theme_toggle` | `false` | Junto con `overlay_toolbar`, añade un botón de cambio de tema al final de la barra de herramientas. |
| `overlay_style_editor` | `false` | Muestra el panel de edición de estilo en la esquina superior derecha del área del gráfico mientras hay un Overlay seleccionado. |

### API programática

| Método | Comportamiento |
|---|---|
| `create_overlay(kind, anchors, cx) -> Result<OverlayId, OverlayError>` | Crea un Overlay terminado con anclas de datos, asigna un identificador nuevo, usa el estilo predeterminado (desbloqueado, visible) y devuelve el identificador. Un fallo de validación no cambia nada. |
| `overlays() -> &[Overlay]` | Todos los Overlays en orden de dibujo. |
| `overlay(id) -> Option<&Overlay>` | Busca un Overlay por identificador. |
| `selected_overlay() -> Option<OverlayId>` | Identificador del Overlay seleccionado actualmente. |
| `select_overlay(id, cx) -> bool` | Selecciona un Overlay visible. |
| `delete_selected_overlay(cx) -> bool` | Elimina el Overlay seleccionado a menos que esté bloqueado. |
| `remove_overlay(id, cx) -> bool` | Elimina el Overlay con el identificador dado si no está bloqueado. Un identificador desconocido o un objeto bloqueado devuelve `false` sin efectos secundarios. Eliminar el Overlay seleccionado borra la selección; la herramienta de dibujo activa se conserva, cualquier borrador de dibujo en curso se descarta, se restablecen los estados transitorios del puntero y la retícula y se cierra el menú agrupado abierto. El resto de la limpieza es igual que en `delete_selected_overlay`. |
| `set_overlay_locked(id, locked, cx) -> bool` | Bloquea o desbloquea; los objetos bloqueados no se pueden arrastrar, cambiar de estilo ni eliminar. |
| `set_overlay_visible(id, visible, cx) -> bool` | Muestra u oculta; los objetos ocultos no se dibujan ni se prueban en el trazado de aciertos. Ocultar el objeto seleccionado borra la selección. |
| `clear_overlays(cx) -> bool` | Elimina forzosamente todos los Overlays (incluidos los bloqueados) y borra la selección y la herramienta activa. |
| `replace_overlays(overlays, cx) -> Result<(), OverlayError>` | Reemplaza toda la lista de forma atómica (la vía de importación); un fallo de validación deja el estado actual sin cambios. |
| `set_overlay_tool(Option<OverlayKind>, cx) -> bool` | Activa una herramienta de dibujo de un solo uso, o `None` para volver al modo de selección. |
| `active_overlay_tool() -> Option<OverlayKind>` | La herramienta de dibujo activa, si existe. |

### Interacción

- Una herramienta de dibujo se coloca ancla por ancla: elige una herramienta, coloca cada ancla a su vez y el Overlay se crea cuando se alcanza el recuento de anclas requerido. Cambiar o cancelar la herramienta descarta cualquier borrador inacabado.
- La prueba de acierto comprueba primero los manejadores de anclas del Overlay seleccionado y luego los cuerpos de los objetos en orden inverso de dibujo. Arrastrar el objeto completo mueve todas las anclas juntas, y los manejadores de anclas permiten editar anclas individuales (el pincel no tiene manejadores por punto; el trazo completo se mueve junto).
- Los objetos bloqueados aún se pueden seleccionar y recibir aciertos en su cuerpo, pero no se pueden arrastrar, cambiar de estilo ni eliminar.
- Los objetos ocultos ni se dibujan ni participan en el trazado de aciertos.
- `overlay_hit_at(position)` y `overlay_handle_rects()` exponen la geometría de aciertos y de manejadores para anfitriones que dibujen sus propios controles o dirijan entrada automatizada.

### Ajuste

Al colocar o arrastrar anclas, la vista ajusta las posiciones de pantalla a coordenadas de datos mediante `SnapOptions`:

| Campo | Valor por defecto | Significado |
|---|---|---|
| `snap_ohlc` | `true` | Ajusta verticalmente al open/high/low/close de la barra más cercana dentro de `tolerance_px`. |
| `price_step` | `Some(1.0)` | Ajusta el precio al múltiplo más cercano del paso; `Some(1.0)` significa precios enteros y `None` lo desactiva. |
| `bar_center` | Según el tipo de herramienta | Ajusta el tiempo al `ts` de inicio de la barra más cercana; la familia de líneas horizontales/verticales vale `true` por defecto y las demás herramientas `false` (mapeo temporal continuo). |
| `crosshair` | `None` | Objetivo opcional de retícula; máxima prioridad dentro de la tolerancia, adoptando tanto su tiempo como su precio. |
| `tolerance_px` | `8.0` | Tolerancia compartida de distancia en pantalla para el ajuste a OHLC, paso de precio y retícula, en px lógicos. |

`SnapOptions::for_kind(kind)` construye los valores por defecto por herramienta: las herramientas de anclas fijas reciben ajuste a OHLC más pasos de precio enteros (con `bar_center = true` para la familia de líneas horizontales y verticales), mientras que `Brush` desactiva tanto el ajuste a OHLC como el ajuste al paso de precio para que el trazo arrastrado conserve su ruta bruta. La prioridad de ajuste es retícula (dentro de la tolerancia) → valor OHLC más cercano → paso de precio más cercano → precio bruto.

### Datos estructurados

`Overlay` es el modelo serializable almacenado en el estado del gráfico:

| Campo | Tipo | Significado |
|---|---|---|
| `id` | `OverlayId` | Identificador estable; los Overlays nuevos reciben identificadores crecientes desde 1. |
| `kind` | `OverlayKind` | Tipo de herramienta, que determina el recuento de anclas y la geometría. |
| `anchors` | `SmallVec<[DataPoint; 2]>` | Anclas en coordenadas de datos (`DataPoint { time_ms: f64, price: f64 }`, ambas finitas); las herramientas fijas requieren exactamente `anchor_count()` anclas, `Brush` acepta de 1 a 1024. |
| `text` | `Option<String>` | Obligatorio para `SimpleAnnotation` y `SimpleTag` (una sola línea no vacía, como máximo 160 caracteres); debe estar ausente en todas las demás herramientas. |
| `style` | `OverlayStyle` | Apariencia (ver abajo). |
| `locked` | `bool` | Estado de bloqueo. |
| `visible` | `bool` | Visibilidad. |

### Ejemplo de creación

```rust
let id = view
    .create_overlay(
        OverlayKind::TrendLine,
        [
            DataPoint { time_ms: 1_704_067_200_000.0, price: 100.0 },
            DataPoint { time_ms: 1_704_153_600_000.0, price: 112.5 },
        ],
        cx,
    )
    .expect("valid anchors");
```

`create_overlay` valida el recuento de anclas, la finitud de las anclas y el estilo antes de insertar nada; si falla, el estado, la selección y la herramienta activa quedan sin cambios. Las herramientas de texto (`SimpleAnnotation`, `SimpleTag`) empiezan con el texto de marcador `"Text"` y luego se actualizan con `set_overlay_text`.

## Estilo

`OverlayStyle` controla la apariencia de cada Overlay:

| Campo | Tipo | Regla y valor por defecto |
|---|---|---|
| `color` | `OverlayColor` | `Palette(u8)` (`0..8` en la `series_palette` de 8 colores, por defecto `Palette(0)`) o `Custom(Color)` (cualquier RGBA sRGB). JSON: `{"palette":0}` o `{"custom":{"r":1,"g":2,"b":3,"a":128}}`. |
| `line_width` | `f64` | Ancho de línea en px lógicos, `0.5..=8.0`; por defecto `1.5`. |
| `line_style` | `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }` (`Solid` por defecto; JSON `"solid"` / `"dashed"` / `"dotted"`, lectura compatible con `"Solid"` / `"Dashed"` / `"Dotted"`). `Dotted` traza `Dash { on: 1.5, off: 3.0 }` (SVG `stroke-dasharray="1.5 3"`). Todo `match` externo sobre este enum `#[non_exhaustive]` necesita rama `_`. |
| `fill` | `bool` | Por defecto `true`; solo lo usan `Rect`, `Fibonacci`, `FibRetracement` y `ParallelChannel`. |
| `show_labels` | `bool` | Por defecto `true`; solo lo usan `Fibonacci` y `FibRetracement`. |

`set_overlay_style(id, style, cx) -> bool` valida y aplica un estilo nuevo; un estilo inválido, un identificador desconocido o un objeto bloqueado devuelven `false` sin cambiar el estado. `set_overlay_text(id, text, cx) -> bool` actualiza el texto de un Overlay textual desbloqueado; el texto debe ser no vacío, de una sola línea y como máximo de 160 caracteres.

`OverlayColor::resolve(theme)` asigna `Palette(index)` a `theme.series_palette[index % 8]` y devuelve `Custom(color)` sin cambios. `OverlayColor::validate()` rechaza `Palette(index)` con `index >= 8` como `OverlayError::InvalidColorIndex`; el RGBA de `Custom` es libre y el relleno conserva su regla fija de alfa. El antiguo `color_index: 0` equivale a `OverlayColor::Palette(0)`. `parse_hex_color(&str) -> Result<Color, HexColorError>` recorta y acepta `#RRGGBB` (alfa 255) o `#RRGGBBAA` en hex ASCII; lo demás devuelve `HexColorError::InvalidFormat` (seguro con UTF-8). `format_hex_color(Color) -> String` devuelve `#RRGGBB` en mayúsculas ignorando el alfa.

```rust
use klinegp_core::{OverlayColor, OverlayLineStyle, OverlayStyle, format_hex_color, parse_hex_color};

let custom = parse_hex_color("#3366cc80")?;
assert_eq!(format_hex_color(custom), "#3366CC"); // ignores alpha
let style = OverlayStyle {
    color: OverlayColor::Custom(custom), // or OverlayColor::Palette(3)
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
assert!(style.validate().is_ok());
```

Con `ChartConfig::overlay_style_editor` activado, al seleccionar un Overlay aparece el panel de estilo arriba a la derecha. Mide `316 × 166` px lógicos (`OVERLAY_STYLE_EDITOR_WIDTH` / `OVERLAY_STYLE_EDITOR_HEIGHT`, la altura es `166` en vez de `132`) con margen `8`, y se oculta si el área disponible es menor que `332 × 182` o si el diálogo de parámetros está abierto.

- El panel tiene 18 controles de acción (`controls.len() == 18`, `Close` al final): 8 muestras de paleta, 3 botones de estilo de línea del mismo ancho (`Solid` / `Dashed` / `Dotted`), 3 anchos predefinidos (`1.5`, `3.0`, `6.0`), relleno, etiquetas de porcentaje y restablecer. `OverlayStyleEditorAction::SetCustomColor(Color)` aplica un color personalizado; `SetLineWidth(width)` acepta cualquier valor finito en `0.5..=8.0` y devuelve `false` para NaN o fuera de rango. Los controles no aplicables o de objetos bloqueados están deshabilitados.
- La caja hex inferior (`OverlayStyleEditorLayout::hex_input_rect`) enfoca el gráfico al hacer clic con un búfer vacío y admite `#RRGGBB` o `#RRGGBBAA` (Enter añade `#` si falta). Un Enter válido confirma y sale del modo de entrada; una entrada inválida pone el borde en rojo, sigue en el modo de entrada y no modifica el Overlay. Backspace borra y limpia el error; Escape cancela. Durante la entrada se consumen Delete y las flechas. Pulsar otro botón, cerrar el panel, cambiar la selección, abrir el diálogo de parámetros o reducir la ventana hasta ocultar el panel sale del modo de entrada. En objetos bloqueados la caja hex es translúcida y no se puede pulsar.
- `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` devuelve `Err` (sin cambiar estado) si el formato es inválido, `Ok(false)` si no hay selección, está bloqueado o el color no cambia, y `Ok(true)` al aplicar un color nuevo. Las consultas de solo lectura `overlay_style_hex_input_rect()` y `overlay_style_hex_input_state() -> Option<(&str, bool)>` (`(buffer, has_error)`) devuelven `None` con el panel oculto (sin búferes antiguos).

## Consulta y borrado por lotes

- `OverlayFilter { kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` tiene por defecto todo `None`; `matches(&Overlay)` hace un Y lógico de todos los campos `Some`. `view.overlay_ids(&filter) -> Vec<OverlayId>` devuelve los ids coincidentes en orden de dibujo, de solo lectura.
- `view.remove_overlays(ids: &[OverlayId], cx) -> OverlayRemoval` deduplica por primera aparición en la entrada y devuelve `OverlayRemoval { removed, skipped_locked, skipped_unknown }`, cada lista en orden de primera entrada y sin repetidos. Los ids bloqueados van a `skipped_locked` (nunca se borran a la fuerza), los ids desconocidos a `skipped_unknown`. Solo cuando `removed` no está vacío se hace una única limpieza que emite un solo `OverlaysChanged` y como mucho un `SelectionChanged` (la selección se vacía solo si se borró el Overlay seleccionado), `OverlaysChanged` antes que `SelectionChanged`. Las llamadas vacías o con todos los ids omitidos no tienen efectos secundarios (ni cambio de revisión, ni `notify`, ni eventos, ni borrado de retícula/borrador).
- `view.remove_overlays_matching(&filter, cx) -> OverlayRemoval` resuelve `overlay_ids(&filter)` y luego llama a `remove_overlays`. Con `locked: None`, los objetos bloqueados coincidentes aparecen en `skipped_locked`; para borrar solo los desbloqueados pasa `OverlayFilter { locked: Some(false), ..Default::default() }`. A diferencia de estos métodos, `clear_overlays` sigue borrando a la fuerza todos los Overlays, incluidos los bloqueados.

## Barra de herramientas

- Con `overlay_toolbar = true` y `overlay_toolbar_groups = false` (el valor por defecto), la barra de herramientas es una fila plana de 21 botones (22 cuando `theme_toggle` está activado): Seleccionar, las 18 herramientas, Eliminar y Bloquear, más la alternancia de tema opcional. Los botones saltan de línea según el ancho disponible.
- Con `overlay_toolbar_groups = true`, las 18 herramientas se pliegan en cuatro grupos desplegables (Líneas, Niveles, Formas, Texto) y el nivel superior solo conserva Seleccionar, los cuatro grupos, Eliminar, Bloquear y el botón de tema opcional.
- En un menú de grupo desplegado, ArrowDown / Tab avanzan, ArrowUp / Shift+Tab retroceden, Home / End saltan a los extremos, Enter o Space confirma la herramienta resaltada y Escape cierra el menú.
- Tanto la barra plana como la agrupada son opcionales; los anfitriones que dibujen su propia interfaz pueden activar las mismas acciones mediante programación con `apply_overlay_toolbar_action`.

## Persistencia con overlay_store

`klinegp::overlay_store` guarda y restaura los Overlays como JSON versionado que contiene solo coordenadas de datos y estilo, nunca píxeles de pantalla ni índices de barras.

- `OVERLAY_FORMAT_VERSION` es `2`; `serialize_overlays` escribe `"version": 2`, `"color": {"palette": ...}` (sin `color_index` en la salida v2) y estilos de línea en snake_case `"solid"` / `"dashed"` / `"dotted"`. El campo de versión pertenece al sobre, no a cada Overlay.
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>` valida primero cada Overlay y produce el sobre JSON; un fallo no produce salida parcial.
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>` acepta las versiones `1..=2` (`1` y `2`). La versión `0` o `> 2` devuelve `UnsupportedVersion { found, expected: 2 }`. Al leer v1 convierte `color_index` en `OverlayColor::Palette(...)` y acepta `"Solid"` / `"Dashed"`; si están `color` y `color_index`, manda `color`. El siguiente `serialize_overlays` guarda ya en formato v2.
- Los errores son `OverlayEnvelopeError::Json`, `UnsupportedVersion { found, expected }`, `InvalidOverlay { index, source }` y `DuplicateId { index, id }`, de modo que las versiones desconocidas, los Overlays inválidos y los identificadores duplicados se rechazan en lugar de repararse en silencio.

En JSON v2, `OverlayId` es un número y `kind` conserva nombres de variante como `"TrendLine"`, mientras que `line_style` va en snake_case y `color` es un objeto; `text` solo aparece en herramientas de texto:

```json
{
  "version": 2,
  "overlays": [
    {
      "id": 1,
      "kind": "TrendLine",
      "anchors": [
        { "time_ms": 1704067200000.0, "price": 100.0 },
        { "time_ms": 1704153600000.0, "price": 110.0 }
      ],
      "style": {
        "color": { "palette": 0 },
        "line_width": 1.5,
        "line_style": "solid",
        "fill": true,
        "show_labels": true
      },
      "locked": false,
      "visible": true
    }
  ]
}
```

Un ciclo de guardar y restaurar son tres llamadas:

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

Persistir el texto JSON (un archivo, una columna de base de datos, los ajustes del anfitrión) es responsabilidad del anfitrión; `overlay_store` no realiza E/S.

## Selección, recuadro y arrastre agrupado

- La selección está ordenada por el orden de dibujo. `selected_overlays()` devuelve todos los ids seleccionados, mientras que `selected_overlay()` es el id principal (el último seleccionado, o el objeto que muestra manejadores). Los objetos ocultos nunca se seleccionan; los ids candidatos se deduplican y se filtran a objetos visibles.
- `select_overlays(ids, primary, cx)` reemplaza la selección de forma atómica; `toggle_overlay_selection(id, cx)` alterna un objeto visible; `clear_overlay_selection(cx)` y `select_all_overlays(cx)` ofrecen selección masiva. Cada uno devuelve si el estado cambió.
- Mantenga pulsado el modificador primario de la plataforma (Command en macOS, Control en el resto) y haga clic en un Overlay para alternarlo sin iniciar un arrastre. Mayús+arrastrar sobre el trazado vacío dibuja un recuadro y selecciona al soltar los Overlays visibles que lo intersectan; un recuadro vacío borra la selección. Un clic normal en el trazado vacío sigue borrando la selección.
- Arrastrar cualquier objeto seleccionado y desbloqueado mueve todo el grupo seleccionado con el mismo delta de tiempo/precio ajustado; los miembros bloqueados permanecen fijos. Los manejadores de anclas siguen disponibles para editar un solo objeto.
- Ediciones masivas: `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected` y `delete_selected_overlays`. Los parches de estilo solo alteran los campos proporcionados; los objetos bloqueados se omiten donde corresponde. Bloquear, ocultar o eliminar objetos seleccionados actualiza la selección principal (recurriendo al último id seleccionado o a `None`).

## Deshacer, rehacer y transacciones

- Toda mutación de Overlays que cambia el estado registra historial fuera de una transacción: creación, borrado, arrastre de anclas, dibujo, estilo, texto, bloqueo, visibilidad, cambios de selección causados por esas operaciones, ediciones masivas, cortar/pegar/duplicar y restauración del espacio de trabajo (que borra el historial).
- `history_depth()` devuelve `(undo, redo)`; `can_undo()` / `can_redo()` consultan la disponibilidad; `undo(cx)` / `redo(cx)` restauran Overlays y selección; `clear_edit_history(cx)` descarta ambas pilas. `ChartConfig::history_capacity` tiene por defecto `DEFAULT_HISTORY_CAPACITY` (100); `0` desactiva el registro sin dejar de permitir ediciones directas.
- Las ediciones multipaso del anfitrión llaman a `begin_edit_transaction()` y luego a `commit_edit_transaction(cx)` para fusionar todos los cambios en una sola entrada de deshacer, o a `cancel_edit_transaction(cx)` para restaurar la instantánea anterior a la transacción. Los arrastres con puntero, el dibujo y los gestos de recuadro usan el mismo mecanismo de transacción.
- `undo` y `redo` devuelven false y no cambian nada mientras hay un diálogo de parámetros abierto, una edición de texto esperando al anfitrión, una sesión de puntero activa o una transacción de gesto en curso, o se está arrastrando un separador de panel. Las ediciones nuevas borran la pila de rehacer. Los cambios reales emiten `OverlaysChanged` y/o `SelectionChanged`, más `HistoryChanged` cuando cambia la profundidad de las pilas.

## Portapapeles, desplazamientos y duplicación

- `copy_selected_overlays()` devuelve `Option<OverlayClipboard>` para la selección actual (incluidos objetos bloqueados u ocultos) sin cambiar el historial; sin selección devuelve `None`. La copia interna de la vista es también el origen del atajo de pegar.
- `cut_selected_overlays(cx)` copia y elimina la selección de forma atómica solo cuando todos los objetos seleccionados están desbloqueados y la selección no está vacía; una selección mixta con bloqueados devuelve `None` sin efectos secundarios. `paste_overlays(&clipboard, offset, cx)` valida primero toda la carga útil, asigna ids nuevos después del máximo actual, conserva las anclas relativas, el estilo, el texto y la visibilidad, desbloquea las copias, las selecciona (el principal es el último id nuevo) y registra una entrada de historial. `duplicate_selected_overlays(cx)` copia y pega con un desplazamiento temporal fijo, independiente de la retícula.
- Opciones de `PasteOffset`: `None` deja las anclas sin cambios; `Data { time_ms, price }` desplaza todas las anclas con el mismo delta finito (se rechazan resultados no finitos o con desbordamiento); `Auto` usa la retícula principal cuando existe, asignando el centro del cuadro delimitador de las anclas del portapapeles al tiempo y precio de la retícula; sin retícula desplaza 10 × el espaciado mediano de las barras cerradas adyacentes, recurriendo a `Period::nominal_ms() × 10` cuando hay menos de dos barras y devolviendo `OverlayClipboardError::InsufficientBarSpacing` para períodos de semana/mes/año sin lapso nominal. Cualquier fallo deja intactos el estado, la selección y el historial.
- `OverlayClipboard { version, overlays }` usa `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`; `OverlayClipboard::new` rechaza listas vacías, Overlays inválidos e ids duplicados conservando los ids originales en la carga útil. A través de la fachada, `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` producen y analizan el sobre JSON y devuelven `ClipboardEnvelopeError` para errores de JSON, versión, vacío, Overlay inválido o id duplicado; los campos v1 heredados de Overlay como `color_index` siguen siendo legibles.
- El JSON del portapapeles lo gestiona el anfitrión: puede pasarlo por ida y vuelta a través del portapapeles del sistema o del almacenamiento y pegarlo en esta u otra vista. Pegar en una vista con un máximo de id distinto sigue asignando ids nuevos. La copia interna no se persiste y no forma parte de las instantáneas del espacio de trabajo.

## Edición de texto y la puerta de IME

El spike de IME de 0.7.0 no completó la verificación real de IME para CJK en las plataformas compatibles, así que la puerta de IME no pasó y la versión incluye el respaldo con modal del anfitrión en lugar de un editor en línea solo ASCII.

- `begin_overlay_text_edit(id, cx)` acepta solo un `SimpleAnnotation` o `SimpleTag` existente, visible y desbloqueado; en caso contrario devuelve false sin efectos secundarios. Con éxito, establece un estado de edición en espera del anfitrión, bloquea deshacer/rehacer y los gestos del lienzo, y emite `OverlayTextEditRequested { overlay, current_text }`. Hacer doble clic en un Overlay textual usa la misma entrada.
- El anfitrión edita con cualquier control de entrada modal (incluido su propio manejo de IME) y llama a `commit_overlay_text_edit(id, text, cx)` o `cancel_overlay_text_edit(cx)`. Commit valida con `validate_overlay_text` y `Overlay::validate` (no vacío, una sola línea sin caracteres de control, como máximo 160 escalares Unicode; se rechazan los saltos de línea) y escribe mediante `ChartState::set_overlay_text`, registrando una entrada de historial. El éxito limpia el estado de edición y emite `OverlaysChanged` antes de `OverlayTextEditClosed { overlay, committed: true }`; un texto inválido, un objeto oculto/bloqueado o un id que no coincide devuelven false y mantienen el estado de edición. Confirmar el texto actual cierra con `committed: false` y sin historial. Cancelar nunca escribe y emite `OverlayTextEditClosed { overlay, committed: false }`.
- Escape, un clic fuera (cualquier pulsación del ratón en el lienzo), eliminar/ocultar/bloquear el objeto y una restauración correcta del espacio de trabajo cancelan automáticamente la edición y emiten exactamente un `OverlayTextEditClosed { committed: false }`. La pérdida de foco no cancela la edición, ya que el modal del anfitrión suele abrirse en su propia ventana y toma el foco; el anfitrión cierra la sesión con confirmación o cancelación. Una restauración fallida del espacio de trabajo mantiene el estado de edición. Mientras espera, se bloquean los demás gestos de teclado, rueda y puntero; `editing_overlay_text()` devuelve el id de destino.
- El texto sigue siendo texto plano de una sola línea a 12 px fijos; no hay texto enriquecido, multilínea ni control de fuente/tamaño. Las reglas de `Overlay::validate` no cambian.

## Instantáneas del espacio de trabajo

`klinegp::workspace_store` captura y restaura el espacio de trabajo editable como JSON versionado (`WORKSPACE_FORMAT_VERSION = 2`, versión del documento de Overlays anidado `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`). La versión 2 guarda la zona horaria del gráfico como `WorkspaceTimeZone` (`fixed` o `iana`); los documentos v1 se siguen leyendo (`display.timezone_minutes` se asigna a una zona fija) y se reescriben como v2. Leer o aplicar una zona IANA requiere la feature `iana-timezone`.

- `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` incluye Overlays, instancias y configuraciones de indicadores, diseño de paneles (proporciones de altura y ejes Y), `chart_style`, opciones `display`, `time_zone` y `theme_overrides`. Los resolutores personalizados devuelven `WorkspaceError::UnsupportedTimeZone`. Excluye los datos de mercado, el viewport, el seguimiento automático, la selección, la herramienta activa, el hover/fijado de marcadores, el idioma, los atajos, `SymbolMeta` y la estructura de ventanas.
- `serialize_workspace(&envelope) -> Result<String, WorkspaceError>` y `deserialize_workspace(&str) -> Result<WorkspaceEnvelope, WorkspaceError>` validan el sobre completo de forma estricta; los campos desconocidos, las versiones no compatibles, los Overlays inválidos, los ids duplicados y los valores inválidos se rechazan sin resultado parcial.
- `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy }) -> Result<RestoreReport, WorkspaceError>` restaura de forma atómica. `RestoreStrategy::Strict` (predeterminado) rechaza cualquier inconsistencia; `RestoreStrategy::SkipUnknown` omite solo las definiciones de indicadores personalizados no registradas y las informa en `RestoreReport.skipped_indicators`; un indicador omitido que aún referencia un panel o el diseño es un error. Cualquier fallo de validación/construcción deja la vista intacta. El éxito reemplaza los campos del espacio de trabajo, borra la selección, la herramienta activa, el diálogo de parámetros, la entrada de estilo, el hover/fijado de marcadores, la retícula, los transitorios de interacción y el historial de edición, cancela una edición de texto pendiente, y conserva los datos de la serie, el viewport, el seguimiento automático, el tema base, el idioma, los atajos y los marcadores del anfitrión.

## Límites

- Sin registro de Overlays personalizados: las 18 herramientas integradas son fijas; los marcadores de eventos son una capa separada y no se almacenan en `overlay_store`.
- La edición de texto es el respaldo con modal del anfitrión en 0.7.0 porque la puerta de IME no pasó; no hay editor en línea dentro del lienzo ni composición IME. El texto es texto plano de una sola línea, fijado en 12 px, hasta 160 caracteres, sin control de fuente ni tamaño.
- `Brush` contiene como máximo 1024 anclas y no tiene manejadores por punto, sensibilidad a la presión ni borrador.
- Los anchos de línea deben ser finitos en `0.5..=8.0` (preajustes 1.5 / 3 / 6 del panel o cualquier valor del rango con `SetLineWidth` o código); `OverlayColor::Custom` define RGBA personalizado, la opacidad del relleno sigue fija y no hay control de opacidad global aparte.
- El historial de deshacer está solo en memoria (capacidad predeterminada 100, no se persiste en las instantáneas del espacio de trabajo); no hay atajos de teclado predeterminados de Deshacer/Rehacer, así que los anfitriones llaman directamente a `undo`/`redo`.
- La barra de herramientas agrupada no añade agrupación personalizada, reordenación ni búsqueda.
- Las ediciones de estilo, de texto y de bloqueo no se persisten automáticamente; llama a `serialize_overlays` o `capture_workspace` cuando el anfitrión quiera guardarlas.

## Relacionado

- [Capacidades](capabilities.md) — la superficie pública completa, incluida la capa separada de marcadores de eventos.
- [Indicadores](indicators.md) — las instancias de indicador que comparten los paneles y los paneles de estilo.
- [Referencia de la API de View](api-view.md) — tablas de métodos agrupadas para las API de Overlay y barra de herramientas.
- [Demo web](web-demo.md) — la vista previa en navegador que ejercita las herramientas de dibujo de forma interactiva.
