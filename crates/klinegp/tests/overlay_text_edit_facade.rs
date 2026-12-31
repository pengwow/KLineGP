//! 门面契约：文本编辑事件与共享文本校验辅助可从 `klinegp` 直接使用。

use klinegp::{ChartEvent, OverlayError, OverlayId, OverlayKind, validate_overlay_text};

#[test]
fn facade_exposes_text_edit_events_and_validation_helper() {
    let requested = ChartEvent::OverlayTextEditRequested {
        overlay: OverlayId(3),
        current_text: "中文旧值".to_owned(),
    };
    assert_eq!(
        requested,
        ChartEvent::OverlayTextEditRequested {
            overlay: OverlayId(3),
            current_text: "中文旧值".to_owned(),
        }
    );
    assert_ne!(
        requested,
        ChartEvent::OverlayTextEditRequested {
            overlay: OverlayId(4),
            current_text: "中文旧值".to_owned(),
        }
    );
    let closed = ChartEvent::OverlayTextEditClosed {
        overlay: OverlayId(3),
        committed: true,
    };
    assert!(matches!(
        closed,
        ChartEvent::OverlayTextEditClosed {
            overlay: OverlayId(3),
            committed: true
        }
    ));

    assert!(validate_overlay_text(OverlayKind::SimpleAnnotation, "中文 🚀 mixed").is_ok());
    assert!(validate_overlay_text(OverlayKind::SimpleTag, &"字".repeat(160)).is_ok());
    assert!(matches!(
        validate_overlay_text(OverlayKind::SimpleAnnotation, ""),
        Err(OverlayError::InvalidText { .. })
    ));
    assert!(matches!(
        validate_overlay_text(OverlayKind::SimpleTag, "第一行\n第二行"),
        Err(OverlayError::InvalidText { .. })
    ));
    assert!(matches!(
        validate_overlay_text(OverlayKind::SimpleTag, &"字".repeat(161)),
        Err(OverlayError::TextTooLong { length: 161, .. })
    ));
    assert!(matches!(
        validate_overlay_text(OverlayKind::TrendLine, "x"),
        Err(OverlayError::UnexpectedText { .. })
    ));
}
