//! 场景描述：`Prim`、`Layer`、`ClipId`、`SceneBuilder`、LOD、蜡烛与 chrome builder。

mod builder;
mod candle;
mod chrome;
mod crosshair;
mod layer;
mod lod;
mod prim;

pub use builder::SceneBuilder;
pub use candle::{BuildStats, build_candles};
pub use chrome::{build_background, build_grid, build_price_axis, build_time_axis};
pub use crosshair::{
    AXIS_BUBBLE_CORNER_RADIUS, AXIS_BUBBLE_HEIGHT, CROSSHAIR_TEXT_WIDTH_FACTOR,
    TOOLTIP_CORNER_RADIUS, TOOLTIP_EDGE_MARGIN, TOOLTIP_FONT_SIZE, TOOLTIP_GAP,
    TOOLTIP_LINE_HEIGHT, TOOLTIP_PAD_X, TOOLTIP_PAD_Y, build_crosshair,
};
pub use layer::{ClipId, Layer};
pub use lod::{LodLevel, decide_lod};
pub use prim::{Dash, Prim, Scene, ScenePrim, TextAlign, TextBaseline};
