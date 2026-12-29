//! `IndicatorSnapshot` / `IndicatorSnapshotSpec` / `IndicatorOutputSnapshot` 的快照构造与 serde 测试。

use std::sync::Arc;

use klinegp_core::indicator::{
    Indicator, IndicatorBuildError, IndicatorCatalog, IndicatorDefId, IndicatorDefinition,
    IndicatorId, IndicatorKey, IndicatorKind, IndicatorOutputSnapshot, IndicatorOutputStyle,
    IndicatorParamSpec, IndicatorParams, IndicatorSet, IndicatorSnapshot, IndicatorSnapshotSpec,
    IndicatorSpec, IndicatorState, OutputColor, OutputDraw, OutputId, OutputSpec,
};
use klinegp_core::{Bar, Color, CustomIndicatorKey, PaneId, YAxisId};

const CUSTOM_DEF_ID: &str = "acme.snapshot-dual";

const CUSTOM_PARAMS: [IndicatorParamSpec; 1] = [IndicatorParamSpec::decimal("系数", 1.0, 0.5, 4.0)];

struct DualLineIndicator {
    scale: f64,
    outputs: Vec<OutputSpec>,
}

impl Indicator for DualLineIndicator {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        0
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(DualLineState {
            scale: self.scale,
            bar_index: 0,
        })
    }
}

struct DualLineState {
    scale: f64,
    bar_index: usize,
}

impl IndicatorState for DualLineState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        out[0] = bar.close * self.scale;
        out[1] = bar.close * self.scale + self.bar_index as f64;
        self.bar_index += 1;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            scale: self.scale,
            bar_index: self.bar_index,
        })
    }
}

struct DualLineDef;

impl IndicatorDefinition for DualLineDef {
    fn id(&self) -> &str {
        CUSTOM_DEF_ID
    }

    fn name(&self) -> &str {
        "DUAL_SCALE"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &CUSTOM_PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let scale = params
            .as_slice()
            .first()
            .copied()
            .ok_or_else(|| IndicatorBuildError::invalid("missing scale"))?;
        Ok(Box::new(DualLineIndicator {
            scale,
            outputs: vec![
                OutputSpec {
                    id: OutputId(0),
                    name: "FAST".into(),
                    draw: OutputDraw::Line,
                    color: OutputColor::Palette(0),
                },
                OutputSpec {
                    id: OutputId(1),
                    name: "OFFSET".into(),
                    draw: OutputDraw::Line,
                    color: OutputColor::Palette(1),
                },
            ],
        }))
    }
}

fn custom_catalog() -> IndicatorCatalog {
    let mut builder = IndicatorCatalog::builder();
    builder
        .register(Arc::new(DualLineDef))
        .expect("dual line definition registers");
    builder.build()
}

fn custom_style_color() -> Color {
    Color {
        r: 12,
        g: 34,
        b: 56,
        a: 255,
    }
}

#[test]
fn builtin_snapshot_captures_spec_pane_axis_and_outputs() {
    let mut set = IndicatorSet::new();
    let id = IndicatorId(11);
    assert!(set.add_with_axis(
        id,
        PaneId(2),
        IndicatorKey::macd(12, 26, 9),
        Some(YAxisId(4)),
    ));
    assert!(set.set_visible(id, 1, false));

    let entry = set.entry(id).unwrap();
    let snap = IndicatorSnapshot::from_entry(entry);
    let from_trait: IndicatorSnapshot = entry.into();

    assert_eq!(snap, from_trait);
    assert_eq!(
        snap.spec,
        IndicatorSnapshotSpec::Builtin {
            kind: IndicatorKind::Macd,
            params: vec![12.0, 26.0, 9.0],
        }
    );
    assert_eq!(snap.pane, PaneId(2));
    assert_eq!(snap.y_axis_id, Some(YAxisId(4)));
    assert_eq!(snap.outputs_len(), entry.outputs().len());
    assert_eq!(snap.outputs_len(), 3);
    for index in 0..snap.outputs_len() {
        assert_eq!(snap.is_visible(index), entry.is_visible(index));
        assert_eq!(snap.output_style(index), entry.output_style(index));
    }
    assert!(!snap.is_visible(1));
    assert_eq!(snap.spec.to_indicator_spec(), *entry.spec());
    assert_eq!(snap.spec.builtin_key(), Some(IndicatorKey::macd(12, 26, 9)));

    // 根模块再导出与 indicator 模块路径指向同一类型。
    let root_snap: klinegp_core::IndicatorSnapshot = snap.clone();
    let root_spec: klinegp_core::IndicatorSnapshotSpec = snap.spec.clone();
    let root_output: klinegp_core::IndicatorOutputSnapshot = snap.outputs[0];
    assert_eq!(root_snap, snap);
    assert_eq!(root_spec, snap.spec);
    assert_eq!(root_output, snap.outputs[0]);
}

#[test]
fn custom_snapshot_roundtrips_spec_and_json() {
    let catalog = custom_catalog();
    let key = CustomIndicatorKey::new(CUSTOM_DEF_ID, [2.5]);
    let runtime = catalog.build(&key).expect("catalog builds custom runtime");

    let mut set = IndicatorSet::new();
    let id = IndicatorId(21);
    assert!(set.add_runtime_with_axis(id, PaneId(1), runtime, Some(YAxisId(3))));

    let entry = set.entry(id).unwrap();
    let snap = IndicatorSnapshot::from_entry(entry);
    assert_eq!(
        snap.spec,
        IndicatorSnapshotSpec::Custom {
            definition: IndicatorDefId::from(CUSTOM_DEF_ID),
            params: vec![2.5],
        }
    );
    assert_eq!(snap.pane, PaneId(1));
    assert_eq!(snap.y_axis_id, Some(YAxisId(3)));
    assert_eq!(snap.spec.builtin_key(), None);
    assert_eq!(snap.spec.to_indicator_spec(), *entry.spec());
    assert_eq!(snap.outputs_len(), entry.outputs().len());

    let json = serde_json::to_string(&snap).unwrap();
    assert!(json.contains("\"type\":\"custom\""), "JSON: {json}");
    assert!(json.contains("\"definition\""), "JSON: {json}");
    assert!(json.contains(CUSTOM_DEF_ID), "JSON: {json}");
    let decoded: IndicatorSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, snap);
    assert_eq!(decoded.spec.to_indicator_spec(), *entry.spec());
}

#[test]
fn default_snapshot_json_omits_style_and_uses_serde_defaults() {
    let mut set = IndicatorSet::new();
    let id = IndicatorId(1);
    assert!(set.add(id, PaneId(0), IndicatorKey::ma(20)));

    let snap = IndicatorSnapshot::from_entry(set.entry(id).unwrap());
    let json = serde_json::to_string(&snap).unwrap();
    assert!(!json.contains("style"), "默认样式不应写入 JSON: {json}");

    // `y_axis_id` 标注为 `#[serde(default)]`（未加 skip_serializing_if）：None 序列化为 null，缺失时反序列化为 None。
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(value["y_axis_id"].is_null(), "JSON: {json}");
    for output_value in value["outputs"].as_array().unwrap() {
        assert_eq!(output_value["visible"], serde_json::Value::Bool(true));
        assert!(output_value.get("style").is_none());
    }
    assert_eq!(
        serde_json::from_str::<IndicatorSnapshot>(&json).unwrap(),
        snap
    );

    // `{}` 反序列化时 visible 必须默认为 true（而非 bool 默认的 false）。
    let output_default: IndicatorOutputSnapshot = serde_json::from_str("{}").unwrap();
    assert!(output_default.visible);
    assert_eq!(output_default.style, None);
    assert_eq!(output_default, IndicatorOutputSnapshot::default());

    // 缺失 y_axis_id / outputs 字段也能按 serde default 还原。
    let minimal_json = r#"{"spec":{"type":"builtin","kind":"ma","params":[20.0]},"pane":0}"#;
    let minimal: IndicatorSnapshot = serde_json::from_str(minimal_json).unwrap();
    assert_eq!(minimal.y_axis_id, None);
    assert_eq!(minimal.outputs_len(), 0);
    assert!(!minimal.is_visible(0));
    assert_eq!(minimal.output_style(0), IndicatorOutputStyle::default());
}

#[test]
fn partial_style_and_visibility_only_write_non_default_style() {
    let mut set = IndicatorSet::new();
    let id = IndicatorId(5);
    assert!(set.add(id, PaneId(0), IndicatorKey::boll(20, 2.0)));

    let override_style = IndicatorOutputStyle {
        color: Some(custom_style_color()),
        line_width: Some(2.5),
    };
    assert!(set.set_output_style(id, 1, override_style));
    assert!(set.set_visible(id, 2, false));

    let snap = IndicatorSnapshot::from_entry(set.entry(id).unwrap());
    assert_eq!(snap.outputs_len(), 3);
    assert_eq!(snap.outputs[1].style, Some(override_style));
    assert_eq!(snap.outputs[0].style, None);
    assert_eq!(snap.outputs[2].style, None);

    let json = serde_json::to_string(&snap).unwrap();
    assert_eq!(
        json.matches("\"style\"").count(),
        1,
        "只有被覆盖的输出应包含 style 字段: {json}"
    );
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(value["outputs"][0].get("style").is_none());
    assert!(value["outputs"][2].get("style").is_none());
    assert_eq!(value["outputs"][1]["style"]["line_width"], 2.5);

    assert!(snap.is_visible(0));
    assert!(snap.is_visible(1));
    assert!(!snap.is_visible(2));
    assert_eq!(snap.output_style(1), override_style);
    assert_eq!(snap.output_style(0), IndicatorOutputStyle::default());
    assert_eq!(snap.output_style(99), IndicatorOutputStyle::default());
    assert!(!snap.is_visible(99));

    let decoded: IndicatorSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, snap);
}

#[test]
fn explicit_visible_false_in_json_is_not_overwritten_by_default() {
    let output: IndicatorOutputSnapshot = serde_json::from_str(r#"{"visible":false}"#).unwrap();
    assert!(!output.visible);
    assert_eq!(output.style, None);

    let json = r#"{
        "spec": {"type": "builtin", "kind": "boll", "params": [20.0, 2.0]},
        "pane": 3,
        "y_axis_id": 7,
        "outputs": [
            {"visible": false},
            {"visible": true, "style": {"line_width": 1.75}}
        ]
    }"#;
    let snap: IndicatorSnapshot = serde_json::from_str(json).unwrap();
    assert!(!snap.is_visible(0));
    assert!(snap.is_visible(1));
    assert_eq!(snap.y_axis_id, Some(YAxisId(7)));
    assert_eq!(
        snap.output_style(1),
        IndicatorOutputStyle {
            color: None,
            line_width: Some(1.75),
        }
    );

    let encoded = serde_json::to_string(&snap).unwrap();
    assert!(encoded.contains("\"visible\":false"), "JSON: {encoded}");
    assert_eq!(
        serde_json::from_str::<IndicatorSnapshot>(&encoded).unwrap(),
        snap
    );
}

#[test]
fn explicit_empty_style_object_deserializes_and_reserializes_as_empty_object() {
    let json = r#"{
        "spec": {"type": "builtin", "kind": "ma", "params": [20.0]},
        "pane": 0,
        "outputs": [{"style": {}}]
    }"#;
    let snap: IndicatorSnapshot = serde_json::from_str(json).unwrap();
    assert_eq!(snap.outputs[0].style, Some(IndicatorOutputStyle::default()));
    assert!(snap.is_visible(0));
    assert_eq!(snap.output_style(0), IndicatorOutputStyle::default());

    // Some(default) 与 None 在结构相等上不同，但 output_style 读取等价。
    let none_style_snap = IndicatorSnapshot {
        spec: snap.spec.clone(),
        pane: snap.pane,
        y_axis_id: snap.y_axis_id,
        outputs: vec![IndicatorOutputSnapshot::default()],
    };
    assert_ne!(snap, none_style_snap);
    assert_eq!(snap.output_style(0), none_style_snap.output_style(0));

    // 显式给出的空对象 style 重序列化后仍保留为 "style":{}（不被 skip_serializing_if 省略）。
    let encoded = serde_json::to_string(&snap).unwrap();
    assert!(encoded.contains(r#""style":{}"#), "JSON: {encoded}");
    assert_eq!(
        serde_json::from_str::<IndicatorSnapshot>(&encoded).unwrap(),
        snap
    );

    // 快照反序列化不校验线宽范围：超界 line_width 可反序列化，但写回 IndicatorSet 时被拒绝。
    let out_of_range_json = r#"{
        "spec": {"type": "builtin", "kind": "ma", "params": [20.0]},
        "pane": 0,
        "outputs": [{"style": {"line_width": 99.0}}]
    }"#;
    let out_of_range_snap: IndicatorSnapshot = serde_json::from_str(out_of_range_json).unwrap();
    assert_eq!(out_of_range_snap.output_style(0).line_width, Some(99.0));
    let mut set = IndicatorSet::new();
    let id = IndicatorId(77);
    assert!(set.add(id, PaneId(0), IndicatorKey::ma(20)));
    assert!(!set.set_output_style(id, 0, out_of_range_snap.output_style(0)));
}

#[test]
fn indicator_set_snapshots_follow_entries_order() {
    let empty = IndicatorSet::new();
    assert!(empty.snapshots().is_empty());

    let catalog = custom_catalog();
    let mut set = IndicatorSet::new();
    assert!(set.add(IndicatorId(30), PaneId(4), IndicatorKey::rsi(&[6, 12, 24])));
    assert!(set.add(IndicatorId(10), PaneId(0), IndicatorKey::ma(5)));
    let custom_runtime = catalog
        .build(&CustomIndicatorKey::new(CUSTOM_DEF_ID, [1.5]))
        .unwrap();
    assert!(set.add_runtime_with_axis(IndicatorId(20), PaneId(1), custom_runtime, None));
    assert!(set.set_visible(IndicatorId(30), 2, false));

    let snapshots = set.snapshots();
    assert_eq!(snapshots.len(), set.entries().len());
    assert_eq!(snapshots.len(), 3);
    for (snapshot, entry) in snapshots.iter().zip(set.entries()) {
        assert_eq!(*snapshot, IndicatorSnapshot::from_entry(entry));
        assert_eq!(snapshot.pane, entry.pane());
        assert_eq!(snapshot.y_axis_id, entry.y_axis_id());
        assert_eq!(snapshot.spec.to_indicator_spec(), *entry.spec());
    }
    // 顺序与插入（entries）顺序一致，而非按 IndicatorId 数值排序。
    assert!(matches!(
        snapshots[0].spec,
        IndicatorSnapshotSpec::Builtin {
            kind: IndicatorKind::Rsi,
            ..
        }
    ));
    assert!(matches!(
        snapshots[2].spec,
        IndicatorSnapshotSpec::Custom { .. }
    ));
}

#[test]
fn snapshot_spec_from_and_to_indicator_spec_conversions() {
    let builtin = IndicatorSpec::Builtin(IndicatorKey::boll(20, 2.0));
    let from_method = IndicatorSnapshotSpec::from_indicator_spec(&builtin);
    let from_trait = IndicatorSnapshotSpec::from(&builtin);
    assert_eq!(from_method, from_trait);
    assert_eq!(
        from_method,
        IndicatorSnapshotSpec::Builtin {
            kind: IndicatorKind::Boll,
            params: vec![20.0, 2.0],
        }
    );
    assert_eq!(from_method.builtin_key(), Some(IndicatorKey::boll(20, 2.0)));
    assert_eq!(from_method.to_indicator_spec(), builtin);

    let builtin_json = serde_json::to_string(&from_method).unwrap();
    assert!(builtin_json.contains("\"type\":\"builtin\""));
    assert!(builtin_json.contains("\"kind\":\"boll\""));
    assert_eq!(
        serde_json::from_str::<IndicatorSnapshotSpec>(&builtin_json).unwrap(),
        from_method
    );

    let custom = IndicatorSpec::Custom(CustomIndicatorKey::new(CUSTOM_DEF_ID, [1.25, 2.5]));
    // params 长度与定义参数数不同也应原样保留（合法性留给构建时校验）。
    let custom_snap_spec = IndicatorSnapshotSpec::from_indicator_spec(&custom);
    assert_eq!(
        custom_snap_spec.builtin_key(),
        None,
        "自定义指标不返回内置 key"
    );
    assert_eq!(custom_snap_spec.to_indicator_spec(), custom);
    assert_eq!(
        IndicatorSnapshotSpec::from(&custom).to_indicator_spec(),
        custom
    );
}

#[test]
fn out_of_bounds_queries_degrade_like_entry() {
    let mut set = IndicatorSet::new();
    let id = IndicatorId(8);
    assert!(set.add(id, PaneId(0), IndicatorKey::ma(10)));
    assert!(set.set_visible(id, 0, false));

    let entry = set.entry(id).unwrap();
    let snap = IndicatorSnapshot::from_entry(entry);
    for index in [0, 1, 2, 99, usize::MAX] {
        assert_eq!(snap.is_visible(index), entry.is_visible(index));
        assert_eq!(snap.output_style(index), entry.output_style(index));
    }

    // 手工构造 outputs 长度小于实际指标的快照时也不 panic，越界语义与 Entry 一致。
    let short_snap = IndicatorSnapshot {
        spec: snap.spec.clone(),
        pane: snap.pane,
        y_axis_id: None,
        outputs: Vec::new(),
    };
    assert_eq!(short_snap.outputs_len(), 0);
    assert!(!short_snap.is_visible(0));
    assert_eq!(short_snap.output_style(0), IndicatorOutputStyle::default());
}

#[test]
fn output_snapshot_from_entry_output_and_manual_default() {
    assert_eq!(
        IndicatorOutputSnapshot::default(),
        IndicatorOutputSnapshot {
            visible: true,
            style: None,
        }
    );

    let mut set = IndicatorSet::new();
    let id = IndicatorId(42);
    assert!(set.add(id, PaneId(0), IndicatorKey::boll(20, 2.0)));
    assert!(set.set_visible(id, 0, false));
    let width_only = IndicatorOutputStyle {
        color: None,
        line_width: Some(3.0),
    };
    assert!(set.set_output_style(id, 1, width_only));

    let entry = set.entry(id).unwrap();
    let hidden_default = IndicatorOutputSnapshot::from_entry_output(entry, 0);
    assert_eq!(
        hidden_default,
        IndicatorOutputSnapshot {
            visible: false,
            style: None,
        }
    );
    assert_eq!(
        serde_json::to_string(&hidden_default).unwrap(),
        r#"{"visible":false}"#
    );

    assert_eq!(
        IndicatorOutputSnapshot::from_entry_output(entry, 1),
        IndicatorOutputSnapshot {
            visible: true,
            style: Some(width_only),
        }
    );
    assert_eq!(
        IndicatorOutputSnapshot::from_entry_output(entry, 2),
        IndicatorOutputSnapshot::default()
    );
}
