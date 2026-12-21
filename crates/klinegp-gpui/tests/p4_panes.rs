#![cfg(feature = "gpui-test-support")]
//! P4 无头 GPUI 测试：默认 4 pane、副图十字光标、图例显隐、参数弹窗与分隔条拖动。
//!
//! 所有事件都通过 GPUI TestAppContext 的窗口事件派发和 Element 监听器链路注入，
//! 状态则通过 KLineChartView 的公开 getter 与 FrameStats 观察。

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::indicator::IndicatorId;
use klinegp_core::{
    Bar, ChartLayout, DialogLayout, IndicatorKey, Interaction, LegendAction, LegendHit,
    MIN_TIME_LABEL_SPACING, PaneKind, ParamDialog, Period, Point as CorePoint, Rect, SceneBuilder,
    Series, SolvedLayout, Theme, build_legends, divider_at, layout_param_dialog, time_ticks,
};
use klinegp_gpui::{ChartConfig, FrameStats, KLineChartView};

fn make_series(count: usize) -> Series {
    let start = 1_704_067_200_000_i64;
    let mut bars = Vec::with_capacity(count);
    for i in 0..count {
        let base = 100.0 + (i % 17) as f64 * 0.25;
        let open = base;
        let close = base + if i % 2 == 0 { 0.35 } else { -0.15 };
        let high = open.max(close) + 0.2;
        let low = open.min(close) - 0.2;
        bars.push(Bar {
            ts: start + i as i64 * 60_000,
            open,
            high,
            low,
            close,
            volume: 1_000.0 + i as f64,
        });
    }
    Series::from_closed("P4-GPUI", Period::Min1, bars).expect("valid deterministic test series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn frame_stats(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> FrameStats {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()))
}

fn solved_layout(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> SolvedLayout {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout()
                .expect("a draw must have cached a solved layout")
        })
    })
}

fn screen_point(x: f64, y: f64) -> Point<Pixels> {
    point(px(x as f32), px(y as f32))
}

fn rect_center(rect: Rect) -> Point<Pixels> {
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

fn toggle_hit(hits: &[LegendHit], id: IndicatorId, output: usize) -> Rect {
    hits.iter()
        .find(|hit| {
            hit.action
                == LegendAction::ToggleOutput {
                    indicator: id,
                    output,
                }
        })
        .expect("toggle legend hit")
        .rect
}

fn edit_hit(hits: &[LegendHit], id: IndicatorId) -> Rect {
    hits.iter()
        .find(|hit| hit.action == LegendAction::EditParams { indicator: id })
        .expect("edit-params legend hit")
        .rect
}

#[derive(Clone, Debug)]
struct DialogInfo {
    fields: Vec<String>,
    active: Option<usize>,
    error: Option<String>,
}

fn dialog_info(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<DialogInfo> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.param_dialog().map(|dialog| DialogInfo {
                fields: dialog.fields().to_vec(),
                active: dialog.active_field(),
                error: dialog.error().map(str::to_string),
            })
        })
    })
}

fn dialog_layout(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> DialogLayout {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let solved = view
                .solved_layout()
                .expect("dialog geometry needs a solved layout");
            let dialog: &ParamDialog = view.param_dialog().expect("dialog must be open");
            layout_param_dialog(solved.available, dialog)
        })
    })
}

fn layout_snapshot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> ChartLayout {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.layout().clone()))
}

fn ratio_snapshot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<f64> {
    layout_snapshot(cx, view)
        .panes
        .iter()
        .map(|pane| pane.height_ratio)
        .collect()
}

fn viewport_snapshot(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> klinegp_core::Viewport {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()))
}

fn interaction_snapshot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Interaction {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.interaction()))
}

fn dialog_is_open(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> bool {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.param_dialog().is_some()))
}

fn indicator_revision(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> u64 {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().revision()))
}

fn resizing_divider(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<usize> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.resizing_divider()))
}

#[gpui::test]
fn default_layout_has_four_panes_and_all_default_indicators(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series.clone(), ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);

    let stats = frame_stats(cx, &view);
    assert_eq!(stats.pane_count, 4, "{stats:?}");
    assert_eq!(stats.indicator_count, 5, "{stats:?}");
    assert!(stats.indicator_prims > 0, "{stats:?}");
    assert!(stats.indicator_sync_us.is_finite() && stats.indicator_sync_us >= 0.0);
    assert_eq!(stats.axis_overlaps, 0, "{stats:?}");
    assert_eq!(stats.axis_overflows, 0, "{stats:?}");
    assert_eq!(stats.paint.skipped_total(), 0, "{stats:?}");

    let solved = solved_layout(cx, &view);
    assert_eq!(solved.panes.len(), 4);
    let heights = solved
        .panes
        .iter()
        .map(|pane| pane.outer.height)
        .collect::<Vec<_>>();
    for (index, height) in heights.iter().enumerate() {
        assert!(*height >= 60.0 - 1e-6, "pane {index} height {height}");
        assert!(solved.panes[index].plot.is_valid());
        assert_eq!(solved.panes[index].price_axis.width, 76.0);
        assert_eq!(solved.panes[index].left_axis.width, 0.0);
    }
    let total = heights.iter().sum::<f64>() + solved.x_axis.height;
    assert!(
        (total - stats.height).abs() < 1e-6,
        "total {total} vs {}",
        stats.height
    );

    let layout = layout_snapshot(cx, &view);
    assert_eq!(layout, ChartLayout::analysis_default());
    let ratios = ratio_snapshot(cx, &view);
    assert_eq!(ratios, vec![0.52, 0.16, 0.16, 0.16]);
    assert_eq!(layout.panes[0].kind, PaneKind::Main);
    assert_eq!(layout.panes[1].kind, PaneKind::Volume);
    assert!(matches!(
        layout.panes[2].kind,
        PaneKind::Indicator(IndicatorId(3))
    ));
    assert!(matches!(
        layout.panes[3].kind,
        PaneKind::Indicator(IndicatorId(4))
    ));

    let expected_time_ticks = time_ticks(
        &series,
        &viewport_snapshot(cx, &view),
        solved.panes[0].plot,
        MIN_TIME_LABEL_SPACING,
    )
    .len();
    assert!(expected_time_ticks > 0);
    assert_eq!(
        stats.time_ticks, expected_time_ticks,
        "time ticks must be counted once, not once per pane"
    );
    assert!(
        stats.price_ticks >= solved.panes.len(),
        "each pane should contribute at least one price tick: {stats:?}"
    );
    assert!(stats.price_ticks < 1000, "{stats:?}");

    let lengths_ok = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.indicators().entries().iter().all(|entry| {
                (0..entry.outputs().len())
                    .all(|output| entry.values(output).is_some_and(|v| v.len() == 300))
            })
        })
    });
    assert!(
        lengths_ok,
        "every indicator output is synced to series.len()"
    );
}

#[gpui::test]
fn hover_in_a_sub_pane_sets_crosshair_y_inside_that_pane(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let solved = solved_layout(cx, &view);

    for pane_index in [1usize, 3usize] {
        let pane = &solved.panes[pane_index];
        let pointer = screen_point(
            pane.plot.left() + pane.plot.width * 0.5,
            pane.plot.top() + pane.plot.height * 0.5,
        );
        cx.simulate_mouse_move(pointer, None, Modifiers::none());
        draw(cx);
        let (crosshair, interaction) = cx.update(|_, cx| {
            view.read_with(cx, |view, _| (view.state().crosshair(), view.interaction()))
        });
        let crosshair = crosshair.expect("hovering a pane should set a crosshair");
        assert!(
            crosshair.y >= pane.plot.top() - 1e-9 && crosshair.y <= pane.plot.bottom() + 1e-9,
            "pane {pane_index}: y {} not in {:?}",
            crosshair.y,
            pane.plot
        );
        assert!(
            (crosshair.y - (pane.plot.top() + pane.plot.height * 0.5)).abs() < 0.01,
            "crosshair y {} vs pointer {}",
            crosshair.y,
            pane.plot.top() + pane.plot.height * 0.5
        );
        assert!(crosshair.index < 300);
        assert_eq!(
            interaction,
            Interaction::Crosshair {
                snapped_index: crosshair.index as i64
            }
        );
    }

    let first = &solved.panes[1];
    let on_axis = screen_point(first.plot.right() + 8.0, first.plot.top() + 10.0);
    cx.simulate_mouse_move(on_axis, None, Modifiers::none());
    draw(cx);
    let (crosshair, interaction) = cx.update(|_, cx| {
        view.read_with(cx, |view, _| (view.state().crosshair(), view.interaction()))
    });
    assert!(
        crosshair.is_none(),
        "the price axis is not part of a pane plot"
    );
    assert_eq!(interaction, Interaction::Idle);
}

#[gpui::test]
fn clicking_a_legend_chip_hides_one_output_without_recomputing_runtime(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let before = frame_stats(cx, &view);
    let hits = legend_hits(cx, &view);
    let ma20 = IndicatorId(0);
    let hit = toggle_hit(&hits, ma20, 0);

    let (runtime_before, values_before, revision_before) = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let entry = view.indicators().entry(ma20).expect("MA20 entry");
            (
                entry.runtime() as *const _ as usize,
                entry.values(0).expect("MA20 output").to_vec(),
                view.indicators().revision(),
            )
        })
    });
    assert_eq!(values_before.len(), 300);

    click_point(cx, rect_center(hit));

    let after = frame_stats(cx, &view);
    let (visible, runtime_after, values_after, revision_after) = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let entry = view.indicators().entry(ma20).expect("MA20 entry");
            (
                view.indicators().is_visible(ma20, 0),
                entry.runtime() as *const _ as usize,
                entry.values(0).expect("MA20 output").to_vec(),
                view.indicators().revision(),
            )
        })
    });
    assert!(!visible, "clicking the MA20 chip must hide its only output");
    assert_eq!(
        runtime_after, runtime_before,
        "visibility toggling must not replace the runtime"
    );
    assert!(
        values_after
            .iter()
            .map(|value| value.to_bits())
            .eq(values_before.iter().map(|value| value.to_bits())),
        "outputs must stay untouched"
    );
    assert_eq!(revision_after, revision_before.wrapping_add(1));
    assert!(
        after.indicator_prims < before.indicator_prims,
        "hidden output should remove indicator prims: {} -> {}",
        before.indicator_prims,
        after.indicator_prims
    );
    assert_eq!(after.pane_count, 4);
    assert_eq!(after.indicator_count, 5);
    assert_eq!(after.axis_overlaps, 0, "{after:?}");
    assert_eq!(after.axis_overflows, 0, "{after:?}");
}

#[gpui::test]
fn param_dialog_supports_editing_validation_cancel_and_confirm(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let hits = legend_hits(cx, &view);
    let macd = IndicatorId(3);
    let params_hit = edit_hit(&hits, macd);
    let original_key = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.indicators()
                .builtin_key(macd)
                .cloned()
                .expect("MACD key")
        })
    });
    assert_eq!(original_key, IndicatorKey::macd(12, 26, 9));
    let revision_before = indicator_revision(cx, &view);

    click_point(cx, rect_center(params_hit));
    let opened = dialog_info(cx, &view).expect("clicking 参数 opens the dialog");
    assert_eq!(
        opened.fields,
        vec!["12".to_string(), "26".to_string(), "9".to_string()]
    );
    assert_eq!(opened.active, Some(0));
    assert!(opened.error.is_none());
    assert!(dialog_is_open(cx, &view));

    let layout = dialog_layout(cx, &view);
    assert_eq!(layout.field_rects.len(), 3);
    click_point(cx, rect_center(layout.field_rects[1]));
    assert_eq!(dialog_info(cx, &view).unwrap().active, Some(1));

    cx.simulate_input("7");
    assert_eq!(dialog_info(cx, &view).unwrap().fields[1], "267");
    cx.simulate_keystrokes("backspace");
    assert_eq!(dialog_info(cx, &view).unwrap().fields[1], "26");
    cx.simulate_keystrokes("tab");
    assert_eq!(dialog_info(cx, &view).unwrap().active, Some(2));

    click_point(cx, rect_center(layout.field_rects[0]));
    assert_eq!(dialog_info(cx, &view).unwrap().active, Some(0));
    cx.simulate_input("0");
    assert_eq!(dialog_info(cx, &view).unwrap().fields[0], "120");
    cx.simulate_keystrokes("enter");
    let invalid = dialog_info(cx, &view).expect("invalid confirm keeps the dialog open");
    assert!(invalid.error.is_some(), "invalid confirm must set an error");
    assert_eq!(invalid.fields[0], "120");
    assert_eq!(invalid.active, Some(0));
    draw(cx);
    assert!(dialog_is_open(cx, &view));

    cx.simulate_keystrokes("escape");
    assert!(
        dialog_info(cx, &view).is_none(),
        "Escape cancels the dialog"
    );
    let still_original = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.indicators()
                .builtin_key(macd)
                .cloned()
                .expect("MACD key")
        })
    });
    assert_eq!(still_original, original_key);
    draw(cx);

    let fresh_hits = legend_hits(cx, &view);
    click_point(cx, rect_center(edit_hit(&fresh_hits, macd)));
    let reopened = dialog_info(cx, &view).expect("dialog reopens after cancel");
    assert_eq!(
        reopened.fields,
        vec!["12".to_string(), "26".to_string(), "9".to_string()]
    );
    let layout = dialog_layout(cx, &view);
    click_point(cx, rect_center(layout.field_rects[0]));
    cx.simulate_keystrokes("backspace backspace");
    assert_eq!(dialog_info(cx, &view).unwrap().fields[0], "");
    cx.simulate_input("5");
    assert_eq!(dialog_info(cx, &view).unwrap().fields[0], "5");
    let layout = dialog_layout(cx, &view);
    click_point(cx, rect_center(layout.ok_rect));

    assert!(dialog_info(cx, &view).is_none(), "OK closes a valid dialog");
    let (confirmed_key, runtime_len, closed_len, outputs, all_lengths) = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let entry = view.indicators().entry(macd).expect("MACD entry");
            let runtime = entry.runtime();
            let all_lengths = (0..entry.outputs().len())
                .all(|output| entry.values(output).is_some_and(|v| v.len() == 300));
            (
                entry.builtin_key().cloned().expect("builtin indicator"),
                runtime.len(),
                runtime.closed_len(),
                entry.outputs().len(),
                all_lengths,
            )
        })
    });
    assert_eq!(confirmed_key, IndicatorKey::macd(5, 26, 9));
    assert_eq!(runtime_len, 300);
    assert_eq!(closed_len, 300);
    assert_eq!(outputs, 3);
    assert!(all_lengths, "rebuilt MACD output arrays match series.len()");
    assert_eq!(
        indicator_revision(cx, &view),
        revision_before.wrapping_add(1)
    );
}

#[gpui::test]
fn divider_drag_changes_adjacent_ratios_and_releases(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let stats = frame_stats(cx, &view);
    let solved = solved_layout(cx, &view);
    let before_ratios = ratio_snapshot(cx, &view);
    let before_heights = solved
        .panes
        .iter()
        .map(|pane| pane.outer.height)
        .collect::<Vec<_>>();
    let total_height = before_heights.iter().sum::<f64>();

    let x = solved.panes[0].plot.left() + solved.panes[0].plot.width * 0.5;
    let boundary_y = (solved.panes[0].outer.bottom() + solved.panes[1].outer.top()) / 2.0;
    assert_eq!(divider_at(&solved, CorePoint { x, y: boundary_y }), Some(0));
    let start = screen_point(x, boundary_y);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(resizing_divider(cx, &view), Some(0));
    assert!(cx.update(|window, _| window.captured_hitbox().is_some()));
    assert_eq!(interaction_snapshot(cx, &view), Interaction::Idle);
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.state().crosshair().is_none())));

    let lower = screen_point(x, boundary_y + 36.0);
    cx.simulate_mouse_move(lower, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let mid = solved_layout(cx, &view);
    let mid_heights = mid
        .panes
        .iter()
        .map(|pane| pane.outer.height)
        .collect::<Vec<_>>();
    assert!(mid_heights[0] > before_heights[0] + 20.0, "{mid_heights:?}");
    assert!(mid_heights[1] < before_heights[1] - 20.0, "{mid_heights:?}");
    assert!((mid_heights[2] - before_heights[2]).abs() < 1e-6);
    assert!((mid_heights[3] - before_heights[3]).abs() < 1e-6);
    assert!((mid_heights.iter().sum::<f64>() - total_height).abs() < 1e-6);
    let ratio_sum = ratio_snapshot(cx, &view).iter().sum::<f64>();
    assert!((ratio_sum - 1.0).abs() < 1e-9);

    let upward = screen_point(x, boundary_y + 14.0);
    cx.simulate_mouse_move(upward, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let up = solved_layout(cx, &view);
    let up_heights = up
        .panes
        .iter()
        .map(|pane| pane.outer.height)
        .collect::<Vec<_>>();
    assert!(up_heights[0] < mid_heights[0], "dragging up shrinks pane 0");
    assert!(
        up_heights[0] > before_heights[0],
        "still below the start point"
    );
    assert!(up_heights[1] > mid_heights[1] && up_heights[1] < before_heights[1]);

    let clamped_y = stats.height - 30.0;
    let bottom = screen_point(x, clamped_y);
    cx.simulate_mouse_move(bottom, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let clamped = solved_layout(cx, &view);
    let clamped_heights = clamped
        .panes
        .iter()
        .map(|pane| pane.outer.height)
        .collect::<Vec<_>>();
    for (index, height) in clamped_heights.iter().enumerate() {
        assert!(
            *height >= 60.0 - 1e-6,
            "pane {index} height {height} below minimum"
        );
    }
    assert!(
        (clamped_heights[1] - 60.0).abs() < 1e-6,
        "the lower neighbor should stop at the minimum: {clamped_heights:?}"
    );
    assert!((clamped_heights.iter().sum::<f64>() - total_height).abs() < 1e-6);

    cx.simulate_mouse_up(bottom, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(resizing_divider(cx, &view), None);
    assert_eq!(interaction_snapshot(cx, &view), Interaction::Idle);
    assert!(!cx.update(|window, _| window.captured_hitbox().is_some()));
    let final_solved = solved_layout(cx, &view);
    let final_heights = final_solved
        .panes
        .iter()
        .map(|pane| pane.outer.height)
        .collect::<Vec<_>>();
    for (index, height) in final_heights.iter().enumerate() {
        assert!(*height >= 60.0 - 1e-6, "final pane {index} height {height}");
    }
    assert!((final_heights.iter().sum::<f64>() - total_height).abs() < 1e-6);
    let final_ratios = ratio_snapshot(cx, &view);
    assert!((final_ratios.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    assert!(final_ratios[0] > before_ratios[0]);
    assert!(final_ratios[1] < before_ratios[1]);
    assert!((final_ratios[2] - before_ratios[2]).abs() < 1e-9);
    assert!((final_ratios[3] - before_ratios[3]).abs() < 1e-9);
    assert!((final_heights[1] - 60.0).abs() < 1e-6);
}
