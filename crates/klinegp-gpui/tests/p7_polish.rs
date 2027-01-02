#![cfg(feature = "gpui-test-support")]
//! P7 headless GPUI polish tests: DisplayOptions scene text, theme toggle and
//! toolbar button, accessible wrapper/focus, focus-gated keyboard navigation,
//! toolbar keyboard activation, and high-DPI text-cache invalidation.

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::{
    Bar, ChartTimeZone, DataPoint, DisplayOptions, MIN_TIME_LABEL_SPACING, Overlay, OverlayId,
    OverlayKind, Period, Series, SymbolId, Theme, TimeZoneOffset, time_ticks_with_zone,
};
use klinegp_gpui::{ChartConfig, FrameStats, KLineChartView, OverlayToolbarAction};

const SYMBOL: &str = "P7-ACCESS";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn symbol() -> SymbolId {
    SymbolId(SYMBOL.to_owned())
}

fn make_series(count: usize) -> Series {
    make_series_at(1200.0, count)
}

fn make_series_at(base: f64, count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let wave = (i % 17) as f64 * 0.75;
            let drift = i as f64 * 0.02;
            let open = base + wave + drift;
            let close = open + if i.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + i as i64 * STEP,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1_000_000.0 + i as f64 * 12_345.0 + 0.67,
            }
        })
        .collect();
    Series::from_closed(symbol(), Period::Min1, bars).expect("valid deterministic series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

/// GPUI 的 `simulate_keystrokes` 只派发 KeyDown；可激活按钮的内建逻辑在 KeyUp 上合成 ClickEvent。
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

fn frame_stats(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> FrameStats {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()))
}

fn viewport(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> klinegp_core::Viewport {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()))
}

fn state_revision(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> u64 {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.state().revision()))
}

fn scene_texts(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<String> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.scene_texts_for_tests()))
}

fn overlays(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<Overlay> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.overlays().to_vec()))
}

fn is_numeric_price_label(text: &str) -> bool {
    let body = text.trim_suffix('%');
    body.chars().any(|c| c.is_ascii_digit())
        && body
            .chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.' || c == '-')
}

fn numeric_price_labels(texts: &[String]) -> Vec<&str> {
    texts
        .iter()
        .filter(|text| is_numeric_price_label(text))
        .map(String::as_str)
        .collect()
}

fn a11y_tree(cx: &mut VisualTestContext) -> serde_json::Value {
    let raw = cx
        .update(|window, _| window.debug_a11y_tree_json())
        .expect("accessibility must be activated before reading the debug tree");
    serde_json::from_str(&raw).expect("GPUI debug a11y tree is valid JSON")
}

fn a11y_focus_role_label(cx: &mut VisualTestContext) -> Option<(String, String)> {
    let tree = a11y_tree(cx);
    let focus_id = tree.get("gpui_focus")?.as_str()?;
    let aria = tree.get("nodes")?.get(focus_id)?.get("aria")?;
    Some((
        aria.get("role")?.as_str()?.to_owned(),
        aria.get("label")?.as_str()?.to_owned(),
    ))
}

fn make_overlay() -> Overlay {
    Overlay::new(
        OverlayId(11),
        OverlayKind::TrendLine,
        [
            DataPoint {
                time_ms: BASE_TS as f64 + 20.0 * STEP as f64,
                price: 1210.0,
            },
            DataPoint {
                time_ms: BASE_TS as f64 + 70.0 * STEP as f64,
                price: 1218.0,
            },
        ],
    )
    .expect("valid overlay fixture")
}

#[gpui::test]
fn default_display_options_group_trim_and_utc_tooltip(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| *view.display_options())),
        DisplayOptions::default(),
        "ChartConfig default must use the P7 DisplayOptions default"
    );
    let texts = scene_texts(cx, &view);
    let numeric = numeric_price_labels(&texts);
    assert!(
        !numeric.is_empty(),
        "there must be price axis labels: {texts:?}"
    );
    assert!(
        numeric.iter().any(|label| label.contains(',')),
        "P7 default enables thousands grouping: {numeric:?}"
    );
    assert!(
        numeric
            .iter()
            .all(|label| !label.contains('.') || !label.ends_with('0')),
        "P7 default trims trailing zeros: {numeric:?}"
    );

    let plot = solved(cx, &view).panes[0].plot;
    cx.simulate_mouse_move(
        screen_point(
            plot.left() + plot.width * 0.5,
            plot.top() + plot.height * 0.5,
        ),
        None,
        Modifiers::none(),
    );
    draw(cx);
    let crosshair = cx
        .update(|_, cx| view.read_with(cx, |view, _| view.state().crosshair()))
        .expect("pointer hover sets a crosshair");
    let series = cx.update(|_, cx| view.read_with(cx, |view, _| view.series().clone()));
    let bar = series
        .get(crosshair.index)
        .expect("crosshair points at a bar");
    let options = DisplayOptions::default();
    let texts = scene_texts(cx, &view);
    let time = ChartTimeZone::default().format_tooltip_time(bar.ts, options.show_timezone_suffix);
    assert!(
        texts.contains(&time),
        "default UTC tooltip time missing: {texts:?}"
    );
    assert!(
        !texts.iter().any(|text| text.contains("UTC")),
        "default has no timezone suffix"
    );
    for line in [
        format!("O {}", options.format_price(bar.open)),
        format!("H {}", options.format_price(bar.high)),
        format!("L {}", options.format_price(bar.low)),
        format!("C {}", options.format_price(bar.close)),
        format!("Vol {}", options.format_volume(bar.volume)),
    ] {
        assert!(
            texts.contains(&line),
            "default tooltip line missing: {line}"
        );
    }
    assert!(
        texts
            .iter()
            .any(|text| text.starts_with("Vol ") && text.contains(',')),
        "volume uses thousands grouping: {texts:?}"
    );
}

#[gpui::test]
fn custom_display_options_update_axis_and_tooltip_texts(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let timezone = TimeZoneOffset::new(480).expect("UTC+8 offset");
    let zone = ChartTimeZone::fixed(timezone);
    let options = DisplayOptions {
        price_precision: Some(4),
        volume_precision: None,
        group_thousands: true,
        trim_trailing_zeros: false,
        show_timezone_suffix: true,
        ..DisplayOptions::default()
    };
    assert!(view.update(cx, |view, cx| view.set_time_zone(zone.clone(), cx)));
    assert!(view.update(cx, |view, cx| view.set_display_options(options, cx)));
    draw(cx);

    let series = cx.update(|_, cx| view.read_with(cx, |view, _| view.series().clone()));
    let vp = viewport(cx, &view);
    let plot = solved(cx, &view).panes[0].plot;
    let tick_labels =
        time_ticks_with_zone(&series, &vp, plot, MIN_TIME_LABEL_SPACING, &options, &zone);
    assert!(!tick_labels.is_empty(), "time ticks must have labels");
    let texts = scene_texts(cx, &view);
    for tick in &tick_labels {
        assert!(
            texts.contains(&tick.label),
            "UTC+8 time tick label {} missing from scene whose ticks are {:?}",
            tick.label,
            tick_labels
                .iter()
                .map(|tick| &tick.label)
                .collect::<Vec<_>>()
        );
    }
    let utc_ticks = time_ticks_with_zone(
        &series,
        &vp,
        plot,
        MIN_TIME_LABEL_SPACING,
        &options,
        &ChartTimeZone::fixed(TimeZoneOffset::UTC),
    );
    assert!(
        tick_labels
            .iter()
            .zip(utc_ticks.iter())
            .any(|(local, utc)| local.label != utc.label),
        "UTC+8 must change the axis tick labels"
    );

    let numeric = numeric_price_labels(&texts);
    assert!(!numeric.is_empty());
    assert!(
        numeric.iter().all(|label| label.contains(',')),
        "group_thousands stays enabled: {numeric:?}"
    );
    assert!(
        numeric.iter().all(|label| {
            label
                .split_once('.')
                .is_some_and(|(_, fraction)| fraction.len() == 4)
        }),
        "price_precision=Some(4), trim=false must force four decimals: {numeric:?}"
    );

    cx.simulate_mouse_move(
        screen_point(
            plot.left() + plot.width * 0.5,
            plot.top() + plot.height * 0.5,
        ),
        None,
        Modifiers::none(),
    );
    draw(cx);
    let crosshair = cx
        .update(|_, cx| view.read_with(cx, |view, _| view.state().crosshair()))
        .expect("pointer hover sets a crosshair");
    let bar = series
        .get(crosshair.index)
        .expect("crosshair points at a bar");
    let texts = scene_texts(cx, &view);
    let time = zone.format_tooltip_time(bar.ts, options.show_timezone_suffix);
    assert!(
        time.ends_with(" UTC+8"),
        "timezone suffix in tooltip: {time}"
    );
    assert!(
        texts.contains(&time),
        "UTC+8 tooltip time missing: {texts:?}"
    );
    for line in [
        format!("O {}", options.format_price(bar.open)),
        format!("H {}", options.format_price(bar.high)),
        format!("L {}", options.format_price(bar.low)),
        format!("C {}", options.format_price(bar.close)),
        format!("Vol {}", options.format_volume(bar.volume)),
    ] {
        assert!(texts.contains(&line), "custom tooltip line missing: {line}");
    }
    assert!(
        texts
            .iter()
            .any(|text| text.starts_with("Vol ") && text.ends_with(".67")),
        "trim=false keeps two volume decimals"
    );

    let trim_on = DisplayOptions {
        trim_trailing_zeros: true,
        ..options
    };
    assert!(view.update(cx, |view, cx| view.set_display_options(trim_on, cx)));
    draw(cx);
    let trimmed = scene_texts(cx, &view);
    let trimmed_numeric = numeric_price_labels(&trimmed);
    assert!(
        trimmed_numeric
            .iter()
            .all(|label| !label.contains('.') || !label.ends_with('0')),
        "trim=true removes trailing fractional zeros: {trimmed_numeric:?}"
    );
    assert_ne!(trimmed_numeric, numeric, "trim changes numeric labels");

    let ungrouped = DisplayOptions {
        group_thousands: false,
        trim_trailing_zeros: false,
        ..options
    };
    assert!(view.update(cx, |view, cx| view.set_display_options(ungrouped, cx)));
    draw(cx);
    let ungrouped_texts = scene_texts(cx, &view);
    let ungrouped_numeric = numeric_price_labels(&ungrouped_texts);
    assert!(!ungrouped_numeric.is_empty());
    assert!(
        ungrouped_numeric.iter().all(|label| !label.contains(',')),
        "group_thousands=false removes commas: {ungrouped_numeric:?}"
    );
}

#[gpui::test]
fn set_display_options_repaints_same_entity_and_keeps_overlay_state(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let entity_id = view.entity_id();
    let weak = view.downgrade();
    let overlay = make_overlay();
    let id = overlay.id;
    view.update(cx, |view, cx| {
        view.replace_overlays(vec![overlay.clone()], cx)
    })
    .expect("valid overlay replace");
    assert!(view.update(cx, |view, cx| view.select_overlay(id, cx)));
    draw(cx);
    let before_texts = scene_texts(cx, &view);
    let before_stats = frame_stats(cx, &view);
    let before_revision = state_revision(cx, &view);
    let before_viewport = viewport(cx, &view);
    let before_overlays = overlays(cx, &view);
    let before_selected = cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay()));

    let options = DisplayOptions {
        price_precision: Some(3),
        volume_precision: None,
        group_thousands: true,
        trim_trailing_zeros: true,
        show_timezone_suffix: true,
        ..DisplayOptions::default()
    };
    let zone = ChartTimeZone::fixed(TimeZoneOffset::new(480).expect("UTC+8"));
    assert!(view.update(cx, |view, cx| view.set_time_zone(zone.clone(), cx)));
    assert!(view.update(cx, |view, cx| view.set_display_options(options, cx)));
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| *view.display_options())),
        options
    );
    assert!(
        !view.update(cx, |view, cx| view.set_display_options(options, cx)),
        "setting identical options is a no-op"
    );
    assert_eq!(view.entity_id(), entity_id);
    assert!(weak.upgrade().is_some());
    assert_eq!(overlays(cx, &view), before_overlays);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay())),
        before_selected
    );
    assert_eq!(viewport(cx, &view), before_viewport);
    assert_eq!(state_revision(cx, &view), before_revision);

    draw(cx);
    let after_texts = scene_texts(cx, &view);
    assert_ne!(
        after_texts, before_texts,
        "display change rebuilds the scene text"
    );
    assert_eq!(overlays(cx, &view), before_overlays);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay())),
        before_selected
    );
    assert_eq!(viewport(cx, &view), before_viewport);
    assert_eq!(state_revision(cx, &view), before_revision);
    let after_stats = frame_stats(cx, &view);
    assert!(after_stats.frame_index > before_stats.frame_index);
    assert_eq!(after_stats.paint.skipped_total(), 0);
    let series = cx.update(|_, cx| view.read_with(cx, |view, _| view.series().clone()));
    let vp = viewport(cx, &view);
    let plot = solved(cx, &view).panes[0].plot;
    let ticks = time_ticks_with_zone(&series, &vp, plot, MIN_TIME_LABEL_SPACING, &options, &zone);
    assert!(!ticks.is_empty());
    for tick in &ticks {
        assert!(
            after_texts.contains(&tick.label),
            "new options reach the scene text: missing time tick {}",
            tick.label
        );
    }
}

#[gpui::test]
fn theme_button_at_x_600_toggles_theme_and_only_appears_when_enabled(cx: &mut TestAppContext) {
    let plain_config = ChartConfig {
        overlay_toolbar: true,
        ..ChartConfig::single_pane()
    };
    assert!(!plain_config.theme_toggle);
    let (plain_view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), plain_config, Theme::dark(), cx)
    });
    draw(cx);
    let plain_layout = cx.update(|_, cx| {
        plain_view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout()
                .expect("overlay toolbar layout")
        })
    });
    assert_eq!(
        plain_layout.buttons.len(),
        21,
        "default theme_toggle=false has 21 buttons (selection, 18 tools, delete, lock)"
    );
    assert!(
        plain_layout
            .buttons
            .iter()
            .all(|button| button.action != OverlayToolbarAction::ToggleTheme)
    );
    assert_eq!(
        cx.update(|_, cx| {
            plain_view.read_with(cx, |view, _| {
                view.overlay_toolbar_button_rect(OverlayToolbarAction::ToggleTheme)
            })
        }),
        None
    );

    let themed_config = ChartConfig {
        overlay_toolbar: true,
        theme_toggle: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), themed_config, Theme::dark(), cx)
    });
    draw(cx);
    let layout = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout()
                .expect("overlay toolbar layout")
        })
    });
    assert_eq!(
        layout.buttons.len(),
        22,
        "theme_toggle adds the 22nd button"
    );
    let theme = layout.buttons[21].clone();
    assert_eq!(theme.action, OverlayToolbarAction::ToggleTheme);
    assert_eq!(theme.label, "主题");
    assert_eq!(theme.rect.left(), layout.rect.left() + 21.0 * 60.0);
    assert_eq!(theme.rect.left(), 1260.0);
    assert_eq!(theme.rect.right(), 1320.0);
    assert_eq!(theme.rect.width, 60.0);
    assert_eq!(theme.rect.height, 30.0);
    assert!(theme.enabled);
    assert!(!theme.active, "dark theme is inactive");
    assert_eq!(
        cx.update(|_, cx| {
            view.read_with(cx, |view, _| {
                view.overlay_toolbar_button_rect(OverlayToolbarAction::ToggleTheme)
            })
        }),
        Some(theme.rect)
    );
    let bounds = cx
        .debug_bounds("overlay-toolbar-21")
        .expect("22nd button debug bounds");
    assert!((bounds.origin.x.to_f64() - 1260.0).abs() < 0.01);
    assert!((bounds.size.width.to_f64() - 60.0).abs() < 0.01);

    click_point(cx, rect_center(theme.rect));
    draw(cx);
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.is_light_theme())));
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.theme().clone())),
        Theme::light()
    );
    let light_layout = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout()
                .expect("overlay toolbar layout")
        })
    });
    assert_eq!(light_layout.buttons.len(), 22);
    assert!(
        light_layout.buttons[21].active,
        "active indicates light theme"
    );
    assert_eq!(light_layout.buttons[21].rect, theme.rect);

    click_point(cx, rect_center(theme.rect));
    draw(cx);
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.is_light_theme())));
    let dark_layout = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout()
                .expect("overlay toolbar layout")
        })
    });
    assert!(!dark_layout.buttons[21].active);
}

#[gpui::test]
fn toggle_theme_keeps_entity_overlays_selection_and_viewport(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        theme_toggle: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), config, Theme::dark(), cx)
    });
    draw(cx);
    let overlay = make_overlay();
    let id = overlay.id;
    view.update(cx, |view, cx| {
        view.replace_overlays(vec![overlay.clone()], cx)
    })
    .expect("valid replace");
    assert!(view.update(cx, |view, cx| view.select_overlay(id, cx)));
    draw(cx);
    let entity_id = view.entity_id();
    let weak = view.downgrade();
    let before_overlays = overlays(cx, &view);
    let before_selected = cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay()));
    let before_viewport = viewport(cx, &view);
    let before_revision = state_revision(cx, &view);
    let before_summary =
        cx.update(|_, cx| view.read_with(cx, |view, _| view.accessibility_summary()));
    assert!(before_summary.contains("深色主题"));
    assert!(before_summary.contains("已选中趋势线"));
    let before_frame = frame_stats(cx, &view).frame_index;

    assert!(view.update(cx, |view, cx| view.toggle_theme(cx)));
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.is_light_theme())));
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.theme().clone())),
        Theme::light()
    );
    assert_eq!(
        view.entity_id(),
        entity_id,
        "toggle_theme must not rebuild Entity"
    );
    assert!(weak.upgrade().is_some());
    assert_eq!(overlays(cx, &view), before_overlays);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay())),
        before_selected
    );
    assert_eq!(viewport(cx, &view), before_viewport);
    assert_eq!(state_revision(cx, &view), before_revision);
    draw(cx);
    assert!(frame_stats(cx, &view).frame_index > before_frame);
    let after_summary =
        cx.update(|_, cx| view.read_with(cx, |view, _| view.accessibility_summary()));
    assert!(after_summary.contains("浅色主题"));
    assert!(after_summary.contains("已选中趋势线"));

    assert!(view.update(cx, |view, cx| view.toggle_theme(cx)));
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.is_light_theme())));
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.theme().clone())),
        Theme::dark()
    );
    assert_eq!(view.entity_id(), entity_id);
    assert_eq!(overlays(cx, &view), before_overlays);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay())),
        before_selected
    );
}

#[gpui::test]
fn accessible_wrapper_exposes_role_label_and_tab_focus_without_geometry_shift(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.simulate_accessibility_activation();
    draw(cx);
    let summary = cx.update(|_, cx| view.read_with(cx, |view, _| view.accessibility_summary()));
    let summary = summary.to_string();
    assert!(summary.contains(SYMBOL));
    assert!(summary.contains("1 分钟"));
    assert!(summary.contains("120 根 K 线"));
    assert!(summary.contains("0 个画线"));
    assert!(summary.contains("深色主题"));

    let stats_before = frame_stats(cx, &view);
    let plot_before = solved(cx, &view).panes[0].plot;
    let bounds_before = cx
        .debug_bounds("klinegp-chart")
        .expect("accessible wrapper debug bounds");
    assert!((bounds_before.size.width.to_f64() - stats_before.width).abs() < 1e-3);
    assert!((bounds_before.size.height.to_f64() - stats_before.height).abs() < 1e-3);
    assert!(cx.debug_bounds("klinegp-chart-focus-ring").is_none());
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));

    let tree = a11y_tree(cx);
    let mut wrapper_node = None;
    for node in tree["nodes"].as_object().expect("nodes object").values() {
        if node["aria"]["label"].as_str() == Some(summary.as_str()) {
            wrapper_node = Some(node.clone());
            break;
        }
    }
    let wrapper_node = wrapper_node.expect("wrapper aria_label appears in the a11y tree");
    assert_eq!(wrapper_node["aria"]["role"], "Group");

    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    assert!(cx.update(|window, cx| window.focused(cx).is_some()));
    assert_eq!(
        a11y_focus_role_label(cx),
        Some(("Group".to_owned(), summary.clone())),
        "first Tab stop must be the accessible chart wrapper"
    );
    let ring = cx
        .debug_bounds("klinegp-chart-focus-ring")
        .expect("focused wrapper paints focus ring");
    assert!((ring.origin.x.to_f64() - bounds_before.origin.x.to_f64()).abs() < 0.01);
    assert!((ring.origin.y.to_f64() - bounds_before.origin.y.to_f64()).abs() < 0.01);
    assert!((ring.size.width.to_f64() - bounds_before.size.width.to_f64()).abs() < 0.01);
    assert!((ring.size.height.to_f64() - bounds_before.size.height.to_f64()).abs() < 0.01);
    let stats_after = frame_stats(cx, &view);
    assert_eq!(
        stats_after.width, stats_before.width,
        "focus ring must not shrink scene width"
    );
    assert_eq!(
        stats_after.height, stats_before.height,
        "focus ring must not shrink scene height"
    );
    assert_eq!(solved(cx, &view).panes[0].plot, plot_before);

    cx.update(|window, cx| window.blur(cx));
    draw(cx);
    assert!(cx.debug_bounds("klinegp-chart-focus-ring").is_none());
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));
    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    assert!(
        cx.debug_bounds("klinegp-chart-focus-ring").is_some(),
        "Tab can focus the chart again after blur"
    );
}

#[gpui::test]
fn keyboard_navigation_requires_chart_wrapper_focus(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(300),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));

    let before = viewport(cx, &view);
    cx.simulate_keystrokes("home");
    assert_eq!(
        viewport(cx, &view),
        before,
        "unfocused chart must not consume Home"
    );

    cx.update(|window, cx| window.focus_next(cx));
    draw(cx);
    assert!(cx.update(|window, cx| window.focused(cx).is_some()));
    cx.simulate_keystrokes("home");
    let home = viewport(cx, &view);
    assert!(
        home.right < before.right,
        "focused chart consumes Home for panning"
    );
    cx.simulate_keystrokes("right");
    let panned = viewport(cx, &view);
    assert!(
        panned.right > home.right,
        "focused chart consumes Right for panning"
    );
    cx.simulate_keystrokes("left");
    let left = viewport(cx, &view);
    assert!(
        left.right < panned.right,
        "focused chart consumes Left for panning"
    );

    cx.update(|window, cx| window.blur(cx));
    draw(cx);
    let after_blur = viewport(cx, &view);
    cx.simulate_keystrokes("right");
    assert_eq!(
        viewport(cx, &view),
        after_blur,
        "blurred chart must not consume Right"
    );
}

#[gpui::test]
fn toolbar_buttons_are_keyboard_focusable_and_activate_with_space_and_enter(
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
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.simulate_accessibility_activation();
    draw(cx);
    assert!(cx.debug_bounds("overlay-toolbar-10").is_some());
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));

    let mut reached_theme = false;
    let mut visited_roles = Vec::new();
    for _ in 0..24 {
        cx.update(|window, cx| window.focus_next(cx));
        draw(cx);
        let focused = a11y_focus_role_label(cx);
        if let Some((role, label)) = &focused {
            visited_roles.push(format!("{role}:{label}"));
            if role == "Button" && label == "主题" {
                reached_theme = true;
                break;
            }
        }
    }
    assert!(
        reached_theme,
        "Tab must reach the theme button; visited={visited_roles:?}"
    );

    let vp_before = viewport(cx, &view);
    cx.simulate_keystrokes("right");
    assert_eq!(
        viewport(cx, &view),
        vp_before,
        "chart must not consume arrow keys while a toolbar button is focused"
    );
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.is_light_theme())));
    cx.simulate_keystrokes("space");
    release_key(cx, "space");
    draw(cx);
    assert!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.is_light_theme())),
        "Space activates the focused theme button"
    );
    assert_eq!(
        a11y_focus_role_label(cx),
        Some(("Button".to_owned(), "主题".to_owned())),
        "focus stays on the theme button after activation"
    );
    cx.simulate_keystrokes("enter");
    release_key(cx, "enter");
    draw(cx);
    assert!(
        !cx.update(|_, cx| view.read_with(cx, |view, _| view.is_light_theme())),
        "Enter activates the focused theme button again"
    );
}

#[gpui::test]
fn high_dpi_scale_changes_clear_text_cache_and_keep_labels(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    cx.simulate_scale_factor_change(1.0);
    draw(cx);
    let one = frame_stats(cx, &view);
    let labels_one = scene_texts(cx, &view);
    assert_eq!(one.scale_factor, 1.0);
    assert!(one.text_cache.entries > 0);
    assert!(one.text_cache.misses > 0);
    assert_eq!(one.paint.skipped_total(), 0);
    assert!(one.paint.texts > 0);

    cx.simulate_scale_factor_change(2.0);
    draw(cx);
    let two = frame_stats(cx, &view);
    let labels_two = scene_texts(cx, &view);
    assert_eq!(two.scale_factor, 2.0);
    assert!(
        two.text_cache.misses > one.text_cache.misses,
        "scale change forces reshapes"
    );
    assert_eq!(
        two.text_cache.entries, one.text_cache.entries,
        "same label set is rebuilt"
    );
    assert_eq!(two.paint.texts, one.paint.texts);
    assert_eq!(two.paint.skipped_total(), 0);
    assert_eq!(labels_two, labels_one, "labels are unchanged at 2x scale");

    cx.simulate_scale_factor_change(1.0);
    draw(cx);
    let back = frame_stats(cx, &view);
    let labels_back = scene_texts(cx, &view);
    assert_eq!(back.scale_factor, 1.0);
    assert!(
        back.text_cache.misses > two.text_cache.misses,
        "going back to 1x reshapes again"
    );
    assert_eq!(back.text_cache.entries, two.text_cache.entries);
    assert_eq!(back.paint.texts, two.paint.texts);
    assert_eq!(back.paint.skipped_total(), 0);
    assert_eq!(labels_back, labels_one);
}

#[gpui::test]
fn accessibility_summary_tracks_selection_tool_and_theme(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let initial = cx.update(|_, cx| view.read_with(cx, |view, _| view.accessibility_summary()));
    assert!(initial.contains("0 个画线"));
    assert!(initial.contains("深色主题"));

    let overlay = make_overlay();
    let id = overlay.id;
    view.update(cx, |view, cx| view.replace_overlays(vec![overlay], cx))
        .expect("valid replace");
    assert!(view.update(cx, |view, cx| view.select_overlay(id, cx)));
    let selected = cx.update(|_, cx| view.read_with(cx, |view, _| view.accessibility_summary()));
    assert!(selected.contains("1 个画线"));
    assert!(selected.contains("已选中趋势线"));

    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::HorizontalLine), cx)
    }));
    let tool = cx.update(|_, cx| view.read_with(cx, |view, _| view.accessibility_summary()));
    assert!(tool.contains("当前工具水平线"));
    assert!(
        !tool.contains("已选中"),
        "SetOverlayTool(Some) clears selection"
    );
    assert!(view.update(cx, |view, cx| view.toggle_theme(cx)));
    let light = cx.update(|_, cx| view.read_with(cx, |view, _| view.accessibility_summary()));
    assert!(light.contains("浅色主题"));
    assert!(light.contains("当前工具水平线"));
}
