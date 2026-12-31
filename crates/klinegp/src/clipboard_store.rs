//! Overlay 剪贴板片段的 JSON 门面：错误分类与 `overlay_store` 保持一致。

use std::fmt;

use klinegp_core::{
    OverlayClipboard, OverlayClipboardError as CoreClipboardError, OverlayError, OverlayId,
};

/// 门面层剪贴板片段编解码错误。
#[derive(Debug)]
pub enum ClipboardEnvelopeError {
    /// JSON 解析或序列化失败。
    Json(serde_json::Error),
    /// 片段版本不受支持。
    UnsupportedVersion {
        /// 片段中读取到的版本号。
        found: u32,
        /// 当前支持的版本号。
        expected: u32,
    },
    /// 片段为空。
    Empty,
    /// 第 `index` 个 Overlay 校验失败。
    InvalidOverlay {
        /// 在 overlays 数组中的 0 基下标。
        index: usize,
        /// core 校验错误。
        source: OverlayError,
    },
    /// overlays 中存在重复的 OverlayId。
    DuplicateId {
        /// 重复出现时在 overlays 数组中的 0 基下标。
        index: usize,
        /// 重复的标识。
        id: OverlayId,
    },
}

impl fmt::Display for ClipboardEnvelopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "overlay clipboard JSON error: {error}"),
            Self::UnsupportedVersion { found, expected } => write!(
                f,
                "unsupported overlay clipboard version {found}; expected {expected}"
            ),
            Self::Empty => write!(f, "overlay clipboard has no overlays"),
            Self::InvalidOverlay { index, source } => {
                write!(f, "invalid overlay at index {index}: {source}")
            }
            Self::DuplicateId { index, id } => {
                write!(f, "duplicate overlay id {} at index {index}", id.0)
            }
        }
    }
}

impl std::error::Error for ClipboardEnvelopeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::InvalidOverlay { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for ClipboardEnvelopeError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

impl From<CoreClipboardError> for ClipboardEnvelopeError {
    fn from(error: CoreClipboardError) -> Self {
        match error {
            CoreClipboardError::UnsupportedVersion { found, expected } => {
                Self::UnsupportedVersion { found, expected }
            }
            CoreClipboardError::Empty => Self::Empty,
            CoreClipboardError::InvalidOverlay { index, source } => {
                Self::InvalidOverlay { index, source }
            }
            CoreClipboardError::DuplicateId { index, id } => Self::DuplicateId { index, id },
        }
    }
}

/// 把剪贴板片段序列化为带版本号的 JSON 文本；先校验，失败不产生部分输出。
pub fn serialize_overlay_clipboard(
    clipboard: &OverlayClipboard,
) -> Result<String, ClipboardEnvelopeError> {
    clipboard.validate()?;
    Ok(serde_json::to_string(clipboard)?)
}

/// 解析带版本号的 JSON 文本并校验版本、对象与 id 唯一性，返回剪贴板片段。
pub fn deserialize_overlay_clipboard(
    json: &str,
) -> Result<OverlayClipboard, ClipboardEnvelopeError> {
    let clipboard: OverlayClipboard = serde_json::from_str(json)?;
    clipboard.validate()?;
    Ok(clipboard)
}
