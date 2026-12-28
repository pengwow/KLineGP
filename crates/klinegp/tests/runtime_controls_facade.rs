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
