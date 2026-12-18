//! KLineGP P0 GPUI spike: a temporary probe for 100,000 synthetic candles.
//!
//! This example is intentionally self-contained: it does not call the P1 `klinegp-core` API,
//! does not enter the `klinegp-gpui` public surface, and is not production code.

use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    Bounds, Context, PathBuilder, Render, Window, WindowBounds, WindowOptions, canvas, div, fill,
    point, prelude::*, px, rgb, size,
};
use gpui_platform::application;

const SEED: u64 = 0x4B4C_494E_4547_5000;
const N_BARS: usize = 100_000;
const INITIAL_BAR_WIDTH: f64 = 8.0;
const MIN_BAR_WIDTH: f64 = 0.2;
const MAX_BAR_WIDTH: f64 = 40.0;
const RIGHT_PADDING_RATIO: f64 = 0.08;
const VISIBLE_OVERSCAN_BARS: usize = 1;
const FULL_CANDLE_MIN_BAR_WIDTH: f64 = 1.5;
const PRICE_PAD_RATIO: f64 = 0.06;

// P0-local palette (not the final theme system).
const COLOR_BG: u32 = 0x000D_1117;
const COLOR_GRID: u32 = 0x0021_262D;
const COLOR_UP: u32 = 0x00F8_5149;
const COLOR_DOWN: u32 = 0x003F_B950;

/// A P0-local OHLCV bar. Timestamps are UTC milliseconds; prices are in price units.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bar {
    ts: i64,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

impl Bar {
    /// Returns true when all fields are finite, volume is non-negative and OHLC is consistent.
    fn is_valid(&self) -> bool {
        [self.open, self.high, self.low, self.close]
            .iter()
            .all(|v| v.is_finite())
            && self.volume.is_finite()
            && self.volume >= 0.0
            && self.high >= self.open.max(self.close)
            && self.low <= self.open.min(self.close)
    }
}

/// The deterministic SplitMix64 generator from the P0 design spec.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Returns a uniform value in [0, 1).
    fn next_unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / 2_f64.powi(53)
    }
}

/// Generates `n` deterministic 1-minute synthetic bars (UTC ms timestamps, price units).
fn generate_bars(n: usize) -> Vec<Bar> {
    let mut rng = SplitMix64::new(SEED);
    let mut bars = Vec::with_capacity(n);
    let mut prev_close = 100.0;
    for i in 0..n {
        let u1 = rng.next_unit();
        let u2 = rng.next_unit();
        let u3 = rng.next_unit();
        let u4 = rng.next_unit();
        let open = if i == 0 { 100.0 } else { prev_close };
        let close = open * (1.0 + (u1 - 0.5) * 0.01);
        let high = open.max(close) * (1.0 + u2 * 0.002);
        let low = open.min(close) * (1.0 - u3 * 0.002);
        let volume = 1000.0 + u4 * 9000.0;
        let bar = Bar {
            ts: 1_704_067_200_000_i64 + i as i64 * 60_000,
            open,
            high,
            low,
            close,
            volume,
        };
        assert!(bar.is_valid(), "generated invalid bar at index {i}");
        bars.push(bar);
        prev_close = close;
    }
    bars
}

/// A rectangle in scene-local logical pixels (origin at the canvas top-left, y down).
#[derive(Clone, Copy, Debug, PartialEq)]
struct RectF {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl RectF {
    fn right(&self) -> f64 {
        self.x + self.w
    }
}

/// P0 viewport: `right` is the continuous bar index at the plot's right edge.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Viewport {
    right: f64,
    bar_width: f64,
}

impl Viewport {
    /// Initial view: 8 px/bar, automatically following the newest bar with 8% right padding.
    fn initial(series_len: usize, plot_width: f64) -> Self {
        let bar_width = INITIAL_BAR_WIDTH.clamp(MIN_BAR_WIDTH, MAX_BAR_WIDTH);
        Self {
            right: auto_follow_right(series_len, bar_width, plot_width, RIGHT_PADDING_RATIO),
            bar_width,
        }
    }
}

/// Right edge index that puts the newest bar center `ratio * plot_width` from the right edge.
fn auto_follow_right(
    series_len: usize,
    bar_width: f64,
    plot_width: f64,
    right_padding_ratio: f64,
) -> f64 {
    if series_len == 0
        || !plot_width.is_finite()
        || plot_width <= 0.0
        || !bar_width.is_finite()
        || bar_width <= 0.0
    {
        return 0.0;
    }
    (series_len - 1) as f64 + right_padding_ratio * (plot_width / bar_width)
}

/// Maps a continuous bar index (not restricted to the data range) to scene-local x in logical px.
fn index_to_x(vp: &Viewport, index: f64, plot: RectF) -> f64 {
    plot.right() - (vp.right - index) * vp.bar_width
}

/// Returns the bar indices intersecting the plot, expanded by one overscan bar on each side.
fn visible_range(vp: &Viewport, plot: RectF, total_bars: usize) -> Range<usize> {
    if !plot.w.is_finite()
        || !plot.h.is_finite()
        || plot.w <= 0.0
        || plot.h <= 0.0
        || !vp.bar_width.is_finite()
        || vp.bar_width <= 0.0
        || !vp.right.is_finite()
    {
        return 0..0;
    }
    let n_vis = plot.w / vp.bar_width;
    let left = vp.right - n_vis;
    let start = (left.floor() - VISIBLE_OVERSCAN_BARS as f64)
        .max(0.0)
        .min(total_bars as f64) as usize;
    let end = (vp.right.ceil() + VISIBLE_OVERSCAN_BARS as f64)
        .max(0.0)
        .min(total_bars as f64) as usize;
    if start >= end {
        start..start
    } else {
        start..end
    }
}

/// A straight segment in scene-local logical pixels.
#[derive(Clone, Copy, Debug)]
struct Segment {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

/// A candle body (scene-local logical px) and its direction (close >= open).
#[derive(Clone, Copy, Debug)]
struct Body {
    rect: RectF,
    up: bool,
}

/// Everything the P0 paint callback needs, built once per frame in prepaint.
struct P0Scene {
    plot: RectF,
    grid: Vec<Segment>,
    wicks_up: Vec<Segment>,
    wicks_down: Vec<Segment>,
    bodies: Vec<Body>,
}

/// Builds the P0 scene: background/grid geometry plus visible wicks and (in Full mode) candle bodies.
fn build_scene(bars: &[Bar], vp: &Viewport, plot: RectF) -> P0Scene {
    let mut scene = P0Scene {
        plot,
        grid: Vec::new(),
        wicks_up: Vec::new(),
        wicks_down: Vec::new(),
        bodies: Vec::new(),
    };
    if !plot.w.is_finite() || !plot.h.is_finite() || plot.w <= 0.0 || plot.h <= 0.0 {
        return scene;
    }

    // Six horizontal grid lines and a vertical line every 120 logical px.
    for i in 1..=6 {
        let y = plot.h * i as f64 / 7.0;
        scene.grid.push(Segment {
            x1: 0.0,
            y1: y,
            x2: plot.w,
            y2: y,
        });
    }
    let mut x = 0.0;
    while x <= plot.w {
        scene.grid.push(Segment {
            x1: x,
            y1: 0.0,
            x2: x,
            y2: plot.h,
        });
        x += 120.0;
    }

    let range = visible_range(vp, plot, bars.len());
    if range.is_empty() {
        return scene;
    }
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for bar in &bars[range.clone()] {
        if bar.low.is_finite() {
            lo = lo.min(bar.low);
        }
        if bar.high.is_finite() {
            hi = hi.max(bar.high);
        }
    }
    if !lo.is_finite() || !hi.is_finite() {
        return scene;
    }
    if hi - lo <= f64::EPSILON * hi.abs().max(lo.abs()).max(1.0) {
        let mid = (lo + hi) * 0.5;
        let delta = if mid == 0.0 { 1.0 } else { mid.abs() * 0.01 };
        lo = mid - delta;
        hi = mid + delta;
    }
    let span = hi - lo;
    let inner_top = plot.y + plot.h * PRICE_PAD_RATIO;
    let inner_h = plot.h * (1.0 - 2.0 * PRICE_PAD_RATIO);
    let price_to_y = |price: f64| inner_top + (hi - price) / span * inner_h;
    let full_mode = vp.bar_width >= FULL_CANDLE_MIN_BAR_WIDTH;
    let body_width = (vp.bar_width * 0.7).max(1.0).min(vp.bar_width);

    for i in range {
        let bar = bars[i];
        let y_high = price_to_y(bar.high);
        let y_low = price_to_y(bar.low);
        if !y_high.is_finite() || !y_low.is_finite() {
            continue;
        }
        let cx = index_to_x(vp, i as f64, plot);
        let up = bar.close >= bar.open;
        let wick = Segment {
            x1: cx,
            y1: y_high,
            x2: cx,
            y2: y_low,
        };
        if up {
            scene.wicks_up.push(wick);
        } else {
            scene.wicks_down.push(wick);
        }
        if full_mode {
            let y_top = price_to_y(bar.open.max(bar.close));
            let y_bottom = price_to_y(bar.open.min(bar.close));
            let h = (y_bottom - y_top).max(1.0);
            scene.bodies.push(Body {
                rect: RectF {
                    x: cx - body_width * 0.5,
                    y: y_top,
                    w: body_width,
                    h,
                },
                up,
            });
        }
    }
    scene
}

fn window_bounds(origin: gpui::Point<gpui::Pixels>, rect: RectF) -> Bounds<gpui::Pixels> {
    Bounds {
        origin: point(origin.x + px(rect.x as f32), origin.y + px(rect.y as f32)),
        size: size(px(rect.w as f32), px(rect.h as f32)),
    }
}

fn paint_segments(
    window: &mut Window,
    origin: gpui::Point<gpui::Pixels>,
    segments: &[Segment],
    color: u32,
) {
    if segments.is_empty() {
        return;
    }
    let mut builder = PathBuilder::stroke(px(1.0));
    for seg in segments {
        builder.move_to(point(
            origin.x + px(seg.x1 as f32),
            origin.y + px(seg.y1 as f32),
        ));
        builder.line_to(point(
            origin.x + px(seg.x2 as f32),
            origin.y + px(seg.y2 as f32),
        ));
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, rgb(color));
    }
}

/// Translates the P0 scene into GPUI paint calls (paint encode stage).
fn paint_scene(window: &mut Window, bounds: Bounds<gpui::Pixels>, scene: &P0Scene) {
    let _ = scene.plot;
    window.paint_quad(fill(bounds, rgb(COLOR_BG)));
    paint_segments(window, bounds.origin, &scene.grid, COLOR_GRID);
    paint_segments(window, bounds.origin, &scene.wicks_up, COLOR_UP);
    paint_segments(window, bounds.origin, &scene.wicks_down, COLOR_DOWN);
    for body in &scene.bodies {
        let color = if body.up { COLOR_UP } else { COLOR_DOWN };
        window.paint_quad(fill(window_bounds(bounds.origin, body.rect), rgb(color)));
    }
}

struct P0Model {
    viewport: Option<Viewport>,
}

struct P0View {
    bars: Rc<Vec<Bar>>,
    model: Rc<RefCell<P0Model>>,
}

impl P0View {
    fn new(bars: Rc<Vec<Bar>>) -> Self {
        Self {
            bars,
            model: Rc::new(RefCell::new(P0Model { viewport: None })),
        }
    }
}

impl Render for P0View {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let bars = Rc::clone(&self.bars);
        let model = Rc::clone(&self.model);
        div().size_full().child(
            canvas(
                move |bounds, _window, _cx| {
                    let plot = RectF {
                        x: 0.0,
                        y: 0.0,
                        w: f64::from(bounds.size.width),
                        h: f64::from(bounds.size.height),
                    };
                    let mut model = model.borrow_mut();
                    let vp = match model.viewport {
                        Some(vp) => vp,
                        None => {
                            let vp = Viewport::initial(bars.len(), plot.w);
                            model.viewport = Some(vp);
                            vp
                        }
                    };
                    build_scene(&bars, &vp, plot)
                },
                move |bounds, scene, window, _cx| {
                    paint_scene(window, bounds, &scene);
                },
            )
            .size_full(),
        )
    }
}

fn main() {
    let bars = Rc::new(generate_bars(N_BARS));
    println!("generated {} bars", bars.len());

    application().run(move |cx| {
        let window_bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
        let bars = Rc::clone(&bars);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(window_bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("KLineGP · P0 Spike".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| cx.new(|_| P0View::new(bars)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix64_matches_reference_sequence() {
        let mut rng = SplitMix64::new(0x4B4C_494E_4547_5000_u64);
        assert_eq!(rng.next_u64(), 0xF275_A7F7_08E2_1DDF_u64);
        let mut rng = SplitMix64::new(0x4B4C_494E_4547_5000_u64);
        assert_eq!(rng.next_unit(), 0.947_107_789_813_238_2_f64);
        assert_eq!(rng.next_unit(), 0.853_858_780_616_325_4_f64);
    }

    #[test]
    fn generates_100k_deterministic_valid_bars() {
        let bars = generate_bars(100_000);
        assert_eq!(bars.len(), 100_000);
        let first = bars[0];
        assert_eq!(first.ts, 1_704_067_200_000);
        assert_eq!(first.open, 100.0);
        assert!((first.close - 100.447_107_789_813_23).abs() < 1e-12);
        assert!((first.high - 100.618_643_079_760_91).abs() < 1e-12);
        assert!((first.low - 99.820_760_137_388_43).abs() < 1e-12);
        assert!((first.volume - 6255.170_706_968_007).abs() < 1e-10);
        let last = bars[99_999];
        assert_eq!(last.ts, 1_710_067_140_000);
        assert!((last.close - 41.125_409_416_902_19).abs() < 1e-12);
        for (i, bar) in bars.iter().enumerate() {
            assert_eq!(bar.ts, 1_704_067_200_000 + i as i64 * 60_000);
            assert!(bar.is_valid());
            if i > 0 {
                assert_eq!(bar.open, bars[i - 1].close);
            }
        }
    }
}
