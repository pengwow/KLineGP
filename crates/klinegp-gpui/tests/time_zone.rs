#![cfg(feature = "gpui-test-support")]
//! 图表级时区设置：GPUI 场景接线与 setter 失效语义。

use std::sync::Arc;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use klinegp_core::{
    Bar, ChartTimeZone, DisplayOptions, MIN_TIME_LABEL_SPACING, Period, Series, SymbolId, Theme,
    TimeZoneOffset, TimeZoneResolver, Viewport, time_ticks_with_zone,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const SYMBOL: &str = "T3-TIME-ZONE";
const START_MS: i64 = 1_704_067_200_000;
const BAR_MS: i64 = 60_000;
const SWITCH_BARS: usize = 10;

fn tz(minutes: i32) -> TimeZoneOffset {
    TimeZoneOffset::new(minutes).expect("valid timezone offset")
}

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let close = 100.0 + (i % 17) as f64 * 0.45;
            Bar {
                ts: START_MS + i as i64 * BAR_MS,
                open: close - 0.2,
                high: close + 0.6,
                low: close - 0.6,
                close,
                volume: 900.0 + (i % 11) as f64 * 70.0,
            }
        })
        .collect();
    Series::from_closed(SymbolId(SYMBOL.to_owned()), Period::Min1, bars)
        .expect("valid deterministic series")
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

/// 把指针移到主图中点并返回跨在十字光标上的系列与 bar 下标。
fn hover_center(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> (Series, usize) {
    let plot = solved(cx, view).panes[0].plot;
    cx.simulate_mouse_move(
        point(
            px((plot.left() + plot.width * 0.5) as f32),
            px((plot.top() + plot.height * 0.5) as f32),
        ),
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
fn set_time_zone_invalidates_only_on_change_and_changes_axis_and_tooltip(cx: &mut TestAppContext) {
    let zone_480 = ChartTimeZone::fixed(tz(480));
    let zone_neg300 = ChartTimeZone::fixed(tz(-300));
    let display = DisplayOptions {
        show_timezone_suffix: true,
        ..DisplayOptions::default()
    };
    let config = ChartConfig {
        time_zone: zone_480.clone(),
        display,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), config, Theme::dark(), cx)
    });
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.time_zone().clone()),
        zone_480,
        "constructor time_zone is observable through the getter"
    );

    let series = snapshot(cx, &view, |view| view.series().clone());
    let vp = viewport(cx, &view);
    let plot = solved(cx, &view).panes[0].plot;
    let ticks_480 = time_ticks_with_zone(
        &series,
        &vp,
        plot,
        MIN_TIME_LABEL_SPACING,
        &display,
        &zone_480,
    );
    assert!(!ticks_480.is_empty(), "visible time ticks expected");
    let texts = scene_texts(cx, &view);
    for tick in &ticks_480 {
        assert!(
            texts.contains(&tick.label),
            "UTC+8 tick {} missing from scene: {texts:?}",
            tick.label
        );
    }

    let (series, index) = hover_center(cx, &view);
    let bar = series.get(index).expect("crosshair points at a bar");
    let tooltip_480 = zone_480.format_tooltip_time(bar.ts, true);
    assert!(tooltip_480.ends_with(" UTC+8"), "suffix: {tooltip_480}");
    let texts = scene_texts(cx, &view);
    assert!(
        texts.contains(&tooltip_480),
        "UTC+8 tooltip time missing: {texts:?}"
    );

    let scene_before = snapshot(cx, &view, |view| view.scene_for_tests()).expect("scene");
    assert!(view.update(cx, |view, cx| view.set_time_zone(zone_neg300.clone(), cx)));
    assert_eq!(
        snapshot(cx, &view, |view| view.time_zone().clone()),
        zone_neg300
    );
    draw(cx);
    let scene_after = snapshot(cx, &view, |view| view.scene_for_tests()).expect("scene");
    assert!(
        !Arc::ptr_eq(&scene_before, &scene_after),
        "a time zone change invalidates the scene cache"
    );
    let texts = scene_texts(cx, &view);
    let vp = viewport(cx, &view);
    let plot = solved(cx, &view).panes[0].plot;
    let ticks_neg300 = time_ticks_with_zone(
        &series,
        &vp,
        plot,
        MIN_TIME_LABEL_SPACING,
        &display,
        &zone_neg300,
    );
    assert!(!ticks_neg300.is_empty());
    for tick in &ticks_neg300 {
        assert!(
            texts.contains(&tick.label),
            "UTC-5 tick {} missing from scene: {texts:?}",
            tick.label
        );
    }
    let tooltip_neg300 = zone_neg300.format_tooltip_time(bar.ts, true);
    assert!(
        tooltip_neg300.ends_with(" UTC-5"),
        "suffix: {tooltip_neg300}"
    );
    assert!(
        texts.contains(&tooltip_neg300),
        "UTC-5 tooltip time missing: {texts:?}"
    );
    assert!(
        !texts.contains(&tooltip_480),
        "old UTC+8 tooltip time must disappear: {texts:?}"
    );
    for tick in &ticks_480 {
        assert!(
            !texts.contains(&tick.label),
            "old UTC+8 axis label {} must disappear: {texts:?}",
            tick.label
        );
    }

    // 相同值：返回 false、不失效场景缓存，重复 draw 复用同一 Scene。
    assert!(!view.update(cx, |view, cx| view.set_time_zone(zone_neg300.clone(), cx)));
    draw(cx);
    let scene_noop = snapshot(cx, &view, |view| view.scene_for_tests()).expect("scene");
    assert!(
        Arc::ptr_eq(&scene_after, &scene_noop),
        "no-op set_time_zone keeps the cached scene"
    );

    // 仅改数字展示选项：时间标签与 tooltip 仍按 -300 时区。
    let new_display = DisplayOptions {
        price_precision: Some(2),
        group_thousands: false,
        ..display
    };
    assert!(view.update(cx, |view, cx| view.set_display_options(new_display, cx)));
    draw(cx);
    let texts = scene_texts(cx, &view);
    let vp = viewport(cx, &view);
    let plot = solved(cx, &view).panes[0].plot;
    let ticks_still = time_ticks_with_zone(
        &series,
        &vp,
        plot,
        MIN_TIME_LABEL_SPACING,
        &new_display,
        &zone_neg300,
    );
    assert!(!ticks_still.is_empty());
    for tick in &ticks_still {
        assert!(
            texts.contains(&tick.label),
            "display-only update kept UTC-5 tick {}: {texts:?}",
            tick.label
        );
    }
    assert!(
        texts.contains(&tooltip_neg300),
        "display-only update kept the UTC-5 tooltip: {texts:?}"
    );
    assert!(!texts.contains(&tooltip_480));
}

/// 测试用逐时间戳规则时区：取最后一个 `start <= utc_ms` 的步骤偏移。
struct StepZone {
    steps: Vec<(i64, TimeZoneOffset)>,
}

impl TimeZoneResolver for StepZone {
    fn offset_at(&self, utc_ms: i64) -> TimeZoneOffset {
        self.steps
            .iter()
            .rev()
            .find(|(start, _)| utc_ms >= *start)
            .map(|(_, offset)| *offset)
            .unwrap_or(TimeZoneOffset::UTC)
    }
}

fn step_zone() -> StepZone {
    StepZone {
        steps: vec![
            (0, tz(0)),
            (START_MS + SWITCH_BARS as i64 * BAR_MS, tz(120)),
        ],
    }
}

#[gpui::test]
fn resolver_zone_equality_and_scene_labels(cx: &mut TestAppContext) {
    let resolver = Arc::new(step_zone());
    let config_zone = ChartTimeZone::resolver(resolver.clone());
    let config = ChartConfig {
        time_zone: config_zone.clone(),
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), config, Theme::dark(), cx)
    });
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.time_zone().clone()),
        config_zone
    );
    // 同一 Arc 的克隆相等：no-op。
    assert!(!view.update(cx, |view, cx| {
        view.set_time_zone(ChartTimeZone::resolver(resolver.clone()), cx)
    }));
    // 等价但不同实例：不相等，必须切换。
    let other = ChartTimeZone::resolver(Arc::new(step_zone()));
    assert!(view.update(cx, |view, cx| view.set_time_zone(other.clone(), cx)));
    assert_eq!(snapshot(cx, &view, |view| view.time_zone().clone()), other);

    // 让可见区间跨过切换点（bar 10）：16 根可见、右界 12。
    let plot = solved(cx, &view).panes[0].plot;
    let vp = viewport(cx, &view);
    view.update(cx, |view, cx| {
        view.set_viewport(
            Viewport {
                right: 12.0,
                bar_width: plot.width / 16.0,
                right_padding_ratio: vp.right_padding_ratio,
            },
            cx,
        )
    });
    draw(cx);

    let view_zone = snapshot(cx, &view, |view| view.time_zone().clone());
    let series = snapshot(cx, &view, |view| view.series().clone());
    let display = snapshot(cx, &view, |view| *view.display_options());
    let vp = viewport(cx, &view);
    let plot = solved(cx, &view).panes[0].plot;
    let ticks = time_ticks_with_zone(
        &series,
        &vp,
        plot,
        MIN_TIME_LABEL_SPACING,
        &display,
        &view_zone,
    );
    assert!(
        ticks.iter().any(|tick| tick.index < SWITCH_BARS),
        "need a tick before the switch: {ticks:?}"
    );
    assert!(
        ticks.iter().any(|tick| tick.index >= SWITCH_BARS),
        "need a tick at/after the switch: {ticks:?}"
    );
    let utc_ticks = time_ticks_with_zone(
        &series,
        &vp,
        plot,
        MIN_TIME_LABEL_SPACING,
        &display,
        &ChartTimeZone::fixed(TimeZoneOffset::UTC),
    );
    let plus_ticks = time_ticks_with_zone(
        &series,
        &vp,
        plot,
        MIN_TIME_LABEL_SPACING,
        &display,
        &ChartTimeZone::fixed(tz(120)),
    );
    for tick in &ticks {
        let expected = if tick.index < SWITCH_BARS {
            &utc_ticks
        } else {
            &plus_ticks
        };
        let matched = expected
            .iter()
            .find(|candidate| candidate.index == tick.index)
            .expect("same tick indices for every zone");
        assert_eq!(
            tick.label, matched.label,
            "tick {} must use its own timestamp offset",
            tick.index
        );
    }
    let texts = scene_texts(cx, &view);
    for tick in &ticks {
        assert!(
            texts.contains(&tick.label),
            "resolver tick {} missing from scene: {texts:?}",
            tick.label
        );
    }
    let after_switch = ticks
        .iter()
        .find(|tick| tick.index >= SWITCH_BARS)
        .expect("tick after switch");
    let after_index = after_switch.index;
    let after_label = plus_ticks
        .iter()
        .find(|tick| tick.index == after_index)
        .expect("plus tick")
        .label
        .clone();
    let utc_label = utc_ticks
        .iter()
        .find(|tick| tick.index == after_index)
        .expect("utc tick")
        .label
        .clone();
    assert_ne!(after_label, utc_label, "+120 shifts the post-switch label");

    // 恢复固定 UTC：返回 true，场景用 UTC 标签且 +120 标签消失。
    assert!(view.update(cx, |view, cx| {
        view.set_time_zone(ChartTimeZone::fixed(TimeZoneOffset::UTC), cx)
    }));
    assert_eq!(
        snapshot(cx, &view, |view| view.time_zone().clone()),
        ChartTimeZone::fixed(TimeZoneOffset::UTC)
    );
    draw(cx);
    let texts = scene_texts(cx, &view);
    let vp = viewport(cx, &view);
    let plot = solved(cx, &view).panes[0].plot;
    let restored = time_ticks_with_zone(
        &series,
        &vp,
        plot,
        MIN_TIME_LABEL_SPACING,
        &display,
        &ChartTimeZone::fixed(TimeZoneOffset::UTC),
    );
    for tick in &restored {
        assert!(
            texts.contains(&tick.label),
            "UTC tick {} missing after restore: {texts:?}",
            tick.label
        );
    }
    assert!(
        !texts.contains(&after_label),
        "old resolver label {after_label} must disappear: {texts:?}"
    );
}
