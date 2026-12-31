# Errors & Validation

This page is a quick reference for the public error types and validation entry points. KLineGP expresses failure through `Result`, `bool` and `Option` return values; there is no library-level global error callback or logging system. The host records or displays the error and retries when the error is marked as retryable. For the complete type definitions and their documentation, see [docs.rs/klinegp](https://docs.rs/klinegp) and [docs.rs/klinegp-core](https://docs.rs/klinegp-core).

## Validation entry points

| Entry point | Error type |
|---|---|
| `Bar::validate()` and `Tick::validate()` | `BarError`, `TickError` |
| `Series::{from_closed, from_closed_with_turnover, append_closed, prepend_closed, apply_tick}` | `SeriesError` |
| `IndicatorKey::validate()` | `IndicatorParamError` |
| `Overlay::validate()` and `validate_overlays(&[Overlay])` | `OverlayError` |
| `ChartMarker::validate()` and `validate_markers(&[ChartMarker])` | `MarkerError` |
| `OverlayEnvelope::validate()`, `serialize_overlays`, `deserialize_overlays` | `OverlayEnvelopeError` |
| `PriceScale::validate()` | `ScaleError` |
| `IndicatorRegistry::register`, `IndicatorCatalogBuilder::register`, `IndicatorRegistry::build` and View custom indicator creation or updates (`create_registered_indicator`, `set_registered_indicator_params`) | `IndicatorDefinitionError`; `IndicatorBuildError` |
| `KLineChartView::export_svg` | `SvgExportError` |
| `parse_hex_color(&str)`, `KLineChartView::set_selected_overlay_hex_color(hex, cx)` | `HexColorError` |
| `CustomHotkeyBinding::new(id, key, modifiers)` | `HotkeyBindingError` |

## Error types by domain

### Bars, ticks and series

| Error type | Variants |
|---|---|
| `BarError` | `NonFinite { field }`, `InvalidOhlc { open, high, low, close }`, `NegativeVolume { volume }` |
| `TickError` | `NonFinitePrice`, `NonFiniteVolume`, `NegativeVolumeDelta` |
| `SeriesError` | `Bar`, `NonIncreasingTimestamp { previous, got }`, `PrependNotOlder { existing_ts, got_ts }`, `InvalidTick`, `TurnoverLength { expected, got }`, `InvalidTurnover { index }` |

`BarError::NonFinite { field }` names the offending field (`open`, `high`, `low`, `close` or `volume`). `InvalidOhlc` reports the four prices when `high < max(open, close)` or `low > min(open, close)`. `SeriesError` wraps `Bar` and `InvalidTick` transparently and reports timestamps and turnover mismatches with the offending values.

### Indicators

| Error type | Variants |
|---|---|
| `IndicatorParamError` | `WrongCount { expected, got }`, `NonFinite`, `NotInteger { index }`, `OutOfRange { index }`, `InvalidRelation(&'static str)` |
| `IndicatorDefinitionError` | `Invalid(String)`, `Duplicate(IndicatorDefId)` |
| `IndicatorBuildError` | `UnknownDefinition(IndicatorDefId)`, `Invalid(String)` |

Relation constraints carried by `InvalidRelation` include MACD `fast < slow`, SMA `weight <= period`, AO `short < long` and SAR start factor not above the max factor. Call `IndicatorParamError::localized_message(locale)` to get a localized message suitable for display in the parameter dialog.

Band validation runs both at registration (`IndicatorRegistry` / `IndicatorCatalogBuilder`) and runtime build: `other` out of range, self-reference (`other` equal to the Band output's own `OutputId`), or a target output whose `draw` is neither `Line` nor `Step` fails registration with `IndicatorDefinitionError::Invalid` and runtime build with `IndicatorBuildError::Invalid`. `IndicatorOutputStyle::validate()` returns `bool`: `line_width` must be `None` or a finite value in `0.5..=8.0`.

### Overlays and persistence

- `OverlayError::{WrongAnchorCount { kind, expected, got }, NonFiniteAnchor { index, field }, InvalidColorIndex { color_index }, InvalidLineWidth { line_width }, DuplicateId { index, id }, TooManyAnchors { kind, maximum, got }, InvalidText { kind }, TextTooLong { kind, maximum, length }, UnexpectedText { kind }, IdExhausted}`. `InvalidLineWidth` rejects values outside `0.5..=8.0`. `InvalidColorIndex` is returned by `OverlayColor::validate()` for `OverlayColor::Palette` with an index of 8 or more (the error field is still named `color_index`); `OverlayColor::Custom` never fails color validation.
- `OverlayEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidOverlay { index, source }, DuplicateId { index, id }}`, with `OVERLAY_FORMAT_VERSION = 2`. Reading accepts versions `1..=2` (`1` and `2`); `0` or `> 2` yields `UnsupportedVersion { found, expected: 2 }`. Semantic Overlay failures (bad anchors, palette index >= 8, line width outside `0.5..=8.0`) return `InvalidOverlay { index, source }` with the core `OverlayError` as `source`, not a JSON parse error.
- `HexColorError` is a `thiserror` error enum with one variant, `HexColorError::InvalidFormat`. `parse_hex_color` returns it for anything other than trimmed `#RRGGBB` or `#RRGGBBAA` ASCII hex. `set_selected_overlay_hex_color` propagates it as `Err` without modifying state.
- `HotkeyBindingError` implements `std::error::Error` (via `thiserror`): `CustomHotkeyBinding::new` returns `HotkeyBindingError::EmptyId` when `id.trim()` is empty and `HotkeyBindingError::IdTooLong` when `id.len() > 128` bytes (128 bytes exactly is valid). `with_custom_binding` takes an already constructed `CustomHotkeyBinding`.

### Markers

- `MarkerError::{DuplicateId { id }, InvalidLabel, InvalidDetail, TextTooLong { field, max_chars }, InvalidColorIndex { color_index }, NonFiniteAnchor { field }}`; `validate_markers` also checks id uniqueness across the whole list.
- Marker text limits: `label` at most 32 characters, detail `title` at most 64, `summary` at most 120, at most 8 detail lines with each line at most 160 characters, and a palette index below 8 in `MarkerStyle.color` (custom RGBA colours are unrestricted). Text is not trimmed; blank-only text and control characters are rejected. `ChartMarker.pane` is not validated by `MarkerError`.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`, with `MARKER_FORMAT_VERSION = 1`. Only version 1 is accepted; unknown fields are rejected at every level (envelope, marker, style, detail and inside `MarkerAnchor` payloads), as are unknown enum labels and missing fields. Validation is a single pass after the version check: each marker is validated at its index and then checked for an id already seen earlier; failures return no partial list or JSON.

### Loading, scales and SVG

- `LoadError { message, retryable }`; the same pair appears in `LoadStatus::Error { message, retryable }`. `retry_load` retries only when `retryable` is true, and a retry is refused without a loader.
- `ScaleError::{NonFinite, InvalidRange, InvalidPadding, NonPositiveLogRange, InvalidPercentReference}`; `ScaleWarning::{NonPositiveForLog { observed_min }, PercentReferenceFallback}`. Warnings are returned alongside the degraded scale rather than as an error.
- `SvgExportError::{InvalidWidth, InvalidHeight, InvalidScale, NotRendered}`; `NotRendered` is only produced by the view entry point when no painted scene cache exists yet.

## Degradation and fallback rules

- **Formatters:** an axis label callback that returns empty, whitespace-only or control-character text falls back to the built-in label. A `TooltipFormatter` returning an empty list hides the tooltip; any kept line that is blank or contains control characters falls back to the built-in seven rows as a whole; at most the first `MAX_TOOLTIP_LINES = 32` lines are kept.
- **Markers:** a pane missing from the effective layout or lacking a primary price scale (`skipped_unknown_pane`), a Bar anchor that is not exactly hit (`skipped_missing_bar`), a non-finite projection (`skipped_non_finite_anchor`), a Point anchor outside the plot (`skipped_outside_plot`), a label shape wider than the plot (`skipped_too_wide`) or a side with no avoidance space (`skipped_no_slot`) causes that marker to be skipped for the current frame only; the host list is unchanged and `MarkerLayoutStats` counts every category. Stale hover or pinned ids are cleared automatically.
- **Loading:** a generation mismatch discards the entire response as `LoadApply::Stale`; a duplicate or forged response with no matching in-flight request is `LoadApply::Ignored` with no side effects; `Failed { retryable }` determines whether `retry_load` may retry.
- **Axes:** an invalid `AxisRange::Fixed` falls back to `Auto`; a Log lower bound that is not positive or a Percent scale without a positive reference degrades to Linear with a `ScaleWarning`. `add_y_axis` returns `false` for a duplicate id or unknown pane; `create_indicator_on_axis` normalizes an unknown axis id to the primary axis; `convert_*_on_axis` returns `None` for an unknown axis without falling back.
- **Persistence:** `overlay_store` accepts versions `1..=2` and rejects versions outside `1..=2`, invalid Overlays, duplicate ids and malformed JSON. `marker_store` accepts only version `1` and rejects unknown fields, invalid markers, duplicate ids and malformed JSON. `replace_overlays` and `replace_markers` validate the full list first, so a failure leaves the old state untouched.
- **Non-`Result` entry points:** `set_overlay_style`, `set_overlay_text` and similar setters return `bool` and leave state unchanged on failure; `create_indicator` returns `None` for an invalid key or an unknown pane.

## Host handling guidance

- Check `retryable` before offering a retry; a non-retryable `LoadError` should be shown as a permanent error.
- Use `IndicatorParamError::localized_message(locale)` to display parameter errors in the indicator parameter dialog.
- On `UnsupportedVersion`, do not silently overwrite the user's old file; report the found and expected versions.
- Record the error context (`index`, `id`, `field`, `kind`) so the offending item can be identified.
- Treat host data errors as input validation failures: reject the batch before committing it. Do not rely on library logging or panic hooks.

## Limits

- This page lists only the public error types and validation or fallback conventions; it does not replace the API documentation on docs.rs.
- Some runtime APIs return `bool` or `Option` instead of a typed error.
- `LoadError` only carries `message` and `retryable`.
- The library provides no error-code enum and no centralized logging system.

## Related

- [Core Data Types](https://pengwow.github.io/KLineGP/guide/api-types.html) — `Bar`, `Tick`, `Series`, `Overlay`, `ChartMarker` and the envelope types.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — return types of the runtime methods.
- [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html) — loading, generation tickets and `LoadApply` outcomes.
- [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) — marker text limits and validation.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — Overlay validation and `overlay_store` persistence.

---

Source: https://pengwow.github.io/KLineGP/guide/errors.html
