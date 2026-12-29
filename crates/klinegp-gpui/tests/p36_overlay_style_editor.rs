#![cfg(feature = "gpui-test-support")]
//! P36 选中 Overlay 样式编辑面板：真实点击、原子状态、场景反映、锁定与响应式边界。

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
    size,
};
use klinegp_core::{
    Bar, Color, DataPoint, IndicatorId, Layer, Locale, OverlayColor, OverlayId, OverlayKind,
    OverlayLineStyle, OverlayStyle, Period, Prim, Scene, Series, SymbolId, Theme,
};
use klinegp_gpui::{
    ChartConfig, ChartEvent, ChartEventListener, KLineChartView, OVERLAY_STYLE_EDITOR_HEIGHT,
    OVERLAY_STYLE_EDITOR_MARGIN, OVERLAY_STYLE_EDITOR_WIDTH, OVERLAY_STYLE_SWATCH_SIZE,
    OverlayStyleEditorAction,
};

const SYMBOL: &str = "P36-STYLE";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let open = 1200.0 + (i % 17) as f64 * 0.4 + i as f64 * 0.02;
            let close = open + if i.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + i as i64 * STEP,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1000.0 + i as f64,
            }
        })
        .collect();
    Series::from_closed(SymbolId(SYMBOL.to_owned()), Period::Min1, bars)
        .expect("valid deterministic series")
}

fn point_at(index: usize, price: f64) -> DataPoint {
    DataPoint {
        time_ms: BASE_TS as f64 + index as f64 * STEP as f64,
        price,
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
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

fn snapshot<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn create_overlay(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    kind: OverlayKind,
    anchors: Vec<DataPoint>,
) -> OverlayId {
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            let id = view
                .create_overlay(kind, anchors, cx)
                .expect("valid deterministic overlay");
            assert!(view.select_overlay(id, cx));
            id
        })
    })
}

fn apply(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    action: OverlayStyleEditorAction,
) -> bool {
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.apply_overlay_style_editor_action(action, cx)
        })
    })
}

fn click_control(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    action: OverlayStyleEditorAction,
) {
    let rect = snapshot(cx, view, |view| {
        view.overlay_style_editor_control_rect(action)
            .unwrap_or_else(|| panic!("missing style control for {action:?}"))
    });
    click_point(cx, rect_center(rect));
}

fn selected_style(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    id: OverlayId,
) -> OverlayStyle {
    snapshot(cx, view, |view| {
        view.overlay(id)
            .expect("selected overlay still present")
            .style
    })
}

fn scene(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Arc<Scene> {
    snapshot(cx, view, |view| {
        view.scene_for_tests().expect("scene cached after draw")
    })
}

fn overlay_lines(scene: &Scene) -> Vec<(f64, Color, bool)> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Overlay)
        .filter_map(|item| match &item.prim {
            Prim::Line {
                width, color, dash, ..
            } => Some((*width, *color, dash.is_some())),
            _ => None,
        })
        .collect()
}

fn overlay_texts(scene: &Scene) -> usize {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Overlay)
        .filter(|item| matches!(item.prim, Prim::Text { .. }))
        .count()
}

fn overlay_fill_quads(scene: &Scene) -> usize {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Overlay)
        .filter(
            |item| matches!(item.prim, Prim::Quad { corner_radius, .. } if corner_radius == 0.0),
        )
        .count()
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
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, _| view.set_event_listener(listener.clone())) })
    );
    events
}

fn take_events(events: &Arc<Mutex<Vec<ChartEvent>>>) -> Vec<ChartEvent> {
    std::mem::take(&mut *events.lock().expect("event capture lock"))
}

#[gpui::test]
fn style_editor_clicks_update_scene_atomically_with_toolbar_and_preserve_selection_tool_viewport(
    cx: &mut TestAppContext,
) {
    let config = ChartConfig {
        overlay_toolbar: true,
        overlay_style_editor: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    let id = create_overlay(
        cx,
        &view,
        OverlayKind::Rect,
        vec![point_at(110, 1205.0), point_at(150, 1220.0)],
    );
    assert!(cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::TrendLine), cx);
            view.select_overlay(id, cx)
        })
    }));
    draw(cx);
    let layout = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout()
            .expect("selected overlay shows the style editor")
    });
    let toolbar = snapshot(cx, &view, |view| {
        view.overlay_toolbar_layout().expect("toolbar layout")
    });
    assert_eq!(
        toolbar.buttons.len(),
        21,
        "style editor does not add toolbar buttons"
    );
    assert_eq!(layout.rect.width, OVERLAY_STYLE_EDITOR_WIDTH);
    assert_eq!(layout.rect.height, OVERLAY_STYLE_EDITOR_HEIGHT);
    assert_eq!(layout.rect.right(), 900.0 - OVERLAY_STYLE_EDITOR_MARGIN);
    assert_eq!(
        layout.rect.top(),
        toolbar.rect.bottom() + OVERLAY_STYLE_EDITOR_MARGIN
    );
    assert_eq!(layout.controls.len(), 18);
    for control in &layout.controls {
        let should_enable = !matches!(
            control.action,
            OverlayStyleEditorAction::ToggleShowLabels | OverlayStyleEditorAction::Reset
        );
        assert_eq!(
            control.enabled, should_enable,
            "{:?} enabled state for unlocked default Rect",
            control.action
        );
        assert!(control.rect.left() >= layout.rect.left());
        assert!(control.rect.right() <= layout.rect.right());
        assert!(control.rect.top() >= layout.rect.top());
        assert!(control.rect.bottom() <= layout.rect.bottom());
    }
    assert!(
        layout
            .control(OverlayStyleEditorAction::SetColor(0))
            .unwrap()
            .active
    );
    assert!(
        layout
            .control(OverlayStyleEditorAction::SetLineStyle(
                OverlayLineStyle::Solid
            ))
            .unwrap()
            .active
    );
    assert!(
        layout
            .control(OverlayStyleEditorAction::SetLineWidth(1.5))
            .unwrap()
            .active
    );
    assert!(
        layout
            .control(OverlayStyleEditorAction::ToggleFill)
            .unwrap()
            .active
    );
    assert!(
        !layout
            .control(OverlayStyleEditorAction::ToggleShowLabels)
            .unwrap()
            .enabled
    );
    assert!(
        !layout
            .control(OverlayStyleEditorAction::Reset)
            .unwrap()
            .enabled
    );
    for index in 0..8u8 {
        let control = layout
            .control(OverlayStyleEditorAction::SetColor(index))
            .unwrap();
        assert_eq!(control.rect.width, OVERLAY_STYLE_SWATCH_SIZE);
        assert_eq!(control.rect.height, OVERLAY_STYLE_SWATCH_SIZE);
        assert_eq!(control.label, format!("颜色 {}", usize::from(index) + 1));
    }
    let palette = snapshot(cx, &view, |view| view.theme().series_palette);
    let viewport = snapshot(cx, &view, |view| view.viewport());
    let events = install_listener(cx, &view);
    for index in [0usize, 8, 10, 15] {
        let actual = cx.debug_bounds(format!("overlay-style-{index}").leak());
        let actual = actual.expect("style control rendered");
        let expected = layout.controls[index].rect;
        assert_eq!(
            actual.origin.x.to_f64(),
            expected.left(),
            "control {index} left"
        );
        assert_eq!(
            actual.origin.y.to_f64(),
            expected.top(),
            "control {index} top"
        );
        assert_eq!(
            actual.size.width.to_f64(),
            expected.width,
            "control {index} width"
        );
        assert_eq!(
            actual.size.height.to_f64(),
            expected.height,
            "control {index} height"
        );
    }
    let panel_bounds = cx
        .debug_bounds("klinegp-overlay-style-editor")
        .expect("style panel rendered");
    assert_eq!(panel_bounds.origin.x.to_f64(), layout.rect.left());
    assert_eq!(panel_bounds.origin.y.to_f64(), layout.rect.top());
    assert_eq!(panel_bounds.size.width.to_f64(), layout.rect.width);
    assert_eq!(panel_bounds.size.height.to_f64(), layout.rect.height);

    // 真实 GPUI 点击：颜色、虚线、线宽、填充都立即反映到 scene。
    click_control(cx, &view, OverlayStyleEditorAction::SetColor(2));
    assert_eq!(
        selected_style(cx, &view, id).color,
        OverlayColor::Palette(2)
    );
    let mut lines = overlay_lines(&scene(cx, &view));
    assert!(!lines.is_empty(), "Rect renders clipped border lines");
    assert!(
        lines
            .iter()
            .all(|(w, color, dashed)| *w == 1.5 && *color == palette[2] && !dashed)
    );
    let changed = take_events(&events);
    assert!(
        changed.iter().any(|event| matches!(event, ChartEvent::OverlaysChanged { overlays } if overlays.iter().any(|overlay| overlay.id == id && overlay.style.color == OverlayColor::Palette(2)))),
        "style change emits updated overlays: {changed:?}"
    );
    assert!(changed.iter().all(|event| !matches!(
        event,
        ChartEvent::SelectionChanged { .. }
            | ChartEvent::OverlayToolChanged { .. }
            | ChartEvent::VisibleRangeChanged { .. }
    )));
    assert!(
        layout
            .control(OverlayStyleEditorAction::Reset)
            .is_some_and(|control| !control.enabled),
        "pre-change layout remains a pure snapshot"
    );

    click_control(
        cx,
        &view,
        OverlayStyleEditorAction::SetLineStyle(OverlayLineStyle::Dashed),
    );
    assert_eq!(
        selected_style(cx, &view, id).line_style,
        OverlayLineStyle::Dashed
    );
    lines = overlay_lines(&scene(cx, &view));
    assert!(
        lines.iter().all(|(_, _, dashed)| *dashed),
        "all Rect borders are dashed"
    );
    assert!(
        overlay_lines(&scene(cx, &view))
            .iter()
            .all(|(_, color, _)| *color == palette[2])
    );

    click_control(cx, &view, OverlayStyleEditorAction::SetLineWidth(6.0));
    assert_eq!(selected_style(cx, &view, id).line_width, 6.0);
    lines = overlay_lines(&scene(cx, &view));
    assert!(
        lines
            .iter()
            .all(|(width, _, dashed)| *width == 6.0 && *dashed)
    );
    let refreshed = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout().unwrap()
    });
    assert!(
        refreshed
            .control(OverlayStyleEditorAction::SetLineWidth(6.0))
            .unwrap()
            .active
    );
    assert!(
        !refreshed
            .control(OverlayStyleEditorAction::SetLineWidth(1.5))
            .unwrap()
            .active
    );
    assert!(
        refreshed
            .control(OverlayStyleEditorAction::Reset)
            .unwrap()
            .enabled
    );

    assert_eq!(
        overlay_fill_quads(&scene(cx, &view)),
        1,
        "Rect fill initially present"
    );
    click_control(cx, &view, OverlayStyleEditorAction::ToggleFill);
    assert!(!selected_style(cx, &view, id).fill);
    assert_eq!(
        overlay_fill_quads(&scene(cx, &view)),
        0,
        "fill toggle removes Rect fill"
    );
    let before_labels = selected_style(cx, &view, id);
    assert!(!apply(
        cx,
        &view,
        OverlayStyleEditorAction::ToggleShowLabels
    ));
    assert_eq!(selected_style(cx, &view, id), before_labels);

    // 重置恢复默认样式，同时保留选择、活动工具与视口。
    click_control(cx, &view, OverlayStyleEditorAction::Reset);
    assert_eq!(selected_style(cx, &view, id), OverlayStyle::default());
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::TrendLine)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.overlays().len()),
        1,
        "panel clicks never create a draft or extra overlay under an active tool"
    );
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert_eq!(overlay_fill_quads(&scene(cx, &view)), 1);
    lines = overlay_lines(&scene(cx, &view));
    assert!(
        lines
            .iter()
            .all(|(width, color, dashed)| *width == 1.5 && *color == palette[0] && !dashed)
    );
    let _ = take_events(&events);

    // 锁定后除关闭外的 UI 控件禁用，真实点击与 API 均拒绝且不改样式。
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.set_overlay_locked(id, true, cx))));
    draw(cx);
    let locked = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout()
            .expect("locked selected overlay still shows disabled panel")
    });
    assert!(
        locked.controls.iter().all(|control| {
            control.action == OverlayStyleEditorAction::Close || !control.enabled
        })
    );
    click_control(cx, &view, OverlayStyleEditorAction::SetColor(5));
    assert_eq!(selected_style(cx, &view, id), OverlayStyle::default());
    assert!(!apply(
        cx,
        &view,
        OverlayStyleEditorAction::SetLineWidth(3.0)
    ));
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.set_overlay_locked(id, false, cx))));
    draw(cx);
    let unlocked = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout().unwrap()
    });
    assert!(unlocked.controls.iter().all(|control| control.action
        == OverlayStyleEditorAction::ToggleShowLabels
        || control.action == OverlayStyleEditorAction::Reset
        || control.enabled));

    // 隐藏清空选择、删除移除选择；两种情况面板都消失且动作被拒绝。
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.set_overlay_visible(id, false, cx))));
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()),
        None
    );
    assert!(!apply(cx, &view, OverlayStyleEditorAction::SetColor(1)));
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.set_overlay_visible(id, true, cx))));
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()),
        None
    );
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.select_overlay(id, cx))));
    draw(cx);
    assert!(snapshot(cx, &view, |view| view
        .overlay_style_editor_layout()
        .is_some()));
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.delete_selected_overlay(cx))));
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()),
        None
    );
    assert!(!apply(cx, &view, OverlayStyleEditorAction::Reset));
}

#[gpui::test]
fn style_capabilities_and_atomic_rejections_cover_rect_fibonacci_and_non_fill_kinds(
    cx: &mut TestAppContext,
) {
    let config = ChartConfig {
        overlay_style_editor: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    let rect_id = create_overlay(
        cx,
        &view,
        OverlayKind::Rect,
        vec![point_at(110, 1204.0), point_at(145, 1218.0)],
    );
    draw(cx);
    let mut layout = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout().unwrap()
    });
    assert!(
        layout
            .control(OverlayStyleEditorAction::ToggleFill)
            .unwrap()
            .enabled
    );
    assert!(
        !layout
            .control(OverlayStyleEditorAction::ToggleShowLabels)
            .unwrap()
            .enabled
    );
    assert!(apply(cx, &view, OverlayStyleEditorAction::ToggleFill));
    assert!(!selected_style(cx, &view, rect_id).fill);
    assert!(apply(cx, &view, OverlayStyleEditorAction::ToggleFill));
    assert!(selected_style(cx, &view, rect_id).fill);
    assert!(apply(cx, &view, OverlayStyleEditorAction::ToggleFill));
    assert!(!selected_style(cx, &view, rect_id).fill);
    let before = selected_style(cx, &view, rect_id);
    assert!(
        !apply(cx, &view, OverlayStyleEditorAction::SetColor(8)),
        "invalid palette index rejected"
    );
    assert!(!apply(
        cx,
        &view,
        OverlayStyleEditorAction::SetColor(u8::MAX)
    ));
    assert!(
        !apply(cx, &view, OverlayStyleEditorAction::SetLineWidth(0.4)),
        "out-of-range width rejected by editor API"
    );
    assert!(
        !apply(cx, &view, OverlayStyleEditorAction::SetLineWidth(9.0)),
        "width above 8.0 rejected by editor API"
    );
    assert!(!apply(
        cx,
        &view,
        OverlayStyleEditorAction::SetLineWidth(f64::NAN)
    ));
    assert!(
        !apply(
            cx,
            &view,
            OverlayStyleEditorAction::SetLineStyle(OverlayLineStyle::Solid)
        ),
        "same line style is a no-op"
    );
    assert!(
        !apply(cx, &view, OverlayStyleEditorAction::ToggleShowLabels),
        "Rect ignores percentage labels"
    );
    assert_eq!(
        selected_style(cx, &view, rect_id),
        before,
        "rejected actions are atomic"
    );
    assert!(apply(cx, &view, OverlayStyleEditorAction::SetColor(7)));
    assert!(apply(
        cx,
        &view,
        OverlayStyleEditorAction::SetLineStyle(OverlayLineStyle::Dashed)
    ));
    assert!(apply(
        cx,
        &view,
        OverlayStyleEditorAction::SetLineWidth(3.0)
    ));
    assert!(apply(cx, &view, OverlayStyleEditorAction::Reset));
    assert_eq!(selected_style(cx, &view, rect_id), OverlayStyle::default());
    assert!(
        !apply(cx, &view, OverlayStyleEditorAction::Reset),
        "default reset is a no-op"
    );
    // 面板动作与 set_overlay_style 均接受 0.5..=8.0 内任意线宽；面板按钮只提供三个常用预设。
    let arbitrary = OverlayStyle {
        line_width: 2.0,
        ..OverlayStyle::default()
    };
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| {
        view.set_overlay_style(rect_id, arbitrary, cx)
    })));
    draw(cx);
    layout = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout().unwrap()
    });
    assert!(
        layout
            .controls
            .iter()
            .filter(|control| matches!(control.action, OverlayStyleEditorAction::SetLineWidth(_)))
            .all(|control| !control.active)
    );
    assert_eq!(overlay_lines(&scene(cx, &view))[0].0, 2.0);
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| { view.delete_selected_overlay(cx) })));
    draw(cx);

    let fib_id = create_overlay(
        cx,
        &view,
        OverlayKind::Fibonacci,
        vec![point_at(110, 1206.0), point_at(150, 1212.0)],
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(fib_id)
    );
    draw(cx);
    layout = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout().unwrap()
    });
    assert!(
        layout
            .control(OverlayStyleEditorAction::ToggleFill)
            .unwrap()
            .enabled
    );
    assert!(
        layout
            .control(OverlayStyleEditorAction::ToggleShowLabels)
            .unwrap()
            .enabled
    );
    assert!(
        layout
            .control(OverlayStyleEditorAction::ToggleShowLabels)
            .unwrap()
            .active
    );
    assert_eq!(overlay_fill_quads(&scene(cx, &view)), 1);
    let texts = overlay_texts(&scene(cx, &view));
    assert!(texts >= 2, "Fibonacci renders percentage labels: {texts}");
    assert!(apply(cx, &view, OverlayStyleEditorAction::ToggleShowLabels));
    assert!(!selected_style(cx, &view, fib_id).show_labels);
    draw(cx);
    assert_eq!(
        overlay_texts(&scene(cx, &view)),
        0,
        "label toggle removes Overlay text"
    );
    assert!(apply(cx, &view, OverlayStyleEditorAction::ToggleFill));
    assert!(!selected_style(cx, &view, fib_id).fill);
    draw(cx);
    assert_eq!(
        overlay_fill_quads(&scene(cx, &view)),
        0,
        "fill toggle removes Fibonacci band"
    );
    assert!(apply(cx, &view, OverlayStyleEditorAction::Reset));
    draw(cx);
    assert_eq!(overlay_fill_quads(&scene(cx, &view)), 1);
    assert!(overlay_texts(&scene(cx, &view)) >= 2);

    // 仅 Fibonacci 两工具支持百分比标签；其余工具（包括画笔与文本类）的开关禁用。
    for kind in [
        OverlayKind::TrendLine,
        OverlayKind::ParallelStraightLine,
        OverlayKind::Brush,
        OverlayKind::SimpleAnnotation,
        OverlayKind::SimpleTag,
    ] {
        let anchors = match kind {
            OverlayKind::TrendLine => vec![point_at(105, 1205.0), point_at(135, 1220.0)],
            OverlayKind::ParallelStraightLine => vec![
                point_at(105, 1205.0),
                point_at(135, 1220.0),
                point_at(115, 1228.0),
            ],
            _ => vec![point_at(120, 1210.0)],
        };
        let _id = create_overlay(cx, &view, kind, anchors);
        draw(cx);
        let layout = snapshot(cx, &view, |view| {
            view.overlay_style_editor_layout().unwrap()
        });
        assert!(
            !layout
                .control(OverlayStyleEditorAction::ToggleShowLabels)
                .unwrap()
                .enabled,
            "{kind:?} ignores percentage labels"
        );
        assert!(
            !layout
                .control(OverlayStyleEditorAction::ToggleFill)
                .unwrap()
                .enabled,
            "{kind:?} ignores fill"
        );
        assert!(
            !apply(cx, &view, OverlayStyleEditorAction::ToggleFill),
            "{kind:?} fill toggle rejected"
        );
        assert!(
            !apply(cx, &view, OverlayStyleEditorAction::ToggleShowLabels),
            "{kind:?} label toggle rejected"
        );
        assert!(
            apply(cx, &view, OverlayStyleEditorAction::SetColor(1)),
            "{kind:?} still accepts color"
        );
        assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.delete_selected_overlay(cx))));
        draw(cx);
    }

    // 配置默认关闭时，即使选中也不出现面板，且不改变旧工具栏/场景。
    let (default_view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let _ = create_overlay(
        cx,
        &default_view,
        OverlayKind::Rect,
        vec![point_at(80, 1204.0), point_at(100, 1215.0)],
    );
    draw(cx);
    assert_eq!(
        snapshot(cx, &default_view, |view| view.overlay_style_editor_layout()),
        None
    );
    assert!(!apply(cx, &default_view, OverlayStyleEditorAction::Reset));
}

#[gpui::test]
fn style_editor_layout_is_localized_and_hides_for_narrow_area_or_param_dialog(
    cx: &mut TestAppContext,
) {
    let config = ChartConfig {
        overlay_style_editor: true,
        locale: Locale::EnUs,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    let rect_id = create_overlay(
        cx,
        &view,
        OverlayKind::Rect,
        vec![point_at(110, 1204.0), point_at(145, 1218.0)],
    );
    draw(cx);
    let layout = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout().unwrap()
    });
    assert_eq!(
        layout.rect.left(),
        900.0 - OVERLAY_STYLE_EDITOR_MARGIN - OVERLAY_STYLE_EDITOR_WIDTH
    );
    assert_eq!(layout.rect.top(), OVERLAY_STYLE_EDITOR_MARGIN);
    let labels: Vec<&'static str> = layout
        .controls
        .iter()
        .map(|control| control.label)
        .collect();
    assert_eq!(
        labels,
        vec![
            "Color 1",
            "Color 2",
            "Color 3",
            "Color 4",
            "Color 5",
            "Color 6",
            "Color 7",
            "Color 8",
            "Solid",
            "Dashed",
            "Dotted",
            "1.5 px",
            "3 px",
            "6 px",
            "Fill",
            "Percent labels",
            "Reset",
            "Close",
        ]
    );
    let first = layout
        .control(OverlayStyleEditorAction::SetColor(0))
        .unwrap();
    assert_eq!(first.rect.left(), layout.rect.left() + 8.0);
    assert_eq!(first.rect.top(), layout.rect.top() + 32.0);
    assert_eq!(first.rect.width, 24.0);
    let last_color = layout
        .control(OverlayStyleEditorAction::SetColor(7))
        .unwrap();
    assert_eq!(last_color.rect.left(), first.rect.left() + 7.0 * 30.0);
    let solid = layout
        .control(OverlayStyleEditorAction::SetLineStyle(
            OverlayLineStyle::Solid,
        ))
        .unwrap();
    assert_eq!(
        (
            solid.rect.left(),
            solid.rect.top(),
            solid.rect.width,
            solid.rect.height
        ),
        (
            layout.rect.left() + 8.0,
            layout.rect.top() + 64.0,
            48.0,
            26.0
        )
    );
    let dashed = layout
        .control(OverlayStyleEditorAction::SetLineStyle(
            OverlayLineStyle::Dashed,
        ))
        .unwrap();
    assert_eq!(
        (dashed.rect.left(), dashed.rect.width),
        (layout.rect.left() + 60.0, 48.0)
    );
    let dotted = layout
        .control(OverlayStyleEditorAction::SetLineStyle(
            OverlayLineStyle::Dotted,
        ))
        .unwrap();
    assert_eq!(
        (dotted.rect.left(), dotted.rect.width, dotted.label),
        (layout.rect.left() + 112.0, 48.0, "Dotted")
    );
    let six = layout
        .control(OverlayStyleEditorAction::SetLineWidth(6.0))
        .unwrap();
    assert_eq!(
        (six.rect.left(), six.rect.width, six.label),
        (layout.rect.left() + 166.0 + 2.0 * 48.0, 44.0, "6 px")
    );
    let reset = layout.control(OverlayStyleEditorAction::Reset).unwrap();
    assert_eq!(
        (
            reset.rect.left(),
            reset.rect.top(),
            reset.rect.width,
            reset.rect.height
        ),
        (
            layout.rect.left() + 166.0,
            layout.rect.top() + 98.0,
            72.0,
            26.0
        )
    );

    // 最小尺寸刚好容纳面板 + 2×8 外边距（332×182）；再窄/矮 1 px 则整体隐藏，不挤压/裁剪。
    cx.simulate_resize(size(px(332.0), px(182.0)));
    draw(cx);
    let exact = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout()
            .expect("exact minimum size fits")
    });
    assert_eq!((exact.rect.left(), exact.rect.top()), (8.0, 8.0));
    cx.simulate_resize(size(px(331.0), px(182.0)));
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()),
        None
    );
    cx.simulate_resize(size(px(332.0), px(181.0)));
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()),
        None
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(rect_id),
        "hiding the panel never clears selection"
    );
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    assert!(snapshot(cx, &view, |view| view
        .overlay_style_editor_layout()
        .is_some()));

    // 参数弹窗占用图表时隐藏面板；取消弹窗但选择仍在，面板恢复。
    let (dialog_view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(180),
            ChartConfig {
                overlay_style_editor: true,
                ..ChartConfig::default()
            },
            Theme::dark(),
            cx,
        )
    });
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    let _ = create_overlay(
        cx,
        &dialog_view,
        OverlayKind::Rect,
        vec![point_at(110, 1204.0), point_at(145, 1218.0)],
    );
    draw(cx);
    assert!(snapshot(cx, &dialog_view, |view| view
        .overlay_style_editor_layout()
        .is_some()));
    assert!(cx.update(|_, cx| {
        dialog_view.update(cx, |view, cx| view.open_param_dialog(IndicatorId(0), cx))
    }));
    draw(cx);
    assert_eq!(
        snapshot(cx, &dialog_view, |view| view.overlay_style_editor_layout()),
        None
    );
    assert!(snapshot(cx, &dialog_view, |view| view
        .selected_overlay()
        .is_some()));
    cx.update(|_, cx| dialog_view.update(cx, |view, cx| view.cancel_param_dialog(cx)));
    draw(cx);
    assert!(snapshot(cx, &dialog_view, |view| view
        .overlay_style_editor_layout()
        .is_some()));
}

#[gpui::test]
fn style_editor_close_button_clears_selection_without_deleting_overlay(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        overlay_style_editor: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    let id = create_overlay(
        cx,
        &view,
        OverlayKind::Rect,
        vec![point_at(110, 1204.0), point_at(145, 1218.0)],
    );
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert!(snapshot(cx, &view, |view| view
        .overlay_style_editor_layout()
        .is_some()));
    let style_before = selected_style(cx, &view, id);
    let overlays_before = snapshot(cx, &view, |view| view.overlays().len());

    let close = snapshot(cx, &view, |view| {
        let layout = view.overlay_style_editor_layout().expect("panel visible");
        let control = layout
            .control(OverlayStyleEditorAction::Close)
            .expect("panel has a close control");
        assert_eq!(control.label, "关闭");
        assert!(control.enabled);
        assert!(control.rect.left() >= layout.rect.left());
        assert!(control.rect.right() <= layout.rect.right());
        assert!(control.rect.top() >= layout.rect.top());
        assert!(control.rect.bottom() <= layout.rect.bottom());
        control.rect
    });
    assert_eq!(
        cx.debug_bounds("overlay-style-17"),
        Some(gpui::Bounds {
            origin: point(px(close.left() as f32), px(close.top() as f32)),
            size: size(px(close.width as f32), px(close.height as f32)),
        })
    );

    click_control(cx, &view, OverlayStyleEditorAction::Close);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()),
        None,
        "close hides the style panel"
    );
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlays().len()),
        overlays_before
    );
    assert_eq!(selected_style(cx, &view, id), style_before);
    assert!(!apply(cx, &view, OverlayStyleEditorAction::Close));

    // 重新点击对象仍会选中并恢复面板；关闭不改变对象。
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.select_overlay(id, cx))));
    draw(cx);
    assert!(snapshot(cx, &view, |view| view
        .overlay_style_editor_layout()
        .is_some()));
}
