//! 工作区快照（workspace_store v2）：捕获、严格 JSON 编解码与原子恢复。
//!
//! 工作区只保存 Overlay、指标配置、pane 布局/价格轴、主图形态、展示选项与主题覆盖；
//! 不保存行情数据、视口、选择/工具/悬停、语言、快捷键、SymbolMeta 或窗口结构。
//! 语义校验（参数、运行时输出、自定义指标解析）在恢复入口按需执行；本模块的格式校验
//! 同时用于写出与读入，任何失败都不产生部分结果。
//! 格式 v2 的顶层 `time_zone` 保存图表时区（固定偏移或 IANA 标识），`display` 不再含
//! `timezone_minutes`；读取仍兼容 v1（其 `display.timezone_minutes` 映射为固定偏移时区）。

use std::fmt;

use gpui::Context;
use klinegp_core::{
    AxisRange, ChartStyle, ChartTimeZone, DisplayOptions, IndicatorDefId, IndicatorId,
    IndicatorRuntime, IndicatorSnapshot, MAX_PRICE_PRECISION, Overlay, OverlayError, OverlayId,
    PaneId, PaneKind, PriceScaleMode, ThemeOverrides, TimeZoneOffset, YAxis, YAxisId,
};
use serde::{Deserialize, Serialize};

use crate::view::KLineChartView;

/// 工作区 JSON 文档的当前格式版本。
pub const WORKSPACE_FORMAT_VERSION: u32 = 2;
/// 仍可读取的旧版工作区格式版本（`display.timezone_minutes` 映射为固定时区）。
const LEGACY_WORKSPACE_FORMAT_VERSION: u32 = 1;
/// 工作区嵌套 Overlay 文档的当前格式版本（写出时归一为 v2）。
pub const WORKSPACE_OVERLAY_FORMAT_VERSION: u32 = 2;

/// 恢复策略：Strict 拒绝任何不一致；SkipUnknown 仅跳过未注册的自定义指标定义。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RestoreStrategy {
    /// 全部校验必须通过，否则零副作用失败。
    #[default]
    Strict,
    /// 仅跳过未注册的自定义指标；其他错误仍拒绝且零副作用。
    SkipUnknown,
}

/// 工作区恢复选项。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RestoreOptions {
    /// 恢复策略。
    pub strategy: RestoreStrategy,
}

/// SkipUnknown 跳过的指标记录（`index` 为 `indicators` 数组的 0 基下标）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedIndicator {
    /// 跳过的指标在 `indicators` 数组中的 0 基下标。
    pub index: usize,
    /// 被跳过的指标实例 id。
    pub id: IndicatorId,
    /// 未注册的自定义定义 id；理论上仅自定义指标可跳过。
    pub definition: Option<IndicatorDefId>,
    /// 跳过原因（面向宿主诊断）。
    pub reason: String,
}

/// 恢复报告。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestoreReport {
    /// 被 SkipUnknown 跳过的指标。
    pub skipped_indicators: Vec<SkippedIndicator>,
}

/// 工作区内的 Overlay 文档（版本化信封）。
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceOverlays {
    /// 嵌套 Overlay 格式版本；读取接受 1..=2，写出归一为 2。
    pub version: u32,
    /// 按绘制顺序保存的 Overlay。
    pub overlays: Vec<Overlay>,
}

/// 工作区内的指标实例（`id` 用于 pane 绑定与稳定恢复）。
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceIndicator {
    /// 指标实例 id。
    pub id: IndicatorId,
    /// 指标配置快照（不含运行时数据）。
    pub snapshot: IndicatorSnapshot,
}

/// 工作区内的 pane 配置；不包含 `Pane.indicators`（恢复时按指标顺序重建）。
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspacePane {
    /// pane 标识。
    pub pane: PaneId,
    /// pane 语义类型。
    pub kind: PaneKind,
    /// 高度权重（有限且 > 0）。
    pub height_ratio: f64,
    /// 全部价格轴；非空时第一个必须是 `YAxisId::PRIMARY`。
    pub y_axes: Vec<YAxis>,
}

/// 工作区保存的图表时区标识（不含自定义 resolver）。
#[derive(Clone, Debug, PartialEq)]
pub enum WorkspaceTimeZone {
    /// 固定分钟偏移（东为正）。
    Fixed(TimeZoneOffset),
    /// IANA 时区标识（如 `Asia/Shanghai`）；需要 `iana-timezone` feature 才能恢复。
    Iana(String),
}

/// 工作区 JSON 文档（v2）。
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceEnvelope {
    /// 文档格式版本；当前为 [`WORKSPACE_FORMAT_VERSION`]。
    pub version: u32,
    /// Overlay 文档。
    pub overlays: WorkspaceOverlays,
    /// 指标实例（按 `IndicatorSet` 条目顺序）。
    pub indicators: Vec<WorkspaceIndicator>,
    /// pane 配置（按布局顺序）。
    pub panes: Vec<WorkspacePane>,
    /// 主图显示形态。
    pub chart_style: ChartStyle,
    /// 展示格式选项。
    pub display: DisplayOptions,
    /// 图表时区（固定偏移或 IANA 标识）。
    pub time_zone: WorkspaceTimeZone,
    /// 主题局部覆盖层。
    pub theme_overrides: ThemeOverrides,
}

/// 工作区编解码与恢复错误。
#[derive(Debug)]
pub enum WorkspaceError {
    /// JSON 解析或序列化失败（含未知字段与缺失字段）。
    Json(serde_json::Error),
    /// 工作区版本不受支持。
    UnsupportedVersion {
        /// 文档中的版本。
        found: u32,
        /// 当前支持的版本。
        expected: u32,
    },
    /// 嵌套 Overlay 文档版本不受支持。
    UnsupportedOverlayVersion {
        /// 嵌套文档中的版本。
        found: u32,
        /// 当前写出版本。
        expected: u32,
    },
    /// 第 `index` 个 Overlay 无效。
    InvalidOverlay {
        /// overlays 数组 0 基下标。
        index: usize,
        /// core 校验错误。
        source: OverlayError,
    },
    /// overlays 中存在重复 OverlayId。
    DuplicateOverlayId {
        /// 重复出现时的 0 基下标。
        index: usize,
        /// 重复的标识。
        id: OverlayId,
    },
    /// indicators 中存在重复指标 id。
    DuplicateIndicatorId {
        /// 重复出现时的 0 基下标。
        index: usize,
        /// 重复的标识。
        id: IndicatorId,
    },
    /// panes 中存在重复的 pane id。
    DuplicatePaneId {
        /// 重复出现时的 0 基下标。
        index: usize,
        /// 重复的 pane id。
        pane: PaneId,
    },
    /// 指标引用了不存在的 pane。
    UnknownPane {
        /// 指标在 indicators 中的 0 基下标。
        indicator: usize,
        /// 引用的 pane id。
        pane: PaneId,
    },
    /// 指标 pane 引用了不存在的指标 id。
    UnknownIndicatorInPane {
        /// pane 在 panes 中的 0 基下标。
        pane: usize,
        /// pane id。
        pane_id: PaneId,
        /// 不存在的指标 id。
        indicator: IndicatorId,
    },
    /// pane 数量/顺序/id/类型与当前布局不匹配（恢复时）。
    PaneMismatch {
        /// 诊断说明。
        reason: String,
    },
    /// pane 高度比例非法。
    InvalidHeightRatio {
        /// pane 在 panes 中的 0 基下标。
        index: usize,
        /// 非法的比例值。
        value: f64,
    },
    /// 价格轴配置非法（重复 id、主轴、固定范围等）。
    InvalidYAxis {
        /// pane 在 panes 中的 0 基下标。
        pane: usize,
        /// 轴在 y_axes 中的 0 基下标（pane 级错误为 0）。
        axis: usize,
        /// 诊断说明。
        reason: String,
    },
    /// 指标绑定了不存在的价格轴。
    MissingYAxis {
        /// 指标在 indicators 中的 0 基下标。
        indicator: usize,
        /// 所属 pane。
        pane: PaneId,
        /// 缺失的轴 id。
        axis: YAxisId,
    },
    /// 展示选项非法。
    InvalidDisplay {
        /// 字段名。
        field: &'static str,
        /// 诊断说明。
        reason: String,
    },
    /// 时区不可用或不可序列化（自定义 resolver、无 feature 的 IANA、空标识等）。
    UnsupportedTimeZone {
        /// 诊断说明。
        reason: String,
    },
    /// 指标配置非法（参数、输出或样式）。
    InvalidIndicator {
        /// 指标在 indicators 中的 0 基下标。
        index: usize,
        /// 指标 id。
        id: IndicatorId,
        /// 诊断说明。
        reason: String,
    },
    /// 未注册的自定义指标定义（恢复时）。
    UnknownIndicator {
        /// 指标在 indicators 中的 0 基下标。
        index: usize,
        /// 指标 id。
        id: IndicatorId,
        /// 自定义定义 id。
        definition: Option<IndicatorDefId>,
        /// 诊断说明。
        reason: String,
    },
    /// SkipUnknown 跳过的未知指标仍被 pane 引用（恢复时）。
    SkippedIndicatorInUse {
        /// 指标在 indicators 中的 0 基下标。
        index: usize,
        /// 指标 id。
        id: IndicatorId,
        /// 引用它的 pane。
        pane: PaneId,
    },
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "workspace JSON error: {error}"),
            Self::UnsupportedVersion { found, expected } => {
                write!(
                    f,
                    "unsupported workspace version {found}; expected {expected}"
                )
            }
            Self::UnsupportedOverlayVersion { found, expected } => {
                write!(
                    f,
                    "unsupported nested overlay version {found}; expected {expected}"
                )
            }
            Self::InvalidOverlay { index, source } => {
                write!(f, "invalid overlay at index {index}: {source}")
            }
            Self::DuplicateOverlayId { index, id } => {
                write!(f, "duplicate overlay id {} at index {index}", id.0)
            }
            Self::DuplicateIndicatorId { index, id } => {
                write!(f, "duplicate indicator id {} at index {index}", id.0)
            }
            Self::DuplicatePaneId { index, pane } => {
                write!(f, "duplicate pane id {} at index {index}", pane.0)
            }
            Self::UnknownPane { indicator, pane } => {
                write!(
                    f,
                    "indicator at index {indicator} references unknown pane {}",
                    pane.0
                )
            }
            Self::UnknownIndicatorInPane {
                pane,
                pane_id,
                indicator,
            } => {
                write!(
                    f,
                    "pane at index {pane} (id {}) references unknown indicator {}",
                    pane_id.0, indicator.0
                )
            }
            Self::PaneMismatch { reason } => write!(f, "workspace pane mismatch: {reason}"),
            Self::InvalidHeightRatio { index, value } => {
                write!(f, "invalid pane height ratio {value} at index {index}")
            }
            Self::InvalidYAxis { pane, axis, reason } => {
                write!(f, "invalid y axis at pane {pane} axis {axis}: {reason}")
            }
            Self::MissingYAxis {
                indicator,
                pane,
                axis,
            } => {
                write!(
                    f,
                    "indicator at index {indicator} references missing y axis {} in pane {}",
                    axis.0, pane.0
                )
            }
            Self::InvalidDisplay { field, reason } => {
                write!(f, "invalid display option {field}: {reason}")
            }
            Self::UnsupportedTimeZone { reason } => {
                write!(f, "unsupported workspace time zone: {reason}")
            }
            Self::InvalidIndicator { index, id, reason } => {
                write!(f, "invalid indicator {} at index {index}: {reason}", id.0)
            }
            Self::UnknownIndicator {
                index,
                id,
                definition,
                reason,
            } => match definition {
                Some(definition) => write!(
                    f,
                    "unknown custom indicator {} ({}) at index {index}: {reason}",
                    id.0,
                    definition.as_str()
                ),
                None => write!(f, "unknown indicator {} at index {index}: {reason}", id.0),
            },
            Self::SkippedIndicatorInUse { index, id, pane } => {
                write!(
                    f,
                    "skipped unknown indicator {} at index {index} is still referenced by pane {}",
                    id.0, pane.0
                )
            }
        }
    }
}

impl std::error::Error for WorkspaceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::InvalidOverlay { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for WorkspaceError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

// ---- 私有 wire 类型：完整列出字段并拒绝未知字段 ----

/// 仅用于读取 `version` 的探针；允许未知字段，随后按版本分派到 v1/v2 wire。
#[derive(Deserialize)]
struct VersionProbe {
    version: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceEnvelopeWireV2 {
    version: u32,
    overlays: WorkspaceOverlaysWire,
    indicators: Vec<WorkspaceIndicatorWire>,
    panes: Vec<WorkspacePaneWire>,
    chart_style: ChartStyle,
    display: WorkspaceDisplayWireV2,
    time_zone: WorkspaceTimeZoneWire,
    theme_overrides: ThemeOverrides,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceEnvelopeWireV1 {
    version: u32,
    overlays: WorkspaceOverlaysWire,
    indicators: Vec<WorkspaceIndicatorWire>,
    panes: Vec<WorkspacePaneWire>,
    chart_style: ChartStyle,
    display: WorkspaceDisplayWireV1,
    theme_overrides: ThemeOverrides,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceOverlaysWire {
    version: u32,
    overlays: Vec<Overlay>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceIndicatorWire {
    id: u32,
    snapshot: IndicatorSnapshot,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspacePaneWire {
    pane: PaneId,
    kind: WorkspaceKindWire,
    height_ratio: f64,
    y_axes: Vec<YAxis>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum WorkspaceKindWire {
    Main,
    Volume,
    Indicator { id: u32 },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum WorkspaceTimeZoneWire {
    Fixed { offset_minutes: i64 },
    Iana { identifier: String },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceDisplayWireV2 {
    price_precision: Option<i64>,
    volume_precision: Option<i64>,
    group_thousands: bool,
    trim_trailing_zeros: bool,
    show_timezone_suffix: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkspaceDisplayWireV1 {
    price_precision: Option<i64>,
    volume_precision: Option<i64>,
    group_thousands: bool,
    trim_trailing_zeros: bool,
    timezone_minutes: i32,
    show_timezone_suffix: bool,
}

impl From<PaneKind> for WorkspaceKindWire {
    fn from(kind: PaneKind) -> Self {
        match kind {
            PaneKind::Main => Self::Main,
            PaneKind::Volume => Self::Volume,
            PaneKind::Indicator(id) => Self::Indicator { id: id.0 },
        }
    }
}

impl From<WorkspaceKindWire> for PaneKind {
    fn from(kind: WorkspaceKindWire) -> Self {
        match kind {
            WorkspaceKindWire::Main => Self::Main,
            WorkspaceKindWire::Volume => Self::Volume,
            WorkspaceKindWire::Indicator { id } => Self::Indicator(IndicatorId(id)),
        }
    }
}

fn display_precision(
    value: Option<i64>,
    field: &'static str,
) -> Result<Option<u8>, WorkspaceError> {
    match value {
        None => Ok(None),
        Some(value) if (0..=MAX_PRICE_PRECISION as i64).contains(&value) => Ok(Some(value as u8)),
        Some(_) => Err(WorkspaceError::InvalidDisplay {
            field,
            reason: format!("precision must be within 0..={MAX_PRICE_PRECISION}"),
        }),
    }
}

impl From<DisplayOptions> for WorkspaceDisplayWireV2 {
    fn from(options: DisplayOptions) -> Self {
        Self {
            price_precision: options.price_precision.map(i64::from),
            volume_precision: options.volume_precision.map(i64::from),
            group_thousands: options.group_thousands,
            trim_trailing_zeros: options.trim_trailing_zeros,
            show_timezone_suffix: options.show_timezone_suffix,
        }
    }
}

impl WorkspaceDisplayWireV2 {
    fn into_display(self) -> Result<DisplayOptions, WorkspaceError> {
        let price_precision = display_precision(self.price_precision, "price_precision")?;
        let volume_precision = display_precision(self.volume_precision, "volume_precision")?;
        Ok(DisplayOptions {
            price_precision,
            volume_precision,
            group_thousands: self.group_thousands,
            trim_trailing_zeros: self.trim_trailing_zeros,
            show_timezone_suffix: self.show_timezone_suffix,
        })
    }
}

impl WorkspaceDisplayWireV1 {
    fn into_display_and_time_zone(
        self,
    ) -> Result<(DisplayOptions, WorkspaceTimeZone), WorkspaceError> {
        let price_precision = display_precision(self.price_precision, "price_precision")?;
        let volume_precision = display_precision(self.volume_precision, "volume_precision")?;
        let timezone = TimeZoneOffset::new(self.timezone_minutes).ok_or_else(|| {
            WorkspaceError::InvalidDisplay {
                field: "timezone_minutes",
                reason: "timezone offset must be within -840..=840 minutes".to_owned(),
            }
        })?;
        Ok((
            DisplayOptions {
                price_precision,
                volume_precision,
                group_thousands: self.group_thousands,
                trim_trailing_zeros: self.trim_trailing_zeros,
                show_timezone_suffix: self.show_timezone_suffix,
            },
            WorkspaceTimeZone::Fixed(timezone),
        ))
    }
}

impl TryFrom<WorkspaceTimeZoneWire> for WorkspaceTimeZone {
    type Error = WorkspaceError;

    fn try_from(wire: WorkspaceTimeZoneWire) -> Result<Self, Self::Error> {
        match wire {
            WorkspaceTimeZoneWire::Fixed { offset_minutes } => {
                let offset = i32::try_from(offset_minutes)
                    .ok()
                    .and_then(TimeZoneOffset::new)
                    .ok_or_else(|| WorkspaceError::InvalidDisplay {
                        field: "time_zone.offset_minutes",
                        reason: "timezone offset must be within -840..=840 minutes".to_owned(),
                    })?;
                Ok(Self::Fixed(offset))
            }
            WorkspaceTimeZoneWire::Iana { identifier } => Ok(Self::Iana(identifier)),
        }
    }
}

impl From<&WorkspaceTimeZone> for WorkspaceTimeZoneWire {
    fn from(zone: &WorkspaceTimeZone) -> Self {
        match zone {
            WorkspaceTimeZone::Fixed(offset) => Self::Fixed {
                offset_minutes: i64::from(offset.minutes()),
            },
            WorkspaceTimeZone::Iana(identifier) => Self::Iana {
                identifier: identifier.clone(),
            },
        }
    }
}

/// 把工作区时区标识解析为可应用到 View 的 [`ChartTimeZone`]。
///
/// 固定偏移总是可用；开启 `iana-timezone` feature 时 IANA 标识经 jiff 校验并构造，
/// 未知标识与空标识返回错误；未启用该 feature 时 IANA 标识返回显式错误，不静默
/// 降级为 UTC。
pub(crate) fn chart_time_zone_from_workspace(
    zone: &WorkspaceTimeZone,
) -> Result<ChartTimeZone, WorkspaceError> {
    match zone {
        WorkspaceTimeZone::Fixed(offset) => Ok(ChartTimeZone::fixed(*offset)),
        WorkspaceTimeZone::Iana(identifier) => {
            if identifier.is_empty() {
                return Err(WorkspaceError::UnsupportedTimeZone {
                    reason: "time zone identifier must be non-empty".to_owned(),
                });
            }
            #[cfg(feature = "iana-timezone")]
            {
                ChartTimeZone::iana(identifier).map_err(|err| WorkspaceError::UnsupportedTimeZone {
                    reason: err.to_string(),
                })
            }
            #[cfg(not(feature = "iana-timezone"))]
            {
                Err(WorkspaceError::UnsupportedTimeZone {
                    reason: "IANA time zones require the `iana-timezone` feature".to_owned(),
                })
            }
        }
    }
}

impl From<&WorkspaceEnvelope> for WorkspaceEnvelopeWireV2 {
    fn from(envelope: &WorkspaceEnvelope) -> Self {
        Self {
            version: envelope.version,
            overlays: WorkspaceOverlaysWire {
                version: WORKSPACE_OVERLAY_FORMAT_VERSION,
                overlays: envelope.overlays.overlays.clone(),
            },
            indicators: envelope
                .indicators
                .iter()
                .map(|indicator| WorkspaceIndicatorWire {
                    id: indicator.id.0,
                    snapshot: indicator.snapshot.clone(),
                })
                .collect(),
            panes: envelope
                .panes
                .iter()
                .map(|pane| WorkspacePaneWire {
                    pane: pane.pane,
                    kind: pane.kind.into(),
                    height_ratio: pane.height_ratio,
                    y_axes: pane.y_axes.clone(),
                })
                .collect(),
            chart_style: envelope.chart_style,
            display: WorkspaceDisplayWireV2::from(envelope.display),
            time_zone: (&envelope.time_zone).into(),
            theme_overrides: envelope.theme_overrides,
        }
    }
}

impl TryFrom<WorkspaceEnvelopeWireV2> for WorkspaceEnvelope {
    type Error = WorkspaceError;

    fn try_from(wire: WorkspaceEnvelopeWireV2) -> Result<Self, Self::Error> {
        if wire.version != WORKSPACE_FORMAT_VERSION {
            return Err(WorkspaceError::UnsupportedVersion {
                found: wire.version,
                expected: WORKSPACE_FORMAT_VERSION,
            });
        }
        if !(1..=WORKSPACE_OVERLAY_FORMAT_VERSION).contains(&wire.overlays.version) {
            return Err(WorkspaceError::UnsupportedOverlayVersion {
                found: wire.overlays.version,
                expected: WORKSPACE_OVERLAY_FORMAT_VERSION,
            });
        }
        let envelope = Self {
            version: WORKSPACE_FORMAT_VERSION,
            overlays: WorkspaceOverlays {
                version: WORKSPACE_OVERLAY_FORMAT_VERSION,
                overlays: wire.overlays.overlays,
            },
            indicators: wire
                .indicators
                .into_iter()
                .map(|indicator| WorkspaceIndicator {
                    id: IndicatorId(indicator.id),
                    snapshot: indicator.snapshot,
                })
                .collect(),
            panes: wire
                .panes
                .into_iter()
                .map(|pane| WorkspacePane {
                    pane: pane.pane,
                    kind: pane.kind.into(),
                    height_ratio: pane.height_ratio,
                    y_axes: pane.y_axes,
                })
                .collect(),
            chart_style: wire.chart_style,
            display: wire.display.into_display()?,
            time_zone: WorkspaceTimeZone::try_from(wire.time_zone)?,
            theme_overrides: wire.theme_overrides,
        };
        validate_envelope(&envelope)?;
        Ok(envelope)
    }
}

impl TryFrom<WorkspaceEnvelopeWireV1> for WorkspaceEnvelope {
    type Error = WorkspaceError;

    fn try_from(wire: WorkspaceEnvelopeWireV1) -> Result<Self, Self::Error> {
        if wire.version != LEGACY_WORKSPACE_FORMAT_VERSION {
            return Err(WorkspaceError::UnsupportedVersion {
                found: wire.version,
                expected: WORKSPACE_FORMAT_VERSION,
            });
        }
        if !(1..=WORKSPACE_OVERLAY_FORMAT_VERSION).contains(&wire.overlays.version) {
            return Err(WorkspaceError::UnsupportedOverlayVersion {
                found: wire.overlays.version,
                expected: WORKSPACE_OVERLAY_FORMAT_VERSION,
            });
        }
        let (display, time_zone) = wire.display.into_display_and_time_zone()?;
        let envelope = Self {
            version: WORKSPACE_FORMAT_VERSION,
            overlays: WorkspaceOverlays {
                version: WORKSPACE_OVERLAY_FORMAT_VERSION,
                overlays: wire.overlays.overlays,
            },
            indicators: wire
                .indicators
                .into_iter()
                .map(|indicator| WorkspaceIndicator {
                    id: IndicatorId(indicator.id),
                    snapshot: indicator.snapshot,
                })
                .collect(),
            panes: wire
                .panes
                .into_iter()
                .map(|pane| WorkspacePane {
                    pane: pane.pane,
                    kind: pane.kind.into(),
                    height_ratio: pane.height_ratio,
                    y_axes: pane.y_axes,
                })
                .collect(),
            chart_style: wire.chart_style,
            display,
            time_zone,
            theme_overrides: wire.theme_overrides,
        };
        validate_envelope(&envelope)?;
        Ok(envelope)
    }
}

fn validate_envelope(envelope: &WorkspaceEnvelope) -> Result<(), WorkspaceError> {
    if envelope.version != WORKSPACE_FORMAT_VERSION {
        return Err(WorkspaceError::UnsupportedVersion {
            found: envelope.version,
            expected: WORKSPACE_FORMAT_VERSION,
        });
    }
    chart_time_zone_from_workspace(&envelope.time_zone)?;
    if !(1..=WORKSPACE_OVERLAY_FORMAT_VERSION).contains(&envelope.overlays.version) {
        return Err(WorkspaceError::UnsupportedOverlayVersion {
            found: envelope.overlays.version,
            expected: WORKSPACE_OVERLAY_FORMAT_VERSION,
        });
    }
    for (index, overlay) in envelope.overlays.overlays.iter().enumerate() {
        overlay
            .validate()
            .map_err(|source| WorkspaceError::InvalidOverlay { index, source })?;
        if envelope.overlays.overlays[..index]
            .iter()
            .any(|earlier| earlier.id == overlay.id)
        {
            return Err(WorkspaceError::DuplicateOverlayId {
                index,
                id: overlay.id,
            });
        }
    }
    for (index, pane) in envelope.panes.iter().enumerate() {
        if !(pane.height_ratio.is_finite() && pane.height_ratio > 0.0) {
            return Err(WorkspaceError::InvalidHeightRatio {
                index,
                value: pane.height_ratio,
            });
        }
        if envelope.panes[..index]
            .iter()
            .any(|earlier| earlier.pane == pane.pane)
        {
            return Err(WorkspaceError::DuplicatePaneId {
                index,
                pane: pane.pane,
            });
        }
        if let Some(first) = pane.y_axes.first()
            && first.id != YAxisId::PRIMARY
        {
            return Err(WorkspaceError::InvalidYAxis {
                pane: index,
                axis: 0,
                reason: "first y axis must be YAxisId::PRIMARY".to_owned(),
            });
        }
        for (axis_index, axis) in pane.y_axes.iter().enumerate() {
            if pane.y_axes[..axis_index]
                .iter()
                .any(|earlier| earlier.id == axis.id)
            {
                return Err(WorkspaceError::InvalidYAxis {
                    pane: index,
                    axis: axis_index,
                    reason: format!("duplicate y axis id {}", axis.id.0),
                });
            }
            if let AxisRange::Fixed { min, max } = axis.range {
                if !(min.is_finite() && max.is_finite() && min < max) {
                    return Err(WorkspaceError::InvalidYAxis {
                        pane: index,
                        axis: axis_index,
                        reason: "fixed range must be finite with min < max".to_owned(),
                    });
                }
                if matches!(axis.mode, PriceScaleMode::Log) && min <= 0.0 {
                    return Err(WorkspaceError::InvalidYAxis {
                        pane: index,
                        axis: axis_index,
                        reason: "log fixed range requires min > 0".to_owned(),
                    });
                }
            }
        }
    }
    for (index, indicator) in envelope.indicators.iter().enumerate() {
        if envelope.indicators[..index]
            .iter()
            .any(|earlier| earlier.id == indicator.id)
        {
            return Err(WorkspaceError::DuplicateIndicatorId {
                index,
                id: indicator.id,
            });
        }
    }
    for (index, indicator) in envelope.indicators.iter().enumerate() {
        let Some(pane) = envelope
            .panes
            .iter()
            .find(|pane| pane.pane == indicator.snapshot.pane)
        else {
            return Err(WorkspaceError::UnknownPane {
                indicator: index,
                pane: indicator.snapshot.pane,
            });
        };
        if let Some(axis) = indicator.snapshot.y_axis_id
            && !pane.y_axes.iter().any(|candidate| candidate.id == axis)
        {
            return Err(WorkspaceError::MissingYAxis {
                indicator: index,
                pane: pane.pane,
                axis,
            });
        }
        validate_indicator(index, indicator.id, &indicator.snapshot)?;
    }
    for (pane_index, pane) in envelope.panes.iter().enumerate() {
        if let PaneKind::Indicator(id) = pane.kind
            && !envelope
                .indicators
                .iter()
                .any(|indicator| indicator.id == id)
        {
            return Err(WorkspaceError::UnknownIndicatorInPane {
                pane: pane_index,
                pane_id: pane.pane,
                indicator: id,
            });
        }
    }
    if let Some(precision) = envelope.display.price_precision
        && usize::from(precision) > MAX_PRICE_PRECISION
    {
        return Err(WorkspaceError::InvalidDisplay {
            field: "price_precision",
            reason: format!("precision must be within 0..={MAX_PRICE_PRECISION}"),
        });
    }
    if let Some(precision) = envelope.display.volume_precision
        && usize::from(precision) > MAX_PRICE_PRECISION
    {
        return Err(WorkspaceError::InvalidDisplay {
            field: "volume_precision",
            reason: format!("precision must be within 0..={MAX_PRICE_PRECISION}"),
        });
    }
    Ok(())
}

fn validate_indicator(
    index: usize,
    id: IndicatorId,
    snapshot: &IndicatorSnapshot,
) -> Result<(), WorkspaceError> {
    let params_finite = match &snapshot.spec {
        klinegp_core::IndicatorSnapshotSpec::Builtin { params, .. }
        | klinegp_core::IndicatorSnapshotSpec::Custom { params, .. } => {
            params.iter().all(|value| value.is_finite())
        }
    };
    if !params_finite {
        return Err(WorkspaceError::InvalidIndicator {
            index,
            id,
            reason: "indicator params must be finite".to_owned(),
        });
    }
    for (output, entry) in snapshot.outputs.iter().enumerate() {
        if let Some(style) = entry.style
            && !style.validate()
        {
            return Err(WorkspaceError::InvalidIndicator {
                index,
                id,
                reason: format!("output {output} style is invalid"),
            });
        }
    }
    if let Some(key) = snapshot.spec.builtin_key() {
        let Some(runtime) = IndicatorRuntime::from_key(&key) else {
            return Err(WorkspaceError::InvalidIndicator {
                index,
                id,
                reason: "invalid builtin indicator params".to_owned(),
            });
        };
        if snapshot.outputs.len() > runtime.outputs().len() {
            return Err(WorkspaceError::InvalidIndicator {
                index,
                id,
                reason: format!(
                    "outputs length {} exceeds runtime outputs {}",
                    snapshot.outputs.len(),
                    runtime.outputs().len()
                ),
            });
        }
    }
    Ok(())
}

/// 从 View 捕获工作区快照（只读，不修改 View、不触发事件）。
///
/// 返回顺序：Overlay 按绘制顺序，指标按 `IndicatorSet` 条目顺序，pane 按布局顺序。
///
/// 固定偏移时区写为 [`WorkspaceTimeZone::Fixed`]；带 IANA 标识的 resolver 写为
/// [`WorkspaceTimeZone::Iana`]；其他自定义 resolver 无法序列化，返回
/// [`WorkspaceError::UnsupportedTimeZone`]。
pub fn capture_workspace(view: &KLineChartView) -> Result<WorkspaceEnvelope, WorkspaceError> {
    let time_zone = view.time_zone();
    let time_zone = if let Some(offset) = time_zone.fixed_offset() {
        WorkspaceTimeZone::Fixed(offset)
    } else if let Some(identifier) = time_zone.identifier() {
        WorkspaceTimeZone::Iana(identifier.to_owned())
    } else {
        return Err(WorkspaceError::UnsupportedTimeZone {
            reason: "chart time zone uses a custom resolver and cannot be serialized".to_owned(),
        });
    };
    Ok(WorkspaceEnvelope {
        version: WORKSPACE_FORMAT_VERSION,
        overlays: WorkspaceOverlays {
            version: WORKSPACE_OVERLAY_FORMAT_VERSION,
            overlays: view.overlays().to_vec(),
        },
        indicators: view.indicator_instances(),
        panes: view
            .layout()
            .panes
            .iter()
            .map(|pane| WorkspacePane {
                pane: pane.id,
                kind: pane.kind,
                height_ratio: pane.height_ratio,
                y_axes: pane.y_axes.clone(),
            })
            .collect(),
        chart_style: view.chart_style(),
        display: *view.display_options(),
        time_zone,
        theme_overrides: *view.theme_overrides(),
    })
}

/// 校验并序列化工作区为 JSON 文本；失败不产生部分输出。
pub fn serialize_workspace(envelope: &WorkspaceEnvelope) -> Result<String, WorkspaceError> {
    validate_envelope(envelope)?;
    let wire = WorkspaceEnvelopeWireV2::from(envelope);
    serde_json::to_string(&wire).map_err(WorkspaceError::Json)
}

/// 解析并校验工作区 JSON 文本；失败不产生部分结果。
///
/// 先读取 `version` 再分派：v1 wire（`display.timezone_minutes`）映射为 v2 信封的
/// [`WorkspaceTimeZone::Fixed`]；v2 wire 读取顶层 `time_zone`；其他版本返回
/// [`WorkspaceError::UnsupportedVersion`]。
pub fn deserialize_workspace(json: &str) -> Result<WorkspaceEnvelope, WorkspaceError> {
    let probe: VersionProbe = serde_json::from_str(json).map_err(WorkspaceError::Json)?;
    match probe.version {
        LEGACY_WORKSPACE_FORMAT_VERSION => {
            let wire: WorkspaceEnvelopeWireV1 =
                serde_json::from_str(json).map_err(WorkspaceError::Json)?;
            WorkspaceEnvelope::try_from(wire)
        }
        WORKSPACE_FORMAT_VERSION => {
            let wire: WorkspaceEnvelopeWireV2 =
                serde_json::from_str(json).map_err(WorkspaceError::Json)?;
            WorkspaceEnvelope::try_from(wire)
        }
        found => Err(WorkspaceError::UnsupportedVersion {
            found,
            expected: WORKSPACE_FORMAT_VERSION,
        }),
    }
}

/// 将工作区快照原子恢复到 View；任何校验或构建失败都保持 View 不变。
///
/// Strict 拒绝任何未知/非法项；SkipUnknown 仅跳过未注册的自定义指标定义并在报告中记录，
/// 若被跳过的指标仍被 `PaneKind::Indicator(id)` 或当前布局绑定引用则为硬错误。
/// 恢复不改数据、视口、自动跟随、主题基色、语言、快捷键或宿主 markers 列表。
pub fn apply_workspace(
    view: &mut KLineChartView,
    cx: &mut Context<KLineChartView>,
    envelope: &WorkspaceEnvelope,
    options: &RestoreOptions,
) -> Result<RestoreReport, WorkspaceError> {
    validate_envelope(envelope)?;
    view.apply_workspace_state(envelope, options, cx)
}
