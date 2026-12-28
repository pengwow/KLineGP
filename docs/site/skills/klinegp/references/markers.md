# Event Markers

The event-marker layer draws optional read-only annotations that the host owns and supplies. Markers are display data drawn on the main price pane. They are completely separate from `Overlay`, the drawing toolbar and `overlay_store`, and they carry no built-in buy, sell, order or strategy semantics.

## Positioning

- The host owns the marker data and passes a complete list to the view. Nothing is shown until the host calls `replace_markers`.
- Markers are pure display data and never enter the `Overlay` list, the drawing tools or `overlay_store`.
- Markers are drawn on the main price pane only. Indicator panes, volume panes and other panes do not render markers.
- The view never allocates marker ids, rewrites the list, sorts it or persists it; the host assigns ids and keeps its own order.

## Data model

`ChartMarker` is the unit of data. Its fields are:

| Field | Type | Meaning |
|---|---|---|
| `id` | `MarkerId` | Host-assigned stable identifier (`MarkerId(pub u64)`); must be unique within the list. |
| `anchor` | `MarkerAnchor` | Where the bubble attaches: a bar's high/low point or an exact time and price point. |
| `label` | `String` | Short text shown inside the bubble. |
| `style` | `MarkerStyle` | Colour selection from the theme palette. |
| `detail` | `Option<MarkerDetail>` | Optional structured text for hover summary and pinned detail; markers without detail are not interactive. |

`MarkerAnchor` selects one of two attachment modes:

| Variant | Fields | Meaning |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | Attaches to the high or low of the bar whose timestamp exactly equals `time_ms`. If no bar in the current `Series` has that exact timestamp, the marker is skipped for that frame only. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | Attaches to an exact continuous time and price point using the main price scale. |

Supporting types:

- `MarkerSide::{Above, Below}` places the bubble above or below the anchor; a `Bar` anchor uses the bar's high for `Above` and its low for `Below`.
- `MarkerStyle { color_index: u8 }` indexes the theme's 8-colour `series_palette` and must be in `0..8`; the default is 0.
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` holds card text. A missing `title` falls back to the marker `label`; a missing `summary` uses the first entry of `lines`; at least one text item must be present.

`ChartMarker::new(id, anchor, label)` constructs and validates a marker with default style and no detail. `with_style` and `with_detail` attach style and detail; `validate()` checks every field.

## Validation limits

| Rule | Limit |
|---|---|
| Marker id | Unique within the list; duplicate ids fail with `MarkerError::DuplicateId`. |
| Bubble label | Non-empty single-line text without control characters, at most 32 characters. |
| Detail title | At most 64 characters. |
| Detail summary | At most 120 characters. |
| Detail lines | At most 8 entries, each at most 160 characters. |
| Colour index | `color_index < 8`; otherwise `MarkerError::InvalidColorIndex`. |
| Anchor numbers | `time_ms` and `price` must be finite; otherwise `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` validates every marker and rejects duplicate ids, returning the first error. Errors can identify fields through `MarkerTextField::{Label, Title, Summary, DetailLine}` and `MarkerAnchorField::{TimeMs, Price}`.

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
| `hovered_marker()` | Marker id currently showing a hover summary, or `None`. |
| `active_marker()` | Marker id whose detail card is pinned, or `None`. |
| `dismiss_marker_detail(cx)` | Closes only the pinned detail card; returns `false` when no marker is pinned. It does not modify the marker list or set a hovered marker. |

- Validation is transactional: the view computes and validates the whole list before touching any state, so a single invalid marker rejects the entire submission.
- The view keeps the host order and never reallocates or reorders ids.
- A successful submission invalidates the scene cache, requests a repaint and emits the appropriate marker events.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerSide, MarkerStyle};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_style(MarkerStyle { color_index: 3 })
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

- Bubble metrics are fixed: 12px font, 22px height, 8px left and right padding, 11px corner radius, an 8px gap to the anchor, a 4px stack gap on the same side, a 4px inset from the plot edges and a 1px leader line.
- Bubbles on the same side are laid out deterministically in host order; when a bubble would collide, later bubbles in the list move further outward.
- A marker is skipped for the current frame when there is no valid position, the exact bar does not exist, the anchor falls outside the plot, or the bubble is wider than the plot. Skipping never mutates the host list.
- Bubbles avoid only other bubbles. They may overlap candles, indicator lines, axis ticks or the legend.
- The detail card uses estimated text widths with wrapping and truncation; it does not scroll. Its maximum width is `MARKER_CARD_MAX_WIDTH` (320 logical px), further limited by the plot width.

## Interaction

- Only markers with a `MarkerDetail` are interactive. Markers without detail still draw their bubbles but ignore hover and click.
- Hovering an interactive bubble shows a summary card. A left click pins the marker and opens the full card with title, summary and every detail line.
- Clicking another interactive bubble switches the pinned marker. Clicking the currently pinned bubble unpins it and returns to hover.
- A click inside the card is consumed and keeps the card open. A click outside or `Escape` closes the pinned card.
- While a marker card is visible, the OHLC tooltip is suppressed; after the card closes the original `TooltipFormatter` returns.
- Pointer leave or focus loss clears only the hover and keeps a pinned marker.
- When a marker is removed, loses its detail or cannot be drawn, invalid hovered or pinned state is cleared without rewriting the host list.

## Yielding rules

Marker interaction yields to higher-priority interactions:

- An active drawing tool, Overlay objects or handles, and any active draw or drag session.
- Divider drags between panes, an open parameter dialog and the Overlay style panel.
- An expanded grouped toolbar menu.

While any of those is active, hover is cleared and clicks pass through to the normal hit-testing path.

## Events

Marker changes are reported through two `ChartEvent` variants:

- `MarkersChanged { markers: Vec<ChartMarker> }` fires when `replace_markers` or `clear_markers` actually changes the list.
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` fires when hover or pinned state changes.

See [Events](https://pengwow.github.io/KLineGP/guide/events.html) for payloads, dispatch order and subscription APIs. Hosts that never call `replace_markers` receive no marker events.

## Limits

- Markers are read-only: there is no marker creation, editing, dragging or deletion from the chart.
- Markers draw on the main price pane only; indicator panes and other panes are not supported.
- No icon or image graphics, custom shapes, arbitrary RGB colours, rich text or animations are supported; only the 8-colour palette index is available.
- No per-marker keyboard navigation, Tab focus or accessibility semantics are provided, and markers cannot be opened or selected programmatically.
- Markers are not written to `overlay_store`. After the `Series` changes the host must re-submit markers according to time semantics; stale anchors are skipped for the frame.
- Card text uses estimated widths and truncation, with no scrolling; dense markers may be skipped at the plot edges.

## Related

- [Events](https://pengwow.github.io/KLineGP/guide/events.html) — the twelve chart events and how marker events are dispatched.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — user-drawn objects that are separate from read-only markers.
- [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) — the full feature surface and global boundaries.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — the grouped marker methods on `KLineChartView`.

---

Source: https://pengwow.github.io/KLineGP/guide/markers.html
