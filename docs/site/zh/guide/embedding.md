---
title: 嵌入
description: 在 GPUI 宿主中挂载 KLineChartView，配置窗格与主题，注入数据，监听事件并持久化 Overlay，并链接到各专题指南。
---

# 嵌入

KLineGP 以一个 GPUI 实体的形式嵌入到拥有窗口的应用中。宿主创建 `Entity<KLineChartView>`，保存在自身状态里，并在 `Render` 中挂入布局；KLineGP 在分配到的边界内绘制图表。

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

同一个配置还控制图表形态、初始指标、可选的 Overlay 工具栏与样式面板、显示格式、界面语言、格式化器、主题覆盖与快捷键。全部字段与默认值见[配置与布局](api-config.md)，运行时方法见[View API 速查](api-view.md)。

## 数据

全部行情数据由宿主提供。要从空数据开始，可先构造空的 `Series` 并传给 `KLineChartView::new`，等数据就绪后再用 `set_data` 注入已加载的 bar。

需要增量加载历史数据时，`DataLoader` 提供异步加载、用于拒绝过期响应的请求票据与 generation、接近左边界时自动请求更早分页，以及加载中/失败/重试状态。`push_tick` 把宿主推送的 tick 合并到正在形成的 bar，或滚动出新 bar。KLineGP 不内置行情源或网络客户端。宿主自行接入行情源，并调用加载器、tick 推送与完整 bar 推送 API；宿主也可以实现 `DataLoader::subscribe`，随后视图会自动管理实时订阅会话。加载、tick、完整 bar 推送与分页 API 详见[数据接入](data-integration.md)。

## 主题与语言

`Theme` 参数决定图表调色板：`Theme::dark()` 或 `Theme::light()`。`Locale` 决定图表自身的界面文案：`Locale::ZhCn` 为简体中文，`Locale::EnUs` 为英文。两者都属于图表并由宿主控制——例如在运行时调用 `set_theme` 或 `set_locale`。

`ThemeOverrides`、`DisplayOptions`、`ChartStyle` 与各类格式化器见[主题与外观](theming.md)和[坐标轴与显示](axes-and-formatting.md)。

## 指标与画线

指标有各自的专题指南：[指标](indicators.md)介绍 27 个内置指标、图例输出切换、参数弹窗与 Y 轴绑定；[自定义指标](custom-indicators.md)介绍编译期 Rust 指标。画线、工具栏、样式面板与 `overlay_store` 见[画线与覆盖物](overlays.md)。

## 事件与标记

`ChartEvent` 共有 16 个变体：`ChartEventListener` 投递十个状态批次事件（含 `HistoryChanged`）与手势/动作事件，外加单独派发的 `CustomHotkey` 与两个宿主模态文本编辑事件，支持按注册顺序同步广播、按订阅 ID 移除，新监听器以当前状态为基线。事件变体、负载与派发顺序见[事件](events.md)。

自 0.2.0 起，视图还接受只读事件标记层；自 0.8.0 起，`ChartMarker.pane` 可指向有效布局中的任意窗格（默认 `PaneId(0)`，即主价格窗格），并支持 `Bubble`/`Dot`/`Flag` 形状与 `OverlayColor` 颜色。用 `KLineChartView::replace_markers` 全量提交 `ChartMarker` 列表，用 `clear_markers` 撤回，并用 `markers()` 读回；`marker_layout_stats()` 报告每帧跳过计数。标记是展示数据，与 `Overlay`、画线工具栏和 `overlay_store` 分离；数据模型、布局、`marker_store` 持久化与交互规则见[事件标记](markers.md)。

## Overlay 持久化

`klinegp::overlay_store` 把 Overlay 列表转换为带版本号的 JSON。`serialize_overlays` 先校验再写出当前 `OVERLAY_FORMAT_VERSION`（`2`）；`deserialize_overlays` 接受版本 `1` 与 `2`（`1..=2`），拒绝其它版本、无效 Overlay 与重复 id。JSON 格式见[画线与覆盖物](overlays.md)。

## 下一步

- [能力](capabilities.md)：能力地图与全局边界。
- [Web 演示](web-demo.md)：浏览器预览及本地构建。
- [Web 预览指南](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) 与 [桌面预览指南](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md)：仓库内两个预览的控件与运行方式。
