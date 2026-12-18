//! P5 `realtime_feed` 示例：release 窗口内以 100 tick/s 模拟 60 秒实时行情推送。
//!
//! 用法：`cargo run --release -p klinegp-gpui --example realtime_feed -- [--duration-secs 60] [--ticks-per-sec 100]`
//!
//! 初始加载 5,000 根合成 1 分钟 closed bar；随后每 16.667 ms 由 GPUI 后台执行器 timer 唤醒一次，
//! 按墙钟 elapsed 计算到期 tick，逐个调用 `KLineChartView::push_tick`（只置 core `DirtyFlag`，不直接
//! notify），再由宿主的 `cx.notify()` 触发至多一帧绘制。绘制帧在 prepaint 消费 dirty、增量同步指标、
//! 必要时重建 Scene。结束时输出帧耗时 P50/P95/P99/最大、指标重算耗时分布、tick 分类统计与通过判定。
//!
//! 每 500 个计划内 tick 之后额外注入一个上一桶的过期 tick（时间早于当前 forming），用于验证乱序/重复
//! tick 被 `Series::apply_tick` 丢弃、不产生可观察更新；注入数单独统计，不计入计划 tick 速率。

use std::time::{Duration, Instant};

use gpui::{
    Bounds, Context, Entity, Render, Task, Window, WindowBounds, WindowOptions, div, prelude::*,
    px, size,
};
use gpui_platform::application;
use klinegp_core as core;
use klinegp_gpui::{ChartConfig, KLineChartView};

const SEED: u64 = 0x4B4C_494E_4550_5035;
const INITIAL_BARS: usize = 5_000;
const FIRST_TS: i64 = 1_704_067_200_000;
const BAR_MS: i64 = 60_000;
const SYMBOL: &str = "KLINE-FEED";
const WINDOW_WIDTH: f64 = 1280.0;
const WINDOW_HEIGHT: f64 = 720.0;
const FRAME_INTERVAL: Duration = Duration::from_micros(16_667);
const STALE_INJECT_EVERY: u64 = 500;
const FRAME_WORK_THRESHOLD_US: f64 = 18_000.0;

/// 与 P0/P2/P4 一致的 SplitMix64 确定性随机源。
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

/// 按与 basic_candles 相同的公式生成 `INITIAL_BARS` 根合法 closed bar。
fn generate_initial_bars() -> Vec<core::Bar> {
    let mut rng = SplitMix64::new(SEED);
    let mut bars = Vec::with_capacity(INITIAL_BARS);
    let mut prev_close = 100.0_f64;
    for i in 0..INITIAL_BARS {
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
            ts: FIRST_TS + i as i64 * BAR_MS,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    bars
}

fn build_initial_series() -> Option<core::Series> {
    let bars = generate_initial_bars();
    match core::Series::from_closed(SYMBOL, core::Period::Min1, bars) {
        Ok(series) => Some(series),
        Err(error) => {
            eprintln!("[realtime-feed] failed to build initial series: {error}");
            None
        }
    }
}

/// 第 `index` 个计划内 tick 的桶起始时间：每秒完成一个 1 分钟桶，桶序号从 1 开始（0 桶是初始最后 closed）。
fn tick_ts(last_closed_ts: i64, index: u64, ticks_per_sec: u64) -> i64 {
    let rate = ticks_per_sec.max(1);
    let bucket = index / rate;
    last_closed_ts.saturating_add((bucket as i64 + 1).saturating_mul(BAR_MS))
}

/// nearest-rank 百分位；空切片返回 0.0。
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

#[derive(Clone, Copy, Debug)]
struct FrameSample {
    work_us: f64,
    sync_us: f64,
    paint_us: f64,
    scene_build_us: f64,
    dirty_consumed: bool,
    realtime_updates: usize,
}

struct RealtimeHost {
    chart: Entity<KLineChartView>,
    ticks_per_sec: u64,
    duration_secs: u64,
    scheduled_total: u64,
    emitted_scheduled: u64,
    stale_injected: u64,
    stale_dropped: u64,
    applied: u64,
    started_outcomes: u64,
    rolled_outcomes: u64,
    updated_outcomes: u64,
    unexpected_drops: u64,
    errors: u64,
    stale_ts_stale_lower: u64,
    rng: SplitMix64,
    last_price: f64,
    last_closed_ts: i64,
    frames: Vec<FrameSample>,
    last_frame_index: u64,
    started_at: Option<Instant>,
    emission_completed_at: Option<Instant>,
    started: bool,
    driver_task: Option<Task<()>>,
    finish_deadline: Option<Instant>,
    next_progress_sec: u64,
    manual_draw: bool,
    activity_guard: Option<gpui::ActivityGuard>,
}

impl RealtimeHost {
    fn new(
        chart: Entity<KLineChartView>,
        ticks_per_sec: u64,
        duration_secs: u64,
        last_price: f64,
        last_closed_ts: i64,
        manual_draw: bool,
    ) -> Self {
        Self {
            chart,
            ticks_per_sec,
            duration_secs,
            scheduled_total: duration_secs.saturating_mul(ticks_per_sec),
            emitted_scheduled: 0,
            stale_injected: 0,
            stale_dropped: 0,
            applied: 0,
            started_outcomes: 0,
            rolled_outcomes: 0,
            updated_outcomes: 0,
            unexpected_drops: 0,
            errors: 0,
            stale_ts_stale_lower: 0,
            rng: SplitMix64::new(SEED ^ 0x5A5A_5A5A_5A5A_5A5A),
            last_price,
            last_closed_ts,
            frames: Vec::new(),
            last_frame_index: 0,
            started_at: None,
            emission_completed_at: None,
            started: false,
            driver_task: None,
            finish_deadline: None,
            next_progress_sec: 10,
            manual_draw,
            activity_guard: None,
        }
    }

    /// 首帧 paint 完成后由 `on_next_frame` 调用：以当前帧为基线，开始计时并启动 60 fps timer 驱动。
    fn spawn_driver(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.started_at = Some(Instant::now());
        self.activity_guard = Some(
            cx.background_executor()
                .prevent_app_nap("KLineGP realtime_feed benchmark"),
        );
        self.last_frame_index = self.chart.read(cx).frame_stats().frame_index;
        let manual_draw = self.manual_draw;
        let task = cx.spawn_in(window, async move |weak, cx| {
            loop {
                cx.background_executor().timer(FRAME_INTERVAL).await;
                let Ok(keep_going) = weak.update(cx, |this, cx| this.on_timer(cx)) else {
                    break;
                };
                if !keep_going {
                    break;
                }
                if manual_draw {
                    // 仅用于桌面会话被锁屏、平台 display link 不触发绘制时：
                    // 显式按 16.667 ms 节奏驱动本窗口的 GPUI draw/present，
                    // 仍然走同一 prepaint/paint 路径；不代表 OS 事件循环调度。
                    let _ = cx.update(|window, cx| {
                        let _ = window.draw(cx);
                    });
                }
            }
        });
        self.driver_task = Some(task);
    }

    /// 读取最近完成的一帧（若 frame_index 已前进）并计入样本。
    fn record_frame(&mut self, cx: &Context<Self>) {
        let stats = self.chart.read(cx).frame_stats();
        if stats.frame_index == 0 || stats.frame_index == self.last_frame_index {
            return;
        }
        self.last_frame_index = stats.frame_index;
        self.frames.push(FrameSample {
            work_us: stats.frame_work_us,
            sync_us: stats.indicator_sync_us,
            paint_us: stats.paint_us,
            scene_build_us: stats.scene_build_us,
            dirty_consumed: stats.dirty_consumed,
            realtime_updates: stats.realtime_updates,
        });
    }

    /// 生成并推送一个计划内 tick；返回被分类后的结果。
    fn emit_scheduled_tick(&mut self, index: u64, cx: &mut Context<Self>) {
        let ts = tick_ts(self.last_closed_ts, index, self.ticks_per_sec);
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
                    "[realtime-feed] unexpected scheduled drop index={index} reason={reason:?}"
                );
            }
            Err(error) => {
                self.errors += 1;
                eprintln!("[realtime-feed] tick error index={index}: {error}");
            }
        }
        // 每 STALE_INJECT_EVERY 个计划 tick 之后注入一个上一桶的过期 tick（乱序/重复语义）。
        if (index + 1).is_multiple_of(STALE_INJECT_EVERY) {
            let stale = core::Tick {
                ts: ts.saturating_sub(BAR_MS),
                price,
                volume_delta: 0.0,
            };
            self.stale_injected += 1;
            let stale_outcome = self.chart.update(cx, |view, _cx| view.push_tick(stale));
            match stale_outcome {
                Ok(core::TickOutcome::Dropped(core::DropReason::StaleLowerTs { .. })) => {
                    self.stale_dropped += 1;
                    self.stale_ts_stale_lower += 1;
                }
                other => {
                    eprintln!("[realtime-feed] stale injection not dropped as expected: {other:?}");
                }
            }
        }
    }

    fn all_emitted(&self) -> bool {
        self.emitted_scheduled >= self.scheduled_total
    }

    /// 每个 timer 唤醒：先采样上一帧，再按 elapsed 生成到期 tick；到期后等待最后一帧落盘再汇总退出。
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
        let whole_secs = elapsed.floor() as u64;
        if whole_secs >= self.next_progress_sec {
            println!(
                "[realtime-feed] progress elapsed_s={elapsed:.2} scheduled_emitted={} applied={} started={} rolled={} updated={} stale_injected={} stale_dropped={} frames={}",
                self.emitted_scheduled,
                self.applied,
                self.started_outcomes,
                self.rolled_outcomes,
                self.updated_outcomes,
                self.stale_injected,
                self.stale_dropped,
                self.frames.len(),
            );
            self.next_progress_sec = self.next_progress_sec.saturating_add(10);
        }
        true
    }

    fn finish(&mut self, cx: &mut Context<Self>, elapsed: f64, rate_elapsed: f64) {
        let frames = self.frames.len();
        let mut work: Vec<f64> = self.frames.iter().map(|frame| frame.work_us).collect();
        let mut sync: Vec<f64> = self.frames.iter().map(|frame| frame.sync_us).collect();
        let mut paint: Vec<f64> = self.frames.iter().map(|frame| frame.paint_us).collect();
        let mut build: Vec<f64> = self
            .frames
            .iter()
            .map(|frame| frame.scene_build_us)
            .collect();
        work.sort_by(f64::total_cmp);
        sync.sort_by(f64::total_cmp);
        paint.sort_by(f64::total_cmp);
        build.sort_by(f64::total_cmp);
        let avg_work = mean(&work);
        let p50_work = nearest_rank(&work, 0.50);
        let p95_work = nearest_rank(&work, 0.95);
        let p99_work = nearest_rank(&work, 0.99);
        let max_work = work.last().copied().unwrap_or(0.0);
        let avg_sync = mean(&sync);
        let p50_sync = nearest_rank(&sync, 0.50);
        let p95_sync = nearest_rank(&sync, 0.95);
        let max_sync = sync.last().copied().unwrap_or(0.0);
        let p95_paint = nearest_rank(&paint, 0.95);
        let p95_build = nearest_rank(&build, 0.95);
        let dirty_frames = self
            .frames
            .iter()
            .filter(|frame| frame.dirty_consumed)
            .count();
        let updates_total: usize = self.frames.iter().map(|frame| frame.realtime_updates).sum();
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
            && self.stale_dropped == self.stale_injected
            && self.unexpected_drops == 0
            && self.errors == 0
            && self.stale_ts_stale_lower == self.stale_injected;
        let updates_ok = updates_total as u64 == self.applied && dirty_frames > 0;
        let pass = frames > 0
            && elapsed >= self.duration_secs as f64
            && self.emitted_scheduled == self.scheduled_total
            && rate_ok
            && outcomes_ok
            && updates_ok
            && p95_work < FRAME_WORK_THRESHOLD_US;
        println!(
            "[realtime-feed] initial_bars={INITIAL_BARS} period=Min1 ticks_per_sec={} duration_secs={} scheduled_ticks={} emitted_scheduled_ticks={} stale_injected={} stale_dropped={} applied_ticks={} elapsed_s={elapsed:.3} emission_elapsed_s={rate_elapsed:.3} actual_tick_rate={tick_rate:.3} started={} rolled={} updated={} unexpected_drops={} tick_errors={} frames={frames} avg_frame_work_us={avg_work:.1} p50_frame_work_us={p50_work:.1} p95_frame_work_us={p95_work:.1} p99_frame_work_us={p99_work:.1} max_frame_work_us={max_work:.1} p95_scene_build_us={p95_build:.1} p95_paint_us={p95_paint:.1} indicator_recompute_mean_us={avg_sync:.2} indicator_recompute_p50_us={p50_sync:.2} indicator_recompute_p95_us={p95_sync:.2} indicator_recompute_max_us={max_sync:.2} dirty_consumed_frames={dirty_frames} realtime_updates_in_frames={updates_total} frame_work_threshold_us={FRAME_WORK_THRESHOLD_US:.0} pass={pass}",
            self.ticks_per_sec,
            self.duration_secs,
            self.scheduled_total,
            self.emitted_scheduled,
            self.stale_injected,
            self.stale_dropped,
            self.applied,
            self.started_outcomes,
            self.rolled_outcomes,
            self.updated_outcomes,
            self.unexpected_drops,
            self.errors,
        );
        if pass {
            cx.quit();
        } else {
            eprintln!("[realtime-feed] FAILED pass criteria");
            std::process::exit(3);
        }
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

fn parse_u64_arg(args: &[String], name: &str, default: u64) -> Result<u64, String> {
    match args.iter().position(|arg| arg == name) {
        None => Ok(default),
        Some(index) => match args
            .get(index + 1)
            .and_then(|value| value.parse::<u64>().ok())
        {
            Some(value) if value > 0 => Ok(value),
            _ => Err(format!("invalid or missing value for {name}")),
        },
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let duration_secs = match parse_u64_arg(&args, "--duration-secs", 60) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("[realtime-feed] {error}");
            std::process::exit(2);
        }
    };
    let ticks_per_sec = match parse_u64_arg(&args, "--ticks-per-sec", 100) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("[realtime-feed] {error}");
            std::process::exit(2);
        }
    };
    let Some(series) = build_initial_series() else {
        std::process::exit(1);
    };
    let Some(last) = series.last() else {
        eprintln!("[realtime-feed] initial series is empty");
        std::process::exit(1);
    };
    let last_price = last.close;
    let last_closed_ts = last.ts;
    let manual_draw = args.iter().any(|arg| arg == "--manual-draw");
    println!(
        "[realtime-feed] starting duration_secs={duration_secs} ticks_per_sec={ticks_per_sec} scheduled_ticks={} initial_bars={} last_closed_ts={last_closed_ts} stale_inject_every={STALE_INJECT_EVERY} manual_draw={manual_draw}",
        duration_secs.saturating_mul(ticks_per_sec),
        series.len(),
    );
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
                    title: Some("KLineGP · realtime_feed · 100 tick/s".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| {
                let chart = cx.new(|cx| {
                    KLineChartView::new(
                        series_for_window,
                        ChartConfig::default(),
                        core::Theme::dark(),
                        cx,
                    )
                });
                cx.new(|_cx| {
                    RealtimeHost::new(
                        chart,
                        ticks_per_sec,
                        duration_secs,
                        last_price,
                        last_closed_ts,
                        manual_draw,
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
    fn initial_series_is_valid_and_deterministic() {
        let Some(series) = build_initial_series() else {
            panic!("valid generated initial series");
        };
        assert_eq!(series.len(), INITIAL_BARS);
        let Some(first) = series.get(0) else {
            panic!("first bar");
        };
        assert_eq!(first.ts, FIRST_TS);
        let Some(last) = series.last() else {
            panic!("last bar");
        };
        assert_eq!(last.ts, FIRST_TS + (INITIAL_BARS as i64 - 1) * BAR_MS);
        let Some(again) = build_initial_series() else {
            panic!("second valid generated initial series");
        };
        assert_eq!(series, again);
    }

    #[test]
    fn tick_timestamps_advance_one_bucket_per_second() {
        let last = 1_704_067_200_000 + (INITIAL_BARS as i64 - 1) * BAR_MS;
        assert_eq!(tick_ts(last, 0, 100), last + BAR_MS);
        assert_eq!(tick_ts(last, 99, 100), last + BAR_MS);
        assert_eq!(tick_ts(last, 100, 100), last + 2 * BAR_MS);
        assert_eq!(tick_ts(last, 5_999, 100), last + 60 * BAR_MS);
    }

    #[test]
    fn percentile_uses_nearest_rank() {
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        assert_eq!(nearest_rank(&values, 0.50), 5.0);
        assert_eq!(nearest_rank(&values, 0.95), 10.0);
        assert_eq!(nearest_rank(&[], 0.95), 0.0);
    }
}
