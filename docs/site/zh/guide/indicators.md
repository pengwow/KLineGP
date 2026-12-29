---
title: 指标
description: 27 个内置指标的默认参数与输出、图例开关、参数弹窗与 Y 轴绑定。
---

# 指标

KLineGP 内置 27 个指标，并提供编译期 Rust 自定义指标扩展路径。每个指标都是绑定到某个 `PaneId` 的实例：它读取当前图表序列，在该窗格内绘制输出，并拥有自己的图例条目、输出可见性标记与参数弹窗。本页先列出内置指标目录及其默认参数与输出，再说明实例的创建、管理、参数修改与 Y 轴绑定。

## 定位

- `ChartConfig::default()` 使用四窗格分析布局，并绑定五个指标实例：主价格窗格 `PaneId(0)` 上的 MA(20) 与 MA(60)，成交量窗格上的 VOL，MACD 窗格上的 MACD(12, 26, 9)，以及 RSI 窗格上的 RSI(6, 12, 24)。
- `ChartConfig::single_pane()` 只有一个窗格且没有指标。
- 指标只基于当前图表序列计算，不跨品种、不跨周期；切换序列后所有实例都会基于新数据重建。
- 指标实例按图表视图持有。内置指标集合是固定的；自定义指标按 `KLineChartView` 在 Rust 中注册，并通过同一套视图 API 创建。

## 核心概念

| 类型 | 作用 |
|---|---|
| `IndicatorKind` | 27 个内置指标种类的枚举。`IndicatorKind::ALL` 按下表顺序列出全部种类；`default_params()` 返回默认参数数组；`name()` 返回短显示名（`MA`、`BOLL`、`MACD` 等）；`param_count()` 与 `param_labels_for(locale)` 描述参数。 |
| `IndicatorParams` | 有序的 `f64` 参数数组。 |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`。可用 `IndicatorKey::new(kind, params)`（不校验）、`IndicatorKey::default_for(kind)` 或 `IndicatorKey::ma(20)`、`IndicatorKey::macd(12, 26, 9)`、`IndicatorKey::rsi(&[6, 12, 24])` 等快捷构造器创建；`validate()` 校验参数个数、有限性、整数约束、范围与参数关系；`display_name()` 生成如 `MACD(12,26,9)` 的显示名。 |
| `IndicatorId` | `u32` 标识（`pub struct IndicatorId(pub u32)`），由视图/`IndicatorSet` 分配。 |
| `IndicatorBinding` | 初始绑定项 `{ id, pane, key, y_axis_id }`，在构造视图时使用。 |
| `IndicatorSpec` | 实例身份：`Builtin(IndicatorKey)` 或 `Custom(CustomIndicatorKey)`。 |
| `IndicatorSet` | 视图持有的集合：条目、输出可见性与参数键。通过 `view.indicators()` 读取（`len`、`entries`、`entry(id)`、`spec(id)`、`builtin_key(id)`、`is_visible(id, output)`）。 |
| `Indicator` | 计算定义：`outputs()`（`OutputSpec` 列表）、`warmup()`、`create_state()` 以及带默认实现的 `recompute_all()`。 |
| `IndicatorState` | 增量状态机：`step(&Bar, &mut [f64])`、可选的 `step_with_turnover` 与常量大小的 `snapshot()`。 |
| `OutputSpec` | 单个输出：`id: OutputId`、`name`、`draw: OutputDraw`、`color: OutputColor`。 |

`create_indicator(&IndicatorKey) -> Option<Box<dyn Indicator>>` 用合法键构造一个独立的内置指标（非法键返回 `None`）。视图 API 内部使用同一套校验，因此非法键永远不会创建或替换实例。

## 内置指标

下表按 `IndicatorKind::ALL` 顺序列出全部 27 个种类。默认参数顺序与 `IndicatorKind::default_params()` 一致，括号内为对应位置的 `param_labels_for` 标签；输出按输出下标顺序列出。

| Kind | 名称 | 默认参数（顺序同 `param_labels_for`） | 输出（图元） |
|---|---|---|---|
| `Ma` | MA | `[20]`（周期） | `MA`（折线） |
| `Ema` | EMA | `[20]`（周期） | `EMA`（折线） |
| `Vol` | VOL | `[]` | `VOL`（柱状，成交量色） |
| `Macd` | MACD | `[12, 26, 9]`（快线、慢线、信号） | `DIF`（折线）、`DEA`（折线）、`MACD`（柱状，Sign 色） |
| `Boll` | BOLL | `[20, 2]`（周期、倍数） | `MID`、`UPPER`、`LOWER`（折线） |
| `Kdj` | KDJ | `[9, 3, 3]`（周期、K 平滑、D 平滑） | `K`、`D`、`J`（折线） |
| `Rsi` | RSI | `[6, 12, 24]`（周期1、周期2、周期3） | `RSI6`、`RSI12`、`RSI24`（折线，名称随参数变化） |
| `Sma` | SMA | `[12, 2]`（周期、权重） | `SMA`（折线） |
| `Bbi` | BBI | `[3, 6, 12, 24]`（周期1、周期2、周期3、周期4） | `BBI`（折线） |
| `Bias` | BIAS | `[6, 12, 24]`（周期1、周期2、周期3） | `BIAS6`、`BIAS12`、`BIAS24`（折线，名称随参数变化） |
| `Brar` | BRAR | `[26]`（周期） | `BR`、`AR`（折线） |
| `Cci` | CCI | `[20]`（周期） | `CCI`（折线） |
| `Dmi` | DMI | `[14, 6]`（周期、ADX 周期） | `PDI`、`MDI`、`ADX`、`ADXR`（折线） |
| `Cr` | CR | `[26, 10, 20, 40, 60]`（周期、MA1 周期、MA2 周期、MA3 周期、MA4 周期） | `CR`、`MA1`、`MA2`、`MA3`、`MA4`（折线） |
| `Psy` | PSY | `[12, 6]`（周期、MA 周期） | `PSY`、`MAPSY`（折线） |
| `Dma` | DMA | `[10, 50, 10]`（周期1、周期2、MA 周期） | `DMA`、`AMA`（折线） |
| `Trix` | TRIX | `[12, 9]`（周期、MA 周期） | `TRIX`、`MATRIX`（折线） |
| `Obv` | OBV | `[30]`（MA 周期） | `OBV`、`MAOBV`（折线） |
| `Vr` | VR | `[26, 6]`（周期、MA 周期） | `VR`、`MAVR`（折线） |
| `Wr` | WR | `[6, 10, 14]`（周期1、周期2、周期3） | `WR1`、`WR2`、`WR3`（折线） |
| `Mtm` | MTM | `[12, 6]`（周期、MA 周期） | `MTM`、`MAMTM`（折线） |
| `Sar` | SAR | `[2, 2, 20]`（起始加速因子、加速步长、加速上限） | `SAR`（圆点，Midpoint 色） |
| `Ao` | AO | `[5, 34]`（短周期、长周期） | `AO`（柱状，Rising 色） |
| `Roc` | ROC | `[12, 6]`（周期、MA 周期） | `ROC`、`MAROC`（折线） |
| `Pvt` | PVT | `[]` | `PVT`（折线） |
| `Emv` | EMV | `[14, 9]`（周期、MA 周期） | `EMV`、`MAEMV`（折线） |
| `Avp` | AVP | `[]` | `AVP`（折线） |

`IndicatorKey::validate` 强制执行的参数规则：

- `Ma`、`Ema`：周期为 `1..=1000` 的整数。`Vol`：无参数。`Pvt`、`Avp`：无参数。
- `Macd`：三个参数均为 `1..=1000` 的整数，且 `fast < slow`（快线小于慢线）。
- `Boll`：周期为 `2..=1000` 的整数，倍数为 `0.1..=10.0` 的有限小数。
- `Kdj`、`Rsi`：三个参数均为 `1..=1000` 的整数。
- `Sma`：周期与权重均为 `1..=1000` 的整数，且权重不能超过周期。
- `Ao`：短周期与长周期均为 `1..=1000` 的整数，且短周期小于长周期。
- `Sar`：三个参数均为 `0.01..=100.0` 的有限小数，且起始加速因子不能超过加速上限。
- 其余周期类参数（`Bbi`、`Bias`、`Brar`、`Cci`、`Dmi`、`Cr`、`Psy`、`Dma`、`Trix`、`Obv`、`Vr`、`Wr`、`Mtm`、`Roc`、`Emv`）均为 `1..=1000` 的整数。

输出图元为 `OutputDraw::Line`（折线）、`OutputDraw::Histogram`（以零为基线的柱状）与 `OutputDraw::Circle`（按 bar 位置为每个有限值绘制一个圆点）。颜色语义由显示层按当前主题解析：

- `OutputColor::Palette(i)` 使用 `theme.series_palette[i % 8]`。
- `OutputColor::Volume` 按 bar 方向：`close >= open` 用 `theme.volume_up`，否则用 `theme.volume_down`。
- `OutputColor::Sign`：值 `>= 0` 用 `theme.up`，否则用 `theme.down`。
- `OutputColor::Midpoint`：值小于该 bar 的 `(high + low) / 2` 用 `theme.up`，否则用 `theme.down`；缺少对应 bar 时该点不绘制。
- `OutputColor::Rising`：当前值大于上一 bar 的原始输出（缺失或非有限视为负无穷）时用 `theme.up`，否则用 `theme.down`；因此首根 bar 按上升着色。

## 在视图中添加与管理实例

| 方法 | 行为 |
|---|---|
| `create_indicator(pane, key, cx) -> Option<IndicatorId>` | 在窗格主轴创建实例。非法键或未知窗格返回 `None` 且不修改状态。 |
| `create_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx) -> Option<IndicatorId>` | 同上，但绑定到指定 Y 轴；未知轴 id 会被归一为主轴。 |
| `remove_indicator(id, cx) -> bool` | 删除实例及其图例/自动范围绑定。若副图窗格因删除而不再有指标，会一并移除该窗格（主图始终保留）。 |
| `create_indicator_pane(key, insert: PaneInsert, cx) -> Option<(PaneId, IndicatorId)>` | 与 `create_indicator` 一样校验内置 key，然后原子创建新的指标窗格及其实例。`PaneInsert::After(pane)` 插入到已有窗格之后（目标未知时失败），`PaneInsert::End` 追加到布局末尾。新窗格默认高度比例 0.16、单个右侧线性轴，指标立即与当前序列同步并属于新窗格；任何失败都不改变状态。 |
| `remove_pane(pane, cx) -> bool` | 移除非主图窗格及其指标；主图或未知 id 返回 `false`。其余窗格 id 不重排，`remove_indicator` 删空副图即自动移除窗格的规则保留。 |
| `indicators() -> &IndicatorSet` | 读取当前条目、参数键、输出与逐输出可见性。 |
| `toggle_indicator_output(id, output_index, cx) -> bool` | 翻转单个输出的可见性，与点击图例中对应输出等效。 |

```rust
let id = view
    .create_indicator(
        PaneId(1),
        IndicatorKey::default_for(IndicatorKind::Macd),
        cx,
    )
    .expect("valid key and existing pane");

// Toggle the visibility of output index 1 (DEA), then change the parameters.
view.toggle_indicator_output(id, 1, cx);
view.set_indicator_key(id, IndicatorKey::macd(8, 21, 5), cx);

// Removing the last indicator of a non-main pane also removes that pane.
view.remove_indicator(id, cx);
```

新实例会立即与当前序列同步，且全部输出初始可见。`create_indicator` / `create_indicator_on_axis` 不会改变当前选择、活动画线工具与视口。

## 图例、输出与参数

- **图例**：每个窗格显示指标短名（`MA(20)`、`MACD(12,26,9)`、`VOL` 等）及其各输出。点击某个输出条目即可切换该输出，与调用 `toggle_indicator_output` 等效；隐藏的输出不参与绘制，也不参与该窗格价格轴的自动范围计算。十字光标悬停在图表上时，可见输出会在标签后追加当前 bar 的数值（例如 `MA(20): 1203.45`、`DIF: 0.153`），数值随 bar 移动更新；指针离开后恢复为纯标签；暖机期、缺失或越界的 bar 不显示数值。
- **参数弹窗**：`open_param_dialog(id, cx)` 为内置或已注册的自定义实例打开参数弹窗（未知 id 或无参数指标如 `Vol` 返回 `false`）。`confirm_param_dialog(cx)` 校验并应用编辑后的数值（非法输入会保留弹窗并显示错误）；`cancel_param_dialog(cx)` 不做修改直接关闭；`param_dialog()` 返回当前弹窗状态或 `None`。
- **非弹窗参数更新**：`set_indicator_key(id, key, cx)` 在弹窗之外替换参数键。它会校验新键、重建运行时、与当前序列同步、保留已有输出的可见性（新输出默认可见），并在对应弹窗打开时将其关闭。非法键或未知 id 返回 `false` 且旧实例保持不变。

## Y 轴绑定

`set_indicator_axis(id, y_axis_id: Option<YAxisId>, cx)` 把实例绑定到所在窗格的某个 Y 轴。`None` 表示窗格主轴（已配置的第一个轴，默认右侧线性）；未知轴 id 会被归一为 `None`。绑定只清理场景缓存并请求重绘，不会重算指标数据。多轴布局与自定义轴的配置见 [View API 速查](api-view.md) 中的坐标轴方法。

## 自定义指标

自定义指标是编译进宿主 crate 的普通 Rust 代码，按视图注册，不涉及脚本、动态库或热加载。

- `IndicatorDefinition` 提供稳定的 `id()`（非空 ASCII、最多 128 字节，允许 `.`、`_`、`-`、`:`）、显示名 `name()`、参数描述 `parameters() -> &'static [IndicatorParamSpec]` 以及工厂 `build(&IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>`。
- `IndicatorParamSpec::integer(label, default, min, max)` 与 `IndicatorParamSpec::decimal(label, default, min, max)` 描述数值参数（闭区间、元数据有限、默认值落在区间内）。
- `Indicator` 提供 `outputs()`（`OutputSpec` 的 `draw` 支持 `OutputDraw::Line` / `Step` / `Histogram` / `Circle` / `Band`，以及 `OutputColor` 语义）、`warmup()` 和 `create_state()`（`IndicatorState` 支持 `next(&IndicatorInput)` 增量更新与可选 `compute_batch` 并行计算）。
- `IndicatorRegistry` 保存注册在某个 `KLineChartView` 上的定义。`register_indicator(Arc<dyn IndicatorDefinition>)` 会先校验元数据、用默认参数试建原型并校验输出元数据，全部通过后才写入；重复 id 或非法定义会被拒绝。
- 注册后用 `create_registered_indicator(pane, CustomIndicatorKey::new(id, params), cx)` 或 `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` 创建实例；两者返回 `Result<IndicatorId, IndicatorBuildError>`，失败时不会留下半成品实例。已注册实例与内置指标一样复用图例输出开关、参数弹窗与 Y 轴绑定。`set_registered_indicator_params(id, key, cx)` 用于更新已有自定义实例的参数（只允许同一份定义；更换定义、非法参数或未知 id 都会返回错误并保持旧实例不变）。
- `indicator_registry()` 返回当前视图的注册表。注册只影响该视图，不修改已有指标、布局或场景。
- 除每个 View 自己的 `IndicatorRegistry` 外，还可用 `IndicatorCatalogBuilder` 构建只读 `IndicatorCatalog`，通过 `view.set_indicator_catalog(Some(Arc<IndicatorCatalog>))` 跨 View 共享（本地注册表优先）。`Step` 提供阶梯线，`Band { other }` 提供双边界带状填充；`set_indicator_output_style` 覆盖逐输出颜色/线宽；`view.indicator_snapshots()` 捕获可序列化的规格、轴绑定、可见性与样式（当前仅捕获，尚无恢复接口）。详见[自定义指标](custom-indicators.md)。

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

完整可编译示例（定义、状态、注册与窗口搭建）见 [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs)。

## 限制

- 仅支持数值参数，没有字符串、布尔或枚举参数。
- 输出绘制使用 `OutputSpec` 原语（Line、Step、Histogram、Circle、Band）；`Band` 在两条 `Line`/`Step` 边界间填充，不提供任意自定义绘制回调。
- 指标只读取当前图表序列：不支持跨品种或跨周期计算，除可选成交额副列外不接入额外数据源。
- 自定义指标仅支持编译期 Rust：不支持脚本、DSL、Python、动态库、热加载、自定义图元或第三方序列化协议。
- 内置指标种类固定为 27 个；自定义种类通过 `CustomIndicatorKey` 引用，不会加入 `IndicatorKind`。
- 指标与输出可见性状态保存在内存中。`view.indicator_snapshots()` 可将其捕获供宿主存储（当前版本仅捕获，工作区持久化推迟到后续版本）。

## 相关链接

- [快速开始](getting-started.md) — 安装 crate 并打开第一个窗口。
- [能力](capabilities.md) — 完整公开能力与已知边界。
- [画线与覆盖物](overlays.md) — 与指标共享窗格和样式模型的画线层。
- [View API 速查](api-view.md) — 指标管理与 Y 轴的分组方法表。
