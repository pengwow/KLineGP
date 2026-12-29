#![cfg(feature = "gpui-test-support")]
//! Task 7 样式面板 v2：Dotted 线型、连续线宽范围、Custom 颜色、hex 输入框与键盘交互。

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
    size,
};
use klinegp_core::{
    Bar, Color, Dash, DataPoint, HexColorError, Layer, Locale, OverlayColor, OverlayId,
    OverlayKind, OverlayLineStyle, OverlayStyle, Period, Prim, Rect, Scene, Series,
    SvgExportOptions, SymbolId, Theme,
};
use klinegp_gpui::overlay_style::overlay_style_editor_layout;
use klinegp_gpui::{
    ChartConfig, ChartEvent, ChartEventListener, KLineChartView, OverlayGroupedToolbarEntry,
    OverlayStyleEditorAction, OverlayToolGroup,
};

const SYMBOL: &str = "P57-STYLE-V2";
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

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.left() < b.right() && b.left() < a.right() && a.top() < b.bottom() && b.top() < a.bottom()
}

fn snapshot<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn create_selected_rect(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> OverlayId {
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            let id = view
                .create_overlay(
                    OverlayKind::Rect,
                    vec![point_at(110, 1204.0), point_at(145, 1218.0)],
                    cx,
                )
                .expect("valid rect overlay");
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

fn click_hex_input(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) {
    let rect = snapshot(cx, view, |view| view.overlay_style_hex_input_rect())
        .expect("hex input rect visible");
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

fn hex_state(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<(String, bool)> {
    snapshot(cx, view, |view| {
        view.overlay_style_hex_input_state()
            .map(|(text, error)| (text.to_owned(), error))
    })
}

fn overlay_lines(scene: &Scene) -> Vec<(f64, Color, Option<Dash>)> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Overlay)
        .filter_map(|item| match &item.prim {
            Prim::Line {
                width, color, dash, ..
            } => Some((*width, *color, *dash)),
            _ => None,
        })
        .collect()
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

fn new_style_view(
    cx: &mut TestAppContext,
    locale: Locale,
) -> (Entity<KLineChartView>, &mut VisualTestContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        overlay_style_editor: true,
        locale,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    (view, cx)
}

#[gpui::test]
fn v2_layout_has_three_line_styles_hex_input_and_localized_labels(cx: &mut TestAppContext) {
    let (view, cx) = new_style_view(cx, Locale::ZhCn);
    create_selected_rect(cx, &view);
    draw(cx);

    let layout = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout()
            .expect("style editor visible")
    });
    assert_eq!(layout.controls.len(), 18);
    assert_eq!(layout.rect.height, 166.0);

    let solid = layout
        .control(OverlayStyleEditorAction::SetLineStyle(
            OverlayLineStyle::Solid,
        ))
        .expect("Solid control");
    let dashed = layout
        .control(OverlayStyleEditorAction::SetLineStyle(
            OverlayLineStyle::Dashed,
        ))
        .expect("Dashed control");
    let dotted = layout
        .control(OverlayStyleEditorAction::SetLineStyle(
            OverlayLineStyle::Dotted,
        ))
        .expect("Dotted control");

    for (control, offset, label) in [
        (solid, 8.0, "实线"),
        (dashed, 60.0, "虚线"),
        (dotted, 112.0, "点线"),
    ] {
        assert_eq!(control.rect.width, 48.0);
        assert_eq!(control.rect.height, 26.0);
        assert_eq!(control.rect.left(), layout.rect.left() + offset);
        assert_eq!(control.rect.top(), layout.rect.top() + 64.0);
        assert_eq!(control.label, label);
    }
    assert!(!rects_overlap(solid.rect, dashed.rect));
    assert!(!rects_overlap(dashed.rect, dotted.rect));
    assert!(!rects_overlap(solid.rect, dotted.rect));

    let reset = layout
        .control(OverlayStyleEditorAction::Reset)
        .expect("Reset control");
    assert!(layout.hex_input_rect.left() >= layout.rect.left());
    assert!(layout.hex_input_rect.right() <= layout.rect.right());
    assert!(layout.hex_input_rect.top() >= layout.rect.top());
    assert!(layout.hex_input_rect.bottom() <= layout.rect.bottom());
    assert!(!rects_overlap(layout.hex_input_rect, reset.rect));
    assert_eq!(
        layout.hex_input_rect.top(),
        layout.rect.top() + 132.0,
        "hex input sits on the fourth row"
    );

    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_hex_input_rect()),
        Some(layout.hex_input_rect)
    );
    draw(cx);
    let rendered = cx
        .debug_bounds("overlay-style-hex-input")
        .expect("hex input div rendered with debug selector");
    assert_eq!(rendered.origin.x.to_f64(), layout.hex_input_rect.left());
    assert_eq!(rendered.origin.y.to_f64(), layout.hex_input_rect.top());
    assert_eq!(rendered.size.width.to_f64(), layout.hex_input_rect.width);
    assert_eq!(rendered.size.height.to_f64(), layout.hex_input_rect.height);

    assert_eq!(
        OverlayStyleEditorAction::SetLineStyle(OverlayLineStyle::Dotted).label_for(Locale::EnUs),
        "Dotted"
    );
    assert_eq!(
        OverlayStyleEditorAction::SetLineStyle(OverlayLineStyle::Dotted).label_for(Locale::ZhCn),
        "点线"
    );
    let custom_label = OverlayStyleEditorAction::SetCustomColor(Color {
        r: 1,
        g: 2,
        b: 3,
        a: 255,
    })
    .label_for(Locale::ZhCn);
    assert!(!custom_label.is_empty());
    assert_eq!(custom_label, "自定义颜色");

    let overlay = snapshot(cx, &view, |view| {
        view.overlay(view.selected_overlay().unwrap())
            .unwrap()
            .clone()
    });
    let en_layout = overlay_style_editor_layout(
        Rect::new(0.0, 0.0, 900.0, 600.0),
        Some(&overlay),
        Locale::EnUs,
    )
    .expect("en layout fits");
    assert_eq!(
        en_layout
            .control(OverlayStyleEditorAction::SetLineStyle(
                OverlayLineStyle::Dotted
            ))
            .unwrap()
            .label,
        "Dotted"
    );
}

#[gpui::test]
fn v2_line_width_range_dotted_scene_svg_and_custom_color_action(cx: &mut TestAppContext) {
    let (view, cx) = new_style_view(cx, Locale::ZhCn);
    let id = create_selected_rect(cx, &view);
    draw(cx);

    assert!(apply(
        cx,
        &view,
        OverlayStyleEditorAction::SetLineWidth(2.3)
    ));
    assert_eq!(selected_style(cx, &view, id).line_width, 2.3);
    draw(cx);
    assert!(
        overlay_lines(&scene_for_test(cx, &view))
            .iter()
            .all(|(width, _, _)| (*width - 2.3).abs() < f64::EPSILON),
        "2.3 width reaches scene prims"
    );

    for invalid in [0.4, 9.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
        let before = selected_style(cx, &view, id);
        assert!(
            !apply(cx, &view, OverlayStyleEditorAction::SetLineWidth(invalid)),
            "invalid width {invalid} rejected"
        );
        assert_eq!(
            selected_style(cx, &view, id),
            before,
            "rejected width is atomic"
        );
    }
    assert!(apply(
        cx,
        &view,
        OverlayStyleEditorAction::SetLineWidth(0.5)
    ));
    assert!(apply(
        cx,
        &view,
        OverlayStyleEditorAction::SetLineWidth(8.0)
    ));

    // 动作入口设置 Dotted。
    assert!(apply(
        cx,
        &view,
        OverlayStyleEditorAction::SetLineStyle(OverlayLineStyle::Dotted)
    ));
    assert_eq!(
        selected_style(cx, &view, id).line_style,
        OverlayLineStyle::Dotted
    );
    draw(cx);
    let dotted_dash = Some(Dash { on: 1.5, off: 3.0 });
    let lines = overlay_lines(&scene_for_test(cx, &view));
    assert!(!lines.is_empty());
    assert!(
        lines.iter().all(|(_, _, dash)| *dash == dotted_dash),
        "Dotted uses 1.5 on / 3 off dash in scene: {lines:?}"
    );
    let svg = snapshot(cx, &view, |view| {
        view.export_svg(&SvgExportOptions::default())
            .expect("scene already rendered")
    });
    assert!(
        svg.contains("stroke-dasharray"),
        "SVG export contains stroke-dasharray for Dotted"
    );

    // 鼠标真实点击布局中的 Dotted 按钮。
    assert!(apply(
        cx,
        &view,
        OverlayStyleEditorAction::SetLineStyle(OverlayLineStyle::Solid)
    ));
    draw(cx);
    click_control(
        cx,
        &view,
        OverlayStyleEditorAction::SetLineStyle(OverlayLineStyle::Dotted),
    );
    assert_eq!(
        selected_style(cx, &view, id).line_style,
        OverlayLineStyle::Dotted
    );
    let refreshed = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout().unwrap()
    });
    assert!(
        refreshed
            .control(OverlayStyleEditorAction::SetLineStyle(
                OverlayLineStyle::Dotted
            ))
            .unwrap()
            .active
    );
    assert!(
        !refreshed
            .control(OverlayStyleEditorAction::SetLineStyle(
                OverlayLineStyle::Solid
            ))
            .unwrap()
            .active
    );

    let custom = Color {
        r: 10,
        g: 20,
        b: 30,
        a: 128,
    };
    assert!(apply(
        cx,
        &view,
        OverlayStyleEditorAction::SetCustomColor(custom)
    ));
    assert_eq!(
        selected_style(cx, &view, id).color,
        OverlayColor::Custom(custom)
    );
    draw(cx);
    assert!(
        overlay_lines(&scene_for_test(cx, &view))
            .iter()
            .all(|(_, color, _)| *color == custom),
        "Custom color renders directly with alpha preserved"
    );
}

fn scene_for_test(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Arc<Scene> {
    snapshot(cx, view, |view| {
        view.scene_for_tests().expect("scene cached after draw")
    })
}

#[gpui::test]
fn set_selected_overlay_hex_color_covers_success_errors_locked_and_unselected(
    cx: &mut TestAppContext,
) {
    let (view, cx) = new_style_view(cx, Locale::ZhCn);
    let id = create_selected_rect(cx, &view);
    draw(cx);
    let events = install_listener(cx, &view);

    let ok = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_selected_overlay_hex_color("#FF000080", cx)
        })
    });
    assert_eq!(ok, Ok(true));
    let expected_color = OverlayColor::Custom(Color {
        r: 255,
        g: 0,
        b: 0,
        a: 128,
    });
    assert_eq!(selected_style(cx, &view, id).color, expected_color);
    let changed = take_events(&events);
    assert!(
        changed.iter().any(|event| matches!(
            event,
            ChartEvent::OverlaysChanged { overlays } if overlays.iter().any(|overlay| {
                overlay.id == id && overlay.style.color == expected_color
            })
        )),
        "hex color update emits OverlaysChanged: {changed:?}"
    );

    // 相同颜色重复设置是 no-op。
    assert_eq!(
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.set_selected_overlay_hex_color("#FF000080", cx)
            })
        }),
        Ok(false)
    );

    for invalid in ["red", "#123", ""] {
        let before_style = selected_style(cx, &view, id);
        let before_revision = snapshot(cx, &view, |view| view.state().revision());
        let result = cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.set_selected_overlay_hex_color(invalid, cx)
            })
        });
        assert_eq!(
            result,
            Err(HexColorError::InvalidFormat),
            "input {invalid:?}"
        );
        assert_eq!(selected_style(cx, &view, id), before_style);
        assert_eq!(
            snapshot(cx, &view, |view| view.state().revision()),
            before_revision,
            "invalid hex must not touch state revision"
        );
    }

    // 锁定对象拒绝修改。
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, cx| view.set_overlay_locked(id, true, cx)) })
    );
    assert_eq!(
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.set_selected_overlay_hex_color("#00FF00", cx)
            })
        }),
        Ok(false)
    );
    assert_eq!(selected_style(cx, &view, id).color, expected_color);
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, cx| view.set_overlay_locked(id, false, cx)) })
    );

    // 未选中对象返回 Ok(false)；此时 overlay 仍处于选中状态，用 Close 取消选中。
    assert!(apply(cx, &view, OverlayStyleEditorAction::Close));
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.set_selected_overlay_hex_color("#00FF00", cx)
            })
        }),
        Ok(false)
    );
}

#[gpui::test]
fn hex_input_keyboard_commit_error_backspace_escape_and_swallow_delete(cx: &mut TestAppContext) {
    let (view, cx) = new_style_view(cx, Locale::ZhCn);
    let id = create_selected_rect(cx, &view);
    draw(cx);
    assert_eq!(hex_state(cx, &view), None);

    // 点击 hex 框进入空缓冲输入态。
    click_hex_input(cx, &view);
    assert_eq!(hex_state(cx, &view), Some((String::new(), false)));

    // 单独验证 `#` 字符能通过 GPUI 模拟键盘进入输入缓冲。
    cx.simulate_keystrokes("#");
    assert_eq!(hex_state(cx, &view), Some(("#".to_owned(), false)));
    cx.simulate_keystrokes("escape");
    assert_eq!(hex_state(cx, &view), None);

    // 不带 `#` 的 6 位 hex 输入回车后自动补 `#` 并生效。
    click_hex_input(cx, &view);
    cx.simulate_input("00ff00");
    assert_eq!(hex_state(cx, &view), Some(("00ff00".to_owned(), false)));
    cx.simulate_keystrokes("enter");
    let green = OverlayColor::Custom(Color {
        r: 0,
        g: 255,
        b: 0,
        a: 255,
    });
    assert_eq!(selected_style(cx, &view, id).color, green);
    assert_eq!(hex_state(cx, &view), None);
    assert!(
        snapshot(cx, &view, |view| view
            .overlay_style_editor_layout()
            .is_some()),
        "successful commit keeps style panel open"
    );

    // 带 `#` 与 alpha 的 8 位输入同样一次成功。
    click_hex_input(cx, &view);
    cx.simulate_input("#11223380");
    cx.simulate_keystrokes("enter");
    let custom_alpha = OverlayColor::Custom(Color {
        r: 0x11,
        g: 0x22,
        b: 0x33,
        a: 0x80,
    });
    assert_eq!(selected_style(cx, &view, id).color, custom_alpha);
    assert_eq!(hex_state(cx, &view), None);

    // 合法字符但长度非法 -> Enter 解析失败置 error；Backspace 清除 error；非 hex 字符被过滤。
    click_hex_input(cx, &view);
    cx.simulate_input("123");
    cx.simulate_keystrokes("enter");
    assert_eq!(hex_state(cx, &view), Some(("123".to_owned(), true)));
    assert_eq!(
        selected_style(cx, &view, id).color,
        custom_alpha,
        "invalid hex must not change overlay color"
    );
    cx.simulate_keystrokes("backspace");
    assert_eq!(hex_state(cx, &view), Some(("12".to_owned(), false)));
    cx.simulate_input("zz");
    assert_eq!(hex_state(cx, &view), Some(("12".to_owned(), false)));
    cx.simulate_keystrokes("ctrl-1");
    assert_eq!(
        hex_state(cx, &view),
        Some(("12".to_owned(), false)),
        "modified keystrokes are not typed into the hex buffer"
    );
    cx.simulate_keystrokes("escape");
    assert_eq!(hex_state(cx, &view), None);
    assert_eq!(selected_style(cx, &view, id).color, custom_alpha);

    // 空缓冲 Enter 也报错，不修改样式。
    click_hex_input(cx, &view);
    cx.simulate_keystrokes("enter");
    assert_eq!(hex_state(cx, &view), Some((String::new(), true)));
    cx.simulate_keystrokes("escape");
    assert_eq!(hex_state(cx, &view), None);

    // 输入态激活期间 Delete 不删除 Overlay，方向键不平移视口，且输入态保留。
    click_hex_input(cx, &view);
    cx.simulate_input("ab");
    let count_before = snapshot(cx, &view, |view| view.overlays().len());
    let viewport_before = snapshot(cx, &view, |view| view.viewport());
    cx.simulate_keystrokes("delete");
    assert_eq!(
        snapshot(cx, &view, |view| view.overlays().len()),
        count_before,
        "Delete during hex input must not delete the overlay"
    );
    cx.simulate_keystrokes("left right");
    assert_eq!(
        snapshot(cx, &view, |view| view.viewport()),
        viewport_before,
        "arrow keys during hex input must not pan viewport"
    );
    assert_eq!(hex_state(cx, &view), Some(("ab".to_owned(), false)));
    cx.simulate_keystrokes("escape");
    assert_eq!(hex_state(cx, &view), None);
}

#[gpui::test]
fn hex_input_exits_on_other_controls_close_selection_change_and_ignores_locked_click(
    cx: &mut TestAppContext,
) {
    let (view, cx) = new_style_view(cx, Locale::ZhCn);
    let id = create_selected_rect(cx, &view);
    draw(cx);

    // 点击其它样式按钮退出输入态。
    click_hex_input(cx, &view);
    assert!(hex_state(cx, &view).is_some());
    click_control(cx, &view, OverlayStyleEditorAction::SetColor(3));
    assert_eq!(hex_state(cx, &view), None);
    assert_eq!(
        selected_style(cx, &view, id).color,
        OverlayColor::Palette(3)
    );

    // 点击 Close 退出输入态并取消选中、隐藏面板。
    click_hex_input(cx, &view);
    assert!(hex_state(cx, &view).is_some());
    click_control(cx, &view, OverlayStyleEditorAction::Close);
    assert_eq!(hex_state(cx, &view), None);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_hex_input_rect()),
        None
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()),
        None
    );
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);

    // 换选另一个 Overlay 时也不把旧输入态带到新对象。
    let second_id = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.create_overlay(
                OverlayKind::Rect,
                vec![point_at(120, 1206.0), point_at(155, 1220.0)],
                cx,
            )
            .unwrap()
        })
    });
    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.select_overlay(id, cx)) }));
    draw(cx);
    click_hex_input(cx, &view);
    assert!(hex_state(cx, &view).is_some());
    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.select_overlay(second_id, cx)) }));
    draw(cx);
    assert_eq!(
        hex_state(cx, &view),
        None,
        "changing selected overlay clears stale hex input buffer"
    );

    // 锁定 Overlay 点击 hex 框不进入输入态。
    assert!(cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_overlay_locked(second_id, true, cx))
    }));
    draw(cx);
    click_hex_input(cx, &view);
    assert_eq!(hex_state(cx, &view), None);
}

#[gpui::test]
fn hex_input_cleared_by_param_dialog_and_does_not_swallow_delete_after_close(
    cx: &mut TestAppContext,
) {
    let config = ChartConfig {
        overlay_style_editor: true,
        ..ChartConfig::default()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    create_selected_rect(cx, &view);
    draw(cx);

    click_hex_input(cx, &view);
    cx.simulate_input("123");
    cx.simulate_keystrokes("enter");
    assert_eq!(hex_state(cx, &view), Some(("123".to_owned(), true)));

    // 打开参数弹窗会隐藏样式面板，hex 输入态必须随之清理而不是被 param_dialog 分支绕过。
    let indicator_id = snapshot(cx, &view, |view| view.indicators().entries()[0].id());
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, cx| view.open_param_dialog(indicator_id, cx)) })
    );
    draw(cx);
    assert!(snapshot(cx, &view, |view| view
        .overlay_style_editor_layout()
        .is_none()));
    assert_eq!(
        hex_state(cx, &view),
        None,
        "param dialog hiding the panel must clear hex input state"
    );

    cx.update(|_, cx| view.update(cx, |view, cx| view.cancel_param_dialog(cx)));
    draw(cx);
    assert!(snapshot(cx, &view, |view| view
        .overlay_style_editor_layout()
        .is_some()));
    assert_eq!(
        hex_state(cx, &view),
        None,
        "closing param dialog must not resurrect stale hex error state"
    );

    // 残留输入态若复活会吞掉 Delete；正常流程下 Delete 应删除当前选中 Overlay。
    cx.simulate_keystrokes("delete");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlays().len()),
        0,
        "Delete after closing dialog removes selected overlay instead of being swallowed"
    );
}

#[gpui::test]
fn hex_input_cleared_by_small_window_and_does_not_revive_after_restore(cx: &mut TestAppContext) {
    let (view, cx) = new_style_view(cx, Locale::ZhCn);
    create_selected_rect(cx, &view);
    draw(cx);

    click_hex_input(cx, &view);
    cx.simulate_input("123");
    cx.simulate_keystrokes("enter");
    assert_eq!(hex_state(cx, &view), Some(("123".to_owned(), true)));

    // 高度不足面板最小高度（166 + 2×8 = 182）时面板隐藏，输入缓冲在 prepaint 更新 bounds 时清掉。
    cx.simulate_resize(size(px(900.0), px(170.0)));
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()),
        None
    );
    assert_eq!(hex_state(cx, &view), None);

    // 恢复窗口尺寸后旧错误输入态不得复活，Delete 直接作用于选中 Overlay。
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    assert!(snapshot(cx, &view, |view| view
        .overlay_style_editor_layout()
        .is_some()));
    assert_eq!(
        hex_state(cx, &view),
        None,
        "restoring window size must not revive cleared hex input buffer"
    );
    cx.simulate_keystrokes("delete");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlays().len()),
        0,
        "Delete after restoring panel removes selected overlay"
    );
}

fn click_group_button(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    group: OverlayToolGroup,
) {
    let rect = snapshot(cx, view, |view| {
        view.overlay_grouped_toolbar_layout()
            .expect("grouped toolbar layout visible")
            .button(OverlayGroupedToolbarEntry::Group(group))
            .unwrap_or_else(|| panic!("missing group toolbar button for {group:?}"))
            .rect
    });
    click_point(cx, rect_center(rect));
}

#[gpui::test]
fn hex_input_clears_when_toolbar_group_menu_opens(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        overlay_toolbar_groups: true,
        overlay_style_editor: true,
        locale: Locale::ZhCn,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    create_selected_rect(cx, &view);
    draw(cx);

    // 1) 真实点击顶部分组按钮：必须退出 hex 输入，Escape 一次即收起菜单而非只清 hex。
    click_hex_input(cx, &view);
    cx.simulate_input("12ab");
    assert_eq!(hex_state(cx, &view), Some(("12ab".to_owned(), false)));
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );

    click_group_button(cx, &view, OverlayToolGroup::Lines);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        Some(OverlayToolGroup::Lines),
        "clicking group button opens its menu"
    );
    assert_eq!(
        hex_state(cx, &view),
        None,
        "opening group menu clears uncommitted hex input"
    );
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None,
        "single Escape closes the group menu instead of being swallowed by hex input"
    );
    assert_eq!(hex_state(cx, &view), None);

    // 2) 公开 API toggle_overlay_tool_group 路径同样互斥。
    click_hex_input(cx, &view);
    cx.simulate_input("34cd");
    assert_eq!(hex_state(cx, &view), Some(("34cd".to_owned(), false)));
    assert!(cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.toggle_overlay_tool_group(OverlayToolGroup::Shapes, cx)
        })
    }));
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        Some(OverlayToolGroup::Shapes)
    );
    assert_eq!(hex_state(cx, &view), None);
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );

    // 3) 反向互斥：先打开分组菜单，再点击 hex 输入框 → 菜单关闭且进入空缓冲 hex 输入态。
    click_group_button(cx, &view, OverlayToolGroup::Levels);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        Some(OverlayToolGroup::Levels)
    );
    click_hex_input(cx, &view);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None,
        "clicking hex input closes the open group menu"
    );
    assert_eq!(hex_state(cx, &view), Some((String::new(), false)));
}

#[gpui::test]
fn hex_input_survives_removing_other_overlay_but_clears_when_selected_removed(
    cx: &mut TestAppContext,
) {
    let (view, cx) = new_style_view(cx, Locale::ZhCn);
    let a_id = create_selected_rect(cx, &view);
    let b_id = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.create_overlay(
                OverlayKind::Rect,
                vec![point_at(20, 1250.0), point_at(35, 1262.0)],
                cx,
            )
            .expect("second rect overlay")
        })
    });
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(a_id)
    );
    draw(cx);

    // 输入中删除未选中的 B：A 的 hex 缓冲应保留，且可继续输入后正常提交到 A。
    click_hex_input(cx, &view);
    cx.simulate_input("12");
    assert_eq!(hex_state(cx, &view), Some(("12".to_owned(), false)));

    let removal = cx.update(|_, cx| view.update(cx, |view, cx| view.remove_overlays(&[b_id], cx)));
    assert_eq!(removal.removed, vec![b_id]);
    draw(cx);
    assert_eq!(
        hex_state(cx, &view),
        Some(("12".to_owned(), false)),
        "removing an unselected overlay must not clear the selected overlay's hex buffer"
    );

    cx.simulate_input("ff00");
    assert_eq!(hex_state(cx, &view), Some(("12ff00".to_owned(), false)));
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(hex_state(cx, &view), None);
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(a_id)
    );
    assert_eq!(
        selected_style(cx, &view, a_id).color,
        OverlayColor::Custom(Color {
            r: 0x12,
            g: 0xff,
            b: 0x00,
            a: 255,
        })
    );

    // 输入中删除当前选中的 A：hex 输入态必须清理。
    click_hex_input(cx, &view);
    cx.simulate_input("12");
    assert_eq!(hex_state(cx, &view), Some(("12".to_owned(), false)));
    let removal = cx.update(|_, cx| view.update(cx, |view, cx| view.remove_overlays(&[a_id], cx)));
    assert_eq!(removal.removed, vec![a_id]);
    draw(cx);
    assert_eq!(
        hex_state(cx, &view),
        None,
        "removing the selected overlay clears hex input state"
    );
}
