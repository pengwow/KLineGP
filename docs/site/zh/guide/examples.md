---
title: 示例与配方
description: 可运行示例索引，以及数据加载、画线、自定义指标、事件、主题与 SVG 导出的可复制配方。
---

# 示例与配方

本页索引仓库中的可运行示例，并汇总常见宿主任务的可复制短配方。示例位于 `crates/klinegp-gpui/examples/`，通常用 `cargo run --release -p klinegp-gpui --example <name>` 启动（开发调试可去掉 `--release`）。示例只使用确定性合成数据，不连接行情源，也不包含交易终端。

## 示例索引

| 示例 | 展示内容 | 常用参数与说明 |
|---|---|---|
| `basic_candles` | 真实窗口入口，含 100,000 根合成 1 分钟 bar。 | 支持 `--crosshair-demo`、`--p6-demo --showcase`、`--zoom-check`、`--frame-bench`（P8 真实窗口帧门禁）等模式。 |
| `loader_demo` | 异步 `DataLoader` 历史加载、自动翻页与失败重试。 | `--delay-ms`、`--run-secs`、`--auto-retry`。 |
| `realtime_feed` | 以 100 tick/s 推送合成实时 tick。 | `--duration-secs`、`--ticks-per-sec`。 |
| `p6_overlay_demo` | Overlay 画线与编辑。 | `basic_candles --p6-demo --showcase` 为展示组合。 |
| `custom_indicator` | 编译期自定义指标最小示例（`HighLowChannelDef` / `CHANNEL`，默认窗口 20，范围 2–240）。 | `cargo run -p klinegp-gpui --example custom_indicator`。 |
| `p0_spike` | 自包含的 GPUI 早期 100,000 根合成 K 线探针；不调用库的公开 API，也非生产代码。 | `--autodrive`、`--probes`。 |
| `p7_bench` | 离线纯 core 场景构建基准（P7）。 | `--json`、`--write-baseline`、`--baseline`。 |
| `p8_scale_bench` | 1M bar headless 场景压力探针（未接入 CI 门禁）。 | `--json`、`--write-baseline`，可选 `--baseline`。 |
| `p10_fullview_bench` | 1M 全览全窗口帧工作基准（P10）。 | `--present-probe` 需要启用 `p17-present-probe` feature。 |
| `p17b_workloads` | 补充真实窗口负载：zoom、realtime 与 wide。 | `--workload` 配合 `zoom`、`realtime` 或 `wide`。 |
| `realtime_subscription` | 真实窗口演示 `set_loader` + `load_latest` 后通过 `DataLoader::subscribe` 自动订阅、推送 `RealtimeUpdate::Bar`、调用 `stop_realtime`，并用 `subscribe_chart_events` 打印 `RealtimeStatusChanged` 状态变化。 | `--run-secs`、`--interval-ms`；数秒后自动退出。 |
| `showcase_0_3` | 真实窗口综合演示 0.3 宿主能力：自定义 `Period`（`PeriodSpec`/`PeriodUnit`）、tick 订阅与 `restart_realtime`/`stop_realtime`、`SymbolMeta` 与 `set_symbol_meta`、`create_overlay`/`remove_overlay`、`create_indicator_pane` 及窗格高度/最大化/删除、zoom/scroll 开关、`push_bar`，并统计 `RealtimeStatusChanged`、`PanesChanged`、`ViewportAction`、`CandleBarClicked` 与 `PaneDividerDragged` 事件。 | 约五秒后自动退出并打印 `[showcase-0.3]` 日志；不连接网络。 |
| `custom_extensions_0_4` | 两个共享同一个 `IndicatorCatalog` 的 `KLineChartView`：逐输出样式、`Step`/`Band` 绘制、指标快照、自定义热键事件、Overlay 批量过滤与大数格式化。 | `cargo run -p klinegp-gpui --example custom_extensions_0_4`；使用内置合成数据；先点击图表获得焦点再按 `b` / `Ctrl+C`。 |

注意：P8 回归门禁运行真实窗口的 `basic_candles --frame-bench` 负载；`p8_scale_bench` 是独立的 1M bar headless 场景压力探针，未接入 CI 门禁。

## 配方

以下片段是宿主侧上下文示意：`view` 是 GPUI 实体中由 `ChartConfig` 创建的 `KLineChartView`，`cx` 是它的上下文，`loaded_series` 与 `tick` 为示意变量。签名与 crate 源码一致；完整数据语义见[数据接入](data-integration.md)。

### 1. 空序列启动、数据注入与 tick

```rust
let series = Series::new("DEMO", Period::Min1);
// Create the view from an empty Series; replace it when data arrives.
view.set_data(loaded_series, cx);
// Realtime tick: a valid update only marks the view dirty and never calls cx.notify();
// the host triggers the redraw after applying the tick.
let outcome = view.push_tick(tick)?;
cx.notify();
```

`Series::new("DEMO", Period::Min1)` 创建空序列，`set_data` 替换为加载好的序列，`tick` 是一个 `Tick` 值。`push_tick` 返回 `Result<TickOutcome, SeriesError>`；有效更新只置脏，因此宿主在应用 tick 后调用 `cx.notify()`。

### 2. 保存与恢复 Overlay

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

`serialize_overlays` 与 `deserialize_overlays` 来自 `overlay_store` 门面（由 `klinegp` crate 重导出），把列表包装为带版本号的文档，`OVERLAY_FORMAT_VERSION = 2`。`serialize_overlays` 写出 v2；`deserialize_overlays` 接受版本 `1` 和 `2`（`1..=2`），v1 数据在下次保存时自动升级为 v2。`replace_overlays` 先校验整个列表再替换，因此非法信封或 Overlay 不会修改当前图表状态。

### 3. 注册并创建自定义指标

```rust
view.register_indicator(Arc::new(HighLowChannelDef))
    .expect("valid custom indicator definition");
let id = view
    .create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered indicator");
```

`register_indicator` 把定义保存到当前视图的注册表，拒绝重复 id 或非法元数据；`create_registered_indicator` 在指定窗格构建实例并返回其 `IndicatorId`。`HighLowChannelDef` 的实现见[自定义指标](custom-indicators.md)与 `examples/custom_indicator.rs`。

### 4. 订阅图表事件

```rust
let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::VisibleRangeChanged { bar_count, .. } = event {
        println!("bars: {bar_count}");
    }
});
view.unsubscribe_chart_events(subscription);
```

`subscribe_chart_events` 追加一个回调并返回 `ChartEventSubscriptionId`，可交给 `unsubscribe_chart_events` 取消。回调同步执行，且不得修改视图；全部事件变体与顺序见[事件](events.md)。

### 5. 主题覆盖与格式化器

```rust
let overrides = ThemeOverrides {
    up: Some(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF }),
    ..ThemeOverrides::new()
};
view.set_theme_overrides(overrides, cx);
```

`ThemeOverrides` 只携带想修改的 token；`..ThemeOverrides::new()` 让其他 token 保持基主题。值相同时 `set_theme_overrides` 返回 `false`。`set_tick_formatters` 与 `set_tooltip_formatter` 分别接受 `AxisTickFormatters` 与 `TooltipFormatter`，见[坐标轴与显示](axes-and-formatting.md)与[主题与外观](theming.md)。

### 6. 导出 SVG 与切换形态、主题

```rust
let svg = view
    .export_svg(&SvgExportOptions::default())
    .expect("rendered scene");
std::fs::write("chart.svg", svg).expect("write svg");
view.set_chart_style(ChartStyle::CandleStroke, cx);
view.toggle_theme(cx);
```

`export_svg` 把最近一次绘制的场景转换为独立 SVG 字符串；首帧绘制前返回 `SvgExportError::NotRendered`。`set_chart_style` 切换主图形态，`toggle_theme` 在深色与浅色基主题间切换；两者都不会重建实体或丢弃数据。

## 限制

- 示例只使用确定性合成数据，不是实时行情源或交易终端。
- 基准示例用于仓库本地回归门禁，不是跨库横评。
- 只有真实窗口示例与 P8/P10 门禁需要可用桌面会话（以及固定机器基线）；`p7_bench` 与 `p8_scale_bench` 是 headless，无需桌面会话。

## 相关链接

- [快速开始](getting-started.md) — 安装 crate 并打开第一个窗口。
- [数据接入](data-integration.md) — `Series`、`DataLoader` 与 `Tick` 的完整语义。
- [自定义指标](custom-indicators.md) — `HighLowChannelDef` 的完整定义。
- [画线与覆盖物](overlays.md) — Overlay 创建、编辑与持久化。
- [主题与外观](theming.md) — 主题 token 与覆盖层。
- [事件](events.md) — 事件订阅与变体。
- [View API 速查](api-view.md) — 方法列表与返回类型。
