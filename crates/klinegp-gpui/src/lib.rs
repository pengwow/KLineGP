//! KLineGP 的 GPUI 0.3.0 生产适配层（P6 Overlay 画线、P4 多 pane 与指标、P3 交互状态机、P2 场景渲染）。
//!
//! 本 crate 提供 `KLineChartView`（GPUI `Render` Entity）与 `KLineChartElement`（自定义
//! `Element`）；不创建窗口/Root，不依赖 `canvas()`。坐标统一为 scene-local 逻辑 px
//! （f64），时间单位 UTC 毫秒，价格单位沿用原始数值单位；滚轮 `dy_spec` 为逻辑 px。
//!
//! P3 的鼠标、滚轮、键盘、Leave 与 FocusLost 由本 crate 翻译成 core 的 `InputEvent`，
//! 全部交给 `KLineChartView::handle_input_event` → `InteractionMachine` →
//! `ChartState::apply_actions`，适配层不直接修改 viewport / crosshair。
//!
//! P4 的默认 ChartConfig 为 1 主图 + VOL + MACD + RSI 四个 pane；单 pane opt-out 使用
//! ChartConfig::single_pane()。图例命中、参数弹窗与分隔条拖动在 View 的薄输入层处理，
//! 价格轴、指标图元与多 pane 场景由 core 的 P4 scene builder 生成。
//!
//! P6 的 Overlay 画线默认关闭工具栏（兼容既有布局）；`ChartConfig::overlay_toolbar = true`
//! 时在顶部显示 GPUI 工具栏（选择/十八种画线/删除/锁定，窄宽自动换行）。全部 Overlay 状态修改
//! 仍经 `ChartState::apply` / `replace_overlays`，场景在 `Layer::Overlay` 裁剪到主图 plot。
//!
//! P22 的主图形态由 core `ChartStyle` 的六种取值控制；`ChartConfig::chart_style` 设初始值，
//! `KLineChartView::set_chart_style` 运行时只失效 Scene 缓存并请求重绘，不改数据与视口。
//!
//! 典型用法：在宿主 `Render` 中把 `cx.new(|cx| KLineChartView::new(series, config,
//! theme, cx))` 得到的 `Entity<KLineChartView>` 作为 `.child(view)` 挂入布局。

pub mod chart_events;
pub mod element;
pub mod event;
pub mod hotkeys;
pub mod link_group;
mod marker_input;
pub mod overlay_style;
pub mod overlay_toolbar_groups;
pub mod painter;
pub mod realtime;
pub mod text;
pub mod theme;
pub mod view;
pub mod workspace_store;

pub use chart_events::{
    ChartEvent, ChartEventListener, ChartEventSubscriptionId, ViewportActionKind,
};
pub use element::{KLineChartElement, KLineChartPrepaint};
pub use event::{
    PointerButton, PointerModifiers, WHEEL_ZOOM_SENSITIVITY, key_down_core, key_from_keystroke,
    local_position, modifiers_to_core, mouse_button_to_core, mouse_down_core, mouse_move_core,
    mouse_up_core, pointer_button, pointer_modifiers, scroll_core, scroll_dy_spec,
    scroll_pixel_delta, wheel_factor, wheel_zoom_factor,
};
pub use hotkeys::{
    CustomHotkeyBinding, HotkeyAction, HotkeyBinding, HotkeyBindingError, HotkeyBindings, HotkeyKey,
};
pub use link_group::ChartLinkGroup;
pub use overlay_style::{
    OVERLAY_STYLE_BUTTON_HEIGHT, OVERLAY_STYLE_EDITOR_HEIGHT, OVERLAY_STYLE_EDITOR_MARGIN,
    OVERLAY_STYLE_EDITOR_WIDTH, OVERLAY_STYLE_LINE_WIDTH_PRESETS, OVERLAY_STYLE_SWATCH_SIZE,
    OverlayStyleEditorAction, OverlayStyleEditorControl, OverlayStyleEditorLayout,
};
pub use overlay_toolbar_groups::{
    OVERLAY_TOOLBAR_GROUP_MENU_WIDTH, OverlayGroupedToolbarButtonLayout,
    OverlayGroupedToolbarEntry, OverlayGroupedToolbarLayout, OverlayToolGroup,
    OverlayToolbarGroupMenuLayout, grouped_toolbar_entries,
};
pub use painter::{PaintContext, PaintStats, ShapedTextMap, paint_scene};
pub use realtime::RealtimeStatus;
pub use smol_str::SmolStr;
pub use text::{
    DEFAULT_TEXT_CACHE_CAPACITY, MAX_TEXT_CACHE_CAPACITY, TextCache, TextCacheStats, TextKey,
};
pub use theme::{hsla, rgba};
pub use view::{
    AUTO_LOAD_OLDER_EDGE_BARS, ChartConfig, ChartCoordinate, FrameStats, KLineChartView,
    OVERLAY_TOOLBAR_BUTTON_WIDTH, OVERLAY_TOOLBAR_HEIGHT, OverlayClipboardError, OverlayHandleRect,
    OverlayToolbarAction, OverlayToolbarButtonLayout, OverlayToolbarLayout, PaneInsert,
    PasteOffset,
};
pub use workspace_store::{
    RestoreOptions, RestoreReport, RestoreStrategy, SkippedIndicator, WORKSPACE_FORMAT_VERSION,
    WORKSPACE_OVERLAY_FORMAT_VERSION, WorkspaceEnvelope, WorkspaceError, WorkspaceIndicator,
    WorkspaceOverlays, WorkspacePane, WorkspaceTimeZone, apply_workspace, capture_workspace,
    deserialize_workspace, serialize_workspace,
};
