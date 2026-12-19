#![cfg(feature = "gpui-test-support")]
//! P5 headless GPUI 数据加载与实时接入测试：generation 丢弃、向前翻页、错误重试 UI、
//! push_tick 脏消费、自动跟随边界，以及立即就绪 DataLoader 的异步集成路径。

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::{
    Bar, BoxFuture, DEFAULT_LOAD_LIMIT, DataLoader, DropReason, IndicatorBinding, IndicatorSet,
    Interaction, LoadApply, LoadBannerLayout, LoadError, LoadKind, LoadRequest, LoadResponse,
    LoadStatus, Period, RequestTicket, Series, SymbolId, Theme, Tick, TickOutcome, Viewport,
    auto_follow_right, clamp_viewport, index_to_x,
};
use klinegp_gpui::{ChartConfig, FrameStats, KLineChartView};

const SYMBOL: &str = "P5-DATA";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn symbol() -> SymbolId {
    SymbolId(SYMBOL.to_owned())
}

fn bar(ts: i64, seed: usize) -> Bar {
    let open = 100.0 + (seed % 23) as f64 * 0.5;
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

fn series_from(start_ts: i64, count: usize, period: Period) -> Series {
    Series::from_closed(symbol(), period, bars_from(start_ts, count))
        .expect("valid deterministic bar fixture")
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

fn status(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> LoadStatus {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.load_status().clone()))
}

fn generation(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> u64 {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.loader_generation()))
}

fn viewport(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Viewport {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()))
}

fn frame_stats(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> FrameStats {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()))
}

fn banner(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<LoadBannerLayout> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.load_banner_layout().cloned()))
}

fn indicator_values(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Vec<Vec<Vec<f64>>> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.indicators()
                .entries()
                .iter()
                .map(|entry| {
                    (0..entry.outputs().len())
                        .map(|output| entry.values(output).unwrap_or(&[]).to_vec())
                        .collect()
                })
                .collect()
        })
    })
}

fn rebuild_indicators(bindings: &[IndicatorBinding], series: &Series) -> Vec<Vec<Vec<f64>>> {
    let mut set = IndicatorSet::from_bindings(bindings);
    set.rebuild_all(series);
    set.entries()
        .iter()
        .map(|entry| {
            (0..entry.outputs().len())
                .map(|output| entry.values(output).unwrap_or(&[]).to_vec())
                .collect()
        })
        .collect()
}

fn assert_indicator_values_match(actual: &[Vec<Vec<f64>>], expected: &[Vec<Vec<f64>>]) {
    assert_eq!(actual.len(), expected.len(), "indicator entry count");
    for (entry, (actual_entry, expected_entry)) in actual.iter().zip(expected.iter()).enumerate() {
        assert_eq!(
            actual_entry.len(),
            expected_entry.len(),
            "entry {entry} output count"
        );
        for (output, (actual_values, expected_values)) in
            actual_entry.iter().zip(expected_entry.iter()).enumerate()
        {
            assert_eq!(
                actual_values.len(),
                expected_values.len(),
                "entry {entry} output {output} length"
            );
            for (index, (left, right)) in
                actual_values.iter().zip(expected_values.iter()).enumerate()
            {
                let same = left.to_bits() == right.to_bits()
                    || (left.is_nan() && right.is_nan())
                    || (left - right).abs() <= 1e-9;
                assert!(
                    same,
                    "entry {entry} output {output} index {index}: {left} vs {right}"
                );
            }
        }
    }
}

/// 永不完成的 loader：让 async 任务停在等待态，测试用同步 `apply_load_result` 驱动状态机。
struct PendingLoader;

impl DataLoader for PendingLoader {
    fn load(&self, _req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        Box::pin(std::future::pending())
    }
}

/// 立即就绪的脚本化 loader：记录请求并按 FIFO 交回预置结果。
struct QueueLoader {
    calls: Mutex<Vec<LoadRequest>>,
    responses: Mutex<VecDeque<Result<LoadResponse, LoadError>>>,
}

impl QueueLoader {
    fn new(responses: impl IntoIterator<Item = Result<LoadResponse, LoadError>>) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            responses: Mutex::new(responses.into_iter().collect()),
        }
    }

    fn calls(&self) -> Vec<LoadRequest> {
        self.calls
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }
}

impl DataLoader for QueueLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push(req);
        }
        let response = self
            .responses
            .lock()
            .ok()
            .and_then(|mut responses| responses.pop_front())
            .unwrap_or_else(|| {
                Err(LoadError::new(
                    "queue loader has no scripted response",
                    false,
                ))
            });
        Box::pin(async move { response })
    }
}

#[gpui::test]
fn stale_response_after_switch_period_is_discarded_then_new_response_replaces(
    cx: &mut TestAppContext,
) {
    let mut config = ChartConfig::single_pane();
    config.load_page_size = 16;
    let initial = series_from(BASE_TS, 40, Period::Min1);
    let (view, cx) =
        cx.add_window_view(|_window, cx| KLineChartView::new(initial, config, Theme::dark(), cx));
    draw(cx);
    let initial_vp = viewport(cx, &view);
    assert_eq!(generation(cx, &view), 0);

    view.update(cx, |view, _| view.set_loader(Arc::new(PendingLoader)));
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    assert_eq!(status(cx, &view), LoadStatus::Loading);
    assert_eq!(generation(cx, &view), 1);
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.is_loading_latest())));
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.series().len())),
        40
    );
    draw(cx);
    let loading_banner = banner(cx, &view).expect("Loading status draws a banner");
    assert_eq!(loading_banner.text, "加载中…");
    assert!(loading_banner.retry_rect.is_none());

    let old_ticket = RequestTicket {
        generation: 1,
        kind: LoadKind::Latest,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: None,
            limit: 16,
        },
    };

    assert!(view.update(cx, |view, cx| view.switch_period(Period::Min5, cx)));
    assert_eq!(generation(cx, &view), 2);
    assert_eq!(status(cx, &view), LoadStatus::Loading);
    assert_eq!(viewport(cx, &view).right, 0.0);
    assert_eq!(viewport(cx, &view).bar_width, initial_vp.bar_width);
    assert_eq!(
        viewport(cx, &view).right_padding_ratio,
        initial_vp.right_padding_ratio
    );
    assert!(cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.state().auto_follow()
                && view.series().is_empty()
                && view.series().period() == Period::Min5
                && view.series().symbol() == &symbol()
                && !view.has_more_older()
                && view.is_loading_latest()
                && !view.is_loading_older()
        })
    }));
    draw(cx);
    let revision_before_stale =
        cx.update(|_, cx| view.read_with(cx, |view, _| view.state().revision()));
    let indicator_revision_before_stale =
        cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().revision()));

    let stale_result = view.update(cx, |view, cx| {
        view.apply_load_result(
            &old_ticket,
            Ok(LoadResponse {
                turnover: None,
                bars: bars_from(BASE_TS, 40),
                has_more_older: true,
            }),
            cx,
        )
    });
    assert_eq!(
        stale_result,
        LoadApply::Stale,
        "old generation must be stale"
    );
    assert_eq!(status(cx, &view), LoadStatus::Loading);
    assert_eq!(generation(cx, &view), 2);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.series().len())),
        0
    );
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.has_more_older())));
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.state().revision())),
        revision_before_stale
    );
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().revision())),
        indicator_revision_before_stale
    );

    let new_ticket = RequestTicket {
        generation: 2,
        kind: LoadKind::Latest,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min5,
            before_ts: None,
            limit: 16,
        },
    };
    let applied = view.update(cx, |view, cx| {
        view.apply_load_result(
            &new_ticket,
            Ok(LoadResponse {
                turnover: None,
                bars: bars_from(BASE_TS + 500 * STEP, 15),
                has_more_older: false,
            }),
            cx,
        )
    });
    assert_eq!(
        applied,
        LoadApply::Replaced {
            has_more_older: false
        }
    );
    assert_eq!(status(cx, &view), LoadStatus::Loaded);
    assert_eq!(generation(cx, &view), 2);
    assert!(cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.series().len() == 15
                && view.series().period() == Period::Min5
                && view.series().symbol() == &symbol()
                && view.state().auto_follow()
                && !view.has_more_older()
        })
    }));
    draw(cx);
    let solved = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout().expect("draw solves a layout")
        })
    });
    let plot_width = solved.panes[0].plot.width;
    let final_vp = viewport(cx, &view);
    assert_eq!(final_vp.bar_width, initial_vp.bar_width);
    assert_eq!(final_vp.right_padding_ratio, initial_vp.right_padding_ratio);
    let target = auto_follow_right(
        15,
        final_vp.bar_width,
        plot_width,
        final_vp.right_padding_ratio,
    );
    assert!(
        (final_vp.right - target).abs() < 1e-9,
        "auto-follow snaps to replacement"
    );
    assert!(view.read_with(cx, |view, _| {
        view.load_retry_rect().is_none() && view.load_banner_layout().is_none()
    }));
}

#[gpui::test]
fn older_pages_prepend_keep_history_geometry_crosshair_and_indicators(cx: &mut TestAppContext) {
    let config = ChartConfig {
        bar_width: 24.0,
        ..ChartConfig::default()
    };
    let bindings = config.indicators.clone();
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            Series::new(symbol(), Period::Min1),
            config,
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    view.update(cx, |view, _| view.set_loader(Arc::new(PendingLoader)));
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    let generation_1 = generation(cx, &view);
    let latest_ticket = RequestTicket {
        generation: generation_1,
        kind: LoadKind::Latest,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: None,
            limit: DEFAULT_LOAD_LIMIT,
        },
    };
    let applied = view.update(cx, |view, cx| {
        view.apply_load_result(
            &latest_ticket,
            Ok(LoadResponse {
                turnover: None,
                bars: bars_from(BASE_TS, 100),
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
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| {
        view.has_more_older() && view.series().len() == 100 && view.series().epoch() == 0
    })));

    let (old_vp, plot) = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            (
                view.viewport(),
                view.solved_layout()
                    .expect("loaded series drawn once")
                    .panes[0]
                    .plot,
            )
        })
    });
    let auto_before = auto_follow_right(
        100,
        old_vp.bar_width,
        plot.width,
        old_vp.right_padding_ratio,
    );
    assert!((old_vp.right - auto_before).abs() < 1e-9);
    let desired = Viewport {
        right: auto_before - 12.0,
        ..old_vp
    };
    let expected_panned = clamp_viewport(desired, 100, plot.width);
    assert!(
        expected_panned.right < auto_before - 1.0,
        "fixture must actually pan away from auto-follow"
    );
    view.update(cx, |view, cx| view.set_viewport(desired, cx));
    draw(cx);
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.state().auto_follow())));
    let vp_before = viewport(cx, &view);
    assert!((vp_before.right - expected_panned.right).abs() < 1e-9);

    cx.simulate_mouse_move(
        screen_point(
            plot.left() + plot.width * 0.5,
            plot.top() + plot.height * 0.5,
        ),
        None,
        Modifiers::none(),
    );
    draw(cx);
    let crosshair_before = cx
        .update(|_, cx| view.read_with(cx, |view, _| view.state().crosshair()))
        .expect("hover over the panned history sets a crosshair");
    assert!(crosshair_before.index < 100);
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.state().auto_follow())));
    let x_before = index_to_x(&vp_before, crosshair_before.index as f64, plot);
    let epoch_before = cx.update(|_, cx| view.read_with(cx, |view, _| view.series().epoch()));
    let generation_before_older = generation(cx, &view);

    assert!(view.update(cx, |view, cx| view.load_older(cx)));
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| {
        view.is_loading_older() && !view.is_loading_latest()
    })));
    assert_eq!(generation(cx, &view), generation_before_older);
    assert!(
        !view.update(cx, |view, cx| view.load_older(cx)),
        "older request in flight must be deduplicated"
    );
    let oldest_before = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.series()
                .get(0)
                .expect("loaded series has a first bar")
                .ts
        })
    });
    let older_ticket = RequestTicket {
        generation: generation_before_older,
        kind: LoadKind::Older,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: Some(oldest_before),
            limit: DEFAULT_LOAD_LIMIT,
        },
    };
    let applied = view.update(cx, |view, cx| {
        view.apply_load_result(
            &older_ticket,
            Ok(LoadResponse {
                turnover: None,
                bars: bars_from(BASE_TS - 25 * STEP, 30),
                has_more_older: true,
            }),
            cx,
        )
    });
    assert_eq!(
        applied,
        LoadApply::Prepended {
            count: 25,
            has_more_older: true
        }
    );
    let (vp_after_apply, crosshair_after_apply, epoch_after) = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            (
                view.viewport(),
                view.state().crosshair(),
                view.series().epoch(),
            )
        })
    });
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.series().len())),
        125
    );
    assert_eq!(epoch_after, epoch_before + 1, "prepend bumps series epoch");
    assert_eq!(vp_after_apply.right, vp_before.right + 25.0);
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.state().auto_follow())));
    let crosshair_after = crosshair_after_apply.expect("prepend keeps crosshair");
    assert_eq!(crosshair_after.index, crosshair_before.index + 25);
    assert_eq!(crosshair_after.y, crosshair_before.y);
    let x_after = index_to_x(&vp_after_apply, crosshair_after.index as f64, plot);
    assert!(
        (x_after - x_before).abs() < 1e-9,
        "the same bar must stay at the same x across the older page: {x_before} vs {x_after}"
    );

    draw(cx);
    let vp_after_draw = viewport(cx, &view);
    assert!((vp_after_draw.right - vp_after_apply.right).abs() < 1e-9);
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.state().auto_follow())));
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.state().crosshair())),
        Some(crosshair_after)
    );
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.has_more_older())));
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.is_loading_older())));
    let actual_indicators = indicator_values(cx, &view);
    assert!(
        actual_indicators
            .iter()
            .all(|entry| { entry.iter().all(|output| output.len() == 125) })
    );
    let expected_indicators = {
        let series = cx.update(|_, cx| view.read_with(cx, |view, _| view.series().clone()));
        rebuild_indicators(&bindings, &series)
    };
    assert_indicator_values_match(&actual_indicators, &expected_indicators);

    // A second page that contains only timestamps already in the series: the controller
    // accepts no bars (count == 0), clears has_more_older, and nothing may move.
    assert!(view.update(cx, |view, cx| view.load_older(cx)));
    assert!(
        !view.update(cx, |view, cx| view.load_older(cx)),
        "second older request is deduplicated while in flight"
    );
    let oldest_after = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.series()
                .get(0)
                .expect("prepended series has a first bar")
                .ts
        })
    });
    assert_eq!(oldest_after, BASE_TS - 25 * STEP);
    let overlap_ticket = RequestTicket {
        generation: generation_before_older,
        kind: LoadKind::Older,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: Some(oldest_after),
            limit: DEFAULT_LOAD_LIMIT,
        },
    };
    let applied_zero = view.update(cx, |view, cx| {
        view.apply_load_result(
            &overlap_ticket,
            Ok(LoadResponse {
                turnover: None,
                bars: bars_from(BASE_TS - 25 * STEP, 25),
                has_more_older: true,
            }),
            cx,
        )
    });
    assert_eq!(
        applied_zero,
        LoadApply::Prepended {
            count: 0,
            has_more_older: false
        }
    );
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| {
        view.series().len() == 125
            && view.series().epoch() == epoch_after
            && !view.has_more_older()
            && view.state().crosshair() == Some(crosshair_after)
            && (view.viewport().right - vp_after_draw.right).abs() < 1e-9
            && !view.state().auto_follow()
            && !view.is_loading_older()
    })));
    assert!(!view.update(cx, |view, cx| view.load_older(cx)));
    draw(cx);
    assert!((viewport(cx, &view).right - vp_after_draw.right).abs() < 1e-9);
}

#[gpui::test]
fn retryable_error_draws_retry_rect_and_a_real_click_restarts_loading(cx: &mut TestAppContext) {
    let mut config = ChartConfig::single_pane();
    config.load_page_size = 32;
    let initial = series_from(BASE_TS, 30, Period::Min1);
    let (view, cx) =
        cx.add_window_view(|_window, cx| KLineChartView::new(initial, config, Theme::dark(), cx));
    draw(cx);
    view.update(cx, |view, _| view.set_loader(Arc::new(PendingLoader)));
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    let first_ticket = RequestTicket {
        generation: 1,
        kind: LoadKind::Latest,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: None,
            limit: 32,
        },
    };
    let failed = view.update(cx, |view, cx| {
        view.apply_load_result(&first_ticket, Err(LoadError::new("network down", true)), cx)
    });
    assert_eq!(failed, LoadApply::Failed { retryable: true });
    assert_eq!(
        status(cx, &view),
        LoadStatus::Error {
            message: "network down".to_owned(),
            retryable: true,
        }
    );
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.series().len())),
        30,
        "a failed latest load keeps the old series"
    );
    draw(cx);
    let retry_rect = cx
        .update(|_, cx| view.read_with(cx, |view, _| view.load_retry_rect()))
        .expect("retryable Error draws a retry hit rect");
    let error_banner = banner(cx, &view).expect("Error draws a banner");
    assert!(error_banner.text.contains("加载失败：network down"));
    assert!(error_banner.text.contains("点击重试"));
    assert_eq!(error_banner.retry_rect, Some(retry_rect));
    let vp_before_click = viewport(cx, &view);

    let click_at = rect_center(retry_rect);
    cx.simulate_mouse_move(click_at, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(click_at, MouseButton::Left, Modifiers::none());
    assert_eq!(status(cx, &view), LoadStatus::Loading);
    assert_eq!(generation(cx, &view), 2);
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.is_loading_latest())));
    assert!(view.read_with(cx, |view, _| view.load_retry_rect().is_none()));
    assert_eq!(viewport(cx, &view).right, vp_before_click.right);
    assert!(!matches!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.interaction())),
        Interaction::Panning { .. }
    ));
    cx.simulate_mouse_up(click_at, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(banner(cx, &view).is_some_and(|banner| banner.text == "加载中…"));

    let retry_ticket = RequestTicket {
        generation: 2,
        kind: LoadKind::Latest,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: None,
            limit: 32,
        },
    };
    let applied = view.update(cx, |view, cx| {
        view.apply_load_result(
            &retry_ticket,
            Ok(LoadResponse {
                turnover: None,
                bars: bars_from(BASE_TS + 500 * STEP, 40),
                has_more_older: false,
            }),
            cx,
        )
    });
    assert_eq!(
        applied,
        LoadApply::Replaced {
            has_more_older: false
        }
    );
    assert_eq!(status(cx, &view), LoadStatus::Loaded);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.series().len())),
        40
    );
    draw(cx);
    assert!(view.read_with(cx, |view, _| {
        view.load_retry_rect().is_none() && view.load_banner_layout().is_none()
    }));
}

#[gpui::test]
fn non_retryable_error_has_no_retry_rect_and_retry_load_returns_false(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_from(BASE_TS, 20, Period::Min1),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    view.update(cx, |view, _| view.set_loader(Arc::new(PendingLoader)));
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    let ticket = RequestTicket {
        generation: 1,
        kind: LoadKind::Latest,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: None,
            limit: DEFAULT_LOAD_LIMIT,
        },
    };
    let failed = view.update(cx, |view, cx| {
        view.apply_load_result(&ticket, Err(LoadError::new("symbol not found", false)), cx)
    });
    assert_eq!(failed, LoadApply::Failed { retryable: false });
    draw(cx);
    let error_banner = banner(cx, &view).expect("non-retryable Error still shows text");
    assert!(error_banner.text.contains("symbol not found"));
    assert!(!error_banner.text.contains("点击重试"));
    assert!(error_banner.retry_rect.is_none());
    assert!(view.read_with(cx, |view, _| view.load_retry_rect().is_none()));
    let generation_before = generation(cx, &view);
    assert!(!view.update(cx, |view, cx| view.retry_load(cx)));
    assert_eq!(
        status(cx, &view),
        LoadStatus::Error {
            message: "symbol not found".to_owned(),
            retryable: false,
        }
    );
    assert_eq!(generation(cx, &view), generation_before);
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| !view.is_loading_latest())));
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.load_retry_rect().is_none()));
}

#[gpui::test]
fn push_tick_marks_dirty_once_and_draw_consumes_three_updates(cx: &mut TestAppContext) {
    let config = ChartConfig::default();
    let bindings = config.indicators.clone();
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_from(BASE_TS, 100, Period::Min1),
            config,
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let baseline = frame_stats(cx, &view);
    assert_eq!(baseline.realtime_updates, 0);
    assert!(!baseline.dirty_consumed);
    let baseline_revision = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            (
                view.state().revision(),
                view.viewport(),
                view.series().revision(),
            )
        })
    });

    // A tick one bucket at or before the last closed bar is Dropped and never marks dirty.
    let last_closed = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.series().last().expect("fixture has bars")
        })
    });
    let duplicate = view.update(cx, |view, _| {
        view.push_tick(Tick {
            ts: last_closed.ts,
            price: 999.0,
            volume_delta: 1.0,
        })
    });
    assert!(matches!(
        duplicate,
        Ok(TickOutcome::Dropped(DropReason::AlreadyClosed { .. }))
    ));
    assert!(!view.read_with(cx, |view, _| view.is_realtime_dirty()));
    let older_than_closed = view.update(cx, |view, _| {
        view.push_tick(Tick {
            ts: last_closed.ts - STEP,
            price: 999.0,
            volume_delta: 1.0,
        })
    });
    assert!(matches!(
        older_than_closed,
        Ok(TickOutcome::Dropped(DropReason::AlreadyClosed { .. }))
    ));
    assert!(!view.read_with(cx, |view, _| view.is_realtime_dirty()));

    let forming_ts = last_closed.ts + STEP;
    assert_eq!(
        view.update(cx, |view, _| view.push_tick(Tick {
            ts: forming_ts,
            price: 110.0,
            volume_delta: 2.0,
        })),
        Ok(TickOutcome::StartedForming)
    );
    assert_eq!(
        view.update(cx, |view, _| view.push_tick(Tick {
            ts: forming_ts,
            price: 112.0,
            volume_delta: 3.0,
        })),
        Ok(TickOutcome::UpdatedForming)
    );
    assert_eq!(
        view.update(cx, |view, _| view.push_tick(Tick {
            ts: forming_ts,
            price: 109.0,
            volume_delta: 1.5,
        })),
        Ok(TickOutcome::UpdatedForming)
    );
    assert!(view.read_with(cx, |view, _| view.is_realtime_dirty()));
    // No notify / draw happened: the state machine and viewport are untouched until prepaint.
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| {
            (
                view.state().revision(),
                view.viewport(),
                view.series().revision(),
            )
        }))
        .0,
        baseline_revision.0,
        "ticks alone must not change ChartState"
    );
    assert_eq!(viewport(cx, &view), baseline_revision.1);
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| {
        view.series().len() == 101
            && view.series().last().is_some_and(|bar| {
                bar.close == 109.0 && bar.high == 112.0 && bar.low == 109.0 && bar.volume == 6.5
            })
    })));
    assert_eq!(frame_stats(cx, &view).realtime_updates, 0);
    assert!(!frame_stats(cx, &view).dirty_consumed);

    draw(cx);
    let after_draw = frame_stats(cx, &view);
    assert_eq!(after_draw.realtime_updates, 3);
    assert!(after_draw.dirty_consumed);
    assert!(!view.read_with(cx, |view, _| view.is_realtime_dirty()));
    let actual_indicators = indicator_values(cx, &view);
    assert!(
        actual_indicators
            .iter()
            .all(|entry| { entry.iter().all(|output| output.len() == 101) })
    );
    let fresh_series = cx.update(|_, cx| view.read_with(cx, |view, _| view.series().clone()));
    let expected_indicators = rebuild_indicators(&bindings, &fresh_series);
    assert_indicator_values_match(&actual_indicators, &expected_indicators);

    draw(cx);
    let idle_draw = frame_stats(cx, &view);
    assert_eq!(idle_draw.realtime_updates, 0);
    assert!(!idle_draw.dirty_consumed);

    let stale = view.update(cx, |view, _| {
        view.push_tick(Tick {
            ts: forming_ts - STEP,
            price: 1.0,
            volume_delta: 0.0,
        })
    });
    assert!(matches!(
        stale,
        Ok(TickOutcome::Dropped(DropReason::StaleLowerTs { .. }))
    ));
    assert!(!view.read_with(cx, |view, _| view.is_realtime_dirty()));
    draw(cx);
    let stale_draw = frame_stats(cx, &view);
    assert_eq!(stale_draw.realtime_updates, 0);
    assert!(!stale_draw.dirty_consumed);
}

#[gpui::test]
fn rolled_forming_appends_and_respects_auto_follow_in_history(cx: &mut TestAppContext) {
    let mut config = ChartConfig::single_pane();
    config.bar_width = 24.0;
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_from(BASE_TS, 100, Period::Min1),
            config,
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let baseline_vp = viewport(cx, &view);
    let plot_width = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout().expect("baseline drawn").panes[0]
                .plot
                .width
        })
    });
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.state().auto_follow())));
    assert!(
        (baseline_vp.right
            - auto_follow_right(
                100,
                baseline_vp.bar_width,
                plot_width,
                baseline_vp.right_padding_ratio,
            ))
        .abs()
            < 1e-9
    );
    let last_ts = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.series().last().expect("baseline bars").ts
        })
    });

    assert_eq!(
        view.update(cx, |view, _| view.push_tick(Tick {
            ts: last_ts + STEP,
            price: 105.0,
            volume_delta: 2.0,
        })),
        Ok(TickOutcome::StartedForming)
    );
    draw(cx);
    let vp_after_start = viewport(cx, &view);
    assert_eq!(
        vp_after_start.right,
        auto_follow_right(
            101,
            vp_after_start.bar_width,
            plot_width,
            vp_after_start.right_padding_ratio,
        )
    );
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.state().auto_follow())));

    // Same-bucket tick never changes the viewport.
    assert_eq!(
        view.update(cx, |view, _| view.push_tick(Tick {
            ts: last_ts + STEP,
            price: 106.0,
            volume_delta: 1.0,
        })),
        Ok(TickOutcome::UpdatedForming)
    );
    draw(cx);
    assert_eq!(viewport(cx, &view).right, vp_after_start.right);

    // Pan into history: auto_follow=false, then a new bucket must stay on screen (right unchanged).
    let desired = Viewport {
        right: vp_after_start.right - 12.0,
        ..vp_after_start
    };
    let panned_expected = clamp_viewport(desired, 101, plot_width);
    assert!(
        panned_expected.right < vp_after_start.right - 1.0,
        "fixture must pan away from auto-follow"
    );
    view.update(cx, |view, cx| view.set_viewport(desired, cx));
    draw(cx);
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.state().auto_follow())));
    let panned_vp = viewport(cx, &view);
    assert!((panned_vp.right - panned_expected.right).abs() < 1e-9);
    assert_eq!(
        view.update(cx, |view, _| view.push_tick(Tick {
            ts: last_ts + 2 * STEP,
            price: 107.0,
            volume_delta: 4.0,
        })),
        Ok(TickOutcome::RolledForming)
    );
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| {
        view.series().len() == 102
            && view
                .series()
                .last()
                .is_some_and(|bar| bar.ts == last_ts + 2 * STEP)
    })));
    draw(cx);
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.state().auto_follow())));
    assert!((viewport(cx, &view).right - panned_vp.right).abs() < 1e-9);
    // UpdatedForming in the panned state also leaves the viewport untouched.
    assert_eq!(
        view.update(cx, |view, _| view.push_tick(Tick {
            ts: last_ts + 2 * STEP,
            price: 108.0,
            volume_delta: 0.5,
        })),
        Ok(TickOutcome::UpdatedForming)
    );
    draw(cx);
    assert!((viewport(cx, &view).right - panned_vp.right).abs() < 1e-9);

    // Re-enable auto-follow via the diagnostic viewport entry, then another roll snaps right.
    let auto_102 = auto_follow_right(
        102,
        panned_vp.bar_width,
        plot_width,
        panned_vp.right_padding_ratio,
    );
    view.update(cx, |view, cx| {
        view.set_viewport(
            Viewport {
                right: auto_102,
                ..panned_vp
            },
            cx,
        )
    });
    draw(cx);
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.state().auto_follow())));
    assert_eq!(
        view.update(cx, |view, _| view.push_tick(Tick {
            ts: last_ts + 3 * STEP,
            price: 111.0,
            volume_delta: 1.0,
        })),
        Ok(TickOutcome::RolledForming)
    );
    draw(cx);
    let vp_after_roll = viewport(cx, &view);
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.state().auto_follow())));
    assert_eq!(
        vp_after_roll.right,
        auto_follow_right(
            103,
            vp_after_roll.bar_width,
            plot_width,
            vp_after_roll.right_padding_ratio,
        )
    );
}

#[gpui::test]
fn loader_actions_are_false_without_a_loader(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_from(BASE_TS, 20, Period::Min1),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let (period_before, len_before) = cx.update(|_, cx| {
        view.read_with(cx, |view, _| (view.series().period(), view.series().len()))
    });
    assert!(!view.update(cx, |view, cx| view.load_latest(cx)));
    assert!(!view.update(cx, |view, cx| view.switch_period(Period::Min5, cx)));
    assert!(!view.update(cx, |view, cx| {
        view.switch_symbol(SymbolId("OTHER".to_owned()), cx)
    }));
    assert!(!view.update(cx, |view, cx| view.load_older(cx)));
    assert!(!view.update(cx, |view, cx| view.retry_load(cx)));
    assert_eq!(generation(cx, &view), 0);
    assert_eq!(status(cx, &view), LoadStatus::Idle);
    assert!(cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.series().period() == period_before
                && view.series().len() == len_before
                && view.series().symbol() == &symbol()
                && !view.is_loading_latest()
                && !view.is_loading_older()
                && !view.has_more_older()
        })
    }));
}

#[gpui::test]
fn set_data_bumps_generation_monotonically_clears_dirty_and_keeps_the_loader(
    cx: &mut TestAppContext,
) {
    let mut config = ChartConfig::single_pane();
    config.load_page_size = 12;
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_from(BASE_TS, 40, Period::Min1),
            config,
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    view.update(cx, |view, _| view.set_loader(Arc::new(PendingLoader)));
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    assert_eq!(generation(cx, &view), 1);
    let old_ticket = RequestTicket {
        generation: 1,
        kind: LoadKind::Latest,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: None,
            limit: 12,
        },
    };
    let last_ts = cx.update(|_, cx| {
        view.read_with(cx, |view, _| view.series().last().expect("fixture bars").ts)
    });
    assert_eq!(
        view.update(cx, |view, _| view.push_tick(Tick {
            ts: last_ts + STEP,
            price: 120.0,
            volume_delta: 1.0,
        })),
        Ok(TickOutcome::StartedForming)
    );
    assert!(view.read_with(cx, |view, _| view.is_realtime_dirty()));

    let replacement = series_from(BASE_TS + 1_000 * STEP, 20, Period::Min5);
    view.update(cx, |view, cx| view.set_data(replacement, cx));
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| {
        view.loader_generation() == 2
            && view.load_status() == &LoadStatus::Idle
            && !view.is_loading_latest()
            && !view.is_loading_older()
            && !view.has_more_older()
            && !view.is_realtime_dirty()
            && view.series().len() == 20
            && view.series().period() == Period::Min5
            && view.series().epoch() == 0
    })));

    // The old generation is now stale and cannot touch the replacement series.
    let stale = view.update(cx, |view, cx| {
        view.apply_load_result(
            &old_ticket,
            Ok(LoadResponse {
                turnover: None,
                bars: bars_from(BASE_TS, 40),
                has_more_older: true,
            }),
            cx,
        )
    });
    assert_eq!(stale, LoadApply::Stale);
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| {
        view.loader_generation() == 2
            && view.load_status() == &LoadStatus::Idle
            && view.series().len() == 20
            && view.series().period() == Period::Min5
            && !view.has_more_older()
    })));

    // The loader is retained across set_data and can load the new series.
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    assert_eq!(generation(cx, &view), 3);
    // Regression: reset must NOT rewind generation to 0, otherwise refresh would
    // reach generation 1 again and the pre-set_data ticket would collide with it.
    let collided = view.update(cx, |view, cx| {
        view.apply_load_result(
            &old_ticket,
            Ok(LoadResponse {
                turnover: None,
                bars: bars_from(BASE_TS, 40),
                has_more_older: true,
            }),
            cx,
        )
    });
    assert_eq!(collided, LoadApply::Stale);
    assert_eq!(generation(cx, &view), 3);
    assert_eq!(status(cx, &view), LoadStatus::Loading);
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| {
        view.series().len() == 20 && view.series().period() == Period::Min5
    })));
    let new_ticket = RequestTicket {
        generation: 3,
        kind: LoadKind::Latest,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min5,
            before_ts: None,
            limit: 12,
        },
    };
    let applied = view.update(cx, |view, cx| {
        view.apply_load_result(
            &new_ticket,
            Ok(LoadResponse {
                turnover: None,
                bars: bars_from(BASE_TS + 1_000 * STEP, 20),
                has_more_older: false,
            }),
            cx,
        )
    });
    assert_eq!(
        applied,
        LoadApply::Replaced {
            has_more_older: false
        }
    );
    assert_eq!(status(cx, &view), LoadStatus::Loaded);
    draw(cx);
    assert!(banner(cx, &view).is_none());
}

#[gpui::test]
fn immediate_loader_async_paths_load_latest_older_switch_and_retry(cx: &mut TestAppContext) {
    let mut config = ChartConfig::single_pane();
    config.load_page_size = 50;
    let loader = Arc::new(QueueLoader::new([
        Ok(LoadResponse {
            turnover: None,
            bars: bars_from(BASE_TS, 50),
            has_more_older: true,
        }),
        Ok(LoadResponse {
            turnover: None,
            bars: bars_from(BASE_TS - 25 * STEP, 30),
            has_more_older: false,
        }),
        Ok(LoadResponse {
            turnover: None,
            bars: bars_from(BASE_TS + 1_000 * STEP, 20),
            has_more_older: false,
        }),
        Err(LoadError::new("transient upstream", true)),
        Ok(LoadResponse {
            turnover: None,
            bars: bars_from(BASE_TS + 2_000 * STEP, 25),
            has_more_older: false,
        }),
    ]));
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_from(BASE_TS, 10, Period::Min1),
            config,
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let loader_dyn: Arc<dyn DataLoader> = loader.clone();
    view.update(cx, |view, _| view.set_loader(loader_dyn));

    // 1) load_latest: an immediately ready future completes through the GPUI executor.
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    cx.run_until_parked();
    assert_eq!(status(cx, &view), LoadStatus::Loaded);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.series().len())),
        50
    );
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.has_more_older())));
    let calls_after_latest = loader.calls();
    assert_eq!(calls_after_latest.len(), 1);
    assert_eq!(
        calls_after_latest[0],
        LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: None,
            limit: 50,
        }
    );
    draw(cx);
    assert!(banner(cx, &view).is_none());

    // 2) load_older: request contains the oldest ts and prepends through the executor.
    assert!(view.update(cx, |view, cx| view.load_older(cx)));
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.series().len())),
        75
    );
    assert_eq!(generation(cx, &view), 1);
    assert!(!cx.update(|_, cx| view.read_with(cx, |view, _| view.has_more_older())));
    let calls_after_older = loader.calls();
    assert_eq!(calls_after_older.len(), 2);
    assert_eq!(calls_after_older[1].before_ts, Some(BASE_TS));
    draw(cx);

    // 3) switch_period clears the old data synchronously, then the immediate future replaces it.
    assert!(view.update(cx, |view, cx| view.switch_period(Period::Min5, cx)));
    assert_eq!(status(cx, &view), LoadStatus::Loading);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.series().len())),
        0
    );
    cx.run_until_parked();
    assert_eq!(status(cx, &view), LoadStatus::Loaded);
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| {
        view.series().period() == Period::Min5 && view.series().len() == 20
    })));
    let calls_after_switch = loader.calls();
    assert_eq!(calls_after_switch.len(), 3);
    assert_eq!(calls_after_switch[2].period, Period::Min5);
    assert_eq!(calls_after_switch[2].before_ts, None);
    draw(cx);

    // 4) a retryable latest failure goes Error, then retry_load takes a new generation and succeeds.
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    cx.run_until_parked();
    assert_eq!(
        status(cx, &view),
        LoadStatus::Error {
            message: "transient upstream".to_owned(),
            retryable: true,
        }
    );
    assert_eq!(generation(cx, &view), 3);
    draw(cx);
    assert!(view.read_with(cx, |view, _| view.load_retry_rect().is_some()));
    assert!(view.update(cx, |view, cx| view.retry_load(cx)));
    assert_eq!(status(cx, &view), LoadStatus::Loading);
    assert_eq!(generation(cx, &view), 4);
    cx.run_until_parked();
    assert_eq!(status(cx, &view), LoadStatus::Loaded);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.series().len())),
        25
    );
    let calls_after_retry = loader.calls();
    assert_eq!(calls_after_retry.len(), 5);
    assert_eq!(calls_after_retry[3].period, Period::Min5);
    assert_eq!(calls_after_retry[4].period, Period::Min5);
    assert_eq!(calls_after_retry[4].before_ts, None);
    draw(cx);
    assert!(banner(cx, &view).is_none());
}
