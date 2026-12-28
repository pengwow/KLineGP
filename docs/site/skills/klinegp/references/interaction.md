# Interaction & Hotkeys

This page describes how the chart responds once it has focus: mouse, wheel and keyboard input, the default hotkey bindings, how dialogs, menus and event markers take precedence, and what the host must provide. The host owns the window, focus and pointer capture; KLineGP registers no global shortcuts and handles input only inside the bounds of the focused chart.

## Pointer and wheel

- The left button is used for selecting, placing and dragging. On the main pane, panning starts only after the pointer moves more than `DRAG_START_THRESHOLD_PX = 3.0` logical px, so a click does not turn into a drag by accident.
- Wheel zoom uses `WHEEL_ZOOM_SENSITIVITY = 0.002`; the zoom factor is exponential in the wheel delta.
- Pointer movement updates the crosshair, which snaps to a bar and emits `CrosshairChanged`.
- Clicking a legend entry toggles that indicator output's visibility; the legend parameter entry opens the parameter dialog.
- A pane divider can be dragged when the press lands within the divider hit tolerance; `resizing_divider()` reports the active divider drag.
- Overlay placement, selection, whole-object dragging, anchor-handle editing and lock/hide behaviour are covered in [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html); marker hover and click-to-pin are covered in [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html).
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
| `DeleteSelectedOverlay` | Delete the selected Overlay when it is not locked. |
| `ToggleTheme` | Switch between the dark and light base themes, keeping overrides. |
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
| `Delete` | `DeleteSelectedOverlay`: acts only when a selected Overlay is unlocked. |

- `ScrollToRealTime` and `ToggleTheme` have no default binding; bind them to keys through custom bindings.
- Keyboard panning moves by `KEYBOARD_PAN_FRACTION = 0.1` of the plot width per step, and keyboard zooming multiplies or divides by `KEYBOARD_ZOOM_FACTOR = 1.2`; both are core state-machine constants.

### Custom bindings and runtime replacement

- A binding pairs a `HotkeyKey`, a `Modifiers` value and a `HotkeyAction`; `HotkeyBinding::new(key, modifiers, action)` constructs it. Matching requires all five modifier flags (`control`, `alt`, `shift`, `platform`, `function`) to match exactly.
- `HotkeyBindings::new()` starts with built-in keys enabled and no custom bindings. `with_builtin_enabled(bool)` controls whether built-in navigation runs when no custom binding matches; `with_binding(...)` appends a binding and returns a new value; when the same key and modifiers are bound more than once, the last appended binding wins; `bindings()` returns the list and `action_for(key, modifiers)` resolves a match.
- `ChartConfig.hotkeys` sets the initial bindings; `hotkeys()` reads the current value and `set_hotkeys(hotkeys) -> bool` replaces it at runtime, returning `false` for an equal value.
- Matching happens after parameter-dialog editing and before the core input state machine. When built-in keys are disabled and no custom binding matches, built-in navigation does not run.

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

## Touch and narrow screens

- Below 960 px or with a coarse pointer, the documentation homepage terminal and embedded preview switch to the touch layout, and host controls (play/pause, theme, period, speed, reset) drive the embedded iframe; the full Demo itself has no touch layout.
- The iframe keeps a fixed 1280×596 logical viewport and scales proportionally, so touches do not directly operate the chart inside the frame.
- Direct chart interaction requires the full Demo; see [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html).

## Limits

- Hotkeys map only to the predefined `HotkeyAction` variants; there is no arbitrary callback registration, no global hotkey, and no multi-key sequence.
- Modifiers must match exactly; there is no partial or prefix modifier matching.
- The grouped toolbar has no custom groups, reordering or search.
- There is no programmatic keyboard focus trap that walks each control one by one.
- Touch and narrow-screen interaction is provided only by the preview hosts, not by the chart view itself.

## Related

- [Configuration & Layout](https://pengwow.github.io/KLineGP/guide/api-config.html) — `ChartConfig.hotkeys` and other view configuration fields.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — drawing, selection, dragging and toolbar controls.
- [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) — marker hover, pinning and Escape dismissal.
- [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html) — the touch layout and host controls of the embedded preview.
- [Events](https://pengwow.github.io/KLineGP/guide/events.html) — `CrosshairChanged` and the other chart events.

---

Source: https://pengwow.github.io/KLineGP/guide/interaction.html
