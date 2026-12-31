#![cfg(feature = "gpui-test-support")]
//! Task 7：剪贴板、粘贴偏移、再制与热键。

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers as GpuiModifiers, MouseButton, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::{
    Bar, DataPoint, Modifiers as CoreModifiers, Overlay, OverlayClipboard, OverlayColor,
    OverlayError, OverlayId, OverlayKind, OverlayLineStyle, OverlayStyle, PaneId, Period, Series,
    SymbolId, Theme, y_to_price,
};
use klinegp_gpui::{
    ChartConfig, ChartEvent, ChartEventListener, CustomHotkeyBinding, HotkeyAction, HotkeyBindings,
    HotkeyKey, KLineChartView, OverlayClipboardError, PasteOffset,
};

const SYMBOL: &str = "TASK7-OVERLAY-CLIPBOARD";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn make_series(period: Period, count: usize) -> Series {
    let timestamps: Vec<i64> = (0..count).map(|i| BASE_TS + i as i64 * STEP).collect();
    series_with_timestamps(period, &timestamps)
}

fn series_with_timestamps(period: Period, timestamps: &[i64]) -> Series {
    let bars: Vec<Bar> = timestamps
        .iter()
        .enumerate()
        .map(|(index, &ts)| {
            let close = 100.0 + index as f64 * 0.5;
            Bar {
                ts,
                open: close - 0.2,
                high: close + 0.5,
                low: close - 0.5,
                close,
                volume: 1_000.0 + index as f64,
            }
        })
        .collect();
    Series::from_closed(SymbolId(SYMBOL.to_owned()), period, bars).expect("valid series")
}

fn open_view(cx: &TestAppContext, series: Series) -> (Entity<KLineChartView>, VisualTestContext) {
    let mut app = cx.clone();
    let (view, visual) = app.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    let visual = visual.clone();
    (view, visual)
}

fn open_view_with_hotkeys(
    cx: &TestAppContext,
    series: Series,
    hotkeys: HotkeyBindings,
) -> (Entity<KLineChartView>, VisualTestContext) {
    let mut app = cx.clone();
    let (view, visual) = app.add_window_view(|_window, cx| {
        let config = ChartConfig {
            hotkeys,
            ..ChartConfig::single_pane()
        };
        KLineChartView::new(series, config, Theme::dark(), cx)
    });
    let visual = visual.clone();
    (view, visual)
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

fn overlays(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<Overlay> {
    snapshot(cx, view, |view| view.overlays().to_vec())
}

fn overlay_by_id(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    id: OverlayId,
) -> Overlay {
    overlays(cx, view)
        .into_iter()
        .find(|overlay| overlay.id == id)
        .expect("overlay exists")
}

fn selected(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<OverlayId> {
    snapshot(cx, view, |view| view.selected_overlays().to_vec())
}

fn primary(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<OverlayId> {
    snapshot(cx, view, |view| view.selected_overlay())
}

fn history_depth(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> (usize, usize) {
    snapshot(cx, view, |view| view.history_depth())
}

fn revision(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> u64 {
    snapshot(cx, view, |view| view.state().revision())
}

type StateSnapshot = (
    Vec<Overlay>,
    Vec<OverlayId>,
    Option<OverlayId>,
    (usize, usize),
    u64,
);

fn state_snapshot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> StateSnapshot {
    (
        overlays(cx, view),
        selected(cx, view),
        primary(cx, view),
        history_depth(cx, view),
        revision(cx, view),
    )
}

fn point_at(bar_index: f64, price: f64) -> DataPoint {
    DataPoint {
        time_ms: BASE_TS as f64 + bar_index * STEP as f64,
        price,
    }
}

fn create_horizontal(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    price: f64,
) -> OverlayId {
    view.update(cx, |view, cx| {
        view.create_overlay(OverlayKind::HorizontalLine, [point_at(20.0, price)], cx)
    })
    .expect("create horizontal line")
}

fn create_trend(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    shift: f64,
) -> OverlayId {
    view.update(cx, |view, cx| {
        view.create_overlay(
            OverlayKind::TrendLine,
            [point_at(10.0 + shift, 100.5), point_at(30.0 + shift, 102.0)],
            cx,
        )
    })
    .expect("create trend line")
}

fn create_note(cx: &mut VisualTestContext, view: &Entity<KLineChartView>, text: &str) -> OverlayId {
    let id = view
        .update(cx, |view, cx| {
            view.create_overlay(OverlayKind::SimpleAnnotation, [point_at(12.0, 101.0)], cx)
        })
        .expect("create annotation");
    assert!(view.update(cx, |view, cx| view.set_overlay_text(id, text, cx)));
    id
}

fn sample_clipboard() -> OverlayClipboard {
    let overlay = Overlay::new(
        OverlayId(1),
        OverlayKind::TrendLine,
        [
            DataPoint {
                time_ms: 1_000.0,
                price: 100.0,
            },
            DataPoint {
                time_ms: 3_000.0,
                price: 104.0,
            },
        ],
    )
    .expect("valid clipboard overlay");
    OverlayClipboard {
        version: 1,
        overlays: vec![overlay],
    }
}

fn click_plot_to_focus(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) {
    let plot = snapshot(cx, view, |view| {
        view.solved_layout().expect("layout after draw").panes[0].plot
    });
    let position = point(
        px((plot.left() + plot.width * 0.5) as f32),
        px((plot.top() + plot.height * 0.5) as f32),
    );
    cx.simulate_mouse_move(position, None, GpuiModifiers::none());
    draw(cx);
    cx.simulate_mouse_down(position, MouseButton::Left, GpuiModifiers::none());
    draw(cx);
    cx.simulate_mouse_up(position, MouseButton::Left, GpuiModifiers::none());
    draw(cx);
}

fn primary_core_modifiers() -> CoreModifiers {
    if cfg!(target_os = "macos") {
        CoreModifiers {
            platform: true,
            ..CoreModifiers::default()
        }
    } else {
        CoreModifiers {
            control: true,
            ..CoreModifiers::default()
        }
    }
}

fn non_primary_keystroke(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("ctrl-{key}")
    } else {
        format!("cmd-{key}")
    }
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
    assert!(cx.update(|_, cx| view.update(cx, |view, _| view.set_event_listener(listener))));
    events
}

fn take_events(events: &Arc<Mutex<Vec<ChartEvent>>>) -> Vec<ChartEvent> {
    std::mem::take(&mut *events.lock().expect("event capture lock"))
}

#[gpui::test]
fn copy_cut_paste_assigns_new_ids_and_preserves_geometry(cx: &mut TestAppContext) {
    let (source, mut source_cx) = open_view(cx, make_series(Period::Min1, 160));
    let (target, mut target_cx) = open_view(cx, make_series(Period::Min1, 80));
    draw(&mut source_cx);
    draw(&mut target_cx);

    let trend = create_trend(&mut source_cx, &source, 0.0);
    let style = OverlayStyle {
        color: OverlayColor::Palette(3),
        line_width: 3.0,
        line_style: OverlayLineStyle::Dotted,
        fill: true,
        show_labels: false,
    };
    assert!(source.update(&mut source_cx, |view, cx| {
        view.set_overlay_style(trend, style, cx)
    }));
    assert!(source.update(&mut source_cx, |view, cx| {
        view.set_overlay_locked(trend, true, cx)
    }));
    let note = create_note(&mut source_cx, &source, "观察点");
    assert!(
        source.update(&mut source_cx, |view, cx| view.select_overlays(
            &[trend, note],
            Some(note),
            cx,
        ))
    );
    draw(&mut source_cx);
    let before_copy = state_snapshot(&mut source_cx, &source);
    let clipboard = snapshot(&mut source_cx, &source, |view| {
        view.copy_selected_overlays()
    })
    .expect("copy selection");
    assert_eq!(clipboard.version, 1);
    assert_eq!(clipboard.overlays.len(), 2);
    assert_eq!(clipboard.overlays[0].id, trend);
    assert_eq!(clipboard.overlays[1].id, note);
    assert_eq!(clipboard.overlays[0].style, style);
    assert!(clipboard.overlays[0].locked);
    assert_eq!(clipboard.overlays[1].text.as_deref(), Some("观察点"));
    assert_eq!(
        state_snapshot(&mut source_cx, &source),
        before_copy,
        "copy must not mutate overlays, selection, history or revision"
    );

    let existing = vec![
        Overlay::new(
            OverlayId(9),
            OverlayKind::HorizontalLine,
            [point_at(20.0, 101.0)],
        )
        .expect("existing 9"),
        Overlay::new(
            OverlayId(42),
            OverlayKind::HorizontalLine,
            [point_at(20.0, 103.0)],
        )
        .expect("existing 42"),
    ];
    assert!(
        target
            .update(&mut target_cx, |view, cx| {
                view.replace_overlays(existing.clone(), cx)
            })
            .is_ok()
    );
    draw(&mut target_cx);
    let target_history = history_depth(&mut target_cx, &target);
    let pasted_ids = target
        .update(&mut target_cx, |view, cx| {
            view.paste_overlays(&clipboard, PasteOffset::None, cx)
        })
        .expect("paste into second view");
    assert_eq!(pasted_ids, vec![OverlayId(43), OverlayId(44)]);
    let pasted = overlays(&mut target_cx, &target);
    assert_eq!(pasted.len(), 4);
    let new_trend = overlay_by_id(&mut target_cx, &target, pasted_ids[0]);
    let new_note = overlay_by_id(&mut target_cx, &target, pasted_ids[1]);
    assert_eq!(new_trend.kind, OverlayKind::TrendLine);
    assert_eq!(new_trend.anchors, clipboard.overlays[0].anchors);
    assert_eq!(new_trend.style, style);
    assert!(!new_trend.locked, "pasted overlays are unlocked");
    assert!(new_trend.visible);
    assert_eq!(new_note.text.as_deref(), Some("观察点"));
    assert_eq!(new_note.anchors, clipboard.overlays[1].anchors);
    assert_eq!(new_note.style, clipboard.overlays[1].style);
    assert_eq!(selected(&mut target_cx, &target), pasted_ids);
    assert_eq!(primary(&mut target_cx, &target), Some(pasted_ids[1]));
    assert_eq!(
        history_depth(&mut target_cx, &target),
        (target_history.0 + 1, 0),
        "paste is one history entry"
    );
    assert!(target.update(&mut target_cx, |view, cx| view.undo(cx)));
    assert_eq!(overlays(&mut target_cx, &target).len(), 2);
    assert!(selected(&mut target_cx, &target).is_empty());
    assert_eq!(
        history_depth(&mut target_cx, &target),
        (target_history.0, 1)
    );

    // 隐藏对象保留可见性且不进入选择；可见新对象仍被选中。
    let mut hidden_clipboard = clipboard.clone();
    hidden_clipboard.overlays[1].visible = false;
    let hidden_ids = target
        .update(&mut target_cx, |view, cx| {
            view.paste_overlays(&hidden_clipboard, PasteOffset::None, cx)
        })
        .expect("paste with hidden overlay");
    let pasted_hidden = overlay_by_id(&mut target_cx, &target, hidden_ids[1]);
    assert!(!pasted_hidden.visible);
    assert_eq!(selected(&mut target_cx, &target), vec![hidden_ids[0]]);
    assert_eq!(primary(&mut target_cx, &target), Some(hidden_ids[0]));
    assert!(target.update(&mut target_cx, |view, cx| view.undo(cx)));

    // 非法片段（版本/空/重复 id/非法对象）整批拒绝且零副作用。
    let baseline = state_snapshot(&mut target_cx, &target);
    let invalid_version = OverlayClipboard {
        version: 2,
        overlays: clipboard.overlays.clone(),
    };
    let empty = OverlayClipboard {
        version: 1,
        overlays: Vec::new(),
    };
    let duplicate = OverlayClipboard {
        version: 1,
        overlays: vec![clipboard.overlays[0].clone(), clipboard.overlays[0].clone()],
    };
    let mut invalid_overlay = clipboard.overlays[0].clone();
    invalid_overlay.anchors.pop();
    let invalid = OverlayClipboard {
        version: 1,
        overlays: vec![invalid_overlay],
    };
    let cases: Vec<(OverlayClipboard, OverlayClipboardError)> = vec![
        (invalid_version, OverlayClipboardError::InvalidClipboard),
        (empty, OverlayClipboardError::InvalidClipboard),
        (duplicate, OverlayClipboardError::InvalidClipboard),
        (
            invalid,
            OverlayClipboardError::Overlay(OverlayError::WrongAnchorCount {
                kind: OverlayKind::TrendLine,
                expected: 2,
                got: 1,
            }),
        ),
    ];
    for (bad, expected_error) in cases {
        let error = target
            .update(&mut target_cx, |view, cx| {
                view.paste_overlays(&bad, PasteOffset::None, cx)
            })
            .expect_err("invalid clipboard must fail");
        assert_eq!(error, expected_error);
        assert_eq!(
            state_snapshot(&mut target_cx, &target),
            baseline,
            "invalid paste must not change state"
        );
    }

    // id 空间不足：已有 id = u32::MAX - 1，粘贴两个对象时第二个溢出，整批拒绝。
    let exhausted = vec![
        Overlay::new(
            OverlayId(u32::MAX - 1),
            OverlayKind::HorizontalLine,
            [point_at(20.0, 101.0)],
        )
        .expect("max-1 overlay"),
    ];
    assert!(
        target
            .update(&mut target_cx, |view, cx| {
                view.replace_overlays(exhausted.clone(), cx)
            })
            .is_ok()
    );
    let baseline = state_snapshot(&mut target_cx, &target);
    let error = target
        .update(&mut target_cx, |view, cx| {
            view.paste_overlays(&clipboard, PasteOffset::None, cx)
        })
        .expect_err("id exhaustion");
    assert_eq!(error, OverlayClipboardError::IdExhausted);
    assert_eq!(state_snapshot(&mut target_cx, &target), baseline);
}

#[gpui::test]
fn cut_locked_selection_is_rejected_atomically(cx: &mut TestAppContext) {
    let (view, mut vcx) = open_view(cx, make_series(Period::Min1, 120));
    draw(&mut vcx);
    let a = create_horizontal(&mut vcx, &view, 101.0);
    let b = create_trend(&mut vcx, &view, 0.0);
    assert!(view.update(&mut vcx, |view, cx| view.set_overlay_locked(b, true, cx)));
    assert!(view.update(&mut vcx, |view, cx| view.select_overlays(
        &[a, b],
        Some(b),
        cx,
    )));
    draw(&mut vcx);
    let before = state_snapshot(&mut vcx, &view);
    assert!(
        view.update(&mut vcx, |view, cx| view.cut_selected_overlays(cx))
            .is_none()
    );
    assert_eq!(
        state_snapshot(&mut vcx, &view),
        before,
        "locked selection rejects cut atomically"
    );

    assert!(view.update(&mut vcx, |view, cx| view.set_overlay_locked(b, false, cx)));
    assert_eq!(selected(&mut vcx, &view), vec![a, b]);
    let baseline = history_depth(&mut vcx, &view);
    let clipboard = view
        .update(&mut vcx, |view, cx| view.cut_selected_overlays(cx))
        .expect("cut unlocked selection");
    assert_eq!(clipboard.overlays.len(), 2);
    assert!(overlays(&mut vcx, &view).is_empty());
    assert!(selected(&mut vcx, &view).is_empty());
    assert_eq!(
        history_depth(&mut vcx, &view),
        (baseline.0 + 1, 0),
        "cut deletes in one history entry"
    );
    assert!(view.update(&mut vcx, |view, cx| view.undo(cx)));
    assert_eq!(overlays(&mut vcx, &view).len(), 2);
    assert_eq!(selected(&mut vcx, &view), vec![a, b]);

    let ids = view
        .update(&mut vcx, |view, cx| {
            view.paste_overlays(&clipboard, PasteOffset::None, cx)
        })
        .expect("paste cut clipboard");
    assert_eq!(ids.len(), 2);
    assert_eq!(overlays(&mut vcx, &view).len(), 4);
    assert!(view.update(&mut vcx, |view, cx| view.undo(cx)));
    assert_eq!(overlays(&mut vcx, &view).len(), 2);
    assert_eq!(selected(&mut vcx, &view), vec![a, b]);

    assert!(view.update(&mut vcx, |view, cx| view.clear_overlay_selection(cx)));
    let before = state_snapshot(&mut vcx, &view);
    assert!(
        view.update(&mut vcx, |view, cx| view.cut_selected_overlays(cx))
            .is_none()
    );
    assert_eq!(state_snapshot(&mut vcx, &view), before);
}

#[gpui::test]
fn paste_offsets_auto_none_data_on_all_periods(cx: &mut TestAppContext) {
    let clipboard = sample_clipboard();
    let source = &clipboard.overlays[0];
    let center_time = 2_000.0;
    let center_price = 102.0;

    // Auto + 主图十字光标：包围盒中心映射到十字光标时间与 y 对应价格（全部周期）。
    for period in [Period::Min1, Period::Day1, Period::Week1, Period::Month1] {
        let series = make_series(period, 30);
        let (view, mut vcx) = open_view(cx, series.clone());
        draw(&mut vcx);
        let plot = snapshot(&mut vcx, &view, |view| {
            view.solved_layout().expect("layout").panes[0].plot
        });
        let position = point(
            px((plot.left() + plot.width * 0.55) as f32),
            px((plot.top() + plot.height * 0.4) as f32),
        );
        vcx.simulate_mouse_move(position, None, GpuiModifiers::none());
        draw(&mut vcx);
        let (crosshair, scale) = snapshot(&mut vcx, &view, |view| {
            (
                view.state().crosshair().expect("crosshair"),
                view.price_scale(PaneId(0)).expect("price scale"),
            )
        });
        let target_time = series
            .float_index_to_time(crosshair.index as f64)
            .expect("crosshair bar time");
        let target_price = y_to_price(&scale, crosshair.y, plot);
        let ids = view
            .update(&mut vcx, |view, cx| {
                view.paste_overlays(&clipboard, PasteOffset::Auto, cx)
            })
            .expect("auto paste with crosshair");
        let pasted = overlay_by_id(&mut vcx, &view, ids[0]);
        let time_delta = target_time - center_time;
        let price_delta = target_price - center_price;
        assert!(
            (pasted.anchors[0].time_ms - (source.anchors[0].time_ms + time_delta)).abs() < 1e-6
        );
        assert!(
            (pasted.anchors[1].time_ms - (source.anchors[1].time_ms + time_delta)).abs() < 1e-6
        );
        assert!((pasted.anchors[0].price - (source.anchors[0].price + price_delta)).abs() < 1e-9);
        assert!((pasted.anchors[1].price - (source.anchors[1].price + price_delta)).abs() < 1e-9);
    }

    // Auto + 无十字光标：相邻 closed bar 跨度中位数 ×10（全部周期，非均匀跨度）。
    for period in [Period::Min1, Period::Day1, Period::Week1, Period::Month1] {
        let timestamps = [
            BASE_TS,
            BASE_TS + 10_000,
            BASE_TS + 70_000,
            BASE_TS + 90_000,
            BASE_TS + 150_000,
        ];
        let (view, mut vcx) = open_view(cx, series_with_timestamps(period, &timestamps));
        draw(&mut vcx);
        let ids = view
            .update(&mut vcx, |view, cx| {
                view.paste_overlays(&clipboard, PasteOffset::Auto, cx)
            })
            .expect("auto paste without crosshair");
        let pasted = overlay_by_id(&mut vcx, &view, ids[0]);
        assert!((pasted.anchors[0].time_ms - source.anchors[0].time_ms - 400_000.0).abs() < 1e-6);
        assert!((pasted.anchors[1].time_ms - source.anchors[1].time_ms - 400_000.0).abs() < 1e-6);
        assert_eq!(pasted.anchors[0].price, source.anchors[0].price);
        assert_eq!(pasted.anchors[1].price, source.anchors[1].price);
    }

    // None / Data 精确。
    let (view, mut vcx) = open_view(cx, make_series(Period::Min1, 30));
    draw(&mut vcx);
    let ids = view
        .update(&mut vcx, |view, cx| {
            view.paste_overlays(&clipboard, PasteOffset::None, cx)
        })
        .expect("none paste");
    let pasted = overlay_by_id(&mut vcx, &view, ids[0]);
    assert_eq!(pasted.anchors, source.anchors);
    let ids = view
        .update(&mut vcx, |view, cx| {
            view.paste_overlays(
                &clipboard,
                PasteOffset::Data {
                    time_ms: 123_456.5,
                    price: -3.25,
                },
                cx,
            )
        })
        .expect("data paste");
    let pasted = overlay_by_id(&mut vcx, &view, ids[0]);
    assert_eq!(
        pasted.anchors[0].time_ms,
        source.anchors[0].time_ms + 123_456.5
    );
    assert_eq!(
        pasted.anchors[1].time_ms,
        source.anchors[1].time_ms + 123_456.5
    );
    assert_eq!(pasted.anchors[0].price, source.anchors[0].price - 3.25);
    assert_eq!(pasted.anchors[1].price, source.anchors[1].price - 3.25);

    // 不足两根 closed bar：1m/日使用 nominal_ms ×10；周/月/年返回 InsufficientBarSpacing。
    for (period, fallback) in [
        (Period::Min1, Some(600_000.0)),
        (Period::Day1, Some(864_000_000.0)),
        (Period::Week1, None),
        (Period::Month1, None),
        (Period::Year1, None),
    ] {
        let (view, mut vcx) = open_view(cx, make_series(period, 1));
        draw(&mut vcx);
        let before = state_snapshot(&mut vcx, &view);
        let result = view.update(&mut vcx, |view, cx| {
            view.paste_overlays(&clipboard, PasteOffset::Auto, cx)
        });
        match fallback {
            Some(delta) => {
                let ids = result.expect("nominal fallback");
                let pasted = overlay_by_id(&mut vcx, &view, ids[0]);
                assert!(
                    (pasted.anchors[0].time_ms - source.anchors[0].time_ms - delta).abs() < 1e-6
                );
                assert_eq!(pasted.anchors[0].price, source.anchors[0].price);
            }
            None => {
                assert_eq!(
                    result.expect_err("weekly/monthly/yearly need bar spacing"),
                    OverlayClipboardError::InsufficientBarSpacing
                );
                assert_eq!(state_snapshot(&mut vcx, &view), before);
            }
        }
    }

    // 非有限偏移与平移后溢出：拒绝且零副作用。
    let (view, mut vcx) = open_view(cx, make_series(Period::Min1, 10));
    draw(&mut vcx);
    let before = state_snapshot(&mut vcx, &view);
    for offset in [
        PasteOffset::Data {
            time_ms: f64::NAN,
            price: 0.0,
        },
        PasteOffset::Data {
            time_ms: f64::INFINITY,
            price: 0.0,
        },
        PasteOffset::Data {
            time_ms: 0.0,
            price: f64::NAN,
        },
    ] {
        let error = view
            .update(&mut vcx, |view, cx| {
                view.paste_overlays(&clipboard, offset, cx)
            })
            .expect_err("non-finite offset");
        assert_eq!(error, OverlayClipboardError::InvalidOffset);
        assert_eq!(state_snapshot(&mut vcx, &view), before);
    }
    let huge = OverlayClipboard {
        version: 1,
        overlays: vec![
            Overlay::new(
                OverlayId(1),
                OverlayKind::HorizontalLine,
                [DataPoint {
                    time_ms: f64::MAX,
                    price: 100.0,
                }],
            )
            .expect("finite max anchor"),
        ],
    };
    let error = view
        .update(&mut vcx, |view, cx| {
            view.paste_overlays(
                &huge,
                PasteOffset::Data {
                    time_ms: f64::MAX,
                    price: 0.0,
                },
                cx,
            )
        })
        .expect_err("overflowing translation");
    assert_eq!(error, OverlayClipboardError::InvalidOffset);
    assert_eq!(state_snapshot(&mut vcx, &view), before);
}

#[gpui::test]
fn duplicate_selected_uses_ten_bar_offset_and_one_history(cx: &mut TestAppContext) {
    let timestamps = [
        BASE_TS,
        BASE_TS + 10_000,
        BASE_TS + 70_000,
        BASE_TS + 90_000,
        BASE_TS + 150_000,
        BASE_TS + 210_000,
    ];
    let (view, mut vcx) = open_view(cx, series_with_timestamps(Period::Min1, &timestamps));
    draw(&mut vcx);
    let a = create_trend(&mut vcx, &view, 0.0);
    let b = create_horizontal(&mut vcx, &view, 101.0);
    assert!(view.update(&mut vcx, |view, cx| view.set_overlay_locked(b, true, cx)));
    assert!(view.update(&mut vcx, |view, cx| view.select_overlays(
        &[a, b],
        Some(b),
        cx,
    )));
    draw(&mut vcx);
    let plot = snapshot(&mut vcx, &view, |view| {
        view.solved_layout().expect("layout").panes[0].plot
    });
    vcx.simulate_mouse_move(
        point(
            px((plot.left() + plot.width * 0.5) as f32),
            px((plot.top() + plot.height * 0.45) as f32),
        ),
        None,
        GpuiModifiers::none(),
    );
    draw(&mut vcx);
    assert!(snapshot(&mut vcx, &view, |view| view
        .state()
        .crosshair()
        .is_some()));
    let before_history = history_depth(&mut vcx, &view);
    let ids = view
        .update(&mut vcx, |view, cx| view.duplicate_selected_overlays(cx))
        .expect("duplicate");
    assert_eq!(ids.len(), 2);
    assert!(ids.iter().all(|id| *id != a && *id != b));
    let after = overlays(&mut vcx, &view);
    assert_eq!(after.len(), 4);
    let original_a = after
        .iter()
        .find(|overlay| overlay.id == a)
        .expect("original a");
    let duplicate_a = after
        .iter()
        .find(|overlay| overlay.id == ids[0])
        .expect("duplicate a");
    assert!(
        (duplicate_a.anchors[0].time_ms - original_a.anchors[0].time_ms - 600_000.0).abs() < 1e-6
    );
    assert!(
        (duplicate_a.anchors[1].time_ms - original_a.anchors[1].time_ms - 600_000.0).abs() < 1e-6
    );
    assert_eq!(duplicate_a.anchors[0].price, original_a.anchors[0].price);
    assert_eq!(duplicate_a.anchors[1].price, original_a.anchors[1].price);
    assert!(!duplicate_a.locked);
    let duplicate_b = after
        .iter()
        .find(|overlay| overlay.id == ids[1])
        .expect("duplicate b");
    assert!(!duplicate_b.locked);
    assert_eq!(duplicate_b.anchors[0].price, 101.0);
    assert_eq!(selected(&mut vcx, &view), ids);
    assert_eq!(primary(&mut vcx, &view), Some(ids[1]));
    assert_eq!(history_depth(&mut vcx, &view), (before_history.0 + 1, 0));
    assert!(view.update(&mut vcx, |view, cx| view.undo(cx)));
    assert_eq!(overlays(&mut vcx, &view).len(), 2);
    assert_eq!(selected(&mut vcx, &view), vec![a, b]);

    // 无选择时再制返回错误且零副作用。
    assert!(view.update(&mut vcx, |view, cx| view.clear_overlay_selection(cx)));
    let before = state_snapshot(&mut vcx, &view);
    assert_eq!(
        view.update(&mut vcx, |view, cx| view.duplicate_selected_overlays(cx))
            .expect_err("no selection"),
        OverlayClipboardError::InvalidClipboard
    );
    assert_eq!(state_snapshot(&mut vcx, &view), before);

    // 1 根 bar 的再制回退 nominal_ms ×10；周/月/年无名义跨度返回 InsufficientBarSpacing。
    for (period, fallback) in [
        (Period::Min1, Some(600_000.0)),
        (Period::Day1, Some(864_000_000.0)),
        (Period::Week1, None),
        (Period::Month1, None),
        (Period::Year1, None),
    ] {
        let (view, mut vcx) = open_view(cx, make_series(period, 1));
        draw(&mut vcx);
        let original = create_horizontal(&mut vcx, &view, 102.0);
        assert!(view.update(&mut vcx, |view, cx| view.select_overlays(
            &[original],
            Some(original),
            cx,
        )));
        let before = state_snapshot(&mut vcx, &view);
        let original_time = overlay_by_id(&mut vcx, &view, original).anchors[0].time_ms;
        let result = view.update(&mut vcx, |view, cx| view.duplicate_selected_overlays(cx));
        match fallback {
            Some(delta) => {
                let ids = result.expect("nominal duplicate fallback");
                let pasted = overlay_by_id(&mut vcx, &view, ids[0]);
                assert!((pasted.anchors[0].time_ms - (original_time + delta)).abs() < 1e-6);
                assert_eq!(pasted.anchors[0].price, 102.0);
            }
            None => {
                assert_eq!(
                    result.expect_err("weekly/monthly/yearly need bar spacing"),
                    OverlayClipboardError::InsufficientBarSpacing
                );
                assert_eq!(state_snapshot(&mut vcx, &view), before);
            }
        }
    }
}

#[gpui::test]
fn clipboard_hotkeys_use_platform_primary_modifier(cx: &mut TestAppContext) {
    let (view, mut vcx) = open_view(cx, make_series(Period::Min1, 160));
    draw(&mut vcx);
    click_plot_to_focus(&mut vcx, &view);
    let a = create_horizontal(&mut vcx, &view, 101.0);
    let b = create_trend(&mut vcx, &view, 0.0);
    draw(&mut vcx);

    // 普通 c / 非主修饰键不触发默认编辑绑定。
    vcx.simulate_keystrokes("c");
    vcx.simulate_keystrokes(&non_primary_keystroke("c"));
    vcx.simulate_keystrokes(&non_primary_keystroke("v"));
    draw(&mut vcx);
    assert_eq!(overlays(&mut vcx, &view).len(), 2);
    assert!(selected(&mut vcx, &view).is_empty());

    vcx.simulate_keystrokes("secondary-a");
    draw(&mut vcx);
    assert_eq!(selected(&mut vcx, &view), vec![a, b]);
    vcx.simulate_keystrokes("secondary-c");
    draw(&mut vcx);
    assert_eq!(overlays(&mut vcx, &view).len(), 2);
    vcx.simulate_keystrokes("v");
    vcx.simulate_keystrokes(&non_primary_keystroke("v"));
    draw(&mut vcx);
    assert_eq!(overlays(&mut vcx, &view).len(), 2);
    vcx.simulate_keystrokes("secondary-v");
    draw(&mut vcx);
    assert_eq!(overlays(&mut vcx, &view).len(), 4);
    let pasted = selected(&mut vcx, &view);
    assert_eq!(pasted.len(), 2);
    assert!(pasted.iter().all(|id| *id != a && *id != b));
    vcx.simulate_keystrokes("secondary-d");
    draw(&mut vcx);
    assert_eq!(overlays(&mut vcx, &view).len(), 6);
    vcx.simulate_keystrokes("delete");
    draw(&mut vcx);
    assert_eq!(overlays(&mut vcx, &view).len(), 4);
    vcx.simulate_keystrokes("secondary-a");
    vcx.simulate_keystrokes("secondary-x");
    draw(&mut vcx);
    assert!(overlays(&mut vcx, &view).is_empty());
    vcx.simulate_keystrokes("secondary-v");
    draw(&mut vcx);
    assert_eq!(overlays(&mut vcx, &view).len(), 4);
    vcx.simulate_keystrokes("backspace");
    draw(&mut vcx);
    assert!(overlays(&mut vcx, &view).is_empty());
}

#[gpui::test]
fn clipboard_hotkeys_respect_custom_bindings(cx: &mut TestAppContext) {
    let custom = HotkeyBindings::new().with_custom_binding(
        CustomHotkeyBinding::new(
            "app.copy",
            HotkeyKey::Character('c'),
            primary_core_modifiers(),
        )
        .expect("valid custom binding"),
    );
    let (view, mut vcx) = open_view_with_hotkeys(cx, make_series(Period::Min1, 120), custom);
    draw(&mut vcx);
    let events = install_listener(&mut vcx, &view);
    click_plot_to_focus(&mut vcx, &view);
    let a = create_horizontal(&mut vcx, &view, 101.0);
    let b = create_trend(&mut vcx, &view, 0.0);
    assert!(view.update(&mut vcx, |view, cx| view.select_overlays(
        &[a, b],
        Some(b),
        cx,
    )));
    vcx.simulate_keystrokes("secondary-c");
    draw(&mut vcx);
    assert!(take_events(&events).iter().any(|event| matches!(
        event,
        ChartEvent::CustomHotkey { id } if id == "app.copy"
    )));
    vcx.simulate_keystrokes("secondary-v");
    draw(&mut vcx);
    assert_eq!(
        overlays(&mut vcx, &view).len(),
        2,
        "custom binding wins and default copy did not run"
    );

    let explicit = HotkeyBindings::new().with_binding(
        HotkeyKey::Character('c'),
        primary_core_modifiers(),
        HotkeyAction::ToggleTheme,
    );
    let (view, mut vcx) = open_view_with_hotkeys(cx, make_series(Period::Min1, 120), explicit);
    draw(&mut vcx);
    click_plot_to_focus(&mut vcx, &view);
    let a = create_horizontal(&mut vcx, &view, 101.0);
    let b = create_trend(&mut vcx, &view, 0.0);
    assert!(view.update(&mut vcx, |view, cx| view.select_overlays(
        &[a, b],
        Some(b),
        cx,
    )));
    let before_theme = snapshot(&mut vcx, &view, |view| view.is_light_theme());
    vcx.simulate_keystrokes("secondary-c");
    draw(&mut vcx);
    assert_ne!(
        snapshot(&mut vcx, &view, |view| view.is_light_theme()),
        before_theme
    );
    vcx.simulate_keystrokes("secondary-v");
    draw(&mut vcx);
    assert_eq!(
        overlays(&mut vcx, &view).len(),
        2,
        "explicit action binding wins and default copy did not run"
    );
}
