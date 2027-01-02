#![cfg(feature = "gpui-test-support")]
//! P26 轴刻度格式化：双轴/时间上下文、运行时切换、默认恢复与配置预置。

use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    AxisTickFormatters, Bar, ChartLayout, ChartTimeZone, DisplayOptions, IndicatorBinding,
    IndicatorId, IndicatorKey, PaneId, Period, PriceLabelContext, PriceScaleMode, Series, SymbolId,
    Theme, TimeLabelContext, TimeZoneOffset, YAxis, YAxisId, YAxisSide,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const PANE: PaneId = PaneId(0);
const SECONDARY: YAxisId = YAxisId(1);
const SYMBOL: &str = "P26-FMT";
const START_MS: i64 = 1_704_067_200_000;
const BAR_MS: i64 = 60_000;

fn make_series(count: usize, period: Period) -> Series {
    let bars: Vec<Bar> = (0..count)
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
    Series::from_closed(SymbolId(SYMBOL.to_owned()), period, bars)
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

fn two_axis_config(primary: YAxis, secondary: YAxis) -> ChartConfig {
    let mut layout = ChartLayout::single_main();
    layout.panes[0].y_axes = vec![primary, secondary];
    layout.panes[0].indicators = vec![IndicatorId(0), IndicatorId(1)];
    ChartConfig {
        layout,
        indicators: vec![
            IndicatorBinding {
                id: IndicatorId(0),
                pane: PANE,
                key: IndicatorKey::ma(5),
                y_axis_id: None,
            },
            IndicatorBinding {
                id: IndicatorId(1),
                pane: PANE,
                key: IndicatorKey::vol(),
                y_axis_id: Some(SECONDARY),
            },
        ],
        ..ChartConfig::single_pane()
    }
}

#[gpui::test]
fn custom_price_and_time_formatters_cover_both_axes_and_restore_exactly(cx: &mut TestAppContext) {
    let primary = YAxis::right_linear().with_range(90.0, 170.0);
    let secondary = YAxis::new(SECONDARY, YAxisSide::Right, PriceScaleMode::Log);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(90, Period::Min1),
            two_axis_config(primary, secondary),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let baseline_texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    assert!(
        !baseline_texts.iter().any(|text| text.starts_with("P# ")
            || text.starts_with("S# ")
            || text.starts_with("T# "))
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.tick_formatters().clone()),
        AxisTickFormatters::default()
    );
    let viewport_before = snapshot(cx, &view, |view| view.viewport());
    let keys_before = snapshot(cx, &view, |view| {
        view.indicators()
            .entries()
            .iter()
            .map(|entry| entry.builtin_key().cloned().expect("builtin indicator"))
            .collect::<Vec<_>>()
    });
    let scene_baseline =
        snapshot(cx, &view, |view| view.scene_for_tests()).expect("baseline scene");

    let price_calls = Arc::new(Mutex::new(Vec::<PriceLabelContext>::new()));
    let time_calls = Arc::new(Mutex::new(Vec::<TimeLabelContext>::new()));
    let seen_price = Arc::clone(&price_calls);
    let seen_time = Arc::clone(&time_calls);
    let formatters = AxisTickFormatters::new()
        .with_price(move |context, fallback| {
            seen_price.lock().expect("price calls").push(context);
            if context.axis_id == YAxisId::PRIMARY {
                format!("P# {fallback}")
            } else if context.axis_id == SECONDARY {
                format!("S# {:.0}", context.value)
            } else {
                format!("O# {fallback}")
            }
        })
        .with_time(move |context, _fallback| {
            seen_time.lock().expect("time calls").push(context);
            format!("T# {} {}", context.index, context.timestamp_ms)
        });
    assert!(view.update(cx, |view, cx| {
        view.set_tick_formatters(formatters.clone(), cx)
    }));
    assert_eq!(
        snapshot(cx, &view, |view| view.tick_formatters().clone()),
        formatters
    );
    assert!(!view.update(cx, |view, cx| {
        view.set_tick_formatters(formatters.clone(), cx)
    }));
    draw(cx);
    let custom_texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    assert!(custom_texts.iter().any(|text| text.starts_with("P# ")));
    assert!(custom_texts.iter().any(|text| text.starts_with("S# ")));
    assert!(custom_texts.iter().any(|text| text.starts_with("T# ")));
    assert!(!custom_texts.iter().any(|text| text.starts_with("O# ")));
    let scene_custom = snapshot(cx, &view, |view| view.scene_for_tests()).expect("custom scene");
    assert!(!Arc::ptr_eq(&scene_baseline, &scene_custom));

    let price_seen = price_calls.lock().expect("price calls").clone();
    assert!(!price_seen.is_empty());
    assert!(
        price_seen
            .iter()
            .all(|context| context.pane == PANE && context.value.is_finite())
    );
    assert!(price_seen.iter().any(
        |context| context.axis_id == YAxisId::PRIMARY && context.mode == PriceScaleMode::Linear
    ));
    assert!(
        price_seen
            .iter()
            .any(|context| context.axis_id == SECONDARY && context.mode == PriceScaleMode::Log)
    );
    let time_seen = time_calls.lock().expect("time calls").clone();
    assert!(!time_seen.is_empty());
    for context in &time_seen {
        assert_eq!(context.period, Period::Min1);
        assert_eq!(context.timezone, TimeZoneOffset::UTC);
        assert!(context.index < 90);
        assert_eq!(
            context.timestamp_ms,
            START_MS + context.index as i64 * BAR_MS
        );
        assert!(
            custom_texts
                .iter()
                .any(|text| text == &format!("T# {} {}", context.index, context.timestamp_ms))
        );
    }
    assert_eq!(
        custom_texts
            .iter()
            .filter(|text| text.starts_with("T# "))
            .count(),
        time_seen.len(),
        "each rendered time tick uses the custom label once"
    );
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport_before);
    let keys_after = snapshot(cx, &view, |view| {
        view.indicators()
            .entries()
            .iter()
            .map(|entry| entry.builtin_key().cloned().expect("builtin indicator"))
            .collect::<Vec<_>>()
    });
    assert_eq!(keys_after, keys_before);
    assert_eq!(snapshot(cx, &view, |view| view.series().len()), 90);

    assert!(view.update(cx, |view, cx| {
        view.set_tick_formatters(AxisTickFormatters::default(), cx)
    }));
    assert!(!view.update(cx, |view, cx| {
        view.set_tick_formatters(AxisTickFormatters::default(), cx)
    }));
    draw(cx);
    let reset_texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    assert_eq!(
        reset_texts, baseline_texts,
        "empty formatter restores exact built-in labels"
    );
    let scene_reset = snapshot(cx, &view, |view| view.scene_for_tests()).expect("reset scene");
    assert!(!Arc::ptr_eq(&scene_custom, &scene_reset));
}

#[gpui::test]
fn config_time_formatter_uses_chart_time_zone_and_survives_display_update(cx: &mut TestAppContext) {
    let time_calls = Arc::new(Mutex::new(Vec::<TimeLabelContext>::new()));
    let seen = Arc::clone(&time_calls);
    let formatters = AxisTickFormatters::new().with_time(move |context, _fallback| {
        seen.lock().expect("time calls").push(context);
        format!(
            "@{}:{}#{}",
            context.timezone.minutes(),
            context.index,
            context.timestamp_ms
        )
    });
    let timezone = TimeZoneOffset::new(480).expect("valid +8 timezone");
    let config = ChartConfig {
        time_zone: ChartTimeZone::fixed(timezone),
        tick_formatters: formatters.clone(),
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(60, Period::Hour1), config, Theme::dark(), cx)
    });
    assert_eq!(
        snapshot(cx, &view, |view| view.tick_formatters().clone()),
        formatters
    );
    draw(cx);
    let first_texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    let first_calls = time_calls.lock().expect("time calls").clone();
    assert!(!first_calls.is_empty());
    for context in &first_calls {
        assert_eq!(context.period, Period::Hour1);
        assert_eq!(context.timezone.minutes(), 480);
        assert!(context.index < 60);
        assert_eq!(
            context.timestamp_ms,
            START_MS + context.index as i64 * BAR_MS
        );
        assert!(
            first_texts.iter().any(|text| {
                text == &format!("@480:{}#{}", context.index, context.timestamp_ms)
            })
        );
    }
    assert_eq!(
        first_texts
            .iter()
            .filter(|text| text.starts_with("@480:"))
            .count(),
        first_calls.len()
    );
    assert!(
        first_texts.iter().any(|text| !text.starts_with('@')),
        "price ticks stay on the built-in formatter when only time is customized"
    );

    time_calls.lock().expect("time calls").clear();
    let new_timezone = TimeZoneOffset::new(-300).expect("valid -5 timezone");
    // 仅改数字展示选项：图表时区不随之改变，回调上下文仍为 +8。
    assert!(view.update(cx, |view, cx| {
        view.set_display_options(
            DisplayOptions {
                price_precision: Some(2),
                ..DisplayOptions::default()
            },
            cx,
        )
    }));
    draw(cx);
    let display_texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    let display_calls = time_calls.lock().expect("time calls").clone();
    assert!(!display_calls.is_empty());
    assert!(
        display_calls
            .iter()
            .all(|context| context.timezone == timezone)
    );
    assert!(display_calls.iter().any(|context| {
        display_texts
            .iter()
            .any(|text| text == &format!("@480:{}#{}", context.index, context.timestamp_ms))
    }));
    assert!(
        !display_texts.iter().any(|text| text.starts_with("@-300:")),
        "display-only update must not change the chart time zone"
    );

    time_calls.lock().expect("time calls").clear();
    assert!(view.update(cx, |view, cx| {
        view.set_time_zone(ChartTimeZone::fixed(new_timezone), cx)
    }));
    draw(cx);
    let second_texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    let second_calls = time_calls.lock().expect("time calls").clone();
    assert!(!second_calls.is_empty());
    assert!(
        second_calls
            .iter()
            .all(|context| context.timezone == new_timezone)
    );
    assert!(second_calls.iter().any(|context| {
        second_texts
            .iter()
            .any(|text| text == &format!("@-300:{}#{}", context.index, context.timestamp_ms))
    }));
    assert!(!second_texts.iter().any(|text| text.starts_with("@480:")));
    assert_eq!(snapshot(cx, &view, |view| view.series().len()), 60);
}
