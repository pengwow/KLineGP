//! 性能矩阵用的合成标的宇宙：36 个确定性代码、任意根数、同一套 SplitMix64 规则。
//!
//! 与现有 [`crate::SYMBOLS`] 的 3 个演示标的分开；矩阵视图只使用这里的代码与种子，
//! 不改动 Web 预览的默认数据。全部为合成数据，不代表任何真实市场。

use klinegp_core::{Bar, Period, Series, SeriesError};

use crate::{TICK_SEED_SALT, TickFeed, generate_bars_for, period_seed, tick_feed_for};

/// 矩阵合成标的代码；4×4 用前 16 个，5×5 用前 25 个，6×6 用满 36 个。
pub const MATRIX_CODES: [&str; 36] = [
    "ORBIT", "HELIX", "NOVA", "QUARTZ", "PULSE", "ATLAS", "EMBER", "PRISM", "FJORD", "LUMEN",
    "TERRA", "VAPOR", "CORAL", "ECHO", "WILLOW", "APEX", "BRINE", "CINDER", "DRIFT", "FLINT",
    "GLADE", "HAVEN", "IVORY", "JADE", "KITE", "MAPLE", "ONYX", "PEARL", "RIDGE", "SAGE", "TALON",
    "UMBRA", "VERTEX", "WISP", "ZEPHYR", "BASALT",
];

const MATRIX_SEED_BASE: u64 = 0x4D41_5452_4958_0000;

fn matrix_params(index: usize) -> (u64, f64, f64, f64) {
    let i = index % MATRIX_CODES.len();
    let seed = MATRIX_SEED_BASE ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let start_price = 18.0 + ((i * 47) % 19) as f64 * 6.1 + (i % 5) as f64 * 2.3;
    let volatility = 0.55 + ((i * 13) % 11) as f64 * 0.12;
    let volume_scale = 0.8 + ((i * 7) % 9) as f64 * 0.12;
    (seed, start_price, volatility, volume_scale)
}

/// 第 `index` 个矩阵合成代码（循环取模）。
pub fn matrix_symbol_code(index: usize) -> &'static str {
    MATRIX_CODES[index % MATRIX_CODES.len()]
}

/// 生成矩阵单元格的确定性序列。
///
/// `bars` 是每格根数，独立于周期默认的根数，便于在相同负载下比较多周期等维度。
/// 根数下限为 2，保证可以计算前收与涨跌。
pub fn build_matrix_series(
    symbol_index: usize,
    period: Period,
    bars: usize,
) -> Result<Series, SeriesError> {
    let count = bars.max(2);
    let (seed, start_price, volatility, volume_scale) = matrix_params(symbol_index);
    let generated = generate_bars_for(
        seed ^ period_seed(period),
        start_price,
        volatility,
        volume_scale,
        period,
        count,
    );
    Series::from_closed(matrix_symbol_code(symbol_index), period, generated)
}

/// 以该矩阵代码的固定种子创建确定性 tick 源。
pub fn matrix_tick_feed(symbol_index: usize, period: Period, last_bar: Bar) -> TickFeed {
    let (seed, _, volatility, volume_scale) = matrix_params(symbol_index);
    tick_feed_for(
        seed ^ period_seed(period) ^ TICK_SEED_SALT,
        volatility,
        volume_scale,
        period,
        last_bar,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_unique_and_cover_36_cells() {
        let mut sorted = MATRIX_CODES.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 36);
        assert!(MATRIX_CODES.iter().all(|code| !code.is_empty()));
        assert_eq!(matrix_symbol_code(0), "ORBIT");
        assert_eq!(matrix_symbol_code(36), "ORBIT");
    }

    #[test]
    fn matrix_series_is_deterministic_and_symbol_specific() {
        let first = build_matrix_series(0, Period::Min1, 500).expect("valid deterministic series");
        let again = build_matrix_series(0, Period::Min1, 500).expect("valid deterministic series");
        let other = build_matrix_series(1, Period::Min1, 500).expect("valid deterministic series");
        assert_eq!(first.closed().len(), 500);
        assert_eq!(
            first.closed()[0].close.to_bits(),
            again.closed()[0].close.to_bits()
        );
        assert_eq!(
            first.closed()[499].close.to_bits(),
            again.closed()[499].close.to_bits()
        );
        assert_ne!(
            first.closed()[499].close.to_bits(),
            other.closed()[499].close.to_bits()
        );
        assert!(first.closed().iter().all(|bar| bar.close > 0.0));
    }

    #[test]
    fn bar_count_is_independent_of_period_and_same_for_every_symbol() {
        for period in [Period::Min1, Period::Min5, Period::Hour1, Period::Day1] {
            let series = build_matrix_series(7, period, 1_234).expect("valid deterministic series");
            assert_eq!(series.closed().len(), 1_234);
        }
    }

    #[test]
    fn matrix_tick_feed_advances_prices_and_rolls_bars() {
        let series = build_matrix_series(3, Period::Min1, 100).expect("valid deterministic series");
        let last = series.last().expect("non-empty series");
        let mut feed = matrix_tick_feed(3, Period::Min1, last);
        let mut previous = last.close;
        for _ in 0..crate::TICKS_PER_BAR {
            let tick = feed.next_tick();
            assert!(tick.price > 0.0);
            assert_ne!(tick.price, previous);
            previous = tick.price;
        }
        // The 17th tick starts a new bar bucket.
        let rolled = feed.next_tick();
        assert!(rolled.ts > last.ts);
    }
}
