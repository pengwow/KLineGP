---
title: 交互与快捷键
description: 鼠标、滚轮与键盘交互、默认快捷键、弹窗与工具栏键盘导航以及交互让位规则。
---

# 交互与快捷键

本页说明图表获得焦点后的响应方式：鼠标、滚轮与键盘输入、默认快捷键、弹窗、菜单与事件标记的交互让位，以及宿主需要提供什么。窗口、焦点与指针捕获由宿主负责；KLineGP 不注册全局快捷键，只在获得焦点的图表区域内处理输入。

## 指针与滚轮

- 左键用于选择、放置与拖动。主图拖动平移在指针移动超过 `DRAG_START_THRESHOLD_PX = 3.0` 逻辑 px 后才进入拖动会话，避免一次点击被误判为拖动。
- 滚轮缩放灵敏度 `WHEEL_ZOOM_SENSITIVITY = 0.002`；缩放倍率随滚轮增量按指数计算。
- 指针移动会更新十字光标，它吸附到 bar 并发出 `CrosshairChanged`。
- 点击图例条目会切换对应指标输出的可见性；点击图例的参数入口会打开参数弹窗。
- 按压落在分隔条命中容差内时可以拖动窗格分隔条；`resizing_divider()` 报告当前正在拖动的分隔条。
- Overlay 的放置、选择、整体拖动、锚点手柄编辑与锁定/隐藏行为见[画线与覆盖物](overlays.md)；标记悬停与点击固定见[事件标记](markers.md)。
- 点击展开的分组工具栏菜单之外区域会将其收起；样式面板、参数弹窗与展开的分组菜单优先消费图表点击。
- 主图蜡烛左键单击通过阈值与命中检查时派发 `CandleBarClicked`：主图价格窗格必须可见，按下与松开必须命中同一主图蜡烛槽位与窗格，指针移动不超过 `DRAG_START_THRESHOLD_PX`（3 逻辑 px）；禁用缩放或滚动不会抑制点击通知。空白区域、坐标轴、图例、活动的 Overlay 工具/会话、标记气泡、Overlay 工具栏、参数弹窗、分组菜单/样式面板弹窗、重试横幅、分隔条、活动标记与主图隐藏均不派发。
- 滚轮缩放与左键拖动平移在视口实际变化时，在状态事件之后（`VisibleRangeChanged` 之后）派发 `ViewportAction`。滚轮缩放为指针命中的可见窗格上的 `Zoom`；左键拖动平移为按下时所在窗格上的 `Scroll`（缺失时回退到命中窗格）。键盘 `Plus`/`Minus` 派发 `Zoom`，左/右方向键 / `PageUp` / `PageDown` / `Home` / `End` 派发生效布局第一个可见窗格上的 `Scroll`；`ViewportActionKind` 为 `{ Zoom, Scroll }`。禁用开关与无效果手势不派发 `ViewportAction`。
- 拖动窗格分隔条期间不派发 `PanesChanged`；用户松开、结束拖动的鼠标离开或失焦时，仅当比例变化才先派发 `PanesChanged`，随后恰好一次 `PaneDividerDragged`（`divider_index` 与 `resizing_divider()` 一致）。无位移的松开只派发 `PaneDividerDragged`。

## 运行时缩放与平移开关

`ChartConfig.zoom_enabled` 与 `ChartConfig.scroll_enabled` 均默认 `true`，只门控用户手势与快捷键动作：

- `zoom_enabled`：鼠标滚轮与 `HotkeyAction::ZoomIn` / `ZoomOut` 动作（含自定义绑定）。
- `scroll_enabled`：左键拖动平移、键盘方向键 / `PageUp` / `PageDown` / `Home` / `End` 导航与 `HotkeyAction::Scroll*` 动作（含 `ScrollToRealTime`）。
- 开关关闭时，对应输入不改变视口或自动跟随，且在没有活动 Overlay 会话时返回未消费。程序化 `zoom_at_*`、`scroll_*` 与 `set_viewport` 始终生效。禁用缩放或滚动只禁用对应手势动作，不取消 `CandleBarClicked` 通知。
- 参数弹窗、工具栏、Overlay 绘制与拖动、标记以及分隔条拖动的优先级保持不变。
- 用 `zoom_enabled()` / `scroll_enabled()` 读取当前值，用 `set_zoom_enabled(enabled)` / `set_scroll_enabled(enabled)` 修改。setter 只写配置：不重绘、不失效场景缓存，也不清空十字光标、选择或活动工具；等值返回 `false`。

## 键盘快捷键

快捷键使用规范化按键与固定动作集合。按键枚举把具名按键与可打印字符分开，物理键位字符串不会进入配置。

### 快捷键按键

| `HotkeyKey` 变体 | 规范化按键 |
|---|---|
| `Character(char)` | 单个可打印 ASCII 字符；字母统一为小写。 |
| `ArrowLeft` | 左方向键。 |
| `ArrowRight` | 右方向键。 |
| `ArrowUp` | 上方向键。 |
| `ArrowDown` | 下方向键。 |
| `Home` | Home。 |
| `End` | End。 |
| `PageUp` | PageUp。 |
| `PageDown` | PageDown。 |
| `Plus` | `+` 或 `=`。 |
| `Minus` | `-` 或 `_`。 |
| `Escape` | Escape。 |
| `Delete` | Delete。 |
| `Backspace` | Backspace。 |
| `Enter` | Enter 或 Return。 |
| `Tab` | Tab。 |
| `Space` | 空格键。 |

### 快捷键动作

| `HotkeyAction` 变体 | 行为 |
|---|---|
| `ScrollLeft` | 向左平移一小步（默认 Left）。 |
| `ScrollRight` | 向右平移一小步（默认 Right）。 |
| `ScrollPageUp` | 向左翻一页（默认 PageUp）。 |
| `ScrollPageDown` | 向右翻一页（默认 PageDown）。 |
| `ScrollToStart` | 跳到允许的最左位置（默认 Home）。 |
| `ScrollToEnd` | 跳到最右自动跟随位置（默认 End）。 |
| `ScrollToRealTime` | 回到最新位置并恢复自动跟随。 |
| `ZoomIn` | 以绘图区中心为锚放大（默认 `+`/`=`）。 |
| `ZoomOut` | 以绘图区中心为锚缩小（默认 `-`/`_`）。 |
| `Cancel` | 取消当前交互或清除十字光标（默认 Escape）。 |
| `DeleteSelectedOverlay` | 删除选中且未锁定的 Overlay。 |
| `ToggleTheme` | 切换深色/浅色基主题，保留主题覆盖。 |
| `Suppress` | 吞掉该键但不执行任何动作。 |

### 默认键位

在启用内置键且没有自定义绑定时，图表按键位映射如下：

| 按键 | 默认动作 |
|---|---|
| `ArrowLeft` | `ScrollLeft` |
| `ArrowRight` | `ScrollRight` |
| `PageUp` | `ScrollPageUp` |
| `PageDown` | `ScrollPageDown` |
| `Home` | `ScrollToStart` |
| `End` | `ScrollToEnd` |
| `Plus`（`+`/`=`） | `ZoomIn` |
| `Minus`（`-`/`_`） | `ZoomOut` |
| `Escape` | `Cancel`：取消交互、关闭菜单与弹窗并清除十字光标。 |
| `Delete` | `DeleteSelectedOverlay`：仅选中且未锁定的 Overlay 存在时生效。 |

- `ScrollToRealTime` 与 `ToggleTheme` 没有默认键位，可通过自定义绑定到按键触发。
- 键盘平移每步移动绘图区宽度的 `KEYBOARD_PAN_FRACTION = 0.1`，键盘缩放每步乘以或除以 `KEYBOARD_ZOOM_FACTOR = 1.2`；两者都是 core 状态机常量。

### 自定义绑定与运行时替换

- 一条绑定由 `HotkeyKey`、`Modifiers` 值与 `HotkeyAction` 组成，通过 `HotkeyBinding::new(key, modifiers, action)` 构造。匹配要求五个修饰键标志（`control`、`alt`、`shift`、`platform`、`function`）全部精确相等。
- `HotkeyBindings::new()` 初始启用内置键且没有自定义绑定；`with_builtin_enabled(bool)` 控制未命中自定义绑定时是否执行内置导航；`with_binding(...)` 追加一条绑定并返回新值，同一按键与修饰键多次绑定时后追加者生效；`bindings()` 返回绑定列表，`action_for(key, modifiers)` 解析命中的动作。
- `ChartConfig.hotkeys` 设置初始绑定；`hotkeys()` 读取当前值，`set_hotkeys(hotkeys) -> bool` 在运行时替换，等值返回 `false`。
- 匹配发生在参数弹窗编辑之后、core 输入状态机之前。禁用内置键且未命中自定义绑定时，不再执行内置导航。

```rust
use klinegp_core::Modifiers;
use klinegp_gpui::{HotkeyAction, ChartConfig, HotkeyBindings, HotkeyKey};

// All five Modifiers flags must match exactly; this binding presses only Shift.
let shift = Modifiers {
    shift: true,
    ..Modifiers::default()
};

let hotkeys = HotkeyBindings::new()
    .with_binding(HotkeyKey::Character('l'), shift, HotkeyAction::ScrollLeft)
    .with_binding(HotkeyKey::Character('t'), Modifiers::default(), HotkeyAction::ToggleTheme)
    .with_builtin_enabled(true);

let config = ChartConfig {
    hotkeys: hotkeys.clone(),
    ..ChartConfig::default()
};

// Replace at runtime: returns false when the value is equal.
let changed = view.set_hotkeys(config.hotkeys.clone());
```

## 弹窗、菜单与分组工具栏键盘

- 参数弹窗编辑优先于快捷键。弹窗打开时接受键入输入，自定义指标的空字段可在首位输入负号，并支持确认、取消与错误态显示。
- 分组工具栏菜单展开且图表包装层持有焦点时，无修饰键的方向键、`Home`/`End` 或 `Tab`/`Shift+Tab` 在菜单内循环移动待确认高亮，焦点不离开图表包装层；`Enter`/`Space` 提交高亮工具，`Escape` 收起菜单，无高亮时 `Enter`/`Space` 不提交任何内容。
- 用鼠标点击分组按钮或菜单项后，焦点回到图表包装层，便于立即继续键盘操作。
- 菜单已展开时，悬停其他分组按钮会切换菜单；悬停切换后的首次点击将其固定为正常展开，再次点击才收起。菜单关闭时，悬停不会展开。

## 交互让位、焦点与无障碍

- 事件标记交互让位给活动画线工具、Overlay 对象或手柄、进行中的绘制或拖动会话、分隔条拖动、参数弹窗、样式面板与展开的分组菜单。
- 失焦（`FocusLost`）会结束分隔条拖动，并清理弹窗、菜单状态与进行中的指针会话。
- 指针离开会清除十字光标与悬停状态，并重置进行中的交互暂态；已固定的标记详情保留，按住左键拖动时不会发送 `Leave`。
- `Tab` 可聚焦图表；`accessibility_summary() -> SharedString` 返回品种、周期、bar 数、Overlay 数、选择、活动工具与主题的本地化摘要；键盘动作映射仅在图表聚焦时生效。

## 触控与窄屏

- 低于 960px 或粗指针时，文档中心首页终端与内嵌预览切换为触控布局，由宿主控件（播放/暂停、主题、周期、速度、重置）驱动内嵌 iframe；完整 Demo 本身没有触控布局。
- iframe 固定 1280×596 逻辑视口并等比缩放，触摸不会直接操作画面内的图表。
- 需要直接操作图表时请进入完整 Demo，见 [Web Demo](web-demo.md)。

## 限制

- 快捷键只映射预定义的 `HotkeyAction` 变体；不支持任意回调注册、全局快捷键或多键组合序列。
- 修饰键必须精确匹配，不支持部分匹配或前缀匹配。
- 分组工具栏不支持自定义分组、重排或搜索。
- 没有逐控件遍历的程序化键盘焦点陷阱。
- 触控与窄屏交互仅由预览宿主提供，图表视图本身不提供。

## 相关链接

- [配置与布局](api-config.md) — `ChartConfig.hotkeys` 等视图配置字段。
- [画线与覆盖物](overlays.md) — 画线、选择、拖动与工具栏控件。
- [事件标记](markers.md) — 标记悬停、固定与 Escape 关闭。
- [Web Demo](web-demo.md) — 内嵌预览的触控布局与宿主控件。
- [事件](events.md) — `CrosshairChanged` 及其它图表事件。
