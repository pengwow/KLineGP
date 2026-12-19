#![cfg(feature = "gpui-test-support")]
//! P32 可配置快捷键：模型查找、配置预置、带修饰键动作、覆盖内置、禁用与运行时更新。

use std::sync::Arc;

use gpui::{
    Entity, Keystroke, Modifiers as GpuiModifiers, MouseButton as GpuiMouseButton, TestAppContext,
    VisualTestContext, point, px,
};
use klinegp_core::{Bar, DataPoint, Modifiers, OverlayKind, PaneId, Period, Series, Theme};
use klinegp_gpui::{
    ChartConfig, HotkeyAction, HotkeyBinding, HotkeyBindings, HotkeyKey, KLineChartView,
};

const SYMBOL: &str = "P32-HOTKEYS";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let open = 100.0 + index as f64 * 0.35 + (index % 5) as f64 * 0.2;
            let close = open + if index.is_multiple_of(2) { 0.4 } else { -0.25 };
            Bar {
                ts: BASE_TS + index as i64 * STEP_MS,
                open,
                high: open.max(close) + 0.5,
                low: open.min(close) - 0.5,
                close,
                volume: 1000.0 + index as f64 * 15.0,
            }
        })
        .collect();
    Series::from_closed(SYMBOL, Period::Min1, bars).expect("valid deterministic series")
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

fn click_plot_to_focus(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) {
    let plot = snapshot(cx, view, |view| {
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

fn control_only() -> Modifiers {
    Modifiers {
        control: true,
        ..Modifiers::default()
    }
}

#[test]
fn hotkey_models_parse_keys_and_later_binding_wins() {
    assert_eq!(
        HotkeyKey::from_keystroke(&Keystroke::parse("ctrl-shift-k").expect("valid keystroke")),
        Some(HotkeyKey::Character('k'))
    );
    for (text, expected) in [
        ("left", HotkeyKey::ArrowLeft),
        ("right", HotkeyKey::ArrowRight),
        ("up", HotkeyKey::ArrowUp),
        ("down", HotkeyKey::ArrowDown),
        ("home", HotkeyKey::Home),
        ("end", HotkeyKey::End),
        ("pageup", HotkeyKey::PageUp),
        ("pagedown", HotkeyKey::PageDown),
        ("=", HotkeyKey::Plus),
        ("+", HotkeyKey::Plus),
        ("-", HotkeyKey::Minus),
        ("_", HotkeyKey::Minus),
        ("escape", HotkeyKey::Escape),
        ("delete", HotkeyKey::Delete),
        ("backspace", HotkeyKey::Backspace),
        ("enter", HotkeyKey::Enter),
        ("tab", HotkeyKey::Tab),
        ("space", HotkeyKey::Space),
        ("Z", HotkeyKey::Character('z')),
    ] {
        assert_eq!(
            HotkeyKey::from_keystroke(&Keystroke::parse(text).expect("valid keystroke")),
            Some(expected),
            "parse {text}"
        );
    }
    assert_eq!(
        HotkeyKey::from_keystroke(&Keystroke::parse("f13").expect("valid keystroke")),
        None
    );

    let ctrl_shift = Modifiers {
        control: true,
        shift: true,
        ..Modifiers::default()
    };
    let bindings = HotkeyBindings::new()
        .with_binding(
            HotkeyKey::Character('k'),
            ctrl_shift,
            HotkeyAction::ToggleTheme,
        )
        .with_binding(HotkeyKey::Character('k'), ctrl_shift, HotkeyAction::ZoomIn)
        .with_binding(
            HotkeyKey::ArrowLeft,
            Modifiers::default(),
            HotkeyAction::ScrollLeft,
        );
    assert_eq!(HotkeyBindings::new(), HotkeyBindings::default());
    assert!(bindings.builtin_enabled());
    assert_eq!(bindings.bindings().len(), 3);
    assert_eq!(
        bindings.bindings()[0],
        HotkeyBinding::new(
            HotkeyKey::Character('k'),
            ctrl_shift,
            HotkeyAction::ToggleTheme
        )
    );
    assert_eq!(
        bindings.action_for(HotkeyKey::Character('k'), ctrl_shift),
        Some(HotkeyAction::ZoomIn),
        "the later duplicate binding wins"
    );
    assert_eq!(
        bindings.action_for(HotkeyKey::Character('k'), Modifiers::default()),
        None,
        "modifiers match exactly"
    );
    assert_eq!(
        bindings.action_for(HotkeyKey::ArrowLeft, Modifiers::default()),
        Some(HotkeyAction::ScrollLeft)
    );
    let disabled = bindings.clone().with_builtin_enabled(false);
    assert!(!disabled.builtin_enabled());
    assert_eq!(disabled.bindings(), bindings.bindings());
}

#[gpui::test]
fn configured_hotkeys_override_builtins_and_run_modifier_actions(cx: &mut TestAppContext) {
    let ctrl = control_only();
    let hotkeys = HotkeyBindings::new()
        .with_binding(
            HotkeyKey::ArrowLeft,
            Modifiers::default(),
            HotkeyAction::ZoomIn,
        )
        .with_binding(
            HotkeyKey::ArrowRight,
            Modifiers::default(),
            HotkeyAction::Suppress,
        )
        .with_binding(HotkeyKey::Character('k'), ctrl, HotkeyAction::ToggleTheme)
        .with_binding(
            HotkeyKey::Character('r'),
            Modifiers::default(),
            HotkeyAction::ScrollToRealTime,
        );
    let config = ChartConfig {
        hotkeys: hotkeys.clone(),
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(300), config, Theme::dark(), cx)
    });
    draw(cx);
    click_plot_to_focus(cx, &view);
    assert!(snapshot(cx, &view, |view| view.hotkeys() == &hotkeys));
    let before = snapshot(cx, &view, |view| {
        (
            view.viewport(),
            view.state().auto_follow(),
            view.is_light_theme(),
        )
    });

    cx.simulate_keystrokes("left");
    let after_left = snapshot(cx, &view, |view| {
        (view.viewport(), view.state().auto_follow())
    });
    assert!(
        after_left.0.bar_width > before.0.bar_width,
        "Left is remapped from pan to ZoomIn: before={:?}, after={:?}",
        before.0,
        after_left.0
    );
    let after_zoom = after_left.0;

    cx.simulate_keystrokes("right");
    assert_eq!(
        snapshot(cx, &view, |view| view.viewport()),
        after_zoom,
        "Right is bound to Suppress and must not run the builtin pan"
    );

    assert!(!snapshot(cx, &view, |view| view.is_light_theme()));
    cx.simulate_keystrokes("k");
    assert!(
        !snapshot(cx, &view, |view| view.is_light_theme()),
        "unmodified k does not match the Ctrl+K binding"
    );
    cx.simulate_keystrokes("ctrl-k");
    assert!(
        snapshot(cx, &view, |view| view.is_light_theme()),
        "Ctrl+K toggles to the light base theme"
    );

    let scrolled = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.scroll_by_distance(PaneId(0), -200.0, cx)
        })
    });
    assert!(scrolled, "seed the viewport away from the right edge");
    assert!(!snapshot(cx, &view, |view| view.state().auto_follow()));
    cx.simulate_keystrokes("r");
    assert!(
        snapshot(cx, &view, |view| view.state().auto_follow()),
        "r restores real-time auto-follow"
    );
}

#[gpui::test]
fn runtime_hotkeys_disable_builtins_remap_and_preserve_scene_state(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(300),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    click_plot_to_focus(cx, &view);
    assert!(snapshot(cx, &view, |view| view.hotkeys().builtin_enabled()));
    assert!(snapshot(cx, &view, |view| view
        .hotkeys()
        .bindings()
        .is_empty()));
    let seeded = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.scroll_by_distance(PaneId(0), -200.0, cx)
        })
    });
    assert!(seeded);
    draw(cx);
    let baseline = snapshot(cx, &view, |view| view.viewport());
    assert!(!snapshot(cx, &view, |view| view.state().auto_follow()));

    cx.simulate_keystrokes("right");
    let after_builtin = snapshot(cx, &view, |view| view.viewport());
    assert!(
        after_builtin.right > baseline.right,
        "default builtin Right still pans right"
    );
    assert_eq!(after_builtin.bar_width, baseline.bar_width);

    let disabled = HotkeyBindings::new().with_builtin_enabled(false);
    let scene_before = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("scene before hotkey update")
    });
    let state_before = snapshot(cx, &view, |view| view.state().revision());
    let viewport_before = snapshot(cx, &view, |view| view.viewport());
    assert!(cx.update(|_, cx| { view.update(cx, |view, _| view.set_hotkeys(disabled)) }));
    assert!(!cx.update(|_, cx| {
        view.update(cx, |view, _| {
            view.set_hotkeys(HotkeyBindings::new().with_builtin_enabled(false))
        })
    }));
    let scene_after = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("scene after hotkey update")
    });
    assert!(
        Arc::ptr_eq(&scene_before, &scene_after),
        "changing hotkeys must not invalidate the scene"
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.state().revision()),
        state_before
    );
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport_before);
    assert!(!snapshot(cx, &view, |view| view
        .hotkeys()
        .builtin_enabled()));

    cx.simulate_keystrokes("right");
    assert_eq!(
        snapshot(cx, &view, |view| view.viewport()),
        viewport_before,
        "disabling builtins turns unbound Right into a pass-through"
    );

    let custom = HotkeyBindings::new()
        .with_builtin_enabled(false)
        .with_binding(
            HotkeyKey::Character('z'),
            Modifiers::default(),
            HotkeyAction::ScrollRight,
        )
        .with_binding(
            HotkeyKey::ArrowLeft,
            Modifiers::default(),
            HotkeyAction::ZoomIn,
        )
        .with_binding(
            HotkeyKey::Character('d'),
            Modifiers::default(),
            HotkeyAction::DeleteSelectedOverlay,
        );
    assert!(cx.update(|_, cx| { view.update(cx, |view, _| view.set_hotkeys(custom.clone())) }));
    assert!(snapshot(cx, &view, |view| view.hotkeys() == &custom));
    cx.simulate_keystrokes("z");
    let after_z = snapshot(cx, &view, |view| view.viewport());
    assert!(
        after_z.right > viewport_before.right,
        "custom z maps to ScrollRight"
    );
    assert_eq!(after_z.bar_width, viewport_before.bar_width);
    cx.simulate_keystrokes("left");
    let after_left = snapshot(cx, &view, |view| view.viewport());
    assert!(
        after_left.bar_width > after_z.bar_width,
        "custom bindings still work with builtins disabled"
    );
    cx.simulate_keystrokes("x");
    assert_eq!(
        snapshot(cx, &view, |view| view.viewport()),
        after_left,
        "unbound character keys are pass-through when builtins are disabled"
    );

    let anchor = DataPoint {
        time_ms: (BASE_TS + 40 * STEP_MS) as f64,
        price: 106.0,
    };
    let id = cx
        .update(|_, cx| {
            view.update(cx, |view, cx| {
                view.create_overlay(OverlayKind::HorizontalLine, [anchor], cx)
            })
        })
        .expect("create overlay");
    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.select_overlay(id, cx)) }));
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 1);
    cx.simulate_keystrokes("d");
    assert_eq!(
        snapshot(cx, &view, |view| view.overlays().len()),
        0,
        "custom d deletes the selected unlocked overlay"
    );
    assert_eq!(snapshot(cx, &view, |view| view.selected_overlay()), None);
}
