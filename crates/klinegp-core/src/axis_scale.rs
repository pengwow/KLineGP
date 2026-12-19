//! 独立多 Y 轴的自动范围：按 pane 与轴聚合主图蜡烛/绑定指标输出，不混合其它轴。

use crate::data::Series;
use crate::indicator::{IndicatorEntry, IndicatorSet, OutputBlocks};
use crate::layout::{ChartLayout, PaneId, PaneKind, SolvedLayout, YAxis, YAxisId};
use crate::scale::{
    PriceScale, PriceScaleMode, ScaleWarning, Viewport, autoscale_outputs_with_blocks,
    autoscale_price_with_blocks, visible_range,
};

/// 本模块使用的默认上下 padding（与 View 既有 0.08 一致）。
const AXIS_PAD_RATIO: f64 = 0.08;

/// 一个已求解的轴范围。
#[derive(Clone, Debug, PartialEq)]
pub struct AxisScale {
    /// 所属 pane。
    pub pane_id: PaneId,
    /// 轴 id；空 `y_axes` 的隐式主轴为 `YAxisId::PRIMARY`。
    pub axis_id: YAxisId,
    /// 是否为该 pane 的主轴（配置第一个轴；空轴列表的隐式轴为 true）。
    pub is_primary: bool,
    /// 自动范围及模板降级后的 scale。
    pub scale: PriceScale,
    /// Log/Percent 无法保持时的降级原因。
    pub warning: Option<ScaleWarning>,
}

/// 一个 pane 的全部轴范围，顺序与配置 `y_axes` 相同。
#[derive(Clone, Debug, PartialEq)]
pub struct PaneAxisScales {
    /// 对应 pane。
    pub pane_id: PaneId,
    /// 每轴独立范围。
    pub axes: Vec<AxisScale>,
}

impl PaneAxisScales {
    /// 主轴范围（第一个）；永远至少一项。
    pub fn primary(&self) -> Option<&AxisScale> {
        self.axes.first()
    }

    /// 按 id 查轴范围。
    pub fn axis(&self, axis_id: YAxisId) -> Option<&AxisScale> {
        self.axes.iter().find(|scale| scale.axis_id == axis_id)
    }

    /// 按 id 查 scale 值。
    pub fn scale_for(&self, axis_id: YAxisId) -> Option<PriceScale> {
        self.axis(axis_id).map(|axis| axis.scale)
    }
}

/// 解析指标实际使用的轴 id：显式绑定存在时使用它，`None` 或未知 id 回退 pane 主轴；
/// 空 `y_axes` 的隐式主轴为 `YAxisId::PRIMARY`。
pub fn resolve_indicator_axis_id(entry: &IndicatorEntry, axes: &[YAxis]) -> YAxisId {
    let primary = axes.first().map_or(YAxisId::PRIMARY, |axis| axis.id);
    entry
        .y_axis_id()
        .filter(|axis_id| axes.iter().any(|axis| axis.id == *axis_id))
        .unwrap_or(primary)
}

fn outputs_for_axis<'a>(
    indicators: &'a IndicatorSet,
    pane_id: PaneId,
    axes: &[YAxis],
    target: YAxisId,
) -> Vec<(&'a [f64], &'a OutputBlocks)> {
    let mut outputs = Vec::new();
    for entry in indicators.entries() {
        if entry.pane() != pane_id || resolve_indicator_axis_id(entry, axes) != target {
            continue;
        }
        for output_index in 0..entry.outputs().len() {
            if !entry.is_visible(output_index) {
                continue;
            }
            if let Some(values) = entry.values(output_index)
                && !values.is_empty()
                && let Some(blocks) = entry.output_blocks(output_index)
            {
                outputs.push((values, blocks));
            }
        }
    }
    outputs
}

/// 计算每个 pane、每个轴的独立自动范围。
///
/// - 主轴范围：主图 pane 的主轴同时包含可见蜡烛高低价与绑定到它的可见指标输出；
///   副图 pane 的主轴只包含绑定指标输出。
/// - 附加轴范围：无论主图或副图，只包含绑定到该轴的可见指标输出。
/// - `main_primary_mode` 为 `Some` 时覆盖主图主轴配置的 mode（兼容既有
///   `ChartConfig::price_scale_mode`）；其它轴一律使用各自 `YAxis.mode`。
/// - `y_axes` 为空的 pane 获得一个隐式右侧线性主轴，使用 `YAxisId::PRIMARY`，
///   其绑定未知的指标全部回退到该隐式主轴，保持旧单轴行为。
/// - 每轴 `reverse` 写入最终 `PriceScale.reverse`，使映射、绘制、刻度与十字光标一致翻转。
/// - 每轴 `AxisRange::Fixed { min, max }` 在自动缩放后覆盖原始价格域；固定边界须有限、
///   `min < max`，且按最终模式通过 `PriceScale::validate`（Log 还要求 `min > 0`）。非法
///   固定范围静默回退自动结果，不产生额外 warning。固定范围不关闭 padding。
///
/// 每轴使用 64-bar 精确块摘要，与逐值自动范围等价。返回顺序与 `solved.panes` 一致。
pub fn compute_axis_scales(
    series: &Series,
    viewport: &Viewport,
    layout: &ChartLayout,
    solved: &SolvedLayout,
    indicators: &IndicatorSet,
    main_primary_mode: Option<PriceScaleMode>,
) -> Vec<PaneAxisScales> {
    let mut result = Vec::with_capacity(solved.panes.len());
    for (index, pane_layout) in solved.panes.iter().enumerate() {
        let Some(pane) = layout.panes.get(index) else {
            continue;
        };
        let axes = if pane.y_axes.is_empty() {
            vec![YAxis::right_linear()]
        } else {
            pane.y_axes.clone()
        };
        let visible = visible_range(viewport, pane_layout.plot, series.len());
        let is_main = matches!(pane.kind, PaneKind::Main);
        let mut scales = Vec::with_capacity(axes.len());
        for (axis_index, axis) in axes.iter().enumerate() {
            let is_primary = axis_index == 0;
            let mode = if is_main && is_primary {
                main_primary_mode.unwrap_or(axis.mode)
            } else {
                axis.mode
            };
            let template = PriceScale {
                reverse: axis.reverse,
                mode,
                min: 0.0,
                max: 1.0,
                top_pad_ratio: AXIS_PAD_RATIO,
                bottom_pad_ratio: AXIS_PAD_RATIO,
                reference_price: None,
            };
            let outputs = outputs_for_axis(indicators, pane_layout.pane_id, &axes, axis.id);
            let mut auto = if is_main && is_primary {
                autoscale_price_with_blocks(series, visible.clone(), &template, &outputs)
            } else {
                autoscale_outputs_with_blocks(visible.clone(), &template, &outputs)
            };
            if let Some((min, max)) = axis.range.bounds() {
                let candidate = PriceScale {
                    min,
                    max,
                    ..auto.scale
                };
                if candidate.validate().is_ok() {
                    auto.scale = candidate;
                }
            }
            auto.scale.reverse = axis.reverse;
            scales.push(AxisScale {
                pane_id: pane_layout.pane_id,
                axis_id: axis.id,
                is_primary,
                scale: auto.scale,
                warning: auto.warning,
            });
        }
        result.push(PaneAxisScales {
            pane_id: pane_layout.pane_id,
            axes: scales,
        });
    }
    result
}
