//! P5 DataLoader 控制器：generation 丢弃过期响应、in-flight 去重、向前翻页与重试。

use std::fmt::Display;
use std::task::{Context, Poll, Waker};

use klinegp_core::data::{Bar, Period, Series, SymbolId};
use klinegp_core::loader::{
    BoxFuture, DEFAULT_LOAD_LIMIT, DataLoader, DataLoaderController, LoadApply, LoadError,
    LoadKind, LoadRequest, LoadResponse, LoadStatus,
};

const BASE: i64 = 1_700_000_000_000;
const STEP: i64 = 60_000;

fn sym(name: &str) -> SymbolId {
    SymbolId(name.to_owned())
}

fn bar(ts: i64) -> Bar {
    Bar {
        ts,
        open: 100.0,
        high: 101.0,
        low: 99.0,
        close: 100.5,
        volume: 10.0,
    }
}

fn bars_from(start_ts: i64, count: usize) -> Vec<Bar> {
    (0..count)
        .map(|index| bar(start_ts + index as i64 * STEP))
        .collect()
}

fn response(start_ts: i64, count: usize, has_more_older: bool) -> LoadResponse {
    LoadResponse {
        bars: bars_from(start_ts, count),
        has_more_older,
        turnover: None,
    }
}

fn must_ok<T, E: Display>(result: Result<T, E>, what: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{what}: {error}"),
    }
}

fn must_some<T>(value: Option<T>, what: &str) -> T {
    match value {
        Some(value) => value,
        None => panic!("{what}"),
    }
}

fn series_from(start_ts: i64, count: usize) -> Series {
    must_ok(
        Series::from_closed("AAA", Period::Min1, bars_from(start_ts, count)),
        "fixture series",
    )
}

/// 通过 refresh + 成功响应得到一个 `Loaded` 的控制器与序列。
fn controller_loaded(count: usize, has_more_older: bool) -> (DataLoaderController, Series) {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = Series::new(sym("AAA"), Period::Min1);
    let ticket = controller.refresh();
    let applied = controller.apply_latest(
        ticket.generation,
        Ok(response(BASE, count, has_more_older)),
        &mut series,
    );
    assert_eq!(
        applied,
        LoadApply::Replaced { has_more_older },
        "initial latest load must replace series"
    );
    (controller, series)
}

#[test]
fn new_initializes_idle_zero_generation_and_default_page_size() {
    let controller = DataLoaderController::new(sym("AAA"), Period::Min5, 120);
    assert_eq!(controller.symbol(), &sym("AAA"));
    assert_eq!(controller.period(), Period::Min5);
    assert_eq!(controller.page_size(), 120);
    assert_eq!(controller.generation(), 0);
    assert_eq!(controller.status(), &LoadStatus::Idle);
    assert!(!controller.status().is_loading());
    assert_eq!(controller.status().error(), None);
    assert!(!controller.has_more_older());
    assert!(!controller.is_loading_latest());
    assert!(!controller.is_loading_older());

    let fallback = DataLoaderController::new(sym("AAA"), Period::Min5, 0);
    assert_eq!(fallback.page_size(), DEFAULT_LOAD_LIMIT);
    assert_eq!(DEFAULT_LOAD_LIMIT, 500);
}

#[test]
fn refresh_increments_generation_and_returns_latest_ticket() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min15, 120);
    let first = controller.refresh();
    assert_eq!(first.generation, 1);
    assert_eq!(first.kind, LoadKind::Latest);
    assert_eq!(
        first.request,
        LoadRequest {
            symbol: sym("AAA"),
            period: Period::Min15,
            before_ts: None,
            limit: 120,
        }
    );
    assert_eq!(controller.generation(), 1);
    assert_eq!(controller.status(), &LoadStatus::Loading);
    assert!(controller.is_loading_latest());
    assert!(!controller.is_loading_older());

    let second = controller.refresh();
    assert_eq!(second.generation, 2);
    assert_eq!(second.kind, LoadKind::Latest);
    assert_eq!(second.request.limit, 120);
    assert_eq!(controller.generation(), 2);
}

#[test]
fn switch_updates_symbol_period_and_returns_latest_ticket() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 50);
    let ticket = controller.switch(sym("BBB"), Period::Hour1);
    assert_eq!(ticket.generation, 1);
    assert_eq!(ticket.kind, LoadKind::Latest);
    assert_eq!(
        ticket.request,
        LoadRequest {
            symbol: sym("BBB"),
            period: Period::Hour1,
            before_ts: None,
            limit: 50,
        }
    );
    assert_eq!(controller.symbol(), &sym("BBB"));
    assert_eq!(controller.period(), Period::Hour1);
    assert_eq!(controller.generation(), 1);
    assert_eq!(controller.status(), &LoadStatus::Loading);
    assert!(controller.is_loading_latest());
    assert!(!controller.is_loading_older());
    assert!(!controller.has_more_older());
}

#[test]
fn switch_to_same_symbol_and_period_still_bumps_generation() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 50);
    let first = controller.switch(sym("AAA"), Period::Min1);
    let second = controller.switch(sym("AAA"), Period::Min1);
    assert_eq!(first.generation, 1);
    assert_eq!(second.generation, 2);
    assert_eq!(controller.generation(), 2);
    assert_eq!(controller.symbol(), &sym("AAA"));
    assert_eq!(controller.period(), Period::Min1);
}

#[test]
fn apply_latest_success_replaces_series_with_current_symbol_and_period() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min5, 10);
    let mut series = series_from(BASE, 2);
    let ticket = controller.refresh();
    let replacement = response(BASE + 10 * STEP, 3, true);
    let applied = controller.apply_latest(ticket.generation, Ok(replacement.clone()), &mut series);
    assert_eq!(
        applied,
        LoadApply::Replaced {
            has_more_older: true,
        }
    );
    assert_eq!(series.symbol(), &sym("AAA"));
    assert_eq!(series.period(), Period::Min5);
    assert_eq!(series.closed(), replacement.bars.as_slice());
    assert_eq!(series.len_closed(), 3);
    assert_eq!(series.epoch(), 0);
    assert_eq!(controller.status(), &LoadStatus::Loaded);
    assert!(controller.has_more_older());
    assert!(!controller.is_loading_latest());
    assert!(!controller.is_loading_older());
}

#[test]
fn apply_latest_accepts_empty_bars_as_loaded_empty_series() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = series_from(BASE, 2);
    let ticket = controller.refresh();
    let applied = controller.apply_latest(
        ticket.generation,
        Ok(LoadResponse {
            turnover: None,
            bars: Vec::new(),
            has_more_older: true,
        }),
        &mut series,
    );
    assert_eq!(
        applied,
        LoadApply::Replaced {
            has_more_older: true,
        }
    );
    assert!(series.is_empty());
    assert_eq!(series.symbol(), &sym("AAA"));
    assert_eq!(series.period(), Period::Min1);
    assert_eq!(controller.status(), &LoadStatus::Loaded);
    assert!(controller.has_more_older());
    assert_eq!(controller.request_older(&series), None);
}

#[test]
fn stale_latest_after_switch_is_dropped_without_side_effects() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = series_from(BASE, 2);
    let stale_ticket = controller.refresh();
    let fresh_ticket = controller.switch(sym("BBB"), Period::Min5);
    let snapshot = series.clone();
    let applied = controller.apply_latest(
        stale_ticket.generation,
        Ok(response(BASE + 20 * STEP, 3, false)),
        &mut series,
    );
    assert_eq!(applied, LoadApply::Stale);
    assert_eq!(series, snapshot);
    assert_eq!(controller.status(), &LoadStatus::Loading);
    assert_eq!(controller.generation(), fresh_ticket.generation);
    assert_eq!(controller.symbol(), &sym("BBB"));
    assert_eq!(controller.period(), Period::Min5);
    assert!(controller.is_loading_latest());
    assert!(!controller.is_loading_older());
    assert!(!controller.has_more_older());

    let accepted = controller.apply_latest(
        fresh_ticket.generation,
        Ok(response(BASE + 30 * STEP, 2, false)),
        &mut series,
    );
    assert_eq!(
        accepted,
        LoadApply::Replaced {
            has_more_older: false,
        }
    );
    assert_eq!(controller.status(), &LoadStatus::Loaded);
    assert_eq!(series.symbol(), &sym("BBB"));
    assert_eq!(series.period(), Period::Min5);
    assert_eq!(series.len_closed(), 2);
}

#[test]
fn stale_older_after_switch_is_dropped_without_side_effects() {
    let (mut controller, mut series) = controller_loaded(3, true);
    let older_ticket = must_some(controller.request_older(&series), "older ticket expected");
    let fresh_ticket = controller.switch(sym("CCC"), Period::Day1);
    let snapshot = series.clone();
    let applied = controller.apply_older(
        older_ticket.generation,
        Ok(response(BASE - 3 * STEP, 3, false)),
        &mut series,
    );
    assert_eq!(applied, LoadApply::Stale);
    assert_eq!(series, snapshot);
    assert_eq!(controller.status(), &LoadStatus::Loading);
    assert_eq!(controller.generation(), fresh_ticket.generation);
    assert_eq!(controller.symbol(), &sym("CCC"));
    assert_eq!(controller.period(), Period::Day1);
    assert!(controller.is_loading_latest());
    assert!(!controller.is_loading_older());
    assert!(!controller.has_more_older());
}

#[test]
fn duplicate_latest_apply_is_ignored_without_side_effects() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = Series::new(sym("AAA"), Period::Min1);
    let ticket = controller.refresh();
    let first =
        controller.apply_latest(ticket.generation, Ok(response(BASE, 2, true)), &mut series);
    assert_eq!(
        first,
        LoadApply::Replaced {
            has_more_older: true,
        }
    );
    let snapshot = series.clone();
    let duplicate = controller.apply_latest(
        ticket.generation,
        Ok(response(BASE - 10 * STEP, 4, false)),
        &mut series,
    );
    assert_eq!(duplicate, LoadApply::Ignored);
    assert_eq!(series, snapshot);
    assert_eq!(controller.status(), &LoadStatus::Loaded);
    assert!(controller.has_more_older());
}

#[test]
fn apply_without_in_flight_is_ignored_and_leaves_idle_state() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = Series::new(sym("AAA"), Period::Min1);
    let snapshot = series.clone();
    assert_eq!(
        controller.apply_latest(0, Ok(response(BASE, 1, false)), &mut series),
        LoadApply::Ignored
    );
    assert_eq!(
        controller.apply_older(0, Ok(response(BASE, 1, false)), &mut series),
        LoadApply::Ignored
    );
    assert_eq!(series, snapshot);
    assert_eq!(controller.status(), &LoadStatus::Idle);
    assert!(!controller.is_loading_latest());
    assert!(!controller.is_loading_older());
    assert_eq!(controller.generation(), 0);
}

#[test]
fn latest_error_sets_error_status_keeps_series_and_clears_in_flight() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = series_from(BASE, 2);
    let snapshot = series.clone();
    let ticket = controller.refresh();
    let applied = controller.apply_latest(
        ticket.generation,
        Err(LoadError::new("network timeout", true)),
        &mut series,
    );
    assert_eq!(applied, LoadApply::Failed { retryable: true });
    assert_eq!(
        controller.status(),
        &LoadStatus::Error {
            message: "network timeout".to_owned(),
            retryable: true,
        }
    );
    assert_eq!(controller.status().error(), Some(("network timeout", true)));
    assert_eq!(series, snapshot);
    assert!(!controller.is_loading_latest());
    assert!(!controller.is_loading_older());
    assert!(!controller.has_more_older());
    assert_eq!(LoadError::new("boom", false).to_string(), "boom");
}

#[test]
fn invalid_latest_ohlc_is_retryable_error_with_message_prefix() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = series_from(BASE, 2);
    let snapshot = series.clone();
    let ticket = controller.refresh();
    let mut bars = bars_from(BASE + 5 * STEP, 3);
    bars[1].high = 1.0;
    bars[1].low = 0.5;
    let applied = controller.apply_latest(
        ticket.generation,
        Ok(LoadResponse {
            turnover: None,
            bars,
            has_more_older: true,
        }),
        &mut series,
    );
    assert_eq!(applied, LoadApply::Failed { retryable: true });
    let (message, retryable) = must_some(controller.status().error(), "error expected");
    assert!(message.starts_with("invalid latest response:"), "{message}");
    assert!(retryable);
    assert_eq!(series, snapshot);
    assert!(!controller.is_loading_latest());
}

#[test]
fn invalid_latest_timestamp_order_is_retryable_error() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = series_from(BASE, 2);
    let snapshot = series.clone();
    let ticket = controller.refresh();
    let bars = vec![bar(BASE), bar(BASE), bar(BASE + STEP)];
    let applied = controller.apply_latest(
        ticket.generation,
        Ok(LoadResponse {
            turnover: None,
            bars,
            has_more_older: false,
        }),
        &mut series,
    );
    assert_eq!(applied, LoadApply::Failed { retryable: true });
    let (message, retryable) = must_some(controller.status().error(), "error expected");
    assert!(message.starts_with("invalid latest response:"), "{message}");
    assert!(retryable);
    assert_eq!(series, snapshot);
}

#[test]
fn invalid_latest_rejects_nonfinite_and_negative_volume_bars() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = series_from(BASE, 2);
    let snapshot = series.clone();
    for bad_bar in [
        Bar {
            ts: BASE + 5 * STEP,
            open: f64::NAN,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: 10.0,
        },
        Bar {
            ts: BASE + 5 * STEP,
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: -1.0,
        },
    ] {
        let ticket = controller.refresh();
        let applied = controller.apply_latest(
            ticket.generation,
            Ok(LoadResponse {
                turnover: None,
                bars: vec![bad_bar],
                has_more_older: false,
            }),
            &mut series,
        );
        assert_eq!(applied, LoadApply::Failed { retryable: true });
        let (message, retryable) = must_some(controller.status().error(), "error expected");
        assert!(message.starts_with("invalid latest response:"), "{message}");
        assert!(retryable);
        assert_eq!(series, snapshot);
    }
}

#[test]
fn latest_error_retry_increments_generation_and_old_generation_is_stale() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = series_from(BASE, 2);
    let snapshot = series.clone();
    let ticket = controller.refresh();
    let failed = controller.apply_latest(
        ticket.generation,
        Err(LoadError::new("offline", true)),
        &mut series,
    );
    assert_eq!(failed, LoadApply::Failed { retryable: true });
    assert_eq!(controller.generation(), 1);

    let retry_ticket = must_some(controller.retry(&series), "latest retry ticket expected");
    assert_eq!(retry_ticket.generation, 2);
    assert_eq!(retry_ticket.kind, LoadKind::Latest);
    assert_eq!(
        retry_ticket.request,
        LoadRequest {
            symbol: sym("AAA"),
            period: Period::Min1,
            before_ts: None,
            limit: 10,
        }
    );
    assert_eq!(controller.generation(), 2);
    assert_eq!(controller.status(), &LoadStatus::Loading);
    assert!(controller.is_loading_latest());
    assert!(!controller.is_loading_older());

    let stale =
        controller.apply_latest(ticket.generation, Ok(response(BASE, 1, false)), &mut series);
    assert_eq!(stale, LoadApply::Stale);
    assert_eq!(series, snapshot);
    assert_eq!(controller.status(), &LoadStatus::Loading);

    let applied = controller.apply_latest(
        retry_ticket.generation,
        Ok(response(BASE + 10 * STEP, 2, false)),
        &mut series,
    );
    assert_eq!(
        applied,
        LoadApply::Replaced {
            has_more_older: false,
        }
    );
    assert_eq!(controller.status(), &LoadStatus::Loaded);
    assert_eq!(series.closed()[0].ts, BASE + 10 * STEP);
}

#[test]
fn non_retryable_latest_error_cannot_retry_and_state_is_unchanged() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = series_from(BASE, 2);
    let snapshot = series.clone();
    let ticket = controller.refresh();
    let failed = controller.apply_latest(
        ticket.generation,
        Err(LoadError::new("symbol not found", false)),
        &mut series,
    );
    assert_eq!(failed, LoadApply::Failed { retryable: false });
    assert_eq!(
        controller.status(),
        &LoadStatus::Error {
            message: "symbol not found".to_owned(),
            retryable: false,
        }
    );
    let status_before = controller.status().clone();
    let generation_before = controller.generation();
    assert_eq!(controller.retry(&series), None);
    assert_eq!(controller.status(), &status_before);
    assert_eq!(controller.generation(), generation_before);
    assert_eq!(series, snapshot);
    assert!(!controller.is_loading_latest());
    assert!(!controller.is_loading_older());
}

#[test]
fn retry_returns_none_when_not_in_retryable_error() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = series_from(BASE, 2);
    assert_eq!(controller.retry(&series), None);
    assert_eq!(controller.status(), &LoadStatus::Idle);

    let ticket = controller.refresh();
    assert_eq!(controller.retry(&series), None);
    assert_eq!(controller.status(), &LoadStatus::Loading);
    assert_eq!(controller.generation(), ticket.generation);

    assert_eq!(
        controller.apply_latest(ticket.generation, Ok(response(BASE, 2, true)), &mut series),
        LoadApply::Replaced {
            has_more_older: true,
        }
    );
    assert_eq!(controller.retry(&series), None);
    assert_eq!(controller.status(), &LoadStatus::Loaded);
}

#[test]
fn request_older_requires_loaded_more_and_nonempty_series() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let series = series_from(BASE, 2);
    assert_eq!(controller.request_older(&series), None);

    controller.refresh();
    assert_eq!(controller.request_older(&series), None);
    assert!(!controller.is_loading_older());

    let (mut no_more, series) = controller_loaded(2, false);
    assert_eq!(no_more.request_older(&series), None);

    let mut empty = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut empty_series = Series::new(sym("AAA"), Period::Min1);
    let ticket = empty.refresh();
    assert_eq!(
        empty.apply_latest(
            ticket.generation,
            Ok(LoadResponse {
                turnover: None,
                bars: Vec::new(),
                has_more_older: true,
            }),
            &mut empty_series,
        ),
        LoadApply::Replaced {
            has_more_older: true,
        }
    );
    assert_eq!(empty.request_older(&empty_series), None);
    assert!(!empty.is_loading_older());
}

#[test]
fn request_older_returns_ticket_fields_and_deduplicates_in_flight() {
    let (mut controller, series) = controller_loaded(3, true);
    let ticket = must_some(controller.request_older(&series), "older ticket expected");
    assert_eq!(ticket.generation, controller.generation());
    assert_eq!(ticket.kind, LoadKind::Older);
    assert_eq!(
        ticket.request,
        LoadRequest {
            symbol: sym("AAA"),
            period: Period::Min1,
            before_ts: Some(BASE),
            limit: 10,
        }
    );
    assert!(controller.is_loading_older());
    assert!(!controller.is_loading_latest());
    assert_eq!(controller.status(), &LoadStatus::Loaded);
    assert_eq!(controller.request_older(&series), None);
    assert!(controller.is_loading_older());
}

#[test]
fn older_success_filters_overlap_and_prepends_with_epoch_and_revision_bumps() {
    let (mut controller, mut series) = controller_loaded(3, true);
    let epoch_before = series.epoch();
    let revision_before = series.revision();
    let ticket = must_some(controller.request_older(&series), "older ticket expected");
    let page = vec![
        bar(BASE - 2 * STEP),
        bar(BASE - STEP),
        bar(BASE),
        bar(BASE + 5 * STEP),
    ];
    let applied = controller.apply_older(
        ticket.generation,
        Ok(LoadResponse {
            turnover: None,
            bars: page,
            has_more_older: true,
        }),
        &mut series,
    );
    assert_eq!(
        applied,
        LoadApply::Prepended {
            count: 2,
            has_more_older: true,
        }
    );
    assert_eq!(series.len_closed(), 5);
    assert_eq!(
        series
            .closed()
            .iter()
            .map(|item| item.ts)
            .collect::<Vec<_>>(),
        vec![
            BASE - 2 * STEP,
            BASE - STEP,
            BASE,
            BASE + STEP,
            BASE + 2 * STEP,
        ]
    );
    assert_eq!(series.epoch(), epoch_before + 1);
    assert_eq!(series.revision(), revision_before + 1);
    assert_eq!(controller.status(), &LoadStatus::Loaded);
    assert!(controller.has_more_older());
    assert!(!controller.is_loading_older());
    assert_eq!(controller.generation(), ticket.generation);

    let next = must_some(
        controller.request_older(&series),
        "next older ticket expected",
    );
    assert_eq!(next.request.before_ts, Some(BASE - 2 * STEP));
    assert_eq!(next.kind, LoadKind::Older);
}

#[test]
fn older_success_with_no_more_disables_further_paging() {
    let (mut controller, mut series) = controller_loaded(2, true);
    let ticket = must_some(controller.request_older(&series), "older ticket expected");
    let applied = controller.apply_older(
        ticket.generation,
        Ok(response(BASE - 2 * STEP, 2, false)),
        &mut series,
    );
    assert_eq!(
        applied,
        LoadApply::Prepended {
            count: 2,
            has_more_older: false,
        }
    );
    assert_eq!(series.len_closed(), 4);
    assert!(!controller.has_more_older());
    assert_eq!(controller.status(), &LoadStatus::Loaded);
    assert_eq!(controller.request_older(&series), None);
}

#[test]
fn older_page_with_no_earlier_bars_prepends_zero_and_clears_has_more() {
    for page in [
        vec![bar(BASE), bar(BASE + STEP), bar(BASE + 2 * STEP)],
        Vec::new(),
    ] {
        let (mut controller, mut series) = controller_loaded(2, true);
        let snapshot = series.clone();
        let ticket = must_some(controller.request_older(&series), "older ticket expected");
        let applied = controller.apply_older(
            ticket.generation,
            Ok(LoadResponse {
                turnover: None,
                bars: page,
                has_more_older: true,
            }),
            &mut series,
        );
        assert_eq!(
            applied,
            LoadApply::Prepended {
                count: 0,
                has_more_older: false,
            }
        );
        assert_eq!(series, snapshot);
        assert_eq!(series.epoch(), 0);
        assert_eq!(series.revision(), 2);
        assert!(!controller.has_more_older());
        assert_eq!(controller.status(), &LoadStatus::Loaded);
        assert!(!controller.is_loading_older());
        assert_eq!(controller.request_older(&series), None);
    }
}

#[test]
fn older_error_preserves_has_more_and_retries_with_same_generation() {
    let (mut controller, mut series) = controller_loaded(2, true);
    let snapshot = series.clone();
    let ticket = must_some(controller.request_older(&series), "older ticket expected");
    let applied = controller.apply_older(
        ticket.generation,
        Err(LoadError::new("offline", true)),
        &mut series,
    );
    assert_eq!(applied, LoadApply::Failed { retryable: true });
    assert_eq!(
        controller.status(),
        &LoadStatus::Error {
            message: "offline".to_owned(),
            retryable: true,
        }
    );
    assert!(controller.has_more_older());
    assert_eq!(series, snapshot);
    assert!(!controller.is_loading_older());
    assert_eq!(controller.request_older(&series), None);

    let retry_ticket = must_some(controller.retry(&series), "older retry ticket expected");
    assert_eq!(retry_ticket.generation, ticket.generation);
    assert_eq!(retry_ticket.kind, LoadKind::Older);
    assert_eq!(
        retry_ticket.request,
        LoadRequest {
            symbol: sym("AAA"),
            period: Period::Min1,
            before_ts: Some(BASE),
            limit: 10,
        }
    );
    assert_eq!(controller.generation(), ticket.generation);
    assert_eq!(controller.status(), &LoadStatus::Loading);
    assert!(controller.is_loading_older());
    assert!(!controller.is_loading_latest());

    let applied = controller.apply_older(
        retry_ticket.generation,
        Ok(response(BASE - 2 * STEP, 2, false)),
        &mut series,
    );
    assert_eq!(
        applied,
        LoadApply::Prepended {
            count: 2,
            has_more_older: false,
        }
    );
    assert_eq!(series.len_closed(), 4);
    assert_eq!(controller.status(), &LoadStatus::Loaded);
    assert!(!controller.has_more_older());
    assert!(!controller.is_loading_older());
}

#[test]
fn older_error_non_retryable_stays_error_without_retry_ticket() {
    let (mut controller, mut series) = controller_loaded(2, true);
    let snapshot = series.clone();
    let ticket = must_some(controller.request_older(&series), "older ticket expected");
    let applied = controller.apply_older(
        ticket.generation,
        Err(LoadError::new("forbidden", false)),
        &mut series,
    );
    assert_eq!(applied, LoadApply::Failed { retryable: false });
    assert_eq!(
        controller.status(),
        &LoadStatus::Error {
            message: "forbidden".to_owned(),
            retryable: false,
        }
    );
    assert!(controller.has_more_older());
    assert_eq!(series, snapshot);
    assert!(!controller.is_loading_older());
    assert_eq!(controller.retry(&series), None);
    assert_eq!(controller.generation(), ticket.generation);
    assert_eq!(controller.status().error(), Some(("forbidden", false)));
}

#[test]
fn older_invalid_ohlc_fails_without_writing_and_can_retry() {
    let (mut controller, mut series) = controller_loaded(2, true);
    let snapshot = series.clone();
    let ticket = must_some(controller.request_older(&series), "older ticket expected");
    let mut bad = bars_from(BASE - 2 * STEP, 2);
    bad[1].low = bad[1].high + 1.0;
    let applied = controller.apply_older(
        ticket.generation,
        Ok(LoadResponse {
            turnover: None,
            bars: bad,
            has_more_older: false,
        }),
        &mut series,
    );
    assert_eq!(applied, LoadApply::Failed { retryable: true });
    let (message, retryable) = must_some(controller.status().error(), "error expected");
    assert!(message.starts_with("invalid older response:"), "{message}");
    assert!(retryable);
    assert_eq!(series, snapshot);
    assert!(controller.has_more_older());
    assert!(!controller.is_loading_older());

    let retry_ticket = must_some(controller.retry(&series), "older retry ticket expected");
    assert_eq!(retry_ticket.generation, ticket.generation);
    assert_eq!(retry_ticket.kind, LoadKind::Older);
    let applied = controller.apply_older(
        retry_ticket.generation,
        Ok(response(BASE - 2 * STEP, 2, false)),
        &mut series,
    );
    assert_eq!(
        applied,
        LoadApply::Prepended {
            count: 2,
            has_more_older: false,
        }
    );
    assert_eq!(series.len_closed(), 4);
    assert_eq!(controller.status(), &LoadStatus::Loaded);
}

#[test]
fn older_out_of_order_or_duplicate_retained_bars_fail_without_writing() {
    for bars in [
        vec![bar(BASE - STEP), bar(BASE - 2 * STEP)],
        vec![bar(BASE - 2 * STEP), bar(BASE - 2 * STEP)],
    ] {
        let (mut controller, mut series) = controller_loaded(2, true);
        let snapshot = series.clone();
        let ticket = must_some(controller.request_older(&series), "older ticket expected");
        let applied = controller.apply_older(
            ticket.generation,
            Ok(LoadResponse {
                turnover: None,
                bars,
                has_more_older: true,
            }),
            &mut series,
        );
        assert_eq!(applied, LoadApply::Failed { retryable: true });
        let (message, retryable) = must_some(controller.status().error(), "error expected");
        assert!(message.starts_with("invalid older response:"), "{message}");
        assert!(retryable);
        assert_eq!(series, snapshot);
        assert!(controller.has_more_older());
        assert!(!controller.is_loading_older());
    }
}

#[test]
fn older_apply_without_in_flight_is_ignored_and_duplicate_response_is_ignored() {
    let (mut controller, mut series) = controller_loaded(2, true);
    let snapshot = series.clone();
    let ignored = controller.apply_older(
        controller.generation(),
        Ok(response(BASE - 2 * STEP, 2, false)),
        &mut series,
    );
    assert_eq!(ignored, LoadApply::Ignored);
    assert_eq!(series, snapshot);
    assert_eq!(controller.status(), &LoadStatus::Loaded);
    assert!(controller.has_more_older());

    let ticket = must_some(controller.request_older(&series), "older ticket expected");
    let first = controller.apply_older(
        ticket.generation,
        Ok(response(BASE - 2 * STEP, 2, true)),
        &mut series,
    );
    assert_eq!(
        first,
        LoadApply::Prepended {
            count: 2,
            has_more_older: true,
        }
    );
    let after_first = series.clone();
    let duplicate = controller.apply_older(
        ticket.generation,
        Ok(response(BASE - 4 * STEP, 2, false)),
        &mut series,
    );
    assert_eq!(duplicate, LoadApply::Ignored);
    assert_eq!(series, after_first);
    assert_eq!(controller.status(), &LoadStatus::Loaded);
    assert!(controller.has_more_older());
}

#[test]
fn older_apply_with_empty_series_fails_retryable_and_retry_degrades_to_latest() {
    let (mut controller, series) = controller_loaded(2, true);
    let ticket = must_some(controller.request_older(&series), "older ticket expected");
    let mut empty = Series::new(sym("AAA"), Period::Min1);
    let applied = controller.apply_older(
        ticket.generation,
        Ok(response(BASE - 2 * STEP, 2, false)),
        &mut empty,
    );
    assert_eq!(applied, LoadApply::Failed { retryable: true });
    let (message, retryable) = must_some(controller.status().error(), "error expected");
    assert!(message.starts_with("invalid older response:"), "{message}");
    assert!(retryable);
    assert!(empty.is_empty());
    assert!(controller.has_more_older());
    assert!(!controller.is_loading_older());

    let generation_before = controller.generation();
    let retry_ticket = must_some(controller.retry(&empty), "retry ticket expected");
    assert_eq!(retry_ticket.kind, LoadKind::Latest);
    assert_eq!(retry_ticket.generation, generation_before + 1);
    assert_eq!(retry_ticket.request.before_ts, None);
    assert_eq!(retry_ticket.request.limit, 10);
    assert_eq!(controller.status(), &LoadStatus::Loading);
    assert!(controller.is_loading_latest());
    assert!(!controller.is_loading_older());
    assert_eq!(series.len_closed(), 2);
}

#[test]
fn switch_clears_has_more_older_and_makes_older_request_unavailable() {
    let (mut controller, series) = controller_loaded(2, true);
    assert!(controller.has_more_older());
    let old_generation = controller.generation();
    let ticket = controller.switch(sym("NEW"), Period::Hour1);
    assert_eq!(ticket.generation, old_generation + 1);
    assert_eq!(ticket.kind, LoadKind::Latest);
    assert!(!controller.has_more_older());
    assert_eq!(controller.status(), &LoadStatus::Loading);
    assert_eq!(controller.request_older(&series), None);
    assert!(!controller.is_loading_older());
}

#[test]
fn consecutive_switches_accept_only_latest_generation() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let mut series = series_from(BASE, 2);
    let snapshot = series.clone();
    let first = controller.switch(sym("B"), Period::Min5);
    let second = controller.switch(sym("C"), Period::Min15);
    let third = controller.switch(sym("D"), Period::Hour1);
    assert_eq!(first.generation, 1);
    assert_eq!(second.generation, 2);
    assert_eq!(third.generation, 3);
    assert_eq!(controller.generation(), 3);
    assert_eq!(controller.symbol(), &sym("D"));
    assert_eq!(controller.period(), Period::Hour1);

    for stale in [first.generation, second.generation] {
        let applied =
            controller.apply_latest(stale, Ok(response(BASE + 5 * STEP, 2, true)), &mut series);
        assert_eq!(applied, LoadApply::Stale);
        assert_eq!(series, snapshot);
        assert_eq!(controller.status(), &LoadStatus::Loading);
        assert_eq!(controller.symbol(), &sym("D"));
        assert_eq!(controller.period(), Period::Hour1);
        assert!(controller.is_loading_latest());
        assert!(!controller.has_more_older());
    }

    let applied = controller.apply_latest(
        third.generation,
        Ok(response(BASE + 10 * STEP, 1, false)),
        &mut series,
    );
    assert_eq!(
        applied,
        LoadApply::Replaced {
            has_more_older: false,
        }
    );
    assert_eq!(series.symbol(), &sym("D"));
    assert_eq!(series.period(), Period::Hour1);
    assert_eq!(controller.status(), &LoadStatus::Loaded);
}

#[test]
fn refresh_clears_in_flight_older_and_makes_its_response_stale() {
    let (mut controller, mut series) = controller_loaded(2, true);
    let snapshot = series.clone();
    let older_ticket = must_some(controller.request_older(&series), "older ticket expected");
    assert!(controller.is_loading_older());
    let old_generation = controller.generation();
    let latest_ticket = controller.refresh();
    assert_eq!(latest_ticket.generation, old_generation + 1);
    assert_eq!(latest_ticket.kind, LoadKind::Latest);
    assert!(controller.is_loading_latest());
    assert!(!controller.is_loading_older());
    assert_eq!(controller.status(), &LoadStatus::Loading);

    let applied = controller.apply_older(
        older_ticket.generation,
        Ok(response(BASE - 2 * STEP, 2, false)),
        &mut series,
    );
    assert_eq!(applied, LoadApply::Stale);
    assert_eq!(series, snapshot);
    assert_eq!(controller.status(), &LoadStatus::Loading);
    assert!(controller.is_loading_latest());
    assert!(!controller.is_loading_older());
}

#[test]
fn load_status_helpers_report_loading_and_error_details() {
    assert!(!LoadStatus::Idle.is_loading());
    assert!(LoadStatus::Loading.is_loading());
    assert!(!LoadStatus::Loaded.is_loading());
    assert_eq!(LoadStatus::Idle.error(), None);
    assert_eq!(LoadStatus::Loading.error(), None);
    assert_eq!(LoadStatus::Loaded.error(), None);
    let error = LoadStatus::Error {
        message: "bad".to_owned(),
        retryable: true,
    };
    assert!(!error.is_loading());
    assert_eq!(error.error(), Some(("bad", true)));
}

struct ReadyLoader;

impl DataLoader for ReadyLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        Box::pin(async move {
            let ts = req.before_ts.unwrap_or(BASE);
            Ok(LoadResponse {
                turnover: None,
                bars: vec![bar(ts)],
                has_more_older: false,
            })
        })
    }
}

fn poll_ready<T>(mut future: BoxFuture<T>) -> T {
    let waker = Waker::noop();
    let mut context = Context::from_waker(waker);
    match future.as_mut().poll(&mut context) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("ready loader future must not be pending"),
    }
}

#[test]
fn data_loader_trait_returns_boxed_send_future() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<DataLoaderController>();
    assert_send_sync::<ReadyLoader>();

    let loader = ReadyLoader;
    let req = LoadRequest {
        symbol: sym("AAA"),
        period: Period::Min1,
        before_ts: Some(BASE - STEP),
        limit: 10,
    };
    let response = must_ok(
        poll_ready(loader.load(req.clone())),
        "ready loader response",
    );
    assert_eq!(response.bars.len(), 1);
    assert_eq!(response.bars[0].ts, BASE - STEP);
    assert!(!response.has_more_older);
    assert_eq!(req.limit, 10);
}

#[test]
fn reset_keeps_generation_monotonic_so_old_tickets_never_collide_after_refresh() {
    let mut controller = DataLoaderController::new(sym("AAA"), Period::Min1, 10);
    let old_ticket = controller.refresh();
    assert_eq!(old_ticket.generation, 1);
    assert!(controller.is_loading_latest());

    let generation = controller.reset(sym("BBB"), Period::Min5);
    assert_eq!(generation, 2);
    assert_eq!(controller.generation(), 2);
    assert_eq!(controller.symbol(), &sym("BBB"));
    assert_eq!(controller.period(), Period::Min5);
    assert_eq!(controller.page_size(), 10);
    assert_eq!(controller.status(), &LoadStatus::Idle);
    assert!(!controller.has_more_older());
    assert!(!controller.is_loading_latest());
    assert!(!controller.is_loading_older());

    // 旧 ticket 在 reset 后立刻是 Stale；随后新会话 refresh 到 generation 3 也一样。
    let mut scratch = Series::new(sym("BBB"), Period::Min5);
    let stale_before_refresh = controller.apply_latest(
        old_ticket.generation,
        Ok(response(BASE, 2, false)),
        &mut scratch,
    );
    assert_eq!(stale_before_refresh, LoadApply::Stale);

    let new_ticket = controller.refresh();
    assert_eq!(new_ticket.generation, 3);
    assert_eq!(new_ticket.request.symbol, sym("BBB"));
    assert_eq!(new_ticket.request.period, Period::Min5);
    assert_eq!(new_ticket.request.limit, 10);
    let mut replacement = Series::new(sym("BBB"), Period::Min5);
    let stale_after_refresh = controller.apply_latest(
        old_ticket.generation,
        Ok(response(BASE, 2, false)),
        &mut replacement,
    );
    assert_eq!(stale_after_refresh, LoadApply::Stale);
    assert_eq!(controller.status(), &LoadStatus::Loading);
    assert!(controller.is_loading_latest());
    assert_eq!(replacement.len(), 0);

    let applied = controller.apply_latest(
        new_ticket.generation,
        Ok(response(BASE, 2, true)),
        &mut replacement,
    );
    assert_eq!(
        applied,
        LoadApply::Replaced {
            has_more_older: true
        }
    );
    assert_eq!(replacement.len(), 2);
    assert_eq!(replacement.symbol(), &sym("BBB"));
    assert_eq!(replacement.period(), Period::Min5);
    assert_eq!(controller.status(), &LoadStatus::Loaded);
}
