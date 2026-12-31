#![cfg(feature = "gpui-test-support")]
//! P1 公共 API 无头测试：运行时指标/Overlay 操作、边界自动翻页、视口与坐标便利 API。

use std::future::pending;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    Bar, BoxFuture, DataLoader, DataPoint, IndicatorId, IndicatorKey, IndicatorKind, InputEvent,
    Key, LoadApply, LoadError, LoadKind, LoadRequest, LoadResponse, LoadStatus, Modifiers,
    MouseButton, OverlayColor, OverlayId, OverlayKind, OverlayLineStyle, OverlayStyle, PaneId,
    PaneKind, Period, Point as CorePoint, RequestTicket, Series, SymbolId, Theme, Viewport,
    auto_follow_right, clamp_viewport, visible_range, x_to_index,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const SYMBOL: &str = "P1-API";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn symbol() -> SymbolId {
    SymbolId(SYMBOL.to_owned())
}

fn bar(ts: i64, seed: usize) -> Bar {
    let open = 100.0 + (seed % 17) as f64 * 0.25;
    let close = open + if seed.is_multiple_of(2) { 0.35 } else { -0.15 };
    Bar {
        ts,
        open,
        high: open.max(close) + 0.2,
        low: open.min(close) - 0.2,
        close,
        volume: 1_000.0 + seed as f64,
    }
}

fn bars_from(start_ts: i64, count: usize) -> Vec<Bar> {
    (0..count)
        .map(|index| bar(start_ts + index as i64 * STEP, index))
        .collect()
}

fn series_from(start_ts: i64, count: usize) -> Series {
    Series::from_closed(symbol(), Period::Min1, bars_from(start_ts, count))
        .expect("valid deterministic bar fixture")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn viewport(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Viewport {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()))
}

struct CountingPendingLoader {
    calls: Arc<AtomicUsize>,
}

impl DataLoader for CountingPendingLoader {
    fn load(&self, _req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Box::pin(pending())
    }
}

fn latest_ticket(generation: u64, limit: usize) -> RequestTicket {
    RequestTicket {
        generation,
        kind: LoadKind::Latest,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: None,
            limit,
        },
    }
}

fn older_ticket(generation: u64, oldest_ts: i64, limit: usize) -> RequestTicket {
    RequestTicket {
        generation,
        kind: LoadKind::Older,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: Some(oldest_ts),
            limit,
        },
    }
}

#[gpui::test]
fn runtime_indicators_create_update_remove_and_sync_values(cx: &mut TestAppContext) {
    let series = series_from(BASE_TS, 80);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let main_pane = view.read_with(cx, |view, _| view.layout().panes[0].id);
    assert_eq!(main_pane, PaneId(0));

    let new_id = view
        .update(cx, |view, cx| {
            view.create_indicator(
                main_pane,
                IndicatorKey::default_for(IndicatorKind::Boll),
                cx,
            )
        })
        .expect("valid indicator on a known pane");
    assert_eq!(
        new_id,
        IndicatorId(5),
        "runtime ids continue from the current maximum"
    );
    assert!(view.read_with(cx, |view, _| {
        view.indicators().len() == 6
            && view.indicators().entry(new_id).is_some()
            && view.layout().panes[0].indicators.contains(&new_id)
            && view.indicators().entry(new_id).is_some_and(|entry| {
                entry.outputs().len() == 3
                    && entry.values(0).is_some_and(|values| values.len() == 80)
                    && entry
                        .values(0)
                        .is_some_and(|values| values.iter().any(|v| v.is_finite()))
            })
    }));

    assert!(view.update(cx, |view, cx| {
        view.set_indicator_key(new_id, IndicatorKey::ma(10), cx)
    }));
    assert!(view.read_with(cx, |view, _| {
        view.indicators().entry(new_id).is_some_and(|entry| {
            entry.builtin_key() == Some(&IndicatorKey::ma(10))
                && entry.outputs().len() == 1
                && entry
                    .values(0)
                    .is_some_and(|values| values.iter().take(9).all(|v| v.is_nan()))
        })
    }));
    assert!(view.update(cx, |view, cx| { view.open_param_dialog(new_id, cx) }));
    assert!(view.read_with(cx, |view, _| view.param_dialog().is_some()));
    assert!(!view.update(cx, |view, cx| {
        view.set_indicator_key(new_id, IndicatorKey::ma(10), cx)
    }));
    assert!(view.update(cx, |view, cx| view.confirm_param_dialog(cx)));
    assert!(view.read_with(cx, |view, _| view.param_dialog().is_none()));
    assert!(view.update(cx, |view, cx| view.remove_indicator(new_id, cx)));
    assert!(view.read_with(cx, |view, _| {
        view.indicators().len() == 5
            && view.param_dialog().is_none()
            && !view.layout().panes[0].indicators.contains(&new_id)
            && view.indicators().entry(new_id).is_none()
    }));
    assert!(!view.update(cx, |view, cx| view.remove_indicator(new_id, cx)));
    assert!(!view.update(cx, |view, cx| {
        view.set_indicator_key(IndicatorId(999), IndicatorKey::ma(5), cx)
    }));
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.frame_stats().indicator_count),
        5
    );
}

#[gpui::test]
fn runtime_indicator_bad_key_or_pane_is_atomic_and_removing_last_side_indicator_drops_pane(
    cx: &mut TestAppContext,
) {
    let series = series_from(BASE_TS, 60);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let revision = view.read_with(cx, |view, _| view.indicators().revision());
    assert!(view.update(cx, |view, cx| {
        view.create_indicator(PaneId(0), IndicatorKey::ma(0), cx)
            .is_none()
    }));
    assert!(view.update(cx, |view, cx| {
        view.create_indicator(PaneId(99), IndicatorKey::ma(10), cx)
            .is_none()
    }));
    assert_eq!(
        view.read_with(cx, |view, _| view.indicators().revision()),
        revision
    );
    assert!(view.update(cx, |view, cx| view.remove_indicator(IndicatorId(2), cx)));
    assert!(view.read_with(cx, |view, _| {
        view.layout().panes.len() == 3
            && !view.layout().panes.iter().any(|pane| pane.id == PaneId(1))
            && view
                .layout()
                .panes
                .iter()
                .all(|pane| pane.id == PaneId(0) || matches!(pane.kind, PaneKind::Indicator(_)))
    }));
    draw(cx);
    assert_eq!(
        view.read_with(cx, |view, _| view.frame_stats().pane_count),
        3
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.frame_stats().indicator_count),
        4
    );
    assert!(view.update(cx, |view, cx| view.remove_indicator(IndicatorId(4), cx)));
    assert_eq!(view.read_with(cx, |view, _| view.layout().panes.len()), 2);
    assert!(view.update(cx, |view, cx| view.remove_indicator(IndicatorId(0), cx)));
    assert!(view.update(cx, |view, cx| view.remove_indicator(IndicatorId(1), cx)));
    assert!(view.update(cx, |view, cx| view.remove_indicator(IndicatorId(3), cx)));
    assert_eq!(view.read_with(cx, |view, _| view.layout().panes.len()), 1);
    assert!(matches!(
        view.read_with(cx, |view, _| view.layout().panes[0].kind),
        PaneKind::Main
    ));
}

#[gpui::test]
fn runtime_overlay_create_and_style_update_respect_validation_lock_and_selection(
    cx: &mut TestAppContext,
) {
    let series = series_from(BASE_TS, 100);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    draw(cx);
    let ts = BASE_TS + 10 * STEP;
    let anchors = [
        DataPoint {
            time_ms: ts as f64,
            price: 101.0,
        },
        DataPoint {
            time_ms: (ts + 5 * STEP) as f64,
            price: 103.0,
        },
    ];
    let id = view
        .update(cx, |view, cx| {
            view.create_overlay(OverlayKind::TrendLine, anchors, cx)
        })
        .expect("valid anchors");
    assert_eq!(id, OverlayId(1));
    assert!(view.read_with(cx, |view, _| {
        view.overlays().len() == 1
            && view.selected_overlay().is_none()
            && view.active_overlay_tool().is_none()
            && view
                .overlay(id)
                .is_some_and(|overlay| overlay.visible && !overlay.locked)
    }));
    let bad = view.update(cx, |view, cx| {
        view.create_overlay(
            OverlayKind::Ray,
            [DataPoint {
                time_ms: ts as f64,
                price: 101.0,
            }],
            cx,
        )
    });
    assert!(bad.is_err());
    assert_eq!(view.read_with(cx, |view, _| view.overlays().len()), 1);

    let style = OverlayStyle {
        color: OverlayColor::Palette(2),
        line_width: 2.5,
        line_style: OverlayLineStyle::Dashed,
        fill: false,
        show_labels: false,
    };
    assert!(view.update(cx, |view, cx| view.set_overlay_style(id, style, cx)));
    assert_eq!(
        view.read_with(cx, |view, _| view.overlay(id).map(|o| o.style)),
        Some(style)
    );
    let mut invalid = style;
    invalid.line_width = f64::NAN;
    assert!(!view.update(cx, |view, cx| view.set_overlay_style(id, invalid, cx)));
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(id, true, cx)));
    assert!(!view.update(cx, |view, cx| view.set_overlay_style(id, style, cx)));
    let next = view
        .update(cx, |view, cx| {
            view.create_overlay(OverlayKind::Rect, anchors, cx)
        })
        .expect("second valid overlay");
    assert_eq!(next, OverlayId(2));
    assert_eq!(view.read_with(cx, |view, _| view.overlays().len()), 2);
}

#[gpui::test]
fn auto_paging_loads_once_at_left_edge_rearms_after_leaving_and_keeps_manual_retry(
    cx: &mut TestAppContext,
) {
    let mut config = ChartConfig::single_pane();
    config.load_page_size = 50;
    let initial = series_from(BASE_TS, 300);
    let calls = Arc::new(AtomicUsize::new(0));
    let loader = Arc::new(CountingPendingLoader {
        calls: Arc::clone(&calls),
    });
    let (view, cx) =
        cx.add_window_view(|_window, cx| KLineChartView::new(initial, config, Theme::dark(), cx));
    draw(cx);
    view.update(cx, |view, _| view.set_loader(loader.clone()));
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    cx.run_until_parked();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let generation = view.read_with(cx, |view, _| view.loader_generation());
    let applied = view.update(cx, |view, cx| {
        view.apply_load_result(
            &latest_ticket(generation, 50),
            Ok(LoadResponse {
                turnover: None,
                bars: bars_from(BASE_TS, 300),
                has_more_older: true,
            }),
            cx,
        )
    });
    assert_eq!(
        applied,
        LoadApply::Replaced {
            has_more_older: true
        }
    );
    draw(cx);
    let (pane, len, vp, plot) = view.read_with(cx, |view, _| {
        (
            view.layout().panes[0].id,
            view.series().len(),
            view.viewport(),
            view.solved_layout().expect("draw solved layout").panes[0].plot,
        )
    });
    assert!(!view.read_with(cx, |view, _| view.is_loading_older()));
    let desired = Viewport { right: 0.0, ..vp };
    let expected_left = clamp_viewport(desired, len, plot.width);
    assert!(expected_left.right > 0.0);
    // A real left-button drag to the left edge arms and triggers exactly one older request.
    let start = CorePoint {
        x: plot.left() + plot.width * 0.25,
        y: plot.top() + plot.height * 0.5,
    };
    let drag_px = (vp.right - expected_left.right) * vp.bar_width + 2.0;
    assert!(view.update(cx, |view, cx| {
        view.handle_input_event(
            InputEvent::MouseDown {
                pos: start,
                button: MouseButton::Left,
                modifiers: Default::default(),
            },
            cx,
        )
    }));
    assert!(view.update(cx, |view, cx| {
        view.handle_input_event(
            InputEvent::MouseMove {
                pos: CorePoint {
                    x: start.x + drag_px,
                    y: start.y,
                },
                pressed: Some(MouseButton::Left),
            },
            cx,
        )
    }));
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.is_loading_older()));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!((viewport(cx, &view).right - expected_left.right).abs() < 1e-9);
    assert!(!view.read_with(cx, |view, _| view.state().auto_follow()));
    let _ = view.update(cx, |view, cx| {
        view.handle_input_event(
            InputEvent::MouseUp {
                pos: CorePoint {
                    x: start.x + drag_px,
                    y: start.y,
                },
                button: MouseButton::Left,
            },
            cx,
        )
    });
    assert_eq!(
        view.read_with(cx, |view, _| view.loader_generation()),
        generation
    );
    // Still at the left edge and already in flight: no duplicate request.
    view.update(cx, |view, cx| view.set_viewport(desired, cx));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    let oldest = view.read_with(cx, |view, _| view.series().get(0).unwrap().ts);
    let older = view.update(cx, |view, cx| {
        view.apply_load_result(
            &older_ticket(generation, oldest, 50),
            Ok(LoadResponse {
                turnover: None,
                bars: bars_from(BASE_TS - 50 * STEP, 50),
                has_more_older: true,
            }),
            cx,
        )
    });
    assert_eq!(applied_pages(&older), (50, true));
    let after_prepend = viewport(cx, &view);
    assert_eq!(after_prepend.right, expected_left.right + 50.0);
    draw(cx);
    // A keyboard pan back to the left boundary re-arms and requests the next page.
    let consumed = view.update(cx, |view, cx| {
        view.handle_input_event(
            InputEvent::Key {
                key: Key::Home,
                modifiers: Modifiers::default(),
            },
            cx,
        )
    });
    cx.run_until_parked();
    assert!(consumed);
    assert!(view.read_with(cx, |view, _| view.is_loading_older()));
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    let at_edge = viewport(cx, &view);
    assert!((at_edge.right - expected_left.right).abs() < 1e-9);
    let _ = view.update(cx, |view, cx| {
        view.handle_input_event(
            InputEvent::Key {
                key: Key::Home,
                modifiers: Modifiers::default(),
            },
            cx,
        )
    });
    assert_eq!(
        calls.load(Ordering::SeqCst),
        3,
        "same edge visit must not re-request"
    );
    // A failed automatic page enters Error; leaving and returning must not auto-retry.
    let oldest_after_prepend = view.read_with(cx, |view, _| view.series().get(0).unwrap().ts);
    let failed = view.update(cx, |view, cx| {
        view.apply_load_result(
            &older_ticket(generation, oldest_after_prepend, 50),
            Err(LoadError::new("offline", true)),
            cx,
        )
    });
    assert_eq!(failed, LoadApply::Failed { retryable: true });
    assert_eq!(
        view.read_with(cx, |view, _| view.load_status().clone()),
        LoadStatus::Error {
            message: "offline".to_owned(),
            retryable: true
        }
    );
    assert!(view.update(cx, |view, cx| {
        view.scroll_by_distance(pane, plot.width * 0.5, cx)
    }));
    draw(cx);
    let _ = view.update(cx, |view, cx| {
        view.handle_input_event(
            InputEvent::Key {
                key: Key::Home,
                modifiers: Modifiers::default(),
            },
            cx,
        )
    });
    assert_eq!(
        calls.load(Ordering::SeqCst),
        3,
        "Error requires explicit retry, not an auto retry loop"
    );
    assert!(!view.read_with(cx, |view, _| view.is_loading_older()));
}

fn applied_pages(applied: &LoadApply) -> (usize, bool) {
    match applied {
        LoadApply::Prepended {
            count,
            has_more_older,
        } => (*count, *has_more_older),
        other => panic!("expected a prepended result, got {other:?}"),
    }
}

#[gpui::test]
fn viewport_convenience_apis_scroll_zoom_convert_and_visible_range(cx: &mut TestAppContext) {
    let series = series_from(BASE_TS, 200);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    draw(cx);
    let (pane, len, vp, plot_width) = view.read_with(cx, |view, _| {
        (
            view.layout().panes[0].id,
            view.series().len(),
            view.viewport(),
            view.solved_layout().expect("draw solved layout").panes[0]
                .plot
                .width,
        )
    });
    let from_auto = vp.right;
    assert!(view.update(cx, |view, cx| view.scroll_by_distance(
        pane,
        -plot_width * 0.5,
        cx
    )));
    let panned = viewport(cx, &view);
    let expected = clamp_viewport(
        Viewport {
            right: from_auto - (plot_width * 0.5) / vp.bar_width,
            ..vp
        },
        len,
        plot_width,
    );
    assert!((panned.right - expected.right).abs() < 1e-9);
    assert!(!view.read_with(cx, |view, _| view.state().auto_follow()));
    assert!(view.update(cx, |view, cx| view.scroll_to_data_index(pane, 50.0, cx)));
    let centered_expected = clamp_viewport(
        Viewport {
            right: 50.0 + plot_width / panned.bar_width / 2.0,
            ..panned
        },
        len,
        plot_width,
    );
    assert!((viewport(cx, &view).right - centered_expected.right).abs() < 1e-9);
    let target_ts = (BASE_TS + 70 * STEP) as f64;
    assert!(view.update(cx, |view, cx| view.scroll_to_timestamp(pane, target_ts, cx)));
    let ts_expected = clamp_viewport(
        Viewport {
            right: 70.0 + plot_width / panned.bar_width / 2.0,
            ..panned
        },
        len,
        plot_width,
    );
    assert!((viewport(cx, &view).right - ts_expected.right).abs() < 1e-9);
    let anchor_index = 70.0;
    let center_x = view.read_with(cx, |view, _| {
        view.convert_to_pixel(pane, anchor_index, 100.0)
            .expect("valid conversion")
            .x
    });
    assert!(view.update(cx, |view, cx| {
        view.zoom_at_coordinate(pane, 2.0, center_x, cx)
    }));
    let zoomed = viewport(cx, &view);
    assert!((zoomed.bar_width - panned.bar_width * 2.0).abs() < 1e-9);
    let plot = view.read_with(cx, |view, _| {
        view.solved_layout().expect("layout").panes[0].plot
    });
    let anchor_after = x_to_index(&zoomed, center_x, plot);
    assert!(
        (anchor_after - anchor_index).abs() < 0.6,
        "anchor remains under the same x after clamp"
    );
    assert!(view.update(cx, |view, cx| view.scroll_to_real_time(cx)));
    let realtime = viewport(cx, &view);
    let expected_realtime = auto_follow_right(
        len,
        realtime.bar_width,
        plot_width,
        realtime.right_padding_ratio,
    );
    assert!((realtime.right - expected_realtime).abs() < 1e-9);
    assert!(view.read_with(cx, |view, _| view.state().auto_follow()));
    assert!(view.update(cx, |view, cx| view.zoom_at_data_index(pane, 0.5, 150.0, cx)));
    assert!((viewport(cx, &view).bar_width - realtime.bar_width * 0.5).abs() < 1e-9);
    assert!(view.update(cx, |view, cx| {
        view.zoom_at_timestamp(pane, 2.0, target_ts, cx)
    }));
    assert!((viewport(cx, &view).bar_width - realtime.bar_width).abs() < 1e-9);

    // Coordinate conversion round trips through the current viewport and price scale.
    let pixel = view.read_with(cx, |view, _| {
        view.convert_to_pixel(pane, 23.25, 102.0)
            .expect("coordinate pixel")
    });
    assert!(pixel.x.is_finite() && pixel.y.is_finite());
    let coord = view.read_with(cx, |view, _| {
        view.convert_from_pixel(pane, pixel)
            .expect("coordinate roundtrip")
    });
    assert!((coord.index - 23.25).abs() < 1e-9);
    assert!((coord.price - 102.0).abs() < 1e-9);
    let ts_pixel = view.read_with(cx, |view, _| {
        view.convert_timestamp_to_pixel(pane, (BASE_TS + 12 * STEP) as f64, 101.0)
            .expect("timestamp pixel")
    });
    let index_pixel = view.read_with(cx, |view, _| {
        view.convert_to_pixel(pane, 12.0, 101.0)
            .expect("index pixel")
    });
    assert!((ts_pixel.x - index_pixel.x).abs() < 1e-9);
    assert!((ts_pixel.y - index_pixel.y).abs() < 1e-9);
    assert!(view.read_with(cx, |view, _| {
        view.convert_to_pixel(pane, f64::NAN, 1.0).is_none()
    }));
    assert!(view.read_with(cx, |view, _| {
        view.convert_from_pixel(
            pane,
            klinegp_core::Point {
                x: f64::NAN,
                y: 0.0,
            },
        )
        .is_none()
    }));
    assert!(view.read_with(cx, |view, _| {
        view.convert_to_pixel(PaneId(99), 0.0, 1.0).is_none()
    }));

    let range = view.read_with(cx, |view, _| {
        view.visible_range(pane).expect("visible range")
    });
    let expected_range = visible_range(&viewport(cx, &view), plot, len);
    assert_eq!(range, expected_range);
    assert!(view.read_with(cx, |view, _| view.visible_range(PaneId(99)).is_none()));
}
