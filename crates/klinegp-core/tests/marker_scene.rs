//! 事件标记场景：层级顺序、裁剪、调色板/文字颜色、hover 与 active 卡差异、空布局零产物。

use klinegp_core::{
    AxisScale, Bar, ChartMarker, ClipId, Color, Layer, MARKER_BUBBLE_RADIUS,
    MARKER_CARD_ACCENT_WIDTH, MARKER_DOT_DIAMETER, MARKER_FLAG_HEIGHT, MARKER_FLAG_RADIUS,
    MARKER_FONT_SIZE, MarkerAnchor, MarkerCardKind, MarkerDetail, MarkerId, MarkerShape,
    MarkerSide, MarkerStyle, OverlayColor, PaneAxisScales, PaneId, PaneLayout, Period, PriceScale,
    PriceScaleMode, Prim, Rect, SceneBuilder, Series, SolvedLayout, SymbolId,
    TOOLTIP_CORNER_RADIUS, TOOLTIP_LINE_HEIGHT, TOOLTIP_PAD_X, TOOLTIP_PAD_Y, TextAlign,
    TextBaseline, Theme, Viewport, YAxisId, build_markers, layout_marker_frame,
    layout_marker_frame_panes,
};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;
const PLOT: Rect = Rect::new(0.0, 0.0, 500.0, 320.0);

fn series() -> Series {
    let bars: Vec<Bar> = (0..20)
        .map(|index| Bar {
            ts: BASE_TS + index * STEP_MS,
            open: 100.0 + index as f64,
            high: 110.0 + index as f64,
            low: 90.0 + index as f64,
            close: 100.0 + index as f64,
            volume: 1000.0,
        })
        .collect();
    Series::from_closed(SymbolId("MARKER-SCENE".to_owned()), Period::Min1, bars)
        .expect("valid test series")
}

fn viewport() -> Viewport {
    Viewport {
        right: 19.0,
        bar_width: 25.0,
        right_padding_ratio: 0.08,
    }
}

fn scale() -> PriceScale {
    PriceScale {
        mode: PriceScaleMode::Linear,
        min: 0.0,
        max: 200.0,
        top_pad_ratio: 0.0,
        bottom_pad_ratio: 0.0,
        reference_price: None,
        reverse: false,
    }
}

fn bar_time(index: usize) -> f64 {
    (BASE_TS + index as i64 * STEP_MS) as f64
}

fn bar_marker(id: u64, index: usize, side: MarkerSide, label: &str) -> ChartMarker {
    ChartMarker::new(
        MarkerId(id),
        MarkerAnchor::Bar {
            time_ms: bar_time(index),
            side,
        },
        label,
    )
    .expect("valid marker")
}

fn pane_layout(pane_id: u32, plot: Rect) -> PaneLayout {
    PaneLayout {
        pane_id: PaneId(pane_id),
        outer: plot,
        plot,
        price_axis: Rect::new(plot.right(), plot.top(), 80.0, plot.height),
        left_axis: Rect::new(plot.left(), plot.top(), 0.0, plot.height),
    }
}

fn single_pane_solved(plot: Rect) -> SolvedLayout {
    SolvedLayout {
        panes: vec![pane_layout(0, plot)],
        x_axis: Rect::new(plot.left(), plot.bottom(), plot.width, 20.0),
        available: plot,
    }
}

fn axis_scale(pane_id: u32, min: f64, max: f64) -> AxisScale {
    AxisScale {
        pane_id: PaneId(pane_id),
        axis_id: YAxisId::PRIMARY,
        is_primary: true,
        scale: PriceScale {
            mode: PriceScaleMode::Linear,
            min,
            max,
            top_pad_ratio: 0.0,
            bottom_pad_ratio: 0.0,
            reference_price: None,
            reverse: false,
        },
        warning: None,
    }
}

fn with_style(mut marker: ChartMarker, shape: MarkerShape, color: OverlayColor) -> ChartMarker {
    marker.style = MarkerStyle { color, shape };
    marker
}

fn markers() -> Vec<ChartMarker> {
    let first = bar_marker(1, 5, MarkerSide::Above, "买入示例").with_detail(MarkerDetail {
        title: Some("示例 A".to_owned()),
        summary: Some("摘要".to_owned()),
        lines: vec!["第一行".to_owned(), "第二行".to_owned()],
    });
    let second = bar_marker(2, 7, MarkerSide::Below, "卖出示例");
    let third = ChartMarker::new(
        MarkerId(3),
        MarkerAnchor::Point {
            time_ms: bar_time(0) + 12.5 * STEP_MS as f64,
            price: 120.0,
            side: MarkerSide::Above,
        },
        "点位",
    )
    .expect("valid marker");
    vec![first, second, third]
}

#[test]
fn layer_order_keeps_existing_order_and_inserts_marker_between_overlay_and_crosshair() {
    assert!(Layer::Background < Layer::Grid);
    assert!(Layer::Grid < Layer::Series);
    assert!(Layer::Series < Layer::Axis);
    assert!(Layer::Axis < Layer::Overlay);
    assert!(Layer::Overlay < Layer::Marker);
    assert!(Layer::Marker < Layer::Crosshair);
    assert!(Layer::Crosshair < Layer::Tooltip);
    assert!(Layer::Tooltip < Layer::Legend);
    assert!(Layer::Legend < Layer::Status);
}

#[test]
fn markers_render_leaders_bubbles_and_hover_card_from_layout_only() {
    let series = series();
    let markers = markers();
    let theme = Theme::dark();
    let solved = single_pane_solved(PLOT);
    let frame = layout_marker_frame(
        &series,
        &viewport(),
        PLOT,
        &scale(),
        &markers,
        Some(MarkerId(1)),
        None,
    );
    assert_eq!(frame.bubbles.len(), 3, "all markers should be visible");
    assert_eq!(frame.stats.total, 3);
    assert_eq!(frame.stats.placed, 3);
    assert_eq!(frame.stats.bubbles, 3);
    let card = frame.card.clone().expect("hover card for marker 1");
    assert_eq!(card.kind, MarkerCardKind::Hover);

    let mut builder = SceneBuilder::new();
    let count = build_markers(&mut builder, &frame, &markers, &solved, &theme);
    assert!(count > 0);
    let scene = builder.finish();
    assert_eq!(scene.clips, vec![PLOT]);
    assert!(
        scene
            .prims
            .windows(2)
            .all(|pair| pair[0].layer <= pair[1].layer),
        "scene must be sorted by layer"
    );

    for bubble in &frame.bubbles {
        let marker = markers
            .iter()
            .find(|marker| marker.id == bubble.id)
            .expect("marker present");
        let color = bubble.color.resolve(&theme);
        let leader = scene
            .prims
            .iter()
            .find(|item| {
                item.layer == Layer::Overlay
                    && matches!(
                        item.prim,
                        Prim::Line { from, to, .. } if from == bubble.anchor && to == bubble.leader_end
                    )
            })
            .expect("leader for bubble");
        assert_eq!(leader.clip, Some(ClipId(0)));
        match &leader.prim {
            Prim::Line {
                width,
                color: c,
                dash,
                ..
            } => {
                assert_eq!(*width, 1.0);
                assert_eq!(*c, color);
                assert_eq!(*dash, None);
            }
            _ => unreachable!(),
        }
        let quad = scene
            .prims
            .iter()
            .find(|item| {
                item.layer == Layer::Marker
                    && matches!(item.prim, Prim::Quad { rect, .. } if rect == bubble.bubble_rect)
            })
            .expect("bubble quad");
        assert_eq!(quad.clip, Some(ClipId(0)));
        match &quad.prim {
            Prim::Quad {
                color: c,
                corner_radius,
                ..
            } => {
                assert_eq!(*c, color);
                assert_eq!(*corner_radius, MARKER_BUBBLE_RADIUS);
            }
            _ => unreachable!(),
        }
        let text = scene
            .prims
            .iter()
            .find(|item| {
                item.layer == Layer::Marker
                    && matches!(item.prim, Prim::Text { ref text, .. } if text.as_str() == marker.label.as_str())
            })
            .expect("bubble text");
        assert_eq!(text.clip, Some(ClipId(0)));
        match &text.prim {
            Prim::Text {
                pos,
                size,
                color: c,
                align,
                baseline,
                ..
            } => {
                assert_eq!(pos.x, bubble.bubble_rect.x + bubble.bubble_rect.width / 2.0);
                assert_eq!(
                    pos.y,
                    bubble.bubble_rect.y + bubble.bubble_rect.height / 2.0
                );
                assert_eq!(*size, MARKER_FONT_SIZE);
                assert_eq!(*c, theme.bg);
                assert_eq!(*align, TextAlign::Center);
                assert_eq!(*baseline, TextBaseline::Middle);
            }
            _ => unreachable!(),
        }
    }
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|item| item.layer == Layer::Marker)
            .count(),
        frame.bubbles.len() * 2
    );

    let card_color = card.color.resolve(&theme);
    let background = scene
        .prims
        .iter()
        .find(|item| {
            item.layer == Layer::Tooltip
                && matches!(item.prim, Prim::Quad { rect, .. } if rect == card.rect)
        })
        .expect("card background");
    assert_eq!(background.clip, None);
    match &background.prim {
        Prim::Quad {
            color,
            corner_radius,
            ..
        } => {
            assert_eq!(*color, theme.tooltip_bg);
            assert_eq!(*corner_radius, TOOLTIP_CORNER_RADIUS);
        }
        _ => unreachable!(),
    }
    let accent = scene
        .prims
        .iter()
        .find(|item| {
            item.layer == Layer::Tooltip
                && matches!(item.prim, Prim::Quad { rect, .. } if rect.left() == card.rect.left() + 1.0 && rect.top() == card.rect.top() + 1.0 && rect.width == MARKER_CARD_ACCENT_WIDTH && rect.height == card.rect.height - 2.0)
        })
        .expect("accent bar");
    assert_eq!(accent.clip, None);
    match &accent.prim {
        Prim::Quad {
            color,
            corner_radius,
            ..
        } => {
            assert_eq!(*color, card_color);
            assert!(
                *corner_radius > 0.0,
                "accent is drawn inset with rounded corners so it does not cover the card corner"
            );
        }
        _ => unreachable!(),
    }
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|item| item.layer == Layer::Tooltip && matches!(item.prim, Prim::Line { .. }))
            .count(),
        0,
        "hover card has no border"
    );

    for (index, line) in card.lines.iter().enumerate() {
        let item = scene
            .prims
            .iter()
            .find(|item| {
                item.layer == Layer::Tooltip
                    && matches!(item.prim, Prim::Text { ref text, .. } if text.as_str() == line.as_str())
            })
            .expect("card text");
        match &item.prim {
            Prim::Text {
                pos,
                size,
                color,
                align,
                baseline,
                ..
            } => {
                assert_eq!(
                    pos.x,
                    card.rect.left() + MARKER_CARD_ACCENT_WIDTH + TOOLTIP_PAD_X
                );
                assert_eq!(
                    pos.y,
                    card.rect.top() + TOOLTIP_PAD_Y + index as f64 * TOOLTIP_LINE_HEIGHT
                );
                assert_eq!(*size, MARKER_FONT_SIZE);
                assert_eq!(*color, theme.tooltip_text);
                assert_eq!(*align, TextAlign::Left);
                assert_eq!(*baseline, TextBaseline::Top);
                assert!(
                    pos.x >= card.rect.left() + MARKER_CARD_ACCENT_WIDTH,
                    "accent must not cover text"
                );
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn empty_layout_pushes_nothing_and_creates_no_clip() {
    let mut builder = SceneBuilder::new();
    let frame = klinegp_core::MarkerFrameLayout::default();
    let solved = single_pane_solved(PLOT);
    let count = build_markers(&mut builder, &frame, &[], &solved, &Theme::dark());
    assert_eq!(count, 0);
    let scene = builder.finish();
    assert!(scene.prims.is_empty());
    assert!(scene.clips.is_empty());
}

#[test]
fn active_card_adds_border_emphasis_and_full_detail_over_hover() {
    let series = series();
    let markers = markers();
    let theme = Theme::dark();
    let solved = single_pane_solved(PLOT);
    let hover_frame = layout_marker_frame(
        &series,
        &viewport(),
        PLOT,
        &scale(),
        &markers,
        Some(MarkerId(1)),
        None,
    );
    let active_frame = layout_marker_frame(
        &series,
        &viewport(),
        PLOT,
        &scale(),
        &markers,
        None,
        Some(MarkerId(1)),
    );
    let hover_card = hover_frame.card.clone().expect("hover card");
    let active_card = active_frame.card.clone().expect("active card");
    assert_eq!(hover_card.kind, MarkerCardKind::Hover);
    assert_eq!(active_card.kind, MarkerCardKind::Active);
    assert!(
        active_card.lines.len() > hover_card.lines.len(),
        "active card adds the full lines"
    );

    let mut hover_builder = SceneBuilder::new();
    build_markers(&mut hover_builder, &hover_frame, &markers, &solved, &theme);
    let hover_scene = hover_builder.finish();
    let mut active_builder = SceneBuilder::new();
    build_markers(
        &mut active_builder,
        &active_frame,
        &markers,
        &solved,
        &theme,
    );
    let active_scene = active_builder.finish();

    let border_color = active_card.color.resolve(&theme);
    let borders: Vec<_> = active_scene
        .prims
        .iter()
        .filter_map(|item| match &item.prim {
            Prim::Line {
                width, color, dash, ..
            } if item.layer == Layer::Tooltip
                && *width == 1.0
                && *color == border_color
                && dash.is_none() =>
            {
                Some((item.layer, item.clip))
            }
            _ => None,
        })
        .collect();
    assert_eq!(borders.len(), 4, "active card draws four 1px border edges");
    assert!(
        borders
            .iter()
            .all(|(layer, clip)| *layer == Layer::Tooltip && clip.is_none())
    );
    assert_eq!(
        hover_scene
            .prims
            .iter()
            .filter(|item| item.layer == Layer::Tooltip && matches!(item.prim, Prim::Line { .. }))
            .count(),
        0
    );
    assert_eq!(
        active_scene
            .prims
            .iter()
            .filter(|item| item.layer == Layer::Tooltip && matches!(item.prim, Prim::Text { .. }))
            .count(),
        active_card.lines.len()
    );
    assert_eq!(
        hover_scene
            .prims
            .iter()
            .filter(|item| item.layer == Layer::Tooltip && matches!(item.prim, Prim::Text { .. }))
            .count(),
        hover_card.lines.len()
    );
}

#[test]
fn unknown_marker_id_is_skipped_without_panic() {
    let markers = markers();
    let theme = Theme::dark();
    let solved = single_pane_solved(PLOT);
    let frame = layout_marker_frame(
        &series(),
        &viewport(),
        PLOT,
        &scale(),
        &markers,
        Some(MarkerId(1)),
        None,
    );
    let mut builder = SceneBuilder::new();
    let count = build_markers(&mut builder, &frame, &markers[1..], &solved, &theme);
    assert!(count > 0, "other markers/card still render");
    let scene = builder.finish();
    assert!(
        scene.prims.iter().all(|item| {
            !matches!(&item.prim, Prim::Text { text, .. } if text.as_str() == "买入示例")
        }),
        "bubble without matching host marker is skipped"
    );
}

#[test]
fn single_bar_series_keeps_point_anchor_beyond_the_bar_timestamp() {
    // time_to_float_index maps any finite time to index 0 for a single-bar series;
    // the visibility prefilter must not drop a point whose time differs from the bar ts.
    let series = Series::from_closed(
        SymbolId("SINGLE-BAR".to_owned()),
        Period::Min1,
        [Bar {
            ts: BASE_TS,
            open: 100.0,
            high: 110.0,
            low: 90.0,
            close: 105.0,
            volume: 100.0,
        }],
    )
    .expect("valid single-bar series");
    let marker = ChartMarker::new(
        MarkerId(1),
        MarkerAnchor::Point {
            time_ms: bar_time(0) + 30_000.0,
            price: 100.0,
            side: MarkerSide::Above,
        },
        "点位",
    )
    .expect("valid point marker");
    let viewport = Viewport {
        right: 0.5,
        bar_width: 25.0,
        right_padding_ratio: 0.0,
    };
    let frame = layout_marker_frame(&series, &viewport, PLOT, &scale(), &[marker], None, None);
    assert_eq!(
        frame.bubbles.len(),
        1,
        "single-bar point anchor must be laid out, not prefiltered away"
    );
    let expected_x = PLOT.right() - 0.5 * 25.0;
    assert!((frame.bubbles[0].anchor.x - expected_x).abs() < 1e-9);
}
#[test]
fn shape_primitives_custom_colors_and_pane_clips() {
    let plot0 = Rect::new(0.0, 0.0, 500.0, 300.0);
    let plot1 = Rect::new(0.0, 300.0, 500.0, 200.0);
    let solved = SolvedLayout {
        panes: vec![pane_layout(0, plot0), pane_layout(1, plot1)],
        x_axis: Rect::new(0.0, 500.0, 500.0, 20.0),
        available: Rect::new(0.0, 0.0, 620.0, 520.0),
    };
    let scales = vec![
        PaneAxisScales {
            pane_id: PaneId(0),
            axes: vec![axis_scale(0, 0.0, 200.0)],
        },
        PaneAxisScales {
            pane_id: PaneId(1),
            axes: vec![axis_scale(1, 0.0, 100.0)],
        },
    ];
    let theme = Theme::dark();
    let custom = Color {
        r: 0x11,
        g: 0x22,
        b: 0x33,
        a: 0x44,
    };
    let bubble = with_style(
        bar_marker(1, 2, MarkerSide::Above, "BUB"),
        MarkerShape::Bubble,
        OverlayColor::Palette(2),
    );
    let dot = with_style(
        bar_marker(2, 4, MarkerSide::Below, "DOT"),
        MarkerShape::Dot,
        OverlayColor::Custom(custom),
    );
    let flag = with_style(
        ChartMarker::new(
            MarkerId(3),
            MarkerAnchor::Point {
                time_ms: bar_time(1) + STEP_MS as f64 * 0.5,
                price: 50.0,
                side: MarkerSide::Below,
            },
            "FLG",
        )
        .expect("valid marker")
        .with_pane(PaneId(1)),
        MarkerShape::Flag,
        OverlayColor::Palette(5),
    );
    let markers = vec![bubble, dot, flag];
    let frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &solved,
        &scales,
        &markers,
        None,
        None,
    );
    assert_eq!(frame.bubbles.len(), 3);
    let mut builder = SceneBuilder::new();
    let count = build_markers(&mut builder, &frame, &markers, &solved, &theme);
    assert_eq!(count, 7, "bubble 3 + dot 1 + flag 3");
    let scene = builder.finish();
    assert_eq!(
        scene.clips,
        vec![plot0, plot1],
        "one clip per pane plot, in first-use pane order"
    );
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|item| item.layer == Layer::Overlay)
            .count(),
        2,
        "one leader per label shape"
    );
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|item| item.layer == Layer::Marker && matches!(item.prim, Prim::Quad { .. }))
            .count(),
        3,
        "bubble, dot and flag quads"
    );
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|item| item.layer == Layer::Marker && matches!(item.prim, Prim::Text { .. }))
            .count(),
        2,
        "label shapes draw text; dot does not"
    );
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|item| item.layer == Layer::Tooltip)
            .count(),
        0
    );
    let by_id = |id: u64| {
        frame
            .bubbles
            .iter()
            .find(|bubble| bubble.id == MarkerId(id))
            .expect("marker present")
    };
    let bubble = by_id(1);
    let dot = by_id(2);
    let flag = by_id(3);
    let clip0 = ClipId(
        scene
            .clips
            .iter()
            .position(|rect| *rect == plot0)
            .expect("pane 0 clip") as u32,
    );
    let clip1 = ClipId(
        scene
            .clips
            .iter()
            .position(|rect| *rect == plot1)
            .expect("pane 1 clip") as u32,
    );
    assert_ne!(clip0, clip1, "panes do not share a clip");

    // Bubble: leader + 11px-radius quad + centered text in pane 0.
    let bubble_leader = scene
        .prims
        .iter()
        .find(|item| {
            item.layer == Layer::Overlay
                && matches!(&item.prim, Prim::Line { from, to, .. } if *from == bubble.anchor && *to == bubble.leader_end)
        })
        .expect("bubble leader");
    assert_eq!(bubble_leader.clip, Some(clip0));
    match &bubble_leader.prim {
        Prim::Line {
            width, color, dash, ..
        } => {
            assert_eq!(*width, 1.0);
            assert_eq!(*color, OverlayColor::Palette(2).resolve(&theme));
            assert!(dash.is_none());
        }
        _ => unreachable!(),
    }
    let bubble_quad = scene
        .prims
        .iter()
        .find(|item| {
            item.layer == Layer::Marker
                && matches!(&item.prim, Prim::Quad { rect, .. } if *rect == bubble.bubble_rect)
        })
        .expect("bubble quad");
    assert_eq!(bubble_quad.clip, Some(clip0));
    match &bubble_quad.prim {
        Prim::Quad {
            color,
            corner_radius,
            ..
        } => {
            assert_eq!(*color, OverlayColor::Palette(2).resolve(&theme));
            assert_eq!(*corner_radius, MARKER_BUBBLE_RADIUS);
        }
        _ => unreachable!(),
    }
    let bubble_text = scene
        .prims
        .iter()
        .find(|item| {
            item.layer == Layer::Marker
                && matches!(&item.prim, Prim::Text { text, .. } if text.as_str() == "BUB")
        })
        .expect("bubble text");
    assert_eq!(bubble_text.clip, Some(clip0));
    match &bubble_text.prim {
        Prim::Text {
            pos,
            size,
            color,
            align,
            baseline,
            ..
        } => {
            assert_eq!(pos.x, bubble.bubble_rect.x + bubble.bubble_rect.width / 2.0);
            assert_eq!(
                pos.y,
                bubble.bubble_rect.y + bubble.bubble_rect.height / 2.0
            );
            assert_eq!(*size, MARKER_FONT_SIZE);
            assert_eq!(*color, theme.bg);
            assert_eq!(*align, TextAlign::Center);
            assert_eq!(*baseline, TextBaseline::Middle);
        }
        _ => unreachable!(),
    }

    // Dot: one filled 8x8 quad with custom colour, no leader and no text.
    let dot_quad = scene
        .prims
        .iter()
        .find(|item| {
            item.layer == Layer::Marker
                && matches!(&item.prim, Prim::Quad { rect, .. } if *rect == dot.bubble_rect)
        })
        .expect("dot quad");
    assert_eq!(dot_quad.clip, Some(clip0));
    match &dot_quad.prim {
        Prim::Quad {
            color,
            corner_radius,
            ..
        } => {
            assert_eq!(*color, custom, "custom RGBA resolves verbatim");
            assert_eq!(*corner_radius, MARKER_DOT_DIAMETER / 2.0);
        }
        _ => unreachable!(),
    }
    assert_eq!(dot.bubble_rect.width, MARKER_DOT_DIAMETER);
    assert_eq!(dot.bubble_rect.height, MARKER_DOT_DIAMETER);
    assert!(
        !scene
            .prims
            .iter()
            .any(|item| matches!(&item.prim, Prim::Text { text, .. } if text.as_str() == "DOT")),
        "dot has no label text"
    );
    assert!(
        !scene.prims.iter().any(|item| {
            matches!(&item.prim, Prim::Line { from, to, .. } if *from == dot.anchor && *to == dot.leader_end)
        }),
        "dot has no leader line"
    );

    // Flag: pane 1 clip, 1px stem, 2px-radius 18px-high quad, centered text.
    let flag_leader = scene
        .prims
        .iter()
        .find(|item| {
            item.layer == Layer::Overlay
                && matches!(&item.prim, Prim::Line { from, to, .. } if *from == flag.anchor && *to == flag.leader_end)
        })
        .expect("flag stem");
    assert_eq!(flag_leader.clip, Some(clip1));
    match &flag_leader.prim {
        Prim::Line { width, color, .. } => {
            assert_eq!(*width, 1.0);
            assert_eq!(*color, OverlayColor::Palette(5).resolve(&theme));
        }
        _ => unreachable!(),
    }
    let flag_quad = scene
        .prims
        .iter()
        .find(|item| {
            item.layer == Layer::Marker
                && matches!(&item.prim, Prim::Quad { rect, .. } if *rect == flag.bubble_rect)
        })
        .expect("flag quad");
    assert_eq!(flag_quad.clip, Some(clip1));
    match &flag_quad.prim {
        Prim::Quad {
            color,
            corner_radius,
            ..
        } => {
            assert_eq!(*color, OverlayColor::Palette(5).resolve(&theme));
            assert_eq!(*corner_radius, MARKER_FLAG_RADIUS);
        }
        _ => unreachable!(),
    }
    assert_eq!(flag.bubble_rect.height, MARKER_FLAG_HEIGHT);
    let flag_text = scene
        .prims
        .iter()
        .find(|item| {
            item.layer == Layer::Marker
                && matches!(&item.prim, Prim::Text { text, .. } if text.as_str() == "FLG")
        })
        .expect("flag text");
    assert_eq!(flag_text.clip, Some(clip1));
    match &flag_text.prim {
        Prim::Text {
            pos,
            size,
            color,
            align,
            baseline,
            ..
        } => {
            assert_eq!(pos.x, flag.bubble_rect.x + flag.bubble_rect.width / 2.0);
            assert_eq!(pos.y, flag.bubble_rect.y + flag.bubble_rect.height / 2.0);
            assert_eq!(*size, MARKER_FONT_SIZE);
            assert_eq!(*color, theme.bg);
            assert_eq!(*align, TextAlign::Center);
            assert_eq!(*baseline, TextBaseline::Middle);
        }
        _ => unreachable!(),
    }
    assert!(
        scene
            .prims
            .iter()
            .all(|item| item.clip == Some(clip0) || item.clip == Some(clip1)),
        "every marker primitive is clipped to its own pane plot"
    );
}
