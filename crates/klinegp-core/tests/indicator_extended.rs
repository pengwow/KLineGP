//! 2a 新增 18 个指标：独立参考对拍、元数据/校验、warmup、边界与增量/forming/重建。

use klinegp_core::data::{Bar, Period, Series, Tick, TickOutcome};
use klinegp_core::indicator::{
    DialogKeyOutcome, IndicatorId, IndicatorKey, IndicatorKind, IndicatorParamError,
    IndicatorRuntime, OutputColor, OutputDraw, ParamDialog, SyncStats, create_indicator,
};
use klinegp_core::input::Key;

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

/// 生成 n 根合法、价格约在 100 附近波动的确定性随机 OHLCV bar。
fn random_bars(n: usize) -> Vec<Bar> {
    let mut rng = Lcg::new(0xD1CE_5EED_1234_5678);
    let mut prev: f64 = 100.0;
    let mut bars = Vec::with_capacity(n);
    for i in 0..n {
        let i_f = i as f64;
        let core = 100.0
            + 15.0 * (i_f * 0.047).sin()
            + 5.0 * (i_f * 0.13 + 0.4).cos()
            + (rng.next_f64() - 0.5) * 6.0;
        let open = prev;
        let close = core;
        let high = open.max(close) + 0.05 + rng.next_f64() * 3.0;
        let low = open.min(close) - 0.05 - rng.next_f64() * 3.0;
        let volume = 500.0 + rng.next_f64() * 12_000.0;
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
    Series::from_closed("EXT", Period::Min1, bars.iter().copied()).expect("valid fixture bars")
}

fn all_bars(series: &Series) -> Vec<Bar> {
    let mut bars = series.closed().to_vec();
    if let Some(forming) = series.forming() {
        bars.push(*forming);
    }
    bars
}

fn extended_default_keys() -> Vec<IndicatorKey> {
    use IndicatorKind as K;
    [
        K::Sma,
        K::Bbi,
        K::Bias,
        K::Brar,
        K::Cci,
        K::Dmi,
        K::Cr,
        K::Psy,
        K::Dma,
        K::Trix,
        K::Obv,
        K::Vr,
        K::Wr,
        K::Mtm,
        K::Sar,
        K::Ao,
        K::Roc,
        K::Pvt,
    ]
    .into_iter()
    .map(IndicatorKey::default_for)
    .collect()
}

// ---------------------------------------------------------------- independent references

type Outputs = Vec<Vec<f64>>;

fn nan(len: usize) -> Vec<f64> {
    vec![f64::NAN; len]
}

fn mean(values: &[f64]) -> f64 {
    let mut sum = 0.0;
    for value in values {
        sum += *value;
    }
    sum / values.len() as f64
}

fn ref_sma(bars: &[Bar], n: usize, m: f64) -> Outputs {
    let len = bars.len();
    let mut out = nan(len);
    let mut close_sum = 0.0;
    let mut sma = 0.0;
    for i in 0..len {
        let close = bars[i].close;
        close_sum += close;
        if i >= n - 1 {
            if i > n - 1 {
                let n_f = n as f64;
                sma = (close * m + sma * (n_f - m + 1.0)) / (n_f + 1.0);
            } else {
                sma = close_sum / n as f64;
            }
            out[i] = sma;
        }
    }
    vec![out]
}

fn ref_bbi(bars: &[Bar], periods: [usize; 4]) -> Outputs {
    let len = bars.len();
    let mut out = nan(len);
    let max_period = periods.iter().copied().max().unwrap_or(1);
    for i in 0..len {
        if i + 1 < max_period {
            continue;
        }
        let mut total = 0.0;
        for period in periods {
            let mut sum = 0.0;
            for b in &bars[i + 1 - period..=i] {
                sum += b.close;
            }
            total += sum / period as f64;
        }
        out[i] = total / 4.0;
    }
    vec![out]
}

fn ref_bias(bars: &[Bar], periods: [usize; 3]) -> Outputs {
    let len = bars.len();
    let mut outputs = vec![nan(len); 3];
    for (index, period) in periods.into_iter().enumerate() {
        for i in 0..len {
            if i + 1 < period {
                continue;
            }
            let mut sum = 0.0;
            for b in &bars[i + 1 - period..=i] {
                sum += b.close;
            }
            let m = sum / period as f64;
            if m != 0.0 {
                outputs[index][i] = (bars[i].close - m) / m * 100.0;
            }
        }
    }
    outputs
}

fn ref_brar(bars: &[Bar], n: usize) -> Outputs {
    let len = bars.len();
    let mut br = nan(len);
    let mut ar = nan(len);
    let (mut hcy, mut cyl, mut ho, mut ol) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..len {
        let prev_close = if i == 0 {
            bars[0].close
        } else {
            bars[i - 1].close
        };
        ho += bars[i].high - bars[i].open;
        ol += bars[i].open - bars[i].low;
        hcy += bars[i].high - prev_close;
        cyl += prev_close - bars[i].low;
        if i >= n - 1 {
            br[i] = if cyl == 0.0 { 0.0 } else { hcy / cyl * 100.0 };
            ar[i] = if ol == 0.0 { 0.0 } else { ho / ol * 100.0 };
            let ago = i - (n - 1);
            let ago_prev_close = if i >= n {
                bars[i - n].close
            } else {
                bars[ago].close
            };
            hcy -= bars[ago].high - ago_prev_close;
            cyl -= ago_prev_close - bars[ago].low;
            ho -= bars[ago].high - bars[ago].open;
            ol -= bars[ago].open - bars[ago].low;
        }
    }
    vec![br, ar]
}

fn ref_cci(bars: &[Bar], n: usize) -> Outputs {
    let len = bars.len();
    let mut out = nan(len);
    let tp: Vec<f64> = bars
        .iter()
        .map(|b| (b.high + b.low + b.close) / 3.0)
        .collect();
    for i in 0..len {
        if i + 1 < n {
            continue;
        }
        let window = &tp[i + 1 - n..=i];
        let ma = mean(window);
        let mut deviation = 0.0;
        for value in window {
            deviation += (*value - ma).abs();
        }
        let md = deviation / n as f64;
        out[i] = if md == 0.0 {
            0.0
        } else {
            (tp[i] - ma) / md / 0.015
        };
    }
    vec![out]
}

fn ref_dmi(bars: &[Bar], n: usize, m: usize) -> Outputs {
    let len = bars.len();
    let mut pdi_out = nan(len);
    let mut mdi_out = nan(len);
    let mut adx_out = nan(len);
    let mut adxr_out = nan(len);
    let (mut tr_sum, mut h_sum, mut l_sum) = (0.0, 0.0, 0.0);
    let (mut mtr, mut dmp, mut dmm) = (0.0, 0.0, 0.0);
    let (mut dx_sum, mut adx) = (0.0, 0.0);
    let n_f = n as f64;
    for i in 0..len {
        let prev = if i == 0 { &bars[0] } else { &bars[i - 1] };
        let b = &bars[i];
        let hl = b.high - b.low;
        let hcy = (b.high - prev.close).abs();
        let lcy = (prev.close - b.low).abs();
        let tr = hl.max(hcy).max(lcy);
        let hhy = b.high - prev.high;
        let lyl = prev.low - b.low;
        let h = if hhy > 0.0 && hhy > lyl { hhy } else { 0.0 };
        let l = if lyl > 0.0 && lyl > hhy { lyl } else { 0.0 };
        tr_sum += tr;
        h_sum += h;
        l_sum += l;
        if i >= n - 1 {
            if i > n - 1 {
                mtr = mtr - mtr / n_f + tr;
                dmp = dmp - dmp / n_f + h;
                dmm = dmm - dmm / n_f + l;
            } else {
                mtr = tr_sum;
                dmp = h_sum;
                dmm = l_sum;
            }
            let pdi = if mtr != 0.0 { dmp * 100.0 / mtr } else { 0.0 };
            let mdi = if mtr != 0.0 { dmm * 100.0 / mtr } else { 0.0 };
            pdi_out[i] = pdi;
            mdi_out[i] = mdi;
            let dx = if mdi + pdi != 0.0 {
                (mdi - pdi).abs() / (mdi + pdi) * 100.0
            } else {
                0.0
            };
            dx_sum += dx;
            if i >= 2 * n - 2 {
                if i > 2 * n - 2 {
                    adx = (adx * (n_f - 1.0) + dx) / n_f;
                } else {
                    adx = dx_sum / n_f;
                }
                adx_out[i] = adx;
                if i >= 2 * n + m - 3 {
                    let delayed = adx_out[i - (m - 1)];
                    let delayed = if delayed.is_nan() { 0.0 } else { delayed };
                    adxr_out[i] = (delayed + adx) / 2.0;
                }
            }
        }
    }
    vec![pdi_out, mdi_out, adx_out, adxr_out]
}

/// CR 用“先算 CR 数组、再按定义直接取 MA 窗口并向后平移”的方式独立实现。
fn ref_cr(bars: &[Bar], n: usize, periods: [usize; 4]) -> Outputs {
    let len = bars.len();
    let mut crs = nan(len);
    for (i, cr_value) in crs.iter_mut().enumerate() {
        if i + 1 < n {
            continue;
        }
        let (mut high_sum, mut low_sum) = (0.0, 0.0);
        for j in i + 1 - n..=i {
            let prev = if j == 0 { &bars[0] } else { &bars[j - 1] };
            let mid = (prev.high + prev.low) / 2.0;
            high_sum += (bars[j].high - mid).max(0.0);
            low_sum += (mid - bars[j].low).max(0.0);
        }
        *cr_value = if low_sum == 0.0 {
            0.0
        } else {
            high_sum / low_sum * 100.0
        };
    }
    let mut outputs = vec![nan(len); 5];
    outputs[0] = crs.clone();
    for (k, m) in periods.into_iter().enumerate() {
        let forward = ((m as f64 / 2.5) + 1.0).ceil() as usize;
        let first = n + m - 2 + forward;
        for (i, out) in outputs[k + 1].iter_mut().enumerate().skip(first) {
            let ma_index = i - forward;
            let mut sum = 0.0;
            for value in &crs[ma_index + 1 - m..=ma_index] {
                sum += *value;
            }
            *out = sum / m as f64;
        }
    }
    outputs
}

fn ref_psy(bars: &[Bar], n: usize, m: usize) -> Outputs {
    let len = bars.len();
    let mut psy = nan(len);
    let mut ma_psy = nan(len);
    for i in 0..len {
        if i + 1 < n {
            continue;
        }
        let mut count = 0.0;
        for j in i + 1 - n..=i {
            let prev_close = if j == 0 {
                bars[0].close
            } else {
                bars[j - 1].close
            };
            if bars[j].close > prev_close {
                count += 1.0;
            }
        }
        psy[i] = count / n as f64 * 100.0;
        if i >= n + m - 2 {
            let mut sum = 0.0;
            for value in &psy[i + 1 - m..=i] {
                sum += *value;
            }
            ma_psy[i] = sum / m as f64;
        }
    }
    vec![psy, ma_psy]
}

fn ref_dma(bars: &[Bar], n1: usize, n2: usize, m: usize) -> Outputs {
    let len = bars.len();
    let mut dma = nan(len);
    let mut ama = nan(len);
    let max_period = n1.max(n2);
    for i in 0..len {
        if i + 1 < max_period {
            continue;
        }
        let mut s1 = 0.0;
        for b in &bars[i + 1 - n1..=i] {
            s1 += b.close;
        }
        let mut s2 = 0.0;
        for b in &bars[i + 1 - n2..=i] {
            s2 += b.close;
        }
        dma[i] = s1 / n1 as f64 - s2 / n2 as f64;
        if i >= max_period + m - 2 {
            let mut sum = 0.0;
            for value in &dma[i + 1 - m..=i] {
                sum += *value;
            }
            ama[i] = sum / m as f64;
        }
    }
    vec![dma, ama]
}

fn ref_trix(bars: &[Bar], n: usize, m: usize) -> Outputs {
    let len = bars.len();
    let n_f = n as f64;
    let mut ema1 = nan(len);
    let mut ema2 = nan(len);
    let mut tr = nan(len);
    for i in (n - 1)..len {
        if i == n - 1 {
            let mut sum = 0.0;
            for b in &bars[..=i] {
                sum += b.close;
            }
            ema1[i] = sum / n_f;
        } else {
            ema1[i] = (2.0 * bars[i].close + (n_f - 1.0) * ema1[i - 1]) / (n_f + 1.0);
        }
    }
    for i in (2 * n - 2)..len {
        if i == 2 * n - 2 {
            let mut sum = 0.0;
            for value in &ema1[n - 1..=i] {
                sum += *value;
            }
            ema2[i] = sum / n_f;
        } else {
            ema2[i] = (2.0 * ema1[i] + (n_f - 1.0) * ema2[i - 1]) / (n_f + 1.0);
        }
    }
    for i in (3 * n - 3)..len {
        if i == 3 * n - 3 {
            let mut sum = 0.0;
            for value in &ema2[2 * n - 2..=i] {
                sum += *value;
            }
            tr[i] = sum / n_f;
        } else {
            tr[i] = (2.0 * ema2[i] + (n_f - 1.0) * tr[i - 1]) / (n_f + 1.0);
        }
    }
    let mut trix = nan(len);
    for i in (3 * n - 3)..len {
        if i == 3 * n - 3 {
            trix[i] = 0.0;
        } else if tr[i - 1] == 0.0 {
            trix[i] = f64::NAN;
        } else {
            trix[i] = (tr[i] - tr[i - 1]) / tr[i - 1] * 100.0;
        }
    }
    let mut ma = nan(len);
    for i in 0..len {
        if i >= 3 * n + m - 4 {
            let mut sum = 0.0;
            for value in &trix[i + 1 - m..=i] {
                sum += *value;
            }
            ma[i] = sum / m as f64;
        }
    }
    vec![trix, ma]
}

fn ref_obv(bars: &[Bar], m: usize) -> Outputs {
    let len = bars.len();
    let mut obv = nan(len);
    let mut ma = nan(len);
    let mut acc = 0.0;
    for i in 0..len {
        let prev = if i == 0 {
            bars[0].close
        } else {
            bars[i - 1].close
        };
        if bars[i].close < prev {
            acc -= bars[i].volume;
        } else if bars[i].close > prev {
            acc += bars[i].volume;
        }
        obv[i] = acc;
        if i + 1 >= m {
            let mut sum = 0.0;
            for value in &obv[i + 1 - m..=i] {
                sum += *value;
            }
            ma[i] = sum / m as f64;
        }
    }
    vec![obv, ma]
}

fn ref_vr(bars: &[Bar], n: usize, m: usize) -> Outputs {
    let len = bars.len();
    let mut vr = nan(len);
    let mut ma = nan(len);
    for i in 0..len {
        if i + 1 < n {
            continue;
        }
        let (mut up, mut down, mut flat) = (0.0, 0.0, 0.0);
        for j in i + 1 - n..=i {
            let prev = if j == 0 {
                bars[0].close
            } else {
                bars[j - 1].close
            };
            if bars[j].close > prev {
                up += bars[j].volume;
            } else if bars[j].close < prev {
                down += bars[j].volume;
            } else {
                flat += bars[j].volume;
            }
        }
        let half = flat / 2.0;
        vr[i] = if down + half == 0.0 {
            0.0
        } else {
            (up + half) / (down + half) * 100.0
        };
        if i >= n + m - 2 {
            let mut sum = 0.0;
            for value in &vr[i + 1 - m..=i] {
                sum += *value;
            }
            ma[i] = sum / m as f64;
        }
    }
    vec![vr, ma]
}

fn ref_wr(bars: &[Bar], periods: [usize; 3]) -> Outputs {
    let len = bars.len();
    let mut outputs = vec![nan(len); 3];
    for (index, period) in periods.into_iter().enumerate() {
        for i in 0..len {
            if i + 1 < period {
                continue;
            }
            let mut high = f64::NEG_INFINITY;
            let mut low = f64::INFINITY;
            for b in &bars[i + 1 - period..=i] {
                high = high.max(b.high);
                low = low.min(b.low);
            }
            let range = high - low;
            outputs[index][i] = if range == 0.0 {
                0.0
            } else {
                (bars[i].close - high) / range * 100.0
            };
        }
    }
    outputs
}

fn ref_mtm(bars: &[Bar], n: usize, m: usize) -> Outputs {
    let len = bars.len();
    let mut mtm = nan(len);
    let mut ma = nan(len);
    for i in n..len {
        mtm[i] = bars[i].close - bars[i - n].close;
    }
    for i in 0..len {
        if i >= n + m - 1 {
            let mut sum = 0.0;
            for value in &mtm[i + 1 - m..=i] {
                sum += *value;
            }
            ma[i] = sum / m as f64;
        }
    }
    vec![mtm, ma]
}

fn ref_sar(bars: &[Bar], start: f64, step: f64, max_af: f64) -> Outputs {
    let len = bars.len();
    let mut out = nan(len);
    let start_af = start / 100.0;
    let step_af = step / 100.0;
    let max_factor = max_af / 100.0;
    let mut af = start_af;
    let mut ep = -100.0;
    let mut increasing = false;
    let mut sar = 0.0;
    for i in 0..len {
        let pre_sar = sar;
        let high = bars[i].high;
        let low = bars[i].low;
        let prev = if i == 0 { &bars[0] } else { &bars[i - 1] };
        if increasing {
            if ep == -100.0 || ep < high {
                ep = high;
                af = (af + step_af).min(max_factor);
            }
            sar = pre_sar + af * (ep - pre_sar);
            let low_min = prev.low.min(low);
            if sar > low {
                sar = ep;
                af = start_af;
                ep = -100.0;
                increasing = false;
            } else if sar > low_min {
                sar = low_min;
            }
        } else {
            if ep == -100.0 || ep > low {
                ep = low;
                af = (af + step_af).min(max_factor);
            }
            sar = pre_sar + af * (ep - pre_sar);
            let high_max = prev.high.max(high);
            if sar < high {
                sar = ep;
                af = start_af;
                ep = -100.0;
                increasing = true;
            } else if sar < high_max {
                sar = high_max;
            }
        }
        out[i] = sar;
    }
    vec![out]
}

fn ref_ao(bars: &[Bar], short: usize, long: usize) -> Outputs {
    let len = bars.len();
    let mut out = nan(len);
    let max_period = short.max(long);
    let mids: Vec<f64> = bars.iter().map(|b| (b.high + b.low) / 2.0).collect();
    for i in 0..len {
        if i + 1 < max_period {
            continue;
        }
        let short_sum: f64 = mids[i + 1 - short..=i].iter().sum();
        let long_sum: f64 = mids[i + 1 - long..=i].iter().sum();
        out[i] = short_sum / short as f64 - long_sum / long as f64;
    }
    vec![out]
}

fn ref_roc(bars: &[Bar], n: usize, m: usize) -> Outputs {
    let len = bars.len();
    let mut roc = nan(len);
    let mut ma = nan(len);
    for i in n..len {
        let ago = bars[i - n].close;
        roc[i] = if ago == 0.0 {
            0.0
        } else {
            (bars[i].close - ago) / ago * 100.0
        };
    }
    for i in 0..len {
        if i >= n + m - 1 {
            let mut sum = 0.0;
            for value in &roc[i + 1 - m..=i] {
                sum += *value;
            }
            ma[i] = sum / m as f64;
        }
    }
    vec![roc, ma]
}

fn ref_pvt(bars: &[Bar]) -> Outputs {
    let len = bars.len();
    let mut out = nan(len);
    let mut sum = 0.0;
    for i in 0..len {
        let prev = if i == 0 {
            bars[0].close
        } else {
            bars[i - 1].close
        };
        if prev != 0.0 {
            sum += (bars[i].close - prev) / prev * bars[i].volume;
        }
        out[i] = sum;
    }
    vec![out]
}

fn reference_for(key: &IndicatorKey, bars: &[Bar]) -> Outputs {
    use IndicatorKind as K;
    let p = key.params.as_slice();
    let u = |i: usize| p[i] as usize;
    match key.kind {
        K::Sma => ref_sma(bars, u(0), p[1]),
        K::Bbi => ref_bbi(bars, [u(0), u(1), u(2), u(3)]),
        K::Bias => ref_bias(bars, [u(0), u(1), u(2)]),
        K::Brar => ref_brar(bars, u(0)),
        K::Cci => ref_cci(bars, u(0)),
        K::Dmi => ref_dmi(bars, u(0), u(1)),
        K::Cr => ref_cr(bars, u(0), [u(1), u(2), u(3), u(4)]),
        K::Psy => ref_psy(bars, u(0), u(1)),
        K::Dma => ref_dma(bars, u(0), u(1), u(2)),
        K::Trix => ref_trix(bars, u(0), u(1)),
        K::Obv => ref_obv(bars, u(0)),
        K::Vr => ref_vr(bars, u(0), u(1)),
        K::Wr => ref_wr(bars, [u(0), u(1), u(2)]),
        K::Mtm => ref_mtm(bars, u(0), u(1)),
        K::Sar => ref_sar(bars, p[0], p[1], p[2]),
        K::Ao => ref_ao(bars, u(0), u(1)),
        K::Roc => ref_roc(bars, u(0), u(1)),
        K::Pvt => ref_pvt(bars),
        other => panic!("reference_for only covers extended kinds, got {other:?}"),
    }
}

fn assert_outputs_close(actual: &[Vec<f64>], expected: &[Vec<f64>], context: &str) {
    assert_eq!(actual.len(), expected.len(), "{context}: output count");
    for (output, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
        assert_eq!(a.len(), e.len(), "{context}: output {output} length");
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

fn assert_matches_reference(key: &IndicatorKey, series: &Series) {
    let bars = all_bars(series);
    let expected = reference_for(key, &bars);
    let indicator = create_indicator(key).expect("test key must be valid");
    assert_eq!(indicator.outputs().len(), expected.len());
    assert_outputs_close(
        &indicator.recompute_all(series),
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

fn runtime_outputs(runtime: &IndicatorRuntime) -> Outputs {
    (0..runtime.outputs().len())
        .map(|output| runtime.values(output).expect("valid output").to_vec())
        .collect()
}

fn assert_runtime_matches_reference(runtime: &IndicatorRuntime, series: &Series, context: &str) {
    let bars = all_bars(series);
    let key = runtime.builtin_key().expect("builtin runtime").clone();
    let expected = reference_for(&key, &bars);
    assert_outputs_close(&runtime_outputs(runtime), &expected, context);
    assert_eq!(runtime.len(), series.len(), "{context}: len");
}

// ---------------------------------------------------------------- metadata / validation

type ExpectedSpec = (
    IndicatorKind,
    &'static str,
    Vec<f64>,
    &'static str,
    usize,
    Vec<(&'static str, OutputDraw, OutputColor)>,
);

#[test]
fn extended_kind_metadata_outputs_and_warmup_match_spec() {
    use IndicatorKind as K;
    assert_eq!(IndicatorKind::ALL.len(), 27);
    let label = |kind: IndicatorKind| kind.param_labels().len();
    let expected: Vec<ExpectedSpec> = vec![
        (
            K::Sma,
            "SMA",
            vec![12.0, 2.0],
            "SMA(12,2)",
            11,
            vec![("SMA", OutputDraw::Line, OutputColor::Palette(0))],
        ),
        (
            K::Bbi,
            "BBI",
            vec![3.0, 6.0, 12.0, 24.0],
            "BBI(3,6,12,24)",
            23,
            vec![("BBI", OutputDraw::Line, OutputColor::Palette(0))],
        ),
        (
            K::Bias,
            "BIAS",
            vec![6.0, 12.0, 24.0],
            "BIAS(6,12,24)",
            5,
            vec![
                ("BIAS6", OutputDraw::Line, OutputColor::Palette(0)),
                ("BIAS12", OutputDraw::Line, OutputColor::Palette(1)),
                ("BIAS24", OutputDraw::Line, OutputColor::Palette(2)),
            ],
        ),
        (
            K::Brar,
            "BRAR",
            vec![26.0],
            "BRAR(26)",
            25,
            vec![
                ("BR", OutputDraw::Line, OutputColor::Palette(0)),
                ("AR", OutputDraw::Line, OutputColor::Palette(1)),
            ],
        ),
        (
            K::Cci,
            "CCI",
            vec![20.0],
            "CCI(20)",
            19,
            vec![("CCI", OutputDraw::Line, OutputColor::Palette(0))],
        ),
        (
            K::Dmi,
            "DMI",
            vec![14.0, 6.0],
            "DMI(14,6)",
            13,
            vec![
                ("PDI", OutputDraw::Line, OutputColor::Palette(0)),
                ("MDI", OutputDraw::Line, OutputColor::Palette(1)),
                ("ADX", OutputDraw::Line, OutputColor::Palette(2)),
                ("ADXR", OutputDraw::Line, OutputColor::Palette(3)),
            ],
        ),
        (
            K::Cr,
            "CR",
            vec![26.0, 10.0, 20.0, 40.0, 60.0],
            "CR(26,10,20,40,60)",
            25,
            vec![
                ("CR", OutputDraw::Line, OutputColor::Palette(0)),
                ("MA1", OutputDraw::Line, OutputColor::Palette(1)),
                ("MA2", OutputDraw::Line, OutputColor::Palette(2)),
                ("MA3", OutputDraw::Line, OutputColor::Palette(3)),
                ("MA4", OutputDraw::Line, OutputColor::Palette(4)),
            ],
        ),
        (
            K::Psy,
            "PSY",
            vec![12.0, 6.0],
            "PSY(12,6)",
            11,
            vec![
                ("PSY", OutputDraw::Line, OutputColor::Palette(0)),
                ("MAPSY", OutputDraw::Line, OutputColor::Palette(1)),
            ],
        ),
        (
            K::Dma,
            "DMA",
            vec![10.0, 50.0, 10.0],
            "DMA(10,50,10)",
            49,
            vec![
                ("DMA", OutputDraw::Line, OutputColor::Palette(0)),
                ("AMA", OutputDraw::Line, OutputColor::Palette(1)),
            ],
        ),
        (
            K::Trix,
            "TRIX",
            vec![12.0, 9.0],
            "TRIX(12,9)",
            33,
            vec![
                ("TRIX", OutputDraw::Line, OutputColor::Palette(0)),
                ("MATRIX", OutputDraw::Line, OutputColor::Palette(1)),
            ],
        ),
        (
            K::Obv,
            "OBV",
            vec![30.0],
            "OBV(30)",
            0,
            vec![
                ("OBV", OutputDraw::Line, OutputColor::Palette(0)),
                ("MAOBV", OutputDraw::Line, OutputColor::Palette(1)),
            ],
        ),
        (
            K::Vr,
            "VR",
            vec![26.0, 6.0],
            "VR(26,6)",
            25,
            vec![
                ("VR", OutputDraw::Line, OutputColor::Palette(0)),
                ("MAVR", OutputDraw::Line, OutputColor::Palette(1)),
            ],
        ),
        (
            K::Wr,
            "WR",
            vec![6.0, 10.0, 14.0],
            "WR(6,10,14)",
            5,
            vec![
                ("WR1", OutputDraw::Line, OutputColor::Palette(0)),
                ("WR2", OutputDraw::Line, OutputColor::Palette(1)),
                ("WR3", OutputDraw::Line, OutputColor::Palette(2)),
            ],
        ),
        (
            K::Mtm,
            "MTM",
            vec![12.0, 6.0],
            "MTM(12,6)",
            12,
            vec![
                ("MTM", OutputDraw::Line, OutputColor::Palette(0)),
                ("MAMTM", OutputDraw::Line, OutputColor::Palette(1)),
            ],
        ),
        (
            K::Sar,
            "SAR",
            vec![2.0, 2.0, 20.0],
            "SAR(2,2,20)",
            0,
            vec![("SAR", OutputDraw::Circle, OutputColor::Midpoint)],
        ),
        (
            K::Ao,
            "AO",
            vec![5.0, 34.0],
            "AO(5,34)",
            33,
            vec![("AO", OutputDraw::Histogram, OutputColor::Rising)],
        ),
        (
            K::Roc,
            "ROC",
            vec![12.0, 6.0],
            "ROC(12,6)",
            12,
            vec![
                ("ROC", OutputDraw::Line, OutputColor::Palette(0)),
                ("MAROC", OutputDraw::Line, OutputColor::Palette(1)),
            ],
        ),
        (
            K::Pvt,
            "PVT",
            vec![],
            "PVT",
            0,
            vec![("PVT", OutputDraw::Line, OutputColor::Palette(0))],
        ),
    ];
    for (kind, name, params, display, warmup, outputs) in expected {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.param_count(), params.len());
        assert_eq!(label(kind), params.len());
        assert_eq!(kind.default_params().as_slice(), params.as_slice());
        let key = IndicatorKey::default_for(kind);
        assert_eq!(key.validate(), Ok(()), "{}", key.display_name());
        assert_eq!(key.display_name(), display);
        let indicator = create_indicator(&key).expect("default key valid");
        assert_eq!(indicator.warmup(), warmup, "{}", key.display_name());
        assert_eq!(indicator.outputs().len(), outputs.len());
        for (index, (expected_name, draw, color)) in outputs.iter().enumerate() {
            let spec = &indicator.outputs()[index];
            assert_eq!(spec.id.0, index);
            assert_eq!(spec.name.as_str(), *expected_name);
            assert_eq!(spec.draw, *draw);
            assert_eq!(spec.color, *color);
        }
    }
    assert_eq!(K::Sma.param_labels(), &["周期", "权重"]);
    assert_eq!(K::Cr.param_labels().len(), 5);
    assert_eq!(
        K::Sar.param_labels(),
        &["起始加速因子", "加速步长", "加速上限"]
    );
    assert_eq!(K::Ao.param_labels(), &["短周期", "长周期"]);
    assert_eq!(K::Pvt.param_labels(), &[] as &[&str]);
    assert_eq!(IndicatorKey::sma(10, 3).display_name(), "SMA(10,3)");
    assert_eq!(
        IndicatorKey::sar(2.0, 2.5, 20.0).display_name(),
        "SAR(2,2.5,20)"
    );
    assert_eq!(IndicatorKey::pvt().display_name(), "PVT");
    assert_eq!(IndicatorKey::cr(26, 10, 20, 40, 60).params.len(), 5);
}

#[test]
fn extended_validation_accepts_boundaries_and_rejects_bad_params() {
    use IndicatorKind as K;
    let valid = [
        IndicatorKey::sma(1, 1),
        IndicatorKey::sma(1000, 1000),
        IndicatorKey::bbi(1, 1, 1, 1),
        IndicatorKey::bbi(1000, 1000, 1000, 1000),
        IndicatorKey::bias(&[1, 1, 1]),
        IndicatorKey::brar(1),
        IndicatorKey::cci(1000),
        IndicatorKey::dmi(1, 1),
        IndicatorKey::dmi(1000, 1000),
        IndicatorKey::cr(1, 1, 1, 1, 1),
        IndicatorKey::cr(1000, 1000, 1000, 1000, 1000),
        IndicatorKey::psy(1, 1000),
        IndicatorKey::dma(1000, 1, 1000),
        IndicatorKey::trix(1, 1),
        IndicatorKey::obv(1),
        IndicatorKey::vr(1, 1000),
        IndicatorKey::wr(&[1, 1000, 1]),
        IndicatorKey::mtm(1, 1),
        IndicatorKey::sar(0.01, 0.01, 0.01),
        IndicatorKey::sar(100.0, 100.0, 100.0),
        IndicatorKey::sar(20.0, 2.0, 20.0),
        IndicatorKey::ao(1, 2),
        IndicatorKey::ao(999, 1000),
        IndicatorKey::roc(1, 1000),
        IndicatorKey::pvt(),
    ];
    for key in valid {
        assert_eq!(key.validate(), Ok(()), "{}", key.display_name());
        assert!(create_indicator(&key).is_some(), "{}", key.display_name());
    }
    let invalid = [
        (
            IndicatorKey::new(K::Sma, [12.0]),
            IndicatorParamError::WrongCount {
                expected: 2,
                got: 1,
            },
        ),
        (
            IndicatorKey::new(K::Pvt, [1.0]),
            IndicatorParamError::WrongCount {
                expected: 0,
                got: 1,
            },
        ),
        (
            IndicatorKey::new(K::Bbi, [3.0, 6.0, 12.0, 24.5]),
            IndicatorParamError::NotInteger { index: 3 },
        ),
        (
            IndicatorKey::new(K::Cr, [26.0, 10.0, 20.0, 40.0, 0.0]),
            IndicatorParamError::OutOfRange { index: 4 },
        ),
        (
            IndicatorKey::new(K::Sar, [2.0, 2.0, f64::NAN]),
            IndicatorParamError::NonFinite,
        ),
        (
            IndicatorKey::sar(0.0, 2.0, 20.0),
            IndicatorParamError::OutOfRange { index: 0 },
        ),
        (
            IndicatorKey::sar(2.0, 2.0, 100.01),
            IndicatorParamError::OutOfRange { index: 2 },
        ),
        (
            IndicatorKey::sma(10, 11),
            IndicatorParamError::InvalidRelation("SMA weight must not exceed period"),
        ),
        (
            IndicatorKey::ao(34, 34),
            IndicatorParamError::InvalidRelation("AO short period must be less than long period"),
        ),
        (
            IndicatorKey::ao(35, 5),
            IndicatorParamError::InvalidRelation("AO short period must be less than long period"),
        ),
        (
            IndicatorKey::sar(30.0, 2.0, 20.0),
            IndicatorParamError::InvalidRelation("SAR start factor must not exceed max factor"),
        ),
    ];
    for (key, expected) in invalid {
        assert_eq!(key.validate(), Err(expected), "{}", key.display_name());
        assert!(create_indicator(&key).is_none(), "{}", key.display_name());
    }
}

#[test]
fn extended_defaults_and_variants_match_independent_reference() {
    let series = series_from(&random_bars(400));
    for key in extended_default_keys() {
        assert_matches_reference(&key, &series);
    }
    let variants = [
        IndicatorKey::sma(5, 1),
        IndicatorKey::sma(30, 30),
        IndicatorKey::bbi(2, 4, 8, 16),
        IndicatorKey::bias(&[1, 5, 10]),
        IndicatorKey::bias(&[24, 6, 12]),
        IndicatorKey::brar(5),
        IndicatorKey::cci(5),
        IndicatorKey::dmi(5, 3),
        IndicatorKey::dmi(1, 1),
        IndicatorKey::cr(5, 3, 5, 7, 9),
        IndicatorKey::cr(2, 1, 2, 3, 4),
        IndicatorKey::psy(5, 3),
        IndicatorKey::dma(5, 10, 3),
        IndicatorKey::dma(10, 5, 3),
        IndicatorKey::trix(5, 3),
        IndicatorKey::trix(1, 1),
        IndicatorKey::obv(1),
        IndicatorKey::obv(5),
        IndicatorKey::vr(5, 3),
        IndicatorKey::wr(&[1, 3, 7]),
        IndicatorKey::wr(&[14, 10, 6]),
        IndicatorKey::mtm(5, 3),
        IndicatorKey::sar(1.0, 3.0, 10.0),
        IndicatorKey::sar(10.0, 2.0, 20.0),
        IndicatorKey::ao(2, 6),
        IndicatorKey::ao(1, 2),
        IndicatorKey::roc(5, 3),
        IndicatorKey::pvt(),
    ];
    for key in variants {
        assert_matches_reference(&key, &series);
    }
}

#[test]
fn extended_short_and_empty_series_are_safe() {
    let empty = Series::new("EMPTY", Period::Min1);
    let one = series_from(&random_bars(1));
    let short = series_from(&random_bars(7));
    for key in extended_default_keys() {
        for series in [&empty, &one, &short] {
            assert_matches_reference(&key, series);
            let indicator = create_indicator(&key).expect("valid");
            let outputs = indicator.recompute_all(series);
            assert_eq!(outputs.len(), indicator.outputs().len());
            for output in &outputs {
                assert_eq!(output.len(), series.len());
            }
            let mut runtime = IndicatorRuntime::from_key(&key).expect("valid");
            runtime.sync(series);
            assert_eq!(runtime.len(), series.len());
        }
    }
}

#[test]
fn extended_warmup_prefix_is_nan_and_first_valid_index_matches() {
    let series = series_from(&random_bars(400));
    for key in extended_default_keys() {
        let indicator = create_indicator(&key).expect("valid");
        let outputs = indicator.recompute_all(&series);
        for (output_index, output) in outputs.iter().enumerate() {
            for (i, value) in output.iter().enumerate().take(indicator.warmup()) {
                assert!(
                    value.is_nan(),
                    "{} output {output_index} index {i} before warmup must be NaN",
                    key.display_name()
                );
            }
        }
        let first_finite = outputs[0].iter().position(|value| value.is_finite());
        assert_eq!(
            first_finite,
            Some(indicator.warmup()),
            "{} first finite index",
            key.display_name()
        );
    }
    // 多输出指标各自的延后：BIAS/WR/DMI/CR 的后续输出有个体 warmup。
    let bias = create_indicator(&IndicatorKey::bias(&[6, 12, 24]))
        .unwrap()
        .recompute_all(&series);
    assert_eq!(bias[0].iter().position(|v| v.is_finite()), Some(5));
    assert_eq!(bias[1].iter().position(|v| v.is_finite()), Some(11));
    assert_eq!(bias[2].iter().position(|v| v.is_finite()), Some(23));
    let dmi = create_indicator(&IndicatorKey::dmi(14, 6))
        .unwrap()
        .recompute_all(&series);
    assert_eq!(dmi[0].iter().position(|v| v.is_finite()), Some(13));
    assert_eq!(dmi[2].iter().position(|v| v.is_finite()), Some(26));
    assert_eq!(dmi[3].iter().position(|v| v.is_finite()), Some(31));
    let cr = create_indicator(&IndicatorKey::cr(26, 10, 20, 40, 60))
        .unwrap()
        .recompute_all(&series);
    assert_eq!(cr[0].iter().position(|v| v.is_finite()), Some(25));
    assert_eq!(cr[1].iter().position(|v| v.is_finite()), Some(39));
    assert_eq!(cr[2].iter().position(|v| v.is_finite()), Some(53));
    assert_eq!(cr[3].iter().position(|v| v.is_finite()), Some(81));
    assert_eq!(cr[4].iter().position(|v| v.is_finite()), Some(109));
    let trix = create_indicator(&IndicatorKey::trix(12, 9))
        .unwrap()
        .recompute_all(&series);
    assert_eq!(trix[0].iter().position(|v| v.is_finite()), Some(33));
    assert_eq!(trix[1].iter().position(|v| v.is_finite()), Some(41));
}

// ---------------------------------------------------------------- zero division / flat data

fn flat_bars(n: usize, price: f64, volume: f64) -> Vec<Bar> {
    (0..n)
        .map(|i| {
            bar(
                1_700_000_000_000 + i as i64 * 60_000,
                price,
                price,
                price,
                price,
                volume,
            )
        })
        .collect()
}

#[test]
fn extended_flat_series_edges_match_reference_and_guards() {
    let flat = series_from(&flat_bars(450, 10.0, 10.0));
    for key in extended_default_keys() {
        assert_matches_reference(&key, &flat);
    }
    let value = |key: IndicatorKey, output: usize, index: usize| -> f64 {
        create_indicator(&key).unwrap().recompute_all(&flat)[output][index]
    };
    // 显式零除分支（与目标定义一致返回 0，或按未定义语义保持 NaN）。
    assert!(value(IndicatorKey::bias(&[6, 12, 24]), 0, 5).abs() < 1e-12);
    assert!(value(IndicatorKey::brar(26), 0, 25).abs() < 1e-12);
    assert!(value(IndicatorKey::brar(26), 1, 25).abs() < 1e-12);
    assert!(value(IndicatorKey::cci(20), 0, 19).abs() < 1e-12);
    assert!(value(IndicatorKey::dmi(14, 6), 0, 13).abs() < 1e-12);
    assert!(value(IndicatorKey::dmi(14, 6), 2, 26).abs() < 1e-12);
    assert!(value(IndicatorKey::cr(26, 10, 20, 40, 60), 0, 25).abs() < 1e-12);
    assert!(value(IndicatorKey::psy(12, 6), 0, 11).abs() < 1e-12);
    assert!(value(IndicatorKey::dma(10, 50, 10), 0, 49).abs() < 1e-12);
    assert!((value(IndicatorKey::vr(26, 6), 0, 25) - 100.0).abs() < 1e-12);
    assert!(value(IndicatorKey::wr(&[6, 10, 14]), 0, 5).abs() < 1e-12);
    assert!(value(IndicatorKey::mtm(12, 6), 0, 12).abs() < 1e-12);
    assert!(value(IndicatorKey::trix(12, 9), 0, 33).abs() < 1e-12);
    assert!(value(IndicatorKey::trix(12, 9), 0, 34).abs() < 1e-12);
    assert!(value(IndicatorKey::obv(30), 0, 0).abs() < 1e-12);
    assert!(value(IndicatorKey::ao(5, 34), 0, 33).abs() < 1e-12);
    assert!(value(IndicatorKey::roc(12, 6), 0, 12).abs() < 1e-12);
    assert!(value(IndicatorKey::pvt(), 0, 0).abs() < 1e-12);
    assert!(value(IndicatorKey::pvt(), 0, 300).abs() < 1e-12);
}

#[test]
fn extended_zero_price_series_uses_documented_zero_division_semantics() {
    let zero = series_from(&flat_bars(450, 0.0, 0.0));
    for key in extended_default_keys() {
        assert_matches_reference(&key, &zero);
    }
    // BIAS 的均值为 0 时定义上未定义 → NaN（不输出 Infinity）。
    let bias = create_indicator(&IndicatorKey::bias(&[6, 12, 24]))
        .unwrap()
        .recompute_all(&zero);
    assert!(
        bias.iter()
            .all(|out| out.iter().all(|value| value.is_nan()))
    );
    // 其他显式零除保护返回 0。
    let cci = create_indicator(&IndicatorKey::cci(20))
        .unwrap()
        .recompute_all(&zero);
    assert_eq!(cci[0][19], 0.0);
    let wr = create_indicator(&IndicatorKey::wr(&[6, 10, 14]))
        .unwrap()
        .recompute_all(&zero);
    assert_eq!(wr[0][5], 0.0);
    let roc = create_indicator(&IndicatorKey::roc(12, 6))
        .unwrap()
        .recompute_all(&zero);
    assert_eq!(roc[0][12], 0.0);
    let vr = create_indicator(&IndicatorKey::vr(26, 6))
        .unwrap()
        .recompute_all(&zero);
    assert_eq!(vr[0][25], 0.0);
    let trix = create_indicator(&IndicatorKey::trix(12, 9))
        .unwrap()
        .recompute_all(&zero);
    assert_eq!(trix[0][33], 0.0);
    assert!(
        trix[0][34].is_nan(),
        "TRIX with zero prior value is undefined"
    );
    assert!(trix[1][41].is_nan(), "MATRIX over undefined TRIX is NaN");
    let pvt = create_indicator(&IndicatorKey::pvt())
        .unwrap()
        .recompute_all(&zero);
    assert!(pvt[0].iter().all(|value| *value == 0.0));
    let obv = create_indicator(&IndicatorKey::obv(30))
        .unwrap()
        .recompute_all(&zero);
    assert!(obv[0].iter().all(|value| *value == 0.0));
}

// ---------------------------------------------------------------- cumulative & state machine

#[test]
fn extended_obv_and_pvt_accumulate_signs_and_zero_volume_exactly() {
    let closes = [10.0, 11.0, 11.0, 9.0, 12.0, 12.0, 8.0];
    let volumes = [100.0, 200.0, 300.0, 400.0, 500.0, 0.0, 50.0];
    let bars: Vec<Bar> = closes
        .iter()
        .zip(volumes.iter())
        .enumerate()
        .map(|(i, (close, volume))| {
            bar(
                1_700_000_000_000 + i as i64 * 60_000,
                *close,
                close + 0.5,
                close - 0.5,
                *close,
                *volume,
            )
        })
        .collect();
    let series = series_from(&bars);
    let obv = create_indicator(&IndicatorKey::obv(2))
        .unwrap()
        .recompute_all(&series);
    let expected_obv = [0.0, 200.0, 200.0, -200.0, 300.0, 300.0, 250.0];
    for (i, expected) in expected_obv.iter().enumerate() {
        assert!((obv[0][i] - expected).abs() < 1e-12, "OBV index {i}");
    }
    let expected_ma = [100.0, 200.0, 0.0, 50.0, 300.0, 275.0];
    for (offset, expected) in expected_ma.iter().enumerate() {
        assert!(
            (obv[1][offset + 1] - expected).abs() < 1e-12,
            "MAOBV index {}",
            offset + 1
        );
    }
    let pvt = create_indicator(&IndicatorKey::pvt())
        .unwrap()
        .recompute_all(&series);
    assert_eq!(pvt[0][0], 0.0);
    assert!((pvt[0][1] - 20.0).abs() < 1e-12);
    assert!((pvt[0][2] - 20.0).abs() < 1e-12);
    let expected_3 = 20.0 + (9.0 - 11.0) / 11.0 * 400.0;
    assert!((pvt[0][3] - expected_3).abs() < 1e-12);
    let expected_4 = expected_3 + (12.0 - 9.0) / 9.0 * 500.0;
    assert!((pvt[0][4] - expected_4).abs() < 1e-12);
    assert!(
        (pvt[0][5] - expected_4).abs() < 1e-12,
        "zero volume adds nothing"
    );
    let expected_6 = expected_4 + (8.0 - 12.0) / 12.0 * 50.0;
    assert!((pvt[0][6] - expected_6).abs() < 1e-12);
    assert_matches_reference(&IndicatorKey::obv(2), &series);
    assert_matches_reference(&IndicatorKey::pvt(), &series);
}

#[test]
fn extended_sar_state_machine_matches_hand_trace_and_reversals() {
    let highs = [11.0, 12.0, 13.0, 12.5, 10.0, 11.0];
    let lows = [9.0, 10.0, 11.0, 8.0, 7.0, 8.0];
    let bars: Vec<Bar> = highs
        .iter()
        .zip(lows.iter())
        .enumerate()
        .map(|(i, (high, low))| {
            let close = (high + low) / 2.0;
            bar(
                1_700_000_000_000 + i as i64 * 60_000,
                close,
                *high,
                *low,
                close,
                10.0,
            )
        })
        .collect();
    let series = series_from(&bars);
    let out = create_indicator(&IndicatorKey::sar(2.0, 2.0, 20.0))
        .unwrap()
        .recompute_all(&series);
    let expected = [9.0, 9.0, 9.24, 13.0, 12.76, 12.5296];
    for (i, expected) in expected.iter().enumerate() {
        assert!(
            (out[0][i] - expected).abs() < 1e-12,
            "SAR index {i}: actual {} expected {expected}",
            out[0][i]
        );
    }
    assert_matches_reference(&IndicatorKey::sar(2.0, 2.0, 20.0), &series);
    assert_matches_reference(&IndicatorKey::sar(1.0, 3.0, 10.0), &series);

    // 长随机序列上验证多次翻转仍与参考一致且不使用历史数组。
    let long = series_from(&random_bars(600));
    for key in [
        IndicatorKey::sar(2.0, 2.0, 20.0),
        IndicatorKey::sar(1.0, 1.0, 5.0),
        IndicatorKey::sar(10.0, 4.0, 50.0),
    ] {
        assert_matches_reference(&key, &long);
    }
}

// ---------------------------------------------------------------- runtime lifecycle

#[test]
fn extended_runtime_append_forming_overwrite_and_rebuild_match_reference() {
    let base = random_bars(420);
    for key in extended_default_keys() {
        let context = key.display_name();
        let mut runtime = IndicatorRuntime::from_key(&key).expect("valid runtime key");
        let mut series = series_from(&base[50..180]);
        let stats = runtime.sync(&series);
        assert_eq!(
            stats,
            SyncStats {
                appended_closed: 130,
                forming_recomputed: false,
                rebuilt: false,
            },
            "{context}: initial sync"
        );
        assert_runtime_matches_reference(&runtime, &series, &format!("{context} initial"));

        let ts = base[180].ts;
        let price = base[180].close;
        assert_eq!(
            series.apply_tick(Tick {
                ts,
                price,
                volume_delta: 25.0,
            }),
            Ok(TickOutcome::StartedForming),
            "{context}: start forming"
        );
        let stats = runtime.sync(&series);
        assert_eq!(stats.appended_closed, 0, "{context}: forming only");
        assert!(stats.forming_recomputed);
        assert!(!stats.rebuilt);
        assert_eq!(runtime.closed_len(), 130);
        assert_eq!(runtime.len(), 131);
        assert_runtime_matches_reference(&runtime, &series, &format!("{context} forming"));

        for (round, next_price) in [price + 0.75, price - 0.4, price + 0.1]
            .into_iter()
            .enumerate()
        {
            assert_eq!(
                series.apply_tick(Tick {
                    ts,
                    price: next_price,
                    volume_delta: 5.0,
                }),
                Ok(TickOutcome::UpdatedForming),
                "{context}: forming overwrite {round}"
            );
            let stats = runtime.sync(&series);
            assert_eq!(stats.appended_closed, 0);
            assert!(stats.forming_recomputed);
            assert!(!stats.rebuilt);
            assert_eq!(runtime.len(), 131);
            assert_runtime_matches_reference(
                &runtime,
                &series,
                &format!("{context} forming round {round}"),
            );
        }

        // 下一根 closed 追加：旧 forming 晋升 + 新 bar，一次两行 closed。
        series
            .append_closed(base[181])
            .expect("append after forming");
        assert_eq!(series.len_closed(), 132);
        assert!(series.forming().is_none());
        let stats = runtime.sync(&series);
        assert_eq!(
            stats.appended_closed, 2,
            "{context}: promote forming + append"
        );
        assert!(!stats.forming_recomputed);
        assert!(!stats.rebuilt);
        assert_runtime_matches_reference(&runtime, &series, &format!("{context} append"));

        // 改写已提交最后一根 → rebuilt；等长历史。
        let mut rewritten_closed = series.closed().to_vec();
        if let Some(last) = rewritten_closed.last_mut() {
            last.close += 2.5;
            last.high = last.high.max(last.open).max(last.close) + 0.5;
        }
        let rewritten = series_from(&rewritten_closed);
        let stats = runtime.sync(&rewritten);
        assert!(stats.rebuilt, "{context}: tail rewrite rebuilds");
        assert_eq!(stats.appended_closed, 0);
        assert_runtime_matches_reference(&runtime, &rewritten, &format!("{context} rewrite"));

        // 历史缩短 → rebuilt。
        let shrunk = series_from(&rewritten_closed[..110]);
        let stats = runtime.sync(&shrunk);
        assert!(stats.rebuilt, "{context}: shrink rebuilds");
        assert_eq!(runtime.len(), 110);
        assert_runtime_matches_reference(&runtime, &shrunk, &format!("{context} shrink"));

        // 历史前插（epoch 变化）→ rebuilt。
        let mut prepended = series_from(&base[50..200]);
        assert_eq!(
            prepended.prepend_closed(base[20..50].iter().copied()),
            Ok(30),
            "{context}: prepend"
        );
        let stats = runtime.sync(&prepended);
        assert!(stats.rebuilt, "{context}: epoch change rebuilds");
        assert_runtime_matches_reference(&runtime, &prepended, &format!("{context} prepend"));
    }
}

// ---------------------------------------------------------------- parameter dialog reachability

#[test]
fn extended_param_dialogs_roundtrip_defaults_and_validation() {
    for key in extended_default_keys() {
        let mut dialog = match ParamDialog::try_new(IndicatorId(9), key.clone()) {
            Some(dialog) => dialog,
            None => {
                assert_eq!(key.kind, IndicatorKind::Pvt);
                continue;
            }
        };
        assert_eq!(dialog.kind(), Some(key.kind));
        assert_eq!(dialog.title(), format!("指标参数 · {}", key.kind.name()));
        assert_eq!(dialog.labels(), key.kind.param_labels());
        assert_eq!(dialog.fields().len(), key.kind.param_count());
        assert_eq!(dialog.active_field(), Some(0));
        assert_eq!(dialog.confirm(), Ok(key.clone()));
    }
    let mut sar = ParamDialog::new(
        IndicatorId(3),
        IndicatorKey::default_for(IndicatorKind::Sar),
    );
    assert_eq!(
        sar.fields().iter().map(String::as_str).collect::<Vec<_>>(),
        vec!["2", "2", "20"]
    );
    assert!(sar.activate_field(2));
    while !sar.fields()[2].is_empty() {
        assert!(sar.backspace());
    }
    for ch in "201".chars() {
        assert!(sar.input_char(ch));
    }
    assert!(sar.confirm().is_err());
    assert!(sar.error().is_some());
    assert_eq!(
        sar.key_input(Key::Escape, None),
        DialogKeyOutcome::Cancelled
    );
}
