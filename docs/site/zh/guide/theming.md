---
title: 主题与外观
description: Theme token、深浅预设、ThemeOverrides、界面语言，以及主题颜色与图表形态的分工。
---

# 主题与外观

KLineGP 的主题是数据而不是全局状态：宿主在创建视图时注入一个 `Theme` 值，之后可以替换它、在两个预设之间切换，或叠加局部 `ThemeOverrides`。主题为坐标轴、网格线、蜡烛、tooltip 与覆盖物着色，与任何文档站主题无关。

## 定位

- `Theme` 由宿主注入，不是全局单例；两个视图可以同时使用不同的主题。
- `Theme::dark()` 与 `Theme::light()` 是两个内置预设，均采用红涨（含平盘）、绿跌配色。
- 主题只承载颜色数据，不控制图表形态、布局、数据或界面语言。

## 主题 token

`Theme` 恰好包含十二个 token。每个颜色都是 `Color { r, g, b, a }`，通道范围 `0..=255`，alpha 为直通（非预乘）通道。

| Token | 类型 | 含义 |
|---|---|---|
| `bg` | `Color` | 绘图区背景色。 |
| `grid` | `Color` | 网格线颜色。 |
| `axis_line` | `Color` | 坐标轴线颜色。 |
| `axis_text` | `Color` | 坐标轴标签文字颜色。 |
| `up` | `Color` | 上涨与平盘蜡烛颜色（预设为红色）。 |
| `down` | `Color` | 下跌蜡烛颜色（预设为绿色）。 |
| `volume_up` | `Color` | 上涨成交量柱颜色。 |
| `volume_down` | `Color` | 下跌成交量柱颜色。 |
| `crosshair` | `Color` | 十字光标颜色。 |
| `tooltip_bg` | `Color` | tooltip 背景色。 |
| `tooltip_text` | `Color` | tooltip 文字颜色。 |
| `series_palette` | `[Color; 8]` | 指标、覆盖物与标记使用的 8 色调色板。 |

`Color` 是主题、Overlay 样式与标记样式共享的核心颜色类型。`Theme::with_overrides(&ThemeOverrides) -> Theme` 返回叠加覆盖层后的新主题，不修改基主题。

## 切换与覆盖

| 视图方法 | 行为 |
|---|---|
| `theme()` | 返回当前生效主题，即基主题叠加覆盖层后的结果。 |
| `base_theme()` | 返回未叠加覆盖层的基主题。 |
| `theme_overrides()` | 返回当前局部覆盖层。 |
| `set_theme(theme, cx)` | 替换基主题并保留已有覆盖层继续叠加。它清理文本缓存、使场景缓存失效并请求重绘，不重建实体。 |
| `set_theme_overrides(overrides, cx)` | 替换局部覆盖层。值相同时返回 `false`；否则重建生效主题、清理缓存并重绘。 |
| `clear_theme_overrides(cx)` | 清除全部覆盖并恢复基主题；没有覆盖时返回 `false`。 |
| `toggle_theme(cx)` | 在预设间切换：深色切到浅色，其他基主题切到深色。返回主题是否实际改变。 |
| `is_light_theme()` | 基主题是否等于 `Theme::light()`；覆盖层不影响该判定。 |

`ThemeOverrides` 用 `Option` 字段镜像十二个主题 token，包括 `series_palette: Option<[Color; 8]>`。`ThemeOverrides::new()` 创建空覆盖层，`is_empty()` 报告是否所有字段均为 `None`，`apply_to(&Theme)` 生成未覆盖 token 沿用基主题的新主题。链式 `with_*` 构造器设置单个字段；`series_palette` 按完整 8 色数组整体替换，不支持按下标逐个修改。

```rust
use klinegp_core::{Color, ThemeOverrides};

let overrides = ThemeOverrides::new()
    .with_bg(Color { r: 0x0B, g: 0x0F, b: 0x14, a: 0xFF })
    .with_grid(Color { r: 0x21, g: 0x26, b: 0x2D, a: 0xFF })
    .with_up(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF })
    .with_down(Color { r: 0x3F, g: 0xB9, b: 0x50, a: 0xFF });

view.set_theme_overrides(overrides, cx);
```

GPUI 适配层在一个地方完成核心颜色到 GPUI 颜色的转换：`rgba(color: Color)` 返回 GPUI `Rgba`（0.0..=1.0 通道，不做预乘），`hsla(color: Color)` 返回 GPUI `Hsla`，用于烘焙后的文本 run 颜色。

## 语言与字体

- `Locale::{ZhCn, EnUs}` 列出两种受支持的界面语言。`Locale::ALL` 按稳定顺序返回两者，默认值为 `ZhCn`。
- `locale()` 返回当前语言，`set_locale(locale, cx)` 切换语言。真实变化会同步翻译已打开的参数弹窗、清理文本缓存、使场景失效并请求重绘；等值返回 `false`。`ChartConfig.locale` 设置初始语言。
- 界面语言只影响展示文字；数字格式由 `DisplayOptions` 控制，时间格式由图表级 `ChartTimeZone` 控制（`DisplayOptions.show_timezone_suffix` 控制 tooltip 后缀），不受语言影响。
- `font_family: Option<SharedString>` 在 `ChartConfig` 中设置字体族；`None` 使用 GPUI 默认的 `.SystemUIFont`。`font_family` 没有运行时 setter。

## 主题颜色与图表形态

`ChartStyle` 选择主图序列的绘制形态，与主题颜色分开。`ChartConfig.chart_style` 设置初始形态，`chart_style()` 读取它，`set_chart_style(style, cx)` 在运行时切换；真实变化只使场景缓存失效并请求重绘。

| 形态 | 绘制方式 |
|---|---|
| `ChartStyle::CandleSolid` | 实心蜡烛与贯穿全高的影线；默认值，也是历史渲染方式。 |
| `ChartStyle::CandleStroke` | 全部蜡烛为空心轮廓，影线在实体上下分开绘制。 |
| `ChartStyle::CandleUpStroke` | 上涨蜡烛（`close > open`）为空心，其余为实心。 |
| `ChartStyle::CandleDownStroke` | 下跌蜡烛（`close < open`）为空心，其余为实心。 |
| `ChartStyle::Ohlc` | 竖线表示最高最低价，左短横为开盘价、右短横为收盘价，无实体填充。 |
| `ChartStyle::Area` | 收盘价折线加深至绘图区底边的半透明填充；孤立单点绘制小圆点。 |

颜色由主题提供：`up` 与 `down` 为蜡烛着色（`close >= open` 视为上涨，含平盘），`Area` 的折线使用 `series_palette[0]`。图表形态只影响主图序列，不影响指标输出、坐标轴、成交量窗格或数据。

## 限制

- 只有 `Theme` / `ThemeOverrides` 列出的十二个 token，不支持任意扩展 token。
- 主题不是全局的，由每个视图持有并由宿主注入。
- `OverlayStyle.color` 与 `MarkerStyle.color` 都使用 `OverlayColor`：`Palette(index)` 对应 8 色 `series_palette`（`0..8`），`Custom(Color)` 可为任意 RGBA；`MarkerStyle` 还携带 `shape: MarkerShape`。
- `set_theme` 与 `toggle_theme` 保留当前覆盖层；要完全回到预设需另行调用 `clear_theme_overrides` 清除覆盖。
- `is_light_theme()` 把基主题与 `Theme::light()` 比较；自定义基主题会被 `toggle_theme` 视为深色。

## 相关链接

- [配置与布局](api-config.md) — `ChartConfig` 字段，包括 `chart_style`、`locale`、`theme_overrides` 与 `font_family`。
- [画线与覆盖物](overlays.md) — 使用主题色板或自定义 RGBA 颜色的 Overlay 样式。
- [事件标记](markers.md) — 索引主题调色板的标记样式。
- [坐标轴与显示](axes-and-formatting.md) — 与主题颜色分离的显示格式化选项。
