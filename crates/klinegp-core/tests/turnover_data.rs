//! 成交额 sidecar：构造、写入、追加、前插、tick 与校验的对齐回归。

use klinegp_core::{Bar, Period, Series, SeriesError, Tick, TickOutcome};

const BASE: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn bar_at(index: i64, volume: f64) -> Bar {
    let open = 100.0 + index as f64 * 0.25;
    let close = open + 0.4;
    Bar {
        ts: BASE + index * STEP,
        open,
        high: close + 0.8,
        low: open - 0.6,
        close,
        volume,
    }
}

fn bars(range: std::ops::Range<i64>) -> Vec<Bar> {
    range
        .map(|index| bar_at(index, 10.0 + index as f64))
        .collect()
}

fn series_with_turnover(start: i64, count: i64, turnover: Vec<f64>) -> Series {
    Series::from_closed_with_turnover("TURN", Period::Min1, bars(start..start + count), turnover)
        .expect("valid fixture")
}

#[test]
fn bar_stays_48_bytes_and_constructor_attaches_aligned_turnover() {
    assert_eq!(std::mem::size_of::<Bar>(), 48);
    let series = series_with_turnover(10, 4, vec![100.0, 200.0, 0.0, 400.0]);
    assert_eq!(series.len(), 4);
    assert_eq!(
        series.turnover(),
        Some(&[100.0, 200.0, 0.0, 400.0][..]),
        "sidecar must stay in input order",
    );
    assert_eq!(series.turnover_at(0), Some(100.0));
    assert_eq!(series.turnover_at(2), Some(0.0));
    assert_eq!(series.turnover_at(4), None);
    assert_eq!(series.revision(), 4);
    assert_eq!(series.epoch(), 0);

    let plain = Series::from_closed("PLAIN", Period::Min1, bars(0..3)).expect("plain series");
    assert_eq!(plain.turnover(), None);
    assert_eq!(plain.turnover_at(0), None);

    let error =
        Series::from_closed_with_turnover("BAD-LEN", Period::Min1, bars(0..3), [10.0, 20.0])
            .expect_err("length must match bars");
    assert_eq!(
        error,
        SeriesError::TurnoverLength {
            expected: 3,
            got: 2,
        }
    );

    for (values, index) in [
        (vec![-1.0, 0.0, 0.0], 0),
        (vec![1.0, f64::NAN, 0.0], 1),
        (vec![1.0, 0.0, f64::INFINITY], 2),
    ] {
        let error =
            Series::from_closed_with_turnover("BAD-VALUE", Period::Min1, bars(0..3), values)
                .expect_err("finite non-negative turnover required");
        assert_eq!(error, SeriesError::InvalidTurnover { index });
    }

    let empty = Series::from_closed_with_turnover(
        "EMPTY",
        Period::Min1,
        std::iter::empty::<Bar>(),
        std::iter::empty::<f64>(),
    )
    .expect("empty bars and empty turnover");
    assert_eq!(empty.turnover(), Some(&[][..]));
    assert_eq!(empty.turnover_at(0), None);
}

#[test]
fn set_turnover_validates_noop_clears_and_advances_epoch() {
    let mut series = Series::from_closed("SET", Period::Min1, bars(0..2)).expect("fixture");
    assert_eq!((series.revision(), series.epoch()), (2, 0));
    series
        .apply_tick(Tick {
            ts: BASE + 2 * STEP,
            price: 101.0,
            volume_delta: 7.0,
        })
        .expect("valid tick");
    assert_eq!(series.len(), 3, "two closed plus forming");

    let before = series.clone();
    assert_eq!(
        series.set_turnover(Some(vec![1.0, 2.0])),
        Err(SeriesError::TurnoverLength {
            expected: 3,
            got: 2,
        })
    );
    assert_eq!(series, before, "failed length check leaves state unchanged");
    assert_eq!(
        series.set_turnover(Some(vec![1.0, 2.0, f64::NAN])),
        Err(SeriesError::InvalidTurnover { index: 2 })
    );
    assert_eq!(series, before, "failed value check leaves state unchanged");

    series
        .set_turnover(Some(vec![1.0, 2.0, 3.0]))
        .expect("valid full column");
    // 两次构造追加、一次 tick、一次成交额替换：revision=4；历史原点因新增列变为 1。
    assert_eq!((series.revision(), series.epoch()), (4, 1));
    assert_eq!(series.turnover_at(2), Some(3.0));
    let after_set = series.clone();
    series
        .set_turnover(Some(vec![1.0, 2.0, 3.0]))
        .expect("same content is no-op");
    assert_eq!(
        series, after_set,
        "same content must not bump revision/epoch"
    );

    series.set_turnover(None).expect("clear");
    assert_eq!((series.revision(), series.epoch()), (5, 2));
    assert_eq!(series.turnover(), None);
    assert_eq!(series.turnover_at(0), None);
    let cleared = series.clone();
    series.set_turnover(None).expect("clear twice is no-op");
    assert_eq!(series, cleared);
}

#[test]
fn append_and_tick_keep_existing_turnover_and_mark_new_positions_unknown() {
    let mut series = series_with_turnover(10, 3, vec![100.0, 200.0, 300.0]);
    series.append_closed(bar_at(13, 13.0)).expect("append");
    assert_eq!(series.len(), 4);
    assert_eq!(series.turnover().expect("column exists").len(), 4);
    assert_eq!(series.turnover_at(0), Some(100.0));
    assert_eq!(series.turnover_at(2), Some(300.0));
    assert_eq!(
        series.turnover_at(3),
        None,
        "plain append is unknown, not zero"
    );
    let clone = series.clone();
    assert_eq!(
        clone, series,
        "NaN sentinel compares equal for same-position unknowns"
    );

    series
        .append_closed_with_turnover(bar_at(14, 14.0), Some(550.0))
        .expect("append with turnover");
    assert_eq!(series.turnover_at(3), None);
    assert_eq!(series.turnover_at(4), Some(550.0));
    let before_bad = series.clone();
    assert_eq!(
        series.append_closed_with_turnover(bar_at(15, 15.0), Some(-2.0)),
        Err(SeriesError::InvalidTurnover { index: 0 })
    );
    assert_eq!(series, before_bad, "invalid appended turnover is atomic");

    let forming_ts = BASE + 15 * STEP;
    assert_eq!(
        series
            .apply_tick(Tick {
                ts: forming_ts,
                price: 104.0,
                volume_delta: 3.0,
            })
            .expect("start forming"),
        TickOutcome::StartedForming
    );
    assert_eq!(series.turnover_at(5), None, "new forming starts unknown");
    assert_eq!(series.turnover().expect("column").len(), series.len());
    assert_eq!(
        series
            .apply_tick(Tick {
                ts: forming_ts,
                price: 104.5,
                volume_delta: 2.0,
            })
            .expect("update forming"),
        TickOutcome::UpdatedForming
    );
    assert_eq!(series.turnover().expect("column").len(), series.len());
    assert_eq!(
        series.turnover_at(4),
        Some(550.0),
        "updating forming keeps closed values"
    );
    assert_eq!(series.turnover_at(5), None);
    assert_eq!(
        series
            .apply_tick(Tick {
                ts: forming_ts + STEP,
                price: 105.0,
                volume_delta: 4.0,
            })
            .expect("roll forming"),
        TickOutcome::RolledForming
    );
    assert_eq!(series.turnover().expect("column").len(), series.len());
    assert_eq!(series.turnover_at(0), Some(100.0));
    assert_eq!(series.turnover_at(4), Some(550.0));
    assert_eq!(
        series.turnover_at(5),
        None,
        "promoted forming stays unknown"
    );
    assert_eq!(series.turnover_at(6), None, "new forming starts unknown");
}

#[test]
fn prepend_with_turnover_aligns_prefix_and_preserves_old_values() {
    let mut series = series_with_turnover(10, 3, vec![100.0, 200.0, 300.0]);
    assert_eq!(
        series.prepend_closed_with_turnover(bars(8..10), [10.0, 20.0]),
        Ok(2)
    );
    assert_eq!(series.len(), 5);
    assert_eq!(
        series.turnover(),
        Some(&[10.0, 20.0, 100.0, 200.0, 300.0][..]),
        "provided older values prepend in order and old column shifts intact",
    );

    let before = series.clone();
    assert_eq!(
        series.prepend_closed_with_turnover(bars(6..8), [5.0]),
        Err(SeriesError::TurnoverLength {
            expected: 2,
            got: 1,
        })
    );
    assert_eq!(series, before, "length error is atomic");
    assert_eq!(
        series.prepend_closed_with_turnover(bars(6..8), [5.0, f64::NAN]),
        Err(SeriesError::InvalidTurnover { index: 1 })
    );
    assert_eq!(series, before, "value error is atomic");

    assert_eq!(series.prepend_closed(bars(6..8)), Ok(2));
    assert_eq!(series.len(), 7);
    let column = series.turnover().expect("column retained");
    assert_eq!(column.len(), 7);
    assert!(column[0].is_nan() && column[1].is_nan());
    assert_eq!(series.turnover_at(0), None);
    assert_eq!(series.turnover_at(1), None);
    assert_eq!(series.turnover_at(2), Some(10.0));
    assert_eq!(series.turnover_at(6), Some(300.0));
}

#[test]
fn sidecar_can_start_later_via_append_or_prepend_without_faking_past_values() {
    let mut appended = Series::from_closed("APP", Period::Min1, bars(0..3)).expect("fixture");
    let revision = appended.revision();
    appended
        .append_closed_with_turnover(bar_at(3, 13.0), Some(42.0))
        .expect("attach on append");
    assert_eq!(appended.revision(), revision + 1);
    assert_eq!(appended.epoch(), 1, "new column makes indicators rebuild");
    assert_eq!(appended.turnover().expect("column").len(), 4);
    for index in 0..3 {
        assert_eq!(
            appended.turnover_at(index),
            None,
            "past values remain unknown"
        );
    }
    assert_eq!(appended.turnover_at(3), Some(42.0));
    appended
        .append_closed_with_turnover(bar_at(4, 14.0), None)
        .expect("append without turnover keeps column");
    assert_eq!(appended.turnover_at(4), None);
    assert_eq!(appended.turnover_at(3), Some(42.0));

    let mut prepended = Series::from_closed("PRE", Period::Min1, bars(10..12)).expect("fixture");
    prepended
        .prepend_closed_with_turnover(bars(8..10), [8.0, 9.0])
        .expect("attach on prepend");
    assert_eq!(prepended.len(), 4);
    let column = prepended.turnover().expect("prepend attached a column");
    assert_eq!(&column[..2], &[8.0, 9.0]);
    assert!(
        column[2].is_nan() && column[3].is_nan(),
        "existing newer positions are unknown"
    );
    assert_eq!(prepended.turnover_at(0), Some(8.0));
    assert_eq!(prepended.turnover_at(2), None);
}
