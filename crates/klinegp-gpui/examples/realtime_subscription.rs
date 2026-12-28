//! 实时订阅示例：真实窗口中演示 `DataLoader::subscribe` 与 `set_loader` + `load_latest` 后的自动订阅，
//! 并通过 `subscribe_chart_events` 打印 `RealtimeStatusChanged` 状态变化。
//!
//! 用法：`cargo run --release -p klinegp-gpui --example realtime_subscription -- [--run-secs 4] [--interval-ms 200]`
//!
//! 流程：首帧后 `set_loader` + `load_latest` → Latest 成功后视图自动调用 `DataLoader::subscribe`
//! → 后台 `std::thread` 定时发送完整 `RealtimeUpdate::Bar`（带 `turnover` sidecar）→ 窗口任务
//! 数秒后调用 `stop_realtime` 并退出；视图 Drop 同样会退订并关闭 sink，后台线程在下一次
//! `send` 收到 `RealtimeSinkClosed` 后结束。事件订阅在 `set_loader` 之前安装，因此会依次打印
//! `Subscribing`→`Subscribed`（以及结束时回到 `Idle`）等状态事件。示例仅用于编译验收，
//! 不宣称真实窗口行为已目检。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use gpui::{
    Bounds, Context, Entity, Render, Task, Window, WindowBounds, WindowOptions, div, prelude::*,
    px, size,
};
use gpui_platform::application;
use klinegp_core as core;
use klinegp_core::loader::{
    BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse, RealtimeSink,
    RealtimeSubscribeFuture, RealtimeSubscription, RealtimeUpdate, SubscribeRequest,
};
use klinegp_core::{Bar, RealtimeBar};
use klinegp_gpui::{ChartConfig, ChartEvent, KLineChartView};

const SYMBOL: &str = "REALTIME-DEMO";
const WINDOW_WIDTH: f64 = 1280.0;
const WINDOW_HEIGHT: f64 = 720.0;
const INITIAL_BARS: usize = 160;
const BAR_MS: i64 = 60_000;
const FIRST_TS: i64 = 1_704_067_200_000;
const DEFAULT_RUN_SECS: u64 = 4;
const DEFAULT_INTERVAL_MS: u64 = 200;

/// 确定性的初始 bars：每次调用都生成完全相同的合法序列。
fn initial_bars() -> Vec<Bar> {
    (0..INITIAL_BARS)
        .map(|index| {
            let open = 100.0 + (index % 7) as f64 * 0.25;
            let close = open + if index.is_multiple_of(2) { 0.4 } else { -0.3 };
            Bar {
                ts: FIRST_TS + index as i64 * BAR_MS,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1_000.0 + (index % 5) as f64 * 100.0,
            }
        })
        .collect()
}

/// 订阅句柄：`unsubscribe` 只置停止标志，不阻塞等待网络 IO。
struct DemoSubscription {
    stop: Arc<AtomicBool>,
}

impl RealtimeSubscription for DemoSubscription {
    fn unsubscribe(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// 确定性初始数据 + 后台线程周期性推送完整实时 bar 的 loader。
struct DemoLoader {
    interval_ms: u64,
    sent: Arc<AtomicUsize>,
}

impl DataLoader for DemoLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        let bars = if req.before_ts.is_some() {
            Vec::new()
        } else {
            initial_bars()
        };
        Box::pin(async move { Ok(LoadResponse::new(bars, false)) })
    }

    fn subscribe(
        &self,
        req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        println!(
            "[realtime-subscription] subscribe symbol={} period={:?}",
            req.symbol.0, req.period
        );
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let sent = self.sent.clone();
        let interval = Duration::from_millis(self.interval_ms);
        let last = initial_bars().pop().expect("initial bars are non-empty");
        // 后台线程模拟行情源：周期性发送完整 bar；send 不阻塞 UI。
        thread::spawn(move || {
            let mut ts = last.ts + BAR_MS;
            let mut previous_close = last.close;
            let mut step = 0usize;
            while !thread_stop.load(Ordering::SeqCst) {
                let open = previous_close;
                let close = open + if step.is_multiple_of(2) { 0.2 } else { -0.1 };
                let update = RealtimeUpdate::Bar(RealtimeBar {
                    bar: Bar {
                        ts,
                        open,
                        high: open.max(close) + 0.3,
                        low: open.min(close) - 0.2,
                        close,
                        volume: 500.0,
                    },
                    turnover: Some(10_000.0),
                });
                if sink.send(update).is_err() {
                    // 订阅已停止或被替换：sink 关闭后线程退出。
                    break;
                }
                sent.fetch_add(1, Ordering::SeqCst);
                previous_close = close;
                ts += BAR_MS;
                step += 1;
                thread::sleep(interval);
            }
        });
        let subscription: Box<dyn RealtimeSubscription> = Box::new(DemoSubscription { stop });
        Some(Box::pin(async move { Ok(subscription) }))
    }
}

struct RealtimeDemoHost {
    chart: Entity<KLineChartView>,
    loader: Arc<DemoLoader>,
    run_secs: u64,
    started: bool,
    driver_task: Option<Task<()>>,
}

impl RealtimeDemoHost {
    fn new(chart: Entity<KLineChartView>, loader: Arc<DemoLoader>, run_secs: u64) -> Self {
        Self {
            chart,
            loader,
            run_secs,
            started: false,
            driver_task: None,
        }
    }

    /// 首帧完成后安装 loader 并发起 Latest 请求；成功后视图自动订阅。
    fn start(&mut self, window: &Window, cx: &mut Context<Self>) {
        let loader = self.loader.clone();
        let requested = self.chart.update(cx, |view, cx| {
            view.subscribe_chart_events(|event| {
                if let ChartEvent::RealtimeStatusChanged { status } = event {
                    println!(
                        "[realtime-subscription] event RealtimeStatusChanged status={status:?}"
                    );
                }
            });
            view.set_loader(loader);
            view.load_latest(cx)
        });
        println!("[realtime-subscription] set_loader + load_latest returned={requested}");

        let run_secs = self.run_secs;
        let task = cx.spawn_in(window, async move |weak, cx| {
            for _ in 0..run_secs {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let Ok(()) = weak.update(cx, |this, cx| {
                    let status = this.chart.read(cx).realtime_status().clone();
                    let len = this.chart.read(cx).series().len();
                    let sent = this.loader.sent.load(Ordering::SeqCst);
                    println!(
                        "[realtime-subscription] status={status:?} series_len={len} sent={sent}"
                    );
                }) else {
                    return;
                };
            }
            let _ = weak.update(cx, |this, cx| {
                let stopped = this.chart.update(cx, |view, cx| view.stop_realtime(cx));
                println!("[realtime-subscription] stop_realtime returned={stopped}");
                cx.quit();
            });
        });
        self.driver_task = Some(task);
    }
}

impl Render for RealtimeDemoHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.started {
            self.started = true;
            cx.on_next_frame(window, |this, window, cx| {
                this.start(window, cx);
            });
        }
        div().size_full().child(self.chart.clone())
    }
}

fn parse_u64_arg(args: &[String], name: &str, default: u64) -> Result<u64, String> {
    match args.iter().position(|arg| arg == name) {
        None => Ok(default),
        Some(index) => args
            .get(index + 1)
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value > 0)
            .ok_or_else(|| format!("invalid or missing value for {name}")),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let run_secs = match parse_u64_arg(&args, "--run-secs", DEFAULT_RUN_SECS) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("[realtime-subscription] {error}");
            std::process::exit(2);
        }
    };
    let interval_ms = match parse_u64_arg(&args, "--interval-ms", DEFAULT_INTERVAL_MS) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("[realtime-subscription] {error}");
            std::process::exit(2);
        }
    };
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
                    title: Some("KLineGP · realtime_subscription".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| {
                let loader = Arc::new(DemoLoader {
                    interval_ms,
                    sent: Arc::new(AtomicUsize::new(0)),
                });
                let series = core::Series::new(SYMBOL, core::Period::Min1);
                let chart = cx.new(|cx| {
                    KLineChartView::new(series, ChartConfig::default(), core::Theme::dark(), cx)
                });
                cx.new(|_cx| RealtimeDemoHost::new(chart, loader, run_secs))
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
    fn initial_bars_are_deterministic_and_valid() {
        let bars = initial_bars();
        assert_eq!(bars.len(), INITIAL_BARS);
        let Ok(series) = core::Series::from_closed(SYMBOL, core::Period::Min1, bars.clone()) else {
            panic!("valid initial series");
        };
        assert_eq!(series.len(), INITIAL_BARS);
        assert_eq!(bars, initial_bars());
    }
}
