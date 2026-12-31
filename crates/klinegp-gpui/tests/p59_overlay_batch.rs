#![cfg(feature = "gpui-test-support")]
//! P59 Overlay 条件查询与批量删除：过滤维度与默认值、批量去重/锁定/未知 id 报告、
//! 选中对象合并删除的事件顺序与单次发射、全跳过零副作用、条件删除语义与强制清空回归。

use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    Bar, DataPoint, InputEvent, Overlay, OverlayFilter, OverlayId, OverlayKind, OverlayRemoval,
    Period, Point, Series, SymbolId, Theme,
};
use klinegp_gpui::{ChartConfig, ChartEvent, ChartEventListener, KLineChartView};

const SYMBOL: &str = "P59-OVERLAY-BATCH";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let base = 100.0 + (i % 17) as f64 * 0.25;
            let open = base;
            let close = base + if i.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + i as i64 * STEP,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1_000.0 + i as f64,
            }
        })
        .collect();
    Series::from_closed(SymbolId(SYMBOL.to_owned()), Period::Min1, bars)
        .expect("valid deterministic test series")
}

fn open_view(cx: &mut TestAppContext) -> (Entity<KLineChartView>, &mut VisualTestContext) {
    cx.add_window_view(|_window, cx| {
        let config = ChartConfig {
            overlay_toolbar: true,
            ..ChartConfig::single_pane()
        };
        KLineChartView::new(make_series(120), config, Theme::dark(), cx)
    })
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn point_at(bar_index: f64, price: f64) -> DataPoint {
    DataPoint {
        time_ms: BASE_TS as f64 + bar_index * STEP as f64,
        price,
    }
}

fn create_of_kind(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    kind: OverlayKind,
    shift: f64,
) -> OverlayId {
    // 按工具的固定锚点数构造互不重叠的数据锚点，避免依赖具体工具的方向语义。
    let all = [
        point_at(10.0 + shift, 100.5),
        point_at(25.0 + shift, 102.0),
        point_at(18.0 + shift, 99.25),
    ];
    let count = kind.anchor_count();
    view.update(cx, |view, cx| {
        view.create_overlay(kind, all[..count].to_vec(), cx)
    })
    .unwrap_or_else(|err| panic!("create {kind:?} overlay: {err}"))
}

fn overlays(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<Overlay> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.overlays().to_vec()))
}

fn selected(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<OverlayId> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay()))
}

fn state_revision(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> u64 {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.state().revision()))
}

fn install_listener(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Arc<Mutex<Vec<ChartEvent>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let listener = ChartEventListener::new().with_handler(move |event| {
        sink.lock().expect("event capture lock").push(event.clone());
    });
    assert!(
        cx.update(|_, cx| view.update(cx, |view, _| view.set_event_listener(listener))),
        "installing a handler listener must succeed"
    );
    events
}

fn take_events(events: &Arc<Mutex<Vec<ChartEvent>>>) -> Vec<ChartEvent> {
    std::mem::take(&mut *events.lock().expect("event capture lock"))
}

fn overlay_ids_of(list: &[Overlay]) -> Vec<OverlayId> {
    list.iter().map(|overlay| overlay.id).collect()
}

#[gpui::test]
fn overlay_filter_matches_and_overlay_ids_cover_dimensions_and_defaults(cx: &mut TestAppContext) {
    let default_filter = OverlayFilter::default();
    assert_eq!(default_filter.kind, None);
    assert_eq!(default_filter.locked, None);
    assert_eq!(default_filter.visible, None);
    let default_removal = OverlayRemoval::default();
    assert!(default_removal.removed.is_empty());
    assert!(default_removal.skipped_locked.is_empty());
    assert!(default_removal.skipped_unknown.is_empty());

    // 直接验证 core `matches` 对各维度的独立与组合判断，不依赖 View。
    let mut sample = Overlay::new(
        OverlayId(42),
        OverlayKind::TrendLine,
        [point_at(10.0, 100.0), point_at(20.0, 102.0)],
    )
    .expect("valid sample overlay");
    sample.locked = true;
    sample.visible = false;
    assert!(OverlayFilter::default().matches(&sample));
    assert!(
        OverlayFilter {
            kind: Some(OverlayKind::TrendLine),
            locked: Some(true),
            visible: Some(false),
        }
        .matches(&sample)
    );
    assert!(
        !OverlayFilter {
            kind: Some(OverlayKind::Rect),
            ..OverlayFilter::default()
        }
        .matches(&sample)
    );
    assert!(
        !OverlayFilter {
            locked: Some(false),
            ..OverlayFilter::default()
        }
        .matches(&sample)
    );
    assert!(
        !OverlayFilter {
            visible: Some(true),
            ..OverlayFilter::default()
        }
        .matches(&sample)
    );

    let (view, cx) = open_view(cx);
    draw(cx);
    let t1 = create_of_kind(cx, &view, OverlayKind::TrendLine, 0.0);
    let t2 = create_of_kind(cx, &view, OverlayKind::TrendLine, 40.0);
    let h1 = create_of_kind(cx, &view, OverlayKind::HorizontalLine, 0.0);
    let h2 = create_of_kind(cx, &view, OverlayKind::HorizontalLine, 5.0);
    let r1 = create_of_kind(cx, &view, OverlayKind::Rect, 60.0);

    // 先设可见性再锁定，因为锁定对象不允许修改可见性/样式。
    assert!(view.update(cx, |view, cx| view.set_overlay_visible(h1, false, cx)));
    assert!(view.update(cx, |view, cx| view.set_overlay_visible(h2, false, cx)));
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(t2, true, cx)));
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(h2, true, cx)));

    let revision_before = state_revision(cx, &view);
    let listed = overlay_ids_of(&overlays(cx, &view));

    let cases: Vec<(OverlayFilter, Vec<OverlayId>)> = vec![
        (OverlayFilter::default(), vec![t1, t2, h1, h2, r1]),
        (
            OverlayFilter {
                kind: Some(OverlayKind::TrendLine),
                ..OverlayFilter::default()
            },
            vec![t1, t2],
        ),
        (
            OverlayFilter {
                kind: Some(OverlayKind::Rect),
                ..OverlayFilter::default()
            },
            vec![r1],
        ),
        (
            OverlayFilter {
                kind: Some(OverlayKind::Ray),
                ..OverlayFilter::default()
            },
            vec![],
        ),
        (
            OverlayFilter {
                locked: Some(true),
                ..OverlayFilter::default()
            },
            vec![t2, h2],
        ),
        (
            OverlayFilter {
                locked: Some(false),
                ..OverlayFilter::default()
            },
            vec![t1, h1, r1],
        ),
        (
            OverlayFilter {
                visible: Some(false),
                ..OverlayFilter::default()
            },
            vec![h1, h2],
        ),
        (
            OverlayFilter {
                visible: Some(true),
                ..OverlayFilter::default()
            },
            vec![t1, t2, r1],
        ),
        (
            OverlayFilter {
                kind: Some(OverlayKind::HorizontalLine),
                locked: Some(true),
                visible: Some(false),
            },
            vec![h2],
        ),
        (
            OverlayFilter {
                kind: Some(OverlayKind::TrendLine),
                locked: None,
                visible: Some(true),
            },
            vec![t1, t2],
        ),
        (
            OverlayFilter {
                kind: Some(OverlayKind::TrendLine),
                locked: Some(true),
                visible: Some(false),
            },
            vec![],
        ),
    ];

    for (filter, expected) in cases {
        let actual = cx.update(|_, cx| view.read_with(cx, |view, _| view.overlay_ids(&filter)));
        assert_eq!(actual, expected, "filter mismatch: {filter:?}");
    }
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| {
            view.overlay_ids(&OverlayFilter::default())
        })),
        listed,
        "default filter returns all overlays in view order including hidden and locked"
    );
    assert_eq!(
        state_revision(cx, &view),
        revision_before,
        "querying overlay_ids never mutates state revision"
    );
}

#[gpui::test]
fn remove_overlays_handles_duplicates_locked_unknown_and_batches_events(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);

    let a = create_of_kind(cx, &view, OverlayKind::TrendLine, 0.0);
    let b = create_of_kind(cx, &view, OverlayKind::Rect, 15.0);
    let locked_id = create_of_kind(cx, &view, OverlayKind::HorizontalLine, 30.0);
    let c = create_of_kind(cx, &view, OverlayKind::PriceLine, 45.0);
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(locked_id, true, cx)));

    let events = install_listener(cx, &view);
    let unknown_id = OverlayId(9999);
    let revision_before = state_revision(cx, &view);

    let result = view.update(cx, |view, cx| {
        // 乱序输入（b 在 a 前），确保 removed 按首次输入顺序而非存储/排序顺序。
        view.remove_overlays(
            &[b, a, b, locked_id, unknown_id, unknown_id, locked_id, a],
            cx,
        )
    });

    assert_eq!(
        result.removed,
        vec![b, a],
        "removed follows first-seen input order"
    );
    assert_eq!(result.skipped_locked, vec![locked_id]);
    assert_eq!(result.skipped_unknown, vec![unknown_id]);

    let remaining = overlays(cx, &view);
    assert_eq!(overlay_ids_of(&remaining), vec![locked_id, c]);
    assert!(remaining[0].locked, "locked overlay is never deleted");

    assert_eq!(
        state_revision(cx, &view),
        revision_before + 2,
        "state revision advances exactly once per deleted overlay (after_overlay_change bumps none here)"
    );
    assert_eq!(
        take_events(&events),
        vec![
            ChartEvent::OverlaysChanged {
                overlays: remaining,
            },
            ChartEvent::HistoryChanged {
                can_undo: true,
                can_redo: false,
                undo_depth: 7,
                redo_depth: 0,
            },
        ],
        "a batch deletion emits exactly one OverlaysChanged and no SelectionChanged when nothing was selected, then HistoryChanged"
    );
}

#[gpui::test]
fn remove_overlays_clears_selection_with_single_merged_event_batch(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);

    let id1 = create_of_kind(cx, &view, OverlayKind::TrendLine, 0.0);
    let id2 = create_of_kind(cx, &view, OverlayKind::Rect, 20.0);
    let id3 = create_of_kind(cx, &view, OverlayKind::HorizontalLine, 40.0);
    assert!(view.update(cx, |view, cx| view.select_overlay(id1, cx)));
    assert_eq!(selected(cx, &view), Some(id1));

    let events = install_listener(cx, &view);
    let result = view.update(cx, |view, cx| view.remove_overlays(&[id1, id2], cx));
    assert_eq!(result.removed, vec![id1, id2]);
    assert!(result.skipped_locked.is_empty());
    assert!(result.skipped_unknown.is_empty());

    assert_eq!(
        selected(cx, &view),
        None,
        "deleting selected overlay clears selection"
    );
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.state().selected_overlay())),
        None
    );
    let remaining = overlays(cx, &view);
    assert_eq!(overlay_ids_of(&remaining), vec![id3]);

    let received = take_events(&events);
    // chart_events.rs 顶部固定顺序：VisibleRangeChanged、CrosshairChanged、OverlaysChanged、SelectionChanged。
    assert_eq!(
        received,
        vec![
            ChartEvent::OverlaysChanged {
                overlays: remaining,
            },
            ChartEvent::SelectionChanged {
                selected_overlay: None,
                selected_overlays: Vec::new(),
            },
            ChartEvent::HistoryChanged {
                can_undo: true,
                can_redo: false,
                undo_depth: 5,
                redo_depth: 0,
            },
        ],
        "OverlaysChanged precedes SelectionChanged and is emitted exactly once for the whole batch"
    );
    let overlays_events = received
        .iter()
        .filter(|event| matches!(event, ChartEvent::OverlaysChanged { .. }))
        .count();
    assert_eq!(overlays_events, 1);
}

#[gpui::test]
fn remove_overlays_all_skipped_has_zero_side_effects_and_keeps_crosshair(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);

    let keep = create_of_kind(cx, &view, OverlayKind::TrendLine, 0.0);
    let locked_id = create_of_kind(cx, &view, OverlayKind::Rect, 30.0);
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(locked_id, true, cx)));
    assert!(view.update(cx, |view, cx| view.select_overlay(keep, cx)));

    // 用绘图区内的 MouseMove 设置十字光标，再绘制一次让 scene_cache 与 ui_revision 对齐。
    let plot = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout().expect("draw cached layout").panes[0].plot
        })
    });
    let pos = Point {
        x: plot.left() + plot.width * 0.5,
        y: plot.top() + plot.height * 0.5,
    };
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(InputEvent::MouseMove { pos, pressed: None }, cx)
        })
    });
    draw(cx);

    let events = install_listener(cx, &view);
    let before_overlays = overlays(cx, &view);
    let before_revision = state_revision(cx, &view);
    let before_crosshair =
        cx.update(|_, cx| view.read_with(cx, |view, _| view.state().crosshair()));
    assert!(
        before_crosshair.is_some(),
        "hover placed crosshair before batch removal"
    );
    let before_interaction = cx.update(|_, cx| view.read_with(cx, |view, _| view.interaction()));
    let settled_scene = cx
        .update(|_, cx| view.read_with(cx, |view, _| view.scene_for_tests()))
        .expect("scene cached after draw");

    let unknown_id = OverlayId(4242);
    let result = view.update(cx, |view, cx| {
        view.remove_overlays(&[locked_id, unknown_id, locked_id, unknown_id], cx)
    });
    assert_eq!(
        result,
        OverlayRemoval {
            removed: Vec::new(),
            skipped_locked: vec![locked_id],
            skipped_unknown: vec![unknown_id],
        }
    );

    // 空输入同样属于无删除，不得触发任何收尾副作用。
    let empty_result = view.update(cx, |view, cx| view.remove_overlays(&[], cx));
    assert_eq!(empty_result, OverlayRemoval::default());

    // 锁定条件匹配到锁定对象时全部跳过，同样不应清十字光标。
    let matching_result = view.update(cx, |view, cx| {
        view.remove_overlays_matching(
            &OverlayFilter {
                locked: Some(true),
                ..OverlayFilter::default()
            },
            cx,
        )
    });
    assert_eq!(matching_result.removed, Vec::new());
    assert_eq!(matching_result.skipped_locked, vec![locked_id]);

    assert_eq!(
        state_revision(cx, &view),
        before_revision,
        "state revision unchanged"
    );
    assert_eq!(
        overlays(cx, &view),
        before_overlays,
        "overlay list and fields untouched"
    );
    assert_eq!(selected(cx, &view), Some(keep));
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.state().crosshair())),
        before_crosshair,
        "after_overlay_change was not called: crosshair survives an all-skipped batch"
    );
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.interaction())),
        before_interaction,
        "after_overlay_change was not called: interaction machine was not reset (state {before_interaction:?})"
    );
    assert_eq!(
        take_events(&events),
        Vec::<ChartEvent>::new(),
        "no OverlaysChanged, SelectionChanged or CrosshairChanged emitted"
    );

    draw(cx);
    let after_scene = cx
        .update(|_, cx| view.read_with(cx, |view, _| view.scene_for_tests()))
        .expect("scene still cached");
    assert!(
        Arc::ptr_eq(&settled_scene, &after_scene),
        "ui_revision did not bump: redraw reuses the exact same cached Scene allocation"
    );
}

#[gpui::test]
fn remove_overlays_matching_unlocked_filter_only_deletes_unmatched_locked_kept(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_view(cx);
    draw(cx);

    let trend_free = create_of_kind(cx, &view, OverlayKind::TrendLine, 0.0);
    let trend_locked = create_of_kind(cx, &view, OverlayKind::TrendLine, 30.0);
    let rect_locked = create_of_kind(cx, &view, OverlayKind::Rect, 60.0);
    let rect_free_hidden = create_of_kind(cx, &view, OverlayKind::Rect, 90.0);
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_visible(rect_free_hidden, false, cx)
    }));
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(
        trend_locked,
        true,
        cx
    )));
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(
        rect_locked,
        true,
        cx
    )));

    let events = install_listener(cx, &view);
    let result = view.update(cx, |view, cx| {
        view.remove_overlays_matching(
            &OverlayFilter {
                locked: Some(false),
                ..OverlayFilter::default()
            },
            cx,
        )
    });

    assert_eq!(result.removed, vec![trend_free, rect_free_hidden]);
    assert!(
        result.skipped_locked.is_empty(),
        "locked overlays not matched by the filter are not reported as skipped"
    );
    assert!(result.skipped_unknown.is_empty());
    assert_eq!(
        overlay_ids_of(&overlays(cx, &view)),
        vec![trend_locked, rect_locked]
    );
    assert_eq!(
        take_events(&events),
        vec![
            ChartEvent::OverlaysChanged {
                overlays: overlays(cx, &view),
            },
            ChartEvent::HistoryChanged {
                can_undo: true,
                can_redo: false,
                undo_depth: 9,
                redo_depth: 0,
            },
        ],
        "matching deletion emits one merged OverlaysChanged then HistoryChanged"
    );
}

#[gpui::test]
fn remove_overlays_matching_with_locked_none_reports_matched_locked_as_skipped(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_view(cx);
    draw(cx);

    let trend_free = create_of_kind(cx, &view, OverlayKind::TrendLine, 0.0);
    let trend_locked = create_of_kind(cx, &view, OverlayKind::TrendLine, 30.0);
    let rect_locked = create_of_kind(cx, &view, OverlayKind::Rect, 60.0);
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(
        trend_locked,
        true,
        cx
    )));
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(
        rect_locked,
        true,
        cx
    )));

    let result = view.update(cx, |view, cx| {
        view.remove_overlays_matching(
            &OverlayFilter {
                kind: Some(OverlayKind::TrendLine),
                locked: None,
                visible: None,
            },
            cx,
        )
    });
    assert_eq!(result.removed, vec![trend_free]);
    assert_eq!(
        result.skipped_locked,
        vec![trend_locked],
        "filter matched trend_locked because locked=None, so batch removal reports it in skipped_locked"
    );
    assert!(result.skipped_unknown.is_empty());
    assert_eq!(
        overlay_ids_of(&overlays(cx, &view)),
        vec![trend_locked, rect_locked]
    );

    // 再次以匹配全部的条件删除：剩余全是锁定对象，全部进入 skipped_locked 且无任何状态变化。
    let revision_before = state_revision(cx, &view);
    let events = install_listener(cx, &view);
    let all_result = view.update(cx, |view, cx| {
        view.remove_overlays_matching(&OverlayFilter::default(), cx)
    });
    assert_eq!(
        all_result,
        OverlayRemoval {
            removed: Vec::new(),
            skipped_locked: vec![trend_locked, rect_locked],
            skipped_unknown: Vec::new(),
        }
    );
    assert_eq!(state_revision(cx, &view), revision_before);
    assert!(take_events(&events).is_empty());
}

#[gpui::test]
fn clear_overlays_still_removes_locked_and_serialization_reflects_batch_removal(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_view(cx);
    draw(cx);

    let t1 = create_of_kind(cx, &view, OverlayKind::TrendLine, 0.0);
    let t2 = create_of_kind(cx, &view, OverlayKind::TrendLine, 30.0);
    let h1 = create_of_kind(cx, &view, OverlayKind::HorizontalLine, 60.0);
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(t2, true, cx)));
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(h1, true, cx)));

    let expected_remaining: Vec<Overlay> = overlays(cx, &view)
        .into_iter()
        .filter(|overlay| overlay.id != t1)
        .collect();

    let result = view.update(cx, |view, cx| {
        view.remove_overlays(&[t1, OverlayId(888)], cx)
    });
    assert_eq!(result.removed, vec![t1]);
    assert_eq!(result.skipped_unknown, vec![OverlayId(888)]);

    let after = overlays(cx, &view);
    assert_eq!(after, expected_remaining);
    let json = serde_json::to_string(&after).expect("serialize remaining overlays");
    let decoded: Vec<Overlay> = serde_json::from_str(&json).expect("deserialize overlays JSON");
    assert_eq!(
        decoded, expected_remaining,
        "serialized surviving overlays round-trip identically after batch removal"
    );
    assert!(!overlay_ids_of(&decoded).contains(&t1));

    assert!(
        view.update(cx, |view, cx| view.clear_overlays(cx)),
        "clear_overlays still force-removes locked overlays"
    );
    assert!(overlays(cx, &view).is_empty());
}
