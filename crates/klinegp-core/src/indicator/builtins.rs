//! 内置指标（既有 7 个与新增 18 个）的增量状态与独立全量参考算法。
//!
//! 本文件承载既有 7 个指标的实现与统一分派；新增 18 个指标的状态在
//! `extended`、独立参考在 `extended_ref`。

use std::collections::VecDeque;

use smol_str::SmolStr;

use super::extended;
use super::extended_ref;
use super::key::{IndicatorKey, IndicatorKind};
use super::trait_def::{Indicator, IndicatorState, OutputColor, OutputDraw, OutputId, OutputSpec};
use crate::data::{Bar, Series};

/// 把所有输出槽先填为 NaN；各状态只在有值时覆写。
fn fill_nan(out: &mut [f64]) {
    for value in out.iter_mut() {
        *value = f64::NAN;
    }
}

/// 带 Neumaier 补偿的浮点累加器，用于抑制长时间滑动窗口的 Σx² 舍入漂移。
#[derive(Clone, Copy, Debug, Default)]
struct CompensatedSum {
    sum: f64,
    compensation: f64,
}

impl CompensatedSum {
    fn add(&mut self, value: f64) {
        let updated = self.sum + value;
        if self.sum.abs() >= value.abs() {
            self.compensation += (self.sum - updated) + value;
        } else {
            self.compensation += (value - updated) + self.sum;
        }
        self.sum = updated;
    }

    fn total(&self) -> f64 {
        self.sum + self.compensation
    }
}

/// 按顺序构造一个输出元数据。
fn spec(
    index: usize,
    name: impl Into<SmolStr>,
    draw: OutputDraw,
    color: OutputColor,
) -> OutputSpec {
    OutputSpec {
        id: OutputId(index),
        name: name.into(),
        draw,
        color,
    }
}

/// RSI 递推值（Wilder 平均增益/亏损 → 0..100）；三种边界先于一般公式处理。
fn rsi_from_averages(avg_gain: f64, avg_loss: f64) -> f64 {
    if avg_loss == 0.0 {
        if avg_gain == 0.0 { 50.0 } else { 100.0 }
    } else if avg_gain == 0.0 {
        0.0
    } else {
        100.0 - 100.0 / (1.0 + avg_gain / avg_loss)
    }
}

// ---------------------------------------------------------------------------
// 增量状态
// ---------------------------------------------------------------------------

/// MA 增量状态：n 格环形缓冲 + 滑动和。
#[derive(Clone)]
struct MaState {
    window: usize,
    ring: Vec<f64>,
    next: usize,
    filled: usize,
    sum: f64,
}

impl MaState {
    fn new(window: usize) -> Self {
        let window = window.max(1);
        Self {
            window,
            ring: vec![0.0; window],
            next: 0,
            filled: 0,
            sum: 0.0,
        }
    }
}

impl IndicatorState for MaState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let close = bar.close;
        if self.filled < self.window {
            self.ring[self.next] = close;
            self.next = (self.next + 1) % self.window;
            self.filled += 1;
            self.sum += close;
        } else {
            let old = self.ring[self.next];
            self.ring[self.next] = close;
            self.next = (self.next + 1) % self.window;
            self.sum += close - old;
        }
        if self.filled == self.window
            && let Some(slot) = out.first_mut()
        {
            *slot = self.sum / self.window as f64;
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

/// EMA 增量状态：保存上一根 EMA 与平滑系数。
#[derive(Clone)]
struct EmaState {
    alpha: f64,
    prev: f64,
    initialized: bool,
}

impl EmaState {
    fn new(period: usize) -> Self {
        Self {
            alpha: 2.0 / (period as f64 + 1.0),
            prev: 0.0,
            initialized: false,
        }
    }
}

impl IndicatorState for EmaState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let close = bar.close;
        if !self.initialized {
            self.prev = close;
            self.initialized = true;
        } else {
            self.prev += self.alpha * (close - self.prev);
        }
        if let Some(slot) = out.first_mut() {
            *slot = self.prev;
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

/// VOL 增量状态：无状态，直接输出 bar.volume。
#[derive(Clone, Copy)]
struct VolState;

impl IndicatorState for VolState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        if let Some(slot) = out.first_mut() {
            *slot = bar.volume;
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(*self)
    }
}

/// MACD 增量状态：两条 EMA、DEA 前值与信号平滑系数。
#[derive(Clone)]
struct MacdState {
    fast_alpha: f64,
    slow_alpha: f64,
    signal_alpha: f64,
    ef: f64,
    es: f64,
    dea: f64,
    initialized: bool,
}

impl MacdState {
    fn new(fast: usize, slow: usize, signal: usize) -> Self {
        Self {
            fast_alpha: 2.0 / (fast as f64 + 1.0),
            slow_alpha: 2.0 / (slow as f64 + 1.0),
            signal_alpha: 2.0 / (signal as f64 + 1.0),
            ef: 0.0,
            es: 0.0,
            dea: 0.0,
            initialized: false,
        }
    }
}

impl IndicatorState for MacdState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let close = bar.close;
        if !self.initialized {
            self.ef = close;
            self.es = close;
            self.dea = 0.0;
            self.initialized = true;
        } else {
            self.ef += self.fast_alpha * (close - self.ef);
            self.es += self.slow_alpha * (close - self.es);
            let dif = self.ef - self.es;
            self.dea += self.signal_alpha * (dif - self.dea);
        }
        let dif = self.ef - self.es;
        let hist = 2.0 * (dif - self.dea);
        if let Some(slot) = out.get_mut(0) {
            *slot = dif;
        }
        if let Some(slot) = out.get_mut(1) {
            *slot = self.dea;
        }
        if let Some(slot) = out.get_mut(2) {
            *slot = hist;
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

/// BOLL 增量状态：环形缓冲 + 滑动 Σx 与 Σx²（总体标准差）。
#[derive(Clone)]
struct BollState {
    window: usize,
    k: f64,
    ring: Vec<f64>,
    next: usize,
    filled: usize,
    sum: CompensatedSum,
    sum_sq: CompensatedSum,
}

impl BollState {
    fn new(window: usize, k: f64) -> Self {
        let window = window.max(1);
        Self {
            window,
            k,
            ring: vec![0.0; window],
            next: 0,
            filled: 0,
            sum: CompensatedSum::default(),
            sum_sq: CompensatedSum::default(),
        }
    }

    fn write_band(&self, out: &mut [f64]) {
        let n = self.window as f64;
        let mean = self.sum.total() / n;
        let variance = self.sum_sq.total() / n - mean * mean;
        let std = variance.max(0.0).sqrt();
        if let Some(slot) = out.get_mut(0) {
            *slot = mean;
        }
        if let Some(slot) = out.get_mut(1) {
            *slot = mean + self.k * std;
        }
        if let Some(slot) = out.get_mut(2) {
            *slot = mean - self.k * std;
        }
    }
}

impl IndicatorState for BollState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let close = bar.close;
        if self.filled < self.window {
            self.ring[self.next] = close;
            self.next = (self.next + 1) % self.window;
            self.filled += 1;
            self.sum.add(close);
            self.sum_sq.add(close * close);
        } else {
            let old = self.ring[self.next];
            self.ring[self.next] = close;
            self.next = (self.next + 1) % self.window;
            self.sum.add(close);
            self.sum.add(-old);
            self.sum_sq.add(close * close);
            self.sum_sq.add(-old * old);
        }
        if self.filled == self.window {
            self.write_band(out);
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

/// KDJ 增量状态：high/low 各一个单调队列（存 0 基 bar 下标与值）与 K/D 前值。
#[derive(Clone)]
struct KdjState {
    n: usize,
    k_smooth: f64,
    d_smooth: f64,
    highs: VecDeque<(usize, f64)>,
    lows: VecDeque<(usize, f64)>,
    seen: usize,
    k_prev: f64,
    d_prev: f64,
}

impl KdjState {
    fn new(n: usize, k_smooth: u32, d_smooth: u32) -> Self {
        Self {
            n: n.max(1),
            k_smooth: k_smooth as f64,
            d_smooth: d_smooth as f64,
            highs: VecDeque::new(),
            lows: VecDeque::new(),
            seen: 0,
            k_prev: 50.0,
            d_prev: 50.0,
        }
    }
}

impl IndicatorState for KdjState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let index = self.seen;

        while matches!(self.highs.back(), Some(&(_, value)) if value <= bar.high) {
            self.highs.pop_back();
        }
        self.highs.push_back((index, bar.high));
        while matches!(self.lows.back(), Some(&(_, value)) if value >= bar.low) {
            self.lows.pop_back();
        }
        self.lows.push_back((index, bar.low));

        while matches!(self.highs.front(), Some(&(i, _)) if i + self.n <= index) {
            self.highs.pop_front();
        }
        while matches!(self.lows.front(), Some(&(i, _)) if i + self.n <= index) {
            self.lows.pop_front();
        }

        self.seen += 1;
        if self.seen < self.n {
            return;
        }
        let hhv = self.highs.front().map_or(bar.high, |&(_, value)| value);
        let llv = self.lows.front().map_or(bar.low, |&(_, value)| value);
        let denominator = hhv - llv;
        let rsv = if denominator == 0.0 {
            0.0
        } else {
            (bar.close - llv) / denominator * 100.0
        };
        let k = ((self.k_smooth - 1.0) * self.k_prev + rsv) / self.k_smooth;
        let d = ((self.d_smooth - 1.0) * self.d_prev + k) / self.d_smooth;
        let j = 3.0 * k - 2.0 * d;
        self.k_prev = k;
        self.d_prev = d;
        if let Some(slot) = out.get_mut(0) {
            *slot = k;
        }
        if let Some(slot) = out.get_mut(1) {
            *slot = d;
        }
        if let Some(slot) = out.get_mut(2) {
            *slot = j;
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

/// 单周期 RSI 增量状态：前 p 个 delta 累积算术平均，之后 Wilder 平滑。
#[derive(Clone)]
struct RsiStream {
    period: usize,
    prev_close: f64,
    has_prev: bool,
    samples: usize,
    sum_gain: f64,
    sum_loss: f64,
    avg_gain: f64,
    avg_loss: f64,
    ready: bool,
}

impl RsiStream {
    fn new(period: usize) -> Self {
        Self {
            period: period.max(1),
            prev_close: 0.0,
            has_prev: false,
            samples: 0,
            sum_gain: 0.0,
            sum_loss: 0.0,
            avg_gain: 0.0,
            avg_loss: 0.0,
            ready: false,
        }
    }

    /// 推进一根 close；尚未到首个有效下标时返回 None。
    fn step_close(&mut self, close: f64) -> Option<f64> {
        if !self.has_prev {
            self.prev_close = close;
            self.has_prev = true;
            return None;
        }
        let delta = close - self.prev_close;
        self.prev_close = close;
        let gain = delta.max(0.0);
        let loss = (-delta).max(0.0);
        let period_f = self.period as f64;
        if !self.ready {
            self.samples += 1;
            self.sum_gain += gain;
            self.sum_loss += loss;
            if self.samples < self.period {
                return None;
            }
            self.avg_gain = self.sum_gain / period_f;
            self.avg_loss = self.sum_loss / period_f;
            self.ready = true;
        } else {
            self.avg_gain = (self.avg_gain * (period_f - 1.0) + gain) / period_f;
            self.avg_loss = (self.avg_loss * (period_f - 1.0) + loss) / period_f;
        }
        Some(rsi_from_averages(self.avg_gain, self.avg_loss))
    }
}

/// 三周期 RSI 增量状态。
#[derive(Clone)]
struct RsiState {
    streams: [RsiStream; 3],
}

impl RsiState {
    fn new(periods: [usize; 3]) -> Self {
        Self {
            streams: [
                RsiStream::new(periods[0]),
                RsiStream::new(periods[1]),
                RsiStream::new(periods[2]),
            ],
        }
    }
}

impl IndicatorState for RsiState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        for (index, stream) in self.streams.iter_mut().enumerate() {
            if let Some(value) = stream.step_close(bar.close)
                && let Some(slot) = out.get_mut(index)
            {
                *slot = value;
            }
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

// ---------------------------------------------------------------------------
// 独立的全量参考实现（不调用状态机 step）
// ---------------------------------------------------------------------------

fn all_bars(series: &Series) -> Vec<Bar> {
    let mut bars: Vec<Bar> = series.closed().to_vec();
    if let Some(forming) = series.forming() {
        bars.push(*forming);
    }
    bars
}

fn recompute_ma(bars: &[Bar], period: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut out = vec![f64::NAN; len];
    if period >= 1 {
        for i in (period - 1)..len {
            let start = i + 1 - period;
            let mut sum = 0.0;
            for bar in &bars[start..=i] {
                sum += bar.close;
            }
            out[i] = sum / period as f64;
        }
    }
    vec![out]
}

fn recompute_ema(bars: &[Bar], period: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut out = vec![f64::NAN; len];
    if period >= 1 && len > 0 {
        let alpha = 2.0 / (period as f64 + 1.0);
        let mut ema = bars[0].close;
        out[0] = ema;
        for i in 1..len {
            ema += alpha * (bars[i].close - ema);
            out[i] = ema;
        }
    }
    vec![out]
}

fn recompute_vol(bars: &[Bar]) -> Vec<Vec<f64>> {
    vec![bars.iter().map(|bar| bar.volume).collect()]
}

fn recompute_macd(bars: &[Bar], fast: usize, slow: usize, signal: usize) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut difs = vec![f64::NAN; len];
    let mut deas = vec![f64::NAN; len];
    let mut hist = vec![f64::NAN; len];
    if len > 0 {
        let fast_alpha = 2.0 / (fast as f64 + 1.0);
        let slow_alpha = 2.0 / (slow as f64 + 1.0);
        let signal_alpha = 2.0 / (signal as f64 + 1.0);
        let mut ef = bars[0].close;
        let mut es = bars[0].close;
        let mut dea = 0.0;
        for i in 0..len {
            if i > 0 {
                ef += fast_alpha * (bars[i].close - ef);
                es += slow_alpha * (bars[i].close - es);
            }
            let dif = ef - es;
            if i == 0 {
                dea = dif;
            } else {
                dea += signal_alpha * (dif - dea);
            }
            difs[i] = dif;
            deas[i] = dea;
            hist[i] = 2.0 * (dif - dea);
        }
    }
    vec![difs, deas, hist]
}

fn recompute_boll(bars: &[Bar], period: usize, k: f64) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut mid = vec![f64::NAN; len];
    let mut upper = vec![f64::NAN; len];
    let mut lower = vec![f64::NAN; len];
    if period >= 1 {
        for i in (period - 1)..len {
            let start = i + 1 - period;
            let window = &bars[start..=i];
            let mean: f64 = window.iter().map(|bar| bar.close).sum::<f64>() / period as f64;
            let variance: f64 = window
                .iter()
                .map(|bar| {
                    let delta = bar.close - mean;
                    delta * delta
                })
                .sum::<f64>()
                / period as f64;
            let std = variance.max(0.0).sqrt();
            mid[i] = mean;
            upper[i] = mean + k * std;
            lower[i] = mean - k * std;
        }
    }
    vec![mid, upper, lower]
}

fn recompute_kdj(bars: &[Bar], n: usize, k_smooth: u32, d_smooth: u32) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut ks = vec![f64::NAN; len];
    let mut ds = vec![f64::NAN; len];
    let mut js = vec![f64::NAN; len];
    let mut k_prev = 50.0_f64;
    let mut d_prev = 50.0_f64;
    if n >= 1 {
        for i in (n - 1)..len {
            let start = i + 1 - n;
            let mut hhv = f64::NEG_INFINITY;
            let mut llv = f64::INFINITY;
            for bar in &bars[start..=i] {
                hhv = hhv.max(bar.high);
                llv = llv.min(bar.low);
            }
            let denominator = hhv - llv;
            let rsv = if denominator == 0.0 {
                0.0
            } else {
                (bars[i].close - llv) / denominator * 100.0
            };
            let k = ((k_smooth as f64 - 1.0) * k_prev + rsv) / k_smooth as f64;
            let d = ((d_smooth as f64 - 1.0) * d_prev + k) / d_smooth as f64;
            let j = 3.0 * k - 2.0 * d;
            k_prev = k;
            d_prev = d;
            ks[i] = k;
            ds[i] = d;
            js[i] = j;
        }
    }
    vec![ks, ds, js]
}

fn recompute_rsi(bars: &[Bar], periods: [usize; 3]) -> Vec<Vec<f64>> {
    let len = bars.len();
    let mut outputs = Vec::with_capacity(3);
    for period in periods {
        let mut out = vec![f64::NAN; len];
        if period >= 1 && len > period {
            let mut gains = Vec::with_capacity(len - 1);
            let mut losses = Vec::with_capacity(len - 1);
            for i in 1..len {
                let delta = bars[i].close - bars[i - 1].close;
                gains.push(delta.max(0.0));
                losses.push((-delta).max(0.0));
            }
            let period_f = period as f64;
            let mut avg_gain: f64 = gains[..period].iter().sum::<f64>() / period_f;
            let mut avg_loss: f64 = losses[..period].iter().sum::<f64>() / period_f;
            out[period] = rsi_from_averages(avg_gain, avg_loss);
            for (i, slot) in out.iter_mut().enumerate().skip(period + 1) {
                let delta_index = i - 1;
                avg_gain = (avg_gain * (period_f - 1.0) + gains[delta_index]) / period_f;
                avg_loss = (avg_loss * (period_f - 1.0) + losses[delta_index]) / period_f;
                *slot = rsi_from_averages(avg_gain, avg_loss);
            }
        }
        outputs.push(out);
    }
    outputs
}

// ---------------------------------------------------------------------------
// 内置指标对象
// ---------------------------------------------------------------------------

/// 全部内置指标共用的对象：键、输出元数据与 warmup。
struct BuiltinIndicator {
    key: IndicatorKey,
    outputs: Vec<OutputSpec>,
    warmup: usize,
}

impl BuiltinIndicator {
    fn from_valid_key(key: IndicatorKey) -> Self {
        let params = key.params.as_slice();
        let (outputs, warmup) = match key.kind {
            IndicatorKind::Ma => {
                let n = params[0] as usize;
                (
                    vec![spec(0, "MA", OutputDraw::Line, OutputColor::Palette(0))],
                    n - 1,
                )
            }
            IndicatorKind::Ema => (
                vec![spec(0, "EMA", OutputDraw::Line, OutputColor::Palette(0))],
                0,
            ),
            IndicatorKind::Vol => (
                vec![spec(0, "VOL", OutputDraw::Histogram, OutputColor::Volume)],
                0,
            ),
            IndicatorKind::Macd => (
                vec![
                    spec(0, "DIF", OutputDraw::Line, OutputColor::Palette(0)),
                    spec(1, "DEA", OutputDraw::Line, OutputColor::Palette(1)),
                    spec(2, "MACD", OutputDraw::Histogram, OutputColor::Sign),
                ],
                0,
            ),
            IndicatorKind::Boll => {
                let n = params[0] as usize;
                (
                    vec![
                        spec(0, "MID", OutputDraw::Line, OutputColor::Palette(0)),
                        spec(1, "UPPER", OutputDraw::Line, OutputColor::Palette(1)),
                        spec(2, "LOWER", OutputDraw::Line, OutputColor::Palette(2)),
                    ],
                    n - 1,
                )
            }
            IndicatorKind::Kdj => {
                let n = params[0] as usize;
                (
                    vec![
                        spec(0, "K", OutputDraw::Line, OutputColor::Palette(0)),
                        spec(1, "D", OutputDraw::Line, OutputColor::Palette(1)),
                        spec(2, "J", OutputDraw::Line, OutputColor::Palette(2)),
                    ],
                    n - 1,
                )
            }
            IndicatorKind::Rsi => {
                let periods = [params[0] as usize, params[1] as usize, params[2] as usize];
                let min_period = periods.iter().min().copied().unwrap_or(1);
                let outputs = periods
                    .iter()
                    .enumerate()
                    .map(|(index, period)| {
                        spec(
                            index,
                            format!("RSI{period}"),
                            OutputDraw::Line,
                            OutputColor::Palette(index as u8),
                        )
                    })
                    .collect();
                (outputs, min_period.saturating_sub(1))
            }
            other => extended::metadata(other, params),
        };
        Self {
            key,
            outputs,
            warmup,
        }
    }

    fn param_u32(&self, index: usize) -> u32 {
        self.key
            .params
            .as_slice()
            .get(index)
            .copied()
            .unwrap_or(1.0) as u32
    }

    fn param_f64(&self, index: usize) -> f64 {
        self.key
            .params
            .as_slice()
            .get(index)
            .copied()
            .unwrap_or(1.0)
    }

    fn rsi_periods(&self) -> [usize; 3] {
        [
            self.param_u32(0) as usize,
            self.param_u32(1) as usize,
            self.param_u32(2) as usize,
        ]
    }
}

impl Indicator for BuiltinIndicator {
    fn key(&self) -> IndicatorKey {
        self.key.clone()
    }

    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.warmup
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        match self.key.kind {
            IndicatorKind::Ma => Box::new(MaState::new(self.param_u32(0) as usize)),
            IndicatorKind::Ema => Box::new(EmaState::new(self.param_u32(0) as usize)),
            IndicatorKind::Vol => Box::new(VolState),
            IndicatorKind::Macd => Box::new(MacdState::new(
                self.param_u32(0) as usize,
                self.param_u32(1) as usize,
                self.param_u32(2) as usize,
            )),
            IndicatorKind::Boll => Box::new(BollState::new(
                self.param_u32(0) as usize,
                self.param_f64(1),
            )),
            IndicatorKind::Kdj => Box::new(KdjState::new(
                self.param_u32(0) as usize,
                self.param_u32(1),
                self.param_u32(2),
            )),
            IndicatorKind::Rsi => Box::new(RsiState::new(self.rsi_periods())),
            other => extended::create_state(other, self.key.params.as_slice()),
        }
    }

    fn recompute_all(&self, series: &Series) -> Vec<Vec<f64>> {
        let bars = all_bars(series);
        match self.key.kind {
            IndicatorKind::Ma => recompute_ma(&bars, self.param_u32(0) as usize),
            IndicatorKind::Ema => recompute_ema(&bars, self.param_u32(0) as usize),
            IndicatorKind::Vol => recompute_vol(&bars),
            IndicatorKind::Macd => recompute_macd(
                &bars,
                self.param_u32(0) as usize,
                self.param_u32(1) as usize,
                self.param_u32(2) as usize,
            ),
            IndicatorKind::Boll => {
                recompute_boll(&bars, self.param_u32(0) as usize, self.param_f64(1))
            }
            IndicatorKind::Kdj => recompute_kdj(
                &bars,
                self.param_u32(0) as usize,
                self.param_u32(1),
                self.param_u32(2),
            ),
            IndicatorKind::Rsi => recompute_rsi(&bars, self.rsi_periods()),
            other => {
                extended_ref::recompute(other, self.key.params.as_slice(), &bars, series.turnover())
            }
        }
    }
}

/// 按参数键创建内置指标；`key.validate()` 失败返回 `None`。
pub fn create_indicator(key: &IndicatorKey) -> Option<Box<dyn Indicator>> {
    if key.validate().is_err() {
        return None;
    }
    Some(Box::new(BuiltinIndicator::from_valid_key(key.clone())))
}
