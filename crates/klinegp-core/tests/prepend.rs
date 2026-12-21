//! P5 历史前插（`Series::prepend_closed` / `epoch`）与指标运行时 epoch 全量重建测试。

use std::ops::Range;

use klinegp_core::data::{Bar, BarError, Period, Series, SeriesError, Tick, TickOutcome};
use klinegp_core::indicator::{
    IndicatorKey, IndicatorKind, IndicatorRuntime, SyncStats, create_indicator,
};

const MINUTE: i64 = 60_000;
const BASE_TS: i64 = 1_700_000_000_000;

/// 按全局下标生成一根确定性合法 bar：下标同时决定时间戳、价格形态与成交量。
fn bar_at(index: i64) -> Bar {
    let close = 100.0 + index.rem_euclid(19) as f64 * 0.6 + index as f64 * 0.04;
    let open = close - if index.rem_euclid(2) == 0 { 0.3 } else { -0.25 };
    let high = open.max(close) + 0.6 + index.rem_euclid(3) as f64 * 0.1;
    let low = open.min(close) - 0.5 - index.rem_euclid(5) as f64 * 0.05;
    let volume = 1_000.0 + index.rem_euclid(7) as f64 * 35.0;
    Bar {
        ts: BASE_TS + index * MINUTE,
        open,
        high,
        low,
        close,
        volume,
    }
}

fn bars(range: Range<i64>) -> Vec<Bar> {
    range.map(bar_at).collect()
}

fn series_from_slice(bars: &[Bar]) -> Series {
    Series::from_closed("TEST", Period::Min1, bars.iter().copied()).expect("valid fixture bars")
}

fn series_of(range: Range<i64>) -> Series {
    series_from_slice(&bars(range))
}

/// 给无 forming 的序列在最后 closed 的下一分钟接上一个由 tick 起始的 forming。
fn attach_forming(series: &mut Series) -> Bar {
    let last = series.last().expect("forming fixture needs a bar");
    let tick = Tick {
        ts: last.ts + MINUTE,
        price: last.close + 0.35,
        volume_delta: 25.0,
    };
    assert_eq!(series.apply_tick(tick), Ok(TickOutcome::StartedForming));
    *series.forming().expect("apply_tick creates forming")
}

type Snapshot = (Vec<Bar>, Option<Bar>, u64, u64, usize);

fn snapshot(series: &Series) -> Snapshot {
    (
        series.closed().to_vec(),
        series.forming().copied(),
        series.revision(),
        series.epoch(),
        series.len(),
    )
}

fn default_keys() -> Vec<IndicatorKey> {
    IndicatorKind::ALL
        .into_iter()
        .map(IndicatorKey::default_for)
        .collect()
}

fn runtime_outputs(runtime: &IndicatorRuntime) -> Vec<Vec<f64>> {
    (0..runtime.outputs().len())
        .map(|output| runtime.values(output).expect("valid output index").to_vec())
        .collect()
}

fn assert_outputs_close(actual: &[Vec<f64>], expected: &[Vec<f64>], context: &str) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "{context}: output count differs"
    );
    for (output, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
        assert_eq!(
            a.len(),
            e.len(),
            "{context}: output {output} length differs"
        );
        for i in 0..a.len() {
            if e[i].is_nan() {
                assert!(
                    a[i].is_nan(),
                    "{context}: output {output} index {i} expected NaN, got {}",
                    a[i]
                );
            } else {
                assert!(
                    a[i].is_finite(),
                    "{context}: output {output} index {i} not finite: {}",
                    a[i]
                );
                let diff = (a[i] - e[i]).abs();
                assert!(
                    diff < 1e-9,
                    "{context}: output {output} index {i}: actual {} expected {} diff {diff}",
                    a[i],
                    e[i]
                );
            }
        }
    }
}

/// 断言运行时与“对同一序列从零同步的新运行时”以及 `recompute_all` 逐点一致。
fn assert_runtime_matches_fresh(runtime: &IndicatorRuntime, series: &Series, context: &str) {
    let key = runtime.builtin_key().expect("builtin runtime").clone();
    let mut fresh = IndicatorRuntime::from_key(&key).expect("valid runtime key");
    let _ = fresh.sync(series);
    assert_eq!(runtime.len(), fresh.len(), "{context}: total len");
    assert_eq!(
        runtime.closed_len(),
        fresh.closed_len(),
        "{context}: committed closed len"
    );
    assert_eq!(
        runtime.has_forming(),
        fresh.has_forming(),
        "{context}: forming presence"
    );
    assert_outputs_close(
        &runtime_outputs(runtime),
        &runtime_outputs(&fresh),
        &format!("{context}: fresh runtime"),
    );
    let whole = create_indicator(&key)
        .expect("valid indicator key")
        .recompute_all(series);
    assert_outputs_close(
        &runtime_outputs(runtime),
        &whole,
        &format!("{context}: recompute_all"),
    );
    assert_eq!(runtime.len(), series.len(), "{context}: series len");
    for output in 0..runtime.outputs().len() {
        assert_eq!(
            runtime.values(output).expect("valid output index").len(),
            series.len(),
            "{context}: output {output} covers every series row"
        );
    }
}

// ---------------------------------------------------------------- Series prepend / epoch

#[test]
fn prepend_multi_bar_preserves_closed_order_and_indexing() {
    let mut series = series_of(10..14);
    let original_first = series.closed()[0];
    let original_last = *series.closed().last().expect("non-empty fixture");
    assert_eq!(series.epoch(), 0);

    let older = bars(7..10);
    assert_eq!(series.prepend_closed(older.iter().copied()), Ok(3));

    let expected = bars(7..14);
    assert_eq!(series.closed(), expected.as_slice());
    assert_eq!(series.len_closed(), 7);
    assert_eq!(series.len(), 7);
    assert_eq!(series.period(), Period::Min1);
    assert_eq!(series.get(0), Some(expected[0]));
    assert_eq!(series.get(2), Some(expected[2]));
    assert_eq!(series.get(3), Some(original_first));
    assert_eq!(series.get(6), Some(original_last));
    assert_eq!(series.get(7), None);
    assert_eq!(series.last(), Some(original_last));
    assert_eq!(series.forming(), None);
}

#[test]
fn prepend_empty_input_is_a_noop_for_empty_and_nonempty_series() {
    let mut empty = Series::new("EMPTY", Period::Min1);
    let before = snapshot(&empty);
    assert_eq!(empty.prepend_closed(std::iter::empty::<Bar>()), Ok(0));
    assert_eq!(snapshot(&empty), before);
    assert_eq!(empty.epoch(), 0);

    let mut series = series_of(10..14);
    let _ = attach_forming(&mut series);
    let before = snapshot(&series);
    assert_eq!(series.prepend_closed(Vec::<Bar>::new()), Ok(0));
    assert_eq!(snapshot(&series), before);
}

#[test]
fn prepend_validates_every_incoming_bar_atomically() {
    let mut base = series_of(20..25);
    let _ = attach_forming(&mut base);

    let mut high_bad = bar_at(10);
    high_bad.high = high_bad.open.max(high_bad.close) - 0.25;
    let high_expected = BarError::InvalidOhlc {
        open: high_bad.open,
        high: high_bad.high,
        low: high_bad.low,
        close: high_bad.close,
    };

    let mut low_bad = bar_at(10);
    low_bad.low = low_bad.open.min(low_bad.close) + 0.25;
    let low_expected = BarError::InvalidOhlc {
        open: low_bad.open,
        high: low_bad.high,
        low: low_bad.low,
        close: low_bad.close,
    };

    let mut nan_close = bar_at(10);
    nan_close.close = f64::NAN;

    let mut inf_high = bar_at(10);
    inf_high.high = f64::INFINITY;

    let mut negative_volume = bar_at(10);
    negative_volume.volume = -1.25;

    let mut nan_volume = bar_at(10);
    nan_volume.volume = f64::NAN;

    let cases = vec![
        ("high below body", high_bad, high_expected),
        ("low above body", low_bad, low_expected),
        (
            "NaN close",
            nan_close,
            BarError::NonFinite { field: "close" },
        ),
        (
            "infinite high",
            inf_high,
            BarError::NonFinite { field: "high" },
        ),
        (
            "negative volume",
            negative_volume,
            BarError::NegativeVolume { volume: -1.25 },
        ),
        (
            "NaN volume",
            nan_volume,
            BarError::NonFinite { field: "volume" },
        ),
    ];

    for (name, invalid, expected) in cases {
        let mut series = base.clone();
        let before = snapshot(&series);
        let incoming = vec![bar_at(8), invalid, bar_at(11)];
        let result = series.prepend_closed(incoming);
        assert_eq!(result, Err(SeriesError::Bar(expected)), "{name}");
        assert_eq!(snapshot(&series), before, "{name}: failure must be atomic");
    }
}

#[test]
fn prepend_rejects_non_increasing_incoming_timestamps_atomically() {
    let mut base = series_of(20..25);
    let _ = attach_forming(&mut base);

    let cases: Vec<(&str, Vec<Bar>, i64, i64)> = vec![
        (
            "unordered",
            vec![bar_at(10), bar_at(12), bar_at(11)],
            bar_at(12).ts,
            bar_at(11).ts,
        ),
        (
            "duplicate",
            vec![bar_at(10), bar_at(10), bar_at(19)],
            bar_at(10).ts,
            bar_at(10).ts,
        ),
        (
            "descending",
            vec![bar_at(12), bar_at(11)],
            bar_at(12).ts,
            bar_at(11).ts,
        ),
    ];
    for (name, incoming, previous, got) in cases {
        let mut series = base.clone();
        let before = snapshot(&series);
        assert_eq!(
            series.prepend_closed(incoming),
            Err(SeriesError::NonIncreasingTimestamp { previous, got }),
            "{name}"
        );
        assert_eq!(snapshot(&series), before, "{name}: failure must be atomic");
    }

    // 连空序列也要求输入内部严格递增；失败后仍为空且 epoch 仍为 0。
    let mut empty = Series::new("EMPTY", Period::Min1);
    let before = snapshot(&empty);
    assert_eq!(
        empty.prepend_closed(vec![bar_at(10), bar_at(10)]),
        Err(SeriesError::NonIncreasingTimestamp {
            previous: bar_at(10).ts,
            got: bar_at(10).ts,
        })
    );
    assert_eq!(snapshot(&empty), before);
}

#[test]
fn prepend_rejects_last_timestamp_not_older_than_earliest_closed() {
    let mut base = series_of(20..25);
    let _ = attach_forming(&mut base);
    let earliest = base.closed()[0].ts;

    let cases = [
        ("equal", vec![bar_at(18), bar_at(19), bar_at(20)]),
        ("later", vec![bar_at(18), bar_at(19), bar_at(21)]),
        ("single equal", vec![bar_at(20)]),
        ("single later", vec![bar_at(28)]),
    ];
    for (name, incoming) in cases {
        let got_ts = incoming.last().expect("non-empty incoming").ts;
        let mut series = base.clone();
        let before = snapshot(&series);
        assert_eq!(
            series.prepend_closed(incoming),
            Err(SeriesError::PrependNotOlder {
                existing_ts: earliest,
                got_ts,
            }),
            "{name}"
        );
        assert_eq!(snapshot(&series), before, "{name}: failure must be atomic");
    }

    let message = SeriesError::PrependNotOlder {
        existing_ts: 123,
        got_ts: 456,
    }
    .to_string();
    assert!(
        message.contains("123") && message.contains("456"),
        "display should include both timestamps: {message}"
    );
}

#[test]
fn prepend_with_only_forming_uses_forming_ts_and_then_append_promotes_it() {
    let mut series = Series::new("TEST", Period::Min1);
    let tick = Tick {
        ts: bar_at(10).ts,
        price: 101.5,
        volume_delta: 20.0,
    };
    assert_eq!(series.apply_tick(tick), Ok(TickOutcome::StartedForming));
    let forming_before = *series.forming().expect("tick starts forming");
    assert_eq!(series.revision(), 1);

    // closed 为空：最早 bar 是 forming，最后待前插 ts 与它相等/更晚均拒绝。
    let before = snapshot(&series);
    assert_eq!(
        series.prepend_closed(vec![bar_at(8), bar_at(10)]),
        Err(SeriesError::PrependNotOlder {
            existing_ts: forming_before.ts,
            got_ts: forming_before.ts,
        })
    );
    assert_eq!(snapshot(&series), before);
    assert_eq!(
        series.prepend_closed(vec![bar_at(9), bar_at(11)]),
        Err(SeriesError::PrependNotOlder {
            existing_ts: forming_before.ts,
            got_ts: bar_at(11).ts,
        })
    );
    assert_eq!(snapshot(&series), before);

    let incoming = bars(8..10);
    assert_eq!(series.prepend_closed(incoming.clone()), Ok(2));
    assert_eq!(series.epoch(), 1);
    assert_eq!(series.revision(), 2);
    assert_eq!(series.closed(), incoming.as_slice());
    assert_eq!(series.forming(), Some(&forming_before));
    assert_eq!(series.len(), 3);

    let next = bar_at(11);
    assert_eq!(series.append_closed(next), Ok(()));
    let mut expected = incoming.clone();
    expected.push(forming_before);
    expected.push(next);
    assert_eq!(series.closed(), expected.as_slice());
    assert!(series.forming().is_none());
    assert_eq!(series.len(), 4);
    assert_eq!(series.len_closed(), 4);
    assert_eq!(series.epoch(), 1);
    assert_eq!(series.revision(), 3);
    for pair in series.closed().windows(2) {
        assert!(pair[0].ts < pair[1].ts, "closed must be strictly ascending");
    }
}

#[test]
fn prepend_with_closed_and_forming_uses_first_closed_as_earliest() {
    let mut series = series_of(20..25);
    let forming = attach_forming(&mut series);
    let earliest = series.closed()[0].ts;
    let revision_before = series.revision();
    let before = snapshot(&series);

    // 最后一根 21 仍早于 forming(25)，但不早于第一根 closed(20)，故拒绝。
    assert_eq!(
        series.prepend_closed(bars(19..22)),
        Err(SeriesError::PrependNotOlder {
            existing_ts: earliest,
            got_ts: bar_at(21).ts,
        })
    );
    assert_eq!(snapshot(&series), before);

    let incoming = bars(18..20);
    assert_eq!(series.prepend_closed(incoming.clone()), Ok(2));
    assert_eq!(series.epoch(), 1);
    assert_eq!(series.revision(), revision_before + 1);
    assert_eq!(series.forming(), Some(&forming));
    assert_eq!(&series.closed()[..2], incoming.as_slice());
    assert_eq!(series.closed()[2], bar_at(20));
    assert_eq!(series.len_closed(), 7);
    assert_eq!(series.len(), 8);
    assert_eq!(series.closed().last(), Some(&bar_at(24)));
    assert_eq!(series.last(), Some(forming));
}

#[test]
fn prepend_into_empty_series_has_no_oldest_timestamp_constraint() {
    let mut series = Series::new("EMPTY", Period::Min1);
    assert_eq!(series.epoch(), 0);
    assert_eq!(series.revision(), 0);
    assert!(series.is_empty());

    let incoming = bars(100..103);
    assert_eq!(series.prepend_closed(incoming.clone()), Ok(3));
    assert_eq!(series.closed(), incoming.as_slice());
    assert_eq!(series.len(), 3);
    assert_eq!(series.len_closed(), 3);
    assert_eq!(series.forming(), None);
    assert_eq!(series.revision(), 1);
    assert_eq!(series.epoch(), 1);
    for (index, expected) in incoming.iter().enumerate() {
        assert_eq!(series.get(index), Some(*expected));
    }
}

#[test]
fn prepend_bumps_revision_and_epoch_once_for_a_multi_bar_batch() {
    let mut series = series_of(10..13);
    let before_revision = series.revision();
    assert_eq!(before_revision, 3);
    assert_eq!(series.epoch(), 0);

    let first_batch = bars(5..10);
    let first_count = first_batch.len();
    assert_eq!(series.prepend_closed(first_batch), Ok(first_count));
    assert_eq!(series.revision(), before_revision + 1);
    assert_eq!(series.epoch(), 1);
    assert_eq!(series.len_closed(), 8);

    let second_batch = bars(1..5);
    let second_count = second_batch.len();
    let before_revision = series.revision();
    assert_eq!(series.prepend_closed(second_batch), Ok(second_count));
    assert_eq!(series.revision(), before_revision + 1);
    assert_eq!(series.epoch(), 2);
    assert_eq!(series.len_closed(), 12);
    let expected = bars(1..13);
    assert_eq!(series.closed(), expected.as_slice());
}

#[test]
fn repeated_prepends_increment_epoch_and_revision_each_time() {
    let mut series = series_of(30..32);
    let mut epoch = 0_u64;
    let mut revision = series.revision();

    for incoming in [bars(28..30), bars(25..28), bars(24..25)] {
        let count = incoming.len();
        assert_eq!(series.prepend_closed(incoming), Ok(count));
        epoch += 1;
        revision += 1;
        assert_eq!(series.epoch(), epoch);
        assert_eq!(series.revision(), revision);
    }

    assert_eq!(epoch, 3);
    assert_eq!(series.epoch(), 3);
    assert_eq!(series.revision(), 5);
    let expected = bars(24..32);
    assert_eq!(series.closed(), expected.as_slice());
}

#[test]
fn append_and_tick_keep_epoch_while_successful_prepend_increments_it() {
    let mut series = series_of(10..12);
    assert_eq!(series.epoch(), 0);

    assert_eq!(series.append_closed(bar_at(12)), Ok(()));
    assert_eq!(series.epoch(), 0);

    let tick_ts = bar_at(13).ts;
    let tick_price = bar_at(13).close;
    assert_eq!(
        series.apply_tick(Tick {
            ts: tick_ts,
            price: tick_price,
            volume_delta: 20.0,
        }),
        Ok(TickOutcome::StartedForming)
    );
    assert_eq!(series.epoch(), 0);

    // 失败的前插不得改变 epoch。
    assert_eq!(
        series.prepend_closed(vec![bar_at(8), bar_at(13)]),
        Err(SeriesError::PrependNotOlder {
            existing_ts: bar_at(10).ts,
            got_ts: bar_at(13).ts,
        })
    );
    assert_eq!(series.epoch(), 0);

    assert_eq!(series.prepend_closed(bars(8..10)), Ok(2));
    assert_eq!(series.epoch(), 1);

    assert_eq!(series.append_closed(bar_at(14)), Ok(()));
    assert_eq!(series.epoch(), 1);

    let next_tick_ts = bar_at(15).ts;
    let next_tick_price = bar_at(15).close;
    assert_eq!(
        series.apply_tick(Tick {
            ts: next_tick_ts,
            price: next_tick_price,
            volume_delta: 30.0,
        }),
        Ok(TickOutcome::StartedForming)
    );
    assert_eq!(series.epoch(), 1);
    assert_eq!(series.len_closed(), 7);
    assert_eq!(series.len(), 8);
}

// ---------------------------------------------------------------- IndicatorRuntime epoch rebuild

#[test]
fn runtime_epoch_change_rebuilds_all_outputs_for_every_default_indicator() {
    let existing = bars(20..60);
    let older = bars(0..20);

    for with_forming in [false, true] {
        let mut base = series_from_slice(&existing);
        if with_forming {
            let _ = attach_forming(&mut base);
        }
        for key in default_keys() {
            let mut series = base.clone();
            let mut runtime = IndicatorRuntime::from_key(&key).expect("valid default key");
            let context = format!("{} with_forming={with_forming}", key.display_name());

            let initial = runtime.sync(&series);
            assert_eq!(
                initial,
                SyncStats {
                    appended_closed: existing.len(),
                    forming_recomputed: with_forming,
                    rebuilt: false,
                },
                "{context}: initial epoch-0 sync is incremental"
            );
            assert_runtime_matches_fresh(&runtime, &series, &format!("{context} initial"));

            assert_eq!(
                series.prepend_closed(older.iter().copied()),
                Ok(older.len()),
                "{context}: prepend"
            );
            assert_eq!(series.epoch(), 1);

            let rebuilt = runtime.sync(&series);
            assert_eq!(
                rebuilt,
                SyncStats {
                    appended_closed: 0,
                    forming_recomputed: with_forming,
                    rebuilt: true,
                },
                "{context}: epoch change must rebuild"
            );
            assert_eq!(runtime.len(), series.len(), "{context}: rebuilt total len");
            assert_eq!(
                runtime.closed_len(),
                series.closed().len(),
                "{context}: rebuilt closed len"
            );
            assert_eq!(
                runtime.has_forming(),
                with_forming,
                "{context}: rebuilt forming flag"
            );
            assert_runtime_matches_fresh(&runtime, &series, &format!("{context} rebuilt"));

            let repeat = runtime.sync(&series);
            assert_eq!(
                repeat,
                SyncStats {
                    appended_closed: 0,
                    forming_recomputed: with_forming,
                    rebuilt: false,
                },
                "{context}: next sync must not rebuild again"
            );
            assert_runtime_matches_fresh(&runtime, &series, &format!("{context} repeat"));
        }
    }
}

#[test]
fn runtime_after_prepend_rebuild_continues_incremental_append_and_tick() {
    let existing = bars(20..50);
    let older = bars(5..20);

    for with_forming in [false, true] {
        let mut base = series_from_slice(&existing);
        if with_forming {
            let _ = attach_forming(&mut base);
        }
        for key in default_keys() {
            let mut series = base.clone();
            let mut runtime = IndicatorRuntime::from_key(&key).expect("valid default key");
            let context = format!("{} with_forming={with_forming}", key.display_name());

            let initial = runtime.sync(&series);
            assert!(!initial.rebuilt, "{context}: initial sync");
            assert_eq!(
                series.prepend_closed(older.iter().copied()),
                Ok(older.len()),
                "{context}: prepend"
            );
            let rebuilt = runtime.sync(&series);
            assert_eq!(
                rebuilt,
                SyncStats {
                    appended_closed: 0,
                    forming_recomputed: with_forming,
                    rebuilt: true,
                },
                "{context}: epoch sync rebuilds"
            );
            assert_runtime_matches_fresh(&runtime, &series, &format!("{context} rebuilt"));

            // forming 存在时 append 会先晋升旧 forming 再追加 bar，因此一次新增两根 closed。
            let append_index = if with_forming { 51 } else { 50 };
            assert_eq!(series.append_closed(bar_at(append_index)), Ok(()));
            let appended = runtime.sync(&series);
            assert!(!appended.rebuilt, "{context}: append must stay incremental");
            assert_eq!(
                appended.appended_closed,
                if with_forming { 2 } else { 1 },
                "{context}: append promotes forming and/or adds the new closed bar"
            );
            assert!(
                !appended.forming_recomputed,
                "{context}: append has no forming"
            );
            assert_eq!(series.epoch(), 1);
            assert_runtime_matches_fresh(&runtime, &series, &format!("{context} append"));

            let last_closed = *series.closed().last().expect("closed bars exist");
            let tick_ts = last_closed.ts + MINUTE;
            assert_eq!(
                series.apply_tick(Tick {
                    ts: tick_ts,
                    price: last_closed.close + 0.4,
                    volume_delta: 12.0,
                }),
                Ok(TickOutcome::StartedForming),
                "{context}: start forming after prepend/append"
            );
            let started = runtime.sync(&series);
            assert_eq!(
                started,
                SyncStats {
                    appended_closed: 0,
                    forming_recomputed: true,
                    rebuilt: false,
                },
                "{context}: tick after prepend must only recompute forming"
            );
            assert_runtime_matches_fresh(&runtime, &series, &format!("{context} tick start"));

            assert_eq!(
                series.apply_tick(Tick {
                    ts: tick_ts,
                    price: last_closed.close - 0.15,
                    volume_delta: 5.0,
                }),
                Ok(TickOutcome::UpdatedForming),
                "{context}: update forming"
            );
            let updated = runtime.sync(&series);
            assert_eq!(
                updated,
                SyncStats {
                    appended_closed: 0,
                    forming_recomputed: true,
                    rebuilt: false,
                },
                "{context}: updated tick must only recompute forming"
            );
            assert_runtime_matches_fresh(&runtime, &series, &format!("{context} tick update"));

            assert_eq!(
                series.apply_tick(Tick {
                    ts: tick_ts + MINUTE,
                    price: last_closed.close + 0.65,
                    volume_delta: 9.0,
                }),
                Ok(TickOutcome::RolledForming),
                "{context}: roll forming"
            );
            let rolled = runtime.sync(&series);
            assert_eq!(
                rolled,
                SyncStats {
                    appended_closed: 1,
                    forming_recomputed: true,
                    rebuilt: false,
                },
                "{context}: rolled tick appends one closed bar incrementally"
            );
            assert_eq!(series.epoch(), 1);
            assert_runtime_matches_fresh(&runtime, &series, &format!("{context} tick roll"));
        }
    }
}

#[test]
fn runtime_normal_sync_without_prepend_never_rebuilds() {
    let first = series_of(10..30);
    let second_base = series_of(10..45);

    for key in default_keys() {
        let mut runtime = IndicatorRuntime::from_key(&key).expect("valid default key");
        let context = key.display_name();

        let first_stats = runtime.sync(&first);
        assert_eq!(
            first_stats,
            SyncStats {
                appended_closed: 20,
                forming_recomputed: false,
                rebuilt: false,
            },
            "{context}: epoch-0 initial sync"
        );

        let mut second = second_base.clone();
        let second_stats = runtime.sync(&second);
        assert_eq!(
            second_stats,
            SyncStats {
                appended_closed: 15,
                forming_recomputed: false,
                rebuilt: false,
            },
            "{context}: same-epoch growth stays incremental"
        );

        let _ = attach_forming(&mut second);
        let with_forming = runtime.sync(&second);
        assert_eq!(
            with_forming,
            SyncStats {
                appended_closed: 0,
                forming_recomputed: true,
                rebuilt: false,
            },
            "{context}: same-epoch forming stays incremental"
        );
        let repeat = runtime.sync(&second);
        assert_eq!(
            repeat,
            SyncStats {
                appended_closed: 0,
                forming_recomputed: true,
                rebuilt: false,
            },
            "{context}: repeat sync stays incremental"
        );
        assert_runtime_matches_fresh(&runtime, &second, &format!("{context} normal sync"));
    }
}
