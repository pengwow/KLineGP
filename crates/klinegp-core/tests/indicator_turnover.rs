//! P21：EMV（成交量/中价变动）与 AVP（成交额/成交量）独立参考对拍和成交额上下文重建。

use klinegp_core::indicator::{IndicatorKey, IndicatorRuntime, create_indicator};
use klinegp_core::{Bar, Period, Series, Tick, TickOutcome};

const BASE: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn emv_bars(count: usize) -> Vec<Bar> {
    let mut bars = Vec::with_capacity(count);
    for index in 0..count {
        let open = 100.0 + (index % 23) as f64 * 0.23;
        let close = open + ((index % 7) as f64 - 3.0) * 0.31;
        let high = open.max(close) + 0.6 + (index % 5) as f64 * 0.11;
        let low = open.min(close) - 0.45;
        let (open, high, low, close) = if index == 6 {
            (100.0, 100.0, 100.0, 100.0)
        } else {
            (open, high, low, close)
        };
        let volume = if index % 11 == 8 {
            0.0
        } else {
            800.0 + (index % 13) as f64 * 117.0
        };
        bars.push(Bar {
            ts: BASE + index as i64 * STEP,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    bars
}

fn avp_bars(volumes: &[f64]) -> Vec<Bar> {
    volumes
        .iter()
        .enumerate()
        .map(|(index, volume)| {
            let open = 100.0 + index as f64 * 0.2;
            let close = open + 0.1;
            Bar {
                ts: BASE + index as i64 * STEP,
                open,
                high: close + 0.4,
                low: open - 0.3,
                close,
                volume: *volume,
            }
        })
        .collect()
}

fn all_bars(series: &Series) -> Vec<Bar> {
    let mut bars = series.closed().to_vec();
    if let Some(forming) = series.forming() {
        bars.push(*forming);
    }
    bars
}

/// 独立参考：EMV 从第 2 根开始，MAEMV 是最近 N 个 EMV 的简单平均（参考用首参数）。
fn reference_emv(bars: &[Bar], n: usize) -> Vec<Vec<f64>> {
    let mut emv = vec![f64::NAN; bars.len()];
    for index in 1..bars.len() {
        let current = &bars[index];
        let previous = &bars[index - 1];
        let distance = (current.high + current.low) / 2.0 - (previous.high + previous.low) / 2.0;
        let range = current.high - current.low;
        emv[index] = if current.volume == 0.0 || range == 0.0 {
            0.0
        } else {
            let value = distance / (current.volume / 100_000_000.0 / range);
            if value.is_finite() { value } else { f64::NAN }
        };
    }
    let mut ma = vec![f64::NAN; bars.len()];
    for index in n..bars.len() {
        let start = index + 1 - n;
        ma[index] = emv[start..=index].iter().sum::<f64>() / n as f64;
    }
    vec![emv, ma]
}

/// 独立参考：累计已知成交额 / 累计成交量；未知或非有限成交额贡献 0。
fn reference_avp(bars: &[Bar], turnover: Option<&[f64]>) -> Vec<f64> {
    let mut total_turnover = 0.0;
    let mut total_volume = 0.0;
    let mut output = vec![f64::NAN; bars.len()];
    for (index, bar) in bars.iter().enumerate() {
        total_turnover += turnover
            .and_then(|values| values.get(index))
            .copied()
            .filter(|value| value.is_finite() && *value >= 0.0)
            .unwrap_or(0.0);
        total_volume += bar.volume;
        if total_volume != 0.0 {
            output[index] = total_turnover / total_volume;
        }
    }
    output
}

fn assert_close(actual: &[f64], expected: &[f64], context: &str) {
    assert_eq!(actual.len(), expected.len(), "{context}: length");
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        if expected.is_nan() {
            assert!(
                actual.is_nan(),
                "{context}: index {index} expected NaN got {actual}"
            );
        } else {
            assert!(
                actual.is_finite(),
                "{context}: index {index} expected finite got {actual}"
            );
            assert!(
                (actual - expected).abs() < 1e-9,
                "{context}: index {index} expected {expected} got {actual}"
            );
        }
    }
}

fn assert_runtime_emv_matches(
    runtime: &IndicatorRuntime,
    series: &Series,
    n: usize,
    context: &str,
) {
    let expected = reference_emv(&all_bars(series), n);
    for (output, expected) in expected.iter().enumerate() {
        assert_close(
            runtime.values(output).expect("output exists"),
            expected,
            &format!("{context} output {output}"),
        );
    }
}

fn assert_runtime_avp_matches(runtime: &IndicatorRuntime, series: &Series, context: &str) {
    let expected = reference_avp(&all_bars(series), series.turnover());
    assert_close(runtime.values(0).expect("avp output"), &expected, context);
}

#[test]
fn emv_defaults_outputs_validation_and_reference_match() {
    let bars = emv_bars(90);
    let series = Series::from_closed("EMV", Period::Min1, bars).expect("fixture");
    for key in [
        IndicatorKey::emv(14, 9),
        IndicatorKey::emv(5, 3),
        IndicatorKey::emv(1, 1),
        IndicatorKey::new(
            IndicatorKey::default_for(klinegp_core::IndicatorKind::Emv).kind,
            [14.0, 9.0],
        ),
    ] {
        assert_eq!(key.validate(), Ok(()));
        let indicator = create_indicator(&key).expect("valid EMV key");
        let names: Vec<&str> = indicator
            .outputs()
            .iter()
            .map(|spec| spec.name.as_str())
            .collect();
        assert_eq!(names, ["EMV", "MAEMV"]);
        assert_eq!(indicator.warmup(), 1);
        let n = key.params.as_slice()[0] as usize;
        let mut runtime = IndicatorRuntime::from_key(&key).expect("runtime");
        runtime.sync(&series);
        assert_runtime_emv_matches(&runtime, &series, n, &key.display_name());
        let rebuilt = indicator.recompute_all(&series);
        for (actual, expected) in rebuilt.iter().zip(reference_emv(&all_bars(&series), n)) {
            assert_close(actual, &expected, "recompute_all");
        }
    }
    let default = IndicatorKey::default_for(klinegp_core::IndicatorKind::Emv);
    assert_eq!(default.display_name(), "EMV(14,9)");
    assert_eq!(default.kind.param_labels(), &["周期", "MA 周期"]);
    // 参考行为只用首参数作为窗口；第二参数保留为接口兼容位。
    let mut first = IndicatorRuntime::from_key(&IndicatorKey::emv(14, 3)).expect("runtime");
    let mut second = IndicatorRuntime::from_key(&IndicatorKey::emv(14, 9)).expect("runtime");
    first.sync(&series);
    second.sync(&series);
    assert_close(
        first.values(0).expect("first EMV"),
        second.values(0).expect("second EMV"),
        "EMV ignores the reserved second parameter",
    );
    assert_close(
        first.values(1).expect("first MAEMV"),
        second.values(1).expect("second MAEMV"),
        "MAEMV ignores the reserved second parameter",
    );
    assert_eq!(
        IndicatorKey::emv(0, 9).validate().unwrap_err(),
        klinegp_core::IndicatorParamError::OutOfRange { index: 0 }
    );
    assert!(matches!(
        IndicatorKey::new(klinegp_core::IndicatorKind::Emv, [14.0]).validate(),
        Err(klinegp_core::IndicatorParamError::WrongCount { .. })
    ));
}

#[test]
fn emv_forming_update_and_append_match_independent_reference() {
    let bars = emv_bars(80);
    let mut series =
        Series::from_closed("EMV-FORM", Period::Min1, bars[..70].iter().copied()).expect("fixture");
    let key = IndicatorKey::emv(14, 9);
    let mut runtime = IndicatorRuntime::from_key(&key).expect("runtime");
    runtime.sync(&series);
    let forming_ts = BASE + 70 * STEP;
    assert_eq!(
        series
            .apply_tick(Tick {
                ts: forming_ts,
                price: 104.2,
                volume_delta: 25.0,
            })
            .expect("start forming"),
        TickOutcome::StartedForming
    );
    runtime.sync(&series);
    assert_runtime_emv_matches(&runtime, &series, 14, "after forming");
    assert_eq!(
        series
            .apply_tick(Tick {
                ts: forming_ts,
                price: 106.3,
                volume_delta: 40.0,
            })
            .expect("update forming"),
        TickOutcome::UpdatedForming
    );
    runtime.sync(&series);
    assert_runtime_emv_matches(&runtime, &series, 14, "after forming update");
    series.append_closed(bars[71]).expect("roll and append");
    runtime.sync(&series);
    assert_runtime_emv_matches(&runtime, &series, 14, "after append");
}

#[test]
fn avp_cumulative_ratio_missing_turnover_and_zero_volume() {
    let bars = avp_bars(&[0.0, 0.0, 5.0, 10.0]);
    let mut series = Series::from_closed_with_turnover(
        "AVP",
        Period::Min1,
        bars.clone(),
        [100.0, 200.0, 300.0, 400.0],
    )
    .expect("fixture");
    let key = IndicatorKey::default_for(klinegp_core::IndicatorKind::Avp);
    assert_eq!(key.display_name(), "AVP");
    assert_eq!(key.kind.param_labels(), &[] as &[&str]);
    let indicator = create_indicator(&key).expect("valid AVP key");
    assert_eq!(indicator.outputs().len(), 1);
    assert_eq!(indicator.outputs()[0].name.as_str(), "AVP");
    assert_eq!(indicator.warmup(), 0);
    let mut runtime = IndicatorRuntime::from_key(&key).expect("runtime");
    runtime.sync(&series);
    assert_runtime_avp_matches(&runtime, &series, "initial with zero-volume prefix");
    let values = runtime.values(0).expect("values");
    assert!(values[0].is_nan() && values[1].is_nan());
    assert!((values[2] - 120.0).abs() < 1e-12);
    assert!((values[3] - 1000.0 / 15.0).abs() < 1e-12);

    // 相同输入重复 sync 不影响累计状态。
    runtime.sync(&series);
    assert_runtime_avp_matches(&runtime, &series, "idempotent sync");

    // 清除成交额后，缺失按 0 贡献：前两根仍无数值，后续输出 0。
    series.set_turnover(None).expect("clear turnover");
    let stats = runtime.sync(&series);
    assert!(stats.rebuilt, "turnover change bumps epoch and rebuilds");
    assert_runtime_avp_matches(&runtime, &series, "without turnover");
    assert!(runtime.value(0, 2) == Some(0.0));
    assert_eq!(runtime.value(0, 1), None);

    // 重新提供成交额后同样全量重建，结果回到已知值。
    series
        .set_turnover(Some(vec![100.0, 200.0, 300.0, 400.0]))
        .expect("restore turnover");
    let stats = runtime.sync(&series);
    assert!(stats.rebuilt);
    assert_runtime_avp_matches(&runtime, &series, "restored turnover");

    // 独立全量参考同样必须接收成交额上下文，而非回退到没有列的旧签名。
    let recomputed = indicator.recompute_all(&series);
    assert_eq!(recomputed.len(), 1);
    assert_close(
        &recomputed[0],
        &reference_avp(&all_bars(&series), series.turnover()),
        "AVP full recompute with turnover",
    );
    assert_eq!(
        IndicatorKey::new(klinegp_core::IndicatorKind::Avp, [1.0])
            .validate()
            .unwrap_err(),
        klinegp_core::IndicatorParamError::WrongCount {
            expected: 0,
            got: 1,
        }
    );
}

#[test]
fn avp_incremental_append_and_forming_use_turnover_context() {
    let bars = avp_bars(&[10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0]);
    let mut series = Series::from_closed_with_turnover(
        "AVP-INC",
        Period::Min1,
        bars[..4].iter().copied(),
        [100.0, 200.0, 300.0, 400.0],
    )
    .expect("fixture");
    let mut runtime = IndicatorRuntime::from_key(&IndicatorKey::avp()).expect("runtime");
    runtime.sync(&series);
    assert_runtime_avp_matches(&runtime, &series, "initial");

    series
        .append_closed_with_turnover(bars[4], Some(900.0))
        .expect("append known turnover");
    let stats = runtime.sync(&series);
    assert_eq!(stats.appended_closed, 1);
    assert!(!stats.rebuilt);
    assert_runtime_avp_matches(&runtime, &series, "append known");

    let forming_ts = BASE + 5 * STEP;
    assert_eq!(
        series
            .apply_tick(Tick {
                ts: forming_ts,
                price: 101.7,
                volume_delta: 25.0,
            })
            .expect("start forming"),
        TickOutcome::StartedForming
    );
    runtime.sync(&series);
    assert_runtime_avp_matches(&runtime, &series, "unknown turnover forming");

    series
        .apply_tick(Tick {
            ts: forming_ts,
            price: 102.1,
            volume_delta: 35.0,
        })
        .expect("update forming");
    runtime.sync(&series);
    assert_runtime_avp_matches(&runtime, &series, "forming updated");

    // 关闭旧 forming 并追加新 bar 的已知成交额；旧 forming 的成交额仍未知。
    series
        .append_closed_with_turnover(bars[6], Some(1300.0))
        .expect("append after forming");
    runtime.sync(&series);
    assert_runtime_avp_matches(&runtime, &series, "promoted forming and append");
    assert_eq!(series.turnover_at(5), None);
    assert_eq!(series.turnover_at(6), Some(1300.0));
}
