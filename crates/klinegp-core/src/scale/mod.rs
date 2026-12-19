//! 视口、坐标换算、价格轴与自动价格范围。

mod autoscale;
mod price;
mod viewport;

pub use autoscale::{
    AutoScale, ScaleWarning, autoscale_outputs, autoscale_outputs_with_blocks, autoscale_price,
    autoscale_price_with_blocks,
};
pub(crate) use price::PriceMapper;
pub use price::{PriceScale, PriceScaleMode, ScaleError, price_to_y, y_to_price};
pub use viewport::{
    DEFAULT_BAR_WIDTH, DEFAULT_RIGHT_PADDING_RATIO, MAX_BAR_WIDTH, MAX_LEFT_BLANK_RATIO,
    MIN_BAR_WIDTH, VISIBLE_OVERSCAN_BARS, Viewport, auto_follow_right, clamp_viewport, index_to_x,
    is_auto_follow, visible_range, x_to_index, zoom_at,
};
