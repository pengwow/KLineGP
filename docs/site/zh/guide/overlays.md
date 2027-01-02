---
title: 画线与覆盖物
description: 18 个内置覆盖物、锚点语义、编辑与吸附、样式、工具栏以及带版本号的 overlay_store JSON 持久化。
---

# 画线与覆盖物

KLineGP 内置 18 种用于在图表上绘制的 Overlay 工具。每个 Overlay 都以数据坐标锚点（UTC 毫秒时间 + 原始价格单位的数值）保存，而不是屏幕像素，因此在滚动、缩放、调整尺寸和历史前插时都能稳定贴住对应的 bar。画线工具栏与选中对象的样式面板通过 `ChartConfig` 显式开启，默认关闭。事件标记属于另一层只读数据，不是 Overlay，也不会写入 `overlay_store`。

## 内置工具

`OverlayKind::ALL` 按工具栏顺序列出 18 种工具。锚点数与 `OverlayKind::anchor_count()` 一致；`Brush` 是可变长度（`is_freehand()`），其余均为固定锚点数。

| Kind | 锚点数 | 说明 |
|---|---|---|
| `TrendLine` | 2 | 两锚点之间的趋势线段。 |
| `Ray` | 2 | 自首锚点出发、经次锚点延伸的射线。 |
| `HorizontalLine` | 1 | 以锚点价格横跨主图的水平线。 |
| `VerticalLine` | 1 | 以锚点时间纵贯主图的垂直线。 |
| `Rect` | 2 | 两锚点围成的轴对齐矩形；支持 `fill`。 |
| `Fibonacci` | 2 | 斐波那契扩展位（0、0.618、1、1.272、1.618、2.618）；支持 `fill` 与百分比标签。 |
| `FibRetracement` | 2 | 斐波那契回撤（0、0.236、0.382、0.5、0.618、0.786、1）；支持 `fill` 与百分比标签。 |
| `HorizontalRay` | 2 | 水平射线：首锚点为起点，次锚点决定向左或向右。 |
| `HorizontalSegment` | 2 | 水平线段：价格取首锚点，横向跨两锚点时间。 |
| `VerticalRay` | 2 | 垂直射线：首锚点为起点，次锚点决定向上或向下。 |
| `VerticalSegment` | 2 | 垂直线段：时间取首锚点，纵向跨两锚点价格。 |
| `StraightLine` | 2 | 双向无限延伸的直线，裁剪到主图绘图区。 |
| `PriceLine` | 1 | 横跨主图的价格线，并在价格轴上显示格式化数值标签。 |
| `ParallelChannel` | 3 | 平行通道：前两锚点确定基线，第三锚点确定平行线；支持 `fill`。 |
| `ParallelStraightLine` | 3 | 平行直线：前两锚点确定第一条无限直线，第三锚点确定与之平行的第二条。 |
| `Brush` | 1..=1024 | 自由画笔：连续的时间/价格锚点折线，无逐点手柄；整条笔画可整体拖动、锁定、隐藏或删除。 |
| `SimpleAnnotation` | 1 | 文本标注：锚点圆点、引线与无背景文字；单行，最多 160 个字符。 |
| `SimpleTag` | 1 | 标签：锚点圆点、引线与主题色圆角底标签；单行，最多 160 个字符。 |

对 `HorizontalRay` 与 `VerticalRay`，次锚点只决定方向（水平射线：次锚点在右或与首锚点重合则向右，否则向左；垂直射线：次锚点在下方或与首锚点重合则向下，否则向上）。`ParallelChannel` 与 `ParallelStraightLine` 按顺序接收三个锚点：前两个确定方向，第三个确定平行的另一条线。

## 创建与编辑

### 工具栏开关

工具栏与样式面板都由 `ChartConfig` 显式开启：

| 字段 | 默认值 | 作用 |
|---|---|---|
| `overlay_toolbar` | `false` | 在图表上方绘制按可用宽度自动换行的 Overlay 工具栏（每行 30 逻辑 px）。 |
| `overlay_toolbar_groups` | `false` | 在 `overlay_toolbar` 开启时，把 18 种画线工具折叠为四个下拉分组菜单。 |
| `theme_toggle` | `false` | 在 `overlay_toolbar` 开启时，在工具栏末尾追加主题切换按钮。 |
| `overlay_style_editor` | `false` | 选中 Overlay 后在图表区域右上角显示样式编辑面板。 |

### 程序化 API

| 方法 | 行为 |
|---|---|
| `create_overlay(kind, anchors, cx) -> Result<OverlayId, OverlayError>` | 用数据锚点创建一个已完成的 Overlay，自动分配新 id，使用默认样式（未锁定、可见）并返回该 id。校验失败时不改变任何状态。 |
| `overlays() -> &[Overlay]` | 按绘制顺序返回全部 Overlay。 |
| `overlay(id) -> Option<&Overlay>` | 按 id 查找 Overlay。 |
| `selected_overlay() -> Option<OverlayId>` | 当前选中的 Overlay id。 |
| `select_overlay(id, cx) -> bool` | 选中指定可见 Overlay。 |
| `delete_selected_overlay(cx) -> bool` | 删除当前选中的 Overlay；已锁定时返回 `false`。 |
| `remove_overlay(id, cx) -> bool` | 删除指定 id 的未锁定 Overlay；未知 id 或锁定对象返回 `false` 且无副作用。删除选中项会清空选择；活动画线工具保留，正在绘制的草稿会被丢弃，指针暂态与十字光标重置，打开的工具栏分组菜单关闭。其余清理与 `delete_selected_overlay` 相同。 |
| `set_overlay_locked(id, locked, cx) -> bool` | 设置或取消锁定；锁定对象不可拖动、改样式或删除。 |
| `set_overlay_visible(id, visible, cx) -> bool` | 设置显隐；隐藏对象不绘制也不参与命中。隐藏选中对象会同时清空选择。 |
| `clear_overlays(cx) -> bool` | 强制清除全部 Overlay（含锁定对象），并清空选择与活动工具。 |
| `replace_overlays(overlays, cx) -> Result<(), OverlayError>` | 原子替换整个列表（导入路径）；校验失败时保持当前状态不变。 |
| `set_overlay_tool(Option<OverlayKind>, cx) -> bool` | 激活一次性画线工具，`None` 表示回到选择模式。 |
| `active_overlay_tool() -> Option<OverlayKind>` | 当前活动的画线工具（若有）。 |

### 交互

- 画线工具按锚点逐个放置：选定工具后依次放置锚点，达到所需锚点数即创建 Overlay。切换或取消工具会丢弃尚未完成的草稿。
- 命中测试先检查选中 Overlay 的锚点手柄，再按绘制顺序的逆序检查对象本体。整体拖动会一起移动所有锚点，锚点手柄用于单独编辑某个锚点（画笔没有逐点手柄，整条笔画一起移动）。
- 锁定对象仍可被选中并命中本体，但不能拖动、改样式或删除。
- 隐藏对象既不绘制也不参与命中。
- `overlay_hit_at(position)` 与 `overlay_handle_rects()` 暴露命中与手柄几何信息，便于宿主自绘交互提示或驱动自动化输入。

### 吸附

放置或拖动锚点时，视图使用 `SnapOptions` 把屏幕位置吸附为数据坐标：

| 字段 | 默认值 | 含义 |
|---|---|---|
| `snap_ohlc` | `true` | 在 `tolerance_px` 内把纵向位置吸附到最近 bar 的 open/high/low/close。 |
| `price_step` | `Some(1.0)` | 价格吸附到最接近的步长倍数；`Some(1.0)` 即整数价格，`None` 关闭。 |
| `bar_center` | 按工具种类 | 时间吸附到最近 bar 的起始 `ts`；水平/垂直线族默认 `true`，其他工具默认 `false`（连续时间映射）。 |
| `crosshair` | `None` | 可选十字光标吸附目标；容差内优先级最高，并整体采用其时间与价格。 |
| `tolerance_px` | `8.0` | OHLC、价格步长与十字光标共用的屏幕距离容差，逻辑 px。 |

`SnapOptions::for_kind(kind)` 给出按工具的默认值：固定锚点工具使用 OHLC 吸附 + 整数价格步长（水平/垂直线族的 `bar_center = true`），而 `Brush` 关闭 OHLC 与步长吸附，保留拖动轨迹的原始路径。吸附优先级为：容差内的十字光标 → 最近的 OHLC 值 → 最近的价格步长倍数 → 原始价格。

### 结构化数据

`Overlay` 是保存在图表状态中的可序列化模型：

| 字段 | 类型 | 含义 |
|---|---|---|
| `id` | `OverlayId` | 稳定标识；新 Overlay 从 1 开始递增分配。 |
| `kind` | `OverlayKind` | 工具种类，决定锚点数量与几何。 |
| `anchors` | `SmallVec<[DataPoint; 2]>` | 数据坐标锚点（`DataPoint { time_ms: f64, price: f64 }`，两个值都必须有限）；固定工具必须恰好为 `anchor_count()` 个锚点，`Brush` 允许 1 至 1024 个。 |
| `text` | `Option<String>` | `SimpleAnnotation` 与 `SimpleTag` 必须提供（非空单行、最多 160 个字符）；其他工具的 `text` 必须为 `None`。 |
| `style` | `OverlayStyle` | 外观样式（见下文）。 |
| `locked` | `bool` | 锁定状态。 |
| `visible` | `bool` | 可见性。 |

### 创建示例

```rust
let id = view
    .create_overlay(
        OverlayKind::TrendLine,
        [
            DataPoint { time_ms: 1_704_067_200_000.0, price: 100.0 },
            DataPoint { time_ms: 1_704_153_600_000.0, price: 112.5 },
        ],
        cx,
    )
    .expect("valid anchors");
```

`create_overlay` 在写入前校验锚点数量、锚点有限性与样式；失败时状态、选择与活动工具保持不变。文本类工具（`SimpleAnnotation`、`SimpleTag`）创建时默认使用占位文本 `"Text"`，随后用 `set_overlay_text` 替换。

## 样式

`OverlayStyle` 控制每个 Overlay 的外观：

| 字段 | 类型 | 规则与默认值 |
|---|---|---|
| `color` | `OverlayColor` | `Palette(u8)`（8 色 `series_palette` 下标 `0..8`，默认 `Palette(0)`）或 `Custom(Color)`（任意 sRGB RGBA）。JSON：`{"palette":0}` 或 `{"custom":{"r":1,"g":2,"b":3,"a":128}}`。 |
| `line_width` | `f64` | 线宽（逻辑 px），`0.5..=8.0`；默认 `1.5`。 |
| `line_style` | `OverlayLineStyle` | `#[non_exhaustive]` 枚举 `{ Solid, Dashed, Dotted }`（默认 `Solid`；JSON `"solid"` / `"dashed"` / `"dotted"`，反序列化兼容 `"Solid"` / `"Dashed"` / `"Dotted"`）。`Dotted` 画 `Dash { on: 1.5, off: 3.0 }` 点线（SVG `stroke-dasharray="1.5 3"`）。 外部 crate 对该 `#[non_exhaustive]` 枚举做 `match` 必须带 `_` 分支。 |
| `fill` | `bool` | 默认 `true`；仅 `Rect`、`Fibonacci`、`FibRetracement`、`ParallelChannel` 使用。 |
| `show_labels` | `bool` | 默认 `true`；仅 `Fibonacci` 与 `FibRetracement` 使用。 |

`set_overlay_style(id, style, cx) -> bool` 校验并应用新样式；非法样式、未知 id 或已锁定对象返回 `false` 且不改变状态。`set_overlay_text(id, text, cx) -> bool` 更新未锁定文本类 Overlay 的文本；文本必须非空、单行且不超过 160 个字符。

`OverlayColor::resolve(theme)` 把 `Palette(index)` 解析为 `theme.series_palette[index % 8]`（防越界），`Custom(color)` 原样返回。`OverlayColor::validate()` 对 `index >= 8` 的 `Palette` 返回 `OverlayError::InvalidColorIndex`；`Custom` 的 RGBA 不受调色板限制，填充仍沿用固定透明度规则。旧 `color_index: 0` 等价于 `color: OverlayColor::Palette(0)`。hex 工具：`parse_hex_color(&str) -> Result<Color, HexColorError>` 先 trim，只接受 ASCII hex 的 `#RRGGBB`（alpha 255）或 `#RRGGBBAA`，否则返回 `HexColorError::InvalidFormat`（多字节 UTF-8 安全）；`format_hex_color(Color) -> String` 返回大写 `#RRGGBB`（忽略 alpha）。

```rust
use klinegp_core::{OverlayColor, OverlayLineStyle, OverlayStyle, format_hex_color, parse_hex_color};

let custom = parse_hex_color("#3366cc80")?;
assert_eq!(format_hex_color(custom), "#3366CC"); // ignores alpha
let style = OverlayStyle {
    color: OverlayColor::Custom(custom), // or OverlayColor::Palette(3)
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
assert!(style.validate().is_ok());
```

启用 `ChartConfig::overlay_style_editor` 后，选中 Overlay 会在右上角显示样式面板。面板尺寸为 `316 × 166` 逻辑像素（`OVERLAY_STYLE_EDITOR_WIDTH` / `OVERLAY_STYLE_EDITOR_HEIGHT`，高度由 `132` 变为 `166`），外边距 `8`，可用绘图区域小于 `332 × 182` 或参数弹窗打开时隐藏。

- 面板共 18 个 action 控件（`controls.len() == 18`，`Close` 在末尾）：8 个色板色块、3 个等宽线型按钮（`Solid` / `Dashed` / `Dotted`）、3 个线宽预设（`1.5`、`3.0`、`6.0`）、填充、百分比标签和重置。`OverlayStyleEditorAction::SetCustomColor(Color)` 设置自定义颜色；`SetLineWidth(width)` 接受 `0.5..=8.0` 内任意有限值，NaN 或越界返回 `false`。不适用于当前工具或属于锁定对象的控件会禁用。
- 底部新增 hex 输入框（`OverlayStyleEditorLayout::hex_input_rect`）：点击后聚焦图表，缓冲从空串开始；可输入 `#RRGGBB` 或 `#RRGGBBAA`（回车未带 `#` 会自动补上）。合法 Enter 提交并退出输入态；非法输入边框变红、保持输入态且不修改 Overlay。Backspace 删除并清错，Escape 取消退出。输入期间吞掉 Delete 和方向键，避免误删或移动 Overlay。点击其它按钮、关闭面板、切换选中对象、打开参数弹窗或窗口缩小隐藏面板都会退出输入态；锁定对象上 hex 框半透明且不可点击。
- 宿主辅助方法：`set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` 在格式错误时返回 `Err`（不改状态），未选中、对象锁定或颜色未变化时返回 `Ok(false)`，成功写入新颜色返回 `Ok(true)`。只读方法 `overlay_style_hex_input_rect()` 与 `overlay_style_hex_input_state() -> Option<(&str, bool)>`（`(缓冲, 是否有错)`）在面板隐藏时返回 `None`，不会返回残留缓冲。

## 批量查询与删除

- `OverlayFilter { kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` 的 `Default` 全为 `None`；`matches(&Overlay) -> bool` 对所有 `Some` 维度取与。`view.overlay_ids(&filter) -> Vec<OverlayId>` 按绘制顺序返回匹配 id，只读不改状态。
- `view.remove_overlays(ids: &[OverlayId], cx) -> OverlayRemoval` 按首次出现顺序去重，返回 `OverlayRemoval { removed, skipped_locked, skipped_unknown }`，三个列表各自按首次输入顺序排列且不重复。锁定对象进入 `skipped_locked` 且绝不强删，未知 id 进入 `skipped_unknown`。仅当 `removed` 非空时统一做一次收尾：合并发出一次 `OverlaysChanged` 和至多一次 `SelectionChanged`（仅当删除包含当前选中对象时清空选中），顺序固定为 `OverlaysChanged` 在 `SelectionChanged` 前。空输入或全部跳过时零副作用：不改 revision、不 `notify`、不发事件、不清十字光标或草稿。
- `view.remove_overlays_matching(&filter, cx) -> OverlayRemoval` 先调用 `overlay_ids(&filter)` 再调 `remove_overlays`。若 filter 未限制 `locked`（`None`）而匹配到锁定对象，这些 id 会如实出现在 `skipped_locked`；只清理未锁定对象请传 `OverlayFilter { locked: Some(false), ..Default::default() }`。与它们不同，`clear_overlays` 仍会强制删除包括锁定对象在内的全部 Overlay。

## 工具栏

- 当 `overlay_toolbar = true` 且 `overlay_toolbar_groups = false`（默认）时，工具栏为平铺一行 21 个按钮（开启 `theme_toggle` 时为 22 个）：选择、18 种工具、删除与锁定，外加可选的主题按钮。按钮按可用宽度换行。
- 当 `overlay_toolbar_groups = true` 时，18 种工具折叠为四个下拉分组（线条、水平垂直、形态、文本），顶层只保留选择、四个分组、删除、锁定与可选的主题按钮。
- 在展开的分组菜单中，方向键下 / Tab 向后移动高亮，方向键上 / Shift+Tab 反向移动，Home / End 跳到两端，Enter 或 Space 提交高亮工具，Escape 收起菜单。
- 平铺工具栏与分组工具栏都是可选的；宿主若自绘 UI，可以通过 `apply_overlay_toolbar_action` 以程序方式触发同样的动作。

## 用 overlay_store 持久化

`klinegp::overlay_store` 以带版本号的 JSON 保存与恢复 Overlay；JSON 只包含数据坐标与样式，不包含屏幕像素或 bar 下标。

- `OVERLAY_FORMAT_VERSION` 为 `2`；`serialize_overlays` 写出 `"version": 2`、`"color": {"palette": ...}`（不再写 `color_index`）以及 snake_case 的 `"solid"` / `"dashed"` / `"dotted"` 线型。版本字段属于外层信封，不属于单个 Overlay。
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>` 先校验每个 Overlay 再生成 JSON 信封，失败时不产生部分输出。
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>` 接受版本 `1..=2`（`1` 和 `2`）；版本 `0` 或 `> 2` 返回 `UnsupportedVersion { found, expected: 2 }`。读取 v1 时自动把 `color_index` 映射为 `OverlayColor::Palette(...)`，并兼容 `"Solid"` / `"Dashed"`；`color` 与 `color_index` 同时存在时以 `color` 为准。下次 `serialize_overlays` 保存时自动升级为 v2 格式。
- 错误类型为 `OverlayEnvelopeError::Json`、`UnsupportedVersion { found, expected }`、`InvalidOverlay { index, source }` 与 `DuplicateId { index, id }`，因此未知版本、非法 Overlay 与重复 id 都会被拒绝而不是被静默修复。

v2 JSON 中 `OverlayId` 序列化为数字，`kind` 仍为 `"TrendLine"` 这类变体名字符串，而 `line_style` 为 snake_case、`color` 为对象；`text` 只出现在文本类工具中：

```json
{
  "version": 2,
  "overlays": [
    {
      "id": 1,
      "kind": "TrendLine",
      "anchors": [
        { "time_ms": 1704067200000.0, "price": 100.0 },
        { "time_ms": 1704153600000.0, "price": 110.0 }
      ],
      "style": {
        "color": { "palette": 0 },
        "line_width": 1.5,
        "line_style": "solid",
        "fill": true,
        "show_labels": true
      },
      "locked": false,
      "visible": true
    }
  ]
}
```

一次保存/恢复往返只需三次调用：

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

把 JSON 文本写入文件、数据库或宿主配置由宿主负责；`overlay_store` 本身不做任何 I/O。

## 选择、框选与成组拖动

- 选择按绘制顺序排序。`selected_overlays()` 返回全部选中 id，`selected_overlay()` 是 primary（最后选中或显示手柄的对象）。隐藏对象永远不会被选中；候选 id 会去重并过滤为可见对象。
- `select_overlays(ids, primary, cx)` 原子替换选择；`toggle_overlay_selection(id, cx)` 切换一个可见对象的选中状态；`clear_overlay_selection(cx)` 与 `select_all_overlays(cx)` 提供批量选择。均返回状态是否实际变化。
- 按住平台主修饰键（macOS 为 Command，其他平台为 Control）点击 Overlay 只切换选中状态，不进入拖动。Shift + 在空白绘图区拖动绘制框选矩形，松开时选中与矩形相交的可见对象；空框选清空选择。普通点击空白仍清空选择。
- 拖动任意选中的未锁定对象时，整个选中组按相同的时间/价格吸附位移一起移动；锁定成员保持不动。锚点手柄仍可用于单个对象编辑。
- 批量编辑：`set_selected_overlays_locked`、`set_selected_overlays_visible`、`apply_overlay_style_patch_to_selected` 与 `delete_selected_overlays`。样式补丁只修改提供的字段；锁定对象在适用路径中被跳过。锁定、隐藏或删除选中对象会更新 primary（回退到最后选中的 id 或 `None`）。

## 撤销、重做与事务

- 每次实际改变状态的 Overlay 编辑在事务外都会记录历史：创建、删除、锚点拖动、画线、样式、文本、锁定、显隐、由这些操作引起的选择变化、批量编辑、剪切/粘贴/再制以及工作区恢复（恢复会清空历史）。
- `history_depth()` 返回 `(undo, redo)`；`can_undo()` / `can_redo()` 查询可用性；`undo(cx)` / `redo(cx)` 恢复 Overlay 与选择；`clear_edit_history(cx)` 清空两个栈。`ChartConfig::history_capacity` 默认 `DEFAULT_HISTORY_CAPACITY`（100）；设为 `0` 禁用历史记录但仍允许直接编辑。
- 宿主多步编辑可调用 `begin_edit_transaction()` 与 `commit_edit_transaction(cx)` 将所有修改合并为一条撤销记录，或调用 `cancel_edit_transaction(cx)` 恢复事务前快照。指针拖动、画线与框选手势使用同一事务机制。
- 参数弹窗打开、文本编辑等待宿主回写、存在活动指针会话/手势事务或正在拖动窗格分隔条时，`undo` / `redo` 返回 false 且不修改任何状态。新编辑会清空重做栈。实际变化会派发 `OverlaysChanged` 和/或 `SelectionChanged`，栈深度变化时追加 `HistoryChanged`。

## 剪贴板、偏移与再制

- `copy_selected_overlays()` 返回当前选择的 `Option<OverlayClipboard>`（包含锁定或隐藏对象），不修改历史；无选择返回 `None`。View 内部副本也是粘贴热键的来源。
- `cut_selected_overlays(cx)` 仅当所有选中对象均未锁定且选择非空时，原子地复制并删除选择；含锁定对象的混合选择返回 `None` 且零副作用。`paste_overlays(&clipboard, offset, cx)` 先整批校验，再在当前最大 id 之后分配新 id，保留相对锚点、样式、文本与可见性，清除副本锁定，选中新对象（primary 为最后一个新 id）并记录一条历史。`duplicate_selected_overlays(cx)` 以固定时间偏移再制选择，不依赖十字光标。
- `PasteOffset` 取值：`None` 保持锚点不变；`Data { time_ms, price }` 给所有锚点统一加同一个有限位移（非有限或溢出结果被拒绝）；`Auto` 有主图十字光标时把剪贴板锚点包围盒中心映射到十字光标时间与价格，无十字光标时按相邻 closed bar 跨度中位数 ×10 平移，不足两根 bar 时回退到 `Period::nominal_ms() × 10`，周/月/年等无名义跨度周期返回 `OverlayClipboardError::InsufficientBarSpacing`。任何失败都不修改状态、选择与历史。
- `OverlayClipboard { version, overlays }` 使用 `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`；`OverlayClipboard::new` 拒绝空列表、非法 Overlay 与重复 id，同时在负载中保留原始 id。门面提供 `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` 生成与解析 JSON 信封，并以 `ClipboardEnvelopeError` 区分 JSON、版本、空片段、非法 Overlay 与重复 id；旧 v1 Overlay 字段（如 `color_index`）仍可读取。
- 剪贴板 JSON 由宿主管理：宿主可通过系统剪贴板或存储往返，并粘贴到当前或其他 View。粘贴到最大 id 不同的 View 仍会分配新 id。View 内部复制槽不持久化，也不属于工作区快照。

## 文本编辑与 IME 决策门

0.7.0 的 IME spike 未在受支持平台完成真实 CJK 输入法验证，因此门禁不通过，本版本交付宿主模态回写恢复路径，而不是仅支持 ASCII 的画布内联编辑器。

- `begin_overlay_text_edit(id, cx)` 仅接受当前存在、可见、未锁定的 `SimpleAnnotation` 或 `SimpleTag`；否则返回 false 且零副作用。成功时设置等待宿主回写的编辑状态、阻止撤销/重做与画布手势，并派发 `OverlayTextEditRequested { overlay, current_text }`。双击文本类 Overlay 也走同一入口。
- 宿主使用任意模态输入控件（含其自身的 IME 处理）编辑文本，然后调用 `commit_overlay_text_edit(id, text, cx)` 或 `cancel_overlay_text_edit(cx)`。提交先用 `validate_overlay_text` 与 `Overlay::validate` 校验（非空、单行且不含控制字符、最多 160 个 Unicode 标量；换行被拒绝），再通过 `ChartState::set_overlay_text` 写入并记录一条历史。成功清编辑态，先派发 `OverlaysChanged`，再派发 `OverlayTextEditClosed { overlay, committed: true }`；非法文本、隐藏/锁定对象或 id 不匹配返回 false 并保持编辑态。提交与当前相同的文本关闭编辑但 `committed: false` 且不写历史。取消不写回，派发 `OverlayTextEditClosed { overlay, committed: false }`。
- Escape、点击外部（画布任意鼠标按下）、对象删除/隐藏/锁定以及成功的工作区恢复都会自动取消编辑，并只派发一次 `OverlayTextEditClosed { committed: false }`。失焦不会取消编辑：宿主模态通常位于独立窗口并获得焦点，由宿主通过提交或取消结束会话。失败的工作区恢复保持编辑态。等待期间其他键盘、滚轮与指针手势被阻止；`editing_overlay_text()` 返回目标 id。
- 文本仍为固定 12 px 的单行纯文本，不支持富文本、多行或字体/字号控制；`Overlay::validate` 校验规则不变。

## 工作区快照

`klinegp::workspace_store` 以带版本号的 JSON 捕获与恢复可编辑工作区（`WORKSPACE_FORMAT_VERSION = 2`，内嵌 Overlay 文档版本 `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`）。v2 把图表时区保存为 `WorkspaceTimeZone`（`fixed` 或 `iana`）；v1 文档仍可读取（`display.timezone_minutes` 映射为固定时区），并再次写出为 v2。读取或应用 IANA 时区需要 `iana-timezone` feature。

- `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` 包含 Overlay、指标实例与配置、窗格布局（高度比例与 Y 轴）、`chart_style`、`display` 选项、`time_zone` 与 `theme_overrides`。自定义 resolver 返回 `WorkspaceError::UnsupportedTimeZone`。不包含行情数据、视口、自动跟随、选择、活动工具、标记悬停/固定、语言、快捷键、`SymbolMeta` 或窗口结构。
- `serialize_workspace(&envelope) -> Result<String, WorkspaceError>` 与 `deserialize_workspace(&str) -> Result<WorkspaceEnvelope, WorkspaceError>` 严格校验完整信封；未知字段、不支持的版本、非法 Overlay、重复 id 与非法数值全部拒绝且不产生部分结果。
- `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy }) -> Result<RestoreReport, WorkspaceError>` 原子恢复。`RestoreStrategy::Strict`（默认）拒绝任何不一致；`RestoreStrategy::SkipUnknown` 仅跳过未注册的自定义指标定义，并在 `RestoreReport.skipped_indicators` 中报告；被跳过的指标若仍被窗格或布局引用则视为错误。任何校验/构建失败都不修改 View。成功时替换工作区字段并清空选择、活动工具、参数弹窗、样式输入、标记悬停/固定、十字光标、交互暂态与编辑历史，取消待处理的文本编辑，同时保留序列数据、视口、自动跟随、主题基色、语言、快捷键与宿主 markers。

## 限制

- 不支持自定义 Overlay 注册：18 种内置工具固定不变；事件标记是独立图层，不写入 `overlay_store`。
- 0.7.0 因 IME 门禁未通过，文本编辑交付宿主模态回写路径，没有画布内联编辑器或输入法组合；文本为固定 12 px 的单行纯文本，最多 160 个字符，无字体或字号控制。
- `Brush` 最多保存 1024 个锚点，不提供逐点手柄、压感或橡皮擦。
- 线宽必须是 `0.5..=8.0` 内的有限值（面板预设 1.5 / 3 / 6，也可通过 `SetLineWidth` 或代码传入范围内任意值）；`OverlayColor::Custom` 支持自定义 RGBA，填充透明度仍固定，无独立的全局不透明度控制。
- 撤销历史仅保存在内存中（默认容量 100，不写入工作区快照）；默认没有 Undo/Redo 键位，宿主直接调用 `undo` / `redo`。
- 分组工具栏不提供自定义分组、排序或搜索。
- 样式修改、文本修改与锁定状态不会自动持久化；需要保存时请由宿主调用 `serialize_overlays` 或 `capture_workspace`。

## 相关链接

- [能力](capabilities.md) — 完整公开能力，包含独立的事件标记层。
- [指标](indicators.md) — 与画线共享窗格与样式面板的指标实例。
- [View API 速查](api-view.md) — Overlay 与工具栏 API 的分组方法表。
- [Web 演示](web-demo.md) — 可交互体验画线工具的浏览器预览。
