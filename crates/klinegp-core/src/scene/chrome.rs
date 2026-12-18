//! P2 主图 chrome 场景构建器：背景、网格、价格轴与时间轴（scene-local 逻辑 px）。

use super::builder::SceneBuilder;
use super::layer::Layer;
use super::prim::{Prim, TextAlign, TextBaseline};
use crate::axis::{AXIS_LABEL_FONT_SIZE, PRICE_AXIS_LABEL_INSET, PriceTick, TimeTick};
use crate::geometry::Point;
use crate::layout::MainChartLayout;
use crate::theme::Theme;

/// 追加背景：`Layer::Background` 的一个 Quad 填满 `layout.outer`，颜色 `theme.bg`。
///
/// 不可用布局不追加任何图元。返回实际 push 的图元数（0 或 1）。
pub fn build_background(
    builder: &mut SceneBuilder,
    layout: &MainChartLayout,
    theme: &Theme,
) -> usize {
    if !layout.is_usable() {
        return 0;
    }
    builder.push(
        Layer::Background,
        None,
        Prim::Quad {
            rect: layout.outer,
            color: theme.bg,
            corner_radius: 0.0,
        },
    );
    1
}

/// 追加网格：`Layer::Grid`，每个价格 tick 一条横线、每个时间 tick 一条竖线。
///
/// 线宽 1 逻辑 px，颜色 `theme.grid`，clip 统一为 `builder.clip(layout.plot)`
/// （与蜡烛共用同一 ClipId）。返回实际 push 的图元数（价格刻度数 + 时间刻度数）。
/// 不可用布局不追加图元也不登记 clip。
pub fn build_grid(
    builder: &mut SceneBuilder,
    layout: &MainChartLayout,
    price_ticks: &[PriceTick],
    time_ticks: &[TimeTick],
    theme: &Theme,
) -> usize {
    if !layout.is_usable() {
        return 0;
    }
    let plot = layout.plot;
    let clip = builder.clip(plot);
    let mut count = 0usize;
    for tick in price_ticks {
        builder.push(
            Layer::Grid,
            Some(clip),
            Prim::Line {
                from: Point {
                    x: plot.left(),
                    y: tick.y,
                },
                to: Point {
                    x: plot.right(),
                    y: tick.y,
                },
                width: 1.0,
                color: theme.grid,
                dash: None,
            },
        );
        count += 1;
    }
    for tick in time_ticks {
        builder.push(
            Layer::Grid,
            Some(clip),
            Prim::Line {
                from: Point {
                    x: tick.x,
                    y: plot.top(),
                },
                to: Point {
                    x: tick.x,
                    y: plot.bottom(),
                },
                width: 1.0,
                color: theme.grid,
                dash: None,
            },
        );
        count += 1;
    }
    count
}

/// 追加右侧价格轴：`Layer::Axis` 的 `x=plot.right` 竖直分隔线与每个价格 tick 的文本。
///
/// 分隔线使用 `theme.axis_line`、线宽 1、从 `plot.top` 到 `plot.bottom`；文本位置
/// `(plot.right()+PRICE_AXIS_LABEL_INSET, tick.y)`、`TextAlign::Left`、
/// `TextBaseline::Middle`、字号 `AXIS_LABEL_FONT_SIZE`、颜色 `theme.axis_text`。
/// 轴图元不设 clip。返回实际 push 数（分隔线 + 刻度文本数）。不可用布局返回 0。
pub fn build_price_axis(
    builder: &mut SceneBuilder,
    layout: &MainChartLayout,
    ticks: &[PriceTick],
    theme: &Theme,
) -> usize {
    if !layout.is_usable() {
        return 0;
    }
    let plot = layout.plot;
    builder.push(
        Layer::Axis,
        None,
        Prim::Line {
            from: Point {
                x: plot.right(),
                y: plot.top(),
            },
            to: Point {
                x: plot.right(),
                y: plot.bottom(),
            },
            width: 1.0,
            color: theme.axis_line,
            dash: None,
        },
    );
    let mut count = 1usize;
    for tick in ticks {
        builder.push(
            Layer::Axis,
            None,
            Prim::Text {
                pos: Point {
                    x: plot.right() + PRICE_AXIS_LABEL_INSET,
                    y: tick.y,
                },
                text: tick.label.clone().into(),
                size: AXIS_LABEL_FONT_SIZE,
                color: theme.axis_text,
                align: TextAlign::Left,
                baseline: TextBaseline::Middle,
            },
        );
        count += 1;
    }
    count
}

/// 追加底部时间轴：`Layer::Axis` 的 `y=plot.bottom` 水平分隔线与每个时间 tick 的文本。
///
/// 分隔线使用 `theme.axis_line`、线宽 1、从 `plot.left` 到 `plot.right`；文本位置
/// `(tick.x, plot.bottom()+layout.time_axis.height/2)`、`TextAlign::Center`、
/// `TextBaseline::Middle`、字号 `AXIS_LABEL_FONT_SIZE`、颜色 `theme.axis_text`。
/// 轴图元不设 clip。返回实际 push 数（分隔线 + 刻度文本数）。不可用布局返回 0。
pub fn build_time_axis(
    builder: &mut SceneBuilder,
    layout: &MainChartLayout,
    ticks: &[TimeTick],
    theme: &Theme,
) -> usize {
    if !layout.is_usable() {
        return 0;
    }
    let plot = layout.plot;
    builder.push(
        Layer::Axis,
        None,
        Prim::Line {
            from: Point {
                x: plot.left(),
                y: plot.bottom(),
            },
            to: Point {
                x: plot.right(),
                y: plot.bottom(),
            },
            width: 1.0,
            color: theme.axis_line,
            dash: None,
        },
    );
    let mut count = 1usize;
    let text_y = plot.bottom() + layout.time_axis.height / 2.0;
    for tick in ticks {
        builder.push(
            Layer::Axis,
            None,
            Prim::Text {
                pos: Point {
                    x: tick.x,
                    y: text_y,
                },
                text: tick.label.clone().into(),
                size: AXIS_LABEL_FONT_SIZE,
                color: theme.axis_text,
                align: TextAlign::Center,
                baseline: TextBaseline::Middle,
            },
        );
        count += 1;
    }
    count
}
