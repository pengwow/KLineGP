//! P17B 补充真实窗口工作负载（非阻断诊断，不改 P7/P8/P10 基线）。
//!
//! 复用 P10 的 1M bar / 4 pane / 5 指标 / 7 Overlay / dark 配置，提供三种 workload：
//! - zoom：1280x720，420 帧 1M 全览几何缩放过渡（210 帧 zoom in，随后 210 帧 zoom out，每帧 1.01x / 1/1.01x，锚定主图右边界）。
//! - realtime：1280x720，1M closed bars 后按 100 tick/s 推送 10 s（每 100 个 tick 完成一个 1 分钟桶），60 fps 宿主 timer 驱动绘制。
//! - wide：默认 1440x800 逻辑窗口（当前 1470x956 逻辑桌面上可容纳；实测 1440x801），同样 420 帧小步平移；与 P10 平移仅窗口逻辑尺寸不同。
//!
//! 运行：cargo run --release -p klinegp-gpui --example p17b_workloads -- --workload zoom
//! 也支持 --window-width / --window-height、--duration-secs、--ticks-per-sec。
//! 输出独立 P17B_WORKLOAD_JSON（diagnostic_only=true, gate=false）；health 只检查结构与
//! 请求完成情况，不做性能阈值判定。默认/门禁脚本不运行本示例。

#![recursion_limit = "256"]

use std::time::{Duration, Instant};

use gpui::{
    Bounds, Context, Entity, Render, Task, Window, WindowBounds, WindowOptions, div, prelude::*,
    px, size,
};
use gpui_platform::application;
use klinegp_core as core;
use klinegp_gpui::{ChartConfig, FrameStats, KLineChartView, TextCacheStats};

const BARS: usize = 1_000_000;
const SEED: u64 = 0x4B4C_494E_4547_5000;
const SYMBOL: &str = "P17B-WORKLOAD";
const BAR_WIDTH: f64 = core::MIN_BAR_WIDTH;
const RIGHT_PADDING_RATIO: f64 = 0.08;

const PAN_FRAMES: u32 = 420;
const PAN_SWEEP_DX: f64 = 0.05;

const ZOOM_FRAMES: u32 = 420;
const ZOOM_IN_FRAMES: u32 = 210;
const ZOOM_IN_FACTOR: f64 = 1.01;
const ZOOM_OUT_FACTOR: f64 = 1.0 / ZOOM_IN_FACTOR;

const DEFAULT_WIDTH: f64 = 1280.0;
const DEFAULT_HEIGHT: f64 = 720.0;
const WIDE_WIDTH: f64 = 1440.0;
const WIDE_HEIGHT: f64 = 800.0;

const DEFAULT_DURATION_SECS: u64 = 10;
const DEFAULT_TICKS_PER_SEC: u64 = 100;
const FRAME_INTERVAL: Duration = Duration::from_micros(16_667);

const WORKLOAD_SCHEMA: &str = "klinegp.p17b_workload.v1";

/// 与 P0/P8/P9/P10 探针相同的 SplitMix64 确定性随机源。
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

    fn next_unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1_u64 << 53) as f64)
    }
}

/// 与 P10 完全相同的 1,000,000 根 1 分钟合成 bar（固定种子）。
fn generate_bars() -> Vec<core::Bar> {
    let mut rng = SplitMix64::new(SEED);
    let start_ts: i64 = 1_704_067_200_000;
    let mut bars = Vec::with_capacity(BARS);
    let mut prev_close = 100.0_f64;
    for index in 0..BARS {
        let open = if index == 0 { 100.0 } else { prev_close };
        let close = open * (1.0 + (rng.next_unit() - 0.5) * 0.01);
        let high = open.max(close) * (1.0 + rng.next_unit() * 0.002);
        let low = open.min(close) * (1.0 - rng.next_unit() * 0.002);
        let volume = 1000.0 + rng.next_unit() * 9000.0;
        prev_close = close;
        bars.push(core::Bar {
            ts: start_ts + index as i64 * 60_000,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    bars
}

fn build_series() -> Option<core::Series> {
    match core::Series::from_closed(SYMBOL, core::Period::Min1, generate_bars()) {
        Ok(series) => {
            println!(
                "[p17b-workloads] generated {} deterministic bars; revision={} last_close={:.6}",
                series.len(),
                series.revision(),
                series.last().map_or(f64::NAN, |bar| bar.close)
            );
            Some(series)
        }
        Err(error) => {
            eprintln!("[p17b-workloads] failed to build series: {error}");
            None
        }
    }
}

/// 与 P10 相同的 7 种 Overlay（锚点位于末尾约 600 根 bar 内）。
fn bench_overlays(series: &core::Series) -> Vec<core::Overlay> {
    let anchor = |index: usize, price_offset: f64| -> Option<core::DataPoint> {
        let bar = series.get(index)?;
        Some(core::DataPoint {
            time_ms: bar.ts as f64,
            price: bar.close + price_offset,
        })
    };
    let mut overlays = Vec::new();
    let spec: [(u32, core::OverlayKind, usize, f64, usize, f64); 7] = [
        (
            1,
            core::OverlayKind::TrendLine,
            BARS - 600,
            -0.2,
            BARS - 150,
            0.3,
        ),
        (2, core::OverlayKind::Ray, BARS - 500, 0.1, BARS - 250, -0.4),
        (
            3,
            core::OverlayKind::HorizontalLine,
            BARS - 400,
            0.25,
            0,
            0.0,
        ),
        (4, core::OverlayKind::VerticalLine, BARS - 250, 0.0, 0, 0.0),
        (
            5,
            core::OverlayKind::Rect,
            BARS - 550,
            -0.5,
            BARS - 350,
            0.5,
        ),
        (
            6,
            core::OverlayKind::Fibonacci,
            BARS - 300,
            -0.6,
            BARS - 100,
            0.6,
        ),
        (
            7,
            core::OverlayKind::FibRetracement,
            BARS - 520,
            0.5,
            BARS - 120,
            -0.5,
        ),
    ];
    for (id, kind, i0, off0, i1, off1) in spec {
        let anchors: Vec<core::DataPoint> = if kind.anchor_count() == 1 {
            anchor(i0, off0).into_iter().collect()
        } else {
            match (anchor(i0, off0), anchor(i1, off1)) {
                (Some(a), Some(b)) => vec![a, b],
                _ => Vec::new(),
            }
        };
        if let Ok(overlay) = core::Overlay::new(core::OverlayId(id), kind, anchors) {
            overlays.push(overlay);
        }
    }
    overlays
}

fn bench_machine() -> String {
    for key in ["KLINE_GP_P17B_MACHINE", "KLINE_GP_FULLVIEW_BENCH_MACHINE"] {
        if let Ok(value) = std::env::var(key) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Workload {
    Zoom,
    Realtime,
    Wide,
}

impl Workload {
    fn key(self) -> &'static str {
        match self {
            Self::Zoom => "zoom_transition",
            Self::Realtime => "realtime_tick",
            Self::Wide => "wide_pan",
        }
    }

    fn default_size(self) -> (f64, f64) {
        match self {
            Self::Wide => (WIDE_WIDTH, WIDE_HEIGHT),
            Self::Zoom | Self::Realtime => (DEFAULT_WIDTH, DEFAULT_HEIGHT),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Args {
    workload: Workload,
    window_width: f64,
    window_height: f64,
    duration_secs: u64,
    ticks_per_sec: u64,
}

fn print_usage() {
    println!(
        "Usage: p17b_workloads --workload <zoom|realtime|wide> [--window-width PX] [--window-height PX] [--duration-secs N] [--ticks-per-sec N]"
    );
    println!(
        "Defaults: zoom 1280x720; realtime 1280x720, 100 tick/s for 10 s; wide 1440x800 (logical)."
    );
    println!("The example is a non-gating diagnostic and prints one P17B_WORKLOAD_JSON line.");
}

fn take_value(iter: &mut impl Iterator<Item = String>, arg: &str) -> Result<String, String> {
    iter.next()
        .ok_or_else(|| format!("missing value for {arg}"))
}

fn parse_f64(name: &str, value: &str, min: f64, max: f64) -> Result<f64, String> {
    let parsed: f64 = value
        .parse()
        .map_err(|_| format!("invalid {name} value: {value}"))?;
    if !parsed.is_finite() || parsed < min || parsed > max {
        return Err(format!(
            "{name} must be finite and in [{min}, {max}], got {value}"
        ));
    }
    Ok(parsed)
}

fn parse_positive_u64(name: &str, value: &str, max: u64) -> Result<u64, String> {
    let parsed: u64 = value
        .parse()
        .map_err(|_| format!("invalid {name} value: {value}"))?;
    if parsed == 0 || parsed > max {
        return Err(format!("{name} must be in [1, {max}], got {value}"));
    }
    Ok(parsed)
}

fn parse_args() -> Result<Args, String> {
    let mut iter = std::env::args().skip(1);
    let mut workload = None;
    let mut width = None;
    let mut height = None;
    let mut duration_secs = DEFAULT_DURATION_SECS;
    let mut ticks_per_sec = DEFAULT_TICKS_PER_SEC;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--workload" => {
                let value = take_value(&mut iter, &arg)?;
                workload = Some(match value.as_str() {
                    "zoom" => Workload::Zoom,
                    "realtime" => Workload::Realtime,
                    "wide" => Workload::Wide,
                    _ => {
                        return Err(format!(
                            "unknown workload: {value} (expected zoom|realtime|wide)"
                        ));
                    }
                });
            }
            "--window-width" => {
                let value = take_value(&mut iter, &arg)?;
                width = Some(parse_f64("--window-width", &value, 320.0, 8192.0)?);
            }
            "--window-height" => {
                let value = take_value(&mut iter, &arg)?;
                height = Some(parse_f64("--window-height", &value, 200.0, 8192.0)?);
            }
            "--duration-secs" => {
                let value = take_value(&mut iter, &arg)?;
                duration_secs = parse_positive_u64("--duration-secs", &value, 3600)?;
            }
            "--ticks-per-sec" => {
                let value = take_value(&mut iter, &arg)?;
                ticks_per_sec = parse_positive_u64("--ticks-per-sec", &value, 100_000)?;
            }
            "--help" | "-h" => {
                print_usage();
                std::process::exit(0);
            }
            _ => return Err(format!("unknown argument: {arg}")),
        }
    }
    let workload = workload.ok_or_else(|| "missing --workload <zoom|realtime|wide>".to_string())?;
    let (default_width, default_height) = workload.default_size();
    Ok(Args {
        workload,
        window_width: width.unwrap_or(default_width),
        window_height: height.unwrap_or(default_height),
        duration_secs,
        ticks_per_sec,
    })
}

fn nearest_rank(sorted: &[f64], percentile: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (percentile * sorted.len() as f64).ceil().max(1.0) as usize;
    sorted[rank.min(sorted.len()) - 1]
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Quantiles {
    p50_us: f64,
    p95_us: f64,
    p99_us: f64,
    max_us: f64,
    mean_us: f64,
}

impl Quantiles {
    fn from_values(values: &[f64]) -> Self {
        if values.is_empty() {
            return Self::default();
        }
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        Self {
            p50_us: nearest_rank(&sorted, 0.50),
            p95_us: nearest_rank(&sorted, 0.95),
            p99_us: nearest_rank(&sorted, 0.99),
            max_us: sorted.last().copied().unwrap_or(0.0),
            mean_us: mean(values),
        }
    }
}

fn visible_bar_count(view: &KLineChartView) -> usize {
    let Some(solved) = view.solved_layout() else {
        return 0;
    };
    let Some(main) = solved.panes.first() else {
        return 0;
    };
    core::visible_range(&view.state().viewport(), main.plot, view.series().len()).len()
}

fn last_paint_prims(stats: &FrameStats) -> usize {
    stats.paint.quads + stats.paint.lines + stats.paint.polylines + stats.paint.texts
}

#[derive(Clone, Copy, Debug)]
struct SweepSample {
    frame_work_us: f64,
    scene_build_us: f64,
    scene_shape_us: f64,
    paint_us: f64,
    indicator_sync_us: f64,
    visible_bars: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SweepKind {
    ZoomTransition,
    WidePan,
}

impl SweepKind {
    fn workload(self) -> &'static str {
        match self {
            Self::ZoomTransition => "zoom_transition",
            Self::WidePan => "wide_pan",
        }
    }
}

struct SweepState {
    frame: u32,
    total: u32,
    viewport: core::Viewport,
    plot_width: f64,
    plot: core::Rect,
    kind: SweepKind,
}

struct SweepHost {
    chart: Entity<KLineChartView>,
    kind: SweepKind,
    requested_width: f64,
    requested_height: f64,
    first_frame_seen: bool,
    sweep: Option<SweepState>,
    samples: Vec<SweepSample>,
    min_visible_bars: usize,
    max_visible_bars: usize,
    min_bar_width: f64,
    max_bar_width: f64,
    start_bar_width: f64,
    zoom_anchor_x: f64,
}

impl SweepHost {
    fn new(
        chart: Entity<KLineChartView>,
        kind: SweepKind,
        requested_width: f64,
        requested_height: f64,
    ) -> Self {
        Self {
            chart,
            kind,
            requested_width,
            requested_height,
            first_frame_seen: false,
            sweep: None,
            samples: Vec::new(),
            min_visible_bars: usize::MAX,
            max_visible_bars: 0,
            min_bar_width: f64::INFINITY,
            max_bar_width: 0.0,
            start_bar_width: 0.0,
            zoom_anchor_x: 0.0,
        }
    }

    fn start_sweep(&mut self, cx: &mut Context<Self>) {
        let (stats, plot) = {
            let view = self.chart.read(cx);
            (
                view.frame_stats(),
                view.solved_layout()
                    .and_then(|layout| layout.panes.first().map(|pane| pane.plot)),
            )
        };
        let plot_width = stats.width - core::DEFAULT_PRICE_AXIS_WIDTH;
        if !plot_width.is_finite() || plot_width <= 0.0 {
            eprintln!(
                "[p17b-workloads] cannot start: invalid first-frame plot width {:.2} (window {:.0}x{:.0})",
                plot_width, stats.width, stats.height
            );
            cx.quit();
            return;
        }
        let plot = plot.unwrap_or_else(|| core::Rect::new(0.0, 0.0, plot_width, 1.0));
        let right = core::auto_follow_right(BARS, BAR_WIDTH, plot_width, RIGHT_PADDING_RATIO);
        let viewport = core::clamp_viewport(
            core::Viewport {
                right,
                bar_width: BAR_WIDTH,
                right_padding_ratio: RIGHT_PADDING_RATIO,
            },
            BARS,
            plot_width,
        );
        self.start_bar_width = viewport.bar_width;
        self.zoom_anchor_x = plot.right();
        self.min_visible_bars = usize::MAX;
        self.max_visible_bars = 0;
        self.min_bar_width = f64::INFINITY;
        self.max_bar_width = 0.0;
        self.sweep = Some(SweepState {
            frame: 0,
            total: PAN_FRAMES,
            viewport,
            plot_width,
            plot,
            kind: self.kind,
        });
    }

    fn advance_sweep(&mut self, cx: &mut Context<Self>) -> bool {
        let (next, done) = {
            let Some(sweep) = self.sweep.as_mut() else {
                return false;
            };
            if sweep.frame >= sweep.total {
                return true;
            }
            let next = match sweep.kind {
                SweepKind::WidePan => core::Viewport {
                    right: sweep.viewport.right - PAN_SWEEP_DX / sweep.viewport.bar_width,
                    ..sweep.viewport
                },
                SweepKind::ZoomTransition => {
                    let factor = if sweep.frame < ZOOM_IN_FRAMES {
                        ZOOM_IN_FACTOR
                    } else {
                        ZOOM_OUT_FACTOR
                    };
                    core::zoom_at(&sweep.viewport, sweep.plot.right(), factor, sweep.plot)
                }
            };
            let next = core::clamp_viewport(next, BARS, sweep.plot_width);
            sweep.viewport = next;
            sweep.frame = sweep.frame.saturating_add(1);
            (next, sweep.frame >= sweep.total)
        };
        self.chart
            .update(cx, |view, cx| view.set_viewport(next, cx));
        if done {
            self.sweep = None;
        }
        done
    }

    fn record_sample(&mut self, cx: &Context<Self>) {
        let view = self.chart.read(cx);
        let stats = view.frame_stats();
        let visible = visible_bar_count(view);
        let bar_width = view.viewport().bar_width;
        self.samples.push(SweepSample {
            frame_work_us: stats.frame_work_us,
            scene_build_us: stats.scene_build_us,
            scene_shape_us: stats.scene_shape_us,
            paint_us: stats.paint_us,
            indicator_sync_us: stats.indicator_sync_us,
            visible_bars: visible,
        });
        self.min_visible_bars = self.min_visible_bars.min(visible);
        self.max_visible_bars = self.max_visible_bars.max(visible);
        self.min_bar_width = self.min_bar_width.min(bar_width);
        self.max_bar_width = self.max_bar_width.max(bar_width);
    }

    fn finish_sweep(&mut self, cx: &mut Context<Self>) {
        let (stats, overlay_count, end_bar_width) = {
            let view = self.chart.read(cx);
            (
                view.frame_stats(),
                view.overlays().len(),
                view.viewport().bar_width,
            )
        };
        let samples = self.samples.len();
        let work: Vec<f64> = self
            .samples
            .iter()
            .map(|sample| sample.frame_work_us)
            .collect();
        let build: Vec<f64> = self
            .samples
            .iter()
            .map(|sample| sample.scene_build_us)
            .collect();
        let shape: Vec<f64> = self
            .samples
            .iter()
            .map(|sample| sample.scene_shape_us)
            .collect();
        let paint: Vec<f64> = self.samples.iter().map(|sample| sample.paint_us).collect();
        let sync: Vec<f64> = self
            .samples
            .iter()
            .map(|sample| sample.indicator_sync_us)
            .collect();
        let work_q = Quantiles::from_values(&work);
        let build_q = Quantiles::from_values(&build);
        let shape_q = Quantiles::from_values(&shape);
        let paint_q = Quantiles::from_values(&paint);
        let sync_q = Quantiles::from_values(&sync);
        let last_visible = self.samples.last().map_or(0, |sample| sample.visible_bars);
        let min_visible = if self.min_visible_bars == usize::MAX {
            0
        } else {
            self.min_visible_bars
        };
        let max_visible = self.max_visible_bars;
        let min_bar_width = if self.min_bar_width.is_finite() {
            self.min_bar_width
        } else {
            0.0
        };
        let max_bar_width = self.max_bar_width;
        let samples_ok = samples == PAN_FRAMES as usize;
        let layout_ok = stats.pane_count == 4 && stats.indicator_count == 5 && overlay_count == 7;
        let axis_and_skip_ok = stats.axis_overlaps == 0
            && stats.axis_overflows == 0
            && stats.paint.skipped_total() == 0;
        let text_cache_ok = stats.text_cache.hit_rate >= 0.95;
        let visible_bars_ok = min_visible > 0 && max_visible <= BARS;
        let growth = if self.start_bar_width > 0.0 {
            max_bar_width / self.start_bar_width
        } else {
            0.0
        };
        let workload_ok = match self.kind {
            SweepKind::ZoomTransition => {
                max_visible == BARS
                    && min_visible > 0
                    && min_visible <= BARS / 2
                    && growth >= 4.0
                    && end_bar_width <= self.start_bar_width * 1.001
            }
            SweepKind::WidePan => {
                min_visible == BARS
                    && max_visible == BARS
                    && (max_bar_width - self.start_bar_width).abs() <= 1e-12
            }
        };
        let health_pass = samples_ok
            && layout_ok
            && axis_and_skip_ok
            && text_cache_ok
            && visible_bars_ok
            && workload_ok;
        let cache = stats.text_cache;
        let mut report = serde_json::json!({
            "schema": WORKLOAD_SCHEMA,
            "metric": "frame_work_us",
            "unit": "us",
            "diagnostic_only": true,
            "gate": false,
            "workload": self.kind.workload(),
            "machine": bench_machine(),
            "requested_width": self.requested_width,
            "requested_height": self.requested_height,
            "width": stats.width,
            "height": stats.height,
            "scale_factor": stats.scale_factor as f64,
            "frames": samples,
            "target_frames": PAN_FRAMES,
            "bars": BARS,
            "panes": stats.pane_count,
            "indicators": stats.indicator_count,
            "overlays": overlay_count,
            "p50_us": work_q.p50_us,
            "p95_us": work_q.p95_us,
            "p99_us": work_q.p99_us,
            "max_us": work_q.max_us,
            "mean_us": work_q.mean_us,
            "p95_scene_build_us": build_q.p95_us,
            "p95_scene_shape_us": shape_q.p95_us,
            "p95_paint_us": paint_q.p95_us,
            "p95_indicator_sync_us": sync_q.p95_us,
            "text_cache_hit_rate": cache.hit_rate,
            "text_cache_hits": cache.hits,
            "text_cache_misses": cache.misses,
            "text_cache_evictions": cache.evictions,
            "axis_overlaps": stats.axis_overlaps,
            "axis_overflows": stats.axis_overflows,
            "skipped_total": stats.paint.skipped_total(),
            "last_frame_visible_bars": last_visible,
            "min_frame_visible_bars": min_visible,
            "max_frame_visible_bars": max_visible,
            "last_frame_bar_width": end_bar_width,
            "min_frame_bar_width": min_bar_width,
            "max_frame_bar_width": max_bar_width,
            "last_frame_paint_prims": last_paint_prims(&stats),
            "last_frame_indicator_prims": stats.indicator_prims,
            "health_pass": health_pass,
            "health": {
                "samples_ok": samples_ok,
                "layout_ok": layout_ok,
                "axis_and_skip_ok": axis_and_skip_ok,
                "text_cache_ok": text_cache_ok,
                "visible_bars_ok": visible_bars_ok,
                "workload_ok": workload_ok,
                "pass": health_pass,
            },
        });
        if let Some(object) = report.as_object_mut() {
            match self.kind {
                SweepKind::ZoomTransition => {
                    object.insert(
                        "zoom".to_string(),
                        serde_json::json!({
                            "in_frames": ZOOM_IN_FRAMES,
                            "out_frames": ZOOM_FRAMES - ZOOM_IN_FRAMES,
                            "factor_in": ZOOM_IN_FACTOR,
                            "factor_out": ZOOM_OUT_FACTOR,
                            "anchor_x_logical_px": self.zoom_anchor_x,
                            "start_bar_width": self.start_bar_width,
                            "end_bar_width": end_bar_width,
                            "min_bar_width": min_bar_width,
                            "max_bar_width": max_bar_width,
                        }),
                    );
                }
                SweepKind::WidePan => {
                    object.insert(
                        "pan".to_string(),
                        serde_json::json!({
                            "dx_logical_px": PAN_SWEEP_DX,
                            "bar_width": BAR_WIDTH,
                        }),
                    );
                }
            }
        }
        println!(
            "[p17b-workloads] workload={} requested={:.0}x{:.0} actual={:.0}x{:.0} frames={} p50_frame_work_us={:.1} p95_frame_work_us={:.1} p99_frame_work_us={:.1} p95_scene_build_us={:.1} p95_paint_us={:.1} cache_hit_rate={:.4} cache_misses={} last_paint_prims={} axis_overlaps={} axis_overflows={} skipped_total={} min_visible_bars={} max_visible_bars={} min_bar_width={:.6} max_bar_width={:.6} health_pass={}",
            self.kind.workload(),
            self.requested_width,
            self.requested_height,
            stats.width,
            stats.height,
            samples,
            work_q.p50_us,
            work_q.p95_us,
            work_q.p99_us,
            build_q.p95_us,
            paint_q.p95_us,
            cache.hit_rate,
            cache.misses,
            last_paint_prims(&stats),
            stats.axis_overlaps,
            stats.axis_overflows,
            stats.paint.skipped_total(),
            min_visible,
            max_visible,
            min_bar_width,
            max_bar_width,
            health_pass,
        );
        println!(
            "P17B_WORKLOAD_JSON {}",
            serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_owned())
        );
        cx.quit();
    }
}

impl Render for SweepHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.first_frame_seen {
            self.first_frame_seen = true;
            cx.on_next_frame(window, |this, _window, cx| {
                this.start_sweep(cx);
                cx.notify();
            });
        }

        let mut sweep_done_now = false;
        if self.sweep.is_some() {
            sweep_done_now = self.advance_sweep(cx);
        }
        if sweep_done_now {
            cx.on_next_frame(window, |this, _window, cx| {
                this.record_sample(cx);
                this.finish_sweep(cx);
            });
        } else if self.sweep.is_some() {
            cx.on_next_frame(window, |this, _window, cx| {
                this.record_sample(cx);
                cx.notify();
            });
        }
        div().size_full().child(self.chart.clone())
    }
}

#[derive(Clone, Copy, Default)]
struct RealtimeSample {
    work_us: f64,
    scene_build_us: f64,
    scene_shape_us: f64,
    paint_us: f64,
    indicator_sync_us: f64,
    visible_bars: usize,
    bar_width: f64,
    dirty_consumed: bool,
    updates: usize,
    paint_prims: usize,
    indicator_prims: usize,
    cache: TextCacheStats,
    axis_overlaps: usize,
    axis_overflows: usize,
    skipped_total: usize,
    pane_count: usize,
    indicator_count: usize,
    overlay_count: usize,
    width: f64,
    height: f64,
    scale_factor: f32,
}

struct RealtimeHost {
    chart: Entity<KLineChartView>,
    requested_width: f64,
    requested_height: f64,
    ticks_per_sec: u64,
    duration_secs: u64,
    scheduled_total: u64,
    emitted_scheduled: u64,
    applied: u64,
    started_outcomes: u64,
    rolled_outcomes: u64,
    updated_outcomes: u64,
    unexpected_drops: u64,
    errors: u64,
    rng: SplitMix64,
    last_price: f64,
    last_closed_ts: i64,
    samples: Vec<RealtimeSample>,
    last_frame_index: u64,
    started_at: Option<Instant>,
    emission_completed_at: Option<Instant>,
    started: bool,
    driver_task: Option<Task<()>>,
    finish_deadline: Option<Instant>,
    activity_guard: Option<gpui::ActivityGuard>,
}

impl RealtimeHost {
    fn new(
        chart: Entity<KLineChartView>,
        requested_width: f64,
        requested_height: f64,
        ticks_per_sec: u64,
        duration_secs: u64,
        last_price: f64,
        last_closed_ts: i64,
    ) -> Self {
        Self {
            chart,
            requested_width,
            requested_height,
            ticks_per_sec,
            duration_secs,
            scheduled_total: duration_secs.saturating_mul(ticks_per_sec),
            emitted_scheduled: 0,
            applied: 0,
            started_outcomes: 0,
            rolled_outcomes: 0,
            updated_outcomes: 0,
            unexpected_drops: 0,
            errors: 0,
            rng: SplitMix64::new(SEED ^ 0x5A5A_5A5A_5A5A_5A5A),
            last_price,
            last_closed_ts,
            samples: Vec::new(),
            last_frame_index: 0,
            started_at: None,
            emission_completed_at: None,
            started: false,
            driver_task: None,
            finish_deadline: None,
            activity_guard: None,
        }
    }

    fn spawn_driver(&mut self, window: &Window, cx: &mut Context<Self>) {
        let stats = self.chart.read(cx).frame_stats();
        let plot_width = stats.width - core::DEFAULT_PRICE_AXIS_WIDTH;
        if !plot_width.is_finite() || plot_width <= 0.0 {
            eprintln!(
                "[p17b-workloads] cannot start realtime: invalid first-frame plot width {:.2}",
                plot_width
            );
            cx.quit();
            return;
        }
        let right = core::auto_follow_right(BARS, BAR_WIDTH, plot_width, RIGHT_PADDING_RATIO);
        let viewport = core::clamp_viewport(
            core::Viewport {
                right,
                bar_width: BAR_WIDTH,
                right_padding_ratio: RIGHT_PADDING_RATIO,
            },
            BARS,
            plot_width,
        );
        self.chart
            .update(cx, |view, cx| view.set_viewport(viewport, cx));
        self.started_at = Some(Instant::now());
        self.activity_guard = Some(
            cx.background_executor()
                .prevent_app_nap("KLineGP p17b realtime workload"),
        );
        self.last_frame_index = self.chart.read(cx).frame_stats().frame_index;
        let task = cx.spawn_in(window, async move |weak, cx| {
            loop {
                cx.background_executor().timer(FRAME_INTERVAL).await;
                let Ok(keep_going) = weak.update(cx, |this, cx| this.on_timer(cx)) else {
                    break;
                };
                if !keep_going {
                    break;
                }
            }
        });
        self.driver_task = Some(task);
    }

    fn record_frame(&mut self, cx: &Context<Self>) {
        let view = self.chart.read(cx);
        let stats = view.frame_stats();
        if stats.frame_index == 0 || stats.frame_index == self.last_frame_index {
            return;
        }
        self.last_frame_index = stats.frame_index;
        let visible_bars = visible_bar_count(view);
        let bar_width = view.viewport().bar_width;
        let overlay_count = view.overlays().len();
        let sample = RealtimeSample {
            work_us: stats.frame_work_us,
            scene_build_us: stats.scene_build_us,
            scene_shape_us: stats.scene_shape_us,
            paint_us: stats.paint_us,
            indicator_sync_us: stats.indicator_sync_us,
            visible_bars,
            bar_width,
            dirty_consumed: stats.dirty_consumed,
            updates: stats.realtime_updates,
            paint_prims: last_paint_prims(&stats),
            indicator_prims: stats.indicator_prims,
            cache: stats.text_cache,
            axis_overlaps: stats.axis_overlaps,
            axis_overflows: stats.axis_overflows,
            skipped_total: stats.paint.skipped_total(),
            pane_count: stats.pane_count,
            indicator_count: stats.indicator_count,
            overlay_count,
            width: stats.width,
            height: stats.height,
            scale_factor: stats.scale_factor,
        };
        self.samples.push(sample);
    }

    fn emit_scheduled_tick(&mut self, index: u64, cx: &mut Context<Self>) {
        let rate = self.ticks_per_sec.max(1);
        let bucket = index / rate;
        let ts = self
            .last_closed_ts
            .saturating_add((bucket as i64 + 1).saturating_mul(60_000));
        let drift = (self.rng.next_unit() - 0.5) * 0.0016;
        let price = (self.last_price * (1.0 + drift)).max(1.0);
        let volume_delta = 1.0 + self.rng.next_unit() * 9.0;
        let tick = core::Tick {
            ts,
            price,
            volume_delta,
        };
        self.last_price = price;
        self.emitted_scheduled = self.emitted_scheduled.saturating_add(1);
        let outcome = self.chart.update(cx, |view, _cx| view.push_tick(tick));
        match outcome {
            Ok(core::TickOutcome::StartedForming) => {
                self.started_outcomes += 1;
                self.applied += 1;
            }
            Ok(core::TickOutcome::RolledForming) => {
                self.rolled_outcomes += 1;
                self.applied += 1;
            }
            Ok(core::TickOutcome::UpdatedForming) => {
                self.updated_outcomes += 1;
                self.applied += 1;
            }
            Ok(core::TickOutcome::Dropped(reason)) => {
                self.unexpected_drops += 1;
                eprintln!(
                    "[p17b-workloads] unexpected scheduled drop index={index} reason={reason:?}"
                );
            }
            Err(error) => {
                self.errors += 1;
                eprintln!("[p17b-workloads] tick error index={index}: {error}");
            }
        }
    }

    fn all_emitted(&self) -> bool {
        self.emitted_scheduled >= self.scheduled_total
    }

    fn on_timer(&mut self, cx: &mut Context<Self>) -> bool {
        let now = Instant::now();
        self.record_frame(cx);
        let Some(started) = self.started_at else {
            return false;
        };
        let elapsed = now.duration_since(started).as_secs_f64();
        if self.all_emitted() && elapsed >= self.duration_secs as f64 {
            match self.finish_deadline {
                None => {
                    self.finish_deadline = Some(now + Duration::from_millis(100));
                    cx.notify();
                    return true;
                }
                Some(deadline) if now >= deadline => {
                    let rate_elapsed = self
                        .emission_completed_at
                        .map(|completed| completed.duration_since(started).as_secs_f64())
                        .unwrap_or(elapsed);
                    self.finish(cx, elapsed, rate_elapsed);
                    return false;
                }
                Some(_) => return true,
            }
        }
        let due = ((elapsed * self.ticks_per_sec as f64).floor() as u64).min(self.scheduled_total);
        let mut emitted_any = false;
        while self.emitted_scheduled < due {
            let index = self.emitted_scheduled;
            self.emit_scheduled_tick(index, cx);
            emitted_any = true;
        }
        if self.all_emitted() && self.emission_completed_at.is_none() {
            self.emission_completed_at = Some(now);
        }
        if emitted_any {
            cx.notify();
        }
        true
    }

    fn finish(&mut self, cx: &mut Context<Self>, elapsed: f64, rate_elapsed: f64) {
        let frames = self.samples.len();
        let work: Vec<f64> = self.samples.iter().map(|sample| sample.work_us).collect();
        let build: Vec<f64> = self
            .samples
            .iter()
            .map(|sample| sample.scene_build_us)
            .collect();
        let shape: Vec<f64> = self
            .samples
            .iter()
            .map(|sample| sample.scene_shape_us)
            .collect();
        let paint: Vec<f64> = self.samples.iter().map(|sample| sample.paint_us).collect();
        let sync: Vec<f64> = self
            .samples
            .iter()
            .map(|sample| sample.indicator_sync_us)
            .collect();
        let work_q = Quantiles::from_values(&work);
        let build_q = Quantiles::from_values(&build);
        let shape_q = Quantiles::from_values(&shape);
        let paint_q = Quantiles::from_values(&paint);
        let sync_q = Quantiles::from_values(&sync);
        let last = self.samples.last().copied().unwrap_or_default();
        let dirty_frames = self
            .samples
            .iter()
            .filter(|sample| sample.dirty_consumed)
            .count();
        let updates_total: usize = self.samples.iter().map(|sample| sample.updates).sum();
        let tick_rate = if rate_elapsed > 0.0 {
            self.applied as f64 / rate_elapsed
        } else {
            0.0
        };
        let target_rate = self.ticks_per_sec as f64;
        let expected_buckets = self.duration_secs;
        let expected_updates = self
            .scheduled_total
            .saturating_sub(self.started_outcomes + self.rolled_outcomes);
        let rate_ok = (tick_rate - target_rate).abs() <= (target_rate * 0.01).max(0.5);
        let outcomes_ok = self.started_outcomes == 1
            && self.rolled_outcomes == expected_buckets.saturating_sub(1)
            && self.updated_outcomes == expected_updates
            && self.unexpected_drops == 0
            && self.errors == 0;
        let updates_ok = updates_total as u64 == self.applied && dirty_frames > 0;
        let time_ok = elapsed >= self.duration_secs as f64;
        let samples_ok = frames > 0;
        let layout_ok =
            last.pane_count == 4 && last.indicator_count == 5 && last.overlay_count == 7;
        let axis_and_skip_ok =
            last.axis_overlaps == 0 && last.axis_overflows == 0 && last.skipped_total == 0;
        let text_cache_ok = last.cache.hit_rate >= 0.95;
        let visible_bars_ok = self
            .samples
            .iter()
            .all(|sample| sample.visible_bars >= BARS);
        let health_pass = samples_ok
            && layout_ok
            && axis_and_skip_ok
            && text_cache_ok
            && visible_bars_ok
            && time_ok
            && self.all_emitted()
            && rate_ok
            && outcomes_ok
            && updates_ok;
        let min_visible = self
            .samples
            .iter()
            .map(|sample| sample.visible_bars)
            .min()
            .unwrap_or(0);
        let max_visible = self
            .samples
            .iter()
            .map(|sample| sample.visible_bars)
            .max()
            .unwrap_or(0);
        let min_bar_width = self
            .samples
            .iter()
            .map(|sample| sample.bar_width)
            .fold(f64::INFINITY, f64::min);
        let min_bar_width = if min_bar_width.is_finite() {
            min_bar_width
        } else {
            0.0
        };
        let max_bar_width = self
            .samples
            .iter()
            .map(|sample| sample.bar_width)
            .fold(0.0_f64, f64::max);
        let report = serde_json::json!({
            "schema": WORKLOAD_SCHEMA,
            "metric": "frame_work_us",
            "unit": "us",
            "diagnostic_only": true,
            "gate": false,
            "workload": Workload::Realtime.key(),
            "machine": bench_machine(),
            "requested_width": self.requested_width,
            "requested_height": self.requested_height,
            "width": last.width,
            "height": last.height,
            "scale_factor": last.scale_factor as f64,
            "frames": frames,
            "target_frames": null,
            "bars": BARS,
            "panes": last.pane_count,
            "indicators": last.indicator_count,
            "overlays": last.overlay_count,
            "p50_us": work_q.p50_us,
            "p95_us": work_q.p95_us,
            "p99_us": work_q.p99_us,
            "max_us": work_q.max_us,
            "mean_us": work_q.mean_us,
            "p95_scene_build_us": build_q.p95_us,
            "p95_scene_shape_us": shape_q.p95_us,
            "p95_paint_us": paint_q.p95_us,
            "p95_indicator_sync_us": sync_q.p95_us,
            "text_cache_hit_rate": last.cache.hit_rate,
            "text_cache_hits": last.cache.hits,
            "text_cache_misses": last.cache.misses,
            "text_cache_evictions": last.cache.evictions,
            "axis_overlaps": last.axis_overlaps,
            "axis_overflows": last.axis_overflows,
            "skipped_total": last.skipped_total,
            "last_frame_visible_bars": last.visible_bars,
            "min_frame_visible_bars": min_visible,
            "max_frame_visible_bars": max_visible,
            "last_frame_bar_width": last.bar_width,
            "min_frame_bar_width": min_bar_width,
            "max_frame_bar_width": max_bar_width,
            "last_frame_paint_prims": last.paint_prims,
            "last_frame_indicator_prims": last.indicator_prims,
            "health_pass": health_pass,
            "health": {
                "samples_ok": samples_ok,
                "layout_ok": layout_ok,
                "axis_and_skip_ok": axis_and_skip_ok,
                "text_cache_ok": text_cache_ok,
                "visible_bars_ok": visible_bars_ok,
                "time_ok": time_ok,
                "all_emitted": self.all_emitted(),
                "rate_ok": rate_ok,
                "outcomes_ok": outcomes_ok,
                "updates_ok": updates_ok,
                "pass": health_pass,
            },
            "realtime": {
                "ticks_per_sec": self.ticks_per_sec,
                "duration_secs": self.duration_secs,
                "scheduled_ticks": self.scheduled_total,
                "emitted_ticks": self.emitted_scheduled,
                "applied_ticks": self.applied,
                "started_outcomes": self.started_outcomes,
                "rolled_outcomes": self.rolled_outcomes,
                "updated_outcomes": self.updated_outcomes,
                "unexpected_drops": self.unexpected_drops,
                "tick_errors": self.errors,
                "elapsed_s": elapsed,
                "emission_elapsed_s": rate_elapsed,
                "actual_tick_rate": tick_rate,
                "dirty_consumed_frames": dirty_frames,
                "realtime_updates_in_frames": updates_total,
                "rate_ok": rate_ok,
                "outcomes_ok": outcomes_ok,
                "updates_ok": updates_ok,
            },
        });
        println!(
            "[p17b-workloads] workload={} requested={:.0}x{:.0} actual={:.0}x{:.0} frames={} ticks_per_sec={} scheduled_ticks={} emitted_ticks={} applied_ticks={} actual_tick_rate={:.3} elapsed_s={:.3} emission_elapsed_s={:.3} p50_frame_work_us={:.1} p95_frame_work_us={:.1} p99_frame_work_us={:.1} p95_scene_build_us={:.1} p95_paint_us={:.1} cache_hit_rate={:.4} cache_misses={} last_paint_prims={} dirty_frames={} realtime_updates_in_frames={} axis_overlaps={} axis_overflows={} skipped_total={} min_visible_bars={} max_visible_bars={} health_pass={}",
            Workload::Realtime.key(),
            self.requested_width,
            self.requested_height,
            last.width,
            last.height,
            frames,
            self.ticks_per_sec,
            self.scheduled_total,
            self.emitted_scheduled,
            self.applied,
            tick_rate,
            elapsed,
            rate_elapsed,
            work_q.p50_us,
            work_q.p95_us,
            work_q.p99_us,
            build_q.p95_us,
            paint_q.p95_us,
            last.cache.hit_rate,
            last.cache.misses,
            last.paint_prims,
            dirty_frames,
            updates_total,
            last.axis_overlaps,
            last.axis_overflows,
            last.skipped_total,
            min_visible,
            max_visible,
            health_pass,
        );
        println!(
            "P17B_WORKLOAD_JSON {}",
            serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_owned())
        );
        cx.quit();
    }
}

impl Render for RealtimeHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.started {
            self.started = true;
            cx.on_next_frame(window, |this, window, cx| {
                this.spawn_driver(window, cx);
            });
        }
        div().size_full().child(self.chart.clone())
    }
}

enum BenchHost {
    Sweep(Entity<SweepHost>),
    Realtime(Entity<RealtimeHost>),
}

impl Render for BenchHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        match self {
            Self::Sweep(host) => div().size_full().child(host.clone()),
            Self::Realtime(host) => div().size_full().child(host.clone()),
        }
    }
}

fn main() {
    let args = match parse_args() {
        Ok(args) => args,
        Err(error) => {
            eprintln!("[p17b-workloads] {error}");
            print_usage();
            std::process::exit(2);
        }
    };
    let Some(series) = build_series() else {
        std::process::exit(1);
    };
    let Some(last) = series.last() else {
        eprintln!("[p17b-workloads] generated series is empty");
        std::process::exit(1);
    };
    println!(
        "[p17b-workloads] starting workload={} requested_logical={:.0}x{:.0} bars={} overlays=7 panes=4 indicators=5",
        args.workload.key(),
        args.window_width,
        args.window_height,
        BARS
    );
    application().run(move |cx| {
        let window_bounds = Bounds::centered(
            None,
            size(px(args.window_width as f32), px(args.window_height as f32)),
            cx,
        );
        let series_for_window = series.clone();
        let title = format!(
            "KLineGP · p17b · {} · {:.0}×{:.0}",
            args.workload.key(),
            args.window_width,
            args.window_height
        );
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(window_bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some(title.into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| {
                let config = ChartConfig {
                    bar_width: BAR_WIDTH,
                    right_padding_ratio: RIGHT_PADDING_RATIO,
                    diagnostics: false,
                    ..Default::default()
                };
                let overlays = bench_overlays(&series_for_window);
                let empty = core::Series::new(SYMBOL, core::Period::Min1);
                let chart =
                    cx.new(|cx| KLineChartView::new(empty, config, core::Theme::dark(), cx));
                chart.update(cx, |view, cx| {
                    view.set_data(series_for_window, cx);
                    match view.replace_overlays(overlays, cx) {
                        Ok(()) => println!("[p17b-workloads] seeded 7 overlays"),
                        Err(error) => eprintln!("[p17b-workloads] seed failed: {error}"),
                    }
                });
                let host = match args.workload {
                    Workload::Zoom => BenchHost::Sweep(cx.new(|_cx| {
                        SweepHost::new(
                            chart.clone(),
                            SweepKind::ZoomTransition,
                            args.window_width,
                            args.window_height,
                        )
                    })),
                    Workload::Wide => BenchHost::Sweep(cx.new(|_cx| {
                        SweepHost::new(
                            chart.clone(),
                            SweepKind::WidePan,
                            args.window_width,
                            args.window_height,
                        )
                    })),
                    Workload::Realtime => BenchHost::Realtime(cx.new(|_cx| {
                        RealtimeHost::new(
                            chart.clone(),
                            args.window_width,
                            args.window_height,
                            args.ticks_per_sec,
                            args.duration_secs,
                            last.close,
                            last.ts,
                        )
                    })),
                };
                cx.new(|_cx| host)
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
