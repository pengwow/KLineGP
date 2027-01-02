---
title: 数据接入
description: 数据模型、周期、异步 DataLoader 分页、push_tick、实时订阅、品种与周期切换以及常见陷阱。
---

# 数据接入

全部行情数据由宿主提供。KLineGP 负责存储、校验、聚合与渲染 bar 和 tick，但本身不内置行情源与网络客户端。`DataLoader` 可以选择实现 `subscribe` 来提供实时更新；视图随后负责管理订阅会话，并应用收到的 tick 与完整 bar。本页覆盖数据模型（`Bar`、`Tick`、`Series`、`Period`）、通过 `DataLoader` 进行的异步历史加载、实时 `push_tick` 与订阅、品种与周期切换，以及宿主接入时最常见的陷阱。视图挂载本身见[嵌入](embedding.md)。

## 数据模型

### Bar

`Bar` 是一根使用原始数值单位的 OHLCV K 线，内存布局固定为 48 字节。

| 字段 | 类型 | 单位与规则 |
|---|---|---|
| `ts` | `i64` | bar 起始时间，UTC 毫秒。严格递增由 `Series` 检查，而不是由 `Bar` 单独检查。 |
| `open` | `f64` | 起始价，原始价格单位。 |
| `high` | `f64` | 最高价，原始价格单位。 |
| `low` | `f64` | 最低价，原始价格单位。 |
| `close` | `f64` | 收盘价，原始价格单位。 |
| `volume` | `f64` | 成交量，原始成交量单位，必须非负。 |

`Bar::validate`（bar 进入 `Series` 时同样会执行）强制以下规则：

- 所有浮点字段（`open`、`high`、`low`、`close`、`volume`）必须为有限值；
- `volume >= 0`；
- `high >= max(open, close)` 且 `low <= min(open, close)`。

价格不要求为正。`ts` 必须在序列内严格递增，这条规则属于 `Series`，因此单独的 bar 可以先于相邻 bar 构造。

### Tick

`Tick` 是上游行情源已经对齐到 bar 桶的行情增量。

| 字段 | 类型 | 单位与规则 |
|---|---|---|
| `ts` | `i64` | bar 桶起始时间，UTC 毫秒，由上游完成桶对齐。 |
| `price` | `f64` | 成交价，原始价格单位，必须为有限值。 |
| `volume_delta` | `f64` | 本次 tick 的成交量增量，必须为有限值且非负。 |

`Tick::validate` 会拒绝非有限的 `price`、非有限的 `volume_delta` 以及负的 `volume_delta`。库从不会把 tick 时间戳圆整到周期边界，详见本页末尾的常见陷阱。

### Series

`Series` 是视图绘制的数据容器：一个按时间严格递增的已收盘 bar 数组，最多再加一根 forming bar（最新、尚未收盘的 bar）。

- 构造：`Series::new(symbol, period)` 创建空序列（`revision = 0`、`epoch = 0`）；`Series::from_closed(symbol, period, bars)` 用已收盘 bar 构造；`Series::from_closed_with_turnover(symbol, period, bars, turnover)` 还会挂上对齐的成交额列。两个构造器都是原子的：任一根 bar 或任一成交额非法都会使整次调用失败，不会返回部分序列。
- 读取：`len()` 统计 closed + forming，`len_closed()` 只统计 closed，`is_empty()` 在两者都不存在时为真；`get(index)` 先索引 closed 再索引 forming；`last()` 优先返回 forming；`closed()` 返回已收盘切片；`forming()` 返回可选的 forming bar。
- 成交额副列（sidecar）：可选的逐 bar 成交额列，与全部 bar（closed + forming）一一对应。未知位置以 `NaN` 保存，读取已知值请用 `turnover_at(index)`：越界、没有该列或该位置未知时返回 `None`。`set_turnover(Option<Vec<f64>>)` 用于设置或清除该列；提供的值必须有限、非负，长度必须与 bar 数量一致。
- 版本计数：`revision()` 在每次有效变更（追加、tick 更新、前插、成交额变化）时递增。`epoch()` 是历史原点：前插更早历史或改变成交额列（包括通过 `append_closed_with_turnover` 首次建立成交额 sidecar）时会递增，用于通知指标必须全量重建；仅追加更新的 bar 不会改变 `epoch()`，除非这次追加正是首次建立成交额 sidecar 的 `append_closed_with_turnover` 调用。
- 周期只是元数据：`Series` 保存 `Period` 仅用于展示与请求语义，不会把 tick 聚合成桶。

## 周期

`Period` 是 `#[non_exhaustive]` 枚举。除原有的 `Min1`、`Min5`、`Min15`、`Min30`、`Hour1`、`Hour4`、`Day1`、`Week1`、`Month1` 外，还定义 `Second1`、`Second5`、`Second15`、`Second30`、`Year1` 与 `Custom(PeriodSpec)`。库内所有时间戳均为 UTC 毫秒。`Period` 只表达请求与展示的元数据：`Series` 不会把 tick 对齐到周期边界，也不会把 tick 聚合成 bar；宿主应提供已按请求周期分桶的 bar。

`PeriodSpec { unit: PeriodUnit, span: u32 }` 将跨度与 `PeriodUnit::{Second, Minute, Hour, Day, Week, Month, Year}` 组合。例如，`Period::Custom(PeriodSpec { unit: PeriodUnit::Minute, span: 2 }).label()` 返回 `2m`，而 `Period::Custom(PeriodSpec { unit: PeriodUnit::Second, span: 5 })` 在 UTC 时间轴上的标签为 `HH:mm:ss`。

| 变体 | `label()` 示例 | `nominal_ms()` |
|---|---|---|
| `Min1`..`Day1` | `1m`、`5m`、`15m`、`30m`、`1h`、`4h`、`1d` | 固定毫秒长度，返回 `Some(...)` |
| `Week1`、`Month1`、`Year1` | `1w`、`1M`、`1Y` | `None`，长度随日历变化 |
| `Second1`、`Second5`、`Second15`、`Second30` | `1s`、`5s`、`15s`、`30s` | `Some(1000)`..`Some(30000)` |
| `Custom(PeriodSpec)` | `{span}` 加单位后缀（`s`、`m`、`h`、`d`、`w`、`M`、`Y`） | 仅 Second/Minute/Hour/Day 且跨度非零、无溢出时为 `Some(...)`；Week/Month/Year、跨度为 0 或溢出时为 `None` |

`nominal_ms()` 对 `Week1` / `Month1` / `Year1` 以及自定义的 `Week` / `Month` / `Year` 单位、跨度为 0 和乘法溢出返回 `None`。`is_intraday()` 对所有秒、分钟、小时变体，以及单位为 Second、Minute、Hour 且 `span >= 1` 的自定义周期为真。`label()` 返回表中的短标签，例如 `15s`、`1Y` 或 `2m`。自定义周期使用默认外部标签形状序列化为 `{"Custom":{"unit":"Minute","span":2}}`；`"Min1"` 等旧 JSON 值仍可读取。

## 历史加载

### DataLoader trait

```rust
pub trait DataLoader: Send + Sync {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>;

    // Optional: the default returns None, meaning real-time subscription is unsupported.
    fn subscribe(
        &self,
        req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        None
    }
}
```

`BoxFuture<T>` 即 `Pin<Box<dyn Future<Output = T> + Send + 'static>>`。库不依赖任何异步运行时：宿主可以用线程池、执行器定时器，或返回已就绪 future 的同步 fake 来实现 `load`。

`LoadRequest` 描述一页请求：

| 字段 | 类型 | 含义 |
|---|---|---|
| `symbol` | `SymbolId` | 要加载的标的。 |
| `period` | `Period` | 要加载的 bar 周期。 |
| `before_ts` | `Option<i64>` | 只请求严格早于该 UTC 毫秒时间戳的 bar；`None` 表示请求最新一页。 |
| `limit` | `usize` | 本页最多的 bar 数量。 |

`LoadResponse` 带回这一页数据：

| 字段 | 类型 | 含义 |
|---|---|---|
| `bars` | `Vec<Bar>` | 一页已收盘 bar，按时间严格递增。 |
| `turnover` | `Option<Vec<f64>>` | 可选成交额列，与 `bars` 等长，每项有限非负；`None` 表示本页没有该列。 |
| `has_more_older` | `bool` | 是否还存在更早的历史可供继续向前翻页。 |

`LoadError { message, retryable }` 用于区分可重试的传输失败与永久性失败（例如未知标的）。`LoadResponse::new(bars, has_more_older)` 是构造不带成交额列响应的快捷方法。

### Generation、票据、状态与应用结果

- `LoadKind` 为 `Latest`（最新一页替换整个序列）或 `Older`（更早的一页前插到序列头部）。
- 每次请求都会签发一个 `RequestTicket { generation, kind, request }`，响应必须带着同一个票据交回。
- `LoadStatus` 为 `Idle`（尚未发起请求）、`Loading`、`Loaded` 或 `Error { message, retryable }`；`is_loading()` 与 `error()` 是便捷读取方法。
- `LoadApply` 是应用响应的结果：`Stale`（generation 不匹配，整包丢弃且不改变任何状态）、`Ignored`（generation 匹配但没有对应的 in-flight 请求，例如重复或伪造响应，无任何副作用）、`Replaced { has_more_older }`、`Prepended { count, has_more_older }`、`Failed { retryable }`。
- generation 语义：`load_latest`、`switch_symbol`、`switch_period` 以及 Latest 重试都会推进 generation；Older 重试在能重试同一更早页时保持 generation 不变。任何票据 generation 已不匹配的响应都会被当作 `Stale` 丢弃，因此切换品种或周期后迟到的旧数据页绝不会闪回图表。generation 匹配但没有 in-flight 请求的响应会被忽略且无副作用。

宿主不要自行调用 `DataLoader::load` 再把 bar 直接塞进 `Series`，而应让视图驱动请求，并通过 `apply_load_result` 把结果交回——这是唯一同时尊重票据并统一更新序列、指标、状态与视口的位置。应用 Latest 响应时会用该页重建 `Series`（提供 `turnover` 时一并替换成交额列）；非法 bar 会使本次加载进入可重试的 `Error`，并保持原序列不变。应用 Older 响应时只保留严格早于当前最老 bar 的 bar 并前插；前插 `count` 根 bar 会把视口右边界同步右移 `count`，保证可见内容不跳动。

### 分页、重试与视图方法

- `DEFAULT_LOAD_LIMIT = 500`，即每页默认 500 根 bar。可用 `ChartConfig::load_page_size` 覆盖；传入 `0` 会回退到默认值。
- `AUTO_LOAD_OLDER_EDGE_BARS = 1.0`：当视口右边界距最左合法滚动位置不超过一根 bar 时，若状态为 `Loaded`、`has_more_older` 为真、没有 older 请求在途且当前不处于自动跟随，视图会自动请求一页更早历史。视口离开左边界后会重新解锁自动加载。
- 视图方法：`set_loader(Arc<dyn DataLoader>)` 安装加载器；`load_latest(cx)` 请求最新页；`load_older(cx)` 请求一页更早历史；`retry_load(cx)` 重试最近一次可重试失败；`switch_symbol(symbol, cx)` 与 `switch_period(period, cx)` 切换会话；`has_more_older()`、`load_status()`、`loader_generation()`、`is_loading_latest()`、`is_loading_older()` 读取控制器状态。
- 未设置加载器时 `load_latest` 返回 `false`。`load_older` 仅在状态为 `Loaded`、`has_more_older` 为真、序列非空且没有 older 请求在途时返回 `true`。未设置加载器或当前错误不可重试时 `retry_load` 返回 `false`。
- Latest 请求在途时图表会绘制“加载中”横幅。可重试失败会绘制重试横幅；`load_retry_rect()` 与 `load_banner_layout()` 暴露其几何信息（重试命中区域非 `None`）。点击横幅会调用 `retry_load`。

### 最小加载器示例

```rust
use std::sync::Arc;
use klinegp_core::Bar;
use klinegp_core::loader::{BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse};

struct StaticLoader {
    bars: Vec<Bar>,
}

impl DataLoader for StaticLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // Move the request parameters and data into the `'static` future first;
        // a real implementation queries the feed by symbol/period/before_ts.
        let mut bars = self.bars.clone();
        let limit = req.limit;
        let has_more_older = req.before_ts.is_some();
        Box::pin(async move {
            bars.truncate(limit);
            Ok(LoadResponse::new(bars, has_more_older))
        })
    }
}

// Inside a host update closure once the view exists:
view.set_loader(Arc::new(StaticLoader { bars }));
view.load_latest(cx);
```

视图会发起请求、保存票据，并在 future 完成后应用响应。如果宿主在该请求在途期间切换了品种或周期，响应会带着过期的 generation 到达，并被作为 `Stale` 丢弃。

## 实时 tick

`push_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError>` 直接转发到 `Series::apply_tick`：

| `TickOutcome` | 含义 |
|---|---|
| `UpdatedForming` | 与当前 forming 同桶：`high = max`、`low = min`、`close = price`、`volume += volume_delta`；`open` 与 `ts` 不变。 |
| `RolledForming` | tick 晚于当前 forming：旧 forming 收盘进入 closed 数组，tick 以 `open = high = low = close = price` 新建 forming。 |
| `StartedForming` | 原本没有 forming，且 tick 晚于最后一根已收盘 bar（或尚无已收盘 bar）：tick 创建第一根 forming。 |
| `Dropped(DropReason)` | tick 被丢弃，序列保持不变。 |

`DropReason` 解释丢弃原因：

- `StaleLowerTs { tick_ts, forming_ts }`：tick 时间早于当前 forming 桶的起始时间。
- `AlreadyClosed { tick_ts, last_closed_ts }`：没有 forming，且 tick 时间不晚于最后一根已收盘 bar 的起始时间。

宿主必须遵守两条约定：

1. **`push_tick` 不会触发重绘。** 有效 tick 只会把视图标记为脏并递增待消费的实时更新计数，**不会**调用 `cx.notify()`。宿主需要在推送 tick 的同一个 update/timer 回调里对自己的实体调用 `cx.notify()` 来调度重绘。下一次 prepaint 会消费脏标记、增量同步指标，并仅在必要时重建场景。`is_realtime_dirty()` 可读取该标记。
2. **被丢弃或非法的 tick 不改变任何状态。** 被丢弃的 tick 不会改变 `revision` 和任何 bar 数据；`price` 非有限或 `volume_delta` 非有限/为负的 tick 返回 `Err(SeriesError::InvalidTick)`，同样不改变序列。

```rust
use klinegp_core::{Tick, TickOutcome};

// `ts` must already be aligned to the start of the bar bucket by the feed adapter.
let tick = Tick {
    ts: 1_704_067_260_000,
    price: 101.25,
    volume_delta: 12.0,
};
match view.push_tick(tick) {
    Ok(TickOutcome::UpdatedForming) => { /* same bucket: forming bar merged */ }
    Ok(TickOutcome::RolledForming) => { /* previous forming bar closed, new one started */ }
    Ok(TickOutcome::StartedForming) => { /* first forming bar created */ }
    Ok(TickOutcome::Dropped(reason)) => { /* stale or already-closed tick; state unchanged */ }
    Err(error) => { /* invalid tick; series unchanged */ }
}

// push_tick never notifies the view. The host schedules the repaint itself:
cx.notify();
```

## 实时订阅

`DataLoader::subscribe` 是可选的实时契约。默认实现返回 `None`，因此只实现 `load` 的现有加载器无需修改，编译与行为保持不变。需要推送实时更新的加载器实现 `subscribe`；视图在需要订阅时以当前品种与周期调用它。

| 类型 | 作用 |
|---|---|
| `SubscribeRequest` | 订阅参数 `{ symbol, period }`，对应视图当前显示的品种与周期。 |
| `RealtimeSink` | 由视图创建的线程安全发送端。加载器在自己的行情线程中调用 `send(update)`；`send` 不阻塞 UI，订阅被停止或替换后返回 `Err(RealtimeSinkClosed)`。 |
| `RealtimeUpdate` | 一条更新：`Tick(Tick)` 表示已按桶对齐的 tick，`Bar(RealtimeBar)` 表示完整 bar。 |
| `RealtimeBar` | `{ bar: Bar, turnover: Option<f64> }`。`Some` 会把成交额写入当前 forming bar（必要时创建列）；`None` 保持当前成交额位置不变。 |
| `RealtimeSubscription` | 订阅 future 完成时返回的句柄。`unsubscribe(&self)` 停止行情源，幂等、可从任意线程调用，且不得阻塞等待网络 IO。 |
| `RealtimeSubscribeFuture` | `subscribe` 返回的装箱 future，解析为 `Result<Box<dyn RealtimeSubscription>, LoadError>`。 |

`RealtimeStatus` 是 `#[non_exhaustive]` 枚举，共五种状态：`Idle`（没有订阅会话）、`Unsupported`（加载器的 `subscribe` 返回了 `None`）、`Subscribing`（订阅 future 仍在等待）、`Subscribed`（更新经 sink 流动）与 `Error { message, retryable }`（订阅失败或更新通道已关闭）。

### 手动控制与自动生命周期

`realtime_status()` 返回当前 `RealtimeStatus`。`restart_realtime(cx)` 先拆除当前会话，再为当前品种与周期发起新订阅；加载器受理请求时返回 `true`。没有加载器或序列为空时状态为 `Idle` 并返回 `false`；加载器未实现 `subscribe` 时进入 `Unsupported` 并返回 `false`。`stop_realtime(cx)` 停止会话并释放资源，返回是否确实停止了内容。

视图也会自动管理订阅：

- Latest 加载成功、序列非空且加载器实现了 `subscribe` 时，视图为新数据发起订阅。`load_latest`、`switch_symbol`、`switch_period`、`set_data`、`set_loader`、Latest 的 `retry_load` 与丢弃视图都会先拆除旧会话；`load_older` 与 Older 重试不影响当前订阅。
- 订阅失败或不受支持不会改变 `LoadStatus` 或 `Series` 数据。订阅出错或更新通道关闭会进入 `Error { message, retryable }`；调用 `restart_realtime(cx)` 可重新订阅。
- 拆除或替换后，旧 sink 会以 `RealtimeSinkClosed` 失败，不会污染新会话。订阅 future 若在其会话被替换后才完成，会立即退订且不改写当前状态。
- `Unsupported` 不会自动重试；安装支持 `subscribe` 的加载器后，请调用 `restart_realtime(cx)`。

### 应用更新与 bar 语义

视图在 UI 执行器上按批排空更新队列。一批内按到达顺序通过 `Series::apply_tick` 或 `Series::apply_bar` 逐条应用；只有有效且未被丢弃的更新才置脏并递增待消费的实时更新计数。一批结束时只派发一次事件、至多通知一次重绘；非法、过期或丢弃的更新不改变任何状态，也不会 panic。sink 不会阻塞 UI：发送只入队而无需等待帧，发送频率由宿主控制，成功发送的更新不会被静默丢弃。

`push_bar(&mut self, bar: Bar, turnover: Option<f64>) -> Result<BarOutcome, SeriesError>` 转发到 `Series::apply_bar`，与 `push_tick` 一样不通知视图，下一帧由宿主调度。`Series::apply_bar` 的语义：

- 已有 forming bar 时：相同 `ts` 的 bar 全量替换 forming（`UpdatedForming`，不做 `max`/`min` 合并）；更晚的 `ts` 把旧 forming 原样收盘并建立新 forming（`RolledForming`）；更早的 `ts` 以 `StaleLowerTs { bar_ts, forming_ts }` 丢弃。
- 没有 forming bar 时：`ts` 不晚于最后一根已收盘 bar 的 bar 以 `AlreadyClosed { bar_ts, last_closed_ts }` 丢弃；否则成为第一根 forming（`StartedForming`）。
- `BarOutcome` 为 `UpdatedForming`、`RolledForming`、`StartedForming` 或 `Dropped(BarDropReason)`。bar 与显式的 `turnover` 都在修改前校验；被丢弃或非法的 bar 不改变序列及其 `revision`。
- 成交额 sidecar 跟随 forming bar：首次 `Some` 会为历史 bar 建立列（未知位置为 `NaN`）并推进 `epoch`；后续 `Some` 覆盖当前 forming 位置，`None` 保留原值，新 forming bar 追加未知位置。已收盘 bar 不会被改写。

不依赖任何异步运行时的最小 `subscribe` 实现：

```rust
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use klinegp_core::loader::{
    BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse, RealtimeSink,
    RealtimeSubscribeFuture, RealtimeSubscription, RealtimeUpdate, SubscribeRequest,
};
use klinegp_core::{Bar, RealtimeBar};

struct DemoLoader;

struct DemoSubscription {
    stop: Arc<AtomicBool>,
}

impl RealtimeSubscription for DemoSubscription {
    fn unsubscribe(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl DataLoader for DemoLoader {
    fn load(&self, _req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // A non-empty Latest page lets the view start the subscription automatically.
        let bars = vec![Bar {
            ts: 1_704_067_200_000,
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: 10.0,
        }];
        Box::pin(async move { Ok(LoadResponse::new(bars, false)) })
    }

    fn subscribe(
        &self,
        _req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        std::thread::spawn(move || {
            let mut ts = 1_704_067_260_000_i64;
            while !thread_stop.load(Ordering::SeqCst) {
                let update = RealtimeUpdate::Bar(RealtimeBar {
                    bar: Bar {
                        ts,
                        open: 100.0,
                        high: 101.0,
                        low: 99.0,
                        close: 100.5,
                        volume: 10.0,
                    },
                    turnover: Some(1_000.0),
                });
                if sink.send(update).is_err() {
                    break; // Unsubscribed or replaced: the sink is closed.
                }
                ts += 60_000;
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let subscription: Box<dyn RealtimeSubscription> = Box::new(DemoSubscription { stop });
        Some(Box::pin(async move { Ok(subscription) }))
    }
}
```

安装该加载器后，`view.set_loader(Arc::new(DemoLoader)); view.load_latest(cx);` 会加载初始页，并在 Latest 响应成功且序列非空时自动开始订阅。行情线程持续通过 sink 发送更新，直到 `unsubscribe` 设置停止标志或 `send` 返回 `RealtimeSinkClosed`。

## 切换品种与周期

`switch_symbol(symbol, cx)` 与 `switch_period(period, cx)` 要求已经用 `set_loader` 安装加载器；没有加载器时返回 `false` 且不改变视图。切换成功时，视图会：

- 推进 generation，丢弃所有在途响应（旧数据不会闪回）；
- 立即用新的空 `Series::new(symbol, period)` 替换当前序列——旧数据立刻消失，不存在“先保留旧数据等新页到达”的模式；
- 针对空序列重建全部指标；
- 把视口重置为右边界自动跟随，清除十字光标与交互暂态，并关闭已打开的参数弹窗；
- 立即为新品种或新周期发起 Latest 请求。

库不提供品种选择器的额外 API；品种与周期的来源由宿主决定，宿主只需调用这两个方法。

## 限制与常见陷阱

- **tick 未按周期桶对齐。** `Series` 从不会把 tick 时间戳圆整到周期边界。请在上游把 `ts` 对齐到桶起始时间，否则一分钟 bar 开始几秒后的 tick 会另开一个桶。
- **乱序或过期的响应。** 必须尊重 `generation` 与 `RequestTicket`，不要绕过 `apply_load_result`，也不要自行把结果写进 `Series`。切换后迟到的响应按设计为 `Stale`；没有 in-flight 请求的重复或伪造响应为 `Ignored` 且无副作用。
- **空序列起始。** 用 `Series::new` 配 `set_data(series, cx)`，或从空序列开始调用 `load_latest`。`set_data` 会把加载控制器重置为 `Idle` 同时保持 generation 单调递增，因此旧的 in-flight 响应永远不会被应用到新数据上。
- **非有限数值与负成交量会被拒绝。** NaN 或无穷的 OHLCV、负成交量、负 tick 增量以及非递增时间戳都会被拒绝而不是被修复。宿主应先校验数据再交给库；非法的 Latest 页会表现为可重试的 `Error`。
- **时区。** `Bar.ts` 与 `Tick.ts` 始终是 UTC 毫秒；时区只影响显示文本与 `TimeLabelContext.timezone`。设置图表级 `ChartTimeZone`（固定偏移、宿主解析器，或启用 `iana-timezone` 的 IANA），并开启 `DisplayOptions` 的 `show_timezone_suffix` 以显示 tooltip 后缀。标签与 tooltip 逐时间戳解析，因此 DST 切换与回退重复小时逐 bar 显示；不做本地时间切桶或交易时段处理。
- **更早页按时间过滤。** Older 响应只贡献严格早于当前最老 bar 的数据；如果没有更早的 bar，`has_more_older` 会变为 false 且不前插任何数据。
- **不内置行情源、网络客户端与定时器。** 库不会自行建立 socket、轮询或重订阅。连接、传输层重试（暴露为 `LoadError { retryable: true }` 即可复用内置横幅重试）与真正的 `subscribe` 实现都由宿主负责；只有当 `DataLoader::subscribe` 已实现时，视图才会驱动订阅会话。

## 相关链接

- [嵌入](embedding.md) — 视图挂载与宿主更新生命周期。
- [指标](indicators.md) — 序列数据变化时指标实例如何重建。
- [View API 速查](api-view.md) — 数据与加载方法的分组签名速查。
