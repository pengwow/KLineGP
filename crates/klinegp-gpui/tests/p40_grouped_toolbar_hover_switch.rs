#![cfg(feature = "gpui-test-support")]
//! P40 分组 Overlay 工具栏悬停切换：仅在菜单已展开时，悬停其他分组按钮切换菜单
//! 并清除待确认高亮；菜单未开时悬停不展开，保持图表状态、焦点、事件与窄窗布局。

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

const SYMBOL: &str = "P40-HOVER-SWITCH";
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
    let neutral = toolbar_blank(cx, view);
    cx.simulate_mouse_move(neutral, None, Modifiers::none());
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
    let neutral = toolbar_blank(cx, view);
    cx.simulate_mouse_move(neutral, None, Modifiers::none());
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

fn toolbar_blank(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Point<Pixels> {
    let rect = snapshot(cx, view, |view| {
        view.overlay_grouped_toolbar_layout()
            .expect("grouped layout")
            .rect
    });
    screen_point(rect.right() - 5.0, rect.bottom() - 5.0)
}

fn entry_rect(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    entry: OverlayGroupedToolbarEntry,
) -> Rect {
    snapshot(cx, view, |view| {
        view.overlay_grouped_toolbar_layout()
            .expect("grouped layout")
            .button(entry)
            .unwrap_or_else(|| panic!("missing grouped toolbar entry {entry:?}"))
            .rect
    })
}

fn hover_entry(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    entry: OverlayGroupedToolbarEntry,
) {
    let at = rect_center(entry_rect(cx, view, entry));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
}

fn hover_point(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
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
fn hover_switches_only_open_menus_and_preserves_state_until_commit(cx: &mut TestAppContext) {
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
    assert!(cx.debug_bounds("klinegp-chart-focus-ring").is_some());
    assert!(take_events(&events).is_empty());

    cx.simulate_keystrokes("tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );

    // 已展开 Shapes 时移到 Lines：只切换菜单并清 P39 的待确认高亮。
    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines),
    );
    let lines = grouped(cx, &view);
    let menu = lines.menu.as_ref().expect("hover switches to Lines");
    assert_eq!(menu.group, OverlayToolGroup::Lines);
    assert_eq!(menu.highlighted_index, None);
    assert!(menu.items[0].active, "TrendLine stays the active tool");
    assert!(
        lines
            .button(OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines))
            .unwrap()
            .expanded
    );
    assert!(
        !lines
            .button(OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Shapes))
            .unwrap()
            .active
    );
    assert!(cx.debug_bounds("klinegp-chart-focus-ring").is_some());
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::TrendLine)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()).map(|l| l.rect),
        Some(style.rect)
    );
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(!snapshot(cx, &view, |view| view.is_light_theme()));
    assert!(take_events(&events).is_empty(), "hover switch is GPUI-only");

    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Text),
    );
    let text = grouped(cx, &view);
    let menu = text.menu.as_ref().expect("hover switches to Text");
    assert_eq!(menu.group, OverlayToolGroup::Text);
    assert_eq!(menu.highlighted_index, None);
    assert!(menu.items.iter().all(|item| !item.active));
    assert!(
        text.button(OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines))
            .unwrap()
            .active
    );
    assert!(
        !text
            .button(OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Text))
            .unwrap()
            .active
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::TrendLine)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()).map(|l| l.rect),
        Some(style.rect)
    );
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(cx.debug_bounds("klinegp-chart-focus-ring").is_some());
    assert!(take_events(&events).is_empty());

    // 悬停直接动作按钮不打开/切换菜单；重新移到 Shapes 分组只切换菜单。
    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::DeleteSelected),
    );
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().group,
        OverlayToolGroup::Text
    );
    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Shapes),
    );
    let shapes = grouped(cx, &view);
    assert_eq!(
        shapes.menu.as_ref().unwrap().group,
        OverlayToolGroup::Shapes
    );
    assert_eq!(shapes.menu.as_ref().unwrap().highlighted_index, None);
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert!(take_events(&events).is_empty());

    // 悬停切换后的菜单仍可正常鼠标提交，沿用统一 SetOverlayTool 语义。
    click_menu_action(
        cx,
        &view,
        OverlayToolbarAction::Tool(OverlayKind::Fibonacci),
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::Fibonacci)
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
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    let committed = take_events(&events);
    assert!(committed.iter().any(|event| matches!(
        event,
        ChartEvent::OverlayToolChanged {
            tool: Some(OverlayKind::Fibonacci)
        }
    )));
    assert!(cx.debug_bounds("klinegp-chart-focus-ring").is_some());

    // 菜单已关闭：悬停分组按钮不会自动展开或改变工具/选择。
    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines),
    );
    let closed = grouped(cx, &view);
    assert_eq!(closed.menu, None);
    assert!(
        !closed
            .button(OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines))
            .unwrap()
            .expanded
    );
    assert!(
        closed
            .button(OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Shapes))
            .unwrap()
            .active
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::Fibonacci)
    );
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(take_events(&events).is_empty());
}

#[gpui::test]
fn hover_switch_clears_highlight_and_works_in_narrow_wrapped_toolbar(cx: &mut TestAppContext) {
    let mut config = ChartConfig::single_pane();
    set_grouped(&mut config);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.simulate_resize(size(px(300.0), px(520.0)));
    draw(cx);
    let viewport = snapshot(cx, &view, |view| view.viewport());
    let events = install_listener(cx, &view);
    open_group(cx, &view, OverlayToolGroup::Shapes);
    let opened = grouped(cx, &view);
    assert_eq!(opened.row_count(), 2);
    assert_eq!(opened.rect.height, 60.0);
    let menu = opened.menu.as_ref().expect("Shapes open");
    assert_eq!(menu.rect.top(), 60.0);
    assert_eq!(menu.rect.left(), 180.0);

    cx.simulate_keystrokes("tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    // 换组清空 P38/P39 的待确认高亮，菜单仍紧贴两行工具栏下方。
    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines),
    );
    let lines = grouped(cx, &view);
    let menu = lines.menu.as_ref().expect("hover switches to Lines");
    assert_eq!(menu.group, OverlayToolGroup::Lines);
    assert_eq!(menu.highlighted_index, None);
    assert_eq!(menu.rect.top(), 60.0);
    assert_eq!(menu.rect.left(), 60.0);
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 0);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(take_events(&events).is_empty());

    cx.simulate_keystrokes("tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    // 同一分组按钮内移动不清空已有高亮；要移入该按钮才触发 on_mouse_move。
    let rect = entry_rect(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines),
    );
    hover_point(
        cx,
        screen_point(rect.left() + 8.0, rect.top() + rect.height / 2.0),
    );
    let same = grouped(cx, &view);
    assert_eq!(same.menu.as_ref().unwrap().group, OverlayToolGroup::Lines);
    assert_eq!(same.menu.as_ref().unwrap().highlighted_index, Some(0));
    assert!(take_events(&events).is_empty());

    // 移到 Levels 切换并清空高亮；Escape 关闭后悬停不会重新打开。
    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Levels),
    );
    let levels = grouped(cx, &view);
    let menu = levels.menu.as_ref().expect("hover switches to Levels");
    assert_eq!(menu.group, OverlayToolGroup::Levels);
    assert_eq!(menu.highlighted_index, None);
    assert_eq!(menu.items.len(), 7);
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert_eq!(grouped(cx, &view).menu, None);
    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Shapes),
    );
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
    assert!(take_events(&events).is_empty());

    // 重开从 None 开始；失焦回调清除菜单，再开仍从 None 起步。
    open_group(cx, &view, OverlayToolGroup::Shapes);
    cx.simulate_keystrokes("tab");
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
    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Text),
    );
    let switched = grouped(cx, &view);
    let menu = switched
        .menu
        .as_ref()
        .expect("hover switch works after blur/reopen");
    assert_eq!(menu.group, OverlayToolGroup::Text);
    assert_eq!(menu.highlighted_index, None);
    assert_eq!(menu.rect.top(), 60.0);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(take_events(&events).is_empty());
}

#[gpui::test]
fn keyboard_open_then_hover_switch_preserves_wrapper_focus_for_commit(cx: &mut TestAppContext) {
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
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().group,
        OverlayToolGroup::Shapes
    );
    cx.simulate_keystrokes("shift-tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(5)
    );
    assert_eq!(
        a11y_focus_role_label(cx).map(|(role, _)| role),
        Some("Group".to_owned())
    );

    // 真实键盘打开且有高亮时，鼠标悬停其他分组清高亮但焦点不转移。
    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines),
    );
    let switched = grouped(cx, &view);
    let menu = switched.menu.as_ref().expect("hover switches to Lines");
    assert_eq!(menu.group, OverlayToolGroup::Lines);
    assert_eq!(menu.highlighted_index, None);
    assert_eq!(
        a11y_focus_role_label(cx).map(|(role, _)| role),
        Some("Group".to_owned())
    );
    assert!(cx.debug_bounds("klinegp-chart-focus-ring").is_some());
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);

    // 焦点仍是包装层，Shift+Tab 从 None 反向到 Lines 末项 StraightLine，Enter 提交。
    cx.simulate_keystrokes("shift-tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(2)
    );
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::StraightLine)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(
        a11y_focus_role_label(cx).map(|(role, _)| role),
        Some("Group".to_owned())
    );
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 0);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
}

#[gpui::test]
fn hover_open_then_click_pins_menu_and_second_click_closes(cx: &mut TestAppContext) {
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
    let events = install_listener(cx, &view);
    open_group(cx, &view, OverlayToolGroup::Shapes);
    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines),
    );
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().group,
        OverlayToolGroup::Lines
    );
    cx.simulate_keystrokes("tab");
    draw(cx);
    assert_eq!(
        grouped(cx, &view).menu.as_ref().unwrap().highlighted_index,
        Some(0)
    );
    assert!(take_events(&events).is_empty());

    // 悬停已切到 Lines 后首次点击 Lines：固定为正常展开，清待确认高亮，不立刻关闭。
    click_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines),
    );
    let pinned = grouped(cx, &view);
    let menu = pinned
        .menu
        .as_ref()
        .expect("first click pins the hover-opened menu");
    assert_eq!(menu.group, OverlayToolGroup::Lines);
    assert_eq!(menu.highlighted_index, None);
    assert!(
        pinned
            .button(OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines))
            .unwrap()
            .expanded
    );
    assert!(cx.debug_bounds("klinegp-chart-focus-ring").is_some());
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        Some(OverlayToolGroup::Lines)
    );
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 0);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(take_events(&events).is_empty());

    // 已固定的菜单再次点击同一分组才收起；之后悬停仍不会在关闭状态自动展开。
    click_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines),
    );
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    hover_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Text),
    );
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(take_events(&events).is_empty());
}
