//! 门面 crate 重导出检查：运行时窗格插入类型与最大化读取可从 `klinegp` 直接导入。

use klinegp::{ChartConfig, KLineChartView, PaneId, PaneInsert};

#[test]
fn facade_exposes_runtime_pane_types_and_maximized_getter() {
    let after = PaneInsert::After(PaneId(2));
    let copied = after;
    assert_eq!(after, copied, "PaneInsert is Copy and PartialEq");
    assert_eq!(after, PaneInsert::After(PaneId(2)));
    assert_ne!(after, PaneInsert::End);
    assert_eq!(PaneInsert::End, PaneInsert::End);

    let _getter: fn(&KLineChartView) -> Option<PaneId> = KLineChartView::maximized_pane;
    let config: ChartConfig = ChartConfig::single_pane();
    assert_eq!(config.layout.panes.len(), 1);

    // Task 3: zoom / scroll 交互开关字段与 getter/setter 从门面可用。
    assert!(
        config.zoom_enabled,
        "ChartConfig::zoom_enabled defaults to true"
    );
    assert!(
        config.scroll_enabled,
        "ChartConfig::scroll_enabled defaults to true"
    );
    let default = ChartConfig::default();
    assert!(default.zoom_enabled);
    assert!(default.scroll_enabled);
    let _zoom_getter: fn(&KLineChartView) -> bool = KLineChartView::zoom_enabled;
    let _scroll_getter: fn(&KLineChartView) -> bool = KLineChartView::scroll_enabled;
    let _zoom_setter: fn(&mut KLineChartView, bool) -> bool = KLineChartView::set_zoom_enabled;
    let _scroll_setter: fn(&mut KLineChartView, bool) -> bool = KLineChartView::set_scroll_enabled;
}

#[test]
fn facade_exposes_overlay_filter_and_removal_types_and_serialization() {
    use klinegp::{
        DataPoint, Overlay, OverlayFilter, OverlayId, OverlayKind, OverlayRemoval,
        deserialize_overlays, serialize_overlays,
    };

    let anchors = [
        DataPoint {
            time_ms: 1_700_000_000_000.0,
            price: 100.0,
        },
        DataPoint {
            time_ms: 1_700_000_060_000.0,
            price: 102.0,
        },
    ];
    let free = Overlay::new(OverlayId(1), OverlayKind::TrendLine, anchors).expect("valid overlay");
    let mut locked = free.clone();
    locked.id = OverlayId(2);
    locked.locked = true;
    let all = [free.clone(), locked];

    let filter = OverlayFilter {
        locked: Some(false),
        ..OverlayFilter::default()
    };
    let survivors: Vec<Overlay> = all
        .iter()
        .filter(|overlay| filter.matches(overlay))
        .cloned()
        .collect();
    assert_eq!(survivors.len(), 1);
    assert_eq!(survivors[0].id, OverlayId(1));

    let report = OverlayRemoval {
        removed: vec![OverlayId(99)],
        ..OverlayRemoval::default()
    };
    assert_eq!(report.removed, vec![OverlayId(99)]);
    assert!(report.skipped_locked.is_empty());

    let json = serialize_overlays(&survivors).expect("serialize surviving overlays");
    let restored = deserialize_overlays(&json).expect("deserialize surviving overlays");
    assert_eq!(
        restored, survivors,
        "serialized survivors reflect filtered removal"
    );
}

#[test]
fn facade_exposes_big_number_formatting() {
    assert_eq!(
        klinegp::format_big_number(1234.0, 1, klinegp::BigNumberStyle::International),
        "1.2K"
    );
}
