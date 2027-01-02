# Changelog

Notable changes for the KLineGP crates are listed here. Versions follow Semantic Versioning; before 1.0.0, minor releases may include breaking API changes.

## [0.10.0] - 2027-01-02

### Changes

- fix(agg): keep next bump safe for README and migration history (`b57946e`)
- fix(agg): correct dependency wording and example summary (`dcfb75d`)
- docs(agg): mirror aggregation guides across seven locales (`b00b13b`)
- docs(agg): document klinegp-agg across README, site guides, and generated references (`8cfe5e4`)
- feat(agg): add deterministic synthetic tick example (`22d4ad6`)
- chore(release): register klinegp-agg in publish and bump tooling (`6b0abda`)
- feat(agg): add deterministic seed semantics and property coverage (`e84033d`)
- feat(agg): align calendar periods in the configured time zone (`2befdc4`)
- fix(agg): reject negative prices and guard bucket arithmetic (`91e3098`)
- feat(agg): add fixed and UTC calendar trade tick aggregation (`4d4fa98`)

### Compatibility

0.10.0 is a pre-1.0 minor release that adds a new optional workspace crate, `klinegp-agg`. No existing crate's source, public API, serialization format or behavior changes (`klinegp-core` / `klinegp-gpui` / `klinegp-tui` / `klinegp` / `klinegp-cli` source diff is empty). `Cargo.lock` gains only the `klinegp-agg` package entry and its existing dependencies. `klinegp-cli` stays `publish = false`.

- Default builds add no new third-party dependency and pull no `jiff`, GPUI or TUI. `klinegp-agg` depends directly only on `klinegp-core` and `thiserror` (dev: `proptest`); `klinegp-core`'s transitive dependencies such as `serde` still apply. The optional `iana-timezone` feature is off by default and forwards to `klinegp-core/iana-timezone`.
- New public crate `klinegp-agg` (lib `klinegp_agg`): `TradeTick`, `TradingSession`, `AggregationConfig` (`new` / `with_timezone` / `with_session`), `TickAggregator::{new, config, seed, push, snapshot}`, `AggregationBatch`, `PeriodUpdate`, `ClosedBar`, `TickField`, `TickIssue`, `TickDisposition`, `AggregationConfigError`, `SeedError`. Growing public enums are `#[non_exhaustive]`.
- Transaction-ticks are not `klinegp-core::Tick`: `TradeTick { ts_ms, price, volume, turnover }` is raw trade data; the existing upstream-bucket-aligned `Tick` is unchanged. `TradeTick.price` must be finite and `>= 0` (negative price -> `InvalidTick(Price)`, zero allowed), `volume` finite and `>= 0`, `turnover` when `Some` finite and `>= 0`.
- Bucket semantics: fixed nominal-duration periods (seconds, minutes, hours, `Day1`, and fixed-unit `Custom`) align to UTC epoch multiples; `Day1` is a fixed 24-hour UTC bucket and is not changed by the chart time zone. Weeks (Monday anchor), months, years and calendar `Custom` spans align to local boundaries in the configured `ChartTimeZone` (default fixed UTC), with DST gaps resolved to the earliest UTC instant whose local time falls in the bucket.
- Tick check order is field validation -> `TradingSession::is_open` -> duplicate (identical to the last applied tick) -> out-of-order or closed/seeded bucket -> apply. Ignored ticks return empty `updates` and leave all state and the watermark unchanged. `seed(period, bars)` is allowed only before the first `push` and at most once per period; validation is all-or-nothing and ticks landing in a closed/seeded bucket are `OutOfOrder` for the whole tick.
- `turnover = tick.turnover.unwrap_or(price * volume)` accumulates per period; it is always non-negative and non-NaN (normal magnitudes finite; extreme finite inputs may overflow to `+inf` without panicking). `Bar` keeps its 48-byte layout and existing fields; turnover is returned alongside bars and written to `Series` by the host.
- Release tooling: `klinegp-agg` is the fifth public crate and is published after `klinegp-core` and before `klinegp-gpui` (`klinegp-core` -> `klinegp-agg` -> `klinegp-gpui` -> `klinegp` -> `klinegp-tui`). Its first crates.io publish requires a maintainer API token (`cargo login` + `cargo publish -p klinegp-agg --locked`), after which Trusted Publishing is configured; see `docs/releasing.md`.

### Added

- New workspace crate `crates/klinegp-agg` for deterministic trade-tick -> multi-period OHLCV aggregation: fixed UTC-epoch buckets and time-zone-aware calendar buckets (week/month/year and Custom spans), DST earliest-instant handling, explicit zero-side-effect issues, multi-period atomic updates, `seed` history semantics, `snapshot`, and accumulated turnover.
- Optional `iana-timezone` feature passthrough to `klinegp-core`; default builds stay free of `jiff`. `TickAggregator::config()` exposes the resolved configuration; calendar arithmetic uses i128 intermediates clamped to `i64` so no `i64` timestamp panics.
- Tests: unit/config/aggregation/issue/calendar suites in default mode (40 tests), real IANA/DST coverage for `America/New_York` and `Australia/Lord_Howe` under `--features iana-timezone` (42 tests), seed tests, and `proptest` properties for OHLCV invariants, volume conservation, turnover finiteness (normal ranges), determinism and invalid-tick zero side effects. The deterministic example is `crates/klinegp-agg/examples/synthetic_ticks.rs` (multi-period sync/rollover, session rejection, seed, turnover, and an `iana-timezone` DST week).
- Release/docs integration: `klinegp-agg` added to the workspace, `bump_version.py` registries and pin regexes, `publish_crates.sh` order, `test_bump_version.py` (including two-consecutive-bump regression tests), CI/release workflows (`klinegp-agg` `iana-timezone` clippy/tests and dependency guards), and `docs/releasing.md` first-publish guidance.
- Documentation across all eight site locales: new `guide/aggregation.md` plus mirrored capabilities, getting-started and migration pages, crate/root/root-zh READMEs, `docs-map` and theme navigation labels, `docs-content` page contract, `SKILL.md` routing and regenerated `docs/site/skills/klinegp/references`.

## [0.9.0] - 2027-01-02

### Changes

- docs: fix 0.9 locale capabilities tables and skill guidance (`526582e`)
- docs: align 0.9 locale migration and workspace v2 references (`f2549ee`)
- docs: document 0.9 time zone and DST support (`e9c1880`)
- fix(gpui): clean up time zone test lints (`b73c916`)
- feat(gpui): add IANA time zone example (`5bfd2d7`)
- feat: add optional IANA time zone resolver backed by jiff (`d54a8da`)
- fix(gpui): migrate desktop preview to chart time zone (`ed160aa`)
- refactor!: move time zone out of display options and raise workspace to v2 (`edec0fa`)
- feat(gpui,tui): add chart time zone setting (`8de8550`)
- feat(core): resolve time zone per timestamp in axis and scene (`b8afed1`)
- feat(core): add chart time zone resolver contract (`ea5dc27`)
- fix(release): keep README version wording bump-safe (`33c77f3`)

### Compatibility

0.9.0 is a pre-1.0 minor release with source-level and workspace wire-format changes. Default builds keep the existing dependency set; IANA/DST support is opt-in through the `iana-timezone` feature.

- `DisplayOptions` no longer has a `timezone: TimeZoneOffset` field and no longer has `format_tooltip_time(ts_ms)`. It remains `Copy` and keeps `show_timezone_suffix`. Update full struct literals and set the chart-level time zone instead (`ChartConfig.time_zone`, `view.set_time_zone`, `TuiApp::set_time_zone` or `ChartSceneInput.time_zone`); format tooltip times with `ChartTimeZone::format_tooltip_time(ts_ms, options.show_timezone_suffix)`.
- New time zone contract: `ChartTimeZone` (`Fixed(TimeZoneOffset)` or `Resolver(Arc<dyn TimeZoneResolver>)`; `Clone` but not `Copy`; default `Fixed(UTC)`; `fixed`, `resolver`, `offset_at`, `label_at`, `format_tooltip_time`, `fixed_offset`, `identifier`, feature-gated `iana`) and `TimeZoneResolver` (`offset_at`, default `label_at`, default `identifier`) are exported from `klinegp-core` and the `klinegp` facade. Axis ticks, crosshair bubbles, tooltip times, suffixes and `TimeLabelContext.timezone` resolve per timestamp; `TimeLabelContext.timezone` is the offset resolved at that tick. `TimeZoneOffset`, `format_time_label_in_zone`, `format_tooltip_time_in_zone` and `time_ticks` keep their signatures and fixed-offset output.
- `time_ticks_with_options` is removed: use `time_ticks_with_zone(series, viewport, plot, min_spacing_px, &options, &time_zone)`. The `options` parameter remains for call-site compatibility; the time zone comes only from `ChartTimeZone`.
- `ChartSceneInput` gains the required borrowed field `time_zone: &ChartTimeZone`. `build_pane_crosshair_with_options_and_tooltip_formatter_and_style` and `build_crosshair_with_options_and_tooltip_formatter` gain `time_zone: &ChartTimeZone` right after `options`. Simpler variants keep their signatures and format with fixed UTC. Update external struct literals and callers.
- GPUI and TUI host APIs: `ChartConfig.time_zone` (default `Fixed(UTC)`; `ChartConfig` remains `Clone`), `KLineChartView::time_zone()` and `set_time_zone(zone, cx) -> bool`; a real change invalidates the scene cache, increments `ui_revision` and notifies, while equal values return `false` (fixed offsets compare by value, resolvers by `Arc::ptr_eq`). `set_display_options` no longer touches time zones. `TuiApp::time_zone()` / `set_time_zone(zone) -> bool` mirror this and rebuild the scene on the next frame. Neither renderer adds an interactive time zone selector or CLI flag.
- Optional `iana-timezone` feature: off by default on `klinegp-core`, `klinegp-gpui`, `klinegp-tui` and `klinegp`; it adds `IanaTimeZone`, `IanaTimeZoneError`, `ChartTimeZone::iana(&str) -> Result<_, IanaTimeZoneError>` and transitive feature forwarding, backed by `jiff 0.2.46` with a bundled tzdb. Default builds gain no dependency.
- Workspace format v2: `WORKSPACE_FORMAT_VERSION = 2`; `WorkspaceEnvelope` gains `time_zone: WorkspaceTimeZone` and `display` drops `timezone_minutes` (keeping `show_timezone_suffix`). `capture_workspace(&view)` now returns `Result<WorkspaceEnvelope, WorkspaceError>`; custom resolvers return `WorkspaceError::UnsupportedTimeZone`. The v2 wire uses `"time_zone":{"kind":"fixed","offset_minutes":480}` or `{"kind":"iana","identifier":"Asia/Shanghai"}`. v1 documents still read (`display.timezone_minutes` maps to a fixed zone, `show_timezone_suffix` is preserved) and are written back as v2. Reading or applying an IANA workspace needs the `iana-timezone` feature; empty or unknown identifiers, invalid offsets and unknown kinds fail explicitly, and `apply_workspace` leaves the view unchanged on failure. `WorkspaceError` adds `UnsupportedTimeZone { reason }`; invalid offsets use `InvalidDisplay` with field `timezone_minutes` (v1) or `time_zone.offset_minutes` (v2).
- Unchanged: `ChartEvent` still has 16 variants; `overlay_store` and `marker_store` formats are unchanged; `TimeZoneOffset` and fixed-offset formatting output are unchanged; `Bar.ts` remains UTC milliseconds; time zones only change display text and `TimeLabelContext.timezone`.

### Added

- Chart-level time zones: `ChartTimeZone` fixed offset or host `TimeZoneResolver`; default `Fixed(TimeZoneOffset::UTC)`; per-timestamp resolution for axis labels, crosshair bubbles, OHLC tooltip times, tooltip suffixes and `TimeLabelContext.timezone`; `format_tooltip_time(ts_ms, show_suffix)`, `fixed_offset()` and `identifier()`.
- Optional IANA/DST support through the `iana-timezone` feature: `IanaTimeZone`, `IanaTimeZoneError`, `ChartTimeZone::iana("America/New_York")`, `IanaTimeZone::identifier()`, strict identifier validation, numeric labels such as `UTC-5`/`UTC-4`, historical sub-minute offsets truncated toward zero, out-of-range timestamps falling back to UTC, backed by `jiff 0.2.46` with bundled tzdb. No time zone UI, CLI flag or online tzdb update.
- GPUI `ChartConfig.time_zone` and `KLineChartView::time_zone()` / `set_time_zone(zone, cx)`; TUI `TuiApp::time_zone()` / `set_time_zone(zone)`; workspace v2 fixed/IANA round-trip and v1 compatibility; `WorkspaceTimeZone::{Fixed, Iana}`.
- New feature-gated example `crates/klinegp-gpui/examples/iana_timezone.rs` rendering 15-minute bars across the 2024-03-10 America/New_York spring-forward transition, with optional `--crosshair-index <N>` tooltip injection.
- Documentation across all eight site locales (axes/formatting, API types/view/config, capabilities, FAQ, data integration, terminal, migration), five READMEs, regenerated `docs/site/skills/klinegp/references`, and a 0.9.0 migration section with old-to-new examples.

## [0.8.0] - 2027-01-01

### Changes

- fix(markers): guard label clamp and TUI dot hover fallback (`953c08d`)
- docs(i18n): mirror hotkey and TUI hover fixes (`e2582e4`)
- docs: fix hotkey API references and TUI dot hit wording (`59b7d7c`)
- fix(marker-store): satisfy clippy in test table type (`6d75db3`)
- docs: clarify TUI marker hover is state-only (`7623ce9`)
- docs(i18n): mirror 0.8 documentation in seven locales (`8d56b47`)
- fix(tui): make dot markers hoverable across cells (`0d2669e`)
- docs: document 0.8 markers and chart linking (`dc88b73`)
- feat(gpui): sync linked crosshairs by bar time (`cfabee3`)
- fix(gpui): satisfy clippy in marker navigation helper (`c26c19c`)
- feat(gpui): sync linked viewports by time window (`8eacf76`)
- feat(gpui): add ChartLinkGroup membership (`f110bbe`)
- feat(marker-store): add versioned marker JSON facade (`c4709b4`)
- feat(gpui): add keyboard navigation between markers (`356107d`)
- feat(tui): render multi-pane marker shapes (`6db51ea`)
- feat(gpui): expose multi-pane marker layout stats (`8e29568`)
- feat(core): lay out marker shapes across panes with stats (`776876d`)
- feat(core): add marker shapes, panes and overlay colours (`4399069`)

### Compatibility

0.8.0 is a pre-1.0 minor release with source-level changes. There are no new runtime dependencies, no IANA/DST support, and no migration for existing Overlay or workspace JSON.

- `ChartMarker` gains `pane: PaneId` (default `PaneId(0)`; set it with `with_pane`). Update full struct literals or exhaustive destructuring, or construct markers with `ChartMarker::new`. `pane` is not a `MarkerError` case; layout skips panes outside the effective layout.
- `MarkerStyle` changes from `{ color_index: u8 }` to `{ color: OverlayColor, shape: MarkerShape }`. `MarkerStyle::default()` remains `OverlayColor::Palette(0)` + `MarkerShape::Bubble`. Migrate `MarkerStyle { color_index: n }` to `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }`; custom RGBA (`OverlayColor::Custom(Color)`) is now accepted.
- Layout types: `MarkerBubbleLayout.color_index` becomes `color: OverlayColor` and the struct gains `pane` and `shape`; `MarkerCardLayout.color_index` becomes `color`; `MarkerFrameLayout` gains `stats: MarkerLayoutStats`. `MarkerShape`, `MarkerLayoutStats` and `layout_marker_frame_panes` are new public items; `layout_marker_frame`/`layout_marker_bubbles` remain single-pane `PaneId(0)` wrappers and `layout_marker_card` keeps its signature. Update external literals and destructuring.
- `HotkeyAction` appends `PreviousMarker` and `NextMarker` (the enum is `#[non_exhaustive]`; external matches need new arms or `_`). Default unmodified `[`/`]` bindings are part of `HotkeyBindings::default_bindings()` and the implicit default layer, gated by `builtin_enabled`; explicit `with_binding` overrides still win. Navigation emits only the existing `MarkerInteractionChanged` and does not consume the key when there is no placed, detail-bearing target.
- New `klinegp::marker_store` v1 facade: `MARKER_FORMAT_VERSION = 1`, `MarkerEnvelope`, `MarkerEnvelopeError`, `serialize_markers` and `deserialize_markers` (also re-exported at the crate root). Format v1 is new and has no earlier version.
- New GPUI API: `ChartLinkGroup` (`klinegp-gpui`, re-exported by `klinegp`), `KLineChartView::link_group()` and `set_link_group(Option<ChartLinkGroup>, cx) -> bool`. It is opt-in, host-created and not supported by the TUI.
- Unchanged: `ChartEvent` still has 16 variants (none added for marker navigation or linking; `MarkersChanged` carries the extended `ChartMarker`); `overlay_store` v1/v2 and `workspace_store` v1 formats and behavior are unchanged and markers are not added to workspace snapshots; `ChartConfig` is unchanged.

### Added

- Event markers 2.0: multi-pane `ChartMarker.pane`; `MarkerShape::{Bubble, Dot, Flag}`; `MarkerStyle { color: OverlayColor, shape: MarkerShape }`; per-pane, per-side avoidance in host list order for Bubble/Flag with Dot excluded; skip categories and invariants in `MarkerLayoutStats`; `KLineChartView::marker_layout_stats()`; `layout_marker_frame_panes` multi-pane layout entry with `solve_layout`/`PaneAxisScales`.
- Keyboard marker navigation: `HotkeyAction::{PreviousMarker, NextMarker}` with default `[`/`]` bindings; time-ordered wrapping navigation across panes among placed markers with detail; sets the active marker, clears hover and emits one `MarkerInteractionChanged`.
- Marker persistence: strict `marker_store` v1 JSON (`{"version":1,"markers":[...]}`) with a single validation pass (per-index marker validation then duplicate-id check), unknown-field/enum rejection and no partial output; `MarkerEnvelope` and `MarkerEnvelopeError`.
- GPUI view linking: `ChartLinkGroup` cloneable shared handle with weak members and `member_count()`; `KLineChartView::link_group()` / `set_link_group()`; main-pane visible time window and crosshair sync by time across periods (containing-bar crosshair mapping, `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]` guard, peers apply silently through their normal state path without `ViewportAction` or feedback loops).
- TUI: multi-pane marker layout and hit-testing for Bubble/Dot/Flag and palette or custom RGBA colours via the shared core scene. Fixed detail cards, keyboard marker navigation and `ChartLinkGroup` remain GPUI-only; `marker_store` is host-side only and not wired into the CLI/TUI.

## [0.7.1] - 2026-12-31

### Changes

- fix(gpui): keep host-modal text edit across focus loss (`f8429a3`)
- docs(releasing): note multi-line extra_notes input handling (`604d792`)
- docs: restore 0.7.0 compatibility changelog formatting (`3e4af1d`)

## [0.7.0] - 2026-12-31

### Changes

- test(gpui): satisfy clippy in feature-gated tests (`3a2e153`)
- docs: keep crate README IME notes version-agnostic (`5f58867`)
- docs: keep README IME note version-agnostic (`8fb68c1`)
- feat(preview-web): expose Undo/Redo buttons for overlay history (`c92f67b`)
- docs: document 0.7.0 creative workspace and migration (`326d767`)
- feat: add canvas text editing with IME gate (host modal fallback) (`b218e6f`)
- feat: add versioned overlay clipboard and duplication (`6611d20`)
- feat: add marquee selection and grouped overlay dragging (`0024ee7`)
- feat: add multi-selection and bulk overlay edits (`f301db8`)
- feat(gpui): wire overlay history into view events and gestures (`b36280b`)
- feat(workspace): atomically restore workspace snapshots (`7dc9fbb`)
- feat(core): add overlay edit history and transactions (`6b7444b`)
- feat(workspace): add v1 workspace envelope and capture (`b4a0783`)

### Compatibility

- **`ChartEvent`**: The `SelectionChanged` payload now includes `selected_overlays: Vec<OverlayId>` (the full selection in draw order); added `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `OverlayTextEditRequested { overlay, current_text }`, and `OverlayTextEditClosed { overlay, committed }`, for 16 variants in total. The enum remains `#[non_exhaustive]`, so keep a `_` arm.
- **`ChartSceneInput`**: Added the borrowed fields `selected_overlays: &[OverlayId]` and `marquee: Option<Rect>`; external struct literals need updating.
- **`ChartConfig`**: Added `history_capacity: usize` (default `DEFAULT_HISTORY_CAPACITY = 100`; `0` disables history); complete struct literals must use `..Default::default()` / `..ChartConfig::single_pane()` or add the field.
- **`HotkeyAction` and default bindings**: Added `CopySelectedOverlays`, `CutSelectedOverlays`, `PasteOverlays`, `DuplicateSelectedOverlays`, `SelectAllOverlays`, and `DeleteSelectedOverlays`; external exhaustive `match` expressions need the new arms. Delete/Backspace now triggers `DeleteSelectedOverlays` by default (bulk-deletes all selected unlocked overlays as one history entry); the old `DeleteSelectedOverlay` remains available for explicit binding but no longer has a default binding. The platform primary modifier (Command on macOS, Control on other platforms) + C/X/V/D/A forms an implicit default editing layer (not listed in `bindings()` and can be disabled with `set_builtin_enabled(false)`), with priority after explicit `with_binding` and custom bindings and before built-in navigation.
- **Persistence formats**: `overlay_store` remains format version 2 (v1 is still readable; no migration needed); new clipboard format v1 (`OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`) and `workspace_store` format v1 (with nested Overlay document v2). Unknown versions, duplicate ids, and invalid content are all rejected, with zero side effects on failure.
- **New APIs (additive changes)**: `OverlayClipboard`, `OverlayClipboardError`, `ClipboardEnvelopeError`, `PasteOffset::{Auto, None, Data}`, `validate_overlay_text`, and the workspace-related types and functions (`klinegp::workspace_store` or crate-root re-exports); new View methods: `selected_overlays`, `select_overlays`, `toggle_overlay_selection`, `clear_overlay_selection`, `select_all_overlays`, `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected`, `delete_selected_overlays`, `copy_selected_overlays`, `cut_selected_overlays`, `paste_overlays`, `duplicate_selected_overlays`, `editing_overlay_text`, `begin_overlay_text_edit`, `commit_overlay_text_edit`, `cancel_overlay_text_edit`, `history_depth`, `can_undo`, `can_redo`, `undo`, `redo`, `clear_edit_history`, `begin_edit_transaction`, `commit_edit_transaction`, and `cancel_edit_transaction`.
- **Dependencies**: No new third-party crate dependencies; `klinegp-gpui` promotes the existing `serde` / `serde_json` from dev-dependencies to normal dependencies to support `workspace_store`. Please verify against `Cargo.lock` and the respective `Cargo.toml` files before release.
- **Text rules unchanged**: non-empty, single-line, no control characters or newlines, and at most 160 Unicode scalars; text operations on non-text overlays return `UnexpectedText`.
- **IME gate conclusion**: Real CJK IME verification has not been completed, so the gate does not pass; 0.7.0 does not provide an inline canvas editor, IME composition, or an ASCII-only editor.
- **Platform and toolchain**: Rust 1.101.0 / edition 2024 / `gpui = "=0.3.0"`; no MSRV change.

## [0.6.0] - 2026-12-31

### Changes

- refactor: migrate justified lint allows to expect (`403b355`)
- chore: upgrade Rust toolchain to 1.101.0 (`189817e`)
- refactor: adopt recent Rust idioms in core, CLI and GPUI (`6c436d2`)
- fix(docs): quote terminal frontmatter and sync skill reference (`0cbc3d4`)
- style(tui): apply rustfmt to 0.6 TUI changes (`3c1e619`)
- docs(tui): document the read-only analysis contract (`2bf9ef5`)
- feat(tui): accept host-driven tick and bar updates (`ec3acca`)
- feat(cli): add playback controls and read-only mouse (`95098de`)
- feat(tui): add read-only pointer hover and selection (`5126dba`)
- feat(tui): add keyboard crosshair and legend values (`cafd1f2`)
- feat(tui): render host-provided overlays and markers read-only (`1eb5207`)

## [0.5.0] - 2026-12-29

### Changes

-- feat(tui): add `klinegp-tui` (ratatui scene rasterizer plus an optional `app` feature with platform-neutral state, input and synthetic tick playback) and the `klinegp-cli` terminal chart binary
- feat(core): share chart scene composition between GPUI and terminal hosts
- feat(demo): add the browser TUI demo and homepage TV TUI console with play/pause, 1x/4x/16x speed, theme, period and reset controls
 - feat(site): build and deploy the browser TUI preview in the Pages workflow and show the homepage TV's GPUI/TUI switch by default (`?mode=tui` deep link preserved)
 - feat(site): enlarge the homepage TV's GPUI/TUI switch and flip the chassis between renderers (reduced-motion falls back to an instant switch)
- feat(tui): support truecolor/256/16/mono palettes, CJK-aware text, mono shape redundancy and Braille sub-cell rendering
- fix(tui): restore the 6/4 current-price dash rhythm and keep grid colour at Braille cell crossings

### Compatibility

-- New workspace crate `klinegp-tui` (public) with a default-off `app` feature; `klinegp-cli` is a binary crate (`publish = false`).
- The historical `demo/preview-tui` feasibility spike was removed in favour of `klinegp-cli`; its sample CSV moved to `crates/klinegp-cli/examples/sample.csv` and its snapshots to `docs/research/assets/`.
- `klinegp-core` now owns the shared scene composition used by the GPUI adapter; GPUI rendering and events are unchanged.

## [0.4.0] - 2026-12-29

### Changes

- feat(demo): finish 0.4 host formatting, snapshot export and docs (`78a26ae`)
- feat(demo): showcase 0.4 extension, style and overlay APIs (`6cc21ad`)
- feat(preview-data): add STEPBAND indicator and shared demo catalog (`47418d0`)
- docs(site): document 0.4 extension style and interaction APIs in eight locales (`942d13c`)
- fix(gpui): isolate hex input state and guard custom hotkey ids (`e1fc45b`)
- ci(release): verify docs after bump and support extra release notes (`4d8300f`)
- docs: add 0.4 extension and interaction example (`65f05f1`)
- feat: add overlay query/batch removal and big-number formatting (`7a33fdd`)
- feat(gpui): add custom hotkey bindings and custom hotkey events (`39dfccc`)
- feat(overlay): add style v2 and overlay_store v2 migration (`19a8147`)
- feat(indicator): add catalog, step/band outputs, output styles and snapshots (`b296cd7`)
- chore(release): align 0.3 changelog docs facts and CI coverage (`66a9879`)
- fix(gpui): keep brush armed on click and add style panel close (`d0ce3d2`)
- feat(gpui): show indicator legend values at crosshair (`74e59f6`)
- fix(gpui): draw overlays from touch drags (`94b4567`)
- docs: stop repeating GPUI version in README prose (`ef7a8da`)
- fix(release): keep pinned GPUI versions when bumping READMEs (`37c4895`)
- ci: run primary format, lint and test gate on ubuntu-latest (`6a6b7c5`)
- chore(demo): refresh preview lockfiles for 0.3 path crates (`5793fe9`)
- feat(demo): adopt 0.3 runtime panes, gesture switches and symbol meta (`a683947`)
- docs(site): index 0.3 examples across locales (`9d79f1b`)
- feat(examples): add 0.3 showcase and realtime status events (`807d6ac`)

## [0.3.0] - 2026-12-28

### Changes

- docs: document cross-platform headless test tier (`14ac6e6`)
- ci: run cross-platform GPUI headless tests (`873810a`)
- fix(core): keep golden snapshots LF on Windows (`5824b02`)
- docs: document cross-platform CI build tier (`01076d5`)
- ci: add Linux and Windows build checks (`6beda5e`)
- docs: document WP4 events (`257357d`)
- feat(gpui): emit main-pane candle clicks (`76ef8b5`)
- feat(gpui): emit viewport action events (`14b190a`)
- feat(gpui): emit pane and divider events (`0b629a5`)
- docs: document runtime pane and input controls (`9ed0fe3`)
- feat(gpui): add zoom and scroll input switches (`d5c29d3`)
- feat(gpui): remove overlays by id (`0917805`)
- feat(gpui): add runtime pane controls (`96d6e6c`)
- fix(gpui): retain pending realtime subscribe tasks (`8e398da`)
- test(docs): align capabilities browser assertions (`814c44d`)
- docs: align remaining realtime documentation (`105cc95`)
- docs: document 0.3 realtime sessions (`50d82e8`)
- feat(gpui): auto-manage realtime subscriptions across loads (`7f8a647`)
- feat(gpui): manage realtime subscription lifecycle (`83233fc`)
- test(gpui): fix redundant borrows in p45 (`af0bc00`)
- feat: apply and push complete realtime bars (`89410c5`)
- feat(core): add realtime subscription contract (`107e3de`)
- fix(demo): handle extended Period variants in preview (`d919f84`)
- test: cover 0.3 review compatibility edge cases (`8379281`)
- docs: close 0.3 compatibility review findings (`ce80aff`)
- docs: document 0.3 metadata, periods and compatibility (`9e04bde`)
- feat: extend periods with seconds, years and custom spans (`2333cef`)
- feat(gpui): apply symbol metadata to chart display (`42348d4`)
- feat(core): add symbol metadata and volume precision fallback (`e7f9d22`)
- chore: mark growable chart enums non-exhaustive (`eb31bef`)
- refactor(site): publish a single English llms.txt set (`c44fb46`)
- fix(site): move AI guide section above feature guides (`c6cb7a0`)
- fix(site): use GitHub Dark syntax colors for code blocks (`53df96c`)
- feat(site): add AI assistants guide section in eight locales (`8aa188e`)
- feat(site): generate llms.txt artifacts and add KLineGP skill (`009fd13`)
- feat(site): complete documentation map with six final guides (`95cdbfc`)
- docs(site): add charts, interaction, errors and development guides (`afaaad6`)
- fix(site): keep guide pager flow and extend browser timeouts (`975b926`)
- docs(site): refresh capabilities map and onboarding guides (`efd93af`)
- refactor(site): derive navigation labels and checks from locale UI (`ae79664`)
- docs(site): add custom indicator, events, markers and reference guides (`81031f2`)
- docs(site): align guides with KLineGP 0.2.0 (`257b0cf`)
- feat(site): group documentation navigation with a single page map (`21605c9`)
- docs(site): add data, indicators, overlays and View API guides (`58395ba`)
- fix(preview): keep playback running across control changes (`583a7bd`)
- fix(preview): tolerate slow mobile startup and report boot errors (`ff1695e`)
- docs: mark event markers as released in READMEs (`55314ca`)
- fix(site): remove duplicate external nav arrows (`80f017d`)
- fix(site): keep appearance switch in the nav bar (`7fc8f98`)
- feat(site): support eight locales and browser detection (`788ed6f`)

### Added

- `SymbolMeta` display metadata (`price_precision`, `volume_precision`, `display_name`) exported from `klinegp-core` and the `klinegp` facade; the view API adds `set_symbol_meta(meta, cx)` and `symbol_meta()`.
- Global `DisplayOptions.volume_precision: Option<u8>` and `DisplayOptions::with_symbol_meta(Option<&SymbolMeta>)`, the single merge point for per-symbol price and volume precision overrides.
- `Period` variants `Second1`, `Second5`, `Second15`, `Second30`, `Year1` and `Custom(PeriodSpec)`, plus `Period::label()` and the new public types `PeriodSpec { unit, span }` and `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`.
- `DataLoader::subscribe` for optional real-time updates, with `SubscribeRequest`, `RealtimeSink`, `RealtimeSinkClosed`, `RealtimeUpdate`, `RealtimeBar`, `RealtimeSubscription` and `RealtimeSubscribeFuture`; the default implementation returns `None`.
- `Series::apply_bar` and the view's `push_bar` for complete real-time bars, with `BarOutcome` and `BarDropReason`.
- `KLineChartView::realtime_status`, `restart_realtime` and `stop_realtime`, the `RealtimeStatus` enum, and the automatic subscription lifecycle across Latest loads, symbol and period switches, `set_data`, `set_loader` and drop.
- `ChartEvent::RealtimeStatusChanged`, dispatched after the existing seven event kinds only when the real-time status actually changes.
- Runtime pane controls: `PaneInsert` (`After(PaneId)` / `End`) and the view methods `create_indicator_pane`, `create_registered_indicator_pane`, `remove_pane`, `set_pane_height_ratio`, `set_pane_maximized` and `maximized_pane`. Indicator pane creation is atomic, so a failed call leaves layout, indicator set, selection, viewport, parameter dialog and cache unchanged; pane ids stay stable and deletion never renumbers them. Maximizing solves only a temporary single-pane layout while `layout()` keeps the full configuration, hidden panes return `None` from queries, and while the main pane is hidden Overlays, markers and the last-price layer are not drawn or hit-tested. Removing a maximized pane, including through `remove_indicator` auto-removal, restores the full layout first.
- `remove_overlay(id, cx)` deletes an Overlay by id, returning `false` for an unknown id or a locked object; deleting the selected Overlay clears the selection. Unlike `clear_overlays`, which still force-removes locked Overlays and clears the active tool, this method cannot delete locked objects.
- `ChartConfig.zoom_enabled` and `ChartConfig.scroll_enabled` (both default `true`) with the view getters and setters `zoom_enabled()`, `set_zoom_enabled()`, `scroll_enabled()` and `set_scroll_enabled()`. Disabling gates only user gestures and shortcuts (wheel and keyboard zoom, drag/keyboard pan and `Scroll*` actions); programmatic `zoom_at_*`, `scroll_*` and `set_viewport` remain available, and the setters do not repaint.
- `ChartEvent` gains `PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`, `ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`, `CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }` and `PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`, plus the public `ViewportActionKind { Zoom, Scroll }` exported from `klinegp-gpui` and re-exported by the `klinegp` facade. The fixed order appends the four new events after `RealtimeStatusChanged`: `PanesChanged` is a state event, followed by the three action events `ViewportAction`, `CandleBarClicked` and `PaneDividerDragged`. `PanesChanged` compares pane count and order, each pane's `id`, `kind` and `height_ratio`, and the maximized pane; it carries the full configured layout even while maximized and ignores `y_axes` / `indicators`-only changes. A divider drag emits no `PanesChanged` while dragging, though starting the drag still clears the crosshair (dispatching `CrosshairChanged`) and can clear the hovered-marker state (`MarkerInteractionChanged`) at drag start; at the user's release, mouse exit that ends the drag, or focus loss it emits `PanesChanged` first (only when a ratio changed) and then exactly one `PaneDividerDragged`; a zero-movement release emits only `PaneDividerDragged`, and a programmatic end or cancel does not emit it. `ViewportAction` is emitted once per action after `VisibleRangeChanged` only when the viewport actually changed: wheel zoom is `Zoom` on the pointer-hit visible pane, keyboard `Plus`/`Minus` is `Zoom` and Left/Right arrows / Page keys are `Scroll` on the first visible pane of the effective layout, left-drag pan is `Scroll` on the pane where the button went down, and programmatic `zoom_at_*` is `Zoom` while `scroll_*` / `scroll_to_real_time` is `Scroll` with an explicit pane or the first visible pane; `set_viewport` emits only `VisibleRangeChanged`. `CandleBarClicked` fires only for a left click with at most 3 logical px of movement and the same main-pane candle slot on press and release, on a visible main price pane, with `data_index` including the forming bar and `bar` matching the current series at event time; blank areas, axes, legends, Overlay hits or an active Overlay tool, marker bubbles, toolbars, dialogs, menus and their popups, the retry banner, dividers, an active marker and a hidden main pane do not emit it, and disabled zoom/scroll does not suppress it.

### Compatibility

- `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` and `Period` are now `#[non_exhaustive]`. Downstream exhaustive matches need a wildcard arm (`_`).
- `Period` gains new variants and custom spans; existing JSON values such as `"Min1"` remain readable, while custom periods serialize as `{"Custom":{"unit":"Minute","span":2}}`. Because `Custom(PeriodSpec)` carries data, `Period` is no longer a fieldless enum: integer casts such as `period as u8` no longer compile; replace them with an explicit `match`, `label()` or serde.
- `DisplayOptions` gains `volume_precision: Option<u8>` after `price_precision`. Full struct literals must add the field or use `..Default::default()`; exhaustive destructuring patterns likewise need the field or `..`.
- `set_symbol_meta` clamps both precision fields to `0..=12`; an equal normalized value returns `false` without invalidating the scene cache, incrementing `ui_revision` or notifying. `set_data` and a successful `switch_symbol` clear metadata, `switch_period` preserves it, and a symbol switch rejected without a loader leaves it unchanged.
- `DataLoader::subscribe` has a default implementation returning `None`, so existing loaders need no changes. `RealtimeStatus` is `#[non_exhaustive]`.
- `ChartEvent` is `#[non_exhaustive]`; the new `RealtimeStatusChanged` variant only affects exhaustive matches without a wildcard arm.
- `klinegp-gpui` now directly depends on `async-channel = "2"` (previously pulled in transitively by gpui).
- `ChartConfig` gains two `bool` fields at the end, `zoom_enabled` and `scroll_enabled`, both defaulting to `true`. Full struct literals must add both fields or use `..Default::default()`; exhaustive destructuring patterns must add them or `..`. Both can be toggled at runtime through the view setters without a repaint.
- `PaneInsert` and the new pane, overlay and viewport methods are additive APIs; the `overlay_store` JSON version is unchanged.
- `ChartEvent` remains `#[non_exhaustive]` and the four new variants are appended after `RealtimeStatusChanged`; the original seven event kinds and `RealtimeStatusChanged` keep their semantics and relative order, so existing matches with a wildcard arm keep compiling. `set_pane_height_ratio` now emits `PanesChanged` on success. Programmatic `zoom_at_*` and `scroll_*` now emit `ViewportAction` after `VisibleRangeChanged`, while `set_viewport` still emits only `VisibleRangeChanged`. There is no Cargo, version or `overlay_store` change.

```rust
match event {
    ChartEvent::VisibleRangeChanged { .. } => {}
    _ => {}
}

let display = DisplayOptions {
    volume_precision: None,
    ..Default::default()
};
let period = Period::Custom(PeriodSpec {
    unit: PeriodUnit::Minute,
    span: 2,
});
let tag = match period {
    Period::Min1 => 0,
    Period::Day1 => 6,
    _ => 255,
};
let config = ChartConfig {
    zoom_enabled: false,
    scroll_enabled: false,
    ..ChartConfig::single_pane()
};
```

## [0.2.0] - 2026-12-25

### Changes

- fix(brand): update favicons to the new KLineGP logo (`9b85e16`)
- feat(brand): use new KLineGP logo in docs and preview-web (`f2fe700`)
- fix(preview): scale right price axis for narrow viewports (`1aaa915`)
- fix(preview): follow light theme and keep chart usable on narrow screens (`6009e5c`)
- fix(readme): keep the release version bump contract (`03a5708`)
- docs(site): sync event markers into the bilingual docs center (`13b2739`)
- fix(site): hide live poster from accessibility tree (`855240b`)
- test(site): stabilize real-WASM loading presentation assertions (`93d2574`)
- ci: build and deploy docs and preview atomically (`0385d90`)
- docs: converge READMEs and document embed bridge (`e58493f`)
- docs(site): complete bilingual guides and verify navigation/search (`b66e114`)
- docs(site): author getting started, embedding and capabilities (`70dc6f1`)
- feat(site): harden terminal failures, fallbacks and accessibility (`b06f45d`)
- feat(site): drive the real preview iframe from terminal controls (`6b8d968`)
- feat(site): add Deep Tape homepage and real embed poster (`c5b2efc`)
- ci: avoid duplicate runs on pull request branches (`1fe37df`)
- ci: pin test runner to macos-15 (`81facd4`)
- feat(site): add Deep Tape theme shell and language switch (`51f4f61`)
- feat(preview-web): bridge embed state and host commands (`8d8ee25`)
- feat(preview-web): add embed mode with chart-only layout (`b2f9ca1`)
- test(site): add merged build checks and browser harness (`8d6f8eb`)
- docs(site): scaffold bilingual VitePress project (`1033098`)
- fix(gpui): keep marker hit layout across redraws and expand marker tests (`f6ad3e2`)
- fix(preview-web): localize example markers and refresh them on locale change (`6c22dd4`)
- fix(core): handle single-bar point anchors and rounded marker accents (`d4d9323`)
- fix(core): satisfy strict clippy for event markers (`b792028`)
- docs: document event markers and 0.2.0 compatibility (`0e95399`)
- feat(preview-web): show synthetic example event markers (`6c75543`)
- feat(gpui): handle marker hover, pin and dismissal input (`1f50e04`)
- feat(gpui): emit marker list and interaction chart events (`ea77600`)
- feat(gpui): store markers and wire them into chart scenes (`f912d85`)
- feat(core): render event markers in a dedicated screen layer (`487b56f`)
- feat(core): lay out marker detail cards and hit testing (`1dd785a`)
- feat(core): lay out marker anchors, bubbles and collisions (`65c690d`)
- feat(core): add chart event marker model and validation (`189ecab`)
- feat(preview-web): add GitHub repository link (`1074c55`)
- chore(release): add manual SemVer release workflow (`3a4f49f`)
- docs: record 0.1.0 crates.io publication (`4505cd3`)

### Added

- Read-only, host-owned event marker layer: `ChartMarker`, `MarkerId`, `MarkerAnchor` (`Bar` and `Point`), `MarkerSide` (`Above` / `Below`), `MarkerStyle` (theme palette index 0..8), `MarkerDetail` and `MarkerError`, plus `validate_markers`, bubble/card/frame layout and hit-test helpers exported from `klinegp-core` and the `klinegp` facade.
- `KLineChartView` marker APIs: `markers`, `replace_markers` (transactional validation; identical list is a no-op), `clear_markers`, `hovered_marker`, `active_marker` and `dismiss_marker_detail`. Deterministic same-side bubble collision avoidance in host order; hover summary card, click-to-pin full detail card, Escape/outside-click dismissal; interactive markers yield to drawing tools, Overlay objects/handles, drag/draw sessions, divider drags, parameter dialogs, style panels and grouped menus. While a marker card is visible the OHLC tooltip is suppressed and the original `TooltipFormatter` returns after it closes.
- `Layer::Marker` scene layer for marker bubbles (leader lines stay on `Layer::Overlay`, detail cards on `Layer::Tooltip`); visible markers and the current card are included in SVG export.
- `ChartEvent::MarkersChanged` and `ChartEvent::MarkerInteractionChanged`, dispatched after the existing five events in the fixed order `MarkersChanged` then `MarkerInteractionChanged`; snapshots keep only the marker revision and interaction ids. Hosts that never call `replace_markers` emit no new events.
- preview-web single-chart workbench now shows host-owned synthetic example markers labelled "Example markers · not strategy signals" / "示例标记，非策略信号" (Bar and Point anchors, Above/Below, same-side collision, hover summary and pinned detail); the matrix view and preview-desktop are unchanged.

### Compatibility

- Source-level breaking change for downstream exhaustive matches on `ChartEvent` (two new variants) and `Layer` (new `Marker` variant); under pre-1.0 SemVer these ship in minor 0.2.0, not a 0.1.x patch.
- Hosts that do not call `replace_markers` get no new scene primitives, hits or events; `SimpleAnnotation` / `SimpleTag`, drawing tools, the style editor, grouped toolbar, `overlay_store` v1 JSON and existing `TooltipFormatter` behavior are unchanged.
- Event markers are display-only and not persisted: they are not part of `Overlay` or `overlay_store`, carry no buy/sell/order/strategy semantics, and are limited to the main price pane in this release.

## [0.1.0] - 2026-12-22

First public release of `klinegp-core`, `klinegp-gpui`, and `klinegp`.

### Added

- `klinegp-core`: financial data model (`Series`, `Period`, `Tick`), asynchronous `DataLoader`, indicators, overlay models, scaling, pane layout, scene construction, themes, localization and SVG scene export.
- `klinegp-gpui`: `KLineChartView` GPUI entity, `KLineChartElement` painter and text cache, pointer/keyboard input, crosshair, hotkeys, chart events and multiple Y-axis support.
- Indicators: 27 built-in indicators and compile-time Rust custom indicators (`IndicatorDefinition` / `IndicatorState`) with a shared legend, output visibility, parameter dialogs, Y-axis binding and incremental state.
- Overlays: 18 built-in drawing tools, editing and anchoring, style editing and grouped toolbars, plus versioned Overlay JSON persistence via `klinegp::overlay_store`.
- Host integration: axis tick and tooltip formatters, theme overrides, locale switching, chart event subscriptions and configurable hotkeys.
- Previews: a GPUI Web single-chart workbench and performance matrix, and a native desktop workbench and performance matrix, both using deterministic synthetic data.
- A shared compile-time custom `CHANNEL` indicator is enabled in the Web and desktop single-chart workbenches (default window 20; `UPPER`, `LOWER`, `MID` outputs).

### Compatibility

- Rust 1.100.0 (edition 2024) and GPUI `=0.3.0`.
- Verified in the release environment on macOS arm64; other platforms have not been verified.
- KLineGP is a chart component, not a market-data source or trading backend. Custom indicators are compile-time Rust implementations; scripts, hot reload and dynamic libraries are not supported.

[0.1.0]: https://github.com/pengwow/KLineGP/releases/tag/v0.1.0
[0.2.0]: https://github.com/pengwow/KLineGP/releases/tag/v0.2.0
[0.3.0]: https://github.com/pengwow/KLineGP/releases/tag/v0.3.0
[0.4.0]: https://github.com/pengwow/KLineGP/releases/tag/v0.4.0
[0.5.0]: https://github.com/pengwow/KLineGP/releases/tag/v0.5.0
[0.6.0]: https://github.com/pengwow/KLineGP/releases/tag/v0.6.0
[0.7.0]: https://github.com/pengwow/KLineGP/releases/tag/v0.7.0
[0.7.1]: https://github.com/pengwow/KLineGP/releases/tag/v0.7.1
[0.8.0]: https://github.com/pengwow/KLineGP/releases/tag/v0.8.0
[0.9.0]: https://github.com/pengwow/KLineGP/releases/tag/v0.9.0
[0.10.0]: https://github.com/pengwow/KLineGP/releases/tag/v0.10.0
