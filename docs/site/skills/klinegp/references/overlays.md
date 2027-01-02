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

## Selection, marquee and grouped dragging

- Selection is ordered by draw order. `selected_overlays()` returns every selected id, while `selected_overlay()` is the primary id (the last selected, or the object showing handles). Hidden objects are never selected; candidate ids are deduplicated and filtered to visible objects.
- `select_overlays(ids, primary, cx)` atomically replaces the selection; `toggle_overlay_selection(id, cx)` toggles one visible object; `clear_overlay_selection(cx)` and `select_all_overlays(cx)` provide bulk selection. Each returns whether state changed.
- Hold the platform primary modifier (Command on macOS, Control elsewhere) and click an Overlay to toggle it without starting a drag. Shift+drag on empty plot draws a marquee and selects the visible Overlays intersecting the rectangle on release; an empty marquee clears the selection. A plain click on empty plot still clears the selection.
- Dragging any selected unlocked object moves the whole selected group by the same snapped time/price delta; locked members stay fixed. Anchor handles remain available for single-object editing.
- Bulk edits: `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected` and `delete_selected_overlays`. Style patches only alter the provided fields; locked objects are skipped where applicable. Locking, hiding or deleting selected objects updates the primary selection (falling back to the last selected id or `None`).

## Undo, redo and transactions

- Every Overlay mutation that changes state records history outside a transaction: creation, deletion, anchor drag, drawing, style, text, lock, visibility, selection changes caused by those operations, bulk edits, cut/paste/duplicate and workspace restore (which clears history).
- `history_depth()` returns `(undo, redo)`; `can_undo()` / `can_redo()` query availability; `undo(cx)` / `redo(cx)` restore Overlays and selection; `clear_edit_history(cx)` drops both stacks. `ChartConfig::history_capacity` defaults to `DEFAULT_HISTORY_CAPACITY` (100); `0` disables recording while still allowing direct edits.
- Host multi-step edits call `begin_edit_transaction()` and then `commit_edit_transaction(cx)` to coalesce all changes into one undo entry, or `cancel_edit_transaction(cx)` to restore the pre-transaction snapshot. Pointer drags, drawing and marquee gestures use the same transaction mechanism.
- `undo` and `redo` return false and change nothing while a parameter dialog is open, a text edit is waiting for the host, an active pointer session or gesture transaction exists, or a pane divider is being dragged. New edits clear the redo stack. Actual changes emit `OverlaysChanged` and/or `SelectionChanged`, plus `HistoryChanged` when stack depth changes.

## Clipboard, offsets and duplication

- `copy_selected_overlays()` returns `Option<OverlayClipboard>` for the current selection (including locked or hidden objects) without changing history; no selection returns `None`. The in-view copy is also the source for the paste hotkey.
- `cut_selected_overlays(cx)` copies and deletes the selection atomically only when every selected object is unlocked and the selection is non-empty; a mixed locked selection returns `None` with zero side effects. `paste_overlays(&clipboard, offset, cx)` validates the entire payload first, allocates fresh ids after the current maximum, preserves relative anchors, style, text and visibility, unlocks the copies, selects them (primary is the last new id) and records one history entry. `duplicate_selected_overlays(cx)` copies and pastes with a fixed time offset, independent of the crosshair.
- `PasteOffset` choices: `None` keeps anchors unchanged; `Data { time_ms, price }` shifts every anchor by the same finite delta (non-finite or overflow results are rejected); `Auto` uses the main crosshair when present, mapping the clipboard anchor bounding-box center to the crosshair time and price; without a crosshair it shifts by 10 × the median spacing of adjacent closed bars, falling back to `Period::nominal_ms() × 10` when fewer than two bars exist and returning `OverlayClipboardError::InsufficientBarSpacing` for week/month/year periods without a nominal span. Any failure leaves state, selection and history untouched.
- `OverlayClipboard { version, overlays }` uses `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`; `OverlayClipboard::new` rejects empty lists, invalid Overlays and duplicate ids while preserving original ids in the payload. Through the facade, `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` produce and parse the JSON envelope and return `ClipboardEnvelopeError` for JSON, version, empty, invalid Overlay or duplicate-id errors; legacy v1 Overlay fields such as `color_index` remain readable.
- Clipboard JSON is host-managed: the host may round-trip it through the system clipboard or storage and paste into this or another view. Pasting into a view with a different maximum id still allocates fresh ids. The internal copy slot is not persisted and is not part of workspace snapshots.

## Text editing and the IME gate

The 0.7.0 IME spike did not complete real CJK IME verification on supported platforms, so the IME gate failed and the release ships the host-modal fallback rather than an ASCII-only inline editor.

- `begin_overlay_text_edit(id, cx)` accepts only an existing, visible, unlocked `SimpleAnnotation` or `SimpleTag`; otherwise it returns false with no side effects. On success it sets a waiting-for-host edit state, blocks undo/redo and canvas gestures, and emits `OverlayTextEditRequested { overlay, current_text }`. Double-clicking a textual Overlay uses the same entry.
- The host edits with any modal input control (including its own IME handling) and calls `commit_overlay_text_edit(id, text, cx)` or `cancel_overlay_text_edit(cx)`. Commit validates with `validate_overlay_text` and `Overlay::validate` (non-empty, single line with no control characters, at most 160 Unicode scalars; newlines are rejected) and writes through `ChartState::set_overlay_text`, recording one history entry. Success clears the edit state and emits `OverlaysChanged` before `OverlayTextEditClosed { overlay, committed: true }`; invalid text, a hidden/locked object or a mismatched id returns false and keeps the edit state. Committing the current text closes with `committed: false` and no history. Cancel never writes and emits `OverlayTextEditClosed { overlay, committed: false }`.
- Escape, a click outside (any canvas mouse down), object deletion/hiding/locking and a successful workspace restore automatically cancel the edit and emit exactly one `OverlayTextEditClosed { committed: false }`. Focus loss does not cancel the edit, because the host modal normally opens in its own window and takes focus; the host closes the session with commit or cancel. A failed workspace restore keeps the edit state. While waiting, other keyboard, wheel and pointer gestures are blocked; `editing_overlay_text()` returns the target id.
- Text remains single-line plain text at a fixed 12 px; there is no rich text, multiline or font/size control. `Overlay::validate` rules are unchanged.

## Workspace snapshots

`klinegp::workspace_store` captures and restores the editable workspace as versioned JSON (`WORKSPACE_FORMAT_VERSION = 2`, nested overlay document version `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`). Version 2 stores the chart time zone as `WorkspaceTimeZone` (`fixed` or `iana`); v1 documents still read (`display.timezone_minutes` maps to a fixed zone) and are written back as v2. Reading or applying an IANA zone requires the `iana-timezone` feature.

- `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` includes Overlays, indicator instances and configurations, pane layout (height ratios and Y axes), `chart_style`, `display` options, `time_zone` and `theme_overrides`. Custom resolvers return `WorkspaceError::UnsupportedTimeZone`. It excludes market data, viewport, auto-follow, selection, active tool, marker hover/pin, locale, hotkeys, `SymbolMeta` and window structure.
- `serialize_workspace(&envelope) -> Result<String, WorkspaceError>` and `deserialize_workspace(&str) -> Result<WorkspaceEnvelope, WorkspaceError>` validate the full envelope strictly; unknown fields, unsupported versions, invalid Overlays, duplicate ids and invalid values are rejected with no partial result.
- `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy }) -> Result<RestoreReport, WorkspaceError>` restores atomically. `RestoreStrategy::Strict` (default) rejects any inconsistency; `RestoreStrategy::SkipUnknown` skips only unregistered custom indicator definitions and reports them in `RestoreReport.skipped_indicators`; a skipped indicator still referenced by a pane or layout is an error. Any validation/build failure leaves the view untouched. Success replaces the workspace fields, clears selection, active tool, parameter dialog, style input, marker hover/pin, crosshair, interaction transients and edit history, cancels a pending text edit, and keeps series data, viewport, auto-follow, base theme, locale, hotkeys and host markers.

## Limits

- No custom Overlay registration: the 18 built-in tools are fixed; event markers are a separate layer and are not stored in `overlay_store`.
- Text editing is the host-modal fallback in 0.7.0 because the IME gate did not pass; there is no in-canvas inline editor or IME composition. Text is single-line plain text, fixed at 12 px, up to 160 characters, with no font or size control.
- `Brush` holds at most 1024 anchors and has no per-point handles, pressure sensitivity or eraser.
- Line widths must be finite in `0.5..=8.0` (panel presets 1.5 / 3 / 6, or any value in range via `SetLineWidth` or code); `OverlayColor::Custom` sets custom RGBA, while fill opacity stays fixed and there is no separate global opacity control.
- Undo history is in-memory only (default capacity 100, not persisted in workspace snapshots); there are no default Undo/Redo key bindings, so hosts call `undo`/`redo` directly.
- The grouped toolbar adds no custom grouping, reordering or search.
- Style edits, text edits and lock changes are not persisted automatically; call `serialize_overlays` or `capture_workspace` when the host wants to save them.

## Related

- [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) — full public surface, including the separate event-marker layer.
- [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html) — indicator instances that share the panes and style panels.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — grouped method tables for Overlay and toolbar APIs.
- [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html) — the browser preview that exercises the drawing tools interactively.

---

Source: https://pengwow.github.io/KLineGP/guide/overlays.html
