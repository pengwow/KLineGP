//! `KLineChartView`：持有 core `ChartState` / `InteractionMachine`、跨帧缓存与输入翻译的 GPUI Entity。
//!
//! 本 View 不创建窗口或 Root；宿主以 `cx.new(|cx| KLineChartView::new(series, config,
//! theme, cx))` 创建 Entity，再通过 `parent.child(entity)` 挂载。所有绘制坐标来自
//! prepaint 的窗口 bounds；事件位置在当帧回调中减去当帧 origin，绝不缓存绝对窗口 bounds。

use std::collections::HashSet;
use std::sync::Arc;

#[cfg(not(target_family = "wasm"))]
use std::time::Instant;
#[cfg(target_family = "wasm")]
use web_time::Instant;

use gpui::{
    AnyElement, Bounds, Context, FocusHandle, FontWeight, HitboxBehavior, HitboxId,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton as GpuiMouseButton, MouseDownEvent,
    MouseExitEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, Role,
    ScrollEvent, SharedString, StatefulInteractiveElement, Styled, Subscription, Task,
    TouchDragEvent, TouchPhase, Window, div, px,
};
use klinegp_core::indicator::{
    CustomIndicatorKey, IndicatorBuildError, IndicatorCatalog, IndicatorDefId, IndicatorDefinition,
    IndicatorDefinitionError, IndicatorId, IndicatorKey, IndicatorOutputStyle, IndicatorRegistry,
    IndicatorRuntime, IndicatorSnapshot, IndicatorSnapshotSpec, IndicatorSpec,
};
use klinegp_core::input::OverlayInteractionContext;
use klinegp_core::marker::{
    ChartMarker, MarkerError, MarkerFrameLayout, MarkerId, MarkerLayoutStats, validate_markers,
};
use klinegp_core::overlay::{
    DataPoint, OVERLAY_HANDLE_HIT_RADIUS, Overlay, OverlayClipboard,
    OverlayClipboardError as CoreOverlayClipboardError, OverlayColor, OverlayError, OverlayFilter,
    OverlayHit, OverlayId, OverlayKind, OverlayRemoval, OverlayStyle, OverlayStylePatch,
    allocate_overlay_ids, hit_test_overlay, overlay_screen_points, validate_overlay_text,
};
use klinegp_core::{
    Action, AxisLayoutOptions, AxisTickFormatters, Bar, BarOutcome, BuiltScene,
    COMPACT_PRICE_AXIS_BREAKPOINT, COMPACT_PRICE_AXIS_WIDTH, ChartLayout, ChartSceneInput,
    ChartState, ChartStyle, ChartTimeZone, CrosshairState, DEFAULT_BAR_WIDTH,
    DEFAULT_HISTORY_CAPACITY, DEFAULT_LOAD_LIMIT, DEFAULT_RIGHT_PADDING_RATIO,
    DRAG_START_THRESHOLD_PX, DataLoader, DataLoaderController, DialogKeyOutcome, DialogLayout,
    DirtyFlag, DisplayOptions, DividerMachine, HexColorError, IndicatorBinding, IndicatorSet,
    InputEvent, Interaction, InteractionContext, InteractionMachine, Key, LegendHit, LoadApply,
    LoadBannerLayout, LoadError, LoadKind, LoadResponse, LoadStatus, Locale, MAX_LEFT_BLANK_RATIO,
    MAX_PRICE_PRECISION, Modifiers, MouseButton as CoreMouseButton, Pane, PaneAxisScales, PaneId,
    PaneInteractionContext, PaneKind, PaneYAxisLayout, ParamDialog, Period, Point as CorePoint,
    PriceAxisStyle, PriceScale, PriceScaleMode, PriceTick, Prim, RealtimeSink, RealtimeSinkClosed,
    RealtimeSubscription, RealtimeUpdate, Rect, RequestTicket, Scene, SceneMetrics, Series,
    SeriesError, SolvedLayout, SubscribeRequest, SvgExportError, SvgExportOptions, SymbolId,
    SymbolMeta, Theme, ThemeOverrides, Tick, TickOutcome, TimeTick, TooltipFormatter, Viewport,
    YAxis, YAxisId, auto_follow_right, clamp_viewport, compose_chart_scene, compute_axis_scales,
    default_analysis_indicators, divider_at, export_scene_svg, format_hex_color, index_to_x,
    is_auto_follow, legend_hit, parse_hex_color, price_to_y, solve_layout, solve_y_axes,
    visible_range, x_to_index, y_to_price, zoom_at,
};

use smol_str::SmolStr;

use crate::chart_events::{
    ChartEvent, ChartEventListener, ChartEventSubscriptionId, ViewportActionKind,
};
use crate::element::{KLineChartElement, KLineChartPrepaint};
use crate::event::{
    key_down_core, local_position, modifiers_to_core, mouse_down_core, mouse_move_core,
    mouse_up_core, scroll_core,
};
use crate::hotkeys::{HotkeyAction, HotkeyBindings, HotkeyKey};
use crate::link_group::{
    ChartLinkGroup, CrosshairShare, LinkViewState, containing_bar_index, crosshair_y_ratio,
    mapped_crosshair_y, time_window_from_viewport, viewport_for_time_window,
};
use crate::marker_input::{MarkerClickOutcome, adjacent_marker, resolve_hover, resolve_left_click};
use crate::overlay_style::{
    OverlayStyleEditorAction, OverlayStyleEditorLayout, apply_style_action,
    overlay_style_editor_layout,
};
use crate::overlay_toolbar_groups::{
    OverlayGroupedToolbarEntry, OverlayGroupedToolbarLayout, OverlayToolGroup,
    OverlayToolbarGroupMenuLayout, grouped_toolbar_entries, layout_grouped_toolbar,
};
use crate::painter::{PaintContext, PaintStats, ShapedTextMap, paint_scene};
use crate::realtime::{RealtimeStatus, SubscriptionGuard};
use crate::text::{TextCache, TextCacheStats, TextKey};
use crate::workspace_store::{
    RestoreOptions, RestoreReport, RestoreStrategy, SkippedIndicator, WorkspaceEnvelope,
    WorkspaceError, WorkspaceIndicator,
};

/// KLineChartView 的构造配置（P4 多 pane 与指标、P22 主图形态）。
#[derive(Clone, Debug)]
pub struct ChartConfig {
    /// 主图序列显示形态；默认 `ChartStyle::CandleSolid`，与旧版蜡烛逐图元一致。
    pub chart_style: ChartStyle,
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
    /// 为 true 时在图表上方渲染按可用宽度自动换行的 Overlay 工具栏（单行高 30 逻辑 px）；
    /// 默认 false，此时不改变既有布局、场景 bounds 与输入语义。
    pub overlay_toolbar: bool,
    /// 数字/时间展示格式；默认 `DisplayOptions::default()`（P7：千分位 + 折叠尾零）。
    pub display: DisplayOptions,
    /// 图表级时区设置；默认 `ChartTimeZone::default()`（固定 UTC）。时间轴标签、
    /// 时间轴气泡与 OHLC tooltip 均按各自时间戳在此设置下解析。
    pub time_zone: ChartTimeZone,
    /// 为 true 且 `overlay_toolbar = true` 时在工具栏末尾追加「主题」按钮；
    /// 默认 false，不追加主题按钮。
    pub theme_toggle: bool,
    /// 为 true 且 `overlay_toolbar = true` 时将 18 种画线工具折叠为四个分组菜单，
    /// 顶层仅保留选择、四组、删除、锁定与可选主题；默认 false，保持既有 21/22 平铺按钮。
    pub overlay_toolbar_groups: bool,
    /// 为 true 时，选中 Overlay 后在图表区域右上角显示 GPUI 样式编辑面板
    /// （色块/自定义 hex 颜色/线型/线宽/填充/百分比标签/重置）；默认 false。面板不进入
    /// core Scene，参数弹窗打开或可用图表区域不足 332×182 逻辑 px 时隐藏。
    pub overlay_style_editor: bool,
    /// 为 true 时在主图最后一根 K 线的 close 位置绘制横向虚线，并在右侧价格轴显示同色价格标签。
    /// 价格随 `push_tick` / `set_data` 更新后重绘；不属于可交互 Overlay。默认 false。
    ///
    /// 标签气泡右缘贴住价格轴右缘、宽度不小于价格轴宽度；轴过窄时气泡向左伸入主图，
    /// 不再丢弃标签（宽度按未折叠尾零的预留文本估算，同一数值区间内不随 tick 抖动）。
    /// 与气泡垂直相交的价格轴刻度文本不绘制，避免气泡圆角处漏字或重复读数。
    pub show_last_price_line: bool,
    /// 为 true 时价格轴随窗口视口宽度响应式切换：视口宽度 `< 1280`（逻辑 px）时
    /// 使用紧凑价格轴（56px 轴宽、11px 价格刻度/气泡文本、6px 轴标签内缩、18px
    /// 气泡高度）；否则保持 `layout.y_axis_width` 与标准样式（12px/8px/20px）。
    /// 仅影响价格轴刻度、最新价标签与十字光标价格气泡；时间轴、OHLC tooltip、网格
    /// 与其它图元不变。`layout.y_axis_width` 仍作为宽屏基准值，`axis_layout_options()`
    /// 返回配置值而非当前生效的紧凑宽度。默认 false，保持既有行为。
    pub responsive_price_axis: bool,
    /// 界面语言；默认 `Locale::ZhCn`，与历史中文文案一致。
    pub locale: Locale,
    /// 可选的价格/时间轴刻度标签格式化器；默认空，沿用内置标签。
    pub tick_formatters: AxisTickFormatters,
    /// 可选的 OHLC tooltip 行内容格式化器；默认空，沿用内置七行。
    pub tooltip_formatter: TooltipFormatter,
    /// 叠加在传入 `theme` 之上的局部 token 覆盖；默认空，完全沿用基主题。
    pub theme_overrides: ThemeOverrides,
    /// 焦点内快捷键配置；默认启用原内置导航键且没有自定义绑定。
    pub hotkeys: HotkeyBindings,
    /// 是否允许用户手势/快捷键缩放（滚轮、键盘缩放、ZoomIn/ZoomOut 绑定）；
    /// 默认 true。程序化 `zoom_at_*` 始终可用；禁用不重绘、不清选择/十字光标。
    pub zoom_enabled: bool,
    /// 是否允许用户手势/快捷键平移（左键拖动、键盘导航、Scroll* 绑定与
    /// ScrollToRealTime）；默认 true。程序化 `scroll_*` / `set_viewport` 始终可用；
    /// 禁用不重绘、不清选择/十字光标，Overlay 绘制/拖动优先级不变。
    pub scroll_enabled: bool,
    /// Overlay 编辑历史容量；默认 [`DEFAULT_HISTORY_CAPACITY`]，`0` 禁用历史记录。
    pub history_capacity: usize,
}

impl Default for ChartConfig {
    fn default() -> Self {
        Self {
            chart_style: ChartStyle::CandleSolid,
            price_scale_mode: PriceScaleMode::Linear,
            bar_width: DEFAULT_BAR_WIDTH,
            right_padding_ratio: DEFAULT_RIGHT_PADDING_RATIO,
            font_family: None,
            diagnostics: false,
            layout: ChartLayout::analysis_default(),
            indicators: default_analysis_indicators(),
            load_page_size: DEFAULT_LOAD_LIMIT,
            overlay_toolbar: false,
            display: DisplayOptions::default(),
            time_zone: ChartTimeZone::default(),
            theme_toggle: false,
            overlay_toolbar_groups: false,
            overlay_style_editor: false,
            show_last_price_line: false,
            responsive_price_axis: false,
            locale: Locale::ZhCn,
            tick_formatters: AxisTickFormatters::default(),
            tooltip_formatter: TooltipFormatter::default(),
            theme_overrides: ThemeOverrides::default(),
            hotkeys: HotkeyBindings::default(),
            zoom_enabled: true,
            scroll_enabled: true,
            history_capacity: DEFAULT_HISTORY_CAPACITY,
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

/// 粘贴偏移模式。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PasteOffset {
    /// 有主图十字光标时把片段锚点包围盒中心映射到十字光标时间/价格；
    /// 否则按相邻 closed bar 跨度中位数 ×10 平移时间、价格不变。
    Auto,
    /// 保持原始锚点坐标。
    None,
    /// 所有锚点统一平移给定的时间（毫秒）与价格位移。
    Data {
        /// 时间位移（UTC 毫秒）。
        time_ms: f64,
        /// 价格位移（原始价格单位）。
        price: f64,
    },
}

/// Overlay 剪贴板/再制失败原因；所有失败路径均零副作用。
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum OverlayClipboardError {
    /// 片段版本不受支持、为空或 id 重复。
    #[error("invalid overlay clipboard")]
    InvalidClipboard,
    /// 非有限或平移后越界的数据位移。
    #[error("invalid paste offset")]
    InvalidOffset,
    /// 无十字光标且 closed bar 不足两根、周期又没有固定名义跨度。
    #[error("insufficient bar spacing to place pasted overlays")]
    InsufficientBarSpacing,
    /// 单个 Overlay 校验失败。
    #[error(transparent)]
    Overlay(#[from] OverlayError),
    /// 可用 OverlayId 不足。
    #[error("overlay id space is exhausted")]
    IdExhausted,
}

/// 新建指标窗格的插入位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneInsert {
    /// 插入到指定 pane 之后；目标必须位于当前完整布局中。
    After(PaneId),
    /// 追加到完整布局末尾。
    End,
}

/// Overlay 工具栏单行高度（逻辑 px）。工具栏位于图表 Element 上方；按钮按可用宽度自动
/// 换行，总高度为 `行数 × OVERLAY_TOOLBAR_HEIGHT`；`overlay_toolbar = false` 时不占用
/// 高度、不改变既有布局。
pub const OVERLAY_TOOLBAR_HEIGHT: f64 = 30.0;
/// 工具栏每个按钮的固定宽度（逻辑 px）；按钮从左到右紧密排列，超出宽度后换到下一行。
pub const OVERLAY_TOOLBAR_BUTTON_WIDTH: f64 = 60.0;

/// 自动向前加载的边界阈值：右边界距最小合法右边界不超过该 bar 数时视为到达左边界。
pub const AUTO_LOAD_OLDER_EDGE_BARS: f64 = 1.0;

/// 工具栏按钮动作（不包含样式细节；点击后统一调用 View 的公开 overlay API）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayToolbarAction {
    /// 回到选择模式（`active_overlay_tool == None`，保留当前选择）。
    Select,
    /// 激活一种一次性 Overlay 绘制工具。
    Tool(OverlayKind),
    /// 删除当前选中的未锁定 Overlay。
    DeleteSelected,
    /// 切换当前选中 Overlay 的锁定状态。
    ToggleSelectedLocked,
    /// 切换深色/浅色主题（仅当 `theme_toggle` 开启时追加在工具栏末尾）。
    ToggleTheme,
}

impl OverlayToolbarAction {
    /// 工具按钮上的简体中文标签（旧版默认语言）。
    pub fn label(self) -> &'static str {
        self.label_for(Locale::ZhCn)
    }

    /// 按界面语言返回工具按钮标签。
    pub fn label_for(self, locale: Locale) -> &'static str {
        if locale == Locale::EnUs {
            return match self {
                Self::Select => "Select",
                Self::Tool(OverlayKind::TrendLine) => "Trend Line",
                Self::Tool(OverlayKind::Ray) => "Ray",
                Self::Tool(OverlayKind::HorizontalLine) => "Horizontal Line",
                Self::Tool(OverlayKind::VerticalLine) => "Vertical Line",
                Self::Tool(OverlayKind::Rect) => "Rectangle",
                Self::Tool(OverlayKind::Fibonacci) => "Fibonacci",
                Self::Tool(OverlayKind::FibRetracement) => "Retracement",
                Self::Tool(OverlayKind::HorizontalRay) => "Horizontal Ray",
                Self::Tool(OverlayKind::HorizontalSegment) => "Horizontal Segment",
                Self::Tool(OverlayKind::VerticalRay) => "Vertical Ray",
                Self::Tool(OverlayKind::VerticalSegment) => "Vertical Segment",
                Self::Tool(OverlayKind::StraightLine) => "Straight Line",
                Self::Tool(OverlayKind::PriceLine) => "Price Line",
                Self::Tool(OverlayKind::ParallelChannel) => "Parallel Channel",
                Self::Tool(OverlayKind::ParallelStraightLine) => "Parallel Lines",
                Self::Tool(OverlayKind::Brush) => "Brush",
                Self::Tool(OverlayKind::SimpleAnnotation) => "Annotation",
                Self::Tool(OverlayKind::SimpleTag) => "Tag",
                Self::DeleteSelected => "Delete",
                Self::ToggleSelectedLocked => "Lock",
                Self::ToggleTheme => "Theme",
            };
        }
        match self {
            Self::Select => "选择",
            Self::Tool(OverlayKind::TrendLine) => "趋势线",
            Self::Tool(OverlayKind::Ray) => "射线",
            Self::Tool(OverlayKind::HorizontalLine) => "水平线",
            Self::Tool(OverlayKind::VerticalLine) => "垂直线",
            Self::Tool(OverlayKind::Rect) => "矩形",
            Self::Tool(OverlayKind::Fibonacci) => "斐波那契",
            Self::Tool(OverlayKind::FibRetracement) => "回撤",
            Self::Tool(OverlayKind::HorizontalRay) => "水平射线",
            Self::Tool(OverlayKind::HorizontalSegment) => "水平线段",
            Self::Tool(OverlayKind::VerticalRay) => "垂直射线",
            Self::Tool(OverlayKind::VerticalSegment) => "垂直线段",
            Self::Tool(OverlayKind::StraightLine) => "直线",
            Self::Tool(OverlayKind::PriceLine) => "价格线",
            Self::Tool(OverlayKind::ParallelChannel) => "平行通道",
            Self::Tool(OverlayKind::ParallelStraightLine) => "平行直线",
            Self::Tool(OverlayKind::Brush) => "画笔",
            Self::Tool(OverlayKind::SimpleAnnotation) => "标注",
            Self::Tool(OverlayKind::SimpleTag) => "标签",
            Self::DeleteSelected => "删除",
            Self::ToggleSelectedLocked => "锁定",
            Self::ToggleTheme => "主题",
        }
    }
}

const OVERLAY_TOOLBAR_ACTIONS: [OverlayToolbarAction; 21] = [
    OverlayToolbarAction::Select,
    OverlayToolbarAction::Tool(OverlayKind::TrendLine),
    OverlayToolbarAction::Tool(OverlayKind::Ray),
    OverlayToolbarAction::Tool(OverlayKind::HorizontalLine),
    OverlayToolbarAction::Tool(OverlayKind::VerticalLine),
    OverlayToolbarAction::Tool(OverlayKind::Rect),
    OverlayToolbarAction::Tool(OverlayKind::Fibonacci),
    OverlayToolbarAction::Tool(OverlayKind::FibRetracement),
    OverlayToolbarAction::Tool(OverlayKind::HorizontalRay),
    OverlayToolbarAction::Tool(OverlayKind::HorizontalSegment),
    OverlayToolbarAction::Tool(OverlayKind::VerticalRay),
    OverlayToolbarAction::Tool(OverlayKind::VerticalSegment),
    OverlayToolbarAction::Tool(OverlayKind::StraightLine),
    OverlayToolbarAction::Tool(OverlayKind::PriceLine),
    OverlayToolbarAction::Tool(OverlayKind::ParallelChannel),
    OverlayToolbarAction::Tool(OverlayKind::ParallelStraightLine),
    OverlayToolbarAction::Tool(OverlayKind::Brush),
    OverlayToolbarAction::Tool(OverlayKind::SimpleAnnotation),
    OverlayToolbarAction::Tool(OverlayKind::SimpleTag),
    OverlayToolbarAction::DeleteSelected,
    OverlayToolbarAction::ToggleSelectedLocked,
];

/// 一个工具栏按钮的只读布局：动作、标签、窗口局部逻辑 px 矩形与可用/激活状态。
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayToolbarButtonLayout {
    /// 点击该按钮对应的动作。
    pub action: OverlayToolbarAction,
    /// 中文标签。
    pub label: &'static str,
    /// 窗口局部逻辑 px 矩形（与 GPUI `Bounds` 同一坐标系，不是 scene-local）。
    pub rect: Rect,
    /// 该动作是否当前激活（例如对应工具已选中，或选中对象已锁定）。
    pub active: bool,
    /// 该动作当前是否可用（删除要求有选中的未锁定对象，锁定要求有选中对象）。
    pub enabled: bool,
}

/// 工具栏只读布局，供 headless/真实窗口测试定位按钮；坐标为窗口局部逻辑 px。
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayToolbarLayout {
    /// 整个工具栏矩形：宽为可用宽度，高为 `行数 × OVERLAY_TOOLBAR_HEIGHT`（窄窗口自动换行）。
    pub rect: Rect,
    /// 按绘制/键盘顺序排列的按钮布局（先填满一行再换行）；默认 21 个，
    /// `theme_toggle = true` 时追加第 22 个「主题」。每个按钮的 rect 给出所在行/列。
    pub buttons: Vec<OverlayToolbarButtonLayout>,
}

impl OverlayToolbarLayout {
    /// 当前布局的行数；每行按钮数由工具栏宽度和 [`OVERLAY_TOOLBAR_BUTTON_WIDTH`] 决定。
    pub fn row_count(&self) -> usize {
        let mut rows = 0_usize;
        for button in &self.buttons {
            let row = ((button.rect.top() - self.rect.top()) / OVERLAY_TOOLBAR_HEIGHT).round();
            if row.is_finite() && row >= 0.0 {
                rows = rows.max(row as usize + 1);
            }
        }
        rows
    }
}

/// 选中 Overlay 的锚点手柄命中矩形：场景局部逻辑 px 的方形区域（半径
/// [`OVERLAY_HANDLE_HIT_RADIUS`]），中心为锚点投影。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayHandleRect {
    /// 所属 Overlay。
    pub overlay_id: OverlayId,
    /// 锚点 0 基下标。
    pub anchor: usize,
    /// 场景局部逻辑 px 的 18×18 命中矩形。
    pub rect: Rect,
}

/// 像素坐标逆变换得到的数据坐标：连续索引（可为小数）与原始价格。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartCoordinate {
    /// 连续数据索引，0.0 为第一根 bar 的中心。
    pub index: f64,
    /// 原始价格单位的数值。
    pub price: f64,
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
    axis_scales: Vec<PaneAxisScales>,
    theme_revision: u64,
    chart_style: ChartStyle,
    display: DisplayOptions,
    show_last_price_line: bool,
    price_axis_compact: bool,
    width_bits: u64,
    height_bits: u64,
    scale_factor_bits: u32,
    font_family: Option<SharedString>,
    price_scale_mode: PriceScaleMode,
    locale: Locale,
    tick_formatters: AxisTickFormatters,
    tooltip_formatter: TooltipFormatter,
    ui_revision: u64,
    indicator_revision: u64,
    x_axis_height_bits: u64,
    y_axis_width_bits: u64,
    gap_bits: u64,
    load_status: LoadStatus,
    load_generation: u64,
    markers_revision: u64,
    hovered_marker: Option<MarkerId>,
    active_marker: Option<MarkerId>,
    /// 参数弹窗、Overlay 样式面板/分组菜单等浮层打开时暂不显示标记详情卡。
    marker_cards_allowed: bool,
}

struct SceneCache {
    key: SceneCacheKey,
    solved: SolvedLayout,
    scene: Arc<Scene>,
    /// 本帧可见布局的首个 pane 是否为 `PaneKind::Main`（主图专属层与命中门禁）。
    main_visible: bool,
    axis_scales: Vec<PaneAxisScales>,
    /// 每个 pane 的每条轴各自缓存的刻度（顺序同该 pane 的 `axes`）。
    price_ticks: Vec<Vec<Vec<PriceTick>>>,
    time_ticks: Vec<TimeTick>,
    legend_hits: Vec<LegendHit>,
    dialog_layout: Option<DialogLayout>,
    axis_overlaps: usize,
    axis_overflows: usize,
    indicator_prims: usize,
    load_banner: Option<LoadBannerLayout>,
    /// 本帧标记布局（命中矩形与卡片矩形）；输入层与命中直接读取。
    marker_layout: MarkerFrameLayout,
}

/// 主图单击候选：按下时记录的主图 pane、起点与主图槽位下标，松开在阈值内且仍命中
/// 同一 pane 的同一蜡烛槽位时发事件。
struct CandleClickCandidate {
    down: CorePoint,
    pane: PaneId,
    data_index: usize,
}

/// 触摸拖动状态：起点命中 Overlay 交互时认领整个手势，位移超过阈值后才开始绘制/拖动。
#[derive(Clone, Copy, Debug)]
struct TouchOverlayGesture {
    start: CorePoint,
    dragging: bool,
}

/// 触摸起点到首次转为绘制/拖动输入的阈值（逻辑 px），与 GPUI 的触摸 slop 对齐，
/// 避免轻点时的轻微抖动被误判成笔画。
const TOUCH_OVERLAY_DRAG_THRESHOLD_PX: f64 = 8.0;

/// P4 多 pane 视图：Series、core 图表状态/交互状态机、指标集合、主题、配置与跨帧缓存。
pub struct KLineChartView {
    series: Series,
    /// 当前 symbol 的展示元数据；成功切换 symbol 或 set_data 时清空，切换周期保留。
    symbol_meta: Option<SymbolMeta>,
    state: ChartState,
    machine: InteractionMachine,
    theme: Theme,
    /// 叠加覆盖层之前的基主题（预设或 `set_theme` 注入的主题）。
    theme_base: Theme,
    theme_revision: u64,
    config: ChartConfig,
    layout: ChartLayout,
    /// 当前最大化的 pane；`None` 表示正常显示完整布局。
    maximized_pane: Option<PaneId>,
    /// 最近一次 prepaint 按窗口视口宽度决定的紧凑价格轴状态；未开启响应式时恒为 false。
    price_axis_compact: bool,
    indicators: IndicatorSet,
    /// 宿主注册的 Rust 自定义指标定义；内置指标仍按 IndicatorKey 直接构建，不在此表。
    indicator_registry: IndicatorRegistry,
    /// 跨 View 共享的只读指标目录；与本地注册表分离，解析时本地定义优先、目录兜底。
    indicator_catalog: Option<Arc<IndicatorCatalog>>,
    divider: DividerMachine,
    param_dialog: Option<ParamDialog>,
    /// 样式面板自定义颜色 hex 输入态；属于 GPUI 临时 UI 状态，不进入 ChartState 或事件。
    overlay_style_input: Option<OverlayStyleHexInput>,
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
    /// 最近一帧 prepaint 记录的 Overlay 工具栏布局（窗口局部逻辑 px）；
    /// `overlay_toolbar == false` 或尚未绘制时为 None。
    toolbar_layout: Option<OverlayToolbarLayout>,
    /// 当前展开的 Overlay 工具栏分组菜单；属于 GPUI 过渡状态，不进入 ChartState/ChartEvent。
    open_overlay_toolbar_group: Option<OverlayToolGroup>,
    /// 当前展开菜单是否由悬停切换到另一分组打开（而非点击/公开 API）。
    /// 为 true 时首次点击该分组按钮把菜单固定为正常展开，而不是立刻切换关闭。
    open_overlay_toolbar_group_from_hover: bool,
    /// 展开菜单中由键盘导航高亮的菜单项下标；打开/切换/收起/动作后清空。
    open_overlay_toolbar_menu_index: Option<usize>,
    /// 最近一帧图表 Element 的窗口局部矩形（不含 GPUI 工具栏）；用于样式面板与分组菜单定位。
    last_chart_bounds: Option<Rect>,
    /// 本次到达左边界后是否已经自动请求过更早历史，避免小数据集/resize 重复请求。
    auto_load_older_armed: bool,
    /// 宿主事件监听器；空监听器时派发与快照均跳过。
    event_listener: ChartEventListener,
    /// 最近一次派发后的公开状态快照；安装监听器时以当前状态初始化。
    last_event_snapshot: Option<EventSnapshot>,
    /// 宿主传入的只读事件标记，顺序即碰撞优先级；不进入 ChartState/overlay_store。
    markers: Vec<ChartMarker>,
    /// 标记列表每次实际变化的修订号；用于场景缓存与 MarkersChanged 事件。
    markers_revision: u64,
    /// 当前悬停的可交互标记（临时，active 存在时必须为 None）。
    hovered_marker: Option<MarkerId>,
    /// 当前点击固定的标记（优先于 hover，显示完整详情卡）。
    active_marker: Option<MarkerId>,
    /// 当前手动实时订阅状态。
    realtime_status: RealtimeStatus,
    /// 实时会话 epoch；停止、重启或替换时递增，旧任务据此丢弃。
    realtime_epoch: u64,
    /// 最近一次订阅 future 任务；停止后保留以便其自行退订迟到句柄。
    realtime_task: Option<Task<()>>,
    /// 正在运行的 drain 任务；停止或替换时取消并关闭接收端。
    realtime_drain_task: Option<Task<()>>,
    /// 活跃的订阅句柄；停止或替换时退订。
    realtime_subscription: Option<Box<dyn RealtimeSubscription>>,
    /// 等待订阅 future 完成期间的更新接收端；drain 期间保留克隆供 teardown 同步关闭通道。
    realtime_pending_receiver: Option<async_channel::Receiver<RealtimeUpdate>>,
    /// 最近一次左键按下时命中的 pane（pan 动作的事件归属）；按下会话之外为 None。
    viewport_gesture_pane: Option<PaneId>,
    /// 主图单击候选；仅在有监听器且左键按下命中主图蜡烛时建立，松开/离开/拖动超阈值即清空。
    candle_click: Option<CandleClickCandidate>,
    /// 已认领的 Overlay 触摸拖动；手势结束、失焦或状态重置时清空。
    touch_overlay_gesture: Option<TouchOverlayGesture>,
    /// 画笔激活时鼠标左键按下前的 Overlay 数量；松开时若草稿被删（单击未拖动画出笔迹），
    /// 用于恢复画笔激活态，避免一次性工具被单击消耗。
    armed_brush_click: Option<usize>,
    /// 当前 Overlay 指针手势是否拥有 ChartState 编辑事务（拖动/多锚点或画笔绘制）。
    /// 宿主显式事务不置位；手势结束时据此提交或取消。
    gesture_transaction_active: bool,
    /// View 内部最近一次复制/剪切片段，供热键粘贴使用；不进入持久化或事件。
    overlay_clipboard: Option<OverlayClipboard>,
    /// 恢复路径（宿主模态回写）下正在等待宿主提交/取消的文本类 Overlay。
    overlay_text_edit: Option<OverlayId>,
    /// 当前所属联动组句柄；未加入时为 None。组内只保存本视图的弱引用。
    link_group: Option<ChartLinkGroup>,
    /// 最近一次与联动组交换的主 pane 时间窗口快照（用于变化检测与防回灌）。
    link_state: Option<LinkViewState>,
    /// 是否已在联动组内记录过首个有效快照；未初始化时只记录不广播。
    link_initialized: bool,
}

/// 样式面板 hex 输入框的目标对象、临时文本缓冲与校验失败标记。
struct OverlayStyleHexInput {
    overlay_id: OverlayId,
    text: String,
    error: bool,
}

/// 用于比较并产生 [`ChartEvent`] 的公开状态快照。
#[derive(Clone, Debug, PartialEq)]
struct EventSnapshot {
    viewport: Viewport,
    auto_follow: bool,
    range: Option<std::ops::Range<usize>>,
    bar_count: usize,
    crosshair: Option<CrosshairState>,
    overlays: Vec<Overlay>,
    selected: Option<OverlayId>,
    selected_overlays: Vec<OverlayId>,
    tool: Option<OverlayKind>,
    markers_revision: u64,
    hovered_marker: Option<MarkerId>,
    active_marker: Option<MarkerId>,
    realtime_status: RealtimeStatus,
    panes: Vec<Pane>,
    maximized: Option<PaneId>,
    /// `(can_undo, can_redo, undo_depth, redo_depth)`；仅比较历史栈能力。
    history: (bool, bool, usize, usize),
}

impl KLineChartView {
    /// 创建主图进入 GPUI Entity 的视图。
    ///
    /// `series` 为初始数据；`config` 指定初始 bar 间距（逻辑 px/bar）、右侧留白比例、
    /// 价格轴模式、字体族与诊断开关；`theme` 为 bring-your-own 主题。
    /// 本函数不创建窗口或 Root。
    pub fn new(series: Series, config: ChartConfig, theme: Theme, cx: &mut Context<Self>) -> Self {
        // `track_focus` 使用显式 FocusHandle；`tab_index`/`focusable` 不会改写已跟踪
        // handle 的 tab 属性，所以这里直接把它注册为第 0 号 Tab 停靠点。
        let focus_handle = cx.focus_handle().tab_index(0).tab_stop(true);
        let layout = config.layout.clone();
        let indicators = IndicatorSet::from_bindings(&config.indicators);
        let indicator_registry = IndicatorRegistry::new();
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
        let mut state = ChartState::new(initial_viewport, true);
        let _ = state.set_history_capacity(config.history_capacity);
        let theme_base = theme;
        let theme = config.theme_overrides.apply_to(&theme_base);
        Self {
            series,
            symbol_meta: None,
            state,
            machine: InteractionMachine::new(),
            theme,
            theme_base,
            theme_revision: 0,
            config,
            layout,
            maximized_pane: None,
            price_axis_compact: false,
            indicators,
            indicator_registry,
            indicator_catalog: None,
            divider: DividerMachine::new(),
            param_dialog: None,
            overlay_style_input: None,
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
            toolbar_layout: None,
            open_overlay_toolbar_group: None,
            open_overlay_toolbar_group_from_hover: false,
            open_overlay_toolbar_menu_index: None,
            last_chart_bounds: None,
            auto_load_older_armed: true,
            event_listener: ChartEventListener::new(),
            last_event_snapshot: None,
            markers: Vec::new(),
            markers_revision: 0,
            hovered_marker: None,
            active_marker: None,
            realtime_status: RealtimeStatus::Idle,
            realtime_epoch: 0,
            realtime_task: None,
            realtime_drain_task: None,
            realtime_subscription: None,
            realtime_pending_receiver: None,
            viewport_gesture_pane: None,
            candle_click: None,
            touch_overlay_gesture: None,
            armed_brush_click: None,
            gesture_transaction_active: false,
            overlay_clipboard: None,
            overlay_text_edit: None,
            link_group: None,
            link_state: None,
            link_initialized: false,
        }
    }

    /// 替换数据、失效 Scene 缓存，并用当前已知布局 reconcile 状态机与视口。
    ///
    /// 自动跟随由 ChartState 的 auto_follow 决定：为 true 时 data_changed 重新贴右；
    /// 为 false 时只 clamp，不会无条件重置到最右端。首帧诊断计时从本调用开始，
    /// 到下一次 paint 结束；不重建实体。
    pub fn set_data(&mut self, series: Series, cx: &mut Context<Self>) {
        self.teardown_realtime();
        let previous_solved = self.last_solved.clone();
        self.series = series;
        self.symbol_meta = None;
        // 不复位 generation：旧 in-flight ticket 即使与新会话的首次 refresh/retry
        // 同为“第 0 代加一”也绝不能重逢；reset 继续递增并回到 Idle。
        self.loader_controller
            .reset(self.series.symbol().clone(), self.series.period());
        self.dirty.clear();
        self.pending_realtime_updates = 0;
        self.indicators.rebuild_all(&self.series);
        self.auto_load_older_armed = true;
        self.scene_cache = None;
        let cancelled_gesture = self.cancel_gesture_transaction();
        self.machine.reset();
        if cancelled_gesture {
            self.machine.clear_stale_draft();
        }
        let _ = self.state.apply(Action::SetCrosshair(None));
        self.viewport_gesture_pane = None;
        self.candle_click = None;
        self.touch_overlay_gesture = None;
        self.armed_brush_click = None;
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
        self.emit_chart_events();
        self.sync_link_group(cx);
    }

    /// 设置或清除当前序列的成交额列，并同步重建依赖它的指标。
    ///
    /// `Some(values)` 必须与当前全部 bar（含 forming）对齐且每项有限非负；`None` 清除。
    /// 值实际变化会重建指标、失效场景缓存并请求重绘；相同内容是无副作用的成功操作。
    /// 首次接入已有序列的成交额时，也不需要换 `Series` 实例或重新 `set_data`。
    pub fn set_turnover(
        &mut self,
        turnover: Option<Vec<f64>>,
        cx: &mut Context<Self>,
    ) -> Result<(), SeriesError> {
        let revision = self.series.revision();
        self.series.set_turnover(turnover)?;
        if self.series.revision() == revision {
            return Ok(());
        }
        self.indicators.rebuild_all(&self.series);
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        Ok(())
    }

    /// 提供数据加载器；之后可通过加载 API 驱动异步加载。
    pub fn set_loader(&mut self, loader: Arc<dyn DataLoader>) {
        self.teardown_realtime();
        self.loader = Some(loader);
        self.emit_chart_events();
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
        self.teardown_realtime();
        let ticket = self.loader_controller.refresh();
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.spawn_load_task(loader, ticket, cx);
        self.emit_chart_events();
        true
    }

    /// 切换标的；无 loader 时不改变视图并返回 false。
    pub fn switch_symbol(&mut self, symbol: SymbolId, cx: &mut Context<Self>) -> bool {
        let Some(loader) = self.loader.clone() else {
            return false;
        };
        self.symbol_meta = None;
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
        self.teardown_realtime();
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
        let cancelled_gesture = self.cancel_gesture_transaction();
        self.machine.reset();
        if cancelled_gesture {
            self.machine.clear_stale_draft();
        }
        self.viewport_gesture_pane = None;
        self.candle_click = None;
        self.touch_overlay_gesture = None;
        self.armed_brush_click = None;
        self.param_dialog = None;
        self.dirty.clear();
        self.pending_realtime_updates = 0;
        self.auto_load_older_armed = true;
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.spawn_load_task(loader, ticket, cx);
        self.emit_chart_events();
        self.sync_link_group(cx);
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
        if ticket.kind == LoadKind::Latest {
            self.teardown_realtime();
        }
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.spawn_load_task(loader, ticket, cx);
        self.emit_chart_events();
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
                let cancelled_gesture = self.cancel_gesture_transaction();
                self.machine.reset();
                if cancelled_gesture {
                    self.machine.clear_stale_draft();
                }
                let _ = self.state.apply(Action::SetCrosshair(None));
                self.viewport_gesture_pane = None;
                self.candle_click = None;
                self.touch_overlay_gesture = None;
                self.armed_brush_click = None;
                self.param_dialog = None;
                self.dirty.clear();
                self.pending_realtime_updates = 0;
                self.auto_load_older_armed = true;
                self.ui_revision = self.ui_revision.wrapping_add(1);
                self.start_realtime_subscription(cx);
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
        self.emit_chart_events();
        self.sync_link_group(cx);
        applied
    }

    /// 推入一个实时 tick：有效更新只置脏并计数，由下一次 prepaint 消费（不 notify）。
    pub fn push_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError> {
        let outcome = self.series.apply_tick(tick)?;
        if !matches!(outcome, TickOutcome::Dropped(_)) {
            self.dirty.mark();
            self.pending_realtime_updates = self.pending_realtime_updates.saturating_add(1);
        }
        self.emit_chart_events();
        Ok(outcome)
    }

    /// 推入一根完整实时 bar：有效更新只置脏并计数，由下一次 prepaint 消费（不 notify）。
    pub fn push_bar(&mut self, bar: Bar, turnover: Option<f64>) -> Result<BarOutcome, SeriesError> {
        let outcome = self.series.apply_bar(bar, turnover)?;
        if !matches!(outcome, BarOutcome::Dropped(_)) {
            self.dirty.mark();
            self.pending_realtime_updates = self.pending_realtime_updates.saturating_add(1);
        }
        self.emit_chart_events();
        Ok(outcome)
    }

    /// 当前手动实时订阅状态。
    ///
    /// 初始为 `Idle`；`restart_realtime` 受理后进入 `Subscribing`，订阅 future 成功后
    /// 进入 `Subscribed`，不支持/失败/通道关闭分别进入 `Unsupported` / `Error`。
    pub fn realtime_status(&self) -> &RealtimeStatus {
        &self.realtime_status
    }

    /// 手动发起或重启实时订阅，返回订阅 future 是否被 loader 受理。
    ///
    /// 先退订当前会话（递增 epoch、关闭旧通道、取消旧 drain 任务）再发起新请求；
    /// 无 loader 或当前序列为空时保持 `Idle` 并返回 false；loader 不支持订阅时进入
    /// `Unsupported` 并返回 false；受理后立即进入 `Subscribing` 并返回 true，
    /// 后续结果由异步任务落入 `Subscribed` 或 `Error`。状态实际变化时请求一次重绘，
    /// 并同步派发 `RealtimeStatusChanged`。
    pub fn restart_realtime(&mut self, cx: &mut Context<Self>) -> bool {
        let previous = self.realtime_status.clone();
        let started = self.start_realtime_subscription(cx);
        if self.realtime_status != previous {
            cx.notify();
        }
        self.emit_chart_events();
        started
    }

    /// 手动停止实时订阅并释放会话资源；仅当确实停止或清理了资源时返回 true。
    ///
    /// 停止会递增 epoch、关闭更新通道、取消 drain 任务并退订当前句柄，状态回到 `Idle`；
    /// 待完成的 subscribe future 仍由其任务持有，成功后自动退订迟到句柄且不改写状态。
    pub fn stop_realtime(&mut self, cx: &mut Context<Self>) -> bool {
        let had = self.realtime_status != RealtimeStatus::Idle
            || self.realtime_subscription.is_some()
            || self.realtime_pending_receiver.is_some()
            || self.realtime_drain_task.is_some();
        self.teardown_realtime();
        if had {
            cx.notify();
            self.emit_chart_events();
        }
        had
    }

    /// 拆除当前实时会话：递增 epoch、关闭更新通道、取消 drain 任务并退订句柄，回到 `Idle`。
    ///
    /// GPUI 的 `Task` 取消在 async-task 中延迟到执行器下一次处理该任务，因此这里显式
    /// `close()` 保留的接收端克隆，让旧 sink 在下一次发送时立即得到关闭错误。保留
    /// `realtime_task` 让待完成的 subscribe future 自行清理迟到的句柄；不发出通知或事件。
    fn teardown_realtime(&mut self) {
        self.realtime_epoch = self.realtime_epoch.wrapping_add(1);
        if let Some(receiver) = self.realtime_pending_receiver.take() {
            receiver.close();
        }
        self.realtime_drain_task = None;
        if let Some(subscription) = self.realtime_subscription.take() {
            subscription.unsubscribe();
        }
        self.realtime_status = RealtimeStatus::Idle;
    }

    /// 为当前 symbol/period 向 loader 发起一次订阅；返回 future 是否被受理。
    fn start_realtime_subscription(&mut self, cx: &mut Context<Self>) -> bool {
        self.teardown_realtime();
        let Some(loader) = self.loader.clone() else {
            return false;
        };
        if self.series.is_empty() {
            return false;
        }
        let (sender, receiver) = async_channel::unbounded::<RealtimeUpdate>();
        let sink = RealtimeSink::new(move |update| {
            sender.try_send(update).map_err(|_| RealtimeSinkClosed)
        });
        let request = SubscribeRequest {
            symbol: self.loader_controller.symbol().clone(),
            period: self.loader_controller.period(),
        };
        let Some(future) = loader.subscribe(request, sink) else {
            self.realtime_status = RealtimeStatus::Unsupported;
            return false;
        };
        self.realtime_pending_receiver = Some(receiver);
        self.realtime_status = RealtimeStatus::Subscribing;
        let epoch = self.realtime_epoch;
        let task = cx.spawn(async move |weak, cx| match future.await {
            Ok(subscription) => {
                let mut guard = SubscriptionGuard::new(subscription);
                let _ = weak.update(cx, |view, cx| {
                    view.finish_realtime_subscribe(epoch, &mut guard, cx);
                });
            }
            Err(error) => {
                let _ = weak.update(cx, |view, cx| {
                    view.fail_realtime_subscribe(epoch, error, cx);
                });
            }
        });
        // 替换前分离旧任务：直接覆盖会 Drop 并取消仍在等待的旧 subscribe future，
        // 使迟到句柄只随通道丢弃而未经 `unsubscribe()`；分离后旧任务继续运行到完成，
        // 由 epoch 不匹配路径的 `SubscriptionGuard` 显式退订。
        if let Some(previous) = self.realtime_task.take() {
            previous.detach();
        }
        self.realtime_task = Some(task);
        true
    }

    /// 订阅 future 成功：仅在 epoch 仍匹配时接管句柄并启动 drain 任务。
    fn finish_realtime_subscribe(
        &mut self,
        epoch: u64,
        guard: &mut SubscriptionGuard,
        cx: &mut Context<Self>,
    ) {
        if epoch != self.realtime_epoch {
            return;
        }
        let Some(receiver) = self.realtime_pending_receiver.take() else {
            return;
        };
        self.realtime_subscription = guard.take();
        // drain 期间在 View 保留一个接收端克隆，供 teardown 同步 close 通道。
        self.realtime_pending_receiver = Some(receiver.clone());
        self.start_realtime_drain(epoch, receiver, cx);
        self.realtime_status = RealtimeStatus::Subscribed;
        cx.notify();
        self.emit_chart_events();
    }

    /// 订阅 future 失败：仅在 epoch 仍匹配时清掉待完成接收端并进入 `Error`。
    fn fail_realtime_subscribe(&mut self, epoch: u64, error: LoadError, cx: &mut Context<Self>) {
        if epoch != self.realtime_epoch {
            return;
        }
        self.realtime_pending_receiver = None;
        self.realtime_status = RealtimeStatus::Error {
            message: error.message,
            retryable: error.retryable,
        };
        cx.notify();
        self.emit_chart_events();
    }

    /// 启动 drain 任务：逐批接收更新并交给 View 应用；通道关闭时报告可重试错误。
    fn start_realtime_drain(
        &mut self,
        epoch: u64,
        receiver: async_channel::Receiver<RealtimeUpdate>,
        cx: &mut Context<Self>,
    ) {
        let task = cx.spawn(async move |weak, cx| {
            loop {
                match receiver.recv().await {
                    Ok(first) => {
                        let mut batch = vec![first];
                        while let Ok(update) = receiver.try_recv() {
                            batch.push(update);
                        }
                        if weak
                            .update(cx, |view, cx| {
                                view.apply_realtime_batch(epoch, batch, cx);
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                    Err(_) => {
                        let _ = weak.update(cx, |view, cx| {
                            view.handle_realtime_channel_closed(epoch, cx);
                        });
                        break;
                    }
                }
            }
        });
        self.realtime_drain_task = Some(task);
    }

    /// 应用一批实时更新：按到达顺序逐条应用，有效更新才置脏/计数，整批只 emit 一次、notify 至多一次。
    fn apply_realtime_batch(
        &mut self,
        epoch: u64,
        batch: Vec<RealtimeUpdate>,
        cx: &mut Context<Self>,
    ) {
        if epoch != self.realtime_epoch {
            return;
        }
        let mut applied = false;
        for update in batch {
            match update {
                RealtimeUpdate::Tick(tick) => {
                    if let Ok(outcome) = self.series.apply_tick(tick)
                        && !matches!(outcome, TickOutcome::Dropped(_))
                    {
                        self.dirty.mark();
                        self.pending_realtime_updates =
                            self.pending_realtime_updates.saturating_add(1);
                        applied = true;
                    }
                }
                RealtimeUpdate::Bar(realtime_bar) => {
                    if let Ok(outcome) = self
                        .series
                        .apply_bar(realtime_bar.bar, realtime_bar.turnover)
                        && !matches!(outcome, BarOutcome::Dropped(_))
                    {
                        self.dirty.mark();
                        self.pending_realtime_updates =
                            self.pending_realtime_updates.saturating_add(1);
                        applied = true;
                    }
                }
            }
        }
        self.emit_chart_events();
        if applied {
            cx.notify();
        }
    }

    /// 更新通道关闭：退订句柄并进入可重试的 `Error` 状态。
    fn handle_realtime_channel_closed(&mut self, epoch: u64, cx: &mut Context<Self>) {
        if epoch != self.realtime_epoch {
            return;
        }
        if let Some(subscription) = self.realtime_subscription.take() {
            subscription.unsubscribe();
        }
        self.realtime_status = RealtimeStatus::Error {
            message: "realtime channel closed".to_string(),
            retryable: true,
        };
        cx.notify();
        self.emit_chart_events();
    }

    /// 替换基主题并重新叠加当前覆盖层：清文本缓存、失效 Scene 并请求重绘，不重建 Entity。
    ///
    /// 已有 `theme_overrides` 会保留并作用到新基主题；要完全恢复预设需另行清除覆盖。
    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme_base = theme;
        self.theme = self.config.theme_overrides.apply_to(&self.theme_base);
        self.theme_revision = self.theme_revision.wrapping_add(1);
        self.text_cache.clear();
        self.scene_cache = None;
        cx.notify();
    }

    /// 当前生效主题（基主题叠加覆盖层）的引用。
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// 当前基主题引用（未叠加 `theme_overrides`）。
    pub fn base_theme(&self) -> &Theme {
        &self.theme_base
    }

    /// 当前主题局部覆盖层。
    pub fn theme_overrides(&self) -> &ThemeOverrides {
        &self.config.theme_overrides
    }

    /// 设置主题局部覆盖层；等值时返回 false 且不通知，否则重建生效主题并请求重绘。
    ///
    /// 覆盖层仅替换指定的 token，其余继续取当前基主题；不重建 Entity，不清数据、
    /// 指标、Overlay、选择、工具、十字光标或视口。成功时推进主题修订、清文本缓存与
    /// Scene 缓存并请求重绘。
    pub fn set_theme_overrides(
        &mut self,
        overrides: ThemeOverrides,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.config.theme_overrides == overrides {
            return false;
        }
        self.config.theme_overrides = overrides;
        self.theme = self.config.theme_overrides.apply_to(&self.theme_base);
        self.theme_revision = self.theme_revision.wrapping_add(1);
        self.text_cache.clear();
        self.scene_cache = None;
        cx.notify();
        true
    }

    /// 清除全部主题覆盖并恢复当前基主题；没有覆盖时返回 false 且不通知。
    pub fn clear_theme_overrides(&mut self, cx: &mut Context<Self>) -> bool {
        self.set_theme_overrides(ThemeOverrides::default(), cx)
    }

    /// 当前快捷键配置。
    pub fn hotkeys(&self) -> &HotkeyBindings {
        &self.config.hotkeys
    }

    /// 替换快捷键配置；等值返回 false。
    ///
    /// 仅改变后续键盘匹配，不 notify、不清缓存，也不修改数据、视口、主题、
    /// Overlay、选择或事件监听器。
    pub fn set_hotkeys(&mut self, hotkeys: HotkeyBindings) -> bool {
        if self.config.hotkeys == hotkeys {
            return false;
        }
        self.config.hotkeys = hotkeys;
        true
    }

    /// 当前是否允许用户手势/快捷键缩放；默认 true。
    pub fn zoom_enabled(&self) -> bool {
        self.config.zoom_enabled
    }

    /// 启用或禁用用户手势/快捷键缩放；等值返回 false。
    ///
    /// 仅写配置：不 notify、不改 `ui_revision`、不清 `scene_cache`、不派发事件、
    /// 不重置状态机，也不清十字光标/选择/Overlay。程序化 `zoom_at_*` 不受影响。
    pub fn set_zoom_enabled(&mut self, enabled: bool) -> bool {
        if self.config.zoom_enabled == enabled {
            return false;
        }
        self.config.zoom_enabled = enabled;
        true
    }

    /// 当前是否允许用户手势/快捷键平移；默认 true。
    pub fn scroll_enabled(&self) -> bool {
        self.config.scroll_enabled
    }

    /// 启用或禁用用户手势/快捷键平移；等值返回 false。
    ///
    /// 仅写配置：不 notify、不改 `ui_revision`、不清 `scene_cache`、不派发事件、
    /// 不重置状态机，也不清十字光标/选择/Overlay。程序化 `scroll_*` 与
    /// `set_viewport` 不受影响。
    pub fn set_scroll_enabled(&mut self, enabled: bool) -> bool {
        if self.config.scroll_enabled == enabled {
            return false;
        }
        self.config.scroll_enabled = enabled;
        true
    }

    /// 当前主图序列显示形态。
    pub fn chart_style(&self) -> ChartStyle {
        self.config.chart_style
    }

    /// 切换主图显示形态：仅失效 Scene 缓存、推进 UI 修订并请求重绘。
    ///
    /// 值真正变化时返回 `true`；相同形态返回 `false` 且不通知。不重建 Entity，
    /// 不清数据、指标、Overlay、选择、视口或主题，也不改变坐标与价格范围。
    pub fn set_chart_style(&mut self, style: ChartStyle, cx: &mut Context<Self>) -> bool {
        if self.config.chart_style == style {
            return false;
        }
        self.config.chart_style = style;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        self.scene_cache = None;
        cx.notify();
        true
    }

    /// 当前全局展示格式选项（价格精度、成交量精度、千分位、尾零折叠、固定时区与
    /// tooltip 后缀）；标的级覆盖由 [`Self::symbol_meta`] 提供。
    pub fn display_options(&self) -> &DisplayOptions {
        &self.config.display
    }

    /// 当前 symbol 的展示元数据；没有设置时为 `None`。
    pub fn symbol_meta(&self) -> Option<&SymbolMeta> {
        self.symbol_meta.as_ref()
    }

    /// 设置或清除当前 symbol 的展示元数据。
    ///
    /// 两个精度字段会先夹到 `0..=MAX_PRICE_PRECISION`；归一化后与当前值相同则返回
    /// `false`，不失效场景缓存、不递增 UI revision、不通知。值变化时失效场景缓存并
    /// 请求重绘；不改变序列、指标、视口或 Overlay。
    pub fn set_symbol_meta(&mut self, meta: Option<SymbolMeta>, cx: &mut Context<Self>) -> bool {
        let normalized = meta.map(|mut meta| {
            meta.price_precision = meta
                .price_precision
                .map(|precision| precision.min(MAX_PRICE_PRECISION as u8));
            meta.volume_precision = meta
                .volume_precision
                .map(|precision| precision.min(MAX_PRICE_PRECISION as u8));
            meta
        });
        if normalized == self.symbol_meta {
            return false;
        }
        self.symbol_meta = normalized;
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }

    fn effective_display_options(&self) -> DisplayOptions {
        self.config
            .display
            .with_symbol_meta(self.symbol_meta.as_ref())
    }

    /// 更新展示格式选项；值真正变化时失效 Scene 缓存、递增 UI revision 并请求重绘。
    ///
    /// 仅格式化输出与依赖格式的轴/tooltip 场景重建；不重建 Entity，不清 Overlay/选择，
    /// 也不改变 viewport、指标与交互状态。相同选项返回 false 且不请求重绘。
    pub fn set_display_options(&mut self, options: DisplayOptions, cx: &mut Context<Self>) -> bool {
        if self.config.display == options {
            return false;
        }
        self.config.display = options;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        self.scene_cache = None;
        cx.notify();
        true
    }

    /// 当前图表级时区设置。
    pub fn time_zone(&self) -> &ChartTimeZone {
        &self.config.time_zone
    }

    /// 更新图表级时区；值真正变化时失效 Scene 缓存、递增 UI revision 并请求重绘。
    ///
    /// 相等判断：固定偏移按值，resolver 按 `Arc::ptr_eq`（同一 Arc 的克隆为 no-op）。
    /// 相同值返回 false 且不通知；不重建 Entity，不清数据、指标、Overlay、选择、
    /// 视口或价格格式。
    pub fn set_time_zone(&mut self, zone: ChartTimeZone, cx: &mut Context<Self>) -> bool {
        if zone == *self.time_zone() {
            return false;
        }
        self.config.time_zone = zone;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        self.scene_cache = None;
        cx.notify();
        true
    }

    /// 当前界面语言。
    pub fn locale(&self) -> Locale {
        self.config.locale
    }

    /// 切换界面语言；值真正变化时清文本缓存、失效 Scene 并请求重绘。
    ///
    /// 已打开的参数弹窗同步翻译并保留字段、焦点与原 key；不清数据、指标参数、
    /// Overlay、选择、视口或工具。相同语言返回 false 且不通知。
    pub fn set_locale(&mut self, locale: Locale, cx: &mut Context<Self>) -> bool {
        if self.config.locale == locale {
            return false;
        }
        self.config.locale = locale;
        if let Some(dialog) = self.param_dialog.as_mut() {
            dialog.set_locale(locale);
        }
        self.text_cache.clear();
        self.scene_cache = None;
        self.toolbar_layout = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }

    /// 当前轴刻度标签格式化器。
    pub fn tick_formatters(&self) -> &AxisTickFormatters {
        &self.config.tick_formatters
    }

    /// 当前 OHLC tooltip 行内容格式化器。
    pub fn tooltip_formatter(&self) -> &TooltipFormatter {
        &self.config.tooltip_formatter
    }

    /// 替换 OHLC tooltip 行内容格式化器；值真正变化时失效 Scene 并请求重绘。
    ///
    /// 相同 `Arc`/空格式化器返回 false 且不通知。只重建展示场景，不清数据、指标、
    /// Overlay、选择、十字光标、视口或主题，不重建 Entity。未设置回调时沿用内置七行。
    pub fn set_tooltip_formatter(
        &mut self,
        formatter: TooltipFormatter,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.config.tooltip_formatter == formatter {
            return false;
        }
        self.config.tooltip_formatter = formatter;
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }

    /// 替换价格/时间轴刻度标签格式化器；值真正变化时失效 Scene 并请求重绘。
    ///
    /// 相同 `Arc`/空格式化器返回 false 且不通知。只重算展示标签，不清数据、指标、
    /// Overlay、选择、视口或主题；不重建 Entity。未设置的轴类型继续使用内置标签。
    pub fn set_tick_formatters(
        &mut self,
        formatters: AxisTickFormatters,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.config.tick_formatters == formatters {
            return false;
        }
        self.config.tick_formatters = formatters;
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }

    /// 当前基主题是否为 core 预设的浅色主题（`Theme::light()`）；局部覆盖不改变判定。
    pub fn is_light_theme(&self) -> bool {
        self.theme_base == Theme::light()
    }

    /// 切换主题：深色到浅色，其余主题到深色；通过 `set_theme` 仅重绘，不重建 Entity。
    ///
    /// 返回是否实际改变了主题（深色/浅色间切换总为 true）。不清 Overlay、选择、视口
    /// 或工具，仅清文本缓存并失效 Scene 缓存。
    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) -> bool {
        let next = if self.theme_base == Theme::dark() {
            Theme::light()
        } else {
            Theme::dark()
        };
        if self.theme_base == next {
            return false;
        }
        self.set_theme(next, cx);
        true
    }

    /// 图表可访问性摘要：标的、周期、bar 数、画线数、选中/工具与主题。
    ///
    /// 文案随当前 `locale` 变化；中文保持历史输出不变。供无障碍 wrapper 的
    /// `aria_label` 与宿主状态播报使用；内容随当前状态更新。
    pub fn accessibility_summary(&self) -> SharedString {
        let locale = self.locale();
        let symbol = self
            .symbol_meta
            .as_ref()
            .and_then(|meta| meta.display_name.as_deref())
            .unwrap_or(self.series.symbol().0.as_str());
        let period = period_summary_label(self.series.period(), locale);
        let selected = self
            .state
            .selected_overlay()
            .and_then(|id| self.state.overlay(id))
            .map(|overlay| OverlayToolbarAction::Tool(overlay.kind).label_for(locale));
        let tool = self
            .state
            .active_overlay_tool()
            .map(|tool| OverlayToolbarAction::Tool(tool).label_for(locale));
        let light = self.is_light_theme();
        let summary = match locale {
            Locale::ZhCn => {
                let mut summary = format!(
                    "K 线图 {symbol}，周期 {period}，共 {} 根 K 线，{} 个画线",
                    self.series.len(),
                    self.state.overlays().len()
                );
                if let Some(label) = selected {
                    summary.push_str(&format!("，已选中{label}"));
                }
                if let Some(label) = tool {
                    summary.push_str(&format!("，当前工具{label}"));
                }
                summary.push_str(if light {
                    "，浅色主题"
                } else {
                    "，深色主题"
                });
                summary
            }
            Locale::EnUs => {
                let mut summary = format!(
                    "K-line chart {symbol}, period {period}, {} bars, {} overlays",
                    self.series.len(),
                    self.state.overlays().len()
                );
                if let Some(label) = selected {
                    summary.push_str(&format!(", selected {label}"));
                }
                if let Some(label) = tool {
                    summary.push_str(&format!(", active tool {label}"));
                }
                summary.push_str(if light {
                    ", light theme"
                } else {
                    ", dark theme"
                });
                summary
            }
        };
        summary.into()
    }

    /// 最近一帧 core Scene 中按顺序存放的全部 Text 字符串（测试/诊断辅助）。
    ///
    /// 仅在 `gpui-test-support` feature 下提供；尚未绘制时返回空 Vec。用于验证
    /// DisplayOptions 对轴/tooltip 文本的真实场景输出。
    #[cfg(feature = "gpui-test-support")]
    pub fn scene_texts_for_tests(&self) -> Vec<String> {
        let Some(cache) = self.scene_cache.as_ref() else {
            return Vec::new();
        };
        cache
            .scene
            .prims
            .iter()
            .filter_map(|scene_prim| match &scene_prim.prim {
                Prim::Text { text, .. } => Some(text.to_string()),
                _ => None,
            })
            .collect()
    }

    /// 最近一帧 core `Scene` 的共享快照（测试/诊断辅助）。
    ///
    /// 仅在 `gpui-test-support` feature 下提供；尚未绘制时返回 `None`。
    #[cfg(feature = "gpui-test-support")]
    pub fn scene_for_tests(&self) -> Option<Arc<Scene>> {
        self.scene_cache
            .as_ref()
            .map(|cache| Arc::clone(&cache.scene))
    }

    /// 当前文本缓存累计统计；`entries` 为当前条目数，`hit_rate` 为 `hits/(hits+misses)`。
    pub fn text_cache_stats(&self) -> TextCacheStats {
        self.text_cache.stats()
    }

    /// 把最近一次已构建的 Scene 导出为独立 SVG 字符串。
    ///
    /// 逻辑尺寸取自该 Scene 缓存的绘制宽高；`options.font_family` 为空时使用 View 配置的
    /// 字体族（仍为空则由 core 回退 `sans-serif`）。尚无已绘制场景，或状态变化刚失效缓存
    /// 而尚未重绘时返回 [`SvgExportError::NotRendered`]。导出不修改 View 状态、不触发重绘。
    /// 场景内所有图元（背景、指标、Overlay、当前十字光标/弹窗/加载横幅等）会按顺序输出；
    /// 图表上方由 GPUI 单独绘制的 Overlay 工具栏不属于 Scene，不包含在导出中。
    pub fn export_svg(&self, options: &SvgExportOptions) -> Result<String, SvgExportError> {
        let Some(cache) = self.scene_cache.as_ref() else {
            return Err(SvgExportError::NotRendered);
        };
        let width = f64::from_bits(cache.key.width_bits);
        let height = f64::from_bits(cache.key.height_bits);
        let mut effective = options.clone();
        if effective.font_family.is_none() {
            effective.font_family = self
                .config
                .font_family
                .as_ref()
                .map(|family| family.to_string());
        }
        export_scene_svg(&cache.scene, width, height, &effective)
    }

    /// 最近一次完成 paint 的统计快照；尚未绘制时返回默认值。
    pub fn frame_stats(&self) -> FrameStats {
        self.frame_stats.clone()
    }

    /// 最近一次成功构建的场景中标记布局的统计；尚无场景缓存时返回默认值。
    ///
    /// 直接读取 `SceneCache.marker_layout.stats`。`replace_markers`/`clear_markers`
    /// 与视口变化本身不重置统计，下一次成功 prepaint 后更新；会清空场景缓存的布局
    /// 变更（如最大化 pane）在该次 prepaint 完成前返回默认值。
    pub fn marker_layout_stats(&self) -> MarkerLayoutStats {
        self.scene_cache
            .as_ref()
            .map(|cache| cache.marker_layout.stats)
            .unwrap_or_default()
    }

    /// 当前视口快照（逻辑 px 单位），来源为 core `ChartState`。
    pub fn viewport(&self) -> Viewport {
        self.state.viewport()
    }

    /// 当前 core 图表状态（视口、auto_follow、crosshair 与 revision）。
    pub fn state(&self) -> &ChartState {
        &self.state
    }

    /// 当前所属联动组；未加入时为 None。
    pub fn link_group(&self) -> Option<&ChartLinkGroup> {
        self.link_group.as_ref()
    }

    /// 加入/切换/离开联动组；同一共享组返回 false（无操作）。
    ///
    /// `Some(group)` 时先从旧组移除，再以 `cx.weak_entity()` 登记到新组；`None` 仅移除。
    /// 本入口不立即同步视口/十字光标、不 notify、不改场景缓存或 `ChartState`。
    pub fn set_link_group(
        &mut self,
        group: Option<ChartLinkGroup>,
        cx: &mut Context<Self>,
    ) -> bool {
        match group {
            Some(group) => {
                if self
                    .link_group
                    .as_ref()
                    .is_some_and(|current| current.same_group(&group))
                {
                    return false;
                }
                let id = cx.entity_id();
                if let Some(old) = self.link_group.take() {
                    old.unregister(id);
                }
                group.register(cx.weak_entity());
                self.link_group = Some(group);
                // 记录当前时间窗口作为基线：加入/换组不追溯同步已有视口。
                self.link_state = self.current_link_state();
                self.link_initialized = self.link_state.is_some();
                true
            }
            None => match self.link_group.take() {
                Some(old) => {
                    old.unregister(cx.entity_id());
                    self.link_state = None;
                    self.link_initialized = false;
                    true
                }
                None => false,
            },
        }
    }

    /// 当前主 pane 的可见时间窗口与十字光标快照；缺少有效主 pane plot 或换算非法时为 None。
    ///
    /// 十字光标存在且主 plot 有效、吸附 bar 存在时，共享该 bar 的 `ts` 与源 plot 内
    /// 归一化 y 比例（clamp 到 [0, 1]）；否则为 `None`（源无十字光标，对端应清除）。
    fn current_link_state(&self) -> Option<LinkViewState> {
        let plot = self
            .last_solved
            .as_ref()?
            .panes
            .iter()
            .find(|pane| pane.pane_id == PaneId(0))?
            .plot;
        let time_window = time_window_from_viewport(&self.series, &self.state.viewport(), plot)?;
        let crosshair = self.state.crosshair().and_then(|crosshair| {
            let bar = self.series.get(crosshair.index)?;
            let y_ratio = crosshair_y_ratio(plot, crosshair.y)?;
            Some(CrosshairShare {
                time_ms: bar.ts as f64,
                y_ratio,
            })
        });
        Some(LinkViewState {
            time_window,
            crosshair,
        })
    }

    /// 本地变化后向联动组广播主 pane 时间窗口。
    ///
    /// 无组、已在联动同步轮次或尚无有效主 pane 时直接返回；未初始化时只记录首个有效
    /// 快照而不广播（attach 不追溯）。已初始化但主 pane 暂时无有效 plot 时只清空快照、
    /// 不广播，使主 pane 恢复后可触发一次同步。快照未变化时不广播；否则先更新自身快照
    /// 再调用组入口（组入口内部有防回灌守卫且不持借用地更新对端）。
    fn sync_link_group(&mut self, cx: &mut Context<Self>) {
        let Some(group) = self.link_group.clone() else {
            return;
        };
        if group.is_syncing() {
            return;
        }
        let snapshot = self.current_link_state();
        if !self.link_initialized {
            if snapshot.is_some() {
                self.link_state = snapshot;
                self.link_initialized = true;
            }
            return;
        }
        let Some(snapshot) = snapshot else {
            self.link_state = None;
            return;
        };
        if self.link_state.as_ref() == Some(&snapshot) {
            return;
        }
        self.link_state = Some(snapshot.clone());
        group.sync_from(cx.entity_id(), snapshot, cx);
    }

    /// 应用联动组源视图的主 pane 时间窗口与十字光标（内部联动应用入口）。
    ///
    /// 使用与正常视口路径相同的 `clamp_viewport`/`is_auto_follow` 逻辑，但直接写入
    /// `ChartState`：不调用公开 `set_viewport` 的广播分支、不产生 `ViewportAction`、
    /// 不递归调用 `sync_link_group`。源或目标缺少有效主 pane plot、空序列或换算失败时
    /// 本次跳过该成员且不改状态/快照/事件；否则更新自身快照并仅在状态变化时 notify 与
    /// 派发一次既有状态事件（视口与十字光标变化合并在同一批次，保持 `VisibleRangeChanged`
    /// 在 `CrosshairChanged` 前）。
    ///
    /// 十字光标映射：源 `crosshair == None` → 清除目标十字光标；源 `Some(share)` → 在目标
    /// 序列中定位包含 `share.time_ms` 的 bar，若不存在或该 bar 中心在应用后的目标视口下
    /// 落在主 plot 外（或 y 非有限）→ 清除目标十字光标；否则按归一化 y 比例映射到目标 plot。
    /// 仅当值变化才应用；不修改活动标记、Overlay、选择、工具或历史。
    pub(crate) fn apply_linked_state(&mut self, origin: &LinkViewState, cx: &mut Context<Self>) {
        let Some(plot) = self
            .last_solved
            .as_ref()
            .and_then(|solved| solved.panes.iter().find(|pane| pane.pane_id == PaneId(0)))
            .map(|pane| pane.plot)
            .filter(|plot| plot.is_valid())
        else {
            return;
        };
        if self.series.is_empty() {
            return;
        }
        let current = self.state.viewport();
        let Some(next) = viewport_for_time_window(
            &self.series,
            plot,
            current.right_padding_ratio,
            origin.time_window,
        ) else {
            // 无效时间跨度或换算后的 bar_width 越界：跳过该成员，保留其状态与快照。
            return;
        };
        let width = plot.width;
        let clamped = clamp_viewport(next, self.series.len(), width);
        let auto_follow = is_auto_follow(&clamped, self.series.len(), width);
        let mut changed = false;
        if clamped != current {
            changed |= self.state.apply(Action::SetViewport(clamped));
        }
        changed |= self.state.apply(Action::SetAutoFollow(auto_follow));
        let target_crosshair = self.linked_crosshair(origin.crosshair, &clamped, plot);
        if target_crosshair != self.state.crosshair() {
            changed |= self.state.apply(Action::SetCrosshair(target_crosshair));
        }
        // 对端把应用后的窗口记为自身快照，避免下一次触发把同一状态回灌给源。
        self.link_state = self.current_link_state();
        self.link_initialized = true;
        if changed {
            cx.notify();
            self.emit_chart_events();
        }
    }

    /// 把源 `crosshair` 映到本视图主 pane 的十字光标（不修改状态）。
    ///
    /// `target_viewport` 是本次应用后的目标视口（用于可见性判定：bar 中心必须在主 plot 的
    /// `[left, right]` 内）。无源十字光标、时间早于目标首根、bar 中心不在 plot 内、或 y
    /// 比例非有限/映射失败时返回 `None`（调用方据此清除目标十字光标）。
    fn linked_crosshair(
        &self,
        share: Option<CrosshairShare>,
        target_viewport: &Viewport,
        target_plot: Rect,
    ) -> Option<CrosshairState> {
        let share = share?;
        if !share.time_ms.is_finite() {
            return None;
        }
        let index = containing_bar_index(&self.series, share.time_ms)?;
        let center_x = index_to_x(target_viewport, index as f64, target_plot);
        if !center_x.is_finite() || center_x < target_plot.left() || center_x > target_plot.right()
        {
            return None;
        }
        let y = mapped_crosshair_y(target_plot, share.y_ratio)?;
        Some(CrosshairState { index, y })
    }

    /// 当前宿主事件监听器。
    pub fn event_listener(&self) -> &ChartEventListener {
        &self.event_listener
    }

    /// 设置/替换/清除宿主事件监听器；返回监听器身份或空/非空是否改变。
    ///
    /// 新安装监听器时以当前状态作为基线，不追溯历史变化；同一 `Arc` 无操作返回
    /// `false`。监听器只影响后续事件派发，不改变 Scene、缓存、notify 或图表状态。
    /// 回调同步执行，应快速返回且不得在回调内同步修改当前 View。
    pub fn set_event_listener(&mut self, listener: ChartEventListener) -> bool {
        if self.event_listener == listener {
            return false;
        }
        self.event_listener = listener;
        self.last_event_snapshot = if self.event_listener.has_handler() {
            Some(self.event_snapshot())
        } else {
            None
        };
        true
    }

    /// 追加一个事件回调并返回订阅 ID；监听器在视图内共享，可用 [`Self::unsubscribe_chart_events`]
    /// 撤销。首个回调安装时以当前状态为基线，不追溯历史；重复回调各占一个 ID。
    /// 动态增删应使用本方法或既有 `set_event_listener`，不要通过 `event_listener()` 返回的共享引用
    /// 绕过快照重设；回调同步执行且不得重入修改当前 View。
    pub fn subscribe_chart_events<F>(&mut self, handler: F) -> ChartEventSubscriptionId
    where
        F: Fn(&ChartEvent) + Send + Sync + 'static,
    {
        if !self.event_listener.has_handler() {
            self.last_event_snapshot = Some(self.event_snapshot());
        }
        self.event_listener.add_handler(handler)
    }

    /// 移除指定订阅；ID 不存在返回 false。移除最后一个回调时丢弃事件基线，
    /// 下一次订阅重新以当时状态为基线，不补发空窗期间的变化。
    pub fn unsubscribe_chart_events(&mut self, id: ChartEventSubscriptionId) -> bool {
        let removed = self.event_listener.remove_handler(id);
        if removed && !self.event_listener.has_handler() {
            self.last_event_snapshot = None;
        }
        removed
    }

    /// 清空视图上的全部事件回调并返回移除数量；丢弃基线，下一订阅重新开始。
    pub fn clear_chart_event_subscriptions(&mut self) -> usize {
        let count = self.event_listener.clear_handlers();
        self.last_event_snapshot = None;
        count
    }

    /// 当前视图监听器上的回调数量。
    pub fn chart_event_subscription_count(&self) -> usize {
        self.event_listener.handler_count()
    }

    fn event_snapshot(&self) -> EventSnapshot {
        let (undo_depth, redo_depth) = self.state.history_depth();
        EventSnapshot {
            viewport: self.state.viewport(),
            auto_follow: self.state.auto_follow(),
            range: self.visible_range(PaneId(0)),
            bar_count: self.series.len(),
            crosshair: self.state.crosshair(),
            overlays: self.state.overlays().to_vec(),
            selected: self.state.selected_overlay(),
            selected_overlays: self.state.selected_overlays().to_vec(),
            tool: self.state.active_overlay_tool(),
            markers_revision: self.markers_revision,
            hovered_marker: self.hovered_marker,
            active_marker: self.active_marker,
            realtime_status: self.realtime_status.clone(),
            panes: self.layout.panes.clone(),
            maximized: self.maximized_pane,
            history: (undo_depth > 0, redo_depth > 0, undo_depth, redo_depth),
        }
    }

    /// 比较上一次公开状态并同步派发变化事件；未设置监听器时零快照/零回调。
    fn emit_chart_events(&mut self) {
        self.emit_chart_events_with(Vec::new());
    }

    /// 比较上一次公开状态并派发状态事件，随后追加 `trailing` 动作事件。
    ///
    /// 无监听器时直接返回（不建立快照、不比较）；无基线时只写入当前快照并丢弃
    /// `trailing`，不重放历史。分隔条拖动期间不比较或更新 pane 快照，使比例在
    /// 拖动结束时与 `PaneDividerDragged` 同一批次派发。
    fn emit_chart_events_with(&mut self, trailing: Vec<ChartEvent>) {
        if !self.event_listener.has_handler() {
            return;
        }
        let Some(mut previous) = self.last_event_snapshot.take() else {
            self.last_event_snapshot = Some(self.event_snapshot());
            return;
        };
        let viewport = self.state.viewport();
        let auto_follow = self.state.auto_follow();
        let range = self.visible_range(PaneId(0));
        let bar_count = self.series.len();
        let crosshair = self.state.crosshair();
        let selected = self.state.selected_overlay();
        let selected_overlays = self.state.selected_overlays().to_vec();
        let tool = self.state.active_overlay_tool();
        let mut events = Vec::new();
        if previous.viewport != viewport
            || previous.auto_follow != auto_follow
            || previous.range != range
            || previous.bar_count != bar_count
        {
            events.push(ChartEvent::VisibleRangeChanged {
                viewport,
                auto_follow,
                range: range.clone(),
                bar_count,
            });
        }
        if previous.crosshair != crosshair {
            events.push(ChartEvent::CrosshairChanged { crosshair });
        }
        if previous.overlays.as_slice() != self.state.overlays() {
            let overlays = self.state.overlays().to_vec();
            previous.overlays = overlays.clone();
            events.push(ChartEvent::OverlaysChanged { overlays });
        }
        if previous.selected != selected || previous.selected_overlays != selected_overlays {
            events.push(ChartEvent::SelectionChanged {
                selected_overlay: selected,
                selected_overlays: selected_overlays.clone(),
            });
        }
        if previous.tool != tool {
            events.push(ChartEvent::OverlayToolChanged { tool });
        }
        let markers_revision = self.markers_revision;
        let hovered_marker = self.hovered_marker;
        let active_marker = self.active_marker;
        if previous.markers_revision != markers_revision {
            // 只有真正要发 MarkersChanged 时才复制一次完整列表。
            let markers = self.markers.clone();
            previous.markers_revision = markers_revision;
            events.push(ChartEvent::MarkersChanged { markers });
        }
        if previous.hovered_marker != hovered_marker || previous.active_marker != active_marker {
            events.push(ChartEvent::MarkerInteractionChanged {
                hovered_marker,
                active_marker,
            });
        }
        let realtime_status = self.realtime_status.clone();
        if previous.realtime_status != realtime_status {
            events.push(ChartEvent::RealtimeStatusChanged {
                status: realtime_status.clone(),
            });
            previous.realtime_status = realtime_status.clone();
        }
        if !self.divider.is_dragging() {
            let panes_changed = previous.panes.len() != self.layout.panes.len()
                || previous
                    .panes
                    .iter()
                    .zip(&self.layout.panes)
                    .any(|(previous, current)| {
                        previous.id != current.id
                            || previous.kind != current.kind
                            || previous.height_ratio != current.height_ratio
                    })
                || previous.maximized != self.maximized_pane;
            if panes_changed {
                let panes = self.layout.panes.clone();
                events.push(ChartEvent::PanesChanged {
                    panes: panes.clone(),
                    maximized: self.maximized_pane,
                });
                previous.panes = panes;
            }
            previous.maximized = self.maximized_pane;
        }
        let (undo_depth, redo_depth) = self.state.history_depth();
        let history = (undo_depth > 0, redo_depth > 0, undo_depth, redo_depth);
        if previous.history != history {
            events.push(ChartEvent::HistoryChanged {
                can_undo: history.0,
                can_redo: history.1,
                undo_depth,
                redo_depth,
            });
            previous.history = history;
        }
        events.extend(trailing);
        previous.viewport = viewport;
        previous.auto_follow = auto_follow;
        previous.range = range;
        previous.bar_count = bar_count;
        previous.crosshair = crosshair;
        previous.selected = selected;
        previous.selected_overlays = selected_overlays;
        previous.tool = tool;
        previous.hovered_marker = hovered_marker;
        previous.active_marker = active_marker;
        previous.realtime_status = realtime_status;
        self.last_event_snapshot = Some(previous);
        if events.is_empty() {
            return;
        }
        let listener = self.event_listener.clone();
        for event in &events {
            listener.dispatch(event);
        }
    }

    /// 当前 core 交互状态（跨帧 provisional：pending pan / Panning / Crosshair 等）。
    pub fn interaction(&self) -> Interaction {
        self.machine.interaction()
    }

    /// 当前 pane 配置（拖动分隔条后高度比例立即更新）。
    pub fn layout(&self) -> &ChartLayout {
        &self.layout
    }

    /// 当前坐标轴尺寸与 pane 间距选项（逻辑 px）；初始值来自 `ChartConfig.layout`。
    pub fn axis_layout_options(&self) -> AxisLayoutOptions {
        self.layout.axis_layout_options()
    }

    /// 运行时替换时间轴高度、每个外置价格轴宽度与 pane 间距（逻辑 px）。
    ///
    /// 三个值必须均有限且非负（0 合法），且至少一项变化；否则返回 false，布局、
    /// 场景缓存与状态保持不变，不请求重绘。成功时原子更新选项并按最近可用矩形
    /// 重算 `solved_layout()`、清理场景缓存、递增 UI 修订并请求重绘；不重建 Entity，
    /// 不清 Series、指标、Overlay、选择或主题，也不直接调用 `ChartState`。
    ///
    /// 缩窄绘图区后，视口保持原值，下一帧由既有状态机按自动跟随/边界规则协调；
    /// 宽度过大或空间不足时沿用 [`solve_layout`] 的限幅，绘图区/轴宽可退化为 0。
    pub fn set_axis_layout_options(
        &mut self,
        options: AxisLayoutOptions,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.layout.set_axis_layout_options(options) {
            return false;
        }
        self.after_axis_change(cx);
        true
    }

    /// 原子创建“指标窗格 + 指标实例”，成功返回新 pane id 与指标 id。
    ///
    /// 新 pane 默认高度比例 0.16、主轴为右侧 Linear，且不修改已有 pane 的比例。
    /// 新指标立即与当前 Series 同步且全部输出默认可见；创建不改动视口、选择、
    /// 活动工具或已有十字光标。任何校验失败均不留下空 pane、不改变指标集合与缓存。
    pub fn create_indicator_pane(
        &mut self,
        key: IndicatorKey,
        insert: PaneInsert,
        cx: &mut Context<Self>,
    ) -> Option<(PaneId, IndicatorId)> {
        let runtime = IndicatorRuntime::from_key(&key)?;
        self.insert_indicator_pane(runtime, insert, cx).ok()
    }

    /// 用已注册的自定义指标原子创建“指标窗格 + 指标实例”。
    ///
    /// 未知定义与非法参数保留原始构建错误；未知插入目标、id 耗尽或内部添加失败
    /// 返回带 `cannot create indicator pane` 前缀的无效错误且零副作用。
    pub fn create_registered_indicator_pane(
        &mut self,
        key: CustomIndicatorKey,
        insert: PaneInsert,
        cx: &mut Context<Self>,
    ) -> Result<(PaneId, IndicatorId), IndicatorBuildError> {
        let runtime = self.build_registered_runtime(&key)?;
        self.insert_indicator_pane(runtime, insert, cx)
    }

    fn insert_indicator_pane(
        &mut self,
        runtime: IndicatorRuntime,
        insert: PaneInsert,
        cx: &mut Context<Self>,
    ) -> Result<(PaneId, IndicatorId), IndicatorBuildError> {
        let insert_index = match insert {
            PaneInsert::End => self.layout.panes.len(),
            PaneInsert::After(target) => self
                .layout
                .panes
                .iter()
                .position(|pane| pane.id == target)
                .map(|index| index + 1)
                .ok_or_else(|| {
                    IndicatorBuildError::invalid(format!(
                        "cannot create indicator pane: unknown pane {}",
                        target.0
                    ))
                })?,
        };
        let pane_id = self.next_pane_id().ok_or_else(|| {
            IndicatorBuildError::invalid("cannot create indicator pane: no available pane id")
        })?;
        let indicator_id = self.next_indicator_id().ok_or_else(|| {
            IndicatorBuildError::invalid("cannot create indicator pane: no available indicator id")
        })?;
        self.layout.panes.insert(
            insert_index,
            Pane {
                id: pane_id,
                kind: PaneKind::Indicator(indicator_id),
                height_ratio: 0.16,
                y_axes: vec![YAxis::right_linear()],
                indicators: vec![indicator_id],
            },
        );
        if !self
            .indicators
            .add_runtime_with_axis(indicator_id, pane_id, runtime, None)
        {
            self.layout.panes.remove(insert_index);
            return Err(IndicatorBuildError::invalid(
                "cannot create indicator pane: duplicate indicator id",
            ));
        }
        let _ = self.indicators.sync_all(&self.series);
        self.refresh_solved_for_layout();
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
        Ok((pane_id, indicator_id))
    }

    fn next_pane_id(&self) -> Option<PaneId> {
        match self.layout.panes.iter().map(|pane| pane.id.0).max() {
            None => Some(PaneId(0)),
            Some(maximum) => maximum.checked_add(1).map(PaneId),
        }
    }

    /// 移除整个窗格及其指标；主图或未知 pane 返回 false 且零副作用。
    ///
    /// 成功时清理指标集合与布局引用、关闭参数弹窗、重置输入暂态、清空悬停/固定标记，
    /// 若删除的是最大化窗格则先恢复完整布局，随后刷新求解布局、失效缓存、递增修订、
    /// 请求重绘并派发既有事件。删除不重排其余 pane id。
    pub fn remove_pane(&mut self, pane: PaneId, cx: &mut Context<Self>) -> bool {
        let Some((is_main, pane_indicators)) = self
            .layout
            .panes
            .iter()
            .find(|candidate| candidate.id == pane)
            .map(|candidate| {
                (
                    matches!(candidate.kind, PaneKind::Main),
                    candidate.indicators.clone(),
                )
            })
        else {
            return false;
        };
        if is_main {
            return false;
        }
        let mut removed_ids: Vec<IndicatorId> = self
            .indicators
            .entries()
            .iter()
            .filter(|entry| entry.pane() == pane)
            .map(|entry| entry.id())
            .collect();
        for id in pane_indicators {
            if !removed_ids.contains(&id) {
                removed_ids.push(id);
            }
        }
        for id in &removed_ids {
            let _ = self.indicators.remove(*id);
        }
        self.layout.panes.retain(|candidate| candidate.id != pane);
        for remaining in &mut self.layout.panes {
            remaining.indicators.retain(|id| !removed_ids.contains(id));
            if let PaneKind::Indicator(kind_id) = remaining.kind
                && (removed_ids.contains(&kind_id) || !remaining.indicators.contains(&kind_id))
                && let Some(first) = remaining.indicators.first().copied()
            {
                remaining.kind = PaneKind::Indicator(first);
            }
        }
        self.param_dialog = None;
        self.reset_pointer_transients();
        self.hovered_marker = None;
        self.active_marker = None;
        if self.maximized_pane == Some(pane) {
            self.maximized_pane = None;
        }
        self.after_pane_layout_change(cx);
        true
    }

    /// 仅修改指定 pane 的配置高度比例；要求有限、> 0、pane 存在且值实际不同。
    ///
    /// 成功时只写完整布局配置、失效场景缓存、递增修订、请求重绘并派发 `PanesChanged`
    /// （含完整布局与当前最大化状态）；不重算已求解布局、不重置交互、不清十字光标或选择。
    /// 最大化期间仍可写隐藏 pane。
    pub fn set_pane_height_ratio(
        &mut self,
        pane: PaneId,
        ratio: f64,
        cx: &mut Context<Self>,
    ) -> bool {
        if !ratio.is_finite() || ratio <= 0.0 {
            return false;
        }
        let Some(target) = self
            .layout
            .panes
            .iter_mut()
            .find(|candidate| candidate.id == pane)
        else {
            return false;
        };
        if target.height_ratio == ratio {
            return false;
        }
        target.height_ratio = ratio;
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
        true
    }

    /// 最大化指定窗格（`Some`）或恢复正常布局（`None`）。
    ///
    /// 请求值与当前状态相同、未知 pane 或未最大化时的 `None` 返回 false 且零副作用。
    /// 成功时结束分隔条拖动、删除绘图草稿、重置输入状态机、清十字光标与悬停/固定标记，
    /// 再经共享布局更新路径重算求解布局、失效缓存、递增修订、请求重绘并派发既有事件。
    /// 不修改数据、指标集合、选择、活动工具、视口或完整布局配置。
    pub fn set_pane_maximized(&mut self, pane: Option<PaneId>, cx: &mut Context<Self>) -> bool {
        if let Some(id) = pane
            && !self.layout.panes.iter().any(|candidate| candidate.id == id)
        {
            return false;
        }
        if self.maximized_pane == pane {
            return false;
        }
        self.maximized_pane = pane;
        self.reset_pointer_transients();
        self.hovered_marker = None;
        self.active_marker = None;
        self.after_pane_layout_change(cx);
        true
    }

    /// 当前最大化的 pane；未最大化时为 None。
    pub fn maximized_pane(&self) -> Option<PaneId> {
        self.maximized_pane
    }

    /// 最近一帧求解出的布局；尚未完成首次绘制时为 None。
    pub fn solved_layout(&self) -> Option<SolvedLayout> {
        self.last_solved.clone()
    }

    /// 当前指标集合（运行时输出、可见性与参数键）。
    pub fn indicators(&self) -> &IndicatorSet {
        &self.indicators
    }

    /// 指定 pane 当前配置的 Y 轴（顺序即绘制顺序，第一个是主轴）。
    pub fn y_axes(&self, pane: PaneId) -> Option<&[YAxis]> {
        self.layout.y_axes(pane)
    }

    /// 按 pane 内稳定 id 查找当前配置的 Y 轴。
    pub fn y_axis(&self, pane: PaneId, axis_id: YAxisId) -> Option<&YAxis> {
        self.layout.y_axis(pane, axis_id)
    }

    /// 最近一帧布局下指定 pane 各轴的求解矩形；尚未布局或未知 pane 时为 None。
    pub fn y_axis_layouts(&self, pane: PaneId) -> Option<PaneYAxisLayout> {
        let solved = self.last_solved.as_ref()?;
        let layout = self.effective_layout();
        solve_y_axes(&layout, solved)
            .into_iter()
            .find(|layout| layout.pane_id == pane)
    }

    /// 最近一次已构建场景中指定 pane 的每轴独立范围；尚未绘制或未知 pane 时为 None。
    pub fn axis_scales(&self, pane: PaneId) -> Option<&PaneAxisScales> {
        self.scene_cache
            .as_ref()?
            .axis_scales
            .iter()
            .find(|scales| scales.pane_id == pane)
    }

    /// 最近一次已构建场景中指定 pane 主轴的范围；尚未绘制或未知 pane 时为 None。
    pub fn price_scale(&self, pane: PaneId) -> Option<PriceScale> {
        self.axis_scales(pane)?.primary().map(|axis| axis.scale)
    }

    /// 当前参数弹窗状态；未打开时为 None。
    pub fn param_dialog(&self) -> Option<&ParamDialog> {
        self.param_dialog.as_ref()
    }

    /// 正在拖动的分隔条索引（0 表示 pane 0 与 pane 1 之间）；未拖动为 None。
    pub fn resizing_divider(&self) -> Option<usize> {
        self.divider.divider()
    }

    /// 当前全部 Overlay（按绘制顺序）。
    pub fn overlays(&self) -> &[Overlay] {
        self.state.overlays()
    }

    /// 按 id 查找 Overlay；不存在时返回 None。
    pub fn overlay(&self, id: OverlayId) -> Option<&Overlay> {
        self.state.overlay(id)
    }

    /// 当前选中的 Overlay id；未选中时为 None。
    pub fn selected_overlay(&self) -> Option<OverlayId> {
        self.state.selected_overlay()
    }

    /// 当前事件标记（宿主传入顺序，不重排）；未调用过 replace_markers 时为空。
    pub fn markers(&self) -> &[ChartMarker] {
        &self.markers
    }

    /// 全量替换事件标记。先校验全部条目，失败时旧标记、交互状态、缓存与事件均不变；
    /// 与当前列表完全相同时不重绘。成功后 markers_revision 递增（wrapping），
    /// hovered/active 仅在对应 id 仍存在且有 detail 时保留；active 存在时 hovered 清空。
    pub fn replace_markers(
        &mut self,
        markers: Vec<ChartMarker>,
        cx: &mut Context<Self>,
    ) -> Result<(), MarkerError> {
        validate_markers(&markers)?;
        if self.markers == markers {
            return Ok(());
        }
        self.markers = markers;
        self.markers_revision = self.markers_revision.wrapping_add(1);
        let markers = &self.markers;
        let has_detail = |id: MarkerId| {
            markers
                .iter()
                .any(|marker| marker.id == id && marker.detail.is_some())
        };
        self.active_marker = self.active_marker.filter(|id| has_detail(*id));
        self.hovered_marker = self.hovered_marker.filter(|id| has_detail(*id));
        if self.active_marker.is_some() {
            self.hovered_marker = None;
        }
        self.after_marker_state_change(cx);
        Ok(())
    }

    /// 清空全部事件标记与悬停/固定状态；已是空列表时返回 false。
    pub fn clear_markers(&mut self, cx: &mut Context<Self>) -> bool {
        if self.markers.is_empty() {
            return false;
        }
        self.markers.clear();
        self.markers_revision = self.markers_revision.wrapping_add(1);
        self.hovered_marker = None;
        self.active_marker = None;
        self.after_marker_state_change(cx);
        true
    }

    /// 当前悬停预览的标记 id；active 存在时必为 None。
    pub fn hovered_marker(&self) -> Option<MarkerId> {
        self.hovered_marker
    }

    /// 当前点击固定详情的标记 id。
    pub fn active_marker(&self) -> Option<MarkerId> {
        self.active_marker
    }

    /// 只关闭固定详情卡（active -> None），不改 markers 也不主动设置 hovered；
    /// 无 active 时返回 false。成功时使场景缓存失效、请求重绘并派发事件。
    pub fn dismiss_marker_detail(&mut self, cx: &mut Context<Self>) -> bool {
        if self.active_marker.take().is_none() {
            return false;
        }
        self.after_marker_state_change(cx);
        true
    }

    /// 在最近一次已布局且带详情的标记间前后导航（默认绑定 `[` / `]`）。
    ///
    /// 没有场景缓存或没有可导航候选时返回 false，不改变状态、不派发事件；否则把
    /// `active_marker` 设为相邻候选、清空 `hovered_marker`，并走既有
    /// `after_marker_state_change` 收尾（递增 ui_revision，缓存 key 使下一帧重建，
    /// 仅在一次 `MarkerInteractionChanged` 中反映真实状态变化）。只改标记交互状态，
    /// 不写历史、不改 Overlay/视口/选择/工具/标记列表。
    fn navigate_marker(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let target = {
            let Some(cache) = self.scene_cache.as_ref() else {
                return false;
            };
            adjacent_marker(
                &self.markers,
                &cache.marker_layout,
                self.active_marker,
                forward,
            )
        };
        let Some(target) = target else {
            return false;
        };
        self.active_marker = Some(target);
        self.hovered_marker = None;
        self.after_marker_state_change(cx);
        true
    }

    /// 标记列表或悬停/固定状态变化后的统一收尾：失效场景缓存、递增 ui_revision、
    /// 请求重绘并走现有事件派发。调用方只在真实变化时调用，避免双 bump。
    /// 指定标记当前是否带 detail（只有带 detail 的标记可悬停/点击）。
    fn marker_has_detail(&self, id: MarkerId) -> bool {
        self.markers
            .iter()
            .any(|marker| marker.id == id && marker.detail.is_some())
    }

    /// 无 active 时，指针所在位置是否满足 §7.2 的让位门禁。
    fn marker_hover_allowed(&self, point: CorePoint) -> bool {
        self.state.active_overlay_tool().is_none()
            && !self.machine.has_active_pointer_session()
            && !self.divider.is_dragging()
            && self.param_dialog.is_none()
            && self.open_overlay_toolbar_group.is_none()
            && self.overlay_style_editor_layout().is_none()
            && self.overlay_hit_at(point).is_none()
    }

    /// 无 active 时，左键位置对应的可交互气泡 id；不满足门禁或未命中返回 None。
    fn marker_click_target(&self, point: CorePoint) -> Option<MarkerId> {
        if !self.marker_hover_allowed(point) {
            return None;
        }
        let layout = &self.scene_cache.as_ref()?.marker_layout;
        match resolve_left_click(layout, point, None, |id| self.marker_has_detail(id)) {
            MarkerClickOutcome::Activate(id) => Some(id),
            _ => None,
        }
    }

    /// prepaint 布局后清理不可绘制的 hovered/active（离屏、被碰撞跳过、失去 detail）。
    ///
    /// 只改交互状态：失效缓存语义已由本次重建吸收；递增 ui_revision 并请求重绘，
    /// 事件由 prepaint 随后统一 emit_chart_events 派发，不重复发。陈旧 id 不在 bubbles
    /// 中，布局本就不会为其产出卡片，因此当前缓存场景与清理后的状态一致。
    fn prune_invalid_marker_interaction(&mut self, cx: &mut Context<Self>) {
        if self.hovered_marker.is_none() && self.active_marker.is_none() {
            return;
        }
        let Some(cache) = self.scene_cache.as_ref() else {
            return;
        };
        let bubble_ids: Vec<MarkerId> = cache
            .marker_layout
            .bubbles
            .iter()
            .map(|bubble| bubble.id)
            .collect();
        let valid = |id: MarkerId| bubble_ids.contains(&id) && self.marker_has_detail(id);
        let hovered = self.hovered_marker.filter(|id| valid(*id));
        let active = self.active_marker.filter(|id| valid(*id));
        let hovered = if active.is_some() { None } else { hovered };
        if hovered == self.hovered_marker && active == self.active_marker {
            return;
        }
        self.hovered_marker = hovered;
        self.active_marker = active;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        if let Some(cache) = self.scene_cache.as_mut() {
            cache.key.hovered_marker = self.hovered_marker;
            cache.key.active_marker = self.active_marker;
            cache.key.ui_revision = self.ui_revision;
        }
    }

    /// 同步设置 hovered/active；真实变化时统一失效缓存、bump ui_revision、重绘与发事件。
    fn set_marker_interaction(
        &mut self,
        hovered: Option<MarkerId>,
        active: Option<MarkerId>,
        cx: &mut Context<Self>,
    ) -> bool {
        let hovered = if active.is_some() { None } else { hovered };
        if self.hovered_marker == hovered && self.active_marker == active {
            return false;
        }
        self.hovered_marker = hovered;
        self.active_marker = active;
        self.after_marker_state_change(cx);
        true
    }

    /// 当前是否允许产出标记详情卡：参数弹窗、Overlay 样式面板或分组菜单打开时暂隐。
    fn marker_cards_allowed(&self) -> bool {
        self.param_dialog.is_none()
            && self.open_overlay_toolbar_group.is_none()
            && self.overlay_style_editor_layout().is_none()
    }

    fn after_marker_state_change(&mut self, cx: &mut Context<Self>) {
        // 不清空 scene_cache：SceneCacheKey 已包含 markers_revision / hovered / active，
        // 下一帧 prepaint 必然重建；保留旧缓存让同一帧内连续的指针事件仍能命中气泡/卡片，
        // 避免状态刚改变时把"点当前气泡"误判为"点外部"或把悬停清成 None。
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
    }

    /// 当前活动画线工具；None 表示选择模式。
    pub fn active_overlay_tool(&self) -> Option<OverlayKind> {
        self.state.active_overlay_tool()
    }

    /// 当前 Overlay 编辑历史深度：`(可撤销条目数, 可重做条目数)`。
    pub fn history_depth(&self) -> (usize, usize) {
        self.state.history_depth()
    }

    /// 是否存在可撤销的 Overlay 历史条目（只报告历史栈能力，不包含弹窗/手势门禁）。
    pub fn can_undo(&self) -> bool {
        self.state.history_depth().0 > 0
    }

    /// 是否存在可重做的 Overlay 历史条目（只报告历史栈能力，不包含弹窗/手势门禁）。
    pub fn can_redo(&self) -> bool {
        self.state.history_depth().1 > 0
    }

    fn history_operation_blocked(&self) -> bool {
        self.param_dialog.is_some()
            || self.overlay_text_edit.is_some()
            || self.machine.has_active_pointer_session()
            || self.gesture_transaction_active
            || self.divider.is_dragging()
    }

    /// 撤销一步 Overlay 编辑。
    ///
    /// 参数弹窗打开、文本编辑中、活跃指针会话（拖动/画线/框选）或未结束的事务中
    /// 返回 false 且不修改状态。成功时恢复 Overlay 与选择、清空活动工具，保留视口、
    /// 十字光标与自动跟随，并派发 OverlaysChanged/SelectionChanged/HistoryChanged 等事件。
    pub fn undo(&mut self, cx: &mut Context<Self>) -> bool {
        if self.history_operation_blocked() || !self.state.undo() {
            return false;
        }
        self.after_history_action(cx);
        true
    }

    /// 重做一步 Overlay 编辑；门禁与事件语义同 [`Self::undo`]。
    pub fn redo(&mut self, cx: &mut Context<Self>) -> bool {
        if self.history_operation_blocked() || !self.state.redo() {
            return false;
        }
        self.after_history_action(cx);
        true
    }

    /// 清空 Overlay 撤销/重做历史；没有历史或处于事务中时返回 false。
    pub fn clear_edit_history(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.state.clear_edit_history() {
            return false;
        }
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
        true
    }

    /// 开启一个宿主 Overlay 编辑事务；事务内多个公开编辑 API 合并为一条历史。
    pub fn begin_edit_transaction(&mut self) -> bool {
        self.state.begin_edit_transaction()
    }

    /// 提交当前事务；返回是否确有事务被提交。仅当 Overlay 实际变化时压入一条历史并清空重做。
    pub fn commit_edit_transaction(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.state.commit_edit_transaction() {
            return false;
        }
        self.gesture_transaction_active = false;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
        true
    }

    /// 取消当前事务并恢复事务基线；返回是否确有事务被取消。
    pub fn cancel_edit_transaction(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.state.cancel_edit_transaction() {
            return false;
        }
        self.gesture_transaction_active = false;
        self.overlay_style_input = None;
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
        true
    }

    fn after_history_action(&mut self, cx: &mut Context<Self>) {
        self.overlay_style_input = None;
        self.open_overlay_toolbar_group = None;
        self.open_overlay_toolbar_group_from_hover = false;
        self.open_overlay_toolbar_menu_index = None;
        self.touch_overlay_gesture = None;
        self.armed_brush_click = None;
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
    }

    fn begin_gesture_transaction(&mut self) {
        if !self.gesture_transaction_active && self.state.begin_edit_transaction() {
            self.gesture_transaction_active = true;
        }
    }

    fn commit_gesture_transaction(&mut self) -> bool {
        if !self.gesture_transaction_active {
            return false;
        }
        self.gesture_transaction_active = false;
        self.state.commit_edit_transaction()
    }

    fn cancel_gesture_transaction(&mut self) -> bool {
        if !self.gesture_transaction_active {
            return false;
        }
        self.gesture_transaction_active = false;
        self.state.cancel_edit_transaction()
    }

    /// 设置或取消活动画线工具；实际变化时重置交互暂态、清十字光标并请求重绘。
    pub fn set_overlay_tool(&mut self, tool: Option<OverlayKind>, cx: &mut Context<Self>) -> bool {
        // 工具切换会丢弃正在进行的绘制/拖动：先取消手势事务并恢复基线，
        // 再应用新的工具选择。
        let cancelled_gesture = if self.gesture_transaction_active {
            let restored = self.cancel_gesture_transaction();
            self.machine.reset();
            self.machine.clear_stale_draft();
            self.scene_cache = None;
            restored
        } else {
            false
        };
        let cancels_session = tool.is_none()
            && matches!(
                self.machine.interaction(),
                Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
            );
        let clears_marker_state =
            tool.is_some() && (self.hovered_marker.is_some() || self.active_marker.is_some());
        if clears_marker_state {
            self.hovered_marker = None;
            self.active_marker = None;
            self.scene_cache = None;
        }
        let changed = self.state.apply(Action::SetOverlayTool(tool));
        if changed || cancels_session || cancelled_gesture {
            self.after_overlay_change(cx);
            return true;
        }
        if clears_marker_state {
            self.after_marker_state_change(cx);
            return true;
        }
        changed
    }

    /// 选中指定 id 的可见 Overlay；成功时返回 true 并请求重绘。
    pub fn select_overlay(&mut self, id: OverlayId, cx: &mut Context<Self>) -> bool {
        let changed = self.state.apply(Action::SelectOverlay(Some(id)));
        if changed {
            self.after_overlay_change(cx);
        }
        changed
    }

    /// 当前全部选中的 Overlay id，按绘制顺序排列；空表示无选择。
    pub fn selected_overlays(&self) -> &[OverlayId] {
        self.state.selected_overlays()
    }

    /// 用候选列表设置选择：去重、丢弃未知/隐藏 id 并按绘制顺序排序；
    /// `primary` 不在结果中时取最后一个选中对象或 `None`。变化时走统一收尾并派发事件。
    pub fn select_overlays(
        &mut self,
        ids: &[OverlayId],
        primary: Option<OverlayId>,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.state.select_overlays(ids, primary) {
            return false;
        }
        self.after_overlay_change(cx);
        true
    }

    /// 切换单个可见对象的选择状态；未知/隐藏 id 返回 false。
    pub fn toggle_overlay_selection(&mut self, id: OverlayId, cx: &mut Context<Self>) -> bool {
        if !self.state.toggle_overlay_selection(id) {
            return false;
        }
        self.after_overlay_change(cx);
        true
    }

    /// 清空全部选择；本来没有选择时返回 false。
    pub fn clear_overlay_selection(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.state.clear_overlay_selection() {
            return false;
        }
        self.after_overlay_change(cx);
        true
    }

    /// 选中全部可见对象，primary 取绘制顺序最后一个；无变化时返回 false。
    pub fn select_all_overlays(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.state.select_all_overlays() {
            return false;
        }
        self.after_overlay_change(cx);
        true
    }

    /// 在单个历史事务中应用一组选中对象编辑；无变化时不产生历史且不触发收尾。
    fn apply_selected_overlay_edit<F>(&mut self, cx: &mut Context<Self>, edit: F) -> bool
    where
        F: FnOnce(&mut ChartState) -> bool,
    {
        let began = self.state.begin_edit_transaction();
        let changed = edit(&mut self.state);
        if began {
            let _ = self.state.commit_edit_transaction();
        }
        if changed {
            self.after_overlay_change(cx);
        }
        changed
    }

    /// 删除全部选中的未锁定 Overlay；锁定对象保留并保持选中。
    /// 所有删除合并为一条历史；没有可删除对象时返回 false 且无副作用。
    pub fn delete_selected_overlays(&mut self, cx: &mut Context<Self>) -> bool {
        let ids: Vec<OverlayId> = self.state.selected_overlays().to_vec();
        if ids.is_empty() {
            return false;
        }
        self.apply_selected_overlay_edit(cx, |state| {
            let mut changed = false;
            for id in ids {
                if state.overlay(id).is_some_and(|overlay| !overlay.locked) {
                    changed |= state.apply(Action::DeleteOverlay(id));
                }
            }
            changed
        })
    }

    /// 复制全部选中对象为剪贴板片段；保留原始 id、样式、文本、锚点、锁定与可见性。
    /// 无选择时返回 None；不修改状态或历史。
    pub fn copy_selected_overlays(&self) -> Option<OverlayClipboard> {
        let overlays: Vec<Overlay> = self
            .state
            .selected_overlays()
            .iter()
            .filter_map(|id| self.state.overlay(*id).cloned())
            .collect();
        if overlays.is_empty() {
            return None;
        }
        OverlayClipboard::new(overlays).ok()
    }

    /// 剪切全部选中的未锁定对象：成功后以一个事务删除并记住片段供热键粘贴；
    /// 含任何锁定对象或没有选择时返回 None，且不改变选择、Overlay、历史或内部片段。
    pub fn cut_selected_overlays(&mut self, cx: &mut Context<Self>) -> Option<OverlayClipboard> {
        let clipboard = self.copy_selected_overlays()?;
        let ids: Vec<OverlayId> = self.state.selected_overlays().to_vec();
        if ids.iter().any(|id| {
            self.state
                .overlay(*id)
                .is_some_and(|overlay| overlay.locked)
        }) {
            return None;
        }
        let changed = self.apply_selected_overlay_edit(cx, |state| {
            let mut changed = false;
            for id in ids {
                changed |= state.apply(Action::DeleteOverlay(id));
            }
            changed
        });
        if !changed {
            return None;
        }
        self.overlay_clipboard = Some(clipboard.clone());
        Some(clipboard)
    }

    /// 把剪贴板片段中的全部对象按当前最大 id 之后分配新 id 并原子粘贴。
    ///
    /// 保留样式、文本、相对锚点与可见性，统一置为未锁定；新对象被选中（primary 为
    /// 最后一个可见新对象）。整批校验、结果与新 id 全部分配成功后才写入；整批一条历史。
    /// 任一失败（非法片段、非法偏移、id 耗尽）均零副作用。
    pub fn paste_overlays(
        &mut self,
        clipboard: &OverlayClipboard,
        offset: PasteOffset,
        cx: &mut Context<Self>,
    ) -> Result<Vec<OverlayId>, OverlayClipboardError> {
        clipboard
            .validate()
            .map_err(Self::map_clipboard_validation_error)?;
        let (time_delta, price_delta) = self.resolve_paste_offset(clipboard, offset)?;
        if !time_delta.is_finite() || !price_delta.is_finite() {
            return Err(OverlayClipboardError::InvalidOffset);
        }
        let ids = allocate_overlay_ids(self.state.overlays(), clipboard.overlays.len())
            .ok_or(OverlayClipboardError::IdExhausted)?;
        let mut pasted = Vec::with_capacity(clipboard.overlays.len());
        for (source, id) in clipboard.overlays.iter().zip(ids.iter().copied()) {
            let mut overlay = source
                .translate_anchors(time_delta, price_delta)
                .ok_or(OverlayClipboardError::InvalidOffset)?;
            overlay.id = id;
            overlay.locked = false;
            overlay.validate().map_err(OverlayClipboardError::Overlay)?;
            pasted.push(overlay);
        }
        let began = self.state.begin_edit_transaction();
        if let Err(error) = self.state.insert_overlays(pasted) {
            if began {
                let _ = self.state.cancel_edit_transaction();
            }
            return Err(OverlayClipboardError::Overlay(error));
        }
        let _ = self.state.select_overlays(&ids, ids.last().copied());
        if began {
            let _ = self.state.commit_edit_transaction();
        }
        self.after_overlay_change(cx);
        Ok(ids)
    }

    /// 再制全部选中对象：等价于不经系统剪贴板的复制+粘贴，时间偏移为当前序列相邻
    /// closed bar 时间跨度中位数 ×10、价格不变；不足两根时用 `Period::nominal_ms() × 10`，
    /// 无固定名义跨度时返回 `InsufficientBarSpacing`。不依赖十字光标，一条历史。
    pub fn duplicate_selected_overlays(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Result<Vec<OverlayId>, OverlayClipboardError> {
        let clipboard = self
            .copy_selected_overlays()
            .ok_or(OverlayClipboardError::InvalidClipboard)?;
        let time_ms = self
            .ten_bar_time_offset()
            .ok_or(OverlayClipboardError::InsufficientBarSpacing)?;
        self.paste_overlays(
            &clipboard,
            PasteOffset::Data {
                time_ms,
                price: 0.0,
            },
            cx,
        )
    }

    fn map_clipboard_validation_error(error: CoreOverlayClipboardError) -> OverlayClipboardError {
        match error {
            CoreOverlayClipboardError::InvalidOverlay { source, .. } => {
                OverlayClipboardError::Overlay(source)
            }
            CoreOverlayClipboardError::UnsupportedVersion { .. }
            | CoreOverlayClipboardError::Empty
            | CoreOverlayClipboardError::DuplicateId { .. } => {
                OverlayClipboardError::InvalidClipboard
            }
        }
    }

    fn resolve_paste_offset(
        &self,
        clipboard: &OverlayClipboard,
        offset: PasteOffset,
    ) -> Result<(f64, f64), OverlayClipboardError> {
        match offset {
            PasteOffset::None => Ok((0.0, 0.0)),
            PasteOffset::Data { time_ms, price } => {
                if time_ms.is_finite() && price.is_finite() {
                    Ok((time_ms, price))
                } else {
                    Err(OverlayClipboardError::InvalidOffset)
                }
            }
            PasteOffset::Auto => {
                if let Some((time_delta, price_delta)) = self.crosshair_paste_offset(clipboard) {
                    if time_delta.is_finite() && price_delta.is_finite() {
                        return Ok((time_delta, price_delta));
                    }
                    return Err(OverlayClipboardError::InvalidOffset);
                }
                let time_delta = self
                    .ten_bar_time_offset()
                    .ok_or(OverlayClipboardError::InsufficientBarSpacing)?;
                Ok((time_delta, 0.0))
            }
        }
    }

    /// Auto 偏移在存在主图十字光标时的包围盒中心映射；无十字光标或几何不可用时返回 None。
    fn crosshair_paste_offset(&self, clipboard: &OverlayClipboard) -> Option<(f64, f64)> {
        if !self.main_chart_visible() {
            return None;
        }
        let crosshair = self.state.crosshair()?;
        let cache = self.scene_cache.as_ref()?;
        if !cache.main_visible {
            return None;
        }
        let main_pane = self
            .layout
            .panes
            .iter()
            .find(|pane| matches!(pane.kind, PaneKind::Main))?
            .id;
        let pane_index = cache
            .solved
            .panes
            .iter()
            .position(|pane| pane.pane_id == main_pane)?;
        let plot = cache.solved.panes[pane_index].plot;
        let scale = cache.axis_scales.get(pane_index)?.primary()?.scale;
        let target_time = self.series.float_index_to_time(crosshair.index as f64)?;
        let target_price = y_to_price(&scale, crosshair.y, plot);
        if !target_time.is_finite() || !target_price.is_finite() {
            return None;
        }
        let mut min_time = f64::INFINITY;
        let mut max_time = f64::NEG_INFINITY;
        let mut min_price = f64::INFINITY;
        let mut max_price = f64::NEG_INFINITY;
        for overlay in &clipboard.overlays {
            for anchor in &overlay.anchors {
                if !anchor.time_ms.is_finite() || !anchor.price.is_finite() {
                    return None;
                }
                min_time = min_time.min(anchor.time_ms);
                max_time = max_time.max(anchor.time_ms);
                min_price = min_price.min(anchor.price);
                max_price = max_price.max(anchor.price);
            }
        }
        if !min_time.is_finite() || !max_time.is_finite() {
            return None;
        }
        let center_time = min_time / 2.0 + max_time / 2.0;
        let center_price = min_price / 2.0 + max_price / 2.0;
        Some((target_time - center_time, target_price - center_price))
    }

    /// 当前序列相邻 closed bar 时间跨度中位数 ×10；不足两根回退 `Period::nominal_ms() ×10`。
    fn ten_bar_time_offset(&self) -> Option<f64> {
        let closed = self.series.closed();
        if closed.len() >= 2 {
            let mut deltas: Vec<f64> = closed
                .windows(2)
                .map(|pair| pair[1].ts as f64 - pair[0].ts as f64)
                .filter(|delta| delta.is_finite())
                .collect();
            if !deltas.is_empty() {
                deltas.sort_by(f64::total_cmp);
                let middle = deltas.len() / 2;
                let median = if deltas.len().is_multiple_of(2) {
                    deltas[middle - 1] / 2.0 + deltas[middle] / 2.0
                } else {
                    deltas[middle]
                };
                let offset = median * 10.0;
                if offset.is_finite() {
                    return Some(offset);
                }
            }
        }
        self.series
            .period()
            .nominal_ms()
            .map(|ms| ms as f64 * 10.0)
            .filter(|offset| offset.is_finite())
    }

    /// 设置或取消全部选中对象的锁定状态；与目标值相同的对象自然跳过。
    /// 所有变更合并为一条历史；没有变化时返回 false。
    pub fn set_selected_overlays_locked(&mut self, locked: bool, cx: &mut Context<Self>) -> bool {
        let ids: Vec<OverlayId> = self.state.selected_overlays().to_vec();
        if ids.is_empty() {
            return false;
        }
        self.apply_selected_overlay_edit(cx, |state| {
            let mut changed = false;
            for id in ids {
                changed |= state.apply(Action::SetOverlayLocked { id, locked });
            }
            changed
        })
    }

    /// 设置全部选中对象的可见性；隐藏后对象从选择中移除，锁定对象同样生效。
    /// 所有变更合并为一条历史；没有变化时返回 false。
    pub fn set_selected_overlays_visible(&mut self, visible: bool, cx: &mut Context<Self>) -> bool {
        let ids: Vec<OverlayId> = self.state.selected_overlays().to_vec();
        if ids.is_empty() {
            return false;
        }
        self.apply_selected_overlay_edit(cx, |state| {
            let mut changed = false;
            for id in ids {
                changed |= state.apply(Action::SetOverlayVisible { id, visible });
            }
            changed
        })
    }

    /// 对全部选中的未锁定对象应用样式补丁：只修改补丁给出的字段，锁定对象跳过。
    /// 所有变更合并为一条历史；补丁非法或没有变化时返回 false 且无副作用。
    pub fn apply_overlay_style_patch_to_selected(
        &mut self,
        patch: OverlayStylePatch,
        cx: &mut Context<Self>,
    ) -> bool {
        let ids: Vec<OverlayId> = self.state.selected_overlays().to_vec();
        if ids.is_empty() {
            return false;
        }
        self.apply_selected_overlay_edit(cx, |state| {
            let mut changed = false;
            for id in ids {
                let Some(next) = state
                    .overlay(id)
                    .filter(|overlay| !overlay.locked)
                    .map(|overlay| patch.apply_to(&overlay.style))
                else {
                    continue;
                };
                if state
                    .overlay(id)
                    .is_some_and(|overlay| overlay.style != next)
                {
                    changed |= state.apply(Action::SetOverlayStyle { id, style: next });
                }
            }
            changed
        })
    }

    /// 删除当前选中的未锁定 Overlay；无选择或锁定/无变化时返回 false。
    pub fn delete_selected_overlay(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.state.selected_overlay() else {
            return false;
        };
        let changed = self.state.apply(Action::DeleteOverlay(id));
        if changed {
            self.after_overlay_change(cx);
        }
        changed
    }

    /// 按 id 删除指定未锁定的 Overlay；成功时返回 true 并请求重绘。
    ///
    /// 与 `delete_selected_overlay` 一致：未知 id 或锁定对象返回 false，且不调用
    /// `after_overlay_change`，Overlay 列表、选择、状态 revision、场景缓存与事件均不改变。
    /// 成功时通过 `Action::DeleteOverlay` 删除对象；若它为当前选择则清空选择，随后经
    /// `after_overlay_change` 关闭工具栏分组菜单、重置输入状态机、清理正在绘制的草稿与
    /// 十字光标、递增 ui revision 并派发 `OverlaysChanged` 与必要的 `SelectionChanged`
    /// （顺序沿用现有事件顺序）。活动画线工具本身不被该路径改变。
    /// 与强制清空全部（含锁定对象）并清空选择/活动工具的 `clear_overlays` 不同，
    /// 本方法不能删除锁定对象。
    pub fn remove_overlay(&mut self, id: OverlayId, cx: &mut Context<Self>) -> bool {
        let changed = self.state.apply(Action::DeleteOverlay(id));
        if changed {
            self.after_overlay_change(cx);
        }
        changed
    }

    /// 按条件查询 Overlay id，返回顺序与 `overlays()`（绘制顺序）一致。
    ///
    /// `filter` 中为 `None` 的维度不限制；本方法为只读查询，不解锁锁定对象、
    /// 不改变列表顺序，也不修改选择、状态 revision 或触发重绘与事件。
    pub fn overlay_ids(&self, filter: &OverlayFilter) -> Vec<OverlayId> {
        self.overlays()
            .iter()
            .filter(|overlay| filter.matches(overlay))
            .map(|overlay| overlay.id)
            .collect()
    }

    /// 按 id 批量删除未锁定的 Overlay，返回分类报告 [`OverlayRemoval`]。
    ///
    /// 同一 id 只按首次出现处理一次；`removed`、`skipped_locked`、`skipped_unknown`
    /// 各自保持首次输入顺序且无重复。锁定对象不删除并记入 `skipped_locked`，不存在的 id
    /// 记入 `skipped_unknown`；与 `clear_overlays` 不同，本方法绝不强制删除锁定对象。
    ///
    /// 只要实际删除了至少一个对象，所有删除合并为一次 `after_overlay_change` 收尾：
    /// 只递增一次 `ui_revision`、请求一次重绘并发射一批事件（一次 `OverlaysChanged`，
    /// 若被删对象包含当前选中则先清空选择并随后发射一次 `SelectionChanged`，顺序遵循
    /// 固定快照事件顺序）。若 `removed` 为空（全部跳过或输入为空），则不修改状态、
    /// 不递增 `state.revision()` / `ui_revision`、不请求重绘、不发任何事件，也不执行
    /// `after_overlay_change` 的十字光标/草稿/菜单清理副作用。
    pub fn remove_overlays(&mut self, ids: &[OverlayId], cx: &mut Context<Self>) -> OverlayRemoval {
        let mut result = OverlayRemoval::default();
        let mut seen = HashSet::with_capacity(ids.len());
        for &id in ids {
            // 去重同时保持首次输入顺序，避免重复 id 二次计入跳过列表或重复删除。
            if !seen.insert(id) {
                continue;
            }
            let Some(overlay) = self.state.overlay(id) else {
                result.skipped_unknown.push(id);
                continue;
            };
            if overlay.locked {
                result.skipped_locked.push(id);
                continue;
            }
            // 已确认存在且未锁定，正常路径必删除成功；仍按 apply 返回值记账避免误报。
            if self.state.apply(Action::DeleteOverlay(id)) {
                result.removed.push(id);
            }
        }
        if !result.removed.is_empty() {
            self.after_overlay_change(cx);
        }
        result
    }

    /// 删除所有匹配 `filter` 的 Overlay，返回与 [`Self::remove_overlays`] 相同的报告。
    ///
    /// 实现等价于先 `overlay_ids(filter)` 再 `remove_overlays`。注意：若过滤条件
    /// （例如 `locked: None` 或仅指定 `kind`）匹配到了锁定对象，它们会作为候选 id
    /// 传入批量删除并被如实记入返回值的 `skipped_locked`；未被过滤条件匹配到的锁定
    /// 对象不会出现在 `skipped_locked` 中。事件合并发射与无删除零副作用规则同
    /// [`Self::remove_overlays`]。
    pub fn remove_overlays_matching(
        &mut self,
        filter: &OverlayFilter,
        cx: &mut Context<Self>,
    ) -> OverlayRemoval {
        let ids = self.overlay_ids(filter);
        self.remove_overlays(&ids, cx)
    }

    /// 设置指定 Overlay 的锁定状态；成功时返回 true 并请求重绘。
    pub fn set_overlay_locked(
        &mut self,
        id: OverlayId,
        locked: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let changed = self.state.apply(Action::SetOverlayLocked { id, locked });
        if changed {
            self.after_overlay_change(cx);
        }
        changed
    }

    /// 设置指定 Overlay 的可见性；隐藏选中对象会同时清空选择。
    pub fn set_overlay_visible(
        &mut self,
        id: OverlayId,
        visible: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let changed = self.state.apply(Action::SetOverlayVisible { id, visible });
        if changed {
            self.after_overlay_change(cx);
        }
        changed
    }

    /// 清空全部 Overlay（含锁定对象），同时清空选择与活动工具；无变化时返回 false。
    pub fn clear_overlays(&mut self, cx: &mut Context<Self>) -> bool {
        let revision_before = self.state.revision();
        if self.state.replace_overlays(Vec::new()).is_err() {
            return false;
        }
        if self.state.revision() == revision_before {
            return false;
        }
        self.after_overlay_change(cx);
        true
    }

    /// 用给定列表原子替换全部 Overlay（宿主导入持久化数据）；成功后请求重绘。
    ///
    /// 校验、去重与 revision 变化由 core `ChartState::replace_overlays` 完成；
    /// 失败不改变当前状态。
    pub fn replace_overlays(
        &mut self,
        overlays: Vec<Overlay>,
        cx: &mut Context<Self>,
    ) -> Result<(), OverlayError> {
        self.state.replace_overlays(overlays)?;
        self.after_overlay_change(cx);
        Ok(())
    }

    /// 程序化创建一个锚点已完成的 Overlay，成功返回新分配的 id。
    ///
    /// 复用 `ChartState::add_overlay` 的完整校验与 id 分配（从 1 起最大 id + 1），
    /// 新对象使用默认样式且未锁定、可见；不改变当前选择/活动工具，也不取消正在进行的
    /// 拖拽。失败时不修改状态；成功使场景失效并请求重绘。
    pub fn create_overlay(
        &mut self,
        kind: OverlayKind,
        anchors: impl IntoIterator<Item = DataPoint>,
        cx: &mut Context<Self>,
    ) -> Result<OverlayId, OverlayError> {
        let id = self.state.add_overlay(kind, anchors)?;
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
        Ok(id)
    }

    /// 程序化更新 Overlay 样式；校验失败、未知 id 或对象锁定返回 false。
    ///
    /// 样式校验与“锁定对象不可改”语义复用 core `Action::SetOverlayStyle`；
    /// 成功后使场景失效并请求重绘，不改变选择、工具或视口。
    pub fn set_overlay_style(
        &mut self,
        id: OverlayId,
        style: OverlayStyle,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.state.apply(Action::SetOverlayStyle { id, style }) {
            return false;
        }
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
        true
    }

    /// 程序化更新文本标注/标签的文本；仅未锁定文本类、非空单行且不超上限时成功。
    ///
    /// 校验、原子更新与 revision bump 复用 `ChartState::set_overlay_text`，保持当前选择、
    /// 活动工具与视口；成功后使场景失效、发事件并请求重绘。失败不改状态。
    pub fn set_overlay_text(
        &mut self,
        id: OverlayId,
        text: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.state.set_overlay_text(id, text) {
            return false;
        }
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
        true
    }

    /// 当前处于“等待宿主回写”编辑状态的文本类 Overlay；未编辑时为 `None`。
    pub fn editing_overlay_text(&self) -> Option<OverlayId> {
        self.overlay_text_edit
    }

    /// 请求编辑指定文本类 Overlay（恢复路径：宿主模态回写）。
    ///
    /// 仅当前存在、可见、未锁定且 `kind.is_textual()` 的对象可进入；未知/非文本/隐藏/
    /// 锁定或已在编辑中返回 false 且零副作用。成功时设置等待宿主回写的编辑状态、阻止
    /// 撤销/重做与其他画布手势，并派发 `OverlayTextEditRequested { overlay, current_text }`。
    /// View 不创建内联输入框、不消费字符输入；宿主使用任意模态输入控件编辑后调用
    /// [`Self::commit_overlay_text_edit`] 或 [`Self::cancel_overlay_text_edit`]。
    pub fn begin_overlay_text_edit(&mut self, id: OverlayId, cx: &mut Context<Self>) -> bool {
        if self.overlay_text_edit.is_some() {
            return false;
        }
        let Some(overlay) = self.state.overlay(id) else {
            return false;
        };
        if !overlay.visible || overlay.locked || !overlay.kind.is_textual() {
            return false;
        }
        let current_text = overlay.text.clone().unwrap_or_default();
        // 编辑会话期间不允许残留的样式输入/弹窗/菜单与画布手势竞争输入。
        self.param_dialog = None;
        self.overlay_style_input = None;
        self.open_overlay_toolbar_group = None;
        self.open_overlay_toolbar_group_from_hover = false;
        self.open_overlay_toolbar_menu_index = None;
        self.candle_click = None;
        self.overlay_text_edit = Some(id);
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events_with(vec![ChartEvent::OverlayTextEditRequested {
            overlay: id,
            current_text,
        }]);
        true
    }

    /// 提交宿主回写的文本；仅当前编辑对象有效。
    ///
    /// 文本先经 core [`validate_overlay_text`] 校验，再经 [`ChartState::set_overlay_text`]
    /// 写入（一条历史、bump 状态 revision、失效场景缓存）；成功时清编辑状态并依次派发
    /// `OverlaysChanged` 与 `OverlayTextEditClosed { committed: true }`。校验失败、不可见、
    /// 锁定或 id 不是当前编辑对象时返回 false、保持编辑状态且零状态副作用。提交与当前
    /// 文本相同视为无变化关闭：不写历史、发 `Closed { committed: false }` 并返回 true。
    pub fn commit_overlay_text_edit(
        &mut self,
        id: OverlayId,
        text: impl Into<String>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.overlay_text_edit != Some(id) {
            return false;
        }
        let Some(overlay) = self.state.overlay(id) else {
            return false;
        };
        if !overlay.visible || overlay.locked || !overlay.kind.is_textual() {
            return false;
        }
        let text = text.into();
        if overlay.text.as_deref() == Some(text.as_str()) {
            return self.finish_overlay_text_edit(id, false, cx);
        }
        if validate_overlay_text(overlay.kind, &text).is_err() {
            return false;
        }
        if !self.state.set_overlay_text(id, text) {
            return false;
        }
        self.scene_cache = None;
        self.finish_overlay_text_edit(id, true, cx)
    }

    /// 取消本次文本编辑并清编辑状态，不写回、不产生历史；无编辑会话返回 false。
    /// 成功时派发 `OverlayTextEditClosed { overlay, committed: false }`。
    pub fn cancel_overlay_text_edit(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.overlay_text_edit else {
            return false;
        };
        self.finish_overlay_text_edit(id, false, cx)
    }

    /// 文本编辑会话唯一收尾：清编辑态、请求重绘并派发 Closed 事件（排在状态事件之后）。
    fn finish_overlay_text_edit(
        &mut self,
        id: OverlayId,
        committed: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.overlay_text_edit != Some(id) {
            return false;
        }
        self.overlay_text_edit = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events_with(vec![ChartEvent::OverlayTextEditClosed {
            overlay: id,
            committed,
        }]);
        true
    }

    /// 用当前主图 plot、viewport 与 price scale 对场景局部逻辑 px 点做 Overlay 命中。
    ///
    /// 未绘制（无 scene cache）或没有主图时返回 None。命中顺序与绘制一致：先当前选中
    /// 对象的手柄，再逆序对象本体；不可见对象不参与。
    pub fn overlay_hit_at(&self, position: CorePoint) -> Option<OverlayHit> {
        let cache = self.scene_cache.as_ref()?;
        if !cache.main_visible {
            return None;
        }
        let plot = cache.solved.panes.first()?.plot;
        let price_scale = cache.axis_scales.first()?.primary()?.scale;
        let selected = (self.state.selected_overlays().len() == 1)
            .then(|| self.state.selected_overlay())
            .flatten();
        hit_test_overlay(
            self.state.overlays(),
            selected,
            &self.series,
            &self.state.viewport(),
            plot,
            &price_scale,
            position,
        )
    }

    /// 当前选中且可见 Overlay 的手柄矩形（场景局部逻辑 px，顺序同 anchors）。
    ///
    /// 每个矩形以锚点投影为中心、半径 9 逻辑 px；锁定对象的手柄仍由场景绘制并在此
    /// 返回（次要颜色），但 core 不会把手柄命中用于拖拽。画笔没有逐点手柄，始终返回空；
    /// 尚未绘制时为空。
    pub fn overlay_handle_rects(&self) -> Vec<OverlayHandleRect> {
        if self.state.selected_overlays().len() != 1 {
            return Vec::new();
        }
        let Some(overlay_id) = self.state.selected_overlay() else {
            return Vec::new();
        };
        let Some(overlay) = self.state.overlay(overlay_id) else {
            return Vec::new();
        };
        if !overlay.visible || overlay.kind.is_freehand() {
            return Vec::new();
        }
        let Some(cache) = self.scene_cache.as_ref() else {
            return Vec::new();
        };
        if !cache.main_visible {
            return Vec::new();
        }
        let Some(plot) = cache.solved.panes.first().map(|pane| pane.plot) else {
            return Vec::new();
        };
        let Some(price_scale) = cache
            .axis_scales
            .first()
            .and_then(PaneAxisScales::primary)
            .map(|axis| axis.scale)
        else {
            return Vec::new();
        };
        let viewport = self.state.viewport();
        let Some(points) =
            overlay_screen_points(&self.series, &viewport, plot, &price_scale, overlay)
        else {
            return Vec::new();
        };
        points
            .iter()
            .enumerate()
            .filter_map(|(anchor, point)| {
                let (x, y) = (point.x, point.y);
                if !x.is_finite() || !y.is_finite() {
                    return None;
                }
                Some(OverlayHandleRect {
                    overlay_id,
                    anchor,
                    rect: Rect::new(
                        x - OVERLAY_HANDLE_HIT_RADIUS,
                        y - OVERLAY_HANDLE_HIT_RADIUS,
                        OVERLAY_HANDLE_HIT_RADIUS * 2.0,
                        OVERLAY_HANDLE_HIT_RADIUS * 2.0,
                    ),
                })
            })
            .collect()
    }

    /// 最近一帧 prepaint 记录的 Overlay 工具栏布局（窗口局部逻辑 px）。
    ///
    /// `overlay_toolbar == false` 或尚未绘制时返回 None；active/enabled 始终按当前
    /// state 实时计算，rect 与该帧真实 GPUI 布局一致。
    pub fn overlay_toolbar_layout(&self) -> Option<OverlayToolbarLayout> {
        let mut layout = self.toolbar_layout.clone()?;
        for button in &mut layout.buttons {
            button.active = self.overlay_toolbar_action_active(button.action);
            button.enabled = self.overlay_toolbar_action_enabled(button.action);
        }
        Some(layout)
    }

    /// 指定动作按钮在最近一帧布局中的窗口局部矩形；尚未绘制或未启用工具栏时为 None。
    pub fn overlay_toolbar_button_rect(&self, action: OverlayToolbarAction) -> Option<Rect> {
        self.overlay_toolbar_layout()?
            .buttons
            .into_iter()
            .find(|button| button.action == action)
            .map(|button| button.rect)
    }

    /// 当前展开的分组菜单；未启用分组模式、无展开或参数弹窗占用时不返回。
    pub fn expanded_overlay_tool_group(&self) -> Option<OverlayToolGroup> {
        if !self.config.overlay_toolbar
            || !self.config.overlay_toolbar_groups
            || self.param_dialog.is_some()
        {
            return None;
        }
        self.open_overlay_toolbar_group
    }

    /// 切换分组菜单：同组再次调用收起，不同组直接切换到新组。仅影响 GPUI 过渡状态，
    /// 不清选择/活动工具/视口、不改变 core revision、不发出 ChartEvent。未启用分组模式
    /// 或参数弹窗打开时返回 false。打开分组菜单时会退出未提交的自定义颜色 hex 输入态。
    pub fn toggle_overlay_tool_group(
        &mut self,
        group: OverlayToolGroup,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.config.overlay_toolbar
            || !self.config.overlay_toolbar_groups
            || self.param_dialog.is_some()
        {
            return false;
        }
        let next = if self.open_overlay_toolbar_group == Some(group) {
            None
        } else {
            Some(group)
        };
        self.open_overlay_toolbar_group = next;
        self.open_overlay_toolbar_group_from_hover = false;
        self.open_overlay_toolbar_menu_index = None;
        if next.is_some() {
            // 分组菜单与 hex 输入互斥：否则方向键/Enter/Escape 会先被 hex 输入分支吞掉。
            self.overlay_style_input = None;
        }
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }

    /// 收起当前分组菜单；原本已关闭时返回 false。
    pub fn close_overlay_tool_group(&mut self, cx: &mut Context<Self>) -> bool {
        self.open_overlay_toolbar_group_from_hover = false;
        self.open_overlay_toolbar_menu_index = None;
        if self.open_overlay_toolbar_group.take().is_some() {
            self.ui_revision = self.ui_revision.wrapping_add(1);
            cx.notify();
            true
        } else {
            false
        }
    }

    /// 菜单已展开时，指针悬停到另一分组按钮会直接切换到该组并清除待确认高亮。
    /// 菜单未展开、悬停同一组、未启用分组模式或参数弹窗占用时返回 false 且无状态变化。
    /// 只改 GPUI 过渡状态并请求重绘，不抢焦点、不改核心状态/选择/工具/视口、不发事件。
    fn hover_overlay_tool_group(
        &mut self,
        group: OverlayToolGroup,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.config.overlay_toolbar
            || !self.config.overlay_toolbar_groups
            || self.param_dialog.is_some()
        {
            return false;
        }
        let Some(open_group) = self.open_overlay_toolbar_group else {
            return false;
        };
        if open_group == group {
            return false;
        }
        self.open_overlay_toolbar_group = Some(group);
        self.open_overlay_toolbar_group_from_hover = true;
        self.open_overlay_toolbar_menu_index = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }

    /// 鼠标点击分组按钮：若菜单刚由悬停切换而来，首次点击将其固定为正常展开，
    /// 清空待确认高亮；否则沿用公开 toggle 语义（同组再点收起、不同组打开、参数弹窗/禁用时 false）。
    fn click_overlay_tool_group(
        &mut self,
        group: OverlayToolGroup,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.config.overlay_toolbar
            && self.config.overlay_toolbar_groups
            && self.param_dialog.is_none()
            && self.open_overlay_toolbar_group == Some(group)
            && self.open_overlay_toolbar_group_from_hover
        {
            self.open_overlay_toolbar_group_from_hover = false;
            self.open_overlay_toolbar_menu_index = None;
            self.ui_revision = self.ui_revision.wrapping_add(1);
            cx.notify();
            return true;
        }
        self.toggle_overlay_tool_group(group, cx)
    }

    /// 分组 Overlay 工具栏的只读布局（窗口局部逻辑 px）；仅工具栏与分组模式均开启且已有
    /// 一帧图表 bounds 时为 Some。展开菜单时同时返回顶层按钮与菜单项，状态按当前选择、
    /// 工具、锁定与主题实时计算。平铺模式仍使用 [`Self::overlay_toolbar_layout`]。
    pub fn overlay_grouped_toolbar_layout(&self) -> Option<OverlayGroupedToolbarLayout> {
        if !self.config.overlay_toolbar || !self.config.overlay_toolbar_groups {
            return None;
        }
        let open_group = self
            .open_overlay_toolbar_group
            .filter(|_| self.param_dialog.is_none());
        let mut layout = layout_grouped_toolbar(
            self.last_chart_bounds?,
            self.config.theme_toggle,
            open_group,
            self.config.locale,
        );
        let active_tool = self.toolbar_active_overlay_tool();
        for button in &mut layout.buttons {
            match button.entry {
                OverlayGroupedToolbarEntry::Action(action) => {
                    button.active = self.overlay_toolbar_action_active(action);
                    button.enabled = self.overlay_toolbar_action_enabled(action);
                    button.expanded = false;
                }
                OverlayGroupedToolbarEntry::Group(group) => {
                    button.active = active_tool.is_some_and(|tool| group.contains_tool(tool));
                    button.enabled = true;
                    button.expanded = open_group == Some(group);
                }
            }
        }
        if let Some(menu) = layout.menu.as_mut() {
            menu.highlighted_index = self
                .open_overlay_toolbar_menu_index
                .filter(|&index| index < menu.items.len());
            for item in &mut menu.items {
                item.active = match item.action {
                    OverlayToolbarAction::Tool(tool) => active_tool == Some(tool),
                    _ => false,
                };
                item.enabled = self.overlay_toolbar_action_enabled(item.action);
            }
        }
        Some(layout)
    }

    /// 最近一帧中选中 Overlay 的样式编辑面板只读布局（窗口局部逻辑 px）。
    ///
    /// 仅当 `overlay_style_editor = true`、已选中 Overlay、未打开参数弹窗且图表区域足够时
    /// 返回 Some。控件按当前样式实时给出 active；锁定对象全部 enabled=false，工具不使用的
    /// 填充/百分比标签开关也禁用。面板是 GPUI 覆盖层，不影响 Scene 图元与图表 bounds。
    pub fn overlay_style_editor_layout(&self) -> Option<OverlayStyleEditorLayout> {
        if !self.config.overlay_style_editor || self.param_dialog.is_some() {
            return None;
        }
        // 画笔从按下建立草稿到提交/删除期间不展示样式面板：鼠标单击会在按下时创建
        // 单点草稿并选中它，松开时草稿被删除；若按普通选中对象显示面板，面板会在
        // 单击瞬间一闪而过。鼠标路径由 armed_brush_click 标记，触摸拖动等路径由
        // DrawingOverlay 的草稿类型识别；提交笔迹后再按正常选中对象显示。
        let brush_drawing = self.armed_brush_click.is_some()
            || matches!(
                self.machine.interaction(),
                Interaction::DrawingOverlay { id, .. }
                    if self
                        .state
                        .overlay(id)
                        .is_some_and(|overlay| overlay.kind == OverlayKind::Brush)
            );
        if brush_drawing {
            return None;
        }
        let id = self.state.selected_overlay()?;
        let overlay = self.state.overlay(id)?;
        overlay_style_editor_layout(self.last_chart_bounds?, Some(overlay), self.config.locale)
    }

    /// 样式编辑面板中指定动作控件的矩形；未显示或动作不在面板中时为 None。
    pub fn overlay_style_editor_control_rect(
        &self,
        action: OverlayStyleEditorAction,
    ) -> Option<Rect> {
        self.overlay_style_editor_layout()?
            .control(action)
            .map(|control| control.rect)
    }

    /// 当前显示中样式面板的自定义颜色 hex 输入框矩形（窗口局部逻辑 px）；面板未显示时为 None。
    pub fn overlay_style_hex_input_rect(&self) -> Option<Rect> {
        self.overlay_style_editor_layout()
            .map(|layout| layout.hex_input_rect)
    }

    /// 面板显示且自定义颜色 hex 输入态激活时返回 `Some((缓冲文本, 是否有解析错误))`，否则返回 `None`。
    ///
    /// 只读查询，供测试、无障碍与宿主检查输入进度；缓冲与错误标记不进入 core Scene 或事件。
    pub fn overlay_style_hex_input_state(&self) -> Option<(&str, bool)> {
        self.overlay_style_editor_layout()?;
        self.overlay_style_input
            .as_ref()
            .map(|input| (input.text.as_str(), input.error))
    }

    /// 将当前选中 Overlay 的颜色设为解析后的 hex（`#RRGGBB` 或 `#RRGGBBAA`）。
    ///
    /// 解析失败返回 `Err(HexColorError)` 且不修改任何状态；解析成功后：
    /// - 未选中 Overlay、对象已锁定或颜色未发生变化返回 `Ok(false)`；
    /// - 颜色已更新返回 `Ok(true)`（经 `set_overlay_style` 原子提交并派发变更事件）。
    pub fn set_selected_overlay_hex_color(
        &mut self,
        hex: &str,
        cx: &mut Context<Self>,
    ) -> Result<bool, HexColorError> {
        let color = parse_hex_color(hex)?;
        let Some(id) = self.state.selected_overlay() else {
            return Ok(false);
        };
        let Some(overlay) = self.state.overlay(id) else {
            return Ok(false);
        };
        if overlay.locked {
            return Ok(false);
        }
        let next = OverlayStyle {
            color: OverlayColor::Custom(color),
            ..overlay.style
        };
        Ok(self.set_overlay_style(id, next, cx))
    }

    /// 执行样式编辑面板动作，成功返回 true。
    ///
    /// 所有修改经 `set_overlay_style` 校验并原子提交，保留选择、活动工具和视口；
    /// 未选中、对象锁定、无实际变化、非法颜色或非法线宽（非 `0.5..=8.0` 或非有限值）
    /// 返回 false。填充/百分比标签动作只对支持相应字段的工具生效，保证禁用控件与 API
    /// 行为一致。`Close` 仅取消当前选中并退出 hex 输入态（不删除对象、不改样式），
    /// 选中清除返回 true。
    pub fn apply_overlay_style_editor_action(
        &mut self,
        action: OverlayStyleEditorAction,
        cx: &mut Context<Self>,
    ) -> bool {
        if action == OverlayStyleEditorAction::Close {
            let changed = self.state.apply(Action::SelectOverlay(None));
            let had_input = self.overlay_style_input.take().is_some();
            if changed {
                self.after_overlay_change(cx);
            } else if had_input {
                cx.notify();
            }
            return changed;
        }
        let Some(id) = self.state.selected_overlay() else {
            return false;
        };
        let Some(overlay) = self.state.overlay(id) else {
            return false;
        };
        if overlay.locked
            || (action == OverlayStyleEditorAction::ToggleFill && !overlay.kind.supports_fill())
            || (action == OverlayStyleEditorAction::ToggleShowLabels
                && !overlay.kind.supports_percentage_labels())
        {
            return false;
        }
        let style = overlay.style;
        let Some(next) = apply_style_action(style, action) else {
            return false;
        };
        self.set_overlay_style(id, next, cx)
    }

    /// 执行一个工具栏动作：统一走本 View 的公开 overlay API（不直接改 Overlay 字段）。
    pub fn apply_overlay_toolbar_action(
        &mut self,
        action: OverlayToolbarAction,
        cx: &mut Context<Self>,
    ) -> bool {
        let closed_menu = self.open_overlay_toolbar_group.take().is_some();
        self.open_overlay_toolbar_group_from_hover = false;
        self.open_overlay_toolbar_menu_index = None;
        let changed = match action {
            OverlayToolbarAction::Select => self.set_overlay_tool(None, cx),
            OverlayToolbarAction::Tool(tool) => self.set_overlay_tool(Some(tool), cx),
            OverlayToolbarAction::DeleteSelected => self.delete_selected_overlays(cx),
            OverlayToolbarAction::ToggleSelectedLocked => {
                if self.state.selected_overlays().is_empty() {
                    return false;
                }
                let all_locked = self.state.selected_overlays().iter().all(|id| {
                    self.state
                        .overlay(*id)
                        .is_some_and(|overlay| overlay.locked)
                });
                self.set_selected_overlays_locked(!all_locked, cx)
            }
            OverlayToolbarAction::ToggleTheme => self.toggle_theme(cx),
        };
        if closed_menu && !changed {
            self.ui_revision = self.ui_revision.wrapping_add(1);
            cx.notify();
        }
        changed
    }

    fn compute_overlay_toolbar_layout(&self, chart_bounds: Bounds<Pixels>) -> OverlayToolbarLayout {
        let mut actions = OVERLAY_TOOLBAR_ACTIONS.to_vec();
        if self.config.theme_toggle {
            actions.push(OverlayToolbarAction::ToggleTheme);
        }
        let width = chart_bounds.size.width.to_f64();
        let width = if width.is_finite() && width > 0.0 {
            width
        } else {
            0.0
        };
        // 与 GPUI `flex_wrap` 的换行规则一致：每行放得下几个 60px 按钮就放几个。
        let per_row = ((width / OVERLAY_TOOLBAR_BUTTON_WIDTH).floor() as usize).max(1);
        let rows = actions.len().div_ceil(per_row).max(1);
        let total_height = rows as f64 * OVERLAY_TOOLBAR_HEIGHT;
        let rect = Rect::new(
            chart_bounds.origin.x.to_f64(),
            chart_bounds.origin.y.to_f64() - total_height,
            width,
            total_height,
        );
        let buttons = actions
            .into_iter()
            .enumerate()
            .map(|(index, action)| {
                let row = index / per_row;
                let column = index % per_row;
                OverlayToolbarButtonLayout {
                    action,
                    label: action.label_for(self.config.locale),
                    rect: Rect::new(
                        rect.left() + column as f64 * OVERLAY_TOOLBAR_BUTTON_WIDTH,
                        rect.top() + row as f64 * OVERLAY_TOOLBAR_HEIGHT,
                        OVERLAY_TOOLBAR_BUTTON_WIDTH,
                        OVERLAY_TOOLBAR_HEIGHT,
                    ),
                    active: self.overlay_toolbar_action_active(action),
                    enabled: self.overlay_toolbar_action_enabled(action),
                }
            })
            .collect();
        OverlayToolbarLayout { rect, buttons }
    }

    /// 工具栏高亮使用的活动工具：画笔按下后到松开恢复前，核心活动工具已被一次性
    /// 语义清空，但工具栏仍应保持画笔/对应分组高亮，避免点击瞬间的闪烁。
    fn toolbar_active_overlay_tool(&self) -> Option<OverlayKind> {
        self.state
            .active_overlay_tool()
            .or_else(|| self.armed_brush_click.map(|_| OverlayKind::Brush))
    }

    fn overlay_toolbar_action_active(&self, action: OverlayToolbarAction) -> bool {
        match action {
            OverlayToolbarAction::Select => self.toolbar_active_overlay_tool().is_none(),
            OverlayToolbarAction::Tool(tool) => self.toolbar_active_overlay_tool() == Some(tool),
            OverlayToolbarAction::DeleteSelected => false,
            OverlayToolbarAction::ToggleSelectedLocked => self
                .state
                .selected_overlay()
                .and_then(|id| self.state.overlay(id))
                .is_some_and(|overlay| overlay.locked),
            OverlayToolbarAction::ToggleTheme => self.is_light_theme(),
        }
    }

    fn overlay_toolbar_action_enabled(&self, action: OverlayToolbarAction) -> bool {
        match action {
            OverlayToolbarAction::Select | OverlayToolbarAction::Tool(_) => true,
            OverlayToolbarAction::DeleteSelected => self
                .state
                .selected_overlay()
                .and_then(|id| self.state.overlay(id))
                .is_some_and(|overlay| !overlay.locked),
            OverlayToolbarAction::ToggleSelectedLocked => self.state.selected_overlay().is_some(),
            OverlayToolbarAction::ToggleTheme => true,
        }
    }

    fn after_overlay_change(&mut self, cx: &mut Context<Self>) {
        // 对象在编辑期间被删除/隐藏/锁定（或替换为不可编辑对象）时自动取消编辑；
        // 仍可编辑则保持等待宿主回写。Closed 事件与本次状态事件同批、排在状态事件之后。
        let mut trailing = Vec::new();
        if let Some(id) = self.overlay_text_edit {
            let still_editable = self.state.overlay(id).is_some_and(|overlay| {
                overlay.visible && !overlay.locked && overlay.kind.is_textual()
            });
            if !still_editable {
                self.overlay_text_edit = None;
                trailing.push(ChartEvent::OverlayTextEditClosed {
                    overlay: id,
                    committed: false,
                });
            }
        }
        // 公开编辑 API 在手势进行中调用时，把手势已产生的编辑与会话一并提交，
        // 随后重置指针暂态，避免事务悬挂。工具切换已在入口取消事务。
        let _ = self.commit_gesture_transaction();
        // 仅在选中对象切换/消失/转为锁定时退出 hex 输入；删除其它对象或改样式不打断输入。
        let stale_hex_input = self.overlay_style_input.as_ref().is_some_and(|input| {
            self.state.selected_overlay() != Some(input.overlay_id)
                || self
                    .state
                    .overlay(input.overlay_id)
                    .is_none_or(|overlay| overlay.locked)
        });
        if stale_hex_input {
            self.overlay_style_input = None;
        }
        self.open_overlay_toolbar_group = None;
        self.open_overlay_toolbar_group_from_hover = false;
        self.open_overlay_toolbar_menu_index = None;
        self.touch_overlay_gesture = None;
        self.armed_brush_click = None;
        // reset() 无法访问 ChartState；在 View 层同步删除正在绘制的草稿，避免工具切换/
        // 工具栏操作后留下一个未完成的 anchor 占位对象。
        let draft_id = match self.machine.interaction() {
            Interaction::DrawingOverlay { id, .. } => Some(id),
            _ => None,
        };
        self.machine.reset();
        if let Some(id) = draft_id {
            let _ = self.state.apply(Action::DeleteOverlay(id));
        }
        self.machine.clear_stale_draft();
        let _ = self.state.apply(Action::SetCrosshair(None));
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events_with(trailing);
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

    /// 设置指标单输出的样式覆盖；未知 id、输出越界、线宽非法或与当前样式相同时返回 false 且不请求重绘。
    ///
    /// 成功写入时清理场景缓存、递增 `ui_revision` 并 `cx.notify()`；未重绘前 `export_svg` 返回 `NotRendered`。
    pub fn set_indicator_output_style(
        &mut self,
        id: IndicatorId,
        output: usize,
        style: IndicatorOutputStyle,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.indicators.set_output_style(id, output, style) {
            return false;
        }
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }

    /// 清除指标单输出的样式覆盖（恢复默认颜色与线宽）；语义同 [`Self::set_indicator_output_style`]。
    pub fn clear_indicator_output_style(
        &mut self,
        id: IndicatorId,
        output: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        self.set_indicator_output_style(id, output, IndicatorOutputStyle::default(), cx)
    }

    /// 查询指标单输出当前的样式覆盖；未知 id 或 `output` 越界返回 `None`。
    ///
    /// 输出存在但未设置覆盖时返回 `Some(IndicatorOutputStyle::default())`。
    pub fn indicator_output_style(
        &self,
        id: IndicatorId,
        output: usize,
    ) -> Option<IndicatorOutputStyle> {
        self.indicators
            .entry(id)
            .and_then(|entry| (output < entry.outputs().len()).then(|| entry.output_style(output)))
    }

    /// 按当前 `IndicatorSet` 顺序导出全部指标实例的配置快照（含内置与自定义、可见性与样式覆盖）。
    ///
    /// 只读方法：不 bump `ui_revision` / 指标 revision、不失效场景缓存，也不触发 `cx.notify()`。
    pub fn indicator_snapshots(&self) -> Vec<IndicatorSnapshot> {
        self.indicators.snapshots()
    }

    /// 按当前 `IndicatorSet` 条目顺序导出指标实例 id 与配置快照（供 workspace 捕获）。
    ///
    /// 只读方法：不 bump `ui_revision` / 指标 revision、不失效场景缓存，也不触发 `cx.notify()`。
    pub fn indicator_instances(&self) -> Vec<WorkspaceIndicator> {
        self.indicators
            .entries()
            .iter()
            .map(|entry| WorkspaceIndicator {
                id: entry.id(),
                snapshot: IndicatorSnapshot::from_entry(entry),
            })
            .collect()
    }

    /// 将已通过格式校验的工作区快照原子恢复到当前 View（由 [`crate::workspace_store::apply_workspace`] 调用）。
    ///
    /// 所有布局/指标构建与校验在提交前完成；任何错误都不修改 View。提交只替换工作区纳入的字段，
    /// 并清理选择/工具/参数弹窗/悬停标记/十字光标/交互暂态；保留数据、视口、自动跟随、
    /// 主题基色、语言、快捷键与宿主 markers 列表。
    pub(crate) fn apply_workspace_state(
        &mut self,
        envelope: &WorkspaceEnvelope,
        options: &RestoreOptions,
        cx: &mut Context<Self>,
    ) -> Result<RestoreReport, WorkspaceError> {
        let restored_time_zone =
            crate::workspace_store::chart_time_zone_from_workspace(&envelope.time_zone)?;
        if envelope.panes.len() != self.layout.panes.len() {
            return Err(WorkspaceError::PaneMismatch {
                reason: format!(
                    "expected {} panes, found {}",
                    self.layout.panes.len(),
                    envelope.panes.len()
                ),
            });
        }
        for (index, (current, restored)) in
            self.layout.panes.iter().zip(&envelope.panes).enumerate()
        {
            if current.id != restored.pane {
                return Err(WorkspaceError::PaneMismatch {
                    reason: format!(
                        "pane at index {index} id mismatch: expected {}, found {}",
                        current.id.0, restored.pane.0
                    ),
                });
            }
            if current.kind != restored.kind {
                return Err(WorkspaceError::PaneMismatch {
                    reason: format!("pane {} kind mismatch", current.id.0),
                });
            }
        }

        let mut restored_indicators = IndicatorSet::new();
        let mut skipped = Vec::new();
        let mut skipped_ids = Vec::new();
        for (index, indicator) in envelope.indicators.iter().enumerate() {
            let snapshot = &indicator.snapshot;
            let runtime = match &snapshot.spec {
                IndicatorSnapshotSpec::Builtin { .. } => {
                    let key = snapshot
                        .spec
                        .builtin_key()
                        .expect("builtin snapshot always has a key");
                    match IndicatorRuntime::from_key(&key) {
                        Some(runtime) => runtime,
                        None => {
                            return Err(WorkspaceError::InvalidIndicator {
                                index,
                                id: indicator.id,
                                reason: "invalid builtin indicator params".to_owned(),
                            });
                        }
                    }
                }
                IndicatorSnapshotSpec::Custom { definition, params } => {
                    let key = CustomIndicatorKey::new(definition.clone(), params.iter().copied());
                    match self.build_registered_runtime(&key) {
                        Ok(runtime) => runtime,
                        Err(IndicatorBuildError::UnknownDefinition(missing)) => {
                            if options.strategy == RestoreStrategy::SkipUnknown {
                                skipped.push(SkippedIndicator {
                                    index,
                                    id: indicator.id,
                                    definition: Some(missing.clone()),
                                    reason: format!(
                                        "unknown indicator definition `{}`",
                                        missing.as_str()
                                    ),
                                });
                                skipped_ids.push((index, indicator.id));
                                continue;
                            }
                            return Err(WorkspaceError::UnknownIndicator {
                                index,
                                id: indicator.id,
                                definition: Some(missing),
                                reason: "unknown indicator definition".to_owned(),
                            });
                        }
                        Err(other) => {
                            return Err(WorkspaceError::InvalidIndicator {
                                index,
                                id: indicator.id,
                                reason: other.to_string(),
                            });
                        }
                    }
                }
            };
            let output_len = runtime.outputs().len();
            if snapshot.outputs.len() > output_len {
                return Err(WorkspaceError::InvalidIndicator {
                    index,
                    id: indicator.id,
                    reason: format!(
                        "outputs length {} exceeds runtime outputs {output_len}",
                        snapshot.outputs.len()
                    ),
                });
            }
            if !restored_indicators.add_runtime_with_axis(
                indicator.id,
                snapshot.pane,
                runtime,
                snapshot.y_axis_id,
            ) {
                return Err(WorkspaceError::InvalidIndicator {
                    index,
                    id: indicator.id,
                    reason: "indicator id is duplicated or invalid".to_owned(),
                });
            }
            for (output, entry) in snapshot.outputs.iter().enumerate() {
                let _ = restored_indicators.set_visible(indicator.id, output, entry.visible);
                if let Some(style) = entry.style {
                    let _ = restored_indicators.set_output_style(indicator.id, output, style);
                }
            }
        }

        for (index, id) in &skipped_ids {
            if let Some(pane) = envelope
                .panes
                .iter()
                .find(|pane| matches!(pane.kind, PaneKind::Indicator(target) if target == *id))
            {
                return Err(WorkspaceError::SkippedIndicatorInUse {
                    index: *index,
                    id: *id,
                    pane: pane.pane,
                });
            }
            if let Some(pane) = self
                .layout
                .panes
                .iter()
                .find(|pane| pane.indicators.contains(id))
            {
                return Err(WorkspaceError::SkippedIndicatorInUse {
                    index: *index,
                    id: *id,
                    pane: pane.id,
                });
            }
        }

        let mut layout = self.layout.clone();
        for (pane, restored) in layout.panes.iter_mut().zip(&envelope.panes) {
            pane.height_ratio = restored.height_ratio;
            pane.y_axes = restored.y_axes.clone();
            pane.indicators = envelope
                .indicators
                .iter()
                .filter(|indicator| {
                    indicator.snapshot.pane == pane.id
                        && !skipped_ids
                            .iter()
                            .any(|(_, skipped)| *skipped == indicator.id)
                })
                .map(|indicator| indicator.id)
                .collect();
        }
        let _ = restored_indicators.sync_all(&self.series);

        self.state
            .replace_overlays(envelope.overlays.overlays.clone())
            .map_err(|source| WorkspaceError::InvalidOverlay { index: 0, source })?;
        let _ = self.state.apply(Action::SetCrosshair(None));
        self.layout = layout;
        self.indicators = restored_indicators;
        self.config.chart_style = envelope.chart_style;
        self.config.display = envelope.display;
        self.config.time_zone = restored_time_zone;
        self.config.theme_overrides = envelope.theme_overrides;
        self.theme = envelope.theme_overrides.apply_to(&self.theme_base);
        self.theme_revision = self.theme_revision.wrapping_add(1);
        self.text_cache.clear();
        self.gesture_transaction_active = false;
        self.machine.reset();
        self.machine.clear_stale_draft();
        self.param_dialog = None;
        self.overlay_style_input = None;
        let mut trailing = Vec::new();
        if let Some(id) = self.overlay_text_edit.take() {
            trailing.push(ChartEvent::OverlayTextEditClosed {
                overlay: id,
                committed: false,
            });
        }
        self.divider = DividerMachine::new();
        self.hovered_marker = None;
        self.active_marker = None;
        self.viewport_gesture_pane = None;
        self.candle_click = None;
        self.touch_overlay_gesture = None;
        self.armed_brush_click = None;
        self.open_overlay_toolbar_group = None;
        self.open_overlay_toolbar_group_from_hover = false;
        self.open_overlay_toolbar_menu_index = None;
        self.refresh_solved_for_layout();
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events_with(trailing);
        Ok(RestoreReport {
            skipped_indicators: skipped,
        })
    }
    /// 运行时向 pane 追加一个 Y 轴实例；重复 id 或未知 pane 返回 false 且不修改状态。
    ///
    /// 成功时清理场景缓存、递增 ui revision、按最近可用矩形刷新布局并请求重绘；
    /// 不修改视口、指标或 Overlay。`pane.y_axes` 为空时新轴成为主轴。
    pub fn add_y_axis(&mut self, pane: PaneId, axis: YAxis, cx: &mut Context<Self>) -> bool {
        if !self.layout.add_y_axis(pane, axis) {
            return false;
        }
        self.after_axis_change(cx);
        true
    }

    /// 运行时按 id 替换 pane 的一个 Y 轴配置（侧、内外置、模式）；未知 id 或值相同返回 false。
    pub fn update_y_axis(&mut self, pane: PaneId, axis: YAxis, cx: &mut Context<Self>) -> bool {
        if !self.layout.update_y_axis(pane, axis) {
            return false;
        }
        self.after_axis_change(cx);
        true
    }

    /// 运行时删除 pane 的一个 Y 轴实例；未知 id 返回 false。
    ///
    /// 成功时把该 pane 上显式绑定到被删轴的指标重置为「主轴」绑定（None）。
    /// 若删掉的是主轴，原先绑定 None 的指标自动跟随新的第一个轴；其它轴的显式绑定保留。
    /// 删空后 pane 使用隐式右侧线性主轴（`YAxisId::PRIMARY`），直到再次添加轴。
    pub fn remove_y_axis(
        &mut self,
        pane: PaneId,
        axis_id: YAxisId,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.layout.remove_y_axis(pane, axis_id) {
            return false;
        }
        let reset_ids = self
            .indicators
            .entries()
            .iter()
            .filter(|entry| entry.pane() == pane && entry.y_axis_id() == Some(axis_id))
            .map(|entry| entry.id())
            .collect::<Vec<_>>();
        for id in reset_ids {
            let _ = self.indicators.set_axis(id, None);
        }
        self.after_axis_change(cx);
        true
    }

    fn after_axis_change(&mut self, cx: &mut Context<Self>) {
        self.after_pane_layout_change(cx);
    }

    /// 用最近可用矩形按当前生效布局刷新 `last_solved` / `last_plot_width`。
    fn refresh_solved_for_layout(&mut self) {
        if let Some(current) = self.last_solved.as_ref() {
            let available = current.available;
            let layout = self.effective_layout();
            let next = solve_layout(&layout, available);
            self.last_plot_width = next
                .panes
                .first()
                .map(|pane| pane.plot)
                .filter(|plot| plot.is_valid())
                .map(|plot| plot.width);
            self.last_solved = Some(next);
        }
    }

    /// 共享的布局更新收尾：刷新求解布局、失效场景缓存、递增修订、请求重绘并派发事件。
    fn after_pane_layout_change(&mut self, cx: &mut Context<Self>) {
        self.refresh_solved_for_layout();
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
    }

    /// 结束当前分隔条拖动并派发拖动结束事件。
    ///
    /// 先记录分隔条索引与相邻 pane id，再结束拖动状态；无有效索引或相邻 pane 时只结束
    /// 状态、不发事件。有效时递增修订、请求重绘，并把 `PaneDividerDragged` 追加在状态
    /// 事件（比例实际变化时先有 `PanesChanged`）之后。
    fn finish_divider_drag(&mut self, cx: &mut Context<Self>) {
        let Some(divider_index) = self.divider.divider() else {
            let _ = self.divider.end();
            return;
        };
        let endpoints = self
            .layout
            .panes
            .get(divider_index)
            .zip(self.layout.panes.get(divider_index + 1))
            .map(|(left, right)| (left.id, right.id));
        let _ = self.divider.end();
        let Some((left, right)) = endpoints else {
            return;
        };
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        if self.event_listener.has_handler() {
            self.emit_chart_events_with(vec![ChartEvent::PaneDividerDragged {
                divider_index,
                left,
                right,
            }]);
        }
    }

    /// 结束分隔条拖动、删除正在绘制的 Overlay 草稿、重置输入状态机并清除十字光标。
    fn reset_pointer_transients(&mut self) {
        self.viewport_gesture_pane = None;
        self.candle_click = None;
        self.touch_overlay_gesture = None;
        self.armed_brush_click = None;
        let _ = self.divider.end();
        let _ = self.cancel_gesture_transaction();
        // reset() 无法访问 ChartState；在 View 层同步删除正在绘制的草稿，避免工具切换/
        // 布局操作后留下一个未完成的 anchor 占位对象。
        let draft_id = match self.machine.interaction() {
            Interaction::DrawingOverlay { id, .. } => Some(id),
            _ => None,
        };
        self.machine.reset();
        if let Some(id) = draft_id {
            let _ = self.state.apply(Action::DeleteOverlay(id));
        }
        self.machine.clear_stale_draft();
        let _ = self.state.apply(Action::SetCrosshair(None));
    }

    /// 当前生效的布局：紧凑价格轴开启时以 [`COMPACT_PRICE_AXIS_WIDTH`] 覆盖
    /// `layout.y_axis_width`（宽屏基准值保持不变）；最大化时仅保留目标 pane 的
    /// 临时布局（其余字段仍来自完整配置），不修改存储的完整布局。
    fn effective_layout(&self) -> ChartLayout {
        let mut layout = self.layout.clone();
        if self.price_axis_compact {
            layout.y_axis_width = COMPACT_PRICE_AXIS_WIDTH;
        }
        if let Some(maximized) = self.maximized_pane
            && let Some(pane) = self
                .layout
                .panes
                .iter()
                .find(|pane| pane.id == maximized)
                .cloned()
        {
            layout.panes = vec![pane];
        }
        layout
    }

    /// 当前生效的价格轴样式：与 [`Self::effective_layout`] 的紧凑状态一致。
    fn effective_price_axis_style(&self) -> PriceAxisStyle {
        if self.price_axis_compact {
            PriceAxisStyle::compact()
        } else {
            PriceAxisStyle::standard()
        }
    }

    /// 把指标绑定到 pane 的指定轴；未知 id 归一为主轴（None），值未变化或指标未知返回 false。
    ///
    /// 仅清理场景缓存、递增 ui revision 并重绘，不重建指标数据，也不改变指标参数弹窗。
    /// 返回 true 表示实际写入了不同绑定（副作用为缓存失效与重绘）。
    pub fn set_indicator_axis(
        &mut self,
        id: IndicatorId,
        y_axis_id: Option<YAxisId>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(pane) = self.indicators.entry(id).map(|entry| entry.pane()) else {
            return false;
        };
        let normalized = y_axis_id.filter(|axis_id| {
            self.layout
                .pane(pane)
                .is_some_and(|pane| pane.y_axes.iter().any(|axis| axis.id == *axis_id))
        });
        if !self.indicators.set_axis(id, normalized) {
            return false;
        }
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }
    fn next_indicator_id(&self) -> Option<IndicatorId> {
        match self
            .indicators
            .entries()
            .iter()
            .map(|entry| entry.id().0)
            .max()
        {
            None => Some(IndicatorId(0)),
            Some(maximum) => maximum.checked_add(1).map(IndicatorId),
        }
    }

    /// 在既有 pane 上运行时创建一个绑定该 pane 主轴的指标实例，成功返回新 id。
    ///
    /// 与 [`Self::create_indicator_on_axis`] 相同，只是不指定轴（None）。
    pub fn create_indicator(
        &mut self,
        pane: PaneId,
        key: IndicatorKey,
        cx: &mut Context<Self>,
    ) -> Option<IndicatorId> {
        self.create_indicator_on_axis(pane, key, None, cx)
    }

    /// 在既有 pane 上创建一个绑定指定 Y 轴的指标实例，成功返回新 id。
    ///
    /// `key` 的公式参数必须有效，`pane` 必须存在于当前布局；`y_axis_id` 为
    /// `Some(未知 id)` 时归一为 None（主轴）。新实例立即与当前 Series 同步并追加到
    /// 该 pane 的图例/自动范围绑定，全部输出可见。无可用 id、无效 key 或未知 pane 时
    /// 返回 None 且不修改状态。成功后清理场景缓存并请求重绘。
    pub fn create_indicator_on_axis(
        &mut self,
        pane: PaneId,
        key: IndicatorKey,
        y_axis_id: Option<YAxisId>,
        cx: &mut Context<Self>,
    ) -> Option<IndicatorId> {
        let pane_spec = self.layout.pane(pane)?;
        let normalized =
            y_axis_id.filter(|axis_id| pane_spec.y_axes.iter().any(|axis| axis.id == *axis_id));
        let id = self.next_indicator_id()?;
        if !self.indicators.add_with_axis(id, pane, key, normalized) {
            return None;
        }
        if let Some(layout) = self
            .layout
            .panes
            .iter_mut()
            .find(|candidate| candidate.id == pane)
        {
            layout.indicators.push(id);
        }
        let _ = self.indicators.sync_all(&self.series);
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        Some(id)
    }

    /// 在当前视图中注册一个 Rust 自定义指标定义。
    ///
    /// 注册表属于当前视图：重复 id、非法元数据或默认参数构建失败时返回错误且不写入。
    /// 注册只让定义可用于后续创建，不修改现有指标、布局或场景；内置指标无需注册。
    pub fn register_indicator(
        &mut self,
        definition: Arc<dyn IndicatorDefinition>,
    ) -> Result<(), IndicatorDefinitionError> {
        self.indicator_registry.register(definition)
    }

    /// 当前视图的自定义指标定义注册表（不包含内置指标）。
    pub fn indicator_registry(&self) -> &IndicatorRegistry {
        &self.indicator_registry
    }

    /// 设置或清除跨实例共享的只读指标目录；不重建也不立即修改已有实例。
    ///
    /// 本地注册表中的同名定义始终优先于目录。后续新建实例、参数修改及参数弹窗元数据
    /// 按当前注册表/目录解析。仅目录指针实际变化时返回 `true`；
    /// 不修改布局、不失效场景缓存，也不触发重绘通知。
    pub fn set_indicator_catalog(&mut self, catalog: Option<Arc<IndicatorCatalog>>) -> bool {
        match (&self.indicator_catalog, &catalog) {
            (None, None) => return false,
            (Some(old), Some(new)) if Arc::ptr_eq(old, new) => return false,
            _ => {}
        }
        self.indicator_catalog = catalog;
        true
    }

    /// 当前共享指标目录。
    pub fn indicator_catalog(&self) -> Option<&Arc<IndicatorCatalog>> {
        self.indicator_catalog.as_ref()
    }

    /// 按本地优先、共享目录兜底解析自定义指标定义（供参数弹窗读取元数据）。
    fn registered_definition(&self, id: &IndicatorDefId) -> Option<Arc<dyn IndicatorDefinition>> {
        if let Some(definition) = self.indicator_registry.definition(id) {
            return Some(Arc::clone(definition));
        }
        self.indicator_catalog.as_ref()?.get(id)
    }

    /// 按本地优先、共享目录兜底构建自定义指标运行时；都未命中时保持本地 `UnknownDefinition` 错误。
    fn build_registered_runtime(
        &self,
        key: &CustomIndicatorKey,
    ) -> Result<IndicatorRuntime, IndicatorBuildError> {
        if self
            .indicator_registry
            .definition(&key.definition)
            .is_some()
        {
            return self.indicator_registry.build(key);
        }
        if let Some(catalog) = &self.indicator_catalog {
            return catalog.build(key);
        }
        self.indicator_registry.build(key)
    }

    /// 在既有 pane 上用已注册的 Rust 自定义指标创建一个绑定主轴的实例。
    ///
    /// 参数由定义校验；未知定义或参数非法返回错误，未知 pane 或实例 id 耗尽也返回错误，
    /// 且不修改指标集合或布局。成功后与内置指标一样加入图例、自动范围并立即同步当前序列。
    pub fn create_registered_indicator(
        &mut self,
        pane: PaneId,
        key: CustomIndicatorKey,
        cx: &mut Context<Self>,
    ) -> Result<IndicatorId, IndicatorBuildError> {
        self.create_registered_indicator_on_axis(pane, key, None, cx)
    }

    /// 在既有 pane 上创建 Rust 自定义指标实例并绑定指定 Y 轴。
    ///
    /// 未知轴 id 与内置创建 API 一样归一为主轴。失败时返回错误且不留下已添加的实例。
    pub fn create_registered_indicator_on_axis(
        &mut self,
        pane: PaneId,
        key: CustomIndicatorKey,
        y_axis_id: Option<YAxisId>,
        cx: &mut Context<Self>,
    ) -> Result<IndicatorId, IndicatorBuildError> {
        let Some(pane_spec) = self.layout.pane(pane) else {
            return Err(IndicatorBuildError::invalid(format!(
                "cannot create indicator: unknown pane {}",
                pane.0
            )));
        };
        let normalized =
            y_axis_id.filter(|axis_id| pane_spec.y_axes.iter().any(|axis| axis.id == *axis_id));
        let Some(id) = self.next_indicator_id() else {
            return Err(IndicatorBuildError::invalid(
                "cannot create indicator: no available indicator id",
            ));
        };
        let runtime = self.build_registered_runtime(&key)?;
        if !self
            .indicators
            .add_runtime_with_axis(id, pane, runtime, normalized)
        {
            return Err(IndicatorBuildError::invalid(
                "cannot create indicator: duplicate indicator id",
            ));
        }
        if let Some(layout) = self
            .layout
            .panes
            .iter_mut()
            .find(|candidate| candidate.id == pane)
        {
            layout.indicators.push(id);
        }
        let _ = self.indicators.sync_all(&self.series);
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        Ok(id)
    }

    /// 替换已注册 Rust 自定义指标实例的参数，立即从当前序列重建并归零状态。
    ///
    /// 仅接受同类自定义定义；定义 id 不匹配、参数非法或 id 不存在时返回错误，
    /// 旧实例不变。相同参数为成功空操作（返回 Ok(false)）。成功后保留 pane、轴、
    /// 输出可见性并关闭对应的参数弹窗。
    pub fn set_registered_indicator_params(
        &mut self,
        id: IndicatorId,
        key: CustomIndicatorKey,
        cx: &mut Context<Self>,
    ) -> Result<bool, IndicatorBuildError> {
        let Some(entry) = self.indicators.entry(id) else {
            return Err(IndicatorBuildError::invalid(format!(
                "cannot set indicator parameters: unknown indicator {}",
                id.0
            )));
        };
        let Some(current) = entry.spec().as_custom() else {
            return Err(IndicatorBuildError::invalid(
                "cannot set registered indicator parameters on a built-in indicator",
            ));
        };
        if current.definition != key.definition {
            return Err(IndicatorBuildError::invalid(
                "cannot change the definition of an existing indicator instance",
            ));
        }
        if current == &key {
            return Ok(false);
        }
        let runtime = self.build_registered_runtime(&key)?;
        if !self.indicators.replace_runtime(id, runtime) {
            return Ok(false);
        }
        let _ = self.indicators.sync_all(&self.series);
        if self
            .param_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.indicator() == id)
        {
            self.param_dialog = None;
        }
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        Ok(true)
    }

    /// 运行时替换指标参数键：重新校验并创建 runtime，立即与当前 Series 全量同步。
    ///
    /// 保留原输出可见性（新输出默认可见）；相同 key、未知 id 或无效 key 返回 false。
    /// 成功后沿用 `toggle_indicator_output` 的缓存失效路径并请求重绘；对应参数弹窗若打开则关闭。
    pub fn set_indicator_key(
        &mut self,
        id: IndicatorId,
        key: IndicatorKey,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.indicators.set_key(id, key) {
            return false;
        }
        let _ = self.indicators.sync_all(&self.series);
        if self
            .param_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.indicator() == id)
        {
            self.param_dialog = None;
        }
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }

    /// 运行时删除指标实例；同步移除 pane 的图例/自动范围绑定。
    ///
    /// 若删除后非主图 pane 已没有指标，则一并移除该 pane（至少保留主图）；pane 收集器
    /// 也会清掉针对该指标的参数弹窗、交互暂态与十字光标。主图删除全部指标时保留主图。
    /// 未知 id 返回 false 且不修改任何状态。
    pub fn remove_indicator(&mut self, id: IndicatorId, cx: &mut Context<Self>) -> bool {
        if !self.indicators.remove(id) {
            return false;
        }
        for pane in &mut self.layout.panes {
            pane.indicators.retain(|candidate| *candidate != id);
        }
        for pane in &mut self.layout.panes {
            if let PaneKind::Indicator(kind_id) = pane.kind
                && (kind_id == id || !pane.indicators.contains(&kind_id))
                && let Some(first) = pane.indicators.first().copied()
            {
                pane.kind = PaneKind::Indicator(first);
            }
        }
        let panes_before = self.layout.panes.len();
        self.layout
            .panes
            .retain(|pane| matches!(pane.kind, PaneKind::Main) || !pane.indicators.is_empty());
        let layout_changed = self.layout.panes.len() != panes_before;
        let dialog_removed = self
            .param_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.indicator() == id);
        if dialog_removed {
            self.param_dialog = None;
        }
        if layout_changed {
            self.reset_pointer_transients();
            self.param_dialog = None;
            if self
                .maximized_pane
                .is_some_and(|id| !self.layout.panes.iter().any(|pane| pane.id == id))
            {
                self.maximized_pane = None;
            }
            self.refresh_solved_for_layout();
        }
        self.scene_cache = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        self.emit_chart_events();
        true
    }

    /// 打开指标参数弹窗；未知 id、无参数指标或无效键返回 false。
    pub fn open_param_dialog(&mut self, id: IndicatorId, cx: &mut Context<Self>) -> bool {
        let Some(spec) = self.indicators.spec(id).cloned() else {
            return false;
        };
        let locale = self.config.locale;
        let dialog = match spec {
            IndicatorSpec::Builtin(key) => ParamDialog::try_new_with_locale(id, key, locale),
            IndicatorSpec::Custom(key) => {
                let Some(definition) = self.registered_definition(&key.definition) else {
                    return false;
                };
                ParamDialog::try_new_custom_with_locale(
                    id,
                    key,
                    definition.name(),
                    definition.parameters(),
                    locale,
                )
            }
        };
        let Some(dialog) = dialog else {
            return false;
        };
        self.param_dialog = Some(dialog);
        // 参数弹窗会隐藏样式面板，打开时同步退出 hex 输入态，避免关弹窗后旧缓冲复活。
        self.overlay_style_input = None;
        let cancelled_gesture = self.cancel_gesture_transaction();
        self.machine.reset();
        if cancelled_gesture {
            self.machine.clear_stale_draft();
        }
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

    /// 确认当前参数弹窗：合法则更新指标参数并关闭；非法则保留弹窗并显示错误。
    pub fn confirm_param_dialog(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(dialog) = self.param_dialog.as_mut() else {
            return false;
        };
        let id = dialog.indicator();
        if dialog.original_custom_key().is_some() {
            let key = match dialog.confirm_custom() {
                Ok(key) => key,
                Err(_) => {
                    self.ui_revision = self.ui_revision.wrapping_add(1);
                    cx.notify();
                    return false;
                }
            };
            return match self.set_registered_indicator_params(id, key, cx) {
                Ok(_) => {
                    self.param_dialog = None;
                    self.ui_revision = self.ui_revision.wrapping_add(1);
                    cx.notify();
                    true
                }
                Err(error) => {
                    if let Some(dialog) = self.param_dialog.as_mut() {
                        dialog.set_error(error.to_string());
                    }
                    self.ui_revision = self.ui_revision.wrapping_add(1);
                    cx.notify();
                    false
                }
            };
        }
        let key = match dialog.confirm() {
            Ok(key) => key,
            Err(_) => {
                self.ui_revision = self.ui_revision.wrapping_add(1);
                cx.notify();
                return false;
            }
        };
        let changed = self.indicators.set_key(id, key);
        if changed {
            let _ = self.indicators.sync_all(&self.series);
            self.scene_cache = None;
        }
        self.param_dialog = None;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        cx.notify();
        true
    }

    /// 把一条 core `InputEvent` 交给多 pane 状态机并应用结果；返回事件是否被消费。
    ///
    /// 使用最近求解布局的第一个 pane plot；尚无 scene 时使用无 pane 的零尺寸布局
    /// （FocusLost / Leave 仍能清理状态）。这是事件回调、宿主与测试注入共用的唯一
    /// 状态变更路径。
    ///
    /// 用户手势/快捷键先经过 `zoom_enabled` / `scroll_enabled` 集中门控：禁用时
    /// 返回 false 且不进入状态机、不改视口或自动跟随；程序化 API 不经过此门控。
    /// Overlay 绘制/拖动、弹窗、工具栏、图例、标记与分隔条在调用方保留既有优先级。
    ///
    /// 文本编辑等待宿主回写期间，`FocusLost` 不取消编辑：宿主模态通常位于独立窗口，
    /// 打开或聚焦它会令图表失焦，编辑会话必须保留到宿主 commit/cancel。取消仍可由
    /// Escape、画布点击外部、对象删除/隐藏/锁定与成功的工作区恢复触发。
    pub fn handle_input_event(&mut self, event: InputEvent, cx: &mut Context<Self>) -> bool {
        if self.overlay_text_edit.is_some() {
            match event {
                InputEvent::Key {
                    key: Key::Escape, ..
                } => {
                    let _ = self.cancel_overlay_text_edit(cx);
                    return true;
                }
                InputEvent::MouseDown { .. } => {
                    // 点击外部（画布任意位置）取消编辑并消费，不启动任何手势。
                    let _ = self.cancel_overlay_text_edit(cx);
                    return true;
                }
                _ => return false,
            }
        }
        if matches!(
            event,
            InputEvent::Leave
                | InputEvent::FocusLost
                | InputEvent::MouseUp { .. }
                | InputEvent::MouseMove { pressed: None, .. }
        ) {
            self.candle_click = None;
        }
        if !self.user_input_allowed(event) {
            return false;
        }
        let before_viewport = self.state.viewport();
        let had_session = self.machine.has_active_pointer_session();
        let was_near_left_edge = self.is_near_left_load_boundary();
        let solved = self.input_solved_layout();
        let context = PaneInteractionContext {
            solved: &solved,
            series_len: self.series.len(),
        };
        let overlay_price_scale = self
            .scene_cache
            .as_ref()
            .filter(|cache| cache.main_visible)
            .and_then(|cache| cache.axis_scales.first())
            .and_then(PaneAxisScales::primary)
            .map(|axis| axis.scale);
        if matches!(event, InputEvent::Leave | InputEvent::FocusLost)
            && self.hovered_marker.is_some()
        {
            // 离开图表或失焦只清 hovered；active 保留（参数弹窗/浮层关闭后恢复）。
            // 不清 scene_cache：key 的 hovered/ui_revision 已变化，下一帧会重建。
            self.hovered_marker = None;
            self.ui_revision = self.ui_revision.wrapping_add(1);
            cx.notify();
        }
        let interaction_before = self.machine.interaction();
        let marquee_before = self.machine.marquee_rect();
        let history_before = self.state.history_depth();
        let outcome = match overlay_price_scale {
            Some(price_scale) => {
                let overlay_context = OverlayInteractionContext {
                    series: &self.series,
                    price_scale: &price_scale,
                };
                self.machine.handle_layout_with_overlays(
                    &self.state,
                    &context,
                    Some(&overlay_context),
                    event,
                )
            }
            None => self
                .machine
                .handle_layout_with_overlays(&self.state, &context, None, event),
        };
        let overlay_gesture = |interaction: Interaction| {
            matches!(
                interaction,
                Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
            )
        };
        if !overlay_gesture(interaction_before) && overlay_gesture(self.machine.interaction()) {
            self.begin_gesture_transaction();
        }
        let changed = self.state.apply_actions(outcome.actions);
        if self.gesture_transaction_active && !overlay_gesture(self.machine.interaction()) {
            let cancel = matches!(
                event,
                InputEvent::Key {
                    key: Key::Escape,
                    ..
                } | InputEvent::Leave
                    | InputEvent::FocusLost
                    | InputEvent::MouseDown {
                        button: CoreMouseButton::Right,
                        ..
                    }
            );
            if cancel {
                let _ = self.cancel_gesture_transaction();
            } else {
                let _ = self.commit_gesture_transaction();
            }
        }
        let history_changed = history_before != self.state.history_depth();
        let marquee_changed = marquee_before != self.machine.marquee_rect();
        if marquee_changed {
            self.ui_revision = self.ui_revision.wrapping_add(1);
        }
        if changed || history_changed || marquee_changed {
            cx.notify();
        }
        let _ = self.note_viewport_transition(was_near_left_edge, cx);
        match event {
            InputEvent::MouseDown {
                pos,
                button: CoreMouseButton::Left,
                ..
            } if !had_session => {
                self.viewport_gesture_pane = pane_at_plot(&solved, pos);
            }
            InputEvent::MouseUp { .. }
            | InputEvent::Leave
            | InputEvent::FocusLost
            | InputEvent::MouseMove { pressed: None, .. } => {
                self.viewport_gesture_pane = None;
            }
            _ => {}
        }
        let trailing =
            if self.event_listener.has_handler() && before_viewport != self.state.viewport() {
                self.viewport_action_for_input(event, &solved)
                    .map_or_default(|(pane, kind)| {
                        vec![ChartEvent::ViewportAction {
                            pane,
                            kind,
                            viewport: self.state.viewport(),
                        }]
                    })
            } else {
                Vec::new()
            };
        self.emit_chart_events_with(trailing);
        self.sync_link_group(cx);
        outcome.consumed
    }

    /// 将一次输入事件分类为视口动作的 `(pane, kind)`；无动作的事件返回 `None`。
    ///
    /// 滚轮归属指针命中的 pane；键盘归属生效布局第一个可见 pane；左键拖动归属按下
    /// 时记录的 pane（缺失时回退当前指针命中的 pane）。是否真的改变视口由调用方比较
    /// 动作前后的 `ChartState` 视口决定。
    fn viewport_action_for_input(
        &self,
        event: InputEvent,
        solved: &SolvedLayout,
    ) -> Option<(PaneId, ViewportActionKind)> {
        match event {
            InputEvent::Wheel { pos, .. } => {
                pane_at_plot(solved, pos).map(|pane| (pane, ViewportActionKind::Zoom))
            }
            InputEvent::Key { key, .. } => {
                let kind = match key {
                    Key::Plus | Key::Minus => ViewportActionKind::Zoom,
                    Key::ArrowLeft
                    | Key::ArrowRight
                    | Key::PageUp
                    | Key::PageDown
                    | Key::Home
                    | Key::End => ViewportActionKind::Scroll,
                    _ => return None,
                };
                solved.panes.first().map(|layout| (layout.pane_id, kind))
            }
            InputEvent::MouseMove {
                pressed: Some(CoreMouseButton::Left),
                pos,
            } => self
                .viewport_gesture_pane
                .or_else(|| pane_at_plot(solved, pos))
                .map(|pane| (pane, ViewportActionKind::Scroll)),
            _ => None,
        }
    }

    /// 诊断/程序化视口入口：在已知 plot 宽度时 clamp，并通过 `ChartState::apply` 更新。
    ///
    /// 同时以 core `is_auto_follow` 的结果 apply `SetAutoFollow`；尚不知布局时保留输入，
    /// 由首次 prepaint 的 `data_changed` reconcile。
    pub fn set_viewport(&mut self, viewport: Viewport, cx: &mut Context<Self>) {
        match self.valid_plot_width() {
            Some(width) => {
                let _ = self.set_viewport_for_width(viewport, width, None, cx);
            }
            None => {
                let was_near_left_edge = self.is_near_left_load_boundary();
                let changed = self.state.apply(Action::SetViewport(viewport));
                if changed {
                    cx.notify();
                }
                let _ = self.note_viewport_transition(was_near_left_edge, cx);
            }
        }
        self.emit_chart_events();
        self.sync_link_group(cx);
    }

    fn valid_plot_width(&self) -> Option<f64> {
        self.last_plot_width
            .filter(|width| width.is_finite() && *width > 0.0)
    }

    fn pane_plot_width(&self, pane: PaneId) -> Option<f64> {
        let solved = self.last_solved.as_ref()?;
        let plot = solved
            .panes
            .iter()
            .find(|layout| layout.pane_id == pane)?
            .plot;
        (plot.width.is_finite() && plot.width > 0.0).then_some(plot.width)
    }

    /// 当前 viewport 的右边界是否距离左滚动极限不超过一个 bar。
    fn is_near_left_load_boundary(&self) -> bool {
        let Some(width) = self.valid_plot_width() else {
            return false;
        };
        let len = self.series.len();
        if len == 0 {
            return false;
        }
        let viewport = self.state.viewport();
        if !viewport.right.is_finite()
            || !viewport.bar_width.is_finite()
            || viewport.bar_width <= 0.0
            || !viewport.right_padding_ratio.is_finite()
        {
            return false;
        }
        let visible_bars = width / viewport.bar_width;
        let max_right = (len - 1) as f64 + viewport.right_padding_ratio * visible_bars;
        let min_right = ((1.0 - MAX_LEFT_BLANK_RATIO) * visible_bars).min(max_right);
        viewport.right - min_right <= AUTO_LOAD_OLDER_EDGE_BARS + 1e-9
    }

    /// 视口变化后更新“到达左边界”的锁存，并在需要且可加载时自动请求一页更早历史。
    fn note_viewport_transition(
        &mut self,
        was_near_left_edge: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let near_left_edge = self.is_near_left_load_boundary();
        if !near_left_edge || !was_near_left_edge {
            self.auto_load_older_armed = true;
        }
        if !self.auto_load_older_armed
            || !near_left_edge
            || self.state.auto_follow()
            || !self.loader_controller.has_more_older()
            || self.loader_controller.is_loading_older()
            || self.loader_controller.status() != &LoadStatus::Loaded
        {
            return false;
        }
        let started = self.load_older(cx);
        if started {
            self.auto_load_older_armed = false;
        }
        started
    }

    fn set_viewport_for_width(
        &mut self,
        viewport: Viewport,
        width: f64,
        action: Option<(PaneId, ViewportActionKind)>,
        cx: &mut Context<Self>,
    ) -> bool {
        let before = self.state.viewport();
        let was_near_left_edge = self.is_near_left_load_boundary();
        let next = clamp_viewport(viewport, self.series.len(), width);
        let auto_follow = is_auto_follow(&next, self.series.len(), width);
        let mut changed = self.state.apply(Action::SetViewport(next));
        changed |= self.state.apply(Action::SetAutoFollow(auto_follow));
        if changed {
            cx.notify();
        }
        let _ = self.note_viewport_transition(was_near_left_edge, cx);
        let after = self.state.viewport();
        let trailing = if after != before && self.event_listener.has_handler() {
            action.map_or_default(|(pane, kind)| {
                vec![ChartEvent::ViewportAction {
                    pane,
                    kind,
                    viewport: after,
                }]
            })
        } else {
            Vec::new()
        };
        self.emit_chart_events_with(trailing);
        self.sync_link_group(cx);
        changed
    }

    /// 以 `pane` 的绘图区宽度按像素滚动内容；正数向更晚的数据移动，负数向更早的数据移动。
    ///
    /// 未经过首次布局、无此 pane 或 `distance_px` 非有限时返回 false。视口被 clamp 到
    /// 合法范围后是否真的发生变化作为返回值；同时维护自动跟随并在到达左边界时自动翻页。
    pub fn scroll_by_distance(
        &mut self,
        pane: PaneId,
        distance_px: f64,
        cx: &mut Context<Self>,
    ) -> bool {
        if !distance_px.is_finite() {
            return false;
        }
        let Some(width) = self.pane_plot_width(pane) else {
            return false;
        };
        let viewport = self.state.viewport();
        if !viewport.bar_width.is_finite() || viewport.bar_width <= 0.0 {
            return false;
        }
        let next = Viewport {
            right: viewport.right + distance_px / viewport.bar_width,
            ..viewport
        };
        self.set_viewport_for_width(next, width, Some((pane, ViewportActionKind::Scroll)), cx)
    }

    /// 将指定连续数据索引（可为小数）滚动到绘图区水平中央并保持当前缩放。
    ///
    /// 仍在数据/左留白限制处 clamp；返回视口是否实际改变。
    pub fn scroll_to_data_index(
        &mut self,
        pane: PaneId,
        data_index: f64,
        cx: &mut Context<Self>,
    ) -> bool {
        if !data_index.is_finite() {
            return false;
        }
        let Some(width) = self.pane_plot_width(pane) else {
            return false;
        };
        let viewport = self.state.viewport();
        if !viewport.bar_width.is_finite() || viewport.bar_width <= 0.0 {
            return false;
        }
        let next = Viewport {
            right: data_index + width / viewport.bar_width / 2.0,
            ..viewport
        };
        self.set_viewport_for_width(next, width, Some((pane, ViewportActionKind::Scroll)), cx)
    }

    /// 将指定 UTC 毫秒时间戳（允许位于 bar 之间）滚动到绘图区水平中央。
    pub fn scroll_to_timestamp(
        &mut self,
        pane: PaneId,
        timestamp_ms: f64,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(index) = self.series.time_to_float_index(timestamp_ms) else {
            return false;
        };
        self.scroll_to_data_index(pane, index, cx)
    }

    /// 回到实时/最新数据位置并恢复自动跟随；返回视口或自动跟随是否变化。
    pub fn scroll_to_real_time(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(width) = self.valid_plot_width() else {
            return false;
        };
        let viewport = self.state.viewport();
        let next = Viewport {
            right: auto_follow_right(
                self.series.len(),
                viewport.bar_width,
                width,
                viewport.right_padding_ratio,
            ),
            ..viewport
        };
        let pane = self
            .effective_layout()
            .panes
            .first()
            .map(|pane| pane.id)
            .unwrap_or(PaneId(0));
        self.set_viewport_for_width(next, width, Some((pane, ViewportActionKind::Scroll)), cx)
    }

    /// 以场景局部逻辑 px 的 `anchor_x` 为锚缩放 `pane` 的横向视口；`factor > 1` 放大。
    ///
    /// 锚点不要求位于数据范围内，但必须有限且落在绘图区内；缩放后按 pane 宽度 clamp。
    pub fn zoom_at_coordinate(
        &mut self,
        pane: PaneId,
        factor: f64,
        anchor_x: f64,
        cx: &mut Context<Self>,
    ) -> bool {
        if !factor.is_finite() || factor <= 0.0 || !anchor_x.is_finite() {
            return false;
        }
        let solved = self.input_solved_layout();
        let Some(plot) = solved
            .panes
            .iter()
            .find(|layout| layout.pane_id == pane)
            .map(|layout| layout.plot)
        else {
            return false;
        };
        if anchor_x < plot.left() - 1e-9 || anchor_x > plot.right() + 1e-9 {
            return false;
        }
        let next = zoom_at(&self.state.viewport(), anchor_x, factor, plot);
        self.set_viewport_for_width(next, plot.width, Some((pane, ViewportActionKind::Zoom)), cx)
    }

    /// 以连续数据索引处为锚缩放 `pane` 的横向视口；`factor > 1` 放大。
    pub fn zoom_at_data_index(
        &mut self,
        pane: PaneId,
        factor: f64,
        data_index: f64,
        cx: &mut Context<Self>,
    ) -> bool {
        if !factor.is_finite() || factor <= 0.0 || !data_index.is_finite() {
            return false;
        }
        let solved = self.input_solved_layout();
        let Some(plot) = solved
            .panes
            .iter()
            .find(|layout| layout.pane_id == pane)
            .map(|layout| layout.plot)
        else {
            return false;
        };
        let anchor_x = index_to_x(&self.state.viewport(), data_index, plot);
        if !anchor_x.is_finite() {
            return false;
        }
        let next = zoom_at(&self.state.viewport(), anchor_x, factor, plot);
        self.set_viewport_for_width(next, plot.width, Some((pane, ViewportActionKind::Zoom)), cx)
    }

    /// 以指定 UTC 毫秒时间戳处为锚缩放 `pane` 的横向视口；`factor > 1` 放大。
    pub fn zoom_at_timestamp(
        &mut self,
        pane: PaneId,
        factor: f64,
        timestamp_ms: f64,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(index) = self.series.time_to_float_index(timestamp_ms) else {
            return false;
        };
        self.zoom_at_data_index(pane, factor, index, cx)
    }

    /// 将连续数据索引与价格换算为 scene-local 逻辑像素坐标。
    ///
    /// 使用最近一次已构建场景的布局与价格范围；首次绘制前、刚失效而尚未重绘或 pane
    /// 不存在时返回 None。水平坐标使用当前状态视口。
    pub fn convert_to_pixel(&self, pane: PaneId, data_index: f64, price: f64) -> Option<CorePoint> {
        if !data_index.is_finite() || !price.is_finite() {
            return None;
        }
        let cache = self.scene_cache.as_ref()?;
        let position = cache
            .solved
            .panes
            .iter()
            .position(|layout| layout.pane_id == pane)?;
        let plot = cache.solved.panes[position].plot;
        let scale = cache.axis_scales.get(position)?.primary()?.scale;
        let x = index_to_x(&self.state.viewport(), data_index, plot);
        let y = price_to_y(&scale, price, plot);
        (x.is_finite() && y.is_finite()).then_some(CorePoint { x, y })
    }

    /// 将指定 UTC 毫秒时间戳与价格换算为 scene-local 逻辑像素坐标。
    pub fn convert_timestamp_to_pixel(
        &self,
        pane: PaneId,
        timestamp_ms: f64,
        price: f64,
    ) -> Option<CorePoint> {
        let index = self.series.time_to_float_index(timestamp_ms)?;
        self.convert_to_pixel(pane, index, price)
    }

    /// 将 scene-local 逻辑像素坐标逆换算为连续数据索引与价格。
    ///
    /// 与 [`Self::convert_to_pixel`] 使用同一最近一次已构建场景的布局与价格范围；
    /// 输入非有限、尚未绘制、场景已失效而尚未重绘或 pane 不存在时返回 None。
    pub fn convert_from_pixel(&self, pane: PaneId, position: CorePoint) -> Option<ChartCoordinate> {
        if !position.x.is_finite() || !position.y.is_finite() {
            return None;
        }
        let cache = self.scene_cache.as_ref()?;
        let pane_index = cache
            .solved
            .panes
            .iter()
            .position(|layout| layout.pane_id == pane)?;
        let plot = cache.solved.panes[pane_index].plot;
        let scale = cache.axis_scales.get(pane_index)?.primary()?.scale;
        let index = x_to_index(&self.state.viewport(), position.x, plot);
        let price = y_to_price(&scale, position.y, plot);
        (index.is_finite() && price.is_finite()).then_some(ChartCoordinate { index, price })
    }

    /// 将连续数据索引与价格按指定 Y 轴换算为 scene-local 逻辑像素坐标。
    ///
    /// `axis_id` 必须匹配该 pane 当前配置的轴 id；空 `y_axes` 的隐式主轴 id 为
    /// `YAxisId::PRIMARY`。与主入口不同，这里**不做未知 id 回退**：未知轴、尚未绘制、
    /// 场景已失效而尚未重绘、非有限输入或 pane 不存在时返回 None。映射使用该轴最近
    /// 一次已构建场景的范围，`reverse` 与固定范围会自动反映在 y 坐标中。
    pub fn convert_to_pixel_on_axis(
        &self,
        pane: PaneId,
        axis_id: YAxisId,
        data_index: f64,
        price: f64,
    ) -> Option<CorePoint> {
        if !data_index.is_finite() || !price.is_finite() {
            return None;
        }
        let cache = self.scene_cache.as_ref()?;
        let pane_index = cache
            .solved
            .panes
            .iter()
            .position(|layout| layout.pane_id == pane)?;
        let plot = cache.solved.panes[pane_index].plot;
        let scale = cache.axis_scales.get(pane_index)?.scale_for(axis_id)?;
        let x = index_to_x(&self.state.viewport(), data_index, plot);
        let y = price_to_y(&scale, price, plot);
        (x.is_finite() && y.is_finite()).then_some(CorePoint { x, y })
    }

    /// 将指定 UTC 毫秒时间戳与价格按指定 Y 轴换算为逻辑像素坐标。
    ///
    /// 时间索引来自当前 Series；找不到有限索引或轴不存在时返回 None，其它规则同
    /// [`Self::convert_to_pixel_on_axis`]。
    pub fn convert_timestamp_to_pixel_on_axis(
        &self,
        pane: PaneId,
        axis_id: YAxisId,
        timestamp_ms: f64,
        price: f64,
    ) -> Option<CorePoint> {
        let index = self.series.time_to_float_index(timestamp_ms)?;
        self.convert_to_pixel_on_axis(pane, axis_id, index, price)
    }

    /// 将 scene-local 像素坐标按指定 Y 轴逆换算为连续数据索引与价格。
    ///
    /// 与 [`Self::convert_to_pixel_on_axis`] 共用最近一次已构建场景的布局和该轴范围；
    /// 未知轴、非有限输入、尚未绘制/刚失效而尚未重绘、pane 不存在时返回 None。
    pub fn convert_from_pixel_on_axis(
        &self,
        pane: PaneId,
        axis_id: YAxisId,
        position: CorePoint,
    ) -> Option<ChartCoordinate> {
        if !position.x.is_finite() || !position.y.is_finite() {
            return None;
        }
        let cache = self.scene_cache.as_ref()?;
        let pane_index = cache
            .solved
            .panes
            .iter()
            .position(|layout| layout.pane_id == pane)?;
        let plot = cache.solved.panes[pane_index].plot;
        let scale = cache.axis_scales.get(pane_index)?.scale_for(axis_id)?;
        let index = x_to_index(&self.state.viewport(), position.x, plot);
        let price = y_to_price(&scale, position.y, plot);
        (index.is_finite() && price.is_finite()).then_some(ChartCoordinate { index, price })
    }
    /// 当前 `pane` 使用的可视数据范围（含 core 渲染的每侧 1 根 overscan）。
    ///
    /// 尚未布局或无此 pane 时返回 None；空序列返回 `Some(0..0)`。
    pub fn visible_range(&self, pane: PaneId) -> Option<std::ops::Range<usize>> {
        let solved = self.last_solved.as_ref()?;
        let plot = solved
            .panes
            .iter()
            .find(|layout| layout.pane_id == pane)?
            .plot;
        Some(visible_range(
            &self.state.viewport(),
            plot,
            self.series.len(),
        ))
    }

    fn ensure_blur_subscription(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.blur_subscription.is_some() {
            return;
        }
        let focus_handle = self.focus_handle.clone();
        let subscription = cx.on_blur(&focus_handle, window, |this, window, cx| {
            let _ = this.handle_input_event(InputEvent::FocusLost, cx);
            this.touch_overlay_gesture = None;
            this.armed_brush_click = None;
            let was_dividing = this.divider.is_dragging();
            if was_dividing {
                this.finish_divider_drag(cx);
            }
            let had_dialog = this.param_dialog.take().is_some();
            let had_menu = this.open_overlay_toolbar_group.take().is_some();
            let had_hex_input = this.overlay_style_input.take().is_some();
            this.open_overlay_toolbar_group_from_hover = false;
            this.open_overlay_toolbar_menu_index = None;
            // hex 输入框是 GPUI 覆盖层元素，仅清理它时无需 bump ui_revision 失效 core Scene 缓存。
            if was_dividing || had_dialog || had_menu {
                this.ui_revision = this.ui_revision.wrapping_add(1);
            }
            if was_dividing || had_dialog || had_menu || had_hex_input {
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
            None => {
                let layout = self.effective_layout();
                solve_layout(&layout, Rect::new(0.0, 0.0, 0.0, 0.0))
            }
        }
    }

    /// 当前主图是否可见（最大化非主图 pane 时为 false）；尚无场景缓存时按生效布局判断。
    fn main_chart_visible(&self) -> bool {
        match self.scene_cache.as_ref() {
            Some(cache) => cache.main_visible,
            None => self
                .effective_layout()
                .panes
                .first()
                .is_some_and(|pane| matches!(pane.kind, PaneKind::Main)),
        }
    }

    /// 主图蜡烛命中：主图可见、指针在生效布局的主图 plot 内，且最近整数槽位落在
    /// 当前序列（含 forming）内。右侧留白/左侧空白按真实下标判断，不 clamp；
    /// y 只需在 plot 内，不额外做烛体几何判断。
    fn main_candle_hit(&self, position: CorePoint) -> Option<(PaneId, usize, Bar)> {
        if !self.main_chart_visible() {
            return None;
        }
        let main_pane_id = self
            .layout
            .panes
            .iter()
            .find(|pane| matches!(pane.kind, PaneKind::Main))
            .map(|pane| pane.id)?;
        let solved = self.input_solved_layout();
        let plot = solved
            .panes
            .iter()
            .find(|pane| pane.pane_id == main_pane_id)?
            .plot;
        if !plot.is_valid() || !rect_contains(plot, position) {
            return None;
        }
        let viewport = self.state.viewport();
        if !viewport.bar_width.is_finite() || viewport.bar_width <= 0.0 {
            return None;
        }
        let raw = x_to_index(&viewport, position.x, plot).round();
        if !raw.is_finite() || raw < 0.0 || raw >= self.series.len() as f64 {
            return None;
        }
        let index = raw as usize;
        let bar = self.series.get(index)?;
        Some((main_pane_id, index, bar))
    }

    /// 禁用 scroll 时左键按下是否仍应由 Overlay 处理：主图可见、指针在可见主图 plot 内，
    /// 且存在 Overlay 绘制/拖动会话、活动 Overlay 工具或 `overlay_hit_at` 命中。
    fn overlay_input_active_at(&self, position: CorePoint) -> bool {
        if !self.main_chart_visible() {
            return false;
        }
        let Some(plot) = self
            .input_solved_layout()
            .panes
            .first()
            .map(|pane| pane.plot)
        else {
            return false;
        };
        if !rect_contains(plot, position) {
            return false;
        }
        matches!(
            self.machine.interaction(),
            Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
        ) || self.state.active_overlay_tool().is_some()
            || self.overlay_hit_at(position).is_some()
    }

    /// zoom / scroll 用户交互开关的集中门控；返回 false 时事件不得进入状态机。
    ///
    /// 只门控用户手势与键盘：Wheel 需要 `zoom_enabled`；键盘缩放键需要
    /// `zoom_enabled`，导航键需要 `scroll_enabled`，Escape 与其余键不受限；
    /// 禁用 scroll 时左键按下仅在主图可见且由 Overlay 处理时放行，左键移动在非
    /// Overlay 会话中若存在 pending pan/Panning 则重置状态机并返回 false。
    /// MouseUp / Leave / FocusLost 始终放行以清理会话。
    fn user_input_allowed(&mut self, event: InputEvent) -> bool {
        match event {
            InputEvent::Wheel { .. } => self.config.zoom_enabled,
            InputEvent::Key { key, .. } => match key {
                Key::Plus | Key::Minus => self.config.zoom_enabled,
                Key::ArrowLeft
                | Key::ArrowRight
                | Key::PageUp
                | Key::PageDown
                | Key::Home
                | Key::End => self.config.scroll_enabled,
                _ => true,
            },
            InputEvent::MouseDown {
                pos,
                button: CoreMouseButton::Left,
                ..
            } if !self.config.scroll_enabled => self.overlay_input_active_at(pos),
            InputEvent::MouseMove {
                pressed: Some(CoreMouseButton::Left),
                ..
            } if !self.config.scroll_enabled => {
                if matches!(
                    self.machine.interaction(),
                    Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
                ) {
                    return true;
                }
                if self.machine.has_pending_pan() || self.machine.is_panning() {
                    self.machine.reset();
                    return false;
                }
                true
            }
            _ => true,
        }
    }

    /// 当前已展开分组菜单的外框（窗口局部逻辑 px）；关闭/隐藏时为 None。
    fn expanded_group_menu_rect(&self) -> Option<Rect> {
        self.overlay_grouped_toolbar_layout()?
            .menu
            .map(|menu| menu.rect)
    }

    /// 窗口局部点是否落在可选浮层（样式编辑面板或分组菜单）上。
    fn overlay_popup_contains(&self, window_position: CorePoint) -> bool {
        self.overlay_style_editor_layout()
            .is_some_and(|layout| rect_contains(layout.rect, window_position))
            || self
                .expanded_group_menu_rect()
                .is_some_and(|rect| rect_contains(rect, window_position))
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
        self.candle_click = None;
        self.armed_brush_click = None;
        // 文本编辑等待宿主回写期间，任意画布按下都视为点击外部：取消编辑并消费，
        // 不穿透到选择/拖动/绘制/框选。
        if self.overlay_text_edit.is_some() {
            let _ = self.cancel_overlay_text_edit(cx);
            return;
        }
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
        let window_position = core_point(event.position);
        // 分组菜单展开时点击菜单外区域只负责收起菜单，不把该次点击落成画线/选择。
        if let Some(menu_rect) = self.expanded_group_menu_rect() {
            if rect_contains(menu_rect, window_position) {
                return;
            }
            self.open_overlay_toolbar_group = None;
            self.open_overlay_toolbar_group_from_hover = false;
            self.open_overlay_toolbar_menu_index = None;
            self.ui_revision = self.ui_revision.wrapping_add(1);
            cx.notify();
            return;
        }
        // 样式面板/分组菜单是叠在图表上的 GPUI 控件层：即使处于活动画线工具状态，
        // 落在浮层内的按下也不能被底层图表当作落笔或拖动。实际点击由控件自身处理。
        if self.overlay_popup_contains(window_position) {
            return;
        }
        // 点击样式面板外的画布等同于离开 hex 输入框：先退出输入态，再走正常画线/选择逻辑。
        if self.overlay_style_input.take().is_some() {
            cx.notify();
        }
        // 已有 active 时，左键优先按标记层处理：卡片内消费、另一个气泡切换、
        // 当前气泡取消固定回悬停、其他任何位置关闭并吞掉（不穿透到 Overlay/图表）。
        if event.button == GpuiMouseButton::Left
            && let Some(active) = self.active_marker
        {
            let outcome = self
                .scene_cache
                .as_ref()
                .map(|cache| {
                    resolve_left_click(&cache.marker_layout, position, Some(active), |id| {
                        self.marker_has_detail(id)
                    })
                })
                .unwrap_or(MarkerClickOutcome::Dismiss);
            match outcome {
                MarkerClickOutcome::ConsumeCard => {}
                MarkerClickOutcome::Switch(id) => {
                    self.set_marker_interaction(None, Some(id), cx);
                }
                MarkerClickOutcome::UnpinToHover(id) => {
                    self.set_marker_interaction(Some(id), None, cx);
                }
                MarkerClickOutcome::Dismiss
                | MarkerClickOutcome::Activate(_)
                | MarkerClickOutcome::PassThrough => {
                    self.set_marker_interaction(None, None, cx);
                }
            }
            window.focus(&self.focus_handle, cx);
            return;
        }
        // 双击文本类 Overlay 进入同一编辑入口（恢复路径下发 Requested 事件）；
        // 非文本或该对象不可编辑时继续原有单击/拖动路径。
        if event.button == GpuiMouseButton::Left
            && event.click_count >= 2
            && self.overlay_text_edit.is_none()
            && let Some(hit) = self.overlay_hit_at(position)
            && self
                .state
                .overlay(hit.id)
                .is_some_and(|overlay| overlay.kind.is_textual())
            && self.begin_overlay_text_edit(hit.id, cx)
        {
            window.focus(&self.focus_handle, cx);
            return;
        }
        let overlay_session = matches!(
            self.machine.interaction(),
            Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
        );
        if self.state.active_overlay_tool().is_some()
            || overlay_session
            || self.overlay_hit_at(position).is_some()
        {
            let had_pointer_session = self.machine.has_active_pointer_session();
            let armed_brush_press = self.state.active_overlay_tool() == Some(OverlayKind::Brush)
                && !had_pointer_session;
            let overlays_before = self.state.overlays().len();
            let consumed = self.handle_input_event(mouse_down_core(event, origin), cx);
            if armed_brush_press
                && consumed
                && event.button == GpuiMouseButton::Left
                && self.state.active_overlay_tool().is_none()
                && self.state.overlays().len() == overlays_before + 1
            {
                self.armed_brush_click = Some(overlays_before);
            }
            if consumed && event.button == GpuiMouseButton::Left {
                window.focus(&self.focus_handle, cx);
                if self.machine.has_active_pointer_session() {
                    window.capture_pointer(hitbox_id);
                }
            }
            if had_pointer_session && !self.machine.has_active_pointer_session() {
                window.release_pointer();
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
                    let cancelled_gesture = self.cancel_gesture_transaction();
                    self.machine.reset();
                    if cancelled_gesture {
                        self.machine.clear_stale_draft();
                    }
                    let _ = self.state.apply(Action::SetCrosshair(None));
                    let had_hovered = self.hovered_marker.take().is_some();
                    if had_hovered {
                        self.scene_cache = None;
                    }
                    self.ui_revision = self.ui_revision.wrapping_add(1);
                    window.focus(&self.focus_handle, cx);
                    window.capture_pointer(hitbox_id);
                    cx.notify();
                    self.emit_chart_events();
                }
                return;
            }
        }
        // 无 active 的气泡命中在 retry/legend/divider 之后、常规图表输入之前；
        // 消费时只聚焦，不启动任何 pointer session/capture。
        if event.button == GpuiMouseButton::Left
            && let Some(target) = self.marker_click_target(position)
        {
            self.set_marker_interaction(None, Some(target), cx);
            window.focus(&self.focus_handle, cx);
            return;
        }
        let had_pointer_session = self.machine.has_active_pointer_session();
        let click_candidate = if event.button == GpuiMouseButton::Left
            && self.event_listener.has_handler()
            && !had_pointer_session
        {
            self.main_candle_hit(position)
                .map(|(pane, data_index, _)| CandleClickCandidate {
                    down: position,
                    pane,
                    data_index,
                })
        } else {
            None
        };
        let consumed = self.handle_input_event(mouse_down_core(event, origin), cx);
        if !had_pointer_session {
            self.candle_click = click_candidate;
        }
        if consumed && event.button == GpuiMouseButton::Left {
            window.focus(&self.focus_handle, cx);
            if self.machine.has_active_pointer_session() {
                window.capture_pointer(hitbox_id);
            }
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
        if self.overlay_text_edit.is_some() {
            return;
        }
        let position = core_local_point(event.position, origin);
        let clear_candidate = match self.candle_click.as_ref() {
            Some(candidate) => {
                let distance = (position.x - candidate.down.x).hypot(position.y - candidate.down.y);
                event.pressed_button != Some(GpuiMouseButton::Left)
                    || !distance.is_finite()
                    || distance > DRAG_START_THRESHOLD_PX
            }
            None => false,
        };
        if clear_candidate {
            self.candle_click = None;
        }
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
        if !had_pointer_session && self.overlay_popup_contains(core_point(event.position)) {
            let _ = self.handle_input_event(InputEvent::Leave, cx);
            return;
        }
        let press_left = event.pressed_button == Some(GpuiMouseButton::Left);
        // 指针位于图例命中区时冻结十字光标：图例数值随十字光标追加并改变标签宽度，
        // 若此时仍按指针更新十字光标，命中矩形会在点击前移动；冻结后悬停/点击期间图例
        // 布局保持稳定，离开图例后再恢复十字光标。
        let over_legend = !press_left
            && !had_pointer_session
            && self
                .scene_cache
                .as_ref()
                .is_some_and(|cache| legend_hit(&cache.legend_hits, position).is_some());
        let _ = if over_legend {
            false
        } else if hovered || press_left {
            self.handle_input_event(mouse_move_core(event, origin), cx)
        } else {
            self.handle_input_event(InputEvent::Leave, cx)
        };
        // 悬停更新放在状态机处理之后：清场景缓存后再调用 handle_input_event 会让
        // input_solved_layout 回退到零宽布局并丢失同一次移动的十字光标。状态机读完
        // 本轮布局后这里再失效缓存；本次 emit 捕获到的新十字状态会与 marker 事件
        // 按既有顺序一起派发。
        if !over_legend && self.active_marker.is_none() && (hovered || press_left) {
            let allowed = self.marker_hover_allowed(position);
            let target = match self.scene_cache.as_ref() {
                Some(cache) => resolve_hover(
                    &cache.marker_layout,
                    position,
                    self.active_marker,
                    allowed,
                    |id| self.marker_has_detail(id),
                ),
                None => None,
            };
            self.set_marker_interaction(target, None, cx);
        }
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
        let click = self.candle_click.take();
        let armed_brush_click = self.armed_brush_click.take();
        if self.overlay_text_edit.is_some() {
            return;
        }
        let position = core_local_point(event.position, origin);
        if self.divider.is_dragging() {
            self.finish_divider_drag(cx);
            window.release_pointer();
            cx.notify();
            return;
        }
        let had_pointer_session = self.machine.has_active_pointer_session();
        if !had_pointer_session && self.overlay_popup_contains(core_point(event.position)) {
            return;
        }
        let _ = self.handle_input_event(mouse_up_core(event, origin), cx);
        let has_pointer_session = self.machine.has_active_pointer_session();
        if !has_pointer_session && (had_pointer_session || event.button == GpuiMouseButton::Left) {
            window.release_pointer();
        }
        // 画笔激活时的鼠标单击：按下产生的单点草稿在松开时已被删除，此时恢复画笔激活态，
        // 与触摸轻点一致；真正画出笔迹时 Overlay 数量增加，不会恢复工具。
        if let Some(overlays_before) = armed_brush_click
            && event.button == GpuiMouseButton::Left
            && self.state.overlays().len() == overlays_before
            && self.state.active_overlay_tool().is_none()
            && !has_pointer_session
        {
            self.set_overlay_tool(Some(OverlayKind::Brush), cx);
        }
        if let Some(click) = click
            && event.button == GpuiMouseButton::Left
        {
            let distance = (position.x - click.down.x).hypot(position.y - click.down.y);
            if distance.is_finite()
                && distance <= DRAG_START_THRESHOLD_PX
                && let Some((pane, data_index, bar)) = self.main_candle_hit(position)
                && pane == click.pane
                && data_index == click.data_index
            {
                self.emit_chart_events_with(vec![ChartEvent::CandleBarClicked {
                    pane,
                    data_index,
                    bar,
                }]);
            }
        }
    }

    /// 触摸拖动入口：GPUI 只把未认领的触摸识别为 Scroll 或合成 Tap。
    ///
    /// 触摸起点命中 Overlay 交互（绘制工具激活、会话进行中或命中已有对象）且不在浮层上时，
    /// 在 Started 阶段认领整个手势：位移超过阈值后按鼠标按下/移动/松开驱动同一状态机，
    /// 松开提交笔迹。轻点不消耗已激活的画笔工具，其余轻点语义（放置锚点、选择对象）保持不变。
    pub(crate) fn on_touch_drag(
        &mut self,
        event: &TouchDragEvent,
        origin: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = core_local_point(event.start_position, origin);
        let position = core_local_point(event.position, origin);
        match event.phase {
            TouchPhase::Started => {
                self.touch_overlay_gesture = None;
                if self.param_dialog.is_some()
                    || self.overlay_popup_contains(core_point(event.position))
                    || !self.overlay_input_active_at(start)
                {
                    return;
                }
                window.prevent_default();
                self.touch_overlay_gesture = Some(TouchOverlayGesture {
                    start,
                    dragging: false,
                });
            }
            TouchPhase::Moved => {
                let Some(gesture) = self.touch_overlay_gesture else {
                    return;
                };
                if gesture.dragging {
                    let _ = self.handle_input_event(
                        InputEvent::MouseMove {
                            pos: position,
                            pressed: Some(CoreMouseButton::Left),
                        },
                        cx,
                    );
                    return;
                }
                let distance = (position.x - gesture.start.x).hypot(position.y - gesture.start.y);
                if !distance.is_finite() || distance <= TOUCH_OVERLAY_DRAG_THRESHOLD_PX {
                    return;
                }
                // 首次越过阈值：以起点补发 MouseDown，再让 MouseMove 跟上当前位置，
                // 与鼠标“按下并拖动”的状态机路径一致。
                window.focus(&self.focus_handle, cx);
                let consumed = self.handle_input_event(
                    InputEvent::MouseDown {
                        pos: gesture.start,
                        button: CoreMouseButton::Left,
                        modifiers: Modifiers::default(),
                    },
                    cx,
                );
                if !consumed {
                    self.touch_overlay_gesture = None;
                    return;
                }
                self.touch_overlay_gesture = Some(TouchOverlayGesture {
                    start: gesture.start,
                    dragging: true,
                });
                let _ = self.handle_input_event(
                    InputEvent::MouseMove {
                        pos: position,
                        pressed: Some(CoreMouseButton::Left),
                    },
                    cx,
                );
            }
            TouchPhase::Ended => {
                let Some(gesture) = self.touch_overlay_gesture.take() else {
                    return;
                };
                if gesture.dragging {
                    let _ = self.handle_input_event(
                        InputEvent::MouseMove {
                            pos: position,
                            pressed: Some(CoreMouseButton::Left),
                        },
                        cx,
                    );
                    let _ = self.handle_input_event(
                        InputEvent::MouseUp {
                            pos: position,
                            button: CoreMouseButton::Left,
                        },
                        cx,
                    );
                    return;
                }
                // 轻点：画笔激活且尚未进入绘制会话时保持工具激活，不合成按下/松开，
                // 否则一次性工具会被消耗，只有一个采样点的草稿会在松开时被删除。
                let brush_armed = self.state.active_overlay_tool() == Some(OverlayKind::Brush)
                    && !self.machine.has_active_pointer_session();
                if brush_armed {
                    return;
                }
                let _ = self.handle_input_event(
                    InputEvent::MouseDown {
                        pos: position,
                        button: CoreMouseButton::Left,
                        modifiers: Modifiers::default(),
                    },
                    cx,
                );
                let _ = self.handle_input_event(
                    InputEvent::MouseUp {
                        pos: position,
                        button: CoreMouseButton::Left,
                    },
                    cx,
                );
            }
            TouchPhase::Cancelled => {
                let Some(gesture) = self.touch_overlay_gesture.take() else {
                    return;
                };
                if gesture.dragging {
                    let _ = self.handle_input_event(InputEvent::Leave, cx);
                }
            }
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
        if self.overlay_text_edit.is_some() {
            cx.stop_propagation();
            return;
        }
        let consumed =
            self.handle_input_event(scroll_core(event, origin, window.line_height()), cx);
        if consumed {
            cx.stop_propagation();
        }
    }

    pub(crate) fn on_mouse_exit(
        &mut self,
        event: &MouseExitEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.candle_click = None;
        if self.divider.is_dragging() {
            self.finish_divider_drag(cx);
            window.release_pointer();
            cx.notify();
            return;
        }
        // 左键拖出元素时保持 overlay 绘制/拖动会话：不把这次 exit 当作 core Leave，
        // 后续 move/up 仍通过指针捕获送达。无按键退出仍正常清理。
        if event.pressed_button == Some(GpuiMouseButton::Left)
            && self.machine.has_active_pointer_session()
        {
            return;
        }
        let had_pointer_session = self.machine.has_active_pointer_session();
        let _ = self.handle_input_event(InputEvent::Leave, cx);
        if had_pointer_session {
            window.release_pointer();
        }
    }

    pub(crate) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // 键盘导航只在图表 wrapper 自身持有焦点时消费；工具栏按钮等子控件持有
        // 焦点时不抢键、不 stop_propagation，把 Enter/Space 留给按钮的激活逻辑。
        if !self.focus_handle.is_focused(window) {
            return false;
        }
        // 文本编辑等待宿主回写时吞掉全部按键；Esc 取消本次编辑，其余键不触发画布动作。
        if self.overlay_text_edit.is_some() {
            cx.stop_propagation();
            if HotkeyKey::from_keystroke(&event.keystroke) == Some(HotkeyKey::Escape) {
                let _ = self.cancel_overlay_text_edit(cx);
            }
            return true;
        }
        // 参数弹窗分支会提前 return，面板隐藏时残留的 hex 输入态必须在弹窗分支前清理。
        if self.overlay_style_input.is_some()
            && (self.param_dialog.is_some() || self.overlay_style_editor_layout().is_none())
        {
            self.overlay_style_input = None;
        }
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
                DialogKeyOutcome::Submitted(_) | DialogKeyOutcome::SubmittedCustom(_) => {
                    let _ = self.confirm_param_dialog(cx);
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
        if self.overlay_style_input.is_some() {
            if self.overlay_style_editor_layout().is_none() {
                // 面板已隐藏（取消选中/工具切换等）：静默退出输入态并继续正常按键流程
                self.overlay_style_input = None;
            } else {
                cx.stop_propagation();
                let (key, key_char) = dialog_key_from_event(event);
                let modifiers = modifiers_to_core(&event.keystroke.modifiers);
                let can_type = !modifiers.control && !modifiers.platform && !modifiers.alt;
                match key {
                    Key::Escape => {
                        self.overlay_style_input = None;
                        cx.notify();
                    }
                    Key::Enter => {
                        let raw = self
                            .overlay_style_input
                            .as_ref()
                            .map(|s| s.text.as_str())
                            .unwrap_or("")
                            .trim()
                            .to_owned();
                        if raw.is_empty() {
                            if let Some(input) = self.overlay_style_input.as_mut() {
                                input.error = true;
                            }
                            cx.notify();
                        } else {
                            let candidate = if raw.starts_with('#') {
                                raw
                            } else {
                                format!("#{raw}")
                            };
                            match parse_hex_color(&candidate) {
                                Ok(color) => {
                                    self.overlay_style_input = None;
                                    let _ = self.apply_overlay_style_editor_action(
                                        OverlayStyleEditorAction::SetCustomColor(color),
                                        cx,
                                    );
                                    cx.notify();
                                }
                                Err(_) => {
                                    if let Some(input) = self.overlay_style_input.as_mut() {
                                        input.error = true;
                                    }
                                    cx.notify();
                                }
                            }
                        }
                    }
                    Key::Backspace => {
                        if let Some(input) = self.overlay_style_input.as_mut() {
                            input.text.pop();
                            input.error = false;
                        }
                        cx.notify();
                    }
                    _ => {
                        let mut changed = false;
                        if can_type
                            && let Some(ch) = key_char
                            && let Some(input) = self.overlay_style_input.as_mut()
                        {
                            if ch.is_ascii_hexdigit() && input.text.len() < 9 {
                                input.text.push(ch);
                                input.error = false;
                                changed = true;
                            } else if ch == '#' && input.text.is_empty() {
                                input.text.push('#');
                                input.error = false;
                                changed = true;
                            }
                        }
                        if changed {
                            cx.notify();
                        }
                    }
                }
                // 输入态期间吞掉所有键（含 Delete/方向键），防止触发画布删除 Overlay 或平移视口快捷键
                return true;
            }
        }
        if self.open_overlay_toolbar_group.is_some() {
            let modifiers = modifiers_to_core(&event.keystroke.modifiers);
            let plain_modifiers = modifiers == Modifiers::default();
            let shift_only = modifiers
                == Modifiers {
                    shift: true,
                    ..Modifiers::default()
                };
            let key = HotkeyKey::from_keystroke(&event.keystroke);
            match key {
                Some(HotkeyKey::Escape) if plain_modifiers => {
                    self.open_overlay_toolbar_group = None;
                    self.open_overlay_toolbar_group_from_hover = false;
                    self.open_overlay_toolbar_menu_index = None;
                    self.ui_revision = self.ui_revision.wrapping_add(1);
                    cx.notify();
                    cx.stop_propagation();
                    return true;
                }
                Some(
                    key @ (HotkeyKey::ArrowDown
                    | HotkeyKey::ArrowUp
                    | HotkeyKey::Home
                    | HotkeyKey::End),
                ) if plain_modifiers => {
                    if self.move_overlay_menu_highlight(key, false) {
                        cx.notify();
                    }
                    cx.stop_propagation();
                    return true;
                }
                Some(HotkeyKey::Tab) if plain_modifiers || shift_only => {
                    if self.move_overlay_menu_highlight(HotkeyKey::Tab, shift_only) {
                        cx.notify();
                    }
                    // Tab/Shift+Tab 在展开菜单内循环待确认高亮，不把焦点移出
                    // 图表包装层；关闭菜单后仍走 GPUI 原有焦点遍历。
                    cx.stop_propagation();
                    return true;
                }
                Some(HotkeyKey::Enter | HotkeyKey::Space) if plain_modifiers => {
                    if let Some(index) = self.open_overlay_toolbar_menu_index
                        && let Some(group) = self.open_overlay_toolbar_group
                        && let Some(tool) = group.tools().get(index).copied()
                    {
                        let _ =
                            self.apply_overlay_toolbar_action(OverlayToolbarAction::Tool(tool), cx);
                    }
                    cx.stop_propagation();
                    return true;
                }
                _ => {}
            }
        }
        if self.active_marker.is_some()
            && HotkeyKey::from_keystroke(&event.keystroke) == Some(HotkeyKey::Escape)
            && modifiers_to_core(&event.keystroke.modifiers) == Modifiers::default()
        {
            // 有 fixed 详情时 Esc 只关闭 active 并吞掉，不设置 hovered、不跑原热键。
            self.dismiss_marker_detail(cx);
            cx.stop_propagation();
            return true;
        }
        if let Some(key) = HotkeyKey::from_keystroke(&event.keystroke) {
            let modifiers = modifiers_to_core(&event.keystroke.modifiers);
            if let Some(action) = self.config.hotkeys.action_for(key, modifiers) {
                let consumed = self.execute_hotkey_action(action, cx);
                if consumed {
                    cx.stop_propagation();
                }
                return consumed;
            }
            if let Some(id) = self
                .config
                .hotkeys
                .custom_action_for(key, modifiers)
                .map(SmolStr::to_owned)
            {
                // 自定义动作事件本身就是处理结果，始终消费该键；先复制 id 避免与 &mut self 借用冲突。
                cx.stop_propagation();
                self.emit_chart_events_with(vec![ChartEvent::CustomHotkey { id }]);
                return true;
            }
            if let Some(action) = self.config.hotkeys.default_action_for(key, modifiers) {
                let consumed = self.execute_hotkey_action(action, cx);
                if consumed {
                    cx.stop_propagation();
                }
                return consumed;
            }
        }
        if !self.config.hotkeys.builtin_enabled() {
            return false;
        }
        let had_pointer_session = self.machine.has_active_pointer_session();
        let consumed = self.handle_input_event(key_down_core(event), cx);
        if had_pointer_session && !self.machine.has_active_pointer_session() {
            window.release_pointer();
        }
        if consumed {
            cx.stop_propagation();
        }
        consumed
    }
    /// 执行快捷键动作；返回是否消费该键。
    ///
    /// 平移类动作需要 `scroll_enabled`，缩放类动作需要 `zoom_enabled`，禁用时
    /// 返回 false 且不改视口/自动跟随；Cancel / DeleteSelectedOverlay / 编辑类动作 /
    /// ToggleTheme / Suppress 通常消费该键（活动指针会话中的批量删除除外）。
    /// PreviousMarker / NextMarker 仅在存在可导航目标时消费该键并选中目标，无目标返回 false。
    /// 启用的导航/缩放动作仍经 `handle_input_event`
    /// 走原路径，自定义绑定保持“命中即消费”。
    fn execute_hotkey_action(&mut self, action: HotkeyAction, cx: &mut Context<Self>) -> bool {
        let scroll_action = matches!(
            action,
            HotkeyAction::ScrollLeft
                | HotkeyAction::ScrollRight
                | HotkeyAction::ScrollPageUp
                | HotkeyAction::ScrollPageDown
                | HotkeyAction::ScrollToStart
                | HotkeyAction::ScrollToEnd
                | HotkeyAction::ScrollToRealTime
        );
        if scroll_action && !self.config.scroll_enabled {
            return false;
        }
        if matches!(action, HotkeyAction::ZoomIn | HotkeyAction::ZoomOut)
            && !self.config.zoom_enabled
        {
            return false;
        }
        let navigation = match action {
            HotkeyAction::ScrollLeft => Some(Key::ArrowLeft),
            HotkeyAction::ScrollRight => Some(Key::ArrowRight),
            HotkeyAction::ScrollPageUp => Some(Key::PageUp),
            HotkeyAction::ScrollPageDown => Some(Key::PageDown),
            HotkeyAction::ScrollToStart => Some(Key::Home),
            HotkeyAction::ScrollToEnd => Some(Key::End),
            HotkeyAction::ZoomIn => Some(Key::Plus),
            HotkeyAction::ZoomOut => Some(Key::Minus),
            HotkeyAction::Cancel => Some(Key::Escape),
            HotkeyAction::ScrollToRealTime => {
                let _ = self.scroll_to_real_time(cx);
                None
            }
            HotkeyAction::DeleteSelectedOverlay => {
                let _ = self.delete_selected_overlay(cx);
                None
            }
            HotkeyAction::CopySelectedOverlays => {
                if let Some(clipboard) = self.copy_selected_overlays() {
                    self.overlay_clipboard = Some(clipboard);
                }
                None
            }
            HotkeyAction::CutSelectedOverlays => {
                if let Some(clipboard) = self.cut_selected_overlays(cx) {
                    self.overlay_clipboard = Some(clipboard);
                }
                None
            }
            HotkeyAction::PasteOverlays => {
                if let Some(clipboard) = self.overlay_clipboard.clone() {
                    let _ = self.paste_overlays(&clipboard, PasteOffset::Auto, cx);
                }
                None
            }
            HotkeyAction::DuplicateSelectedOverlays => {
                let _ = self.duplicate_selected_overlays(cx);
                None
            }
            HotkeyAction::SelectAllOverlays => {
                let _ = self.select_all_overlays(cx);
                None
            }
            HotkeyAction::DeleteSelectedOverlays => {
                if self.machine.has_active_pointer_session() {
                    return false;
                }
                let _ = self.delete_selected_overlays(cx);
                None
            }
            HotkeyAction::ToggleTheme => {
                let _ = self.toggle_theme(cx);
                None
            }
            HotkeyAction::PreviousMarker => return self.navigate_marker(false, cx),
            HotkeyAction::NextMarker => return self.navigate_marker(true, cx),
            HotkeyAction::Suppress => None,
        };
        if let Some(key) = navigation {
            let _ = self.handle_input_event(
                InputEvent::Key {
                    key,
                    modifiers: Modifiers::default(),
                },
                cx,
            );
        }
        true
    }

    /// 在展开菜单中移动键盘高亮：Down/Tab 首尾向前循环，Up/Shift+Tab 反向循环，
    /// Home/End 跳到两端。仅改 GPUI 过渡下标并递增 ui_revision；不改核心状态、
    /// 选择、工具或视口。
    fn move_overlay_menu_highlight(&mut self, key: HotkeyKey, reverse: bool) -> bool {
        let Some(group) = self.open_overlay_toolbar_group else {
            return false;
        };
        let count = group.tools().len();
        if count == 0 {
            return false;
        }
        let current = self
            .open_overlay_toolbar_menu_index
            .filter(|&index| index < count);
        let next = match (key, reverse) {
            (HotkeyKey::ArrowDown, _) | (HotkeyKey::Tab, false) => Some(match current {
                Some(index) => (index + 1) % count,
                None => 0,
            }),
            (HotkeyKey::ArrowUp, _) | (HotkeyKey::Tab, true) => Some(match current {
                Some(0) | None => count - 1,
                Some(index) => index - 1,
            }),
            (HotkeyKey::Home, _) => Some(0),
            (HotkeyKey::End, _) => Some(count - 1),
            _ => return false,
        };
        self.open_overlay_toolbar_menu_index = next;
        self.ui_revision = self.ui_revision.wrapping_add(1);
        true
    }

    pub(crate) fn prepaint_frame(
        &mut self,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> KLineChartPrepaint {
        let prepaint_started = Instant::now();
        let dirty_consumed = self.dirty.take();
        let realtime_updates = std::mem::take(&mut self.pending_realtime_updates);
        self.frame_dirty_consumed = dirty_consumed;
        self.frame_realtime_updates = realtime_updates;
        let width = bounds.size.width.to_f64();
        let height = bounds.size.height.to_f64();
        let scale_factor = window.scale_factor();
        // 响应式价格轴以真实窗口视口宽度判定（不是图表 bounds，也不是包含侧栏前的
        // 容器宽度）：完整 Demo 1280 桌面含侧栏时图表 bounds 约 1028，但视口 1280
        // 仍保持标准价格轴；嵌入模式视口 1280 也不受影响。
        let compact_price_axis = compact_price_axis_enabled(
            self.config.responsive_price_axis,
            window.viewport_size().width.to_f64(),
        );
        if compact_price_axis != self.price_axis_compact {
            self.price_axis_compact = compact_price_axis;
            self.ui_revision = self.ui_revision.wrapping_add(1);
        }
        let toolbar_layout = if self.config.overlay_toolbar && !self.config.overlay_toolbar_groups {
            Some(self.compute_overlay_toolbar_layout(bounds))
        } else {
            None
        };
        self.toolbar_layout = toolbar_layout;
        self.last_chart_bounds = Some(Rect::new(
            bounds.origin.x.to_f64(),
            bounds.origin.y.to_f64(),
            bounds.size.width.to_f64(),
            bounds.size.height.to_f64(),
        ));
        // 面板隐藏即退出 hex 输入态，避免恢复时旧缓冲复活拦截画布快捷键；
        // 当前帧本来就在绘制，仅真实清理字段、不额外 notify 以免触发多余重绘。
        if self.overlay_style_input.is_some() && self.overlay_style_editor_layout().is_none() {
            self.overlay_style_input = None;
        }

        let effective_layout = self.effective_layout();
        let main_visible = effective_layout
            .panes
            .first()
            .is_some_and(|pane| matches!(pane.kind, PaneKind::Main));
        let price_axis_style = self.effective_price_axis_style();
        let solved = solve_layout(&effective_layout, Rect::new(0.0, 0.0, width, height));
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
        let display_options = self.effective_display_options();
        let axis_scales = compute_axis_scales(
            &self.series,
            &viewport,
            &effective_layout,
            &solved,
            &self.indicators,
            Some(self.config.price_scale_mode),
        );
        let marker_cards_allowed = self.marker_cards_allowed();
        let key = SceneCacheKey {
            series_revision: self.series.revision(),
            series_len: self.series.len(),
            state_revision: self.state.revision(),
            viewport,
            crosshair,
            axis_scales: axis_scales.clone(),
            theme_revision: self.theme_revision,
            chart_style: self.config.chart_style,
            display: display_options,
            show_last_price_line: self.config.show_last_price_line,
            price_axis_compact: self.price_axis_compact,
            width_bits: width.to_bits(),
            height_bits: height.to_bits(),
            scale_factor_bits: scale_factor.to_bits(),
            font_family: self.config.font_family.clone(),
            price_scale_mode: self.config.price_scale_mode,
            locale: self.config.locale,
            tick_formatters: self.config.tick_formatters.clone(),
            tooltip_formatter: self.config.tooltip_formatter.clone(),
            ui_revision: self.ui_revision,
            indicator_revision: self.indicators.revision(),
            x_axis_height_bits: self.layout.x_axis_height.to_bits(),
            y_axis_width_bits: self.layout.y_axis_width.to_bits(),
            gap_bits: self.layout.gap.to_bits(),
            load_status: load_status.clone(),
            load_generation,
            markers_revision: self.markers_revision,
            hovered_marker: self.hovered_marker,
            active_marker: self.active_marker,
            marker_cards_allowed,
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
                self.config.chart_style,
                &effective_layout,
                &solved,
                &axis_scales,
                &self.indicators,
                self.state.overlays(),
                self.state.selected_overlay(),
                self.state.selected_overlays(),
                self.machine.marquee_rect(),
                crosshair,
                self.param_dialog.as_ref(),
                &load_status,
                &display_options,
                &self.config.time_zone,
                self.config.locale,
                &self.config.tick_formatters,
                &self.config.tooltip_formatter,
                self.config.show_last_price_line,
                price_axis_style,
                &self.markers,
                self.hovered_marker,
                self.active_marker,
                marker_cards_allowed,
            );
            self.scene_cache = Some(SceneCache {
                key,
                solved: solved.clone(),
                scene: Arc::new(built.scene),
                main_visible,
                axis_scales,
                price_ticks: built.price_ticks,
                time_ticks: built.time_ticks,
                legend_hits: built.legend_hits,
                dialog_layout: built.dialog_layout,
                axis_overlaps: built.axis_overlaps,
                axis_overflows: built.axis_overflows,
                indicator_prims: built.indicator_prims,
                load_banner: built.load_banner,
                marker_layout: built.marker_layout,
            });
        }
        // 布局后回收：离屏、被碰撞跳过或失去 detail 的 hover/active 不再合法。
        // 该路径只改交互状态，不 bump markers_revision；清理后与本次刚构建的场景对齐。
        self.prune_invalid_marker_interaction(cx);
        self.scene_build_us = duration_us(prepaint_started);

        let (scene, cached_solved) = match self.scene_cache.as_ref() {
            Some(cache) => (Arc::clone(&cache.scene), cache.solved.clone()),
            None => (Arc::new(Scene::default()), solved),
        };
        self.last_solved = Some(cached_solved.clone());
        self.emit_chart_events();
        self.sync_link_group(cx);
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
                cache
                    .price_ticks
                    .iter()
                    .flat_map(|pane| pane.iter())
                    .map(|ticks| ticks.len())
                    .sum(),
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
        let summary = self.accessibility_summary();
        let focus_color = crate::theme::hsla(self.theme.series_palette[0]);
        let mut root = div()
            .id("klinegp-chart")
            .debug_selector(|| "klinegp-chart".into())
            .accessibility_id("klinegp-chart")
            .relative()
            .size_full()
            .track_focus(&self.focus_handle)
            .tab_index(0)
            .focusable()
            .role(Role::Group)
            .aria_label(summary);
        let style_editor = self.overlay_style_editor_layout().and_then(|layout| {
            let chart_bounds = self.last_chart_bounds?;
            Some(self.render_overlay_style_editor(&layout, chart_bounds, cx))
        });
        let grouped_menu = if self.config.overlay_toolbar && self.config.overlay_toolbar_groups {
            self.overlay_grouped_toolbar_layout().and_then(|layout| {
                layout
                    .menu
                    .as_ref()
                    .map(|menu| self.render_overlay_tool_group_menu(&layout, menu, cx))
            })
        } else {
            None
        };
        if self.config.overlay_toolbar {
            let toolbar = self.render_overlay_toolbar(cx);
            root = root.flex().flex_col();
            if self.config.overlay_style_editor {
                let mut chart_area = div()
                    .relative()
                    .flex_1()
                    .w_full()
                    .child(KLineChartElement::new(cx.entity()).size_full());
                if let Some(panel) = style_editor {
                    chart_area = chart_area.child(panel);
                }
                root = root.child(toolbar).child(chart_area);
            } else {
                root = root
                    .child(toolbar)
                    .child(KLineChartElement::new(cx.entity()).flex_1().w_full());
            }
        } else {
            root = root.child(KLineChartElement::new(cx.entity()).size_full());
            if let Some(panel) = style_editor {
                root = root.child(panel);
            }
        }
        if let Some(menu) = grouped_menu {
            root = root.child(menu);
        }
        if self.focus_handle.is_focused(window) {
            // 绝对定位的 1px 焦点环不参与布局：不改变 chart Element 的 scene bounds，
            // 也不进入 core Scene / 绘制统计。
            root = root.child(
                div()
                    .id("klinegp-chart-focus-ring")
                    .debug_selector(|| "klinegp-chart-focus-ring".into())
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .border_1()
                    .border_color(focus_color),
            );
        }
        root
    }
}

impl KLineChartView {
    /// 工具栏使用 GPUI div/flex 绘制（不使用 canvas）；默认 21 个按钮，
    /// theme_toggle=true 时追加第 22 个「主题」；每个宽 [`OVERLAY_TOOLBAR_BUTTON_WIDTH`]、
    /// 高 30 逻辑 px、无间距，超出可用宽度时按 `flex_wrap` 换行（总高度随行数增长）。
    fn render_overlay_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.config.overlay_toolbar_groups {
            return self.render_grouped_overlay_toolbar(cx);
        }
        let toolbar_bg = crate::theme::rgba(self.theme.tooltip_bg);
        let toolbar_text = crate::theme::rgba(self.theme.tooltip_text);
        let active_bg = crate::theme::rgba(self.theme.series_palette[0]);
        let focus_color = crate::theme::hsla(self.theme.series_palette[0]);
        let mut actions = OVERLAY_TOOLBAR_ACTIONS.to_vec();
        if self.config.theme_toggle {
            actions.push(OverlayToolbarAction::ToggleTheme);
        }
        let mut buttons: Vec<AnyElement> = Vec::with_capacity(actions.len());
        for (index, action) in actions.into_iter().enumerate() {
            let active = self.overlay_toolbar_action_active(action);
            let enabled = self.overlay_toolbar_action_enabled(action);
            let mut button = div()
                .id(("overlay-toolbar-button", index))
                .debug_selector(move || format!("overlay-toolbar-{index}"))
                .h(px(OVERLAY_TOOLBAR_HEIGHT as f32))
                .w(px(OVERLAY_TOOLBAR_BUTTON_WIDTH as f32))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .bg(if active { active_bg } else { toolbar_bg })
                .text_color(toolbar_text)
                .text_size(px(12.0))
                .tab_index(0)
                .focusable()
                .role(Role::Button)
                .aria_label(action.label_for(self.config.locale))
                .focus_visible(move |style| style.border_1().border_color(focus_color));
            if !enabled {
                button = button.opacity(0.4);
            }
            buttons.push(
                button
                    .child(action.label_for(self.config.locale))
                    .on_click(cx.listener(move |view, _event, _window, cx| {
                        cx.stop_propagation();
                        let _ = view.apply_overlay_toolbar_action(action, cx);
                    }))
                    .into_any_element(),
            );
        }
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_row()
            .flex_wrap()
            .bg(toolbar_bg)
            .children(buttons)
            .into_any_element()
    }

    /// 分组模式的顶层工具栏：选择、四个分组入口、删除、锁定与可选主题，使用与平铺
    /// 模式相同的 60×30 按钮和 `flex_wrap`。点击分组只切换 GPUI 菜单状态；点击直接
    /// 动作复用统一 `apply_overlay_toolbar_action`。打开分组后焦点回到图表包装层，
    /// 便于 Escape 收起菜单。鼠标按下不把焦点从图表包装层移给按钮，避免已展开菜单
    /// 被失焦回调提前收起；任意顶层按钮的点击在提交后都把焦点还给图表包装层。
    /// 菜单已展开时悬停其他分组按钮切换菜单并清除高亮；菜单未展开时悬停不打开。
    /// 悬停切换后首次点击该分组按钮会固定菜单（不会因悬停已开而立刻收起），再点才收起。
    fn render_grouped_overlay_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let toolbar_bg = crate::theme::rgba(self.theme.tooltip_bg);
        let toolbar_text = crate::theme::rgba(self.theme.tooltip_text);
        let active_bg = crate::theme::rgba(self.theme.series_palette[0]);
        let focus_color = crate::theme::hsla(self.theme.series_palette[0]);
        let entries = grouped_toolbar_entries(self.config.theme_toggle);
        let mut buttons: Vec<AnyElement> = Vec::with_capacity(entries.len());
        for (index, entry) in entries.into_iter().enumerate() {
            let (active, enabled, expanded) = match entry {
                OverlayGroupedToolbarEntry::Action(action) => (
                    self.overlay_toolbar_action_active(action),
                    self.overlay_toolbar_action_enabled(action),
                    false,
                ),
                OverlayGroupedToolbarEntry::Group(group) => (
                    self.state
                        .active_overlay_tool()
                        .is_some_and(|tool| group.contains_tool(tool)),
                    true,
                    self.expanded_overlay_tool_group() == Some(group),
                ),
            };
            let label = entry.label_for(self.config.locale);
            let mut button = div()
                .id(("overlay-toolbar-group-entry", index))
                .debug_selector(move || format!("overlay-toolbar-entry-{index}"))
                .h(px(OVERLAY_TOOLBAR_HEIGHT as f32))
                .w(px(OVERLAY_TOOLBAR_BUTTON_WIDTH as f32))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .bg(if active || expanded {
                    active_bg
                } else {
                    toolbar_bg
                })
                .text_color(toolbar_text)
                .text_size(px(12.0))
                .tab_index(0)
                .focusable()
                .role(Role::Button)
                .aria_label(label)
                .focus_visible(move |style| style.border_1().border_color(focus_color));
            if !enabled {
                button = button.opacity(0.4);
            }
            buttons.push(
                button
                    .child(label)
                    // 鼠标按下不要把焦点从图表包装层移到按钮；否则分组已在展开时，
                    // 失焦回调先收起菜单，随后的点击又会把它重新展开。键盘 Tab 聚焦
                    // 与激活不受影响；点击仍由 on_click 处理并恢复图表焦点。
                    .on_mouse_down(
                        GpuiMouseButton::Left,
                        cx.listener(|_view, _event, window, _cx| {
                            window.prevent_default();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |view, _event, _window, cx| {
                        if let OverlayGroupedToolbarEntry::Group(group) = entry {
                            let _ = view.hover_overlay_tool_group(group, cx);
                        }
                    }))
                    .on_click(cx.listener(move |view, _event, window, cx| {
                        cx.stop_propagation();
                        match entry {
                            OverlayGroupedToolbarEntry::Action(action) => {
                                let _ = view.apply_overlay_toolbar_action(action, cx);
                            }
                            OverlayGroupedToolbarEntry::Group(group) => {
                                let _ = view.click_overlay_tool_group(group, cx);
                            }
                        }
                        // 所有鼠标点击后的分组工具栏都把焦点还给图表包装层，
                        // 让方向键/Escape 可立即继续操作。
                        window.focus(&view.focus_handle, cx);
                    }))
                    .into_any_element(),
            );
        }
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_row()
            .flex_wrap()
            .bg(toolbar_bg)
            .children(buttons)
            .into_any_element()
    }

    /// 绘制已展开分组的下拉菜单。菜单作为根容器中图表之后的绝对定位兄弟层绘制，
    /// 坐标相对工具栏原点；每项高 30、宽为工具栏宽度与 120 的较小值。菜单无外边框，
    /// 使其真实控件边界与只读布局一致。点击项仍走 `apply_overlay_toolbar_action`，
    /// 成功设置工具或选择模式并收起菜单。
    /// 键盘高亮（`menu.highlighted_index`）与当前活动工具相互独立：前者用主色背景
    /// 加亮色内描边表示待确认项，后者只由 `item.active` 标记已生效工具。
    fn render_overlay_tool_group_menu(
        &self,
        toolbar: &OverlayGroupedToolbarLayout,
        menu: &OverlayToolbarGroupMenuLayout,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let panel_bg = crate::theme::rgba(self.theme.tooltip_bg);
        let panel_text = crate::theme::rgba(self.theme.tooltip_text);
        let active_bg = crate::theme::rgba(self.theme.series_palette[0]);
        let focus_color = crate::theme::hsla(self.theme.series_palette[0]);
        let local_left = (menu.rect.left() - toolbar.rect.left()) as f32;
        let local_top = (menu.rect.top() - toolbar.rect.top()) as f32;
        let mut items: Vec<AnyElement> = Vec::with_capacity(menu.items.len());
        for (index, item) in menu.items.iter().enumerate() {
            let action = item.action;
            let keyboard_highlighted = menu.highlighted_index == Some(index);
            let mut button = div()
                .id(("overlay-toolbar-group-item", index))
                .debug_selector(move || format!("overlay-group-item-{index}"))
                .absolute()
                .left(px(0.0))
                .top(px(index as f32 * OVERLAY_TOOLBAR_HEIGHT as f32))
                .w(px(item.rect.width as f32))
                .h(px(OVERLAY_TOOLBAR_HEIGHT as f32))
                .flex()
                .items_center()
                .justify_center()
                .bg(if item.active || keyboard_highlighted {
                    active_bg
                } else {
                    panel_bg
                })
                .text_color(panel_text)
                .text_size(px(12.0))
                .border_1()
                .border_color(if keyboard_highlighted {
                    crate::theme::hsla(self.theme.tooltip_text)
                } else {
                    crate::theme::hsla(self.theme.tooltip_bg)
                })
                .tab_index(0)
                .focusable()
                .role(Role::Button)
                .aria_label(item.label)
                .focus_visible(move |style| style.border_1().border_color(focus_color));
            if !item.enabled {
                button = button.opacity(0.4);
            }
            items.push(
                button
                    .child(item.label)
                    // 菜单项也是图表内的临时控件：鼠标按下不偷焦点，提交后
                    // 回到图表包装层，避免临时控件被移除后丢失键盘上下文。
                    .on_mouse_down(
                        GpuiMouseButton::Left,
                        cx.listener(|_view, _event, window, _cx| {
                            window.prevent_default();
                        }),
                    )
                    .on_click(cx.listener(move |view, _event, window, cx| {
                        cx.stop_propagation();
                        let _ = view.apply_overlay_toolbar_action(action, cx);
                        window.focus(&view.focus_handle, cx);
                    }))
                    .into_any_element(),
            );
        }
        div()
            .id("klinegp-overlay-group-menu")
            .debug_selector(|| "klinegp-overlay-group-menu".into())
            .absolute()
            .left(px(local_left))
            .top(px(local_top))
            .w(px(menu.rect.width as f32))
            .h(px(menu.rect.height as f32))
            .bg(panel_bg)
            .rounded(px(4.0))
            .children(items)
            .into_any_element()
    }

    /// 在图表区域右上角绘制 GPUI 样式编辑面板；坐标由纯布局 [`OverlayStyleEditorLayout`]
    /// 给出，控件按面板相对位置绝对定位。颜色按钮只显示色块（可访问标签说明序号），
    /// 其余按钮显示文本；激活态使用主题主色背景/亮色描边，禁用态降低不透明度。
    fn render_overlay_style_editor(
        &self,
        layout: &OverlayStyleEditorLayout,
        chart_bounds: Rect,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let panel_bg = crate::theme::rgba(self.theme.tooltip_bg);
        let panel_text = crate::theme::rgba(self.theme.tooltip_text);
        let active_bg = crate::theme::rgba(self.theme.series_palette[0]);
        let focus_color = crate::theme::hsla(self.theme.series_palette[0]);
        let title = if self.config.locale == Locale::EnUs {
            "Style"
        } else {
            "样式"
        };
        let local_left = (layout.rect.left() - chart_bounds.left()) as f32;
        let local_top = (layout.rect.top() - chart_bounds.top()) as f32;
        let mut controls: Vec<AnyElement> = Vec::with_capacity(layout.controls.len());
        for (index, control) in layout.controls.iter().enumerate() {
            let action = control.action;
            let left = (control.rect.left() - layout.rect.left()) as f32;
            let top = (control.rect.top() - layout.rect.top()) as f32;
            let mut button = div()
                .id(("overlay-style-control", index))
                .debug_selector(move || format!("overlay-style-{index}"))
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(control.rect.width as f32))
                .h(px(control.rect.height as f32))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(11.0))
                .text_color(panel_text)
                .tab_index(0)
                .focusable()
                .role(Role::Button)
                .aria_label(control.label)
                .focus_visible(move |style| style.border_2().border_color(focus_color));
            if let OverlayStyleEditorAction::SetColor(color_index) = action {
                let fill = self
                    .theme
                    .series_palette
                    .get(usize::from(color_index))
                    .copied()
                    .unwrap_or(self.theme.tooltip_bg);
                let border = if control.active {
                    crate::theme::hsla(self.theme.tooltip_text)
                } else {
                    crate::theme::hsla(self.theme.tooltip_bg)
                };
                button = button
                    .bg(crate::theme::rgba(fill))
                    .rounded(px(4.0))
                    .border_2()
                    .border_color(border);
            } else if action == OverlayStyleEditorAction::Close {
                button = button
                    .bg(panel_bg)
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(crate::theme::hsla(self.theme.axis_text))
                    .text_size(px(14.0))
                    .child("×");
            } else {
                button = button
                    .bg(if control.active { active_bg } else { panel_bg })
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(crate::theme::hsla(self.theme.axis_text))
                    .child(control.label);
            }
            if !control.enabled {
                button = button.opacity(0.4);
            }
            controls.push(
                button
                    .on_click(cx.listener(move |view, _event, _window, cx| {
                        cx.stop_propagation();
                        if view.overlay_style_input.take().is_some() {
                            cx.notify();
                        }
                        let _ = view.apply_overlay_style_editor_action(action, cx);
                    }))
                    .into_any_element(),
            );
        }
        let hex_box = self.render_overlay_style_hex_input(layout, panel_text, focus_color, cx);
        div()
            .id("klinegp-overlay-style-editor")
            .debug_selector(|| "klinegp-overlay-style-editor".into())
            .absolute()
            .left(px(local_left))
            .top(px(local_top))
            .w(px(layout.rect.width as f32))
            .h(px(layout.rect.height as f32))
            .bg(panel_bg)
            .rounded(px(6.0))
            .child(
                div()
                    .absolute()
                    .left(px(8.0))
                    .top(px(8.0))
                    .text_size(px(12.0))
                    .text_color(panel_text)
                    .child(title),
            )
            .children(controls)
            .child(hex_box)
            .into_any_element()
    }

    /// 绘制自定义颜色 hex 输入框（GPUI 覆盖层，不进入 `controls` 假 action）。
    ///
    /// 刻意不加 `.tab_index()` / `.focusable()`：避免焦点从 `self.focus_handle` 移走触发
    /// `on_blur` 把输入态/面板关掉；点击时显式 `window.focus(&view.focus_handle)`，由
    /// `on_key_down` 的输入态分支统一处理键盘输入。
    fn render_overlay_style_hex_input(
        &self,
        layout: &OverlayStyleEditorLayout,
        panel_text: gpui::Rgba,
        focus_color: gpui::Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let axis_text_color = crate::theme::hsla(self.theme.axis_text);
        let (text, text_color, border_color) =
            if let Some(input) = self.overlay_style_input.as_ref() {
                let text = if input.text.is_empty() {
                    "#RRGGBB".to_owned()
                } else {
                    format!("{}|", input.text)
                };
                let text_color = if input.text.is_empty() {
                    crate::theme::rgba(self.theme.axis_text)
                } else {
                    panel_text
                };
                let border_color = if input.error {
                    crate::theme::hsla(self.theme.down)
                } else {
                    focus_color
                };
                (text, text_color, border_color)
            } else {
                let hex = self
                    .state
                    .selected_overlay()
                    .and_then(|id| self.state.overlay(id))
                    .map(|overlay| match overlay.style.color {
                        OverlayColor::Custom(color) if color.a != 255 => format!(
                            "#{:02X}{:02X}{:02X}{:02X}",
                            color.r, color.g, color.b, color.a
                        ),
                        OverlayColor::Custom(color) => format_hex_color(color),
                        OverlayColor::Palette(index) => {
                            format_hex_color(self.theme.series_palette[usize::from(index) % 8])
                        }
                    })
                    .unwrap_or_else(|| format_hex_color(self.theme.series_palette[0]));
                (hex, panel_text, axis_text_color)
            };

        let rect = layout.hex_input_rect;
        let left = (rect.left() - layout.rect.left()) as f32;
        let top = (rect.top() - layout.rect.top()) as f32;
        let aria_label = if self.config.locale == Locale::EnUs {
            "Custom color hex"
        } else {
            "自定义颜色 hex"
        };
        let locked = self
            .state
            .selected_overlay()
            .and_then(|id| self.state.overlay(id))
            .is_none_or(|overlay| overlay.locked);

        let mut hex_box = div()
            .id("overlay-style-hex-input")
            .debug_selector(|| "overlay-style-hex-input".into())
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(rect.width as f32))
            .h(px(rect.height as f32))
            .flex()
            .items_center()
            .px_2()
            .text_size(px(11.0))
            .text_color(text_color)
            .rounded(px(4.0))
            .border_1()
            .border_color(border_color)
            .aria_label(aria_label)
            .child(text);
        if locked {
            hex_box = hex_box.opacity(0.4);
        } else {
            hex_box = hex_box.on_click(cx.listener(move |view, _event, window, cx| {
                cx.stop_propagation();
                window.focus(&view.focus_handle, cx);
                // 与分组菜单双向互斥：进入 hex 输入时收起已展开的分组菜单，避免菜单键盘导航与 hex 输入争抢按键。
                view.open_overlay_toolbar_group = None;
                view.open_overlay_toolbar_group_from_hover = false;
                view.open_overlay_toolbar_menu_index = None;
                // 首次进入从空串开始；已在输入态时重复点击保留未提交缓冲，避免误清输入。
                if view.overlay_style_input.is_none()
                    && let Some(overlay_id) = view.state.selected_overlay()
                {
                    view.overlay_style_input = Some(OverlayStyleHexInput {
                        overlay_id,
                        text: String::new(),
                        error: false,
                    });
                }
                cx.notify();
            }));
        }
        hex_box.into_any_element()
    }
}

#[expect(clippy::too_many_arguments)]
fn build_scene_data(
    series: &Series,
    viewport: &Viewport,
    theme: &Theme,
    chart_style: ChartStyle,
    chart_layout: &ChartLayout,
    solved: &SolvedLayout,
    axis_scales: &[PaneAxisScales],
    indicators: &IndicatorSet,
    overlays: &[Overlay],
    selected_overlay: Option<OverlayId>,
    selected_overlays: &[OverlayId],
    marquee: Option<Rect>,
    crosshair: Option<CrosshairState>,
    dialog: Option<&ParamDialog>,
    load_status: &LoadStatus,
    display_options: &DisplayOptions,
    time_zone: &ChartTimeZone,
    locale: Locale,
    tick_formatters: &AxisTickFormatters,
    tooltip_formatter: &TooltipFormatter,
    show_last_price_line: bool,
    price_axis_style: PriceAxisStyle,
    markers: &[ChartMarker],
    hovered_marker: Option<MarkerId>,
    active_marker: Option<MarkerId>,
    marker_cards_allowed: bool,
) -> BuiltScene {
    compose_chart_scene(&ChartSceneInput {
        series,
        viewport,
        theme,
        chart_style,
        chart_layout,
        solved,
        axis_scales,
        indicators,
        overlays,
        selected_overlay,
        selected_overlays,
        marquee,
        crosshair,
        dialog,
        load_status,
        display_options,
        time_zone,
        locale,
        tick_formatters,
        tooltip_formatter,
        show_last_price_line,
        price_axis_style,
        markers,
        hovered_marker,
        active_marker,
        marker_cards_allowed,
        metrics: SceneMetrics::default(),
    })
}

impl Drop for KLineChartView {
    fn drop(&mut self) {
        self.teardown_realtime();
        self.realtime_task = None;
    }
}

fn core_point(position: Point<Pixels>) -> CorePoint {
    CorePoint {
        x: position.x.to_f64(),
        y: position.y.to_f64(),
    }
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

/// 返回指针命中的可见 pane（含边界，多命中取最靠上）；坐标非有限或未命中返回 None。
fn pane_at_plot(solved: &SolvedLayout, position: CorePoint) -> Option<PaneId> {
    solved
        .panes
        .iter()
        .find(|pane| rect_contains(pane.plot, position))
        .map(|pane| pane.pane_id)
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

fn period_summary_label(period: Period, locale: Locale) -> String {
    if locale == Locale::EnUs {
        return match period {
            Period::Min1 => "1 minute".to_owned(),
            Period::Min5 => "5 minutes".to_owned(),
            Period::Min15 => "15 minutes".to_owned(),
            Period::Min30 => "30 minutes".to_owned(),
            Period::Hour1 => "1 hour".to_owned(),
            Period::Hour4 => "4 hours".to_owned(),
            Period::Day1 => "1 day".to_owned(),
            Period::Week1 => "1 week".to_owned(),
            Period::Month1 => "1 month".to_owned(),
            Period::Second1 => "1 second".to_owned(),
            Period::Second5 => "5 seconds".to_owned(),
            Period::Second15 => "15 seconds".to_owned(),
            Period::Second30 => "30 seconds".to_owned(),
            Period::Year1 => "1 year".to_owned(),
            Period::Custom(_) => period.label(),
            _ => period.label(),
        };
    }
    match period {
        Period::Min1 => "1 分钟".to_owned(),
        Period::Min5 => "5 分钟".to_owned(),
        Period::Min15 => "15 分钟".to_owned(),
        Period::Min30 => "30 分钟".to_owned(),
        Period::Hour1 => "1 小时".to_owned(),
        Period::Hour4 => "4 小时".to_owned(),
        Period::Day1 => "日线".to_owned(),
        Period::Week1 => "周线".to_owned(),
        Period::Month1 => "月线".to_owned(),
        Period::Second1 => "1 秒".to_owned(),
        Period::Second5 => "5 秒".to_owned(),
        Period::Second15 => "15 秒".to_owned(),
        Period::Second30 => "30 秒".to_owned(),
        Period::Year1 => "年线".to_owned(),
        Period::Custom(_) => period.label(),
        _ => period.label(),
    }
}

fn duration_us(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1_000_000.0
}

/// 响应式价格轴判定：仅当配置开启且视口宽度为有限值并小于断点
/// [`COMPACT_PRICE_AXIS_BREAKPOINT`] 时使用紧凑价格轴。
fn compact_price_axis_enabled(enabled: bool, viewport_width: f64) -> bool {
    enabled && viewport_width.is_finite() && viewport_width < COMPACT_PRICE_AXIS_BREAKPOINT
}

#[cfg(test)]
mod tests {
    use super::*;
    use klinegp_core::{AXIS_LABEL_FONT_SIZE, auto_follow_right, hide_ticks_under_price_bubble};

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
        assert!(config.zoom_enabled, "zoom_enabled defaults to true");
        assert!(config.scroll_enabled, "scroll_enabled defaults to true");
        assert!(
            single.zoom_enabled,
            "single_pane inherits zoom_enabled = true"
        );
        assert!(
            single.scroll_enabled,
            "single_pane inherits scroll_enabled = true"
        );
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

    fn tick(y: f64) -> PriceTick {
        PriceTick {
            value: y,
            y,
            label: format!("{y}"),
        }
    }

    #[test]
    fn last_price_bubble_hides_only_overlapping_primary_axis_ticks() {
        let mut ticks = vec![
            vec![vec![
                tick(60.0),
                tick(90.0),
                tick(100.0),
                tick(110.0),
                tick(140.0),
            ]],
            vec![vec![tick(100.0)]],
        ];
        // 气泡带 [90, 110]：刻度文本半高 9 → 仅 y∈(81,119) 的刻度被剔除。
        let bubble = Rect::new(352.8, 90.0, 53.2, 20.0);
        hide_ticks_under_price_bubble(&mut ticks, Some(bubble), AXIS_LABEL_FONT_SIZE);
        let kept: Vec<f64> = ticks[0][0].iter().map(|t| t.y).collect();
        assert_eq!(kept, vec![60.0, 140.0]);
        assert_eq!(ticks[1][0].len(), 1, "other panes are untouched");

        // 没有气泡 / 无效气泡时列表原样保留。
        let mut untouched = vec![vec![vec![tick(100.0)]]];
        hide_ticks_under_price_bubble(&mut untouched, None, AXIS_LABEL_FONT_SIZE);
        hide_ticks_under_price_bubble(
            &mut untouched,
            Some(Rect::new(0.0, 0.0, 0.0, 0.0)),
            AXIS_LABEL_FONT_SIZE,
        );
        assert_eq!(untouched[0][0].len(), 1);

        // 空列表不 panic。
        let mut empty: Vec<Vec<Vec<PriceTick>>> = Vec::new();
        hide_ticks_under_price_bubble(&mut empty, Some(bubble), AXIS_LABEL_FONT_SIZE);
        assert!(empty.is_empty());

        // 紧凑样式：11px 刻度半高 8.25，气泡 [90, 108]；81.5 不再被 9px 标准半高误伤，
        // 而 100 仍处在气泡带内被剔除。
        let mut compact_ticks = vec![vec![vec![tick(60.0), tick(81.5), tick(100.0), tick(140.0)]]];
        let compact_bubble = Rect::new(352.8, 90.0, 56.0, 18.0);
        hide_ticks_under_price_bubble(&mut compact_ticks, Some(compact_bubble), 11.0);
        let kept: Vec<f64> = compact_ticks[0][0].iter().map(|t| t.y).collect();
        assert_eq!(kept, vec![60.0, 81.5, 140.0]);
    }

    #[test]
    fn responsive_price_axis_is_opt_in_and_uses_viewport_breakpoint() {
        let default = ChartConfig::default();
        assert!(!default.responsive_price_axis);
        assert!(!ChartConfig::single_pane().responsive_price_axis);
        assert!(!compact_price_axis_enabled(false, 320.0));
        assert!(!compact_price_axis_enabled(false, 1440.0));
        for width in [1.0, 320.0, 390.0, 768.0, 1024.0, 1279.0] {
            assert!(
                compact_price_axis_enabled(true, width),
                "width {width} should use the compact price axis"
            );
        }
        for width in [1280.0, 1281.0, 1440.0] {
            assert!(
                !compact_price_axis_enabled(true, width),
                "width {width} should keep the standard price axis"
            );
        }
        assert!(!compact_price_axis_enabled(true, f64::NAN));
        assert!(!compact_price_axis_enabled(true, f64::INFINITY));
    }
}
