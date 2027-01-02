//! P3 十字光标、轴气泡与 OHLC tooltip 场景构建器（scene-local 逻辑 px）。

use super::builder::SceneBuilder;
use super::layer::Layer;
use super::prim::{Dash, Prim, TextAlign, TextBaseline};
use crate::data::Series;
use crate::format::{
    DisplayOptions, format_change_percent_with_options, format_price_with_options,
    format_time_label_in_zone, format_volume_with_options,
};
use crate::geometry::{Point, Rect};
use crate::input::CrosshairState;
use crate::layout::{MainChartLayout, PaneId};
use crate::scale::{PriceScale, Viewport, index_to_x, y_to_price};
use crate::theme::Theme;
use crate::timezone::ChartTimeZone;
use crate::tooltip_formatter::{TooltipContext, TooltipFormatter};

/// 估算文本宽度时的字宽系数（与 P2 轴估算一致）：估算宽度 = 字符数 × 字号 × 系数。
pub const CROSSHAIR_TEXT_WIDTH_FACTOR: f64 = 0.62;
/// 轴气泡高度，逻辑 px。
pub const AXIS_BUBBLE_HEIGHT: f64 = 20.0;
/// 轴气泡圆角半径，逻辑 px。
pub const AXIS_BUBBLE_CORNER_RADIUS: f64 = 3.0;
/// tooltip / 气泡文本字号，逻辑 px。
pub const TOOLTIP_FONT_SIZE: f64 = 12.0;
/// tooltip 单行行高，逻辑 px。
pub const TOOLTIP_LINE_HEIGHT: f64 = 16.0;
/// tooltip 水平内边距，逻辑 px。
pub const TOOLTIP_PAD_X: f64 = 10.0;
/// tooltip 垂直内边距，逻辑 px。
pub const TOOLTIP_PAD_Y: f64 = 8.0;
/// tooltip 距十字线 / 锚点的间距，逻辑 px。
pub const TOOLTIP_GAP: f64 = 14.0;
/// tooltip 距绘图区边缘的最小内缩，逻辑 px。
pub const TOOLTIP_EDGE_MARGIN: f64 = 6.0;
/// tooltip 圆角半径，逻辑 px。
pub const TOOLTIP_CORNER_RADIUS: f64 = 4.0;

/// 轴气泡文本距气泡左右边缘的内边距，逻辑 px（每侧 8）。
pub(crate) const AXIS_BUBBLE_PAD_X: f64 = 8.0;
/// 上方价格气泡与下方时间气泡各自的文本行数。
pub(crate) const TOOLTIP_LINES: usize = 7;

/// 按统一系数估算单行文本宽度（逻辑 px）。
pub(crate) fn estimate_text_width(text: &str, font_size: f64) -> f64 {
    text.chars().count() as f64 * font_size * CROSSHAIR_TEXT_WIDTH_FACTOR
}

/// 把 `value` 夹到 `[min, max]`；当浮点误差使 `max < min` 时退回到 `min`，避免 panic。
pub(crate) fn clamp_bounds(value: f64, min: f64, max: f64) -> f64 {
    if max >= min {
        value.clamp(min, max)
    } else {
        min
    }
}

/// 计算涨跌幅行：相对前一根 close；index 0 / 前收非有限或 0 / 结果非有限 → Chg N/A。
pub(crate) fn format_change(
    series: &Series,
    index: usize,
    close: f64,
    options: &DisplayOptions,
) -> String {
    if index == 0 {
        return "Chg N/A".to_owned();
    }
    let Some(previous) = series.get(index - 1).map(|bar| bar.close) else {
        return "Chg N/A".to_owned();
    };
    if !previous.is_finite() || previous == 0.0 || !close.is_finite() {
        return "Chg N/A".to_owned();
    }
    let change = (close - previous) / previous * 100.0;
    if !change.is_finite() {
        return "Chg N/A".to_owned();
    }
    format!(
        "Chg {}",
        format_change_percent_with_options(change, options)
    )
}

/// viewport 是否可用于几何计算：数值有限、bar_width 为正、padding 比例落在 [0,1]。
pub(crate) fn viewport_is_valid(viewport: &Viewport) -> bool {
    viewport.right.is_finite()
        && viewport.bar_width.is_finite()
        && viewport.bar_width > 0.0
        && viewport.right_padding_ratio.is_finite()
        && (0.0..=1.0).contains(&viewport.right_padding_ratio)
}

/// 追加十字线、双轴气泡与 OHLC tooltip，返回本次 push 的图元数。
///
/// 布局不可用、viewport / price_scale 非法、`crosshair == None`、索引越界或 `y`
/// 非有限时不追加任何图元（也不登记 clip）。有效时先登记 `builder.clip(plot)` 并画
/// 垂直/水平两条虚线（Layer::Crosshair），再按空间追加：
///
/// - 价格轴气泡（Crosshair 层、无 clip）：值由 `y_to_price(price_scale, y, plot)`
///   得到；轴宽不足（估算文本宽 + 两侧 8 逻辑 px）时跳过；
/// - 时间轴气泡（Crosshair 层、无 clip）：标签由 `format_time_label` 得到；超出
///   plot 宽度时跳过；
/// - tooltip（Tooltip 层、无 clip）：7 行（时间、O/H/L/C、Chg、Vol），整体放不进
///   `TOOLTIP_EDGE_MARGIN` 内缩矩形时跳过。
///
/// 颜色只使用 `Theme` 的 crosshair / tooltip_bg / tooltip_text token。
pub fn build_crosshair(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    price_scale: &PriceScale,
    layout: &MainChartLayout,
    theme: &Theme,
    crosshair: Option<CrosshairState>,
) -> usize {
    build_crosshair_with_options(
        builder,
        series,
        viewport,
        price_scale,
        layout,
        theme,
        crosshair,
        &DisplayOptions::legacy(),
    )
}

/// 按展示选项追加十字线、双轴气泡与 OHLC tooltip，返回本次 push 的图元数。
///
/// 几何/前置条件/翻转/裁剪与旧 [`build_crosshair`] 相同；区别在文本：价格气泡与
/// O/H/L/C 使用 [`format_price_with_options`]，Chg 用 options 的精度/trim，
/// `Vol` 使用 [`format_volume_with_options`]，tooltip 时间含可选时区后缀，时间轴
/// 气泡使用 [`format_time_label_in_zone`] 的带时区标签。宽度估算基于新文本；
/// 未提供格式化器时 tooltip 仍固定 7 行。该简化包装器固定按 UTC 格式化；自定义
/// 时区请使用 [`build_crosshair_with_options_and_tooltip_formatter`]。
#[expect(clippy::too_many_arguments)]
pub fn build_crosshair_with_options(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    price_scale: &PriceScale,
    layout: &MainChartLayout,
    theme: &Theme,
    crosshair: Option<CrosshairState>,
    options: &DisplayOptions,
) -> usize {
    build_crosshair_inner(
        builder,
        series,
        viewport,
        price_scale,
        layout,
        theme,
        crosshair,
        options,
        &ChartTimeZone::default(),
        &TooltipFormatter::default(),
    )
}

/// 按展示选项与自定义 tooltip 格式化器追加十字线、双轴气泡与 OHLC tooltip。
///
/// 几何/前置条件/气泡文本/裁剪与 [`build_crosshair_with_options`] 相同；仅 OHLC
/// tooltip 的行内容与行数由 `tooltip_formatter` 决定：未设置回调为内置七行，空内容
/// 隐藏 tooltip，自定义行按实际行数计算宽高/绘制位置，放不下则跳过。返回本次 push
/// 的图元数。
///
/// 时间轴气泡与 tooltip 时间行按 `time_zone` 对命中 bar 的 `ts` 逐点解析：
/// 气泡用 `time_zone.offset_at(bar.ts)` 经 [`format_time_label_in_zone`] 生成，
/// tooltip 首行用 `time_zone.format_tooltip_time(bar.ts, options.show_timezone_suffix)`。
#[expect(clippy::too_many_arguments)]
pub fn build_crosshair_with_options_and_tooltip_formatter(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    price_scale: &PriceScale,
    layout: &MainChartLayout,
    theme: &Theme,
    crosshair: Option<CrosshairState>,
    options: &DisplayOptions,
    time_zone: &ChartTimeZone,
    tooltip_formatter: &TooltipFormatter,
) -> usize {
    build_crosshair_inner(
        builder,
        series,
        viewport,
        price_scale,
        layout,
        theme,
        crosshair,
        options,
        time_zone,
        tooltip_formatter,
    )
}

#[expect(clippy::too_many_arguments)]
fn build_crosshair_inner(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    price_scale: &PriceScale,
    layout: &MainChartLayout,
    theme: &Theme,
    crosshair: Option<CrosshairState>,
    options: &DisplayOptions,
    time_zone: &ChartTimeZone,
    tooltip_formatter: &TooltipFormatter,
) -> usize {
    if !layout.is_usable() || price_scale.validate().is_err() || !viewport_is_valid(viewport) {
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
    let plot = layout.plot;
    let x_raw = index_to_x(viewport, crosshair.index as f64, plot);
    if !x_raw.is_finite() {
        return 0;
    }
    // 十字线必须落在绘图区内；吸附到最近 bar 后可能略越过边缘，统一夹到 plot。
    let x = x_raw.clamp(plot.left(), plot.right());
    let y = crosshair.y.clamp(plot.top(), plot.bottom());

    let mut count = 0usize;

    // 1) 十字线：两条虚线，Crosshair 层、clip=plot。
    let clip = builder.clip(plot);
    let dash = Some(Dash { on: 4.0, off: 4.0 });
    builder.push(
        Layer::Crosshair,
        Some(clip),
        Prim::Line {
            from: Point { x, y: plot.top() },
            to: Point {
                x,
                y: plot.bottom(),
            },
            width: 1.0,
            color: theme.crosshair,
            dash,
        },
    );
    builder.push(
        Layer::Crosshair,
        Some(clip),
        Prim::Line {
            from: Point { x: plot.left(), y },
            to: Point { x: plot.right(), y },
            width: 1.0,
            color: theme.crosshair,
            dash,
        },
    );
    count += 2;

    // 2) 价格轴气泡：占满价格轴宽度、中心 y 夹在价格轴内。
    let price = y_to_price(price_scale, y, plot);
    if price.is_finite() {
        let label = format_price_with_options(price, options);
        let needed = estimate_text_width(&label, TOOLTIP_FONT_SIZE) + 2.0 * AXIS_BUBBLE_PAD_X;
        let axis = layout.price_axis;
        if axis.width >= needed && axis.height >= AXIS_BUBBLE_HEIGHT {
            let half = AXIS_BUBBLE_HEIGHT / 2.0;
            let center_y = clamp_bounds(y, axis.top() + half, axis.bottom() - half);
            builder.push(
                Layer::Crosshair,
                None,
                Prim::Quad {
                    rect: Rect::new(axis.x, center_y - half, axis.width, AXIS_BUBBLE_HEIGHT),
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
                    size: TOOLTIP_FONT_SIZE,
                    color: theme.tooltip_text,
                    align: TextAlign::Center,
                    baseline: TextBaseline::Middle,
                },
            );
            count += 2;
        }
    }

    // 3) 时间轴气泡：以吸附 bar 的 x 为中心，水平夹到 plot，垂直在时间轴居中。
    let time_label =
        format_time_label_in_zone(bar.ts, series.period(), time_zone.offset_at(bar.ts));
    let bubble_width =
        estimate_text_width(&time_label, TOOLTIP_FONT_SIZE) + 2.0 * AXIS_BUBBLE_PAD_X;
    let time_axis = layout.time_axis;
    let time_left_bound = plot.left().max(time_axis.left());
    let time_right_bound = plot.right().min(time_axis.right());
    if bubble_width <= plot.width
        && bubble_width <= time_right_bound - time_left_bound
        && time_axis.height >= AXIS_BUBBLE_HEIGHT
    {
        let left = clamp_bounds(
            x - bubble_width / 2.0,
            time_left_bound,
            time_right_bound - bubble_width,
        );
        let center_y = time_axis.top() + time_axis.height / 2.0;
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

    // 4) tooltip：默认 7 行，可自定义行数；整体能放入 TOOLTIP_EDGE_MARGIN 内缩矩形时才画。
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
        let Some(context) = TooltipContext::from_series(series, PaneId(0), crosshair.index) else {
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
