---
title: Eventos
description: Las 13 variantes de ChartEvent (doce eventos del lote de estado más CustomHotkey), orden fijo de despacho, ChartEventListener y semántica de línea base de las suscripciones dinámicas.
---

# Eventos

KLineGP notifica al código del anfitrión mediante 13 variantes de `ChartEvent`. Doce comunican cambios de estado público y forman el lote de estado de orden fijo, despachado de forma síncrona tras aplicar el cambio para que las callbacks vean una instantánea coherente. La 13.ª, `CustomHotkey { id: SmolStr }`, es un evento de acción despachado por separado cuando coincide un atajo personalizado. Los eventos solo llevan valores públicos, nunca una entidad ni una referencia mutable. `ChartEvent` es `#[non_exhaustive]`, así que todo `match` fuera de su crate debe incluir una rama `_`.

## Modelo de eventos

- La carga de un `ChartEvent` solo contiene valores públicos: valores de estado cambiados en eventos de estado, o el `id` de acción de la vinculación (`SmolStr`, reexportado por `klinegp` y `klinegp-gpui`) en `CustomHotkey`. Nunca contiene un `KLineChartView`, handle de entidad ni referencia mutable.
- Una operación puede producir varios eventos (por ejemplo, añadir un Overlay puede cambiar tanto la lista como la selección). Se despachan en un orden fijo.
- Cuando no hay ningún callback de listener registrado, la vista no realiza instantánea ni comparación, por lo que no hay sobrecarga en la ruta inactiva.
- Los eventos del lote de estado solo se emiten tras un cambio real: asignar un valor igual o lanzar una petición sin cambio (`ToggleFullscreen` dentro de una ventana de escritorio, `RedrawCanvas` fuera de web) no produce eventos. `CustomHotkey` es una notificación de acción pura y se emite en cada pulsación coincidente sin comparar instantáneas.

## Eventos

| Variante | Carga útil | Cuándo se dispara |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | Cambiaron el viewport, la marca de seguimiento automático, el rango visible principal o la longitud de la serie. `range` es el rango visible de `PaneId(0)` incluyendo el overscan y es `None` antes del diseño; `bar_count` incluye una barra en formación. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | Cambió el estado ajustado de la retícula, incluso cuando se borra a `None`. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Cambió la lista de Overlays, las anclas, el estilo, el bloqueo o la visibilidad. La carga útil es una copia de todos los Overlay, incluidos los ocultos y bloqueados, en el orden del anfitrión. Los cambios solo de selección o solo de herramienta activa no lo disparan. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId> }` | Cambió el Overlay seleccionado, incluida la deselección. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | Cambió la herramienta de dibujo activa, incluido el regreso al modo de selección (`None`). |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | La lista de marcadores cambió realmente mediante `replace_markers` o `clear_markers`. La carga útil es una copia de todos los marcadores en el orden del anfitrión. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | Cambió el estado de vista previa al pasar el puntero o de detalle fijado, incluido cuando se borra. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | El estado de suscripción en tiempo real cambió realmente: inicio o detención, éxito o fallo de la suscripción, cierre del canal de actualizaciones o limpieza automática por una carga, cambio o reemplazo de datos. Se emite una sola vez por cada cambio real de estado. |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | La disposición configurada de paneles cambió realmente. Compara el número y orden de paneles, `id`, `kind` y `height_ratio` de cada panel, y el panel maximizado; los cambios solo en `y_axes` o `indicators` no lo disparan. `panes` es la disposición configurada completa incluso mientras un panel está maximizado, y `maximized` informa por separado del panel maximizado temporal. Se dispara por `create_indicator_pane` / `create_registered_indicator_pane`, `set_pane_height_ratio` con éxito, `remove_indicator` (incluida la eliminación automática de un panel de indicador), `remove_pane`, `set_pane_maximized`, y al final de un arrastre de separador cuando una proporción cambió realmente. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | Una acción de zoom o desplazamiento cambió realmente el viewport horizontal. Se despacha después de los eventos de estado (después de `VisibleRangeChanged`), un evento por acción. `ViewportActionKind` es `{ Zoom, Scroll }`: el zoom con rueda es `Zoom` en el panel visible golpeado por el puntero; las teclas `Plus`/`Minus` son `Zoom` y las flechas izquierda/derecha / `PageUp` / `PageDown` / `Home` / `End` son `Scroll` en el primer panel visible de la disposición efectiva; el arrastre izquierdo para desplazar es `Scroll` en el panel donde se pulsó el botón, aunque el puntero cruce paneles (si falta, recurre al panel golpeado); el programático `zoom_at_*` es `Zoom` y `scroll_*` / `scroll_to_real_time` es `Scroll` en el panel indicado o el primer panel visible de la disposición efectiva. `set_viewport` nunca lo dispara; las no-ops, objetivos inválidos, interruptores desactivados y entradas fuera del trazado no disparan nada; un cambio solo de `auto_follow` no es una acción de viewport. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | El usuario hace clic izquierdo en una vela del panel principal: el panel de precio principal debe estar visible, la pulsación y la liberación deben golpear el mismo hueco de vela principal y el mismo panel, y el puntero no debe moverse más de `DRAG_START_THRESHOLD_PX` (3 px lógicos). `data_index` es el índice de hueco de vela redondeado en `[0, len)` sin limitarlo y incluye una barra en formación; `bar` se lee de la `Series` actual al momento del evento y coincide con `Series::get(data_index)`. Las zonas vacías, el relleno derecho, el eje de precios, otros paneles, los impactos de leyenda, los impactos de Overlay, una herramienta o sesión de Overlay activa, las burbujas de marcadores, la barra de herramientas de Overlay, el diálogo de parámetros de indicador, el menú agrupado, el panel de estilo y sus popups, el banner de reintento, los separadores, un marcador activo y un panel principal oculto no disparan nada. El zoom o el desplazamiento desactivados no suprimen la notificación de clic. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | El usuario terminó de arrastrar un separador de panel (soltar el ratón, salir del ratón que termina el arrastre o perder el foco). Se emite exactamente una vez por arrastre; `divider_index` coincide con `resizing_divider()` y `left` / `right` son los ids de los paneles adyacentes al inicio del arrastre. No se emite `PanesChanged` durante el arrastre; al final, `PanesChanged` va primero solo si una proporción cambió realmente, luego `PaneDividerDragged`. Soltar sin movimiento emite solo `PaneDividerDragged`; un final o cancelación programáticos no lo emiten. |
| `CustomHotkey` | `{ id: SmolStr }` | Combinación `CustomHotkeyBinding` (`with_custom_binding`) coincidente (no consumida por UI modal ni `with_binding`). Despachada aparte; fuera del lote de instantáneas. |

## Orden de despacho y reglas

- El orden fijo del lote de estado es `VisibleRangeChanged` → `CrosshairChanged` → `PriceScaleChanged` → `VisibleBarsChanged` → `OverlaysChanged` → `MarkersChanged` → `IndicatorReplaced` → `IndicatorRemoved` → `PaneDividerDragged` → `SelectionChanged` → `CrosshairClickChanged` (sin cambios para el lote). En la declaración del enum, `CustomHotkey` se añade justo tras `PaneDividerDragged` como variante 13.ª; se despacha por separado y nunca entra en ese orden de instantáneas.
- El orden relativo de los cinco eventos originales no cambia. Los dos eventos de marcadores se añaden después de `OverlayToolChanged`, primero `MarkersChanged` y después `MarkerInteractionChanged`.
- `RealtimeStatusChanged` se añade después de los siete tipos de evento existentes y solo se emite cuando `RealtimeStatus` cambia realmente (incluidos fallos y cierre del canal). Un lote de actualizaciones en tiempo real drenado de una suscripción se aplica en orden de llegada y emite sus eventos una sola vez al final del lote, no una vez por actualización.
- `PanesChanged` se añade después de `RealtimeStatusChanged`. Compara el número y orden de paneles de la disposición completa, el id, kind y `height_ratio` de cada panel, y el panel maximizado, ignorando los cambios solo en `y_axes` e `indicators`. Su carga útil es la disposición configurada completa, incluso en modo maximizado, y `maximized` se informa por separado.
`ViewportAction`, `CandleBarClicked` y `PaneDividerDragged` son eventos de acción colocados tras todos los eventos de estado en el lote de instantáneas. `CustomHotkey` también es una notificación de acción y no un diff de estado, y se emite al instante cuando coincide un atajo `with_custom_binding` (tras las comprobaciones integradas/modales y `with_binding`).
- Un arrastre de separador no emite ningún `PanesChanged` durante el arrastre. Al soltar, salir del ratón que termina el arrastre o perder el foco, emite primero `PanesChanged` si una proporción cambió realmente y luego exactamente un `PaneDividerDragged`; soltar sin movimiento emite solo `PaneDividerDragged`. Un final o cancelación programáticos termina el arrastre sin `PaneDividerDragged`.
- `CandleBarClicked` solo se emite tras un clic izquierdo que pasa las comprobaciones de umbral y mismo hueco y golpea el panel de precio principal visible; `data_index` incluye la barra en formación y `bar` coincide con la serie actual al momento del evento. No se añade una nueva API pública para las notificaciones de clic y viewport.
El despacho es síncrono y difunde en orden de registro de oyentes tanto a suscripciones `subscribe_chart_events` como a `ChartEventListener::on_chart_event` (vía `set_config_view_callback`), incluido `CustomHotkey`.
- Los callbacks deben volver rápido y no deben modificar la vista actual de forma síncrona ni provocar una actualización reentrante de la misma entidad.
- La instantánea de eventos solo guarda la revisión de marcadores y los ids de marcador con foco/activo, por lo que un anfitrión que nunca llamó a `replace_markers` no recibe eventos de marcadores.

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
        ChartEvent::CrosshairChanged => {
            // Read public chart state; do not mutate the view inside the callback.
        }
        ChartEvent::PaneDividerDragged { pane_id, split_ratio } => {
            println!("pane {pane_id} split -> {split_ratio:.3}");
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

- `ChartEvent` tiene 13 variantes: doce tipos del lote de estado más `CustomHotkey` para atajos de la aplicación. No hay un dominio separado para interacciones más finas, cambios de tema o actualizaciones de indicadores.
- No se admiten prioridades, filtros condicionales, debounce ni colas asíncronas; los callbacks se ejecutan de forma síncrona en la llamada emisora.
- No hay suscripción comodín: un callback recibe todos los eventos y debe filtrar las variantes que le interesan.
- Las cargas útiles de los eventos contienen solo valores de estado público; no exponen la vista, la escena ni manejadores mutables.
- Los callbacks no deben modificar la vista ni provocar actualizaciones reentrantes de forma síncrona; programe ese trabajo para un fotograma posterior.

## Relacionado

- [Integración](embedding.md) — montar una vista, conectar un listener de eventos y cablear el estado del anfitrión.
- [Marcadores de eventos](markers.md) — datos de marcadores, interacción y las dos variantes de evento de marcadores.
- [Dibujo y Overlays](overlays.md) — operaciones de Overlay que disparan `OverlaysChanged`, `SelectionChanged` y `OverlayToolChanged`.
- [Referencia de la API de View](api-view.md) — los métodos de suscripción a eventos en la referencia agrupada de la vista.
