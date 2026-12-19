#![cfg(feature = "gpui-test-support")]
//! P24 轴反向、固定范围与按轴坐标换算的 GPUI 场景验收。

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    Bar, ChartLayout, IndicatorBinding, IndicatorId, IndicatorKey, PaneId, Period, PriceScaleMode,
    Series, Theme, YAxis, YAxisId, YAxisSide,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const PANE: PaneId = PaneId(0);
const SECONDARY: YAxisId = YAxisId(1);
const START_MS: i64 = 1_704_067_200_000;
const BAR_MS: i64 = 60_000;

fn make_series(count: usize) -> Series {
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
    Series::from_closed("P24-GPUI", Period::Min1, bars).expect("valid deterministic series")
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

fn two_axis_layout(primary: YAxis, secondary: YAxis) -> ChartLayout {
    let mut layout = ChartLayout::single_main();
    layout.panes[0].y_axes = vec![primary, secondary];
    layout.panes[0].indicators = vec![IndicatorId(0), IndicatorId(1)];
    layout
}

fn two_axis_config(primary: YAxis, secondary: YAxis) -> ChartConfig {
    ChartConfig {
        layout: two_axis_layout(primary, secondary),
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
fn reversed_fixed_primary_maps_and_updates_without_disturbing_secondary(cx: &mut TestAppContext) {
    let primary = YAxis::right_linear()
        .with_reverse(true)
        .with_range(90.0, 170.0);
    let secondary =
        YAxis::new(SECONDARY, YAxisSide::Right, PriceScaleMode::Linear).with_range(900.0, 1600.0);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(90),
            two_axis_config(primary, secondary),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);

    let scales = snapshot(cx, &view, |view| {
        view.axis_scales(PANE).expect("axis scales").clone()
    });
    let primary_scale = scales.primary().expect("primary").scale;
    let secondary_scale = scales.axis(SECONDARY).expect("secondary").scale;
    assert!(primary_scale.reverse);
    assert_eq!((primary_scale.min, primary_scale.max), (90.0, 170.0));
    assert_eq!(
        (primary_scale.top_pad_ratio, primary_scale.bottom_pad_ratio),
        (0.08, 0.08)
    );
    assert!(!secondary_scale.reverse);
    assert_eq!((secondary_scale.min, secondary_scale.max), (900.0, 1600.0));
    assert_eq!(scales.primary().expect("primary").warning, None);

    // 反向主轴：高价画得更靠下；主入口与 on_axis(PRIMARY) 一致。
    let high = snapshot(cx, &view, |view| {
        view.convert_to_pixel(PANE, 10.0, 160.0)
            .expect("primary high")
    });
    let low = snapshot(cx, &view, |view| {
        view.convert_to_pixel(PANE, 10.0, 100.0)
            .expect("primary low")
    });
    assert!(high.x == low.x, "same data index uses same x");
    assert!(
        high.y > low.y,
        "reversed primary puts high price lower on screen"
    );
    let high_on_axis = snapshot(cx, &view, |view| {
        view.convert_to_pixel_on_axis(PANE, YAxisId::PRIMARY, 10.0, 160.0)
            .expect("primary on-axis")
    });
    assert_eq!(high_on_axis, high);
    let expected_y = klinegp_core::price_to_y(
        &primary_scale,
        160.0,
        snapshot(cx, &view, |view| {
            view.solved_layout().expect("solved").panes[0].plot
        }),
    );
    assert!((high.y - expected_y).abs() < 1e-9);

    // 副轴固定范围且不反向：高价在更上方。
    let secondary_high = snapshot(cx, &view, |view| {
        view.convert_to_pixel_on_axis(PANE, SECONDARY, 10.0, 1500.0)
            .expect("secondary high")
    });
    let secondary_low = snapshot(cx, &view, |view| {
        view.convert_to_pixel_on_axis(PANE, SECONDARY, 10.0, 1000.0)
            .expect("secondary low")
    });
    assert_eq!(secondary_high.x, high.x);
    assert!(secondary_high.y < secondary_low.y);
    let point = snapshot(cx, &view, |view| {
        view.convert_to_pixel_on_axis(PANE, SECONDARY, 10.0, 1000.0)
            .expect("secondary point")
    });
    let back = snapshot(cx, &view, |view| {
        view.convert_from_pixel_on_axis(PANE, SECONDARY, point)
            .expect("secondary inverse")
    });
    assert!((back.index - 10.0).abs() < 1e-9);
    assert!((back.price - 1000.0).abs() < 1e-6);
    let primary_back = snapshot(cx, &view, |view| {
        view.convert_from_pixel(PANE, point)
            .expect("primary inverse")
    });
    assert!(primary_back.price < 200.0 && primary_back.price > 0.0);
    assert!((primary_back.price - back.price).abs() > 1.0);
    let primary_round_trip = snapshot(cx, &view, |view| {
        view.convert_from_pixel(PANE, high)
            .expect("primary inverse")
    });
    assert!((primary_round_trip.index - 10.0).abs() < 1e-9);
    assert!((primary_round_trip.price - 160.0).abs() < 1e-6);

    // 时间戳入口与数据索引入口一致。
    let timestamp_point = snapshot(cx, &view, |view| {
        view.convert_timestamp_to_pixel_on_axis(
            PANE,
            SECONDARY,
            START_MS as f64 + 10.0 * BAR_MS as f64,
            1000.0,
        )
        .expect("timestamp on axis")
    });
    assert!((timestamp_point.x - point.x).abs() < 1e-9);
    assert!((timestamp_point.y - point.y).abs() < 1e-9);

    assert!(snapshot(cx, &view, |view| {
        view.convert_to_pixel_on_axis(PANE, YAxisId(99), 10.0, 100.0)
            .is_none()
    }));
    assert!(snapshot(cx, &view, |view| {
        view.convert_from_pixel_on_axis(PANE, YAxisId(99), point)
            .is_none()
    }));
    assert!(snapshot(cx, &view, |view| {
        view.convert_to_pixel_on_axis(PANE, YAxisId::PRIMARY, f64::NAN, 100.0)
            .is_none()
    }));

    // 取消主轴反向并保留固定范围：更新后主图映射翻转回来，副轴完全不变。
    let changed = view.update(cx, |view, cx| {
        view.update_y_axis(PANE, YAxis::right_linear().with_range(90.0, 170.0), cx)
    });
    assert!(changed);
    draw(cx);
    let after_update = snapshot(cx, &view, |view| {
        (
            view.axis_scales(PANE).expect("scales after update").clone(),
            view.convert_to_pixel(PANE, 10.0, 160.0).expect("high"),
            view.convert_to_pixel(PANE, 10.0, 100.0).expect("low"),
        )
    });
    let updated_primary = after_update.0.primary().expect("primary").scale;
    let updated_secondary = after_update.0.axis(SECONDARY).expect("secondary").scale;
    assert!(!updated_primary.reverse);
    assert_eq!((updated_primary.min, updated_primary.max), (90.0, 170.0));
    assert_eq!(updated_secondary, secondary_scale);
    assert!(
        after_update.1.y < after_update.2.y,
        "normal axis high is on top"
    );

    // 非法固定范围静默回退自动范围；副轴保持原固定范围。
    let changed = view.update(cx, |view, cx| {
        view.update_y_axis(PANE, YAxis::right_linear().with_range(500.0, 100.0), cx)
    });
    assert!(changed);
    draw(cx);
    let invalid = snapshot(cx, &view, |view| {
        view.axis_scales(PANE)
            .expect("scales after invalid range")
            .clone()
    });
    let fallback = invalid.primary().expect("primary fallback").scale;
    assert!(fallback.min < fallback.max);
    assert!(
        fallback.max < 300.0,
        "auto price range replaces invalid fixed: {fallback:?}"
    );
    assert!(!fallback.reverse);
    assert_eq!(invalid.primary().expect("primary fallback").warning, None);
    assert_eq!(invalid.axis(SECONDARY).expect("secondary").scale.min, 900.0);
    assert_eq!(
        invalid.axis(SECONDARY).expect("secondary").scale.max,
        1600.0
    );
}

#[gpui::test]
fn secondary_reverse_conversion_and_empty_axis_implicit_primary(cx: &mut TestAppContext) {
    let primary = YAxis::right_linear();
    let secondary = YAxis::new(SECONDARY, YAxisSide::Left, PriceScaleMode::Linear)
        .with_reverse(true)
        .with_range(0.0, 100.0);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(90),
            two_axis_config(primary, secondary),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let (scales, high, low) = snapshot(cx, &view, |view| {
        (
            view.axis_scales(PANE).expect("scales").clone(),
            view.convert_to_pixel_on_axis(PANE, SECONDARY, 10.0, 80.0)
                .expect("secondary high"),
            view.convert_to_pixel_on_axis(PANE, SECONDARY, 10.0, 20.0)
                .expect("secondary low"),
        )
    });
    assert!(!scales.primary().expect("primary").scale.reverse);
    assert!(scales.axis(SECONDARY).expect("secondary").scale.reverse);
    assert_eq!(
        (
            scales.axis(SECONDARY).expect("secondary").scale.min,
            scales.axis(SECONDARY).expect("secondary").scale.max
        ),
        (0.0, 100.0)
    );
    assert!(high.y > low.y, "reversed secondary puts high lower");
    let round_trip = snapshot(cx, &view, |view| {
        view.convert_from_pixel_on_axis(PANE, SECONDARY, high)
            .expect("inverse")
    });
    assert!((round_trip.index - 10.0).abs() < 1e-9);
    assert!((round_trip.price - 80.0).abs() < 1e-6);

    // 更新副轴为不反向：主图主轴范围与映射不变，副轴映射翻转。
    let primary_before = snapshot(cx, &view, |view| {
        view.convert_to_pixel(PANE, 10.0, 108.0)
            .expect("primary point")
    });
    let changed = view.update(cx, |view, cx| {
        view.update_y_axis(
            PANE,
            YAxis::new(SECONDARY, YAxisSide::Left, PriceScaleMode::Linear).with_range(0.0, 100.0),
            cx,
        )
    });
    assert!(changed);
    draw(cx);
    let (after, normal_high, normal_low) = snapshot(cx, &view, |view| {
        (
            view.convert_to_pixel(PANE, 10.0, 108.0)
                .expect("primary after"),
            view.convert_to_pixel_on_axis(PANE, SECONDARY, 10.0, 80.0)
                .expect("normal high"),
            view.convert_to_pixel_on_axis(PANE, SECONDARY, 10.0, 20.0)
                .expect("normal low"),
        )
    });
    assert_eq!(
        after, primary_before,
        "secondary update must not move primary mapping"
    );
    assert!(
        normal_high.y < normal_low.y,
        "normal secondary high is on top"
    );
    let updated = snapshot(cx, &view, |view| {
        view.axis_scales(PANE).expect("scales after").clone()
    });
    assert!(!updated.axis(SECONDARY).expect("secondary").scale.reverse);
    assert_eq!(
        (
            updated.axis(SECONDARY).expect("secondary").scale.min,
            updated.axis(SECONDARY).expect("secondary").scale.max
        ),
        (0.0, 100.0)
    );

    // 空 y_axes 的隐式主轴 id 为 PRIMARY，on_axis 可用，未知 id 仍返回 None。
    let mut empty_config = ChartConfig::single_pane();
    empty_config.layout.panes[0].y_axes.clear();
    let (empty_view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(60), empty_config, Theme::dark(), cx)
    });
    draw(cx);
    let (implicit_scales, implicit_point, unknown_point) = snapshot(cx, &empty_view, |view| {
        (
            view.axis_scales(PANE).expect("implicit scales").clone(),
            view.convert_to_pixel_on_axis(PANE, YAxisId::PRIMARY, 10.0, 105.0)
                .expect("implicit primary"),
            view.convert_to_pixel_on_axis(PANE, SECONDARY, 10.0, 105.0),
        )
    });
    assert_eq!(implicit_scales.axes.len(), 1);
    assert_eq!(
        implicit_scales.primary().expect("implicit").axis_id,
        YAxisId::PRIMARY
    );
    assert!(!implicit_scales.primary().expect("implicit").scale.reverse);
    assert!(unknown_point.is_none());
    let legacy_point = snapshot(cx, &empty_view, |view| {
        view.convert_to_pixel(PANE, 10.0, 105.0)
            .expect("legacy primary")
    });
    assert_eq!(implicit_point, legacy_point);
}
