#![cfg(all(feature = "gpui-test-support", feature = "iana-timezone"))]
//! Feature `iana-timezone`：GPUI View 跨春令切换的轴标签与 tooltip 时区后缀。

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use klinegp_core::{
    Bar, ChartTimeZone, DisplayOptions, MIN_TIME_LABEL_SPACING, Period, Series, SymbolId, Theme,
    TimeZoneOffset, Viewport, index_to_x, time_ticks_with_zone,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const SYMBOL: &str = "T5-IANA-GPUI";
/// 2024-03-10T00:00:00Z；120 根 15m 覆盖 2024-03-10T07:00:00Z 春季跳变。
const START_MS: i64 = 1_710_028_800_000;
const BAR_MS: i64 = 15 * 60_000;
const BAR_COUNT: usize = 120;

fn make_series() -> Series {
    let bars: Vec<Bar> = (0..BAR_COUNT)
        .map(|index| {
            let close = 100.0 + (index % 17) as f64 * 0.45;
            Bar {
                ts: START_MS + index as i64 * BAR_MS,
                open: close - 0.2,
                high: close + 0.6,
                low: close - 0.6,
                close,
                volume: 900.0 + (index % 11) as f64 * 70.0,
            }
        })
        .collect();
    Series::from_closed(SymbolId(SYMBOL.to_owned()), Period::Min15, bars)
        .expect("valid deterministic 15m series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn snapshot<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn solved(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> klinegp_core::SolvedLayout {
    snapshot(cx, view, |view| {
        view.solved_layout()
            .expect("a draw must have cached a solved layout")
    })
}

fn viewport(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Viewport {
    snapshot(cx, view, |view| view.viewport())
}

fn scene_texts(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<String> {
    snapshot(cx, view, |view| view.scene_texts_for_tests())
}

/// 把指针移到指定 bar 的 x 中心并返回跨在十字光标上的系列与 bar 下标。
fn hover_bar(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    target_index: usize,
) -> (Series, usize) {
    let plot = solved(cx, view).panes[0].plot;
    let vp = viewport(cx, view);
    let x = index_to_x(&vp, target_index as f64, plot);
    cx.simulate_mouse_move(
        point(px(x as f32), px((plot.top() + plot.height * 0.5) as f32)),
        None,
        Modifiers::none(),
    );
    draw(cx);
    let crosshair = snapshot(cx, view, |view| view.state().crosshair())
        .expect("pointer hover sets a crosshair");
    let series = snapshot(cx, view, |view| view.series().clone());
    (series, crosshair.index)
}

#[gpui::test]
fn iana_view_renders_dst_labels_and_tooltip_suffix(cx: &mut TestAppContext) {
    let zone = ChartTimeZone::iana("America/New_York").expect("iana");
    let display = DisplayOptions {
        show_timezone_suffix: true,
        ..DisplayOptions::default()
    };
    let config = ChartConfig {
        time_zone: zone.clone(),
        display,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(), config, Theme::dark(), cx)
    });
    assert_eq!(
        snapshot(cx, &view, |view| {
            view.time_zone().identifier().map(str::to_owned)
        }),
        Some("America/New_York".to_owned()),
        "ChartConfig.time_zone is observable through the view getter"
    );
    draw(cx);

    let series = snapshot(cx, &view, |view| view.series().clone());
    let vp = viewport(cx, &view);
    let plot = solved(cx, &view).panes[0].plot;
    let ticks = time_ticks_with_zone(&series, &vp, plot, MIN_TIME_LABEL_SPACING, &display, &zone);
    assert!(!ticks.is_empty(), "visible IANA time ticks expected");
    let expected_labels: Vec<&str> = ticks.iter().map(|tick| tick.label.as_str()).collect();
    assert!(
        expected_labels.iter().any(|label| label.starts_with("03:")),
        "spring-forward must show 03:xx labels: {expected_labels:?}"
    );
    assert!(
        expected_labels
            .iter()
            .all(|label| !label.starts_with("02:")),
        "spring-forward must not show 02:xx labels: {expected_labels:?}"
    );
    let texts = scene_texts(cx, &view);
    for tick in &ticks {
        assert!(
            texts.contains(&tick.label),
            "IANA tick {} missing from scene: {texts:?}",
            tick.label
        );
    }

    // 悬停切换后的 bar（下标 32 = 2024-03-10T08:00:00Z，本地 04:00 EDT）。
    let (series, index) = hover_bar(cx, &view, 32);
    assert_eq!(index, 32, "pointer at bar 32 x-center hits bar 32");
    let bar = series.get(index).expect("crosshair points at a bar");
    assert!(
        bar.ts >= 1_710_054_000_000,
        "hovered bar is after DST switch"
    );
    assert_eq!(
        zone.offset_at(bar.ts),
        TimeZoneOffset::new(-240).expect("valid UTC-4 offset")
    );
    let tooltip = zone.format_tooltip_time(bar.ts, true);
    assert!(tooltip.ends_with(" UTC-4"), "tooltip suffix: {tooltip}");
    let texts = scene_texts(cx, &view);
    let rendered = texts
        .iter()
        .find(|text| text.contains(&tooltip))
        .unwrap_or_else(|| panic!("IANA tooltip {tooltip} missing from scene: {texts:?}"));
    assert!(
        rendered.ends_with(" UTC-4"),
        "rendered tooltip keeps its UTC-4 suffix: {rendered}"
    );
}
