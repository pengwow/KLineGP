//! `Series::apply_bar` 完整 bar 更新语义：结果枚举、成交额 sidecar、校验顺序与不变量。

use klinegp_core::data::{BarDropReason as DataBarDropReason, BarOutcome as DataBarOutcome};
use klinegp_core::{Bar, BarDropReason, BarOutcome, Period, Series, SeriesError};

const STEP: i64 = 60_000;

fn bar(ts: i64, open: f64, high: f64, low: f64, close: f64, volume: f64) -> Bar {
    Bar {
        ts,
        open,
        high,
        low,
        close,
        volume,
    }
}

fn bar0() -> Bar {
    bar(0, 100.0, 102.0, 99.0, 101.0, 10.0)
}

fn bar1() -> Bar {
    bar(STEP, 101.0, 103.0, 100.0, 102.0, 11.0)
}

fn bar2() -> Bar {
    bar(2 * STEP, 103.0, 105.0, 102.0, 104.0, 20.0)
}

fn bar2_updated() -> Bar {
    bar(2 * STEP, 110.0, 112.0, 108.0, 109.5, 25.0)
}

fn bar3() -> Bar {
    bar(3 * STEP, 115.0, 118.0, 114.0, 117.0, 30.0)
}

fn bar_stale() -> Bar {
    bar(150_000, 106.0, 108.0, 105.0, 107.0, 5.0)
}

/// sidecar 用 NaN 表示未知，逐项对比时把同位 NaN 视为相等。
fn assert_turnover_same(actual: Option<&[f64]>, expected: Option<&[f64]>) {
    match (actual, expected) {
        (None, None) => {}
        (Some(actual), Some(expected)) => {
            assert_eq!(actual.len(), expected.len());
            for (index, (x, y)) in actual.iter().zip(expected).enumerate() {
                assert!(
                    (x.is_nan() && y.is_nan()) || x.to_bits() == y.to_bits() || x == y,
                    "turnover index {index}: {x} != {y}"
                );
            }
        }
        (actual, expected) => panic!("turnover presence mismatch: {actual:?} != {expected:?}"),
    }
}

#[test]
fn apply_bar_covers_all_outcomes() {
    // data 模块与 crate 根导出的是同一组类型。
    assert_eq!(BarOutcome::StartedForming, DataBarOutcome::StartedForming);
    assert_eq!(
        BarDropReason::StaleLowerTs {
            bar_ts: 1,
            forming_ts: 2
        },
        DataBarDropReason::StaleLowerTs {
            bar_ts: 1,
            forming_ts: 2
        }
    );

    let mut series = Series::from_closed("P-APPLY-BAR", Period::Min1, vec![bar0(), bar1()])
        .expect("valid fixture");
    // from_closed 复用 append_closed：每根 closed bar 计一次 revision，基线为 2。
    let start_revision = series.revision();
    assert_eq!(start_revision, 2);

    // 无 forming：建立第一根 forming。
    assert_eq!(
        series.apply_bar(bar2(), None),
        Ok(BarOutcome::StartedForming)
    );
    assert_eq!(series.len(), 3);
    assert_eq!(series.forming(), Some(&bar2()));
    assert_eq!(series.revision(), start_revision + 1);

    // 同 ts：全量替换 forming（不是 max/min 合并），并写入成交额。
    assert_eq!(
        series.apply_bar(bar2_updated(), Some(2.0)),
        Ok(BarOutcome::UpdatedForming)
    );
    assert_eq!(series.forming(), Some(&bar2_updated()));
    assert_eq!(series.turnover_at(2), Some(2.0));
    assert_eq!(series.revision(), start_revision + 2);
    assert_eq!(series.len(), 3);
    assert_eq!(series.len_closed(), 2);

    // 更晚 ts：旧 forming 原样收盘并建立新 forming。
    assert_eq!(
        series.apply_bar(bar3(), Some(4.0)),
        Ok(BarOutcome::RolledForming)
    );
    assert_eq!(series.closed().last(), Some(&bar2_updated()));
    assert_eq!(series.forming(), Some(&bar3()));
    assert_eq!(series.turnover_at(2), Some(2.0));
    assert_eq!(series.turnover_at(3), Some(4.0));
    assert_eq!(series.revision(), start_revision + 3);
    assert_eq!(series.len(), 4);
    assert_eq!(series.len_closed(), 3);

    // 早于 forming 的 ts：丢弃且序列、revision、sidecar 全部不变。
    let before = series.clone();
    assert_eq!(
        series.apply_bar(bar_stale(), None),
        Ok(BarOutcome::Dropped(BarDropReason::StaleLowerTs {
            bar_ts: 150_000,
            forming_ts: 180_000,
        }))
    );
    assert_eq!(series.len(), before.len());
    assert_eq!(series.closed(), before.closed());
    assert_eq!(series.forming(), before.forming());
    assert_eq!(series.revision(), before.revision());
    assert_turnover_same(series.turnover(), before.turnover());
    assert_eq!(series, before);

    // 无 forming 的序列：不晚于最后 closed 的 bar 已收盘丢弃，序列不变。
    let mut no_forming = Series::from_closed("P-APPLY-BAR", Period::Min1, vec![bar0(), bar1()])
        .expect("valid fixture");
    let before = no_forming.clone();
    assert_eq!(
        no_forming.apply_bar(bar1(), Some(2.0)),
        Ok(BarOutcome::Dropped(BarDropReason::AlreadyClosed {
            bar_ts: STEP,
            last_closed_ts: STEP,
        }))
    );
    assert_eq!(no_forming, before);
    assert!(no_forming.turnover().is_none());
    assert_eq!(
        no_forming.apply_bar(bar0(), None),
        Ok(BarOutcome::Dropped(BarDropReason::AlreadyClosed {
            bar_ts: 0,
            last_closed_ts: STEP,
        }))
    );
    assert_eq!(no_forming, before);
    assert_eq!(no_forming.revision(), before.revision());
    assert_eq!(
        no_forming.apply_bar(bar2(), None),
        Ok(BarOutcome::StartedForming)
    );
    assert_eq!(no_forming.revision(), before.revision() + 1);
    assert_eq!(no_forming.forming(), Some(&bar2()));
}

#[test]
fn apply_bar_turnover_sidecar_and_validation() {
    let mut series =
        Series::from_closed("P-APPLY-BAR-TURNOVER", Period::Min1, vec![bar0(), bar1()])
            .expect("valid fixture");
    let start_revision = series.revision();
    assert_eq!(start_revision, 2);
    assert_eq!(
        series.apply_bar(bar2(), None),
        Ok(BarOutcome::StartedForming)
    );
    assert!(series.turnover().is_none());
    assert_eq!(series.epoch(), 0);
    assert_eq!(series.revision(), start_revision + 1);

    // 首次提供 Some 建立全 NaN 历史列并写 forming 位置；epoch 触发全量重建。
    assert_eq!(
        series.apply_bar(bar2_updated(), Some(1.5)),
        Ok(BarOutcome::UpdatedForming)
    );
    let column = series.turnover().expect("sidecar established");
    assert_eq!(column.len(), 3);
    assert!(column[0].is_nan());
    assert!(column[1].is_nan());
    assert_eq!(column[2], 1.5);
    assert_eq!(series.turnover_at(0), None);
    assert_eq!(series.turnover_at(1), None);
    assert_eq!(series.turnover_at(2), Some(1.5));
    assert_eq!(series.epoch(), 1);
    assert_eq!(series.revision(), start_revision + 2);

    // 已有 sidecar 时 None 保留原位置值，revision 仍增 1。
    assert_eq!(
        series.apply_bar(bar2_updated(), None),
        Ok(BarOutcome::UpdatedForming)
    );
    assert_eq!(series.turnover_at(2), Some(1.5));
    assert_eq!(series.epoch(), 1);
    assert_eq!(series.revision(), start_revision + 3);

    // RolledForming 且 turnover None：旧位置保留，新 forming 位置为 NaN。
    assert_eq!(
        series.apply_bar(bar3(), None),
        Ok(BarOutcome::RolledForming)
    );
    assert_eq!(series.len(), 4);
    assert_eq!(series.turnover_at(2), Some(1.5));
    assert_eq!(series.turnover_at(3), None);
    let column = series.turnover().expect("sidecar retained");
    assert_eq!(column.len(), 4);
    assert!(column[3].is_nan());
    assert_eq!(series.epoch(), 1);
    assert_eq!(series.revision(), start_revision + 4);

    let before = series.clone();

    // 非法 turnover 在时间戳分支前拒绝（含原本会被丢弃的更早 ts bar）。
    let future_valid = bar(240_000, 120.0, 122.0, 119.0, 121.0, 40.0);
    assert_eq!(
        series.apply_bar(future_valid, Some(f64::NAN)),
        Err(SeriesError::InvalidTurnover { index: 0 })
    );
    assert_eq!(series, before);
    assert_eq!(
        series.apply_bar(future_valid, Some(-1.0)),
        Err(SeriesError::InvalidTurnover { index: 0 })
    );
    assert_eq!(series, before);
    assert_eq!(
        series.apply_bar(bar_stale(), Some(-1.0)),
        Err(SeriesError::InvalidTurnover { index: 0 })
    );
    assert_eq!(series, before);

    // 合法 turnover 配更早 ts bar 仍被丢弃，不建列/不改列。
    assert_eq!(
        series.apply_bar(bar_stale(), Some(9.0)),
        Ok(BarOutcome::Dropped(BarDropReason::StaleLowerTs {
            bar_ts: 150_000,
            forming_ts: 180_000,
        }))
    );
    assert_eq!(series, before);

    // 非法 bar（high < close）在修改前拒绝；bar 校验先于 turnover 校验。
    let invalid_bar = bar(240_000, 120.0, 120.0, 119.0, 121.0, 40.0);
    assert!(matches!(
        series.apply_bar(invalid_bar, Some(2.0)),
        Err(SeriesError::Bar(_))
    ));
    assert_eq!(series, before);
    assert!(matches!(
        series.apply_bar(invalid_bar, Some(-1.0)),
        Err(SeriesError::Bar(_))
    ));
    assert_eq!(series, before);
    // 非法 bar 即使时间更早也先报 Bar 错误，而不是 Dropped。
    let mut stale_invalid = bar_stale();
    stale_invalid.high = stale_invalid.close - 1.0;
    assert!(matches!(
        series.apply_bar(stale_invalid, None),
        Err(SeriesError::Bar(_))
    ));
    assert_eq!(series, before);
    assert_eq!(series.revision(), before.revision());
    assert_eq!(series.epoch(), before.epoch());
    assert_eq!(series.len(), before.len());
    assert_turnover_same(series.turnover(), before.turnover());

    // 校验失败后仍可继续正常应用。
    assert_eq!(
        series.apply_bar(future_valid, Some(3.0)),
        Ok(BarOutcome::RolledForming)
    );
    assert_eq!(series.turnover_at(3), None);
    assert_eq!(series.turnover_at(4), Some(3.0));
    assert_eq!(series.closed().last(), Some(&bar3()));
    assert_eq!(series.epoch(), before.epoch());
    assert_eq!(series.revision(), before.revision() + 1);
}

/// 确定性 SplitMix64，固定种子保证测试可复现。
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next_u64() % bound
    }
}

fn generated_bar(ts: i64, rng: &mut SplitMix64) -> Bar {
    let open = 50.0 + rng.next_f64() * 100.0;
    let close = 50.0 + rng.next_f64() * 100.0;
    let high = open.max(close) + rng.next_f64() * 5.0;
    let low = open.min(close) - rng.next_f64() * 5.0;
    let volume = rng.next_f64() * 10_000.0;
    Bar {
        ts,
        open,
        high,
        low,
        close,
        volume,
    }
}

fn assert_invariants(series: &Series) {
    let bars: Vec<Bar> = series
        .closed()
        .iter()
        .copied()
        .chain(series.forming().copied())
        .collect();
    assert_eq!(bars.len(), series.len());
    assert_eq!(
        bars.len(),
        series.len_closed() + usize::from(series.forming().is_some())
    );
    for pair in bars.windows(2) {
        assert!(
            pair[1].ts > pair[0].ts,
            "timestamps must stay strictly increasing: {:?}",
            bars
        );
    }
    for bar in &bars {
        bar.validate().expect("series bars remain valid");
        assert!(bar.high >= bar.open.max(bar.close));
        assert!(bar.low <= bar.open.min(bar.close));
        assert!(bar.volume >= 0.0);
    }
    if let Some(column) = series.turnover() {
        assert_eq!(column.len(), series.len());
        for (index, value) in column.iter().enumerate() {
            assert!(
                value.is_nan() || (value.is_finite() && *value >= 0.0),
                "turnover column index {index} invalid: {value}"
            );
        }
    }
    for index in 0..series.len() {
        if let Some(value) = series.turnover_at(index) {
            assert!(value.is_finite() && value >= 0.0);
        }
    }
}

#[test]
fn apply_bar_preserves_invariants_and_revision_accounting() {
    for group in 0..64u64 {
        let mut rng =
            SplitMix64::new(0xA1B2_C3D4_E5F6_0000_u64 ^ group.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut series = Series::new(format!("P-APPLY-RANDOM-{group}"), Period::Min1);
        let mut history_ts: Vec<i64> = Vec::new();
        let mut expected_revision: u64 = 0;
        let mut current_ts = 1_700_000_000_000_i64 + rng.below(1_000_000) as i64;

        for step in 0..64u64 {
            // 随机插入更早/重复 ts 的合法 bar：必须作为 StaleLowerTs 丢弃且状态不变。
            // 排除当前 forming 的 ts（重复 forming ts 是合法 UpdatedForming）。
            if history_ts.len() >= 2 && rng.below(4) == 0 {
                let index = rng.below((history_ts.len() - 1) as u64) as usize;
                let stale_ts = history_ts[index];
                let stale = generated_bar(stale_ts, &mut rng);
                let before = series.clone();
                let forming_ts = series.forming().expect("forming exists after first bar").ts;
                assert_eq!(
                    series.apply_bar(stale, Some(rng.next_f64() * 100.0)),
                    Ok(BarOutcome::Dropped(BarDropReason::StaleLowerTs {
                        bar_ts: stale_ts,
                        forming_ts,
                    }))
                );
                assert_eq!(series, before);
                assert_eq!(series.revision(), expected_revision);
            }

            // 随机插入非法 bar：返回 Bar 错误且状态不变。
            if rng.below(8) == 0 {
                let mut invalid =
                    generated_bar(current_ts + 1 + rng.below(60_000) as i64, &mut rng);
                invalid.high = invalid.close - 1.0;
                let before = series.clone();
                assert!(matches!(
                    series.apply_bar(invalid, Some(1.0)),
                    Err(SeriesError::Bar(_))
                ));
                assert_eq!(series, before);
                assert_eq!(series.revision(), expected_revision);
            }

            // 随机插入非法 turnover：返回 InvalidTurnover { index: 0 } 且状态不变。
            if rng.below(8) == 0 {
                let candidate = generated_bar(current_ts + 1 + rng.below(60_000) as i64, &mut rng);
                let bad = if rng.below(2) == 0 {
                    f64::NAN
                } else {
                    -1.0 - rng.next_f64()
                };
                let before = series.clone();
                assert_eq!(
                    series.apply_bar(candidate, Some(bad)),
                    Err(SeriesError::InvalidTurnover { index: 0 })
                );
                assert_eq!(series, before);
                assert_eq!(series.revision(), expected_revision);
            }

            // 合法且时间严格递增的下一根 bar。
            current_ts += 1 + rng.below(120_000) as i64;
            let next = generated_bar(current_ts, &mut rng);
            let turnover = match rng.below(3) {
                0 => None,
                1 => Some(0.0),
                _ => Some(rng.next_f64() * 1_000_000.0),
            };
            let outcome = series
                .apply_bar(next, turnover)
                .expect("valid bar and valid turnover must succeed");
            if step == 0 {
                assert_eq!(outcome, BarOutcome::StartedForming);
            } else {
                assert_eq!(outcome, BarOutcome::RolledForming);
            }
            expected_revision += 1;
            assert_eq!(series.revision(), expected_revision);
            assert_eq!(series.forming(), Some(&next));
            assert_eq!(series.last(), Some(next));
            assert_eq!(series.closed().len() as u64, step);
            assert_eq!(series.len() as u64, step + 1);
            if let Some(value) = turnover {
                let columns = series.turnover().expect("some value establishes sidecar");
                if value == 0.0 {
                    assert_eq!(series.turnover_at(series.len() - 1), Some(0.0));
                } else {
                    assert!(
                        columns[series.len() - 1] == value,
                        "forming position mirrors the provided turnover"
                    );
                }
            }
            assert_invariants(&series);
            history_ts.push(current_ts);
        }
        assert_eq!(series.revision(), expected_revision);
        assert_eq!(expected_revision, 64);
        assert_eq!(series.len(), 64);
        assert_eq!(series.len_closed(), 63);
        assert_invariants(&series);
    }
}
