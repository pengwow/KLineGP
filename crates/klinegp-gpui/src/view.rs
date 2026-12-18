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
    Pixels, Point, Render, ScrollEvent, SharedString, Styled, Subscription, Window,
};
use klinegp_core::{
    AXIS_LABEL_FONT_SIZE, Action, ChartState, CrosshairState, DEFAULT_BAR_WIDTH,
    DEFAULT_RIGHT_PADDING_RATIO, InputEvent, Interaction, InteractionContext, InteractionMachine,
    MIN_PRICE_LABEL_SPACING, MIN_TIME_LABEL_SPACING, MainChartLayout, PriceScale, PriceScaleMode,
    PriceTick, Prim, Rect, Scene, SceneBuilder, Series, Theme, TimeTick, Viewport, autoscale_price,
    build_background, build_candles, build_crosshair, build_grid, build_price_axis,
    build_time_axis, clamp_viewport, is_auto_follow, price_ticks, time_ticks, visible_range,
};

use crate::element::{KLineChartElement, KLineChartPrepaint};
use crate::event::{key_down_core, mouse_down_core, mouse_move_core, mouse_up_core, scroll_core};
use crate::painter::{PaintContext, PaintStats, ShapedTextMap, paint_scene};
use crate::text::{TextCache, TextCacheStats, TextKey};

/// 价格轴模板的默认上下 padding 占绘图区高比例（与 core autoscale 默认一致）。
const PRICE_PAD_RATIO: f64 = 0.08;

/// KLineChartView 的构造配置（P2 主图）。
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
}

impl Default for ChartConfig {
    fn default() -> Self {
        Self {
            price_scale_mode: PriceScaleMode::Linear,
            bar_width: DEFAULT_BAR_WIDTH,
            right_padding_ratio: DEFAULT_RIGHT_PADDING_RATIO,
            font_family: None,
            diagnostics: false,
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
}

#[derive(Clone, Debug, PartialEq)]
struct SceneCacheKey {
    series_revision: u64,
    series_len: usize,
    state_revision: u64,
    viewport: Viewport,
    crosshair: Option<CrosshairState>,
    price_scale: PriceScale,
    theme_revision: u64,
    width_bits: u64,
    height_bits: u64,
    scale_factor_bits: u32,
    font_family: Option<SharedString>,
    price_scale_mode: PriceScaleMode,
}

struct SceneCache {
    key: SceneCacheKey,
    layout: MainChartLayout,
    scene: Arc<Scene>,
    price_ticks: Vec<PriceTick>,
    time_ticks: Vec<TimeTick>,
    axis_overlaps: usize,
    axis_overflows: usize,
}

/// 主图 P3 视图：Series、core 图表状态/交互状态机、主题、配置、焦点与跨帧缓存。
pub struct KLineChartView {
    series: Series,
    state: ChartState,
    machine: InteractionMachine,
    theme: Theme,
    theme_revision: u64,
    config: ChartConfig,
    focus_handle: FocusHandle,
    blur_subscription: Option<Subscription>,
    text_cache: TextCache,
    scene_cache: Option<SceneCache>,
    /// 上次可用布局的 plot 宽度；用于诊断入口 `set_viewport` 在同步状态前 clamp。
    last_plot_width: Option<f64>,
    frame_stats: FrameStats,
    frame_started_at: Option<Instant>,
    first_frame_started_at: Option<Instant>,
    first_frame_logged: bool,
    frame_index: u64,
    scene_build_us: f64,
    scene_shape_us: f64,
}

impl KLineChartView {
    /// 创建主图进入 GPUI Entity 的视图。
    ///
    /// `series` 为初始数据；`config` 指定初始 bar 间距（逻辑 px/bar）、右侧留白比例、
    /// 价格轴模式、字体族与诊断开关；`theme` 为 bring-your-own 主题。
    /// 本函数不创建窗口或 Root。
    pub fn new(series: Series, config: ChartConfig, theme: Theme, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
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
            focus_handle,
            blur_subscription: None,
            text_cache: TextCache::new(crate::text::DEFAULT_TEXT_CACHE_CAPACITY),
            scene_cache: None,
            last_plot_width: None,
            frame_stats: FrameStats::default(),
            frame_started_at: None,
            first_frame_started_at: Some(Instant::now()),
            first_frame_logged: false,
            frame_index: 0,
            scene_build_us: 0.0,
            scene_shape_us: 0.0,
        }
    }

    /// 替换数据、失效 Scene 缓存，并用当前已知布局 reconcile 状态机与视口。
    ///
    /// 自动跟随由 ChartState 的 auto_follow 决定：为 true 时 data_changed 重新贴右；
    /// 为 false 时只 clamp，不会无条件重置到最右端。首帧诊断计时从本调用开始，
    /// 到下一次 paint 结束；不重建实体。
    pub fn set_data(&mut self, series: Series, cx: &mut Context<Self>) {
        let previous_layout = match self.scene_cache.as_ref() {
            Some(cache) if cache.layout.is_usable() => Some(cache.layout),
            _ => None,
        };
        self.series = series;
        self.scene_cache = None;
        if self.machine.has_active_pointer_session() {
            self.machine.reset();
            let _ = self.state.apply(Action::SetCrosshair(None));
        }
        if let Some(layout) = previous_layout {
            let context = InteractionContext {
                plot: layout.plot,
                series_len: self.series.len(),
            };
            let outcome = self.machine.data_changed(&self.state, &context);
            let _ = self.state.apply_actions(outcome.actions);
        }
        self.frame_stats = FrameStats::default();
        self.frame_index = 0;
        self.first_frame_logged = false;
        self.first_frame_started_at = Some(Instant::now());
        cx.notify();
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

    /// 把一条 core `InputEvent` 交给状态机并应用结果；返回事件是否被消费。
    ///
    /// 使用当前 scene cache 的 plot；尚无 scene 时以零 Rect 处理（FocusLost / Leave
    /// 仍能清理状态）。这是事件回调、宿主与测试注入共用的唯一状态变更路径。
    pub fn handle_input_event(&mut self, event: InputEvent, cx: &mut Context<Self>) -> bool {
        let plot = match self.scene_cache.as_ref() {
            Some(cache) if cache.layout.is_usable() => cache.layout.plot,
            _ => Rect::new(0.0, 0.0, 0.0, 0.0),
        };
        let context = InteractionContext {
            plot,
            series_len: self.series.len(),
        };
        let outcome = self.machine.handle(&self.state, &context, event);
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
            window.release_pointer();
        });
        self.blur_subscription = Some(subscription);
    }

    pub(crate) fn is_dragging(&self) -> bool {
        self.machine.has_active_pointer_session()
    }

    pub(crate) fn interaction_active(&self) -> bool {
        self.state.crosshair().is_some()
            || !self.machine.is_idle()
            || self.machine.has_pending_pan()
    }

    pub(crate) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        origin: Point<Pixels>,
        hitbox_id: HitboxId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
        let consumed =
            self.handle_input_event(scroll_core(event, origin, window.line_height()), cx);
        if consumed {
            cx.stop_propagation();
        }
    }

    pub(crate) fn on_mouse_exit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let had_pointer_session = self.machine.has_active_pointer_session();
        let _ = self.handle_input_event(InputEvent::Leave, cx);
        if had_pointer_session {
            window.release_pointer();
        }
    }

    pub(crate) fn on_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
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
        let width = bounds.size.width.to_f64();
        let height = bounds.size.height.to_f64();
        let scale_factor = window.scale_factor();

        let layout = MainChartLayout::from_available(Rect::new(0.0, 0.0, width, height));
        if layout.is_usable() {
            let context = InteractionContext {
                plot: layout.plot,
                series_len: self.series.len(),
            };
            let outcome = self.machine.data_changed(&self.state, &context);
            let _ = self.state.apply_actions(outcome.actions);
            self.last_plot_width = Some(layout.plot.width);
        }
        window.set_focus_handle(&self.focus_handle, cx);

        let viewport = self.state.viewport();
        let crosshair = self.state.crosshair();
        let visible = if layout.is_usable() {
            visible_range(&viewport, layout.plot, self.series.len())
        } else {
            0..0
        };
        let template = PriceScale {
            mode: self.config.price_scale_mode,
            min: 0.0,
            max: 1.0,
            top_pad_ratio: PRICE_PAD_RATIO,
            bottom_pad_ratio: PRICE_PAD_RATIO,
            reference_price: None,
        };
        let price_scale = autoscale_price(&self.series, visible, &template, &[]).scale;
        let key = SceneCacheKey {
            series_revision: self.series.revision(),
            series_len: self.series.len(),
            state_revision: self.state.revision(),
            viewport,
            crosshair,
            price_scale,
            theme_revision: self.theme_revision,
            width_bits: width.to_bits(),
            height_bits: height.to_bits(),
            scale_factor_bits: scale_factor.to_bits(),
            font_family: self.config.font_family.clone(),
            price_scale_mode: self.config.price_scale_mode,
        };
        let needs_rebuild = match self.scene_cache.as_ref() {
            Some(cache) => cache.key != key,
            None => true,
        };
        if needs_rebuild {
            let built = build_scene_data(
                &self.series,
                &viewport,
                &self.theme,
                &layout,
                &price_scale,
                crosshair,
            );
            self.scene_cache = Some(SceneCache {
                key,
                layout,
                scene: built.scene,
                price_ticks: built.price_ticks,
                time_ticks: built.time_ticks,
                axis_overlaps: built.axis_overlaps,
                axis_overflows: built.axis_overflows,
            });
        }
        self.scene_build_us = duration_us(prepaint_started);

        let (scene, cached_layout) = match self.scene_cache.as_ref() {
            Some(cache) => (Arc::clone(&cache.scene), cache.layout),
            None => (Arc::new(Scene::default()), layout),
        };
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
            layout: cached_layout,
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
        let (price_tick_count, time_tick_count, axis_overlaps, axis_overflows) =
            match self.scene_cache.as_ref() {
                Some(cache) => (
                    cache.price_ticks.len(),
                    cache.time_ticks.len(),
                    cache.axis_overlaps,
                    cache.axis_overflows,
                ),
                None => (0, 0, 0, 0),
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
                "[p2] frame={frame_index} frame_work_us={:.1} scene_build_us={:.1} scene_shape_us={:.1} paint_us={:.1} text_cache_hits={} text_cache_misses={} text_cache_evictions={} text_cache_entries={} text_cache_hit_rate={:.4} price_ticks={} time_ticks={} axis_overlaps={} axis_overflows={} width={:.1} height={:.1} scale_factor={:.2} quads={} lines={} polylines={} texts={} skipped_paths={} skipped_texts={} skipped_clips={} masks_entered={}",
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
    price_ticks: Vec<PriceTick>,
    time_ticks: Vec<TimeTick>,
    axis_overlaps: usize,
    axis_overflows: usize,
}

fn build_scene_data(
    series: &Series,
    viewport: &Viewport,
    theme: &Theme,
    layout: &MainChartLayout,
    price_scale: &PriceScale,
    crosshair: Option<CrosshairState>,
) -> BuiltSceneData {
    if !layout.is_usable() {
        return BuiltSceneData {
            scene: Arc::new(Scene::default()),
            price_ticks: Vec::new(),
            time_ticks: Vec::new(),
            axis_overlaps: 0,
            axis_overflows: 0,
        };
    }
    let price_tick_vec = price_ticks(price_scale, layout.plot, MIN_PRICE_LABEL_SPACING);
    let time_tick_vec = time_ticks(series, viewport, layout.plot, MIN_TIME_LABEL_SPACING);
    let (axis_overlaps, axis_overflows) = axis_checks(layout, &price_tick_vec, &time_tick_vec);

    let mut builder = SceneBuilder::new();
    let _ = build_background(&mut builder, layout, theme);
    let _ = build_grid(&mut builder, layout, &price_tick_vec, &time_tick_vec, theme);
    let _ = build_candles(
        &mut builder,
        series,
        viewport,
        price_scale,
        layout.plot,
        theme,
    );
    let _ = build_price_axis(&mut builder, layout, &price_tick_vec, theme);
    let _ = build_time_axis(&mut builder, layout, &time_tick_vec, theme);
    let _ = build_crosshair(
        &mut builder,
        series,
        viewport,
        price_scale,
        layout,
        theme,
        crosshair,
    );
    BuiltSceneData {
        scene: Arc::new(builder.finish()),
        price_ticks: price_tick_vec,
        time_ticks: time_tick_vec,
        axis_overlaps,
        axis_overflows,
    }
}

fn axis_checks(
    layout: &MainChartLayout,
    price_ticks: &[PriceTick],
    time_ticks: &[TimeTick],
) -> (usize, usize) {
    let plot = layout.plot;
    let mut overlaps = 0usize;
    let mut overflows = 0usize;
    for pair in price_ticks.windows(2) {
        if pair[1].y - pair[0].y < MIN_PRICE_LABEL_SPACING - 1e-6 {
            overlaps += 1;
        }
    }
    for pair in time_ticks.windows(2) {
        if pair[1].x - pair[0].x < MIN_TIME_LABEL_SPACING - 1e-6 {
            overlaps += 1;
        }
    }
    for tick in price_ticks {
        if !tick.y.is_finite() || tick.y < plot.top() - 1e-6 || tick.y > plot.bottom() + 1e-6 {
            overflows += 1;
        }
    }
    for tick in time_ticks {
        if !tick.x.is_finite() {
            overflows += 1;
            continue;
        }
        let half_width = tick.label.chars().count() as f64 * AXIS_LABEL_FONT_SIZE * 0.62 / 2.0;
        if tick.x - half_width < plot.left() - 1e-6 || tick.x + half_width > plot.right() + 1e-6 {
            overflows += 1;
        }
    }
    (overlaps, overflows)
}

fn duration_us(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1_000_000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use klinegp_core::auto_follow_right;

    #[test]
    fn chart_config_defaults_match_p2_contract() {
        let config = ChartConfig::default();
        assert_eq!(config.price_scale_mode, PriceScaleMode::Linear);
        assert_eq!(config.bar_width, DEFAULT_BAR_WIDTH);
        assert_eq!(config.right_padding_ratio, DEFAULT_RIGHT_PADDING_RATIO);
        assert!(config.font_family.is_none());
        assert!(!config.diagnostics);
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
