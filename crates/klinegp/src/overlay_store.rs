//! Overlay 持久化门面：格式版本号由本门面负责，`Overlay` 自身只保存数据坐标。

use std::fmt;

use klinegp_core::{Overlay, OverlayError, OverlayId};
use serde::{Deserialize, Serialize};

/// Overlay JSON 文档的当前格式版本（v2 起样式颜色写为 `color`）。版本字段由门面负责，不属于 `Overlay` 对象。
pub const OVERLAY_FORMAT_VERSION: u32 = 2;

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

    /// 校验版本号（兼容 v1 与当前版本）、每个 Overlay 的数据坐标/样式以及 ID 唯一性。
    pub fn validate(&self) -> Result<(), OverlayEnvelopeError> {
        // 允许读入 v1 旧信封（OverlayStyle 负责把 color_index 映射为 Palette），写出时统一升级为当前版本。
        if !(1..=OVERLAY_FORMAT_VERSION).contains(&self.version) {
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
    use klinegp_core::{
        Color, DataPoint, OverlayColor, OverlayKind, OverlayLineStyle, OverlayStyle,
    };

    /// 样式升级前（格式 v1）的黄金样本：保留 `"color_index"` 与 PascalCase 线型，专测旧文档兼容。
    pub(super) const LEGACY_V1_JSON: &str = r#"{"version":1,"overlays":[
            {"id":1,"kind":"TrendLine","anchors":[{"time_ms":1704067200000.0,"price":100.0},{"time_ms":1704067260000.0,"price":101.0}],"style":{"color_index":0,"line_width":1.5,"line_style":"Solid","fill":true,"show_labels":true},"locked":false,"visible":true},
            {"id":2,"kind":"Ray","anchors":[{"time_ms":1704067320000.0,"price":102.0},{"time_ms":1704067380000.0,"price":103.0}],"style":{"color_index":1,"line_width":2.0,"line_style":"Dashed","fill":false,"show_labels":true},"locked":true,"visible":true},
            {"id":3,"kind":"HorizontalLine","anchors":[{"time_ms":1704067440000.0,"price":104.0}],"style":{"color_index":2,"line_width":1.5,"line_style":"Solid","fill":true,"show_labels":true},"locked":false,"visible":true},
            {"id":4,"kind":"VerticalLine","anchors":[{"time_ms":1704067500000.0,"price":105.0}],"style":{"color_index":3,"line_width":1.5,"line_style":"Solid","fill":true,"show_labels":true},"locked":false,"visible":false},
            {"id":5,"kind":"Rect","anchors":[{"time_ms":1704067560000.0,"price":106.0},{"time_ms":1704067620000.0,"price":108.0}],"style":{"color_index":4,"line_width":1.5,"line_style":"Solid","fill":true,"show_labels":true},"locked":false,"visible":true},
            {"id":6,"kind":"Fibonacci","anchors":[{"time_ms":1704067680000.0,"price":109.0},{"time_ms":1704067740000.0,"price":110.0}],"style":{"color_index":5,"line_width":1.5,"line_style":"Solid","fill":false,"show_labels":true},"locked":false,"visible":true},
            {"id":7,"kind":"FibRetracement","anchors":[{"time_ms":1704067800000.0,"price":111.0},{"time_ms":1704067860000.0,"price":112.0}],"style":{"color_index":6,"line_width":1.5,"line_style":"Dashed","fill":true,"show_labels":false},"locked":false,"visible":true}
        ]}"#;

    /// 按 JSON 键递归检查，避免用字符串子串匹配误伤用户文本里出现的同名字样。
    fn assert_no_color_index_key(value: &serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                assert!(
                    !map.contains_key("color_index"),
                    "v2 output must not contain color_index key"
                );
                for child in map.values() {
                    assert_no_color_index_key(child);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    assert_no_color_index_key(item);
                }
            }
            _ => {}
        }
    }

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
                color: klinegp_core::OverlayColor::Palette((index % 8) as u8),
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
                expected: OVERLAY_FORMAT_VERSION
            }
        ));
    }

    #[test]
    fn serialize_overlays_writes_v2_envelope_and_snake_case_styles() {
        assert_eq!(OVERLAY_FORMAT_VERSION, 2);
        let mut overlays = sample();
        overlays[0].style.line_style = OverlayLineStyle::Solid;
        overlays[1].style.line_style = OverlayLineStyle::Dotted;
        overlays[2].style.line_style = OverlayLineStyle::Dashed;

        let json = serialize_overlays(&overlays).expect("serialize v2");
        let value: serde_json::Value = serde_json::from_str(&json).expect("json value");
        assert_eq!(value["version"], serde_json::json!(2));
        assert_no_color_index_key(&value);

        let items = value["overlays"].as_array().expect("overlays array");
        for (index, item) in items.iter().enumerate() {
            assert_eq!(
                item["style"]["color"],
                serde_json::json!({"palette": (index % 8) as u8})
            );
        }
        assert_eq!(items[0]["style"]["line_style"], serde_json::json!("solid"));
        assert_eq!(items[1]["style"]["line_style"], serde_json::json!("dotted"));
        assert_eq!(items[2]["style"]["line_style"], serde_json::json!("dashed"));
    }

    #[test]
    fn legacy_v1_golden_json_reads_then_writes_and_rereads_as_v2() {
        let first = deserialize_overlays(LEGACY_V1_JSON).expect("v1 golden json must deserialize");
        assert_eq!(first.len(), 7);
        for (index, overlay) in first.iter().enumerate() {
            assert_eq!(
                overlay.style.color,
                OverlayColor::Palette(index as u8),
                "v1 color_index must map to OverlayColor::Palette"
            );
        }

        let v2_json = serialize_overlays(&first).expect("rewrite as v2");
        let v2_value: serde_json::Value = serde_json::from_str(&v2_json).expect("v2 json value");
        assert_eq!(v2_value["version"], serde_json::json!(2));
        assert_no_color_index_key(&v2_value);
        for item in v2_value["overlays"].as_array().expect("overlays array") {
            assert!(
                item["style"].get("color").is_some(),
                "v2 style must emit color"
            );
        }

        let second = deserialize_overlays(&v2_json).expect("re-read v2 json");
        assert_eq!(
            second, first,
            "v1 read -> v2 write -> v2 read must be lossless"
        );
    }

    #[test]
    fn version_boundaries_accept_v1_and_v2_and_reject_out_of_range() {
        for version in [0, 3, u32::MAX] {
            let envelope = serde_json::json!({"version": version, "overlays": []});
            let error = deserialize_overlays(&envelope.to_string())
                .expect_err("out-of-range version must be rejected");
            match error {
                OverlayEnvelopeError::UnsupportedVersion { found, expected } => {
                    assert_eq!(found, version);
                    assert_eq!(expected, 2);
                    assert_eq!(expected, OVERLAY_FORMAT_VERSION);
                }
                other => panic!("expected UnsupportedVersion for {version}, got {other:?}"),
            }
        }

        let base = Overlay::new(
            OverlayId(88),
            OverlayKind::TrendLine,
            [
                point(1_700_000_000_000.0, 10.0),
                point(1_700_060_000_000.0, 11.0),
            ],
        )
        .expect("valid trend line");
        let v1_style = serde_json::json!({
            "color_index": 4, "line_width": 1.5, "line_style": "Solid", "fill": true, "show_labels": true
        });
        let v2_color_style = serde_json::json!({
            "color": {"palette": 5}, "line_width": 1.5, "line_style": "dashed", "fill": true, "show_labels": true
        });
        let v2_with_color_index_style = serde_json::json!({
            "color_index": 2, "line_width": 1.5, "line_style": "dotted", "fill": true, "show_labels": true
        });
        for (version, style, expected_color) in [
            (1, v1_style, OverlayColor::Palette(4)),
            (2, v2_color_style, OverlayColor::Palette(5)),
            // v2 信封内仍允许带 color_index 的过渡负载，由 OverlayStyle 的兼容反序列化处理。
            (2, v2_with_color_index_style, OverlayColor::Palette(2)),
        ] {
            let mut overlay_value = serde_json::to_value(&base).expect("base overlay value");
            overlay_value["style"] = style;
            let envelope = serde_json::json!({"version": version, "overlays": [overlay_value]});
            let decoded = deserialize_overlays(&envelope.to_string())
                .unwrap_or_else(|error| panic!("version {version} must be accepted: {error}"));
            assert_eq!(decoded.len(), 1);
            assert_eq!(decoded[0].style.color, expected_color);
        }
    }

    #[test]
    fn custom_color_dotted_and_fractional_width_roundtrip() {
        let mut overlay = Overlay::new(
            OverlayId(99),
            OverlayKind::TrendLine,
            [
                point(1_700_000_000_000.0, 10.0),
                point(1_700_060_000_000.0, 12.5),
            ],
        )
        .expect("valid trend line");
        overlay.style.color = OverlayColor::Custom(Color {
            r: 12,
            g: 34,
            b: 56,
            a: 200,
        });
        overlay.style.line_style = OverlayLineStyle::Dotted;
        overlay.style.line_width = 2.3;

        let json =
            serialize_overlays(std::slice::from_ref(&overlay)).expect("serialize custom style");
        let value: serde_json::Value = serde_json::from_str(&json).expect("json value");
        assert_eq!(value["version"], serde_json::json!(2));
        assert_no_color_index_key(&value);
        assert_eq!(
            value["overlays"][0]["style"]["color"],
            serde_json::json!({"custom": {"r": 12, "g": 34, "b": 56, "a": 200}})
        );
        assert_eq!(
            value["overlays"][0]["style"]["line_style"],
            serde_json::json!("dotted")
        );

        let decoded = deserialize_overlays(&json).expect("deserialize custom style");
        assert_eq!(decoded, vec![overlay]);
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

#[cfg(test)]
mod batch1_tests {
    use super::*;
    use klinegp_core::{DataPoint, OverlayKind, OverlayStyle};

    fn point(time_ms: f64, price: f64) -> DataPoint {
        DataPoint { time_ms, price }
    }

    fn legacy_kinds() -> [OverlayKind; 7] {
        [
            OverlayKind::TrendLine,
            OverlayKind::Ray,
            OverlayKind::HorizontalLine,
            OverlayKind::VerticalLine,
            OverlayKind::Rect,
            OverlayKind::Fibonacci,
            OverlayKind::FibRetracement,
        ]
    }

    fn sample_new_kinds() -> Vec<Overlay> {
        let new_kinds = [
            OverlayKind::HorizontalRay,
            OverlayKind::HorizontalSegment,
            OverlayKind::VerticalRay,
            OverlayKind::VerticalSegment,
            OverlayKind::StraightLine,
            OverlayKind::PriceLine,
        ];
        new_kinds
            .into_iter()
            .enumerate()
            .map(|(index, kind)| {
                let anchors: Vec<DataPoint> = (0..kind.anchor_count())
                    .map(|anchor| {
                        point(
                            1_704_067_200_000.0 + (index as f64 + anchor as f64 * 4.0) * 60_000.0,
                            100.0 + index as f64 + anchor as f64 * 2.0,
                        )
                    })
                    .collect();
                Overlay::new(OverlayId(100 + index as u32), kind, anchors)
                    .expect("valid batch 1 overlay")
            })
            .collect()
    }

    fn sample_old_kinds() -> Vec<Overlay> {
        legacy_kinds()
            .into_iter()
            .enumerate()
            .map(|(index, kind)| {
                let anchors: Vec<DataPoint> = (0..kind.anchor_count())
                    .map(|_| {
                        point(
                            1_704_067_200_000.0 + index as f64 * 60_000.0,
                            100.0 + index as f64,
                        )
                    })
                    .collect();
                Overlay::new(OverlayId(index as u32 + 1), kind, anchors)
                    .expect("valid legacy overlay")
            })
            .collect()
    }

    #[test]
    fn legacy_v1_json_literal_with_all_seven_old_kinds_still_deserializes() {
        // 这是新六种工具加入前 v1 文档的形状（含旧七种 kind、默认样式、id/anchors 字段）；
        // 新增枚举变体本身不升版本，样式 v2 升级后旧文档也必须原样可读。
        let overlays = deserialize_overlays(super::tests::LEGACY_V1_JSON)
            .expect("legacy v1 envelope must deserialize");
        assert_eq!(overlays.len(), 7);
        let kinds: Vec<OverlayKind> = overlays.iter().map(|overlay| overlay.kind).collect();
        assert_eq!(kinds, legacy_kinds());
        assert_eq!(overlays[0].style, OverlayStyle::default());
        assert_eq!(
            overlays[1].style.line_style,
            klinegp_core::OverlayLineStyle::Dashed
        );
        assert_eq!(
            overlays[1].style.color,
            klinegp_core::OverlayColor::Palette(1)
        );
        assert!(overlays[1].locked);
        assert!(!overlays[3].visible);
        assert_eq!(overlays[4].anchors.len(), 2);
        assert_eq!(overlays[6].anchors[1], point(1704067860000.0, 112.0));

        // 读入后重新写回当前版本信封，且可再次读入。
        let rewritten = serialize_overlays(&overlays).expect("rewrite legacy overlays");
        let value: serde_json::Value = serde_json::from_str(&rewritten).expect("rewritten json");
        assert_eq!(value["version"], serde_json::json!(OVERLAY_FORMAT_VERSION));
        assert_eq!(deserialize_overlays(&rewritten).expect("re-read"), overlays);
    }

    #[test]
    fn new_kinds_roundtrip_in_current_versioned_schema() {
        assert_eq!(OVERLAY_FORMAT_VERSION, 2);
        let new_overlays = sample_new_kinds();
        let mut combined = sample_old_kinds();
        combined.extend(new_overlays.iter().cloned());
        let json = serialize_overlays(&combined).expect("serialize old + new kinds");
        let value: serde_json::Value = serde_json::from_str(&json).expect("json value");
        assert_eq!(value["version"], serde_json::json!(OVERLAY_FORMAT_VERSION));
        assert_eq!(value["overlays"].as_array().map(Vec::len), Some(13));
        for name in [
            "HorizontalRay",
            "HorizontalSegment",
            "VerticalRay",
            "VerticalSegment",
            "StraightLine",
            "PriceLine",
        ] {
            assert!(
                value["overlays"]
                    .as_array()
                    .is_some_and(|items| items.iter().any(|item| item["kind"] == name)),
                "new kind name {name} appears in the current document"
            );
        }
        let decoded = deserialize_overlays(&json).expect("deserialize old + new kinds");
        assert_eq!(decoded, combined);
        assert_eq!(
            serialize_overlays(&decoded).expect("serialize decoded"),
            json,
            "new kinds roundtrip byte-for-byte in the current schema"
        );
        for (overlay, kind) in new_overlays.iter().zip([
            OverlayKind::HorizontalRay,
            OverlayKind::HorizontalSegment,
            OverlayKind::VerticalRay,
            OverlayKind::VerticalSegment,
            OverlayKind::StraightLine,
            OverlayKind::PriceLine,
        ]) {
            assert_eq!(overlay.kind, kind);
            assert_eq!(overlay.anchors.len(), kind.anchor_count());
            assert!(overlay.validate().is_ok());
        }
    }

    #[test]
    fn unknown_or_future_kind_names_fail_with_explicit_serde_unknown_variant() {
        let mut value =
            serde_json::to_value(OverlayEnvelope::new(sample_new_kinds())).expect("envelope value");
        value["overlays"][0]["kind"] = serde_json::json!("FutureOverlayKind");
        let error = deserialize_overlays(&value.to_string())
            .expect_err("unknown kind must not be silently dropped");
        assert!(matches!(error, OverlayEnvelopeError::Json(_)));
        let message = error.to_string();
        assert!(
            message.contains("unknown variant") && message.contains("FutureOverlayKind"),
            "unknown variant error must be explicit, got: {message}"
        );
    }

    #[test]
    fn new_kind_with_wrong_anchor_count_is_reported_as_invalid_overlay() {
        let valid = Overlay::new(
            OverlayId(77),
            OverlayKind::HorizontalRay,
            [point(1000.0, 10.0), point(2000.0, 10.0)],
        )
        .expect("valid horizontal ray");
        let mut value = serde_json::to_value(OverlayEnvelope::new(vec![valid])).expect("value");
        value["overlays"][0]["anchors"] = serde_json::json!([{"time_ms":1000.0,"price":10.0}]);
        let error =
            deserialize_overlays(&value.to_string()).expect_err("wrong anchor count must fail");
        match error {
            OverlayEnvelopeError::InvalidOverlay { index, source } => {
                assert_eq!(index, 0);
                assert!(matches!(
                    source,
                    klinegp_core::OverlayError::WrongAnchorCount {
                        kind: OverlayKind::HorizontalRay,
                        expected: 2,
                        got: 1
                    }
                ));
            }
            other => panic!("expected InvalidOverlay, got {other:?}"),
        }

        let mut price_line =
            Overlay::new(OverlayId(78), OverlayKind::PriceLine, [point(1000.0, 10.0)])
                .expect("valid price line");
        price_line.anchors.push(point(2000.0, 11.0));
        assert!(matches!(
            price_line.validate(),
            Err(klinegp_core::OverlayError::WrongAnchorCount {
                kind: OverlayKind::PriceLine,
                expected: 1,
                got: 2
            })
        ));
    }
}

#[cfg(test)]
mod text_tests {
    use super::*;
    use klinegp_core::{DataPoint, OverlayKind};

    fn point(time_ms: f64, price: f64) -> DataPoint {
        DataPoint { time_ms, price }
    }

    #[test]
    fn annotation_and_tag_text_roundtrip_and_omit_fields_for_fixed_tools() {
        assert_eq!(OVERLAY_FORMAT_VERSION, 2);
        let annotation = Overlay::new(
            OverlayId(201),
            OverlayKind::SimpleAnnotation,
            [point(1_704_067_200_000.0, 101.25)],
        )
        .expect("annotation placeholder")
        .with_text("盘前高点 A1");
        let tag = Overlay::new(
            OverlayId(202),
            OverlayKind::SimpleTag,
            [point(1_704_067_260_000.0, 102.5)],
        )
        .expect("tag placeholder")
        .with_text("突破 / 压力");
        let overlays = vec![annotation.clone(), tag.clone()];
        let json = serialize_overlays(&overlays).expect("serialize text overlays");
        let value: serde_json::Value = serde_json::from_str(&json).expect("json value");
        assert_eq!(value["version"], serde_json::json!(OVERLAY_FORMAT_VERSION));
        assert_eq!(value["overlays"].as_array().map(Vec::len), Some(2));
        assert_eq!(
            value["overlays"][0]["kind"],
            serde_json::json!("SimpleAnnotation")
        );
        assert_eq!(
            value["overlays"][0]["text"],
            serde_json::json!("盘前高点 A1")
        );
        assert_eq!(value["overlays"][1]["kind"], serde_json::json!("SimpleTag"));
        assert_eq!(
            value["overlays"][1]["text"],
            serde_json::json!("突破 / 压力")
        );
        assert_eq!(
            value["overlays"][0]["anchors"].as_array().map(Vec::len),
            Some(1)
        );
        assert_eq!(
            value["overlays"][1]["anchors"].as_array().map(Vec::len),
            Some(1)
        );
        assert_eq!(
            deserialize_overlays(&json).expect("deserialize text overlays"),
            overlays
        );
        assert_eq!(
            serialize_overlays(&deserialize_overlays(&json).expect("decoded"))
                .expect("reserialize"),
            json,
            "custom CJK text roundtrips byte-for-byte in the current envelope"
        );

        let trend = Overlay::new(
            OverlayId(203),
            OverlayKind::TrendLine,
            [point(1000.0, 10.0), point(2000.0, 11.0)],
        )
        .expect("fixed overlay");
        let trend_json = serde_json::to_value(&trend).expect("trend value");
        assert!(
            trend_json.get("text").is_none(),
            "None text stays absent for old tools"
        );
        let plain_envelope = serialize_overlays(std::slice::from_ref(&trend)).expect("envelope");
        let plain_value: serde_json::Value = serde_json::from_str(&plain_envelope).expect("value");
        assert!(plain_value["overlays"][0].get("text").is_none());
    }

    #[test]
    fn missing_or_invalid_text_is_rejected_atomically_with_typed_error() {
        let annotation = Overlay::new(
            OverlayId(211),
            OverlayKind::SimpleAnnotation,
            [point(1000.0, 10.0)],
        )
        .expect("valid annotation");
        let mut value =
            serde_json::to_value(OverlayEnvelope::new(vec![annotation])).expect("value");
        value["overlays"][0]
            .as_object_mut()
            .expect("object")
            .remove("text");
        let error = deserialize_overlays(&value.to_string())
            .expect_err("missing text must fail validation");
        assert!(matches!(
            error,
            OverlayEnvelopeError::InvalidOverlay {
                index: 0,
                source: klinegp_core::OverlayError::InvalidText {
                    kind: OverlayKind::SimpleAnnotation
                }
            }
        ));

        let tag = Overlay::new(
            OverlayId(212),
            OverlayKind::SimpleTag,
            [point(1000.0, 10.0)],
        )
        .expect("valid tag");
        let mut value = serde_json::to_value(OverlayEnvelope::new(vec![tag])).expect("value");
        value["overlays"][0]["text"] = serde_json::json!("line one\nline two");
        let error = deserialize_overlays(&value.to_string()).expect_err("multiline must fail");
        assert!(matches!(
            error,
            OverlayEnvelopeError::InvalidOverlay {
                index: 0,
                source: klinegp_core::OverlayError::InvalidText {
                    kind: OverlayKind::SimpleTag
                }
            }
        ));

        let trend = Overlay::new(
            OverlayId(213),
            OverlayKind::TrendLine,
            [point(1000.0, 10.0), point(2000.0, 11.0)],
        )
        .expect("trend");
        let mut value = serde_json::to_value(OverlayEnvelope::new(vec![trend])).expect("value");
        value["overlays"][0]["text"] = serde_json::json!("not allowed");
        let error =
            deserialize_overlays(&value.to_string()).expect_err("fixed tool with text must fail");
        assert!(matches!(
            error,
            OverlayEnvelopeError::InvalidOverlay {
                index: 0,
                source: klinegp_core::OverlayError::UnexpectedText {
                    kind: OverlayKind::TrendLine
                }
            }
        ));
    }
}
