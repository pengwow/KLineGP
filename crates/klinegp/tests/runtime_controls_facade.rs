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
}
