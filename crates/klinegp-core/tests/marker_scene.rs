//! 事件标记场景：层级顺序、裁剪、调色板/文字颜色、hover 与 active 卡差异、空布局零产物。

use klinegp_core::{
    Bar, ChartMarker, ClipId, Layer, MARKER_BUBBLE_RADIUS, MARKER_CARD_ACCENT_WIDTH,
    MARKER_FONT_SIZE, MarkerAnchor, MarkerCardKind, MarkerDetail, MarkerId, MarkerSide, Period,
    PriceScale, PriceScaleMode, Prim, Rect, SceneBuilder, Series, SymbolId, TOOLTIP_CORNER_RADIUS,
    TOOLTIP_LINE_HEIGHT, TOOLTIP_PAD_X, TOOLTIP_PAD_Y, TextAlign, TextBaseline, Theme, Viewport,
    build_markers, layout_marker_frame,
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
    let card = frame.card.clone().expect("hover card for marker 1");
    assert_eq!(card.kind, MarkerCardKind::Hover);

    let mut builder = SceneBuilder::new();
    let count = build_markers(&mut builder, &frame, &markers, PLOT, &theme);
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
        let color = theme.series_palette[usize::from(bubble.color_index)];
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

    let card_color = theme.series_palette[usize::from(card.color_index)];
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
    let count = build_markers(&mut builder, &frame, &[], PLOT, &Theme::dark());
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
    build_markers(&mut hover_builder, &hover_frame, &markers, PLOT, &theme);
    let hover_scene = hover_builder.finish();
    let mut active_builder = SceneBuilder::new();
    build_markers(&mut active_builder, &active_frame, &markers, PLOT, &theme);
    let active_scene = active_builder.finish();

    let border_color = theme.series_palette[usize::from(active_card.color_index)];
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
fn unknown_marker_id_or_invalid_palette_index_is_skipped_without_panic() {
    let markers = markers();
    let theme = Theme::dark();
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
    let count = build_markers(&mut builder, &frame, &markers[1..], PLOT, &theme);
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
