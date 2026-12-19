//! Scene 到独立 SVG 文本的无依赖导出。
//!
//! 导出只读取已构建的 `Scene`，按图元顺序输出矢量形状与文本；不参与渲染热路径，
//! 不访问窗口、字体整形器或宿主文件系统。文本宽度/字重与真实字体度量可能由查看器决定。

use std::collections::BTreeSet;
use std::fmt::Write as _;

use thiserror::Error;

use crate::geometry::Point;
use crate::scene::{ClipId, Dash, Prim, Scene, TextAlign, TextBaseline};
use crate::theme::Color;

/// SVG 根元素的 XML 命名空间标识（标准格式要求，不发起网络请求）。
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// SVG 导出选项。
#[derive(Clone, Debug, PartialEq)]
pub struct SvgExportOptions {
    /// 文本字体族；`None` 或纯空白时使用通用 `sans-serif`。
    pub font_family: Option<String>,
    /// 最底层可选背景色；`None` 不额外绘制背景。图表 Scene 通常已自带背景。
    pub background: Option<Color>,
    /// 输出物理尺寸相对逻辑 `viewBox` 的缩放倍数；默认 1.0，必须为有限正数。
    pub scale: f64,
}

impl Default for SvgExportOptions {
    fn default() -> Self {
        Self {
            font_family: None,
            background: None,
            scale: 1.0,
        }
    }
}

impl SvgExportOptions {
    /// 默认选项：无自定义字体与背景、缩放 1。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置导出文本的字体族（会进行 XML 属性转义）。
    pub fn with_font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// 设置最底层背景色。
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// 设置输出物理尺寸缩放倍数。
    pub fn with_scale(mut self, scale: f64) -> Self {
        self.scale = scale;
        self
    }
}

/// SVG 导出失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum SvgExportError {
    /// 逻辑宽度不是有限正数。
    #[error("invalid svg width")]
    InvalidWidth,
    /// 逻辑高度不是有限正数。
    #[error("invalid svg height")]
    InvalidHeight,
    /// 缩放倍数不是有限正数，或缩放后的物理尺寸不是有限值。
    #[error("invalid svg scale")]
    InvalidScale,
    /// View 尚无已完成绘制的场景缓存（仅在 View 入口使用）。
    #[error("chart has not been rendered")]
    NotRendered,
}

/// 把 `scene` 导出为独立 SVG 字符串。
///
/// `width` / `height` 是 scene-local 逻辑尺寸，写入 `viewBox`；`options.scale` 只缩放
/// 根元素的物理宽高。空场景也返回完整 SVG。无依赖、确定性输出（同一输入逐字节一致）。
pub fn export_scene_svg(
    scene: &Scene,
    width: f64,
    height: f64,
    options: &SvgExportOptions,
) -> Result<String, SvgExportError> {
    if !width.is_finite() || width <= 0.0 {
        return Err(SvgExportError::InvalidWidth);
    }
    if !height.is_finite() || height <= 0.0 {
        return Err(SvgExportError::InvalidHeight);
    }
    if !options.scale.is_finite() || options.scale <= 0.0 {
        return Err(SvgExportError::InvalidScale);
    }
    let physical_width = width * options.scale;
    let physical_height = height * options.scale;
    if !physical_width.is_finite() || !physical_height.is_finite() {
        return Err(SvgExportError::InvalidScale);
    }

    let font_family = options
        .font_family
        .as_deref()
        .filter(|family| !family.trim().is_empty())
        .unwrap_or("sans-serif");
    let font_attr = escape_xml(font_family);

    let mut output = String::new();
    output.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        output,
        "<svg xmlns=\"{SVG_NAMESPACE}\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">",
        number(physical_width),
        number(physical_height),
        number(width),
        number(height)
    );
    if let Some(background) = options.background {
        let _ = writeln!(
            output,
            "  <rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" {}/>",
            number(width),
            number(height),
            paint_attrs("fill", background)
        );
    }

    let used_clips = collect_used_clips(scene);
    if !used_clips.is_empty() {
        output.push_str("  <defs>\n");
        for clip in used_clips {
            if let Some(rect) = scene.clip_rect(clip) {
                let _ = writeln!(
                    output,
                    "    <clipPath id=\"clip-{}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath>",
                    clip.0,
                    number(rect.x),
                    number(rect.y),
                    number(rect.width),
                    number(rect.height)
                );
            }
        }
        output.push_str("  </defs>\n");
    }
    for scene_prim in &scene.prims {
        let clip_attr = match scene_prim.clip {
            None => None,
            Some(id) => match scene.clip_rect(id) {
                Some(rect) if rect.is_valid() => {
                    Some(format!(" clip-path=\"url(#clip-{})\"", id.0))
                }
                _ => continue,
            },
        };
        write_prim(
            &mut output,
            &scene_prim.prim,
            &font_attr,
            clip_attr.as_deref(),
        );
    }
    output.push_str("</svg>\n");
    Ok(output)
}

fn collect_used_clips(scene: &Scene) -> BTreeSet<ClipId> {
    scene
        .prims
        .iter()
        .filter_map(|scene_prim| scene_prim.clip)
        .filter(|id| scene.clip_rect(*id).is_some_and(|rect| rect.is_valid()))
        .collect()
}

fn write_prim(output: &mut String, prim: &Prim, font_attr: &str, clip_attr: Option<&str>) {
    let clip = clip_attr.unwrap_or("");
    match prim {
        Prim::Quad {
            rect,
            color,
            corner_radius,
        } => {
            if !rect.is_valid() {
                return;
            }
            let rounded = if corner_radius.is_finite() && *corner_radius > 0.0 {
                let radius = corner_radius.min(rect.width / 2.0).min(rect.height / 2.0);
                if radius > 0.0 {
                    format!(" rx=\"{}\" ry=\"{}\"", number(radius), number(radius))
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            let _ = writeln!(
                output,
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{}{} {}/>",
                number(rect.x),
                number(rect.y),
                number(rect.width),
                number(rect.height),
                rounded,
                clip,
                paint_attrs("fill", *color)
            );
        }
        Prim::Line {
            from,
            to,
            width,
            color,
            dash,
        } => {
            if !prim_point_is_valid(*from)
                || !prim_point_is_valid(*to)
                || (from.x == to.x && from.y == to.y)
                || !width.is_finite()
                || *width <= 0.0
            {
                return;
            }
            let dash_attr = match dash {
                Some(Dash { on, off })
                    if on.is_finite() && off.is_finite() && *on > 0.0 && *off > 0.0 =>
                {
                    format!(" stroke-dasharray=\"{} {}\"", number(*on), number(*off))
                }
                _ => String::new(),
            };
            let _ = writeln!(
                output,
                "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" fill=\"none\" stroke-width=\"{}\" {}{}{}/>",
                number(from.x),
                number(from.y),
                number(to.x),
                number(to.y),
                number(*width),
                paint_attrs("stroke", *color),
                dash_attr,
                clip
            );
        }
        Prim::Polyline {
            points,
            width,
            color,
            closed,
            fill,
        } => {
            if points.len() < 2
                || points.iter().any(|point| !prim_point_is_valid(*point))
                || !width.is_finite()
                || *width <= 0.0
            {
                return;
            }
            let points_attr = points
                .iter()
                .map(|point| format!("{},{}", number(point.x), number(point.y)))
                .collect::<Vec<_>>()
                .join(" ");
            let tag = if *closed { "polygon" } else { "polyline" };
            let fill_attr = match fill {
                Some(fill_color) => paint_attrs("fill", *fill_color),
                None => "fill=\"none\"".to_owned(),
            };
            let _ = writeln!(
                output,
                "  <{tag} points=\"{points_attr}\" {fill_attr} stroke-width=\"{}\" {}{}/>",
                number(*width),
                paint_attrs("stroke", *color),
                clip
            );
        }
        Prim::Text {
            pos,
            text,
            size,
            color,
            align,
            baseline,
        } => {
            if !prim_point_is_valid(*pos) || !size.is_finite() || *size <= 0.0 || text.is_empty() {
                return;
            }
            let anchor = match align {
                TextAlign::Left => "start",
                TextAlign::Center => "middle",
                TextAlign::Right => "end",
            };
            let dominant = match baseline {
                TextBaseline::Top => "text-before-edge",
                TextBaseline::Middle => "central",
                TextBaseline::Bottom => "text-after-edge",
            };
            let _ = write!(
                output,
                "  <text x=\"{}\" y=\"{}\" font-family=\"{}\" font-size=\"{}\" font-weight=\"400\" text-anchor=\"{anchor}\" dominant-baseline=\"{dominant}\" {}{}>",
                number(pos.x),
                number(pos.y),
                font_attr,
                number(*size),
                paint_attrs("fill", *color),
                clip
            );
            output.push_str(&escape_xml(text));
            output.push_str("</text>\n");
        }
    }
}

fn prim_point_is_valid(point: Point) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

fn hex(color: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

fn paint_attrs(kind: &str, color: Color) -> String {
    let mut attributes = format!("{kind}=\"{}\"", hex(color));
    if color.a != 255 {
        let _ = write!(
            attributes,
            " {kind}-opacity=\"{}\"",
            number(f64::from(color.a) / 255.0)
        );
    }
    attributes
}

fn number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        value.to_string()
    }
}

fn escape_xml(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_control() || ch == '\u{FFFE}' || ch == '\u{FFFF}' {
            escaped.push('\u{FFFD}');
            continue;
        }
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '\"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}
