//! P6 Overlay 场景构建：Layer::Overlay 的线、射线、水平/垂直线、矩形、Fib 与选中手柄。

use super::builder::SceneBuilder;
use super::layer::{ClipId, Layer};
use super::prim::{Dash, Prim, TextAlign, TextBaseline};
use crate::data::Series;
use crate::geometry::{Point, Rect};
use crate::overlay::geometry::{
    clip_ray_to_rect, clip_segment_to_rect, frame_is_valid, normalized_rect, project_anchors,
    rect_edges,
};
use crate::overlay::{
    OVERLAY_FILL_ALPHA, OVERLAY_HANDLE_RADIUS, OVERLAY_LABEL_FONT_SIZE, Overlay, OverlayId,
    OverlayKind, OverlayLineStyle, fib_levels,
};
use crate::scale::{PriceScale, Viewport, price_to_y};
use crate::theme::{Color, Theme};

const DASH_ON: f64 = 6.0;
const DASH_OFF: f64 = 4.0;
const LABEL_RIGHT_PADDING: f64 = 4.0;

fn dash_for(style: OverlayLineStyle) -> Option<Dash> {
    match style {
        OverlayLineStyle::Solid => None,
        OverlayLineStyle::Dashed => Some(Dash {
            on: DASH_ON,
            off: DASH_OFF,
        }),
    }
}

fn fill_color(color: Color) -> Color {
    Color {
        a: OVERLAY_FILL_ALPHA,
        ..color
    }
}

fn rects_intersect(a: Rect, b: Rect) -> bool {
    a.left() <= b.right() && a.right() >= b.left() && a.top() <= b.bottom() && a.bottom() >= b.top()
}

fn format_fib_label(level: f64) -> String {
    let pct = level * 100.0;
    let rounded = (pct * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0}%")
    } else {
        format!("{rounded:.1}%")
    }
}

struct Painter<'a> {
    builder: &'a mut SceneBuilder,
    clip: ClipId,
    plot: Rect,
    price_scale: &'a PriceScale,
    color: Color,
    width: f64,
    dash: Option<Dash>,
    fill: bool,
    show_labels: bool,
}

impl Painter<'_> {
    fn line(&mut self, from: Point, to: Point) {
        self.builder.push(
            Layer::Overlay,
            Some(self.clip),
            Prim::Line {
                from,
                to,
                width: self.width,
                color: self.color,
                dash: self.dash,
            },
        );
    }

    fn draw_body(&mut self, overlay: &Overlay, points: &[Point]) -> usize {
        match overlay.kind {
            OverlayKind::TrendLine => {
                let [a, b] = points else {
                    return 0;
                };
                if let Some((from, to)) = clip_segment_to_rect(*a, *b, self.plot) {
                    self.line(from, to);
                    1
                } else {
                    0
                }
            }
            OverlayKind::Ray => {
                let [a, b] = points else {
                    return 0;
                };
                if let Some((from, to)) = clip_ray_to_rect(*a, *b, self.plot) {
                    self.line(from, to);
                    1
                } else {
                    0
                }
            }
            OverlayKind::HorizontalLine => {
                let [point] = points else {
                    return 0;
                };
                if point.y >= self.plot.top() && point.y <= self.plot.bottom() {
                    self.line(
                        Point {
                            x: self.plot.left(),
                            y: point.y,
                        },
                        Point {
                            x: self.plot.right(),
                            y: point.y,
                        },
                    );
                    1
                } else {
                    0
                }
            }
            OverlayKind::VerticalLine => {
                let [point] = points else {
                    return 0;
                };
                if point.x >= self.plot.left() && point.x <= self.plot.right() {
                    self.line(
                        Point {
                            x: point.x,
                            y: self.plot.top(),
                        },
                        Point {
                            x: point.x,
                            y: self.plot.bottom(),
                        },
                    );
                    1
                } else {
                    0
                }
            }
            OverlayKind::Rect => {
                let [a, b] = points else {
                    return 0;
                };
                self.draw_rect(*a, *b)
            }
            OverlayKind::Fibonacci | OverlayKind::FibRetracement => {
                let [a, b] = points else {
                    return 0;
                };
                self.draw_fibonacci(overlay, *a, *b)
            }
        }
    }

    fn draw_rect(&mut self, a: Point, b: Point) -> usize {
        let Some(rect) = normalized_rect(a, b) else {
            return 0;
        };
        let mut count = 0_usize;
        if self.fill && rects_intersect(rect, self.plot) {
            self.builder.push(
                Layer::Overlay,
                Some(self.clip),
                Prim::Quad {
                    rect,
                    color: fill_color(self.color),
                    corner_radius: 0.0,
                },
            );
            count += 1;
        }
        for (from, to) in rect_edges(rect) {
            if let Some((from, to)) = clip_segment_to_rect(from, to, self.plot) {
                self.line(from, to);
                count += 1;
            }
        }
        count
    }

    fn draw_fibonacci(&mut self, overlay: &Overlay, a: Point, b: Point) -> usize {
        let (Some(first), Some(second)) = (overlay.anchors.first(), overlay.anchors.get(1)) else {
            return 0;
        };
        let x_left = a.x.min(b.x);
        let x_right = a.x.max(b.x);
        let mut count = 0_usize;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut labels: Vec<(f64, f64)> = Vec::new();

        for &level in fib_levels(overlay.kind) {
            let price = first.price + level * (second.price - first.price);
            let y = price_to_y(self.price_scale, price, self.plot);
            if !y.is_finite() {
                continue;
            }
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            let Some((from, to)) =
                clip_segment_to_rect(Point { x: x_left, y }, Point { x: x_right, y }, self.plot)
            else {
                continue;
            };
            self.line(from, to);
            count += 1;
            if self.show_labels {
                labels.push((level, y));
            }
        }

        if self.fill && min_y <= max_y {
            let left = x_left.max(self.plot.left());
            let right = x_right.min(self.plot.right());
            let top = min_y.max(self.plot.top());
            let bottom = max_y.min(self.plot.bottom());
            if left < right && top < bottom {
                self.builder.push(
                    Layer::Overlay,
                    Some(self.clip),
                    Prim::Quad {
                        rect: Rect::new(left, top, right - left, bottom - top),
                        color: fill_color(self.color),
                        corner_radius: 0.0,
                    },
                );
                count += 1;
            }
        }

        if self.show_labels {
            for (level, y) in labels {
                let x = x_right.min(self.plot.right()) - LABEL_RIGHT_PADDING;
                if !x.is_finite() {
                    continue;
                }
                self.builder.push(
                    Layer::Overlay,
                    Some(self.clip),
                    Prim::Text {
                        pos: Point { x, y },
                        text: format_fib_label(level).into(),
                        size: OVERLAY_LABEL_FONT_SIZE,
                        color: self.color,
                        align: TextAlign::Right,
                        baseline: TextBaseline::Middle,
                    },
                );
                count += 1;
            }
        }
        count
    }
}

fn draw_handles(
    builder: &mut SceneBuilder,
    clip: ClipId,
    points: &[Point],
    color: Color,
    locked: bool,
    theme: &Theme,
) -> usize {
    let handle_color = if locked { theme.axis_text } else { color };
    let radius = OVERLAY_HANDLE_RADIUS;
    let mut count = 0_usize;
    for point in points {
        if !point.x.is_finite() || !point.y.is_finite() {
            continue;
        }
        builder.push(
            Layer::Overlay,
            Some(clip),
            Prim::Quad {
                rect: Rect::new(
                    point.x - radius,
                    point.y - radius,
                    radius * 2.0,
                    radius * 2.0,
                ),
                color: handle_color,
                corner_radius: radius,
            },
        );
        count += 1;
    }
    count
}

/// 把所有可见 Overlay 追加到 `SceneBuilder` 的 `Layer::Overlay` 并裁剪到主图 `plot`。
///
/// - `overlays` 按数组顺序即绘制顺序；所有图元 `layer = Layer::Overlay` 且
///   `clip = Some(builder.clip(plot))`，坐标为 scene-local 逻辑 px。
/// - TrendLine/Ray 几何裁剪到 plot；Horizontal/VerticalLine 横跨/纵贯 plot；
///   Rect 绘制（`fill` 时）半透明填充 + 四边边框；Fibonacci/FibRetracement 按
///   固定水平位绘制水平线与（`show_labels` 时）百分比标签，`fill` 时填充带内。
/// - `selected` 指向的可见对象绘制每个锚点的手柄（半径 4.5px）；未锁定时取
///   调色板主色，锁定时用 `theme.axis_text` 次要色。
/// - 不可见对象不绘制；`Overlay::validate()` 失败的不可见/非法对象跳过，非有限
///   锚点或不可投影数据不 panic 且不产出图元。
///
/// 返回实际 push 的图元数。viewport/plot/价格轴非法或没有可见合法对象时返回 0。
#[allow(clippy::too_many_arguments)]
pub fn build_overlays(
    builder: &mut SceneBuilder,
    overlays: &[Overlay],
    selected: Option<OverlayId>,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    theme: &Theme,
) -> usize {
    if !frame_is_valid(viewport, plot, price_scale) || overlays.is_empty() {
        return 0;
    }
    let has_visible_valid = overlays
        .iter()
        .any(|overlay| overlay.visible && overlay.validate().is_ok());
    if !has_visible_valid {
        return 0;
    }
    let clip = builder.clip(plot);
    let mut count = 0_usize;

    for overlay in overlays {
        if !overlay.visible || overlay.validate().is_err() {
            continue;
        }
        let Some(points) = project_anchors(series, viewport, plot, price_scale, overlay) else {
            continue;
        };
        let Some(color) = theme
            .series_palette
            .get(usize::from(overlay.style.color_index))
            .copied()
        else {
            continue;
        };
        let mut painter = Painter {
            builder,
            clip,
            plot,
            price_scale,
            color,
            width: overlay.style.line_width,
            dash: dash_for(overlay.style.line_style),
            fill: overlay.style.fill,
            show_labels: overlay.style.show_labels,
        };
        count += painter.draw_body(overlay, &points);

        if selected == Some(overlay.id) {
            count += draw_handles(builder, clip, &points, color, overlay.locked, theme);
        }
    }
    count
}
