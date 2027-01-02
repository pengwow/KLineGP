# View API Reference

This page is a grouped quick reference for the public methods of `KLineChartView` in the current release. Each table lists a method name with a one-line behavior note; full parameter types, return types and doc comments live on [docs.rs/klinegp](https://docs.rs/klinegp). The methods are grouped by feature area rather than by source order, and every method listed here is callable from host code. For walkthroughs see [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html), [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html), [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) and [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html).

A typical host sequence touches several groups in a row:

```rust
// Data, viewport, indicator and export calls are all plain methods on the view.
view.set_data(series, cx);
view.set_loader(loader);
view.load_latest(cx);
view.scroll_to_real_time(cx);
if let Some(id) = view.create_indicator(
    PaneId(1),
    IndicatorKey::default_for(IndicatorKind::Macd),
    cx,
) {
    view.open_param_dialog(id, cx);
}
let svg = view.export_svg(&SvgExportOptions::default());
```

Methods that return `bool` report whether state actually changed (an equal value, an unknown id or an unavailable action returns `false`); methods that allocate an instance or accept a whole list return `Option`, `Result` or a new id. Mutating methods that need a repaint take the GPUI `cx` context and notify the view themselves, except `push_tick` and `push_bar`, which only mark the view dirty and rely on the host to trigger the redraw.

## Constructors and state queries

| Method | Behavior |
|---|---|
| `new(series, config, theme, cx)` | Creates the view entity from an initial series, `ChartConfig` and base theme; it creates no window or root. |
| `layout()` | Current pane configuration (divider drags update pane height ratios immediately). |
| `solved_layout()` | Layout solved from the most recent frame; `None` before the first paint. |
| `maximized_pane()` | Currently maximized pane, or `None` when the full layout is shown. |
| `axis_layout_options()` | Current time-axis height, external axis widths and pane spacing in logical px. |
| `set_axis_layout_options(options, cx)` | Replaces those axis layout options atomically; returns whether anything changed. |
| `state()` | Current core chart state: viewport, auto-follow, crosshair and revision. |
| `viewport()` | Current viewport snapshot in logical px. |
| `interaction()` | Current core interaction state (pending pan, panning, crosshair, drawing, ...). |
| `resizing_divider()` | Index of the pane divider currently being dragged; 0 is between panes 0 and 1. |
| `frame_stats()` | Statistics of the most recently completed paint (frame timings, dirty flag consumption, realtime updates). |
| `marker_layout_stats()` | `MarkerLayoutStats` from the most recently built scene; default values before any scene cache exists. Marker/viewport changes update it after the next successful prepaint, and clearing the scene cache returns defaults until the scene is rebuilt. |
| `text_cache_stats()` | Cumulative text cache statistics. |
| `accessibility_summary()` | Localized accessible summary: symbol, period, bar count, overlay count, selection, active tool and theme. |

## Panes

| Method | Behavior |
|---|---|
| `create_indicator_pane(key, insert, cx)` | Atomically creates a new indicator pane and its built-in instance; `insert: PaneInsert` is `After(PaneId)` or `End`. Returns `None` for an invalid key, an unknown `After` target or exhausted pane/indicator ids, leaving layout and state unchanged. |
| `create_registered_indicator_pane(key, insert, cx)` | Same atomic creation from a registered custom definition; returns `Result<(PaneId, IndicatorId), IndicatorBuildError>`, with `Invalid` for an unknown target or exhausted ids. |
| `remove_pane(pane, cx)` | Removes a non-main pane and its indicators; `false` for the main pane or an unknown id. Remaining pane ids are not renumbered, and removing the maximized pane restores the full layout first. |
| `set_pane_height_ratio(pane, ratio, cx)` | Writes the configured height weight only; requires a finite ratio `> 0`, returns whether it changed, emits `PanesChanged` on success, and does not resolve geometry or reset interaction. |
| `set_pane_maximized(pane, cx)` | Maximizes one pane (`Some`) or restores the full layout (`None`); only a temporary single-pane layout is solved, so `layout()` keeps the full configuration. Returns `false` when unchanged or for an unknown pane. |

`maximized_pane()` reports the active maximized pane, or `None`.

## Data and loading

| Method | Behavior |
|---|---|
| `set_data(series, cx)` | Replaces the series: resets the loader to `Idle`, rebuilds indicators, clears caches and crosshair, and notifies. Auto-follow decides whether the viewport snaps back to the right edge. |
| `set_turnover(turnover, cx)` | Sets or clears the turnover column on the current series and rebuilds indicators; returns `Result<(), SeriesError>`. |
| `push_tick(tick)` | Applies a bucket-aligned tick to the forming bar; valid updates only mark the view dirty and never notify. |
| `push_bar(bar, turnover)` | Applies a complete realtime bar through `Series::apply_bar`; valid updates only mark the view dirty and never notify. Returns `Result<BarOutcome, SeriesError>`. |
| `realtime_status()` | Current `RealtimeStatus`: `Idle`, `Unsupported`, `Subscribing`, `Subscribed` or `Error`. |
| `restart_realtime(cx)` | Tears down the current session and starts a subscription for the current symbol and period; returns whether the loader accepted it. Without a loader or with an empty series it ends in `Idle` and returns `false`; an unsupported loader becomes `Unsupported` and returns `false`. |
| `stop_realtime(cx)` | Stops the current subscription session and returns whether state or resources were actually released; the status returns to `Idle`. |
| `series()` | Current `Series` reference. |
| `set_loader(loader)` | Installs the async `DataLoader` used by the loading APIs. |
| `load_latest(cx)` | Requests the newest page; returns `false` without a loader. |
| `load_older(cx)` | Requests one older page; returns `true` only when loaded, more history exists, the series is non-empty (has a first bar) and no older request is in flight. |
| `retry_load(cx)` | Retries the last retryable failure; returns `false` without a loader or when the error is not retryable. |
| `switch_symbol(symbol, cx)` | Switches symbol: clears the series, rebuilds indicators, resets the viewport and starts a Latest request; returns `false` without a loader. |
| `switch_period(period, cx)` | Switches period with the same reset sequence; returns `false` without a loader. |
| `apply_load_result(ticket, result, cx)` | Applies a loader result against its `RequestTicket` and returns the `LoadApply` outcome (`Stale`, `Ignored`, `Replaced`, `Prepended` or `Failed`). |
| `load_status()` | Current `LoadStatus` (`Idle`, `Loading`, `Loaded` or `Error`). |
| `loader_generation()` | Current load generation; advances on refresh, switch and Latest retry. |
| `has_more_older()` | Whether older history is available for paging. |
| `is_loading_latest()` | Whether a Latest request is in flight. |
| `is_loading_older()` | Whether an older-page request is in flight. |
| `is_realtime_dirty()` | Whether realtime tick or bar updates are waiting for the next prepaint. |
| `load_retry_rect()` | Cached retry hit area of the loading banner, if the banner is currently valid. |
| `load_banner_layout()` | Cached loading banner layout, or `None` if not yet drawn or stale. |

`push_bar` follows the same rule as `push_tick`: valid updates only mark the view dirty and count a pending update; the host schedules the next frame. A successful Latest load starts a realtime subscription automatically when the loader implements `subscribe` and the loaded series is non-empty: `set_loader`, `set_data`, `switch_symbol`, `switch_period`, `load_latest`, a Latest `retry_load` and dropping the view tear down the current session first; `load_older` and an Older retry leave it untouched. A failed or unsupported subscription never changes `LoadStatus` or the series. Subscription changes are reported through the `RealtimeStatusChanged` event after the other event kinds.

## Viewport and coordinates

| Method | Behavior |
|---|---|
| `set_viewport(viewport, cx)` | Programmatic viewport update, clamped to legal limits when the plot width is known; updates auto-follow and can trigger automatic older-page loading. Emits only `VisibleRangeChanged`, never `ViewportAction`. |
| `scroll_by_distance(pane, distance_px, cx)` | Scrolls horizontally by a pixel distance; positive values move toward newer data, negative toward older data. |
| `scroll_to_data_index(pane, data_index, cx)` | Scrolls a continuous data index (fractions allowed) to the horizontal center, keeping the zoom level. |
| `scroll_to_timestamp(pane, timestamp_ms, cx)` | Scrolls a UTC-millisecond timestamp (between bars allowed) to the horizontal center. |
| `scroll_to_real_time(cx)` | Returns to the latest data and re-enables auto-follow. |
| `zoom_at_coordinate(pane, factor, anchor_x, cx)` | Zooms the pane around a scene-local logical-px x coordinate; `factor > 1` zooms in. |
| `zoom_at_data_index(pane, factor, data_index, cx)` | Zooms around a continuous data index; `factor > 1` zooms in. |
| `zoom_at_timestamp(pane, factor, timestamp_ms, cx)` | Zooms around a UTC-millisecond timestamp; `factor > 1` zooms in. |
| `convert_to_pixel(pane, data_index, price)` | Converts a continuous data index and price to scene-local logical pixels using the last built scene. |
| `convert_timestamp_to_pixel(pane, timestamp_ms, price)` | Same conversion starting from a UTC-millisecond timestamp. |
| `convert_from_pixel(pane, position)` | Inverse conversion from scene-local logical pixels to a continuous data index and price. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | Converts using a specific Y axis; unknown axis ids return `None` (no primary fallback). |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | Same conversion by timestamp on a specific Y axis. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | Inverse conversion on a specific Y axis. |
| `visible_range(pane)` | Visible data index range for the pane, including the one-bar overscan drawn on each side. |
| `zoom_enabled()` | Whether user gestures and shortcuts may zoom; defaults to `true`. |
| `scroll_enabled()` | Whether user gestures and shortcuts may pan; defaults to `true`. |
| `set_zoom_enabled(enabled)` | Enables or disables user wheel/keyboard zoom and the `ZoomIn`/`ZoomOut` actions; an equal value returns `false`, and it does not repaint or clear the crosshair or selection. Programmatic `zoom_at_*` stays available. |
| `set_scroll_enabled(enabled)` | Enables or disables user drag/keyboard pan and `Scroll*` actions; an equal value returns `false`, and it does not repaint or clear the crosshair or selection. Programmatic `scroll_*` and `set_viewport` stay available. |

Each `scroll_*` / `zoom_at_*` method emits one `ViewportAction` after `VisibleRangeChanged` when it returns `true` and the viewport actually changed: `zoom_at_*` uses kind `Zoom`, while `scroll_*` and `scroll_to_real_time` use `Scroll`; the pane is the explicitly passed pane, or the first visible pane of the effective layout for `scroll_to_real_time`. `set_viewport` emits only `VisibleRangeChanged`, never `ViewportAction`. See [Events](https://pengwow.github.io/KLineGP/guide/events.html) for every event and the fixed dispatch order.

When the view belongs to a `ChartLinkGroup` (see [View linking](#view-linking-gpui)), any local change to the main pane's visible time window or crosshair — including gestures, these viewport methods, data/realtime updates, resize, maximize/restore, compact price-axis switching and auto-follow relocation — is broadcast after the local state update and local events. Peers apply the linked state silently through an internal path and emit their own existing `VisibleRangeChanged`/`CrosshairChanged` events; a linked application never emits `ViewportAction` or re-broadcasts.

## Indicators

| Method | Behavior |
|---|---|
| `indicators()` | Current `IndicatorSet` (entries, parameter keys, outputs and per-output visibility). |
| `create_indicator(pane, key, cx)` | Creates a built-in indicator instance on the pane's primary axis; `None` for an invalid key or unknown pane. |
| `create_indicator_on_axis(pane, key, y_axis_id, cx)` | Creates a built-in instance bound to a specific Y axis; an unknown axis id is normalized to the primary axis. |
| `remove_indicator(id, cx)` | Removes the instance; a non-main pane left without indicators is removed too. |
| `toggle_indicator_output(id, output_index, cx)` | Flips one output's visibility (same effect as clicking it in the legend). |
| `set_indicator_key(id, key, cx)` | Replaces a built-in instance's parameter key outside the dialog; preserves output visibility and leaves the old instance untouched on failure. |
| `open_param_dialog(id, cx)` | Opens the parameter dialog for an instance; `false` for an unknown id or a parameterless indicator. |
| `confirm_param_dialog(cx)` | Validates and applies the dialog values; invalid input keeps the dialog open with an error. |
| `cancel_param_dialog(cx)` | Closes the dialog without changing parameters. |
| `param_dialog()` | Current parameter dialog state, or `None`. |
| `register_indicator(definition)` | Registers a Rust `IndicatorDefinition` on this view's registry; rejects duplicate ids and invalid metadata. |
| `indicator_registry()` | The view's custom indicator registry (built-ins are not listed). |
| `create_registered_indicator(pane, key, cx)` | Creates an instance from a registered definition on the pane's primary axis. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` | Creates a registered instance bound to a specific Y axis (unknown axis id falls back to the primary axis). |
| `set_registered_indicator_params(id, key, cx)` | Replaces a registered instance's parameters (same definition only); failure keeps the old instance. |
| `set_indicator_catalog(Option<Arc<IndicatorCatalog>>) -> bool` / `indicator_catalog()` | Mount/detach shared read-only catalog (`true` only if the `Arc` changed; no rebuild or `notify`) or read it. |
| `set_indicator_output_style(id, output, style, cx) -> bool` / `clear_indicator_output_style(id, output, cx) -> bool` / `indicator_output_style(id, output)` | Set/clear/read `IndicatorOutputStyle` per output; invalid or unchanged values return `false` without notify, changes clear scene cache and notify. |
| `indicator_snapshots() -> Vec<IndicatorSnapshot>` | Read-only capture in insertion order of `IndicatorSnapshot { spec, pane, y_axis_id, outputs }` (no `notify`/cache side effects; capture only). |

## Y axes

| Method | Behavior |
|---|---|
| `y_axes(pane)` | Y axes configured on the pane in draw order; the first one is the primary axis. |
| `y_axis(pane, axis_id)` | Looks up one configured Y axis by its stable id. |
| `y_axis_layouts(pane)` | Solved rectangles of the pane's axes in the most recent layout. |
| `axis_scales(pane)` | Per-axis resolved price scales from the most recently built scene. |
| `price_scale(pane)` | Resolved scale of the pane's primary axis from the most recently built scene. |
| `add_y_axis(pane, axis, cx)` | Adds a Y axis instance at runtime; rejects duplicate ids and unknown panes. |
| `update_y_axis(pane, axis, cx)` | Replaces an existing Y axis configuration by id. |
| `remove_y_axis(pane, axis_id, cx)` | Removes a Y axis; indicators explicitly bound to it are reset to the primary axis. |
| `set_indicator_axis(id, y_axis_id, cx)` | Binds an indicator instance to a Y axis of its pane; `None` or an unknown id means the primary axis. |

## Overlays and toolbars

| Method | Behavior |
|---|---|
| `overlays()` | All Overlays in draw order. |
| `overlay(id)` | Looks up one Overlay by id. |
| `selected_overlay()` | Primary selected Overlay id, or `None`. |
| `selected_overlays()` | All selected ids in draw order; hidden objects are excluded. |
| `select_overlay(id, cx)` | Selects a visible Overlay. |
| `select_overlays(ids, primary, cx)` | Atomically replaces the selection with deduplicated visible ids and a primary id (falls back to the last selected or `None`). |
| `toggle_overlay_selection(id, cx)` | Toggles one visible object in the selection; adding makes it primary. |
| `clear_overlay_selection(cx)` | Clears every selection. |
| `select_all_overlays(cx)` | Selects all visible Overlays in draw order. |
| `active_overlay_tool()` | Active one-shot drawing tool, or `None` in selection mode. |
| `set_overlay_tool(tool, cx)` | Activates a drawing tool or returns to selection mode; resets interaction transient state and clears the crosshair. |
| `delete_selected_overlay(cx)` | Deletes the primary selected Overlay unless it is locked (legacy single-target API). |
| `delete_selected_overlays(cx)` | Deletes every selected unlocked Overlay in one history entry; locked selections remain. |
| `set_selected_overlays_locked(locked, cx)` / `set_selected_overlays_visible(visible, cx)` | Bulk lock or visibility edit over the selection; returns `true` when anything changed. |
| `apply_overlay_style_patch_to_selected(patch, cx)` | Applies an `OverlayStylePatch` to every selected unlocked Overlay; only provided fields change. |
| `remove_overlay(id, cx)` | Deletes the Overlay with that id unless it is locked; an unknown id or a locked object returns `false` without side effects. Deleting the selected Overlay clears the selection; the active drawing tool is kept, any drawing draft is discarded, and pointer transients and the crosshair are reset. Unlike this method, `clear_overlays` still deletes locked objects and clears the active tool. |
| `overlay_ids(&OverlayFilter) -> Vec<OverlayId>` / `remove_overlays(&[OverlayId], cx) -> OverlayRemoval` | Query ids or remove deduplicated ids, skipping locked (`skipped_locked`, never forced) and unknown (`skipped_unknown`). Only non-empty removal emits one `OverlaysChanged` then at most one `SelectionChanged`; otherwise zero side effects. |
| `remove_overlays_matching(&OverlayFilter, cx) -> OverlayRemoval` | Queries then removes; pass `locked: Some(false)` to avoid matched locked objects. Unlike `clear_overlays`, never force-removes locked objects. |
| `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` | Applies `#RRGGBB`/`#RRGGBBAA` to selected unlocked Overlay (`Err` on format error; `Ok(false)` on unselected/locked/unchanged). |
| `overlay_style_hex_input_rect()` / `overlay_style_hex_input_state()` | Read-only hex input box `Option<Rect>` and `Option<(&str, bool)>` (`None` when panel hidden). |
| `set_overlay_locked(id, locked, cx)` | Sets the lock state. |
| `set_overlay_visible(id, visible, cx)` | Sets visibility; hiding the selected object also clears the selection. |
| `clear_overlays(cx)` | Removes every Overlay (including locked ones) and clears selection and active tool. |
| `replace_overlays(overlays, cx)` | Atomically replaces the full list; validation failure leaves current state untouched. |
| `create_overlay(kind, anchors, cx)` | Creates a completed Overlay with data anchors and returns its new id. |
| `set_overlay_style(id, style, cx)` | Replaces an Overlay's style; `false` for invalid styles, unknown ids or locked objects. |
| `set_overlay_text(id, text, cx)` | Updates text on an unlocked textual Overlay (non-empty single line, at most 160 Unicode scalars). |
| `editing_overlay_text()` | Id of the textual Overlay currently waiting for host-modal writeback, or `None`. |
| `begin_overlay_text_edit(id, cx)` | Enters the host-modal edit state for an existing visible unlocked textual Overlay, blocks undo/redo and gestures, emits `OverlayTextEditRequested`. |
| `commit_overlay_text_edit(id, text, cx)` | Validates and writes host text through `ChartState::set_overlay_text` (one history entry), clears edit state and emits `OverlaysChanged` then `OverlayTextEditClosed { committed: true }`; invalid/unchanged/hidden/locked cases follow the Overlay guide. |
| `cancel_overlay_text_edit(cx)` | Clears the edit state without writing and emits `OverlayTextEditClosed { committed: false }`. |
| `copy_selected_overlays()` | Returns `Option<OverlayClipboard>` for the current selection (including locked/hidden objects); no history change. |
| `cut_selected_overlays(cx)` | Copies and atomically deletes the selection only when all selected objects are unlocked; otherwise `None` with zero side effects. |
| `paste_overlays(clipboard, offset, cx)` | Validates the batch, allocates fresh ids, preserves relative geometry/style/text/visibility, unlocks and selects the copies, records one history entry; returns the new ids or `OverlayClipboardError`. |
| `duplicate_selected_overlays(cx)` | Copy+paste with the fixed ten-bar-equivalent time offset, independent of the crosshair. |
| `overlay_hit_at(position)` | Hit-tests a scene-local logical point against handles and Overlay bodies. |
| `overlay_handle_rects()` | Handle rectangles of the selected visible Overlay in scene-local logical px. |
| `overlay_toolbar_layout()` | Read-only layout of the flat Overlay toolbar in window-local logical px; `None` when disabled or not yet drawn. |
| `overlay_toolbar_button_rect(action)` | Rectangle of one toolbar button in the most recent layout. |
| `expanded_overlay_tool_group()` | Currently expanded toolbar group, if grouped mode is enabled and a menu is open. |
| `toggle_overlay_tool_group(group, cx)` | Opens, closes or switches the grouped toolbar menu. |
| `close_overlay_tool_group(cx)` | Closes the open grouped toolbar menu. |
| `overlay_grouped_toolbar_layout()` | Read-only layout of the grouped toolbar and its open menu. |
| `overlay_style_editor_layout()` | Read-only layout of the selected-overlay style panel when it is visible. |
| `overlay_style_editor_control_rect(action)` | Rectangle of one style panel control. |
| `apply_overlay_style_editor_action(action, cx)` | Applies a style panel action through `set_overlay_style`. |
| `apply_overlay_toolbar_action(action, cx)` | Applies a toolbar action (Select, Tool, Delete, Lock toggle, Theme toggle) through the public Overlay APIs. |

## History and transactions

| Method | Behavior |
|---|---|
| `history_depth()` | Returns `(undo_depth, redo_depth)`. |
| `can_undo()` / `can_redo()` | Whether one undo or redo entry is available. |
| `undo(cx)` / `redo(cx)` | Restores the previous/next Overlay and selection snapshot; returns `false` and does nothing while a parameter dialog, host-modal text edit, active pointer session, gesture transaction or divider drag is in progress. |
| `clear_edit_history(cx)` | Drops both stacks; returns `false` when there is no history. |
| `begin_edit_transaction()` | Opens a host multi-step edit transaction; returns `false` if one is already active or history is disabled. |
| `commit_edit_transaction(cx)` | Commits all edits since the transaction began as one undo entry. |
| `cancel_edit_transaction(cx)` | Restores the pre-transaction snapshot without recording history. |

`ChartConfig::history_capacity` defaults to `DEFAULT_HISTORY_CAPACITY` (100); `0` disables history recording. Pointer drags, drawing and marquee gestures use the same transaction mechanism; selection and history changes emit `SelectionChanged`/`OverlaysChanged`/`HistoryChanged` in the documented order.

## Workspace snapshots

Workspace persistence is provided by free functions re-exported at the crate root (`klinegp::workspace_store`), not by methods on the view:

| Function | Behavior |
|---|---|
| `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` | Captures Overlays (nested format v2), indicators, pane layout and Y axes, `chart_style`, `display`, `time_zone` and `theme_overrides`. Excludes data, viewport, selection, active tool, markers interaction, locale, hotkeys and window structure. A fixed zone is saved as `WorkspaceTimeZone::Fixed`; a resolver with an IANA identifier is saved as `WorkspaceTimeZone::Iana`; any other custom resolver returns `WorkspaceError::UnsupportedTimeZone`. |
| `serialize_workspace(&envelope)` / `deserialize_workspace(&str)` | Strict JSON round-trip with `WorkspaceError`; `WORKSPACE_FORMAT_VERSION = 2`. A v2 document stores `time_zone` as `{"kind":"fixed","offset_minutes":480}` or `{"kind":"iana","identifier":"Asia/Shanghai"}` and omits `timezone_minutes` from `display`; v1 documents (`display.timezone_minutes`) are still read, map to a fixed zone with `show_timezone_suffix` preserved, and are written back as v2. Reading a v2 IANA zone requires the `iana-timezone` feature. |
| `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy })` | Atomic restore returning `RestoreReport`; sets the captured chart time zone and display options only after every check passes. `RestoreStrategy::Strict` rejects every inconsistency, `SkipUnknown` only skips unregistered custom indicators and reports them in `skipped_indicators`. Failures such as `UnsupportedTimeZone` (custom resolver, disabled feature, empty or unknown IANA identifier) or `InvalidDisplay { field, reason }` (`timezone_minutes` in v1, `time_zone.offset_minutes` in v2) leave the view untouched. |

Successful restore clears selection, active tool, parameter dialog, style input, marker hover/pin, crosshair, interaction transients and edit history; it cancels a pending text edit with `OverlayTextEditClosed { committed: false }` and keeps series data, viewport, auto-follow, base theme, locale, hotkeys and host markers.

## Event markers

| Method | Behavior |
|---|---|
| `markers()` | Current event markers in host order. |
| `replace_markers(markers, cx)` | Transactionally validates and replaces the full marker list; an identical list is a no-op, and failures leave the old list and interaction state untouched. |
| `clear_markers(cx)` | Clears markers plus hover and pinned-detail state. |
| `marker_layout_stats()` | Per-frame `MarkerLayoutStats` from the last successful scene build (default before any scene). See [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) for field semantics and invariants. |
| `hovered_marker()` | Marker id currently showing a hover summary, if any. |
| `active_marker()` | Marker id whose detail card is pinned, if any. |
| `dismiss_marker_detail(cx)` | Closes only the pinned detail card, keeping the marker list. |

Markers are display-only and separate from Overlays and workspace snapshots. Since 0.8.0 `ChartMarker.pane` targets any pane in the effective layout (default `PaneId(0)`), shapes are `Bubble`/`Dot`/`Flag`, colours use `OverlayColor`, and the keyboard actions `PreviousMarker`/`NextMarker` (default `[`/`]`) navigate placed markers with detail across panes; pinned cards and keyboard navigation are GPUI-only. Persistence is host-side through `klinegp::marker_store`. See [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) for semantics and limits.

## View linking (GPUI)

| Method | Behavior |
|---|---|
| `link_group()` | Returns the current `Option<&ChartLinkGroup>`, or `None` when the view is not in a group. |
| `set_link_group(group, cx) -> bool` | Joins, switches or leaves a group: `Some(group)` unregisters from the old group (if any), registers the view's weak entity in the new one and stores the current time window as its baseline; `None` leaves the current group. Returns `false` when the view is already in that same shared group or is already outside when `None` is passed. Attach/switch/leave does not sync viewport or crosshair immediately, does not notify and does not change `ChartState`, the scene cache or events. |

`ChartLinkGroup::new()` creates an empty group; clones share one membership table (only the main thread may use it). `member_count()` reports live members and prunes released views. Members are held as weak entity references, so a group never extends a view's lifetime; a view that has been released is dropped from the group lazily. The group is host-created and host-held (no global registry), is not serialized, does not enter `workspace_store` and is never part of a `ChartEvent` payload. See [Interaction & Hotkeys](https://pengwow.github.io/KLineGP/guide/interaction.html) for the sync contract.

## Theme, locale and display

| Method | Behavior |
|---|---|
| `theme()` | Currently effective theme (base theme plus overrides). |
| `base_theme()` | Base theme without overrides. |
| `theme_overrides()` | Current partial override layer. |
| `set_theme(theme, cx)` | Replaces the base theme; existing overrides are kept and applied on top. |
| `toggle_theme(cx)` | Toggles dark/light (dark goes to light, any other base theme goes to dark). |
| `is_light_theme()` | Whether the base theme is the light preset (overrides do not affect this). |
| `set_theme_overrides(overrides, cx)` | Replaces the partial token overrides; returns `false` for an equal value. |
| `clear_theme_overrides(cx)` | Clears all overrides and restores the base theme. |
| `locale()` | Current UI language. |
| `set_locale(locale, cx)` | Switches UI language, retranslating an open parameter dialog and clearing text/scene caches. |
| `display_options()` | Global display options: price precision, volume precision, thousands grouping, trailing-zero folding and tooltip suffix. Per-symbol overrides are exposed by `symbol_meta()`. |
| `set_display_options(options, cx)` | Replaces display options; returns `false` for an equal value. Time zones are not part of display options since 0.9.0; use `set_time_zone`. |
| `time_zone()` | Current chart-level `ChartTimeZone` (default `Fixed(TimeZoneOffset::UTC)`). |
| `set_time_zone(zone, cx)` | Replaces the chart-level time zone; returns `false` when equal (fixed offsets compare by value, resolvers by `Arc::ptr_eq`). A real change invalidates the Scene cache, increments `ui_revision` and notifies; it does not rebuild the entity or change data, indicators, overlays, selection, viewport or numeric formatting. |
| `symbol_meta()` | Current per-symbol display metadata, or `None`. |
| `set_symbol_meta(meta, cx)` | Replaces or clears per-symbol metadata. Both precision fields are clamped to `0..=MAX_PRICE_PRECISION`; an equal normalized value returns `false` without invalidating the scene cache, incrementing `ui_revision` or notifying. A change invalidates the cache, increments `ui_revision`, notifies and returns `true` without changing the series, indicators, viewport or overlays. |
| `chart_style()` | Current main-chart style. |
| `set_chart_style(style, cx)` | Switches the main-chart style (candles, OHLC, area, ...); returns `false` for an equal value. |
| `tick_formatters()` | Current price/time axis tick formatters. |
| `set_tick_formatters(formatters, cx)` | Replaces axis tick formatters; unset axes keep built-in labels. |
| `tooltip_formatter()` | Current OHLC tooltip formatter. |
| `set_tooltip_formatter(formatter, cx)` | Replaces the OHLC tooltip formatter; unset keeps the built-in seven rows. |
| `hotkeys()` | Current hotkey bindings. |
| `set_hotkeys(hotkeys)` | Replaces hotkey bindings; returns `false` for equal bindings. |

`set_data` and a successful `switch_symbol` clear `symbol_meta`; `switch_period` preserves it, and a symbol switch rejected because no loader is installed leaves it unchanged. The scene uses `DisplayOptions::with_symbol_meta` to merge symbol precision with the global options. `SymbolMeta::display_name` only feeds `accessibility_summary()`; axis labels and tooltips still use numeric formatting.

## Event subscriptions

| Method | Behavior |
|---|---|
| `event_listener()` | Current host event listener. |
| `set_event_listener(listener)` | Sets, replaces or clears the listener; a newly installed listener starts from the current state as its baseline. |
| `subscribe_chart_events(handler)` | Appends one callback and returns a subscription id; callbacks run synchronously and must not mutate the view. |
| `unsubscribe_chart_events(id)` | Removes one subscription; returns `false` for an unknown id. |
| `clear_chart_event_subscriptions()` | Removes all callbacks and returns how many were removed. |
| `chart_event_subscription_count()` | Number of callbacks currently registered on the view. |

## Input and export

| Method | Behavior |
|---|---|
| `handle_input_event(event, cx)` | Feeds one core `InputEvent` through the multi-pane interaction state machine; returns whether the event was consumed. |
| `export_svg(options)` | Exports the most recently built scene as a standalone SVG string; returns `NotRendered` if no scene has been painted yet. |

## Limits

- This page covers `KLineChartView` only. Types and methods of the `klinegp-core` crate (data, indicators, overlays, layout, scene) are documented on [docs.rs/klinegp-core](https://docs.rs/klinegp-core) and in the guides linked below.
- Test-only `*_for_tests` helpers are compiled behind a test feature and are intentionally omitted here.
- Signatures are not expanded inline; when a parameter type is unclear, check docs.rs for the exact signature in the current release.
- Configuration is normally done through `ChartConfig` at construction; runtime setters (`set_theme_overrides`, `set_locale`, `set_display_options`, `set_time_zone`, `set_chart_style`, `set_hotkeys`, ...) return `false` when the value does not actually change.
- `push_tick`, `push_bar` and `set_hotkeys` do not request a repaint by themselves; the host schedules the next frame for realtime ticks or complete bars and configures key matching for hotkeys.
- `link_group()` / `set_link_group()` exist only in the GPUI `KLineChartView`; the TUI has no linking. `marker_store` functions are free functions, not view methods.
- Workspace persistence is GPUI-only. The TUI exposes the symmetric `time_zone()` / `set_time_zone(zone) -> bool` host API (the next rendered frame rebuilds its scene), but has no workspace store and no interactive time zone selector; neither renderer adds a time zone picker.

## Related

- [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html) — loader, tick and switching behavior behind the data methods.
- [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html) — built-in catalogue, legends and parameter dialogs.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — Overlay tools, styling and `overlay_store` persistence.
- [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) — the complete feature surface and known boundaries.
- [Interaction & Hotkeys](https://pengwow.github.io/KLineGP/guide/interaction.html) — `ChartLinkGroup` sync rules and the default `[`/`]` marker bindings.
- [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) — marker panes, shapes, statistics and `marker_store`.

---

Source: https://pengwow.github.io/KLineGP/guide/api-view.html
