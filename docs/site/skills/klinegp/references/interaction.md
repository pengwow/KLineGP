# Interaction & Hotkeys

This page describes how the chart responds once it has focus: mouse, wheel and keyboard input, the default hotkey bindings, how dialogs, menus and event markers take precedence, and what the host must provide. The host owns the window, focus and pointer capture; KLineGP registers no global shortcuts and handles input only inside the bounds of the focused chart.

## Pointer and wheel

- The left button is used for selecting, placing and dragging. On the main pane, panning starts only after the pointer moves more than `DRAG_START_THRESHOLD_PX = 3.0` logical px, so a click does not turn into a drag by accident.
- Wheel zoom uses `WHEEL_ZOOM_SENSITIVITY = 0.002`; the zoom factor is exponential in the wheel delta.
- Pointer movement updates the crosshair, which snaps to a bar and emits `CrosshairChanged`.
- Clicking a legend entry toggles that indicator output's visibility; the legend parameter entry opens the parameter dialog.
- A pane divider can be dragged when the press lands within the divider hit tolerance; `resizing_divider()` reports the active divider drag.
- Overlay placement, selection, whole-object dragging, anchor-handle editing and lock/hide behaviour are covered in [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html); marker hover and click-to-pin are covered in [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html).
- The platform primary modifier (Command on macOS, Control elsewhere) plus click toggles an Overlay in the selection without dragging; Shift+drag on empty plot draws a marquee and selects visible objects on release; dragging any selected unlocked object moves the group together.
- While a text edit is waiting for the host modal writeback, Escape cancels it, a click outside cancels it and is consumed, losing focus keeps the edit state so the host modal can commit or cancel, and other pointer/wheel/key gestures are blocked; see [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html).
- Clicking outside the expanded grouped toolbar menu collapses it; the style panel, the parameter dialog and the expanded grouped menu take precedence over chart clicks.
- `CandleBarClicked` is emitted for a left click that hits a main-pane candle: the main price pane must be visible, press and release must hit the same main-pane candle slot and pane, and the pointer must move at most `DRAG_START_THRESHOLD_PX` (3 logical px); disabling zoom or scroll does not suppress the click notification. Blank areas, axes, the legend, an active Overlay tool or session, marker bubbles, the Overlay toolbar, the parameter dialog, grouped menu / style panel popups, the retry banner, a divider, an active marker and a hidden main pane do not emit it.
- Wheel zoom and left-drag panning emit `ViewportAction` after the state events (after `VisibleRangeChanged`) when they actually change the viewport. Wheel zoom is `Zoom` on the pointer-hit visible pane; a left-drag pan is `Scroll` on the pane where the button went down (falling back to the hit pane). Keyboard `Plus`/`Minus` emits `Zoom`, while Left/Right arrows / `PageUp` / `PageDown` / `Home` / `End` emit `Scroll` on the first visible pane of the effective layout; `ViewportActionKind` is `{ Zoom, Scroll }`. Disabled switches and gestures with no effect emit no `ViewportAction`.
- Dragging a pane divider emits no `PanesChanged` during the drag; on user release, mouse exit that ends the drag, or focus loss it emits `PanesChanged` first only when a ratio changed, then exactly one `PaneDividerDragged` (`divider_index` matches `resizing_divider()`). A zero-movement release emits only `PaneDividerDragged`.

## Runtime zoom and scroll switches

`ChartConfig.zoom_enabled` and `ChartConfig.scroll_enabled` both default to `true` and gate only user gestures and shortcut actions:

- `zoom_enabled`: the mouse wheel and the `HotkeyAction::ZoomIn` / `ZoomOut` actions, including custom bindings.
- `scroll_enabled`: left-drag panning, keyboard arrow / `PageUp` / `PageDown` / `Home` / `End` navigation and the `HotkeyAction::Scroll*` actions, including `ScrollToRealTime`.
- When a switch is off, the corresponding input does not change the viewport or auto-follow, and with no active Overlay session returns unconsumed. Programmatic `zoom_at_*`, `scroll_*` and `set_viewport` always work. Disabling zoom or scroll only disables the corresponding gesture actions and does not cancel `CandleBarClicked` notifications.
- The priority of the parameter dialog, toolbar, Overlay drawing and dragging, markers and divider dragging is unchanged.
- Read the current values with `zoom_enabled()` / `scroll_enabled()` and change them with `set_zoom_enabled(enabled)` / `set_scroll_enabled(enabled)`. The setters only write configuration: they do not repaint, invalidate the scene cache or clear the crosshair, selection or active tool, and they return `false` for an equal value.

## Keyboard shortcuts

Shortcuts use normalized keys and a fixed action set. The key enum keeps named keys separate from printable characters so physical key names never enter the configuration.

### Hotkey keys

| `HotkeyKey` variant | Normalized key |
|---|---|
| `Character(char)` | A single printable ASCII character; letters are lowercased. |
| `ArrowLeft` | Left arrow. |
| `ArrowRight` | Right arrow. |
| `ArrowUp` | Up arrow. |
| `ArrowDown` | Down arrow. |
| `Home` | Home. |
| `End` | End. |
| `PageUp` | PageUp. |
| `PageDown` | PageDown. |
| `Plus` | `+` or `=`. |
| `Minus` | `-` or `_`. |
| `Escape` | Escape. |
| `Delete` | Delete. |
| `Backspace` | Backspace. |
| `Enter` | Enter or Return. |
| `Tab` | Tab. |
| `Space` | Space bar. |

### Hotkey actions

| `HotkeyAction` variant | Behaviour |
|---|---|
| `ScrollLeft` | Pan left by one small step (default Left). |
| `ScrollRight` | Pan right by one small step (default Right). |
| `ScrollPageUp` | Pan left by one page (default PageUp). |
| `ScrollPageDown` | Pan right by one page (default PageDown). |
| `ScrollToStart` | Jump to the leftmost allowed position (default Home). |
| `ScrollToEnd` | Jump to the rightmost auto-follow position (default End). |
| `ScrollToRealTime` | Return to the latest position and re-enable auto-follow. |
| `ZoomIn` | Zoom in around the plot centre (default `+`/`=`). |
| `ZoomOut` | Zoom out around the plot centre (default `-`/`_`). |
| `Cancel` | Cancel the current interaction or clear the crosshair (default Escape). |
| `DeleteSelectedOverlay` | Legacy action: delete the primary selected Overlay when it is not locked. Retained for existing host code; no default binding in 0.7.0. |
| `CopySelectedOverlays` | Copy all selected Overlays to the in-view clipboard (default platform primary+C). |
| `CutSelectedOverlays` | Copy and delete all selected unlocked Overlays atomically; a mixed locked selection is rejected (default platform primary+X). |
| `PasteOverlays` | Paste the in-view clipboard with the `PasteOffset::Auto` rule (default platform primary+V). |
| `DuplicateSelectedOverlays` | Duplicate the selection with a fixed time offset (default platform primary+D). |
| `SelectAllOverlays` | Select all visible Overlays (default platform primary+A). |
| `DeleteSelectedOverlays` | Delete all selected unlocked Overlays as one history entry (default Delete and Backspace). |
| `ToggleTheme` | Switch between the dark and light base themes, keeping overrides. |
| `PreviousMarker` | Select the previous navigable event marker (anchor time order, wrapping); default `[`. Consumes the key only when a target exists. |
| `NextMarker` | Select the next navigable event marker (anchor time order, wrapping); default `]`. Consumes the key only when a target exists. |
| `Suppress` | Swallow the key without running any action. |

### Default bindings

With built-in keys enabled and no custom bindings, the chart maps keys as follows:

| Key | Default action |
|---|---|
| `ArrowLeft` | `ScrollLeft` |
| `ArrowRight` | `ScrollRight` |
| `PageUp` | `ScrollPageUp` |
| `PageDown` | `ScrollPageDown` |
| `Home` | `ScrollToStart` |
| `End` | `ScrollToEnd` |
| `Plus` (`+`/`=`) | `ZoomIn` |
| `Minus` (`-`/`_`) | `ZoomOut` |
| `Escape` | `Cancel`: cancels the interaction, closes menus and dialogs, and clears the crosshair. |
| Platform primary+C / X / V / D / A | `CopySelectedOverlays` / `CutSelectedOverlays` / `PasteOverlays` / `DuplicateSelectedOverlays` / `SelectAllOverlays`. The platform primary modifier is Command on macOS and Control elsewhere. |
| `Delete` / `Backspace` | `DeleteSelectedOverlays`: removes every selected unlocked Overlay in one history entry; locked selections are preserved. |
| `[` | `PreviousMarker`: selects the previous placed marker that has a detail card. |
| `]` | `NextMarker`: selects the next placed marker that has a detail card. |

`ScrollToRealTime` and `ToggleTheme` have no default binding; bind them to keys through `with_binding`. There are no default Undo/Redo key bindings; hosts call the view's `undo`/`redo` APIs. The platform edit defaults and the `[`/`]` marker defaults are resolved as a separate implicit default layer exposed by `HotkeyBindings::default_bindings()`: `default_action_for(key, modifiers)` queries it (returning `None` when `builtin_enabled` is false) and the explicit `bindings()` list stays empty. Resolution order is explicit `with_binding` → application `with_custom_binding` → the default layer (platform edit keys and `[`/`]` marker navigation) while `builtin_enabled` is true → built-in core navigation when `builtin_enabled` is true; `HotkeyBindings::with_builtin_enabled(false)` disables the implicit defaults as well (apply the returned bindings through `set_hotkeys` or pass them via `ChartConfig.hotkeys`), but an explicit `with_binding` for `[` or `]` still works because it is checked first.
- Keyboard panning moves by `KEYBOARD_PAN_FRACTION = 0.1` of the plot width per step, and keyboard zooming multiplies or divides by `KEYBOARD_ZOOM_FACTOR = 1.2`; both are core state-machine constants.

### Custom bindings and runtime replacement

- A binding pairs a `HotkeyKey`, a `Modifiers` value and a `HotkeyAction`; `HotkeyBinding::new(key, modifiers, action)` constructs it. Matching requires all five modifier flags (`control`, `alt`, `shift`, `platform`, `function`) to match exactly.
`HotkeyBindings::new()` produces the default configuration. `with_binding` (built-in action override binding) maps `key + modifiers` to a built-in `HotkeyAction`; `custom_bindings()` returns application custom action bindings added via `with_custom_binding`, and `custom_action_for(key, modifiers)` looks up the last matching custom `id` (last-wins: appending the same `key + modifiers` again overrides the earlier entry).
- `ChartConfig.hotkeys` sets the initial bindings; `hotkeys()` reads the current value and `set_hotkeys(hotkeys) -> bool` replaces it at runtime, returning `false` for an equal value.
When a key event is handled on the chart, resolution runs in this order: chart focus check → modal parameter dialog keyboard editing / style-editor hex input / grouped toolbar menu keyboard navigation / marker detail Escape (when a marker is active) → explicit `with_binding` overrides (`action_for` → `execute_hotkey_action`) → `with_custom_binding` custom action bindings (last-wins) → default bindings queried through `default_action_for` (platform edit keys, `[`/`]` marker navigation, only while `builtin_enabled` is true) → `builtin_enabled` built-in arrow, zoom and Escape navigation. `HotkeyBindings::with_builtin_enabled(false)` turns off the default layer and built-in core navigation (`builtin_enabled` reads the switch) without disabling explicit overrides or custom bindings, which are checked before that switch; apply the bindings through `set_hotkeys` or `ChartConfig.hotkeys`.

```rust
use klinegp_core::Modifiers;
use klinegp_gpui::{HotkeyAction, ChartConfig, HotkeyBindings, HotkeyKey};

// All five Modifiers flags must match exactly; this binding presses only Shift.
let shift = Modifiers {
    shift: true,
    ..Modifiers::default()
};

let hotkeys = HotkeyBindings::new()
    .with_binding(HotkeyKey::Character('l'), shift, HotkeyAction::ScrollLeft)
    .with_binding(HotkeyKey::Character('t'), Modifiers::default(), HotkeyAction::ToggleTheme)
    .with_builtin_enabled(true);

let config = ChartConfig {
    hotkeys: hotkeys.clone(),
    ..ChartConfig::default()
};

// Replace at runtime: returns false when the value is equal.
let changed = view.set_hotkeys(config.hotkeys.clone());
```

### Application custom hotkeys

- `CustomHotkeyBinding { pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }` (derives `Clone, Debug, PartialEq, Eq`); `CustomHotkeyBinding::new(id: impl Into<SmolStr>, key: HotkeyKey, modifiers: Modifiers) -> Result<CustomHotkeyBinding, HotkeyBindingError>` requires a non-blank UTF-8 id of at most 128 bytes (`id` stores the application action id string, up to 128 UTF-8 bytes). Validation returns `HotkeyBindingError` (a `thiserror` error enum: `EmptyId` for empty or whitespace-only ids, `IdTooLong` for more than 128 bytes).
- `HotkeyBindings::with_custom_binding(binding) -> Self` appends a binding (builder style), `custom_bindings() -> &[CustomHotkeyBinding]` lists them in insertion order, and `custom_action_for(key, modifiers) -> Option<&SmolStr>` returns the matching id. To replace rather than append, construct a fresh `HotkeyBindings` or rebuild from `custom_bindings()`. Do not confuse `with_binding(key, modifiers, action)` (overrides a built-in `HotkeyAction`) with `with_custom_binding(binding)` (binds an application action id emitted as an event).
- Custom bindings still work when `with_builtin_enabled(false)` disables built-in navigation, because they run before the built-in switch. A matched custom binding always consumes the key (`stop_propagation`), even when the host has registered no event listener: it never panics and does not move the viewport. On a hit it dispatches the standalone `ChartEvent::CustomHotkey { id: SmolStr }` variant to `subscribe_chart_events` callbacks and `ChartEventListener` implementations; it does not change the chart state snapshot or join the state comparison batch. `klinegp` and `klinegp-gpui` both re-export `SmolStr`, `CustomHotkeyBinding` and `HotkeyBindingError`.

```rust
use klinegp::{ChartEvent, CustomHotkeyBinding, HotkeyKey, SmolStr};
use klinegp_core::Modifiers;

let binding = CustomHotkeyBinding::new(
    "order.cancel_all",
    HotkeyKey::Character('k'),
    Modifiers { control: true, ..Modifiers::default() },
).expect("1..=128 byte non-blank id");
let action_id: &SmolStr = &binding.id;

let hotkeys = view.hotkeys().clone()
    .with_custom_binding(binding)
    .with_builtin_enabled(false); // custom bindings still fire
view.set_hotkeys(hotkeys); // returns false if equal to current

let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::CustomHotkey { id } = event {
        println!("custom hotkey action: {id}");
    }
});
// Later: view.unsubscribe_chart_events(subscription);
let _ = action_id;
```

### Marker keyboard navigation

- `HotkeyAction::PreviousMarker` (default `[`) and `HotkeyAction::NextMarker` (default `]`) walk the markers that are placed in the most recent scene layout **and** carry a `MarkerDetail`. All placed shapes (`Bubble`, `Dot`, `Flag`) and all panes participate; markers that are unplaced, skipped, off-screen or have no detail are not candidates.
- Candidates are ordered by anchor time (`time_ms`) ascending; ties keep host list order. Pane order, shape and layout order do not affect navigation order. Navigation wraps at both ends; with a single candidate both directions select it.
- When `active_marker` is in the candidate set, Next selects the following entry and Previous the preceding one. With no active marker, or when the active id is stale or not in the set, Next selects the first entry and Previous the last.
- Selecting sets `active_marker = Some(id)`, clears `hovered_marker`, increments the UI revision (the scene cache key changes, so the next prepaint rebuilds) and requests a repaint, then emits exactly one `MarkerInteractionChanged` through the existing marker-event path. It does not write Overlay history or change the viewport, Overlays, active tool, theme or marker list.
- With no scene, no placed candidate or no detail-bearing marker, the action returns `false` and the key is not consumed, so normal handling continues. The parameter dialog and the style-panel hex input consume keyboard input before hotkeys, so `[`/`]` do not navigate while they are active; with the grouped toolbar menu expanded, `[`/`]` still navigate (selecting a marker) but the pinned card stays hidden (`marker_cards_allowed` is false while the parameter dialog, grouped menu or style panel is open). Pinned cards follow the existing `marker_cards_allowed` and input-yield rules, and the active marker stays selected when cards are hidden.
- The default `[`/`]` bindings live in the implicit default-binding layer: `default_action_for` returns them when `builtin_enabled` is true, `HotkeyBindings::with_builtin_enabled(false)` turns them off (applied through `set_hotkeys` or `ChartConfig.hotkeys`), and an explicit `with_binding` for the same key (for example remapping `]` to `PreviousMarker`) overrides the default and still works when built-in defaults are disabled. There is no programmatic open/select-marker API; configure keys through `HotkeyBindings::with_binding` or send a GPUI key event. TUI hosts do not implement this navigation (see [Terminal TUI](https://pengwow.github.io/KLineGP/guide/terminal.html)).

## Dialogs, menus and grouped toolbar keyboard

- Parameter-dialog editing takes precedence over hotkeys. While the dialog is open it accepts typed input, including a leading minus sign in an empty field for custom indicators, and supports confirm, cancel and error display.
- When the grouped toolbar menu is expanded and the chart wrapper has focus, unmodified arrow keys, `Home`/`End` or `Tab`/`Shift+Tab` cycle the pending highlight inside the menu without moving focus out of the chart wrapper; `Enter`/`Space` commit the highlighted tool, `Escape` collapses the menu, and `Enter`/`Space` with no highlight does not commit anything.
- Clicking a group button or a menu item with the mouse returns focus to the chart wrapper so keyboard operation can continue immediately.
- While the menu is expanded, hovering another group button switches the menu; the first click after a hover switch pins it as a normal expansion and a second click collapses it. When the menu is closed, hovering does not expand it.

## Interaction precedence, focus and accessibility

- Event-marker interaction yields to the active drawing tool, Overlay objects or handles, an active drawing or dragging session, a divider drag, the parameter dialog, the style panel and the expanded grouped menu.
- Losing focus (`FocusLost`) ends a divider drag and clears dialog and menu state plus any in-progress pointer session.
- Pointer leave clears the crosshair and hover state and resets in-progress interaction transients; a pinned marker detail stays open, and a held-left drag does not send `Leave`.
- `Tab` can focus the chart; `accessibility_summary() -> SharedString` returns a localized summary of symbol, period, bar count, overlay count, selection, active tool and theme; keyboard action mapping applies only while the chart has focus.

## View linking (`ChartLinkGroup`)

`ChartLinkGroup` is a GPUI-only, host-created shared handle that mirrors the **main pane** (`PaneId(0)`) visible time window and crosshair across the member `KLineChartView` entities. It adds no dependencies and no global state.

- **API:** `ChartLinkGroup::new()` creates an empty group, `member_count()` reports its live members (lazily pruning released views), and `Default` gives an empty group. The handle is `Clone` and every clone shares one membership table; it is `!Send`/`!Sync` (`Rc<RefCell<...>>`) and must only be used on the GPUI main thread. Views expose `link_group() -> Option<&ChartLinkGroup>` and `set_link_group(Option<ChartLinkGroup>, cx) -> bool`. `klinegp-gpui` defines the type and `klinegp` re-exports it.
- **Membership:** the group stores only `WeakEntity<KLineChartView>` members, so it never extends a view's lifetime; released members are removed lazily on the next membership operation or sync. There is no global registry: the host creates the group and hands out clones. Passing the same shared group returns `false`; passing a different group unregisters the view from the old group and registers it in the new one; `None` leaves the current group. Join/switch/leave is passive — it does not immediately copy viewport or crosshair state (the current window becomes the baseline), does not notify and does not change `ChartState` or the scene cache. The group is not part of any `ChartEvent` payload, is not serialized and is not stored in workspace snapshots.
- **Scope:** only the main pane's visible time window and crosshair are linked. Other panes, Overlay objects, marker list/hover/active/detail cards, selection, active tool, history, theme, indicators and locale are not linked. KLineGP does not implement `ChartLinkGroup` for the TUI.
- **Triggers:** any **local** change to the main pane's visible time window or crosshair broadcasts to the other members after the local view updates its state and dispatches its own events. This includes pointer/wheel gestures, `set_viewport`, scroll/zoom APIs, data and realtime updates, window or layout size changes that alter the main pane plot width, pane maximize/restore, compact price-axis switching and automatic auto-follow relocations. Only a real snapshot change broadcasts; an unchanged window/crosshair does not. Views outside a group are unaffected.
- **Time-window mapping:** the source main pane plot's left/right edges are mapped through `x_to_index` to continuous indexes and through the source `Series::float_index_to_time` to `[t_left, t_right]` (finite with `t_right > t_left`, otherwise the round is skipped). The target maps those times through its own `Series::time_to_float_index` to `j_left`/`j_right` (finite, `j_right > j_left`); then `bar_width = target_plot.width / (j_right - j_left)` and `right = j_right`, keeping the target's own `right_padding_ratio`. If the converted `bar_width` is non-finite or outside `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]`, that member is skipped entirely — values are not clamped into a distorted view. Otherwise the target applies the same `clamp_viewport`/`is_auto_follow` computation as a normal viewport change through the internal linked-apply path (not the public `set_viewport` broadcast path); it does not copy the source's auto-follow flag, and when target data is shorter than the source window it accepts its own clamped result.
- **Crosshair mapping:** the source crosshair's bar timestamp `ts` is located in the target by the **containing bar**: the greatest index `i` with `ts_i <= t` (so `t` lies in `[ts_i, ts_{i+1})`, or at/after the last bar). If `t` is before the target's first bar or the target is empty, the target crosshair is cleared. The target bar's centre must lie inside the target main plot under the applied viewport; otherwise the target crosshair is cleared so no stale crosshair remains. The y coordinate is `target_plot.top() + clamp((source_y - source_plot.top()) / source_plot.height, 0, 1) × target_plot.height`; a non-finite result clears the target crosshair. A source crosshair of `None` (pointer leave, focus loss, Escape, manual clear) clears every member's crosshair. Only changed target state is applied.
- **Applying and events:** peers apply only changed state through their internal linked entry and follow the normal `cx.notify()` + `ChartState` path, emitting their own existing `VisibleRangeChanged`/`CrosshairChanged` events once per changed kind (a round that changes both merges into one state batch, `VisibleRangeChanged` before `CrosshairChanged`). Linked application never emits `ViewportAction` and never re-broadcasts to the source; the source's own events are dispatched once, before peers are updated. `ChartEvent` variants are unchanged (still 16). Listener callbacks remain synchronous broadcasts, so peer events may be dispatched during the source's operation; callbacks must not synchronously modify the same view (existing rule).
- **No feedback loop:** the group carries a `syncing` guard held for the round (RAII, reset even on unwind). While it is active, broadcast requests from members being synced are ignored; before updating peers the group snapshots its weak members and releases the internal borrow, so a peer path that queries membership cannot re-enter the `RefCell`. Each member is applied at most once per round.
- **Failures and attach:** an invalid target, a view released during the round, a missing effective main pane plot, an empty target `Series` or a failed time/index translation skips that member without an error and without interrupting the other members. When the viewport translation fails, the member is skipped for the whole round — including not clearing a stale crosshair that round. A source with no valid main pane plot does not broadcast. Attaching to a group is passive, so joining never copies an existing viewport or crosshair.

## Touch and narrow screens

- Below 960 px or with a coarse pointer, the documentation homepage terminal and embedded preview switch to the touch layout, and host controls (play/pause, theme, period, speed, reset) drive the embedded iframe; the full Demo itself has no touch layout.
- The iframe keeps a fixed 1280×596 logical viewport and scales proportionally, so touches do not directly operate the chart inside the frame.
- Direct chart interaction requires the full Demo; see [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html).

## Limits

- `with_binding` maps keys only to the predefined `HotkeyAction` variants. `with_custom_binding` does not run an in-chart callback or mutate chart state; it emits `ChartEvent::CustomHotkey` to host listeners, and the host performs the action. There is still no arbitrary key-sequence or global OS hotkey registration.
- Marker keyboard navigation only selects an active marker among placed, detail-bearing markers; it has no programmatic open API, no Tab focus and no per-marker accessibility semantics.
- `ChartLinkGroup` links only the main pane time window and crosshair of GPUI views in one process: it does not sync other panes, Overlays, markers, selection, tools, themes, indicators or history, has no cross-window/cross-process support, no global registry, and the TUI does not implement it. Attach is passive and failed translations skip the member rather than clamping into a distorted state.
- Modifiers must match exactly; there is no partial or prefix modifier matching.
- The grouped toolbar has no custom groups, reordering or search.
- There is no programmatic keyboard focus trap that walks each control one by one.
- Touch and narrow-screen interaction is provided only by the preview hosts, not by the chart view itself.
- Default edit bindings are not returned by `bindings()`; they do not override explicit or custom bindings, and the older `DeleteSelectedOverlay` action has no default key in 0.7.0.
- There is no built-in inline text editor or IME input path; text editing is delivered through the host-modal request/writeback APIs (`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`).

## Related

- [Configuration & Layout](https://pengwow.github.io/KLineGP/guide/api-config.html) — `ChartConfig.hotkeys` and other view configuration fields.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — drawing, selection, dragging and toolbar controls.
- [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) — marker hover, pinning and Escape dismissal.
- [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html) — the touch layout and host controls of the embedded preview.
- [Events](https://pengwow.github.io/KLineGP/guide/events.html) — `CrosshairChanged` and the other chart events.

---

Source: https://pengwow.github.io/KLineGP/guide/interaction.html
