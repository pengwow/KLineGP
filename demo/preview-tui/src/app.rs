//! Interactive application model for the terminal spike.

use std::time::Instant;

use klinegp_core::{
    ChartLayout, ChartStyle, DEFAULT_RIGHT_PADDING_RATIO, DisplayOptions, IndicatorSet, Locale,
    Period, PriceScaleMode, Rect as SceneRect, Series, Theme, Viewport, clamp_viewport,
    format_price_with_options, solve_layout, visible_range, zoom_at,
};
use klinegp_preview_data::{SYMBOLS, build_demo_series, period_label};
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
};
use unicode_width::UnicodeWidthStr;

use crate::render::{
    ColorMode, RenderOptions, RenderStats, fill_buffer, quantize_color, render_scene,
};
use crate::scene::{SceneRequest, compose_scene, terminal_bindings, terminal_layout};

/// Virtual logical pixels per terminal cell used by the spike.
pub const CELL_WIDTH: f64 = 8.0;
pub const CELL_HEIGHT: f64 = 16.0;
const TITLE_ROW: u16 = 1;
const FOOTER_ROW: u16 = 1;

/// Symbolic input actions, independent of the terminal event backend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    PanLeft,
    PanRight,
    ZoomIn,
    ZoomOut,
    Follow,
    Reset,
    Quit,
}

/// State for one terminal chart session.
pub struct TuiApp {
    series: Series,
    indicators: IndicatorSet,
    layout: ChartLayout,
    theme: Theme,
    display: DisplayOptions,
    viewport: Viewport,
    auto_follow: bool,
    color_mode: ColorMode,
    title: String,
    last_plot: Option<SceneRect>,
    last_stats: Option<RenderStats>,
    last_scene_prims: usize,
    last_scene_build_us: f64,
    last_render_us: f64,
}

impl TuiApp {
    /// Build a demo application from deterministic synthetic data.
    pub fn synthetic(
        symbol_index: usize,
        period: Period,
        color_mode: ColorMode,
    ) -> Result<Self, String> {
        let series = build_demo_series(symbol_index, period)
            .map_err(|error| format!("failed to build synthetic series: {error}"))?;
        let symbol = SYMBOLS
            .get(symbol_index)
            .map(|symbol| symbol.code)
            .unwrap_or("KLINE-DEMO");
        let title = format!(
            "KLineGP TUI spike | {symbol} {} | synthetic",
            period_label(period)
        );
        Ok(Self::new(series, title, color_mode))
    }

    /// Build an application from an arbitrary closed-bar series.
    pub fn new(series: Series, title: impl Into<String>, color_mode: ColorMode) -> Self {
        let bindings = terminal_bindings();
        let mut indicators = IndicatorSet::from_bindings(&bindings);
        let _ = indicators.sync_all(&series);
        Self {
            series,
            indicators,
            layout: terminal_layout(CELL_WIDTH, CELL_HEIGHT),
            theme: Theme::dark(),
            display: DisplayOptions::default(),
            viewport: Viewport {
                right: f64::NAN,
                bar_width: CELL_WIDTH,
                right_padding_ratio: DEFAULT_RIGHT_PADDING_RATIO,
            },
            auto_follow: true,
            color_mode,
            title: title.into(),
            last_plot: None,
            last_stats: None,
            last_scene_prims: 0,
            last_scene_build_us: 0.0,
            last_render_us: 0.0,
        }
    }

    pub fn series(&self) -> &Series {
        &self.series
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    pub fn auto_follow(&self) -> bool {
        self.auto_follow
    }

    pub fn color_mode(&self) -> ColorMode {
        self.color_mode
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    /// Override the header title.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn last_stats(&self) -> Option<RenderStats> {
        self.last_stats
    }

    pub fn last_scene_prims(&self) -> usize {
        self.last_scene_prims
    }

    pub fn last_scene_build_us(&self) -> f64 {
        self.last_scene_build_us
    }

    pub fn last_render_us(&self) -> f64 {
        self.last_render_us
    }

    /// Apply one semantic input. Returns `true` when the caller should quit.
    pub fn handle_input(&mut self, input: Input) -> bool {
        match input {
            Input::Quit => return true,
            Input::Reset => {
                self.viewport = Viewport {
                    right: f64::NAN,
                    bar_width: CELL_WIDTH,
                    right_padding_ratio: DEFAULT_RIGHT_PADDING_RATIO,
                };
                self.auto_follow = true;
            }
            Input::Follow => {
                self.auto_follow = true;
            }
            Input::PanLeft | Input::PanRight | Input::ZoomIn | Input::ZoomOut => {
                let Some(plot) = self.last_plot else {
                    return false;
                };
                let length = self.series.len();
                match input {
                    Input::PanLeft | Input::PanRight => {
                        let visible = plot.width / self.viewport.bar_width.max(1e-9);
                        let step = (visible * 0.12).ceil().max(1.0);
                        let delta = if matches!(input, Input::PanLeft) {
                            -step
                        } else {
                            step
                        };
                        let mut viewport = self.viewport;
                        viewport.right += delta;
                        self.viewport = clamp_viewport(viewport, length, plot.width);
                        self.auto_follow = false;
                    }
                    Input::ZoomIn | Input::ZoomOut => {
                        let factor = if matches!(input, Input::ZoomIn) {
                            1.25
                        } else {
                            0.8
                        };
                        let anchor = plot.x + plot.width * 0.5;
                        self.viewport = clamp_viewport(
                            zoom_at(&self.viewport, anchor, factor, plot),
                            length,
                            plot.width,
                        );
                        self.auto_follow = false;
                    }
                    _ => {}
                }
            }
        }
        false
    }

    /// Render the full terminal frame into `buffer`. Returns rasterizer stats.
    pub fn render(&mut self, area: Rect, buffer: &mut Buffer) -> RenderStats {
        if area.width == 0 || area.height == 0 {
            return RenderStats::default();
        }
        fill_buffer(
            buffer,
            area,
            self.theme.axis_text,
            self.theme.bg,
            self.color_mode,
        );

        if area.height <= TITLE_ROW + FOOTER_ROW || area.width < 30 || area.height < 12 {
            if area.height > 1 {
                let style = self.text_style(self.theme.tooltip_text);
                buffer.set_stringn(
                    area.x + 1,
                    area.y + 1,
                    "terminal too small (need at least 30x12)",
                    usize::from(area.width.saturating_sub(2)),
                    style,
                );
            }
            return RenderStats::default();
        }

        let inner = Rect::new(
            area.x,
            area.y + TITLE_ROW,
            area.width,
            area.height - TITLE_ROW - FOOTER_ROW,
        );
        let logical = SceneRect::new(
            0.0,
            0.0,
            f64::from(inner.width) * CELL_WIDTH,
            f64::from(inner.height) * CELL_HEIGHT,
        );
        let pre_solved = solve_layout(&self.layout, logical);
        let Some(main) = pre_solved.panes.first() else {
            return RenderStats::default();
        };
        if !main.plot.is_valid() {
            return RenderStats::default();
        }
        let plot = main.plot;
        self.last_plot = Some(plot);

        let mut viewport = self.viewport;
        if self.auto_follow {
            viewport.right = f64::NAN;
        }
        viewport = clamp_viewport(viewport, self.series.len(), plot.width);
        self.viewport = viewport;

        let build_started = Instant::now();
        let composed = compose_scene(&SceneRequest {
            series: &self.series,
            indicators: &self.indicators,
            viewport: &self.viewport,
            layout: &self.layout,
            theme: &self.theme,
            display: &self.display,
            locale: Locale::EnUs,
            available_width: logical.width,
            available_height: logical.height,
            cell_width: CELL_WIDTH,
            cell_height: CELL_HEIGHT,
            chart_style: ChartStyle::CandleSolid,
            price_scale_mode: PriceScaleMode::Linear,
            show_last_price_line: true,
        });
        let scene_build_us = build_started.elapsed().as_secs_f64() * 1_000_000.0;
        let scene_prims = composed.scene.prims.len();

        let render_started = Instant::now();
        let options = RenderOptions::new(
            CELL_WIDTH,
            CELL_HEIGHT,
            self.color_mode,
            self.theme.bg,
            self.theme.axis_text,
        );
        let stats = render_scene(&composed.scene, inner, buffer, &options);
        let render_us = render_started.elapsed().as_secs_f64() * 1_000_000.0;
        self.last_scene_prims = scene_prims;
        self.last_scene_build_us = scene_build_us;
        self.last_render_us = render_us;
        self.last_stats = Some(stats);

        self.draw_chrome(area, buffer, plot);
        stats
    }

    fn draw_chrome(&self, area: Rect, buffer: &mut Buffer, plot: SceneRect) {
        let width = usize::from(area.width);
        let title_style = self.text_style(self.theme.tooltip_text);
        let hint_style = self.text_style(self.theme.axis_text);
        let last = self.series.last();
        let left = self.title.as_str();
        let status = match last {
            Some(bar) => {
                let range = visible_range(&self.viewport, plot, self.series.len());
                format!(
                    "last {} | bars {}..{} of {} | {:.0}x | {}",
                    format_price_with_options(bar.close, &self.display),
                    range.start,
                    range.end,
                    self.series.len(),
                    self.viewport.bar_width,
                    self.color_mode.label()
                )
            }
            None => format!("empty series | {}", self.color_mode.label()),
        };
        let left_width = UnicodeWidthStr::width(left);
        let status_width = UnicodeWidthStr::width(status.as_str());
        buffer.set_stringn(area.x, area.y, left, width, title_style);
        if left_width + status_width + 2 <= width {
            let x = area.x + (width - status_width) as u16;
            buffer.set_stringn(x, area.y, status.as_str(), status_width, hint_style);
        }

        let hint = "h/l pan | +/- zoom | f follow | r reset | q quit";
        buffer.set_stringn(
            area.x,
            area.bottom().saturating_sub(1),
            hint,
            width,
            hint_style,
        );
    }

    fn text_style(&self, foreground: klinegp_core::Color) -> Style {
        Style::default()
            .fg(self.ratatui(foreground, self.theme.bg))
            .bg(quantize_color(self.theme.bg, self.color_mode))
    }

    fn ratatui(&self, foreground: klinegp_core::Color, background: klinegp_core::Color) -> Color {
        quantize_color(
            crate::render::composite(foreground, background),
            self.color_mode,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::to_plain_text;
    use klinegp_core::Period;

    fn render_text(app: &mut TuiApp, width: u16, height: u16) -> (String, RenderStats) {
        let area = Rect::new(0, 0, width, height);
        let mut buffer = Buffer::empty(area);
        let stats = app.render(area, &mut buffer);
        (to_plain_text(&buffer, area), stats)
    }

    #[test]
    fn synthetic_chart_produces_cells_and_labels() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let (text, stats) = render_text(&mut app, 110, 34);
        assert!(stats.quads > 0, "expected candle/background quads");
        assert!(stats.lines > 0, "expected grid/candle/indicator lines");
        assert!(stats.texts > 0, "expected axis/legend text");
        assert!(stats.braille_dots > 0, "expected braille geometry");
        assert!(text.contains("KLINE-DEMO"), "header missing: {text}");
        assert!(text.contains("MA(20)"), "MA(20) legend missing: {text}");
        assert!(
            !text.contains("Params"),
            "terminal legend kept GPUI action: {text}"
        );
        assert!(text.contains("VOL"), "VOL legend missing: {text}");
        assert!(text.lines().count() == 34);
    }

    #[test]
    fn render_is_deterministic_while_following() {
        let mut first = TuiApp::synthetic(1, Period::Hour1, ColorMode::TrueColor).unwrap();
        let mut second = TuiApp::synthetic(1, Period::Hour1, ColorMode::TrueColor).unwrap();
        let (a, _) = render_text(&mut first, 100, 30);
        let (b, _) = render_text(&mut second, 100, 30);
        let (a2, _) = render_text(&mut first, 100, 30);
        assert_eq!(a, b);
        assert_eq!(a, a2);
    }

    #[test]
    fn pan_zoom_follow_and_reset_change_viewport() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor).unwrap();
        let _ = render_text(&mut app, 100, 30);
        let initial = app.viewport();
        assert!(app.auto_follow());
        assert!(!app.handle_input(Input::PanLeft));
        let _ = render_text(&mut app, 100, 30);
        let panned = app.viewport();
        assert!(!app.auto_follow());
        assert!(panned.right < initial.right);
        assert!(!app.handle_input(Input::ZoomIn));
        let _ = render_text(&mut app, 100, 30);
        let zoomed = app.viewport();
        assert!(zoomed.bar_width > panned.bar_width);
        assert!(!app.handle_input(Input::Reset));
        let _ = render_text(&mut app, 100, 30);
        assert!(app.auto_follow());
        assert!((app.viewport().bar_width - CELL_WIDTH).abs() < 1e-9);
        assert!(!app.handle_input(Input::PanRight));
        let _ = render_text(&mut app, 100, 30);
        assert!(!app.auto_follow());
        assert!(!app.handle_input(Input::Follow));
        let _ = render_text(&mut app, 100, 30);
        assert!(app.auto_follow());
        assert!(app.handle_input(Input::Quit));
    }

    #[test]
    fn small_areas_do_not_panic() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::Ansi16).unwrap();
        for (width, height) in [(1, 1), (20, 5), (29, 11), (30, 12), (80, 24)] {
            let area = Rect::new(0, 0, width, height);
            let mut buffer = Buffer::empty(area);
            let _ = app.render(area, &mut buffer);
        }
    }

    #[test]
    fn ansi_snapshot_contains_escape_sequences() {
        let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::Ansi256).unwrap();
        let area = Rect::new(0, 0, 80, 24);
        let mut buffer = Buffer::empty(area);
        let _ = app.render(area, &mut buffer);
        let ansi = crate::render::to_ansi(&buffer, area);
        assert!(ansi.contains("\x1b["));
        assert!(ansi.contains("KLINE-DEMO"));
    }
}
