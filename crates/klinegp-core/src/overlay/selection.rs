//! 框选命中几何：复用 Overlay 投影/裁剪/文本布局，返回与选择矩形相交的可见对象。

use super::geometry::{
    clip_horizontal_ray_to_rect, clip_infinite_line_to_rect, clip_parallel_line_to_rect,
    clip_ray_to_rect, clip_segment_to_rect, clip_vertical_ray_to_rect,
    clipped_parallel_band_polygon, frame_is_valid, normalized_rect, project_anchors,
};
use super::text::overlay_text_layout;
use super::{Overlay, OverlayId, OverlayKind, fib_levels};
use crate::data::Series;
use crate::geometry::{Point, Rect};
use crate::scale::{PriceScale, Viewport, price_to_y};

fn rects_intersect(a: Rect, b: Rect) -> bool {
    a.left() <= b.right() && a.right() >= b.left() && a.top() <= b.bottom() && a.bottom() >= b.top()
}

fn segment_intersects_rect(from: Point, to: Point, rect: Rect) -> bool {
    clip_segment_to_rect(from, to, rect).is_some()
}

fn point_in_polygon(point: Point, polygon: &[Point]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut sign = 0_i8;
    for index in 0..polygon.len() {
        let a = polygon[index];
        let b = polygon[(index + 1) % polygon.len()];
        let cross = (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x);
        if !cross.is_finite() {
            return false;
        }
        if cross > 0.0 {
            if sign < 0 {
                return false;
            }
            sign = 1;
        } else if cross < 0.0 {
            if sign > 0 {
                return false;
            }
            sign = -1;
        }
    }
    true
}

fn polygon_intersects_rect(polygon: &[Point], rect: Rect) -> bool {
    if polygon.iter().any(|point| {
        point.x >= rect.left()
            && point.x <= rect.right()
            && point.y >= rect.top()
            && point.y <= rect.bottom()
    }) {
        return true;
    }
    let corners = [
        Point {
            x: rect.left(),
            y: rect.top(),
        },
        Point {
            x: rect.right(),
            y: rect.top(),
        },
        Point {
            x: rect.right(),
            y: rect.bottom(),
        },
        Point {
            x: rect.left(),
            y: rect.bottom(),
        },
    ];
    if corners
        .iter()
        .any(|corner| point_in_polygon(*corner, polygon))
    {
        return true;
    }
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .take(polygon.len())
        .any(|(from, to)| segment_intersects_rect(*from, *to, rect))
}

/// 返回与 `rect` 相交或包含于其中的可见 Overlay id（按绘制顺序）。
///
/// 只读当前视口/价格比例尺，不修改任何状态；隐藏或非法对象跳过，锁定对象允许被选中。
/// 选择矩形先规范化为轴对齐并裁剪到 plot；退化矩形（宽或高为 0）按极小厚度处理。
pub fn select_overlays_in_rect(
    overlays: &[Overlay],
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    rect: Rect,
) -> Vec<OverlayId> {
    if !plot.is_valid() || !frame_is_valid(viewport, plot, price_scale) {
        return Vec::new();
    }
    let Some(normalized) = normalized_rect(
        Point {
            x: rect.left(),
            y: rect.top(),
        },
        Point {
            x: rect.right(),
            y: rect.bottom(),
        },
    ) else {
        return Vec::new();
    };
    let left = normalized.left().max(plot.left());
    let right = normalized.right().min(plot.right());
    let top = normalized.top().max(plot.top());
    let bottom = normalized.bottom().min(plot.bottom());
    if right < left || bottom < top {
        return Vec::new();
    }
    let selection = Rect::new(
        left,
        top,
        (right - left).max(1e-9),
        (bottom - top).max(1e-9),
    );
    let mut selected = Vec::new();
    for overlay in overlays {
        if !overlay.visible || overlay.validate().is_err() {
            continue;
        }
        let Some(points) = project_anchors(series, viewport, plot, price_scale, overlay) else {
            continue;
        };
        let anchor_inside = points.iter().any(|point| {
            point.x >= selection.left()
                && point.x <= selection.right()
                && point.y >= selection.top()
                && point.y <= selection.bottom()
        });
        if anchor_inside || overlay_intersects_rect(overlay, &points, plot, price_scale, selection)
        {
            selected.push(overlay.id);
        }
    }
    selected
}

fn overlay_intersects_rect(
    overlay: &Overlay,
    points: &[Point],
    plot: Rect,
    price_scale: &PriceScale,
    selection: Rect,
) -> bool {
    match overlay.kind {
        OverlayKind::TrendLine => match points {
            [a, b] => clip_segment_to_rect(*a, *b, plot)
                .is_some_and(|(from, to)| segment_intersects_rect(from, to, selection)),
            _ => false,
        },
        OverlayKind::Ray => match points {
            [a, b] => clip_ray_to_rect(*a, *b, plot)
                .is_some_and(|(from, to)| segment_intersects_rect(from, to, selection)),
            _ => false,
        },
        OverlayKind::HorizontalLine | OverlayKind::PriceLine => match points {
            [point] => {
                point.y >= plot.top()
                    && point.y <= plot.bottom()
                    && segment_intersects_rect(
                        Point {
                            x: plot.left(),
                            y: point.y,
                        },
                        Point {
                            x: plot.right(),
                            y: point.y,
                        },
                        selection,
                    )
            }
            _ => false,
        },
        OverlayKind::VerticalLine => match points {
            [point] => {
                point.x >= plot.left()
                    && point.x <= plot.right()
                    && segment_intersects_rect(
                        Point {
                            x: point.x,
                            y: plot.top(),
                        },
                        Point {
                            x: point.x,
                            y: plot.bottom(),
                        },
                        selection,
                    )
            }
            _ => false,
        },
        OverlayKind::Rect => match points {
            [a, b] => normalized_rect(*a, *b).is_some_and(|body| {
                let left = body.left().max(plot.left());
                let right = body.right().min(plot.right());
                let top = body.top().max(plot.top());
                let bottom = body.bottom().min(plot.bottom());
                if right < left || bottom < top {
                    return false;
                }
                rects_intersect(
                    Rect::new(
                        left,
                        top,
                        (right - left).max(1e-9),
                        (bottom - top).max(1e-9),
                    ),
                    selection,
                )
            }),
            _ => false,
        },
        OverlayKind::Fibonacci | OverlayKind::FibRetracement => {
            fibonacci_intersects(overlay, points, plot, price_scale, selection)
        }
        OverlayKind::HorizontalRay => match points {
            [a, b] => clip_horizontal_ray_to_rect(*a, *b, plot)
                .is_some_and(|(from, to)| segment_intersects_rect(from, to, selection)),
            _ => false,
        },
        OverlayKind::HorizontalSegment | OverlayKind::VerticalSegment => match points {
            [a, b] => clip_segment_to_rect(*a, *b, plot)
                .is_some_and(|(from, to)| segment_intersects_rect(from, to, selection)),
            _ => false,
        },
        OverlayKind::VerticalRay => match points {
            [a, b] => clip_vertical_ray_to_rect(*a, *b, plot)
                .is_some_and(|(from, to)| segment_intersects_rect(from, to, selection)),
            _ => false,
        },
        OverlayKind::StraightLine => match points {
            [a, b] => clip_infinite_line_to_rect(*a, *b, plot)
                .is_some_and(|(from, to)| segment_intersects_rect(from, to, selection)),
            _ => false,
        },
        OverlayKind::ParallelChannel | OverlayKind::ParallelStraightLine => {
            parallel_intersects(overlay, points, plot, selection)
        }
        OverlayKind::Brush => points.windows(2).any(|pair| {
            clip_segment_to_rect(pair[0], pair[1], plot)
                .is_some_and(|(from, to)| segment_intersects_rect(from, to, selection))
        }),
        OverlayKind::SimpleAnnotation | OverlayKind::SimpleTag => {
            overlay_text_layout(overlay, points, plot).is_some_and(|layout| {
                rects_intersect(layout.rect, selection)
                    || segment_intersects_rect(layout.anchor, layout.leader_end, selection)
            })
        }
    }
}

fn fibonacci_intersects(
    overlay: &Overlay,
    points: &[Point],
    plot: Rect,
    price_scale: &PriceScale,
    selection: Rect,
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
    for &level in fib_levels(overlay.kind) {
        let price = first.price + level * (second.price - first.price);
        let y = price_to_y(price_scale, price, plot);
        if !y.is_finite() {
            continue;
        }
        min_y = min_y.min(y);
        max_y = max_y.max(y);
        if clip_segment_to_rect(Point { x: x_left, y }, Point { x: x_right, y }, plot)
            .is_some_and(|(from, to)| segment_intersects_rect(from, to, selection))
        {
            return true;
        }
    }
    if overlay.style.fill && min_y.is_finite() && max_y.is_finite() {
        let left = x_left.max(plot.left());
        let right = x_right.min(plot.right());
        let top = min_y.max(plot.top());
        let bottom = max_y.min(plot.bottom());
        if right >= left && bottom >= top {
            let band = Rect::new(
                left,
                top,
                (right - left).max(1e-9),
                (bottom - top).max(1e-9),
            );
            if rects_intersect(band, selection) {
                return true;
            }
        }
    }
    false
}

fn parallel_intersects(overlay: &Overlay, points: &[Point], plot: Rect, selection: Rect) -> bool {
    let [first, second, through] = points else {
        return false;
    };
    if clip_infinite_line_to_rect(*first, *second, plot)
        .is_some_and(|(from, to)| segment_intersects_rect(from, to, selection))
    {
        return true;
    }
    if clip_parallel_line_to_rect(*first, *second, *through, plot)
        .is_some_and(|(from, to)| segment_intersects_rect(from, to, selection))
    {
        return true;
    }
    if overlay.kind != OverlayKind::ParallelChannel || !overlay.style.fill {
        return false;
    }
    clipped_parallel_band_polygon(*first, *second, *through, plot)
        .is_some_and(|polygon| polygon_intersects_rect(&polygon, selection))
}
