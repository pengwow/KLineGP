//! Task 7：剪贴板门面 JSON 版本、错误分类与旧 Overlay 字段兼容。

use klinegp::{
    ClipboardEnvelopeError, DataPoint, OVERLAY_CLIPBOARD_FORMAT_VERSION, OVERLAY_FORMAT_VERSION,
    Overlay, OverlayClipboard, OverlayColor, OverlayError, OverlayId, OverlayKind,
    OverlayLineStyle, OverlayStyle, deserialize_overlay_clipboard, serialize_overlay_clipboard,
};

const BASE_TS: f64 = 1_704_067_200_000.0;

fn point(time_ms: f64, price: f64) -> DataPoint {
    DataPoint { time_ms, price }
}

fn sample_overlay(id: u32, kind: OverlayKind) -> Overlay {
    let anchors: Vec<DataPoint> = (0..kind.anchor_count())
        .map(|index| point(BASE_TS + index as f64 * 60_000.0, 100.0 + index as f64))
        .collect();
    Overlay::new(OverlayId(id), kind, anchors).expect("valid sample overlay")
}

#[test]
fn clipboard_roundtrip_and_version_errors() {
    let mut trend = sample_overlay(3, OverlayKind::TrendLine);
    trend.style = OverlayStyle {
        color: OverlayColor::Palette(4),
        line_width: 2.5,
        line_style: OverlayLineStyle::Dashed,
        fill: true,
        show_labels: false,
    };
    trend.locked = true;
    trend.visible = false;
    let mut note = sample_overlay(7, OverlayKind::SimpleAnnotation);
    note = note.with_text("观察点");
    let clipboard = OverlayClipboard {
        version: OVERLAY_CLIPBOARD_FORMAT_VERSION,
        overlays: vec![trend.clone(), note.clone()],
    };
    let json = serialize_overlay_clipboard(&clipboard).expect("serialize clipboard");
    let value: serde_json::Value = serde_json::from_str(&json).expect("json value");
    assert_eq!(value["version"], serde_json::json!(1));
    assert!(value["overlays"][0].get("version").is_none());
    assert_eq!(
        deserialize_overlay_clipboard(&json).expect("deserialize clipboard"),
        clipboard
    );
    assert_eq!(OVERLAY_CLIPBOARD_FORMAT_VERSION, 1);

    for bad_version in [0, 2] {
        let mut wrong = clipboard.clone();
        wrong.version = bad_version;
        assert!(matches!(
            serialize_overlay_clipboard(&wrong),
            Err(ClipboardEnvelopeError::UnsupportedVersion { found, expected: 1 }) if found == bad_version
        ));
        let raw = format!(
            "{{\"version\":{bad_version},\"overlays\":[{}]}}",
            serde_json::to_string(&trend).expect("overlay json")
        );
        assert!(matches!(
            deserialize_overlay_clipboard(&raw),
            Err(ClipboardEnvelopeError::UnsupportedVersion { found, expected: 1 }) if found == bad_version
        ));
    }

    let unknown_top = "{\"version\":1,\"overlays\":[],\"extra\":true}";
    assert!(matches!(
        deserialize_overlay_clipboard(unknown_top),
        Err(ClipboardEnvelopeError::Json(_))
    ));
    let unknown_overlay_field = "{\"version\":1,\"overlays\":[{\"id\":1,\"kind\":\"HorizontalLine\",\"anchors\":[{\"time_ms\":1704067200000.0,\"price\":100.0}],\"style\":{\"color\":{\"Palette\":0},\"line_width\":1.5,\"line_style\":\"Solid\",\"fill\":true,\"show_labels\":true},\"locked\":false,\"visible\":true,\"extra\":1}]}";
    assert!(matches!(
        deserialize_overlay_clipboard(unknown_overlay_field),
        Err(ClipboardEnvelopeError::Json(_))
    ));

    let empty = OverlayClipboard {
        version: 1,
        overlays: Vec::new(),
    };
    assert!(matches!(
        serialize_overlay_clipboard(&empty),
        Err(ClipboardEnvelopeError::Empty)
    ));
    assert!(matches!(
        deserialize_overlay_clipboard("{\"version\":1,\"overlays\":[]}"),
        Err(ClipboardEnvelopeError::Empty)
    ));

    let duplicate = OverlayClipboard {
        version: 1,
        overlays: vec![trend.clone(), trend.clone()],
    };
    assert!(matches!(
        serialize_overlay_clipboard(&duplicate),
        Err(ClipboardEnvelopeError::DuplicateId { index: 1, id }) if id == OverlayId(3)
    ));
    let duplicate_json = format!(
        "{{\"version\":1,\"overlays\":[{},{}]}}",
        serde_json::to_string(&trend).expect("first"),
        serde_json::to_string(&trend).expect("second")
    );
    assert!(matches!(
        deserialize_overlay_clipboard(&duplicate_json),
        Err(ClipboardEnvelopeError::DuplicateId { index: 1, id }) if id == OverlayId(3)
    ));

    let mut invalid = sample_overlay(9, OverlayKind::TrendLine);
    invalid.anchors.pop();
    let invalid_clipboard = OverlayClipboard {
        version: 1,
        overlays: vec![invalid.clone()],
    };
    assert!(matches!(
        serialize_overlay_clipboard(&invalid_clipboard),
        Err(ClipboardEnvelopeError::InvalidOverlay {
            index: 0,
            source: OverlayError::WrongAnchorCount { .. }
        })
    ));
    let invalid_json = format!(
        "{{\"version\":1,\"overlays\":[{}]}}",
        serde_json::to_string(&invalid).expect("invalid overlay json")
    );
    assert!(matches!(
        deserialize_overlay_clipboard(&invalid_json),
        Err(ClipboardEnvelopeError::InvalidOverlay {
            index: 0,
            source: OverlayError::WrongAnchorCount { .. }
        })
    ));

    let unknown_kind = "{\"version\":1,\"overlays\":[{\"id\":1,\"kind\":\"Nope\",\"anchors\":[],\"style\":{\"color\":{\"Palette\":0},\"line_width\":1.5,\"line_style\":\"Solid\",\"fill\":true,\"show_labels\":true},\"locked\":false,\"visible\":true}]}";
    assert!(matches!(
        deserialize_overlay_clipboard(unknown_kind),
        Err(ClipboardEnvelopeError::Json(_))
    ));
}

#[test]
fn legacy_v1_overlay_fields_remain_readable_in_clipboard() {
    let legacy = r#"{"version":1,"overlays":[{"id":7,"kind":"TrendLine","anchors":[{"time_ms":1704067200000.0,"price":100.0},{"time_ms":1704067260000.0,"price":101.0}],"style":{"color_index":2,"line_width":1.5,"line_style":"Solid","fill":true,"show_labels":true},"locked":false,"visible":true}]}"#;
    let clipboard = deserialize_overlay_clipboard(legacy).expect("legacy clipboard");
    assert_eq!(clipboard.version, 1);
    assert_eq!(clipboard.overlays.len(), 1);
    assert_eq!(clipboard.overlays[0].style.color, OverlayColor::Palette(2));
    let upgraded = serialize_overlay_clipboard(&clipboard).expect("serialize upgraded");
    let value: serde_json::Value = serde_json::from_str(&upgraded).expect("json value");
    assert!(value["overlays"][0]["style"].get("color").is_some());
    assert!(value["overlays"][0]["style"].get("color_index").is_none());
    assert_eq!(OVERLAY_FORMAT_VERSION, 2);
}
