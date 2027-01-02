#![cfg(feature = "gpui-test-support")]
//! Task 8：画布文本编辑与 IME 决策门（0.7.0 恢复路径：宿主模态回写）。

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers as GpuiModifiers, MouseButton, MouseDownEvent, TestAppContext,
    VisualTestContext, point, px,
};
use klinegp_core::{
    Bar, DataPoint, InputEvent, Key, Layer, Modifiers as CoreModifiers, OverlayId, OverlayKind,
    Period, Prim, Series, SymbolId, Theme,
};
use klinegp_gpui::{
    ChartConfig, ChartEvent, ChartEventListener, KLineChartView, RestoreOptions, apply_workspace,
    capture_workspace,
};

const SYMBOL: &str = "TASK8-OVERLAY-TEXT-EDIT";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn make_series() -> Series {
    let bars: Vec<Bar> = (0..120)
        .map(|index| {
            let close = 100.0 + (index % 17) as f64 * 0.25;
            Bar {
                ts: BASE_TS + index as i64 * STEP,
                open: close,
                high: close + 0.4,
                low: close - 0.4,
                close,
                volume: 1_000.0 + index as f64,
            }
        })
        .collect();
    Series::from_closed(SymbolId(SYMBOL.to_owned()), Period::Min1, bars).expect("valid series")
}

fn open_view(cx: &TestAppContext) -> (Entity<KLineChartView>, VisualTestContext) {
    let mut app = cx.clone();
    let (view, visual) = app.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(), ChartConfig::single_pane(), Theme::dark(), cx)
    });
    let visual = visual.clone();
    (view, visual)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn snapshot<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn point_at(index: f64, price: f64) -> DataPoint {
    DataPoint {
        time_ms: BASE_TS as f64 + index * STEP as f64,
        price,
    }
}

fn create_text(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    kind: OverlayKind,
    text: &str,
) -> OverlayId {
    let id = view
        .update(cx, |view, cx| {
            view.create_overlay(kind, [point_at(12.0, 101.0)], cx)
        })
        .expect("create textual overlay");
    assert!(view.update(cx, |view, cx| view.set_overlay_text(id, text, cx)));
    id
}

fn overlay_text(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    id: OverlayId,
) -> Option<String> {
    snapshot(cx, view, |view| {
        view.overlays()
            .iter()
            .find(|overlay| overlay.id == id)
            .and_then(|overlay| overlay.text.clone())
    })
}

fn history_depth(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> (usize, usize) {
    snapshot(cx, view, |view| view.history_depth())
}

fn revision(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> u64 {
    snapshot(cx, view, |view| view.state().revision())
}

fn editing(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<OverlayId> {
    snapshot(cx, view, |view| view.editing_overlay_text())
}

fn capture_events(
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

fn close_events(events: &[ChartEvent], id: OverlayId) -> Vec<bool> {
    events
        .iter()
        .filter_map(|event| match event {
            ChartEvent::OverlayTextEditClosed { overlay, committed } if *overlay == id => {
                Some(*committed)
            }
            _ => None,
        })
        .collect()
}

#[gpui::test]
fn text_edit_requires_visible_unlocked_text_overlay(cx: &mut TestAppContext) {
    let (view, mut cx) = open_view(cx);
    let annotation = create_text(&mut cx, &view, OverlayKind::SimpleAnnotation, "旧标注");
    let tag = create_text(&mut cx, &view, OverlayKind::SimpleTag, "旧标签");
    let line = view
        .update(&mut cx, |view, cx| {
            view.create_overlay(
                OverlayKind::TrendLine,
                [point_at(10.0, 100.0), point_at(30.0, 102.0)],
                cx,
            )
        })
        .expect("create trend line");
    let hidden = create_text(&mut cx, &view, OverlayKind::SimpleAnnotation, "隐藏");
    assert!(view.update(&mut cx, |view, cx| {
        view.set_overlay_visible(hidden, false, cx)
    }));
    let locked = create_text(&mut cx, &view, OverlayKind::SimpleTag, "锁定");
    assert!(view.update(&mut cx, |view, cx| {
        view.set_overlay_locked(locked, true, cx)
    }));
    draw(&mut cx);
    let events = capture_events(&mut cx, &view);
    let _ = take_events(&events);

    for rejected in [line, hidden, locked, OverlayId(9_999)] {
        assert!(
            !view.update(&mut cx, |view, cx| view
                .begin_overlay_text_edit(rejected, cx)),
            "rejected target {rejected:?} must not enter edit"
        );
    }
    assert_eq!(editing(&mut cx, &view), None);
    assert!(take_events(&events).is_empty());

    assert!(view.update(&mut cx, |view, cx| {
        view.begin_overlay_text_edit(annotation, cx)
    }));
    assert_eq!(editing(&mut cx, &view), Some(annotation));
    let begun = take_events(&events);
    assert_eq!(
        begun,
        vec![ChartEvent::OverlayTextEditRequested {
            overlay: annotation,
            current_text: "旧标注".to_owned(),
        }]
    );

    // 已在编辑中时再次请求（同一对象或其他对象）不重复改状态、不重复派发。
    assert!(!view.update(&mut cx, |view, cx| {
        view.begin_overlay_text_edit(annotation, cx)
    }));
    assert!(!view.update(&mut cx, |view, cx| view.begin_overlay_text_edit(tag, cx)));
    assert!(take_events(&events).is_empty());

    // 编辑期间阻止撤销/重做与平移/滚轮手势。
    let before_history = history_depth(&mut cx, &view);
    let before_revision = revision(&mut cx, &view);
    assert!(!view.update(&mut cx, |view, cx| view.undo(cx)));
    assert!(!view.update(&mut cx, |view, cx| view.redo(cx)));
    assert_eq!(history_depth(&mut cx, &view), before_history);
    assert_eq!(revision(&mut cx, &view), before_revision);
    let viewport_before = snapshot(&mut cx, &view, |view| view.viewport());
    let consumed = view.update(&mut cx, |view, cx| {
        view.handle_input_event(
            InputEvent::Key {
                key: Key::ArrowRight,
                modifiers: CoreModifiers::default(),
            },
            cx,
        )
    });
    assert!(!consumed);
    let consumed = view.update(&mut cx, |view, cx| {
        view.handle_input_event(
            InputEvent::Wheel {
                pos: klinegp_core::Point { x: 10.0, y: 10.0 },
                delta_x: 0.0,
                delta_y: -3.0,
            },
            cx,
        )
    });
    assert!(!consumed);
    assert_eq!(
        snapshot(&mut cx, &view, |view| view.viewport()),
        viewport_before
    );
    assert_eq!(revision(&mut cx, &view), before_revision);
    assert_eq!(editing(&mut cx, &view), Some(annotation));
    assert!(take_events(&events).is_empty());

    assert!(view.update(&mut cx, |view, cx| view.cancel_overlay_text_edit(cx)));
    assert_eq!(editing(&mut cx, &view), None);
    assert!(!view.update(&mut cx, |view, cx| view.cancel_overlay_text_edit(cx)));
    assert_eq!(close_events(&take_events(&events), annotation), vec![false]);
}

#[gpui::test]
fn commit_validates_and_creates_one_history_entry(cx: &mut TestAppContext) {
    let (view, mut cx) = open_view(cx);
    let id = create_text(&mut cx, &view, OverlayKind::SimpleAnnotation, "旧文本");
    draw(&mut cx);
    let events = capture_events(&mut cx, &view);
    let _ = take_events(&events);
    assert!(view.update(&mut cx, |view, cx| view.begin_overlay_text_edit(id, cx)));
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::OverlayTextEditRequested {
            overlay: id,
            current_text: "旧文本".to_owned(),
        }]
    );

    let before_history = history_depth(&mut cx, &view);
    let before_revision = revision(&mut cx, &view);
    let too_long = "长".repeat(161);
    for invalid in [
        String::new(),
        "   ".to_owned(),
        "第一行\n第二行".to_owned(),
        "控制\u{7}字符".to_owned(),
        too_long,
    ] {
        assert!(
            !view.update(&mut cx, |view, cx| view
                .commit_overlay_text_edit(id, invalid, cx)),
            "invalid text must be rejected"
        );
        assert_eq!(editing(&mut cx, &view), Some(id));
        assert_eq!(overlay_text(&mut cx, &view, id).as_deref(), Some("旧文本"));
        assert_eq!(history_depth(&mut cx, &view), before_history);
        assert_eq!(revision(&mut cx, &view), before_revision);
    }
    assert!(take_events(&events).is_empty());
    // 编辑中只能提交当前对象。
    let other = create_text(&mut cx, &view, OverlayKind::SimpleTag, "另一个");
    draw(&mut cx);
    let _ = take_events(&events);
    assert!(!view.update(&mut cx, |view, cx| {
        view.commit_overlay_text_edit(other, "越权", cx)
    }));
    assert_eq!(editing(&mut cx, &view), Some(id));

    let valid = "中文标注 🚀 mixed";
    let history_before_commit = history_depth(&mut cx, &view);
    assert!(view.update(&mut cx, |view, cx| {
        view.commit_overlay_text_edit(id, valid, cx)
    }));
    assert_eq!(editing(&mut cx, &view), None);
    assert_eq!(overlay_text(&mut cx, &view, id).as_deref(), Some(valid));
    let after = history_depth(&mut cx, &view);
    assert_eq!(after.0, history_before_commit.0 + 1);
    assert_eq!(after.1, 0);
    let committed_events = take_events(&events);
    assert_eq!(close_events(&committed_events, id), vec![true]);
    let overlay_index = committed_events
        .iter()
        .position(|event| matches!(event, ChartEvent::OverlaysChanged { .. }))
        .expect("OverlaysChanged after commit");
    let closed_index = committed_events
        .iter()
        .position(|event| {
            matches!(
                event,
                ChartEvent::OverlayTextEditClosed {
                    committed: true,
                    ..
                }
            )
        })
        .expect("OverlayTextEditClosed after commit");
    assert!(overlay_index < closed_index);
    // 取消后已无编辑态。
    assert!(
        !view.update(&mut cx, |view, cx| view.commit_overlay_text_edit(
            id,
            "再提交",
            cx
        ))
    );
    assert!(!view.update(&mut cx, |view, cx| view.cancel_overlay_text_edit(cx)));

    // 一次撤销恢复原文；重做恢复新文。
    assert!(view.update(&mut cx, |view, cx| view.undo(cx)));
    assert_eq!(overlay_text(&mut cx, &view, id).as_deref(), Some("旧文本"));
    let after_undo = history_depth(&mut cx, &view);
    assert_eq!(after_undo.0, history_before_commit.0);
    assert_eq!(after_undo.1, 1);
    assert!(view.update(&mut cx, |view, cx| view.redo(cx)));
    assert_eq!(overlay_text(&mut cx, &view, id).as_deref(), Some(valid));
    let _ = take_events(&events);

    // 提交与当前相同的文本：关闭编辑，无历史/状态变化，Closed committed=false。
    let history_same = history_depth(&mut cx, &view);
    let revision_same = revision(&mut cx, &view);
    assert!(view.update(&mut cx, |view, cx| view.begin_overlay_text_edit(id, cx)));
    let _ = take_events(&events);
    assert!(view.update(&mut cx, |view, cx| {
        view.commit_overlay_text_edit(id, valid, cx)
    }));
    assert_eq!(editing(&mut cx, &view), None);
    assert_eq!(history_depth(&mut cx, &view), history_same);
    assert_eq!(revision(&mut cx, &view), revision_same);
    assert_eq!(close_events(&take_events(&events), id), vec![false]);

    // 取消不写回，也不产生历史。
    assert!(view.update(&mut cx, |view, cx| view.begin_overlay_text_edit(id, cx)));
    let _ = take_events(&events);
    let revision_cancel = revision(&mut cx, &view);
    assert!(view.update(&mut cx, |view, cx| view.cancel_overlay_text_edit(cx)));
    assert_eq!(editing(&mut cx, &view), None);
    assert_eq!(overlay_text(&mut cx, &view, id).as_deref(), Some(valid));
    assert_eq!(history_depth(&mut cx, &view), history_same);
    assert_eq!(revision(&mut cx, &view), revision_cancel);
    assert_eq!(close_events(&take_events(&events), id), vec![false]);
}

#[derive(Clone, Copy, Debug)]
enum CancelCause {
    Escape,
    OutsideClick,
    Hide,
    Lock,
    Delete,
    WorkspaceRestore,
}

fn run_cancel_case(cause: CancelCause, cx: &mut TestAppContext) {
    let (view, mut cx) = open_view(cx);
    draw(&mut cx);
    // 先给视图焦点，使 Escape 走真实 on_key_down 路径。
    let focus_point = point(px(200.0), px(200.0));
    cx.simulate_mouse_move(focus_point, None, GpuiModifiers::none());
    cx.simulate_mouse_down(focus_point, MouseButton::Left, GpuiModifiers::none());
    cx.simulate_mouse_up(focus_point, MouseButton::Left, GpuiModifiers::none());
    draw(&mut cx);

    let id = create_text(
        &mut cx,
        &view,
        OverlayKind::SimpleAnnotation,
        "不会提交的半成品",
    );
    draw(&mut cx);
    let envelope = match cause {
        CancelCause::WorkspaceRestore => snapshot(&mut cx, &view, |view| {
            capture_workspace(view).expect("workspace captures")
        }),
        _ => snapshot(&mut cx, &view, |view| {
            capture_workspace(view).expect("workspace captures")
        }),
    };
    let events = capture_events(&mut cx, &view);
    let _ = take_events(&events);
    assert!(view.update(&mut cx, |view, cx| view.begin_overlay_text_edit(id, cx)));
    let _ = take_events(&events);
    assert_eq!(editing(&mut cx, &view), Some(id));
    let history_before = history_depth(&mut cx, &view);
    let revision_before = revision(&mut cx, &view);

    match cause {
        CancelCause::Escape => {
            cx.simulate_keystrokes("escape");
            draw(&mut cx);
        }
        CancelCause::OutsideClick => {
            let at = point(px(300.0), px(260.0));
            cx.simulate_mouse_move(at, None, GpuiModifiers::none());
            cx.simulate_mouse_down(at, MouseButton::Left, GpuiModifiers::none());
            draw(&mut cx);
            cx.simulate_mouse_up(at, MouseButton::Left, GpuiModifiers::none());
            draw(&mut cx);
        }
        CancelCause::Hide => {
            assert!(view.update(&mut cx, |view, cx| view.set_overlay_visible(id, false, cx)));
        }
        CancelCause::Lock => {
            assert!(view.update(&mut cx, |view, cx| view.set_overlay_locked(id, true, cx)));
        }
        CancelCause::Delete => {
            assert!(view.update(&mut cx, |view, cx| view.remove_overlay(id, cx)));
        }
        CancelCause::WorkspaceRestore => {
            let applied = view.update(&mut cx, |view, cx| {
                apply_workspace(view, cx, &envelope, &RestoreOptions::default())
            });
            assert!(
                applied.is_ok(),
                "workspace restore must succeed: {applied:?}"
            );
        }
    }

    assert_eq!(
        editing(&mut cx, &view),
        None,
        "case {cause:?} must clear edit state"
    );
    let after_events = take_events(&events);
    assert_eq!(
        close_events(&after_events, id),
        vec![false],
        "case {cause:?} must emit exactly one Closed(false)"
    );
    assert!(
        !after_events.iter().any(|event| matches!(
            event,
            ChartEvent::OverlayTextEditClosed {
                committed: true,
                ..
            }
        )),
        "case {cause:?} must never emit committed=true"
    );
    match cause {
        CancelCause::Hide => {
            assert_eq!(
                overlay_text(&mut cx, &view, id).as_deref(),
                Some("不会提交的半成品")
            );
            assert!(!snapshot(&mut cx, &view, |view| {
                view.overlays()
                    .iter()
                    .find(|o| o.id == id)
                    .expect("still there")
                    .visible
            }));
        }
        CancelCause::Lock => {
            assert_eq!(
                overlay_text(&mut cx, &view, id).as_deref(),
                Some("不会提交的半成品")
            );
            assert!(snapshot(&mut cx, &view, |view| {
                view.overlays()
                    .iter()
                    .find(|o| o.id == id)
                    .expect("still there")
                    .locked
            }));
        }
        CancelCause::Delete => {
            assert_eq!(overlay_text(&mut cx, &view, id), None);
        }
        CancelCause::WorkspaceRestore => {
            // 工作区恢复按既有契约清空 Overlay 编辑历史与选择，但文本内容与快照一致。
            assert_eq!(
                overlay_text(&mut cx, &view, id).as_deref(),
                Some("不会提交的半成品")
            );
            assert_eq!(history_depth(&mut cx, &view), (0, 0));
        }
        CancelCause::Escape | CancelCause::OutsideClick => {
            assert_eq!(
                overlay_text(&mut cx, &view, id).as_deref(),
                Some("不会提交的半成品")
            );
            assert_eq!(history_depth(&mut cx, &view), history_before);
            assert_eq!(revision(&mut cx, &view), revision_before);
        }
    }
    assert!(!view.update(&mut cx, |view, cx| view.cancel_overlay_text_edit(cx)));
    assert!(
        take_events(&events).is_empty(),
        "no duplicate Closed on second cancel"
    );
    // 失败/无关调用不再重复派发。
    let _ = view.update(&mut cx, |view, cx| view.undo(cx));
}

#[gpui::test]
fn outside_click_escape_and_object_removal_cancel(cx: &mut TestAppContext) {
    for cause in [
        CancelCause::Escape,
        CancelCause::OutsideClick,
        CancelCause::Hide,
        CancelCause::Lock,
        CancelCause::Delete,
        CancelCause::WorkspaceRestore,
    ] {
        run_cancel_case(cause, cx);
    }
}

#[gpui::test]
fn focus_loss_keeps_edit_state_for_host_modal_writeback(cx: &mut TestAppContext) {
    let (view, mut cx) = open_view(cx);
    draw(&mut cx);
    let id = create_text(&mut cx, &view, OverlayKind::SimpleAnnotation, "主机旧值");
    draw(&mut cx);
    let events = capture_events(&mut cx, &view);
    let _ = take_events(&events);
    assert!(view.update(&mut cx, |view, cx| view.begin_overlay_text_edit(id, cx)));
    assert_eq!(editing(&mut cx, &view), Some(id));
    let history_before = history_depth(&mut cx, &view);

    // 宿主模态窗口通常位于独立窗口；打开它会让图表失焦，但编辑会话必须保留，
    // 以便宿主稍后调用 commit_overlay_text_edit / cancel_overlay_text_edit。
    view.update(&mut cx, |view, cx| {
        let _ = view.handle_input_event(InputEvent::FocusLost, cx);
    });
    draw(&mut cx);
    assert_eq!(editing(&mut cx, &view), Some(id));
    let focus_lost_events = take_events(&events);
    assert!(
        !focus_lost_events
            .iter()
            .any(|event| matches!(event, ChartEvent::OverlayTextEditClosed { .. })),
        "focus loss must not close the pending host-modal edit session: {focus_lost_events:?}"
    );
    assert!(
        !focus_lost_events.iter().any(|event| matches!(
            event,
            ChartEvent::OverlaysChanged { .. } | ChartEvent::HistoryChanged { .. }
        )),
        "focus loss must not change overlays or history: {focus_lost_events:?}"
    );
    assert_eq!(
        overlay_text(&mut cx, &view, id).as_deref(),
        Some("主机旧值")
    );
    assert_eq!(history_depth(&mut cx, &view), history_before);

    let committed = view.update(&mut cx, |view, cx| {
        view.commit_overlay_text_edit(id, "宿主模态回写", cx)
    });
    assert!(committed);
    assert_eq!(editing(&mut cx, &view), None);
    assert_eq!(
        overlay_text(&mut cx, &view, id).as_deref(),
        Some("宿主模态回写")
    );
    assert_eq!(history_depth(&mut cx, &view).0, history_before.0 + 1);
    let committed_events = take_events(&events);
    assert_eq!(close_events(&committed_events, id), vec![true]);
    assert!(
        committed_events
            .iter()
            .any(|event| matches!(event, ChartEvent::OverlaysChanged { .. }))
    );
}

#[gpui::test]
fn failed_workspace_restore_keeps_edit_state_until_cancelled(cx: &mut TestAppContext) {
    let (view, mut cx) = open_view(cx);
    let id = create_text(&mut cx, &view, OverlayKind::SimpleTag, "保持编辑");
    draw(&mut cx);
    let events = capture_events(&mut cx, &view);
    let _ = take_events(&events);
    let mut envelope = snapshot(&mut cx, &view, |view| {
        capture_workspace(view).expect("workspace captures")
    });
    envelope.panes[0].height_ratio = 0.0;
    assert!(view.update(&mut cx, |view, cx| view.begin_overlay_text_edit(id, cx)));
    let _ = take_events(&events);
    let result = view.update(&mut cx, |view, cx| {
        apply_workspace(view, cx, &envelope, &RestoreOptions::default())
    });
    assert!(result.is_err(), "invalid workspace must be rejected");
    assert_eq!(editing(&mut cx, &view), Some(id));
    assert!(take_events(&events).is_empty());
    assert!(view.update(&mut cx, |view, cx| view.cancel_overlay_text_edit(cx)));
    assert_eq!(close_events(&take_events(&events), id), vec![false]);
}

#[gpui::test]
fn double_click_text_overlay_requests_host_edit(cx: &mut TestAppContext) {
    let (view, mut cx) = open_view(cx);
    let id = create_text(&mut cx, &view, OverlayKind::SimpleTag, "双击标签");
    draw(&mut cx);
    let events = capture_events(&mut cx, &view);
    let _ = take_events(&events);
    let center = snapshot(&mut cx, &view, |view| {
        let scene = view.scene_for_tests().expect("scene cached");
        scene
            .prims
            .iter()
            .find_map(|item| match (&item.prim, item.layer) {
                (Prim::Text { text, pos, .. }, Layer::Overlay) if text.as_str() == "双击标签" => {
                    Some((pos.x, pos.y))
                }
                _ => None,
            })
            .expect("overlay text prim")
    });
    let at = point(px(center.0 as f32), px(center.1 as f32));
    cx.simulate_event(MouseDownEvent {
        position: at,
        button: MouseButton::Left,
        modifiers: GpuiModifiers::none(),
        click_count: 2,
        first_mouse: false,
    });
    draw(&mut cx);
    assert_eq!(editing(&mut cx, &view), Some(id));
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::OverlayTextEditRequested {
            overlay: id,
            current_text: "双击标签".to_owned(),
        }]
    );
    assert_eq!(
        snapshot(&mut cx, &view, |view| view.interaction()),
        klinegp_core::Interaction::Idle
    );
    cx.simulate_mouse_up(at, MouseButton::Left, GpuiModifiers::none());
    draw(&mut cx);
    assert_eq!(editing(&mut cx, &view), Some(id));
    assert_eq!(
        snapshot(&mut cx, &view, |view| view.interaction()),
        klinegp_core::Interaction::Idle
    );
}

struct HostModal {
    open: bool,
    overlay: Option<OverlayId>,
    buffer: String,
    request: Option<(OverlayId, String)>,
}

impl HostModal {
    fn new() -> Self {
        Self {
            open: false,
            overlay: None,
            buffer: String::new(),
            request: None,
        }
    }

    fn on_event(&mut self, event: &ChartEvent) {
        match event {
            ChartEvent::OverlayTextEditRequested {
                overlay,
                current_text,
            } => {
                self.open = true;
                self.overlay = Some(*overlay);
                self.buffer = current_text.clone();
                self.request = Some((*overlay, current_text.clone()));
            }
            ChartEvent::OverlayTextEditClosed { overlay, .. } if self.overlay == Some(*overlay) => {
                self.open = false;
                self.overlay = None;
            }
            _ => {}
        }
    }

    fn set_buffer(&mut self, text: &str) {
        self.buffer = text.to_owned();
    }
}

#[gpui::test]
fn host_modal_example_completes_request_commit_and_cancel_roundtrip(cx: &mut TestAppContext) {
    let (view, mut cx) = open_view(cx);
    let id = create_text(&mut cx, &view, OverlayKind::SimpleAnnotation, "主机旧值");
    draw(&mut cx);
    let modal = Arc::new(Mutex::new(HostModal::new()));
    let events = Arc::new(Mutex::new(Vec::new()));
    let modal_sink = Arc::clone(&modal);
    let event_sink = Arc::clone(&events);
    let listener = ChartEventListener::new().with_handler(move |event| {
        event_sink.lock().expect("event lock").push(event.clone());
        modal_sink.lock().expect("modal lock").on_event(event);
    });
    assert!(cx.update(|_, cx| view.update(cx, |view, _| view.set_event_listener(listener))));

    assert!(view.update(&mut cx, |view, cx| view.begin_overlay_text_edit(id, cx)));
    {
        let modal_state = modal.lock().expect("modal lock");
        assert!(modal_state.open);
        assert_eq!(modal_state.request, Some((id, "主机旧值".to_owned())));
    }
    // 宿主模态输入框可自由组合多字节文本；View 不承担 IME 组合。
    modal
        .lock()
        .expect("modal lock")
        .set_buffer("宿主模态回写：中文 🚀");
    let history_before = history_depth(&mut cx, &view);
    // 关键：模态状态锁不得跨越 View 事件派发，否则事件回调再次加锁会死锁。
    let (overlay, text) = {
        let modal_state = modal.lock().expect("modal lock");
        (
            modal_state.overlay.expect("modal has target"),
            modal_state.buffer.clone(),
        )
    };
    let committed = view.update(&mut cx, |view, cx| {
        view.commit_overlay_text_edit(overlay, text, cx)
    });
    assert!(committed);
    {
        let modal_state = modal.lock().expect("modal lock");
        assert!(!modal_state.open, "Closed(true) closes host modal");
        assert_eq!(modal_state.overlay, None);
    }
    assert_eq!(editing(&mut cx, &view), None);
    assert_eq!(
        overlay_text(&mut cx, &view, id).as_deref(),
        Some("宿主模态回写：中文 🚀")
    );
    assert_eq!(history_depth(&mut cx, &view).0, history_before.0 + 1);
    let committed_events = take_events(&events);
    assert_eq!(close_events(&committed_events, id), vec![true]);
    assert!(
        committed_events
            .iter()
            .any(|event| matches!(event, ChartEvent::OverlaysChanged { .. }))
    );

    // 第二次打开模态，输入半成品后取消：不写回、不增历史。
    assert!(view.update(&mut cx, |view, cx| view.begin_overlay_text_edit(id, cx)));
    modal.lock().expect("modal lock").set_buffer("半成品");
    let before_cancel_history = history_depth(&mut cx, &view);
    let cancelled = view.update(&mut cx, |view, cx| view.cancel_overlay_text_edit(cx));
    assert!(cancelled);
    assert!(!modal.lock().expect("modal lock").open);
    assert_eq!(
        overlay_text(&mut cx, &view, id).as_deref(),
        Some("宿主模态回写：中文 🚀")
    );
    assert_eq!(history_depth(&mut cx, &view), before_cancel_history);
    assert_eq!(close_events(&take_events(&events), id), vec![false]);
}
