//! Overlay 命中测试：选中手柄优先，再按绘制顺序逆序命中最上层可见对象本体。

use super::geometry::{
    clip_horizontal_ray_to_rect, clip_infinite_line_to_rect, clip_parallel_line_to_rect,
    clip_ray_to_rect, clip_segment_to_rect, clip_vertical_ray_to_rect, distance_to_segment,
    frame_is_valid, normalized_rect, parallel_direction, point_distance, point_in_rect,
    project_anchors, rect_edges,
};
use super::text::overlay_text_layout;
use super::{
    OVERLAY_HANDLE_HIT_RADIUS, OVERLAY_HIT_TOLERANCE, Overlay, OverlayId, OverlayKind, fib_levels,
};
use crate::data::Series;
use crate::geometry::{Point, Rect};
use crate::scale::{PriceScale, Viewport, price_to_y};

/// Overlay 命中部位：整体本体或某个锚点手柄。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayPart {
    /// 命中对象本体（线、射线、矩形边/内部、Fib 水平线/带内等）。
    Body,
    /// 命中第 `index` 个锚点手柄（0 基，锚点下标）。
    Handle(usize),
}

impl OverlayPart {
    /// 若为手柄命中，返回 0 基锚点下标；本体命中返回 None。
    pub fn handle_index(self) -> Option<usize> {
        match self {
            Self::Handle(index) => Some(index),
            Self::Body => None,
        }
    }
}

/// 一次 Overlay 命中结果：对象 id 与命中部位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayHit {
    /// 被命中的 Overlay 标识。
    pub id: OverlayId,
    /// 手柄（优先）或对象本体。
    pub part: OverlayPart,
}

impl OverlayHit {
    /// 若为手柄命中，返回 0 基锚点下标；本体命中返回 None。
    pub fn handle_index(self) -> Option<usize> {
        self.part.handle_index()
    }
}

/// 在主图 plot 内做 Overlay 命中测试；返回命中对象与部位。
///
/// 仅可见对象参与。先当前 `selected` 对象的手柄（仅未锁定；半径 9px），再按
/// `overlays` 数组绘制顺序逆序测对象本体（容差 6px）：线/射线使用裁剪到 plot 的
/// 可见段，水平/垂直线横跨 plot，Rect 命中边或内部，Fib 命中水平位或带内；
/// 水平/垂直射线与线段、直线使用与绘制相同的裁剪几何；价格线为横跨 plot 的水平线；
/// 平行族命中任一条裁剪后的线（容差 6px），平行通道还命中两线之间的带状区域。
/// 画笔是无手柄的开放折线，命中任一裁剪到 plot 的相邻线段（容差 6px）；
/// 单点草稿没有可命中线段。文本标注/标签命中完整文本盒或锚点 6px 内；选中时单锚点
/// 手柄仍优先于本体。隐藏对象不命中；锁定对象可命中本体但不能命中手柄。`pos` 在 plot 外或输入
/// 非法返回 None。
pub fn hit_test_overlay(
    overlays: &[Overlay],
    selected: Option<OverlayId>,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    pos: Point,
) -> Option<OverlayHit> {
    if !pos.x.is_finite()
        || !pos.y.is_finite()
        || !plot.is_valid()
        || !point_in_rect(plot, pos)
        || !frame_is_valid(viewport, plot, price_scale)
    {
        return None;
    }

    if let Some(selected_id) = selected
        && let Some(overlay) = overlays.iter().find(|overlay| overlay.id == selected_id)
        && overlay.visible
        && !overlay.locked
        && overlay.validate().is_ok()
        && !overlay.kind.is_freehand()
        && let Some(points) = project_anchors(series, viewport, plot, price_scale, overlay)
    {
        for (index, point) in points.iter().enumerate() {
            if point_in_rect(plot, *point)
                && point_distance(pos, *point) <= OVERLAY_HANDLE_HIT_RADIUS
            {
                return Some(OverlayHit {
                    id: selected_id,
                    part: OverlayPart::Handle(index),
                });
            }
        }
    }

    for overlay in overlays.iter().rev() {
        if !overlay.visible || overlay.validate().is_err() {
            continue;
        }
        if overlay_body_hit(overlay, series, viewport, plot, price_scale, pos) {
            return Some(OverlayHit {
                id: overlay.id,
                part: OverlayPart::Body,
            });
        }
    }
    None
}

fn overlay_body_hit(
    overlay: &Overlay,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    pos: Point,
) -> bool {
    let Some(points) = project_anchors(series, viewport, plot, price_scale, overlay) else {
        return false;
    };
    match overlay.kind {
        OverlayKind::TrendLine => match points.as_slice() {
            [a, b] => clip_segment_to_rect(*a, *b, plot).is_some_and(|(start, end)| {
                distance_to_segment(pos, start, end) <= OVERLAY_HIT_TOLERANCE
            }),
            _ => false,
        },
        OverlayKind::Ray => match points.as_slice() {
            [a, b] => clip_ray_to_rect(*a, *b, plot).is_some_and(|(start, end)| {
                distance_to_segment(pos, start, end) <= OVERLAY_HIT_TOLERANCE
            }),
            _ => false,
        },
        OverlayKind::HorizontalLine | OverlayKind::PriceLine => match points.as_slice() {
            [point] => {
                point.y >= plot.top()
                    && point.y <= plot.bottom()
                    && (pos.y - point.y).abs() <= OVERLAY_HIT_TOLERANCE
            }
            _ => false,
        },
        OverlayKind::VerticalLine => match points.as_slice() {
            [point] => {
                point.x >= plot.left()
                    && point.x <= plot.right()
                    && (pos.x - point.x).abs() <= OVERLAY_HIT_TOLERANCE
            }
            _ => false,
        },
        OverlayKind::Rect => match points.as_slice() {
            [a, b] => rect_body_hit(*a, *b, plot, pos),
            _ => false,
        },
        OverlayKind::Fibonacci | OverlayKind::FibRetracement => {
            fibonacci_body_hit(overlay, &points, plot, price_scale, pos)
        }
        OverlayKind::HorizontalRay => match points.as_slice() {
            [a, b] => clip_horizontal_ray_to_rect(*a, *b, plot).is_some_and(|(start, end)| {
                distance_to_segment(pos, start, end) <= OVERLAY_HIT_TOLERANCE
            }),
            _ => false,
        },
        OverlayKind::HorizontalSegment | OverlayKind::VerticalSegment => match points.as_slice() {
            [a, b] => clip_segment_to_rect(*a, *b, plot).is_some_and(|(start, end)| {
                distance_to_segment(pos, start, end) <= OVERLAY_HIT_TOLERANCE
            }),
            _ => false,
        },
        OverlayKind::VerticalRay => match points.as_slice() {
            [a, b] => clip_vertical_ray_to_rect(*a, *b, plot).is_some_and(|(start, end)| {
                distance_to_segment(pos, start, end) <= OVERLAY_HIT_TOLERANCE
            }),
            _ => false,
        },
        OverlayKind::StraightLine => match points.as_slice() {
            [a, b] => clip_infinite_line_to_rect(*a, *b, plot).is_some_and(|(start, end)| {
                distance_to_segment(pos, start, end) <= OVERLAY_HIT_TOLERANCE
            }),
            _ => false,
        },
        OverlayKind::ParallelChannel | OverlayKind::ParallelStraightLine => {
            parallel_body_hit(overlay, &points, plot, pos)
        }
        OverlayKind::Brush => brush_body_hit(&points, plot, pos),
        OverlayKind::SimpleAnnotation | OverlayKind::SimpleTag => {
            let Some(layout) = overlay_text_layout(overlay, &points, plot) else {
                return false;
            };
            point_in_rect(layout.rect, pos)
                || point_distance(pos, layout.anchor) <= OVERLAY_HIT_TOLERANCE
        }
    }
}

fn brush_body_hit(points: &[Point], plot: Rect, pos: Point) -> bool {
    points.windows(2).any(|pair| {
        clip_segment_to_rect(pair[0], pair[1], plot).is_some_and(|(start, end)| {
            distance_to_segment(pos, start, end) <= OVERLAY_HIT_TOLERANCE
        })
    })
}

fn parallel_body_hit(overlay: &Overlay, points: &[Point], plot: Rect, pos: Point) -> bool {
    let [first, second, through] = points else {
        return false;
    };
    if clip_infinite_line_to_rect(*first, *second, plot)
        .is_some_and(|(start, end)| distance_to_segment(pos, start, end) <= OVERLAY_HIT_TOLERANCE)
    {
        return true;
    }
    if clip_parallel_line_to_rect(*first, *second, *through, plot)
        .is_some_and(|(start, end)| distance_to_segment(pos, start, end) <= OVERLAY_HIT_TOLERANCE)
    {
        return true;
    }
    if overlay.kind != OverlayKind::ParallelChannel {
        return false;
    }
    let Some((dx, dy)) = parallel_direction(*first, *second) else {
        return false;
    };
    let signed = dx * (pos.y - first.y) - dy * (pos.x - first.x);
    let shift = dx * (through.y - first.y) - dy * (through.x - first.x);
    signed.is_finite() && shift.is_finite() && signed >= shift.min(0.0) && signed <= shift.max(0.0)
}

fn rect_body_hit(a: Point, b: Point, plot: Rect, pos: Point) -> bool {
    let Some(rect) = normalized_rect(a, b) else {
        return false;
    };
    if point_in_rect(rect, pos) {
        return true;
    }
    for (from, to) in rect_edges(rect) {
        if let Some((start, end)) = clip_segment_to_rect(from, to, plot)
            && distance_to_segment(pos, start, end) <= OVERLAY_HIT_TOLERANCE
        {
            return true;
        }
    }
    false
}

fn fibonacci_body_hit(
    overlay: &Overlay,
    points: &[Point],
    plot: Rect,
    price_scale: &PriceScale,
    pos: Point,
) -> bool {
    let [a, b] = points else {
        return false;
    };
    let (Some(first), Some(second)) = (overlay.anchors.first(), overlay.anchors.get(1)) else {
        return false;
    };
    let x_left = a.x.min(b.x);
    let x_right = a.x.max(b.x);
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut any_level = false;
    for &level in fib_levels(overlay.kind) {
        let price = first.price + level * (second.price - first.price);
        let y = price_to_y(price_scale, price, plot);
        if !y.is_finite() {
            continue;
        }
        any_level = true;
        min_y = min_y.min(y);
        max_y = max_y.max(y);
        if let Some((start, end)) =
            clip_segment_to_rect(Point { x: x_left, y }, Point { x: x_right, y }, plot)
            && distance_to_segment(pos, start, end) <= OVERLAY_HIT_TOLERANCE
        {
            return true;
        }
    }
    any_level && pos.x >= x_left && pos.x <= x_right && pos.y >= min_y && pos.y <= max_y
}
