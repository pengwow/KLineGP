//! Overlay 内部投影、距离与主图裁剪几何（全部为 scene-local 逻辑 px）。

use smallvec::SmallVec;

use super::{DataPoint, Overlay, OverlayKind};
use crate::data::Series;
use crate::geometry::{Point, Rect};
use crate::scale::{PriceScale, Viewport, index_to_x, price_to_y};

/// 当前 viewport / plot / 价格轴是否可安全用于 Overlay 投影。
pub(crate) fn frame_is_valid(viewport: &Viewport, plot: Rect, price_scale: &PriceScale) -> bool {
    plot.is_valid()
        && viewport.bar_width.is_finite()
        && viewport.bar_width > 0.0
        && viewport.right.is_finite()
        && price_scale.validate().is_ok()
}

/// 把一个时间+价格锚点投影为 scene-local 屏幕点；无法有限映射时返回 None。
pub(crate) fn project_point(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    point: DataPoint,
) -> Option<Point> {
    if !point.time_ms.is_finite() || !point.price.is_finite() {
        return None;
    }
    if !plot.is_valid()
        || !viewport.bar_width.is_finite()
        || viewport.bar_width <= 0.0
        || !viewport.right.is_finite()
    {
        return None;
    }
    let index = series.time_to_float_index(point.time_ms)?;
    let x = index_to_x(viewport, index, plot);
    let y = price_to_y(price_scale, point.price, plot);
    (x.is_finite() && y.is_finite()).then_some(Point { x, y })
}

/// 投影全部 Overlay 锚点；锚点数量不符或任一不可投影时返回 None。
pub(crate) fn project_anchors(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    overlay: &Overlay,
) -> Option<SmallVec<[Point; 2]>> {
    if overlay.anchors.len() != overlay.kind.anchor_count() {
        return None;
    }
    let mut points: SmallVec<[Point; 2]> = SmallVec::with_capacity(overlay.anchors.len());
    for anchor in &overlay.anchors {
        points.push(project_point(series, viewport, plot, price_scale, *anchor)?);
    }
    // 水平/垂直线段的“有效手柄位置”：第二锚点沿用首锚点的价格/时间，
    // 与绘制、命中几何保持一致（存储的冗余坐标仍可独立持久化）。
    if points.len() == 2 {
        match overlay.kind {
            OverlayKind::HorizontalRay | OverlayKind::HorizontalSegment => {
                points[1].y = points[0].y;
            }
            OverlayKind::VerticalRay | OverlayKind::VerticalSegment => {
                points[1].x = points[0].x;
            }
            _ => {}
        }
    }
    Some(points)
}

/// 由任意两个对角点构造轴对齐矩形（宽/高为非负）；坐标溢出时返回 None。
pub(crate) fn normalized_rect(a: Point, b: Point) -> Option<Rect> {
    let left = a.x.min(b.x);
    let right = a.x.max(b.x);
    let top = a.y.min(b.y);
    let bottom = a.y.max(b.y);
    let rect = Rect::new(left, top, right - left, bottom - top);
    (rect.x.is_finite() && rect.y.is_finite() && rect.width.is_finite() && rect.height.is_finite())
        .then_some(rect)
}

/// 矩形四条边，顺序为上、右、下、左。
pub(crate) fn rect_edges(rect: Rect) -> [(Point, Point); 4] {
    let top_left = Point {
        x: rect.left(),
        y: rect.top(),
    };
    let top_right = Point {
        x: rect.right(),
        y: rect.top(),
    };
    let bottom_right = Point {
        x: rect.right(),
        y: rect.bottom(),
    };
    let bottom_left = Point {
        x: rect.left(),
        y: rect.bottom(),
    };
    [
        (top_left, top_right),
        (top_right, bottom_right),
        (bottom_right, bottom_left),
        (bottom_left, top_left),
    ]
}

/// 点是否位于矩形内（含边界）。
pub(crate) fn point_in_rect(rect: Rect, point: Point) -> bool {
    point.x >= rect.left()
        && point.x <= rect.right()
        && point.y >= rect.top()
        && point.y <= rect.bottom()
}

/// 两点欧氏距离。
pub(crate) fn point_distance(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// 点到闭线段的最短欧氏距离；退化线段按点距离处理。
pub(crate) fn distance_to_segment(point: Point, a: Point, b: Point) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let length_sq = dx * dx + dy * dy;
    if length_sq == 0.0 || !length_sq.is_finite() {
        return point_distance(point, a);
    }
    let t = ((point.x - a.x) * dx + (point.y - a.y) * dy) / length_sq;
    if !t.is_finite() {
        return f64::INFINITY;
    }
    let t = t.clamp(0.0, 1.0);
    point_distance(
        point,
        Point {
            x: a.x + t * dx,
            y: a.y + t * dy,
        },
    )
}

/// Liang-Barsky 线段裁剪：返回完全位于矩形内的参数区间端点（含边界接触）。
pub(crate) fn clip_segment_to_rect(from: Point, to: Point, rect: Rect) -> Option<(Point, Point)> {
    if !rect.is_valid()
        || !from.x.is_finite()
        || !from.y.is_finite()
        || !to.x.is_finite()
        || !to.y.is_finite()
    {
        return None;
    }
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    let p = [-dx, dx, -dy, dy];
    let q = [
        from.x - rect.left(),
        rect.right() - from.x,
        from.y - rect.top(),
        rect.bottom() - from.y,
    ];
    for index in 0..4 {
        if p[index] == 0.0 {
            if q[index] < 0.0 {
                return None;
            }
        } else {
            let r = q[index] / p[index];
            if p[index] < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    if t0 > t1 {
        return None;
    }
    let clipped_from = Point {
        x: from.x + t0 * dx,
        y: from.y + t0 * dy,
    };
    let clipped_to = Point {
        x: from.x + t1 * dx,
        y: from.y + t1 * dy,
    };
    (clipped_from.x.is_finite()
        && clipped_from.y.is_finite()
        && clipped_to.x.is_finite()
        && clipped_to.y.is_finite())
    .then_some((clipped_from, clipped_to))
}

/// 射线（origin + t * (through - origin)，t >= 0）裁剪到矩形；返回矩内区间的两个端点。
pub(crate) fn clip_ray_to_rect(
    origin: Point,
    through: Point,
    rect: Rect,
) -> Option<(Point, Point)> {
    if !rect.is_valid()
        || !origin.x.is_finite()
        || !origin.y.is_finite()
        || !through.x.is_finite()
        || !through.y.is_finite()
    {
        return None;
    }
    let dx = through.x - origin.x;
    let dy = through.y - origin.y;
    if !dx.is_finite() || !dy.is_finite() {
        return None;
    }
    if dx == 0.0 && dy == 0.0 {
        return point_in_rect(rect, origin).then_some((origin, origin));
    }
    let mut t_min = 0.0_f64;
    let mut t_max = f64::INFINITY;
    let axes = [
        (origin.x, dx, rect.left(), rect.right()),
        (origin.y, dy, rect.top(), rect.bottom()),
    ];
    for (origin_axis, direction, min, max) in axes {
        if direction == 0.0 {
            if origin_axis < min || origin_axis > max {
                return None;
            }
        } else {
            let a = (min - origin_axis) / direction;
            let b = (max - origin_axis) / direction;
            let (near, far) = if a <= b { (a, b) } else { (b, a) };
            t_min = t_min.max(near);
            t_max = t_max.min(far);
            if t_min > t_max {
                return None;
            }
        }
    }
    if !t_min.is_finite() || !t_max.is_finite() || t_min > t_max {
        return None;
    }
    let start = Point {
        x: origin.x + t_min * dx,
        y: origin.y + t_min * dy,
    };
    let end = Point {
        x: origin.x + t_max * dx,
        y: origin.y + t_max * dy,
    };
    (start.x.is_finite() && start.y.is_finite() && end.x.is_finite() && end.y.is_finite())
        .then_some((start, end))
}

/// 水平射线（由 `origin` 起、方向由 `toward.x` 相对 `origin.x` 决定，相等视为向右）
/// 裁剪到矩形；仅在可见 y 范围内且与矩形 x 区间相交时返回矩内线段。
pub(crate) fn clip_horizontal_ray_to_rect(
    origin: Point,
    toward: Point,
    rect: Rect,
) -> Option<(Point, Point)> {
    if !rect.is_valid()
        || !origin.x.is_finite()
        || !origin.y.is_finite()
        || !toward.x.is_finite()
        || origin.y < rect.top()
        || origin.y > rect.bottom()
    {
        return None;
    }
    let (start_x, end_x) = if toward.x >= origin.x {
        if origin.x > rect.right() {
            return None;
        }
        (origin.x.max(rect.left()), rect.right())
    } else {
        if origin.x < rect.left() {
            return None;
        }
        (rect.left(), origin.x.min(rect.right()))
    };
    if !(start_x.is_finite() && end_x.is_finite()) || start_x > end_x {
        return None;
    }
    Some((
        Point {
            x: start_x,
            y: origin.y,
        },
        Point {
            x: end_x,
            y: origin.y,
        },
    ))
}

/// 垂直射线（由 `origin` 起、方向由 `toward.y` 相对 `origin.y` 决定，相等视为向下）
/// 裁剪到矩形；仅在可见 x 范围内且与矩形 y 区间相交时返回矩内线段。
pub(crate) fn clip_vertical_ray_to_rect(
    origin: Point,
    toward: Point,
    rect: Rect,
) -> Option<(Point, Point)> {
    if !rect.is_valid()
        || !origin.x.is_finite()
        || !origin.y.is_finite()
        || !toward.y.is_finite()
        || origin.x < rect.left()
        || origin.x > rect.right()
    {
        return None;
    }
    let (start_y, end_y) = if toward.y >= origin.y {
        if origin.y > rect.bottom() {
            return None;
        }
        (origin.y.max(rect.top()), rect.bottom())
    } else {
        if origin.y < rect.top() {
            return None;
        }
        (rect.top(), origin.y.min(rect.bottom()))
    };
    if !(start_y.is_finite() && end_y.is_finite()) || start_y > end_y {
        return None;
    }
    Some((
        Point {
            x: origin.x,
            y: start_y,
        },
        Point {
            x: origin.x,
            y: end_y,
        },
    ))
}

/// 两点确定的无限直线（双向延长）裁剪到矩形；退化（两点投影重合）或数值不可用返回 None。
///
/// 使用 Liang–Barsky 的无限参数区间版本：对每个轴求 t 的闭区间，再取交集。
/// 矩形有限且方向非零时，交集端点有限；非有限参数/坐标被拒绝，避免把不可靠几何画到屏幕上。
pub(crate) fn clip_infinite_line_to_rect(
    first: Point,
    second: Point,
    rect: Rect,
) -> Option<(Point, Point)> {
    if !rect.is_valid()
        || !first.x.is_finite()
        || !first.y.is_finite()
        || !second.x.is_finite()
        || !second.y.is_finite()
    {
        return None;
    }
    let dx = second.x - first.x;
    let dy = second.y - first.y;
    if !dx.is_finite() || !dy.is_finite() || (dx == 0.0 && dy == 0.0) {
        return None;
    }
    let mut t_min = f64::NEG_INFINITY;
    let mut t_max = f64::INFINITY;
    let axes = [
        (first.x, dx, rect.left(), rect.right()),
        (first.y, dy, rect.top(), rect.bottom()),
    ];
    for (origin_axis, direction, min, max) in axes {
        if direction == 0.0 {
            if origin_axis < min || origin_axis > max {
                return None;
            }
        } else {
            let a = (min - origin_axis) / direction;
            let b = (max - origin_axis) / direction;
            let (near, far) = if a <= b { (a, b) } else { (b, a) };
            if !near.is_finite() || !far.is_finite() {
                return None;
            }
            t_min = t_min.max(near);
            t_max = t_max.min(far);
            if t_min > t_max {
                return None;
            }
        }
    }
    if !t_min.is_finite() || !t_max.is_finite() || t_min > t_max {
        return None;
    }
    let start = Point {
        x: first.x + t_min * dx,
        y: first.y + t_min * dy,
    };
    let end = Point {
        x: first.x + t_max * dx,
        y: first.y + t_max * dy,
    };
    (start.x.is_finite() && start.y.is_finite() && end.x.is_finite() && end.y.is_finite())
        .then_some((start, end))
}

/// 前两锚点给出的非退化屏幕方向；用于构造与基线同方向的平行线。
pub(crate) fn parallel_direction(first: Point, second: Point) -> Option<(f64, f64)> {
    if !first.x.is_finite()
        || !first.y.is_finite()
        || !second.x.is_finite()
        || !second.y.is_finite()
    {
        return None;
    }
    let dx = second.x - first.x;
    let dy = second.y - first.y;
    (dx.is_finite() && dy.is_finite() && (dx != 0.0 || dy != 0.0)).then_some((dx, dy))
}

/// 过 `through`、方向与 `first -> second` 相同的无限直线裁剪到矩形。
///
/// 方向由屏幕投影点给出，因此第二锚点随价格/时间变化后两条线始终在视觉上平行；
/// 退化方向、非有限坐标或不相交时返回 None。
pub(crate) fn clip_parallel_line_to_rect(
    first: Point,
    second: Point,
    through: Point,
    rect: Rect,
) -> Option<(Point, Point)> {
    let (dx, dy) = parallel_direction(first, second)?;
    if !through.x.is_finite() || !through.y.is_finite() {
        return None;
    }
    let toward = Point {
        x: through.x + dx,
        y: through.y + dy,
    };
    clip_infinite_line_to_rect(through, toward, rect)
}

/// 把矩形裁剪到两条平行线之间的闭带，返回凸多边形顶点（场景顺序）。
///
/// 第一条线经过 `first`/`second`，第二条线经过 `through` 且方向相同。两线重合、
/// 方向退化、非有限坐标、无效矩形或面积为零时返回 None；两线都在矩形外但仍夹住
/// 整个矩形时仍可返回裁剪后的矩形多边形。
pub(crate) fn clipped_parallel_band_polygon(
    first: Point,
    second: Point,
    through: Point,
    rect: Rect,
) -> Option<Vec<Point>> {
    let (dx, dy) = parallel_direction(first, second)?;
    if !rect.is_valid()
        || !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.width.is_finite()
        || !rect.height.is_finite()
        || !through.x.is_finite()
        || !through.y.is_finite()
    {
        return None;
    }
    // f(P) = cross(direction, P - first) = a*x + b*y + c。
    let a = -dy;
    let b = dx;
    let c = dy * first.x - dx * first.y;
    let shift = dx * (through.y - first.y) - dy * (through.x - first.x);
    if !a.is_finite() || !b.is_finite() || !c.is_finite() || !shift.is_finite() || shift == 0.0 {
        return None;
    }
    let low = shift.min(0.0);
    let high = shift.max(0.0);
    let mut polygon = vec![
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
    // f(P) - low >= 0。
    polygon = clip_polygon_half_plane(&polygon, a, b, c - low);
    // high - f(P) >= 0。
    polygon = clip_polygon_half_plane(&polygon, -a, -b, high - c);
    if polygon.len() < 3 {
        return None;
    }
    let area2: f64 = (0..polygon.len())
        .map(|index| {
            let p = polygon[index];
            let q = polygon[(index + 1) % polygon.len()];
            p.x * q.y - q.x * p.y
        })
        .sum();
    (area2.is_finite() && area2.abs() > 1e-9).then_some(polygon)
}

/// 用 `a*x + b*y + c >= 0` 的半平面裁剪凸多边形（Sutherland–Hodgman）。
fn clip_polygon_half_plane(input: &[Point], a: f64, b: f64, c: f64) -> Vec<Point> {
    let Some(&last) = input.last() else {
        return Vec::new();
    };
    let mut output = Vec::with_capacity(input.len() + 1);
    let mut previous = last;
    let mut previous_value = a * previous.x + b * previous.y + c;
    for &current in input {
        let current_value = a * current.x + b * current.y + c;
        let previous_inside = previous_value >= 0.0;
        let current_inside = current_value >= 0.0;
        if previous_inside != current_inside {
            let denominator = previous_value - current_value;
            if denominator != 0.0 && denominator.is_finite() {
                let t = (previous_value / denominator).clamp(0.0, 1.0);
                let intersection = Point {
                    x: previous.x + t * (current.x - previous.x),
                    y: previous.y + t * (current.y - previous.y),
                };
                if intersection.x.is_finite() && intersection.y.is_finite() {
                    output.push(intersection);
                }
            }
        }
        if current_inside {
            output.push(current);
        }
        previous = current;
        previous_value = current_value;
    }
    output
}
