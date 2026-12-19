//! 新增 18 个内置指标的独立全量参考实现（按定义逐窗口计算，不调用增量状态）。

use super::key::IndicatorKind;
use crate::data::Bar;

fn nan_vec(len: usize) -> Vec<f64> {
    vec![f64::NAN; len]
}

fn mean_of(slice: &[f64]) -> f64 {
    let mut sum = 0.0;
    for value in slice {
        sum += *value;
    }
    sum / slice.len() as f64
}

fn ref_sma(bars: &[Bar], n: usize, m: f64) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut out = nan_vec(len);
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

fn ref_bbi(bars: &[Bar], periods: [usize; 4]) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut out = nan_vec(len);
    let max_period = periods.iter().copied().max().unwrap_or(1);
    for i in 0..len {
        if i + 1 < max_period {
            continue;
        }
        let mut total = 0.0;
        for period in periods {
            let mut sum = 0.0;
            for bar in &bars[i + 1 - period..=i] {
                sum += bar.close;
            }
            total += sum / period as f64;
        }
        out[i] = total / 4.0;
    }
    vec![out]
}

fn ref_bias(bars: &[Bar], periods: [usize; 3]) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut outputs = vec![nan_vec(len); 3];
    for (index, period) in periods.into_iter().enumerate() {
        for i in 0..len {
            if i + 1 < period {
                continue;
            }
            let mut sum = 0.0;
            for bar in &bars[i + 1 - period..=i] {
                sum += bar.close;
            }
            let mean = sum / period as f64;
            if mean != 0.0 {
                outputs[index][i] = (bars[i].close - mean) / mean * 100.0;
            }
        }
    }
    outputs
}

fn ref_brar(bars: &[Bar], n: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut br = nan_vec(len);
    let mut ar = nan_vec(len);
    for i in 0..len {
        if i + 1 < n {
            continue;
        }
        let (mut hcy, mut cyl, mut ho, mut ol) = (0.0, 0.0, 0.0, 0.0);
        for j in (i + 1 - n)..=i {
            let prev_close = if j == 0 {
                bars[0].close
            } else {
                bars[j - 1].close
            };
            hcy += bars[j].high - prev_close;
            cyl += prev_close - bars[j].low;
            ho += bars[j].high - bars[j].open;
            ol += bars[j].open - bars[j].low;
        }
        br[i] = if cyl == 0.0 { 0.0 } else { hcy / cyl * 100.0 };
        ar[i] = if ol == 0.0 { 0.0 } else { ho / ol * 100.0 };
    }
    vec![br, ar]
}

fn ref_cci(bars: &[Bar], n: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut out = nan_vec(len);
    let tp: Vec<f64> = bars
        .iter()
        .map(|bar| (bar.high + bar.low + bar.close) / 3.0)
        .collect();
    for i in 0..len {
        if i + 1 < n {
            continue;
        }
        let window = &tp[i + 1 - n..=i];
        let ma = mean_of(window);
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

fn ref_dmi(bars: &[Bar], n: usize, m: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut pdi_out = nan_vec(len);
    let mut mdi_out = nan_vec(len);
    let mut adx_out = nan_vec(len);
    let mut adxr_out = nan_vec(len);
    let mut tr_sum = 0.0;
    let mut h_sum = 0.0;
    let mut l_sum = 0.0;
    let mut mtr = 0.0;
    let mut dmp = 0.0;
    let mut dmm = 0.0;
    let mut dx_sum = 0.0;
    let mut adx = 0.0;
    let n_f = n as f64;
    for i in 0..len {
        let prev = if i == 0 { &bars[0] } else { &bars[i - 1] };
        let bar = &bars[i];
        let hl = bar.high - bar.low;
        let hcy = (bar.high - prev.close).abs();
        let lcy = (prev.close - bar.low).abs();
        let tr = hl.max(hcy).max(lcy);
        let hhy = bar.high - prev.high;
        let lyl = prev.low - bar.low;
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

fn ref_cr(bars: &[Bar], n: usize, periods: [usize; 4]) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut outputs = vec![nan_vec(len); 5];
    let forwards = periods.map(|m| ((m as f64 / 2.5) + 1.0).ceil() as usize);
    let mut high_sum = 0.0;
    let mut low_sum = 0.0;
    let mut ma_sums = [0.0_f64; 4];
    let mut ma_lists: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::new());
    for i in 0..len {
        let prev = if i == 0 { &bars[0] } else { &bars[i - 1] };
        let prev_mid = (prev.high + prev.low) / 2.0;
        high_sum += (bars[i].high - prev_mid).max(0.0);
        low_sum += (prev_mid - bars[i].low).max(0.0);
        if i >= n {
            let out_bar = &bars[i - n];
            let out_prev = if i > n {
                &bars[i - n - 1]
            } else {
                &bars[i - n]
            };
            let out_prev_mid = (out_prev.high + out_prev.low) / 2.0;
            high_sum -= (out_bar.high - out_prev_mid).max(0.0);
            low_sum -= (out_prev_mid - out_bar.low).max(0.0);
        }
        if i >= n - 1 {
            let cr = if low_sum == 0.0 {
                0.0
            } else {
                high_sum / low_sum * 100.0
            };
            outputs[0][i] = cr;
            for k in 0..4 {
                let m = periods[k];
                ma_sums[k] += cr;
                if i >= n + m - 2 {
                    ma_lists[k].push(ma_sums[k] / m as f64);
                    let forward = forwards[k];
                    let list_len = ma_lists[k].len();
                    if i >= n + m + forward - 3 && list_len > forward {
                        outputs[k + 1][i] = ma_lists[k][list_len - 1 - forward];
                    }
                    ma_sums[k] -= outputs[0][i - (m - 1)];
                }
            }
        }
    }
    outputs
}

fn ref_psy(bars: &[Bar], n: usize, m: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut psy_out = nan_vec(len);
    let mut ma_out = nan_vec(len);
    let mut flags = vec![0.0; len];
    for i in 0..len {
        let prev_close = if i == 0 {
            bars[0].close
        } else {
            bars[i - 1].close
        };
        flags[i] = if bars[i].close > prev_close { 1.0 } else { 0.0 };
    }
    for i in 0..len {
        if i + 1 < n {
            continue;
        }
        let mut up_count = 0.0;
        for flag in &flags[i + 1 - n..=i] {
            up_count += *flag;
        }
        psy_out[i] = up_count / n as f64 * 100.0;
        if i + 1 >= n + m - 1 {
            let mut sum = 0.0;
            for value in &psy_out[i + 1 - m..=i] {
                sum += *value;
            }
            ma_out[i] = sum / m as f64;
        }
    }
    vec![psy_out, ma_out]
}

fn ref_dma(bars: &[Bar], n1: usize, n2: usize, m: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut dma_out = nan_vec(len);
    let mut ama_out = nan_vec(len);
    let max_period = n1.max(n2);
    for i in 0..len {
        if i + 1 < max_period {
            continue;
        }
        let mut sum1 = 0.0;
        for bar in &bars[i + 1 - n1..=i] {
            sum1 += bar.close;
        }
        let mut sum2 = 0.0;
        for bar in &bars[i + 1 - n2..=i] {
            sum2 += bar.close;
        }
        let dma = sum1 / n1 as f64 - sum2 / n2 as f64;
        dma_out[i] = dma;
        if i + 1 >= max_period + m - 1 {
            let mut sum = 0.0;
            for value in &dma_out[i + 1 - m..=i] {
                sum += *value;
            }
            ama_out[i] = sum / m as f64;
        }
    }
    vec![dma_out, ama_out]
}

fn ref_trix(bars: &[Bar], n: usize, m: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut trix_out = nan_vec(len);
    let mut ma_out = nan_vec(len);
    let n_f = n as f64;
    let mut close_sum = 0.0;
    let mut ema1 = 0.0;
    let mut ema2 = 0.0;
    let mut ema1_sum = 0.0;
    let mut ema2_sum = 0.0;
    let mut old_tr = 0.0;
    for i in 0..len {
        let close = bars[i].close;
        close_sum += close;
        if i >= n - 1 {
            if i > n - 1 {
                ema1 = (2.0 * close + (n_f - 1.0) * ema1) / (n_f + 1.0);
            } else {
                ema1 = close_sum / n_f;
            }
            ema1_sum += ema1;
            if i >= 2 * n - 2 {
                if i > 2 * n - 2 {
                    ema2 = (2.0 * ema1 + (n_f - 1.0) * ema2) / (n_f + 1.0);
                } else {
                    ema2 = ema1_sum / n_f;
                }
                ema2_sum += ema2;
                if i >= 3 * n - 3 {
                    if i > 3 * n - 3 {
                        let tr = (2.0 * ema2 + (n_f - 1.0) * old_tr) / (n_f + 1.0);
                        trix_out[i] = if old_tr == 0.0 {
                            f64::NAN
                        } else {
                            (tr - old_tr) / old_tr * 100.0
                        };
                        old_tr = tr;
                    } else {
                        old_tr = ema2_sum / n_f;
                        trix_out[i] = 0.0;
                    }
                    if i >= 3 * n + m - 4 {
                        let mut sum = 0.0;
                        for value in &trix_out[i + 1 - m..=i] {
                            sum += *value;
                        }
                        ma_out[i] = sum / m as f64;
                    }
                }
            }
        }
    }
    vec![trix_out, ma_out]
}

fn ref_obv(bars: &[Bar], m: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut obv_out = nan_vec(len);
    let mut ma_out = nan_vec(len);
    let mut obv = 0.0;
    for i in 0..len {
        let prev_close = if i == 0 {
            bars[0].close
        } else {
            bars[i - 1].close
        };
        if bars[i].close < prev_close {
            obv -= bars[i].volume;
        } else if bars[i].close > prev_close {
            obv += bars[i].volume;
        }
        obv_out[i] = obv;
        if i + 1 >= m {
            let mut sum = 0.0;
            for value in &obv_out[i + 1 - m..=i] {
                sum += *value;
            }
            ma_out[i] = sum / m as f64;
        }
    }
    vec![obv_out, ma_out]
}

fn ref_vr(bars: &[Bar], n: usize, m: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut vr_out = nan_vec(len);
    let mut ma_out = nan_vec(len);
    for i in 0..len {
        if i + 1 < n {
            continue;
        }
        let (mut up, mut down, mut flat) = (0.0, 0.0, 0.0);
        for j in (i + 1 - n)..=i {
            let prev_close = if j == 0 {
                bars[0].close
            } else {
                bars[j - 1].close
            };
            if bars[j].close > prev_close {
                up += bars[j].volume;
            } else if bars[j].close < prev_close {
                down += bars[j].volume;
            } else {
                flat += bars[j].volume;
            }
        }
        let half_flat = flat / 2.0;
        vr_out[i] = if down + half_flat == 0.0 {
            0.0
        } else {
            (up + half_flat) / (down + half_flat) * 100.0
        };
        if i + 1 >= n + m - 1 {
            let mut sum = 0.0;
            for value in &vr_out[i + 1 - m..=i] {
                sum += *value;
            }
            ma_out[i] = sum / m as f64;
        }
    }
    vec![vr_out, ma_out]
}

fn ref_wr(bars: &[Bar], periods: [usize; 3]) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut outputs = vec![nan_vec(len); 3];
    for (index, period) in periods.into_iter().enumerate() {
        for i in 0..len {
            if i + 1 < period {
                continue;
            }
            let mut highest = f64::NEG_INFINITY;
            let mut lowest = f64::INFINITY;
            for bar in &bars[i + 1 - period..=i] {
                highest = highest.max(bar.high);
                lowest = lowest.min(bar.low);
            }
            let range = highest - lowest;
            outputs[index][i] = if range == 0.0 {
                0.0
            } else {
                (bars[i].close - highest) / range * 100.0
            };
        }
    }
    outputs
}

fn ref_mtm(bars: &[Bar], n: usize, m: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut mtm_out = nan_vec(len);
    let mut ma_out = nan_vec(len);
    for i in n..len {
        mtm_out[i] = bars[i].close - bars[i - n].close;
        if i + 1 >= n + m {
            let mut sum = 0.0;
            for value in &mtm_out[i + 1 - m..=i] {
                sum += *value;
            }
            ma_out[i] = sum / m as f64;
        }
    }
    vec![mtm_out, ma_out]
}

fn ref_sar(bars: &[Bar], start: f64, step: f64, max_af: f64) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut out = nan_vec(len);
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

fn ref_ao(bars: &[Bar], short: usize, long: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut out = nan_vec(len);
    let max_period = short.max(long);
    let mids: Vec<f64> = bars.iter().map(|bar| (bar.high + bar.low) / 2.0).collect();
    for i in 0..len {
        if i + 1 < max_period {
            continue;
        }
        let mut short_sum = 0.0;
        for value in &mids[i + 1 - short..=i] {
            short_sum += *value;
        }
        let mut long_sum = 0.0;
        for value in &mids[i + 1 - long..=i] {
            long_sum += *value;
        }
        out[i] = short_sum / short as f64 - long_sum / long as f64;
    }
    vec![out]
}

fn ref_roc(bars: &[Bar], n: usize, m: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut roc_out = nan_vec(len);
    let mut ma_out = nan_vec(len);
    for i in n..len {
        let ago_close = bars[i - n].close;
        roc_out[i] = if ago_close == 0.0 {
            0.0
        } else {
            (bars[i].close - ago_close) / ago_close * 100.0
        };
        if i + 1 >= n + m {
            let mut sum = 0.0;
            for value in &roc_out[i + 1 - m..=i] {
                sum += *value;
            }
            ma_out[i] = sum / m as f64;
        }
    }
    vec![roc_out, ma_out]
}

fn ref_pvt(bars: &[Bar]) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut out = nan_vec(len);
    let mut sum = 0.0;
    for i in 0..len {
        let prev_close = if i == 0 {
            bars[0].close
        } else {
            bars[i - 1].close
        };
        if prev_close != 0.0 {
            sum += (bars[i].close - prev_close) / prev_close * bars[i].volume;
        }
        out[i] = sum;
    }
    vec![out]
}

fn ref_emv(bars: &[Bar], n: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut emv_out = nan_vec(len);
    let mut ma_out = nan_vec(len);
    let mut sum = 0.0;
    let mut history: Vec<f64> = Vec::new();
    for i in 0..len {
        if i == 0 {
            continue;
        }
        let high = bars[i].high;
        let low = bars[i].low;
        let previous = &bars[i - 1];
        let distance = (high + low) / 2.0 - (previous.high + previous.low) / 2.0;
        let emv = if bars[i].volume == 0.0 || high - low == 0.0 {
            0.0
        } else {
            let ratio = bars[i].volume / 100_000_000.0 / (high - low);
            let value = distance / ratio;
            if value.is_finite() { value } else { f64::NAN }
        };
        emv_out[i] = emv;
        sum += emv;
        history.push(emv);
        if i >= n {
            ma_out[i] = sum / n as f64;
            sum -= history[i - n];
        }
    }
    vec![emv_out, ma_out]
}

fn ref_avp(bars: &[Bar], turnover: Option<&[f64]>) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut out = nan_vec(len);
    let mut total_turnover = 0.0;
    let mut total_volume = 0.0;
    for (i, bar) in bars.iter().enumerate() {
        total_turnover += turnover
            .and_then(|values| values.get(i))
            .copied()
            .filter(|value| value.is_finite() && *value >= 0.0)
            .unwrap_or(0.0);
        total_volume += bar.volume;
        if total_volume != 0.0 {
            out[i] = total_turnover / total_volume;
        }
    }
    vec![out]
}

/// 按参数切片计算新增指标的全量参考；对既有 7 个指标返回空结果（调用方只对新增分支调用）。
pub(super) fn recompute(
    kind: IndicatorKind,
    params: &[f64],
    bars: &[Bar],
    turnover: Option<&[f64]>,
) -> Vec<Vec<f64>> {
    use IndicatorKind as K;
    let p = |index: usize| -> f64 { params.get(index).copied().unwrap_or(1.0) };
    let u = |index: usize| -> usize { p(index).max(0.0) as usize };
    match kind {
        K::Sma => ref_sma(bars, u(0), p(1)),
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
        K::Sar => ref_sar(bars, p(0), p(1), p(2)),
        K::Ao => ref_ao(bars, u(0), u(1)),
        K::Roc => ref_roc(bars, u(0), u(1)),
        K::Pvt => ref_pvt(bars),
        K::Emv => ref_emv(bars, u(0)),
        K::Avp => ref_avp(bars, turnover),
        _ => Vec::new(),
    }
}
