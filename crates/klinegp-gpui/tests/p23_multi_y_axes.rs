#![cfg(feature = "gpui-test-support")]
//! P23 同 pane 独立多 Y 轴 GPUI 验收：几何、每轴范围、绑定与运行时 API。

use std::sync::Arc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    Bar, ChartLayout, DEFAULT_PRICE_AXIS_WIDTH, DisplayOptions, IndicatorBinding, IndicatorId,
    IndicatorKey, Layer, MIN_PRICE_LABEL_SPACING, PaneId, Period, PriceScaleMode, Prim, Scene,
    Series, Theme, YAxis, YAxisId, YAxisSide, price_ticks_with_options,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const PANE: PaneId = PaneId(0);
const SECONDARY: YAxisId = YAxisId(1);

fn make_series(count: usize) -> Series {
    let start = 1_704_067_200_000_i64;
    let mut bars = Vec::with_capacity(count);
    for index in 0..count {
        let close = 100.0 + (index % 17) as f64 * 0.45;
        bars.push(Bar {
            ts: start + index as i64 * 60_000,
            open: close - 0.2,
            high: close + 0.6,
            low: close - 0.6,
            close,
            // 与价格域明显分离，便于断言每轴独立自动范围。
            volume: 900.0 + (index % 11) as f64 * 70.0,
        });
    }
    Series::from_closed("P23-GPUI", Period::Min1, bars).expect("valid deterministic series")
}

fn secondary_axis() -> YAxis {
    YAxis::new(SECONDARY, YAxisSide::Right, PriceScaleMode::Linear)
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

fn assert_scene_invalidated(before: Option<Arc<Scene>>, after: Option<Arc<Scene>>) {
    if let (Some(before), Some(after)) = (before, after) {
        assert!(
            !Arc::ptr_eq(&before, &after),
            "a changed axis mutation must not leave the previous scene cached"
        );
    }
}

fn with_two_axes_and_bindings() -> ChartConfig {
    let mut layout = ChartLayout::single_main();
    assert!(layout.add_y_axis(PANE, secondary_axis()));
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
fn two_right_axes_render_independent_scales_and_scene_labels(cx: &mut TestAppContext) {
    let config = with_two_axes_and_bindings();
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(90), config, Theme::dark(), cx)
    });
    draw(cx);

    let (solved, axis_layout, scales) = snapshot(cx, &view, |view| {
        (
            view.solved_layout().expect("solved after draw"),
            view.y_axis_layouts(PANE).expect("axis layouts"),
            view.axis_scales(PANE).expect("axis scales").clone(),
        )
    });
    let plot = solved.panes[0].plot;
    let available = solved.available;
    // 两个外置右轴各占默认轴宽，绘图区同步缩小。
    assert_eq!(plot.width, available.width - 2.0 * DEFAULT_PRICE_AXIS_WIDTH);
    assert_eq!(
        solved.panes[0].price_axis.width,
        2.0 * DEFAULT_PRICE_AXIS_WIDTH
    );
    assert_eq!(axis_layout.axes.len(), 2);
    let primary_geometry = axis_layout.primary_axis().expect("primary geometry");
    let secondary_geometry = axis_layout.axis(SECONDARY).expect("secondary geometry");
    assert_eq!(primary_geometry.axis_id, YAxisId::PRIMARY);
    assert_eq!(primary_geometry.rect.x, plot.right());
    assert_eq!(primary_geometry.rect.width, DEFAULT_PRICE_AXIS_WIDTH);
    assert_eq!(secondary_geometry.axis_id, SECONDARY);
    assert_eq!(
        secondary_geometry.rect.x,
        plot.right() + DEFAULT_PRICE_AXIS_WIDTH
    );
    assert_eq!(secondary_geometry.rect.width, DEFAULT_PRICE_AXIS_WIDTH);
    assert_eq!(primary_geometry.rect.height, plot.height);

    assert_eq!(scales.axes.len(), 2);
    let primary = scales.primary().expect("primary scale");
    let secondary = scales.axis(SECONDARY).expect("secondary scale");
    assert!(primary.is_primary && !secondary.is_primary);
    assert!(
        primary.scale.max < 300.0,
        "price/MA range only: {primary:?}"
    );
    assert!(secondary.scale.min > 500.0, "VOL only: {secondary:?}");
    assert!(secondary.scale.max > secondary.scale.min);
    assert_eq!(primary.warning, None);
    assert_eq!(secondary.warning, None);
    assert_eq!(primary.scale.mode, PriceScaleMode::Linear);
    assert_eq!(secondary.scale.mode, PriceScaleMode::Linear);

    let (scene, skipped) = snapshot(cx, &view, |view| {
        (
            view.scene_for_tests().expect("scene after draw"),
            view.frame_stats().paint.skipped_total(),
        )
    });
    assert_eq!(skipped, 0, "multi-axis scenario paints without skips");
    let axis_layer_texts = scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Axis)
        .filter_map(|item| match &item.prim {
            Prim::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect::<Vec<_>>();
    let display = DisplayOptions::default();
    let primary_ticks =
        price_ticks_with_options(&primary.scale, plot, MIN_PRICE_LABEL_SPACING, &display);
    let secondary_ticks =
        price_ticks_with_options(&secondary.scale, plot, MIN_PRICE_LABEL_SPACING, &display);
    assert!(!primary_ticks.is_empty() && !secondary_ticks.is_empty());
    for tick in primary_ticks.iter().chain(secondary_ticks.iter()) {
        assert!(
            axis_layer_texts.iter().any(|label| label == &tick.label),
            "axis layer must contain tick {:?}: {axis_layer_texts:?}",
            tick.label
        );
    }
    assert!(
        secondary_ticks.iter().any(|tick| primary_ticks
            .iter()
            .all(|primary| primary.label != tick.label)),
        "secondary labels must include a value outside the primary label set"
    );
    let vertical_x = scene
        .prims
        .iter()
        .filter_map(|item| match &item.prim {
            Prim::Line { from, to, .. }
                if item.layer == Layer::Axis
                    && from.x == to.x
                    && (from.y - plot.top()).abs() < 1e-9
                    && (to.y - plot.bottom()).abs() < 1e-9 =>
            {
                Some(from.x)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(vertical_x.contains(&primary_geometry.rect.x));
    assert!(vertical_x.contains(&secondary_geometry.rect.x));
    assert_eq!(
        vertical_x.len(),
        2,
        "one vertical axis line per solved axis"
    );

    let (entry_primary, entry_secondary) = snapshot(cx, &view, |view| {
        let indicators = view.indicators();
        (
            indicators
                .entry(IndicatorId(0))
                .map(|entry| entry.y_axis_id()),
            indicators
                .entry(IndicatorId(1))
                .map(|entry| entry.y_axis_id()),
        )
    });
    assert_eq!(entry_primary, Some(None));
    assert_eq!(entry_secondary, Some(Some(SECONDARY)));
}

#[gpui::test]
fn runtime_axis_crud_and_indicator_binding_recompute_independent_scales(cx: &mut TestAppContext) {
    let config = ChartConfig::single_pane();
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(90), config, Theme::dark(), cx)
    });
    draw(cx);

    // 重复主轴 id：false 且保留原有场景缓存。
    let cached = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("initial cached scene")
    });
    let duplicate = view.update(cx, |view, cx| {
        view.add_y_axis(PANE, YAxis::right_linear(), cx)
    });
    assert!(!duplicate);
    let still_cached = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("cache preserved on no-op")
    });
    assert!(Arc::ptr_eq(&cached, &still_cached));
    assert!(snapshot(cx, &view, |view| view.scene_for_tests().is_some()));

    // 添加第二个外置右轴：场景失效或重建，重绘后 plot 缩窄且出现第二组独立范围。
    let before = snapshot(cx, &view, |view| view.scene_for_tests());
    let added = view.update(cx, |view, cx| view.add_y_axis(PANE, secondary_axis(), cx));
    assert!(added);
    let after = snapshot(cx, &view, |view| view.scene_for_tests());
    assert_scene_invalidated(before, after);
    draw(cx);
    let (plot, available, axis_layout, scales) = snapshot(cx, &view, |view| {
        let solved = view.solved_layout().expect("solved");
        (
            solved.panes[0].plot,
            solved.available,
            view.y_axis_layouts(PANE).expect("axis layouts"),
            view.axis_scales(PANE).expect("axis scales").clone(),
        )
    });
    assert_eq!(plot.width, available.width - 2.0 * DEFAULT_PRICE_AXIS_WIDTH);
    assert_eq!(axis_layout.axes.len(), 2);
    assert_eq!(scales.axes.len(), 2);
    assert_eq!(scales.axes[1].axis_id, SECONDARY);
    assert_eq!(scales.axes[1].scale.min, 0.0);
    assert_eq!(scales.axes[1].scale.max, 1.0);
    assert!(scales.primary().expect("primary").scale.max < 300.0);

    // 相同 update 返回 false 且不清缓存。
    let cached = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("cached scene after add")
    });
    let same = view.update(cx, |view, cx| {
        view.update_y_axis(PANE, secondary_axis(), cx)
    });
    assert!(!same);
    let still_cached = snapshot(cx, &view, |view| {
        view.scene_for_tests()
            .expect("cache preserved on same update")
    });
    assert!(Arc::ptr_eq(&cached, &still_cached));

    // 改为内置左轴：外置带宽只剩主轴，第二轴矩形落在 plot 内。
    let inside_axis = secondary_axis().with_inside(true);
    let before = snapshot(cx, &view, |view| view.scene_for_tests());
    let moved = view.update(cx, |view, cx| view.update_y_axis(PANE, inside_axis, cx));
    assert!(moved);
    let after = snapshot(cx, &view, |view| view.scene_for_tests());
    assert_scene_invalidated(before, after);
    draw(cx);
    let (solved, axis_layout) = snapshot(cx, &view, |view| {
        (
            view.solved_layout().expect("solved after update"),
            view.y_axis_layouts(PANE)
                .expect("axis layouts after update"),
        )
    });
    let plot = solved.panes[0].plot;
    assert_eq!(
        plot.width,
        solved.available.width - DEFAULT_PRICE_AXIS_WIDTH
    );
    let inside_geometry = axis_layout
        .axis(SECONDARY)
        .expect("inside secondary geometry");
    assert!(inside_geometry.inside);
    assert!(inside_geometry.rect.left() >= plot.left());
    assert!(inside_geometry.rect.right() <= plot.right());
    assert_eq!(inside_geometry.rect.width, DEFAULT_PRICE_AXIS_WIDTH);

    // 在新轴上创建 VOL：返回真实新 id、绑定 Some(SECONDARY) 并立即同步。
    let before = snapshot(cx, &view, |view| view.scene_for_tests());
    let id = view
        .update(cx, |view, cx| {
            view.create_indicator_on_axis(PANE, IndicatorKey::vol(), Some(SECONDARY), cx)
        })
        .expect("VOL created on secondary");
    assert_eq!(id, IndicatorId(0));
    let after = snapshot(cx, &view, |view| view.scene_for_tests());
    assert_scene_invalidated(before, after);
    assert_eq!(
        snapshot(cx, &view, |view| view
            .indicators()
            .entry(id)
            .and_then(|entry| entry.y_axis_id())),
        Some(SECONDARY)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.layout().panes[0].indicators.clone()),
        vec![id]
    );
    draw(cx);
    let scales = snapshot(cx, &view, |view| {
        view.axis_scales(PANE)
            .expect("scales after indicator")
            .clone()
    });
    assert_eq!(scales.axes.len(), 2);
    assert!(scales.primary().expect("primary").scale.max < 300.0);
    assert!(scales.axis(SECONDARY).expect("secondary").scale.min > 500.0);

    // 未知轴 id 归一为主轴 None；VOL 移回主轴后主图范围包含成交量。
    let before = snapshot(cx, &view, |view| view.scene_for_tests());
    let moved = view.update(cx, |view, cx| {
        view.set_indicator_axis(id, Some(YAxisId(99)), cx)
    });
    assert!(moved);
    let after = snapshot(cx, &view, |view| view.scene_for_tests());
    assert_scene_invalidated(before, after);
    assert_eq!(
        snapshot(cx, &view, |view| view
            .indicators()
            .entry(id)
            .and_then(|entry| entry.y_axis_id())),
        None
    );
    draw(cx);
    let scales = snapshot(cx, &view, |view| {
        view.axis_scales(PANE)
            .expect("scales after fallback")
            .clone()
    });
    assert!(scales.primary().expect("primary").scale.max > 900.0);
    assert_eq!(scales.axis(SECONDARY).expect("secondary").scale.min, 0.0);
    assert_eq!(scales.axis(SECONDARY).expect("secondary").scale.max, 1.0);

    // 相同 None 与未知指标均 false，不改变缓存；未知轴 Some(99) 归一同值也 false。
    let cached = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("cached scene after fallback")
    });
    assert!(!view.update(cx, |view, cx| view.set_indicator_axis(id, None, cx)));
    assert!(!view.update(cx, |view, cx| view.set_indicator_axis(
        id,
        Some(YAxisId(99)),
        cx
    )));
    assert!(!view.update(cx, |view, cx| view.set_indicator_axis(
        IndicatorId(99),
        None,
        cx
    )));
    let still_cached = snapshot(cx, &view, |view| {
        view.scene_for_tests()
            .expect("cache preserved on binding no-ops")
    });
    assert!(Arc::ptr_eq(&cached, &still_cached));

    // 再显式绑定回副轴，范围恢复独立。
    assert!(view.update(cx, |view, cx| {
        view.set_indicator_axis(id, Some(SECONDARY), cx)
    }));
    draw(cx);
    let scales = snapshot(cx, &view, |view| {
        view.axis_scales(PANE).expect("scales rebound").clone()
    });
    assert!(scales.axis(SECONDARY).expect("secondary").scale.min > 500.0);

    // 删除副轴：绑定重置 None，回到主轴并让主图自动范围包含成交量。
    let removed = view.update(cx, |view, cx| view.remove_y_axis(PANE, SECONDARY, cx));
    assert!(removed);
    assert!(!view.update(cx, |view, cx| { view.remove_y_axis(PANE, SECONDARY, cx) }));
    assert_eq!(
        snapshot(cx, &view, |view| view
            .indicators()
            .entry(id)
            .and_then(|entry| entry.y_axis_id())),
        None
    );
    draw(cx);
    let (solved, axis_layout, scales) = snapshot(cx, &view, |view| {
        (
            view.solved_layout().expect("solved after removal"),
            view.y_axis_layouts(PANE)
                .expect("axis layouts after removal"),
            view.axis_scales(PANE)
                .expect("scales after removal")
                .clone(),
        )
    });
    assert_eq!(axis_layout.axes.len(), 1);
    assert_eq!(axis_layout.axes[0].axis_id, YAxisId::PRIMARY);
    assert_eq!(scales.axes.len(), 1);
    assert_eq!(
        solved.panes[0].plot.width,
        solved.available.width - DEFAULT_PRICE_AXIS_WIDTH
    );
    assert!(scales.primary().expect("primary").scale.max > 900.0);

    // 新轴 id 未知时 create 归一 None（主轴），并正常分配下一个 id。
    let next = view
        .update(cx, |view, cx| {
            view.create_indicator_on_axis(PANE, IndicatorKey::ma(5), Some(YAxisId(99)), cx)
        })
        .expect("MA created with normalized unknown axis");
    assert_eq!(next, IndicatorId(1));
    assert_eq!(
        snapshot(cx, &view, |view| view
            .indicators()
            .entry(next)
            .and_then(|entry| entry.y_axis_id())),
        None
    );
    draw(cx);
    let skipped = snapshot(cx, &view, |view| view.frame_stats().paint.skipped_total());
    assert_eq!(skipped, 0);
}

#[gpui::test]
fn removing_primary_axis_promotes_next_and_none_bindings_follow_it(cx: &mut TestAppContext) {
    let config = with_two_axes_and_bindings();
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(90), config, Theme::dark(), cx)
    });
    draw(cx);
    let initial = snapshot(cx, &view, |view| {
        view.axis_scales(PANE).expect("initial scales").clone()
    });
    assert!(initial.primary().expect("primary").scale.max < 300.0);
    assert!(initial.axis(SECONDARY).expect("secondary").scale.min > 500.0);

    let removed = view.update(cx, |view, cx| {
        view.remove_y_axis(PANE, YAxisId::PRIMARY, cx)
    });
    assert!(removed);
    let (axes, bindings) = snapshot(cx, &view, |view| {
        let indicators = view.indicators();
        (
            view.y_axes(PANE).expect("pane axes").to_vec(),
            vec![
                indicators
                    .entry(IndicatorId(0))
                    .and_then(|entry| entry.y_axis_id()),
                indicators
                    .entry(IndicatorId(1))
                    .and_then(|entry| entry.y_axis_id()),
            ],
        )
    });
    assert_eq!(axes.len(), 1);
    assert_eq!(
        axes[0].id, SECONDARY,
        "next configured axis becomes primary"
    );
    assert_eq!(bindings, vec![None, Some(SECONDARY)]);
    draw(cx);
    let (axis_layout, scales) = snapshot(cx, &view, |view| {
        (
            view.y_axis_layouts(PANE).expect("promoted axis layouts"),
            view.axis_scales(PANE).expect("promoted scales").clone(),
        )
    });
    assert_eq!(axis_layout.axes.len(), 1);
    assert_eq!(axis_layout.axes[0].axis_id, SECONDARY);
    assert_eq!(scales.axes.len(), 1);
    let promoted = scales.primary().expect("promoted primary");
    assert_eq!(promoted.axis_id, SECONDARY);
    assert_eq!(promoted.pane_id, PANE);
    assert!(promoted.is_primary);
    assert!(
        promoted.scale.max > 900.0,
        "None-bound MA now follows promoted axis, and its explicit VOL stays there: {promoted:?}"
    );
    let skipped = snapshot(cx, &view, |view| view.frame_stats().paint.skipped_total());
    assert_eq!(skipped, 0);
}
