//! P6/P7 真实窗口演示：`basic_candles --p6-demo [--seed-overlays]`（`--p7-demo` 为别名）。
//! `--showcase` 预置适合产品展示的精简组合（含 P33 平行通道与平行直线），窗口标题也会使用展示文案。
//!
//! 空白工具栏模式用于真实 OS 手测：点击顶部工具栏选工具，在主图两段式画线、
//! 拖动手柄/整体、锁定、删除；宿主在每次 Overlay/选择/工具/主题变化时打印完整数据坐标与
//! JSON（仅用于验收日志）。`--seed-overlays` 额外预置七种工具并验证一次序列化往返。
//! P7 起演示开启「主题」按钮（dark↔light，追加在工具栏末尾）与 `DisplayOptions`：symbol 精度 2、
//! 千分位、折叠尾零、UTC+8 tooltip 后缀。

use std::io::Write;

use gpui::{
    Bounds, Context, Entity, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_platform::application;
use klinegp_core as core;
use klinegp_gpui::{ChartConfig, KLineChartView};

const DEMO_SYMBOL: &str = "P6-OVERLAY-DEMO";
const DEMO_BARS: usize = 480;
const WINDOW_WIDTH: f64 = 1280.0;
const WINDOW_HEIGHT: f64 = 720.0;

fn generate_bars() -> Vec<core::Bar> {
    let start_ts: i64 = 1_704_067_200_000;
    let mut bars = Vec::with_capacity(DEMO_BARS);
    let mut prev_close = 100.0_f64;
    for index in 0..DEMO_BARS {
        let i = index as f64;
        let open = prev_close;
        let close = 100.0 + i * 0.035 + (i * 0.11).sin() * 2.6 + (i * 0.37).sin() * 1.1;
        let high = open.max(close) + 0.55 + (i * 0.71).sin().abs() * 0.65;
        let low = open.min(close) - 0.55 - (i * 0.93).cos().abs() * 0.65;
        let volume = 1200.0 + (i * 0.23).sin().abs() * 3800.0;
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
    match core::Series::from_closed(DEMO_SYMBOL, core::Period::Min1, generate_bars()) {
        Ok(series) => Some(series),
        Err(error) => {
            eprintln!("[p6-demo] failed to build series: {error}");
            None
        }
    }
}

fn anchor(series: &core::Series, index: usize, price: f64) -> Option<core::DataPoint> {
    series.get(index).map(|bar| core::DataPoint {
        time_ms: bar.ts as f64,
        price,
    })
}

fn make_overlay(
    _series: &core::Series,
    id: u32,
    kind: core::OverlayKind,
    anchors: Vec<Option<core::DataPoint>>,
    color_index: u8,
    dashed: bool,
) -> Option<core::Overlay> {
    let anchors: Option<Vec<_>> = anchors.into_iter().collect();
    let anchors = anchors?;
    let mut overlay = core::Overlay::new(core::OverlayId(id), kind, anchors).ok()?;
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
    Some(overlay)
}

/// 预置七种工具；锚点用可见 bar 的低/高/收盘价构造，便于截图核对视觉位置。
fn seed_overlays(series: &core::Series) -> Vec<core::Overlay> {
    let bar = |index: usize| series.get(index);
    let mut overlays = Vec::new();
    if let (Some(first), Some(second)) = (bar(365), bar(420))
        && let Some(overlay) = make_overlay(
            series,
            1,
            core::OverlayKind::TrendLine,
            vec![
                anchor(series, 365, first.low * 0.998),
                anchor(series, 420, second.high * 1.002),
            ],
            0,
            false,
        )
    {
        overlays.push(overlay);
    }
    if let (Some(first), Some(second)) = (bar(380), bar(430))
        && let Some(overlay) = make_overlay(
            series,
            2,
            core::OverlayKind::Ray,
            vec![
                anchor(series, 380, first.close),
                anchor(series, 430, second.close * 1.008),
            ],
            1,
            true,
        )
    {
        overlays.push(overlay);
    }
    if let Some(first) = bar(400)
        && let Some(overlay) = make_overlay(
            series,
            3,
            core::OverlayKind::HorizontalLine,
            vec![anchor(series, 400, first.high * 1.004)],
            2,
            false,
        )
    {
        overlays.push(overlay);
    }
    if let Some(first) = bar(432)
        && let Some(overlay) = make_overlay(
            series,
            4,
            core::OverlayKind::VerticalLine,
            vec![anchor(series, 432, first.close)],
            3,
            true,
        )
    {
        overlays.push(overlay);
    }
    if let (Some(first), Some(second)) = (bar(385), bar(415))
        && let Some(overlay) = make_overlay(
            series,
            5,
            core::OverlayKind::Rect,
            vec![
                anchor(series, 385, first.low * 0.998),
                anchor(series, 415, second.high * 1.003),
            ],
            4,
            false,
        )
    {
        let mut overlay = overlay;
        overlay.locked = true;
        overlays.push(overlay);
    }
    if let (Some(first), Some(second)) = (bar(440), bar(470))
        && let Some(overlay) = make_overlay(
            series,
            6,
            core::OverlayKind::Fibonacci,
            vec![
                anchor(series, 440, first.low * 0.998),
                anchor(series, 470, second.high * 1.002),
            ],
            5,
            false,
        )
    {
        overlays.push(overlay);
    }
    if let (Some(first), Some(second)) = (bar(350), bar(475))
        && let Some(overlay) = make_overlay(
            series,
            7,
            core::OverlayKind::FibRetracement,
            vec![
                anchor(series, 350, first.high * 1.002),
                anchor(series, 475, second.low * 0.998),
            ],
            6,
            true,
        )
    {
        overlays.push(overlay);
    }
    overlays
}

/// README/产品展示用组合：上升平行通道（填充）+ 回调段平行直线对 + 蓝色趋势线。
/// 与历史 `--seed-overlays` 的七工具夹具分离，不影响已有验收证据。
fn showcase_overlays(series: &core::Series) -> Vec<core::Overlay> {
    let bar = |index: usize| series.get(index);
    let mut overlays = Vec::new();
    if let (Some(first), Some(second)) = (bar(385), bar(440))
        && let Some(high) = bar(414)
        && let Some(overlay) = make_overlay(
            series,
            1,
            core::OverlayKind::ParallelChannel,
            vec![
                anchor(series, 385, first.low * 0.998),
                anchor(series, 440, second.low * 0.998),
                anchor(series, 414, high.high * 1.002),
            ],
            4,
            false,
        )
    {
        overlays.push(overlay);
    }
    if let (Some(first), Some(second)) = (bar(414), bar(430))
        && let Some(low) = bar(440)
        && let Some(overlay) = make_overlay(
            series,
            2,
            core::OverlayKind::ParallelStraightLine,
            vec![
                anchor(series, 414, first.high * 1.001),
                anchor(series, 430, second.high * 1.001),
                anchor(series, 440, low.low * 0.998),
            ],
            2,
            true,
        )
    {
        let mut overlay = overlay;
        overlay.style.line_width = 1.2;
        overlays.push(overlay);
    }
    if let (Some(low), Some(high)) = (bar(388), bar(479))
        && let Some(overlay) = make_overlay(
            series,
            3,
            core::OverlayKind::TrendLine,
            vec![
                anchor(series, 388, low.low * 0.999),
                anchor(series, 479, high.high * 0.998),
            ],
            0,
            false,
        )
    {
        overlays.push(overlay);
    }
    overlays
}

fn describe_overlay(view: &KLineChartView) -> String {
    let mut out = format!(
        "selected={:?} tool={:?} count={} overlays=[",
        view.selected_overlay(),
        view.active_overlay_tool(),
        view.overlays().len()
    );
    for overlay in view.overlays() {
        out.push_str(&format!(
            " #{} {:?} locked={} visible={} anchors=[",
            overlay.id.0, overlay.kind, overlay.locked, overlay.visible
        ));
        for anchor in &overlay.anchors {
            out.push_str(&format!("({:.3},{:.5})", anchor.time_ms, anchor.price));
        }
        out.push_str("];");
    }
    out.push(']');
    out
}

struct P6OverlayHost {
    chart: Entity<KLineChartView>,
    last_log: String,
}

impl P6OverlayHost {
    fn new(chart: Entity<KLineChartView>) -> Self {
        Self {
            chart,
            last_log: String::new(),
        }
    }
}

impl Render for P6OverlayHost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let log = {
            let view = self.chart.read(cx);
            format!(
                "theme={} display={:?} {} json={}",
                if view.is_light_theme() {
                    "light"
                } else {
                    "dark"
                },
                view.display_options(),
                describe_overlay(view),
                serde_json::to_string(view.overlays())
                    .unwrap_or_else(|error| format!("\"json-error:{error}\""))
            )
        };
        if log != self.last_log {
            println!("[p6-demo] {log}");
            let _ = std::io::stdout().flush();
            self.last_log = log;
        }
        cx.on_next_frame(_window, |_, _window, cx| cx.notify());
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.chart.clone())
    }
}

/// P6 真实窗口宿主入口；由 `basic_candles --p6-demo` 复用已授权的 `basic_candles` 应用。
pub fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seeded = args.iter().any(|arg| arg == "--seed-overlays");
    let showcase = args.iter().any(|arg| arg == "--showcase");
    let Some(series) = build_series() else {
        std::process::exit(1);
    };
    let overlays = if showcase {
        showcase_overlays(&series)
    } else if seeded {
        seed_overlays(&series)
    } else {
        Vec::new()
    };
    let display = core::DisplayOptions {
        price_precision: Some(2),
        volume_precision: None,
        group_thousands: true,
        trim_trailing_zeros: true,
        show_timezone_suffix: true,
    };
    println!(
        "[p6-demo] starting seeded={seeded} showcase={showcase} overlays={} window={WINDOW_WIDTH}x{WINDOW_HEIGHT} theme=dark theme_toggle=true display={display:?}",
        overlays.len()
    );
    application().run(move |cx| {
        let window_bounds = Bounds::centered(
            None,
            size(px(WINDOW_WIDTH as f32), px(WINDOW_HEIGHT as f32)),
            cx,
        );
        let series_for_window = series.clone();
        let overlays_for_window = overlays.clone();
        let display_for_window = display;
        let title = if showcase {
            "KLineGP · 画线工作台"
        } else {
            "KLineGP · p7_polish_demo"
        };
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
                    overlay_toolbar: true,
                    theme_toggle: true,
                    display: display_for_window,
                    time_zone: core::ChartTimeZone::fixed(
                        core::TimeZoneOffset::new(480).unwrap_or(core::TimeZoneOffset::UTC),
                    ),
                    diagnostics: false,
                    ..ChartConfig::single_pane()
                };
                let empty = core::Series::new(DEMO_SYMBOL, core::Period::Min1);
                let chart =
                    cx.new(|cx| KLineChartView::new(empty, config, core::Theme::dark(), cx));
                chart.update(cx, |view, cx| {
                    view.set_data(series_for_window, cx);
                    if !overlays_for_window.is_empty() {
                        match view.replace_overlays(overlays_for_window.clone(), cx) {
                            Ok(()) => {
                                println!("[p6-demo] seeded {} overlays", overlays_for_window.len())
                            }
                            Err(error) => eprintln!("[p6-demo] seed failed: {error}"),
                        }
                    }
                });
                cx.new(|_| P6OverlayHost::new(chart))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
