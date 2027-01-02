//! KLineGP 门面 crate。
//!
//! 负责重导出 `klinegp-core` 的纯计算 API 与 `klinegp-gpui` 的生产渲染适配层，并提供
//! 带格式版本号的 Overlay、Marker、剪贴板与工作区 JSON 持久化门面（`overlay_store`、
//! `marker_store`、`clipboard_store`、`workspace_store`）；宿主可只依赖本 crate 获得
//! 同一套 core/gpui 类型。

pub mod clipboard_store;
pub mod marker_store;
pub mod overlay_store;

pub use clipboard_store::{
    ClipboardEnvelopeError, deserialize_overlay_clipboard, serialize_overlay_clipboard,
};
pub use marker_store::{
    MARKER_FORMAT_VERSION, MarkerEnvelope, MarkerEnvelopeError, deserialize_markers,
    serialize_markers,
};
pub use overlay_store::{
    OVERLAY_FORMAT_VERSION, OverlayEnvelope, OverlayEnvelopeError, deserialize_overlays,
    serialize_overlays,
};

/// 纯计算内核（数据模型、坐标换算、场景构建、主题 token）。
pub use klinegp_core as core;
/// GPUI 0.3.0 适配层（`KLineChartView`、自定义 Element、painter 与文本缓存）。
pub use klinegp_gpui as gpui_adapter;

// core 的模块名与顶层类型直接提升到门面（`theme` 指 core 的主题 token）。
pub use klinegp_core::*;
pub use klinegp_gpui::workspace_store;
pub use klinegp_gpui::workspace_store::{
    RestoreOptions, RestoreReport, RestoreStrategy, SkippedIndicator, WORKSPACE_FORMAT_VERSION,
    WORKSPACE_OVERLAY_FORMAT_VERSION, WorkspaceEnvelope, WorkspaceError, WorkspaceIndicator,
    WorkspaceOverlays, WorkspacePane, WorkspaceTimeZone, apply_workspace, capture_workspace,
    deserialize_workspace, serialize_workspace,
};
// gpui 适配层的模块名与 core 的 `theme` 冲突，因此模块本身经 `gpui_adapter` 暴露；
// 这里只列出无歧义的常用类型与函数。
pub use klinegp_gpui::{
    AUTO_LOAD_OLDER_EDGE_BARS, ChartConfig, ChartCoordinate, ChartEvent, ChartEventListener,
    ChartLinkGroup, CustomHotkeyBinding, DEFAULT_TEXT_CACHE_CAPACITY, FrameStats, HotkeyAction,
    HotkeyBinding, HotkeyBindingError, HotkeyBindings, HotkeyKey, KLineChartElement,
    KLineChartPrepaint, KLineChartView, MAX_TEXT_CACHE_CAPACITY, OVERLAY_TOOLBAR_BUTTON_WIDTH,
    OVERLAY_TOOLBAR_HEIGHT, OverlayClipboardError, OverlayHandleRect, OverlayToolbarAction,
    OverlayToolbarButtonLayout, OverlayToolbarLayout, PaintContext, PaintStats, PaneInsert,
    PasteOffset, PointerButton, PointerModifiers, RealtimeStatus, ShapedTextMap, SmolStr,
    TextCache, TextCacheStats, TextKey, ViewportActionKind, WHEEL_ZOOM_SENSITIVITY, hsla,
    key_down_core, key_from_keystroke, local_position, modifiers_to_core, mouse_button_to_core,
    mouse_down_core, mouse_move_core, mouse_up_core, paint_scene, pointer_button,
    pointer_modifiers, rgba, scroll_core, scroll_dy_spec, scroll_pixel_delta, wheel_factor,
    wheel_zoom_factor,
};
