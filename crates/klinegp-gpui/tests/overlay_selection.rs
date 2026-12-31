#![cfg(feature = "gpui-test-support")]
//! Task 5：多选模型、修饰键点击、批量操作事务与选择事件。

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::{
    Bar, Color, DataPoint, InputEvent, Interaction, Key, Modifiers as CoreModifiers, Overlay,
    OverlayColor, OverlayId, OverlayKind, OverlayLineStyle, OverlayStyle, OverlayStylePatch,
    PaneId, Period, Prim, Rect, Series, SymbolId, Theme,
};
use klinegp_gpui::{ChartConfig, ChartEvent, ChartEventListener, KLineChartView};

const SYMBOL: &str = "TASK5-OVERLAY-SELECTION";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let base = 100.0 + (i % 17) as f64 * 0.25;
            let open = base;
            let close = base + if i.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + i as i64 * STEP,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1_000.0 + i as f64,
            }
        })
        .collect();
    Series::from_closed(SymbolId(SYMBOL.to_owned()), Period::Min1, bars)
        .expect("valid deterministic test series")
}

fn open_view(cx: &mut TestAppContext) -> (Entity<KLineChartView>, &mut VisualTestContext) {
    cx.add_window_view(|_window, cx| {
        let config = ChartConfig {
            overlay_toolbar: true,
            ..ChartConfig::single_pane()
        };
        KLineChartView::new(make_series(160), config, Theme::dark(), cx)
    })
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn point_at(bar_index: f64, price: f64) -> DataPoint {
    DataPoint {
        time_ms: BASE_TS as f64 + bar_index * STEP as f64,
        price,
    }
}

fn create_horizontal(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    price: f64,
) -> OverlayId {
    view.update(cx, |view, cx| {
        view.create_overlay(OverlayKind::HorizontalLine, [point_at(20.0, price)], cx)
    })
    .expect("create horizontal line")
}

fn create_trend(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    shift: f64,
) -> OverlayId {
    view.update(cx, |view, cx| {
        view.create_overlay(
            OverlayKind::TrendLine,
            [point_at(10.0 + shift, 100.5), point_at(30.0 + shift, 102.0)],
            cx,
        )
    })
    .expect("create trend line")
}

fn create_rect(cx: &mut VisualTestContext, view: &Entity<KLineChartView>, shift: f64) -> OverlayId {
    view.update(cx, |view, cx| {
        view.create_overlay(
            OverlayKind::Rect,
            [point_at(10.0 + shift, 100.0), point_at(30.0 + shift, 102.0)],
            cx,
        )
    })
    .expect("create rect")
}

fn create_vertical(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    bar_index: f64,
    price: f64,
) -> OverlayId {
    view.update(cx, |view, cx| {
        view.create_overlay(OverlayKind::VerticalLine, [point_at(bar_index, price)], cx)
    })
    .expect("create vertical line")
}

fn solved_plot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Rect {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout().expect("solved layout").panes[0].plot
        })
    })
}

fn chart_origin(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> (f64, f64) {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| match view.overlay_toolbar_layout() {
            Some(layout) => (layout.rect.left(), layout.rect.bottom()),
            None => (0.0, 0.0),
        })
    })
}

fn window_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    x: f64,
    y: f64,
) -> Point<Pixels> {
    let (origin_x, origin_y) = chart_origin(cx, view);
    point(px((x + origin_x) as f32), px((y + origin_y) as f32))
}

fn overlay_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    ts: f64,
    price: f64,
) -> Point<Pixels> {
    let scene = cx
        .update(|_, cx| {
            view.read_with(cx, |view, _| {
                view.convert_timestamp_to_pixel(PaneId(0), ts, price)
            })
        })
        .expect("overlay anchor projects to a pixel");
    window_point(cx, view, scene.x, scene.y)
}

fn click_with(cx: &mut VisualTestContext, at: Point<Pixels>, modifiers: Modifiers) {
    cx.simulate_mouse_move(at, None, modifiers);
    draw(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, modifiers);
    draw(cx);
    cx.simulate_mouse_up(at, MouseButton::Left, modifiers);
    draw(cx);
}

fn primary_modifiers() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers {
            platform: true,
            ..Modifiers::default()
        }
    } else {
        Modifiers {
            control: true,
            ..Modifiers::default()
        }
    }
}

fn shift_modifiers() -> Modifiers {
    Modifiers {
        shift: true,
        ..Modifiers::default()
    }
}

fn interaction_state(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Interaction {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.interaction()))
}

fn marquee_fill_count(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> usize {
    let expected = Color {
        a: 0x33,
        ..Theme::dark().crosshair
    };
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.scene_for_tests()
                .map(|scene| {
                    scene
                        .prims
                        .iter()
                        .filter(|scene_prim| {
                            matches!(
                                &scene_prim.prim,
                                Prim::Quad { color, .. } if *color == expected
                            )
                        })
                        .count()
                })
                .unwrap_or(0)
        })
    })
}

fn overlay_by_id(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    id: OverlayId,
) -> Overlay {
    overlays(cx, view)
        .into_iter()
        .find(|overlay| overlay.id == id)
        .expect("overlay exists")
}

fn visible_index_range(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> (f64, f64) {
    let range = cx
        .update(|_, cx| view.read_with(cx, |view, _| view.visible_range(PaneId(0))))
        .expect("visible range");
    let start = range.start as f64;
    let span = range.end.saturating_sub(range.start).max(2) as f64;
    (start, span)
}

fn setup_group_scene(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> (OverlayId, OverlayId, OverlayId, Point<Pixels>) {
    let (start, span) = visible_index_range(cx, view);
    let a = view
        .update(cx, |view, cx| {
            view.create_overlay(
                OverlayKind::TrendLine,
                [
                    point_at(start + span * 0.15, 100.5),
                    point_at(start + span * 0.30, 102.0),
                ],
                cx,
            )
        })
        .expect("create trend a");
    let b = view
        .update(cx, |view, cx| {
            view.create_overlay(
                OverlayKind::Rect,
                [
                    point_at(start + span * 0.60, 100.0),
                    point_at(start + span * 0.75, 102.0),
                ],
                cx,
            )
        })
        .expect("create rect b");
    let c = create_horizontal(cx, view, 103.0);
    draw(cx);
    let a_overlay = overlay_by_id(cx, view, a);
    let first = a_overlay.anchors[0];
    let second = a_overlay.anchors[1];
    let start_point = overlay_point(
        cx,
        view,
        (first.time_ms + second.time_ms) / 2.0,
        (first.price + second.price) / 2.0,
    );
    (a, b, c, start_point)
}

fn selected_overlays(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<OverlayId> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlays().to_vec()))
}

fn selected_primary(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Option<OverlayId> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay()))
}

fn overlays(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<Overlay> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.overlays().to_vec()))
}

fn history_depth(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> (usize, usize) {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.history_depth()))
}

fn install_listener(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Arc<Mutex<Vec<ChartEvent>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let listener = ChartEventListener::new().with_handler(move |event| {
        sink.lock().expect("event capture lock").push(event.clone());
    });
    assert!(cx.update(|_, cx| view.update(cx, |view, _| view.set_event_listener(listener))));
    events
}

fn take_events(events: &Arc<Mutex<Vec<ChartEvent>>>) -> Vec<ChartEvent> {
    std::mem::take(&mut *events.lock().expect("event capture lock"))
}

fn begin_shift_drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    cx.simulate_mouse_move(from, None, shift_modifiers());
    draw(cx);
    cx.simulate_mouse_down(from, MouseButton::Left, shift_modifiers());
    draw(cx);
    cx.simulate_mouse_move(to, Some(MouseButton::Left), shift_modifiers());
    draw(cx);
}

fn setup_marquee_scene(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> (
    OverlayId,
    OverlayId,
    OverlayId,
    Point<Pixels>,
    Point<Pixels>,
) {
    let plot = solved_plot(cx, view);
    let viewport = cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()));
    let visible_span = plot.width / viewport.bar_width;
    let vertical_bar = (viewport.right - visible_span * 0.5).max(0.0);
    let a = create_horizontal(cx, view, 102.0);
    let b = create_vertical(cx, view, vertical_bar, 102.0);
    let c = create_horizontal(cx, view, 103.5);
    draw(cx);
    let vertical_x = cx
        .update(|_, cx| {
            view.read_with(cx, |view, _| {
                view.convert_to_pixel(PaneId(0), vertical_bar, 102.0)
            })
        })
        .expect("vertical line projects");
    let start = window_point(
        cx,
        view,
        vertical_x.x + plot.width * 0.15,
        plot.bottom() - 10.0,
    );
    let end = window_point(
        cx,
        view,
        vertical_x.x - plot.width * 0.15,
        plot.top() + plot.height * 0.40,
    );
    (a, b, c, start, end)
}

#[gpui::test]
fn delete_key_removes_all_unlocked_selection_as_one_history_entry(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let a = create_trend(cx, &view, 0.0);
    let b = create_trend(cx, &view, 30.0);
    let c = create_rect(cx, &view, 60.0);
    draw(cx);
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(b, true, cx)));
    assert!(view.update(cx, |view, cx| view.select_overlays(&[a, b, c], Some(c), cx)));
    assert!(view.update(cx, |view, cx| view.clear_edit_history(cx)));
    assert!(view.update(cx, |view, cx| {
        view.handle_input_event(
            InputEvent::Key {
                key: Key::Delete,
                modifiers: CoreModifiers::default(),
            },
            cx,
        )
    }));
    assert_eq!(
        overlays(cx, &view)
            .iter()
            .map(|overlay| overlay.id)
            .collect::<Vec<_>>(),
        vec![b]
    );
    assert_eq!(selected_overlays(cx, &view), vec![b]);
    assert_eq!(selected_primary(cx, &view), Some(b));
    assert_eq!(history_depth(cx, &view), (1, 0));
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert_eq!(overlays(cx, &view).len(), 3);
    assert_eq!(selected_overlays(cx, &view), vec![a, b, c]);
    assert_eq!(selected_primary(cx, &view), Some(c));
}

#[gpui::test]
fn modifier_click_toggles_and_plain_click_replaces(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let a = create_horizontal(cx, &view, 101.0);
    let b = create_horizontal(cx, &view, 102.0);
    draw(cx);
    let at_a = overlay_point(cx, &view, BASE_TS as f64 + 20.0 * STEP as f64, 101.0);
    let at_b = overlay_point(cx, &view, BASE_TS as f64 + 20.0 * STEP as f64, 102.0);

    click_with(cx, at_a, Modifiers::none());
    assert_eq!(selected_overlays(cx, &view), vec![a]);
    assert_eq!(selected_primary(cx, &view), Some(a));

    // 平台主修饰键点击：加入并成为 primary，不清空原选择。
    click_with(cx, at_b, primary_modifiers());
    assert_eq!(selected_overlays(cx, &view), vec![a, b]);
    assert_eq!(selected_primary(cx, &view), Some(b));

    // 再次修饰键点击已选对象：移除；移除 primary 后回退到最后一个选中项。
    click_with(cx, at_b, primary_modifiers());
    assert_eq!(selected_overlays(cx, &view), vec![a]);
    assert_eq!(selected_primary(cx, &view), Some(a));
    click_with(cx, at_b, primary_modifiers());
    assert_eq!(selected_overlays(cx, &view), vec![a, b]);
    assert_eq!(selected_primary(cx, &view), Some(b));

    // 普通点击主对象即使它已在多选中，也必须落回单选。
    click_with(cx, at_b, Modifiers::none());
    assert_eq!(selected_overlays(cx, &view), vec![b]);
    assert_eq!(selected_primary(cx, &view), Some(b));
    click_with(cx, at_a, primary_modifiers());
    assert_eq!(selected_overlays(cx, &view), vec![a, b]);
    assert_eq!(selected_primary(cx, &view), Some(a));

    // 无修饰键普通点击回到单选。
    click_with(cx, at_a, Modifiers::none());
    assert_eq!(selected_overlays(cx, &view), vec![a]);
    assert_eq!(selected_primary(cx, &view), Some(a));

    // Shift 不触发多选切换：仍按普通点击替换为单选。
    click_with(cx, at_b, shift_modifiers());
    assert_eq!(selected_overlays(cx, &view), vec![b]);
    assert_eq!(selected_primary(cx, &view), Some(b));

    // 点击空白清空选择。
    let plot = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout().expect("solved layout").panes[0].plot
        })
    });
    let blank = window_point(cx, &view, plot.left() + 12.0, plot.bottom() - 12.0);
    click_with(cx, blank, Modifiers::none());
    assert!(selected_overlays(cx, &view).is_empty());
    assert_eq!(selected_primary(cx, &view), None);
}

#[gpui::test]
fn bulk_lock_visibility_style_and_delete_are_transactional(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let a = create_trend(cx, &view, 0.0);
    let b = create_trend(cx, &view, 30.0);
    let c = create_rect(cx, &view, 60.0);
    draw(cx);
    let style_a = OverlayStyle {
        color: OverlayColor::Palette(1),
        line_width: 1.5,
        line_style: OverlayLineStyle::Solid,
        fill: true,
        show_labels: true,
    };
    let style_b = OverlayStyle {
        color: OverlayColor::Palette(2),
        line_width: 2.0,
        line_style: OverlayLineStyle::Dotted,
        fill: false,
        show_labels: false,
    };
    let style_c = OverlayStyle {
        color: OverlayColor::Palette(3),
        line_width: 2.5,
        line_style: OverlayLineStyle::Solid,
        fill: true,
        show_labels: true,
    };
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_style(a, style_a, cx)
            && view.set_overlay_style(b, style_b, cx)
            && view.set_overlay_style(c, style_c, cx)
            && view.set_overlay_locked(b, true, cx)
            && view.clear_edit_history(cx)
    }));
    let base = history_depth(cx, &view);
    assert_eq!(base, (0, 0));
    assert!(view.update(cx, |view, cx| {
        view.select_overlays(&[c, a, b], Some(b), cx)
    }));
    assert_eq!(selected_overlays(cx, &view), vec![a, b, c]);
    assert_eq!(selected_primary(cx, &view), Some(b));
    assert_eq!(
        history_depth(cx, &view),
        base,
        "selection is not an edit history entry"
    );

    let patch = OverlayStylePatch {
        color: Some(OverlayColor::Palette(4)),
        line_width: None,
        line_style: Some(OverlayLineStyle::Dashed),
        fill: None,
        show_labels: None,
    };
    assert!(view.update(cx, |view, cx| {
        view.apply_overlay_style_patch_to_selected(patch.clone(), cx)
    }));
    assert_eq!(history_depth(cx, &view), (base.0 + 1, base.1));
    let after_patch = overlays(cx, &view);
    assert_eq!(after_patch[0].style.color, OverlayColor::Palette(4));
    assert_eq!(after_patch[0].style.line_width, style_a.line_width);
    assert_eq!(after_patch[0].style.line_style, OverlayLineStyle::Dashed);
    assert_eq!(after_patch[0].style.fill, style_a.fill);
    assert_eq!(
        after_patch[1].style, style_b,
        "locked object skips style patch"
    );
    assert_eq!(after_patch[2].style.color, OverlayColor::Palette(4));
    assert_eq!(after_patch[2].style.line_width, style_c.line_width);
    assert_eq!(after_patch[2].style.line_style, OverlayLineStyle::Dashed);
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert_eq!(history_depth(cx, &view), (base.0, base.1 + 1));
    assert_eq!(overlays(cx, &view)[0].style, style_a);
    assert_eq!(overlays(cx, &view)[2].style, style_c);
    assert_eq!(selected_overlays(cx, &view), vec![a, b, c]);
    assert_eq!(selected_primary(cx, &view), Some(b));

    // 解锁所有选中对象（已解锁对象无变化），可一步撤销。
    assert!(view.update(cx, |view, cx| view.set_selected_overlays_locked(false, cx)));
    assert_eq!(history_depth(cx, &view), (1, 0));
    assert!(overlays(cx, &view).iter().all(|overlay| !overlay.locked));
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert!(overlays(cx, &view)[1].locked);
    assert_eq!(history_depth(cx, &view), (base.0, base.1 + 1));

    // 隐藏作用于全部选中对象（含锁定），隐藏后选择清空；一次撤销恢复。
    assert!(view.update(cx, |view, cx| view.set_selected_overlays_visible(false, cx)));
    assert_eq!(history_depth(cx, &view), (1, 0));
    assert!(overlays(cx, &view).iter().all(|overlay| !overlay.visible));
    assert!(selected_overlays(cx, &view).is_empty());
    assert_eq!(selected_primary(cx, &view), None);
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert!(overlays(cx, &view).iter().all(|overlay| overlay.visible));
    assert_eq!(selected_overlays(cx, &view), vec![a, b, c]);
    assert_eq!(selected_primary(cx, &view), Some(b));
    assert_eq!(history_depth(cx, &view), (base.0, base.1 + 1));

    // 全部锁定时样式补丁不产生历史；批量删除只删除未锁定项。
    assert!(view.update(cx, |view, cx| view.select_overlays(&[b], Some(b), cx)));
    assert!(!view.update(cx, |view, cx| {
        view.apply_overlay_style_patch_to_selected(patch.clone(), cx)
    }));
    assert!(!view.update(cx, |view, cx| view.delete_selected_overlays(cx)));
    assert_eq!(history_depth(cx, &view), (base.0, base.1 + 1));
    assert_eq!(overlays(cx, &view).len(), 3);

    assert!(view.update(cx, |view, cx| view.select_overlays(&[a, b, c], Some(c), cx)));
    assert!(view.update(cx, |view, cx| view.delete_selected_overlays(cx)));
    assert_eq!(history_depth(cx, &view), (1, 0));
    assert_eq!(
        overlays(cx, &view)
            .iter()
            .map(|overlay| overlay.id)
            .collect::<Vec<_>>(),
        vec![b]
    );
    assert_eq!(selected_overlays(cx, &view), vec![b]);
    assert_eq!(selected_primary(cx, &view), Some(b));
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert_eq!(overlays(cx, &view).len(), 3);
    assert_eq!(selected_overlays(cx, &view), vec![a, b, c]);
    assert_eq!(selected_primary(cx, &view), Some(c));
    assert_eq!(history_depth(cx, &view), (base.0, base.1 + 1));
}

#[gpui::test]
fn selection_changed_event_carries_full_list(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let a = create_trend(cx, &view, 0.0);
    let b = create_trend(cx, &view, 30.0);
    let c = create_rect(cx, &view, 60.0);
    draw(cx);
    let events = install_listener(cx, &view);
    let _ = take_events(&events);

    assert!(view.update(cx, |view, cx| view.select_overlays(&[c, a], Some(a), cx)));
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::SelectionChanged {
            selected_overlay: Some(a),
            selected_overlays: vec![a, c],
        }]
    );
    assert!(!view.update(cx, |view, cx| view.select_overlays(&[c, a], Some(a), cx)));
    assert!(
        take_events(&events).is_empty(),
        "unchanged selection is silent"
    );

    // 列表变化但 primary 不变也必须派发。
    assert!(view.update(cx, |view, cx| view.select_overlays(&[a, b, c], Some(a), cx)));
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::SelectionChanged {
            selected_overlay: Some(a),
            selected_overlays: vec![a, b, c],
        }]
    );
    assert!(view.update(cx, |view, cx| view.toggle_overlay_selection(b, cx)));
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::SelectionChanged {
            selected_overlay: Some(a),
            selected_overlays: vec![a, c],
        }]
    );
    assert!(view.update(cx, |view, cx| view.toggle_overlay_selection(a, cx)));
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::SelectionChanged {
            selected_overlay: Some(c),
            selected_overlays: vec![c],
        }]
    );
    assert!(view.update(cx, |view, cx| view.clear_overlay_selection(cx)));
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::SelectionChanged {
            selected_overlay: None,
            selected_overlays: Vec::new(),
        }]
    );
    assert!(!view.update(cx, |view, cx| view.clear_overlay_selection(cx)));
    assert!(take_events(&events).is_empty());
    assert!(view.update(cx, |view, cx| view.select_overlay(b, cx)));
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::SelectionChanged {
            selected_overlay: Some(b),
            selected_overlays: vec![b],
        }]
    );
}

#[gpui::test]
fn shift_drag_marquee_selects_objects_and_plain_drag_pans(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let (a, b, c, start, end) = setup_marquee_scene(cx, &view);
    draw(cx);
    assert!(view.update(cx, |view, cx| view.select_overlays(&[c], Some(c), cx)));
    draw(cx);
    let viewport_before = cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()));

    begin_shift_drag(cx, start, end);
    assert!(matches!(
        interaction_state(cx, &view),
        Interaction::Marquee { .. }
    ));
    assert_eq!(selected_overlays(cx, &view), vec![c]);
    assert_eq!(marquee_fill_count(cx, &view), 1);

    cx.simulate_mouse_up(end, MouseButton::Left, shift_modifiers());
    draw(cx);
    assert_eq!(interaction_state(cx, &view), Interaction::Idle);
    assert_eq!(selected_overlays(cx, &view), vec![a, b]);
    assert_eq!(selected_primary(cx, &view), Some(b));
    assert_eq!(marquee_fill_count(cx, &view), 0);
    let viewport_after_marquee = cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()));
    assert_eq!(
        viewport_after_marquee, viewport_before,
        "marquee must not pan the viewport"
    );

    // Shift 点击空白不改变现有选择。
    click_with(cx, start, shift_modifiers());
    assert_eq!(selected_overlays(cx, &view), vec![a, b]);
    assert_eq!(selected_primary(cx, &view), Some(b));

    // 无修饰键空白拖动仍平移，不进入框选。
    let pan_end = point(start.x + px(40.0), start.y);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_move(pan_end, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert!(matches!(
        interaction_state(cx, &view),
        Interaction::Panning { .. }
    ));
    let viewport_after = cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()));
    assert_ne!(viewport_after, viewport_before);
    cx.simulate_mouse_up(pan_end, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(interaction_state(cx, &view), Interaction::Idle);
}

#[gpui::test]
fn marquee_rect_is_drawn_only_while_active(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let (_a, _b, _c, start, end) = setup_marquee_scene(cx, &view);
    draw(cx);
    assert_eq!(marquee_fill_count(cx, &view), 0);

    cx.simulate_mouse_move(start, None, shift_modifiers());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, shift_modifiers());
    draw(cx);
    assert_eq!(
        marquee_fill_count(cx, &view),
        0,
        "not drawn before threshold"
    );
    let tiny = point(start.x + px(2.0), start.y - px(2.0));
    cx.simulate_mouse_move(tiny, Some(MouseButton::Left), shift_modifiers());
    draw(cx);
    assert_eq!(
        marquee_fill_count(cx, &view),
        0,
        "still below drag threshold"
    );
    cx.simulate_mouse_move(end, Some(MouseButton::Left), shift_modifiers());
    draw(cx);
    assert_eq!(marquee_fill_count(cx, &view), 1);
    cx.simulate_mouse_up(end, MouseButton::Left, shift_modifiers());
    draw(cx);
    assert_eq!(marquee_fill_count(cx, &view), 0);
}

#[gpui::test]
fn marquee_cancel_and_focus_loss_restore_selection(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let (_a, _b, c, start, end) = setup_marquee_scene(cx, &view);
    draw(cx);
    assert!(view.update(cx, |view, cx| view.select_overlays(&[c], Some(c), cx)));
    draw(cx);
    let baseline = vec![c];

    for mode in 0..4 {
        begin_shift_drag(cx, start, end);
        assert_eq!(marquee_fill_count(cx, &view), 1);
        assert_eq!(selected_overlays(cx, &view), baseline);
        assert_eq!(selected_primary(cx, &view), Some(c));
        match mode {
            0 => {
                assert!(view.update(cx, |view, cx| {
                    view.handle_input_event(
                        InputEvent::Key {
                            key: Key::Escape,
                            modifiers: CoreModifiers::default(),
                        },
                        cx,
                    )
                }));
                draw(cx);
            }
            1 => {
                assert!(view.update(cx, |view, cx| {
                    view.handle_input_event(InputEvent::FocusLost, cx)
                }));
                draw(cx);
            }
            2 => {
                assert!(view.update(cx, |view, cx| {
                    view.handle_input_event(InputEvent::Leave, cx)
                }));
                draw(cx);
            }
            _ => {
                cx.simulate_mouse_up(end, MouseButton::Right, shift_modifiers());
                draw(cx);
            }
        }
        assert_eq!(interaction_state(cx, &view), Interaction::Idle);
        assert_eq!(selected_overlays(cx, &view), baseline);
        assert_eq!(selected_primary(cx, &view), Some(c));
        assert_eq!(marquee_fill_count(cx, &view), 0);
        // 清理模拟指针的按下状态，确认不会在释放时补做选择。
        cx.simulate_mouse_up(end, MouseButton::Left, shift_modifiers());
        draw(cx);
        assert_eq!(selected_overlays(cx, &view), baseline);
    }
}

#[gpui::test]
fn group_drag_moves_all_unlocked_selected_by_same_data_delta(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let (a, b, c, start) = setup_group_scene(cx, &view);
    let style_b = OverlayStyle {
        color: OverlayColor::Palette(2),
        line_width: 3.0,
        line_style: OverlayLineStyle::Dashed,
        fill: true,
        show_labels: true,
    };
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_style(b, style_b, cx) && view.set_overlay_locked(c, true, cx)
    }));
    assert!(view.update(cx, |view, cx| {
        view.select_overlays(&[a, b, c], Some(a), cx)
    }));
    draw(cx);
    assert!(view.update(cx, |view, cx| view.clear_edit_history(cx)));
    let before = overlays(cx, &view);
    let before_a = overlay_by_id(cx, &view, a);
    let before_b = overlay_by_id(cx, &view, b);
    let before_c = overlay_by_id(cx, &view, c);

    let moved_once = point(start.x + px(15.0), start.y - px(10.0));
    let moved = point(start.x + px(30.0), start.y - px(20.0));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(
        interaction_state(cx, &view),
        Interaction::DraggingOverlay {
            id: a,
            anchor: None,
        }
    );
    assert_eq!(selected_overlays(cx, &view), vec![a, b, c]);
    assert_eq!(selected_primary(cx, &view), Some(a));
    assert_eq!(history_depth(cx, &view), (0, 0));

    cx.simulate_mouse_move(moved_once, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert_eq!(
        history_depth(cx, &view),
        (0, 0),
        "no history while dragging"
    );
    cx.simulate_mouse_move(moved, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert_eq!(history_depth(cx, &view), (0, 0), "still one open gesture");

    let after_a = overlay_by_id(cx, &view, a);
    let after_b = overlay_by_id(cx, &view, b);
    let after_c = overlay_by_id(cx, &view, c);
    let dt = after_a.anchors[0].time_ms - before_a.anchors[0].time_ms;
    let dp = after_a.anchors[0].price - before_a.anchors[0].price;
    assert!(dt > 0.0 && dp > 0.0);
    for (originals, moved_overlay) in [(&before_a.anchors, &after_a), (&before_b.anchors, &after_b)]
    {
        for (index, (before_anchor, after_anchor)) in originals
            .iter()
            .zip(moved_overlay.anchors.iter())
            .enumerate()
        {
            assert!(
                ((after_anchor.time_ms - before_anchor.time_ms) - dt).abs() < 1e-2,
                "anchor {index} shares the time delta"
            );
            assert!(
                ((after_anchor.price - before_anchor.price) - dp).abs() < 1e-9,
                "anchor {index} shares the price delta"
            );
        }
    }
    assert_eq!(after_b.style, style_b, "group move keeps styles");
    assert_eq!(after_c, before_c, "locked selected object does not move");

    cx.simulate_mouse_up(moved, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(interaction_state(cx, &view), Interaction::Idle);
    assert_eq!(
        history_depth(cx, &view),
        (1, 0),
        "one entry per pointer gesture"
    );
    assert_eq!(selected_overlays(cx, &view), vec![a, b, c]);
    assert_eq!(selected_primary(cx, &view), Some(a));

    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert_eq!(overlays(cx, &view), before, "undo restores the whole group");
    assert_eq!(history_depth(cx, &view), (0, 1));
    assert_eq!(selected_overlays(cx, &view), vec![a, b, c]);
    assert_eq!(selected_primary(cx, &view), Some(a));
}

#[gpui::test]
fn group_drag_does_not_create_history_per_pointer_move(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let (a, b, _c, start) = setup_group_scene(cx, &view);
    let style_b = OverlayStyle {
        color: OverlayColor::Palette(3),
        line_width: 2.5,
        line_style: OverlayLineStyle::Dashed,
        fill: true,
        show_labels: true,
    };
    assert!(view.update(cx, |view, cx| view.set_overlay_style(b, style_b, cx)));
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert!(view.update(cx, |view, cx| {
        view.select_overlays(&[a, b], Some(a), cx)
    }));
    draw(cx);
    let baseline = history_depth(cx, &view);
    assert!(baseline.1 >= 1, "redo entry exists before the gesture");
    let before = overlays(cx, &view);

    let moved_once = point(start.x + px(12.0), start.y - px(8.0));
    let moved = point(start.x + px(30.0), start.y - px(20.0));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_move(moved_once, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert_eq!(history_depth(cx, &view), baseline);
    cx.simulate_mouse_move(moved, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert_eq!(history_depth(cx, &view), baseline);
    assert_ne!(overlays(cx, &view), before);

    assert!(view.update(cx, |view, cx| {
        view.handle_input_event(
            InputEvent::Key {
                key: Key::Escape,
                modifiers: CoreModifiers::default(),
            },
            cx,
        )
    }));
    draw(cx);
    assert_eq!(interaction_state(cx, &view), Interaction::Idle);
    assert_eq!(overlays(cx, &view), before, "Escape restores every anchor");
    assert_eq!(selected_overlays(cx, &view), vec![a, b]);
    assert_eq!(selected_primary(cx, &view), Some(a));
    assert_eq!(history_depth(cx, &view), baseline, "cancel keeps undo/redo");
    cx.simulate_mouse_up(moved, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(history_depth(cx, &view), baseline);
    assert_eq!(selected_overlays(cx, &view), vec![a, b]);

    // redo 仍可用：先前撤销的样式编辑可重做。
    assert!(view.update(cx, |view, cx| view.redo(cx)));
    assert_eq!(
        overlay_by_id(cx, &view, b).style.line_style,
        OverlayLineStyle::Dashed
    );
}

#[gpui::test]
fn vertical_group_drag_snaps_primary_and_clamps_at_last_bar(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let (start_index, span) = visible_index_range(cx, &view);
    let a = create_vertical(cx, &view, start_index + span * 0.35, 102.0);
    let b = create_vertical(cx, &view, start_index + span * 0.65, 102.0);
    draw(cx);
    assert!(view.update(cx, |view, cx| {
        view.select_overlays(&[a, b], Some(a), cx)
    }));
    draw(cx);
    let before_a = overlay_by_id(cx, &view, a);
    let before_b = overlay_by_id(cx, &view, b);
    let start = overlay_point(
        cx,
        &view,
        before_a.anchors[0].time_ms,
        before_a.anchors[0].price,
    );
    let plot = solved_plot(cx, &view);
    let target = window_point(
        cx,
        &view,
        plot.right() - 1.0,
        plot.top() + plot.height * 0.5,
    );
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(
        interaction_state(cx, &view),
        Interaction::DraggingOverlay {
            id: a,
            anchor: None,
        }
    );
    cx.simulate_mouse_move(target, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let after_a = overlay_by_id(cx, &view, a);
    let after_b = overlay_by_id(cx, &view, b);
    let last_time = BASE_TS as f64 + 159.0 * STEP as f64;
    assert!((after_a.anchors[0].time_ms - last_time).abs() < 1e-3);
    let dt = last_time - before_a.anchors[0].time_ms;
    assert!((after_b.anchors[0].time_ms - (before_b.anchors[0].time_ms + dt)).abs() < 1e-2);
    assert_eq!(after_a.anchors[0].price, before_a.anchors[0].price);
    assert_eq!(after_b.anchors[0].price, before_b.anchors[0].price);
    cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(interaction_state(cx, &view), Interaction::Idle);
}
