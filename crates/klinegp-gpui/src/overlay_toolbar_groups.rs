//! P37 可选分组 Overlay 工具栏的稳定分组、标签与只读布局模型。
//!
//! 默认平铺工具栏保持不变；仅当 `ChartConfig::overlay_toolbar = true` 且
//! `ChartConfig::overlay_toolbar_groups = true` 时启用。18 种画线工具按语义分为四组，
//! 顶层只保留选择、四个分组入口、删除与锁定（以及可选主题），菜单项仍映射为既有
//! `OverlayToolbarAction::Tool`，不改变状态机或持久化格式。

use klinegp_core::{Locale, OverlayKind, Rect};

use crate::view::{
    OVERLAY_TOOLBAR_BUTTON_WIDTH, OVERLAY_TOOLBAR_HEIGHT, OverlayToolbarAction,
    OverlayToolbarButtonLayout,
};

/// 分组下拉菜单的固定宽度（逻辑 px）；窄于该宽度的工具栏会夹取到可用宽度。
pub const OVERLAY_TOOLBAR_GROUP_MENU_WIDTH: f64 = 120.0;

/// 分组工具栏的四个画线工具分组；顺序与顶层按钮一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OverlayToolGroup {
    /// 线段、射线与无限直线。
    Lines,
    /// 水平/垂直线、射线、线段与价格线。
    Levels,
    /// 矩形、Fibonacci 两种、平行族与画笔。
    Shapes,
    /// 单行文本标注与标签。
    Text,
}

impl OverlayToolGroup {
    /// 四个分组，按顶层显示顺序排列。
    pub const ALL: [Self; 4] = [Self::Lines, Self::Levels, Self::Shapes, Self::Text];

    /// 分组按钮的本地化标签。
    pub fn label_for(self, locale: Locale) -> &'static str {
        let en = locale == Locale::EnUs;
        match self {
            Self::Lines => {
                if en {
                    "Lines"
                } else {
                    "线条"
                }
            }
            Self::Levels => {
                if en {
                    "Levels"
                } else {
                    "水平垂直"
                }
            }
            Self::Shapes => {
                if en {
                    "Shapes"
                } else {
                    "形态"
                }
            }
            Self::Text => {
                if en {
                    "Text"
                } else {
                    "文本"
                }
            }
        }
    }

    /// 该组包含的全部 `OverlayKind`；四组合计恰好覆盖 `OverlayKind::ALL` 的 18 种。
    pub fn tools(self) -> &'static [OverlayKind] {
        match self {
            Self::Lines => &[
                OverlayKind::TrendLine,
                OverlayKind::Ray,
                OverlayKind::StraightLine,
            ],
            Self::Levels => &[
                OverlayKind::HorizontalLine,
                OverlayKind::VerticalLine,
                OverlayKind::HorizontalRay,
                OverlayKind::HorizontalSegment,
                OverlayKind::VerticalRay,
                OverlayKind::VerticalSegment,
                OverlayKind::PriceLine,
            ],
            Self::Shapes => &[
                OverlayKind::Rect,
                OverlayKind::Fibonacci,
                OverlayKind::FibRetracement,
                OverlayKind::ParallelChannel,
                OverlayKind::ParallelStraightLine,
                OverlayKind::Brush,
            ],
            Self::Text => &[OverlayKind::SimpleAnnotation, OverlayKind::SimpleTag],
        }
    }

    /// 指定工具是否属于该分组。
    pub fn contains_tool(self, tool: OverlayKind) -> bool {
        self.tools().contains(&tool)
    }

    /// 返回该组对应的菜单项动作（顺序同 `tools`）。
    pub fn menu_actions(self) -> impl Iterator<Item = OverlayToolbarAction> {
        self.tools().iter().copied().map(OverlayToolbarAction::Tool)
    }
}

/// 分组模式顶层按钮：直接动作或打开一个工具分组。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayGroupedToolbarEntry {
    /// 既有直接动作（选择、删除、锁定、主题）。
    Action(OverlayToolbarAction),
    /// 展开/收起一组画线工具。
    Group(OverlayToolGroup),
}

impl OverlayGroupedToolbarEntry {
    /// 顶层按钮的本地化标签。
    pub fn label_for(self, locale: Locale) -> &'static str {
        match self {
            Self::Action(action) => action.label_for(locale),
            Self::Group(group) => group.label_for(locale),
        }
    }
}

/// 分组模式顶层按钮的只读布局：动作或分组、标签、窗口局部矩形与状态。
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayGroupedToolbarButtonLayout {
    /// 点击后的语义：直接动作或切换分组菜单。
    pub entry: OverlayGroupedToolbarEntry,
    /// 本地化按钮标签。
    pub label: &'static str,
    /// 控件矩形（窗口局部逻辑 px）。
    pub rect: Rect,
    /// 直接动作激活，或活动画线工具属于该分组。
    pub active: bool,
    /// 当前是否可执行；删除/锁定沿用选中对象与锁定状态规则。
    pub enabled: bool,
    /// 分组按钮是否正展开菜单；直接动作始终为 false。
    pub expanded: bool,
}

/// 已展开分组菜单的只读布局；菜单项复用 `OverlayToolbarButtonLayout`。
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayToolbarGroupMenuLayout {
    /// 当前展开的分组。
    pub group: OverlayToolGroup,
    /// 整个菜单外框（窗口局部逻辑 px），位于工具栏下方。
    pub rect: Rect,
    /// 按 `group.tools()` 顺序排列的菜单项，标签/激活/可用状态实时计算。
    pub items: Vec<OverlayToolbarButtonLayout>,
    /// 键盘导航当前高亮的菜单项下标（0 基）；尚未移动时（含 Tab/方向键）为 None。
    /// 与菜单项的 `active`（当前活动工具）相互独立，鼠标点击仍按动作提交。
    pub highlighted_index: Option<usize>,
}

/// 分组工具栏只读布局：顶层按钮（已换行时 rect 反映各行）与可选展开菜单。
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayGroupedToolbarLayout {
    /// 整个工具栏外框；高度为 `行数 × OVERLAY_TOOLBAR_HEIGHT`。
    pub rect: Rect,
    /// 顶层按钮：选择、线条、水平垂直、形态、文本、删除、锁定，可选主题。
    pub buttons: Vec<OverlayGroupedToolbarButtonLayout>,
    /// 当前展开的菜单；关闭时为 None。
    pub menu: Option<OverlayToolbarGroupMenuLayout>,
}

impl OverlayGroupedToolbarLayout {
    /// 当前顶层布局的行数。
    pub fn row_count(&self) -> usize {
        let mut rows = 0_usize;
        for button in &self.buttons {
            let row = ((button.rect.top() - self.rect.top()) / OVERLAY_TOOLBAR_HEIGHT).round();
            if row.is_finite() && row >= 0.0 {
                rows = rows.max(row as usize + 1);
            }
        }
        rows
    }

    /// 查找指定顶层入口（动作或分组）的按钮。
    pub fn button(
        &self,
        entry: OverlayGroupedToolbarEntry,
    ) -> Option<&OverlayGroupedToolbarButtonLayout> {
        self.buttons.iter().find(|button| button.entry == entry)
    }
}

/// 分组模式顶层入口序列：选择、四组、删除、锁定、可选主题。
pub fn grouped_toolbar_entries(include_theme: bool) -> Vec<OverlayGroupedToolbarEntry> {
    let mut entries = vec![
        OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::Select),
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Lines),
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Levels),
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Shapes),
        OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Text),
        OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::DeleteSelected),
        OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::ToggleSelectedLocked),
    ];
    if include_theme {
        entries.push(OverlayGroupedToolbarEntry::Action(
            OverlayToolbarAction::ToggleTheme,
        ));
    }
    entries
}

/// 纯几何布局：根据图表 Element 的窗口局部矩形、语言、是否含主题与当前展开分组，
/// 计算顶层按钮（每行可容纳宽度 / 60 个，与平铺模式 `flex_wrap` 一致）和菜单矩形。
/// 状态字段（active/enabled）由 View 填充；本函数不读取 View 状态。
pub(crate) fn layout_grouped_toolbar(
    chart_bounds: Rect,
    include_theme: bool,
    open_group: Option<OverlayToolGroup>,
    locale: Locale,
) -> OverlayGroupedToolbarLayout {
    let entries = grouped_toolbar_entries(include_theme);
    let width = if chart_bounds.width.is_finite() && chart_bounds.width > 0.0 {
        chart_bounds.width
    } else {
        0.0
    };
    let per_row = ((width / OVERLAY_TOOLBAR_BUTTON_WIDTH).floor() as usize).max(1);
    let rows = entries.len().div_ceil(per_row).max(1);
    let total_height = rows as f64 * OVERLAY_TOOLBAR_HEIGHT;
    let rect = Rect::new(
        chart_bounds.left(),
        chart_bounds.top() - total_height,
        width,
        total_height,
    );
    let buttons: Vec<OverlayGroupedToolbarButtonLayout> = entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let row = index / per_row;
            let column = index % per_row;
            OverlayGroupedToolbarButtonLayout {
                entry,
                label: entry.label_for(locale),
                rect: Rect::new(
                    rect.left() + column as f64 * OVERLAY_TOOLBAR_BUTTON_WIDTH,
                    rect.top() + row as f64 * OVERLAY_TOOLBAR_HEIGHT,
                    OVERLAY_TOOLBAR_BUTTON_WIDTH,
                    OVERLAY_TOOLBAR_HEIGHT,
                ),
                active: false,
                enabled: true,
                expanded: false,
            }
        })
        .collect();
    let mut menu = None;
    if let Some(group) = open_group
        && let Some(button) = buttons
            .iter()
            .find(|button| button.entry == OverlayGroupedToolbarEntry::Group(group))
    {
        let tool_count = group.tools().len();
        if width > 0.0 && tool_count > 0 {
            let menu_width = OVERLAY_TOOLBAR_GROUP_MENU_WIDTH.min(width);
            let menu_left = button
                .rect
                .left()
                .min(rect.right() - menu_width)
                .max(rect.left());
            let menu_top = rect.bottom();
            let menu_rect = Rect::new(
                menu_left,
                menu_top,
                menu_width,
                tool_count as f64 * OVERLAY_TOOLBAR_HEIGHT,
            );
            let items = group
                .tools()
                .iter()
                .copied()
                .enumerate()
                .map(|(index, tool)| {
                    let action = OverlayToolbarAction::Tool(tool);
                    OverlayToolbarButtonLayout {
                        action,
                        label: action.label_for(locale),
                        rect: Rect::new(
                            menu_left,
                            menu_top + index as f64 * OVERLAY_TOOLBAR_HEIGHT,
                            menu_width,
                            OVERLAY_TOOLBAR_HEIGHT,
                        ),
                        active: false,
                        enabled: true,
                    }
                })
                .collect();
            menu = Some(OverlayToolbarGroupMenuLayout {
                group,
                rect: menu_rect,
                items,
                highlighted_index: None,
            });
        }
    }
    OverlayGroupedToolbarLayout {
        rect,
        buttons,
        menu,
    }
}
