---
title: 嵌入
description: 在 GPUI 宿主中挂载 KLineChartView，配置窗格与主题，注入数据，监听图表事件并持久化 Overlay。
---

# 嵌入

KLineGP 以一个 GPUI 实体的形式嵌入到拥有窗口的应用中。宿主创建 `Entity<KLineChartView>`，将它保存在自身状态里，并在 `Render` 中挂入布局；KLineGP 在分配到的边界内绘制图表。

## 最小宿主

宿主负责创建窗口与 `Entity`，然后在 `Render` 中把图表实体挂入布局。下面是最小挂载示例：

```rust
use gpui::{Context, Entity, Render, Window, div, prelude::*};
use klinegp::{ChartConfig, KLineChartView, Series, Theme};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl ChartHost {
    fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let chart = cx.new(|cx| {
            KLineChartView::new(
                series,
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        });
        Self { chart }
    }
}

impl Render for ChartHost {
    fn render(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}
```

该示例只负责挂载实体。实际应用仍需在 `gpui_platform::application()` 中创建平台窗口与应用，并安排宿主在布局中的位置。完整的可运行窗口见 [`basic_candles` 示例](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs)。

## 配置

`ChartConfig::default()` 构建四窗格分析布局：主图、成交量、MACD 与 RSI。`ChartConfig::single_pane()` 保留其余默认值，只使用一个主窗格且不绑定指标。

同一个配置还控制图表形态、初始指标、可选的 Overlay 工具栏与选中样式面板、显示格式、界面语言、刻度与提示格式化器、主题覆盖以及快捷键。多数字段也可通过视图的运行时方法修改。

## 数据

全部行情数据由宿主提供。要从空数据开始，可先构造空的 `Series` 并传给 `KLineChartView::new`，等数据就绪后再用 `set_data` 注入已加载的 bar。

`Series` 支持已收盘 bar、正在形成的 bar、可选成交额副列与自缩放摘要。`Period` 提供固定周期，时间统一为 UTC 毫秒。

需要增量加载历史数据时，`DataLoader` 提供异步加载、用于拒绝过期响应的请求票据与 generation、接近左边界时自动请求更早分页、加载中/失败/重试状态，以及品种与周期切换。`push_tick` 把宿主推送的 tick 合并到正在形成的 bar，或滚动出新 bar；tick 的周期桶对齐由上游行情源负责。KLineGP 不内置行情源或实时订阅生命周期，宿主需自行接入并调用加载器与 tick 推送 API。

## 主题与语言

`Theme` 参数决定图表调色板：`Theme::dark()` 或 `Theme::light()`。`Locale` 决定图表自身的界面文案：`Locale::ZhCn` 为简体中文，`Locale::EnUs` 为英文。两者都属于图表并由宿主控制——例如在运行时调用 `set_theme` 或 `set_locale`。`ThemeOverrides` 可做局部 token 覆盖并重置；`DisplayOptions` 覆盖显示精度、千分位分组与时区偏移。

## 图表事件

`ChartEvent` 与 `ChartEventListener` 覆盖七类状态变化：可见范围（`VisibleRangeChanged`）、十字光标（`CrosshairChanged`）、Overlay 列表（`OverlaysChanged`）、当前选择（`SelectionChanged`）、活动画线工具（`OverlayToolChanged`）、标记列表（`MarkersChanged`）与标记交互（`MarkerInteractionChanged`）。原有五类保持相对顺序，两个标记事件追加在 `OverlayToolChanged` 之后；监听器安装时以当前状态为基线，不追溯历史。监听器支持多回调共享、按注册顺序同步广播、按订阅 ID 移除与清空；视图提供带基线语义的动态订阅 API。

位于 `main`、面向下一个 0.2.0 版本（尚未发布）的视图还接受主价格窗格上的只读事件标记层。用 `KLineChartView::replace_markers` 全量提交 `ChartMarker` 列表（经 `ChartMarker::validate` / `validate_markers` 事务式校验；相同列表为 no-op），用 `clear_markers` 撤回，并用 `markers()` 按宿主顺序读回。标记使用 `MarkerAnchor::Bar` 或 `MarkerAnchor::Point` 与 `MarkerSide::Above` / `MarkerSide::Below`；可选的 `MarkerDetail` 提供悬停摘要与点击固定的详情卡片，标记卡片打开时会抑制 OHLC tooltip 直到卡片关闭。标记是展示数据，与 `Overlay`、画线和 `overlay_store` 分离；完整行为与限制见[能力](capabilities.md)。

## Overlay 持久化

`klinegp::overlay_store` 把 Overlay 列表转换为带版本号的 JSON。`serialize_overlays` 先校验再写出当前 `OVERLAY_FORMAT_VERSION`（1）；`deserialize_overlays` 拒绝未知版本、无效 Overlay 与重复 id。Overlay 在文档中保留数据坐标锚点与样式。

## 下一步

- [能力](capabilities.md)：完整能力列表与已知边界。
- [Web 演示](web-demo.md)：浏览器预览及本地构建。
- [Web 预览指南](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) 与 [桌面预览指南](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md)：仓库内两个预览的控件与运行方式。
