//! Interactive terminal application model.
//!
//! All viewport changes go through `klinegp_core::ChartState::apply`; the
//! scene is produced by core's shared composer, not by a terminal-specific copy.
//! The module is available with the crate's `app` feature and never creates a
//! terminal or binds a backend.

#[cfg(not(target_family = "wasm"))]
use std::time::Instant;
#[cfg(target_family = "wasm")]
use web_time::Instant;

use crate::{
    ColorMode, RenderOptions, RenderStats, composite, fill_buffer, quantize_color, render_scene,
};
use klinegp_core::{
    Action, AxisTickFormatters, Bar, BarOutcome, ChartLayout, ChartMarker, ChartSceneInput,
    ChartState, ChartStyle, ChartTimeZone, CrosshairState, DEFAULT_RIGHT_PADDING_RATIO,
    DisplayOptions, IndicatorBinding, IndicatorId, IndicatorSet, LoadStatus, Locale, MAX_BAR_WIDTH,
    MarkerError, MarkerFrameLayout, MarkerId, MarkerShape, Overlay, OverlayError, OverlayId, Pane,
    PaneId, PaneKind, Period, Point, PriceAxisStyle, PriceScale, PriceScaleMode, Prim,
    Rect as SceneRect, Scene, SceneMetrics, Series, SeriesError, Theme, Tick, TickOutcome,
    TooltipFormatter, Viewport, YAxis, auto_follow_right, clamp_viewport, compose_chart_scene,
    compute_axis_scales, default_analysis_indicators, format_price_with_options, hit_marker_bubble,
    hit_test_overlay, layout_marker_frame_panes, solve_layout, validate_markers, visible_range,
    x_to_index, zoom_at,
};
use ratatui_core::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};
use unicode_width::UnicodeWidthStr;

use crate::data::{SYMBOLS, TickFeed, build_synthetic_series, period_label};

/// Virtual logical pixels per terminal cell.
pub const CELL_WIDTH: f64 = crate::DEFAULT_CELL_WIDTH;
/// Virtual logical pixels per terminal cell.
pub const CELL_HEIGHT: f64 = crate::DEFAULT_CELL_HEIGHT;
/// Minimum bar pitch in terminal cells. Two cells leave a one-cell gap between
/// neighbours so candle bodies and volume bars stay visually separate.
pub const MIN_BAR_CELLS: f64 = 2.0;
/// Default bar pitch in terminal cells.
pub const DEFAULT_BAR_CELLS: f64 = 2.0;
const TITLE_ROW: u16 = 1;
const FOOTER_ROW: u16 = 1;

/// Playback speed exposed by the TUI controls and host bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackSpeed {
    One,
    Four,
    Sixteen,
}

impl PlaybackSpeed {
    /// All supported speeds in cycle order.
    pub const ALL: [Self; 3] = [Self::One, Self::Four, Self::Sixteen];

    /// Protocol id (`1x`, `4x`, `16x`).
    pub fn id(self) -> &'static str {
        match self {
            Self::One => "1x",
            Self::Four => "4x",
            Self::Sixteen => "16x",
        }
    }

    /// Delay between ticks at this speed, matching the GPUI preview.
    pub fn interval_ms(self) -> u32 {
        match self {
            Self::One => 500,
            Self::Four => 125,
            Self::Sixteen => 31,
        }
    }

    /// Parse a protocol speed id.
    pub fn parse(id: &str) -> Option<Self> {
        match id {
            "1x" => Some(Self::One),
            "4x" => Some(Self::Four),
            "16x" => Some(Self::Sixteen),
            _ => None,
        }
    }

    /// Next speed in the 1x → 4x → 16x → 1x cycle.
    pub fn next(self) -> Self {
        match self {
            Self::One => Self::Four,
            Self::Four => Self::Sixteen,
            Self::Sixteen => Self::One,
        }
    }
}

/// Chart colour theme exposed by the TUI controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

impl ThemeMode {
    /// Protocol id (`dark` or `light`).
    pub fn id(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    /// Parse a protocol theme id.
    pub fn parse(id: &str) -> Option<Self> {
        match id {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }

    /// The other theme.
    pub fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    fn theme(self) -> Theme {
        match self {
            Self::Dark => Theme::dark(),
            Self::Light => Theme::light(),
        }
    }
}

/// Authoritative playback state published to the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaybackSnapshot {
    /// Whether ticks are currently advancing.
    pub playing: bool,
    /// Current theme id.
    pub theme: ThemeMode,
    /// Current chart period.
    pub period: Period,
    /// Current playback speed.
    pub speed: PlaybackSpeed,
}

struct PlaybackState {
    playing: bool,
    speed: PlaybackSpeed,
    feed: Option<TickFeed>,
    ticks: u64,
    rolled: u64,
}

/// Semantic input actions, independent of the terminal event backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Input {
    PanLeft,
    PanRight,
    ZoomIn,
    ZoomOut,
    Follow,
    Reset,
    /// Move the keyboard crosshair one visible bar to the left.
    CursorLeft,
    /// Move the keyboard crosshair one visible bar to the right.
    CursorRight,
    /// Move the keyboard crosshair up by one terminal cell.
    CursorUp,
    /// Move the keyboard crosshair down by one terminal cell.
    CursorDown,
    /// Clear the keyboard crosshair.
    ClearCursor,
    /// Toggle synthetic playback play/pause.
    TogglePlayback,
    /// Cycle playback speed 1x → 4x → 16x → 1x.
    CycleSpeed,
    /// Toggle the dark/light chart theme.
    ToggleTheme,
    /// Cycle the chart period in display order.
    CyclePeriod,
    Quit,
}

/// Read-only pointer input in 0-based terminal cell coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerInput {
    /// Hover over the cell at `(column, row)`.
    Move {
        /// Terminal column, relative to the render area's left edge.
        column: u16,
        /// Terminal row, relative to the render area's top edge.
        row: u16,
    },
    /// Click the cell at `(column, row)`.
    Click {
        /// Terminal column, relative to the render area's left edge.
        column: u16,
        /// Terminal row, relative to the render area's top edge.
        row: u16,
    },
    /// Pointer left the terminal area.
    Leave,
}

/// Indicator bindings shown by the terminal app: MA(20), MA(60), VOL.
pub fn terminal_bindings() -> Vec<IndicatorBinding> {
    default_analysis_indicators()
        .into_iter()
        .filter(|binding| matches!(binding.pane, PaneId(0) | PaneId(1)))
        .take(3)
        .collect()
}

/// Terminal-adapted two-pane layout: a main pane plus a volume pane.
///
/// Widths and heights are virtual logical pixels; the caller chooses the virtual
/// size of one terminal cell. Core's layout solver keeps using its existing px model.
pub fn terminal_layout(cell_width: f64, cell_height: f64) -> ChartLayout {
    let bindings = terminal_bindings();
    let main_indicators: Vec<IndicatorId> = bindings
        .iter()
        .filter(|binding| binding.pane == PaneId(0))
        .map(|binding| binding.id)
        .collect();
    let volume_indicators: Vec<IndicatorId> = bindings
        .iter()
        .filter(|binding| binding.pane == PaneId(1))
        .map(|binding| binding.id)
        .collect();

    let mut layout = ChartLayout::single_main();
    layout.y_axis_width = 12.0 * cell_width;
    layout.x_axis_height = 2.0 * cell_height;
    layout.gap = 0.0;
    layout.panes[0].height_ratio = 0.72;
    layout.panes[0].indicators = main_indicators;
    layout.panes.push(Pane {
        id: PaneId(1),
        kind: PaneKind::Volume,
        height_ratio: 0.28,
        y_axes: vec![YAxis::right_linear()],
        indicators: volume_indicators,
    });
    layout
}

/// State for one terminal chart session.
pub struct TuiApp {
    series: Series,
    indicators: IndicatorSet,
    layout: ChartLayout,
    theme: Theme,
    display: DisplayOptions,
    time_zone: ChartTimeZone,
    state: ChartState,
    color_mode: ColorMode,
    title: String,
    last_plot: Option<SceneRect>,
    last_stats: Option<RenderStats>,
    last_scene_prims: usize,
    last_scene_build_us: f64,
    last_render_us: f64,
    symbol_index: Option<usize>,
    title_override: bool,
    theme_mode: ThemeMode,
    playback: PlaybackState,
    markers: Vec<ChartMarker>,
    hovered_marker: Option<MarkerId>,
    last_inner: Option<Rect>,
    last_marker_layout: Option<MarkerFrameLayout>,
    last_price_scale: Option<PriceScale>,
}

impl TuiApp {
    /// Build the app from deterministic synthetic data.
    pub fn synthetic(
        symbol_index: usize,
        period: Period,
        color_mode: ColorMode,
    ) -> Result<Self, String> {
        let series = build_synthetic_series(symbol_index, period)?;
        let symbol = SYMBOLS
            .get(symbol_index)
            .map(|symbol| symbol.code)
            .unwrap_or("KLINE-DEMO");
        let title = format!("KLineGP | {symbol} {} | synthetic", period_label(period));
        let mut app = Self::new(series, title, color_mode);
        app.symbol_index = Some(symbol_index);
        app.install_feed();
        Ok(app)
    }

    /// Build an app from an arbitrary closed-bar series.
    pub fn new(series: Series, title: impl Into<String>, color_mode: ColorMode) -> Self {
        let bindings = terminal_bindings();
        let mut indicators = IndicatorSet::from_bindings(&bindings);
        let _ = indicators.sync_all(&series);
        Self {
            series,
            indicators,
            layout: terminal_layout(CELL_WIDTH, CELL_HEIGHT),
            theme: Theme::dark(),
            display: DisplayOptions::default(),
            time_zone: ChartTimeZone::default(),
            state: ChartState::new(
                Viewport {
                    right: 0.0,
                    bar_width: DEFAULT_BAR_CELLS * CELL_WIDTH,
                    right_padding_ratio: DEFAULT_RIGHT_PADDING_RATIO,
                },
                true,
            ),
            color_mode,
            title: title.into(),
            last_plot: None,
            last_stats: None,
            last_scene_prims: 0,
            last_scene_build_us: 0.0,
            last_render_us: 0.0,
            symbol_index: None,
            title_override: false,
            theme_mode: ThemeMode::Dark,
            playback: PlaybackState {
                playing: false,
                speed: PlaybackSpeed::One,
                feed: None,
                ticks: 0,
                rolled: 0,
            },
            markers: Vec::new(),
            hovered_marker: None,
            last_inner: None,
            last_marker_layout: None,
            last_price_scale: None,
        }
    }

    /// Current series.
    pub fn series(&self) -> &Series {
        &self.series
    }

    /// Current viewport from the core chart state.
    pub fn viewport(&self) -> Viewport {
        self.state.viewport()
    }

    /// Whether the viewport follows the latest bar.
    pub fn auto_follow(&self) -> bool {
        self.state.auto_follow()
    }

    /// Host-provided overlays as last accepted by [`Self::replace_overlays`].
    pub fn overlays(&self) -> &[Overlay] {
        self.state.overlays()
    }

    /// Replace the host-owned overlay list. Validation is delegated to
    /// `ChartState::replace_overlays`; a rejected list leaves the state unchanged.
    pub fn replace_overlays(&mut self, overlays: Vec<Overlay>) -> Result<(), OverlayError> {
        self.state.replace_overlays(overlays)
    }

    /// The selected overlay id, if any. Selection is the only overlay mutation
    /// exposed by the read-only terminal app.
    pub fn selected_overlay(&self) -> Option<OverlayId> {
        self.state.selected_overlay()
    }

    /// Select or clear the highlighted overlay; unknown or hidden ids are rejected.
    pub fn set_selected_overlay(&mut self, id: Option<OverlayId>) -> bool {
        if let Some(id) = id
            && !self
                .state
                .overlays()
                .iter()
                .any(|overlay| overlay.id == id && overlay.visible)
        {
            return false;
        }
        self.state.apply(Action::SelectOverlay(id))
    }

    /// Host-provided event markers.
    pub fn markers(&self) -> &[ChartMarker] {
        &self.markers
    }

    /// Replace the host-owned marker list after validating ids and fields.
    /// An identical list is a no-op; a rejected list leaves the previous list,
    /// hover state and frame counters untouched. Hover survives only while its
    /// marker still exists and carries a detail card.
    pub fn replace_markers(&mut self, markers: Vec<ChartMarker>) -> Result<(), MarkerError> {
        validate_markers(&markers)?;
        if markers == self.markers {
            return Ok(());
        }
        self.markers = markers;
        let hover_is_valid = self.hovered_marker.is_some_and(|id| {
            self.markers
                .iter()
                .any(|marker| marker.id == id && marker.detail.is_some())
        });
        if !hover_is_valid {
            self.hovered_marker = None;
        }
        Ok(())
    }

    /// Marker currently previewed by the host pointer, if any.
    pub fn hovered_marker(&self) -> Option<MarkerId> {
        self.hovered_marker
    }

    /// Current keyboard crosshair from the core chart state.
    pub fn crosshair(&self) -> Option<CrosshairState> {
        self.state.crosshair()
    }

    /// Set the crosshair for a bar index and scene-local y coordinate.
    /// Returns false until a main plot has been rendered; the index is clamped
    /// to the series and y to the main plot.
    pub fn set_crosshair(&mut self, index: usize, y: f64) -> bool {
        let Some(plot) = self.last_plot else {
            return false;
        };
        let len = self.series.len();
        if len == 0 || !plot.is_valid() {
            return false;
        }
        let index = index.min(len - 1);
        let y = if y.is_finite() {
            y.clamp(plot.top(), plot.bottom())
        } else {
            plot.y + plot.height * 0.5
        };
        self.state
            .apply(Action::SetCrosshair(Some(CrosshairState { index, y })))
    }

    /// Clear the crosshair through the core state.
    pub fn clear_crosshair(&mut self) -> bool {
        self.state.apply(Action::SetCrosshair(None))
    }

    /// Handle read-only pointer input. Returns true when the crosshair, the
    /// hovered marker or the selected overlay changed. Invalid coordinates and
    /// unrendered frames return false after clearing stale hover state.
    pub fn handle_pointer(&mut self, input: PointerInput) -> bool {
        let (column, row) = match input {
            PointerInput::Leave => return self.clear_pointer_focus(),
            PointerInput::Move { column, row } | PointerInput::Click { column, row } => {
                (column, row)
            }
        };
        let (Some(inner), Some(plot), Some(layout)) = (
            self.last_inner,
            self.last_plot,
            self.last_marker_layout.as_ref(),
        ) else {
            let _ = self.clear_pointer_focus();
            return false;
        };
        if column < inner.x
            || column >= inner.x.saturating_add(inner.width)
            || row < inner.y
            || row >= inner.y.saturating_add(inner.height)
        {
            let _ = self.clear_pointer_focus();
            return false;
        }

        let point = Point {
            x: (f64::from(column - inner.x) + 0.5) * CELL_WIDTH,
            y: (f64::from(row - inner.y) + 0.5) * CELL_HEIGHT,
        };
        let hit = {
            let has_detail = |id: &MarkerId| {
                self.markers
                    .iter()
                    .any(|marker| marker.id == *id && marker.detail.is_some())
            };
            // Filter by detail BEFORE the Dot fallback: a cell-centre hit on a
            // detail-less Bubble/Flag must not block a detail-bearing Dot whose
            // 8px rect overlaps the hovered cell.
            hit_marker_bubble(layout, point)
                .filter(|id| has_detail(id))
                .or_else(|| {
                    // Dots are only 8px wide, so a cell-centre hit can miss a dot that
                    // straddles the 16px cell grid. Fall back to a Dot-only cell
                    // overlap so every visibly drawn dot has a hoverable cell without
                    // widening Bubble/Flag hit areas.
                    let cell = SceneRect::new(
                        f64::from(column - inner.x) * CELL_WIDTH,
                        f64::from(row - inner.y) * CELL_HEIGHT,
                        CELL_WIDTH,
                        CELL_HEIGHT,
                    );
                    layout
                        .bubbles
                        .iter()
                        .rev()
                        .filter(|bubble| bubble.shape == MarkerShape::Dot)
                        .find(|bubble| {
                            has_detail(&bubble.id)
                                && bubble.bubble_rect.left() < cell.right()
                                && cell.left() < bubble.bubble_rect.right()
                                && bubble.bubble_rect.top() < cell.bottom()
                                && cell.top() < bubble.bubble_rect.bottom()
                        })
                        .map(|bubble| bubble.id)
                })
        };
        if let Some(id) = hit {
            let mut changed = false;
            if self.hovered_marker != Some(id) {
                self.hovered_marker = Some(id);
                changed = true;
            }
            if self.state.crosshair().is_some() {
                changed |= self.state.apply(Action::SetCrosshair(None));
            }
            return changed;
        }

        let mut changed = self.hovered_marker.take().is_some();
        let inside_plot = point.x >= plot.left()
            && point.x <= plot.right()
            && point.y >= plot.top()
            && point.y <= plot.bottom();
        match input {
            PointerInput::Move { .. } => {
                let next = if inside_plot {
                    let range = visible_range(&self.state.viewport(), plot, self.series.len());
                    if range.is_empty() {
                        None
                    } else {
                        let raw = x_to_index(&self.state.viewport(), point.x, plot).round();
                        let index = if raw.is_finite() {
                            (raw as isize).clamp(range.start as isize, range.end as isize - 1)
                                as usize
                        } else {
                            range.end - 1
                        };
                        Some(CrosshairState {
                            index,
                            y: point.y.clamp(plot.top(), plot.bottom()),
                        })
                    }
                } else {
                    None
                };
                if self.state.crosshair() != next {
                    let _ = self.state.apply(Action::SetCrosshair(next));
                    changed = true;
                }
            }
            PointerInput::Click { .. } => {
                let next = if inside_plot {
                    let Some(price_scale) = self.last_price_scale.as_ref() else {
                        return changed;
                    };
                    hit_test_overlay(
                        self.state.overlays(),
                        self.state.selected_overlay(),
                        &self.series,
                        &self.state.viewport(),
                        plot,
                        price_scale,
                        point,
                    )
                    .map(|hit| hit.id)
                } else {
                    self.state.selected_overlay()
                };
                if self.state.selected_overlay() != next {
                    let _ = self.state.apply(Action::SelectOverlay(next));
                    changed = true;
                }
            }
            PointerInput::Leave => unreachable!("handled above"),
        }
        changed
    }

    fn clear_pointer_focus(&mut self) -> bool {
        let mut changed = false;
        if self.state.crosshair().is_some() {
            changed |= self.state.apply(Action::SetCrosshair(None));
        }
        if self.hovered_marker.take().is_some() {
            changed = true;
        }
        changed
    }

    fn invalidate_pointer_geometry(&mut self) {
        self.last_inner = None;
        self.last_marker_layout = None;
        self.last_price_scale = None;
        self.hovered_marker = None;
    }

    /// Active colour mode.
    pub fn color_mode(&self) -> ColorMode {
        self.color_mode
    }

    /// Header title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Override the header title.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self.title_override = true;
        self
    }

    /// Current chart period.
    pub fn period(&self) -> Period {
        self.series.period()
    }

    /// Current theme choice.
    pub fn theme_mode(&self) -> ThemeMode {
        self.theme_mode
    }

    /// Whether synthetic ticks are currently advancing.
    pub fn is_playing(&self) -> bool {
        self.playback.playing
    }

    /// Current playback speed.
    pub fn speed(&self) -> PlaybackSpeed {
        self.playback.speed
    }

    /// Whether a synthetic tick feed is available for playback.
    pub fn can_play(&self) -> bool {
        self.playback.feed.is_some()
    }

    /// Number of applied synthetic ticks since the last data reload.
    pub fn ticks(&self) -> u64 {
        self.playback.ticks
    }

    /// Number of forming bars rolled into closed bars since the last reload.
    pub fn rolled_bars(&self) -> u64 {
        self.playback.rolled
    }

    /// Authoritative playback state for the host bridge.
    pub fn playback_snapshot(&self) -> PlaybackSnapshot {
        PlaybackSnapshot {
            playing: self.playback.playing,
            theme: self.theme_mode,
            period: self.period(),
            speed: self.playback.speed,
        }
    }

    /// Start or pause playback. Starting requires an available tick feed.
    pub fn set_playing(&mut self, playing: bool) -> bool {
        if self.playback.playing == playing {
            return false;
        }
        if playing && self.playback.feed.is_none() {
            return false;
        }
        self.playback.playing = playing;
        true
    }

    /// Toggle play/pause while preserving the current speed and data.
    pub fn toggle_playing(&mut self) -> bool {
        self.set_playing(!self.playback.playing)
    }

    /// Select a playback speed without changing the play/pause intent.
    pub fn set_speed(&mut self, speed: PlaybackSpeed) -> bool {
        if self.playback.speed == speed {
            return false;
        }
        self.playback.speed = speed;
        true
    }

    /// Cycle 1x → 4x → 16x → 1x without changing play state.
    pub fn cycle_speed(&mut self) -> bool {
        self.set_speed(self.playback.speed.next())
    }

    /// Switch between the dark and light chart themes.
    pub fn set_theme_mode(&mut self, theme: ThemeMode) -> bool {
        if self.theme_mode == theme {
            return false;
        }
        self.theme_mode = theme;
        self.theme = theme.theme();
        true
    }

    /// Toggle dark/light without touching playback or the data feed.
    pub fn toggle_theme(&mut self) -> bool {
        self.set_theme_mode(self.theme_mode.toggled())
    }

    /// Current chart time zone used for axis labels and tooltip time text.
    pub fn time_zone(&self) -> &ChartTimeZone {
        &self.time_zone
    }

    /// Replace the chart time zone; returns true only when the value changes.
    /// The next rendered frame rebuilds its scene with the new zone.
    pub fn set_time_zone(&mut self, zone: ChartTimeZone) -> bool {
        if self.time_zone == zone {
            return false;
        }
        self.time_zone = zone;
        true
    }

    /// Rebuild the synthetic series for a new period, preserving play state,
    /// speed and theme and restarting the tick feed and viewport.
    pub fn set_period(&mut self, period: Period) -> bool {
        let Some(symbol_index) = self.symbol_index else {
            return false;
        };
        if self.period() == period {
            return false;
        }
        let Ok(series) = build_synthetic_series(symbol_index, period) else {
            return false;
        };
        self.replace_series(series);
        true
    }

    /// Cycle the nine browser periods in display order.
    pub fn cycle_period(&mut self) -> bool {
        const PERIODS: [Period; 9] = [
            Period::Min1,
            Period::Min5,
            Period::Min15,
            Period::Min30,
            Period::Hour1,
            Period::Hour4,
            Period::Day1,
            Period::Week1,
            Period::Month1,
        ];
        let current = self.period();
        let next = PERIODS
            .iter()
            .position(|period| *period == current)
            .map(|index| PERIODS[(index + 1) % PERIODS.len()])
            .unwrap_or(PERIODS[0]);
        self.set_period(next)
    }

    /// Restart the current data and viewport while retaining period, speed,
    /// theme and the play/pause intent. For a synthetic session the tick feed
    /// starts again from the last closed bar.
    pub fn reset_session(&mut self) -> bool {
        if let Some(symbol_index) = self.symbol_index {
            let Ok(series) = build_synthetic_series(symbol_index, self.period()) else {
                return false;
            };
            self.replace_series(series);
            return true;
        }
        self.reset_view()
    }

    /// Advance one synthetic tick while playing. Returns true when the series
    /// changed and the caller should redraw.
    pub fn advance_tick(&mut self) -> bool {
        if !self.playback.playing {
            return false;
        }
        let Some(feed) = self.playback.feed.as_mut() else {
            self.playback.playing = false;
            return false;
        };
        let tick = feed.next_tick();
        let outcome = match self.series.apply_tick(tick) {
            Ok(outcome) => outcome,
            Err(_) => {
                self.playback.playing = false;
                return false;
            }
        };
        if matches!(outcome, TickOutcome::Dropped(_)) {
            return false;
        }
        if matches!(outcome, TickOutcome::RolledForming) {
            self.playback.rolled = self.playback.rolled.saturating_add(1);
        }
        self.playback.ticks = self.playback.ticks.saturating_add(1);
        let _ = self.indicators.sync_all(&self.series);
        self.clear_transient_focus();
        true
    }

    /// Apply a host-driven tick (already bucket-aligned to a bar start). A real
    /// change pauses synthetic playback, re-syncs indicators and clears the
    /// crosshair and marker hover. Errors and dropped ticks leave all state
    /// untouched; host overlays, markers, speed, theme and period are preserved.
    pub fn apply_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError> {
        let outcome = self.series.apply_tick(tick)?;
        if !matches!(outcome, TickOutcome::Dropped(_)) {
            self.finish_host_update();
        }
        Ok(outcome)
    }

    /// Apply a host-driven complete bar. Same contract as [`Self::apply_tick`].
    pub fn apply_bar(
        &mut self,
        bar: Bar,
        turnover: Option<f64>,
    ) -> Result<BarOutcome, SeriesError> {
        let outcome = self.series.apply_bar(bar, turnover)?;
        if !matches!(outcome, BarOutcome::Dropped(_)) {
            self.finish_host_update();
        }
        Ok(outcome)
    }

    fn finish_host_update(&mut self) {
        let _ = self.set_playing(false);
        let _ = self.indicators.sync_all(&self.series);
        self.clear_transient_focus();
    }

    fn replace_series(&mut self, series: Series) {
        self.series = series;
        self.indicators.rebuild_all(&self.series);
        self.update_title_for_period();
        self.reset_view();
        self.install_feed();
    }

    fn install_feed(&mut self) {
        let feed = self.symbol_index.and_then(|symbol_index| {
            self.series
                .closed()
                .last()
                .copied()
                .and_then(|last| TickFeed::new(symbol_index, self.series.period(), last).ok())
        });
        self.playback.feed = feed;
        self.playback.ticks = 0;
        self.playback.rolled = 0;
        if self.playback.feed.is_none() {
            self.playback.playing = false;
        }
    }

    fn update_title_for_period(&mut self) {
        if self.title_override {
            return;
        }
        let Some(symbol_index) = self.symbol_index else {
            return;
        };
        let symbol = SYMBOLS
            .get(symbol_index)
            .map(|symbol| symbol.code)
            .unwrap_or("KLINE-DEMO");
        self.title = format!(
            "KLineGP | {symbol} {} | synthetic",
            period_label(self.period())
        );
    }

    fn reset_view(&mut self) -> bool {
        let changed = self.state.apply(Action::SetViewport(Viewport {
            right: 0.0,
            bar_width: DEFAULT_BAR_CELLS * CELL_WIDTH,
            right_padding_ratio: DEFAULT_RIGHT_PADDING_RATIO,
        }));
        let follow_changed = self.state.apply(Action::SetAutoFollow(true));
        self.clear_transient_focus();
        changed || follow_changed
    }

    fn clear_transient_focus(&mut self) {
        let _ = self.clear_crosshair();
        self.hovered_marker = None;
    }

    fn step_crosshair(&mut self, dx: isize, dy: f64) {
        let Some(plot) = self.last_plot else {
            return;
        };
        let len = self.series.len();
        if len == 0 || !plot.is_valid() {
            return;
        }
        let range = visible_range(&self.state.viewport(), plot, len);
        if range.is_empty() {
            return;
        }
        let base = self.state.crosshair().unwrap_or(CrosshairState {
            index: range.end - 1,
            y: plot.y + plot.height * 0.5,
        });
        let mut index = base.index.clamp(range.start, range.end - 1);
        if dx != 0 {
            index = index
                .saturating_add_signed(dx)
                .clamp(range.start, range.end - 1);
        }
        let mut y = base.y.clamp(plot.top(), plot.bottom());
        if dy != 0.0 {
            y = (y + dy).clamp(plot.top(), plot.bottom());
        }
        self.hovered_marker = None;
        let _ = self
            .state
            .apply(Action::SetCrosshair(Some(CrosshairState { index, y })));
    }

    /// Rasterizer stats from the last frame.
    pub fn last_stats(&self) -> Option<RenderStats> {
        self.last_stats
    }

    /// Number of scene primitives built for the last frame.
    pub fn last_scene_prims(&self) -> usize {
        self.last_scene_prims
    }

    /// Scene build duration in microseconds for the last frame.
    pub fn last_scene_build_us(&self) -> f64 {
        self.last_scene_build_us
    }

    /// Rasterization duration in microseconds for the last frame.
    pub fn last_render_us(&self) -> f64 {
        self.last_render_us
    }

    /// Apply one semantic input. Returns `true` when the caller should quit.
    pub fn handle_input(&mut self, input: Input) -> bool {
        match input {
            Input::Quit => return true,
            Input::Reset => {
                let _ = self.reset_session();
            }
            Input::Follow => {
                let _ = self.state.apply(Action::SetAutoFollow(true));
            }
            Input::CursorLeft | Input::CursorRight | Input::CursorUp | Input::CursorDown => {
                let dx = match input {
                    Input::CursorLeft => -1,
                    Input::CursorRight => 1,
                    _ => 0,
                };
                let dy = match input {
                    Input::CursorUp => -CELL_HEIGHT,
                    Input::CursorDown => CELL_HEIGHT,
                    _ => 0.0,
                };
                self.step_crosshair(dx, dy);
            }
            Input::ClearCursor => {
                let _ = self.clear_crosshair();
            }
            Input::TogglePlayback => {
                let _ = self.toggle_playing();
            }
            Input::CycleSpeed => {
                let _ = self.cycle_speed();
            }
            Input::ToggleTheme => {
                let _ = self.toggle_theme();
            }
            Input::CyclePeriod => {
                let _ = self.cycle_period();
            }
            Input::PanLeft | Input::PanRight | Input::ZoomIn | Input::ZoomOut => {
                let Some(plot) = self.last_plot else {
                    return false;
                };
                let current = self.state.viewport();
                let length = self.series.len();
                let next = match input {
                    Input::PanLeft | Input::PanRight => {
                        let visible = plot.width / current.bar_width.max(1e-9);
                        let step = (visible * 0.12).ceil().max(1.0);
                        let delta = if matches!(input, Input::PanLeft) {
                            -step
                        } else {
                            step
                        };
                        let mut viewport = current;
                        viewport.right += delta;
                        clamp_viewport(viewport, length, plot.width)
                    }
                    Input::ZoomIn | Input::ZoomOut => {
                        // Terminal zoom steps by whole cells so candle bodies stay
                        // aligned to the character grid at every zoom level.
                        let cells = (current.bar_width / CELL_WIDTH).round().max(1.0);
                        let max_cells = (MAX_BAR_WIDTH / CELL_WIDTH).floor().max(1.0);
                        let next_cells = if matches!(input, Input::ZoomIn) {
                            (cells + 1.0).min(max_cells)
                        } else {
                            (cells - 1.0).max(MIN_BAR_CELLS)
                        };
                        if (next_cells - cells).abs() < f64::EPSILON {
                            current
                        } else {
                            let factor = next_cells / cells;
                            let anchor = plot.x + plot.width * 0.5;
                            clamp_viewport(
                                zoom_at(&current, anchor, factor, plot),
                                length,
                                plot.width,
                            )
                        }
                    }
                    _ => current,
                };
                let viewport_changed = self.state.apply(Action::SetViewport(next));
                let follow_changed = self.state.apply(Action::SetAutoFollow(false));
                let _ = viewport_changed || follow_changed;
                self.clear_transient_focus();
            }
        }
        false
    }

    /// Render the full terminal frame into `buffer`. Returns rasterizer stats.
    pub fn render(&mut self, area: Rect, buffer: &mut Buffer) -> RenderStats {
        if area.width == 0 || area.height == 0 {
            self.invalidate_pointer_geometry();
            return RenderStats::default();
        }
        fill_buffer(
            buffer,
            area,
            self.theme.axis_text,
            self.theme.bg,
            self.color_mode,
        );

        if area.height <= TITLE_ROW + FOOTER_ROW || area.width < 30 || area.height < 12 {
            self.invalidate_pointer_geometry();
            if area.height > 1 {
                let style = self.text_style(self.theme.tooltip_text);
                buffer.set_stringn(
                    area.x + 1,
                    area.y + 1,
                    "terminal too small (need at least 30x12)",
                    usize::from(area.width.saturating_sub(2)),
                    style,
                );
            }
            return RenderStats::default();
        }

        let inner = Rect::new(
            area.x,
            area.y + TITLE_ROW,
            area.width,
            area.height - TITLE_ROW - FOOTER_ROW,
        );
        let logical = SceneRect::new(
            0.0,
            0.0,
            f64::from(inner.width) * CELL_WIDTH,
            f64::from(inner.height) * CELL_HEIGHT,
        );
        let solved = solve_layout(&self.layout, logical);
        let Some(main) = solved.panes.first() else {
            self.invalidate_pointer_geometry();
            return RenderStats::default();
        };
        if !main.plot.is_valid() {
            self.invalidate_pointer_geometry();
            return RenderStats::default();
        }
        let plot = main.plot;
        self.last_plot = Some(plot);

        let mut viewport = self.state.viewport();
        if self.state.auto_follow() {
            viewport.right = auto_follow_right(
                self.series.len(),
                viewport.bar_width,
                plot.width,
                viewport.right_padding_ratio,
            );
        }
        let viewport = align_to_cell_centres(viewport, self.series.len(), plot);
        if viewport != self.state.viewport() {
            let _ = self.state.apply(Action::SetViewport(viewport));
        }
        let viewport = self.state.viewport();

        let axis_scales = compute_axis_scales(
            &self.series,
            &viewport,
            &self.layout,
            &solved,
            &self.indicators,
            Some(PriceScaleMode::Linear),
        );
        let price_scale = axis_scales
            .first()
            .and_then(|pane| pane.primary())
            .map(|axis| axis.scale);
        let marker_layout = Some(layout_marker_frame_panes(
            &self.series,
            &viewport,
            &solved,
            &axis_scales,
            &self.markers,
            None,
            None,
        ));
        if let Some(layout) = &marker_layout {
            let hover_is_visible = self.hovered_marker.is_some_and(|id| {
                layout.bubbles.iter().any(|bubble| bubble.id == id)
                    && self
                        .markers
                        .iter()
                        .any(|marker| marker.id == id && marker.detail.is_some())
            });
            if !hover_is_visible {
                self.hovered_marker = None;
            }
        }
        let tick_formatters = AxisTickFormatters::new();
        let tooltip_formatter = TooltipFormatter::new();
        let load_status = LoadStatus::Idle;
        let metrics = SceneMetrics {
            min_price_label_spacing: 2.0 * CELL_HEIGHT,
            min_time_label_spacing: 12.0 * CELL_WIDTH,
            axis_label_font_size: CELL_HEIGHT,
        };
        let build_started = Instant::now();
        let built = compose_chart_scene(&ChartSceneInput {
            series: &self.series,
            viewport: &viewport,
            theme: &self.theme,
            chart_style: ChartStyle::CandleSolid,
            chart_layout: &self.layout,
            solved: &solved,
            axis_scales: &axis_scales,
            indicators: &self.indicators,
            overlays: self.state.overlays(),
            selected_overlay: self.state.selected_overlay(),
            selected_overlays: self.state.selected_overlays(),
            marquee: None,
            crosshair: self.state.crosshair(),
            dialog: None,
            load_status: &load_status,
            display_options: &self.display,
            time_zone: &self.time_zone,
            locale: Locale::EnUs,
            tick_formatters: &tick_formatters,
            tooltip_formatter: &tooltip_formatter,
            show_last_price_line: true,
            price_axis_style: PriceAxisStyle::standard(),
            markers: self.markers.as_slice(),
            hovered_marker: self.hovered_marker,
            active_marker: None,
            marker_cards_allowed: false,
            metrics,
        });
        let scene_build_us = build_started.elapsed().as_secs_f64() * 1_000_000.0;
        let scene = terminal_scene(built.scene);
        let scene_prims = scene.prims.len();

        let render_started = Instant::now();
        let options = RenderOptions::new(
            CELL_WIDTH,
            CELL_HEIGHT,
            self.color_mode,
            self.theme.bg,
            self.theme.axis_text,
        );
        let stats = render_scene(&scene, inner, buffer, &options);
        let render_us = render_started.elapsed().as_secs_f64() * 1_000_000.0;
        self.last_scene_prims = scene_prims;
        self.last_scene_build_us = scene_build_us;
        self.last_render_us = render_us;
        self.last_stats = Some(stats);
        self.last_inner = Some(inner);
        self.last_marker_layout = marker_layout;
        self.last_price_scale = price_scale;

        self.draw_chrome(area, buffer, plot);
        stats
    }

    fn draw_chrome(&self, area: Rect, buffer: &mut Buffer, plot: SceneRect) {
        let width = usize::from(area.width);
        let title_style = self.text_style(self.theme.tooltip_text);
        let hint_style = self.text_style(self.theme.axis_text);
        let last = self.series.last();
        let left = self.title.as_str();
        let status = match last {
            Some(bar) => {
                let viewport = self.state.viewport();
                let range = visible_range(&viewport, plot, self.series.len());
                format!(
                    "{} {} {} | last {} | bars {}..{}/{}",
                    if self.playback.playing {
                        "PLAY"
                    } else {
                        "PAUSE"
                    },
                    self.playback.speed.id(),
                    self.theme_mode.id(),
                    format_price_with_options(bar.close, &self.display),
                    range.start,
                    range.end,
                    self.series.len()
                )
            }
            None => format!(
                "{} {} {} | empty series",
                if self.playback.playing {
                    "PLAY"
                } else {
                    "PAUSE"
                },
                self.playback.speed.id(),
                self.theme_mode.id()
            ),
        };
        let left_width = UnicodeWidthStr::width(left);
        let status_width = UnicodeWidthStr::width(status.as_str());
        buffer.set_stringn(area.x, area.y, left, width, title_style);
        if left_width + status_width + 2 <= width {
            let x = area.x + (width - status_width) as u16;
            buffer.set_stringn(x, area.y, status.as_str(), status_width, hint_style);
        }

        let hint = "space play | s speed | p period | t theme | f follow | r reset | h/l pan | +/- zoom | q quit";
        buffer.set_stringn(
            area.x,
            area.bottom().saturating_sub(1),
            hint,
            width,
            hint_style,
        );
    }

    fn text_style(&self, foreground: klinegp_core::Color) -> Style {
        Style::default()
            .fg(self.ratatui(foreground, self.theme.bg))
            .bg(quantize_color(self.theme.bg, self.color_mode))
    }

    fn ratatui(&self, foreground: klinegp_core::Color, background: klinegp_core::Color) -> Color {
        quantize_color(composite(foreground, background), self.color_mode)
    }
}

/// Terminal adaptation of a shared scene: drop GPUI-only clickable legend
/// action labels that have no pointer target in the terminal.
pub fn terminal_scene(mut scene: Scene) -> Scene {
    let params_label = Locale::EnUs.params_label();
    scene.prims.retain(
        |prim| !matches!(&prim.prim, Prim::Text { text, .. } if text.as_str() == params_label),
    );
    scene
}

/// Clamp the viewport and snap `right` so every bar centre lands at the centre
/// of a terminal cell. With an integer number of cells per bar, this keeps the
/// candle body and its Braille wick in the same column, so no glyph of one bar
/// is drawn over the body colour of its neighbour.
fn align_to_cell_centres(mut viewport: Viewport, series_len: usize, plot: SceneRect) -> Viewport {
    if series_len == 0 || !plot.is_valid() {
        return clamp_viewport(viewport, series_len, plot.width);
    }
    let cells = (viewport.bar_width / CELL_WIDTH).round().max(1.0);
    viewport.bar_width = cells * CELL_WIDTH;
    let mut viewport = clamp_viewport(viewport, series_len, plot.width);
    let cells = (viewport.bar_width / CELL_WIDTH).round().max(1.0);
    let padding = viewport.right_padding_ratio;
    let low = clamp_viewport(
        Viewport {
            right: 0.0,
            bar_width: viewport.bar_width,
            right_padding_ratio: padding,
        },
        series_len,
        plot.width,
    )
    .right;
    let high = auto_follow_right(series_len, viewport.bar_width, plot.width, padding);
    // We want the fractional part of x_i / cell_width to be 0.5:
    //   x_i = plot.right() - (right - i) * bar_width, bar_width = cells * cell_width
    // so `right * cells` must be congruent to `plot.right()/cell_width - 0.5`.
    let target = (plot.right() / CELL_WIDTH - 0.5).rem_euclid(1.0);
    let k_min = (low * cells - target).ceil();
    let k_max = (high * cells - target).floor();
    if k_min <= k_max {
        let k = (viewport.right * cells - target)
            .round()
            .clamp(k_min, k_max);
        viewport.right = (k + target) / cells;
    }
    viewport
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::to_plain_text;

    fn render_text(app: &mut TuiApp, width: u16, height: u16) -> (String, RenderStats) {
        let area = Rect::new(0, 0, width, height);
        let mut buffer = Buffer::empty(area);
        let stats = app.render(area, &mut buffer);
        (to_plain_text(&buffer, area), stats)
    }

    #[test]
    fn synthetic_chart_produces_cells_and_labels() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let (text, stats) = render_text(&mut app, 110, 34);
        assert!(stats.quads > 0, "expected candle/background quads");
        assert!(stats.lines > 0, "expected grid/candle/indicator lines");
        assert!(stats.texts > 0, "expected axis/legend text");
        assert!(stats.braille_dots > 0, "expected braille geometry");
        assert!(text.contains("KLINE-DEMO"), "header missing: {text}");
        assert!(text.contains("MA(20)"), "MA(20) legend missing: {text}");
        assert!(
            !text.contains("Params"),
            "terminal legend kept GPUI action: {text}"
        );
        assert!(text.contains("VOL"), "VOL legend missing: {text}");
        assert_eq!(text.lines().count(), 34);
    }

    #[test]
    fn render_is_deterministic_while_following() {
        let mut first = TuiApp::synthetic(1, Period::Hour1, ColorMode::TrueColor).unwrap();
        let mut second = TuiApp::synthetic(1, Period::Hour1, ColorMode::TrueColor).unwrap();
        let (a, _) = render_text(&mut first, 100, 30);
        let (b, _) = render_text(&mut second, 100, 30);
        let (a2, _) = render_text(&mut first, 100, 30);
        assert_eq!(a, b);
        assert_eq!(a, a2);
    }

    #[test]
    fn pan_zoom_follow_and_reset_change_viewport() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 100, 30);
        let initial = app.viewport();
        assert!(app.auto_follow());
        assert!(!app.handle_input(Input::PanLeft));
        let _ = render_text(&mut app, 100, 30);
        let panned = app.viewport();
        assert!(!app.auto_follow());
        assert!(panned.right < initial.right);
        assert!(!app.handle_input(Input::ZoomIn));
        let _ = render_text(&mut app, 100, 30);
        let zoomed = app.viewport();
        assert!(zoomed.bar_width > panned.bar_width);
        assert!(!app.handle_input(Input::Reset));
        let _ = render_text(&mut app, 100, 30);
        assert!(app.auto_follow());
        assert!(
            (app.viewport().bar_width - DEFAULT_BAR_CELLS * CELL_WIDTH).abs() < 1e-9,
            "reset must restore the default bar pitch"
        );
        assert!(!app.handle_input(Input::PanRight));
        let _ = render_text(&mut app, 100, 30);
        assert!(!app.auto_follow());
        assert!(!app.handle_input(Input::Follow));
        let _ = render_text(&mut app, 100, 30);
        assert!(app.auto_follow());
        assert!(app.handle_input(Input::Quit));
    }

    #[test]
    fn small_areas_do_not_panic() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::Ansi16).unwrap();
        for (width, height) in [(1, 1), (20, 5), (29, 11), (30, 12), (80, 24)] {
            let area = Rect::new(0, 0, width, height);
            let mut buffer = Buffer::empty(area);
            let _ = app.render(area, &mut buffer);
        }
    }

    #[test]
    fn playback_ticks_advance_forming_and_roll_bars() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        assert!(app.can_play());
        assert_eq!(
            app.playback_snapshot(),
            PlaybackSnapshot {
                playing: false,
                theme: ThemeMode::Dark,
                period: Period::Hour1,
                speed: PlaybackSpeed::One,
            }
        );
        assert!(!app.advance_tick(), "paused playback must not advance");
        assert!(app.set_playing(true));
        assert!(!app.set_playing(true));
        let closed = app.series().len_closed();
        let total = app.series().len();
        assert!(app.advance_tick());
        assert_eq!(app.ticks(), 1);
        assert_eq!(app.series().len_closed(), closed);
        assert_eq!(app.series().len(), total + 1);
        for _ in 1..16 {
            assert!(app.advance_tick());
        }
        assert_eq!(app.ticks(), 16);
        assert_eq!(app.series().len_closed(), closed);
        assert_eq!(app.series().len(), total + 1);
        assert!(app.advance_tick());
        assert_eq!(app.ticks(), 17);
        assert_eq!(app.series().len_closed(), closed + 1);
        assert_eq!(app.series().len(), total + 2);
        assert_eq!(app.rolled_bars(), 1);
    }

    #[test]
    fn pause_stops_ticks_and_speed_affects_cadence_metadata() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        assert!(app.set_speed(PlaybackSpeed::Four));
        assert!(!app.set_speed(PlaybackSpeed::Four));
        assert!(app.cycle_speed());
        assert_eq!(app.speed(), PlaybackSpeed::Sixteen);
        assert!(app.cycle_speed());
        assert_eq!(app.speed(), PlaybackSpeed::One);
        assert_eq!(PlaybackSpeed::One.interval_ms(), 500);
        assert_eq!(PlaybackSpeed::Four.interval_ms(), 125);
        assert_eq!(PlaybackSpeed::Sixteen.interval_ms(), 31);
        assert!(app.set_playing(true));
        assert!(app.advance_tick());
        let total = app.series().len();
        let ticks = app.ticks();
        assert!(app.set_playing(false));
        assert!(!app.advance_tick());
        assert_eq!(app.series().len(), total);
        assert_eq!(app.ticks(), ticks);
        assert_eq!(app.speed(), PlaybackSpeed::One);
        assert!(app.toggle_playing());
        assert!(app.is_playing());
    }

    #[test]
    fn period_change_preserves_play_state_speed_and_theme() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        assert!(app.set_playing(true));
        assert!(app.set_speed(PlaybackSpeed::Sixteen));
        assert!(app.toggle_theme());
        assert!(app.advance_tick());
        let _ = render_text(&mut app, 100, 30);
        let _ = app.handle_input(Input::PanLeft);
        assert!(!app.auto_follow());

        assert!(app.set_period(Period::Min5));
        assert!(!app.set_period(Period::Min5));
        assert_eq!(
            app.playback_snapshot(),
            PlaybackSnapshot {
                playing: true,
                theme: ThemeMode::Light,
                period: Period::Min5,
                speed: PlaybackSpeed::Sixteen,
            }
        );
        assert_eq!(app.series().period(), Period::Min5);
        assert_eq!(app.series().len_closed(), 12_000);
        assert_eq!(app.ticks(), 0);
        assert!(app.auto_follow());
        assert!(app.title().contains("KLINE-DEMO 5m"), "{}", app.title());
        assert!(app.advance_tick());
        assert!(app.cycle_period());
        assert_eq!(app.period(), Period::Min15);
    }

    #[test]
    fn reset_restarts_data_but_keeps_period_speed_theme_and_play_state() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        assert!(app.set_playing(true));
        assert!(app.set_speed(PlaybackSpeed::Four));
        assert!(app.toggle_theme());
        assert!(app.set_period(Period::Min30));
        for _ in 0..3 {
            assert!(app.advance_tick());
        }
        let _ = render_text(&mut app, 100, 30);
        let _ = app.handle_input(Input::PanLeft);
        assert!(!app.auto_follow());

        assert!(!app.handle_input(Input::Reset));
        assert_eq!(
            app.playback_snapshot(),
            PlaybackSnapshot {
                playing: true,
                theme: ThemeMode::Light,
                period: Period::Min30,
                speed: PlaybackSpeed::Four,
            }
        );
        assert_eq!(app.ticks(), 0);
        assert_eq!(app.rolled_bars(), 0);
        assert_eq!(app.series().len_closed(), 4_000);
        assert!(app.auto_follow());
        assert!(app.advance_tick());
    }

    #[test]
    fn paused_reset_stays_paused_and_theme_changes_rendered_background() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        assert!(app.set_speed(PlaybackSpeed::Four));
        assert!(app.toggle_theme());
        assert!(!app.is_playing());
        let _ = app.handle_input(Input::Reset);
        assert!(!app.is_playing());
        assert_eq!(app.speed(), PlaybackSpeed::Four);
        assert_eq!(app.theme_mode(), ThemeMode::Light);

        let area = Rect::new(0, 0, 80, 24);
        let mut buffer = Buffer::empty(area);
        let _ = app.render(area, &mut buffer);
        assert_eq!(buffer[(0, 0)].bg, Color::Rgb(255, 255, 255));
        assert!(app.toggle_theme());
        assert_eq!(app.theme_mode(), ThemeMode::Dark);
        let mut buffer = Buffer::empty(area);
        let _ = app.render(area, &mut buffer);
        assert_eq!(buffer[(0, 0)].bg, Color::Rgb(0x0D, 0x11, 0x17));
    }

    #[test]
    fn playback_ids_and_intervals_are_stable() {
        for speed in PlaybackSpeed::ALL {
            assert_eq!(PlaybackSpeed::parse(speed.id()), Some(speed));
        }
        assert_eq!(PlaybackSpeed::parse("2x"), None);
        assert_eq!(ThemeMode::parse("dark"), Some(ThemeMode::Dark));
        assert_eq!(ThemeMode::parse("light"), Some(ThemeMode::Light));
        assert_eq!(ThemeMode::parse("neon"), None);
        assert_eq!(ThemeMode::Dark.id(), "dark");
        assert_eq!(ThemeMode::Light.id(), "light");
    }

    #[test]
    fn external_series_has_no_synthetic_playback() {
        let series = build_synthetic_series(0, Period::Min1).unwrap();
        let mut app = TuiApp::new(series, "CSV", ColorMode::TrueColor);
        assert!(!app.can_play());
        assert!(!app.set_playing(true));
        assert!(!app.is_playing());
        assert!(!app.advance_tick());
        assert!(!app.cycle_period());
    }

    fn assert_aligned_frame(app: &mut TuiApp, width: u16, height: u16, expected_cells: u32) {
        use klinegp_core::{index_to_x, visible_range};

        let area = Rect::new(0, 0, width, height);
        let mut buffer = Buffer::empty(area);
        let _ = app.render(area, &mut buffer);
        let plot = app.last_plot.expect("rendered frame records the plot");
        let viewport = app.viewport();
        let cells = viewport.bar_width / CELL_WIDTH;
        assert!(
            (cells - cells.round()).abs() < 1e-9,
            "bar width must be a whole number of cells: {}",
            viewport.bar_width
        );
        assert_eq!(cells.round() as u32, expected_cells);
        for index in visible_range(&viewport, plot, app.series.len()) {
            let x = index_to_x(&viewport, index as f64, plot);
            let frac = (x / CELL_WIDTH).rem_euclid(1.0);
            assert!(
                (frac - 0.5).abs() < 1e-6,
                "bar {index} centre x={x} is not at a cell centre"
            );
        }
        let up = Color::Rgb(app.theme.up.r, app.theme.up.g, app.theme.up.b);
        let down = Color::Rgb(app.theme.down.r, app.theme.down.g, app.theme.down.b);
        let mut candle_columns = std::collections::BTreeSet::new();
        for y in 0..area.height {
            for x in 0..area.width {
                let cell = &buffer[(x, y)];
                assert!(
                    !(cell.bg == up && cell.fg == down),
                    "down wick glyph on an up candle at ({x}, {y})"
                );
                assert!(
                    !(cell.bg == down && cell.fg == up),
                    "up wick glyph on a down candle at ({x}, {y})"
                );
                if cell.bg == up || cell.bg == down {
                    candle_columns.insert(x);
                }
            }
        }
        // Every candle body must be separated from its neighbour by at least
        // one untouched column; a run longer than the quantized body width means
        // adjacent bars have merged visually.
        let body_cells = ((0.7 * f64::from(expected_cells)).round() as usize).max(1);
        let columns: Vec<u16> = candle_columns.into_iter().collect();
        let mut run = 1usize;
        for pair in columns.windows(2) {
            if pair[1] == pair[0] + 1 {
                run += 1;
                assert!(
                    run <= body_cells,
                    "candle columns merged into a {run}-cell run at column {}",
                    pair[1]
                );
            } else {
                run = 1;
            }
        }
    }

    #[test]
    fn candles_align_to_cell_centres_without_cross_colour_wicks() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        assert_aligned_frame(&mut app, 110, 34, 2);
        assert!(!app.handle_input(Input::PanLeft));
        assert_aligned_frame(&mut app, 110, 34, 2);
        assert!(!app.handle_input(Input::ZoomIn));
        assert_aligned_frame(&mut app, 110, 34, 3);
        assert!(!app.handle_input(Input::ZoomOut));
        assert_aligned_frame(&mut app, 110, 34, 2);
        assert!(!app.handle_input(Input::ZoomOut));
        assert_aligned_frame(&mut app, 110, 34, 2);
    }

    #[test]
    fn ansi_snapshot_contains_escape_sequences() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::Ansi256).unwrap();
        let area = Rect::new(0, 0, 80, 24);
        let mut buffer = Buffer::empty(area);
        let _ = app.render(area, &mut buffer);
        let ansi = crate::to_ansi(&buffer, area);
        assert!(ansi.contains("\x1b["));
        assert!(ansi.contains("KLINE-DEMO"));
    }

    use klinegp_core::{
        Bar, BarOutcome, ChartMarker, DataPoint, MARKER_ANCHOR_GAP, MARKER_DOT_DIAMETER,
        MARKER_FLAG_HEIGHT, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide,
        MarkerStyle, Overlay, OverlayColor, OverlayId, OverlayKind, Point, Tick, index_to_x,
        y_to_price,
    };

    fn horizontal_overlay(id: u32, time_ms: f64, price: f64) -> Overlay {
        Overlay::new(
            OverlayId(id),
            OverlayKind::HorizontalLine,
            [DataPoint { time_ms, price }],
        )
        .expect("valid horizontal overlay")
    }

    fn cpi_marker(id: u64, time_ms: f64) -> ChartMarker {
        ChartMarker {
            id: MarkerId(id),
            pane: PaneId(0),
            anchor: MarkerAnchor::Bar {
                time_ms,
                side: MarkerSide::Above,
            },
            label: "CPI".to_owned(),
            style: MarkerStyle {
                color: OverlayColor::Palette(0),
                shape: MarkerShape::Bubble,
            },
            detail: Some(MarkerDetail {
                title: None,
                summary: None,
                lines: vec!["Consumer Price Index".to_owned()],
            }),
        }
    }

    fn pane_marker(
        id: u64,
        pane: PaneId,
        anchor: MarkerAnchor,
        label: &str,
        shape: MarkerShape,
    ) -> ChartMarker {
        ChartMarker {
            id: MarkerId(id),
            pane,
            anchor,
            label: label.to_owned(),
            style: MarkerStyle {
                color: OverlayColor::Palette(0),
                shape,
            },
            detail: Some(MarkerDetail {
                title: None,
                summary: None,
                lines: vec![format!("{label} detail")],
            }),
        }
    }

    #[test]
    fn read_only_overlays_and_markers_are_composed() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let (baseline_text, _) = render_text(&mut app, 120, 36);
        let baseline_prims = app.last_scene_prims();
        assert!(!baseline_text.contains("CPI"));

        let plot = app.last_plot.expect("rendered frame records the plot");
        let range = visible_range(&app.viewport(), plot, app.series().len());
        let last_visible = app
            .series()
            .get(range.end.saturating_sub(1))
            .expect("a visible bar");
        let time_ms = last_visible.ts as f64;

        app.replace_overlays(vec![horizontal_overlay(1, time_ms, last_visible.close)])
            .expect("valid overlay list");
        assert_eq!(app.overlays().len(), 1);
        app.replace_markers(vec![cpi_marker(7, time_ms)])
            .expect("valid marker list");
        assert_eq!(app.markers().len(), 1);

        let (text, _) = render_text(&mut app, 120, 36);
        assert!(text.contains("CPI"), "marker label missing: {text}");
        assert!(
            app.last_scene_prims() > baseline_prims,
            "host overlay/marker added no scene primitives"
        );
    }

    #[test]
    fn replace_markers_rejects_invalid_list_without_mutation() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 100, 30);
        let bar = app.series().last().expect("synthetic bar");
        let valid = cpi_marker(1, bar.ts as f64);
        app.replace_markers(vec![valid.clone()]).unwrap();
        app.hovered_marker = Some(MarkerId(1));
        let prims = app.last_scene_prims();

        assert!(
            app.replace_markers(vec![valid.clone(), valid.clone()])
                .is_err()
        );
        assert_eq!(app.markers(), &[valid]);
        assert_eq!(app.hovered_marker(), Some(MarkerId(1)));
        assert_eq!(app.last_scene_prims(), prims);
    }

    #[test]
    fn replace_markers_drops_stale_hover() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let bar = app.series().last().expect("synthetic bar");
        app.replace_markers(vec![cpi_marker(1, bar.ts as f64)])
            .unwrap();
        app.hovered_marker = Some(MarkerId(1));
        assert_eq!(app.hovered_marker(), Some(MarkerId(1)));

        app.replace_markers(vec![cpi_marker(2, bar.ts as f64)])
            .unwrap();
        assert_eq!(app.hovered_marker(), None);
    }

    #[test]
    fn markers_on_secondary_pane_render_and_can_be_hovered() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 120, 36);
        let inner = app.last_inner.expect("rendered inner area");
        let main_plot = app.last_plot.expect("rendered main plot");
        let (pane_plot, pane_scale) = pane_plot_and_scale(&app, PaneId(1));
        let range = visible_range(&app.viewport(), main_plot, app.series().len());
        let bar = app.series().get(range.end - 1).expect("visible bar");
        let row = inner.y + ((pane_plot.y + pane_plot.height * 0.5) / CELL_HEIGHT).floor() as u16;
        let anchor_y = (f64::from(row - inner.y) + 0.5) * CELL_HEIGHT;
        let anchor_price = y_to_price(&pane_scale, anchor_y, pane_plot);
        assert!(anchor_price.is_finite(), "pane anchor price must be finite");
        app.replace_markers(vec![pane_marker(
            41,
            PaneId(1),
            MarkerAnchor::Point {
                time_ms: bar.ts as f64,
                price: anchor_price,
                side: MarkerSide::Above,
            },
            "SECMARK",
            MarkerShape::Bubble,
        )])
        .expect("valid secondary pane marker");

        let (text, _) = render_text(&mut app, 120, 36);
        assert!(
            text.contains("SECMARK"),
            "secondary pane marker label missing: {text}"
        );
        let layout = app
            .last_marker_layout
            .clone()
            .expect("marker layout cached");
        let bubble = layout
            .bubbles
            .iter()
            .find(|bubble| bubble.id == MarkerId(41))
            .expect("secondary pane bubble placed");
        assert_eq!(bubble.pane, PaneId(1));
        assert_eq!(bubble.shape, MarkerShape::Bubble);
        assert!(bubble.bubble_rect.bottom() <= pane_plot.bottom() + 1e-6);

        let (column, hit_row) = cell_inside_rect(&app, bubble.bubble_rect);
        assert!(app.handle_pointer(PointerInput::Move {
            column,
            row: hit_row
        }));
        assert_eq!(app.hovered_marker(), Some(MarkerId(41)));
        let _ = render_text(&mut app, 120, 36);
        assert_eq!(
            app.hovered_marker(),
            Some(MarkerId(41)),
            "hover on a secondary pane must survive a re-render"
        );

        assert!(app.handle_pointer(PointerInput::Move {
            column: inner.x + 1,
            row: inner.y + 1,
        }));
        assert_eq!(app.hovered_marker(), None);
        assert!(app.handle_pointer(PointerInput::Leave));
        assert_eq!(app.hovered_marker(), None);
    }

    #[test]
    fn dot_and_flag_markers_use_multi_pane_final_layout() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 120, 36);
        let inner = app.last_inner.expect("rendered inner area");
        let main_plot = app.last_plot.expect("rendered main plot");
        let (pane_plot, pane_scale) = pane_plot_and_scale(&app, PaneId(1));
        let range = visible_range(&app.viewport(), main_plot, app.series().len());
        let flag_bar = app.series().get(range.end - 1).expect("visible flag bar");
        let dot_bar = app.series().get(range.end - 8).expect("visible dot bar");
        let row = inner.y + ((pane_plot.y + pane_plot.height * 0.5) / CELL_HEIGHT).floor() as u16;
        let anchor_y = (f64::from(row - inner.y) + 0.5) * CELL_HEIGHT;
        let price = y_to_price(&pane_scale, anchor_y, pane_plot);
        assert!(price.is_finite(), "pane anchor price must be finite");
        app.replace_markers(vec![
            pane_marker(
                51,
                PaneId(1),
                MarkerAnchor::Point {
                    time_ms: flag_bar.ts as f64,
                    price,
                    side: MarkerSide::Above,
                },
                "F",
                MarkerShape::Flag,
            ),
            pane_marker(
                52,
                PaneId(1),
                MarkerAnchor::Point {
                    time_ms: dot_bar.ts as f64,
                    price,
                    side: MarkerSide::Above,
                },
                "D",
                MarkerShape::Dot,
            ),
        ])
        .expect("valid pane markers");
        let _ = render_text(&mut app, 120, 36);

        let layout = app
            .last_marker_layout
            .clone()
            .expect("marker layout cached");
        let flag = layout
            .bubbles
            .iter()
            .find(|bubble| bubble.id == MarkerId(51))
            .expect("flag placed on secondary pane");
        let dot = layout
            .bubbles
            .iter()
            .find(|bubble| bubble.id == MarkerId(52))
            .expect("dot placed on secondary pane");
        assert_eq!(flag.pane, PaneId(1));
        assert_eq!(flag.shape, MarkerShape::Flag);
        assert_eq!(dot.pane, PaneId(1));
        assert_eq!(dot.shape, MarkerShape::Dot);

        assert!(
            flag.anchor.y > flag.bubble_rect.bottom(),
            "flag anchor must lie outside its final layout rect"
        );
        let anchor_column = inner.x + (flag.anchor.x / CELL_WIDTH).floor() as u16;
        let anchor_row = inner.y + (flag.anchor.y / CELL_HEIGHT).floor() as u16;
        let (flag_column, flag_row) = cell_inside_rect(&app, flag.bubble_rect);
        assert_ne!(
            (flag_column, flag_row),
            (anchor_column, anchor_row),
            "flag hit cell must come from the final layout, not the raw anchor"
        );
        let _ = app.handle_pointer(PointerInput::Move {
            column: anchor_column,
            row: anchor_row,
        });
        assert_eq!(
            app.hovered_marker(),
            None,
            "raw flag anchor cell must not hit"
        );
        assert!(app.handle_pointer(PointerInput::Move {
            column: flag_column,
            row: flag_row,
        }));
        assert_eq!(app.hovered_marker(), Some(MarkerId(51)));

        let (dot_column, dot_row) = cell_inside_rect(&app, dot.bubble_rect);
        assert!(app.handle_pointer(PointerInput::Move {
            column: dot_column,
            row: dot_row,
        }));
        assert_eq!(app.hovered_marker(), Some(MarkerId(52)));

        let outside_point = cell_center(&app, dot_column + 1, dot_row);
        assert!(
            outside_point.x > dot.bubble_rect.right(),
            "neighbouring cell must lie outside the dot's final bbox"
        );
        let _ = app.handle_pointer(PointerInput::Move {
            column: dot_column + 1,
            row: dot_row,
        });
        assert_eq!(app.hovered_marker(), None);
    }

    #[test]
    fn dot_marker_straddling_cell_boundary_is_hoverable() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 120, 36);
        let inner = app.last_inner.expect("rendered inner area");
        let main_plot = app.last_plot.expect("rendered main plot");
        let (pane_plot, pane_scale) = pane_plot_and_scale(&app, PaneId(1));
        let range = visible_range(&app.viewport(), main_plot, app.series().len());
        let bar = app.series().get(range.end - 1).expect("visible bar");
        // Anchor exactly on a cell row boundary: the 8px Dot rect straddles two
        // rows while both rows' cell centres stay 4px outside the rect.
        let row = inner.y + ((pane_plot.y + pane_plot.height * 0.5) / CELL_HEIGHT).floor() as u16;
        let boundary_y = f64::from(row - inner.y) * CELL_HEIGHT;
        let price = y_to_price(&pane_scale, boundary_y, pane_plot);
        assert!(price.is_finite(), "pane anchor price must be finite");
        app.replace_markers(vec![pane_marker(
            71,
            PaneId(1),
            MarkerAnchor::Point {
                time_ms: bar.ts as f64,
                price,
                side: MarkerSide::Above,
            },
            "DOTX",
            MarkerShape::Dot,
        )])
        .expect("valid straddling dot marker");
        let _ = render_text(&mut app, 120, 36);

        let layout = app
            .last_marker_layout
            .clone()
            .expect("marker layout cached");
        let dot = layout
            .bubbles
            .iter()
            .find(|bubble| bubble.id == MarkerId(71))
            .expect("straddling dot placed");
        assert_eq!(dot.shape, MarkerShape::Dot);
        assert_eq!(dot.pane, PaneId(1));
        assert_eq!(dot.anchor.y, boundary_y);
        assert!(
            dot.bubble_rect.top() < boundary_y && dot.bubble_rect.bottom() > boundary_y,
            "dot rect must straddle the cell row boundary"
        );

        let dot_column = inner.x + (dot.anchor.x / CELL_WIDTH).floor() as u16;
        let rows = [row - 1, row];
        for check_row in rows {
            let center = cell_center(&app, dot_column, check_row);
            assert!(
                center.y < dot.bubble_rect.top() || center.y > dot.bubble_rect.bottom(),
                "cell centre in row {check_row} must lie outside the 8px dot rect"
            );
            assert!(
                hit_marker_bubble(&layout, center).is_none(),
                "cell-centre hit must miss the straddling dot"
            );
        }
        for check_row in rows {
            let _ = app.handle_pointer(PointerInput::Leave);
            assert!(app.handle_pointer(PointerInput::Move {
                column: dot_column,
                row: check_row,
            }));
            assert_eq!(
                app.hovered_marker(),
                Some(MarkerId(71)),
                "row {check_row} overlaps the dot rect and must hover the dot"
            );
        }

        let _ = app.handle_pointer(PointerInput::Leave);
        let outside_row = row - 2;
        let outside_cell_bottom = f64::from(outside_row - inner.y + 1) * CELL_HEIGHT;
        assert!(
            outside_cell_bottom <= dot.bubble_rect.top(),
            "cell in row {outside_row} must not overlap the dot rect"
        );
        let _ = app.handle_pointer(PointerInput::Move {
            column: dot_column,
            row: outside_row,
        });
        assert_eq!(app.hovered_marker(), None);
    }

    #[test]
    fn detail_less_shape_does_not_block_dot_cell_overlap_hover() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 120, 36);
        let inner = app.last_inner.expect("rendered inner area");
        let plot = app.last_plot.expect("rendered main plot");
        let price_scale = app.last_price_scale.expect("main price scale");
        let range = visible_range(&app.viewport(), plot, app.series().len());
        let bar = app.series().get(range.end - 1).expect("visible bar");
        let anchor_x = index_to_x(&app.viewport(), (range.end - 1) as f64, plot);
        let column = inner.x + (anchor_x / CELL_WIDTH).floor() as u16;
        let row = inner.y + ((plot.y + plot.height * 0.5) / CELL_HEIGHT).floor() as u16;
        let center = cell_center(&app, column, row);

        // A detail-less Flag whose final rect contains the hovered cell centre.
        let flag_anchor_y = center.y + MARKER_ANCHOR_GAP + MARKER_FLAG_HEIGHT / 2.0;
        let mut flag = pane_marker(
            81,
            PaneId(0),
            MarkerAnchor::Point {
                time_ms: bar.ts as f64,
                price: y_to_price(&price_scale, flag_anchor_y, plot),
                side: MarkerSide::Above,
            },
            "F",
            MarkerShape::Flag,
        );
        flag.detail = None;
        // A detail-bearing Dot shifted below the centre: its 8px rect strictly
        // overlaps the cell but the cell centre lies outside the dot rect.
        let dot_anchor_y = center.y + MARKER_DOT_DIAMETER / 2.0 + 3.0;
        let dot = pane_marker(
            82,
            PaneId(0),
            MarkerAnchor::Point {
                time_ms: bar.ts as f64,
                price: y_to_price(&price_scale, dot_anchor_y, plot),
                side: MarkerSide::Above,
            },
            "D",
            MarkerShape::Dot,
        );
        app.replace_markers(vec![flag.clone(), dot.clone()])
            .expect("valid markers");
        let _ = render_text(&mut app, 120, 36);
        let layout = app.last_marker_layout.clone().expect("layout cached");
        let placed_flag = layout
            .bubbles
            .iter()
            .find(|bubble| bubble.id == MarkerId(81))
            .expect("flag placed");
        let placed_dot = layout
            .bubbles
            .iter()
            .find(|bubble| bubble.id == MarkerId(82))
            .expect("dot placed");
        assert_eq!(placed_flag.shape, MarkerShape::Flag);
        assert_eq!(placed_dot.shape, MarkerShape::Dot);
        assert!(
            placed_flag.bubble_rect.left() <= center.x
                && center.x <= placed_flag.bubble_rect.right()
                && placed_flag.bubble_rect.top() <= center.y
                && center.y <= placed_flag.bubble_rect.bottom(),
            "flag rect {flag:?} must contain the cell centre {center:?}",
            flag = placed_flag.bubble_rect
        );
        assert!(
            placed_dot.bubble_rect.left() < center.x + CELL_WIDTH / 2.0
                && center.x - CELL_WIDTH / 2.0 < placed_dot.bubble_rect.right()
                && placed_dot.bubble_rect.top() < center.y + CELL_HEIGHT / 2.0
                && center.y - CELL_HEIGHT / 2.0 < placed_dot.bubble_rect.bottom(),
            "dot rect {:?} must strictly overlap the hovered cell around {center:?}",
            placed_dot.bubble_rect
        );
        assert!(
            !(center.x >= placed_dot.bubble_rect.left()
                && center.x <= placed_dot.bubble_rect.right()
                && center.y >= placed_dot.bubble_rect.top()
                && center.y <= placed_dot.bubble_rect.bottom()),
            "cell centre must lie outside the dot rect"
        );
        assert_eq!(hit_marker_bubble(&layout, center), Some(MarkerId(81)));

        let _ = app.handle_pointer(PointerInput::Leave);
        assert!(app.handle_pointer(PointerInput::Move { column, row }));
        assert_eq!(
            app.hovered_marker(),
            Some(MarkerId(82)),
            "a detail-less shape centre hit must not block the detail-bearing Dot fallback"
        );

        // A detail-bearing Flag on the same cell centre still wins over the Dot.
        let mut detailed_flag = flag.clone();
        detailed_flag.detail = Some(MarkerDetail {
            title: None,
            summary: None,
            lines: vec!["flag detail".to_owned()],
        });
        app.replace_markers(vec![detailed_flag, dot.clone()])
            .expect("valid markers");
        let _ = render_text(&mut app, 120, 36);
        let _ = app.handle_pointer(PointerInput::Leave);
        assert!(app.handle_pointer(PointerInput::Move { column, row }));
        assert_eq!(app.hovered_marker(), Some(MarkerId(81)));

        // Without any overlapping Dot, the detail-less centre hit clears hover.
        app.replace_markers(vec![flag])
            .expect("valid detail-less flag");
        let _ = render_text(&mut app, 120, 36);
        app.hovered_marker = Some(MarkerId(81));
        assert!(app.handle_pointer(PointerInput::Move { column, row }));
        assert_eq!(app.hovered_marker(), None);
    }

    #[test]
    fn markers_on_pane_missing_from_layout_do_not_hover() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        app.layout.panes.truncate(1);
        let (baseline_text, _) = render_text(&mut app, 120, 36);
        let baseline_prims = app.last_scene_prims();
        let inner = app.last_inner.expect("rendered inner area");
        let main_plot = app.last_plot.expect("rendered main plot");
        let price_scale = app.last_price_scale.expect("main price scale");
        let range = visible_range(&app.viewport(), main_plot, app.series().len());
        let bar = app.series().get(range.end - 1).expect("visible bar");
        let row = inner.y + ((main_plot.y + main_plot.height * 0.5) / CELL_HEIGHT).floor() as u16;
        let anchor_y = (f64::from(row - inner.y) + 0.5) * CELL_HEIGHT;
        let price = y_to_price(&price_scale, anchor_y, main_plot);
        app.replace_markers(vec![pane_marker(
            61,
            PaneId(1),
            MarkerAnchor::Point {
                time_ms: bar.ts as f64,
                price,
                side: MarkerSide::Above,
            },
            "GHOST",
            MarkerShape::Bubble,
        )])
        .expect("valid marker on a pane missing from the layout");

        let (text, _) = render_text(&mut app, 120, 36);
        assert_eq!(
            text, baseline_text,
            "marker on a missing pane must not change the rendered frame"
        );
        assert_eq!(
            app.last_scene_prims(),
            baseline_prims,
            "marker on a missing pane must add no scene primitives"
        );
        let layout = app
            .last_marker_layout
            .clone()
            .expect("marker layout cached");
        assert!(layout.bubbles.is_empty());
        assert_eq!(layout.stats.total, 1);
        assert_eq!(layout.stats.skipped_unknown_pane, 1);

        let column = inner.x + ((main_plot.x + main_plot.width * 0.5) / CELL_WIDTH).floor() as u16;
        let _ = app.handle_pointer(PointerInput::Move { column, row });
        assert_eq!(app.hovered_marker(), None);
        let _ = app.handle_pointer(PointerInput::Click { column, row });
        assert_eq!(app.hovered_marker(), None);
    }

    #[test]
    fn selected_overlay_is_forwarded_to_scene() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 100, 30);
        let bar = app.series().last().expect("synthetic bar");
        app.replace_overlays(vec![horizontal_overlay(3, bar.ts as f64, bar.close)])
            .unwrap();
        assert_eq!(app.selected_overlay(), None);
        assert!(app.set_selected_overlay(Some(OverlayId(3))));
        assert_eq!(app.selected_overlay(), Some(OverlayId(3)));
        let _ = render_text(&mut app, 100, 30);
        assert!(!app.set_selected_overlay(Some(OverlayId(99))));
        assert_eq!(app.selected_overlay(), Some(OverlayId(3)));
    }

    #[test]
    fn keyboard_crosshair_initializes_and_clamps() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 100, 30);
        let plot = app.last_plot.expect("rendered frame records the plot");
        let range = visible_range(&app.viewport(), plot, app.series().len());
        assert!(app.crosshair().is_none());

        assert!(!app.handle_input(Input::CursorLeft));
        let cursor = app.crosshair().expect("crosshair after CursorLeft");
        assert!(
            range.contains(&cursor.index),
            "index {} outside {range:?}",
            cursor.index
        );
        assert!(cursor.y >= plot.y && cursor.y <= plot.y + plot.height);

        for _ in 0..5 {
            assert!(!app.handle_input(Input::CursorUp));
        }
        let raised = app.crosshair().expect("crosshair after CursorUp");
        assert!(raised.y < cursor.y);
        assert!(raised.y >= plot.y && raised.y <= plot.y + plot.height);

        for _ in 0..1000 {
            assert!(!app.handle_input(Input::CursorLeft));
        }
        let leftmost = app.crosshair().expect("crosshair after more CursorLeft");
        assert_eq!(leftmost.index, range.start);
        assert!(leftmost.y >= plot.y && leftmost.y <= plot.y + plot.height);

        assert!(!app.handle_input(Input::ClearCursor));
        assert!(app.crosshair().is_none());
    }

    #[test]
    fn pan_and_reset_clear_crosshair() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 100, 30);

        assert!(!app.handle_input(Input::CursorLeft));
        assert!(app.crosshair().is_some());
        assert!(!app.handle_input(Input::PanLeft));
        assert!(app.crosshair().is_none());

        let _ = render_text(&mut app, 100, 30);
        assert!(!app.handle_input(Input::CursorLeft));
        assert!(app.crosshair().is_some());
        assert!(!app.handle_input(Input::ZoomIn));
        assert!(app.crosshair().is_none());

        let _ = render_text(&mut app, 100, 30);
        assert!(!app.handle_input(Input::CursorLeft));
        assert!(app.crosshair().is_some());
        assert!(!app.handle_input(Input::Reset));
        assert!(app.crosshair().is_none());

        let _ = render_text(&mut app, 100, 30);
        assert!(!app.handle_input(Input::CursorLeft));
        assert!(app.crosshair().is_some());
        assert!(!app.handle_input(Input::Follow));
        assert!(app.crosshair().is_some());

        assert!(app.set_period(Period::Min5));
        assert!(app.crosshair().is_none());
    }

    #[test]
    fn crosshair_scene_includes_legend_values() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let (without, _) = render_text(&mut app, 110, 34);
        let baseline_prims = app.last_scene_prims();
        assert!(app.crosshair().is_none());

        assert!(!app.handle_input(Input::CursorLeft));
        let (with, _) = render_text(&mut app, 110, 34);
        assert!(
            app.last_scene_prims() > baseline_prims,
            "crosshair added no scene primitives"
        );
        assert_ne!(with, without, "crosshair did not change the rendered frame");
    }

    #[test]
    fn crosshair_setter_clamps_and_requires_a_rendered_plot() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        assert!(!app.set_crosshair(5, 10.0));
        assert!(app.crosshair().is_none());
        let _ = render_text(&mut app, 100, 30);
        let plot = app.last_plot.expect("rendered frame records the plot");
        assert!(app.set_crosshair(usize::MAX, 1e9));
        let cursor = app.crosshair().expect("crosshair after set_crosshair");
        assert_eq!(cursor.index, app.series().len() - 1);
        assert!(cursor.y >= plot.y && cursor.y <= plot.y + plot.height);
        assert!(app.clear_crosshair());
        assert!(app.crosshair().is_none());
        assert!(!app.clear_crosshair());
    }

    fn cell_center(app: &TuiApp, column: u16, row: u16) -> Point {
        let inner = app.last_inner.expect("rendered inner area");
        Point {
            x: (f64::from(column - inner.x) + 0.5) * CELL_WIDTH,
            y: (f64::from(row - inner.y) + 0.5) * CELL_HEIGHT,
        }
    }

    fn cell_inside_rect(app: &TuiApp, rect: SceneRect) -> (u16, u16) {
        let inner = app.last_inner.expect("rendered inner area");
        for row in inner.y..inner.y + inner.height {
            for column in inner.x..inner.x + inner.width {
                let point = cell_center(app, column, row);
                if point.x >= rect.x
                    && point.x <= rect.right()
                    && point.y >= rect.y
                    && point.y <= rect.bottom()
                {
                    return (column, row);
                }
            }
        }
        panic!("no cell centre inside {rect:?}");
    }

    fn pane_plot_and_scale(app: &TuiApp, pane: PaneId) -> (SceneRect, PriceScale) {
        let inner = app.last_inner.expect("rendered inner area");
        let logical = SceneRect::new(
            0.0,
            0.0,
            f64::from(inner.width) * CELL_WIDTH,
            f64::from(inner.height) * CELL_HEIGHT,
        );
        let solved = solve_layout(&app.layout, logical);
        let axis_scales = compute_axis_scales(
            &app.series,
            &app.viewport(),
            &app.layout,
            &solved,
            &app.indicators,
            Some(PriceScaleMode::Linear),
        );
        let plot = solved
            .panes
            .iter()
            .find(|pane_layout| pane_layout.pane_id == pane)
            .expect("pane present in solved layout")
            .plot;
        let scale = axis_scales
            .iter()
            .find(|scales| scales.pane_id == pane)
            .and_then(|scales| scales.primary())
            .expect("pane primary scale present")
            .scale;
        (plot, scale)
    }

    #[test]
    fn pointer_move_sets_crosshair_inside_plot() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 100, 30);
        let inner = app.last_inner.expect("inner area");
        let plot = app.last_plot.expect("plot");
        let range = visible_range(&app.viewport(), plot, app.series().len());
        let column = inner.x + ((plot.x + plot.width * 0.5) / CELL_WIDTH).floor() as u16;
        let row = inner.y + ((plot.y + plot.height * 0.5) / CELL_HEIGHT).floor() as u16;

        assert!(app.handle_pointer(PointerInput::Move { column, row }));
        let cursor = app.crosshair().expect("crosshair after pointer move");
        assert!(
            range.contains(&cursor.index),
            "index {} outside {range:?}",
            cursor.index
        );
        assert!(cursor.y >= plot.y && cursor.y <= plot.y + plot.height);

        assert!(!app.handle_pointer(PointerInput::Move { column: 0, row: 0 }));
        assert!(app.crosshair().is_none());
    }

    #[test]
    fn pointer_hover_previews_marker_without_detail_card() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 120, 36);
        let plot = app.last_plot.unwrap();
        let range = visible_range(&app.viewport(), plot, app.series().len());
        let bar = app.series().get(range.end - 1).unwrap();
        app.replace_markers(vec![cpi_marker(7, bar.ts as f64)])
            .unwrap();
        let _ = render_text(&mut app, 120, 36);

        let layout = app
            .last_marker_layout
            .clone()
            .expect("marker layout cached");
        let bubble = layout
            .bubbles
            .iter()
            .find(|bubble| bubble.id == MarkerId(7))
            .expect("CPI bubble");
        let (column, row) = cell_inside_rect(&app, bubble.bubble_rect);
        assert!(app.handle_pointer(PointerInput::Move { column, row }));
        assert_eq!(app.hovered_marker(), Some(MarkerId(7)));
        assert!(app.crosshair().is_none());

        let _ = render_text(&mut app, 120, 36);
        let layout = app
            .last_marker_layout
            .clone()
            .expect("marker layout cached");
        assert!(
            layout.card.is_none(),
            "TUI must not show a marker detail card"
        );

        assert!(app.handle_pointer(PointerInput::Leave));
        assert!(app.crosshair().is_none());
        assert_eq!(app.hovered_marker(), None);
        assert!(!app.handle_pointer(PointerInput::Leave));
    }

    #[test]
    fn pointer_click_selects_overlay_and_empty_plan_clears() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 100, 30);
        let inner = app.last_inner.expect("inner area");
        let plot = app.last_plot.expect("plot");
        let price_scale = app.last_price_scale.expect("price scale");
        let range = visible_range(&app.viewport(), plot, app.series().len());
        let bar = app.series().get(range.end - 1).unwrap();
        let row = inner.y + ((plot.y + plot.height * 0.5) / CELL_HEIGHT).floor() as u16;
        let line_y = (f64::from(row - inner.y) + 0.5) * CELL_HEIGHT;
        let price = y_to_price(&price_scale, line_y, plot);
        assert!(price.is_finite());
        app.replace_overlays(vec![horizontal_overlay(5, bar.ts as f64, price)])
            .unwrap();
        let overlays_before = app.overlays().to_vec();
        let _ = render_text(&mut app, 100, 30);
        let column = inner.x + ((plot.x + plot.width * 0.5) / CELL_WIDTH).floor() as u16;

        assert!(app.handle_pointer(PointerInput::Click { column, row }));
        assert_eq!(app.selected_overlay(), Some(OverlayId(5)));
        assert_eq!(app.overlays(), overlays_before.as_slice());

        let empty_row = inner.y + ((plot.y + plot.height * 0.25) / CELL_HEIGHT).floor() as u16;
        assert!(empty_row < row);
        assert!(app.handle_pointer(PointerInput::Click {
            column,
            row: empty_row
        }));
        assert_eq!(app.selected_overlay(), None);
        assert_eq!(app.overlays(), overlays_before.as_slice());
    }

    #[test]
    fn resize_clears_stale_pointer_state() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 120, 36);
        let plot = app.last_plot.unwrap();
        let range = visible_range(&app.viewport(), plot, app.series().len());
        let bar = app.series().get(range.end - 1).unwrap();
        app.replace_markers(vec![cpi_marker(3, bar.ts as f64)])
            .unwrap();
        let _ = render_text(&mut app, 120, 36);
        let layout = app.last_marker_layout.clone().unwrap();
        let bubble = layout.bubbles.iter().find(|b| b.id == MarkerId(3)).unwrap();
        let (column, row) = cell_inside_rect(&app, bubble.bubble_rect);
        assert!(app.handle_pointer(PointerInput::Move { column, row }));
        assert_eq!(app.hovered_marker(), Some(MarkerId(3)));

        let _ = render_text(&mut app, 80, 24);
        let inner = app.last_inner.expect("new inner area");
        let plot = app.last_plot.unwrap();
        let column = inner.x + ((plot.x + plot.width * 0.5) / CELL_WIDTH).floor() as u16;
        let row = inner.y + ((plot.y + plot.height * 0.5) / CELL_HEIGHT).floor() as u16;
        assert!(app.handle_pointer(PointerInput::Move { column, row }));
        app.hovered_marker = Some(MarkerId(3));
        assert!(app.crosshair().is_some() && app.hovered_marker().is_some());

        assert!(!app.handle_pointer(PointerInput::Move {
            column: 100,
            row: 35
        }));
        assert!(app.crosshair().is_none());
        assert_eq!(app.hovered_marker(), None);
    }

    #[test]
    fn overlay_marker_crosshair_render_across_sizes_and_palettes() {
        for mode in [
            ColorMode::TrueColor,
            ColorMode::Ansi256,
            ColorMode::Ansi16,
            ColorMode::Mono,
        ] {
            let mut app = TuiApp::synthetic(0, Period::Hour1, mode).unwrap();
            let _ = render_text(&mut app, 100, 30);
            let bar = app.series().last().expect("synthetic bar");
            app.replace_overlays(vec![horizontal_overlay(1, bar.ts as f64, bar.close)])
                .unwrap();
            app.replace_markers(vec![cpi_marker(1, bar.ts as f64)])
                .unwrap();
            assert!(!app.handle_input(Input::CursorLeft));

            for (width, height) in [(30u16, 12u16), (29, 12), (80, 24)] {
                let area = Rect::new(0, 0, width, height);
                let mut buffer = Buffer::empty(area);
                let _ = app.render(area, &mut buffer);
                let text = to_plain_text(&buffer, area);
                if width < 30 || height < 12 {
                    assert!(text.contains("terminal too small"), "{text}");
                } else {
                    assert_eq!(text.lines().count(), usize::from(height));
                }
                for y in 0..height {
                    for x in 0..width {
                        assert!(!buffer[(x, y)].symbol().is_empty());
                    }
                }
            }
        }
    }

    #[test]
    fn control_inputs_delegate_to_playback_theme_and_period() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        assert!(!app.is_playing());
        assert!(!app.handle_input(Input::TogglePlayback));
        assert!(app.is_playing());
        assert!(!app.handle_input(Input::CycleSpeed));
        assert_eq!(app.speed(), PlaybackSpeed::Four);
        assert!(!app.handle_input(Input::ToggleTheme));
        assert_eq!(app.theme_mode(), ThemeMode::Light);
        assert!(!app.handle_input(Input::CyclePeriod));
        assert_eq!(app.period(), Period::Hour4);
        assert!(!app.handle_input(Input::TogglePlayback));
        assert!(!app.is_playing());
    }

    #[test]
    fn host_tick_updates_series_and_pauses_playback() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 110, 34);
        assert!(!app.handle_input(Input::CursorLeft));
        app.hovered_marker = Some(MarkerId(1));
        assert!(app.set_playing(true));
        let last = app.series().last().expect("synthetic bar");
        let before_values = app
            .indicators
            .entries()
            .first()
            .and_then(|entry| entry.values(0))
            .map(<[f64]>::to_vec);
        let tick = Tick {
            ts: last.ts + 3_600_000,
            price: last.close + 1.0,
            volume_delta: 2.0,
        };
        let outcome = app.apply_tick(tick).expect("valid host tick");
        assert!(
            !matches!(outcome, TickOutcome::Dropped(_)),
            "host tick must be a real change"
        );
        let forming = app.series().last().expect("forming bar");
        assert_eq!(forming.ts, tick.ts);
        assert_eq!(forming.close, tick.price);
        assert!(
            !app.is_playing(),
            "host update must pause synthetic playback"
        );
        assert_eq!(app.ticks(), 0);
        assert_eq!(app.rolled_bars(), 0);
        assert!(app.crosshair().is_none());
        assert_eq!(app.hovered_marker(), None);
        let after_values = app
            .indicators
            .entries()
            .first()
            .and_then(|entry| entry.values(0))
            .map(<[f64]>::to_vec);
        assert_ne!(before_values, after_values, "indicators were not re-synced");
    }

    #[test]
    fn host_bar_replaces_forming_atomically() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 100, 30);
        assert!(app.set_playing(true));
        let last = app.series().last().expect("synthetic bar");
        let ts = last.ts + 3_600_000;
        let outcome = app
            .apply_tick(Tick {
                ts,
                price: last.close,
                volume_delta: 1.0,
            })
            .expect("valid host tick");
        assert!(matches!(outcome, TickOutcome::StartedForming));
        assert!(app.set_playing(true));
        let replacement = Bar {
            ts,
            open: 10.0,
            high: 12.0,
            low: 9.0,
            close: 11.0,
            volume: 7.0,
        };
        let outcome = app.apply_bar(replacement, None).expect("valid host bar");
        assert!(matches!(outcome, BarOutcome::UpdatedForming));
        let forming = app.series().last().expect("forming bar");
        assert_eq!(
            (
                forming.ts,
                forming.open,
                forming.high,
                forming.low,
                forming.close,
                forming.volume
            ),
            (ts, 10.0, 12.0, 9.0, 11.0, 7.0)
        );
        assert!(!app.is_playing());

        assert!(app.set_playing(true));
        assert!(!app.handle_input(Input::CursorLeft));
        let cursor = app.crosshair().expect("crosshair");
        let revision = app.series().revision();
        let invalid = Bar {
            ts,
            open: 10.0,
            high: 8.0,
            low: 9.0,
            close: 11.0,
            volume: 7.0,
        };
        assert!(app.apply_bar(invalid, None).is_err());
        assert_eq!(app.series().revision(), revision);
        assert_eq!(app.crosshair(), Some(cursor));
        assert!(app.is_playing());
    }

    #[test]
    fn dropped_host_tick_keeps_state() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 100, 30);
        assert!(app.set_playing(true));
        assert!(!app.handle_input(Input::CursorLeft));
        let cursor = app.crosshair().expect("crosshair");
        let revision = app.series().revision();
        let last = app.series().last().expect("synthetic bar");
        let stale = Tick {
            ts: last.ts,
            price: last.close,
            volume_delta: 1.0,
        };
        let outcome = app.apply_tick(stale).expect("stale tick is not an error");
        assert!(matches!(outcome, TickOutcome::Dropped(_)));
        assert_eq!(app.series().revision(), revision);
        assert_eq!(app.crosshair(), Some(cursor));
        assert!(app.is_playing());
    }

    #[test]
    fn host_update_preserves_host_overlays_and_markers() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 120, 36);
        let plot = app.last_plot.expect("plot");
        let range = visible_range(&app.viewport(), plot, app.series().len());
        let bar = app.series().get(range.end - 1).expect("visible bar");
        let overlay = horizontal_overlay(9, bar.ts as f64, bar.close);
        app.replace_overlays(vec![overlay.clone()]).unwrap();
        app.replace_markers(vec![cpi_marker(4, bar.ts as f64)])
            .unwrap();
        let markers_before = app.markers().to_vec();
        assert!(app.set_selected_overlay(Some(OverlayId(9))));
        let _ = render_text(&mut app, 120, 36);
        let last = app.series().last().expect("synthetic bar");
        let outcome = app
            .apply_tick(Tick {
                ts: last.ts + 3_600_000,
                price: last.close + 0.5,
                volume_delta: 1.0,
            })
            .expect("valid host tick");
        assert!(!matches!(outcome, TickOutcome::Dropped(_)));
        assert_eq!(app.overlays().to_vec(), vec![overlay]);
        assert_eq!(app.markers(), markers_before.as_slice());
        assert_eq!(app.selected_overlay(), Some(OverlayId(9)));
        let _ = render_text(&mut app, 120, 36);
    }

    #[test]
    fn time_zone_setter_updates_scene_time_labels() {
        use klinegp_core::{TimeZoneOffset, time_ticks_with_zone};

        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        assert_eq!(app.time_zone(), &ChartTimeZone::default());
        let (utc_text, _) = render_text(&mut app, 110, 34);
        let plot = app.last_plot.expect("rendered frame records the plot");
        let utc_ticks = time_ticks_with_zone(
            app.series(),
            &app.viewport(),
            plot,
            12.0 * CELL_WIDTH,
            &DisplayOptions::default(),
            &ChartTimeZone::default(),
        );
        assert!(!utc_ticks.is_empty(), "UTC time ticks expected");
        let utc_labels: Vec<&str> = utc_ticks.iter().map(|tick| tick.label.as_str()).collect();
        for label in &utc_labels {
            assert!(
                utc_text.contains(label),
                "default UTC tick {label} missing from scene"
            );
        }

        let zone = ChartTimeZone::fixed(TimeZoneOffset::new(480).expect("UTC+8"));
        assert!(app.set_time_zone(zone.clone()));
        assert_eq!(app.time_zone(), &zone);
        assert!(
            !app.set_time_zone(zone.clone()),
            "identical zone is a no-op"
        );
        let (text, _) = render_text(&mut app, 110, 34);
        let plot = app.last_plot.expect("rendered frame records the plot");
        let ticks = time_ticks_with_zone(
            app.series(),
            &app.viewport(),
            plot,
            12.0 * CELL_WIDTH,
            &DisplayOptions::default(),
            &zone,
        );
        assert!(!ticks.is_empty(), "UTC+8 time ticks expected");
        for tick in &ticks {
            assert!(
                text.contains(&tick.label),
                "UTC+8 tick {} missing from scene: {text}",
                tick.label
            );
        }
        let differing = ticks
            .iter()
            .zip(utc_ticks.iter())
            .find(|(local, utc)| local.label != utc.label)
            .expect("UTC+8 must change at least one axis tick label");
        let original_utc_label = differing.1.label.as_str();
        assert!(
            !text.contains(original_utc_label),
            "old UTC tick {original_utc_label} still rendered after +8: {text}"
        );
    }
}
