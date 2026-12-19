#![cfg(feature = "gpui-test-support")]
//! 首批固定锚点 Overlay（批次 1）的 GPUI 集成测试：窄窗口换行工具栏、键盘可达性、
//! 单步/两步创建、Esc、手柄/整体拖动、命中/锁定/隐藏与 JSON 往返。

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
    size,
};
use klinegp_core::input::Interaction;
use klinegp_core::{
    Bar, DataPoint, Overlay, OverlayHit, OverlayId, OverlayKind, OverlayPart, Period, Series,
    SymbolId, Theme,
};
use klinegp_gpui::{
    ChartConfig, KLineChartView, OVERLAY_TOOLBAR_BUTTON_WIDTH, OVERLAY_TOOLBAR_HEIGHT,
    OverlayToolbarAction,
};

const SYMBOL: &str = "P6-BATCH1";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let wave = (i % 17) as f64 * 0.75;
            let drift = i as f64 * 0.02;
            let open = 1200.0 + wave + drift;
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

fn solved(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> klinegp_core::SolvedLayout {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout()
                .expect("a draw must have cached a solved layout")
        })
    })
}

fn interaction(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Interaction {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.interaction()))
}

fn overlays(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<Overlay> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.overlays().to_vec()))
}

fn selected(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<OverlayId> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay()))
}

fn active_tool(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<OverlayKind> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.active_overlay_tool()))
}

fn handle_rects(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Vec<klinegp_gpui::OverlayHandleRect> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.overlay_handle_rects()))
}

fn scene_texts(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<String> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.scene_texts_for_tests()))
}

fn layout(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> klinegp_gpui::OverlayToolbarLayout {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout()
                .expect("overlay_toolbar=true must produce a layout after draw")
        })
    })
}

fn window_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    x: f64,
    y: f64,
) -> Point<Pixels> {
    let origin_y = cx.update(|_, cx| {
        view.read_with(cx, |view, _| match view.overlay_toolbar_layout() {
            Some(layout) => layout.rect.bottom(),
            None => 0.0,
        })
    });
    screen_point(x, origin_y + y)
}

fn click_chart_point(cx: &mut VisualTestContext, view: &Entity<KLineChartView>, x: f64, y: f64) {
    let at = window_point(cx, view, x, y);
    click_point(cx, at);
}

fn center(rect: klinegp_core::Rect) -> (f64, f64) {
    (
        rect.left() + rect.width / 2.0,
        rect.top() + rect.height / 2.0,
    )
}

/// GPUI 的 simulate_keystrokes 只派发 KeyDown；按钮内建激活逻辑在 KeyUp 上合成点击。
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

fn a11y_focus_role_label(cx: &mut VisualTestContext) -> Option<(String, String)> {
    let raw = cx.update(|window, _| window.debug_a11y_tree_json())?;
    let tree: serde_json::Value =
        serde_json::from_str(&raw).expect("GPUI debug a11y tree is valid JSON");
    let focus_id = tree.get("gpui_focus")?.as_str()?;
    let aria = tree.get("nodes")?.get(focus_id)?.get("aria")?;
    Some((
        aria.get("role")?.as_str()?.to_owned(),
        aria.get("label")?.as_str()?.to_owned(),
    ))
}

const NEW_KINDS: [OverlayKind; 6] = [
    OverlayKind::HorizontalRay,
    OverlayKind::HorizontalSegment,
    OverlayKind::VerticalRay,
    OverlayKind::VerticalSegment,
    OverlayKind::StraightLine,
    OverlayKind::PriceLine,
];

#[gpui::test]
fn batch1_toolbar_wraps_at_600px_without_overlap_and_keyboard_reaches_price_line(
    cx: &mut TestAppContext,
) {
    let config = ChartConfig {
        overlay_toolbar: true,
        theme_toggle: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), config, Theme::dark(), cx)
    });
    draw(cx);
    cx.simulate_resize(size(px(600.0), px(520.0)));
    draw(cx);

    let layout = layout(cx, &view);
    assert_eq!(layout.buttons.len(), 22);
    assert_eq!(layout.rect.width, 600.0);
    assert_eq!(layout.rect.height, OVERLAY_TOOLBAR_HEIGHT * 3.0);
    assert_eq!(layout.row_count(), 3, "600px holds 10 buttons per row");
    let per_row = 10usize;
    let expected_labels = [
        "选择",
        "趋势线",
        "射线",
        "水平线",
        "垂直线",
        "矩形",
        "斐波那契",
        "回撤",
        "水平射线",
        "水平线段",
        "垂直射线",
        "垂直线段",
        "直线",
        "价格线",
        "平行通道",
        "平行直线",
        "画笔",
        "标注",
        "标签",
        "删除",
        "锁定",
        "主题",
    ];
    assert_eq!(
        layout.buttons.iter().map(|b| b.label).collect::<Vec<_>>(),
        expected_labels
    );
    for (index, button) in layout.buttons.iter().enumerate() {
        let row = index / per_row;
        let column = index % per_row;
        assert_eq!(button.rect.width, OVERLAY_TOOLBAR_BUTTON_WIDTH);
        assert_eq!(button.rect.height, OVERLAY_TOOLBAR_HEIGHT);
        assert!((button.rect.left() - (layout.rect.left() + column as f64 * 60.0)).abs() < 1e-9);
        assert!(
            (button.rect.top() - (layout.rect.top() + row as f64 * OVERLAY_TOOLBAR_HEIGHT)).abs()
                < 1e-9,
            "button {} row position",
            button.label
        );
        assert!(button.rect.left() >= layout.rect.left() - 1e-9);
        assert!(
            button.rect.right() <= layout.rect.right() + 1e-9,
            "button {} must not overflow 600px",
            button.label
        );
        assert!(button.rect.top() >= layout.rect.top() - 1e-9);
        assert!(button.rect.bottom() <= layout.rect.bottom() + 1e-9);
    }
    for (i, a) in layout.buttons.iter().enumerate() {
        for b in layout.buttons.iter().skip(i + 1) {
            let overlap = a.rect.left() < b.rect.right() - 1e-9
                && b.rect.left() < a.rect.right() - 1e-9
                && a.rect.top() < b.rect.bottom() - 1e-9
                && b.rect.top() < a.rect.bottom() - 1e-9;
            assert!(!overlap, "buttons {} and {} overlap", a.label, b.label);
        }
    }
    for (index, selector) in [
        (0usize, "overlay-toolbar-0"),
        (9usize, "overlay-toolbar-9"),
        (10usize, "overlay-toolbar-10"),
        (16usize, "overlay-toolbar-16"),
        (18usize, "overlay-toolbar-18"),
        (21usize, "overlay-toolbar-21"),
    ] {
        let bounds = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("debug bounds for {selector}"));
        assert!((bounds.origin.x.to_f64() - layout.buttons[index].rect.left()).abs() < 0.01);
        assert!((bounds.origin.y.to_f64() - layout.buttons[index].rect.top()).abs() < 0.01);
        assert!((bounds.size.width.to_f64() - 60.0).abs() < 0.01);
        assert!((bounds.size.height.to_f64() - 30.0).abs() < 0.01);
    }
    let price_line = layout
        .buttons
        .iter()
        .find(|button| button.action == OverlayToolbarAction::Tool(OverlayKind::PriceLine))
        .expect("price line button")
        .clone();
    assert_eq!(
        price_line.rect.top(),
        layout.rect.top() + OVERLAY_TOOLBAR_HEIGHT
    );
    assert_eq!(price_line.rect.left(), 180.0);

    // Tab 焦点能到达第二行的新工具与主题按钮，并通过 Space 激活。
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.simulate_accessibility_activation();
    draw(cx);
    let mut reached_price_line = false;
    let mut visited_roles = Vec::new();
    for _ in 0..40 {
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        if let Some((role, label)) = a11y_focus_role_label(cx) {
            visited_roles.push(format!("{role}:{label}"));
            if role == "Button" && label == "价格线" {
                reached_price_line = true;
                break;
            }
        }
    }
    assert!(
        reached_price_line,
        "Tab must reach the wrapped new-tool buttons; visited={visited_roles:?}"
    );
    cx.simulate_keystrokes("space");
    release_key(cx, "space");
    draw(cx);
    assert_eq!(
        active_tool(cx, &view),
        Some(OverlayKind::PriceLine),
        "Space on the focused 价格线 button activates the tool"
    );
    assert_eq!(
        a11y_focus_role_label(cx),
        Some(("Button".to_owned(), "价格线".to_owned())),
        "focus stays on the activated toolbar button"
    );
    assert!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view
            .overlay_toolbar_layout()
            .expect("layout")
            .buttons
            .iter()
            .find(|button| button.action == OverlayToolbarAction::Tool(OverlayKind::PriceLine))
            .map(|button| button.active)
            .unwrap_or(false))),
        "active state is exposed by the layout after keyboard activation"
    );
}

#[gpui::test]
fn batch1_tools_create_from_toolbar_with_one_or_two_clicks(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), config, Theme::dark(), cx)
    });
    draw(cx);
    let plot = solved(cx, &view).panes[0].plot;
    let p1 = (
        plot.left() + plot.width * 0.25,
        plot.top() + plot.height * 0.35,
    );
    let p2 = (
        plot.left() + plot.width * 0.68,
        plot.top() + plot.height * 0.66,
    );

    for kind in NEW_KINDS {
        let layout = layout(cx, &view);
        let button = layout
            .buttons
            .iter()
            .find(|button| button.action == OverlayToolbarAction::Tool(kind))
            .unwrap_or_else(|| panic!("missing toolbar button for {kind:?}"))
            .clone();
        click_point(cx, rect_center(button.rect));
        draw(cx);
        assert_eq!(
            active_tool(cx, &view),
            Some(kind),
            "toolbar selects {kind:?}"
        );

        let before = overlays(cx, &view).len();
        click_chart_point(cx, &view, p1.0, p1.1);
        if kind.anchor_count() == 1 {
            let after = overlays(cx, &view);
            assert_eq!(after.len(), before + 1, "{kind:?} single click completes");
            assert_eq!(after.last().expect("new overlay").kind, kind);
            assert_eq!(after.last().expect("new overlay").anchors.len(), 1);
            assert!(!matches!(
                interaction(cx, &view),
                Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
            ));
        } else {
            assert_eq!(
                interaction(cx, &view),
                Interaction::DrawingOverlay {
                    id: overlays(cx, &view).last().expect("draft").id,
                    step: 1
                },
                "{kind:?} waits for the second click"
            );
            let at = window_point(cx, &view, p2.0, p2.1);
            cx.simulate_mouse_move(at, None, Modifiers::none());
            draw(cx);
            click_point(cx, at);
            let after = overlays(cx, &view);
            assert_eq!(after.len(), before + 1, "{kind:?} second click completes");
            assert_eq!(after.last().expect("new overlay").kind, kind);
            assert_eq!(after.last().expect("new overlay").anchors.len(), 2);
            assert_ne!(
                after.last().expect("new overlay").anchors[0],
                after.last().expect("new overlay").anchors[1],
                "{kind:?} second click places a distinct anchor"
            );
            assert!(!matches!(
                interaction(cx, &view),
                Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
            ));
        }
        assert_eq!(active_tool(cx, &view), None, "{kind:?} tool is one-shot");
        let id = overlays(cx, &view).last().expect("created").id;
        assert_eq!(selected(cx, &view), Some(id));
        assert!(view.update(cx, |view, cx| view.delete_selected_overlay(cx)));
        draw(cx);
        assert_eq!(overlays(cx, &view).len(), before, "{kind:?} cleanup");
    }
}

#[gpui::test]
fn batch1_escape_cancels_ray_draft_and_price_line_tool(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), config, Theme::dark(), cx)
    });
    draw(cx);
    let plot = solved(cx, &view).panes[0].plot;
    let p1 = (
        plot.left() + plot.width * 0.3,
        plot.top() + plot.height * 0.4,
    );
    let layout = layout(cx, &view);
    let ray = layout
        .buttons
        .iter()
        .find(|button| button.action == OverlayToolbarAction::Tool(OverlayKind::HorizontalRay))
        .expect("horizontal ray button")
        .rect;
    click_point(cx, rect_center(ray));
    draw(cx);
    click_chart_point(cx, &view, p1.0, p1.1);
    assert_eq!(overlays(cx, &view).len(), 1);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { .. }
    ));
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(overlays(cx, &view).is_empty(), "Escape removes the draft");
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert_eq!(selected(cx, &view), None);

    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::PriceLine), cx));
    });
    draw(cx);
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert_eq!(active_tool(cx, &view), None);
    assert!(overlays(cx, &view).is_empty());
}

#[gpui::test]
fn batch1_gpui_handle_body_drag_lock_and_hide(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let anchors = [
        DataPoint {
            time_ms: BASE_TS as f64 + 30.0 * STEP as f64,
            price: 1204.5,
        },
        DataPoint {
            time_ms: BASE_TS as f64 + 80.0 * STEP as f64,
            price: 1211.0,
        },
    ];
    let id = view
        .update(cx, |view, cx| {
            view.create_overlay(OverlayKind::HorizontalSegment, anchors, cx)
        })
        .expect("create horizontal segment");
    assert!(view.update(cx, |view, cx| view.select_overlay(id, cx)));
    draw(cx);
    let before = overlays(cx, &view);
    assert_eq!(before.len(), 1);
    let handles = handle_rects(cx, &view);
    assert_eq!(handles.len(), 2);
    let (_, hy0) = center(handles[0].rect);
    let (hx1, hy1) = center(handles[1].rect);
    assert!(
        (hy0 - hy1).abs() < 1e-9,
        "horizontal segment's second handle uses the first anchor price"
    );

    // 手柄 1 只改时间：即使鼠标纵向移动，价格锚点也不变。
    let start = window_point(cx, &view, hx1, hy1);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DraggingOverlay {
            id: drag_id,
            anchor: Some(1)
        } if drag_id == id
    ));
    let target = window_point(cx, &view, hx1 + 50.0, hy1 + 30.0);
    cx.simulate_mouse_move(target, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let after_handle = overlays(cx, &view);
    assert_ne!(
        after_handle[0].anchors[1].time_ms, before[0].anchors[1].time_ms,
        "handle 1 drag updates its time"
    );
    assert_eq!(
        after_handle[0].anchors[1].price, before[0].anchors[1].price,
        "horizontal family handle 1 ignores price movement"
    );
    assert_eq!(after_handle[0].anchors[0], before[0].anchors[0]);
    cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(interaction(cx, &view), Interaction::Idle);

    // 整体拖动只改价格，两个锚点同步平移。
    let handles = handle_rects(cx, &view);
    let (hx0, hy0) = center(handles[0].rect);
    let (hx1, hy1) = center(handles[1].rect);
    assert!((hy0 - hy1).abs() < 1e-9);
    let body = window_point(cx, &view, (hx0 + hx1) / 2.0, hy0);
    let before_body = overlays(cx, &view);
    cx.simulate_mouse_move(body, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(body, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DraggingOverlay {
            id: drag_id,
            anchor: None
        } if drag_id == id
    ));
    let target = window_point(cx, &view, (hx0 + hx1) / 2.0, hy0 - 28.0);
    cx.simulate_mouse_move(target, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let after_body = overlays(cx, &view);
    assert_eq!(
        after_body[0].anchors[0].time_ms, before_body[0].anchors[0].time_ms,
        "horizontal body drag keeps time"
    );
    assert_eq!(
        after_body[0].anchors[1].time_ms,
        before_body[0].anchors[1].time_ms
    );
    assert_ne!(
        after_body[0].anchors[0].price,
        before_body[0].anchors[0].price
    );
    let delta0 = after_body[0].anchors[0].price - before_body[0].anchors[0].price;
    let delta1 = after_body[0].anchors[1].price - before_body[0].anchors[1].price;
    assert!(
        (delta0 - delta1).abs() < 1e-9,
        "both anchors translate by the same price delta: {delta0} vs {delta1}"
    );
    cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    draw(cx);

    // 锁定后仍可命中本体/选择，但不能拖动手柄或本体。
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(id, true, cx)));
    draw(cx);
    let locked_before = overlays(cx, &view);
    let handles = handle_rects(cx, &view);
    assert_eq!(handles.len(), 2);
    let (hx, hy) = center(handles[0].rect);
    let start = window_point(cx, &view, hx, hy);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(
        !matches!(interaction(cx, &view), Interaction::DraggingOverlay { .. }),
        "locked overlay must not start a drag"
    );
    let moved = window_point(cx, &view, hx + 30.0, hy + 20.0);
    cx.simulate_mouse_move(moved, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert_eq!(overlays(cx, &view), locked_before);
    cx.simulate_mouse_up(moved, MouseButton::Left, Modifiers::none());
    draw(cx);

    // 隐藏后不绘制/不命中/不返回手柄；重新显示后可再次选中并命中手柄。
    assert!(view.update(cx, |view, cx| view.set_overlay_visible(id, false, cx)));
    draw(cx);
    assert_eq!(selected(cx, &view), None);
    assert!(handle_rects(cx, &view).is_empty());
    let hit_point = klinegp_core::Point { x: hx, y: hy };
    assert!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.overlay_hit_at(hit_point)))
            .is_none()
    );
    assert!(view.update(cx, |view, cx| view.set_overlay_visible(id, true, cx)));
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(id, false, cx)));
    draw(cx);
    assert!(view.update(cx, |view, cx| view.select_overlay(id, cx)));
    draw(cx);
    let hit = cx.update(|_, cx| view.read_with(cx, |view, _| view.overlay_hit_at(hit_point)));
    assert!(
        matches!(
            hit,
            Some(OverlayHit {
                part: OverlayPart::Handle(0),
                ..
            })
        ),
        "re-shown selected overlay exposes its handle hit: {hit:?}"
    );
}

#[gpui::test]
fn batch1_gpui_json_roundtrip_for_new_kinds(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let mut source: Vec<Overlay> = Vec::new();
    for (index, kind) in NEW_KINDS.into_iter().enumerate() {
        let anchors: Vec<DataPoint> = (0..kind.anchor_count())
            .map(|anchor| DataPoint {
                time_ms: BASE_TS as f64
                    + (20.0 + index as f64 * 10.0 + anchor as f64 * 30.0) * STEP as f64,
                price: 1202.0 + index as f64 + anchor as f64 * 5.0,
            })
            .collect();
        let overlay =
            Overlay::new(OverlayId(index as u32 + 1), kind, anchors).expect("valid batch1 overlay");
        source.push(overlay);
    }
    let json = serde_json::to_string(&source).expect("serialize new kinds");
    let decoded: Vec<Overlay> = serde_json::from_str(&json).expect("deserialize new kinds");
    assert_eq!(decoded, source);
    assert!(json.contains("\"HorizontalRay\""));
    assert!(json.contains("\"PriceLine\""));
    view.update(cx, |view, cx| view.replace_overlays(decoded.clone(), cx))
        .expect("replace with new kinds");
    draw(cx);
    assert_eq!(overlays(cx, &view), decoded);
    assert_eq!(
        serde_json::to_string(&overlays(cx, &view)).expect("serialize view overlays"),
        json,
        "view getter serializes new kinds to the same JSON"
    );

    // 错锚点数必须原子失败，保持现有新工具不变。
    let mut bad = source[0].clone();
    bad.anchors.truncate(1);
    let before = overlays(cx, &view);
    let error = view.update(cx, |view, cx| view.replace_overlays(vec![bad], cx));
    assert!(error.is_err(), "wrong anchor count is rejected");
    assert_eq!(overlays(cx, &view), before, "failed replace is atomic");
}

#[gpui::test]
fn batch1_gpui_price_line_axis_label_is_rendered(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let label = "1,205.5";
    let before = scene_texts(cx, &view);
    let before_count = before.iter().filter(|text| text.as_str() == label).count();
    view.update(cx, |view, cx| {
        view.create_overlay(
            OverlayKind::PriceLine,
            [DataPoint {
                time_ms: BASE_TS as f64 + 30.0 * STEP as f64,
                price: 1205.5,
            }],
            cx,
        )
    })
    .expect("create price line");
    draw(cx);
    let after = scene_texts(cx, &view);
    assert!(
        after.iter().filter(|text| text.as_str() == label).count() > before_count,
        "price line adds its formatted numeric label to the price axis scene: {after:?}"
    );
}
