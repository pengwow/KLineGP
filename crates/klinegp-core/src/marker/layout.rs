//! 标记锚点解析、气泡几何与同侧碰撞布局。
//!
//! 所有输入坐标均为 scene-local 逻辑 px；只处理主图 plot 与主价格比例尺，
//! 输出按宿主列表顺序排列的最终气泡矩形，供绘制与命中共同使用。

use crate::data::Series;
use crate::geometry::{Point, Rect};
use crate::overlay::text::text_width;
use crate::scale::{PriceScale, Viewport, index_to_x, price_to_y, x_to_index};

use super::{
    ChartMarker, MARKER_ANCHOR_GAP, MARKER_BUBBLE_HEIGHT, MARKER_BUBBLE_PAD_X, MARKER_EDGE_MARGIN,
    MARKER_FONT_SIZE, MARKER_LABEL_MAX_CHARS, MARKER_STACK_GAP, MarkerAnchor, MarkerId, MarkerSide,
};

/// 最终布局成功的一个标记气泡。
#[derive(Clone, Debug, PartialEq)]
pub struct MarkerBubbleLayout {
    /// 宿主指定的标记 id。
    pub id: MarkerId,
    /// 锚点投影（bar 中心 + high/low，或 Point 的连续映射结果）。
    pub anchor: Point,
    /// 已做水平 clamp 与同侧避让后的气泡矩形（也是命中矩形）。
    pub bubble_rect: Rect,
    /// 引线从锚点连到气泡矩形的最近点。
    pub leader_end: Point,
    /// 主题 series_palette 的颜色下标。
    pub color_index: u8,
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

fn resolve_anchor(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    anchor: &MarkerAnchor,
) -> Option<Point> {
    let (time_ms, x, price) = match *anchor {
        MarkerAnchor::Bar { time_ms, side } => {
            let index = exact_bar_index(series, time_ms)?;
            let bar = series.get(index)?;
            let price = match side {
                MarkerSide::Above => bar.high,
                MarkerSide::Below => bar.low,
            };
            (time_ms, index_to_x(viewport, index as f64, plot), price)
        }
        MarkerAnchor::Point { time_ms, price, .. } => {
            let index = series.time_to_float_index(time_ms)?;
            (time_ms, index_to_x(viewport, index, plot), price)
        }
    };
    let _ = time_ms;
    let y = price_to_y(price_scale, price, plot);
    let point = Point { x, y };
    point_in_plot(plot, point).then_some(point)
}

fn visible_time_window(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    max_bubble_width: f64,
) -> Option<(f64, f64)> {
    let left_x = plot.left() - max_bubble_width;
    let right_x = plot.right() + max_bubble_width;
    let left_index = x_to_index(viewport, left_x, plot);
    let right_index = x_to_index(viewport, right_x, plot);
    let left_time = series.float_index_to_time(left_index)?;
    let right_time = series.float_index_to_time(right_index)?;
    (left_time.is_finite() && right_time.is_finite() && left_time <= right_time)
        .then_some((left_time, right_time))
}

/// 按锚点时间排序后二分找出可能落在可见区（含最大气泡宽度余量）的宿主下标，
/// 再恢复宿主顺序。这里只做候选裁剪，不含命中/锚点是否合法的判定。
fn visible_candidate_indices(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    markers: &[ChartMarker],
) -> Vec<usize> {
    let mut by_time: Vec<(f64, usize)> = markers
        .iter()
        .enumerate()
        .filter_map(|(index, marker)| {
            let time = anchor_time(&marker.anchor);
            time.is_finite().then_some((time, index))
        })
        .collect();
    by_time.sort_by(|left, right| {
        left.0
            .total_cmp(&right.0)
            .then_with(|| left.1.cmp(&right.1))
    });
    let max_bubble_width =
        MARKER_FONT_SIZE * MARKER_LABEL_MAX_CHARS as f64 + 2.0 * MARKER_BUBBLE_PAD_X;
    let Some((left_time, right_time)) =
        visible_time_window(series, viewport, plot, max_bubble_width)
    else {
        let mut indices: Vec<usize> = by_time.iter().map(|&(_, index)| index).collect();
        indices.sort_unstable();
        return indices;
    };
    let start = by_time.partition_point(|(time, _)| *time < left_time);
    let end = by_time.partition_point(|(time, _)| *time <= right_time);
    let mut indices: Vec<usize> = by_time[start..end]
        .iter()
        .map(|&(_, index)| index)
        .collect();
    indices.sort_unstable();
    indices
}

fn base_bubble_rect(anchor: Point, side: MarkerSide, width: f64, plot: Rect) -> Option<Rect> {
    let inner = Rect::new(
        plot.left() + MARKER_EDGE_MARGIN,
        plot.top() + MARKER_EDGE_MARGIN,
        plot.width - 2.0 * MARKER_EDGE_MARGIN,
        plot.height - 2.0 * MARKER_EDGE_MARGIN,
    );
    if !inner.is_valid() || !width.is_finite() || width > inner.width {
        return None;
    }
    let max_left = inner.right() - width;
    if max_left < inner.left() {
        return None;
    }
    let x = (anchor.x - width / 2.0).clamp(inner.left(), max_left);
    let top = match side {
        MarkerSide::Above => anchor.y - MARKER_ANCHOR_GAP - MARKER_BUBBLE_HEIGHT,
        MarkerSide::Below => anchor.y + MARKER_ANCHOR_GAP,
    };
    Some(Rect::new(x, top, width, MARKER_BUBBLE_HEIGHT))
}

fn nearest_point_on_rect(rect: Rect, point: Point) -> Point {
    Point {
        x: point.x.clamp(rect.left(), rect.right()),
        y: point.y.clamp(rect.top(), rect.bottom()),
    }
}

/// 对当前 series/viewport/plot/price_scale 求解全部可绘制标记的气泡布局。
///
/// 输入 markers 不必已排序；输出按宿主列表顺序排列，同名 id 不在此处再次校验。
/// 缺少精确 bar、锚点出 plot、气泡过宽或无同侧避让空间时该标记被跳过（不产生输出）。
pub fn layout_marker_bubbles(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    markers: &[ChartMarker],
) -> Vec<MarkerBubbleLayout> {
    if markers.is_empty()
        || series.is_empty()
        || !plot.is_valid()
        || !viewport.bar_width.is_finite()
        || viewport.bar_width <= 0.0
        || !viewport.right.is_finite()
    {
        return Vec::new();
    }
    let candidates = visible_candidate_indices(series, viewport, plot, markers);
    if candidates.is_empty() {
        return Vec::new();
    }
    let inner = Rect::new(
        plot.left() + MARKER_EDGE_MARGIN,
        plot.top() + MARKER_EDGE_MARGIN,
        plot.width - 2.0 * MARKER_EDGE_MARGIN,
        plot.height - 2.0 * MARKER_EDGE_MARGIN,
    );
    let mut placed_above: Vec<Rect> = Vec::new();
    let mut placed_below: Vec<Rect> = Vec::new();
    let mut output = Vec::new();

    for index in candidates {
        let marker = &markers[index];
        let (side, _price) = match marker.anchor {
            MarkerAnchor::Bar { side, .. } | MarkerAnchor::Point { side, .. } => (side, 0.0),
        };
        let Some(anchor) = resolve_anchor(series, viewport, plot, price_scale, &marker.anchor)
        else {
            continue;
        };
        let width = text_width(&marker.label) + 2.0 * MARKER_BUBBLE_PAD_X;
        let Some(mut rect) = base_bubble_rect(anchor, side, width, plot) else {
            continue;
        };

        let placed = match side {
            MarkerSide::Above => &mut placed_above,
            MarkerSide::Below => &mut placed_below,
        };
        let mut fits = true;
        loop {
            let next_top = match side {
                MarkerSide::Above => {
                    let blocker_top = placed
                        .iter()
                        .filter(|other| rects_intersect(rect, **other))
                        .map(|other| other.top())
                        .fold(f64::INFINITY, f64::min);
                    if !blocker_top.is_finite() {
                        None
                    } else {
                        Some(blocker_top - MARKER_STACK_GAP - MARKER_BUBBLE_HEIGHT)
                    }
                }
                MarkerSide::Below => {
                    let blocker_bottom = placed
                        .iter()
                        .filter(|other| rects_intersect(rect, **other))
                        .map(|other| other.bottom())
                        .fold(f64::NEG_INFINITY, f64::max);
                    if !blocker_bottom.is_finite() {
                        None
                    } else {
                        Some(blocker_bottom + MARKER_STACK_GAP)
                    }
                }
            };
            let Some(next_top) = next_top else {
                break;
            };
            rect.y = next_top;
            if !rect_inside(inner, rect) {
                fits = false;
                break;
            }
        }
        if !fits || !rect_inside(inner, rect) {
            continue;
        }
        placed.push(rect);
        output.push(MarkerBubbleLayout {
            id: marker.id,
            anchor,
            bubble_rect: rect,
            leader_end: nearest_point_on_rect(rect, anchor),
            color_index: marker.style.color_index,
        });
    }
    output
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
}
