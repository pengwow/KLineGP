#![cfg(feature = "gpui-test-support")]
//! Task 5：GPUI 事件标记键盘导航 `PreviousMarker` / `NextMarker`。

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers as GpuiModifiers, MouseButton as GpuiMouseButton, TestAppContext,
    VisualTestContext, point, px,
};
use klinegp_core::{
    Bar, ChartLayout, ChartMarker, DataPoint, Layer, MarkerAnchor, MarkerDetail, MarkerId,
    MarkerShape, MarkerSide, MarkerStyle, Modifiers, OverlayColor, OverlayKind, PaneId, Period,
    Prim, Scene, Series, SymbolId, Theme, default_analysis_indicators,
};
use klinegp_gpui::{
    ChartConfig, ChartEvent, HotkeyAction, HotkeyBindings, HotkeyKey, KLineChartView,
};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

type EventLog = Arc<Mutex<Vec<ChartEvent>>>;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let open = 1200.0 + (index % 17) as f64 * 0.4 + index as f64 * 0.02;
            let close = open + if index.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + index as i64 * STEP_MS,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1000.0 + index as f64,
            }
        })
        .collect();
    Series::from_closed(SymbolId("MARKER-NAVIGATION".to_owned()), Period::Min1, bars)
        .expect("valid deterministic series")
}

fn two_pane_config() -> ChartConfig {
    let mut layout = ChartLayout::analysis_default();
    layout.panes.truncate(2);
    let indicators = default_analysis_indicators()
        .into_iter()
        .filter(|binding| binding.pane == PaneId(0) || binding.pane == PaneId(1))
        .collect();
    ChartConfig {
        layout,
        indicators,
        ..ChartConfig::default()
    }
}

fn ts(index: usize) -> f64 {
    (BASE_TS + index as i64 * STEP_MS) as f64
}

fn bar_anchor(index: usize, side: MarkerSide) -> MarkerAnchor {
    MarkerAnchor::Bar {
        time_ms: ts(index),
        side,
    }
}

fn point_anchor(index: usize, price: f64, side: MarkerSide) -> MarkerAnchor {
    MarkerAnchor::Point {
        time_ms: ts(index),
        price,
        side,
    }
}

fn detail(label: &str) -> MarkerDetail {
    MarkerDetail {
        title: Some(format!("{label} 标题")),
        summary: Some(format!("{label} 摘要")),
        lines: vec![format!("{label} 详情一"), format!("{label} 详情二")],
    }
}

#[allow(clippy::too_many_arguments)]
fn styled_marker(
    id: u64,
    pane: PaneId,
    anchor: MarkerAnchor,
    shape: MarkerShape,
    label: &str,
    with_detail: bool,
) -> ChartMarker {
    let marker = ChartMarker::new(MarkerId(id), anchor, label)
        .expect("valid marker")
        .with_pane(pane)
        .with_style(MarkerStyle {
            color: OverlayColor::Palette((id % 8) as u8),
            shape,
        });
    if with_detail {
        marker.with_detail(detail(label))
    } else {
        marker
    }
}

#[allow(clippy::too_many_arguments)]
fn bar_marker(
    id: u64,
    pane: PaneId,
    index: usize,
    side: MarkerSide,
    shape: MarkerShape,
    label: &str,
    with_detail: bool,
) -> ChartMarker {
    styled_marker(id, pane, bar_anchor(index, side), shape, label, with_detail)
}

#[allow(clippy::too_many_arguments)]
fn point_marker(
    id: u64,
    pane: PaneId,
    index: usize,
    price: f64,
    side: MarkerSide,
    shape: MarkerShape,
    label: &str,
    with_detail: bool,
) -> ChartMarker {
    styled_marker(
        id,
        pane,
        point_anchor(index, price, side),
        shape,
        label,
        with_detail,
    )
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn read<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn replace_markers(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    markers: Vec<ChartMarker>,
) {
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(markers, cx).expect("valid markers");
        });
    });
}

fn subscribe(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> EventLog {
    let log: EventLog = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    cx.update(|_, cx| {
        view.update(cx, |view, _| {
            let _ = view.subscribe_chart_events(move |event| {
                sink.lock().expect("event log").push(event.clone());
            });
        });
    });
    log
}

fn take_events(log: &EventLog) -> Vec<ChartEvent> {
    std::mem::take(&mut *log.lock().expect("event log"))
}

fn scene(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Arc<Scene> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.scene_for_tests().expect("scene cached after draw")
        })
    })
}

fn tooltip_texts(scene: &Scene) -> Vec<String> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Tooltip)
        .filter_map(|item| match &item.prim {
            Prim::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

fn marker_text_pos(scene: &Scene, label: &str) -> (f64, f64) {
    scene
        .prims
        .iter()
        .find_map(|item| match (&item.prim, item.layer) {
            (Prim::Text { text, pos, .. }, Layer::Marker) if text.as_str() == label => {
                Some((pos.x, pos.y))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no marker label {label:?}"))
}

fn move_to(cx: &mut VisualTestContext, x: f64, y: f64) {
    cx.simulate_mouse_move(
        point(px(x as f32), px(y as f32)),
        None,
        GpuiModifiers::none(),
    );
    draw(cx);
}

/// 聚焦图表 wrapper：在替换为待导航标记之前点击 plot 中心（无标记可命中）。
fn click_plot_to_focus(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) {
    let plot = read(cx, view, |view| {
        view.solved_layout().expect("layout after draw").panes[0].plot
    });
    let position = point(
        px((plot.left() + plot.width * 0.5) as f32),
        px((plot.top() + plot.height * 0.5) as f32),
    );
    cx.simulate_mouse_move(position, None, GpuiModifiers::none());
    draw(cx);
    cx.simulate_mouse_down(position, GpuiMouseButton::Left, GpuiModifiers::none());
    draw(cx);
    cx.simulate_mouse_up(position, GpuiMouseButton::Left, GpuiModifiers::none());
    draw(cx);
}

fn assert_interaction_events(events: Vec<ChartEvent>, expected_active: u64) {
    assert_eq!(
        events,
        vec![ChartEvent::MarkerInteractionChanged {
            hovered_marker: None,
            active_marker: Some(MarkerId(expected_active)),
        }],
        "each successful navigation emits exactly one MarkerInteractionChanged"
    );
}

fn assert_active_marker(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    log: &EventLog,
    expected_id: u64,
    expected_title: &str,
    other_titles: &[&str],
) {
    let (active, hovered) = read(cx, view, |view| {
        (view.active_marker(), view.hovered_marker())
    });
    assert_eq!(hovered, None, "navigation clears hovered_marker");
    assert_eq!(
        active,
        Some(MarkerId(expected_id)),
        "expected marker {expected_id} to be active"
    );
    assert_interaction_events(take_events(log), expected_id);
    draw(cx);
    let current = scene(cx, view);
    let texts = tooltip_texts(&current);
    assert!(
        texts.iter().any(|text| text == expected_title),
        "active card title {expected_title:?} should be visible: {texts:?}"
    );
    for other in other_titles {
        assert!(
            !texts.iter().any(|text| text == other),
            "only the active marker card is shown, found {other:?} in {texts:?}"
        );
    }
}

#[gpui::test]
fn default_brackets_cycle_visible_detailed_markers_and_wrap(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(80), two_pane_config(), Theme::dark(), cx)
    });
    draw(cx);
    click_plot_to_focus(cx, &view);

    // 跨两个 pane、三种形状、三个不同时间，全部带 detail。
    replace_markers(
        cx,
        &view,
        vec![
            bar_marker(
                1,
                PaneId(0),
                40,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "主图气泡",
                true,
            ),
            point_marker(
                2,
                PaneId(1),
                50,
                1040.0,
                MarkerSide::Above,
                MarkerShape::Flag,
                "副图旗标",
                true,
            ),
            bar_marker(
                3,
                PaneId(0),
                65,
                MarkerSide::Above,
                MarkerShape::Dot,
                "主图圆点",
                true,
            ),
        ],
    );
    draw(cx);
    let log = subscribe(cx, &view);
    assert!(
        take_events(&log).is_empty(),
        "installing a listener does not replay history"
    );

    // 先悬停一个标记，验证导航会清空 hovered 并固定为 active。
    let initial = scene(cx, &view);
    let (hx, hy) = marker_text_pos(&initial, "副图旗标");
    move_to(cx, hx, hy);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(2)),
        "hovering the flag sets hovered_marker"
    );
    take_events(&log);

    let titles = ["主图气泡 标题", "副图旗标 标题", "主图圆点 标题"];

    // 无 active 时 `]` 取时间最早者，随后按时间升序循环。
    cx.simulate_keystrokes("]");
    assert_active_marker(cx, &view, &log, 1, titles[0], &titles[1..]);
    cx.simulate_keystrokes("]");
    assert_active_marker(cx, &view, &log, 2, titles[1], &[titles[0], titles[2]]);
    cx.simulate_keystrokes("]");
    assert_active_marker(cx, &view, &log, 3, titles[2], &titles[..2]);
    cx.simulate_keystrokes("]");
    assert_active_marker(cx, &view, &log, 1, titles[0], &titles[1..]);
    // `[` 反向循环，首尾相接。
    cx.simulate_keystrokes("[");
    assert_active_marker(cx, &view, &log, 3, titles[2], &titles[..2]);
    cx.simulate_keystrokes("[");
    assert_active_marker(cx, &view, &log, 2, titles[1], &[titles[0], titles[2]]);
    cx.simulate_keystrokes("[");
    assert_active_marker(cx, &view, &log, 1, titles[0], &titles[1..]);
}

#[gpui::test]
fn navigation_skips_detail_less_and_unplaced_markers(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(500),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    click_plot_to_focus(cx, &view);

    let missing_bar_anchor = MarkerAnchor::Bar {
        time_ms: ts(460) + STEP_MS as f64 / 2.0,
        side: MarkerSide::Above,
    };
    replace_markers(
        cx,
        &view,
        vec![
            // 宿主顺序故意不同于时间顺序。
            bar_marker(
                30,
                PaneId(0),
                480,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "候选乙",
                true,
            ),
            bar_marker(
                20,
                PaneId(0),
                490,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "无详情",
                false,
            ),
            bar_marker(
                10,
                PaneId(0),
                450,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "候选甲",
                true,
            ),
            bar_marker(
                40,
                PaneId(0),
                10,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "离屏",
                true,
            ),
            bar_marker(
                50,
                PaneId(9),
                485,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "未知面板",
                true,
            ),
            styled_marker(
                60,
                PaneId(0),
                missing_bar_anchor,
                MarkerShape::Bubble,
                "缺 bar",
                true,
            ),
        ],
    );
    draw(cx);
    let stats = read(cx, &view, |view| view.marker_layout_stats());
    assert_eq!(
        (stats.total, stats.placed, stats.skipped),
        (6, 3, 3),
        "only placed markers are navigable: {stats:?}"
    );

    let log = subscribe(cx, &view);
    assert!(take_events(&log).is_empty());

    let unplaced_titles = ["无详情 标题", "离屏 标题", "未知面板 标题", "缺 bar 标题"];
    cx.simulate_keystrokes("]");
    assert_active_marker(cx, &view, &log, 10, "候选甲 标题", &unplaced_titles);
    cx.simulate_keystrokes("]");
    assert_active_marker(cx, &view, &log, 30, "候选乙 标题", &["候选甲 标题"]);
    cx.simulate_keystrokes("]");
    assert_active_marker(cx, &view, &log, 10, "候选甲 标题", &["候选乙 标题"]);
    cx.simulate_keystrokes("[");
    assert_active_marker(cx, &view, &log, 30, "候选乙 标题", &["候选甲 标题"]);
    cx.simulate_keystrokes("[");
    assert_active_marker(cx, &view, &log, 10, "候选甲 标题", &["候选乙 标题"]);

    // 仅剩一个候选：前后导航都保持它。
    replace_markers(
        cx,
        &view,
        vec![
            bar_marker(
                10,
                PaneId(0),
                450,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "候选甲",
                true,
            ),
            bar_marker(
                20,
                PaneId(0),
                490,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "无详情",
                false,
            ),
            bar_marker(
                40,
                PaneId(0),
                10,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "离屏",
                true,
            ),
        ],
    );
    draw(cx);
    take_events(&log);
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        Some(MarkerId(10)),
        "still-valid active survives replacement"
    );
    cx.simulate_keystrokes("]");
    assert_eq!(
        read(cx, &view, |view| {
            (view.active_marker(), view.hovered_marker())
        }),
        (Some(MarkerId(10)), None)
    );
    cx.simulate_keystrokes("[");
    assert_eq!(
        read(cx, &view, |view| {
            (view.active_marker(), view.hovered_marker())
        }),
        (Some(MarkerId(10)), None)
    );
    assert_eq!(
        take_events(&log),
        Vec::<ChartEvent>::new(),
        "re-selecting the sole candidate changes nothing and emits nothing"
    );
    draw(cx);
    let single = scene(cx, &view);
    assert!(
        tooltip_texts(&single)
            .iter()
            .any(|text| text == "候选甲 标题"),
        "sole candidate card remains visible"
    );

    // 无候选：不消费该键、不写 active、不发事件。
    replace_markers(
        cx,
        &view,
        vec![
            bar_marker(
                20,
                PaneId(0),
                490,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "无详情",
                false,
            ),
            bar_marker(
                40,
                PaneId(0),
                10,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "离屏",
                true,
            ),
            bar_marker(
                50,
                PaneId(9),
                485,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "未知面板",
                true,
            ),
        ],
    );
    draw(cx);
    take_events(&log);
    assert_eq!(
        read(cx, &view, |view| {
            (view.active_marker(), view.hovered_marker())
        }),
        (None, None),
        "removed active marker is pruned"
    );
    cx.simulate_keystrokes("]");
    cx.simulate_keystrokes("[");
    assert_eq!(
        read(cx, &view, |view| {
            (view.active_marker(), view.hovered_marker())
        }),
        (None, None),
        "no candidate leaves active/hovered untouched"
    );
    assert_eq!(
        take_events(&log),
        Vec::<ChartEvent>::new(),
        "no candidate emits no MarkerInteractionChanged"
    );
}

#[gpui::test]
fn navigation_preserves_history_overlays_and_viewport(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    click_plot_to_focus(cx, &view);

    let overlay_id = cx
        .update(|_, cx| {
            view.update(cx, |view, cx| {
                view.create_overlay(
                    OverlayKind::HorizontalLine,
                    [DataPoint {
                        time_ms: ts(40),
                        price: 1210.0,
                    }],
                    cx,
                )
            })
        })
        .expect("create overlay");
    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.select_overlay(overlay_id, cx)) }));
    draw(cx);

    replace_markers(
        cx,
        &view,
        vec![
            bar_marker(
                1,
                PaneId(0),
                35,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "事件甲",
                true,
            ),
            bar_marker(
                2,
                PaneId(0),
                60,
                MarkerSide::Below,
                MarkerShape::Bubble,
                "事件乙",
                true,
            ),
        ],
    );
    draw(cx);

    let log = subscribe(cx, &view);
    assert!(take_events(&log).is_empty());

    let snapshot = |cx: &mut VisualTestContext, view: &Entity<KLineChartView>| {
        read(cx, view, |view| {
            (
                view.history_depth(),
                view.overlays().to_vec(),
                view.viewport(),
                view.selected_overlay(),
                view.selected_overlays().to_vec(),
                view.active_overlay_tool(),
                view.state().revision(),
            )
        })
    };
    let before = snapshot(cx, &view);
    assert_eq!(before.0, (1, 0), "overlay creation seeded one history step");

    cx.simulate_keystrokes("]");
    cx.simulate_keystrokes("]");
    assert_eq!(
        take_events(&log),
        vec![
            ChartEvent::MarkerInteractionChanged {
                hovered_marker: None,
                active_marker: Some(MarkerId(1)),
            },
            ChartEvent::MarkerInteractionChanged {
                hovered_marker: None,
                active_marker: Some(MarkerId(2)),
            },
        ],
        "navigation emits only MarkerInteractionChanged, once per change"
    );
    let after = snapshot(cx, &view);
    assert_eq!(
        after, before,
        "navigation must not touch history, overlays, selection, tool or viewport"
    );
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        Some(MarkerId(2))
    );
    draw(cx);
    let current = scene(cx, &view);
    assert!(
        tooltip_texts(&current)
            .iter()
            .any(|text| text == "事件乙 标题")
    );
}

#[gpui::test]
fn builtin_disabled_and_explicit_binding_precedence(cx: &mut TestAppContext) {
    let disabled = HotkeyBindings::new().with_builtin_enabled(false);
    let config = ChartConfig {
        hotkeys: disabled.clone(),
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(80), config, Theme::dark(), cx)
    });
    draw(cx);
    click_plot_to_focus(cx, &view);
    replace_markers(
        cx,
        &view,
        vec![
            bar_marker(
                1,
                PaneId(0),
                40,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "甲",
                true,
            ),
            bar_marker(
                2,
                PaneId(0),
                55,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "乙",
                true,
            ),
            bar_marker(
                3,
                PaneId(0),
                70,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "丙",
                true,
            ),
        ],
    );
    draw(cx);
    let log = subscribe(cx, &view);
    assert!(take_events(&log).is_empty());

    // builtin 关闭时默认 `[`/`]` 不触发。
    cx.simulate_keystrokes("]");
    cx.simulate_keystrokes("[");
    assert_eq!(
        read(cx, &view, |view| {
            (view.active_marker(), view.hovered_marker())
        }),
        (None, None),
        "disabled builtin brackets leave marker state untouched"
    );
    assert!(
        take_events(&log).is_empty(),
        "disabled builtin brackets emit nothing"
    );

    // 显式 with_binding 在 builtin 关闭时仍生效。
    let explicit = disabled.clone().with_binding(
        HotkeyKey::Character(']'),
        Modifiers::default(),
        HotkeyAction::NextMarker,
    );
    assert!(cx.update(|_, cx| { view.update(cx, |view, _| view.set_hotkeys(explicit)) }));
    cx.simulate_keystrokes("]");
    assert_active_marker(cx, &view, &log, 1, "甲 标题", &["乙 标题", "丙 标题"]);
    // `[` 没有显式绑定且 builtin 关闭：不移动。
    cx.simulate_keystrokes("[");
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    assert!(take_events(&log).is_empty());

    // 显式绑定优先于默认 `]` -> NextMarker：改为 PreviousMarker 后 `]` 反向。
    let overridden = HotkeyBindings::new().with_binding(
        HotkeyKey::Character(']'),
        Modifiers::default(),
        HotkeyAction::PreviousMarker,
    );
    assert!(cx.update(|_, cx| { view.update(cx, |view, _| view.set_hotkeys(overridden)) }));
    cx.simulate_keystrokes("]");
    assert_active_marker(cx, &view, &log, 3, "丙 标题", &["甲 标题", "乙 标题"]);

    // 恢复默认：`]` 前进、`[` 后退。
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, _| view.set_hotkeys(HotkeyBindings::new())) })
    );
    cx.simulate_keystrokes("]");
    assert_active_marker(cx, &view, &log, 1, "甲 标题", &["乙 标题", "丙 标题"]);
    cx.simulate_keystrokes("[");
    assert_active_marker(cx, &view, &log, 3, "丙 标题", &["甲 标题", "乙 标题"]);
}
