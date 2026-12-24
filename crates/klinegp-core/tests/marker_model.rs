//! 事件标记公共模型与校验：字符边界、空文本、控制字符、锚点有限性、颜色与重复 id。

use klinegp_core::{
    ChartMarker, MarkerAnchor, MarkerAnchorField, MarkerDetail, MarkerError, MarkerId, MarkerSide,
    MarkerStyle, MarkerTextField, validate_markers,
};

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
fn color_index_and_anchor_finiteness_are_validated() {
    let valid = marker(1, "A").with_style(MarkerStyle { color_index: 7 });
    assert!(valid.validate().is_ok());
    let invalid = marker(2, "A").with_style(MarkerStyle { color_index: 8 });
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
    let invalid = marker(3, "A").with_style(MarkerStyle { color_index: 8 });
    assert_eq!(
        validate_markers(&[invalid, marker(3, "B")]),
        Err(MarkerError::InvalidColorIndex { color_index: 8 })
    );
}

#[test]
fn builder_does_not_swallow_invalid_style_or_detail() {
    let with_bad_style = marker(1, "A").with_style(MarkerStyle { color_index: 8 });
    assert!(with_bad_style.validate().is_err());
    let with_bad_detail = marker(2, "A").with_detail(detail(None, None, &[]));
    assert_eq!(with_bad_detail.validate(), Err(MarkerError::InvalidDetail));
}
