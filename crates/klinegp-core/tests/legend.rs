//! P4 图例场景：默认命中数量、颜色、换行/溢出、边界命中与纵向停止。

use std::collections::BTreeSet;

use klinegp_core::geometry::{Point, Rect};
use klinegp_core::indicator::{
    IndicatorId, IndicatorSet, OutputColor, default_analysis_indicators,
};
use klinegp_core::layout::{ChartLayout, SolvedLayout};
use klinegp_core::scene::legend::{
    LEGEND_FONT_SIZE, LEGEND_HIT_HEIGHT, LEGEND_ITEM_GAP, LEGEND_LINE_HEIGHT, LegendAction,
    LegendHit, build_legends, build_legends_with_locale_and_crosshair, legend_hit,
};
use klinegp_core::scene::{Layer, Prim, Scene, SceneBuilder, TextAlign, TextBaseline};
use klinegp_core::theme::{Color, Theme};
use klinegp_core::{
    Bar, DisplayOptions, Locale, Period, Series, format_price_with_options,
    format_volume_with_options,
};

fn default_setup() -> (ChartLayout, SolvedLayout, IndicatorSet, Theme) {
    let chart = ChartLayout::analysis_default();
    let solved = chart.solve(Rect::new(0.0, 0.0, 1000.0, 600.0));
    let set = IndicatorSet::from_bindings(&default_analysis_indicators());
    (chart, solved, set, Theme::dark())
}

fn build_with_layout(
    chart: &ChartLayout,
    solved: &SolvedLayout,
    set: &IndicatorSet,
) -> (Scene, Vec<LegendHit>) {
    let theme = Theme::dark();
    let mut builder = SceneBuilder::new();
    let hits = build_legends(&mut builder, solved, chart, set, &theme);
    (builder.finish(), hits)
}

fn legend_texts(scene: &Scene) -> Vec<(&str, Point, f64, Color, TextAlign, TextBaseline)> {
    scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Text {
                pos,
                text,
                size,
                color,
                align,
                baseline,
            } => Some((text.as_str(), *pos, *size, *color, *align, *baseline)),
            _ => None,
        })
        .collect()
}

fn color_of_text(scene: &Scene, label: &str) -> Color {
    legend_texts(scene)
        .into_iter()
        .find(|(text, ..)| *text == label)
        .unwrap_or_else(|| panic!("legend text {label:?} not found"))
        .3
}

fn pane_index_for(chart: &ChartLayout, action: LegendAction) -> usize {
    let indicator = match action {
        LegendAction::ToggleOutput { indicator, .. } | LegendAction::EditParams { indicator } => {
            indicator
        }
    };
    chart
        .panes
        .iter()
        .position(|pane| pane.indicators.contains(&indicator))
        .unwrap_or_else(|| panic!("indicator {indicator:?} not in chart"))
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "{what}: actual {actual} expected {expected}"
    );
}

#[test]
fn default_legends_have_expected_hits_texts_colors_and_actions() {
    let (chart, solved, set, theme) = default_setup();
    assert!(Layer::Tooltip < Layer::Legend);
    let (scene, hits) = build_with_layout(&chart, &solved, &set);
    assert_eq!(hits.len(), 13);

    let toggles: Vec<LegendAction> = hits
        .iter()
        .map(|hit| hit.action)
        .filter(|action| matches!(action, LegendAction::ToggleOutput { .. }))
        .collect();
    assert_eq!(toggles.len(), 9);
    let edits: Vec<LegendAction> = hits
        .iter()
        .map(|hit| hit.action)
        .filter(|action| matches!(action, LegendAction::EditParams { .. }))
        .collect();
    assert_eq!(edits.len(), 4);

    use LegendAction::{EditParams, ToggleOutput};
    let expected_actions = vec![
        ToggleOutput {
            indicator: IndicatorId(0),
            output: 0,
        },
        EditParams {
            indicator: IndicatorId(0),
        },
        ToggleOutput {
            indicator: IndicatorId(1),
            output: 0,
        },
        EditParams {
            indicator: IndicatorId(1),
        },
        ToggleOutput {
            indicator: IndicatorId(2),
            output: 0,
        },
        ToggleOutput {
            indicator: IndicatorId(3),
            output: 0,
        },
        ToggleOutput {
            indicator: IndicatorId(3),
            output: 1,
        },
        ToggleOutput {
            indicator: IndicatorId(3),
            output: 2,
        },
        EditParams {
            indicator: IndicatorId(3),
        },
        ToggleOutput {
            indicator: IndicatorId(4),
            output: 0,
        },
        ToggleOutput {
            indicator: IndicatorId(4),
            output: 1,
        },
        ToggleOutput {
            indicator: IndicatorId(4),
            output: 2,
        },
        EditParams {
            indicator: IndicatorId(4),
        },
    ];
    assert_eq!(
        hits.iter().map(|hit| hit.action).collect::<Vec<_>>(),
        expected_actions
    );

    // 15 个文本：2 个多输出标题不可点击 + 9 个 output chip + 4 个参数入口。
    let texts = legend_texts(&scene);
    assert_eq!(texts.len(), 15);
    assert_eq!(
        texts.iter().map(|(text, ..)| *text).collect::<Vec<_>>(),
        vec![
            "MA(20)",
            "参数",
            "MA(60)",
            "参数",
            "VOL",
            "MACD(12,26,9)",
            "DIF",
            "DEA",
            "MACD",
            "参数",
            "RSI(6,12,24)",
            "RSI6",
            "RSI12",
            "RSI24",
            "参数",
        ]
    );
    for sp in &scene.prims {
        assert_eq!(sp.layer, Layer::Legend);
        assert_eq!(sp.clip, None);
    }
    for (_, _, size, _, align, baseline) in &texts {
        assert_eq!(*size, LEGEND_FONT_SIZE);
        assert_eq!(*align, TextAlign::Left);
        assert_eq!(*baseline, TextBaseline::Top);
    }
    let expected_colors = vec![
        theme.series_palette[0],
        theme.axis_text,
        theme.series_palette[0],
        theme.axis_text,
        theme.volume_up,
        theme.axis_text,
        theme.series_palette[0],
        theme.series_palette[1],
        theme.up,
        theme.axis_text,
        theme.axis_text,
        theme.series_palette[0],
        theme.series_palette[1],
        theme.series_palette[2],
        theme.axis_text,
    ];
    assert_eq!(
        texts
            .iter()
            .map(|(_, _, _, color, ..)| *color)
            .collect::<Vec<_>>(),
        expected_colors
    );

    // 命中区全部落在对应 pane.plot 内，且高度/宽度符合约定。
    for hit in &hits {
        let pane_index = pane_index_for(&chart, hit.action);
        let plot = solved.panes[pane_index].plot;
        assert!(hit.rect.left() >= plot.left() - 1e-9);
        assert!(hit.rect.top() >= plot.top() - 1e-9);
        assert!(hit.rect.right() <= plot.right() + 1e-9);
        assert!(hit.rect.bottom() <= plot.bottom() + 1e-9);
        assert_eq!(hit.rect.height, LEGEND_HIT_HEIGHT);
    }
    // 第一个 chip：文字 x=plot.left+8，命中矩形左右各扩 4、顶对齐文字 Top。
    let plot0 = solved.panes[0].plot;
    let expected_width = "MA(20)".chars().count() as f64 * LEGEND_FONT_SIZE * 0.62;
    assert_close(hits[0].rect.x, plot0.left() + 4.0, "first hit x");
    assert_close(hits[0].rect.y, plot0.top() + 6.0, "first hit y");
    assert_close(hits[0].rect.width, expected_width + 8.0, "first hit width");
    // 文本位置与第一个命中矩形一致（x = hit.x + 4）。
    let first_text = texts[0].1;
    assert_close(first_text.x, hits[0].rect.x + 4.0, "first text x");
    assert_close(first_text.y, hits[0].rect.y, "first text y");
    // 下一个元素（参数）的文本左缘 = 上一个文本左缘 + 文本宽 + 10px。
    let second_item_x = texts[1].1.x;
    assert_close(
        second_item_x,
        first_text.x + expected_width + LEGEND_ITEM_GAP,
        "item gap",
    );
    // 行高与字号常量符合计划。
    assert_eq!(LEGEND_LINE_HEIGHT, 18.0);
    assert_eq!(LEGEND_FONT_SIZE, 12.0);
}

#[test]
fn hidden_outputs_switch_to_axis_text_and_toggle_actions_remain() {
    let (chart, solved, _set, theme) = default_setup();
    let mut set = IndicatorSet::from_bindings(&default_analysis_indicators());
    assert!(set.set_visible(IndicatorId(0), 0, false)); // MA20
    assert!(set.set_visible(IndicatorId(2), 0, false)); // VOL
    assert!(set.set_visible(IndicatorId(3), 1, false)); // DEA
    assert!(set.set_visible(IndicatorId(3), 2, false)); // MACD histogram
    assert!(set.set_visible(IndicatorId(4), 0, false)); // RSI6

    let (scene, hits) = build_with_layout(&chart, &solved, &set);
    assert_eq!(hits.len(), 13);
    assert_eq!(color_of_text(&scene, "MA(20)"), theme.axis_text);
    assert_eq!(color_of_text(&scene, "MA(60)"), theme.series_palette[0]);
    assert_eq!(color_of_text(&scene, "VOL"), theme.axis_text);
    assert_eq!(color_of_text(&scene, "DIF"), theme.series_palette[0]);
    assert_eq!(color_of_text(&scene, "DEA"), theme.axis_text);
    assert_eq!(color_of_text(&scene, "MACD"), theme.axis_text);
    assert_eq!(color_of_text(&scene, "RSI6"), theme.axis_text);
    assert_eq!(color_of_text(&scene, "RSI12"), theme.series_palette[1]);
    assert_eq!(color_of_text(&scene, "RSI24"), theme.series_palette[2]);
    assert_eq!(color_of_text(&scene, "参数"), theme.axis_text);

    // 隐藏后对应 action 仍然存在，只是颜色变化；再次显示恢复原色。
    assert!(hits.iter().any(|hit| hit.action
        == LegendAction::ToggleOutput {
            indicator: IndicatorId(0),
            output: 0
        }));
    assert!(hits.iter().any(|hit| hit.action
        == LegendAction::ToggleOutput {
            indicator: IndicatorId(3),
            output: 1
        }));
    assert!(set.set_visible(IndicatorId(2), 0, true));
    let (scene, _) = build_with_layout(&chart, &solved, &set);
    assert_eq!(color_of_text(&scene, "VOL"), theme.volume_up);
    assert_eq!(color_of_text(&scene, "MA(20)"), theme.axis_text);
}

#[test]
fn legend_hit_checks_inclusive_boundaries_and_returns_none_when_missed() {
    let action = LegendAction::EditParams {
        indicator: IndicatorId(7),
    };
    let hit = LegendHit {
        rect: Rect::new(10.0, 20.0, 30.0, 16.0),
        action,
    };
    let hits = vec![hit];
    for point in [
        Point { x: 10.0, y: 20.0 },
        Point { x: 40.0, y: 20.0 },
        Point { x: 10.0, y: 36.0 },
        Point { x: 40.0, y: 36.0 },
        Point { x: 25.0, y: 28.0 },
    ] {
        assert_eq!(legend_hit(&hits, point), Some(action));
    }
    for point in [
        Point { x: 9.999, y: 28.0 },
        Point { x: 40.001, y: 28.0 },
        Point { x: 25.0, y: 19.999 },
        Point { x: 25.0, y: 36.001 },
    ] {
        assert_eq!(legend_hit(&hits, point), None);
    }
    assert_eq!(legend_hit(&[], Point { x: 25.0, y: 28.0 }), None);

    let (chart, solved, set, _theme) = default_setup();
    let (_, default_hits) = build_with_layout(&chart, &solved, &set);
    for hit in &default_hits {
        assert_eq!(
            legend_hit(
                &default_hits,
                Point {
                    x: hit.rect.left(),
                    y: hit.rect.top()
                }
            ),
            Some(hit.action)
        );
        assert_eq!(
            legend_hit(
                &default_hits,
                Point {
                    x: hit.rect.right(),
                    y: hit.rect.bottom()
                }
            ),
            Some(hit.action)
        );
    }
}

#[test]
fn narrow_pane_wraps_without_horizontal_or_vertical_overflow() {
    let chart = ChartLayout::analysis_default();
    let available = Rect::new(0.0, 0.0, 150.0, 600.0);
    let solved = chart.solve(available);
    let set = IndicatorSet::from_bindings(&default_analysis_indicators());
    let (scene, hits) = build_with_layout(&chart, &solved, &set);
    assert_eq!(
        hits.len(),
        13,
        "all chips still fit individually at this width"
    );
    let texts = legend_texts(&scene);
    assert!(!texts.is_empty());

    let mut pane0_rows = BTreeSet::new();
    for (text, pos, ..) in &texts {
        let (pane_index, plot) = solved
            .panes
            .iter()
            .enumerate()
            .find(|(_, pane)| pos.y >= pane.plot.top() && pos.y <= pane.plot.bottom())
            .map(|(index, pane)| (index, pane.plot))
            .expect("every text row is inside some pane plot");
        let width = text.chars().count() as f64 * LEGEND_FONT_SIZE * 0.62;
        assert!(
            pos.x >= plot.left() + 8.0 - 1e-9,
            "text left overflow: {text:?}"
        );
        assert!(
            pos.x + width <= plot.right() - 8.0 + 1e-9,
            "text right overflow: {text:?} at {pos:?} width {width}"
        );
        assert!(pos.y + LEGEND_FONT_SIZE <= plot.bottom() + 1e-9);
        if pane_index == 0 {
            pane0_rows.insert(pos.y.to_bits());
        }
    }
    assert!(
        pane0_rows.len() > 1,
        "narrow main pane should wrap legend into multiple rows: {pane0_rows:?}"
    );
    for hit in &hits {
        let pane_index = pane_index_for(&chart, hit.action);
        let plot = solved.panes[pane_index].plot;
        assert!(hit.rect.left() >= plot.left() - 1e-9);
        assert!(hit.rect.right() <= plot.right() + 1e-9);
        assert!(hit.rect.top() >= plot.top() - 1e-9);
        assert!(hit.rect.bottom() <= plot.bottom() + 1e-9);
    }
}

#[test]
fn short_pane_stops_at_bottom_and_tiny_pane_draws_nothing() {
    let mut chart = ChartLayout::single_main();
    chart.x_axis_height = 0.0;
    chart.panes[0].indicators = default_analysis_indicators()
        .into_iter()
        .map(|binding| binding.id)
        .collect();
    let set = IndicatorSet::from_bindings(&default_analysis_indicators());

    let solved = chart.solve(Rect::new(0.0, 0.0, 300.0, 48.0));
    let plot = solved.panes[0].plot;
    let (scene, hits) = build_with_layout(&chart, &solved, &set);
    assert!(!hits.is_empty());
    assert!(
        hits.len() < 13,
        "height 48 must stop before all actions are drawn"
    );
    let rows: BTreeSet<u64> = legend_texts(&scene)
        .iter()
        .map(|(_, pos, ..)| pos.y.to_bits())
        .collect();
    assert!(
        rows.len() <= 2,
        "only two 18px rows fit above bottom in height 48"
    );
    for sp in &scene.prims {
        if let Prim::Text { pos, .. } = &sp.prim {
            assert!(pos.y >= plot.top());
            assert!(
                pos.y + 16.0 <= plot.bottom() + 1e-9,
                "text overflow y={}",
                pos.y
            );
        }
    }
    for hit in &hits {
        assert!(hit.rect.top() >= plot.top() - 1e-9);
        assert!(hit.rect.bottom() <= plot.bottom() + 1e-9);
        assert!(hit.rect.left() >= plot.left() - 1e-9);
        assert!(hit.rect.right() <= plot.right() + 1e-9);
    }

    // 连一行（顶部 6 + 命中高 16）都放不下：0 图元、0 命中。
    let tiny = chart.solve(Rect::new(0.0, 0.0, 300.0, 10.0));
    let (scene, hits) = build_with_layout(&chart, &tiny, &set);
    assert!(hits.is_empty());
    assert!(scene.prims.is_empty());

    // 无效 plot（零高）同样安全。
    let zero = chart.solve(Rect::new(0.0, 0.0, 300.0, 0.0));
    let (scene, hits) = build_with_layout(&chart, &zero, &set);
    assert!(hits.is_empty());
    assert!(scene.prims.is_empty());
}

#[test]
fn empty_or_mismatched_chart_and_solved_are_safe() {
    let (chart, _solved, set, theme) = default_setup();
    let empty = SolvedLayout {
        panes: Vec::new(),
        x_axis: Rect::new(0.0, 0.0, 0.0, 0.0),
        available: Rect::new(0.0, 0.0, 1000.0, 600.0),
    };
    let mut builder = SceneBuilder::new();
    let hits = build_legends(&mut builder, &empty, &chart, &set, &theme);
    assert!(hits.is_empty());
    assert!(builder.finish().prims.is_empty());
}

fn make_series(count: usize) -> Series {
    let start = 1_704_067_200_000_i64;
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let base = 100.0 + (i % 29) as f64 * 0.5;
            let wave = ((i as f64) * 0.11).sin() * 3.0;
            let open = base;
            let close = base + wave + if i % 2 == 0 { 0.4 } else { -0.2 };
            Bar {
                ts: start + i as i64 * 60_000,
                open,
                high: open.max(close) + 0.4,
                low: open.min(close) - 0.3,
                close,
                volume: 800.0 + (i % 13) as f64 * 90.0,
            }
        })
        .collect();
    Series::from_closed("LEGEND-VALUES", Period::Min1, bars).expect("valid deterministic series")
}

fn synced_default_set(series: &Series) -> IndicatorSet {
    let mut set = IndicatorSet::from_bindings(&default_analysis_indicators());
    let _ = set.sync_all(series);
    set
}

fn format_legend_value(color: OutputColor, value: f64, options: &DisplayOptions) -> String {
    if matches!(color, OutputColor::Volume) {
        format_volume_with_options(value, options)
    } else {
        format_price_with_options(value, options)
    }
}

fn build_crosshair_legends(
    chart: &ChartLayout,
    solved: &SolvedLayout,
    set: &IndicatorSet,
    index: Option<usize>,
    options: &DisplayOptions,
) -> (Scene, Vec<LegendHit>) {
    let theme = Theme::dark();
    let mut builder = SceneBuilder::new();
    let hits = build_legends_with_locale_and_crosshair(
        &mut builder,
        solved,
        chart,
        set,
        &theme,
        Locale::ZhCn,
        index,
        options,
    );
    (builder.finish(), hits)
}

fn scene_texts(scene: &Scene) -> Vec<String> {
    legend_texts(scene)
        .into_iter()
        .map(|(text, ..)| text.to_owned())
        .collect()
}

/// 按当前 bar 与展示选项计算所有可见输出的期望图例标签。
fn expected_crosshair_labels(
    chart: &ChartLayout,
    set: &IndicatorSet,
    index: usize,
    options: &DisplayOptions,
) -> Vec<String> {
    let mut labels = Vec::new();
    for pane in &chart.panes {
        for id in &pane.indicators {
            let Some(entry) = set.entry(*id) else {
                continue;
            };
            let outputs = entry.outputs();
            if outputs.len() == 1 {
                if let Some(value) = entry.runtime().value(0, index) {
                    labels.push(format!(
                        "{}: {}",
                        entry.display_name(),
                        format_legend_value(outputs[0].color, value, options)
                    ));
                }
            } else {
                for (output, spec) in outputs.iter().enumerate() {
                    if let Some(value) = entry.runtime().value(output, index) {
                        labels.push(format!(
                            "{}: {}",
                            spec.name,
                            format_legend_value(spec.color, value, options)
                        ));
                    }
                }
            }
        }
    }
    labels
}

#[test]
fn crosshair_values_append_formatted_outputs_for_default_indicators() {
    let series = make_series(120);
    let set = synced_default_set(&series);
    let (chart, solved, _, _) = default_setup();
    let options = DisplayOptions::default();
    let index = 110;
    let (scene, hits) = build_crosshair_legends(&chart, &solved, &set, Some(index), &options);
    let texts = scene_texts(&scene);
    let expected = expected_crosshair_labels(&chart, &set, index, &options);
    assert_eq!(expected.len(), 9, "default set has 9 outputs: {expected:?}");
    for label in &expected {
        assert!(
            texts.contains(label),
            "legend value {label:?} missing: {texts:?}"
        );
    }
    for bare in [
        "MA(20)", "MA(60)", "VOL", "DIF", "DEA", "RSI6", "RSI12", "RSI24",
    ] {
        assert!(
            texts.iter().all(|text| text != bare),
            "visible output {bare:?} must not keep a bare label: {texts:?}"
        );
    }
    assert!(texts.iter().any(|text| text == "MACD(12,26,9)"));
    assert!(texts.iter().any(|text| text == "RSI(6,12,24)"));
    // 追加数值不改变命中动作集合。
    let (_, without_crosshair) = build_crosshair_legends(&chart, &solved, &set, None, &options);
    let actions: Vec<LegendAction> = hits.iter().map(|hit| hit.action).collect();
    let expected_actions: Vec<LegendAction> =
        without_crosshair.iter().map(|hit| hit.action).collect();
    assert_eq!(actions, expected_actions);
}

#[test]
fn crosshair_values_track_bar_index_and_none_matches_legacy() {
    let series = make_series(120);
    let set = synced_default_set(&series);
    let (chart, solved, _, _) = default_setup();
    let options = DisplayOptions::default();
    let (legacy_scene, legacy_hits) = build_with_layout(&chart, &solved, &set);
    let (none_scene, none_hits) = build_crosshair_legends(&chart, &solved, &set, None, &options);
    assert_eq!(scene_texts(&none_scene), scene_texts(&legacy_scene));
    assert_eq!(none_hits, legacy_hits);

    let first = 110;
    let second = 105;
    let (first_scene, _) = build_crosshair_legends(&chart, &solved, &set, Some(first), &options);
    let (second_scene, _) = build_crosshair_legends(&chart, &solved, &set, Some(second), &options);
    let first_texts = scene_texts(&first_scene);
    let second_texts = scene_texts(&second_scene);
    for label in expected_crosshair_labels(&chart, &set, first, &options) {
        assert!(
            first_texts.contains(&label),
            "bar {first} label {label:?} missing: {first_texts:?}"
        );
    }
    for label in expected_crosshair_labels(&chart, &set, second, &options) {
        assert!(
            second_texts.contains(&label),
            "bar {second} label {label:?} missing: {second_texts:?}"
        );
    }
    assert_ne!(
        first_texts, second_texts,
        "legend values must follow the crosshair bar"
    );
}

#[test]
fn crosshair_values_skip_warmup_missing_and_out_of_range_bars() {
    let series = make_series(120);
    let set = synced_default_set(&series);
    let (chart, solved, _, _) = default_setup();
    let options = DisplayOptions::default();

    // 第 10 根 bar：MA(20)/MA(60) 仍处暖机期，仅显示标签；MACD 与 RSI6 已定义，显示数值。
    let (warmup_scene, _) = build_crosshair_legends(&chart, &solved, &set, Some(10), &options);
    let warmup_texts = scene_texts(&warmup_scene);
    for bare in ["MA(20)", "MA(60)"] {
        assert!(
            warmup_texts.iter().any(|text| text == bare),
            "warmup output {bare:?} must keep bare label: {warmup_texts:?}"
        );
        assert!(
            warmup_texts
                .iter()
                .all(|text| !text.starts_with(&format!("{bare}: "))),
            "warmup output {bare:?} must not show a value: {warmup_texts:?}"
        );
    }
    assert!(warmup_texts.iter().any(|text| text.starts_with("DIF: ")));
    assert!(warmup_texts.iter().any(|text| text.starts_with("RSI6: ")));

    let (none_scene, none_hits) = build_crosshair_legends(&chart, &solved, &set, None, &options);
    let none_texts = scene_texts(&none_scene);
    for index in [series.len(), series.len() + 10, usize::MAX] {
        let (scene, hits) = build_crosshair_legends(&chart, &solved, &set, Some(index), &options);
        assert_eq!(
            scene_texts(&scene),
            none_texts,
            "index {index} must behave like no crosshair"
        );
        assert_eq!(hits, none_hits, "index {index} must not change legend hits");
    }
}

#[test]
fn crosshair_values_respect_output_visibility() {
    let series = make_series(120);
    let mut set = synced_default_set(&series);
    let (chart, solved, _, _) = default_setup();
    let options = DisplayOptions::default();
    let index = 110;
    assert!(set.set_visible(IndicatorId(0), 0, false)); // MA(20)
    assert!(set.set_visible(IndicatorId(3), 2, false)); // MACD 柱
    assert!(set.set_visible(IndicatorId(4), 1, false)); // RSI12

    let (scene, hits) = build_crosshair_legends(&chart, &solved, &set, Some(index), &options);
    let texts = scene_texts(&scene);
    for bare in ["MA(20)", "MACD", "RSI12"] {
        assert!(
            texts.iter().any(|text| text == bare),
            "hidden output {bare:?} must keep its bare label: {texts:?}"
        );
        assert!(
            texts
                .iter()
                .all(|text| !text.starts_with(&format!("{bare}: "))),
            "hidden output {bare:?} must not show a value: {texts:?}"
        );
    }
    for prefix in ["MA(60): ", "VOL: ", "DIF: ", "DEA: ", "RSI6: ", "RSI24: "] {
        assert!(
            texts.iter().any(|text| text.starts_with(prefix)),
            "visible output {prefix:?} should keep its value: {texts:?}"
        );
    }
    assert_eq!(hits.len(), 13);
}

#[test]
fn crosshair_values_use_display_options_precision_and_trim() {
    let series = make_series(120);
    let set = synced_default_set(&series);
    let (chart, solved, _, _) = default_setup();
    let index = 110;
    let options = DisplayOptions {
        price_precision: Some(4),
        volume_precision: Some(1),
        group_thousands: true,
        trim_trailing_zeros: false,
        ..DisplayOptions::default()
    };
    let (scene, _) = build_crosshair_legends(&chart, &solved, &set, Some(index), &options);
    let texts = scene_texts(&scene);
    for label in expected_crosshair_labels(&chart, &set, index, &options) {
        assert!(
            texts.contains(&label),
            "formatted label {label:?} missing: {texts:?}"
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
