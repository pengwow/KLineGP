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
- 按住平台主修饰键（macOS 为 Command，其他平台为 Control）点击 Overlay 只切换选中而不拖动；Shift + 在空白绘图区拖动进行框选，松开时选中可见对象；拖动任意选中的未锁定对象会成组移动整个选择。
- 文本编辑等待宿主模态回写期间，Escape 取消、点击外部取消并消费事件、失焦保留编辑态以便宿主模态提交或取消，其余指针/滚轮/键盘手势被阻止；详见[画线与覆盖物](overlays.md)。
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
| `DeleteSelectedOverlay` | 兼容旧宿主的动作：删除 primary 选中且未锁定的 Overlay；0.7.0 不再带默认键位。 |
| `CopySelectedOverlays` | 复制全部选中对象到 View 内部剪贴板（默认平台主修饰键+C）。 |
| `CutSelectedOverlays` | 原子复制并删除全部选中未锁定对象；混合锁定选择整体拒绝（默认平台主修饰键+X）。 |
| `PasteOverlays` | 按 `PasteOffset::Auto` 规则粘贴 View 内部剪贴板（默认平台主修饰键+V）。 |
| `DuplicateSelectedOverlays` | 以固定时间偏移再制选择（默认平台主修饰键+D）。 |
| `SelectAllOverlays` | 选中全部可见对象（默认平台主修饰键+A）。 |
| `DeleteSelectedOverlays` | 将全部选中未锁定对象作为一条历史删除（默认 Delete 与 Backspace）。 |
| `ToggleTheme` | 切换深色/浅色基主题，保留主题覆盖。 |
| `PreviousMarker` | 选中上一个可导航的事件标记（按锚点时间排序并循环）；默认 `[`。仅存在目标时才消费按键。 |
| `NextMarker` | 选中下一个可导航的事件标记（按锚点时间排序并循环）；默认 `]`。仅存在目标时才消费按键。 |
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
| 平台主修饰键+C / X / V / D / A | `CopySelectedOverlays` / `CutSelectedOverlays` / `PasteOverlays` / `DuplicateSelectedOverlays` / `SelectAllOverlays`。平台主修饰键在 macOS 为 Command，其他平台为 Control。 |
| `Delete` / `Backspace` | `DeleteSelectedOverlays`：以一条历史删除全部选中未锁定对象；锁定选择保留。 |
| `[` | `PreviousMarker`：选中上一个已放置且带详情卡片的标记。 |
| `]` | `NextMarker`：选中下一个已放置且带详情卡片的标记。 |

`ScrollToRealTime` 和 `ToggleTheme` 没有默认绑定；可通过 `with_binding` 把它们绑定到按键。默认没有 Undo/Redo 键位，宿主直接调用 View 的 `undo` / `redo`。平台编辑默认绑定与 `[`/`]` 标记默认绑定是独立的隐式默认层，由 `HotkeyBindings::default_bindings()` 暴露：`default_action_for(key, modifiers)` 查询它（`builtin_enabled` 为 false 时返回 `None`），显式 `bindings()` 仍为空。解析顺序为显式 `with_binding` → 应用 `with_custom_binding` → `builtin_enabled` 为 true 时的默认层（平台编辑键与 `[`/`]` 标记导航）→ `builtin_enabled` 为 true 时的内置核心导航；`HotkeyBindings::with_builtin_enabled(false)` 同时关闭隐式默认绑定（通过 `set_hotkeys` 应用返回的绑定，或经由 `ChartConfig.hotkeys` 传入），但针对 `[` 或 `]` 的显式 `with_binding` 仍然有效，因为它会先被检查。
- 键盘平移每步移动绘图区宽度的 `KEYBOARD_PAN_FRACTION = 0.1`，键盘缩放每步乘以或除以 `KEYBOARD_ZOOM_FACTOR = 1.2`；两者都是 core 状态机常量。

### 自定义绑定与运行时替换

- 一条绑定由 `HotkeyKey`、`Modifiers` 值与 `HotkeyAction` 组成，通过 `HotkeyBinding::new(key, modifiers, action)` 构造。匹配要求五个修饰键标志（`control`、`alt`、`shift`、`platform`、`function`）全部精确相等。
`HotkeyBindings::new()` 生成默认配置。`with_binding`（内置动作覆盖绑定）把 `key + modifiers` 映射到内置 `HotkeyAction`；`custom_bindings()` 返回通过 `with_custom_binding` 追加的应用自定义动作绑定，`custom_action_for(key, modifiers)` 返回最后匹配到的自定义 `id`（last-wins：相同 `key + modifiers` 后追加的覆盖先追加的）。
- `ChartConfig.hotkeys` 设置初始绑定；`hotkeys()` 读取当前值，`set_hotkeys(hotkeys) -> bool` 在运行时替换，等值返回 `false`。
图表处理按键事件时的判定顺序为：图表焦点检查 → 模态参数弹窗键盘编辑 / 样式面板 hex 输入态 / 分组工具栏菜单键盘导航 / marker 详情 Esc（有活动标记时） → `with_binding` 显式绑定（`action_for` → `execute_hotkey_action`） → `with_custom_binding` 自定义动作绑定（last-wins） → 通过 `default_action_for` 查询的默认绑定（平台编辑键、`[`/`]` 标记导航，仅当 `builtin_enabled` 为 true） → `builtin_enabled` 内置方向键、缩放与 Escape 导航。`HotkeyBindings::with_builtin_enabled(false)` 关闭默认层与内置核心导航（`builtin_enabled` 读取该开关），但不关闭显式覆盖或自定义动作绑定，因为它们在开关判断之前执行；通过 `set_hotkeys` 或 `ChartConfig.hotkeys` 应用绑定。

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

### 应用自定义热键

- `CustomHotkeyBinding { pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }`（派生 `Clone, Debug, PartialEq, Eq`）；`CustomHotkeyBinding::new(id: impl Into<SmolStr>, key: HotkeyKey, modifiers: Modifiers) -> Result<CustomHotkeyBinding, HotkeyBindingError>` 要求 UTF-8 字节长度为 `1..=128` 且非纯空白（`id` 存应用动作 id 字符串，最长 128 字节）。校验失败返回 `HotkeyBindingError`（`thiserror` 实现的错误枚举：`EmptyId` 表示 id 为空或只含空白，`IdTooLong` 表示超过 128 字节）。
- `HotkeyBindings::with_custom_binding(binding) -> Self` 以 builder 方式追加绑定，`custom_bindings() -> &[CustomHotkeyBinding]` 按追加顺序列出绑定，`custom_action_for(key, modifiers) -> Option<&SmolStr>` 查找匹配 id。需要替换而非追加时，重新构造 `HotkeyBindings` 或基于 `custom_bindings()` 重建。注意区分 `with_binding(key, modifiers, action)`（覆盖内置 `HotkeyAction`）与 `with_custom_binding(binding)`（绑定以事件形式派发的应用动作 id）。
- 当 `with_builtin_enabled(false)` 关闭内置导航时，自定义绑定仍然生效，因为它们在内置开关判断之前执行。命中自定义绑定后始终消费该按键（`stop_propagation`），即使宿主没有注册任何事件监听器也不会 panic、不影响视口。命中时向 `subscribe_chart_events` 回调和 `ChartEventListener` 实现单独派发 `ChartEvent::CustomHotkey { id: SmolStr }` 事件；不修改图表状态快照，也不进入状态比较批次。`klinegp` 和 `klinegp-gpui` 都重导出了 `SmolStr`、`CustomHotkeyBinding` 和 `HotkeyBindingError`。

```rust
use klinegp::{ChartEvent, CustomHotkeyBinding, HotkeyKey, SmolStr};
use klinegp_core::Modifiers;

let binding = CustomHotkeyBinding::new(
    "order.cancel_all",
    HotkeyKey::Character('k'),
    Modifiers { control: true, ..Modifiers::default() },
).expect("1..=128 byte non-blank id");
let action_id: &SmolStr = &binding.id;

let hotkeys = view.hotkeys().clone()
    .with_custom_binding(binding)
    .with_builtin_enabled(false); // custom bindings still fire
view.set_hotkeys(hotkeys); // returns false if equal to current

let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::CustomHotkey { id } = event {
        println!("custom hotkey action: {id}");
    }
});
// Later: view.unsubscribe_chart_events(subscription);
let _ = action_id;
```

### 标记键盘导航

- `HotkeyAction::PreviousMarker`（默认 `[`）与 `HotkeyAction::NextMarker`（默认 `]`）遍历最近一次场景布局中**已放置**且带 `MarkerDetail` 的标记。所有已放置形状（`Bubble`、`Dot`、`Flag`）与所有窗格都参与；未放置、被跳过、离屏或没有 detail 的标记不是候选。
- 候选按锚点时间（`time_ms`）升序排列；时间相同时保持宿主列表顺序。窗格顺序、形状与布局顺序不影响导航顺序。导航在两端循环；只有一个候选时两个方向都选中它。
- 当 `active_marker` 在候选集合中时，Next 选中下一项，Previous 选中上一项。没有活动标记，或活动 id 已失效或不在集合中时，Next 选中第一项，Previous 选中最后一项。
- 选中会设置 `active_marker = Some(id)`、清除 `hovered_marker`、递增 UI revision（场景缓存键变化，因此下一次 prepaint 会重建）并请求重绘，然后通过既有标记事件路径恰好派发一次 `MarkerInteractionChanged`。它不写入 Overlay 历史，也不改变视口、Overlay、活动工具、主题或标记列表。
- 没有场景、没有已放置候选或没有带 detail 的标记时，动作返回 `false` 且按键不被消费，正常处理继续。参数弹窗与样式面板 hex 输入会在快捷键之前消费键盘输入，因此它们在活动状态时 `[`/`]` 不会导航；分组工具栏菜单展开时，`[`/`]` 仍会导航（选中标记），但固定卡片保持隐藏（参数弹窗、分组菜单或样式面板打开时 `marker_cards_allowed` 为 false）。固定卡片遵循既有的 `marker_cards_allowed` 与输入让位规则，卡片隐藏时活动标记保持选中。
- 默认 `[`/`]` 绑定位于隐式默认绑定层：`builtin_enabled` 为 true 时 `default_action_for` 返回它们，`HotkeyBindings::with_builtin_enabled(false)` 会关闭它们（通过 `set_hotkeys` 或 `ChartConfig.hotkeys` 应用），而针对同一按键的显式 `with_binding`（例如把 `]` 重映射为 `PreviousMarker`）会覆盖默认值，并在内置默认绑定被禁用时仍然有效。没有程序化的打开/选择标记 API；请通过 `HotkeyBindings::with_binding` 配置按键，或发送 GPUI 按键事件。TUI 宿主不实现此导航（见[终端 TUI](terminal.md)）。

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

## 视图联动（`ChartLinkGroup`）

`ChartLinkGroup` 是仅 GPUI 支持、由宿主创建的共享句柄，用于在成员 `KLineChartView` 实体之间镜像**主窗格**（`PaneId(0)`）的可见时间窗口与十字光标。它不引入依赖，也没有全局状态。

- **API：** `ChartLinkGroup::new()` 创建空组，`member_count()` 报告存活成员（惰性清理已释放视图），`Default` 也给出空组。句柄是 `Clone`，每个克隆共享同一张成员表；它是 `!Send`/`!Sync`（`Rc<RefCell<...>>`），只能在 GPUI 主线程使用。视图提供 `link_group() -> Option<&ChartLinkGroup>` 与 `set_link_group(Option<ChartLinkGroup>, cx) -> bool`。`klinegp-gpui` 定义该类型，`klinegp` 重导出它。
- **成员关系：** 组只保存 `WeakEntity<KLineChartView>` 成员，因此绝不会延长视图生命周期；已释放成员在下次成员操作或同步时惰性移除。没有全局注册表：组由宿主创建并发放克隆。传入同一个共享组返回 `false`；传入不同组会把视图从旧组注销并注册到新组；`None` 退出当前组。加入/切换/退出是被动的——不会立即复制视口或十字光标状态（当前窗口成为基线），不发通知，也不改变 `ChartState` 或场景缓存。组不是任何 `ChartEvent` 负载的一部分，不参与序列化，也不存储在工作区快照中。
- **范围：** 只有主窗格的可见时间窗口与十字光标被联动。其他窗格、Overlay 对象、标记列表/悬停/活动/详情卡片、选择、活动工具、历史、主题、指标与语言都不联动。KLineGP 不为 TUI 实现 `ChartLinkGroup`。
- **触发：** 对主窗格可见时间窗口或十字光标的任何**本地**变化，都会在本地视图更新状态并派发自身事件之后广播给其他成员。这包括指针/滚轮手势、`set_viewport`、滚动/缩放 API、数据与实时更新、改变主窗格绘图宽度的窗口或布局尺寸变化、窗格最大化/恢复、紧凑价格轴切换以及自动跟随重定位。只有真实快照变化才广播；窗口/十字光标未变化时不广播。组外视图不受影响。
- **时间窗口映射：** 源主窗格绘图区的左右边界通过 `x_to_index` 映射为连续索引，再通过源 `Series::float_index_to_time` 映射为 `[t_left, t_right]`（必须有限且 `t_right > t_left`，否则跳过该轮）。目标用自己的 `Series::time_to_float_index` 把这些时间映射为 `j_left`/`j_right`（有限且 `j_right > j_left`）；然后 `bar_width = target_plot.width / (j_right - j_left)`、`right = j_right`，并保留目标自己的 `right_padding_ratio`。若转换后的 `bar_width` 非有限或超出 `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]`，该成员整轮跳过——不会把值 clamp 成扭曲视图。否则目标通过内部联动应用路径（而不是公开的 `set_viewport` 广播路径）执行与普通视口变化相同的 `clamp_viewport`/`is_auto_follow` 计算；它不复制源视图的自动跟随标志，目标数据比源窗口短时接受自身 clamp 后的结果。
- **十字光标映射：** 源十字光标的 bar 时间戳 `ts` 在目标中按**包含该时间点的 bar** 定位：最大的索引 `i` 满足 `ts_i <= t`（因此 `t` 落在 `[ts_i, ts_{i+1})`，或位于/晚于最后一根 bar）。若 `t` 早于目标首根 bar 或目标为空，则清除目标十字光标。目标 bar 的中心在已应用视口下必须位于目标主绘图区内；否则清除目标十字光标，避免残留旧十字光标。y 坐标为 `target_plot.top() + clamp((source_y - source_plot.top()) / source_plot.height, 0, 1) × target_plot.height`；结果非有限时清除目标十字光标。源十字光标为 `None`（指针离开、失焦、Escape、手动清除）会清除每个成员的十字光标。只应用发生变化的目标状态。
- **应用与事件：** 同伴只通过内部联动入口应用已变化的状态，并遵循正常的 `cx.notify()` + `ChartState` 路径，各自对每个变化类别恰好发出一次既有的 `VisibleRangeChanged`/`CrosshairChanged` 事件（一轮中两类都变化时合并为一个状态批次，`VisibleRangeChanged` 在 `CrosshairChanged` 之前）。联动应用从不发出 `ViewportAction`，也从不向源视图回播；源视图自身的事件在同伴更新之前派发一次。`ChartEvent` 变体不变（仍为 16 个）。监听器回调仍是同步广播，因此同伴事件可能在源视图操作期间派发；回调不得同步修改同一视图（既有规则）。
- **无反馈循环：** 组持有一个覆盖整轮的 `syncing` 守卫（RAII，即使发生栈展开也会重置）。守卫激活期间，正在同步的成员发出的广播请求被忽略；更新同伴前，组会快照其弱成员并释放内部借用，因此查询成员关系的同伴路径无法重入 `RefCell`。每个成员每轮最多应用一次。
- **失败与挂接：** 无效目标、轮内被释放的视图、缺少有效主窗格绘图区、目标 `Series` 为空，或时间/索引转换失败时，会跳过该成员而不报错，也不中断其他成员。视口转换失败时，该成员整轮跳过——包括该轮不清除残留十字光标。源视图没有有效主窗格绘图区时不广播。挂接到组是被动的，因此加入绝不会复制已有视口或十字光标。

## 触控与窄屏

- 低于 960px 或粗指针时，文档中心首页终端与内嵌预览切换为触控布局，由宿主控件（播放/暂停、主题、周期、速度、重置）驱动内嵌 iframe；完整 Demo 本身没有触控布局。
- iframe 固定 1280×596 逻辑视口并等比缩放，触摸不会直接操作画面内的图表。
- 需要直接操作图表时请进入完整 Demo，见 [Web Demo](web-demo.md)。

## 限制

- `with_binding` 只能把按键映射到预定义的 `HotkeyAction` 变体。`with_custom_binding` 不在图表内执行任意回调或直接修改图表状态，而是向宿主监听器发出 `ChartEvent::CustomHotkey`，由宿主执行对应动作。仍不支持任意按键序列或操作系统全局热键注册。
- 标记键盘导航只在已放置且带 detail 的标记中选择活动标记；没有程序化打开 API、没有 Tab 聚焦，也没有逐标记无障碍语义。
- `ChartLinkGroup` 只联动同一进程内 GPUI 视图的主窗格时间窗口与十字光标：不同步其他窗格、Overlay、标记、选择、工具、主题、指标或历史，不支持跨窗口/跨进程，没有全局注册表，TUI 也不实现它。挂接是被动的，转换失败时跳过该成员而不是 clamp 成扭曲状态。
- 修饰键必须精确匹配，不支持部分匹配或前缀匹配。
- 分组工具栏不支持自定义分组、重排或搜索。
- 没有逐控件遍历的程序化键盘焦点陷阱。
- 触控与窄屏交互仅由预览宿主提供，图表视图本身不提供。
- 默认编辑绑定不会出现在 `bindings()` 中；它们不覆盖显式或自定义绑定，旧 `DeleteSelectedOverlay` 在 0.7.0 没有默认键位。
- 没有内置内联文本编辑器或 IME 输入路径；文本编辑通过宿主模态的请求/回写 API（`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`）交付。

## 相关链接

- [配置与布局](api-config.md) — `ChartConfig.hotkeys` 等视图配置字段。
- [画线与覆盖物](overlays.md) — 画线、选择、拖动与工具栏控件。
- [事件标记](markers.md) — 标记悬停、固定与 Escape 关闭。
- [Web Demo](web-demo.md) — 内嵌预览的触控布局与宿主控件。
- [事件](events.md) — `CrosshairChanged` 及其它图表事件。
