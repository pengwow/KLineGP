#![cfg(feature = "gpui-test-support")]
//! P58 自定义热键动作绑定：优先级、last-wins、内置开关、模态弹窗隔离与事件派发。

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers as GpuiModifiers, MouseButton as GpuiMouseButton, TestAppContext,
    VisualTestContext, point, px,
};
use klinegp_core::{Bar, Modifiers, PaneId, Period, Series, Theme};
use klinegp_gpui::{
    ChartConfig, ChartEvent, CustomHotkeyBinding, HotkeyAction, HotkeyBindings, HotkeyKey,
    KLineChartView,
};

const SYMBOL: &str = "P58-CUSTOM-HOTKEYS";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

type EventLog = Arc<Mutex<Vec<ChartEvent>>>;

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

fn build_view(
    cx: &mut TestAppContext,
    hotkeys: HotkeyBindings,
    config_with_indicators: bool,
    subscribe: bool,
) -> (Entity<KLineChartView>, EventLog, &mut VisualTestContext) {
    let base = if config_with_indicators {
        ChartConfig::default()
    } else {
        ChartConfig::single_pane()
    };
    let config = ChartConfig { hotkeys, ..base };
    let (view, vcx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(300), config, Theme::dark(), cx)
    });
    let log: EventLog = Arc::new(Mutex::new(Vec::new()));
    if subscribe {
        let sink = Arc::clone(&log);
        vcx.update(|_, cx| {
            view.update(cx, |view, _| {
                view.subscribe_chart_events(move |event| {
                    sink.lock().expect("event log lock").push(event.clone());
                });
            });
        });
    }
    draw(vcx);
    (view, log, vcx)
}

fn custom_ids(log: &EventLog) -> Vec<String> {
    log.lock()
        .expect("event log lock")
        .iter()
        .filter_map(|event| match event {
            ChartEvent::CustomHotkey { id } => Some(id.to_string()),
            _ => None,
        })
        .collect()
}

fn clear_log(log: &EventLog) {
    log.lock().expect("event log lock").clear();
}

fn custom_binding(id: &str, key: HotkeyKey, modifiers: Modifiers) -> CustomHotkeyBinding {
    CustomHotkeyBinding::new(id, key, modifiers).expect("valid custom binding")
}

#[gpui::test]
fn default_left_scrolls_without_custom_event(cx: &mut TestAppContext) {
    let (view, log, cx) = build_view(cx, HotkeyBindings::new(), false, true);
    click_plot_to_focus(cx, &view);
    assert!(
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.scroll_by_distance(PaneId(0), -200.0, cx)
            })
        }),
        "seed viewport away from right edge"
    );
    clear_log(&log);
    let before = snapshot(cx, &view, |view| view.viewport());

    cx.simulate_keystrokes("left");
    let after = snapshot(cx, &view, |view| view.viewport());
    assert!(
        after.right < before.right,
        "default left still pans viewport left"
    );
    assert!(custom_ids(&log).is_empty(), "no CustomHotkey by default");
}

#[gpui::test]
fn custom_binding_overrides_default_navigation(cx: &mut TestAppContext) {
    let hotkeys = HotkeyBindings::new().with_custom_binding(custom_binding(
        "my-action",
        HotkeyKey::ArrowLeft,
        Modifiers::default(),
    ));
    let (view, log, cx) = build_view(cx, hotkeys, false, true);
    click_plot_to_focus(cx, &view);
    clear_log(&log);
    let before = snapshot(cx, &view, |view| view.viewport());

    cx.simulate_keystrokes("left");
    assert_eq!(custom_ids(&log), vec!["my-action".to_owned()]);
    assert_eq!(
        snapshot(cx, &view, |view| view.viewport()),
        before,
        "custom binding consumes left before builtin pan runs"
    );
}

#[gpui::test]
fn explicit_builtin_binding_wins_over_custom_binding(cx: &mut TestAppContext) {
    let plain = Modifiers::default();
    let scroll_hotkeys = HotkeyBindings::new()
        .with_binding(HotkeyKey::ArrowLeft, plain, HotkeyAction::ScrollLeft)
        .with_custom_binding(custom_binding("my-action", HotkeyKey::ArrowLeft, plain));
    let (view, log, cx) = build_view(cx, scroll_hotkeys, false, true);
    click_plot_to_focus(cx, &view);
    assert!(
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.scroll_by_distance(PaneId(0), -200.0, cx)
            })
        }),
        "seed viewport away from right edge"
    );
    clear_log(&log);
    let before = snapshot(cx, &view, |view| view.viewport());

    cx.simulate_keystrokes("left");
    let after = snapshot(cx, &view, |view| view.viewport());
    assert!(
        after.right < before.right,
        "explicit builtin ScrollLeft runs"
    );
    assert!(custom_ids(&log).is_empty(), "builtin binding has priority");

    let suppress_hotkeys = HotkeyBindings::new()
        .with_binding(HotkeyKey::ArrowLeft, plain, HotkeyAction::Suppress)
        .with_custom_binding(custom_binding("my-action", HotkeyKey::ArrowLeft, plain));
    assert!(cx.update(|_, cx| { view.update(cx, |view, _| view.set_hotkeys(suppress_hotkeys)) }));
    clear_log(&log);
    let before_suppress = snapshot(cx, &view, |view| view.viewport());

    cx.simulate_keystrokes("left");
    assert_eq!(
        snapshot(cx, &view, |view| view.viewport()),
        before_suppress,
        "builtin Suppress blocks viewport movement"
    );
    assert!(
        custom_ids(&log).is_empty(),
        "builtin Suppress also blocks custom hotkey event"
    );
}

#[gpui::test]
fn custom_bindings_are_last_wins_multi_key_and_modifier_exact(cx: &mut TestAppContext) {
    let plain = Modifiers::default();
    let ctrl = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    let hotkeys = HotkeyBindings::new()
        .with_custom_binding(custom_binding("a", HotkeyKey::Character('k'), plain))
        .with_custom_binding(custom_binding("b", HotkeyKey::Character('k'), plain))
        .with_custom_binding(custom_binding("a", HotkeyKey::Character('j'), plain))
        .with_custom_binding(custom_binding("plain-l", HotkeyKey::Character('l'), plain))
        .with_custom_binding(custom_binding("ctrl-l", HotkeyKey::Character('l'), ctrl));
    let (view, log, cx) = build_view(cx, hotkeys, false, true);
    click_plot_to_focus(cx, &view);
    clear_log(&log);

    cx.simulate_keystrokes("k");
    assert_eq!(
        custom_ids(&log),
        vec!["b".to_owned()],
        "later k binding wins"
    );
    clear_log(&log);

    cx.simulate_keystrokes("j");
    assert_eq!(
        custom_ids(&log),
        vec!["a".to_owned()],
        "second key with id a"
    );
    clear_log(&log);

    cx.simulate_keystrokes("l");
    assert_eq!(custom_ids(&log), vec!["plain-l".to_owned()]);
    clear_log(&log);

    cx.simulate_keystrokes("ctrl-l");
    assert_eq!(custom_ids(&log), vec!["ctrl-l".to_owned()]);
}

#[gpui::test]
fn custom_binding_works_when_builtin_disabled(cx: &mut TestAppContext) {
    let hotkeys = HotkeyBindings::new()
        .with_builtin_enabled(false)
        .with_custom_binding(custom_binding(
            "custom-k",
            HotkeyKey::Character('k'),
            Modifiers::default(),
        ));
    let (view, log, cx) = build_view(cx, hotkeys, false, true);
    click_plot_to_focus(cx, &view);
    clear_log(&log);
    let before = snapshot(cx, &view, |view| view.viewport());

    cx.simulate_keystrokes("left");
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), before);
    assert!(custom_ids(&log).is_empty());

    cx.simulate_keystrokes("k");
    assert_eq!(custom_ids(&log), vec!["custom-k".to_owned()]);
}

#[gpui::test]
fn param_dialog_takes_precedence_over_custom_binding(cx: &mut TestAppContext) {
    let hotkeys = HotkeyBindings::new().with_custom_binding(custom_binding(
        "dialog-k",
        HotkeyKey::Character('k'),
        Modifiers::default(),
    ));
    let (view, log, cx) = build_view(cx, hotkeys, true, true);
    click_plot_to_focus(cx, &view);

    let opened = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            let ids: Vec<_> = view
                .indicators()
                .entries()
                .iter()
                .map(|entry| entry.id())
                .collect();
            ids.into_iter().any(|id| view.open_param_dialog(id, cx))
        })
    });
    assert!(opened, "default config has an indicator with parameters");
    clear_log(&log);

    cx.simulate_keystrokes("k");
    assert!(
        custom_ids(&log).is_empty(),
        "param dialog consumes keys before custom hotkeys"
    );

    cx.simulate_keystrokes("escape");
    clear_log(&log);
    cx.simulate_keystrokes("k");
    assert_eq!(
        custom_ids(&log),
        vec!["dialog-k".to_owned()],
        "custom hotkey resumes after dialog closes"
    );
}

#[gpui::test]
fn custom_binding_without_listener_consumes_key_without_panic(cx: &mut TestAppContext) {
    let hotkeys = HotkeyBindings::new().with_custom_binding(custom_binding(
        "no-listener",
        HotkeyKey::ArrowLeft,
        Modifiers::default(),
    ));
    let (view, _log, cx) = build_view(cx, hotkeys, false, false);
    click_plot_to_focus(cx, &view);
    let before = snapshot(cx, &view, |view| view.viewport());

    cx.simulate_keystrokes("left");
    assert_eq!(
        snapshot(cx, &view, |view| view.viewport()),
        before,
        "unsubscribed custom hotkey still consumes key so builtin pan does not run"
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.chart_event_subscription_count()),
        0
    );
}
