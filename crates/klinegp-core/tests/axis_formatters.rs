//! P26 轴刻度格式化：默认回退、上下文传递、无效输出回退与指针相等性。

use std::sync::{Arc, Mutex};

use klinegp_core::{
    AxisTickFormatters, PaneId, Period, PriceLabelContext, PriceScaleMode, TimeLabelContext,
    TimeZoneOffset, YAxisId,
};

fn price_context() -> PriceLabelContext {
    PriceLabelContext {
        pane: PaneId(2),
        axis_id: YAxisId(7),
        mode: PriceScaleMode::Percent,
        value: 12.5,
    }
}

fn time_context() -> TimeLabelContext {
    TimeLabelContext {
        period: Period::Day1,
        index: 5,
        timestamp_ms: 1_704_067_200_000,
        timezone: TimeZoneOffset::new(480).expect("valid timezone"),
    }
}

fn period_tag(period: Period) -> u8 {
    match period {
        Period::Min1 => 0,
        Period::Min5 => 1,
        Period::Min15 => 2,
        Period::Min30 => 3,
        Period::Hour1 => 4,
        Period::Hour4 => 5,
        Period::Day1 => 6,
        Period::Week1 => 7,
        Period::Month1 => 8,
        _ => 255,
    }
}

#[test]
fn default_formatters_are_no_ops_and_capabilities_are_introspectable() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<AxisTickFormatters>();

    let empty = AxisTickFormatters::new();
    assert_eq!(empty, AxisTickFormatters::default());
    assert!(!empty.has_price());
    assert!(!empty.has_time());
    assert_eq!(
        format!("{empty:?}"),
        "AxisTickFormatters { price: false, time: false }"
    );
    assert_eq!(
        empty.format_price_label(price_context(), "12.50%"),
        "12.50%"
    );
    assert_eq!(
        empty.format_time_label(time_context(), "2024-01-01"),
        "2024-01-01"
    );

    let seen_price = Arc::new(Mutex::new(Vec::new()));
    let seen_time = Arc::new(Mutex::new(Vec::new()));
    let price_seen = Arc::clone(&seen_price);
    let time_seen = Arc::clone(&seen_time);
    let formatter = AxisTickFormatters::new()
        .with_price(move |context, fallback| {
            price_seen.lock().expect("price log").push(context);
            format!("{fallback} USD")
        })
        .with_time(move |context, fallback| {
            time_seen.lock().expect("time log").push(context);
            format!("{fallback} CST")
        });
    assert!(formatter.has_price());
    assert!(formatter.has_time());
    assert_eq!(
        format!("{formatter:?}"),
        "AxisTickFormatters { price: true, time: true }"
    );
    let cloned = formatter.clone();
    assert_eq!(formatter, cloned, "clone shares the same callbacks");
    assert_ne!(formatter, empty);
    assert_eq!(
        formatter.format_price_label(price_context(), "12.50%"),
        "12.50% USD"
    );
    assert_eq!(
        formatter.format_time_label(time_context(), "2024-01-01"),
        "2024-01-01 CST"
    );
    assert_eq!(
        *seen_price.lock().expect("price log"),
        vec![price_context()]
    );
    assert_eq!(*seen_time.lock().expect("time log"), vec![time_context()]);

    let other = AxisTickFormatters::new().with_price(|_, fallback| fallback.to_owned());
    assert_ne!(
        formatter, other,
        "distinct closures compare by Arc identity"
    );
    assert_eq!(other, other.clone());
}

#[test]
fn partial_formatters_leave_the_other_axis_builtin_and_receive_full_context() {
    let price_only = AxisTickFormatters::new().with_price(|context, fallback| {
        let mode = match context.mode {
            PriceScaleMode::Linear => "linear",
            PriceScaleMode::Log => "log",
            PriceScaleMode::Percent => "percent",
        };
        format!(
            "{}:{}:{mode}:{:.1}:{fallback}",
            context.pane.0, context.axis_id.0, context.value
        )
    });
    assert_eq!(
        price_only.format_price_label(price_context(), "12.50%"),
        "2:7:percent:12.5:12.50%"
    );
    assert_eq!(
        price_only.format_time_label(time_context(), "2024-01-01"),
        "2024-01-01",
        "unset time callback keeps the built-in label"
    );
    let log = PriceLabelContext {
        pane: PaneId(0),
        axis_id: YAxisId::PRIMARY,
        mode: PriceScaleMode::Log,
        value: 99.0,
    };
    assert_eq!(price_only.format_price_label(log, "99"), "0:0:log:99.0:99");

    let time_only = AxisTickFormatters::new().with_time(|context, fallback| {
        format!(
            "{}:{}:{}:{}:{fallback}",
            context.index,
            context.timestamp_ms,
            context.timezone.minutes(),
            period_tag(context.period),
        )
    });
    assert_eq!(
        time_only.format_time_label(time_context(), "2024-01-01"),
        format!(
            "5:1704067200000:480:{}:2024-01-01",
            period_tag(Period::Day1)
        ),
        "time callback receives index, timestamp, timezone, period and built-in fallback"
    );
    assert_eq!(
        time_only.format_price_label(price_context(), "12.50%"),
        "12.50%"
    );
}

#[test]
fn empty_whitespace_or_control_output_falls_back_to_builtin_labels() {
    let bad_price =
        AxisTickFormatters::new().with_price(|context, _fallback| match context.value as i32 {
            1 => String::new(),
            2 => "   ".to_owned(),
            3 => "line1\nline2".to_owned(),
            4 => "col1\tcol2".to_owned(),
            5 => "bell\u{7}".to_owned(),
            _ => "OK ₿ 10.00".to_owned(),
        });
    for (value, expected) in [
        (1.0, "1.00"),
        (2.0, "2.00"),
        (3.0, "3.00"),
        (4.0, "4.00"),
        (5.0, "5.00"),
        (6.0, "OK ₿ 10.00"),
    ] {
        let context = PriceLabelContext {
            value,
            ..price_context()
        };
        assert_eq!(bad_price.format_price_label(context, expected), expected);
    }

    let bad_time = AxisTickFormatters::new().with_time(|context, _fallback| match context.index {
        0 => String::new(),
        1 => "\n".to_owned(),
        2 => "2024-01-01\r".to_owned(),
        _ => "2024/01/01".to_owned(),
    });
    for (index, expected) in [(0, "00:00"), (1, "00:00"), (2, "00:00"), (3, "2024/01/01")] {
        let context = TimeLabelContext {
            index,
            ..time_context()
        };
        assert_eq!(bad_time.format_time_label(context, expected), expected);
    }
}
