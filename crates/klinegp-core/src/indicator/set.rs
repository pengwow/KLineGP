//! 指标集合：绑定、可见性、参数替换与整体同步。

use super::IndicatorId;
use super::blocks::OutputBlocks;
use super::extension::IndicatorSpec;
use super::key::IndicatorKey;
use super::runtime::{IndicatorRuntime, SyncStats};
use super::snapshot::IndicatorSnapshot;
use super::trait_def::OutputSpec;
use crate::data::Series;
use crate::input::PaneId;
use crate::layout::YAxisId;
use crate::theme::Color;
use serde::{Deserialize, Serialize};

/// 指标输出线宽覆盖下限（逻辑 px）。
pub const MIN_INDICATOR_LINE_WIDTH: f64 = 0.5;
/// 指标输出线宽覆盖上限（逻辑 px）。
pub const MAX_INDICATOR_LINE_WIDTH: f64 = 8.0;

/// 单个指标输出的样式覆盖；`None` 字段表示沿用指标默认语义。
///
/// `line_width` 仅对 `Line` / `Step`（含 `Band` 自身边界线）生效，合法范围为
/// `[MIN_INDICATOR_LINE_WIDTH, MAX_INDICATOR_LINE_WIDTH]`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndicatorOutputStyle {
    /// 固定颜色覆盖；`None` 表示沿用 `OutputSpec.color` 语义。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    /// 线宽覆盖（0.5..=8.0）；`None` 表示默认线宽，仅对 `Line`/`Step`（含 `Band` 自身边界线）生效。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_width: Option<f64>,
}

impl IndicatorOutputStyle {
    /// 是否为默认覆盖（颜色与线宽均为 `None`）。
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// 校验线宽覆盖是否为有限值且落在允许区间内；未覆盖线宽视为合法。
    pub fn validate(&self) -> bool {
        self.line_width.is_none_or(|width| {
            width.is_finite()
                && (MIN_INDICATOR_LINE_WIDTH..=MAX_INDICATOR_LINE_WIDTH).contains(&width)
        })
    }
}

/// 指标实例的绑定：id、所属 pane、参数键与可选价格轴 id。
#[derive(Clone, Debug, PartialEq)]
pub struct IndicatorBinding {
    /// 指标实例 id。
    pub id: IndicatorId,
    /// 所属 pane。
    pub pane: PaneId,
    /// 指标种类与参数。
    pub key: IndicatorKey,
    /// 绑定的价格轴；`None` 表示所在 pane 的主轴（`y_axes` 第一个）。
    pub y_axis_id: Option<YAxisId>,
}

/// 默认分析指标：MA20/MA60（pane 0）、VOL（pane 1）、MACD（pane 2）、RSI（pane 3）。
pub fn default_analysis_indicators() -> Vec<IndicatorBinding> {
    vec![
        IndicatorBinding {
            id: IndicatorId(0),
            pane: PaneId(0),
            key: IndicatorKey::ma(20),
            y_axis_id: None,
        },
        IndicatorBinding {
            id: IndicatorId(1),
            pane: PaneId(0),
            key: IndicatorKey::ma(60),
            y_axis_id: None,
        },
        IndicatorBinding {
            id: IndicatorId(2),
            pane: PaneId(1),
            key: IndicatorKey::vol(),
            y_axis_id: None,
        },
        IndicatorBinding {
            id: IndicatorId(3),
            pane: PaneId(2),
            key: IndicatorKey::macd(12, 26, 9),
            y_axis_id: None,
        },
        IndicatorBinding {
            id: IndicatorId(4),
            pane: PaneId(3),
            key: IndicatorKey::rsi(&[6, 12, 24]),
            y_axis_id: None,
        },
    ]
}

/// 指标集合中的一项：id/pane、运行时、每输出可见性与样式覆盖。
pub struct IndicatorEntry {
    id: IndicatorId,
    pane: PaneId,
    runtime: IndicatorRuntime,
    /// 绑定的价格轴；`None` 表示 pane 主轴。
    y_axis_id: Option<YAxisId>,
    visible: Vec<bool>,
    output_styles: Vec<IndicatorOutputStyle>,
}

impl IndicatorEntry {
    /// 指标实例 id。
    pub fn id(&self) -> IndicatorId {
        self.id
    }

    /// 所属 pane。
    pub fn pane(&self) -> PaneId {
        self.pane
    }

    /// 绑定的价格轴；`None` 表示 pane 主轴。视图在创建/设置时应把未知 id 归一回 `None`。
    pub fn y_axis_id(&self) -> Option<YAxisId> {
        self.y_axis_id
    }

    /// 当前实例身份（内置键或自定义定义键）。
    pub fn spec(&self) -> &IndicatorSpec {
        self.runtime.spec()
    }

    /// 内置指标键；自定义指标返回 None。
    pub fn builtin_key(&self) -> Option<&IndicatorKey> {
        self.runtime.builtin_key()
    }

    /// 图例使用的显示名。
    pub fn display_name(&self) -> &str {
        self.runtime.display_name()
    }

    /// 输出元数据（顺序即输出下标）。
    pub fn outputs(&self) -> &[OutputSpec] {
        self.runtime.outputs()
    }

    /// 该输出运行时。
    pub fn runtime(&self) -> &IndicatorRuntime {
        &self.runtime
    }

    /// 每输出可见性（长度等于输出数）。
    pub fn visible(&self) -> &[bool] {
        &self.visible
    }

    /// 某输出是否可见；越界返回 false。
    pub fn is_visible(&self, output: usize) -> bool {
        self.visible.get(output).copied().unwrap_or(false)
    }

    /// 某输出的样式覆盖；越界返回 `IndicatorOutputStyle::default()`（未覆盖）。
    pub fn output_style(&self, output: usize) -> IndicatorOutputStyle {
        self.output_styles.get(output).copied().unwrap_or_default()
    }

    /// 某输出整段数组（隐藏也返回）；越界返回 `None`。
    pub fn values(&self, output: usize) -> Option<&[f64]> {
        self.runtime.values(output)
    }

    /// 某输出的分块摘要（只覆盖 committed closed 的完整块）；越界返回 `None`。
    pub fn output_blocks(&self, output: usize) -> Option<&OutputBlocks> {
        self.runtime.output_blocks(output)
    }
}

/// 图表持有的指标集合（view 持有；core 可测）。
pub struct IndicatorSet {
    entries: Vec<IndicatorEntry>,
    revision: u64,
}

impl Default for IndicatorSet {
    fn default() -> Self {
        Self::new()
    }
}

impl IndicatorSet {
    /// 空集合，revision 为 0。
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            revision: 0,
        }
    }

    /// 逐 binding 尝试 add_with_axis；无效 key 或重复 id 跳过（不 panic）。
    pub fn from_bindings(bindings: &[IndicatorBinding]) -> Self {
        let mut set = Self::new();
        for binding in bindings {
            set.add_with_axis(
                binding.id,
                binding.pane,
                binding.key.clone(),
                binding.y_axis_id,
            );
        }
        set
    }

    /// 添加绑定到所在 pane 主轴的指标实例。key 必须有效；重复 id 返回 false。
    /// 成功时输出全可见并 bump revision。
    pub fn add(&mut self, id: IndicatorId, pane: PaneId, key: IndicatorKey) -> bool {
        self.add_with_axis(id, pane, key, None)
    }

    /// 添加指标实例并记录价格轴绑定（`None` 为主轴；未知 id 的解释留给布局/视图解析）。
    pub fn add_with_axis(
        &mut self,
        id: IndicatorId,
        pane: PaneId,
        key: IndicatorKey,
        y_axis_id: Option<YAxisId>,
    ) -> bool {
        if self.entries.iter().any(|entry| entry.id == id) {
            return false;
        }
        let Some(runtime) = IndicatorRuntime::from_key(&key) else {
            return false;
        };
        self.add_runtime_with_axis(id, pane, runtime, y_axis_id)
    }

    /// 添加已经构建好的指标运行时（内置或宿主注册的自定义指标），保留指标自带的
    /// 身份/显示名与输出元数据；重复 id 返回 false。
    pub fn add_runtime_with_axis(
        &mut self,
        id: IndicatorId,
        pane: PaneId,
        runtime: IndicatorRuntime,
        y_axis_id: Option<YAxisId>,
    ) -> bool {
        if self.entries.iter().any(|entry| entry.id == id) {
            return false;
        }
        let output_len = runtime.outputs().len();
        let visible = vec![true; output_len];
        let output_styles = vec![IndicatorOutputStyle::default(); output_len];
        self.entries.push(IndicatorEntry {
            id,
            pane,
            runtime,
            y_axis_id,
            visible,
            output_styles,
        });
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// 改变指标的轴绑定；`None` 表示 pane 主轴。未知 id 或值相同返回 false。
    pub fn set_axis(&mut self, id: IndicatorId, y_axis_id: Option<YAxisId>) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return false;
        };
        if entry.y_axis_id == y_axis_id {
            return false;
        }
        entry.y_axis_id = y_axis_id;
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// 指标条目数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否没有指标。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 结构、可见性或参数变化时递增的 revision。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 全部条目（按 add 顺序）。
    pub fn entries(&self) -> &[IndicatorEntry] {
        &self.entries
    }

    /// 按 `entries` 顺序导出全部指标实例的配置快照（不含运行时数据）。
    pub fn snapshots(&self) -> Vec<IndicatorSnapshot> {
        self.entries
            .iter()
            .map(IndicatorSnapshot::from_entry)
            .collect()
    }

    /// 按 id 查条目。
    pub fn entry(&self, id: IndicatorId) -> Option<&IndicatorEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    /// 按 id 查当前实例身份。
    pub fn spec(&self, id: IndicatorId) -> Option<&IndicatorSpec> {
        self.entry(id).map(IndicatorEntry::spec)
    }

    /// 按 id 查内置指标键；未知 id 或自定义实例返回 None。
    pub fn builtin_key(&self, id: IndicatorId) -> Option<&IndicatorKey> {
        self.entry(id).and_then(IndicatorEntry::builtin_key)
    }

    /// 某实例某输出是否可见；未知 id 或越界返回 false。
    pub fn is_visible(&self, id: IndicatorId, output: usize) -> bool {
        self.entry(id).is_some_and(|entry| entry.is_visible(output))
    }

    /// 切换单输出可见性；不重建/不重算 runtime。返回是否有变化。
    pub fn set_visible(&mut self, id: IndicatorId, output: usize, visible: bool) -> bool {
        let changed = match self.entries.iter_mut().find(|entry| entry.id == id) {
            Some(entry) => match entry.visible.get_mut(output) {
                Some(slot) if *slot != visible => {
                    *slot = visible;
                    true
                }
                _ => false,
            },
            None => false,
        };
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    /// 设置某输出的样式覆盖；未知 id、输出越界或线宽未通过校验时返回 false 且不修改状态。
    /// `default()`（全 `None`）等价清除；与当前样式相同返回 `false`。仅在真实写入时 bump revision。
    pub fn set_output_style(
        &mut self,
        id: IndicatorId,
        output: usize,
        style: IndicatorOutputStyle,
    ) -> bool {
        if !style.validate() {
            return false;
        }
        let changed = match self.entries.iter_mut().find(|entry| entry.id == id) {
            Some(entry) => match entry.output_styles.get_mut(output) {
                Some(slot) if *slot != style => {
                    *slot = style;
                    true
                }
                _ => false,
            },
            None => false,
        };
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    /// 清除某输出的样式覆盖（恢复默认）；委托 [`Self::set_output_style`]，返回是否有变化。
    pub fn clear_output_style(&mut self, id: IndicatorId, output: usize) -> bool {
        self.set_output_style(id, output, IndicatorOutputStyle::default())
    }

    /// 参数变更：validate 新 key；新建运行时（清空状态、下次 sync 全量重建），
    /// 保留原可见性（长度对齐默认 true）；bump revision。相同 key 返回 false，非法 key 不变。
    /// 输出样式覆盖同 `replace_runtime`：输出数不变时保留、变化时重置。
    pub fn set_key(&mut self, id: IndicatorId, key: IndicatorKey) -> bool {
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            return false;
        };
        if self.entries[index].runtime.spec() == &IndicatorSpec::Builtin(key.clone()) {
            return false;
        }
        let Some(runtime) = IndicatorRuntime::from_key(&key) else {
            return false;
        };
        self.replace_runtime_at(index, runtime)
    }

    /// 以新的运行时替换已有实例的计算状态，保留 pane、轴绑定与原输出可见性；
    /// 输出数量不变时保留输出样式覆盖，输出数量变化时重置为默认样式；
    /// 新运行时与旧实例身份相同，或 id 不存在时返回 false。
    pub fn replace_runtime(&mut self, id: IndicatorId, runtime: IndicatorRuntime) -> bool {
        let index = self.entries.iter().position(|entry| entry.id == id);
        match index {
            Some(index) => self.replace_runtime_at(index, runtime),
            None => false,
        }
    }

    fn replace_runtime_at(&mut self, index: usize, runtime: IndicatorRuntime) -> bool {
        if self.entries[index].runtime.spec() == runtime.spec() {
            return false;
        }
        let entry = &mut self.entries[index];
        let new_output_len = runtime.outputs().len();
        let mut visible = vec![true; new_output_len];
        for (slot, old) in visible.iter_mut().zip(entry.visible.iter()) {
            *slot = *old;
        }
        // 样式不做 visible 那样的前缀保留：输出数量变化时不同位置语义已变（如 MA 换成 MACD），
        // 避免把旧下标的颜色/线宽错配到新语义输出上；仅参数调整导致输出数不变时保留。
        let output_styles = if new_output_len == entry.output_styles.len() {
            std::mem::take(&mut entry.output_styles)
        } else {
            vec![IndicatorOutputStyle::default(); new_output_len]
        };
        entry.runtime = runtime;
        entry.visible = visible;
        entry.output_styles = output_styles;
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// 删除一个指标实例；未知 id 返回 false 且不改变其他条目。
    ///
    /// 删除成功时从条目顺序中移除并 bump revision。布局中的 pane 引用和
    /// 参数弹窗由 View 负责同步清理。
    pub fn remove(&mut self, id: IndicatorId) -> bool {
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            return false;
        };
        self.entries.remove(index);
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// 全部 runtime 与 series 同步并汇总 SyncStats（appended_closed/rebuilt 求和，forming 取或）。
    pub fn sync_all(&mut self, series: &Series) -> SyncStats {
        let mut total = SyncStats::default();
        for entry in &mut self.entries {
            let stats = entry.runtime.sync(series);
            total.appended_closed += stats.appended_closed;
            total.forming_recomputed |= stats.forming_recomputed;
            total.rebuilt |= stats.rebuilt;
        }
        total
    }

    /// 对全部 runtime 从 0 重建（保留 key/visibility/pane）；用于 set_data。
    pub fn rebuild_all(&mut self, series: &Series) {
        for entry in &mut self.entries {
            entry.runtime.rebuild(series);
        }
    }
}
