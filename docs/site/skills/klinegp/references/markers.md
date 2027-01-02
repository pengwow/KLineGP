# Event Markers

The event-marker layer draws optional read-only annotations that the host owns and supplies. Markers are display data: each `ChartMarker` names the pane it belongs to through `pane` (default `PaneId(0)`, the main price pane), so a marker can attach to the main pane or to any indicator/volume pane in the effective layout. They are completely separate from `Overlay`, the drawing toolbar and `overlay_store`, and they carry no built-in buy, sell, order or strategy semantics.

## Positioning

- The host owns the marker data and passes a complete list to the view. Nothing is shown until the host calls `replace_markers`.
- Markers are pure display data and never enter the `Overlay` list, the drawing tools, `overlay_store` or `workspace_store`.
- A marker is drawn only when its `pane` exists in the effective layout, has a valid plot and has a primary `PriceScale`. Unknown panes, panes hidden by maximizing another pane, and panes without a primary price scale are skipped for that frame (see [Layout statistics](#layout-statistics)).
- The view never allocates marker ids, rewrites the list, sorts it or persists it; the host assigns ids and keeps its own order.

## Data model

`ChartMarker` is the unit of data. Its fields are:

| Field | Type | Meaning |
|---|---|---|
| `id` | `MarkerId` | Host-assigned stable identifier (`MarkerId(pub u64)`); must be unique within the list. |
| `pane` | `PaneId` | Pane the marker belongs to; `PaneId(0)` is the main price pane. `ChartMarker::new` sets `PaneId(0)`; `with_pane(pane)` changes it. |
| `anchor` | `MarkerAnchor` | Where the marker attaches: a bar's high/low point or an exact time and price point. |
| `label` | `String` | Short text shown inside Bubble/Flag shapes; for Dot it is not drawn but remains the detail card title fallback. |
| `style` | `MarkerStyle` | Colour (`OverlayColor`) and shape (`MarkerShape`). |
| `detail` | `Option<MarkerDetail>` | Optional structured text for hover summary and pinned detail; markers without detail are not interactive. |

`MarkerAnchor` selects one of two attachment modes:

| Variant | Fields | Meaning |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | Attaches to the high or low of the bar whose timestamp exactly equals `time_ms`. If no bar in the current `Series` has that exact timestamp, the marker is skipped for that frame only. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | Attaches to an exact continuous time and price point using the pane's primary price scale. |

Supporting types:

- `MarkerSide::{Above, Below}` places the marker above or below the anchor; a `Bar` anchor uses the bar's high for `Above` and its low for `Below`.
- `MarkerStyle { color: OverlayColor, shape: MarkerShape }` selects the colour and shape. `MarkerStyle::default()` is `OverlayColor::Palette(0)` with `MarkerShape::Bubble`. `MarkerStyle::validate()` accepts `OverlayColor::Palette(index)` with `index < 8` and every `OverlayColor::Custom(Color)` RGBA; an out-of-range palette index maps to `MarkerError::InvalidColorIndex { color_index }`. The legacy `color_index: u8` field was removed in 0.8.0 — use `color: OverlayColor::Palette(n)` instead.
- `MarkerShape::{Bubble, Dot, Flag}`: `Bubble` (default) is the rounded capsule label; `Dot` is a fixed 8×8 dot at the anchor; `Flag` is a compact padded rectangular label. See [Layout and collision avoidance](#layout-and-collision-avoidance) for geometry and avoidance rules.
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` holds card text. A missing `title` falls back to the marker `label`; a missing `summary` uses the first entry of `lines`; at least one text item must be present.

`ChartMarker::new(id, anchor, label)` constructs and validates a marker with `pane: PaneId(0)`, default style and no detail. `with_pane`, `with_style` and `with_detail` attach those values; `validate()` checks every field.

## Validation limits

| Rule | Limit |
|---|---|
| Marker id | Unique within the list; duplicate ids fail with `MarkerError::DuplicateId`. |
| Bubble label | Non-empty single-line text without control characters, at most 32 characters. |
| Detail title | At most 64 characters. |
| Detail summary | At most 120 characters. |
| Detail lines | At most 8 entries, each at most 160 characters. |
| Colour | `MarkerStyle::color` must pass `OverlayColor::validate()`: `Palette(index)` requires `index < 8`, otherwise `MarkerError::InvalidColorIndex { color_index }`; `Custom` RGBA is always accepted. |
| Anchor numbers | `time_ms` and `price` must be finite; otherwise `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` validates every marker and rejects duplicate ids, returning the first error. Errors can identify fields through `MarkerTextField::{Label, Title, Summary, DetailLine}` and `MarkerAnchorField::{TimeMs, Price}`. The `pane` field is not validated by `validate_markers`: `MarkerError` does not gain a pane variant, and layout skips panes that are unavailable in the effective layout.

| `MarkerError` variant | Meaning |
|---|---|
| `DuplicateId { id }` | The same `MarkerId` appears more than once in the list. |
| `InvalidLabel` | The label is empty, whitespace-only, multiline or contains control characters. |
| `InvalidDetail` | The detail contains no text, a blank or control-character line, or too many lines. |
| `TextTooLong { field, max_chars }` | A text field exceeds its character limit. |
| `InvalidColorIndex { color_index }` | The palette index is 8 or greater. |
| `NonFiniteAnchor { field }` | An anchor coordinate is not finite. |

## Submitting and validating

| View method | Behaviour |
|---|---|
| `replace_markers(markers, cx)` | Validates the complete list first with `validate_markers` and returns `Result<(), MarkerError>`. On failure the old markers, interaction state, cache and events stay unchanged. An identical list is a no-op. On success the marker revision increments; hovered or pinned ids survive only when the id still exists and still has a `MarkerDetail`, and an existing pinned marker clears the hovered marker. |
| `clear_markers(cx)` | Clears all markers plus hover and pinned state; returns `false` when the list is already empty. |
| `markers()` | Returns the current markers in host order; empty until `replace_markers` is called. |
| `marker_layout_stats()` | Returns `MarkerLayoutStats` from the most recently built scene; default values before any scene has been built (GPUI `KLineChartView`). |
| `hovered_marker()` | Marker id currently showing a hover summary, or `None`. |
| `active_marker()` | Marker id whose detail card is pinned, or `None`. |
| `dismiss_marker_detail(cx)` | Closes only the pinned detail card; returns `false` when no marker is pinned. It does not modify the marker list or set a hovered marker. |

- Validation is transactional: the view computes and validates the whole list before touching any state, so a single invalid marker rejects the entire submission.
- The view keeps the host order and never reallocates or reorders ids.
- A successful submission invalidates the scene cache, requests a repaint and emits the appropriate marker events.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide, MarkerStyle, OverlayColor, PaneId};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_pane(PaneId(1))
.with_style(MarkerStyle {
    color: OverlayColor::Palette(3),
    shape: MarkerShape::Flag,
})
.with_detail(MarkerDetail {
    title: Some("Q4 earnings".to_owned()),
    summary: Some("Revenue beat guidance".to_owned()),
    lines: vec![
        "Revenue +12% year over year".to_owned(),
        "Guidance raised".to_owned(),
    ],
});

view.replace_markers(vec![marker], cx).expect("valid markers");
```

## Layout and collision avoidance

`layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)` lays out every effective pane; `layout_marker_frame` and `layout_marker_bubbles` remain single-pane wrappers for `PaneId(0)`. All coordinates are scene-local logical pixels.

- **Bubble** (default): 12px text, 22px height, 8px left/right padding, 11px corner radius, an 8px gap to the anchor and a 1px leader line. The label is centred on the anchor x and clamped to 4px inside the plot horizontally; Above top is `anchor.y - 8 - 22`, Below top is `anchor.y + 8`. Bubble is a label shape and participates in avoidance.
- **Dot**: a fixed `8 × 8` dot (radius 4) centred on the anchor projection. It draws no text and no leader, does not avoid or push other shapes, and its hit rectangle is the dot's bounding box. Its `label` is still required and is used as the detail card title fallback.
- **Flag**: a compact rectangular label, 18px high, 6px left/right padding, 2px corner radius, centred on the anchor x and clamped 4px inside the plot horizontally; it uses the same 8px gap and the same 1px anchor-to-label leader line as Bubble. Flag is a label shape and participates in avoidance.
- Geometry constants exported by `klinegp-core`: `MARKER_DOT_DIAMETER` (8.0), `MARKER_FLAG_HEIGHT` (18.0), `MARKER_FLAG_PAD_X` (6.0), `MARKER_FLAG_RADIUS` (2.0), `MARKER_BUBBLE_HEIGHT` (22.0), `MARKER_BUBBLE_PAD_X` (8.0), `MARKER_BUBBLE_RADIUS` (11.0), `MARKER_ANCHOR_GAP` (8.0), `MARKER_STACK_GAP` (4.0), `MARKER_EDGE_MARGIN` (4.0) and `MARKER_LEADER_WIDTH` (1.0).
- Avoidance is grouped by `(pane, side)`: markers in different panes never collide, and each pane splits into `Above` and `Below` groups. Label shapes (Bubble and Flag) are placed one by one in **host list order**; when a rectangle intersects an already placed one, it is pushed away from the anchor until it clears or exceeds the plot's 4px inset. For equal heights each step equals the shape's own height plus `MARKER_STACK_GAP` (26px for Bubble, 22px for Flag); with mixed heights the blocker's outer edge is the base: Above top = `blocker.top - MARKER_STACK_GAP - own height`, Below top = `blocker.bottom + MARKER_STACK_GAP`, keeping at least 4px between neighbours. A marker with no room is skipped for that frame (`no_slot`); it never flips side and never moves an already placed shape. Dot neither avoids nor blocks other shapes, so dots and labels may overlap.
- A label wider than `plot.width - 2 × 4px` is skipped and counted as `too_wide`.
- `MarkerFrameLayout.bubbles` keeps its name and holds every placed marker shape: ordered by effective pane order, then by host list order within each pane (shape does not reorder markers). `hit_marker_bubble` searches that list in reverse, so the visually topmost shape wins. Hit testing uses the final layout, so drawing and hit rectangles never drift apart.
- At most one detail card is laid out per frame; active wins over hovered. The card is positioned inside the owning pane's plot with the existing rules (14px right of the shape, left when it does not fit, then clamped to 6px margin), and its accent/border colour uses the marker's resolved `OverlayColor`; text sizing and truncation are unchanged.
- Skip reasons are per frame and never mutate the host list. Priority per marker: `unknown_pane` (pane not in the effective layout or no primary `PriceScale`) → `missing_bar` (Bar anchor has no exact timestamp / data missing) → `non_finite_anchor` (projection non-finite) → `outside_plot` (anchor outside the pane plot) → label shapes only: `too_wide` → `no_slot`.

## Layout statistics

`MarkerLayoutStats` is produced with every frame and exposed as `MarkerFrameLayout.stats`; `KLineChartView::marker_layout_stats()` returns the statistics of the most recently built scene (default values before any scene).

| Field | Meaning |
|---|---|
| `total` | Markers in the host list. |
| `placed` | Shapes placed this frame. |
| `skipped` | Markers skipped this frame. |
| `bubbles` / `dots` / `flags` | Placed shapes by shape. |
| `skipped_unknown_pane` | Pane missing from the effective layout or lacking a primary scale. |
| `skipped_missing_bar` | Bar anchor without an exact timestamp or with missing data. |
| `skipped_non_finite_anchor` | Non-finite projection/conversion (including a non-finite viewport). |
| `skipped_outside_plot` | Anchor outside its pane plot; a finite non-positive `bar_width` is also classified here. |
| `skipped_too_wide` | Label shape wider than the plot inset allows. |
| `skipped_no_slot` | No avoidance position inside the plot. |
| `max_stack_depth` | Largest number of successfully placed label shapes on one `(pane, side)`, including the first; 0 with no label shapes. This is a placement count, not a claim about the collision chain depth. |

- Invariants for every frame: `total == placed + skipped`, `skipped == sum of skipped_* fields`, and `placed == bubbles + dots + flags`.
- Lifecycle: `layout_marker_frame*` attaches the stats to `MarkerFrameLayout.stats`; `BuiltScene.marker_layout` caches it with the scene. `replace_markers`/`clear_markers` and viewport changes do not reset the statistics; they update after the next successful prepaint. A layout change that clears the scene cache returns defaults until that scene is rebuilt.

## Interaction

- Only markers with a `MarkerDetail` are interactive. Markers without detail still draw but ignore hover and click.
- Hovering an interactive placed marker shows a summary card; the hit rectangle is the final shape rectangle (the Dot bounding box for Dot). A left click pins the marker and opens the full card with title, summary and every detail line.
- Clicking another interactive marker switches the pinned marker. Clicking the currently pinned marker unpins it and returns to hover.
- A click inside the card is consumed and keeps the card open. A click outside or `Escape` closes the pinned card.
- While a marker card is visible, the OHLC tooltip is suppressed; after the card closes the original `TooltipFormatter` returns.
- Pointer leave or focus loss clears only the hover and keeps a pinned marker.
- When a marker is removed, loses its detail or cannot be drawn (skipped, off-screen or no slot), invalid hovered or pinned state is cleared without rewriting the host list.
- **Keyboard navigation** (GPUI): `HotkeyAction::PreviousMarker` and `HotkeyAction::NextMarker` are bound to `[` and `]` by default among unmodified keys. The navigable set is the markers placed in the current layout (any shape, any pane) that carry a `MarkerDetail`; they are ordered by anchor time ascending with ties following the host list order, wrapping at both ends. With an active marker inside the set, Previous/Next moves to its neighbour; without one (or when the active marker is stale or not in the set), Next selects the first and Previous the last. Selecting sets `active_marker`, clears `hovered_marker` and emits the existing `MarkerInteractionChanged` event once; it does not write history or change the viewport or Overlays. With no target the key is not consumed. Pinned cards follow the existing card/input-yield rules (`marker_cards_allowed`); see [Interaction & Hotkeys](https://pengwow.github.io/KLineGP/guide/interaction.html).

## Persistence: `marker_store`

`klinegp::marker_store` (also re-exported at the `klinegp` crate root) converts a full marker list to versioned JSON and back. It is a pure codec: it performs no file I/O, does not load automatically and never calls `replace_markers` on a view.

- `MARKER_FORMAT_VERSION = 1`; the document is `{"version":1,"markers":[...]}` with one object per `ChartMarker` using the fields `id`, `pane`, `anchor`, `label`, `style` and `detail`. JSON forms: anchors `{"bar":{"time_ms":...,"side":"above"}}` or `{"point":{"time_ms":...,"price":...,"side":"below"}}`; style `{"color":{"palette":2},"shape":"bubble"}` or `{"color":{"custom":{"r":...,"g":...,"b":...,"a":...}},"shape":"dot"}`; sides and shapes use snake_case (`above`/`below`, `bubble`/`dot`/`flag`).
- Public API: `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }` with `new` and `validate`, `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` and `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`; `index` is the 0-based position in `markers`.
- Strictness: only `version == 1` is accepted (`0` and `2+` return `UnsupportedVersion`); unknown fields are rejected at every level (envelope, marker, style, detail and inside `MarkerAnchor` payloads), as are unknown enum labels and missing fields. Validation matches `overlay_store`: version first, then a single pass over `markers` that validates the marker at its 0-based index and checks its id against earlier entries; the first failure wins (`InvalidMarker { index, source }` or `DuplicateId { index, id }` for the later entry). `serialize_markers` validates first; any failure returns `Err` and no partial list or JSON.
- `marker_store` v1 is a new format with no older versions to migrate. `overlay_store` v1/v2 are unchanged, `workspace_store` writes v2 and still reads v1, and markers are not part of workspace snapshots.

## Yielding rules

Marker interaction yields to higher-priority interactions:

- An active drawing tool, Overlay objects or handles, and any active draw or drag session.
- Divider drags between panes, an open parameter dialog and the Overlay style panel.
- An expanded grouped toolbar menu.

While any of those is active, hover is cleared and clicks pass through to the normal hit-testing path. The parameter dialog and the style-panel hex input consume keyboard input before hotkeys, so `[`/`]` do not navigate while they are active; with the grouped toolbar menu expanded, marker navigation still selects an active marker when a target exists, but the pinned card stays hidden while `marker_cards_allowed` is false (parameter dialog, grouped menu or style panel open), matching the existing card-yield rules.

## Events

Marker changes are reported through two `ChartEvent` variants:

- `MarkersChanged { markers: Vec<ChartMarker> }` fires when `replace_markers` or `clear_markers` actually changes the list; the payload carries the new fields (`pane`, `style.color`, `style.shape`).
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` fires when hover or pinned state changes, including keyboard navigation.

See [Events](https://pengwow.github.io/KLineGP/guide/events.html) for payloads, dispatch order and subscription APIs. Hosts that never call `replace_markers` receive no marker events. Linking groups never exchange markers, active markers or cards.

## Limits

- Markers are read-only: there is no marker creation, editing, dragging or deletion from the chart.
- Markers can target any pane in the effective layout, but anchoring uses only that pane's primary price axis; secondary Y axes do not anchor markers. Panes hidden by maximizing another pane are skipped for the frame.
- Only the three built-in shapes are available (`Bubble`, `Dot`, `Flag`); there are no custom shapes, icons, images, rich text or animations, and Dot intentionally draws no label text.
- Colours are `OverlayColor::Palette(index)` for the 8-colour `series_palette` or `OverlayColor::Custom(Color)` RGBA.
- Keyboard navigation (`[`/`]`), hover summary cards and pinned detail cards are GPUI-only; the TUI tracks marker hover state without drawing a hover summary card, and has no fixed detail card, keyboard marker navigation or `ChartLinkGroup` linking (see [Terminal TUI](https://pengwow.github.io/KLineGP/guide/terminal.html)). There is no Tab focus, per-marker accessibility semantics or programmatic open/select API.
- Markers are not written to `overlay_store` or `workspace_store`. After the `Series` changes the host must re-submit markers according to time semantics; stale anchors are skipped for the frame. Use `marker_store` (host-side) if persistence is needed.
- Card text uses estimated widths and truncation, with no scrolling; dense markers may be skipped at the plot edges.

## Related

- [Events](https://pengwow.github.io/KLineGP/guide/events.html) — the 16 chart events and how marker events are dispatched.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — user-drawn objects that are separate from read-only markers.
- [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) — the full feature surface and global boundaries.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — the grouped marker methods and `marker_layout_stats()` on `KLineChartView`.
- [Interaction & Hotkeys](https://pengwow.github.io/KLineGP/guide/interaction.html) — default `[`/`]` bindings and `ChartLinkGroup` linking.

---

Source: https://pengwow.github.io/KLineGP/guide/markers.html
