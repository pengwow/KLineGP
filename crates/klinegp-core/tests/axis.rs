//! P2 core：主图布局、价格/时间轴刻度、UTC 时间标签与 chrome 构建器测试。

use klinegp_core::{
    AXIS_LABEL_FONT_SIZE, Bar, ClipId, Color, DEFAULT_PRICE_AXIS_WIDTH, DEFAULT_TIME_AXIS_HEIGHT,
    Layer, MIN_PRICE_LABEL_SPACING, MIN_TIME_LABEL_SPACING, MainChartLayout,
    PRICE_AXIS_LABEL_INSET, Period, PeriodSpec, PeriodUnit, Point, PriceScale, PriceScaleMode,
    PriceTick, Prim, Rect, SceneBuilder, Series, TIME_LABEL_EDGE_MARGIN, TextAlign, TextBaseline,
    Theme, TimeTick, TimeZoneOffset, Viewport, autoscale_price, build_background, build_candles,
    build_grid, build_price_axis, build_time_axis, clamp_viewport, format_time_label,
    format_time_label_in_zone, index_to_x, price_ticks, price_to_y, time_ticks, x_to_index,
};

const BASE_TS: i64 = 1_704_067_200_000; // 2024-01-01 00:00:00 UTC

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

fn percent(min: f64, max: f64, reference: f64) -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Percent,
        min,
        max,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: Some(reference),
    }
}

fn bar(ts: i64) -> Bar {
    Bar {
        ts,
        open: 100.0,
        high: 101.0,
        low: 99.0,
        close: 100.0,
        volume: 1.0,
    }
}

fn minute_series(count: usize, base_ts: i64) -> Series {
    let bars = (0..count).map(|i| bar(base_ts + i as i64 * 60_000));
    Series::from_closed("AXIS", Period::Min1, bars).expect("valid fixture series")
}

fn is_nice_step(step: f64) -> bool {
    if !step.is_finite() || step <= 0.0 {
        return false;
    }
    let exponent = step.log10().floor();
    let base = 10.0_f64.powi(exponent as i32);
    let fraction = step / base;
    [1.0, 2.0, 5.0, 10.0]
        .iter()
        .any(|nice| (fraction - nice).abs() < 1e-9)
}

fn nice_int_step_ref(raw: f64) -> usize {
    if raw <= 1.0 {
        return 1;
    }
    let exponent = raw.log10().floor();
    let base = 10.0_f64.powi(exponent as i32);
    let fraction = raw / base;
    let nice = if fraction <= 1.0 {
        1.0
    } else if fraction <= 2.0 {
        2.0
    } else if fraction <= 5.0 {
        5.0
    } else {
        10.0
    };
    (nice * base).round() as usize
}

fn decimal_places(label: &str) -> usize {
    let trimmed = label.trim_end_matches('%');
    match trimmed.find('.') {
        Some(pos) => trimmed.len() - pos - 1,
        None => 0,
    }
}

fn kind_rank(prim: &Prim) -> u8 {
    match prim {
        Prim::Quad { .. } => 0,
        Prim::Line { .. } => 1,
        Prim::Polyline { .. } => 2,
        Prim::Text { .. } => 3,
    }
}

fn is_usable_sample_layout() -> MainChartLayout {
    MainChartLayout::from_available(Rect::new(0.0, 0.0, 800.0, 600.0))
}

// ---------------------------------------------------------------- layout

#[test]
fn layout_normal_geometry() {
    assert_eq!(DEFAULT_PRICE_AXIS_WIDTH, 76.0);
    assert_eq!(DEFAULT_TIME_AXIS_HEIGHT, 28.0);

    let available = Rect::new(0.0, 0.0, 800.0, 600.0);
    let layout = MainChartLayout::from_available(available);
    assert_eq!(layout.outer, available);
    assert_eq!(layout.plot, Rect::new(0.0, 0.0, 724.0, 572.0));
    assert_eq!(layout.price_axis, Rect::new(724.0, 0.0, 76.0, 572.0));
    assert_eq!(layout.time_axis, Rect::new(0.0, 572.0, 724.0, 28.0));
    assert!(layout.is_usable());

    // 非零原点：布局整体平移，尺寸不变。
    let available = Rect::new(10.5, 20.25, 1000.0, 700.0);
    let layout = MainChartLayout::from_available(available);
    assert_eq!(layout.outer, available);
    assert_eq!(layout.plot, Rect::new(10.5, 20.25, 924.0, 672.0));
    assert_eq!(layout.price_axis, Rect::new(934.5, 20.25, 76.0, 672.0));
    assert_eq!(layout.time_axis, Rect::new(10.5, 692.25, 924.0, 28.0));
    assert!(layout.is_usable());

    // 轴矩形在 outer 内；plot 右下角留出轴带。
    assert_eq!(layout.plot.right(), layout.price_axis.left());
    assert_eq!(layout.price_axis.right(), layout.outer.right());
    assert_eq!(layout.plot.bottom(), layout.time_axis.top());
    assert_eq!(layout.time_axis.bottom(), layout.outer.bottom());
    assert_eq!(layout.time_axis.left(), layout.outer.left());
    assert_eq!(layout.price_axis.top(), layout.outer.top());

    // 刚好能容纳正尺寸 plot 的极小可用布局。
    let tiny = MainChartLayout::from_available(Rect::new(
        0.0,
        0.0,
        DEFAULT_PRICE_AXIS_WIDTH + 0.01,
        DEFAULT_TIME_AXIS_HEIGHT + 0.01,
    ));
    assert!(tiny.is_usable());
    assert!(tiny.plot.width > 0.0 && tiny.plot.height > 0.0);
    assert_eq!(tiny.price_axis.width, 76.0);
    assert_eq!(tiny.time_axis.height, 28.0);
}

#[test]
fn layout_invalid_or_tiny_is_unusable_without_panic() {
    let invalid_rects = [
        Rect::new(0.0, 0.0, 0.0, 100.0),
        Rect::new(0.0, 0.0, 100.0, 0.0),
        Rect::new(0.0, 0.0, 50.0, 20.0),
        Rect::new(0.0, 0.0, 76.0, 100.0),
        Rect::new(0.0, 0.0, 100.0, 28.0),
        Rect::new(0.0, 0.0, -10.0, 100.0),
        Rect::new(0.0, 0.0, 100.0, -10.0),
        Rect::new(f64::NAN, 0.0, 800.0, 600.0),
        Rect::new(0.0, 0.0, f64::NAN, 600.0),
        Rect::new(0.0, 0.0, 800.0, f64::INFINITY),
        Rect::new(0.0, 0.0, f64::INFINITY, 600.0),
    ];
    for available in invalid_rects {
        let layout = MainChartLayout::from_available(available);
        assert!(!layout.is_usable(), "should be unusable: {available:?}");
        // NaN != NaN，逐位比较以确认 outer 原样保留。
        assert_eq!(layout.outer.x.to_bits(), available.x.to_bits());
        assert_eq!(layout.outer.y.to_bits(), available.y.to_bits());
        assert_eq!(layout.outer.width.to_bits(), available.width.to_bits());
        assert_eq!(layout.outer.height.to_bits(), available.height.to_bits());
        // 有限矩形下不产生负尺寸（可能为 0）。
        if available.width.is_finite() && available.height.is_finite() {
            assert!(layout.plot.width >= 0.0 && layout.plot.height >= 0.0);
            assert!(layout.price_axis.width >= 0.0 && layout.price_axis.height >= 0.0);
            assert!(layout.time_axis.width >= 0.0 && layout.time_axis.height >= 0.0);
        }
    }

    // is_usable 的逐项条件：outer/plot 有效 + 轴矩形有限且非负。
    let base = is_usable_sample_layout();
    let mut m = base;
    m.price_axis.width = -1.0;
    assert!(!m.is_usable());
    let mut m = base;
    m.time_axis.height = -0.25;
    assert!(!m.is_usable());
    let mut m = base;
    m.price_axis.x = f64::NAN;
    assert!(!m.is_usable());
    let mut m = base;
    m.time_axis.y = f64::INFINITY;
    assert!(!m.is_usable());
    let mut m = base;
    m.outer.width = 0.0;
    assert!(!m.is_usable());
    let mut m = base;
    m.plot.height = 0.0;
    assert!(!m.is_usable());
    // 轴矩形为 0 尺寸但不是负数：outer/plot 仍有效 => 按定义为 usable。
    let mut m = base;
    m.price_axis.width = 0.0;
    m.time_axis.height = 0.0;
    assert!(m.is_usable());
}

// ---------------------------------------------------------------- price ticks

#[test]
fn price_ticks_linear_exact() {
    let plot = Rect::new(0.0, 0.0, 400.0, 300.0);
    let scale = linear(0.0, 100.0);
    let ticks = price_ticks(&scale, plot, MIN_PRICE_LABEL_SPACING);
    assert_eq!(ticks.len(), 3, "ticks: {ticks:?}");
    // 按 y 升序（价格高在上）。
    let values: Vec<f64> = ticks.iter().map(|t| t.value).collect();
    assert_eq!(values, vec![100.0, 50.0, 0.0]);
    let labels: Vec<&str> = ticks.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, vec!["100", "50", "0"]);
    let expected_y = [24.0, 150.0, 276.0];
    for (tick, expected_y) in ticks.iter().zip(expected_y) {
        assert!((tick.y - expected_y).abs() < 1e-9, "tick {tick:?}");
        assert!((tick.y - price_to_y(&scale, tick.value, plot)).abs() < 1e-9);
        assert!(tick.y >= plot.top() && tick.y <= plot.bottom());
        assert!(tick.value >= scale.min && tick.value <= scale.max);
    }
    for w in ticks.windows(2) {
        assert!(w[1].y - w[0].y >= MIN_PRICE_LABEL_SPACING - 1e-9);
    }

    // 默认 pad=.08 时域端点位于 inner_top/inner_bottom，仍严格在 plot 内。
    assert!(
        ticks
            .iter()
            .all(|t| t.y > plot.top() && t.y < plot.bottom())
    );
}

#[test]
fn price_ticks_linear_fixed_decimals_and_global_multiples() {
    let plot = Rect::new(0.0, 0.0, 400.0, 300.0);

    // span=0.6 => raw=0.2 => nice step=0.2；候选为全局 0.2 的倍数。
    let s1 = linear(0.9, 1.5);
    let t1 = price_ticks(&s1, plot, 70.0);
    let values1: Vec<f64> = t1.iter().map(|t| t.value).collect();
    assert_eq!(values1.len(), 3);
    assert!((values1[0] - 1.4).abs() < 1e-12);
    assert!((values1[1] - 1.2).abs() < 1e-12);
    assert!((values1[2] - 1.0).abs() < 1e-12);
    let labels1: Vec<&str> = t1.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels1, vec!["1.4", "1.2", "1.0"]);
    for tick in &t1 {
        assert_eq!(decimal_places(&tick.label), 1);
        let k = tick.value / 0.2;
        assert!(
            (k - k.round()).abs() < 1e-9,
            "value {} not multiple of .2",
            tick.value
        );
    }
    assert!(is_nice_step(0.2));

    // 同一全局网格（step=0.2），仅可见价格域不同：仍落在 0.2 的全局倍数上。
    let s2 = linear(1.05, 1.45);
    let t2 = price_ticks(&s2, plot, 70.0);
    let values2: Vec<f64> = t2.iter().map(|t| t.value).collect();
    assert_eq!(values2.len(), 2);
    assert!((values2[0] - 1.4).abs() < 1e-12);
    assert!((values2[1] - 1.2).abs() < 1e-12);
    for tick in &t2 {
        assert_eq!(decimal_places(&tick.label), 1);
        let k = tick.value / 0.2;
        assert!((k - k.round()).abs() < 1e-9);
    }

    // 负价格域：-10, 0, 10 全局倍数，0 位小数。
    let s3 = linear(-10.0, 10.0);
    let t3 = price_ticks(&s3, plot, 70.0);
    let values3: Vec<f64> = t3.iter().map(|t| t.value).collect();
    assert_eq!(values3, vec![10.0, 0.0, -10.0]);
    let labels3: Vec<&str> = t3.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels3, vec!["10", "0", "-10"]);
    assert!(t3.iter().all(|t| decimal_places(&t.label) == 0));
}

#[test]
fn price_ticks_log_uses_real_prices_and_mapping_step() {
    let plot = Rect::new(0.0, 0.0, 400.0, 300.0);
    let scale = logscale(10.0, 1000.0);
    let ticks = price_ticks(&scale, plot, 70.0);
    // ln 域 step=2；候选 e^4 与 e^6。
    assert_eq!(ticks.len(), 2, "ticks: {ticks:?}");
    assert!((ticks[0].value - 6.0_f64.exp()).abs() < 1e-6);
    assert!((ticks[1].value - 4.0_f64.exp()).abs() < 1e-6);
    let step = (ticks[0].value.ln() - ticks[1].value.ln()).abs();
    assert!(is_nice_step(step), "ln step {step} should be nice");
    assert!((step - 2.0).abs() < 1e-9);
    for tick in &ticks {
        assert!(tick.value > 0.0 && tick.value >= scale.min && tick.value <= scale.max);
        assert!((tick.y - price_to_y(&scale, tick.value, plot)).abs() < 1e-9);
        assert!(tick.y > plot.top() && tick.y < plot.bottom());
        assert!(!tick.label.contains('%'));
        let k = tick.value.ln() / step;
        assert!((k - k.round()).abs() < 1e-9);
    }
    let decimals = decimal_places(&ticks[0].label);
    assert!(ticks.iter().all(|t| decimal_places(&t.label) == decimals));
    assert!(ticks.windows(2).all(|w| w[1].y - w[0].y >= 70.0 - 1e-9));

    // 不同高度/域：ln step=.5，标签固定 1 位小数并用实际价格。
    let plot2 = Rect::new(0.0, 0.0, 400.0, 480.0);
    let small = logscale(1.0, 10.0);
    let ticks2 = price_ticks(&small, plot2, 70.0);
    assert_eq!(ticks2.len(), 5, "ticks2: {ticks2:?}");
    // y 升序 => 价格从高到低 => ln 域 k 从 2 到 0。
    let expected_ln = [2.0_f64, 1.5, 1.0, 0.5, 0.0];
    for (tick, ln_expected) in ticks2.iter().zip(expected_ln) {
        let expected_value = ln_expected.exp();
        assert!(
            (tick.value - expected_value).abs() < 1e-9,
            "tick {tick:?} expected {expected_value}"
        );
        let ln_value = tick.value.ln();
        let k = ln_value / 0.5;
        assert!((k - k.round()).abs() < 1e-9, "tick {tick:?}");
        assert!(tick.value >= 1.0 && tick.value <= 10.0);
    }
    let labels2: Vec<&str> = ticks2.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels2, vec!["7.4", "4.5", "2.7", "1.6", "1.0"]);
    assert!(ticks2.windows(2).all(|w| w[1].y - w[0].y >= 70.0 - 1e-9));
}

#[test]
fn price_ticks_percent_labels_relative_to_reference() {
    let plot = Rect::new(0.0, 0.0, 400.0, 300.0);

    let scale = percent(90.0, 110.0, 100.0);
    let ticks = price_ticks(&scale, plot, 70.0);
    let values: Vec<f64> = ticks.iter().map(|t| t.value).collect();
    let expected_values = vec![110.0, 100.0, 90.0];
    assert_eq!(values.len(), expected_values.len());
    for (v, e) in values.iter().zip(&expected_values) {
        assert!((v - e).abs() < 1e-9, "{v} vs {e}");
    }
    let labels: Vec<&str> = ticks.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, vec!["10%", "0%", "-10%"]);
    for tick in &ticks {
        assert!(tick.label.ends_with('%'));
        assert_eq!(decimal_places(&tick.label), 0);
        assert!((tick.y - price_to_y(&scale, tick.value, plot)).abs() < 1e-9);
        assert!(tick.value >= scale.min && tick.value <= scale.max);
    }
    assert!(ticks.windows(2).all(|w| w[1].y - w[0].y >= 70.0 - 1e-9));

    // 基期非 100：标签按 (price/reference - 1)*100 显示百分比。
    let scale2 = percent(52.5, 57.5, 50.0);
    let ticks2 = price_ticks(&scale2, plot, 70.0);
    let labels2: Vec<&str> = ticks2.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels2, vec!["15%", "10%", "5%"]);
    let values2: Vec<f64> = ticks2.iter().map(|t| t.value).collect();
    let expected2 = vec![57.5, 55.0, 52.5];
    for (v, e) in values2.iter().zip(&expected2) {
        assert!((v - e).abs() < 1e-9, "{v} vs {e}");
    }

    // 负百分比域。
    let scale3 = percent(40.0, 50.0, 100.0);
    let ticks3 = price_ticks(&scale3, plot, 70.0);
    let labels3: Vec<&str> = ticks3.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels3, vec!["-50%", "-55%", "-60%"]);
    let values3: Vec<f64> = ticks3.iter().map(|t| t.value).collect();
    let expected3 = vec![50.0, 45.0, 40.0];
    for (v, e) in values3.iter().zip(&expected3) {
        assert!((v - e).abs() < 1e-9, "{v} vs {e}");
    }
    assert!(ticks3.iter().all(|t| t.label.ends_with('%')));
}

#[test]
fn price_ticks_invalid_inputs_return_empty() {
    let plot = Rect::new(0.0, 0.0, 400.0, 300.0);
    let bad_scales = [
        linear(f64::NAN, 100.0),
        linear(0.0, f64::INFINITY),
        linear(1.0, 1.0),
        linear(2.0, 1.0),
        PriceScale {
            top_pad_ratio: -0.1,
            ..linear(0.0, 100.0)
        },
        PriceScale {
            top_pad_ratio: 0.6,
            bottom_pad_ratio: 0.6,
            ..linear(0.0, 100.0)
        },
        logscale(0.0, 100.0),
        logscale(-10.0, 100.0),
        PriceScale {
            reference_price: None,
            ..percent(90.0, 110.0, 100.0)
        },
        PriceScale {
            reference_price: Some(0.0),
            ..percent(90.0, 110.0, 100.0)
        },
    ];
    for scale in &bad_scales {
        assert!(price_ticks(scale, plot, 70.0).is_empty(), "{scale:?}");
    }

    let valid = linear(0.0, 100.0);
    let bad_plots = [
        Rect::new(0.0, 0.0, 0.0, 300.0),
        Rect::new(0.0, 0.0, 400.0, 0.0),
        Rect::new(0.0, 0.0, -1.0, 300.0),
        Rect::new(f64::NAN, 0.0, 400.0, 300.0),
        Rect::new(0.0, 0.0, 400.0, f64::INFINITY),
    ];
    for bad_plot in bad_plots {
        assert!(price_ticks(&valid, bad_plot, 70.0).is_empty());
    }
    for bad_spacing in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(price_ticks(&valid, plot, bad_spacing).is_empty());
    }

    // 内高不足以容纳一个最小间距：无刻度、不 panic。
    let tiny_plot = Rect::new(0.0, 0.0, 400.0, 50.0);
    assert!(price_ticks(&valid, tiny_plot, MIN_PRICE_LABEL_SPACING).is_empty());
}

#[test]
fn price_ticks_properties_across_modes_and_spacings() {
    let plot = Rect::new(15.0, 25.0, 500.0, 320.0);
    let scales = [
        linear(0.0, 100.0),
        linear(-50.0, 250.0),
        linear(1000.0, 1000.5),
        logscale(1.0, 10000.0),
        logscale(0.001, 0.1),
        percent(80.0, 120.0, 100.0),
        percent(40.0, 60.0, 50.0),
    ];
    for spacing in [40.0, 70.0, 110.0, 150.0] {
        for scale in &scales {
            let ticks = price_ticks(scale, plot, spacing);
            assert!(!ticks.is_empty(), "scale={scale:?} spacing={spacing}");
            let decimals = decimal_places(&ticks[0].label);
            for tick in &ticks {
                assert!(tick.value.is_finite());
                assert!(tick.value >= scale.min && tick.value <= scale.max);
                assert!(tick.y.is_finite());
                assert!(
                    tick.y > plot.top() && tick.y < plot.bottom(),
                    "tick {tick:?} outside strict plot bounds for {scale:?}"
                );
                assert!((tick.y - price_to_y(scale, tick.value, plot)).abs() < 1e-9);
                assert_eq!(
                    decimal_places(&tick.label),
                    decimals,
                    "label {}",
                    tick.label
                );
                if scale.mode == PriceScaleMode::Percent {
                    assert!(tick.label.ends_with('%'));
                } else {
                    assert!(!tick.label.ends_with('%'));
                }
            }
            for w in ticks.windows(2) {
                assert!(w[0].y <= w[1].y);
                assert!(
                    w[1].y - w[0].y >= spacing - 1e-9,
                    "scale={scale:?} spacing={spacing} ticks={ticks:?}"
                );
            }
            if scale.mode == PriceScaleMode::Linear && ticks.len() >= 2 {
                let step = (ticks[0].value - ticks[1].value).abs();
                assert!(is_nice_step(step), "linear step {step} not nice");
                for tick in &ticks {
                    let k = tick.value / step;
                    assert!(
                        (k - k.round()).abs() < 1e-7,
                        "value {} off global grid {step}",
                        tick.value
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------- time ticks

#[test]
fn time_ticks_basic_global_multiples_and_bounds() {
    let series = minute_series(1000, BASE_TS);
    let plot = Rect::new(0.0, 0.0, 800.0, 300.0);
    let vp = Viewport {
        right: 150.0,
        bar_width: 8.0,
        right_padding_ratio: 0.08,
    };
    let ticks = time_ticks(&series, &vp, plot, MIN_TIME_LABEL_SPACING);
    let indices: Vec<usize> = ticks.iter().map(|t| t.index).collect();
    assert_eq!(indices, vec![60, 70, 80, 90, 100, 110, 120, 130, 140]);
    for tick in &ticks {
        assert_eq!(tick.index % 10, 0, "global multiple of step 10");
        let x = index_to_x(&vp, tick.index as f64, plot);
        assert!((tick.x - x).abs() < 1e-12);
        assert!(tick.x >= plot.left() + TIME_LABEL_EDGE_MARGIN);
        assert!(tick.x <= plot.right() - TIME_LABEL_EDGE_MARGIN);
        assert!(tick.x >= plot.left() && tick.x <= plot.right());
        let expected = format_time_label(
            series.get(tick.index).expect("tick index in series").ts,
            series.period(),
        );
        assert_eq!(tick.label, expected);
    }
    assert_eq!(ticks[0].label, "01:00");
    assert_eq!(ticks[4].label, "01:40");
    assert_eq!(ticks[8].label, "02:20");
    for w in ticks.windows(2) {
        assert_eq!(w[1].index - w[0].index, 10);
        assert!((w[1].x - w[0].x) >= MIN_TIME_LABEL_SPACING - 1e-9);
        assert!(w[0].x < w[1].x);
    }
}

#[test]
fn time_ticks_panning_keeps_step_and_global_anchors() {
    let series = minute_series(2000, BASE_TS);
    let plot = Rect::new(10.0, 5.0, 800.0, 300.0);
    let bw = 8.0;
    let spacing = 80.0;
    let expected_step = nice_int_step_ref(spacing / bw);
    assert_eq!(expected_step, 10);

    let mut sets: Vec<Vec<usize>> = Vec::new();
    for &right in &[150.0, 150.37, 152.6, 400.0, 800.0, 1234.5] {
        let vp = Viewport {
            right,
            bar_width: bw,
            right_padding_ratio: 0.08,
        };
        let ticks = time_ticks(&series, &vp, plot, spacing);
        assert!(!ticks.is_empty(), "right={right}");
        let indices: Vec<usize> = ticks.iter().map(|t| t.index).collect();
        assert!(indices.windows(2).all(|w| w[1] - w[0] == expected_step));
        assert!(indices.iter().all(|idx| idx % expected_step == 0));
        for tick in &ticks {
            let x = index_to_x(&vp, tick.index as f64, plot);
            assert!((tick.x - x).abs() < 1e-12);
            assert!(tick.x >= plot.left() + TIME_LABEL_EDGE_MARGIN - 1e-9);
            assert!(tick.x <= plot.right() - TIME_LABEL_EDGE_MARGIN + 1e-9);
        }
        // 全局锚点：相同 index 的标签文本一致（仅位置随视口平移）。
        for tick in &ticks {
            let bar = series.get(tick.index).expect("index in series");
            assert_eq!(tick.label, format_time_label(bar.ts, Period::Min1));
        }
        sets.push(indices);
    }
    // 平移后可见的全局锚点应直接来自同一组全局倍数。
    for set in &sets {
        for idx in set {
            assert!(idx % expected_step == 0);
        }
    }
    // 前 5 个视口有重叠锚点：同一 index 的 x 随 right 线性平移同样的量。
    let vp_a = Viewport {
        right: 150.0,
        bar_width: bw,
        right_padding_ratio: 0.08,
    };
    let vp_b = Viewport {
        right: 152.6,
        bar_width: bw,
        right_padding_ratio: 0.08,
    };
    let ta = time_ticks(&series, &vp_a, plot, spacing);
    let tb = time_ticks(&series, &vp_b, plot, spacing);
    let common: Vec<usize> = ta
        .iter()
        .map(|t| t.index)
        .filter(|idx| tb.iter().any(|t| t.index == *idx))
        .collect();
    assert!(!common.is_empty());
    for idx in common {
        let xa = ta.iter().find(|t| t.index == idx).expect("tick").x;
        let xb = tb.iter().find(|t| t.index == idx).expect("tick").x;
        assert!((xb - xa - (-(152.6 - 150.0) * bw)).abs() < 1e-9);
    }
}

#[test]
fn time_ticks_zoom_sweep_spacing_and_step() {
    let series = minute_series(5000, BASE_TS);
    let plot = Rect::new(0.0, 0.0, 860.0, 500.0);
    let spacing = MIN_TIME_LABEL_SPACING;
    for bw in [
        40.0, 20.0, 8.0, 5.0, 4.0, 2.0, 1.5, 1.0, 0.6, 0.5, 0.3, 0.2, 0.1,
    ] {
        let vp = clamp_viewport(
            Viewport {
                right: f64::NAN,
                bar_width: bw,
                right_padding_ratio: 0.08,
            },
            series.len(),
            plot.width,
        );
        let ticks = time_ticks(&series, &vp, plot, spacing);
        assert!(!ticks.is_empty(), "bw={bw}");
        let expected_step = nice_int_step_ref(spacing / bw);
        for tick in &ticks {
            assert_eq!(tick.index % expected_step, 0, "bw={bw} idx={}", tick.index);
            assert!(tick.x >= plot.left() + TIME_LABEL_EDGE_MARGIN);
            assert!(tick.x <= plot.right() - TIME_LABEL_EDGE_MARGIN);
        }
        for w in ticks.windows(2) {
            assert!(w[0].index < w[1].index);
            assert_eq!(w[1].index - w[0].index, expected_step, "bw={bw}");
            assert!(
                w[1].x - w[0].x >= spacing - 1e-9,
                "bw={bw} expected_step={expected_step} gap={}",
                w[1].x - w[0].x
            );
        }
    }
}

#[test]
fn time_ticks_invalid_inputs_and_period_labels() {
    let plot = Rect::new(0.0, 0.0, 600.0, 300.0);
    let vp = Viewport {
        right: 50.0,
        bar_width: 10.0,
        right_padding_ratio: 0.08,
    };
    let series = minute_series(100, BASE_TS);

    // 空序列。
    let empty = Series::new("EMPTY", Period::Min1);
    assert!(time_ticks(&empty, &vp, plot, 80.0).is_empty());

    // 非法 plot / viewport / min_spacing。
    let bad_plots = [
        Rect::new(0.0, 0.0, 0.0, 300.0),
        Rect::new(0.0, 0.0, 600.0, 0.0),
        Rect::new(0.0, 0.0, -1.0, 300.0),
        Rect::new(f64::NAN, 0.0, 600.0, 300.0),
        Rect::new(0.0, 0.0, 600.0, f64::INFINITY),
    ];
    for bad_plot in bad_plots {
        assert!(time_ticks(&series, &vp, bad_plot, 80.0).is_empty());
    }
    for bw in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let bad_vp = Viewport {
            right: 50.0,
            bar_width: bw,
            right_padding_ratio: 0.08,
        };
        assert!(time_ticks(&series, &bad_vp, plot, 80.0).is_empty());
    }
    for right in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let bad_vp = Viewport {
            right,
            bar_width: 10.0,
            right_padding_ratio: 0.08,
        };
        assert!(time_ticks(&series, &bad_vp, plot, 80.0).is_empty());
    }
    for bad_spacing in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(time_ticks(&series, &vp, plot, bad_spacing).is_empty());
    }
    // 左右 margin 无法同时容纳两端的窄 plot：无标签。
    let narrow = Rect::new(0.0, 0.0, 60.0, 300.0);
    assert!(time_ticks(&series, &vp, narrow, 80.0).is_empty());

    // 各 period 的格式；标签与 format_time_label 一致且形态固定。
    let cases = [
        (Period::Hour4, 14_400_000_i64, 5usize, ':'),
        (Period::Day1, 86_400_000, 5, '-'),
        (Period::Week1, 7 * 86_400_000, 7, '-'),
        (Period::Month1, 30 * 86_400_000, 7, '-'),
    ];
    for (period, step_ms, len, sep) in cases {
        let bars = (0..100).map(|i| bar(BASE_TS + i as i64 * step_ms));
        let s = Series::from_closed("PERIOD", period, bars).expect("valid period series");
        let ticks = time_ticks(&s, &vp, plot, 80.0);
        assert!(!ticks.is_empty(), "period={period:?}");
        for tick in &ticks {
            let expected =
                format_time_label(s.get(tick.index).expect("index in series").ts, period);
            assert_eq!(tick.label, expected, "period={period:?}");
            assert_eq!(
                tick.label.len(),
                len,
                "period={period:?} label={}",
                tick.label
            );
            assert_eq!(tick.label.as_bytes()[sep_index(period)], sep as u8);
            assert!(
                tick.label
                    .bytes()
                    .enumerate()
                    .all(|(i, b)| { i == sep_index(period) || b.is_ascii_digit() })
            );
        }
        // 步长为 10，索引全局倍数。
        assert!(ticks.iter().all(|t| t.index % 10 == 0));
    }
}

fn sep_index(period: Period) -> usize {
    match period {
        Period::Min1
        | Period::Min5
        | Period::Min15
        | Period::Min30
        | Period::Hour1
        | Period::Hour4
        | Period::Day1
        | Period::Second1
        | Period::Second5
        | Period::Second15
        | Period::Second30 => 2,
        Period::Week1 | Period::Month1 | Period::Year1 => 4,
        Period::Custom(spec) => match spec.unit {
            PeriodUnit::Week | PeriodUnit::Month | PeriodUnit::Year => 4,
            PeriodUnit::Second | PeriodUnit::Minute | PeriodUnit::Hour | PeriodUnit::Day => 2,
        },
        _ => 2,
    }
}

#[test]
fn period_extended_time_labels() {
    let ts = 1_704_067_215_000;
    assert_eq!(format_time_label(ts, Period::Second5), "00:00:15");
    assert_eq!(format_time_label(ts, Period::Year1), "2024");
    assert_eq!(
        format_time_label(
            ts,
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Year,
                span: 2,
            })
        ),
        "2024"
    );
    assert_eq!(format_time_label(-2_208_988_800_000, Period::Year1), "1900");
    let custom_day = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Day,
        span: 10,
    });
    assert_eq!(format_time_label(ts, custom_day), "01-01");
    let custom_week = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Week,
        span: 2,
    });
    assert_eq!(format_time_label(ts, custom_week), "2024-01");
    let custom_second = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Second,
        span: 5,
    });
    assert_eq!(format_time_label(ts, custom_second), "00:00:15");
    let tz = TimeZoneOffset::new(480).expect("UTC+8 offset");
    assert_eq!(
        format_time_label_in_zone(ts, Period::Second5, tz),
        "08:00:15"
    );
    assert_eq!(format_time_label_in_zone(ts, custom_second, tz), "08:00:15");
}

#[test]
fn format_time_label_utc_periods_and_negative_timestamps() {
    // 1970 epoch。
    assert_eq!(format_time_label(0, Period::Min1), "00:00");
    assert_eq!(format_time_label(0, Period::Hour1), "00:00");
    assert_eq!(format_time_label(0, Period::Hour4), "00:00");
    assert_eq!(format_time_label(0, Period::Day1), "01-01");
    assert_eq!(format_time_label(0, Period::Week1), "1970-01");
    assert_eq!(format_time_label(0, Period::Month1), "1970-01");

    // 2024-01-01 00:00 UTC。
    assert_eq!(format_time_label(BASE_TS, Period::Min1), "00:00");
    assert_eq!(format_time_label(BASE_TS, Period::Day1), "01-01");
    assert_eq!(format_time_label(BASE_TS, Period::Week1), "2024-01");
    assert_eq!(format_time_label(BASE_TS, Period::Month1), "2024-01");

    // 13:05:59 取 HH:mm（分钟截断）。
    let ts = BASE_TS + (13 * 3600 + 5 * 60 + 59) * 1000;
    assert_eq!(format_time_label(ts, Period::Min1), "13:05");
    assert_eq!(format_time_label(ts, Period::Min5), "13:05");
    assert_eq!(format_time_label(ts, Period::Hour1), "13:05");
    assert_eq!(format_time_label(ts, Period::Hour4), "13:05");
    assert_eq!(format_time_label(ts, Period::Day1), "01-01");

    // 闰年 2024-02-29 12:34 UTC。
    assert_eq!(format_time_label(1_709_210_040_000, Period::Min15), "12:34");
    assert_eq!(format_time_label(1_709_210_040_000, Period::Day1), "02-29");
    assert_eq!(
        format_time_label(1_709_210_040_000, Period::Month1),
        "2024-02"
    );
    // 闰年 2000-02-29。
    assert_eq!(format_time_label(951_782_400_000, Period::Day1), "02-29");
    assert_eq!(
        format_time_label(951_782_400_000, Period::Month1),
        "2000-02"
    );
    // 非闰年 2023-03-01。
    assert_eq!(format_time_label(1_677_628_800_000, Period::Day1), "03-01");
    assert_eq!(
        format_time_label(1_677_628_800_000, Period::Week1),
        "2023-03"
    );
    // 年末。
    assert_eq!(format_time_label(1_735_689_540_000, Period::Min1), "23:59");
    assert_eq!(format_time_label(1_735_689_540_000, Period::Day1), "12-31");
    assert_eq!(
        format_time_label(1_735_689_540_000, Period::Month1),
        "2024-12"
    );

    // 负时间戳：-1ms = 1969-12-31 23:59:59 UTC；-1 天整。
    assert_eq!(format_time_label(-1_000, Period::Min1), "23:59");
    assert_eq!(format_time_label(-1, Period::Min1), "23:59");
    assert_eq!(format_time_label(-1, Period::Day1), "12-31");
    assert_eq!(format_time_label(-1, Period::Week1), "1969-12");
    assert_eq!(format_time_label(-86_400_000, Period::Min1), "00:00");
    assert_eq!(format_time_label(-86_400_000, Period::Day1), "12-31");
    assert_eq!(format_time_label(-86_400_000, Period::Month1), "1969-12");
    // 1900-01-01 00:00 UTC。
    assert_eq!(format_time_label(-2_208_988_800_000, Period::Day1), "01-01");
    assert_eq!(
        format_time_label(-2_208_988_800_000, Period::Month1),
        "1900-01"
    );
    assert_eq!(format_time_label(-2_208_988_800_000, Period::Min1), "00:00");
}

// ---------------------------------------------------------------- chrome

fn sample_ticks() -> (Vec<PriceTick>, Vec<TimeTick>) {
    let layout = is_usable_sample_layout();
    let p = layout.plot;
    let price = vec![
        PriceTick {
            value: 110.0,
            y: p.top() + 40.0,
            label: "110".into(),
        },
        PriceTick {
            value: 100.0,
            y: p.top() + 140.0,
            label: "100".into(),
        },
        PriceTick {
            value: 90.0,
            y: p.top() + 240.0,
            label: "90".into(),
        },
    ];
    let time = vec![
        TimeTick {
            index: 0,
            x: p.left() + 60.0,
            label: "00:00".into(),
        },
        TimeTick {
            index: 10,
            x: p.left() + 260.0,
            label: "00:10".into(),
        },
    ];
    (price, time)
}

fn expect_line(prim: &Prim) -> (Point, Point, f64, Color, Option<klinegp_core::Dash>) {
    match prim {
        Prim::Line {
            from,
            to,
            width,
            color,
            dash,
        } => (*from, *to, *width, *color, *dash),
        other => panic!("expected Line, got {other:?}"),
    }
}

fn expect_quad(prim: &Prim) -> (Rect, Color, f64) {
    match prim {
        Prim::Quad {
            rect,
            color,
            corner_radius,
        } => (*rect, *color, *corner_radius),
        other => panic!("expected Quad, got {other:?}"),
    }
}

fn expect_text(prim: &Prim) -> (Point, String, f64, Color, TextAlign, TextBaseline) {
    match prim {
        Prim::Text {
            pos,
            text,
            size,
            color,
            align,
            baseline,
        } => (*pos, text.to_string(), *size, *color, *align, *baseline),
        other => panic!("expected Text, got {other:?}"),
    }
}

#[test]
fn chrome_pipeline_geometry_order_and_clip() {
    let layout = MainChartLayout::from_available(Rect::new(0.0, 0.0, 800.0, 600.0));
    assert!(layout.is_usable());
    let theme = Theme::dark();
    let (price, time) = sample_ticks();
    let mut builder = SceneBuilder::new();

    assert_eq!(build_background(&mut builder, &layout, &theme), 1);
    assert_eq!(builder.len(), 1);
    assert_eq!(build_grid(&mut builder, &layout, &price, &time, &theme), 5);
    assert_eq!(builder.len(), 6);
    // build_grid 已登记 plot 的 clip；同 rect 去重复用 id 0。
    assert_eq!(builder.clip(layout.plot), ClipId(0));
    assert_eq!(build_price_axis(&mut builder, &layout, &price, &theme), 4);
    assert_eq!(build_time_axis(&mut builder, &layout, &time, &theme), 3);
    assert_eq!(builder.len(), 13);

    let scene = builder.finish();
    assert_eq!(scene.clips, vec![layout.plot]);
    assert_eq!(scene.clip_rect(ClipId(0)), Some(layout.plot));
    assert_eq!(scene.clip_rect(ClipId(1)), None);
    assert_eq!(scene.prims.len(), 13);

    // 整体顺序：Background -> Grid -> Axis；同层按 kind_rank 非降。
    for w in scene.prims.windows(2) {
        let a = (w[0].layer, kind_rank(&w[0].prim));
        let b = (w[1].layer, kind_rank(&w[1].prim));
        assert!(a <= b, "order {a:?} > {b:?}");
    }
    let layers: Vec<Layer> = scene.prims.iter().map(|p| p.layer).collect();
    assert_eq!(layers[0], Layer::Background);
    assert!(layers[1..6].iter().all(|l| *l == Layer::Grid));
    assert!(layers[6..].iter().all(|l| *l == Layer::Axis));

    // Background：outer 的 Quad，theme.bg，无 clip。
    let bg = &scene.prims[0];
    assert_eq!(bg.layer, Layer::Background);
    assert_eq!(bg.clip, None);
    let (rect, color, corner) = expect_quad(&bg.prim);
    assert_eq!(rect, layout.outer);
    assert_eq!(color, theme.bg);
    assert_eq!(corner, 0.0);

    let p = layout.plot;
    // Grid：3 条横线（价格）随后 2 条竖线（时间），全部 theme.grid / clip 0。
    for (i, tick) in price.iter().enumerate() {
        let sp = &scene.prims[1 + i];
        assert_eq!(sp.layer, Layer::Grid);
        assert_eq!(sp.clip, Some(ClipId(0)));
        let (from, to, width, color, dash) = expect_line(&sp.prim);
        assert_eq!(
            from,
            Point {
                x: p.left(),
                y: tick.y
            }
        );
        assert_eq!(
            to,
            Point {
                x: p.right(),
                y: tick.y
            }
        );
        assert_eq!(width, 1.0);
        assert_eq!(color, theme.grid);
        assert_eq!(dash, None);
    }
    for (i, tick) in time.iter().enumerate() {
        let sp = &scene.prims[1 + price.len() + i];
        assert_eq!(sp.layer, Layer::Grid);
        assert_eq!(sp.clip, Some(ClipId(0)));
        let (from, to, width, color, dash) = expect_line(&sp.prim);
        assert_eq!(
            from,
            Point {
                x: tick.x,
                y: p.top()
            }
        );
        assert_eq!(
            to,
            Point {
                x: tick.x,
                y: p.bottom()
            }
        );
        assert_eq!(width, 1.0);
        assert_eq!(color, theme.grid);
        assert_eq!(dash, None);
    }

    // Axis Lines：先右侧价格分隔线，再底部时间分隔线。
    let axis_start = 6usize;
    let price_sep = &scene.prims[axis_start];
    assert_eq!(price_sep.layer, Layer::Axis);
    assert_eq!(price_sep.clip, None);
    let (from, to, width, color, dash) = expect_line(&price_sep.prim);
    assert_eq!(
        from,
        Point {
            x: p.right(),
            y: p.top()
        }
    );
    assert_eq!(
        to,
        Point {
            x: p.right(),
            y: p.bottom()
        }
    );
    assert_eq!(width, 1.0);
    assert_eq!(color, theme.axis_line);
    assert_eq!(dash, None);

    let time_sep = &scene.prims[axis_start + 1];
    assert_eq!(time_sep.layer, Layer::Axis);
    assert_eq!(time_sep.clip, None);
    let (from, to, width, color, dash) = expect_line(&time_sep.prim);
    assert_eq!(
        from,
        Point {
            x: p.left(),
            y: p.bottom()
        }
    );
    assert_eq!(
        to,
        Point {
            x: p.right(),
            y: p.bottom()
        }
    );
    assert_eq!(width, 1.0);
    assert_eq!(color, theme.axis_line);
    assert_eq!(dash, None);

    // 价格轴 Texts：pos=(plot.right()+inset, tick.y)，Left/Middle，size 12，axis_text，无 clip。
    for (i, tick) in price.iter().enumerate() {
        let sp = &scene.prims[axis_start + 2 + i];
        assert_eq!(sp.layer, Layer::Axis);
        assert_eq!(sp.clip, None);
        let (pos, text, size, color, align, baseline) = expect_text(&sp.prim);
        assert_eq!(
            pos,
            Point {
                x: p.right() + PRICE_AXIS_LABEL_INSET,
                y: tick.y
            }
        );
        assert_eq!(text, tick.label);
        assert_eq!(size, AXIS_LABEL_FONT_SIZE);
        assert_eq!(size, 12.0);
        assert_eq!(color, theme.axis_text);
        assert_eq!(align, TextAlign::Left);
        assert_eq!(baseline, TextBaseline::Middle);
    }
    // 时间轴 Texts：pos=(tick.x, plot.bottom()+time_axis.height/2)，Center/Middle。
    let time_text_start = axis_start + 2 + price.len();
    let expected_text_y = p.bottom() + layout.time_axis.height / 2.0;
    for (i, tick) in time.iter().enumerate() {
        let sp = &scene.prims[time_text_start + i];
        assert_eq!(sp.layer, Layer::Axis);
        assert_eq!(sp.clip, None);
        let (pos, text, size, color, align, baseline) = expect_text(&sp.prim);
        assert_eq!(
            pos,
            Point {
                x: tick.x,
                y: expected_text_y
            }
        );
        assert_eq!(text, tick.label);
        assert_eq!(size, AXIS_LABEL_FONT_SIZE);
        assert_eq!(color, theme.axis_text);
        assert_eq!(align, TextAlign::Center);
        assert_eq!(baseline, TextBaseline::Middle);
    }

    // 空 ticks：grid 仍登记 plot clip 但返回 0。
    let mut empty_builder = SceneBuilder::new();
    assert_eq!(build_grid(&mut empty_builder, &layout, &[], &[], &theme), 0);
    assert_eq!(empty_builder.clip(layout.plot), ClipId(0));
    let empty_scene = empty_builder.finish();
    assert_eq!(empty_scene.clips, vec![layout.plot]);
    assert!(empty_scene.prims.is_empty());
}

#[test]
fn chrome_only_uses_theme_colors() {
    let layout = MainChartLayout::from_available(Rect::new(0.0, 0.0, 800.0, 600.0));
    let mut theme = Theme::dark();
    // 替换四个 chrome token 为与预设不同的值，验证颜色只来自 Theme。
    theme.bg = Color {
        r: 1,
        g: 2,
        b: 3,
        a: 4,
    };
    theme.grid = Color {
        r: 5,
        g: 6,
        b: 7,
        a: 8,
    };
    theme.axis_line = Color {
        r: 9,
        g: 10,
        b: 11,
        a: 12,
    };
    theme.axis_text = Color {
        r: 13,
        g: 14,
        b: 15,
        a: 16,
    };
    let (price, time) = sample_ticks();
    let mut builder = SceneBuilder::new();
    build_background(&mut builder, &layout, &theme);
    build_grid(&mut builder, &layout, &price, &time, &theme);
    build_price_axis(&mut builder, &layout, &price, &theme);
    build_time_axis(&mut builder, &layout, &time, &theme);
    let scene = builder.finish();
    let allowed = [theme.bg, theme.grid, theme.axis_line, theme.axis_text];
    for sp in &scene.prims {
        let color = match &sp.prim {
            Prim::Quad { color, .. } => *color,
            Prim::Line { color, .. } => *color,
            Prim::Text { color, .. } => *color,
            Prim::Polyline { color, .. } => *color,
        };
        assert!(allowed.contains(&color), "unexpected color {color:?}");
        match sp.layer {
            Layer::Background => assert_eq!(color, theme.bg),
            Layer::Grid => assert_eq!(color, theme.grid),
            Layer::Axis => match &sp.prim {
                Prim::Line { .. } => assert_eq!(color, theme.axis_line),
                Prim::Text { .. } => assert_eq!(color, theme.axis_text),
                other => panic!("unexpected axis prim {other:?}"),
            },
            other => panic!("unexpected layer {other:?}"),
        }
    }
}

#[test]
fn chrome_unusable_layout_is_noop() {
    let layout = MainChartLayout::from_available(Rect::new(0.0, 0.0, 50.0, 20.0));
    assert!(!layout.is_usable());
    let theme = Theme::dark();
    let (price, time) = sample_ticks();
    let mut builder = SceneBuilder::new();
    assert_eq!(build_background(&mut builder, &layout, &theme), 0);
    assert_eq!(build_grid(&mut builder, &layout, &price, &time, &theme), 0);
    assert_eq!(build_price_axis(&mut builder, &layout, &price, &theme), 0);
    assert_eq!(build_time_axis(&mut builder, &layout, &time, &theme), 0);
    assert_eq!(builder.len(), 0);
    let scene = builder.finish();
    assert!(scene.clips.is_empty());
    assert!(scene.prims.is_empty());

    // 手工构造的不可用 layout（负轴尺寸）同样 no-op。
    let bad = MainChartLayout {
        outer: Rect::new(0.0, 0.0, 800.0, 600.0),
        plot: Rect::new(0.0, 0.0, 724.0, 572.0),
        price_axis: Rect::new(724.0, 0.0, -1.0, 572.0),
        time_axis: Rect::new(0.0, 572.0, 724.0, 28.0),
    };
    assert!(!bad.is_usable());
    let mut builder = SceneBuilder::new();
    assert_eq!(build_background(&mut builder, &bad, &theme), 0);
    assert_eq!(build_grid(&mut builder, &bad, &price, &time, &theme), 0);
    assert_eq!(build_price_axis(&mut builder, &bad, &price, &theme), 0);
    assert_eq!(build_time_axis(&mut builder, &bad, &time, &theme), 0);
    assert_eq!(builder.finish(), klinegp_core::Scene::default());
}

#[test]
fn full_chrome_candles_scene_order_and_shared_clip() {
    let layout = MainChartLayout::from_available(Rect::new(0.0, 0.0, 800.0, 600.0));
    assert!(layout.is_usable());
    let series = minute_series(200, BASE_TS);
    let vp = clamp_viewport(
        Viewport {
            right: f64::NAN,
            bar_width: 8.0,
            right_padding_ratio: 0.08,
        },
        series.len(),
        layout.plot.width,
    );
    let template = linear(0.0, 1.0);
    let auto = autoscale_price(&series, 0..series.len(), &template, &[]);
    assert_eq!(auto.scale.validate(), Ok(()));
    let price = auto.scale;
    let theme = Theme::dark();
    let price_ticks = price_ticks(&price, layout.plot, MIN_PRICE_LABEL_SPACING);
    let time_ticks = time_ticks(&series, &vp, layout.plot, MIN_TIME_LABEL_SPACING);
    assert!(!price_ticks.is_empty());
    assert!(!time_ticks.is_empty());

    let mut builder = SceneBuilder::new();
    assert_eq!(build_background(&mut builder, &layout, &theme), 1);
    assert_eq!(
        build_grid(&mut builder, &layout, &price_ticks, &time_ticks, &theme),
        price_ticks.len() + time_ticks.len()
    );
    let stats = build_candles(&mut builder, &series, &vp, &price, layout.plot, &theme);
    assert_eq!(stats.skipped_non_finite, 0);
    assert!(stats.emitted > 0);
    assert_eq!(
        build_price_axis(&mut builder, &layout, &price_ticks, &theme),
        1 + price_ticks.len()
    );
    assert_eq!(
        build_time_axis(&mut builder, &layout, &time_ticks, &theme),
        1 + time_ticks.len()
    );

    let scene = builder.finish();
    // Grid 与 candles 共用同一个 clip（plot），且只登记一次。
    assert_eq!(scene.clips, vec![layout.plot]);
    for w in scene.prims.windows(2) {
        let a = (w[0].layer, kind_rank(&w[0].prim));
        let b = (w[1].layer, kind_rank(&w[1].prim));
        assert!(a <= b, "scene order {a:?} > {b:?}");
    }
    let count = |layer: Layer| scene.prims.iter().filter(|p| p.layer == layer).count();
    assert_eq!(count(Layer::Background), 1);
    assert_eq!(count(Layer::Grid), price_ticks.len() + time_ticks.len());
    assert_eq!(count(Layer::Series), stats.emitted);
    assert_eq!(count(Layer::Axis), 2 + price_ticks.len() + time_ticks.len());
    for sp in &scene.prims {
        match sp.layer {
            Layer::Grid | Layer::Series => assert_eq!(sp.clip, Some(ClipId(0))),
            Layer::Background | Layer::Axis => assert_eq!(sp.clip, None),
            other => panic!("unexpected layer {other:?}"),
        }
    }
    // Axis 内所有 Line 在 Text 之前。
    let axis_ranks: Vec<u8> = scene
        .prims
        .iter()
        .filter(|p| p.layer == Layer::Axis)
        .map(|p| kind_rank(&p.prim))
        .collect();
    assert_eq!(&axis_ranks[..2], &[1, 1]);
    assert!(axis_ranks[2..].iter().all(|r| *r == 3));
    // x_to_index / index_to_x 一致性（时间轴锚点来自同一坐标函数）。
    for tick in &time_ticks {
        let x = index_to_x(&vp, tick.index as f64, layout.plot);
        assert!((tick.x - x).abs() < 1e-12);
        assert!((x_to_index(&vp, tick.x, layout.plot) - tick.index as f64).abs() < 1e-9);
    }
}

#[test]
fn module_and_root_reexports_match() {
    let _: fn(Rect) -> MainChartLayout = klinegp_core::layout::MainChartLayout::from_available;
    let _: fn(&PriceScale, Rect, f64) -> Vec<PriceTick> = klinegp_core::axis::price_ticks;
    let _: fn(&Series, &Viewport, Rect, f64) -> Vec<TimeTick> = klinegp_core::axis::time_ticks;
    let _: fn(i64, Period) -> String = klinegp_core::axis::format_time_label;
    let _: fn(&mut SceneBuilder, &MainChartLayout, &Theme) -> usize =
        klinegp_core::scene::build_background;
    let _: fn(&mut SceneBuilder, &MainChartLayout, &[PriceTick], &[TimeTick], &Theme) -> usize =
        klinegp_core::scene::build_grid;
    let _: fn(&mut SceneBuilder, &MainChartLayout, &[PriceTick], &Theme) -> usize =
        klinegp_core::scene::build_price_axis;
    let _: fn(&mut SceneBuilder, &MainChartLayout, &[TimeTick], &Theme) -> usize =
        klinegp_core::scene::build_time_axis;
}
