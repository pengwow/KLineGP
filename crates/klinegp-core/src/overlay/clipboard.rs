//! Overlay 剪贴板片段：版本号、批次校验与新 id 分配（纯数据，不依赖 GPUI）。
//!
//! 片段允许保留原始 OverlayId，粘贴时由调用方通过 [`allocate_overlay_ids`] 重新分配；
//! 版本字段由构造与校验使用，当前只接受 [`OVERLAY_CLIPBOARD_FORMAT_VERSION`]。

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{Overlay, OverlayError, OverlayId};

/// 当前 Overlay 剪贴板片段的格式版本。
pub const OVERLAY_CLIPBOARD_FORMAT_VERSION: u32 = 1;

/// 可跨 View 传递的 Overlay 剪贴板片段。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverlayClipboard {
    /// 片段格式版本；当前必须为 [`OVERLAY_CLIPBOARD_FORMAT_VERSION`]。
    pub version: u32,
    /// 按绘制顺序保存的对象；允许保留原始 id，粘贴时重新分配。
    pub overlays: Vec<Overlay>,
}

/// 剪贴板片段校验失败原因。
#[derive(Clone, Debug, PartialEq, Error)]
pub enum OverlayClipboardError {
    /// 片段版本不受支持。
    #[error("unsupported overlay clipboard version {found}; expected {expected}")]
    UnsupportedVersion {
        /// 片段中读取到的版本号。
        found: u32,
        /// 当前支持的版本号。
        expected: u32,
    },
    /// 片段为空，没有可粘贴对象。
    #[error("overlay clipboard has no overlays")]
    Empty,
    /// 第 `index` 个对象校验失败。
    #[error("invalid overlay at index {index}: {source}")]
    InvalidOverlay {
        /// 在 overlays 数组中的 0 基下标。
        index: usize,
        /// core 校验错误。
        source: OverlayError,
    },
    /// overlays 中存在重复的 OverlayId。
    #[error("duplicate overlay id {} at index {index}", id.0)]
    DuplicateId {
        /// 重复出现时在 overlays 数组中的 0 基下标。
        index: usize,
        /// 重复的标识。
        id: OverlayId,
    },
}

impl OverlayClipboard {
    /// 以当前版本构造片段并立即校验；失败不产生片段。
    pub fn new(overlays: Vec<Overlay>) -> Result<Self, OverlayClipboardError> {
        let clipboard = Self {
            version: OVERLAY_CLIPBOARD_FORMAT_VERSION,
            overlays,
        };
        clipboard.validate()?;
        Ok(clipboard)
    }

    /// 校验版本、非空、每个 Overlay 合法以及 id 唯一；不修改自身。
    pub fn validate(&self) -> Result<(), OverlayClipboardError> {
        if self.version != OVERLAY_CLIPBOARD_FORMAT_VERSION {
            return Err(OverlayClipboardError::UnsupportedVersion {
                found: self.version,
                expected: OVERLAY_CLIPBOARD_FORMAT_VERSION,
            });
        }
        if self.overlays.is_empty() {
            return Err(OverlayClipboardError::Empty);
        }
        for (index, overlay) in self.overlays.iter().enumerate() {
            overlay
                .validate()
                .map_err(|source| OverlayClipboardError::InvalidOverlay { index, source })?;
            if self.overlays[..index]
                .iter()
                .any(|earlier| earlier.id == overlay.id)
            {
                return Err(OverlayClipboardError::DuplicateId {
                    index,
                    id: overlay.id,
                });
            }
        }
        Ok(())
    }
}

/// 为 `count` 个新 Overlay 按现有最大 id 之后连续分配 id。
///
/// 空列表从 1 起；id 空间不足（任一分配会超过 `u32::MAX`）时返回 `None`，不产生部分结果。
pub fn allocate_overlay_ids(existing: &[Overlay], count: usize) -> Option<Vec<OverlayId>> {
    if count == 0 {
        return Some(Vec::new());
    }
    let start = super::next_overlay_id(existing)?;
    let mut ids = Vec::with_capacity(count);
    let mut next = start.0;
    ids.push(OverlayId(next));
    for _ in 1..count {
        next = next.checked_add(1)?;
        ids.push(OverlayId(next));
    }
    Some(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::{DataPoint, OverlayKind};

    fn point(time_ms: f64, price: f64) -> DataPoint {
        DataPoint { time_ms, price }
    }

    fn horizontal(id: u32) -> Overlay {
        Overlay::new(
            OverlayId(id),
            OverlayKind::HorizontalLine,
            [point(1_704_067_200_000.0, 100.0)],
        )
        .expect("valid test overlay")
    }

    #[test]
    fn clipboard_validates_version_empty_ids_and_overlays() {
        let clipboard = OverlayClipboard::new(vec![horizontal(1), horizontal(2)]).expect("valid");
        assert_eq!(clipboard.version, OVERLAY_CLIPBOARD_FORMAT_VERSION);
        assert_eq!(clipboard.validate(), Ok(()));

        let mut wrong_version = clipboard.clone();
        wrong_version.version = 0;
        assert_eq!(
            wrong_version.validate(),
            Err(OverlayClipboardError::UnsupportedVersion {
                found: 0,
                expected: 1,
            })
        );
        wrong_version.version = 2;
        assert!(matches!(
            wrong_version.validate(),
            Err(OverlayClipboardError::UnsupportedVersion { found: 2, .. })
        ));

        let empty = OverlayClipboard {
            version: 1,
            overlays: Vec::new(),
        };
        assert_eq!(empty.validate(), Err(OverlayClipboardError::Empty));

        let duplicate = OverlayClipboard {
            version: 1,
            overlays: vec![horizontal(3), horizontal(3)],
        };
        assert_eq!(
            duplicate.validate(),
            Err(OverlayClipboardError::DuplicateId {
                index: 1,
                id: OverlayId(3),
            })
        );

        let mut invalid_overlay = Overlay::new(
            OverlayId(4),
            OverlayKind::TrendLine,
            [
                point(1_704_067_200_000.0, 100.0),
                point(1_704_067_260_000.0, 101.0),
            ],
        )
        .expect("valid trend before truncation");
        invalid_overlay.anchors.pop();
        let invalid = OverlayClipboard {
            version: 1,
            overlays: vec![invalid_overlay],
        };
        assert!(matches!(
            invalid.validate(),
            Err(OverlayClipboardError::InvalidOverlay { index: 0, .. })
        ));
    }

    #[test]
    fn allocate_overlay_ids_handles_empty_gaps_and_overflow() {
        assert_eq!(
            allocate_overlay_ids(&[], 2),
            Some(vec![OverlayId(1), OverlayId(2)])
        );
        assert_eq!(
            allocate_overlay_ids(&[horizontal(2), horizontal(5)], 3),
            Some(vec![OverlayId(6), OverlayId(7), OverlayId(8)])
        );
        assert_eq!(allocate_overlay_ids(&[horizontal(u32::MAX)], 1), None);
        assert_eq!(allocate_overlay_ids(&[horizontal(u32::MAX - 1)], 2), None);
        assert_eq!(
            allocate_overlay_ids(&[horizontal(u32::MAX - 2)], 2),
            Some(vec![OverlayId(u32::MAX - 1), OverlayId(u32::MAX)])
        );
        assert_eq!(allocate_overlay_ids(&[horizontal(5)], 0), Some(Vec::new()));
    }
}
