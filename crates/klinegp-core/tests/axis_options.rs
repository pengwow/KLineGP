//! P24 轴显示控制：reverse 映射、AxisRange 固定范围与每轴模式校验。

use klinegp_core::axis_scale::compute_axis_scales;
use klinegp_core::data::{Bar, Period, Series};
use klinegp_core::geometry::Rect;
use klinegp_core::indicator::{IndicatorBinding, IndicatorId, IndicatorKey, IndicatorSet};
use klinegp_core::input::PaneId;
use klinegp_core::layout::{
    AxisRange, ChartLayout, DEFAULT_PRICE_AXIS_WIDTH, DEFAULT_TIME_AXIS_HEIGHT, Pane, PaneKind,
    YAxis, YAxisId, YAxisSide, solve_layout,
};
use klinegp_core::scale::{
    PriceScale, PriceScaleMode, Viewport, autoscale_outputs_with_blocks,
    autoscale_price_with_blocks, price_to_y, visible_range, y_to_price,
};

const PLOT: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
const SECONDARY: YAxisId = YAxisId(1);
const N: usize = 120;

fn series() -> Series {
    let bars = (0..N).map(|i| {
        let i_f = i as f64;
        let close = 100.0 + i_f * 0.5;
        Bar {
            ts: 1_700_000_000_000 + i as i64 * 60_000,
            open: close - 0.25,
            high: close + 1.0,
            low: close - 1.0,
            close,
            volume: 1000.0 + i_f * 10.0,
        }
    });
    Series::from_closed("OPT", Period::Min1, bars).expect("valid fixture")
}

fn viewport() -> Viewport {
    Viewport {
        right: N as f64,
        bar_width: 4.0,
        right_padding_ratio: 0.08,
    }
}

fn pane(axes: Vec<YAxis>) -> Pane {
    Pane {
        id: PaneId(0),
        kind: PaneKind::Main,
        height_ratio: 1.0,
        y_axes: axes,
        indicators: vec![],
    }
}

fn layout(axes: Vec<YAxis>) -> ChartLayout {
    ChartLayout {
        panes: vec![pane(axes)],
        x_axis_height: DEFAULT_TIME_AXIS_HEIGHT,
        y_axis_width: DEFAULT_PRICE_AXIS_WIDTH,
        gap: 0.0,
    }
}

fn indicators() -> IndicatorSet {
    let mut set = IndicatorSet::from_bindings(&[
        IndicatorBinding {
            id: IndicatorId(0),
            pane: PaneId(0),
            key: IndicatorKey::ma(5),
            y_axis_id: None,
        },
        IndicatorBinding {
            id: IndicatorId(1),
            pane: PaneId(0),
            key: IndicatorKey::vol(),
            y_axis_id: Some(SECONDARY),
        },
    ]);
    set.sync_all(&series());
    set
}

fn single_ma() -> IndicatorSet {
    let mut set = IndicatorSet::from_bindings(&[IndicatorBinding {
        id: IndicatorId(0),
        pane: PaneId(0),
        key: IndicatorKey::ma(5),
        y_axis_id: None,
    }]);
    set.sync_all(&series());
    set
}

fn template(mode: PriceScaleMode) -> PriceScale {
    PriceScale {
        reverse: false,
        mode,
        min: 0.0,
        max: 1.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-8 * (1.0 + expected.abs()),
        "actual {actual} expected {expected}"
    );
}

#[test]
fn axis_range_builders_and_validation_follow_documented_contract() {
    assert_eq!(AxisRange::default(), AxisRange::Auto);
    assert_eq!(AxisRange::Auto.bounds(), None);
    assert_eq!(
        AxisRange::Fixed {
            min: 10.0,
            max: 20.0
        }
        .bounds(),
        Some((10.0, 20.0))
    );
    for bad in [
        AxisRange::Fixed {
            min: 10.0,
            max: 10.0,
        },
        AxisRange::Fixed {
            min: 20.0,
            max: 10.0,
        },
        AxisRange::Fixed {
            min: f64::NAN,
            max: 20.0,
        },
        AxisRange::Fixed {
            min: 10.0,
            max: f64::INFINITY,
        },
    ] {
        assert_eq!(
            bad.bounds(),
            None,
            "invalid manual range must not apply: {bad:?}"
        );
    }

    let axis = YAxis::new(YAxisId(7), YAxisSide::Left, PriceScaleMode::Log)
        .with_inside(true)
        .with_reverse(true)
        .with_range(50.0, 200.0);
    assert_eq!(axis.id, YAxisId(7));
    assert_eq!(axis.side, YAxisSide::Left);
    assert!(axis.inside);
    assert_eq!(axis.mode, PriceScaleMode::Log);
    assert!(axis.reverse);
    assert_eq!(
        axis.range,
        AxisRange::Fixed {
            min: 50.0,
            max: 200.0
        }
    );
    let auto = axis.with_auto_range();
    assert_eq!(auto.range, AxisRange::Auto);
    assert!(auto.reverse, "other options are preserved");
    let default_axis = YAxis::right_linear();
    assert!(!default_axis.reverse);
    assert_eq!(default_axis.range, AxisRange::Auto);
}

#[test]
fn reversed_scale_flips_mapping_and_round_trips_for_all_modes() {
    let plot = Rect::new(0.0, 0.0, 640.0, 360.0);
    let inner_top = plot.top() + 0.08 * plot.height;
    let inner_bottom = plot.bottom() - 0.08 * plot.height;
    for mode in [
        PriceScaleMode::Linear,
        PriceScaleMode::Log,
        PriceScaleMode::Percent,
    ] {
        let mut normal = template(mode);
        normal.min = 10.0;
        normal.max = 20.0;
        if mode == PriceScaleMode::Percent {
            normal.reference_price = Some(100.0);
        }
        let reversed = PriceScale {
            reverse: true,
            ..normal
        };
        assert!(normal.validate().is_ok());
        assert!(reversed.validate().is_ok());
        assert!(!normal.reverse && reversed.reverse);

        let high_normal = price_to_y(&normal, 20.0, plot);
        let low_normal = price_to_y(&normal, 10.0, plot);
        assert!(high_normal < low_normal, "{mode:?}: default high is on top");
        let high_reversed = price_to_y(&reversed, 20.0, plot);
        let low_reversed = price_to_y(&reversed, 10.0, plot);
        assert!(
            high_reversed > low_reversed,
            "{mode:?}: reversed high is lower on screen"
        );

        for price in [10.0, 12.5, 15.0, 17.75, 20.0] {
            let y_normal = price_to_y(&normal, price, plot);
            let y_reversed = price_to_y(&reversed, price, plot);
            assert_close(y_reversed, inner_top + inner_bottom - y_normal);
            let back = y_to_price(&reversed, y_reversed, plot);
            assert_close(back, price);
        }
        for y in [
            inner_top,
            inner_top + (inner_bottom - inner_top) * 0.25,
            inner_top + (inner_bottom - inner_top) * 0.75,
            inner_bottom,
        ] {
            let price = y_to_price(&reversed, y, plot);
            assert_close(price_to_y(&reversed, price, plot), y);
        }
    }
}

#[test]
fn compute_axis_scales_applies_reverse_independently_without_changing_ranges() {
    let series = series();
    let normal_layout = layout(vec![
        YAxis::right_linear(),
        YAxis::new(SECONDARY, YAxisSide::Right, PriceScaleMode::Log),
    ]);
    let reversed_layout = layout(vec![
        YAxis::right_linear().with_reverse(true),
        YAxis::new(SECONDARY, YAxisSide::Right, PriceScaleMode::Log).with_reverse(true),
    ]);
    let solved_normal = solve_layout(&normal_layout, PLOT);
    let solved_reversed = solve_layout(&reversed_layout, PLOT);
    let indicators = indicators();
    let vp = viewport();
    let normal = compute_axis_scales(
        &series,
        &vp,
        &normal_layout,
        &solved_normal,
        &indicators,
        None,
    );
    let reversed = compute_axis_scales(
        &series,
        &vp,
        &reversed_layout,
        &solved_reversed,
        &indicators,
        None,
    );
    let normal_primary = normal[0].primary().expect("normal primary");
    let normal_secondary = normal[0].axis(SECONDARY).expect("normal secondary");
    let reversed_primary = reversed[0].primary().expect("reversed primary");
    let reversed_secondary = reversed[0].axis(SECONDARY).expect("reversed secondary");
    assert!(!normal_primary.scale.reverse);
    assert!(!normal_secondary.scale.reverse);
    assert!(reversed_primary.scale.reverse);
    assert!(reversed_secondary.scale.reverse);
    assert_eq!(reversed_primary.scale.min, normal_primary.scale.min);
    assert_eq!(reversed_primary.scale.max, normal_primary.scale.max);
    assert_eq!(reversed_primary.scale.mode, normal_primary.scale.mode);
    assert_eq!(reversed_secondary.scale.min, normal_secondary.scale.min);
    assert_eq!(reversed_secondary.scale.max, normal_secondary.scale.max);
    assert_eq!(reversed_secondary.scale.mode, PriceScaleMode::Log);
    assert_eq!(reversed_secondary.warning, normal_secondary.warning);
    assert_eq!(reversed_secondary.warning, None);

    // 直接调用 autoscale 的公开入口也保留模板 reverse（自动或空数据回退路径）。
    let mut reverse_template = template(PriceScaleMode::Linear);
    reverse_template.reverse = true;
    let auto_price = autoscale_price_with_blocks(&series, 0..N, &reverse_template, &[]);
    assert!(auto_price.scale.reverse);
    let auto_outputs = autoscale_outputs_with_blocks(0..N, &reverse_template, &[]);
    assert!(auto_outputs.scale.reverse);
    assert_eq!(auto_outputs.scale.min, 0.0);
    assert_eq!(auto_outputs.scale.max, 1.0);
}

#[test]
fn fixed_range_overrides_each_axis_auto_range_and_keeps_padding() {
    let series = series();
    let chart_layout = layout(vec![
        YAxis::right_linear().with_range(50.0, 200.0),
        YAxis::new(SECONDARY, YAxisSide::Right, PriceScaleMode::Linear).with_range(0.0, 500.0),
    ]);
    let solved = solve_layout(&chart_layout, PLOT);
    let indicators = indicators();
    let vp = viewport();
    let scales = compute_axis_scales(&series, &vp, &chart_layout, &solved, &indicators, None);
    let primary = scales[0].primary().expect("primary");
    let secondary = scales[0].axis(SECONDARY).expect("secondary");
    assert_eq!((primary.scale.min, primary.scale.max), (50.0, 200.0));
    assert_eq!((secondary.scale.min, secondary.scale.max), (0.0, 500.0));
    assert_eq!(primary.scale.top_pad_ratio, 0.08);
    assert_eq!(primary.scale.bottom_pad_ratio, 0.08);
    assert_eq!(primary.warning, None);
    assert_eq!(secondary.warning, None);
    assert!(!primary.scale.reverse && !secondary.scale.reverse);

    // 固定范围 + reverse 同时生效：同一原始范围，只翻转方向。
    let reversed_layout = layout(vec![
        YAxis::right_linear()
            .with_range(50.0, 200.0)
            .with_reverse(true),
        YAxis::new(SECONDARY, YAxisSide::Right, PriceScaleMode::Linear)
            .with_range(0.0, 500.0)
            .with_reverse(true),
    ]);
    let solved_reversed = solve_layout(&reversed_layout, PLOT);
    let reversed = compute_axis_scales(
        &series,
        &vp,
        &reversed_layout,
        &solved_reversed,
        &indicators,
        None,
    );
    assert!(reversed[0].primary().expect("primary").scale.reverse);
    assert!(
        reversed[0]
            .axis(SECONDARY)
            .expect("secondary")
            .scale
            .reverse
    );
    assert_eq!(
        (
            reversed[0].primary().expect("primary").scale.min,
            reversed[0].primary().expect("primary").scale.max
        ),
        (50.0, 200.0)
    );
    assert_eq!(
        (
            reversed[0].axis(SECONDARY).expect("secondary").scale.min,
            reversed[0].axis(SECONDARY).expect("secondary").scale.max
        ),
        (0.0, 500.0)
    );
}

#[test]
fn invalid_fixed_ranges_fall_back_to_auto_with_mode_aware_validation() {
    let series = series();
    let vp = viewport();
    let indicators = single_ma();

    let auto_log_layout = layout(vec![YAxis::new(
        YAxisId::PRIMARY,
        YAxisSide::Right,
        PriceScaleMode::Log,
    )]);
    let auto_log_solved = solve_layout(&auto_log_layout, PLOT);
    let auto_log = compute_axis_scales(
        &series,
        &vp,
        &auto_log_layout,
        &auto_log_solved,
        &indicators,
        None,
    );
    let auto_log_scale = auto_log[0].primary().expect("auto log").scale;
    assert_eq!(auto_log_scale.mode, PriceScaleMode::Log);
    assert!(auto_log_scale.min > 0.0);

    // 固定下界 <= 0 对 Log 非法：保留自动 Log 范围与模式。
    let bad_log_layout = layout(vec![
        YAxis::new(YAxisId::PRIMARY, YAxisSide::Right, PriceScaleMode::Log).with_range(-5.0, 10.0),
    ]);
    let bad_log_solved = solve_layout(&bad_log_layout, PLOT);
    let bad_log = compute_axis_scales(
        &series,
        &vp,
        &bad_log_layout,
        &bad_log_solved,
        &indicators,
        None,
    );
    assert_eq!(
        bad_log[0].primary().expect("bad log fallback").scale,
        auto_log_scale
    );
    assert_eq!(
        bad_log[0].primary().expect("bad log fallback").warning,
        None
    );

    let auto_linear_layout = layout(vec![YAxis::right_linear()]);
    let auto_linear_solved = solve_layout(&auto_linear_layout, PLOT);
    let auto_linear = compute_axis_scales(
        &series,
        &vp,
        &auto_linear_layout,
        &auto_linear_solved,
        &indicators,
        None,
    );
    let auto_linear_scale = auto_linear[0].primary().expect("auto linear").scale;
    for (min, max) in [(f64::NAN, 200.0), (20.0, 10.0), (10.0, f64::INFINITY)] {
        let bad_layout = layout(vec![YAxis::right_linear().with_range(min, max)]);
        let bad_solved = solve_layout(&bad_layout, PLOT);
        let bad = compute_axis_scales(&series, &vp, &bad_layout, &bad_solved, &indicators, None);
        assert_eq!(
            bad[0].primary().expect("bad linear fallback").scale,
            auto_linear_scale,
            "range {min}/{max}"
        );
        assert_eq!(bad[0].primary().expect("bad linear fallback").warning, None);
    }

    // Percent 合法固定范围保留自动缩放得到的正基期参考价。
    let percent_layout = layout(vec![
        YAxis::new(YAxisId::PRIMARY, YAxisSide::Right, PriceScaleMode::Percent)
            .with_range(90.0, 110.0),
    ]);
    let percent_solved = solve_layout(&percent_layout, PLOT);
    let percent = compute_axis_scales(
        &series,
        &vp,
        &percent_layout,
        &percent_solved,
        &indicators,
        None,
    );
    let percent_scale = percent[0].primary().expect("percent").scale;
    assert_eq!(percent_scale.mode, PriceScaleMode::Percent);
    assert_eq!((percent_scale.min, percent_scale.max), (90.0, 110.0));
    assert!(
        matches!(percent_scale.reference_price, Some(reference) if reference.is_finite() && reference > 0.0)
    );
    assert_eq!(percent[0].primary().expect("percent").warning, None);

    // 空输出轴的有效固定范围同样生效，不代表没有数据就忽略配置。
    let empty_fixed_layout = layout(vec![
        YAxis::right_linear(),
        YAxis::new(SECONDARY, YAxisSide::Right, PriceScaleMode::Linear).with_range(1000.0, 1500.0),
    ]);
    let empty_fixed_solved = solve_layout(&empty_fixed_layout, PLOT);
    let mut ma_only = single_ma();
    ma_only.sync_all(&series);
    let fixed = compute_axis_scales(
        &series,
        &vp,
        &empty_fixed_layout,
        &empty_fixed_solved,
        &ma_only,
        None,
    );
    let secondary = fixed[0].axis(SECONDARY).expect("secondary");
    assert_eq!((secondary.scale.min, secondary.scale.max), (1000.0, 1500.0));
    // 可见区间校验使用实际 plot，不影响范围计算；确保 fixture 在可见区内有值。
    assert!(!visible_range(&vp, empty_fixed_solved.panes[0].plot, series.len()).is_empty());
}

#[test]
fn price_scale_reverse_serde_defaults_false_and_round_trips() {
    let legacy = r#"{"mode":"Linear","min":10.0,"max":20.0,"top_pad_ratio":0.08,"bottom_pad_ratio":0.08,"reference_price":null}"#;
    let parsed: PriceScale = serde_json::from_str(legacy).expect("legacy PriceScale JSON");
    assert!(!parsed.reverse, "missing reverse defaults to false");
    assert_eq!((parsed.min, parsed.max), (10.0, 20.0));
    let reversed = PriceScale {
        reverse: true,
        ..parsed
    };
    let encoded = serde_json::to_value(reversed).expect("serialize reversed scale");
    assert_eq!(encoded.get("reverse"), Some(&serde_json::Value::Bool(true)));
    let round_trip: PriceScale =
        serde_json::from_value(encoded).expect("round-trip reversed scale");
    assert_eq!(round_trip, reversed);
    assert!(round_trip.reverse);
}
