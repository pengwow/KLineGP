use klinegp_agg::{
    AggregationConfig, TickAggregator, TickDisposition, TickField, TickIssue, TradeTick,
};
use klinegp_core::{Bar, Period};
use proptest::prelude::*;

fn aggregator(periods: &[Period]) -> TickAggregator {
    TickAggregator::new(AggregationConfig::new(periods.iter().copied()))
        .expect("periods should form a valid config")
}

/// One tick's non-decreasing timestamp delta plus its valid price, volume and
/// optional turnover, all within ranges that keep totals finite.
fn tick_spec() -> impl Strategy<Value = (i64, f64, f64, Option<f64>)> {
    (
        0i64..5_000,
        1.0f64..1_000.0,
        0.0f64..1_000.0,
        prop::option::of(0.0f64..1_000_000.0),
    )
}

/// 1–200 valid ticks with non-decreasing `ts_ms` in `0..1_000_000`.
fn tick_sequence() -> impl Strategy<Value = Vec<TradeTick>> {
    prop::collection::vec(tick_spec(), 1..=200).prop_map(|specs| {
        let mut ts_ms = 0i64;
        specs
            .into_iter()
            .map(|(delta, price, volume, turnover)| {
                ts_ms += delta;
                TradeTick {
                    ts_ms,
                    price,
                    volume,
                    turnover,
                }
            })
            .collect()
    })
}

fn assert_volume_close(actual: f64, expected: f64, period: Period) {
    let tolerance = 1e-9 * expected.abs().max(1.0);
    assert!(
        (actual - expected).abs() <= tolerance,
        "volume not conserved for {period:?}: bars={actual}, ticks={expected}"
    );
}

proptest! {
    #[test]
    fn bars_keep_ohlcv_invariants_and_conserve_volume(ticks in tick_sequence()) {
        let periods = [Period::Min1, Period::Min5];
        let mut agg = aggregator(&periods);
        let mut closed_bars: [Vec<Bar>; 2] = [Vec::new(), Vec::new()];
        let mut final_forming: [Option<Bar>; 2] = [None, None];
        let mut applied_volume = [0.0_f64; 2];
        let mut applied_count = 0usize;

        for tick in &ticks {
            let batch = agg.push(*tick);
            match batch.issued {
                TickDisposition::Applied => {
                    applied_count += 1;
                    prop_assert_eq!(batch.updates.len(), periods.len());
                    for (index, update) in batch.updates.iter().enumerate() {
                        prop_assert_eq!(update.period, periods[index]);
                        prop_assert!(
                            update.turnover.is_finite() && update.turnover >= 0.0,
                            "forming turnover {} for {:?}",
                            update.turnover,
                            update.period
                        );
                        prop_assert!(
                            update.bar.validate().is_ok(),
                            "invalid forming bar {:?} for {:?}",
                            update.bar,
                            update.period
                        );
                        if let Some(closed) = &update.closed {
                            prop_assert!(
                                closed.turnover.is_finite() && closed.turnover >= 0.0,
                                "closed turnover {} for {:?}",
                                closed.turnover,
                                update.period
                            );
                            prop_assert!(
                                closed.bar.validate().is_ok(),
                                "invalid closed bar {:?} for {:?}",
                                closed.bar,
                                update.period
                            );
                            closed_bars[index].push(closed.bar);
                        }
                        final_forming[index] = Some(update.bar);
                        applied_volume[index] += tick.volume;
                    }
                }
                _ => {
                    prop_assert!(batch.updates.is_empty());
                }
            }
        }

        prop_assert!(applied_count >= 1);
        for (index, &period) in periods.iter().enumerate() {
            let mut bars = closed_bars[index].clone();
            let forming = final_forming[index]
                .expect("at least one applied tick leaves a forming bar");
            bars.push(forming);
            for pair in bars.windows(2) {
                prop_assert!(
                    pair[0].ts < pair[1].ts,
                    "bar ts must strictly increase for {:?}: {:?}",
                    period,
                    bars
                );
            }
            let mut volume_sum = 0.0_f64;
            for bar in &bars {
                prop_assert!(
                    bar.validate().is_ok(),
                    "invalid closed/final bar {:?} for {:?}",
                    bar,
                    period
                );
                volume_sum += bar.volume;
            }
            assert_volume_close(volume_sum, applied_volume[index], period);
        }
    }

    #[test]
    fn deterministic_across_identical_aggregators(ticks in tick_sequence()) {
        let periods = [Period::Min1, Period::Min5];
        let mut first = aggregator(&periods);
        let mut second = aggregator(&periods);

        for tick in &ticks {
            let batch_a = first.push(*tick);
            let batch_b = second.push(*tick);
            prop_assert_eq!(&batch_a, &batch_b);
            prop_assert_eq!(first.snapshot(Period::Min1), second.snapshot(Period::Min1));
            prop_assert_eq!(first.snapshot(Period::Min5), second.snapshot(Period::Min5));
        }
    }

    #[test]
    fn invalid_tick_never_changes_state(
        ticks in tick_sequence(),
        (ts_ms, field, bad) in (0i64..1_000_000, 0usize..3, 0usize..3),
    ) {
        let bad_values = [f64::NAN, f64::INFINITY, -1.0];
        let value = bad_values[bad];
        let (invalid, expected_field) = match field {
            0 => (
                TradeTick {
                    ts_ms,
                    price: value,
                    volume: 1.0,
                    turnover: None,
                },
                TickField::Price,
            ),
            1 => (
                TradeTick {
                    ts_ms,
                    price: 1.0,
                    volume: value,
                    turnover: None,
                },
                TickField::Volume,
            ),
            _ => (
                TradeTick {
                    ts_ms,
                    price: 1.0,
                    volume: 1.0,
                    turnover: Some(value),
                },
                TickField::Turnover,
            ),
        };

        let periods = [Period::Min1];
        let mut agg = aggregator(&periods);
        // `control` never sees the invalid tick; identical batches afterwards
        // prove the ignored tick changed no observable state.
        let mut control = aggregator(&periods);
        let split = ticks.len() / 2;
        for tick in &ticks[..split] {
            prop_assert_eq!(agg.push(*tick), control.push(*tick));
        }
        let before = agg.snapshot(Period::Min1);

        let batch = agg.push(invalid);
        prop_assert_eq!(
            batch.issued,
            TickDisposition::Ignored(TickIssue::InvalidTick(expected_field))
        );
        prop_assert!(batch.updates.is_empty());
        prop_assert_eq!(agg.snapshot(Period::Min1), before);

        for tick in &ticks[split..] {
            prop_assert_eq!(agg.push(*tick), control.push(*tick));
            prop_assert_eq!(
                agg.snapshot(Period::Min1),
                control.snapshot(Period::Min1)
            );
        }
    }
}
