//! P36 选中 Overlay 样式编辑面板的纯布局与动作模型。
//!
//! 面板为可选的 GPUI 覆盖层（`ChartConfig::overlay_style_editor = true`），仅在选中一个
//! Overlay 时出现；所有修改经 `KLineChartView::apply_overlay_style_editor_action` 调用
//! `set_overlay_style` / `ChartState::apply(Action::SetOverlayStyle)`，不在 View 旁路改字段。

use klinegp_core::{Color, Locale, Overlay, OverlayColor, OverlayLineStyle, OverlayStyle, Rect};

/// 面板固定宽度（逻辑 px）；图表区域至少比它两侧各多留一个外边距才显示。
pub const OVERLAY_STYLE_EDITOR_WIDTH: f64 = 316.0;
/// 面板固定高度（逻辑 px）。
pub const OVERLAY_STYLE_EDITOR_HEIGHT: f64 = 166.0;
/// 面板与图表区域四边的安全间距（逻辑 px）。
pub const OVERLAY_STYLE_EDITOR_MARGIN: f64 = 8.0;
/// 颜色色块边长（逻辑 px）；候选主题 `series_palette` 的 8 个下标。
pub const OVERLAY_STYLE_SWATCH_SIZE: f64 = 24.0;
/// 线型、线宽、填充/标签开关、重置按钮与 hex 输入框的高度（逻辑 px）。
pub const OVERLAY_STYLE_BUTTON_HEIGHT: f64 = 26.0;
/// UI 预设按钮的三个常用线宽值（逻辑 px）；`SetLineWidth` 动作本身接受 `0.5..=8.0` 内任意有限值。
pub const OVERLAY_STYLE_LINE_WIDTH_PRESETS: [f64; 3] = [1.5, 3.0, 6.0];

const PADDING: f64 = 8.0;
const SWATCH_GAP: f64 = 6.0;
/// 标题栏关闭按钮边长（逻辑 px）。
const CLOSE_BUTTON_SIZE: f64 = 20.0;

/// 样式编辑面板的一个点击动作；`SetLineWidth` 接受 `0.5..=8.0` 内任意有限值。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OverlayStyleEditorAction {
    /// 将颜色切到主题 `series_palette` 的指定下标（0..=7）；非法下标由样式校验拒绝。
    SetColor(u8),
    /// 应用固定 RGBA 颜色，写入 `OverlayColor::Custom`。
    SetCustomColor(Color),
    /// 将描边切换为实线、虚线或点线。
    SetLineStyle(OverlayLineStyle),
    /// 将线宽设为 `0.5..=8.0` 内任意有限逻辑 px（UI 预设按钮为 1.5、3.0、6.0）。
    SetLineWidth(f64),
    /// 翻转 `OverlayStyle::fill`；不支持填充的工具禁用。
    ToggleFill,
    /// 翻转 `OverlayStyle::show_labels`；仅 Fibonacci 两工具可用。
    ToggleShowLabels,
    /// 恢复 `OverlayStyle::default()`（颜色 0、1.5 px、实线、填充与标签开启）。
    Reset,
    /// 关闭样式面板：仅取消当前 Overlay 选中，不修改或删除对象。
    Close,
}

impl OverlayStyleEditorAction {
    /// 按界面语言返回控件的可访问标签。
    pub fn label_for(self, locale: Locale) -> &'static str {
        let en = locale == Locale::EnUs;
        match self {
            Self::SetColor(0) => {
                if en {
                    "Color 1"
                } else {
                    "颜色 1"
                }
            }
            Self::SetColor(1) => {
                if en {
                    "Color 2"
                } else {
                    "颜色 2"
                }
            }
            Self::SetColor(2) => {
                if en {
                    "Color 3"
                } else {
                    "颜色 3"
                }
            }
            Self::SetColor(3) => {
                if en {
                    "Color 4"
                } else {
                    "颜色 4"
                }
            }
            Self::SetColor(4) => {
                if en {
                    "Color 5"
                } else {
                    "颜色 5"
                }
            }
            Self::SetColor(5) => {
                if en {
                    "Color 6"
                } else {
                    "颜色 6"
                }
            }
            Self::SetColor(6) => {
                if en {
                    "Color 7"
                } else {
                    "颜色 7"
                }
            }
            Self::SetColor(7) => {
                if en {
                    "Color 8"
                } else {
                    "颜色 8"
                }
            }
            Self::SetColor(_) => {
                if en {
                    "Color"
                } else {
                    "颜色"
                }
            }
            Self::SetCustomColor(_) => {
                if en {
                    "Custom color"
                } else {
                    "自定义颜色"
                }
            }
            Self::SetLineStyle(OverlayLineStyle::Solid) => {
                if en {
                    "Solid"
                } else {
                    "实线"
                }
            }
            Self::SetLineStyle(OverlayLineStyle::Dashed) => {
                if en {
                    "Dashed"
                } else {
                    "虚线"
                }
            }
            Self::SetLineStyle(OverlayLineStyle::Dotted) => {
                if en {
                    "Dotted"
                } else {
                    "点线"
                }
            }
            // OverlayLineStyle 为 non_exhaustive；未来新增线型在面板改版前先回退为通用文案。
            Self::SetLineStyle(_) => {
                if en {
                    "Line style"
                } else {
                    "线型"
                }
            }
            Self::SetLineWidth(width) => {
                if width == OVERLAY_STYLE_LINE_WIDTH_PRESETS[0] {
                    "1.5 px"
                } else if width == OVERLAY_STYLE_LINE_WIDTH_PRESETS[1] {
                    "3 px"
                } else if width == OVERLAY_STYLE_LINE_WIDTH_PRESETS[2] {
                    "6 px"
                } else if en {
                    "Width"
                } else {
                    "线宽"
                }
            }
            Self::ToggleFill => {
                if en {
                    "Fill"
                } else {
                    "填充"
                }
            }
            Self::ToggleShowLabels => {
                if en {
                    "Percent labels"
                } else {
                    "百分比标签"
                }
            }
            Self::Reset => {
                if en {
                    "Reset"
                } else {
                    "重置"
                }
            }
            Self::Close => {
                if en {
                    "Close"
                } else {
                    "关闭"
                }
            }
        }
    }
}

/// 一个样式控件的只读布局与状态；`rect` 为窗口局部逻辑 px。
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayStyleEditorControl {
    /// 点击时应用的动作。
    pub action: OverlayStyleEditorAction,
    /// 本地化可访问标签。
    pub label: &'static str,
    /// 控件矩形（窗口局部逻辑 px）。
    pub rect: Rect,
    /// 当前是否表示激活状态：当前颜色/线型/线宽，或布尔样式为 true。
    pub active: bool,
    /// 当前是否可点击；锁定对象全部禁用，忽略该样式的工具禁用填充/标签开关。
    pub enabled: bool,
}

/// 样式编辑面板的只读布局（窗口局部逻辑 px），供 headless/真实窗口测试定位控件。
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayStyleEditorLayout {
    /// 面板外框；固定在图表区域右上角并向内留 8 px。
    pub rect: Rect,
    /// 按绘制顺序排列的控件（8 色块、3 线型、3 线宽、填充、百分比标签、重置、关闭，共 18 项）。
    pub controls: Vec<OverlayStyleEditorControl>,
    /// 自定义颜色 hex 输入框矩形（窗口局部逻辑 px），供宿主定位测试；不属于 `controls` 动作项。
    pub hex_input_rect: Rect,
}

impl OverlayStyleEditorLayout {
    /// 查找指定动作的控件。
    pub fn control(&self, action: OverlayStyleEditorAction) -> Option<&OverlayStyleEditorControl> {
        self.controls
            .iter()
            .find(|control| control.action == action)
    }
}

/// 按当前选中对象与可用图表区域计算面板布局；未选中、区域不足或对象非法时返回 None。
///
/// `chart_bounds` 为图表 Element 的窗口局部矩形（不含 GPUI 工具栏）；面板是 GPUI 覆盖层，
/// 不进入 core Scene 或绘制统计。可用宽高不足 `面板尺寸 + 两侧外边距` 时整体隐藏，
/// 不挤压图表、不裁剪控件。
pub fn overlay_style_editor_layout(
    chart_bounds: Rect,
    overlay: Option<&Overlay>,
    locale: Locale,
) -> Option<OverlayStyleEditorLayout> {
    let overlay = overlay?;
    if !chart_bounds.is_valid()
        || chart_bounds.width < OVERLAY_STYLE_EDITOR_WIDTH + 2.0 * OVERLAY_STYLE_EDITOR_MARGIN
        || chart_bounds.height < OVERLAY_STYLE_EDITOR_HEIGHT + 2.0 * OVERLAY_STYLE_EDITOR_MARGIN
    {
        return None;
    }
    let left = chart_bounds.right() - OVERLAY_STYLE_EDITOR_MARGIN - OVERLAY_STYLE_EDITOR_WIDTH;
    let top = chart_bounds.top() + OVERLAY_STYLE_EDITOR_MARGIN;
    let rect = Rect::new(
        left,
        top,
        OVERLAY_STYLE_EDITOR_WIDTH,
        OVERLAY_STYLE_EDITOR_HEIGHT,
    );
    let style = overlay.style;
    let unlocked = !overlay.locked;
    let mut controls = Vec::with_capacity(18);
    let swatch_top = top + 32.0;
    for index in 0..8u8 {
        controls.push(OverlayStyleEditorControl {
            action: OverlayStyleEditorAction::SetColor(index),
            label: OverlayStyleEditorAction::SetColor(index).label_for(locale),
            rect: Rect::new(
                left + PADDING + f64::from(index) * (OVERLAY_STYLE_SWATCH_SIZE + SWATCH_GAP),
                swatch_top,
                OVERLAY_STYLE_SWATCH_SIZE,
                OVERLAY_STYLE_SWATCH_SIZE,
            ),
            active: style.color == OverlayColor::Palette(index),
            enabled: unlocked,
        });
    }
    let button_top = top + 64.0;
    for (line_style, offset) in [
        (OverlayLineStyle::Solid, PADDING),
        (OverlayLineStyle::Dashed, 60.0),
        (OverlayLineStyle::Dotted, 112.0),
    ] {
        let action = OverlayStyleEditorAction::SetLineStyle(line_style);
        controls.push(OverlayStyleEditorControl {
            action,
            label: action.label_for(locale),
            rect: Rect::new(left + offset, button_top, 48.0, OVERLAY_STYLE_BUTTON_HEIGHT),
            active: style.line_style == line_style,
            enabled: unlocked,
        });
    }
    for (index, width) in OVERLAY_STYLE_LINE_WIDTH_PRESETS.into_iter().enumerate() {
        let action = OverlayStyleEditorAction::SetLineWidth(width);
        controls.push(OverlayStyleEditorControl {
            action,
            label: action.label_for(locale),
            rect: Rect::new(
                left + 166.0 + index as f64 * 48.0,
                button_top,
                44.0,
                OVERLAY_STYLE_BUTTON_HEIGHT,
            ),
            active: (style.line_width - width).abs() <= f64::EPSILON,
            enabled: unlocked,
        });
    }
    let toggle_top = top + 98.0;
    controls.push(OverlayStyleEditorControl {
        action: OverlayStyleEditorAction::ToggleFill,
        label: OverlayStyleEditorAction::ToggleFill.label_for(locale),
        rect: Rect::new(
            left + PADDING,
            toggle_top,
            72.0,
            OVERLAY_STYLE_BUTTON_HEIGHT,
        ),
        active: style.fill,
        enabled: unlocked && overlay.kind.supports_fill(),
    });
    controls.push(OverlayStyleEditorControl {
        action: OverlayStyleEditorAction::ToggleShowLabels,
        label: OverlayStyleEditorAction::ToggleShowLabels.label_for(locale),
        rect: Rect::new(left + 86.0, toggle_top, 72.0, OVERLAY_STYLE_BUTTON_HEIGHT),
        active: style.show_labels,
        enabled: unlocked && overlay.kind.supports_percentage_labels(),
    });
    let reset = OverlayStyleEditorAction::Reset;
    controls.push(OverlayStyleEditorControl {
        action: reset,
        label: reset.label_for(locale),
        rect: Rect::new(left + 166.0, toggle_top, 72.0, OVERLAY_STYLE_BUTTON_HEIGHT),
        active: false,
        enabled: unlocked && style != OverlayStyle::default(),
    });
    let close = OverlayStyleEditorAction::Close;
    controls.push(OverlayStyleEditorControl {
        action: close,
        label: close.label_for(locale),
        rect: Rect::new(
            left + OVERLAY_STYLE_EDITOR_WIDTH - PADDING - CLOSE_BUTTON_SIZE,
            top + 6.0,
            CLOSE_BUTTON_SIZE,
            CLOSE_BUTTON_SIZE,
        ),
        // 关闭只取消选中，不修改样式，因此锁定对象上仍可用。
        active: false,
        enabled: true,
    });
    let hex_input_rect = Rect::new(
        left + PADDING,
        top + 132.0,
        OVERLAY_STYLE_EDITOR_WIDTH - 2.0 * PADDING,
        OVERLAY_STYLE_BUTTON_HEIGHT,
    );
    Some(OverlayStyleEditorLayout {
        rect,
        controls,
        hex_input_rect,
    })
}

/// 将动作应用到现有样式；返回 None 表示动作无需修改（线宽不在 `0.5..=8.0` 或不是有限值）。
pub(crate) fn apply_style_action(
    style: OverlayStyle,
    action: OverlayStyleEditorAction,
) -> Option<OverlayStyle> {
    match action {
        OverlayStyleEditorAction::SetColor(color_index) => {
            let mut next = style;
            next.color = OverlayColor::Palette(color_index);
            Some(next)
        }
        OverlayStyleEditorAction::SetCustomColor(color) => {
            let mut next = style;
            next.color = OverlayColor::Custom(color);
            Some(next)
        }
        OverlayStyleEditorAction::SetLineStyle(line_style) => {
            let mut next = style;
            next.line_style = line_style;
            Some(next)
        }
        OverlayStyleEditorAction::SetLineWidth(width) => {
            if !width.is_finite() || !(0.5..=8.0).contains(&width) {
                return None;
            }
            let mut next = style;
            next.line_width = width;
            Some(next)
        }
        OverlayStyleEditorAction::ToggleFill => {
            let mut next = style;
            next.fill = !next.fill;
            Some(next)
        }
        OverlayStyleEditorAction::ToggleShowLabels => {
            let mut next = style;
            next.show_labels = !next.show_labels;
            Some(next)
        }
        OverlayStyleEditorAction::Reset => Some(OverlayStyle::default()),
        // Close 不修改样式，由 View 在 `apply_overlay_style_editor_action` 中处理。
        OverlayStyleEditorAction::Close => None,
    }
}
