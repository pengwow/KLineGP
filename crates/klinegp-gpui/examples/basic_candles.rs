//! P2 `basic_candles` 示例：10 万根固定合成 1 分钟 K 线的主图。
//!
//! 本示例只负责演示数据生成与“宿主持有图表 Entity”的挂载方式；图表的布局、刻度、
//! 文本整形、Scene → GPUI 绘制都在 `klinegp-gpui` 生产适配层中完成。
//!
//! 运行：`cargo run --release -p klinegp-gpui --example basic_candles`。
//! 可选 `--zoom-check` 在打开窗口前离线逐帧扫描缩放范围并检查轴标签；
//! `--zoom-check-only` 只运行扫描后退出；`--pan-sweep` 在首帧后用程序化视口变化驱动 420 帧
//! 平移（只改 Viewport 入口，不进入 P3 交互状态机）以观测文本缓存命中率与帧预算，
//! `--pan-sweep-only` 在该扫描结束后退出。P3 新增 `--crosshair-demo`：首帧后向图表注入一次
//! core `InputEvent::MouseMove`（不依赖桌面指针），在绘图区右下显示十字光标、双轴气泡与翻转的
//! tooltip，供真实窗口截图验证。`--input-log` 在每帧渲染后打印 `ChartState` 的 revision、
//! viewport、auto_follow、crosshair 与 `Interaction`，供真实 OS 输入手测对照日志。

use std::time::Instant;

use gpui::{
    Bounds, Context, Entity, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_platform::application;
use klinegp_core as core;
use klinegp_gpui::{ChartConfig, KLineChartView};

// P5 real-OS 验收入口：`--loader-demo` 复用 loader_demo 的宿主与 DataLoader 演示，
// 这样在同一已授权 CUA 应用 `basic_candles` 内演示加载中/错误重试/恢复。
#[path = "loader_demo.rs"]
mod loader_demo;

// P6 真实 OS 验收入口：复用同一已授权 `basic_candles` 应用演示 Overlay 画线。
#[path = "p6_overlay_demo.rs"]
mod p6_overlay_demo;

const SEED: u64 = 0x4B4C_494E_4547_5000;
const N_BARS: usize = 100_000;
const DEMO_SYMBOL: &str = "KLINE-DEMO";
const WINDOW_WIDTH: f64 = 1280.0;
const WINDOW_HEIGHT: f64 = 720.0;
const PAN_SWEEP_FRAMES: u32 = 420;
const PAN_SWEEP_DX: f64 = 3.0;

/// 与 P0 规格一致的 SplitMix64 确定性随机源。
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
        (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
    }
}

/// 按设计规格与 P0 相同的公式生成固定映射的 100,000 根 1 分钟 bar。
fn generate_bars() -> Vec<core::Bar> {
    let mut rng = SplitMix64::new(SEED);
    let start_ts: i64 = 1_704_067_200_000;
    let mut bars = Vec::with_capacity(N_BARS);
    let mut prev_close = 100.0_f64;
    for i in 0..N_BARS {
        let u1 = rng.next_unit();
        let u2 = rng.next_unit();
        let u3 = rng.next_unit();
        let u4 = rng.next_unit();
        let open = if i == 0 { 100.0 } else { prev_close };
        let close = open * (1.0 + (u1 - 0.5) * 0.01);
        let high = open.max(close) * (1.0 + u2 * 0.002);
        let low = open.min(close) * (1.0 - u3 * 0.002);
        let volume = 1000.0 + u4 * 9000.0;
        prev_close = close;
        bars.push(core::Bar {
            ts: start_ts + i as i64 * 60_000,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    bars
}

/// P8 `--frame-bench` 的 7 个 Overlay：锚点取末尾约 400 根 bar 内不同区间，覆盖
/// 平移扫描全程中每一类工具的可见/裁剪与绘制路径。
fn frame_bench_overlays(series: &core::Series) -> Vec<core::Overlay> {
    let anchor = |index: usize, offset: f64| -> Option<core::DataPoint> {
        let bar = series.get(index)?;
        Some(core::DataPoint {
            time_ms: bar.ts as f64,
            price: bar.close + offset,
        })
    };
    #[expect(clippy::type_complexity)]
    let spec: [(u32, core::OverlayKind, usize, f64, usize, f64, u8, bool); 7] = [
        (
            1,
            core::OverlayKind::TrendLine,
            N_BARS - 380,
            -0.3,
            N_BARS - 20,
            0.4,
            0,
            false,
        ),
        (
            2,
            core::OverlayKind::Ray,
            N_BARS - 360,
            0.1,
            N_BARS - 220,
            -0.2,
            1,
            true,
        ),
        (
            3,
            core::OverlayKind::HorizontalLine,
            N_BARS - 300,
            0.3,
            0,
            0.0,
            2,
            false,
        ),
        (
            4,
            core::OverlayKind::VerticalLine,
            N_BARS - 260,
            0.0,
            0,
            0.0,
            3,
            true,
        ),
        (
            5,
            core::OverlayKind::Rect,
            N_BARS - 350,
            -0.6,
            N_BARS - 120,
            0.6,
            4,
            false,
        ),
        (
            6,
            core::OverlayKind::Fibonacci,
            N_BARS - 330,
            -0.5,
            N_BARS - 80,
            0.5,
            5,
            false,
        ),
        (
            7,
            core::OverlayKind::FibRetracement,
            N_BARS - 340,
            0.5,
            N_BARS - 90,
            -0.5,
            6,
            true,
        ),
    ];
    let mut overlays = Vec::with_capacity(spec.len());
    for (id, kind, i0, off0, i1, off1, color_index, dashed) in spec {
        let anchors: Vec<core::DataPoint> = if kind.anchor_count() == 1 {
            anchor(i0, off0).into_iter().collect()
        } else {
            match (anchor(i0, off0), anchor(i1, off1)) {
                (Some(first), Some(second)) => vec![first, second],
                _ => continue,
            }
        };
        let Ok(mut overlay) = core::Overlay::new(core::OverlayId(id), kind, anchors) else {
            continue;
        };
        overlay.style = core::OverlayStyle {
            color: core::OverlayColor::Palette(color_index),
            line_width: 1.5,
            line_style: if dashed {
                core::OverlayLineStyle::Dashed
            } else {
                core::OverlayLineStyle::Solid
            },
            fill: true,
            show_labels: true,
        };
        overlays.push(overlay);
    }
    overlays
}

/// 真实窗口门禁的固定机器标识；由 scripts/frame_gate.sh 导出，直接运行时回退为 OS/架构。
fn frame_bench_machine() -> String {
    std::env::var("KLINE_GP_FRAME_BENCH_MACHINE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| format!("{} {}", std::env::consts::OS, std::env::consts::ARCH))
}

fn build_series() -> Option<core::Series> {
    let bars = generate_bars();
    match core::Series::from_closed(DEMO_SYMBOL, core::Period::Min1, bars) {
        Ok(series) => {
            println!(
                "[basic_candles] generated {} deterministic bars; revision={} last_close={:.6}",
                series.len(),
                series.revision(),
                series.last().map_or(f64::NAN, |bar| bar.close)
            );
            Some(series)
        }
        Err(error) => {
            eprintln!("[basic_candles] failed to build series: {error}");
            None
        }
    }
}

/// 仅根据字符数给出的保守标签宽度上界（逻辑 px），用于逐帧溢出检查。
fn estimated_label_width(label: &str, font_size: f64) -> f64 {
    label.chars().count() as f64 * font_size * 0.62
}

/// 在离线 zoom sweep 中用与 View 相同的 core 纯函数逐帧检查轴标签。
/// 返回是否全部帧通过；不创建窗口、不修改任何状态。
fn run_zoom_check(series: &core::Series) -> bool {
    let layout = core::MainChartLayout::from_available(core::Rect::new(
        0.0,
        0.0,
        WINDOW_WIDTH,
        WINDOW_HEIGHT,
    ));
    if !layout.is_usable() {
        println!("[p2-check] zoom frames=0 pass=false reason=unusable-layout");
        return false;
    }
    let plot = layout.plot;
    let anchor_x = plot.left() + plot.width * 0.55;
    let template = core::PriceScale {
        reverse: false,
        mode: core::PriceScaleMode::Linear,
        min: 0.0,
        max: 1.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let mut vp = core::clamp_viewport(
        core::Viewport {
            right: core::auto_follow_right(series.len(), 8.0, plot.width, 0.08),
            bar_width: 8.0,
            right_padding_ratio: 0.08,
        },
        series.len(),
        plot.width,
    );
    // (起始 bar_width, 目标 bar_width, 帧数)。先缩小到 Line 区，再放大到 Full，最后回到初值。
    let phases = [
        (8.0_f64, 0.2_f64, 180_u32),
        (0.2, 40.0, 240),
        (40.0, 8.0, 180),
    ];
    let mut frames = 0_u64;
    let mut price_overlaps = 0_u64;
    let mut time_overlaps = 0_u64;
    let mut price_overflow = 0_u64;
    let mut time_overflow = 0_u64;
    let mut price_ticks_total = 0_u64;
    let mut time_ticks_total = 0_u64;
    for (from, to, steps) in phases {
        for step in 0..=steps {
            let t = f64::from(step) / f64::from(steps);
            let target_bw = from * (to / from).powf(t);
            let factor = target_bw / vp.bar_width;
            vp = core::zoom_at(&vp, anchor_x, factor, plot);
            vp = core::clamp_viewport(vp, series.len(), plot.width);
            let range = core::visible_range(&vp, plot, series.len());
            let scale = core::autoscale_price(series, range, &template, &[]).scale;
            let prices = core::price_ticks(&scale, plot, core::MIN_PRICE_LABEL_SPACING);
            let times = core::time_ticks(series, &vp, plot, core::MIN_TIME_LABEL_SPACING);
            frames += 1;
            price_ticks_total += prices.len() as u64;
            time_ticks_total += times.len() as u64;
            for pair in prices.windows(2) {
                if pair[1].y - pair[0].y < core::MIN_PRICE_LABEL_SPACING - 1e-6 {
                    price_overlaps += 1;
                }
            }
            for tick in &prices {
                if tick.y < plot.top() || tick.y > plot.bottom() {
                    price_overflow += 1;
                }
            }
            for pair in times.windows(2) {
                if pair[1].x - pair[0].x < core::MIN_TIME_LABEL_SPACING - 1e-6 {
                    time_overlaps += 1;
                }
            }
            for tick in &times {
                let half = estimated_label_width(&tick.label, core::AXIS_LABEL_FONT_SIZE) / 2.0;
                if tick.x - half < plot.left() || tick.x + half > plot.right() {
                    time_overflow += 1;
                }
            }
        }
    }
    let overlaps = price_overlaps + time_overlaps;
    let overflow = price_overflow + time_overflow;
    let pass = overlaps == 0 && overflow == 0;
    println!(
        "[p2-check] zoom frames={frames} price_overlaps={price_overlaps} time_overlaps={time_overlaps} price_overflow={price_overflow} time_overflow={time_overflow} price_ticks={price_ticks_total} time_ticks={time_ticks_total} pass={pass}",
    );
    pass
}

#[derive(Clone, Copy, Debug)]
struct SweepSample {
    frame_work_us: f64,
    scene_build_us: f64,
    paint_us: f64,
}

struct PanSweep {
    frame: u32,
    total: u32,
    viewport: core::Viewport,
    plot_width: f64,
}

/// 示例宿主的根视图：只把 `Entity<KLineChartView>` 作为子视图挂入，不自建图表窗口。
///
/// `--pan-sweep` 启用一个只存在于示例中的帧驱动程序化平移：首帧完成后逐帧调用
/// `KLineChartView::set_viewport`（等价于拖动的 `right -= dx / bar_width` 后 clamp），
/// 用来观测真正 prepaint/text cache 路径的 420 帧样本；它不是 P3 的交互状态机。
struct BasicCandlesHost {
    chart: Entity<KLineChartView>,
    sweep: Option<PanSweep>,
    sweep_requested: bool,
    sweep_only: bool,
    crosshair_demo: bool,
    input_log: bool,
    p4_demo: bool,
    p4_toggle_demo: bool,
    last_observed_state: Option<ObservedState>,
    first_frame_seen: bool,
    sweep_samples: Vec<SweepSample>,
}

/// `--input-log` 比较的 View 状态快照（P3 字段 + P4 布局/指标可观测字段）。
type ObservedState = (
    u64,
    core::Viewport,
    bool,
    Option<core::CrosshairState>,
    core::Interaction,
    usize,
    Vec<f64>,
    Vec<f64>,
    u64,
    u64,
);

impl BasicCandlesHost {
    fn new(
        chart: Entity<KLineChartView>,
        sweep_requested: bool,
        sweep_only: bool,
        crosshair_demo: bool,
        input_log: bool,
        p4_demo: bool,
        p4_toggle_demo: bool,
    ) -> Self {
        Self {
            chart,
            sweep: None,
            sweep_requested,
            sweep_only,
            crosshair_demo,
            input_log,
            p4_demo,
            p4_toggle_demo,
            last_observed_state: None,
            first_frame_seen: false,
            sweep_samples: Vec::new(),
        }
    }

    /// P3/P4 截图演示：像真实指针悬停一样向 View 注入 core `MouseMove`，位置放在**主图**
    /// plot 右下，让 tooltip 触发贴边翻转；不进入 CUA、不依赖系统鼠标。
    ///
    /// P4 默认布局是 4 pane，因此这里从 View 的已求解布局取主图 plot（而不是按整窗
    /// `MainChartLayout` 推算，否则会注入到副图）。
    fn inject_crosshair_demo(&mut self, cx: &mut Context<Self>) {
        let stats = self.chart.read(cx).frame_stats();
        let solved = self.chart.read(cx).solved_layout();
        let main_plot = solved
            .as_ref()
            .and_then(|layout| layout.panes.first())
            .map(|pane| pane.plot);
        let Some(plot) = main_plot.filter(|plot| plot.is_valid()) else {
            eprintln!(
                "[crosshair-demo] cannot inject: invalid first-frame layout {:.2}x{:.2}",
                stats.width, stats.height
            );
            return;
        };
        let pos = core::Point {
            x: plot.left() + plot.width * 0.90,
            y: plot.top() + plot.height * 0.86,
        };
        let (consumed, crosshair, interaction) = self.chart.update(cx, |view, cx| {
            let consumed =
                view.handle_input_event(core::InputEvent::MouseMove { pos, pressed: None }, cx);
            (consumed, view.state().crosshair(), view.interaction())
        });
        println!(
            "[crosshair-demo] injected pos=({:.2},{:.2}) main_plot=({:.2},{:.2},{:.2},{:.2}) consumed={consumed} crosshair={crosshair:?} interaction={interaction:?}",
            pos.x, pos.y, plot.x, plot.y, plot.width, plot.height
        );
    }

    /// P4 截图演示（程序化注入，不是 OS 手测）：打开 MACD 参数弹窗。
    fn inject_p4_dialog_demo(&mut self, cx: &mut Context<Self>) {
        let opened = self.chart.update(cx, |view, cx| {
            view.open_param_dialog(core::IndicatorId(3), cx)
        });
        let title = self
            .chart
            .read(cx)
            .param_dialog()
            .map(core::ParamDialog::title);
        println!("[p4-demo] opened_param_dialog opened={opened} title={title:?}");
    }

    /// P4 截图演示（程序化注入）：隐藏主图 MA(20) 这一条线（不重算指标）。
    fn inject_p4_toggle_demo(&mut self, cx: &mut Context<Self>) {
        let changed = self.chart.update(cx, |view, cx| {
            view.toggle_indicator_output(core::IndicatorId(0), 0, cx)
        });
        let visible = self
            .chart
            .read(cx)
            .indicators()
            .is_visible(core::IndicatorId(0), 0);
        println!("[p4-toggle-demo] toggled={changed} ma20_visible={visible}");
    }

    fn start_pan_sweep(&mut self, cx: &mut Context<Self>) {
        let stats = self.chart.read(cx).frame_stats();
        let plot_width = stats.width - core::DEFAULT_PRICE_AXIS_WIDTH;
        if !plot_width.is_finite() || plot_width <= 0.0 {
            eprintln!(
                "[pan-sweep] cannot start: invalid first-frame width {:.2}",
                stats.width
            );
            return;
        }
        let right = core::auto_follow_right(
            N_BARS,
            core::DEFAULT_BAR_WIDTH,
            plot_width,
            core::DEFAULT_RIGHT_PADDING_RATIO,
        );
        let viewport = core::clamp_viewport(
            core::Viewport {
                right,
                bar_width: core::DEFAULT_BAR_WIDTH,
                right_padding_ratio: core::DEFAULT_RIGHT_PADDING_RATIO,
            },
            N_BARS,
            plot_width,
        );
        self.sweep = Some(PanSweep {
            frame: 0,
            total: PAN_SWEEP_FRAMES,
            viewport,
            plot_width,
        });
        self.sweep_samples.clear();
    }

    /// 推进一格拖动等价平移并应用到 View；返回是否已完成全部样本帧。
    fn advance_pan_sweep(&mut self, cx: &mut Context<Self>) -> bool {
        let (next, done) = {
            let Some(sweep) = self.sweep.as_mut() else {
                return false;
            };
            if sweep.frame >= sweep.total {
                return true;
            }
            // 右拖内容跟手：right -= dx / bar_width，随后由 core 统一 clamp。
            let next = core::clamp_viewport(
                core::Viewport {
                    right: sweep.viewport.right - PAN_SWEEP_DX / sweep.viewport.bar_width,
                    ..sweep.viewport
                },
                N_BARS,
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
        let stats = self.chart.read(cx).frame_stats();
        self.sweep_samples.push(SweepSample {
            frame_work_us: stats.frame_work_us,
            scene_build_us: stats.scene_build_us,
            paint_us: stats.paint_us,
        });
    }

    fn finish_pan_sweep(&mut self, cx: &mut Context<Self>) {
        let stats = self.chart.read(cx).frame_stats();
        let cache = stats.text_cache;
        let samples = self.sweep_samples.len();
        let mut work: Vec<f64> = self.sweep_samples.iter().map(|s| s.frame_work_us).collect();
        let mut build: Vec<f64> = self
            .sweep_samples
            .iter()
            .map(|s| s.scene_build_us)
            .collect();
        let mut paint: Vec<f64> = self.sweep_samples.iter().map(|s| s.paint_us).collect();
        work.sort_by(f64::total_cmp);
        build.sort_by(f64::total_cmp);
        paint.sort_by(f64::total_cmp);
        let p95_work = nearest_rank(&work, 0.95);
        let p95_build = nearest_rank(&build, 0.95);
        let p95_paint = nearest_rank(&paint, 0.95);
        let p50_work = nearest_rank(&work, 0.50);
        let p99_work = nearest_rank(&work, 0.99);
        let max_work = work.last().copied().unwrap_or(0.0);
        let mean_work = if samples == 0 {
            0.0
        } else {
            work.iter().sum::<f64>() / samples as f64
        };
        let pass = samples == PAN_SWEEP_FRAMES as usize
            && p95_work <= 16_700.0
            && cache.hit_rate >= 0.95
            && stats.axis_overlaps == 0
            && stats.axis_overflows == 0
            && stats.paint.skipped_total() == 0;
        println!(
            "[pan-sweep] frames={samples} frame_index={} p95_frame_work_us={p95_work:.1} p95_scene_build_us={p95_build:.1} p95_paint_us={p95_paint:.1} text_cache_hits={} text_cache_misses={} text_cache_evictions={} text_cache_hit_rate={:.4} price_ticks={} time_ticks={} axis_overlaps={} axis_overflows={} skipped_total={} threshold_work_us=16700 threshold_hit_rate=0.9500 pass={pass}",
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
        );
        // P8 机器可读结果：scripts/frame_gate.sh 解析这一行；字段/口径写入 docs/benchmark.md。
        let machine = frame_bench_machine();
        let report = serde_json::json!({
            "schema": "klinegp.frame_bench.v1",
            "metric": "frame_work_us",
            "unit": "us",
            "machine": machine,
            "frames": samples,
            "bars": N_BARS,
            "panes": stats.pane_count,
            "indicators": stats.indicator_count,
            "overlays": self.chart.read(cx).overlays().len(),
            "pan_frames": PAN_SWEEP_FRAMES,
            "pan_dx_px": PAN_SWEEP_DX,
            "width": stats.width,
            "height": stats.height,
            "scale_factor": stats.scale_factor,
            "p50_us": p50_work,
            "p95_us": p95_work,
            "p99_us": p99_work,
            "max_us": max_work,
            "mean_us": mean_work,
            "p95_scene_build_us": p95_build,
            "p95_paint_us": p95_paint,
            "text_cache_hit_rate": cache.hit_rate,
            "text_cache_misses": cache.misses,
            "axis_overlaps": stats.axis_overlaps,
            "axis_overflows": stats.axis_overflows,
            "skipped_total": stats.paint.skipped_total(),
            "frame_work_budget_us": 16_700.0,
            "pass": pass,
        });
        println!(
            "FRAME_BENCH_JSON {}",
            serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_owned())
        );
        if self.sweep_only {
            cx.quit();
        }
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

impl Render for BasicCandlesHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.first_frame_seen {
            self.first_frame_seen = true;
            if self.sweep_requested {
                // 首帧完成后再开始扫描，保证启动计时不被扫描干扰。
                cx.on_next_frame(window, |this, _window, cx| {
                    this.start_pan_sweep(cx);
                    cx.notify();
                });
            } else if self.crosshair_demo {
                // 首帧 paint 已记录真实 scene-local 尺寸；下一帧注入悬停位置。
                cx.on_next_frame(window, |this, _window, cx| {
                    this.inject_crosshair_demo(cx);
                });
            } else if self.p4_demo {
                // 首帧已缓存 solved layout / legend 命中区；下一帧程序化打开 MACD 参数弹窗。
                cx.on_next_frame(window, |this, _window, cx| {
                    this.inject_p4_dialog_demo(cx);
                });
            } else if self.p4_toggle_demo {
                cx.on_next_frame(window, |this, _window, cx| {
                    this.inject_p4_toggle_demo(cx);
                });
            }
        }

        let mut sweep_done_now = false;
        if self.sweep.is_some() {
            sweep_done_now = self.advance_pan_sweep(cx);
        }
        if sweep_done_now {
            // 当前帧还会绘制最后一个扫描视口；等 paint 完成再采样并汇报。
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

        if self.input_log {
            let (state, interaction, ratios, heights, visible_mask, pane_count, indicator_revision) = {
                let view = self.chart.read(cx);
                let state = view.state().clone();
                let ratios: Vec<f64> = view
                    .layout()
                    .panes
                    .iter()
                    .map(|pane| pane.height_ratio)
                    .collect();
                let heights: Vec<f64> = view
                    .solved_layout()
                    .map(|layout| layout.panes.iter().map(|pane| pane.outer.height).collect())
                    .unwrap_or_default();
                let mut mask = 0u64;
                let mut bit = 0u32;
                for entry in view.indicators().entries() {
                    for &visible in entry.visible() {
                        if visible && bit < 64 {
                            mask |= 1u64 << bit;
                        }
                        bit += 1;
                    }
                }
                (
                    state,
                    view.interaction(),
                    ratios,
                    heights,
                    mask,
                    view.frame_stats().pane_count,
                    view.indicators().revision(),
                )
            };
            let observed = (
                state.revision(),
                state.viewport(),
                state.auto_follow(),
                state.crosshair(),
                interaction,
                pane_count,
                ratios.clone(),
                heights.clone(),
                visible_mask,
                indicator_revision,
            );
            if self.last_observed_state.as_ref() != Some(&observed) {
                let viewport = state.viewport();
                println!(
                    "[p3-state] rev={} right={:.6} bar_width={:.6} right_padding_ratio={:.4} auto_follow={} crosshair={:?} interaction={:?} pane_count={} pane_ratios={:?} pane_heights={:?} indicator_visible_mask={:x} indicator_revision={}",
                    observed.0,
                    viewport.right,
                    viewport.bar_width,
                    viewport.right_padding_ratio,
                    observed.2,
                    observed.3,
                    observed.4,
                    pane_count,
                    ratios,
                    heights,
                    visible_mask,
                    indicator_revision,
                );
                self.last_observed_state = Some(observed);
            }
            // 持续拉取下一帧，使外部真实 OS 输入后的状态能及时出现在日志中。
            cx.on_next_frame(window, |_this, _window, cx| cx.notify());
        }

        div().size_full().child(self.chart.clone())
    }
}

/// `--indicator-bench` 的 forming 更新次数。
const INDICATOR_BENCH_UPDATES: usize = 500;

/// 指标尾重算实测（不打开窗口）：
///
/// - 用示例同一生成器构造 99,999 根 closed + 1 根 forming 的 Series；
/// - 默认 5 个指标（MA20、MA60、VOL、MACD、RSI6/12/24）首次 sync 全量 100k 作为参考；
/// - 之后 500 次“同一根 forming 更新”，每次只做 committed.snapshot() + forming step（O(1)），
///   打印 p50 / p95 / max / mean（µs）、阈值 2000µs 与是否通过；
/// - 最后把运行时输出与各指标 recompute_all（独立全量算法）逐点对拍，要求 NaN 位置一致、
///   有限值 abs 误差 < 1e-9。
fn run_indicator_bench() -> bool {
    let bars = generate_bars();
    let Some(last_bar) = bars.last().copied() else {
        eprintln!("[indicator-bench] no bars generated");
        return false;
    };
    let closed_count = N_BARS - 1;
    let mut series = match core::Series::from_closed(
        DEMO_SYMBOL,
        core::Period::Min1,
        bars[..closed_count].iter().copied(),
    ) {
        Ok(series) => series,
        Err(error) => {
            eprintln!("[indicator-bench] failed to build closed series: {error}");
            return false;
        }
    };
    let start_tick = core::Tick {
        ts: last_bar.ts,
        price: last_bar.open,
        volume_delta: last_bar.volume * 0.1,
    };
    if let Err(error) = series.apply_tick(start_tick) {
        eprintln!("[indicator-bench] failed to start forming bar: {error}");
        return false;
    }
    let mut set = core::IndicatorSet::from_bindings(&core::default_analysis_indicators());
    let first_started = Instant::now();
    let first_stats = set.sync_all(&series);
    let first_sync_us = first_started.elapsed().as_secs_f64() * 1_000_000.0;
    println!(
        "[indicator-bench] indicators={} first_sync_us={first_sync_us:.1} first_stats={first_stats:?} closed={} forming={} len={}",
        set.len(),
        series.len_closed(),
        series.forming().is_some(),
        series.len(),
    );
    let mut times_us: Vec<f64> = Vec::with_capacity(INDICATOR_BENCH_UPDATES);
    let mut states_ok = true;
    for i in 0..INDICATOR_BENCH_UPDATES {
        let phase = i as f64 * 0.11;
        let amplitude = (last_bar.high - last_bar.low).max(0.05);
        let price = last_bar.close + amplitude * 0.35 * phase.sin();
        let tick = core::Tick {
            ts: last_bar.ts,
            price,
            volume_delta: 0.5,
        };
        match series.apply_tick(tick) {
            Ok(core::TickOutcome::UpdatedForming) => {}
            other => {
                eprintln!("[indicator-bench] unexpected tick outcome at {i}: {other:?}");
                states_ok = false;
                break;
            }
        }
        let started = Instant::now();
        let stats = set.sync_all(&series);
        let elapsed = started.elapsed().as_secs_f64() * 1_000_000.0;
        if !stats.forming_recomputed || stats.appended_closed != 0 || stats.rebuilt {
            eprintln!("[indicator-bench] unexpected sync stats at {i}: {stats:?}");
            states_ok = false;
            break;
        }
        times_us.push(elapsed);
    }

    // 运行时输出（closed + forming）与独立全量参考实现逐点对拍。
    let mut max_abs_diff = 0.0_f64;
    let mut nan_mismatch = 0usize;
    let mut compared_points = 0usize;
    for entry in set.entries() {
        let Some(key) = entry.builtin_key().cloned() else {
            continue;
        };
        let Some(indicator) = core::create_indicator(&key) else {
            eprintln!("[indicator-bench] create_indicator failed for {key:?}");
            nan_mismatch += 1;
            continue;
        };
        let expected = indicator.recompute_all(&series);
        for output in 0..entry.outputs().len() {
            let actual = entry.values(output).unwrap_or(&[]);
            let reference = expected.get(output).map(Vec::as_slice).unwrap_or(&[]);
            if actual.len() != reference.len() {
                nan_mismatch += 1;
                continue;
            }
            for (a, b) in actual.iter().zip(reference.iter()) {
                compared_points += 1;
                match (a.is_finite(), b.is_finite()) {
                    (true, true) => {
                        let diff = (a - b).abs();
                        if diff > max_abs_diff {
                            max_abs_diff = diff;
                        }
                    }
                    (false, false) => {}
                    (_, _) => nan_mismatch += 1,
                }
            }
        }
    }

    let samples = times_us.len();
    let mean_us = if samples == 0 {
        0.0
    } else {
        times_us.iter().sum::<f64>() / samples as f64
    };
    let mut sorted = times_us;
    sorted.sort_by(f64::total_cmp);
    let p50_us = nearest_rank(&sorted, 0.50);
    let p95_us = nearest_rank(&sorted, 0.95);
    let max_us = sorted.last().copied().unwrap_or(0.0);
    let match_pass = nan_mismatch == 0 && compared_points > 0 && max_abs_diff < 1e-9;
    let pass = states_ok && samples == INDICATOR_BENCH_UPDATES && max_us < 2000.0 && match_pass;
    println!(
        "[indicator-bench] updates={samples} indicators={} mean_us={mean_us:.2} p50_us={p50_us:.2} p95_us={p95_us:.2} max_us={max_us:.2} threshold_us=2000.0 compared_points={compared_points} max_abs_diff={max_abs_diff:.3e} nan_mismatch={nan_mismatch} match_pass={match_pass} pass={pass}",
        set.len(),
    );
    pass
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args
        .iter()
        .any(|arg| arg == "--p6-demo" || arg == "--p7-demo")
    {
        p6_overlay_demo::main();
        return;
    }
    if args.iter().any(|arg| arg == "--loader-demo") {
        loader_demo::main();
        return;
    }
    let zoom_check = args
        .iter()
        .any(|arg| arg == "--zoom-check" || arg == "--zoom-check-only");
    let zoom_check_only = args.iter().any(|arg| arg == "--zoom-check-only");
    let frame_bench = args.iter().any(|arg| arg == "--frame-bench");
    let pan_sweep = args
        .iter()
        .any(|arg| arg == "--pan-sweep" || arg == "--pan-sweep-only")
        || frame_bench;
    let pan_sweep_only = args.iter().any(|arg| arg == "--pan-sweep-only") || frame_bench;
    let crosshair_demo = args.iter().any(|arg| arg == "--crosshair-demo");
    let input_log = args.iter().any(|arg| arg == "--input-log");
    let p4_demo = args.iter().any(|arg| arg == "--p4-demo");
    let p4_toggle_demo = args.iter().any(|arg| arg == "--p4-toggle-demo");
    let indicator_bench = args.iter().any(|arg| arg == "--indicator-bench");
    if indicator_bench {
        let pass = run_indicator_bench();
        std::process::exit(if pass { 0 } else { 3 });
    }
    let Some(series) = build_series() else {
        std::process::exit(1);
    };

    if zoom_check {
        let check_pass = run_zoom_check(&series);
        if zoom_check_only {
            std::process::exit(if check_pass { 0 } else { 2 });
        }
    }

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
                    title: Some("KLineGP · basic_candles".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| {
                let config = ChartConfig {
                    // 基准模式不打印诊断行，避免控制台 I/O 干扰毫秒级帧统计。
                    diagnostics: !frame_bench,
                    ..Default::default()
                };
                // 显式演示 set_data 入口：先建空图，再设置 10 万根数据；首帧计时由 View 埋点。
                let frame_overlays = if frame_bench {
                    frame_bench_overlays(&series_for_window)
                } else {
                    Vec::new()
                };
                let seeded_overlay_count = frame_overlays.len();
                let empty = core::Series::new(DEMO_SYMBOL, core::Period::Min1);
                let chart = cx.new(|cx| KLineChartView::new(empty, config, core::Theme::dark(), cx));
                let set_data_started = Instant::now();
                chart.update(cx, |view, cx| {
                    view.set_data(series_for_window, cx);
                    if !frame_overlays.is_empty() {
                        match view.replace_overlays(frame_overlays, cx) {
                            Ok(()) => {
                                println!("[frame-bench] seeded {seeded_overlay_count} overlays")
                            }
                            Err(error) => eprintln!("[frame-bench] seed failed: {error}"),
                        }
                    }
                });
                println!(
                    "[basic_candles] set_data called at elapsed={:?}; first-frame timing is reported by the view",
                    set_data_started.elapsed()
                );
                cx.new(|_cx| {
                    BasicCandlesHost::new(
                        chart,
                        pan_sweep,
                        pan_sweep_only,
                        crosshair_demo,
                        input_log,
                        p4_demo,
                        p4_toggle_demo,
                    )
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix_matches_reference_and_generates_valid_series() {
        let mut rng = SplitMix64::new(SEED);
        assert_eq!(rng.next_u64(), 0xF275_A7F7_08E2_1DDF_u64);
        let series = build_series().unwrap_or_else(|| panic!("valid generated data"));
        assert_eq!(series.len(), N_BARS);
        let first = series.get(0).unwrap_or_else(|| panic!("first bar"));
        assert_eq!(first.ts, 1_704_067_200_000);
        assert_eq!(first.open, 100.0);
        let last = series.get(N_BARS - 1).unwrap_or_else(|| panic!("last bar"));
        assert_eq!(last.ts, 1_710_067_140_000);
    }

    #[test]
    fn frame_bench_overlays_cover_all_seven_tools() {
        let Some(series) = build_series() else {
            panic!("valid generated data");
        };
        let overlays = frame_bench_overlays(&series);
        assert_eq!(overlays.len(), 7);
        // 默认 workload 仍只覆盖旧七种；新六种不进入 P7/P8/P10 基线样本。
        for kind in [
            core::OverlayKind::TrendLine,
            core::OverlayKind::Ray,
            core::OverlayKind::HorizontalLine,
            core::OverlayKind::VerticalLine,
            core::OverlayKind::Rect,
            core::OverlayKind::Fibonacci,
            core::OverlayKind::FibRetracement,
        ] {
            assert!(
                overlays.iter().any(|overlay| overlay.kind == kind),
                "missing {kind:?}"
            );
        }
        assert!(overlays.iter().all(|overlay| overlay.validate().is_ok()));
        assert!(overlays.iter().all(|overlay| overlay.visible));
    }

    #[test]
    fn zoom_check_passes_all_frames() {
        let Some(series) = build_series() else {
            panic!("valid generated data");
        };
        assert!(run_zoom_check(&series));
    }
}
