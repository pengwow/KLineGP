//! marker_store v1 门面：严格 JSON 往返、版本与校验顺序。

use klinegp::{
    ChartMarker, Color, MARKER_FORMAT_VERSION, MarkerAnchor, MarkerAnchorField, MarkerDetail,
    MarkerEnvelope, MarkerEnvelopeError, MarkerError, MarkerId, MarkerShape, MarkerSide,
    MarkerStyle, OverlayColor, PaneId, deserialize_markers, serialize_markers,
};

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

fn sample() -> Vec<ChartMarker> {
    let custom = OverlayColor::Custom(Color {
        r: 10,
        g: 20,
        b: 30,
        a: 40,
    });
    let bubble = ChartMarker::new(
        MarkerId(5),
        MarkerAnchor::Bar {
            time_ms: 1_704_067_200_000.0,
            side: MarkerSide::Above,
        },
        "Earnings",
    )
    .expect("valid bubble marker")
    .with_pane(PaneId(2))
    .with_style(style(OverlayColor::Palette(2), MarkerShape::Bubble))
    .with_detail(detail(Some("Q4"), Some("After close"), &["Revenue"]));
    let dot = ChartMarker::new(
        MarkerId(7),
        MarkerAnchor::Point {
            time_ms: 1_704_067_260_000.5,
            price: 123.5,
            side: MarkerSide::Below,
        },
        "Dot",
    )
    .expect("valid dot marker")
    .with_pane(PaneId(1))
    .with_style(style(custom, MarkerShape::Dot));
    let flag = ChartMarker::new(
        MarkerId(9),
        MarkerAnchor::Bar {
            time_ms: 1_704_067_320_000.0,
            side: MarkerSide::Below,
        },
        "Flag",
    )
    .expect("valid flag marker")
    .with_pane(PaneId(0))
    .with_style(style(OverlayColor::Palette(3), MarkerShape::Flag))
    .with_detail(detail(
        Some("Flag title"),
        Some("Flag summary"),
        &["Line one", "Line two"],
    ));
    vec![bubble, dot, flag]
}

fn base_value() -> serde_json::Value {
    let json = serialize_markers(&sample()).expect("serialize sample markers");
    serde_json::from_str(&json).expect("valid json value")
}

fn assert_unknown_field_rejected(value: &serde_json::Value, what: &str) {
    match deserialize_markers(&value.to_string()) {
        Err(MarkerEnvelopeError::Json(error)) => {
            let message = error.to_string();
            assert!(
                message.contains("unknown field"),
                "{what}: expected unknown field error, got: {message}"
            );
        }
        other => panic!("{what}: expected Json unknown-field error, got {other:?}"),
    }
}

fn assert_missing_field_rejected(value: &serde_json::Value, what: &str) {
    match deserialize_markers(&value.to_string()) {
        Err(MarkerEnvelopeError::Json(error)) => {
            let message = error.to_string();
            assert!(
                message.contains("missing field"),
                "{what}: expected missing field error, got: {message}"
            );
        }
        other => panic!("{what}: expected Json missing-field error, got {other:?}"),
    }
}

#[test]
fn serialize_deserialize_roundtrip_and_wire_shape() {
    assert_eq!(MARKER_FORMAT_VERSION, 1);
    let markers = sample();
    let json = serialize_markers(&markers).expect("serialize markers");
    let value: serde_json::Value = serde_json::from_str(&json).expect("json value");

    // 顶层只有 version 与 markers。
    let top = value.as_object().expect("top object");
    assert_eq!(
        top.len(),
        2,
        "envelope must contain only version and markers"
    );
    assert_eq!(value["version"], serde_json::json!(1));
    assert_eq!(value["markers"].as_array().map(Vec::len), Some(3));

    // marker[0]：Bar 锚点、Palette 颜色、Bubble、完整 detail。
    let first = &value["markers"][0];
    let first_keys: Vec<&str> = first
        .as_object()
        .expect("marker object")
        .keys()
        .map(String::as_str)
        .collect();
    for key in ["id", "pane", "anchor", "label", "style", "detail"] {
        assert!(first_keys.contains(&key), "marker must contain {key}");
    }
    assert_eq!(first["id"], serde_json::json!(5));
    assert_eq!(first["pane"], serde_json::json!(2));
    assert_eq!(first["label"], serde_json::json!("Earnings"));
    assert_eq!(
        first["anchor"],
        serde_json::json!({"bar": {"time_ms": 1_704_067_200_000.0, "side": "above"}})
    );
    assert_eq!(
        first["style"],
        serde_json::json!({"color": {"palette": 2}, "shape": "bubble"})
    );
    assert_eq!(
        first["detail"],
        serde_json::json!({"title": "Q4", "summary": "After close", "lines": ["Revenue"]})
    );

    // marker[1]：Point 锚点、自定义颜色、Dot、无 detail。
    let second = &value["markers"][1];
    assert_eq!(second["pane"], serde_json::json!(1));
    assert_eq!(
        second["anchor"],
        serde_json::json!({"point": {
            "time_ms": 1_704_067_260_000.5,
            "price": 123.5,
            "side": "below"
        }})
    );
    assert_eq!(
        second["style"],
        serde_json::json!({"color": {"custom": {"r": 10, "g": 20, "b": 30, "a": 40}}, "shape": "dot"})
    );

    // marker[2]：Flag 与多行 detail。
    let third = &value["markers"][2];
    assert_eq!(third["style"]["shape"], serde_json::json!("flag"));
    assert_eq!(
        third["detail"],
        serde_json::json!({
            "title": "Flag title",
            "summary": "Flag summary",
            "lines": ["Line one", "Line two"]
        })
    );

    // 往返逐字段相等。
    let restored = deserialize_markers(&json).expect("deserialize markers");
    assert_eq!(restored, markers);
    assert_eq!(restored[0].pane, PaneId(2));
    assert_eq!(restored[1].anchor, markers[1].anchor);
    assert_eq!(restored[2].style, markers[2].style);
    assert_eq!(restored[2].detail, markers[2].detail);

    // 空列表往返为空，仍需 version 信封。
    let empty_json = serialize_markers(&[]).expect("serialize empty");
    let empty_value: serde_json::Value = serde_json::from_str(&empty_json).expect("empty json");
    assert_eq!(empty_value["version"], serde_json::json!(1));
    assert_eq!(empty_value["markers"], serde_json::json!([]));
    assert_eq!(
        deserialize_markers(&empty_json).expect("deserialize empty"),
        Vec::new()
    );
}

#[test]
fn unknown_fields_unknown_enums_versions_and_missing_fields_are_rejected() {
    let base = base_value();
    assert!(deserialize_markers(&base.to_string()).is_ok());

    // 版本：仅接受 1；0/2/99 均为 UnsupportedVersion。
    for found in [0_u32, 2, 99] {
        let mut value = base.clone();
        value["version"] = serde_json::json!(found);
        match deserialize_markers(&value.to_string()) {
            Err(MarkerEnvelopeError::UnsupportedVersion {
                found: got,
                expected,
            }) => {
                assert_eq!(got, found);
                assert_eq!(expected, MARKER_FORMAT_VERSION);
            }
            other => panic!("version {found}: expected UnsupportedVersion, got {other:?}"),
        }
    }
    // 信封自身的 validate 使用同一规则。
    match (MarkerEnvelope {
        version: 0,
        markers: Vec::new(),
    })
    .validate()
    {
        Err(MarkerEnvelopeError::UnsupportedVersion { found: 0, expected }) => {
            assert_eq!(expected, MARKER_FORMAT_VERSION);
        }
        other => panic!("envelope version 0: expected UnsupportedVersion, got {other:?}"),
    }
    assert!(MarkerEnvelope::new(sample()).validate().is_ok());

    // 顶层 / marker / style / detail 未知字段。
    let mut top_unknown = base.clone();
    top_unknown["extra"] = serde_json::json!(1);
    assert_unknown_field_rejected(&top_unknown, "envelope unknown field");
    let mut marker_unknown = base.clone();
    marker_unknown["markers"][0]["extra"] = serde_json::json!(1);
    assert_unknown_field_rejected(&marker_unknown, "marker unknown field");
    let mut style_unknown = base.clone();
    style_unknown["markers"][0]["style"]["extra"] = serde_json::json!(1);
    assert_unknown_field_rejected(&style_unknown, "style unknown field");
    let mut detail_unknown = base.clone();
    detail_unknown["markers"][0]["detail"]["extra"] = serde_json::json!(1);
    assert_unknown_field_rejected(&detail_unknown, "detail unknown field");

    // 锚点结构体变体内部的未知字段：Bar 与 Point。
    let mut bar_anchor_unknown = base.clone();
    bar_anchor_unknown["markers"][0]["anchor"]["bar"]["extra"] = serde_json::json!(1);
    assert_unknown_field_rejected(&bar_anchor_unknown, "bar anchor unknown field");
    let mut point_anchor_unknown = base.clone();
    point_anchor_unknown["markers"][1]["anchor"]["point"]["extra"] = serde_json::json!(1);
    assert_unknown_field_rejected(&point_anchor_unknown, "point anchor unknown field");

    // 未知枚举标签：shape / side / anchor 变体。
    for (label, mutate) in [
        (
            "unknown shape",
            Box::new(|value: &mut serde_json::Value| {
                value["markers"][0]["style"]["shape"] = serde_json::json!("triangle");
            }) as Box<dyn Fn(&mut serde_json::Value)>,
        ),
        (
            "unknown bar side",
            Box::new(|value: &mut serde_json::Value| {
                value["markers"][0]["anchor"]["bar"]["side"] = serde_json::json!("sideways");
            }),
        ),
        (
            "unknown point side",
            Box::new(|value: &mut serde_json::Value| {
                value["markers"][1]["anchor"]["point"]["side"] = serde_json::json!("sideways");
            }),
        ),
        (
            "unknown anchor tag",
            Box::new(|value: &mut serde_json::Value| {
                value["markers"][0]["anchor"] =
                    serde_json::json!({"line": {"time_ms": 1.0, "side": "above"}});
            }),
        ),
    ] {
        let mut value = base.clone();
        mutate(&mut value);
        match deserialize_markers(&value.to_string()) {
            Err(MarkerEnvelopeError::Json(error)) => {
                assert!(
                    error.to_string().contains("unknown variant"),
                    "{label}: expected unknown variant error, got: {error}"
                );
            }
            other => panic!("{label}: expected Json error, got {other:?}"),
        }
    }

    // 缺失字段：pane / color / shape / label / anchor / detail.lines / version / markers。
    for (label, mutate) in [
        (
            "missing pane",
            Box::new(|value: &mut serde_json::Value| {
                value["markers"][0].as_object_mut().unwrap().remove("pane");
            }) as Box<dyn Fn(&mut serde_json::Value)>,
        ),
        (
            "missing color",
            Box::new(|value: &mut serde_json::Value| {
                value["markers"][0]["style"]
                    .as_object_mut()
                    .unwrap()
                    .remove("color");
            }),
        ),
        (
            "missing shape",
            Box::new(|value: &mut serde_json::Value| {
                value["markers"][0]["style"]
                    .as_object_mut()
                    .unwrap()
                    .remove("shape");
            }),
        ),
        (
            "missing label",
            Box::new(|value: &mut serde_json::Value| {
                value["markers"][0].as_object_mut().unwrap().remove("label");
            }),
        ),
        (
            "missing anchor",
            Box::new(|value: &mut serde_json::Value| {
                value["markers"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("anchor");
            }),
        ),
        (
            "missing detail.lines",
            Box::new(|value: &mut serde_json::Value| {
                value["markers"][0]["detail"]
                    .as_object_mut()
                    .unwrap()
                    .remove("lines");
            }),
        ),
        (
            "missing version",
            Box::new(|value: &mut serde_json::Value| {
                value.as_object_mut().unwrap().remove("version");
            }),
        ),
        (
            "missing markers",
            Box::new(|value: &mut serde_json::Value| {
                value.as_object_mut().unwrap().remove("markers");
            }),
        ),
    ] {
        let mut value = base.clone();
        mutate(&mut value);
        assert_missing_field_rejected(&value, label);
    }

    // 非法 JSON 与空文档是 Json 错误，不返回部分数据。
    assert!(matches!(
        deserialize_markers("not json"),
        Err(MarkerEnvelopeError::Json(_))
    ));
    assert!(matches!(
        deserialize_markers(""),
        Err(MarkerEnvelopeError::Json(_))
    ));
    assert!(matches!(
        deserialize_markers("{}"),
        Err(MarkerEnvelopeError::Json(_))
    ));
    // 前面的标记合法、后面的标记含未知字段时整体拒绝，不返回前缀。
    let mut tail_unknown = base.clone();
    tail_unknown["markers"][2]["anchor"]["bar"]["extra"] = serde_json::json!(1);
    assert_unknown_field_rejected(&tail_unknown, "tail marker unknown field");
    assert!(deserialize_markers(&tail_unknown.to_string()).is_err());
}

#[test]
fn invalid_markers_and_duplicate_ids_report_index() {
    fn valid(id: u64) -> ChartMarker {
        ChartMarker::new(
            MarkerId(id),
            MarkerAnchor::Point {
                time_ms: 1_000.0,
                price: 10.0,
                side: MarkerSide::Above,
            },
            "ok",
        )
        .expect("valid marker")
    }

    // 带正确 0 基下标的 InvalidMarker：每个用例都放在下标 1（前后都有合法标记）。
    type Mutate = Box<dyn Fn(&mut ChartMarker)>;
    type Case = (&'static str, Mutate, fn(&MarkerError) -> bool);
    let cases: Vec<Case> = vec![
        (
            "blank label",
            Box::new(|marker| marker.label = "   ".to_owned()),
            (|source| matches!(source, MarkerError::InvalidLabel)) as fn(&MarkerError) -> bool,
        ),
        (
            "33-char label",
            Box::new(|marker| marker.label = "字".repeat(33)),
            |source| {
                matches!(
                    source,
                    MarkerError::TextTooLong {
                        field: klinegp::MarkerTextField::Label,
                        max_chars: 32
                    }
                )
            },
        ),
        (
            "empty detail",
            Box::new(|marker| {
                marker.detail = Some(detail(None, None, &[]));
            }),
            |source| matches!(source, MarkerError::InvalidDetail),
        ),
        (
            "64-char detail title boundary exceeded",
            Box::new(|marker| {
                marker.detail = Some(detail(Some(&"题".repeat(65)), None, &[]));
            }),
            |source| {
                matches!(
                    source,
                    MarkerError::TextTooLong {
                        field: klinegp::MarkerTextField::Title,
                        max_chars: 64
                    }
                )
            },
        ),
        (
            "121-char detail summary",
            Box::new(|marker| {
                marker.detail = Some(detail(None, Some(&"摘".repeat(121)), &[]));
            }),
            |source| {
                matches!(
                    source,
                    MarkerError::TextTooLong {
                        field: klinegp::MarkerTextField::Summary,
                        max_chars: 120
                    }
                )
            },
        ),
        (
            "161-char detail line",
            Box::new(|marker| {
                marker.detail = Some(detail(None, None, &[&"行".repeat(161)]));
            }),
            |source| {
                matches!(
                    source,
                    MarkerError::TextTooLong {
                        field: klinegp::MarkerTextField::DetailLine,
                        max_chars: 160
                    }
                )
            },
        ),
        (
            "nine detail lines",
            Box::new(|marker| {
                let lines: Vec<String> = (0..9).map(|i| format!("line {i}")).collect();
                marker.detail = Some(MarkerDetail {
                    title: None,
                    summary: None,
                    lines,
                });
            }),
            |source| matches!(source, MarkerError::InvalidDetail),
        ),
        (
            "palette 8",
            Box::new(|marker| {
                marker.style = style(OverlayColor::Palette(8), MarkerShape::Bubble);
            }),
            |source| matches!(source, MarkerError::InvalidColorIndex { color_index: 8 }),
        ),
    ];

    for (label, mutate, matches_source) in cases {
        let mut markers = vec![valid(1), valid(2), valid(3)];
        mutate(&mut markers[1]);
        match serialize_markers(&markers) {
            Err(MarkerEnvelopeError::InvalidMarker { index: 1, source }) => {
                assert!(
                    matches_source(&source),
                    "{label}: unexpected source {source:?}"
                );
            }
            other => panic!("{label}: expected InvalidMarker at index 1, got {other:?}"),
        }
        // 反序列化路径：手工构造信封（绕过 serialize 校验）后读取。
        let json = serde_json::to_string(&MarkerEnvelope {
            version: MARKER_FORMAT_VERSION,
            markers: markers.clone(),
        })
        .expect("raw envelope json");
        match deserialize_markers(&json) {
            Err(MarkerEnvelopeError::InvalidMarker { index: 1, source }) => {
                assert!(
                    matches_source(&source),
                    "{label}: unexpected source {source:?}"
                );
            }
            other => panic!("{label}: expected InvalidMarker at index 1 on read, got {other:?}"),
        }
    }

    // 非有限锚点：time_ms（Bar）与 price（Point）。
    let mut markers = vec![valid(1), valid(2)];
    markers[1].anchor = MarkerAnchor::Bar {
        time_ms: f64::NAN,
        side: MarkerSide::Above,
    };
    match serialize_markers(&markers) {
        Err(MarkerEnvelopeError::InvalidMarker { index: 1, source }) => {
            assert_eq!(
                source,
                MarkerError::NonFiniteAnchor {
                    field: MarkerAnchorField::TimeMs
                }
            );
        }
        other => panic!("non-finite bar time: expected InvalidMarker at 1, got {other:?}"),
    }
    let mut markers = vec![valid(1), valid(2), valid(3)];
    markers[2].anchor = MarkerAnchor::Point {
        time_ms: 1_000.0,
        price: f64::INFINITY,
        side: MarkerSide::Below,
    };
    match serialize_markers(&markers) {
        Err(MarkerEnvelopeError::InvalidMarker { index: 2, source }) => {
            assert_eq!(
                source,
                MarkerError::NonFiniteAnchor {
                    field: MarkerAnchorField::Price
                }
            );
        }
        other => panic!("non-finite point price: expected InvalidMarker at 2, got {other:?}"),
    }

    // 重复 id：后出现者的下标；serialize 与 deserialize 都拒绝。
    let dup = vec![valid(7), valid(8), valid(7)];
    match serialize_markers(&dup) {
        Err(MarkerEnvelopeError::DuplicateId { index: 2, id }) => {
            assert_eq!(id, MarkerId(7));
        }
        other => panic!("duplicate serialize: expected DuplicateId at 2, got {other:?}"),
    }
    let dup_json = serde_json::to_string(&MarkerEnvelope {
        version: MARKER_FORMAT_VERSION,
        markers: dup.clone(),
    })
    .expect("dup envelope json");
    match deserialize_markers(&dup_json) {
        Err(MarkerEnvelopeError::DuplicateId { index: 2, id }) => {
            assert_eq!(id, MarkerId(7));
        }
        other => panic!("duplicate deserialize: expected DuplicateId at 2, got {other:?}"),
    }
    let adjacent_dup = vec![valid(9), valid(9)];
    match serialize_markers(&adjacent_dup) {
        Err(MarkerEnvelopeError::DuplicateId { index: 1, id }) => {
            assert_eq!(id, MarkerId(9));
        }
        other => panic!("adjacent duplicate: expected DuplicateId at 1, got {other:?}"),
    }

    // 校验顺序：version 先于 marker；同一下标先 validate 再查重复。
    let mut markers = vec![valid(1)];
    markers[0].label = "  ".to_owned();
    let envelope = MarkerEnvelope {
        version: 0,
        markers: markers.clone(),
    };
    match envelope.validate() {
        Err(MarkerEnvelopeError::UnsupportedVersion { found: 0, expected }) => {
            assert_eq!(expected, MARKER_FORMAT_VERSION);
        }
        other => panic!("version must precede marker validation, got {other:?}"),
    }
    let mut invalid_duplicate = vec![valid(4), valid(4)];
    invalid_duplicate[1].label = String::new();
    match serialize_markers(&invalid_duplicate) {
        Err(MarkerEnvelopeError::InvalidMarker { index: 1, source }) => {
            assert_eq!(source, MarkerError::InvalidLabel);
        }
        other => panic!("per-index validate must precede duplicate check, got {other:?}"),
    }

    // 错误 Display 文本可读。
    let error = serialize_markers(&[valid(1), valid(1)]).expect_err("duplicate");
    let text = error.to_string();
    assert!(
        text.contains("marker") && text.contains("duplicate"),
        "display: {text}"
    );

    // 合法列表不因合法边界值被误拒：32 字符 label、8 行 detail。
    let lines: Vec<String> = (0..8).map(|i| format!("line {i}")).collect();
    let boundary = ChartMarker::new(
        MarkerId(42),
        MarkerAnchor::Bar {
            time_ms: 1_000.0,
            side: MarkerSide::Above,
        },
        "字".repeat(32),
    )
    .expect("boundary marker")
    .with_detail(MarkerDetail {
        title: None,
        summary: None,
        lines,
    });
    assert!(serialize_markers(std::slice::from_ref(&boundary)).is_ok());
}

#[test]
fn facade_exports_marker_store_and_core_types() {
    // 从门面引用全部公开项，确认再导出路径可用。
    let _: u32 = MARKER_FORMAT_VERSION;
    let _: fn(&[ChartMarker]) -> Result<String, MarkerEnvelopeError> = serialize_markers;
    let _: fn(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError> = deserialize_markers;

    let marker = ChartMarker::new(
        MarkerId(21),
        MarkerAnchor::Point {
            time_ms: 1_704_067_200_000.0,
            price: 100.25,
            side: MarkerSide::Below,
        },
        "facade",
    )
    .expect("valid marker")
    .with_pane(PaneId(1))
    .with_style(MarkerStyle {
        color: OverlayColor::Custom(Color {
            r: 1,
            g: 2,
            b: 3,
            a: 4,
        }),
        shape: MarkerShape::Dot,
    })
    .with_detail(detail(Some("标题"), None, &["正文"]));

    let envelope = MarkerEnvelope::new(vec![marker.clone()]);
    assert_eq!(envelope.version, MARKER_FORMAT_VERSION);
    assert_eq!(envelope.markers, vec![marker.clone()]);
    assert!(envelope.validate().is_ok());

    let json = serialize_markers(std::slice::from_ref(&marker)).expect("serialize");
    let decoded = deserialize_markers(&json).expect("deserialize");
    assert_eq!(decoded, vec![marker]);

    let error = MarkerEnvelopeError::InvalidMarker {
        index: 0,
        source: MarkerError::InvalidLabel,
    };
    assert!(!error.to_string().is_empty());
}
