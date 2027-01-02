#![cfg(feature = "gpui-test-support")]
//! P29 自定义 tooltip 内容：上下文、动态几何、运行时切换、隐藏/回退与缓存语义。

use std::sync::{Arc, Mutex};

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use klinegp_core::{
    Bar, CROSSHAIR_TEXT_WIDTH_FACTOR, ChartTimeZone, DisplayOptions, Layer, PaneId, Period, Prim,
    Scene, ScenePrim, Series, TOOLTIP_FONT_SIZE, TOOLTIP_LINE_HEIGHT, TOOLTIP_PAD_X, TOOLTIP_PAD_Y,
    Theme, TooltipContext, TooltipFormatter, format_change_percent_with_options,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const SYMBOL: &str = "P29-GPUI";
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

fn hover_plot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) {
    let plot = snapshot(cx, view, |view| {
        view.solved_layout()
            .expect("solved layout before hover")
            .panes[0]
            .plot
    });
    cx.simulate_mouse_move(
        point(
            px((plot.left() + plot.width * 0.5) as f32),
            px((plot.top() + plot.height * 0.5) as f32),
        ),
        None,
        Modifiers::none(),
    );
    draw(cx);
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-6,
        "{what}: expected {expected}, got {actual}"
    );
}

fn tooltip_texts(scene: &Scene) -> Vec<String> {
    layer_texts(scene, Layer::Tooltip)
}

fn layer_texts(scene: &Scene, layer: Layer) -> Vec<String> {
    layer_prims(scene, layer)
        .into_iter()
        .filter_map(|item| match &item.prim {
            Prim::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

fn layer_prims(scene: &Scene, layer: Layer) -> Vec<&ScenePrim> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == layer)
        .collect()
}

fn default_tooltip_lines(series: &Series, index: usize, options: &DisplayOptions) -> Vec<String> {
    let bar = series.get(index).expect("bar at crosshair index");
    let change = if index == 0 {
        "Chg N/A".to_owned()
    } else {
        let previous = series.get(index - 1).expect("previous bar").close;
        if !previous.is_finite() || previous == 0.0 || !bar.close.is_finite() {
            "Chg N/A".to_owned()
        } else {
            format!(
                "Chg {}",
                format_change_percent_with_options(
                    (bar.close - previous) / previous * 100.0,
                    options,
                )
            )
        }
    };
    vec![
        ChartTimeZone::default().format_tooltip_time(bar.ts, options.show_timezone_suffix),
        format!("O {}", options.format_price(bar.open)),
        format!("H {}", options.format_price(bar.high)),
        format!("L {}", options.format_price(bar.low)),
        format!("C {}", options.format_price(bar.close)),
        change,
        format!("Vol {}", options.format_volume(bar.volume)),
    ]
}

fn tooltip_quad(scene: &Scene) -> klinegp_core::Rect {
    let prims = layer_prims(scene, Layer::Tooltip);
    match &prims.first().expect("tooltip background prim").prim {
        Prim::Quad { rect, .. } => *rect,
        other => panic!("tooltip background must be a quad, got {other:?}"),
    }
}

#[gpui::test]
fn configured_formatter_uses_context_dynamic_geometry_and_runtime_restore_default(
    cx: &mut TestAppContext,
) {
    let seen = Arc::new(Mutex::new(Vec::<(TooltipContext, Vec<String>)>::new()));
    let capture = Arc::clone(&seen);
    let custom = TooltipFormatter::new().with_lines(move |ctx, builtin| {
        capture
            .lock()
            .expect("capture lock")
            .push((ctx, builtin.to_vec()));
        vec![
            format!("CUSTOM #{}", ctx.index),
            format!("CLOSE {:.2}", ctx.bar.close),
        ]
    });
    let config = ChartConfig {
        tooltip_formatter: custom.clone(),
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), config, Theme::dark(), cx)
    });
    draw(cx);
    assert!(
        snapshot(cx, &view, |view| view.tooltip_formatter() == &custom),
        "configured formatter is readable from the View"
    );
    assert!(
        seen.lock().expect("capture lock").is_empty(),
        "no crosshair means the formatter is not invoked"
    );
    assert!(
        snapshot(cx, &view, |view| view.state().crosshair().is_none()),
        "baseline has no crosshair"
    );

    hover_plot(cx, &view);
    let crosshair = snapshot(cx, &view, |view| {
        view.state().crosshair().expect("hover sets crosshair")
    });
    let series = snapshot(cx, &view, |view| view.series().clone());
    let bar = series.get(crosshair.index).expect("bar at crosshair");
    let state_revision = snapshot(cx, &view, |view| view.state().revision());
    let calls = seen.lock().expect("capture lock");
    assert!(!calls.is_empty(), "crosshair draw invokes formatter");
    let (context, builtin) = calls.last().expect("last formatter call").clone();
    assert_eq!(context.pane, PaneId(0));
    assert_eq!(context.index, crosshair.index);
    assert_eq!(context.period, Period::Min1);
    assert_eq!(context.bar, bar);
    if crosshair.index > 0 {
        let previous = series.get(crosshair.index - 1).expect("previous bar").close;
        assert_eq!(context.previous_close, Some(previous));
        let expected = (bar.close - previous) / previous * 100.0;
        close(
            context.change_percent.expect("change percent"),
            expected,
            "change percent",
        );
    } else {
        assert_eq!(context.previous_close, None);
        assert_eq!(context.change_percent, None);
    }
    assert_eq!(builtin.len(), 7);
    assert_eq!(
        builtin,
        default_tooltip_lines(&series, crosshair.index, &DisplayOptions::default()),
        "fallback rows are the builtin formatted tooltip"
    );
    drop(calls);

    let scene = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("custom scene after hover")
    });
    let expected = vec![
        format!("CUSTOM #{}", crosshair.index),
        format!("CLOSE {:.2}", bar.close),
    ];
    assert_eq!(tooltip_texts(&scene), expected);
    let prims = layer_prims(&scene, Layer::Tooltip);
    assert_eq!(prims.len(), 3, "one quad plus two custom lines");
    let rect = tooltip_quad(&scene);
    close(
        rect.height,
        2.0 * TOOLTIP_PAD_Y + 2.0 * TOOLTIP_LINE_HEIGHT,
        "two-line tooltip height",
    );
    let max_chars = expected
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    close(
        rect.width,
        max_chars as f64 * TOOLTIP_FONT_SIZE * CROSSHAIR_TEXT_WIDTH_FACTOR + 2.0 * TOOLTIP_PAD_X,
        "two-line tooltip width",
    );
    let lines: Vec<(f64, f64)> = prims
        .iter()
        .filter_map(|item| match &item.prim {
            Prim::Text { pos, .. } => Some((pos.x, pos.y)),
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 2);
    for (line_index, (x, y)) in lines.iter().enumerate() {
        close(*x, rect.left() + TOOLTIP_PAD_X, "custom line x");
        close(
            *y,
            rect.top() + TOOLTIP_PAD_Y + line_index as f64 * TOOLTIP_LINE_HEIGHT,
            "custom line y",
        );
    }
    assert!(
        rect.left() >= 6.0 && rect.top() >= 6.0,
        "tooltip respects edge margin"
    );

    // 运行时恢复默认：保留同一十字光标与状态修订，只替换 tooltip 内容与几何。
    let unchanged = view.update(cx, |view, cx| {
        view.set_tooltip_formatter(TooltipFormatter::default(), cx)
    });
    assert!(unchanged);
    draw(cx);
    let (default_scene, after_crosshair, after_revision) = snapshot(cx, &view, |view| {
        (
            view.scene_for_tests()
                .expect("default scene after runtime switch"),
            view.state().crosshair(),
            view.state().revision(),
        )
    });
    assert_eq!(after_crosshair, Some(crosshair));
    assert_eq!(after_revision, state_revision);
    let expected_default =
        default_tooltip_lines(&series, crosshair.index, &DisplayOptions::default());
    assert_eq!(tooltip_texts(&default_scene), expected_default);
    assert_eq!(layer_prims(&default_scene, Layer::Tooltip).len(), 8);
    close(
        tooltip_quad(&default_scene).height,
        2.0 * TOOLTIP_PAD_Y + 7.0 * TOOLTIP_LINE_HEIGHT,
        "restored seven-line height",
    );
    assert!(snapshot(cx, &view, |view| {
        view.tooltip_formatter() == &TooltipFormatter::default()
    }));

    // 相同空格式化器无操作：保留缓存、不请求重绘。
    let cached = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("default cache before no-op")
    });
    assert!(!view.update(cx, |view, cx| {
        view.set_tooltip_formatter(TooltipFormatter::default(), cx)
    }));
    let still_cached = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("default cache after no-op")
    });
    assert!(Arc::ptr_eq(&cached, &still_cached));
    assert_eq!(
        snapshot(cx, &view, |view| view.state().revision()),
        after_revision
    );
}

#[gpui::test]
fn runtime_formatter_hides_falls_back_and_replaces_tooltip_without_touching_crosshair(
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
    draw(cx);
    hover_plot(cx, &view);
    let (crosshair, state_revision) = snapshot(cx, &view, |view| {
        (view.state().crosshair(), view.state().revision())
    });
    let crosshair = crosshair.expect("hover sets crosshair");
    let baseline_scene = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("baseline scene")
    });
    let baseline_tooltip = tooltip_texts(&baseline_scene);
    assert_eq!(baseline_tooltip.len(), 7);
    let baseline_crosshair_texts = layer_texts(&baseline_scene, Layer::Crosshair);
    let baseline_crosshair_prims = layer_prims(&baseline_scene, Layer::Crosshair).len();

    // 空 Vec 仅隐藏 OHLC tooltip；十字线、轴气泡、光标状态与状态修订不变。
    let hidden = TooltipFormatter::new().with_lines(|_, _| Vec::new());
    assert!(view.update(cx, |view, cx| view.set_tooltip_formatter(hidden, cx)));
    draw(cx);
    let hidden_scene = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("hidden scene")
    });
    assert!(layer_prims(&hidden_scene, Layer::Tooltip).is_empty());
    assert_eq!(
        layer_texts(&hidden_scene, Layer::Crosshair),
        baseline_crosshair_texts
    );
    assert_eq!(
        layer_prims(&hidden_scene, Layer::Crosshair).len(),
        baseline_crosshair_prims
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.state().crosshair()),
        Some(crosshair)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.state().revision()),
        state_revision
    );

    // 含控制字符的自定义行整体回退内置七行，不能泄漏损坏的行。
    let invalid = TooltipFormatter::new()
        .with_lines(|_, _| vec!["SHOULD NOT APPEAR".to_owned(), "bad\nline".to_owned()]);
    assert!(view.update(cx, |view, cx| view.set_tooltip_formatter(invalid, cx)));
    draw(cx);
    let fallback_scene = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("fallback scene")
    });
    assert_eq!(tooltip_texts(&fallback_scene), baseline_tooltip);
    assert!(
        !tooltip_texts(&fallback_scene)
            .iter()
            .any(|line| line.contains("SHOULD NOT APPEAR"))
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.state().crosshair()),
        Some(crosshair)
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.state().revision()),
        state_revision
    );

    // 不同内容的回调按 Arc 身份生效；同一回调再次设置无操作并保留缓存。
    let custom_lines = vec!["A".to_owned(), "B".to_owned(), "C".to_owned()];
    let returned = custom_lines.clone();
    let custom = TooltipFormatter::new().with_lines(move |_, _| returned.clone());
    assert!(view.update(cx, |view, cx| {
        view.set_tooltip_formatter(custom.clone(), cx)
    }));
    draw(cx);
    let (custom_scene, custom_revision) = snapshot(cx, &view, |view| {
        (
            view.scene_for_tests().expect("custom scene"),
            view.state().revision(),
        )
    });
    assert_eq!(tooltip_texts(&custom_scene), custom_lines);
    assert_eq!(
        tooltip_quad(&custom_scene).height,
        2.0 * TOOLTIP_PAD_Y + 3.0 * TOOLTIP_LINE_HEIGHT,
        "runtime three-line tooltip height"
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.state().crosshair()),
        Some(crosshair)
    );
    assert_eq!(custom_revision, state_revision);
    assert_eq!(snapshot(cx, &view, |view| view.state().overlays().len()), 0);
    assert_eq!(snapshot(cx, &view, |view| view.series().len()), 120);

    assert!(!view.update(cx, |view, cx| { view.set_tooltip_formatter(custom, cx) }));
    let still_cached = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("custom scene after no-op")
    });
    assert!(Arc::ptr_eq(&custom_scene, &still_cached));
    assert_eq!(
        snapshot(cx, &view, |view| view.state().revision()),
        custom_revision
    );
}
