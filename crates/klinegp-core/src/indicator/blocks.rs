//! 指标输出的分块摘要索引：为全览/密集缩放下的 autoscale 提供精确 min/max，
//! 为像素列代表/LOD 查询提供 last-finite 与 NaN 摘要。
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
    first_nonfinite_offset: Option<usize>,
    last_nonfinite_offset: Option<usize>,
}

/// 某个 `f64` 输出数组的分块摘要（块大小 [`OUTPUT_BLOCK_SIZE`]）。
///
/// 由 `IndicatorRuntime` 维护：`refresh` 只在新增完整块时扫描该块（64 个值），
/// 无数据变化时每帧 `sync` 的维护成本为 O(1)。查询方法对任意下标区间精确：
/// 完整块用摘要，块边界与末尾不足一块的部分直接读取 `values`。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutputBlocks {
    blocks: Vec<Block>,
    /// 已摘要完整块中第一个非有限值的绝对下标（快速全范围查询缓存）。
    first_nonfinite_index: Option<usize>,
    /// 已摘要完整块中最后一个非有限值的绝对下标。
    last_nonfinite_index: Option<usize>,
    /// 已摘要完整块中所有有限值的全局 min/max（无完整有限值时 None）。
    finite_min_max: Option<(f64, f64)>,
}

impl OutputBlocks {
    /// 空摘要（尚无任何完整块）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 已摘要覆盖的元素数（总是 [`OUTPUT_BLOCK_SIZE`] 的整数倍）。
    #[inline]
    pub fn covered_len(&self) -> usize {
        self.blocks.len() * OUTPUT_BLOCK_SIZE
    }

    /// 清空摘要（全量 rebuild 前调用）。
    pub(crate) fn clear(&mut self) {
        self.blocks.clear();
        self.first_nonfinite_index = None;
        self.last_nonfinite_index = None;
        self.finite_min_max = None;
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
            self.recompute_global_summaries();
        }
        for block_index in self.blocks.len()..complete {
            let start = block_index * OUTPUT_BLOCK_SIZE;
            let mut block = Block {
                min: f64::INFINITY,
                max: f64::NEG_INFINITY,
                last_finite: None,
                last_offset: 0,
                any_nonfinite: false,
                first_nonfinite_offset: None,
                last_nonfinite_offset: None,
            };
            for (offset, &value) in values[start..start + OUTPUT_BLOCK_SIZE].iter().enumerate() {
                if value.is_finite() {
                    block.min = block.min.min(value);
                    block.max = block.max.max(value);
                    block.last_finite = Some(value);
                    block.last_offset = offset;
                } else {
                    block.any_nonfinite = true;
                    if block.first_nonfinite_offset.is_none() {
                        block.first_nonfinite_offset = Some(offset);
                    }
                    block.last_nonfinite_offset = Some(offset);
                }
            }
            if let Some(offset) = block.first_nonfinite_offset
                && self.first_nonfinite_index.is_none()
            {
                self.first_nonfinite_index = Some(start + offset);
            }
            if let Some(offset) = block.last_nonfinite_offset {
                self.last_nonfinite_index = Some(start + offset);
            }
            if block.min <= block.max {
                self.finite_min_max = Some(match self.finite_min_max {
                    Some((min, max)) => (min.min(block.min), max.max(block.max)),
                    None => (block.min, block.max),
                });
            }
            self.blocks.push(block);
        }
    }

    /// 摘要截断后从剩余完整块重建全局缓存（低频 O(blocks) 路径）。
    fn recompute_global_summaries(&mut self) {
        self.first_nonfinite_index = None;
        self.last_nonfinite_index = None;
        self.finite_min_max = None;
        for (block_index, block) in self.blocks.iter().enumerate() {
            let start = block_index * OUTPUT_BLOCK_SIZE;
            if let Some(offset) = block.first_nonfinite_offset
                && self.first_nonfinite_index.is_none()
            {
                self.first_nonfinite_index = Some(start + offset);
            }
            if let Some(offset) = block.last_nonfinite_offset {
                self.last_nonfinite_index = Some(start + offset);
            }
            if block.min <= block.max {
                self.finite_min_max = Some(match self.finite_min_max {
                    Some((min, max)) => (min.min(block.min), max.max(block.max)),
                    None => (block.min, block.max),
                });
            }
        }
    }

    /// `range` 内所有有限值的最小/最大；没有有限值返回 `None`。
    ///
    /// 语义与逐值 `if value.is_finite() { min = min.min(value); max = max.max(value) }`
    /// 一致（NaN/Inf 忽略）；越界区间按 `values.len()` 截断。
    #[inline]
    pub fn min_max(&self, values: &[f64], range: Range<usize>) -> Option<(f64, f64)> {
        let range = clamp_range(values, range);
        if range.is_empty() {
            return None;
        }
        let covered = self.covered_len();
        // 完整前缀用增量维护的全局 min/max，只需再合并未覆盖尾部。
        if range.start == 0 && range.end >= covered {
            let mut result = self.finite_min_max;
            for &value in &values[covered..range.end] {
                if value.is_finite() {
                    result = Some(match result {
                        Some((min, max)) => (min.min(value), max.max(value)),
                        None => (value, value),
                    });
                }
            }
            return result;
        }
        if self.finite_min_max.is_none() && range.end <= covered {
            return None;
        }
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut found = false;
        let mut index = range.start;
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
    #[inline]
    pub fn any_nonfinite(&self, values: &[f64], range: Range<usize>) -> bool {
        let range = clamp_range(values, range);
        if range.is_empty() {
            return false;
        }
        let covered = self.covered_len();
        // 完整前缀（可含未覆盖尾部）直接查全局缓存；全有限摘要的任意子区间
        // 也无需扫描块。
        if range.start == 0 && range.end >= covered {
            if self.first_nonfinite_index.is_some() {
                return true;
            }
            return values[covered..range.end]
                .iter()
                .any(|value| !value.is_finite());
        }
        if self.first_nonfinite_index.is_none() && range.end <= covered {
            return false;
        }
        let mut index = range.start;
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
    #[inline]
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

    /// `range` 内最后一个非有限值（NaN/±Inf）的下标；不存在返回 `None`。
    ///
    /// 语义与逐值反向查找第一个 `!value.is_finite()` 的下标一致；越界区间按
    /// `values.len()` 截断。与 [`Self::last_finite`] 配合可精确判断某像素列内
    /// 最后一个有限值之后是否还有 NaN/±Inf（决定折线是否在该列之后断线）。
    #[inline]
    pub fn last_nonfinite(&self, values: &[f64], range: Range<usize>) -> Option<usize> {
        let range = clamp_range(values, range);
        if range.is_empty() {
            return None;
        }
        let covered = self.covered_len();
        if range.start == 0 && range.end >= covered {
            if let Some(offset) = values[covered..range.end]
                .iter()
                .rposition(|value| !value.is_finite())
            {
                return Some(covered + offset);
            }
            return self.last_nonfinite_index;
        }
        if self.first_nonfinite_index.is_none() && range.end <= covered {
            return None;
        }
        let mut position = range.end;
        while position > range.start && !position.is_multiple_of(OUTPUT_BLOCK_SIZE) {
            position -= 1;
            if !values[position].is_finite() {
                return Some(position);
            }
        }
        while position > range.start {
            let block_index = position / OUTPUT_BLOCK_SIZE - 1;
            let block_start = block_index * OUTPUT_BLOCK_SIZE;
            if block_start >= range.start && block_index < self.blocks.len() {
                let block = self.blocks[block_index];
                if let Some(offset) = block.last_nonfinite_offset {
                    return Some(block_start + offset);
                }
                position = block_start;
            } else if block_index < self.blocks.len() {
                for index in (range.start..position).rev() {
                    if !values[index].is_finite() {
                        return Some(index);
                    }
                }
                return None;
            } else {
                for index in (block_start.max(range.start)..position).rev() {
                    if !values[index].is_finite() {
                        return Some(index);
                    }
                }
                position = block_start;
            }
        }
        None
    }

    /// `range` 内第一个非有限值（NaN/±Inf）的下标；不存在返回 `None`。
    ///
    /// 语义与逐值正向查找第一个 `!value.is_finite()` 的下标一致；越界区间按
    /// `values.len()` 截断。折线列聚合用它定位列内第一次断线；最后一次断线
    /// 决定列尾是否还能开启新段（见 [`Self::last_nonfinite`]）。
    #[inline]
    pub fn first_nonfinite(&self, values: &[f64], range: Range<usize>) -> Option<usize> {
        let range = clamp_range(values, range);
        if range.is_empty() {
            return None;
        }
        let covered = self.covered_len();
        if range.start == 0 && range.end >= covered {
            if let Some(index) = self.first_nonfinite_index {
                return Some(index);
            }
            return values[covered..range.end]
                .iter()
                .position(|value| !value.is_finite())
                .map(|offset| covered + offset);
        }
        if self.first_nonfinite_index.is_none() && range.end <= covered {
            return None;
        }
        let end = range.end;
        let mut position = range.start;
        while position < end && !position.is_multiple_of(OUTPUT_BLOCK_SIZE) {
            if !values[position].is_finite() {
                return Some(position);
            }
            position += 1;
        }
        while position < end {
            let block_index = position / OUTPUT_BLOCK_SIZE;
            let block_end = (block_index + 1) * OUTPUT_BLOCK_SIZE;
            if block_index < self.blocks.len() && block_end <= end {
                let block = self.blocks[block_index];
                if let Some(offset) = block.first_nonfinite_offset {
                    return Some(position + offset);
                }
                position = block_end;
            } else {
                if let Some(offset) = values[position..end]
                    .iter()
                    .position(|value| !value.is_finite())
                {
                    return Some(position + offset);
                }
                return None;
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

    fn naive_last_nonfinite(values: &[f64], range: Range<usize>) -> Option<usize> {
        let end = range.end.min(values.len());
        let start = range.start.min(end);
        (start..end).rev().find(|&index| !values[index].is_finite())
    }

    fn naive_first_nonfinite(values: &[f64], range: Range<usize>) -> Option<usize> {
        let end = range.end.min(values.len());
        let start = range.start.min(end);
        (start..end).find(|&index| !values[index].is_finite())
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

        values[5] = f64::NEG_INFINITY;
        values[70] = f64::NAN;
        values[129] = f64::INFINITY;
        values[240] = f64::NAN;
        let mut blocks = OutputBlocks::new();
        blocks.refresh(&values, 192);
        assert_eq!(blocks.covered_len(), 192);
        for start in [
            0usize, 1, 5, 6, 10, 63, 64, 65, 70, 71, 127, 128, 129, 130, 131, 191, 192, 193, 240,
            255,
        ] {
            for end in [
                start,
                start + 1,
                5,
                6,
                64,
                65,
                70,
                71,
                128,
                129,
                130,
                131,
                192,
                193,
                241,
                256,
                300,
            ] {
                assert_eq!(
                    blocks.last_nonfinite(&values, start..end),
                    naive_last_nonfinite(&values, start..end),
                    "nonfinite range [{start},{end})"
                );
                assert_eq!(
                    blocks.first_nonfinite(&values, start..end),
                    naive_first_nonfinite(&values, start..end),
                    "first nonfinite range [{start},{end})"
                );
            }
        }
        // 未覆盖尾部（forming/尚未 refresh）仍逐值扫描。
        let mut tail_values = vec![0.0; 256];
        tail_values[70] = f64::NAN;
        tail_values[129] = f64::INFINITY;
        tail_values[254] = f64::NAN;
        let mut blocks = OutputBlocks::new();
        blocks.refresh(&tail_values, 128);
        assert_eq!(blocks.last_nonfinite(&tail_values, 100..256), Some(254));
        assert_eq!(blocks.last_nonfinite(&tail_values, 100..200), Some(129));
        assert_eq!(blocks.last_nonfinite(&tail_values, 64..129), Some(70));
        assert_eq!(blocks.last_nonfinite(&tail_values, 100..129), None);
        assert_eq!(blocks.last_nonfinite(&tail_values, 100..100), None);
        assert_eq!(blocks.first_nonfinite(&tail_values, 0..128), Some(70));
        assert_eq!(blocks.first_nonfinite(&tail_values, 0..129), Some(70));
        assert_eq!(blocks.first_nonfinite(&tail_values, 100..256), Some(129));
        assert_eq!(blocks.first_nonfinite(&tail_values, 130..256), Some(254));
        assert_eq!(blocks.first_nonfinite(&tail_values, 130..254), None);
        assert_eq!(blocks.first_nonfinite(&tail_values, 256..300), None);
        for start in [0usize, 1, 5, 63, 64, 65, 70, 71, 127, 128, 129, 130] {
            for end in [start, start + 1, 64, 65, 70, 71, 128, 129, 130, 200, 256] {
                assert_eq!(
                    blocks.first_nonfinite(&tail_values, start..end),
                    naive_first_nonfinite(&tail_values, start..end),
                    "tail first nonfinite range [{start},{end})"
                );
            }
        }
    }

    #[test]
    fn cached_nonfinite_bounds_track_refresh_truncate_clear_and_tail() {
        let mut values = vec![0.0; 512];
        values[5] = f64::NAN;
        values[70] = f64::INFINITY;
        values[129] = f64::NEG_INFINITY;
        values[240] = f64::NAN;
        values[300] = f64::NAN;
        values[10] = -5.0;
        values[20] = 42.0;
        let mut blocks = OutputBlocks::new();
        blocks.refresh(&values, 256);
        assert_eq!(blocks.covered_len(), 256);
        assert_eq!(blocks.first_nonfinite_index, Some(5));
        assert_eq!(blocks.last_nonfinite_index, Some(240));
        assert_eq!(blocks.finite_min_max, Some((-5.0, 42.0)));
        assert_eq!(blocks.min_max(&values, 0..256), Some((-5.0, 42.0)));
        assert!(blocks.any_nonfinite(&values, 0..256));
        assert!(!blocks.any_nonfinite(&values, 6..70));
        assert!(!blocks.any_nonfinite(&values, 71..129));
        assert_eq!(blocks.first_nonfinite(&values, 0..256), Some(5));
        assert_eq!(blocks.last_nonfinite(&values, 0..256), Some(240));

        // 追加完整块：缓存只更新新增块中的首/末非有限值。
        blocks.refresh(&values, 512);
        assert_eq!(blocks.covered_len(), 512);
        assert_eq!(blocks.first_nonfinite_index, Some(5));
        assert_eq!(blocks.last_nonfinite_index, Some(300));
        assert_eq!(blocks.finite_min_max, Some((-5.0, 42.0)));
        assert_eq!(blocks.last_nonfinite(&values, 0..512), Some(300));

        // 截断摘要：剩余块中的首/末缓存必须重建，不保留被截断块的陈旧下标。
        blocks.refresh(&values, 128);
        assert_eq!(blocks.covered_len(), 128);
        assert_eq!(blocks.first_nonfinite_index, Some(5));
        assert_eq!(blocks.last_nonfinite_index, Some(70));
        assert_eq!(blocks.finite_min_max, Some((-5.0, 42.0)));
        assert_eq!(blocks.first_nonfinite(&values, 0..128), Some(5));
        assert_eq!(blocks.last_nonfinite(&values, 0..128), Some(70));
        let cloned = blocks.clone();
        assert_eq!(cloned, blocks);
        assert_eq!(cloned.first_nonfinite_index, Some(5));
        assert_eq!(cloned.last_nonfinite_index, Some(70));

        blocks.clear();
        assert_eq!(blocks.covered_len(), 0);
        assert_eq!(blocks.first_nonfinite_index, None);
        assert_eq!(blocks.last_nonfinite_index, None);
        assert_eq!(blocks.finite_min_max, None);
        assert_eq!(blocks.min_max(&values, 0..64), Some((-5.0, 42.0)));
        assert!(blocks.any_nonfinite(&values, 0..64));
        assert_eq!(blocks.first_nonfinite(&values, 0..64), Some(5));
        assert_eq!(blocks.last_nonfinite(&values, 0..64), Some(5));

        // 已摘要前缀全有限、未覆盖尾部含 NaN：fast path 必须继续扫描尾部。
        let mut tail_values = vec![1.0; 192];
        tail_values[130] = f64::NAN;
        tail_values[180] = f64::INFINITY;
        tail_values[181] = 99.0;
        let mut blocks = OutputBlocks::new();
        blocks.refresh(&tail_values, 128);
        assert_eq!(blocks.first_nonfinite_index, None);
        assert_eq!(blocks.last_nonfinite_index, None);
        assert_eq!(blocks.finite_min_max, Some((1.0, 1.0)));
        assert_eq!(blocks.min_max(&tail_values, 0..192), Some((1.0, 99.0)));
        assert_eq!(blocks.min_max(&tail_values, 0..128), Some((1.0, 1.0)));
        assert!(blocks.any_nonfinite(&tail_values, 0..192));
        assert_eq!(blocks.first_nonfinite(&tail_values, 0..192), Some(130));
        assert_eq!(blocks.last_nonfinite(&tail_values, 0..192), Some(180));
        assert!(!blocks.any_nonfinite(&tail_values, 0..128));
        assert_eq!(blocks.first_nonfinite(&tail_values, 0..128), None);
        assert_eq!(blocks.last_nonfinite(&tail_values, 0..128), None);
    }
}
