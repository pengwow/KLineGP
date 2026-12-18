//! 场景描述：`Prim`、`Layer`、`ClipId`、`SceneBuilder`、LOD、蜡烛与 chrome builder。

mod builder;
mod candle;
mod chrome;
mod layer;
mod lod;
mod prim;

pub use builder::SceneBuilder;
pub use candle::{BuildStats, build_candles};
pub use chrome::{build_background, build_grid, build_price_axis, build_time_axis};
pub use layer::{ClipId, Layer};
pub use lod::{LodLevel, decide_lod};
pub use prim::{Dash, Prim, Scene, ScenePrim, TextAlign, TextBaseline};
