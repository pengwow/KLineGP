#![cfg(feature = "gpui-test-support")]
//! P37 分组 Overlay 工具栏：四组覆盖全部工具、真实菜单点击、收起、锁定/删除与窄窗布局。

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
    size,
};
use klinegp_core::{
    Bar, DataPoint, Locale, OverlayId, OverlayKind, Period, Rect, Series, SymbolId, Theme,
};
use klinegp_gpui::{
    ChartConfig, ChartEvent, ChartEventListener, KLineChartView, OVERLAY_TOOLBAR_BUTTON_WIDTH,
    OVERLAY_TOOLBAR_GROUP_MENU_WIDTH, OVERLAY_TOOLBAR_HEIGHT, OverlayGroupedToolbarEntry,
    OverlayGroupedToolbarLayout, OverlayToolGroup, OverlayToolbarAction,
};

const SYMBOL: &str = "P37-GROUPS";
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

fn set_grouped(config: &mut ChartConfig, theme_toggle: bool) {
    config.overlay_toolbar = true;
    config.overlay_toolbar_groups = true;
    config.theme_toggle = theme_toggle;
}

fn click_entry(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    entry: OverlayGroupedToolbarEntry,
) {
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
    assert_eq!(layout.menu.as_ref().map(|menu| menu.group), Some(group));
    layout
}

fn click_menu_action(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    action: OverlayToolbarAction,
) {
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

#[gpui::test]
fn grouped_toolbar_folds_all_tools_and_real_menu_clicks_drive_tools_select_and_theme(
    cx: &mut TestAppContext,
) {
    let mut config = ChartConfig::single_pane();
    set_grouped(&mut config, true);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(600.0), px(520.0)));
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_toolbar_layout()),
        None,
        "grouped mode does not expose the stale flat layout"
    );
    let layout = grouped(cx, &view);
    assert_eq!(layout.buttons.len(), 8, "seven default entries plus Theme");
    assert_eq!(
        layout.row_count(),
        1,
        "600 px fits all eight grouped entries"
    );
    assert_eq!(layout.rect.height, OVERLAY_TOOLBAR_HEIGHT);
    assert_eq!(
        (layout.rect.left(), layout.rect.top(), layout.rect.width),
        (0.0, 0.0, 600.0)
    );
    let labels: Vec<&'static str> = layout.buttons.iter().map(|button| button.label).collect();
    assert_eq!(
        labels,
        vec![
            "选择",
            "线条",
            "水平垂直",
            "形态",
            "文本",
            "删除",
            "锁定",
            "主题"
        ]
    );
    let entries: Vec<OverlayGroupedToolbarEntry> =
        layout.buttons.iter().map(|button| button.entry).collect();
    assert_eq!(
        entries,
        vec![
            OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::Select),
            OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines),
            OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Levels),
            OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Shapes),
            OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Text),
            OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::DeleteSelected),
            OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::ToggleSelectedLocked),
            OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::ToggleTheme),
        ]
    );
    assert!(
        layout
            .button(OverlayGroupedToolbarEntry::Action(
                OverlayToolbarAction::Select
            ))
            .unwrap()
            .active
    );
    assert!(
        !layout
            .button(OverlayGroupedToolbarEntry::Action(
                OverlayToolbarAction::DeleteSelected
            ))
            .unwrap()
            .enabled
    );
    assert!(
        !layout
            .button(OverlayGroupedToolbarEntry::Action(
                OverlayToolbarAction::ToggleSelectedLocked
            ))
            .unwrap()
            .enabled
    );
    assert_eq!(layout.menu, None);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    for (index, button) in layout.buttons.iter().enumerate() {
        assert_eq!(
            (
                button.rect.left(),
                button.rect.top(),
                button.rect.width,
                button.rect.height
            ),
            (
                index as f64 * OVERLAY_TOOLBAR_BUTTON_WIDTH,
                0.0,
                OVERLAY_TOOLBAR_BUTTON_WIDTH,
                OVERLAY_TOOLBAR_HEIGHT
            )
        );
    }
    let actual_entry = cx
        .debug_bounds("overlay-toolbar-entry-1")
        .expect("group button rendered");
    assert_eq!(actual_entry.origin.x.to_f64(), 60.0);
    assert_eq!(actual_entry.origin.y.to_f64(), 0.0);
    assert_eq!(actual_entry.size.width.to_f64(), 60.0);
    assert_eq!(actual_entry.size.height.to_f64(), 30.0);

    // 四组合计恰好覆盖全部 18 种工具，无遗漏、无重复。
    let groups: Vec<OverlayToolGroup> = layout
        .buttons
        .iter()
        .filter_map(|button| match button.entry {
            OverlayGroupedToolbarEntry::Group(group) => Some(group),
            _ => None,
        })
        .collect();
    assert_eq!(groups, OverlayToolGroup::ALL);
    let mut listed = Vec::new();
    for group in groups {
        let tools = group.tools();
        assert!(!tools.is_empty(), "{group:?} has tools");
        let actions: Vec<OverlayToolbarAction> = group.menu_actions().collect();
        assert_eq!(actions.len(), tools.len());
        for (tool, action) in tools.iter().zip(actions) {
            assert!(group.contains_tool(*tool));
            assert_eq!(action, OverlayToolbarAction::Tool(*tool));
            listed.push(*tool);
        }
    }
    assert_eq!(listed.len(), OverlayKind::ALL.len());
    let unique: HashSet<OverlayKind> = listed.iter().copied().collect();
    assert_eq!(unique.len(), OverlayKind::ALL.len());
    assert!(OverlayKind::ALL.iter().all(|kind| unique.contains(kind)));

    let viewport = snapshot(cx, &view, |view| view.viewport());
    let events = install_listener(cx, &view);
    let first_group = OverlayToolGroup::Lines;
    let opened = open_group(cx, &view, first_group);
    let menu = opened.menu.as_ref().expect("opened menu");
    assert_eq!(menu.rect.top(), OVERLAY_TOOLBAR_HEIGHT);
    assert_eq!(menu.rect.left(), 60.0);
    assert_eq!(
        (menu.rect.width, menu.rect.height),
        (
            OVERLAY_TOOLBAR_GROUP_MENU_WIDTH,
            3.0 * OVERLAY_TOOLBAR_HEIGHT
        )
    );
    assert_eq!(menu.items.len(), first_group.tools().len());
    for (item, tool) in menu.items.iter().zip(first_group.tools()) {
        assert_eq!(item.action, OverlayToolbarAction::Tool(*tool));
        assert_eq!(
            item.label,
            OverlayToolbarAction::Tool(*tool).label_for(Locale::ZhCn)
        );
        assert!(item.enabled);
        assert!(!item.active);
    }
    assert!(
        opened
            .button(OverlayGroupedToolbarEntry::Group(first_group))
            .unwrap()
            .expanded
    );
    let actual_menu = cx
        .debug_bounds("klinegp-overlay-group-menu")
        .expect("menu rendered");
    assert_eq!(
        (actual_menu.origin.x.to_f64(), actual_menu.origin.y.to_f64()),
        (menu.rect.left(), menu.rect.top())
    );
    assert_eq!(
        (
            actual_menu.size.width.to_f64(),
            actual_menu.size.height.to_f64()
        ),
        (menu.rect.width, menu.rect.height)
    );
    let actual_item = cx
        .debug_bounds("overlay-group-item-1")
        .expect("menu item rendered");
    assert_eq!(
        (
            actual_item.origin.x.to_f64(),
            actual_item.origin.y.to_f64(),
            actual_item.size.width.to_f64(),
            actual_item.size.height.to_f64()
        ),
        (
            menu.items[1].rect.left(),
            menu.items[1].rect.top(),
            menu.items[1].rect.width,
            menu.items[1].rect.height
        )
    );
    assert!(
        take_events(&events).is_empty(),
        "opening a menu is GPUI-only and emits no ChartEvent"
    );
    // 同组再次点击只收起菜单，不影响选择/工具/视口。
    click_entry(cx, &view, OverlayGroupedToolbarEntry::Group(first_group));
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(grouped(cx, &view).menu, None);
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);

    // 逐组展开，真实点击每个菜单项：18 种工具全部可达，点击后菜单收起且该组高亮。
    for group in OverlayToolGroup::ALL {
        for tool in group.tools() {
            if snapshot(cx, &view, |view| view.expanded_overlay_tool_group()) != Some(group) {
                let opened = open_group(cx, &view, group);
                assert_eq!(
                    opened.menu.as_ref().unwrap().items.len(),
                    group.tools().len()
                );
            }
            click_menu_action(cx, &view, OverlayToolbarAction::Tool(*tool));
            assert_eq!(
                snapshot(cx, &view, |view| view.active_overlay_tool()),
                Some(*tool),
                "{tool:?} selected via menu"
            );
            assert_eq!(
                snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
                None
            );
            let refreshed = grouped(cx, &view);
            assert_eq!(refreshed.menu, None);
            for entry in &refreshed.buttons {
                match entry.entry {
                    OverlayGroupedToolbarEntry::Group(candidate) => {
                        assert_eq!(
                            entry.active,
                            candidate == group,
                            "{candidate:?} highlight for {tool:?}"
                        );
                        assert!(!entry.expanded);
                    }
                    OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::Select) => {
                        assert!(!entry.active)
                    }
                    _ => {}
                }
            }
            assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
        }
    }
    let events_after_tools = take_events(&events);
    assert!(events_after_tools.iter().any(|event| matches!(event, ChartEvent::OverlayToolChanged { tool: Some(tool) } if *tool == *OverlayToolGroup::Text.tools().last().unwrap())));

    // 顶层选择与主题直接动作仍走同一套工具栏语义。
    click_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::Select),
    );
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
    assert!(!snapshot(cx, &view, |view| view.is_light_theme()));
    click_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::ToggleTheme),
    );
    assert!(snapshot(cx, &view, |view| view.is_light_theme()));
    let themed = grouped(cx, &view);
    assert!(
        themed
            .button(OverlayGroupedToolbarEntry::Action(
                OverlayToolbarAction::ToggleTheme
            ))
            .unwrap()
            .active
    );
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
}

#[gpui::test]
fn grouped_menu_closes_on_escape_outside_click_lock_and_delete_without_state_leaks(
    cx: &mut TestAppContext,
) {
    let mut config = ChartConfig::single_pane();
    set_grouped(&mut config, false);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(600.0), px(520.0)));
    draw(cx);
    let id = create_and_select_rect(cx, &view);
    draw(cx);
    let viewport = snapshot(cx, &view, |view| view.viewport());
    let events = install_listener(cx, &view);
    let initial = grouped(cx, &view);
    assert_eq!(initial.buttons.len(), 7);
    assert!(
        initial
            .button(OverlayGroupedToolbarEntry::Action(
                OverlayToolbarAction::DeleteSelected
            ))
            .unwrap()
            .enabled
    );
    assert!(
        initial
            .button(OverlayGroupedToolbarEntry::Action(
                OverlayToolbarAction::ToggleSelectedLocked
            ))
            .unwrap()
            .enabled
    );
    open_group(cx, &view, OverlayToolGroup::Levels);
    assert!(
        take_events(&events).is_empty(),
        "opening menu emits no chart events"
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    // 切换到另一组而不是叠开两个菜单。
    click_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Text),
    );
    let switched = grouped(cx, &view);
    assert_eq!(
        switched.menu.as_ref().unwrap().group,
        OverlayToolGroup::Text
    );
    assert_eq!(
        switched
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .map(|item| item.label)
            .collect::<Vec<_>>(),
        vec!["标注", "标签"]
    );
    assert!(
        !switched
            .button(OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Levels))
            .unwrap()
            .expanded
    );
    assert!(
        switched
            .button(OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Text))
            .unwrap()
            .expanded
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);

    // 点击分组按钮后焦点回到图表包装层；Escape 仅收起菜单。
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
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);

    // 打开菜单后点击图表内菜单外区域：只关闭菜单，不把该次点击当选择/画线。
    open_group(cx, &view, OverlayToolGroup::Lines);
    let plot = snapshot(cx, &view, |view| {
        view.solved_layout().expect("solved layout").panes[0].plot
    });
    click_point(
        cx,
        screen_point(
            plot.left() + plot.width * 0.35,
            plot.top() + plot.height * 0.4,
        ),
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.active_overlay_tool()), None);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);

    // 锁定：面板状态正确，删除禁用且点击不删；菜单仍可打开但最终动作受核心规则约束。
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.set_overlay_locked(id, true, cx))));
    draw(cx);
    let locked = grouped(cx, &view);
    assert!(
        locked
            .button(OverlayGroupedToolbarEntry::Action(
                OverlayToolbarAction::ToggleSelectedLocked
            ))
            .unwrap()
            .active
    );
    assert!(
        !locked
            .button(OverlayGroupedToolbarEntry::Action(
                OverlayToolbarAction::DeleteSelected
            ))
            .unwrap()
            .enabled
    );
    click_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::DeleteSelected),
    );
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert!(snapshot(cx, &view, |view| view.overlay(id).unwrap().locked));
    open_group(cx, &view, OverlayToolGroup::Lines);
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    click_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::ToggleSelectedLocked),
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert!(!snapshot(cx, &view, |view| view
        .overlay(id)
        .unwrap()
        .locked));
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    // 解锁后打开菜单再点顶层删除：删掉唯一对象并收起菜单。
    open_group(cx, &view, OverlayToolGroup::Shapes);
    click_entry(
        cx,
        &view,
        OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::DeleteSelected),
    );
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 0);
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    let final_layout = grouped(cx, &view);
    assert!(
        !final_layout
            .button(OverlayGroupedToolbarEntry::Action(
                OverlayToolbarAction::DeleteSelected
            ))
            .unwrap()
            .enabled
    );
    assert!(take_events(&events).iter().any(|event| matches!(
        event,
        ChartEvent::OverlaysChanged { overlays } if overlays.is_empty()
    )));

    // 程序化组合“活动工具 + 选中对象”下，菜单点击及菜单外点击都不能穿透成落笔。
    let draft = create_and_select_rect(cx, &view);
    draw(cx);
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::TrendLine), cx);
        view.select_overlay(draft, cx)
    })));
    draw(cx);
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::TrendLine)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(draft)
    );
    open_group(cx, &view, OverlayToolGroup::Shapes);
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    click_menu_action(
        cx,
        &view,
        OverlayToolbarAction::Tool(OverlayKind::Fibonacci),
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::Fibonacci)
    );
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.overlays()[0].id), draft);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.select_overlay(draft, cx))));
    draw(cx);
    open_group(cx, &view, OverlayToolGroup::Lines);
    let plot = snapshot(cx, &view, |view| {
        view.solved_layout().expect("solved layout").panes[0].plot
    });
    click_point(
        cx,
        screen_point(
            plot.left() + plot.width * 0.75,
            plot.top() + plot.height * 0.6,
        ),
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::Fibonacci)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(draft)
    );
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.overlays()[0].id), draft);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
}

#[gpui::test]
fn grouped_toolbar_is_localized_wraps_narrow_and_coexists_with_style_editor(
    cx: &mut TestAppContext,
) {
    let mut config = ChartConfig::single_pane();
    set_grouped(&mut config, true);
    config.locale = Locale::EnUs;
    config.overlay_style_editor = true;
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    });
    cx.simulate_resize(size(px(900.0), px(640.0)));
    draw(cx);
    let id = create_and_select_rect(cx, &view);
    draw(cx);
    let layout = grouped(cx, &view);
    assert_eq!(
        layout
            .buttons
            .iter()
            .map(|button| button.label)
            .collect::<Vec<_>>(),
        vec![
            "Select", "Lines", "Levels", "Shapes", "Text", "Delete", "Lock", "Theme"
        ]
    );
    assert_eq!(layout.row_count(), 1);
    assert_eq!(layout.rect.width, 900.0);
    let style = snapshot(cx, &view, |view| {
        view.overlay_style_editor_layout()
            .expect("style editor visible with selection")
    });
    assert_eq!(
        style.rect.top(),
        30.0 + 8.0,
        "style editor sits below the grouped toolbar"
    );
    let opened = open_group(cx, &view, OverlayToolGroup::Shapes);
    let menu = opened.menu.as_ref().expect("Shapes menu");
    assert_eq!(
        menu.items.iter().map(|item| item.label).collect::<Vec<_>>(),
        vec![
            "Rectangle",
            "Fibonacci",
            "Retracement",
            "Parallel Channel",
            "Parallel Lines",
            "Brush",
        ]
    );
    assert_eq!(menu.rect.left(), 180.0);
    assert_eq!(menu.rect.top(), 30.0);
    assert_eq!(menu.rect.height, 6.0 * 30.0);
    // 选择样式面板与菜单互不重叠；打开分组只改变 GPUI 菜单状态。
    assert!(menu.rect.right() <= style.rect.left());
    assert_eq!(
        snapshot(cx, &view, |view| view.selected_overlay()),
        Some(id)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()).map(|layout| layout.rect),
        Some(style.rect)
    );
    let viewport = snapshot(cx, &view, |view| view.viewport());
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
        snapshot(cx, &view, |view| view.selected_overlay()),
        None,
        "choosing a tool follows SetOverlayTool selection clearing"
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.overlay_style_editor_layout()),
        None
    );
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport);
    assert_eq!(
        snapshot(cx, &view, |view| view.expanded_overlay_tool_group()),
        None
    );

    // 窄宽 300：8×60 按每行 5 个换成 2 行；菜单夹在工具栏右边界内并位于全部行下方。
    cx.simulate_resize(size(px(300.0), px(520.0)));
    draw(cx);
    let narrow = grouped(cx, &view);
    assert_eq!(narrow.row_count(), 2);
    assert_eq!(narrow.rect.height, 60.0);
    for (index, button) in narrow.buttons.iter().enumerate() {
        let expected_row = index / 5;
        let expected_column = index % 5;
        assert_eq!(button.rect.top(), expected_row as f64 * 30.0);
        assert_eq!(button.rect.left(), expected_column as f64 * 60.0);
    }
    let narrow_text = open_group(cx, &view, OverlayToolGroup::Text);
    let narrow_menu = narrow_text.menu.as_ref().unwrap();
    assert_eq!(
        narrow_menu.rect.left(),
        300.0 - OVERLAY_TOOLBAR_GROUP_MENU_WIDTH
    );
    assert_eq!(narrow_menu.rect.top(), 60.0);
    assert_eq!(
        (narrow_menu.rect.width, narrow_menu.rect.height),
        (120.0, 60.0)
    );
    let actual_text_menu = cx
        .debug_bounds("klinegp-overlay-group-menu")
        .expect("narrow menu rendered");
    assert_eq!(
        (
            actual_text_menu.origin.x.to_f64(),
            actual_text_menu.origin.y.to_f64()
        ),
        (narrow_menu.rect.left(), narrow_menu.rect.top())
    );

    // 更窄 100：每行 1 个、8 行；菜单宽度夹到 100，仍在工具栏下方且不 panics。
    cx.simulate_resize(size(px(100.0), px(520.0)));
    draw(cx);
    let tiny = grouped(cx, &view);
    assert_eq!(tiny.row_count(), 8);
    assert_eq!(tiny.rect.height, 8.0 * 30.0);
    let tiny_menu = tiny.menu.as_ref().expect("open Text menu survives resize");
    assert_eq!(tiny_menu.rect.top(), 240.0);
    assert_eq!(tiny_menu.rect.left(), 0.0);
    assert_eq!(tiny_menu.rect.width, 100.0);
    assert_eq!(tiny_menu.rect.height, 60.0);
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.close_overlay_tool_group(cx))));
    assert_eq!(grouped(cx, &view).menu, None);
    assert!(!cx.update(|_, cx| view.update(cx, |view, cx| view.close_overlay_tool_group(cx))));

    // 默认平铺模式与未开工具栏时不暴露分组布局或切换入口。
    let (flat_view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig {
                overlay_toolbar: true,
                ..ChartConfig::single_pane()
            },
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    assert_eq!(
        snapshot(cx, &flat_view, |view| view.overlay_grouped_toolbar_layout()),
        None
    );
    assert_eq!(
        snapshot(cx, &flat_view, |view| view
            .overlay_toolbar_layout()
            .map(|layout| layout.buttons.len())),
        Some(21)
    );
    assert!(!cx.update(|_, cx| flat_view.update(cx, |view, cx| {
        view.toggle_overlay_tool_group(OverlayToolGroup::Lines, cx)
    })));
    let (no_toolbar, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig {
                overlay_toolbar_groups: true,
                ..ChartConfig::single_pane()
            },
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    assert_eq!(
        snapshot(cx, &no_toolbar, |view| view
            .overlay_grouped_toolbar_layout()),
        None
    );
    assert!(!cx.update(|_, cx| no_toolbar.update(cx, |view, cx| {
        view.toggle_overlay_tool_group(OverlayToolGroup::Lines, cx)
    })));
}
