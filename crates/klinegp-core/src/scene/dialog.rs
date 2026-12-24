//! P4 参数弹窗场景：DialogLayout 几何、面板/字段/按钮绘制与命中区。

use super::builder::SceneBuilder;
use super::layer::Layer;
use super::prim::{Prim, TextAlign, TextBaseline};
use crate::geometry::{Point, Rect};
use crate::indicator::ParamDialog;
use crate::theme::Theme;

/// 参数弹窗的最大宽度（逻辑 px）。
pub const DIALOG_WIDTH: f64 = 320.0;

const DIALOG_MARGIN: f64 = 16.0;
const DIALOG_PAD_X: f64 = 14.0;
const TITLE_TOP: f64 = 12.0;
const TITLE_FONT_SIZE: f64 = 13.0;
const FIELDS_TOP: f64 = 52.0;
const FIELD_ROW_HEIGHT: f64 = 34.0;
const FIELD_INPUT_TOP_OFFSET: f64 = 5.0;
const FIELD_INPUT_HEIGHT: f64 = 24.0;
const FIELD_INPUT_LEFT: f64 = 96.0;
const FIELD_TEXT_PAD_X: f64 = 8.0;
const FIELD_FONT_SIZE: f64 = 12.0;
const ERROR_BLOCK_HEIGHT: f64 = 18.0;
const ERROR_FONT_SIZE: f64 = 11.0;
const ERROR_TOP_OFFSET: f64 = 3.0;
const BUTTON_BLOCK_HEIGHT: f64 = 48.0;
const BUTTON_HEIGHT: f64 = 26.0;
const BUTTON_WIDTH: f64 = 72.0;
const BUTTON_GAP: f64 = 12.0;
const BUTTON_RIGHT_PAD: f64 = 14.0;
const BUTTON_BOTTOM_PAD: f64 = 14.0;
const PANEL_CORNER_RADIUS: f64 = 6.0;
const BORDER_WIDTH: f64 = 1.0;

/// 参数弹窗的 layout 与命中几何（scene-local 逻辑 px）。
#[derive(Clone, Debug, PartialEq)]
pub struct DialogLayout {
    /// 居中面板矩形。
    pub panel: Rect,
    /// 标题文本锚点（Left/Top）。
    pub title: Point,
    /// 与参数一一对应的输入框矩形（命中区）。
    pub field_rects: Vec<Rect>,
    /// 确定按钮矩形。
    pub ok_rect: Rect,
    /// 取消按钮矩形。
    pub cancel_rect: Rect,
}

fn finite_available(available: Rect) -> (f64, f64, f64, f64) {
    let x = if available.x.is_finite() {
        available.x
    } else {
        0.0
    };
    let y = if available.y.is_finite() {
        available.y
    } else {
        0.0
    };
    let width = if available.width.is_finite() {
        available.width.max(0.0)
    } else {
        0.0
    };
    let height = if available.height.is_finite() {
        available.height.max(0.0)
    } else {
        0.0
    };
    (x, y, width, height)
}

/// 由两个按钮的总宽与间距决定按钮矩形；空间不足时压缩宽度并保持在面板内。
fn button_rects(panel: Rect) -> (Rect, Rect) {
    let pad = BUTTON_RIGHT_PAD.min(panel.width / 2.0).max(0.0);
    let inner_width = (panel.width - 2.0 * pad).max(0.0);
    let (width, gap) = if inner_width >= 2.0 * BUTTON_WIDTH + BUTTON_GAP {
        (BUTTON_WIDTH, BUTTON_GAP)
    } else if inner_width >= BUTTON_GAP {
        ((inner_width - BUTTON_GAP) / 2.0, BUTTON_GAP)
    } else {
        (0.0, inner_width)
    };

    // 正常情况下按钮底边距面板底 14px、高 26px；面板过矮时夹到 panel.top 并缩短高度，
    // 保证按钮命中矩形不超出面板。
    let wanted_top = panel.bottom() - BUTTON_BOTTOM_PAD - BUTTON_HEIGHT;
    let top = wanted_top.max(panel.top());
    let height = BUTTON_HEIGHT.min((panel.bottom() - top).max(0.0));
    let right = panel.right() - pad;
    let ok = Rect::new(right - width, top, width, height);
    let cancel = Rect::new(ok.left() - gap - width, top, width, height);
    (ok, cancel)
}

pub(crate) fn push_border(builder: &mut SceneBuilder, rect: Rect, color: crate::theme::Color) {
    let left = rect.left();
    let right = rect.right();
    let top = rect.top();
    let bottom = rect.bottom();
    let edges = [
        (Point { x: left, y: top }, Point { x: right, y: top }),
        (
            Point { x: right, y: top },
            Point {
                x: right,
                y: bottom,
            },
        ),
        (
            Point {
                x: right,
                y: bottom,
            },
            Point { x: left, y: bottom },
        ),
        (Point { x: left, y: bottom }, Point { x: left, y: top }),
    ];
    for (from, to) in edges {
        builder.push(
            Layer::Tooltip,
            None,
            Prim::Line {
                from,
                to,
                width: BORDER_WIDTH,
                color,
                dash: None,
            },
        );
    }
}

/// 计算参数弹窗几何：宽 min(320, available.width-16)、高按字段/错误块决定并夹到
/// available.height-16，居中于 available；不修改 builder。
pub fn layout_param_dialog(available: Rect, dialog: &ParamDialog) -> DialogLayout {
    let (available_x, available_y, available_width, available_height) = finite_available(available);
    let width = (DIALOG_WIDTH.min(available_width - DIALOG_MARGIN)).max(0.0);
    let has_error = dialog.error().is_some_and(|message| !message.is_empty());
    let fields = dialog.fields().len();
    let desired_height = FIELDS_TOP
        + fields as f64 * FIELD_ROW_HEIGHT
        + if has_error { ERROR_BLOCK_HEIGHT } else { 0.0 }
        + BUTTON_BLOCK_HEIGHT;
    let height = desired_height.min((available_height - DIALOG_MARGIN).max(0.0));
    let panel = Rect::new(
        available_x + (available_width - width) / 2.0,
        available_y + (available_height - height) / 2.0,
        width,
        height,
    );
    let title = Point {
        x: panel.x + DIALOG_PAD_X,
        y: panel.y + TITLE_TOP,
    };

    let input_right = panel.right() - DIALOG_PAD_X;
    let wanted_left = panel.x + FIELD_INPUT_LEFT;
    let input_left = wanted_left.min(input_right).max(panel.x);
    let input_width = (input_right - input_left).max(0.0);
    let fields_top = panel.y + FIELDS_TOP;
    let field_rects = (0..fields)
        .map(|index| {
            let row_top = fields_top + index as f64 * FIELD_ROW_HEIGHT;
            Rect::new(
                input_left,
                row_top + FIELD_INPUT_TOP_OFFSET,
                input_width,
                FIELD_INPUT_HEIGHT,
            )
        })
        .collect::<Vec<_>>();
    let (ok_rect, cancel_rect) = button_rects(panel);

    DialogLayout {
        panel,
        title,
        field_rects,
        ok_rect,
        cancel_rect,
    }
}

/// 绘制参数弹窗（Layer::Tooltip、无 clip），返回与绘制一致的 DialogLayout。
///
/// 面板居中、标题、标签/输入框/活动字段光标、错误文本与底部取消/确定按钮均使用
/// Theme token；极窄/极矮可用区域不会 panic，返回的命中矩形与绘制矩形一致。
pub fn build_param_dialog(
    builder: &mut SceneBuilder,
    available: Rect,
    dialog: &ParamDialog,
    theme: &Theme,
) -> DialogLayout {
    let layout = layout_param_dialog(available, dialog);
    let panel = layout.panel;
    let accent = theme.series_palette[0];

    // 面板底与边框。
    builder.push(
        Layer::Tooltip,
        None,
        Prim::Quad {
            rect: panel,
            color: theme.tooltip_bg,
            corner_radius: PANEL_CORNER_RADIUS,
        },
    );
    push_border(builder, panel, theme.axis_line);

    builder.push(
        Layer::Tooltip,
        None,
        Prim::Text {
            pos: layout.title,
            text: dialog.title().into(),
            size: TITLE_FONT_SIZE,
            color: theme.tooltip_text,
            align: TextAlign::Left,
            baseline: TextBaseline::Top,
        },
    );

    let active_field = dialog.active_field();
    let labels = dialog.labels();
    for (index, rect) in layout.field_rects.iter().enumerate() {
        builder.push(
            Layer::Tooltip,
            None,
            Prim::Quad {
                rect: *rect,
                color: theme.bg,
                corner_radius: 0.0,
            },
        );
        let border_color = if active_field == Some(index) {
            accent
        } else {
            theme.axis_line
        };
        push_border(builder, *rect, border_color);

        let middle_y = rect.top() + rect.height / 2.0;
        builder.push(
            Layer::Tooltip,
            None,
            Prim::Text {
                pos: Point {
                    x: panel.x + DIALOG_PAD_X,
                    y: middle_y,
                },
                text: labels.get(index).copied().unwrap_or("").into(),
                size: FIELD_FONT_SIZE,
                color: theme.axis_text,
                align: TextAlign::Left,
                baseline: TextBaseline::Middle,
            },
        );

        let mut value = dialog.fields().get(index).cloned().unwrap_or_default();
        if active_field == Some(index) {
            value.push('|');
        }
        builder.push(
            Layer::Tooltip,
            None,
            Prim::Text {
                pos: Point {
                    x: rect.left() + FIELD_TEXT_PAD_X,
                    y: middle_y,
                },
                text: value.into(),
                size: FIELD_FONT_SIZE,
                color: theme.tooltip_text,
                align: TextAlign::Left,
                baseline: TextBaseline::Middle,
            },
        );
    }

    let fields_bottom = panel.y + FIELDS_TOP + layout.field_rects.len() as f64 * FIELD_ROW_HEIGHT;
    if let Some(error) = dialog.error().filter(|message| !message.is_empty()) {
        let error_y = fields_bottom + ERROR_TOP_OFFSET;
        // 极矮面板下不把错误文本画出面板底边。
        if error_y + ERROR_FONT_SIZE <= panel.bottom() {
            builder.push(
                Layer::Tooltip,
                None,
                Prim::Text {
                    pos: Point {
                        x: panel.x + DIALOG_PAD_X,
                        y: error_y,
                    },
                    text: error.into(),
                    size: ERROR_FONT_SIZE,
                    color: theme.down,
                    align: TextAlign::Left,
                    baseline: TextBaseline::Top,
                },
            );
        }
    }

    // 取消按钮：bg 填充 + axis_line 边框；确定按钮：palette[0] 填充。
    builder.push(
        Layer::Tooltip,
        None,
        Prim::Quad {
            rect: layout.cancel_rect,
            color: theme.bg,
            corner_radius: 0.0,
        },
    );
    push_border(builder, layout.cancel_rect, theme.axis_line);
    builder.push(
        Layer::Tooltip,
        None,
        Prim::Quad {
            rect: layout.ok_rect,
            color: accent,
            corner_radius: 0.0,
        },
    );

    let ok_center = Point {
        x: layout.ok_rect.left() + layout.ok_rect.width / 2.0,
        y: layout.ok_rect.top() + layout.ok_rect.height / 2.0,
    };
    let cancel_center = Point {
        x: layout.cancel_rect.left() + layout.cancel_rect.width / 2.0,
        y: layout.cancel_rect.top() + layout.cancel_rect.height / 2.0,
    };
    builder.push(
        Layer::Tooltip,
        None,
        Prim::Text {
            pos: cancel_center,
            text: dialog.locale().cancel_label().into(),
            size: FIELD_FONT_SIZE,
            color: theme.axis_text,
            align: TextAlign::Center,
            baseline: TextBaseline::Middle,
        },
    );
    builder.push(
        Layer::Tooltip,
        None,
        Prim::Text {
            pos: ok_center,
            text: dialog.locale().ok_label().into(),
            size: FIELD_FONT_SIZE,
            color: theme.tooltip_text,
            align: TextAlign::Center,
            baseline: TextBaseline::Middle,
        },
    );

    layout
}
