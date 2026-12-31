//! P6 Overlay 场景构建：Layer::Overlay 的线、射线、水平/垂直线、矩形、Fib 与选中手柄。
//! 首批固定锚点扩展：水平/垂直射线与线段、直线、带价格轴标签的价格线。
//! 自由画笔按顺序连接任意多个锚点，是无填充、无手柄的开放折线。
//! 文本标注/标签为单锚点：圆点、引线与主题着色的单行文本/圆角标签。

use super::builder::SceneBuilder;
use super::layer::{ClipId, Layer};
use super::prim::{Dash, Prim, TextAlign, TextBaseline};
use crate::data::Series;
use crate::format::DisplayOptions;
use crate::geometry::{Point, Rect};
use crate::overlay::geometry::{
    clip_horizontal_ray_to_rect, clip_infinite_line_to_rect, clip_parallel_line_to_rect,
    clip_ray_to_rect, clip_segment_to_rect, clip_vertical_ray_to_rect,
    clipped_parallel_band_polygon, frame_is_valid, normalized_rect, project_anchors, rect_edges,
};
use crate::overlay::text::{ANNOTATION_MARKER_RADIUS, TAG_CORNER_RADIUS, overlay_text_layout};
use crate::overlay::{
    OVERLAY_FILL_ALPHA, OVERLAY_HANDLE_RADIUS, OVERLAY_LABEL_FONT_SIZE, OVERLAY_TEXT_FONT_SIZE,
    Overlay, OverlayId, OverlayKind, OverlayLineStyle, fib_levels,
};
use crate::scale::{PriceScale, Viewport, price_to_y};
use crate::scene::crosshair::{
    AXIS_BUBBLE_CORNER_RADIUS, AXIS_BUBBLE_HEIGHT, TOOLTIP_FONT_SIZE, clamp_bounds,
    estimate_text_width,
};
use crate::theme::{Color, Theme};

const DASH_ON: f64 = 6.0;
const DASH_OFF: f64 = 4.0;
const DOT_ON: f64 = 1.5;
const DOT_OFF: f64 = 3.0;
const LABEL_RIGHT_PADDING: f64 = 4.0;
const PRICE_LABEL_PAD_X: f64 = 8.0;
const SELECTION_FRAME_PADDING: f64 = 4.0;
const SELECTION_FRAME_WIDTH: f64 = 1.0;

/// 渲染 Overlay 时与价格轴标签相关的附加几何/格式上下文（`klinegp-gpui` 在完整场景中传入）。
///
/// 不传入时（旧 [`build_overlays`] 路径）所有既有几何保持不变，仅没有 `PriceLine` 的价格轴标签。
#[derive(Clone, Copy, Debug)]
pub struct OverlayRenderContext<'a> {
    /// 主图右侧价格轴矩形（scene-local 逻辑 px）；用于放置 `PriceLine` 数值标签。
    pub price_axis: Rect,
    /// 价格标签格式（复用当前展示精度/千分位/尾零折叠选项）。
    pub display: &'a DisplayOptions,
}

fn dash_for(style: OverlayLineStyle) -> Option<Dash> {
    match style {
        OverlayLineStyle::Solid => None,
        OverlayLineStyle::Dashed => Some(Dash {
            on: DASH_ON,
            off: DASH_OFF,
        }),
        OverlayLineStyle::Dotted => Some(Dash {
            on: DOT_ON,
            off: DOT_OFF,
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
    theme: &'a Theme,
    price_axis: Option<Rect>,
    display: Option<&'a DisplayOptions>,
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
            OverlayKind::HorizontalLine | OverlayKind::PriceLine => {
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
                    let mut count = 1_usize;
                    if overlay.kind == OverlayKind::PriceLine {
                        count += self.draw_price_label(overlay, *point);
                    }
                    count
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
            OverlayKind::HorizontalRay => {
                let [a, b] = points else {
                    return 0;
                };
                if let Some((from, to)) = clip_horizontal_ray_to_rect(*a, *b, self.plot) {
                    self.line(from, to);
                    1
                } else {
                    0
                }
            }
            OverlayKind::HorizontalSegment | OverlayKind::VerticalSegment => {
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
            OverlayKind::VerticalRay => {
                let [a, b] = points else {
                    return 0;
                };
                if let Some((from, to)) = clip_vertical_ray_to_rect(*a, *b, self.plot) {
                    self.line(from, to);
                    1
                } else {
                    0
                }
            }
            OverlayKind::StraightLine => {
                let [a, b] = points else {
                    return 0;
                };
                if let Some((from, to)) = clip_infinite_line_to_rect(*a, *b, self.plot) {
                    self.line(from, to);
                    1
                } else {
                    0
                }
            }
            OverlayKind::ParallelChannel | OverlayKind::ParallelStraightLine => {
                let [first, second, through] = points else {
                    return 0;
                };
                self.draw_parallel(
                    overlay.kind == OverlayKind::ParallelChannel,
                    *first,
                    *second,
                    *through,
                )
            }
            OverlayKind::Brush => self.draw_brush(points),
            OverlayKind::SimpleAnnotation => self.draw_text_overlay(overlay, points, false),
            OverlayKind::SimpleTag => self.draw_text_overlay(overlay, points, true),
        }
    }

    /// 画笔：过滤非有限/相邻重复点后，以至少两个点绘制开放折线。
    /// 实线是一条不填充的 `Polyline`；
    /// 虚线因 `Polyline` 不支持 dash 而逐段裁剪为 `Line`，短划相位按段重置。
    /// 不读取 `style.fill` / `style.show_labels`，也不会把闭合填充带入笔画。
    fn draw_brush(&mut self, points: &[Point]) -> usize {
        let mut stroke: Vec<Point> = Vec::with_capacity(points.len());
        for point in points {
            if !point.x.is_finite() || !point.y.is_finite() {
                continue;
            }
            if stroke.last() != Some(point) {
                stroke.push(*point);
            }
        }
        if stroke.len() < 2 {
            return 0;
        }
        if self.dash.is_some() {
            let mut count = 0_usize;
            for pair in stroke.windows(2) {
                if let Some((from, to)) = clip_segment_to_rect(pair[0], pair[1], self.plot) {
                    self.line(from, to);
                    count += 1;
                }
            }
            return count;
        }
        self.builder.push(
            Layer::Overlay,
            Some(self.clip),
            Prim::Polyline {
                points: stroke.into(),
                width: self.width,
                color: self.color,
                closed: false,
                fill: None,
            },
        );
        1
    }

    /// 文本类：共享布局给出 plot 内文本盒；先画标签背景（仅标签），再画从锚点到
    /// 最近文本盒边的引线、锚点圆点与单行文本。
    /// 标注文本用样式解析色且无背景；标签用样式解析色填充圆角盒，文字用 `theme.bg`。
    /// 引线沿用 `style.line_width`/`line_style`，圆点半径与盒高固定；`fill` 与
    /// `show_labels` 均忽略。锚点离屏、文本盒放不下或数据非法时不产图元。
    fn draw_text_overlay(&mut self, overlay: &Overlay, points: &[Point], tag: bool) -> usize {
        let Some(layout) = overlay_text_layout(overlay, points, self.plot) else {
            return 0;
        };
        let Some(text) = overlay.text.as_deref() else {
            return 0;
        };
        let mut count = 0_usize;
        if tag {
            self.builder.push(
                Layer::Overlay,
                Some(self.clip),
                Prim::Quad {
                    rect: layout.rect,
                    color: self.color,
                    corner_radius: TAG_CORNER_RADIUS,
                },
            );
            count += 1;
        }
        if layout.leader_end != layout.anchor {
            self.line(layout.anchor, layout.leader_end);
            count += 1;
        }
        let radius = ANNOTATION_MARKER_RADIUS;
        self.builder.push(
            Layer::Overlay,
            Some(self.clip),
            Prim::Quad {
                rect: Rect::new(
                    layout.anchor.x - radius,
                    layout.anchor.y - radius,
                    radius * 2.0,
                    radius * 2.0,
                ),
                color: self.color,
                corner_radius: radius,
            },
        );
        count += 1;
        self.builder.push(
            Layer::Overlay,
            Some(self.clip),
            Prim::Text {
                pos: layout.text_center,
                text: text.to_owned().into(),
                size: OVERLAY_TEXT_FONT_SIZE,
                color: if tag { self.theme.bg } else { self.color },
                align: TextAlign::Center,
                baseline: TextBaseline::Middle,
            },
        );
        count + 1
    }

    /// 平行族：前两锚点确定基线，第三锚点确定同方向的另一条无限线。
    /// 平行通道按 `style.fill` 额外填充两线之间裁剪到 plot 的区域；边框与填充均裁剪。
    fn draw_parallel(
        &mut self,
        channel: bool,
        first: Point,
        second: Point,
        through: Point,
    ) -> usize {
        let mut count = 0_usize;
        if channel
            && self.fill
            && let Some(polygon) = clipped_parallel_band_polygon(first, second, through, self.plot)
        {
            self.builder.push(
                Layer::Overlay,
                Some(self.clip),
                Prim::Polyline {
                    points: polygon.into_iter().collect(),
                    width: self.width,
                    color: Color { a: 0, ..self.color },
                    closed: true,
                    fill: Some(fill_color(self.color)),
                },
            );
            count += 1;
        }
        if let Some((from, to)) = clip_infinite_line_to_rect(first, second, self.plot) {
            self.line(from, to);
            count += 1;
        }
        if let Some((from, to)) = clip_parallel_line_to_rect(first, second, through, self.plot) {
            self.line(from, to);
            count += 1;
        }
        count
    }

    /// 在右侧价格轴内绘制价格标签气泡；宽度/高度不足或价格轴非法时跳过（不溢出）。
    /// 标签中心 y 夹在价格轴内，圆角背景与文字复用 tooltip 主题色。
    fn draw_price_label(&mut self, overlay: &Overlay, point: Point) -> usize {
        let (Some(axis), Some(display)) = (self.price_axis, self.display) else {
            return 0;
        };
        if !axis.is_valid()
            || !axis.width.is_finite()
            || !axis.height.is_finite()
            || axis.width <= 0.0
            || axis.height < AXIS_BUBBLE_HEIGHT
        {
            return 0;
        }
        let Some(anchor) = overlay.anchors.first() else {
            return 0;
        };
        if !anchor.price.is_finite() || !point.y.is_finite() {
            return 0;
        }
        let label = display.format_price(anchor.price);
        let needed = estimate_text_width(&label, TOOLTIP_FONT_SIZE) + 2.0 * PRICE_LABEL_PAD_X;
        if !needed.is_finite() || needed > axis.width {
            return 0;
        }
        let half = AXIS_BUBBLE_HEIGHT / 2.0;
        let center_y = clamp_bounds(point.y, axis.top() + half, axis.bottom() - half);
        if !center_y.is_finite() {
            return 0;
        }
        self.builder.push(
            Layer::Overlay,
            None,
            Prim::Quad {
                rect: Rect::new(axis.x, center_y - half, axis.width, AXIS_BUBBLE_HEIGHT),
                color: self.theme.tooltip_bg,
                corner_radius: AXIS_BUBBLE_CORNER_RADIUS,
            },
        );
        self.builder.push(
            Layer::Overlay,
            None,
            Prim::Text {
                pos: Point {
                    x: axis.x + axis.width / 2.0,
                    y: center_y,
                },
                text: label.into(),
                size: TOOLTIP_FONT_SIZE,
                color: self.theme.tooltip_text,
                align: TextAlign::Center,
                baseline: TextBaseline::Middle,
            },
        );
        2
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

/// 多选时围绕对象投影锚点包围盒绘制一个细边框，不显示逐点手柄。
fn draw_selection_frame(
    builder: &mut SceneBuilder,
    clip: ClipId,
    plot: Rect,
    points: &[Point],
    color: Color,
) -> usize {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for point in points {
        if !point.x.is_finite() || !point.y.is_finite() {
            continue;
        }
        min_x = min_x.min(point.x);
        max_x = max_x.max(point.x);
        min_y = min_y.min(point.y);
        max_y = max_y.max(point.y);
    }
    if !min_x.is_finite() || !min_y.is_finite() {
        return 0;
    }
    let left = (min_x - SELECTION_FRAME_PADDING).max(plot.left());
    let right = (max_x + SELECTION_FRAME_PADDING).min(plot.right());
    let top = (min_y - SELECTION_FRAME_PADDING).max(plot.top());
    let bottom = (max_y + SELECTION_FRAME_PADDING).min(plot.bottom());
    if right <= left || bottom <= top {
        return 0;
    }
    let corners = [
        (Point { x: left, y: top }, Point { x: right, y: top }),
        (
            Point { x: right, y: top },
            Point {
                x: right,
                y: bottom,
            },
        ),
        (
            Point {
                x: right,
                y: bottom,
            },
            Point { x: left, y: bottom },
        ),
        (Point { x: left, y: bottom }, Point { x: left, y: top }),
    ];
    let mut count = 0_usize;
    for (from, to) in corners {
        builder.push(
            Layer::Overlay,
            Some(clip),
            Prim::Line {
                from,
                to,
                width: SELECTION_FRAME_WIDTH,
                color,
                dash: Some(Dash { on: 4.0, off: 3.0 }),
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
///   Horizontal/VerticalRay 按首锚点与第二锚点方向延伸到 plot 边界；水平/垂直线段
///   以首锚点价格/时间为准；StraightLine 双向无限延长后裁剪；PriceLine 横跨 plot。
///   Rect 绘制（`fill` 时）半透明填充 + 四边边框；Fibonacci/FibRetracement 按
///   固定水平位绘制水平线与（`show_labels` 时）百分比标签，`fill` 时填充带内。
///   ParallelChannel/ParallelStraightLine 将两条等方向无限直线裁剪到 plot；
///   ParallelChannel 在 `fill` 时额外填充两线夹角（裁剪后的凸多边形），无虚线描边。
///   Brush 按锚点顺序连接为开放折线，忽略 `fill`/`show_labels`，实线一条 Polyline，
///   虚线按相邻点逐段绘制。SimpleAnnotation/SimpleTag 画圆点、引线与单行文本；
///   标签额外画圆角填充背景，文本盒夹在 plot 内，放不下或锚点离屏时跳过。
/// - `selected` 指向的可见对象绘制每个锚点的手柄（半径 4.5px）；未锁定时取
///   调色板主色，锁定时用 `theme.axis_text` 次要色。画笔没有逐点手柄，选中也不绘制。
/// - 不可见对象不绘制；`Overlay::validate()` 失败的不可见/非法对象跳过，非有限
///   锚点或不可投影数据不 panic 且不产出图元。
///
/// 返回实际 push 的图元数。viewport/plot/价格轴非法或没有可见合法对象时返回 0。
/// 本入口不传价格轴上下文，因此 `PriceLine` 只绘制横跨线，不绘制价格轴标签；
/// 完整宿主渲染请使用 [`build_overlays_with_context`]。
#[expect(clippy::too_many_arguments)]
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
    build_overlays_with_context(
        builder,
        overlays,
        selected,
        series,
        viewport,
        plot,
        price_scale,
        theme,
        None,
    )
}

/// 与 [`build_overlays`] 相同，并可按 `context` 为 `PriceLine` 在右侧价格轴绘制数值标签。
///
/// `context` 为 `Some` 时：价格线锚点位于 plot 垂直范围内则额外 push 2 个图元
/// （tooltip 背景色圆角气泡 + 按 `DisplayOptions` 格式化的文本）；标签整体夹在
/// `price_axis` 内，轴宽不足以容纳文本或轴高不足时跳过标签，不溢出、不 panic。
/// 非法/零宽 `price_axis` 或非有限坐标同样只跳过标签。
#[expect(clippy::too_many_arguments)]
pub fn build_overlays_with_context(
    builder: &mut SceneBuilder,
    overlays: &[Overlay],
    selected: Option<OverlayId>,
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    theme: &Theme,
    context: Option<&OverlayRenderContext<'_>>,
) -> usize {
    let single: &[OverlayId] = selected.as_slice();
    build_overlays_with_selection(
        builder,
        overlays,
        selected,
        single,
        series,
        viewport,
        plot,
        price_scale,
        theme,
        context,
    )
}

/// 与 [`build_overlays_with_context`] 相同，并接收完整多选列表。
///
/// 单选（列表恰有一个且等于 `selected`）绘制逐点手柄；多选绘制非手柄的虚线
/// 包围框，不绘制逐点手柄；`selected` 为 `None` 时不绘制手柄。
#[expect(clippy::too_many_arguments)]
pub fn build_overlays_with_selection(
    builder: &mut SceneBuilder,
    overlays: &[Overlay],
    selected: Option<OverlayId>,
    selected_overlays: &[OverlayId],
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    theme: &Theme,
    context: Option<&OverlayRenderContext<'_>>,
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
    let multi_selected = selected_overlays.len() > 1;
    let single_selected = selected_overlays.len() == 1;

    for overlay in overlays {
        if !overlay.visible || overlay.validate().is_err() {
            continue;
        }
        let Some(points) = project_anchors(series, viewport, plot, price_scale, overlay) else {
            continue;
        };
        let color = overlay.style.color.resolve(theme);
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
            theme,
            price_axis: context.map(|context| context.price_axis),
            display: context.map(|context| context.display),
        };
        count += painter.draw_body(overlay, &points);

        if multi_selected && selected_overlays.contains(&overlay.id) {
            count += draw_selection_frame(builder, clip, plot, &points, color);
        }
        if single_selected
            && selected == Some(overlay.id)
            && selected_overlays.contains(&overlay.id)
            && !overlay.kind.is_freehand()
        {
            count += draw_handles(builder, clip, &points, color, overlay.locked, theme);
        }
    }
    count
}
