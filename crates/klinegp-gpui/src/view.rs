//! `KLineChartView`：持有 core `ChartState` / `InteractionMachine`、跨帧缓存与输入翻译的 GPUI Entity。
//!
//! 本 View 不创建窗口或 Root；宿主以 `cx.new(|cx| KLineChartView::new(series, config,
//! theme, cx))` 创建 Entity，再通过 `parent.child(entity)` 挂载。所有绘制坐标来自
//! prepaint 的窗口 bounds；事件位置在当帧回调中减去当帧 origin，绝不缓存绝对窗口 bounds。

use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, Bounds, Context, FocusHandle, FontWeight, HitboxBehavior, HitboxId, IntoElement,
    KeyDownEvent, MouseButton as GpuiMouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Render, ScrollEvent, SharedString, Styled, Subscription, Task, Window,
};
use klinegp_core::indicator::IndicatorId;
use klinegp_core::{
    AXIS_LABEL_FONT_SIZE, Action, ChartLayout, ChartState, CrosshairState, DEFAULT_BAR_WIDTH,
    DEFAULT_LOAD_LIMIT, DEFAULT_RIGHT_PADDING_RATIO, DataLoader, DataLoaderController,
    DialogKeyOutcome, DialogLayout, DirtyFlag, DividerMachine, IndicatorBinding, IndicatorSet,
    InputEvent, Interaction, InteractionContext, InteractionMachine, Key, LegendHit, LoadApply,
    LoadBannerLayout, LoadError, LoadKind, LoadResponse, LoadStatus, MIN_PRICE_LABEL_SPACING,
    MIN_TIME_LABEL_SPACING, OutputDraw, PaneId, PaneInteractionContext, PaneKind, ParamDialog,
    Period, Point as CorePoint, PriceScale, PriceScaleMode, PriceTick, Prim, Rect, RequestTicket,
    Scene, SceneBuilder, Series, SeriesError, SolvedLayout, SymbolId, Theme, Tick, TickOutcome,
    TimeTick, Viewport, autoscale_outputs, autoscale_price, build_candles,
    build_indicator_histogram, build_indicator_lines, build_legends, build_load_banner,
    build_pane_axes, build_pane_background, build_pane_crosshair, build_pane_grid,
    build_param_dialog, clamp_viewport, default_analysis_indicators, divider_at, is_auto_follow,
    legend_hit, price_ticks, solve_layout, time_ticks, visible_range,
};

use crate::element::{KLineChartElement, KLineChartPrepaint};
use crate::event::{
    key_down_core, local_position, mouse_down_core, mouse_move_core, mouse_up_core, scroll_core,
};
use crate::painter::{PaintContext, PaintStats, ShapedTextMap, paint_scene};
use crate::text::{TextCache, TextCacheStats, TextKey};

/// 价格轴模板的默认上下 padding 占绘图区高比例（与 core autoscale 默认一致）。
const PRICE_PAD_RATIO: f64 = 0.08;

/// KLineChartView 的构造配置（P4 多 pane 与指标）。
#[derive(Clone, Debug)]
pub struct ChartConfig {
    /// 价格轴模式模板；默认 `PriceScaleMode::Linear`。
    pub price_scale_mode: PriceScaleMode,
    /// 初始 bar 间距（逻辑 px / bar）；默认 [`DEFAULT_BAR_WIDTH`]。
    pub bar_width: f64,
    /// 右侧留白占绘图区宽度的比例；默认 [`DEFAULT_RIGHT_PADDING_RATIO`]。
    pub right_padding_ratio: f64,
    /// 字体族；`None` 表示 GPUI 默认字体族 `.SystemUIFont`。
    pub font_family: Option<SharedString>,
    /// 为 true 时由 View 打印首帧与每 60 帧渲染诊断；默认 false（不影响渲染语义）。
    pub diagnostics: bool,
    /// 初始 pane 配置（含各 pane 引用的指标实例 id）。
    pub layout: ChartLayout,
    /// 初始指标绑定；默认 MA20、MA60、VOL、MACD、RSI。
    pub indicators: Vec<IndicatorBinding>,
    /// 每次 `load_latest` / 向前翻页请求的 bar 数量；默认 [`DEFAULT_LOAD_LIMIT`]。
    pub load_page_size: usize,
}

impl Default for ChartConfig {
    fn default() -> Self {
        Self {
            price_scale_mode: PriceScaleMode::Linear,
            bar_width: DEFAULT_BAR_WIDTH,
            right_padding_ratio: DEFAULT_RIGHT_PADDING_RATIO,
            font_family: None,
            diagnostics: false,
            layout: ChartLayout::analysis_default(),
            indicators: default_analysis_indicators(),
            load_page_size: DEFAULT_LOAD_LIMIT,
        }
    }
}

impl ChartConfig {
    /// P3 兼容的单 pane 配置：单主图、无指标，其余字段与默认相同。
    pub fn single_pane() -> Self {
        Self {
            layout: ChartLayout::single_main(),
            indicators: Vec::new(),
            ..Self::default()
        }
    }
}

/// 最近一帧的渲染统计快照；供宿主读取与诊断日志等价的数据。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameStats {
    /// 自 `new` / 最近一次 `set_data` 以来的已绘制帧序号（从 1 开始）。
    pub frame_index: u64,
    /// 从本帧 `render` 入口到 `paint` 结束的 CPU 墙钟耗时（µs）。
    pub frame_work_us: f64,
    /// prepaint 中布局、自动价格、tick 与 Scene 构建（含缓存命中检查）的耗时（µs）。
    pub scene_build_us: f64,
    /// prepaint 中遍历 Scene Text 并查询/整形 TextCache 的耗时（µs）。
    pub scene_shape_us: f64,
    /// paint 阶段调用 painter 的耗时（µs）。
    pub paint_us: f64,
    /// 本帧结束时的文本缓存累计统计。
    pub text_cache: TextCacheStats,
    /// 本帧缓存的 price tick 数量。
    pub price_ticks: usize,
    /// 本帧缓存的 time tick 数量。
    pub time_ticks: usize,
    /// price/time 轴标签间距不足的计对数。
    pub axis_overlaps: usize,
    /// price/time 轴标签超出绘图区的计数。
    pub axis_overflows: usize,
    /// 本帧 scene-local 宽度（逻辑 px）。
    pub width: f64,
    /// 本帧 scene-local 高度（逻辑 px）。
    pub height: f64,
    /// 本帧窗口 scale_factor。
    pub scale_factor: f32,
    /// 本帧 painter 的成功/跳过计数。
    pub paint: PaintStats,
    /// 本帧求解出的 pane 数量。
    pub pane_count: usize,
    /// 当前指标集合中的实例数量。
    pub indicator_count: usize,
    /// 本帧指标 builder 推送的图元数。
    pub indicator_prims: usize,
    /// 本帧 indicator sync_all 的耗时（µs）。
    pub indicator_sync_us: f64,
    /// 本帧 prepaint 是否消费了实时 tick 脏标记。
    pub dirty_consumed: bool,
    /// 本帧 prepaint 消费的累计有效 tick 更新次数。
    pub realtime_updates: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct SceneCacheKey {
    series_revision: u64,
    series_len: usize,
    state_revision: u64,
    viewport: Viewport,
    crosshair: Option<CrosshairState>,
    price_scales: Vec<PriceScale>,
    theme_revision: u64,
    width_bits: u64,
    height_bits: u64,
    scale_factor_bits: u32,
    font_family: Option<SharedString>,
    price_scale_mode: PriceScaleMode,
    ui_revision: u64,
    indicator_revision: u64,
    x_axis_height_bits: u64,
    y_axis_width_bits: u64,
    gap_bits: u64,
    load_status: LoadStatus,
    load_generation: u64,
}

struct SceneCache {
    key: SceneCacheKey,
    solved: SolvedLayout,
    scene: Arc<Scene>,
    price_scales: Vec<PriceScale>,
    price_ticks: Vec<Vec<PriceTick>>,
    time_ticks: Vec<TimeTick>,
    legend_hits: Vec<LegendHit>,
    dialog_layout: Option<DialogLayout>,
    axis_overlaps: usize,
    axis_overflows: usize,
    indicator_prims: usize,
    load_banner: Option<LoadBannerLayout>,
}

/// P4 多 pane 视图：Series、core 图表状态/交互状态机、指标集合、主题、配置与跨帧缓存。
pub struct KLineChartView {
    series: Series,
    state: ChartState,
    machine: InteractionMachine,
    theme: Theme,
    theme_revision: u64,
    config: ChartConfig,
    layout: ChartLayout,
    indicators: IndicatorSet,
    divider: DividerMachine,
    param_dialog: Option<ParamDialog>,
    ui_revision: u64,
    focus_handle: FocusHandle,
    blur_subscription: Option<Subscription>,
    text_cache: TextCache,
    scene_cache: Option<SceneCache>,
    last_solved: Option<SolvedLayout>,
    /// 上次可用布局的 plot 宽度；用于诊断入口 `set_viewport` 在同步状态前 clamp。
    last_plot_width: Option<f64>,
    frame_stats: FrameStats,
    frame_started_at: Option<Instant>,
    first_frame_started_at: Option<Instant>,
    first_frame_logged: bool,
    frame_index: u64,
    scene_build_us: f64,
    scene_shape_us: f64,
    indicator_sync_us: f64,
    loader: Option<Arc<dyn DataLoader>>,
    loader_controller: DataLoaderController,
    /// 保持 inflight 的数据加载任务存活；完成的任务在下次 push 时清理。
    load_tasks: Vec<Task<()>>,
    dirty: DirtyFlag,
    pending_realtime_updates: usize,
    /// prepaint 消费的 tick 脏信息，供同帧 paint 写入 [`FrameStats`]。
    frame_dirty_consumed: bool,
    frame_realtime_updates: usize,
}

impl KLineChartView {
    /// 创建主图进入 GPUI Entity 的视图。
    ///
    /// `series` 为初始数据；`config` 指定初始 bar 间距（逻辑 px/bar）、右侧留白比例、
    /// 价格轴模式、字体族与诊断开关；`theme` 为 bring-your-own 主题。
    /// 本函数不创建窗口或 Root。
    pub fn new(series: Series, config: ChartConfig, theme: Theme, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let layout = config.layout.clone();
        let indicators = IndicatorSet::from_bindings(&config.indicators);
        let loader_controller = DataLoaderController::new(
            series.symbol().clone(),
            series.period(),
            config.load_page_size,
        );
        let initial_viewport = Viewport {
            right: f64::NAN,
            bar_width: config.bar_width,
            right_padding_ratio: config.right_padding_ratio,
        };
        Self {
            series,
            state: ChartState::new(initial_viewport, true),
            machine: InteractionMachine::new(),
            theme,
            theme_revision: 0,
            config,
            layout,
            indicators,
            divider: DividerMachine::new(),
            param_dialog: None,
            ui_revision: 0,
            focus_handle,
            blur_subscription: None,
            text_cache: TextCache::new(crate::text::DEFAULT_TEXT_CACHE_CAPACITY),
            scene_cache: None,
            last_solved: None,
            last_plot_width: None,
            frame_stats: FrameStats::default(),
            frame_started_at: None,
            first_frame_started_at: Some(Instant::now()),
            first_frame_logged: false,
            frame_index: 0,
            scene_build_us: 0.0,
            scene_shape_us: 0.0,
            indicator_sync_us: 0.0,
            loader: None,
            loader_controller,
            load_tasks: Vec::new(),
            dirty: DirtyFlag::new(),
            pending_realtime_updates: 0,
            frame_dirty_consumed: false,
            frame_realtime_updates: 0,
        }
    }

    /// 替换数据、失效 Scene 缓存，并用当前已知布局 reconcile 状态机与视口。
    ///
    /// 自动跟随由 ChartState 的 auto_follow 决定：为 true 时 data_changed 重新贴右；
    /// 为 false 时只 clamp，不会无条件重置到最右端。首帧诊断计时从本调用开始，
    /// 到下一次 paint 结束；不重建实体。
    pub fn set_data(&mut self, series: Series, cx: &mut Context<Self>) {
        let previous_solved = self.last_solved.clone();
        self.series = series;
        // 不复位 generation：旧 in-flight ticket 即使与新会话的首次 refresh/retry
        // 同为“第 0 代加一”也绝不能重逢；reset 继续递增并回到 Idle。
        self.loader_controller
            .reset(self.series.symbol().clone(), self.series.period());
        self.dirty.clear();
        self.pending_realtime_updates = 0;
        self.indicators.rebuild_all(&self.series);
        self.scene_cache = None;
        self.machine.reset();
        let _ = self.state.apply(Action::SetCrosshair(None));
        let _ = self.divider.end();
        self.param_dialog = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        if let Some(solved) = previous_solved
            && let Some(plot) = solved.panes.first().map(|pane| pane.plot)
            && plot.is_valid()
        {
            let context = InteractionContext {
                plot,
                series_len: self.series.len(),
            };
            let outcome = self.machine.data_changed(&self.state, &context);
            let _ = self.state.apply_actions(outcome.actions);
            self.last_plot_width = Some(plot.width);
        }
        self.frame_stats = FrameStats::default();
        self.frame_index = 0;
        self.first_frame_logged = false;
        self.first_frame_started_at = Some(Instant::now());
        cx.notify();
    }

    /// 提供数据加载器；之后可通过加载 API 驱动异步加载。
    pub fn set_loader(&mut self, loader: Arc<dyn DataLoader>) {
        self.loader = Some(loader);
    }

    /// 当前加载状态（供宿主与测试读取）。
    pub fn load_status(&self) -> &LoadStatus {
        self.loader_controller.status()
    }

    /// 当前加载 generation；每次最新页刷新、切换或 Latest 重试递增。
    pub fn loader_generation(&self) -> u64 {
        self.loader_controller.generation()
    }

    /// 是否还有更早的历史页可继续向前加载。
    pub fn has_more_older(&self) -> bool {
        self.loader_controller.has_more_older()
    }

    /// 是否有最新页请求在途。
    pub fn is_loading_latest(&self) -> bool {
        self.loader_controller.is_loading_latest()
    }

    /// 是否有向前翻页请求在途。
    pub fn is_loading_older(&self) -> bool {
        self.loader_controller.is_loading_older()
    }

    /// 是否存在尚未被 prepaint 消费的实时 tick 更新。
    pub fn is_realtime_dirty(&self) -> bool {
        self.dirty.is_dirty()
    }

    /// 当前 Series 引用。
    pub fn series(&self) -> &Series {
        &self.series
    }

    /// 当前缓存加载横幅的 retry 命中区域；仅当其状态与当前 controller 一致时有效。
    pub fn load_retry_rect(&self) -> Option<Rect> {
        self.current_load_banner()
            .and_then(|banner| banner.retry_rect)
    }

    /// 当前缓存的加载横幅布局；尚未绘制或状态已过期时为 None。
    pub fn load_banner_layout(&self) -> Option<&LoadBannerLayout> {
        self.current_load_banner()
    }

    fn current_load_banner(&self) -> Option<&LoadBannerLayout> {
        let cache = self.scene_cache.as_ref()?;
        if cache.key.load_status != *self.loader_controller.status()
            || cache.key.load_generation != self.loader_controller.generation()
        {
            return None;
        }
        cache.load_banner.as_ref()
    }

    /// 保存并启动一个加载任务；任务完成后回到 `apply_load_result`。
    fn spawn_load_task(
        &mut self,
        loader: Arc<dyn DataLoader>,
        ticket: RequestTicket,
        cx: &mut Context<Self>,
    ) {
        let request = ticket.request.clone();
        self.load_tasks.retain(|task| !task.is_ready());
        let task = cx.spawn(async move |weak, cx| {
            let result = loader.load(request).await;
            let _ = weak.update(cx, |view, cx| {
                view.apply_load_result(&ticket, result, cx);
            });
        });
        self.load_tasks.push(task);
    }

    /// 请求最新一页；无 loader 时返回 false。
    pub fn load_latest(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(loader) = self.loader.clone() else {
            return false;
        };
        let ticket = self.loader_controller.refresh();
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.spawn_load_task(loader, ticket, cx);
        true
    }

    /// 切换标的；无 loader 时不改变视图并返回 false。
    pub fn switch_symbol(&mut self, symbol: SymbolId, cx: &mut Context<Self>) -> bool {
        let Some(loader) = self.loader.clone() else {
            return false;
        };
        let period = self.loader_controller.period();
        self.switch_loaded(symbol, period, loader, cx);
        true
    }

    /// 切换周期；无 loader 时不改变视图并返回 false。
    pub fn switch_period(&mut self, period: Period, cx: &mut Context<Self>) -> bool {
        let Some(loader) = self.loader.clone() else {
            return false;
        };
        let symbol = self.loader_controller.symbol().clone();
        self.switch_loaded(symbol, period, loader, cx);
        true
    }

    fn switch_loaded(
        &mut self,
        symbol: SymbolId,
        period: Period,
        loader: Arc<dyn DataLoader>,
        cx: &mut Context<Self>,
    ) {
        let ticket = self.loader_controller.switch(symbol.clone(), period);
        self.series = Series::new(symbol, period);
        self.indicators.rebuild_all(&self.series);
        let viewport = self.state.viewport();
        let _ = self.state.apply(Action::SetViewport(Viewport {
            right: 0.0,
            ..viewport
        }));
        let _ = self.state.apply(Action::SetAutoFollow(true));
        let _ = self.state.apply(Action::SetCrosshair(None));
        let _ = self.divider.end();
        self.machine.reset();
        self.param_dialog = None;
        self.dirty.clear();
        self.pending_realtime_updates = 0;
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.spawn_load_task(loader, ticket, cx);
    }

    /// 请求更早一页并前插；仅在已加载、仍有更早历史且无 older 请求在途时返回 true。
    pub fn load_older(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(loader) = self.loader.clone() else {
            return false;
        };
        let Some(ticket) = self.loader_controller.request_older(&self.series) else {
            return false;
        };
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.spawn_load_task(loader, ticket, cx);
        true
    }

    /// 重试最近一次可重试的失败加载；无 loader 或状态不可重试时返回 false。
    pub fn retry_load(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(loader) = self.loader.clone() else {
            return false;
        };
        let Some(ticket) = self.loader_controller.retry(&self.series) else {
            return false;
        };
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.spawn_load_task(loader, ticket, cx);
        true
    }

    /// 同步应用一次加载结果：按 ticket.kind 路由 controller，并把差异落到 View 状态。
    pub fn apply_load_result(
        &mut self,
        ticket: &RequestTicket,
        result: Result<LoadResponse, LoadError>,
        cx: &mut Context<Self>,
    ) -> LoadApply {
        let applied = match ticket.kind {
            LoadKind::Latest => {
                self.loader_controller
                    .apply_latest(ticket.generation, result, &mut self.series)
            }
            LoadKind::Older => {
                self.loader_controller
                    .apply_older(ticket.generation, result, &mut self.series)
            }
        };
        match &applied {
            LoadApply::Stale | LoadApply::Ignored => {}
            LoadApply::Replaced { .. } => {
                self.indicators.rebuild_all(&self.series);
                self.machine.reset();
                let _ = self.state.apply(Action::SetCrosshair(None));
                self.param_dialog = None;
                self.dirty.clear();
                self.pending_realtime_updates = 0;
                self.ui_revision = self.ui_revision.wrapping_add(1);
                cx.notify();
            }
            LoadApply::Prepended { count, .. } => {
                let count = *count;
                if count > 0 {
                    let old = self.state.viewport();
                    let _ = self.state.apply(Action::SetViewport(Viewport {
                        right: old.right + count as f64,
                        ..old
                    }));
                    if let Some(crosshair) = self.state.crosshair()
                        && crosshair.index + count < self.series.len()
                    {
                        let _ = self.state.apply(Action::SetCrosshair(Some(CrosshairState {
                            index: crosshair.index + count,
                            y: crosshair.y,
                        })));
                    }
                }
                self.ui_revision = self.ui_revision.wrapping_add(1);
                cx.notify();
            }
            LoadApply::Failed { .. } => {
                self.ui_revision = self.ui_revision.wrapping_add(1);
                cx.notify();
            }
        }
        applied
    }

    /// 推入一个实时 tick：有效更新只置脏并计数，由下一次 prepaint 消费（不 notify）。
    pub fn push_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError> {
        let outcome = self.series.apply_tick(tick)?;
        if !matches!(outcome, TickOutcome::Dropped(_)) {
            self.dirty.mark();
            self.pending_realtime_updates = self.pending_realtime_updates.saturating_add(1);
        }
        Ok(outcome)
    }

    /// 替换主题：清文本缓存、失效 Scene 并请求重绘，不重建 Entity。
    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.theme_revision = self.theme_revision.wrapping_add(1);
        self.text_cache.clear();
        self.scene_cache = None;
        cx.notify();
    }

    /// 当前主题引用。
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// 当前文本缓存累计统计；`entries` 为当前条目数，`hit_rate` 为 `hits/(hits+misses)`。
    pub fn text_cache_stats(&self) -> TextCacheStats {
        self.text_cache.stats()
    }

    /// 最近一次完成 paint 的统计快照；尚未绘制时返回默认值。
    pub fn frame_stats(&self) -> FrameStats {
        self.frame_stats.clone()
    }

    /// 当前视口快照（逻辑 px 单位），来源为 core `ChartState`。
    pub fn viewport(&self) -> Viewport {
        self.state.viewport()
    }

    /// 当前 core 图表状态（视口、auto_follow、crosshair 与 revision）。
    pub fn state(&self) -> &ChartState {
        &self.state
    }

    /// 当前 core 交互状态（跨帧 provisional：pending pan / Panning / Crosshair 等）。
    pub fn interaction(&self) -> Interaction {
        self.machine.interaction()
    }

    /// 当前 pane 配置（拖动分隔条后高度比例立即更新）。
    pub fn layout(&self) -> &ChartLayout {
        &self.layout
    }

    /// 最近一帧求解出的布局；尚未完成首次绘制时为 None。
    pub fn solved_layout(&self) -> Option<SolvedLayout> {
        self.last_solved.clone()
    }

    /// 当前指标集合（运行时输出、可见性与参数键）。
    pub fn indicators(&self) -> &IndicatorSet {
        &self.indicators
    }

    /// 当前参数弹窗状态；未打开时为 None。
    pub fn param_dialog(&self) -> Option<&ParamDialog> {
        self.param_dialog.as_ref()
    }

    /// 正在拖动的分隔条索引（0 表示 pane 0 与 pane 1 之间）；未拖动为 None。
    pub fn resizing_divider(&self) -> Option<usize> {
        self.divider.divider()
    }

    /// 切换指标单输出的可见性；实际变化时递增 ui_revision 并请求重绘。
    pub fn toggle_indicator_output(
        &mut self,
        id: IndicatorId,
        output: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        let next_visible = !self.indicators.is_visible(id, output);
        if !self.indicators.set_visible(id, output, next_visible) {
            return false;
        }
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }

    /// 打开指标参数弹窗；未知 id、无参数指标或无效键返回 false。
    pub fn open_param_dialog(&mut self, id: IndicatorId, cx: &mut Context<Self>) -> bool {
        let Some(key) = self.indicators.key(id) else {
            return false;
        };
        let Some(dialog) = ParamDialog::try_new(id, key) else {
            return false;
        };
        self.param_dialog = Some(dialog);
        self.machine.reset();
        let _ = self.state.apply(Action::SetCrosshair(None));
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }

    /// 取消参数弹窗（不修改指标参数）。
    pub fn cancel_param_dialog(&mut self, cx: &mut Context<Self>) {
        if self.param_dialog.take().is_some() {
            self.ui_revision = self.ui_revision.wrapping_add(1);
            cx.notify();
        }
    }

    /// 确认当前参数弹窗：合法则更新指标 key 并关闭；非法则保留弹窗并显示错误。
    pub fn confirm_param_dialog(&mut self, cx: &mut Context<Self>) -> bool {
        let outcome = match self.param_dialog.as_mut() {
            Some(dialog) => {
                let id = dialog.indicator();
                dialog.confirm().map(|key| (id, key)).map_err(|_| ())
            }
            None => return false,
        };
        match outcome {
            Ok((id, key)) => {
                let _ = self.indicators.set_key(id, key);
                self.param_dialog = None;
                self.ui_revision = self.ui_revision.wrapping_add(1);
                cx.notify();
                true
            }
            Err(()) => {
                self.ui_revision = self.ui_revision.wrapping_add(1);
                cx.notify();
                false
            }
        }
    }

    /// 把一条 core `InputEvent` 交给多 pane 状态机并应用结果；返回事件是否被消费。
    ///
    /// 使用最近求解布局的第一个 pane plot；尚无 scene 时使用无 pane 的零尺寸布局
    /// （FocusLost / Leave 仍能清理状态）。这是事件回调、宿主与测试注入共用的唯一
    /// 状态变更路径。
    pub fn handle_input_event(&mut self, event: InputEvent, cx: &mut Context<Self>) -> bool {
        let solved = self.input_solved_layout();
        let context = PaneInteractionContext {
            solved: &solved,
            series_len: self.series.len(),
        };
        let outcome = self.machine.handle_layout(&self.state, &context, event);
        let changed = self.state.apply_actions(outcome.actions);
        if changed {
            cx.notify();
        }
        outcome.consumed
    }

    /// 诊断/程序化视口入口：在已知 plot 宽度时 clamp，并通过 `ChartState::apply` 更新。
    ///
    /// 同时以 core `is_auto_follow` 的结果 apply `SetAutoFollow`；尚不知布局时保留输入，
    /// 由首次 prepaint 的 `data_changed` reconcile。
    pub fn set_viewport(&mut self, viewport: Viewport, cx: &mut Context<Self>) {
        let mut changed = false;
        match self
            .last_plot_width
            .filter(|width| width.is_finite() && *width > 0.0)
        {
            Some(width) => {
                let next = clamp_viewport(viewport, self.series.len(), width);
                let auto_follow = is_auto_follow(&next, self.series.len(), width);
                changed |= self.state.apply(Action::SetViewport(next));
                changed |= self.state.apply(Action::SetAutoFollow(auto_follow));
            }
            None => changed |= self.state.apply(Action::SetViewport(viewport)),
        }
        if changed {
            cx.notify();
        }
    }

    fn ensure_blur_subscription(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.blur_subscription.is_some() {
            return;
        }
        let focus_handle = self.focus_handle.clone();
        let subscription = cx.on_blur(&focus_handle, window, |this, window, cx| {
            let _ = this.handle_input_event(InputEvent::FocusLost, cx);
            let was_dividing = this.divider.is_dragging();
            if was_dividing {
                let _ = this.divider.end();
            }
            let had_dialog = this.param_dialog.take().is_some();
            if was_dividing || had_dialog {
                this.ui_revision = this.ui_revision.wrapping_add(1);
                cx.notify();
            }
            window.release_pointer();
        });
        self.blur_subscription = Some(subscription);
    }

    pub(crate) fn is_dragging(&self) -> bool {
        self.machine.has_active_pointer_session() || self.divider.is_dragging()
    }

    pub(crate) fn interaction_active(&self) -> bool {
        self.state.crosshair().is_some()
            || !self.machine.is_idle()
            || self.machine.has_pending_pan()
            || self.param_dialog.is_some()
            || self.divider.is_dragging()
    }

    fn input_solved_layout(&self) -> SolvedLayout {
        match self.scene_cache.as_ref() {
            Some(cache) => cache.solved.clone(),
            None => solve_layout(&self.layout, Rect::new(0.0, 0.0, 0.0, 0.0)),
        }
    }

    pub(crate) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        origin: Point<Pixels>,
        hitbox_id: HitboxId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position = core_local_point(event.position, origin);
        if self.param_dialog.is_some() {
            let dialog_layout = self
                .scene_cache
                .as_ref()
                .and_then(|cache| cache.dialog_layout.clone());
            let mut interacted = false;
            if let Some(layout) = dialog_layout {
                if let Some(index) = layout
                    .field_rects
                    .iter()
                    .position(|rect| rect_contains(*rect, position))
                {
                    let was_active = self
                        .param_dialog
                        .as_ref()
                        .and_then(ParamDialog::active_field);
                    let activated = self
                        .param_dialog
                        .as_mut()
                        .is_some_and(|dialog| dialog.activate_field(index));
                    if activated && was_active != Some(index) {
                        self.ui_revision = self.ui_revision.wrapping_add(1);
                        cx.notify();
                    }
                    interacted = true;
                } else if rect_contains(layout.ok_rect, position) {
                    let _ = self.confirm_param_dialog(cx);
                    interacted = true;
                } else if rect_contains(layout.cancel_rect, position) {
                    self.cancel_param_dialog(cx);
                    interacted = true;
                }
            }
            if interacted {
                window.focus(&self.focus_handle, cx);
            }
            return;
        }
        let retry_rect = self.load_retry_rect();
        if event.button == GpuiMouseButton::Left
            && retry_rect.is_some_and(|rect| rect_contains(rect, position))
        {
            let _ = self.retry_load(cx);
            window.focus(&self.focus_handle, cx);
            return;
        }
        if event.button == GpuiMouseButton::Left {
            let legend_action = self
                .scene_cache
                .as_ref()
                .and_then(|cache| legend_hit(&cache.legend_hits, position));
            if let Some(action) = legend_action {
                match action {
                    klinegp_core::LegendAction::ToggleOutput { indicator, output } => {
                        let _ = self.toggle_indicator_output(indicator, output, cx);
                    }
                    klinegp_core::LegendAction::EditParams { indicator } => {
                        let _ = self.open_param_dialog(indicator, cx);
                    }
                }
                window.focus(&self.focus_handle, cx);
                return;
            }
            let solved = self.input_solved_layout();
            if let Some(index) = divider_at(&solved, position) {
                if self.divider.begin(index, position.y, &solved) {
                    self.machine.reset();
                    let _ = self.state.apply(Action::SetCrosshair(None));
                    self.ui_revision = self.ui_revision.wrapping_add(1);
                    window.focus(&self.focus_handle, cx);
                    window.capture_pointer(hitbox_id);
                    cx.notify();
                }
                return;
            }
        }
        let consumed = self.handle_input_event(mouse_down_core(event, origin), cx);
        if consumed && event.button == GpuiMouseButton::Left {
            window.focus(&self.focus_handle, cx);
            window.capture_pointer(hitbox_id);
        }
    }

    pub(crate) fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        origin: Point<Pixels>,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position = core_local_point(event.position, origin);
        if self.divider.is_dragging() {
            if let Some(ratios) = self.divider.update(position.y) {
                for (pane, ratio) in self.layout.panes.iter_mut().zip(ratios) {
                    pane.height_ratio = ratio;
                }
                self.ui_revision = self.ui_revision.wrapping_add(1);
                let _ = self.state.apply(Action::SetCrosshair(None));
                cx.notify();
            }
            return;
        }
        if self.param_dialog.is_some() {
            return;
        }
        let had_pointer_session = self.machine.has_active_pointer_session();
        let press_left = event.pressed_button == Some(GpuiMouseButton::Left);
        let _ = if hovered || press_left {
            self.handle_input_event(mouse_move_core(event, origin), cx)
        } else {
            self.handle_input_event(InputEvent::Leave, cx)
        };
        if had_pointer_session && !self.machine.has_active_pointer_session() {
            window.release_pointer();
        }
    }

    pub(crate) fn on_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        origin: Point<Pixels>,
        _hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.divider.is_dragging() {
            let _ = self.divider.end();
            window.release_pointer();
            cx.notify();
            return;
        }
        let had_pointer_session = self.machine.has_active_pointer_session();
        let _ = self.handle_input_event(mouse_up_core(event, origin), cx);
        if had_pointer_session && !self.machine.has_active_pointer_session() {
            window.release_pointer();
        }
    }

    pub(crate) fn on_scroll(
        &mut self,
        event: &ScrollEvent,
        origin: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.param_dialog.is_some() {
            cx.stop_propagation();
            return;
        }
        let consumed =
            self.handle_input_event(scroll_core(event, origin, window.line_height()), cx);
        if consumed {
            cx.stop_propagation();
        }
    }

    pub(crate) fn on_mouse_exit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.divider.is_dragging() {
            let _ = self.divider.end();
            window.release_pointer();
            cx.notify();
            return;
        }
        let had_pointer_session = self.machine.has_active_pointer_session();
        let _ = self.handle_input_event(InputEvent::Leave, cx);
        if had_pointer_session {
            window.release_pointer();
        }
    }

    pub(crate) fn on_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        if self.param_dialog.is_some() {
            cx.stop_propagation();
            let (key, key_char) = dialog_key_from_event(event);
            let outcome = self
                .param_dialog
                .as_mut()
                .map(|dialog| dialog.key_input(key, key_char))
                .unwrap_or(DialogKeyOutcome::Ignored);
            match outcome {
                DialogKeyOutcome::Changed => {
                    self.ui_revision = self.ui_revision.wrapping_add(1);
                    cx.notify();
                }
                DialogKeyOutcome::Submitted(key) => {
                    if let Some(indicator) =
                        self.param_dialog.as_ref().map(|dialog| dialog.indicator())
                    {
                        let _ = self.indicators.set_key(indicator, key);
                    }
                    self.param_dialog = None;
                    self.ui_revision = self.ui_revision.wrapping_add(1);
                    cx.notify();
                }
                DialogKeyOutcome::Cancelled => {
                    self.param_dialog = None;
                    self.ui_revision = self.ui_revision.wrapping_add(1);
                    cx.notify();
                }
                DialogKeyOutcome::Ignored => {}
            }
            return true;
        }
        let consumed = self.handle_input_event(key_down_core(event), cx);
        if consumed {
            cx.stop_propagation();
        }
        consumed
    }
    pub(crate) fn prepaint_frame(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> KLineChartPrepaint {
        let prepaint_started = Instant::now();
        let dirty_consumed = self.dirty.take();
        let realtime_updates = std::mem::take(&mut self.pending_realtime_updates);
        self.frame_dirty_consumed = dirty_consumed;
        self.frame_realtime_updates = realtime_updates;
        let width = bounds.size.width.to_f64();
        let height = bounds.size.height.to_f64();
        let scale_factor = window.scale_factor();

        let solved = solve_layout(&self.layout, Rect::new(0.0, 0.0, width, height));
        if let Some(plot) = solved.panes.first().map(|pane| pane.plot)
            && plot.is_valid()
        {
            let context = InteractionContext {
                plot,
                series_len: self.series.len(),
            };
            let outcome = self.machine.data_changed(&self.state, &context);
            let _ = self.state.apply_actions(outcome.actions);
            self.last_plot_width = Some(plot.width);
        }
        window.set_focus_handle(&self.focus_handle, cx);

        let sync_started = Instant::now();
        let _ = self.indicators.sync_all(&self.series);
        self.indicator_sync_us = duration_us(sync_started);

        let viewport = self.state.viewport();
        let crosshair = self.state.crosshair();
        let load_status = self.loader_controller.status().clone();
        let load_generation = self.loader_controller.generation();
        let price_scales = compute_price_scales(
            &self.series,
            &viewport,
            &self.layout,
            &solved,
            &self.indicators,
            self.config.price_scale_mode,
        );
        let key = SceneCacheKey {
            series_revision: self.series.revision(),
            series_len: self.series.len(),
            state_revision: self.state.revision(),
            viewport,
            crosshair,
            price_scales: price_scales.clone(),
            theme_revision: self.theme_revision,
            width_bits: width.to_bits(),
            height_bits: height.to_bits(),
            scale_factor_bits: scale_factor.to_bits(),
            font_family: self.config.font_family.clone(),
            price_scale_mode: self.config.price_scale_mode,
            ui_revision: self.ui_revision,
            indicator_revision: self.indicators.revision(),
            x_axis_height_bits: self.layout.x_axis_height.to_bits(),
            y_axis_width_bits: self.layout.y_axis_width.to_bits(),
            gap_bits: self.layout.gap.to_bits(),
            load_status: load_status.clone(),
            load_generation,
        };
        let needs_rebuild = match self.scene_cache.as_ref() {
            Some(cache) => cache.key != key || cache.price_scales != price_scales,
            None => true,
        };
        if needs_rebuild {
            let built = build_scene_data(
                &self.series,
                &viewport,
                &self.theme,
                &self.layout,
                &solved,
                &price_scales,
                &self.indicators,
                crosshair,
                self.param_dialog.as_ref(),
                &load_status,
            );
            self.scene_cache = Some(SceneCache {
                key,
                solved: solved.clone(),
                scene: built.scene,
                price_scales,
                price_ticks: built.price_ticks,
                time_ticks: built.time_ticks,
                legend_hits: built.legend_hits,
                dialog_layout: built.dialog_layout,
                axis_overlaps: built.axis_overlaps,
                axis_overflows: built.axis_overflows,
                indicator_prims: built.indicator_prims,
                load_banner: built.load_banner,
            });
        }
        self.scene_build_us = duration_us(prepaint_started);

        let (scene, cached_solved) = match self.scene_cache.as_ref() {
            Some(cache) => (Arc::clone(&cache.scene), cache.solved.clone()),
            None => (Arc::new(Scene::default()), solved),
        };
        self.last_solved = Some(cached_solved.clone());
        let font_family = self.config.font_family.clone();
        let shape_started = Instant::now();
        let mut shaped_texts = ShapedTextMap::new();
        for (prim_index, scene_prim) in scene.prims.iter().enumerate() {
            if let Prim::Text {
                text, size, color, ..
            } = &scene_prim.prim
            {
                let key = TextKey::new(
                    text.as_str(),
                    *size,
                    FontWeight::NORMAL,
                    font_family.clone(),
                    scale_factor,
                    *color,
                );
                let line = self.text_cache.get_or_shape(key, window);
                shaped_texts.insert(prim_index, line);
            }
        }
        self.scene_shape_us = duration_us(shape_started);

        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let captured_pointer = window.captured_hitbox();
        KLineChartPrepaint {
            bounds,
            solved_layout: cached_solved,
            scene,
            shaped_texts,
            hitbox,
            interaction: self.machine.interaction(),
            crosshair: self.state.crosshair(),
            captured_pointer,
        }
    }

    pub(crate) fn paint_frame(
        &mut self,
        prepaint: &mut KLineChartPrepaint,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paint_started = Instant::now();
        let context = PaintContext::from_bounds(prepaint.bounds);
        let paint_stats = paint_scene(window, cx, context, &prepaint.scene, &prepaint.shaped_texts);
        let paint_us = duration_us(paint_started);
        let frame_index = self.frame_index.wrapping_add(1);
        self.frame_index = frame_index;
        let frame_work_us = match self.frame_started_at {
            Some(started) => duration_us(started),
            None => self.scene_build_us + self.scene_shape_us + paint_us,
        };
        let (
            price_tick_count,
            time_tick_count,
            axis_overlaps,
            axis_overflows,
            pane_count,
            indicator_prims,
        ) = match self.scene_cache.as_ref() {
            Some(cache) => (
                cache.price_ticks.iter().map(|ticks| ticks.len()).sum(),
                cache.time_ticks.len(),
                cache.axis_overlaps,
                cache.axis_overflows,
                cache.solved.panes.len(),
                cache.indicator_prims,
            ),
            None => (0, 0, 0, 0, 0, 0),
        };
        let frame = FrameStats {
            frame_index,
            frame_work_us,
            scene_build_us: self.scene_build_us,
            scene_shape_us: self.scene_shape_us,
            paint_us,
            text_cache: self.text_cache.stats(),
            price_ticks: price_tick_count,
            time_ticks: time_tick_count,
            axis_overlaps,
            axis_overflows,
            width: prepaint.bounds.size.width.to_f64(),
            height: prepaint.bounds.size.height.to_f64(),
            scale_factor: window.scale_factor(),
            paint: paint_stats,
            pane_count,
            indicator_count: self.indicators.len(),
            indicator_prims,
            indicator_sync_us: self.indicator_sync_us,
            dirty_consumed: self.frame_dirty_consumed,
            realtime_updates: self.frame_realtime_updates,
        };
        self.frame_stats = frame.clone();

        if !self.first_frame_logged {
            if self.config.diagnostics
                && let Some(started) = self.first_frame_started_at
            {
                let elapsed = duration_us(started);
                println!(
                    "[p2] first_frame set_data_to_first_frame_us={elapsed:.1} threshold=150000 pass={}",
                    elapsed < 150_000.0
                );
            }
            self.first_frame_logged = true;
        }
        if self.config.diagnostics && frame_index.is_multiple_of(60) {
            println!(
                "[p2] frame={frame_index} frame_work_us={:.1} scene_build_us={:.1} scene_shape_us={:.1} paint_us={:.1} text_cache_hits={} text_cache_misses={} text_cache_evictions={} text_cache_entries={} text_cache_hit_rate={:.4} price_ticks={} time_ticks={} axis_overlaps={} axis_overflows={} width={:.1} height={:.1} scale_factor={:.2} quads={} lines={} polylines={} texts={} skipped_paths={} skipped_texts={} skipped_clips={} masks_entered={} panes={} indicators={} indicator_prims={} indicator_sync_us={:.1}",
                frame.frame_work_us,
                frame.scene_build_us,
                frame.scene_shape_us,
                frame.paint_us,
                frame.text_cache.hits,
                frame.text_cache.misses,
                frame.text_cache.evictions,
                frame.text_cache.entries,
                frame.text_cache.hit_rate,
                frame.price_ticks,
                frame.time_ticks,
                frame.axis_overlaps,
                frame.axis_overflows,
                frame.width,
                frame.height,
                frame.scale_factor,
                frame.paint.quads,
                frame.paint.lines,
                frame.paint.polylines,
                frame.paint.texts,
                frame.paint.skipped_paths,
                frame.paint.skipped_texts,
                frame.paint.skipped_clips,
                frame.paint.masks_entered,
                frame.pane_count,
                frame.indicator_count,
                frame.indicator_prims,
                frame.indicator_sync_us,
            );
        }
    }
}

impl Render for KLineChartView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_blur_subscription(window, cx);
        self.frame_started_at = Some(Instant::now());
        KLineChartElement::new(cx.entity()).size_full()
    }
}

struct BuiltSceneData {
    scene: Arc<Scene>,
    price_ticks: Vec<Vec<PriceTick>>,
    time_ticks: Vec<TimeTick>,
    legend_hits: Vec<LegendHit>,
    dialog_layout: Option<DialogLayout>,
    axis_overlaps: usize,
    axis_overflows: usize,
    indicator_prims: usize,
    load_banner: Option<LoadBannerLayout>,
}

#[allow(clippy::too_many_arguments)]
fn build_scene_data(
    series: &Series,
    viewport: &Viewport,
    theme: &Theme,
    chart_layout: &ChartLayout,
    solved: &SolvedLayout,
    price_scales: &[PriceScale],
    indicators: &IndicatorSet,
    crosshair: Option<CrosshairState>,
    dialog: Option<&ParamDialog>,
    load_status: &LoadStatus,
) -> BuiltSceneData {
    let price_ticks_by_pane = solved
        .panes
        .iter()
        .zip(price_scales.iter())
        .map(|(pane, scale)| price_ticks(scale, pane.plot, MIN_PRICE_LABEL_SPACING))
        .collect::<Vec<_>>();
    let time_tick_vec = solved
        .panes
        .first()
        .map(|pane| time_ticks(series, viewport, pane.plot, MIN_TIME_LABEL_SPACING))
        .unwrap_or_default();
    let (axis_overlaps, axis_overflows) = axis_checks(solved, &price_ticks_by_pane, &time_tick_vec);

    let mut builder = SceneBuilder::new();
    let _ = build_pane_background(&mut builder, solved, theme);
    let _ = build_pane_grid(
        &mut builder,
        solved,
        &price_ticks_by_pane,
        &time_tick_vec,
        theme,
    );
    for (index, pane_layout) in solved.panes.iter().enumerate() {
        let is_main = chart_layout
            .panes
            .get(index)
            .is_some_and(|pane| matches!(pane.kind, PaneKind::Main));
        if is_main && let Some(scale) = price_scales.get(index) {
            let _ = build_candles(
                &mut builder,
                series,
                viewport,
                scale,
                pane_layout.plot,
                theme,
            );
        }
    }
    let mut indicator_prims = 0usize;
    for entry in indicators.entries() {
        let Some(index) = solved
            .panes
            .iter()
            .position(|pane| pane.pane_id == entry.pane())
        else {
            continue;
        };
        let Some(scale) = price_scales.get(index) else {
            continue;
        };
        let plot = solved.panes[index].plot;
        for (output_index, spec) in entry.outputs().iter().enumerate() {
            if !entry.is_visible(output_index) {
                continue;
            }
            let Some(output) = entry.values(output_index) else {
                continue;
            };
            indicator_prims += match spec.draw {
                OutputDraw::Line => {
                    build_indicator_lines(&mut builder, viewport, plot, scale, output, spec, theme)
                }
                OutputDraw::Histogram => build_indicator_histogram(
                    &mut builder,
                    series,
                    viewport,
                    plot,
                    scale,
                    output,
                    spec,
                    theme,
                ),
            };
        }
    }
    let _ = build_pane_axes(
        &mut builder,
        solved,
        &price_ticks_by_pane,
        &time_tick_vec,
        theme,
    );
    let legend_hits = build_legends(&mut builder, solved, chart_layout, indicators, theme);
    let _ = build_pane_crosshair(
        &mut builder,
        series,
        viewport,
        solved,
        price_scales,
        theme,
        crosshair,
    );
    let dialog_layout =
        dialog.map(|dialog| build_param_dialog(&mut builder, solved.available, dialog, theme));
    let load_banner = build_load_banner(&mut builder, solved.available, load_status, theme);
    BuiltSceneData {
        scene: Arc::new(builder.finish()),
        price_ticks: price_ticks_by_pane,
        time_ticks: time_tick_vec,
        legend_hits,
        dialog_layout,
        axis_overlaps,
        axis_overflows,
        indicator_prims,
        load_banner,
    }
}

fn compute_price_scales(
    series: &Series,
    viewport: &Viewport,
    chart_layout: &ChartLayout,
    solved: &SolvedLayout,
    indicators: &IndicatorSet,
    price_scale_mode: PriceScaleMode,
) -> Vec<PriceScale> {
    let main_template = PriceScale {
        mode: price_scale_mode,
        min: 0.0,
        max: 1.0,
        top_pad_ratio: PRICE_PAD_RATIO,
        bottom_pad_ratio: PRICE_PAD_RATIO,
        reference_price: None,
    };
    let sub_template = PriceScale {
        mode: PriceScaleMode::Linear,
        ..main_template
    };
    let mut scales = Vec::with_capacity(solved.panes.len());
    for (index, pane_layout) in solved.panes.iter().enumerate() {
        let visible = visible_range(viewport, pane_layout.plot, series.len());
        let outputs = visible_outputs_for_pane(indicators, pane_layout.pane_id);
        let is_main = chart_layout
            .panes
            .get(index)
            .is_some_and(|pane| matches!(pane.kind, PaneKind::Main));
        let scale = if is_main {
            autoscale_price(series, visible, &main_template, &outputs).scale
        } else {
            autoscale_outputs(visible, &sub_template, &outputs).scale
        };
        scales.push(scale);
    }
    scales
}

fn visible_outputs_for_pane(indicators: &IndicatorSet, pane_id: PaneId) -> Vec<&[f64]> {
    let mut outputs = Vec::new();
    for entry in indicators.entries() {
        if entry.pane() != pane_id {
            continue;
        }
        for output_index in 0..entry.outputs().len() {
            if !entry.is_visible(output_index) {
                continue;
            }
            if let Some(values) = entry.values(output_index)
                && !values.is_empty()
            {
                outputs.push(values);
            }
        }
    }
    outputs
}

fn axis_checks(
    solved: &SolvedLayout,
    price_ticks_by_pane: &[Vec<PriceTick>],
    time_ticks: &[TimeTick],
) -> (usize, usize) {
    let mut overlaps = 0usize;
    let mut overflows = 0usize;
    for (pane, ticks) in solved.panes.iter().zip(price_ticks_by_pane.iter()) {
        for pair in ticks.windows(2) {
            if pair[1].y - pair[0].y < MIN_PRICE_LABEL_SPACING - 1e-6 {
                overlaps += 1;
            }
        }
        for tick in ticks {
            if !tick.y.is_finite()
                || tick.y < pane.plot.top() - 1e-6
                || tick.y > pane.plot.bottom() + 1e-6
            {
                overflows += 1;
            }
        }
    }
    for pair in time_ticks.windows(2) {
        if pair[1].x - pair[0].x < MIN_TIME_LABEL_SPACING - 1e-6 {
            overlaps += 1;
        }
    }
    let Some(first_pane) = solved.panes.first() else {
        return (overlaps, overflows);
    };
    for tick in time_ticks {
        if !tick.x.is_finite() {
            overflows += 1;
            continue;
        }
        let half_width = tick.label.chars().count() as f64 * AXIS_LABEL_FONT_SIZE * 0.62 / 2.0;
        if tick.x - half_width < first_pane.plot.left() - 1e-6
            || tick.x + half_width > first_pane.plot.right() + 1e-6
        {
            overflows += 1;
        }
    }
    (overlaps, overflows)
}

fn core_local_point(position: Point<Pixels>, origin: Point<Pixels>) -> CorePoint {
    let local = local_position(position, origin);
    CorePoint {
        x: local.x,
        y: local.y,
    }
}

fn rect_contains(rect: Rect, point: CorePoint) -> bool {
    point.x.is_finite()
        && point.y.is_finite()
        && point.x >= rect.left()
        && point.x <= rect.right()
        && point.y >= rect.top()
        && point.y <= rect.bottom()
}

fn dialog_key_from_event(event: &KeyDownEvent) -> (Key, Option<char>) {
    let key = match event.keystroke.key.to_ascii_lowercase().as_str() {
        "escape" | "esc" => Key::Escape,
        "enter" | "return" => Key::Enter,
        "backspace" => Key::Backspace,
        "delete" => Key::Delete,
        "tab" => Key::Tab,
        _ => Key::Other,
    };
    let text = event
        .keystroke
        .key_char
        .as_deref()
        .unwrap_or(event.keystroke.key.as_str());
    let mut chars = text.chars();
    let key_char = match (chars.next(), chars.next()) {
        (Some('。'), None) => Some('.'),
        (Some(ch), None) => Some(ch),
        _ => None,
    };
    (key, key_char)
}

fn duration_us(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1_000_000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use klinegp_core::auto_follow_right;

    #[test]
    fn chart_config_defaults_match_p4_contract() {
        let config = ChartConfig::default();
        assert_eq!(config.price_scale_mode, PriceScaleMode::Linear);
        assert_eq!(config.bar_width, DEFAULT_BAR_WIDTH);
        assert_eq!(config.right_padding_ratio, DEFAULT_RIGHT_PADDING_RATIO);
        assert!(config.font_family.is_none());
        assert!(!config.diagnostics);
        assert_eq!(config.layout, ChartLayout::analysis_default());
        assert_eq!(config.indicators, default_analysis_indicators());
        assert_eq!(config.layout.panes.len(), 4);
        assert_eq!(config.indicators.len(), 5);

        let single = ChartConfig::single_pane();
        assert_eq!(single.price_scale_mode, PriceScaleMode::Linear);
        assert_eq!(single.bar_width, DEFAULT_BAR_WIDTH);
        assert_eq!(single.right_padding_ratio, DEFAULT_RIGHT_PADDING_RATIO);
        assert!(single.font_family.is_none());
        assert!(!single.diagnostics);
        assert_eq!(single.layout, ChartLayout::single_main());
        assert!(single.indicators.is_empty());
        assert_eq!(config.load_page_size, DEFAULT_LOAD_LIMIT);
        assert_eq!(single.load_page_size, DEFAULT_LOAD_LIMIT);
    }

    #[test]
    fn auto_follow_and_pan_preserve_expected_bounds() {
        let len = 100_000usize;
        let width = 1204.0;
        let right = auto_follow_right(len, 8.0, width, 0.08);
        let viewport = Viewport {
            right,
            bar_width: 8.0,
            right_padding_ratio: 0.08,
        };
        assert!(is_auto_follow(&viewport, len, width));
        let panned = Viewport {
            right: right - 80.0 / viewport.bar_width,
            ..viewport
        };
        assert!((viewport.right - panned.right - 10.0).abs() < 1e-9);
        assert!(!is_auto_follow(&panned, len, width));
        assert_eq!(
            clamp_viewport(panned, len, width),
            panned,
            "an in-range diagnostic viewport should remain as supplied"
        );
    }

    fn interaction_context(width: f64, series_len: usize) -> InteractionContext {
        InteractionContext {
            plot: Rect::new(0.0, 0.0, width, 400.0),
            series_len,
        }
    }

    #[test]
    fn auto_follow_resize_recomputes_only_when_following() {
        let len = 100_000usize;
        let old_width = 1204.0;
        let new_width = 884.0;
        let following = Viewport {
            right: auto_follow_right(len, 8.0, old_width, 0.08),
            bar_width: 8.0,
            right_padding_ratio: 0.08,
        };
        let mut state = ChartState::new(following, true);
        let mut machine = InteractionMachine::new();
        let outcome = machine.data_changed(&state, &interaction_context(new_width, len));
        assert!(state.apply_actions(outcome.actions));
        let expected = auto_follow_right(len, 8.0, new_width, 0.08);
        assert!((state.viewport().right - expected).abs() < 1e-9);
        assert!(state.auto_follow());

        let panned = Viewport {
            right: following.right - 80.0 / following.bar_width,
            ..following
        };
        let mut state = ChartState::new(panned, false);
        let mut machine = InteractionMachine::new();
        let outcome = machine.data_changed(&state, &interaction_context(new_width, len));
        let changed = state.apply_actions(outcome.actions);
        assert_eq!(state.viewport().right, panned.right);
        assert!(!state.auto_follow());
        assert!(
            !changed,
            "a non-following in-range viewport should stay put"
        );
    }
}
