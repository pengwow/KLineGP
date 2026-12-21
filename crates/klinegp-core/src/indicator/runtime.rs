//! 指标运行时：committed closed 状态 + 常量大小 snapshot 的 forming 尾部重算。

use smol_str::SmolStr;

use super::blocks::OutputBlocks;
use super::builtins::create_indicator;
use super::extension::IndicatorSpec;
use super::key::IndicatorKey;
use super::trait_def::{Indicator, IndicatorState, OutputSpec};
use crate::data::{Bar, Series};

/// 一次 `IndicatorRuntime::sync`（或 `IndicatorSet::sync_all` 汇总）的统计。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SyncStats {
    /// 本次同步逐根 step 追加的已收盘 bar 数。
    pub appended_closed: usize,
    /// 本次同步是否用 committed snapshot 重算了 forming 行。
    pub forming_recomputed: bool,
    /// 是否因历史缩短/尾部改写而触发全量重建。
    pub rebuilt: bool,
}

/// 一个指标实例的运行时：保存指标定义、committed 状态与 output-major 数值数组。
pub struct IndicatorRuntime {
    indicator: Box<dyn Indicator>,
    spec: IndicatorSpec,
    display_name: SmolStr,
    committed_state: Box<dyn IndicatorState>,
    committed_closed: usize,
    last_committed: Option<Bar>,
    outputs: Vec<Vec<f64>>,
    /// 与 `outputs` 一一对应的分块摘要，只覆盖 committed closed 的完整块。
    output_blocks: Vec<OutputBlocks>,
    total_len: usize,
    /// 最近一次 sync/rebuild 对应的序列 epoch（初始 0）。
    epoch: u64,
}

impl IndicatorRuntime {
    /// 用实例身份、计算实现与显示名创建空运行时（尚未 sync 任何 bar）。
    pub fn new(
        spec: IndicatorSpec,
        indicator: Box<dyn Indicator>,
        display_name: impl Into<SmolStr>,
    ) -> Self {
        let output_count = indicator.outputs().len();
        let committed_state = indicator.create_state();
        Self {
            indicator,
            spec,
            display_name: display_name.into(),
            committed_state,
            committed_closed: 0,
            last_committed: None,
            outputs: vec![Vec::new(); output_count],
            output_blocks: vec![OutputBlocks::new(); output_count],
            total_len: 0,
            epoch: 0,
        }
    }

    /// 由参数键创建内置指标运行时；非法 key 返回 `None`。
    pub fn from_key(key: &IndicatorKey) -> Option<Self> {
        create_indicator(key).map(|indicator| {
            Self::new(
                IndicatorSpec::Builtin(key.clone()),
                indicator,
                key.display_name(),
            )
        })
    }

    /// 该运行时的实例身份（内置键或自定义定义键）。
    pub fn spec(&self) -> &IndicatorSpec {
        &self.spec
    }

    /// 内置指标键；宿主注册的自定义指标返回 Option::None。
    pub fn builtin_key(&self) -> Option<&IndicatorKey> {
        self.spec.as_builtin()
    }

    /// 图例使用的显示名；内置指标含参数，自定义指标为定义名加参数。
    pub fn display_name(&self) -> &str {
        self.display_name.as_str()
    }

    /// 输出元数据（顺序即输出下标）。
    pub fn outputs(&self) -> &[OutputSpec] {
        self.indicator.outputs()
    }

    /// 前 `warmup` 根 bar 的所有输出缺失。
    pub fn warmup(&self) -> usize {
        self.indicator.warmup()
    }

    /// 各输出数组当前长度，等于 `closed + forming?1:0`。
    pub fn len(&self) -> usize {
        self.total_len
    }

    /// 是否还没有任何输出行（等价于空序列 sync 之前/之后）。
    pub fn is_empty(&self) -> bool {
        self.total_len == 0
    }

    /// 已提交（已收盘）bar 数。
    pub fn closed_len(&self) -> usize {
        self.committed_closed
    }

    /// 当前是否包含 forming 行。
    pub fn has_forming(&self) -> bool {
        self.total_len > self.committed_closed
    }

    /// 同步到序列：逐根增量追加新 closed，forming 用 committed snapshot 重算。
    ///
    /// 若 `series.epoch()` 与运行时上次同步的 epoch 不同（历史被前插），或 closed
    /// 缩短、committed 最后一根 bar 与序列同下标 bar 不等（尾部改写），则全量
    /// rebuild 并令 `rebuilt = true`。不复制全历史：已提交 closed 不重算。
    pub fn sync(&mut self, series: &Series) -> SyncStats {
        if series.epoch() != self.epoch {
            self.rebuild(series);
            return SyncStats {
                appended_closed: 0,
                forming_recomputed: series.forming().is_some(),
                rebuilt: true,
            };
        }
        let closed = series.closed();
        let closed_len = closed.len();
        let tail_changed = self.committed_closed > 0
            && self.last_committed.as_ref() != closed.get(self.committed_closed - 1);
        if closed_len < self.committed_closed || tail_changed {
            self.rebuild(series);
            return SyncStats {
                appended_closed: 0,
                forming_recomputed: series.forming().is_some(),
                rebuilt: true,
            };
        }

        let mut stats = SyncStats::default();
        // 上一帧的 forming 行只是暂态：先截到 committed closed，再追加新 closed。
        for output in &mut self.outputs {
            output.truncate(self.committed_closed);
        }
        let output_count = self.outputs.len();
        let mut buffer = vec![f64::NAN; output_count];
        if closed_len > self.committed_closed {
            for (offset, bar) in closed[self.committed_closed..closed_len].iter().enumerate() {
                let index = self.committed_closed + offset;
                self.committed_state.step_with_turnover(
                    bar,
                    series.turnover_at(index),
                    &mut buffer,
                );
                for (output, value) in self.outputs.iter_mut().zip(buffer.iter()) {
                    output.push(*value);
                }
                stats.appended_closed += 1;
            }
        }
        self.committed_closed = closed_len;
        self.last_committed = closed.last().copied();
        self.refresh_output_blocks();

        if let Some(forming) = series.forming() {
            let mut working = self.committed_state.snapshot();
            working.step_with_turnover(forming, series.turnover_at(closed_len), &mut buffer);
            for (output, value) in self.outputs.iter_mut().zip(buffer.iter()) {
                output.push(*value);
            }
            stats.forming_recomputed = true;
            self.total_len = closed_len + 1;
        } else {
            self.total_len = closed_len;
        }
        stats
    }

    /// 从空状态开始，对 `0..series.len()` 逐根 step 全量重建（含 forming 行）。
    ///
    /// committed 状态在 closed 末尾的基础上快照重算 forming，不会把 forming 混入 committed。
    pub fn rebuild(&mut self, series: &Series) {
        for output in &mut self.outputs {
            output.clear();
        }
        for blocks in &mut self.output_blocks {
            blocks.clear();
        }
        let output_count = self.outputs.len();
        let mut buffer = vec![f64::NAN; output_count];
        let mut state = self.indicator.create_state();
        let closed = series.closed();
        for (index, bar) in closed.iter().enumerate() {
            state.step_with_turnover(bar, series.turnover_at(index), &mut buffer);
            for (output, value) in self.outputs.iter_mut().zip(buffer.iter()) {
                output.push(*value);
            }
        }
        self.committed_state = state;
        self.committed_closed = closed.len();
        self.last_committed = closed.last().copied();
        self.refresh_output_blocks();

        if let Some(forming) = series.forming() {
            let mut working = self.committed_state.snapshot();
            working.step_with_turnover(forming, series.turnover_at(closed.len()), &mut buffer);
            for (output, value) in self.outputs.iter_mut().zip(buffer.iter()) {
                output.push(*value);
            }
            self.total_len = closed.len() + 1;
        } else {
            self.total_len = closed.len();
        }
        self.epoch = series.epoch();
    }

    /// 补齐每个输出在 committed closed 前缀内的完整块摘要（无新块时为 O(1)）。
    fn refresh_output_blocks(&mut self) {
        for (blocks, output) in self.output_blocks.iter_mut().zip(self.outputs.iter()) {
            blocks.refresh(output, self.committed_closed);
        }
    }

    /// 某输出的整段数组（含 forming 行，缺失为 NaN）；输出下标越界返回 `None`。
    pub fn values(&self, output: usize) -> Option<&[f64]> {
        self.outputs.get(output).map(Vec::as_slice)
    }

    /// 某输出的分块摘要；越界返回 `None`。摘要只覆盖 committed closed 的完整块，
    /// 查询尾部/forming 时调用者必须同时传入完整的 `values` 切片。
    pub fn output_blocks(&self, output: usize) -> Option<&OutputBlocks> {
        self.output_blocks.get(output)
    }

    /// 某输出某 bar 下标的值；越界或非有限（NaN/Inf）返回 `None`。
    pub fn value(&self, output: usize, index: usize) -> Option<f64> {
        let value = *self.outputs.get(output)?.get(index)?;
        value.is_finite().then_some(value)
    }
}
