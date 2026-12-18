//! 场景描述：`Prim`、`Layer`、`ClipId`、`SceneBuilder`、LOD 与蜡烛 builder。

mod builder;
mod candle;
mod layer;
mod lod;
mod prim;

pub use builder::SceneBuilder;
pub use candle::{BuildStats, build_candles};
pub use layer::{ClipId, Layer};
pub use lod::{LodLevel, decide_lod};
pub use prim::{Dash, Prim, Scene, ScenePrim, TextAlign, TextBaseline};
