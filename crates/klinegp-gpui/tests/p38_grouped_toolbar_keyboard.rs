#![cfg(feature = "gpui-test-support")]
//! P38 分组 Overlay 工具栏键盘导航：方向/Home/End 高亮、Enter/Space 提交、
//! Escape/切换/重开/blur 复位，以及真实键盘聚焦分组按钮后打开菜单。

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
    size,
};
use klinegp_core::{Bar, DataPoint, OverlayId, OverlayKind, Period, Rect, Series, SymbolId, Theme};
use klinegp_gpui::{
    ChartConfig, ChartEvent, ChartEventListener, KLineChartView, OverlayGroupedToolbarEntry,
    OverlayGroupedToolbarLayout, OverlayToolGroup, OverlayToolbarAction,
};

const SYMBOL: &str = "P38-KEYBOARD";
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

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

/// GPUI 的 `simulate_keystrokes` 只派发 KeyDown；按钮的内建激活逻辑在 KeyUp 上合成 ClickEvent。
fn release_key(cx: &mut VisualTestContext, key: &'static str) {
    let keystroke = gpui::Keystroke::parse(key).expect("valid keystroke");
    cx.update(|window, cx| {
        let _ = window.dispatch_event(
            gpui::PlatformInput::KeyUp(gpui::KeyUpEvent { keystroke }),
            cx,
        );
    });
    cx.run_until_parked();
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

fn snapshot<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn grouped(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> OverlayGroupedToolbarLayout {
    snapshot(cx, view, |view| {
        view.overlay_grouped_toolbar_layout()
            .expect("grouped toolbar layout with rendered bounds")
    })
}

fn set_grouped(config: &mut ChartConfig) {
    config.overlay_toolbar = true;
    config.overlay_toolbar_groups = true;
}

fn click_entry(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    entry: OverlayGroupedToolbarEntry,
) {
    // 先把指针移开，确保再次点击同一坐标时仍会刷新命中测试的悬停状态。
    cx.simulate_mouse_move(screen_point(590.0, 15.0), None, Modifiers::none());
    draw(cx);
    let rect = snapshot(cx, view, |view| {
        view.overlay_grouped_toolbar_layout()
            .expect("grouped layout")
            .button(entry)
            .unwrap_or_else(|| panic!("missing grouped toolbar entry {entry:?}"))
            .rect
    });
    click_point(cx, rect_center(rect));
}

fn open_group(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    group: OverlayToolGroup,
) -> OverlayGroupedToolbarLayout {
    click_entry(cx, view, OverlayGroupedToolbarEntry::Group(group));
    let layout = grouped(cx, view);
    let menu = layout.menu.as_ref().expect("menu must be open");
    assert_eq!(menu.group, group);
    assert_eq!(menu.highlighted_index, None, "fresh menu has no highlight");
    layout
}

fn click_menu_action(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    action: OverlayToolbarAction,
) {
    cx.simulate_mouse_move(screen_point(590.0, 15.0), None, Modifiers::none());
    draw(cx);
    let rect = snapshot(cx, view, |view| {
        view.overlay_grouped_toolbar_layout()
            .expect("grouped layout")
            .menu
            .expect("menu must be open")
            .items
            .into_iter()
            .find(|item| item.action == action)
            .unwrap_or_else(|| panic!("missing menu item {action:?}"))
            .rect
    });
    click_point(cx, rect_center(rect));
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

fn create_and_select_rect(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> OverlayId {
    let point = |index: usize, price: f64| DataPoint {
        time_ms: BASE_TS as f64 + index as f64 * STEP as f64,
        price,
    };
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            let id = view
                .create_overlay(
                    OverlayKind::Rect,
                    vec![point(110, 1204.0), point(145, 1218.0)],
                    cx,
                )
                .expect("valid Rect overlay");
            assert!(view.select_overlay(id, cx));
            id
        })
    })
}

fn a11y_focus_role_label(cx: &mut VisualTestContext) -> Option<(String, String)> {
    let raw = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .expect("accessibility must be activated before reading the debug tree");
    let tree: serde_json::Value =
        serde_json::from_str(&raw).expect("GPUI debug a11y tree is valid JSON");
    let focus_id = tree.get("gpui_focus")?.as_str()?;
    let aria = tree.get("nodes")?.get(focus_id)?.get("aria")?;
    Some((
        aria.get("role")?.as_str()?.to_owned(),
        aria.get("label")?.as_str()?.to_owned(),
    ))
}

#[gpui::test]
fn arrow_home_end_move_highlight_without_committing_or_mutating_chart_state(
    cx: &mut TestAppContext,
) {
    let mut config = ChartConfig::single_pane();
    set_grouped(&mut config);
    config.overlay_style_editor = true;
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    let id = create_and_select_rect(cx, &view);
    draw(cx);
    // 程序化组合“活动工具 + 选中对象”，区别于常规互斥状态。
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::TrendLine), cx) && view.select_overlay(id, cx)
    })));
    draw(cx);
    let viewport = snapshot(cx, &view, |view| view.viewport());
    let style = snapshot(cx, &view, |view| view.overlay_style_editor_layout())
        .expect("style panel visible for selection");
    let events = install_listener(cx, &view);
    let opened = open_group(cx, &view, OverlayToolGroup::Shapes);
    let menu = opened.menu.as_ref().expect("Shapes menu");
    assert_eq!(menu.items.len(), OverlayToolGroup::Shapes.tools().len());
    assert!(menu.items.iter().all(|item| !item.active));
    assert!(
        take_events(&events).is_empty(),
        "opening a menu emits no ChartEvent"
    );

    let steps = [
        ("down", 0_usize),
        ("down", 1),
        ("down", 2),
        ("up", 1),
        ("up", 0),
        ("up", 5),
        ("down", 0),
        ("end", 5),
        ("home", 0),
        ("up", 5),
    ];
    for (key, expected) in steps {
        cx.simulate_keystrokes(key);
        draw(cx);
        let layout = grouped(cx, &view);
        let menu = layout
            .menu
            .as_ref()
            .expect("menu stays open while navigating");
        assert_eq!(menu.highlighted_index, Some(expected), "after {key}");
        assert_eq!(menu.group, OverlayToolGroup::Shapes);
        assert!(menu.items.iter().all(|item| !item.active));
        assert_eq!(
            snapshot(cx, &view, |view| view.active_overlay_tool()),
            Some(OverlayKind::TrendLine),
            "highlight is not active tool after {key}"
        );
        assert_eq!(
            snapshot(cx, &view, |view| view.selected_overlay()),
            Some(id),
            "highlight does not clear selection after {key}"
        );
        assert_eq!(
            snapshot(cx, &view, |view| view.overlay_style_editor_layout()).map(|l| l.rect),
            Some(style.rect),
            "style panel stays visible after {key}"
        );
        assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
        assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
        assert!(!snapshot(cx, &view, |view| view.is_light_theme()));
        assert!(
            take_events(&events).is_empty(),
            "moving highlight emits no ChartEvent after {key}"
        );
    }

    // 带修饰键的下方向键不由菜单处理，菜单与高亮保持不变。
    cx.simulate_keystrokes("ctrl-down");
    draw(cx);
    let modified = grouped(cx, &view);
    let menu = modified
        .menu
        .as_ref()
        .expect("modified arrow leaves menu open");
    assert_eq!(menu.highlighted_index, Some(5));
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::TrendLine)
    );
    let _ = take_events(&events);

    // Escape 仅收起菜单，不清选择/工具/样式，也不改视口。
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::TrendLine)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()).map(|l| l.rect),
        Some(style.rect)
    );
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(take_events(&events).is_empty());
}

#[gpui::test]
fn enter_and_space_commit_highlighted_tool_and_reset_transient_state(cx: &mut TestAppContext) {
    let mut config = ChartConfig::single_pane();
    set_grouped(&mut config);
    config.overlay_style_editor = true;
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(600.0), px(520.0)));
    draw(cx);
    let id = create_and_select_rect(cx, &view);
    draw(cx);
    let viewport = snapshot(cx, &view, |view| view.viewport());
    let events = install_listener(cx, &view);
    open_group(cx, &view, OverlayToolGroup::Text);
    assert!(snapshot(cx, &view, |view| view.overlay_style_editor_layout()).is_some());

    // 尚无高亮时 Enter/Space 不提交任何工具，菜单保持打开。
    for key in ["enter", "space"] {
        cx.simulate_keystrokes(key);
        draw(cx);
        let layout = grouped(cx, &view);
        let menu = layout
            .menu
            .as_ref()
            .expect("no-highlight key keeps menu open");
        assert_eq!(
            menu.highlighted_index, None,
            "{key} must not invent a highlight"
        );
        assert_eq!(menu.group, OverlayToolGroup::Text);
        assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
        assert_eq!(
            snapshot(cx, &view, |view| view.selected_overlay()),
            Some(id)
        );
        assert!(snapshot(cx, &view, |view| view.overlay_style_editor_layout()).is_some());
        assert!(
            take_events(&events).is_empty(),
            "{key} with no highlight is a no-op"
        );
    }

    cx.simulate_keystrokes("down");
    draw(cx);
    let highlighted = grouped(cx, &view);
    assert_eq!(
        highlighted.menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    assert_eq!(
        highlighted.menu.as_ref().unwrap().items[0].action,
        OverlayToolbarAction::Tool(OverlayKind::SimpleAnnotation)
    );
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
    assert!(snapshot(cx, &view, |view| view.overlay_style_editor_layout()).is_some());
    assert!(take_events(&events).is_empty());

    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::SimpleAnnotation),
        "Enter commits highlighted Text tool"
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()),
        None
    );
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.overlays()[0].id), id);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    let entered = take_events(&events);
    assert!(entered.iter().any(|event| matches!(
        event,
        ChartEvent::OverlayToolChanged {
            tool: Some(OverlayKind::SimpleAnnotation)
        }
    )));

    // 重新打开另一组：高亮从 None 开始；Up 首击跳到最后一项，Space 提交。
    let reopened = open_group(cx, &view, OverlayToolGroup::Lines);
    assert_eq!(reopened.menu.as_ref().unwrap().highlighted_index, None);
    cx.simulate_keystrokes("up");
    draw(cx);
    let moved = grouped(cx, &view);
    let menu = moved.menu.as_ref().expect("Lines menu open");
    assert_eq!(menu.highlighted_index, Some(2));
    assert_eq!(
        menu.items[2].action,
        OverlayToolbarAction::Tool(OverlayKind::StraightLine)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::SimpleAnnotation),
        "moving highlight does not replace current tool"
    );
    cx.simulate_keystrokes("space");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::StraightLine),
        "Space commits highlighted Lines tool"
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(take_events(&events).iter().any(|event| matches!(
        event,
        ChartEvent::OverlayToolChanged {
            tool: Some(OverlayKind::StraightLine)
        }
    )));
}

#[gpui::test]
fn highlight_resets_on_reopen_switch_escape_close_and_blur(cx: &mut TestAppContext) {
    let mut config = ChartConfig::single_pane();
    set_grouped(&mut config);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    // 失焦回调需要活动窗口才会收到非空焦点路径。
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.simulate_resize(size(px(600.0), px(520.0)));
    draw(cx);

    open_group(cx, &view, OverlayToolGroup::Shapes);
    cx.simulate_keystrokes("down");
    cx.simulate_keystrokes("down");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(1)
    );
    // 同组再次点击只收起，再开新菜单不带旧高亮。
    click_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Shapes),
    );
    assert_eq!(grouped(cx, &view).menu, None);
    open_group(cx, &view, OverlayToolGroup::Shapes);

    cx.simulate_keystrokes("down");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    // 切到另一个分组：旧高亮不迁移，新菜单从 None 开始。
    open_group(cx, &view, OverlayToolGroup::Lines);
    cx.simulate_keystrokes("down");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);

    // 经公开关闭 API 收起后再打开，同样从 None 开始。
    open_group(cx, &view, OverlayToolGroup::Levels);
    cx.simulate_keystrokes("end");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(6)
    );
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.close_overlay_tool_group(cx))));
    draw(cx);
    assert_eq!(grouped(cx, &view).menu, None);
    open_group(cx, &view, OverlayToolGroup::Levels);

    // 窗口失焦会收起菜单并清除高亮；重新打开时不残留。
    cx.simulate_keystrokes("down");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(grouped(cx, &view).menu, None);
    open_group(cx, &view, OverlayToolGroup::Lines);
    cx.simulate_keystrokes("down");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    // 程序化 toggle 收起并重开也复位。
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| {
        view.toggle_overlay_tool_group(OverlayToolGroup::Lines, cx)
    })));
    draw(cx);
    assert_eq!(grouped(cx, &view).menu, None);
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| {
        view.toggle_overlay_tool_group(OverlayToolGroup::Lines, cx)
    })));
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        None
    );
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
}

#[gpui::test]
fn real_keyboard_focus_opens_group_button_and_commits_with_keyboard(cx: &mut TestAppContext) {
    let mut config = ChartConfig::single_pane();
    set_grouped(&mut config);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(600.0), px(520.0)));
    draw(cx);
    let viewport = snapshot(cx, &view, |view| view.viewport());
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.simulate_accessibility_activation();
    draw(cx);
    let mut visited = Vec::new();
    let mut reached_shapes = false;
    for _ in 0..32 {
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        if let Some((role, label)) = a11y_focus_role_label(cx) {
            visited.push(format!("{role}:{label}"));
            if role == "Button" && label == "形态" {
                reached_shapes = true;
                break;
            }
        }
    }
    assert!(reached_shapes, "Tab must reach Shapes; visited={visited:?}");

    // 真实按钮的内建 Space 激活在 KeyUp 合成 ClickEvent，随后处理器把焦点还给图表。
    cx.simulate_keystrokes("space");
    release_key(cx, "space");
    draw(cx);
    let opened = grouped(cx, &view);
    let menu = opened
        .menu
        .as_ref()
        .expect("Space opens focused Shapes button");
    assert_eq!(menu.group, OverlayToolGroup::Shapes);
    assert_eq!(menu.highlighted_index, None);
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);

    cx.simulate_keystrokes("down");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::Rect),
        "Down then Enter selects first Shapes tool"
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 0);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
}

#[gpui::test]
fn active_window_mouse_menu_selection_returns_focus_for_keyboard_panning(cx: &mut TestAppContext) {
    let mut config = ChartConfig::single_pane();
    set_grouped(&mut config);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.simulate_resize(size(px(600.0), px(520.0)));
    draw(cx);
    let viewport = snapshot(cx, &view, |view| view.viewport());
    open_group(cx, &view, OverlayToolGroup::Lines);
    click_menu_action(
        cx,
        &view,
        OverlayToolbarAction::Tool(OverlayKind::StraightLine),
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::StraightLine),
        "mouse menu click in an active window still commits its action"
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);

    // 临时菜单项已从树中移除；焦点应回到图表包装层，Home 能立即平移。
    cx.simulate_keystrokes("home");
    draw(cx);
    let panned = snapshot(cx, &view, |view| view.viewport());
    assert!(
        panned.right < viewport.right,
        "after mouse menu selection, chart focus consumes Home for panning"
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::StraightLine),
        "panning keeps the selected tool"
    );
}
