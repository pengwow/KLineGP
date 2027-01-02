//! Core 逐时间戳时区解析：`time_ticks_with_zone` 跨 DST 标签与固定偏移回归锁定。

use std::sync::Arc;

use klinegp_core::{
    Bar, ChartTimeZone, DisplayOptions, Period, Rect, Series, TimeZoneOffset, TimeZoneResolver,
    Viewport, format_time_label_in_zone, time_ticks, time_ticks_with_zone,
};

/// 2024-03-10T05:00:00Z（本地 UTC-5 为 00:00）。
const SERIES_START_MS: i64 = 1_710_046_800_000;
/// 2024-03-10T07:00:00Z：美国东部 DST 切换点，本地 02:00 跳到 03:00。
const DST_SWITCH_MS: i64 = 1_710_054_000_000;
/// 15 分钟 bar 步长。
const BAR_STEP_MS: i64 = 15 * 60_000;

fn tz(minutes: i32) -> TimeZoneOffset {
    match TimeZoneOffset::new(minutes) {
        Some(offset) => offset,
        None => panic!("invalid test timezone offset {minutes}"),
    }
}

struct StepZone {
    steps: Vec<(i64, TimeZoneOffset)>,
}

impl StepZone {
    fn new(steps: Vec<(i64, TimeZoneOffset)>) -> Self {
        Self { steps }
    }
}

impl TimeZoneResolver for StepZone {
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

fn dst_series() -> Series {
    let bars: Vec<Bar> = (0..16)
        .map(|index| {
            let open = 100.0 + index as f64 * 0.5;
            let close = open + 0.25;
            Bar {
                ts: SERIES_START_MS + index as i64 * BAR_STEP_MS,
                open,
                high: open.max(close) + 0.5,
                low: open.min(close) - 0.5,
                close,
                volume: 1000.0 + index as f64 * 15.0,
            }
        })
        .collect();
    Series::from_closed("TZ", Period::Min15, bars).expect("valid 15m dst series")
}

fn zone_viewport() -> Viewport {
    Viewport {
        right: 16.0,
        bar_width: 30.0,
        right_padding_ratio: 0.0,
    }
}

#[test]
fn time_ticks_with_zone_resolves_each_bar_across_dst_and_keeps_anchors() {
    let series = dst_series();
    let viewport = zone_viewport();
    let plot = Rect::new(0.0, 0.0, 800.0, 300.0);
    let zone = ChartTimeZone::resolver(Arc::new(StepZone::new(vec![
        (0, tz(-300)),
        (DST_SWITCH_MS, tz(-240)),
    ])));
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
            "tick {} must use its own resolved offset",
            tick.index
        );
    }

    let labels: Vec<&str> = ticks.iter().map(|tick| tick.label.as_str()).collect();
    assert!(labels.contains(&"01:45"), "labels: {labels:?}");
    assert!(labels.contains(&"03:00"), "labels: {labels:?}");
    assert!(
        labels.iter().all(|label| !label.starts_with("02:")),
        "DST spring-forward must not show 02:xx labels: {labels:?}"
    );
    let before = ticks
        .iter()
        .find(|tick| tick.index == 7)
        .expect("pre-switch tick at 06:45 UTC");
    let after = ticks
        .iter()
        .find(|tick| tick.index == 8)
        .expect("post-switch tick at 07:00 UTC");
    assert_eq!(before.label, "01:45");
    assert_eq!(after.label, "03:00");

    // 锚点（index/x）与 UTC 旧函数完全一致：时区只影响标签文本。
    let legacy = time_ticks(&series, &viewport, plot, 20.0);
    assert_eq!(ticks.len(), legacy.len(), "tick count must match legacy");
    for (new, old) in ticks.iter().zip(legacy.iter()) {
        assert_eq!(new.index, old.index);
        assert_eq!(new.x, old.x);
    }
}

#[test]
fn fixed_zone_labels_and_anchors_hold() {
    let series = dst_series();
    let viewport = zone_viewport();
    let plot = Rect::new(0.0, 0.0, 800.0, 300.0);
    let options = DisplayOptions::default();
    let zoned = time_ticks_with_zone(
        &series,
        &viewport,
        plot,
        20.0,
        &options,
        &ChartTimeZone::fixed(tz(480)),
    );
    let utc = time_ticks(&series, &viewport, plot, 20.0);
    assert!(!zoned.is_empty(), "expected visible fixed-zone time ticks");
    assert_eq!(zoned.len(), utc.len());
    for zoned_tick in &zoned {
        let bar = series.get(zoned_tick.index).expect("tick index in series");
        assert_eq!(
            zoned_tick.label,
            format_time_label_in_zone(bar.ts, series.period(), tz(480)),
            "tick {} must use the fixed +8 offset",
            zoned_tick.index
        );
    }
    for (zoned_tick, utc_tick) in zoned.iter().zip(utc.iter()) {
        assert_eq!(zoned_tick.index, utc_tick.index);
        assert_eq!(zoned_tick.x, utc_tick.x);
    }
}
