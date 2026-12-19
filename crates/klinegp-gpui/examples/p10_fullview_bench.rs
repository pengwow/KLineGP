//! P10 百万 bar 全览真实窗口帧基准（release，需要已登录未锁屏的 GUI）。
//!
//! 在真实 1280×720 窗口中用 `KLineChartView` 展示 1,000,000 根 1 分钟 bar：
//! `bar_width = MIN_BAR_WIDTH = 0.001`，全览（1,000,000 根全部可见）、默认 4 pane
//! （主图 + VOL/MACD/RSI）、5 指标、7 Overlay、dark、默认 DisplayOptions。
//! 首帧完成后由宿主程序化推进 420 帧：每帧 `right -= 0.05 px / bar_width`（50 bar/帧），
//! 全程保持全部 1M 可见；测量 `frame_work_us`（scene build + GPUI paint encode，不含 present）
//! 与 scene build / shape / paint / indicator sync 分项，输出 `FULLVIEW_BENCH_JSON v1`。
//!
//! 运行：`cargo run --release -p klinegp-gpui --example p10_fullview_bench`
//! （脚本入口见 `scripts/fullview_gate.sh`，若该门禁已建立）。
//! P17A 可选 present/vsync 诊断：
//! `cargo run --release -p klinegp-gpui --features p17-present-probe --example p10_fullview_bench -- --present-probe`
//! 仍复用相同的 420 帧 workload 与 `frame_work_us` 采样，额外输出独立 `PRESENT_PROBE_JSON`（含逐帧对齐数据）；
//! 不传 `--present-probe` 或默认构建时，既有 `FULLVIEW_BENCH_JSON v1` 与门禁口径完全不变。

use gpui::{
    Bounds, Context, Entity, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_platform::application;
use klinegp_core as core;
use klinegp_gpui::{ChartConfig, KLineChartView};

const BARS: usize = 1_000_000;
const SEED: u64 = 0x4B4C_494E_4547_5000;
const SYMBOL: &str = "P10-FULLVIEW";
const WINDOW_WIDTH: f64 = 1280.0;
const WINDOW_HEIGHT: f64 = 720.0;
const BAR_WIDTH: f64 = core::MIN_BAR_WIDTH;
const RIGHT_PADDING_RATIO: f64 = 0.08;
const PAN_SWEEP_FRAMES: u32 = 420;
/// 每帧右移 0.05 逻辑 px；在 0.001 px/bar 下为 50 bar/帧，420 帧共 21,000 bar（21 px）。
/// 起点右留白约 96,000 bar，因此扫描全程仍覆盖全部 1,000,000 根 bar。
const PAN_SWEEP_DX: f64 = 0.05;
const FRAME_WORK_BUDGET_US: f64 = 16_700.0;
const FRAME_BENCH_SCHEMA: &str = "klinegp.fullview_bench.v1";

/// 与 P0/P8/P9 探针相同的 SplitMix64 确定性随机源。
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

/// 与 `p8_scale_bench` 相同的 1,000,000 根 1 分钟合成 bar（固定种子）。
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
    match core::Series::from_closed(
        core::SymbolId::from(SYMBOL),
        core::Period::Min1,
        generate_bars(),
    ) {
        Ok(series) => {
            println!(
                "[p10-fullview] generated {} deterministic bars; revision={} last_close={:.6}",
                series.len(),
                series.revision(),
                series.last().map_or(f64::NAN, |bar| bar.close)
            );
            Some(series)
        }
        Err(error) => {
            eprintln!("[p10-fullview] failed to build series: {error}");
            None
        }
    }
}

/// 7 种 Overlay（与 P9 `p8_scale_bench` 相同：锚点位于末尾约 600 根 bar 内）。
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

/// 固定机器标识；脚本会导出它，直接运行时回退为 OS/架构。
fn frame_bench_machine() -> String {
    std::env::var("KLINE_GP_FULLVIEW_BENCH_MACHINE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| format!("{} {}", std::env::consts::OS, std::env::consts::ARCH))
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

struct PanSweep {
    frame: u32,
    total: u32,
    viewport: core::Viewport,
    plot_width: f64,
}

struct FullViewHost {
    chart: Entity<KLineChartView>,
    sweep: Option<PanSweep>,
    first_frame_seen: bool,
    sweep_samples: Vec<SweepSample>,
    min_visible_bars: usize,
    #[cfg(feature = "p17-present-probe")]
    present_probe_requested: bool,
    #[cfg(feature = "p17-present-probe")]
    present_probe: Option<present_probe::PresentProbe>,
}

impl FullViewHost {
    fn new(chart: Entity<KLineChartView>, present_probe_requested: bool) -> Self {
        #[cfg(not(feature = "p17-present-probe"))]
        let _ = present_probe_requested;
        Self {
            chart,
            sweep: None,
            first_frame_seen: false,
            sweep_samples: Vec::new(),
            min_visible_bars: usize::MAX,
            #[cfg(feature = "p17-present-probe")]
            present_probe_requested,
            #[cfg(feature = "p17-present-probe")]
            present_probe: None,
        }
    }

    /// 主图当前可见的 bar 数；全览基准要求扫描全程等于 1,000,000。
    fn visible_bar_count(view: &KLineChartView) -> usize {
        let Some(solved) = view.solved_layout() else {
            return 0;
        };
        let Some(main) = solved.panes.first() else {
            return 0;
        };
        core::visible_range(&view.state().viewport(), main.plot, BARS).len()
    }

    fn start_pan_sweep(&mut self, window: &Window, cx: &mut Context<Self>) {
        #[cfg(feature = "p17-present-probe")]
        if self.present_probe_requested {
            self.present_probe = Some(present_probe::PresentProbe::new(
                window.window_handle().window_id(),
            ));
        }
        #[cfg(not(feature = "p17-present-probe"))]
        let _ = window;
        let stats = self.chart.read(cx).frame_stats();
        let plot_width = stats.width - core::DEFAULT_PRICE_AXIS_WIDTH;
        if !plot_width.is_finite() || plot_width <= 0.0 {
            eprintln!(
                "[fullview-bench] cannot start: invalid first-frame width {:.2}",
                stats.width
            );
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
        self.sweep = Some(PanSweep {
            frame: 0,
            total: PAN_SWEEP_FRAMES,
            viewport,
            plot_width,
        });
        self.sweep_samples.clear();
        self.min_visible_bars = usize::MAX;
    }

    /// 推进一格全览平移并应用；返回是否已完成全部样本帧。
    fn advance_pan_sweep(&mut self, cx: &mut Context<Self>) -> bool {
        let (next, done) = {
            let Some(sweep) = self.sweep.as_mut() else {
                return false;
            };
            if sweep.frame >= sweep.total {
                return true;
            }
            let next = core::clamp_viewport(
                core::Viewport {
                    right: sweep.viewport.right - PAN_SWEEP_DX / sweep.viewport.bar_width,
                    ..sweep.viewport
                },
                BARS,
                sweep.plot_width,
            );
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

    fn record_sweep_sample(&mut self, cx: &Context<Self>) {
        let view = self.chart.read(cx);
        let stats = view.frame_stats();
        let visible = Self::visible_bar_count(view);
        self.min_visible_bars = self.min_visible_bars.min(visible);
        self.sweep_samples.push(SweepSample {
            frame_work_us: stats.frame_work_us,
            scene_build_us: stats.scene_build_us,
            scene_shape_us: stats.scene_shape_us,
            paint_us: stats.paint_us,
            indicator_sync_us: stats.indicator_sync_us,
            visible_bars: visible,
        });
        #[cfg(feature = "p17-present-probe")]
        if let Some(probe) = self.present_probe.as_mut() {
            probe.record_sample();
        }
    }

    fn finish_pan_sweep(&mut self, cx: &mut Context<Self>) {
        let view = self.chart.read(cx);
        let stats = view.frame_stats();
        let cache = stats.text_cache;
        let overlay_count = view.overlays().len();
        let samples = self.sweep_samples.len();
        let mut work: Vec<f64> = self.sweep_samples.iter().map(|s| s.frame_work_us).collect();
        let mut build: Vec<f64> = self
            .sweep_samples
            .iter()
            .map(|s| s.scene_build_us)
            .collect();
        let mut shape: Vec<f64> = self
            .sweep_samples
            .iter()
            .map(|s| s.scene_shape_us)
            .collect();
        let mut paint: Vec<f64> = self.sweep_samples.iter().map(|s| s.paint_us).collect();
        let mut sync: Vec<f64> = self
            .sweep_samples
            .iter()
            .map(|s| s.indicator_sync_us)
            .collect();
        let visible_last = self
            .sweep_samples
            .last()
            .map_or(0, |sample| sample.visible_bars);
        let min_visible = if self.min_visible_bars == usize::MAX {
            0
        } else {
            self.min_visible_bars
        };
        let max_visible = self
            .sweep_samples
            .iter()
            .map(|s| s.visible_bars)
            .max()
            .unwrap_or(0);
        work.sort_by(f64::total_cmp);
        build.sort_by(f64::total_cmp);
        shape.sort_by(f64::total_cmp);
        paint.sort_by(f64::total_cmp);
        sync.sort_by(f64::total_cmp);
        let p50_work = nearest_rank(&work, 0.50);
        let p95_work = nearest_rank(&work, 0.95);
        let p99_work = nearest_rank(&work, 0.99);
        let max_work = work.last().copied().unwrap_or(0.0);
        let mean_work = if samples == 0 {
            0.0
        } else {
            work.iter().sum::<f64>() / samples as f64
        };
        let p95_build = nearest_rank(&build, 0.95);
        let p95_shape = nearest_rank(&shape, 0.95);
        let p95_paint = nearest_rank(&paint, 0.95);
        let p95_sync = nearest_rank(&sync, 0.95);
        let last_prims =
            stats.paint.quads + stats.paint.lines + stats.paint.polylines + stats.paint.texts;
        let pass = samples == PAN_SWEEP_FRAMES as usize
            && p95_work <= FRAME_WORK_BUDGET_US
            && cache.hit_rate >= 0.95
            && stats.axis_overlaps == 0
            && stats.axis_overflows == 0
            && stats.paint.skipped_total() == 0
            && min_visible == BARS
            && overlay_count == 7
            && stats.pane_count == 4
            && stats.indicator_count == 5;
        println!(
            "[fullview-bench] frames={samples} frame_index={} p95_frame_work_us={p95_work:.1} p50_frame_work_us={p50_work:.1} p99_frame_work_us={p99_work:.1} max_frame_work_us={max_work:.1} p95_scene_build_us={p95_build:.1} p95_scene_shape_us={p95_shape:.1} p95_paint_us={p95_paint:.1} p95_indicator_sync_us={p95_sync:.1} text_cache_hits={} text_cache_misses={} text_cache_evictions={} text_cache_hit_rate={:.4} price_ticks={} time_ticks={} axis_overlaps={} axis_overflows={} skipped_total={} last_frame_visible_bars={visible_last} min_visible_bars={min_visible} max_visible_bars={max_visible} overlays={overlay_count} panes={} indicators={} pass={pass}",
            stats.frame_index,
            cache.hits,
            cache.misses,
            cache.evictions,
            cache.hit_rate,
            stats.price_ticks,
            stats.time_ticks,
            stats.axis_overlaps,
            stats.axis_overflows,
            stats.paint.skipped_total(),
            stats.pane_count,
            stats.indicator_count,
        );
        let machine = frame_bench_machine();
        let report = serde_json::json!({
            "schema": FRAME_BENCH_SCHEMA,
            "metric": "frame_work_us",
            "unit": "us",
            "machine": machine,
            "frames": samples,
            "bars": BARS,
            "panes": stats.pane_count,
            "indicators": stats.indicator_count,
            "overlays": overlay_count,
            "pan_frames": PAN_SWEEP_FRAMES,
            "pan_dx_px": PAN_SWEEP_DX,
            "bar_width": BAR_WIDTH,
            "right_padding_ratio": RIGHT_PADDING_RATIO,
            "width": stats.width,
            "height": stats.height,
            "scale_factor": stats.scale_factor,
            "p50_us": p50_work,
            "p95_us": p95_work,
            "p99_us": p99_work,
            "max_us": max_work,
            "mean_us": mean_work,
            "p95_scene_build_us": p95_build,
            "p95_scene_shape_us": p95_shape,
            "p95_paint_us": p95_paint,
            "p95_indicator_sync_us": p95_sync,
            "text_cache_hit_rate": cache.hit_rate,
            "text_cache_misses": cache.misses,
            "axis_overlaps": stats.axis_overlaps,
            "axis_overflows": stats.axis_overflows,
            "skipped_total": stats.paint.skipped_total(),
            "last_frame_visible_bars": visible_last,
            "min_frame_visible_bars": min_visible,
            "max_frame_visible_bars": max_visible,
            "last_frame_paint_prims": last_prims,
            "last_frame_indicator_prims": stats.indicator_prims,
            "frame_work_budget_us": FRAME_WORK_BUDGET_US,
            "pass": pass,
        });
        println!(
            "FULLVIEW_BENCH_JSON {}",
            serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_owned())
        );
        #[cfg(feature = "p17-present-probe")]
        if let Some(probe) = self.present_probe.take() {
            let report = probe.finish(
                &self.sweep_samples,
                stats.width,
                stats.height,
                stats.scale_factor as f64,
            );
            println!(
                "PRESENT_PROBE_JSON {}",
                serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_owned())
            );
        }
        cx.quit();
    }
}

/// nearest-rank 百分位；空切片返回 0.0。
fn nearest_rank(sorted: &[f64], percentile: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (percentile * sorted.len() as f64).ceil().max(1.0) as usize;
    sorted[rank.min(sorted.len()) - 1]
}

#[cfg(feature = "p17-present-probe")]
mod present_probe {
    use super::{SweepSample, frame_bench_machine, nearest_rank};
    use gpui::WindowId;
    use gpui::profiler::{
        FrameEvent, FrameTiming, FrameTimingCollector, PresentTiming, set_trace_enabled,
    };
    use std::time::Duration;

    const SCHEMA: &str = "klinegp.present_probe.v1";

    /// 每次 host 采样后收集自上次采样以来同一窗口的 draw/present 事件；
    /// 首次 Present 或启动期 dirty_at 未出现时以空值保留，不臆造时间戳。
    /// 仅用公开 profiler API（FrameTiming/PresentTiming），不修改 GPUI。
    pub(super) struct PresentProbe {
        window_id: WindowId,
        collector: FrameTimingCollector,
        frames: Vec<CapturedFrame>,
        enabled: bool,
    }

    #[derive(Clone, Copy, Default)]
    struct CapturedFrame {
        draw: Option<FrameTiming>,
        present: Option<PresentTiming>,
        extra_events: usize,
    }

    impl PresentProbe {
        pub(super) fn new(window_id: WindowId) -> Self {
            let _ = set_trace_enabled(true);
            Self {
                window_id,
                collector: FrameTimingCollector::new(),
                frames: Vec::new(),
                enabled: true,
            }
        }

        /// 在 host 读取完一帧 FrameStats 后立即调用，归集期间新出现且属于该窗口的事件；
        /// 未出现的事件保持为空（实测首次 sweep 采样的 Present 事件缺失）。
        pub(super) fn record_sample(&mut self) {
            let mut captured = CapturedFrame::default();
            for event in self.collector.collect_unseen() {
                match event {
                    FrameEvent::Draw(timing) if timing.window_id == self.window_id => {
                        let duplicate = captured.draw.replace(timing).is_some();
                        captured.extra_events += usize::from(duplicate);
                    }
                    FrameEvent::Present(timing) if timing.window_id == self.window_id => {
                        let duplicate = captured.present.replace(timing).is_some();
                        captured.extra_events += usize::from(duplicate);
                    }
                    _ => {}
                }
            }
            self.frames.push(captured);
        }

        pub(super) fn finish(
            mut self,
            samples: &[SweepSample],
            width: f64,
            height: f64,
            scale_factor: f64,
        ) -> serde_json::Value {
            let _ = set_trace_enabled(false);
            self.enabled = false;

            let total = samples.len();
            let mut frame_work = Vec::with_capacity(total);
            let mut scene_build = Vec::with_capacity(total);
            let mut scene_shape = Vec::with_capacity(total);
            let mut paint = Vec::with_capacity(total);
            let mut indicator_sync = Vec::with_capacity(total);
            let mut draw_duration = Vec::with_capacity(total);
            let mut present_duration = Vec::with_capacity(total);
            let mut draw_to_present_start = Vec::with_capacity(total);
            let mut work_start_to_present_start = Vec::with_capacity(total);
            let mut signal_to_draw_start = Vec::with_capacity(total);
            let mut dirty_to_draw_start = Vec::with_capacity(total);
            let mut refresh_intervals = Vec::with_capacity(total);
            let mut frame_intervals = Vec::with_capacity(total);
            let mut animation_intervals = Vec::with_capacity(total);
            let mut signal_intervals = Vec::with_capacity(total);
            let mut interval_minus_work = Vec::with_capacity(total);
            let mut frame_rows = Vec::with_capacity(total);

            let mut aligned_frames = 0usize;
            let mut missing_draw = 0usize;
            let mut missing_present = 0usize;
            let mut extra_events = 0usize;
            let mut signal_frames = 0usize;
            let mut dirty_frames = 0usize;
            let mut dirty_before_signal_frames = 0usize;
            let mut signal_before_or_at_dirty_frames = 0usize;
            let mut previous_present_end = None;
            let mut previous_signal = None;
            let mut eligible_refresh_frames = 0usize;
            let mut work_missed_frames = 0usize;
            let mut work_missed_slots = 0u64;
            let mut interval_eligible = 0usize;
            let mut interval_over_refresh_frames = 0usize;
            let mut interval_missed_frames = 0usize;
            let mut interval_missed_slots = 0u64;
            let mut cpu_over_refresh_frames = 0usize;

            for (index, sample) in samples.iter().enumerate() {
                let previous_signal_before = previous_signal;
                let previous_present_before = previous_present_end;
                frame_work.push(sample.frame_work_us);
                scene_build.push(sample.scene_build_us);
                scene_shape.push(sample.scene_shape_us);
                paint.push(sample.paint_us);
                indicator_sync.push(sample.indicator_sync_us);

                let capture = self.frames.get(index);
                let draw = capture.and_then(|frame| frame.draw);
                let present = capture.and_then(|frame| frame.present);
                extra_events += capture.map_or(0, |frame| frame.extra_events);
                if draw.is_none() {
                    missing_draw += 1;
                }
                if present.is_none() {
                    missing_present += 1;
                }
                if draw.is_some() && present.is_some() {
                    aligned_frames += 1;
                }
                let refresh = draw.and_then(|frame| frame.refresh_interval);
                let signal = draw.and_then(|frame| frame.signal_at);
                let dirty = draw.and_then(|frame| frame.dirty_at);
                if let Some(interval) = refresh {
                    refresh_intervals.push(to_us(interval));
                }
                if let Some(at) = signal {
                    signal_frames += 1;
                    if let (Some(previous), Some(_)) = (previous_signal, previous_present_end) {
                        signal_intervals.push(to_us(at.saturating_duration_since(previous)));
                    }
                    previous_signal = Some(at);
                }
                if let Some(at) = dirty {
                    dirty_frames += 1;
                    if let Some(signal_at) = signal {
                        if at < signal_at {
                            dirty_before_signal_frames += 1;
                        } else {
                            signal_before_or_at_dirty_frames += 1;
                        }
                    }
                }
                if let (Some(frame), Some(at)) = (draw, signal) {
                    signal_to_draw_start
                        .push(to_us(frame.draw_start.saturating_duration_since(at)));
                }
                if let (Some(frame), Some(at)) = (draw, dirty) {
                    dirty_to_draw_start.push(to_us(frame.draw_start.saturating_duration_since(at)));
                }

                let mut present_interval_us = None;
                if let (Some(previous), Some(frame)) = (previous_present_end, present) {
                    let interval = frame.present_end.saturating_duration_since(previous);
                    let value = to_us(interval);
                    present_interval_us = Some(value);
                    frame_intervals.push(value);
                    interval_minus_work.push(value - sample.frame_work_us);
                    if let (Some(_), Some(refresh)) = (draw, refresh) {
                        interval_eligible += 1;
                        if interval > refresh {
                            interval_over_refresh_frames += 1;
                        }
                        let ratio = interval.as_secs_f64() / refresh.as_secs_f64();
                        let missed = ((ratio.round() as i64) - 1).max(0) as u64;
                        if missed > 0 {
                            interval_missed_frames += 1;
                            interval_missed_slots += missed;
                        }
                    }
                }
                if let (Some(_), Some(refresh)) = (present, refresh)
                    && sample.frame_work_us > to_us(refresh)
                {
                    cpu_over_refresh_frames += 1;
                }
                if let Some(frame) = present {
                    previous_present_end = Some(frame.present_end);
                    if let Some(interval) = frame.animation_interval {
                        animation_intervals.push(to_us(interval));
                    }
                }

                let mut draw_us = None;
                let mut dirty_us = None;
                if let Some(frame) = draw {
                    let value = to_us(frame.draw_end.saturating_duration_since(frame.draw_start));
                    draw_us = Some(value);
                    draw_duration.push(value);
                    if let Some(at) = dirty {
                        let value = to_us(frame.draw_start.saturating_duration_since(at));
                        dirty_us = Some(value);
                    }
                }
                let mut present_us = None;
                let mut draw_to_present_us = None;
                let mut work_to_present_us = None;
                let mut work_missed = None;
                if let Some(frame) = present {
                    let value = to_us(
                        frame
                            .present_end
                            .saturating_duration_since(frame.present_start),
                    );
                    present_us = Some(value);
                    present_duration.push(value);
                    if let Some(draw_frame) = draw {
                        let value = to_us(
                            frame
                                .present_start
                                .saturating_duration_since(draw_frame.draw_end),
                        );
                        draw_to_present_us = Some(value);
                        draw_to_present_start.push(value);
                        if let Some(start) = draw_frame.work_start() {
                            let value = to_us(frame.present_start.saturating_duration_since(start));
                            work_to_present_us = Some(value);
                            work_start_to_present_start.push(value);
                        }
                        work_missed = draw_frame.missed_refreshes(frame.present_start);
                        if let Some(missed) = work_missed {
                            eligible_refresh_frames += 1;
                            if missed > 0 {
                                work_missed_frames += 1;
                                work_missed_slots += missed;
                            }
                        }
                    }
                }
                let interval_missed = match (refresh, present_interval_us) {
                    (Some(refresh), Some(interval)) => {
                        let ratio = interval / to_us(refresh);
                        Some(((ratio.round() as i64) - 1).max(0) as u64)
                    }
                    _ => None,
                };
                let signal_to_draw_us = match (draw, signal) {
                    (Some(frame), Some(at)) => {
                        Some(to_us(frame.draw_start.saturating_duration_since(at)))
                    }
                    _ => None,
                };
                frame_rows.push(serde_json::json!({
                    "index": index,
                    "frame_work_us": sample.frame_work_us,
                    "scene_build_us": sample.scene_build_us,
                    "scene_shape_us": sample.scene_shape_us,
                    "paint_us": sample.paint_us,
                    "indicator_sync_us": sample.indicator_sync_us,
                    "visible_bars": sample.visible_bars,
                    "frame_interval_us": present_interval_us,
                    "animation_interval_us": present.and_then(|frame| frame.animation_interval).map(to_us),
                    "signal_interval_us": match (signal, previous_signal_before, previous_present_before) {
                        (Some(at), Some(previous), Some(_)) => Some(to_us(at.saturating_duration_since(previous))),
                        _ => None,
                    },
                    "draw_duration_us": draw_us,
                    "present_duration_us": present_us,
                    "draw_to_present_start_us": draw_to_present_us,
                    "work_start_to_present_start_us": work_to_present_us,
                    "signal_to_draw_start_us": signal_to_draw_us,
                    "dirty_to_draw_start_us": dirty_us,
                    "refresh_interval_us": refresh.map(to_us),
                    "missed_refreshes_work": work_missed,
                    "missed_refreshes_interval": interval_missed,
                    "missing_draw": draw.is_none(),
                    "missing_present": present.is_none(),
                }));
            }

            let interval_ratio = ratio(interval_missed_frames, interval_eligible);
            let work_ratio = ratio(work_missed_frames, eligible_refresh_frames);
            serde_json::json!({
                "schema": SCHEMA,
                "metric": "frame_interval_us",
                "unit": "us",
                "diagnostic_only": true,
                "gate": false,
                "machine": frame_bench_machine(),
                "workload": "p10_fullview_bench",
                "profiler_feature": "gpui/profiler",
                "width": width,
                "height": height,
                "scale_factor": scale_factor,
                "frames": total,
                "aligned_frames": aligned_frames,
                "missing_draw_events": missing_draw,
                "missing_present_events": missing_present,
                "extra_events": extra_events,
                "scheduling": {
                    "signal_frames": signal_frames,
                    "dirty_frames": dirty_frames,
                    "dirty_before_signal_frames": dirty_before_signal_frames,
                    "signal_before_or_at_dirty_frames": signal_before_or_at_dirty_frames,
                    "missing_signal_frames": total - signal_frames,
                    "missing_dirty_frames": total - dirty_frames,
                    "missing_refresh_frames": total - refresh_intervals.len(),
                    "cpu_work_over_refresh_frames": cpu_over_refresh_frames,
                },
                "missed": {
                    "work_definition": "FrameTiming::missed_refreshes(present_start)",
                    "interval_definition": "max(0, round(present_interval / refresh_interval) - 1)",
                    "work_eligible_frames": eligible_refresh_frames,
                    "work_missed_frames": work_missed_frames,
                    "work_missed_slots": work_missed_slots,
                    "work_missed_frame_ratio": work_ratio,
                    "interval_eligible_frames": interval_eligible,
                    "interval_over_refresh_frames": interval_over_refresh_frames,
                    "interval_missed_frames": interval_missed_frames,
                    "interval_missed_slots": interval_missed_slots,
                    "interval_missed_frame_ratio": interval_ratio,
                },
                "distributions": {
                    "frame_work_us": distribution(&frame_work),
                    "scene_build_us": distribution(&scene_build),
                    "scene_shape_us": distribution(&scene_shape),
                    "paint_us": distribution(&paint),
                    "indicator_sync_us": distribution(&indicator_sync),
                    "frame_interval_us": distribution(&frame_intervals),
                    "animation_interval_us": distribution(&animation_intervals),
                    "signal_interval_us": distribution(&signal_intervals),
                    "draw_duration_us": distribution(&draw_duration),
                    "present_duration_us": distribution(&present_duration),
                    "draw_to_present_start_us": distribution(&draw_to_present_start),
                    "work_start_to_present_start_us": distribution(&work_start_to_present_start),
                    "signal_to_draw_start_us": distribution(&signal_to_draw_start),
                    "dirty_to_draw_start_us": distribution(&dirty_to_draw_start),
                    "refresh_interval_us": distribution(&refresh_intervals),
                    "frame_interval_minus_work_us": distribution(&interval_minus_work),
                },
                "frame_samples": frame_rows,
            })
        }
    }

    impl Drop for PresentProbe {
        fn drop(&mut self) {
            if self.enabled {
                let _ = set_trace_enabled(false);
            }
        }
    }

    fn to_us(duration: Duration) -> f64 {
        duration.as_secs_f64() * 1_000_000.0
    }

    fn ratio(numerator: usize, denominator: usize) -> Option<f64> {
        (denominator > 0).then(|| numerator as f64 / denominator as f64)
    }

    fn distribution(values: &[f64]) -> serde_json::Value {
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        let count = sorted.len();
        let p50 = (count > 0).then(|| nearest_rank(&sorted, 0.50));
        let p95 = (count > 0).then(|| nearest_rank(&sorted, 0.95));
        let p99 = (count > 0).then(|| nearest_rank(&sorted, 0.99));
        let max = sorted.last().copied();
        let mean = (count > 0).then(|| sorted.iter().sum::<f64>() / count as f64);
        serde_json::json!({
            "count": count,
            "p50_us": p50,
            "p95_us": p95,
            "p99_us": p99,
            "max_us": max,
            "mean_us": mean,
        })
    }
}

impl Render for FullViewHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.first_frame_seen {
            self.first_frame_seen = true;
            cx.on_next_frame(window, |this, window, cx| {
                this.start_pan_sweep(window, cx);
                cx.notify();
            });
        }

        let mut sweep_done_now = false;
        if self.sweep.is_some() {
            sweep_done_now = self.advance_pan_sweep(cx);
        }
        if sweep_done_now {
            cx.on_next_frame(window, |this, _window, cx| {
                this.record_sweep_sample(cx);
                this.finish_pan_sweep(cx);
            });
        } else if self.sweep.is_some() {
            cx.on_next_frame(window, |this, _window, cx| {
                this.record_sweep_sample(cx);
                cx.notify();
            });
        }

        div().size_full().child(self.chart.clone())
    }
}

fn main() {
    let present_probe_requested = std::env::args().any(|arg| arg == "--present-probe");
    #[cfg(not(feature = "p17-present-probe"))]
    if present_probe_requested {
        eprintln!(
            "[p10-fullview] --present-probe requires building with --features p17-present-probe"
        );
        std::process::exit(2);
    }
    let Some(series) = build_series() else {
        std::process::exit(1);
    };
    application().run(move |cx| {
        let window_bounds = Bounds::centered(
            None,
            size(px(WINDOW_WIDTH as f32), px(WINDOW_HEIGHT as f32)),
            cx,
        );
        let series_for_window = series.clone();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(window_bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("KLineGP · p10_fullview_bench".into()),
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
                        Ok(()) => println!("[fullview-bench] seeded 7 overlays"),
                        Err(error) => eprintln!("[fullview-bench] seed failed: {error}"),
                    }
                });
                cx.new(|_cx| FullViewHost::new(chart, present_probe_requested))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
