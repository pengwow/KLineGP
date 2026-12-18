//! KLineGP P0 GPUI spike: a temporary probe for 100,000 synthetic candles.
//!
//! This example is intentionally self-contained: it does not call the P1 `klinegp-core` API,
//! does not enter the `klinegp-gpui` public surface, and is not production code.

use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    Bounds, Context, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder,
    Pixels, Render, ScrollDelta, ScrollEvent, Window, WindowBounds, WindowOptions, canvas, div,
    fill, point, prelude::*, px, rgb, size,
};
use gpui_platform::application;

const SEED: u64 = 0x4B4C_494E_4547_5000;
const N_BARS: usize = 100_000;
const INITIAL_BAR_WIDTH: f64 = 8.0;
const MIN_BAR_WIDTH: f64 = 0.2;
const MAX_BAR_WIDTH: f64 = 40.0;
const RIGHT_PADDING_RATIO: f64 = 0.08;
const MAX_LEFT_BLANK_RATIO: f64 = 0.30;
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

/// Returns whether `right` is at the auto-follow position within a small numeric tolerance.
fn is_auto_follow(vp: &Viewport, series_len: usize, plot_width: f64) -> bool {
    if !vp.right.is_finite() || !vp.bar_width.is_finite() || vp.bar_width <= 0.0 {
        return false;
    }
    let target = auto_follow_right(series_len, vp.bar_width, plot_width, RIGHT_PADDING_RATIO);
    (vp.right - target).abs() <= 1e-6_f64.max(target.abs() * 1e-9)
}

/// Clamps bar width to [0.2, 40] px and `right` to the P0 data/blank-space bounds.
fn clamp_viewport(mut vp: Viewport, series_len: usize, plot_width: f64) -> Viewport {
    vp.bar_width = if vp.bar_width.is_finite() {
        vp.bar_width.clamp(MIN_BAR_WIDTH, MAX_BAR_WIDTH)
    } else {
        INITIAL_BAR_WIDTH
    };
    if series_len == 0 || !plot_width.is_finite() || plot_width <= 0.0 {
        vp.right = 0.0;
        return vp;
    }
    let n_vis = plot_width / vp.bar_width;
    let max_right = auto_follow_right(series_len, vp.bar_width, plot_width, RIGHT_PADDING_RATIO);
    let min_right = ((1.0 - MAX_LEFT_BLANK_RATIO) * n_vis).min(max_right);
    vp.right = if vp.right.is_finite() {
        vp.right.clamp(min_right, max_right)
    } else {
        max_right
    };
    vp
}

/// Maps a scene-local x (logical px) to a continuous bar index without rounding.
fn x_to_index(vp: &Viewport, x: f64, plot: RectF) -> f64 {
    if !vp.bar_width.is_finite() || vp.bar_width <= 0.0 {
        return vp.right;
    }
    vp.right - (plot.right() - x) / vp.bar_width
}

/// Converts a logical scroll delta in px to a zoom factor; wheel up has negative dy.
fn wheel_factor(dy: f64) -> f64 {
    (-dy * 0.002).exp()
}

/// Zooms around a scene-local anchor x (logical px), then clamps to P0 bounds.
fn zoom_at(vp: Viewport, anchor_x: f64, factor: f64, plot: RectF, series_len: usize) -> Viewport {
    if !factor.is_finite()
        || factor <= 0.0
        || !vp.bar_width.is_finite()
        || vp.bar_width <= 0.0
        || !anchor_x.is_finite()
    {
        return clamp_viewport(vp, series_len, plot.w);
    }
    let anchor_index = x_to_index(&vp, anchor_x, plot);
    let bar_width = (vp.bar_width * factor).clamp(MIN_BAR_WIDTH, MAX_BAR_WIDTH);
    let right = anchor_index + (plot.right() - anchor_x) / bar_width;
    clamp_viewport(Viewport { right, bar_width }, series_len, plot.w)
}

/// Pans by pointer movement `dx` in logical px: dragging right exposes earlier bars.
fn pan_by_pixels(vp: Viewport, dx: f64, series_len: usize, plot_width: f64) -> Viewport {
    if !dx.is_finite() || !vp.bar_width.is_finite() || vp.bar_width <= 0.0 {
        return clamp_viewport(vp, series_len, plot_width);
    }
    let next = Viewport {
        right: vp.right - dx / vp.bar_width,
        ..vp
    };
    clamp_viewport(next, series_len, plot_width)
}

/// On resize, recomputes `right` only when auto-following; otherwise preserves it and clamps.
fn resize_viewport(
    vp: Viewport,
    old_plot_width: f64,
    new_plot_width: f64,
    series_len: usize,
) -> Viewport {
    if !new_plot_width.is_finite() || new_plot_width <= 0.0 {
        return vp;
    }
    let following = is_auto_follow(&vp, series_len, old_plot_width);
    let mut next = vp;
    if following {
        next.right = auto_follow_right(
            series_len,
            vp.bar_width,
            new_plot_width,
            RIGHT_PADDING_RATIO,
        );
    }
    clamp_viewport(next, series_len, new_plot_width)
}

/// Converts window-space logical x (px) to canvas-local x (px) by subtracting the canvas origin.
fn window_to_local_x(window_x: f64, bounds_origin_x: f64) -> f64 {
    window_x - bounds_origin_x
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

#[derive(Clone, Copy, Debug)]
struct DragState {
    last_local_x: f64,
}

#[derive(Default)]
struct EventLog {
    mouse_down: u64,
    mouse_move: u64,
    mouse_move_logged: u64,
    mouse_up: u64,
    scroll_events: u64,
    resizes: u64,
    zoom_max_drift_px: f64,
    zoom_drift_samples: u64,
}

struct P0Model {
    viewport: Option<Viewport>,
    bounds: Option<Bounds<Pixels>>,
    drag: Option<DragState>,
    log: EventLog,
}

struct P0View {
    bars: Rc<Vec<Bar>>,
    model: Rc<RefCell<P0Model>>,
}

impl P0View {
    fn new(bars: Rc<Vec<Bar>>) -> Self {
        Self {
            bars,
            model: Rc::new(RefCell::new(P0Model {
                viewport: None,
                bounds: None,
                drag: None,
                log: EventLog::default(),
            })),
        }
    }

    fn on_mouse_down(&mut self, ev: &MouseDownEvent, cx: &mut Context<Self>) {
        let mut model = self.model.borrow_mut();
        let Some(bounds) = model.bounds else {
            return;
        };
        let position = ev.position;
        let origin = bounds.origin;
        let local_x = window_to_local_x(f64::from(position.x), f64::from(origin.x));
        let local_y = f64::from(position.y) - f64::from(origin.y);
        model.drag = Some(DragState {
            last_local_x: local_x,
        });
        model.log.mouse_down += 1;
        model.log.mouse_move_logged = 0;
        println!(
            "[event] mouse_down button={:?} position=({:.2},{:.2}) bounds.origin=({:.2},{:.2}) local=({:.2},{:.2}) [position and origin are window logical px]",
            ev.button,
            f64::from(position.x),
            f64::from(position.y),
            f64::from(origin.x),
            f64::from(origin.y),
            local_x,
            local_y
        );
        drop(model);
        cx.notify();
    }

    fn on_mouse_move(&mut self, ev: &MouseMoveEvent, cx: &mut Context<Self>) {
        let mut model = self.model.borrow_mut();
        if model.drag.is_none() {
            return;
        }
        if ev.pressed_button != Some(MouseButton::Left) {
            model.drag = None;
            return;
        }
        let Some(bounds) = model.bounds else {
            return;
        };
        let Some(drag) = model.drag else {
            return;
        };
        let position = ev.position;
        let origin = bounds.origin;
        let local_x = window_to_local_x(f64::from(position.x), f64::from(origin.x));
        let dx = local_x - drag.last_local_x;
        model.drag = Some(DragState {
            last_local_x: local_x,
        });
        let Some(before) = model.viewport else {
            return;
        };
        let plot_width = f64::from(bounds.size.width);
        let after = pan_by_pixels(before, dx, self.bars.len(), plot_width);
        model.viewport = Some(after);
        model.log.mouse_move += 1;
        model.log.mouse_move_logged += 1;
        let n = model.log.mouse_move_logged;
        let should_log = n <= 4 || n.is_multiple_of(30);
        let message = if should_log {
            Some(format!(
                "[event] mouse_move #{n} position=({:.2},{:.2}) origin=({:.2},{:.2}) local_x={:.2} dx={:.2} bar_width={:.2} right {:.4}->{:.4}",
                f64::from(position.x),
                f64::from(position.y),
                f64::from(origin.x),
                f64::from(origin.y),
                local_x,
                dx,
                before.bar_width,
                before.right,
                after.right
            ))
        } else {
            None
        };
        drop(model);
        if let Some(line) = message {
            println!("{line}");
        }
        cx.notify();
    }

    fn on_mouse_up(&mut self, ev: &MouseUpEvent, cx: &mut Context<Self>) {
        let mut model = self.model.borrow_mut();
        let had_drag = model.drag.take().is_some();
        model.log.mouse_up += 1;
        if let Some(bounds) = model.bounds {
            let position = ev.position;
            let origin = bounds.origin;
            let local_x = window_to_local_x(f64::from(position.x), f64::from(origin.x));
            let local_y = f64::from(position.y) - f64::from(origin.y);
            let right = model.viewport.map_or(f64::NAN, |vp| vp.right);
            println!(
                "[event] mouse_up button={:?} position=({:.2},{:.2}) origin=({:.2},{:.2}) local=({:.2},{:.2}) drag_was_active={had_drag} right={right:.4}",
                ev.button,
                f64::from(position.x),
                f64::from(position.y),
                f64::from(origin.x),
                f64::from(origin.y),
                local_x,
                local_y
            );
        }
        drop(model);
        cx.notify();
    }

    fn on_scroll(&mut self, ev: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let mut model = self.model.borrow_mut();
        let Some(bounds) = model.bounds else {
            return;
        };
        let Some(before) = model.viewport else {
            return;
        };
        let position = ev.position;
        let origin = bounds.origin;
        let local_x = window_to_local_x(f64::from(position.x), f64::from(origin.x));
        let line_height = window.line_height();
        let (delta_kind, raw_delta) = match ev.delta {
            ScrollDelta::Pixels(delta) => (
                "Pixels",
                format!("({:.2}px,{:.2}px)", f64::from(delta.x), f64::from(delta.y)),
            ),
            ScrollDelta::Lines(delta) => ("Lines", format!("({:.2},{:.2})", delta.x, delta.y)),
        };
        let pixel_delta = ev.delta.pixel_delta(line_height);
        let dy = f64::from(pixel_delta.y);
        let factor = wheel_factor(dy);
        let plot = RectF {
            x: 0.0,
            y: 0.0,
            w: f64::from(bounds.size.width),
            h: f64::from(bounds.size.height),
        };
        let anchor_index_before = x_to_index(&before, local_x, plot);
        let after = zoom_at(before, local_x, factor, plot, self.bars.len());
        let anchor_index_after = x_to_index(&after, local_x, plot);
        let anchor_drift_px = (index_to_x(&after, anchor_index_before, plot) - local_x).abs();
        model.viewport = Some(after);
        model.log.scroll_events += 1;
        model.log.zoom_max_drift_px = model.log.zoom_max_drift_px.max(anchor_drift_px);
        model.log.zoom_drift_samples += 1;
        let n = model.log.scroll_events;
        let max_drift = model.log.zoom_max_drift_px;
        let samples = model.log.zoom_drift_samples;
        let message = if n <= 12 || n.is_multiple_of(20) {
            Some(format!(
                "[event] scroll #{n} position=({:.2},{:.2}) origin=({:.2},{:.2}) local_x={:.2} delta={delta_kind}{raw_delta} line_height={:.2}px dy_logical={dy:.2}px factor={factor:.4} bar_width {:.3}->{:.3} right {:.4}->{:.4} anchor_index {anchor_index_before:.5}->{anchor_index_after:.5} drift_px={anchor_drift_px:.6} max_drift_px={max_drift:.6} samples={samples}",
                f64::from(position.x),
                f64::from(position.y),
                f64::from(origin.x),
                f64::from(origin.y),
                local_x,
                f64::from(line_height),
                before.bar_width,
                after.bar_width,
                before.right,
                after.right
            ))
        } else {
            None
        };
        drop(model);
        if let Some(line) = message {
            println!("{line}");
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for P0View {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bars = Rc::clone(&self.bars);
        let model = Rc::clone(&self.model);
        div()
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _window, cx| {
                    this.on_mouse_down(ev, cx);
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                this.on_mouse_move(ev, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseUpEvent, _window, cx| {
                    this.on_mouse_up(ev, cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseUpEvent, _window, cx| {
                    this.on_mouse_up(ev, cx);
                }),
            )
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, window, cx| {
                this.on_scroll(ev, window, cx);
            }))
            .child(
                canvas(
                    move |bounds, _window, _cx| {
                        let plot = RectF {
                            x: 0.0,
                            y: 0.0,
                            w: f64::from(bounds.size.width),
                            h: f64::from(bounds.size.height),
                        };
                        let mut model = model.borrow_mut();
                        let previous_bounds = model.bounds;
                        let vp = match model.viewport {
                            None => {
                                let vp = Viewport::initial(bars.len(), plot.w);
                                model.viewport = Some(vp);
                                println!(
                                    "[bounds] initial canvas bounds origin=({:.2},{:.2}) size=({:.2},{:.2}) plot=({:.2}x{:.2}) right={:.4} bar_width={:.2}",
                                    f64::from(bounds.origin.x),
                                    f64::from(bounds.origin.y),
                                    f64::from(bounds.size.width),
                                    f64::from(bounds.size.height),
                                    plot.w,
                                    plot.h,
                                    vp.right,
                                    vp.bar_width
                                );
                                vp
                            }
                            Some(vp) => {
                                if let Some(old) = previous_bounds {
                                    if old != bounds {
                                        let old_w = f64::from(old.size.width);
                                        let was_following = is_auto_follow(&vp, bars.len(), old_w);
                                        let next = resize_viewport(vp, old_w, plot.w, bars.len());
                                        model.viewport = Some(next);
                                        model.log.resizes += 1;
                                        println!(
                                            "[bounds] canvas changed old_origin=({:.2},{:.2}) new_origin=({:.2},{:.2}) old_size=({:.2}x{:.2}) new_size=({:.2}x{:.2}) was_auto_follow={was_following} right {:.4}->{:.4} bar_width={:.2} scene_rebuilt=true resize_count={}",
                                            f64::from(old.origin.x),
                                            f64::from(old.origin.y),
                                            f64::from(bounds.origin.x),
                                            f64::from(bounds.origin.y),
                                            f64::from(old.size.width),
                                            f64::from(old.size.height),
                                            f64::from(bounds.size.width),
                                            f64::from(bounds.size.height),
                                            vp.right,
                                            next.right,
                                            next.bar_width,
                                            model.log.resizes
                                        );
                                        next
                                    } else {
                                        vp
                                    }
                                } else {
                                    vp
                                }
                            }
                        };
                        model.bounds = Some(bounds);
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

    fn test_plot(w: f64, h: f64) -> RectF {
        RectF {
            x: 0.0,
            y: 0.0,
            w,
            h,
        }
    }

    #[test]
    fn clamp_bounds_match_spec_and_pin_short_series() {
        let plot = test_plot(1280.0, 720.0);
        let vp = Viewport::initial(100_000, plot.w);
        let clamped = clamp_viewport(vp, 100_000, plot.w);
        assert!((clamped.right - auto_follow_right(100_000, 8.0, 1280.0, 0.08)).abs() < 1e-9);

        let high = clamp_viewport(
            Viewport {
                right: 1e9,
                bar_width: 8.0,
            },
            100_000,
            plot.w,
        );
        assert!((high.right - auto_follow_right(100_000, 8.0, 1280.0, 0.08)).abs() < 1e-9);

        let low = clamp_viewport(
            Viewport {
                right: -1e9,
                bar_width: 8.0,
            },
            100_000,
            plot.w,
        );
        assert!((low.right - 0.70 * 1280.0 / 8.0).abs() < 1e-9);

        let tiny_initial = auto_follow_right(5, 8.0, 1280.0, 0.08);
        let tiny_low = clamp_viewport(
            Viewport {
                right: -100.0,
                bar_width: 8.0,
            },
            5,
            plot.w,
        );
        let tiny_high = clamp_viewport(
            Viewport {
                right: 1000.0,
                bar_width: 8.0,
            },
            5,
            plot.w,
        );
        assert!((tiny_low.right - tiny_initial).abs() < 1e-9);
        assert!((tiny_high.right - tiny_initial).abs() < 1e-9);

        let bw_hi = clamp_viewport(
            Viewport {
                right: 50.0,
                bar_width: 500.0,
            },
            100_000,
            plot.w,
        );
        assert_eq!(bw_hi.bar_width, 40.0);
        let bw_lo = clamp_viewport(
            Viewport {
                right: 50_000.0,
                bar_width: 0.001,
            },
            100_000,
            plot.w,
        );
        assert_eq!(bw_lo.bar_width, 0.2);
        let empty = clamp_viewport(
            Viewport {
                right: 42.0,
                bar_width: 8.0,
            },
            0,
            plot.w,
        );
        assert_eq!(empty.right, 0.0);
        let zero_plot = clamp_viewport(
            Viewport {
                right: 42.0,
                bar_width: 8.0,
            },
            100_000,
            0.0,
        );
        assert_eq!(zero_plot.right, 0.0);
    }

    #[test]
    fn panning_tracks_dx_and_clamps_to_bounds() {
        let plot = test_plot(1280.0, 720.0);
        let start = Viewport {
            right: 50_000.0,
            bar_width: 8.0,
        };
        let after = pan_by_pixels(start, 80.0, 100_000, plot.w);
        assert!((after.right - 49_990.0).abs() < 1e-9);
        let back = pan_by_pixels(after, -80.0, 100_000, plot.w);
        assert!((back.right - 50_000.0).abs() < 1e-9);
        let far_left = pan_by_pixels(start, -1_000_000.0, 100_000, plot.w);
        assert!((far_left.right - auto_follow_right(100_000, 8.0, plot.w, 0.08)).abs() < 1e-9);
        let far_right = pan_by_pixels(start, 1_000_000.0, 100_000, plot.w);
        assert!((far_right.right - 0.70 * plot.w / 8.0).abs() < 1e-9);
    }

    #[test]
    fn zoom_keeps_pointer_anchor_across_0_2_to_40_round_trip() {
        let plot = test_plot(1280.0, 720.0);
        let base = Viewport {
            right: auto_follow_right(100_000, 0.2, plot.w, 0.08),
            bar_width: 0.2,
        };
        let step = (40.0_f64 / 0.2).powf(1.0 / 40.0);
        for anchor_frac in [0.1, 0.25, 0.5, 0.9] {
            let anchor_x = plot.w * anchor_frac;
            let mut vp = base;
            let mut max_drift_px: f64 = 0.0;
            let mut factors = Vec::new();
            factors.extend(std::iter::repeat_n(step, 40));
            factors.extend(std::iter::repeat_n(1.0 / step, 40));
            for factor in factors {
                let anchor_index = x_to_index(&vp, anchor_x, plot);
                let next = zoom_at(vp, anchor_x, factor, plot, 100_000);
                let drift_px = (index_to_x(&next, anchor_index, plot) - anchor_x).abs();
                max_drift_px = max_drift_px.max(drift_px);
                let n_vis = plot.w / next.bar_width;
                let max_r = auto_follow_right(100_000, next.bar_width, plot.w, 0.08);
                let min_r = (0.70 * n_vis).min(max_r);
                assert!(next.bar_width >= 0.2 - 1e-12 && next.bar_width <= 40.0 + 1e-12);
                assert!(next.right >= min_r - 1e-7 && next.right <= max_r + 1e-7);
                vp = next;
            }
            assert!(
                max_drift_px < 1e-6,
                "anchor {anchor_frac}: max drift {max_drift_px}px"
            );
            assert!((vp.bar_width - 0.2).abs() < 1e-9);
            assert!((vp.right - base.right).abs() < 1e-6);
        }
        let invalid = zoom_at(base, 640.0, f64::NAN, plot, 100_000);
        assert_eq!(invalid, clamp_viewport(base, 100_000, plot.w));
        let mut clamped = base;
        let mut saw_clamp = false;
        for _ in 0..40 {
            let before = clamped.right;
            clamped = zoom_at(clamped, plot.w * 0.99, 1.2, plot, 100_000);
            if (clamped.right - before).abs() < 1e-9 {
                saw_clamp = true;
            }
        }
        assert!(saw_clamp, "zooming at the far-right padding must hit clamp");
        assert_eq!(clamped.bar_width, 40.0);
    }

    #[test]
    fn resize_recomputes_follow_else_preserves_and_clamps() {
        let w0 = 1280.0;
        let w1 = 900.0;
        let follow = Viewport::initial(100_000, w0);
        assert!(is_auto_follow(&follow, 100_000, w0));
        let resized = resize_viewport(follow, w0, w1, 100_000);
        assert!((resized.right - auto_follow_right(100_000, 8.0, w1, 0.08)).abs() < 1e-9);
        assert_eq!(resized.bar_width, follow.bar_width);

        let panned = Viewport {
            right: 40_000.0,
            bar_width: 8.0,
        };
        assert!(!is_auto_follow(&panned, 100_000, w0));
        let kept = resize_viewport(panned, w0, w1, 100_000);
        assert_eq!(kept.right, 40_000.0);

        let clamped = resize_viewport(
            Viewport {
                right: 100.0,
                bar_width: 8.0,
            },
            w0,
            100_000.0,
            100_000,
        );
        assert!((clamped.right - 0.70 * 100_000.0 / 8.0).abs() < 1e-9);

        let short_follow = Viewport::initial(10, w0);
        let short_resized = resize_viewport(short_follow, w0, w1, 10);
        assert!((short_resized.right - auto_follow_right(10, 8.0, w1, 0.08)).abs() < 1e-9);

        let invalid = resize_viewport(panned, w0, 0.0, 100_000);
        assert_eq!(invalid, panned);
    }

    #[test]
    fn wheel_factor_and_local_coordinates() {
        assert!(wheel_factor(-100.0) > 1.0);
        assert!(wheel_factor(100.0) < 1.0);
        assert!((wheel_factor(0.0) - 1.0).abs() < 1e-12);
        assert!((wheel_factor(-100.0) - 0.2_f64.exp()).abs() < 1e-12);
        assert!((window_to_local_x(300.0, 95.0) - 205.0).abs() < 1e-12);
    }
}
