//! Scene → ratatui cell buffer rasterizer.
//!
//! The adapter is deliberately independent of GPUI: it consumes only the
//! renderer-independent `Scene` primitives from `klinegp-core` and writes into
//! a ratatui `Buffer`. Geometry is rasterized with Unicode braille cells
//! (2×4 sub-cells), filled primitives use cell backgrounds, and text is mapped
//! to one terminal row per `Prim::Text`.

use std::fmt::Write as _;

use klinegp_core::{
    Color as SceneColor, Layer, Prim, Scene, TextAlign, TextBaseline,
    geometry::{Point, Rect as SceneRect},
};
use ratatui_core::{buffer::Buffer, layout::Rect, style::Color};
use unicode_width::UnicodeWidthChar;

/// Terminal colour capability used for output quantization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ColorMode {
    #[default]
    TrueColor,
    Ansi256,
    Ansi16,
    Mono,
}

impl ColorMode {
    /// Parse a CLI value (`truecolor`, `256`, `16`, `mono`).
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "truecolor" | "24bit" => Some(Self::TrueColor),
            "256" | "ansi256" => Some(Self::Ansi256),
            "16" | "ansi16" => Some(Self::Ansi16),
            "mono" | "none" => Some(Self::Mono),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::TrueColor => "truecolor",
            Self::Ansi256 => "256",
            Self::Ansi16 => "16",
            Self::Mono => "mono",
        }
    }
}

/// Rasterizer options. `cell_width` / `cell_height` are virtual logical pixels
/// per terminal cell; they only define the conversion ratio, not a claim about
/// the user's real font metrics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderOptions {
    pub cell_width: f64,
    pub cell_height: f64,
    pub color_mode: ColorMode,
    pub background: SceneColor,
    pub foreground: SceneColor,
}

impl RenderOptions {
    pub fn new(
        cell_width: f64,
        cell_height: f64,
        color_mode: ColorMode,
        background: SceneColor,
        foreground: SceneColor,
    ) -> Self {
        Self {
            cell_width,
            cell_height,
            color_mode,
            background,
            foreground,
        }
    }
}

impl Default for RenderOptions {
    fn default() -> Self {
        let theme = klinegp_core::Theme::dark();
        Self::new(8.0, 16.0, ColorMode::TrueColor, theme.bg, theme.axis_text)
    }
}

/// What the rasterizer actually drew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RenderStats {
    pub quads: usize,
    pub lines: usize,
    pub polylines: usize,
    pub texts: usize,
    pub braille_dots: usize,
    pub skipped: usize,
}

/// Composite a straight-alpha scene colour over an opaque destination.
pub fn composite(source: SceneColor, destination: SceneColor) -> SceneColor {
    if source.a == 255 {
        return SceneColor { a: 255, ..source };
    }
    if source.a == 0 {
        return destination;
    }
    let a = u32::from(source.a);
    let inv = 255 - a;
    let blend = |src: u8, dst: u8| -> u8 {
        ((u32::from(src) * a + u32::from(dst) * inv + 127) / 255) as u8
    };
    SceneColor {
        r: blend(source.r, destination.r),
        g: blend(source.g, destination.g),
        b: blend(source.b, destination.b),
        a: 255,
    }
}

const ANSI16: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (205, 49, 49),
    (13, 188, 121),
    (229, 229, 16),
    (36, 114, 200),
    (188, 63, 188),
    (17, 168, 205),
    (229, 229, 229),
    (102, 102, 102),
    (241, 76, 76),
    (35, 209, 139),
    (245, 245, 67),
    (59, 142, 234),
    (214, 112, 214),
    (41, 184, 219),
    (255, 255, 255),
];

fn nearest_ansi16_index(color: SceneColor) -> u8 {
    let mut best = 0u8;
    let mut best_distance = u32::MAX;
    for (index, (r, g, b)) in ANSI16.iter().enumerate() {
        let dr = i32::from(color.r) - i32::from(*r);
        let dg = i32::from(color.g) - i32::from(*g);
        let db = i32::from(color.b) - i32::from(*b);
        let distance = (dr * dr + dg * dg + db * db) as u32;
        if distance < best_distance {
            best_distance = distance;
            best = index as u8;
        }
    }
    best
}

/// Quantize an RGB colour to the chosen terminal palette.
pub fn quantize_color(color: SceneColor, mode: ColorMode) -> Color {
    match mode {
        ColorMode::TrueColor => Color::Rgb(color.r, color.g, color.b),
        ColorMode::Mono => Color::Reset,
        ColorMode::Ansi16 => match nearest_ansi16_index(color) {
            0 => Color::Black,
            1 => Color::Red,
            2 => Color::Green,
            3 => Color::Yellow,
            4 => Color::Blue,
            5 => Color::Magenta,
            6 => Color::Cyan,
            7 => Color::Gray,
            8 => Color::DarkGray,
            9 => Color::LightRed,
            10 => Color::LightGreen,
            11 => Color::LightYellow,
            12 => Color::LightBlue,
            13 => Color::LightMagenta,
            14 => Color::LightCyan,
            _ => Color::White,
        },
        ColorMode::Ansi256 => {
            let r = u16::from(color.r);
            let g = u16::from(color.g);
            let b = u16::from(color.b);
            let index = if color.r == color.g && color.g == color.b {
                if color.r < 8 {
                    16
                } else {
                    232 + ((u16::from(color.r) - 8) * 24 / 247) as u8
                }
            } else {
                16 + 36 * ((r * 5 + 127) / 255) as u8
                    + 6 * ((g * 5 + 127) / 255) as u8
                    + ((b * 5 + 127) / 255) as u8
            };
            Color::Indexed(index)
        }
    }
}

/// Fill a terminal rectangle with a solid foreground/background.
pub fn fill_buffer(
    buffer: &mut Buffer,
    area: Rect,
    foreground: SceneColor,
    background: SceneColor,
    mode: ColorMode,
) {
    let fg = quantize_color(foreground, mode);
    let bg = quantize_color(background, mode);
    for y in area.y..area.bottom() {
        for x in area.x..area.right() {
            let cell = &mut buffer[(x, y)];
            cell.set_symbol(" ");
            cell.fg = fg;
            cell.bg = bg;
        }
    }
}

/// Render a scene into `area` of a ratatui buffer.
pub fn render_scene(
    scene: &Scene,
    area: Rect,
    buffer: &mut Buffer,
    options: &RenderOptions,
) -> RenderStats {
    if area.width == 0
        || area.height == 0
        || !options.cell_width.is_finite()
        || !options.cell_height.is_finite()
        || options.cell_width <= 0.0
        || options.cell_height <= 0.0
    {
        return RenderStats::default();
    }
    let mut renderer = Renderer::new(buffer, area, *options);
    renderer.clear();
    for scene_prim in &scene.prims {
        let clip = match scene_prim.clip {
            None => None,
            Some(id) => match scene.clip_rect(id) {
                Some(rect) if is_valid_rect(rect) => Some(rect),
                _ => {
                    renderer.stats.skipped += 1;
                    continue;
                }
            },
        };
        match &scene_prim.prim {
            Prim::Quad { rect, color, .. } => {
                renderer.stats.quads += 1;
                renderer.quad(*rect, *color, clip, scene_prim.layer);
            }
            Prim::Line {
                from,
                to,
                width,
                color,
                dash,
            } => {
                renderer.stats.lines += 1;
                renderer.line(*from, *to, *width, *color, *dash, clip);
            }
            Prim::Polyline {
                points,
                width,
                color,
                closed,
                fill,
            } => {
                renderer.stats.polylines += 1;
                renderer.polyline(points, *width, *color, *closed, *fill, clip);
            }
            Prim::Text {
                pos,
                text,
                size,
                color,
                align,
                baseline,
            } => {
                renderer.stats.texts += 1;
                renderer.text(*pos, text.as_str(), *size, *color, *align, *baseline, clip);
            }
        }
    }
    renderer.stats
}

fn is_valid_rect(rect: SceneRect) -> bool {
    rect.x.is_finite()
        && rect.y.is_finite()
        && rect.width.is_finite()
        && rect.height.is_finite()
        && rect.width > 0.0
        && rect.height > 0.0
}

#[derive(Clone, Copy, Debug)]
struct SubClip {
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
}

struct Renderer<'a> {
    buffer: &'a mut Buffer,
    area: Rect,
    options: RenderOptions,
    backgrounds: Vec<SceneColor>,
    width: usize,
    height: usize,
    stats: RenderStats,
}

impl<'a> Renderer<'a> {
    fn new(buffer: &'a mut Buffer, area: Rect, options: RenderOptions) -> Self {
        let width = usize::from(area.width);
        let height = usize::from(area.height);
        Self {
            buffer,
            area,
            options,
            backgrounds: vec![options.background; width * height],
            width,
            height,
            stats: RenderStats::default(),
        }
    }

    fn clear(&mut self) {
        let fg = quantize_color(self.options.foreground, self.options.color_mode);
        let bg = quantize_color(self.options.background, self.options.color_mode);
        for y in 0..self.height {
            for x in 0..self.width {
                let cell = &mut self.buffer[(self.area.x + x as u16, self.area.y + y as u16)];
                cell.set_symbol(" ");
                cell.fg = fg;
                cell.bg = bg;
            }
        }
    }

    fn index(&self, col: usize, row: usize) -> usize {
        row * self.width + col
    }

    fn clipped_cells(&self, clip: Option<SceneRect>) -> (i32, i32, i32, i32) {
        match clip {
            Some(rect) => {
                if !is_valid_rect(rect) {
                    return (0, 0, 0, 0);
                }
                let x0 = (rect.x / self.options.cell_width).ceil() as i32;
                let x1 = (rect.right() / self.options.cell_width).floor() as i32;
                let y0 = (rect.y / self.options.cell_height).ceil() as i32;
                let y1 = (rect.bottom() / self.options.cell_height).floor() as i32;
                (
                    x0.clamp(0, self.width as i32),
                    x1.clamp(0, self.width as i32),
                    y0.clamp(0, self.height as i32),
                    y1.clamp(0, self.height as i32),
                )
            }
            None => (0, self.width as i32, 0, self.height as i32),
        }
    }

    fn sub_clip(&self, clip: Option<SceneRect>) -> SubClip {
        let (x0, x1, y0, y1) = self.clipped_cells(clip);
        SubClip {
            x0: x0 * 2,
            x1: x1 * 2,
            y0: y0 * 4,
            y1: y1 * 4,
        }
    }

    fn quad(&mut self, rect: SceneRect, color: SceneColor, clip: Option<SceneRect>, layer: Layer) {
        if !is_valid_rect(rect) || color.a == 0 {
            return;
        }
        let (clip_x0, clip_x1, clip_y0, clip_y1) = self.clipped_cells(clip);
        if clip_x0 >= clip_x1 || clip_y0 >= clip_y1 {
            return;
        }
        let cw = self.options.cell_width;
        // Narrow marks (candle bodies, volume bars, dots) are narrower than a
        // terminal cell and are rasterized as whole cells. Floor/ceil would turn
        // a 0.7-cell body into two columns whenever its centre sits near a cell
        // boundary, so adjacent bars would overwrite each other. Wide fills such
        // as pane backgrounds keep the fractional floor/ceil coverage.
        let (x0, x1) = if rect.width < 8.0 * cw {
            let width_cells = ((rect.width / cw).round() as i32).max(1);
            let center_col = ((rect.x + rect.width * 0.5) / cw).floor() as i32;
            let left = center_col - (width_cells - 1) / 2;
            (left, left + width_cells)
        } else {
            (
                (rect.x / cw).floor() as i32,
                (rect.right() / cw).ceil() as i32,
            )
        };
        let y0 = (rect.y / self.options.cell_height).floor() as i32;
        let y1 = (rect.bottom() / self.options.cell_height).ceil() as i32;
        let x0 = x0.max(clip_x0).max(0);
        let x1 = x1.min(clip_x1).min(self.width as i32);
        let y0 = y0.max(clip_y0).max(0);
        let y1 = y1.min(clip_y1).min(self.height as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let foreground = self.options.foreground;
        let mode = self.options.color_mode;
        for row in y0..y1 {
            for col in x0..x1 {
                let index = self.index(col as usize, row as usize);
                let blended = composite(color, self.backgrounds[index]);
                self.backgrounds[index] = blended;
                let cell = &mut self.buffer[(self.area.x + col as u16, self.area.y + row as u16)];
                if mode == ColorMode::Mono && !matches!(layer, Layer::Background) {
                    // Mono mode has no colour channel: give filled series marks a
                    // shape-based cue. Warm colours (typically falling) use a dense
                    // shade and cool colours (typically rising) a solid block, so
                    // candles remain distinguishable without colour.
                    let glyph = if color.r > color.g { "▒" } else { "█" };
                    cell.set_symbol(glyph);
                    cell.fg = Color::Reset;
                    cell.bg = Color::Reset;
                } else {
                    cell.set_symbol(" ");
                    cell.bg = quantize_color(blended, mode);
                    cell.fg = quantize_color(foreground, mode);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn line(
        &mut self,
        from: Point,
        to: Point,
        width: f64,
        color: SceneColor,
        dash: Option<klinegp_core::Dash>,
        clip: Option<SceneRect>,
    ) {
        if !from.x.is_finite()
            || !from.y.is_finite()
            || !to.x.is_finite()
            || !to.y.is_finite()
            || !width.is_finite()
            || width <= 0.0
            || color.a == 0
        {
            self.stats.skipped += 1;
            return;
        }
        let clip = self.sub_clip(clip);
        if clip.x0 >= clip.x1 || clip.y0 >= clip.y1 {
            return;
        }
        let sx0 = from.x / self.options.cell_width * 2.0;
        let sy0 = from.y / self.options.cell_height * 4.0;
        let sx1 = to.x / self.options.cell_width * 2.0;
        let sy1 = to.y / self.options.cell_height * 4.0;
        let dx = sx1 - sx0;
        let dy = sy1 - sy0;
        if dx == 0.0 && dy == 0.0 {
            self.stats.skipped += 1;
            return;
        }
        let Some((t0, t1)) = clip_segment(
            sx0,
            sy0,
            sx1,
            sy1,
            clip.x0 as f64,
            clip.x1 as f64,
            clip.y0 as f64,
            clip.y1 as f64,
        ) else {
            return;
        };
        let x0 = sx0 + dx * t0;
        let y0 = sy0 + dy * t0;
        let x1 = sx0 + dx * t1;
        let y1 = sy0 + dy * t1;
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).ceil().max(1.0);
        let substeps = steps as usize;
        let sub_distance = ((x1 - x0) * (x1 - x0) + (y1 - y0) * (y1 - y0)).sqrt();
        // `x` and `y` above are braille subcells: two per cell width and four
        // per cell height. Express the dash rhythm in logical pixels per
        // subcell along this segment, not in subcells per pixel: the latter
        // inverted the unit and stretched the 6/4 price-line dash to 12/8
        // cells on an 8×16 grid.
        let px_per_substep = ((x1 - x0) * (self.options.cell_width / 2.0))
            .hypot((y1 - y0) * (self.options.cell_height / 4.0))
            / sub_distance;
        let dash = dash.and_then(|dash| {
            if dash.on.is_finite() && dash.off.is_finite() && dash.on > 0.0 && dash.off > 0.0 {
                Some((
                    (dash.on + dash.off) / px_per_substep,
                    dash.on / px_per_substep,
                ))
            } else {
                None
            }
        });
        for step in 0..=substeps {
            let t = step as f64 / steps;
            if let Some((period, on)) = dash {
                let travelled = sub_distance * t;
                if travelled % period >= on {
                    continue;
                }
            }
            let sx = x0 + (x1 - x0) * t;
            let sy = y0 + (y1 - y0) * t;
            self.dot(sx.floor() as i32, sy.floor() as i32, color, clip);
        }
    }

    fn polyline(
        &mut self,
        points: &[Point],
        width: f64,
        color: SceneColor,
        closed: bool,
        fill: Option<SceneColor>,
        clip: Option<SceneRect>,
    ) {
        if points.len() < 2 || !width.is_finite() || width <= 0.0 {
            self.stats.skipped += 1;
            return;
        }
        if let Some(fill) = fill
            && fill.a > 0
            && points.len() >= 3
        {
            self.fill_polygon(points, fill, clip);
        }
        for pair in points.windows(2) {
            self.line(pair[0], pair[1], width, color, None, clip);
        }
        if closed && points.len() >= 3 {
            self.line(
                points[points.len() - 1],
                points[0],
                width,
                color,
                None,
                clip,
            );
        }
    }

    fn fill_polygon(&mut self, points: &[Point], color: SceneColor, clip: Option<SceneRect>) {
        let clip = self.sub_clip(clip);
        if clip.x0 >= clip.x1 || clip.y0 >= clip.y1 {
            return;
        }
        let polygon: Vec<(f64, f64)> = points
            .iter()
            .map(|point| {
                (
                    point.x / self.options.cell_width * 2.0,
                    point.y / self.options.cell_height * 4.0,
                )
            })
            .collect();
        if polygon
            .iter()
            .any(|(x, y)| !x.is_finite() || !y.is_finite())
        {
            return;
        }
        let min_y = polygon
            .iter()
            .map(|(_, y)| *y)
            .fold(f64::INFINITY, f64::min)
            .max(clip.y0 as f64);
        let max_y = polygon
            .iter()
            .map(|(_, y)| *y)
            .fold(f64::NEG_INFINITY, f64::max)
            .min(clip.y1 as f64);
        if min_y >= max_y {
            return;
        }
        let first_y = min_y.ceil() as i32;
        let last_y = max_y.ceil() as i32;
        for y in first_y..last_y {
            let sample = y as f64 + 0.5;
            let mut intersections = Vec::new();
            for index in 0..polygon.len() {
                let (x0, y0) = polygon[index];
                let (x1, y1) = polygon[(index + 1) % polygon.len()];
                if (y0 <= sample && y1 > sample) || (y1 <= sample && y0 > sample) {
                    let x = x0 + (sample - y0) * (x1 - x0) / (y1 - y0);
                    intersections.push(x);
                }
            }
            intersections.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            for pair in intersections.as_chunks::<2>().0 {
                let start = (pair[0].ceil() as i32).max(clip.x0);
                let end = (pair[1].floor() as i32).min(clip.x1 - 1);
                for x in start..=end {
                    self.dot(x, y, color, clip);
                }
            }
        }
    }

    fn dot(&mut self, x: i32, y: i32, color: SceneColor, clip: SubClip) {
        if x < clip.x0 || x >= clip.x1 || y < clip.y0 || y >= clip.y1 {
            return;
        }
        let col = (x.div_euclid(2)) as usize;
        let row = (y.div_euclid(4)) as usize;
        if col >= self.width || row >= self.height {
            return;
        }
        let dx = x.rem_euclid(2) as usize;
        let dy = y.rem_euclid(4) as usize;
        let bit = match (dx, dy) {
            (0, 0) => 0x01,
            (0, 1) => 0x02,
            (0, 2) => 0x04,
            (0, 3) => 0x40,
            (1, 0) => 0x08,
            (1, 1) => 0x10,
            (1, 2) => 0x20,
            (1, 3) => 0x80,
            _ => return,
        };
        let index = self.index(col, row);
        let foreground = composite(color, self.backgrounds[index]);
        let mode = self.options.color_mode;
        let cell = &mut self.buffer[(self.area.x + col as u16, self.area.y + row as u16)];
        let existing_symbol = cell.symbol().chars().next().unwrap_or(' ');
        // Mono fills rely on a block glyph because there is no colour channel.
        // A wick or line through the only cell of a candle body must not replace
        // that glyph with invisible Braille dots.
        if mode == ColorMode::Mono && matches!(existing_symbol, '█' | '▒') {
            return;
        }
        let existing = {
            let code = existing_symbol as u32;
            if (0x2800..=0x28FF).contains(&code) {
                code - 0x2800
            } else {
                0
            }
        };
        let mask = existing | bit;
        let Some(glyph) = char::from_u32(0x2800 + mask) else {
            return;
        };
        let mut temporary = [0u8; 4];
        cell.set_symbol(glyph.encode_utf8(&mut temporary));
        // A braille cell has a single foreground colour. The first primitive
        // that claims the cell owns that colour; later dots only add their
        // bits. Recolouring the whole cell made a grid line look lit up at
        // every crossing with the current-price line.
        if existing == 0 {
            cell.fg = quantize_color(foreground, mode);
        }
        self.stats.braille_dots += 1;
    }

    #[allow(clippy::too_many_arguments)]
    fn text(
        &mut self,
        pos: Point,
        text: &str,
        size: f64,
        color: SceneColor,
        align: TextAlign,
        baseline: TextBaseline,
        clip: Option<SceneRect>,
    ) {
        if text.is_empty()
            || !pos.x.is_finite()
            || !pos.y.is_finite()
            || !size.is_finite()
            || size <= 0.0
            || color.a == 0
        {
            self.stats.skipped += 1;
            return;
        }
        let text_width: i32 = text
            .chars()
            .map(|ch| UnicodeWidthChar::width(ch).unwrap_or(0) as i32)
            .sum();
        if text_width <= 0 {
            return;
        }
        let cw = self.options.cell_width;
        let ch = self.options.cell_height;
        let col = match align {
            TextAlign::Left => (pos.x / cw).floor() as i32,
            TextAlign::Center => (pos.x / cw).round() as i32 - text_width / 2,
            TextAlign::Right => (pos.x / cw).ceil() as i32 - text_width,
        };
        let row = match baseline {
            TextBaseline::Top => (pos.y / ch).floor() as i32,
            TextBaseline::Middle => ((pos.y - ch * 0.5) / ch).round() as i32,
            TextBaseline::Bottom => (pos.y / ch).ceil() as i32 - 1,
        };
        let (clip_x0, clip_x1, clip_y0, clip_y1) = self.clipped_cells(clip);
        if col < clip_x0 || col >= clip_x1 || row < clip_y0 || row >= clip_y1 {
            self.stats.skipped += 1;
            return;
        }
        let row_index = row as usize;
        let col_index = col as usize;
        let foreground = composite(color, self.backgrounds[self.index(col_index, row_index)]);
        let fg = quantize_color(foreground, self.options.color_mode);
        let mut cursor = col;
        for character in text.chars() {
            let char_width = UnicodeWidthChar::width(character).unwrap_or(0) as i32;
            if char_width <= 0 {
                continue;
            }
            if cursor + char_width > clip_x1 {
                break;
            }
            let mut temporary = [0u8; 4];
            let symbol = character.encode_utf8(&mut temporary);
            let cell = &mut self.buffer[(self.area.x + cursor as u16, self.area.y + row as u16)];
            cell.set_symbol(symbol);
            cell.fg = fg;
            for extra in 1..char_width {
                let cell = &mut self.buffer[(
                    self.area.x + (cursor + extra) as u16,
                    self.area.y + row as u16,
                )];
                cell.set_symbol(" ");
                cell.fg = fg;
            }
            cursor += char_width;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn clip_segment(
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
) -> Option<(f64, f64)> {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    for (p, q) in [
        (-dx, x0 - min_x),
        (dx, max_x - x0),
        (-dy, y0 - min_y),
        (dy, max_y - y0),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let ratio = q / p;
        if p < 0.0 {
            if ratio > t1 {
                return None;
            }
            if ratio > t0 {
                t0 = ratio;
            }
        } else {
            if ratio < t0 {
                return None;
            }
            if ratio < t1 {
                t1 = ratio;
            }
        }
    }
    Some((t0, t1))
}

/// Convert a buffer back to plain text (trailing spaces trimmed).
pub fn to_plain_text(buffer: &Buffer, area: Rect) -> String {
    let mut output = String::new();
    for y in area.y..area.bottom() {
        let mut line = String::new();
        let mut x = area.x;
        while x < area.right() {
            let symbol = buffer[(x, y)].symbol();
            line.push_str(symbol);
            let width = symbol
                .chars()
                .next()
                .and_then(UnicodeWidthChar::width)
                .unwrap_or(1)
                .max(1);
            x += 1;
            // Wide glyphs occupy following cells; our rasterizer leaves blanks
            // there. Do not emit them again into plain text.
            for _ in 1..width {
                if x < area.right() && buffer[(x, y)].symbol() == " " {
                    x += 1;
                } else {
                    break;
                }
            }
        }
        while line.ends_with(' ') {
            line.pop();
        }
        output.push_str(&line);
        output.push('\n');
    }
    output
}

fn sgr_color(color: Color, foreground: bool) -> String {
    let base = if foreground { 38 } else { 48 };
    match color {
        Color::Reset => (if foreground { "39" } else { "49" }).to_owned(),
        Color::Rgb(r, g, b) => format!("{base};2;{r};{g};{b}"),
        Color::Indexed(index) => format!("{base};5;{index}"),
        named => {
            let index = match named {
                Color::Black => 0,
                Color::Red => 1,
                Color::Green => 2,
                Color::Yellow => 3,
                Color::Blue => 4,
                Color::Magenta => 5,
                Color::Cyan => 6,
                Color::Gray => 7,
                Color::DarkGray => 8,
                Color::LightRed => 9,
                Color::LightGreen => 10,
                Color::LightYellow => 11,
                Color::LightBlue => 12,
                Color::LightMagenta => 13,
                Color::LightCyan => 14,
                Color::White => 15,
                _ => return (if foreground { "39" } else { "49" }).to_owned(),
            };
            if index < 8 {
                let code = if foreground { 30 + index } else { 40 + index };
                code.to_string()
            } else {
                let code = if foreground {
                    90 + index - 8
                } else {
                    100 + index - 8
                };
                code.to_string()
            }
        }
    }
}

/// Serialize a buffer as ANSI true-colour/256/16 text for snapshots.
pub fn to_ansi(buffer: &Buffer, area: Rect) -> String {
    let mut output = String::new();
    for y in area.y..area.bottom() {
        let mut current_fg = String::new();
        let mut current_bg = String::new();
        let mut x = area.x;
        while x < area.right() {
            let cell = &buffer[(x, y)];
            let fg = sgr_color(cell.fg, true);
            let bg = sgr_color(cell.bg, false);
            if fg != current_fg || bg != current_bg {
                let _ = write!(output, "\x1b[0;{fg};{bg}m");
                current_fg = fg;
                current_bg = bg;
            }
            let symbol = cell.symbol();
            output.push_str(symbol);
            let width = symbol
                .chars()
                .next()
                .and_then(UnicodeWidthChar::width)
                .unwrap_or(1)
                .max(1);
            x += 1;
            for _ in 1..width {
                if x < area.right() && buffer[(x, y)].symbol() == " " {
                    x += 1;
                } else {
                    break;
                }
            }
        }
        output.push_str("\x1b[0m\n");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use klinegp_core::{Dash, Layer, Prim, SceneBuilder, Theme, geometry::Rect as CoreRect};

    #[test]
    fn renders_quad_line_and_text() {
        let theme = Theme::dark();
        let mut builder = SceneBuilder::new();
        builder.push(
            Layer::Background,
            None,
            Prim::Quad {
                rect: CoreRect::new(0.0, 0.0, 160.0, 64.0),
                color: theme.bg,
                corner_radius: 0.0,
            },
        );
        builder.push(
            Layer::Series,
            None,
            Prim::Line {
                from: Point { x: 0.0, y: 0.0 },
                to: Point { x: 80.0, y: 32.0 },
                width: 1.0,
                color: theme.up,
                dash: None,
            },
        );
        builder.push(
            Layer::Axis,
            None,
            Prim::Text {
                pos: Point { x: 0.0, y: 48.0 },
                text: "HELLO".into(),
                size: 12.0,
                color: theme.axis_text,
                align: TextAlign::Left,
                baseline: TextBaseline::Top,
            },
        );
        let scene = builder.finish();
        let area = Rect::new(0, 0, 20, 4);
        let mut buffer = Buffer::empty(area);
        let stats = render_scene(&scene, area, &mut buffer, &RenderOptions::default());
        assert_eq!(stats.quads, 1);
        assert_eq!(stats.lines, 1);
        assert_eq!(stats.texts, 1);
        assert!(stats.braille_dots > 0);
        assert!(buffer[(0, 0)].symbol().chars().next().unwrap() >= '\u{2800}');
        assert!(to_plain_text(&buffer, area).contains("HELLO"));
    }

    #[test]
    fn clip_and_alpha_are_respected() {
        let mut builder = SceneBuilder::new();
        let clip = builder.clip(CoreRect::new(8.0, 0.0, 8.0, 16.0));
        builder.push(
            Layer::Series,
            Some(clip),
            Prim::Quad {
                rect: CoreRect::new(0.0, 0.0, 16.0, 16.0),
                color: SceneColor {
                    r: 255,
                    g: 0,
                    b: 0,
                    a: 128,
                },
                corner_radius: 0.0,
            },
        );
        let scene = builder.finish();
        let area = Rect::new(0, 0, 2, 1);
        let mut buffer = Buffer::empty(area);
        let options = RenderOptions::new(
            8.0,
            16.0,
            ColorMode::TrueColor,
            SceneColor {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            SceneColor {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            },
        );
        render_scene(&scene, area, &mut buffer, &options);
        assert_eq!(buffer[(0, 0)].bg, Color::Rgb(0, 0, 0));
        assert_eq!(buffer[(1, 0)].bg, Color::Rgb(128, 0, 0));
    }

    #[test]
    fn dashes_reduce_dots() {
        let mut builder = SceneBuilder::new();
        builder.push(
            Layer::Grid,
            None,
            Prim::Line {
                from: Point { x: 0.0, y: 8.0 },
                to: Point { x: 160.0, y: 8.0 },
                width: 1.0,
                color: SceneColor {
                    r: 200,
                    g: 200,
                    b: 200,
                    a: 255,
                },
                dash: Some(Dash { on: 8.0, off: 8.0 }),
            },
        );
        let scene = builder.finish();
        let area = Rect::new(0, 0, 20, 1);
        let mut dotted = Buffer::empty(area);
        let mut solid = Buffer::empty(area);
        let stats = render_scene(&scene, area, &mut dotted, &RenderOptions::default());
        let mut solid_builder = SceneBuilder::new();
        solid_builder.push(
            Layer::Grid,
            None,
            Prim::Line {
                from: Point { x: 0.0, y: 8.0 },
                to: Point { x: 160.0, y: 8.0 },
                width: 1.0,
                color: SceneColor {
                    r: 200,
                    g: 200,
                    b: 200,
                    a: 255,
                },
                dash: None,
            },
        );
        let solid_scene = solid_builder.finish();
        let solid_stats = render_scene(&solid_scene, area, &mut solid, &RenderOptions::default());
        assert!(stats.braille_dots > 0);
        assert!(stats.braille_dots < solid_stats.braille_dots);
    }

    #[test]
    fn dash_rhythm_uses_logical_pixels_not_subcell_counts() {
        // The last-price line uses a 6 px on / 4 px off dash. In an 8×16 cell a
        // horizontal braille subcell is 4 logical px, so this rhythm must stay at
        // 1–2 lit subcells and a 1-subcell gap rather than stretching to 12 cells
        // of light and 8 cells of void (which reads as a missing price line).
        let mut builder = SceneBuilder::new();
        builder.push(
            Layer::Overlay,
            None,
            Prim::Line {
                from: Point { x: 0.0, y: 12.0 },
                to: Point { x: 320.0, y: 12.0 },
                width: 1.0,
                color: SceneColor {
                    r: 88,
                    g: 166,
                    b: 255,
                    a: 255,
                },
                dash: Some(Dash { on: 6.0, off: 4.0 }),
            },
        );
        let scene = builder.finish();
        let area = Rect::new(0, 0, 40, 1);
        let mut buffer = Buffer::empty(area);
        render_scene(&scene, area, &mut buffer, &RenderOptions::default());
        let mut dots = Vec::new();
        for col in 0..40 {
            let code = buffer[(col, 0)]
                .symbol()
                .chars()
                .next()
                .and_then(|ch| (ch as u32).checked_sub(0x2800))
                .unwrap_or(0);
            dots.push(code & 0x40 != 0);
            dots.push(code & 0x80 != 0);
        }
        assert!(dots.iter().any(|lit| *lit));
        let transitions = dots.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!(
            transitions >= 20,
            "expected many 6/4 dash periods over 80 subcells, got {transitions}: {dots:?}"
        );
        let mut dark_run = 0usize;
        let mut max_dark_run = 0usize;
        for lit in &dots {
            if *lit {
                dark_run = 0;
            } else {
                dark_run += 1;
                max_dark_run = max_dark_run.max(dark_run);
            }
        }
        assert!(
            max_dark_run <= 2,
            "dash gap should stay at subcell scale, got {max_dark_run}: {dots:?}"
        );
    }

    #[test]
    fn first_braille_layer_keeps_the_cell_colour() {
        // A braille cell has only one foreground colour. When the current-price
        // line crosses a grid line, the grid is drawn first and must keep the
        // cell colour; recolouring the whole cell makes the grid look lit up at
        // every crossing.
        let mut builder = SceneBuilder::new();
        builder.push(
            Layer::Grid,
            None,
            Prim::Line {
                from: Point { x: 12.0, y: 0.0 },
                to: Point { x: 12.0, y: 16.0 },
                width: 1.0,
                color: SceneColor {
                    r: 33,
                    g: 38,
                    b: 45,
                    a: 255,
                },
                dash: None,
            },
        );
        builder.push(
            Layer::Overlay,
            None,
            Prim::Line {
                from: Point { x: 0.0, y: 12.0 },
                to: Point { x: 24.0, y: 12.0 },
                width: 1.0,
                color: SceneColor {
                    r: 88,
                    g: 166,
                    b: 255,
                    a: 255,
                },
                dash: None,
            },
        );
        let scene = builder.finish();
        let area = Rect::new(0, 0, 3, 1);
        let mut buffer = Buffer::empty(area);
        render_scene(&scene, area, &mut buffer, &RenderOptions::default());
        let shared = &buffer[(1, 0)];
        assert_eq!(shared.fg, Color::Rgb(33, 38, 45));
        assert_ne!(shared.symbol(), " ");
        assert_eq!(buffer[(0, 0)].fg, Color::Rgb(88, 166, 255));
    }

    #[test]
    fn color_modes_are_stable() {
        let color = SceneColor {
            r: 200,
            g: 50,
            b: 20,
            a: 255,
        };
        assert_eq!(
            quantize_color(color, ColorMode::TrueColor),
            Color::Rgb(200, 50, 20)
        );
        assert!(matches!(
            quantize_color(color, ColorMode::Ansi256),
            Color::Indexed(_)
        ));
        assert!(matches!(
            quantize_color(color, ColorMode::Ansi16),
            Color::Red | Color::LightRed
        ));
        assert_eq!(quantize_color(color, ColorMode::Mono), Color::Reset);
    }

    #[test]
    fn ignores_invalid_options_and_empty_area() {
        let area = Rect::new(0, 0, 0, 0);
        let mut buffer = Buffer::empty(area);
        let stats = render_scene(
            &Scene::default(),
            area,
            &mut buffer,
            &RenderOptions::default(),
        );
        assert_eq!(stats, RenderStats::default());
        let mut buffer = Buffer::empty(Rect::new(0, 0, 2, 2));
        let options = RenderOptions::new(
            f64::NAN,
            16.0,
            ColorMode::TrueColor,
            SceneColor {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            SceneColor {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            },
        );
        let stats = render_scene(
            &Scene::default(),
            Rect::new(0, 0, 2, 2),
            &mut buffer,
            &options,
        );
        assert_eq!(stats, RenderStats::default());
    }

    fn text_scene(text: &str) -> Scene {
        let mut builder = SceneBuilder::new();
        builder.push(
            Layer::Axis,
            None,
            Prim::Text {
                pos: Point { x: 0.0, y: 0.0 },
                text: text.into(),
                size: 12.0,
                color: Theme::dark().axis_text,
                align: TextAlign::Left,
                baseline: TextBaseline::Top,
            },
        );
        builder.finish()
    }

    #[test]
    fn wide_text_uses_display_width_and_truncates_at_clip() {
        let scene = text_scene("价格走势");
        let area = Rect::new(0, 0, 8, 1);
        let mut buffer = Buffer::empty(area);
        render_scene(&scene, area, &mut buffer, &RenderOptions::default());
        assert_eq!(buffer[(0, 0)].symbol(), "价");
        assert_eq!(buffer[(1, 0)].symbol(), " ");
        assert_eq!(buffer[(2, 0)].symbol(), "格");
        assert_eq!(to_plain_text(&buffer, area), "价格走势\n");
        let ansi = to_ansi(&buffer, area);
        assert!(ansi.contains("价格走势"), "ansi: {ansi:?}");

        // Only two CJK glyphs (4 cells) fit in a 4-cell area.
        let narrow = Rect::new(0, 0, 4, 1);
        let mut buffer = Buffer::empty(narrow);
        render_scene(&scene, narrow, &mut buffer, &RenderOptions::default());
        assert_eq!(buffer[(0, 0)].symbol(), "价");
        assert_eq!(buffer[(2, 0)].symbol(), "格");
        assert_eq!(to_plain_text(&buffer, narrow), "价格\n");
    }

    #[test]
    fn mono_quads_use_redundant_glyphs_outside_background() {
        let theme = Theme::dark();
        let mut builder = SceneBuilder::new();
        builder.push(
            Layer::Background,
            None,
            Prim::Quad {
                rect: CoreRect::new(0.0, 0.0, 24.0, 16.0),
                color: theme.bg,
                corner_radius: 0.0,
            },
        );
        builder.push(
            Layer::Series,
            None,
            Prim::Quad {
                rect: CoreRect::new(0.0, 0.0, 8.0, 16.0),
                color: SceneColor {
                    r: 20,
                    g: 180,
                    b: 100,
                    a: 255,
                },
                corner_radius: 0.0,
            },
        );
        builder.push(
            Layer::Series,
            None,
            Prim::Quad {
                rect: CoreRect::new(8.0, 0.0, 8.0, 16.0),
                color: SceneColor {
                    r: 200,
                    g: 40,
                    b: 40,
                    a: 255,
                },
                corner_radius: 0.0,
            },
        );
        let scene = builder.finish();
        let area = Rect::new(0, 0, 3, 1);
        let options = RenderOptions::new(8.0, 16.0, ColorMode::Mono, theme.bg, theme.axis_text);
        let mut buffer = Buffer::empty(area);
        render_scene(&scene, area, &mut buffer, &options);
        assert_eq!(buffer[(0, 0)].symbol(), "█");
        assert_eq!(buffer[(1, 0)].symbol(), "▒");
        assert_eq!(buffer[(2, 0)].symbol(), " ");

        let mut colored = Buffer::empty(area);
        let mut options = options;
        options.color_mode = ColorMode::TrueColor;
        render_scene(&scene, area, &mut colored, &options);
        assert_eq!(colored[(0, 0)].symbol(), " ");
    }

    #[test]
    fn rendering_respects_area_offset_and_leaves_outside_untouched() {
        let scene = text_scene("AB");
        let area = Rect::new(2, 1, 4, 2);
        let mut buffer = Buffer::empty(Rect::new(0, 0, 8, 4));
        render_scene(&scene, area, &mut buffer, &RenderOptions::default());
        assert_eq!(buffer[(2, 1)].symbol(), "A");
        assert_eq!(buffer[(3, 1)].symbol(), "B");
        assert_eq!(buffer[(0, 0)].symbol(), " ");
        assert_eq!(buffer[(4, 1)].symbol(), " ");
    }

    #[test]
    fn narrow_quads_snap_to_whole_cells_without_sharing_columns() {
        let theme = Theme::dark();
        let red = SceneColor {
            r: 248,
            g: 81,
            b: 73,
            a: 255,
        };
        let green = SceneColor {
            r: 63,
            g: 185,
            b: 80,
            a: 255,
        };
        let mut builder = SceneBuilder::new();
        builder.push(
            Layer::Background,
            None,
            Prim::Quad {
                rect: CoreRect::new(0.0, 0.0, 32.0, 16.0),
                color: theme.bg,
                corner_radius: 0.0,
            },
        );
        // Centers sit on cell boundaries (8 and 16 px), the worst case for
        // floor/ceil mapping: each 0.7-cell body would span two columns and the
        // later bar would overwrite its neighbor's column.
        builder.push(
            Layer::Series,
            None,
            Prim::Quad {
                rect: CoreRect::new(8.0 - 2.8, 0.0, 5.6, 16.0),
                color: red,
                corner_radius: 0.0,
            },
        );
        builder.push(
            Layer::Series,
            None,
            Prim::Quad {
                rect: CoreRect::new(16.0 - 2.8, 0.0, 5.6, 16.0),
                color: green,
                corner_radius: 0.0,
            },
        );
        let scene = builder.finish();
        let area = Rect::new(0, 0, 4, 1);
        let mut buffer = Buffer::empty(area);
        render_scene(&scene, area, &mut buffer, &RenderOptions::default());
        let base = quantize_color(theme.bg, ColorMode::TrueColor);
        assert_eq!(buffer[(0, 0)].bg, base, "first column must stay empty");
        assert_eq!(buffer[(1, 0)].bg, Color::Rgb(248, 81, 73));
        assert_eq!(buffer[(2, 0)].bg, Color::Rgb(63, 185, 80));
        assert_eq!(buffer[(3, 0)].bg, base, "last column must stay empty");
    }

    #[test]
    fn mono_wick_keeps_the_body_glyph() {
        let theme = Theme::dark();
        let red = SceneColor {
            r: 200,
            g: 40,
            b: 40,
            a: 255,
        };
        let mut builder = SceneBuilder::new();
        builder.push(
            Layer::Background,
            None,
            Prim::Quad {
                rect: CoreRect::new(0.0, 0.0, 24.0, 16.0),
                color: theme.bg,
                corner_radius: 0.0,
            },
        );
        builder.push(
            Layer::Series,
            None,
            Prim::Quad {
                rect: CoreRect::new(8.0, 0.0, 8.0, 16.0),
                color: red,
                corner_radius: 0.0,
            },
        );
        builder.push(
            Layer::Series,
            None,
            Prim::Line {
                from: Point { x: 12.0, y: 0.0 },
                to: Point { x: 12.0, y: 16.0 },
                width: 1.0,
                color: red,
                dash: None,
            },
        );
        let scene = builder.finish();
        let area = Rect::new(0, 0, 3, 1);
        let options = RenderOptions::new(8.0, 16.0, ColorMode::Mono, theme.bg, theme.axis_text);
        let mut buffer = Buffer::empty(area);
        render_scene(&scene, area, &mut buffer, &options);
        assert_eq!(buffer[(1, 0)].symbol(), "▒");
        assert_eq!(buffer[(0, 0)].symbol(), " ");
        assert_eq!(buffer[(2, 0)].symbol(), " ");
    }
}
