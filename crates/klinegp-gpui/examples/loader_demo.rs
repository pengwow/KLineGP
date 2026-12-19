//! P5 `loader_demo` 示例：真实窗口内演示异步 `DataLoader` 的加载中、错误可重试与恢复。
//!
//! 流程：首帧后 `set_loader` + `load_latest` → 横幅「加载中…」→ 成功加载 160 根 Min1 bars；
//! 停留片刻后 `switch_period(Min5)`（立刻清空旧数据、视口回自动跟随）→ 加载中 → 第一次 Min5
//! 请求返回可重试错误 → 横幅「加载失败：模拟网络超时 · 点击重试」→ 用户点击横幅重试（或 `--auto-retry`
//! 由宿主程序化调用 `retry_load`）→ 再次加载 → 成功 96 根 Min5 bars，横幅消失。
//!
//! 运行：`cargo run --release -p klinegp-gpui --example loader_demo -- [--delay-ms 1200] [--run-secs 7] [--auto-retry]`
//! 日志 `[loader-demo]` 输出每次状态变化、generation、系列长度、banner 重试命中区（scene-local 逻辑 px，
//! 含中心点）与最终 pass。真实 OS 点击重试时由外部 CUA 点击 `retry_hit_rect` 的中心点。

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use gpui::{
    BackgroundExecutor, Bounds, Context, Entity, Render, Task, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, size,
};
use gpui_platform::application;
use klinegp_core as core;
use klinegp_core::loader::{BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse};
use klinegp_gpui::{ChartConfig, KLineChartView};

const SYMBOL: &str = "LOAD-DEMO";
const WINDOW_WIDTH: f64 = 1280.0;
const WINDOW_HEIGHT: f64 = 720.0;
const POLL_INTERVAL: Duration = Duration::from_millis(20);
const MIN1_SEED: u64 = 0x4C4F_4144_4552_0001;
const MIN5_SEED: u64 = 0x4C4F_4144_4552_0005;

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

fn generate_bars(start_ts: i64, count: usize, step_ms: i64, seed: u64) -> Vec<core::Bar> {
    let mut rng = SplitMix64::new(seed);
    let mut bars = Vec::with_capacity(count);
    let mut prev_close = 100.0_f64;
    for i in 0..count {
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
            ts: start_ts + i as i64 * step_ms,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    bars
}

fn demo_response(req: &LoadRequest) -> Result<LoadResponse, LoadError> {
    let Some(step) = req.period.nominal_ms() else {
        return Err(LoadError::new("demo loader 仅支持固定长度周期", false));
    };
    let seed = if req.period == core::Period::Min5 {
        MIN5_SEED
    } else {
        MIN1_SEED
    };
    if let Some(before_ts) = req.before_ts {
        let count = 40usize;
        let start_ts = before_ts.saturating_sub(step.saturating_mul(count as i64));
        let bars = generate_bars(start_ts, count, step, seed ^ 0x0F0F_0F0F);
        Ok(LoadResponse {
            turnover: None,
            bars,
            has_more_older: false,
        })
    } else {
        let count = if req.period == core::Period::Min5 {
            96
        } else {
            160
        };
        let last_bucket = 1_710_000_000_000_i64.div_euclid(step);
        let last_ts = last_bucket.saturating_mul(step);
        let start_ts = last_ts.saturating_sub(step.saturating_mul(count as i64 - 1));
        let bars = generate_bars(start_ts, count, step, seed);
        Ok(LoadResponse {
            turnover: None,
            bars,
            has_more_older: true,
        })
    }
}

#[derive(Default)]
struct DemoCounters {
    min1_latest_attempts: AtomicUsize,
    min5_latest_attempts: AtomicUsize,
    other_attempts: AtomicUsize,
}

/// 用 GPUI `BackgroundExecutor::timer` 模拟网络延迟的 DataLoader。
/// Min5 的第一次 Latest 请求返回可重试错误，第二次（即 retry）成功；Min1 首次即成功。
struct DemoLoader {
    executor: BackgroundExecutor,
    delay_ms: u64,
    counters: Arc<DemoCounters>,
}

impl DataLoader for DemoLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        let min5_latest = req.period == core::Period::Min5 && req.before_ts.is_none();
        let min1_latest = req.period == core::Period::Min1 && req.before_ts.is_none();
        let attempt = if min5_latest {
            self.counters
                .min5_latest_attempts
                .fetch_add(1, Ordering::SeqCst)
                + 1
        } else if min1_latest {
            self.counters
                .min1_latest_attempts
                .fetch_add(1, Ordering::SeqCst)
                + 1
        } else {
            self.counters.other_attempts.fetch_add(1, Ordering::SeqCst) + 1
        };
        eprintln!(
            "[loader-demo] loader.load period={:?} before_ts={:?} limit={} attempt={}",
            req.period, req.before_ts, req.limit, attempt
        );
        let result = if min5_latest && attempt == 1 {
            Err(LoadError::new("模拟网络超时", true))
        } else {
            demo_response(&req)
        };
        let executor = self.executor.clone();
        let delay = Duration::from_millis(self.delay_ms);
        Box::pin(async move {
            executor.timer(delay).await;
            result
        })
    }
}

fn format_rect(rect: Option<core::Rect>) -> String {
    match rect {
        Some(r) => format!(
            "(x={:.2},y={:.2},w={:.2},h={:.2},center=({:.2},{:.2}))",
            r.x,
            r.y,
            r.width,
            r.height,
            r.x + r.width / 2.0,
            r.y + r.height / 2.0,
        ),
        None => "none".to_owned(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    AwaitingInitial,
    WaitSwitch,
    AwaitingError,
    WaitAutoRetry,
    AwaitingClick,
    Recovering,
    Done,
}

struct LoaderDemoHost {
    chart: Entity<KLineChartView>,
    delay_ms: u64,
    hold_ms: u64,
    run_secs: u64,
    auto_retry: bool,
    counters: Arc<DemoCounters>,
    started: bool,
    started_at: Option<Instant>,
    driver_task: Option<Task<()>>,
    last_status: Option<core::LoadStatus>,
    last_generation: u64,
    phase: Phase,
    deadline: Option<Instant>,
    retry_rect_logged: bool,
    transitions: u64,
    saw_initial_loaded: bool,
    saw_retryable_error: bool,
    saw_recovered_loaded: bool,
    finished: bool,
    manual_draw: bool,
    activity_guard: Option<gpui::ActivityGuard>,
}

impl LoaderDemoHost {
    fn new(
        chart: Entity<KLineChartView>,
        delay_ms: u64,
        hold_ms: u64,
        run_secs: u64,
        auto_retry: bool,
        manual_draw: bool,
    ) -> Self {
        Self {
            chart,
            delay_ms,
            hold_ms,
            run_secs,
            auto_retry,
            counters: Arc::new(DemoCounters::default()),
            started: false,
            started_at: None,
            driver_task: None,
            last_status: None,
            last_generation: 0,
            phase: Phase::AwaitingInitial,
            deadline: None,
            retry_rect_logged: false,
            transitions: 0,
            saw_initial_loaded: false,
            saw_retryable_error: false,
            saw_recovered_loaded: false,
            finished: false,
            manual_draw,
            activity_guard: None,
        }
    }

    /// 首帧 paint 完成后启动：装载延迟 loader 并发出首次 Latest 请求。
    fn spawn_driver(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.started_at = Some(Instant::now());
        self.activity_guard = Some(
            cx.background_executor()
                .prevent_app_nap("KLineGP loader_demo"),
        );
        let loader = Arc::new(DemoLoader {
            executor: cx.background_executor().clone(),
            delay_ms: self.delay_ms,
            counters: self.counters.clone(),
        });
        let load_latest_returned = self.chart.update(cx, |view, cx| {
            view.set_loader(loader);
            view.load_latest(cx)
        });
        println!(
            "[loader-demo] start delay_ms={} hold_ms={} run_secs={} auto_retry={} manual_draw={} load_latest_returned={load_latest_returned}",
            self.delay_ms, self.hold_ms, self.run_secs, self.auto_retry, self.manual_draw,
        );
        let manual_draw = self.manual_draw;
        let task = cx.spawn_in(window, async move |weak, cx| {
            loop {
                cx.background_executor().timer(POLL_INTERVAL).await;
                let Ok(keep_going) = weak.update(cx, |this, cx| this.on_poll(cx)) else {
                    break;
                };
                if !keep_going {
                    break;
                }
                if manual_draw {
                    // 锁屏/不可见时平台 display link 不触发绘制：显式驱动同一窗口的
                    // GPUI draw 路径，仍执行 prepaint/paint 并刷新 scene cache / frame stats。
                    let _ = cx.update(|window, cx| {
                        let _ = window.draw(cx);
                    });
                }
            }
        });
        self.driver_task = Some(task);
    }

    fn on_poll(&mut self, cx: &mut Context<Self>) -> bool {
        let now = Instant::now();
        let elapsed_s = self
            .started_at
            .map(|started| now.duration_since(started).as_secs_f64())
            .unwrap_or(0.0);
        let elapsed_ms = elapsed_s * 1000.0;
        let (
            status,
            generation,
            series_len,
            bar_width,
            auto_follow,
            has_more,
            retry_rect,
            frame_index,
        ) = {
            let view = self.chart.read(cx);
            (
                view.load_status().clone(),
                view.loader_generation(),
                view.series().len(),
                view.viewport().bar_width,
                view.state().auto_follow(),
                view.has_more_older(),
                view.load_retry_rect(),
                view.frame_stats().frame_index,
            )
        };
        if self.last_status.as_ref() != Some(&status) || self.last_generation != generation {
            self.transitions += 1;
            println!(
                "[loader-demo] state elapsed_ms={elapsed_ms:.1} status={status:?} generation={generation} series_len={series_len} bar_width={bar_width:.2} auto_follow={auto_follow} has_more_older={has_more} frame_index={frame_index} retry_rect={}",
                format_rect(retry_rect),
            );
            self.last_status = Some(status.clone());
            self.last_generation = generation;
        }
        if matches!(
            status,
            core::LoadStatus::Error {
                retryable: true,
                ..
            }
        ) && retry_rect.is_some()
            && !self.retry_rect_logged
        {
            println!(
                "[loader-demo] retry_hit_rect elapsed_ms={elapsed_ms:.1} frame_index={frame_index} rect={}  (scene-local logical px; add titlebar offset and scale for OS click)",
                format_rect(retry_rect),
            );
            self.retry_rect_logged = true;
        }
        match self.phase {
            Phase::AwaitingInitial => {
                if matches!(status, core::LoadStatus::Loaded) {
                    self.saw_initial_loaded = true;
                    self.phase = Phase::WaitSwitch;
                    self.deadline = Some(now + Duration::from_millis(self.hold_ms));
                    println!(
                        "[loader-demo] initial Loaded elapsed_ms={elapsed_ms:.1} series_len={series_len} period=Min1; switching to Min5 after hold_ms={}",
                        self.hold_ms,
                    );
                }
            }
            Phase::WaitSwitch => {
                if self.deadline.is_some_and(|deadline| now >= deadline) {
                    let switched = self
                        .chart
                        .update(cx, |view, cx| view.switch_period(core::Period::Min5, cx));
                    println!(
                        "[loader-demo] action=switch_period Min5 returned={switched} elapsed_ms={elapsed_ms:.1}"
                    );
                    self.phase = Phase::AwaitingError;
                    self.deadline = None;
                    self.retry_rect_logged = false;
                }
            }
            Phase::AwaitingError => {
                if let core::LoadStatus::Error { retryable, .. } = &status {
                    if *retryable {
                        self.saw_retryable_error = true;
                        if self.auto_retry {
                            self.phase = Phase::WaitAutoRetry;
                            self.deadline = Some(now + Duration::from_millis(self.hold_ms));
                            println!(
                                "[loader-demo] retryable error observed; auto-retry scheduled after hold_ms={}",
                                self.hold_ms,
                            );
                        } else {
                            self.phase = Phase::AwaitingClick;
                            println!(
                                "[loader-demo] retryable error observed; waiting for real click on retry_hit_rect (or --auto-retry)"
                            );
                        }
                    } else {
                        println!("[loader-demo] non-retryable error observed; cannot recover");
                    }
                }
            }
            Phase::WaitAutoRetry => {
                if self.deadline.is_some_and(|deadline| now >= deadline) {
                    let retried = self.chart.update(cx, |view, cx| view.retry_load(cx));
                    println!(
                        "[loader-demo] action=auto_retry_load returned={retried} elapsed_ms={elapsed_ms:.1}"
                    );
                    self.phase = Phase::Recovering;
                    self.deadline = None;
                }
            }
            Phase::AwaitingClick => {
                if matches!(status, core::LoadStatus::Loading) {
                    println!(
                        "[loader-demo] observed retry -> Loading elapsed_ms={elapsed_ms:.1} generation={generation} (click was handled by view)"
                    );
                    self.phase = Phase::Recovering;
                } else if matches!(status, core::LoadStatus::Loaded) {
                    self.saw_recovered_loaded = true;
                    self.phase = Phase::Done;
                }
            }
            Phase::Recovering => {
                if matches!(status, core::LoadStatus::Loaded) {
                    self.saw_recovered_loaded = true;
                    self.phase = Phase::Done;
                    println!(
                        "[loader-demo] recovered Loaded elapsed_ms={elapsed_ms:.1} series_len={series_len} period=Min5 generation={generation}"
                    );
                }
            }
            Phase::Done => {}
        }
        if !self.finished && elapsed_s >= self.run_secs as f64 {
            self.finished = true;
            self.print_summary(cx, elapsed_s, &status, series_len);
            return false;
        }
        // 宿主持有窗口根视图：像真实应用一样由宿主请求下一帧（20 ms 节流），
        // 让子 Entity 的 cx.notify 与加载横幅/重试命中区在真实窗口中稳定刷新。
        cx.notify();
        true
    }

    fn print_summary(
        &mut self,
        cx: &mut Context<Self>,
        elapsed_s: f64,
        status: &core::LoadStatus,
        series_len: usize,
    ) {
        let min1_latest = self.counters.min1_latest_attempts.load(Ordering::SeqCst);
        let min5_latest = self.counters.min5_latest_attempts.load(Ordering::SeqCst);
        let other = self.counters.other_attempts.load(Ordering::SeqCst);
        let pass = self.saw_initial_loaded
            && self.saw_retryable_error
            && self.saw_recovered_loaded
            && min1_latest == 1
            && min5_latest == 2
            && other == 0
            && matches!(status, core::LoadStatus::Loaded)
            && series_len == 96;
        println!(
            "[loader-demo] summary elapsed_s={elapsed_s:.2} phase={:?} transitions={} initial_loaded={} retryable_error={} recovered_loaded={} min1_latest_attempts={min1_latest} min5_latest_attempts={min5_latest} other_attempts={other} final_status={status:?} final_series_len={series_len} pass={pass}",
            self.phase,
            self.transitions,
            self.saw_initial_loaded,
            self.saw_retryable_error,
            self.saw_recovered_loaded,
        );
        if pass {
            cx.quit();
        } else {
            eprintln!("[loader-demo] FAILED pass criteria");
            std::process::exit(3);
        }
    }
}

impl Render for LoaderDemoHost {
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
            Some(value) => Ok(value),
            _ => Err(format!("invalid or missing value for {name}")),
        },
    }
}

pub fn main() {
    let args: Vec<String> = std::env::args().collect();
    let delay_ms = match parse_u64_arg(&args, "--delay-ms", 1200) {
        Ok(value) => value.max(1),
        Err(error) => {
            eprintln!("[loader-demo] {error}");
            std::process::exit(2);
        }
    };
    let hold_ms = match parse_u64_arg(&args, "--hold-ms", 600) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("[loader-demo] {error}");
            std::process::exit(2);
        }
    };
    let run_secs = match parse_u64_arg(&args, "--run-secs", 7) {
        Ok(value) => value.max(1),
        Err(error) => {
            eprintln!("[loader-demo] {error}");
            std::process::exit(2);
        }
    };
    let auto_retry = args.iter().any(|arg| arg == "--auto-retry");
    let manual_draw = args.iter().any(|arg| arg == "--manual-draw");
    application().run(move |cx| {
        let window_bounds = Bounds::centered(
            None,
            size(px(WINDOW_WIDTH as f32), px(WINDOW_HEIGHT as f32)),
            cx,
        );
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(window_bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("KLineGP · loader_demo".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| {
                let empty = core::Series::new(SYMBOL, core::Period::Min1);
                let chart = cx.new(|cx| {
                    KLineChartView::new(empty, ChartConfig::default(), core::Theme::dark(), cx)
                });
                cx.new(|_cx| {
                    LoaderDemoHost::new(chart, delay_ms, hold_ms, run_secs, auto_retry, manual_draw)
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
    use klinegp_core::{Period, SymbolId};

    #[test]
    fn demo_response_generates_valid_latest_and_older_pages() {
        let latest_req = LoadRequest {
            symbol: SymbolId::from(SYMBOL),
            period: Period::Min5,
            before_ts: None,
            limit: 500,
        };
        let Ok(LoadResponse {
            bars,
            has_more_older,
            ..
        }) = demo_response(&latest_req)
        else {
            panic!("valid latest demo response");
        };
        assert_eq!(bars.len(), 96);
        assert!(has_more_older);
        let Ok(series) = core::Series::from_closed(SYMBOL, Period::Min5, bars.clone()) else {
            panic!("valid Min5 demo series");
        };
        assert_eq!(series.len(), 96);
        let older_req = LoadRequest {
            symbol: SymbolId::from(SYMBOL),
            period: Period::Min5,
            before_ts: Some(bars[0].ts),
            limit: 500,
        };
        let Ok(older) = demo_response(&older_req) else {
            panic!("valid older demo response");
        };
        assert_eq!(older.bars.len(), 40);
        assert!(!older.has_more_older);
        let Ok(mut series) = core::Series::from_closed(SYMBOL, Period::Min5, bars) else {
            panic!("valid Min5 demo series again");
        };
        let before = series.revision();
        let Ok(inserted) = series.prepend_closed(older.bars) else {
            panic!("older min5 bars prepend");
        };
        assert_eq!(inserted, 40);
        assert_eq!(series.revision(), before + 1);
    }

    #[test]
    fn loading_text_is_ascii_compatible_for_log_formatting() {
        let rect = core::Rect::new(100.0, 10.0, 50.0, 26.0);
        let text = format_rect(Some(rect));
        assert!(text.contains("center=(125.00,23.00)"));
        assert_eq!(format_rect(None), "none");
    }
}
