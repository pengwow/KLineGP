//! P4 多 pane 交互验收测试（计划 §4.5、§8）。

use klinegp_core::geometry::{Point, Rect};
use klinegp_core::input::{
    Action, ChartState, CrosshairState, InputEvent, InputOutcome, Interaction, InteractionContext,
    InteractionMachine, Key, Modifiers, MouseButton, PaneInteractionContext,
    WHEEL_ZOOM_SENSITIVITY,
};
use klinegp_core::layout::{
    ChartLayout, Pane, PaneId, PaneKind, SolvedLayout, YAxis, YAxisId, YAxisSide, solve_layout,
};
use klinegp_core::scale::{PriceScaleMode, Viewport, clamp_viewport, x_to_index, zoom_at};

const LEN: usize = 50;
const BW: f64 = 10.0;
const RATIO: f64 = 0.08;

fn right_linear() -> YAxis {
    YAxis {
        reverse: false,
        range: klinegp_core::AxisRange::Auto,
        id: YAxisId::PRIMARY,
        side: YAxisSide::Right,
        inside: false,
        mode: PriceScaleMode::Linear,
    }
}

fn two_pane_layout() -> ChartLayout {
    ChartLayout {
        panes: vec![
            Pane {
                id: PaneId(0),
                kind: PaneKind::Main,
                height_ratio: 1.0,
                y_axes: vec![right_linear()],
                indicators: vec![],
            },
            Pane {
                id: PaneId(1),
                kind: PaneKind::Volume,
                height_ratio: 1.0,
                y_axes: vec![right_linear()],
                indicators: vec![],
            },
        ],
        x_axis_height: 28.0,
        y_axis_width: 76.0,
        gap: 0.0,
    }
}

/// 两个 pane 各 100px：pane 0 plot = (0,0,424,100)，pane 1 plot = (0,100,424,100)。
fn two_solved() -> SolvedLayout {
    let solved = solve_layout(&two_pane_layout(), Rect::new(0.0, 0.0, 500.0, 228.0));
    assert_eq!(solved.panes.len(), 2);
    assert_eq!(solved.panes[0].plot, Rect::new(0.0, 0.0, 424.0, 100.0));
    assert_eq!(solved.panes[1].plot, Rect::new(0.0, 100.0, 424.0, 100.0));
    assert_eq!(solved.x_axis, Rect::new(0.0, 200.0, 424.0, 28.0));
    solved
}

/// 两 pane 各 100px、中间 gap 10px：pane 1 的 plot 为 y ∈ [110, 210]。
fn gap_solved() -> SolvedLayout {
    let layout = ChartLayout {
        gap: 10.0,
        ..two_pane_layout()
    };
    let solved = solve_layout(&layout, Rect::new(0.0, 0.0, 500.0, 238.0));
    assert_eq!(solved.panes[0].plot, Rect::new(0.0, 0.0, 424.0, 100.0));
    assert_eq!(solved.panes[1].plot, Rect::new(0.0, 110.0, 424.0, 100.0));
    solved
}

/// 左右轴不同导致 pane plot 宽度不同：主图 plot 宽 400，副图 plot 宽 450。
fn asymmetric_solved() -> SolvedLayout {
    let layout = ChartLayout {
        panes: vec![
            Pane {
                id: PaneId(0),
                kind: PaneKind::Main,
                height_ratio: 1.0,
                y_axes: vec![
                    YAxis {
                        reverse: false,
                        range: klinegp_core::AxisRange::Auto,
                        id: YAxisId::PRIMARY,
                        side: YAxisSide::Left,
                        inside: false,
                        mode: PriceScaleMode::Linear,
                    },
                    YAxis {
                        reverse: false,
                        range: klinegp_core::AxisRange::Auto,
                        id: YAxisId(1),
                        side: YAxisSide::Right,
                        inside: false,
                        mode: PriceScaleMode::Linear,
                    },
                ],
                indicators: vec![],
            },
            Pane {
                id: PaneId(1),
                kind: PaneKind::Volume,
                height_ratio: 1.0,
                y_axes: vec![right_linear()],
                indicators: vec![],
            },
        ],
        x_axis_height: 28.0,
        y_axis_width: 50.0,
        gap: 0.0,
    };
    let solved = solve_layout(&layout, Rect::new(0.0, 0.0, 500.0, 228.0));
    assert_eq!(solved.panes[0].plot, Rect::new(50.0, 0.0, 400.0, 100.0));
    assert_eq!(solved.panes[1].plot, Rect::new(0.0, 100.0, 450.0, 100.0));
    solved
}

fn point(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn state_at(right: f64) -> ChartState {
    ChartState::new(
        Viewport {
            right,
            bar_width: BW,
            right_padding_ratio: RATIO,
        },
        false,
    )
}

fn key_event(key: Key) -> InputEvent {
    InputEvent::Key {
        key,
        modifiers: Modifiers::default(),
    }
}

fn viewport_action(outcome: &InputOutcome) -> Option<Viewport> {
    outcome.actions.iter().find_map(|action| match action {
        Action::SetViewport(viewport) => Some(*viewport),
        _ => None,
    })
}

fn crosshair_action(outcome: &InputOutcome) -> Option<Option<CrosshairState>> {
    outcome.actions.iter().find_map(|action| match action {
        Action::SetCrosshair(crosshair) => Some(*crosshair),
        _ => None,
    })
}

fn apply(state: &mut ChartState, outcome: &InputOutcome) -> bool {
    state.apply_actions(outcome.actions.iter().copied())
}

fn assert_close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: actual {actual} != expected {expected} (tol {tolerance})"
    );
}

fn pctx<'a>(solved: &'a SolvedLayout, series_len: usize) -> PaneInteractionContext<'a> {
    PaneInteractionContext { solved, series_len }
}

#[test]
fn single_pane_layout_matches_handle_for_event_sequence() {
    let solved = solve_layout(
        &ChartLayout::single_main(),
        Rect::new(0.0, 0.0, 500.0, 300.0),
    );
    let plot = solved.panes[0].plot;
    assert_eq!(plot, Rect::new(0.0, 0.0, 424.0, 272.0));
    let handle_ctx = InteractionContext {
        plot,
        series_len: LEN,
    };
    let layout_ctx = pctx(&solved, LEN);
    let events = [
        InputEvent::MouseMove {
            pos: point(100.0, 50.0),
            pressed: None,
        },
        InputEvent::MouseDown {
            pos: point(100.0, 50.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        InputEvent::MouseMove {
            pos: point(70.0, 50.0),
            pressed: Some(MouseButton::Left),
        },
        InputEvent::MouseMove {
            pos: point(60.0, 60.0),
            pressed: Some(MouseButton::Left),
        },
        InputEvent::MouseUp {
            pos: point(60.0, 60.0),
            button: MouseButton::Left,
        },
        InputEvent::Wheel {
            pos: point(200.0, 120.0),
            delta_x: 0.0,
            delta_y: -40.0,
        },
        InputEvent::MouseMove {
            pos: point(300.0, 200.0),
            pressed: None,
        },
        key_event(Key::ArrowLeft),
        key_event(Key::Plus),
        key_event(Key::End),
        key_event(Key::Home),
        key_event(Key::Escape),
        InputEvent::MouseMove {
            pos: point(10.0, 10.0),
            pressed: None,
        },
        InputEvent::Leave,
        InputEvent::FocusLost,
    ];
    let mut state_handle = state_at(30.0);
    let mut state_layout = state_at(30.0);
    let mut machine_handle = InteractionMachine::new();
    let mut machine_layout = InteractionMachine::new();
    for event in events {
        let handle_out = machine_handle.handle(&state_handle, &handle_ctx, event);
        let layout_out = machine_layout.handle_layout(&state_layout, &layout_ctx, event);
        assert_eq!(handle_out, layout_out, "outcome differs for {event:?}");
        assert_eq!(machine_handle.interaction(), machine_layout.interaction());
        assert_eq!(
            machine_handle.has_pending_pan(),
            machine_layout.has_pending_pan()
        );
        assert_eq!(machine_handle.is_panning(), machine_layout.is_panning());
        let changed_handle = apply(&mut state_handle, &handle_out);
        let changed_layout = apply(&mut state_layout, &layout_out);
        assert_eq!(changed_handle, changed_layout);
        assert_eq!(state_handle, state_layout);
    }
    assert_eq!(state_handle, state_layout);
    assert_eq!(state_handle.crosshair(), None);
    assert!(machine_layout.is_idle());
}

#[test]
fn hover_in_sub_pane_sets_crosshair_y_inside_that_pane() {
    let solved = two_solved();
    let ctx = pctx(&solved, LEN);
    let mut state = state_at(30.0);
    let mut machine = InteractionMachine::new();
    let sub_plot = solved.panes[1].plot;
    let pos = point(100.0, 150.0);
    let out = machine.handle_layout(&state, &ctx, InputEvent::MouseMove { pos, pressed: None });
    assert!(out.consumed);
    let expected_index = x_to_index(&state.viewport(), pos.x, sub_plot)
        .round()
        .clamp(0.0, (LEN - 1) as f64) as usize;
    assert_eq!(
        out.actions,
        vec![Action::SetCrosshair(Some(CrosshairState {
            index: expected_index,
            y: 150.0,
        }))]
    );
    assert_eq!(
        machine.interaction(),
        Interaction::Crosshair {
            snapped_index: expected_index as i64
        }
    );
    assert!(apply(&mut state, &out));
    let crosshair = state.crosshair().expect("crosshair must be set");
    assert_eq!(crosshair.y, 150.0);
    assert!(crosshair.y >= sub_plot.top());
    assert!(crosshair.y <= sub_plot.bottom());
    assert!(crosshair.y > solved.panes[0].plot.bottom());
}

#[test]
fn hover_on_price_axis_gap_or_x_axis_hides_crosshair() {
    let solved = two_solved();
    let ctx = pctx(&solved, LEN);
    let mut state = state_at(30.0);
    let mut machine = InteractionMachine::new();

    let hover_in_sub = InputEvent::MouseMove {
        pos: point(100.0, 150.0),
        pressed: None,
    };
    let out = machine.handle_layout(&state, &ctx, hover_in_sub);
    assert!(apply(&mut state, &out));
    assert!(state.crosshair().is_some());

    // 右侧价格轴（x > plot.right）不命中任何 pane。
    let out = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(450.0, 150.0),
            pressed: None,
        },
    );
    assert!(
        out.consumed,
        "clearing an existing crosshair consumes hover"
    );
    assert!(out.actions.contains(&Action::SetCrosshair(None)));
    assert!(machine.is_idle());
    assert!(apply(&mut state, &out));
    assert_eq!(state.crosshair(), None);

    // 无 crosshair 且未命中：不消费、无动作。
    let out = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(450.0, 150.0),
            pressed: None,
        },
    );
    assert!(!out.consumed);
    assert!(out.actions.is_empty());

    // 重新悬停到副 pane 后移到时间轴（y > 200）：清除 crosshair。
    let out = machine.handle_layout(&state, &ctx, hover_in_sub);
    assert!(apply(&mut state, &out));
    assert!(state.crosshair().is_some());
    let out = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(100.0, 210.0),
            pressed: None,
        },
    );
    assert!(out.consumed);
    assert!(out.actions.contains(&Action::SetCrosshair(None)));
    assert!(machine.is_idle());
    assert!(apply(&mut state, &out));
    assert_eq!(state.crosshair(), None);

    // gap 区域悬停：清掉 crosshair 且不产生新 crosshair。
    let gap = gap_solved();
    let gap_ctx = pctx(&gap, LEN);
    let mut gap_state = state_at(30.0);
    let mut gap_machine = InteractionMachine::new();
    let hover_sub = InputEvent::MouseMove {
        pos: point(100.0, 150.0),
        pressed: None,
    };
    let out = gap_machine.handle_layout(&gap_state, &gap_ctx, hover_sub);
    assert!(apply(&mut gap_state, &out));
    assert!(gap_state.crosshair().is_some());
    let out = gap_machine.handle_layout(
        &gap_state,
        &gap_ctx,
        InputEvent::MouseMove {
            pos: point(100.0, 105.0),
            pressed: None,
        },
    );
    assert!(out.consumed);
    assert!(out.actions.contains(&Action::SetCrosshair(None)));
    assert!(gap_machine.is_idle());
    assert!(apply(&mut gap_state, &out));
    assert_eq!(gap_state.crosshair(), None);
}

#[test]
fn drag_in_sub_pane_pans_by_the_same_amount_as_main_pane() {
    let solved = two_solved();
    let ctx = pctx(&solved, LEN);

    let run = |start: Point,
               end: Point|
     -> (InputOutcome, InputOutcome, ChartState, InteractionMachine) {
        let mut state = state_at(30.0);
        let mut machine = InteractionMachine::new();
        let down = machine.handle_layout(
            &state,
            &ctx,
            InputEvent::MouseDown {
                pos: start,
                button: MouseButton::Left,
                modifiers: Default::default(),
            },
        );
        let moved = machine.handle_layout(
            &state,
            &ctx,
            InputEvent::MouseMove {
                pos: end,
                pressed: Some(MouseButton::Left),
            },
        );
        let _ = apply(&mut state, &down);
        let _ = apply(&mut state, &moved);
        (down, moved, state, machine)
    };

    // 主图 pane 0 与副图 pane 1：同样的 dx = -50 应产生相同视口。
    let (_, main_move, _main_state, _) = run(point(200.0, 50.0), point(150.0, 50.0));
    let (_, sub_move, sub_state, mut sub_machine) = run(point(200.0, 150.0), point(150.0, 150.0));
    assert_eq!(main_move, sub_move);
    let viewport = viewport_action(&sub_move).expect("drag must emit SetViewport");
    let expected = clamp_viewport(
        Viewport {
            right: 30.0 - (150.0 - 200.0) / BW,
            ..state_at(30.0).viewport()
        },
        LEN,
        solved.panes[1].plot.width,
    );
    assert_close(viewport.right, expected.right, 1e-12, "panned right");
    assert_close(viewport.bar_width, expected.bar_width, 1e-12, "bar_width");
    assert_eq!(sub_state.viewport(), viewport);
    assert_eq!(sub_state.crosshair(), None);
    assert!(matches!(
        sub_machine.interaction(),
        Interaction::Panning { .. }
    ));

    // 跨 pane：在副图按下，拖到主图区域仍按 down 起点公式平移。
    let (_, cross_move, _, _) = run(point(200.0, 150.0), point(150.0, 50.0));
    assert_eq!(viewport_action(&cross_move), Some(viewport));
    assert!(cross_move.consumed);

    // 松开左键结束 Panning，不因松手改变 viewport。
    let mixed = sub_machine.handle_layout(
        &sub_state,
        &ctx,
        InputEvent::MouseUp {
            pos: point(150.0, 150.0),
            button: MouseButton::Left,
        },
    );
    assert!(mixed.consumed);
    assert!(viewport_action(&mixed).is_none());
    assert!(sub_machine.is_idle());
    assert!(!sub_machine.has_pending_pan());
}

#[test]
fn drag_uses_plot_recorded_at_mouse_down_when_crossing_panes() {
    let solved = asymmetric_solved();
    let ctx = pctx(&solved, LEN);
    let sub_plot = solved.panes[1].plot;
    assert_eq!(solved.panes[0].plot.width, 400.0);
    assert_eq!(sub_plot.width, 450.0);
    // 副图宽 450、BW=10：max_right = 49 + 0.08 * 45 = 52.6（主图宽 400 时为 52.2）。
    let max_right = 49.0 + RATIO * sub_plot.width / BW;
    assert_close(max_right, 52.6, 1e-12, "fixture max_right");
    // 起始 right=50：拖动后 candidate=55 会被 clamp 到 max_right（取决于记录的 plot 宽）。
    let mut state = state_at(50.0);
    let mut machine = InteractionMachine::new();
    let down = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    assert!(down.consumed);
    assert!(machine.has_pending_pan());
    // 向上拖入主图（主图 plot 宽 400）：clamp 仍须使用 down 时记录的副图宽 450。
    let moved = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(150.0, 50.0),
            pressed: Some(MouseButton::Left),
        },
    );
    assert!(moved.consumed);
    let viewport = viewport_action(&moved).expect("drag must emit SetViewport");
    assert_close(
        viewport.right,
        max_right,
        1e-9,
        "clamped with recorded pane width",
    );
    assert!(machine.is_panning());
    let _ = apply(&mut state, &moved);
    assert_eq!(state.viewport().right, max_right);

    // 阈值内的 pending 移动也使用 down 时记录的 pane plot：
    // 在主图底边按下后向上? 这里从副图底边附近（y=101）按下并移动 2px 到主图区域。
    let mut pending_machine = InteractionMachine::new();
    let _ = pending_machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(100.0, 101.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let in_pending = pending_machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(100.0, 99.0),
            pressed: Some(MouseButton::Left),
        },
    );
    // 距离 2px <= 3px：仍是 pending，不进入 Panning；y=99 位于主图而非记录的副图。
    assert!(pending_machine.has_pending_pan());
    assert!(!pending_machine.is_panning());
    assert!(in_pending.consumed);
    assert!(viewport_action(&in_pending).is_none());
    assert!(pending_machine.is_idle());
}

#[test]
fn wheel_in_sub_pane_zooms_about_pointer_and_keeps_anchor() {
    let solved = two_solved();
    let ctx = pctx(&solved, LEN);
    let sub_plot = solved.panes[1].plot;
    let mut state = state_at(30.0);
    let mut machine = InteractionMachine::new();
    let before = state.viewport();
    let pos = point(150.0, 150.0);
    let out = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::Wheel {
            pos,
            delta_x: 0.0,
            delta_y: -100.0,
        },
    );
    assert!(out.consumed);
    let viewport = viewport_action(&out).expect("wheel must emit SetViewport");
    let factor = (100.0 * WHEEL_ZOOM_SENSITIVITY).exp();
    let expected = clamp_viewport(
        zoom_at(&before, pos.x, factor, sub_plot),
        LEN,
        sub_plot.width,
    );
    assert_close(viewport.right, expected.right, 1e-12, "wheel right");
    assert_close(
        viewport.bar_width,
        expected.bar_width,
        1e-12,
        "wheel bar_width",
    );
    assert_close(
        x_to_index(&viewport, pos.x, sub_plot),
        x_to_index(&before, pos.x, sub_plot),
        1e-9,
        "wheel anchor index must not drift",
    );
    assert!(apply(&mut state, &out));

    // 价格轴 / 时间轴上滚轮：不命中 pane -> 不消费。
    for pos in [point(450.0, 150.0), point(100.0, 210.0), point(-1.0, 150.0)] {
        let out = machine.handle_layout(
            &state,
            &ctx,
            InputEvent::Wheel {
                pos,
                delta_x: 0.0,
                delta_y: -100.0,
            },
        );
        assert!(!out.consumed, "pos {pos:?}");
        assert!(out.actions.is_empty());
    }

    // 零 / 非有限滚动量、空数据：不消费。
    for (delta_y, series_len) in [(0.0, LEN), (f64::NAN, LEN), (-100.0, 0)] {
        let ctx_l = pctx(&solved, series_len);
        let out = machine.handle_layout(
            &state,
            &ctx_l,
            InputEvent::Wheel {
                pos,
                delta_x: 0.0,
                delta_y,
            },
        );
        assert!(!out.consumed, "delta_y {delta_y} len {series_len}");
        assert!(out.actions.is_empty());
    }

    // pending pan 期间滚轮被忽略。
    let mut pending = InteractionMachine::new();
    let down = pending.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos,
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    assert!(down.consumed);
    let out = pending.handle_layout(
        &state,
        &ctx,
        InputEvent::Wheel {
            pos,
            delta_x: 0.0,
            delta_y: -100.0,
        },
    );
    assert!(!out.consumed);
    assert!(out.actions.is_empty());
    assert!(pending.has_pending_pan());
}

#[test]
fn wheel_in_sub_pane_with_crosshair_recomputes_crosshair_in_same_pane() {
    let solved = two_solved();
    let ctx = pctx(&solved, LEN);
    let sub_plot = solved.panes[1].plot;
    let mut state = state_at(30.0);
    let mut machine = InteractionMachine::new();
    let pos = point(350.0, 150.0);
    let hover = machine.handle_layout(&state, &ctx, InputEvent::MouseMove { pos, pressed: None });
    assert!(apply(&mut state, &hover));
    assert!(state.crosshair().is_some());
    let out = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::Wheel {
            pos,
            delta_x: 0.0,
            delta_y: -100.0,
        },
    );
    let viewport = viewport_action(&out).expect("wheel viewport");
    let expected_index = x_to_index(&viewport, pos.x, sub_plot)
        .round()
        .clamp(0.0, (LEN - 1) as f64) as usize;
    let crosshair = crosshair_action(&out)
        .expect("wheel with crosshair must emit SetCrosshair")
        .expect("crosshair must be Some");
    assert_eq!(crosshair.index, expected_index);
    assert_eq!(crosshair.y, 150.0);
    assert!(crosshair.y >= sub_plot.top() && crosshair.y <= sub_plot.bottom());
    assert_eq!(
        machine.interaction(),
        Interaction::Crosshair {
            snapped_index: expected_index as i64
        }
    );
    assert!(apply(&mut state, &out));
    assert_eq!(state.crosshair(), Some(crosshair));
}

#[test]
fn keyboard_uses_main_pane_plot_for_navigation_and_zoom() {
    let solved = asymmetric_solved();
    let ctx = pctx(&solved, LEN);
    let main_plot = solved.panes[0].plot;
    assert_eq!(main_plot.width, 400.0);
    assert_eq!(solved.panes[1].plot.width, 450.0);
    let mut state = state_at(40.0);
    let mut machine = InteractionMachine::new();

    // 先在副 pane 悬停出 crosshair，确认键盘仍按主图宽度导航并清 crosshair。
    let hover = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(100.0, 150.0),
            pressed: None,
        },
    );
    assert!(apply(&mut state, &hover));
    assert!(state.crosshair().is_some());

    let out = machine.handle_layout(&state, &ctx, key_event(Key::ArrowLeft));
    assert!(out.consumed);
    let viewport = viewport_action(&out).expect("ArrowLeft must emit viewport");
    assert_close(
        viewport.right,
        40.0 - 0.1 * main_plot.width / BW,
        1e-12,
        "ArrowLeft uses main plot width (400)",
    );
    assert!(out.actions.contains(&Action::SetCrosshair(None)));
    assert!(machine.is_idle());
    assert!(apply(&mut state, &out));
    assert_eq!(state.crosshair(), None);

    // Plus 以主图 plot 中心为锚点缩放。
    let before = state.viewport();
    let out = machine.handle_layout(&state, &ctx, key_event(Key::Plus));
    assert!(out.consumed);
    let viewport = viewport_action(&out).expect("Plus must emit viewport");
    let anchor = main_plot.left() + main_plot.width / 2.0;
    let expected = clamp_viewport(
        zoom_at(&before, anchor, 1.2, main_plot),
        LEN,
        main_plot.width,
    );
    assert_close(viewport.right, expected.right, 1e-12, "Plus right");
    assert_close(
        viewport.bar_width,
        expected.bar_width,
        1e-12,
        "Plus bar_width",
    );
    assert!(apply(&mut state, &out));

    // PageDown 一屏也按主图宽度；Home / End 使用主图 clamp。
    let before = state.viewport();
    let out = machine.handle_layout(&state, &ctx, key_event(Key::PageDown));
    let viewport = viewport_action(&out).expect("PageDown viewport");
    let expected = clamp_viewport(
        Viewport {
            right: before.right + main_plot.width / before.bar_width,
            ..before
        },
        LEN,
        main_plot.width,
    );
    assert_close(viewport.right, expected.right, 1e-12, "PageDown right");
    assert!(apply(&mut state, &out));

    let out = machine.handle_layout(&state, &ctx, key_event(Key::Home));
    let viewport = viewport_action(&out).expect("Home viewport");
    let expected = clamp_viewport(state.viewport(), LEN, main_plot.width);
    let n_vis = main_plot.width / expected.bar_width;
    let max_right = (LEN - 1) as f64 + expected.right_padding_ratio * n_vis;
    let min_right = ((1.0 - 0.30) * n_vis).min(max_right);
    assert_close(viewport.right, min_right, 1e-12, "Home min right");
    assert!(apply(&mut state, &out));

    // Delete / Other / Enter / Backspace / Tab 在 P3 语义下不消费、无动作。
    for key in [
        Key::Delete,
        Key::Other,
        Key::Enter,
        Key::Backspace,
        Key::Tab,
    ] {
        let out = machine.handle_layout(&state, &ctx, key_event(key));
        assert!(!out.consumed, "{key:?}");
        assert!(out.actions.is_empty(), "{key:?}");
    }
}

#[test]
fn mouse_down_hits_only_pane_plots_and_records_pending() {
    let solved = two_solved();
    let ctx = pctx(&solved, LEN);
    let state = state_at(30.0);

    for pos in [
        point(450.0, 150.0), // 右侧价格轴
        point(100.0, 210.0), // 底部时间轴
        point(-1.0, 50.0),   // 外部
        point(100.0, 201.0), // x 轴
    ] {
        let mut machine = InteractionMachine::new();
        let out = machine.handle_layout(
            &state,
            &ctx,
            InputEvent::MouseDown {
                pos,
                button: MouseButton::Left,
                modifiers: Default::default(),
            },
        );
        assert!(!out.consumed, "pos {pos:?}");
        assert!(out.actions.is_empty());
        assert!(!machine.has_pending_pan());
        assert!(machine.is_idle());
    }

    let mut machine = InteractionMachine::new();
    let out = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(100.0, 150.0),
            button: MouseButton::Right,
            modifiers: Default::default(),
        },
    );
    assert!(!out.consumed);
    assert!(!machine.has_pending_pan());

    let empty = pctx(&solved, 0);
    let out = machine.handle_layout(
        &state,
        &empty,
        InputEvent::MouseDown {
            pos: point(100.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    assert!(!out.consumed);
    assert!(!machine.has_pending_pan());

    // 副 pane 内左键按下：记录 pending，不产生动作，Interaction 仍 Idle。
    let out = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(100.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    assert!(out.consumed);
    assert!(out.actions.is_empty());
    assert!(machine.has_pending_pan());
    assert!(machine.has_active_pointer_session());
    assert!(machine.is_idle());
    assert_eq!(machine.interaction(), Interaction::Idle);

    // 已有 pending 时再次在 plot 内按下：仍消费但不创建第二个 pending。
    let again = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    assert!(again.consumed);
    assert!(machine.has_pending_pan());
}

#[test]
fn mouse_up_without_drag_sets_crosshair_in_pointer_pane_or_clears_outside() {
    let solved = two_solved();
    let ctx = pctx(&solved, LEN);
    let mut state = state_at(30.0);
    let mut machine = InteractionMachine::new();
    let down = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(100.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    assert!(down.consumed);
    let up = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseUp {
            pos: point(100.0, 152.0),
            button: MouseButton::Left,
        },
    );
    assert!(up.consumed);
    assert!(!machine.has_pending_pan());
    let crosshair = crosshair_action(&up)
        .expect("pending click must emit SetCrosshair")
        .expect("crosshair must be Some");
    assert_eq!(crosshair.y, 152.0);
    assert!(crosshair.y >= solved.panes[1].plot.top());
    assert!(crosshair.y <= solved.panes[1].plot.bottom());
    let expected_index = x_to_index(&state.viewport(), 100.0, solved.panes[1].plot)
        .round()
        .clamp(0.0, (LEN - 1) as f64) as usize;
    assert_eq!(crosshair.index, expected_index);
    assert!(apply(&mut state, &up));
    assert_eq!(state.crosshair(), Some(crosshair));

    // pending 点击但松开在价格轴上：不在任何 pane plot 内 -> 清除 crosshair 并回 Idle。
    let mut other = InteractionMachine::new();
    let mut other_state = state_at(30.0);
    let _ = other_state.apply(Action::SetCrosshair(Some(CrosshairState {
        index: 2,
        y: 60.0,
    })));
    assert!(
        other
            .handle_layout(
                &other_state,
                &ctx,
                InputEvent::MouseDown {
                    pos: point(100.0, 150.0),
                    button: MouseButton::Left,
                    modifiers: Default::default(),
                },
            )
            .consumed
    );
    let up = other.handle_layout(
        &other_state,
        &ctx,
        InputEvent::MouseUp {
            pos: point(450.0, 150.0),
            button: MouseButton::Left,
        },
    );
    assert!(up.consumed);
    assert!(up.actions.contains(&Action::SetCrosshair(None)));
    assert!(other.is_idle());
    assert!(!other.has_pending_pan());
    assert!(apply(&mut other_state, &up));
    assert_eq!(other_state.crosshair(), None);
}

#[test]
fn leave_focus_escape_clear_state_and_empty_layout_is_safe() {
    let solved = two_solved();
    let ctx = pctx(&solved, LEN);
    for event in [InputEvent::Leave, InputEvent::FocusLost] {
        let mut state = state_at(30.0);
        let mut machine = InteractionMachine::new();
        let hover = machine.handle_layout(
            &state,
            &ctx,
            InputEvent::MouseMove {
                pos: point(100.0, 150.0),
                pressed: None,
            },
        );
        assert!(apply(&mut state, &hover));
        assert!(state.crosshair().is_some());
        let _ = machine.handle_layout(
            &state,
            &ctx,
            InputEvent::MouseDown {
                pos: point(100.0, 150.0),
                button: MouseButton::Left,
                modifiers: Default::default(),
            },
        );
        assert!(machine.has_pending_pan());
        let out = machine.handle_layout(&state, &ctx, event);
        assert!(out.consumed);
        assert!(out.actions.contains(&Action::SetCrosshair(None)));
        assert!(machine.is_idle());
        assert!(!machine.has_pending_pan());
        assert!(!machine.has_active_pointer_session());
        assert!(apply(&mut state, &out));
        assert_eq!(state.crosshair(), None);
    }

    // Escape 清 pending 与 crosshair。
    let mut state = state_at(30.0);
    let mut machine = InteractionMachine::new();
    let hover = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(100.0, 150.0),
            pressed: None,
        },
    );
    assert!(apply(&mut state, &hover));
    let _ = machine.handle_layout(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(100.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let out = machine.handle_layout(&state, &ctx, key_event(Key::Escape));
    assert!(out.consumed);
    assert!(out.actions.contains(&Action::SetCrosshair(None)));
    assert!(machine.is_idle());
    assert!(!machine.has_pending_pan());

    // 无 pane 的 SolvedLayout：所有事件按零 Rect 处理，不 panic。
    let empty = SolvedLayout {
        panes: vec![],
        x_axis: Rect::new(0.0, 0.0, 0.0, 0.0),
        available: Rect::new(0.0, 0.0, 500.0, 228.0),
    };
    let empty_ctx = pctx(&empty, LEN);
    let mut state = state_at(30.0);
    let _ = state.apply(Action::SetCrosshair(Some(CrosshairState {
        index: 3,
        y: 50.0,
    })));
    let mut machine = InteractionMachine::new();
    let out = machine.handle_layout(
        &state,
        &empty_ctx,
        InputEvent::MouseMove {
            pos: point(100.0, 100.0),
            pressed: None,
        },
    );
    assert!(out.consumed, "must clear an existing crosshair");
    assert!(out.actions.contains(&Action::SetCrosshair(None)));
    assert!(machine.is_idle());
    assert!(apply(&mut state, &out));
    assert_eq!(state.crosshair(), None);

    for event in [
        InputEvent::MouseMove {
            pos: point(100.0, 100.0),
            pressed: None,
        },
        InputEvent::MouseDown {
            pos: point(100.0, 100.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        InputEvent::MouseUp {
            pos: point(100.0, 100.0),
            button: MouseButton::Left,
        },
        InputEvent::Wheel {
            pos: point(100.0, 100.0),
            delta_x: 0.0,
            delta_y: -10.0,
        },
        key_event(Key::ArrowLeft),
        key_event(Key::Plus),
    ] {
        let out = machine.handle_layout(&state, &empty_ctx, event);
        assert!(!out.consumed, "{event:?}");
        assert!(out.actions.is_empty(), "{event:?}");
    }
    let out = machine.handle_layout(&state, &empty_ctx, key_event(Key::Escape));
    assert!(out.consumed);
    let out = machine.handle_layout(&state, &empty_ctx, InputEvent::Leave);
    assert!(out.consumed);
}

#[test]
fn handle_layout_nonfinite_events_and_tiny_layout_do_not_panic() {
    let solved = two_solved();
    let ctx = pctx(&solved, LEN);
    let mut state = state_at(30.0);
    let mut machine = InteractionMachine::new();
    let events = [
        InputEvent::MouseMove {
            pos: point(f64::NAN, 10.0),
            pressed: None,
        },
        InputEvent::MouseMove {
            pos: point(10.0, f64::INFINITY),
            pressed: Some(MouseButton::Left),
        },
        InputEvent::MouseDown {
            pos: point(f64::NAN, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        InputEvent::MouseUp {
            pos: point(10.0, f64::NAN),
            button: MouseButton::Left,
        },
        InputEvent::Wheel {
            pos: point(100.0, 150.0),
            delta_x: 0.0,
            delta_y: f64::MAX,
        },
        InputEvent::Wheel {
            pos: point(100.0, 150.0),
            delta_x: 0.0,
            delta_y: -f64::MAX,
        },
    ];
    for event in events {
        let out = machine.handle_layout(&state, &ctx, event);
        for action in &out.actions {
            if let Action::SetViewport(viewport) = action {
                assert!(viewport.right.is_finite());
                assert!(viewport.bar_width.is_finite() && viewport.bar_width > 0.0);
                assert!(viewport.right_padding_ratio.is_finite());
            }
            if let Action::SetCrosshair(Some(crosshair)) = action {
                assert!(crosshair.y.is_finite());
                assert!(crosshair.y >= solved.panes[1].plot.top());
                assert!(crosshair.y <= solved.panes[1].plot.bottom());
            }
        }
        let _ = apply(&mut state, &out);
    }

    // 极小布局 / 无效 available：无 pane 或 0 尺寸 pane，所有事件不 panic。
    let tiny = solve_layout(&two_pane_layout(), Rect::new(0.0, 0.0, 10.0, 10.0));
    let tiny_ctx = pctx(&tiny, LEN);
    for event in [
        InputEvent::MouseMove {
            pos: point(5.0, 5.0),
            pressed: None,
        },
        InputEvent::MouseDown {
            pos: point(5.0, 5.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        InputEvent::Wheel {
            pos: point(5.0, 5.0),
            delta_x: 0.0,
            delta_y: -100.0,
        },
        key_event(Key::ArrowLeft),
        key_event(Key::Plus),
        InputEvent::Leave,
    ] {
        let _ = machine.handle_layout(&state, &tiny_ctx, event);
    }
    let invalid = solve_layout(&two_pane_layout(), Rect::new(0.0, 0.0, 0.0, 0.0));
    let invalid_ctx = pctx(&invalid, LEN);
    let _ = machine.handle_layout(
        &state,
        &invalid_ctx,
        InputEvent::MouseMove {
            pos: point(0.0, 0.0),
            pressed: None,
        },
    );
}

#[test]
fn data_changed_still_accepts_main_plot_context() {
    let solved = two_solved();
    let main_plot = solved.panes[0].plot;
    let mut state = ChartState::new(
        Viewport {
            right: 1.0,
            bar_width: BW,
            right_padding_ratio: RATIO,
        },
        true,
    );
    let mut machine = InteractionMachine::new();
    let ctx = InteractionContext {
        plot: main_plot,
        series_len: 60,
    };
    let out = machine.data_changed(&state, &ctx);
    assert!(!out.consumed);
    let viewport = viewport_action(&out).expect("auto-follow must emit SetViewport");
    let expected = clamp_viewport(
        Viewport {
            right: f64::NAN,
            bar_width: BW,
            right_padding_ratio: RATIO,
        },
        60,
        main_plot.width,
    );
    assert_close(viewport.right, expected.right, 1e-12, "follow right");
    assert!(apply(&mut state, &out));
    assert_eq!(state.viewport(), viewport);
}
