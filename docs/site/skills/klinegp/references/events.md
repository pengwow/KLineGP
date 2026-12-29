# Events

KLineGP notifies host code through 13 `ChartEvent` variants. Twelve of them report public state changes and form the fixed-order state batch, dispatched synchronously after the view applies a change so callbacks observe a consistent snapshot of public state. The 13th variant, `CustomHotkey { id: SmolStr }`, is an action event dispatched standalone when a custom hotkey binding matches. Events carry only public values, never an entity or a mutable reference. `ChartEvent` is `#[non_exhaustive]`, so `match` outside its defining crate must include a `_` fallback arm.

## Event model

- A `ChartEvent` payload contains only public values: changed state values for state events, or the binding action `id` (`SmolStr`, re-exported by `klinegp` and `klinegp-gpui`) for `CustomHotkey`. It never contains a `KLineChartView`, entity handle or mutable reference.
- One operation may produce several events (for example, adding an Overlay can change both the list and the selection). They are dispatched in a fixed order.
- When no listener callback is registered, the view performs no snapshot and no comparison, so there is no overhead on the idle path.
- State-batch events are emitted only after a real change: setting an equal value or making a non-changing request (`ToggleFullscreen` inside a desktop window, `RedrawCanvas` in a non-web build) produces no events. `CustomHotkey` is a pure action notification and is emitted on each matching custom hotkey press without comparing state snapshots.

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
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | The configured pane layout actually changed. It compares the pane count and order, each pane's `id`, `kind` and `height_ratio`, and the maximized pane; changing only `y_axes` or `indicators` does not fire it. `panes` is the full configured layout even while a pane is maximized, and `maximized` reports the temporary maximized pane separately. Fired by `create_indicator_pane` / `create_registered_indicator_pane`, `set_pane_height_ratio` on success, `remove_indicator` (including auto-removing an indicator pane), `remove_pane`, `set_pane_maximized`, and at the end of a divider drag when a ratio actually changed. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | A zoom or scroll action actually changed the horizontal viewport. Dispatched after state events (after `VisibleRangeChanged`), one event per action. `ViewportActionKind` is `{ Zoom, Scroll }`: wheel zoom is `Zoom` on the pointer-hit visible pane; keyboard `Plus`/`Minus` is `Zoom` and Left/Right arrows / `PageUp` / `PageDown` / `Home` / `End` are `Scroll` on the first visible pane of the effective layout; a left-drag pan is `Scroll` on the pane where the button went down, even if the pointer crosses panes (falling back to the hit pane); programmatic `zoom_at_*` is `Zoom` and `scroll_*` / `scroll_to_real_time` is `Scroll` on the given pane or the first visible pane of the effective layout. `set_viewport` never emits it; no-ops, invalid targets, disabled switches and outside-plot input emit nothing; an auto-follow-only change is not a viewport action. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | The user left-clicks a main-pane candle: the main price pane must be visible, press and release must hit the same main-pane candle slot and pane, and the pointer must move at most `DRAG_START_THRESHOLD_PX` (3 logical px). `data_index` is the rounded bar-slot index in `[0, len)` without clamping and includes a forming bar; `bar` is read from the current `Series` at event time and matches `Series::get(data_index)`. Blank areas, right padding, the price axis, other panes, legend hits, Overlay hits, an active Overlay tool or session, marker bubbles, the Overlay toolbar, the indicator parameter dialog, the grouped menu, style panel and their popups, the retry banner, dividers, an active marker and a hidden main pane emit nothing. Disabled zoom or scroll does not suppress the click notification. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | The user finished dragging a pane divider (mouse release, mouse exit that ends the drag, or focus loss). Emitted exactly once per drag; `divider_index` matches `resizing_divider()` and `left` / `right` are the adjacent pane ids at drag start. No `PanesChanged` is emitted while dragging; at the end, `PanesChanged` comes first only when a ratio actually changed, then `PaneDividerDragged`. A release with no movement emits only `PaneDividerDragged`; a programmatic end or cancel does not emit it. |
| `CustomHotkey` | `{ id: SmolStr }` | `CustomHotkeyBinding` (`with_custom_binding`) combination matched, outside modal/`with_binding` consumption. Dispatched standalone; not part of the state snapshot batch. |

## Dispatch order and rules

- The fixed state-batch order is `VisibleRangeChanged` → `CrosshairChanged` → `PriceScaleChanged` → `VisibleBarsChanged` → `OverlaysChanged` → `MarkersChanged` → `IndicatorReplaced` → `IndicatorRemoved` → `PaneDividerDragged` → `SelectionChanged` → `CrosshairClickChanged` (unchanged for the state batch). In the enum declaration `CustomHotkey` is appended right after `PaneDividerDragged` as the 13th variant; it is dispatched standalone and never joins this snapshot batch order.
- The relative order of the original five events is unchanged. The two marker events are appended after `OverlayToolChanged`, first `MarkersChanged` and then `MarkerInteractionChanged`.
- `RealtimeStatusChanged` is appended after the existing seven event kinds and fires only when `RealtimeStatus` actually changes (including failures and channel closure). A batch of realtime updates drained from a subscription is applied in arrival order and emits its events once at the end of the batch, not once per update.
- `PanesChanged` is appended after `RealtimeStatusChanged`. It compares the full layout pane count and order, each pane's id, kind and `height_ratio`, and the maximized pane, ignoring `y_axes` and `indicators`-only changes. Its payload is the full configured layout even while maximized, and `maximized` is reported separately.
`ViewportAction`, `CandleBarClicked` and `PaneDividerDragged` are action events appended after all state events in the snapshot batch. `CustomHotkey` is likewise an action notification rather than a state diff, and is emitted immediately when a `with_custom_binding` hotkey matches (after built-in/modal UI and `with_binding` checks).
- A divider drag emits no `PanesChanged` during dragging. On user release, mouse exit that ends the drag, or focus loss, it emits `PanesChanged` first when a ratio actually changed and then exactly one `PaneDividerDragged`; a zero-movement release emits only `PaneDividerDragged`. A programmatic end or cancel ends the drag without `PaneDividerDragged`.
- `CandleBarClicked` is emitted only after a left click that passes the threshold and same-slot checks and hits the visible main price pane; `data_index` includes the forming bar and `bar` matches the current series at event time. No new public API is added for click or viewport notifications.
Dispatch is synchronous and broadcasts in listener registration order to `subscribe_chart_events` subscriptions and to `ChartEventListener::on_chart_event` (via `set_config_view_callback`) alike, including `CustomHotkey`.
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

## Limits

- `ChartEvent` has 13 variants: twelve state-batch event kinds plus `CustomHotkey` for application hotkeys. There is no separate domain for finer interactions, theme changes or indicator updates.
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
