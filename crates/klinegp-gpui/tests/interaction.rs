#![cfg(feature = "gpui-test-support")]
//! P3 无头交互测试：走真实的 `TestAppContext` 事件派发与 `Element` 注册的
//! `window.on_mouse_event` / `window.on_key_event` 链路，仅通过公开的 `state()`、
//! `interaction()` 与 `frame_stats()` 观察状态机结果。

use gpui::{
    Entity, Modifiers, MouseButton, MouseExitEvent, Pixels, Point, ScrollDelta, ScrollEvent,
    ScrollSource, TestAppContext, TouchPhase, VisualTestContext, point, px,
};
use klinegp_core::{
    Bar, CrosshairState, InputEvent, Interaction, MainChartLayout, Period, Rect, Series, Theme,
    Viewport, clamp_viewport, x_to_index,
};
use klinegp_gpui::{ChartConfig, FrameStats, KLineChartView};

fn make_series(count: usize) -> Series {
    let start = 1_704_067_200_000_i64;
    let mut bars = Vec::with_capacity(count);
    for i in 0..count {
        let base = 100.0 + (i % 17) as f64 * 0.25;
        let open = base;
        let close = base + if i % 2 == 0 { 0.35 } else { -0.15 };
        let high = open.max(close) + 0.2;
        let low = open.min(close) - 0.2;
        bars.push(Bar {
            ts: start + i as i64 * 60_000,
            open,
            high,
            low,
            close,
            volume: 1_000.0 + i as f64,
        });
    }
    Series::from_closed("P3-INTERACTION", Period::Min1, bars)
        .expect("valid deterministic test series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

type Observed = (Viewport, bool, Option<CrosshairState>, Interaction);

fn observe(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Observed {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            (
                view.viewport(),
                view.state().auto_follow(),
                view.state().crosshair(),
                view.interaction(),
            )
        })
    })
}

fn frame_stats(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> FrameStats {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()))
}

fn layout_for(stats: &FrameStats) -> MainChartLayout {
    MainChartLayout::from_available(Rect::new(0.0, 0.0, stats.width, stats.height))
}

fn screen_point(x: f64, y: f64) -> Point<Pixels> {
    point(px(x as f32), px(y as f32))
}

#[gpui::test]
fn drag_threshold_release_and_auto_follow_round_trip(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    draw(cx);
    let stats = frame_stats(cx, &view);
    let plot = layout_for(&stats).plot;
    let x0 = plot.left() + plot.width * 0.5;
    let y0 = plot.top() + plot.height * 0.5;
    let p0 = screen_point(x0, y0);

    cx.simulate_mouse_move(p0, None, Modifiers::none());
    draw(cx);
    let (v0, auto0, crosshair0, interaction0) = observe(cx, &view);
    assert!(auto0, "first frame should auto-follow the newest bar");
    assert!(crosshair0.is_some());
    assert!(matches!(interaction0, Interaction::Crosshair { .. }));

    // Left down only creates a pending pan; 2 px stays below the 3 px threshold.
    cx.simulate_mouse_down(p0, MouseButton::Left, Modifiers::none());
    draw(cx);
    let (vd, _, _, id) = observe(cx, &view);
    assert_eq!(vd, v0);
    assert!(!matches!(id, Interaction::Panning { .. }));
    let p2 = screen_point(x0 + 2.0, y0);
    cx.simulate_mouse_move(p2, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let (v2, auto2, _, i2) = observe(cx, &view);
    assert_eq!(v2, v0, "2 px must not pan the viewport");
    assert!(auto2);
    assert!(!matches!(i2, Interaction::Panning { .. }));

    // More than 3 px enters Panning; the viewport is computed from the down point.
    let p48 = screen_point(x0 + 48.0, y0);
    cx.simulate_mouse_move(p48, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let (v48, auto48, crosshair48, i48) = observe(cx, &view);
    let expected48 = clamp_viewport(
        Viewport {
            right: v0.right - 48.0 / v0.bar_width,
            ..v0
        },
        300,
        plot.width,
    );
    assert!((v48.right - expected48.right).abs() < 1e-9);
    assert!(
        !auto48,
        "dragging away from the right edge disables auto-follow"
    );
    assert!(crosshair48.is_none());
    assert!(matches!(i48, Interaction::Panning { .. }));

    // Move the captured pointer outside the Element, then release there. The up must
    // still be delivered through has_active_pointer_session and must stop the pan.
    let p_outside = screen_point(stats.width + 32.0, y0);
    cx.simulate_mouse_move(p_outside, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let (v_out, auto_out, crosshair_out, i_out) = observe(cx, &view);
    let expected_out = clamp_viewport(
        Viewport {
            right: v0.right - (stats.width + 32.0 - x0) / v0.bar_width,
            ..v0
        },
        300,
        plot.width,
    );
    assert!((v_out.right - expected_out.right).abs() < 1e-9);
    assert!(
        v_out.right < v48.right,
        "the outside move should pan further"
    );
    assert!(!auto_out);
    assert!(crosshair_out.is_none());
    assert!(matches!(i_out, Interaction::Panning { .. }));

    cx.simulate_mouse_up(p_outside, MouseButton::Left, Modifiers::none());
    draw(cx);
    let (vup, _, crosshair_up, iup) = observe(cx, &view);
    assert_eq!(vup, v_out, "release outside must not alter the viewport");
    assert!(crosshair_up.is_none());
    assert_eq!(iup, Interaction::Idle);

    let p_moved = screen_point(x0 + 90.0, y0);
    cx.simulate_mouse_move(p_moved, None, Modifiers::none());
    draw(cx);
    let (v_after_move, auto_after_move, _, i_after_move) = observe(cx, &view);
    assert_eq!(v_after_move, vup, "movement after release must not pan");
    assert!(!auto_after_move);
    assert!(matches!(i_after_move, Interaction::Crosshair { .. }));

    // Drag back to the right edge: clamp sets right == max_right and auto_follow returns true.
    cx.simulate_mouse_move(p0, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(p0, MouseButton::Left, Modifiers::none());
    draw(cx);
    let restore_dx = -(v0.right - vup.right) * v0.bar_width - 4.0;
    let p_left = screen_point(x0 + restore_dx, y0);
    cx.simulate_mouse_move(p_left, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let (v_restored, auto_restored, crosshair_restored, i_restored) = observe(cx, &view);
    assert!((v_restored.right - v0.right).abs() < 1e-9);
    assert!(auto_restored, "returning to max_right restores auto-follow");
    assert!(crosshair_restored.is_none());
    assert!(matches!(i_restored, Interaction::Panning { .. }));
    cx.simulate_mouse_up(p_left, MouseButton::Left, Modifiers::none());
    draw(cx);
    let (v_restored_up, auto_restored_up, _, i_restored_up) = observe(cx, &view);
    assert_eq!(v_restored_up, v_restored);
    assert!(auto_restored_up);
    assert_eq!(i_restored_up, Interaction::Idle);
}

#[gpui::test]
fn keyboard_pan_after_click_focuses_chart_and_escape_clears_crosshair(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    draw(cx);
    let stats = frame_stats(cx, &view);
    let plot = layout_for(&stats).plot;
    let x0 = plot.left() + plot.width * 0.5;
    let y0 = plot.top() + plot.height * 0.5;
    let p0 = screen_point(x0, y0);
    let (initial, _, _, _) = observe(cx, &view);
    let seeded = Viewport {
        right: initial.right - 0.2 * plot.width / initial.bar_width,
        ..initial
    };
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_viewport(seeded, cx));
    });
    draw(cx);
    let (start, auto_start, _, _) = observe(cx, &view);
    assert!(
        !auto_start,
        "auto_follow should be false, initial={initial:?}, seeded={seeded:?}, start={start:?}, plot_width={}",
        plot.width
    );
    assert!(
        (start.right - seeded.right).abs() < 1e-9,
        "seeded right did not survive: initial={initial:?}, seeded={seeded:?}, start={start:?}, plot_width={}",
        plot.width
    );

    // Click inside the plot: core consumes the left down, view focuses and captures.
    cx.simulate_mouse_move(p0, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(p0, MouseButton::Left, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(p0, MouseButton::Left, Modifiers::none());
    draw(cx);
    let (before_key, _, crosshair_before, interaction_before) = observe(cx, &view);
    assert!(crosshair_before.is_some());
    assert!(matches!(interaction_before, Interaction::Crosshair { .. }));

    cx.simulate_keystrokes("right");
    let (after_key, auto_after, crosshair_after, interaction_after) = observe(cx, &view);
    let expected = clamp_viewport(
        Viewport {
            right: before_key.right + 0.1 * plot.width / before_key.bar_width,
            ..before_key
        },
        300,
        plot.width,
    );
    assert!(
        (after_key.right - expected.right).abs() < 1e-9,
        "right arrow should pan exactly 1/10 of the plot: {} -> {} (expected {})",
        before_key.right,
        after_key.right,
        expected.right
    );
    assert!(!auto_after);
    assert!(crosshair_after.is_none());
    assert_eq!(interaction_after, Interaction::Idle);

    // Hover again, then Escape must clear the crosshair while leaving the viewport alone.
    draw(cx);
    cx.simulate_mouse_move(p0, None, Modifiers::none());
    draw(cx);
    let (_, _, hovered_crosshair, _) = observe(cx, &view);
    assert!(hovered_crosshair.is_some());
    let (before_escape, _, _, _) = observe(cx, &view);
    cx.simulate_keystrokes("escape");
    let (after_escape, _, crosshair_escape, interaction_escape) = observe(cx, &view);
    assert_eq!(after_escape, before_escape);
    assert!(crosshair_escape.is_none());
    assert_eq!(interaction_escape, Interaction::Idle);
}

#[gpui::test]
fn injected_crosshair_paints_more_text_and_leave_clears_it(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    draw(cx);
    let layout_stats = frame_stats(cx, &view);
    let layout = layout_for(&layout_stats);
    let plot = layout.plot;
    assert!(plot.is_valid());
    let before = frame_stats(cx, &view);
    assert!(before.paint.texts > 0);
    assert_eq!(before.paint.skipped_total(), 0);
    let (_, _, initial_crosshair, _) = observe(cx, &view);
    assert!(initial_crosshair.is_none());

    let pos = klinegp_core::Point {
        x: plot.left() + plot.width * 0.90,
        y: plot.top() + plot.height * 0.86,
    };
    let consumed = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(InputEvent::MouseMove { pos, pressed: None }, cx)
        })
    });
    assert!(consumed);
    draw(cx);
    let (current_viewport, _, crosshair, interaction) = observe(cx, &view);
    let crosshair = crosshair.expect("injected hover should set crosshair state");
    let expected_index = x_to_index(&current_viewport, pos.x, plot)
        .round()
        .clamp(0.0, 299.0) as usize;
    assert_eq!(crosshair.index, expected_index);
    assert!(matches!(
        interaction,
        Interaction::Crosshair { snapped_index } if snapped_index == crosshair.index as i64
    ));

    let after = frame_stats(cx, &view);
    assert!(
        after.paint.texts > before.paint.texts,
        "tooltip/axis bubbles should add painted text: {} -> {}",
        before.paint.texts,
        after.paint.texts
    );
    assert_eq!(after.paint.skipped_total(), 0);
    assert!(after.text_cache.misses > before.text_cache.misses);

    // A real MouseMove outside the hitbox must be let through because interaction_active
    // includes Crosshair, then translated by the view into core Leave.
    let out_x = layout.outer.right() + 16.0;
    cx.simulate_mouse_move(screen_point(out_x, pos.y), None, Modifiers::none());
    draw(cx);
    let (_, _, crosshair_left, interaction_left) = observe(cx, &view);
    assert!(crosshair_left.is_none());
    assert_eq!(interaction_left, Interaction::Idle);

    // Re-show and drive a real MouseExitEvent through window.on_mouse_event.
    let consumed = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(InputEvent::MouseMove { pos, pressed: None }, cx)
        })
    });
    assert!(consumed);
    draw(cx);
    assert!(observe(cx, &view).2.is_some());
    cx.simulate_event(MouseExitEvent {
        position: screen_point(plot.left() + 4.0, plot.top() + 4.0),
        pressed_button: None,
        modifiers: Modifiers::none(),
    });
    let (_, _, crosshair_exit, interaction_exit) = observe(cx, &view);
    assert!(crosshair_exit.is_none());
    assert_eq!(interaction_exit, Interaction::Idle);
}

#[gpui::test]
fn wheel_keeps_anchor_within_one_pixel_and_recomputes_crosshair(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    draw(cx);
    let stats = frame_stats(cx, &view);
    let plot = layout_for(&stats).plot;
    let (initial, _, _, _) = observe(cx, &view);
    // Move one full plot width away from the right edge so the zoom does not clamp.
    let seeded = Viewport {
        right: initial.right - 0.2 * plot.width / initial.bar_width,
        ..initial
    };
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_viewport(seeded, cx));
    });
    draw(cx);
    let anchor_x = plot.left() + plot.width * 0.4;
    let anchor_y = plot.top() + plot.height * 0.45;
    let anchor = screen_point(anchor_x, anchor_y);
    cx.simulate_mouse_move(anchor, None, Modifiers::none());
    draw(cx);
    let (before, _, crosshair_before, interaction_before) = observe(cx, &view);
    assert!(crosshair_before.is_some());
    assert!(matches!(interaction_before, Interaction::Crosshair { .. }));
    let anchor_index_before = x_to_index(&before, anchor_x, plot);
    assert!(
        (anchor_index_before.round() as usize) == crosshair_before.expect("hover crosshair").index
    );

    cx.simulate_event(ScrollEvent {
        position: anchor,
        delta: ScrollDelta::Lines(point(0.0, 3.0)),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
    draw(cx);
    let (after, auto_after, crosshair_after, interaction_after) = observe(cx, &view);
    assert!(
        after.bar_width > before.bar_width,
        "wheel up must zoom in: {} -> {}",
        before.bar_width,
        after.bar_width
    );
    let anchor_index_after = x_to_index(&after, anchor_x, plot);
    let drift_px = (anchor_index_after - anchor_index_before).abs() * after.bar_width;
    assert!(
        drift_px < 1.0,
        "anchor drifted by {drift_px} px (index {anchor_index_before} -> {anchor_index_after})"
    );
    assert!(
        !auto_after,
        "zooming away from the right edge clears auto-follow"
    );
    let crosshair_after = crosshair_after.expect("wheel keeps a visible crosshair");
    let snapped = anchor_index_after.round().clamp(0.0, 299.0) as usize;
    assert_eq!(crosshair_after.index, snapped);
    assert!(matches!(
        interaction_after,
        Interaction::Crosshair { snapped_index } if snapped_index == snapped as i64
    ));
}

#[gpui::test]
fn set_data_keeps_manual_viewport_but_auto_follow_tracks_new_data(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    draw(cx);
    let stats = frame_stats(cx, &view);
    let plot = layout_for(&stats).plot;
    let x0 = plot.left() + plot.width * 0.5;
    let y0 = plot.top() + plot.height * 0.5;
    let p0 = screen_point(x0, y0);
    // Leave the right edge by dragging so auto_follow is false.
    cx.simulate_mouse_move(p0, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(p0, MouseButton::Left, Modifiers::none());
    draw(cx);
    let p24 = screen_point(x0 + 24.0, y0);
    cx.simulate_mouse_move(p24, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(p24, MouseButton::Left, Modifiers::none());
    draw(cx);
    let (manual, auto_manual, _, _) = observe(cx, &view);
    assert!(!auto_manual);

    let replacement = make_series(400);
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_data(replacement, cx));
    });
    draw(cx);
    let (replaced, auto_replaced, _, _) = observe(cx, &view);
    assert!(!auto_replaced, "set_data must not re-enable auto-follow");
    assert!(
        (replaced.right - manual.right).abs() < 1e-9,
        "manual viewport moved on set_data: {} -> {}",
        manual.right,
        replaced.right
    );

    // Programmatically set the right edge (diagnostic entry), then replace data while following.
    let right_edge = klinegp_core::auto_follow_right(
        400,
        replaced.bar_width,
        plot.width,
        replaced.right_padding_ratio,
    );
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_viewport(
                Viewport {
                    right: right_edge,
                    ..replaced
                },
                cx,
            );
        });
    });
    let auto_now = observe(cx, &view).1;
    assert!(auto_now);
    let replacement = make_series(500);
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_data(replacement, cx));
    });
    draw(cx);
    let (followed, auto_followed, _, _) = observe(cx, &view);
    let expected = klinegp_core::auto_follow_right(
        500,
        followed.bar_width,
        plot.width,
        followed.right_padding_ratio,
    );
    assert!(auto_followed);
    assert!((followed.right - expected).abs() < 1e-9);
}

#[gpui::test]
fn keyboard_is_inert_without_focus_and_blur_routes_focus_lost_and_releases_pointer(
    cx: &mut TestAppContext,
) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    let stats = frame_stats(cx, &view);
    let plot = layout_for(&stats).plot;
    let p0 = screen_point(
        plot.left() + plot.width * 0.5,
        plot.top() + plot.height * 0.5,
    );
    let focused = cx.update(|window, cx| window.focused(cx).is_some());
    assert!(!focused, "the test window should start unfocused");

    let before = observe(cx, &view);
    cx.simulate_keystrokes("right");
    let after_unfocused_key = observe(cx, &view);
    assert_eq!(after_unfocused_key.0, before.0);
    assert_eq!(after_unfocused_key.3, before.3);

    cx.simulate_mouse_move(p0, None, Modifiers::none());
    draw(cx);
    assert!(observe(cx, &view).2.is_some());
    cx.simulate_mouse_down(p0, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(
        cx.update(|window, _| window.captured_hitbox().is_some()),
        "consumed left down should capture the pointer"
    );
    assert!(cx.update(|window, cx| window.focused(cx).is_some()));
    // The active window is required for GPUI to publish non-empty focus paths to
    // focus listeners. Window::blur removes focus; the next draw dispatches on_blur,
    // which must go through handle_input_event(InputEvent::FocusLost) and release capture.
    cx.update(|window, cx| window.blur(cx));
    draw(cx);
    let (_, _, crosshair, interaction) = observe(cx, &view);
    assert!(crosshair.is_none());
    assert_eq!(interaction, Interaction::Idle);
    assert!(!cx.update(|window, _| window.captured_hitbox().is_some()));

    let viewport_after_blur = observe(cx, &view).0;
    cx.simulate_keystrokes("right");
    assert_eq!(observe(cx, &view).0, viewport_after_blur);
}

#[gpui::test]
fn input_event_without_scene_cache_handles_focus_lost_and_leave(cx: &mut TestAppContext) {
    let series = make_series(30);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    // No draw has happened: scene_cache is None, so handle_input_event uses a zero Rect.
    let consumed = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(InputEvent::FocusLost, cx)
        })
    });
    assert!(consumed);
    let (_, _, crosshair, interaction) = observe(cx, &view);
    assert!(crosshair.is_none());
    assert_eq!(interaction, Interaction::Idle);
    let consumed = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(InputEvent::Leave, cx)
        })
    });
    assert!(consumed);
    assert!(observe(cx, &view).2.is_none());

    // After a frame, FocusLost must also clear a visible crosshair via the same path.
    draw(cx);
    let stats = frame_stats(cx, &view);
    let plot = layout_for(&stats).plot;
    let pos = klinegp_core::Point {
        x: plot.left() + plot.width * 0.5,
        y: plot.top() + plot.height * 0.5,
    };
    let consumed = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(InputEvent::MouseMove { pos, pressed: None }, cx)
        })
    });
    assert!(consumed);
    draw(cx);
    assert!(observe(cx, &view).2.is_some());
    let consumed = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(InputEvent::FocusLost, cx)
        })
    });
    assert!(consumed);
    let (_, _, crosshair, interaction) = observe(cx, &view);
    assert!(crosshair.is_none());
    assert_eq!(interaction, Interaction::Idle);
}
