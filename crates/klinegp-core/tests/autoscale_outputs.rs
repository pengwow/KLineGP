//! P4 多 pane 自动价格范围验收测试（计划 §2.3、§8）。

use klinegp_core::data::{Bar, Period, Series};
use klinegp_core::scale::{
    PriceScale, PriceScaleMode, ScaleWarning, autoscale_outputs, autoscale_price,
};

fn linear(min: f64, max: f64) -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min,
        max,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

fn logscale(min: f64, max: f64) -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Log,
        min,
        max,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

fn percent(min: f64, max: f64, reference: Option<f64>) -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Percent,
        min,
        max,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: reference,
    }
}

fn mkbar(ts: i64, high: f64, low: f64, close: f64) -> Bar {
    Bar {
        ts,
        open: close,
        high,
        low,
        close,
        volume: 1.0,
    }
}

fn series_from(bars: &[Bar]) -> Series {
    Series::from_closed("TEST", Period::Min1, bars.iter().copied()).expect("valid fixture")
}

#[test]
#[expect(clippy::reversed_empty_ranges)]
fn autoscale_outputs_scans_only_visible_finite_values() {
    let template = linear(0.0, 1.0);
    let a = [10.0, 20.0, f64::NAN, 99.0, 100.0];
    let b = [5.0, 30.0, 40.0, f64::INFINITY, f64::NEG_INFINITY];
    let short = [999.0];
    let outputs: [&[f64]; 3] = [&a, &b, &short];

    // visible 1..4：a -> 20, NaN, 99；b -> 30, 40, Inf；short 在区间外忽略。
    let auto = autoscale_outputs(1..4, &template, &outputs);
    assert_eq!(auto.scale.mode, PriceScaleMode::Linear);
    assert_eq!(auto.scale.min, 20.0);
    assert_eq!(auto.scale.max, 99.0);
    assert_eq!(auto.scale.top_pad_ratio, 0.08);
    assert_eq!(auto.scale.bottom_pad_ratio, 0.08);
    assert_eq!(auto.scale.reference_price, None);
    assert_eq!(auto.warning, None);
    assert_eq!(auto.scale.validate(), Ok(()));

    // 结束端超过输出长度时按每个输出各自截断。
    let auto = autoscale_outputs(3..5, &template, &[&a[..], &b[..]]);
    assert_eq!(auto.scale.min, 99.0);
    assert_eq!(auto.scale.max, 100.0);
    assert_eq!(auto.scale.validate(), Ok(()));

    let auto = autoscale_outputs(0..100, &template, &[&a[..], &b[..]]);
    assert_eq!(auto.scale.min, 5.0);
    assert_eq!(auto.scale.max, 100.0);
    assert_eq!(auto.scale.validate(), Ok(()));

    // 起始越界 / 空输出 / 全 NaN / 全 Inf：无有限值 -> 原样沿用合法 template。
    let nans = [f64::NAN, f64::NAN];
    let infs = [f64::INFINITY, f64::NEG_INFINITY];
    for visible in [10..20, 4..4, 5..2] {
        let auto = autoscale_outputs(visible.clone(), &template, &outputs);
        assert_eq!(auto.scale, template, "visible={visible:?}");
        assert_eq!(auto.warning, None);
    }
    assert_eq!(autoscale_outputs(0..2, &template, &[]).scale, template);
    assert_eq!(
        autoscale_outputs(0..2, &template, &[&nans[..]]).scale,
        template
    );
    assert_eq!(
        autoscale_outputs(0..2, &template, &[&infs[..]]).scale,
        template
    );
    let partial = autoscale_outputs(0..1, &template, &[&[f64::NAN, 3.0][..]]);
    assert_eq!(partial.scale, template);
    let one = autoscale_outputs(1..2, &template, &[&[f64::NAN, 3.0][..]]);
    assert_eq!(one.scale.min, 2.97, "mid 3 ± 1%");
    assert_eq!(one.scale.max, 3.03);
}

#[test]
#[expect(clippy::reversed_empty_ranges)]
fn autoscale_outputs_without_finite_values_matches_autoscale_price_no_data() {
    let empty = Series::new("E", Period::Min1);
    let templates = [
        linear(5.0, 10.0),
        PriceScale {
            top_pad_ratio: 0.1,
            bottom_pad_ratio: 0.2,
            ..linear(5.0, 10.0)
        },
        logscale(10.0, 100.0),
        percent(90.0, 110.0, Some(100.0)),
        linear(10.0, 5.0),
        linear(5.0, 5.0),
        PriceScale {
            min: f64::NAN,
            ..linear(5.0, 10.0)
        },
        PriceScale {
            max: f64::INFINITY,
            ..linear(5.0, 10.0)
        },
        PriceScale {
            top_pad_ratio: 0.6,
            bottom_pad_ratio: 0.5,
            ..linear(5.0, 10.0)
        },
        logscale(-10.0, 10.0),
        percent(90.0, 110.0, None),
        PriceScale {
            top_pad_ratio: 0.8,
            bottom_pad_ratio: 0.8,
            ..percent(90.0, 110.0, Some(100.0))
        },
    ];
    let nans = [f64::NAN, f64::NAN];
    let infs = [f64::INFINITY, f64::NEG_INFINITY];
    for template in templates {
        for visible in [0..0, 0..10, 3..2, 4..4] {
            let outcomes = [
                autoscale_outputs(visible.clone(), &template, &[]),
                autoscale_outputs(visible.clone(), &template, &[&nans[..]]),
                autoscale_outputs(visible.clone(), &template, &[&infs[..]]),
            ];
            let price = autoscale_price(&empty, visible.clone(), &template, &[]);
            for auto in outcomes {
                assert_eq!(auto, price, "template {template:?} visible {visible:?}");
                assert_eq!(auto.scale.validate(), Ok(()));
            }
        }
    }

    // 具体核对无数据分支的关键结果。
    let auto = autoscale_outputs(0..0, &logscale(-10.0, 10.0), &[]);
    assert_eq!(auto.scale.mode, PriceScaleMode::Linear);
    assert_eq!(auto.scale.min, 0.0);
    assert_eq!(auto.scale.max, 1.0);
    assert!(matches!(
        auto.warning,
        Some(ScaleWarning::NonPositiveForLog { observed_min }) if observed_min <= 0.0
    ));
    let auto = autoscale_outputs(0..0, &percent(90.0, 110.0, None), &[]);
    assert_eq!(auto.scale.mode, PriceScaleMode::Linear);
    assert_eq!(auto.warning, Some(ScaleWarning::PercentReferenceFallback));
    let auto = autoscale_outputs(0..0, &percent(90.0, 110.0, Some(100.0)), &[]);
    assert_eq!(auto.scale, percent(90.0, 110.0, Some(100.0)));
    assert_eq!(auto.warning, None);
}

#[test]
fn autoscale_outputs_matches_autoscale_price_for_equivalent_bounds() {
    let bars = [
        mkbar(0, 110.0, 90.0, 105.0),
        mkbar(10, 112.0, 91.0, 108.0),
        mkbar(20, 120.0, 92.0, 115.0),
        mkbar(30, 130.0, 60.0, 125.0),
    ];
    let series = series_from(&bars);
    let lows: Vec<f64> = bars.iter().map(|bar| bar.low).collect();
    let highs: Vec<f64> = bars.iter().map(|bar| bar.high).collect();
    let extra = [1000.0, 119.0, 80.0, -1000.0];

    for template in [
        linear(0.0, 1.0),
        PriceScale {
            top_pad_ratio: 0.1,
            bottom_pad_ratio: 0.2,
            ..linear(0.0, 1.0)
        },
        logscale(0.0, 1.0),
    ] {
        for visible in [0..4, 1..3, 2..4, 3..4] {
            let price = autoscale_price(&series, visible.clone(), &template, &[]);
            let outputs = autoscale_outputs(visible.clone(), &template, &[&lows[..], &highs[..]]);
            assert_eq!(outputs, price, "template {template:?} visible {visible:?}");

            let price_extra = autoscale_price(&series, visible.clone(), &template, &[&extra[..]]);
            let outputs_extra = autoscale_outputs(
                visible.clone(),
                &template,
                &[&lows[..], &highs[..], &extra[..]],
            );
            assert_eq!(
                outputs_extra, price_extra,
                "extra template {template:?} visible {visible:?}"
            );
        }
    }

    // 单值退化域：bar low=high=100 与只有一个输出值的展开一致。
    let flat = [mkbar(0, 100.0, 100.0, 100.0)];
    let flat_series = series_from(&flat);
    let price = autoscale_price(&flat_series, 0..1, &linear(0.0, 1.0), &[]);
    let outputs = autoscale_outputs(0..1, &linear(0.0, 1.0), &[&[100.0], &[100.0]]);
    assert_eq!(outputs, price);
    assert_eq!(outputs.scale.min, 99.0);
    assert_eq!(outputs.scale.max, 101.0);
    assert_eq!(outputs.scale.validate(), Ok(()));
}

#[test]
fn autoscale_outputs_expands_degenerate_ranges_and_normalizes_padding() {
    let template = linear(0.0, 1.0);
    let auto = autoscale_outputs(0..1, &template, &[&[50.0]]);
    assert_eq!(auto.scale.min, 49.5);
    assert_eq!(auto.scale.max, 50.5);
    assert_eq!(auto.scale.validate(), Ok(()));
    assert_eq!(auto.warning, None);

    let auto = autoscale_outputs(0..2, &template, &[&[0.0, 0.0]]);
    assert_eq!(auto.scale.min, -1.0);
    assert_eq!(auto.scale.max, 1.0);
    assert_eq!(auto.scale.validate(), Ok(()));

    let auto = autoscale_outputs(0..1, &template, &[&[-20.0]]);
    assert_eq!(auto.scale.min, -20.2);
    assert_eq!(auto.scale.max, -19.8);
    assert_eq!(auto.scale.validate(), Ok(()));

    // 模板 padding 合法沿用；非法回落 0.08 / 0.08。
    let padded = PriceScale {
        top_pad_ratio: 0.1,
        bottom_pad_ratio: 0.2,
        ..template
    };
    let auto = autoscale_outputs(0..2, &padded, &[&[10.0, 20.0]]);
    assert_eq!(auto.scale.top_pad_ratio, 0.1);
    assert_eq!(auto.scale.bottom_pad_ratio, 0.2);
    assert_eq!(auto.scale.min, 10.0);
    assert_eq!(auto.scale.max, 20.0);

    let bad_pads = PriceScale {
        top_pad_ratio: 0.7,
        bottom_pad_ratio: 0.6,
        ..template
    };
    let auto = autoscale_outputs(0..2, &bad_pads, &[&[10.0, 20.0]]);
    assert_eq!(auto.scale.top_pad_ratio, 0.08);
    assert_eq!(auto.scale.bottom_pad_ratio, 0.08);
    assert_eq!(auto.scale.min, 10.0);
    assert_eq!(auto.scale.max, 20.0);
    assert_eq!(auto.scale.validate(), Ok(()));

    // 只有一个有限值时也走退化展开（即使其他值是非有限）。
    let auto = autoscale_outputs(0..2, &template, &[&[f64::NAN, 7.0, f64::INFINITY]]);
    assert_eq!(auto.scale.min, 6.93);
    assert_eq!(auto.scale.max, 7.07);
}

#[test]
fn autoscale_outputs_log_and_percent_mode_degrade() {
    // Log + 全正：保留 Log。
    let log_template = logscale(0.0, 1.0);
    let auto = autoscale_outputs(0..2, &log_template, &[&[10.0, 100.0]]);
    assert_eq!(auto.scale.mode, PriceScaleMode::Log);
    assert_eq!(auto.scale.min, 10.0);
    assert_eq!(auto.scale.max, 100.0);
    assert_eq!(auto.scale.reference_price, None);
    assert_eq!(auto.warning, None);
    assert_eq!(auto.scale.validate(), Ok(()));

    // Log + 非正最小值：降级 Linear 并记录 observed_min。
    let auto = autoscale_outputs(0..2, &log_template, &[&[10.0, -5.0]]);
    assert_eq!(auto.scale.mode, PriceScaleMode::Linear);
    assert_eq!(auto.scale.min, -5.0);
    assert_eq!(auto.scale.max, 10.0);
    assert_eq!(auto.scale.reference_price, None);
    assert_eq!(
        auto.warning,
        Some(ScaleWarning::NonPositiveForLog { observed_min: -5.0 })
    );
    assert_eq!(auto.scale.validate(), Ok(()));

    let auto = autoscale_outputs(0..1, &log_template, &[&[0.0]]);
    assert_eq!(auto.scale.mode, PriceScaleMode::Linear);
    assert!(matches!(
        auto.warning,
        Some(ScaleWarning::NonPositiveForLog { observed_min }) if observed_min <= 0.0
    ));
    assert_eq!(auto.scale.validate(), Ok(()));

    // Percent + 有有限值：没有 bar 可提供基期 -> 降级 Linear + warning。
    let pct_template = percent(90.0, 110.0, Some(100.0));
    let auto = autoscale_outputs(0..2, &pct_template, &[&[10.0, 20.0]]);
    assert_eq!(auto.scale.mode, PriceScaleMode::Linear);
    assert_eq!(auto.scale.min, 10.0);
    assert_eq!(auto.scale.max, 20.0);
    assert_eq!(auto.scale.reference_price, None);
    assert_eq!(auto.warning, Some(ScaleWarning::PercentReferenceFallback));
    assert_eq!(auto.scale.validate(), Ok(()));

    // 无数据时合法 Percent 模板原样保留。
    let auto = autoscale_outputs(0..0, &pct_template, &[]);
    assert_eq!(auto.scale.mode, PriceScaleMode::Percent);
    assert_eq!(auto.scale.reference_price, Some(100.0));
    assert_eq!(auto.warning, None);
}

#[test]
#[expect(clippy::reversed_empty_ranges)]
fn autoscale_outputs_never_panics_and_always_valid_for_extreme_values() {
    let datasets: [Vec<f64>; 9] = [
        vec![f64::MAX],
        vec![-f64::MAX],
        vec![f64::MAX, -f64::MAX],
        vec![0.0, 0.0],
        vec![f64::MIN_POSITIVE],
        vec![1e-320],
        vec![1e308, -1e308],
        vec![f64::EPSILON, f64::EPSILON],
        vec![f64::MAX, f64::NAN, f64::INFINITY, 1.0],
    ];
    let templates = [
        linear(0.0, 1.0),
        logscale(0.0, 1.0),
        percent(90.0, 110.0, Some(100.0)),
        PriceScale {
            top_pad_ratio: 0.9,
            bottom_pad_ratio: 0.9,
            ..linear(0.0, 1.0)
        },
        logscale(-1.0, 1.0),
    ];
    for template in templates {
        for data in &datasets {
            let auto = autoscale_outputs(0..data.len(), &template, &[&data[..]]);
            assert_eq!(
                auto.scale.validate(),
                Ok(()),
                "data={data:?} template={template:?} -> {auto:?}"
            );
            assert!(auto.scale.min.is_finite());
            assert!(auto.scale.max.is_finite());
            assert!(auto.scale.min < auto.scale.max);
            if auto.scale.mode == PriceScaleMode::Log {
                assert!(auto.scale.min > 0.0);
            }
            if auto.scale.mode != PriceScaleMode::Percent {
                assert_eq!(auto.scale.reference_price, None);
            }
        }
    }

    // 空的 output 切片、不可见 / 反向区间：不 panic 且复用无数据分支。
    let template = linear(0.0, 1.0);
    let empty: &[f64] = &[];
    assert_eq!(autoscale_outputs(0..5, &template, &[empty]).scale, template);
    assert_eq!(
        autoscale_outputs(5..3, &template, &[&[1.0][..]]).scale,
        template
    );
}
