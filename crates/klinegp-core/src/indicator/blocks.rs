//! 指标输出的分块摘要索引：为全览/密集缩放下的 autoscale 提供精确 min/max，
//! 为未来的列代表/LOD 查询提供 last-finite 与 NaN 摘要。
//!
//! 摘要只覆盖已经提交的前缀中的 **完整** 块；尾部（含 forming 行）始终由查询者
//! 直接扫描原始切片。这样 `IndicatorRuntime` 追加 closed bar 时只需维护新完成的块，
//! forming 行的暂态截断/重算不会让摘要失效。

use std::ops::Range;

/// 每个摘要块包含的输出元素个数。
pub const OUTPUT_BLOCK_SIZE: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Block {
    min: f64,
    max: f64,
    last_finite: Option<f64>,
    last_offset: usize,
    any_nonfinite: bool,
}

/// 某个 `f64` 输出数组的分块摘要（块大小 [`OUTPUT_BLOCK_SIZE`]）。
///
/// 由 `IndicatorRuntime` 维护：`refresh` 只在新增完整块时扫描该块（64 个值），
/// 无数据变化时每帧 `sync` 的维护成本为 O(1)。查询方法对任意下标区间精确：
/// 完整块用摘要，块边界与末尾不足一块的部分直接读取 `values`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutputBlocks {
    blocks: Vec<Block>,
}

impl OutputBlocks {
    /// 空摘要（尚无任何完整块）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 已摘要覆盖的元素数（总是 [`OUTPUT_BLOCK_SIZE`] 的整数倍）。
    pub fn covered_len(&self) -> usize {
        self.blocks.len() * OUTPUT_BLOCK_SIZE
    }

    /// 清空摘要（全量 rebuild 前调用）。
    pub(crate) fn clear(&mut self) {
        self.blocks.clear();
    }

    /// 把摘要补齐到 `prefix_len.min(values.len())` 内的所有完整块。
    ///
    /// 已有完整块不重算；超过 `prefix_len` 的摘要块被截断。只应由
    /// `IndicatorRuntime` 在 closed outputs 确定后调用。
    pub(crate) fn refresh(&mut self, values: &[f64], prefix_len: usize) {
        let covered_len = prefix_len.min(values.len());
        let complete = covered_len / OUTPUT_BLOCK_SIZE;
        if self.blocks.len() > complete {
            self.blocks.truncate(complete);
        }
        for block_index in self.blocks.len()..complete {
            let start = block_index * OUTPUT_BLOCK_SIZE;
            let mut block = Block {
                min: f64::INFINITY,
                max: f64::NEG_INFINITY,
                last_finite: None,
                last_offset: 0,
                any_nonfinite: false,
            };
            for (offset, &value) in values[start..start + OUTPUT_BLOCK_SIZE].iter().enumerate() {
                if value.is_finite() {
                    block.min = block.min.min(value);
                    block.max = block.max.max(value);
                    block.last_finite = Some(value);
                    block.last_offset = offset;
                } else {
                    block.any_nonfinite = true;
                }
            }
            self.blocks.push(block);
        }
    }

    /// `range` 内所有有限值的最小/最大；没有有限值返回 `None`。
    ///
    /// 语义与逐值 `if value.is_finite() { min = min.min(value); max = max.max(value) }`
    /// 一致（NaN/Inf 忽略）；越界区间按 `values.len()` 截断。
    pub fn min_max(&self, values: &[f64], range: Range<usize>) -> Option<(f64, f64)> {
        let range = clamp_range(values, range);
        if range.is_empty() {
            return None;
        }
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut found = false;
        let mut index = range.start;
        let covered = self.covered_len();
        if index < covered {
            let left_end = (index.div_ceil(OUTPUT_BLOCK_SIZE) * OUTPUT_BLOCK_SIZE)
                .min(range.end)
                .min(covered);
            for &value in &values[index..left_end] {
                if value.is_finite() {
                    min = min.min(value);
                    max = max.max(value);
                    found = true;
                }
            }
            index = left_end;
            if index < covered {
                let block_start = index / OUTPUT_BLOCK_SIZE;
                let block_end = (range.end / OUTPUT_BLOCK_SIZE).min(self.blocks.len());
                if block_start < block_end {
                    for block in &self.blocks[block_start..block_end] {
                        if block.min <= block.max {
                            min = min.min(block.min);
                            max = max.max(block.max);
                            found = true;
                        }
                    }
                    index = block_end * OUTPUT_BLOCK_SIZE;
                }
            }
        }
        for &value in &values[index..range.end] {
            if value.is_finite() {
                min = min.min(value);
                max = max.max(value);
                found = true;
            }
        }
        found.then_some((min, max))
    }

    /// `range` 内是否存在任何非有限值（NaN/±Inf）。语义与逐值 `!value.is_finite()` 一致。
    pub fn any_nonfinite(&self, values: &[f64], range: Range<usize>) -> bool {
        let range = clamp_range(values, range);
        if range.is_empty() {
            return false;
        }
        let mut index = range.start;
        let covered = self.covered_len();
        if index < covered {
            let left_end = (index.div_ceil(OUTPUT_BLOCK_SIZE) * OUTPUT_BLOCK_SIZE)
                .min(range.end)
                .min(covered);
            if values[index..left_end]
                .iter()
                .any(|value| !value.is_finite())
            {
                return true;
            }
            index = left_end;
            if index < covered {
                let block_start = index / OUTPUT_BLOCK_SIZE;
                let block_end = (range.end / OUTPUT_BLOCK_SIZE).min(self.blocks.len());
                if block_start < block_end {
                    if self.blocks[block_start..block_end]
                        .iter()
                        .any(|block| block.any_nonfinite)
                    {
                        return true;
                    }
                    index = block_end * OUTPUT_BLOCK_SIZE;
                }
            }
        }
        values[index..range.end]
            .iter()
            .any(|value| !value.is_finite())
    }

    /// `range` 内最后一个有限值及其下标；没有有限值返回 `None`。
    pub fn last_finite(&self, values: &[f64], range: Range<usize>) -> Option<(usize, f64)> {
        let range = clamp_range(values, range);
        if range.is_empty() {
            return None;
        }
        let mut position = range.end;
        while position > range.start && !position.is_multiple_of(OUTPUT_BLOCK_SIZE) {
            position -= 1;
            let value = values[position];
            if value.is_finite() {
                return Some((position, value));
            }
        }
        while position > range.start {
            let block_index = position / OUTPUT_BLOCK_SIZE - 1;
            let block_start = block_index * OUTPUT_BLOCK_SIZE;
            // 只有完整落在查询区间内且已被摘要覆盖的块才能使用摘要。
            // 起点在块中间的首块必须直接扫描，否则可能返回 range.start 之前的值。
            if block_start >= range.start && block_index < self.blocks.len() {
                let block = self.blocks[block_index];
                if let Some(value) = block.last_finite {
                    return Some((block_start + block.last_offset, value));
                }
                position = block_start;
            } else if block_index < self.blocks.len() {
                // 部分覆盖的首块：扫描该块落在区间内的部分后即到区间起点。
                for index in (range.start..position).rev() {
                    let value = values[index];
                    if value.is_finite() {
                        return Some((index, value));
                    }
                }
                return None;
            } else {
                // 未覆盖的尾部块（forming / 尚未 refresh）：逐值向前扫描。
                for index in (block_start.max(range.start)..position).rev() {
                    let value = values[index];
                    if value.is_finite() {
                        return Some((index, value));
                    }
                }
                position = block_start;
            }
        }
        None
    }
}

fn clamp_range(values: &[f64], range: Range<usize>) -> Range<usize> {
    let end = range.end.min(values.len());
    let start = range.start.min(end);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn naive_last_finite(values: &[f64], range: Range<usize>) -> Option<(usize, f64)> {
        let end = range.end.min(values.len());
        let start = range.start.min(end);
        (start..end)
            .rev()
            .find_map(|index| values[index].is_finite().then_some((index, values[index])))
    }

    #[test]
    fn last_finite_ignores_earlier_values_in_partial_first_block() {
        // 块 0 只在区间起点之前有有限值；查询 [10,64) 必须返回 None。
        let mut values = vec![f64::NAN; 256];
        values[2] = 1.0;
        values[12] = f64::INFINITY;
        let mut blocks = OutputBlocks::new();
        blocks.refresh(&values, 128);
        assert_eq!(blocks.covered_len(), 128);
        assert_eq!(blocks.last_finite(&values, 10..64), None);
        assert_eq!(blocks.last_finite(&values, 0..64), Some((2, 1.0)));
        assert_eq!(naive_last_finite(&values, 10..64), None);

        // 块 0 末尾与块 1 内有有限值：部分首块 + 后续完整摘要块。
        values[63] = 2.0;
        values[70] = 3.0;
        let mut blocks = OutputBlocks::new();
        blocks.refresh(&values, 128);
        assert_eq!(blocks.last_finite(&values, 10..64), Some((63, 2.0)));
        assert_eq!(blocks.last_finite(&values, 10..128), Some((70, 3.0)));
        assert_eq!(blocks.last_finite(&values, 10..71), Some((70, 3.0)));
        assert_eq!(blocks.last_finite(&values, 64..128), Some((70, 3.0)));

        // 块 2/3 为未摘要尾部（forming/新 closed），首块也非从块边界开始。
        values[140] = 4.0;
        values[200] = 5.0;
        let mut blocks = OutputBlocks::new();
        blocks.refresh(&values, 128);
        assert_eq!(blocks.last_finite(&values, 10..256), Some((200, 5.0)));
        assert_eq!(blocks.last_finite(&values, 130..160), Some((140, 4.0)));
        assert_eq!(blocks.last_finite(&values, 131..256), Some((200, 5.0)));
        for start in [0usize, 1, 10, 63, 64, 65, 127, 128, 130, 131] {
            for end in [start, start + 1, 64, 65, 128, 140, 141, 200, 256, 300] {
                assert_eq!(
                    blocks.last_finite(&values, start..end),
                    naive_last_finite(&values, start..end),
                    "range [{start},{end})"
                );
            }
        }
    }
}
