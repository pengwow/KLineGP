//! P4 指标图元场景：折线（含 NaN 断线与像素列 LOD）与柱状图。
//!
//! P12 起，公开 builder 的像素列聚合始终是精确语义；提供 `OutputBlocks` 的
//! `*_with_blocks` 变体在极端密度下用块摘要把 O(visible) 降到 O(columns)，
//! 结果与逐值精确聚合逐位一致。
//!
//! 2a 新增圆点输出（`OutputDraw::Circle`）：逐 bar 绘制圆点，密集时按像素列
//! 保留最后一个有限值；摘要路径与逐值路径同样逐位一致。

use std::collections::BTreeMap;

use smallvec::SmallVec;

use super::builder::SceneBuilder;
use super::layer::{ClipId, Layer};
use super::prim::Prim;
use crate::data::Series;
use crate::geometry::{Point, Rect};
use crate::indicator::{IndicatorOutputStyle, OutputBlocks, OutputColor, OutputDraw, OutputSpec};
use crate::scale::{
    PriceMapper, PriceScale, Viewport, index_to_x, price_to_y, visible_range, x_to_index,
};
use crate::theme::{Color, Theme};

/// 指标折线宽度（逻辑 px）。
pub const INDICATOR_LINE_WIDTH: f64 = 1.5;

/// 指标圆点半径（逻辑 px）；圆点用 2r × 2r、圆角半径 r 的 `Prim::Quad` 绘制。
pub const INDICATOR_CIRCLE_RADIUS: f64 = 2.0;

/// Band 填充色相对自身边界线颜色的 alpha；半透明避免遮盖蜡烛与其它序列。
pub const INDICATOR_BAND_FILL_ALPHA: u8 = 0x33;

/// Band 绘制填充所需的最小 bar 间距（逻辑 px）；低于该值的密集 LOD 只画边界线，
/// 避免大量窄带多边形互相重叠成色块并控制图元数量。
pub const INDICATOR_BAND_DENSE_BAR_WIDTH: f64 = 1.0;

/// 非 LOD 柱状图的柱宽占 bar 间距的比例。
const HISTOGRAM_WIDTH_RATIO: f64 = 0.7;
/// 柱体最小宽度（逻辑 px）。
const HISTOGRAM_MIN_WIDTH: f64 = 1.0;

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

/// 从游标 `cursor` 返回 `range` 内中心 x 落入指定像素列的连续索引区间，
/// 并把游标推进到下一列起点。
///
/// 按列递增调用时，上一列的 end 就是下一列的候选 start；只对列右边界做一次
/// `x_to_index`，再用实际 `floor(x-left)` 修正候选 end。这样 O(columns) 只需
/// 一次边界换算/列，而不是每列都做左右两次二分或两次边界换算；空列/浮点
/// 边界舍入也按实际列号精确处理。
fn column_index_range_from(
    viewport: &Viewport,
    plot: Rect,
    range: std::ops::Range<usize>,
    column: usize,
    cursor: &mut usize,
) -> std::ops::Range<usize> {
    if range.is_empty() {
        *cursor = range.end;
        return range.end..range.end;
    }
    let target = column as f64;
    let column_at = |index: usize| (index_to_x(viewport, index as f64, plot) - plot.left()).floor();
    let mut start = (*cursor).clamp(range.start, range.end);
    // 游标可能仍在 plot 左侧 overscan 或之前空列中；前移到第一个 >= target 的 index。
    let start_column = loop {
        if start >= range.end {
            *cursor = range.end;
            return range.end..range.end;
        }
        let at = column_at(start);
        if !at.is_finite() {
            *cursor = range.end;
            return range.end..range.end;
        }
        if at >= target {
            break at;
        }
        start += 1;
    };
    if start_column > target {
        // 该列没有索引（理论上 bar_width<1 连续可见列不会出现，但保持通用精确）。
        *cursor = start;
        return start..start;
    }
    let right_index = x_to_index(viewport, plot.left() + target + 1.0, plot).ceil();
    if !right_index.is_finite() {
        *cursor = range.end;
        return range.end..range.end;
    }
    let mut end = right_index.clamp(start as f64, range.end as f64) as usize;
    // 浮点边界舍入可能让 ceil 候选差一个下标；按实际列号修正。
    while end > start && column_at(end - 1) > target {
        end -= 1;
    }
    while end < range.end && column_at(end) <= target {
        end += 1;
    }
    *cursor = end;
    start..end
}

/// 按输出颜色语义解析一个与 bar 方向无关的固定颜色。
///
/// 折线只应带 Palette 颜色；这里仍为 Sign/Volume 提供不会 panic 的兜底颜色。
fn line_color(spec: &OutputSpec, theme: &Theme) -> Color {
    match spec.color {
        OutputColor::Palette(index) => theme.series_palette[usize::from(index) % 8],
        OutputColor::Volume => theme.volume_up,
        OutputColor::Sign => theme.up,
        OutputColor::Midpoint | OutputColor::Rising => theme.up,
    }
}

/// 解析折线/阶梯/Band 自身线的颜色（及 Band 填充基色）：优先 `style.color` 固定覆盖，否则沿用 `OutputSpec.color` 语义。
pub fn resolved_indicator_color(
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> Color {
    style.color.unwrap_or_else(|| line_color(spec, theme))
}

/// 上一个 bar 的原始输出值；缺失或非有限时视为负无穷（用于 Rising 颜色语义）。
fn previous_output_value(output: &[f64], index: usize) -> f64 {
    if index == 0 {
        return f64::NEG_INFINITY;
    }
    match output.get(index - 1).copied() {
        Some(previous) if previous.is_finite() => previous,
        _ => f64::NEG_INFINITY,
    }
}

/// 解析一个值相关输出的颜色（柱与圆点共用）。
///
/// Volume 需要取该下标 bar 的开盘/收盘方向、Midpoint 需要该 bar 的高低点，
/// 越界返回 None；Rising 读取 `output` 的前一元素，缺失/非有限视为负无穷。
fn value_color(
    spec: &OutputSpec,
    value: f64,
    series: &Series,
    output: &[f64],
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
        OutputColor::Midpoint => series.get(index).map(|bar| {
            if value < (bar.high + bar.low) / 2.0 {
                theme.up
            } else {
                theme.down
            }
        }),
        OutputColor::Rising => Some(if value > previous_output_value(output, index) {
            theme.up
        } else {
            theme.down
        }),
    }
}

/// 结束当前折线连续段：仅当至少两个顶点时 push 一个 Polyline 并计数。
///
/// `step == false` 时保持原 Line 行为逐位不变；`step == true` 时在 flush 阶段把
/// 连续段顶点展开为“先水平、后垂直”的阶梯折线，复用收集阶段的 NaN 断线与像素列去重。
fn flush_segment(
    builder: &mut SceneBuilder,
    clip: ClipId,
    segment: &mut SmallVec<[Point; 8]>,
    color: Color,
    line_width: f64,
    count: &mut usize,
    step: bool,
) {
    if !step {
        if segment.len() >= 2 {
            let points = std::mem::take(segment);
            builder.push(
                Layer::Series,
                Some(clip),
                Prim::Polyline {
                    points,
                    width: line_width,
                    color,
                    closed: false,
                    fill: None,
                },
            );
            *count += 1;
        } else {
            segment.clear();
        }
        return;
    }

    // 阶梯展开放在 flush 而非收集时：LOD 同列替换的是“上一个顶点”，若提前插入中间点
    // 会破坏 `segment.last_mut()` 的列代表覆盖语义。展开时跳过非有限点与相邻完全重合点，
    // 且仅当 x、y 同时变化时才补水平拐角点（y 相等自然只有水平线，x 相等自然只有垂直线）。
    let mut expanded: SmallVec<[Point; 8]> = SmallVec::with_capacity(segment.len() * 2);
    for &point in segment.iter() {
        if !point.x.is_finite() || !point.y.is_finite() {
            continue;
        }
        let Some(&previous) = expanded.last() else {
            expanded.push(point);
            continue;
        };
        if point == previous {
            continue;
        }
        if point.x != previous.x && point.y != previous.y {
            expanded.push(Point {
                x: point.x,
                y: previous.y,
            });
        }
        if expanded.last() != Some(&point) {
            expanded.push(point);
        }
    }
    segment.clear();
    if expanded.len() >= 2 {
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Polyline {
                points: expanded,
                width: line_width,
                color,
                closed: false,
                fill: None,
            },
        );
        *count += 1;
    }
}

/// 向 builder 追加一条指标折线的图元，返回实际 push 的 Polyline 数。
///
/// 遍历 visible_range（含 overscan）；bar_width >= 1.0 时每个有限点一个顶点，
/// bar_width < 1.0 时按 floor(x - plot.left()) 像素列聚合，每列只保留该列内最后
/// 一个有限值，列范围为 0..ceil(plot.width)。NaN/非有限值以及非有限 y 都会断开
/// 当前连续段；单点段被丢弃。所有 Polyline 使用 Layer::Series、clip=plot。
///
/// 此入口没有块摘要，极端密度下也逐值精确聚合（O(visible)）；性能敏感的调用方
/// 应使用 [`build_indicator_lines_with_blocks`]。
pub fn build_indicator_lines(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    spec: &OutputSpec,
    theme: &Theme,
) -> usize {
    build_indicator_lines_impl(
        builder,
        viewport,
        plot,
        scale,
        output,
        None,
        spec,
        IndicatorOutputStyle::default(),
        theme,
        false,
    )
}

/// 与 [`build_indicator_lines`] 语义相同，但使用 `output` 对应的 `OutputBlocks`
/// 摘要做精确像素列聚合：按列查询首次/末次非有限值与相应的最后有限值，复杂度
/// O(columns + 块边界扫描)，结果与逐值精确路径逐位一致。
///
/// `blocks` 可以只覆盖已提交 closed 的完整块（forming 行与不足 64 的尾部由
/// 查询方法逐值扫描）。若区间所有有限值无法保证映射到有限 y（例如 Log 域或
/// 极端溢出），自动回退逐值精确路径。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_lines_with_blocks(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    blocks: &OutputBlocks,
    spec: &OutputSpec,
    theme: &Theme,
) -> usize {
    build_indicator_lines_impl(
        builder,
        viewport,
        plot,
        scale,
        output,
        Some(blocks),
        spec,
        IndicatorOutputStyle::default(),
        theme,
        false,
    )
}

/// 与 [`build_indicator_lines`] 相同，但在 `spec` 与 `theme` 之间插入 `style` 覆盖颜色与线宽。
///
/// `style.color` 为 `None` 时沿用 `spec.color` 的折线颜色语义，`style.line_width` 为 `None`
/// 时沿用 [`INDICATOR_LINE_WIDTH`]；参数顺序与旧入口一致，仅多一个 `style`。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_lines_with_style(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    build_indicator_lines_impl(
        builder, viewport, plot, scale, output, None, spec, style, theme, false,
    )
}

/// 与 [`build_indicator_lines_with_style`] 相同并支持 `OutputBlocks` 摘要加速；
/// `style` 插在 `spec` 之后、`theme` 之前，几何与摘要精确语义不变。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_lines_with_blocks_and_style(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    blocks: &OutputBlocks,
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    build_indicator_lines_impl(
        builder,
        viewport,
        plot,
        scale,
        output,
        Some(blocks),
        spec,
        style,
        theme,
        false,
    )
}

/// 向 builder 追加一条阶梯线的图元，返回实际 push 的 Polyline 数。
///
/// 值保持到下一个有限值（相邻顶点先水平后垂直），NaN/非有限值处断开，单点段不绘制。
/// 非密集区每个有限点参与展开；密集区（`bar_width < 1.0`）沿用折线的像素列代表聚合。
/// `style` 插在 `spec` 之后、`theme` 之前，用于覆盖折线颜色与线宽（`None` 沿用默认）。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_step(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    build_indicator_lines_impl(
        builder, viewport, plot, scale, output, None, spec, style, theme, true,
    )
}

/// 与 [`build_indicator_step`] 语义相同，但使用 `output` 对应的 `OutputBlocks`
/// 摘要加速密集区像素列聚合，结果与逐值精确路径逐位一致。
/// `style` 插在 `spec` 之后、`theme` 之前。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_step_with_blocks(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    blocks: &OutputBlocks,
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    build_indicator_lines_impl(
        builder,
        viewport,
        plot,
        scale,
        output,
        Some(blocks),
        spec,
        style,
        theme,
        true,
    )
}

#[expect(clippy::too_many_arguments)]
fn build_indicator_lines_impl(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    blocks: Option<&OutputBlocks>,
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
    step: bool,
) -> usize {
    if !plot.is_valid() || scale.validate().is_err() || output.is_empty() {
        return 0;
    }
    let range = visible_range(viewport, plot, output.len());
    if range.is_empty() {
        return 0;
    }
    let mapper = PriceMapper::new(scale, plot);
    let y_of = |value| mapper.as_ref().map_or(f64::NAN, |mapper| mapper.y(value));
    let clip = builder.clip(plot);
    let color = resolved_indicator_color(spec, style, theme);
    let line_width = style.line_width.unwrap_or(INDICATOR_LINE_WIDTH);
    let mut count = 0usize;
    let mut segment: SmallVec<[Point; 8]> = SmallVec::new();
    let columns_f = plot.width.ceil();

    // P12 精确块摘要列聚合：仅在提供摘要、bar_width<1 且列边界可映射时启用。
    if let Some(blocks) = blocks
        && viewport.bar_width < 1.0
        && columns_f.is_finite()
        && columns_f > 0.0
        && let Some((first_column, last_column)) =
            visible_column_bounds(viewport, plot, range.clone(), columns_f as usize)
    {
        let Some((min, max)) = blocks.min_max(output, range.clone()) else {
            // 区间全为非有限值：精确逐值路径也只会反复 flush，不会生成任何顶点。
            return 0;
        };
        if y_of(min).is_finite() && y_of(max).is_finite() {
            // 价格映射单调，区间内所有有限值都落在 [min,max] 之间，因此 y 必有限；
            // 按列查询首次/末次非有限值，以及首次之前、末次之后各自的最后有限值，
            // 即可复现逐值精确语义：列内第一次 NaN 之前可能留下一个顶点并触发
            // flush，最后一次 NaN 之后还可能从更晚的有限值重新起段。
            let mut current_column: Option<usize> = None;
            let add_point = |segment: &mut SmallVec<[Point; 8]>,
                             current_column: &mut Option<usize>,
                             index: usize,
                             value: f64,
                             column: usize| {
                let y = y_of(value);
                let x = index_to_x(viewport, index as f64, plot);
                if !y.is_finite() || !x.is_finite() {
                    return;
                }
                let point = Point { x, y };
                // indices 来自 column_index_range_from，x 必然属于 column。
                if *current_column == Some(column) {
                    if let Some(last) = segment.last_mut() {
                        *last = point;
                    }
                } else {
                    segment.push(point);
                    *current_column = Some(column);
                }
            };
            // 先求整个可见区间的非有限范围：只有与之相交的列才需要逐列再查
            // first/last_nonfinite。典型指标仅开头预热区有 NaN，绝大多数列可
            // 直接 O(1) 取 last_finite，避免每列反向扫块。
            let any_nonfinite = blocks.any_nonfinite(output, range.clone());
            let (global_first_bad, global_last_bad) = if any_nonfinite {
                (
                    blocks.first_nonfinite(output, range.clone()),
                    blocks.last_nonfinite(output, range.clone()),
                )
            } else {
                (None, None)
            };
            let mut cursor = range.start;
            for column in first_column..last_column {
                let indices =
                    column_index_range_from(viewport, plot, range.clone(), column, &mut cursor);
                if indices.is_empty() {
                    continue;
                }
                let last_finite = blocks.last_finite(output, indices.clone());
                let may_have_nonfinite = match (global_first_bad, global_last_bad) {
                    (Some(first_bad), Some(last_bad)) => {
                        indices.end > first_bad && indices.start <= last_bad
                    }
                    _ => false,
                };
                if may_have_nonfinite {
                    let first_nonfinite = blocks.first_nonfinite(output, indices.clone());
                    let last_nonfinite = blocks.last_nonfinite(output, indices.clone());
                    if let (Some(first_bad), Some(last_bad)) = (first_nonfinite, last_nonfinite) {
                        // 第一次断线前的最后有限点仍接在旧段尾部，随后 flush；
                        // 多次断线之间的单点小段会被下一次 flush 丢弃。
                        if let Some((index, value)) =
                            blocks.last_finite(output, indices.start..first_bad)
                        {
                            add_point(&mut segment, &mut current_column, index, value, column);
                        }
                        flush_segment(
                            builder,
                            clip,
                            &mut segment,
                            color,
                            line_width,
                            &mut count,
                            step,
                        );
                        current_column = None;
                        // 最后一次断线之后若还有有限值，从最后有限值重新起段。
                        if let Some((index, value)) = last_finite
                            && index > last_bad
                        {
                            add_point(&mut segment, &mut current_column, index, value, column);
                        }
                        continue;
                    }
                }
                if let Some((index, value)) = last_finite {
                    add_point(&mut segment, &mut current_column, index, value, column);
                }
            }
            flush_segment(
                builder,
                clip,
                &mut segment,
                color,
                line_width,
                &mut count,
                step,
            );
            return count;
        }
    }

    if viewport.bar_width >= 1.0 {
        for index in range {
            let value = output[index];
            if !value.is_finite() {
                flush_segment(
                    builder,
                    clip,
                    &mut segment,
                    color,
                    line_width,
                    &mut count,
                    step,
                );
                continue;
            }
            let y = y_of(value);
            let x = index_to_x(viewport, index as f64, plot);
            if !y.is_finite() || !x.is_finite() {
                flush_segment(
                    builder,
                    clip,
                    &mut segment,
                    color,
                    line_width,
                    &mut count,
                    step,
                );
                continue;
            }
            segment.push(Point { x, y });
        }
        flush_segment(
            builder,
            clip,
            &mut segment,
            color,
            line_width,
            &mut count,
            step,
        );
        return count;
    }

    // 像素列 LOD：每段内按列替换为最后一个有限值，列的引入顺序即 x 单调顺序。
    let columns_f = plot.width.ceil();
    let mut current_column: Option<usize> = None;
    for index in range {
        let value = output[index];
        if !value.is_finite() {
            flush_segment(
                builder,
                clip,
                &mut segment,
                color,
                line_width,
                &mut count,
                step,
            );
            current_column = None;
            continue;
        }
        let y = y_of(value);
        let x = index_to_x(viewport, index as f64, plot);
        if !y.is_finite() || !x.is_finite() {
            flush_segment(
                builder,
                clip,
                &mut segment,
                color,
                line_width,
                &mut count,
                step,
            );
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
    flush_segment(
        builder,
        clip,
        &mut segment,
        color,
        line_width,
        &mut count,
        step,
    );
    count
}

/// 结束一段有效的 Band 配对点序列：点数为 `n >= 2` 时构造闭合填充多边形。
///
/// 正向边为 `(x, y1)` 序列，反向边为 `(x, y2)` 序列；当 `other_step` 为真时，反向边在相邻
/// `y2` 变化处补阶梯拐角 `(x_k, y_{k-1})`，使反向边与 `other` 的正向阶梯折线逐段逆序重合。
/// 描边设为全透明（`a: 0`）但保留正线宽：渲染器与 SVG 都不会描多边形周边封边或覆盖 `other` 线。
fn flush_band_segment(
    builder: &mut SceneBuilder,
    clip: ClipId,
    segment: &mut SmallVec<[(Point, Point); 8]>,
    other_step: bool,
    color: Color,
    count: &mut usize,
) {
    if segment.len() >= 2 {
        // 正向最多 n 个顶点，反向基础 n 个 + 最多 n-1 个拐角，预留 3n 避免频繁扩容。
        let mut points: SmallVec<[Point; 8]> = SmallVec::with_capacity(segment.len() * 3);
        for (upper, _) in segment.iter() {
            points.push(*upper);
        }
        let mut reversed = segment.iter().rev().peekable();
        while let Some(&(_, lower)) = reversed.next() {
            points.push(lower);
            if !other_step {
                continue;
            }
            if let Some(&(_, next_lower)) = reversed.peek()
                && next_lower.y != lower.y
            {
                // 反向遍历 peek 到的是左侧相邻点 (x_{k-1}, y2_{k-1})：从 (x_k, y2_k) 先竖直到
                // 拐角 (x_k, y2_{k-1})（共 x），下一迭代再到 (x_{k-1}, y2_{k-1})（共 y），恰为正向阶梯的逆序。
                points.push(Point {
                    x: lower.x,
                    y: next_lower.y,
                });
            }
        }
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Polyline {
                points,
                // 线宽保持正有限值以满足 SVG 导出检查；alpha=0 保证描边完全不可见。
                width: INDICATOR_LINE_WIDTH,
                color: Color { a: 0, ..color },
                closed: true,
                fill: Some(Color {
                    a: INDICATOR_BAND_FILL_ALPHA,
                    ..color
                }),
            },
        );
        *count += 1;
    }
    segment.clear();
}

/// 在 `values`（自身边界）与 `other_values`（`other` 边界）之间绘制闭合带状填充，
/// 并按 `Line` 语义绘制 `values` 的自身边界线，返回总图元数（边界线 + 填充多边形）。
///
/// 职责划分：
/// - 本函数只画 `values` 的边界线，不画 `other_values` 的边界线（后者由 `other` 输出项
///   按自身可见性独立绘制，避免重复或隐藏后残留）；
/// - 调用方（View）仅在 `other` 可见且数据有效时调用本函数；`other` 隐藏时应改调
///   [`build_indicator_lines_with_style`] / [`build_indicator_lines_with_blocks_and_style`]
///   传入同一 `style` 只画自身边界线，避免降级路径丢失样式覆盖。
///
/// 密集 LOD（`bar_width < INDICATOR_BAND_DENSE_BAR_WIDTH`）或坐标/价格域非法时不画填充，
/// 只画自身边界线。填充只在两条输出都有限且坐标映射有限的位置连续，否则断开当前段，
/// 段内配对点少于 2 个不画。填充基色取 `resolved_indicator_color(self_spec, style, theme)` 叠加
/// [`INDICATOR_BAND_FILL_ALPHA`] alpha（描边全透明、描边宽度字段保持 [`INDICATOR_LINE_WIDTH`]），
/// 先推填充再推边界线使边界线位于填充之上；`style.line_width` 作用于自身边界线。
/// `style` 插在 `other_spec` 之后、`theme` 之前。
/// 当 `other_spec.draw` 为 `OutputDraw::Step` 时填充的反向边按阶梯逆序展开与 `other` 阶梯线重合。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_band(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    values: &[f64],
    other_values: &[f64],
    self_spec: &OutputSpec,
    other_spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    build_indicator_band_impl(
        builder,
        viewport,
        plot,
        scale,
        values,
        other_values,
        None,
        self_spec,
        other_spec,
        style,
        theme,
    )
}

/// 与 [`build_indicator_band`] 语义相同，但自身边界线使用 `self_blocks` 做密集 LOD 精确像素列聚合加速。
///
/// `self_blocks` 只作用于 `values` 自身边界线的 `Line` 构建；填充只在非密集区生成，逐值配对即可，
/// `other_spec` 用于判断 `other` 边界是否为 `Step`（决定填充反向边是否补阶梯拐角）。
/// `style` 插在 `other_spec` 之后、`theme` 之前。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_band_with_blocks(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    values: &[f64],
    other_values: &[f64],
    self_blocks: &OutputBlocks,
    self_spec: &OutputSpec,
    other_spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    build_indicator_band_impl(
        builder,
        viewport,
        plot,
        scale,
        values,
        other_values,
        Some(self_blocks),
        self_spec,
        other_spec,
        style,
        theme,
    )
}

#[expect(clippy::too_many_arguments)]
fn build_indicator_band_impl(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    values: &[f64],
    other_values: &[f64],
    self_blocks: Option<&OutputBlocks>,
    self_spec: &OutputSpec,
    other_spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    if !plot.is_valid() || scale.validate().is_err() {
        return 0;
    }

    // 先推填充多边形、后推自身边界线：两者同为 Layer::Series 的 Polyline，稳定排序保持插入序，
    // 使半透明填充不会盖住边界线（与面积图面积填充的处理顺序一致）。
    let mut fill_count = 0usize;
    if viewport.bar_width >= INDICATOR_BAND_DENSE_BAR_WIDTH {
        let pair_len = values.len().min(other_values.len());
        let range = visible_range(viewport, plot, pair_len);
        if !range.is_empty() {
            let mapper = PriceMapper::new(scale, plot);
            let y_of = |value| mapper.as_ref().map_or(f64::NAN, |mapper| mapper.y(value));
            let clip = builder.clip(plot);
            let base_color = resolved_indicator_color(self_spec, style, theme);
            let other_step = matches!(other_spec.draw, OutputDraw::Step);
            let mut segment: SmallVec<[(Point, Point); 8]> = SmallVec::new();
            for index in range {
                let upper_value = values[index];
                let lower_value = other_values[index];
                if !upper_value.is_finite() || !lower_value.is_finite() {
                    flush_band_segment(
                        builder,
                        clip,
                        &mut segment,
                        other_step,
                        base_color,
                        &mut fill_count,
                    );
                    continue;
                }
                let x = index_to_x(viewport, index as f64, plot);
                let y1 = y_of(upper_value);
                let y2 = y_of(lower_value);
                if !x.is_finite() || !y1.is_finite() || !y2.is_finite() {
                    flush_band_segment(
                        builder,
                        clip,
                        &mut segment,
                        other_step,
                        base_color,
                        &mut fill_count,
                    );
                    continue;
                }
                segment.push((Point { x, y: y1 }, Point { x, y: y2 }));
            }
            flush_band_segment(
                builder,
                clip,
                &mut segment,
                other_step,
                base_color,
                &mut fill_count,
            );
        }
    }

    let line_count = match self_blocks {
        Some(blocks) => build_indicator_lines_with_blocks_and_style(
            builder, viewport, plot, scale, values, blocks, self_spec, style, theme,
        ),
        None => build_indicator_lines_with_style(
            builder, viewport, plot, scale, values, self_spec, style, theme,
        ),
    };
    line_count + fill_count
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
///
/// 此入口没有块摘要，极端密度下也逐值精确聚合（O(visible)）；性能敏感的调用方
/// 应使用 [`build_indicator_histogram_with_blocks`]。
#[expect(clippy::too_many_arguments)]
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
    build_indicator_histogram_impl(
        builder,
        series,
        viewport,
        plot,
        scale,
        output,
        None,
        spec,
        IndicatorOutputStyle::default(),
        theme,
    )
}

/// 与 [`build_indicator_histogram`] 语义相同，但使用 `output` 对应的
/// `OutputBlocks` 摘要做精确像素列聚合：每列只查询最后有限值（及 Volume 对应
/// 的代表 bar 下标），复杂度 O(columns + 块边界扫描)，结果与逐值路径逐位一致。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_histogram_with_blocks(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    blocks: &OutputBlocks,
    spec: &OutputSpec,
    theme: &Theme,
) -> usize {
    build_indicator_histogram_impl(
        builder,
        series,
        viewport,
        plot,
        scale,
        output,
        Some(blocks),
        spec,
        IndicatorOutputStyle::default(),
        theme,
    )
}

/// 与 [`build_indicator_histogram`] 相同，但在 `spec` 之后、`theme` 之前插入 `style`。
///
/// 仅 `style.color` 生效（固定覆盖柱色），`style.line_width` 忽略；`Volume`/`Midpoint` 在
/// `series` 越界时仍按原 `value_color` 的 `None` 语义跳过该柱。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_histogram_with_style(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    build_indicator_histogram_impl(
        builder, series, viewport, plot, scale, output, None, spec, style, theme,
    )
}

/// 与 [`build_indicator_histogram_with_style`] 相同并支持 `OutputBlocks` 摘要加速；
/// `style` 插在 `spec` 之后、`theme` 之前，其余参数顺序与 `build_indicator_histogram_with_blocks` 一致。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_histogram_with_blocks_and_style(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    blocks: &OutputBlocks,
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    build_indicator_histogram_impl(
        builder,
        series,
        viewport,
        plot,
        scale,
        output,
        Some(blocks),
        spec,
        style,
        theme,
    )
}

#[expect(clippy::too_many_arguments)]
fn build_indicator_histogram_impl(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    blocks: Option<&OutputBlocks>,
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    if !plot.is_valid() || scale.validate().is_err() || output.is_empty() {
        return 0;
    }
    let range = visible_range(viewport, plot, output.len());
    if range.is_empty() {
        return 0;
    }
    let mapper = PriceMapper::new(scale, plot);
    let y_of = |value| mapper.as_ref().map_or(f64::NAN, |mapper| mapper.y(value));
    let clip = builder.clip(plot);
    let base_y = zero_baseline(scale, plot);
    let mut count = 0usize;
    let columns_f = plot.width.ceil();

    // P12 精确块摘要列聚合：仅在提供摘要、bar_width<1 且列边界可映射时启用。
    if let Some(blocks) = blocks
        && viewport.bar_width < 1.0
        && columns_f.is_finite()
        && columns_f > 0.0
        && let Some((first_column, last_column)) =
            visible_column_bounds(viewport, plot, range.clone(), columns_f as usize)
    {
        let Some((min, max)) = blocks.min_max(output, range.clone()) else {
            return 0;
        };
        if y_of(min).is_finite() && y_of(max).is_finite() {
            let mut cursor = range.start;
            for column in first_column..last_column {
                let indices =
                    column_index_range_from(viewport, plot, range.clone(), column, &mut cursor);
                let Some((index, value)) = blocks.last_finite(output, indices) else {
                    continue;
                };
                let y = y_of(value);
                if !y.is_finite() {
                    continue;
                }
                let Some(color) = value_color(spec, value, series, output, index, theme)
                    .map(|fallback| style.color.unwrap_or(fallback))
                else {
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
    }

    if viewport.bar_width >= 1.0 {
        let width = (viewport.bar_width * HISTOGRAM_WIDTH_RATIO).max(HISTOGRAM_MIN_WIDTH);
        for index in range {
            let value = output[index];
            if !value.is_finite() {
                continue;
            }
            let y = y_of(value);
            if !y.is_finite() {
                continue;
            }
            let x = index_to_x(viewport, index as f64, plot);
            if !x.is_finite() {
                continue;
            }
            let Some(color) = value_color(spec, value, series, output, index, theme)
                .map(|fallback| style.color.unwrap_or(fallback))
            else {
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
        let y = y_of(value);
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
        let y = y_of(value);
        if !y.is_finite() {
            continue;
        }
        let Some(color) = value_color(spec, value, series, output, index, theme)
            .map(|fallback| style.color.unwrap_or(fallback))
        else {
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

/// 圆点包围盒：以 (x, y) 为中心、半径 [`INDICATOR_CIRCLE_RADIUS`] 的正方形。
fn circle_rect(center_x: f64, center_y: f64) -> Rect {
    let radius = INDICATOR_CIRCLE_RADIUS;
    Rect::new(
        center_x - radius,
        center_y - radius,
        radius * 2.0,
        radius * 2.0,
    )
}

/// 向 builder 追加一个指标圆点（圆角半径等于半边长，绘制为圆）。
fn push_circle(
    builder: &mut SceneBuilder,
    clip: ClipId,
    center_x: f64,
    center_y: f64,
    color: Color,
) {
    builder.push(
        Layer::Series,
        Some(clip),
        Prim::Quad {
            rect: circle_rect(center_x, center_y),
            color,
            corner_radius: INDICATOR_CIRCLE_RADIUS,
        },
    );
}

/// 向 builder 追加圆点输出的图元，返回实际 push 的 Quad 数。
///
/// bar_width >= 1.0 时每个有限值一个圆点；bar_width < 1.0 时按像素列聚合，每列
/// 保留最后一个有限值，圆点落在列中心 x 与该值的 y。`Midpoint` 颜色需要该下标
/// bar 的高/低点，`Rising` 颜色需要前一 bar 的原始输出值（缺失/非有限视为负无穷）。
/// 颜色解析失败或 y 非有限的点跳过。所有圆点使用 `Layer::Series`、clip=plot。
///
/// 此入口没有块摘要，极端密度下也逐值精确聚合（O(visible)）；性能敏感的调用方
/// 应使用 [`build_indicator_circles_with_blocks`]。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_circles(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    spec: &OutputSpec,
    theme: &Theme,
) -> usize {
    build_indicator_circles_impl(
        builder,
        series,
        viewport,
        plot,
        scale,
        output,
        None,
        spec,
        IndicatorOutputStyle::default(),
        theme,
    )
}

/// 与 [`build_indicator_circles`] 语义相同，但使用 `output` 对应的 `OutputBlocks`
/// 摘要做精确像素列聚合（每列取最后一个有限值及其下标），复杂度
/// O(columns + 块边界扫描)，结果与逐值路径逐位一致。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_circles_with_blocks(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    blocks: &OutputBlocks,
    spec: &OutputSpec,
    theme: &Theme,
) -> usize {
    build_indicator_circles_impl(
        builder,
        series,
        viewport,
        plot,
        scale,
        output,
        Some(blocks),
        spec,
        IndicatorOutputStyle::default(),
        theme,
    )
}

/// 与 [`build_indicator_circles`] 相同，但在 `spec` 之后、`theme` 之前插入 `style`。
///
/// 仅 `style.color` 生效（固定覆盖圆点色），`style.line_width` 忽略；`Volume`/`Midpoint` 在
/// `series` 越界时仍跳过该点。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_circles_with_style(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    build_indicator_circles_impl(
        builder, series, viewport, plot, scale, output, None, spec, style, theme,
    )
}

/// 与 [`build_indicator_circles_with_style`] 相同并支持 `OutputBlocks` 摘要加速；
/// `style` 插在 `spec` 之后、`theme` 之前。
#[expect(clippy::too_many_arguments)]
pub fn build_indicator_circles_with_blocks_and_style(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    blocks: &OutputBlocks,
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    build_indicator_circles_impl(
        builder,
        series,
        viewport,
        plot,
        scale,
        output,
        Some(blocks),
        spec,
        style,
        theme,
    )
}

#[expect(clippy::too_many_arguments)]
fn build_indicator_circles_impl(
    builder: &mut SceneBuilder,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    output: &[f64],
    blocks: Option<&OutputBlocks>,
    spec: &OutputSpec,
    style: IndicatorOutputStyle,
    theme: &Theme,
) -> usize {
    if !plot.is_valid() || scale.validate().is_err() || output.is_empty() {
        return 0;
    }
    let range = visible_range(viewport, plot, output.len());
    if range.is_empty() {
        return 0;
    }
    let mapper = PriceMapper::new(scale, plot);
    let y_of = |value| mapper.as_ref().map_or(f64::NAN, |mapper| mapper.y(value));
    let clip = builder.clip(plot);
    let mut count = 0usize;
    let columns_f = plot.width.ceil();

    // 精确块摘要列聚合：仅在提供摘要、bar_width<1 且列边界可映射时启用。
    if let Some(blocks) = blocks
        && viewport.bar_width < 1.0
        && columns_f.is_finite()
        && columns_f > 0.0
        && let Some((first_column, last_column)) =
            visible_column_bounds(viewport, plot, range.clone(), columns_f as usize)
    {
        let Some((min, max)) = blocks.min_max(output, range.clone()) else {
            return 0;
        };
        if y_of(min).is_finite() && y_of(max).is_finite() {
            let mut cursor = range.start;
            for column in first_column..last_column {
                let indices =
                    column_index_range_from(viewport, plot, range.clone(), column, &mut cursor);
                let Some((index, value)) = blocks.last_finite(output, indices) else {
                    continue;
                };
                let y = y_of(value);
                if !y.is_finite() {
                    continue;
                }
                let Some(color) = value_color(spec, value, series, output, index, theme)
                    .map(|fallback| style.color.unwrap_or(fallback))
                else {
                    continue;
                };
                let center_x = plot.left() + column as f64 + 0.5;
                push_circle(builder, clip, center_x, y, color);
                count += 1;
            }
            return count;
        }
    }

    if viewport.bar_width >= 1.0 {
        for index in range {
            let value = output[index];
            if !value.is_finite() {
                continue;
            }
            let y = y_of(value);
            if !y.is_finite() {
                continue;
            }
            let x = index_to_x(viewport, index as f64, plot);
            if !x.is_finite() {
                continue;
            }
            let Some(color) = value_color(spec, value, series, output, index, theme)
                .map(|fallback| style.color.unwrap_or(fallback))
            else {
                continue;
            };
            push_circle(builder, clip, x, y, color);
            count += 1;
        }
        return count;
    }

    // 像素列 LOD：每列只保留遍历顺序中最后一个有限值及其 bar 下标。
    let mut buckets: BTreeMap<usize, (usize, f64)> = BTreeMap::new();
    for index in range {
        let value = output[index];
        if !value.is_finite() {
            continue;
        }
        let y = y_of(value);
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
        let y = y_of(value);
        if !y.is_finite() {
            continue;
        }
        let Some(color) = value_color(spec, value, series, output, index, theme)
            .map(|fallback| style.color.unwrap_or(fallback))
        else {
            continue;
        };
        let center_x = plot.left() + column as f64 + 0.5;
        push_circle(builder, clip, center_x, y, color);
        count += 1;
    }
    count
}

#[cfg(test)]
mod block_lod_tests {
    use super::*;
    use crate::data::{Bar, Period};
    use crate::indicator::{OutputDraw, OutputId};

    fn linear(min: f64, max: f64) -> PriceScale {
        PriceScale {
            reverse: false,
            mode: crate::scale::PriceScaleMode::Linear,
            min,
            max,
            top_pad_ratio: 0.0,
            bottom_pad_ratio: 0.0,
            reference_price: None,
        }
    }

    fn log_scale(min: f64, max: f64) -> PriceScale {
        PriceScale {
            reverse: false,
            mode: crate::scale::PriceScaleMode::Log,
            min,
            max,
            top_pad_ratio: 0.0,
            bottom_pad_ratio: 0.0,
            reference_price: None,
        }
    }

    fn line_spec(color: OutputColor) -> OutputSpec {
        OutputSpec {
            id: OutputId(0),
            name: "T".into(),
            draw: OutputDraw::Line,
            color,
        }
    }

    fn hist_spec(color: OutputColor) -> OutputSpec {
        OutputSpec {
            id: OutputId(0),
            name: "H".into(),
            draw: OutputDraw::Histogram,
            color,
        }
    }

    fn viewport(right: f64, bar_width: f64) -> Viewport {
        Viewport {
            right,
            bar_width,
            right_padding_ratio: 0.08,
        }
    }

    fn bars(n: usize) -> Vec<Bar> {
        (0..n)
            .map(|i| {
                let open = 100.0 + (i % 31) as f64;
                let close = if i % 2 == 0 { open + 1.0 } else { open - 1.0 };
                Bar {
                    ts: 1_700_000_000_000 + i as i64 * 60_000,
                    open,
                    high: open.max(close) + 0.5,
                    low: open.min(close) - 0.5,
                    close,
                    volume: 10.0 + i as f64,
                }
            })
            .collect()
    }

    fn fixture_series(n: usize) -> Series {
        Series::from_closed("TEST", Period::Min1, bars(n)).expect("valid fixture")
    }

    /// 确定性输出：0 全有限；1 稀疏 NaN/Inf（含块边界）；2 全非有限；
    /// 3 Log 非法域（含 0/负数）；4 有限/NaN 长交替；5 正值小范围。
    fn output(len: usize, kind: u8) -> Vec<f64> {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as f64
        };
        let mut values: Vec<f64> = (0..len)
            .map(|_| {
                if kind == 5 {
                    1.0 + next() % 9900.0 / 100.0
                } else {
                    -100.0 + next() % 130_001.0 / 100.0
                }
            })
            .collect();
        match kind {
            1 => {
                for (i, value) in values.iter_mut().enumerate() {
                    if i % 97 == 0 {
                        *value = f64::NAN;
                    } else if i % 313 == 7 {
                        *value = f64::INFINITY;
                    } else if i % 521 == 13 {
                        *value = f64::NEG_INFINITY;
                    }
                }
                for i in (63..len).step_by(64) {
                    values[i] = if (i / 64) % 2 == 0 {
                        f64::NAN
                    } else {
                        f64::INFINITY
                    };
                    if i + 1 < len {
                        values[i + 1] = f64::NEG_INFINITY;
                    }
                }
            }
            2 => {
                for (i, value) in values.iter_mut().enumerate() {
                    *value = if i % 7 == 0 {
                        f64::INFINITY
                    } else {
                        f64::NEG_INFINITY
                    };
                }
            }
            3 => {
                for (i, value) in values.iter_mut().enumerate() {
                    if i % 11 == 0 {
                        *value = -5.0;
                    } else if i % 17 == 0 {
                        *value = 0.0;
                    }
                }
            }
            4 => {
                for (i, value) in values.iter_mut().enumerate() {
                    if (i / 97) % 2 == 1 {
                        *value = f64::NAN;
                    }
                }
            }
            _ => {}
        }
        values
    }

    fn assert_line_same(
        output: &[f64],
        blocks: &OutputBlocks,
        viewport: &Viewport,
        plot: Rect,
        scale: &PriceScale,
        spec: &OutputSpec,
    ) {
        let theme = Theme::dark();
        let mut exact_builder = SceneBuilder::new();
        let exact_count = build_indicator_lines(
            &mut exact_builder,
            viewport,
            plot,
            scale,
            output,
            spec,
            &theme,
        );
        let exact_scene = exact_builder.finish();
        let mut block_builder = SceneBuilder::new();
        let block_count = build_indicator_lines_with_blocks(
            &mut block_builder,
            viewport,
            plot,
            scale,
            output,
            blocks,
            spec,
            &theme,
        );
        let block_scene = block_builder.finish();
        assert_eq!(exact_count, block_count, "line primitive count");
        assert_eq!(exact_scene, block_scene, "line scene must match exactly");
    }

    fn assert_hist_same(
        series: &Series,
        output: &[f64],
        blocks: &OutputBlocks,
        viewport: &Viewport,
        plot: Rect,
        scale: &PriceScale,
        spec: &OutputSpec,
    ) {
        let theme = Theme::dark();
        let mut exact_builder = SceneBuilder::new();
        let exact_count = build_indicator_histogram(
            &mut exact_builder,
            series,
            viewport,
            plot,
            scale,
            output,
            spec,
            &theme,
        );
        let exact_scene = exact_builder.finish();
        let mut block_builder = SceneBuilder::new();
        let block_count = build_indicator_histogram_with_blocks(
            &mut block_builder,
            series,
            viewport,
            plot,
            scale,
            output,
            blocks,
            spec,
            &theme,
        );
        let block_scene = block_builder.finish();
        assert_eq!(exact_count, block_count, "histogram primitive count");
        assert_eq!(
            exact_scene, block_scene,
            "histogram scene must match exactly"
        );
    }

    #[test]
    fn block_line_lod_matches_scalar_exact_across_dense_and_moderate_variants() {
        let plot = Rect::new(0.0, 0.0, 200.0, 120.0);
        let scale = linear(-100.0, 1200.0);
        let theme = Theme::dark();
        let spec = line_spec(OutputColor::Palette(3));
        let len = 65_536;
        for &(right, bar_width) in &[
            (len as f64, 0.003),
            (len as f64 - 137.0, 0.003),
            (len as f64, 0.25),
            (50_000.0, 0.25),
            (len as f64, 0.999),
            (len as f64, 1.0),
            (len as f64, 3.7),
        ] {
            let viewport = viewport(right, bar_width);
            for kind in [0u8, 1, 2, 4] {
                let values = output(len, kind);
                let mut blocks = OutputBlocks::new();
                // 留 64 个尾元素未摘要（forming/尚未 refresh），强制尾部逐值扫描。
                blocks.refresh(&values, len - 37);
                assert!(blocks.covered_len() < len);
                assert_line_same(&values, &blocks, &viewport, plot, &scale, &spec);
            }
        }

        // Log 域：非法非正值触发逐值回退；全正值走摘要路径，逐位一致。
        let log = log_scale(1.0, 200.0);
        let len = 5_000;
        for kind in [3u8, 5] {
            let values = output(len, kind);
            let mut blocks = OutputBlocks::new();
            blocks.refresh(&values, len - 13);
            let vp = viewport(len as f64, 0.01);
            assert_line_same(
                &values,
                &blocks,
                &vp,
                plot,
                &log,
                &line_spec(OutputColor::Palette(0)),
            );
        }
        let _ = theme;
    }

    #[test]
    fn block_step_lod_matches_scalar_and_log_fallback() {
        let plot = Rect::new(0.0, 0.0, 137.5, 120.0);
        let linear = linear(-100.0, 1200.0);
        let log = log_scale(1.0, 200.0);
        let len = 8_192;
        for &(right, bar_width) in &[
            (len as f64, 0.03),
            (len as f64 - 53.0, 0.2),
            (len as f64, 0.999),
            (len as f64, 1.0),
        ] {
            let vp = viewport(right, bar_width);
            for kind in [0u8, 1, 2, 4, 3, 5] {
                let values = output(len, kind);
                let mut blocks = OutputBlocks::new();
                blocks.refresh(&values, len - 45);
                let spec = OutputSpec {
                    id: OutputId(0),
                    name: "ST".into(),
                    draw: OutputDraw::Step,
                    color: OutputColor::Palette(4),
                };
                for scale in [&linear, &log] {
                    let theme = Theme::dark();
                    let mut exact_builder = SceneBuilder::new();
                    let exact_count = build_indicator_step(
                        &mut exact_builder,
                        &vp,
                        plot,
                        scale,
                        &values,
                        &spec,
                        IndicatorOutputStyle::default(),
                        &theme,
                    );
                    let exact_scene = exact_builder.finish();
                    let mut block_builder = SceneBuilder::new();
                    let block_count = build_indicator_step_with_blocks(
                        &mut block_builder,
                        &vp,
                        plot,
                        scale,
                        &values,
                        &blocks,
                        &spec,
                        IndicatorOutputStyle::default(),
                        &theme,
                    );
                    let block_scene = block_builder.finish();
                    assert_eq!(exact_count, block_count);
                    assert_eq!(exact_scene, block_scene);
                }
            }
        }
    }

    #[test]
    fn block_line_lod_uses_mutated_uncovered_tail() {
        let plot = Rect::new(0.0, 0.0, 200.0, 120.0);
        let scale = linear(-100.0, 1200.0);
        let spec = line_spec(OutputColor::Palette(1));
        let len = 5_000;
        let mut values = output(len, 0);
        let mut blocks = OutputBlocks::new();
        blocks.refresh(&values, 4_096);
        assert_eq!(blocks.covered_len(), 4_096);
        // 只摘要前 4096 元素后改尾部（forming 行的典型行为）：尾部不能使用陈旧摘要。
        let tail = output(len, 1);
        values[4_096..].copy_from_slice(&tail[4_096..]);
        values[4_500] = f64::NAN;
        values[4_499] = -75.0;
        assert_line_same(
            &values,
            &blocks,
            &viewport(len as f64, 0.01),
            plot,
            &scale,
            &spec,
        );
    }

    #[test]
    fn block_histogram_lod_matches_scalar_exact_across_colors_and_variants() {
        let plot = Rect::new(0.0, 0.0, 137.5, 120.0);
        let scale = linear(-100.0, 1200.0);
        let len = 8_192;
        let series = fixture_series(len);
        for &(right, bar_width) in &[
            (len as f64, 0.05),
            (len as f64, 0.2),
            (5_000.0, 0.05),
            (len as f64, 0.999),
            (len as f64, 1.0),
        ] {
            let viewport = viewport(right, bar_width);
            for kind in [0u8, 1, 2, 4, 5] {
                let values = output(len, kind);
                let mut blocks = OutputBlocks::new();
                blocks.refresh(&values, len - 45);
                assert!(blocks.covered_len() < len);
                for spec in [
                    hist_spec(OutputColor::Palette(5)),
                    hist_spec(OutputColor::Sign),
                    hist_spec(OutputColor::Volume),
                ] {
                    assert_hist_same(&series, &values, &blocks, &viewport, plot, &scale, &spec);
                }
            }
        }

        // Log 非法域回退 + 全正值摘要路径。
        let log = log_scale(1.0, 200.0);
        let len = 5_000;
        let series = fixture_series(len);
        for kind in [3u8, 5] {
            let values = output(len, kind);
            let mut blocks = OutputBlocks::new();
            blocks.refresh(&values, len - 13);
            let vp = viewport(len as f64, 0.05);
            for spec in [
                hist_spec(OutputColor::Palette(0)),
                hist_spec(OutputColor::Sign),
                hist_spec(OutputColor::Volume),
            ] {
                assert_hist_same(&series, &values, &blocks, &vp, plot, &log, &spec);
            }
        }

        // 输出比 series 长：Volume 颜色在越界代表 bar 时跳过，不能错误回退到更早 bar。
        let mut values = output(len + 7, 0);
        values[len + 6] = 500.0;
        let mut blocks = OutputBlocks::new();
        blocks.refresh(&values, values.len() - 3);
        assert_hist_same(
            &series,
            &values,
            &blocks,
            &viewport(values.len() as f64, 0.05),
            plot,
            &scale,
            &hist_spec(OutputColor::Volume),
        );
    }

    #[test]
    fn block_lod_handles_invalid_inputs_and_empty_blocks() {
        let theme = Theme::dark();
        let plot = Rect::new(0.0, 0.0, 10.0, 100.0);
        let scale = linear(0.0, 100.0);
        let values = vec![1.0; 128];
        let mut blocks = OutputBlocks::new();
        blocks.refresh(&values, 0);
        assert_eq!(blocks.covered_len(), 0);
        for (vp, a_plot, a_scale, output, expected) in [
            (viewport(128.0, 0.05), plot, scale, &values[..], 1),
            (
                viewport(128.0, 0.05),
                Rect::new(0.0, 0.0, 0.0, 100.0),
                scale,
                &values[..],
                0,
            ),
            (
                viewport(128.0, 0.05),
                plot,
                linear(10.0, 10.0),
                &values[..],
                0,
            ),
            (viewport(128.0, 0.0), plot, scale, &values[..], 0),
            (viewport(128.0, 0.05), plot, scale, &[f64::NAN][..], 0),
        ] {
            let mut b = SceneBuilder::new();
            let c = build_indicator_lines_with_blocks(
                &mut b,
                &vp,
                a_plot,
                &a_scale,
                output,
                &blocks,
                &line_spec(OutputColor::Palette(0)),
                &theme,
            );
            assert_eq!(c, expected);
        }
    }

    #[test]
    fn cursor_column_ranges_match_naive_floor_mapping() {
        let plot = Rect::new(3.5, -2.0, 137.5, 120.0);
        let columns = plot.width.ceil() as usize;
        for (right, bar_width) in [
            (8_000.0, 0.05),
            (4_321.25, 0.05),
            (8_000.0, 0.2),
            (8_000.0, 0.999),
            (8_000.0, 3.7),
        ] {
            let vp = viewport(right, bar_width);
            for len in [8_000usize, 5_137, 1_000] {
                let range = visible_range(&vp, plot, len);
                if range.is_empty() {
                    continue;
                }
                let Some((first_column, last_column)) =
                    visible_column_bounds(&vp, plot, range.clone(), columns)
                else {
                    continue;
                };
                let mut cursor = range.start;
                for column in first_column..last_column {
                    let actual: Vec<usize> =
                        column_index_range_from(&vp, plot, range.clone(), column, &mut cursor)
                            .collect();
                    let expected: Vec<usize> = range
                        .clone()
                        .filter(|&index| {
                            let x = index_to_x(&vp, index as f64, plot);
                            let at = (x - plot.left()).floor();
                            at.is_finite()
                                && at >= 0.0
                                && at < columns as f64
                                && at as usize == column
                        })
                        .collect();
                    assert_eq!(
                        actual, expected,
                        "column {column} right={right} bw={bar_width} len={len}"
                    );
                }
            }
        }
    }

    fn circle_spec(color: OutputColor) -> OutputSpec {
        OutputSpec {
            id: OutputId(0),
            name: "C".into(),
            draw: OutputDraw::Circle,
            color,
        }
    }

    fn assert_circle_same(
        series: &Series,
        output: &[f64],
        blocks: &OutputBlocks,
        viewport: &Viewport,
        plot: Rect,
        scale: &PriceScale,
        spec: &OutputSpec,
    ) {
        let theme = Theme::dark();
        let mut exact_builder = SceneBuilder::new();
        let exact_count = build_indicator_circles(
            &mut exact_builder,
            series,
            viewport,
            plot,
            scale,
            output,
            spec,
            &theme,
        );
        let exact_scene = exact_builder.finish();
        let mut block_builder = SceneBuilder::new();
        let block_count = build_indicator_circles_with_blocks(
            &mut block_builder,
            series,
            viewport,
            plot,
            scale,
            output,
            blocks,
            spec,
            &theme,
        );
        let block_scene = block_builder.finish();
        assert_eq!(exact_count, block_count, "circle primitive count");
        assert_eq!(exact_scene, block_scene, "circle scene must match exactly");
    }

    #[test]
    fn block_circle_lod_matches_scalar_exact_across_colors_and_variants() {
        let plot = Rect::new(0.0, 0.0, 137.5, 120.0);
        let scale = linear(-100.0, 1200.0);
        let len = 8_192;
        let series = fixture_series(len);
        for &(right, bar_width) in &[
            (len as f64, 0.05),
            (len as f64, 0.2),
            (5_000.0, 0.05),
            (len as f64, 0.999),
            (len as f64, 1.0),
            (len as f64, 3.7),
        ] {
            let viewport = viewport(right, bar_width);
            for kind in [0u8, 1, 2, 4, 5] {
                let values = output(len, kind);
                let mut blocks = OutputBlocks::new();
                blocks.refresh(&values, len - 45);
                assert!(blocks.covered_len() < len);
                for spec in [
                    circle_spec(OutputColor::Palette(5)),
                    circle_spec(OutputColor::Sign),
                    circle_spec(OutputColor::Volume),
                    circle_spec(OutputColor::Midpoint),
                    circle_spec(OutputColor::Rising),
                ] {
                    assert_circle_same(&series, &values, &blocks, &viewport, plot, &scale, &spec);
                }
            }
        }

        let log = log_scale(1.0, 200.0);
        let len = 5_000;
        let series = fixture_series(len);
        for kind in [3u8, 5] {
            let values = output(len, kind);
            let mut blocks = OutputBlocks::new();
            blocks.refresh(&values, len - 13);
            let vp = viewport(len as f64, 0.05);
            for spec in [
                circle_spec(OutputColor::Palette(0)),
                circle_spec(OutputColor::Midpoint),
                circle_spec(OutputColor::Rising),
            ] {
                assert_circle_same(&series, &values, &blocks, &vp, plot, &log, &spec);
            }
        }
    }

    #[test]
    fn circle_scene_uses_rounded_quads_and_midpoint_colors() {
        let len = 20;
        let series = fixture_series(len);
        let plot = Rect::new(10.0, 15.0, 400.0, 200.0);
        let scale = linear(0.0, 200.0);
        let theme = Theme::dark();
        let values: Vec<f64> = (0..len)
            .map(|i| {
                if i == 3 || i == 10 {
                    f64::NAN
                } else {
                    30.0 + i as f64 * 8.0
                }
            })
            .collect();
        let vp = viewport(len as f64, 6.0);
        let spec = circle_spec(OutputColor::Midpoint);
        let mut builder = SceneBuilder::new();
        let count = build_indicator_circles(
            &mut builder,
            &series,
            &vp,
            plot,
            &scale,
            &values,
            &spec,
            &theme,
        );
        let scene = builder.finish();
        let expected_indices: Vec<usize> = (0..len)
            .filter(|index| values[*index].is_finite())
            .collect();
        assert_eq!(count, expected_indices.len());
        let quads: Vec<(Rect, Color, f64)> = scene
            .prims
            .iter()
            .filter_map(|sp| match &sp.prim {
                Prim::Quad {
                    rect,
                    color,
                    corner_radius,
                } => Some((*rect, *color, *corner_radius)),
                _ => None,
            })
            .collect();
        assert_eq!(quads.len(), count);
        let radius = INDICATOR_CIRCLE_RADIUS;
        for (slot, index) in expected_indices.iter().enumerate() {
            let value = values[*index];
            let (rect, color, corner_radius) = quads[slot];
            let center_x = index_to_x(&vp, *index as f64, plot);
            let center_y = price_to_y(&scale, value, plot);
            assert_eq!(corner_radius, radius);
            assert!((rect.width - radius * 2.0).abs() < 1e-12);
            assert!((rect.height - radius * 2.0).abs() < 1e-12);
            assert!((rect.left() + rect.width / 2.0 - center_x).abs() < 1e-12);
            assert!((rect.top() + rect.height / 2.0 - center_y).abs() < 1e-12);
            let bar = series.get(*index).expect("bar exists");
            let midpoint = (bar.high + bar.low) / 2.0;
            let expected = if value < midpoint {
                theme.up
            } else {
                theme.down
            };
            assert_eq!(color, expected, "index {index}");
        }
        // 隐藏实现细节：中点两侧的圆点确实出现不同颜色。
        assert!(quads.iter().any(|(_, color, _)| *color == theme.up));
        assert!(quads.iter().any(|(_, color, _)| *color == theme.down));
    }

    #[test]
    fn rising_histogram_uses_previous_value_colors_and_zero_baseline() {
        let len = 9;
        let series = fixture_series(len);
        let values = vec![2.0, 4.0, 4.0, 1.0, -3.0, -1.0, f64::NAN, 5.0, 5.0];
        let plot = Rect::new(0.0, 0.0, 300.0, 200.0);
        let scale = linear(-10.0, 10.0);
        let theme = Theme::dark();
        let vp = viewport(len as f64, 5.0);
        let spec = OutputSpec {
            id: OutputId(0),
            name: "AO".into(),
            draw: OutputDraw::Histogram,
            color: OutputColor::Rising,
        };
        let mut builder = SceneBuilder::new();
        let count = build_indicator_histogram(
            &mut builder,
            &series,
            &vp,
            plot,
            &scale,
            &values,
            &spec,
            &theme,
        );
        let scene = builder.finish();
        let expected_indices = [0usize, 1, 2, 3, 4, 5, 7, 8];
        assert_eq!(count, expected_indices.len());
        let quads: Vec<(Rect, Color)> = scene
            .prims
            .iter()
            .filter_map(|sp| match &sp.prim {
                Prim::Quad { rect, color, .. } => Some((*rect, *color)),
                _ => None,
            })
            .collect();
        let base_y = price_to_y(&scale, 0.0, plot).clamp(plot.top(), plot.bottom());
        for (slot, index) in expected_indices.iter().enumerate() {
            let value = values[*index];
            let previous = if *index > 0 {
                output_previous(&values, *index)
            } else {
                f64::NEG_INFINITY
            };
            let expected = if value > previous {
                theme.up
            } else {
                theme.down
            };
            let (rect, color) = quads[slot];
            assert_eq!(color, expected, "index {index}");
            let value_y = price_to_y(&scale, value, plot);
            let top = value_y.min(base_y);
            let bottom = value_y.max(base_y);
            assert!((rect.top() - top).abs() < 1e-12, "index {index} top");
            assert!(
                (rect.bottom() - bottom).abs() < 1e-12,
                "index {index} bottom"
            );
        }
        // 相等与下跌都按 down 着色；首个有限值（前值为 NaN）按 up。
        assert_eq!(quads[0].1, theme.up);
        assert_eq!(quads[2].1, theme.down);
        assert_eq!(quads[6].1, theme.up);
        assert_eq!(quads[7].1, theme.down);
    }

    fn output_previous(output: &[f64], index: usize) -> f64 {
        match output.get(index - 1).copied() {
            Some(previous) if previous.is_finite() => previous,
            _ => f64::NEG_INFINITY,
        }
    }
}
