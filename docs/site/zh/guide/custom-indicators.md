---
title: 自定义指标
description: 在 KLineChartView 中实现、注册、创建并更新编译期 Rust 自定义指标。
---

# 自定义指标

自定义指标用编译进宿主 crate 的普通 Rust 代码扩展固定的内置指标集合。定义实现 `IndicatorDefinition`，提供数值参数元数据并构建增量 `Indicator`。宿主在具体的 `KLineChartView` 上注册定义、基于定义创建实例，之后可以在不重建视图的情况下替换实例参数。

本页说明扩展契约，逐步讲解 `HighLowChannelDef` 示例，并列出视图 API 与限制。内置指标行为见[指标](indicators.md)。

## 定位

- 自定义指标在编译期编译进宿主自己的 Rust crate，不涉及脚本、动态库、热加载或运行时注册协议。
- 注册表属于单个 `KLineChartView` 实例，而不是全局表。在一个图表上注册的定义不会出现在另一个视图中。
- 首版只支持数值参数，并复用现有的输出图元（折线、柱状与圆点）及既有的主题颜色语义。
- 已注册实例与内置实例行为一致：加入窗格图例、参与价格轴自动范围、打开共享参数弹窗，并通过同一套视图方法绑定 Y 轴。

## 接口

### IndicatorDefinition

`IndicatorDefinition` 是一个自定义指标的编译期描述。`id` 是保存在 `IndicatorSpec` 中的稳定身份；`name` 是图例与参数弹窗使用的基础显示名，不包含自动追加的参数后缀。

| 方法 | 契约 |
|---|---|
| `id(&self) -> &str` | 稳定定义 id。必须是非空 ASCII 标识符，最多 128 字节；允许 `.`、`_`、`-`、`:`，例如 `example.high-low-channel`。 |
| `name(&self) -> &str` | 非空基础显示名。参数值由注册表追加（`NAME(p1,p2)`），因此名称本身不能包含参数。 |
| `parameters(&self) -> &'static [IndicatorParamSpec]` | 按实例参数顺序排列的数值参数元数据。默认实现返回空切片。 |
| `build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>` | 用已校验的参数构建一个计算实例。工厂拒绝这组参数时返回 `IndicatorBuildError::Invalid`。 |

### Indicator

`Indicator` 描述输出并创建计算这些输出的增量状态机。该 trait 为 `Send + Sync`，内置与自定义指标共用。

| 方法 | 契约 |
|---|---|
| `outputs(&self) -> &[OutputSpec]` | 至少一个输出。`OutputId` 必须从 0 起连续；输出名称必须非空且不重复。 |
| `warmup(&self) -> usize` | 前 `warmup` 根 bar（`0..warmup`）的所有输出均为缺失。 |
| `create_state(&self) -> Box<dyn IndicatorState>` | 创建一个从空状态开始、逐根推进的增量状态。 |
| `recompute_all(&self, series: &Series) -> Vec<Vec<f64>>` | 输出优先（output-major）顺序的全量参考结果。默认实现从空状态重放同一套 `step_with_turnover` 与 forming `snapshot`；仅在需要独立数学参考对拍时才覆盖。 |

### IndicatorState

`IndicatorState` 是增量计算单元。视图每根 bar 推进一步，并用快照重算 forming bar 而不修改已提交状态。

| 方法 | 契约 |
|---|---|
| `step(&mut self, bar: &Bar, out: &mut [f64])` | 推进一根 bar。`out.len()` 等于输出个数；缺失值写 `f64::NAN`。 |
| `step_with_turnover(&mut self, bar: &Bar, turnover: Option<f64>, out: &mut [f64])` | 带该 bar 可选已知成交额副列值推进一根 bar。默认实现转调 `step`，因此不依赖成交额的指标无需覆盖。 |
| `snapshot(&self) -> Box<dyn IndicatorState>` | 用于重算 forming bar 的常量大小状态副本，不得复制历史输出数组。 |

### 输出与颜色

`OutputSpec` 是单个输出声明：`{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`。`OutputId` 是 `outputs()` 中的 0 基下标。

- `OutputDraw::Line` 用折线连接有限值。
- `OutputDraw::Histogram` 绘制以零为基线的柱状。
- `OutputDraw::Circle` 在每个有限值处以 bar 位置绘制一个圆点。

`OutputColor` 由显示层按当前主题解析：

| 取值 | 解析后的颜色语义 |
|---|---|
| `OutputColor::Palette(u8)` | 使用 `theme.series_palette[index % 8]`。 |
| `OutputColor::Volume` | 当 bar 收盘不低于开盘时使用 `theme.volume_up`，否则使用 `theme.volume_down`。 |
| `OutputColor::Sign` | 值 `>= 0` 时使用 `theme.up`，否则使用 `theme.down`。 |
| `OutputColor::Midpoint` | 值小于该 bar 的 `(high + low) / 2` 时使用 `theme.up`，否则使用 `theme.down`；缺少该 bar 时跳过该点。 |
| `OutputColor::Rising` | 当前值大于上一 bar 的原始输出（缺失或非有限视为负无穷）时使用 `theme.up`，否则使用 `theme.down`。 |

### 参数

`IndicatorParamSpec` 描述一个数值参数。其字段表同时供参数弹窗与校验使用：

| 字段 | 类型 | 含义 |
|---|---|---|
| `label` | `&'static str` | 参数弹窗中的字段标签，不能为空白。 |
| `default` | `f64` | 新建实例及注册定义原型时使用的默认值。 |
| `min` | `f64` | 闭区间下界。 |
| `max` | `f64` | 闭区间上界。 |
| `integer` | `bool` | 取值与元数据是否必须为整数。 |

可用 `IndicatorParamSpec::new(label, default, min, max, integer)`、`IndicatorParamSpec::integer(label, default, min, max)` 或 `IndicatorParamSpec::decimal(label, default, min, max)` 构造参数描述。

- 注册时校验元数据：标签非空白、上下界与默认值均有限、`min <= max`、默认值落在闭区间内，并且整数参数的元数据必须为整数。
- 创建或更新实例时校验每个参数值：必须有限、在要求时必须是整数，并落在闭区间内。

### 身份、注册表与错误

| 类型 | 作用 |
|---|---|
| `CustomIndicatorKey` | 实例键 `{ definition: IndicatorDefId, params: IndicatorParams }`，用 `CustomIndicatorKey::new(def_id, params)` 构造。 |
| `IndicatorSpec` | 实例身份：`Builtin(IndicatorKey)` 或 `Custom(CustomIndicatorKey)`。 |
| `IndicatorDefId` | 经过校验的定义 id；`is_valid()` 检查 ASCII 标识符规则。 |
| `IndicatorRegistry` | 按视图持有的定义表，提供 `new`、`len`、`is_empty`、`definition`、`register` 与 `build`。内置指标不在此表中。 |
| `IndicatorDefinitionError` | 注册失败：元数据 `Invalid` 或定义 id `Duplicate`。注册失败时不写入任何内容。 |
| `IndicatorBuildError` | 实例创建或参数更新失败：`UnknownDefinition` 或参数 `Invalid`。 |

## 实现一个定义

可编译示例 [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) 实现了一个滚动最高/最低价通道。下面的结构是自定义指标的推荐模板：

- 定义结构体 `HighLowChannelDef` 返回 id `example.high-low-channel` 与显示名 `CHANNEL`。
- 它声明一个整数参数 `Window`，默认值 `20`，闭区间范围 `2..=240`。
- 仓库示例 `examples/custom_indicator.rs` 使用本地化标签 `"窗口"`；下方代码块为保持跨语言一致使用 `"Window"`。标签是编译期 `&'static str`，会原样显示。
- 计算体 `HighLowChannel` 声明三个输出：`UPPER`（`Line`、`Palette(0)`）、`LOWER`（`Line`、`Palette(1)`）与 `MID`（`Circle`、`Palette(2)`）。
- `warmup()` 返回 `period - 1`，在窗口填满前的前 `period - 1` 根 bar 输出缺失。
- 状态用一个长度不超过窗口的 `VecDeque` 保存 `(high, low)` 对，窗口填满后写出 `UPPER`、`LOWER` 及其中点。
- `snapshot()` 克隆常量大小的状态（窗口及其长度），`recompute_all` 沿用默认实现。

```rust
use std::collections::VecDeque;

use klinegp_core::{
    Bar, Indicator, IndicatorBuildError, IndicatorDefinition, IndicatorParamSpec,
    IndicatorParams, IndicatorState, OutputColor, OutputDraw, OutputId,
    OutputSpec,
};

const DEF_ID: &str = "example.high-low-channel";
const PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::integer("Window", 20.0, 2.0, 240.0)];

struct HighLowChannel {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl HighLowChannel {
    fn new(period: usize) -> Self {
        let outputs = vec![
            OutputSpec {
                id: OutputId(0),
                name: "UPPER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            },
            OutputSpec {
                id: OutputId(1),
                name: "LOWER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(1),
            },
            OutputSpec {
                id: OutputId(2),
                name: "MID".into(),
                draw: OutputDraw::Circle,
                color: OutputColor::Palette(2),
            },
        ];
        Self { period, outputs }
    }
}

struct HighLowState {
    period: usize,
    window: VecDeque<(f64, f64)>,
}

impl Indicator for HighLowChannel {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(HighLowState {
            period: self.period,
            window: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for HighLowState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.window.push_back((bar.high, bar.low));
        if self.window.len() > self.period {
            self.window.pop_front();
        }
        if self.window.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let upper = self
            .window
            .iter()
            .map(|(high, _)| *high)
            .fold(f64::NEG_INFINITY, f64::max);
        let lower = self
            .window
            .iter()
            .map(|(_, low)| *low)
            .fold(f64::INFINITY, f64::min);
        out[0] = upper;
        out[1] = lower;
        out[2] = (upper + lower) / 2.0;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            window: self.window.clone(),
        })
    }
}

struct HighLowChannelDef;

impl IndicatorDefinition for HighLowChannelDef {
    fn id(&self) -> &str {
        DEF_ID
    }

    fn name(&self) -> &str {
        "CHANNEL"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = match params.as_slice() {
            [period] => *period,
            _ => return Err(IndicatorBuildError::invalid("expected one period")),
        };
        if !period.is_finite() || period.fract() != 0.0 || !(2.0..=240.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "period must be an integer between 2 and 240",
            ));
        }
        Ok(Box::new(HighLowChannel::new(period as usize)))
    }
}
```

## 注册、创建与更新

| 视图方法 | 行为 |
|---|---|
| `register_indicator(Arc<dyn IndicatorDefinition>)` | 在当前视图的注册表注册定义。重复 id、非法元数据、默认参数被拒或默认构建失败时返回 `IndicatorDefinitionError` 且不写入任何内容。注册只让定义可用于后续创建，不修改现有指标、布局或场景。 |
| `create_registered_indicator(pane, key, cx)` | 在窗格主轴创建实例并返回 `Result<IndicatorId, IndicatorBuildError>`。未知定义、非法参数、未知窗格或 id 耗尽时返回错误，且不留下半成品实例。 |
| `create_registered_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx)` | 同上，但绑定到指定 Y 轴（`Some` id 绑定该轴；`None` 或未知轴 id 会归一为主轴，与内置指标创建规则一致）。 |
| `create_registered_indicator_pane(key, insert: PaneInsert, cx)` | 原子创建新的指标窗格及其已注册实例，返回 `Result<(PaneId, IndicatorId), IndicatorBuildError>`。未知定义或非法参数保留原始 `IndicatorBuildError`（`UnknownDefinition` 或 `Invalid`）；`PaneInsert::After` 目标未知或 pane/indicator id 耗尽返回 `Invalid`。失败不会留下半成品窗格或实例，成功时指标立即与当前序列同步。 |
| `set_registered_indicator_params(id, key, cx)` | 替换已有自定义实例的参数并返回 `Result<bool, IndicatorBuildError>`。只接受同一定义；相同参数返回 `Ok(false)`。 |
| `indicator_registry()` | 返回视图 `IndicatorRegistry` 的引用，宿主可读取 `len`、`is_empty` 与已注册定义。 |

- `set_registered_indicator_params` 成功时从当前序列重建运行时、归零增量状态、保留窗格、轴绑定与输出可见性、关闭该实例的参数弹窗并请求重绘。参数非法、更换定义 id 或未知指标时返回错误且旧实例保持不变。
- 已注册实例复用内置指标的图例、输出开关、参数弹窗入口与 Y 轴绑定。弹窗确认时将编辑值交由注册表按 `IndicatorParamSpec` 元数据校验（有限性、整数与范围）；失败时保留弹窗并显示错误，旧实例保持不变。
- 注册表只影响当前视图；其他视图各自保留自己的定义与实例。

```rust
use std::sync::Arc;

use klinegp_core::{CustomIndicatorKey, PaneId};

let indicator_id = chart.update(cx, |view, cx| {
    // The registry belongs to this view; registering the same id twice is an error.
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom indicator definition");

    let id = view
        .create_registered_indicator(
            PaneId(0),
            CustomIndicatorKey::new("example.high-low-channel", [20.0]),
            cx,
        )
        .expect("registered definition and valid parameters");

    // Update the parameters outside the dialog; only the same definition is accepted.
    let changed = view
        .set_registered_indicator_params(
            id,
            CustomIndicatorKey::new("example.high-low-channel", [40.0]),
            cx,
        )
        .expect("same definition with valid parameters");
    assert!(changed);

    assert_eq!(view.indicator_registry().len(), 1);
    id
});
```

## 限制

- 仅支持数值参数，没有字符串、布尔或枚举参数类型。
- 输出仅限 `OutputDraw::Line`、`OutputDraw::Histogram` 与 `OutputDraw::Circle` 及既有 `OutputColor` 语义，不支持自定义绘制图元。
- 指标只读取当前图表序列，不支持跨品种或跨周期计算；可选的成交额副列是唯一的额外输入。
- 自定义指标仅支持编译期 Rust：不支持脚本语言、DSL 或 Python，不支持动态库、热加载、自定义图形图元或第三方序列化协议。
- 注册表按 `KLineChartView` 隔离，不存在共享的全局注册表，视图之间也不会互相同步。
- 自定义指标不会被持久化。指标布局、参数与可见性保存在内存中，由宿主自行负责存储。

## 相关链接

- [指标](indicators.md) — 27 个内置指标、图例、输出开关与参数弹窗。
- [View API 速查](api-view.md) — 指标管理与 Y 轴绑定的分组方法表。
- [快速开始](getting-started.md) — 安装 crate 并运行 `custom_indicator` 示例。
