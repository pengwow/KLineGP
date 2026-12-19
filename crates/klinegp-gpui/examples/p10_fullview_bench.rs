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
}

impl FullViewHost {
    fn new(chart: Entity<KLineChartView>) -> Self {
        Self {
            chart,
            sweep: None,
            first_frame_seen: false,
            sweep_samples: Vec::new(),
            min_visible_bars: usize::MAX,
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

    fn start_pan_sweep(&mut self, cx: &mut Context<Self>) {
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

impl Render for FullViewHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.first_frame_seen {
            self.first_frame_seen = true;
            cx.on_next_frame(window, |this, _window, cx| {
                this.start_pan_sweep(cx);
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
                cx.new(|_cx| FullViewHost::new(chart))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
