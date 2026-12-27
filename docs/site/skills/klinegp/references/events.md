# Events

KLineGP notifies host code about public state changes through eight `ChartEvent` variants. Events carry only the changed state values, never an entity or a mutable reference. Dispatch is synchronous and happens after the view has applied the change, so callbacks observe a consistent snapshot of the public state.

## Event model

- A `ChartEvent` payload contains only public state values. It carries no GPUI entity, no mutable reference and no closure handle.
- One operation may produce several events (for example, adding an Overlay can change both the list and the selection). They are dispatched in a fixed order.
- When no listener callback is registered, the view performs no snapshot and no comparison, so there is no overhead on the idle path.
- Events are emitted only after a real change; setting an equal value is a no-op and dispatches nothing.

## Events

| Variant | Payload | When it fires |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | The viewport, auto-follow flag, main visible range or series length changed. `range` is the visible range of `PaneId(0)` including overscan and is `None` before layout; `bar_count` includes a forming bar. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | The snapped crosshair state changed, including when it is cleared to `None`. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Overlay list, anchors, style, lock or visibility changed. The payload is a copy of every Overlay including hidden and locked ones, in host order. Selection-only or active-tool-only changes do not fire it. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId> }` | The selected Overlay changed, including deselection. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | The active drawing tool changed, including returning to selection mode (`None`). |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | The marker list actually changed through `replace_markers` or `clear_markers`. The payload is a copy of all markers in host order. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | The hovered preview or pinned detail state changed, including when it is cleared. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | The realtime subscription status actually changed: start or stop, subscription success or failure, channel closure, or automatic cleanup by a load, switch or data replacement. Fires once per actual status change. |

## Dispatch order and rules

- The fixed order is `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`.
- The relative order of the original five events is unchanged. The two marker events are appended after `OverlayToolChanged`, first `MarkersChanged` and then `MarkerInteractionChanged`.
- `RealtimeStatusChanged` is appended after the existing seven event kinds and fires only when `RealtimeStatus` actually changes (including failures and channel closure). A batch of realtime updates drained from a subscription is applied in arrival order and emits its events once at the end of the batch, not once per update.
- Dispatch is a synchronous broadcast in registration order. Handlers are collected into a snapshot when dispatch starts, so callbacks added or removed during a callback do not affect the current round.
- Callbacks should return quickly and must not synchronously modify the current view or trigger a re-entrant update of the same entity.
- The event snapshot stores only the marker revision and the hovered/active marker ids, so a host that never called `replace_markers` receives no marker events.

## Listeners and subscriptions

`ChartEventListener` is a cloneable callback table. Clones share the same table, so adding or removing handlers on a clone affects the copy installed on a view. `with_handler` is the exception: it builds a new listener containing only that handler and leaves the original listener and its clones untouched.

| Method | Behaviour |
|---|---|
| `ChartEventListener::new()` | Creates an empty listener that receives no events. |
| `with_handler(handler)` | Returns a new listener containing only this handler; the original listener and its clones are not modified. |
| `add_handler(handler)` | Appends one `Fn(&ChartEvent) + Send + Sync` callback and returns its `ChartEventSubscriptionId`. Registering the same callback twice yields different ids and calls it twice. |
| `remove_handler(id)` | Removes one callback; returns `false` for an unknown or already removed id. |
| `clear_handlers()` | Removes every callback and returns how many were removed. Subscription ids stay monotonic and are never reused. |
| `handler_count()` | Number of callbacks currently registered. |
| `has_handler()` | Whether at least one callback is registered. |
| `dispatch(&ChartEvent)` | Synchronously dispatches one event to the snapshot of callbacks; a no-op for an empty listener. |

The view wraps these primitives with subscription APIs that also maintain the event baseline:

| View method | Behaviour |
|---|---|
| `event_listener()` | Returns a reference to the current listener. |
| `set_event_listener(listener)` | Installs, replaces or clears the listener. Returns `false` when the same shared table or an equally empty listener is already installed. A newly installed non-empty listener starts from the current state as its baseline. |
| `subscribe_chart_events(handler)` | Appends one callback to the view's listener and returns its `ChartEventSubscriptionId`. The first callback installs the baseline at that moment. |
| `unsubscribe_chart_events(id)` | Removes one subscription; returns `false` for an unknown id. Removing the last callback discards the baseline. |
| `clear_chart_event_subscriptions()` | Removes all callbacks from the view and returns how many were removed. The baseline is discarded. |
| `chart_event_subscription_count()` | Number of callbacks currently registered on the view. |

- Installing a listener or adding the first subscription uses the current state as the baseline. Historical changes are not replayed.
- Removing the last callback discards the baseline. The next subscription starts from the state at that moment and does not emit changes that happened during the gap.
- For dynamic add/remove, prefer the view subscription APIs over mutating the shared listener returned by `event_listener()`, because the latter bypasses baseline resetting.
- Subscription ids are allocated monotonically by the listener, are never reused after removal, and are only meaningful for the listener that issued them.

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

## Limits

- There are only eight state event kinds. There is no separate domain for finer interactions, theme changes or indicator updates.
- No priorities, conditional filters, debouncing or asynchronous queues are supported; callbacks run synchronously on the emitting call.
- There is no wildcard subscription: a callback receives every event and must match the variants it cares about.
- Event payloads contain public state values only; they do not expose the view, the scene or mutable handles.
- Callbacks must not modify the view or trigger re-entrant updates synchronously; schedule such work for a later frame instead.

## Related

- [Embedding](https://pengwow.github.io/KLineGP/guide/embedding.html) — mount a view, connect an event listener and wire host state.
- [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) — marker data, interaction and the two marker event variants.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — Overlay operations that drive `OverlaysChanged`, `SelectionChanged` and `OverlayToolChanged`.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — the event subscription methods in the grouped view reference.

---

Source: https://pengwow.github.io/KLineGP/guide/events.html
