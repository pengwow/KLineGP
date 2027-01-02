//! P7 core 格式化：千分位/折叠/精度/百分比/固定时区、axis options 与 scene tooltip。

use std::sync::Arc;

use klinegp_core::layout::{ChartLayout, solve_layout};
use klinegp_core::{
    Bar, CROSSHAIR_TEXT_WIDTH_FACTOR, ChartTimeZone, CrosshairState, DisplayOptions, Layer,
    MAX_PRICE_PRECISION, MIN_PRICE_LABEL_SPACING, MIN_TIME_LABEL_SPACING, MainChartLayout, Period,
    PriceAxisStyle, PriceScale, PriceScaleMode, Prim, Rect, Scene, SceneBuilder, Series,
    SolvedLayout, SymbolMeta, TOOLTIP_FONT_SIZE, Theme, TimeZoneOffset, TimeZoneResolver,
    TooltipFormatter, Viewport, build_crosshair, build_crosshair_with_options,
    build_crosshair_with_options_and_tooltip_formatter, build_pane_crosshair,
    build_pane_crosshair_with_options,
    build_pane_crosshair_with_options_and_tooltip_formatter_and_style,
    format_change_percent_with_options, format_decimal, format_price_with_options,
    format_time_label, format_time_label_in_zone, format_tooltip_time, format_tooltip_time_in_zone,
    format_volume_with_options, price_ticks, price_ticks_with_options, time_ticks,
    time_ticks_with_options, y_to_price,
};

const BASE_TS: i64 = 1_704_067_200_000; // 2024-01-01 00:00:00 UTC
const STEP_MS: i64 = 60_000;
const EPS: f64 = 1e-9;

fn tz(minutes: i32) -> TimeZoneOffset {
    match TimeZoneOffset::new(minutes) {
        Some(offset) => offset,
        None => panic!("invalid test timezone offset {minutes}"),
    }
}

fn linear(min: f64, max: f64) -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min,
        max,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

fn logscale(min: f64, max: f64) -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Log,
        min,
        max,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

fn percent(min: f64, max: f64, reference: f64) -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Percent,
        min,
        max,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: Some(reference),
    }
}

fn simple_bar(ts: i64) -> Bar {
    Bar {
        ts,
        open: 100.0,
        high: 101.0,
        low: 99.0,
        close: 100.0,
        volume: 1.0,
    }
}

fn minute_series(count: usize) -> Series {
    let bars = (0..count).map(|index| simple_bar(BASE_TS + index as i64 * STEP_MS));
    Series::from_closed("FMT", Period::Min1, bars).expect("valid fixture series")
}

/// 2023-11-14 22:13:20 UTC 起的 200 根分钟 bar（与既有 crosshair/pane 测试同构）。
fn scene_series() -> Series {
    let bars: Vec<Bar> = (0..200)
        .map(|index| {
            let base = 100.0 + index as f64 * 0.5;
            Bar {
                ts: 1_700_000_000_000 + index as i64 * STEP_MS,
                open: base,
                high: base + 2.0,
                low: base - 1.0,
                close: base + 0.25,
                volume: 1000.0 + index as f64 * 10.5,
            }
        })
        .collect();
    Series::from_closed("TEST", Period::Min1, bars).expect("valid scene series")
}

/// 2024-01-01 00:00/00:01 UTC 两根大价格 bar，便于验证千分位与固定精度。
fn rich_series() -> Series {
    let bars = vec![
        Bar {
            ts: BASE_TS,
            open: 1200.0,
            high: 1201.0,
            low: 1199.0,
            close: 1200.0,
            volume: 500.0,
        },
        Bar {
            ts: BASE_TS + STEP_MS,
            open: 1234.5,
            high: 1236.5,
            low: 1233.5,
            close: 1235.75,
            volume: 1031.5,
        },
    ];
    Series::from_closed("RICH", Period::Min1, bars).expect("valid rich series")
}

fn main_layout() -> MainChartLayout {
    MainChartLayout::from_available(Rect::new(0.0, 0.0, 1000.0, 700.0))
}

fn main_viewport() -> Viewport {
    Viewport {
        right: 200.0,
        bar_width: 5.0,
        right_padding_ratio: 0.08,
    }
}

fn main_scale() -> PriceScale {
    linear(95.0, 210.0)
}

fn tooltip_texts(scene: &Scene) -> Vec<String> {
    scene
        .prims
        .iter()
        .filter(|prim| prim.layer == Layer::Tooltip)
        .filter_map(|prim| match &prim.prim {
            Prim::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

fn crosshair_texts(scene: &Scene) -> Vec<String> {
    scene
        .prims
        .iter()
        .filter(|prim| prim.layer == Layer::Crosshair)
        .filter_map(|prim| match &prim.prim {
            Prim::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

fn tooltip_rect(scene: &Scene) -> Option<Rect> {
    scene.prims.iter().find_map(|prim| {
        if prim.layer != Layer::Tooltip {
            return None;
        }
        match &prim.prim {
            Prim::Quad { rect, .. } => Some(*rect),
            _ => None,
        }
    })
}

fn assert_inside(inner: Rect, outer: Rect) {
    assert!(
        inner.left() >= outer.left() - EPS
            && inner.right() <= outer.right() + EPS
            && inner.top() >= outer.top() - EPS
            && inner.bottom() <= outer.bottom() + EPS,
        "{inner:?} must be inside {outer:?}"
    );
}

// ---------------------------------------------------------------- numbers

#[test]
fn format_decimal_groups_positive_negative_large_and_zero() {
    assert_eq!(format_decimal(1234567.89, 2, true, false), "1,234,567.89");
    assert_eq!(format_decimal(-1234567.89, 2, true, false), "-1,234,567.89");
    assert_eq!(format_decimal(1234.5, 2, true, false), "1,234.50");
    assert_eq!(format_decimal(1234.5, 2, false, false), "1234.50");
    assert_eq!(format_decimal(999.0, 2, true, false), "999.00");
    assert_eq!(format_decimal(1000.0, 0, true, false), "1,000");
    assert_eq!(format_decimal(0.0, 2, true, false), "0.00");
    assert_eq!(format_decimal(-999.999, 2, true, false), "-1,000.00");
    assert_eq!(
        format_decimal(1234567890123.0, 2, true, false),
        "1,234,567,890,123.00"
    );
    // 千分位只作用于整数部分，不能给小数部分插逗号。
    assert_eq!(format_decimal(12.345678, 6, true, false), "12.345678");
}

#[test]
fn format_decimal_trims_trailing_zeros_and_decimal_point() {
    assert_eq!(format_decimal(1234.0, 2, true, true), "1,234");
    assert_eq!(format_decimal(1234.5, 2, true, true), "1,234.5");
    assert_eq!(format_decimal(1234.0, 2, true, false), "1,234.00");
    assert_eq!(format_decimal(0.0, 2, true, true), "0");
    assert_eq!(format_decimal(100.0, 2, false, true), "100");
    assert_eq!(format_decimal(1.2300, 4, false, true), "1.23");
    assert_eq!(format_decimal(1.2300, 4, false, false), "1.2300");
    assert_eq!(format_decimal(1.0001, 2, false, true), "1");
    assert_eq!(format_decimal(123.450, 3, false, true), "123.45");
    assert_eq!(format_decimal(123.450, 3, false, false), "123.450");
}

#[test]
fn format_decimal_normalizes_negative_zero_and_rounded_zero() {
    assert_eq!(format_decimal(-0.0, 2, false, false), "0.00");
    assert_eq!(format_decimal(-0.0, 2, true, true), "0");
    assert_eq!(format_decimal(-0.0, 0, true, false), "0");
    assert_eq!(format_decimal(-0.0001, 2, true, false), "0.00");
    assert_eq!(format_decimal(-0.0001, 2, true, true), "0");
    assert_eq!(format_decimal(-0.001, 2, false, false), "0.00");
    assert_eq!(format_decimal(-0.004, 2, false, true), "0");
}

#[test]
fn format_decimal_clamps_precision_zero_two_twelve_and_illegal() {
    let value = 1.234567890123456;
    assert_eq!(format_decimal(value, 0, false, false), "1");
    assert_eq!(format_decimal(value, 2, false, false), "1.23");
    assert_eq!(format_decimal(value, 12, false, false), "1.234567890123");
    assert_eq!(format_decimal(value, 13, false, false), "1.234567890123");
    assert_eq!(format_decimal(value, 99, false, false), "1.234567890123");
    assert_eq!(
        format_decimal(value, usize::MAX, false, false),
        "1.234567890123"
    );
    assert_eq!(format_decimal(1.5, 255, false, false), "1.500000000000");
    assert_eq!(MAX_PRICE_PRECISION, 12);
}

#[test]
fn format_decimal_handles_nonfinite_huge_and_tiny_values() {
    assert_eq!(format_decimal(f64::NAN, 2, true, true), "NaN");
    assert_eq!(format_decimal(f64::INFINITY, 2, true, true), "inf");
    assert_eq!(format_decimal(f64::NEG_INFINITY, 2, true, false), "-inf");
    assert_eq!(format_decimal(f64::NAN, 99, false, false), "NaN");

    let huge = format_decimal(f64::MAX, 2, true, false);
    assert!(huge.contains(','), "huge value should be grouped");
    assert!(huge.contains(".00"));
    assert!(!huge.contains('e') && !huge.contains('E'));
    let huge_zero = format_decimal(f64::MAX, 0, true, true);
    assert!(!huge_zero.is_empty());
    assert!(!huge_zero.contains('.'));

    assert_eq!(
        format_decimal(f64::MIN_POSITIVE, 12, true, false),
        "0.000000000000"
    );
    assert_eq!(format_decimal(f64::MIN_POSITIVE, 12, true, true), "0");
    assert_eq!(
        format_decimal(-f64::MIN_POSITIVE, 12, true, false),
        "0.000000000000"
    );
}

#[test]
fn price_options_adaptive_precision_and_symbol_precision() {
    let legacy = DisplayOptions::legacy();
    assert_eq!(format_price_with_options(101.5, &legacy), "101.50");
    assert_eq!(format_price_with_options(0.00123, &legacy), "0.00123");
    assert_eq!(format_price_with_options(0.1234, &legacy), "0.123");
    assert_eq!(format_price_with_options(1234.5, &legacy), "1234.50");
    assert_eq!(format_price_with_options(0.0, &legacy), "0.00");

    let default = DisplayOptions::default();
    assert_eq!(format_price_with_options(1234.5, &default), "1,234.5");
    assert_eq!(format_price_with_options(1234.0, &default), "1,234");
    assert_eq!(format_price_with_options(0.1234, &default), "0.123");
    assert_eq!(format_price_with_options(f64::NAN, &default), "NaN");

    let fixed = DisplayOptions {
        price_precision: Some(2),
        trim_trailing_zeros: false,
        ..default
    };
    assert_eq!(format_price_with_options(1234.5, &fixed), "1,234.50");
    assert_eq!(format_price_with_options(0.1, &fixed), "0.10");

    let zero_precision = DisplayOptions {
        price_precision: Some(0),
        ..default
    };
    assert_eq!(format_price_with_options(1234.4, &zero_precision), "1,234");
    assert_eq!(format_price_with_options(0.4, &zero_precision), "0");

    let max_precision = DisplayOptions {
        price_precision: Some(12),
        trim_trailing_zeros: false,
        group_thousands: false,
        ..default
    };
    assert_eq!(
        format_price_with_options(1.234567890123, &max_precision),
        "1.234567890123"
    );

    let clamp = DisplayOptions {
        price_precision: Some(255),
        trim_trailing_zeros: false,
        ..default
    };
    assert_eq!(format_price_with_options(1.5, &clamp), "1.500000000000");
    assert_eq!(format_price_with_options(f64::INFINITY, &clamp), "inf");
}

#[test]
fn volume_options_fixed_two_decimals_group_and_trim() {
    let legacy = DisplayOptions::legacy();
    assert_eq!(format_volume_with_options(1031.5, &legacy), "1031.50");
    assert_eq!(format_volume_with_options(1234.0, &legacy), "1234.00");
    let default = DisplayOptions::default();
    assert_eq!(format_volume_with_options(1031.5, &default), "1,031.5");
    assert_eq!(format_volume_with_options(1000.0, &default), "1,000");
    assert_eq!(
        format_volume_with_options(1234567.891, &default),
        "1,234,567.89"
    );
    assert_eq!(format_volume_with_options(0.0, &default), "0");
    assert_eq!(format_volume_with_options(-1234.5, &default), "-1,234.5");
    let ungrouped = DisplayOptions {
        group_thousands: false,
        trim_trailing_zeros: false,
        ..default
    };
    assert_eq!(format_volume_with_options(1031.5, &ungrouped), "1031.50");
    assert_eq!(format_volume_with_options(f64::NAN, &default), "NaN");
}

#[test]
fn volume_options_support_precision_and_clamp() {
    let base = DisplayOptions {
        group_thousands: false,
        trim_trailing_zeros: false,
        ..DisplayOptions::default()
    };
    let four = DisplayOptions {
        volume_precision: Some(4),
        ..base
    };
    assert_eq!(format_volume_with_options(1000.2, &four), "1000.2000");
    let zero = DisplayOptions {
        volume_precision: Some(0),
        ..base
    };
    assert_eq!(format_volume_with_options(1000.2, &zero), "1000");
    let clamped = DisplayOptions {
        volume_precision: Some(255),
        ..base
    };
    assert_eq!(format_volume_with_options(1.5, &clamped), "1.500000000000");
    assert_eq!(
        format_volume_with_options(1000.0, &DisplayOptions::default()),
        "1,000"
    );
}

#[test]
fn symbol_meta_precedes_global_display_options() {
    let global = DisplayOptions {
        price_precision: Some(2),
        volume_precision: Some(2),
        group_thousands: false,
        trim_trailing_zeros: false,
        ..DisplayOptions::default()
    };
    let meta = SymbolMeta {
        price_precision: Some(4),
        volume_precision: Some(1),
        display_name: Some("BTC/USDT".into()),
    };
    let effective = global.with_symbol_meta(Some(&meta));
    assert_eq!(effective.price_precision, Some(4));
    assert_eq!(effective.volume_precision, Some(1));
    assert_eq!(effective.format_price(100.5), "100.5000");
    assert_eq!(effective.format_volume(1000.2), "1000.2");
    let fallback = SymbolMeta::default();
    let from_global = global.with_symbol_meta(Some(&fallback));
    assert_eq!(from_global.price_precision, Some(2));
    assert_eq!(from_global.volume_precision, Some(2));
    assert_eq!(from_global.format_price(100.5), "100.50");
    assert_eq!(from_global.format_volume(1000.2), "1000.20");
    assert_eq!(global.with_symbol_meta(None), global);
}

#[test]
fn change_percent_options_signs_zero_precision_and_nonfinite() {
    let legacy = DisplayOptions::legacy();
    assert_eq!(format_change_percent_with_options(1.234, &legacy), "+1.23%");
    assert_eq!(
        format_change_percent_with_options(-1.234, &legacy),
        "-1.23%"
    );
    assert_eq!(format_change_percent_with_options(0.0, &legacy), "+0.00%");
    assert_eq!(format_change_percent_with_options(-0.0, &legacy), "+0.00%");
    assert_eq!(
        format_change_percent_with_options(-0.0001, &legacy),
        "+0.00%"
    );

    let default = DisplayOptions::default();
    assert_eq!(
        format_change_percent_with_options(1.234, &default),
        "+1.23%"
    );
    assert_eq!(
        format_change_percent_with_options(1.2300, &default),
        "+1.23%"
    );
    assert_eq!(format_change_percent_with_options(20.0, &default), "+20%");
    assert_eq!(format_change_percent_with_options(-20.0, &default), "-20%");
    assert_eq!(format_change_percent_with_options(0.0, &default), "+0%");
    assert_eq!(format_change_percent_with_options(-0.0001, &default), "+0%");

    let fixed = DisplayOptions {
        price_precision: Some(3),
        trim_trailing_zeros: false,
        ..default
    };
    assert_eq!(format_change_percent_with_options(1.2, &fixed), "+1.200%");
    let zero_precision = DisplayOptions {
        price_precision: Some(0),
        ..default
    };
    assert_eq!(
        format_change_percent_with_options(1.6, &zero_precision),
        "+2%"
    );
    let grouped = DisplayOptions {
        price_precision: Some(1),
        ..default
    };
    assert_eq!(
        format_change_percent_with_options(1234.5, &grouped),
        "+1,234.5%"
    );
    let clamped = DisplayOptions {
        price_precision: Some(255),
        trim_trailing_zeros: false,
        group_thousands: false,
        ..default
    };
    assert_eq!(
        format_change_percent_with_options(1.5, &clamped),
        "+1.500000000000%"
    );
    assert_eq!(
        format_change_percent_with_options(f64::NAN, &default),
        "NaN%"
    );
    assert_eq!(
        format_change_percent_with_options(f64::INFINITY, &default),
        "inf%"
    );
    assert_eq!(
        format_change_percent_with_options(f64::NEG_INFINITY, &default),
        "-inf%"
    );
}

#[test]
fn display_options_default_and_legacy_values_and_methods() {
    let default = DisplayOptions::default();
    assert_eq!(default.price_precision, None);
    assert!(default.group_thousands);
    assert!(default.trim_trailing_zeros);
    assert_eq!(default.timezone, TimeZoneOffset::UTC);
    assert_eq!(default.timezone.minutes(), 0);
    assert_eq!(default.timezone.label(), "UTC");
    assert!(!default.show_timezone_suffix);

    let legacy = DisplayOptions::legacy();
    assert_eq!(legacy.price_precision, None);
    assert!(!legacy.group_thousands);
    assert!(!legacy.trim_trailing_zeros);
    assert_eq!(legacy.timezone, TimeZoneOffset::UTC);
    assert!(!legacy.show_timezone_suffix);
    assert_ne!(default, legacy);

    assert_eq!(
        default.format_price(1234.5),
        format_price_with_options(1234.5, &default)
    );
    assert_eq!(
        default.format_volume(1031.5),
        format_volume_with_options(1031.5, &default)
    );
    assert_eq!(legacy.format_price(101.5), "101.50");
    assert_eq!(legacy.format_volume(1031.5), "1031.50");
}

#[test]
fn timezone_offsets_range_and_labels() {
    assert_eq!(TimeZoneOffset::UTC.minutes(), 0);
    assert_eq!(TimeZoneOffset::UTC.label(), "UTC");
    assert_eq!(tz(480).label(), "UTC+8");
    assert_eq!(tz(-180).label(), "UTC-3");
    assert_eq!(tz(330).label(), "UTC+5:30");
    assert_eq!(tz(-330).label(), "UTC-5:30");
    assert_eq!(tz(345).label(), "UTC+5:45");
    assert_eq!(tz(840).label(), "UTC+14");
    assert_eq!(tz(-840).label(), "UTC-14");
    assert_eq!(
        TimeZoneOffset::new(840).map(TimeZoneOffset::minutes),
        Some(840)
    );
    assert_eq!(
        TimeZoneOffset::new(-840).map(TimeZoneOffset::minutes),
        Some(-840)
    );
    assert_eq!(TimeZoneOffset::new(841), None);
    assert_eq!(TimeZoneOffset::new(-841), None);
    assert_eq!(TimeZoneOffset::new(i32::MAX), None);
    assert_eq!(TimeZoneOffset::new(i32::MIN), None);
}

// ---------------------------------------------------------------- time

#[test]
fn time_label_in_zone_utc_positive_half_hour_and_negative_offsets() {
    assert_eq!(
        format_time_label_in_zone(BASE_TS, Period::Min1, TimeZoneOffset::UTC),
        "00:00"
    );
    assert_eq!(
        format_time_label_in_zone(BASE_TS, Period::Min1, tz(480)),
        "08:00"
    );
    assert_eq!(
        format_time_label_in_zone(BASE_TS, Period::Min1, tz(330)),
        "05:30"
    );
    assert_eq!(
        format_time_label_in_zone(BASE_TS, Period::Min1, tz(-330)),
        "18:30"
    );
    assert_eq!(
        format_time_label_in_zone(BASE_TS, Period::Min1, tz(840)),
        "14:00"
    );
    assert_eq!(
        format_time_label_in_zone(BASE_TS, Period::Min1, tz(-840)),
        "10:00"
    );
    assert_eq!(
        format_time_label_in_zone(BASE_TS, Period::Day1, tz(480)),
        "01-01"
    );
    assert_eq!(
        format_time_label_in_zone(BASE_TS, Period::Day1, tz(-330)),
        "12-31"
    );
    assert_eq!(
        format_time_label_in_zone(BASE_TS, Period::Day1, tz(-840)),
        "12-31"
    );
    assert_eq!(
        format_time_label_in_zone(BASE_TS, Period::Week1, tz(-840)),
        "2023-12"
    );
    assert_eq!(
        format_time_label_in_zone(BASE_TS, Period::Month1, tz(840)),
        "2024-01"
    );
    for period in [Period::Min1, Period::Day1, Period::Week1, Period::Month1] {
        assert_eq!(
            format_time_label_in_zone(BASE_TS, period, TimeZoneOffset::UTC),
            format_time_label(BASE_TS, period)
        );
    }
}

#[test]
fn time_label_in_zone_crosses_day_month_year_and_negative_timestamps() {
    // 2023-12-31 20:00 UTC，UTC+8 跨年到 2024-01-01 04:00。
    let new_year_eve = BASE_TS - 4 * 3_600_000;
    assert_eq!(
        format_time_label_in_zone(new_year_eve, Period::Min1, tz(480)),
        "04:00"
    );
    assert_eq!(
        format_time_label_in_zone(new_year_eve, Period::Day1, tz(480)),
        "01-01"
    );
    assert_eq!(
        format_time_label_in_zone(new_year_eve, Period::Week1, tz(480)),
        "2024-01"
    );
    assert_eq!(
        format_time_label_in_zone(new_year_eve, Period::Month1, tz(480)),
        "2024-01"
    );

    // 2024-01-31 20:00 UTC，UTC+8 跨月到 2024-02-01 04:00。
    let month_end = BASE_TS + 30 * 86_400_000 + 20 * 3_600_000;
    assert_eq!(
        format_time_label_in_zone(month_end, Period::Min1, tz(480)),
        "04:00"
    );
    assert_eq!(
        format_time_label_in_zone(month_end, Period::Day1, tz(480)),
        "02-01"
    );
    assert_eq!(
        format_time_label_in_zone(month_end, Period::Week1, tz(480)),
        "2024-02"
    );

    // 负时间戳：UTC -1ms = 1969-12-31 23:59；UTC+8 跨日/跨年。
    assert_eq!(
        format_time_label_in_zone(-1, Period::Min1, tz(480)),
        "07:59"
    );
    assert_eq!(
        format_time_label_in_zone(-1, Period::Day1, tz(480)),
        "01-01"
    );
    assert_eq!(
        format_time_label_in_zone(-1, Period::Min1, TimeZoneOffset::UTC),
        "23:59"
    );
    assert_eq!(
        format_time_label_in_zone(-1, Period::Week1, TimeZoneOffset::UTC),
        "1969-12"
    );
    assert_eq!(
        format_time_label_in_zone(-1, Period::Min1, tz(-330)),
        "18:29"
    );
    assert_eq!(
        format_time_label_in_zone(-1, Period::Day1, TimeZoneOffset::UTC),
        "12-31"
    );
}

#[test]
fn tooltip_time_in_zone_offsets_crossings_and_extremes() {
    let ts = 1_700_000_000_000; // 2023-11-14 22:13:20 UTC
    assert_eq!(format_tooltip_time(ts), "2023-11-14 22:13");
    assert_eq!(
        format_tooltip_time_in_zone(ts, TimeZoneOffset::UTC),
        "2023-11-14 22:13"
    );
    assert_eq!(format_tooltip_time_in_zone(ts, tz(480)), "2023-11-15 06:13");
    assert_eq!(
        format_tooltip_time_in_zone(ts, tz(-330)),
        "2023-11-14 16:43"
    );
    assert_eq!(format_tooltip_time_in_zone(ts, tz(840)), "2023-11-15 12:13");
    assert_eq!(
        format_tooltip_time_in_zone(ts, tz(-840)),
        "2023-11-14 08:13"
    );

    assert_eq!(
        format_tooltip_time_in_zone(BASE_TS, tz(480)),
        "2024-01-01 08:00"
    );
    assert_eq!(
        format_tooltip_time_in_zone(BASE_TS, tz(-840)),
        "2023-12-31 10:00"
    );
    assert_eq!(
        format_tooltip_time_in_zone(-1, TimeZoneOffset::UTC),
        "1969-12-31 23:59"
    );
    assert_eq!(format_tooltip_time_in_zone(-1, tz(480)), "1970-01-01 07:59");
    assert_eq!(
        format_tooltip_time_in_zone(-1, tz(-330)),
        "1969-12-31 18:29"
    );

    for offset in [TimeZoneOffset::UTC, tz(480), tz(-330), tz(840), tz(-840)] {
        let max_label = format_tooltip_time_in_zone(i64::MAX, offset);
        assert!(max_label.contains(' '), "{max_label}");
        let min_label = format_tooltip_time_in_zone(i64::MIN, offset);
        assert!(min_label.contains(' '), "{min_label}");
        let min_time = format_time_label_in_zone(i64::MIN, Period::Min1, offset);
        assert_eq!(min_time.len(), 5);
        assert!(min_time.contains(':'));
    }
}

#[test]
fn display_options_tooltip_time_suffix_and_fixed_offset_no_dst() {
    let ts = 1_700_000_000_000;
    let default = DisplayOptions::default();
    assert_eq!(default.format_tooltip_time(ts), "2023-11-14 22:13");
    assert_eq!(
        DisplayOptions::legacy().format_tooltip_time(ts),
        "2023-11-14 22:13"
    );

    let paris_like = DisplayOptions {
        timezone: tz(480),
        ..default
    };
    assert_eq!(paris_like.format_tooltip_time(ts), "2023-11-15 06:13");
    let suffixed = DisplayOptions {
        timezone: tz(480),
        show_timezone_suffix: true,
        ..default
    };
    assert_eq!(suffixed.format_tooltip_time(ts), "2023-11-15 06:13 UTC+8");
    let half_hour = DisplayOptions {
        timezone: tz(330),
        show_timezone_suffix: true,
        ..default
    };
    assert_eq!(
        half_hour.format_tooltip_time(ts),
        "2023-11-15 03:43 UTC+5:30"
    );
    let negative = DisplayOptions {
        timezone: tz(-180),
        show_timezone_suffix: true,
        ..default
    };
    assert_eq!(negative.format_tooltip_time(ts), "2023-11-14 19:13 UTC-3");
    let utc_suffix = DisplayOptions {
        show_timezone_suffix: true,
        ..default
    };
    assert_eq!(utc_suffix.format_tooltip_time(ts), "2023-11-14 22:13 UTC");

    // 固定偏移：一月与七月都固定 +8，不实现 DST/IANA 规则。
    let january = BASE_TS;
    let july = BASE_TS + 182 * 86_400_000;
    assert_eq!(
        suffixed.format_tooltip_time(january),
        "2024-01-01 08:00 UTC+8"
    );
    assert_eq!(suffixed.format_tooltip_time(july), "2024-07-01 08:00 UTC+8");
}

// ---------------------------------------------------------------- axis

#[test]
fn legacy_price_and_time_ticks_match_with_options_legacy() {
    let plot = Rect::new(0.0, 0.0, 400.0, 300.0);
    let scales = [
        linear(0.0, 100.0),
        logscale(10.0, 1000.0),
        percent(90.0, 110.0, 100.0),
    ];
    for scale in scales {
        let old = price_ticks(&scale, plot, MIN_PRICE_LABEL_SPACING);
        let legacy = price_ticks_with_options(
            &scale,
            plot,
            MIN_PRICE_LABEL_SPACING,
            &DisplayOptions::legacy(),
        );
        assert_eq!(old, legacy);
    }
    let linear_legacy = price_ticks(&linear(0.0, 100.0), plot, MIN_PRICE_LABEL_SPACING);
    let labels: Vec<&str> = linear_legacy
        .iter()
        .map(|tick| tick.label.as_str())
        .collect();
    assert_eq!(labels, vec!["100", "50", "0"]);

    let series = minute_series(1000);
    let viewport = Viewport {
        right: 150.0,
        bar_width: 8.0,
        right_padding_ratio: 0.08,
    };
    let plot = Rect::new(0.0, 0.0, 800.0, 300.0);
    let old = time_ticks(&series, &viewport, plot, MIN_TIME_LABEL_SPACING);
    let legacy = time_ticks_with_options(
        &series,
        &viewport,
        plot,
        MIN_TIME_LABEL_SPACING,
        &DisplayOptions::legacy(),
    );
    assert_eq!(old, legacy);
    assert_eq!(old[0].label, "01:00");
    assert_eq!(old[4].label, "01:40");
    assert_eq!(old[8].label, "02:20");
}

#[test]
fn price_ticks_with_options_precision_grouping_and_trim() {
    let plot = Rect::new(0.0, 0.0, 400.0, 300.0);
    let default = DisplayOptions::default();
    let large = linear(0.0, 100_000.0);
    let grouped = price_ticks_with_options(&large, plot, MIN_PRICE_LABEL_SPACING, &default);
    let grouped_labels: Vec<&str> = grouped.iter().map(|tick| tick.label.as_str()).collect();
    assert_eq!(grouped_labels, vec!["100,000", "50,000", "0"]);
    let legacy = price_ticks(&large, plot, MIN_PRICE_LABEL_SPACING);
    let legacy_labels: Vec<&str> = legacy.iter().map(|tick| tick.label.as_str()).collect();
    assert_eq!(legacy_labels, vec!["100000", "50000", "0"]);

    let fixed = DisplayOptions {
        price_precision: Some(2),
        trim_trailing_zeros: false,
        ..default
    };
    let fixed_ticks = price_ticks_with_options(&large, plot, MIN_PRICE_LABEL_SPACING, &fixed);
    let fixed_labels: Vec<&str> = fixed_ticks.iter().map(|tick| tick.label.as_str()).collect();
    assert_eq!(fixed_labels, vec!["100,000.00", "50,000.00", "0.00"]);

    let small = linear(0.9, 1.5);
    let default_ticks = price_ticks_with_options(&small, plot, 70.0, &default);
    let default_labels: Vec<&str> = default_ticks
        .iter()
        .map(|tick| tick.label.as_str())
        .collect();
    assert_eq!(default_labels, vec!["1.4", "1.2", "1"]);
    let two = DisplayOptions {
        price_precision: Some(2),
        ..default
    };
    let two_ticks = price_ticks_with_options(&small, plot, 70.0, &two);
    let two_labels: Vec<&str> = two_ticks.iter().map(|tick| tick.label.as_str()).collect();
    assert_eq!(two_labels, vec!["1.4", "1.2", "1"]);
    let two_fixed_ticks = price_ticks_with_options(&small, plot, 70.0, &fixed);
    let two_fixed_labels: Vec<&str> = two_fixed_ticks
        .iter()
        .map(|tick| tick.label.as_str())
        .collect();
    assert_eq!(two_fixed_labels, vec!["1.40", "1.20", "1.00"]);
    let zero = DisplayOptions {
        price_precision: Some(0),
        ..default
    };
    let zero_ticks = price_ticks_with_options(&small, plot, 70.0, &zero);
    assert!(zero_ticks.iter().all(|tick| tick.label == "1"));
    let clamped = DisplayOptions {
        price_precision: Some(255),
        trim_trailing_zeros: false,
        group_thousands: false,
        ..default
    };
    let clamped_ticks = price_ticks_with_options(&small, plot, 70.0, &clamped);
    assert_eq!(clamped_ticks[0].label, "1.400000000000");
    assert_eq!(clamped_ticks[2].label, "1.000000000000");

    // 非法输入仍返回空 Vec。
    assert!(price_ticks_with_options(&large, plot, 0.0, &default).is_empty());
}

#[test]
fn price_ticks_with_options_percent_and_log_formatting() {
    let plot = Rect::new(0.0, 0.0, 400.0, 300.0);
    let default = DisplayOptions::default();
    let scale = percent(90.0, 110.0, 100.0);
    let ticks = price_ticks_with_options(&scale, plot, 70.0, &default);
    let labels: Vec<&str> = ticks.iter().map(|tick| tick.label.as_str()).collect();
    assert_eq!(labels, vec!["10%", "0%", "-10%"]);
    let fixed = DisplayOptions {
        price_precision: Some(2),
        trim_trailing_zeros: false,
        ..default
    };
    let fixed_ticks = price_ticks_with_options(&scale, plot, 70.0, &fixed);
    let fixed_labels: Vec<&str> = fixed_ticks.iter().map(|tick| tick.label.as_str()).collect();
    assert_eq!(fixed_labels, vec!["10.00%", "0.00%", "-10.00%"]);

    let wide_percent = percent(500.0, 2500.0, 100.0);
    let grouped = price_ticks_with_options(&wide_percent, plot, 70.0, &default);
    let grouped_labels: Vec<&str> = grouped.iter().map(|tick| tick.label.as_str()).collect();
    assert_eq!(grouped_labels, vec!["2,000%", "1,000%"]);

    let log = logscale(1000.0, 1_000_000.0);
    let log_default = price_ticks_with_options(&log, plot, 70.0, &default);
    assert!(!log_default.is_empty());
    assert!(
        log_default.iter().any(|tick| tick.label.contains(',')),
        "log labels should be grouped: {log_default:?}"
    );
    let log_legacy = price_ticks(&log, plot, 70.0);
    assert!(log_legacy.iter().all(|tick| !tick.label.contains(',')));
    let log_fixed = price_ticks_with_options(&log, plot, 70.0, &fixed);
    assert!(log_fixed.iter().all(|tick| {
        tick.label
            .rsplit_once('.')
            .is_some_and(|(_, fraction)| fraction.len() == 2)
    }));
}

#[test]
fn time_ticks_with_options_apply_timezone_and_keep_old_anchors() {
    let series = minute_series(1000);
    let viewport = Viewport {
        right: 150.0,
        bar_width: 8.0,
        right_padding_ratio: 0.08,
    };
    let plot = Rect::new(0.0, 0.0, 800.0, 300.0);
    let old = time_ticks(&series, &viewport, plot, MIN_TIME_LABEL_SPACING);
    let options = DisplayOptions {
        timezone: tz(480),
        ..DisplayOptions::default()
    };
    let shifted =
        time_ticks_with_options(&series, &viewport, plot, MIN_TIME_LABEL_SPACING, &options);
    assert_eq!(shifted.len(), old.len());
    assert_eq!(shifted[0].index, old[0].index);
    assert_eq!(shifted[0].label, "09:00");
    assert_eq!(shifted[4].label, "09:40");
    assert_eq!(shifted[8].label, "10:20");
    for tick in &shifted {
        let bar = series.get(tick.index).expect("tick index in series");
        assert_eq!(
            tick.label,
            format_time_label_in_zone(bar.ts, series.period(), tz(480))
        );
        assert!(!tick.label.contains("UTC"));
    }

    // Day1 且 bar 在 20:00 UTC：UTC+8 后日期跨到次日。
    let day_bars =
        (0..10).map(|index| simple_bar(BASE_TS + index as i64 * 86_400_000 + 20 * 3_600_000));
    let day_series = Series::from_closed("DAY", Period::Day1, day_bars).expect("valid day series");
    let day_viewport = Viewport {
        right: 9.0,
        bar_width: 50.0,
        right_padding_ratio: 0.08,
    };
    let day_ticks = time_ticks_with_options(
        &day_series,
        &day_viewport,
        plot,
        MIN_TIME_LABEL_SPACING,
        &options,
    );
    let day_labels: Vec<&str> = day_ticks.iter().map(|tick| tick.label.as_str()).collect();
    assert_eq!(
        day_labels,
        vec!["01-02", "01-04", "01-06", "01-08", "01-10"]
    );
    assert!(day_ticks.iter().all(|tick| tick.label.len() == 5));
}

// ---------------------------------------------------------------- scenes

fn main_scene_with_options(
    series: &Series,
    viewport: &Viewport,
    scale: &PriceScale,
    layout: &MainChartLayout,
    crosshair: Option<CrosshairState>,
    options: &DisplayOptions,
) -> (usize, Scene) {
    let theme = Theme::dark();
    let mut builder = SceneBuilder::new();
    let count = build_crosshair_with_options(
        &mut builder,
        series,
        viewport,
        scale,
        layout,
        &theme,
        crosshair,
        options,
    );
    assert_eq!(count, builder.len(), "return count must equal push count");
    (count, builder.finish())
}

#[test]
fn crosshair_with_options_formats_tooltip_group_precision_timezone_and_flips() {
    let series = rich_series();
    let layout = main_layout();
    let scale = linear(1150.0, 1350.0);
    let viewport = Viewport {
        right: 1.0,
        bar_width: 5.0,
        right_padding_ratio: 0.08,
    };
    let options = DisplayOptions {
        price_precision: Some(2),
        volume_precision: None,
        group_thousands: true,
        trim_trailing_zeros: false,
        timezone: tz(480),
        show_timezone_suffix: true,
    };
    let y = 600.0;
    let (count, scene) = main_scene_with_options(
        &series,
        &viewport,
        &scale,
        &layout,
        Some(CrosshairState { index: 1, y }),
        &options,
    );
    assert!(count > 0);
    assert_eq!(
        tooltip_texts(&scene),
        vec![
            "2024-01-01 08:01 UTC+8".to_owned(),
            "O 1,234.50".to_owned(),
            "H 1,236.50".to_owned(),
            "L 1,233.50".to_owned(),
            "C 1,235.75".to_owned(),
            "Chg +2.98%".to_owned(),
            "Vol 1,031.50".to_owned(),
        ]
    );
    let tooltip_text_count = scene
        .prims
        .iter()
        .filter(|prim| prim.layer == Layer::Tooltip)
        .filter(|prim| matches!(prim.prim, Prim::Text { .. }))
        .count();
    assert_eq!(tooltip_text_count, 7);

    // 时间轴气泡使用带时区时间标签；价格气泡使用 options 定价。
    let crosshair_text = crosshair_texts(&scene);
    assert!(
        crosshair_text.iter().any(|text| text == "08:01"),
        "{crosshair_text:?}"
    );
    let price = y_to_price(&scale, y, layout.plot);
    let expected_price_label = format_price_with_options(price, &options);
    assert!(
        expected_price_label.chars().count() as f64
            * TOOLTIP_FONT_SIZE
            * CROSSHAIR_TEXT_WIDTH_FACTOR
            + 16.0
            <= layout.price_axis.width + EPS
    );
    assert!(
        crosshair_text
            .iter()
            .any(|text| text == &expected_price_label),
        "missing price bubble {expected_price_label:?} in {crosshair_text:?}"
    );

    // 靠右/靠下时应翻转并保持在 plot 的 TOOLTIP_EDGE_MARGIN 内缩区域内。
    let tooltip = tooltip_rect(&scene).expect("tooltip quad");
    let inner = Rect::new(
        layout.plot.left() + 6.0,
        layout.plot.top() + 6.0,
        layout.plot.width - 12.0,
        layout.plot.height - 12.0,
    );
    assert_inside(tooltip, inner);
    // 十字线仍裁剪到 plot，气泡/tooltip 不裁剪。
    for prim in &scene.prims {
        match prim.prim {
            Prim::Line { .. } if prim.layer == Layer::Crosshair => {
                let clip = prim.clip.and_then(|id| scene.clip_rect(id));
                assert_eq!(clip, Some(layout.plot));
            }
            _ => {}
        }
    }
    assert!(
        scene
            .prims
            .iter()
            .filter(|prim| prim.layer == Layer::Tooltip)
            .all(|prim| prim.clip.is_none())
    );
}

#[test]
fn crosshair_default_options_group_and_trim_without_timezone_suffix() {
    let series = rich_series();
    let layout = main_layout();
    let scale = linear(1150.0, 1350.0);
    let viewport = Viewport {
        right: 2.0,
        bar_width: 5.0,
        right_padding_ratio: 0.08,
    };
    let (_, scene) = main_scene_with_options(
        &series,
        &viewport,
        &scale,
        &layout,
        Some(CrosshairState { index: 1, y: 300.0 }),
        &DisplayOptions::default(),
    );
    assert_eq!(
        tooltip_texts(&scene),
        vec![
            "2024-01-01 00:01".to_owned(),
            "O 1,234.5".to_owned(),
            "H 1,236.5".to_owned(),
            "L 1,233.5".to_owned(),
            "C 1,235.75".to_owned(),
            "Chg +2.98%".to_owned(),
            "Vol 1,031.5".to_owned(),
        ]
    );
}

#[test]
fn legacy_crosshair_matches_with_options_legacy_and_exact_old_labels() {
    let series = scene_series();
    let layout = main_layout();
    let scale = main_scale();
    let viewport = main_viewport();
    let theme = Theme::dark();
    let state = Some(CrosshairState { index: 3, y: 300.0 });
    let mut old_builder = SceneBuilder::new();
    let old_count = build_crosshair(
        &mut old_builder,
        &series,
        &viewport,
        &scale,
        &layout,
        &theme,
        state,
    );
    let old_scene = old_builder.finish();
    assert_eq!(old_count, old_scene.prims.len());
    let (new_count, legacy_scene) = main_scene_with_options(
        &series,
        &viewport,
        &scale,
        &layout,
        state,
        &DisplayOptions::legacy(),
    );
    assert_eq!(old_count, new_count);
    assert_eq!(old_scene, legacy_scene);
    assert_eq!(
        tooltip_texts(&legacy_scene),
        vec![
            "2023-11-14 22:16".to_owned(),
            "O 101.50".to_owned(),
            "H 103.50".to_owned(),
            "L 100.50".to_owned(),
            "C 101.75".to_owned(),
            "Chg +0.49%".to_owned(),
            "Vol 1031.50".to_owned(),
        ]
    );
}

#[test]
fn pane_crosshair_with_options_formats_timezone_group_precision_and_legacy() {
    let series = scene_series();
    let viewport = main_viewport();
    let solved: SolvedLayout = solve_layout(
        &ChartLayout::analysis_default(),
        Rect::new(0.0, 0.0, 1000.0, 700.0),
    );
    let scales = vec![
        linear(95.0, 210.0),
        linear(100.0, 1100.0),
        linear(100.0, 300.0),
        linear(10.0, 20.0),
    ];
    let theme = Theme::dark();
    let state = Some(CrosshairState {
        index: 3,
        y: solved.panes[0].plot.top() + 70.0,
    });
    let options = DisplayOptions {
        price_precision: Some(2),
        volume_precision: None,
        group_thousands: true,
        trim_trailing_zeros: false,
        timezone: tz(480),
        show_timezone_suffix: true,
    };
    let mut builder = SceneBuilder::new();
    let count = build_pane_crosshair_with_options(
        &mut builder,
        &series,
        &viewport,
        &solved,
        &scales,
        &theme,
        state,
        &options,
    );
    assert_eq!(count, builder.len());
    let scene = builder.finish();
    assert_eq!(
        tooltip_texts(&scene),
        vec![
            "2023-11-15 06:16 UTC+8".to_owned(),
            "O 101.50".to_owned(),
            "H 103.50".to_owned(),
            "L 100.50".to_owned(),
            "C 101.75".to_owned(),
            "Chg +0.49%".to_owned(),
            "Vol 1,031.50".to_owned(),
        ]
    );
    assert!(crosshair_texts(&scene).iter().any(|text| text == "06:16"));

    // 旧函数与 legacy options 逐图元一致，旧 tooltip 仍为旧格式。
    let mut old_builder = SceneBuilder::new();
    let old_count = build_pane_crosshair(
        &mut old_builder,
        &series,
        &viewport,
        &solved,
        &scales,
        &theme,
        state,
    );
    let old_scene = old_builder.finish();
    let mut legacy_builder = SceneBuilder::new();
    let legacy_count = build_pane_crosshair_with_options(
        &mut legacy_builder,
        &series,
        &viewport,
        &solved,
        &scales,
        &theme,
        state,
        &DisplayOptions::legacy(),
    );
    assert_eq!(old_count, legacy_count);
    assert_eq!(old_scene, legacy_builder.finish());
    let old_lines = tooltip_texts(&old_scene);
    assert_eq!(old_lines.len(), 7);
    assert_eq!(old_lines[0], "2023-11-14 22:16");
    assert_eq!(old_lines[1], "O 101.50");
    assert_eq!(old_lines[6], "Vol 1031.50");
}

#[test]
fn tooltip_time_zone_suffix_and_width_estimation_follow_new_text() {
    let series = rich_series();
    let layout = main_layout();
    let scale = linear(1150.0, 1350.0);
    let viewport = Viewport {
        right: 2.0,
        bar_width: 5.0,
        right_padding_ratio: 0.08,
    };
    let options = DisplayOptions {
        timezone: tz(480),
        show_timezone_suffix: true,
        ..DisplayOptions::default()
    };
    let (_, scene) = main_scene_with_options(
        &series,
        &viewport,
        &scale,
        &layout,
        Some(CrosshairState { index: 1, y: 300.0 }),
        &options,
    );
    let lines = tooltip_texts(&scene);
    assert_eq!(lines.len(), 7);
    assert_eq!(lines[0], "2024-01-01 08:01 UTC+8");
    let expected_width = lines
        .iter()
        .map(|line| line.chars().count() as f64 * TOOLTIP_FONT_SIZE * CROSSHAIR_TEXT_WIDTH_FACTOR)
        .fold(0.0_f64, f64::max)
        + 20.0; // 左右各 10 的 TOOLTIP_PAD_X
    let rect = tooltip_rect(&scene).expect("tooltip quad");
    assert!(
        (rect.width - expected_width).abs() < EPS,
        "{} vs {expected_width}",
        rect.width
    );
}

/// DST 切换用的本地测试 resolver：按时间戳返回固定偏移（不引入日期库）。
struct DstStepZone {
    steps: Vec<(i64, TimeZoneOffset)>,
}

impl TimeZoneResolver for DstStepZone {
    fn offset_at(&self, utc_ms: i64) -> TimeZoneOffset {
        let mut current = TimeZoneOffset::UTC;
        for &(start, offset) in &self.steps {
            if start <= utc_ms {
                current = offset;
            }
        }
        current
    }
}

/// 2024-03-10 06:59 UTC（本地 01:59 UTC-5）与 07:00 UTC（本地 03:00 UTC-4）两根分钟 bar。
fn dst_minute_series() -> Series {
    let bars = vec![simple_bar(1_710_053_940_000), simple_bar(1_710_054_000_000)];
    Series::from_closed("DST", Period::Min1, bars).expect("valid dst minute series")
}

#[test]
fn crosshair_builders_use_time_zone_for_bubble_and_tooltip() {
    let series = dst_minute_series();
    let theme = Theme::dark();
    let fixed_zone = ChartTimeZone::fixed(tz(480));
    let options = DisplayOptions {
        timezone: tz(480),
        show_timezone_suffix: true,
        ..DisplayOptions::default()
    };
    let resolver_zone = ChartTimeZone::resolver(Arc::new(DstStepZone {
        steps: vec![(0, tz(-300)), (1_710_054_000_000, tz(-240))],
    }));
    let tooltip = TooltipFormatter::default();

    // ---- 单 pane 十字光标：固定偏移时区。
    let layout = main_layout();
    let scale = linear(95.0, 110.0);
    let viewport = Viewport {
        right: 2.0,
        bar_width: 5.0,
        right_padding_ratio: 0.08,
    };
    let bar = series.get(1).expect("bar 1");
    let mut fixed_builder = SceneBuilder::new();
    let fixed_count = build_crosshair_with_options_and_tooltip_formatter(
        &mut fixed_builder,
        &series,
        &viewport,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState { index: 1, y: 300.0 }),
        &options,
        &fixed_zone,
        &tooltip,
    );
    assert_eq!(fixed_count, fixed_builder.len());
    let fixed_scene = fixed_builder.finish();
    let fixed_label = format_time_label_in_zone(bar.ts, Period::Min1, tz(480));
    assert_eq!(fixed_label, "15:00");
    assert!(
        crosshair_texts(&fixed_scene)
            .iter()
            .any(|text| text == &fixed_label),
        "crosshair bubble must use the fixed zone offset: {:?}",
        crosshair_texts(&fixed_scene)
    );
    let fixed_tooltip = fixed_zone.format_tooltip_time(bar.ts, true);
    assert_eq!(fixed_tooltip, "2024-03-10 15:00 UTC+8");
    assert_eq!(tooltip_texts(&fixed_scene)[0], fixed_tooltip);

    // ---- 单 pane 十字光标：resolver 跨切换逐 bar 解析。
    for (index, bubble, tooltip_line) in [
        (0usize, "01:59", "2024-03-10 01:59 UTC-5"),
        (1usize, "03:00", "2024-03-10 03:00 UTC-4"),
    ] {
        let bar = series.get(index).expect("bar");
        let offset = resolver_zone.offset_at(bar.ts);
        let expected_bubble = format_time_label_in_zone(bar.ts, Period::Min1, offset);
        assert_eq!(expected_bubble, bubble);
        let mut builder = SceneBuilder::new();
        let count = build_crosshair_with_options_and_tooltip_formatter(
            &mut builder,
            &series,
            &viewport,
            &scale,
            &layout,
            &theme,
            Some(CrosshairState { index, y: 300.0 }),
            &options,
            &resolver_zone,
            &tooltip,
        );
        assert_eq!(count, builder.len());
        let scene = builder.finish();
        assert!(
            crosshair_texts(&scene).iter().any(|text| text == bubble),
            "bubble at index {index} must resolve at its own timestamp: {:?}",
            crosshair_texts(&scene)
        );
        let first_line = resolver_zone.format_tooltip_time(bar.ts, true);
        assert_eq!(first_line, tooltip_line);
        assert_eq!(tooltip_texts(&scene)[0], first_line);
        // options.timezone 是 UTC+8：不得泄漏进 resolver 场景。
        let options_bubble = format_time_label_in_zone(bar.ts, Period::Min1, options.timezone);
        assert!(
            crosshair_texts(&scene)
                .iter()
                .all(|text| text != &options_bubble),
            "resolved bubble must not fall back to options.timezone"
        );
    }

    // ---- 多 pane 十字光标：固定偏移与 resolver 同样按 bar 时刻解析。
    let solved: SolvedLayout = solve_layout(
        &ChartLayout::analysis_default(),
        Rect::new(0.0, 0.0, 1000.0, 700.0),
    );
    let scales = vec![
        linear(95.0, 110.0),
        linear(100.0, 1100.0),
        linear(100.0, 300.0),
        linear(10.0, 20.0),
    ];
    let pane_y = solved.panes[0].plot.top() + 70.0;
    let style = PriceAxisStyle::standard();

    let bar = series.get(1).expect("bar 1");
    let mut fixed_pane_builder = SceneBuilder::new();
    let fixed_pane_count = build_pane_crosshair_with_options_and_tooltip_formatter_and_style(
        &mut fixed_pane_builder,
        &series,
        &viewport,
        &solved,
        &scales,
        &theme,
        Some(CrosshairState {
            index: 1,
            y: pane_y,
        }),
        &options,
        &fixed_zone,
        &tooltip,
        &style,
    );
    assert_eq!(fixed_pane_count, fixed_pane_builder.len());
    let fixed_pane_scene = fixed_pane_builder.finish();
    assert!(
        crosshair_texts(&fixed_pane_scene)
            .iter()
            .any(|text| text == &fixed_label),
        "pane bubble must use the fixed zone offset: {:?}",
        crosshair_texts(&fixed_pane_scene)
    );
    assert_eq!(
        tooltip_texts(&fixed_pane_scene)[0],
        fixed_zone.format_tooltip_time(bar.ts, true)
    );

    for (index, bubble, tooltip_line) in [
        (0usize, "01:59", "2024-03-10 01:59 UTC-5"),
        (1usize, "03:00", "2024-03-10 03:00 UTC-4"),
    ] {
        let bar = series.get(index).expect("bar");
        let offset = resolver_zone.offset_at(bar.ts);
        assert_eq!(
            format_time_label_in_zone(bar.ts, Period::Min1, offset),
            bubble
        );
        let mut builder = SceneBuilder::new();
        let count = build_pane_crosshair_with_options_and_tooltip_formatter_and_style(
            &mut builder,
            &series,
            &viewport,
            &solved,
            &scales,
            &theme,
            Some(CrosshairState { index, y: pane_y }),
            &options,
            &resolver_zone,
            &tooltip,
            &style,
        );
        assert_eq!(count, builder.len());
        let scene = builder.finish();
        assert!(
            crosshair_texts(&scene).iter().any(|text| text == bubble),
            "pane bubble at index {index} must resolve at its own timestamp: {:?}",
            crosshair_texts(&scene)
        );
        let first_line = resolver_zone.format_tooltip_time(bar.ts, true);
        assert_eq!(first_line, tooltip_line);
        assert_eq!(tooltip_texts(&scene)[0], first_line);
        let options_bubble = format_time_label_in_zone(bar.ts, Period::Min1, options.timezone);
        assert!(
            crosshair_texts(&scene)
                .iter()
                .all(|text| text != &options_bubble),
            "pane bubble must not fall back to options.timezone"
        );
    }
}
