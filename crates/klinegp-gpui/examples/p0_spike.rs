//! KLineGP P0 GPUI spike: a temporary probe for 100,000 synthetic candles.
//!
//! This example is intentionally self-contained: it does not call the P1 `klinegp-core` API,
//! does not enter the `klinegp-gpui` public surface, and is not production code.
//!
//! Flags (env var or CLI): `KLineGP_P0_AUTODRIVE=1` / `--autodrive` runs a deterministic
//! frame-driven drag -> zoom -> resize stress sequence and exits; `KLineGP_P0_PROBES=1` /
//! `--probes` overlays the text / mask / dashed-path capability probes. In manual mode the
//! example stays open and reacts to mouse drag and wheel/trackpad scroll.
use std::{
    cell::RefCell,
    collections::VecDeque,
    io::Write,
    ops::Range,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, Bounds, ContentMask, Context, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Path, PathBuilder, Pixels, Render, ScrollDelta, ScrollEvent, ShapedLine, SharedString,
    TextAlign, TextRun, Window, WindowBounds, WindowOptions, canvas, div, fill, font, point,
    prelude::*, px, rgb, size,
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
const WARMUP_FRAMES: u64 = 60;
const PROBE_WINDOW: usize = 300;
const PROBE_PRINT_EVERY: u64 = 60;
const DRAG_PHASE_SECS: f64 = 6.0;
const ZOOM_PHASE_SECS: f64 = 4.0;
const DRAG_PX_PER_FRAME: f64 = 5.0;
const ZOOM_ANCHOR_FRAC: f64 = 0.92;
const PROBE_TEXT: &str = "KLineGP 开盘 123.45";
const PROBE_TEXT_SIZE: f32 = 16.0;

// P0-local palette (not the final theme system).
const COLOR_BG: u32 = 0x000D_1117;
const COLOR_GRID: u32 = 0x0021_262D;
const COLOR_UP: u32 = 0x00F8_5149;
const COLOR_DOWN: u32 = 0x003F_B950;
const COLOR_PROBE_PANEL: u32 = 0x0016_1B22;
const COLOR_PROBE_DIM: u32 = 0x0030_3945;
const COLOR_PROBE_AQUA: u32 = 0x0056_D4DD;
const COLOR_PROBE_BLUE: u32 = 0x0058_A6FF;
const COLOR_PROBE_ORANGE: u32 = 0x00FF_A657;
const COLOR_PROBE_DASH: u32 = 0x00F2_CC60;
const COLOR_PROBE_TEXT: u32 = 0x00E6_EDF3;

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

    fn bottom(&self) -> f64 {
        self.y + self.h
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

/// Normalizes GPUI's raw logical scroll delta to the spec's `dy` (px).
///
/// Measured with a real macOS 27.2.1 / GPUI 0.3.0 window on 2026-12-18:
/// a wheel-up delivered as `ScrollDelta::Lines((0, +3))` at line_height 26
/// becomes raw dy = +78 px, while GPUI scrollable containers treat positive
/// delta as revealing content above. The spec instead uses positive dy for
/// wheel down, so invert once at the event boundary. This makes wheel up
/// zoom in (`factor > 1`) and wheel down zoom out (`factor < 1`).
fn spec_scroll_dy(raw_dy: f64) -> f64 {
    -raw_dy
}

/// Converts the spec's logical scroll delta in px to a zoom factor; wheel up has negative dy.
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
/// One painted, post-warm-up frame's timings. `_us` values are microseconds; `_ms` values are milliseconds.
#[derive(Clone, Copy, Debug)]
struct FrameSample {
    frame_work_us: f64,
    scene_build_us: f64,
    paint_encode_us: f64,
    frame_interval_ms: f64,
}

/// Nearest-rank percentile: rank = ceil(percentile / 100 * n), clamped to 1..=n.
fn nearest_rank(values: &[f64], percentile: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    let rank = ((percentile.clamp(0.0, 100.0) / 100.0) * n as f64).ceil() as usize;
    Some(sorted[rank.clamp(1, n) - 1])
}

#[derive(Clone, Copy, Debug)]
struct MetricSummary {
    n: usize,
    p50: f64,
    p95: f64,
    p99: f64,
    min: f64,
    max: f64,
}

impl MetricSummary {
    fn from_values(values: &[f64]) -> Option<Self> {
        if values.is_empty() {
            return None;
        }
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        let n = sorted.len();
        let at = |percentile: f64| -> f64 { nearest_rank(&sorted, percentile).unwrap_or(f64::NAN) };
        Some(Self {
            n,
            p50: at(50.0),
            p95: at(95.0),
            p99: at(99.0),
            min: sorted[0],
            max: sorted[n - 1],
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct StatsSet {
    frame_work: MetricSummary,
    scene_build: MetricSummary,
    paint_encode: MetricSummary,
    frame_interval: MetricSummary,
}

impl StatsSet {
    fn from_samples(samples: &[FrameSample]) -> Option<Self> {
        if samples.is_empty() {
            return None;
        }
        let frame_work: Vec<f64> = samples.iter().map(|s| s.frame_work_us).collect();
        let scene_build: Vec<f64> = samples.iter().map(|s| s.scene_build_us).collect();
        let paint_encode: Vec<f64> = samples.iter().map(|s| s.paint_encode_us).collect();
        let frame_interval: Vec<f64> = samples.iter().map(|s| s.frame_interval_ms).collect();
        Some(Self {
            frame_work: MetricSummary::from_values(&frame_work)?,
            scene_build: MetricSummary::from_values(&scene_build)?,
            paint_encode: MetricSummary::from_values(&paint_encode)?,
            frame_interval: MetricSummary::from_values(&frame_interval)?,
        })
    }

    fn format_line(&self, label: &str) -> String {
        format!(
            "[probe] {label} n={} | frame_work_us p50={:.1} p95={:.1} p99={:.1} min={:.1} max={:.1} | scene_build_us p50={:.1} p95={:.1} p99={:.1} min={:.1} max={:.1} | paint_encode_us p50={:.1} p95={:.1} p99={:.1} min={:.1} max={:.1} | frame_interval_ms p50={:.3} p95={:.3} p99={:.3} min={:.3} max={:.3}",
            self.frame_work.n,
            self.frame_work.p50,
            self.frame_work.p95,
            self.frame_work.p99,
            self.frame_work.min,
            self.frame_work.max,
            self.scene_build.p50,
            self.scene_build.p95,
            self.scene_build.p99,
            self.scene_build.min,
            self.scene_build.max,
            self.paint_encode.p50,
            self.paint_encode.p95,
            self.paint_encode.p99,
            self.paint_encode.min,
            self.paint_encode.max,
            self.frame_interval.p50,
            self.frame_interval.p95,
            self.frame_interval.p99,
            self.frame_interval.min,
            self.frame_interval.max,
        )
    }
}

#[derive(Clone, Debug)]
struct RollingReport {
    n: usize,
    total_measured: u64,
    phase: &'static str,
    stats: StatsSet,
}

#[derive(Clone, Debug)]
struct FrameOutcome {
    total_painted: u64,
    measured_frames: u64,
    rolling: Option<RollingReport>,
}

/// Sliding-window frame timing probe (first 60 painted frames are warm-up; window is 300 samples).
struct FrameProbe {
    total_painted: u64,
    measured_frames: u64,
    last_paint_end: Option<Instant>,
    window: VecDeque<FrameSample>,
    since_print: u64,
    current_phase: &'static str,
    phase_samples: Vec<(&'static str, Vec<FrameSample>)>,
}

impl FrameProbe {
    fn new() -> Self {
        Self {
            total_painted: 0,
            measured_frames: 0,
            last_paint_end: None,
            window: VecDeque::with_capacity(PROBE_WINDOW),
            since_print: 0,
            current_phase: "manual",
            phase_samples: Vec::new(),
        }
    }

    fn set_phase(&mut self, phase: &'static str) {
        self.current_phase = phase;
    }

    /// Records one painted frame. `render_start`, `paint_start`, `paint_end` are monotonic instants.
    fn finish_frame(
        &mut self,
        render_start: Instant,
        scene_build: Duration,
        paint_start: Instant,
        paint_end: Instant,
    ) -> FrameOutcome {
        let frame_index = self.total_painted;
        let frame_interval_ms = self.last_paint_end.map_or(0.0, |last| {
            paint_end.saturating_duration_since(last).as_secs_f64() * 1e3
        });
        self.last_paint_end = Some(paint_end);
        self.total_painted += 1;
        let mut outcome = FrameOutcome {
            total_painted: self.total_painted,
            measured_frames: self.measured_frames,
            rolling: None,
        };
        if frame_index < WARMUP_FRAMES {
            return outcome;
        }
        let sample = FrameSample {
            frame_work_us: paint_end
                .saturating_duration_since(render_start)
                .as_micros() as f64,
            scene_build_us: scene_build.as_micros() as f64,
            paint_encode_us: paint_end.saturating_duration_since(paint_start).as_micros() as f64,
            frame_interval_ms,
        };
        self.measured_frames += 1;
        outcome.measured_frames = self.measured_frames;
        if self.window.len() >= PROBE_WINDOW {
            self.window.pop_front();
        }
        self.window.push_back(sample);
        if let Some((_, samples)) = self
            .phase_samples
            .iter_mut()
            .find(|(phase, _)| *phase == self.current_phase)
        {
            samples.push(sample);
        } else {
            self.phase_samples.push((self.current_phase, vec![sample]));
        }
        self.since_print += 1;
        if self.since_print >= PROBE_PRINT_EVERY {
            self.since_print = 0;
            let window_slice: Vec<FrameSample> = self.window.iter().copied().collect();
            if let Some(stats) = StatsSet::from_samples(&window_slice) {
                outcome.rolling = Some(RollingReport {
                    n: window_slice.len(),
                    total_measured: self.measured_frames,
                    phase: self.current_phase,
                    stats,
                });
            }
        }
        outcome
    }

    fn stats_for(&self, phases: &[&str]) -> Option<StatsSet> {
        let mut samples = Vec::new();
        for (phase, phase_samples) in &self.phase_samples {
            if phases.contains(phase) {
                samples.extend_from_slice(phase_samples);
            }
        }
        StatsSet::from_samples(&samples)
    }
}

/// Autodrive zoom schedule (seconds into the zoom stage): 8 -> 0.2, 0.2 -> 40, 40 -> 0.2 px/bar.
fn zoom_target_bar_width(elapsed_s: f64) -> f64 {
    if elapsed_s < 0.0 {
        return INITIAL_BAR_WIDTH;
    }
    if elapsed_s <= 1.0 {
        if elapsed_s >= 0.95 {
            return MIN_BAR_WIDTH;
        }
        8.0 * (MIN_BAR_WIDTH / 8.0_f64).powf(elapsed_s.clamp(0.0, 1.0))
    } else if elapsed_s <= 2.5 {
        if elapsed_s >= 2.45 {
            return MAX_BAR_WIDTH;
        }
        let p = ((elapsed_s - 1.0) / 1.5).clamp(0.0, 1.0);
        MIN_BAR_WIDTH * (MAX_BAR_WIDTH / MIN_BAR_WIDTH).powf(p)
    } else {
        if elapsed_s >= 3.95 {
            return MIN_BAR_WIDTH;
        }
        let p = ((elapsed_s - 2.5) / 1.5).clamp(0.0, 1.0);
        MAX_BAR_WIDTH * (MIN_BAR_WIDTH / MAX_BAR_WIDTH).powf(p)
    }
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
    bar_width: f64,
    right: f64,
    build_time: Duration,
    probe: Option<ProbePaintData>,
}

/// Builds the P0 scene: background/grid geometry plus visible wicks and (in Full mode) candle bodies.
fn build_scene(bars: &[Bar], vp: &Viewport, plot: RectF) -> P0Scene {
    let mut scene = P0Scene {
        plot,
        grid: Vec::new(),
        wicks_up: Vec::new(),
        wicks_down: Vec::new(),
        bodies: Vec::new(),
        bar_width: vp.bar_width,
        right: vp.right,
        build_time: Duration::ZERO,
        probe: None,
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

const PROBE_PANEL_RECT: RectF = RectF {
    x: 24.0,
    y: 24.0,
    w: 560.0,
    h: 360.0,
};
const PROBE_SPILL_SINGLE: RectF = RectF {
    x: 28.0,
    y: 64.0,
    w: 230.0,
    h: 116.0,
};
const PROBE_MASK_SINGLE: RectF = RectF {
    x: 40.0,
    y: 80.0,
    w: 180.0,
    h: 70.0,
};
const PROBE_SPILL_NESTED: RectF = RectF {
    x: 260.0,
    y: 60.0,
    w: 300.0,
    h: 200.0,
};
const PROBE_MASK_OUTER: RectF = RectF {
    x: 280.0,
    y: 80.0,
    w: 240.0,
    h: 110.0,
};
const PROBE_MASK_INNER: RectF = RectF {
    x: 360.0,
    y: 115.0,
    w: 180.0,
    h: 120.0,
};
const PROBE_DASH: Segment = Segment {
    x1: 40.0,
    y1: 270.0,
    x2: 540.0,
    y2: 270.0,
};
const PROBE_TEXT_POS: (f64, f64) = (40.0, 310.0);

/// Prepaint output for the optional capability-probe overlay: shaped text + prebuilt dashed path.
struct ProbePaintData {
    line: ShapedLine,
    text_origin_x: f64,
    text_origin_y: f64,
    line_height: Pixels,
    dash_path: Option<Path>,
    shape_us: f64,
    dash_build_us: f64,
}

fn rect_intersection(a: RectF, b: RectF) -> Option<RectF> {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = a.right().min(b.right());
    let bottom = a.bottom().min(b.bottom());
    if right > x && bottom > y {
        Some(RectF {
            x,
            y,
            w: right - x,
            h: bottom - y,
        })
    } else {
        None
    }
}

/// Shapes the ASCII+CJK probe label and builds the dashed probe path in prepaint.
fn build_probe_prepaint(window: &mut Window, bounds: Bounds<Pixels>) -> ProbePaintData {
    let text = SharedString::from(PROBE_TEXT);
    let run = TextRun {
        len: text.len(),
        font: font(".SystemUIFont"),
        color: rgb(COLOR_PROBE_TEXT).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shape_started = Instant::now();
    let line = window.text_system().shape_line(
        text,
        px(PROBE_TEXT_SIZE),
        std::slice::from_ref(&run),
        None,
    );
    let shape_us = shape_started.elapsed().as_secs_f64() * 1e6;
    let minimum_line_height = line.ascent + line.descent + px(4.0);
    let window_line_height = window.line_height();
    let line_height = if window_line_height < minimum_line_height {
        minimum_line_height
    } else {
        window_line_height
    };

    let dash_started = Instant::now();
    let mut builder = PathBuilder::stroke(px(1.5));
    builder = builder.dash_array(&[px(6.0), px(4.0)]);
    builder.move_to(point(
        bounds.origin.x + px(PROBE_DASH.x1 as f32),
        bounds.origin.y + px(PROBE_DASH.y1 as f32),
    ));
    builder.line_to(point(
        bounds.origin.x + px(PROBE_DASH.x2 as f32),
        bounds.origin.y + px(PROBE_DASH.y2 as f32),
    ));
    let dash_path = builder.build().ok();
    let dash_build_us = dash_started.elapsed().as_secs_f64() * 1e6;

    ProbePaintData {
        line,
        text_origin_x: f64::from(bounds.origin.x) + PROBE_TEXT_POS.0,
        text_origin_y: f64::from(bounds.origin.y) + PROBE_TEXT_POS.1,
        line_height,
        dash_path,
        shape_us,
        dash_build_us,
    }
}

fn print_probe_prepaint_log(probe: &ProbePaintData) {
    let expected = rect_intersection(PROBE_MASK_OUTER, PROBE_MASK_INNER);
    println!(
        "[probe] rect_mask single_mask={PROBE_MASK_SINGLE:?} single_spill={PROBE_SPILL_SINGLE:?} nested_outer={PROBE_MASK_OUTER:?} nested_inner={PROBE_MASK_INNER:?} nested_expected_intersection={expected:?}"
    );
    println!(
        "[probe] text text={:?} utf8_bytes={} chars={} font_family=.SystemUIFont font_size_px={} width_px={:.3} ascent_px={:.3} descent_px={:.3} line_height_px={:.3} shape_us={:.1} origin_is_line_box_top_left=true",
        PROBE_TEXT,
        PROBE_TEXT.len(),
        PROBE_TEXT.chars().count(),
        PROBE_TEXT_SIZE,
        f64::from(probe.line.width()),
        f64::from(probe.line.ascent),
        f64::from(probe.line.descent),
        f64::from(probe.line_height),
        probe.shape_us,
    );
    println!(
        "[probe] path grid_and_wicks=PathBuilder::stroke(1.0px) dashed=PathBuilder::stroke(1.5px).dash_array([6px,4px]) dash_build_ok={} dash_build_us={:.1} quad_api=window.paint_quad(fill(Bounds,color)) path_api=window.paint_path(PathBuilder::build()?,color)",
        probe.dash_path.is_some(),
        probe.dash_build_us,
    );
}

/// Draws the probe overlay: single/nested content masks, dashed PathBuilder stroke, and shaped text.
fn paint_probe_overlay(
    window: &mut Window,
    cx: &mut App,
    bounds: Bounds<Pixels>,
    probe: &mut ProbePaintData,
) {
    let origin = bounds.origin;
    window.paint_quad(fill(
        window_bounds(origin, PROBE_PANEL_RECT),
        rgb(COLOR_PROBE_PANEL).alpha(0.96),
    ));
    // Single content mask: dim full spill quad, then the same spill quad clipped to the mask.
    window.paint_quad(fill(
        window_bounds(origin, PROBE_SPILL_SINGLE),
        rgb(COLOR_PROBE_DIM),
    ));
    window.with_content_mask(
        Some(ContentMask {
            bounds: window_bounds(origin, PROBE_MASK_SINGLE),
        }),
        |window| {
            window.paint_quad(fill(
                window_bounds(origin, PROBE_SPILL_SINGLE),
                rgb(COLOR_PROBE_AQUA),
            ));
        },
    );
    // Nested content masks: blue = outer mask only, orange = outer ∩ inner.
    window.paint_quad(fill(
        window_bounds(origin, PROBE_SPILL_NESTED),
        rgb(COLOR_PROBE_DIM),
    ));
    window.with_content_mask(
        Some(ContentMask {
            bounds: window_bounds(origin, PROBE_MASK_OUTER),
        }),
        |window| {
            window.paint_quad(fill(
                window_bounds(origin, PROBE_SPILL_NESTED),
                rgb(COLOR_PROBE_BLUE),
            ));
            window.with_content_mask(
                Some(ContentMask {
                    bounds: window_bounds(origin, PROBE_MASK_INNER),
                }),
                |window| {
                    window.paint_quad(fill(
                        window_bounds(origin, PROBE_SPILL_NESTED),
                        rgb(COLOR_PROBE_ORANGE),
                    ));
                },
            );
        },
    );
    if let Some(path) = probe.dash_path.take() {
        window.paint_path(path, rgb(COLOR_PROBE_DASH));
    }
    // Text probe: the box and rulers mark the exact origin passed to ShapedLine::paint.
    let text_origin = point(
        px(probe.text_origin_x as f32),
        px(probe.text_origin_y as f32),
    );
    let box_bounds = Bounds {
        origin: point(text_origin.x + px(6.0), text_origin.y + px(2.0)),
        size: size(probe.line.width() + px(12.0), probe.line_height + px(4.0)),
    };
    window.paint_quad(fill(box_bounds, rgb(COLOR_PROBE_BLUE).alpha(0.25)));
    window.paint_quad(fill(
        Bounds {
            origin: text_origin,
            size: size(probe.line.width() + px(12.0), px(1.0)),
        },
        rgb(COLOR_PROBE_DASH),
    ));
    window.paint_quad(fill(
        Bounds {
            origin: text_origin,
            size: size(px(1.0), probe.line_height + px(4.0)),
        },
        rgb(COLOR_PROBE_DASH),
    ));
    if let Err(error) = probe.line.paint(
        text_origin,
        probe.line_height,
        TextAlign::Left,
        None,
        window,
        cx,
    ) {
        println!("[probe] text paint failed: {error:#}");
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

#[derive(Clone, Copy, Debug, Default)]
struct RunConfig {
    autodrive: bool,
    probes: bool,
}

impl RunConfig {
    fn from_env_and_args() -> Self {
        let autodrive =
            env_flag("KLineGP_P0_AUTODRIVE") || std::env::args().any(|arg| arg == "--autodrive");
        let probes = env_flag("KLineGP_P0_PROBES") || std::env::args().any(|arg| arg == "--probes");
        Self { autodrive, probes }
    }
}

fn env_flag(name: &str) -> bool {
    matches!(
        std::env::var(name).ok().as_deref(),
        Some("1") | Some("true") | Some("TRUE")
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AutoStage {
    Drag,
    Zoom,
    Resize,
}

struct Autodrive {
    stage: AutoStage,
    stage_start: Option<Instant>,
    step: usize,
    step_time: Instant,
    zoom_anchor_frac: f64,
    zoom_anchor_index_start: f64,
    zoom_anchor_index_last: f64,
    zoom_anchor_samples: u64,
    zoom_max_drift_px: f64,
    zoom_min_bw: f64,
    zoom_max_bw: f64,
    pan_total_px: f64,
}

impl Autodrive {
    fn new() -> Self {
        Self {
            stage: AutoStage::Drag,
            stage_start: None,
            step: 0,
            step_time: Instant::now(),
            zoom_anchor_frac: ZOOM_ANCHOR_FRAC,
            zoom_anchor_index_start: 0.0,
            zoom_anchor_index_last: 0.0,
            zoom_anchor_samples: 0,
            zoom_max_drift_px: 0.0,
            zoom_min_bw: f64::INFINITY,
            zoom_max_bw: 0.0,
            pan_total_px: 0.0,
        }
    }

    fn phase_label(&self, vp: Option<Viewport>) -> &'static str {
        match self.stage {
            AutoStage::Drag => "drag",
            AutoStage::Zoom => match vp {
                Some(vp) if vp.bar_width < FULL_CANDLE_MIN_BAR_WIDTH => "zoom_line",
                _ => "zoom_full",
            },
            AutoStage::Resize => "resize",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct SceneCounts {
    bodies: usize,
    wick_segments: usize,
    grid_segments: usize,
    bar_width: f64,
    right: f64,
}

#[derive(Clone, Copy, Debug)]
struct PaintContext {
    render_start: Instant,
    scene_build: Duration,
    paint_start: Instant,
    paint_end: Instant,
    counts: SceneCounts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AutoEffect {
    Continue,
    Resize(u32, u32),
    Finish,
}

struct P0Model {
    viewport: Option<Viewport>,
    bounds: Option<Bounds<Pixels>>,
    drag: Option<DragState>,
    log: EventLog,
    render_started: Option<Instant>,
    probe: FrameProbe,
    autodrive: Option<Autodrive>,
    probes_enabled: bool,
    probe_logged: bool,
    finished: bool,
}

impl P0Model {
    fn new(config: RunConfig) -> Self {
        Self {
            viewport: None,
            bounds: None,
            drag: None,
            log: EventLog::default(),
            render_started: None,
            probe: FrameProbe::new(),
            autodrive: config.autodrive.then(Autodrive::new),
            probes_enabled: config.probes,
            probe_logged: false,
            finished: false,
        }
    }

    fn on_paint_end(
        &mut self,
        window: &mut Window,
        cx: &mut App,
        bars_len: usize,
        paint: PaintContext,
    ) {
        let PaintContext {
            render_start,
            scene_build,
            paint_start,
            paint_end,
            counts,
        } = paint;
        if self.finished {
            return;
        }
        let phase = match self.autodrive.as_ref() {
            Some(auto) => auto.phase_label(self.viewport),
            None => "manual",
        };
        self.probe.set_phase(phase);
        let outcome = self
            .probe
            .finish_frame(render_start, scene_build, paint_start, paint_end);
        if outcome.total_painted == WARMUP_FRAMES {
            println!(
                "[probe] warmup_complete warmup_frames={WARMUP_FRAMES} (excluded from statistics) measured_frames={}",
                outcome.measured_frames
            );
        }
        if let Some(report) = &outcome.rolling {
            println!(
                "{}",
                report.stats.format_line(&format!(
                    "rolling window_n={} total_measured={} phase={}",
                    report.n, report.total_measured, report.phase
                ))
            );
            println!(
                "[probe] scene bodies={} wick_segments={} grid_segments={} bar_width={:.3}px right={:.3} (main P0 scene has no text/axes)",
                counts.bodies,
                counts.wick_segments,
                counts.grid_segments,
                counts.bar_width,
                counts.right
            );
        }
        let effect = self.advance_autodrive(bars_len, paint_end, &outcome);
        match effect {
            AutoEffect::Continue => {}
            AutoEffect::Resize(width, height) => {
                println!("[autodrive] window.resize({width}, {height}) executed");
                window.resize(size(px(width as f32), px(height as f32)));
            }
            AutoEffect::Finish => {
                self.finished = true;
                let _ = std::io::stdout().flush();
                cx.quit();
            }
        }
    }

    fn advance_autodrive(
        &mut self,
        bars_len: usize,
        now: Instant,
        outcome: &FrameOutcome,
    ) -> AutoEffect {
        let Some(mut auto) = self.autodrive.take() else {
            return AutoEffect::Continue;
        };
        if outcome.measured_frames == 0 {
            self.autodrive = Some(auto);
            return AutoEffect::Continue;
        }
        let bounds = self.bounds;
        let plot_w = bounds.map_or(0.0, |b| f64::from(b.size.width));
        let plot_h = bounds.map_or(0.0, |b| f64::from(b.size.height));
        let rect = RectF {
            x: 0.0,
            y: 0.0,
            w: plot_w,
            h: plot_h,
        };
        let effect = match auto.stage {
            AutoStage::Drag => {
                let start = *auto.stage_start.get_or_insert(now);
                let elapsed = now.saturating_duration_since(start).as_secs_f64();
                if elapsed >= DRAG_PHASE_SECS {
                    auto.stage = AutoStage::Zoom;
                    auto.stage_start = Some(now);
                    if let Some(vp) = self.viewport {
                        let anchor_x = plot_w * auto.zoom_anchor_frac;
                        auto.zoom_anchor_index_start = x_to_index(&vp, anchor_x, rect);
                        auto.zoom_anchor_index_last = auto.zoom_anchor_index_start;
                        auto.zoom_min_bw = vp.bar_width;
                        auto.zoom_max_bw = vp.bar_width;
                        auto.zoom_anchor_samples = 0;
                        auto.zoom_max_drift_px = 0.0;
                        let drag_n = self
                            .probe
                            .stats_for(&["drag"])
                            .map_or(0, |s| s.frame_work.n);
                        println!(
                            "[autodrive] drag_done elapsed_s={elapsed:.3} frames={drag_n} pan_total_px={:.1} right={:.4} bw={:.3} anchor_x={anchor_x:.2} anchor_index={:.5} -> zoom",
                            auto.pan_total_px, vp.right, vp.bar_width, auto.zoom_anchor_index_start
                        );
                    }
                } else if let Some(vp) = self.viewport {
                    let before = vp.right;
                    let after = pan_by_pixels(vp, DRAG_PX_PER_FRAME, bars_len, plot_w);
                    self.viewport = Some(after);
                    auto.pan_total_px += DRAG_PX_PER_FRAME;
                    if outcome.measured_frames == 1 || outcome.measured_frames.is_multiple_of(60) {
                        println!(
                            "[autodrive] drag frame={} t_s={elapsed:.3} dx_px={DRAG_PX_PER_FRAME} bw={:.2} right {before:.4}->{:.4}",
                            outcome.measured_frames, after.bar_width, after.right
                        );
                    }
                }
                AutoEffect::Continue
            }
            AutoStage::Zoom => {
                let start = auto.stage_start.unwrap_or(now);
                let elapsed = now.saturating_duration_since(start).as_secs_f64();
                let anchor_x = plot_w * auto.zoom_anchor_frac;
                let target_bw = zoom_target_bar_width(elapsed);
                if let Some(mut vp) = self.viewport {
                    let factor = target_bw / vp.bar_width;
                    vp = zoom_at(vp, anchor_x, factor, rect, bars_len);
                    self.viewport = Some(vp);
                    let drift_px =
                        (index_to_x(&vp, auto.zoom_anchor_index_start, rect) - anchor_x).abs();
                    auto.zoom_max_drift_px = auto.zoom_max_drift_px.max(drift_px);
                    auto.zoom_min_bw = auto.zoom_min_bw.min(vp.bar_width);
                    auto.zoom_max_bw = auto.zoom_max_bw.max(vp.bar_width);
                    auto.zoom_anchor_samples += 1;
                    auto.zoom_anchor_index_last = x_to_index(&vp, anchor_x, rect);
                    if auto.zoom_anchor_samples == 1 || auto.zoom_anchor_samples.is_multiple_of(60)
                    {
                        println!(
                            "[autodrive] zoom sample={} t_s={elapsed:.3} target_bw={target_bw:.3} bw={:.3} right={:.4} anchor_index={:.5} drift_px={drift_px:.6}",
                            auto.zoom_anchor_samples,
                            vp.bar_width,
                            vp.right,
                            auto.zoom_anchor_index_last
                        );
                    }
                }
                if elapsed >= ZOOM_PHASE_SECS {
                    println!(
                        "[autodrive] zoom_done elapsed_s={elapsed:.3} samples={} observed_bw=[{:.4},{:.4}] anchor_index_start={:.5} anchor_index_end={:.5} max_drift_px={:.6} -> resize",
                        auto.zoom_anchor_samples,
                        auto.zoom_min_bw,
                        auto.zoom_max_bw,
                        auto.zoom_anchor_index_start,
                        auto.zoom_anchor_index_last,
                        auto.zoom_max_drift_px
                    );
                    auto.stage = AutoStage::Resize;
                    auto.stage_start = Some(now);
                    auto.step = 0;
                    auto.step_time = now;
                }
                AutoEffect::Continue
            }
            AutoStage::Resize => {
                let mut result = AutoEffect::Continue;
                let elapsed_in_step = now.saturating_duration_since(auto.step_time).as_secs_f64();
                if auto.step == 0 {
                    let next = Viewport::initial(bars_len, plot_w);
                    self.viewport = Some(next);
                    auto.step = 1;
                    auto.step_time = now;
                    println!(
                        "[autodrive] resize step0 reset_auto_follow plot_w={plot_w:.2} right={:.4} bw={:.2}",
                        next.right, next.bar_width
                    );
                } else if auto.step == 1 && elapsed_in_step >= 0.25 {
                    println!(
                        "[autodrive] resize step1 calling window.resize(960,600) current_bounds={:?} right={:.4}",
                        bounds.map(|b| (f64::from(b.size.width), f64::from(b.size.height))),
                        self.viewport.map_or(f64::NAN, |v| v.right)
                    );
                    auto.step = 2;
                    auto.step_time = now;
                    result = AutoEffect::Resize(960, 600);
                } else if auto.step == 2 {
                    let timeout = elapsed_in_step > 1.5;
                    if plot_w < 1100.0 || timeout {
                        if let Some(vp) = self.viewport {
                            let before = vp.right;
                            let after = pan_by_pixels(vp, 240.0, bars_len, plot_w);
                            self.viewport = Some(after);
                            println!(
                                "[autodrive] resize step2 pan_dx=240px new_plot_w={plot_w:.2} new_bounds_seen={} right {before:.4}->{:.4} bw={:.2} auto_follow_after={} timeout={timeout}",
                                plot_w < 1100.0,
                                after.right,
                                after.bar_width,
                                is_auto_follow(&after, bars_len, plot_w)
                            );
                        }
                        auto.step = 3;
                        auto.step_time = now;
                    }
                } else if auto.step == 3 && elapsed_in_step >= 0.30 {
                    println!(
                        "[autodrive] resize step3 calling window.resize(1100,680) current_bounds={:?} right={:.4}",
                        bounds.map(|b| (f64::from(b.size.width), f64::from(b.size.height))),
                        self.viewport.map_or(f64::NAN, |v| v.right)
                    );
                    auto.step = 4;
                    auto.step_time = now;
                    result = AutoEffect::Resize(1100, 680);
                } else if auto.step == 4 {
                    let timeout = elapsed_in_step > 1.5;
                    if plot_w > 1000.0 || timeout {
                        println!(
                            "[autodrive] resize step4 calling window.resize(1280,720) current_bounds={:?} right={:.4} bw={:.2} timeout={timeout}",
                            bounds.map(|b| (f64::from(b.size.width), f64::from(b.size.height))),
                            self.viewport.map_or(f64::NAN, |v| v.right),
                            self.viewport.map_or(f64::NAN, |v| v.bar_width)
                        );
                        auto.step = 5;
                        auto.step_time = now;
                        result = AutoEffect::Resize(1280, 720);
                    }
                } else if auto.step == 5
                    && ((plot_w > 1200.0 && elapsed_in_step >= 0.20) || elapsed_in_step >= 1.5)
                {
                    println!(
                        "[autodrive] resize done final_bounds={:?} right={:.4} bw={:.2} resize_logs={}",
                        bounds.map(|b| (f64::from(b.size.width), f64::from(b.size.height))),
                        self.viewport.map_or(f64::NAN, |v| v.right),
                        self.viewport.map_or(f64::NAN, |v| v.bar_width),
                        self.log.resizes
                    );
                    self.print_autodrive_summary(&auto, outcome);
                    result = AutoEffect::Finish;
                }
                result
            }
        };
        if effect != AutoEffect::Finish {
            self.autodrive = Some(auto);
        }
        effect
    }

    fn print_autodrive_summary(&self, auto: &Autodrive, outcome: &FrameOutcome) {
        println!(
            "[autodrive] DONE total_painted={} measured_frames={} bounds_change_logs={}",
            outcome.total_painted, outcome.measured_frames, self.log.resizes
        );
        let mut printed = 0usize;
        for label in ["drag", "zoom_line", "zoom_full", "resize"] {
            if let Some(stats) = self.probe.stats_for(&[label]) {
                println!("{}", stats.format_line(&format!("autodrive_phase={label}")));
                printed += 1;
            }
        }
        if let Some(stats) = self.probe.stats_for(&["zoom_line", "zoom_full"]) {
            println!("{}", stats.format_line("autodrive_phase=zoom_combined"));
        }
        if printed == 0 {
            println!("[autodrive] WARNING no measured phase stats available");
        }
        let drag_p95 = self
            .probe
            .stats_for(&["drag"])
            .map_or(f64::INFINITY, |s| s.frame_work.p95);
        let drag_pass = drag_p95 < 20_000.0;
        let anchor_pass = auto.zoom_max_drift_px < 1.0;
        let zoom_endpoints_pass = (auto.zoom_min_bw - MIN_BAR_WIDTH).abs() < 1e-6
            && (auto.zoom_max_bw - MAX_BAR_WIDTH).abs() < 1e-6;
        println!(
            "[autodrive] zoom_endpoints min_bw={:.4} max_bw={:.4} anchor_frac={:.2} anchor_index_start={:.5} anchor_index_end={:.5} samples={} max_drift_px={:.6} endpoint_pass={zoom_endpoints_pass} anchor_pass={anchor_pass}",
            auto.zoom_min_bw,
            auto.zoom_max_bw,
            auto.zoom_anchor_frac,
            auto.zoom_anchor_index_start,
            auto.zoom_anchor_index_last,
            auto.zoom_anchor_samples,
            auto.zoom_max_drift_px
        );
        println!(
            "[autodrive] resize bounds_change_logs={} final_bounds={:?}",
            self.log.resizes,
            self.bounds
                .map(|b| (f64::from(b.size.width), f64::from(b.size.height)))
        );
        println!(
            "[autodrive] GATE drag_frame_work_p95_us={drag_p95:.1} threshold_us=20000 drag_pass={drag_pass} anchor_pass={anchor_pass} zoom_endpoints_pass={zoom_endpoints_pass} overall={}",
            drag_pass && anchor_pass && zoom_endpoints_pass
        );
    }
}

struct P0View {
    bars: Rc<Vec<Bar>>,
    model: Rc<RefCell<P0Model>>,
}

impl P0View {
    fn new(bars: Rc<Vec<Bar>>, config: RunConfig) -> Self {
        Self {
            bars,
            model: Rc::new(RefCell::new(P0Model::new(config))),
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
        let raw_dy = f64::from(pixel_delta.y);
        let dy = spec_scroll_dy(raw_dy);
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
                "[event] scroll #{n} position=({:.2},{:.2}) origin=({:.2},{:.2}) local_x={:.2} delta={delta_kind}{raw_delta} line_height={:.2}px raw_dy={raw_dy:.2}px dy_spec={dy:.2}px factor={factor:.4} bar_width {:.3}->{:.3} right {:.4}->{:.4} anchor_index {anchor_index_before:.5}->{anchor_index_after:.5} drift_px={anchor_drift_px:.6} max_drift_px={max_drift:.6} samples={samples}",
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        {
            let mut model = self.model.borrow_mut();
            model.render_started = Some(Instant::now());
            if model.autodrive.is_some() && !model.finished {
                window.request_animation_frame();
            }
        }
        let bars_prepaint = Rc::clone(&self.bars);
        let bars_paint = Rc::clone(&self.bars);
        let model_prepaint = Rc::clone(&self.model);
        let model_paint = Rc::clone(&self.model);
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
                    move |bounds, window, _cx| {
                        let prepaint_started = Instant::now();
                        let plot = RectF {
                            x: 0.0,
                            y: 0.0,
                            w: f64::from(bounds.size.width),
                            h: f64::from(bounds.size.height),
                        };
                        let scale_factor = f64::from(window.scale_factor());
                        let window_viewport = window.viewport_size();
                        let mut model = model_prepaint.borrow_mut();
                        let previous_bounds = model.bounds;
                        let vp = match model.viewport {
                            None => {
                                let vp = Viewport::initial(bars_prepaint.len(), plot.w);
                                model.viewport = Some(vp);
                                println!(
                                    "[bounds] initial canvas bounds origin=({:.2},{:.2}) size=({:.2},{:.2}) plot=({:.2}x{:.2}) right={:.4} bar_width={:.2} scale_factor={scale_factor:.2} window_viewport=({:.2}x{:.2})",
                                    f64::from(bounds.origin.x),
                                    f64::from(bounds.origin.y),
                                    f64::from(bounds.size.width),
                                    f64::from(bounds.size.height),
                                    plot.w,
                                    plot.h,
                                    vp.right,
                                    vp.bar_width,
                                    f64::from(window_viewport.width),
                                    f64::from(window_viewport.height)
                                );
                                vp
                            }
                            Some(vp) => {
                                if let Some(old) = previous_bounds {
                                    if old != bounds {
                                        let old_w = f64::from(old.size.width);
                                        let was_following =
                                            is_auto_follow(&vp, bars_prepaint.len(), old_w);
                                        let next =
                                            resize_viewport(vp, old_w, plot.w, bars_prepaint.len());
                                        model.viewport = Some(next);
                                        model.log.resizes += 1;
                                        println!(
                                            "[bounds] canvas changed old_origin=({:.2},{:.2}) new_origin=({:.2},{:.2}) old_size=({:.2}x{:.2}) new_size=({:.2}x{:.2}) was_auto_follow={was_following} right {:.4}->{:.4} bar_width={:.2} scene_rebuilt=true resize_count={} scale_factor={scale_factor:.2}",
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
                        let mut scene = build_scene(&bars_prepaint, &vp, plot);
                        scene.build_time = prepaint_started.elapsed();
                        if model.probes_enabled {
                            let probe = build_probe_prepaint(window, bounds);
                            if !model.probe_logged {
                                print_probe_prepaint_log(&probe);
                                model.probe_logged = true;
                            }
                            scene.probe = Some(probe);
                        }
                        scene
                    },
                    move |bounds, mut scene, window, cx| {
                        let paint_started = Instant::now();
                        let counts = SceneCounts {
                            bodies: scene.bodies.len(),
                            wick_segments: scene.wicks_up.len() + scene.wicks_down.len(),
                            grid_segments: scene.grid.len(),
                            bar_width: scene.bar_width,
                            right: scene.right,
                        };
                        let probe = scene.probe.take();
                        paint_scene(window, bounds, &scene);
                        if let Some(mut probe) = probe {
                            paint_probe_overlay(window, cx, bounds, &mut probe);
                        }
                        let paint_ended = Instant::now();
                        let mut model = model_paint.borrow_mut();
                        let render_started = model.render_started.take().unwrap_or(paint_started);
                        model.on_paint_end(
                            window,
                            cx,
                            bars_paint.len(),
                            PaintContext {
                                render_start: render_started,
                                scene_build: scene.build_time,
                                paint_start: paint_started,
                                paint_end: paint_ended,
                                counts,
                            },
                        );
                    },
                )
                .size_full(),
            )
    }
}

fn main() {
    let config = RunConfig::from_env_and_args();
    println!(
        "[startup] config autodrive={} probes={} (KLineGP_P0_AUTODRIVE / KLineGP_P0_PROBES or --autodrive / --probes)",
        config.autodrive, config.probes
    );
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
            move |_window, cx| cx.new(|_| P0View::new(bars, config)),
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
        // Real macOS wheel-up arrives as positive ScrollDelta::Lines from GPUI.
        assert!(spec_scroll_dy(78.0) < 0.0);
        assert!(wheel_factor(spec_scroll_dy(78.0)) > 1.0);
        assert!(wheel_factor(spec_scroll_dy(-78.0)) < 1.0);
        assert!((window_to_local_x(300.0, 95.0) - 205.0).abs() < 1e-12);
    }

    #[test]
    fn nearest_rank_and_metric_summary_use_ceiling_rank() {
        let values: Vec<f64> = (1..=100).map(|x| x as f64).collect();
        assert_eq!(nearest_rank(&values, 50.0), Some(50.0));
        assert_eq!(nearest_rank(&values, 95.0), Some(95.0));
        assert_eq!(nearest_rank(&values, 99.0), Some(99.0));
        assert_eq!(nearest_rank(&values, 100.0), Some(100.0));
        assert_eq!(nearest_rank(&[7.0], 50.0), Some(7.0));
        let unsorted = [42.0, 1.0, 17.0, 99.0, 3.0, 8.0, 55.0];
        assert_eq!(nearest_rank(&unsorted, 50.0), Some(17.0));
        assert_eq!(nearest_rank(&unsorted, 95.0), Some(99.0));
        assert_eq!(nearest_rank(&[], 50.0), None);
        let Some(summary) = MetricSummary::from_values(&unsorted) else {
            panic!("summary must exist for non-empty values");
        };
        assert_eq!(summary.n, 7);
        assert_eq!(summary.p50, 17.0);
        assert_eq!(summary.p95, 99.0);
        assert_eq!(summary.p99, 99.0);
        assert_eq!(summary.min, 1.0);
        assert_eq!(summary.max, 99.0);
    }

    #[test]
    fn frame_probe_excludes_warmup_and_rolls_300() {
        let mut probe = FrameProbe::new();
        let mut t = Instant::now();
        for _ in 0..WARMUP_FRAMES {
            probe.set_phase("warmup");
            let render_start = t;
            let paint_start = render_start + Duration::from_micros(900);
            let paint_end = render_start + Duration::from_micros(1_000);
            let outcome = probe.finish_frame(
                render_start,
                Duration::from_micros(500),
                paint_start,
                paint_end,
            );
            assert!(outcome.rolling.is_none());
            assert_eq!(outcome.measured_frames, 0);
            t = paint_end + Duration::from_millis(5);
        }
        assert_eq!(probe.total_painted, WARMUP_FRAMES);
        assert_eq!(probe.measured_frames, 0);

        probe.set_phase("drag");
        let mut reports = 0;
        for i in 1..=60_u64 {
            let render_start = t;
            let paint_end = render_start + Duration::from_micros(i * 100);
            let paint_start = render_start + Duration::from_micros(i * 100 - 20);
            let outcome = probe.finish_frame(
                render_start,
                Duration::from_micros(i * 10),
                paint_start,
                paint_end,
            );
            t = paint_end + Duration::from_millis(5);
            if i < 60 {
                assert!(outcome.rolling.is_none());
            } else {
                reports += 1;
                let Some(report) = outcome.rolling else {
                    panic!("report expected at measured frame 60");
                };
                assert_eq!(report.phase, "drag");
                assert_eq!(report.n, 60);
                assert_eq!(report.stats.frame_work.n, 60);
                assert_eq!(report.stats.frame_work.p50, 3_000.0);
                assert_eq!(report.stats.frame_work.p95, 5_700.0);
                assert_eq!(report.stats.frame_work.p99, 6_000.0);
                assert_eq!(report.stats.frame_work.max, 6_000.0);
                assert_eq!(report.stats.scene_build.p50, 300.0);
                assert_eq!(report.stats.paint_encode.p95, 20.0);
            }
        }
        assert_eq!(reports, 1);

        // 300 further measured frames with a flat value fill the 300-sample sliding window.
        let mut saw_full_window = false;
        let mut last_report: Option<RollingReport> = None;
        for _ in 0..300_u64 {
            let render_start = t;
            let paint_start = render_start + Duration::from_micros(700);
            let paint_end = render_start + Duration::from_micros(777);
            let outcome = probe.finish_frame(
                render_start,
                Duration::from_micros(17),
                paint_start,
                paint_end,
            );
            t = paint_end + Duration::from_millis(5);
            if let Some(report) = outcome.rolling {
                reports += 1;
                if report.n == PROBE_WINDOW {
                    saw_full_window = true;
                }
                last_report = Some(report);
            }
        }
        assert!(
            saw_full_window,
            "a full 300-sample window report is expected"
        );
        let Some(last_report) = last_report else {
            panic!("final rolling report expected");
        };
        assert_eq!(last_report.n, PROBE_WINDOW);
        assert_eq!(last_report.stats.frame_work.p50, 777.0);
        assert_eq!(last_report.stats.frame_work.p95, 777.0);
        assert_eq!(last_report.stats.frame_work.max, 777.0);
        assert_eq!(reports, 1 + 5);
        assert_eq!(probe.measured_frames, 360);
        assert_eq!(probe.window.len(), PROBE_WINDOW);
        let Some(stats) = probe.stats_for(&["drag"]) else {
            panic!("drag stats expected");
        };
        assert_eq!(stats.frame_work.n, 360);
        assert_eq!(stats.frame_work.max, 6_000.0);
        assert!(probe.stats_for(&["zoom_line"]).is_none());
    }

    #[test]
    fn frame_probe_accumulates_phase_stats_separately() {
        let mut probe = FrameProbe::new();
        let mut t = Instant::now();
        for _ in 0..WARMUP_FRAMES {
            let outcome = probe.finish_frame(
                t,
                Duration::from_micros(1),
                t + Duration::from_micros(1),
                t + Duration::from_micros(2),
            );
            assert!(outcome.measured_frames == 0);
            t += Duration::from_millis(10);
        }
        for _ in 0..10 {
            probe.set_phase("drag");
            probe.finish_frame(
                t,
                Duration::from_micros(10),
                t + Duration::from_micros(50),
                t + Duration::from_micros(100),
            );
            t += Duration::from_millis(10);
        }
        for _ in 0..10 {
            probe.set_phase("zoom_line");
            probe.finish_frame(
                t,
                Duration::from_micros(20),
                t + Duration::from_micros(60),
                t + Duration::from_micros(200),
            );
            t += Duration::from_millis(10);
        }
        let Some(drag) = probe.stats_for(&["drag"]) else {
            panic!("drag phase expected");
        };
        let Some(line) = probe.stats_for(&["zoom_line"]) else {
            panic!("zoom_line phase expected");
        };
        let Some(combined) = probe.stats_for(&["drag", "zoom_line"]) else {
            panic!("combined phases expected");
        };
        assert_eq!(drag.frame_work.n, 10);
        assert_eq!(drag.frame_work.p95, 100.0);
        assert_eq!(line.frame_work.n, 10);
        assert_eq!(line.frame_work.p95, 200.0);
        assert_eq!(line.scene_build.p95, 20.0);
        assert_eq!(combined.frame_work.n, 20);
        assert_eq!(combined.frame_work.max, 200.0);
        assert_eq!(probe.measured_frames, 20);
    }

    #[test]
    fn zoom_target_bar_width_hits_both_endpoints() {
        assert!((zoom_target_bar_width(0.0) - 8.0).abs() < 1e-9);
        assert!((zoom_target_bar_width(0.5) - 8.0 * (0.2_f64 / 8.0).sqrt()).abs() < 1e-9);
        assert!((zoom_target_bar_width(0.98) - 0.2).abs() < 1e-9);
        assert!((zoom_target_bar_width(1.0) - 0.2).abs() < 1e-9);
        assert!((zoom_target_bar_width(2.48) - 40.0).abs() < 1e-9);
        assert!(
            (zoom_target_bar_width(3.0) - 40.0 * (0.2_f64 / 40.0).powf(0.5 / 1.5)).abs() < 1e-9
        );
        assert!((zoom_target_bar_width(3.97) - 0.2).abs() < 1e-9);
        assert!((zoom_target_bar_width(10.0) - 0.2).abs() < 1e-9);
    }
}
