#![cfg(feature = "gpui-test-support")]
//! 秒、年与自定义周期的双语无障碍摘要。

use gpui::{TestAppContext, VisualTestContext};
use klinegp_core::{Bar, Locale, Period, PeriodSpec, PeriodUnit, Series, SymbolId, Theme};
use klinegp_gpui::{ChartConfig, KLineChartView};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

fn make_series(period: Period) -> Series {
    let bars: Vec<Bar> = (0..5)
        .map(|index| Bar {
            ts: BASE_TS + index as i64 * STEP_MS,
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: 1000.0 + index as f64,
        })
        .collect();
    Series::from_closed(SymbolId::from("P44-PERIOD"), period, bars).expect("valid test series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn summary_for(cx: &mut TestAppContext, period: Period, locale: Locale) -> String {
    let mut config = ChartConfig::single_pane();
    config.locale = locale;
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(period), config, Theme::dark(), cx)
    });
    draw(cx);
    cx.update(|_, cx| view.read_with(cx, |view, _| view.accessibility_summary().to_string()))
}

#[gpui::test]
fn period_summary_covers_seconds_year_and_custom(cx: &mut TestAppContext) {
    let second = Period::Second5;
    assert!(summary_for(cx, second, Locale::ZhCn).contains("5 秒"));
    assert!(summary_for(cx, second, Locale::EnUs).contains("5 seconds"));
    for (period, zh, en) in [
        (Period::Second1, "1 秒", "1 second"),
        (Period::Second15, "15 秒", "15 seconds"),
        (Period::Second30, "30 秒", "30 seconds"),
    ] {
        assert!(summary_for(cx, period, Locale::ZhCn).contains(zh));
        assert!(summary_for(cx, period, Locale::EnUs).contains(en));
    }

    let year = Period::Year1;
    assert!(summary_for(cx, year, Locale::ZhCn).contains("年线"));
    assert!(summary_for(cx, year, Locale::EnUs).contains("1 year"));

    let custom = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Minute,
        span: 2,
    });
    assert!(summary_for(cx, custom, Locale::ZhCn).contains("2m"));
    assert!(summary_for(cx, custom, Locale::EnUs).contains("2m"));
    for (period, label) in [
        (
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Second,
                span: 5,
            }),
            "5s",
        ),
        (
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Day,
                span: 3,
            }),
            "3d",
        ),
        (
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Week,
                span: 2,
            }),
            "2w",
        ),
        (
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Month,
                span: 3,
            }),
            "3M",
        ),
        (
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Year,
                span: 2,
            }),
            "2Y",
        ),
    ] {
        assert!(summary_for(cx, period, Locale::ZhCn).contains(label));
        assert!(summary_for(cx, period, Locale::EnUs).contains(label));
    }
}
