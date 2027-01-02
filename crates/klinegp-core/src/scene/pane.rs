//! P4 多 pane chrome 与多 pane 十字光标场景构建器（scene-local 逻辑 px）。
//!
//! 与 P2/P3 的单主图 builder 并列：背景、网格、坐标轴与十字光标都从 `SolvedLayout`
//! 读取几何；时间轴只在最底 pane 下方画一次，每个 pane 各自拥有价格轴与水平网格。

use super::builder::SceneBuilder;
use super::crosshair::{
    AXIS_BUBBLE_CORNER_RADIUS, AXIS_BUBBLE_HEIGHT, AXIS_BUBBLE_PAD_X, TOOLTIP_CORNER_RADIUS,
    TOOLTIP_EDGE_MARGIN, TOOLTIP_FONT_SIZE, TOOLTIP_GAP, TOOLTIP_LINE_HEIGHT, TOOLTIP_LINES,
    TOOLTIP_PAD_X, TOOLTIP_PAD_Y, clamp_bounds, estimate_text_width, format_change,
    viewport_is_valid,
};
use super::layer::Layer;
use super::prim::{Dash, Prim, TextAlign, TextBaseline};
use crate::axis::{AXIS_LABEL_FONT_SIZE, PRICE_AXIS_LABEL_INSET, PriceTick, TimeTick};
use crate::data::Series;
use crate::format::{
    DisplayOptions, format_price_with_options, format_time_label_in_zone,
    format_volume_with_options,
};
use crate::geometry::{Point, Rect};
use crate::input::CrosshairState;
use crate::layout::{PaneYAxisLayout, SolvedLayout, YAxisSide};
use crate::scale::{PriceScale, Viewport, index_to_x, price_to_y, y_to_price};
use crate::theme::Theme;
use crate::timezone::ChartTimeZone;
use crate::tooltip_formatter::{TooltipContext, TooltipFormatter};

/// 布局是否可绘制 chrome：`available` 有效且至少有一个 pane。
fn chrome_is_usable(solved: &SolvedLayout) -> bool {
    solved.available.is_valid() && !solved.panes.is_empty()
}

/// 价格轴刻度与价格气泡的样式参数（逻辑 px）。
///
/// [`Self::standard`] 逐项等于历史公开常量，保持既有绘制契约；
/// [`Self::compact`] 供窄视口使用：11px 刻度/气泡文本、6px 轴标签内缩、
/// 每侧 4px 气泡内边距、18px 气泡高度。气泡宽度仍至少占满当前价格轴宽度，
/// 轴宽由布局（[`crate::layout::ChartLayout::y_axis_width`]）决定。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PriceAxisStyle {
    /// 价格轴刻度文本字号。
    pub label_font_size: f64,
    /// 外置轴刻度文本距轴带边缘的内缩（内置轴沿用同一值）。
    pub label_inset: f64,
    /// 最新价标签与十字光标价格气泡的文本字号。
    pub bubble_font_size: f64,
    /// 价格气泡文本距气泡左右边缘的内边距（每侧）。
    pub bubble_pad_x: f64,
    /// 价格气泡高度。
    pub bubble_height: f64,
}

impl PriceAxisStyle {
    /// 既有标准样式：12px 刻度/气泡文本、8px 内缩与内边距、20px 气泡高度。
    pub const fn standard() -> Self {
        Self {
            label_font_size: AXIS_LABEL_FONT_SIZE,
            label_inset: PRICE_AXIS_LABEL_INSET,
            bubble_font_size: TOOLTIP_FONT_SIZE,
            bubble_pad_x: AXIS_BUBBLE_PAD_X,
            bubble_height: AXIS_BUBBLE_HEIGHT,
        }
    }

    /// 紧凑样式：11px 刻度/气泡文本、6px 轴标签内缩、每侧 4px 气泡内边距、
    /// 18px 气泡高度。配合 56px 宽的紧凑价格轴，可容纳 6 字符价格
    /// （如 `184.23`）的最新价与十字光标气泡，并让 7 字符轴刻度仍能放入轴带。
    pub const fn compact() -> Self {
        Self {
            label_font_size: 11.0,
            label_inset: 6.0,
            bubble_font_size: 11.0,
            bubble_pad_x: 4.0,
            bubble_height: 18.0,
        }
    }
}

impl Default for PriceAxisStyle {
    fn default() -> Self {
        Self::standard()
    }
}

/// 追加多 pane 背景：`Layer::Background` 的一个 Quad 填满 `solved.available`。
///
/// `solved.panes` 非空且 `available` 有效时返回 1（颜色 `theme.bg`、无 clip），否则 0。
pub fn build_pane_background(
    builder: &mut SceneBuilder,
    solved: &SolvedLayout,
    theme: &Theme,
) -> usize {
    if !chrome_is_usable(solved) {
        return 0;
    }
    builder.push(
        Layer::Background,
        None,
        Prim::Quad {
            rect: solved.available,
            color: theme.bg,
            corner_radius: 0.0,
        },
    );
    1
}

/// 追加多 pane 网格：每个 pane 各自的水平价格网格与时间竖网格。
///
/// `price_ticks[i]` 对齐 `solved.panes[i]`（缺的当空，多余的忽略）。每个 pane 先登记
/// 自己的 `builder.clip(pane.plot)`；每个价格 tick 在 `pane.plot` 内画一条水平线
/// （`theme.grid`、1px），每个时间 tick 在该 pane 内画一条竖线（`theme.grid`、1px）。
/// 返回 push 数（`Σ price_ticks[i].len() + time_ticks.len() * pane 数`）；不可用/无
/// pane 返回 0 且不登记 clip。
pub fn build_pane_grid(
    builder: &mut SceneBuilder,
    solved: &SolvedLayout,
    price_ticks: &[Vec<PriceTick>],
    time_ticks: &[TimeTick],
    theme: &Theme,
) -> usize {
    if !chrome_is_usable(solved) {
        return 0;
    }
    let mut count = 0usize;
    for (index, pane) in solved.panes.iter().enumerate() {
        let plot = pane.plot;
        let clip = builder.clip(plot);
        if let Some(ticks) = price_ticks.get(index) {
            for tick in ticks {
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
    }
    count
}

/// 追加多 pane 坐标轴：每 pane 价格轴（支持左轴）、pane 间分隔线与共享时间轴。
///
/// 对每个 pane：在 `x=plot.right` 画一条 `theme.axis_line` 竖线，并为每个价格 tick
/// 在 `(plot.right()+8, tick.y)` 画 `TextAlign::Left` / `TextBaseline::Middle` / 12px /
/// `theme.axis_text` 文本；当 `left_axis.width > 0` 时另在 `x=plot.left` 画竖线并在
/// `(plot.left()-8, tick.y)` 画 `TextAlign::Right` 的同样文本。相邻 pane 间在两者
/// `outer` 边界的中线（gap 中线）画一条从 `available.left` 到 `available.right` 的
/// 水平分隔线。最底部 `solved.x_axis` 宽高均 > 0 时，在 `x_axis.top` 画一条水平线，
/// 并为每个时间 tick 在 `(tick.x, x_axis.top + x_axis.height/2)` 画一次
/// `TextAlign::Center` / `TextBaseline::Middle` 文本。
///
/// 轴图元不设 clip；返回 push 总数；不可用/无 pane 返回 0。
pub fn build_pane_axes(
    builder: &mut SceneBuilder,
    solved: &SolvedLayout,
    price_ticks: &[Vec<PriceTick>],
    time_ticks: &[TimeTick],
    theme: &Theme,
) -> usize {
    if !chrome_is_usable(solved) {
        return 0;
    }
    let mut count = 0usize;
    for (index, pane) in solved.panes.iter().enumerate() {
        let plot = pane.plot;
        let ticks: &[PriceTick] = price_ticks.get(index).map(Vec::as_slice).unwrap_or(&[]);
        // 右侧价格轴分隔线（每个 pane 一条）与右对齐在轴内的价格文本。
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
        count += 1;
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
        // 左侧价格轴仅在存在左轴（宽度 > 0）时绘制。
        if pane.left_axis.width > 0.0 {
            builder.push(
                Layer::Axis,
                None,
                Prim::Line {
                    from: Point {
                        x: plot.left(),
                        y: plot.top(),
                    },
                    to: Point {
                        x: plot.left(),
                        y: plot.bottom(),
                    },
                    width: 1.0,
                    color: theme.axis_line,
                    dash: None,
                },
            );
            count += 1;
            for tick in ticks {
                builder.push(
                    Layer::Axis,
                    None,
                    Prim::Text {
                        pos: Point {
                            x: plot.left() - PRICE_AXIS_LABEL_INSET,
                            y: tick.y,
                        },
                        text: tick.label.clone().into(),
                        size: AXIS_LABEL_FONT_SIZE,
                        color: theme.axis_text,
                        align: TextAlign::Right,
                        baseline: TextBaseline::Middle,
                    },
                );
                count += 1;
            }
        }
    }

    // 相邻 pane 之间的水平分隔线：位于两 pane outer 边界的中线（gap 中线）。
    for index in 0..solved.panes.len() - 1 {
        let boundary =
            (solved.panes[index].outer.bottom() + solved.panes[index + 1].outer.top()) / 2.0;
        builder.push(
            Layer::Axis,
            None,
            Prim::Line {
                from: Point {
                    x: solved.available.left(),
                    y: boundary,
                },
                to: Point {
                    x: solved.available.right(),
                    y: boundary,
                },
                width: 1.0,
                color: theme.axis_line,
                dash: None,
            },
        );
        count += 1;
    }

    // 最底部共享时间轴：只画一次。
    let x_axis = solved.x_axis;
    if x_axis.width > 0.0
        && x_axis.height > 0.0
        && x_axis.width.is_finite()
        && x_axis.height.is_finite()
    {
        builder.push(
            Layer::Axis,
            None,
            Prim::Line {
                from: Point {
                    x: x_axis.left(),
                    y: x_axis.top(),
                },
                to: Point {
                    x: x_axis.right(),
                    y: x_axis.top(),
                },
                width: 1.0,
                color: theme.axis_line,
                dash: None,
            },
        );
        count += 1;
        let text_y = x_axis.top() + x_axis.height / 2.0;
        for tick in time_ticks {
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
    }
    count
}

/// 按每个 pane 的已求解轴布局追加多条独立 Y 轴刻度（P23）。
///
/// `pane_axes` 与 `solved.panes` 按 pane id 对齐；`pane_axis_ticks[i][j]` 是 pane `i`
/// 第 `j` 个已求解轴的刻度（顺序同 `PaneYAxisLayout.axes`，即配置 `y_axes` 顺序）。
/// 每个非空轴绘制一条竖向轴线和其刻度文本：
/// - 外置右轴：线在轴带左边界，文本在轴带内左对齐；
/// - 外置左轴：线在轴带右边界，文本在轴带内右对齐；
/// - 内置右轴：线在轴带左边界，文本靠 plot 右边缘右对齐；
/// - 内置左轴：线在轴带右边界，文本靠 plot 左边缘左对齐。
///
/// 零宽/无效轴跳过。`pane_axes` 中对应项缺失或 `axes` 为空时，回退旧行为：
/// 取该 pane 的第一组刻度，在 `plot.right()` 画一条竖线并以左对齐标签绘制。
/// 分隔线与底部共享时间轴逻辑同 [`build_pane_axes`]。返回本次 push 的图元数。
pub fn build_pane_axes_with_y_axis_ticks(
    builder: &mut SceneBuilder,
    solved: &SolvedLayout,
    pane_axes: &[PaneYAxisLayout],
    pane_axis_ticks: &[Vec<Vec<PriceTick>>],
    time_ticks: &[TimeTick],
    theme: &Theme,
) -> usize {
    build_pane_axes_with_y_axis_ticks_with_style(
        builder,
        solved,
        pane_axes,
        pane_axis_ticks,
        time_ticks,
        theme,
        &PriceAxisStyle::standard(),
    )
}

/// 与 [`build_pane_axes_with_y_axis_ticks`] 相同，但价格刻度文本字号与内缩取
/// `style`；底部共享时间轴刻度仍使用 [`AXIS_LABEL_FONT_SIZE`] 与标准内缩。
/// `style = PriceAxisStyle::standard()` 时与旧函数逐图元等价。
pub fn build_pane_axes_with_y_axis_ticks_with_style(
    builder: &mut SceneBuilder,
    solved: &SolvedLayout,
    pane_axes: &[PaneYAxisLayout],
    pane_axis_ticks: &[Vec<Vec<PriceTick>>],
    time_ticks: &[TimeTick],
    theme: &Theme,
    style: &PriceAxisStyle,
) -> usize {
    if !chrome_is_usable(solved) {
        return 0;
    }
    let mut count = 0usize;
    for (index, pane) in solved.panes.iter().enumerate() {
        let plot = pane.plot;
        let ticks_by_axis = pane_axis_ticks.get(index).map(Vec::as_slice).unwrap_or(&[]);
        let solved_axes = pane_axes
            .iter()
            .find(|layout| layout.pane_id == pane.pane_id)
            .map(|layout| layout.axes.as_slice())
            .unwrap_or(&[]);
        if solved_axes.is_empty() {
            let ticks = ticks_by_axis.first().map(Vec::as_slice).unwrap_or(&[]);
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
            count += 1;
            for tick in ticks {
                builder.push(
                    Layer::Axis,
                    None,
                    Prim::Text {
                        pos: Point {
                            x: plot.right() + style.label_inset,
                            y: tick.y,
                        },
                        text: tick.label.clone().into(),
                        size: style.label_font_size,
                        color: theme.axis_text,
                        align: TextAlign::Left,
                        baseline: TextBaseline::Middle,
                    },
                );
                count += 1;
            }
            continue;
        }
        for (axis_index, axis) in solved_axes.iter().enumerate() {
            let rect = axis.rect;
            if !(rect.width > 0.0
                && rect.height > 0.0
                && rect.width.is_finite()
                && rect.height.is_finite())
            {
                continue;
            }
            let line_x = match axis.side {
                YAxisSide::Right => rect.x,
                YAxisSide::Left => rect.right(),
            };
            builder.push(
                Layer::Axis,
                None,
                Prim::Line {
                    from: Point {
                        x: line_x,
                        y: plot.top(),
                    },
                    to: Point {
                        x: line_x,
                        y: plot.bottom(),
                    },
                    width: 1.0,
                    color: theme.axis_line,
                    dash: None,
                },
            );
            count += 1;
            let (text_x, align) = match (axis.side, axis.inside) {
                (YAxisSide::Right, false) => (rect.x + style.label_inset, TextAlign::Left),
                (YAxisSide::Left, false) => (rect.right() - style.label_inset, TextAlign::Right),
                (YAxisSide::Right, true) => (rect.right() - style.label_inset, TextAlign::Right),
                (YAxisSide::Left, true) => (rect.x + style.label_inset, TextAlign::Left),
            };
            let ticks = ticks_by_axis
                .get(axis_index)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            for tick in ticks {
                builder.push(
                    Layer::Axis,
                    None,
                    Prim::Text {
                        pos: Point {
                            x: text_x,
                            y: tick.y,
                        },
                        text: tick.label.clone().into(),
                        size: style.label_font_size,
                        color: theme.axis_text,
                        align,
                        baseline: TextBaseline::Middle,
                    },
                );
                count += 1;
            }
        }
    }

    // 相邻 pane 之间的水平分隔线：位于两 pane outer 边界的中线（gap 中线）。
    for index in 0..solved.panes.len().saturating_sub(1) {
        let boundary =
            (solved.panes[index].outer.bottom() + solved.panes[index + 1].outer.top()) / 2.0;
        builder.push(
            Layer::Axis,
            None,
            Prim::Line {
                from: Point {
                    x: solved.available.left(),
                    y: boundary,
                },
                to: Point {
                    x: solved.available.right(),
                    y: boundary,
                },
                width: 1.0,
                color: theme.axis_line,
                dash: None,
            },
        );
        count += 1;
    }

    // 最底部共享时间轴：只画一次。
    let x_axis = solved.x_axis;
    if x_axis.width > 0.0
        && x_axis.height > 0.0
        && x_axis.width.is_finite()
        && x_axis.height.is_finite()
    {
        builder.push(
            Layer::Axis,
            None,
            Prim::Line {
                from: Point {
                    x: x_axis.left(),
                    y: x_axis.top(),
                },
                to: Point {
                    x: x_axis.right(),
                    y: x_axis.top(),
                },
                width: 1.0,
                color: theme.axis_line,
                dash: None,
            },
        );
        count += 1;
        let text_y = x_axis.top() + x_axis.height / 2.0;
        for tick in time_ticks {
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
    }
    count
}

/// 最新价标签气泡的几何与文本：`(气泡矩形, 标签文本)`。
///
/// 气泡右缘与 `price_axis` 右缘对齐；宽度取 `price_axis.width.max(needed)`，其中
/// `needed` 按**保留尾零**的预留文本（与 `display` 同精度/千分位，仅忽略
/// `trim_trailing_zeros`）估算宽度加 `2 × AXIS_BUBBLE_PAD_X`。因此：
/// - 价格轴过窄时气泡向左伸入 plot 一侧，而不是丢弃标签；
/// - 同一数值区间内标签文本长度因折叠尾零变化（如 `14.2` / `14.25`）时，预留宽度
///   不变，气泡宽度与左缘保持稳定，不会随 tick 抖动。
///
/// 气泡垂直中心由 `price` 映射到 y 后夹在 `[price_axis.top + half, price_axis.bottom - half]`。
/// `price` 非有限、`plot` 无效、y 落在 plot 外，或 `price_axis` 零宽/无效/高度小于
/// `AXIS_BUBBLE_HEIGHT` 时返回 `None`。
pub fn last_price_tag_geometry(
    plot: Rect,
    price_axis: Rect,
    price: f64,
    price_scale: &PriceScale,
    display: &DisplayOptions,
) -> Option<(Rect, String)> {
    last_price_tag_geometry_with_style(
        plot,
        price_axis,
        price,
        price_scale,
        display,
        &PriceAxisStyle::standard(),
    )
}

/// 与 [`last_price_tag_geometry`] 相同，但气泡字号、内边距、高度与所需宽度按
/// `style` 计算；右缘仍贴住 `price_axis` 右缘，宽度取 `price_axis.width.max(needed)`。
/// 价格轴高度小于 `style.bubble_height` 时返回 `None`。
pub fn last_price_tag_geometry_with_style(
    plot: Rect,
    price_axis: Rect,
    price: f64,
    price_scale: &PriceScale,
    display: &DisplayOptions,
    style: &PriceAxisStyle,
) -> Option<(Rect, String)> {
    if !price.is_finite() || !plot.is_valid() {
        return None;
    }
    let y = price_to_y(price_scale, price, plot);
    if !y.is_finite() || y < plot.top() || y > plot.bottom() {
        return None;
    }
    if !price_axis.is_valid()
        || !price_axis.width.is_finite()
        || !price_axis.height.is_finite()
        || price_axis.width <= 0.0
        || price_axis.height < style.bubble_height
    {
        return None;
    }
    let label = format_price_with_options(price, display);
    let reserve = DisplayOptions {
        trim_trailing_zeros: false,
        ..*display
    };
    let reserve_label = format_price_with_options(price, &reserve);
    let needed =
        estimate_text_width(&reserve_label, style.bubble_font_size) + 2.0 * style.bubble_pad_x;
    if !needed.is_finite() {
        return None;
    }
    // 气泡至少占满整条价格轴；放不下时保持右缘贴轴、向左伸入 plot。
    let width = price_axis.width.max(needed);
    let half = style.bubble_height / 2.0;
    let center_y = clamp_bounds(y, price_axis.top() + half, price_axis.bottom() - half);
    if !center_y.is_finite() {
        return None;
    }
    Some((
        Rect::new(
            price_axis.right() - width,
            center_y - half,
            width,
            style.bubble_height,
        ),
        label,
    ))
}

/// 价格刻度文本是否在垂直方向与标签气泡相交（相交时调用方应跳过该刻度文本）。
///
/// 刻度文本以 `tick_y` 为垂直中心，半高按 `0.75 × AXIS_LABEL_FONT_SIZE` 估算；与
/// `bubble` 的上下边有任何交叠即返回 `true`。水平方向气泡右缘贴住价格轴右缘且宽度
/// 不小于轴宽，总是覆盖整条价格轴带，因此只需按本判定过滤刻度文本（网格线及其它
/// 图元不受影响）。`tick_y` 非有限或 `bubble` 无效时返回 `false`。
pub fn price_tick_text_overlaps_bubble(tick_y: f64, bubble: Rect) -> bool {
    price_tick_text_overlaps_bubble_with_font_size(tick_y, bubble, AXIS_LABEL_FONT_SIZE)
}

/// 与 [`price_tick_text_overlaps_bubble`] 相同，但刻度文本半高按
/// `0.75 × label_font_size` 估算；紧凑价格轴刻度使用 11px 字号时调用此函数。
pub fn price_tick_text_overlaps_bubble_with_font_size(
    tick_y: f64,
    bubble: Rect,
    label_font_size: f64,
) -> bool {
    if !tick_y.is_finite() || !bubble.is_valid() {
        return false;
    }
    let half_text = label_font_size * 0.75;
    tick_y + half_text > bubble.top() && tick_y - half_text < bubble.bottom()
}

/// 追加最新价虚线：主图 plot 内的水平虚线，以及右侧价格轴内的彩色价格标签。
///
/// 颜色取 `theme.series_palette[0]`，线宽 1、虚线节拍 6/4 逻辑 px；标签文字取
/// `display.format_price(price)`，背景与线同色、文字用 `theme.bg` 保证深浅主题对比。
/// 标签气泡几何见 [`last_price_tag_geometry`]：右缘贴住价格轴右缘，宽度取
/// `max(价格轴宽, 预留文本宽 + 2×内边距)`，轴过窄时向左伸入 plot 一侧而不是隐藏，
/// 同一数值区间内气泡宽度不随折叠尾零变化（不闪烁）。
/// 当 `price` 非有限、`plot` 无效或 `price` 的 y 落在 plot 外时返回 0，且不登记 clip；
/// 线绘制成功计 1；价格轴可用（宽度 > 0 且高度 ≥ `AXIS_BUBBLE_HEIGHT`）时追加
/// Quad + Text 并各计 1（返回 3），仅当价格轴无效/零宽/过矮时只画线返回 1。
/// 此 builder 不读写图表状态，也不产生可交互 Overlay；Tick 更新后由调用方以最新 price 重绘。
pub fn build_last_price_line(
    builder: &mut SceneBuilder,
    plot: Rect,
    price_axis: Rect,
    price: f64,
    price_scale: &PriceScale,
    theme: &Theme,
    display: &DisplayOptions,
) -> usize {
    build_last_price_line_with_style(
        builder,
        plot,
        price_axis,
        price,
        price_scale,
        theme,
        display,
        &PriceAxisStyle::standard(),
    )
}

/// 与 [`build_last_price_line`] 相同，但标签气泡的几何、文本字号与最低轴高按
/// `style` 计算；虚线本身不变。返回的图元计数与旧函数一致。
#[expect(clippy::too_many_arguments)]
pub fn build_last_price_line_with_style(
    builder: &mut SceneBuilder,
    plot: Rect,
    price_axis: Rect,
    price: f64,
    price_scale: &PriceScale,
    theme: &Theme,
    display: &DisplayOptions,
    style: &PriceAxisStyle,
) -> usize {
    if !price.is_finite() || !plot.is_valid() {
        return 0;
    }
    let y = price_to_y(price_scale, price, plot);
    if !y.is_finite() || y < plot.top() || y > plot.bottom() {
        return 0;
    }
    let color = theme.series_palette[0];
    let clip = builder.clip(plot);
    builder.push(
        Layer::Overlay,
        Some(clip),
        Prim::Line {
            from: Point { x: plot.left(), y },
            to: Point { x: plot.right(), y },
            width: 1.0,
            color,
            dash: Some(Dash { on: 6.0, off: 4.0 }),
        },
    );
    let mut count = 1_usize;
    let Some((bubble, label)) =
        last_price_tag_geometry_with_style(plot, price_axis, price, price_scale, display, style)
    else {
        return count;
    };
    let center_y = bubble.y + bubble.height / 2.0;
    builder.push(
        Layer::Overlay,
        None,
        Prim::Quad {
            rect: bubble,
            color,
            corner_radius: AXIS_BUBBLE_CORNER_RADIUS,
        },
    );
    builder.push(
        Layer::Overlay,
        None,
        Prim::Text {
            pos: Point {
                x: bubble.x + bubble.width / 2.0,
                y: center_y,
            },
            text: label.into(),
            size: style.bubble_font_size,
            color: theme.bg,
            align: TextAlign::Center,
            baseline: TextBaseline::Middle,
        },
    );
    count += 2;
    count
}

/// 追加多 pane 十字光标、轴气泡与 OHLC tooltip，返回本次 push 的图元数。
///
/// 前置条件与 P3 相同（series 非空、index 合法、viewport 合法、y 有限、solved 有
/// panes、`price_scales` 与 `solved.panes` 等长）；任一不满足或 `crosshair == None`
/// 或 `crosshair.y` 不落在任何 pane.plot 的纵向范围内时返回 0 且不登记 clip。
///
/// 命中 pane 由 `crosshair.y` 找包含它的 `pane.plot`（`top <= y <= bottom`，多个取
/// 最靠上）。随后：
/// - 竖直虚线：在每个 pane.plot 内从 top 到 bottom（clip=各自 pane.plot）；
/// - 水平虚线：只在命中 pane（clip=命中 pane.plot）；
/// - 价格气泡：命中 pane 的 `price_axis` 与 `price_scales[i]`，值由
///   `y_to_price(scale, y, hit_plot)` 得到，样式/宽度检测/夹取同 P3；
/// - 时间气泡：使用 `solved.x_axis`，x 夹在 `[first_plot.left,
///   first_plot.right - bubble_width]`，垂直在 `x_axis` 居中；放不下则跳过；
/// - OHLC tooltip（7 行，同 P3 格式）：相对命中 pane 的 plot，只有整体能放进该 plot
///   的 `TOOLTIP_EDGE_MARGIN` 内缩矩形时才画（贴边翻转/clamp 同 P3）；副图太矮则跳过。
///
/// 颜色只使用 `Theme` 的 crosshair / tooltip_bg / tooltip_text token。
pub fn build_pane_crosshair(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    solved: &SolvedLayout,
    price_scales: &[PriceScale],
    theme: &Theme,
    crosshair: Option<CrosshairState>,
) -> usize {
    build_pane_crosshair_with_options(
        builder,
        series,
        viewport,
        solved,
        price_scales,
        theme,
        crosshair,
        &DisplayOptions::legacy(),
    )
}

/// 按展示选项追加多 pane 十字光标、轴气泡与 OHLC tooltip，返回本次 push 的图元数。
///
/// 几何/前置条件/翻转/裁剪与旧 [`build_pane_crosshair`] 相同；文本格式：价格气泡与
/// O/H/L/C 使用 [`format_price_with_options`]，Chg 用 options 的精度/trim，`Vol`
/// 使用 [`format_volume_with_options`]，tooltip 时间含可选时区后缀，时间轴气泡
/// 使用 [`format_time_label_in_zone`]；宽度估算基于新文本。未提供格式化器时 tooltip
/// 固定 7 行。该简化包装器固定按 UTC 格式化；自定义时区请使用
/// [`build_pane_crosshair_with_options_and_tooltip_formatter_and_style`]。
#[expect(clippy::too_many_arguments)]
pub fn build_pane_crosshair_with_options(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    solved: &SolvedLayout,
    price_scales: &[PriceScale],
    theme: &Theme,
    crosshair: Option<CrosshairState>,
    options: &DisplayOptions,
) -> usize {
    build_pane_crosshair_inner(
        builder,
        series,
        viewport,
        solved,
        price_scales,
        theme,
        crosshair,
        options,
        &ChartTimeZone::default(),
        &TooltipFormatter::default(),
        &PriceAxisStyle::standard(),
    )
}

/// 按展示选项与自定义 tooltip 格式化器追加多 pane 十字光标、轴气泡与 OHLC tooltip。
///
/// 几何/前置条件/气泡文本/裁剪与 [`build_pane_crosshair_with_options`] 相同；仅命中
/// pane 的 OHLC tooltip 行内容与行数由 `tooltip_formatter` 决定：未设置回调为内置七行，
/// 空内容隐藏 tooltip，自定义行按实际行数计算宽高/绘制位置，放不下则跳过。返回本次
/// push 的图元数。该简化包装器固定按 UTC 格式化；自定义时区请使用
/// [`build_pane_crosshair_with_options_and_tooltip_formatter_and_style`]。
#[expect(clippy::too_many_arguments)]
pub fn build_pane_crosshair_with_options_and_tooltip_formatter(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    solved: &SolvedLayout,
    price_scales: &[PriceScale],
    theme: &Theme,
    crosshair: Option<CrosshairState>,
    options: &DisplayOptions,
    tooltip_formatter: &TooltipFormatter,
) -> usize {
    build_pane_crosshair_with_options_and_tooltip_formatter_and_style(
        builder,
        series,
        viewport,
        solved,
        price_scales,
        theme,
        crosshair,
        options,
        &ChartTimeZone::default(),
        tooltip_formatter,
        &PriceAxisStyle::standard(),
    )
}

/// 与 [`build_pane_crosshair_with_options_and_tooltip_formatter`] 相同，但命中 pane
/// 的价格轴气泡字号、内边距、高度与可容纳宽度按 `style` 计算；时间轴气泡与 OHLC
/// tooltip 仍使用标准 [`TOOLTIP_FONT_SIZE`] / [`AXIS_BUBBLE_HEIGHT`] 等常量。
///
/// 时间轴气泡与 tooltip 时间行按 `time_zone` 对命中 bar 的 `ts` 逐点解析：
/// 气泡用 `time_zone.offset_at(bar.ts)` 经 [`format_time_label_in_zone`] 生成，
/// tooltip 首行用 `time_zone.format_tooltip_time(bar.ts, options.show_timezone_suffix)`。
#[expect(clippy::too_many_arguments)]
pub fn build_pane_crosshair_with_options_and_tooltip_formatter_and_style(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    solved: &SolvedLayout,
    price_scales: &[PriceScale],
    theme: &Theme,
    crosshair: Option<CrosshairState>,
    options: &DisplayOptions,
    time_zone: &ChartTimeZone,
    tooltip_formatter: &TooltipFormatter,
    style: &PriceAxisStyle,
) -> usize {
    build_pane_crosshair_inner(
        builder,
        series,
        viewport,
        solved,
        price_scales,
        theme,
        crosshair,
        options,
        time_zone,
        tooltip_formatter,
        style,
    )
}

#[expect(clippy::too_many_arguments)]
fn build_pane_crosshair_inner(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    solved: &SolvedLayout,
    price_scales: &[PriceScale],
    theme: &Theme,
    crosshair: Option<CrosshairState>,
    options: &DisplayOptions,
    time_zone: &ChartTimeZone,
    tooltip_formatter: &TooltipFormatter,
    style: &PriceAxisStyle,
) -> usize {
    if series.is_empty()
        || solved.panes.is_empty()
        || price_scales.len() != solved.panes.len()
        || !viewport_is_valid(viewport)
    {
        return 0;
    }
    let Some(crosshair) = crosshair else {
        return 0;
    };
    if crosshair.index >= series.len() || !crosshair.y.is_finite() {
        return 0;
    }
    let Some(bar) = series.get(crosshair.index) else {
        return 0;
    };
    let y_raw = crosshair.y;
    let Some(hit_index) = solved
        .panes
        .iter()
        .position(|pane| y_raw >= pane.plot.top() && y_raw <= pane.plot.bottom())
    else {
        return 0;
    };
    let hit_pane = solved.panes[hit_index];
    let plot = hit_pane.plot;
    let x_raw = index_to_x(viewport, crosshair.index as f64, plot);
    if !x_raw.is_finite() {
        return 0;
    }
    // 十字线 x 必须落在绘图区内；吸附到最近 bar 后可能略越过边缘，统一夹到 plot。
    // 使用 clamp_bounds 而非 f64::clamp：畸形 plot 的 left > right 时也不 panic。
    let x = clamp_bounds(x_raw, plot.left(), plot.right());
    let y = clamp_bounds(y_raw, plot.top(), plot.bottom());
    let dash = Some(Dash { on: 4.0, off: 4.0 });
    let mut count = 0usize;

    // 1) 竖直虚线：跨所有 pane，每个 pane 用自己的 plot 裁剪。
    for pane in &solved.panes {
        let clip = builder.clip(pane.plot);
        builder.push(
            Layer::Crosshair,
            Some(clip),
            Prim::Line {
                from: Point {
                    x,
                    y: pane.plot.top(),
                },
                to: Point {
                    x,
                    y: pane.plot.bottom(),
                },
                width: 1.0,
                color: theme.crosshair,
                dash,
            },
        );
        count += 1;
    }

    // 2) 水平虚线：只在命中 pane，clip=命中 pane.plot。
    let hit_clip = builder.clip(plot);
    builder.push(
        Layer::Crosshair,
        Some(hit_clip),
        Prim::Line {
            from: Point { x: plot.left(), y },
            to: Point { x: plot.right(), y },
            width: 1.0,
            color: theme.crosshair,
            dash,
        },
    );
    count += 1;

    // 3) 价格轴气泡：命中 pane 的 price_axis 与 price_scales[hit_index]。
    let scale = &price_scales[hit_index];
    let price = y_to_price(scale, y, plot);
    if price.is_finite() {
        let label = format_price_with_options(price, options);
        let needed = estimate_text_width(&label, style.bubble_font_size) + 2.0 * style.bubble_pad_x;
        let axis = hit_pane.price_axis;
        if axis.width.is_finite()
            && axis.height.is_finite()
            && axis.width >= needed
            && axis.height >= style.bubble_height
        {
            let half = style.bubble_height / 2.0;
            let center_y = clamp_bounds(y, axis.top() + half, axis.bottom() - half);
            builder.push(
                Layer::Crosshair,
                None,
                Prim::Quad {
                    rect: Rect::new(axis.x, center_y - half, axis.width, style.bubble_height),
                    color: theme.tooltip_bg,
                    corner_radius: AXIS_BUBBLE_CORNER_RADIUS,
                },
            );
            builder.push(
                Layer::Crosshair,
                None,
                Prim::Text {
                    pos: Point {
                        x: axis.x + axis.width / 2.0,
                        y: center_y,
                    },
                    text: label.into(),
                    size: style.bubble_font_size,
                    color: theme.tooltip_text,
                    align: TextAlign::Center,
                    baseline: TextBaseline::Middle,
                },
            );
            count += 2;
        }
    }

    // 4) 时间轴气泡：使用 solved.x_axis；x 夹在首个 pane plot 的左右边界内。
    let time_label =
        format_time_label_in_zone(bar.ts, series.period(), time_zone.offset_at(bar.ts));
    let bubble_width =
        estimate_text_width(&time_label, TOOLTIP_FONT_SIZE) + 2.0 * AXIS_BUBBLE_PAD_X;
    let x_axis = solved.x_axis;
    let first_plot = solved.panes[0].plot;
    if bubble_width <= first_plot.width
        && x_axis.width.is_finite()
        && x_axis.height.is_finite()
        && x_axis.width >= bubble_width
        && x_axis.height >= AXIS_BUBBLE_HEIGHT
    {
        let left = clamp_bounds(
            x - bubble_width / 2.0,
            first_plot.left(),
            first_plot.right() - bubble_width,
        );
        let center_y = x_axis.top() + x_axis.height / 2.0;
        let top = center_y - AXIS_BUBBLE_HEIGHT / 2.0;
        builder.push(
            Layer::Crosshair,
            None,
            Prim::Quad {
                rect: Rect::new(left, top, bubble_width, AXIS_BUBBLE_HEIGHT),
                color: theme.tooltip_bg,
                corner_radius: AXIS_BUBBLE_CORNER_RADIUS,
            },
        );
        builder.push(
            Layer::Crosshair,
            None,
            Prim::Text {
                pos: Point {
                    x: left + bubble_width / 2.0,
                    y: center_y,
                },
                text: time_label.into(),
                size: TOOLTIP_FONT_SIZE,
                color: theme.tooltip_text,
                align: TextAlign::Center,
                baseline: TextBaseline::Middle,
            },
        );
        count += 2;
    }

    // 5) OHLC tooltip：默认 7 行，可自定义行数；整体能放进命中 pane plot 的内缩矩形时才画。
    let fallback = vec![
        time_zone.format_tooltip_time(bar.ts, options.show_timezone_suffix),
        format!("O {}", format_price_with_options(bar.open, options)),
        format!("H {}", format_price_with_options(bar.high, options)),
        format!("L {}", format_price_with_options(bar.low, options)),
        format!("C {}", format_price_with_options(bar.close, options)),
        format_change(series, crosshair.index, bar.close, options),
        format!("Vol {}", format_volume_with_options(bar.volume, options)),
    ];
    debug_assert_eq!(fallback.len(), TOOLTIP_LINES);
    let lines = if tooltip_formatter.has_lines() {
        let Some(context) = TooltipContext::from_series(series, hit_pane.pane_id, crosshair.index)
        else {
            return count;
        };
        tooltip_formatter.format_lines(context, &fallback)
    } else {
        fallback
    };
    if lines.is_empty() {
        return count;
    }
    let mut max_line_width = 0.0_f64;
    for line in &lines {
        max_line_width = max_line_width.max(estimate_text_width(line, TOOLTIP_FONT_SIZE));
    }
    let tooltip_width = max_line_width + 2.0 * TOOLTIP_PAD_X;
    let tooltip_height = 2.0 * TOOLTIP_PAD_Y + lines.len() as f64 * TOOLTIP_LINE_HEIGHT;
    let inner_left = plot.left() + TOOLTIP_EDGE_MARGIN;
    let inner_top = plot.top() + TOOLTIP_EDGE_MARGIN;
    let inner_width = plot.width - 2.0 * TOOLTIP_EDGE_MARGIN;
    let inner_height = plot.height - 2.0 * TOOLTIP_EDGE_MARGIN;
    if inner_width.is_finite()
        && inner_height.is_finite()
        && inner_width >= tooltip_width
        && inner_height >= tooltip_height
    {
        let inner_right = inner_left + inner_width;
        let inner_bottom = inner_top + inner_height;

        let mut left = x + TOOLTIP_GAP;
        if left + tooltip_width > inner_right {
            left = x - TOOLTIP_GAP - tooltip_width;
        }
        let left = clamp_bounds(left, inner_left, inner_right - tooltip_width);

        let mut top = y + TOOLTIP_GAP;
        if top + tooltip_height > inner_bottom {
            top = y - TOOLTIP_GAP - tooltip_height;
        }
        let top = clamp_bounds(top, inner_top, inner_bottom - tooltip_height);

        builder.push(
            Layer::Tooltip,
            None,
            Prim::Quad {
                rect: Rect::new(left, top, tooltip_width, tooltip_height),
                color: theme.tooltip_bg,
                corner_radius: TOOLTIP_CORNER_RADIUS,
            },
        );
        for (line_index, line) in lines.iter().enumerate() {
            builder.push(
                Layer::Tooltip,
                None,
                Prim::Text {
                    pos: Point {
                        x: left + TOOLTIP_PAD_X,
                        y: top + TOOLTIP_PAD_Y + line_index as f64 * TOOLTIP_LINE_HEIGHT,
                    },
                    text: line.clone().into(),
                    size: TOOLTIP_FONT_SIZE,
                    color: theme.tooltip_text,
                    align: TextAlign::Left,
                    baseline: TextBaseline::Top,
                },
            );
        }
        count += 1 + lines.len();
    }

    count
}
