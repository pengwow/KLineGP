---
title: 逐笔聚合
description: "使用 klinegp-agg 将逐笔成交聚合为多周期 OHLCV bar：固定与日历桶、时区、问题、seed、成交额与快照。"
---

# 逐笔聚合

`klinegp-agg` 是一个可选且独立的 crate，用于将逐笔 `TradeTick` 成交转换为一个或多个已配置 `Period` 的 OHLCV `Bar` 值。它与图表 crate 分离：不渲染任何内容、不打开网络连接，也不向 `Series` 写入任何内容；输出如何使用由宿主决定。

## 概览

`TickAggregator` 将每笔有效逐笔成交原子地应用到每个已配置周期，并返回一个 `AggregationBatch`，其中按配置顺序为每个周期提供一个 `PeriodUpdate`。每个更新携带新的正在形成 bar、其累计成交额，以及由周期切换关闭的上一根 bar（`closed`）。被忽略的逐笔成交会报告一个 `TickIssue`，且不改变任何状态。

- 确定性：相同的逐笔成交、配置与时区始终产生相同的 bar 与问题。
- 多周期：一笔逐笔成交可以同时更新或滚动多个周期。
- 固定桶与日历桶：固定名义时长对齐到 UTC epoch；周、月与年遵循 `ChartTimeZone` 中的本地日历边界。
- 显式问题：无效、非交易时段、重复与乱序的逐笔成交均无任何副作用。
- Seed 与 snapshot：在首次 `push` 之前用 `seed` 加载已收盘历史，并用 `snapshot` 读取正在形成或最近一根已收盘的 bar。
- 成交额与 `Bar` 分开跟踪；不会向 `Bar` 添加字段。

## 安装

```toml
[dependencies]
klinegp-agg = "0.10.0"
```

该 crate 的直接依赖是 `klinegp-core` 与 `thiserror`。默认构建不引入 GPUI、TUI、`jiff` 或其他时区依赖；但 `klinegp-core` 自身的传递依赖（例如 `serde`）仍然适用。

## 快速开始

```rust
use std::sync::Arc;

use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick, TradingSession};
use klinegp_core::Period;

struct RegularSession;

impl TradingSession for RegularSession {
    fn is_open(&self, utc_ms: i64) -> bool {
        const OPEN: i64 = 9 * 3_600_000 + 30 * 60_000;
        const CLOSE: i64 = 16 * 3_600_000;
        let time_of_day = utc_ms.rem_euclid(24 * 3_600_000);
        (OPEN..CLOSE).contains(&time_of_day)
    }
}

fn main() {
    let config = AggregationConfig::new([Period::Min1, Period::Min5, Period::Hour1])
        .with_session(Arc::new(RegularSession));
    let mut agg = TickAggregator::new(config).expect("valid periods");

    let batch = agg.push(TradeTick {
        ts_ms: 1_704_188_400_000, // 2024-01-02T09:40:00Z
        price: 102.0,
        volume: 10.0,
        turnover: None, // falls back to price * volume
    });
    assert_eq!(batch.updates.len(), 3);
    let min5 = batch
        .updates
        .iter()
        .find(|update| update.period == Period::Min5)
        .expect("Min5 is configured");
    println!("Min5 ts={} close={} turnover={}", min5.bar.ts, min5.bar.close, min5.turnover);
}
```

`AggregationConfig::new(periods)` 默认使用 `ChartTimeZone::fixed(TimeZoneOffset::UTC)` 且不设置交易时段；用 `with_timezone` 更改日历桶，用 `with_session` 过滤逐笔成交时间戳。仓库示例覆盖多周期滚动、已 seed 的历史、一笔被拒绝的非交易时段逐笔成交以及 IANA DST 周：

```sh
cargo run -p klinegp-agg --example synthetic_ticks
cargo run -p klinegp-agg --features iana-timezone --example synthetic_ticks
```

## API

所有公开项均从 crate 根（`klinegp_agg`）导出。

| 项 | 类型 | 用途 |
| --- | --- | --- |
| `TradeTick { ts_ms, price, volume, turnover }` | struct | 一笔成交。`ts_ms` 为 UTC 毫秒；`price` 与 `volume` 必须有限且非负；`turnover: Some(_)` 必须有限且非负，而 `None` 回退为 `price * volume`。 |
| `TradingSession` | trait | `is_open(&self, utc_ms: i64) -> bool` 过滤逐笔成交时间戳；`None` 表示始终开市。它不改变桶边界。 |
| `AggregationConfig` | struct | 公开字段 `periods`、`timezone` 与 `session`；`new(periods)` 默认 UTC 且无交易时段，并提供 `with_timezone` 与 `with_session` 构建器。 |
| `TickAggregator` | struct | `new(config)` 校验周期；`config()`、`seed(period, bars)`、`push(tick)` 与 `snapshot(period)`。 |
| `AggregationBatch` | struct | 按配置顺序的 `updates: Vec<PeriodUpdate>`（被忽略时为空）与 `issued: TickDisposition`。 |
| `PeriodUpdate` | struct | `period`、当前正在形成的 `bar`、其 `turnover`，以及 `closed: Option<ClosedBar>`。 |
| `ClosedBar` | struct | 由周期切换关闭的 bar 的最终 `bar` 与 `turnover`。 |
| `TickDisposition` | enum | `Applied` 或 `Ignored(TickIssue)`。 |
| `TickIssue` | enum | `OutOfOrder`、`Duplicate`、`NotTradingTime` 或 `InvalidTick(TickField)`。 |
| `TickField` | enum | `Price`、`Volume` 或 `Turnover`。 |
| `AggregationConfigError` | enum | 由 `TickAggregator::new` 返回的 `EmptyPeriods`、`DuplicatePeriod(period)` 或 `InvalidPeriod(period)`。 |
| `SeedError` | enum | `UnknownPeriod`、`AlreadyStarted`、`AlreadySeeded`、`InvalidBar`、`NotAligned` 或 `NotIncreasing`。 |

`TickIssue`、`TickField`、`TickDisposition`、`AggregationConfigError` 与 `SeedError` 均为 `#[non_exhaustive]`，因此外部匹配需要通配分支。

## 桶语义

### 固定名义时长

具有正名义时长的周期（`Second1`/`Second5`/`Second15`/`Second30`、`Min1`/`Min5`/`Min15`/`Min30`、`Hour1`/`Hour4`、`Day1`，以及 `Custom` 的秒/分/时/天跨度）对齐到 UTC epoch：桶起点为 `ts_ms.div_euclid(nominal_ms) * nominal_ms`。配置的时区不会改变这些桶。`Day1` 是固定的 24 小时 UTC 桶，不是本地日或交易日。

### 日历周期

`Week1`、`Month1`、`Year1`，以及至少一个单位的 `Custom` 周/月/年跨度，遵循所配置 `ChartTimeZone`（默认为固定 UTC）中的本地日历边界。周从本地周一 00:00 开始，月从本地当月 1 日 00:00 开始，年从本地 1 月 1 日 00:00 开始。

### DST 与最早时刻

日历桶的 `bar.ts` 是本地挂钟时间落入该桶的最早 UTC 时刻。当桶起点因春季向前跳变而在本地不存在时，该桶从跳变后的第一个时刻开始；当本地时间在秋季回退期间重复时，使用较早的一次出现。因此，一个 `Week1` 桶在跨越转换时可能持续 167 或 169 小时。

### 自定义锚点

`Custom` 日历跨度从固定锚点开始对连续单位分组：周从 1969-12-29（包含 1970-01-01 的那一周的周一）开始计数，月从 1970-01 开始，年从 1970 开始。跨度为 `0`、固定跨度溢出，或既无固定语义也无日历语义的周期，会以 `AggregationConfigError::InvalidPeriod` 被拒绝。

桶算术使用 `i128` 中间值并钳制到 `i64` 范围，因此任意 `i64` 时间戳既不会 panic 也不会溢出。空桶不产生 bar：只有逐笔成交首次落入该桶时才会创建 bar。

## 问题

`push` 按固定顺序检查：字段校验、交易时段、重复、乱序或已关闭的桶，然后才应用。任何失败都会返回 `TickDisposition::Ignored(issue)`，其 `updates` 为空，并且不触碰任何状态组成部分，包括最后一个已应用的时间戳与 tick、正在形成的 bar 与成交额。之后的有效逐笔成交仍会正常工作。

| 问题 | 何时 |
| --- | --- |
| `InvalidTick(TickField)` | 某个字段非有限或为负。按 `Price`、然后 `Volume`、然后 `Turnover` 的顺序报告第一个无效字段。 |
| `NotTradingTime` | 对于逐笔成交时间戳，配置的 `TradingSession::is_open` 返回了 `false`。 |
| `Duplicate` | 该逐笔成交在 `ts_ms`、`price`、`volume` 与 `turnover` 上完全重复上一笔已应用的逐笔成交。同一毫秒内字段不同的逐笔成交被视为不同的成交。 |
| `OutOfOrder` | `ts_ms` 早于最后应用的时间戳，或任一已配置周期的桶早于该周期最后的桶，或在没有正在形成 bar 的情况下等于其已关闭或已 seed 的桶。 |

任何 `push`，即使被忽略，也会启动聚合器：之后的 `seed` 会返回 `SeedError::AlreadyStarted`。

## Seed

`seed(period, bars)` 在首次 `push` 之前加载已收盘历史 bar，每个已配置周期至多一次。每根 bar 按顺序校验：先 `Bar::validate`，再严格递增的 `ts`，再针对该周期与配置时区检查 `ts == bucket_start`。首次失败会返回 `SeedError`，并且不写入任何内容。

```rust
use klinegp_agg::{AggregationConfig, TickAggregator};
use klinegp_core::{Bar, Period};

let mut agg = TickAggregator::new(AggregationConfig::new([Period::Min5]))
    .expect("valid aggregation config");
agg.seed(
    Period::Min5,
    &[Bar {
        ts: 1_704_188_100_000, // 2024-01-02T09:35:00Z, aligned to a 5-minute bucket
        open: 100.5,
        high: 102.0,
        low: 100.0,
        close: 101.5,
        volume: 120.0,
    }],
)
.expect("aligned seed bars");
```

成功 seed 后，最后一根 bar 被视为最近一根已收盘 bar。在新的正在形成 bar 开启之前，`snapshot(period)` 返回它；落在该已 seed 桶内的逐笔成交为 `OutOfOrder`；落于更新桶的逐笔成交会开启一根正在形成的 bar，其 `closed = None`。空切片会将该周期标记为已 seed，但不改变其状态。

`snapshot(period)` 返回当前正在形成的 bar，否则返回最近一根已收盘或已 seed 的 bar。未知或未 seed 的周期返回 `None`。

## 成交额与 Series 接线

每笔逐笔成交向每个已配置周期正在形成的 bar 贡献 `turnover = tick.turnover.unwrap_or(tick.price * tick.volume)`。`PeriodUpdate.turnover` 是当前正在形成的累计值，`ClosedBar.turnover` 是已关闭 bar 的最终值；新的正在形成 bar 会从开启它的那笔逐笔成交重新开始累计。

成交额值为非负且永不为 NaN。在正常量级下它们为有限值，但极端的有限输入若其乘积或累计和溢出 `f64`，会产生 `+infinity` 而不会 panic；有限性并非硬性保证。

`Bar` 保留其既有字段。该 crate 从不调用 GPUI、TUI 或 `Series` API：宿主决定是否将 `PeriodUpdate.bar` 写入其 `Series`，以及是否将 `turnover` 存入 `Series` 的成交额副列（sidecar）（例如使用 `Series::set_turnover`）。bar 与成交额在其他方面归宿主所有。

## `iana-timezone` feature

`iana-timezone` feature 默认关闭，并转发 `klinegp-core/iana-timezone`；该 crate 本身不依赖 `jiff`。当日历桶需要遵循 IANA 时区与 DST 规则时启用它：

```sh
cargo add klinegp-agg --features iana-timezone
```

```rust
use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick};
use klinegp_core::{ChartTimeZone, Period};

let zone = ChartTimeZone::iana("America/New_York").expect("bundled IANA zone");
let mut agg = TickAggregator::new(
    AggregationConfig::new([Period::Week1]).with_timezone(zone),
)
.expect("valid aggregation config");
let batch = agg.push(TradeTick {
    ts_ms: 1_710_054_000_000, // 2024-03-10T07:00:00Z, Sunday 03:00 EDT
    price: 100.0,
    volume: 1.0,
    turnover: None,
});
assert_eq!(batch.updates[0].bar.ts, 1_709_528_400_000);
```

在 2024-03-10 的 DST 周中，上述第一笔逐笔成交落入一个 `Week1` 桶，该桶始于本地周一 2024-03-04 00:00 EST，即 2024-03-04T05:00:00Z（`1_709_528_400_000`）。下一周始于本地周一 2024-03-11 00:00 EDT，即 2024-03-11T04:00:00Z（`1_710_129_600_000`），因此该周时长为 167 小时。过去与未来的转换使用相同的最早时刻规则。

未启用该 feature 时，固定偏移与自定义 `TimeZoneResolver` 实现仍可驱动日历桶，但 `ChartTimeZone::iana` 不可用，且默认构建不会新增 `jiff` 依赖。

## 限制与非目标

- 不内置交易日历、节假日表、交易日归属或隔夜交易时段分桶。`TradingSession` 只过滤单笔逐笔成交时间戳，从不重新定义桶边界。
- 不提供行情源、网络客户端、交易所协议或在线时区数据库更新。
- 不提供聚合器状态的持久化、序列化或检查点，也不提供多标的或多行情源路由。
- 不提供 GPUI/TUI 集成、渲染或 UI；聚合器是无头的。
- 不写入 `Series`：bar 与成交额存储归宿主所有。
- 不提供订单撮合、持仓或风险控制。
- 空桶不会用合成 bar 填充，每个周期只暴露一根正在形成的 bar；`snapshot` 返回的 bar 不含成交额。

相关：[能力](capabilities.md)、[快速开始](getting-started.md)、[数据接入](data-integration.md)、[坐标轴与显示](axes-and-formatting.md)、[版本与兼容](migration.md)。
