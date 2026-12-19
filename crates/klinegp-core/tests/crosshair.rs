//! P3 十字光标 / 轴气泡 / tooltip 场景构建验收测试（规划 §3）。

use klinegp_core::{
    AXIS_BUBBLE_HEIGHT, Bar, CROSSHAIR_TEXT_WIDTH_FACTOR, Color, CrosshairState, Dash, Layer,
    MainChartLayout, Period, Point, PriceScale, PriceScaleMode, Prim, Rect, Scene, SceneBuilder,
    Series, TOOLTIP_EDGE_MARGIN, TOOLTIP_FONT_SIZE, TOOLTIP_GAP, TOOLTIP_LINE_HEIGHT,
    TOOLTIP_PAD_X, TOOLTIP_PAD_Y, TextAlign, TextBaseline, Theme, Viewport, build_crosshair,
    format_time_label, format_tooltip_time, index_to_x, price_to_y, y_to_price,
};

const BASE_TS: i64 = 1_700_000_000_000;
const EPS: f64 = 1e-9;
const FONT: f64 = TOOLTIP_FONT_SIZE;

fn layout() -> MainChartLayout {
    MainChartLayout::from_available(Rect::new(0.0, 0.0, 1000.0, 700.0))
}

fn viewport() -> Viewport {
    Viewport {
        right: 200.0,
        bar_width: 5.0,
        right_padding_ratio: 0.08,
    }
}

fn price_scale() -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 95.0,
        max: 210.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

fn series() -> Series {
    let bars: Vec<Bar> = (0..200)
        .map(|i| {
            let base = 100.0 + i as f64 * 0.5;
            Bar {
                ts: BASE_TS + i as i64 * 60_000,
                open: base,
                high: base + 2.0,
                low: base - 1.0,
                close: base + 0.25,
                volume: 1000.0 + i as f64 * 10.5,
            }
        })
        .collect();
    Series::from_closed("TEST", Period::Min1, bars).expect("valid fixture series")
}

fn estimate_width(text: &str) -> f64 {
    text.chars().count() as f64 * FONT * CROSSHAIR_TEXT_WIDTH_FACTOR
}

fn tooltip_texts(scene: &Scene) -> Vec<&str> {
    scene
        .prims
        .iter()
        .filter(|sp| sp.layer == Layer::Tooltip)
        .filter_map(|sp| match &sp.prim {
            Prim::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn crosshair_texts(scene: &Scene) -> Vec<&Prim> {
    scene
        .prims
        .iter()
        .filter(|sp| sp.layer == Layer::Crosshair)
        .filter_map(|sp| match &sp.prim {
            Prim::Text { .. } => Some(&sp.prim),
            _ => None,
        })
        .collect()
}

fn tooltip_quad(scene: &Scene) -> Rect {
    scene
        .prims
        .iter()
        .find_map(|sp| {
            if sp.layer != Layer::Tooltip {
                return None;
            }
            match &sp.prim {
                Prim::Quad { rect, .. } => Some(*rect),
                _ => None,
            }
        })
        .expect("tooltip quad must exist")
}

fn color_of(prim: &Prim) -> Color {
    match prim {
        Prim::Quad { color, .. }
        | Prim::Line { color, .. }
        | Prim::Polyline { color, .. }
        | Prim::Text { color, .. } => *color,
    }
}

fn scene_for(
    s: &Series,
    vp: &Viewport,
    scale: &PriceScale,
    layout: &MainChartLayout,
    theme: &Theme,
    crosshair: Option<CrosshairState>,
) -> (usize, Scene) {
    let mut builder = SceneBuilder::new();
    let count = build_crosshair(&mut builder, s, vp, scale, layout, theme, crosshair);
    let pushed = builder.len();
    assert_eq!(
        count, pushed,
        "return value must equal appended primitive count"
    );
    (count, builder.finish())
}

fn main_scene(crosshair: Option<CrosshairState>) -> (usize, Scene) {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let layout = layout();
    let theme = Theme::dark();
    scene_for(&s, &vp, &scale, &layout, &theme, crosshair)
}

#[test]
fn format_tooltip_time_uses_utc_with_negative_and_proleptic_years() {
    assert_eq!(format_tooltip_time(0), "1970-01-01 00:00");
    assert_eq!(format_tooltip_time(1_700_000_000_000), "2023-11-14 22:13");
    assert_eq!(format_tooltip_time(1_700_000_063_999), "2023-11-14 22:14");
    assert_eq!(format_tooltip_time(-1), "1969-12-31 23:59");
    assert_eq!(format_tooltip_time(-86_400_000), "1969-12-31 00:00");
    assert_eq!(format_tooltip_time(-62_135_596_800_000), "0001-01-01 00:00");
    // Hinnant civil_from_days：day -719893 = year -1 的 1 月 1 日；负年份带 - 号。
    assert_eq!(
        format_tooltip_time(-62_198_755_200_000),
        "-0001-01-01 00:00"
    );
    assert_eq!(
        format_tooltip_time(-62_198_841_600_000),
        "-0002-12-31 00:00"
    );
    // 极端时间戳不 panics，格式仍是固定宽度日期 + 时间。
    let extreme = format_tooltip_time(i64::MIN);
    assert!(extreme.contains(' '));
    assert!(extreme.starts_with('-'));
    assert!(extreme.len() > 16);
}

#[test]
fn none_crosshair_or_out_of_range_index_or_nonfinite_y_emits_nothing() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let layout = layout();
    let theme = Theme::dark();
    let cases = [
        None,
        Some(CrosshairState {
            index: s.len(),
            y: 100.0,
        }),
        Some(CrosshairState {
            index: 0,
            y: f64::NAN,
        }),
        Some(CrosshairState {
            index: 0,
            y: f64::INFINITY,
        }),
    ];
    for crosshair in cases {
        let mut builder = SceneBuilder::new();
        let count = build_crosshair(&mut builder, &s, &vp, &scale, &layout, &theme, crosshair);
        assert_eq!(count, 0, "case {crosshair:?}");
        assert!(builder.is_empty());
        let scene = builder.finish();
        assert!(scene.prims.is_empty());
        assert!(scene.clips.is_empty());
    }
}

#[test]
fn invalid_layout_viewport_or_price_scale_emits_nothing() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let good_layout = layout();
    let theme = Theme::dark();
    let ch = Some(CrosshairState {
        index: 100,
        y: 300.0,
    });

    let bad_layout = MainChartLayout::from_available(Rect::new(0.0, 0.0, 30.0, 30.0));
    assert!(!bad_layout.is_usable());
    let bad_viewport = Viewport {
        right: f64::NAN,
        ..vp
    };
    let bad_width_viewport = Viewport {
        bar_width: 0.0,
        ..vp
    };
    let bad_scale = PriceScale {
        min: 210.0,
        max: 95.0,
        ..scale
    };
    assert!(bad_scale.validate().is_err());

    let cases: [(&Viewport, &PriceScale, &MainChartLayout); 4] = [
        (&vp, &scale, &bad_layout),
        (&bad_viewport, &scale, &good_layout),
        (&bad_width_viewport, &scale, &good_layout),
        (&vp, &bad_scale, &good_layout),
    ];
    for (vp, scale, layout) in cases {
        let mut builder = SceneBuilder::new();
        let count = build_crosshair(&mut builder, &s, vp, scale, layout, &theme, ch);
        assert_eq!(count, 0);
        assert!(builder.is_empty());
        assert!(builder.finish().clips.is_empty());
    }
}

#[test]
fn visible_crosshair_draws_two_dashed_clipped_lines() {
    let vp = viewport();
    let layout = layout();
    let theme = Theme::dark();
    let index = 100;
    let y = 336.0;
    let state = CrosshairState { index, y };
    let (count, scene) = main_scene(Some(state));
    assert_eq!(count, scene.prims.len());
    assert_eq!(scene.clips, vec![layout.plot]);

    let lines: Vec<_> = scene
        .prims
        .iter()
        .filter(|sp| sp.layer == Layer::Crosshair && matches!(sp.prim, Prim::Line { .. }))
        .collect();
    assert_eq!(lines.len(), 2);
    for sp in &lines {
        let clip = sp.clip.expect("crosshair line must be clipped");
        assert_eq!(scene.clip_rect(clip), Some(layout.plot));
        let Prim::Line {
            width, color, dash, ..
        } = &sp.prim
        else {
            unreachable!();
        };
        assert_eq!(*width, 1.0);
        assert_eq!(*color, theme.crosshair);
        assert_eq!(*dash, Some(Dash { on: 4.0, off: 4.0 }));
    }

    let x = index_to_x(&vp, index as f64, layout.plot);
    let mut saw_vertical = false;
    let mut saw_horizontal = false;
    for sp in &lines {
        let Prim::Line { from, to, .. } = &sp.prim else {
            unreachable!();
        };
        if (from.x - x).abs() < EPS
            && (to.x - x).abs() < EPS
            && from.y == layout.plot.top()
            && to.y == layout.plot.bottom()
        {
            saw_vertical = true;
        }
        if (from.y - y).abs() < EPS
            && (to.y - y).abs() < EPS
            && from.x == layout.plot.left()
            && to.x == layout.plot.right()
        {
            saw_horizontal = true;
        }
    }
    assert!(saw_vertical && saw_horizontal);
}

#[test]
fn crosshair_y_is_clamped_and_price_bubble_uses_the_clamped_y() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let layout = layout();
    let theme = Theme::dark();
    let plot = layout.plot;
    let y = plot.bottom() + 100.0;
    let index = 100;
    let (_, scene) = scene_for(
        &s,
        &vp,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState { index, y }),
    );

    let horizontal_y = scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Line { from, to, .. } if sp.layer == Layer::Crosshair => {
                if from.x == plot.left() && to.x == plot.right() {
                    Some(from.y)
                } else {
                    None
                }
            }
            _ => None,
        })
        .next()
        .expect("horizontal crosshair line");
    assert_eq!(horizontal_y, plot.bottom());

    let expected_price = y_to_price(&scale, plot.bottom(), plot);
    let label = crosshair_texts(&scene)
        .into_iter()
        .find_map(|prim| match prim {
            Prim::Text { text, align, .. } if *align == TextAlign::Center => {
                text.parse::<f64>().ok().map(|_| text.to_string())
            }
            _ => None,
        })
        .expect("price bubble label must parse as number");
    let shown: f64 = label.parse().expect("numeric price label");
    assert!(
        (shown - expected_price).abs() < 0.006,
        "bubble price {shown} must match y_to_price {expected_price}"
    );

    // y 在 plot 上方同样夹到 plot.top。
    let (_, upper) = scene_for(
        &s,
        &vp,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState { index, y: -100.0 }),
    );
    let horizontal_y = upper
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Line { from, to, .. } if sp.layer == Layer::Crosshair => {
                if from.x == plot.left() && to.x == plot.right() {
                    Some(from.y)
                } else {
                    None
                }
            }
            _ => None,
        })
        .next()
        .expect("horizontal crosshair line");
    assert_eq!(horizontal_y, plot.top());
}

#[test]
fn price_bubble_spans_axis_fits_axis_rectangle_and_centers_its_text() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let layout = layout();
    let theme = Theme::dark();
    let plot = layout.plot;
    let axis = layout.price_axis;
    let index = 100;
    let y = price_to_y(&scale, 150.0, plot);
    let (_, scene) = scene_for(
        &s,
        &vp,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState { index, y }),
    );

    let price_quads: Vec<_> = scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Quad {
                rect,
                color,
                corner_radius,
            } if sp.layer == Layer::Crosshair && (rect.x - axis.x).abs() < EPS => {
                Some((*rect, *color, *corner_radius))
            }
            _ => None,
        })
        .collect();
    assert_eq!(price_quads.len(), 1);
    let (quad_rect, quad_color, corner) = price_quads[0];
    assert_eq!(quad_rect.x, axis.x);
    assert_eq!(quad_rect.width, axis.width);
    assert_eq!(quad_rect.height, AXIS_BUBBLE_HEIGHT);
    assert_eq!(corner, 3.0);
    assert_eq!(quad_color, theme.tooltip_bg);
    assert!(quad_rect.y >= axis.top() - EPS);
    assert!(quad_rect.bottom() <= axis.bottom() + EPS);

    let price_texts: Vec<_> = scene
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
            } if sp.layer == Layer::Crosshair
                && (pos.x - (axis.x + axis.width / 2.0)).abs() < EPS =>
            {
                Some((*pos, text.to_string(), *size, *color, *align, *baseline))
            }
            _ => None,
        })
        .collect();
    assert_eq!(price_texts.len(), 1);
    let (text_pos, label, size, color, align, baseline) = &price_texts[0];
    assert_eq!(label, "150.00");
    assert_eq!(*size, 12.0);
    assert_eq!(*color, theme.tooltip_text);
    assert_eq!(*align, TextAlign::Center);
    assert_eq!(*baseline, TextBaseline::Middle);
    assert_eq!(text_pos.y, quad_rect.y + AXIS_BUBBLE_HEIGHT / 2.0);
    let estimated_left = text_pos.x - estimate_width(label) / 2.0;
    let estimated_right = text_pos.x + estimate_width(label) / 2.0;
    assert!(estimated_left >= axis.left() - EPS);
    assert!(estimated_right <= axis.right() + EPS);
}

#[test]
fn price_bubble_is_skipped_when_price_axis_is_too_narrow() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let base = layout();
    let theme = Theme::dark();
    let axis_width = 10.0;
    let narrow = MainChartLayout {
        price_axis: Rect::new(
            base.price_axis.x,
            base.price_axis.y,
            axis_width,
            base.price_axis.height,
        ),
        ..base
    };
    assert!(narrow.is_usable());
    let state = Some(CrosshairState {
        index: 100,
        y: 336.0,
    });
    let (narrow_count, narrow_scene) = scene_for(&s, &vp, &scale, &narrow, &theme, state);
    let (full_count, full_scene) = scene_for(&s, &vp, &scale, &base, &theme, state);
    assert_eq!(narrow_count + 2, full_count);

    let narrow_quads = narrow_scene
        .prims
        .iter()
        .filter(|sp| sp.layer == Layer::Crosshair && matches!(sp.prim, Prim::Quad { .. }))
        .count();
    let full_quads = full_scene
        .prims
        .iter()
        .filter(|sp| sp.layer == Layer::Crosshair && matches!(sp.prim, Prim::Quad { .. }))
        .count();
    assert_eq!(narrow_quads + 1, full_quads);
    // 十字线仍画。
    assert_eq!(
        narrow_scene
            .prims
            .iter()
            .filter(|sp| sp.layer == Layer::Crosshair && matches!(sp.prim, Prim::Line { .. }))
            .count(),
        2
    );
    // 没有占用价格轴宽度的气泡 Quad。
    assert!(!narrow_scene.prims.iter().any(|sp| matches!(
        &sp.prim,
        Prim::Quad { rect, .. } if (rect.x - narrow.price_axis.x).abs() < EPS
    )));
}

#[test]
fn time_bubble_uses_period_label_is_centered_near_bar_and_clamped_within_plot() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let layout = layout();
    let theme = Theme::dark();
    let plot = layout.plot;
    let index = 50usize;
    let bar = s.get(index).expect("bar exists");
    let expected_label = format_time_label(bar.ts, s.period());
    assert_eq!(expected_label, "23:03");

    let (_, scene) = scene_for(
        &s,
        &vp,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState { index, y: 300.0 }),
    );
    let center_x = index_to_x(&vp, index as f64, plot);
    let time_quads: Vec<_> = scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Quad {
                rect,
                color,
                corner_radius,
            } if sp.layer == Layer::Crosshair && rect.right() <= plot.right() + EPS => {
                Some((*rect, *color, *corner_radius))
            }
            _ => None,
        })
        .collect();
    assert_eq!(time_quads.len(), 1);
    let (rect, color, corner) = time_quads[0];
    assert_eq!(color, theme.tooltip_bg);
    assert_eq!(corner, 3.0);
    assert_eq!(rect.height, AXIS_BUBBLE_HEIGHT);
    assert!((rect.width - (estimate_width(&expected_label) + 16.0)).abs() < EPS);
    assert!((rect.x + rect.width / 2.0 - center_x).abs() < EPS);
    assert_eq!(
        rect.y,
        layout.time_axis.top() + layout.time_axis.height / 2.0 - 10.0
    );
    assert!(rect.x >= plot.left() - EPS);
    assert!(rect.right() <= plot.right() + EPS);
    assert!(rect.y >= layout.time_axis.top() - EPS);
    assert!(rect.bottom() <= layout.time_axis.bottom() + EPS);

    let time_texts: Vec<_> = scene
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
            } if sp.layer == Layer::Crosshair
                && text.as_str() == expected_label
                && *align == TextAlign::Center =>
            {
                Some((*pos, *size, *color, *baseline))
            }
            _ => None,
        })
        .collect();
    assert_eq!(time_texts.len(), 1);
    let (text_pos, size, text_color, baseline) = time_texts[0];
    assert_eq!(size, 12.0);
    assert_eq!(text_color, theme.tooltip_text);
    assert_eq!(baseline, TextBaseline::Middle);
    assert!((text_pos.x - (rect.x + rect.width / 2.0)).abs() < EPS);
    assert!((text_pos.y - (rect.y + rect.height / 2.0)).abs() < EPS);

    // 右边缘吸附：时间气泡右缘夹到 plot.right，不越过绘图区。
    let edge_index = 197usize;
    let (_, edge) = scene_for(
        &s,
        &vp,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState {
            index: edge_index,
            y: 300.0,
        }),
    );
    let edge_quad = edge
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Quad { rect, .. }
                if sp.layer == Layer::Crosshair
                    && rect.height == AXIS_BUBBLE_HEIGHT
                    && rect.right() <= plot.right() + EPS =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .next()
        .expect("time bubble at right edge");
    assert!(edge_quad.right() <= plot.right() + EPS);
    assert!((edge_quad.right() - plot.right()).abs() < EPS);
}

#[test]
fn tooltip_has_seven_lines_with_time_ohlcv_change_and_volume() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let layout = layout();
    let theme = Theme::dark();
    let index = 3usize;
    let bar = s.get(index).expect("bar exists");
    let previous = s.get(index - 1).expect("previous bar exists").close;
    let change = (bar.close - previous) / previous * 100.0;
    let expected = vec![
        format_tooltip_time(bar.ts),
        format!("O {:.2}", bar.open),
        format!("H {:.2}", bar.high),
        format!("L {:.2}", bar.low),
        format!("C {:.2}", bar.close),
        format!("Chg {change:+.2}%"),
        format!("Vol {:.2}", bar.volume),
    ];
    assert_eq!(
        expected,
        vec![
            "2023-11-14 22:16".to_owned(),
            "O 101.50".to_owned(),
            "H 103.50".to_owned(),
            "L 100.50".to_owned(),
            "C 101.75".to_owned(),
            "Chg +0.49%".to_owned(),
            "Vol 1031.50".to_owned(),
        ]
    );

    let (count, scene) = scene_for(
        &s,
        &vp,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState { index, y: 300.0 }),
    );
    let labels = tooltip_texts(&scene);
    assert_eq!(labels.len(), 7);
    assert_eq!(labels, expected);
    assert_eq!(count, scene.prims.len());

    let quad = tooltip_quad(&scene);
    let max_width = expected
        .iter()
        .map(|line| estimate_width(line))
        .fold(0.0_f64, f64::max);
    assert!((quad.width - (max_width + 2.0 * TOOLTIP_PAD_X)).abs() < 1e-9);
    assert!((quad.height - (2.0 * TOOLTIP_PAD_Y + 7.0 * TOOLTIP_LINE_HEIGHT)).abs() < EPS);
    assert_eq!(quad.height, 128.0);

    let tooltip_items: Vec<_> = scene
        .prims
        .iter()
        .filter(|sp| sp.layer == Layer::Tooltip)
        .collect();
    assert_eq!(tooltip_items.len(), 8);
    let mut text_index = 0usize;
    for sp in &tooltip_items {
        assert_eq!(sp.clip, None, "tooltip layer must not be clipped");
        match &sp.prim {
            Prim::Quad {
                rect,
                color,
                corner_radius,
            } => {
                assert_eq!(*rect, quad);
                assert_eq!(*color, theme.tooltip_bg);
                assert_eq!(*corner_radius, 4.0);
            }
            Prim::Text {
                pos,
                text,
                size,
                color,
                align,
                baseline,
            } => {
                assert_eq!(*text, expected[text_index].as_str());
                assert_eq!(*size, TOOLTIP_FONT_SIZE);
                assert_eq!(*size, 12.0);
                assert_eq!(*color, theme.tooltip_text);
                assert_eq!(*align, TextAlign::Left);
                assert_eq!(*baseline, TextBaseline::Top);
                assert!((pos.x - (quad.x + TOOLTIP_PAD_X)).abs() < EPS);
                assert!(
                    (pos.y - (quad.y + TOOLTIP_PAD_Y + text_index as f64 * TOOLTIP_LINE_HEIGHT))
                        .abs()
                        < EPS
                );
                text_index += 1;
            }
            _ => panic!("unexpected tooltip primitive"),
        }
    }
    assert_eq!(text_index, 7);
}

#[test]
fn tooltip_change_is_na_for_index_zero_and_for_zero_previous_close() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let layout = layout();
    let theme = Theme::dark();
    let (_, first) = scene_for(
        &s,
        &vp,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState { index: 0, y: 300.0 }),
    );
    let labels = tooltip_texts(&first);
    assert_eq!(labels.len(), 7);
    assert_eq!(labels[5], "Chg N/A");

    // 前收为 0 也是合法 Bar（只要求有限且 OHLC 自洽），涨跌幅应显示 N/A。
    let bars = vec![
        Bar {
            ts: BASE_TS,
            open: 0.0,
            high: 1.0,
            low: 0.0,
            close: 0.0,
            volume: 1.0,
        },
        Bar {
            ts: BASE_TS + 60_000,
            open: 0.0,
            high: 2.0,
            low: 0.0,
            close: 1.0,
            volume: 2.0,
        },
        Bar {
            ts: BASE_TS + 120_000,
            open: 1.0,
            high: 2.0,
            low: 0.5,
            close: 1.5,
            volume: 3.0,
        },
    ];
    let zero_series =
        Series::from_closed("ZERO", Period::Min1, bars).expect("zero previous close is valid");
    let zero_scale = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: -1.0,
        max: 3.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let zero_viewport = Viewport {
        right: 2.0,
        bar_width: 5.0,
        right_padding_ratio: 0.08,
    };
    let (_, zero_scene) = scene_for(
        &zero_series,
        &zero_viewport,
        &zero_scale,
        &layout,
        &theme,
        Some(CrosshairState { index: 1, y: 300.0 }),
    );
    let labels = tooltip_texts(&zero_scene);
    assert_eq!(labels.len(), 7);
    assert_eq!(labels[5], "Chg N/A");
}

#[test]
fn tooltip_change_carries_sign_for_both_directions() {
    let rising = series();
    let vp = viewport();
    let scale = price_scale();
    let layout = layout();
    let theme = Theme::dark();
    let (_, scene) = scene_for(
        &rising,
        &vp,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState { index: 1, y: 300.0 }),
    );
    let labels = tooltip_texts(&scene);
    assert!(labels[5].starts_with("Chg +"), "{:?}", labels[5]);

    let bars = vec![
        Bar {
            ts: BASE_TS,
            open: 5.0,
            high: 6.0,
            low: 4.0,
            close: 5.0,
            volume: 1.0,
        },
        Bar {
            ts: BASE_TS + 60_000,
            open: 5.0,
            high: 5.5,
            low: 3.5,
            close: 4.0,
            volume: 2.0,
        },
    ];
    let falling = Series::from_closed("FALL", Period::Min1, bars).expect("valid falling series");
    let fall_viewport = Viewport {
        right: 1.0,
        bar_width: 5.0,
        right_padding_ratio: 0.08,
    };
    let (_, falling_scene) = scene_for(
        &falling,
        &fall_viewport,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState { index: 1, y: 300.0 }),
    );
    assert_eq!(tooltip_texts(&falling_scene)[5], "Chg -20.00%");
}

#[test]
fn sub_one_prices_get_more_decimals_and_never_show_as_zero() {
    let bars = vec![
        Bar {
            ts: BASE_TS,
            open: 0.0004,
            high: 0.0008,
            low: 0.0003,
            close: 0.0005,
            volume: 1.0,
        },
        Bar {
            ts: BASE_TS + 60_000,
            open: 0.0005,
            high: 0.0009,
            low: 0.0004,
            close: 0.0006,
            volume: 2.5,
        },
        Bar {
            ts: BASE_TS + 120_000,
            open: 0.0006,
            high: 0.0010,
            low: 0.0005,
            close: 0.00055,
            volume: 3.0,
        },
    ];
    let tiny = Series::from_closed("TINY", Period::Min1, bars).expect("valid tiny series");
    let scale = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 0.0001,
        max: 0.001,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let vp = Viewport {
        right: 2.0,
        bar_width: 5.0,
        right_padding_ratio: 0.08,
    };
    let layout = layout();
    let theme = Theme::dark();
    let (_, scene) = scene_for(
        &tiny,
        &vp,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState { index: 1, y: 300.0 }),
    );
    let labels = tooltip_texts(&scene);
    assert_eq!(labels.len(), 7);
    for (label, expected_price) in [
        (&labels[1], 0.0005_f64),
        (&labels[2], 0.0009),
        (&labels[3], 0.0004),
        (&labels[4], 0.0006),
    ] {
        let value_text = label
            .split_once(' ')
            .map(|(_, value)| value)
            .expect("OHLC line has prefix");
        assert_ne!(value_text, "0.00", "sub-one price was rounded to zero");
        let parsed: f64 = value_text.parse().expect("numeric OHLC value");
        assert!((parsed - expected_price).abs() < 1e-9);
        assert!(
            value_text
                .split('.')
                .next_back()
                .expect("decimal part")
                .len()
                > 2
        );
    }
    let price_bubble = crosshair_texts(&scene)
        .into_iter()
        .find_map(|prim| match prim {
            Prim::Text { text, .. } if text.parse::<f64>().is_ok() => Some(text.to_string()),
            _ => None,
        })
        .expect("price bubble text");
    assert_ne!(price_bubble, "0.00");
    assert!(price_bubble.parse::<f64>().expect("numeric bubble") > 0.0);
}

#[test]
fn tooltip_flips_at_edges_and_all_estimated_bounds_stay_inside_plot_and_axes() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let layout = layout();
    let theme = Theme::dark();
    let plot = layout.plot;
    let inner = Rect::new(
        plot.left() + TOOLTIP_EDGE_MARGIN,
        plot.top() + TOOLTIP_EDGE_MARGIN,
        plot.width - 2.0 * TOOLTIP_EDGE_MARGIN,
        plot.height - 2.0 * TOOLTIP_EDGE_MARGIN,
    );
    // (index, y, flip_left?, flip_up?)
    let corners = [
        (16usize, 4.0_f64, false, false),
        (197usize, 4.0, true, false),
        (16, 668.0, false, true),
        (197, 668.0, true, true),
    ];
    for (index, y, flip_left, flip_up) in corners {
        let x = index_to_x(&vp, index as f64, plot);
        let (count, scene) = scene_for(
            &s,
            &vp,
            &scale,
            &layout,
            &theme,
            Some(CrosshairState { index, y }),
        );
        assert_eq!(
            count, 14,
            "all bubbles and tooltip should fit in this layout"
        );

        let quad = tooltip_quad(&scene);
        let labels = tooltip_texts(&scene);
        assert_eq!(labels.len(), 7);
        let max_line = labels
            .iter()
            .map(|line| estimate_width(line))
            .fold(0.0_f64, f64::max);
        assert!((quad.width - (max_line + 2.0 * TOOLTIP_PAD_X)).abs() < EPS);
        assert!(
            quad.x >= inner.left() - EPS,
            "left bound, corner {index}/{y}"
        );
        assert!(quad.y >= inner.top() - EPS, "top bound, corner {index}/{y}");
        assert!(
            quad.right() <= inner.right() + EPS,
            "right bound, corner {index}/{y}"
        );
        assert!(
            quad.bottom() <= inner.bottom() + EPS,
            "bottom bound, corner {index}/{y}"
        );

        if flip_left {
            assert!(
                quad.right() <= x + EPS,
                "tooltip should flip left at {index}/{y}"
            );
        } else {
            assert!(quad.x >= x - EPS, "tooltip should sit right at {index}/{y}");
        }
        if flip_up {
            assert!(
                quad.bottom() <= y + EPS,
                "tooltip should flip up at {index}/{y}"
            );
        } else {
            assert!(quad.y >= y - EPS, "tooltip should sit below at {index}/{y}");
        }

        let mut tooltip_text_count = 0usize;
        for sp in scene.prims.iter().filter(|sp| sp.layer == Layer::Tooltip) {
            if let Prim::Text {
                pos,
                text,
                size,
                align,
                baseline,
                ..
            } = &sp.prim
            {
                assert_eq!(*align, TextAlign::Left);
                assert_eq!(*baseline, TextBaseline::Top);
                let width = estimate_width(text);
                let left = pos.x;
                let right = pos.x + width;
                let top = pos.y;
                let bottom = pos.y + *size * (TOOLTIP_LINE_HEIGHT / TOOLTIP_FONT_SIZE);
                assert!(left >= inner.left() - EPS);
                assert!(right <= inner.right() + EPS);
                assert!(top >= inner.top() - EPS);
                assert!(bottom <= inner.bottom() + EPS);
                assert!(left >= quad.left() - EPS && right <= quad.right() + EPS);
                assert!(top >= quad.top() - EPS && bottom <= quad.bottom() + EPS);
                tooltip_text_count += 1;
            }
        }
        assert_eq!(tooltip_text_count, 7);

        // 两个轴气泡及其文本的估算包围也必须落在对应轴矩形内。
        let axis = layout.price_axis;
        let time_axis = layout.time_axis;
        let mut price_quad_seen = false;
        let mut time_quad_seen = false;
        for sp in scene.prims.iter().filter(|sp| sp.layer == Layer::Crosshair) {
            match &sp.prim {
                Prim::Quad { rect, .. } => {
                    if (rect.x - axis.x).abs() < EPS {
                        price_quad_seen = true;
                        assert!(rect.y >= axis.top() - EPS);
                        assert!(rect.bottom() <= axis.bottom() + EPS);
                        assert_eq!(rect.width, axis.width);
                    } else {
                        time_quad_seen = true;
                        assert!(rect.x >= plot.left() - EPS);
                        assert!(rect.right() <= plot.right() + EPS);
                        assert!(rect.y >= time_axis.top() - EPS);
                        assert!(rect.bottom() <= time_axis.bottom() + EPS);
                    }
                }
                Prim::Text {
                    pos, text, align, ..
                } => {
                    let width = estimate_width(text);
                    if (pos.x - (axis.x + axis.width / 2.0)).abs() < EPS {
                        assert_eq!(*align, TextAlign::Center);
                        assert!(pos.x - width / 2.0 >= axis.left() - EPS);
                        assert!(pos.x + width / 2.0 <= axis.right() + EPS);
                        assert!(pos.y - 6.0 >= axis.top() - EPS);
                        assert!(pos.y + 6.0 <= axis.bottom() + EPS);
                    } else {
                        assert!(pos.x - width / 2.0 >= time_axis.left() - EPS);
                        assert!(pos.x + width / 2.0 <= time_axis.right() + EPS);
                        assert!(pos.y - 6.0 >= time_axis.top() - EPS);
                        assert!(pos.y + 6.0 <= time_axis.bottom() + EPS);
                    }
                }
                Prim::Line { .. } => {}
                _ => panic!("unexpected crosshair primitive"),
            }
        }
        assert!(price_quad_seen && time_quad_seen);
    }
}

#[test]
fn tooltip_is_omitted_when_the_inset_rect_is_too_small_but_lines_still_draw() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let theme = Theme::dark();
    let small = MainChartLayout::from_available(Rect::new(0.0, 0.0, 300.0, 140.0));
    assert!(small.is_usable());
    let (count, scene) = scene_for(
        &s,
        &vp,
        &scale,
        &small,
        &theme,
        Some(CrosshairState {
            index: 100,
            y: 50.0,
        }),
    );
    assert!(!scene.prims.iter().any(|sp| sp.layer == Layer::Tooltip));
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|sp| sp.layer == Layer::Crosshair && matches!(sp.prim, Prim::Line { .. }))
            .count(),
        2
    );
    assert!(count >= 2);
}

#[test]
fn all_crosshair_colors_come_only_from_theme_tokens() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let layout = layout();
    for theme in [Theme::dark(), Theme::light()] {
        let (_, scene) = scene_for(
            &s,
            &vp,
            &scale,
            &layout,
            &theme,
            Some(CrosshairState {
                index: 100,
                y: 336.0,
            }),
        );
        let mut saw_crosshair = false;
        let mut saw_bg = false;
        let mut saw_text = false;
        for sp in scene
            .prims
            .iter()
            .filter(|sp| matches!(sp.layer, Layer::Crosshair | Layer::Tooltip))
        {
            let color = color_of(&sp.prim);
            let allowed = color == theme.crosshair
                || color == theme.tooltip_bg
                || color == theme.tooltip_text;
            assert!(allowed, "color {color:?} is not one of the theme tokens");
            match &sp.prim {
                Prim::Line { .. } => {
                    assert_eq!(color, theme.crosshair);
                    saw_crosshair = true;
                }
                Prim::Quad { .. } => {
                    assert_eq!(color, theme.tooltip_bg);
                    saw_bg = true;
                }
                Prim::Text { .. } => {
                    assert_eq!(color, theme.tooltip_text);
                    saw_text = true;
                }
                _ => panic!("unexpected P3 primitive"),
            }
        }
        assert!(saw_crosshair && saw_bg && saw_text);
    }
}

#[test]
fn negative_timestamp_series_uses_utc_tooltip_time_and_time_bubble() {
    let bars = vec![
        Bar {
            ts: -600_000,
            open: 100.0,
            high: 110.0,
            low: 90.0,
            close: 105.0,
            volume: 1.0,
        },
        Bar {
            ts: -1,
            open: 105.0,
            high: 112.0,
            low: 101.0,
            close: 110.0,
            volume: 2.0,
        },
        Bar {
            ts: 59_999,
            open: 110.0,
            high: 115.0,
            low: 104.0,
            close: 111.0,
            volume: 3.0,
        },
    ];
    let s = Series::from_closed("NEG", Period::Min1, bars).expect("valid negative timestamps");
    let layout = layout();
    let theme = Theme::dark();
    let vp = Viewport {
        right: 2.0,
        bar_width: 60.0,
        right_padding_ratio: 0.08,
    };
    let scale = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 90.0,
        max: 120.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let (_, scene) = scene_for(
        &s,
        &vp,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState { index: 1, y: 300.0 }),
    );
    let labels = tooltip_texts(&scene);
    assert_eq!(labels[0], "1969-12-31 23:59");
    assert_eq!(labels[0], format_tooltip_time(-1));
    assert!(
        crosshair_texts(&scene)
            .iter()
            .any(|prim| matches!(prim, Prim::Text { text, .. } if text.as_str() == "23:59"))
    );
}

#[test]
fn tooltip_is_drawn_without_clip_on_tooltip_layer_and_return_count_matches_primitives() {
    let s = series();
    let vp = viewport();
    let scale = price_scale();
    let layout = layout();
    let theme = Theme::dark();
    let (count, scene) = scene_for(
        &s,
        &vp,
        &scale,
        &layout,
        &theme,
        Some(CrosshairState {
            index: 100,
            y: 336.0,
        }),
    );
    assert_eq!(count, 14);
    assert_eq!(scene.prims.len(), 14);
    assert_eq!(scene.clips.len(), 1);
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|sp| sp.layer == Layer::Tooltip)
            .count(),
        8
    );
    assert!(
        scene
            .prims
            .iter()
            .filter(|sp| sp.layer == Layer::Tooltip)
            .all(|sp| sp.clip.is_none())
    );
    assert!(
        scene
            .prims
            .iter()
            .filter(|sp| sp.layer == Layer::Tooltip)
            .all(|sp| sp.clip.is_none())
    );
    // 层顺序：Crosshair 在 Tooltip 之前（Layer 枚举顺序未改）。
    let first_tooltip = scene
        .prims
        .iter()
        .position(|sp| sp.layer == Layer::Tooltip)
        .expect("tooltip exists");
    let last_crosshair = scene
        .prims
        .iter()
        .rposition(|sp| sp.layer == Layer::Crosshair)
        .expect("crosshair exists");
    assert!(last_crosshair < first_tooltip);
    // 不是隐藏的固定间距依赖：翻转使用 TOOLTIP_GAP 常量。
    assert_eq!(TOOLTIP_GAP, 14.0);
    // 避免未使用 import 的提示同时锁定 Point 构造类型。
    let _ = Point { x: 0.0, y: 0.0 };
}
