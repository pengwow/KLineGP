---
title: 坐标轴与显示
description: 同窗格多 Y 轴、价格轴模式、轴布局选项、显示精度与时区，以及刻度与 tooltip 格式化器。
---

# 坐标轴与显示

每个窗格拥有一组有序的 Y 轴和一条共享的底部时间轴。窗格可以显示主轴，以及左右两侧额外的外置轴或内置轴；每个轴都有自己的价格轴模式、方向与固定范围。格式化叠加在其上：`DisplayOptions` 控制精度、千分位、尾零折叠与固定 UTC 偏移，可选回调则替换轴刻度标签与 OHLC tooltip 行。

## 多 Y 轴

一个 `YAxis` 值配置一个轴。窗格在 `y_axes` 中按绘制顺序保存它们。

| 字段 | 类型 | 含义 |
|---|---|---|
| `id` | `YAxisId` | 窗格内稳定标识。`YAxisId::PRIMARY` 即 `YAxisId(0)`，也是默认值。 |
| `side` | `YAxisSide` | `Left` 或 `Right`。外置轴决定所在侧；内置轴决定标签带贴近绘图区的哪一边。 |
| `inside` | `bool` | 在绘图区内部的标签带中绘制该轴，不占用外部轴宽。 |
| `mode` | `PriceScaleMode` | 价格映射模式：`Linear`、`Log` 或 `Percent`。 |
| `reverse` | `bool` | 为 `true` 时反转纵向价格方向（高价出现在下方）。 |
| `range` | `AxisRange` | `Auto` 或固定原始价格范围。 |

`YAxis::right_linear()` 是默认值，也是默认布局中每个窗格使用的模板：id 为 `YAxisId::PRIMARY`、位于 `Right`、外置（`inside = false`）、`Linear`、`reverse = false`、`AxisRange::Auto`。`YAxis::new(id, side, mode)` 创建附加轴，除给定的 id、侧别与模式外沿用同样的默认值；可用 `with_inside`、`with_reverse`、`with_range` 与 `with_auto_range` 链式调整。

## 轴语义

- 同一窗格内 `y_axes` 的第一个条目是主轴。以 `None` 绑定的指标，或绑定到不存在的 id 的指标，都会回退到该主轴。
- `inside = true` 的轴只占用绘图区内部的标签带，不缩减绘图区宽度。
- 同侧每个外置轴各占一份配置的 Y 轴宽度；左侧与右侧外置轴分别从各自一侧扣除宽度。
- 轴、绑定、模式或布局选项变化时会重新求解轴布局；指标绑定与轴定义分开保存。

## 轴范围

- `AxisRange` 有两种形式：`Auto`（默认）与 `Fixed { min, max }`。Auto 根据绑定的可见数据自动缩放；Fixed 使用给定的原始价格域并关闭自动范围计算。
- 固定范围仅在上下界均有限且 `min < max` 时生效；其他固定范围回退到 `Auto`。
- 固定范围与 `PriceScaleMode::Log` 组合时还要求 `min > 0`。
- `Percent` 仍会先执行自动缩放得到正基期参考价，再把固定上下界套用到结果范围上。

## 价格轴模式

| 模式 | 映射与标签语义 |
|---|---|
| `PriceScaleMode::Linear` | 把原始价格线性映射到绘图区高度；刻度与 tooltip 显示原始价格。 |
| `PriceScaleMode::Log` | 对价格的自然对数做线性映射。小于或等于零的价格无法映射，固定范围要求 `min > 0`。 |
| `PriceScaleMode::Percent` | 位置映射与 `Linear` 相同。`reference_price` 为首可见 bar 的收盘价，用于百分比标签与换算。 |

`ChartConfig.price_scale_mode` 覆盖主图窗格主轴的模式；其他轴继续使用各自的 `YAxis.mode`。非主轴或其他窗格的轴可用 `update_y_axis` 修改。

## 轴相关视图 API

| 方法 | 行为 |
|---|---|
| `y_axes(pane)` | 按绘制顺序返回窗格已配置的 Y 轴；第一个是主轴。未知窗格返回 `None`。 |
| `y_axis(pane, axis_id)` | 按稳定 id 查找一个已配置的轴。 |
| `y_axis_layouts(pane)` | 最近一次布局中各轴的求解矩形；首次布局前或未知窗格返回 `None`。 |
| `axis_scales(pane)` | 最近一次已构建场景中各轴解析出的价格范围；尚未构建或场景缓存已失效时返回 `None`。 |
| `price_scale(pane)` | 解析出的窗格主轴 `PriceScale`。 |
| `add_y_axis(pane, axis, cx)` | 运行时追加一个轴。重复 id 或未知窗格返回 `false`；若 `y_axes` 为空，新轴成为主轴。 |
| `update_y_axis(pane, axis, cx)` | 按 id 替换已有轴配置。未知 id 或值相同返回 `false`。 |
| `remove_y_axis(pane, axis_id, cx)` | 删除一个轴。显式绑定到被删轴的指标会重置回主轴（`None`）。删除主轴时，`None` 绑定会自动跟随新的第一个轴；删空后窗格重新使用隐式 `YAxisId::PRIMARY`。 |
| `set_indicator_axis(id, y_axis_id, cx)` | 把指标绑定到所在窗格的某个轴；`None` 或未知 id 表示主轴。绑定未变化时返回 `false`。 |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | 用指定轴把连续数据索引与原始价格换算为场景局部逻辑像素。不做未知轴回退：未知轴、尚未绘制、缓存失效或非有限输入均返回 `None`。 |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | 同上，从 UTC 毫秒时间戳出发在指定轴上换算。 |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | 在指定轴上做逆换算。 |

`*_on_axis` 系列换算使用该轴解析出的范围，因此 `reverse` 与固定范围都会体现在返回的 y 坐标中。普通的 `convert_to_pixel` 与 `convert_from_pixel` 始终使用窗格主轴。

## 轴布局选项

`AxisLayoutOptions` 保存布局求解使用的三个共享尺寸，其默认值就是布局常量：

| 字段 | 类型 | 默认常量 |
|---|---|---|
| `x_axis_height` | `f64` | `DEFAULT_TIME_AXIS_HEIGHT`（28 逻辑 px） |
| `y_axis_width` | `f64` | `DEFAULT_PRICE_AXIS_WIDTH`（76 逻辑 px） |
| `gap` | `f64` | `DEFAULT_PANE_GAP`（0 逻辑 px） |

- `AxisLayoutOptions::new(x_axis_height, y_axis_width, gap)` 构造时不校验；`is_valid()` 要求三个值均为有限非负数（0 合法）。
- 可用 `with_x_axis_height`、`with_y_axis_width` 与 `with_gap` 链式修改单个字段。
- `axis_layout_options()` 读取当前选项，`set_axis_layout_options(options, cx)` 原子替换它们。非法值或未变化的值返回 `false` 且不修改布局、缓存或状态；成功时用最近一次可用矩形重新求解布局并请求重绘。
- `x_axis_height` 是底部共享时间轴高度，`y_axis_width` 是每个外置价格轴的宽度，`gap` 是相邻窗格之间的间距。

## 显示选项

`DisplayOptions` 控制数值与时间显示。默认值为 `price_precision = None`、`volume_precision = None`、`group_thousands = true`、`trim_trailing_zeros = true`、`timezone = TimeZoneOffset::UTC`、`show_timezone_suffix = false`。

| 字段 | 类型 | 默认值 | 含义 |
|---|---|---|---|
| `price_precision` | `Option<u8>` | `None` | `None` 按刻度步长或 tooltip 数值自适应 2..=12 位小数；`Some` 强制该小数位并夹到 `0..=MAX_PRICE_PRECISION`。 |
| `volume_precision` | `Option<u8>` | `None` | `None` 保持旧的两位成交量小数格式；`Some` 强制该小数位，并夹到 `0..=MAX_PRICE_PRECISION`。 |
| `group_thousands` | `bool` | `true` | 只在整数部分插入 `,` 千分位分隔符。 |
| `trim_trailing_zeros` | `bool` | `true` | 折叠小数尾零与末尾小数点。 |
| `timezone` | `TimeZoneOffset` | `TimeZoneOffset::UTC` | 用于时间轴标签与 tooltip 时间的固定 UTC 偏移。 |
| `show_timezone_suffix` | `bool` | `false` | 在 tooltip 时间末尾追加时区标签（如 ` UTC+8`）。 |

两个精度字段都会夹到 `0..=MAX_PRICE_PRECISION`（12）：例如 `Some(255)` 按 12 位小数格式化。`SymbolMeta` 优先于全局 `DisplayOptions`；标的精度未设置时回退到全局值。`DisplayOptions::with_symbol_meta(meta)` 是唯一的合并入口，执行 `meta.price_precision.or(display.price_precision)` 与 `meta.volume_precision.or(display.volume_precision)`。视图会在有效显示选项中合并当前标的元数据，因此宿主通常只设置其中一层，不需要手动组合。

`TimeZoneOffset` 以分钟保存固定偏移，东为正。`TimeZoneOffset::new(minutes)` 接受 `-840..=840`，超出范围返回 `None`；`TimeZoneOffset::UTC` 是零偏移。`label()` 生成 `UTC`、`UTC+8`、`UTC+5:30` 或 `UTC-3` 形式的标签。全部数据时间戳始终保持 UTC 毫秒，只在格式化时应用偏移。

## 刻度与 tooltip 格式化器

`AxisTickFormatters` 最多携带两个可选回调，默认为空；未设置的回调沿用内置标签。回调只替换展示文本，不改变刻度位置、范围、网格线、十字光标或数据值。

- `AxisTickFormatters::with_price(F)` 安装 `Fn(PriceLabelContext, &str) -> String` 回调，入参为只读上下文与内置标签文本。
- `AxisTickFormatters::with_time(F)` 安装 `Fn(TimeLabelContext, &str) -> String` 回调。
- 回调结果为空、纯空白或含控制字符时回退到内置标签。

`PriceLabelContext` 描述一个价格刻度：

| 字段 | 类型 | 含义 |
|---|---|---|
| `pane` | `PaneId` | 刻度所属窗格。 |
| `axis_id` | `YAxisId` | 刻度所属轴；空 `y_axes` 的隐式主轴为 `YAxisId::PRIMARY`。 |
| `mode` | `PriceScaleMode` | 该轴最终采用的缩放模式。 |
| `value` | `f64` | 原始价格值；`Percent` 模式也传原始价格，而非百分比。 |

`TimeLabelContext` 描述一个时间刻度：

| 字段 | 类型 | 含义 |
|---|---|---|
| `period` | `Period` | 当前序列周期。 |
| `index` | `usize` | 该刻度的全局 0 基 bar 下标。 |
| `timestamp_ms` | `i64` | 该 bar 的 UTC 毫秒时间戳。 |
| `timezone` | `TimeZoneOffset` | 当前显示选项使用的固定 UTC 偏移。 |

`TooltipFormatter` 封装 OHLC tooltip 内容回调。`TooltipFormatter::new()` 初始为空并沿用内置七行；`with_lines(F)` 安装 `Fn(TooltipContext, &[String]) -> Vec<String>` 回调，入参为上下文与当前内置行文本。

| 字段 | 类型 | 含义 |
|---|---|---|
| `pane` | `PaneId` | 命中的窗格；单窗格构建器使用 `PaneId(0)`。 |
| `index` | `usize` | 当前吸附 bar 的 0 基下标。 |
| `period` | `Period` | 当前序列周期。 |
| `bar` | `Bar` | 当前吸附 bar 的原始 OHLCV 值。 |
| `previous_close` | `Option<f64>` | 前一根 bar 的收盘价（存在且有限时）。 |
| `change_percent` | `Option<f64>` | 相对前收的涨跌百分比（可计算且有限时）。 |

- 返回空 `Vec` 会隐藏 tooltip；非空结果最多保留 `MAX_TOOLTIP_LINES`（32）行。
- 保留的任一行是空白或含控制字符时，整体结果回退到内置七行。
- 该格式化器不改变十字光标、轴气泡、命中窗格、数据或视口。

| 视图方法 | 行为 |
|---|---|
| `tick_formatters()` | 当前轴刻度格式化器。 |
| `set_tick_formatters(formatters, cx)` | 替换刻度格式化器；等值或相同共享回调返回 `false`。 |
| `tooltip_formatter()` | 当前 OHLC tooltip 格式化器。 |
| `set_tooltip_formatter(formatter, cx)` | 替换 tooltip 格式化器；等值或相同共享回调返回 `false`。 |
| `display_options()` | 当前显示选项。 |
| `set_display_options(options, cx)` | 替换显示选项；未变化返回 `false`。 |

```rust
use klinegp_core::{
    AxisTickFormatters, PriceLabelContext, PriceScaleMode, TooltipContext, TooltipFormatter,
};

let tick_formatters = AxisTickFormatters::new()
    .with_price(|context: PriceLabelContext, text| match context.mode {
        PriceScaleMode::Percent => text.to_owned(),
        PriceScaleMode::Linear | PriceScaleMode::Log => format!("{text} CNY"),
    })
    .with_time(|_context, text| text.to_owned());

view.set_tick_formatters(tick_formatters, cx);

let tooltip_formatter = TooltipFormatter::new().with_lines(|context: TooltipContext, lines| {
    let mut next = lines.to_vec();
    next.push(format!("Range: {:.2}-{:.2}", context.bar.low, context.bar.high));
    next
});

view.set_tooltip_formatter(tooltip_formatter, cx);
```

## 大数格式化

`format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String` 用 `BigNumberStyle::{International, Chinese}`（`Clone`、`Copy`、`Debug`、`PartialEq`、`Eq`）把大数值格式化为带后缀的短字符串；`format_decimal` 仍是可选千分位/去尾零的定点格式化函数。

- `decimals` 夹到 `MAX_PRICE_PRECISION`（`12`）。`NaN`、`inf`、`-inf` 与 `format_decimal` 一致（`"NaN"`、`"inf"`、`"-inf"`）；零、`-0.0` 以及四舍五入到零的小负数输出不带负号的固定小数位数值（如 `"0.00"`）。不加千分位逗号。
- 绝对值达到档位阈值才加后缀：`International` 为 `K`(1e3) / `M`(1e6) / `B`(1e9) / `T`(1e12)，`Chinese` 为 `万`(1e4) / `亿`(1e8) / `万亿`(1e12)。低于最小档原样输出固定小数位数值，如 `format_big_number(999.0, 2, BigNumberStyle::International) == "999.00"`。
- 升档按**四舍五入后的显示值**判断（`International` 相邻比 1000、`Chinese` 相邻比 10000，可连跨多级），最高档不再升档：`99_999_996.0`（2 位小数、`Chinese`）得到 `"1.00亿"`，`1.5e16`（`Chinese`）得到 `"15000.00万亿"`；负数保留 `-` 并按绝对值升档（`-1234.5` -> `"-1.23K"`）。

```rust
use klinegp_core::{BigNumberStyle, format_big_number};

assert_eq!(format_big_number(999_999.6, 2, BigNumberStyle::International), "1.00M");
assert_eq!(format_big_number(99_999_996.0, 2, BigNumberStyle::Chinese), "1.00亿");
assert_eq!(format_big_number(1.5e15, 2, BigNumberStyle::International), "1500.00T");
assert_eq!(format_big_number(-1234.5, 2, BigNumberStyle::International), "-1.23K");
```

## 限制

- 时区仅支持固定 UTC 偏移，不支持 IANA 时区、夏令时或区域化日期格式。
- 格式化器只替换展示文本，不能改变刻度位置、范围、网格线、十字光标、命中测试、数据或视口。
- 标记详情卡片可见时 OHLC tooltip 会被抑制；卡片关闭后恢复原 `TooltipFormatter`。
- `MAX_TOOLTIP_LINES` 限制自定义 tooltip 行数；任一行空白或含控制字符都会整体回退到内置行。
- `DisplayOptions.price_precision` 上限为 `MAX_PRICE_PRECISION`，强制精度不能超过 12 位小数；`Log` 轴无法映射小于或等于零的价格。

## 相关链接

- [View API 速查](api-view.md) — 轴、显示与格式化器 setter 的分组方法表。
- [配置与布局](api-config.md) — `ChartConfig` 字段与默认窗格布局。
- [核心数据类型](api-types.md) — `YAxis`、`DisplayOptions`、`TimeZoneOffset` 与格式化器上下文的字段级速查。
- [主题与外观](theming.md) — 为轴、网格线、tooltip 与十字光标着色的主题 token。
