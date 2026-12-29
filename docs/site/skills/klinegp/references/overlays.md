# Overlays & Drawing

KLineGP ships 18 built-in Overlay tools for drawing on the chart. Every Overlay is stored as data-coordinate anchors (time in UTC milliseconds plus price in raw price units), never as screen pixels, so it stays attached to the right bars through scrolling, zooming, resizing and history prepends. The drawing toolbar and the selected-overlay style panel are opt-in through `ChartConfig` and are off by default. Event markers are a separate read-only layer and are not Overlays; they are never written to `overlay_store`.

## Built-in tools

`OverlayKind::ALL` lists the 18 tools in toolbar order. Anchor counts match `OverlayKind::anchor_count()`; `Brush` is variable-length (`is_freehand()`), the rest are fixed.

| Kind | Anchors | Description |
|---|---|---|
| `TrendLine` | 2 | Trend segment between two anchors. |
| `Ray` | 2 | Ray starting at the first anchor and extending through the second. |
| `HorizontalLine` | 1 | Horizontal line at the anchor's price across the main plot. |
| `VerticalLine` | 1 | Vertical line at the anchor's time through the main plot. |
| `Rect` | 2 | Axis-aligned rectangle; supports `fill`. |
| `Fibonacci` | 2 | Fibonacci extension levels (0, 0.618, 1, 1.272, 1.618, 2.618); supports `fill` and percentage labels. |
| `FibRetracement` | 2 | Fibonacci retracement levels (0, 0.236, 0.382, 0.5, 0.618, 0.786, 1); supports `fill` and percentage labels. |
| `HorizontalRay` | 2 | Horizontal ray: starts at the first anchor, the second anchor picks left or right. |
| `HorizontalSegment` | 2 | Horizontal segment: price from the first anchor, horizontal extent spans both anchor times. |
| `VerticalRay` | 2 | Vertical ray: starts at the first anchor, the second anchor picks up or down. |
| `VerticalSegment` | 2 | Vertical segment: time from the first anchor, vertical extent spans both anchor prices. |
| `StraightLine` | 2 | Infinite line in both directions, clipped to the main plot. |
| `PriceLine` | 1 | Price line across the main plot with a formatted value tag on the price axis. |
| `ParallelChannel` | 3 | Parallel channel: the first two anchors set the baseline, the third sets the parallel line; supports `fill`. |
| `ParallelStraightLine` | 3 | Parallel straight lines: the first two anchors set the first infinite line, the third sets the parallel one. |
| `Brush` | 1..=1024 | Freehand brush: a continuous sequence of time/price anchors, no per-point handles; the whole stroke can be dragged, locked, hidden or deleted. |
| `SimpleAnnotation` | 1 | Text annotation: anchor dot, leader line and plain text; single line, up to 160 characters. |
| `SimpleTag` | 1 | Tag: anchor dot, leader line and a rounded tag with a theme-colored background; single line, up to 160 characters. |

For `HorizontalRay` and `VerticalRay` the second anchor only chooses the direction (right or coincident means right for horizontal rays; below or coincident means down for vertical rays). `ParallelChannel` and `ParallelStraightLine` take their three anchors in order: the first two define the direction, the third places the parallel line.

## Creating and editing

### Toolbar switches

All toolbar and panel UI is opt-in through `ChartConfig`:

| Field | Default | Effect |
|---|---|---|
| `overlay_toolbar` | `false` | Draws the wrapping Overlay toolbar above the chart (30 logical px per row). |
| `overlay_toolbar_groups` | `false` | With `overlay_toolbar`, folds the 18 drawing tools into four dropdown groups. |
| `theme_toggle` | `false` | With `overlay_toolbar`, appends a theme toggle button at the end of the toolbar. |
| `overlay_style_editor` | `false` | Shows the style editor panel in the top-right of the chart area while an Overlay is selected. |

### Programmatic API

| Method | Behavior |
|---|---|
| `create_overlay(kind, anchors, cx) -> Result<OverlayId, OverlayError>` | Creates a completed Overlay with data anchors, assigns a fresh id, uses the default style (unlocked, visible) and returns the id. Validation failure changes nothing. |
| `overlays() -> &[Overlay]` | All Overlays in draw order. |
| `overlay(id) -> Option<&Overlay>` | Looks up one Overlay by id. |
| `selected_overlay() -> Option<OverlayId>` | Currently selected Overlay id. |
| `select_overlay(id, cx) -> bool` | Selects a visible Overlay. |
| `delete_selected_overlay(cx) -> bool` | Deletes the selected Overlay unless it is locked. |
| `remove_overlay(id, cx) -> bool` | Deletes the Overlay with the given id unless it is locked. An unknown id or a locked object returns `false` without side effects. Deleting the selected Overlay clears the selection; the active drawing tool is kept, any in-progress drawing draft is discarded, pointer transients and the crosshair are reset, and an open grouped menu is closed. The rest of the cleanup matches `delete_selected_overlay`. |
| `set_overlay_locked(id, locked, cx) -> bool` | Locks or unlocks; locked objects cannot be dragged, restyled or deleted. |
| `set_overlay_visible(id, visible, cx) -> bool` | Shows or hides; hidden objects are not drawn and not hit-tested. Hiding the selected object clears the selection. |
| `clear_overlays(cx) -> bool` | Force-removes every Overlay (including locked ones) and clears selection and the active tool. |
| `replace_overlays(overlays, cx) -> Result<(), OverlayError>` | Atomically replaces the whole list (the import path); validation failure leaves the current state unchanged. |
| `set_overlay_tool(Option<OverlayKind>, cx) -> bool` | Activates a one-shot drawing tool, or `None` to return to selection mode. |
| `active_overlay_tool() -> Option<OverlayKind>` | The active drawing tool, if any. |

### Interaction

- A drawing tool is placed anchor by anchor: pick a tool, place each anchor in turn, and the Overlay is created when the required anchor count is reached. Switching or cancelling the tool discards any unfinished draft.
- Hit testing checks the selected Overlay's anchor handles first, then object bodies in reverse draw order. Whole-object dragging moves every anchor together, and anchor handles let you edit individual anchors (the brush has no per-point handles; the whole stroke moves together).
- Locked objects can still be selected and hit on their body, but cannot be dragged, restyled, or deleted.
- Hidden objects neither draw nor participate in hit testing.
- `overlay_hit_at(position)` and `overlay_handle_rects()` expose hit-testing and handle geometry for hosts that draw their own affordances or drive automated input.

### Snapping

When placing or dragging anchors, the view snaps screen positions into data coordinates using `SnapOptions`:

| Field | Default | Meaning |
|---|---|---|
| `snap_ohlc` | `true` | Snap vertically to the nearest bar's open/high/low/close within `tolerance_px`. |
| `price_step` | `Some(1.0)` | Snap price to the nearest multiple of the step; `Some(1.0)` means whole prices, `None` disables it. |
| `bar_center` | Per tool kind | Snap time to the nearest bar's start `ts`; the horizontal/vertical line family defaults to `true`, other tools to `false` (continuous time mapping). |
| `crosshair` | `None` | Optional crosshair target; highest priority when within tolerance, adopting both its time and price. |
| `tolerance_px` | `8.0` | Shared screen-distance tolerance for OHLC, price-step and crosshair snapping, in logical px. |

`SnapOptions::for_kind(kind)` builds the per-tool defaults: fixed-anchor tools get OHLC snapping plus whole-price steps (with `bar_center = true` for the horizontal and vertical line family), while `Brush` turns off both OHLC snapping and price-step snapping so the dragged stroke keeps its raw path. Snap priority is crosshair (within tolerance) → nearest OHLC value → nearest price step → raw price.

### Structured data

`Overlay` is the serializable model stored in the chart state:

| Field | Type | Meaning |
|---|---|---|
| `id` | `OverlayId` | Stable identifier; new Overlays receive increasing ids starting at 1. |
| `kind` | `OverlayKind` | Tool kind, which determines anchor count and geometry. |
| `anchors` | `SmallVec<[DataPoint; 2]>` | Data-coordinate anchors (`DataPoint { time_ms: f64, price: f64 }`, both finite); fixed tools require exactly `anchor_count()` anchors, `Brush` accepts 1 to 1024. |
| `text` | `Option<String>` | Required for `SimpleAnnotation` and `SimpleTag` (non-empty single line, at most 160 characters); must be absent for all other tools. |
| `style` | `OverlayStyle` | Appearance (see below). |
| `locked` | `bool` | Lock state. |
| `visible` | `bool` | Visibility. |

### Creation example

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

`create_overlay` validates the anchor count, anchor finiteness and the style before inserting anything; on failure the state, selection and active tool are unchanged. Textual tools (`SimpleAnnotation`, `SimpleTag`) start with the placeholder text `"Text"` and are then updated with `set_overlay_text`.

## Style

`OverlayStyle` controls the appearance of every Overlay:

| Field | Type | Rule and default |
|---|---|---|
| `color` | `OverlayColor` | `Palette(u8)` (`0..8` in the 8-color `series_palette`, default `Palette(0)`) or `Custom(Color)` (any sRGB RGBA). JSON: `{"palette":0}` or `{"custom":{"r":1,"g":2,"b":3,"a":128}}`. |
| `line_width` | `f64` | Line width in logical px, `0.5..=8.0`; default `1.5`. |
| `line_style` | `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }` (`Solid` default; JSON `"solid"` / `"dashed"` / `"dotted"`, also reading `"Solid"` / `"Dashed"` / `"Dotted"`). `Dotted` uses `Dash { on: 1.5, off: 3.0 }` (SVG `stroke-dasharray="1.5 3"`). External `match` on this `#[non_exhaustive]` enum needs a `_` arm. |
| `fill` | `bool` | Default `true`; only `Rect`, `Fibonacci`, `FibRetracement` and `ParallelChannel` use it. |
| `show_labels` | `bool` | Default `true`; only `Fibonacci` and `FibRetracement` use it. |

`set_overlay_style(id, style, cx) -> bool` validates and applies a new style; an invalid style, unknown id or locked object returns `false` without changing state. `set_overlay_text(id, text, cx) -> bool` updates the text of an unlocked textual Overlay; the text must be non-empty, single-line and at most 160 characters.

`OverlayColor::resolve(theme)` maps `Palette(index)` to `theme.series_palette[index % 8]` and returns `Custom(color)` unchanged. `OverlayColor::validate()` rejects `Palette(index)` for `index >= 8` with `OverlayError::InvalidColorIndex`; `Custom` RGBA is unrestricted and fill keeps its fixed alpha rule. Legacy `color_index: 0` equals `OverlayColor::Palette(0)`. `parse_hex_color(&str) -> Result<Color, HexColorError>` trims and accepts ASCII `#RRGGBB` (alpha 255) or `#RRGGBBAA`, else `HexColorError::InvalidFormat` (UTF-8 safe); `format_hex_color(Color) -> String` returns uppercase `#RRGGBB` ignoring alpha.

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

With `ChartConfig::overlay_style_editor` enabled, selecting an Overlay shows the style panel at the top-right. It measures `316 × 166` logical px (`OVERLAY_STYLE_EDITOR_WIDTH` / `OVERLAY_STYLE_EDITOR_HEIGHT`, height `166` instead of `132`) with margin `8`, and hides when the available chart area is below `332 × 182` or while the parameter dialog is open.

- The panel has 18 action controls (`controls.len() == 18`, `Close` last): 8 swatches, 3 equal-width line-style buttons (`Solid` / `Dashed` / `Dotted`), 3 width presets (`1.5`, `3.0`, `6.0`), fill, percentage labels and reset. `OverlayStyleEditorAction::SetCustomColor(Color)` sets a custom color; `SetLineWidth(width)` accepts any finite value in `0.5..=8.0` and returns `false` on NaN or out-of-range values. Inapplicable controls and controls on locked objects are disabled.
- The bottom hex box (`OverlayStyleEditorLayout::hex_input_rect`) focuses the chart on click with an empty buffer and accepts `#RRGGBB` or `#RRGGBBAA` (Enter prepends `#` if omitted). Valid Enter commits and exits input mode; invalid input turns the border red, stays in input mode and leaves the Overlay unchanged. Backspace deletes and clears the error; Escape cancels. Delete and arrow keys are swallowed while active. Clicking another button, closing the panel, changing selection, opening the parameter dialog or shrinking the window to hide the panel exits input mode. Locked objects show a translucent, unclickable hex box.
- `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` returns `Err` (no state change) on bad format, `Ok(false)` when unselected, locked or unchanged, and `Ok(true)` on applying a new color. Read-only `overlay_style_hex_input_rect()` and `overlay_style_hex_input_state() -> Option<(&str, bool)>` (`(buffer, has_error)`) return `None` when the panel is hidden (no stale buffers).

## Querying and removing in bulk

- `OverlayFilter { kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` defaults to all `None`; `matches(&Overlay)` ANDs all `Some` fields. `view.overlay_ids(&filter) -> Vec<OverlayId>` returns matching ids in draw order, read-only.
- `view.remove_overlays(ids: &[OverlayId], cx) -> OverlayRemoval` deduplicates by first input occurrence and returns `OverlayRemoval { removed, skipped_locked, skipped_unknown }`, each in first-input order without repeats. Locked ids go to `skipped_locked` (never force-deleted), unknown ids to `skipped_unknown`. Only when `removed` is non-empty does one cleanup emit a single `OverlaysChanged` and at most one `SelectionChanged` (selection cleared only if the selected Overlay was removed), `OverlaysChanged` before `SelectionChanged`. Empty or all-skipped calls have zero side effects (no revision change, `notify`, events, or crosshair/draft clearing).
- `view.remove_overlays_matching(&filter, cx) -> OverlayRemoval` resolves `overlay_ids(&filter)` then calls `remove_overlays`. With `locked: None`, matching locked objects appear in `skipped_locked`; to remove only unlocked objects pass `OverlayFilter { locked: Some(false), ..Default::default() }`. Unlike these methods, `clear_overlays` still force-removes every Overlay including locked ones.

## Toolbar

- With `overlay_toolbar = true` and `overlay_toolbar_groups = false` (the default), the toolbar is a flat row of 21 buttons (22 when `theme_toggle` is enabled): Select, the 18 tools, Delete and Lock, plus the optional Theme toggle. Buttons wrap to the available width.
- With `overlay_toolbar_groups = true`, the 18 tools are folded into four dropdown groups (Lines, Levels, Shapes, Text) and the top level keeps only Select, the four groups, Delete, Lock and the optional Theme button.
- In an expanded group menu, ArrowDown / Tab move forward, ArrowUp / Shift+Tab move backward, Home / End jump to the ends, Enter or Space commits the highlighted tool, and Escape closes the menu.
- Both the flat toolbar and the grouped toolbar are optional; hosts that render their own UI can drive the same actions programmatically through `apply_overlay_toolbar_action`.

## Persisting with overlay_store

`klinegp::overlay_store` saves and restores Overlays as versioned JSON that contains only data coordinates and style, never screen pixels or bar indices.

- `OVERLAY_FORMAT_VERSION` is `2`; `serialize_overlays` writes `"version": 2`, `"color": {"palette": ...}` (no `color_index` in v2 output) and snake_case `"solid"` / `"dashed"` / `"dotted"` line styles. The version field belongs to the envelope, not to individual Overlays.
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>` validates every Overlay first and produces the JSON envelope; failure produces no partial output.
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>` accepts versions `1..=2` (`1` and `2`). Version `0` or `> 2` returns `UnsupportedVersion { found, expected: 2 }`. Reading v1 maps `color_index` to `OverlayColor::Palette(...)` and accepts `"Solid"` / `"Dashed"`; if `color` and `color_index` are both present, `color` wins. The next `serialize_overlays` saves the upgraded v2 format.
- Errors are `OverlayEnvelopeError::Json`, `UnsupportedVersion { found, expected }`, `InvalidOverlay { index, source }` and `DuplicateId { index, id }`, so unknown versions, invalid Overlays and duplicate ids are rejected rather than silently repaired.

In v2 JSON, `OverlayId` is a number and `kind` keeps variant-name strings like `"TrendLine"`, while `line_style` is snake_case and `color` is an object; `text` appears only on textual tools:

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

A save/restore round trip is three calls:

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

Persisting the JSON text (a file, a database column, host settings) is the host's responsibility; `overlay_store` performs no I/O.

## Limits

- No custom Overlay registration: the 18 built-in tools are fixed; event markers are a separate layer and are not stored in `overlay_store`.
- Text tools have no in-canvas editor, no IME composition support and no font or size control; text is single-line plain text, fixed at 12 px, up to 160 characters.
- `Brush` holds at most 1024 anchors and has no per-point handles, pressure sensitivity or eraser.
- No multi-select, style copy or undo stack. Line widths must be finite in `0.5..=8.0` (panel presets 1.5 / 3 / 6, or any value in range via `SetLineWidth` or code); `OverlayColor::Custom` sets custom RGBA, while fill opacity stays fixed and there is no separate global opacity control.
- The grouped toolbar adds no custom grouping, reordering or search.
- Style edits, text edits and lock changes are not persisted automatically; call `serialize_overlays` when the host wants to save them.

## Related

- [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) — full public surface, including the separate event-marker layer.
- [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html) — indicator instances that share the panes and style panels.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — grouped method tables for Overlay and toolbar APIs.
- [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html) — the browser preview that exercises the drawing tools interactively.

---

Source: https://pengwow.github.io/KLineGP/guide/overlays.html
