---
title: Events
description: The sixteen ChartEvent variants (ten state-batch events, gesture/action events, CustomHotkey and the two host-modal text-edit events), fixed dispatch order, ChartEventListener and baseline semantics of dynamic subscriptions.
---

# Events

KLineGP notifies host code through 16 `ChartEvent` variants. Ten variants report public state changes and form the fixed-order state batch, dispatched synchronously after the view applies a change so callbacks observe a consistent snapshot. `ViewportAction`, `CandleBarClicked` and `PaneDividerDragged` are gesture/action events appended after state events; `CustomHotkey` is dispatched standalone when a custom hotkey binding matches; `OverlayTextEditRequested` and `OverlayTextEditClosed` close the host-modal text-editing loop. Events carry only public values, never an entity or a mutable reference. `ChartEvent` is `#[non_exhaustive]`, so `match` outside its defining crate must include a `_` fallback arm.

## Event model

- A `ChartEvent` payload contains only public values: changed state values for state events, or the binding action `id` (`SmolStr`, re-exported by `klinegp` and `klinegp-gpui`) for `CustomHotkey`. It never contains a `KLineChartView`, entity handle or mutable reference.
- One operation may produce several events (for example, adding an Overlay can change both the list and the selection). They are dispatched in a fixed order.
- When no listener callback is registered, the view performs no snapshot and no comparison, so there is no overhead on the idle path.
- State-batch events are emitted only after a real change: setting an equal value or making a non-changing request produces no events. Action events (`CustomHotkey`, `OverlayTextEditRequested`, `OverlayTextEditClosed`) are notifications and are emitted on the triggering operation without comparing state snapshots.

## Events

| Variant | Payload | When it fires |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | The viewport, auto-follow flag, main visible range or series length changed. `range` is the visible range of `PaneId(0)` including overscan and is `None` before layout; `bar_count` includes a forming bar. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | The snapped crosshair state changed, including when it is cleared to `None`. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Overlay list, anchors, style, text, lock or visibility changed. The payload is a copy of every Overlay including hidden and locked ones, in draw order. Selection-only or active-tool-only changes do not fire it. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` | The primary or multi-selection changed, including deselection. `selected_overlays` is ordered by draw order; `selected_overlay` is the primary id. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | The active drawing tool changed, including returning to selection mode (`None`). |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | The marker list actually changed through `replace_markers` or `clear_markers`. The payload is a copy of all markers in host order. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | The hovered preview or pinned detail state changed, including when it is cleared and when `PreviousMarker`/`NextMarker` keyboard navigation selects an active marker. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | The realtime subscription status actually changed: start or stop, subscription success or failure, channel closure, or automatic cleanup by a load, switch or data replacement. Fires once per actual status change. |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | The configured pane layout actually changed. It compares the pane count and order, each pane's `id`, `kind` and `height_ratio`, and the maximized pane; changing only `y_axes` or `indicators` does not fire it. `panes` is the full configured layout even while a pane is maximized, and `maximized` reports the temporary maximized pane separately. |
| `HistoryChanged` | `{ can_undo: bool, can_redo: bool, undo_depth: usize, redo_depth: usize }` | Overlay edit history availability or stack depth changed after an edit, undo, redo, clear or workspace restore. Capability bits only report non-empty stacks and do not include transient gates such as a parameter dialog, text edit or pointer gesture. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | A zoom or scroll action actually changed the horizontal viewport. Dispatched after state events (after `VisibleRangeChanged`), one event per action. `ViewportActionKind` is `{ Zoom, Scroll }`. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | The user left-clicks a main-pane candle: press and release must hit the same main-pane candle slot and pane within `DRAG_START_THRESHOLD_PX` (3 logical px). `data_index` includes a forming bar and `bar` matches the current `Series` at event time. Blank areas, axes, other panes, legend/Overlay/marker/toolbar/dialog/popup hits, a divider and an active Overlay tool or session emit nothing. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | The user finished dragging a pane divider (mouse release, mouse exit that ends the drag, or focus loss). Emitted exactly once per drag; `divider_index` matches `resizing_divider()` and `left` / `right` are the adjacent pane ids at drag start. No `PanesChanged` is emitted while dragging; at the end, `PanesChanged` comes first only when a ratio actually changed, then `PaneDividerDragged`. |
| `CustomHotkey` | `{ id: SmolStr }` | `CustomHotkeyBinding` (`with_custom_binding`) combination matched, outside modal/`with_binding` consumption. Dispatched standalone; not part of the state snapshot batch. |
| `OverlayTextEditRequested` | `{ overlay: OverlayId, current_text: String }` | The host-modal text-edit recovery path entered editing for an existing, visible, unlocked textual Overlay (`begin_overlay_text_edit` or double-click). The view waits for the host to call `commit_overlay_text_edit` or `cancel_overlay_text_edit` and does not create an inline editor. |
| `OverlayTextEditClosed` | `{ overlay: OverlayId, committed: bool }` | A text-edit session ended. `committed: true` only after a successful commit that changed the text; cancel, unchanged commit, Escape, outside click, object deletion/hiding/locking and workspace restore emit `committed: false`. Always emitted exactly once per session, after any state events from the same operation. |

## Dispatch order and rules

- The fixed state-batch order is `VisibleRangeChanged` → `CrosshairChanged` → `OverlaysChanged` → `SelectionChanged` → `OverlayToolChanged` → `MarkersChanged` → `MarkerInteractionChanged` → `RealtimeStatusChanged` → `PanesChanged` → `HistoryChanged`.
- `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `OverlayTextEditRequested` and `OverlayTextEditClosed` are action events appended after the state events of the same operation (for a commit: `HistoryChanged` and `OverlaysChanged`, then `OverlayTextEditClosed { committed: true }`). `CustomHotkey` is emitted standalone when a `with_custom_binding` hotkey matches.
- A divider drag emits no `PanesChanged` during dragging. On user release, mouse exit that ends the drag, or focus loss, it emits `PanesChanged` first when a ratio actually changed and then exactly one `PaneDividerDragged`; a zero-movement release emits only `PaneDividerDragged`. A programmatic end or cancel ends the drag without `PaneDividerDragged`.
- While a text edit waits for the host, Escape/outside click cancel and emit one `OverlayTextEditClosed { committed: false }`; focus loss keeps the edit state so the host modal can commit or cancel, and other gestures are blocked. Object deletion, hiding or locking cancels the edit in the same batch as the resulting `OverlaysChanged`/`SelectionChanged`. A successful workspace restore clears edit history and emits `HistoryChanged`, `OverlaysChanged`/`SelectionChanged` as applicable, then `OverlayTextEditClosed { committed: false }` if an edit was pending. A failed restore changes nothing and emits nothing.
- Dispatch is synchronous and broadcasts in listener registration order to `subscribe_chart_events` subscriptions and to `ChartEventListener` handlers alike, including `CustomHotkey`.
- Callbacks should return quickly and must not synchronously modify the current view or trigger a re-entrant update of the same entity.
- The event snapshot stores only the marker revision and the hovered/active marker ids, so a host that never called `replace_markers` receives no marker events.

## Markers, keyboard navigation and linked views

- 0.8.0 keeps the same 16 `ChartEvent` variants. `MarkersChanged` carries the full `ChartMarker` values, so its payload includes the new `pane` field and `style` `{ color, shape }`; no new marker event kind exists.
- Keyboard marker navigation (`HotkeyAction::PreviousMarker` / `NextMarker`, default `[`/`]`) selects an active marker, clears the hover and emits exactly one `MarkerInteractionChanged` through the normal state-batch path. It never emits `MarkersChanged`, `SelectionChanged`, `ViewportAction` or `HistoryChanged`; with no navigable target the key is not consumed and nothing is emitted. Markers with no `MarkerDetail` are never navigation targets.
- A `ChartLinkGroup` does not add an event variant. After a local viewport or crosshair change, the source view finishes its own state update and emits its own events first; peers in the group then apply the linked state through their normal internal path and each emits its own existing `VisibleRangeChanged` / `CrosshairChanged` events exactly as for a local change (viewport and crosshair changes from one linked round merge into one state batch, with `VisibleRangeChanged` before `CrosshairChanged`). Linked application never emits `ViewportAction`, never re-broadcasts to the source, and never triggers a feedback loop.
- Linked state is not carried in event payloads: `ChartLinkGroup` is a host-side handle (not serialized, not in `workspace_store`, not part of `ChartEvent`). Events for a peer are dispatched synchronously during the source's operation, so the existing rule applies: a callback must not synchronously modify the view or trigger a re-entrant update of the same entity.
- The TUI has no `HotkeyAction` marker navigation and no `ChartLinkGroup`; neither mechanism changes the event set in the terminal renderer.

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

## Limits

- `ChartEvent` has 16 variants, unchanged in 0.8.0: ten state-batch event kinds, three gesture/action events (`ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`), `CustomHotkey` and the two host-modal text-edit events. There is no separate domain for finer interactions, theme changes, indicator updates, marker navigation, linked-view state or link-group membership.
- No priorities, conditional filters, debouncing or asynchronous queues are supported; callbacks run synchronously on the emitting call.
- There is no wildcard subscription: a callback receives every event and must match the variants it cares about.
- Event payloads contain public state values only; they do not expose the view, the scene or mutable handles.
- Callbacks must not modify the view or trigger re-entrant updates synchronously; schedule such work for a later frame instead.

## Related

- [Embedding](embedding.md) — mount a view, connect an event listener and wire host state.
- [Event Markers](markers.md) — marker data, panes, shapes, keyboard navigation and the two marker event variants.
- [Overlays & Drawing](overlays.md) — Overlay operations that drive `OverlaysChanged`, `SelectionChanged`, `HistoryChanged`, `OverlayTextEditRequested` and `OverlayTextEditClosed`.
- [View API Reference](api-view.md) — the event subscription methods in the grouped view reference.
