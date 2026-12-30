//! P1.2 价格轴、autoscale 验收测试（规格 §4.7 V7–V8）。

use klinegp_core::data::{Bar, Period, Series};
use klinegp_core::geometry::Rect;
use klinegp_core::scale::{
    PriceScale, PriceScaleMode, ScaleError, ScaleWarning, autoscale_price, price_to_y, y_to_price,
};

fn plot() -> Rect {
    Rect::new(17.5, 40.25, 1290.0, 720.5)
}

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

fn mkbar(ts: i64, open: f64, high: f64, low: f64, close: f64) -> Bar {
    Bar {
        ts,
        open,
        high,
        low,
        close,
        volume: 1.0,
    }
}

fn series_from(bars: &[Bar]) -> Series {
    Series::from_closed("TEST", Period::Min1, bars.iter().copied()).expect("valid fixture")
}

// ---------------------------------------------------------------- 换算与 validate

#[test]
fn price_scale_validate_reports_errors() {
    // 合法基线。
    assert_eq!(linear(100.0, 200.0).validate(), Ok(()));
    assert_eq!(logscale(10.0, 1000.0).validate(), Ok(()));
    assert_eq!(percent(90.0, 110.0, Some(100.0)).validate(), Ok(()));
    assert_eq!(
        PriceScale {
            top_pad_ratio: 0.0,
            bottom_pad_ratio: 0.0,
            ..linear(100.0, 200.0)
        }
        .validate(),
        Ok(())
    );
    assert_eq!(
        PriceScale {
            top_pad_ratio: 0.499,
            bottom_pad_ratio: 0.5,
            ..linear(100.0, 200.0)
        }
        .validate(),
        Ok(())
    );

    // NonFinite。
    for s in [
        PriceScale {
            min: f64::NAN,
            ..linear(1.0, 2.0)
        },
        PriceScale {
            max: f64::INFINITY,
            ..linear(1.0, 2.0)
        },
        PriceScale {
            top_pad_ratio: f64::NAN,
            ..linear(1.0, 2.0)
        },
        PriceScale {
            bottom_pad_ratio: f64::INFINITY,
            ..linear(1.0, 2.0)
        },
    ] {
        assert_eq!(s.validate(), Err(ScaleError::NonFinite), "{s:?}");
    }

    // InvalidRange。
    for s in [linear(2.0, 2.0), linear(3.0, 2.0)] {
        assert_eq!(s.validate(), Err(ScaleError::InvalidRange), "{s:?}");
    }

    // InvalidPadding。
    for s in [
        PriceScale {
            top_pad_ratio: -0.01,
            ..linear(1.0, 2.0)
        },
        PriceScale {
            bottom_pad_ratio: -0.01,
            ..linear(1.0, 2.0)
        },
        PriceScale {
            top_pad_ratio: 0.5,
            bottom_pad_ratio: 0.5,
            ..linear(1.0, 2.0)
        },
        PriceScale {
            top_pad_ratio: 0.7,
            bottom_pad_ratio: 0.6,
            ..linear(1.0, 2.0)
        },
    ] {
        assert_eq!(s.validate(), Err(ScaleError::InvalidPadding), "{s:?}");
    }

    // NonPositiveLogRange。
    for s in [logscale(0.0, 10.0), logscale(-1.0, 10.0)] {
        assert_eq!(s.validate(), Err(ScaleError::NonPositiveLogRange), "{s:?}");
    }

    // InvalidPercentReference。
    for s in [
        percent(90.0, 110.0, None),
        percent(90.0, 110.0, Some(0.0)),
        percent(90.0, 110.0, Some(-5.0)),
        percent(90.0, 110.0, Some(f64::NAN)),
        percent(90.0, 110.0, Some(f64::INFINITY)),
    ] {
        assert_eq!(
            s.validate(),
            Err(ScaleError::InvalidPercentReference),
            "{s:?}"
        );
    }
}

#[test]
fn linear_log_round_trip() {
    let plots = [
        Rect::new(0.0, 0.0, 1000.0, 600.0),
        Rect::new(17.5, 40.25, 1290.0, 720.5),
        Rect::new(200.0, 100.0, 300.0, 180.0),
    ];
    let scales = [
        linear(100.0, 200.0),
        logscale(10.0, 1000.0),
        percent(90.0, 110.0, Some(100.0)),
        PriceScale {
            top_pad_ratio: 0.0,
            bottom_pad_ratio: 0.25,
            ..linear(-20.0, 80.0)
        },
    ];

    for &p in &plots {
        for s in &scales {
            assert_eq!(s.validate(), Ok(()), "{s:?}");
            let inner_top = p.top() + s.top_pad_ratio * p.height;
            let inner_bottom = p.bottom() - s.bottom_pad_ratio * p.height;
            let h = inner_bottom - inner_top;

            // 价格高在 y 小处：max -> inner_top，min -> inner_bottom（padding 生效）。
            let y_max = price_to_y(s, s.max, p);
            let y_min = price_to_y(s, s.min, p);
            assert!(
                (y_max - inner_top).abs() < 1e-9,
                "mode {:?} max should map to inner_top: {y_max} vs {inner_top}",
                s.mode
            );
            assert!(
                (y_min - inner_bottom).abs() < 1e-9,
                "mode {:?} min should map to inner_bottom: {y_min} vs {inner_bottom}",
                s.mode
            );
            assert!(y_max < y_min);

            // 若干价格（含端点与中点）的 price -> y -> price 往返。
            let prices: Vec<f64> = match s.mode {
                PriceScaleMode::Linear | PriceScaleMode::Percent => vec![
                    s.min,
                    s.min + 0.1 * (s.max - s.min),
                    (s.min + s.max) / 2.0,
                    s.max - 0.25 * (s.max - s.min),
                    s.max,
                ],
                PriceScaleMode::Log => vec![
                    s.min,
                    (s.min * s.max).sqrt(),
                    s.min * 2.0,
                    s.max / 3.0,
                    s.max,
                ],
            };
            for &price in &prices {
                let y = price_to_y(s, price, p);
                assert!(y.is_finite(), "mode {:?} price {price} y={y}", s.mode);
                assert!(y >= inner_top - 1e-9 && y <= inner_bottom + 1e-9);
                let back = y_to_price(s, y, p);
                assert!(
                    (back - price).abs() < 1e-6 * price.abs().max(1.0),
                    "mode {:?} price {price} back {back}",
                    s.mode
                );
            }

            // 中点性质：Linear/Percent 算术中点居中；Log 几何中点居中。
            let mid_y = inner_top + 0.5 * h;
            match s.mode {
                PriceScaleMode::Linear | PriceScaleMode::Percent => {
                    let mid_price = (s.min + s.max) / 2.0;
                    assert!((price_to_y(s, mid_price, p) - mid_y).abs() < 1e-9);
                }
                PriceScaleMode::Log => {
                    let geo = (s.min * s.max).sqrt();
                    assert!((price_to_y(s, geo, p) - mid_y).abs() < 1e-9);
                }
            }

            // y -> price -> y 往返（含 inner 外、plot 内的 padding 区）。
            for t in [-0.05, 0.0, 0.1, 0.25, 0.5, 0.9, 1.0, 1.05] {
                let y = inner_top + t * h;
                let price = y_to_price(s, y, p);
                assert!(price.is_finite(), "mode {:?} y {y} price {price}", s.mode);
                if s.mode == PriceScaleMode::Log {
                    assert!(price > 0.0);
                }
                let back_y = price_to_y(s, price, p);
                assert!(
                    (back_y - y).abs() < 1e-6 * y.abs().max(1.0),
                    "mode {:?} y {y} back {back_y}",
                    s.mode
                );
            }
        }
    }

    // Percent 的位置映射与同域 Linear 完全一致（reference 只用于标签）。
    let p = plot();
    let lin = linear(90.0, 110.0);
    let pct = percent(90.0, 110.0, Some(100.0));
    for price in [90.0, 95.0, 100.0, 105.0, 110.0] {
        let y_lin = price_to_y(&lin, price, p);
        let y_pct = price_to_y(&pct, price, p);
        assert!((y_lin - y_pct).abs() < 1e-12);
        let back_lin = y_to_price(&lin, y_lin, p);
        let back_pct = y_to_price(&pct, y_pct, p);
        assert!((back_lin - back_pct).abs() < 1e-12);
    }
}

#[test]
fn price_to_y_and_y_to_price_invalid_inputs_return_nan() {
    let p = plot();
    let invalid_scales = [
        linear(100.0, 100.0),
        linear(200.0, 100.0),
        PriceScale {
            min: f64::NAN,
            ..linear(100.0, 200.0)
        },
        PriceScale {
            max: f64::INFINITY,
            ..linear(100.0, 200.0)
        },
        PriceScale {
            top_pad_ratio: -0.2,
            ..linear(100.0, 200.0)
        },
        PriceScale {
            top_pad_ratio: 0.6,
            bottom_pad_ratio: 0.6,
            ..linear(100.0, 200.0)
        },
        logscale(0.0, 100.0),
        logscale(-10.0, 100.0),
        percent(90.0, 110.0, None),
        percent(90.0, 110.0, Some(0.0)),
        percent(90.0, 110.0, Some(f64::NAN)),
    ];
    for s in &invalid_scales {
        assert!(
            price_to_y(s, 150.0, p).is_nan(),
            "invalid scale should yield NaN: {s:?}"
        );
        assert!(y_to_price(s, 300.0, p).is_nan(), "{s:?}");
    }

    // Log 下 price <= 0 或非有限 -> NaN。
    let lg = logscale(10.0, 1000.0);
    for price in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(price_to_y(&lg, price, p).is_nan(), "price={price}");
    }
    let lin = linear(100.0, 200.0);
    for price in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(price_to_y(&lin, price, p).is_nan(), "price={price}");
        assert!(price_to_y(&lg, price, p).is_nan(), "price={price}");
    }
    for y in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(y_to_price(&lin, y, p).is_nan(), "y={y}");
        assert!(y_to_price(&lg, y, p).is_nan(), "y={y}");
        assert!(y_to_price(&percent(90.0, 110.0, Some(100.0)), y, p).is_nan());
    }

    // 非法 plot：高度非正/非有限 -> NaN，不 panic。
    for bad_plot in [
        Rect::new(0.0, 0.0, 100.0, 0.0),
        Rect::new(0.0, 0.0, 100.0, -10.0),
        Rect::new(0.0, 0.0, 100.0, f64::NAN),
        Rect::new(0.0, 0.0, 0.0, 100.0),
        Rect::new(0.0, 0.0, f64::INFINITY, 100.0),
    ] {
        assert!(price_to_y(&lin, 150.0, bad_plot).is_nan(), "{bad_plot:?}");
        assert!(y_to_price(&lin, 150.0, bad_plot).is_nan(), "{bad_plot:?}");
    }

    // 合法输入仍有限。
    assert!(price_to_y(&lin, 150.0, p).is_finite());
    assert!(price_to_y(&lg, 100.0, p).is_finite());
}

// ---------------------------------------------------------------- autoscale

#[test]
#[expect(clippy::reversed_empty_ranges)] // 有意覆盖 start > end 的空可见区间
fn autoscale_linear_uses_visible_extremes_and_extras() {
    let bars = [
        mkbar(0, 100.0, 110.0, 90.0, 105.0),
        mkbar(10, 105.0, 112.0, 91.0, 108.0),
        mkbar(20, 108.0, 120.0, 92.0, 115.0),
        mkbar(30, 115.0, 130.0, 60.0, 125.0),
    ];
    let s = series_from(&bars);
    let template = linear(0.0, 1.0);

    // 无 extras：可见 1..3 只含 idx1/idx2 -> min=91, max=120。
    let a = autoscale_price(&s, 1..3, &template, &[]);
    assert_eq!(a.scale.mode, PriceScaleMode::Linear);
    assert_eq!(a.scale.min, 91.0);
    assert_eq!(a.scale.max, 120.0);
    assert_eq!(a.scale.top_pad_ratio, 0.08);
    assert_eq!(a.scale.bottom_pad_ratio, 0.08);
    assert_eq!(a.scale.reference_price, None);
    assert_eq!(a.warning, None);
    assert_eq!(a.scale.validate(), Ok(()));

    // extras 同下标对齐：只取可见区间的有限值，越界/NaN/Inf 忽略。
    let e1 = [9999.0, 119.0, 80.0, -9999.0, 50.0];
    let e2 = [f64::NAN, f64::NAN, 125.0];
    let e3 = [1.0, f64::INFINITY];
    let e4 = [1.0, f64::NEG_INFINITY, f64::NAN, 1.0];
    let a = autoscale_price(&s, 1..3, &template, &[&e1[..], &e2[..], &e3[..], &e4[..]]);
    assert_eq!(a.scale.min, 80.0);
    assert_eq!(a.scale.max, 125.0);
    assert_eq!(a.warning, None);
    assert_eq!(a.scale.validate(), Ok(()));

    // visible.end 超过 len：按 min(series.len()) 截断。
    let a = autoscale_price(&s, 1..100, &template, &[]);
    assert_eq!(a.scale.min, 60.0);
    assert_eq!(a.scale.max, 130.0);
    assert_eq!(a.scale.validate(), Ok(()));

    // 起始越界 / start > end / 空区间：无数据 -> 使用有效 template。
    for visible in [10..20, 3..2, 4..4, 5..2] {
        let a = autoscale_price(&s, visible.clone(), &template, &[]);
        assert_eq!(a.scale, template, "visible={visible:?}");
        assert_eq!(a.warning, None);
        assert_eq!(a.scale.validate(), Ok(()));
    }
}

#[test]
fn autoscale_empty_uses_valid_template_when_valid() {
    let empty = Series::new("E", Period::Min1);

    let lin_t = PriceScale {
        top_pad_ratio: 0.1,
        bottom_pad_ratio: 0.2,
        ..linear(5.0, 10.0)
    };
    let a = autoscale_price(&empty, 0..0, &lin_t, &[]);
    assert_eq!(a.scale, lin_t);
    assert_eq!(a.warning, None);
    assert_eq!(a.scale.validate(), Ok(()));

    let log_t = PriceScale {
        top_pad_ratio: 0.05,
        bottom_pad_ratio: 0.07,
        ..logscale(10.0, 100.0)
    };
    let a = autoscale_price(&empty, 0..10, &log_t, &[]);
    assert_eq!(a.scale, log_t);
    assert_eq!(a.warning, None);
    assert_eq!(a.scale.validate(), Ok(()));

    let pct_t = PriceScale {
        top_pad_ratio: 0.1,
        bottom_pad_ratio: 0.1,
        ..percent(90.0, 110.0, Some(100.0))
    };
    let a = autoscale_price(&empty, 0..0, &pct_t, &[]);
    assert_eq!(a.scale, pct_t);
    assert_eq!(a.warning, None);
    assert_eq!(a.scale.validate(), Ok(()));
}

#[test]
fn autoscale_empty_with_invalid_template_falls_back_safely() {
    let empty = Series::new("E", Period::Min1);

    // 无效范围 -> [0,1] 线性域。
    for bad in [
        PriceScale {
            min: f64::NAN,
            ..linear(5.0, 10.0)
        },
        PriceScale {
            max: f64::INFINITY,
            ..linear(5.0, 10.0)
        },
        linear(10.0, 5.0),
        linear(5.0, 5.0),
    ] {
        let a = autoscale_price(&empty, 0..0, &bad, &[]);
        assert_eq!(a.scale.mode, PriceScaleMode::Linear);
        assert_eq!(a.scale.min, 0.0);
        assert_eq!(a.scale.max, 1.0);
        assert_eq!(a.scale.top_pad_ratio, 0.08);
        assert_eq!(a.scale.bottom_pad_ratio, 0.08);
        assert_eq!(a.scale.reference_price, None);
        assert_eq!(a.scale.validate(), Ok(()));
    }

    // 无效 pads -> 回落默认域 [0,1] 与默认 padding。
    for (top, bottom) in [
        (-0.1, 0.1),
        (0.1, -0.1),
        (0.5, 0.5),
        (0.7, 0.6),
        (f64::NAN, 0.1),
    ] {
        let bad = PriceScale {
            top_pad_ratio: top,
            bottom_pad_ratio: bottom,
            ..linear(5.0, 10.0)
        };
        let a = autoscale_price(&empty, 0..0, &bad, &[]);
        assert_eq!(a.scale.mode, PriceScaleMode::Linear);
        assert_eq!(a.scale.min, 0.0);
        assert_eq!(a.scale.max, 1.0);
        assert_eq!(a.scale.top_pad_ratio, 0.08);
        assert_eq!(a.scale.bottom_pad_ratio, 0.08);
        assert_eq!(a.scale.validate(), Ok(()));
    }

    // Log 且无数据：回退域 [0,1] 不能用于 Log -> Linear + warning。
    let bad_log = logscale(-10.0, 10.0);
    let a = autoscale_price(&empty, 0..0, &bad_log, &[]);
    assert_eq!(a.scale.mode, PriceScaleMode::Linear);
    assert_eq!(a.scale.min, 0.0);
    assert_eq!(a.scale.max, 1.0);
    assert_eq!(a.scale.reference_price, None);
    assert!(matches!(
        a.warning,
        Some(ScaleWarning::NonPositiveForLog { observed_min }) if observed_min <= 0.0
    ));
    assert_eq!(a.scale.validate(), Ok(()));

    // Percent 但缺少有效基期 -> 无数据时不能保留 Percent -> Linear + warning。
    let bad_pct = percent(90.0, 110.0, None);
    let a = autoscale_price(&empty, 0..0, &bad_pct, &[]);
    assert_eq!(a.scale.mode, PriceScaleMode::Linear);
    assert_eq!(a.scale.min, 0.0);
    assert_eq!(a.scale.max, 1.0);
    assert_eq!(a.scale.reference_price, None);
    assert_eq!(a.warning, Some(ScaleWarning::PercentReferenceFallback));
    assert_eq!(a.scale.validate(), Ok(()));

    // 仅 padding 无效但 Percent 基期有效：回退域 [0,1]，仍保留 mode/reference（可通过校验）。
    let pct_bad_pads = PriceScale {
        top_pad_ratio: 0.8,
        bottom_pad_ratio: 0.8,
        ..percent(90.0, 110.0, Some(100.0))
    };
    let a = autoscale_price(&empty, 0..0, &pct_bad_pads, &[]);
    assert_eq!(a.scale.mode, PriceScaleMode::Percent);
    assert_eq!(a.scale.min, 0.0);
    assert_eq!(a.scale.max, 1.0);
    assert_eq!(a.scale.top_pad_ratio, 0.08);
    assert_eq!(a.scale.bottom_pad_ratio, 0.08);
    assert_eq!(a.scale.reference_price, Some(100.0));
    assert_eq!(a.warning, None);
    assert_eq!(a.scale.validate(), Ok(()));
}

#[test]
fn autoscale_log_positive_keeps_log_and_nonpositive_degrades() {
    let bars = [
        mkbar(0, 100.0, 200.0, 50.0, 150.0),
        mkbar(10, 150.0, 220.0, 80.0, 200.0),
    ];
    let s = series_from(&bars);
    let template = PriceScale {
        top_pad_ratio: 0.1,
        bottom_pad_ratio: 0.05,
        ..logscale(0.0, 1.0)
    };

    let a = autoscale_price(&s, 0..2, &template, &[]);
    assert_eq!(a.scale.mode, PriceScaleMode::Log);
    assert_eq!(a.scale.min, 50.0);
    assert_eq!(a.scale.max, 220.0);
    assert_eq!(a.scale.top_pad_ratio, 0.1);
    assert_eq!(a.scale.bottom_pad_ratio, 0.05);
    assert_eq!(a.scale.reference_price, None);
    assert_eq!(a.warning, None);
    assert_eq!(a.scale.validate(), Ok(()));

    // 含 <= 0 价格：Linear + NonPositiveForLog { observed_min }。
    let neg = series_from(&[mkbar(0, 0.0, 10.0, -5.0, 5.0)]);
    let a = autoscale_price(&neg, 0..1, &template, &[]);
    assert_eq!(a.scale.mode, PriceScaleMode::Linear);
    assert_eq!(a.scale.min, -5.0);
    assert_eq!(a.scale.max, 10.0);
    assert_eq!(a.scale.reference_price, None);
    assert_eq!(
        a.warning,
        Some(ScaleWarning::NonPositiveForLog { observed_min: -5.0 })
    );
    assert_eq!(a.scale.validate(), Ok(()));

    // 单值 0：退化展开到 [-1,1]，Log -> Linear，warning 的 observed_min 为展开后的 -1。
    let zero = series_from(&[mkbar(0, 0.0, 0.0, 0.0, 0.0)]);
    let a = autoscale_price(&zero, 0..1, &template, &[]);
    assert_eq!(a.scale.mode, PriceScaleMode::Linear);
    assert_eq!(a.scale.min, -1.0);
    assert_eq!(a.scale.max, 1.0);
    assert_eq!(
        a.warning,
        Some(ScaleWarning::NonPositiveForLog { observed_min: -1.0 })
    );
    assert_eq!(a.scale.validate(), Ok(()));
}

#[test]
fn autoscale_percent_uses_first_visible_close_as_reference() {
    let bars = [
        mkbar(0, 50.0, 55.0, 45.0, 50.0),
        mkbar(10, 100.0, 105.0, 95.0, 100.0),
        mkbar(20, 200.0, 210.0, 190.0, 200.0),
    ];
    let s = series_from(&bars);
    let template = percent(90.0, 110.0, Some(50.0));

    // 可见 [1,3)：首可见 close=100，域取 visible 的 high/low。
    let a = autoscale_price(&s, 1..3, &template, &[]);
    assert_eq!(a.scale.mode, PriceScaleMode::Percent);
    assert_eq!(a.scale.reference_price, Some(100.0));
    assert_eq!(a.scale.min, 95.0);
    assert_eq!(a.scale.max, 210.0);
    assert_eq!(a.warning, None);
    assert_eq!(a.scale.validate(), Ok(()));

    // 可见 [0,3)：首可见 close=50。
    let a = autoscale_price(&s, 0..3, &template, &[]);
    assert_eq!(a.scale.reference_price, Some(50.0));
    assert_eq!(a.scale.min, 45.0);
    assert_eq!(a.scale.max, 210.0);
    assert_eq!(a.scale.validate(), Ok(()));

    // 参照仅用于标签：位置映射与同域 Linear 相同。
    let p = plot();
    let lin = linear(a.scale.min, a.scale.max);
    for price in [a.scale.min, 100.0, 150.0, a.scale.max] {
        assert!((price_to_y(&a.scale, price, p) - price_to_y(&lin, price, p)).abs() < 1e-12);
    }
}

#[test]
fn autoscale_percent_invalid_reference_falls_back_to_linear() {
    // 首可见 close <= 0：Percent -> Linear + PercentReferenceFallback。
    let s = series_from(&[mkbar(0, -5.0, 0.0, -10.0, -5.0)]);
    let template = percent(90.0, 110.0, Some(100.0));
    let a = autoscale_price(&s, 0..1, &template, &[]);
    assert_eq!(a.scale.mode, PriceScaleMode::Linear);
    assert_eq!(a.scale.reference_price, None);
    assert_eq!(a.scale.min, -10.0);
    assert_eq!(a.scale.max, 0.0);
    assert_eq!(a.warning, Some(ScaleWarning::PercentReferenceFallback));
    assert_eq!(a.scale.validate(), Ok(()));

    // 首可见 close 有效，但后续更低于 0 不影响基期（取第一根）。
    let mixed = series_from(&[
        mkbar(0, 100.0, 105.0, 95.0, 100.0),
        mkbar(10, -5.0, 0.0, -10.0, -5.0),
    ]);
    let a = autoscale_price(&mixed, 0..2, &template, &[]);
    assert_eq!(a.scale.mode, PriceScaleMode::Percent);
    assert_eq!(a.scale.reference_price, Some(100.0));
    assert_eq!(a.scale.min, -10.0);
    assert_eq!(a.scale.max, 105.0);
    assert_eq!(a.warning, None);
    assert_eq!(a.scale.validate(), Ok(()));

    // 空序列 + Percent 模板无 reference -> 不能通过校验 -> Linear + warning。
    let empty = Series::new("E", Period::Min1);
    let a = autoscale_price(&empty, 0..0, &percent(90.0, 110.0, None), &[]);
    assert_eq!(a.scale.mode, PriceScaleMode::Linear);
    assert_eq!(a.scale.reference_price, None);
    assert_eq!(a.warning, Some(ScaleWarning::PercentReferenceFallback));
    assert_eq!(a.scale.validate(), Ok(()));
}

#[test]
fn autoscale_single_value_and_degenerate_range_expand() {
    let template = linear(0.0, 1.0);

    let s = series_from(&[mkbar(0, 100.0, 100.0, 100.0, 100.0)]);
    let a = autoscale_price(&s, 0..1, &template, &[]);
    assert_eq!(a.scale.min, 99.0);
    assert_eq!(a.scale.max, 101.0);
    assert_eq!(a.warning, None);
    assert_eq!(a.scale.validate(), Ok(()));

    let zero = series_from(&[mkbar(0, 0.0, 0.0, 0.0, 0.0)]);
    let a = autoscale_price(&zero, 0..1, &template, &[]);
    assert_eq!(a.scale.min, -1.0);
    assert_eq!(a.scale.max, 1.0);
    assert_eq!(a.scale.validate(), Ok(()));

    let neg = series_from(&[mkbar(0, -50.0, -50.0, -50.0, -50.0)]);
    let a = autoscale_price(&neg, 0..1, &template, &[]);
    assert_eq!(a.scale.min, -50.5);
    assert_eq!(a.scale.max, -49.5);
    assert_eq!(a.scale.validate(), Ok(()));

    // 极窄但合法的域：按退化规则展开为约 ±1%（width >= 1.9）。
    let narrow = series_from(&[mkbar(0, 100.0, 100.0 + 1e-15, 100.0, 100.0)]);
    let a = autoscale_price(&narrow, 0..1, &template, &[]);
    assert!(a.scale.min < 100.0);
    assert!(a.scale.max > 100.0);
    assert!(a.scale.max - a.scale.min > 1.9);
    assert_eq!(a.scale.validate(), Ok(()));

    // 非退化域保留真实极值，不做 nice-number。
    let two = series_from(&[
        mkbar(0, 100.0, 101.3, 99.7, 100.0),
        mkbar(10, 100.0, 137.9, 98.2, 130.0),
    ]);
    let a = autoscale_price(&two, 0..2, &template, &[]);
    assert_eq!(a.scale.min, 98.2);
    assert_eq!(a.scale.max, 137.9);
    assert_eq!(a.scale.validate(), Ok(()));

    // extras 也能造成或避免退化；越界与 NaN 被忽略。
    let one = series_from(&[mkbar(0, 100.0, 100.0, 100.0, 100.0)]);
    let a = autoscale_price(&one, 0..1, &template, &[&[f64::NAN], &[f64::INFINITY]]);
    assert_eq!(a.scale.min, 99.0);
    assert_eq!(a.scale.max, 101.0);
    // 只纳入与可见下标对齐的值：下标 0 的 extra 扩展下界到 95；下标 1 在可见区间外被忽略。
    let extra = [95.0, 50.0];
    let a = autoscale_price(&one, 0..1, &template, &[&extra]);
    assert_eq!(a.scale.min, 95.0);
    assert_eq!(a.scale.max, 100.0);
    assert_eq!(a.scale.validate(), Ok(()));
}

#[test]
fn autoscale_maximum_always_returns_valid_scale() {
    let datasets = [
        Vec::new(),
        vec![mkbar(0, 100.0, 105.0, 95.0, 102.0)],
        vec![mkbar(0, 0.0, 0.0, 0.0, 0.0)],
        vec![
            mkbar(0, 0.0, 10.0, -5.0, 5.0),
            mkbar(10, 5.0, 20.0, -20.0, 15.0),
        ],
        vec![
            mkbar(0, 100.0, 110.0, 90.0, 100.0),
            mkbar(10, 200.0, 210.0, 190.0, 200.0),
        ],
    ];
    let templates = [
        linear(0.0, 1.0),
        linear(10.0, 5.0),
        PriceScale {
            top_pad_ratio: -0.5,
            bottom_pad_ratio: 0.9,
            ..linear(0.0, 1.0)
        },
        logscale(1.0, 100.0),
        logscale(-10.0, 10.0),
        percent(90.0, 110.0, Some(100.0)),
        percent(90.0, 110.0, None),
        percent(90.0, 110.0, Some(0.0)),
    ];
    let extras: Vec<f64> = vec![f64::NAN, f64::INFINITY, -1000.0];

    for (di, bars) in datasets.iter().enumerate() {
        let s = series_from(bars);
        for (ti, template) in templates.iter().enumerate() {
            for extra in [&[][..], &extras[..]] {
                for visible in [0..s.len(), 0..0, 1..usize::MAX] {
                    let a = autoscale_price(&s, visible.clone(), template, &[extra]);
                    assert_eq!(
                        a.scale.validate(),
                        Ok(()),
                        "dataset={di} template={ti} visible={visible:?} extra_len={} scale={:?}",
                        extra.len(),
                        a.scale
                    );
                    assert!(a.scale.min.is_finite() && a.scale.max.is_finite());
                    assert!(a.scale.min < a.scale.max);
                }
            }
        }
    }
}
