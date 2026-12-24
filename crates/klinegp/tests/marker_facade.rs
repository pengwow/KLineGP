//! 门面再导出编译检查：宿主只依赖 klinegp 时可直接构造事件标记。

use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerSide};

#[test]
fn facade_exposes_event_marker_types() {
    let marker = ChartMarker::new(
        MarkerId(1),
        MarkerAnchor::Point {
            time_ms: 1_704_067_200_000.0,
            price: 100.0,
            side: MarkerSide::Above,
        },
        "facade",
    )
    .expect("valid marker")
    .with_detail(MarkerDetail {
        title: Some("标题".to_owned()),
        summary: None,
        lines: vec!["正文".to_owned()],
    });
    assert_eq!(marker.id, MarkerId(1));
    assert!(marker.validate().is_ok());
}
