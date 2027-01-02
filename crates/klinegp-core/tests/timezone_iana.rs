#![cfg(feature = "iana-timezone")]
//! Feature `iana-timezone`：真实 jiff IANA 规则下的 DST 解析、非法标识、越界回退与回退重复钟点。

use klinegp_core::{
    Bar, ChartTimeZone, DisplayOptions, IanaTimeZone, IanaTimeZoneError, Period, Rect, Series,
    TimeZoneOffset, TimeZoneResolver, Viewport, format_time_label_in_zone, time_ticks_with_zone,
};

fn tz(minutes: i32) -> TimeZoneOffset {
    match TimeZoneOffset::new(minutes) {
        Some(offset) => offset,
        None => panic!("invalid test timezone offset {minutes}"),
    }
}

fn iana_zone(identifier: &str) -> IanaTimeZone {
    match IanaTimeZone::new(identifier) {
        Ok(zone) => zone,
        Err(err) => panic!("valid iana identifier {identifier}: {err}"),
    }
}

fn iana_chart_zone(identifier: &str) -> ChartTimeZone {
    match ChartTimeZone::iana(identifier) {
        Ok(zone) => zone,
        Err(err) => panic!("valid iana chart zone {identifier}: {err}"),
    }
}

fn fifteen_minute_series(start_ms: i64, count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let open = 100.0 + index as f64 * 0.5;
            let close = open + 0.25;
            Bar {
                ts: start_ms + index as i64 * 15 * 60_000,
                open,
                high: open.max(close) + 0.5,
                low: open.min(close) - 0.5,
                close,
                volume: 1000.0 + index as f64 * 15.0,
            }
        })
        .collect();
    Series::from_closed("T5-IANA-CORE", Period::Min15, bars).expect("valid 15m series")
}

#[test]
fn shanghai_is_constant_plus_8() {
    let zone = iana_zone("Asia/Shanghai");
    assert_eq!(zone.offset_at(1_705_320_000_000), tz(480));
    assert_eq!(zone.offset_at(1_721_044_800_000), tz(480));
    assert_eq!(zone.label_at(1_705_320_000_000), "UTC+8");
    assert_eq!(zone.label_at(1_721_044_800_000), "UTC+8");
    assert_eq!(zone.identifier(), "Asia/Shanghai");
    assert_eq!(
        <IanaTimeZone as TimeZoneResolver>::identifier(&zone),
        Some("Asia/Shanghai")
    );
    let cloned = zone.clone();
    assert_eq!(cloned.identifier(), "Asia/Shanghai");
    assert!(format!("{cloned:?}").contains("IanaTimeZone"));

    let chart_zone = iana_chart_zone("Asia/Shanghai");
    assert_eq!(chart_zone.fixed_offset(), None);
    assert_eq!(chart_zone.identifier(), Some("Asia/Shanghai"));
    assert_eq!(chart_zone.offset_at(1_705_320_000_000), tz(480));
    assert_eq!(chart_zone.offset_at(1_721_044_800_000), tz(480));
    assert_eq!(chart_zone.label_at(1_705_320_000_000), "UTC+8");
}

#[test]
fn new_york_spring_and_fall_transitions() {
    let zone = iana_chart_zone("America/New_York");
    // 2024-03-10T06:59:59Z（EST -5）→ 2024-03-10T07:00:00Z（EDT -4）。
    assert_eq!(zone.offset_at(1_710_053_999_000), tz(-300));
    assert_eq!(zone.offset_at(1_710_054_000_000), tz(-240));
    // 2024-11-03T05:59:59Z（EDT -4）→ 2024-11-03T06:00:00Z（EST -5）。
    assert_eq!(zone.offset_at(1_730_613_599_000), tz(-240));
    assert_eq!(zone.offset_at(1_730_613_600_000), tz(-300));
    assert_eq!(
        zone.format_tooltip_time(1_710_053_999_000, true),
        "2024-03-10 01:59 UTC-5"
    );
    assert_eq!(
        zone.format_tooltip_time(1_710_054_000_000, true),
        "2024-03-10 03:00 UTC-4"
    );
    assert_eq!(
        zone.format_tooltip_time(1_730_613_599_000, true),
        "2024-11-03 01:59 UTC-4"
    );
    assert_eq!(
        zone.format_tooltip_time(1_730_613_600_000, true),
        "2024-11-03 01:00 UTC-5"
    );

    let berlin = iana_chart_zone("Europe/Berlin");
    // 1 月为 CET +60，7 月为 CEST +120。
    assert_eq!(berlin.offset_at(1_705_320_000_000), tz(60));
    assert_eq!(berlin.offset_at(1_721_044_800_000), tz(120));
}

#[test]
fn other_offset_shapes_and_invalid_identifiers() {
    let kolkata = iana_chart_zone("Asia/Kolkata");
    assert_eq!(kolkata.offset_at(1_705_320_000_000), tz(330));
    assert_eq!(kolkata.offset_at(1_721_044_800_000), tz(330));

    let lord_howe = iana_chart_zone("Australia/Lord_Howe");
    // 南半球 30 分钟 DST：1 月 +11:00（660），7 月 +10:30（630）。
    assert_eq!(lord_howe.offset_at(1_705_320_000_000), tz(660));
    assert_eq!(lord_howe.offset_at(1_721_044_800_000), tz(630));

    match IanaTimeZone::new("Not/AZone") {
        Err(IanaTimeZoneError::UnknownIdentifier(identifier)) => {
            assert_eq!(identifier, "Not/AZone");
        }
        other => panic!("expected UnknownIdentifier, got {:?}", other.map(|_| ())),
    }
    match IanaTimeZone::new("") {
        Err(IanaTimeZoneError::UnknownIdentifier(identifier)) => {
            assert_eq!(identifier, "");
        }
        other => panic!(
            "expected UnknownIdentifier for empty identifier, got {:?}",
            other.map(|_| ())
        ),
    }
    assert!(matches!(
        ChartTimeZone::iana("Not/AZone"),
        Err(IanaTimeZoneError::UnknownIdentifier(_))
    ));
    assert!(matches!(
        ChartTimeZone::iana(""),
        Err(IanaTimeZoneError::UnknownIdentifier(_))
    ));

    let error = IanaTimeZoneError::UnknownIdentifier("Not/AZone".to_owned());
    assert_eq!(error.to_string(), "unknown time zone identifier: Not/AZone");
    let cloned = error.clone();
    assert_eq!(cloned, error);
    assert!(format!("{cloned:?}").contains("UnknownIdentifier"));
}

#[test]
fn out_of_range_timestamps_fall_back_to_utc() {
    let zone = iana_chart_zone("America/New_York");
    assert_eq!(zone.offset_at(i64::MIN), TimeZoneOffset::UTC);
    assert_eq!(zone.offset_at(i64::MAX), TimeZoneOffset::UTC);

    let iana = iana_zone("America/New_York");
    assert_eq!(iana.offset_at(i64::MIN), TimeZoneOffset::UTC);
    assert_eq!(iana.offset_at(i64::MAX), TimeZoneOffset::UTC);
}

#[test]
fn time_ticks_with_iana_zone_across_spring_forward() {
    // 2024-03-10T06:00:00Z 起 9 根 15m：本地 01:00..01:45（EST）、03:00..03:45（EDT）。
    let series = fifteen_minute_series(1_710_050_400_000, 9);
    let viewport = Viewport {
        right: 9.0,
        bar_width: 30.0,
        right_padding_ratio: 0.0,
    };
    let plot = Rect::new(0.0, 0.0, 800.0, 300.0);
    let zone = iana_chart_zone("America/New_York");
    let ticks = time_ticks_with_zone(
        &series,
        &viewport,
        plot,
        20.0,
        &DisplayOptions::default(),
        &zone,
    );
    assert!(!ticks.is_empty(), "expected visible time ticks");
    for tick in &ticks {
        let bar = series.get(tick.index).expect("tick index in series");
        assert_eq!(
            tick.label,
            format_time_label_in_zone(bar.ts, Period::Min15, zone.offset_at(bar.ts)),
            "tick {} must resolve its own offset",
            tick.index
        );
    }
    let labels: Vec<&str> = ticks.iter().map(|tick| tick.label.as_str()).collect();
    for expected in ["01:00", "01:45", "03:00", "03:15"] {
        assert!(
            labels.contains(&expected),
            "expected label {expected} in {labels:?}"
        );
    }
    assert!(
        labels.iter().all(|label| !label.starts_with("02:")),
        "DST spring-forward must not show 02:xx labels: {labels:?}"
    );
    let before = ticks
        .iter()
        .find(|tick| tick.index == 3)
        .expect("pre-switch tick at 06:45 UTC");
    let after = ticks
        .iter()
        .find(|tick| tick.index == 4)
        .expect("post-switch tick at 07:00 UTC");
    assert_eq!(before.label, "01:45");
    assert_eq!(after.label, "03:00");
}

#[test]
fn new_york_fall_back_repeated_hour_keeps_distinct_offsets() {
    // 2024-11-03T05:30:00Z → 本地 01:30 EDT（-240）；
    // 2024-11-03T06:30:00Z → 本地 01:30 EST（-300）。
    let first_ms = 1_730_611_800_000;
    let second_ms = 1_730_615_400_000;
    let iana = iana_zone("America/New_York");
    assert_eq!(iana.offset_at(first_ms), tz(-240));
    assert_eq!(iana.offset_at(second_ms), tz(-300));
    assert_eq!(iana.label_at(first_ms), "UTC-4");
    assert_eq!(iana.label_at(second_ms), "UTC-5");

    let zone = iana_chart_zone("America/New_York");
    assert_eq!(
        zone.format_tooltip_time(first_ms, true),
        "2024-11-03 01:30 UTC-4"
    );
    assert_eq!(
        zone.format_tooltip_time(second_ms, true),
        "2024-11-03 01:30 UTC-5"
    );
    assert_eq!(
        zone.format_tooltip_time(first_ms, false),
        "2024-11-03 01:30"
    );
    assert_eq!(
        zone.format_tooltip_time(second_ms, false),
        "2024-11-03 01:30"
    );

    // 轴级别：05:15Z 起 8 根 15m 跨回退，重复的 01:30 两个 bar 各按自己的偏移生成标签。
    let series = fifteen_minute_series(1_730_610_900_000, 8);
    let viewport = Viewport {
        right: 9.0,
        bar_width: 30.0,
        right_padding_ratio: 0.0,
    };
    let plot = Rect::new(0.0, 0.0, 800.0, 300.0);
    let ticks = time_ticks_with_zone(
        &series,
        &viewport,
        plot,
        20.0,
        &DisplayOptions::default(),
        &zone,
    );
    assert_eq!(
        ticks.len(),
        8,
        "repeated local hours must not collapse or drop bars: {ticks:?}"
    );
    for (position, tick) in ticks.iter().enumerate() {
        assert_eq!(
            tick.index, position,
            "bar order stays keyed by UTC timestamp"
        );
        let bar = series.get(tick.index).expect("tick index in series");
        assert_eq!(
            tick.label,
            format_time_label_in_zone(bar.ts, Period::Min15, zone.offset_at(bar.ts)),
            "tick {} must resolve its own offset",
            tick.index
        );
    }
    let labels: Vec<&str> = ticks.iter().map(|tick| tick.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "01:15", "01:30", "01:45", "01:00", "01:15", "01:30", "01:45", "02:00"
        ]
    );
    let repeated_first = ticks
        .iter()
        .find(|tick| tick.index == 1)
        .expect("01:30 EDT tick");
    let repeated_second = ticks
        .iter()
        .find(|tick| tick.index == 5)
        .expect("01:30 EST tick");
    assert_eq!(repeated_first.label, "01:30");
    assert_eq!(repeated_second.label, "01:30");
    let first_bar = series.get(1).expect("bar 1");
    let second_bar = series.get(5).expect("bar 5");
    assert_eq!(zone.offset_at(first_bar.ts), tz(-240));
    assert_eq!(zone.offset_at(second_bar.ts), tz(-300));
    // 若把两个 bar 误用共享偏移，重复的 01:30 会变成 00:30 或 02:30。
    assert_eq!(
        format_time_label_in_zone(second_bar.ts, Period::Min15, tz(-240)),
        "02:30"
    );
    assert_eq!(
        format_time_label_in_zone(first_bar.ts, Period::Min15, tz(-300)),
        "00:30"
    );
}
