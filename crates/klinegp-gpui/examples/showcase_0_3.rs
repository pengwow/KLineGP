//! 0.3 综合示例：在真实窗口中演示 KLineGP 0.3 的宿主能力。
//!
//! 用法：`cargo run --release -p klinegp-gpui --example showcase_0_3 -- [--run-secs 5] [--interval-ms 200]`
//!
//! 覆盖内容：
//! - 自定义周期 `Period::Custom(PeriodSpec { unit: PeriodUnit::Second, span: 45 })`；
//! - `DataLoader::subscribe` 后台线程推送 `RealtimeUpdate::Tick`，`set_loader` + `load_latest` 后的
//!   自动订阅、`restart_realtime` 与 `stop_realtime`；
//! - `set_symbol_meta(SymbolMeta)` 标的精度与显示名；
//! - `create_overlay` 后按 id `remove_overlay`（再次删除返回 false）；
//! - `create_indicator_pane`、`set_pane_height_ratio`、`set_pane_maximized`/`maximized_pane`、
//!   `remove_pane`（主图 `PaneId(0)` 删除被拒绝）；
//! - `set_zoom_enabled(false)`/`set_scroll_enabled(false)` 期间程序化 `zoom_at_coordinate` 与
//!   `scroll_by_distance` 仍然生效，随后恢复开关；
//! - `push_bar` 推入完整 bar（带 `turnover`）并打印 `BarOutcome`，宿主调用 `cx.notify()`；
//! - `subscribe_chart_events` 统计 `RealtimeStatusChanged`、`PanesChanged`、`ViewportAction`、
//!   `CandleBarClicked`、`PaneDividerDragged` 事件；最后两者需要用户手势，示例只打印计数。
//!
//! 示例使用确定性合成数据，不连接网络，约 5 秒后自动停止实时订阅并退出。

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
use klinegp_core::{
    Bar, DataPoint, IndicatorKey, OverlayKind, PaneId, Period, PeriodSpec, PeriodUnit, SymbolMeta,
    Tick,
};
use klinegp_gpui::{ChartConfig, ChartEvent, KLineChartView, PaneInsert, RealtimeStatus};

const SYMBOL: &str = "SHOWCASE-0.3";
const WINDOW_WIDTH: f64 = 1280.0;
const WINDOW_HEIGHT: f64 = 720.0;
const INITIAL_BARS: usize = 160;
const BAR_MS: i64 = 45_000;
const FIRST_TS: i64 = 1_704_067_200_000;
const DEFAULT_RUN_SECS: u64 = 5;
const DEFAULT_INTERVAL_MS: u64 = 200;
const TICKS_PER_SECOND_POLLS: u64 = 10;

/// 自定义 45 秒周期，演示 `PeriodSpec` / `PeriodUnit`。
fn demo_period() -> Period {
    Period::Custom(PeriodSpec {
        unit: PeriodUnit::Second,
        span: 45,
    })
}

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

/// 确定性初始数据 + 后台线程周期性推送 `RealtimeUpdate::Tick` 的 loader。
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
            "[showcase-0.3] subscribe symbol={} period={:?}",
            req.symbol.0, req.period
        );
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let sent = self.sent.clone();
        let interval = Duration::from_millis(self.interval_ms);
        let last = initial_bars().pop().expect("initial bars are non-empty");
        // 后台线程模拟行情源：周期性发送对齐到 bar 桶的 tick；send 不阻塞 UI。
        thread::spawn(move || {
            let mut ts = last.ts + BAR_MS;
            let mut price = last.close;
            let mut step = 0usize;
            while !thread_stop.load(Ordering::SeqCst) {
                price += if step.is_multiple_of(2) { 0.15 } else { -0.1 };
                let update = RealtimeUpdate::Tick(Tick {
                    ts,
                    price,
                    volume_delta: 25.0,
                });
                if sink.send(update).is_err() {
                    // 订阅已停止或被替换：sink 关闭后线程退出。
                    break;
                }
                sent.fetch_add(1, Ordering::SeqCst);
                ts += BAR_MS;
                step += 1;
                thread::sleep(interval);
            }
        });
        let subscription: Box<dyn RealtimeSubscription> = Box::new(DemoSubscription { stop });
        Some(Box::pin(async move { Ok(subscription) }))
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct EventSnapshot {
    realtime_status_changed: usize,
    panes_changed: usize,
    viewport_action: usize,
    candle_bar_clicked: usize,
    pane_divider_dragged: usize,
}

/// 各图表事件的累计计数（由 `subscribe_chart_events` 回调写入）。
#[derive(Default)]
struct EventCounters {
    realtime_status_changed: AtomicUsize,
    panes_changed: AtomicUsize,
    viewport_action: AtomicUsize,
    candle_bar_clicked: AtomicUsize,
    pane_divider_dragged: AtomicUsize,
}

impl EventCounters {
    fn record(&self, event: &ChartEvent) {
        let counter = match event {
            ChartEvent::RealtimeStatusChanged { .. } => &self.realtime_status_changed,
            ChartEvent::PanesChanged { .. } => &self.panes_changed,
            ChartEvent::ViewportAction { .. } => &self.viewport_action,
            ChartEvent::CandleBarClicked { .. } => &self.candle_bar_clicked,
            ChartEvent::PaneDividerDragged { .. } => &self.pane_divider_dragged,
            _ => return,
        };
        counter.fetch_add(1, Ordering::SeqCst);
    }

    fn snapshot(&self) -> EventSnapshot {
        EventSnapshot {
            realtime_status_changed: self.realtime_status_changed.load(Ordering::SeqCst),
            panes_changed: self.panes_changed.load(Ordering::SeqCst),
            viewport_action: self.viewport_action.load(Ordering::SeqCst),
            candle_bar_clicked: self.candle_bar_clicked.load(Ordering::SeqCst),
            pane_divider_dragged: self.pane_divider_dragged.load(Ordering::SeqCst),
        }
    }
}

struct ShowcaseHost {
    chart: Entity<KLineChartView>,
    loader: Arc<DemoLoader>,
    counters: Arc<EventCounters>,
    run_secs: u64,
    started: bool,
    driver_task: Option<Task<()>>,
}

impl ShowcaseHost {
    fn new(
        chart: Entity<KLineChartView>,
        loader: Arc<DemoLoader>,
        counters: Arc<EventCounters>,
        run_secs: u64,
    ) -> Self {
        Self {
            chart,
            loader,
            counters,
            run_secs,
            started: false,
            driver_task: None,
        }
    }

    /// 首帧完成后安装事件订阅并演示 0.3 的宿主 API，再启动驱动任务。
    fn start(&mut self, window: &Window, cx: &mut Context<Self>) {
        let loader = self.loader.clone();
        let counters = self.counters.clone();
        self.chart.update(cx, |view, cx| {
            view.subscribe_chart_events(move |event| counters.record(event));

            let meta = SymbolMeta {
                price_precision: Some(3),
                volume_precision: Some(0),
                display_name: Some("KLineGP Showcase 0.3".into()),
            };
            let meta_changed = view.set_symbol_meta(Some(meta), cx);
            println!(
                "[showcase-0.3] set_symbol_meta changed={meta_changed} symbol_meta={:?}",
                view.symbol_meta()
            );

            // 初始 Series 在 load_latest 前为空，因此锚点取自确定性初始 bars。
            let last = initial_bars().pop().expect("initial bars are non-empty");
            let anchor = DataPoint {
                time_ms: last.ts as f64,
                price: last.close + 0.1,
            };
            match view.create_overlay(OverlayKind::HorizontalLine, [anchor], cx) {
                Ok(id) => {
                    let first_remove = view.remove_overlay(id, cx);
                    let second_remove = view.remove_overlay(id, cx);
                    println!(
                        "[showcase-0.3] create_overlay id={} remove_overlay first={first_remove} second={second_remove} overlays_left={}",
                        id.0,
                        view.overlays().len()
                    );
                }
                Err(error) => println!("[showcase-0.3] create_overlay failed: {error}"),
            }

            match view.create_indicator_pane(IndicatorKey::macd(12, 26, 9), PaneInsert::End, cx) {
                Some((macd_pane, macd_indicator)) => {
                    let height_set = view.set_pane_height_ratio(macd_pane, 0.22, cx);
                    let maximized_set = view.set_pane_maximized(Some(macd_pane), cx);
                    let maximized_now = view.maximized_pane();
                    let restored = view.set_pane_maximized(None, cx);
                    println!(
                        "[showcase-0.3] create_indicator_pane MACD pane={macd_pane:?} indicator={macd_indicator:?} set_pane_height_ratio={height_set} set_pane_maximized={maximized_set} maximized_pane={maximized_now:?} restored={restored} maximized_now={:?}",
                        view.maximized_pane()
                    );
                }
                None => println!("[showcase-0.3] create_indicator_pane MACD failed"),
            }

            match view.create_indicator_pane(IndicatorKey::rsi(&[6, 12, 24]), PaneInsert::End, cx) {
                Some((rsi_pane, rsi_indicator)) => {
                    let removed = view.remove_pane(rsi_pane, cx);
                    let main_removed = view.remove_pane(PaneId(0), cx);
                    println!(
                        "[showcase-0.3] create_indicator_pane RSI pane={rsi_pane:?} indicator={rsi_indicator:?} remove_pane={removed} remove_main_refused={main_removed} pane_count={}",
                        view.layout().panes.len()
                    );
                }
                None => println!("[showcase-0.3] create_indicator_pane RSI failed"),
            }

            view.set_loader(loader);
            let requested = view.load_latest(cx);
            println!("[showcase-0.3] set_loader + load_latest returned={requested}");
        });

        let run_secs = self.run_secs;
        let task = cx.spawn_in(window, async move |weak, cx| {
            let total_steps = run_secs * TICKS_PER_SECOND_POLLS;
            let mut zoom_scroll_done = false;
            let mut bar_pushed = false;
            let mut restarted = false;
            for step in 0..total_steps {
                cx.background_executor()
                    .timer(Duration::from_millis(1_000 / TICKS_PER_SECOND_POLLS))
                    .await;
                let Ok(()) = weak.update(cx, |this, cx| {
                    let status = this.chart.read(cx).realtime_status().clone();
                    if matches!(status, RealtimeStatus::Subscribed) {
                        if !zoom_scroll_done {
                            let ready = this.chart.read(cx).solved_layout().is_some()
                                && this.chart.read(cx).price_scale(PaneId(0)).is_some();
                            let main_plot = if ready {
                                this.chart
                                    .read(cx)
                                    .solved_layout()
                                    .and_then(|solved| {
                                        solved
                                            .panes
                                            .iter()
                                            .find(|pane| pane.pane_id == PaneId(0))
                                            .map(|pane| pane.plot)
                                    })
                            } else {
                                None
                            };
                            if let Some(plot) = main_plot {
                                let anchor_x = plot.left() + plot.width * 0.5;
                                let result = this.chart.update(cx, |view, cx| {
                                    let zoom_off = view.set_zoom_enabled(false);
                                    let scroll_off = view.set_scroll_enabled(false);
                                    let zoom_state = view.zoom_enabled();
                                    let scroll_state = view.scroll_enabled();
                                    let zoom_ok =
                                        view.zoom_at_coordinate(PaneId(0), 1.25, anchor_x, cx);
                                    let scroll_ok =
                                        view.scroll_by_distance(PaneId(0), -120.0, cx);
                                    let zoom_on = view.set_zoom_enabled(true);
                                    let scroll_on = view.set_scroll_enabled(true);
                                    (
                                        zoom_off, scroll_off, zoom_state, scroll_state, zoom_ok,
                                        scroll_ok, zoom_on, scroll_on,
                                    )
                                });
                                let (
                                    zoom_off,
                                    scroll_off,
                                    zoom_state,
                                    scroll_state,
                                    zoom_ok,
                                    scroll_ok,
                                    zoom_on,
                                    scroll_on,
                                ) = result;
                                println!(
                                    "[showcase-0.3] set_zoom_enabled(false)={zoom_off} zoom_enabled={zoom_state} set_scroll_enabled(false)={scroll_off} scroll_enabled={scroll_state} zoom_at_coordinate={zoom_ok} scroll_by_distance={scroll_ok} restored_zoom={zoom_on} restored_scroll={scroll_on}"
                                );
                                if zoom_ok && scroll_ok {
                                    zoom_scroll_done = true;
                                }
                            }
                        }
                        if zoom_scroll_done && !bar_pushed {
                            let next_bar = this.chart.read(cx).series().last().map(|last| Bar {
                                ts: last.ts + BAR_MS,
                                open: last.close,
                                close: last.close + 0.25,
                                high: last.close + 0.45,
                                low: last.close - 0.15,
                                volume: 800.0,
                            });
                            if let Some(bar) = next_bar {
                                let outcome = this.chart.update(cx, |view, cx| {
                                    let outcome = view.push_bar(bar, Some(12_345.0));
                                    cx.notify();
                                    outcome
                                });
                                println!("[showcase-0.3] push_bar outcome={outcome:?}");
                                bar_pushed = true;
                            }
                        }
                        if zoom_scroll_done && bar_pushed && !restarted {
                            let started =
                                this.chart.update(cx, |view, cx| view.restart_realtime(cx));
                            println!("[showcase-0.3] restart_realtime returned={started}");
                            restarted = true;
                        }
                    }
                    if (step + 1).is_multiple_of(TICKS_PER_SECOND_POLLS) {
                        let len = this.chart.read(cx).series().len();
                        let sent = this.loader.sent.load(Ordering::SeqCst);
                        let counts = this.counters.snapshot();
                        println!(
                            "[showcase-0.3] t={}s status={status:?} series_len={len} sent={sent} events={counts:?}",
                            (step + 1) / TICKS_PER_SECOND_POLLS
                        );
                    }
                }) else {
                    return;
                };
            }
            let _ = weak.update(cx, |this, cx| {
                let stopped = this.chart.update(cx, |view, cx| view.stop_realtime(cx));
                let counts = this.counters.snapshot();
                let status = this.chart.read(cx).realtime_status().clone();
                let maximized = this.chart.read(cx).maximized_pane();
                println!(
                    "[showcase-0.3] stop_realtime returned={stopped} final_status={status:?} maximized_pane={maximized:?}"
                );
                println!(
                    "[showcase-0.3] summary RealtimeStatusChanged={} PanesChanged={} ViewportAction={} CandleBarClicked={} PaneDividerDragged={}",
                    counts.realtime_status_changed,
                    counts.panes_changed,
                    counts.viewport_action,
                    counts.candle_bar_clicked,
                    counts.pane_divider_dragged
                );
                println!(
                    "[showcase-0.3] expected RealtimeStatusChanged>=2 ok={} PanesChanged>=3 ok={} ViewportAction>=2 ok={} (CandleBarClicked/PaneDividerDragged need user gestures; tallied only)",
                    counts.realtime_status_changed >= 2,
                    counts.panes_changed >= 3,
                    counts.viewport_action >= 2
                );
                cx.quit();
            });
        });
        self.driver_task = Some(task);
    }
}

impl Render for ShowcaseHost {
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
            eprintln!("[showcase-0.3] {error}");
            std::process::exit(2);
        }
    };
    let interval_ms = match parse_u64_arg(&args, "--interval-ms", DEFAULT_INTERVAL_MS) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("[showcase-0.3] {error}");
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
                    title: Some("KLineGP · showcase_0_3".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| {
                let loader = Arc::new(DemoLoader {
                    interval_ms,
                    sent: Arc::new(AtomicUsize::new(0)),
                });
                let series = core::Series::new(SYMBOL, demo_period());
                let chart = cx.new(|cx| {
                    KLineChartView::new(series, ChartConfig::single_pane(), core::Theme::dark(), cx)
                });
                cx.new(|_cx| {
                    ShowcaseHost::new(chart, loader, Arc::new(EventCounters::default()), run_secs)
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
    fn custom_period_is_45_seconds_and_intraday() {
        let period = demo_period();
        assert_eq!(period.label(), "45s");
        assert_eq!(period.nominal_ms(), Some(45_000));
        assert!(period.is_intraday());
        assert_eq!(
            period,
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Second,
                span: 45,
            })
        );
    }

    #[test]
    fn initial_bars_are_deterministic_and_valid() {
        let bars = initial_bars();
        assert_eq!(bars.len(), INITIAL_BARS);
        assert_eq!(bars, initial_bars());
        assert!(
            bars.windows(2)
                .all(|pair| pair[1].ts - pair[0].ts == BAR_MS),
            "bars are evenly spaced by the custom period"
        );
        let Ok(series) = core::Series::from_closed(SYMBOL, demo_period(), bars.clone()) else {
            panic!("valid initial series");
        };
        assert_eq!(series.len(), INITIAL_BARS);
        assert_eq!(series.period(), demo_period());
        assert_eq!(series.last(), bars.last().copied());
    }
}
