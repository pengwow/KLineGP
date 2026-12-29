//! 确定性合成行情：不联网、不使用真实数据或 API Key。
//!
//! 生成算法为独立的 SplitMix64 随机游走，仅用于展示 KLineGP 的渲染与交互。
//! 不同标的与周期使用固定种子；柱数与波动按周期调整，切换周期不访问网络。

use klinegp_core::{Bar, Period, PeriodSpec, PeriodUnit, Series, SeriesError, Tick};

pub mod catalog;
pub mod custom_indicator;
pub mod matrix;
pub mod matrix_metrics;
pub mod step_band;
pub use catalog::build_demo_catalog;
pub use matrix::{MATRIX_CODES, build_matrix_series, matrix_symbol_code, matrix_tick_feed};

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
        Period::Second1 => "1s",
        Period::Second5 => "5s",
        Period::Second15 => "15s",
        Period::Second30 => "30s",
        Period::Year1 => "1Y",
        _ => "?",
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
        Period::Second1 | Period::Second5 | Period::Second15 | Period::Second30 => 20_000,
        Period::Year1 => 360,
        _ => 360,
    }
}

fn step_ms(period: Period) -> i64 {
    period.nominal_ms().unwrap_or(match period {
        Period::Week1
        | Period::Custom(PeriodSpec {
            unit: PeriodUnit::Week,
            ..
        }) => 7 * DAY_MS,
        Period::Month1
        | Period::Custom(PeriodSpec {
            unit: PeriodUnit::Month,
            ..
        }) => 30 * DAY_MS,
        Period::Year1
        | Period::Custom(PeriodSpec {
            unit: PeriodUnit::Year,
            ..
        }) => 365 * DAY_MS,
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
        Period::Second1 => 9,
        Period::Second5 => 10,
        Period::Second15 => 11,
        Period::Second30 => 12,
        Period::Year1 => 13,
        _ => 14,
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

fn generate_bars_for(
    seed: u64,
    start_price: f64,
    volatility: f64,
    volume_scale: f64,
    period: Period,
    count: usize,
) -> Vec<Bar> {
    let step = step_ms(period);
    let start = END_TS_MS - (count as i64 - 1) * step;
    let minutes = step as f64 / MINUTE_MS as f64;
    let horizon = minutes.sqrt().min(4.0);
    let step_scale = 0.008 * volatility * horizon;
    let wick_scale = 0.002 * horizon;
    let volume_scale = volume_scale * minutes.sqrt().min(8.0);
    let mut rng = SplitMix64::new(seed);
    let mut prev_close = start_price;
    let mut bars = Vec::with_capacity(count);
    for i in 0..count {
        let u1 = rng.next_unit();
        let u2 = rng.next_unit();
        let u3 = rng.next_unit();
        let u4 = rng.next_unit();
        let open = if i == 0 { start_price } else { prev_close };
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

fn generate_bars(symbol: &DemoSymbol, period: Period) -> Vec<Bar> {
    generate_bars_for(
        symbol.seed ^ period_seed(period),
        symbol.start_price,
        symbol.volatility,
        symbol.volume_scale,
        period,
        bar_count(period),
    )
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

fn tick_feed_for(
    seed: u64,
    volatility: f64,
    symbol_volume_scale: f64,
    period: Period,
    last_bar: Bar,
) -> TickFeed {
    let step = step_ms(period);
    let minutes = step as f64 / MINUTE_MS as f64;
    let horizon = minutes.sqrt().min(4.0);
    let tick_move = 0.008 * volatility * horizon / (TICKS_PER_BAR as f64).sqrt();
    let volume_scale = symbol_volume_scale * minutes.sqrt().min(8.0);
    let mut rng = SplitMix64::new(seed);
    let volume_per_bar = (1000.0 + rng.next_unit() * 9000.0) * volume_scale;
    TickFeed {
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

const TICK_SEED_SALT: u64 = 0x5449_434B_504C_4159;

impl TickFeed {
    /// 为指定标的、周期与最后已收盘 K 线创建确定性 tick 源。
    pub fn new(symbol_index: usize, period: Period, last_bar: Bar) -> Self {
        let symbol = SYMBOLS.get(symbol_index).unwrap_or(&SYMBOLS[0]);
        tick_feed_for(
            symbol.seed ^ period_seed(period) ^ TICK_SEED_SALT,
            symbol.volatility,
            symbol.volume_scale,
            period,
            last_bar,
        )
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

/// 价格在界面上的小数位数。盘口与最新价使用同一口径。
pub fn price_decimals(price: f64) -> usize {
    if price >= 1000.0 {
        1
    } else if price >= 1.0 {
        2
    } else {
        4
    }
}

fn book_tick_size(price: f64) -> f64 {
    10_f64.powi(-(price_decimals(price) as i32))
}

/// 盘口中单个价位的价格与合成挂单量。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrderBookLevel {
    /// 该档位价格。
    pub price: f64,
    /// 该档位合成挂单量。
    pub quantity: f64,
}

/// 某一时刻的合成盘口快照。ask 档由最优卖价向上排列，bid 档由最优买价向下排列。
#[derive(Clone, Debug, PartialEq)]
pub struct OrderBookSnapshot {
    /// 卖盘档位，索引 0 为最优卖价。
    pub asks: Vec<OrderBookLevel>,
    /// 买盘档位，索引 0 为最优买价。
    pub bids: Vec<OrderBookLevel>,
    /// 最新合成成交价。
    pub last_price: f64,
    /// 最优卖价与最优买价之差。
    pub spread: f64,
    /// 买盘可见档位挂单总量。
    pub total_bid_quantity: f64,
    /// 卖盘可见档位挂单总量。
    pub total_ask_quantity: f64,
    /// 快照序号；初始快照为 1，每推进一个 tick 加 1。
    pub sequence: u64,
}

/// 最近一笔合成成交的方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeSide {
    Buy,
    Sell,
}

/// 由 Tick 成交量增量生成的合成成交记录。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TradePrint {
    pub price: f64,
    pub quantity: f64,
    pub side: TradeSide,
}

/// 订单簿可选档位数。
pub const ORDER_BOOK_DEPTH_OPTIONS: [usize; 2] = [5, 8];
/// 默认展示的订单簿档位数。
pub const DEFAULT_ORDER_BOOK_DEPTH: usize = 8;
/// 最近成交最多保留的条数；界面只展示最新的若干条。
pub const RECENT_TRADES_LIMIT: usize = 12;

/// 离线确定性盘口源。它使用独立的 SplitMix64 流，不改变已有 TickFeed 的价格序列。
/// 初始快照围绕最后一根已收盘 K 线的 close 生成；每个 tick 推进时重建深度。
pub struct OrderBookFeed {
    rng: SplitMix64,
    tick_size: f64,
    last_price: f64,
    snapshot: OrderBookSnapshot,
}

impl OrderBookFeed {
    /// 为指定标的、周期与参考价创建盘口源。
    pub fn new(symbol_index: usize, period: Period, last_price: f64) -> Self {
        let symbol = SYMBOLS.get(symbol_index).unwrap_or(&SYMBOLS[0]);
        let seed = symbol.seed ^ period_seed(period) ^ 0x424F_4F4B_4645_4544;
        let tick_size = book_tick_size(last_price);
        let mut feed = Self {
            rng: SplitMix64::new(seed),
            tick_size,
            last_price,
            snapshot: OrderBookSnapshot {
                asks: Vec::new(),
                bids: Vec::new(),
                last_price,
                spread: tick_size,
                total_bid_quantity: 0.0,
                total_ask_quantity: 0.0,
                sequence: 0,
            },
        };
        feed.snapshot = feed.build_snapshot(1.0, 1.0);
        feed
    }

    /// 当前盘口快照。
    pub fn snapshot(&self) -> &OrderBookSnapshot {
        &self.snapshot
    }

    /// 用最新 tick 的价格与方向推进盘口，返回更新后的快照。
    pub fn advance(&mut self, tick: &Tick) -> &OrderBookSnapshot {
        let previous = self.last_price;
        let (bid_bias, ask_bias) = if tick.price >= previous {
            (1.2, 0.82)
        } else {
            (0.82, 1.2)
        };
        self.last_price = tick.price;
        self.snapshot = self.build_snapshot(bid_bias, ask_bias);
        &self.snapshot
    }

    fn build_snapshot(&mut self, bid_bias: f64, ask_bias: f64) -> OrderBookSnapshot {
        let tick = self.tick_size;
        let spread_ticks = 1 + (self.rng.next_u64() % 3) as i64;
        let half_spread = spread_ticks as f64 * tick * 0.5;
        let best_bid = ((self.last_price - half_spread) / tick).floor().max(1.0) * tick;
        let best_ask = best_bid + spread_ticks as f64 * tick;

        let mut asks = Vec::with_capacity(DEFAULT_ORDER_BOOK_DEPTH);
        let mut level_price = best_ask;
        for level in 0..DEFAULT_ORDER_BOOK_DEPTH {
            if level > 0 {
                level_price += tick * (1 + (self.rng.next_u64() % 3)) as f64;
            }
            let quantity = self.level_quantity(level, ask_bias);
            asks.push(OrderBookLevel {
                price: level_price,
                quantity,
            });
        }

        let mut bids = Vec::with_capacity(DEFAULT_ORDER_BOOK_DEPTH);
        let mut level_price = best_bid;
        for level in 0..DEFAULT_ORDER_BOOK_DEPTH {
            if level > 0 {
                let step = tick * (1 + (self.rng.next_u64() % 3)) as f64;
                level_price = (level_price - step).max(tick);
            }
            let quantity = self.level_quantity(level, bid_bias);
            bids.push(OrderBookLevel {
                price: level_price,
                quantity,
            });
        }

        let total_bid_quantity = bids.iter().map(|level| level.quantity).sum();
        let total_ask_quantity = asks.iter().map(|level| level.quantity).sum();
        let sequence = self.snapshot.sequence.saturating_add(1);
        OrderBookSnapshot {
            last_price: self.last_price,
            spread: best_ask - best_bid,
            asks,
            bids,
            total_bid_quantity,
            total_ask_quantity,
            sequence,
        }
    }

    fn level_quantity(&mut self, level: usize, bias: f64) -> f64 {
        let base = 120.0 + level as f64 * 42.0;
        (base * bias * (0.55 + self.rng.next_unit() * 0.95))
            .round()
            .max(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn last_bar() -> Bar {
        Bar {
            ts: END_TS_MS - MINUTE_MS,
            open: 68.8,
            high: 69.2,
            low: 68.7,
            close: 68.99,
            volume: 4_500.0,
        }
    }

    #[test]
    fn order_book_has_ordered_levels_and_consistent_totals() {
        let bar = last_bar();
        let mut feed = OrderBookFeed::new(0, Period::Min1, bar.close);
        let mut ticks = TickFeed::new(0, Period::Min1, bar);
        for expected_sequence in 1..=25 {
            let snapshot = feed.snapshot();
            assert_eq!(snapshot.sequence, expected_sequence);
            assert_eq!(snapshot.asks.len(), DEFAULT_ORDER_BOOK_DEPTH);
            assert_eq!(snapshot.bids.len(), DEFAULT_ORDER_BOOK_DEPTH);
            assert!(snapshot.asks[0].price > snapshot.bids[0].price);
            assert!(snapshot.bids[0].price > 0.0);
            for pair in snapshot.asks.windows(2) {
                assert!(pair[0].price < pair[1].price);
            }
            for pair in snapshot.bids.windows(2) {
                assert!(pair[0].price > pair[1].price);
            }
            assert!(
                snapshot
                    .asks
                    .iter()
                    .chain(&snapshot.bids)
                    .all(|level| level.quantity > 0.0)
            );
            let ask_total: f64 = snapshot.asks.iter().map(|level| level.quantity).sum();
            let bid_total: f64 = snapshot.bids.iter().map(|level| level.quantity).sum();
            assert_eq!(ask_total, snapshot.total_ask_quantity);
            assert_eq!(bid_total, snapshot.total_bid_quantity);
            assert_eq!(
                snapshot.spread,
                snapshot.asks[0].price - snapshot.bids[0].price
            );
            let tick = ticks.next_tick();
            feed.advance(&tick);
        }
    }

    #[test]
    fn order_book_is_deterministic_for_same_inputs() {
        let bar = last_bar();
        let mut left = OrderBookFeed::new(1, Period::Min15, bar.close);
        let mut right = OrderBookFeed::new(1, Period::Min15, bar.close);
        let mut ticks = TickFeed::new(1, Period::Min15, bar);
        assert_eq!(left.snapshot(), right.snapshot());
        for _ in 0..24 {
            let tick = ticks.next_tick();
            assert_eq!(left.advance(&tick), right.advance(&tick));
        }
    }
}
