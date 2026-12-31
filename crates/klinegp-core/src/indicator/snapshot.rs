//! 指标实例配置快照：用于跨视图同步、持久化或外部宿主读取当前指标配置。
//!
//! 快照只携带身份（内置键 / 自定义定义键 + 参数）、pane/轴绑定以及每输出的可见性与样式覆盖，
//! 不携带计算运行时；参数合法性在重新构建指标时由内置规则或注册表/目录校验。
//!
//! 注意：
//! - `params` 需为有限值：正常内置校验与注册表/目录构建产物的参数必有限；若绕过校验手工构造
//!   含 NaN/Inf 的参数，JSON 序列化会变成 `null`，导致后续反序列化失败。
//! - 反序列化只还原数据，不自动做参数范围或线宽范围校验；重新构建指标（内置 `validate` 或
//!   注册表/目录构建）或应用样式（[`super::set::IndicatorSet::set_output_style`]）时由各入口统一校验。

use serde::{Deserialize, Serialize};

use super::extension::{CustomIndicatorKey, IndicatorDefId, IndicatorSpec};
use super::key::{IndicatorKey, IndicatorKind};
use super::set::{IndicatorEntry, IndicatorOutputStyle};
use crate::input::PaneId;
use crate::layout::YAxisId;

/// serde 缺省可见性：bool 的 `Default` 是 `false`，而新增指标输出默认可见，必须显式默认为 `true`。
fn default_visible() -> bool {
    true
}

/// 单个输出的配置快照；默认样式不写入 JSON 的 `style` 字段以保持精简。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndicatorOutputSnapshot {
    /// 该输出是否可见；缺省为 `true`。
    #[serde(default = "default_visible")]
    pub visible: bool,
    /// 非默认样式覆盖；`None`（默认）序列化时省略。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<IndicatorOutputStyle>,
}

impl Default for IndicatorOutputSnapshot {
    /// 与字段 serde 缺省一致：默认可见、无样式覆盖。
    fn default() -> Self {
        Self {
            visible: true,
            style: None,
        }
    }
}

impl IndicatorOutputSnapshot {
    /// 从指标条目的指定输出提取快照；默认样式归一为 `None`。
    pub fn from_entry_output(entry: &IndicatorEntry, index: usize) -> Self {
        let style = entry.output_style(index);
        Self {
            visible: entry.is_visible(index),
            style: if style.is_default() {
                None
            } else {
                Some(style)
            },
        }
    }
}

/// 指标实例身份的可序列化表示：内置种类 + 参数数组，或自定义定义 id + 参数数组。
///
/// `params` 应为有限值：正常内置校验与注册表/目录构建产物保证有限；若手工塞入 NaN/Inf，
/// JSON 会将其序列化为 `null` 而在反序列化时报错。参数范围校验留给重新构建指标时执行。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum IndicatorSnapshotSpec {
    /// 内置指标：种类与同序参数列表。
    Builtin {
        /// 内置指标种类。
        kind: IndicatorKind,
        /// 公式参数列表（顺序同定义，须为有限值）。
        params: Vec<f64>,
    },
    /// 自定义指标：定义 id 与同序参数列表。
    Custom {
        /// 宿主注册的自定义指标定义 id。
        definition: IndicatorDefId,
        /// 传给定义工厂的参数列表（须为有限值）。
        params: Vec<f64>,
    },
}

impl IndicatorSnapshotSpec {
    /// 从运行时 `IndicatorSpec` 提取可序列化快照表示。
    pub fn from_indicator_spec(spec: &IndicatorSpec) -> Self {
        match spec {
            IndicatorSpec::Builtin(key) => Self::Builtin {
                kind: key.kind,
                params: key.params.as_slice().to_vec(),
            },
            IndicatorSpec::Custom(key) => Self::Custom {
                definition: key.definition.clone(),
                params: key.params.as_slice().to_vec(),
            },
        }
    }

    /// 还原为 `IndicatorSpec`；参数合法性在构建指标时由内置规则或注册表/目录校验。
    pub fn to_indicator_spec(&self) -> IndicatorSpec {
        match self {
            Self::Builtin { kind, params } => {
                IndicatorSpec::Builtin(IndicatorKey::new(*kind, params.iter().copied()))
            }
            Self::Custom { definition, params } => IndicatorSpec::Custom(CustomIndicatorKey::new(
                definition.clone(),
                params.iter().copied(),
            )),
        }
    }

    /// 内置指标键；自定义指标返回 `None`。参数是否合法由后续构建指标时校验。
    pub fn builtin_key(&self) -> Option<IndicatorKey> {
        match self {
            Self::Builtin { kind, params } => {
                Some(IndicatorKey::new(*kind, params.iter().copied()))
            }
            Self::Custom { .. } => None,
        }
    }
}

impl From<&IndicatorSpec> for IndicatorSnapshotSpec {
    fn from(spec: &IndicatorSpec) -> Self {
        Self::from_indicator_spec(spec)
    }
}

/// 指标实例的配置快照（不含运行时计算数据）。
///
/// 反序列化得到的快照不自动做参数范围或线宽范围校验（例如超界 `line_width` 仍可反序列化，
/// 但写回时会被 [`super::set::IndicatorSet::set_output_style`] 拒绝）；应用快照时由指标构建入口
/// 与样式设置入口分别校验。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndicatorSnapshot {
    /// 指标身份与参数。
    pub spec: IndicatorSnapshotSpec,
    /// 所属 pane。
    pub pane: PaneId,
    /// 绑定的价格轴；`None` 表示所在 pane 主轴。
    #[serde(default)]
    pub y_axis_id: Option<YAxisId>,
    /// 按输出下标排列的可见性与样式覆盖；缺失时默认为空（读取按越界语义降级）。
    #[serde(default)]
    pub outputs: Vec<IndicatorOutputSnapshot>,
}

impl IndicatorSnapshot {
    /// 从指标条目构造快照，保留 pane/轴绑定与每个输出的可见性、非默认样式覆盖。
    pub fn from_entry(entry: &IndicatorEntry) -> Self {
        Self {
            spec: IndicatorSnapshotSpec::from_indicator_spec(entry.spec()),
            pane: entry.pane(),
            y_axis_id: entry.y_axis_id(),
            outputs: (0..entry.outputs().len())
                .map(|index| IndicatorOutputSnapshot::from_entry_output(entry, index))
                .collect(),
        }
    }

    /// 快照记录的输出条数。
    pub fn outputs_len(&self) -> usize {
        self.outputs.len()
    }

    /// 第 `index` 个输出是否可见；越界返回 `false`（与 `IndicatorEntry` 一致）。
    pub fn is_visible(&self, index: usize) -> bool {
        self.outputs.get(index).is_some_and(|output| output.visible)
    }

    /// 第 `index` 个输出的样式覆盖；未覆盖或越界返回 `IndicatorOutputStyle::default()`。
    pub fn output_style(&self, index: usize) -> IndicatorOutputStyle {
        self.outputs
            .get(index)
            .and_then(|output| output.style)
            .unwrap_or_default()
    }
}

impl From<&IndicatorEntry> for IndicatorSnapshot {
    fn from(entry: &IndicatorEntry) -> Self {
        Self::from_entry(entry)
    }
}
