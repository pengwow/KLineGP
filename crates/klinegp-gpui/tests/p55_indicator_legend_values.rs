#![cfg(feature = "gpui-test-support")]
//! P55 指标图例十字光标数值：悬停时图例追加当前 bar 的输出值并随 bar 移动变化，
//! 指针离开后恢复纯标签；隐藏输出不显示数值，展示选项的精度控制生效；指针位于图例
//! 命中区时冻结十字光标，图例布局在悬停/点击期间保持稳定。

use gpui::{
    Entity, Modifiers, MouseButton, MouseExitEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};
use klinegp_core::indicator::{IndicatorId, OutputColor};
use klinegp_core::{
    Bar, DisplayOptions, Period, Prim, Series, SolvedLayout, SymbolId, Theme,
    format_price_with_options, format_volume_with_options,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const SYMBOL: &str = "P55-LEGEND";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let base = 100.0 + (i % 29) as f64 * 0.5;
            let wave = ((i as f64) * 0.11).sin() * 3.0;
            let open = base;
            let close = base + wave + if i % 2 == 0 { 0.4 } else { -0.2 };
            Bar {
                ts: BASE_TS + i as i64 * STEP,
                open,
                high: open.max(close) + 0.4,
                low: open.min(close) - 0.3,
                close,
                volume: 800.0 + (i % 13) as f64 * 90.0,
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

fn snapshot<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn solved(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> SolvedLayout {
    snapshot(cx, view, |view| {
        view.solved_layout()
            .expect("a draw must have cached a solved layout")
    })
}

fn window_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    x: f64,
    y: f64,
) -> Point<Pixels> {
    let origin_y = snapshot(cx, view, |view| match view.overlay_toolbar_layout() {
        Some(layout) => layout.rect.bottom(),
        None => 0.0,
    });
    point(px(x as f32), px((origin_y + y) as f32))
}

fn plot_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    pane: usize,
    fx: f64,
    fy: f64,
) -> Point<Pixels> {
    let plot = solved(cx, view).panes[pane].plot;
    window_point(
        cx,
        view,
        plot.left() + plot.width * fx,
        plot.top() + plot.height * fy,
    )
}

fn scene_texts(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<String> {
    snapshot(cx, view, |view| view.scene_texts_for_tests())
}

fn crosshair_index(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<usize> {
    snapshot(cx, view, |view| {
        view.state().crosshair().map(|crosshair| crosshair.index)
    })
}

/// 某图例文本相对 plot 的位置中心（scene-local 坐标转窗口坐标）。
fn legend_text_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    label: &str,
) -> Point<Pixels> {
    let pos = snapshot(cx, view, |view| {
        let scene = view
            .scene_for_tests()
            .expect("a draw must have cached a scene");
        scene
            .prims
            .iter()
            .find_map(|sp| match &sp.prim {
                Prim::Text { text, pos, .. } if text == label => Some(*pos),
                _ => None,
            })
            .unwrap_or_else(|| panic!("legend text {label:?} not found"))
    });
    window_point(cx, view, pos.x + 6.0, pos.y + 8.0)
}

fn display_options(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> DisplayOptions {
    snapshot(cx, view, |view| *view.display_options())
}

fn format_value(color: OutputColor, value: f64, options: &DisplayOptions) -> String {
    if matches!(color, OutputColor::Volume) {
        format_volume_with_options(value, options)
    } else {
        format_price_with_options(value, options)
    }
}

/// 当前 bar 上所有可见输出的期望图例标签。
fn expected_labels(view: &KLineChartView, index: usize, options: &DisplayOptions) -> Vec<String> {
    let mut labels = Vec::new();
    for pane in &view.layout().panes {
        for id in &pane.indicators {
            let Some(entry) = view.indicators().entry(*id) else {
                continue;
            };
            let outputs = entry.outputs();
            if outputs.len() == 1 {
                if let Some(value) = entry
                    .is_visible(0)
                    .then(|| entry.runtime().value(0, index))
                    .flatten()
                {
                    labels.push(format!(
                        "{}: {}",
                        entry.display_name(),
                        format_value(outputs[0].color, value, options)
                    ));
                }
            } else {
                for (output, spec) in outputs.iter().enumerate() {
                    if let Some(value) = entry
                        .is_visible(output)
                        .then(|| entry.runtime().value(output, index))
                        .flatten()
                    {
                        labels.push(format!(
                            "{}: {}",
                            spec.name,
                            format_value(spec.color, value, options)
                        ));
                    }
                }
            }
        }
    }
    labels
}

fn hover_default(cx: &mut TestAppContext) -> (Entity<KLineChartView>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(160), ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    (view, cx)
}

#[gpui::test]
fn crosshair_shows_indicator_legend_values_and_clears_after_exit(cx: &mut TestAppContext) {
    let (view, cx) = hover_default(cx);
    let initial = scene_texts(cx, &view);
    assert!(initial.iter().any(|text| text == "MA(20)"));
    assert!(initial.iter().any(|text| text == "MACD(12,26,9)"));
    for bare in ["MA(20): ", "MA(60): ", "VOL: ", "DIF: ", "RSI6: "] {
        assert!(
            initial.iter().all(|text| !text.starts_with(bare)),
            "no crosshair must not show values: {initial:?}"
        );
    }

    let first = plot_point(cx, &view, 0, 0.5, 0.5);
    cx.simulate_mouse_move(first, None, Modifiers::none());
    draw(cx);
    let first_index = crosshair_index(cx, &view).expect("pointer hover sets a crosshair");
    let options = display_options(cx, &view);
    let first_texts = scene_texts(cx, &view);
    let expected_first = snapshot(cx, &view, |view| {
        expected_labels(view, first_index, &options)
    });
    assert_eq!(expected_first.len(), 9, "default set has 9 outputs");
    for label in &expected_first {
        assert!(
            first_texts.contains(label),
            "hovered legend value {label:?} missing: {first_texts:?}"
        );
    }
    assert!(first_texts.iter().any(|text| text == "MACD(12,26,9)"));
    assert!(first_texts.iter().any(|text| text == "RSI(6,12,24)"));
    assert!(first_texts.iter().all(|text| text != "MA(20)"));

    let second = plot_point(cx, &view, 0, 0.25, 0.5);
    cx.simulate_mouse_move(second, None, Modifiers::none());
    draw(cx);
    let second_index = crosshair_index(cx, &view).expect("crosshair follows the pointer");
    assert_ne!(first_index, second_index);
    let second_texts = scene_texts(cx, &view);
    let expected_second = snapshot(cx, &view, |view| {
        expected_labels(view, second_index, &options)
    });
    for label in &expected_second {
        assert!(
            second_texts.contains(label),
            "moved legend value {label:?} missing: {second_texts:?}"
        );
    }
    assert_ne!(
        first_texts, second_texts,
        "legend values must follow the crosshair bar"
    );

    cx.simulate_event(MouseExitEvent {
        position: second,
        pressed_button: None,
        modifiers: Modifiers::none(),
    });
    draw(cx);
    assert!(crosshair_index(cx, &view).is_none());
    let after_exit = scene_texts(cx, &view);
    for bare in [
        "MA(20)", "MA(60)", "VOL", "DIF", "DEA", "RSI6", "RSI12", "RSI24",
    ] {
        assert!(
            after_exit.iter().any(|text| text == bare),
            "bare label {bare:?} must return after exit: {after_exit:?}"
        );
    }
    for prefix in ["MA(20): ", "VOL: ", "DIF: ", "RSI6: "] {
        assert!(
            after_exit.iter().all(|text| !text.starts_with(prefix)),
            "values must clear after exit: {after_exit:?}"
        );
    }
}

#[gpui::test]
fn hidden_outputs_keep_bare_legend_labels_while_hovering(cx: &mut TestAppContext) {
    let (view, cx) = hover_default(cx);
    let at = plot_point(cx, &view, 0, 0.5, 0.5);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    let index = crosshair_index(cx, &view).expect("crosshair after hover");
    let options = display_options(cx, &view);

    view.update(cx, |view, cx| {
        assert!(view.toggle_indicator_output(IndicatorId(0), 0, cx)); // MA(20)
        assert!(view.toggle_indicator_output(IndicatorId(3), 2, cx)); // MACD 柱
        assert!(view.toggle_indicator_output(IndicatorId(4), 1, cx)); // RSI12
    });
    draw(cx);
    let texts = scene_texts(cx, &view);
    for bare in ["MA(20)", "MACD", "RSI12"] {
        assert!(
            texts.iter().any(|text| text == bare),
            "hidden output {bare:?} must keep a bare label: {texts:?}"
        );
        assert!(
            texts
                .iter()
                .all(|text| !text.starts_with(&format!("{bare}: "))),
            "hidden output {bare:?} must not show a value: {texts:?}"
        );
    }
    let expected = snapshot(cx, &view, |view| expected_labels(view, index, &options));
    for label in &expected {
        assert!(
            texts.contains(label),
            "visible legend value {label:?} missing: {texts:?}"
        );
    }
    for prefix in ["MA(60): ", "VOL: ", "DIF: ", "DEA: ", "RSI6: ", "RSI24: "] {
        assert!(
            texts.iter().any(|text| text.starts_with(prefix)),
            "visible output {prefix:?} should keep its value: {texts:?}"
        );
    }
}

#[gpui::test]
fn hover_legend_values_follow_configured_display_precision(cx: &mut TestAppContext) {
    let options = DisplayOptions {
        price_precision: Some(4),
        volume_precision: Some(1),
        group_thousands: true,
        trim_trailing_zeros: false,
        ..DisplayOptions::default()
    };
    let config = ChartConfig {
        display: options,
        ..ChartConfig::default()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(160), config, Theme::dark(), cx)
    });
    draw(cx);
    let at = plot_point(cx, &view, 0, 0.5, 0.5);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    let index = crosshair_index(cx, &view).expect("crosshair after hover");
    let texts = scene_texts(cx, &view);
    let expected = snapshot(cx, &view, |view| expected_labels(view, index, &options));
    for label in &expected {
        assert!(
            texts.contains(label),
            "formatted legend value {label:?} missing: {texts:?}"
        );
    }
    let dif = texts
        .iter()
        .find(|text| text.starts_with("DIF: "))
        .expect("DIF legend value");
    let dif_value = dif.strip_prefix("DIF: ").expect("DIF prefix");
    assert_eq!(
        dif_value.split('.').nth(1).map(str::len),
        Some(4),
        "DIF must keep 4 decimals: {dif:?}"
    );
    let vol = texts
        .iter()
        .find(|text| text.starts_with("VOL: "))
        .expect("VOL legend value");
    let vol_value = vol.strip_prefix("VOL: ").expect("VOL prefix");
    assert_eq!(
        vol_value.split('.').nth(1).map(str::len),
        Some(1),
        "VOL must keep 1 decimal: {vol:?}"
    );
}

#[gpui::test]
fn hovering_legend_freezes_crosshair_and_click_toggles_output(cx: &mut TestAppContext) {
    let (view, cx) = hover_default(cx);
    let at = legend_text_point(cx, &view, "MA(20)");
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    assert!(
        crosshair_index(cx, &view).is_none(),
        "hovering the legend must not activate the crosshair"
    );
    let texts = scene_texts(cx, &view);
    assert!(
        texts.iter().any(|text| text == "MA(20)"),
        "legend keeps its bare label while hovered: {texts:?}"
    );
    assert!(
        texts.iter().all(|text| !text.starts_with("MA(20): ")),
        "legend hover must not append values: {texts:?}"
    );

    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(
        !snapshot(cx, &view, |view| view
            .indicators()
            .is_visible(IndicatorId(0), 0)),
        "clicking the stable MA(20) hit area must toggle its output"
    );
    assert!(crosshair_index(cx, &view).is_none());
}
