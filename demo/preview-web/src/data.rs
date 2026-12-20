//! 确定性合成行情：不联网、不使用真实数据或 API Key。
//!
//! 生成算法与 native `basic_candles` 示例一致（SplitMix64，固定种子），仅缩小默认 bar 数。

use klinegp::{Bar, Period, Series, SeriesError};

/// V1 预览默认显示 20,000 根 1 分钟合成 bar；这是演示常量，不是性能承诺。
pub const BAR_COUNT: usize = 20_000;

const SEED: u64 = 0x4B4C_494E_4547_5000;
const START_TS_MS: i64 = 1_704_067_200_000; // 2024-01-01T00:00:00Z
const SYMBOL: &str = "KLINE-DEMO";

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

fn generate_bars(count: usize) -> Vec<Bar> {
    let mut rng = SplitMix64::new(SEED);
    let mut bars = Vec::with_capacity(count);
    let mut prev_close = 100.0_f64;
    for i in 0..count {
        let u1 = rng.next_unit();
        let u2 = rng.next_unit();
        let u3 = rng.next_unit();
        let u4 = rng.next_unit();
        let open = if i == 0 { 100.0 } else { prev_close };
        let close = open * (1.0 + (u1 - 0.5) * 0.01);
        let high = open.max(close) * (1.0 + u2 * 0.002);
        let low = open.min(close) * (1.0 - u3 * 0.002);
        let volume = 1000.0 + u4 * 9000.0;
        prev_close = close;
        bars.push(Bar {
            ts: START_TS_MS + i as i64 * 60_000,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    bars
}

pub fn build_demo_series() -> Result<Series, SeriesError> {
    Series::from_closed(SYMBOL, Period::Min1, generate_bars(BAR_COUNT))
}
