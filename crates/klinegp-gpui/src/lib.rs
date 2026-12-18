//! KLineGP 的 GPUI 0.3.0 生产适配层（P2 主图）。
//!
//! 本 crate 提供 `KLineChartView`（GPUI `Render` Entity）与 `KLineChartElement`（自定义
//! `Element`）；不创建窗口/Root，不依赖 `canvas()`。坐标统一为 scene-local 逻辑 px
//! （f64），时间单位 UTC 毫秒，价格单位沿用原始数值单位；滚轮 `dy_spec` 为逻辑 px。
//!
//! 典型用法：在宿主 `Render` 中把 `cx.new(|cx| KLineChartView::new(series, config,
//! theme, cx))` 得到的 `Entity<KLineChartView>` 作为 `.child(view)` 挂入布局。

pub mod element;
pub mod event;
pub mod painter;
pub mod text;
pub mod theme;
pub mod view;

pub use element::{KLineChartElement, KLineChartPrepaint};
pub use event::{
    PointerButton, PointerModifiers, WHEEL_ZOOM_SENSITIVITY, local_position, pointer_button,
    pointer_modifiers, scroll_dy_spec, scroll_pixel_delta, wheel_factor, wheel_zoom_factor,
};
pub use painter::{PaintContext, PaintStats, ShapedTextMap, paint_scene};
pub use text::{
    DEFAULT_TEXT_CACHE_CAPACITY, MAX_TEXT_CACHE_CAPACITY, TextCache, TextCacheStats, TextKey,
};
pub use theme::{hsla, rgba};
pub use view::{ChartConfig, FrameStats, KLineChartView};
