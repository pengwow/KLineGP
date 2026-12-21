#![cfg(feature = "gpui-test-support")]
//! P28 运行时轴尺寸与 pane 间距：布局、真实场景、缓存与视口协调验收。

use std::sync::Arc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    AxisLayoutOptions, Bar, ChartLayout, DEFAULT_PRICE_AXIS_WIDTH, IndicatorBinding, IndicatorId,
    IndicatorKey, Layer, PRICE_AXIS_LABEL_INSET, PaneId, Period, PriceScaleMode, Prim, Scene,
    Series, TextAlign, Theme, Viewport, YAxis, YAxisId, YAxisSide, auto_follow_right,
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
    Series::from_closed("P28-LAYOUT", Period::Min1, bars).expect("valid deterministic series")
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

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "{what}: expected {expected}, got {actual}"
    );
}

fn near(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-6
}

fn assert_scene_invalidated(before: &Arc<Scene>, after: Option<Arc<Scene>>) {
    if let Some(after) = after {
        assert!(
            !Arc::ptr_eq(before, &after),
            "a changed axis layout must not leave the previous scene cached"
        );
    }
}

fn axis_lines(scene: &Scene) -> Vec<(f64, f64, f64, f64)> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Axis)
        .filter_map(|item| match &item.prim {
            Prim::Line { from, to, .. } => Some((from.x, from.y, to.x, to.y)),
            _ => None,
        })
        .collect()
}

fn axis_texts(scene: &Scene) -> Vec<(String, f64, f64, TextAlign)> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Axis)
        .filter_map(|item| match &item.prim {
            Prim::Text {
                pos, text, align, ..
            } => Some((text.to_string(), pos.x, pos.y, *align)),
            _ => None,
        })
        .collect()
}

fn two_axis_config() -> ChartConfig {
    let mut layout = ChartLayout::single_main();
    layout.panes[0].y_axes.push(YAxis::new(
        SECONDARY,
        YAxisSide::Left,
        PriceScaleMode::Linear,
    ));
    layout.panes[0].indicators = vec![IndicatorId(0), IndicatorId(1)];
    ChartConfig {
        layout,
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
fn runtime_options_update_solved_geometry_and_real_scene_without_clearing_chart_state(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), two_axis_config(), Theme::dark(), cx)
    });
    draw(cx);

    let baseline_scene = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("baseline scene")
    });
    let baseline_solved = snapshot(cx, &view, |view| {
        view.solved_layout().expect("baseline solved layout")
    });
    let baseline_viewport = snapshot(cx, &view, |view| view.viewport());
    let baseline_auto_follow = snapshot(cx, &view, |view| view.state().auto_follow());
    let baseline_state_revision = snapshot(cx, &view, |view| view.state().revision());
    let baseline_keys = snapshot(cx, &view, |view| {
        view.indicators()
            .entries()
            .iter()
            .map(|entry| entry.builtin_key().cloned().expect("builtin indicator"))
            .collect::<Vec<_>>()
    });
    let baseline_overlays = snapshot(cx, &view, |view| {
        view.overlays()
            .iter()
            .map(|overlay| overlay.id)
            .collect::<Vec<_>>()
    });
    let baseline_light = snapshot(cx, &view, |view| view.is_light_theme());
    assert_eq!(
        snapshot(cx, &view, |view| view.axis_layout_options()),
        AxisLayoutOptions::default()
    );
    let available = baseline_solved.available;
    assert_eq!(baseline_solved.panes.len(), 1);
    let baseline_plot = baseline_solved.panes[0].plot;
    close(
        baseline_plot.width,
        available.width - 2.0 * DEFAULT_PRICE_AXIS_WIDTH,
        "baseline two-axis plot width",
    );

    let options = AxisLayoutOptions::default()
        .with_x_axis_height(19.0)
        .with_y_axis_width(92.0)
        .with_gap(6.0);
    // 在同一个 update 闭包内读：测试宿主可能在闭包返回后立即补画一帧，
    // 因此直接调用 setter 后、补画前的状态必须在此闭包内采样。
    let (changed, immediate) = view.update(cx, |view, cx| {
        let changed = view.set_axis_layout_options(options, cx);
        let values = (
            view.axis_layout_options(),
            view.layout().clone(),
            view.solved_layout()
                .expect("solved recomputed without draw"),
            view.scene_for_tests(),
            view.viewport(),
            view.state().revision(),
            view.state().auto_follow(),
            view.is_light_theme(),
            view.indicators()
                .entries()
                .iter()
                .map(|entry| entry.builtin_key().cloned().expect("builtin indicator"))
                .collect::<Vec<_>>(),
            view.overlays()
                .iter()
                .map(|overlay| overlay.id)
                .collect::<Vec<_>>(),
        );
        (changed, values)
    });
    assert!(changed);
    assert_eq!(immediate.0, options);
    assert_eq!(immediate.1.axis_layout_options(), options);
    let immediate_solved = immediate.2;
    assert_eq!(immediate_solved.available, available);
    assert_eq!(immediate_solved.panes.len(), 1);
    let immediate_plot = immediate_solved.panes[0].plot;
    close(
        immediate_plot.width,
        available.width - 2.0 * 92.0,
        "plot width after widening both axes",
    );
    close(
        immediate_solved.x_axis.height,
        19.0,
        "time axis follows runtime height",
    );
    close(
        immediate_solved.panes[0].left_axis.width,
        92.0,
        "left axis width",
    );
    close(
        immediate_solved.panes[0].price_axis.width,
        92.0,
        "right axis width",
    );
    assert_scene_invalidated(&baseline_scene, immediate.3);
    assert_eq!(immediate.4, baseline_viewport);
    assert_eq!(immediate.5, baseline_state_revision);
    assert_eq!(immediate.6, baseline_auto_follow);
    assert_eq!(immediate.7, baseline_light);
    assert_eq!(immediate.8, baseline_keys);
    assert_eq!(immediate.9, baseline_overlays);

    draw(cx);
    let (scene, solved, axis_layouts, skipped) = snapshot(cx, &view, |view| {
        (
            view.scene_for_tests().expect("scene after relayout"),
            view.solved_layout().expect("solved after relayout"),
            view.y_axis_layouts(PANE)
                .expect("axis layouts after relayout"),
            view.frame_stats().paint.skipped_total(),
        )
    });
    assert!(skipped == 0, "relayout paints without skips, got {skipped}");
    assert!(!Arc::ptr_eq(&baseline_scene, &scene));
    assert_eq!(solved.panes.len(), 1);
    let plot = solved.panes[0].plot;
    close(plot.width, immediate_plot.width, "drawn plot width");
    close(
        solved.panes[0].left_axis.width,
        92.0,
        "drawn left axis width",
    );
    close(
        solved.panes[0].price_axis.width,
        92.0,
        "drawn right axis width",
    );
    assert_eq!(axis_layouts.axes.len(), 2);
    let right_geometry = axis_layouts.axis(YAxisId::PRIMARY).expect("primary axis");
    let left_geometry = axis_layouts.axis(SECONDARY).expect("secondary axis");
    close(right_geometry.rect.width, 92.0, "primary solved width");
    close(left_geometry.rect.width, 92.0, "secondary solved width");
    close(
        right_geometry.rect.x,
        plot.right(),
        "primary axis at plot right",
    );
    close(
        left_geometry.rect.right(),
        plot.left(),
        "left axis at plot left",
    );

    let lines = axis_lines(&scene);
    assert!(
        lines.iter().any(|&(fx, fy, tx, ty)| {
            near(fx, plot.right())
                && near(tx, plot.right())
                && near(fy, plot.top())
                && near(ty, plot.bottom())
        }),
        "scene must draw the right axis border at the new plot right: {lines:?}"
    );
    assert!(
        lines.iter().any(|&(fx, fy, tx, ty)| {
            near(fx, plot.left())
                && near(tx, plot.left())
                && near(fy, plot.top())
                && near(ty, plot.bottom())
        }),
        "scene must draw the left axis border at the new plot left: {lines:?}"
    );
    let time_axis = solved.x_axis;
    assert!(
        lines.iter().any(|&(fx, fy, tx, ty)| {
            near(fx, time_axis.left())
                && near(tx, time_axis.right())
                && near(fy, time_axis.top())
                && near(ty, time_axis.top())
        }),
        "time axis border must sit at the runtime x_axis_height: {lines:?}"
    );
    let labels = axis_texts(&scene);
    assert!(
        labels.iter().any(|(_, x, _, align)| {
            near(*x, plot.right() + PRICE_AXIS_LABEL_INSET) && *align == TextAlign::Left
        }),
        "right axis labels should be inset from the new plot right: {labels:?}"
    );
    assert!(
        labels.iter().any(|(_, x, _, align)| {
            near(*x, plot.left() - PRICE_AXIS_LABEL_INSET) && *align == TextAlign::Right
        }),
        "left axis labels should be inset from the new plot left: {labels:?}"
    );
    assert!(
        labels.iter().any(|(_, x, y, align)| {
            *align == TextAlign::Center
                && near(*y, time_axis.top() + time_axis.height / 2.0)
                && *x >= time_axis.left()
                && *x <= time_axis.right()
        }),
        "time labels should be vertically centered in the new 19px axis: {labels:?}"
    );

    // 自动跟随仍开启时，下一帧按新绘图区宽度重新对齐右边界；不使用旧宽度。
    let final_viewport = snapshot(cx, &view, |view| view.viewport());
    let expected_right = auto_follow_right(
        180,
        baseline_viewport.bar_width,
        plot.width,
        baseline_viewport.right_padding_ratio,
    );
    close(
        expected_right,
        final_viewport.right,
        "auto-follow target uses new width",
    );
    assert_eq!(
        final_viewport.bar_width, baseline_viewport.bar_width,
        "zoom level preserved"
    );
    assert!(snapshot(cx, &view, |view| view.state().auto_follow()));
    assert!(
        snapshot(cx, &view, |view| view.state().revision()) >= baseline_state_revision,
        "only the expected auto-follow viewport reconciliation may advance state"
    );
    assert_eq!(snapshot(cx, &view, |view| view.series().len()), 180);
    assert_eq!(
        snapshot(cx, &view, |view| view
            .indicators()
            .entries()
            .iter()
            .map(|entry| entry.builtin_key().cloned().expect("builtin indicator"))
            .collect::<Vec<_>>()),
        baseline_keys
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.is_light_theme()),
        baseline_light
    );
}

#[gpui::test]
fn gap_and_zero_options_repaint_every_pane_and_restore_defaults(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let baseline = snapshot(cx, &view, |view| {
        view.solved_layout().expect("baseline analysis layout")
    });
    assert_eq!(baseline.panes.len(), 4);
    let available = baseline.available;

    let spaced = AxisLayoutOptions::new(22.0, 82.0, 14.0);
    assert!(view.update(cx, |view, cx| view.set_axis_layout_options(spaced, cx)));
    let solved_before_draw = snapshot(cx, &view, |view| {
        view.solved_layout().expect("recomputed before draw")
    });
    assert_eq!(solved_before_draw.panes.len(), 4);
    close(
        solved_before_draw.x_axis.height,
        22.0,
        "runtime time axis height",
    );
    for (index, pane) in solved_before_draw.panes.iter().enumerate() {
        close(pane.plot.width, available.width - 82.0, "pane plot width");
        close(pane.price_axis.width, 82.0, "pane right axis width");
        assert_eq!(pane.left_axis.width, 0.0);
        if index > 0 {
            close(
                pane.outer.top() - solved_before_draw.panes[index - 1].outer.bottom(),
                14.0,
                "adjacent pane gap",
            );
        }
    }
    draw(cx);
    let (scene, solved, skipped) = snapshot(cx, &view, |view| {
        (
            view.scene_for_tests().expect("spaced scene"),
            view.solved_layout().expect("spaced solved"),
            view.frame_stats().paint.skipped_total(),
        )
    });
    assert!(
        skipped == 0,
        "spaced layout paints without skips, got {skipped}"
    );
    let lines = axis_lines(&scene);
    for pair in solved.panes.windows(2) {
        let boundary = (pair[0].outer.bottom() + pair[1].outer.top()) / 2.0;
        assert!(
            lines.iter().any(|&(fx, fy, tx, ty)| {
                near(fx, available.left())
                    && near(tx, available.right())
                    && near(fy, boundary)
                    && near(ty, boundary)
            }),
            "pane divider should stay centered in the runtime 14px gap at {boundary}: {lines:?}"
        );
    }
    let labels = axis_texts(&scene);
    assert!(
        labels.iter().any(|(_, _, y, align)| {
            *align == TextAlign::Center && near(*y, solved.x_axis.top() + 11.0)
        }),
        "time labels should center in the runtime 22px time axis: {labels:?}"
    );

    let zeros = AxisLayoutOptions::new(0.0, 0.0, 0.0);
    assert!(view.update(cx, |view, cx| view.set_axis_layout_options(zeros, cx)));
    let zero_solved = snapshot(cx, &view, |view| {
        view.solved_layout().expect("zero options solved")
    });
    assert_eq!(zero_solved.panes.len(), 4);
    assert_eq!(zero_solved.x_axis.height, 0.0);
    for (index, pane) in zero_solved.panes.iter().enumerate() {
        close(
            pane.plot.width,
            available.width,
            "zero-axis plot fills width",
        );
        assert_eq!(pane.price_axis.width, 0.0);
        assert_eq!(pane.left_axis.width, 0.0);
        if index > 0 {
            close(
                pane.outer.top() - zero_solved.panes[index - 1].outer.bottom(),
                0.0,
                "zero gap",
            );
        }
    }
    draw(cx);
    let (zero_scene, zero_skipped) = snapshot(cx, &view, |view| {
        (
            view.scene_for_tests().expect("zero-options scene"),
            view.frame_stats().paint.skipped_total(),
        )
    });
    assert!(zero_skipped == 0, "zero layout paints without skips");
    let zero_lines = axis_lines(&zero_scene);
    assert!(
        zero_lines.iter().all(|&(_, fy, _, ty)| near(fy, ty)),
        "zero-width axes and zero-height time axis must not draw vertical axes: {zero_lines:?}"
    );
    assert_eq!(zero_lines.len(), 3, "only the three pane dividers remain");
    assert!(
        axis_texts(&zero_scene).is_empty(),
        "zero-width price axes and zero-height time axis emit no axis labels"
    );

    let defaults = AxisLayoutOptions::default();
    assert!(view.update(cx, |view, cx| view.set_axis_layout_options(defaults, cx)));
    draw(cx);
    let (restored_scene, restored_solved) = snapshot(cx, &view, |view| {
        (
            view.scene_for_tests().expect("restored scene"),
            view.solved_layout().expect("restored solved"),
        )
    });
    close(
        restored_solved.x_axis.height,
        28.0,
        "restored time axis height",
    );
    close(
        restored_solved.panes[0].plot.width,
        available.width - DEFAULT_PRICE_AXIS_WIDTH,
        "restored plot width",
    );
    for pair in restored_solved.panes.windows(2) {
        close(
            pair[1].outer.top(),
            pair[0].outer.bottom(),
            "restored zero gap",
        );
    }
    assert!(!axis_texts(&restored_scene).is_empty());
    assert!(
        axis_lines(&restored_scene)
            .iter()
            .any(|&(fx, _, tx, _)| near(fx, tx))
    );
}

#[gpui::test]
fn invalid_and_unchanged_options_are_noops_that_preserve_cache(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(60),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let cached = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("initially cached scene")
    });
    let state_revision = snapshot(cx, &view, |view| view.state().revision());
    let solved = snapshot(cx, &view, |view| {
        view.solved_layout().expect("initial solved")
    });
    for invalid in [
        AxisLayoutOptions::new(f64::NAN, 76.0, 0.0),
        AxisLayoutOptions::new(28.0, f64::INFINITY, 0.0),
        AxisLayoutOptions::new(28.0, 76.0, -1.0),
    ] {
        assert!(!view.update(cx, |view, cx| view.set_axis_layout_options(invalid, cx)));
        assert_eq!(
            snapshot(cx, &view, |view| view.axis_layout_options()),
            AxisLayoutOptions::default()
        );
        assert!(Arc::ptr_eq(
            &cached,
            &snapshot(cx, &view, |view| view
                .scene_for_tests()
                .expect("invalid options keep cache"))
        ));
        assert_eq!(
            snapshot(cx, &view, |view| view.state().revision()),
            state_revision
        );
        assert_eq!(
            snapshot(cx, &view, |view| view
                .solved_layout()
                .expect("solved stays")),
            solved
        );
    }

    let unchanged = view.update(cx, |view, cx| {
        view.set_axis_layout_options(AxisLayoutOptions::default(), cx)
    });
    assert!(!unchanged);
    assert!(Arc::ptr_eq(
        &cached,
        &snapshot(cx, &view, |view| view
            .scene_for_tests()
            .expect("unchanged options keep cache"))
    ));

    let changed = AxisLayoutOptions::default().with_y_axis_width(120.0);
    assert!(view.update(cx, |view, cx| view.set_axis_layout_options(changed, cx)));
    assert_eq!(
        snapshot(cx, &view, |view| view.axis_layout_options()),
        changed
    );
    assert_scene_invalidated(&cached, snapshot(cx, &view, |view| view.scene_for_tests()));
    draw(cx);
    let rebuilt = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("rebuilt after valid change")
    });
    assert!(!Arc::ptr_eq(&cached, &rebuilt));
    assert!(!view.update(cx, |view, cx| view.set_axis_layout_options(changed, cx)));
    let still_cached = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("cache after repeated change")
    });
    assert!(Arc::ptr_eq(&rebuilt, &still_cached));
    let revision_after_rebuild = snapshot(cx, &view, |view| view.state().revision());
    assert_eq!(
        snapshot(cx, &view, |view| view.state().revision()),
        revision_after_rebuild
    );
}

#[gpui::test]
fn width_change_reconciles_auto_follow_and_programmatic_viewport_using_new_plot_width(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(300),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let baseline = snapshot(cx, &view, |view| {
        (
            view.solved_layout().expect("baseline solved"),
            view.viewport(),
        )
    });
    let available = baseline.0.available;
    let baseline_width = baseline.0.panes[0].plot.width;
    let baseline_viewport = baseline.1;
    assert!(baseline_viewport.right.is_finite());
    let revision_before = snapshot(cx, &view, |view| view.state().revision());

    let narrow = AxisLayoutOptions::default().with_y_axis_width(176.0);
    let narrow_width = available.width - 176.0;
    assert!(narrow_width < baseline_width);
    let narrow_target = auto_follow_right(
        300,
        baseline_viewport.bar_width,
        narrow_width,
        baseline_viewport.right_padding_ratio,
    );
    let old_width_target = auto_follow_right(
        300,
        baseline_viewport.bar_width,
        baseline_width,
        baseline_viewport.right_padding_ratio,
    );
    assert!((narrow_target - old_width_target).abs() > 0.25);
    // 在同一个闭包内连续调用 setter 与 set_viewport：测试宿主尚未补画，
    // 既验证 setter 本身不碰 ChartState，也验证 last_plot_width 已同步到新宽度。
    let (changed, before_viewport, before_revision, clamped, auto_follow) =
        view.update(cx, |view, cx| {
            let changed = view.set_axis_layout_options(narrow, cx);
            let before_viewport = view.viewport();
            let before_revision = view.state().revision();
            view.set_viewport(
                Viewport {
                    right: 1.0e9,
                    ..baseline_viewport
                },
                cx,
            );
            (
                changed,
                before_viewport,
                before_revision,
                view.viewport(),
                view.state().auto_follow(),
            )
        });
    assert!(changed);
    assert_eq!(before_viewport, baseline_viewport);
    assert_eq!(before_revision, revision_before);
    close(
        clamped.right,
        narrow_target,
        "set_viewport clamps with the new plot width before a draw",
    );
    assert!(auto_follow);
    draw(cx);
    let after_draw = snapshot(cx, &view, |view| {
        (
            view.solved_layout().expect("narrow solved"),
            view.viewport(),
            view.state().auto_follow(),
        )
    });
    close(
        after_draw.0.panes[0].plot.width,
        narrow_width,
        "narrow drawn width",
    );
    close(
        after_draw.1.right,
        narrow_target,
        "auto-follow right after narrowing",
    );
    assert!(after_draw.2);

    let wide = AxisLayoutOptions::default().with_y_axis_width(40.0);
    assert!(view.update(cx, |view, cx| view.set_axis_layout_options(wide, cx)));
    draw(cx);
    let wide_width = available.width - 40.0;
    let wide_target = auto_follow_right(
        300,
        baseline_viewport.bar_width,
        wide_width,
        baseline_viewport.right_padding_ratio,
    );
    assert!((wide_target - narrow_target).abs() > 0.25);
    let after_widen = snapshot(cx, &view, |view| {
        (
            view.solved_layout().expect("wide solved"),
            view.viewport(),
            view.state().auto_follow(),
            view.series().len(),
        )
    });
    close(
        after_widen.0.panes[0].plot.width,
        wide_width,
        "wide drawn width",
    );
    close(
        after_widen.1.right,
        wide_target,
        "auto-follow right after widening",
    );
    assert!(after_widen.2);
    assert_eq!(after_widen.3, 300);
}
