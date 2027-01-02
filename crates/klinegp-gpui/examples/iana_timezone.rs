//! IANA time zone / DST manual acceptance example (`iana-timezone` feature).
//!
//! Renders 15-minute synthetic bars from 2024-03-10 05:00Z to 09:00Z with
//! `ChartTimeZone::iana("America/New_York")` and `show_timezone_suffix = true`.
//! The 2024-03-10 spring-forward transition happens at 07:00Z: local labels jump
//! from 01:xx (UTC-5) to 03:00 (UTC-4) and no 02:xx label appears. Hovering a bar
//! before/after the transition shows the tooltip suffix `UTC-5` / `UTC-4`.
//!
//! Run:
//! `cargo run -p klinegp-gpui --example iana_timezone --features iana-timezone`
//!
//! Optional: pass `--crosshair-index <N>` to inject a crosshair over bar `N`
//! after the first frame (for example `4` = 06:00Z / 01:00 UTC-5 and `8` =
//! 07:00Z / 03:00 UTC-4) so the OHLC tooltip is visible in screenshots.

use gpui::{
    Bounds, Context, Entity, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_platform::application;
use klinegp_core as core;
use klinegp_gpui::{ChartConfig, KLineChartView};

const DEMO_SYMBOL: &str = "IANA-DST-DEMO";
const DEMO_BARS: usize = 17;
/// 2024-03-10 05:00:00Z in UTC milliseconds; 15-minute bars end at 09:00Z.
const START_TS: i64 = 1_710_046_800_000;
const BAR_MS: i64 = 15 * 60_000;
const WINDOW_WIDTH: f64 = 1_200.0;
const WINDOW_HEIGHT: f64 = 620.0;
const BAR_WIDTH: f64 = 60.0;

fn generate_bars() -> Vec<core::Bar> {
    let mut bars = Vec::with_capacity(DEMO_BARS);
    let mut prev_close = 100.0_f64;
    for index in 0..DEMO_BARS {
        let i = index as f64;
        let open = prev_close;
        let close = 100.0 + i * 0.22 + (i * 0.55).sin() * 1.6;
        let high = open.max(close) + 0.7 + (i * 0.83).sin().abs() * 0.6;
        let low = open.min(close) - 0.7 - (i * 0.61).cos().abs() * 0.6;
        let volume = 1_500.0 + (i * 0.37).sin().abs() * 2_500.0;
        prev_close = close;
        bars.push(core::Bar {
            ts: START_TS + index as i64 * BAR_MS,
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
    match core::Series::from_closed(DEMO_SYMBOL, core::Period::Min15, generate_bars()) {
        Ok(series) => Some(series),
        Err(error) => {
            eprintln!("[iana_timezone] failed to build series: {error}");
            None
        }
    }
}

struct IanaTimeZoneHost {
    chart: Entity<KLineChartView>,
    crosshair_index: Option<usize>,
    injected: bool,
}

impl IanaTimeZoneHost {
    /// Inject one programmatic `MouseMove` over the requested bar so the OHLC
    /// tooltip can be captured in a real-window screenshot without OS input.
    fn inject_crosshair(&mut self, cx: &mut Context<Self>) {
        let Some(index) = self.crosshair_index else {
            return;
        };
        if self.injected {
            return;
        }
        self.injected = true;
        let view = self.chart.read(cx);
        let Some(bar) = view.series().get(index) else {
            eprintln!("[iana_timezone] crosshair index {index} is out of range");
            return;
        };
        let Some(pos) = view.convert_to_pixel(core::PaneId(0), index as f64, bar.close) else {
            eprintln!("[iana_timezone] crosshair index {index} is not mappable yet");
            return;
        };
        let zone = view.time_zone().clone();
        let tooltip = zone.format_tooltip_time(bar.ts, true);
        let consumed = self.chart.update(cx, |view, cx| {
            view.handle_input_event(core::InputEvent::MouseMove { pos, pressed: None }, cx)
        });
        println!(
            "[iana_timezone] injected crosshair index={index} ts={} pos=({:.1},{:.1}) tooltip=\"{tooltip}\" consumed={consumed}",
            bar.ts, pos.x, pos.y
        );
    }
}

impl Render for IanaTimeZoneHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.crosshair_index.is_some() && !self.injected {
            cx.on_next_frame(window, |this, _window, cx| {
                this.inject_crosshair(cx);
            });
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.chart.clone())
    }
}

fn parse_crosshair_index() -> Option<usize> {
    let args: Vec<String> = std::env::args().collect();
    let position = args.iter().position(|arg| arg == "--crosshair-index")?;
    args.get(position + 1)?.parse().ok()
}

fn main() {
    let Some(series) = build_series() else {
        std::process::exit(1);
    };
    let zone = match core::ChartTimeZone::iana("America/New_York") {
        Ok(zone) => zone,
        Err(error) => {
            eprintln!("[iana_timezone] failed to resolve America/New_York: {error}");
            std::process::exit(1);
        }
    };
    let crosshair_index = parse_crosshair_index();
    println!(
        "[iana_timezone] symbol={DEMO_SYMBOL} period=15m bars={} zone={} identifier={:?} window={WINDOW_WIDTH}x{WINDOW_HEIGHT} crosshair_index={crosshair_index:?}",
        series.len(),
        zone.label_at(START_TS),
        zone.identifier()
    );
    for index in 0..series.len() {
        if let Some(bar) = series.get(index) {
            println!(
                "[iana_timezone] bar {:02} ts={} local=\"{}\" label={}",
                index,
                bar.ts,
                zone.format_tooltip_time(bar.ts, false),
                zone.label_at(bar.ts)
            );
        }
    }
    let display = core::DisplayOptions {
        show_timezone_suffix: true,
        ..core::DisplayOptions::default()
    };
    application().run(move |cx| {
        let window_bounds = Bounds::centered(
            None,
            size(px(WINDOW_WIDTH as f32), px(WINDOW_HEIGHT as f32)),
            cx,
        );
        let series_for_window = series.clone();
        let zone_for_window = zone.clone();
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(window_bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("KLineGP · IANA time zone / DST · America/New_York".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| {
                let config = ChartConfig {
                    bar_width: BAR_WIDTH,
                    display,
                    time_zone: zone_for_window,
                    ..ChartConfig::single_pane()
                };
                let empty = core::Series::new(DEMO_SYMBOL, core::Period::Min15);
                let chart =
                    cx.new(|cx| KLineChartView::new(empty, config, core::Theme::dark(), cx));
                chart.update(cx, |view, cx| {
                    view.set_data(series_for_window, cx);
                });
                cx.new(|_cx| IanaTimeZoneHost {
                    chart,
                    crosshair_index,
                    injected: false,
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
    fn example_series_crosses_the_spring_forward_transition() {
        let series = build_series().unwrap_or_else(|| panic!("valid generated data"));
        assert_eq!(series.len(), DEMO_BARS);
        let first = series.get(0).unwrap_or_else(|| panic!("first bar"));
        let last = series
            .get(DEMO_BARS - 1)
            .unwrap_or_else(|| panic!("last bar"));
        assert_eq!(first.ts, 1_710_046_800_000);
        assert_eq!(last.ts, 1_710_061_200_000);
        let zone = core::ChartTimeZone::iana("America/New_York")
            .unwrap_or_else(|error| panic!("America/New_York resolves: {error}"));
        // 06:45Z (index 7) is 01:45 EST (-5); 07:00Z (index 8) jumps to 03:00 EDT (-4).
        let before = series.get(7).unwrap_or_else(|| panic!("bar 7")).ts;
        let after = series.get(8).unwrap_or_else(|| panic!("bar 8")).ts;
        assert_eq!(before, 1_710_053_100_000);
        assert_eq!(after, 1_710_054_000_000);
        assert_eq!(zone.label_at(before), "UTC-5");
        assert_eq!(zone.label_at(after), "UTC-4");
        assert_eq!(
            zone.format_tooltip_time(before, true),
            "2024-03-10 01:45 UTC-5"
        );
        assert_eq!(
            zone.format_tooltip_time(after, true),
            "2024-03-10 03:00 UTC-4"
        );
        // Historical LMT seconds are truncated toward zero; out-of-range timestamps
        // fall back to UTC instead of panicking.
        assert_eq!(zone.label_at(i64::MAX), "UTC");
    }
}
