//! Series closed bar 的 64-bar 完整块摘要。
//!
//! 摘要只覆盖 `Series::closed` 的完整块，供 Column LOD 在整块位于同一像素列时
//! 直接聚合，避免逐根扫描百万级 bar；尾部不足一块与 forming bar 永远由调用者逐 bar 处理。

use super::bar::Bar;

/// 每个 Series 块摘要包含的 closed bar 数。
pub(crate) const BAR_BLOCK_SIZE: usize = 64;

/// 一个完整 64-bar closed 块的列聚合摘要。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BarBlock {
    /// 块内 bar 数（恒为 [`BAR_BLOCK_SIZE`]）。
    pub(crate) count: usize,
    pub(crate) min_low: f64,
    pub(crate) max_high: f64,
    pub(crate) first_open: f64,
    pub(crate) last_close: f64,
}

impl BarBlock {
    /// 对恰好一个完整块的 bar 计算摘要。
    pub(crate) fn from_bars(bars: &[Bar]) -> Self {
        debug_assert_eq!(bars.len(), BAR_BLOCK_SIZE);
        let first = &bars[0];
        let mut min_low = first.low;
        let mut max_high = first.high;
        for bar in &bars[1..] {
            min_low = min_low.min(bar.low);
            max_high = max_high.max(bar.high);
        }
        Self {
            count: bars.len(),
            min_low,
            max_high,
            first_open: first.open,
            last_close: bars[bars.len() - 1].close,
        }
    }
}
