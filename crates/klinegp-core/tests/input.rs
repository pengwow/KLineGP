//! P3 交互状态机验收测试（规划 §2.3 的逐条行为）。

use klinegp_core::geometry::{Point, Rect};
use klinegp_core::scale::{
    Viewport, auto_follow_right, clamp_viewport, index_to_x, is_auto_follow, x_to_index, zoom_at,
};
use klinegp_core::{
    Action, ChartState, CrosshairState, InputEvent, InputOutcome, Interaction, InteractionContext,
    InteractionMachine, Key, Modifiers, MouseButton, WHEEL_ZOOM_SENSITIVITY,
};

const LEN: usize = 50;
const BW: f64 = 10.0;
const WIDTH: f64 = 400.0;
const HEIGHT: f64 = 300.0;
const RATIO: f64 = 0.08;

fn plot() -> Rect {
    Rect::new(0.0, 0.0, WIDTH, HEIGHT)
}

fn narrow_plot() -> Rect {
    Rect::new(0.0, 0.0, 100.0, 300.0)
}

fn ctx() -> InteractionContext {
    InteractionContext {
        plot: plot(),
        series_len: LEN,
    }
}

fn ctx_len(series_len: usize) -> InteractionContext {
    InteractionContext {
        plot: plot(),
        series_len,
    }
}

fn ctx_with_plot(plot: Rect, series_len: usize) -> InteractionContext {
    InteractionContext { plot, series_len }
}

fn point(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn initial_viewport() -> Viewport {
    clamp_viewport(
        Viewport {
            right: f64::NAN,
            bar_width: BW,
            right_padding_ratio: RATIO,
        },
        LEN,
        WIDTH,
    )
}

fn state() -> ChartState {
    ChartState::new(initial_viewport(), true)
}

/// 不自动跟随的 400px 宽状态，right 由调用方给出。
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

/// 100px 宽绘图区（n_vis=10）的状态。
fn narrow_state_at(right: f64, auto_follow: bool) -> ChartState {
    ChartState::new(
        Viewport {
            right,
            bar_width: BW,
            right_padding_ratio: RATIO,
        },
        auto_follow,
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

fn has_clear_crosshair(outcome: &InputOutcome) -> bool {
    outcome
        .actions
        .iter()
        .any(|action| matches!(action, Action::SetCrosshair(None)))
}

fn has_auto_follow(outcome: &InputOutcome, value: bool) -> bool {
    outcome
        .actions
        .iter()
        .any(|action| matches!(action, Action::SetAutoFollow(v) if *v == value))
}

fn apply_outcome(state: &mut ChartState, outcome: &InputOutcome) -> bool {
    state.apply_actions(outcome.actions.iter().copied())
}

fn assert_close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: actual {actual} != expected {expected} (tol {tolerance})"
    );
}

#[test]
fn state_new_normalizes_nonfinite_fields_and_preserves_finite_right() {
    let bad = Viewport {
        right: f64::NAN,
        bar_width: f64::NAN,
        right_padding_ratio: f64::NAN,
    };
    let state = ChartState::new(bad, true);
    assert_eq!(state.revision(), 0);
    assert_eq!(state.crosshair(), None);
    assert!(state.auto_follow());
    assert_eq!(state.viewport(), clamp_viewport(bad, 0, 0.0));

    let finite = Viewport {
        right: 17.25,
        bar_width: BW,
        right_padding_ratio: RATIO,
    };
    let kept = ChartState::new(finite, false);
    assert_eq!(kept.viewport(), finite);
    assert!(!kept.auto_follow());
}

#[test]
fn apply_bumps_revision_only_when_state_really_changes() {
    let mut state = state();
    assert_eq!(state.revision(), 0);
    assert!(!state.apply(Action::SetAutoFollow(true)));
    assert_eq!(state.revision(), 0);

    let next = Viewport {
        bar_width: 12.0,
        ..state.viewport()
    };
    assert!(state.apply(Action::SetViewport(next)));
    assert_eq!(state.revision(), 1);
    assert_eq!(state.viewport(), next);

    let crosshair = CrosshairState { index: 3, y: 2.5 };
    assert!(state.apply(Action::SetCrosshair(Some(crosshair))));
    assert_eq!(state.revision(), 2);
    assert!(!state.apply(Action::SetCrosshair(Some(crosshair))));
    assert_eq!(state.revision(), 2);
    assert!(!state.apply(Action::SetAutoFollow(true)));
    assert_eq!(state.revision(), 2);
    assert_eq!(state.crosshair(), Some(crosshair));
}

#[test]
fn apply_actions_bumps_for_each_real_change_and_reports_any() {
    let mut state = state();
    let next = Viewport {
        bar_width: 11.0,
        ..state.viewport()
    };
    let crosshair = CrosshairState { index: 7, y: 9.0 };
    let changed = state.apply_actions([
        Action::SetViewport(next),
        Action::SetAutoFollow(false),
        Action::SetCrosshair(Some(crosshair)),
        Action::SetAutoFollow(false),
    ]);
    assert!(changed);
    assert_eq!(state.revision(), 3);
    assert!(!state.apply_actions([Action::SetViewport(next)]));
    assert_eq!(state.revision(), 3);
}

#[test]
fn is_auto_follow_checks_target_tolerance_and_invalid_inputs() {
    let vp = initial_viewport();
    assert!(is_auto_follow(&vp, LEN, WIDTH));
    let panned = Viewport {
        right: vp.right - 1.0,
        ..vp
    };
    assert!(!is_auto_follow(&panned, LEN, WIDTH));

    assert!(is_auto_follow(
        &Viewport {
            right: vp.right + 5e-7,
            ..vp
        },
        LEN,
        WIDTH
    ));
    assert!(!is_auto_follow(
        &Viewport {
            right: vp.right + 1e-3,
            ..vp
        },
        LEN,
        WIDTH
    ));
    assert!(!is_auto_follow(
        &Viewport {
            right: f64::NAN,
            ..vp
        },
        LEN,
        WIDTH
    ));
    assert!(!is_auto_follow(
        &Viewport {
            bar_width: 0.0,
            ..vp
        },
        LEN,
        WIDTH
    ));
    assert!(!is_auto_follow(&vp, LEN, f64::NAN));
    assert!(!is_auto_follow(&vp, LEN, 0.0));
    assert!(!is_auto_follow(
        &Viewport {
            right_padding_ratio: f64::NAN,
            ..vp
        },
        LEN,
        WIDTH
    ));
    // 空序列的自动跟随目标是 right=0。
    assert!(is_auto_follow(&Viewport { right: 0.0, ..vp }, 0, WIDTH));
}

#[test]
fn mouse_down_ignored_outside_plot_other_button_empty_or_nonfinite() {
    let state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let ignored = [
        InputEvent::MouseDown {
            pos: point(-1.0, 10.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
        InputEvent::MouseDown {
            pos: point(10.0, 10.0),
            button: MouseButton::Right,
            modifiers: Default::default(),
        },
        InputEvent::MouseDown {
            pos: point(f64::NAN, 10.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    ];
    for event in ignored {
        let outcome = machine.handle(&state, &ctx, event);
        assert!(!outcome.consumed);
        assert!(outcome.actions.is_empty());
        assert!(!machine.has_pending_pan());
        assert!(machine.is_idle());
    }

    let empty = ctx_len(0);
    let outcome = machine.handle(
        &state,
        &empty,
        InputEvent::MouseDown {
            pos: point(10.0, 10.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    assert!(!outcome.consumed);

    let invalid = ctx_with_plot(Rect::new(0.0, 0.0, 0.0, HEIGHT), LEN);
    let outcome = machine.handle(
        &state,
        &invalid,
        InputEvent::MouseDown {
            pos: point(10.0, 10.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    assert!(!outcome.consumed);
    assert!(!machine.has_pending_pan());
}

#[test]
fn mouse_down_in_plot_records_pending_without_actions() {
    let state = state();
    let mut machine = InteractionMachine::new();
    let outcome = machine.handle(
        &state,
        &ctx(),
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    assert!(outcome.consumed);
    assert!(outcome.actions.is_empty());
    assert!(machine.has_pending_pan());
    assert!(machine.has_active_pointer_session());
    assert!(machine.is_idle());
    assert_eq!(machine.interaction(), Interaction::Idle);
}

#[test]
fn drag_threshold_uses_euclidean_distance_and_strictly_greater_than_three() {
    let state = state();
    let ctx = ctx();

    // dx=2.9（2.9px）不进入 Panning。
    let mut machine = InteractionMachine::new();
    machine.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let outcome = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(202.9, 150.0),
            pressed: Some(MouseButton::Left),
        },
    );
    assert!(outcome.consumed);
    assert!(!machine.is_panning());
    assert!(machine.has_pending_pan());
    assert!(viewport_action(&outcome).is_none());

    // 恰好 3.0px 也不进入（严格 > 3.0）。
    let mut exact = InteractionMachine::new();
    exact.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let outcome = exact.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(203.0, 150.0),
            pressed: Some(MouseButton::Left),
        },
    );
    assert!(!exact.is_panning());
    assert!(exact.has_pending_pan());
    assert!(viewport_action(&outcome).is_none());

    // 斜向位移 sqrt(2.2^2 + 2.2^2) = 3.111px > 3.0px，进入 Panning。
    let mut diagonal = InteractionMachine::new();
    diagonal.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let outcome = diagonal.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(202.2, 152.2),
            pressed: Some(MouseButton::Left),
        },
    );
    assert!(diagonal.is_panning());
    assert!(viewport_action(&outcome).is_some());
}

#[test]
fn drag_above_threshold_enters_panning_with_start_anchor_and_expected_right() {
    let state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let start_right = state.viewport().right;
    machine.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let outcome = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(203.1, 150.0),
            pressed: Some(MouseButton::Left),
        },
    );
    assert!(outcome.consumed);
    assert!(machine.is_panning());
    assert!(!machine.has_pending_pan());
    assert!(machine.has_active_pointer_session());
    assert_eq!(
        machine.interaction(),
        Interaction::Panning {
            start_pointer_x: 200.0,
            start_right
        }
    );
    let viewport = viewport_action(&outcome).expect("drag must emit SetViewport");
    let expected = clamp_viewport(
        Viewport {
            right: start_right - 3.1 / BW,
            ..state.viewport()
        },
        LEN,
        WIDTH,
    );
    assert_close(viewport.right, expected.right, 1e-12, "right");
    assert_close(viewport.bar_width, expected.bar_width, 0.0, "bar_width");
    assert_eq!(
        outcome
            .actions
            .iter()
            .filter(|action| matches!(action, Action::SetViewport(_)))
            .count(),
        1
    );
    let mut state = state;
    assert!(apply_outcome(&mut state, &outcome));
    assert!(!state.auto_follow());
}

#[test]
fn drag_uses_down_origin_not_cumulative_dx() {
    let mut state = state_at(45.0);
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    machine.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 100.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let moves = [210.0, 240.0, 180.0, 205.0];
    for x in moves {
        let outcome = machine.handle(
            &state,
            &ctx,
            InputEvent::MouseMove {
                pos: point(x, 100.0),
                pressed: Some(MouseButton::Left),
            },
        );
        let viewport = viewport_action(&outcome).expect("panning move must emit viewport");
        let expected_right = 45.0 - (x - 200.0) / BW;
        assert_close(
            viewport.right,
            expected_right,
            1e-12,
            "right from down origin",
        );
        assert!(apply_outcome(&mut state, &outcome));
    }
    assert_close(state.viewport().right, 44.5, 1e-12, "final right");

    // 回到按下位置时 right 精确回到 start_right，无累计误差。
    let outcome = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(200.0, 100.0),
            pressed: Some(MouseButton::Left),
        },
    );
    assert!(apply_outcome(&mut state, &outcome));
    assert_close(state.viewport().right, 45.0, 1e-12, "returned right");
    assert_eq!(
        machine.interaction(),
        Interaction::Panning {
            start_pointer_x: 200.0,
            start_right: 45.0
        }
    );
}

#[test]
fn drag_clamps_to_min_and_max_and_restores_auto_follow_at_right_edge() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    machine.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 100.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let outcome = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(100_000.0, 100.0),
            pressed: Some(MouseButton::Left),
        },
    );
    let min_viewport = viewport_action(&outcome).expect("must emit min clamp");
    let expected_min = (1.0 - 0.30) * WIDTH / BW;
    assert_close(min_viewport.right, expected_min, 1e-9, "min right");
    assert!(apply_outcome(&mut state, &outcome));
    assert!(!state.auto_follow());
    assert!(!is_auto_follow(&state.viewport(), LEN, WIDTH));

    let outcome = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(-100_000.0, 100.0),
            pressed: Some(MouseButton::Left),
        },
    );
    let max_viewport = viewport_action(&outcome).expect("must emit max clamp");
    let expected_max = (LEN - 1) as f64 + RATIO * WIDTH / BW;
    assert_close(
        max_viewport.right,
        expected_max,
        1e-9,
        "max right including padding",
    );
    assert!(has_auto_follow(&outcome, true));
    assert!(apply_outcome(&mut state, &outcome));
    assert!(state.auto_follow());
    assert!(is_auto_follow(&state.viewport(), LEN, WIDTH));
}

#[test]
fn mouse_up_after_pan_stops_immediately_without_inertia_or_viewport_change() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    machine.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let drag = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(215.0, 150.0),
            pressed: Some(MouseButton::Left),
        },
    );
    assert!(apply_outcome(&mut state, &drag));
    let before_up = state.viewport();

    let up = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseUp {
            pos: point(215.0, 150.0),
            button: MouseButton::Left,
        },
    );
    assert!(up.consumed);
    assert!(viewport_action(&up).is_none());
    assert!(machine.is_idle());
    assert!(!machine.is_panning());
    assert!(!machine.has_pending_pan());
    assert!(!machine.has_active_pointer_session());
    assert!(!apply_outcome(&mut state, &up));
    assert_eq!(state.viewport(), before_up);

    // 松手后的 move 不再平移（既非 Panning 也无 pending）。
    let stray = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(300.0, 150.0),
            pressed: Some(MouseButton::Left),
        },
    );
    assert!(!stray.consumed);
    assert!(stray.actions.is_empty());
    assert_eq!(state.viewport(), before_up);
    assert!(machine.is_idle());
}

#[test]
fn mouse_up_ignored_for_non_left_or_without_pointer_session() {
    let state = state();
    let mut machine = InteractionMachine::new();
    let outcome = machine.handle(
        &state,
        &ctx(),
        InputEvent::MouseUp {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
        },
    );
    assert!(!outcome.consumed);
    assert!(outcome.actions.is_empty());

    machine.handle(
        &state,
        &ctx(),
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let outcome = machine.handle(
        &state,
        &ctx(),
        InputEvent::MouseUp {
            pos: point(200.0, 150.0),
            button: MouseButton::Right,
        },
    );
    assert!(!outcome.consumed);
    assert!(outcome.actions.is_empty());
    assert!(machine.has_pending_pan());
}

#[test]
fn pending_click_updates_crosshair_on_mouse_up_without_viewport_change() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    machine.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let before = state.viewport();
    let up = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseUp {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
        },
    );
    assert!(up.consumed);
    assert!(viewport_action(&up).is_none());
    let crosshair = up
        .actions
        .iter()
        .find_map(|action| match action {
            Action::SetCrosshair(value) => *value,
            _ => None,
        })
        .expect("pending click in plot should set/update crosshair");
    assert_eq!(crosshair.y, 150.0);
    assert_eq!(state.viewport(), before);
    assert!(apply_outcome(&mut state, &up));
    assert_eq!(state.crosshair(), Some(crosshair));
    assert_eq!(
        machine.interaction(),
        Interaction::Crosshair {
            snapped_index: crosshair.index as i64
        }
    );
    assert!(!machine.has_pending_pan());
    assert!(!machine.is_panning());
}

#[test]
fn hover_snaps_round_clamps_index_and_y_frees_inside_plot() {
    // right=45, bw=10, plot=[0,400]：x=5 处连续索引恰为 5.5 → round=6。
    let hover_state = state_at(45.0);
    let mut machine = InteractionMachine::new();
    let outcome = machine.handle(
        &hover_state,
        &ctx(),
        InputEvent::MouseMove {
            pos: point(5.0, 50.0),
            pressed: None,
        },
    );
    assert!(outcome.consumed);
    assert_eq!(
        outcome.actions,
        vec![Action::SetCrosshair(Some(CrosshairState {
            index: 6,
            y: 50.0
        }))]
    );
    assert_eq!(
        machine.interaction(),
        Interaction::Crosshair { snapped_index: 6 }
    );

    // y 自由但必须在 plot 内；底边 y=plot.bottom 被接受。
    let mut machine = InteractionMachine::new();
    let outcome = machine.handle(
        &hover_state,
        &ctx(),
        InputEvent::MouseMove {
            pos: point(0.0, HEIGHT),
            pressed: None,
        },
    );
    let high = viewport_action(&outcome);
    assert!(high.is_none());
    assert_eq!(
        outcome.actions,
        vec![Action::SetCrosshair(Some(CrosshairState {
            index: 5,
            y: HEIGHT
        }))]
    );

    // 自定义 viewport right 很小：左缘连续索引为负，夹到 0。
    let low_state = state_at(5.0);
    let mut machine = InteractionMachine::new();
    let outcome = machine.handle(
        &low_state,
        &ctx(),
        InputEvent::MouseMove {
            pos: point(0.0, 10.0),
            pressed: None,
        },
    );
    assert_eq!(
        outcome.actions,
        vec![Action::SetCrosshair(Some(CrosshairState {
            index: 0,
            y: 10.0
        }))]
    );

    // 自动跟随目标处 right=52.2：右缘 round=52 被夹到 49。
    let auto_state = state();
    let mut machine = InteractionMachine::new();
    let outcome = machine.handle(
        &auto_state,
        &ctx(),
        InputEvent::MouseMove {
            pos: point(WIDTH, 150.0),
            pressed: None,
        },
    );
    assert_eq!(
        outcome.actions,
        vec![Action::SetCrosshair(Some(CrosshairState {
            index: LEN - 1,
            y: 150.0
        }))]
    );
    // 吸附下标对应的 bar 中心 x 在 plot 内。
    let x = index_to_x(&auto_state.viewport(), (LEN - 1) as f64, plot());
    assert!(x >= plot().left() && x <= plot().right());
}

#[test]
fn hover_outside_or_empty_clears_crosshair_and_returns_idle() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let hovered = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(200.0, 150.0),
            pressed: None,
        },
    );
    assert!(apply_outcome(&mut state, &hovered));
    assert!(state.crosshair().is_some());

    let outside = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(-1.0, 150.0),
            pressed: None,
        },
    );
    assert!(outside.consumed);
    assert!(has_clear_crosshair(&outside));
    assert!(machine.is_idle());
    assert!(apply_outcome(&mut state, &outside));
    assert_eq!(state.crosshair(), None);

    // 恢复 crosshair 后，用空数据的 ctx 悬停 → 清 crosshair + Idle。
    let hovered = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(200.0, 150.0),
            pressed: None,
        },
    );
    assert!(apply_outcome(&mut state, &hovered));
    let empty = ctx_len(0);
    let outcome = machine.handle(
        &state,
        &empty,
        InputEvent::MouseMove {
            pos: point(200.0, 150.0),
            pressed: None,
        },
    );
    assert!(has_clear_crosshair(&outcome));
    assert!(machine.is_idle());
    assert!(apply_outcome(&mut state, &outcome));
    assert_eq!(state.crosshair(), None);
}

#[test]
fn hover_same_target_does_not_duplicate_actions() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let first = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(200.0, 150.0),
            pressed: None,
        },
    );
    assert!(!first.actions.is_empty());
    assert!(apply_outcome(&mut state, &first));
    let revision = state.revision();

    let second = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(200.0, 150.0),
            pressed: None,
        },
    );
    assert!(second.consumed);
    assert!(second.actions.is_empty());
    assert!(!apply_outcome(&mut state, &second));
    assert_eq!(state.revision(), revision);
}

#[test]
fn wheel_zoom_keeps_anchor_index_within_one_nanounit_and_updates_auto_follow() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let before_anchor = x_to_index(&state.viewport(), 200.0, plot());
    let outcome = machine.handle(
        &state,
        &ctx,
        InputEvent::Wheel {
            pos: point(200.0, 150.0),
            delta_x: 0.0,
            delta_y: -100.0,
        },
    );
    assert!(outcome.consumed);
    let viewport = viewport_action(&outcome).expect("wheel must emit SetViewport");
    let expected_width = BW * (100.0 * WHEEL_ZOOM_SENSITIVITY).exp();
    assert_close(viewport.bar_width, expected_width, 1e-12, "bar_width");
    assert!(has_auto_follow(&outcome, false));
    assert!(apply_outcome(&mut state, &outcome));
    let after_anchor = x_to_index(&state.viewport(), 200.0, plot());
    assert!(
        (after_anchor - before_anchor).abs() < 1e-9,
        "anchor drift: {after_anchor} vs {before_anchor}"
    );
    assert!(!state.auto_follow());
}

#[test]
fn wheel_validity_and_dragging_filter_consumed_flag() {
    let state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let ignored = [
        InputEvent::Wheel {
            pos: point(-1.0, 100.0),
            delta_x: 0.0,
            delta_y: -10.0,
        },
        InputEvent::Wheel {
            pos: point(200.0, 100.0),
            delta_x: 0.0,
            delta_y: 0.0,
        },
        InputEvent::Wheel {
            pos: point(200.0, 100.0),
            delta_x: 0.0,
            delta_y: f64::NAN,
        },
        InputEvent::Wheel {
            pos: point(f64::NAN, 100.0),
            delta_x: 0.0,
            delta_y: -10.0,
        },
    ];
    for event in ignored {
        let outcome = machine.handle(&state, &ctx, event);
        assert!(!outcome.consumed);
        assert!(outcome.actions.is_empty());
    }

    let empty = ctx_len(0);
    let outcome = machine.handle(
        &state,
        &empty,
        InputEvent::Wheel {
            pos: point(200.0, 100.0),
            delta_x: 0.0,
            delta_y: -10.0,
        },
    );
    assert!(!outcome.consumed);
    assert!(outcome.actions.is_empty());
}

#[test]
fn wheel_is_ignored_while_pan_is_pending_or_panning() {
    let state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    machine.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let wheel = InputEvent::Wheel {
        pos: point(200.0, 150.0),
        delta_x: 0.0,
        delta_y: -25.0,
    };
    let outcome = machine.handle(&state, &ctx, wheel);
    assert!(!outcome.consumed);
    assert!(outcome.actions.is_empty());
    assert!(machine.has_pending_pan());

    let drag = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(205.0, 150.0),
            pressed: Some(MouseButton::Left),
        },
    );
    let mut state = state;
    assert!(apply_outcome(&mut state, &drag));
    assert!(machine.is_panning());
    let outcome = machine.handle(&state, &ctx, wheel);
    assert!(!outcome.consumed);
    assert!(outcome.actions.is_empty());
}

#[test]
fn wheel_at_right_edge_clamps_to_target_and_keeps_auto_follow_true() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let outcome = machine.handle(
        &state,
        &ctx,
        InputEvent::Wheel {
            pos: point(WIDTH, 150.0),
            delta_x: 0.0,
            delta_y: -100.0,
        },
    );
    assert!(outcome.consumed);
    let viewport = viewport_action(&outcome).expect("wheel must emit SetViewport");
    let expected = clamp_viewport(
        zoom_at(
            &state.viewport(),
            WIDTH,
            (100.0 * WHEEL_ZOOM_SENSITIVITY).exp(),
            plot(),
        ),
        LEN,
        WIDTH,
    );
    assert_close(viewport.right, expected.right, 1e-12, "right");
    assert_close(viewport.bar_width, expected.bar_width, 1e-12, "bar_width");
    assert!(!has_auto_follow(&outcome, false));
    assert!(!has_auto_follow(&outcome, true));
    assert!(apply_outcome(&mut state, &outcome));
    assert!(state.auto_follow());
    assert!(is_auto_follow(&state.viewport(), LEN, WIDTH));
}

#[test]
fn wheel_with_crosshair_recomputes_snapped_index_against_new_viewport() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let hover = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(350.0, 140.0),
            pressed: None,
        },
    );
    assert!(apply_outcome(&mut state, &hover));
    let old = state.crosshair().expect("hover must set crosshair");
    let wheel = machine.handle(
        &state,
        &ctx,
        InputEvent::Wheel {
            pos: point(350.0, 140.0),
            delta_x: 0.0,
            delta_y: -100.0,
        },
    );
    assert!(wheel.consumed);
    let viewport = viewport_action(&wheel).expect("wheel must emit viewport");
    let expected_index = x_to_index(&viewport, 350.0, plot())
        .round()
        .clamp(0.0, (LEN - 1) as f64) as usize;
    let crosshair = wheel
        .actions
        .iter()
        .find_map(|action| match action {
            Action::SetCrosshair(value) => *value,
            _ => None,
        })
        .expect("wheel with active crosshair must emit SetCrosshair");
    assert_eq!(crosshair.index, expected_index);
    assert_eq!(crosshair.y, 140.0);
    assert_eq!(
        machine.interaction(),
        Interaction::Crosshair {
            snapped_index: expected_index as i64
        }
    );
    assert!(apply_outcome(&mut state, &wheel));
    assert_eq!(state.crosshair(), Some(crosshair));
    // 锚点不漂移使 index 通常与旧值一致；确保重新产出了动作即可。
    assert_eq!(old.index, crosshair.index);
}

#[test]
fn data_changed_follows_new_data_only_when_auto_follow_is_true() {
    let mut followed = state();
    let mut machine = InteractionMachine::new();
    let outcome = machine.data_changed(&followed, &ctx_len(60));
    assert!(!outcome.consumed);
    let viewport = viewport_action(&outcome).expect("follow must emit SetViewport");
    let expected_right = auto_follow_right(60, BW, WIDTH, RATIO);
    assert_close(viewport.right, expected_right, 1e-12, "follow right");
    assert!(apply_outcome(&mut followed, &outcome));
    assert!(followed.auto_follow());
    assert!(is_auto_follow(&followed.viewport(), 60, WIDTH));

    // len 不变、已在目标 → 无动作。
    let noop = machine.data_changed(&followed, &ctx_len(60));
    assert!(noop.actions.is_empty());
    assert!(!noop.consumed);

    let mut panned = state_at(30.0);
    let before = panned.viewport();
    let outcome = machine.data_changed(&panned, &ctx_len(60));
    assert!(!outcome.consumed);
    assert!(outcome.actions.is_empty(), "{:?}", outcome.actions);
    assert!(!apply_outcome(&mut panned, &outcome));
    assert_eq!(panned.viewport(), before);
    assert!(!panned.auto_follow());
}

#[test]
fn data_changed_clamps_nonfollowing_viewport_and_recomputes_auto_follow() {
    let mut state = state_at(999.0);
    let mut machine = InteractionMachine::new();
    let outcome = machine.data_changed(&state, &ctx());
    let viewport = viewport_action(&outcome).expect("clamp must emit SetViewport");
    let expected = clamp_viewport(state.viewport(), LEN, WIDTH);
    assert_eq!(viewport, expected);
    assert!(has_auto_follow(&outcome, true));
    assert!(apply_outcome(&mut state, &outcome));
    assert_eq!(state.viewport(), expected);
    assert!(state.auto_follow());
}

#[test]
fn data_changed_clears_out_of_range_crosshair_and_resets_interaction() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let hover = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(WIDTH, 150.0),
            pressed: None,
        },
    );
    assert!(apply_outcome(&mut state, &hover));
    assert_eq!(
        state.crosshair(),
        Some(CrosshairState {
            index: LEN - 1,
            y: 150.0
        })
    );
    assert!(matches!(
        machine.interaction(),
        Interaction::Crosshair { snapped_index } if snapped_index == (LEN - 1) as i64
    ));

    let outcome = machine.data_changed(&state, &ctx_len(20));
    assert!(!outcome.consumed);
    assert!(has_clear_crosshair(&outcome));
    assert!(machine.is_idle());
    assert!(!machine.is_panning());
    assert!(!machine.has_pending_pan());
    assert!(!machine.has_active_pointer_session());
    assert!(apply_outcome(&mut state, &outcome));
    assert_eq!(state.crosshair(), None);
}

#[test]
fn data_changed_keeps_crosshair_when_index_still_valid() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let hover = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(200.0, 150.0),
            pressed: None,
        },
    );
    assert!(apply_outcome(&mut state, &hover));
    let before = state.crosshair();
    assert!(before.is_some());
    let outcome = machine.data_changed(&state, &ctx_len(60));
    assert!(!has_clear_crosshair(&outcome));
    assert!(matches!(
        machine.interaction(),
        Interaction::Crosshair { .. }
    ));
    assert!(apply_outcome(&mut state, &outcome));
    assert_eq!(state.crosshair(), before);
}

#[test]
fn data_changed_empty_or_invalid_plot_yields_finite_zero_right_without_panic() {
    let mut empty_state = state();
    let mut machine = InteractionMachine::new();
    let outcome = machine.data_changed(&empty_state, &ctx_len(0));
    assert!(!outcome.consumed);
    let viewport = viewport_action(&outcome).expect("empty data resets right to zero");
    assert_eq!(viewport.right, 0.0);
    assert!(viewport.bar_width.is_finite());
    assert!(viewport.right_padding_ratio.is_finite());
    assert!(apply_outcome(&mut empty_state, &outcome));
    assert_eq!(empty_state.viewport().right, 0.0);

    let invalid = ctx_with_plot(Rect::new(0.0, 0.0, 0.0, HEIGHT), LEN);
    let mut state = state();
    let outcome = machine.data_changed(&state, &invalid);
    for action in &outcome.actions {
        if let Action::SetViewport(viewport) = action {
            assert!(viewport.right.is_finite());
            assert!(viewport.bar_width.is_finite() && viewport.bar_width > 0.0);
            assert!(viewport.right_padding_ratio.is_finite());
            assert_eq!(viewport.right, 0.0);
        }
    }
    assert!(apply_outcome(&mut state, &outcome));
    assert!(state.viewport().right.is_finite());
}

#[test]
fn keyboard_arrows_move_one_tenth_screen_clear_crosshair_and_toggle_auto_follow() {
    let mut state = narrow_state_at(30.0, false);
    let mut machine = InteractionMachine::new();
    let ctx = ctx_with_plot(narrow_plot(), LEN);
    let hover = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(50.0, 120.0),
            pressed: None,
        },
    );
    assert!(apply_outcome(&mut state, &hover));
    assert!(state.crosshair().is_some());

    let outcome = machine.handle(&state, &ctx, key_event(Key::ArrowLeft));
    assert!(outcome.consumed);
    let viewport = viewport_action(&outcome).expect("arrow must emit viewport");
    assert_close(viewport.right, 29.0, 1e-12, "ArrowLeft right");
    assert!(has_clear_crosshair(&outcome));
    assert!(machine.is_idle());
    assert!(apply_outcome(&mut state, &outcome));
    assert_eq!(state.crosshair(), None);
    assert!(!state.auto_follow());

    let outcome = machine.handle(&state, &ctx, key_event(Key::ArrowRight));
    let viewport = viewport_action(&outcome).expect("arrow must emit viewport");
    assert_close(viewport.right, 30.0, 1e-12, "ArrowRight right");
    assert!(apply_outcome(&mut state, &outcome));

    // 在最右端（auto_follow=true）左移 -> false；右移回 max -> true。
    let mut edge = narrow_state_at(49.8, true);
    let outcome = machine.handle(&edge, &ctx, key_event(Key::ArrowLeft));
    assert!(has_auto_follow(&outcome, false));
    assert!(apply_outcome(&mut edge, &outcome));
    assert_close(edge.viewport().right, 48.8, 1e-12, "edge ArrowLeft");
    assert!(!edge.auto_follow());
    let outcome = machine.handle(&edge, &ctx, key_event(Key::ArrowRight));
    assert!(has_auto_follow(&outcome, true));
    assert!(apply_outcome(&mut edge, &outcome));
    assert_close(edge.viewport().right, 49.8, 1e-12, "edge ArrowRight");
    assert!(edge.auto_follow());
}

#[test]
fn keyboard_page_keys_move_one_screen_and_clamp() {
    let mut state = narrow_state_at(30.0, false);
    let mut machine = InteractionMachine::new();
    let ctx = ctx_with_plot(narrow_plot(), LEN);

    let outcome = machine.handle(&state, &ctx, key_event(Key::PageUp));
    assert!(outcome.consumed);
    let viewport = viewport_action(&outcome).expect("PageUp viewport");
    assert_close(viewport.right, 20.0, 1e-12, "PageUp right");
    assert!(apply_outcome(&mut state, &outcome));

    let outcome = machine.handle(&state, &ctx, key_event(Key::PageDown));
    let viewport = viewport_action(&outcome).expect("PageDown viewport");
    assert_close(viewport.right, 30.0, 1e-12, "PageDown right");
    assert!(apply_outcome(&mut state, &outcome));

    let outcome = machine.handle(&state, &ctx, key_event(Key::PageUp));
    assert!(apply_outcome(&mut state, &outcome));
    let outcome = machine.handle(&state, &ctx, key_event(Key::PageUp));
    assert!(apply_outcome(&mut state, &outcome));
    let outcome = machine.handle(&state, &ctx, key_event(Key::PageUp));
    assert!(apply_outcome(&mut state, &outcome));
    assert_close(state.viewport().right, 7.0, 1e-12, "clamped to min");
}

#[test]
fn keyboard_home_end_clamp_to_min_max_and_end_sets_auto_follow() {
    let mut state = narrow_state_at(30.0, false);
    let mut machine = InteractionMachine::new();
    let ctx = ctx_with_plot(narrow_plot(), LEN);
    let outcome = machine.handle(&state, &ctx, key_event(Key::Home));
    assert!(outcome.consumed);
    let viewport = viewport_action(&outcome).expect("Home viewport");
    assert_close(viewport.right, 7.0, 1e-12, "Home min right");
    assert!(!has_auto_follow(&outcome, true));
    assert!(apply_outcome(&mut state, &outcome));
    assert_close(state.viewport().right, 7.0, 1e-12, "Home state");
    assert!(!state.auto_follow());

    let outcome = machine.handle(&state, &ctx, key_event(Key::End));
    let viewport = viewport_action(&outcome).expect("End viewport");
    assert_close(viewport.right, 49.8, 1e-12, "End max right");
    assert!(has_auto_follow(&outcome, true));
    assert!(apply_outcome(&mut state, &outcome));
    assert_close(state.viewport().right, 49.8, 1e-12, "End state");
    assert!(state.auto_follow());
    assert!(is_auto_follow(&state.viewport(), LEN, 100.0));
}

#[test]
fn keyboard_plus_minus_zoom_about_plot_center_and_clear_crosshair() {
    let mut state = narrow_state_at(30.0, false);
    let mut machine = InteractionMachine::new();
    let ctx = ctx_with_plot(narrow_plot(), LEN);
    let hover = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(50.0, 120.0),
            pressed: None,
        },
    );
    assert!(apply_outcome(&mut state, &hover));
    let before = state.viewport();
    let anchor = 50.0;
    let before_index = x_to_index(&before, anchor, narrow_plot());

    let outcome = machine.handle(&state, &ctx, key_event(Key::Plus));
    assert!(outcome.consumed);
    let viewport = viewport_action(&outcome).expect("Plus viewport");
    let expected = clamp_viewport(
        zoom_at(&before, anchor, 1.2, narrow_plot()),
        LEN,
        narrow_plot().width,
    );
    assert_close(viewport.right, expected.right, 1e-12, "Plus right");
    assert_close(viewport.bar_width, expected.bar_width, 1e-12, "Plus width");
    assert!(has_clear_crosshair(&outcome));
    assert!(machine.is_idle());
    assert!(apply_outcome(&mut state, &outcome));
    assert_eq!(state.crosshair(), None);
    assert_close(
        x_to_index(&state.viewport(), anchor, narrow_plot()),
        before_index,
        1e-9,
        "zoom anchor",
    );

    let before_minus = state.viewport();
    let outcome = machine.handle(&state, &ctx, key_event(Key::Minus));
    let viewport = viewport_action(&outcome).expect("Minus viewport");
    let expected = clamp_viewport(
        zoom_at(&before_minus, anchor, 1.0 / 1.2, narrow_plot()),
        LEN,
        narrow_plot().width,
    );
    assert_close(viewport.right, expected.right, 1e-12, "Minus right");
    assert_close(viewport.bar_width, expected.bar_width, 1e-12, "Minus width");
    assert!(apply_outcome(&mut state, &outcome));
    assert!(!state.auto_follow());
}

#[test]
fn keyboard_navigation_ignored_during_pointer_session_or_bad_context() {
    let state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    machine.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    let outcome = machine.handle(&state, &ctx, key_event(Key::ArrowLeft));
    assert!(!outcome.consumed);
    assert!(outcome.actions.is_empty());
    assert!(machine.has_pending_pan());

    let drag = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(205.0, 150.0),
            pressed: Some(MouseButton::Left),
        },
    );
    assert!(viewport_action(&drag).is_some());
    let outcome = machine.handle(&state, &ctx, key_event(Key::ArrowLeft));
    assert!(!outcome.consumed);
    assert!(outcome.actions.is_empty());

    let mut idle = InteractionMachine::new();
    let empty = ctx_len(0);
    let outcome = idle.handle(&state, &empty, key_event(Key::ArrowLeft));
    assert!(!outcome.consumed);
    assert!(outcome.actions.is_empty());

    let invalid = ctx_with_plot(Rect::new(0.0, 0.0, 0.0, 0.0), LEN);
    let outcome = idle.handle(&state, &invalid, key_event(Key::Plus));
    assert!(!outcome.consumed);
    assert!(outcome.actions.is_empty());
}

#[test]
fn keyboard_delete_other_not_consumed_and_escape_clears_pending_crosshair() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let hover = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(200.0, 150.0),
            pressed: None,
        },
    );
    assert!(apply_outcome(&mut state, &hover));
    assert!(state.crosshair().is_some());

    for key in [Key::Delete, Key::Other] {
        let outcome = machine.handle(&state, &ctx, key_event(key));
        assert!(!outcome.consumed);
        assert!(outcome.actions.is_empty());
        assert!(state.crosshair().is_some());
    }

    machine.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    assert!(machine.has_pending_pan());
    let outcome = machine.handle(&state, &ctx, key_event(Key::Escape));
    assert!(outcome.consumed);
    assert!(has_clear_crosshair(&outcome));
    assert!(machine.is_idle());
    assert!(!machine.has_pending_pan());
    assert!(!machine.has_active_pointer_session());
    assert!(apply_outcome(&mut state, &outcome));
    assert_eq!(state.crosshair(), None);
}

#[test]
fn leave_and_focus_lost_reset_transient_state_and_clear_crosshair() {
    for event in [InputEvent::Leave, InputEvent::FocusLost] {
        let mut state = state();
        let mut machine = InteractionMachine::new();
        let ctx = ctx();
        let hover = machine.handle(
            &state,
            &ctx,
            InputEvent::MouseMove {
                pos: point(200.0, 150.0),
                pressed: None,
            },
        );
        assert!(apply_outcome(&mut state, &hover));
        machine.handle(
            &state,
            &ctx,
            InputEvent::MouseDown {
                pos: point(200.0, 150.0),
                button: MouseButton::Left,
                modifiers: Default::default(),
            },
        );
        assert!(machine.has_pending_pan());
        let outcome = machine.handle(&state, &ctx, event);
        assert!(outcome.consumed);
        assert!(has_clear_crosshair(&outcome));
        assert!(machine.is_idle());
        assert!(!machine.has_pending_pan());
        assert!(!machine.has_active_pointer_session());
        assert!(apply_outcome(&mut state, &outcome));
        assert_eq!(state.crosshair(), None);
    }
}

#[test]
fn reset_clears_transient_state_without_touching_chart_state() {
    let state = state();
    let mut machine = InteractionMachine::new();
    machine.handle(
        &state,
        &ctx(),
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    machine.reset();
    assert!(machine.is_idle());
    assert!(!machine.has_pending_pan());
    assert!(!machine.has_active_pointer_session());
    assert_eq!(state.revision(), 0);
    assert_eq!(state.crosshair(), None);
}

#[test]
fn nonfinite_inputs_and_invalid_viewport_never_emit_nonfinite_state() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    let events = [
        InputEvent::MouseMove {
            pos: point(f64::NAN, 10.0),
            pressed: None,
        },
        InputEvent::MouseMove {
            pos: point(10.0, f64::INFINITY),
            pressed: Some(MouseButton::Left),
        },
        InputEvent::Wheel {
            pos: point(200.0, 150.0),
            delta_x: 0.0,
            delta_y: f64::MAX,
        },
        InputEvent::Wheel {
            pos: point(200.0, 150.0),
            delta_x: 0.0,
            delta_y: -f64::MAX,
        },
    ];
    for event in events {
        let outcome = machine.handle(&state, &ctx, event);
        for action in &outcome.actions {
            if let Action::SetViewport(viewport) = action {
                assert!(viewport.right.is_finite());
                assert!(viewport.bar_width.is_finite() && viewport.bar_width > 0.0);
                assert!(viewport.right_padding_ratio.is_finite());
            }
            if let Action::SetCrosshair(Some(crosshair)) = action {
                assert!(crosshair.y.is_finite());
            }
        }
        let _ = apply_outcome(&mut state, &outcome);
    }

    let mut bad_state = ChartState::new(
        Viewport {
            right: f64::NAN,
            bar_width: f64::NAN,
            right_padding_ratio: f64::NAN,
        },
        true,
    );
    let mut machine = InteractionMachine::new();
    for key in [
        Key::ArrowLeft,
        Key::PageDown,
        Key::Home,
        Key::End,
        Key::Plus,
    ] {
        let outcome = machine.handle(&bad_state, &ctx, key_event(key));
        for action in &outcome.actions {
            if let Action::SetViewport(viewport) = action {
                assert!(viewport.right.is_finite());
                assert!(viewport.bar_width.is_finite() && viewport.bar_width > 0.0);
                assert!(viewport.right_padding_ratio.is_finite());
            }
        }
        assert!(apply_outcome(&mut bad_state, &outcome));
        assert!(bad_state.viewport().right.is_finite());
    }
}

#[test]
fn pending_move_without_left_button_clears_pending_and_enters_hover() {
    let mut state = state();
    let mut machine = InteractionMachine::new();
    let ctx = ctx();
    machine.handle(
        &state,
        &ctx,
        InputEvent::MouseDown {
            pos: point(200.0, 150.0),
            button: MouseButton::Left,
            modifiers: Default::default(),
        },
    );
    assert!(machine.has_pending_pan());
    let outcome = machine.handle(
        &state,
        &ctx,
        InputEvent::MouseMove {
            pos: point(200.0, 150.0),
            pressed: None,
        },
    );
    assert!(outcome.consumed);
    assert!(!machine.has_pending_pan());
    assert!(!machine.is_panning());
    assert!(matches!(
        machine.interaction(),
        Interaction::Crosshair { .. }
    ));
    assert!(apply_outcome(&mut state, &outcome));
    assert!(state.crosshair().is_some());
}

#[test]
fn mouse_move_with_other_button_is_ignored() {
    let state = state();
    let mut machine = InteractionMachine::new();
    let outcome = machine.handle(
        &state,
        &ctx(),
        InputEvent::MouseMove {
            pos: point(200.0, 150.0),
            pressed: Some(MouseButton::Right),
        },
    );
    assert!(!outcome.consumed);
    assert!(outcome.actions.is_empty());
    assert!(machine.is_idle());
}
