#![cfg(feature = "gpui-test-support")]
//! P35 文本标注与标签 GPUI 集成：工具栏入口、单击创建、主题场景图元、运行时改文与 JSON。

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::input::Interaction;
use klinegp_core::{
    Bar, DataPoint, Layer, OVERLAY_HANDLE_RADIUS, OVERLAY_TEXT_FONT_SIZE, Overlay, OverlayId,
    OverlayKind, Period, Prim, Series, SymbolId, Theme,
};
use klinegp_gpui::{ChartConfig, KLineChartView, OverlayToolbarAction};

const SYMBOL: &str = "P35-TEXT";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;
const TEXT_KINDS: [OverlayKind; 2] = [OverlayKind::SimpleAnnotation, OverlayKind::SimpleTag];

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let wave = (i % 17) as f64 * 0.75;
            let drift = i as f64 * 0.02;
            let open = 1200.0 + wave + drift;
            let close = open + if i.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + i as i64 * STEP,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1000.0 + i as f64,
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

fn window_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    x: f64,
    y: f64,
) -> Point<Pixels> {
    let origin_y = cx.update(|_, cx| {
        view.read_with(cx, |view, _| match view.overlay_toolbar_layout() {
            Some(layout) => layout.rect.bottom(),
            None => 0.0,
        })
    });
    screen_point(x, origin_y + y)
}

fn solved(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> klinegp_core::SolvedLayout {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout()
                .expect("a draw must have cached a solved layout")
        })
    })
}

fn interaction(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Interaction {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.interaction()))
}

fn overlays(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<Overlay> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.overlays().to_vec()))
}

fn selected(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<OverlayId> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay()))
}

fn active_tool(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<OverlayKind> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.active_overlay_tool()))
}

fn handle_rects(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Vec<klinegp_gpui::OverlayHandleRect> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.overlay_handle_rects()))
}

fn toolbar_button(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    action: OverlayToolbarAction,
) -> klinegp_gpui::OverlayToolbarButtonLayout {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout()
                .expect("toolbar layout")
                .buttons
                .into_iter()
                .find(|button| button.action == action)
                .unwrap_or_else(|| panic!("missing toolbar button for {action:?}"))
        })
    })
}

fn overlay_text_prims(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Vec<(String, f64, klinegp_core::Color)> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let scene = view.scene_for_tests().expect("scene cached after draw");
            scene
                .prims
                .iter()
                .filter(|item| item.layer == Layer::Overlay)
                .filter_map(|item| match &item.prim {
                    Prim::Text {
                        text, size, color, ..
                    } => Some((text.to_string(), *size, *color)),
                    _ => None,
                })
                .collect()
        })
    })
}

fn overlay_text_quad_count(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> usize {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let scene = view.scene_for_tests().expect("scene cached after draw");
            scene
                .prims
                .iter()
                .filter(|item| {
                    item.layer == Layer::Overlay
                        && matches!(item.prim, Prim::Quad { corner_radius, .. } if (corner_radius - OVERLAY_HANDLE_RADIUS).abs() > 1e-9)
                })
                .count()
        })
    })
}

#[gpui::test]
fn text_toolbar_buttons_create_default_placeholders_and_edit_live_text(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(160), config, Theme::dark(), cx)
    });
    draw(cx);
    let layout = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout().expect("toolbar layout")
        })
    });
    let position = |action| {
        layout
            .buttons
            .iter()
            .position(|button| button.action == action)
            .expect("toolbar action present")
    };
    let annotation_index = position(OverlayToolbarAction::Tool(OverlayKind::SimpleAnnotation));
    let tag_index = position(OverlayToolbarAction::Tool(OverlayKind::SimpleTag));
    let delete_index = position(OverlayToolbarAction::DeleteSelected);
    assert_eq!(annotation_index + 1, tag_index, "annotation then tag");
    assert_eq!(tag_index + 1, delete_index, "text tools precede delete");
    assert_eq!(
        toolbar_button(
            cx,
            &view,
            OverlayToolbarAction::Tool(OverlayKind::SimpleAnnotation)
        )
        .label,
        "标注"
    );
    assert_eq!(
        toolbar_button(
            cx,
            &view,
            OverlayToolbarAction::Tool(OverlayKind::SimpleTag)
        )
        .label,
        "标签"
    );

    let plot = solved(cx, &view).panes[0].plot;
    for (index, kind) in TEXT_KINDS.into_iter().enumerate() {
        let button = toolbar_button(cx, &view, OverlayToolbarAction::Tool(kind));
        assert!(button.enabled && !button.active);
        click_point(cx, rect_center(button.rect));
        draw(cx);
        assert_eq!(active_tool(cx, &view), Some(kind));
        assert!(toolbar_button(cx, &view, OverlayToolbarAction::Tool(kind)).active);
        let at = window_point(
            cx,
            &view,
            plot.left() + plot.width * (0.24 + index as f64 * 0.18),
            plot.top() + plot.height * (0.36 + index as f64 * 0.12),
        );
        click_point(cx, at);
        let created = overlays(cx, &view);
        assert_eq!(
            created.len(),
            1,
            "{kind:?} one click creates one overlay after previous cleanup"
        );
        let id = created.last().expect("created overlay").id;
        assert_eq!(created.last().expect("created overlay").kind, kind);
        assert_eq!(
            created.last().expect("created overlay").text.as_deref(),
            Some("Text")
        );
        assert_eq!(created.last().expect("created overlay").anchors.len(), 1);
        assert_eq!(selected(cx, &view), Some(id));
        assert_eq!(active_tool(cx, &view), None, "{kind:?} is one-shot");
        assert!(!matches!(
            interaction(cx, &view),
            Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
        ));
        let handles = handle_rects(cx, &view);
        assert_eq!(handles.len(), 1, "{kind:?} keeps its single anchor handle");
        assert_eq!(handles[0].overlay_id, id);
        match kind {
            OverlayKind::SimpleAnnotation => assert_eq!(overlay_text_quad_count(cx, &view), 1),
            OverlayKind::SimpleTag => assert_eq!(overlay_text_quad_count(cx, &view), 2),
            _ => unreachable!(),
        }
        let texts = overlay_text_prims(cx, &view);
        assert_eq!(texts.len(), 1);
        assert_eq!(texts[0].0, "Text");
        assert_eq!(texts[0].1, OVERLAY_TEXT_FONT_SIZE);
        if kind == OverlayKind::SimpleAnnotation {
            assert_eq!(texts[0].2, Theme::dark().series_palette[0]);
        } else {
            assert_eq!(texts[0].2, Theme::dark().bg);
        }

        let custom = if kind == OverlayKind::SimpleAnnotation {
            "盘前高点 A1"
        } else {
            "突破 / 压力"
        };
        assert!(view.update(cx, |view, cx| view.set_overlay_text(id, custom, cx)));
        draw(cx);
        let edited = overlays(cx, &view);
        assert_eq!(edited.last().expect("edited").text.as_deref(), Some(custom));
        assert_eq!(
            edited.last().expect("edited").anchors,
            created.last().expect("created").anchors
        );
        assert_eq!(
            selected(cx, &view),
            Some(id),
            "editing text keeps selection"
        );
        assert!(!matches!(
            interaction(cx, &view),
            Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
        ));
        assert_eq!(overlay_text_prims(cx, &view)[0].0, custom);
        assert_eq!(overlay_text_prims(cx, &view)[0].1, OVERLAY_TEXT_FONT_SIZE);
        assert_eq!(handle_rects(cx, &view).len(), 1);
        assert!(
            !view.update(cx, |view, cx| view.set_overlay_text(id, custom, cx)),
            "same text no-op"
        );
        let before_invalid = overlays(cx, &view);
        assert!(!view.update(cx, |view, cx| view.set_overlay_text(
            id,
            "first\nsecond",
            cx
        )));
        assert_eq!(
            overlays(cx, &view),
            before_invalid,
            "multiline edit is rejected"
        );
        assert!(view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::SimpleTag), cx)
        }));
        assert_eq!(active_tool(cx, &view), Some(OverlayKind::SimpleTag));
        let while_tool = if kind == OverlayKind::SimpleAnnotation {
            "盘前补充"
        } else {
            "压力补充"
        };
        assert!(view.update(cx, |view, cx| view.set_overlay_text(id, while_tool, cx)));
        draw(cx);
        assert_eq!(
            overlays(cx, &view)
                .last()
                .expect("tool edit")
                .text
                .as_deref(),
            Some(while_tool)
        );
        assert_eq!(
            active_tool(cx, &view),
            Some(OverlayKind::SimpleTag),
            "text edit does not cancel active tool"
        );
        assert_eq!(selected(cx, &view), None);
        assert!(view.update(cx, |view, cx| view.set_overlay_tool(None, cx)));
        draw(cx);
        assert_eq!(active_tool(cx, &view), None);
        assert!(view.update(cx, |view, cx| view.select_overlay(id, cx)));
        draw(cx);
        let delete_button = toolbar_button(cx, &view, OverlayToolbarAction::DeleteSelected);
        assert!(delete_button.enabled);
        click_point(cx, rect_center(delete_button.rect));
        draw(cx);
        assert!(overlays(cx, &view).is_empty());
        assert_eq!(selected(cx, &view), None);
        assert_eq!(active_tool(cx, &view), None);
    }
}

#[gpui::test]
fn text_overlays_roundtrip_json_and_invalid_replace_or_locked_edits_are_atomic(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(160),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let annotation = Overlay::new(
        OverlayId(35),
        OverlayKind::SimpleAnnotation,
        [DataPoint {
            time_ms: BASE_TS as f64 + 30.0 * STEP as f64,
            price: 1203.0,
        }],
    )
    .expect("valid annotation")
    .with_text("盘前高点 A1");
    let tag = Overlay::new(
        OverlayId(36),
        OverlayKind::SimpleTag,
        [DataPoint {
            time_ms: BASE_TS as f64 + 60.0 * STEP as f64,
            price: 1211.0,
        }],
    )
    .expect("valid tag")
    .with_text("突破 / 压力");
    let source = vec![annotation.clone(), tag.clone()];
    let json = serde_json::to_string(&source).expect("serialize text overlays");
    assert!(json.contains("\"SimpleAnnotation\""));
    assert!(json.contains("\"SimpleTag\""));
    assert!(json.contains("盘前高点 A1"));
    let decoded: Vec<Overlay> = serde_json::from_str(&json).expect("deserialize text overlays");
    assert_eq!(decoded, source);
    view.update(cx, |view, cx| view.replace_overlays(decoded.clone(), cx))
        .expect("view accepts textual overlays");
    draw(cx);
    assert_eq!(overlays(cx, &view), source);
    assert_eq!(
        serde_json::to_string(&overlays(cx, &view)).expect("reserialize"),
        json
    );
    assert!(view.update(cx, |view, cx| view.select_overlay(annotation.id, cx)));
    draw(cx);
    assert_eq!(handle_rects(cx, &view).len(), 1);
    assert_eq!(overlay_text_prims(cx, &view).len(), 2);
    assert!(
        overlay_text_prims(cx, &view)
            .iter()
            .any(|(text, _, _)| text == "盘前高点 A1")
    );
    assert!(
        overlay_text_prims(cx, &view)
            .iter()
            .any(|(text, _, _)| text == "突破 / 压力")
    );

    assert!(view.update(cx, |view, cx| view.set_overlay_text(
        annotation.id,
        "事件驱动",
        cx
    )));
    draw(cx);
    assert_eq!(overlays(cx, &view)[0].text.as_deref(), Some("事件驱动"));
    assert_eq!(
        overlays(cx, &view)[1],
        tag,
        "editing one overlay preserves its sibling"
    );
    assert_eq!(
        selected(cx, &view),
        Some(annotation.id),
        "set_overlay_text preserves selection"
    );
    assert!(
        overlay_text_prims(cx, &view)
            .iter()
            .any(|(text, _, _)| text == "事件驱动")
    );
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(
        annotation.id,
        true,
        cx
    )));
    draw(cx);
    let locked_before = overlays(cx, &view);
    assert!(!view.update(cx, |view, cx| view.set_overlay_text(
        annotation.id,
        "锁定不可改",
        cx
    )));
    assert_eq!(overlays(cx, &view), locked_before);
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(
        annotation.id,
        false,
        cx
    )));
    draw(cx);

    let trend = view
        .update(cx, |view, cx| {
            view.create_overlay(
                OverlayKind::TrendLine,
                [
                    DataPoint {
                        time_ms: BASE_TS as f64 + 20.0 * STEP as f64,
                        price: 1201.0,
                    },
                    DataPoint {
                        time_ms: BASE_TS as f64 + 40.0 * STEP as f64,
                        price: 1208.0,
                    },
                ],
                cx,
            )
        })
        .expect("create trendline");
    draw(cx);
    let before_bad_kind = overlays(cx, &view);
    assert!(!view.update(cx, |view, cx| view.set_overlay_text(trend, "不允许", cx)));
    assert!(!view.update(cx, |view, cx| view.set_overlay_text(
        OverlayId(999),
        "缺失",
        cx
    )));
    let long = "字".repeat(klinegp_core::OVERLAY_TEXT_MAX_CHARS + 1);
    assert!(!view.update(cx, |view, cx| view.set_overlay_text(
        annotation.id,
        long,
        cx
    )));
    assert!(!view.update(cx, |view, cx| view.set_overlay_text(
        annotation.id,
        "   ",
        cx
    )));
    assert_eq!(
        overlays(cx, &view),
        before_bad_kind,
        "rejected edits leave all overlays unchanged"
    );
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.scene_for_tests().is_some())));

    let mut invalid = source.clone();
    invalid[1].text = Some("line one\nline two".to_owned());
    assert!(
        view.update(cx, |view, cx| view.replace_overlays(invalid, cx))
            .is_err()
    );
    assert_eq!(
        overlays(cx, &view),
        before_bad_kind,
        "invalid text replacement is atomic"
    );
    let mut wrong_kind = source[0].clone();
    wrong_kind.kind = OverlayKind::TrendLine;
    wrong_kind.anchors.push(DataPoint {
        time_ms: BASE_TS as f64 + 40.0 * STEP as f64,
        price: 1210.0,
    });
    assert!(
        view.update(cx, |view, cx| view.replace_overlays(vec![wrong_kind], cx))
            .is_err()
    );
    assert_eq!(overlays(cx, &view), before_bad_kind);
}
