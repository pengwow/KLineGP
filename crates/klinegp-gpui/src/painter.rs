//! Scene 图元 → GPUI 绘制调用的无业务翻译层。
//!
//! 严格按 `Scene.prims` 顺序绘制；连续相同 clip 的段只进入一次 `with_content_mask`。
//! 本模块不做布局/自动价格/格式化等业务计算，所有 f64 → f32 的几何转换集中在
//! 本文件的 `to_pixels` / 点、矩形、文本 origin 辅助函数。

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui::{
    App, Bounds, ContentMask, Path, PathBuilder, Pixels, Point, ShapedLine,
    TextAlign as GpuiTextAlign, Window, fill, px,
};
use klinegp_core::{
    Dash, Point as ScenePoint, Prim, Rect as SceneRect, Scene, TextAlign as SceneTextAlign,
    TextBaseline as SceneTextBaseline,
};

use crate::theme::rgba;

/// 本帧已整形文本的索引表：key 为该 `Text` 图元在 `Scene.prims` 中的下标。
pub type ShapedTextMap = BTreeMap<usize, Arc<ShapedLine>>;

/// 绘制阶段需要的 scene-local 原点（窗口逻辑 px）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintContext {
    /// 图表元素左上角的窗口逻辑坐标（逻辑 px）。所有 Scene 坐标都加该原点。
    pub origin: Point<Pixels>,
}

impl PaintContext {
    /// 由窗口坐标原点创建绘制上下文。
    pub fn new(origin: Point<Pixels>) -> Self {
        Self { origin }
    }

    /// 由元素窗口 bounds 创建绘制上下文（只使用 origin）。
    pub fn from_bounds(bounds: Bounds<Pixels>) -> Self {
        Self {
            origin: bounds.origin,
        }
    }
}

/// 一次 `paint_scene` 的成功次数与跳过计数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PaintStats {
    /// 成功绘制的 Quad 数。
    pub quads: usize,
    /// 成功绘制的 Line 数。
    pub lines: usize,
    /// 成功绘制的 Polyline 数（一条折线的描边+可选填充只计 1）。
    pub polylines: usize,
    /// 成功绘制的 Text 数。
    pub texts: usize,
    /// 未绘制的非文本图元数（零长度 Line、无效几何/宽度、Path 构建失败等）。
    pub skipped_paths: usize,
    /// 未绘制的 Text 图元数（缺失 ShapedLine、无效 pos 或 ShapedLine::paint 返回错误）。
    pub skipped_texts: usize,
    /// 因 ClipId 越界或 clip 矩形无效而整段跳过的连续 clip 段数。
    pub skipped_clips: usize,
    /// 实际进入的 `window.with_content_mask(Some(...))` 段数（连续相同 clip 只计一次）。
    pub masks_entered: usize,
}

impl PaintStats {
    /// 所有跳过项的总和：`skipped_paths + skipped_texts + skipped_clips`。
    pub fn skipped_total(&self) -> usize {
        self.skipped_paths + self.skipped_texts + self.skipped_clips
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PathSkip {
    Degenerate,
    InvalidGeometry,
    BuildFailed,
}

/// 将 Scene f64 逻辑 px 转成 GPUI 逻辑像素；本文件所有 f64→f32 转换都经由此处或
/// 其调用者点/矩形/文本 origin 辅助函数完成。
fn to_pixels(value: f64) -> Pixels {
    px(value as f32)
}

fn to_window_point(point: ScenePoint, origin: Point<Pixels>) -> Option<Point<Pixels>> {
    if !point.x.is_finite() || !point.y.is_finite() {
        return None;
    }
    let x = origin.x + to_pixels(point.x);
    let y = origin.y + to_pixels(point.y);
    if x.as_f32().is_finite() && y.as_f32().is_finite() {
        Some(Point { x, y })
    } else {
        None
    }
}

fn to_window_bounds(rect: SceneRect, origin: Point<Pixels>) -> Option<Bounds<Pixels>> {
    if !rect.x.is_finite()
        || !rect.y.is_finite()
        || !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width <= 0.0
        || rect.height <= 0.0
    {
        return None;
    }
    let left = origin.x + to_pixels(rect.x);
    let top = origin.y + to_pixels(rect.y);
    let width = to_pixels(rect.width);
    let height = to_pixels(rect.height);
    if !left.as_f32().is_finite()
        || !top.as_f32().is_finite()
        || !width.as_f32().is_finite()
        || !height.as_f32().is_finite()
        || width.as_f32() <= 0.0
        || height.as_f32() <= 0.0
    {
        return None;
    }
    Some(Bounds::new(
        Point { x: left, y: top },
        gpui::size(width, height),
    ))
}

fn valid_stroke_width(width: f64) -> Option<Pixels> {
    if !width.is_finite() || width <= 0.0 {
        return None;
    }
    let converted = to_pixels(width);
    if converted.as_f32().is_finite() && converted.as_f32() > 0.0 {
        Some(converted)
    } else {
        None
    }
}

fn apply_dash(mut builder: PathBuilder, dash: Option<Dash>) -> PathBuilder {
    if let Some(dash) = dash {
        let on = to_pixels(dash.on);
        let off = to_pixels(dash.off);
        if on.as_f32().is_finite()
            && off.as_f32().is_finite()
            && on.as_f32() > 0.0
            && off.as_f32() > 0.0
        {
            builder = builder.dash_array(&[on, off]);
        }
    }
    builder
}

fn build_line_path(
    from: ScenePoint,
    to: ScenePoint,
    width: f64,
    dash: Option<Dash>,
    origin: Point<Pixels>,
) -> Result<Path, PathSkip> {
    if from.x == to.x && from.y == to.y {
        return Err(PathSkip::Degenerate);
    }
    let Some(start) = to_window_point(from, origin) else {
        return Err(PathSkip::InvalidGeometry);
    };
    let Some(end) = to_window_point(to, origin) else {
        return Err(PathSkip::InvalidGeometry);
    };
    let Some(width) = valid_stroke_width(width) else {
        return Err(PathSkip::InvalidGeometry);
    };
    let mut path = apply_dash(PathBuilder::stroke(width), dash);
    path.move_to(start);
    path.line_to(end);
    path.build().map_err(|_| PathSkip::BuildFailed)
}

fn polyline_window_points(
    points: &[ScenePoint],
    origin: Point<Pixels>,
) -> Result<Vec<Point<Pixels>>, PathSkip> {
    if points.len() < 2 {
        return Err(PathSkip::Degenerate);
    }
    let mut window_points = Vec::with_capacity(points.len());
    for point in points {
        let Some(converted) = to_window_point(*point, origin) else {
            return Err(PathSkip::InvalidGeometry);
        };
        window_points.push(converted);
    }
    Ok(window_points)
}

fn build_polyline_stroke(
    points: &[ScenePoint],
    closed: bool,
    width: f64,
    origin: Point<Pixels>,
) -> Result<Path, PathSkip> {
    let window_points = polyline_window_points(points, origin)?;
    let Some(width) = valid_stroke_width(width) else {
        return Err(PathSkip::InvalidGeometry);
    };
    let mut path = PathBuilder::stroke(width);
    let Some(first) = window_points.first().copied() else {
        return Err(PathSkip::Degenerate);
    };
    path.move_to(first);
    for point in window_points.iter().skip(1) {
        path.line_to(*point);
    }
    if closed {
        path.close();
    }
    path.build().map_err(|_| PathSkip::BuildFailed)
}

fn build_polyline_fill(points: &[ScenePoint], origin: Point<Pixels>) -> Result<Path, PathSkip> {
    let window_points = polyline_window_points(points, origin)?;
    let mut path = PathBuilder::fill();
    let Some(first) = window_points.first().copied() else {
        return Err(PathSkip::Degenerate);
    };
    path.move_to(first);
    for point in window_points.iter().skip(1) {
        path.line_to(*point);
    }
    path.close();
    path.build().map_err(|_| PathSkip::BuildFailed)
}

/// 按 align/baseline 与 ShapedLine 度量计算 `ShapedLine::paint` 所需的 origin。
///
/// `width` / `line_height` / `ascent` / `descent` 均为逻辑 px，其中 line_height 由
/// 预处理阶段取 `ascent + descent` 得到。返回窗口逻辑 px；坐标非有限时返回 None。
fn aligned_text_origin(
    pos: ScenePoint,
    align: SceneTextAlign,
    baseline: SceneTextBaseline,
    width: Pixels,
    line_height: Pixels,
    origin: Point<Pixels>,
) -> Option<Point<Pixels>> {
    if !pos.x.is_finite()
        || !pos.y.is_finite()
        || !width.as_f32().is_finite()
        || !line_height.as_f32().is_finite()
        || width.as_f32() < 0.0
        || line_height.as_f32() < 0.0
    {
        return None;
    }
    let x = match align {
        SceneTextAlign::Left => to_pixels(pos.x),
        SceneTextAlign::Center => to_pixels(pos.x) - width * 0.5,
        SceneTextAlign::Right => to_pixels(pos.x) - width,
    };
    let y = match baseline {
        SceneTextBaseline::Top => to_pixels(pos.y),
        SceneTextBaseline::Middle => to_pixels(pos.y) - line_height * 0.5,
        SceneTextBaseline::Bottom => to_pixels(pos.y) - line_height,
    };
    let origin = Point {
        x: origin.x + x,
        y: origin.y + y,
    };
    if origin.x.as_f32().is_finite() && origin.y.as_f32().is_finite() {
        Some(origin)
    } else {
        None
    }
}

fn count_unpainted_prim(prim: &Prim, stats: &mut PaintStats) {
    match prim {
        Prim::Text { .. } => stats.skipped_texts += 1,
        _ => stats.skipped_paths += 1,
    }
}

fn paint_prim(
    prim: &Prim,
    prim_index: usize,
    context: PaintContext,
    shaped_texts: &ShapedTextMap,
    window: &mut Window,
    cx: &mut App,
    stats: &mut PaintStats,
) {
    match prim {
        Prim::Quad {
            rect,
            color,
            corner_radius,
        } => {
            let Some(bounds) = to_window_bounds(*rect, context.origin) else {
                stats.skipped_paths += 1;
                return;
            };
            let background = rgba(*color);
            if corner_radius.is_finite() && *corner_radius > 0.0 {
                let radius = to_pixels(*corner_radius);
                if radius.as_f32().is_finite() && radius.as_f32() > 0.0 {
                    window.paint_quad(fill(bounds, background).corner_radii(radius));
                } else {
                    window.paint_quad(fill(bounds, background));
                }
            } else {
                window.paint_quad(fill(bounds, background));
            }
            stats.quads += 1;
        }
        Prim::Line {
            from,
            to,
            width,
            color,
            dash,
        } => match build_line_path(*from, *to, *width, *dash, context.origin) {
            Ok(path) => {
                window.paint_path(path, rgba(*color));
                stats.lines += 1;
            }
            Err(_) => stats.skipped_paths += 1,
        },
        Prim::Polyline {
            points,
            width,
            color,
            closed,
            fill: fill_color,
        } => {
            let stroke =
                match build_polyline_stroke(points.as_slice(), *closed, *width, context.origin) {
                    Ok(path) => path,
                    Err(_) => {
                        stats.skipped_paths += 1;
                        return;
                    }
                };
            let fill_path = if let Some(fill_color) = fill_color {
                match build_polyline_fill(points.as_slice(), context.origin) {
                    Ok(path) => Some((path, *fill_color)),
                    Err(_) => {
                        stats.skipped_paths += 1;
                        return;
                    }
                }
            } else {
                None
            };
            if let Some((path, color)) = fill_path {
                window.paint_path(path, rgba(color));
            }
            window.paint_path(stroke, rgba(*color));
            stats.polylines += 1;
        }
        Prim::Text {
            pos,
            text: _,
            size,
            color: _,
            align,
            baseline,
        } => {
            let Some(line) = shaped_texts.get(&prim_index) else {
                stats.skipped_texts += 1;
                return;
            };
            let mut line_height = line.ascent + line.descent;
            if !line_height.as_f32().is_finite() || line_height.as_f32() <= 0.0 {
                line_height = to_pixels(*size);
            }
            let Some(origin) = aligned_text_origin(
                *pos,
                *align,
                *baseline,
                line.width(),
                line_height,
                context.origin,
            ) else {
                stats.skipped_texts += 1;
                return;
            };
            if line
                .paint(origin, line_height, GpuiTextAlign::Left, None, window, cx)
                .is_ok()
            {
                stats.texts += 1;
            } else {
                stats.skipped_texts += 1;
            }
        }
    }
}

/// 按 Scene.prims 顺序绘制整个场景并返回累计统计。
///
/// 连续且 `clip` 相同的图元构成一段：`None` 段直接绘制，不额外经过 mask；`Some(id)`
/// 段解析 `scene.clip_rect(id)` 后仅调用一次 `window.with_content_mask(Some(...))`。
/// ClipId 越界（或 clip 矩形无效）会整段跳过并增加 `skipped_clips`，不会 panic。
pub fn paint_scene(
    window: &mut Window,
    cx: &mut App,
    context: PaintContext,
    scene: &Arc<Scene>,
    shaped_texts: &ShapedTextMap,
) -> PaintStats {
    let mut stats = PaintStats::default();
    let scene = scene.as_ref();
    let mut index = 0usize;
    while index < scene.prims.len() {
        let clip = scene.prims[index].clip;
        let segment_start = index;
        index += 1;
        while index < scene.prims.len() && scene.prims[index].clip == clip {
            index += 1;
        }
        let segment_end = index;
        match clip {
            None => {
                for (offset, scene_prim) in
                    scene.prims[segment_start..segment_end].iter().enumerate()
                {
                    let prim_index = segment_start + offset;
                    paint_prim(
                        &scene_prim.prim,
                        prim_index,
                        context,
                        shaped_texts,
                        window,
                        cx,
                        &mut stats,
                    );
                }
            }
            Some(clip_id) => {
                let bounds = scene
                    .clip_rect(clip_id)
                    .and_then(|rect| to_window_bounds(rect, context.origin));
                if let Some(bounds) = bounds {
                    stats.masks_entered += 1;
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        for (offset, scene_prim) in
                            scene.prims[segment_start..segment_end].iter().enumerate()
                        {
                            let prim_index = segment_start + offset;
                            paint_prim(
                                &scene_prim.prim,
                                prim_index,
                                context,
                                shaped_texts,
                                window,
                                cx,
                                &mut stats,
                            );
                        }
                    });
                } else {
                    stats.skipped_clips += 1;
                    for scene_prim in &scene.prims[segment_start..segment_end] {
                        count_unpainted_prim(&scene_prim.prim, &mut stats);
                    }
                }
            }
        }
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px};
    use klinegp_core::Color;

    fn origin() -> Point<Pixels> {
        point(px(10.0), px(20.0))
    }

    #[test]
    fn line_paths_build_dash_and_reject_degenerate_or_invalid_geometry() {
        let from = ScenePoint { x: 1.0, y: 2.0 };
        let to = ScenePoint { x: 31.0, y: 42.0 };
        assert!(build_line_path(from, to, 1.0, None, origin()).is_ok());
        assert!(
            build_line_path(from, to, 1.0, Some(Dash { on: 6.0, off: 4.0 }), origin(),).is_ok()
        );
        assert_eq!(
            build_line_path(from, from, 1.0, None, origin()).err(),
            Some(PathSkip::Degenerate)
        );
        assert_eq!(
            build_line_path(from, to, 0.0, None, origin()).err(),
            Some(PathSkip::InvalidGeometry)
        );
        assert_eq!(
            build_line_path(
                ScenePoint {
                    x: f64::NAN,
                    y: 1.0
                },
                to,
                1.0,
                None,
                origin()
            )
            .err(),
            Some(PathSkip::InvalidGeometry)
        );
    }

    #[test]
    fn polyline_stroke_and_fill_each_build_one_path() {
        let points = vec![
            ScenePoint { x: 1.0, y: 2.0 },
            ScenePoint { x: 5.0, y: 2.0 },
            ScenePoint { x: 5.0, y: 9.0 },
        ];
        assert!(build_polyline_stroke(&points, true, 1.5, origin()).is_ok());
        assert!(build_polyline_stroke(&points, false, 1.5, origin()).is_ok());
        assert!(build_polyline_fill(&points, origin()).is_ok());
        assert_eq!(
            build_polyline_stroke(&points[..1], false, 1.5, origin()).err(),
            Some(PathSkip::Degenerate)
        );
        assert_eq!(
            build_polyline_fill(&points[..1], origin()).err(),
            Some(PathSkip::Degenerate)
        );
    }

    #[test]
    fn text_origin_honours_align_baseline_and_window_origin_in_logical_px() {
        let pos = ScenePoint { x: 100.0, y: 50.0 };
        let width = px(40.0);
        let line_height = px(20.0);
        let Some(left_top) = aligned_text_origin(
            pos,
            SceneTextAlign::Left,
            SceneTextBaseline::Top,
            width,
            line_height,
            origin(),
        ) else {
            panic!("finite origin expected");
        };
        assert_eq!(left_top, point(px(110.0), px(70.0)));
        let Some(center_middle) = aligned_text_origin(
            pos,
            SceneTextAlign::Center,
            SceneTextBaseline::Middle,
            width,
            line_height,
            origin(),
        ) else {
            panic!("finite origin expected");
        };
        assert_eq!(center_middle, point(px(90.0), px(60.0)));
        let Some(right_bottom) = aligned_text_origin(
            pos,
            SceneTextAlign::Right,
            SceneTextBaseline::Bottom,
            width,
            line_height,
            origin(),
        ) else {
            panic!("finite origin expected");
        };
        assert_eq!(right_bottom, point(px(70.0), px(50.0)));
        assert_eq!(
            aligned_text_origin(
                ScenePoint {
                    x: f64::NAN,
                    y: 0.0
                },
                SceneTextAlign::Left,
                SceneTextBaseline::Top,
                width,
                line_height,
                origin(),
            ),
            None
        );
    }

    #[test]
    fn rect_bounds_translate_origin_and_reject_invalid_sizes() {
        let Some(bounds) = to_window_bounds(SceneRect::new(1.0, 2.0, 10.0, 5.0), origin()) else {
            panic!("valid rect");
        };
        assert_eq!(bounds.origin, point(px(11.0), px(22.0)));
        assert_eq!(bounds.size.width, px(10.0));
        assert_eq!(bounds.size.height, px(5.0));
        assert_eq!(
            to_window_bounds(SceneRect::new(0.0, 0.0, 0.0, 5.0), origin()),
            None
        );
    }

    #[test]
    fn skipped_counters_split_text_and_non_text_prims() {
        let text = Prim::Text {
            pos: ScenePoint { x: 0.0, y: 0.0 },
            text: "label".into(),
            size: 12.0,
            color: Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            align: SceneTextAlign::Left,
            baseline: SceneTextBaseline::Middle,
        };
        let line = Prim::Line {
            from: ScenePoint { x: 0.0, y: 0.0 },
            to: ScenePoint { x: 0.0, y: 0.0 },
            width: 1.0,
            color: Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            dash: None,
        };
        let mut stats = PaintStats::default();
        count_unpainted_prim(&text, &mut stats);
        count_unpainted_prim(&line, &mut stats);
        assert_eq!(stats.skipped_texts, 1);
        assert_eq!(stats.skipped_paths, 1);
        assert_eq!(stats.skipped_total(), 2);
        assert_eq!(stats.masks_entered, 0);
        assert_eq!(stats.texts, 0);
    }
}
