//! 事件标记公共模型与校验：字符边界、空文本、控制字符、锚点有限性、颜色/形状/pane 与重复 id。

use klinegp_core::{
    ChartMarker, Color, MarkerAnchor, MarkerAnchorField, MarkerDetail, MarkerError, MarkerId,
    MarkerShape, MarkerSide, MarkerStyle, MarkerTextField, OverlayColor, PaneId, validate_markers,
};
use serde_json::json;

fn anchor() -> MarkerAnchor {
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    }
}

fn marker(id: u64, label: impl Into<String>) -> ChartMarker {
    ChartMarker::new(MarkerId(id), anchor(), label).expect("valid marker")
}

fn detail(title: Option<&str>, summary: Option<&str>, lines: &[&str]) -> MarkerDetail {
    MarkerDetail {
        title: title.map(str::to_owned),
        summary: summary.map(str::to_owned),
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
    }
}

fn style(color: OverlayColor, shape: MarkerShape) -> MarkerStyle {
    MarkerStyle { color, shape }
}

#[test]
fn label_boundaries_and_whitespace_are_exact() {
    assert!(marker(1, "字".repeat(32)).validate().is_ok());
    assert_eq!(
        ChartMarker::new(MarkerId(2), anchor(), "字".repeat(33)),
        Err(MarkerError::TextTooLong {
            field: MarkerTextField::Label,
            max_chars: 32,
        })
    );
    assert_eq!(
        ChartMarker::new(MarkerId(3), anchor(), "   "),
        Err(MarkerError::InvalidLabel)
    );
    assert_eq!(
        ChartMarker::new(MarkerId(4), anchor(), ""),
        Err(MarkerError::InvalidLabel)
    );
    assert_eq!(
        ChartMarker::new(MarkerId(5), anchor(), "a\nb"),
        Err(MarkerError::InvalidLabel)
    );
    assert_eq!(
        ChartMarker::new(MarkerId(6), anchor(), "a\tb"),
        Err(MarkerError::InvalidLabel)
    );
    assert_eq!(
        ChartMarker::new(MarkerId(7), anchor(), " 买 ")
            .unwrap()
            .label,
        " 买 ",
        "valid text is preserved verbatim (not trimmed)"
    );
}

#[test]
fn detail_text_boundaries_and_non_empty_rule() {
    let title64 = "题".repeat(64);
    let title65 = "题".repeat(65);
    assert!(
        marker(1, "A")
            .with_detail(detail(Some(&title64), None, &[]))
            .validate()
            .is_ok()
    );
    assert_eq!(
        marker(2, "A")
            .with_detail(detail(Some(&title65), None, &[]))
            .validate(),
        Err(MarkerError::TextTooLong {
            field: MarkerTextField::Title,
            max_chars: 64,
        })
    );

    let summary120 = "摘".repeat(120);
    let summary121 = "摘".repeat(121);
    assert!(
        marker(3, "A")
            .with_detail(detail(None, Some(&summary120), &[]))
            .validate()
            .is_ok()
    );
    assert_eq!(
        marker(4, "A")
            .with_detail(detail(None, Some(&summary121), &[]))
            .validate(),
        Err(MarkerError::TextTooLong {
            field: MarkerTextField::Summary,
            max_chars: 120,
        })
    );

    let line160 = "行".repeat(160);
    let line161 = "行".repeat(161);
    let eight = vec![line160.as_str(); 8];
    assert!(
        marker(5, "A")
            .with_detail(detail(None, None, &eight))
            .validate()
            .is_ok()
    );
    assert_eq!(
        marker(6, "A")
            .with_detail(detail(None, None, &[line161.as_str()]))
            .validate(),
        Err(MarkerError::TextTooLong {
            field: MarkerTextField::DetailLine,
            max_chars: 160,
        })
    );

    let nine = vec!["x"; 9];
    assert_eq!(
        marker(7, "A")
            .with_detail(detail(None, None, &nine))
            .validate(),
        Err(MarkerError::InvalidDetail)
    );
    assert_eq!(
        marker(8, "A")
            .with_detail(detail(None, None, &[""]))
            .validate(),
        Err(MarkerError::InvalidDetail)
    );
    assert_eq!(
        marker(9, "A")
            .with_detail(detail(Some(" "), None, &[]))
            .validate(),
        Err(MarkerError::InvalidDetail)
    );
    assert_eq!(
        marker(10, "A")
            .with_detail(detail(None, None, &[]))
            .validate(),
        Err(MarkerError::InvalidDetail)
    );
    // 只要 detail 至少有一个非空项就合法，lines 可以为空。
    assert!(
        marker(11, "A")
            .with_detail(detail(Some("标题"), None, &[]))
            .validate()
            .is_ok()
    );
}

#[test]
fn style_color_shape_and_pane_defaults_are_validated() {
    // 默认样式 = Palette(0) + Bubble；ChartMarker::new 默认 pane = PaneId(0)。
    assert_eq!(
        MarkerStyle::default(),
        style(OverlayColor::Palette(0), MarkerShape::Bubble)
    );
    assert_eq!(MarkerShape::default(), MarkerShape::Bubble);
    let base = marker(1, "A");
    assert_eq!(base.pane, PaneId(0));
    assert_eq!(base.style, MarkerStyle::default());
    assert_eq!(base.clone().with_pane(PaneId(2)).pane, PaneId(2));
    assert_eq!(
        base.with_pane(PaneId(2)).with_pane(PaneId(0)).pane,
        PaneId(0),
        "with_pane replaces the pane"
    );

    // 调色板 0..8 合法；8 与 255 返回 InvalidColorIndex。
    for index in 0..8u8 {
        let valid = style(OverlayColor::Palette(index), MarkerShape::Bubble);
        assert_eq!(valid.validate(), Ok(()), "palette {index}");
        assert_eq!(
            marker(1, "A").with_style(valid).validate(),
            valid.validate(),
            "ChartMarker::validate must report the same result as MarkerStyle::validate"
        );
    }
    for index in [8u8, 255] {
        let invalid = style(OverlayColor::Palette(index), MarkerShape::Bubble);
        assert_eq!(
            invalid.validate(),
            Err(MarkerError::InvalidColorIndex { color_index: index })
        );
        assert_eq!(
            marker(1, "A").with_style(invalid).validate(),
            invalid.validate(),
            "ChartMarker::validate maps the style error unchanged"
        );
    }

    // 自定义 RGBA 直接合法，形状不影响颜色校验。
    let custom = OverlayColor::Custom(Color {
        r: 1,
        g: 2,
        b: 3,
        a: 4,
    });
    for shape in [MarkerShape::Bubble, MarkerShape::Dot, MarkerShape::Flag] {
        let valid = style(custom, shape);
        assert_eq!(valid.validate(), Ok(()), "shape {shape:?}");
        assert_eq!(
            marker(1, "A").with_style(valid).validate(),
            valid.validate()
        );
    }
    let custom_with_bad_shape = style(OverlayColor::Palette(8), MarkerShape::Flag);
    assert_eq!(
        custom_with_bad_shape.validate(),
        Err(MarkerError::InvalidColorIndex { color_index: 8 })
    );
}

#[test]
fn color_index_and_anchor_finiteness_are_validated() {
    let valid = marker(1, "A").with_style(style(OverlayColor::Palette(7), MarkerShape::Bubble));
    assert!(valid.validate().is_ok());
    let invalid = marker(2, "A").with_style(style(OverlayColor::Palette(8), MarkerShape::Bubble));
    assert_eq!(
        invalid.validate(),
        Err(MarkerError::InvalidColorIndex { color_index: 8 })
    );

    let bad_time = ChartMarker::new(
        MarkerId(3),
        MarkerAnchor::Bar {
            time_ms: f64::NAN,
            side: MarkerSide::Below,
        },
        "A",
    );
    assert_eq!(
        bad_time,
        Err(MarkerError::NonFiniteAnchor {
            field: MarkerAnchorField::TimeMs,
        })
    );

    let bad_price = ChartMarker::new(
        MarkerId(4),
        MarkerAnchor::Point {
            time_ms: 1.0,
            price: f64::INFINITY,
            side: MarkerSide::Above,
        },
        "A",
    );
    assert_eq!(
        bad_price,
        Err(MarkerError::NonFiniteAnchor {
            field: MarkerAnchorField::Price,
        })
    );
}

#[test]
fn list_validation_rejects_duplicate_ids_after_per_field_validation() {
    let one = marker(1, "A");
    let two = marker(2, "B");
    assert!(validate_markers(&[one.clone(), two.clone()]).is_ok());
    assert_eq!(
        validate_markers(&[one.clone(), two, marker(1, "C")]),
        Err(MarkerError::DuplicateId { id: MarkerId(1) })
    );
    // 逐项字段错误优先于后面的重复检查。
    let invalid = marker(3, "A").with_style(style(OverlayColor::Palette(8), MarkerShape::Bubble));
    assert_eq!(
        validate_markers(&[invalid, marker(3, "B")]),
        Err(MarkerError::InvalidColorIndex { color_index: 8 })
    );
}

#[test]
fn builder_does_not_swallow_invalid_style_or_detail() {
    let with_bad_style =
        marker(1, "A").with_style(style(OverlayColor::Palette(8), MarkerShape::Bubble));
    assert!(with_bad_style.validate().is_err());
    let with_bad_detail = marker(2, "A").with_detail(detail(None, None, &[]));
    assert_eq!(with_bad_detail.validate(), Err(MarkerError::InvalidDetail));
}

#[test]
fn marker_serde_roundtrip_and_unknown_fields_rejected() {
    let custom = OverlayColor::Custom(Color {
        r: 1,
        g: 2,
        b: 3,
        a: 4,
    });
    let point_marker = ChartMarker::new(
        MarkerId(7),
        MarkerAnchor::Point {
            time_ms: 1_704_067_200_000.0,
            price: 123.5,
            side: MarkerSide::Below,
        },
        "Point",
    )
    .expect("valid point marker")
    .with_pane(PaneId(2))
    .with_style(style(custom, MarkerShape::Flag))
    .with_detail(detail(Some("标题"), Some("摘要"), &["第一行", "第二行"]));
    let bar_marker = ChartMarker::new(
        MarkerId(5),
        MarkerAnchor::Bar {
            time_ms: 1_704_067_260_000.0,
            side: MarkerSide::Above,
        },
        "Bar",
    )
    .expect("valid bar marker")
    .with_style(style(OverlayColor::Palette(2), MarkerShape::Dot));
    let markers = vec![point_marker, bar_marker];

    let value = serde_json::to_value(&markers).expect("serialize markers");
    // id 与 pane 是数字；style 只有 color 与 shape，不输出旧 color_index。
    assert!(value[0]["id"].is_u64(), "id must be a number");
    assert_eq!(value[0]["id"], 7);
    assert!(value[0]["pane"].is_u64(), "pane must be a number");
    assert_eq!(value[0]["pane"], 2);
    assert_eq!(value[1]["pane"], 0);
    let first_style = value[0]["style"].as_object().expect("style object");
    assert_eq!(
        first_style.len(),
        2,
        "style must contain only color and shape"
    );
    assert!(first_style.contains_key("color"));
    assert!(first_style.contains_key("shape"));
    assert!(!first_style.contains_key("color_index"));
    assert_eq!(value[0]["style"]["shape"], "flag");
    assert_eq!(value[1]["style"]["shape"], "dot");
    assert_eq!(
        value[0]["style"]["color"],
        json!({"custom": {"r": 1, "g": 2, "b": 3, "a": 4}})
    );
    assert_eq!(value[1]["style"]["color"], json!({"palette": 2}));
    assert_eq!(value[0]["anchor"]["point"]["side"], "below");
    assert_eq!(value[1]["anchor"]["bar"]["side"], "above");
    assert_eq!(value[0]["detail"]["lines"][1], "第二行");

    // 反序列化与原列表逐字段相等。
    let restored: Vec<ChartMarker> =
        serde_json::from_value(value.clone()).expect("deserialize markers");
    assert_eq!(restored, markers);

    // 顶层未知字段拒绝：ChartMarker / MarkerStyle / MarkerDetail。
    let mut chart_unknown = value.clone();
    chart_unknown[0]["extra"] = json!(1);
    assert!(
        serde_json::from_value::<Vec<ChartMarker>>(chart_unknown).is_err(),
        "ChartMarker must deny unknown fields"
    );
    let mut style_unknown = value.clone();
    style_unknown[0]["style"]["extra"] = json!(1);
    assert!(
        serde_json::from_value::<Vec<ChartMarker>>(style_unknown).is_err(),
        "MarkerStyle must deny unknown fields"
    );
    let mut detail_unknown = value.clone();
    detail_unknown[0]["detail"]["extra"] = json!(1);
    assert!(
        serde_json::from_value::<Vec<ChartMarker>>(detail_unknown).is_err(),
        "MarkerDetail must deny unknown fields"
    );
    let mut standalone_style = value[0]["style"].as_object().expect("style object").clone();
    standalone_style.insert("extra".to_owned(), json!(1));
    assert!(
        serde_json::from_value::<MarkerStyle>(serde_json::Value::Object(standalone_style)).is_err()
    );
    let mut standalone_detail = value[0]["detail"]
        .as_object()
        .expect("detail object")
        .clone();
    standalone_detail.insert("extra".to_owned(), json!(1));
    assert!(
        serde_json::from_value::<MarkerDetail>(serde_json::Value::Object(standalone_detail))
            .is_err()
    );

    // 未知枚举标签拒绝：shape / side / anchor 变体。
    let mut bad_shape = value.clone();
    bad_shape[0]["style"]["shape"] = json!("triangle");
    assert!(serde_json::from_value::<Vec<ChartMarker>>(bad_shape).is_err());
    let mut bad_side = value.clone();
    bad_side[0]["anchor"]["point"]["side"] = json!("sideways");
    assert!(serde_json::from_value::<Vec<ChartMarker>>(bad_side).is_err());
    let mut bad_anchor = value.clone();
    bad_anchor[0]["anchor"] = json!({"line": {"time_ms": 1.0, "side": "above"}});
    assert!(serde_json::from_value::<Vec<ChartMarker>>(bad_anchor).is_err());

    // 缺字段拒绝：ChartMarker 的 label/pane、MarkerStyle 的 color/shape、MarkerDetail 的 lines。
    let mut missing_label = value.clone();
    missing_label[0]
        .as_object_mut()
        .expect("marker object")
        .remove("label");
    assert!(serde_json::from_value::<Vec<ChartMarker>>(missing_label).is_err());
    let mut missing_pane = value.clone();
    missing_pane[0]
        .as_object_mut()
        .expect("marker object")
        .remove("pane");
    assert!(serde_json::from_value::<Vec<ChartMarker>>(missing_pane).is_err());
    let mut missing_color = value.clone();
    missing_color[0]["style"]
        .as_object_mut()
        .expect("style object")
        .remove("color");
    assert!(serde_json::from_value::<Vec<ChartMarker>>(missing_color).is_err());
    let mut missing_shape = value.clone();
    missing_shape[0]["style"]
        .as_object_mut()
        .expect("style object")
        .remove("shape");
    assert!(serde_json::from_value::<Vec<ChartMarker>>(missing_shape).is_err());
    let mut missing_lines = value.clone();
    missing_lines[0]["detail"]
        .as_object_mut()
        .expect("detail object")
        .remove("lines");
    assert!(serde_json::from_value::<Vec<ChartMarker>>(missing_lines).is_err());
}

#[test]
fn marker_anchor_struct_variants_reject_unknown_fields() {
    let bar = json!({"bar": {"time_ms": 1_704_067_200_000.0, "side": "above"}});
    let point =
        json!({"point": {"time_ms": 1_704_067_200_000.5, "price": 100.25, "side": "below"}});

    // 合法形状仍无损往返。
    assert_eq!(
        serde_json::from_value::<MarkerAnchor>(bar.clone()).expect("bar anchor"),
        MarkerAnchor::Bar {
            time_ms: 1_704_067_200_000.0,
            side: MarkerSide::Above,
        }
    );
    assert_eq!(
        serde_json::to_value(
            serde_json::from_value::<MarkerAnchor>(point.clone()).expect("point anchor")
        )
        .expect("serialize point anchor"),
        point
    );

    // Bar / Point 结构体变体内部的未知字段都必须拒绝。
    let mut bar_extra = bar.clone();
    bar_extra["bar"]["extra"] = json!(1);
    assert!(
        serde_json::from_value::<MarkerAnchor>(bar_extra).is_err(),
        "MarkerAnchor::Bar must deny unknown fields"
    );
    let mut point_extra = point.clone();
    point_extra["point"]["extra"] = json!(1);
    assert!(
        serde_json::from_value::<MarkerAnchor>(point_extra).is_err(),
        "MarkerAnchor::Point must deny unknown fields"
    );
    // 嵌套锚点在 ChartMarker 中也同样拒绝。
    let mut marker_value = serde_json::to_value(marker(8, "anchor")).expect("marker value");
    marker_value["anchor"]["bar"]["extra"] = json!(1);
    assert!(serde_json::from_value::<ChartMarker>(marker_value).is_err());
}
