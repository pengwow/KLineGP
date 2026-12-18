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
    last_observed_state: Option<ObservedState>,
    first_frame_seen: bool,
    sweep_samples: Vec<SweepSample>,
}

/// `--input-log` 比较的 View 状态快照。
type ObservedState = (
    u64,
    core::Viewport,
    bool,
    Option<core::CrosshairState>,
    core::Interaction,
);

impl BasicCandlesHost {
    fn new(
        chart: Entity<KLineChartView>,
        sweep_requested: bool,
        sweep_only: bool,
        crosshair_demo: bool,
        input_log: bool,
    ) -> Self {
        Self {
            chart,
            sweep: None,
            sweep_requested,
            sweep_only,
            crosshair_demo,
            input_log,
            last_observed_state: None,
            first_frame_seen: false,
            sweep_samples: Vec::new(),
        }
    }

    /// P3 截图演示：像真实指针悬停一样向 View 注入 core `MouseMove`，位置放在 plot 右下，
    /// 让 tooltip 触发贴边翻转；不进入 CUA、不依赖系统鼠标。
    fn inject_crosshair_demo(&mut self, cx: &mut Context<Self>) {
        let stats = self.chart.read(cx).frame_stats();
        let layout = core::MainChartLayout::from_available(core::Rect::new(
            0.0,
            0.0,
            stats.width,
            stats.height,
        ));
        if !layout.is_usable() {
            eprintln!(
                "[crosshair-demo] cannot inject: invalid first-frame layout {:.2}x{:.2}",
                stats.width, stats.height
            );
            return;
        }
        let pos = core::Point {
            x: layout.plot.left() + layout.plot.width * 0.90,
            y: layout.plot.top() + layout.plot.height * 0.86,
        };
        let (consumed, crosshair, interaction) = self.chart.update(cx, |view, cx| {
            let consumed =
                view.handle_input_event(core::InputEvent::MouseMove { pos, pressed: None }, cx);
            (consumed, view.state().crosshair(), view.interaction())
        });
        println!(
            "[crosshair-demo] injected pos=({:.2},{:.2}) consumed={consumed} crosshair={crosshair:?} interaction={interaction:?}",
            pos.x, pos.y
        );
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
            let (state, interaction) = {
                let view = self.chart.read(cx);
                (view.state().clone(), view.interaction())
            };
            let observed = (
                state.revision(),
                state.viewport(),
                state.auto_follow(),
                state.crosshair(),
                interaction,
            );
            if self.last_observed_state != Some(observed) {
                let viewport = state.viewport();
                println!(
                    "[p3-state] rev={} right={:.6} bar_width={:.6} right_padding_ratio={:.4} auto_follow={} crosshair={:?} interaction={:?}",
                    observed.0,
                    viewport.right,
                    viewport.bar_width,
                    viewport.right_padding_ratio,
                    observed.2,
                    observed.3,
                    observed.4,
                );
                self.last_observed_state = Some(observed);
            }
            // 持续拉取下一帧，使外部真实 OS 输入后的状态能及时出现在日志中。
            cx.on_next_frame(window, |_this, _window, cx| cx.notify());
        }

        div().size_full().child(self.chart.clone())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let zoom_check = args
        .iter()
        .any(|arg| arg == "--zoom-check" || arg == "--zoom-check-only");
    let zoom_check_only = args.iter().any(|arg| arg == "--zoom-check-only");
    let pan_sweep = args
        .iter()
        .any(|arg| arg == "--pan-sweep" || arg == "--pan-sweep-only");
    let pan_sweep_only = args.iter().any(|arg| arg == "--pan-sweep-only");
    let crosshair_demo = args.iter().any(|arg| arg == "--crosshair-demo");
    let input_log = args.iter().any(|arg| arg == "--input-log");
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
                    diagnostics: true,
                    ..Default::default()
                };
                // 显式演示 set_data 入口：先建空图，再设置 10 万根数据；首帧计时由 View 埋点。
                let empty = core::Series::new(DEMO_SYMBOL, core::Period::Min1);
                let chart = cx.new(|cx| KLineChartView::new(empty, config, core::Theme::dark(), cx));
                let set_data_started = Instant::now();
                chart.update(cx, |view, cx| view.set_data(series_for_window, cx));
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
    fn zoom_check_passes_all_frames() {
        let Some(series) = build_series() else {
            panic!("valid generated data");
        };
        assert!(run_zoom_check(&series));
    }
}
