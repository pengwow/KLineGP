//! P23 每轴独立自动范围：主图主轴、附加轴与副图轴互不混合。

use klinegp_core::axis_scale::{compute_axis_scales, resolve_indicator_axis_id};
use klinegp_core::data::{Bar, Period, Series};
use klinegp_core::geometry::Rect;
use klinegp_core::indicator::{IndicatorBinding, IndicatorId, IndicatorKey, IndicatorSet};
use klinegp_core::input::PaneId;
use klinegp_core::layout::{
    ChartLayout, DEFAULT_PRICE_AXIS_WIDTH, DEFAULT_TIME_AXIS_HEIGHT, Pane, PaneKind, YAxis,
    YAxisId, YAxisSide, solve_layout,
};
use klinegp_core::scale::{
    PriceScale, PriceScaleMode, ScaleWarning, Viewport, autoscale_outputs_with_blocks,
    autoscale_price_with_blocks, visible_range,
};

const PLOT: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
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
    Series::from_closed("AXIS", Period::Min1, bars).expect("valid fixture")
}

fn viewport() -> Viewport {
    Viewport {
        right: N as f64,
        bar_width: 4.0,
        right_padding_ratio: 0.08,
    }
}

fn pane(id: u32, kind: PaneKind, axes: Vec<YAxis>) -> Pane {
    Pane {
        id: PaneId(id),
        kind,
        height_ratio: 1.0,
        y_axes: axes,
        indicators: vec![],
    }
}

fn layout(panes: Vec<Pane>) -> ChartLayout {
    ChartLayout {
        panes,
        x_axis_height: DEFAULT_TIME_AXIS_HEIGHT,
        y_axis_width: DEFAULT_PRICE_AXIS_WIDTH,
        gap: 0.0,
    }
}

fn linear_template(mode: PriceScaleMode) -> PriceScale {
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

#[test]
fn main_primary_and_secondary_axes_have_independent_ranges() {
    let series = series();
    let chart_layout = layout(vec![pane(
        0,
        PaneKind::Main,
        vec![
            YAxis::right_linear(),
            YAxis::new(YAxisId(1), YAxisSide::Right, PriceScaleMode::Linear),
        ],
    )]);
    let solved = solve_layout(&chart_layout, PLOT);
    let mut indicators = IndicatorSet::from_bindings(&[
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
            y_axis_id: Some(YAxisId(1)),
        },
    ]);
    assert_eq!(indicators.len(), 2);
    indicators.sync_all(&series);
    let vp = viewport();
    let visible = visible_range(&vp, solved.panes[0].plot, series.len());
    let scales = compute_axis_scales(&series, &vp, &chart_layout, &solved, &indicators, None);
    assert_eq!(scales.len(), 1);
    let pane_scales = &scales[0];
    assert_eq!(pane_scales.pane_id, PaneId(0));
    assert_eq!(pane_scales.axes.len(), 2);
    let primary = pane_scales.primary().expect("primary axis");
    let secondary = pane_scales.axis(YAxisId(1)).expect("secondary axis");
    assert_eq!(pane_scales.axis(YAxisId(99)), None);
    assert!(primary.is_primary && !secondary.is_primary);
    assert_eq!(primary.pane_id, PaneId(0));
    assert_eq!(secondary.pane_id, PaneId(0));
    assert_eq!(primary.scale.mode, PriceScaleMode::Linear);
    assert_eq!(secondary.scale.mode, PriceScaleMode::Linear);
    assert_eq!(primary.warning, None);
    assert_eq!(secondary.warning, None);

    let ma = indicators.entry(IndicatorId(0)).expect("MA entry");
    let ma_values = ma.values(0).expect("MA values");
    let ma_blocks = ma.output_blocks(0).expect("MA blocks");
    let expected_primary = autoscale_price_with_blocks(
        &series,
        visible.clone(),
        &linear_template(PriceScaleMode::Linear),
        &[(ma_values, ma_blocks)],
    )
    .scale;
    assert_eq!(
        primary.scale, expected_primary,
        "main primary includes candles + its MA only"
    );
    let vol = indicators.entry(IndicatorId(1)).expect("VOL entry");
    let vol_values = vol.values(0).expect("VOL values");
    let vol_blocks = vol.output_blocks(0).expect("VOL blocks");
    let expected_secondary = autoscale_outputs_with_blocks(
        visible.clone(),
        &linear_template(PriceScaleMode::Linear),
        &[(vol_values, vol_blocks)],
    )
    .scale;
    assert_eq!(
        secondary.scale, expected_secondary,
        "secondary includes bound VOL only"
    );
    assert!(
        primary.scale.max < 300.0,
        "price axis must not include volume: {primary:?}"
    );
    assert!(
        secondary.scale.min > 500.0,
        "volume axis must not include price: {secondary:?}"
    );
    assert!(secondary.scale.max > secondary.scale.min);
    assert_eq!(pane_scales.scale_for(YAxisId(1)), Some(secondary.scale));
    assert_eq!(
        resolve_indicator_axis_id(ma, chart_layout.panes[0].y_axes.as_slice()),
        YAxisId::PRIMARY
    );
    assert_eq!(
        resolve_indicator_axis_id(vol, chart_layout.panes[0].y_axes.as_slice()),
        YAxisId(1)
    );
}

#[test]
fn pane_outputs_and_subpane_axes_do_not_mix() {
    let series = series();
    let chart_layout = layout(vec![
        pane(0, PaneKind::Main, vec![YAxis::right_linear()]),
        pane(
            1,
            PaneKind::Volume,
            vec![
                YAxis::right_linear(),
                YAxis::new(YAxisId(2), YAxisSide::Left, PriceScaleMode::Linear),
            ],
        ),
    ]);
    let solved = solve_layout(&chart_layout, PLOT);
    let mut indicators = IndicatorSet::from_bindings(&[
        IndicatorBinding {
            id: IndicatorId(0),
            pane: PaneId(0),
            key: IndicatorKey::ma(5),
            y_axis_id: None,
        },
        IndicatorBinding {
            id: IndicatorId(1),
            pane: PaneId(1),
            key: IndicatorKey::rsi(&[6, 12, 24]),
            y_axis_id: None,
        },
        IndicatorBinding {
            id: IndicatorId(2),
            pane: PaneId(1),
            key: IndicatorKey::vol(),
            y_axis_id: Some(YAxisId(2)),
        },
    ]);
    assert_eq!(indicators.len(), 3);
    indicators.sync_all(&series);
    let vp = viewport();
    let scales = compute_axis_scales(&series, &vp, &chart_layout, &solved, &indicators, None);
    assert_eq!(scales.len(), 2);
    assert_eq!(scales[0].axes.len(), 1);
    assert_eq!(scales[1].axes.len(), 2);
    assert_eq!(scales[1].pane_id, PaneId(1));
    let main = scales[0].primary().expect("main");
    let sub_primary = scales[1].primary().expect("sub primary");
    let sub_secondary = scales[1].axis(YAxisId(2)).expect("sub secondary");
    assert!(main.scale.max < 300.0, "main must exclude subpane volume");
    assert!(
        sub_primary.scale.max < 300.0,
        "sub primary must exclude other-axis volume"
    );
    assert!(
        sub_primary.scale.min >= 0.0 && sub_primary.scale.max <= 200.0,
        "RSI range only: {sub_primary:?}"
    );
    assert!(
        sub_secondary.scale.min > 500.0,
        "sub secondary must be volume only: {sub_secondary:?}"
    );
    assert_eq!(sub_primary.scale.mode, PriceScaleMode::Linear);
    assert_eq!(
        scales[1].scale_for(YAxisId::PRIMARY),
        Some(sub_primary.scale)
    );
    assert_eq!(scales[1].scale_for(YAxisId(99)), None);
}

#[test]
fn unknown_axis_bindings_fall_back_to_primary() {
    let series = series();
    let chart_layout = layout(vec![pane(
        0,
        PaneKind::Main,
        vec![
            YAxis::right_linear(),
            YAxis::new(YAxisId(1), YAxisSide::Right, PriceScaleMode::Linear),
        ],
    )]);
    let solved = solve_layout(&chart_layout, PLOT);
    let mut indicators = IndicatorSet::from_bindings(&[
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
            y_axis_id: Some(YAxisId(9)),
        },
    ]);
    indicators.sync_all(&series);
    let unknown = indicators.entry(IndicatorId(1)).expect("VOL");
    assert_eq!(unknown.y_axis_id(), Some(YAxisId(9)));
    assert_eq!(
        resolve_indicator_axis_id(unknown, &chart_layout.panes[0].y_axes),
        YAxisId::PRIMARY
    );
    let vp = viewport();
    let scales = compute_axis_scales(&series, &vp, &chart_layout, &solved, &indicators, None);
    let primary = scales[0].primary().expect("primary");
    let secondary = scales[0].axis(YAxisId(1)).expect("secondary");
    assert!(
        primary.scale.max > 900.0,
        "unknown VOL binder widens primary: {primary:?}"
    );
    let visible = visible_range(&vp, solved.panes[0].plot, series.len());
    let ma = indicators.entry(IndicatorId(0)).expect("MA");
    let expected = autoscale_price_with_blocks(
        &series,
        visible,
        &linear_template(PriceScaleMode::Linear),
        &[
            (
                ma.values(0).expect("MA values"),
                ma.output_blocks(0).expect("MA blocks"),
            ),
            (
                unknown.values(0).expect("VOL values"),
                unknown.output_blocks(0).expect("VOL blocks"),
            ),
        ],
    )
    .scale;
    assert_eq!(primary.scale, expected);
    // 没有绑定输出的副轴保留合法模板域，不获得主图输出。
    assert_eq!(secondary.scale, linear_template(PriceScaleMode::Linear));
    assert_eq!(secondary.warning, None);
}

#[test]
fn empty_axis_list_uses_implicit_primary_for_all_pane_indicators() {
    let series = series();
    let chart_layout = layout(vec![pane(0, PaneKind::Main, vec![])]);
    let solved = solve_layout(&chart_layout, PLOT);
    let mut indicators = IndicatorSet::from_bindings(&[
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
            y_axis_id: Some(YAxisId(9)),
        },
    ]);
    indicators.sync_all(&series);
    let vp = viewport();
    let scales = compute_axis_scales(
        &series,
        &vp,
        &chart_layout,
        &solved,
        &indicators,
        Some(PriceScaleMode::Linear),
    );
    assert_eq!(scales.len(), 1);
    assert_eq!(scales[0].axes.len(), 1);
    let implicit = scales[0].primary().expect("implicit primary");
    assert_eq!(implicit.axis_id, YAxisId::PRIMARY);
    assert!(implicit.is_primary);
    let visible = visible_range(&vp, solved.panes[0].plot, series.len());
    let ma = indicators.entry(IndicatorId(0)).expect("MA");
    let vol = indicators.entry(IndicatorId(1)).expect("VOL");
    let expected = autoscale_price_with_blocks(
        &series,
        visible,
        &linear_template(PriceScaleMode::Linear),
        &[
            (
                ma.values(0).expect("MA values"),
                ma.output_blocks(0).expect("MA blocks"),
            ),
            (
                vol.values(0).expect("VOL values"),
                vol.output_blocks(0).expect("VOL blocks"),
            ),
        ],
    )
    .scale;
    assert_eq!(implicit.scale, expected);
    assert!(implicit.scale.max > 900.0);

    // 空 y_axes 的解析结果同样是隐式 PRIMARY，未知与 None 都无法逃逸出该主轴。
    assert_eq!(resolve_indicator_axis_id(ma, &[]), YAxisId::PRIMARY);
    assert_eq!(resolve_indicator_axis_id(vol, &[]), YAxisId::PRIMARY);
}

#[test]
fn axis_modes_are_honored_with_primary_main_override_and_percent_fallback_warning() {
    let series = series();
    let chart_layout = layout(vec![pane(
        0,
        PaneKind::Main,
        vec![
            YAxis::new(YAxisId(0), YAxisSide::Right, PriceScaleMode::Log),
            YAxis::new(YAxisId(1), YAxisSide::Left, PriceScaleMode::Percent),
        ],
    )]);
    let solved = solve_layout(&chart_layout, PLOT);
    let mut indicators = IndicatorSet::from_bindings(&[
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
            y_axis_id: Some(YAxisId(1)),
        },
    ]);
    indicators.sync_all(&series);
    let vp = viewport();
    let configured = compute_axis_scales(&series, &vp, &chart_layout, &solved, &indicators, None);
    let primary = configured[0].primary().expect("primary");
    assert_eq!(
        primary.scale.mode,
        PriceScaleMode::Log,
        "main primary now honors YAxis.mode"
    );
    assert_eq!(primary.warning, None);
    let secondary = configured[0].axis(YAxisId(1)).expect("secondary");
    // Percent 没有正基期参考，自动降级为 Linear 并报告原因。
    assert_eq!(secondary.scale.mode, PriceScaleMode::Linear);
    assert_eq!(
        secondary.warning,
        Some(ScaleWarning::PercentReferenceFallback)
    );
    assert!(secondary.scale.min > 500.0);

    let overridden = compute_axis_scales(
        &series,
        &vp,
        &chart_layout,
        &solved,
        &indicators,
        Some(PriceScaleMode::Linear),
    );
    let primary_override = overridden[0].primary().expect("primary");
    assert_eq!(primary_override.scale.mode, PriceScaleMode::Linear);
    assert_eq!(primary_override.warning, None);
    assert_eq!(
        overridden[0]
            .axis(YAxisId(1))
            .expect("secondary")
            .scale
            .mode,
        PriceScaleMode::Linear
    );
    assert_eq!(
        overridden[0].axis(YAxisId(1)).expect("secondary").warning,
        Some(ScaleWarning::PercentReferenceFallback)
    );

    // 覆盖仅针对主图主轴；副图主轴及附加轴的 mode 仍由各自 YAxis 决定。
    let sub_layout = layout(vec![pane(
        0,
        PaneKind::Volume,
        vec![YAxis::new(
            YAxisId(0),
            YAxisSide::Right,
            PriceScaleMode::Log,
        )],
    )]);
    let sub_solved = solve_layout(&sub_layout, PLOT);
    let mut sub_ind = IndicatorSet::from_bindings(&[IndicatorBinding {
        id: IndicatorId(0),
        pane: PaneId(0),
        key: IndicatorKey::vol(),
        y_axis_id: None,
    }]);
    sub_ind.sync_all(&series);
    let sub_scales = compute_axis_scales(
        &series,
        &vp,
        &sub_layout,
        &sub_solved,
        &sub_ind,
        Some(PriceScaleMode::Linear),
    );
    let sub_primary = sub_scales[0].primary().expect("sub primary");
    assert_eq!(sub_primary.scale.mode, PriceScaleMode::Log);
    assert_eq!(sub_primary.warning, None);
}
