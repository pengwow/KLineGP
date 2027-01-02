//! Core 时区契约：`ChartTimeZone` / `TimeZoneResolver` 的固定偏移、逐时间戳解析、自定义标签、标识与相等性。

use std::sync::Arc;

use klinegp_core::{ChartTimeZone, TimeZoneOffset, TimeZoneResolver};

fn tz(minutes: i32) -> TimeZoneOffset {
    match TimeZoneOffset::new(minutes) {
        Some(offset) => offset,
        None => panic!("invalid test timezone offset {minutes}"),
    }
}

struct StepZone {
    steps: Vec<(i64, TimeZoneOffset)>,
    custom_label: Option<&'static str>,
    identifier: Option<&'static str>,
}

impl StepZone {
    fn new(steps: Vec<(i64, TimeZoneOffset)>) -> Self {
        Self {
            steps,
            custom_label: None,
            identifier: None,
        }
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

    fn label_at(&self, utc_ms: i64) -> String {
        match self.custom_label {
            Some(label) => label.to_owned(),
            None => self.offset_at(utc_ms).label(),
        }
    }

    fn identifier(&self) -> Option<&str> {
        self.identifier
    }
}

#[test]
fn default_and_fixed_zone_offsets_labels_and_tooltip() {
    let default_zone = ChartTimeZone::default();
    assert_eq!(default_zone.offset_at(0), TimeZoneOffset::UTC);
    assert_eq!(default_zone.label_at(0), "UTC");
    assert_eq!(default_zone.fixed_offset(), Some(TimeZoneOffset::UTC));
    assert_eq!(default_zone.identifier(), None);

    let shanghai = ChartTimeZone::fixed(tz(480));
    assert_eq!(shanghai.offset_at(0), tz(480));
    assert_eq!(shanghai.offset_at(1_700_000_000_000), tz(480));
    assert_eq!(shanghai.label_at(0), "UTC+8");
    assert_eq!(shanghai.fixed_offset(), Some(tz(480)));
    assert_eq!(shanghai.identifier(), None);
    assert_eq!(
        shanghai.format_tooltip_time(1_700_000_000_000, false),
        "2023-11-15 06:13"
    );
    assert_eq!(
        shanghai.format_tooltip_time(1_700_000_000_000, true),
        "2023-11-15 06:13 UTC+8"
    );

    let utc = ChartTimeZone::fixed(TimeZoneOffset::UTC);
    assert_eq!(
        utc.format_tooltip_time(1_700_000_000_000, true),
        "2023-11-14 22:13 UTC"
    );
    assert_eq!(utc.label_at(1_700_000_000_000), "UTC");

    let india = ChartTimeZone::fixed(tz(330));
    assert_eq!(india.label_at(0), "UTC+5:30");
    assert_eq!(
        india.format_tooltip_time(1_700_000_000_000, true),
        "2023-11-15 03:43 UTC+5:30"
    );
}

#[test]
fn resolver_is_queried_per_timestamp_across_dst() {
    let steps = vec![
        (0, tz(-300)),
        (1_710_054_000_000, tz(-240)),
        (1_730_613_600_000, tz(-300)),
    ];
    let zone = ChartTimeZone::resolver(Arc::new(StepZone::new(steps)));

    assert_eq!(zone.offset_at(1_710_053_999_000), tz(-300));
    assert_eq!(zone.offset_at(1_710_054_000_000), tz(-240));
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

    // 回退时刻两个本地 01:xx 来自不同 UTC 时刻，后缀也不同；无后缀时不追加。
    assert_eq!(
        zone.format_tooltip_time(1_730_613_599_000, false),
        "2024-11-03 01:59"
    );
    assert_eq!(
        zone.format_tooltip_time(1_730_613_600_000, false),
        "2024-11-03 01:00"
    );
    assert_eq!(
        zone.format_tooltip_time(1_710_054_000_000, false),
        "2024-03-10 03:00"
    );
}

#[test]
fn resolver_custom_label_identifier_and_equality() {
    let steps = vec![(0, tz(-300)), (1_710_054_000_000, tz(-240))];
    let mut custom = StepZone::new(steps.clone());
    custom.custom_label = Some("CST");
    custom.identifier = Some("America/New_York");
    let zone = ChartTimeZone::resolver(Arc::new(custom));

    assert_eq!(zone.label_at(1_700_000_000_000), "CST");
    assert_eq!(
        zone.format_tooltip_time(1_700_000_000_000, true),
        "2023-11-14 17:13 CST"
    );
    assert_eq!(
        zone.format_tooltip_time(1_700_000_000_000, false),
        "2023-11-14 17:13"
    );
    assert_eq!(zone.identifier(), Some("America/New_York"));
    assert_eq!(zone.fixed_offset(), None);

    assert_eq!(ChartTimeZone::fixed(tz(480)), ChartTimeZone::fixed(tz(480)));
    assert_ne!(ChartTimeZone::fixed(tz(480)), ChartTimeZone::fixed(tz(0)));

    let shared: Arc<StepZone> = Arc::new(StepZone::new(steps.clone()));
    let same_arc = ChartTimeZone::resolver(shared.clone());
    let same_arc_clone = same_arc.clone();
    assert_eq!(same_arc, same_arc_clone);

    let other_instance = ChartTimeZone::resolver(Arc::new(StepZone::new(steps)));
    assert_ne!(same_arc, other_instance);
    assert_ne!(same_arc, ChartTimeZone::fixed(tz(-300)));
    assert_ne!(ChartTimeZone::fixed(tz(-300)), same_arc);

    // 手写 Debug 不泄露 resolver 内部类型。
    assert_eq!(format!("{same_arc:?}"), "ChartTimeZone(resolver)");
    assert!(format!("{:?}", ChartTimeZone::fixed(tz(480))).contains("ChartTimeZone"));
}
