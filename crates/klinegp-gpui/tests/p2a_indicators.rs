#![cfg(feature = "gpui-test-support")]
//! 无头 GPUI 集成测试：P20 的指标键及 P21 的 EMV/AVP 通过运行时 API 创建、参数弹窗可达、
//! 图例命中、SAR 圆点渲染/切换与成交额更新触发重建。

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::indicator::{IndicatorKey, IndicatorKind, create_indicator};
use klinegp_core::{
    Bar, ChartLayout, INDICATOR_CIRCLE_RADIUS, LegendAction, LegendHit, PaneId, Period, Prim,
    SceneBuilder, Series, Theme, build_legends,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

fn make_series(count: usize) -> Series {
    let start = 1_704_067_200_000_i64;
    let mut bars = Vec::with_capacity(count);
    for i in 0..count {
        let base = 100.0 + (i % 29) as f64 * 0.5;
        let wave = ((i as f64) * 0.11).sin() * 3.0;
        let open = base;
        let close = base + wave + if i % 2 == 0 { 0.4 } else { -0.2 };
        let high = open.max(close) + 0.4;
        let low = open.min(close) - 0.3;
        bars.push(Bar {
            ts: start + i as i64 * 60_000,
            open,
            high,
            low,
            close,
            volume: 800.0 + (i % 13) as f64 * 90.0,
        });
    }
    Series::from_closed("P2A-GPUI", Period::Min1, bars).expect("valid deterministic test series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn legend_hits(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<LegendHit> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let solved = view
                .solved_layout()
                .expect("legend geometry needs a solved layout");
            let mut builder = SceneBuilder::new();
            build_legends(
                &mut builder,
                &solved,
                view.layout(),
                view.indicators(),
                view.theme(),
            )
        })
    })
}

fn screen_point(x: f64, y: f64) -> Point<Pixels> {
    point(px(x as f32), px(y as f32))
}

fn rect_center(rect: klinegp_core::Rect) -> Point<Pixels> {
    screen_point(
        rect.left() + rect.width / 2.0,
        rect.top() + rect.height / 2.0,
    )
}

fn click_point(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);
}

fn circle_colors(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Vec<klinegp_core::Color> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let scene = view.scene_for_tests().expect("scene must exist after draw");
            scene
                .prims
                .iter()
                .filter_map(|sp| match &sp.prim {
                    Prim::Quad {
                        color,
                        corner_radius,
                        ..
                    } if (*corner_radius - INDICATOR_CIRCLE_RADIUS).abs() < 1e-12 => Some(*color),
                    _ => None,
                })
                .collect()
        })
    })
}

const EXTENDED_KINDS: [IndicatorKind; 20] = [
    IndicatorKind::Sma,
    IndicatorKind::Bbi,
    IndicatorKind::Bias,
    IndicatorKind::Brar,
    IndicatorKind::Cci,
    IndicatorKind::Dmi,
    IndicatorKind::Cr,
    IndicatorKind::Psy,
    IndicatorKind::Dma,
    IndicatorKind::Trix,
    IndicatorKind::Obv,
    IndicatorKind::Vr,
    IndicatorKind::Wr,
    IndicatorKind::Mtm,
    IndicatorKind::Sar,
    IndicatorKind::Ao,
    IndicatorKind::Roc,
    IndicatorKind::Pvt,
    IndicatorKind::Emv,
    IndicatorKind::Avp,
];

#[gpui::test]
fn all_extended_indicator_keys_work_through_runtime_api_dialog_and_legend(cx: &mut TestAppContext) {
    let series = make_series(320);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series.clone(), ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().len())),
        5,
        "default bindings stay at five"
    );
    for kind in EXTENDED_KINDS {
        let key = IndicatorKey::default_for(kind);
        let id = view
            .update(cx, |view, cx| {
                view.create_indicator(PaneId(0), key.clone(), cx)
            })
            .expect("runtime API must accept every extended default key");
        draw(cx);
        let (entry_ok, frame) = cx.update(|_, cx| {
            view.read_with(cx, |view, _| {
                let expected = create_indicator(&key).expect("default key valid");
                let entry = view.indicators().entry(id).expect("entry exists");
                let entry_ok = entry.builtin_key() == Some(&key)
                    && entry.outputs() == expected.outputs()
                    && entry.runtime().warmup() == expected.warmup()
                    && (0..entry.outputs().len()).all(|output| {
                        entry
                            .values(output)
                            .is_some_and(|values| values.len() == 320)
                    })
                    && entry
                        .values(0)
                        .is_some_and(|values| values.iter().any(|v| v.is_finite()));
                (entry_ok, view.frame_stats())
            })
        });
        assert!(
            entry_ok,
            "{}: runtime entry metadata/values",
            key.display_name()
        );
        assert!(
            frame.indicator_prims > 0,
            "{}: expected rendered indicator primitives",
            key.display_name()
        );
        assert_eq!(
            frame.paint.skipped_total(),
            0,
            "{}: paint",
            key.display_name()
        );

        // 图例必须包含每个输出的切换命中区，并有参数入口（存在参数时）。
        let hits = legend_hits(cx, &view);
        let output_count = create_indicator(&key).expect("valid").outputs().len();
        for output in 0..output_count {
            assert!(
                hits.iter().any(|hit| hit.action
                    == LegendAction::ToggleOutput {
                        indicator: id,
                        output,
                    }),
                "{}: missing legend toggle for output {output}",
                key.display_name()
            );
        }
        let has_params = hits
            .iter()
            .any(|hit| hit.action == LegendAction::EditParams { indicator: id });
        assert_eq!(
            has_params,
            !key.params.is_empty(),
            "{}: parameter legend entry",
            key.display_name()
        );

        // 参数弹窗可达性：有参数的键可打开、字段/标签/标题一致；PVT 无参数不可打开。
        if key.params.is_empty() {
            assert!(
                !view.update(cx, |view, cx| view.open_param_dialog(id, cx)),
                "{}: no-parameter indicator must not open a dialog",
                key.display_name()
            );
        } else {
            assert!(
                view.update(cx, |view, cx| view.open_param_dialog(id, cx)),
                "{}: open parameter dialog",
                key.display_name()
            );
            let (fields, labels, title) = cx.update(|_, cx| {
                view.read_with(cx, |view, _| {
                    let dialog = view.param_dialog().expect("dialog opens");
                    (
                        dialog.fields().to_vec(),
                        dialog.labels().to_vec(),
                        dialog.title(),
                    )
                })
            });
            assert_eq!(labels, key.kind.param_labels().to_vec());
            assert_eq!(fields.len(), key.kind.param_count());
            assert_eq!(title, format!("指标参数 · {}", key.kind.name()));
            assert!(
                view.update(cx, |view, cx| view.confirm_param_dialog(cx)),
                "{}: confirm unchanged defaults closes dialog",
                key.display_name()
            );
        }

        assert!(
            view.update(cx, |view, cx| view.remove_indicator(id, cx)),
            "{}: remove indicator",
            key.display_name()
        );
        draw(cx);
        assert_eq!(
            cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().len())),
            5,
            "{}: default set restored after removal",
            key.display_name()
        );
    }
    let layout = cx.update(|_, cx| view.read_with(cx, |view, _| view.layout().clone()));
    assert_eq!(layout, ChartLayout::analysis_default());
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().len())),
        5,
        "default five indicators remain"
    );
}

#[gpui::test]
fn sar_circle_output_renders_and_legend_click_toggles_it(cx: &mut TestAppContext) {
    let series = make_series(320);
    let theme = Theme::dark();
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::default(), theme.clone(), cx)
    });
    draw(cx);
    let sar_id = view
        .update(cx, |view, cx| {
            view.create_indicator(PaneId(0), IndicatorKey::sar(2.0, 2.0, 20.0), cx)
        })
        .expect("SAR creates at runtime");
    draw(cx);
    let colors = circle_colors(cx, &view);
    assert!(
        colors.len() > 50,
        "SAR should draw many dots: {}",
        colors.len()
    );
    assert!(
        colors
            .iter()
            .all(|color| *color == theme.up || *color == theme.down),
        "SAR dots use only up/down theme colors"
    );
    assert!(colors.contains(&theme.up));
    assert!(colors.contains(&theme.down));
    let stats_before = cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()));
    assert!(stats_before.indicator_prims > 0);

    let hits = legend_hits(cx, &view);
    let toggle = hits
        .iter()
        .find(|hit| {
            hit.action
                == LegendAction::ToggleOutput {
                    indicator: sar_id,
                    output: 0,
                }
        })
        .expect("SAR legend toggle hit");
    click_point(cx, rect_center(toggle.rect));
    assert_eq!(
        circle_colors(cx, &view).len(),
        0,
        "hiding SAR removes all circles"
    );
    let stats_hidden = cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()));
    assert!(
        stats_hidden.indicator_prims < stats_before.indicator_prims,
        "hidden output no longer contributes indicator prims"
    );
    assert!(cx.update(|_, cx| {
        view.read_with(cx, |view, _| !view.indicators().is_visible(sar_id, 0))
    }));

    let hits = legend_hits(cx, &view);
    let toggle = hits
        .iter()
        .find(|hit| {
            hit.action
                == LegendAction::ToggleOutput {
                    indicator: sar_id,
                    output: 0,
                }
        })
        .expect("hidden SAR legend hit still toggleable");
    click_point(cx, rect_center(toggle.rect));
    assert!(
        circle_colors(cx, &view).len() > 50,
        "showing SAR restores dots"
    );
}

#[gpui::test]
fn view_turnover_update_rebuilds_avp_and_rejects_invalid_updates(cx: &mut TestAppContext) {
    let base = make_series(120);
    let bars = base.closed().to_vec();
    let count = bars.len();
    let initial_turnover: Vec<f64> = (0..count).map(|i| 1000.0 + i as f64 * 50.0).collect();
    let series = Series::from_closed_with_turnover(
        "P21-GPUI",
        Period::Min1,
        bars.clone(),
        initial_turnover.clone(),
    )
    .expect("series with turnover");
    let volume_total: f64 = bars.iter().map(|bar| bar.volume).sum();
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let avp_id = view
        .update(cx, |view, cx| {
            view.create_indicator(PaneId(0), IndicatorKey::avp(), cx)
        })
        .expect("AVP creates at runtime");
    draw(cx);
    let last = |cx: &mut VisualTestContext| -> Option<f64> {
        cx.update(|_, cx| {
            view.read_with(cx, |view, _| {
                view.indicators()
                    .entry(avp_id)
                    .and_then(|entry| entry.values(0))
                    .and_then(|values| values.get(count - 1))
                    .copied()
            })
        })
    };
    let initial = last(cx).expect("AVP finite from first nonzero volume");
    let expected_initial: f64 = initial_turnover.iter().sum::<f64>() / volume_total;
    assert!((initial - expected_initial).abs() < 1e-9);

    // 通过 View 的公开入口替换成交额，不换 Series 实例；AVP 必须全量重建。
    view.update(cx, |view, cx| view.set_turnover(Some(vec![2.0; count]), cx))
        .expect("valid view turnover update");
    draw(cx);
    let doubled = last(cx).expect("rebuilt AVP finite");
    assert!((doubled - (2.0 * count as f64 / volume_total)).abs() < 1e-9);
    assert_ne!(initial, doubled);

    let error = view
        .update(cx, |view, cx| {
            view.set_turnover(Some(vec![-1.0; count]), cx)
        })
        .expect_err("negative turnover must fail");
    assert!(error.to_string().contains("invalid turnover"));
    draw(cx);
    let after_error = last(cx).expect("failed update leaves values");
    assert_eq!(after_error, doubled);

    view.update(cx, |view, cx| view.set_turnover(None, cx))
        .expect("clear turnover");
    draw(cx);
    assert_eq!(
        last(cx),
        Some(0.0),
        "missing turnover contributes zero cumulatively"
    );
}
