---
title: Eventos
description: Las ocho variantes de ChartEvent, orden fijo de despacho, ChartEventListener y semántica de línea base de las suscripciones dinámicas.
---

# Eventos

KLineGP notifica al código del anfitrión los cambios de estado público mediante ocho variantes de `ChartEvent`. Los eventos transportan solo los valores de estado cambiados, nunca una entidad ni una referencia mutable. El despacho es síncrono y ocurre después de que la vista haya aplicado el cambio, de modo que los callbacks observan una instantánea coherente del estado público.

## Modelo de eventos

- La carga útil de un `ChartEvent` contiene solo valores de estado público. No transporta ninguna entidad de GPUI, ninguna referencia mutable ni ningún identificador de closure.
- Una operación puede producir varios eventos (por ejemplo, añadir un Overlay puede cambiar tanto la lista como la selección). Se despachan en un orden fijo.
- Cuando no hay ningún callback de listener registrado, la vista no realiza instantánea ni comparación, por lo que no hay sobrecarga en la ruta inactiva.
- Los eventos solo se emiten tras un cambio real; establecer un valor igual no hace nada y no despacha nada.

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

## Orden de despacho y reglas

- El orden fijo es `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`.
- El orden relativo de los cinco eventos originales no cambia. Los dos eventos de marcadores se añaden después de `OverlayToolChanged`, primero `MarkersChanged` y después `MarkerInteractionChanged`.
- `RealtimeStatusChanged` se añade después de los siete tipos de evento existentes y solo se emite cuando `RealtimeStatus` cambia realmente (incluidos fallos y cierre del canal). Un lote de actualizaciones en tiempo real drenado de una suscripción se aplica en orden de llegada y emite sus eventos una sola vez al final del lote, no una vez por actualización.
- El despacho es una difusión síncrona en orden de registro. Los manejadores se recopilan en una instantánea al comenzar el despacho, por lo que los callbacks añadidos o eliminados durante un callback no afectan a la ronda actual.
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
use klinegp::ChartEvent;

let subscription = chart.update(cx, |view, _cx| {
    view.subscribe_chart_events(|event| {
        if let ChartEvent::VisibleRangeChanged {
            bar_count,
            auto_follow,
            ..
        } = event
        {
            println!("visible bars: {bar_count}, auto-follow: {auto_follow}");
        }
    })
});

// Later, remove only that callback again; removing the last one drops the baseline.
chart.update(cx, |view, _cx| {
    view.unsubscribe_chart_events(subscription)
});
```

## Límites

- Solo existen ocho tipos de eventos de estado. No hay un dominio separado para interacciones más finas, cambios de tema o actualizaciones de indicadores.
- No se admiten prioridades, filtros condicionales, debounce ni colas asíncronas; los callbacks se ejecutan de forma síncrona en la llamada emisora.
- No hay suscripción comodín: un callback recibe todos los eventos y debe filtrar las variantes que le interesan.
- Las cargas útiles de los eventos contienen solo valores de estado público; no exponen la vista, la escena ni manejadores mutables.
- Los callbacks no deben modificar la vista ni provocar actualizaciones reentrantes de forma síncrona; programe ese trabajo para un fotograma posterior.

## Relacionado

- [Integración](embedding.md) — montar una vista, conectar un listener de eventos y cablear el estado del anfitrión.
- [Marcadores de eventos](markers.md) — datos de marcadores, interacción y las dos variantes de evento de marcadores.
- [Dibujo y Overlays](overlays.md) — operaciones de Overlay que disparan `OverlaysChanged`, `SelectionChanged` y `OverlayToolChanged`.
- [Referencia de la API de View](api-view.md) — los métodos de suscripción a eventos en la referencia agrupada de la vista.
