//! 事件标记持久化门面：格式版本号由本门面负责，`ChartMarker` 自身只保存标记数据。

use std::fmt;

use klinegp_core::{ChartMarker, MarkerError, MarkerId};
use serde::{Deserialize, Serialize};

/// 事件标记 JSON 文档的当前格式版本。
pub const MARKER_FORMAT_VERSION: u32 = 1;

/// 门面层事件标记持久化错误。
#[derive(Debug)]
pub enum MarkerEnvelopeError {
    /// JSON 解析或序列化失败。
    Json(serde_json::Error),
    /// 文档版本不受支持。
    UnsupportedVersion {
        /// 文档中读取到的版本号。
        found: u32,
        /// 当前门面支持的版本号。
        expected: u32,
    },
    /// 第 `index` 个标记校验失败。
    InvalidMarker {
        /// 在 markers 数组中的 0 基下标。
        index: usize,
        /// core 校验错误。
        source: MarkerError,
    },
    /// markers 中存在重复的 MarkerId。
    DuplicateId {
        /// 重复出现时在 markers 数组中的 0 基下标。
        index: usize,
        /// 重复的标识。
        id: MarkerId,
    },
}

impl fmt::Display for MarkerEnvelopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "marker JSON error: {error}"),
            Self::UnsupportedVersion { found, expected } => {
                write!(
                    f,
                    "unsupported marker format version {found}; expected {expected}"
                )
            }
            Self::InvalidMarker { index, source } => {
                write!(f, "invalid marker at index {index}: {source}")
            }
            Self::DuplicateId { index, id } => {
                write!(f, "duplicate marker id {} at index {index}", id.0)
            }
        }
    }
}

impl std::error::Error for MarkerEnvelopeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::InvalidMarker { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for MarkerEnvelopeError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// 带格式版本的标记文档。`version` 永远由门面写入与校验，不进入单个标记。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkerEnvelope {
    /// 文档格式版本；当前为 [`MARKER_FORMAT_VERSION`]。
    pub version: u32,
    /// 按宿主顺序保存的标记；每个对象只含标记数据坐标与样式。
    pub markers: Vec<ChartMarker>,
}

impl MarkerEnvelope {
    /// 由当前版本与标记列表构造文档，不校验；请优先使用 [`serialize_markers`]。
    pub fn new(markers: Vec<ChartMarker>) -> Self {
        Self {
            version: MARKER_FORMAT_VERSION,
            markers,
        }
    }

    /// 校验版本号（当前仅接受 1）、每个标记的字段以及 ID 唯一性。
    pub fn validate(&self) -> Result<(), MarkerEnvelopeError> {
        // 保留 1..=当前版本的兼容校验形式；当前等价于仅接受 1。
        if !(1..=MARKER_FORMAT_VERSION).contains(&self.version) {
            return Err(MarkerEnvelopeError::UnsupportedVersion {
                found: self.version,
                expected: MARKER_FORMAT_VERSION,
            });
        }
        validate_marker_list(&self.markers)
    }
}

fn validate_marker_list(markers: &[ChartMarker]) -> Result<(), MarkerEnvelopeError> {
    for (index, marker) in markers.iter().enumerate() {
        marker
            .validate()
            .map_err(|source| MarkerEnvelopeError::InvalidMarker { index, source })?;
        if markers[..index]
            .iter()
            .any(|earlier| earlier.id == marker.id)
        {
            return Err(MarkerEnvelopeError::DuplicateId {
                index,
                id: marker.id,
            });
        }
    }
    Ok(())
}

/// 把标记列表序列化为带版本号的 JSON 文本；先校验，失败不产生部分输出。
pub fn serialize_markers(markers: &[ChartMarker]) -> Result<String, MarkerEnvelopeError> {
    validate_marker_list(markers)?;
    let envelope = MarkerEnvelope::new(markers.to_vec());
    Ok(serde_json::to_string(&envelope)?)
}

/// 解析带版本号的 JSON 文本并校验版本、每个标记及 ID 唯一性，返回标记列表。
pub fn deserialize_markers(json: &str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError> {
    let envelope: MarkerEnvelope = serde_json::from_str(json)?;
    envelope.validate()?;
    Ok(envelope.markers)
}
