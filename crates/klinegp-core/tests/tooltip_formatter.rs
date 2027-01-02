//! P29 tooltip 自定义内容回调：上下文、清理规则、动态几何与跨 pane 命中。

use std::sync::{Arc, Mutex};

use klinegp_core::{
    Bar, CROSSHAIR_TEXT_WIDTH_FACTOR, ChartLayout, ChartTimeZone, CrosshairState, DisplayOptions,
    Layer, MAX_TOOLTIP_LINES, MainChartLayout, PaneId, Period, PriceScale, PriceScaleMode, Prim,
    Rect, Scene, SceneBuilder, Series, TOOLTIP_FONT_SIZE, TOOLTIP_LINE_HEIGHT, TOOLTIP_PAD_X,
    TOOLTIP_PAD_Y, Theme, TooltipContext, TooltipFormatter, Viewport, build_crosshair_with_options,
    build_crosshair_with_options_and_tooltip_formatter, build_pane_crosshair_with_options,
    build_pane_crosshair_with_options_and_tooltip_formatter, solve_layout,
};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

fn linear(min: f64, max: f64) -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min,
        max,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

fn series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let open = 100.0 + index as f64 * 0.5 + (index % 3) as f64 * 0.25;
            let close = open + if index.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + index as i64 * STEP_MS,
                open,
                high: open.max(close) + 0.6,
                low: open.min(close) - 0.4,
                close,
                volume: 1000.0 + index as f64 * 10.5,
            }
        })
        .collect();
    Series::from_closed("P29-CORE", Period::Min1, bars).expect("valid deterministic series")
}

fn main_layout() -> MainChartLayout {
    MainChartLayout::from_available(Rect::new(0.0, 0.0, 1000.0, 700.0))
}

fn viewport() -> Viewport {
    Viewport {
        right: 15.0,
        bar_width: 5.0,
        right_padding_ratio: 0.08,
    }
}

fn layer_prims(scene: &Scene, layer: Layer) -> Vec<&klinegp_core::ScenePrim> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == layer)
        .collect()
}

fn layer_texts(scene: &Scene, layer: Layer) -> Vec<String> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == layer)
        .filter_map(|item| match &item.prim {
            Prim::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

fn single_scene(
    series: &Series,
    viewport: &Viewport,
    scale: &PriceScale,
    layout: &MainChartLayout,
    crosshair: Option<CrosshairState>,
    options: &DisplayOptions,
    formatter: &TooltipFormatter,
) -> (usize, Scene) {
    let mut builder = SceneBuilder::new();
    let count = build_crosshair_with_options_and_tooltip_formatter(
        &mut builder,
        series,
        viewport,
        scale,
        layout,
        &Theme::dark(),
        crosshair,
        options,
        &ChartTimeZone::fixed(options.timezone),
        formatter,
    );
    assert_eq!(count, builder.len(), "return count must equal push count");
    (count, builder.finish())
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "{what}: expected {expected}, got {actual}"
    );
}

#[test]
fn context_from_series_builder_equality_and_debug_are_stable() {
    let series = series(12);
    assert!(TooltipContext::from_series(&series, PaneId(0), 12).is_none());
    let first = TooltipContext::from_series(&series, PaneId(0), 0).expect("first bar context");
    assert_eq!(first.pane, PaneId(0));
    assert_eq!(first.index, 0);
    assert_eq!(first.period, Period::Min1);
    assert_eq!(first.bar, series.get(0).expect("bar 0"));
    assert_eq!(first.previous_close, None);
    assert_eq!(first.change_percent, None);

    let context = TooltipContext::from_series(&series, PaneId(3), 5).expect("bar 5 context");
    let bar = series.get(5).expect("bar 5");
    let previous = series.get(4).expect("bar 4");
    assert_eq!(context.pane, PaneId(3));
    assert_eq!(context.index, 5);
    assert_eq!(context.bar, bar);
    assert_eq!(context.previous_close, Some(previous.close));
    let expected_change = (bar.close - previous.close) / previous.close * 100.0;
    close(
        context.change_percent.expect("change percent"),
        expected_change,
        "change percent matches builtin formula",
    );

    let default = TooltipFormatter::default();
    assert!(!default.has_lines());
    assert_eq!(default, TooltipFormatter::new());
    assert!(!format!("{default:?}").contains("lines: true"));
    let fallback: Vec<String> = ["T", "O", "H", "L", "C", "Chg", "Vol"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(default.format_lines(context, &fallback), fallback);

    let seen = Arc::new(Mutex::new(Vec::<(TooltipContext, Vec<String>)>::new()));
    let capture = Arc::clone(&seen);
    let custom = TooltipFormatter::new().with_lines(move |ctx, builtin| {
        capture
            .lock()
            .expect("capture lock")
            .push((ctx, builtin.to_vec()));
        vec![format!("I={}", ctx.index), "  keep spaces  ".to_owned()]
    });
    assert!(custom.has_lines());
    let fallback_before = fallback.clone();
    assert_eq!(
        custom.format_lines(context, &fallback),
        vec!["I=5".to_owned(), "  keep spaces  ".to_owned()]
    );
    let seen = seen.lock().expect("capture lock");
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].0, context);
    assert_eq!(seen[0].1, fallback);
    assert_eq!(fallback, fallback_before, "fallback argument is read-only");

    assert_eq!(custom, custom.clone());
    assert_ne!(custom, TooltipFormatter::default());
    let other = TooltipFormatter::new().with_lines(|_, _| vec!["other".to_owned()]);
    assert_ne!(
        custom, other,
        "closure identity, not behavior, defines equality"
    );
    assert!(format!("{custom:?}").contains("lines: true"));
}

#[test]
fn formatter_hides_truncates_and_falls_back_atomically() {
    let series = series(4);
    let context = TooltipContext::from_series(&series, PaneId(0), 1).expect("context");
    let fallback: Vec<String> = ["T", "O", "H", "L", "C", "Chg", "Vol"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let format = |lines: Vec<String>| {
        TooltipFormatter::new()
            .with_lines(move |_, _| lines.clone())
            .format_lines(context, &fallback)
    };

    assert!(
        format(Vec::new()).is_empty(),
        "empty output hides the tooltip"
    );
    assert_eq!(
        format(vec!["one".to_owned(), "two".to_owned()]),
        vec!["one".to_owned(), "two".to_owned()]
    );
    assert_eq!(
        format(vec!["ok".to_owned(), "   ".to_owned()]),
        fallback,
        "blank line falls back to the builtin content"
    );
    for bad in ["bad\nline", "bad\tline", "bad\rline"] {
        assert_eq!(
            format(vec!["valid".to_owned(), bad.to_owned()]),
            fallback,
            "control character in {bad:?} falls back atomically"
        );
    }
    let long: Vec<String> = (0..MAX_TOOLTIP_LINES + 5)
        .map(|index| format!("line-{index}"))
        .collect();
    let truncated = format(long);
    assert_eq!(truncated.len(), MAX_TOOLTIP_LINES);
    assert_eq!(truncated[0], "line-0");
    assert_eq!(
        truncated[MAX_TOOLTIP_LINES - 1],
        format!("line-{}", MAX_TOOLTIP_LINES - 1)
    );
}

#[test]
fn single_pane_custom_lines_resize_tooltip_and_keep_bubbles() {
    let series = series(20);
    let layout = main_layout();
    let viewport = viewport();
    let scale = linear(90.0, 130.0);
    let options = DisplayOptions::default();
    let state = Some(CrosshairState {
        index: 5,
        y: layout.plot.top() + 200.0,
    });

    let mut old_builder = SceneBuilder::new();
    let old_count = build_crosshair_with_options(
        &mut old_builder,
        &series,
        &viewport,
        &scale,
        &layout,
        &Theme::dark(),
        state,
        &options,
    );
    let old_scene = old_builder.finish();
    let (baseline_count, baseline) = single_scene(
        &series,
        &viewport,
        &scale,
        &layout,
        state,
        &options,
        &TooltipFormatter::default(),
    );
    assert_eq!(baseline_count, old_count);
    assert_eq!(
        baseline, old_scene,
        "default formatter preserves legacy output exactly"
    );
    let baseline_tooltip = layer_texts(&baseline, Layer::Tooltip);
    assert_eq!(baseline_tooltip.len(), 7);
    let baseline_bubbles = layer_texts(&baseline, Layer::Crosshair);

    let custom_lines = vec![
        "P29".to_owned(),
        "CUSTOM TOOLTIP LINE".to_owned(),
        "IDX 5".to_owned(),
    ];
    let expected_lines = custom_lines.clone();
    let formatter = TooltipFormatter::new().with_lines(move |ctx, builtin| {
        assert_eq!(builtin.len(), 7);
        assert_eq!(ctx.index, 5);
        assert_eq!(ctx.pane, PaneId(0));
        custom_lines.clone()
    });
    let (count, scene) = single_scene(
        &series, &viewport, &scale, &layout, state, &options, &formatter,
    );
    assert_eq!(layer_texts(&scene, Layer::Tooltip), expected_lines);
    assert_eq!(count, baseline_count - 7 + 3, "3 text lines replace 7");
    assert_eq!(
        layer_texts(&scene, Layer::Crosshair),
        baseline_bubbles,
        "axis bubbles are independent of tooltip content"
    );
    let tooltip_prims = layer_prims(&scene, Layer::Tooltip);
    assert_eq!(tooltip_prims.len(), 4, "one quad and three text lines");
    let tooltip_rect = match &tooltip_prims[0].prim {
        Prim::Quad { rect, .. } => *rect,
        other => panic!("tooltip background must be the first Tooltip prim: {other:?}"),
    };
    let max_chars = expected_lines
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let expected_width =
        max_chars as f64 * TOOLTIP_FONT_SIZE * CROSSHAIR_TEXT_WIDTH_FACTOR + 2.0 * TOOLTIP_PAD_X;
    let expected_height = 2.0 * TOOLTIP_PAD_Y + 3.0 * TOOLTIP_LINE_HEIGHT;
    close(tooltip_rect.width, expected_width, "dynamic tooltip width");
    close(
        tooltip_rect.height,
        expected_height,
        "dynamic tooltip height",
    );
    assert!(tooltip_rect.left() >= layout.plot.left() + 6.0 - 1e-9);
    assert!(tooltip_rect.right() <= layout.plot.right() - 6.0 + 1e-9);
    assert!(tooltip_rect.top() >= layout.plot.top() + 6.0 - 1e-9);
    assert!(tooltip_rect.bottom() <= layout.plot.bottom() - 6.0 + 1e-9);
    for (line_index, prim) in tooltip_prims[1..].iter().enumerate() {
        match &prim.prim {
            Prim::Text { pos, text, .. } => {
                assert_eq!(text.as_str(), expected_lines[line_index]);
                close(pos.x, tooltip_rect.left() + TOOLTIP_PAD_X, "line x");
                close(
                    pos.y,
                    tooltip_rect.top() + TOOLTIP_PAD_Y + line_index as f64 * TOOLTIP_LINE_HEIGHT,
                    "line y",
                );
            }
            other => panic!("expected tooltip text, got {other:?}"),
        }
    }

    // 空 Vec 隐藏 tooltip，但十字线与两个轴气泡仍在。
    let hidden = TooltipFormatter::new().with_lines(|_, _| Vec::new());
    let (hidden_count, hidden_scene) = single_scene(
        &series, &viewport, &scale, &layout, state, &options, &hidden,
    );
    assert!(layer_prims(&hidden_scene, Layer::Tooltip).is_empty());
    assert_eq!(hidden_count, baseline_count - 8);
    assert_eq!(
        layer_texts(&hidden_scene, Layer::Crosshair),
        baseline_bubbles
    );

    // 任一非法行整体回退内置七行，场景与旧输出一致。
    let invalid =
        TooltipFormatter::new().with_lines(|_, _| vec!["valid".to_owned(), "bad\nline".to_owned()]);
    let (invalid_count, invalid_scene) = single_scene(
        &series, &viewport, &scale, &layout, state, &options, &invalid,
    );
    assert_eq!(invalid_count, baseline_count);
    assert_eq!(invalid_scene, baseline);

    // 过宽的自定义行因放不进内缩矩形而跳过 tooltip，其余图元保留。
    let too_wide = TooltipFormatter::new().with_lines(|_, _| vec!["x".repeat(220)]);
    let (wide_count, wide_scene) = single_scene(
        &series, &viewport, &scale, &layout, state, &options, &too_wide,
    );
    assert!(layer_prims(&wide_scene, Layer::Tooltip).is_empty());
    assert_eq!(wide_count, baseline_count - 8);
    assert_eq!(layer_texts(&wide_scene, Layer::Crosshair), baseline_bubbles);
}

#[test]
fn pane_formatter_receives_hit_pane_and_uses_dynamic_tooltip_height() {
    let series = series(20);
    let viewport = viewport();
    let solved = solve_layout(
        &ChartLayout::analysis_default(),
        Rect::new(0.0, 0.0, 1000.0, 700.0),
    );
    let scales = vec![
        linear(90.0, 130.0),
        linear(0.0, 2000.0),
        linear(-5.0, 5.0),
        linear(0.0, 100.0),
    ];
    let options = DisplayOptions::default();
    let hit_pane = solved.panes[1];
    let state = Some(CrosshairState {
        index: 3,
        y: hit_pane.plot.top() + hit_pane.plot.height / 2.0,
    });
    let seen = Arc::new(Mutex::new(Vec::<TooltipContext>::new()));
    let capture = Arc::clone(&seen);
    let formatter = TooltipFormatter::new().with_lines(move |ctx, builtin| {
        assert_eq!(builtin.len(), 7);
        capture.lock().expect("capture lock").push(ctx);
        vec![format!("PANE {}", ctx.pane.0), format!("IDX {}", ctx.index)]
    });
    let mut builder = SceneBuilder::new();
    let count = build_pane_crosshair_with_options_and_tooltip_formatter(
        &mut builder,
        &series,
        &viewport,
        &solved,
        &scales,
        &Theme::dark(),
        state,
        &options,
        &formatter,
    );
    assert_eq!(count, builder.len());
    let scene = builder.finish();
    assert_eq!(
        layer_texts(&scene, Layer::Tooltip),
        vec!["PANE 1".to_owned(), "IDX 3".to_owned()]
    );
    let seen = seen.lock().expect("capture lock");
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].pane, hit_pane.pane_id);
    assert_eq!(seen[0].index, 3);
    assert_eq!(seen[0].bar, series.get(3).expect("bar 3"));
    assert_eq!(seen[0].period, Period::Min1);
    let tooltip = layer_prims(&scene, Layer::Tooltip);
    assert_eq!(tooltip.len(), 3, "one quad and two text lines");
    let rect = match &tooltip[0].prim {
        Prim::Quad { rect, .. } => *rect,
        other => panic!("expected tooltip quad, got {other:?}"),
    };
    close(
        rect.height,
        2.0 * TOOLTIP_PAD_Y + 2.0 * TOOLTIP_LINE_HEIGHT,
        "two-line tooltip height",
    );
    assert!(
        rect.left() >= hit_pane.plot.left() + 6.0 - 1e-9
            && rect.right() <= hit_pane.plot.right() - 6.0 + 1e-9
            && rect.top() >= hit_pane.plot.top() + 6.0 - 1e-9
            && rect.bottom() <= hit_pane.plot.bottom() - 6.0 + 1e-9,
        "custom tooltip must stay inside the hit pane inset rect: {rect:?}"
    );

    // 原 builder 与未设置格式化器的新 builder 输出逐图元一致。
    let mut old_builder = SceneBuilder::new();
    let old_count = build_pane_crosshair_with_options(
        &mut old_builder,
        &series,
        &viewport,
        &solved,
        &scales,
        &Theme::dark(),
        state,
        &options,
    );
    let old_scene = old_builder.finish();
    let mut default_builder = SceneBuilder::new();
    let default_count = build_pane_crosshair_with_options_and_tooltip_formatter(
        &mut default_builder,
        &series,
        &viewport,
        &solved,
        &scales,
        &Theme::dark(),
        state,
        &options,
        &TooltipFormatter::default(),
    );
    assert_eq!(default_count, old_count);
    assert_eq!(default_builder.finish(), old_scene);
    assert!(
        layer_texts(&old_scene, Layer::Tooltip).is_empty(),
        "short secondary pane cannot fit the default seven-line tooltip"
    );
    assert!(
        count > old_count,
        "two custom lines fit where the default seven-line tooltip is skipped"
    );
}
