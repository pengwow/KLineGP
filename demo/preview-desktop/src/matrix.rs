//! Performance Matrix: one screen with N independent KLineChartViews, driven by
//! a single after-paint frame clock, with a real FrameStats HUD.
//!
//! The matrix only uses public KLineGP APIs (`KLineChartView::new`, `push_tick`,
//! `set_viewport`, `frame_stats`) and gpui-kit components. It deliberately does
//! not change the chart library or the single-chart workbench.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement, Render,
    Styled as _, Task, Window, div, px,
};
use klinegp::{
    ChartConfig, ChartLayout, ChartStyle, DisplayOptions, FrameStats, IndicatorBinding,
    IndicatorId, IndicatorKey, KLineChartView, Locale, PaneId, Period, Theme as ChartTheme,
    Viewport, clamp_viewport,
};
use klinegp_preview_data as data;
use klinegp_preview_data::matrix_metrics::{
    Dist, FrameSample, Health, MatrixSummary, SAMPLE_FRAMES, TARGET_FRAME_MS, WARMUP_FRAMES,
    distribution, health, summarize,
};

use crate::format::{format_count, format_price, format_signed_percent};
use crate::indicators::{IndicatorSelection, build_layout_and_indicators};

// ── configuration ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MatrixProfile {
    Light,
    Standard,
    Analysis,
}

impl MatrixProfile {
    const ALL: [Self; 3] = [Self::Light, Self::Standard, Self::Analysis];

    fn label(self) -> &'static str {
        match self {
            Self::Light => "轻量",
            Self::Standard => "标准",
            Self::Analysis => "分析",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Standard => "standard",
            Self::Analysis => "analysis",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MatrixDrive {
    Pulse,
    Pan,
}

impl MatrixDrive {
    const ALL: [Self; 2] = [Self::Pulse, Self::Pan];

    fn label(self) -> &'static str {
        match self {
            Self::Pulse => "同步脉冲",
            Self::Pan => "自动平移",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Pulse => "pulse",
            Self::Pan => "pan",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MatrixDimension {
    Symbols,
    Periods,
    SymbolPeriod,
}

impl MatrixDimension {
    const ALL: [Self; 3] = [Self::Symbols, Self::Periods, Self::SymbolPeriod];

    fn label(self) -> &'static str {
        match self {
            Self::Symbols => "多标的",
            Self::Periods => "多周期",
            Self::SymbolPeriod => "标的×周期",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Symbols => "symbols",
            Self::Periods => "periods",
            Self::SymbolPeriod => "symbol_period",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MatrixConfig {
    pub(crate) rows: usize,
    pub(crate) cols: usize,
    pub(crate) bars: usize,
    pub(crate) profile: MatrixProfile,
    pub(crate) dimension: MatrixDimension,
    pub(crate) drive: MatrixDrive,
}

impl Default for MatrixConfig {
    fn default() -> Self {
        Self {
            rows: 4,
            cols: 4,
            bars: 20_000,
            profile: MatrixProfile::Light,
            dimension: MatrixDimension::Symbols,
            drive: MatrixDrive::Pulse,
        }
    }
}

pub(crate) const GRID_PRESETS: [usize; 5] = [2, 3, 4, 5, 6];
pub(crate) const BAR_PRESETS: [usize; 3] = [2_000, 20_000, 100_000];

impl MatrixConfig {
    fn cells(self) -> usize {
        self.rows.saturating_mul(self.cols)
    }

    fn total_bars(self) -> u64 {
        self.cells() as u64 * self.bars as u64
    }

    fn validate(self) -> bool {
        (1..=6).contains(&self.rows)
            && (1..=6).contains(&self.cols)
            && BAR_PRESETS.contains(&self.bars)
            && self.cells() <= 36
    }

    /// Map a cell index to (matrix symbol index, period) for the chosen dimension.
    fn cell_spec(self, index: usize) -> (usize, Period) {
        match self.dimension {
            MatrixDimension::Symbols => (index % data::MATRIX_CODES.len(), Period::Min1),
            MatrixDimension::Periods => (0, data::TIMEFRAMES[index % data::TIMEFRAMES.len()]),
            MatrixDimension::SymbolPeriod => {
                let row = index / self.cols.max(1);
                let col = index % self.cols.max(1);
                (
                    row % data::MATRIX_CODES.len(),
                    data::TIMEFRAMES[col % data::TIMEFRAMES.len()],
                )
            }
        }
    }

    /// Compact form used by the benchmark environment variable and the report.
    fn spec_string(self) -> String {
        format!(
            "{}x{}:{}:{}:{}:{}",
            self.rows,
            self.cols,
            self.bars,
            self.profile.key(),
            self.drive.key(),
            self.dimension.key()
        )
    }

    pub(crate) fn parse_spec(spec: &str) -> Option<Self> {
        let mut parts = spec.trim().split(':');
        let grid = parts.next()?;
        let (rows, cols) = grid.split_once('x')?;
        let rows: usize = rows.parse().ok()?;
        let cols: usize = cols.parse().ok()?;
        let bars: usize = parts.next()?.parse().ok()?;
        let profile = match parts.next().unwrap_or("light") {
            "light" => MatrixProfile::Light,
            "standard" => MatrixProfile::Standard,
            "analysis" => MatrixProfile::Analysis,
            _ => return None,
        };
        let drive = match parts.next().unwrap_or("pulse") {
            "pulse" => MatrixDrive::Pulse,
            "pan" => MatrixDrive::Pan,
            _ => return None,
        };
        let dimension = match parts.next().unwrap_or("symbols") {
            "symbols" => MatrixDimension::Symbols,
            "periods" => MatrixDimension::Periods,
            "symbol_period" => MatrixDimension::SymbolPeriod,
            _ => return None,
        };
        let config = Self {
            rows,
            cols,
            bars,
            profile,
            dimension,
            drive,
        };
        config.validate().then_some(config)
    }

    fn export_filename(self) -> String {
        format!(
            "klinegp-matrix-{}x{}-{}-{}-{}-{}.json",
            self.rows,
            self.cols,
            self.bars,
            self.profile.key(),
            self.drive.key(),
            self.dimension.key()
        )
    }
}

// ── phases ───────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Ready,
    Warmup,
    Sampling,
    Paused,
    Complete,
    Failed,
}

impl Phase {
    fn active(self) -> bool {
        matches!(self, Self::Warmup | Self::Sampling)
    }
}

#[derive(Clone, Debug)]
struct UiNotice {
    text: String,
    success: bool,
}

// ── cells ────────────────────────────────────────────────────────────────────

struct MatrixCell {
    period: Period,
    code: &'static str,
    chart: Entity<KLineChartView>,
    feed: data::TickFeed,
    last_price: f64,
    previous_close: f64,
}

fn cell_chart_config(profile: MatrixProfile) -> ChartConfig {
    let mut config = ChartConfig::default();
    config.locale = Locale::ZhCn;
    config.chart_style = ChartStyle::CandleSolid;
    config.diagnostics = false;
    config.display = DisplayOptions::default();
    config.overlay_toolbar = false;
    config.overlay_toolbar_groups = false;
    config.overlay_style_editor = false;
    config.theme_toggle = false;
    config.show_last_price_line = true;

    let (layout, bindings): (ChartLayout, Vec<IndicatorBinding>) = match profile {
        MatrixProfile::Light => {
            // One compact main pane with a single MA5 line: enough to be a real
            // candlestick chart without paying for four panes in every cell.
            let mut layout = ChartLayout::single_main();
            layout.x_axis_height = 17.0;
            layout.y_axis_width = 46.0;
            let id = IndicatorId(0);
            layout.panes[0].indicators.push(id);
            (
                layout,
                vec![IndicatorBinding {
                    id,
                    pane: PaneId(0),
                    key: IndicatorKey::ma(5),
                    y_axis_id: None,
                }],
            )
        }
        MatrixProfile::Standard => {
            let selection = IndicatorSelection {
                macd: false,
                rsi: false,
                channel: false,
                ..IndicatorSelection::default()
            };
            build_layout_and_indicators(&selection)
        }
        MatrixProfile::Analysis => {
            // 自定义 CHANNEL 只接入单图工作台；矩阵保持固定内置负载。
            let selection = IndicatorSelection {
                channel: false,
                ..IndicatorSelection::default()
            };
            build_layout_and_indicators(&selection)
        }
    };
    config.layout = layout;
    config.indicators = bindings;
    config
}

// ── the view ─────────────────────────────────────────────────────────────────

pub(crate) struct MatrixView {
    config: MatrixConfig,
    light_theme: bool,
    cells: Vec<MatrixCell>,
    phase: Phase,
    paused_from: Phase,
    warmup_left: u32,
    samples: Vec<FrameSample>,
    per_chart_work: Vec<Vec<f64>>,
    summary: MatrixSummary,
    invalid_frames: usize,
    ticks_applied: u64,
    hit_prev: (u64, u64),
    observed_indices: Vec<u64>,
    last_callback_at: Option<Instant>,
    step_pending: bool,
    callback_armed: bool,
    auto_start: bool,
    /// When the automated benchmark may start. The delay lets the operator bring
    /// the window to the foreground first: GPUI's macOS display link stops while
    /// the window is occluded, and activation itself perturbs a few frames.
    bench_start_at: Option<Instant>,
    bench_out: Option<PathBuf>,
    last_error: Option<String>,
    notice: Option<UiNotice>,
    export_task: Option<Task<()>>,
    window_dims: (f64, f64, f32),
}

impl MatrixView {
    pub(crate) fn new(light_theme: bool, cx: &mut Context<Self>) -> Self {
        Self::with(MatrixConfig::default(), light_theme, false, None, cx)
    }

    /// Benchmark entry: starts sampling on the first render, writes a JSON
    /// report and quits. Only reachable when KLINE_MATRIX_BENCH is set.
    pub(crate) fn new_bench(
        config: MatrixConfig,
        light_theme: bool,
        out: PathBuf,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with(config, light_theme, true, Some(out), cx)
    }

    fn with(
        config: MatrixConfig,
        light_theme: bool,
        auto_start: bool,
        bench_out: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Self {
        let bench_start_at = if auto_start {
            let delay_ms: u64 = std::env::var("KLINE_MATRIX_BENCH_DELAY_MS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(2_500);
            Some(Instant::now() + Duration::from_millis(delay_ms))
        } else {
            None
        };
        let mut view = Self {
            config,
            light_theme,
            cells: Vec::new(),
            phase: Phase::Ready,
            paused_from: Phase::Ready,
            warmup_left: 0,
            samples: Vec::new(),
            per_chart_work: Vec::new(),
            summary: MatrixSummary::default(),
            invalid_frames: 0,
            ticks_applied: 0,
            hit_prev: (0, 0),
            observed_indices: Vec::new(),
            last_callback_at: None,
            step_pending: false,
            callback_armed: false,
            auto_start,
            bench_start_at,
            bench_out,
            last_error: None,
            notice: None,
            export_task: None,
            window_dims: (0.0, 0.0, 1.0),
        };
        match Self::build_cells(config, light_theme, cx) {
            Ok(cells) => {
                view.observed_indices = vec![0; cells.len()];
                view.per_chart_work = vec![Vec::with_capacity(SAMPLE_FRAMES); cells.len()];
                view.cells = cells;
            }
            Err(error) => {
                view.last_error = Some(error);
                view.phase = Phase::Failed;
            }
        }
        view
    }

    fn build_cells(
        config: MatrixConfig,
        light_theme: bool,
        cx: &mut Context<Self>,
    ) -> Result<Vec<MatrixCell>, String> {
        let chart_config = cell_chart_config(config.profile);
        let theme = if light_theme {
            ChartTheme::light()
        } else {
            ChartTheme::dark()
        };
        let mut cells = Vec::with_capacity(config.cells());
        for index in 0..config.cells() {
            let (symbol_index, period) = config.cell_spec(index);
            let series = data::build_matrix_series(symbol_index, period, config.bars)
                .map_err(|error| format!("matrix series: {error}"))?;
            let previous_close = {
                let closed = series.closed();
                if closed.len() >= 2 {
                    closed[closed.len() - 2].close
                } else {
                    series.last().map(|bar| bar.close).unwrap_or(0.0)
                }
            };
            let last_price = series.last().map(|bar| bar.close).unwrap_or(0.0);
            let Some(last_bar) = series.last() else {
                return Err("matrix series has no final bar".to_string());
            };
            let feed = data::matrix_tick_feed(symbol_index, period, last_bar);
            let code = data::matrix_symbol_code(symbol_index);
            let chart =
                cx.new(|cx| KLineChartView::new(series, chart_config.clone(), theme.clone(), cx));
            cells.push(MatrixCell {
                period,
                code,
                chart,
                feed,
                last_price,
                previous_close,
            });
        }
        Ok(cells)
    }

    fn clear_run(&mut self) {
        self.samples.clear();
        self.per_chart_work = vec![Vec::with_capacity(SAMPLE_FRAMES); self.cells.len()];
        self.summary = MatrixSummary::default();
        self.invalid_frames = 0;
        self.ticks_applied = 0;
        self.warmup_left = WARMUP_FRAMES;
        self.hit_prev = (0, 0);
        self.observed_indices = vec![0; self.cells.len()];
        self.last_callback_at = None;
    }

    fn stop_clock(&mut self) {
        self.callback_armed = false;
        self.step_pending = false;
        self.last_callback_at = None;
    }

    /// Rebuild every chart entity and go back to Ready. Used for config changes
    /// and for Reset.
    fn reset_to_ready(&mut self, cx: &mut Context<Self>) {
        self.stop_clock();
        self.phase = Phase::Ready;
        self.paused_from = Phase::Ready;
        self.last_error = None;
        self.notice = None;
        match Self::build_cells(self.config, self.light_theme, cx) {
            Ok(cells) => {
                self.cells = cells;
                self.clear_run();
            }
            Err(error) => {
                self.cells.clear();
                self.clear_run();
                self.last_error = Some(error);
                self.phase = Phase::Failed;
            }
        }
        cx.notify();
    }

    fn set_config(&mut self, config: MatrixConfig, cx: &mut Context<Self>) {
        if !config.validate() || self.config == config {
            return;
        }
        self.config = config;
        self.auto_start = false;
        self.reset_to_ready(cx);
    }

    fn start_sampling(&mut self, cx: &mut Context<Self>) {
        self.auto_start = false;
        self.stop_clock();
        // Always start from a fresh deterministic snapshot so repeats are comparable.
        match Self::build_cells(self.config, self.light_theme, cx) {
            Ok(cells) => {
                self.cells = cells;
                self.clear_run();
                self.phase = Phase::Warmup;
                self.last_error = None;
                self.notice = None;
                self.step_pending = true;
                self.callback_armed = false;
                cx.notify();
            }
            Err(error) => {
                self.phase = Phase::Failed;
                self.last_error = Some(error);
                cx.notify();
            }
        }
    }

    fn pause_sampling(&mut self, cx: &mut Context<Self>) {
        if self.phase.active() {
            self.paused_from = self.phase;
            self.phase = Phase::Paused;
            self.step_pending = false;
            self.callback_armed = false;
            self.last_callback_at = None;
            cx.notify();
        }
    }

    fn resume_sampling(&mut self, cx: &mut Context<Self>) {
        if self.phase == Phase::Paused {
            self.phase = self.paused_from;
            if self.phase.active() {
                // Do not count the pause gap as a frame interval.
                self.last_callback_at = None;
                self.step_pending = true;
                self.callback_armed = false;
                cx.notify();
            }
        }
    }

    pub(crate) fn toggle_run(&mut self, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Ready | Phase::Complete | Phase::Failed => self.start_sampling(cx),
            Phase::Warmup | Phase::Sampling => self.pause_sampling(cx),
            Phase::Paused => self.resume_sampling(cx),
        }
    }

    pub(crate) fn reset_run(&mut self, cx: &mut Context<Self>) {
        self.reset_to_ready(cx);
    }

    pub(crate) fn set_theme(&mut self, light: bool, cx: &mut Context<Self>) {
        if self.light_theme == light {
            return;
        }
        self.light_theme = light;
        let theme = if light {
            ChartTheme::light()
        } else {
            ChartTheme::dark()
        };
        for cell in &mut self.cells {
            cell.chart
                .update(cx, |chart, cx| chart.set_theme(theme.clone(), cx));
        }
        cx.notify();
    }

    // ── controls ─────────────────────────────────────────────────────────────

    fn set_grid_preset(&mut self, preset_index: usize, cx: &mut Context<Self>) {
        let Some(size) = GRID_PRESETS.get(preset_index).copied() else {
            return;
        };
        let mut config = self.config;
        config.rows = size;
        config.cols = size;
        self.set_config(config, cx);
    }

    fn set_bars_preset(&mut self, preset_index: usize, cx: &mut Context<Self>) {
        let Some(bars) = BAR_PRESETS.get(preset_index).copied() else {
            return;
        };
        let mut config = self.config;
        config.bars = bars;
        self.set_config(config, cx);
    }

    fn set_dimension(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(dimension) = MatrixDimension::ALL.get(index).copied() else {
            return;
        };
        let mut config = self.config;
        config.dimension = dimension;
        self.set_config(config, cx);
    }

    fn set_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(profile) = MatrixProfile::ALL.get(index).copied() else {
            return;
        };
        let mut config = self.config;
        config.profile = profile;
        self.set_config(config, cx);
    }

    fn set_drive(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(drive) = MatrixDrive::ALL.get(index).copied() else {
            return;
        };
        let mut config = self.config;
        config.drive = drive;
        self.set_config(config, cx);
    }

    fn step_rows(&mut self, delta: i32, cx: &mut Context<Self>) {
        let rows = (self.config.rows as i32 + delta).clamp(1, 6) as usize;
        let mut config = self.config;
        config.rows = rows;
        if config.cells() <= 36 {
            self.set_config(config, cx);
        }
    }

    fn step_cols(&mut self, delta: i32, cx: &mut Context<Self>) {
        let cols = (self.config.cols as i32 + delta).clamp(1, 6) as usize;
        let mut config = self.config;
        config.cols = cols;
        if config.cells() <= 36 {
            self.set_config(config, cx);
        }
    }

    // ── frame clock ──────────────────────────────────────────────────────────

    /// Apply one workload step to every cell in this frame.
    fn apply_step(&mut self, cx: &mut Context<Self>) {
        let cell_count = self.cells.len();
        let mut error: Option<String> = None;
        match self.config.drive {
            MatrixDrive::Pulse => {
                let mut applied = 0usize;
                for cell in &mut self.cells {
                    let tick = cell.feed.next_tick();
                    let result = cell.chart.update(cx, |chart, cx| {
                        let outcome = chart.push_tick(tick);
                        cx.notify();
                        outcome
                    });
                    match result {
                        Ok(_) => {
                            cell.last_price = tick.price;
                            applied += 1;
                        }
                        Err(problem) => {
                            error = Some(format!("{} tick: {problem}", cell.code));
                            break;
                        }
                    }
                }
                if error.is_none() {
                    self.ticks_applied = self.ticks_applied.saturating_add(applied as u64);
                }
            }
            MatrixDrive::Pan => {
                for cell in &mut self.cells {
                    let (plot_width, viewport, bars) = {
                        let chart = cell.chart.read(cx);
                        let solved = chart.solved_layout();
                        let plot_width = solved
                            .as_ref()
                            .and_then(|layout| layout.panes.first())
                            .map(|pane| pane.plot.width)
                            .unwrap_or(0.0);
                        (plot_width, chart.viewport(), chart.series().len())
                    };
                    if plot_width <= 0.0 || !viewport.bar_width.is_finite() {
                        continue;
                    }
                    // `right` is in bar indices: move the viewport 3 bars to the
                    // left on every sampled frame (a continuous pan across the data).
                    let next = clamp_viewport(
                        Viewport {
                            right: viewport.right - 3.0,
                            ..viewport
                        },
                        bars,
                        plot_width,
                    );
                    cell.chart
                        .update(cx, |chart, cx| chart.set_viewport(next, cx));
                }
            }
        }
        if let Some(error) = error {
            self.fail(format!("push_tick failed: {error}"), cx);
        }
        let _ = cell_count;
    }

    fn fail(&mut self, message: String, cx: &mut Context<Self>) {
        self.phase = Phase::Failed;
        self.last_error = Some(message);
        self.stop_clock();
        cx.notify();
    }

    /// Called after a frame has been painted (GPUI on_next_frame).
    fn after_frame(&mut self, cx: &mut Context<Self>) {
        self.callback_armed = false;
        if !self.phase.active() {
            return;
        }
        let now = Instant::now();
        let interval_ms = self
            .last_callback_at
            .map(|previous| now.duration_since(previous).as_secs_f64() * 1000.0);
        self.last_callback_at = Some(now);

        let stats: Vec<FrameStats> = self
            .cells
            .iter()
            .map(|cell| cell.chart.read(cx).frame_stats())
            .collect();

        let mut advanced = stats.len() == self.observed_indices.len();
        if advanced {
            for (index, stats) in stats.iter().enumerate() {
                if stats.frame_index != self.observed_indices[index].wrapping_add(1) {
                    advanced = false;
                    break;
                }
            }
        }
        for (index, stats) in stats.iter().enumerate() {
            if let Some(observed) = self.observed_indices.get_mut(index) {
                *observed = stats.frame_index;
            }
        }

        let hits_total: u64 = stats.iter().map(|stats| stats.text_cache.hits).sum();
        let misses_total: u64 = stats.iter().map(|stats| stats.text_cache.misses).sum();
        let prev_hits = self.hit_prev.0;
        let prev_misses = self.hit_prev.1;
        self.hit_prev = (hits_total, misses_total);
        if let Some(first) = stats.first() {
            self.window_dims = (first.width, first.height, first.scale_factor);
        }

        if !advanced {
            self.invalid_frames += 1;
            if self.invalid_frames > 240 {
                self.fail("frame_index did not advance for every cell".to_string(), cx);
                return;
            }
        } else if self.warmup_left > 0 {
            self.warmup_left -= 1;
            if self.warmup_left == 0 {
                self.phase = Phase::Sampling;
            }
        } else if let Some(interval) = interval_ms {
            let n = stats.len() as u32;
            // `frame_work_us` is each chart's own render→paint wall span; spans of
            // sibling charts overlap, so only the exclusive stages add up. See
            // matrix_metrics.rs for the probe that established this.
            let scene_us: f64 = stats.iter().map(|stats| stats.scene_build_us).sum();
            let shape_us: f64 = stats.iter().map(|stats| stats.scene_shape_us).sum();
            let paint_us: f64 = stats.iter().map(|stats| stats.paint_us).sum();
            let sample = FrameSample {
                interval_ms: interval,
                work_us: scene_us + shape_us + paint_us,
                scene_us,
                shape_us,
                paint_us,
                span_sum_us: stats.iter().map(|stats| stats.frame_work_us).sum(),
                max_chart_span_us: stats
                    .iter()
                    .map(|stats| stats.frame_work_us)
                    .fold(0.0_f64, f64::max),
                hits: hits_total.saturating_sub(prev_hits),
                misses: misses_total.saturating_sub(prev_misses),
                axis_overlaps: stats.iter().map(|stats| stats.axis_overlaps as u64).sum(),
                axis_overflows: stats.iter().map(|stats| stats.axis_overflows as u64).sum(),
                ticks: if self.config.drive == MatrixDrive::Pulse {
                    n
                } else {
                    0
                },
            };
            self.samples.push(sample);
            for (index, stats) in stats.iter().enumerate() {
                if let Some(values) = self.per_chart_work.get_mut(index) {
                    values.push(stats.scene_build_us + stats.scene_shape_us + stats.paint_us);
                }
            }
            if self.samples.len() == SAMPLE_FRAMES {
                self.finish_sampling(cx);
                return;
            }
            if self.samples.len() == 1 || self.samples.len() % 10 == 0 {
                self.summary = summarize(
                    &self.samples,
                    &self.per_chart_work,
                    self.ticks_applied,
                    self.invalid_frames,
                    WARMUP_FRAMES - self.warmup_left,
                    false,
                );
            }
        }

        if self.phase.active() && self.samples.len() < SAMPLE_FRAMES {
            self.step_pending = true;
            cx.notify();
        }
    }

    fn finish_sampling(&mut self, cx: &mut Context<Self>) {
        self.summary = summarize(
            &self.samples,
            &self.per_chart_work,
            self.ticks_applied,
            self.invalid_frames,
            WARMUP_FRAMES,
            true,
        );
        self.phase = Phase::Complete;
        self.step_pending = false;
        self.callback_armed = false;
        if let Some(out) = self.bench_out.clone() {
            let report = self.report_json();
            match std::fs::write(&out, report) {
                Ok(()) => eprintln!("[matrix-bench] wrote {}", out.display()),
                Err(error) => eprintln!("[matrix-bench] write {}: {error}", out.display()),
            }
            cx.notify();
            cx.quit();
            return;
        }
        cx.notify();
    }

    // ── report / export ──────────────────────────────────────────────────────

    fn report_json(&self) -> String {
        let summary = &self.summary;
        let dist = |d: &Dist| {
            serde_json::json!({
                "count": d.count,
                "p50": d.p50,
                "p95": d.p95,
                "p99": d.p99,
                "max": d.max,
                "mean": d.mean,
            })
        };
        let hits: u64 = self.samples.iter().map(|sample| sample.hits).sum();
        let misses: u64 = self.samples.iter().map(|sample| sample.misses).sum();
        let charts: Vec<serde_json::Value> = self
            .per_chart_work
            .iter()
            .enumerate()
            .map(|(index, values)| {
                let d = if values.is_empty() {
                    Dist::default()
                } else {
                    distribution(values)
                };
                let cell = self.cells.get(index);
                serde_json::json!({
                    "index": index,
                    "symbol": cell.map(|cell| cell.code),
                    "period": cell.map(|cell| data::period_label(cell.period)),
                    "work_us": dist(&d),
                })
            })
            .collect();
        let frames: Vec<serde_json::Value> = self
            .samples
            .iter()
            .map(|sample| {
                serde_json::json!({
                    "interval_ms": sample.interval_ms,
                    "chart_work_us": sample.work_us,
                    "scene_us": sample.scene_us,
                    "shape_us": sample.shape_us,
                    "paint_us": sample.paint_us,
                    "span_sum_us": sample.span_sum_us,
                    "max_chart_span_us": sample.max_chart_span_us,
                    "hits": sample.hits,
                    "misses": sample.misses,
                    "axis_overlaps": sample.axis_overlaps,
                    "axis_overflows": sample.axis_overflows,
                    "ticks": sample.ticks,
                })
            })
            .collect();
        let created_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let report = serde_json::json!({
            "schema": "klinegp.matrix_bench.v1",
            "created_unix_ms": created_ms,
            "complete": summary.complete,
            "warmup_frames": WARMUP_FRAMES,
            "warmup_frames_completed": summary.warmup_frames,
            "sample_frames": SAMPLE_FRAMES,
            "sample_count": summary.count,
            "invalid_frames": summary.invalid_frames,
            "definitions": {
                "fps_mean": "sample_count / (sum(interval_ms) / 1000)",
                "interval_ms": "wall time between successive after-paint callbacks on the UI thread",
                "chart_work_us": "per frame, sum over charts of (scene_build_us + scene_shape_us + paint_us); exclusive chart stages, excludes host shell/HUD, GPUI element layout, present and GPU",
                "span_sum_us": "per frame, sum over charts of FrameStats.frame_work_us (each chart's render-entry to paint-end span); spans overlap between sibling charts and are NOT additive CPU time; diagnostic only",
                "long_frame": "interval_ms > 20 ms (1.2 x 1000/60)",
                "percentile": "nearest-rank: sorted[ceil(p*n)-1]",
                "health": "warn when interval P95 > 1.25 x 16.667 ms, or long-frame share >= 1%, or any axis overlap/overflow frame",
            },
            "config": {
                "rows": self.config.rows,
                "cols": self.config.cols,
                "cells": self.config.cells(),
                "bars_per_cell": self.config.bars,
                "total_bars": self.config.total_bars(),
                "profile": self.config.profile.key(),
                "dimension": self.config.dimension.key(),
                "drive": self.config.drive.key(),
                "spec": self.config.spec_string(),
            },
            "window": {
                "chart_width": self.window_dims.0,
                "chart_height": self.window_dims.1,
                "scale_factor": self.window_dims.2,
            },
            "environment": {
                "os": std::env::consts::OS,
                "arch": std::env::consts::ARCH,
                "build": if cfg!(debug_assertions) { "debug" } else { "release" },
                "gpui": "0.3.0",
                "gpui_kit": "1.0.0",
                "klinegp": env!("CARGO_PKG_VERSION"),
            },
            "health": {
                "level": if health(summary) == Health::Warn { "warn" } else { "nominal" },
                "criteria": {
                    "interval_p95_over_1_25x_target": summary.interval.p95 > TARGET_FRAME_MS * 1.25,
                    "long_frame_pct_ge_1": summary.long_frame_pct >= 1.0,
                    "axis_overlap_frames": summary.axis_overlap_frames,
                },
            },
            "summary": {
                "fps_mean": summary.mean_fps,
                "target_frame_ms": TARGET_FRAME_MS,
                "interval_ms": dist(&summary.interval),
                "chart_work_us": dist(&summary.work),
                "scene_build_us": dist(&summary.scene),
                "scene_shape_us": dist(&summary.shape),
                "paint_us": dist(&summary.paint),
                "long_frames": summary.long_frames,
                "long_frame_pct": summary.long_frame_pct,
                "ticks_applied": summary.ticks_applied,
                "tick_rate": summary.tick_rate,
                "text_cache_hits": hits,
                "text_cache_misses": misses,
                "text_hit_rate": summary.hit_rate,
                "axis_overlap_frames": summary.axis_overlap_frames,
                "axis_overflows": summary.axis_overflows,
                "slowest_chart_p95_us": summary.slowest_chart_p95_us,
                "slowest_chart_index": summary.slowest_chart_index,
            },
            "diagnostics": {
                "span_sum_us": dist(&summary.span_sum),
                "max_chart_span_us": dist(&summary.max_chart_span),
            },
            "charts": charts,
            "frames": frames,
        });
        serde_json::to_string_pretty(&report).unwrap_or_else(|error| {
            format!("{{\"error\":\"could not serialize report: {error}\"}}")
        })
    }

    pub(crate) fn export_report(&mut self, cx: &mut Context<Self>) {
        if self.samples.is_empty() {
            self.notice = Some(UiNotice {
                text: "暂无可导出的样本".to_string(),
                success: false,
            });
            cx.notify();
            return;
        }
        let text = self.report_json();
        let filename = self.config.export_filename();
        if let Some(path) = std::env::var_os("KLINE_MATRIX_EXPORT_PATH") {
            self.write_report(Path::new(&path), &text, cx);
            return;
        }
        let directory = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let receiver = cx.prompt_for_new_path(&directory, Some(&filename));
        let task = cx.spawn(async move |weak, cx| match receiver.await {
            Ok(Ok(Some(path))) => {
                let _ = weak.update(cx, |view, cx| {
                    view.write_report(&path, &text, cx);
                });
            }
            Ok(Ok(None)) => {}
            Ok(Err(error)) => {
                let _ = weak.update(cx, |view, cx| {
                    view.notice = Some(UiNotice {
                        text: format!("无法打开保存对话框: {error}"),
                        success: false,
                    });
                    cx.notify();
                });
            }
            Err(_) => {
                let _ = weak.update(cx, |view, cx| {
                    view.notice = Some(UiNotice {
                        text: "保存对话框已中断".to_string(),
                        success: false,
                    });
                    cx.notify();
                });
            }
        });
        self.export_task = Some(task);
    }

    fn write_report(&mut self, path: &Path, text: &str, cx: &mut Context<Self>) {
        match std::fs::write(path, text) {
            Ok(()) => {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                self.notice = Some(UiNotice {
                    text: format!("矩阵已导出：{name}"),
                    success: true,
                });
            }
            Err(error) => {
                self.notice = Some(UiNotice {
                    text: format!("矩阵导出失败: {error}"),
                    success: false,
                });
            }
        }
        cx.notify();
    }

    // ── render ───────────────────────────────────────────────────────────────

    /// Advance the shared clock before painting this frame.
    fn drive_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(cell) = self.cells.first() {
            let stats = cell.chart.read(cx).frame_stats();
            if stats.width > 0.0 && stats.height > 0.0 {
                self.window_dims = (stats.width, stats.height, stats.scale_factor);
            }
        }
        if self.auto_start {
            let deadline = self.bench_start_at.unwrap_or_else(Instant::now);
            if Instant::now() >= deadline {
                self.auto_start = false;
                self.start_sampling(cx);
            } else if !self.callback_armed {
                // Keep the frame pump alive while waiting for the window to be
                // visible and settled; no workload is applied yet.
                self.callback_armed = true;
                cx.on_next_frame(window, |this, _window, cx| {
                    this.callback_armed = false;
                    if this.auto_start {
                        cx.notify();
                    }
                });
            }
        }
        if self.step_pending && self.phase.active() {
            self.step_pending = false;
            self.apply_step(cx);
        }
        if self.phase.active() && !self.callback_armed {
            self.callback_armed = true;
            cx.on_next_frame(window, |this, _window, cx| this.after_frame(cx));
        }
    }

    fn render_header(&self, _cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .flex_none()
            .h(px(42.))
            .px(px(14.))
            .gap(px(10.))
            .items_center()
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::BOLD)
                    .child("性能矩阵"),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(_cx.theme().muted_foreground)
                    .child("一屏多标的 · 同一帧驱动 · 真实帧数据"),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(_cx.theme().muted_foreground)
                    .child(format!(
                        "预热 {WARMUP_FRAMES} 帧 · 采样 {SAMPLE_FRAMES} 帧 · 60 Hz 参考"
                    )),
            )
            .into_any_element()
    }

    fn render_hud(&self, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.summary;
        let has = s.count > 0;
        let warning = health(s) == Health::Warn && has;
        let muted = cx.theme().muted_foreground;
        let foreground = cx.theme().foreground;
        let warning_color = cx.theme().warning;
        let success_color = cx.theme().success;
        let border = cx.theme().border;
        let bg = cx.theme().background;

        let (state_text, state_color) = match self.phase {
            Phase::Ready => ("就绪", muted),
            Phase::Warmup => ("预热中", warning_color),
            Phase::Sampling => ("采样中", success_color),
            Phase::Paused => ("已暂停", warning_color),
            Phase::Complete => ("采样完成", success_color),
            Phase::Failed => ("失败", cx.theme().danger),
        };
        let fps_text = if has {
            format!("{:.1}", s.mean_fps)
        } else {
            "—".to_string()
        };
        let interval = |value: f64| -> String {
            if has {
                format!("{value:.1}")
            } else {
                "—".to_string()
            }
        };
        let work_ms = |value_us: f64| -> String {
            if has {
                format_us_as_ms(value_us)
            } else {
                "—".to_string()
            }
        };
        let breakdown = |value_us: f64| -> String {
            if has {
                format_us_as_ms(value_us)
            } else {
                "—".to_string()
            }
        };
        let phase_caption = match self.phase {
            Phase::Warmup => format!(
                "预热 {}/{} · 样本 {} / {}",
                WARMUP_FRAMES - self.warmup_left,
                WARMUP_FRAMES,
                self.samples.len(),
                SAMPLE_FRAMES
            ),
            Phase::Sampling | Phase::Paused => format!(
                "样本 {} / {} · 长帧 {} 次",
                self.samples.len(),
                SAMPLE_FRAMES,
                s.long_frames
            ),
            Phase::Complete => format!(
                "样本 {} / {} · 长帧 {} 次",
                s.count, SAMPLE_FRAMES, s.long_frames
            ),
            Phase::Ready => "点击「开始」预热并采样".to_string(),
            Phase::Failed => self
                .last_error
                .clone()
                .unwrap_or_else(|| "采样失败".to_string()),
        };

        let work_color = if warning { warning_color } else { foreground };
        // The bar shows how the three exclusive P95 stage costs share the total;
        // per-frame each sample satisfies scene + shape + paint == work exactly.
        let parts_sum = s.scene.p95 + s.shape.p95 + s.paint.p95;
        let share = |value: f64| -> f64 {
            if has && parts_sum > 0.0 {
                (value / parts_sum).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let scene_pct = share(s.scene.p95);
        let shape_pct = share(s.shape.p95);
        let paint_pct = share(s.paint.p95);
        let bar_w = 176.0_f64;
        let hit_text = if has {
            format!("{:.1}%", s.hit_rate * 100.0)
        } else {
            "—".to_string()
        };
        let slowest = if has {
            format_us_as_ms(s.slowest_chart_p95_us)
        } else {
            "—".to_string()
        };
        let tick_text = if has {
            format!("{:.0} tick/s", s.tick_rate)
        } else {
            "—".to_string()
        };
        let overlap_text = if has {
            format!("{} 帧", s.axis_overlap_frames)
        } else {
            "—".to_string()
        };

        let block = |width: f32, _cx: &mut Context<Self>| {
            v_flex()
                .flex_none()
                .w(px(width))
                .h_full()
                .px(px(12.))
                .py(px(8.))
                .justify_between()
        };
        let left_block = block(250.0, cx)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(8.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(muted)
                            .child("实时节拍  FRAME RATE"),
                    )
                    .child(
                        h_flex()
                            .gap(px(4.))
                            .items_center()
                            .child(div().size(px(6.)).rounded(px(999.)).bg(state_color))
                            .child(div().text_size(px(9.)).text_color(muted).child(state_text)),
                    ),
            )
            .child(
                h_flex()
                    .items_end()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(26.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if warning { warning_color } else { foreground })
                            .child(fps_text),
                    )
                    .child(div().text_size(px(9.)).text_color(muted).child("FPS")),
            )
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(muted)
                    .child(phase_caption),
            )
            .into_any_element();

        let interval_block = block(300.0, cx)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(8.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(muted)
                            .child("帧间隔  FRAME INTERVAL"),
                    )
                    .child(
                        div()
                            .text_size(px(8.))
                            .text_color(muted)
                            .child("60 Hz 参考"),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(18.))
                    .items_end()
                    .child(hud_stat(
                        "P50",
                        interval(s.interval.p50),
                        false,
                        muted,
                        warning_color,
                        foreground,
                    ))
                    .child(hud_stat(
                        "P95",
                        interval(s.interval.p95),
                        warning,
                        muted,
                        warning_color,
                        foreground,
                    ))
                    .child(hud_stat(
                        "P99",
                        interval(s.interval.p99),
                        false,
                        muted,
                        warning_color,
                        foreground,
                    )),
            )
            .child(div().text_size(px(9.)).text_color(muted).child(format!(
                "长帧 > {:.0} ms：{} 次",
                TARGET_FRAME_MS * 1.2,
                s.long_frames
            )))
            .into_any_element();

        let work_block = v_flex()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .px(px(12.))
            .py(px(8.))
            .justify_between()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(8.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(muted)
                            .child("图表帧工作  CHART WORK"),
                    )
                    .child(div().text_size(px(8.)).text_color(muted).child(format!(
                        "核心阶段 Σ {} 图 · 不含壳/HUD/present",
                        self.cells.len()
                    ))),
            )
            .child(
                h_flex()
                    .items_baseline()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(21.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(work_color)
                            .child(work_ms(s.work.p95)),
                    )
                    .child(div().text_size(px(9.)).text_color(muted).child("ms P95"))
                    .child(div().flex_1())
                    .child(
                        h_flex()
                            .gap(px(4.))
                            .items_center()
                            .child(div().text_size(px(9.)).text_color(muted).child("P50"))
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(foreground)
                                    .child(work_ms(s.work.p50)),
                            )
                            .child(div().text_size(px(9.)).text_color(muted).child("ms")),
                    ),
            )
            .child(
                h_flex()
                    .h(px(3.))
                    .w(px(176.0))
                    .gap(px(1.))
                    .rounded(px(2.))
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(px((bar_w * scene_pct) as f32))
                            .bg(cx.theme().primary),
                    )
                    .child(
                        div()
                            .h_full()
                            .w(px((bar_w * shape_pct) as f32))
                            .bg(cx.theme().warning),
                    )
                    .child(
                        div()
                            .h_full()
                            .w(px((bar_w * paint_pct) as f32))
                            .bg(success_color),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(10.))
                    .items_center()
                    .child(legend_chip(
                        "场景",
                        &breakdown(s.scene.p95),
                        cx.theme().primary,
                        muted,
                        foreground,
                    ))
                    .child(legend_chip(
                        "整形",
                        &breakdown(s.shape.p95),
                        warning_color,
                        muted,
                        foreground,
                    ))
                    .child(legend_chip(
                        "绘制",
                        &breakdown(s.paint.p95),
                        success_color,
                        muted,
                        foreground,
                    ))
                    .child(div().flex_1())
                    .child(
                        h_flex()
                            .gap(px(3.))
                            .items_center()
                            .child(div().text_size(px(8.5)).text_color(muted).child("文本命中"))
                            .child(
                                div()
                                    .text_size(px(8.5))
                                    .text_color(foreground)
                                    .child(hit_text),
                            ),
                    ),
            )
            .into_any_element();

        let total_text = format!(
            "{} × {}",
            self.config.cells(),
            format_count(self.config.bars as u64)
        );
        let total_bars_text = format!("= {} 根", format_count(self.config.total_bars()));
        let load_block = block(286.0, cx)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(8.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(muted)
                            .child("负载  WORKLOAD"),
                    )
                    .child(
                        div()
                            .text_size(px(8.))
                            .text_color(muted)
                            .child(self.config.profile.label()),
                    ),
            )
            .child(
                h_flex()
                    .items_baseline()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::BOLD)
                            .child(total_text),
                    )
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(muted)
                            .child(total_bars_text),
                    ),
            )
            .child(div().text_size(px(9.)).text_color(muted).child(format!(
                "{} · {}",
                self.config.drive.label(),
                tick_text
            )))
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(muted)
                    .child(format!("最慢格 {} ms · 轴重叠 {}", slowest, overlap_text)),
            )
            .into_any_element();

        h_flex()
            .flex_none()
            .h(px(94.))
            .mx(px(14.))
            .mb(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(border)
            .bg(bg)
            .overflow_hidden()
            .child(left_block)
            .child(div().flex_none().w(px(1.)).h_full().bg(border))
            .child(interval_block)
            .child(div().flex_none().w(px(1.)).h_full().bg(border))
            .child(work_block)
            .child(div().flex_none().w(px(1.)).h_full().bg(border))
            .child(load_block)
            .into_any_element()
    }

    fn render_controls(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let grid_selected = GRID_PRESETS
            .iter()
            .position(|size| *size == self.config.rows && *size == self.config.cols);
        let bars_selected = BAR_PRESETS
            .iter()
            .position(|bars| *bars == self.config.bars)
            .unwrap_or(0);
        let dimension_selected = MatrixDimension::ALL
            .iter()
            .position(|dimension| *dimension == self.config.dimension)
            .unwrap_or(0);
        let profile_selected = MatrixProfile::ALL
            .iter()
            .position(|profile| *profile == self.config.profile)
            .unwrap_or(0);
        let drive_selected = MatrixDrive::ALL
            .iter()
            .position(|drive| *drive == self.config.drive)
            .unwrap_or(0);

        let grid_tabs = TabBar::new("matrix-grid-tabs")
            .segmented()
            .xsmall()
            .selected_index(grid_selected.unwrap_or(usize::MAX))
            .on_click(cx.listener(|this, index, _, cx| this.set_grid_preset(*index, cx)))
            .children(
                GRID_PRESETS
                    .iter()
                    .map(|size| Tab::new().label(format!("{size}×{size}"))),
            );
        let bars_tabs = TabBar::new("matrix-bars-tabs")
            .segmented()
            .xsmall()
            .selected_index(bars_selected)
            .on_click(cx.listener(|this, index, _, cx| this.set_bars_preset(*index, cx)))
            .children(
                BAR_PRESETS
                    .iter()
                    .map(|bars| Tab::new().label(format_count(*bars as u64))),
            );
        let dimension_tabs = TabBar::new("matrix-dimension-tabs")
            .segmented()
            .xsmall()
            .selected_index(dimension_selected)
            .on_click(cx.listener(|this, index, _, cx| this.set_dimension(*index, cx)))
            .children(
                MatrixDimension::ALL
                    .iter()
                    .map(|dimension| Tab::new().label(dimension.label())),
            );
        let profile_tabs = TabBar::new("matrix-profile-tabs")
            .segmented()
            .xsmall()
            .selected_index(profile_selected)
            .on_click(cx.listener(|this, index, _, cx| this.set_profile(*index, cx)))
            .children(
                MatrixProfile::ALL
                    .iter()
                    .map(|profile| Tab::new().label(profile.label())),
            );
        let drive_tabs = TabBar::new("matrix-drive-tabs")
            .segmented()
            .xsmall()
            .selected_index(drive_selected)
            .on_click(cx.listener(|this, index, _, cx| this.set_drive(*index, cx)))
            .children(
                MatrixDrive::ALL
                    .iter()
                    .map(|drive| Tab::new().label(drive.label())),
            );

        let muted = cx.theme().muted_foreground;
        let caption = |text: &'static str, _cx: &mut Context<Self>| {
            div()
                .text_size(px(9.))
                .font_weight(FontWeight::BOLD)
                .text_color(muted)
                .child(text)
        };

        let (run_label, run_icon) = match self.phase {
            Phase::Ready | Phase::Complete | Phase::Failed => ("开始", IconName::Play),
            Phase::Warmup | Phase::Sampling => ("暂停", IconName::Pause),
            Phase::Paused => ("继续", IconName::Play),
        };
        let rows_value = format!("{}", self.config.rows);
        let cols_value = format!("{}", self.config.cols);
        h_flex()
            .flex_none()
            .h(px(32.))
            .mx(px(14.))
            .mb(px(6.))
            .gap(px(12.))
            .items_center()
            .child(
                h_flex()
                    .gap(px(5.))
                    .items_center()
                    .child(caption("布局", cx))
                    .child(grid_tabs),
            )
            .child(
                h_flex()
                    .gap(px(3.))
                    .items_center()
                    .child(caption("行", cx))
                    .child(
                        Button::new("matrix-rows-dec")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Minus)
                            .on_click(cx.listener(|this, _, _, cx| this.step_rows(-1, cx))),
                    )
                    .child(div().text_size(px(10.)).child(rows_value))
                    .child(
                        Button::new("matrix-rows-inc")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .on_click(cx.listener(|this, _, _, cx| this.step_rows(1, cx))),
                    )
                    .child(caption("列", cx))
                    .child(
                        Button::new("matrix-cols-dec")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Minus)
                            .on_click(cx.listener(|this, _, _, cx| this.step_cols(-1, cx))),
                    )
                    .child(div().text_size(px(10.)).child(cols_value))
                    .child(
                        Button::new("matrix-cols-inc")
                            .ghost()
                            .xsmall()
                            .icon(IconName::Plus)
                            .on_click(cx.listener(|this, _, _, cx| this.step_cols(1, cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(5.))
                    .items_center()
                    .child(caption("数据 / 格", cx))
                    .child(bars_tabs),
            )
            .child(
                h_flex()
                    .gap(px(5.))
                    .items_center()
                    .child(caption("维度", cx))
                    .child(dimension_tabs),
            )
            .child(
                h_flex()
                    .gap(px(5.))
                    .items_center()
                    .child(caption("剖面", cx))
                    .child(profile_tabs),
            )
            .child(
                h_flex()
                    .gap(px(5.))
                    .items_center()
                    .child(caption("驱动", cx))
                    .child(drive_tabs),
            )
            .child(div().flex_1())
            .child(
                Button::new("matrix-run")
                    .primary()
                    .small()
                    .icon(run_icon)
                    .label(run_label)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_run(cx))),
            )
            .child(
                Button::new("matrix-reset")
                    .secondary()
                    .small()
                    .icon(IconName::RotateCw)
                    .label("重置")
                    .on_click(cx.listener(|this, _, _, cx| this.reset_run(cx))),
            )
            .child(
                Button::new("matrix-export")
                    .secondary()
                    .small()
                    .icon(IconName::ArrowDown)
                    .label("导出 JSON")
                    .on_click(cx.listener(|this, _, _, cx| this.export_report(cx))),
            )
            .into_any_element()
    }

    fn render_cell(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let cell = &self.cells[index];
        let price_text = format_price(cell.last_price, data::price_decimals(cell.last_price));
        let change = cell.last_price - cell.previous_close;
        let pct = if cell.previous_close > 0.0 {
            change / cell.previous_close * 100.0
        } else {
            0.0
        };
        let pct_text = format_signed_percent(pct);
        let pct_color = if pct > 0.0 {
            cx.theme().success
        } else if pct < 0.0 {
            cx.theme().danger
        } else {
            cx.theme().muted_foreground
        };
        let border = cx.theme().border;
        v_flex()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .h_full()
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .overflow_hidden()
            .child(
                h_flex()
                    .flex_none()
                    .h(px(23.))
                    .px(px(7.))
                    .gap(px(5.))
                    .items_center()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .child(cell.code),
                    )
                    .child(
                        div()
                            .px(px(3.))
                            .py(px(1.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(border)
                            .text_size(px(7.))
                            .text_color(cx.theme().muted_foreground)
                            .child(data::period_label(cell.period)),
                    )
                    .child(div().flex_1())
                    .child(div().text_size(px(10.)).child(price_text))
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(pct_color)
                            .child(pct_text),
                    ),
            )
            .child(div().flex_1().min_h(px(0.)).child(cell.chart.clone()))
            .into_any_element()
    }

    fn render_grid(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::with_capacity(self.config.rows);
        for row_index in 0..self.config.rows {
            let mut row_children = Vec::with_capacity(self.config.cols);
            for col_index in 0..self.config.cols {
                let index = row_index * self.config.cols + col_index;
                if index < self.cells.len() {
                    row_children.push(self.render_cell(index, cx));
                }
            }
            rows.push(
                h_flex()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .gap(px(6.))
                    .children(row_children),
            );
        }
        v_flex()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .px(px(14.))
            .gap(px(6.))
            .children(rows)
            .into_any_element()
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let success = cx.theme().success;
        let foreground = cx.theme().foreground;
        let left = format!(
            "{}×{} · 每格 {} 根 · {} · {}",
            self.config.rows,
            self.config.cols,
            format_count(self.config.bars as u64),
            self.config.profile.label(),
            self.config.dimension.label()
        );
        let (notice_text, notice_color) = match &self.notice {
            Some(notice) => (
                notice.text.clone(),
                if notice.success { success } else { danger },
            ),
            None => match (&self.last_error, self.phase) {
                (Some(error), _) => (error.clone(), danger),
                (None, Phase::Complete) => ("采样完成 · 可导出 JSON 报告".to_string(), success),
                _ => ("合成行情 · 离线 · GPUI + gpui-kit".to_string(), muted),
            },
        };
        h_flex()
            .flex_none()
            .h(px(24.))
            .mx(px(14.))
            .gap(px(10.))
            .items_center()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(div().text_size(px(9.)).text_color(muted).child(left))
            .children(
                if self.config.profile != MatrixProfile::Light && self.config.cells() > 4 {
                    Some(
                        div()
                            .text_size(px(9.))
                            .text_color(cx.theme().warning)
                            .child("重剖面 × 高密度：图例与窗格标签可能重叠（压力负载）"),
                    )
                } else {
                    None
                },
            )
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(notice_color)
                    .child(notice_text),
            )
            .child(div().flex_1())
            .child(div().text_size(px(9.)).text_color(muted).child(format!(
                "窗口 {}×{} @{}x · {}",
                self.window_dims.0 as i32,
                self.window_dims.1 as i32,
                format_scale(self.window_dims.2),
                if cfg!(debug_assertions) {
                    "debug"
                } else {
                    "release"
                }
            )))
            .child(div().w(px(4.)).child(div().size(px(1.)).bg(foreground)))
            .into_any_element()
    }
}

impl Render for MatrixView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drive_frame(window, cx);
        v_flex()
            .size_full()
            .min_h(px(0.))
            .child(self.render_header(cx))
            .child(self.render_hud(cx))
            .child(self.render_controls(cx))
            .child(self.render_grid(cx))
            .child(self.render_footer(cx))
    }
}

// ── small render helpers ─────────────────────────────────────────────────────

fn format_us_as_ms(us: f64) -> String {
    let ms = us / 1000.0;
    if ms >= 100.0 {
        format!("{ms:.0}")
    } else if ms >= 10.0 {
        format!("{ms:.1}")
    } else {
        format!("{ms:.2}")
    }
}

fn format_scale(scale: f32) -> String {
    let text = format!("{scale:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn hud_stat(
    label: &'static str,
    value: String,
    warning: bool,
    muted: impl Into<gpui_kit::Hsla>,
    warning_color: impl Into<gpui_kit::Hsla>,
    foreground: impl Into<gpui_kit::Hsla>,
) -> AnyElement {
    let muted: gpui_kit::Hsla = muted.into();
    let warning_color: gpui_kit::Hsla = warning_color.into();
    let foreground: gpui_kit::Hsla = foreground.into();
    let value_color = if warning { warning_color } else { foreground };
    v_flex()
        .gap(px(2.))
        .child(div().text_size(px(8.)).text_color(muted).child(label))
        .child(
            div()
                .text_size(px(17.))
                .text_color(value_color)
                .child(value),
        )
        .into_any_element()
}

fn legend_chip(
    label: &'static str,
    value: &str,
    color: impl Into<gpui_kit::Hsla>,
    muted: impl Into<gpui_kit::Hsla>,
    foreground: impl Into<gpui_kit::Hsla>,
) -> AnyElement {
    let color: gpui_kit::Hsla = color.into();
    let muted: gpui_kit::Hsla = muted.into();
    let foreground: gpui_kit::Hsla = foreground.into();
    h_flex()
        .gap(px(3.))
        .items_center()
        .child(div().size(px(5.)).rounded(px(1.)).bg(color))
        .child(div().text_size(px(8.5)).text_color(muted).child(label))
        .child(
            div()
                .text_size(px(8.5))
                .text_color(foreground)
                .child(value.to_string()),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_agreed_primary_workload() {
        let config = MatrixConfig::default();
        assert_eq!((config.rows, config.cols), (4, 4));
        assert_eq!(config.bars, 20_000);
        assert_eq!(config.profile, MatrixProfile::Light);
        assert_eq!(config.drive, MatrixDrive::Pulse);
        assert_eq!(config.dimension, MatrixDimension::Symbols);
        assert_eq!(config.total_bars(), 320_000);
    }

    #[test]
    fn bench_spec_round_trips_and_rejects_invalid() {
        let config = MatrixConfig::default();
        assert_eq!(
            MatrixConfig::parse_spec(&config.spec_string()),
            Some(config)
        );
        let custom = MatrixConfig::parse_spec("1x1:20000:light:pulse:symbols");
        assert_eq!(custom.map(|config| config.cells()), Some(1));
        assert!(MatrixConfig::parse_spec("7x7:20000:light:pulse:symbols").is_none());
        assert!(MatrixConfig::parse_spec("4x4:123:light:pulse:symbols").is_none());
        assert!(MatrixConfig::parse_spec("4x4:20000:bogus:pulse:symbols").is_none());
    }

    #[test]
    fn cell_spec_covers_symbols_periods_and_the_cross_product() {
        let symbols = MatrixConfig::default();
        let (symbol, period) = symbols.cell_spec(15);
        assert_eq!(data::matrix_symbol_code(symbol), "APEX");
        assert_eq!(period, Period::Min1);
        let periods = MatrixConfig {
            dimension: MatrixDimension::Periods,
            ..symbols
        };
        assert_eq!(periods.cell_spec(1).1, Period::Min5);
        let mixed = MatrixConfig {
            dimension: MatrixDimension::SymbolPeriod,
            ..symbols
        };
        assert_eq!(mixed.cell_spec(5), (1, Period::Min5));
        assert_eq!(mixed.cell_spec(15), (3, Period::Min30));
    }

    #[test]
    fn light_profile_is_one_pane_with_one_ma() {
        let config = cell_chart_config(MatrixProfile::Light);
        assert_eq!(config.layout.panes.len(), 1);
        assert_eq!(config.indicators.len(), 1);
        assert!(config.overlay_toolbar == false);
        assert!(config.show_last_price_line);
        assert_eq!(config.layout.panes[0].indicators.len(), 1);
    }

    #[test]
    fn us_formatting_uses_ms_in_a_hud_friendly_band() {
        assert_eq!(format_us_as_ms(4_820.0), "4.82");
        assert_eq!(format_us_as_ms(16_700.0), "16.7");
        assert_eq!(format_us_as_ms(123_000.0), "123");
        assert_eq!(format_scale(2.0), "2");
    }
}
