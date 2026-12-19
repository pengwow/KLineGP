#![cfg(feature = "gpui-test-support")]
//! P39 分组 Overlay 工具栏 Tab 焦点闭环：Tab/Shift+Tab 在展开菜单内循环待确认
//! 高亮，图表包装层不丢焦点；验证提交、复位、修饰键隔离与真实键盘打开。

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

const SYMBOL: &str = "P39-TAB-CYCLE";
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
fn tab_and_shift_tab_cycle_highlight_without_leaving_chart_wrapper(cx: &mut TestAppContext) {
    let mut config = ChartConfig::single_pane();
    set_grouped(&mut config);
    config.overlay_style_editor = true;
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    let id = create_and_select_rect(cx, &view);
    draw(cx);
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::TrendLine), cx) && view.select_overlay(id, cx)
    })));
    draw(cx);
    let viewport = snapshot(cx, &view, |view| view.viewport());
    let style = snapshot(cx, &view, |view| view.overlay_style_editor_layout())
        .expect("style panel visible for selection");
    let events = install_listener(cx, &view);
    open_group(cx, &view, OverlayToolGroup::Shapes);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        Some(OverlayToolGroup::Shapes)
    );
    assert!(
        cx.debug_bounds("klinegp-chart-focus-ring").is_some(),
        "opening the menu returns focus to the chart wrapper"
    );
    assert!(take_events(&events).is_empty());

    let steps = [
        ("tab", 0_usize),
        ("tab", 1),
        ("shift-tab", 0),
        ("shift-tab", 5),
        ("tab", 0),
        ("tab", 1),
        ("end", 5),
        ("shift-tab", 4),
        ("home", 0),
        ("shift-tab", 5),
        ("tab", 0),
    ];
    for (key, expected) in steps {
        cx.simulate_keystrokes(key);
        draw(cx);
        let layout = grouped(cx, &view);
        let menu = layout
            .menu
            .as_ref()
            .expect("menu stays open during Tab cycling");
        assert_eq!(menu.group, OverlayToolGroup::Shapes);
        assert_eq!(menu.highlighted_index, Some(expected), "after {key}");
        assert!(menu.items.iter().all(|item| !item.active));
        assert!(
            cx.debug_bounds("klinegp-chart-focus-ring").is_some(),
            "Tab/Shift+Tab keep focus on the chart wrapper after {key}"
        );
        assert_eq!(
            snapshot(cx, &view, |view| view.active_overlay_tool()),
            Some(OverlayKind::TrendLine),
            "Tab cycling must not commit a tool after {key}"
        );
        assert_eq!(
            snapshot(cx, &view, |view| view.selected_overlay()),
            Some(id)
        );
        assert_eq!(
            snapshot(cx, &view, |view| view.overlay_style_editor_layout()).map(|l| l.rect),
            Some(style.rect),
            "style panel remains after {key}"
        );
        assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
        assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
        assert!(!snapshot(cx, &view, |view| view.is_light_theme()));
        assert!(
            take_events(&events).is_empty(),
            "Tab cycling emits no event after {key}"
        );
    }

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
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(
        cx.debug_bounds("klinegp-chart-focus-ring").is_some(),
        "Escape closing only the menu keeps wrapper focus"
    );
    assert!(take_events(&events).is_empty());

    // 菜单已关闭时没有 Tab 拦截：标准焦点遍历仍从包装层移到下一个控件。
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    assert!(
        cx.debug_bounds("klinegp-chart-focus-ring").is_none(),
        "focus traversal still works after the menu is closed"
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
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(take_events(&events).is_empty());
}

#[gpui::test]
fn tab_and_shift_tab_commit_highlighted_tools_with_enter_and_space(cx: &mut TestAppContext) {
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

    // Shift+Tab 从无高亮跳到末项，再反向回到首项；Enter 提交标签。
    open_group(cx, &view, OverlayToolGroup::Text);
    cx.simulate_keystrokes("shift-tab");
    draw(cx);
    let reverse = grouped(cx, &view);
    let menu = reverse.menu.as_ref().expect("Text menu open");
    assert_eq!(menu.highlighted_index, Some(1));
    assert_eq!(
        menu.items[1].action,
        OverlayToolbarAction::Tool(OverlayKind::SimpleTag)
    );
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert!(snapshot(cx, &view, |view| view.overlay_style_editor_layout()).is_some());
    assert!(take_events(&events).is_empty());
    cx.simulate_keystrokes("shift-tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    cx.simulate_keystrokes("tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(1)
    );
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::SimpleTag)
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
    assert!(take_events(&events).iter().any(|event| matches!(
        event,
        ChartEvent::OverlayToolChanged {
            tool: Some(OverlayKind::SimpleTag)
        }
    )));

    // 新开 Lines：Tab 从 None 到首项并正向循环到末项；Space 提交直线。
    open_group(cx, &view, OverlayToolGroup::Lines);
    for (key, expected) in [("tab", 0_usize), ("tab", 1), ("tab", 2)] {
        cx.simulate_keystrokes(key);
        draw(cx);
        let layout = grouped(cx, &view);
        let menu = layout.menu.as_ref().expect("Lines menu open");
        assert_eq!(menu.highlighted_index, Some(expected), "after {key}");
        assert_eq!(
            snapshot(cx, &view, |view| view.active_overlay_tool()),
            Some(OverlayKind::SimpleTag),
            "Tab only previews a tool"
        );
        assert!(take_events(&events).is_empty());
    }
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().items[2].action,
        OverlayToolbarAction::Tool(OverlayKind::StraightLine)
    );
    cx.simulate_keystrokes("space");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::StraightLine),
        "Space commits the Tab-highlighted tool"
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

    // Shift+Tab 从 None 反向到 Shapes 末项 Brush，Enter 提交。
    open_group(cx, &view, OverlayToolGroup::Shapes);
    cx.simulate_keystrokes("shift-tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(5)
    );
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().items[5].action,
        OverlayToolbarAction::Tool(OverlayKind::Brush)
    );
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::Brush)
    );
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(take_events(&events).iter().any(|event| matches!(
        event,
        ChartEvent::OverlayToolChanged {
            tool: Some(OverlayKind::Brush)
        }
    )));
}

#[gpui::test]
fn tab_navigation_ignores_modified_non_tab_keys_and_resets_on_menu_lifecycle(
    cx: &mut TestAppContext,
) {
    let mut config = ChartConfig::single_pane();
    set_grouped(&mut config);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.simulate_resize(size(px(600.0), px(520.0)));
    draw(cx);
    let events = install_listener(cx, &view);
    open_group(cx, &view, OverlayToolGroup::Shapes);

    // Shift 只允许用于 Tab；Shift/Control 加方向或 Home/End 不由菜单处理。
    for key in [
        "shift-down",
        "shift-up",
        "shift-home",
        "shift-end",
        "ctrl-tab",
    ] {
        cx.simulate_keystrokes(key);
        draw(cx);
        let layout = grouped(cx, &view);
        let menu = layout
            .menu
            .as_ref()
            .expect("modified non-menu key leaves menu open");
        assert_eq!(menu.highlighted_index, None, "menu ignores {key}");
        assert_eq!(menu.group, OverlayToolGroup::Shapes);
        assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
        assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
        // 菜单不处理这些键；后续核心快捷键仍可合法响应并发出事件。
        let _ = take_events(&events);
    }

    cx.simulate_keystrokes("tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    for key in ["shift-down", "shift-home", "ctrl-home", "ctrl-tab"] {
        cx.simulate_keystrokes(key);
        draw(cx);
        let layout = grouped(cx, &view);
        let menu = layout
            .menu
            .as_ref()
            .expect("modified key does not close menu via menu handler");
        assert_eq!(
            menu.highlighted_index,
            Some(0),
            "highlight unchanged by {key}"
        );
        // 核心快捷键可能消费带修饰键的 Home 等并发出状态事件，这里只验证菜单。
        let _ = take_events(&events);
    }

    // Escape 关闭后重开、同组收起再开、切换到另一组均不带旧 Tab 高亮。
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert_eq!(grouped(cx, &view).menu, None);
    open_group(cx, &view, OverlayToolGroup::Shapes);
    click_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Shapes),
    );
    assert_eq!(grouped(cx, &view).menu, None);
    open_group(cx, &view, OverlayToolGroup::Lines);
    cx.simulate_keystrokes("shift-tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(2)
    );

    // 活动窗口失焦收起菜单并清除高亮；重开从 None 开始。
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(grouped(cx, &view).menu, None);
    open_group(cx, &view, OverlayToolGroup::Shapes);
    cx.simulate_keystrokes("tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.close_overlay_tool_group(cx))));
    draw(cx);
    assert_eq!(grouped(cx, &view).menu, None);
    open_group(cx, &view, OverlayToolGroup::Shapes);
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
}

#[gpui::test]
fn real_keyboard_opens_menu_then_shift_tab_and_tab_cycle_and_commit(cx: &mut TestAppContext) {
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
    assert_eq!(
        a11y_focus_role_label(cx).map(|(role, _)| role),
        Some("Group".to_owned())
    );

    cx.simulate_keystrokes("shift-tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(5)
    );
    assert_eq!(
        a11y_focus_role_label(cx).map(|(role, _)| role),
        Some("Group".to_owned()),
        "Shift+Tab keeps real accessibility focus on the chart wrapper"
    );
    cx.simulate_keystrokes("tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::Rect)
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
