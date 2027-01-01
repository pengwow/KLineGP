#![cfg(feature = "gpui-test-support")]
//! Task 3：GPUI 事件标记 2.0 多 pane 渲染/命中/布局清理接线与统计 API。

use std::sync::{Arc, Mutex};

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};
use klinegp_core::{
    Bar, ChartLayout, ChartMarker, Layer, MARKER_BUBBLE_HEIGHT, MARKER_BUBBLE_RADIUS,
    MARKER_DOT_DIAMETER, MARKER_FLAG_HEIGHT, MARKER_FLAG_RADIUS, MARKER_LEADER_WIDTH, MarkerAnchor,
    MarkerDetail, MarkerId, MarkerLayoutStats, MarkerShape, MarkerSide, MarkerStyle, OverlayColor,
    PaneId, Period, Prim, Rect, Scene, Series, SymbolId, TOOLTIP_CORNER_RADIUS, Theme,
    default_analysis_indicators,
};
use klinegp_gpui::{ChartConfig, ChartEvent, KLineChartView};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let open = 1200.0 + (i % 17) as f64 * 0.4 + i as f64 * 0.02;
            let close = open + if i.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + i as i64 * STEP_MS,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1000.0 + i as f64,
            }
        })
        .collect();
    Series::from_closed(SymbolId("MARKER-MULTI-PANE".to_owned()), Period::Min1, bars)
        .expect("valid deterministic series")
}

fn two_pane_config() -> ChartConfig {
    let mut layout = ChartLayout::analysis_default();
    layout.panes.truncate(2);
    let indicators = default_analysis_indicators()
        .into_iter()
        .filter(|binding| binding.pane == PaneId(0) || binding.pane == PaneId(1))
        .collect();
    ChartConfig {
        layout,
        indicators,
        ..ChartConfig::default()
    }
}

fn ts(index: usize) -> f64 {
    (BASE_TS + index as i64 * STEP_MS) as f64
}

fn anchor_bar(index: usize, side: MarkerSide) -> MarkerAnchor {
    MarkerAnchor::Bar {
        time_ms: ts(index),
        side,
    }
}

fn anchor_point(index: usize, price: f64, side: MarkerSide) -> MarkerAnchor {
    MarkerAnchor::Point {
        time_ms: ts(index),
        price,
        side,
    }
}

fn detail(label: &str) -> MarkerDetail {
    MarkerDetail {
        title: Some(format!("{label} 标题")),
        summary: Some(format!("{label} 摘要")),
        lines: vec![format!("{label} 详情一"), format!("{label} 详情二")],
    }
}

#[allow(clippy::too_many_arguments)]
fn styled_marker(
    id: u64,
    pane: PaneId,
    anchor: MarkerAnchor,
    shape: MarkerShape,
    label: &str,
    with_detail: bool,
) -> ChartMarker {
    let marker = ChartMarker::new(MarkerId(id), anchor, label)
        .expect("valid marker")
        .with_pane(pane)
        .with_style(MarkerStyle {
            color: OverlayColor::Palette((id % 8) as u8),
            shape,
        });
    if with_detail {
        marker.with_detail(detail(label))
    } else {
        marker
    }
}

fn bar_marker(
    id: u64,
    pane: PaneId,
    index: usize,
    side: MarkerSide,
    shape: MarkerShape,
    label: &str,
    with_detail: bool,
) -> ChartMarker {
    styled_marker(id, pane, anchor_bar(index, side), shape, label, with_detail)
}

#[allow(clippy::too_many_arguments)]
fn point_marker(
    id: u64,
    pane: PaneId,
    index: usize,
    price: f64,
    side: MarkerSide,
    shape: MarkerShape,
    label: &str,
    with_detail: bool,
) -> ChartMarker {
    styled_marker(
        id,
        pane,
        anchor_point(index, price, side),
        shape,
        label,
        with_detail,
    )
}

/// 两个 pane 各放 Bubble/Flag/Dot 三个带 detail 的标记（点锚点用成交量 pane 的中间价位）。
fn six_pane_markers() -> Vec<ChartMarker> {
    vec![
        bar_marker(
            1,
            PaneId(0),
            50,
            MarkerSide::Above,
            MarkerShape::Bubble,
            "主图气泡",
            true,
        ),
        bar_marker(
            2,
            PaneId(0),
            62,
            MarkerSide::Above,
            MarkerShape::Flag,
            "主图旗标",
            true,
        ),
        bar_marker(
            3,
            PaneId(0),
            74,
            MarkerSide::Above,
            MarkerShape::Dot,
            "主图圆点",
            true,
        ),
        point_marker(
            4,
            PaneId(1),
            50,
            1040.0,
            MarkerSide::Above,
            MarkerShape::Bubble,
            "副图气泡",
            true,
        ),
        point_marker(
            5,
            PaneId(1),
            62,
            1040.0,
            MarkerSide::Below,
            MarkerShape::Flag,
            "副图旗标",
            true,
        ),
        point_marker(
            6,
            PaneId(1),
            74,
            1040.0,
            MarkerSide::Above,
            MarkerShape::Dot,
            "副图圆点",
            true,
        ),
    ]
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn scene(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Arc<Scene> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.scene_for_tests().expect("scene cached after draw")
        })
    })
}

fn read<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn replace_markers(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    markers: Vec<ChartMarker>,
) {
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(markers, cx).expect("valid markers");
        });
    });
}

type EventLog = Arc<Mutex<Vec<ChartEvent>>>;

fn subscribe(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> EventLog {
    let log: EventLog = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    cx.update(|_, cx| {
        view.update(cx, |view, _| {
            let _ = view.subscribe_chart_events(move |event| {
                sink.lock().expect("event log").push(event.clone());
            });
        });
    });
    log
}

fn take_events(log: &EventLog) -> Vec<ChartEvent> {
    std::mem::take(&mut *log.lock().expect("event log"))
}

fn only_marker_events(events: Vec<ChartEvent>) -> Vec<ChartEvent> {
    events
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                ChartEvent::MarkersChanged { .. } | ChartEvent::MarkerInteractionChanged { .. }
            )
        })
        .collect()
}

fn move_to(cx: &mut VisualTestContext, x: f64, y: f64) {
    cx.simulate_mouse_move(point(px(x as f32), px(y as f32)), None, Modifiers::none());
    draw(cx);
}

fn click_at(cx: &mut VisualTestContext, x: f64, y: f64) {
    move_to(cx, x, y);
    cx.simulate_mouse_down(
        point(px(x as f32), px(y as f32)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(cx);
    cx.simulate_mouse_up(
        point(px(x as f32), px(y as f32)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(cx);
}

#[derive(Clone, Copy, Debug)]
struct MarkerQuad {
    rect: Rect,
    corner_radius: f64,
}

fn marker_quads_clipped_to(scene: &Scene, plot: Rect) -> Vec<MarkerQuad> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Marker)
        .filter_map(|item| {
            let clip = item.clip?;
            if scene.clip_rect(clip) != Some(plot) {
                return None;
            }
            match &item.prim {
                Prim::Quad {
                    rect,
                    corner_radius,
                    ..
                } => Some(MarkerQuad {
                    rect: *rect,
                    corner_radius: *corner_radius,
                }),
                _ => None,
            }
        })
        .collect()
}

fn marker_texts_in_plot(scene: &Scene, plot: Rect) -> Vec<String> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Marker)
        .filter_map(|item| {
            let clip = item.clip?;
            if scene.clip_rect(clip) != Some(plot) {
                return None;
            }
            match &item.prim {
                Prim::Text { text, .. } => Some(text.to_string()),
                _ => None,
            }
        })
        .collect()
}

fn leader_lines_in_plot(scene: &Scene, plot: Rect) -> usize {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Overlay)
        .filter(|item| {
            let Some(clip) = item.clip else {
                return false;
            };
            if scene.clip_rect(clip) != Some(plot) {
                return false;
            }
            matches!(&item.prim, Prim::Line { width, .. } if (width - MARKER_LEADER_WIDTH).abs() < 1e-9)
        })
        .count()
}

fn marker_text_pos(scene: &Scene, label: &str) -> (f64, f64) {
    scene
        .prims
        .iter()
        .find_map(|item| match (&item.prim, item.layer) {
            (Prim::Text { text, pos, .. }, Layer::Marker) if text.as_str() == label => {
                Some((pos.x, pos.y))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no marker text {label:?}"))
}

fn marker_quad_rect(scene: &Scene, label: &str, corner_radius: f64) -> Rect {
    let (cx, cy) = marker_text_pos(scene, label);
    scene
        .prims
        .iter()
        .find_map(|item| match (&item.prim, item.layer) {
            (
                Prim::Quad {
                    rect,
                    corner_radius: radius,
                    ..
                },
                Layer::Marker,
            ) if (radius - corner_radius).abs() < 1e-9
                && cx >= rect.left()
                && cx <= rect.right()
                && cy >= rect.top()
                && cy <= rect.bottom() =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no marker quad for {label:?}"))
}

fn only_dot_rect_in_plot(scene: &Scene, plot: Rect) -> Rect {
    let mut dots = scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Marker)
        .filter_map(|item| {
            let clip = item.clip?;
            if scene.clip_rect(clip) != Some(plot) {
                return None;
            }
            match &item.prim {
                Prim::Quad {
                    rect,
                    corner_radius,
                    ..
                } if (corner_radius - MARKER_DOT_DIAMETER / 2.0).abs() < 1e-9 => Some(*rect),
                _ => None,
            }
        });
    let first = dots.next().expect("dot marker quad in plot");
    assert!(dots.next().is_none(), "expected exactly one dot marker");
    first
}

fn tooltip_texts(scene: &Scene) -> Vec<String> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Tooltip)
        .filter_map(|item| match &item.prim {
            Prim::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

fn ohlc_tooltip_visible(scene: &Scene) -> bool {
    tooltip_texts(scene)
        .iter()
        .any(|text| text.starts_with("O "))
}

fn marker_card_title_visible(scene: &Scene, title: &str) -> bool {
    tooltip_texts(scene).iter().any(|text| text == title)
}

fn marker_card_rect(scene: &Scene, title: &str) -> Option<Rect> {
    let title_pos = scene
        .prims
        .iter()
        .find_map(|item| match (&item.prim, item.layer) {
            (Prim::Text { text, pos, .. }, Layer::Tooltip) if text.as_str() == title => Some(*pos),
            _ => None,
        })?;
    let contains = |rect: &Rect, point: klinegp_core::Point| {
        point.x >= rect.left()
            && point.x <= rect.right()
            && point.y >= rect.top()
            && point.y <= rect.bottom()
    };
    scene
        .prims
        .iter()
        .find_map(|item| match (&item.prim, item.layer) {
            (
                Prim::Quad {
                    rect,
                    corner_radius,
                    ..
                },
                Layer::Tooltip,
            ) if (corner_radius - TOOLTIP_CORNER_RADIUS).abs() < 1e-9
                && contains(rect, title_pos) =>
            {
                Some(*rect)
            }
            _ => None,
        })
}

fn assert_rect_inside(rect: Rect, outer: Rect, what: &str) {
    assert!(
        rect.left() >= outer.left()
            && rect.right() <= outer.right()
            && rect.top() >= outer.top()
            && rect.bottom() <= outer.bottom(),
        "{what} {rect:?} must stay inside {outer:?}"
    );
}

#[gpui::test]
fn multi_pane_markers_render_and_hit_in_their_own_pane(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(80), two_pane_config(), Theme::dark(), cx)
    });
    draw(cx);
    replace_markers(cx, &view, six_pane_markers());
    draw(cx);

    let solved = read(cx, &view, |view| {
        view.solved_layout().expect("solved layout after draw")
    });
    assert_eq!(solved.panes.len(), 2, "test view must have two panes");
    let main_plot = solved.panes[0].plot;
    let sub_plot = solved.panes[1].plot;
    let current = scene(cx, &view);

    // 每个 pane 各一个 Bubble/Flag/Dot，且全部裁剪到所属 pane 的 plot。
    for (name, plot) in [("主图", main_plot), ("副图", sub_plot)] {
        let quads = marker_quads_clipped_to(&current, plot);
        assert_eq!(
            quads.len(),
            3,
            "{name}: one quad per marker shape in its own pane: {quads:?}"
        );
        let bubbles: Vec<&MarkerQuad> = quads
            .iter()
            .filter(|quad| (quad.corner_radius - MARKER_BUBBLE_RADIUS).abs() < 1e-9)
            .collect();
        assert_eq!(bubbles.len(), 1, "{name}: one bubble");
        assert!((bubbles[0].rect.height - MARKER_BUBBLE_HEIGHT).abs() < 1e-9);
        let flags: Vec<&MarkerQuad> = quads
            .iter()
            .filter(|quad| (quad.corner_radius - MARKER_FLAG_RADIUS).abs() < 1e-9)
            .collect();
        assert_eq!(flags.len(), 1, "{name}: one flag");
        assert!((flags[0].rect.height - MARKER_FLAG_HEIGHT).abs() < 1e-9);
        let dots: Vec<&MarkerQuad> = quads
            .iter()
            .filter(|quad| (quad.corner_radius - MARKER_DOT_DIAMETER / 2.0).abs() < 1e-9)
            .collect();
        assert_eq!(dots.len(), 1, "{name}: one dot");
        assert!((dots[0].rect.width - MARKER_DOT_DIAMETER).abs() < 1e-9);
        assert!((dots[0].rect.height - MARKER_DOT_DIAMETER).abs() < 1e-9);
        let mut texts = marker_texts_in_plot(&current, plot);
        texts.sort();
        assert_eq!(
            texts,
            if name == "主图" {
                vec!["主图旗标".to_owned(), "主图气泡".to_owned()]
            } else {
                vec!["副图旗标".to_owned(), "副图气泡".to_owned()]
            },
            "{name}: only Bubble/Flag draw text, and only in their own pane"
        );
        assert_eq!(
            leader_lines_in_plot(&current, plot),
            2,
            "{name}: bubble and flag leaders are clipped to their pane plot"
        );
    }
    // 所有 Marker 层图元都带所属 pane 的 clip。
    for item in current
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Marker)
    {
        let clip = item.clip.expect("marker prims are clipped");
        let clip_rect = current.clip_rect(clip).expect("valid clip reference");
        assert!(
            clip_rect == main_plot || clip_rect == sub_plot,
            "marker prim must clip to one of the visible pane plots: {clip_rect:?}"
        );
    }

    // 主图悬停：只命中 pane 0 的 Bubble，卡片在主图 plot 内。
    let (main_x, main_y) = marker_text_pos(&current, "主图气泡");
    move_to(cx, main_x, main_y);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(1)),
        "hovering the main-pane bubble hits pane 0 marker"
    );
    let main_hover = scene(cx, &view);
    assert!(marker_card_title_visible(&main_hover, "主图气泡 标题"));
    assert!(!ohlc_tooltip_visible(&main_hover));
    let card = marker_card_rect(&main_hover, "主图气泡 标题").expect("main hover card");
    assert_rect_inside(card, main_plot, "main hover card");

    // 移动副图标记中心：命中 pane 1 的 Flag（id 5），不误命中主图标记。
    let (sub_x, sub_y) = marker_text_pos(&current, "副图旗标");
    move_to(cx, sub_x, sub_y);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(5)),
        "hovering the sub-pane flag hits pane 1 marker only"
    );
    let sub_hover = scene(cx, &view);
    assert!(marker_card_title_visible(&sub_hover, "副图旗标 标题"));
    assert!(!marker_card_title_visible(&sub_hover, "主图气泡 标题"));
    assert!(!ohlc_tooltip_visible(&sub_hover));
    let card = marker_card_rect(&sub_hover, "副图旗标 标题").expect("sub hover card");
    assert_rect_inside(card, sub_plot, "sub hover card");

    // 左键固定副图标记：展开完整详情，仍只命中 pane 1。
    click_at(cx, sub_x, sub_y);
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        Some(MarkerId(5))
    );
    assert_eq!(read(cx, &view, |view| view.hovered_marker()), None);
    assert_ne!(
        read(cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    let pinned = scene(cx, &view);
    for line in [
        "副图旗标 标题",
        "副图旗标 摘要",
        "副图旗标 详情一",
        "副图旗标 详情二",
    ] {
        assert!(
            tooltip_texts(&pinned).iter().any(|text| text == line),
            "active card must contain {line:?}: {:?}",
            tooltip_texts(&pinned)
        );
    }
    assert!(!marker_card_title_visible(&pinned, "主图气泡 标题"));
    assert!(!ohlc_tooltip_visible(&pinned));
    let card = marker_card_rect(&pinned, "副图旗标 标题").expect("sub active card");
    assert_rect_inside(card, sub_plot, "sub active card");

    // 关闭固定后，主图标记仍可独立命中。
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.dismiss_marker_detail(cx));
        });
    });
    draw(cx);
    click_at(cx, main_x, main_y);
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        Some(MarkerId(1)),
        "main-pane marker remains interactive after sub-pane interaction"
    );
}

#[gpui::test]
fn marker_layout_stats_tracks_scene_build_and_replacement(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(80), two_pane_config(), Theme::dark(), cx)
    });
    assert_eq!(
        read(cx, &view, |view| view.marker_layout_stats()),
        MarkerLayoutStats::default(),
        "no scene cache before the first prepaint => default stats"
    );
    draw(cx);
    assert_eq!(
        read(cx, &view, |view| view.marker_layout_stats()),
        MarkerLayoutStats::default(),
        "empty marker host yields zero stats"
    );

    replace_markers(cx, &view, six_pane_markers());
    draw(cx);
    let stats = read(cx, &view, |view| view.marker_layout_stats());
    assert_eq!(stats.total, 6, "all host markers counted: {stats:?}");
    assert_eq!(
        stats.placed, 6,
        "markers across both panes placed: {stats:?}"
    );
    assert_eq!(stats.skipped, 0, "{stats:?}");
    assert_eq!(stats.bubbles, 2, "{stats:?}");
    assert_eq!(stats.flags, 2, "{stats:?}");
    assert_eq!(stats.dots, 2, "{stats:?}");
    assert_eq!(stats.skipped_unknown_pane, 0, "{stats:?}");
    assert_eq!(stats.total, stats.placed + stats.skipped);
    assert_eq!(stats.placed, stats.bubbles + stats.flags + stats.dots);
    assert_eq!(
        stats.skipped,
        stats.skipped_unknown_pane
            + stats.skipped_missing_bar
            + stats.skipped_non_finite_anchor
            + stats.skipped_outside_plot
            + stats.skipped_too_wide
            + stats.skipped_no_slot
    );

    // 未知 pane 标记：统计归入 skipped_unknown_pane，不影响既有缓存直到下一次 prepaint。
    let unknown = vec![bar_marker(
        9,
        PaneId(42),
        62,
        MarkerSide::Above,
        MarkerShape::Flag,
        "未知窗格",
        true,
    )];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(unknown, cx).expect("valid markers");
            assert_eq!(
                view.marker_layout_stats(),
                stats,
                "replace_markers alone must not reset or update the previous successful build's stats before prepaint"
            );
        });
    });
    draw(cx);
    let unknown_stats = read(cx, &view, |view| view.marker_layout_stats());
    assert_eq!(unknown_stats.total, 1, "{unknown_stats:?}");
    assert_eq!(unknown_stats.placed, 0, "{unknown_stats:?}");
    assert_eq!(unknown_stats.skipped, 1, "{unknown_stats:?}");
    assert_eq!(unknown_stats.skipped_unknown_pane, 1, "{unknown_stats:?}");
    assert_eq!(
        unknown_stats.bubbles + unknown_stats.flags + unknown_stats.dots,
        0,
        "{unknown_stats:?}"
    );
    assert_eq!(
        unknown_stats.total,
        unknown_stats.placed + unknown_stats.skipped
    );

    // 视口变化本身不重置统计；下一次成功 prepaint 才反映新的布局结果。
    let edge_markers = vec![
        bar_marker(
            10,
            PaneId(0),
            78,
            MarkerSide::Above,
            MarkerShape::Bubble,
            "主图边缘",
            false,
        ),
        point_marker(
            11,
            PaneId(1),
            78,
            1040.0,
            MarkerSide::Above,
            MarkerShape::Flag,
            "副图边缘",
            false,
        ),
    ];
    replace_markers(cx, &view, edge_markers);
    draw(cx);
    let before_zoom = read(cx, &view, |view| view.marker_layout_stats());
    assert_eq!(before_zoom.total, 2, "{before_zoom:?}");
    assert_eq!(before_zoom.placed, 2, "{before_zoom:?}");
    assert_eq!(before_zoom.skipped, 0, "{before_zoom:?}");
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.zoom_at_data_index(PaneId(0), 8.0, 60.0, cx));
            assert_eq!(
                view.marker_layout_stats(),
                before_zoom,
                "viewport changes alone must not reset or update stats before prepaint"
            );
        });
    });
    draw(cx);
    let after_zoom = read(cx, &view, |view| view.marker_layout_stats());
    assert_eq!(after_zoom.total, 2, "{after_zoom:?}");
    assert_eq!(after_zoom.total, after_zoom.placed + after_zoom.skipped);
    assert!(
        after_zoom.placed < 2,
        "zooming to bar 60 pushes the edge markers out of view: {after_zoom:?}"
    );
    assert_eq!(
        after_zoom.skipped_outside_plot, after_zoom.skipped,
        "offscreen markers are classified as outside_plot: {after_zoom:?}"
    );

    // 清空标记：清空本身不重置缓存，下一次 prepaint 后统计归零。
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.clear_markers(cx));
            assert_eq!(
                view.marker_layout_stats(),
                after_zoom,
                "clear_markers alone must not reset stats before prepaint"
            );
        });
    });
    draw(cx);
    assert_eq!(
        read(cx, &view, |view| view.marker_layout_stats()),
        MarkerLayoutStats::default(),
        "cleared markers yield zero stats after the next prepaint"
    );
}

#[gpui::test]
fn maximized_other_pane_skips_markers_and_prunes_active(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(80), two_pane_config(), Theme::dark(), cx)
    });
    draw(cx);
    replace_markers(
        cx,
        &view,
        vec![
            bar_marker(
                1,
                PaneId(0),
                62,
                MarkerSide::Above,
                MarkerShape::Bubble,
                "主图标记",
                true,
            ),
            point_marker(
                2,
                PaneId(1),
                62,
                1040.0,
                MarkerSide::Below,
                MarkerShape::Flag,
                "副图标记",
                true,
            ),
        ],
    );
    draw(cx);
    let initial = scene(cx, &view);
    let (main_x, main_y) = marker_text_pos(&initial, "主图标记");
    let log = subscribe(cx, &view);
    click_at(cx, main_x, main_y);
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        Some(MarkerId(1)),
        "main-pane marker pinned before maximizing"
    );
    let _ = take_events(&log);
    assert_eq!(read(cx, &view, |view| view.marker_layout_stats()).placed, 2);

    // 最大化另一个 pane：主图标记不再进入生效布局，active/hover 被清理且只发一次交互事件。
    assert!(cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(1)), cx))
    }));
    draw(cx);
    assert_eq!(read(cx, &view, |view| view.active_marker()), None);
    assert_eq!(read(cx, &view, |view| view.hovered_marker()), None);
    let events = only_marker_events(take_events(&log));
    assert_eq!(
        events,
        vec![ChartEvent::MarkerInteractionChanged {
            hovered_marker: None,
            active_marker: None,
        }],
        "maximize clears active/hover with exactly one interaction event"
    );
    let maximized = scene(cx, &view);
    assert_eq!(
        marker_texts_in_plot(
            &maximized,
            read(cx, &view, |view| view
                .solved_layout()
                .expect("solved")
                .panes[0]
                .plot)
        ),
        vec!["副图标记".to_owned()],
        "only the maximized pane's marker is drawn"
    );
    let maximized_stats = read(cx, &view, |view| view.marker_layout_stats());
    assert_eq!(maximized_stats.total, 2, "{maximized_stats:?}");
    assert_eq!(maximized_stats.placed, 1, "{maximized_stats:?}");
    assert_eq!(maximized_stats.skipped, 1, "{maximized_stats:?}");
    assert_eq!(
        maximized_stats.skipped_unknown_pane, 1,
        "main-pane marker is skipped as unknown pane while pane 1 is maximized: {maximized_stats:?}"
    );

    // 恢复完整布局：两个 pane 的标记重新布局并可按布局命中。
    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.set_pane_maximized(None, cx)) }));
    draw(cx);
    assert!(
        only_marker_events(take_events(&log)).is_empty(),
        "restoring layout does not revive cleared interaction state"
    );
    let restored_stats = read(cx, &view, |view| view.marker_layout_stats());
    assert_eq!(restored_stats.total, 2, "{restored_stats:?}");
    assert_eq!(restored_stats.placed, 2, "{restored_stats:?}");
    assert_eq!(restored_stats.skipped, 0, "{restored_stats:?}");
    let restored = scene(cx, &view);
    let restored_texts = marker_texts_in_plot(
        &restored,
        read(cx, &view, |view| {
            view.solved_layout().expect("solved").panes[0].plot
        }),
    );
    assert!(
        restored_texts.contains(&"主图标记".to_owned()),
        "{restored_texts:?}"
    );
    let (restored_main_x, restored_main_y) = marker_text_pos(&restored, "主图标记");
    move_to(cx, restored_main_x, restored_main_y);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(1)),
        "restored main-pane marker is hoverable again"
    );
    let _ = take_events(&log);

    // hover 路径同样在最大化时只发一次交互事件。
    assert!(cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(1)), cx))
    }));
    draw(cx);
    assert_eq!(read(cx, &view, |view| view.hovered_marker()), None);
    let events = only_marker_events(take_events(&log));
    assert_eq!(
        events,
        vec![ChartEvent::MarkerInteractionChanged {
            hovered_marker: None,
            active_marker: None,
        }],
        "maximize clears hover with exactly one interaction event"
    );
}

#[gpui::test]
fn dot_and_flag_hit_uses_final_layout_rect(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(80), two_pane_config(), Theme::dark(), cx)
    });
    draw(cx);
    replace_markers(
        cx,
        &view,
        vec![
            bar_marker(
                1,
                PaneId(0),
                50,
                MarkerSide::Above,
                MarkerShape::Dot,
                "可交互圆点",
                true,
            ),
            bar_marker(
                2,
                PaneId(0),
                66,
                MarkerSide::Above,
                MarkerShape::Flag,
                "可交互旗标",
                true,
            ),
            point_marker(
                3,
                PaneId(1),
                50,
                1040.0,
                MarkerSide::Above,
                MarkerShape::Dot,
                "不可交互圆点",
                false,
            ),
            point_marker(
                4,
                PaneId(1),
                66,
                1040.0,
                MarkerSide::Below,
                MarkerShape::Flag,
                "不可交互旗标",
                false,
            ),
        ],
    );
    draw(cx);
    let solved = read(cx, &view, |view| {
        view.solved_layout().expect("solved layout after draw")
    });
    let main_plot = solved.panes[0].plot;
    let sub_plot = solved.panes[1].plot;
    let current = scene(cx, &view);

    // Dot：命中矩形就是最终布局的 8×8 包围盒，没有任何额外容差。
    let dot_rect = only_dot_rect_in_plot(&current, main_plot);
    assert!((dot_rect.width - MARKER_DOT_DIAMETER).abs() < 1e-9);
    assert!((dot_rect.height - MARKER_DOT_DIAMETER).abs() < 1e-9);
    let dot_cx = dot_rect.left() + dot_rect.width / 2.0;
    let dot_cy = dot_rect.top() + dot_rect.height / 2.0;
    move_to(cx, dot_cx, dot_cy);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(1))
    );
    move_to(cx, dot_rect.right() + 0.5, dot_cy);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        None,
        "Dot hover has no tolerance beyond its final 8px bbox"
    );
    move_to(cx, dot_cx, dot_rect.top() - 0.5);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        None,
        "Dot hover has no tolerance above its final bbox"
    );
    move_to(cx, dot_rect.left() + 0.1, dot_rect.top() + 0.1);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(1)),
        "points inside the Dot bbox hit"
    );
    click_at(cx, dot_rect.left() + 0.1, dot_rect.top() + 0.1);
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.dismiss_marker_detail(cx));
        });
    });
    draw(cx);
    click_at(cx, dot_rect.right() + 0.5, dot_cy);
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        None,
        "clicking just outside the Dot bbox does not activate"
    );

    // Flag：命中矩形就是最终布局的 18px 标签矩形，无额外容差。
    let flag_rect = marker_quad_rect(&current, "可交互旗标", MARKER_FLAG_RADIUS);
    assert!((flag_rect.height - MARKER_FLAG_HEIGHT).abs() < 1e-9);
    let flag_cx = flag_rect.left() + flag_rect.width / 2.0;
    let flag_cy = flag_rect.top() + flag_rect.height / 2.0;
    move_to(cx, flag_cx, flag_cy);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(2))
    );
    move_to(cx, flag_rect.right() + 0.5, flag_cy);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        None,
        "Flag hover has no tolerance beyond its final rect"
    );
    move_to(cx, flag_cx, flag_rect.top() - 0.5);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        None,
        "Flag hover has no tolerance above its final rect"
    );
    move_to(cx, flag_rect.left() + 0.25, flag_rect.top() + 0.25);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(2)),
        "points inside the Flag rect hit"
    );
    click_at(cx, flag_rect.left() + 0.25, flag_rect.top() + 0.25);
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        Some(MarkerId(2))
    );
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.dismiss_marker_detail(cx));
        });
    });
    draw(cx);
    click_at(cx, flag_rect.right() + 0.5, flag_cy);
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        None,
        "clicking just outside the Flag rect does not activate"
    );

    // 无 detail 的 Dot/Flag：绘制但不可悬停/点击，也不产生详情卡。
    let no_detail_dot = only_dot_rect_in_plot(&current, sub_plot);
    let nd_dot_cx = no_detail_dot.left() + no_detail_dot.width / 2.0;
    let nd_dot_cy = no_detail_dot.top() + no_detail_dot.height / 2.0;
    move_to(cx, nd_dot_cx, nd_dot_cy);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        None,
        "Dot without detail is not hoverable"
    );
    let no_detail_scene = scene(cx, &view);
    assert!(
        tooltip_texts(&no_detail_scene)
            .iter()
            .all(|text| !text.contains("不可交互圆点"))
    );
    click_at(cx, nd_dot_cx, nd_dot_cy);
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        None,
        "Dot without detail is not clickable"
    );
    let (nd_flag_x, nd_flag_y) = marker_text_pos(&current, "不可交互旗标");
    move_to(cx, nd_flag_x, nd_flag_y);
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        None,
        "Flag without detail is not hoverable"
    );
    click_at(cx, nd_flag_x, nd_flag_y);
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        None,
        "Flag without detail is not clickable"
    );
    let no_detail_scene = scene(cx, &view);
    assert!(!marker_card_title_visible(
        &no_detail_scene,
        "不可交互旗标 标题"
    ));
}
