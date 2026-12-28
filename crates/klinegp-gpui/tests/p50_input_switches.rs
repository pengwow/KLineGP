#![cfg(feature = "gpui-test-support")]
//! P50 zoom / scroll 用户交互开关：默认值、切换无副作用、禁用输入不消费、
//! 快捷键门控、Overlay 优先级、进行中的拖动与十字光标/Overlay 渲染保持。

use gpui::{
    Entity, Keystroke, Modifiers, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent,
    ScrollSource, TestAppContext, TouchPhase, VisualTestContext, point, px,
};
use klinegp_core::{
    Bar, CrosshairState, DataPoint, InputEvent, Interaction, Key, Layer,
    Modifiers as CoreModifiers, Overlay, OverlayId, OverlayKind, PaneId, Period,
    Point as CorePoint, Rect, Series, SvgExportOptions, Theme, Viewport, visible_range,
};
use klinegp_gpui::{ChartConfig, HotkeyAction, HotkeyBindings, HotkeyKey, KLineChartView};

const SYMBOL: &str = "P50-INPUT-SWITCHES";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let base = 100.0 + (index % 17) as f64 * 0.25;
            let open = base;
            let close = base + if index.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + index as i64 * STEP_MS,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1_000.0 + index as f64,
            }
        })
        .collect();
    Series::from_closed(SYMBOL, Period::Min1, bars).expect("valid deterministic test series")
}

fn open_view(
    cx: &mut TestAppContext,
    config: ChartConfig,
) -> (Entity<KLineChartView>, &mut VisualTestContext) {
    cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), config, Theme::dark(), cx)
    })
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

fn solved_plot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Rect {
    read(cx, view, |view| {
        view.solved_layout()
            .expect("a draw must have cached a solved layout")
            .panes[0]
            .plot
    })
}

fn plot_point(plot: Rect, fx: f64, fy: f64) -> Point<Pixels> {
    point(
        px((plot.left() + plot.width * fx) as f32),
        px((plot.top() + plot.height * fy) as f32),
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

fn click_plot_to_focus(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) {
    let plot = solved_plot(cx, view);
    click_point(cx, plot_point(plot, 0.5, 0.5));
}

fn viewport(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Viewport {
    read(cx, view, |view| view.viewport())
}

fn auto_follow(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> bool {
    read(cx, view, |view| view.state().auto_follow())
}

fn crosshair(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<CrosshairState> {
    read(cx, view, |view| view.state().crosshair())
}

fn selected(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<OverlayId> {
    read(cx, view, |view| view.selected_overlay())
}

fn overlays(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<Overlay> {
    read(cx, view, |view| view.overlays().to_vec())
}

fn interaction(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Interaction {
    read(cx, view, |view| view.interaction())
}

fn state_revision(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> u64 {
    read(cx, view, |view| view.state().revision())
}

fn frame_index(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> u64 {
    read(cx, view, |view| view.frame_stats().frame_index)
}

fn captured(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.captured_hitbox().is_some())
}

fn dispatch_key(cx: &mut VisualTestContext, text: &'static str) -> bool {
    cx.update(|window, cx| {
        window.dispatch_keystroke(Keystroke::parse(text).expect("valid keystroke"), cx)
    })
}

fn data_point(index: f64, price: f64) -> DataPoint {
    DataPoint {
        time_ms: BASE_TS as f64 + index * STEP_MS as f64,
        price,
    }
}

fn create_visible_trend(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> OverlayId {
    let plot = solved_plot(cx, view);
    let vp = viewport(cx, view);
    let len = read(cx, view, |view| view.series().len());
    let range = visible_range(&vp, plot, len);
    let span = range.end.saturating_sub(range.start).max(2) as f64;
    let a = range.start as f64 + span * 0.3;
    let b = range.start as f64 + span * 0.7;
    view.update(cx, |view, cx| {
        view.create_overlay(
            OverlayKind::TrendLine,
            [data_point(a, 100.5), data_point(b, 102.0)],
            cx,
        )
    })
    .expect("create trend line")
}

fn create_trend_by_clicks(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> OverlayId {
    let plot = solved_plot(cx, view);
    assert!(
        view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::TrendLine), cx)
        }),
        "activating the trend tool must succeed"
    );
    draw(cx);
    click_point(cx, plot_point(plot, 0.25, 0.3));
    click_point(cx, plot_point(plot, 0.7, 0.65));
    read(cx, view, |view| {
        view.overlays()
            .last()
            .expect("a click-created overlay exists")
            .id
    })
}

#[gpui::test]
fn config_defaults_and_setters_do_not_notify_or_change_scene_state(cx: &mut TestAppContext) {
    let default = ChartConfig::default();
    assert!(default.zoom_enabled, "zoom_enabled defaults to true");
    assert!(default.scroll_enabled, "scroll_enabled defaults to true");
    let single = ChartConfig::single_pane();
    assert!(
        single.zoom_enabled,
        "single_pane inherits zoom_enabled = true"
    );
    assert!(
        single.scroll_enabled,
        "single_pane inherits scroll_enabled = true"
    );

    let (view, cx) = open_view(cx, ChartConfig::single_pane());
    assert!(read(cx, &view, |view| view.zoom_enabled()));
    assert!(read(cx, &view, |view| view.scroll_enabled()));
    draw(cx);

    let id = create_visible_trend(cx, &view);
    assert!(view.update(cx, |view, cx| view.select_overlay(id, cx)));
    let plot = solved_plot(cx, &view);
    cx.simulate_mouse_move(plot_point(plot, 0.5, 0.5), None, Modifiers::none());
    draw(cx);

    let before = (
        frame_index(cx, &view),
        read(cx, &view, |view| {
            view.convert_to_pixel(PaneId(0), 10.5, 100.5)
        }),
        viewport(cx, &view),
        selected(cx, &view),
        crosshair(cx, &view),
        state_revision(cx, &view),
    );
    assert!(before.0 > 0, "the chart has drawn at least one frame");
    assert!(before.1.is_some(), "the cached scene converts coordinates");
    assert_eq!(before.3, Some(id));
    assert!(before.4.is_some(), "hovering produced a crosshair");

    assert!(view.update(cx, |view, _| view.set_zoom_enabled(false)));
    assert!(!view.update(cx, |view, _| view.set_zoom_enabled(false)));
    assert!(view.update(cx, |view, _| view.set_scroll_enabled(false)));
    assert!(!view.update(cx, |view, _| view.set_scroll_enabled(false)));
    assert!(!read(cx, &view, |view| view.zoom_enabled()));
    assert!(!read(cx, &view, |view| view.scroll_enabled()));

    let after = (
        frame_index(cx, &view),
        read(cx, &view, |view| {
            view.convert_to_pixel(PaneId(0), 10.5, 100.5)
        }),
        viewport(cx, &view),
        selected(cx, &view),
        crosshair(cx, &view),
        state_revision(cx, &view),
    );
    assert_eq!(
        after, before,
        "switching the flags must not draw, drop the cache, or change viewport/selection/crosshair/revision"
    );

    assert!(view.update(cx, |view, _| view.set_zoom_enabled(true)));
    assert!(view.update(cx, |view, _| view.set_scroll_enabled(true)));
    assert_eq!(
        frame_index(cx, &view),
        before.0,
        "re-enabling the flags must not draw a frame"
    );
    assert_eq!(viewport(cx, &view), before.2);
    assert_eq!(selected(cx, &view), before.3);
    assert_eq!(crosshair(cx, &view), before.4);
}

#[gpui::test]
fn disabled_zoom_and_scroll_block_wheel_drag_and_navigation_without_consuming(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_view(cx, ChartConfig::single_pane());
    draw(cx);
    click_plot_to_focus(cx, &view);
    // Move away from the right edge with the programmatic API and clear auto-follow.
    assert!(view.update(cx, |view, cx| view.scroll_by_distance(
        PaneId(0),
        -240.0,
        cx
    )));
    draw(cx);
    let plot = solved_plot(cx, &view);
    let inside = plot_point(plot, 0.45, 0.5);
    cx.simulate_mouse_move(inside, None, Modifiers::none());
    draw(cx);
    let before_vp = viewport(cx, &view);
    let before_auto = auto_follow(cx, &view);
    assert!(
        !before_auto,
        "the viewport must start away from auto-follow"
    );
    let before_crosshair = crosshair(cx, &view);
    assert!(before_crosshair.is_some());

    assert!(view.update(cx, |view, _| view.set_zoom_enabled(false)));
    assert!(view.update(cx, |view, _| view.set_scroll_enabled(false)));

    let pos = CorePoint {
        x: plot.left() + plot.width * 0.45,
        y: plot.top() + plot.height * 0.5,
    };
    let key = |key| InputEvent::Key {
        key,
        modifiers: CoreModifiers::default(),
    };
    let events = [
        InputEvent::Wheel {
            pos,
            delta_x: 0.0,
            delta_y: 3.0,
        },
        key(Key::ArrowLeft),
        key(Key::ArrowRight),
        key(Key::PageUp),
        key(Key::PageDown),
        key(Key::Home),
        key(Key::End),
        key(Key::Plus),
        key(Key::Minus),
    ];
    for event in events {
        let consumed = view.update(cx, |view, cx| view.handle_input_event(event, cx));
        assert!(
            !consumed,
            "disabled gesture input must not be consumed: {event:?}"
        );
        assert_eq!(
            viewport(cx, &view),
            before_vp,
            "disabled input changed viewport: {event:?}"
        );
        assert_eq!(
            auto_follow(cx, &view),
            before_auto,
            "disabled input changed auto-follow: {event:?}"
        );
    }
    assert_eq!(
        crosshair(cx, &view),
        before_crosshair,
        "disabled gesture input must not recompute the crosshair"
    );

    // GPUI-injected wheel event: unconsumed and no viewport change.
    cx.simulate_event(ScrollEvent {
        position: inside,
        delta: ScrollDelta::Lines(point(0.0, 3.0)),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
    draw(cx);
    assert_eq!(viewport(cx, &view), before_vp);
    assert_eq!(auto_follow(cx, &view), before_auto);

    // Left drag through GPUI: no focus steal, no pointer capture, no pan session.
    cx.simulate_mouse_down(inside, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(
        !captured(cx),
        "disabled scroll must not capture the pointer"
    );
    assert!(
        !matches!(
            interaction(cx, &view),
            Interaction::Panning { .. }
                | Interaction::DrawingOverlay { .. }
                | Interaction::DraggingOverlay { .. }
        ),
        "no pan/drag session starts"
    );
    assert!(
        matches!(interaction(cx, &view), Interaction::Crosshair { .. }),
        "the hover crosshair stays"
    );
    let moved = plot_point(plot, 0.6, 0.5);
    cx.simulate_mouse_move(moved, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(moved, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(viewport(cx, &view), before_vp);
    assert_eq!(auto_follow(cx, &view), before_auto);
    assert!(!captured(cx));

    // Built-in navigation key still dispatched with focus present returns unconsumed.
    assert!(
        cx.update(|window, cx| window.focused(cx).is_some()),
        "the chart wrapper must still hold focus"
    );
    let consumed = dispatch_key(cx, "left");
    assert!(!consumed, "disabled built-in pan key must not be consumed");
    assert_eq!(viewport(cx, &view), before_vp);

    assert!(
        crosshair(cx, &view).is_some(),
        "the crosshair survives disabled wheel/drag"
    );
}

#[gpui::test]
fn disabled_switches_leave_programmatic_viewport_apis_working(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, ChartConfig::single_pane());
    draw(cx);
    let plot = solved_plot(cx, &view);
    assert!(view.update(cx, |view, _| view.set_zoom_enabled(false)));
    assert!(view.update(cx, |view, _| view.set_scroll_enabled(false)));

    let before = viewport(cx, &view);
    let anchor_x = plot.left() + plot.width * 0.5;
    assert!(view.update(cx, |view, cx| {
        view.zoom_at_coordinate(PaneId(0), 1.2, anchor_x, cx)
    }));
    let zoomed = viewport(cx, &view);
    assert!(
        zoomed.bar_width > before.bar_width,
        "programmatic zoom still applies: {} -> {}",
        before.bar_width,
        zoomed.bar_width
    );
    assert!(!auto_follow(cx, &view));

    assert!(view.update(cx, |view, cx| {
        view.scroll_by_distance(PaneId(0), -120.0, cx)
    }));
    let scrolled = viewport(cx, &view);
    assert!(
        scrolled.right < zoomed.right,
        "programmatic scroll still applies"
    );

    let target = Viewport {
        right: scrolled.right - 5.0,
        ..scrolled
    };
    view.update(cx, |view, cx| {
        view.set_viewport(target, cx);
    });
    let set = viewport(cx, &view);
    assert!(set.right < scrolled.right, "set_viewport still applies");
}

#[gpui::test]
fn custom_hotkeys_obey_the_switches_and_do_not_fall_through_to_builtins(cx: &mut TestAppContext) {
    let hotkeys = HotkeyBindings::new()
        .with_binding(
            HotkeyKey::Character('r'),
            CoreModifiers::default(),
            HotkeyAction::ScrollToRealTime,
        )
        .with_binding(
            HotkeyKey::Character('l'),
            CoreModifiers::default(),
            HotkeyAction::ScrollLeft,
        )
        .with_binding(
            HotkeyKey::Character('z'),
            CoreModifiers::default(),
            HotkeyAction::ZoomIn,
        )
        .with_binding(
            HotkeyKey::ArrowRight,
            CoreModifiers::default(),
            HotkeyAction::ScrollLeft,
        )
        .with_binding(
            HotkeyKey::ArrowLeft,
            CoreModifiers::default(),
            HotkeyAction::ZoomIn,
        );
    let config = ChartConfig {
        hotkeys,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = open_view(cx, config);
    draw(cx);
    click_plot_to_focus(cx, &view);
    assert!(view.update(cx, |view, cx| view.scroll_by_distance(
        PaneId(0),
        -240.0,
        cx
    )));
    draw(cx);
    let panned = viewport(cx, &view);
    assert!(!auto_follow(cx, &view));

    // Disable scroll: r and l return false and change nothing; l must not fall
    // through to the built-in ArrowLeft pan.
    assert!(view.update(cx, |view, _| view.set_scroll_enabled(false)));
    for key in ["r", "l"] {
        let consumed = dispatch_key(cx, key);
        assert!(
            !consumed,
            "disabled custom scroll hotkey {key} must not consume"
        );
        assert_eq!(viewport(cx, &view), panned);
        assert!(!auto_follow(cx, &view));
    }
    // A disabled custom binding on a built-in navigation key must not fall
    // through to the built-in ArrowRight pan.
    let consumed = dispatch_key(cx, "right");
    assert!(
        !consumed,
        "disabled custom binding on ArrowRight must not fall through to the builtin pan"
    );
    assert_eq!(viewport(cx, &view), panned);

    // Scroll enabled, zoom disabled: z returns false and bar_width is unchanged.
    assert!(view.update(cx, |view, _| view.set_scroll_enabled(true)));
    assert!(view.update(cx, |view, _| view.set_zoom_enabled(false)));
    let width_before = viewport(cx, &view).bar_width;
    let consumed = dispatch_key(cx, "z");
    assert!(!consumed, "disabled custom zoom hotkey must not consume");
    assert_eq!(viewport(cx, &view).bar_width, width_before);
    // A disabled zoom binding on a built-in navigation key must not fall
    // through to the built-in ArrowLeft pan.
    let consumed = dispatch_key(cx, "left");
    assert!(
        !consumed,
        "disabled custom binding on ArrowLeft must not fall through to the builtin pan"
    );
    assert_eq!(
        viewport(cx, &view),
        panned,
        "the disabled ArrowLeft binding must not pan"
    );

    // Enable the effects: r scrolls to real time, l pans left, z zooms in.
    let consumed = dispatch_key(cx, "r");
    assert!(consumed, "enabled ScrollToRealTime hotkey consumes");
    assert!(auto_follow(cx, &view), "r restores real-time auto-follow");

    let before_left = viewport(cx, &view);
    let consumed = dispatch_key(cx, "l");
    assert!(consumed, "enabled ScrollLeft hotkey consumes");
    let after_left = viewport(cx, &view);
    assert!(after_left.right < before_left.right, "l pans left");

    assert!(view.update(cx, |view, _| view.set_zoom_enabled(true)));
    let before_zoom = viewport(cx, &view);
    let consumed = dispatch_key(cx, "z");
    assert!(consumed, "enabled ZoomIn hotkey consumes");
    assert!(
        viewport(cx, &view).bar_width > before_zoom.bar_width,
        "z zooms in"
    );
}

#[gpui::test]
fn overlay_drawing_and_dragging_keep_priority_when_scroll_is_disabled(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, ChartConfig::single_pane());
    draw(cx);
    assert!(view.update(cx, |view, _| view.set_zoom_enabled(false)));
    assert!(view.update(cx, |view, _| view.set_scroll_enabled(false)));
    let before_vp = viewport(cx, &view);
    let before_count = overlays(cx, &view).len();

    let id = create_trend_by_clicks(cx, &view);
    let drawn = overlays(cx, &view);
    assert_eq!(
        drawn.len(),
        before_count + 1,
        "trend line created while scroll disabled"
    );
    assert_eq!(selected(cx, &view), Some(id));
    assert_eq!(
        viewport(cx, &view),
        before_vp,
        "drawing an overlay must not pan"
    );
    let drawn_anchor0 = drawn.last().expect("drawn overlay").anchors[0];
    let drawn_anchor1 = drawn.last().expect("drawn overlay").anchors[1];

    // Drag anchor 0 handle beyond the threshold; the viewport must stay put.
    let handles = read(cx, &view, |view| view.overlay_handle_rects());
    assert_eq!(handles.len(), 2);
    let start = point(
        px((handles[0].rect.left() + handles[0].rect.width / 2.0) as f32),
        px((handles[0].rect.top() + handles[0].rect.height / 2.0) as f32),
    );
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(
        matches!(interaction(cx, &view), Interaction::DraggingOverlay { id: dragging, .. } if dragging == id),
        "overlay handle drag keeps priority when scroll is disabled"
    );
    let target = point(
        px((handles[0].rect.left() + handles[0].rect.width / 2.0 + 60.0) as f32),
        px((handles[0].rect.top() + handles[0].rect.height / 2.0 + 45.0) as f32),
    );
    cx.simulate_mouse_move(target, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    draw(cx);
    let after = overlays(cx, &view);
    let dragged = after
        .iter()
        .find(|overlay| overlay.id == id)
        .expect("overlay remains");
    assert_ne!(
        dragged.anchors[0], drawn_anchor0,
        "dragging moves the anchor"
    );
    assert_eq!(
        dragged.anchors[1], drawn_anchor1,
        "the other anchor is untouched"
    );
    assert_eq!(
        viewport(cx, &view),
        before_vp,
        "dragging an overlay must not pan"
    );

    assert!(view.update(cx, |view, cx| view.remove_overlay(id, cx)));
    assert_eq!(
        overlays(cx, &view).len(),
        before_count,
        "remove_overlay still works"
    );
}

#[gpui::test]
fn disabling_scroll_mid_drag_stops_further_viewport_changes(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, ChartConfig::single_pane());
    draw(cx);
    click_plot_to_focus(cx, &view);
    assert!(view.update(cx, |view, cx| view.scroll_by_distance(
        PaneId(0),
        -240.0,
        cx
    )));
    draw(cx);
    let plot = solved_plot(cx, &view);
    let start = plot_point(plot, 0.4, 0.5);
    let dragged_to = point(
        px((plot.left() + plot.width * 0.4 + 48.0) as f32),
        px((plot.top() + plot.height * 0.5) as f32),
    );
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(captured(cx), "enabled scroll captures the pending pan");
    let before_drag = viewport(cx, &view);
    cx.simulate_mouse_move(dragged_to, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let panned = viewport(cx, &view);
    assert_ne!(panned, before_drag, "drag pans while scroll is enabled");
    assert!(matches!(
        interaction(cx, &view),
        Interaction::Panning { .. }
    ));

    assert!(view.update(cx, |view, _| view.set_scroll_enabled(false)));
    let frozen = viewport(cx, &view);
    let further = point(
        px((plot.left() + plot.width * 0.4 + 120.0) as f32),
        px((plot.top() + plot.height * 0.5) as f32),
    );
    cx.simulate_mouse_move(further, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert_eq!(
        viewport(cx, &view),
        frozen,
        "a move after disabling must not pan further"
    );
    assert!(
        !matches!(interaction(cx, &view), Interaction::Panning { .. }),
        "is_panning() must be false after the gated move"
    );
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert!(
        !captured(cx),
        "pan session/pending pan is reset and the pointer capture is released"
    );

    cx.simulate_mouse_up(further, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(!captured(cx), "mouse up keeps the pointer released");

    // Re-enable scroll: a fresh drag pans again.
    assert!(view.update(cx, |view, _| view.set_scroll_enabled(true)));
    let start2 = plot_point(plot, 0.45, 0.5);
    cx.simulate_mouse_move(start2, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start2, MouseButton::Left, Modifiers::none());
    draw(cx);
    let moved2 = point(
        px((plot.left() + plot.width * 0.45 - 48.0) as f32),
        px((plot.top() + plot.height * 0.5) as f32),
    );
    cx.simulate_mouse_move(moved2, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert_ne!(
        viewport(cx, &view),
        frozen,
        "a fresh drag pans after re-enabling"
    );
    cx.simulate_mouse_up(moved2, MouseButton::Left, Modifiers::none());
    draw(cx);
}

#[gpui::test]
fn disabled_wheel_preserves_crosshair_and_overlay_rendering(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, ChartConfig::single_pane());
    draw(cx);
    let id = create_trend_by_clicks(cx, &view);
    assert_eq!(selected(cx, &view), Some(id));
    draw(cx);
    assert!(view.update(cx, |view, _| view.set_zoom_enabled(false)));
    assert!(view.update(cx, |view, _| view.set_scroll_enabled(false)));

    // Hovering still updates the crosshair state machine.
    let plot = solved_plot(cx, &view);
    cx.simulate_mouse_move(plot_point(plot, 0.55, 0.4), None, Modifiers::none());
    draw(cx);
    assert!(
        crosshair(cx, &view).is_some(),
        "hovering updates the crosshair"
    );
    assert!(matches!(
        interaction(cx, &view),
        Interaction::Crosshair { .. }
    ));

    // The selected overlay remains hittable.
    let handles = read(cx, &view, |view| view.overlay_handle_rects());
    assert_eq!(handles.len(), 2);
    let hit_point = CorePoint {
        x: handles[0].rect.left() + handles[0].rect.width / 2.0,
        y: handles[0].rect.top() + handles[0].rect.height / 2.0,
    };
    let hit = read(cx, &view, |view| view.overlay_hit_at(hit_point));
    assert_eq!(hit.expect("the selected overlay is still hittable").id, id);

    // The drawn scene and SVG export still contain overlay primitives.
    let scene = read(cx, &view, |view| view.scene_for_tests()).expect("scene cached");
    let overlay_prims = scene
        .prims
        .iter()
        .filter(|prim| prim.layer == Layer::Overlay)
        .count();
    assert!(
        overlay_prims > 0,
        "drawing still renders the selected overlay"
    );
    let svg = read(cx, &view, |view| {
        view.export_svg(&SvgExportOptions::default())
    })
    .expect("the cached scene exports to SVG");
    assert!(!svg.is_empty());
}
