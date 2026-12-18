//! KLineGP 纯计算内核。
//!
//! 本 crate 不依赖 GPUI；数据模型、坐标换算、场景生成与主题都在这里。
//! 所有几何量使用 scene-local 逻辑像素（f64，原点在 View 左上角、y 向下），
//! 时间统一为 UTC 毫秒，价格使用原始数值单位。

pub mod data;
pub mod geometry;

pub use data::{
    Bar, BarError, DropReason, Period, Series, SeriesError, SymbolId, Tick, TickError, TickOutcome,
};
pub use geometry::{Point, Rect};
