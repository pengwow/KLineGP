//! Overlay 持久化门面：格式版本号由本门面负责，`Overlay` 自身只保存数据坐标。

use std::fmt;

use klinegp_core::{Overlay, OverlayError, OverlayId};
use serde::{Deserialize, Serialize};

/// Overlay JSON 文档的当前格式版本。版本字段由门面负责，不属于 `Overlay` 对象。
pub const OVERLAY_FORMAT_VERSION: u32 = 1;

/// 门面层 Overlay 持久化错误。
#[derive(Debug)]
pub enum OverlayEnvelopeError {
    /// JSON 解析或序列化失败。
    Json(serde_json::Error),
    /// 文档版本不受支持。
    UnsupportedVersion {
        /// 文档中读取到的版本号。
        found: u32,
        /// 当前门面支持的版本号。
        expected: u32,
    },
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

impl fmt::Display for OverlayEnvelopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "overlay JSON error: {error}"),
            Self::UnsupportedVersion { found, expected } => {
                write!(
                    f,
                    "unsupported overlay format version {found}; expected {expected}"
                )
            }
            Self::InvalidOverlay { index, source } => {
                write!(f, "invalid overlay at index {index}: {source}")
            }
            Self::DuplicateId { index, id } => {
                write!(f, "duplicate overlay id {} at index {index}", id.0)
            }
        }
    }
}

impl std::error::Error for OverlayEnvelopeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::InvalidOverlay { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for OverlayEnvelopeError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// 带格式版本的 Overlay 文档。`version` 永远由门面写入与校验，不进入单个 Overlay。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OverlayEnvelope {
    /// 文档格式版本；当前为 [`OVERLAY_FORMAT_VERSION`]。
    pub version: u32,
    /// 按绘制顺序保存的 Overlay；每个对象只含时间/价格数据坐标与样式。
    pub overlays: Vec<Overlay>,
}

impl OverlayEnvelope {
    /// 由当前版本与 Overlay 列表构造文档，不校验；请优先使用 [`serialize_overlays`]。
    pub fn new(overlays: Vec<Overlay>) -> Self {
        Self {
            version: OVERLAY_FORMAT_VERSION,
            overlays,
        }
    }

    /// 校验版本号、每个 Overlay 的数据坐标/样式以及 ID 唯一性。
    pub fn validate(&self) -> Result<(), OverlayEnvelopeError> {
        if self.version != OVERLAY_FORMAT_VERSION {
            return Err(OverlayEnvelopeError::UnsupportedVersion {
                found: self.version,
                expected: OVERLAY_FORMAT_VERSION,
            });
        }
        validate_overlays(&self.overlays)
    }
}

fn validate_overlays(overlays: &[Overlay]) -> Result<(), OverlayEnvelopeError> {
    for (index, overlay) in overlays.iter().enumerate() {
        overlay
            .validate()
            .map_err(|source| OverlayEnvelopeError::InvalidOverlay { index, source })?;
        if overlays[..index]
            .iter()
            .any(|earlier| earlier.id == overlay.id)
        {
            return Err(OverlayEnvelopeError::DuplicateId {
                index,
                id: overlay.id,
            });
        }
    }
    Ok(())
}

/// 把 Overlay 列表序列化为带版本号的 JSON 文本；先校验，失败不产生部分输出。
pub fn serialize_overlays(overlays: &[Overlay]) -> Result<String, OverlayEnvelopeError> {
    validate_overlays(overlays)?;
    let envelope = OverlayEnvelope::new(overlays.to_vec());
    Ok(serde_json::to_string(&envelope)?)
}

/// 解析带版本号的 JSON 文本并校验版本、每个对象及 ID 唯一性，返回 Overlay 列表。
pub fn deserialize_overlays(json: &str) -> Result<Vec<Overlay>, OverlayEnvelopeError> {
    let envelope: OverlayEnvelope = serde_json::from_str(json)?;
    envelope.validate()?;
    Ok(envelope.overlays)
}

#[cfg(test)]
mod tests {
    use super::*;
    use klinegp_core::{DataPoint, OverlayKind, OverlayLineStyle, OverlayStyle};

    fn point(time_ms: f64, price: f64) -> DataPoint {
        DataPoint { time_ms, price }
    }

    fn sample() -> Vec<Overlay> {
        let mut result = Vec::new();
        for (index, kind) in [
            OverlayKind::TrendLine,
            OverlayKind::Ray,
            OverlayKind::HorizontalLine,
            OverlayKind::VerticalLine,
            OverlayKind::Rect,
            OverlayKind::Fibonacci,
            OverlayKind::FibRetracement,
        ]
        .into_iter()
        .enumerate()
        {
            let anchors: Vec<DataPoint> = (0..kind.anchor_count())
                .map(|_| {
                    point(
                        1_704_067_200_000.0 + index as f64 * 60_000.0,
                        100.0 + index as f64,
                    )
                })
                .collect();
            let mut overlay = Overlay::new(OverlayId(index as u32 + 1), kind, anchors)
                .expect("valid sample overlay");
            overlay.style = OverlayStyle {
                color_index: (index % 8) as u8,
                line_width: 1.5 + index as f64 * 0.25,
                line_style: if index % 2 == 0 {
                    OverlayLineStyle::Solid
                } else {
                    OverlayLineStyle::Dashed
                },
                fill: index % 2 == 0,
                show_labels: index % 3 != 0,
            };
            overlay.locked = index == 2;
            overlay.visible = index != 3;
            result.push(overlay);
        }
        result
    }

    #[test]
    fn roundtrip_is_lossless_and_version_owned_by_facade() {
        let overlays = sample();
        let json = serialize_overlays(&overlays).expect("serialize");
        let value: serde_json::Value = serde_json::from_str(&json).expect("json value");
        assert_eq!(value["version"], serde_json::json!(OVERLAY_FORMAT_VERSION));
        assert!(value["overlays"][0].get("version").is_none());
        assert_eq!(deserialize_overlays(&json).expect("deserialize"), overlays);
        // 数据坐标是持久字段；不存在屏幕像素字段。
        let serialized = serde_json::to_value(&overlays[0]).expect("overlay value");
        assert!(serialized.get("anchors").is_some());
        assert!(serialized.get("screen").is_none());
        assert!(serialized.get("x").is_none());
    }

    #[test]
    fn empty_list_and_valid_anchors_roundtrip() {
        let json = serialize_overlays(&[]).expect("serialize empty");
        assert_eq!(
            deserialize_overlays(&json).expect("deserialize empty"),
            Vec::new()
        );
        let overlay = Overlay::new(
            OverlayId(42),
            OverlayKind::HorizontalLine,
            [point(1_700_000_000_000.5, 123.25)],
        )
        .expect("horizontal");
        let json = serialize_overlays(std::slice::from_ref(&overlay)).expect("serialize one");
        assert_eq!(
            deserialize_overlays(&json).expect("deserialize one"),
            vec![overlay]
        );
    }

    #[test]
    fn unsupported_version_is_rejected() {
        let json = serialize_overlays(&sample()).expect("serialize");
        let mut value: serde_json::Value = serde_json::from_str(&json).expect("json");
        value["version"] = serde_json::json!(99);
        let error = deserialize_overlays(&value.to_string()).expect_err("version must fail");
        assert!(matches!(
            error,
            OverlayEnvelopeError::UnsupportedVersion {
                found: 99,
                expected: 1
            }
        ));
    }

    #[test]
    fn malformed_json_and_missing_version_are_json_errors() {
        assert!(matches!(
            deserialize_overlays("not json"),
            Err(OverlayEnvelopeError::Json(_))
        ));
        assert!(matches!(
            deserialize_overlays("{\"overlays\":[]}"),
            Err(OverlayEnvelopeError::Json(_))
        ));
    }

    #[test]
    fn invalid_overlay_payload_is_rejected() {
        let overlay = Overlay::new(
            OverlayId(1),
            OverlayKind::TrendLine,
            [point(0.0, 1.0), point(60_000.0, 2.0)],
        )
        .expect("valid");
        let mut value = serde_json::to_value(OverlayEnvelope::new(vec![overlay])).expect("value");
        value["overlays"][0]["anchors"] = serde_json::json!([{"time_ms": 0.0, "price": 1.0}]);
        let error = deserialize_overlays(&value.to_string()).expect_err("short anchors must fail");
        assert!(matches!(
            error,
            OverlayEnvelopeError::InvalidOverlay { index: 0, .. }
        ));
        assert!(serialize_overlays(&[]).is_ok());
    }

    #[test]
    fn duplicate_ids_are_rejected_on_serialize_and_deserialize() {
        let first = Overlay::new(
            OverlayId(7),
            OverlayKind::HorizontalLine,
            [point(1000.0, 10.0)],
        )
        .expect("one");
        let second = Overlay::new(
            OverlayId(7),
            OverlayKind::VerticalLine,
            [point(2000.0, 11.0)],
        )
        .expect("two");
        let error =
            serialize_overlays(&[first.clone(), second.clone()]).expect_err("duplicate serialize");
        assert!(matches!(
            error,
            OverlayEnvelopeError::DuplicateId {
                index: 1,
                id: OverlayId(7)
            }
        ));
        let json = serde_json::to_string(&OverlayEnvelope::new(vec![first, second])).expect("json");
        let error = deserialize_overlays(&json).expect_err("duplicate deserialize");
        assert!(matches!(
            error,
            OverlayEnvelopeError::DuplicateId {
                index: 1,
                id: OverlayId(7)
            }
        ));
    }
}
