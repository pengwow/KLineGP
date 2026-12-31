//! 标记锚点解析、形状几何、多 pane 归属与同侧避让布局。
//!
//! 所有输入坐标均为 scene-local 逻辑 px；每个标记只使用所属 pane 的 plot 与主轴
//! `PriceScale`。输出按生效布局 pane 顺序、再按各 pane 宿主列表顺序排列的最终形状
//! 矩形，供绘制与命中共同使用，并产出守恒的 [`MarkerLayoutStats`]。

use crate::axis_scale::{AxisScale, PaneAxisScales};
use crate::data::Series;
use crate::geometry::{Point, Rect};
use crate::layout::{PaneId, PaneLayout, SolvedLayout, YAxisId};
use crate::overlay::OverlayColor;
use crate::overlay::text::text_width;
use crate::scale::{PriceScale, Viewport, index_to_x, price_to_y, x_to_index};
use crate::scene::{
    TOOLTIP_EDGE_MARGIN, TOOLTIP_GAP, TOOLTIP_LINE_HEIGHT, TOOLTIP_PAD_X, TOOLTIP_PAD_Y,
};

use super::{
    ChartMarker, MARKER_ANCHOR_GAP, MARKER_BUBBLE_HEIGHT, MARKER_BUBBLE_PAD_X, MARKER_DOT_DIAMETER,
    MARKER_EDGE_MARGIN, MARKER_FLAG_HEIGHT, MARKER_FLAG_PAD_X, MARKER_FONT_SIZE,
    MARKER_LABEL_MAX_CHARS, MARKER_STACK_GAP, MarkerAnchor, MarkerId, MarkerShape, MarkerSide,
};

/// 最终布局成功的一个标记形状。
#[derive(Clone, Debug, PartialEq)]
pub struct MarkerBubbleLayout {
    /// 宿主指定的标记 id。
    pub id: MarkerId,
    /// 标记所属 pane。
    pub pane: PaneId,
    /// 标记形状。
    pub shape: MarkerShape,
    /// 锚点投影（bar 中心 + high/low，或 Point 的连续映射结果）。
    pub anchor: Point,
    /// 已做水平 clamp 与同侧避让后的形状矩形（也是命中矩形）；
    /// Dot 为以锚点投影为中心的 8×8 包围盒。
    pub bubble_rect: Rect,
    /// 引线/短杆从锚点连到形状矩形的最近点；Dot 无引线，等于锚点。
    pub leader_end: Point,
    /// 标记颜色（主题调色板下标或自定义 RGBA）。
    pub color: OverlayColor,
}

fn anchor_time(anchor: &MarkerAnchor) -> f64 {
    match *anchor {
        MarkerAnchor::Bar { time_ms, .. } | MarkerAnchor::Point { time_ms, .. } => time_ms,
    }
}

fn point_in_plot(plot: Rect, point: Point) -> bool {
    point.x.is_finite()
        && point.y.is_finite()
        && point.x >= plot.left()
        && point.x <= plot.right()
        && point.y >= plot.top()
        && point.y <= plot.bottom()
}

fn rect_inside(outer: Rect, rect: Rect) -> bool {
    rect.x.is_finite()
        && rect.y.is_finite()
        && rect.width.is_finite()
        && rect.height.is_finite()
        && rect.left() >= outer.left()
        && rect.right() <= outer.right()
        && rect.top() >= outer.top()
        && rect.bottom() <= outer.bottom()
}

fn rects_intersect(a: Rect, b: Rect) -> bool {
    a.left() < b.right() && b.left() < a.right() && a.top() < b.bottom() && b.top() < a.bottom()
}

fn exact_bar_index(series: &Series, time_ms: f64) -> Option<usize> {
    if !time_ms.is_finite() {
        return None;
    }
    let mut low = 0usize;
    let mut high = series.len();
    while low < high {
        let mid = low + (high - low) / 2;
        let ts = series.get(mid)?.ts as f64;
        if ts < time_ms {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    let bar = series.get(low)?;
    (bar.ts as f64 == time_ms).then_some(low)
}

/// 锚点解析失败原因；分类优先级：missing_bar → non_finite_anchor → outside_plot。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AnchorFailure {
    MissingBar,
    NonFinite,
    OutsidePlot,
}

fn anchor_side(anchor: &MarkerAnchor) -> MarkerSide {
    match *anchor {
        MarkerAnchor::Bar { side, .. } | MarkerAnchor::Point { side, .. } => side,
    }
}

fn anchor_failure_reason(failure: AnchorFailure) -> SkipReason {
    match failure {
        AnchorFailure::MissingBar => SkipReason::MissingBar,
        AnchorFailure::NonFinite => SkipReason::NonFiniteAnchor,
        AnchorFailure::OutsidePlot => SkipReason::OutsidePlot,
    }
}

fn resolve_anchor_checked(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    anchor: &MarkerAnchor,
) -> Result<Point, AnchorFailure> {
    let (x, price) = match *anchor {
        MarkerAnchor::Bar { time_ms, side } => {
            // 非有限时间没有精确 bar，按优先级先归入 missing_bar。
            let Some(index) = exact_bar_index(series, time_ms) else {
                return Err(AnchorFailure::MissingBar);
            };
            let Some(bar) = series.get(index) else {
                return Err(AnchorFailure::MissingBar);
            };
            let price = match side {
                MarkerSide::Above => bar.high,
                MarkerSide::Below => bar.low,
            };
            (index_to_x(viewport, index as f64, plot), price)
        }
        MarkerAnchor::Point { time_ms, price, .. } => {
            if !time_ms.is_finite() {
                return Err(AnchorFailure::NonFinite);
            }
            let Some(index) = series.time_to_float_index(time_ms) else {
                return Err(AnchorFailure::NonFinite);
            };
            (index_to_x(viewport, index, plot), price)
        }
    };
    if !x.is_finite() {
        return Err(AnchorFailure::NonFinite);
    }
    let y = price_to_y(price_scale, price, plot);
    if !y.is_finite() {
        return Err(AnchorFailure::NonFinite);
    }
    let point = Point { x, y };
    if !point_in_plot(plot, point) {
        return Err(AnchorFailure::OutsidePlot);
    }
    Ok(point)
}

/// 预筛选排除的标记仍需按同一优先级归类；其锚点不可能落在 plot 内，
/// 否则视为 outside_plot（预筛选对合法单调序列是保守的）。
fn classify_filtered_anchor(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    anchor: &MarkerAnchor,
) -> SkipReason {
    match resolve_anchor_checked(series, viewport, plot, price_scale, anchor) {
        Err(failure) => anchor_failure_reason(failure),
        Ok(_) => SkipReason::OutsidePlot,
    }
}

fn inner_plot(plot: Rect) -> Rect {
    Rect::new(
        plot.left() + MARKER_EDGE_MARGIN,
        plot.top() + MARKER_EDGE_MARGIN,
        plot.width - 2.0 * MARKER_EDGE_MARGIN,
        plot.height - 2.0 * MARKER_EDGE_MARGIN,
    )
}

fn shape_height(shape: MarkerShape) -> f64 {
    match shape {
        MarkerShape::Bubble => MARKER_BUBBLE_HEIGHT,
        MarkerShape::Flag => MARKER_FLAG_HEIGHT,
        MarkerShape::Dot => MARKER_DOT_DIAMETER,
    }
}

fn shape_width(shape: MarkerShape, label: &str) -> f64 {
    match shape {
        MarkerShape::Bubble => text_width(label) + 2.0 * MARKER_BUBBLE_PAD_X,
        MarkerShape::Flag => text_width(label) + 2.0 * MARKER_FLAG_PAD_X,
        MarkerShape::Dot => MARKER_DOT_DIAMETER,
    }
}

fn visible_time_window(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    max_bubble_width: f64,
) -> Option<(f64, f64)> {
    // 单根 bar 的 float_index_to_time 恒为首 bar 时间，无法反推可见时间窗；
    // 而 time_to_float_index 对任意有限时间都映射到 0，故跳过时间预筛选。
    if series.len() <= 1 {
        return None;
    }
    let left_x = plot.left() - max_bubble_width;
    let right_x = plot.right() + max_bubble_width;
    let left_index = x_to_index(viewport, left_x, plot);
    let right_index = x_to_index(viewport, right_x, plot);
    let left_time = series.float_index_to_time(left_index)?;
    let right_time = series.float_index_to_time(right_index)?;
    (left_time.is_finite() && right_time.is_finite() && left_time <= right_time)
        .then_some((left_time, right_time))
}

fn sort_time_indices(by_time: &mut [(f64, usize)]) {
    by_time.sort_by(|left, right| {
        left.0
            .total_cmp(&right.0)
            .then_with(|| left.1.cmp(&right.1))
    });
}

fn sorted_host_indices(indices: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut sorted: Vec<usize> = indices.collect();
    sorted.sort_unstable();
    sorted
}

fn candidate_indices_from_times(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    mut by_time: Vec<(f64, usize)>,
) -> Vec<usize> {
    sort_time_indices(&mut by_time);
    let max_bubble_width =
        MARKER_FONT_SIZE * MARKER_LABEL_MAX_CHARS as f64 + 2.0 * MARKER_BUBBLE_PAD_X;
    let Some((left_time, right_time)) =
        visible_time_window(series, viewport, plot, max_bubble_width)
    else {
        return sorted_host_indices(by_time.iter().map(|&(_, index)| index));
    };
    let start = by_time.partition_point(|(time, _)| *time < left_time);
    let end = by_time.partition_point(|(time, _)| *time <= right_time);
    sorted_host_indices(by_time[start..end].iter().map(|&(_, index)| index))
}

/// 按锚点时间排序后二分找出可能落在可见区（含最大气泡宽度余量）的宿主下标，
/// 再恢复宿主顺序。这里只做候选裁剪，不含命中/锚点是否合法的判定。
#[cfg(test)]
fn visible_candidate_indices(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    markers: &[ChartMarker],
) -> Vec<usize> {
    let by_time = markers
        .iter()
        .enumerate()
        .filter_map(|(index, marker)| {
            let time = anchor_time(&marker.anchor);
            time.is_finite().then_some((time, index))
        })
        .collect();
    candidate_indices_from_times(series, viewport, plot, by_time)
}

fn candidate_indices_for_pane(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    markers: &[ChartMarker],
    pane: PaneId,
) -> Vec<usize> {
    let by_time = markers
        .iter()
        .enumerate()
        .filter(|(_, marker)| marker.pane == pane)
        .filter_map(|(index, marker)| {
            let time = anchor_time(&marker.anchor);
            time.is_finite().then_some((time, index))
        })
        .collect();
    candidate_indices_from_times(series, viewport, plot, by_time)
}

fn label_rect_base(anchor: Point, side: MarkerSide, width: f64, height: f64, inner: Rect) -> Rect {
    // 宽度恰好等于 inner.width 是允许的（只有 width > inner.width 才跳过）；此时
    // 浮点减法可能让 inner.right() - width 比 inner.left() 小 1 ulp，直接 clamp 会 panic。
    let max_left = (inner.right() - width).max(inner.left());
    let x = (anchor.x - width / 2.0).clamp(inner.left(), max_left);
    let top = match side {
        MarkerSide::Above => anchor.y - MARKER_ANCHOR_GAP - height,
        MarkerSide::Below => anchor.y + MARKER_ANCHOR_GAP,
    };
    Rect::new(x, top, width, height)
}

/// 标签形状按同 pane 同侧的已放置矩形避让：与已放置矩形相交时，向远离锚点方向
/// 放到阻挡矩形外侧（Above: blocker.top - gap - 自身高度；Below: blocker.bottom + gap，
/// 即移动量为自身高度 + MARKER_STACK_GAP），直到不再相交或超出 plot 内缩 4px（返回 None）。
fn stack_label_rect(
    mut rect: Rect,
    height: f64,
    side: MarkerSide,
    placed: &[Rect],
    inner: Rect,
) -> Option<Rect> {
    if !rect_inside(inner, rect) {
        return None;
    }
    loop {
        let next_top = match side {
            MarkerSide::Above => {
                let blocker_top = placed
                    .iter()
                    .filter(|other| rects_intersect(rect, **other))
                    .map(|other| other.top())
                    .fold(f64::INFINITY, f64::min);
                blocker_top
                    .is_finite()
                    .then_some(blocker_top - MARKER_STACK_GAP - height)
            }
            MarkerSide::Below => {
                let blocker_bottom = placed
                    .iter()
                    .filter(|other| rects_intersect(rect, **other))
                    .map(|other| other.bottom())
                    .fold(f64::NEG_INFINITY, f64::max);
                blocker_bottom
                    .is_finite()
                    .then_some(blocker_bottom + MARKER_STACK_GAP)
            }
        };
        let Some(next_top) = next_top else {
            return Some(rect);
        };
        rect.y = next_top;
        if !rect_inside(inner, rect) {
            return None;
        }
    }
}

fn nearest_point_on_rect(rect: Rect, point: Point) -> Point {
    Point {
        x: point.x.clamp(rect.left(), rect.right()),
        y: point.y.clamp(rect.top(), rect.bottom()),
    }
}

struct PaneTarget<'a> {
    pane_id: PaneId,
    plot: Rect,
    price_scale: &'a PriceScale,
}

/// 生效 pane：在 solved.panes 中存在、plot 有效，且 axis_scales 中有主轴比例尺；
/// 保持 solved.panes 顺序并按 pane_id 去重。
fn effective_panes<'a>(
    solved: &SolvedLayout,
    axis_scales: &'a [PaneAxisScales],
) -> Vec<PaneTarget<'a>> {
    let mut targets: Vec<PaneTarget<'a>> = Vec::new();
    for pane in &solved.panes {
        if targets.iter().any(|target| target.pane_id == pane.pane_id) {
            continue;
        }
        if !pane.plot.is_valid() {
            continue;
        }
        let Some(scales) = axis_scales
            .iter()
            .find(|scales| scales.pane_id == pane.pane_id)
        else {
            continue;
        };
        let Some(primary) = scales.primary() else {
            continue;
        };
        targets.push(PaneTarget {
            pane_id: pane.pane_id,
            plot: pane.plot,
            price_scale: &primary.scale,
        });
    }
    targets
}

/// 多 pane 标记布局入口：按生效 pane 顺序、各 pane 宿主顺序求解全部形状、唯一详情卡与统计。
///
/// 只处理 solved.panes 中 plot 有效且 axis_scales 有主轴的 pane；未知 pane 或无主轴
/// 比例尺的标记计入 skipped_unknown_pane。详情卡由 active/hovered（active 优先）标记
/// 所属 pane 的 plot 约束定位。
pub fn layout_marker_frame_panes(
    series: &Series,
    viewport: &Viewport,
    solved: &SolvedLayout,
    axis_scales: &[PaneAxisScales],
    markers: &[ChartMarker],
    hovered: Option<MarkerId>,
    active: Option<MarkerId>,
) -> MarkerFrameLayout {
    let mut stats = MarkerLayoutStats {
        total: markers.len(),
        ..MarkerLayoutStats::default()
    };
    let panes = effective_panes(solved, axis_scales);
    let viewport_valid =
        viewport.bar_width.is_finite() && viewport.bar_width > 0.0 && viewport.right.is_finite();
    let mut bubbles = Vec::new();
    let mut processed = 0usize;

    for target in &panes {
        let pane_marker_count = markers
            .iter()
            .filter(|marker| marker.pane == target.pane_id)
            .count();
        processed += pane_marker_count;
        if pane_marker_count == 0 {
            continue;
        }
        if !viewport_valid {
            // 非法 viewport 不放置任何标记，保持旧入口空输出语义，同时仍按优先级归类。
            for marker in markers
                .iter()
                .filter(|marker| marker.pane == target.pane_id)
            {
                let reason = if !anchor_time(&marker.anchor).is_finite() {
                    match marker.anchor {
                        MarkerAnchor::Bar { .. } => SkipReason::MissingBar,
                        MarkerAnchor::Point { .. } => SkipReason::NonFiniteAnchor,
                    }
                } else if !viewport.bar_width.is_finite() || !viewport.right.is_finite() {
                    SkipReason::NonFiniteAnchor
                } else {
                    SkipReason::OutsidePlot
                };
                stats.record_skip(reason);
            }
            continue;
        }

        let candidates =
            candidate_indices_for_pane(series, viewport, target.plot, markers, target.pane_id);
        let mut candidate_iter = candidates.iter().copied().peekable();
        let inner = inner_plot(target.plot);
        let mut placed_above: Vec<Rect> = Vec::new();
        let mut placed_below: Vec<Rect> = Vec::new();

        for (index, marker) in markers.iter().enumerate() {
            if marker.pane != target.pane_id {
                continue;
            }
            let is_candidate = candidate_iter.peek().copied() == Some(index);
            if is_candidate {
                candidate_iter.next();
            }
            if !is_candidate {
                let reason = classify_filtered_anchor(
                    series,
                    viewport,
                    target.plot,
                    target.price_scale,
                    &marker.anchor,
                );
                stats.record_skip(reason);
                continue;
            }
            let anchor = match resolve_anchor_checked(
                series,
                viewport,
                target.plot,
                target.price_scale,
                &marker.anchor,
            ) {
                Ok(anchor) => anchor,
                Err(failure) => {
                    stats.record_skip(anchor_failure_reason(failure));
                    continue;
                }
            };
            let side = anchor_side(&marker.anchor);
            let shape = marker.style.shape;
            let (rect, leader_end) = match shape {
                MarkerShape::Dot => {
                    let rect = Rect::new(
                        anchor.x - MARKER_DOT_DIAMETER / 2.0,
                        anchor.y - MARKER_DOT_DIAMETER / 2.0,
                        MARKER_DOT_DIAMETER,
                        MARKER_DOT_DIAMETER,
                    );
                    (rect, anchor)
                }
                MarkerShape::Bubble | MarkerShape::Flag => {
                    let height = shape_height(shape);
                    let width = shape_width(shape, &marker.label);
                    if !(inner.width.is_finite() && inner.width > 0.0)
                        || !width.is_finite()
                        || width > inner.width
                    {
                        stats.record_skip(SkipReason::TooWide);
                        continue;
                    }
                    let base = label_rect_base(anchor, side, width, height, inner);
                    let placed = match side {
                        MarkerSide::Above => &mut placed_above,
                        MarkerSide::Below => &mut placed_below,
                    };
                    let stacked = stack_label_rect(base, height, side, placed, inner);
                    let Some(rect) = stacked else {
                        stats.record_skip(SkipReason::NoSlot);
                        continue;
                    };
                    placed.push(rect);
                    stats.max_stack_depth = stats.max_stack_depth.max(placed.len());
                    (rect, nearest_point_on_rect(rect, anchor))
                }
            };
            stats.record_placed(shape);
            bubbles.push(MarkerBubbleLayout {
                id: marker.id,
                pane: marker.pane,
                shape,
                anchor,
                bubble_rect: rect,
                leader_end,
                color: marker.style.color,
            });
        }
    }

    let unknown = stats.total.saturating_sub(processed);
    stats.skipped += unknown;
    stats.skipped_unknown_pane += unknown;

    let card_plot = active.or(hovered).and_then(|id| {
        let marker = markers.iter().find(|marker| marker.id == id)?;
        panes
            .iter()
            .find(|target| target.pane_id == marker.pane)
            .map(|target| target.plot)
    });
    let card = card_plot
        .and_then(|plot| layout_marker_card_in_plot(plot, markers, &bubbles, hovered, active));
    MarkerFrameLayout {
        bubbles,
        card,
        stats,
    }
}

fn single_pane_layout(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    markers: &[ChartMarker],
    hovered: Option<MarkerId>,
    active: Option<MarkerId>,
) -> MarkerFrameLayout {
    let pane_id = PaneId(0);
    let pane = PaneLayout {
        pane_id,
        outer: plot,
        plot,
        price_axis: Rect::new(plot.right(), plot.top(), 0.0, plot.height),
        left_axis: Rect::new(plot.left(), plot.top(), 0.0, plot.height),
    };
    let solved = SolvedLayout {
        panes: vec![pane],
        x_axis: Rect::new(plot.left(), plot.bottom(), plot.width, 0.0),
        available: plot,
    };
    let scales = [PaneAxisScales {
        pane_id,
        axes: vec![AxisScale {
            pane_id,
            axis_id: YAxisId::PRIMARY,
            is_primary: true,
            scale: *price_scale,
            warning: None,
        }],
    }];
    layout_marker_frame_panes(series, viewport, &solved, &scales, markers, hovered, active)
}

/// 单主 pane（PaneId(0)）兼容入口：求解全部可绘制标记的形状布局。
///
/// 输入 markers 不必已排序；输出按宿主列表顺序排列；非 PaneId(0) 标记被忽略。
/// 缺少精确 bar、锚点出 plot、标签过宽或无同侧避让空间时该标记被跳过（不产生输出）。
pub fn layout_marker_bubbles(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    markers: &[ChartMarker],
) -> Vec<MarkerBubbleLayout> {
    single_pane_layout(series, viewport, plot, price_scale, markers, None, None).bubbles
}
/// 详情卡的展示态：悬停摘要（Hover）或点击固定后的完整卡（Active）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerCardKind {
    /// 悬停摘要卡。
    Hover,
    /// 点击固定后的完整卡。
    Active,
}

/// 已经排版好的详情卡；lines 是最终展示文本（已折行/截断）。
#[derive(Clone, Debug, PartialEq)]
pub struct MarkerCardLayout {
    /// 卡片所属标记 id。
    pub marker_id: MarkerId,
    /// 悬停摘要或固定完整卡。
    pub kind: MarkerCardKind,
    /// 卡片矩形（也是命中矩形）。
    pub rect: Rect,
    /// 从上到下展示的逐行最终文本。
    pub lines: Vec<String>,
    /// 标记颜色（主题调色板下标或自定义 RGBA），用于强调条与固定态边框。
    pub color: OverlayColor,
}

/// 一帧标记布局结果：形状矩形、可选的唯一一张详情卡与布局统计。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkerFrameLayout {
    /// 已放置的形状，按生效布局 pane 顺序、再按各 pane 宿主列表顺序。
    pub bubbles: Vec<MarkerBubbleLayout>,
    /// 当前可见的唯一一张详情卡（没有可画卡片时为 None）。
    pub card: Option<MarkerCardLayout>,
    /// 本帧布局统计；字段守恒见 [`MarkerLayoutStats`]。
    pub stats: MarkerLayoutStats,
}

/// 一帧标记布局统计；每帧必须满足 `total == placed + skipped`、
/// `skipped == 各 skipped_* 之和`、`placed == bubbles + dots + flags`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkerLayoutStats {
    /// 宿主列表中的标记总数。
    pub total: usize,
    /// 成功放置的形状数。
    pub placed: usize,
    /// 本帧跳过的标记数。
    pub skipped: usize,
    /// 放置的 Bubble 数。
    pub bubbles: usize,
    /// 放置的 Dot 数。
    pub dots: usize,
    /// 放置的 Flag 数。
    pub flags: usize,
    /// 因 pane 不在生效布局或无主轴比例尺而跳过的标记数。
    pub skipped_unknown_pane: usize,
    /// 因 Bar 锚点无精确时间戳/数据缺失而跳过的标记数。
    pub skipped_missing_bar: usize,
    /// 因投影/换算非有限而跳过的标记数。
    pub skipped_non_finite_anchor: usize,
    /// 因锚点不在所属 pane plot 内而跳过的标记数。
    pub skipped_outside_plot: usize,
    /// 因标签形状宽度超过 plot 内缩 4px 后的可用宽度而跳过的标记数。
    pub skipped_too_wide: usize,
    /// 因同侧避让后超出 plot 内缩 4px 边界而跳过的标记数。
    pub skipped_no_slot: usize,
    /// 同一 `(pane, side)` 上成功放置的标签形状数量（含第一个）的最大值；
    /// 无标签形状时为 0（放置数量，不声称是实际碰撞链深度）。
    pub max_stack_depth: usize,
}

/// 单个标记被跳过的归类；每标记只归一类，优先级遵循设计 §5.4。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SkipReason {
    MissingBar,
    NonFiniteAnchor,
    OutsidePlot,
    TooWide,
    NoSlot,
}

impl MarkerLayoutStats {
    fn record_skip(&mut self, reason: SkipReason) {
        self.skipped += 1;
        match reason {
            SkipReason::MissingBar => self.skipped_missing_bar += 1,
            SkipReason::NonFiniteAnchor => self.skipped_non_finite_anchor += 1,
            SkipReason::OutsidePlot => self.skipped_outside_plot += 1,
            SkipReason::TooWide => self.skipped_too_wide += 1,
            SkipReason::NoSlot => self.skipped_no_slot += 1,
        }
    }

    fn record_placed(&mut self, shape: MarkerShape) {
        self.placed += 1;
        match shape {
            MarkerShape::Bubble => self.bubbles += 1,
            MarkerShape::Dot => self.dots += 1,
            MarkerShape::Flag => self.flags += 1,
        }
    }
}

/// 卡片左侧强调条的宽度，逻辑 px；scene 绘制与文本排版共用。
pub const MARKER_CARD_ACCENT_WIDTH: f64 = 3.0;
/// 卡片的最大宽度，逻辑 px（还受 plot 宽减两侧 6px 边距约束）。
pub const MARKER_CARD_MAX_WIDTH: f64 = 320.0;

const CARD_CHROME_WIDTH: f64 = MARKER_CARD_ACCENT_WIDTH + 2.0 * TOOLTIP_PAD_X;

fn char_width(ch: char) -> f64 {
    let mut buffer = [0u8; 4];
    text_width(ch.encode_utf8(&mut buffer))
}

/// 把文本限制在单行内，超宽时用 … 截断；max_width 必须至少容纳一个字符。
fn truncate_single_line(text: &str, max_width: f64) -> String {
    if text_width(text) <= max_width + 1e-9 {
        return text.to_owned();
    }
    append_ellipsis(text, max_width)
}

/// 在不超过 max_width 的前提下保留尽量多的字符，并在末尾追加 …。
fn append_ellipsis(text: &str, max_width: f64) -> String {
    let ellipsis_width = char_width('…');
    let mut kept = String::new();
    let mut width = 0.0;
    for ch in text.chars() {
        let ch_width = char_width(ch);
        if width + ch_width + ellipsis_width > max_width + 1e-9 {
            break;
        }
        kept.push(ch);
        width += ch_width;
    }
    kept.push('…');
    kept
}

/// 逐字符/按空白折行（不添加省略号）：英文尽量在空白后断行，长单词才逐字符断开。
fn wrap_text(text: &str, max_width: f64) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_width = 0.0_f64;
    let mut last_break: Option<usize> = None; // current 内空白之后的字节下标

    for ch in text.chars() {
        let ch_width = char_width(ch);

        while !current.is_empty() && current_width + ch_width > max_width + 1e-9 {
            if let Some(break_index) = last_break {
                let head = current[..break_index].trim_end().to_owned();
                let rest = current[break_index..].trim_start().to_owned();
                if !head.is_empty() {
                    lines.push(head);
                }
                current = rest;
                current_width = text_width(&current);
                last_break = None;
            } else {
                let head = current.trim_end().to_owned();
                if !head.is_empty() {
                    lines.push(head);
                }
                current.clear();
                current_width = 0.0;
                last_break = None;
            }
        }

        if ch.is_whitespace() {
            if current.is_empty() {
                continue;
            }
            current.push(ch);
            current_width += ch_width;
            last_break = Some(current.len());
        } else {
            current.push(ch);
            current_width += ch_width;
        }
    }
    let tail = current.trim_end();
    if !tail.is_empty() {
        lines.push(tail.to_owned());
    }
    lines
}

fn collect_card_lines(marker: &ChartMarker, kind: MarkerCardKind, max_width: f64) -> Vec<String> {
    let Some(detail) = marker.detail.as_ref() else {
        return Vec::new();
    };
    let title = detail.title.as_deref().unwrap_or(&marker.label);
    let mut lines = vec![truncate_single_line(title, max_width)];
    match kind {
        MarkerCardKind::Hover => {
            let summary = detail
                .summary
                .as_deref()
                .or_else(|| detail.lines.first().map(String::as_str));
            if let Some(summary) = summary {
                lines.push(truncate_single_line(summary, max_width));
            }
        }
        MarkerCardKind::Active => {
            if let Some(summary) = detail.summary.as_deref() {
                lines.extend(wrap_text(summary, max_width));
            }
            for line in &detail.lines {
                lines.extend(wrap_text(line, max_width));
            }
        }
    }
    lines
}

fn content_natural_width(marker: &ChartMarker, kind: MarkerCardKind) -> f64 {
    let Some(detail) = marker.detail.as_ref() else {
        return 0.0;
    };
    let title = detail.title.as_deref().unwrap_or(&marker.label);
    let mut width = text_width(title);
    match kind {
        MarkerCardKind::Hover => {
            let summary = detail
                .summary
                .as_deref()
                .or_else(|| detail.lines.first().map(String::as_str));
            if let Some(summary) = summary {
                width = width.max(text_width(summary));
            }
        }
        MarkerCardKind::Active => {
            if let Some(summary) = detail.summary.as_deref() {
                width = width.max(text_width(summary));
            }
            for line in &detail.lines {
                width = width.max(text_width(line));
            }
        }
    }
    width
}

/// 根据当前 hovered/active（互斥，active 优先）求解最多一张详情卡。
///
/// bubbles 必须是同一帧 layout_marker_bubbles 的结果；卡片矩形与行文本一起返回，
/// 调用方不得再次测量或重排。没有 detail、对应气泡不在 bubbles 中，或可用区域
/// 连一行卡片都容不下时返回 None（不改变调用方状态）。
pub fn layout_marker_card(
    plot: Rect,
    markers: &[ChartMarker],
    bubbles: &[MarkerBubbleLayout],
    hovered: Option<MarkerId>,
    active: Option<MarkerId>,
) -> Option<MarkerCardLayout> {
    layout_marker_card_in_plot(plot, markers, bubbles, hovered, active)
}

/// 在指定 pane plot 内排版唯一详情卡；多 pane 入口按标记所属 pane 选择 plot 后调用。
fn layout_marker_card_in_plot(
    plot: Rect,
    markers: &[ChartMarker],
    bubbles: &[MarkerBubbleLayout],
    hovered: Option<MarkerId>,
    active: Option<MarkerId>,
) -> Option<MarkerCardLayout> {
    let (marker_id, kind) = match (active, hovered) {
        (Some(id), _) => (id, MarkerCardKind::Active),
        (None, Some(id)) => (id, MarkerCardKind::Hover),
        (None, None) => return None,
    };
    let marker = markers.iter().find(|marker| marker.id == marker_id)?;
    marker.detail.as_ref()?;
    let bubble = bubbles.iter().find(|bubble| bubble.id == marker_id)?;
    if !plot.is_valid() {
        return None;
    }

    let max_card_width = MARKER_CARD_MAX_WIDTH.min(plot.width - 2.0 * TOOLTIP_EDGE_MARGIN);
    let max_text_width = max_card_width - CARD_CHROME_WIDTH;
    let available_height = plot.height - 2.0 * TOOLTIP_EDGE_MARGIN;
    if max_card_width <= 0.0
        || max_text_width < MARKER_FONT_SIZE
        || available_height < 2.0 * TOOLTIP_PAD_Y + TOOLTIP_LINE_HEIGHT
    {
        return None;
    }

    let natural_width = content_natural_width(marker, kind);
    let text_width_limit = natural_width.min(max_text_width);
    let card_width = text_width_limit + CARD_CHROME_WIDTH;
    let mut lines = collect_card_lines(marker, kind, text_width_limit);
    let max_lines =
        ((available_height - 2.0 * TOOLTIP_PAD_Y) / TOOLTIP_LINE_HEIGHT).floor() as usize;
    if max_lines == 0 || lines.is_empty() {
        return None;
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            *last = append_ellipsis(last, text_width_limit);
        }
    }

    let card_height = 2.0 * TOOLTIP_PAD_Y + lines.len() as f64 * TOOLTIP_LINE_HEIGHT;
    let inner_left = plot.left() + TOOLTIP_EDGE_MARGIN;
    let inner_right = plot.right() - TOOLTIP_EDGE_MARGIN;
    let inner_top = plot.top() + TOOLTIP_EDGE_MARGIN;
    let inner_bottom = plot.bottom() - TOOLTIP_EDGE_MARGIN;

    let right_x = bubble.bubble_rect.right() + TOOLTIP_GAP;
    let left_x = bubble.bubble_rect.left() - TOOLTIP_GAP - card_width;
    let x = if right_x + card_width <= inner_right + 1e-9 {
        right_x
    } else if left_x >= inner_left - 1e-9 {
        left_x
    } else {
        right_x.clamp(inner_left, inner_right - card_width)
    };
    let top = bubble
        .bubble_rect
        .top()
        .clamp(inner_top, inner_bottom - card_height);

    Some(MarkerCardLayout {
        marker_id,
        kind,
        rect: Rect::new(x, top, card_width, card_height),
        lines,
        color: marker.style.color,
    })
}

/// 一次求解单主 pane（PaneId(0)）布局与该帧唯一详情卡（active 优先于 hovered）。
///
/// 非 PaneId(0) 的标记被忽略（计入 skipped_unknown_pane）；多 pane 请使用
/// [`layout_marker_frame_panes`]。
pub fn layout_marker_frame(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    markers: &[ChartMarker],
    hovered: Option<MarkerId>,
    active: Option<MarkerId>,
) -> MarkerFrameLayout {
    single_pane_layout(
        series,
        viewport,
        plot,
        price_scale,
        markers,
        hovered,
        active,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Bar, Period, SymbolId};
    use crate::scale::PriceScaleMode;

    const BASE_TS: i64 = 1_704_067_200_000;
    const STEP_MS: i64 = 60_000;
    const PLOT: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);
    const EPS: f64 = 1e-9;

    fn series() -> Series {
        let bars: Vec<Bar> = (0..10)
            .map(|index| Bar {
                ts: BASE_TS + index * STEP_MS,
                open: 100.0 + index as f64,
                high: 110.0 + index as f64,
                low: 90.0 + index as f64,
                close: 100.0 + index as f64,
                volume: 1000.0,
            })
            .collect();
        Series::from_closed(SymbolId("MARKER-LAYOUT".to_owned()), Period::Min1, bars)
            .expect("valid test series")
    }

    fn scale() -> PriceScale {
        PriceScale {
            mode: PriceScaleMode::Linear,
            min: 0.0,
            max: 200.0,
            top_pad_ratio: 0.0,
            bottom_pad_ratio: 0.0,
            reference_price: None,
            reverse: false,
        }
    }

    fn viewport() -> Viewport {
        Viewport {
            right: 9.0,
            bar_width: 30.0,
            right_padding_ratio: 0.08,
        }
    }

    fn bar_time(index: usize) -> f64 {
        (BASE_TS + index as i64 * STEP_MS) as f64
    }

    fn bar_marker(id: u64, index: usize, side: MarkerSide, label: &str) -> ChartMarker {
        ChartMarker::new(
            MarkerId(id),
            MarkerAnchor::Bar {
                time_ms: bar_time(index),
                side,
            },
            label,
        )
        .expect("valid marker")
    }

    fn point_marker(id: u64, time_ms: f64, price: f64, side: MarkerSide) -> ChartMarker {
        ChartMarker::new(
            MarkerId(id),
            MarkerAnchor::Point {
                time_ms,
                price,
                side,
            },
            "A",
        )
        .expect("valid marker")
    }

    fn layout(markers: &[ChartMarker]) -> Vec<MarkerBubbleLayout> {
        layout_marker_bubbles(&series(), &viewport(), PLOT, &scale(), markers)
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= EPS,
            "expected {expected}, got {actual}"
        );
    }

    fn bubble_width(label: &str) -> f64 {
        text_width(label) + 2.0 * MARKER_BUBBLE_PAD_X
    }

    #[test]
    fn bar_anchor_requires_exact_ts_and_uses_high_or_low_by_side() {
        let laid = layout(&[
            bar_marker(1, 2, MarkerSide::Above, "A"),
            bar_marker(2, 2, MarkerSide::Below, "A"),
        ]);
        assert_eq!(laid.len(), 2);
        let above = &laid[0];
        let below = &laid[1];
        close(above.anchor.x, 190.0);
        close(above.anchor.y, 132.0);
        close(above.bubble_rect.y, 102.0);
        close(above.bubble_rect.x, 190.0 - bubble_width("A") / 2.0);
        close(above.bubble_rect.width, bubble_width("A"));
        close(above.bubble_rect.height, MARKER_BUBBLE_HEIGHT);
        close(below.anchor.y, 162.0);
        close(below.bubble_rect.y, 170.0);
        close(above.leader_end.x, 190.0);
        close(above.leader_end.y, 124.0);

        let mut missing = bar_marker(3, 2, MarkerSide::Above, "A");
        missing.anchor = MarkerAnchor::Bar {
            time_ms: bar_time(2) + 1.0,
            side: MarkerSide::Above,
        };
        assert!(
            layout(&[missing]).is_empty(),
            "non-exact bar time must skip"
        );
    }

    #[test]
    fn point_anchor_uses_continuous_time_and_price_mapping() {
        let time = bar_time(1) + STEP_MS as f64 * 0.5;
        let laid = layout(&[point_marker(1, time, 150.0, MarkerSide::Above)]);
        assert_eq!(laid.len(), 1);
        close(laid[0].anchor.x, 175.0);
        close(laid[0].anchor.y, 75.0);
        close(laid[0].bubble_rect.y, 45.0);
        close(laid[0].bubble_rect.x, 175.0 - bubble_width("A") / 2.0);
    }

    #[test]
    fn nonfinite_or_outside_anchors_are_skipped() {
        let mut bad_time = point_marker(1, 1.0, 100.0, MarkerSide::Above);
        bad_time.anchor = MarkerAnchor::Point {
            time_ms: f64::NAN,
            price: 100.0,
            side: MarkerSide::Above,
        };
        assert!(layout(&[bad_time]).is_empty());

        let outside_x = layout_marker_bubbles(
            &series(),
            &Viewport {
                right: 5.0,
                ..viewport()
            },
            PLOT,
            &scale(),
            &[bar_marker(1, 9, MarkerSide::Above, "A")],
        );
        assert!(outside_x.is_empty());

        let outside_y = layout(&[point_marker(1, bar_time(2), 400.0, MarkerSide::Above)]);
        assert!(outside_y.is_empty());
    }

    #[test]
    fn bubble_clamps_to_edges_and_leader_uses_nearest_rect_point() {
        let edge_viewport = Viewport {
            right: 13.3,
            ..viewport()
        };
        let label = "ABCDEFGHIJ";
        let laid = layout_marker_bubbles(
            &series(),
            &edge_viewport,
            PLOT,
            &scale(),
            &[bar_marker(1, 0, MarkerSide::Above, label)],
        );
        assert_eq!(laid.len(), 1);
        let bubble = &laid[0];
        close(bubble.anchor.x, 1.0);
        close(bubble.bubble_rect.left(), MARKER_EDGE_MARGIN);
        close(bubble.bubble_rect.width, bubble_width(label));
        close(bubble.leader_end.x, MARKER_EDGE_MARGIN);
        close(bubble.leader_end.y, bubble.bubble_rect.bottom());

        let right_viewport = Viewport {
            right: 0.0,
            ..viewport()
        };
        let laid = layout_marker_bubbles(
            &series(),
            &right_viewport,
            PLOT,
            &scale(),
            &[bar_marker(2, 0, MarkerSide::Above, label)],
        );
        assert_eq!(laid.len(), 1);
        let bubble = &laid[0];
        close(
            bubble.bubble_rect.right(),
            PLOT.right() - MARKER_EDGE_MARGIN,
        );
        close(bubble.leader_end.x, bubble.bubble_rect.right());
    }

    #[test]
    fn too_wide_or_too_tall_bubbles_skip_without_flipping_side() {
        let small_plot = Rect::new(0.0, 0.0, 20.0, 300.0);
        let laid = layout_marker_bubbles(
            &series(),
            &Viewport {
                right: 0.0,
                bar_width: 10.0,
                ..viewport()
            },
            small_plot,
            &scale(),
            &[point_marker(1, bar_time(0), 150.0, MarkerSide::Above)],
        );
        assert!(laid.is_empty(), "bubble wider than plot must skip");

        // high 的锚点在压缩高度后 Above 放不下；同一锚点若错翻到 Below 会获得空间。
        let short = Rect::new(0.0, 0.0, 400.0, 40.0);
        let laid = layout_marker_bubbles(
            &series(),
            &viewport(),
            short,
            &scale(),
            &[bar_marker(1, 2, MarkerSide::Above, "A")],
        );
        assert!(laid.is_empty());
    }

    #[test]
    fn label_width_equal_to_inner_width_clamps_without_panicking() {
        // 10 ASCII + 2 wide chars: text width 98.39999999999999 + 2*8 pad = 114.39999999999999.
        // With plot.left = 10 (inner left = 14), plot.width = width + 8 makes the
        // width > inner.width guard pass by exact equality, while
        // inner.right() - width computes to 13.999999999999986 < 14.0.
        let label = "ABCDEFGHIJ\u{6ce8}\u{5165}";
        let width = text_width(label) + 2.0 * MARKER_BUBBLE_PAD_X;
        let plot = Rect::new(10.0, 0.0, width + 2.0 * MARKER_EDGE_MARGIN, 300.0);
        let inner = inner_plot(plot);
        assert_eq!(inner.width, width, "label width must equal inner width");
        assert!(
            inner.right() - width < inner.left(),
            "precondition: floating subtraction must fall below inner.left"
        );

        let pane = PaneLayout {
            pane_id: PaneId(0),
            outer: plot,
            plot,
            price_axis: Rect::new(plot.right(), plot.top(), 80.0, plot.height),
            left_axis: Rect::new(plot.left(), plot.top(), 0.0, plot.height),
        };
        let solved = SolvedLayout {
            panes: vec![pane],
            x_axis: Rect::new(0.0, 300.0, 122.0, 20.0),
            available: Rect::new(0.0, 0.0, 600.0, 1020.0),
        };
        let scales = vec![PaneAxisScales {
            pane_id: PaneId(0),
            axes: vec![AxisScale {
                pane_id: PaneId(0),
                axis_id: YAxisId::PRIMARY,
                is_primary: true,
                scale: scale(),
                warning: None,
            }],
        }];

        let frame = layout_marker_frame_panes(
            &series(),
            &viewport(),
            &solved,
            &scales,
            &[bar_marker(1, 8, MarkerSide::Above, label)],
            None,
            None,
        );
        assert_eq!(frame.stats.skipped, 0);
        assert_eq!(frame.bubbles.len(), 1);
        assert_eq!(frame.bubbles[0].id, MarkerId(1));
        // Exact-equality widths are not TooWide; the label clamps to inner.left().
        assert_eq!(frame.bubbles[0].bubble_rect.left(), inner.left());
        assert_eq!(frame.bubbles[0].bubble_rect.width, width);
    }

    #[test]
    fn same_side_collisions_move_outward_in_host_order() {
        let laid = layout(&[
            bar_marker(1, 2, MarkerSide::Above, "A"),
            bar_marker(2, 2, MarkerSide::Above, "A"),
            bar_marker(3, 2, MarkerSide::Above, "A"),
        ]);
        assert_eq!(laid.len(), 3);
        close(laid[0].bubble_rect.y, 102.0);
        close(laid[1].bubble_rect.y, 76.0);
        close(laid[2].bubble_rect.y, 50.0);
        assert_eq!(
            laid.iter().map(|b| b.id).collect::<Vec<_>>(),
            vec![MarkerId(1), MarkerId(2), MarkerId(3)]
        );
    }

    #[test]
    fn below_collisions_move_down_and_above_below_are_independent() {
        let laid = layout(&[
            bar_marker(1, 2, MarkerSide::Below, "A"),
            bar_marker(2, 2, MarkerSide::Below, "A"),
            bar_marker(3, 2, MarkerSide::Above, "A"),
        ]);
        assert_eq!(laid.len(), 3);
        close(laid[0].bubble_rect.y, 170.0);
        close(laid[1].bubble_rect.y, 196.0);
        close(laid[2].bubble_rect.y, 102.0); // above must not be pushed by below
    }

    #[test]
    fn collision_priority_follows_host_order_not_time_order() {
        // Wide labels make bubbles of adjacent bars overlap horizontally.
        let laid = layout(&[
            bar_marker(1, 3, MarkerSide::Above, "ABCDEFGHIJ"),
            bar_marker(2, 2, MarkerSide::Above, "ABCDEFGHIJ"),
            bar_marker(3, 2, MarkerSide::Above, "ABCDEFGHIJ"),
        ]);
        assert_eq!(laid.len(), 3);
        close(laid[0].bubble_rect.y, 100.5); // first host marker keeps its base position
        close(laid[1].bubble_rect.y, 74.5);
        close(laid[2].bubble_rect.y, 48.5);
    }

    #[test]
    fn no_space_skips_only_the_later_colliding_marker() {
        let markers = vec![
            bar_marker(1, 2, MarkerSide::Above, "A"),
            bar_marker(2, 2, MarkerSide::Above, "A"),
            bar_marker(3, 2, MarkerSide::Above, "A"),
            bar_marker(4, 2, MarkerSide::Above, "A"),
            bar_marker(5, 2, MarkerSide::Above, "A"),
        ];
        let laid = layout(&markers);
        // inner top = 4; tops are 102, 76, 50, 24, then -2 is outside.
        assert_eq!(laid.len(), 4);
        assert_eq!(laid[3].id, MarkerId(4));
        close(laid[3].bubble_rect.y, 24.0);
    }

    #[test]
    fn visible_prefilter_ignores_far_times_and_restores_host_order() {
        let series = series();
        let markers = vec![
            bar_marker(1, 2, MarkerSide::Above, "A"),
            point_marker(
                2,
                bar_time(0) + 1000.0 * STEP_MS as f64,
                100.0,
                MarkerSide::Above,
            ),
            bar_marker(3, 1, MarkerSide::Above, "A"),
        ];
        let indices = visible_candidate_indices(&series, &viewport(), PLOT, &markers);
        assert_eq!(
            indices,
            vec![0, 2],
            "far point excluded; host order restored"
        );
    }

    fn detail(title: Option<&str>, summary: Option<&str>, lines: &[&str]) -> crate::MarkerDetail {
        crate::MarkerDetail {
            title: title.map(str::to_owned),
            summary: summary.map(str::to_owned),
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        }
    }

    fn marker_with_detail(label: &str, detail: crate::MarkerDetail) -> ChartMarker {
        bar_marker(1, 2, MarkerSide::Above, label).with_detail(detail)
    }

    fn fake_bubble(id: u64, rect: Rect) -> MarkerBubbleLayout {
        MarkerBubbleLayout {
            id: MarkerId(id),
            pane: crate::layout::PaneId(0),
            shape: crate::marker::MarkerShape::Bubble,
            anchor: Point {
                x: rect.left() + rect.width / 2.0,
                y: rect.bottom(),
            },
            bubble_rect: rect,
            leader_end: Point {
                x: rect.left() + rect.width / 2.0,
                y: rect.top(),
            },
            color: OverlayColor::Palette(0),
        }
    }

    fn content_limit() -> f64 {
        MARKER_CARD_MAX_WIDTH - (MARKER_CARD_ACCENT_WIDTH + 2.0 * TOOLTIP_PAD_X)
    }

    #[test]
    fn card_content_uses_title_summary_and_lines_fallbacks_without_duplication() {
        let bubble = fake_bubble(1, Rect::new(100.0, 100.0, 30.0, 22.0));
        let marker = marker_with_detail("L", detail(None, None, &["第一行"]));
        let hover = layout_marker_card(
            PLOT,
            std::slice::from_ref(&marker),
            std::slice::from_ref(&bubble),
            Some(MarkerId(1)),
            None,
        )
        .expect("hover card");
        assert_eq!(hover.kind, MarkerCardKind::Hover);
        assert_eq!(hover.lines, vec!["L", "第一行"]);
        let active = layout_marker_card(
            PLOT,
            std::slice::from_ref(&marker),
            std::slice::from_ref(&bubble),
            None,
            Some(MarkerId(1)),
        )
        .expect("active card");
        assert_eq!(active.kind, MarkerCardKind::Active);
        assert_eq!(
            active.lines,
            vec!["L", "第一行"],
            "lines[0] is not duplicated"
        );

        let framed = marker_with_detail("L", detail(Some("标题"), Some("摘要"), &["行1", "行2"]));
        let hover = layout_marker_card(
            PLOT,
            std::slice::from_ref(&framed),
            std::slice::from_ref(&bubble),
            Some(MarkerId(1)),
            None,
        )
        .unwrap();
        assert_eq!(hover.lines, vec!["标题", "摘要"]);
        let active = layout_marker_card(
            PLOT,
            &[framed],
            std::slice::from_ref(&bubble),
            None,
            Some(MarkerId(1)),
        )
        .unwrap();
        assert_eq!(active.lines, vec!["标题", "摘要", "行1", "行2"]);

        let no_detail = bar_marker(1, 2, MarkerSide::Above, "L");
        assert!(
            layout_marker_card(PLOT, &[no_detail], &[bubble], Some(MarkerId(1)), None).is_none()
        );
        let only_summary = marker_with_detail("L", detail(None, Some("摘要"), &[]));
        let active = layout_marker_card(
            PLOT,
            &[only_summary],
            &[fake_bubble(1, Rect::new(100.0, 100.0, 30.0, 22.0))],
            None,
            Some(MarkerId(1)),
        )
        .unwrap();
        assert_eq!(active.lines, vec!["L", "摘要"]);
    }

    #[test]
    fn card_text_wraps_to_max_width_and_title_is_single_line_ellipsis() {
        let long = "长".repeat(80);
        let marker = marker_with_detail("L", detail(None, Some(&long), &[]));
        let bubble = fake_bubble(1, Rect::new(100.0, 100.0, 30.0, 22.0));
        let card = layout_marker_card(PLOT, &[marker], &[bubble], None, Some(MarkerId(1))).unwrap();
        assert_eq!(card.rect.width, MARKER_CARD_MAX_WIDTH);
        assert!(card.lines.len() > 2);
        for line in &card.lines {
            assert!(text_width(line) <= content_limit() + 1e-9, "{line:?}");
        }

        let title = "标".repeat(60);
        let marker = marker_with_detail("L", detail(Some(&title), None, &[]));
        let card = layout_marker_card(
            PLOT,
            &[marker],
            &[fake_bubble(1, Rect::new(100.0, 100.0, 30.0, 22.0))],
            Some(MarkerId(1)),
            None,
        )
        .unwrap();
        assert_eq!(card.lines.len(), 1);
        assert!(card.lines[0].ends_with('…'));
        assert!(text_width(&card.lines[0]) <= content_limit() + 1e-9);

        let marker = marker_with_detail("L", detail(Some("T"), Some("ab"), &[]));
        let card = layout_marker_card(
            PLOT,
            &[marker],
            &[fake_bubble(1, Rect::new(100.0, 100.0, 30.0, 22.0))],
            Some(MarkerId(1)),
            None,
        )
        .unwrap();
        assert!(card.rect.width < MARKER_CARD_MAX_WIDTH);
    }

    #[test]
    fn card_width_respects_plot_margin_and_height_truncates_to_available_area() {
        let long = "长".repeat(80);
        let marker = marker_with_detail("L", detail(None, Some(&long), &[]));
        let narrow = Rect::new(0.0, 0.0, 200.0, 300.0);
        let card = layout_marker_card(
            narrow,
            &[marker],
            &[fake_bubble(1, Rect::new(50.0, 100.0, 30.0, 22.0))],
            None,
            Some(MarkerId(1)),
        )
        .unwrap();
        assert!(card.rect.width <= 200.0 - 12.0 + 1e-9);
        assert!(card.rect.left() >= 6.0 - 1e-9 && card.rect.right() <= 194.0 + 1e-9);

        let text_line = "长".repeat(160);
        let marker = marker_with_detail("L", detail(None, Some("摘要"), &[text_line.as_str(); 8]));
        let card = layout_marker_card(
            PLOT,
            &[marker],
            &[fake_bubble(1, Rect::new(100.0, 100.0, 30.0, 22.0))],
            None,
            Some(MarkerId(1)),
        )
        .unwrap();
        let max_lines =
            ((PLOT.height - 12.0 - 2.0 * TOOLTIP_PAD_Y) / TOOLTIP_LINE_HEIGHT).floor() as usize;
        assert_eq!(card.lines.len(), max_lines);
        assert!(card.lines.last().unwrap().ends_with('…'));
        for line in &card.lines {
            assert!(text_width(line) <= content_limit() + 1e-9);
        }
        assert!(card.rect.bottom() <= PLOT.bottom() - 6.0 + 1e-9);
        assert!(card.rect.top() >= 6.0 - 1e-9);
    }

    #[test]
    fn card_position_prefers_right_then_left_then_clamps_and_clamps_vertically() {
        let marker = marker_with_detail("L", detail(Some("T"), None, &[]));
        let right_bubble = fake_bubble(1, Rect::new(100.0, 100.0, 30.0, 22.0));
        let right = layout_marker_card(
            PLOT,
            std::slice::from_ref(&marker),
            &[right_bubble],
            Some(MarkerId(1)),
            None,
        )
        .unwrap();
        close(right.rect.left(), 130.0 + TOOLTIP_GAP);
        close(right.rect.top(), 100.0);

        let left_bubble = fake_bubble(1, Rect::new(370.0, 100.0, 30.0, 22.0));
        let left = layout_marker_card(
            PLOT,
            std::slice::from_ref(&marker),
            &[left_bubble],
            Some(MarkerId(1)),
            None,
        )
        .unwrap();
        close(left.rect.right(), 370.0 - TOOLTIP_GAP);

        let wide_bubble = fake_bubble(1, Rect::new(30.0, 100.0, 330.0, 22.0));
        let clamped = layout_marker_card(
            PLOT,
            std::slice::from_ref(&marker),
            &[wide_bubble],
            Some(MarkerId(1)),
            None,
        )
        .unwrap();
        assert!(clamped.rect.left() >= 6.0 - 1e-9);
        assert!(clamped.rect.right() <= 394.0 + 1e-9);

        let bottom_bubble = fake_bubble(1, Rect::new(100.0, 290.0, 30.0, 22.0));
        let bottom =
            layout_marker_card(PLOT, &[marker], &[bottom_bubble], Some(MarkerId(1)), None).unwrap();
        close(bottom.rect.bottom(), 300.0 - 6.0);
    }

    #[test]
    fn card_is_skipped_when_no_room_for_even_one_line() {
        let marker = marker_with_detail("L", detail(Some("T"), None, &[]));
        let bubble = fake_bubble(1, Rect::new(10.0, 50.0, 20.0, 22.0));
        assert!(
            layout_marker_card(
                Rect::new(0.0, 0.0, 20.0, 300.0),
                std::slice::from_ref(&marker),
                std::slice::from_ref(&bubble),
                Some(MarkerId(1)),
                None
            )
            .is_none()
        );
        assert!(
            layout_marker_card(
                Rect::new(0.0, 0.0, 400.0, 20.0),
                std::slice::from_ref(&marker),
                std::slice::from_ref(&bubble),
                Some(MarkerId(1)),
                None
            )
            .is_none()
        );
        assert!(layout_marker_card(PLOT, &[marker], &[bubble], Some(MarkerId(1)), None).is_some());
    }

    #[test]
    fn frame_applies_active_priority_over_hovered() {
        let marker = marker_with_detail("L", detail(Some("T"), None, &[]));
        let frame = layout_marker_frame(
            &series(),
            &viewport(),
            PLOT,
            &scale(),
            &[marker],
            Some(MarkerId(1)),
            Some(MarkerId(1)),
        );
        assert_eq!(frame.card.expect("card").kind, MarkerCardKind::Active);
        assert_eq!(frame.bubbles.len(), 1);
        assert_eq!(frame.stats.total, 1);
        assert_eq!(frame.stats.placed, 1);
        assert_eq!(frame.stats.bubbles, 1);
        assert_eq!(frame.stats.skipped, 0);
    }
}
