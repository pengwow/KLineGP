//! P4 指标引擎：独立参考实现、参数校验、增量运行时与 IndicatorSet 测试。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use klinegp_core::data::{Bar, Period, Series, Tick, TickOutcome};
use klinegp_core::indicator::{
    IndicatorBinding, IndicatorId, IndicatorKey, IndicatorKind, IndicatorParamError,
    IndicatorParams, IndicatorRuntime, IndicatorSet, OutputColor, OutputDraw, OutputId, SyncStats,
    create_indicator, default_analysis_indicators,
};
use klinegp_core::input::PaneId;

// ---------------------------------------------------------------- fixtures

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

/// 简单确定性伪随机源（LCG），避免因测试使用外部依赖或系统时间而不可复现。
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_f64(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 11) as f64) / ((1_u64 << 53) as f64)
    }
}

/// 生成 n 根合法、价格约在 100 附近波动的随机 OHLCV bar。
fn random_bars(n: usize) -> Vec<Bar> {
    let mut rng = Lcg::new(0x9e37_79b9_7f4a_7c15);
    let mut prev: f64 = 100.0;
    let mut bars = Vec::with_capacity(n);
    for i in 0..n {
        let i_f = i as f64;
        let core = 100.0
            + 12.0 * (i_f * 0.031).sin()
            + 4.0 * (i_f * 0.11 + 0.7).cos()
            + (rng.next_f64() - 0.5) * 3.0;
        let open = prev;
        let close = core;
        let high = open.max(close) + 0.05 + rng.next_f64() * 2.5;
        let low = open.min(close) - 0.05 - rng.next_f64() * 2.5;
        let volume = 1000.0 + rng.next_f64() * 9000.0;
        bars.push(bar(
            1_700_000_000_000 + i as i64 * 60_000,
            open,
            high,
            low,
            close,
            volume,
        ));
        prev = close;
    }
    bars
}

fn series_from(bars: &[Bar]) -> Series {
    Series::from_closed("TEST", Period::Min1, bars.iter().copied()).expect("valid fixture bars")
}

fn simple_series(n: usize) -> Series {
    series_from(&random_bars(n))
}

/// 在 closed 后追加一个下一桶的 forming（ticks 依次同一 ts 更新 forming）。
fn with_forming(closed: &[Bar], ticks: &[(f64, f64)]) -> Series {
    let mut series = series_from(closed);
    let ts = closed
        .last()
        .map_or(1_700_000_000_000, |last| last.ts + 60_000);
    for &(price, volume_delta) in ticks {
        series
            .apply_tick(Tick {
                ts,
                price,
                volume_delta,
            })
            .expect("valid tick");
    }
    series
}

fn flat_bars(n: usize, close: f64) -> Vec<Bar> {
    (0..n)
        .map(|i| {
            bar(
                1_700_000_000_000 + i as i64 * 60_000,
                close,
                close,
                close,
                close,
                10.0,
            )
        })
        .collect()
}

/// close 单调变化、其余 OHLC 随之合法展开的 series。
fn monotonic_series(n: usize, start: f64, step: f64) -> Series {
    let mut prev = start;
    let mut bars = Vec::with_capacity(n);
    for i in 0..n {
        let close = start + step * i as f64;
        let (high, low) = if close >= prev {
            (close + 0.5, prev - 0.5)
        } else {
            (prev + 0.5, close - 0.5)
        };
        bars.push(bar(
            1_700_000_000_000 + i as i64 * 60_000,
            prev,
            high,
            low,
            close,
            50.0,
        ));
        prev = close;
    }
    series_from(&bars)
}

fn all_bars(series: &Series) -> Vec<Bar> {
    let mut bars = series.closed().to_vec();
    if let Some(forming) = series.forming() {
        bars.push(*forming);
    }
    bars
}

type OutputExpectation = (&'static str, OutputDraw, OutputColor);
type MetadataExpectation = (IndicatorKey, &'static [OutputExpectation], usize);

fn all_test_keys() -> Vec<IndicatorKey> {
    vec![
        IndicatorKey::ma(20),
        IndicatorKey::ema(20),
        IndicatorKey::vol(),
        IndicatorKey::macd(12, 26, 9),
        IndicatorKey::boll(20, 2.0),
        IndicatorKey::kdj(9, 3, 3),
        IndicatorKey::rsi(&[6, 12, 24]),
    ]
}

// ---------------------------------------------------------------- independent reference implementations

fn rsi_value(avg_gain: f64, avg_loss: f64) -> f64 {
    if avg_loss == 0.0 {
        if avg_gain == 0.0 { 50.0 } else { 100.0 }
    } else if avg_gain == 0.0 {
        0.0
    } else {
        100.0 - 100.0 / (1.0 + avg_gain / avg_loss)
    }
}

fn ref_ma(bars: &[Bar], n: usize) -> Vec<Vec<f64>> {
    let mut out = vec![f64::NAN; bars.len()];
    for i in 0..bars.len() {
        if i + 1 >= n {
            let start = i + 1 - n;
            let mut sum = 0.0;
            for b in &bars[start..=i] {
                sum += b.close;
            }
            out[i] = sum / n as f64;
        }
    }
    vec![out]
}

fn ref_ema(bars: &[Bar], n: usize) -> Vec<Vec<f64>> {
    let mut out = vec![f64::NAN; bars.len()];
    let alpha = 2.0 / (n as f64 + 1.0);
    for i in 0..bars.len() {
        out[i] = if i == 0 {
            bars[0].close
        } else {
            out[i - 1] + alpha * (bars[i].close - out[i - 1])
        };
    }
    vec![out]
}

fn ref_vol(bars: &[Bar]) -> Vec<Vec<f64>> {
    vec![bars.iter().map(|b| b.volume).collect()]
}

fn ref_macd(bars: &[Bar], fast: usize, slow: usize, signal: usize) -> Vec<Vec<f64>> {
    let n = bars.len();
    let mut dif = vec![f64::NAN; n];
    let mut dea = vec![f64::NAN; n];
    let mut hist = vec![f64::NAN; n];
    if n > 0 {
        let af = 2.0 / (fast as f64 + 1.0);
        let aslow = 2.0 / (slow as f64 + 1.0);
        let asig = 2.0 / (signal as f64 + 1.0);
        let mut ef = bars[0].close;
        let mut es = bars[0].close;
        let mut prev_dea = 0.0;
        for i in 0..n {
            if i > 0 {
                ef += af * (bars[i].close - ef);
                es += aslow * (bars[i].close - es);
            }
            let d = ef - es;
            prev_dea = if i == 0 {
                d
            } else {
                prev_dea + asig * (d - prev_dea)
            };
            dif[i] = d;
            dea[i] = prev_dea;
            hist[i] = 2.0 * (d - prev_dea);
        }
    }
    vec![dif, dea, hist]
}

fn ref_boll(bars: &[Bar], n: usize, k: f64) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut mid = vec![f64::NAN; len];
    let mut upper = vec![f64::NAN; len];
    let mut lower = vec![f64::NAN; len];
    for i in 0..len {
        if i + 1 >= n {
            let window = &bars[i + 1 - n..=i];
            let mean = window.iter().map(|b| b.close).sum::<f64>() / n as f64;
            let mut sq = 0.0;
            for b in window {
                let d = b.close - mean;
                sq += d * d;
            }
            let sd = (sq / n as f64).sqrt();
            mid[i] = mean;
            upper[i] = mean + k * sd;
            lower[i] = mean - k * sd;
        }
    }
    vec![mid, upper, lower]
}

fn ref_kdj(bars: &[Bar], n: usize, ks: f64, ds: f64) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut k_out = vec![f64::NAN; len];
    let mut d_out = vec![f64::NAN; len];
    let mut j_out = vec![f64::NAN; len];
    let (mut k_prev, mut d_prev) = (50.0, 50.0);
    for i in 0..len {
        if i + 1 < n {
            continue;
        }
        let window = &bars[i + 1 - n..=i];
        let hhv = window.iter().fold(f64::NEG_INFINITY, |a, b| a.max(b.high));
        let llv = window.iter().fold(f64::INFINITY, |a, b| a.min(b.low));
        let rsv = if hhv == llv {
            0.0
        } else {
            (bars[i].close - llv) / (hhv - llv) * 100.0
        };
        let k = ((ks - 1.0) * k_prev + rsv) / ks;
        let d = ((ds - 1.0) * d_prev + k) / ds;
        k_out[i] = k;
        d_out[i] = d;
        j_out[i] = 3.0 * k - 2.0 * d;
        k_prev = k;
        d_prev = d;
    }
    vec![k_out, d_out, j_out]
}

fn ref_rsi(bars: &[Bar], periods: [usize; 3]) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut outputs = Vec::with_capacity(3);
    for p in periods {
        let mut out = vec![f64::NAN; len];
        if len > p {
            let mut avg_gain = 0.0;
            let mut avg_loss = 0.0;
            for i in 1..=p {
                let delta = bars[i].close - bars[i - 1].close;
                avg_gain += delta.max(0.0);
                avg_loss += (-delta).max(0.0);
            }
            avg_gain /= p as f64;
            avg_loss /= p as f64;
            out[p] = rsi_value(avg_gain, avg_loss);
            for i in (p + 1)..len {
                let delta = bars[i].close - bars[i - 1].close;
                avg_gain = (avg_gain * (p as f64 - 1.0) + delta.max(0.0)) / p as f64;
                avg_loss = (avg_loss * (p as f64 - 1.0) + (-delta).max(0.0)) / p as f64;
                out[i] = rsi_value(avg_gain, avg_loss);
            }
        }
        outputs.push(out);
    }
    outputs
}

fn reference_for(key: &IndicatorKey, bars: &[Bar]) -> Vec<Vec<f64>> {
    let p = key.params.as_slice();
    match key.kind {
        IndicatorKind::Ma => ref_ma(bars, p[0] as usize),
        IndicatorKind::Ema => ref_ema(bars, p[0] as usize),
        IndicatorKind::Vol => ref_vol(bars),
        IndicatorKind::Macd => ref_macd(bars, p[0] as usize, p[1] as usize, p[2] as usize),
        IndicatorKind::Boll => ref_boll(bars, p[0] as usize, p[1]),
        IndicatorKind::Kdj => ref_kdj(bars, p[0] as usize, p[1], p[2]),
        IndicatorKind::Rsi => ref_rsi(bars, [p[0] as usize, p[1] as usize, p[2] as usize]),
        other => panic!(
            "no reference here for {other:?}; extended kinds are covered in indicator_extended.rs"
        ),
    }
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

/// recompute_all 与逐根 IndicatorState::step 都和测试内独立参考实现对拍。
fn assert_matches_reference(key: &IndicatorKey, series: &Series) {
    let bars = all_bars(series);
    let expected = reference_for(key, &bars);
    let indicator = create_indicator(key).expect("test key must be valid");
    assert_eq!(indicator.outputs().len(), expected.len());

    let whole = indicator.recompute_all(series);
    assert_outputs_close(
        &whole,
        &expected,
        &format!("{} recompute_all", key.display_name()),
    );

    let mut state = indicator.create_state();
    let mut incremental = vec![Vec::with_capacity(bars.len()); expected.len()];
    let mut buffer = vec![f64::NAN; expected.len()];
    for b in &bars {
        state.step(b, &mut buffer);
        for (column, value) in incremental.iter_mut().zip(buffer.iter()) {
            column.push(*value);
        }
    }
    assert_outputs_close(
        &incremental,
        &expected,
        &format!("{} incremental", key.display_name()),
    );
}

fn runtime_outputs(runtime: &IndicatorRuntime) -> Vec<Vec<f64>> {
    (0..runtime.outputs().len())
        .map(|output| runtime.values(output).expect("valid output").to_vec())
        .collect()
}

fn assert_runtime_matches_full(runtime: &IndicatorRuntime, series: &Series) {
    let key = runtime.builtin_key().expect("builtin runtime").clone();
    let bars = all_bars(series);
    let expected = reference_for(&key, &bars);
    let actual = runtime_outputs(runtime);
    assert_outputs_close(
        &actual,
        &expected,
        &format!("{} runtime", key.display_name()),
    );
    assert_eq!(runtime.len(), series.len());
    for output in 0..runtime.outputs().len() {
        assert_eq!(
            runtime.values(output).expect("valid output").len(),
            series.len()
        );
    }
}

// ---------------------------------------------------------------- metadata / parameter keys

#[test]
fn kind_defaults_labels_and_display_names() {
    use IndicatorKind::*;
    assert_eq!(
        IndicatorKind::ALL,
        [
            Ma, Ema, Vol, Macd, Boll, Kdj, Rsi, Sma, Bbi, Bias, Brar, Cci, Dmi, Cr, Psy, Dma, Trix,
            Obv, Vr, Wr, Mtm, Sar, Ao, Roc, Pvt, Emv, Avp
        ]
    );
    let expected = [
        (Ma, "MA", 1_usize, vec!["周期"], vec![20.0], "MA(20)"),
        (Ema, "EMA", 1, vec!["周期"], vec![20.0], "EMA(20)"),
        (Vol, "VOL", 0, vec![], vec![], "VOL"),
        (
            Macd,
            "MACD",
            3,
            vec!["快线", "慢线", "信号"],
            vec![12.0, 26.0, 9.0],
            "MACD(12,26,9)",
        ),
        (
            Boll,
            "BOLL",
            2,
            vec!["周期", "倍数"],
            vec![20.0, 2.0],
            "BOLL(20,2)",
        ),
        (
            Kdj,
            "KDJ",
            3,
            vec!["周期", "K 平滑", "D 平滑"],
            vec![9.0, 3.0, 3.0],
            "KDJ(9,3,3)",
        ),
        (
            Rsi,
            "RSI",
            3,
            vec!["周期1", "周期2", "周期3"],
            vec![6.0, 12.0, 24.0],
            "RSI(6,12,24)",
        ),
    ];
    for (kind, name, count, labels, params, display) in expected {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.param_count(), count);
        assert_eq!(kind.param_labels(), labels.as_slice());
        assert_eq!(kind.default_params().as_slice(), params.as_slice());
        let key = IndicatorKey::default_for(kind);
        assert_eq!(key.kind, kind);
        assert_eq!(key.params, kind.default_params());
        assert_eq!(key.validate(), Ok(()));
        assert_eq!(key.display_name(), display);
    }
}

#[test]
fn display_name_formats_and_constructors() {
    assert_eq!(IndicatorKey::ma(7).display_name(), "MA(7)");
    assert_eq!(IndicatorKey::ema(7).display_name(), "EMA(7)");
    assert_eq!(IndicatorKey::vol().display_name(), "VOL");
    assert_eq!(IndicatorKey::macd(5, 30, 8).display_name(), "MACD(5,30,8)");
    assert_eq!(IndicatorKey::boll(20, 2.5).display_name(), "BOLL(20,2.5)");
    assert_eq!(IndicatorKey::boll(20, 0.1).display_name(), "BOLL(20,0.1)");
    assert_eq!(IndicatorKey::boll(20, 1.0).display_name(), "BOLL(20,1)");
    assert_eq!(IndicatorKey::kdj(9, 3, 3).display_name(), "KDJ(9,3,3)");
    assert_eq!(
        IndicatorKey::rsi(&[2, 14, 30]).display_name(),
        "RSI(2,14,30)"
    );
    assert_eq!(
        IndicatorKey::new(IndicatorKind::Boll, [20.0, 0.0]).display_name(),
        "BOLL(20,0)"
    );
    assert_eq!(
        IndicatorKey::new(IndicatorKind::Ma, [1.25]).display_name(),
        "MA(1.25)"
    );
    // 构造器存的是 f64；比较与 Hash 与数值一致（+0.0 / -0.0 视为相等）。
    let zero = IndicatorKey::boll(20, 0.0);
    let neg_zero = IndicatorKey::boll(20, -0.0);
    assert_eq!(zero, neg_zero);
    let hash_of = |key: &IndicatorKey| {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        hasher.finish()
    };
    assert_eq!(hash_of(&zero), hash_of(&neg_zero));
    assert_eq!(IndicatorKey::rsi(&[1]).params.len(), 1);
    assert_eq!(IndicatorParams::new([1.0, 2.0]).as_slice(), &[1.0, 2.0]);
    assert!(IndicatorParams::new(std::iter::empty::<f64>()).is_empty());
}

#[test]
fn validation_accepts_boundaries() {
    let ok = [
        IndicatorKey::ma(1),
        IndicatorKey::ma(1000),
        IndicatorKey::ema(1),
        IndicatorKey::ema(1000),
        IndicatorKey::vol(),
        IndicatorKey::macd(1, 2, 1),
        IndicatorKey::macd(1, 1000, 1000),
        IndicatorKey::macd(999, 1000, 1),
        IndicatorKey::boll(2, 0.1),
        IndicatorKey::boll(1000, 10.0),
        IndicatorKey::boll(20, 2.5),
        IndicatorKey::kdj(1, 1, 1),
        IndicatorKey::kdj(1000, 1000, 1000),
        IndicatorKey::rsi(&[1, 1, 1]),
        IndicatorKey::rsi(&[1000, 1000, 1000]),
    ];
    for key in ok {
        assert_eq!(
            key.validate(),
            Ok(()),
            "{} should be valid",
            key.display_name()
        );
        assert!(create_indicator(&key).is_some());
    }
}

#[test]
fn validation_reports_count_and_non_finite_errors() {
    assert_eq!(
        IndicatorKey::new(IndicatorKind::Ma, []).validate(),
        Err(IndicatorParamError::WrongCount {
            expected: 1,
            got: 0
        })
    );
    assert_eq!(
        IndicatorKey::new(IndicatorKind::Macd, [12.0, 26.0]).validate(),
        Err(IndicatorParamError::WrongCount {
            expected: 3,
            got: 2
        })
    );
    assert_eq!(
        IndicatorKey::new(IndicatorKind::Vol, [1.0]).validate(),
        Err(IndicatorParamError::WrongCount {
            expected: 0,
            got: 1
        })
    );
    assert_eq!(
        IndicatorKey::new(IndicatorKind::Boll, [20.0, 2.0, 1.0]).validate(),
        Err(IndicatorParamError::WrongCount {
            expected: 2,
            got: 3
        })
    );
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            IndicatorKey::new(IndicatorKind::Ma, [value]).validate(),
            Err(IndicatorParamError::NonFinite)
        );
        assert_eq!(
            IndicatorKey::new(IndicatorKind::Macd, [12.0, value, 9.5]).validate(),
            Err(IndicatorParamError::NonFinite),
            "non-finite wins over NotInteger (value {value})"
        );
        assert_eq!(
            IndicatorKey::new(IndicatorKind::Boll, [20.0, value]).validate(),
            Err(IndicatorParamError::NonFinite)
        );
    }
    // count 错误先于 non-finite / 整数错误。
    assert!(matches!(
        IndicatorKey::new(IndicatorKind::Ma, [f64::NAN, 1.0]).validate(),
        Err(IndicatorParamError::WrongCount { .. })
    ));
}

#[test]
fn validation_reports_not_integer_and_out_of_range() {
    let cases = [
        (
            IndicatorKey::new(IndicatorKind::Ma, [1.5]),
            IndicatorParamError::NotInteger { index: 0 },
        ),
        (
            IndicatorKey::new(IndicatorKind::Ema, [1.5]),
            IndicatorParamError::NotInteger { index: 0 },
        ),
        (
            IndicatorKey::new(IndicatorKind::Macd, [12.0, 26.5, 9.0]),
            IndicatorParamError::NotInteger { index: 1 },
        ),
        (
            IndicatorKey::new(IndicatorKind::Macd, [12.0, 26.0, 9.5]),
            IndicatorParamError::NotInteger { index: 2 },
        ),
        (
            IndicatorKey::new(IndicatorKind::Boll, [20.5, 2.0]),
            IndicatorParamError::NotInteger { index: 0 },
        ),
        (
            IndicatorKey::new(IndicatorKind::Kdj, [9.0, 3.5, 3.0]),
            IndicatorParamError::NotInteger { index: 1 },
        ),
        (
            IndicatorKey::new(IndicatorKind::Rsi, [6.0, 12.0, 24.5]),
            IndicatorParamError::NotInteger { index: 2 },
        ),
        (
            IndicatorKey::ma(0),
            IndicatorParamError::OutOfRange { index: 0 },
        ),
        (
            IndicatorKey::ma(1001),
            IndicatorParamError::OutOfRange { index: 0 },
        ),
        (
            IndicatorKey::ema(0),
            IndicatorParamError::OutOfRange { index: 0 },
        ),
        (
            IndicatorKey::ema(1001),
            IndicatorParamError::OutOfRange { index: 0 },
        ),
        (
            IndicatorKey::macd(0, 26, 9),
            IndicatorParamError::OutOfRange { index: 0 },
        ),
        (
            IndicatorKey::macd(12, 1001, 9),
            IndicatorParamError::OutOfRange { index: 1 },
        ),
        (
            IndicatorKey::macd(12, 26, 0),
            IndicatorParamError::OutOfRange { index: 2 },
        ),
        (
            IndicatorKey::boll(1, 2.0),
            IndicatorParamError::OutOfRange { index: 0 },
        ),
        (
            IndicatorKey::boll(1001, 2.0),
            IndicatorParamError::OutOfRange { index: 0 },
        ),
        (
            IndicatorKey::boll(20, 0.099),
            IndicatorParamError::OutOfRange { index: 1 },
        ),
        (
            IndicatorKey::boll(20, 10.001),
            IndicatorParamError::OutOfRange { index: 1 },
        ),
        (
            IndicatorKey::kdj(0, 3, 3),
            IndicatorParamError::OutOfRange { index: 0 },
        ),
        (
            IndicatorKey::kdj(9, 3, 1001),
            IndicatorParamError::OutOfRange { index: 2 },
        ),
        (
            IndicatorKey::rsi(&[6, 0, 24]),
            IndicatorParamError::OutOfRange { index: 1 },
        ),
    ];
    for (key, expected) in cases {
        assert_eq!(key.validate(), Err(expected), "{}", key.display_name());
        assert!(create_indicator(&key).is_none());
    }
}

#[test]
fn validation_reports_macd_relation_and_other_invalids() {
    for key in [
        IndicatorKey::macd(26, 26, 9),
        IndicatorKey::macd(30, 20, 9),
        IndicatorKey::macd(1000, 1, 1),
    ] {
        assert!(matches!(
            key.validate(),
            Err(IndicatorParamError::InvalidRelation(_))
        ));
        assert!(create_indicator(&key).is_none());
    }
    // 关系错误时三个数仍在各自整数与范围边界内。
    assert_eq!(
        IndicatorKey::macd(26, 26, 9).validate(),
        Err(IndicatorParamError::InvalidRelation(
            "MACD fast must be less than slow"
        ))
    );
    // RSI 构造器允许任意个数，validate 报 WrongCount。
    assert_eq!(
        IndicatorKey::new(IndicatorKind::Rsi, [6.0, 12.0]).validate(),
        Err(IndicatorParamError::WrongCount {
            expected: 3,
            got: 2
        })
    );
    assert_eq!(IndicatorKey::new(IndicatorKind::Vol, []).validate(), Ok(()));
}

// ---------------------------------------------------------------- seven indicators: independent reference comparison

#[test]
fn ma_ema_vol_match_independent_reference() {
    let series = simple_series(240);
    for key in [
        IndicatorKey::ma(1),
        IndicatorKey::ma(5),
        IndicatorKey::ma(20),
        IndicatorKey::ma(239),
        IndicatorKey::ma(240),
        IndicatorKey::ema(1),
        IndicatorKey::ema(20),
        IndicatorKey::ema(60),
        IndicatorKey::vol(),
    ] {
        assert_matches_reference(&key, &series);
    }
}

#[test]
fn macd_and_boll_match_independent_reference() {
    let series = simple_series(240);
    for key in [
        IndicatorKey::macd(12, 26, 9),
        IndicatorKey::macd(1, 2, 1),
        IndicatorKey::macd(5, 40, 7),
        IndicatorKey::boll(2, 0.1),
        IndicatorKey::boll(5, 0.5),
        IndicatorKey::boll(20, 2.0),
        IndicatorKey::boll(240, 2.5),
    ] {
        assert_matches_reference(&key, &series);
    }
}

#[test]
fn kdj_matches_independent_reference_on_10k_random_bars() {
    let series = simple_series(10_000);
    for key in [
        IndicatorKey::kdj(9, 3, 3),
        IndicatorKey::kdj(1, 1, 1),
        IndicatorKey::kdj(20, 5, 5),
    ] {
        assert_matches_reference(&key, &series);
    }
}

#[test]
fn rsi_matches_independent_reference_for_ordered_and_unordered_periods() {
    let series = simple_series(240);
    for key in [
        IndicatorKey::rsi(&[6, 12, 24]),
        IndicatorKey::rsi(&[24, 6, 12]),
        IndicatorKey::rsi(&[1, 2, 3]),
        IndicatorKey::rsi(&[5, 5, 5]),
    ] {
        assert_matches_reference(&key, &series);
    }
}

#[test]
fn recompute_and_step_include_forming_bar() {
    let closed = random_bars(120);
    let series = with_forming(&closed[..80], &[(101.25, 20.0), (104.5, 15.0)]);
    assert!(series.forming().is_some());
    for key in all_test_keys() {
        assert_matches_reference(&key, &series);
    }
}

// ---------------------------------------------------------------- warmup / edge cases

#[test]
fn default_output_metadata_matches_spec() {
    use IndicatorKind::*;
    let expected: [MetadataExpectation; 7] = [
        (
            IndicatorKey::default_for(Ma),
            &[("MA", OutputDraw::Line, OutputColor::Palette(0))],
            19,
        ),
        (
            IndicatorKey::default_for(Ema),
            &[("EMA", OutputDraw::Line, OutputColor::Palette(0))],
            0,
        ),
        (
            IndicatorKey::default_for(Vol),
            &[("VOL", OutputDraw::Histogram, OutputColor::Volume)],
            0,
        ),
        (
            IndicatorKey::default_for(Macd),
            &[
                ("DIF", OutputDraw::Line, OutputColor::Palette(0)),
                ("DEA", OutputDraw::Line, OutputColor::Palette(1)),
                ("MACD", OutputDraw::Histogram, OutputColor::Sign),
            ],
            0,
        ),
        (
            IndicatorKey::default_for(Boll),
            &[
                ("MID", OutputDraw::Line, OutputColor::Palette(0)),
                ("UPPER", OutputDraw::Line, OutputColor::Palette(1)),
                ("LOWER", OutputDraw::Line, OutputColor::Palette(2)),
            ],
            19,
        ),
        (
            IndicatorKey::default_for(Kdj),
            &[
                ("K", OutputDraw::Line, OutputColor::Palette(0)),
                ("D", OutputDraw::Line, OutputColor::Palette(1)),
                ("J", OutputDraw::Line, OutputColor::Palette(2)),
            ],
            8,
        ),
        (
            IndicatorKey::default_for(Rsi),
            &[
                ("RSI6", OutputDraw::Line, OutputColor::Palette(0)),
                ("RSI12", OutputDraw::Line, OutputColor::Palette(1)),
                ("RSI24", OutputDraw::Line, OutputColor::Palette(2)),
            ],
            5,
        ),
    ];
    for (key, expected_outputs, warmup) in expected {
        let indicator = create_indicator(&key).expect("default key valid");
        assert_eq!(indicator.warmup(), warmup, "{} warmup", key.display_name());
        assert_eq!(indicator.outputs().len(), expected_outputs.len());
        for (index, (name, draw, color)) in expected_outputs.iter().enumerate() {
            let spec = &indicator.outputs()[index];
            assert_eq!(spec.id, OutputId(index));
            assert_eq!(spec.name.as_str(), *name);
            assert_eq!(spec.draw, *draw);
            assert_eq!(spec.color, *color);
        }
    }
    // RSI 输出名按实际周期拼出，且颜色按输出位置分配。
    let rsi = create_indicator(&IndicatorKey::rsi(&[24, 6, 12])).expect("valid rsi");
    let names: Vec<&str> = rsi.outputs().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["RSI24", "RSI6", "RSI12"]);
    assert_eq!(rsi.outputs()[1].color, OutputColor::Palette(1));
    // 参数影响 warmup。
    assert_eq!(create_indicator(&IndicatorKey::ma(1)).unwrap().warmup(), 0);
    assert_eq!(
        create_indicator(&IndicatorKey::boll(2, 1.0))
            .unwrap()
            .warmup(),
        1
    );
    assert_eq!(
        create_indicator(&IndicatorKey::kdj(1, 3, 3))
            .unwrap()
            .warmup(),
        0
    );
    assert_eq!(
        create_indicator(&IndicatorKey::rsi(&[30, 5, 14]))
            .unwrap()
            .warmup(),
        4
    );
}

#[test]
fn warmup_prefix_is_nan_and_first_valid_positions_are_exact() {
    let series = simple_series(90);
    for key in all_test_keys() {
        let indicator = create_indicator(&key).expect("valid");
        let outputs = indicator.recompute_all(&series);
        for i in 0..indicator.warmup() {
            for output in &outputs {
                assert!(
                    output[i].is_nan(),
                    "{} index {i} before warmup must be NaN",
                    key.display_name()
                );
            }
        }
    }
    for key in [
        IndicatorKey::ma(20),
        IndicatorKey::ma(1),
        IndicatorKey::ema(20),
        IndicatorKey::vol(),
        IndicatorKey::macd(12, 26, 9),
        IndicatorKey::boll(20, 2.0),
        IndicatorKey::kdj(9, 3, 3),
    ] {
        let indicator = create_indicator(&key).expect("valid");
        let outputs = indicator.recompute_all(&series);
        let first_finite = outputs[0].iter().position(|v| v.is_finite());
        assert_eq!(
            first_finite,
            Some(indicator.warmup()),
            "{} first finite index",
            key.display_name()
        );
    }
    // RSI: warmup=min(periods)-1, but each individual output starts at its own period.
    let key = IndicatorKey::rsi(&[6, 12, 24]);
    let indicator = create_indicator(&key).expect("valid");
    let outputs = indicator.recompute_all(&series);
    for (output, period) in [6_usize, 12, 24].into_iter().enumerate() {
        assert_eq!(
            outputs[output].iter().position(|v| v.is_finite()),
            Some(period)
        );
        assert!(outputs[output][..period].iter().all(|v| v.is_nan()));
    }
    // 按参数顺序输出（不是按周期大小）。
    let shuffled = create_indicator(&IndicatorKey::rsi(&[24, 6, 12])).unwrap();
    let shuffled_out = shuffled.recompute_all(&series);
    assert_eq!(shuffled_out[0].iter().position(|v| v.is_finite()), Some(24));
    assert_eq!(shuffled_out[1].iter().position(|v| v.is_finite()), Some(6));
    assert_eq!(shuffled_out[2].iter().position(|v| v.is_finite()), Some(12));
    assert_eq!(shuffled.warmup(), 5);
    // 恰好 warmup 根（n-1）时所有输出仍缺失；再添一根就首次有效。
    for (key, first_valid) in [
        (IndicatorKey::ma(20), 19_usize),
        (IndicatorKey::boll(20, 2.0), 19),
        (IndicatorKey::kdj(9, 3, 3), 8),
    ] {
        let short = simple_series(first_valid);
        let outputs = create_indicator(&key).unwrap().recompute_all(&short);
        assert!(outputs.iter().all(|o| o.iter().all(|v| v.is_nan())));
        let long = simple_series(first_valid + 1);
        let outputs = create_indicator(&key).unwrap().recompute_all(&long);
        assert!(outputs.iter().all(|o| o[first_valid].is_finite()));
    }
    let rsi_short = simple_series(6);
    let rsi_out = create_indicator(&key).unwrap().recompute_all(&rsi_short);
    assert!(rsi_out.iter().all(|o| o.iter().all(|v| v.is_nan())));
    let rsi_long = simple_series(7);
    let rsi_out = create_indicator(&key).unwrap().recompute_all(&rsi_long);
    assert!(rsi_out[0][6].is_finite());
    assert!(rsi_out[1].iter().all(|v| v.is_nan()));
}

#[test]
fn ema_period_one_equals_close_and_macd_relations_are_checked() {
    let series = simple_series(30);
    let closes: Vec<f64> = series.closed().iter().map(|b| b.close).collect();
    let ema1 = create_indicator(&IndicatorKey::ema(1))
        .unwrap()
        .recompute_all(&series);
    assert_eq!(ema1.len(), 1);
    for (i, close) in closes.iter().enumerate() {
        assert!((ema1[0][i] - close).abs() < 1e-12);
    }
    let ma1 = create_indicator(&IndicatorKey::ma(1))
        .unwrap()
        .recompute_all(&series);
    assert_eq!(ma1[0], ema1[0]);
    let vol = create_indicator(&IndicatorKey::vol())
        .unwrap()
        .recompute_all(&series);
    for (i, b) in series.closed().iter().enumerate() {
        assert_eq!(vol[0][i], b.volume);
    }
    // fast == slow 与 fast > slow 都不合法，而 fast < slow 的极端参数可算。
    assert!(IndicatorKey::macd(12, 12, 9).validate().is_err());
    assert!(IndicatorKey::macd(13, 12, 9).validate().is_err());
    assert!(create_indicator(&IndicatorKey::macd(1, 1000, 1000)).is_some());
}

#[test]
fn flat_series_kdj_denominator_zero_rsi_boundaries() {
    let flat = series_from(&flat_bars(30, 10.0));
    let kdj = create_indicator(&IndicatorKey::kdj(9, 3, 3)).unwrap();
    let out = kdj.recompute_all(&flat);
    let first = 8;
    assert!((out[0][first] - 100.0 / 3.0).abs() < 1e-12);
    assert!((out[1][first] - 400.0 / 9.0).abs() < 1e-12);
    assert!((out[2][first] - 100.0 / 9.0).abs() < 1e-12);
    assert!(out.iter().all(|o| o[..first].iter().all(|v| v.is_nan())));
    assert!(out.iter().all(|o| o[first..].iter().all(|v| v.is_finite())));
    assert_matches_reference(&IndicatorKey::kdj(9, 3, 3), &flat);

    // RSI 全平：avg_gain=avg_loss=0 → 50；各输出首个有效下标为其周期。
    let rsi_key = IndicatorKey::rsi(&[6, 12, 24]);
    let rsi = create_indicator(&rsi_key).unwrap();
    let out = rsi.recompute_all(&flat);
    for (output, period) in [6_usize, 12, 24].into_iter().enumerate() {
        assert!((out[output][period] - 50.0).abs() < 1e-12);
        assert!(
            out[output][period..]
                .iter()
                .all(|v| (*v - 50.0).abs() < 1e-12)
        );
        assert!(out[output][..period].iter().all(|v| v.is_nan()));
    }
    assert_matches_reference(&rsi_key, &flat);

    // 单边上涨：avg_loss=0 且 gain>0 → 100。
    let up = monotonic_series(40, 10.0, 1.0);
    let out = create_indicator(&rsi_key).unwrap().recompute_all(&up);
    assert!((out[0][6] - 100.0).abs() < 1e-12);
    assert!(out[0][6..].iter().all(|v| (*v - 100.0).abs() < 1e-12));
    assert!(out[1][12..].iter().all(|v| (*v - 100.0).abs() < 1e-12));
    assert_matches_reference(&rsi_key, &up);
    // 单边下跌：avg_gain=0 且 loss>0 → 0。
    let down = monotonic_series(40, 100.0, -1.0);
    let out = create_indicator(&rsi_key).unwrap().recompute_all(&down);
    assert!((out[0][6] - 0.0).abs() < 1e-12);
    assert!(out[0][6..].iter().all(|v| *v == 0.0));
    assert!(out[2][24..].iter().all(|v| *v == 0.0));
    assert_matches_reference(&rsi_key, &down);
}

#[test]
fn empty_single_and_insufficient_series_are_safe() {
    let empty = Series::new("EMPTY", Period::Min1);
    for key in all_test_keys() {
        assert_matches_reference(&key, &empty);
        let indicator = create_indicator(&key).expect("valid");
        let outputs = indicator.recompute_all(&empty);
        assert_eq!(outputs.len(), indicator.outputs().len());
        assert!(outputs.iter().all(|o| o.is_empty()));
        let mut runtime = IndicatorRuntime::from_key(&key).expect("valid");
        let stats = runtime.sync(&empty);
        assert_eq!(stats, SyncStats::default());
        assert_eq!(runtime.len(), 0);
        assert!(!runtime.has_forming());
        assert!(runtime.values(0).unwrap().is_empty());
    }
    let one = simple_series(1);
    for key in all_test_keys() {
        assert_matches_reference(&key, &one);
        let outputs = create_indicator(&key).unwrap().recompute_all(&one);
        // EMA/MACD/VOL 在单根即可输出，其余指标仍有 warmup。
        let indicator = create_indicator(&key).unwrap();
        if indicator.warmup() > 0 || key.kind == IndicatorKind::Rsi {
            assert!(outputs.iter().all(|o| o.iter().all(|v| v.is_nan())));
        } else {
            assert!(outputs[0][0].is_finite());
        }
    }
    let short = simple_series(5);
    for key in [
        IndicatorKey::ma(20),
        IndicatorKey::boll(20, 2.0),
        IndicatorKey::kdj(9, 3, 3),
        IndicatorKey::rsi(&[6, 12, 24]),
    ] {
        let outputs = create_indicator(&key).unwrap().recompute_all(&short);
        assert!(
            outputs.iter().all(|o| o.iter().all(|v| v.is_nan())),
            "{}",
            key.display_name()
        );
    }
    // VOL 未预热，数据不足也有值。
    let outputs = create_indicator(&IndicatorKey::vol())
        .unwrap()
        .recompute_all(&short);
    assert_eq!(outputs[0].len(), 5);
    assert!(outputs[0].iter().all(|v| v.is_finite()));
}

// ---------------------------------------------------------------- runtime

#[test]
fn runtime_sync_empty_then_grow_appends_incrementally() {
    let key = IndicatorKey::vol();
    let mut runtime = IndicatorRuntime::from_key(&key).expect("valid");
    assert_eq!(runtime.builtin_key(), Some(&key));
    assert_eq!(runtime.outputs().len(), 1);
    assert_eq!(runtime.warmup(), 0);
    assert_eq!(runtime.len(), 0);
    assert_eq!(runtime.closed_len(), 0);
    assert!(!runtime.has_forming());
    assert_eq!(
        runtime.sync(&Series::new("EMPTY", Period::Min1)),
        SyncStats::default()
    );

    let bars = random_bars(8);
    let first = series_from(&bars[..3]);
    let stats = runtime.sync(&first);
    assert_eq!(
        stats,
        SyncStats {
            appended_closed: 3,
            forming_recomputed: false,
            rebuilt: false
        }
    );
    assert_eq!(runtime.len(), 3);
    assert_eq!(runtime.closed_len(), 3);
    assert!(!runtime.has_forming());
    let expected: Vec<f64> = bars[..3].iter().map(|b| b.volume).collect();
    assert_eq!(runtime.values(0).unwrap(), expected.as_slice());

    let second = series_from(&bars[..6]);
    let stats = runtime.sync(&second);
    assert_eq!(stats.appended_closed, 3);
    assert!(!stats.rebuilt);
    assert!(!stats.forming_recomputed);
    assert_eq!(runtime.len(), 6);
    let expected: Vec<f64> = bars[..6].iter().map(|b| b.volume).collect();
    assert_eq!(runtime.values(0).unwrap(), expected.as_slice());

    // 无变化时不再 append，也不重算。
    let stats = runtime.sync(&second);
    assert_eq!(stats, SyncStats::default());
    assert_eq!(runtime.len(), 6);
    assert_eq!(runtime.values(0).unwrap(), expected.as_slice());
}

#[test]
fn runtime_forming_updates_overwrite_same_index_and_match_full() {
    let base = random_bars(110);
    for key in all_test_keys() {
        let closed = &base[..60];
        let mut series = with_forming(closed, &[(101.25, 100.0)]);
        let ts = series.forming().unwrap().ts;
        let mut runtime = IndicatorRuntime::from_key(&key).expect("valid");
        let stats = runtime.sync(&series);
        assert_eq!(stats.appended_closed, 60, "{}", key.display_name());
        assert!(stats.forming_recomputed);
        assert!(!stats.rebuilt);
        assert_eq!(runtime.len(), 61);
        assert_eq!(runtime.closed_len(), 60);
        assert!(runtime.has_forming());
        assert_runtime_matches_full(&runtime, &series);

        let before_forming: Vec<Option<f64>> = (0..runtime.outputs().len())
            .map(|output| runtime.value(output, 60))
            .collect();
        assert_eq!(
            series.apply_tick(Tick {
                ts,
                price: 104.75,
                volume_delta: 50.0,
            }),
            Ok(TickOutcome::UpdatedForming)
        );
        let stats = runtime.sync(&series);
        assert_eq!(stats.appended_closed, 0);
        assert!(stats.forming_recomputed);
        assert!(!stats.rebuilt);
        assert_eq!(runtime.len(), 61);
        assert_eq!(runtime.closed_len(), 60);
        assert!(runtime.has_forming());
        assert_runtime_matches_full(&runtime, &series);

        let after_forming: Vec<Option<f64>> = (0..runtime.outputs().len())
            .map(|output| runtime.value(output, 60))
            .collect();
        assert_ne!(
            before_forming,
            after_forming,
            "{} forming row should overwrite with new values",
            key.display_name()
        );
        for output in 0..runtime.outputs().len() {
            assert_eq!(runtime.values(output).unwrap().len(), 61);
        }

        // 同一 series 再次 sync：没有新 closed，但 forming 仍重算。
        let after = runtime_outputs(&runtime);
        let stats = runtime.sync(&series);
        assert_eq!(
            stats,
            SyncStats {
                appended_closed: 0,
                forming_recomputed: true,
                rebuilt: false
            }
        );
        assert_outputs_close(
            &runtime_outputs(&runtime),
            &after,
            &format!("{} repeat forming sync", key.display_name()),
        );
        assert_runtime_matches_full(&runtime, &series);
    }
}

#[test]
fn runtime_append_closed_promotes_forming_and_matches_full() {
    let base = random_bars(110);
    for key in all_test_keys() {
        let mut series = with_forming(&base[..60], &[(101.25, 100.0)]);
        let mut runtime = IndicatorRuntime::from_key(&key).expect("valid");
        runtime.sync(&series);
        let before = runtime_outputs(&runtime);
        assert_eq!(before[0].len(), 61);
        // 下一根已收盘 bar 使旧 forming 晋升为 closed，closed 从 60 → 62。
        series
            .append_closed(base[61])
            .expect("append after forming");
        assert_eq!(series.len_closed(), 62);
        assert!(series.forming().is_none());
        let stats = runtime.sync(&series);
        assert_eq!(stats.appended_closed, 2, "{}", key.display_name());
        assert!(!stats.forming_recomputed);
        assert!(!stats.rebuilt);
        assert_eq!(runtime.len(), 62);
        assert_eq!(runtime.closed_len(), 62);
        assert!(!runtime.has_forming());
        assert_runtime_matches_full(&runtime, &series);
        // 已提交的旧 forming（tick 值，不是 base[60]）对应下标 60，应仍与全量一致。
        for output in 0..runtime.outputs().len() {
            assert_eq!(runtime.values(output).unwrap().len(), 62);
        }

        // 再追加一根：只 step 一根。
        series.append_closed(base[62]).expect("append next bar");
        let stats = runtime.sync(&series);
        assert_eq!(stats.appended_closed, 1);
        assert!(!stats.forming_recomputed);
        assert!(!stats.rebuilt);
        assert_eq!(runtime.len(), 63);
        assert_runtime_matches_full(&runtime, &series);
    }
}

#[test]
fn runtime_tick_rollover_appends_promoted_forming_and_recomputes_new_forming() {
    let base = random_bars(110);
    for key in all_test_keys() {
        let mut series = with_forming(&base[..60], &[(101.25, 100.0)]);
        let mut runtime = IndicatorRuntime::from_key(&key).expect("valid");
        runtime.sync(&series);
        let old_forming = *series.forming().unwrap();
        // 更晚的 tick：旧 forming 原样晋升，开新 forming。
        let tick = Tick {
            ts: old_forming.ts + 60_000,
            price: 103.5,
            volume_delta: 30.0,
        };
        assert_eq!(series.apply_tick(tick), Ok(TickOutcome::RolledForming));
        assert_eq!(series.len_closed(), 61);
        assert!(series.forming().is_some());
        let stats = runtime.sync(&series);
        assert_eq!(stats.appended_closed, 1, "{}", key.display_name());
        assert!(stats.forming_recomputed);
        assert!(!stats.rebuilt);
        assert_eq!(runtime.len(), 62);
        assert_eq!(runtime.closed_len(), 61);
        assert_runtime_matches_full(&runtime, &series);
    }
}

#[test]
fn runtime_tail_rewrite_and_shrink_trigger_rebuild() {
    let base = random_bars(140);
    let key = IndicatorKey::ma(20);
    let original = series_from(&base[..80]);
    let mut runtime = IndicatorRuntime::from_key(&key).expect("valid");
    let stats = runtime.sync(&original);
    assert_eq!(stats.appended_closed, 80);
    assert_runtime_matches_full(&runtime, &original);

    // 改写 committed 最后一根（等长）→ rebuilt；同时带 forming 时 rebuilt 且 forming_recomputed。
    let mut rewritten_closed = base[..80].to_vec();
    let last = &mut rewritten_closed[79];
    last.close += 3.0;
    last.high = last.high.max(last.open).max(last.close) + 0.5;
    let rewritten = with_forming(&rewritten_closed, &[(102.25, 25.0)]);
    let stats = runtime.sync(&rewritten);
    assert!(stats.rebuilt);
    assert_eq!(stats.appended_closed, 0);
    assert!(stats.forming_recomputed);
    assert_eq!(runtime.len(), 81);
    assert_eq!(runtime.closed_len(), 80);
    assert_runtime_matches_full(&runtime, &rewritten);
    assert_eq!(runtime.value(0, 79), Some(runtime.values(0).unwrap()[79]));

    // 同长度、同已提交尾部但 forming 变化：不是 rebuild，只重算 forming。
    let changed_forming = with_forming(&rewritten_closed, &[(105.5, 9.0)]);
    let stats = runtime.sync(&changed_forming);
    assert!(!stats.rebuilt);
    assert_eq!(stats.appended_closed, 0);
    assert!(stats.forming_recomputed);
    assert_runtime_matches_full(&runtime, &changed_forming);

    // 历史缩短 → rebuilt；无 forming 行。
    let shrunk = series_from(&rewritten_closed[..60]);
    let stats = runtime.sync(&shrunk);
    assert!(stats.rebuilt);
    assert_eq!(stats.appended_closed, 0);
    assert!(!stats.forming_recomputed);
    assert_eq!(runtime.len(), 60);
    assert_eq!(runtime.closed_len(), 60);
    assert!(!runtime.has_forming());
    assert_runtime_matches_full(&runtime, &shrunk);

    // 重建后继续增长仍可走增量（没有永久 rebuild 标记）。
    let grown = series_from(&rewritten_closed[..70]);
    let stats = runtime.sync(&grown);
    assert!(!stats.rebuilt);
    assert_eq!(stats.appended_closed, 10);
    assert_runtime_matches_full(&runtime, &grown);
    let next = series_from(&rewritten_closed[..75]);
    let stats = runtime.sync(&next);
    assert!(!stats.rebuilt);
    assert_eq!(stats.appended_closed, 5);
    assert_runtime_matches_full(&runtime, &next);
}

#[test]
fn explicit_rebuild_matches_full_for_all_indicators() {
    let base = random_bars(150);
    let series = with_forming(&base[..80], &[(103.5, 42.0), (101.75, 8.0)]);
    for key in all_test_keys() {
        let mut runtime = IndicatorRuntime::from_key(&key).expect("valid");
        runtime.sync(&series);
        // 先让状态与输出处于另一份数据上，再显式 rebuild。
        let other = series_from(&base[..30]);
        runtime.sync(&other);
        runtime.rebuild(&series);
        assert_eq!(runtime.len(), series.len());
        assert_eq!(runtime.closed_len(), series.closed().len());
        assert!(runtime.has_forming());
        assert_runtime_matches_full(&runtime, &series);
        let whole = create_indicator(&key).unwrap().recompute_all(&series);
        assert_outputs_close(
            &runtime_outputs(&runtime),
            &whole,
            &format!("{} explicit rebuild", key.display_name()),
        );
    }
}

#[test]
fn runtime_new_accepts_indicator_and_value_checks_bounds() {
    let key = IndicatorKey::ma(20);
    let indicator = create_indicator(&key).expect("valid");
    let mut runtime = IndicatorRuntime::new(key.clone().into(), indicator, key.display_name());
    assert_eq!(runtime.builtin_key(), Some(&key));
    let series = simple_series(30);
    runtime.sync(&series);
    assert_eq!(
        runtime.values(0).unwrap()[..19]
            .iter()
            .filter(|v| v.is_finite())
            .count(),
        0
    );
    assert_eq!(runtime.value(0, 0), None, "NaN warmup value is None");
    assert!(runtime.value(0, 19).is_some());
    assert!(runtime.value(0, 29).is_some());
    assert_eq!(runtime.value(0, 30), None, "index out of bounds");
    assert_eq!(runtime.value(1, 0), None, "output out of bounds");
    assert_eq!(runtime.value(99, 99), None);
    assert!(runtime.values(1).is_none());
    assert!(runtime.values(usize::MAX).is_none());
    assert_eq!(runtime.values(0).unwrap().len(), 30);
    // 隐藏/未知输出来自 set 的访问也遵循越界 None。
    let set = IndicatorSet::from_bindings(&default_analysis_indicators());
    assert!(!set.is_visible(IndicatorId(0), 99));
    assert!(!set.is_visible(IndicatorId(999), 0));
    assert!(set.entry(IndicatorId(0)).unwrap().values(1).is_none());
}

// ---------------------------------------------------------------- IndicatorSet

#[test]
fn default_analysis_indicators_has_expected_five_bindings() {
    let bindings = default_analysis_indicators();
    assert_eq!(bindings.len(), 5);
    assert_eq!(
        bindings.iter().map(|b| b.id).collect::<Vec<_>>(),
        vec![
            IndicatorId(0),
            IndicatorId(1),
            IndicatorId(2),
            IndicatorId(3),
            IndicatorId(4)
        ]
    );
    assert_eq!(
        bindings.iter().map(|b| b.pane).collect::<Vec<_>>(),
        vec![PaneId(0), PaneId(0), PaneId(1), PaneId(2), PaneId(3)]
    );
    assert_eq!(bindings[0].key, IndicatorKey::ma(20));
    assert_eq!(bindings[1].key, IndicatorKey::ma(60));
    assert_eq!(bindings[2].key, IndicatorKey::vol());
    assert_eq!(bindings[3].key, IndicatorKey::macd(12, 26, 9));
    assert_eq!(bindings[4].key, IndicatorKey::rsi(&[6, 12, 24]));
    let expected_counts = [1_usize, 1, 1, 3, 3];
    let set = IndicatorSet::from_bindings(&bindings);
    assert_eq!(set.len(), 5);
    assert_eq!(set.revision(), 5);
    assert_eq!(set.entries().len(), 5);
    for (index, binding) in bindings.iter().enumerate() {
        let entry = set.entry(binding.id).expect("binding id present");
        assert_eq!(entry.id(), binding.id);
        assert_eq!(entry.pane(), binding.pane);
        assert_eq!(entry.builtin_key(), Some(&binding.key));
        assert_eq!(entry.outputs().len(), expected_counts[index]);
        assert_eq!(
            entry.visible(),
            vec![true; entry.outputs().len()].as_slice()
        );
        assert_eq!(entry.runtime().builtin_key(), Some(&binding.key));
        assert!(!entry.runtime().has_forming());
        assert_eq!(entry.runtime().len(), 0);
        assert_eq!(
            set.entry(binding.id).unwrap().builtin_key(),
            Some(&binding.key)
        );
    }
}

#[test]
fn set_add_from_bindings_skip_invalid_and_duplicate_ids() {
    let mut set = IndicatorSet::new();
    assert!(set.is_empty());
    assert_eq!(set.revision(), 0);
    assert!(!set.add(IndicatorId(7), PaneId(0), IndicatorKey::ma(0)));
    assert!(set.is_empty());
    assert_eq!(set.revision(), 0);

    assert!(set.add(IndicatorId(1), PaneId(0), IndicatorKey::ma(20)));
    assert_eq!(set.revision(), 1);
    // 重复 id 即使 key 合法也拒绝，状态与 revision 不变。
    assert!(!set.add(IndicatorId(1), PaneId(3), IndicatorKey::ema(10)));
    assert_eq!(set.len(), 1);
    assert_eq!(set.revision(), 1);
    assert_eq!(set.builtin_key(IndicatorId(1)), Some(&IndicatorKey::ma(20)));
    assert_eq!(set.entry(IndicatorId(1)).unwrap().pane(), PaneId(0));
    assert!(set.is_visible(IndicatorId(1), 0));
    assert!(!set.is_visible(IndicatorId(1), 1));
    assert!(!set.is_visible(IndicatorId(77), 0));
    assert!(set.entry(IndicatorId(77)).is_none());
    assert!(set.builtin_key(IndicatorId(77)).is_none());

    let bindings = vec![
        IndicatorBinding {
            id: IndicatorId(5),
            pane: PaneId(2),
            key: IndicatorKey::ema(10),
            y_axis_id: None,
        },
        IndicatorBinding {
            id: IndicatorId(6),
            pane: PaneId(2),
            key: IndicatorKey::ma(0), // 无效 key → 跳过
            y_axis_id: None,
        },
        IndicatorBinding {
            id: IndicatorId(5),
            pane: PaneId(4),
            key: IndicatorKey::vol(), // 重复 id → 跳过
            y_axis_id: None,
        },
        IndicatorBinding {
            id: IndicatorId(8),
            pane: PaneId(1),
            key: IndicatorKey::vol(),
            y_axis_id: None,
        },
    ];
    let from = IndicatorSet::from_bindings(&bindings);
    assert_eq!(from.len(), 2);
    assert_eq!(from.revision(), 2);
    assert_eq!(from.entries()[0].id(), IndicatorId(5));
    assert_eq!(from.entries()[1].id(), IndicatorId(8));
    assert!(from.entry(IndicatorId(6)).is_none());
    assert!(from.entry(IndicatorId(1)).is_none());
    assert_eq!(from.entry(IndicatorId(5)).unwrap().pane(), PaneId(2));
    assert_eq!(
        from.entry(IndicatorId(5)).unwrap().builtin_key(),
        Some(&IndicatorKey::ema(10))
    );
    assert_eq!(from.entry(IndicatorId(8)).unwrap().pane(), PaneId(1));
    assert_eq!(from.entry(IndicatorId(8)).unwrap().visible(), &[true]);
}

#[test]
fn set_visible_does_not_touch_runtime_and_revision_semantics() {
    let bindings = default_analysis_indicators();
    let mut set = IndicatorSet::from_bindings(&bindings);
    let series = simple_series(60);
    set.sync_all(&series);
    let id = IndicatorId(3); // MACD, 3 outputs
    let before_values = set.entry(id).unwrap().values(0).unwrap().to_vec();
    let runtime_ptr = set.entry(id).unwrap().runtime() as *const IndicatorRuntime;
    let value_ptr = set.entry(id).unwrap().values(0).unwrap().as_ptr();
    let before_revision = set.revision();

    assert!(set.set_visible(id, 1, false));
    assert!(!set.is_visible(id, 1));
    assert_eq!(set.entry(id).unwrap().visible(), &[true, false, true]);
    assert_eq!(set.revision(), before_revision.wrapping_add(1));
    assert!(std::ptr::eq(
        runtime_ptr,
        set.entry(id).unwrap().runtime() as *const IndicatorRuntime
    ));
    assert_eq!(
        set.entry(id).unwrap().values(0).unwrap().as_ptr(),
        value_ptr
    );
    assert_eq!(
        set.entry(id).unwrap().values(0).unwrap(),
        before_values.as_slice()
    );
    // 隐藏输出也返回 values（显示层过滤）。
    assert!(set.entry(id).unwrap().values(1).is_some());

    // 重复设置同值返回 false，revision 不变。
    let rev = set.revision();
    assert!(!set.set_visible(id, 1, false));
    assert_eq!(set.revision(), rev);
    assert!(!set.set_visible(id, 99, true));
    assert!(!set.set_visible(IndicatorId(99), 0, true));
    assert_eq!(set.revision(), rev);

    assert!(set.set_visible(id, 1, true));
    assert_eq!(set.revision(), rev.wrapping_add(1));
    assert_eq!(set.entry(id).unwrap().visible(), &[true, true, true]);
    // 同步不 bump revision，且输出不变（未重算）。
    let revision = set.revision();
    let stats = set.sync_all(&series);
    assert_eq!(stats, SyncStats::default());
    assert_eq!(set.revision(), revision);
    assert_eq!(
        set.entry(id).unwrap().values(0).unwrap(),
        before_values.as_slice()
    );
}

#[test]
fn set_key_resets_runtime_preserves_prefix_visibility_and_rebuilds() {
    let key = IndicatorKey::macd(12, 26, 9);
    let id = IndicatorId(7);
    let pane = PaneId(2);
    let mut set = IndicatorSet::new();
    assert!(set.add(id, pane, key.clone()));
    let series = with_forming(&random_bars(100)[..70], &[(101.5, 25.0), (99.0, 15.0)]);
    set.sync_all(&series);
    assert_eq!(set.entry(id).unwrap().runtime().len(), series.len());

    assert!(set.set_visible(id, 1, false));
    let revision = set.revision();
    let old_runtime = set.entry(id).unwrap().runtime() as *const IndicatorRuntime;
    let old_key = set.builtin_key(id).unwrap().clone();

    // 非法 key：不变、不 bump、runtime 不被替换。
    assert!(!set.set_key(id, IndicatorKey::macd(26, 12, 9)));
    assert_eq!(set.revision(), revision);
    assert_eq!(set.builtin_key(id).unwrap(), &old_key);
    assert!(std::ptr::eq(
        old_runtime,
        set.entry(id).unwrap().runtime() as *const IndicatorRuntime
    ));
    assert_eq!(set.entry(id).unwrap().runtime().len(), series.len());

    // 相同 key：false，不 bump。
    assert!(!set.set_key(id, old_key.clone()));
    assert_eq!(set.revision(), revision);
    assert!(!set.set_key(IndicatorId(99), IndicatorKey::ma(20)));

    // 同种 kind、不同参数：新 runtime、可见性按输出前缀保留、revision bump。
    let new_key = IndicatorKey::macd(6, 13, 5);
    assert!(set.set_key(id, new_key.clone()));
    assert_eq!(set.revision(), revision.wrapping_add(1));
    assert_eq!(set.builtin_key(id), Some(&new_key));
    assert_eq!(set.entry(id).unwrap().pane(), pane);
    assert_eq!(set.entry(id).unwrap().visible(), &[true, false, true]);
    assert_eq!(set.entry(id).unwrap().outputs().len(), 3);
    assert_eq!(set.entry(id).unwrap().runtime().len(), 0);
    assert_eq!(set.entry(id).unwrap().runtime().closed_len(), 0);
    assert!(!set.entry(id).unwrap().runtime().has_forming());

    // 新运行时下次 sync 从 0 追加全部 closed，并重算 forming。
    let rev = set.revision();
    let stats = set.sync_all(&series);
    assert_eq!(stats.appended_closed, series.len_closed());
    assert!(stats.forming_recomputed);
    assert!(!stats.rebuilt);
    assert_eq!(set.revision(), rev);
    assert_eq!(set.entry(id).unwrap().runtime().len(), series.len());
    assert_runtime_matches_full(set.entry(id).unwrap().runtime(), &series);
    assert_eq!(set.entry(id).unwrap().visible(), &[true, false, true]);

    // 隐藏输出 0 后切到 1 输出的 MA：保留 [false]。
    assert!(set.set_visible(id, 0, false));
    assert!(set.set_key(id, IndicatorKey::ma(20)));
    assert_eq!(set.entry(id).unwrap().visible(), &[false]);
    assert_eq!(set.entry(id).unwrap().outputs()[0].name.as_str(), "MA");
    // 再切到 3 输出的 BOLL：旧前缀 [false] 保留，新输出默认 true。
    assert!(set.set_key(id, IndicatorKey::boll(20, 2.5)));
    assert_eq!(set.entry(id).unwrap().visible(), &[false, true, true]);
    assert_eq!(
        set.entry(id).unwrap().builtin_key(),
        Some(&IndicatorKey::boll(20, 2.5))
    );
    let rev = set.revision();
    let stats = set.sync_all(&series);
    assert_eq!(stats.appended_closed, series.len_closed());
    assert!(stats.forming_recomputed);
    assert!(!stats.rebuilt);
    assert_eq!(set.revision(), rev);
    assert_eq!(set.entry(id).unwrap().runtime().len(), series.len());
    assert_runtime_matches_full(set.entry(id).unwrap().runtime(), &series);
    // 与新 key 相同 → false。
    let rev = set.revision();
    assert!(!set.set_key(id, IndicatorKey::boll(20, 2.5)));
    assert_eq!(set.revision(), rev);
    assert_eq!(set.entry(id).unwrap().visible(), &[false, true, true]);
}

#[test]
fn sync_all_aggregates_counts_and_flags_without_revision_bump() {
    let mut set = IndicatorSet::from_bindings(&default_analysis_indicators());
    let revision = set.revision();
    let empty = Series::new("EMPTY", Period::Min1);
    assert_eq!(set.sync_all(&empty), SyncStats::default());
    assert_eq!(set.revision(), revision);

    let base = random_bars(100);
    let series = with_forming(&base[..50], &[(101.5, 20.0)]);
    let stats = set.sync_all(&series);
    assert_eq!(
        stats,
        SyncStats {
            appended_closed: 5 * 50,
            forming_recomputed: true,
            rebuilt: false
        }
    );
    assert_eq!(set.revision(), revision);
    for entry in set.entries() {
        assert_eq!(entry.runtime().len(), series.len());
        assert!(entry.runtime().has_forming());
    }

    let stats = set.sync_all(&series);
    assert_eq!(
        stats,
        SyncStats {
            appended_closed: 0,
            forming_recomputed: true,
            rebuilt: false
        }
    );
    assert_eq!(set.revision(), revision);

    // 尾部改写使全部 runtime rebuild：rebuilt 取或，appended 为 0，forming 仍重算。
    let mut rewritten_closed = base[..50].to_vec();
    let last = &mut rewritten_closed[49];
    last.close += 2.5;
    last.high = last.high.max(last.open).max(last.close) + 0.25;
    let rewritten = with_forming(&rewritten_closed, &[(103.5, 30.0)]);
    let stats = set.sync_all(&rewritten);
    assert_eq!(
        stats,
        SyncStats {
            appended_closed: 0,
            forming_recomputed: true,
            rebuilt: true
        }
    );
    assert_eq!(set.revision(), revision);
    for entry in set.entries() {
        assert_eq!(entry.runtime().len(), rewritten.len());
        assert_runtime_matches_full(entry.runtime(), &rewritten);
    }
}

#[test]
fn rebuild_all_rebuilds_values_and_preserves_metadata_and_visibility() {
    let mut set = IndicatorSet::from_bindings(&default_analysis_indicators());
    let base = random_bars(100);
    let old_series = with_forming(&base[..60], &[(101.5, 20.0)]);
    set.sync_all(&old_series);
    assert!(set.set_visible(IndicatorId(3), 1, false));
    let revision = set.revision();
    let ptrs: Vec<*const IndicatorRuntime> = set
        .entries()
        .iter()
        .map(|entry| entry.runtime() as *const IndicatorRuntime)
        .collect();

    let mut changed_closed = base[..60].to_vec();
    changed_closed[59].close += 2.0;
    changed_closed[59].high = changed_closed[59]
        .high
        .max(changed_closed[59].open)
        .max(changed_closed[59].close)
        + 0.5;
    let new_series = with_forming(&changed_closed, &[(104.0, 30.0)]);
    set.rebuild_all(&new_series);

    assert_eq!(set.revision(), revision);
    assert!(!set.is_visible(IndicatorId(3), 1));
    assert_eq!(
        set.entry(IndicatorId(3)).unwrap().visible(),
        &[true, false, true]
    );
    assert_eq!(set.entry(IndicatorId(0)).unwrap().pane(), PaneId(0));
    assert_eq!(
        set.entry(IndicatorId(4)).unwrap().builtin_key(),
        Some(&IndicatorKey::rsi(&[6, 12, 24]))
    );
    for (index, entry) in set.entries().iter().enumerate() {
        assert!(std::ptr::eq(
            ptrs[index],
            entry.runtime() as *const IndicatorRuntime
        ));
        assert_eq!(entry.runtime().len(), new_series.len());
        assert_eq!(entry.runtime().closed_len(), new_series.len_closed());
        assert!(entry.runtime().has_forming());
        assert_runtime_matches_full(entry.runtime(), &new_series);
    }
    // rebuild_all 后继续 sync 无新增 closed，只重算 forming。
    let stats = set.sync_all(&new_series);
    assert_eq!(stats.appended_closed, 0);
    assert!(stats.forming_recomputed);
    assert!(!stats.rebuilt);
}
