---
title: Eventos
description: Las dieciséis variantes de ChartEvent (diez eventos del lote de estado, eventos de gesto/acción, CustomHotkey y los dos eventos de edición de texto con modal del anfitrión), orden fijo de despacho, ChartEventListener y semántica de línea base de las suscripciones dinámicas.
---

# Eventos

KLineGP notifica al código del anfitrión mediante 16 variantes de `ChartEvent`. Diez variantes comunican cambios de estado público y forman el lote de estado de orden fijo, despachado de forma síncrona tras aplicar un cambio para que las callbacks vean una instantánea coherente. `ViewportAction`, `CandleBarClicked` y `PaneDividerDragged` son eventos de gesto/acción añadidos después de los eventos de estado; `CustomHotkey` se despacha por separado cuando coincide una vinculación de atajo personalizada; `OverlayTextEditRequested` y `OverlayTextEditClosed` cierran el ciclo de edición de texto con modal del anfitrión. Los eventos solo llevan valores públicos, nunca una entidad ni una referencia mutable. `ChartEvent` es `#[non_exhaustive]`, así que todo `match` fuera de su crate debe incluir una rama `_`.

## Modelo de eventos

- La carga útil de un `ChartEvent` solo contiene valores públicos: valores de estado cambiados en eventos de estado, o el `id` de acción de la vinculación (`SmolStr`, reexportado por `klinegp` y `klinegp-gpui`) en `CustomHotkey`. Nunca contiene un `KLineChartView`, handle de entidad ni referencia mutable.
- Una operación puede producir varios eventos (por ejemplo, añadir un Overlay puede cambiar tanto la lista como la selección). Se despachan en un orden fijo.
- Cuando no hay ningún callback de listener registrado, la vista no realiza instantánea ni comparación, por lo que no hay sobrecarga en la ruta inactiva.
- Los eventos del lote de estado solo se emiten tras un cambio real: asignar un valor igual o hacer una petición que no cambia nada no produce eventos. Los eventos de acción (`CustomHotkey`, `OverlayTextEditRequested`, `OverlayTextEditClosed`) son notificaciones y se emiten en la operación que los dispara sin comparar instantáneas de estado.

## Eventos

| Variante | Carga útil | Cuándo se dispara |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | Cambiaron el viewport, la marca de seguimiento automático, el rango visible principal o la longitud de la serie. `range` es el rango visible de `PaneId(0)` incluyendo el overscan y es `None` antes del diseño; `bar_count` incluye una barra en formación. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | Cambió el estado ajustado de la retícula, incluso cuando se borra a `None`. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Cambió la lista de Overlays, las anclas, el estilo, el texto, el bloqueo o la visibilidad. La carga útil es una copia de todos los Overlay, incluidos los ocultos y bloqueados, en el orden de dibujo. Los cambios solo de selección o solo de herramienta activa no lo disparan. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` | Cambió la selección principal o múltiple, incluida la deselección. `selected_overlays` está ordenado por el orden de dibujo; `selected_overlay` es el id principal. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | Cambió la herramienta de dibujo activa, incluido el regreso al modo de selección (`None`). |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | La lista de marcadores cambió realmente mediante `replace_markers` o `clear_markers`. La carga útil es una copia de todos los marcadores en el orden del anfitrión. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | Cambió el estado de vista previa al pasar el puntero o de detalle fijado, incluido cuando se borra y cuando la navegación por teclado `PreviousMarker`/`NextMarker` selecciona un marcador activo. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | El estado de suscripción en tiempo real cambió realmente: inicio o detención, éxito o fallo de la suscripción, cierre del canal o limpieza automática por una carga, cambio o reemplazo de datos. Se emite una sola vez por cada cambio real de estado. |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | La disposición configurada de paneles cambió realmente. Compara el número y orden de paneles, `id`, `kind` y `height_ratio` de cada panel, y el panel maximizado; los cambios solo en `y_axes` o `indicators` no lo disparan. `panes` es la disposición configurada completa incluso mientras un panel está maximizado, y `maximized` informa por separado del panel maximizado temporal. |
| `HistoryChanged` | `{ can_undo: bool, can_redo: bool, undo_depth: usize, redo_depth: usize }` | La disponibilidad del historial de edición de Overlays o la profundidad de las pilas cambió tras una edición, deshacer, rehacer, borrado o restauración del espacio de trabajo. Los bits de capacidad solo informan de pilas no vacías y no incluyen puertas transitorias como un diálogo de parámetros, una edición de texto o un gesto de puntero. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | Una acción de zoom o desplazamiento cambió realmente el viewport horizontal. Se despacha después de los eventos de estado (después de `VisibleRangeChanged`), un evento por acción. `ViewportActionKind` es `{ Zoom, Scroll }`. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | El usuario hace clic izquierdo en una vela del panel principal: la pulsación y la liberación deben golpear el mismo hueco de vela principal y el mismo panel dentro de `DRAG_START_THRESHOLD_PX` (3 px lógicos). `data_index` incluye una barra en formación y `bar` coincide con la `Series` actual al momento del evento. Las zonas vacías, los ejes, otros paneles, los impactos de leyenda/Overlay/marcador/barra de herramientas/diálogo/popup, un separador y una herramienta o sesión de Overlay activa no emiten nada. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | El usuario terminó de arrastrar un separador de panel (soltar el ratón, salir del ratón que termina el arrastre o perder el foco). Se emite exactamente una vez por arrastre; `divider_index` coincide con `resizing_divider()` y `left` / `right` son los ids de los paneles adyacentes al inicio del arrastre. No se emite `PanesChanged` durante el arrastre; al final, `PanesChanged` va primero solo si una proporción cambió realmente, luego `PaneDividerDragged`. |
| `CustomHotkey` | `{ id: SmolStr }` | Combinación `CustomHotkeyBinding` (`with_custom_binding`) coincidente, fuera del consumo de modal/`with_binding`. Despachada por separado; fuera del lote de instantáneas de estado. |
| `OverlayTextEditRequested` | `{ overlay: OverlayId, current_text: String }` | La ruta de recuperación de edición de texto con modal del anfitrión entró en edición para un Overlay textual existente, visible y desbloqueado (`begin_overlay_text_edit` o doble clic). La vista espera a que el anfitrión llame a `commit_overlay_text_edit` o `cancel_overlay_text_edit` y no crea un editor en línea. |
| `OverlayTextEditClosed` | `{ overlay: OverlayId, committed: bool }` | Terminó una sesión de edición de texto. `committed: true` solo tras una confirmación correcta que cambió el texto; cancelar, confirmar sin cambios, Escape, clic fuera, eliminar/ocultar/bloquear el objeto y restaurar el espacio de trabajo emiten `committed: false`. Se emite siempre exactamente una vez por sesión, después de los eventos de estado de la misma operación. |

## Orden de despacho y reglas

- El orden fijo del lote de estado es `VisibleRangeChanged` → `CrosshairChanged` → `OverlaysChanged` → `SelectionChanged` → `OverlayToolChanged` → `MarkersChanged` → `MarkerInteractionChanged` → `RealtimeStatusChanged` → `PanesChanged` → `HistoryChanged`.
- `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `OverlayTextEditRequested` y `OverlayTextEditClosed` son eventos de acción añadidos después de los eventos de estado de la misma operación (para una confirmación: `HistoryChanged` y `OverlaysChanged`, luego `OverlayTextEditClosed { committed: true }`). `CustomHotkey` se emite por separado cuando coincide un atajo `with_custom_binding`.
- Un arrastre de separador no emite ningún `PanesChanged` durante el arrastre. Al soltar el usuario, salir del ratón que termina el arrastre o perder el foco, emite primero `PanesChanged` si una proporción cambió realmente y luego exactamente un `PaneDividerDragged`; soltar sin movimiento emite solo `PaneDividerDragged`. Un final o cancelación programáticos termina el arrastre sin `PaneDividerDragged`.
- Mientras una edición de texto espera al anfitrión, Escape y el clic fuera cancelan y emiten un `OverlayTextEditClosed { committed: false }`; la pérdida de foco mantiene el estado de edición para que el modal del anfitrión pueda confirmar o cancelar, y los demás gestos quedan bloqueados. Eliminar, ocultar o bloquear el objeto cancela la edición en el mismo lote que el `OverlaysChanged`/`SelectionChanged` resultante. Una restauración correcta del espacio de trabajo borra el historial de edición y emite `HistoryChanged`, `OverlaysChanged`/`SelectionChanged` según corresponda y luego `OverlayTextEditClosed { committed: false }` si había una edición pendiente. Una restauración fallida no cambia nada ni emite nada.
- El despacho es síncrono y difunde en orden de registro de oyentes tanto a las suscripciones de `subscribe_chart_events` como a los manejadores de `ChartEventListener`, incluido `CustomHotkey`.
- Los callbacks deben volver rápido y no deben modificar la vista actual de forma síncrona ni provocar una actualización reentrante de la misma entidad.
- La instantánea de eventos solo guarda la revisión de marcadores y los ids de marcador con foco/activo, por lo que un anfitrión que nunca llamó a `replace_markers` no recibe eventos de marcadores.

## Marcadores, navegación por teclado y vistas vinculadas

- 0.8.0 conserva las mismas 16 variantes de `ChartEvent`. `MarkersChanged` transporta los valores `ChartMarker` completos, por lo que su carga útil incluye el nuevo campo `pane` y `style` `{ color, shape }`; no existe ningún tipo de evento de marcador nuevo.
- La navegación de marcadores por teclado (`HotkeyAction::PreviousMarker` / `NextMarker`, predeterminadas `[`/`]`) selecciona un marcador activo, borra el estado de puntero y emite exactamente un `MarkerInteractionChanged` a través de la ruta normal del lote de estado. Nunca emite `MarkersChanged`, `SelectionChanged`, `ViewportAction` ni `HistoryChanged`; si no hay un destino navegable, la tecla no se consume y no se emite nada. Los marcadores sin `MarkerDetail` nunca son destinos de navegación.
- Un `ChartLinkGroup` no añade ninguna variante de evento. Tras un cambio local del viewport o de la retícula, la vista de origen termina su propia actualización de estado y emite primero sus propios eventos; los pares del grupo aplican entonces el estado vinculado a través de su ruta interna normal y cada uno emite sus propios eventos `VisibleRangeChanged` / `CrosshairChanged` existentes exactamente igual que para un cambio local (los cambios de viewport y retícula de una ronda vinculada se fusionan en un solo lote de estado, con `VisibleRangeChanged` antes que `CrosshairChanged`). La aplicación vinculada nunca emite `ViewportAction`, nunca reenvía al origen y nunca desencadena un bucle de retroalimentación.
- El estado vinculado no viaja en las cargas de eventos: `ChartLinkGroup` es un handle del lado del anfitrión (no se serializa, no está en `workspace_store` ni forma parte de `ChartEvent`). Los eventos de un par se despachan de forma síncrona durante la operación del origen, por lo que se aplica la regla existente: un callback no debe modificar la vista de forma síncrona ni provocar una actualización reentrante de la misma entidad.
- La TUI no tiene navegación de marcadores por `HotkeyAction` ni `ChartLinkGroup`; ninguno de los dos mecanismos cambia el conjunto de eventos del renderizador de terminal.

## Listeners y suscripciones

`ChartEventListener` es una tabla de callbacks clonable. Los clones comparten la misma tabla, por lo que añadir o eliminar manejadores en un clon afecta a la copia instalada en una vista. La excepción es `with_handler`: construye un nuevo listener que contiene solo ese manejador y deja intactos el listener original y sus clones.

| Método | Comportamiento |
|---|---|
| `ChartEventListener::new()` | Crea un listener vacío que no recibe eventos. |
| `with_handler(handler)` | Devuelve un nuevo listener que contiene solo este manejador; el listener original y sus clones no se modifican. |
| `add_handler(handler)` | Añade un callback `Fn(&ChartEvent) + Send + Sync` y devuelve su `ChartEventSubscriptionId`. Registrar el mismo callback dos veces produce ids distintos y lo llama dos veces. |
| `remove_handler(id)` | Elimina un callback; devuelve `false` para un id desconocido o ya eliminado. |
| `clear_handlers()` | Elimina todos los callbacks y devuelve cuántos se eliminaron. Los ids de suscripción siguen siendo monótonos y nunca se reutilizan. |
| `handler_count()` | Número de callbacks registrados actualmente. |
| `has_handler()` | Si hay al menos un callback registrado. |
| `dispatch(&ChartEvent)` | Despacha un evento de forma síncrona a la instantánea de callbacks; no hace nada para un listener vacío. |

La vista envuelve estas primitivas con API de suscripción que también mantienen la línea base de eventos:

| Método de la vista | Comportamiento |
|---|---|
| `event_listener()` | Devuelve una referencia al listener actual. |
| `set_event_listener(listener)` | Instala, reemplaza o borra el listener. Devuelve `false` cuando ya está instalada la misma tabla compartida o un listener igualmente vacío. Un listener no vacío recién instalado comienza con el estado actual como línea base. |
| `subscribe_chart_events(handler)` | Añade un callback al listener de la vista y devuelve su `ChartEventSubscriptionId`. El primer callback instala la línea base en ese momento. |
| `unsubscribe_chart_events(id)` | Elimina una suscripción; devuelve `false` para un id desconocido. Eliminar el último callback descarta la línea base. |
| `clear_chart_event_subscriptions()` | Elimina todos los callbacks de la vista y devuelve cuántos se eliminaron. La línea base se descarta. |
| `chart_event_subscription_count()` | Número de callbacks registrados actualmente en la vista. |

- Instalar un listener o añadir la primera suscripción usa el estado actual como línea base. Los cambios históricos no se reproducen.
- Eliminar el último callback descarta la línea base. La siguiente suscripción parte del estado en ese momento y no emite los cambios ocurridos durante el hueco.
- Para añadir o eliminar de forma dinámica, prefiera las API de suscripción de la vista en lugar de mutar el listener compartido devuelto por `event_listener()`, porque esto último omite el restablecimiento de la línea base.
- Los ids de suscripción los asigna el listener de forma monótona, nunca se reutilizan tras eliminarse y solo tienen sentido para el listener que los emitió.

```rust
let subscription = view.subscribe_chart_events(|event| {
    match event {
        ChartEvent::CrosshairChanged { .. } => {
            // Read public chart state; do not mutate the view inside the callback.
        }
        ChartEvent::HistoryChanged { can_undo, .. } => {
            println!("can undo: {can_undo}");
        }
        ChartEvent::OverlayTextEditRequested { overlay, current_text } => {
            // Open the host modal with current_text and later call commit/cancel.
            println!("edit {overlay:?}: {current_text}");
        }
        ChartEvent::CustomHotkey { id } => {
            // Standalone application hotkey event; id is a SmolStr.
            println!("custom hotkey: {id}");
        }
        _ => {} // ChartEvent is #[non_exhaustive]; keep a wildcard arm outside its crate.
    }
});

view.unsubscribe_chart_events(subscription);
```

## Límites

- `ChartEvent` tiene 16 variantes, sin cambios en 0.8.0: diez tipos del lote de estado, tres eventos de gesto/acción (`ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`), `CustomHotkey` y los dos eventos de edición de texto con modal del anfitrión. No hay un dominio separado para interacciones más finas, cambios de tema, actualizaciones de indicadores, navegación de marcadores, estado de vistas vinculadas o pertenencia a un grupo de vinculación.
- No se admiten prioridades, filtros condicionales, debounce ni colas asíncronas; los callbacks se ejecutan de forma síncrona en la llamada emisora.
- No hay suscripción comodín: un callback recibe todos los eventos y debe casar las variantes que le interesan.
- Las cargas útiles de los eventos contienen solo valores de estado público; no exponen la vista, la escena ni manejadores mutables.
- Los callbacks no deben modificar la vista ni provocar actualizaciones reentrantes de forma síncrona; programe ese trabajo para un fotograma posterior.

## Relacionado

- [Integración](embedding.md) — montar una vista, conectar un listener de eventos y cablear el estado del anfitrión.
- [Marcadores de eventos](markers.md) — datos de marcadores, paneles, formas, navegación por teclado y las dos variantes de evento de marcadores.
- [Dibujo y Overlays](overlays.md) — operaciones de Overlay que disparan `OverlaysChanged`, `SelectionChanged`, `HistoryChanged`, `OverlayTextEditRequested` y `OverlayTextEditClosed`.
- [Referencia de la API de View](api-view.md) — los métodos de suscripción a eventos en la referencia agrupada de la vista.
