//! 新增 18 个内置指标（不依赖 turnover）的增量状态与输出元数据。
//!
//! 每个状态只保存与参数成比例的窗口/递推量，`step` 不随历史长度增长。窗口类
//! 指标直接遍历当前窗口计算均值/极值，复杂度由参数而非数据长度决定。

use std::collections::VecDeque;

use super::key::IndicatorKind;
use super::trait_def::{IndicatorState, OutputColor, OutputDraw, OutputId, OutputSpec};
use crate::data::Bar;

fn fill_nan(out: &mut [f64]) {
    for value in out.iter_mut() {
        *value = f64::NAN;
    }
}

fn spec(index: usize, name: &str, draw: OutputDraw, color: OutputColor) -> OutputSpec {
    OutputSpec {
        id: OutputId(index),
        name: name.into(),
        draw,
        color,
    }
}

fn param_usize(params: &[f64], index: usize) -> usize {
    params.get(index).copied().unwrap_or(1.0).max(0.0) as usize
}

fn param_f64(params: &[f64], index: usize) -> f64 {
    params.get(index).copied().unwrap_or(1.0)
}

fn window_mean(window: &VecDeque<f64>, period: usize) -> f64 {
    let mut sum = 0.0;
    for value in window {
        sum += *value;
    }
    sum / period as f64
}

/// 新增指标的输出定义与 warmup。对既有 7 个指标返回空定义（调用方只对新增分支调用）。
pub(super) fn metadata(kind: IndicatorKind, params: &[f64]) -> (Vec<OutputSpec>, usize) {
    use IndicatorKind as K;
    use OutputColor::Palette;
    use OutputDraw::{Circle, Histogram, Line};
    match kind {
        K::Sma => {
            let n = param_usize(params, 0);
            (vec![spec(0, "SMA", Line, Palette(0))], n.saturating_sub(1))
        }
        K::Bbi => {
            let n = (0..4).map(|i| param_usize(params, i)).max().unwrap_or(1);
            (vec![spec(0, "BBI", Line, Palette(0))], n.saturating_sub(1))
        }
        K::Bias => {
            let periods: Vec<usize> = (0..3).map(|i| param_usize(params, i)).collect();
            let warmup = periods.iter().min().copied().unwrap_or(1).saturating_sub(1);
            let outputs = periods
                .iter()
                .enumerate()
                .map(|(i, period)| spec(i, &format!("BIAS{period}"), Line, Palette(i as u8)))
                .collect();
            (outputs, warmup)
        }
        K::Brar => {
            let n = param_usize(params, 0);
            (
                vec![
                    spec(0, "BR", Line, Palette(0)),
                    spec(1, "AR", Line, Palette(1)),
                ],
                n.saturating_sub(1),
            )
        }
        K::Cci => {
            let n = param_usize(params, 0);
            (vec![spec(0, "CCI", Line, Palette(0))], n.saturating_sub(1))
        }
        K::Dmi => {
            let n = param_usize(params, 0);
            (
                vec![
                    spec(0, "PDI", Line, Palette(0)),
                    spec(1, "MDI", Line, Palette(1)),
                    spec(2, "ADX", Line, Palette(2)),
                    spec(3, "ADXR", Line, Palette(3)),
                ],
                n.saturating_sub(1),
            )
        }
        K::Cr => {
            let n = param_usize(params, 0);
            (
                vec![
                    spec(0, "CR", Line, Palette(0)),
                    spec(1, "MA1", Line, Palette(1)),
                    spec(2, "MA2", Line, Palette(2)),
                    spec(3, "MA3", Line, Palette(3)),
                    spec(4, "MA4", Line, Palette(4)),
                ],
                n.saturating_sub(1),
            )
        }
        K::Psy => {
            let n = param_usize(params, 0);
            (
                vec![
                    spec(0, "PSY", Line, Palette(0)),
                    spec(1, "MAPSY", Line, Palette(1)),
                ],
                n.saturating_sub(1),
            )
        }
        K::Dma => {
            let n = param_usize(params, 0).max(param_usize(params, 1));
            (
                vec![
                    spec(0, "DMA", Line, Palette(0)),
                    spec(1, "AMA", Line, Palette(1)),
                ],
                n.saturating_sub(1),
            )
        }
        K::Trix => {
            let n = param_usize(params, 0);
            (
                vec![
                    spec(0, "TRIX", Line, Palette(0)),
                    spec(1, "MATRIX", Line, Palette(1)),
                ],
                (3 * n).saturating_sub(3),
            )
        }
        K::Obv => (
            vec![
                spec(0, "OBV", Line, Palette(0)),
                spec(1, "MAOBV", Line, Palette(1)),
            ],
            0,
        ),
        K::Vr => {
            let n = param_usize(params, 0);
            (
                vec![
                    spec(0, "VR", Line, Palette(0)),
                    spec(1, "MAVR", Line, Palette(1)),
                ],
                n.saturating_sub(1),
            )
        }
        K::Wr => {
            let n = (0..3).map(|i| param_usize(params, i)).min().unwrap_or(1);
            (
                vec![
                    spec(0, "WR1", Line, Palette(0)),
                    spec(1, "WR2", Line, Palette(1)),
                    spec(2, "WR3", Line, Palette(2)),
                ],
                n.saturating_sub(1),
            )
        }
        K::Mtm => {
            let n = param_usize(params, 0);
            (
                vec![
                    spec(0, "MTM", Line, Palette(0)),
                    spec(1, "MAMTM", Line, Palette(1)),
                ],
                n,
            )
        }
        K::Sar => (vec![spec(0, "SAR", Circle, OutputColor::Midpoint)], 0),
        K::Ao => {
            let n = param_usize(params, 0).max(param_usize(params, 1));
            (
                vec![spec(0, "AO", Histogram, OutputColor::Rising)],
                n.saturating_sub(1),
            )
        }
        K::Roc => {
            let n = param_usize(params, 0);
            (
                vec![
                    spec(0, "ROC", Line, Palette(0)),
                    spec(1, "MAROC", Line, Palette(1)),
                ],
                n,
            )
        }
        K::Pvt => (vec![spec(0, "PVT", Line, Palette(0))], 0),
        K::Emv => {
            let _ = param_usize(params, 0);
            (
                vec![
                    spec(0, "EMV", Line, Palette(0)),
                    spec(1, "MAEMV", Line, Palette(1)),
                ],
                1,
            )
        }
        K::Avp => (vec![spec(0, "AVP", Line, Palette(0))], 0),
        _ => (Vec::new(), 0),
    }
}

// ---------------------------------------------------------------------------
// 增量状态
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct SmaState {
    n: usize,
    m: f64,
    close_sum: f64,
    sma: f64,
    seen: usize,
}

impl SmaState {
    fn new(n: usize, m: f64) -> Self {
        Self {
            n: n.max(1),
            m,
            close_sum: 0.0,
            sma: 0.0,
            seen: 0,
        }
    }
}

impl IndicatorState for SmaState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let i = self.seen;
        let n = self.n;
        let close = bar.close;
        if i < n - 1 {
            self.close_sum += close;
            self.seen = i + 1;
            return;
        }
        if i == n - 1 {
            self.close_sum += close;
            self.sma = self.close_sum / n as f64;
        } else {
            let n_f = n as f64;
            self.sma = (close * self.m + self.sma * (n_f - self.m + 1.0)) / (n_f + 1.0);
        }
        self.seen = i + 1;
        if let Some(slot) = out.first_mut() {
            *slot = self.sma;
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct BbiState {
    periods: [usize; 4],
    windows: [VecDeque<f64>; 4],
}

impl BbiState {
    fn new(periods: [usize; 4]) -> Self {
        Self {
            periods: periods.map(|period| period.max(1)),
            windows: std::array::from_fn(|_| VecDeque::new()),
        }
    }
}

impl IndicatorState for BbiState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let close = bar.close;
        let mut ready = true;
        for (window, period) in self.windows.iter_mut().zip(self.periods.iter()) {
            window.push_back(close);
            if window.len() > *period {
                window.pop_front();
            }
            if window.len() < *period {
                ready = false;
            }
        }
        if ready {
            let mut total = 0.0;
            for (window, period) in self.windows.iter().zip(self.periods.iter()) {
                total += window_mean(window, *period);
            }
            if let Some(slot) = out.first_mut() {
                *slot = total / 4.0;
            }
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct BiasState {
    periods: [usize; 3],
    windows: [VecDeque<f64>; 3],
}

impl BiasState {
    fn new(periods: [usize; 3]) -> Self {
        Self {
            periods: periods.map(|period| period.max(1)),
            windows: std::array::from_fn(|_| VecDeque::new()),
        }
    }
}

impl IndicatorState for BiasState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let close = bar.close;
        for (index, (window, period)) in
            self.windows.iter_mut().zip(self.periods.iter()).enumerate()
        {
            window.push_back(close);
            if window.len() > *period {
                window.pop_front();
            }
            if window.len() == *period {
                let mean = window_mean(window, *period);
                if mean != 0.0
                    && let Some(slot) = out.get_mut(index)
                {
                    *slot = (close - mean) / mean * 100.0;
                }
            }
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone, Copy)]
struct BrarContribution {
    hcy: f64,
    cyl: f64,
    ho: f64,
    ol: f64,
}

#[derive(Clone)]
struct BrarState {
    n: usize,
    window: VecDeque<BrarContribution>,
    last_close: Option<f64>,
}

impl BrarState {
    fn new(n: usize) -> Self {
        Self {
            n: n.max(1),
            window: VecDeque::new(),
            last_close: None,
        }
    }
}

impl IndicatorState for BrarState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let prev_close = self.last_close.unwrap_or(bar.close);
        self.window.push_back(BrarContribution {
            hcy: bar.high - prev_close,
            cyl: prev_close - bar.low,
            ho: bar.high - bar.open,
            ol: bar.open - bar.low,
        });
        if self.window.len() > self.n {
            self.window.pop_front();
        }
        self.last_close = Some(bar.close);
        if self.window.len() < self.n {
            return;
        }
        let (mut hcy, mut cyl, mut ho, mut ol) = (0.0, 0.0, 0.0, 0.0);
        for item in &self.window {
            hcy += item.hcy;
            cyl += item.cyl;
            ho += item.ho;
            ol += item.ol;
        }
        if let Some(slot) = out.get_mut(0) {
            *slot = if cyl == 0.0 { 0.0 } else { hcy / cyl * 100.0 };
        }
        if let Some(slot) = out.get_mut(1) {
            *slot = if ol == 0.0 { 0.0 } else { ho / ol * 100.0 };
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct CciState {
    n: usize,
    window: VecDeque<f64>,
}

impl CciState {
    fn new(n: usize) -> Self {
        Self {
            n: n.max(1),
            window: VecDeque::new(),
        }
    }
}

impl IndicatorState for CciState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let tp = (bar.high + bar.low + bar.close) / 3.0;
        self.window.push_back(tp);
        if self.window.len() > self.n {
            self.window.pop_front();
        }
        if self.window.len() < self.n {
            return;
        }
        let ma = window_mean(&self.window, self.n);
        let mut deviation = 0.0;
        for value in &self.window {
            deviation += (*value - ma).abs();
        }
        let md = deviation / self.n as f64;
        if let Some(slot) = out.first_mut() {
            *slot = if md == 0.0 {
                0.0
            } else {
                (tp - ma) / md / 0.015
            };
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct DmiState {
    n: usize,
    m: usize,
    seen: usize,
    prev: Option<(f64, f64, f64)>,
    tr_sum: f64,
    h_sum: f64,
    l_sum: f64,
    mtr: f64,
    dmp: f64,
    dmm: f64,
    dx_sum: f64,
    adx: f64,
    adx_ring: VecDeque<f64>,
}

impl DmiState {
    fn new(n: usize, m: usize) -> Self {
        Self {
            n: n.max(1),
            m: m.max(1),
            seen: 0,
            prev: None,
            tr_sum: 0.0,
            h_sum: 0.0,
            l_sum: 0.0,
            mtr: 0.0,
            dmp: 0.0,
            dmm: 0.0,
            dx_sum: 0.0,
            adx: 0.0,
            adx_ring: VecDeque::new(),
        }
    }
}

impl IndicatorState for DmiState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let i = self.seen;
        let (prev_high, prev_low, prev_close) = self.prev.unwrap_or((bar.high, bar.low, bar.close));
        let hl = bar.high - bar.low;
        let hcy = (bar.high - prev_close).abs();
        let lcy = (prev_close - bar.low).abs();
        let tr = hl.max(hcy).max(lcy);
        let hhy = bar.high - prev_high;
        let lyl = prev_low - bar.low;
        let h = if hhy > 0.0 && hhy > lyl { hhy } else { 0.0 };
        let l = if lyl > 0.0 && lyl > hhy { lyl } else { 0.0 };
        self.tr_sum += tr;
        self.h_sum += h;
        self.l_sum += l;
        let n_f = self.n as f64;
        if i >= self.n - 1 {
            if i > self.n - 1 {
                self.mtr = self.mtr - self.mtr / n_f + tr;
                self.dmp = self.dmp - self.dmp / n_f + h;
                self.dmm = self.dmm - self.dmm / n_f + l;
            } else {
                self.mtr = self.tr_sum;
                self.dmp = self.h_sum;
                self.dmm = self.l_sum;
            }
            let pdi = if self.mtr != 0.0 {
                self.dmp * 100.0 / self.mtr
            } else {
                0.0
            };
            let mdi = if self.mtr != 0.0 {
                self.dmm * 100.0 / self.mtr
            } else {
                0.0
            };
            if let Some(slot) = out.get_mut(0) {
                *slot = pdi;
            }
            if let Some(slot) = out.get_mut(1) {
                *slot = mdi;
            }
            let dx = if mdi + pdi != 0.0 {
                (mdi - pdi).abs() / (mdi + pdi) * 100.0
            } else {
                0.0
            };
            self.dx_sum += dx;
            if i >= 2 * self.n - 2 {
                if i > 2 * self.n - 2 {
                    self.adx = (self.adx * (n_f - 1.0) + dx) / n_f;
                } else {
                    self.adx = self.dx_sum / n_f;
                }
                if let Some(slot) = out.get_mut(2) {
                    *slot = self.adx;
                }
                self.adx_ring.push_back(self.adx);
                if self.adx_ring.len() > self.m {
                    self.adx_ring.pop_front();
                }
                if self.adx_ring.len() == self.m
                    && let Some(&delayed) = self.adx_ring.front()
                    && let Some(slot) = out.get_mut(3)
                {
                    *slot = (delayed + self.adx) / 2.0;
                }
            }
        }
        self.prev = Some((bar.high, bar.low, bar.close));
        self.seen = i + 1;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct CrStream {
    m: usize,
    forward: usize,
    window: VecDeque<f64>,
    delay: VecDeque<f64>,
}

impl CrStream {
    fn new(m: usize) -> Self {
        let m = m.max(1);
        let forward = ((m as f64 / 2.5) + 1.0).ceil() as usize;
        Self {
            m,
            forward,
            window: VecDeque::new(),
            delay: VecDeque::new(),
        }
    }
}

#[derive(Clone)]
struct CrState {
    n: usize,
    window: VecDeque<(f64, f64)>,
    prev_mid: Option<f64>,
    streams: Vec<CrStream>,
}

impl CrState {
    fn new(n: usize, ma_periods: [usize; 4]) -> Self {
        Self {
            n: n.max(1),
            window: VecDeque::new(),
            prev_mid: None,
            streams: ma_periods.into_iter().map(CrStream::new).collect(),
        }
    }
}

impl IndicatorState for CrState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let mid = (bar.high + bar.low) / 2.0;
        let prev_mid = self.prev_mid.unwrap_or(mid);
        self.window.push_back((
            (bar.high - prev_mid).max(0.0),
            (prev_mid - bar.low).max(0.0),
        ));
        if self.window.len() > self.n {
            self.window.pop_front();
        }
        self.prev_mid = Some(mid);
        if self.window.len() < self.n {
            return;
        }
        let (mut high_sum, mut low_sum) = (0.0, 0.0);
        for (high, low) in &self.window {
            high_sum += *high;
            low_sum += *low;
        }
        let cr = if low_sum == 0.0 {
            0.0
        } else {
            high_sum / low_sum * 100.0
        };
        if let Some(slot) = out.get_mut(0) {
            *slot = cr;
        }
        for (index, stream) in self.streams.iter_mut().enumerate() {
            stream.window.push_back(cr);
            if stream.window.len() > stream.m {
                stream.window.pop_front();
            }
            if stream.window.len() < stream.m {
                continue;
            }
            let mean = window_mean(&stream.window, stream.m);
            stream.delay.push_back(mean);
            while stream.delay.len() > stream.forward + 1 {
                stream.delay.pop_front();
            }
            if stream.delay.len() == stream.forward + 1
                && let Some(&delayed) = stream.delay.front()
                && let Some(slot) = out.get_mut(1 + index)
            {
                *slot = delayed;
            }
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct PsyState {
    n: usize,
    m: usize,
    up_window: VecDeque<f64>,
    psy_window: VecDeque<f64>,
    last_close: Option<f64>,
}

impl PsyState {
    fn new(n: usize, m: usize) -> Self {
        Self {
            n: n.max(1),
            m: m.max(1),
            up_window: VecDeque::new(),
            psy_window: VecDeque::new(),
            last_close: None,
        }
    }
}

impl IndicatorState for PsyState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let prev_close = self.last_close.unwrap_or(bar.close);
        let up = if bar.close > prev_close { 1.0 } else { 0.0 };
        self.last_close = Some(bar.close);
        self.up_window.push_back(up);
        if self.up_window.len() > self.n {
            self.up_window.pop_front();
        }
        if self.up_window.len() < self.n {
            return;
        }
        let mut up_count = 0.0;
        for value in &self.up_window {
            up_count += *value;
        }
        let psy = up_count / self.n as f64 * 100.0;
        if let Some(slot) = out.get_mut(0) {
            *slot = psy;
        }
        self.psy_window.push_back(psy);
        if self.psy_window.len() > self.m {
            self.psy_window.pop_front();
        }
        if self.psy_window.len() == self.m
            && let Some(slot) = out.get_mut(1)
        {
            *slot = window_mean(&self.psy_window, self.m);
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct DmaState {
    n1: usize,
    n2: usize,
    m: usize,
    window1: VecDeque<f64>,
    window2: VecDeque<f64>,
    dma_window: VecDeque<f64>,
}

impl DmaState {
    fn new(n1: usize, n2: usize, m: usize) -> Self {
        Self {
            n1: n1.max(1),
            n2: n2.max(1),
            m: m.max(1),
            window1: VecDeque::new(),
            window2: VecDeque::new(),
            dma_window: VecDeque::new(),
        }
    }
}

impl IndicatorState for DmaState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let close = bar.close;
        self.window1.push_back(close);
        if self.window1.len() > self.n1 {
            self.window1.pop_front();
        }
        self.window2.push_back(close);
        if self.window2.len() > self.n2 {
            self.window2.pop_front();
        }
        if self.window1.len() < self.n1 || self.window2.len() < self.n2 {
            return;
        }
        let ma1 = window_mean(&self.window1, self.n1);
        let ma2 = window_mean(&self.window2, self.n2);
        let dma = ma1 - ma2;
        if let Some(slot) = out.get_mut(0) {
            *slot = dma;
        }
        self.dma_window.push_back(dma);
        if self.dma_window.len() > self.m {
            self.dma_window.pop_front();
        }
        if self.dma_window.len() == self.m
            && let Some(slot) = out.get_mut(1)
        {
            *slot = window_mean(&self.dma_window, self.m);
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct TrixState {
    n: usize,
    m: usize,
    seen: usize,
    close_sum: f64,
    ema1: f64,
    ema2: f64,
    ema1_sum: f64,
    ema2_sum: f64,
    old_tr: f64,
    trix_window: VecDeque<f64>,
}

impl TrixState {
    fn new(n: usize, m: usize) -> Self {
        Self {
            n: n.max(1),
            m: m.max(1),
            seen: 0,
            close_sum: 0.0,
            ema1: 0.0,
            ema2: 0.0,
            ema1_sum: 0.0,
            ema2_sum: 0.0,
            old_tr: 0.0,
            trix_window: VecDeque::new(),
        }
    }
}

impl IndicatorState for TrixState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let i = self.seen;
        let n = self.n;
        let n_f = n as f64;
        let close = bar.close;
        if i < n - 1 {
            self.close_sum += close;
            self.seen = i + 1;
            return;
        }
        if i == n - 1 {
            self.close_sum += close;
            self.ema1 = self.close_sum / n_f;
        } else {
            self.ema1 = (2.0 * close + (n_f - 1.0) * self.ema1) / (n_f + 1.0);
        }
        self.ema1_sum += self.ema1;
        if i >= 2 * n - 2 {
            if i == 2 * n - 2 {
                self.ema2 = self.ema1_sum / n_f;
            } else {
                self.ema2 = (2.0 * self.ema1 + (n_f - 1.0) * self.ema2) / (n_f + 1.0);
            }
            self.ema2_sum += self.ema2;
            if i >= 3 * n - 3 {
                let trix;
                if i == 3 * n - 3 {
                    self.old_tr = self.ema2_sum / n_f;
                    trix = 0.0;
                } else {
                    let tr = (2.0 * self.ema2 + (n_f - 1.0) * self.old_tr) / (n_f + 1.0);
                    trix = if self.old_tr == 0.0 {
                        f64::NAN
                    } else {
                        (tr - self.old_tr) / self.old_tr * 100.0
                    };
                    self.old_tr = tr;
                }
                if let Some(slot) = out.get_mut(0) {
                    *slot = trix;
                }
                self.trix_window.push_back(trix);
                if self.trix_window.len() > self.m {
                    self.trix_window.pop_front();
                }
                if self.trix_window.len() == self.m
                    && let Some(slot) = out.get_mut(1)
                {
                    let mut sum = 0.0;
                    for value in &self.trix_window {
                        sum += *value;
                    }
                    *slot = sum / self.m as f64;
                }
            }
        }
        self.seen = i + 1;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct ObvState {
    m: usize,
    obv: f64,
    last_close: Option<f64>,
    window: VecDeque<f64>,
}

impl ObvState {
    fn new(m: usize) -> Self {
        Self {
            m: m.max(1),
            obv: 0.0,
            last_close: None,
            window: VecDeque::new(),
        }
    }
}

impl IndicatorState for ObvState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let prev_close = self.last_close.unwrap_or(bar.close);
        if bar.close < prev_close {
            self.obv -= bar.volume;
        } else if bar.close > prev_close {
            self.obv += bar.volume;
        }
        self.last_close = Some(bar.close);
        if let Some(slot) = out.get_mut(0) {
            *slot = self.obv;
        }
        self.window.push_back(self.obv);
        if self.window.len() > self.m {
            self.window.pop_front();
        }
        if self.window.len() == self.m
            && let Some(slot) = out.get_mut(1)
        {
            *slot = window_mean(&self.window, self.m);
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone, Copy)]
struct VrContribution {
    up: f64,
    down: f64,
    flat: f64,
}

#[derive(Clone)]
struct VrState {
    n: usize,
    m: usize,
    window: VecDeque<VrContribution>,
    vr_window: VecDeque<f64>,
    last_close: Option<f64>,
}

impl VrState {
    fn new(n: usize, m: usize) -> Self {
        Self {
            n: n.max(1),
            m: m.max(1),
            window: VecDeque::new(),
            vr_window: VecDeque::new(),
            last_close: None,
        }
    }
}

impl IndicatorState for VrState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let prev_close = self.last_close.unwrap_or(bar.close);
        let contribution = if bar.close > prev_close {
            VrContribution {
                up: bar.volume,
                down: 0.0,
                flat: 0.0,
            }
        } else if bar.close < prev_close {
            VrContribution {
                up: 0.0,
                down: bar.volume,
                flat: 0.0,
            }
        } else {
            VrContribution {
                up: 0.0,
                down: 0.0,
                flat: bar.volume,
            }
        };
        self.last_close = Some(bar.close);
        self.window.push_back(contribution);
        if self.window.len() > self.n {
            self.window.pop_front();
        }
        if self.window.len() < self.n {
            return;
        }
        let (mut up, mut down, mut flat) = (0.0, 0.0, 0.0);
        for item in &self.window {
            up += item.up;
            down += item.down;
            flat += item.flat;
        }
        let half_flat = flat / 2.0;
        let vr = if down + half_flat == 0.0 {
            0.0
        } else {
            (up + half_flat) / (down + half_flat) * 100.0
        };
        if let Some(slot) = out.get_mut(0) {
            *slot = vr;
        }
        self.vr_window.push_back(vr);
        if self.vr_window.len() > self.m {
            self.vr_window.pop_front();
        }
        if self.vr_window.len() == self.m
            && let Some(slot) = out.get_mut(1)
        {
            *slot = window_mean(&self.vr_window, self.m);
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct WrState {
    periods: [usize; 3],
    windows: [VecDeque<(f64, f64)>; 3],
}

impl WrState {
    fn new(periods: [usize; 3]) -> Self {
        Self {
            periods: periods.map(|period| period.max(1)),
            windows: std::array::from_fn(|_| VecDeque::new()),
        }
    }
}

impl IndicatorState for WrState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        for (index, (window, period)) in
            self.windows.iter_mut().zip(self.periods.iter()).enumerate()
        {
            window.push_back((bar.high, bar.low));
            if window.len() > *period {
                window.pop_front();
            }
            if window.len() < *period {
                continue;
            }
            let mut highest = f64::NEG_INFINITY;
            let mut lowest = f64::INFINITY;
            for (high, low) in window.iter() {
                highest = highest.max(*high);
                lowest = lowest.min(*low);
            }
            let range = highest - lowest;
            let value = if range == 0.0 {
                0.0
            } else {
                (bar.close - highest) / range * 100.0
            };
            if let Some(slot) = out.get_mut(index) {
                *slot = value;
            }
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct MtmState {
    n: usize,
    m: usize,
    closes: VecDeque<f64>,
    mtm_window: VecDeque<f64>,
}

impl MtmState {
    fn new(n: usize, m: usize) -> Self {
        Self {
            n: n.max(1),
            m: m.max(1),
            closes: VecDeque::new(),
            mtm_window: VecDeque::new(),
        }
    }
}

impl IndicatorState for MtmState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        self.closes.push_back(bar.close);
        if self.closes.len() <= self.n {
            return;
        }
        let old = self.closes.pop_front().unwrap_or(bar.close);
        let mtm = bar.close - old;
        if let Some(slot) = out.get_mut(0) {
            *slot = mtm;
        }
        self.mtm_window.push_back(mtm);
        if self.mtm_window.len() > self.m {
            self.mtm_window.pop_front();
        }
        if self.mtm_window.len() == self.m
            && let Some(slot) = out.get_mut(1)
        {
            *slot = window_mean(&self.mtm_window, self.m);
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct SarState {
    start_af: f64,
    step: f64,
    max_af: f64,
    af: f64,
    ep: f64,
    increasing: bool,
    sar: f64,
    prev_high: Option<f64>,
    prev_low: Option<f64>,
}

impl SarState {
    fn new(start_af: f64, step: f64, max_af: f64) -> Self {
        Self {
            start_af,
            step,
            max_af,
            af: start_af,
            ep: -100.0,
            increasing: false,
            sar: 0.0,
            prev_high: None,
            prev_low: None,
        }
    }
}

impl IndicatorState for SarState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let pre_sar = self.sar;
        let high = bar.high;
        let low = bar.low;
        let prev_high = self.prev_high.unwrap_or(high);
        let prev_low = self.prev_low.unwrap_or(low);
        if self.increasing {
            if self.ep == -100.0 || self.ep < high {
                self.ep = high;
                self.af = (self.af + self.step).min(self.max_af);
            }
            let mut sar = pre_sar + self.af * (self.ep - pre_sar);
            let low_min = prev_low.min(low);
            if sar > low {
                sar = self.ep;
                self.af = self.start_af;
                self.ep = -100.0;
                self.increasing = false;
            } else if sar > low_min {
                sar = low_min;
            }
            self.sar = sar;
        } else {
            if self.ep == -100.0 || self.ep > low {
                self.ep = low;
                self.af = (self.af + self.step).min(self.max_af);
            }
            let mut sar = pre_sar + self.af * (self.ep - pre_sar);
            let high_max = prev_high.max(high);
            if sar < high {
                sar = self.ep;
                self.af = self.start_af;
                self.ep = -100.0;
                self.increasing = true;
            } else if sar < high_max {
                sar = high_max;
            }
            self.sar = sar;
        }
        self.prev_high = Some(high);
        self.prev_low = Some(low);
        if let Some(slot) = out.first_mut() {
            *slot = self.sar;
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct AoState {
    short: usize,
    long: usize,
    short_window: VecDeque<f64>,
    long_window: VecDeque<f64>,
}

impl AoState {
    fn new(short: usize, long: usize) -> Self {
        Self {
            short: short.max(1),
            long: long.max(1),
            short_window: VecDeque::new(),
            long_window: VecDeque::new(),
        }
    }
}

impl IndicatorState for AoState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let middle = (bar.high + bar.low) / 2.0;
        self.short_window.push_back(middle);
        if self.short_window.len() > self.short {
            self.short_window.pop_front();
        }
        self.long_window.push_back(middle);
        if self.long_window.len() > self.long {
            self.long_window.pop_front();
        }
        if self.short_window.len() == self.short && self.long_window.len() == self.long {
            let short_mean = window_mean(&self.short_window, self.short);
            let long_mean = window_mean(&self.long_window, self.long);
            if let Some(slot) = out.first_mut() {
                *slot = short_mean - long_mean;
            }
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct RocState {
    n: usize,
    m: usize,
    closes: VecDeque<f64>,
    roc_window: VecDeque<f64>,
}

impl RocState {
    fn new(n: usize, m: usize) -> Self {
        Self {
            n: n.max(1),
            m: m.max(1),
            closes: VecDeque::new(),
            roc_window: VecDeque::new(),
        }
    }
}

impl IndicatorState for RocState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        self.closes.push_back(bar.close);
        if self.closes.len() <= self.n {
            return;
        }
        let ago_close = self.closes.pop_front().unwrap_or(bar.close);
        let roc = if ago_close == 0.0 {
            0.0
        } else {
            (bar.close - ago_close) / ago_close * 100.0
        };
        if let Some(slot) = out.get_mut(0) {
            *slot = roc;
        }
        self.roc_window.push_back(roc);
        if self.roc_window.len() > self.m {
            self.roc_window.pop_front();
        }
        if self.roc_window.len() == self.m
            && let Some(slot) = out.get_mut(1)
        {
            *slot = window_mean(&self.roc_window, self.m);
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct PvtState {
    last_close: Option<f64>,
    sum: f64,
}

impl PvtState {
    fn new() -> Self {
        Self {
            last_close: None,
            sum: 0.0,
        }
    }
}

impl IndicatorState for PvtState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let prev_close = self.last_close.unwrap_or(bar.close);
        let contribution = if prev_close == 0.0 {
            0.0
        } else {
            (bar.close - prev_close) / prev_close * bar.volume
        };
        self.sum += contribution;
        self.last_close = Some(bar.close);
        if let Some(slot) = out.first_mut() {
            *slot = self.sum;
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct EmvState {
    n: usize,
    seen: usize,
    prev_mid: Option<f64>,
    window: VecDeque<f64>,
    sum: f64,
}

impl EmvState {
    fn new(n: usize) -> Self {
        Self {
            n: n.max(1),
            seen: 0,
            prev_mid: None,
            window: VecDeque::new(),
            sum: 0.0,
        }
    }
}

impl IndicatorState for EmvState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
        let mid = (bar.high + bar.low) / 2.0;
        let index = self.seen;
        self.seen = index + 1;
        let Some(previous_mid) = self.prev_mid.replace(mid) else {
            return;
        };
        let range = bar.high - bar.low;
        let emv = if bar.volume == 0.0 || range == 0.0 {
            0.0
        } else {
            let distance = mid - previous_mid;
            let ratio = bar.volume / 100_000_000.0 / range;
            let value = distance / ratio;
            if value.is_finite() { value } else { f64::NAN }
        };
        if let Some(slot) = out.first_mut() {
            *slot = emv;
        }
        self.sum += emv;
        self.window.push_back(emv);
        if self.window.len() > self.n
            && let Some(old) = self.window.pop_front()
        {
            self.sum -= old;
        }
        if index >= self.n
            && self.window.len() == self.n
            && let Some(slot) = out.get_mut(1)
        {
            *slot = self.sum / self.n as f64;
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

#[derive(Clone)]
struct AvpState {
    total_turnover: f64,
    total_volume: f64,
}

impl AvpState {
    fn new() -> Self {
        Self {
            total_turnover: 0.0,
            total_volume: 0.0,
        }
    }

    fn advance(&mut self, bar: &Bar, turnover: Option<f64>, out: &mut [f64]) {
        fill_nan(out);
        self.total_turnover += turnover
            .filter(|value| value.is_finite() && *value >= 0.0)
            .unwrap_or(0.0);
        self.total_volume += bar.volume;
        if self.total_volume != 0.0
            && let Some(slot) = out.first_mut()
        {
            *slot = self.total_turnover / self.total_volume;
        }
    }
}

impl IndicatorState for AvpState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.advance(bar, None, out);
    }

    fn step_with_turnover(&mut self, bar: &Bar, turnover: Option<f64>, out: &mut [f64]) {
        self.advance(bar, turnover, out);
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(self.clone())
    }
}

struct NullState;

impl IndicatorState for NullState {
    fn step(&mut self, _bar: &Bar, out: &mut [f64]) {
        fill_nan(out);
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(NullState)
    }
}

/// 由参数切片创建新增指标增量状态；对既有 7 个指标返回不做任何事的状态（调用方不会用到）。
pub(super) fn create_state(kind: IndicatorKind, params: &[f64]) -> Box<dyn IndicatorState> {
    use IndicatorKind as K;
    match kind {
        K::Sma => Box::new(SmaState::new(param_usize(params, 0), param_f64(params, 1))),
        K::Bbi => Box::new(BbiState::new([
            param_usize(params, 0),
            param_usize(params, 1),
            param_usize(params, 2),
            param_usize(params, 3),
        ])),
        K::Bias => Box::new(BiasState::new([
            param_usize(params, 0),
            param_usize(params, 1),
            param_usize(params, 2),
        ])),
        K::Brar => Box::new(BrarState::new(param_usize(params, 0))),
        K::Cci => Box::new(CciState::new(param_usize(params, 0))),
        K::Dmi => Box::new(DmiState::new(
            param_usize(params, 0),
            param_usize(params, 1),
        )),
        K::Cr => Box::new(CrState::new(
            param_usize(params, 0),
            [
                param_usize(params, 1),
                param_usize(params, 2),
                param_usize(params, 3),
                param_usize(params, 4),
            ],
        )),
        K::Psy => Box::new(PsyState::new(
            param_usize(params, 0),
            param_usize(params, 1),
        )),
        K::Dma => Box::new(DmaState::new(
            param_usize(params, 0),
            param_usize(params, 1),
            param_usize(params, 2),
        )),
        K::Trix => Box::new(TrixState::new(
            param_usize(params, 0),
            param_usize(params, 1),
        )),
        K::Obv => Box::new(ObvState::new(param_usize(params, 0))),
        K::Vr => Box::new(VrState::new(param_usize(params, 0), param_usize(params, 1))),
        K::Wr => Box::new(WrState::new([
            param_usize(params, 0),
            param_usize(params, 1),
            param_usize(params, 2),
        ])),
        K::Mtm => Box::new(MtmState::new(
            param_usize(params, 0),
            param_usize(params, 1),
        )),
        K::Sar => Box::new(SarState::new(
            param_f64(params, 0) / 100.0,
            param_f64(params, 1) / 100.0,
            param_f64(params, 2) / 100.0,
        )),
        K::Ao => Box::new(AoState::new(param_usize(params, 0), param_usize(params, 1))),
        K::Roc => Box::new(RocState::new(
            param_usize(params, 0),
            param_usize(params, 1),
        )),
        K::Pvt => Box::new(PvtState::new()),
        K::Emv => Box::new(EmvState::new(param_usize(params, 0))),
        K::Avp => Box::new(AvpState::new()),
        _ => Box::new(NullState),
    }
}
