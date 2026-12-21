//! Web 性能矩阵：多个独立 KLineChartView 共用浏览器 rAF 帧循环，并展示
//! 真实的 FrameStats 与 CPU 侧耗时分布。
//!
//! 这里记录的是主线程回调节拍和图表独占阶段工作，不宣称屏幕实际 FPS。
//! 口径与 desktop 的矩阵共享纯统计模块，但默认负载、环境字段和健康判定是 Web 专属。

use std::cell::Cell;
use std::rc::Rc;

use web_time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement, Render, Window, div, px,
    rgb,
};
use gpui_platform::WebBackendPreference;
use klinegp::{
    ChartConfig, ChartLayout, ChartStyle, DisplayOptions, FrameStats, IndicatorBinding,
    IndicatorId, IndicatorKey, KLineChartView, Locale, PaneId, Period, Theme as ChartTheme,
    Viewport, clamp_viewport,
};
use klinegp_preview_data as data;
use klinegp_preview_data::matrix_metrics::{
    Dist, FrameSample, MatrixSummary, SAMPLE_FRAMES, TARGET_FRAME_MS, WARMUP_FRAMES, distribution,
    summarize,
};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use crate::preview::{
    IndicatorSelection, action_button, build_layout_and_indicators, format_count, format_price,
    format_signed_percent, localized, tab_button,
};

const MATRIX_BG: u32 = 0x0a0e14;
const MATRIX_PANEL: u32 = 0x0c1118;
const MATRIX_SURFACE: u32 = 0x101924;
const MATRIX_BORDER: u32 = 0x1f2b3a;
const MATRIX_TEXT: u32 = 0xe6edf3;
const MATRIX_MUTED: u32 = 0x8b98a9;
const MATRIX_SUBTLE: u32 = 0x6f8097;
const MATRIX_GREEN: u32 = 0x3fb950;
const MATRIX_AMBER: u32 = 0xe3b341;
const MATRIX_RED: u32 = 0xf85149;

/// 首版 Web 只开放到 4×4，避免 5×5/6×6 在 720p 画布中既不可读又难停表。
pub(crate) const GRID_PRESETS: [usize; 4] = [1, 2, 3, 4];
pub(crate) const BAR_PRESETS: [usize; 3] = [2_000, 20_000, 100_000];
/// 负载预算：320,000 根（4×4×20,000）可跑，400,000 根以内允许 100k 预设；
/// 因此 3×3×100,000 和 4×4×100,000 会在 UI 中被拒绝，而不是把页面压死。
pub(crate) const MAX_TOTAL_BARS: u64 = 400_000;
const MAX_GRID: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MatrixProfile {
    Light,
    Standard,
    Analysis,
}

impl MatrixProfile {
    const ALL: [Self; 3] = [Self::Light, Self::Standard, Self::Analysis];

    fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::Light => localized(locale, "Light", "轻量"),
            Self::Standard => localized(locale, "Standard", "标准"),
            Self::Analysis => localized(locale, "Analysis", "分析"),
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

    fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::Pulse => localized(locale, "Pulse", "同步脉冲"),
            Self::Pan => localized(locale, "Auto pan", "自动平移"),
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

    fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::Symbols => localized(locale, "Symbols", "多标的"),
            Self::Periods => localized(locale, "Periods", "多周期"),
            Self::SymbolPeriod => localized(locale, "Symbol × Period", "标的×周期"),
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
        // 首屏不自动开跑，也不直接压满主线程；4×4×20,000 仍可显式选择。
        Self {
            rows: 2,
            cols: 2,
            bars: 20_000,
            profile: MatrixProfile::Light,
            dimension: MatrixDimension::Symbols,
            drive: MatrixDrive::Pulse,
        }
    }
}

impl MatrixConfig {
    fn cells(self) -> usize {
        self.rows.saturating_mul(self.cols)
    }

    fn total_bars(self) -> u64 {
        self.cells() as u64 * self.bars as u64
    }

    fn validate(self) -> bool {
        (1..=MAX_GRID).contains(&self.rows)
            && (1..=MAX_GRID).contains(&self.cols)
            && BAR_PRESETS.contains(&self.bars)
            && self.total_bars() <= MAX_TOTAL_BARS
    }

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

    fn parse_spec(spec: &str) -> Option<Self> {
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
            drive,
            dimension,
        };
        config.validate().then_some(config)
    }

    fn export_filename(self) -> String {
        format!(
            "klinegp-web-matrix-{}x{}-{}-{}-{}-{}.json",
            self.rows,
            self.cols,
            self.bars,
            self.profile.key(),
            self.drive.key(),
            self.dimension.key()
        )
    }
}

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
struct Notice {
    text: String,
    success: bool,
}

struct MatrixCell {
    period: Period,
    code: &'static str,
    chart: Entity<KLineChartView>,
    feed: data::TickFeed,
    last_price: f64,
    previous_close: f64,
}

#[derive(Clone)]
struct BrowserInfo {
    user_agent: String,
    hardware_concurrency: f64,
    inner_width: f64,
    inner_height: f64,
    device_pixel_ratio: f64,
    requested_backend: &'static str,
    actual_backend: &'static str,
}

fn current_browser_info() -> BrowserInfo {
    let (mut info, window) = (
        BrowserInfo {
            user_agent: String::new(),
            hardware_concurrency: 0.0,
            inner_width: 0.0,
            inner_height: 0.0,
            device_pixel_ratio: 1.0,
            requested_backend: requested_backend_key(),
            actual_backend: actual_backend_key(),
        },
        web_sys::window(),
    );
    if let Some(window) = window {
        info.user_agent = window.navigator().user_agent().unwrap_or_default();
        info.hardware_concurrency = window.navigator().hardware_concurrency();
        info.inner_width = window
            .inner_width()
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(0.0);
        info.inner_height = window
            .inner_height()
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(0.0);
        info.device_pixel_ratio = window.device_pixel_ratio();
    }
    info
}

fn requested_backend_key() -> &'static str {
    match crate::requested_backend() {
        WebBackendPreference::Auto => "auto",
        WebBackendPreference::WebGpu => "webgpu",
        WebBackendPreference::WebGl => "webgl",
    }
}

/// Reading the context type does not switch a canvas that already has a context.
/// It lets the report distinguish an Auto run that actually fell back to WebGL2.
fn actual_backend_key() -> &'static str {
    let Some(canvas) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.query_selector("canvas").ok().flatten())
        .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok())
    else {
        return "unknown";
    };
    if canvas.get_context("webgpu").ok().flatten().is_some() {
        "webgpu"
    } else if canvas.get_context("webgl2").ok().flatten().is_some() {
        "webgl2"
    } else {
        "unknown"
    }
}

fn browser_hidden() -> bool {
    web_sys::window()
        .and_then(|window| window.document())
        .map(|document| document.hidden())
        .unwrap_or(false)
}

fn mutation_observer_counter() -> (Rc<Cell<u32>>, Option<Closure<dyn FnMut()>>) {
    let counter = Rc::new(Cell::new(0_u32));
    let observed = Rc::clone(&counter);
    let listener = Closure::<dyn FnMut()>::new(move || {
        observed.set(observed.get().wrapping_add(1));
    });
    let attached = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| {
            document
                .add_event_listener_with_callback(
                    "visibilitychange",
                    listener.as_ref().unchecked_ref(),
                )
                .ok()
        })
        .is_some();
    (counter, attached.then_some(listener))
}

fn search_param(key: &str) -> Option<String> {
    let search = web_sys::window()?
        .location()
        .search()
        .ok()?
        .trim_start_matches('?')
        .to_string();
    for pair in search.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if name == key {
            return Some(value.to_string());
        }
    }
    None
}

pub(crate) fn url_requests_matrix() -> bool {
    search_param("matrix").as_deref() == Some("1")
}

fn cell_chart_config(profile: MatrixProfile, locale: Locale) -> ChartConfig {
    let mut config = ChartConfig::default();
    config.locale = locale;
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
            // 与 desktop 矩阵一致：标准 = 主图 MA 组 + VOL，不启用 MACD/RSI。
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

pub(crate) struct MatrixView {
    config: MatrixConfig,
    locale: Locale,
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
    auto_download: bool,
    last_error: Option<String>,
    notice: Option<Notice>,
    window_dims: (f64, f64, f32),
    run_dims: Option<(f64, f64, f32)>,
    visibility_events: Rc<Cell<u32>>,
    seen_visibility_events: u32,
    visibility_listener: Option<Closure<dyn FnMut()>>,
    browser: BrowserInfo,
}

impl Drop for MatrixView {
    fn drop(&mut self) {
        if let Some(listener) = &self.visibility_listener {
            if let Some(document) = web_sys::window().and_then(|window| window.document()) {
                let _ = document.remove_event_listener_with_callback(
                    "visibilitychange",
                    listener.as_ref().unchecked_ref(),
                );
            }
        }
    }
}

impl MatrixView {
    pub(crate) fn new(locale: Locale, light_theme: bool, cx: &mut Context<Self>) -> Self {
        Self::with(
            MatrixConfig::default(),
            locale,
            light_theme,
            false,
            false,
            cx,
        )
    }

    pub(crate) fn new_from_url(locale: Locale, light_theme: bool, cx: &mut Context<Self>) -> Self {
        let config = search_param("spec")
            .and_then(|value| MatrixConfig::parse_spec(&value))
            .unwrap_or_default();
        let auto_start = search_param("autorun").as_deref() == Some("1");
        let auto_download = search_param("download").as_deref() == Some("1");
        Self::with(config, locale, light_theme, auto_start, auto_download, cx)
    }

    fn with(
        config: MatrixConfig,
        locale: Locale,
        light_theme: bool,
        auto_start: bool,
        auto_download: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let (visibility_events, visibility_listener) = mutation_observer_counter();
        let mut view = Self {
            config,
            locale,
            light_theme,
            cells: Vec::new(),
            phase: Phase::Ready,
            paused_from: Phase::Ready,
            warmup_left: WARMUP_FRAMES,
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
            auto_download,
            last_error: None,
            notice: None,
            window_dims: (0.0, 0.0, 1.0),
            run_dims: None,
            visibility_events,
            seen_visibility_events: 0,
            visibility_listener,
            browser: current_browser_info(),
        };
        view.seen_visibility_events = view.visibility_events.get();
        match Self::build_cells(config, locale, light_theme, cx) {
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
        view.refresh_title();
        view
    }

    fn build_cells(
        config: MatrixConfig,
        locale: Locale,
        light_theme: bool,
        cx: &mut Context<Self>,
    ) -> Result<Vec<MatrixCell>, String> {
        let chart_config = cell_chart_config(config.profile, locale);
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
        self.run_dims = None;
    }

    fn stop_clock(&mut self) {
        self.callback_armed = false;
        self.step_pending = false;
        self.last_callback_at = None;
    }

    fn reset_to_ready(&mut self, cx: &mut Context<Self>) {
        self.stop_clock();
        self.phase = Phase::Ready;
        self.paused_from = Phase::Ready;
        self.last_error = None;
        self.notice = None;
        self.auto_start = false;
        match Self::build_cells(self.config, self.locale, self.light_theme, cx) {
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
        self.refresh_title();
        cx.notify();
    }

    fn interrupt_run(&mut self, message: String, cx: &mut Context<Self>) {
        self.stop_clock();
        self.clear_run();
        self.phase = Phase::Ready;
        self.paused_from = Phase::Ready;
        self.last_error = None;
        self.notice = Some(Notice {
            text: message,
            success: false,
        });
        self.refresh_title();
        cx.notify();
    }

    fn set_config(&mut self, config: MatrixConfig, cx: &mut Context<Self>) {
        if !config.validate() || self.config == config {
            return;
        }
        self.config = config;
        self.auto_download = false;
        self.reset_to_ready(cx);
    }

    fn start_sampling(&mut self, cx: &mut Context<Self>) {
        if browser_hidden() {
            self.notice = Some(Notice {
                text: localized(
                    self.locale,
                    "Keep this tab visible before starting a run.",
                    "请保持此标签页可见后再开始采样。",
                )
                .to_string(),
                success: false,
            });
            self.auto_start = false;
            cx.notify();
            return;
        }
        self.auto_start = false;
        self.stop_clock();
        match Self::build_cells(self.config, self.locale, self.light_theme, cx) {
            Ok(cells) => {
                self.cells = cells;
                self.clear_run();
                self.phase = Phase::Warmup;
                self.paused_from = Phase::Warmup;
                self.last_error = None;
                self.notice = None;
                self.step_pending = true;
                self.callback_armed = false;
                self.seen_visibility_events = self.visibility_events.get();
                self.browser = current_browser_info();
                self.refresh_title();
                cx.notify();
            }
            Err(error) => {
                self.phase = Phase::Failed;
                self.last_error = Some(error);
                self.refresh_title();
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
            self.refresh_title();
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
                self.seen_visibility_events = self.visibility_events.get();
                self.refresh_title();
                cx.notify();
            }
        }
    }

    fn toggle_run(&mut self, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Ready | Phase::Complete | Phase::Failed => self.start_sampling(cx),
            Phase::Warmup | Phase::Sampling => self.pause_sampling(cx),
            Phase::Paused => self.resume_sampling(cx),
        }
    }

    fn reset_run(&mut self, cx: &mut Context<Self>) {
        self.reset_to_ready(cx);
    }

    pub(crate) fn pause_for_hide(&mut self, cx: &mut Context<Self>) {
        self.auto_start = false;
        if self.phase.active() {
            self.pause_sampling(cx);
        } else {
            self.stop_clock();
        }
    }

    pub(crate) fn on_show(&mut self, cx: &mut Context<Self>) {
        self.seen_visibility_events = self.visibility_events.get();
        self.refresh_title();
        cx.notify();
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

    pub(crate) fn set_locale(&mut self, locale: Locale, cx: &mut Context<Self>) {
        if self.locale == locale {
            return;
        }
        self.locale = locale;
        if self.phase.active() {
            self.stop_clock();
            self.clear_run();
            self.phase = Phase::Ready;
            self.paused_from = Phase::Ready;
            self.notice = Some(Notice {
                text: localized(
                    locale,
                    "Language changed; run reset.",
                    "语言已切换，当前运行已重置。",
                )
                .to_string(),
                success: false,
            });
        }
        for cell in &mut self.cells {
            cell.chart.update(cx, |chart, cx| {
                let _ = chart.set_locale(locale, cx);
            });
        }
        self.refresh_title();
        cx.notify();
    }

    fn reject_load(&mut self, cx: &mut Context<Self>) {
        let text = if self.locale == Locale::EnUs {
            format!(
                "Load exceeds the {} bar budget; lower the grid or bars per cell.",
                format_count(MAX_TOTAL_BARS)
            )
        } else {
            format!(
                "负载超过 {} 根上限，请降低网格或每格根数。",
                format_count(MAX_TOTAL_BARS)
            )
        };
        self.notice = Some(Notice {
            text,
            success: false,
        });
        cx.notify();
    }

    fn set_grid_preset(&mut self, preset_index: usize, cx: &mut Context<Self>) {
        let Some(size) = GRID_PRESETS.get(preset_index).copied() else {
            return;
        };
        let mut config = self.config;
        config.rows = size;
        config.cols = size;
        if !config.validate() {
            self.reject_load(cx);
            return;
        }
        self.set_config(config, cx);
    }

    fn set_bars_preset(&mut self, preset_index: usize, cx: &mut Context<Self>) {
        let Some(bars) = BAR_PRESETS.get(preset_index).copied() else {
            return;
        };
        let mut config = self.config;
        config.bars = bars;
        if !config.validate() {
            self.reject_load(cx);
            return;
        }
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

    fn apply_step(&mut self, cx: &mut Context<Self>) {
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
    }

    fn fail(&mut self, message: String, cx: &mut Context<Self>) {
        self.phase = Phase::Failed;
        self.last_error = Some(message);
        self.stop_clock();
        self.refresh_title();
        cx.notify();
    }

    fn after_frame(&mut self, cx: &mut Context<Self>) {
        self.callback_armed = false;
        if !self.phase.active() {
            return;
        }
        let observed_events = self.visibility_events.get();
        if observed_events != self.seen_visibility_events {
            self.seen_visibility_events = observed_events;
            self.interrupt_run(
                localized(
                    self.locale,
                    "Page visibility changed; run reset. Keep the tab visible while sampling.",
                    "页面可见性发生变化，运行已重置；采样期间请保持标签页可见。",
                )
                .to_string(),
                cx,
            );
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

        if let Some(first) = stats.first() {
            let dims = (first.width, first.height, first.scale_factor);
            if self.phase == Phase::Warmup {
                // Layout and font rasterization may still settle after the first frame.
                // Warm-up only tracks the baseline; sampling requires stable dimensions.
                self.run_dims = Some(dims);
            } else {
                match self.run_dims {
                    None => self.run_dims = Some(dims),
                    Some(previous) => {
                        if (previous.0 - dims.0).abs() > 0.5
                            || (previous.1 - dims.1).abs() > 0.5
                            || (previous.2 - dims.2).abs() > 0.01
                        {
                            self.interrupt_run(
                            localized(
                                self.locale,
                                "Viewport or DPR changed; run reset. Keep the window size fixed.",
                                "视口或 DPR 发生变化，运行已重置；采样期间请保持窗口尺寸不变。",
                            )
                            .to_string(),
                            cx,
                        );
                            return;
                        }
                    }
                }
            }
            self.window_dims = dims;
        }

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

        if !advanced {
            self.invalid_frames += 1;
            if self.invalid_frames > 240 {
                self.fail(
                    localized(
                        self.locale,
                        "frame_index did not advance for every cell",
                        "并非所有格子的 frame_index 都逐帧推进",
                    )
                    .to_string(),
                    cx,
                );
                return;
            }
        } else if self.warmup_left > 0 {
            self.warmup_left -= 1;
            if self.warmup_left == 0 {
                self.phase = Phase::Sampling;
                self.refresh_title();
            }
        } else if let Some(interval) = interval_ms {
            let n = stats.len() as u32;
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
                self.refresh_title();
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
        self.refresh_title();
        if self.auto_download {
            self.auto_download = false;
            self.export_report(cx);
        } else {
            cx.notify();
        }
    }

    fn refresh_title(&self) {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let title = if self.locale == Locale::EnUs {
            match self.phase {
                Phase::Ready => "KLineGP · matrix ready".to_string(),
                Phase::Warmup => format!(
                    "KLineGP · matrix warm-up {}/{}",
                    WARMUP_FRAMES - self.warmup_left,
                    WARMUP_FRAMES
                ),
                Phase::Sampling => format!(
                    "KLineGP · matrix sampling {}/{}",
                    self.samples.len(),
                    SAMPLE_FRAMES
                ),
                Phase::Paused => format!(
                    "KLineGP · matrix paused {}/{}",
                    self.samples.len(),
                    SAMPLE_FRAMES
                ),
                Phase::Complete => "KLineGP · matrix complete".to_string(),
                Phase::Failed => "KLineGP · matrix failed".to_string(),
            }
        } else {
            match self.phase {
                Phase::Ready => "KLineGP · 性能矩阵就绪".to_string(),
                Phase::Warmup => format!(
                    "KLineGP · 性能矩阵预热 {}/{}",
                    WARMUP_FRAMES - self.warmup_left,
                    WARMUP_FRAMES
                ),
                Phase::Sampling => format!(
                    "KLineGP · 性能矩阵采样 {}/{}",
                    self.samples.len(),
                    SAMPLE_FRAMES
                ),
                Phase::Paused => format!(
                    "KLineGP · 性能矩阵已暂停 {}/{}",
                    self.samples.len(),
                    SAMPLE_FRAMES
                ),
                Phase::Complete => "KLineGP · 性能矩阵完成".to_string(),
                Phase::Failed => "KLineGP · 性能矩阵失败".to_string(),
            }
        };
        document.set_title(&title);
    }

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
        let report = serde_json::json!({
            "schema": "klinegp.web_matrix.v1",
            "created_unix_ms": js_sys::Date::now() as u64,
            "complete": summary.complete,
            "warmup_frames": WARMUP_FRAMES,
            "warmup_frames_completed": summary.warmup_frames,
            "sample_frames": SAMPLE_FRAMES,
            "sample_count": summary.count,
            "invalid_frames": summary.invalid_frames,
            "definitions": {
                "callback_interval_ms": "wall time between successive after-paint requestAnimationFrame callbacks on the browser main thread; not display refresh FPS",
                "callback_rate_hz": "sample_count / (sum(interval_ms) / 1000); average callback cadence, not measured display FPS",
                "chart_work_us": "per frame, sum over charts of (scene_build_us + scene_shape_us + paint_us); exclusive chart stages, excludes host shell/HUD, GPUI element layout, present and GPU",
                "span_sum_us": "per frame, sum over charts of FrameStats.frame_work_us (each chart's render-entry to paint-end span); spans overlap between sibling charts and are NOT additive CPU time; diagnostic only",
                "long_frame": "interval_ms > 20 ms (1.2 x 1000/60); 60 Hz is a reference label, not a hardware refresh-rate probe",
                "percentile": "nearest-rank: sorted[ceil(p*n)-1]",
                "health": "none: this Web demo does not apply desktop's fixed-60 Hz pass/warn gates and does not compare with native results"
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
                "inner_width": self.browser.inner_width,
                "inner_height": self.browser.inner_height,
                "device_pixel_ratio": self.browser.device_pixel_ratio,
            },
            "environment": {
                "platform": "web",
                "build": if cfg!(debug_assertions) { "debug" } else { "release" },
                "gpui": "0.3.0",
                "klinegp": env!("CARGO_PKG_VERSION"),
                "user_agent": self.browser.user_agent,
                "hardware_concurrency": self.browser.hardware_concurrency,
                "requested_backend": self.browser.requested_backend,
                "actual_backend": self.browser.actual_backend,
            },
            "summary": {
                "callback_rate_hz": summary.mean_fps,
                "target_reference_ms": TARGET_FRAME_MS,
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

    fn download_report(&self, text: &str, filename: &str) -> Result<(), String> {
        let window = web_sys::window().ok_or_else(|| "window unavailable".to_string())?;
        let document = window
            .document()
            .ok_or_else(|| "document unavailable".to_string())?;
        let parts = js_sys::Array::new();
        parts.push(&JsValue::from_str(text));
        let options = web_sys::BlobPropertyBag::new();
        options.set_type("application/json;charset=utf-8");
        let blob = web_sys::Blob::new_with_str_sequence_and_options(parts.as_ref(), &options)
            .map_err(|error| format!("blob: {error:?}"))?;
        let url = web_sys::Url::create_object_url_with_blob(&blob)
            .map_err(|error| format!("object URL: {error:?}"))?;
        let anchor = document
            .create_element("a")
            .ok()
            .and_then(|element| element.dyn_into::<web_sys::HtmlAnchorElement>().ok())
            .ok_or_else(|| "download anchor unavailable".to_string())?;
        anchor.set_href(&url);
        anchor.set_download(filename);
        anchor.click();
        let _ = web_sys::Url::revoke_object_url(&url);
        Ok(())
    }

    fn export_report(&mut self, cx: &mut Context<Self>) {
        if self.samples.is_empty() {
            self.notice = Some(Notice {
                text: localized(
                    self.locale,
                    "No samples to export yet.",
                    "暂无可导出的样本。",
                )
                .to_string(),
                success: false,
            });
            cx.notify();
            return;
        }
        let text = self.report_json();
        let filename = self.config.export_filename();
        match self.download_report(&text, &filename) {
            Ok(()) => {
                self.notice = Some(Notice {
                    text: format!(
                        "{} {filename}",
                        localized(self.locale, "Downloaded", "已导出")
                    ),
                    success: true,
                });
            }
            Err(error) => {
                self.notice = Some(Notice {
                    text: format!(
                        "{}: {error}",
                        localized(self.locale, "Export failed", "导出失败")
                    ),
                    success: false,
                });
            }
        }
        cx.notify();
    }

    fn drive_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.auto_start {
            if browser_hidden() {
                if !self.callback_armed {
                    self.callback_armed = true;
                    cx.on_next_frame(window, |this, _window, cx| {
                        this.callback_armed = false;
                        if this.auto_start {
                            cx.notify();
                        }
                    });
                }
                return;
            }
            self.start_sampling(cx);
        }
        if let Some(cell) = self.cells.first() {
            let stats = cell.chart.read(cx).frame_stats();
            if stats.width > 0.0 && stats.height > 0.0 {
                self.window_dims = (stats.width, stats.height, stats.scale_factor);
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
}

fn format_ms_from_us(value_us: f64) -> String {
    format!("{:.2} ms", value_us / 1000.0)
}

fn bars_label(bars: usize) -> String {
    match bars {
        2_000 => "2k".to_string(),
        20_000 => "20k".to_string(),
        100_000 => "100k".to_string(),
        other => format_count(other as u64),
    }
}

fn hud_card() -> gpui::Div {
    div()
        .flex_1()
        .min_w(px(0.))
        .h(px(82.))
        .flex()
        .flex_col()
        .justify_between()
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(rgb(MATRIX_SURFACE))
        .border_1()
        .border_color(rgb(MATRIX_BORDER))
}

fn control_group(label: String, buttons: Vec<gpui::Stateful<gpui::Div>>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(9.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(MATRIX_SUBTLE))
                .child(label),
        )
        .child(div().flex().items_center().gap(px(2.)).children(buttons))
}

impl MatrixView {
    fn phase_caption(&self) -> String {
        let en = self.locale == Locale::EnUs;
        match self.phase {
            Phase::Ready => localized(self.locale, "Ready", "就绪").to_string(),
            Phase::Warmup => {
                let done = WARMUP_FRAMES - self.warmup_left;
                if en {
                    format!("Warm-up {done}/{WARMUP_FRAMES}")
                } else {
                    format!("预热 {done}/{WARMUP_FRAMES}")
                }
            }
            Phase::Sampling => {
                if en {
                    format!("Sampling {}/{SAMPLE_FRAMES}", self.samples.len())
                } else {
                    format!("采样 {}/{SAMPLE_FRAMES}", self.samples.len())
                }
            }
            Phase::Paused => {
                if en {
                    format!("Paused {}/{SAMPLE_FRAMES}", self.samples.len())
                } else {
                    format!("已暂停 {}/{}", self.samples.len(), SAMPLE_FRAMES)
                }
            }
            Phase::Complete => {
                if en {
                    format!("Complete {SAMPLE_FRAMES}/{SAMPLE_FRAMES}")
                } else {
                    format!("完成 {SAMPLE_FRAMES}/{SAMPLE_FRAMES}")
                }
            }
            Phase::Failed => {
                if en {
                    "Failed".to_string()
                } else {
                    "失败".to_string()
                }
            }
        }
    }

    fn phase_color(&self) -> u32 {
        match self.phase {
            Phase::Ready => MATRIX_MUTED,
            Phase::Warmup | Phase::Paused => MATRIX_AMBER,
            Phase::Sampling | Phase::Complete => MATRIX_GREEN,
            Phase::Failed => MATRIX_RED,
        }
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let run_label = match self.phase {
            Phase::Ready | Phase::Complete | Phase::Failed => {
                localized(self.locale, "Start sampling", "开始采样")
            }
            Phase::Warmup | Phase::Sampling => localized(self.locale, "Pause", "暂停"),
            Phase::Paused => localized(self.locale, "Resume", "继续"),
        };
        let run = action_button("matrix-toggle-run", run_label, self.phase.active())
            .on_click(cx.listener(|view, _, _, cx| view.toggle_run(cx)));
        let reset = action_button(
            "matrix-reset",
            localized(self.locale, "Reset", "重置"),
            false,
        )
        .on_click(cx.listener(|view, _, _, cx| view.reset_run(cx)));
        let export = action_button(
            "matrix-export-json",
            localized(self.locale, "Export JSON", "导出 JSON"),
            false,
        )
        .on_click(cx.listener(|view, _, _, cx| view.export_report(cx)));
        div()
            .flex_none()
            .h(px(40.))
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .px(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(MATRIX_TEXT))
                            .child(localized(self.locale, "Performance matrix", "性能矩阵")),
                    )
                    .child(
                        div()
                            .h(px(20.))
                            .px(px(7.))
                            .flex()
                            .items_center()
                            .rounded(px(5.))
                            .bg(rgb(0x122033))
                            .border_1()
                            .border_color(rgb(0x24405f))
                            .text_size(px(9.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0x9fc3ef))
                            .child(localized(self.locale, "WEB · LOCAL ONLY", "WEB · 本机实测")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .child(
                                div()
                                    .size(px(7.))
                                    .rounded(px(999.))
                                    .bg(rgb(self.phase_color())),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(0xb5c2d3))
                                    .child(self.phase_caption()),
                            ),
                    )
                    .child(run)
                    .child(reset)
                    .child(export),
            )
            .into_any_element()
    }

    fn render_hud(&self) -> AnyElement {
        let s = &self.summary;
        let has = s.count > 0;
        let dash = || "—".to_string();
        let number = |value: f64, digits: usize| -> String {
            if has {
                format!("{value:.digits$}")
            } else {
                dash()
            }
        };
        let ms = |value_us: f64| -> String {
            if has {
                format_ms_from_us(value_us)
            } else {
                dash()
            }
        };
        let rate = number(s.mean_fps, 1);
        let zh = self.locale != Locale::EnUs;
        let interval_label = if zh { "间隔" } else { "interval" };
        let interval_line = if has {
            format!(
                "{interval_label} P50 {:.1} · P95 {:.1} · P99 {:.1} ms",
                s.interval.p50, s.interval.p95, s.interval.p99
            )
        } else {
            format!("{interval_label} P50 — · P95 — · P99 — ms")
        };
        let reference_note = localized(self.locale, "60 Hz reference only", "仅作 60 Hz 参考");
        let long_line = if has {
            format!(
                ">20 ms: {} · {:.1}% · {reference_note}",
                s.long_frames, s.long_frame_pct
            )
        } else {
            format!(">20 ms: — · {reference_note}")
        };
        let work_p95 = ms(s.work.p95);
        let work_line = if has {
            format!(
                "P50 {} · P99 {}",
                format_ms_from_us(s.work.p50),
                format_ms_from_us(s.work.p99)
            )
        } else {
            "P50 — · P99 —".to_string()
        };
        let (scene_label, shape_label, paint_label) = if zh {
            ("构建", "整形", "绘制")
        } else {
            ("scene", "shape", "paint")
        };
        let breakdown = if has {
            format!(
                "{scene_label} {} · {shape_label} {} · {paint_label} {}",
                format_ms_from_us(s.scene.p95),
                format_ms_from_us(s.shape.p95),
                format_ms_from_us(s.paint.p95)
            )
        } else {
            format!("{scene_label} — · {shape_label} — · {paint_label} —")
        };
        let hit_rate = if has {
            format!("{:.1}%", s.hit_rate * 100.0)
        } else {
            dash()
        };
        let slow_label = localized(self.locale, "slowest cell P95", "最慢格 P95");
        let tick_label = localized(self.locale, "ticks", "tick");
        let slow_line = if has {
            format!(
                "{slow_label} {} · {tick_label} {:.0}/s",
                format_ms_from_us(s.slowest_chart_p95_us),
                s.tick_rate
            )
        } else {
            format!("{slow_label} — · {tick_label} —")
        };
        let axis_line = format!(
            "{} {} {} · {} {} · {} {}",
            localized(self.locale, "axis overlaps", "轴重叠"),
            if has { s.axis_overlap_frames } else { 0 },
            localized(self.locale, "frames", "帧"),
            localized(self.locale, "overflows", "溢出"),
            if has { s.axis_overflows } else { 0 },
            localized(self.locale, "invalid", "无效帧"),
            self.invalid_frames
        );
        div()
            .flex_none()
            .w_full()
            .h(px(92.))
            .flex()
            .gap(px(8.))
            .px(px(14.))
            .pb(px(8.))
            .child(
                hud_card()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(MATRIX_MUTED))
                                    .child(localized(self.locale, "CALLBACK CADENCE", "回调节拍")),
                            )
                            .child(
                                div()
                                    .text_size(px(8.))
                                    .text_color(rgb(MATRIX_SUBTLE))
                                    .child(localized(self.locale, "not display FPS", "非屏幕 FPS")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(5.))
                            .child(
                                div()
                                    .text_size(px(22.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(MATRIX_TEXT))
                                    .child(rate),
                            )
                            .child(
                                div()
                                    .pb(px(2.))
                                    .text_size(px(9.))
                                    .text_color(rgb(MATRIX_MUTED))
                                    .child(localized(self.locale, "callbacks/s", "次回调/秒")),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(rgb(0xb5c2d3))
                            .child(interval_line),
                    )
                    .child(
                        div()
                            .text_size(px(8.))
                            .text_color(rgb(MATRIX_SUBTLE))
                            .child(long_line),
                    ),
            )
            .child(
                hud_card()
                    .child(
                        div()
                            .text_size(px(9.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(MATRIX_MUTED))
                            .child(localized(
                                self.locale,
                                "CHART CPU WORK / FRAME",
                                "每帧图表 CPU 工作",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(5.))
                            .child(
                                div()
                                    .text_size(px(22.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(MATRIX_TEXT))
                                    .child(work_p95),
                            )
                            .child(
                                div()
                                    .pb(px(2.))
                                    .text_size(px(9.))
                                    .text_color(rgb(MATRIX_MUTED))
                                    .child("P95"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(rgb(0xb5c2d3))
                            .child(work_line),
                    )
                    .child(
                        div()
                            .text_size(px(8.))
                            .text_color(rgb(MATRIX_SUBTLE))
                            .child(breakdown),
                    ),
            )
            .child(
                hud_card()
                    .child(
                        div()
                            .text_size(px(9.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(MATRIX_MUTED))
                            .child(localized(
                                self.locale,
                                "RUN, CACHE & LAYOUT",
                                "运行、缓存与布局",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(5.))
                            .child(
                                div()
                                    .text_size(px(22.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(MATRIX_TEXT))
                                    .child(hit_rate),
                            )
                            .child(
                                div()
                                    .pb(px(2.))
                                    .text_size(px(9.))
                                    .text_color(rgb(MATRIX_MUTED))
                                    .child(localized(
                                        self.locale,
                                        "text cache hit",
                                        "文本缓存命中",
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(rgb(0xb5c2d3))
                            .child(slow_line),
                    )
                    .child(
                        div()
                            .text_size(px(8.))
                            .text_color(rgb(MATRIX_SUBTLE))
                            .child(axis_line),
                    ),
            )
            .into_any_element()
    }

    fn render_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let grid = GRID_PRESETS
            .iter()
            .enumerate()
            .map(|(index, size)| {
                tab_button(
                    ("matrix-grid", index),
                    format!("{size}×{size}"),
                    self.config.rows == *size && self.config.cols == *size,
                    6.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_grid_preset(index, cx)))
            })
            .collect::<Vec<_>>();
        let bars = BAR_PRESETS
            .iter()
            .enumerate()
            .map(|(index, value)| {
                tab_button(
                    ("matrix-bars", index),
                    bars_label(*value),
                    self.config.bars == *value,
                    6.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_bars_preset(index, cx)))
            })
            .collect::<Vec<_>>();
        let dimensions = MatrixDimension::ALL
            .iter()
            .enumerate()
            .map(|(index, dimension)| {
                tab_button(
                    ("matrix-dimension", index),
                    dimension.label(self.locale),
                    self.config.dimension == *dimension,
                    6.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_dimension(index, cx)))
            })
            .collect::<Vec<_>>();
        let profiles = MatrixProfile::ALL
            .iter()
            .enumerate()
            .map(|(index, profile)| {
                tab_button(
                    ("matrix-profile", index),
                    profile.label(self.locale),
                    self.config.profile == *profile,
                    6.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_profile(index, cx)))
            })
            .collect::<Vec<_>>();
        let drives = MatrixDrive::ALL
            .iter()
            .enumerate()
            .map(|(index, drive)| {
                tab_button(
                    ("matrix-drive", index),
                    drive.label(self.locale),
                    self.config.drive == *drive,
                    6.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_drive(index, cx)))
            })
            .collect::<Vec<_>>();
        div()
            .flex_none()
            .w_full()
            .h(px(38.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(14.))
            .child(control_group(
                localized(self.locale, "GRID", "网格").to_string(),
                grid,
            ))
            .child(control_group(
                localized(self.locale, "BARS/CELL", "每格根数").to_string(),
                bars,
            ))
            .child(control_group(
                localized(self.locale, "SERIES", "序列").to_string(),
                dimensions,
            ))
            .child(control_group(
                localized(self.locale, "PROFILE", "剖面").to_string(),
                profiles,
            ))
            .child(control_group(
                localized(self.locale, "DRIVE", "驱动").to_string(),
                drives,
            ))
            .into_any_element()
    }

    fn render_cell(&self, index: usize) -> AnyElement {
        let cell = &self.cells[index];
        let price_text = format_price(cell.last_price);
        let pct = if cell.previous_close > 0.0 {
            (cell.last_price - cell.previous_close) / cell.previous_close * 100.0
        } else {
            0.0
        };
        let pct_color = if pct > 0.0 {
            MATRIX_GREEN
        } else if pct < 0.0 {
            MATRIX_RED
        } else {
            MATRIX_MUTED
        };
        div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .h_full()
            .flex()
            .flex_col()
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(MATRIX_BORDER))
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .h(px(22.))
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .px(px(7.))
                    .bg(rgb(0x0d141e))
                    .border_b_1()
                    .border_color(rgb(MATRIX_BORDER))
                    .child(
                        div()
                            .text_size(px(9.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xc6d2e2))
                            .child(cell.code),
                    )
                    .child(
                        div()
                            .px(px(3.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(rgb(0x2a3b50))
                            .text_size(px(7.))
                            .text_color(rgb(MATRIX_MUTED))
                            .child(data::period_label(cell.period)),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(rgb(0xc6d2e2))
                            .child(price_text),
                    )
                    .child(
                        div()
                            .text_size(px(8.))
                            .text_color(rgb(pct_color))
                            .child(format_signed_percent(pct)),
                    ),
            )
            .child(div().flex_1().min_h(px(0.)).child(cell.chart.clone()))
            .into_any_element()
    }

    fn render_grid(&self) -> AnyElement {
        let mut rows = Vec::with_capacity(self.config.rows);
        for row_index in 0..self.config.rows {
            let mut row_children = Vec::with_capacity(self.config.cols);
            for col_index in 0..self.config.cols {
                let index = row_index * self.config.cols + col_index;
                if index < self.cells.len() {
                    row_children.push(self.render_cell(index));
                }
            }
            rows.push(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .flex()
                    .gap(px(6.))
                    .children(row_children),
            );
        }
        div()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(14.))
            .children(rows)
            .into_any_element()
    }

    fn render_footer(&self) -> AnyElement {
        let left = format!(
            "{}×{} · {} {} · {} {} / {} {} · {} · {}",
            self.config.rows,
            self.config.cols,
            format_count(self.config.bars as u64),
            localized(self.locale, "bars/cell", "根/格"),
            format_count(self.config.total_bars()),
            localized(self.locale, "total bars", "总根数"),
            format_count(MAX_TOTAL_BARS),
            localized(self.locale, "cap", "上限"),
            self.config.profile.label(self.locale),
            self.config.dimension.label(self.locale),
        );
        let (notice_text, notice_color) = match &self.notice {
            Some(notice) => (
                notice.text.clone(),
                if notice.success {
                    MATRIX_GREEN
                } else {
                    MATRIX_RED
                },
            ),
            None => match (&self.last_error, self.phase) {
                (Some(error), _) => (error.clone(), MATRIX_RED),
                (None, Phase::Complete) => (
                    localized(
                        self.locale,
                        "Run complete. Export JSON to keep the evidence.",
                        "采样完成，可导出 JSON 保存原始样本。",
                    )
                    .to_string(),
                    MATRIX_GREEN,
                ),
                (None, Phase::Ready) => (
                    localized(
                        self.locale,
                        "Start warms up 60 frames, then samples 600 frames. Keep the tab visible.",
                        "开始后预热 60 帧，再采样 600 帧；采样时请保持标签页可见。",
                    )
                    .to_string(),
                    MATRIX_MUTED,
                ),
                _ => (
                    localized(
                        self.locale,
                        "Synthetic data · deterministic · same browser/machine comparison only",
                        "合成数据 · 确定性 · 仅适合同浏览器、同机器对比",
                    )
                    .to_string(),
                    MATRIX_MUTED,
                ),
            },
        };
        let right = format!(
            "{}×{} @{}x · {} {} · {} {} · {}",
            self.window_dims.0 as i32,
            self.window_dims.1 as i32,
            self.window_dims.2,
            localized(self.locale, "requested", "请求"),
            self.browser.requested_backend,
            localized(self.locale, "actual", "实际"),
            self.browser.actual_backend,
            localized(
                self.locale,
                if cfg!(debug_assertions) {
                    "debug"
                } else {
                    "release"
                },
                if cfg!(debug_assertions) {
                    "调试"
                } else {
                    "发布"
                }
            ),
        );
        div()
            .flex_none()
            .h(px(25.))
            .w_full()
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .border_t_1()
            .border_color(rgb(MATRIX_BORDER))
            .bg(rgb(MATRIX_PANEL))
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(rgb(MATRIX_MUTED))
                    .child(left),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(px(9.))
                    .text_color(rgb(notice_color))
                    .child(notice_text),
            )
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(rgb(MATRIX_SUBTLE))
                    .child(right),
            )
            .into_any_element()
    }
}

impl Render for MatrixView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drive_frame(window, cx);
        let toolbar = self.render_toolbar(cx);
        let hud = self.render_hud();
        let controls = self.render_controls(cx);
        let grid = self.render_grid();
        let footer = self.render_footer();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(MATRIX_BG))
            .child(toolbar)
            .child(hud)
            .child(controls)
            .child(grid)
            .child(footer)
    }
}
