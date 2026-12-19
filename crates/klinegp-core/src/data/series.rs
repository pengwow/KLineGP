//! K 线序列：严格递增的 closed 数组 + 可选的唯一 forming bar。

use super::bar::Bar;
use super::blocks::{BAR_BLOCK_SIZE, BarBlock};
use super::error::SeriesError;
use super::period::Period;
use super::symbol::SymbolId;
use super::tick::{DropReason, Tick, TickOutcome};

/// 按时间严格递增的 bar 序列，含唯一可变的 forming bar、变更计数 `revision` 与历史原点 `epoch`。
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    symbol: SymbolId,
    period: Period,
    closed: Vec<Bar>,
    /// 与 `closed` 的完整 64-bar 块对齐的列聚合摘要（尾部不足一块不收录）。
    bar_blocks: Vec<BarBlock>,
    forming: Option<Bar>,
    revision: u64,
    epoch: u64,
}

impl Series {
    /// 创建空序列（无 closed、无 forming），`revision = 0`、`epoch = 0`。
    pub fn new(symbol: impl Into<SymbolId>, period: Period) -> Self {
        Self {
            symbol: symbol.into(),
            period,
            closed: Vec::new(),
            bar_blocks: Vec::new(),
            forming: None,
            revision: 0,
            epoch: 0,
        }
    }

    /// 用已收盘 bar 构造；等价于逐个 `append_closed`，遇到错误立即返回且状态不落盘。
    pub fn from_closed(
        symbol: impl Into<SymbolId>,
        period: Period,
        bars: impl IntoIterator<Item = Bar>,
    ) -> Result<Self, SeriesError> {
        let mut series = Self::new(symbol, period);
        for bar in bars {
            series.append_closed(bar)?;
        }
        Ok(series)
    }

    /// 标的标识符。
    pub fn symbol(&self) -> &SymbolId {
        &self.symbol
    }

    /// 序列周期。
    pub fn period(&self) -> Period {
        self.period
    }

    /// 已收盘 bar 数量。
    pub fn len_closed(&self) -> usize {
        self.closed.len()
    }

    /// closed + forming（若存在）的 bar 总数。
    pub fn len(&self) -> usize {
        self.closed.len() + usize::from(self.forming.is_some())
    }

    /// 序列是否为空（无 closed 且无 forming）。
    pub fn is_empty(&self) -> bool {
        self.closed.is_empty() && self.forming.is_none()
    }

    /// 全部已收盘 bar 的只读切片（严格递增、均已校验）。
    pub fn closed(&self) -> &[Bar] {
        &self.closed
    }

    /// 返回已收盘区间的半开切片 `[start, end_exclusive)`，不复制；越界或 `start > end_exclusive` 返回 `None`。
    pub fn closed_range(&self, start: usize, end_exclusive: usize) -> Option<&[Bar]> {
        if start > end_exclusive || end_exclusive > self.closed.len() {
            return None;
        }
        self.closed.get(start..end_exclusive)
    }

    /// 当前 forming bar 的只读引用（若存在）。
    pub fn forming(&self) -> Option<&Bar> {
        self.forming.as_ref()
    }

    /// 按 bar 下标取拷贝：先索引 closed，再索引 forming；越界返回 `None`。
    pub fn get(&self, index: usize) -> Option<Bar> {
        if index < self.closed.len() {
            self.closed.get(index).copied()
        } else if index == self.closed.len() {
            self.forming
        } else {
            None
        }
    }

    /// 最后一根 bar 的拷贝：forming 优先，否则 closed 最后一根；空序列返回 `None`。
    pub fn last(&self) -> Option<Bar> {
        self.forming.or_else(|| self.closed.last().copied())
    }

    /// 从 0 起每次有效变更加 1 的修订计数（无符号回绕不作保证，实际不可触达）。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 序列历史原点 epoch：初始 0，每次成功前插历史后 `wrapping_add(1)`。
    ///
    /// 仅用于检测“历史被前插”以触发指标全量重建；实时 `append_closed` /
    /// `apply_tick` 与 `from_closed` 均不改变 epoch。
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// closed 的完整 64-bar 块摘要（crate 内部 Column LOD 使用）；尾部不足一块不包含。
    pub(crate) fn bar_blocks(&self) -> &[BarBlock] {
        &self.bar_blocks
    }

    /// 补齐新完成的完整块；已有块不重算，超出 closed 的块截断（正常 append 不会截断）。
    fn refresh_bar_blocks(&mut self) {
        let complete = self.closed.len() / BAR_BLOCK_SIZE;
        if self.bar_blocks.len() > complete {
            self.bar_blocks.truncate(complete);
        }
        for block_index in self.bar_blocks.len()..complete {
            let start = block_index * BAR_BLOCK_SIZE;
            let block = BarBlock::from_bars(&self.closed[start..start + BAR_BLOCK_SIZE]);
            self.bar_blocks.push(block);
        }
    }

    /// 历史前插等改变早期块内容的路径：从当前 closed 重建全部摘要。
    fn rebuild_bar_blocks(&mut self) {
        self.bar_blocks.clear();
        self.refresh_bar_blocks();
    }

    /// 把连续索引映射为连续时间（UTC 毫秒，`f64`）。
    ///
    /// 索引分母为全部 bar（含 forming）。空序列或 `index` 非有限返回 `None`；
    /// 单根 bar 时任意有限索引都返回该 bar 的 `ts`。`[0, len-1]` 内按相邻
    /// bar 的实际 `ts` 分段线性插值（不假设等距）；区间外按首/末段斜率外推。
    /// 计算结果非有限时返回 `None`。
    pub fn float_index_to_time(&self, index: f64) -> Option<f64> {
        if !index.is_finite() {
            return None;
        }
        let count = self.len();
        if count == 0 {
            return None;
        }
        if count == 1 {
            return Some(self.get(0)?.ts as f64);
        }
        let last = count - 1;
        let first_ts = self.get(0)?.ts as f64;
        let second_ts = self.get(1)?.ts as f64;
        let last_ts = self.get(last)?.ts as f64;
        let previous_ts = self.get(last - 1)?.ts as f64;
        let value = if index <= 0.0 {
            first_ts + index * (second_ts - first_ts)
        } else if index >= last as f64 {
            last_ts + (index - last as f64) * (last_ts - previous_ts)
        } else {
            let lower = index.floor() as usize;
            let lower_ts = self.get(lower)?.ts as f64;
            let upper_ts = self.get(lower + 1)?.ts as f64;
            lower_ts + (index - lower as f64) * (upper_ts - lower_ts)
        };
        value.is_finite().then_some(value)
    }

    /// 把连续时间（UTC 毫秒，`f64`）映射为连续索引；`float_index_to_time` 的逆。
    ///
    /// 空序列或 `time_ms` 非有限返回 `None`；单根 bar 时任意有限时间映射为 0。
    /// 时间落在 bar 范围内时按相邻 `ts` 分段线性插值（非等距时间戳按真实间距），
    /// 早于首根/晚于末根时分别按首段/末段斜率外推。计算结果非有限时返回 `None`。
    pub fn time_to_float_index(&self, time_ms: f64) -> Option<f64> {
        if !time_ms.is_finite() {
            return None;
        }
        let count = self.len();
        if count == 0 {
            return None;
        }
        if count == 1 {
            return Some(0.0);
        }
        let last = count - 1;
        let first_ts = self.get(0)?.ts as f64;
        let second_ts = self.get(1)?.ts as f64;
        let last_ts = self.get(last)?.ts as f64;
        let previous_ts = self.get(last - 1)?.ts as f64;
        let value = if time_ms <= first_ts {
            (time_ms - first_ts) / (second_ts - first_ts)
        } else if time_ms >= last_ts {
            (last - 1) as f64 + (time_ms - previous_ts) / (last_ts - previous_ts)
        } else {
            let mut lower = 0_usize;
            let mut upper = last;
            while lower + 1 < upper {
                let middle = (lower + upper) / 2;
                let middle_ts = self.get(middle)?.ts as f64;
                if middle_ts <= time_ms {
                    lower = middle;
                } else {
                    upper = middle;
                }
            }
            let lower_ts = self.get(lower)?.ts as f64;
            let upper_ts = self.get(upper)?.ts as f64;
            lower as f64 + (time_ms - lower_ts) / (upper_ts - lower_ts)
        };
        value.is_finite().then_some(value)
    }

    /// 在序列最前面插入一批已收盘 bar，成功返回插入数量 k。
    ///
    /// 全部输入先通过 `Bar::validate`，且输入内部时间戳必须严格递增；最后一根
    /// 必须严格早于当前最早 bar（有 closed 时取第一根 closed，否则取 forming；
    /// 空序列无约束），否则返回 `PrependNotOlder`。任一校验失败都不改变序列。
    /// 成功时 `forming` 原样保留，`closed` 按输入顺序前插，`revision` 与 `epoch`
    /// 各 `wrapping_add(1)` 一次（无论插入多少根）；空输入返回 `Ok(0)` 且不改变状态。
    pub fn prepend_closed<I: IntoIterator<Item = Bar>>(
        &mut self,
        bars: I,
    ) -> Result<usize, SeriesError> {
        let incoming: Vec<Bar> = bars.into_iter().collect();
        let Some(first) = incoming.first() else {
            return Ok(0);
        };
        for bar in &incoming {
            bar.validate()?;
        }
        let mut previous = first.ts;
        for bar in &incoming[1..] {
            if bar.ts <= previous {
                return Err(SeriesError::NonIncreasingTimestamp {
                    previous,
                    got: bar.ts,
                });
            }
            previous = bar.ts;
        }
        let got_ts = previous;
        let existing_ts = self
            .closed
            .first()
            .map(|bar| bar.ts)
            .or_else(|| self.forming.as_ref().map(|bar| bar.ts));
        if let Some(existing_ts) = existing_ts
            && got_ts >= existing_ts
        {
            return Err(SeriesError::PrependNotOlder {
                existing_ts,
                got_ts,
            });
        }
        let inserted = incoming.len();
        let old_closed = std::mem::take(&mut self.closed);
        let mut merged = Vec::with_capacity(inserted + old_closed.len());
        merged.extend(incoming);
        merged.extend(old_closed);
        self.closed = merged;
        self.rebuild_bar_blocks();
        self.revision = self.revision.wrapping_add(1);
        self.epoch = self.epoch.wrapping_add(1);
        Ok(inserted)
    }

    /// 追加一根已收盘 bar。
    ///
    /// 规则：先校验；若存在 forming 且 `forming.ts < bar.ts`，先把旧 forming 提升进
    /// closed 再追加；否则要求 `bar.ts` 严格晚于 forming（或最后 closed）的 `ts`，
    /// 否则返回 `NonIncreasingTimestamp`。失败不改变状态；成功 `revision += 1`。
    pub fn append_closed(&mut self, bar: Bar) -> Result<(), SeriesError> {
        bar.validate()?;
        if let Some(forming) = self.forming {
            if bar.ts <= forming.ts {
                return Err(SeriesError::NonIncreasingTimestamp {
                    previous: forming.ts,
                    got: bar.ts,
                });
            }
            // forming 始终晚于最后 closed，提升后仍是严格递增序列。
            self.closed.push(forming);
            self.closed.push(bar);
            self.forming = None;
            self.refresh_bar_blocks();
            self.revision = self.revision.wrapping_add(1);
            return Ok(());
        }
        if let Some(last) = self.closed.last()
            && bar.ts <= last.ts
        {
            return Err(SeriesError::NonIncreasingTimestamp {
                previous: last.ts,
                got: bar.ts,
            });
        }
        self.closed.push(bar);
        self.refresh_bar_blocks();
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// 应用一个已对齐到 bar 起始时间的行情增量 tick。
    ///
    /// 非法 tick 返回 `Err(SeriesError::InvalidTick)` 且状态不变；合法 tick 逐条实现规格
    /// §3.3 规则表：同桶合并为 `UpdatedForming`，更晚建新 forming 为
    /// `RolledForming` / `StartedForming`，过期或已收盘桶返回 `Dropped(reason)` 且
    /// 状态与 `revision` 不变。有效变更使 `revision += 1`。
    pub fn apply_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError> {
        tick.validate().map_err(SeriesError::InvalidTick)?;

        if let Some(mut forming) = self.forming.take() {
            if tick.ts < forming.ts {
                let reason = DropReason::StaleLowerTs {
                    tick_ts: tick.ts,
                    forming_ts: forming.ts,
                };
                self.forming = Some(forming);
                return Ok(TickOutcome::Dropped(reason));
            }
            if tick.ts == forming.ts {
                forming.high = forming.high.max(tick.price);
                forming.low = forming.low.min(tick.price);
                forming.close = tick.price;
                forming.volume += tick.volume_delta;
                self.forming = Some(forming);
                self.revision = self.revision.wrapping_add(1);
                return Ok(TickOutcome::UpdatedForming);
            }
            // tick.ts > forming.ts：旧 forming 原样收盘，新 forming open=high=low=close=price。
            self.closed.push(forming);
            self.refresh_bar_blocks();
            self.forming = Some(new_forming(&tick));
            self.revision = self.revision.wrapping_add(1);
            return Ok(TickOutcome::RolledForming);
        }

        if let Some(last) = self.closed.last()
            && tick.ts <= last.ts
        {
            return Ok(TickOutcome::Dropped(DropReason::AlreadyClosed {
                tick_ts: tick.ts,
                last_closed_ts: last.ts,
            }));
        }
        self.forming = Some(new_forming(&tick));
        self.revision = self.revision.wrapping_add(1);
        Ok(TickOutcome::StartedForming)
    }
}

/// 由 tick 构造一根初始 forming（open=high=low=close=price，volume=volume_delta）。
fn new_forming(tick: &Tick) -> Bar {
    Bar {
        ts: tick.ts,
        open: tick.price,
        high: tick.price,
        low: tick.price,
        close: tick.price,
        volume: tick.volume_delta,
    }
}

#[cfg(test)]
mod bar_block_tests {
    use super::*;

    const BASE: i64 = 1_700_000_000_000;

    fn bar(i: usize) -> Bar {
        let open = 100.0 + (i % 23) as f64 * 0.07;
        let close = open + ((i % 7) as f64 - 3.0) * 0.11;
        Bar {
            ts: BASE + i as i64 * 60_000,
            open,
            high: open.max(close) + 0.5,
            low: open.min(close) - 0.5,
            close,
            volume: 10.0 + i as f64,
        }
    }

    fn older_bar(j: usize) -> Bar {
        let mut bar = bar(j);
        bar.ts = BASE - (10 - j) as i64 * 60_000;
        bar
    }

    fn assert_blocks_match(series: &Series) {
        let blocks = series.bar_blocks();
        assert_eq!(blocks.len(), series.len_closed() / BAR_BLOCK_SIZE);
        for (block_index, block) in blocks.iter().enumerate() {
            let start = block_index * BAR_BLOCK_SIZE;
            let chunk = &series.closed()[start..start + BAR_BLOCK_SIZE];
            let min_low = chunk
                .iter()
                .map(|bar| bar.low)
                .fold(f64::INFINITY, f64::min);
            let max_high = chunk
                .iter()
                .map(|bar| bar.high)
                .fold(f64::NEG_INFINITY, f64::max);
            assert_eq!(block.count, BAR_BLOCK_SIZE);
            assert_eq!(block.min_low, min_low, "block {block_index} min_low");
            assert_eq!(block.max_high, max_high, "block {block_index} max_high");
            assert_eq!(block.first_open, chunk[0].open);
            assert_eq!(block.last_close, chunk[chunk.len() - 1].close);
        }
    }

    #[test]
    fn bar_blocks_track_append_roll_prepend_and_failures() {
        let mut series = Series::new("BLOCKS", Period::Min1);
        assert!(series.bar_blocks().is_empty());
        for i in 0..130 {
            series.append_closed(bar(i)).expect("valid append");
            if i % 17 == 0 {
                assert_blocks_match(&series);
            }
        }
        assert_eq!(series.bar_blocks().len(), 2);
        assert_blocks_match(&series);

        let last_ts = BASE + 129 * 60_000;
        let outcome = series
            .apply_tick(Tick {
                ts: last_ts + 60_000,
                price: 150.0,
                volume_delta: 5.0,
            })
            .expect("valid tick");
        assert!(matches!(outcome, TickOutcome::StartedForming));
        assert_blocks_match(&series);

        let outcome = series
            .apply_tick(Tick {
                ts: last_ts + 60_000,
                price: 151.0,
                volume_delta: 6.0,
            })
            .expect("valid tick");
        assert!(matches!(outcome, TickOutcome::UpdatedForming));
        assert_blocks_match(&series);

        let outcome = series
            .apply_tick(Tick {
                ts: last_ts + 120_000,
                price: 152.0,
                volume_delta: 7.0,
            })
            .expect("valid tick");
        assert!(matches!(outcome, TickOutcome::RolledForming));
        assert_eq!(series.len_closed(), 131);
        assert_blocks_match(&series);

        // append 会先把旧 forming 提升入 closed，再追加新 bar。
        series.append_closed(bar(132)).expect("valid append");
        assert_eq!(series.len_closed(), 133);
        assert_blocks_match(&series);

        // 失败路径不改变 closed 或摘要。
        let before = series.bar_blocks().to_vec();
        assert!(series.append_closed(bar(132)).is_err());
        assert_eq!(series.bar_blocks(), before.as_slice());

        for i in 133..200 {
            series.append_closed(bar(i)).expect("valid append");
            if i % 13 == 0 {
                assert_blocks_match(&series);
            }
        }
        assert_eq!(series.len_closed(), 200);
        assert_eq!(series.bar_blocks().len(), 3);
        assert_blocks_match(&series);

        // 前插改变首个块：必须重建全部摘要，且长度/epoch 语义保持。
        let epoch_before = series.epoch();
        let older: Vec<Bar> = (0..10).map(older_bar).collect();
        assert_eq!(series.prepend_closed(older).expect("valid prepend"), 10);
        assert_eq!(series.epoch(), epoch_before.wrapping_add(1));
        assert_eq!(series.len_closed(), 210);
        assert_eq!(series.bar_blocks().len(), 3);
        assert_blocks_match(&series);

        let cloned = series.clone();
        assert_eq!(cloned.bar_blocks(), series.bar_blocks());
        assert_eq!(cloned, series);
    }
}
