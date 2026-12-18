//! KLineGP 纯计算内核。
//!
//! 本 crate 不依赖 GPUI；数据模型、坐标换算、主图布局、轴刻度、场景生成与主题都在这里。
//! 所有几何量使用 scene-local 逻辑像素（f64，原点在 View 左上角、y 向下），
//! 时间统一为 UTC 毫秒，价格使用原始数值单位。

pub mod axis;
pub mod data;
pub mod geometry;
pub mod layout;
pub mod scale;
pub mod scene;
pub mod theme;

pub use axis::{
    AXIS_LABEL_FONT_SIZE, MIN_PRICE_LABEL_SPACING, MIN_TIME_LABEL_SPACING, PRICE_AXIS_LABEL_INSET,
    PriceTick, TIME_LABEL_EDGE_MARGIN, TimeTick, format_time_label, price_ticks, time_ticks,
};
pub use data::{
    Bar, BarError, DropReason, Period, Series, SeriesError, SymbolId, Tick, TickError, TickOutcome,
};
pub use geometry::{Point, Rect};
pub use layout::{DEFAULT_PRICE_AXIS_WIDTH, DEFAULT_TIME_AXIS_HEIGHT, MainChartLayout};
pub use scale::{
    AutoScale, DEFAULT_BAR_WIDTH, DEFAULT_RIGHT_PADDING_RATIO, MAX_BAR_WIDTH, MAX_LEFT_BLANK_RATIO,
    MIN_BAR_WIDTH, PriceScale, PriceScaleMode, ScaleError, ScaleWarning, VISIBLE_OVERSCAN_BARS,
    Viewport, auto_follow_right, autoscale_price, clamp_viewport, index_to_x, price_to_y,
    visible_range, x_to_index, y_to_price, zoom_at,
};
pub use scene::{
    BuildStats, ClipId, Dash, Layer, LodLevel, Prim, Scene, SceneBuilder, ScenePrim, TextAlign,
    TextBaseline, build_background, build_candles, build_grid, build_price_axis, build_time_axis,
    decide_lod,
};
pub use theme::{Color, Theme};
