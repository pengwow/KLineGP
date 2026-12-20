//! 确定性合成行情：不联网、不使用真实数据或 API Key。
//!
//! 生成算法为独立的 SplitMix64 随机游走，仅用于展示 KLineGP 的渲染与交互。
//! 不同标的与周期使用固定种子；柱数与波动按周期调整，切换周期不访问网络。

use klinegp::{Bar, Period, Series, SeriesError, Tick};

/// 一个合成演示标的及其确定性参数。
pub struct DemoSymbol {
    /// 标的代码（展示在顶栏与图例中）。
    pub code: &'static str,
    /// 英文说明。
    pub description_en: &'static str,
    /// 中文说明。
    pub description_zh: &'static str,
    seed: u64,
    start_price: f64,
    volatility: f64,
    volume_scale: f64,
}

/// 演示标的；全部为合成数据，不代表真实市场。
pub const SYMBOLS: [DemoSymbol; 3] = [
    DemoSymbol {
        code: "KLINE-DEMO",
        description_en: "Flagship demo series",
        description_zh: "旗舰演示序列",
        seed: 0x4B4C_494E_4547_5000,
        start_price: 100.0,
        volatility: 1.0,
        volume_scale: 1.0,
    },
    DemoSymbol {
        code: "ALPHA",
        description_en: "High-volatility demo",
        description_zh: "高波动演示序列",
        seed: 0x414C_5048_412D_0001,
        start_price: 182.4,
        volatility: 1.65,
        volume_scale: 1.4,
    },
    DemoSymbol {
        code: "BETA",
        description_en: "Low-volatility demo",
        description_zh: "低波动演示序列",
        seed: 0x4245_5441_2D00_0002,
        start_price: 68.5,
        volatility: 0.6,
        volume_scale: 0.75,
    },
];

/// 默认标的索引。
pub const DEFAULT_SYMBOL_INDEX: usize = 0;

/// 顶栏展示的周期顺序。
pub const TIMEFRAMES: [Period; 9] = [
    Period::Min1,
    Period::Min5,
    Period::Min15,
    Period::Min30,
    Period::Hour1,
    Period::Hour4,
    Period::Day1,
    Period::Week1,
    Period::Month1,
];

/// 周期按钮文案。
pub fn period_label(period: Period) -> &'static str {
    match period {
        Period::Min1 => "1m",
        Period::Min5 => "5m",
        Period::Min15 => "15m",
        Period::Min30 => "30m",
        Period::Hour1 => "1H",
        Period::Hour4 => "4H",
        Period::Day1 => "D",
        Period::Week1 => "W",
        Period::Month1 => "M",
    }
}

const END_TS_MS: i64 = 1_797_696_000_000; // 2026-12-19T16:00:00Z
const MINUTE_MS: i64 = 60_000;
const DAY_MS: i64 = 86_400_000;

fn bar_count(period: Period) -> usize {
    match period {
        Period::Min1 => 20_000,
        Period::Min5 => 12_000,
        Period::Min15 => 6_000,
        Period::Min30 => 4_000,
        Period::Hour1 => 4_000,
        Period::Hour4 => 2_000,
        Period::Day1 => 1_200,
        Period::Week1 => 600,
        Period::Month1 => 360,
    }
}

fn step_ms(period: Period) -> i64 {
    period.nominal_ms().unwrap_or(match period {
        Period::Week1 => 7 * DAY_MS,
        Period::Month1 => 30 * DAY_MS,
        _ => DAY_MS,
    })
}

fn period_seed(period: Period) -> u64 {
    let ordinal = match period {
        Period::Min1 => 0_u64,
        Period::Min5 => 1,
        Period::Min15 => 2,
        Period::Min30 => 3,
        Period::Hour1 => 4,
        Period::Hour4 => 5,
        Period::Day1 => 6,
        Period::Week1 => 7,
        Period::Month1 => 8,
    };
    0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(ordinal)
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
    }
}

fn generate_bars(symbol: &DemoSymbol, period: Period) -> Vec<Bar> {
    let count = bar_count(period);
    let step = step_ms(period);
    let start = END_TS_MS - (count as i64 - 1) * step;
    let minutes = step as f64 / MINUTE_MS as f64;
    let horizon = minutes.sqrt().min(4.0);
    let step_scale = 0.008 * symbol.volatility * horizon;
    let wick_scale = 0.002 * horizon;
    let volume_scale = symbol.volume_scale * minutes.sqrt().min(8.0);
    let mut rng = SplitMix64::new(symbol.seed ^ period_seed(period));
    let mut prev_close = symbol.start_price;
    let mut bars = Vec::with_capacity(count);
    for i in 0..count {
        let u1 = rng.next_unit();
        let u2 = rng.next_unit();
        let u3 = rng.next_unit();
        let u4 = rng.next_unit();
        let open = if i == 0 {
            symbol.start_price
        } else {
            prev_close
        };
        let close = (open * (1.0 + (u1 - 0.5) * step_scale)).max(0.01);
        let high = open.max(close) * (1.0 + u2 * wick_scale);
        let low = (open.min(close) * (1.0 - u3 * wick_scale)).max(0.001);
        let volume = (1000.0 + u4 * 9000.0) * volume_scale;
        prev_close = close;
        bars.push(Bar {
            ts: start + i as i64 * step,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    bars
}

/// 生成指定合成标的与周期的确定性序列。
pub fn build_demo_series(symbol_index: usize, period: Period) -> Result<Series, SeriesError> {
    let symbol = SYMBOLS.get(symbol_index).unwrap_or(&SYMBOLS[0]);
    Series::from_closed(symbol.code, period, generate_bars(symbol, period))
}

/// 每根模拟 K 线包含的 tick 数。
pub const TICKS_PER_BAR: u32 = 16;

/// 离线确定性 tick 源：从给定最后一根已收盘 K 线之后开始生成，
/// 同桶更新 forming，跨桶滚动出新 K 线。仅用于演示实时更新，不访问网络。
pub struct TickFeed {
    rng: SplitMix64,
    price: f64,
    next_ts: i64,
    step_ms: i64,
    ticks_in_bar: u32,
    tick_move: f64,
    volume_per_bar: f64,
    volume_scale: f64,
}

impl TickFeed {
    /// 为指定标的、周期与最后已收盘 K 线创建确定性 tick 源。
    pub fn new(symbol_index: usize, period: Period, last_bar: Bar) -> Self {
        let symbol = SYMBOLS.get(symbol_index).unwrap_or(&SYMBOLS[0]);
        let step = step_ms(period);
        let minutes = step as f64 / MINUTE_MS as f64;
        let horizon = minutes.sqrt().min(4.0);
        let tick_move = 0.008 * symbol.volatility * horizon / (TICKS_PER_BAR as f64).sqrt();
        let volume_scale = symbol.volume_scale * minutes.sqrt().min(8.0);
        let seed = symbol.seed ^ period_seed(period) ^ 0x5449_434B_504C_4159;
        let mut rng = SplitMix64::new(seed);
        let volume_per_bar = (1000.0 + rng.next_unit() * 9000.0) * volume_scale;
        Self {
            rng,
            price: last_bar.close,
            next_ts: last_bar.ts.saturating_add(step),
            step_ms: step,
            ticks_in_bar: 0,
            tick_move,
            volume_per_bar,
            volume_scale,
        }
    }

    /// 生成下一个已对齐到 bar 桶起始时间的 tick。
    pub fn next_tick(&mut self) -> Tick {
        if self.ticks_in_bar >= TICKS_PER_BAR {
            self.next_ts = self.next_ts.saturating_add(self.step_ms);
            self.ticks_in_bar = 0;
            self.volume_per_bar = (1000.0 + self.rng.next_unit() * 9000.0) * self.volume_scale;
        }
        let drift = (self.rng.next_unit() - 0.5) * 2.0 * self.tick_move;
        let price = (self.price * (1.0 + drift)).max(0.01);
        self.price = price;
        let volume_delta =
            (self.volume_per_bar / TICKS_PER_BAR as f64) * (0.6 + self.rng.next_unit() * 0.8);
        self.ticks_in_bar += 1;
        Tick {
            ts: self.next_ts,
            price,
            volume_delta,
        }
    }
}
