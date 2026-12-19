//! P4 指标图元场景：折线（含 NaN 断线与像素列 LOD）与柱状图。

use std::collections::BTreeMap;

use smallvec::SmallVec;

use super::builder::SceneBuilder;
use super::layer::{ClipId, Layer};
use super::prim::Prim;
use crate::data::Series;
use crate::geometry::{Point, Rect};
use crate::indicator::{OutputColor, OutputSpec};
use crate::scale::{PriceScale, Viewport, index_to_x, price_to_y, visible_range, x_to_index};
use crate::theme::{Color, Theme};

/// 指标折线宽度（逻辑 px）。
pub const INDICATOR_LINE_WIDTH: f64 = 1.5;

/// 非 LOD 柱状图的柱宽占 bar 间距的比例。
const HISTOGRAM_WIDTH_RATIO: f64 = 0.7;
/// 柱体最小宽度（逻辑 px）。
const HISTOGRAM_MIN_WIDTH: f64 = 1.0;

/// 极端缩放密度阈值：可见 bar 数超过像素列数的该倍数时，折线/柱状图改为
/// “每列采样一个代表 bar”，把 O(visible) 扫描降到 O(columns)。
/// 正常/高密度但未超过该阈值的视图仍走精确的逐值像素列聚合路径。
const DENSE_COLUMN_BARS: usize = 16;

/// 极端密度快速路径：返回该像素列内最靠右的可见 bar 下标（用于近似 LOD）。
/// 若采样下标映射回不同列（空列/边界舍入），返回 `None`。
fn dense_column_index(
    viewport: &Viewport,
    plot: Rect,
    columns_f: f64,
    column: usize,
    start: usize,
    end: usize,
) -> Option<usize> {
    if start >= end {
        return None;
    }
    let x_right = plot.left() + column as f64 + 1.0;
    let index_f = x_to_index(viewport, x_right, plot);
    if !index_f.is_finite() {
        return None;
    }
    let index = (index_f.ceil() - 1.0).clamp(start as f64, (end - 1) as f64) as usize;
    let x = index_to_x(viewport, index as f64, plot);
    if !x.is_finite() {
        return None;
    }
    let column_f = (x - plot.left()).floor();
    if !column_f.is_finite() || column_f < 0.0 || column_f >= columns_f {
        return None;
    }
    (column_f as usize == column).then_some(index)
}

/// 可见索引区间映射到的像素列闭开范围（限制在 `0..columns`）。
fn visible_column_bounds(
    viewport: &Viewport,
    plot: Rect,
    range: std::ops::Range<usize>,
    columns: usize,
) -> Option<(usize, usize)> {
    if range.is_empty() || columns == 0 {
        return None;
    }
    let left_x = index_to_x(viewport, range.start as f64, plot);
    let right_x = index_to_x(viewport, (range.end - 1) as f64, plot);
    if !left_x.is_finite() || !right_x.is_finite() {
        return None;
    }
    let first = ((left_x - plot.left()).floor().max(0.0) as usize).min(columns);
    let last_exclusive =
        (((right_x - plot.left()).floor() + 1.0).clamp(0.0, columns as f64)) as usize;
    (first < last_exclusive).then_some((first, last_exclusive))
}

/// 按输出颜色语义解析一个与 bar 方向无关的固定颜色。
///
/// 折线只应带 Palette 颜色；这里仍为 Sign/Volume 提供不会 panic 的兜底颜色。
fn line_color(spec: &OutputSpec, theme: &Theme) -> Color {
    match spec.color {
        OutputColor::Palette(index) => theme.series_palette[usize::from(index) % 8],
        OutputColor::Volume => theme.volume_up,
        OutputColor::Sign => theme.up,
    }
}

/// 解析一根柱的颜色；Volume 需要取该下标 bar 的开盘/收盘方向，越界返回 None。
fn histogram_color(
    spec: &OutputSpec,
    value: f64,
    series: &Series,
    index: usize,
    theme: &Theme,
) -> Option<Color> {
    match spec.color {
        OutputColor::Palette(index) => Some(theme.series_palette[usize::from(index) % 8]),
        OutputColor::Sign => Some(if value >= 0.0 { theme.up } else { theme.down }),
        OutputColor::Volume => series.get(index).map(|bar| {
            if bar.close >= bar.open {
                theme.volume_up
            } else {
                theme.volume_down
            }
        }),
    }
}

/// 结束当前折线连续段：仅当至少两个顶点时 push 一个 Polyline 并计数。
fn flush_segment(
    builder: &mut SceneBuilder,
    clip: ClipId,
    segment: &mut SmallVec<[Point; 8]>,
    color: Color,
    count: &mut usize,
) {
    if segment.len() >= 2 {
        let points = std::mem::take(segment);
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Polyline {
                points,
                width: INDICATOR_LINE_WIDTH,
                color,
                closed: false,
                fill: None,
            },
        );
        *count += 1;
    } else {
        segment.clear();
    }
}

/// 向 builder 追加一条指标折线的图元，返回实际 push 的 Polyline 数。
///
/// 遍历 visible_range（含 overscan）；bar_width >= 1.0 时每个有限点一个顶点，
/// bar_width < 1.0 时按 floor(x - plot.left()) 像素列聚合，每列只保留该列内最后
/// 一个有限值，列范围为 0..ceil(plot.width)。NaN/非有限值以及非有限 y 都会断开
/// 当前连续段；单点段被丢弃。所有 Polyline 使用 Layer::Series、clip=plot。
pub fn build_indicator_lines(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    spec: &OutputSpec,
    theme: &Theme,
) -> usize {
    if !plot.is_valid() || scale.validate().is_err() || output.is_empty() {
        return 0;
    }
    let range = visible_range(viewport, plot, output.len());
    if range.is_empty() {
        return 0;
    }
    let clip = builder.clip(plot);
    let color = line_color(spec, theme);
    let mut count = 0usize;
    let mut segment: SmallVec<[Point; 8]> = SmallVec::new();
    let columns_f = plot.width.ceil();

    // 极端密度（>16 bar/像素列）：每列只采样最右可见 bar，避免对百万级输出逐点扫描。
    // 这是仅在极端缩放了才启用的近似 LOD；普通/中等密度仍走下面的精确列聚合。
    if viewport.bar_width < 1.0
        && columns_f.is_finite()
        && columns_f > 0.0
        && range.len() > (columns_f as usize).saturating_mul(DENSE_COLUMN_BARS)
        && let Some((first_column, last_column)) =
            visible_column_bounds(viewport, plot, range.clone(), columns_f as usize)
    {
        for column in first_column..last_column {
            let Some(index) =
                dense_column_index(viewport, plot, columns_f, column, range.start, range.end)
            else {
                continue;
            };
            let value = output[index];
            if !value.is_finite() {
                flush_segment(builder, clip, &mut segment, color, &mut count);
                continue;
            }
            let y = price_to_y(scale, value, plot);
            let x = index_to_x(viewport, index as f64, plot);
            if !y.is_finite() || !x.is_finite() {
                flush_segment(builder, clip, &mut segment, color, &mut count);
                continue;
            }
            segment.push(Point { x, y });
        }
        flush_segment(builder, clip, &mut segment, color, &mut count);
        return count;
    }

    if viewport.bar_width >= 1.0 {
        for index in range {
            let value = output[index];
            if !value.is_finite() {
                flush_segment(builder, clip, &mut segment, color, &mut count);
                continue;
            }
            let y = price_to_y(scale, value, plot);
            let x = index_to_x(viewport, index as f64, plot);
            if !y.is_finite() || !x.is_finite() {
                flush_segment(builder, clip, &mut segment, color, &mut count);
                continue;
            }
            segment.push(Point { x, y });
        }
        flush_segment(builder, clip, &mut segment, color, &mut count);
        return count;
    }

    // 像素列 LOD：每段内按列替换为最后一个有限值，列的引入顺序即 x 单调顺序。
    let columns_f = plot.width.ceil();
    let mut current_column: Option<usize> = None;
    for index in range {
        let value = output[index];
        if !value.is_finite() {
            flush_segment(builder, clip, &mut segment, color, &mut count);
            current_column = None;
            continue;
        }
        let y = price_to_y(scale, value, plot);
        let x = index_to_x(viewport, index as f64, plot);
        if !y.is_finite() || !x.is_finite() {
            flush_segment(builder, clip, &mut segment, color, &mut count);
            current_column = None;
            continue;
        }
        let column_f = (x - plot.left()).floor();
        if !column_f.is_finite() || column_f < 0.0 || column_f >= columns_f {
            continue;
        }
        let column = column_f as usize;
        if current_column == Some(column) {
            if let Some(last) = segment.last_mut() {
                *last = Point { x, y };
            }
        } else {
            segment.push(Point { x, y });
            current_column = Some(column);
        }
    }
    flush_segment(builder, clip, &mut segment, color, &mut count);
    count
}

/// 把零价格映射到 plot 内的柱状图基线；log 模式下零不可映射时落在底边。
fn zero_baseline(scale: &PriceScale, plot: Rect) -> f64 {
    let raw = price_to_y(scale, 0.0, plot);
    if raw.is_finite() {
        raw.clamp(plot.top(), plot.bottom())
    } else {
        plot.bottom()
    }
}

/// 构造柱体矩形：保证高度至少 1px 且包含基线；被 extend 时围绕原始区间中心。
fn histogram_rect(center_x: f64, width: f64, y: f64, base_y: f64) -> Rect {
    let raw_height = (y - base_y).abs();
    let (top, height) = if raw_height < HISTOGRAM_MIN_WIDTH {
        let middle = (y + base_y) / 2.0;
        (middle - HISTOGRAM_MIN_WIDTH / 2.0, HISTOGRAM_MIN_WIDTH)
    } else {
        (y.min(base_y), raw_height)
    };
    Rect::new(center_x - width / 2.0, top, width, height)
}

/// 向 builder 追加一个指标柱状图的图元，返回实际 push 的 Quad 数。
///
/// bar_width >= 1.0 时柱宽为 max(bar_width * 0.7, 1.0)；bar_width < 1.0 时按像素列
/// 聚合，每列取最后一个有限值，柱宽 1.0 且落在列中心。基线为 price_to_y(0) 并
/// 夹到 plot 内；颜色 Palette 按调色板、Sign 按值正负、Volume 按代表 bar 的
/// close >= open 方向。所有 Quad 使用 Layer::Series、clip=plot。
#[allow(clippy::too_many_arguments)]
pub fn build_indicator_histogram(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    spec: &OutputSpec,
    theme: &Theme,
) -> usize {
    if !plot.is_valid() || scale.validate().is_err() || output.is_empty() {
        return 0;
    }
    let range = visible_range(viewport, plot, output.len());
    if range.is_empty() {
        return 0;
    }
    let clip = builder.clip(plot);
    let base_y = zero_baseline(scale, plot);
    let mut count = 0usize;
    let columns_f = plot.width.ceil();

    // 极端密度：每列采样最右可见 bar 直接生成柱体，O(columns) 而非 O(visible)。
    if viewport.bar_width < 1.0
        && columns_f.is_finite()
        && columns_f > 0.0
        && range.len() > (columns_f as usize).saturating_mul(DENSE_COLUMN_BARS)
        && let Some((first_column, last_column)) =
            visible_column_bounds(viewport, plot, range.clone(), columns_f as usize)
    {
        for column in first_column..last_column {
            let Some(index) =
                dense_column_index(viewport, plot, columns_f, column, range.start, range.end)
            else {
                continue;
            };
            let value = output[index];
            if !value.is_finite() {
                continue;
            }
            let y = price_to_y(scale, value, plot);
            if !y.is_finite() {
                continue;
            }
            let Some(color) = histogram_color(spec, value, series, index, theme) else {
                continue;
            };
            let center_x = plot.left() + column as f64 + 0.5;
            builder.push(
                Layer::Series,
                Some(clip),
                Prim::Quad {
                    rect: histogram_rect(center_x, HISTOGRAM_MIN_WIDTH, y, base_y),
                    color,
                    corner_radius: 0.0,
                },
            );
            count += 1;
        }
        return count;
    }

    if viewport.bar_width >= 1.0 {
        let width = (viewport.bar_width * HISTOGRAM_WIDTH_RATIO).max(HISTOGRAM_MIN_WIDTH);
        for index in range {
            let value = output[index];
            if !value.is_finite() {
                continue;
            }
            let y = price_to_y(scale, value, plot);
            if !y.is_finite() {
                continue;
            }
            let x = index_to_x(viewport, index as f64, plot);
            if !x.is_finite() {
                continue;
            }
            let Some(color) = histogram_color(spec, value, series, index, theme) else {
                continue;
            };
            builder.push(
                Layer::Series,
                Some(clip),
                Prim::Quad {
                    rect: histogram_rect(x, width, y, base_y),
                    color,
                    corner_radius: 0.0,
                },
            );
            count += 1;
        }
        return count;
    }

    // 像素列 LOD：每个列只保留遍历顺序中最后一个有限值及其 bar 下标。
    let columns_f = plot.width.ceil();
    let mut buckets: BTreeMap<usize, (usize, f64)> = BTreeMap::new();
    for index in range {
        let value = output[index];
        if !value.is_finite() {
            continue;
        }
        let y = price_to_y(scale, value, plot);
        if !y.is_finite() {
            continue;
        }
        let x = index_to_x(viewport, index as f64, plot);
        if !x.is_finite() {
            continue;
        }
        let column_f = (x - plot.left()).floor();
        if !column_f.is_finite() || column_f < 0.0 || column_f >= columns_f {
            continue;
        }
        buckets.insert(column_f as usize, (index, value));
    }
    for (column, (index, value)) in buckets {
        let y = price_to_y(scale, value, plot);
        if !y.is_finite() {
            continue;
        }
        let Some(color) = histogram_color(spec, value, series, index, theme) else {
            continue;
        };
        let center_x = plot.left() + column as f64 + 0.5;
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Quad {
                rect: histogram_rect(center_x, HISTOGRAM_MIN_WIDTH, y, base_y),
                color,
                corner_radius: 0.0,
            },
        );
        count += 1;
    }
    count
}
