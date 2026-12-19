//! 成交额随最新页替换、旧页按时间过滤/前插以及失败原子性的控制器测试。

use klinegp_core::data::{Bar, Period, Series, SymbolId};
use klinegp_core::loader::{DataLoaderController, LoadApply, LoadResponse, LoadStatus};

const BASE: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn bar_at(index: i64) -> Bar {
    let open = 100.0 + index as f64 * 0.25;
    let close = open + 0.2;
    Bar {
        ts: BASE + index * STEP,
        open,
        high: close + 0.5,
        low: open - 0.4,
        close,
        volume: 10.0 + index as f64,
    }
}

fn bars(range: std::ops::Range<i64>) -> Vec<Bar> {
    range.map(bar_at).collect()
}

fn response(bars: Vec<Bar>, turnover: Option<Vec<f64>>, has_more: bool) -> LoadResponse {
    LoadResponse {
        bars,
        turnover,
        has_more_older: has_more,
    }
}

fn loaded_with_turnover() -> (DataLoaderController, Series) {
    let mut controller = DataLoaderController::new(SymbolId::from("TURN"), Period::Min1, 10);
    let mut series = Series::new(SymbolId::from("TURN"), Period::Min1);
    let ticket = controller.refresh();
    let applied = controller.apply_latest(
        ticket.generation,
        Ok(response(
            bars(10..15),
            Some(vec![100.0, 200.0, 300.0, 400.0, 500.0]),
            true,
        )),
        &mut series,
    );
    assert_eq!(
        applied,
        LoadApply::Replaced {
            has_more_older: true
        }
    );
    (controller, series)
}

#[test]
fn latest_attaches_turnover_and_invalid_latest_is_atomic() {
    let (_controller, series) = loaded_with_turnover();
    assert_eq!(series.len(), 5);
    assert_eq!(
        series.turnover(),
        Some(&[100.0, 200.0, 300.0, 400.0, 500.0][..])
    );
    assert_eq!(
        series.epoch(),
        0,
        "a freshly loaded replacement starts at epoch zero"
    );

    let mut controller = DataLoaderController::new(SymbolId::from("BAD"), Period::Min1, 10);
    let mut series = Series::new(SymbolId::from("BAD"), Period::Min1);
    let ticket = controller.refresh();
    let applied = controller.apply_latest(
        ticket.generation,
        Ok(response(bars(0..3), Some(vec![1.0, 2.0]), false)),
        &mut series,
    );
    assert_eq!(applied, LoadApply::Failed { retryable: true });
    assert_eq!(series.len(), 0);
    assert_eq!(series.turnover(), None);
    assert!(matches!(
        controller.status(),
        LoadStatus::Error {
            retryable: true,
            ..
        }
    ));
    assert!(!controller.is_loading_latest());

    // 同一 generation 下修正响应后重试应成功，且不会残留错误列。
    let retry = controller.retry(&series).expect("retryable latest error");
    assert_eq!(
        controller.apply_latest(
            retry.generation,
            Ok(response(bars(0..3), Some(vec![4.0, 5.0, 6.0]), false)),
            &mut series,
        ),
        LoadApply::Replaced {
            has_more_older: false
        }
    );
    assert_eq!(series.turnover(), Some(&[4.0, 5.0, 6.0][..]));
}

#[test]
fn older_response_filters_bars_and_turnover_together_and_missing_column_preserves_unknowns() {
    let (mut controller, mut series) = loaded_with_turnover();
    let older = controller
        .request_older(&series)
        .expect("loaded history with has_more allows older request");
    // 8、9 更早；10 已存在，必须连同其成交额一起过滤掉。
    assert_eq!(
        controller.apply_older(
            older.generation,
            Ok(response(bars(8..11), Some(vec![80.0, 90.0, 999.0]), true,)),
            &mut series,
        ),
        LoadApply::Prepended {
            count: 2,
            has_more_older: true
        }
    );
    assert_eq!(series.len(), 7);
    assert_eq!(
        series.turnover(),
        Some(&[80.0, 90.0, 100.0, 200.0, 300.0, 400.0, 500.0][..]),
        "the overlapping 999 turnover must be dropped with bar 10",
    );

    let older = controller.request_older(&series).expect("more older");
    assert_eq!(
        controller.apply_older(
            older.generation,
            Ok(response(bars(6..8), None, false)),
            &mut series,
        ),
        LoadApply::Prepended {
            count: 2,
            has_more_older: false
        }
    );
    assert_eq!(series.len(), 9);
    let column = series.turnover().expect("existing sidecar stays present");
    assert_eq!(column.len(), 9);
    assert!(column[0].is_nan() && column[1].is_nan());
    assert_eq!(series.turnover_at(0), None);
    assert_eq!(series.turnover_at(2), Some(80.0));
    assert_eq!(series.turnover_at(8), Some(500.0));
    assert!(!controller.has_more_older());
}

#[test]
fn older_turnover_can_attach_to_plain_series_and_retry_after_invalid_page() {
    let mut controller = DataLoaderController::new(SymbolId::from("PRE"), Period::Min1, 10);
    let mut series = Series::new(SymbolId::from("PRE"), Period::Min1);
    let ticket = controller.refresh();
    assert_eq!(
        controller.apply_latest(
            ticket.generation,
            Ok(response(bars(10..13), None, true)),
            &mut series,
        ),
        LoadApply::Replaced {
            has_more_older: true
        }
    );
    assert_eq!(series.turnover(), None);

    let older = controller.request_older(&series).expect("older request");
    let snapshot = series.clone();
    assert_eq!(
        controller.apply_older(
            older.generation,
            Ok(response(bars(8..10), Some(vec![1.0]), true)),
            &mut series,
        ),
        LoadApply::Failed { retryable: true }
    );
    assert_eq!(
        series, snapshot,
        "mismatched column must not partially prepend bars"
    );
    assert_eq!(series.turnover(), None);
    assert!(matches!(
        controller.status(),
        LoadStatus::Error {
            retryable: true,
            ..
        }
    ));

    let retry = controller.retry(&series).expect("retryable older failure");
    assert_eq!(
        controller.apply_older(
            retry.generation,
            Ok(response(bars(8..10), Some(vec![-1.0, 2.0]), true)),
            &mut series,
        ),
        LoadApply::Failed { retryable: true }
    );
    assert_eq!(series, snapshot, "negative turnover is rejected atomically");

    let retry = controller.retry(&series).expect("retry again");
    assert_eq!(
        controller.apply_older(
            retry.generation,
            Ok(response(bars(8..10), Some(vec![7.0, 8.0]), true)),
            &mut series,
        ),
        LoadApply::Prepended {
            count: 2,
            has_more_older: true
        }
    );
    assert_eq!(series.len(), 5);
    assert_eq!(series.turnover_at(0), Some(7.0));
    assert_eq!(series.turnover_at(1), Some(8.0));
    for index in 2..5 {
        assert_eq!(
            series.turnover_at(index),
            None,
            "existing newer bars remain unknown"
        );
    }
}

#[test]
fn latest_without_turnover_clears_previous_column_and_fresh_epoch_restarts_at_zero() {
    let (mut controller, mut series) = loaded_with_turnover();
    let ticket = controller.refresh();
    assert_eq!(
        controller.apply_latest(
            ticket.generation,
            Ok(response(bars(20..23), None, false)),
            &mut series,
        ),
        LoadApply::Replaced {
            has_more_older: false
        }
    );
    assert_eq!(series.turnover(), None);
    assert_eq!(series.turnover_at(0), None);
    assert_eq!(series.epoch(), 0);
    assert_eq!(series.len(), 3);
}
