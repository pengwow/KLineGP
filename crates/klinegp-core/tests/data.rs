//! P1.1 数据层与 geometry 公开 API 测试。

use klinegp_core::data::{
    Bar, BarError, DropReason, Period, PeriodSpec, PeriodUnit, Series, SeriesError, SymbolId, Tick,
    TickError, TickOutcome,
};
use klinegp_core::geometry::{Point, Rect};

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

fn simple(ts: i64, close: f64) -> Bar {
    bar(ts, close - 1.0, close + 1.0, close - 1.0, close, 10.0)
}

fn snapshot(series: &Series) -> (Vec<Bar>, Option<Bar>, u64, usize) {
    (
        series.closed().to_vec(),
        series.forming().copied(),
        series.revision(),
        series.len(),
    )
}

// ---------------------------------------------------------------- geometry

#[test]
fn rect_origin_and_size_edges() {
    let r = Rect::new(1.5, 2.5, 3.0, 4.25);
    assert_eq!(r.x, 1.5);
    assert_eq!(r.y, 2.5);
    assert_eq!(r.width, 3.0);
    assert_eq!(r.height, 4.25);
    assert_eq!(r.left(), 1.5);
    assert_eq!(r.right(), 4.5);
    assert_eq!(r.top(), 2.5);
    assert_eq!(r.bottom(), 6.75);
}

#[test]
fn rect_const_constructor_and_zero_origin() {
    const PLOT: Rect = Rect::new(0.0, 0.0, 100.0, 60.0);
    assert_eq!(PLOT.left(), 0.0);
    assert_eq!(PLOT.top(), 0.0);
    assert_eq!(PLOT.right(), 100.0);
    assert_eq!(PLOT.bottom(), 60.0);
    assert!(PLOT.is_valid());
}

#[test]
fn rect_is_valid_accepts_negative_origin_positive_size() {
    let r = Rect::new(-20.0, -10.5, 0.5, 0.25);
    assert!(r.is_valid());
    assert_eq!(r.left(), -20.0);
    assert_eq!(r.top(), -10.5);
    assert_eq!(r.right(), -19.5);
    assert_eq!(r.bottom(), -10.25);
}

#[test]
fn rect_is_valid_rejects_non_positive_dimensions() {
    assert!(!Rect::new(0.0, 0.0, 0.0, 10.0).is_valid());
    assert!(!Rect::new(0.0, 0.0, 10.0, 0.0).is_valid());
    assert!(!Rect::new(0.0, 0.0, -1.0, 10.0).is_valid());
    assert!(!Rect::new(0.0, 0.0, 10.0, -1.0).is_valid());
    assert!(!Rect::new(0.0, 0.0, -0.0, 10.0).is_valid());
}

#[test]
fn rect_is_valid_rejects_non_finite_fields() {
    let bad = [
        Rect::new(f64::NAN, 0.0, 10.0, 10.0),
        Rect::new(0.0, f64::NAN, 10.0, 10.0),
        Rect::new(0.0, 0.0, f64::NAN, 10.0),
        Rect::new(0.0, 0.0, 10.0, f64::NAN),
        Rect::new(f64::INFINITY, 0.0, 10.0, 10.0),
        Rect::new(0.0, f64::NEG_INFINITY, 10.0, 10.0),
        Rect::new(0.0, 0.0, f64::INFINITY, 10.0),
        Rect::new(0.0, 0.0, 10.0, f64::NEG_INFINITY),
    ];
    for r in bad {
        assert!(!r.is_valid(), "expected invalid: {r:?}");
    }
}

#[test]
fn point_equality_and_geometry_serde_round_trip() {
    let p = Point { x: -1.25, y: 3.5 };
    assert_eq!(p, Point { x: -1.25, y: 3.5 });
    let r = Rect::new(-1.25, 3.5, 10.0, 20.0);
    let json = serde_json::to_string(&r).expect("serialize rect");
    let back: Rect = serde_json::from_str(&json).expect("deserialize rect");
    assert_eq!(back, r);
    let pj = serde_json::to_string(&p).expect("serialize point");
    let pb: Point = serde_json::from_str(&pj).expect("deserialize point");
    assert_eq!(pb, p);
}

// ---------------------------------------------------------------- Bar

#[test]
fn bar_validation_and_size() {
    assert_eq!(std::mem::size_of::<Bar>(), 48);

    // 负价格与零成交量合法（价差/期货可为负）。
    let negative_prices = bar(0, -10.0, -8.0, -12.0, -9.0, 0.0);
    assert_eq!(negative_prices.validate(), Ok(()));

    // 正常 bar。
    let ok = bar(1_700_000_000_000, 100.0, 105.0, 99.0, 104.0, 1234.5);
    assert_eq!(ok.validate(), Ok(()));

    // 每个浮点字段非有限都拒绝。
    for (field, bad) in [
        ("open", bar(0, f64::NAN, 100.0, 90.0, 95.0, 1.0)),
        ("open", bar(0, f64::INFINITY, 100.0, 90.0, 95.0, 1.0)),
        ("high", bar(0, 95.0, f64::NAN, 90.0, 95.0, 1.0)),
        ("high", bar(0, 95.0, f64::INFINITY, 90.0, 95.0, 1.0)),
        ("low", bar(0, 95.0, 100.0, f64::NAN, 95.0, 1.0)),
        ("low", bar(0, 95.0, 100.0, f64::NEG_INFINITY, 95.0, 1.0)),
        ("close", bar(0, 95.0, 100.0, 90.0, f64::NAN, 1.0)),
        ("close", bar(0, 95.0, 100.0, 90.0, f64::INFINITY, 1.0)),
        ("volume", bar(0, 95.0, 100.0, 90.0, 95.0, f64::NAN)),
        ("volume", bar(0, 95.0, 100.0, 90.0, 95.0, f64::INFINITY)),
    ] {
        assert_eq!(
            bad.validate(),
            Err(BarError::NonFinite { field }),
            "field {field}"
        );
    }

    // volume < 0 拒绝，零合法。
    assert_eq!(
        bar(0, 95.0, 100.0, 90.0, 95.0, -0.5).validate(),
        Err(BarError::NegativeVolume { volume: -0.5 })
    );
    assert_eq!(bar(0, 95.0, 100.0, 90.0, 95.0, 0.0).validate(), Ok(()));

    // high < max(open, close) 拒绝。
    let high_below_close = bar(0, 95.0, 96.0, 90.0, 97.0, 1.0);
    assert_eq!(
        high_below_close.validate(),
        Err(BarError::InvalidOhlc {
            open: 95.0,
            high: 96.0,
            low: 90.0,
            close: 97.0,
        })
    );
    let high_below_open = bar(0, 99.0, 98.0, 90.0, 95.0, 1.0);
    assert!(matches!(
        high_below_open.validate(),
        Err(BarError::InvalidOhlc { .. })
    ));

    // low > min(open, close) 拒绝。
    let low_above_open = bar(0, 95.0, 100.0, 96.0, 97.0, 1.0);
    assert_eq!(
        low_above_open.validate(),
        Err(BarError::InvalidOhlc {
            open: 95.0,
            high: 100.0,
            low: 96.0,
            close: 97.0,
        })
    );
    let low_above_close = bar(0, 95.0, 100.0, 96.0, 94.0, 1.0);
    assert!(matches!(
        low_above_close.validate(),
        Err(BarError::InvalidOhlc { .. })
    ));

    // 相等极值合法（十字星、无影线）。
    assert_eq!(bar(0, 95.0, 95.0, 95.0, 95.0, 0.0).validate(), Ok(()));
}

// ---------------------------------------------------------------- Period / SymbolId

#[test]
fn period_nominal_and_intraday() {
    assert_eq!(Period::Min1.nominal_ms(), Some(60_000));
    assert_eq!(Period::Min5.nominal_ms(), Some(300_000));
    assert_eq!(Period::Min15.nominal_ms(), Some(900_000));
    assert_eq!(Period::Min30.nominal_ms(), Some(1_800_000));
    assert_eq!(Period::Hour1.nominal_ms(), Some(3_600_000));
    assert_eq!(Period::Hour4.nominal_ms(), Some(14_400_000));
    assert_eq!(Period::Day1.nominal_ms(), Some(86_400_000));
    assert_eq!(Period::Week1.nominal_ms(), None);
    assert_eq!(Period::Month1.nominal_ms(), None);

    for p in [
        Period::Min1,
        Period::Min5,
        Period::Min15,
        Period::Min30,
        Period::Hour1,
        Period::Hour4,
    ] {
        assert!(p.is_intraday(), "{p:?} should be intraday");
    }
    for p in [Period::Day1, Period::Week1, Period::Month1] {
        assert!(!p.is_intraday(), "{p:?} should not be intraday");
    }
}

#[test]
fn period_extended_variants_custom_and_labels() {
    assert_eq!(Period::Second1.nominal_ms(), Some(1_000));
    assert_eq!(Period::Second30.nominal_ms(), Some(30_000));
    assert_eq!(Period::Year1.nominal_ms(), None);
    assert_eq!(
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Week,
            span: 1,
        })
        .nominal_ms(),
        None
    );
    let custom = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Minute,
        span: 2,
    });
    assert_eq!(custom.nominal_ms(), Some(120_000));
    assert!(custom.is_intraday());
    for period in [
        Period::Second1,
        Period::Second5,
        Period::Second15,
        Period::Second30,
    ] {
        assert!(period.is_intraday(), "{period:?}");
    }
    for period in [
        Period::Year1,
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Day,
            span: 2,
        }),
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Week,
            span: 1,
        }),
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Month,
            span: 1,
        }),
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Year,
            span: 1,
        }),
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Minute,
            span: 0,
        }),
    ] {
        assert!(!period.is_intraday(), "{period:?}");
    }
    assert_eq!(custom.label(), "2m");
    assert_eq!(
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Second,
            span: 0,
        })
        .nominal_ms(),
        None
    );
    let labels = [
        (Period::Min1, "1m"),
        (Period::Hour4, "4h"),
        (Period::Day1, "1d"),
        (Period::Week1, "1w"),
        (Period::Month1, "1M"),
        (Period::Second15, "15s"),
        (Period::Year1, "1Y"),
        (
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Day,
                span: 10,
            }),
            "10d",
        ),
        (
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Week,
                span: 2,
            }),
            "2w",
        ),
        (
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Month,
                span: 3,
            }),
            "3M",
        ),
        (
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Year,
                span: 2,
            }),
            "2Y",
        ),
    ];
    for (period, expected) in labels {
        assert_eq!(period.label(), expected);
    }
}

#[test]
fn period_serde_preserves_old_names_and_round_trips() {
    let old: Period = serde_json::from_str("\"Min1\"").expect("old period json");
    assert_eq!(old, Period::Min1);
    assert_eq!(
        serde_json::to_string(&Period::Second5).expect("serialize second period"),
        "\"Second5\""
    );
    let custom = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Minute,
        span: 2,
    });
    let json = serde_json::to_string(&custom).expect("serialize custom period");
    assert_eq!(json, "{\"Custom\":{\"unit\":\"Minute\",\"span\":2}}");
    assert_eq!(
        serde_json::from_str::<Period>(&json).expect("round-trip custom period"),
        custom
    );
}

#[test]
fn symbol_and_from_closed_accessors() {
    let sym = SymbolId("BTCUSDT".to_string());
    assert_eq!(sym, SymbolId::from("BTCUSDT"));
    assert_eq!(
        SymbolId::from("ETHUSDT".to_string()),
        SymbolId("ETHUSDT".into())
    );

    let bars = vec![simple(10, 100.0), simple(20, 105.0)];
    let s = Series::from_closed("BTCUSDT", Period::Min1, bars.clone()).expect("valid series");
    assert_eq!(s.symbol(), &sym);
    assert_eq!(s.period(), Period::Min1);
    assert!(!s.is_empty());
    assert_eq!(s.len_closed(), 2);
    assert_eq!(s.len(), 2);
    assert_eq!(s.closed(), &bars[..]);
    assert_eq!(s.revision(), 2);
    assert_eq!(s.forming(), None);
    assert_eq!(s.last(), Some(bars[1]));
    assert_eq!(s.get(0), Some(bars[0]));
    assert_eq!(s.get(1), Some(bars[1]));
    assert_eq!(s.get(2), None);
    assert_eq!(s.get(usize::MAX), None);
}

#[test]
fn series_new_is_empty() {
    let s = Series::new("TEST", Period::Day1);
    assert_eq!(s.len(), 0);
    assert_eq!(s.len_closed(), 0);
    assert!(s.is_empty());
    assert_eq!(s.closed(), &[] as &[Bar]);
    assert_eq!(s.forming(), None);
    assert_eq!(s.last(), None);
    assert_eq!(s.get(0), None);
    assert_eq!(s.revision(), 0);
    assert_eq!(s.period(), Period::Day1);
}

#[test]
fn from_closed_returns_error_on_invalid_or_unsorted() {
    // 不合法 bar（中途）立即返回，不 panic。
    let bad = vec![
        simple(10, 100.0),
        bar(20, 100.0, 90.0, 90.0, 100.0, 1.0),
        simple(30, 110.0),
    ];
    let original = bad.clone();
    let err = Series::from_closed("X", Period::Min1, bad).expect_err("invalid bar");
    assert!(matches!(
        err,
        SeriesError::Bar(BarError::InvalidOhlc { .. })
    ));
    // 外部输入未被回滚/修改。
    let untouched = vec![
        simple(10, 100.0),
        bar(20, 100.0, 90.0, 90.0, 100.0, 1.0),
        simple(30, 110.0),
    ];
    assert_eq!(original, untouched);

    // 重复时间戳。
    let dup = vec![simple(10, 100.0), simple(10, 101.0)];
    let err = Series::from_closed("X", Period::Min1, dup).expect_err("duplicate ts");
    assert_eq!(
        err,
        SeriesError::NonIncreasingTimestamp {
            previous: 10,
            got: 10
        }
    );

    // 倒序。
    let rev = vec![simple(20, 100.0), simple(10, 101.0)];
    let err = Series::from_closed("X", Period::Min1, rev).expect_err("descending ts");
    assert_eq!(
        err,
        SeriesError::NonIncreasingTimestamp {
            previous: 20,
            got: 10
        }
    );

    // 空输入允许。
    let empty = Series::from_closed("X", Period::Min1, std::iter::empty()).expect("empty");
    assert!(empty.is_empty());
    assert_eq!(empty.revision(), 0);
}

// ---------------------------------------------------------------- append_closed

#[test]
fn append_closed_rules() {
    let mut s = Series::new("X", Period::Min1);

    // 空序列首根。
    let b0 = simple(100, 10.0);
    assert_eq!(s.append_closed(b0), Ok(()));
    assert_eq!(s.len(), 1);
    assert_eq!(s.revision(), 1);
    assert_eq!(s.get(0), Some(b0));

    // 合法递增。
    let b1 = simple(200, 11.0);
    assert_eq!(s.append_closed(b1), Ok(()));
    assert_eq!(s.revision(), 2);
    assert_eq!(s.get(1), Some(b1));

    // 非法 bar：状态不变。
    let before = snapshot(&s);
    assert!(matches!(
        s.append_closed(bar(300, 10.0, 9.0, 9.0, 10.0, 1.0)),
        Err(SeriesError::Bar(BarError::InvalidOhlc { .. }))
    ));
    assert_eq!(snapshot(&s), before);

    // 重复 ts。
    assert_eq!(
        s.append_closed(simple(200, 12.0)),
        Err(SeriesError::NonIncreasingTimestamp {
            previous: 200,
            got: 200
        })
    );
    assert_eq!(snapshot(&s), before);

    // 倒序 ts。
    assert_eq!(
        s.append_closed(simple(150, 12.0)),
        Err(SeriesError::NonIncreasingTimestamp {
            previous: 200,
            got: 150
        })
    );
    assert_eq!(snapshot(&s), before);

    // 有 forming 且新 bar 更晚：先提升 forming，再追加新 bar，forming 清空，revision 只 +1。
    let mut t = Series::new("Y", Period::Min1);
    assert_eq!(t.append_closed(simple(100, 10.0)), Ok(()));
    let tick = Tick {
        ts: 200,
        price: 12.0,
        volume_delta: 3.0,
    };
    assert_eq!(t.apply_tick(tick), Ok(TickOutcome::StartedForming));
    let forming_bar = t.forming().copied().expect("forming exists");
    let rev_before = t.revision();
    assert_eq!(t.revision(), rev_before);
    let later = simple(300, 13.0);
    assert_eq!(t.append_closed(later), Ok(()));
    assert_eq!(t.revision(), rev_before + 1);
    assert_eq!(t.forming(), None);
    assert_eq!(t.len_closed(), 3);
    assert_eq!(t.len(), 3);
    assert_eq!(t.closed(), &[simple(100, 10.0), forming_bar, later]);

    // 有 forming 且新 bar <= forming.ts：NonIncreasingTimestamp{previous: forming.ts}，状态不变。
    let mut u = Series::new("Z", Period::Min1);
    assert_eq!(u.append_closed(simple(100, 10.0)), Ok(()));
    assert_eq!(
        u.apply_tick(Tick {
            ts: 500,
            price: 20.0,
            volume_delta: 1.0
        }),
        Ok(TickOutcome::StartedForming)
    );
    let before_u = snapshot(&u);
    for ts in [500, 400] {
        assert_eq!(
            u.append_closed(simple(ts, 21.0)),
            Err(SeriesError::NonIncreasingTimestamp {
                previous: 500,
                got: ts
            })
        );
        assert_eq!(snapshot(&u), before_u);
    }
}

// ---------------------------------------------------------------- apply_tick

#[test]
fn apply_tick_all_cases() {
    // 1) 非法 tick：price 非有限 / volume_delta 非有限或负 -> Err，状态不变。
    let mut s = Series::new("X", Period::Min1);
    let empty = snapshot(&s);
    for (tick, err) in [
        (
            Tick {
                ts: 100,
                price: f64::NAN,
                volume_delta: 1.0,
            },
            TickError::NonFinitePrice,
        ),
        (
            Tick {
                ts: 100,
                price: f64::INFINITY,
                volume_delta: 1.0,
            },
            TickError::NonFinitePrice,
        ),
        (
            Tick {
                ts: 100,
                price: 10.0,
                volume_delta: f64::NAN,
            },
            TickError::NonFiniteVolume,
        ),
        (
            Tick {
                ts: 100,
                price: 10.0,
                volume_delta: f64::INFINITY,
            },
            TickError::NonFiniteVolume,
        ),
        (
            Tick {
                ts: 100,
                price: 10.0,
                volume_delta: -0.01,
            },
            TickError::NegativeVolumeDelta,
        ),
    ] {
        assert_eq!(s.apply_tick(tick), Err(SeriesError::InvalidTick(err)));
        assert_eq!(snapshot(&s), empty);
    }
    assert_eq!(s.revision(), 0);

    // 2) 无 forming 且无 closed：StartedForming，首根 forming 保留 tick 的初始值。
    let first = Tick {
        ts: 1_000,
        price: 100.0,
        volume_delta: 10.0,
    };
    assert_eq!(s.apply_tick(first), Ok(TickOutcome::StartedForming));
    assert_eq!(s.len(), 1);
    assert_eq!(s.len_closed(), 0);
    assert_eq!(s.revision(), 1);
    assert_eq!(
        s.forming(),
        Some(&bar(1_000, 100.0, 100.0, 100.0, 100.0, 10.0))
    );
    assert_eq!(s.last(), Some(bar(1_000, 100.0, 100.0, 100.0, 100.0, 10.0)));
    assert_eq!(s.get(0), Some(bar(1_000, 100.0, 100.0, 100.0, 100.0, 10.0)));

    // 3) 有 forming：ts < forming.ts -> Dropped(StaleLowerTs)，不变。
    let before = snapshot(&s);
    assert_eq!(
        s.apply_tick(Tick {
            ts: 999,
            price: 90.0,
            volume_delta: 5.0
        }),
        Ok(TickOutcome::Dropped(DropReason::StaleLowerTs {
            tick_ts: 999,
            forming_ts: 1_000
        }))
    );
    assert_eq!(snapshot(&s), before);

    // 4) 同桶合并：high=max, low=min, close=price, volume+=delta, open/ts 不变。
    assert_eq!(
        s.apply_tick(Tick {
            ts: 1_000,
            price: 105.0,
            volume_delta: 5.0
        }),
        Ok(TickOutcome::UpdatedForming)
    );
    assert_eq!(s.revision(), 2);
    assert_eq!(
        s.forming(),
        Some(&bar(1_000, 100.0, 105.0, 100.0, 105.0, 15.0))
    );
    assert_eq!(
        s.apply_tick(Tick {
            ts: 1_000,
            price: 95.0,
            volume_delta: 2.5
        }),
        Ok(TickOutcome::UpdatedForming)
    );
    assert_eq!(s.revision(), 3);
    assert_eq!(
        s.forming(),
        Some(&bar(1_000, 100.0, 105.0, 95.0, 95.0, 17.5))
    );
    // 高/低内部再更新：close 可为 mid，high/low 保持。
    assert_eq!(
        s.apply_tick(Tick {
            ts: 1_000,
            price: 101.0,
            volume_delta: 0.0
        }),
        Ok(TickOutcome::UpdatedForming)
    );
    assert_eq!(s.revision(), 4);
    assert_eq!(
        s.forming(),
        Some(&bar(1_000, 100.0, 105.0, 95.0, 101.0, 17.5))
    );
    let old_forming = bar(1_000, 100.0, 105.0, 95.0, 101.0, 17.5);

    // 5) 有 forming 且 ts > forming.ts：RolledForming。
    assert_eq!(
        s.apply_tick(Tick {
            ts: 2_000,
            price: 110.0,
            volume_delta: 3.0
        }),
        Ok(TickOutcome::RolledForming)
    );
    assert_eq!(s.revision(), 5);
    assert_eq!(s.len_closed(), 1);
    assert_eq!(s.closed(), &[old_forming]);
    assert_eq!(
        s.forming(),
        Some(&bar(2_000, 110.0, 110.0, 110.0, 110.0, 3.0))
    );
    assert_eq!(s.len(), 2);

    // 6) 跳跃 ts：允许，不补空 bar。
    assert_eq!(
        s.apply_tick(Tick {
            ts: 9_000_000,
            price: 111.0,
            volume_delta: 0.0
        }),
        Ok(TickOutcome::RolledForming)
    );
    assert_eq!(s.len_closed(), 2);
    assert_eq!(s.len(), 3);
    assert_eq!(s.closed()[1].ts, 2_000);
    assert_eq!(
        s.forming(),
        Some(&bar(9_000_000, 111.0, 111.0, 111.0, 111.0, 0.0))
    );
    let new_forming = bar(9_000_000, 111.0, 111.0, 111.0, 111.0, 0.0);

    // 7) 无 forming，有 closed：tick.ts == last_closed.ts 或更早 -> Dropped(AlreadyClosed)，不变。
    // 先把当前 forming 通过 append_closed 提升，制造“无 forming、有 closed”状态。
    assert_eq!(s.append_closed(simple(10_000_000, 120.0)), Ok(()));
    assert_eq!(s.forming(), None);
    let closed_before = snapshot(&s);
    for tick_ts in [10_000_000, 8_000_000] {
        assert_eq!(
            s.apply_tick(Tick {
                ts: tick_ts,
                price: 130.0,
                volume_delta: 1.0
            }),
            Ok(TickOutcome::Dropped(DropReason::AlreadyClosed {
                tick_ts,
                last_closed_ts: 10_000_000
            }))
        );
        assert_eq!(snapshot(&s), closed_before);
    }

    // 8) 无 forming，有 closed，tick.ts > last_closed.ts -> StartedForming。
    assert_eq!(
        s.apply_tick(Tick {
            ts: 10_060_000,
            price: 121.0,
            volume_delta: 4.0
        }),
        Ok(TickOutcome::StartedForming)
    );
    assert_eq!(s.revision(), closed_before.2 + 1);
    assert_eq!(s.len_closed(), closed_before.0.len());
    assert_eq!(
        s.forming(),
        Some(&bar(10_060_000, 121.0, 121.0, 121.0, 121.0, 4.0))
    );

    // 9) 旧 forming 已不在（上面已是新 forming）；再验证 StaleLowerTs 对当前 forming。
    assert!(matches!(
        s.apply_tick(Tick {
            ts: 10_000_000,
            price: 1.0,
            volume_delta: 1.0
        }),
        Ok(TickOutcome::Dropped(DropReason::StaleLowerTs {
            tick_ts: 10_000_000,
            forming_ts: 10_060_000
        }))
    ));

    // 10) 重复同桶更新可以形成长实体（open 固定为起始价）。
    let mut w = Series::new("W", Period::Min1);
    assert_eq!(
        w.apply_tick(Tick {
            ts: 0,
            price: 10.0,
            volume_delta: 0.0
        }),
        Ok(TickOutcome::StartedForming)
    );
    for (i, price) in [11.0, 12.0, 13.0, 14.0].into_iter().enumerate() {
        assert_eq!(
            w.apply_tick(Tick {
                ts: 0,
                price,
                volume_delta: 1.0
            }),
            Ok(TickOutcome::UpdatedForming)
        );
        assert_eq!(w.revision(), (i + 2) as u64);
    }
    assert_eq!(w.forming(), Some(&bar(0, 10.0, 14.0, 10.0, 14.0, 4.0)));
    let _ = new_forming;
}

#[test]
fn revision_only_changes_on_effective_mutations() {
    let mut s = Series::new("R", Period::Min5);
    assert_eq!(s.revision(), 0);

    // 无效 tick / Dropped：不加。
    assert!(
        s.apply_tick(Tick {
            ts: 0,
            price: f64::NAN,
            volume_delta: 1.0
        })
        .is_err()
    );
    assert_eq!(s.revision(), 0);

    assert_eq!(
        s.apply_tick(Tick {
            ts: 10,
            price: 5.0,
            volume_delta: 1.0
        }),
        Ok(TickOutcome::StartedForming)
    );
    assert_eq!(s.revision(), 1);

    assert_eq!(
        s.apply_tick(Tick {
            ts: 9,
            price: 5.0,
            volume_delta: 1.0
        }),
        Ok(TickOutcome::Dropped(DropReason::StaleLowerTs {
            tick_ts: 9,
            forming_ts: 10
        }))
    );
    assert_eq!(s.revision(), 1);

    assert_eq!(
        s.apply_tick(Tick {
            ts: 10,
            price: 6.0,
            volume_delta: 1.0
        }),
        Ok(TickOutcome::UpdatedForming)
    );
    assert_eq!(s.revision(), 2);

    assert_eq!(
        s.apply_tick(Tick {
            ts: 11,
            price: 7.0,
            volume_delta: 1.0
        }),
        Ok(TickOutcome::RolledForming)
    );
    assert_eq!(s.revision(), 3);

    // append_closed 成功 +1，失败不加。
    assert_eq!(s.append_closed(simple(20, 8.0)), Ok(()));
    assert_eq!(s.revision(), 4);
    assert!(s.append_closed(simple(20, 9.0)).is_err());
    assert!(s.append_closed(bar(30, 1.0, 0.0, 0.0, 1.0, 1.0)).is_err());
    assert_eq!(s.revision(), 4);

    // 提升 forming 的 append_closed 只 +1。
    assert_eq!(
        s.apply_tick(Tick {
            ts: 40,
            price: 9.0,
            volume_delta: 1.0
        }),
        Ok(TickOutcome::StartedForming)
    );
    assert_eq!(s.revision(), 5);
    assert_eq!(s.append_closed(simple(50, 10.0)), Ok(()));
    assert_eq!(s.revision(), 6);
    assert_eq!(s.forming(), None);
    // 初始 closed ts10、ts11+20（提升）、ts40+50（提升）= 5 根。
    assert_eq!(s.len_closed(), 5);
}

// ---------------------------------------------------------------- queries

#[test]
fn series_queries_include_forming_and_range_bounds() {
    let mut s = Series::new("Q", Period::Min15);
    for i in 0..3 {
        assert_eq!(
            s.append_closed(simple((i + 1) * 100, 10.0 + i as f64)),
            Ok(())
        );
    }
    assert_eq!(
        s.apply_tick(Tick {
            ts: 400,
            price: 50.0,
            volume_delta: 7.0
        }),
        Ok(TickOutcome::StartedForming)
    );
    let forming = s.forming().copied().expect("forming");
    assert_eq!(s.len_closed(), 3);
    assert_eq!(s.len(), 4);
    assert!(!s.is_empty());

    // get: 先 closed，再 forming。
    for i in 0..3 {
        assert_eq!(s.get(i), Some(s.closed()[i]));
    }
    assert_eq!(s.get(3), Some(forming));
    assert_eq!(s.get(4), None);

    // last: forming 优先。
    assert_eq!(s.last(), Some(forming));

    // closed_range 不包含 forming，半开区间。
    assert_eq!(s.closed_range(0, 2), Some(&s.closed()[0..2]));
    assert_eq!(s.closed_range(1, 3), Some(&s.closed()[1..3]));
    assert_eq!(s.closed_range(0, 3), Some(s.closed()));
    assert_eq!(s.closed_range(0, 0), Some(&[] as &[Bar]));
    assert_eq!(s.closed_range(3, 3), Some(&[] as &[Bar]));
    // 越界 / start > end -> None。
    assert_eq!(s.closed_range(0, 4), None);
    assert_eq!(s.closed_range(0, 4), None);
    assert_eq!(s.closed_range(4, 4), None);
    assert_eq!(s.closed_range(2, 1), None);
    assert_eq!(s.closed_range(usize::MAX, 0), None);
    assert_eq!(s.closed_range(0, usize::MAX), None);

    // 无 forming 时 last 取最后一根 closed。
    let t = Series::from_closed("T", Period::Day1, vec![simple(10, 1.0), simple(20, 2.0)])
        .expect("series");
    assert_eq!(t.forming(), None);
    assert_eq!(t.last(), Some(simple(20, 2.0)));
    assert_eq!(t.len(), 2);
    assert_eq!(t.len_closed(), 2);
    assert_eq!(
        t.closed_range(0, 2),
        Some(&[simple(10, 1.0), simple(20, 2.0)][..])
    );

    // empty：closed_range(0,0) 合法空切片，其它越界 None。
    let e = Series::new("E", Period::Min1);
    assert_eq!(e.closed_range(0, 0), Some(&[] as &[Bar]));
    assert_eq!(e.closed_range(0, 1), None);
    assert_eq!(e.closed_range(1, 1), None);
}
