//! P4 图例场景：每个 pane 左上角的指标名/输出 chip/参数入口与命中区。

use super::builder::SceneBuilder;
use super::layer::Layer;
use super::prim::{Prim, TextAlign, TextBaseline};
use crate::geometry::{Point, Rect};
use crate::i18n::Locale;
use crate::indicator::{IndicatorId, IndicatorSet, OutputColor};
use crate::layout::{ChartLayout, SolvedLayout};
use crate::theme::{Color, Theme};

/// 图例字号（逻辑 px）。
pub const LEGEND_FONT_SIZE: f64 = 12.0;
/// 图例行高（逻辑 px）。
pub const LEGEND_LINE_HEIGHT: f64 = 18.0;
/// 文本宽度估算系数：width = 字符数 * 字号 * 该系数。
pub const LEGEND_TEXT_WIDTH_FACTOR: f64 = 0.62;
/// 相邻图例元素的水平间距（逻辑 px）。
pub const LEGEND_ITEM_GAP: f64 = 10.0;
/// 可点击 chip 命中区相对文本宽度的左右扩展（逻辑 px）。
pub const LEGEND_HIT_PAD_X: f64 = 4.0;
/// 可点击 chip 命中区高度（逻辑 px）。
pub const LEGEND_HIT_HEIGHT: f64 = 16.0;
/// 图例距 plot 左边缘的内边距。
pub const LEGEND_PAD_LEFT: f64 = 8.0;
/// 图例距 plot 右边缘的内边距（换行阈值）。
pub const LEGEND_PAD_RIGHT: f64 = 8.0;
/// 图例距 plot 上边缘的内边距。
pub const LEGEND_PAD_TOP: f64 = 6.0;

/// 图例命中后由 view 执行的动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegendAction {
    /// 切换某指标实例的某输出可见性。
    ToggleOutput {
        /// 指标实例 id。
        indicator: IndicatorId,
        /// 输出下标（0 基）。
        output: usize,
    },
    /// 打开某指标实例的参数弹窗。
    EditParams {
        /// 指标实例 id。
        indicator: IndicatorId,
    },
}

/// 一个图例命中区：scene-local 矩形与对应动作。
#[derive(Clone, Debug, PartialEq)]
pub struct LegendHit {
    /// 命中矩形（scene-local 逻辑 px）。
    pub rect: Rect,
    /// 命中后执行的动作。
    pub action: LegendAction,
}

/// 文本宽度估算：字符数 * 字号 * 0.62。
fn estimate_text_width(text: &str) -> f64 {
    text.chars().count() as f64 * LEGEND_FONT_SIZE * LEGEND_TEXT_WIDTH_FACTOR
}

/// 图例中可见输出的颜色语义解析。
fn legend_color(color: OutputColor, theme: &Theme) -> Color {
    match color {
        OutputColor::Palette(index) => theme.series_palette[usize::from(index) % 8],
        OutputColor::Volume => theme.volume_up,
        OutputColor::Sign => theme.up,
        OutputColor::Midpoint | OutputColor::Rising => theme.up,
    }
}

struct LegendElement {
    label: String,
    color: Color,
    action: Option<LegendAction>,
}

/// 为 solved.panes（与 chart.panes 按索引对齐）生成图例文本与命中区。
///
/// 每个 pane 从 plot 左上 (left+8, top+6) 起按行流式排布，行高 18、字号 12；
/// 超出 plot.right()-8 换行，换到下一行时若命中区已超出 plot.bottom() 则停止。
/// 文本走 Layer::Legend 且无 clip；命中区的矩形成 scene-local 且全部位于对应
/// pane.plot 内。返回按绘制顺序排列的命中区。
pub fn build_legends(
    builder: &mut SceneBuilder,
    solved: &SolvedLayout,
    chart: &ChartLayout,
    indicators: &IndicatorSet,
    theme: &Theme,
) -> Vec<LegendHit> {
    build_legends_with_locale(builder, solved, chart, indicators, theme, Locale::ZhCn)
}

/// 按界面语言构建图例；仅参数入口文案随语言变化，其余几何与命中区语义不变。
pub fn build_legends_with_locale(
    builder: &mut SceneBuilder,
    solved: &SolvedLayout,
    chart: &ChartLayout,
    indicators: &IndicatorSet,
    theme: &Theme,
    locale: Locale,
) -> Vec<LegendHit> {
    let mut hits: Vec<LegendHit> = Vec::new();

    for (pane_index, pane_layout) in solved.panes.iter().enumerate() {
        let Some(pane) = chart.panes.get(pane_index) else {
            continue;
        };
        let plot = pane_layout.plot;
        if !plot.is_valid() {
            continue;
        }
        let left = plot.left() + LEGEND_PAD_LEFT;
        let right_limit = plot.right() - LEGEND_PAD_RIGHT;
        let line_width = right_limit - left;
        if line_width < 0.0 {
            continue;
        }
        let mut x = left;
        let mut y = plot.top() + LEGEND_PAD_TOP;
        let mut row_has_content = false;

        'pane: for indicator_id in &pane.indicators {
            let Some(entry) = indicators.entry(*indicator_id) else {
                continue;
            };
            let display_name = entry.display_name();
            let outputs = entry.outputs();
            let mut elements: Vec<LegendElement> = Vec::new();

            if outputs.len() == 1 {
                let color = if entry.is_visible(0) {
                    legend_color(outputs[0].color, theme)
                } else {
                    theme.axis_text
                };
                elements.push(LegendElement {
                    label: display_name.to_owned(),
                    color,
                    action: Some(LegendAction::ToggleOutput {
                        indicator: *indicator_id,
                        output: 0,
                    }),
                });
            } else {
                elements.push(LegendElement {
                    label: display_name.to_owned(),
                    color: theme.axis_text,
                    action: None,
                });
                for (output, spec) in outputs.iter().enumerate() {
                    let color = if entry.is_visible(output) {
                        legend_color(spec.color, theme)
                    } else {
                        theme.axis_text
                    };
                    elements.push(LegendElement {
                        label: spec.name.to_string(),
                        color,
                        action: Some(LegendAction::ToggleOutput {
                            indicator: *indicator_id,
                            output,
                        }),
                    });
                }
            }
            if !entry.spec().params().is_empty() {
                elements.push(LegendElement {
                    label: locale.params_label().to_owned(),
                    color: theme.axis_text,
                    action: Some(LegendAction::EditParams {
                        indicator: *indicator_id,
                    }),
                });
            }

            for element in elements {
                let width = estimate_text_width(&element.label);
                // 单个元素比整行还宽时无法通过换行放下，直接跳过以免溢出。
                if width > line_width {
                    continue;
                }
                if row_has_content && x + width > right_limit {
                    y += LEGEND_LINE_HEIGHT;
                    x = left;
                }
                // 命中区高 16，必须连同文本一起放得进 plot 底边。
                if y + LEGEND_HIT_HEIGHT > plot.bottom() {
                    break 'pane;
                }
                builder.push(
                    Layer::Legend,
                    None,
                    Prim::Text {
                        pos: Point { x, y },
                        text: element.label.into(),
                        size: LEGEND_FONT_SIZE,
                        color: element.color,
                        align: TextAlign::Left,
                        baseline: TextBaseline::Top,
                    },
                );
                if let Some(action) = element.action {
                    hits.push(LegendHit {
                        rect: Rect::new(
                            x - LEGEND_HIT_PAD_X,
                            y,
                            width + 2.0 * LEGEND_HIT_PAD_X,
                            LEGEND_HIT_HEIGHT,
                        ),
                        action,
                    });
                }
                x += width + LEGEND_ITEM_GAP;
                row_has_content = true;
            }
        }
    }

    hits
}

/// 查找 scene-local 点命中的图例项（矩形边界包含在内）；多个命中取列表中的第一个。
pub fn legend_hit(hits: &[LegendHit], pos: Point) -> Option<LegendAction> {
    hits.iter().find_map(|hit| {
        if pos.x >= hit.rect.left()
            && pos.x <= hit.rect.right()
            && pos.y >= hit.rect.top()
            && pos.y <= hit.rect.bottom()
        {
            Some(hit.action)
        } else {
            None
        }
    })
}
