//! 自动价格范围：只读可见 bar 与启用的指标输出，确定性求 min/max 并按模式降级。

use std::ops::Range;

use super::price::{PriceScale, PriceScaleMode};
use crate::data::Series;
use crate::indicator::OutputBlocks;

/// 默认 padding 比例（模板 padding 非法时使用）。
const DEFAULT_PAD_RATIO: f64 = 0.08;

/// 自动价格范围的返回值：总会通过 `PriceScale::validate` 的 scale 与降级警告。
#[derive(Clone, Debug, PartialEq)]
pub struct AutoScale {
    /// 计算结果（保证合法）。
    pub scale: PriceScale,
    /// 模式降级事实；`None` 表示未降级。
    pub warning: Option<ScaleWarning>,
}

/// 价格轴自动范围过程中发生的降级。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScaleWarning {
    /// Log 模式的最终 `min <= 0`，已降级为 Linear；`observed_min` 为降级时的最终下界。
    NonPositiveForLog {
        /// 降级时的最终（含退化展开/回退域）价格下界。
        observed_min: f64,
    },
    /// Percent 模式缺少有限正基期，已降级为 Linear。
    PercentReferenceFallback,
}

/// 模板 padding 合法则沿用，否则使用默认 0.08 / 0.08。
fn normalized_pads(template: &PriceScale) -> (f64, f64) {
    let top = template.top_pad_ratio;
    let bottom = template.bottom_pad_ratio;
    if top.is_finite() && bottom.is_finite() && top >= 0.0 && bottom >= 0.0 && top + bottom < 1.0 {
        (top, bottom)
    } else {
        (DEFAULT_PAD_RATIO, DEFAULT_PAD_RATIO)
    }
}

/// 无任何有限数值时的回退：模板有效则原样沿用（保留 mode/pads/reference），
/// 否则构造 `[0, 1]` 回退域并按模式降级。
fn autoscale_without_values(template: &PriceScale) -> AutoScale {
    if template.validate().is_ok() {
        let mut scale = *template;
        // reference_price 仅 Percent 使用；Linear/Log 归一化为 None。
        if scale.mode != PriceScaleMode::Percent {
            scale.reference_price = None;
        }
        return AutoScale {
            scale,
            warning: None,
        };
    }
    let (top_pad, bottom_pad) = normalized_pads(template);
    let candidate = PriceScale {
        reverse: template.reverse,
        mode: template.mode,
        min: 0.0,
        max: 1.0,
        top_pad_ratio: top_pad,
        bottom_pad_ratio: bottom_pad,
        reference_price: if template.mode == PriceScaleMode::Percent {
            template.reference_price
        } else {
            None
        },
    };
    if candidate.validate().is_ok() {
        return AutoScale {
            scale: candidate,
            warning: None,
        };
    }
    let (mode, warning) = match template.mode {
        PriceScaleMode::Log => (
            PriceScaleMode::Linear,
            Some(ScaleWarning::NonPositiveForLog {
                observed_min: candidate.min,
            }),
        ),
        PriceScaleMode::Percent => (
            PriceScaleMode::Linear,
            Some(ScaleWarning::PercentReferenceFallback),
        ),
        PriceScaleMode::Linear => (PriceScaleMode::Linear, None),
    };
    let scale = PriceScale {
        reverse: template.reverse,
        mode,
        min: 0.0,
        max: 1.0,
        top_pad_ratio: top_pad,
        bottom_pad_ratio: bottom_pad,
        reference_price: None,
    };
    AutoScale { scale, warning }
}

/// 已有有限观测范围时：退化域展开、padding 归一化、按模式降级并校验。
///
/// `percent_reference` 为 Percent 模式的首可见收盘价（由 `autoscale_price` 提供）；
/// 仅指标输出没有 bar，因此 `autoscale_outputs` 传入 `None`，Percent 会降级为 Linear。
fn autoscale_with_bounds(
    min: f64,
    max: f64,
    template: &PriceScale,
    percent_reference: Option<f64>,
) -> AutoScale {
    // 退化数值域：展开为 mid ± 1%（mid == 0 时 ±1）。
    let mid = min / 2.0 + max / 2.0;
    let tolerance = f64::EPSILON * 1.0_f64.max(mid.abs());
    let (mut min, mut max) = (min, max);
    if max - min <= tolerance {
        let mut delta = if mid == 0.0 { 1.0 } else { mid.abs() * 0.01 };
        let mut lo = mid - delta;
        let mut hi = mid + delta;
        // 极端有限值的防御：保证展开后仍是有限合法区间。
        if !hi.is_finite() {
            hi = f64::MAX;
        }
        if !lo.is_finite() {
            lo = -f64::MAX;
        }
        if lo >= hi {
            delta = 1.0;
            lo = mid - delta;
            hi = mid + delta;
        }
        min = lo;
        max = hi;
    }

    let (top_pad, bottom_pad) = normalized_pads(template);
    let mut mode = template.mode;
    let mut reference_price = None;
    let mut warning = None;

    match template.mode {
        PriceScaleMode::Log => {
            if min <= 0.0 {
                mode = PriceScaleMode::Linear;
                warning = Some(ScaleWarning::NonPositiveForLog { observed_min: min });
            }
        }
        PriceScaleMode::Percent => match percent_reference {
            Some(close) if close.is_finite() && close > 0.0 => {
                reference_price = Some(close);
            }
            _ => {
                mode = PriceScaleMode::Linear;
                warning = Some(ScaleWarning::PercentReferenceFallback);
            }
        },
        PriceScaleMode::Linear => {}
    }

    let scale = PriceScale {
        reverse: template.reverse,
        mode,
        min,
        max,
        top_pad_ratio: top_pad,
        bottom_pad_ratio: bottom_pad,
        reference_price,
    };
    // 不变式：以上路径对有限观测值总能构造合法 scale；防御性再校验一次。
    if scale.validate().is_err() {
        return AutoScale {
            scale: PriceScale {
                reverse: template.reverse,
                mode: PriceScaleMode::Linear,
                min: 0.0,
                max: 1.0,
                top_pad_ratio: DEFAULT_PAD_RATIO,
                bottom_pad_ratio: DEFAULT_PAD_RATIO,
                reference_price: None,
            },
            warning,
        };
    }
    AutoScale { scale, warning }
}

/// 根据可见 bar 与启用指标的输出计算价格轴范围。
///
/// `visible` 是 bar 下标半开区间（结束端按 `series.len()` 截断）；`template` 提供模式、
/// padding 与无数据时的回退域；`extra_series` 是与 series 同下标对齐的启用指标数值切片，
/// 越界忽略、NaN/Inf 视为缺失。返回值总含合法的 `PriceScale`；仅当无法保留模板模式时
/// 降级为 Linear 并给出 warning。
pub fn autoscale_price(
    series: &Series,
    visible: Range<usize>,
    template: &PriceScale,
    extra_series: &[&[f64]],
) -> AutoScale {
    let start = visible.start;
    let end = visible.end.min(series.len());
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut found = false;

    if start < end {
        if let Some((bar_min, bar_max)) = series.bar_price_bounds(start..end) {
            min = min.min(bar_min);
            max = max.max(bar_max);
            found = true;
        }
        for extra in extra_series {
            let stop = end.min(extra.len());
            if start >= stop {
                continue;
            }
            for &value in &extra[start..stop] {
                if value.is_finite() {
                    min = min.min(value);
                    max = max.max(value);
                    found = true;
                }
            }
        }
    }

    if !found {
        return autoscale_without_values(template);
    }
    let first_close = if start < end {
        series.get(start).map(|bar| bar.close)
    } else {
        None
    };
    autoscale_with_bounds(min, max, template, first_close)
}

/// 仅根据指标输出计算价格轴范围（副图自动范围）。
///
/// `visible` 是 bar 下标半开区间；`outputs` 中的每个切片按下标与 bar 对齐，越界与
/// NaN/Inf 忽略，只统计可见区间内的有限值。padding、退化数值域展开、Log/Percent
/// 模式降级与无数据回退逻辑与 `autoscale_price` 一致；Percent 模式没有 bar 可提供
/// 基期，存在有限值时降级为 Linear 并给出 `ScaleWarning::PercentReferenceFallback`。
pub fn autoscale_outputs(
    visible: Range<usize>,
    template: &PriceScale,
    outputs: &[&[f64]],
) -> AutoScale {
    let start = visible.start;
    let end = visible.end;
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut found = false;

    if start < end {
        for output in outputs {
            let stop = end.min(output.len());
            if start >= stop {
                continue;
            }
            for &value in &output[start..stop] {
                if value.is_finite() {
                    min = min.min(value);
                    max = max.max(value);
                    found = true;
                }
            }
        }
    }

    if !found {
        return autoscale_without_values(template);
    }
    autoscale_with_bounds(min, max, template, None)
}

/// 与 [`autoscale_price`] 相同，但 bar 的 high/low 来自 `Series` 的 64-bar 完整块
/// 摘要（完整前缀直接用全局块极值缓存，未对齐/尾部/forming 逐值回退），启用指标
/// 输出（`extra_blocks`）的 min/max 来自 [`OutputBlocks`] 分块摘要。
///
/// `extra_blocks` 每项必须与同名 `extra_series` 切片按下标对齐；摘要未覆盖的
/// 尾部（forming / 未满块）由 `OutputBlocks` 查询自动回退扫描原始切片，因此结果与
/// 逐值扫描一致。
pub fn autoscale_price_with_blocks(
    series: &Series,
    visible: Range<usize>,
    template: &PriceScale,
    extra_blocks: &[(&[f64], &OutputBlocks)],
) -> AutoScale {
    let start = visible.start;
    let end = visible.end.min(series.len());
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut found = false;

    if start < end {
        if let Some((bar_min, bar_max)) = series.bar_price_bounds(start..end) {
            min = min.min(bar_min);
            max = max.max(bar_max);
            found = true;
        }
        for &(output, blocks) in extra_blocks {
            if let Some((extra_min, extra_max)) = blocks.min_max(output, start..end) {
                min = min.min(extra_min);
                max = max.max(extra_max);
                found = true;
            }
        }
    }

    if !found {
        return autoscale_without_values(template);
    }
    let first_close = if start < end {
        series.get(start).map(|bar| bar.close)
    } else {
        None
    };
    autoscale_with_bounds(min, max, template, first_close)
}

/// 与 [`autoscale_outputs`] 相同，但每个输出使用 [`OutputBlocks`] 分块摘要求
/// min/max。完整块用摘要，块边界/末尾未满块/forming 回退扫描原始切片，语义与
/// 逐值扫描一致。
pub fn autoscale_outputs_with_blocks(
    visible: Range<usize>,
    template: &PriceScale,
    outputs: &[(&[f64], &OutputBlocks)],
) -> AutoScale {
    let start = visible.start;
    let end = visible.end;
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut found = false;

    if start < end {
        for &(output, blocks) in outputs {
            if let Some((output_min, output_max)) = blocks.min_max(output, start..end) {
                min = min.min(output_min);
                max = max.max(output_max);
                found = true;
            }
        }
    }

    if !found {
        return autoscale_without_values(template);
    }
    autoscale_with_bounds(min, max, template, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Bar, Period, Tick};
    use crate::scale::PriceScaleMode;

    fn bar(i: usize) -> Bar {
        let open = 100.0 + (i % 23) as f64 * 0.07;
        let close = open + ((i % 7) as f64 - 3.0) * 0.11;
        Bar {
            ts: 1_700_000_000_000 + i as i64 * 60_000,
            open,
            high: open.max(close) + 0.5 + (i % 5) as f64 * 0.03,
            low: open.min(close) - 0.5 - (i % 3) as f64 * 0.02,
            close,
            volume: 10.0 + i as f64,
        }
    }

    fn template(mode: PriceScaleMode) -> PriceScale {
        PriceScale {
            reverse: false,
            mode,
            min: 0.0,
            max: 1.0,
            top_pad_ratio: 0.08,
            bottom_pad_ratio: 0.08,
            reference_price: None,
        }
    }

    /// P13 之前的逐 bar 实现，作为 P14 块摘要路径的独立参照。
    fn naive_autoscale_price(
        series: &Series,
        visible: Range<usize>,
        template: &PriceScale,
        extra_series: &[&[f64]],
    ) -> AutoScale {
        let start = visible.start;
        let end = visible.end.min(series.len());
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut found = false;
        if start < end {
            for i in start..end {
                if let Some(bar) = series.get(i)
                    && bar.low.is_finite()
                    && bar.high.is_finite()
                {
                    min = min.min(bar.low);
                    max = max.max(bar.high);
                    found = true;
                }
                for extra in extra_series {
                    if let Some(value) = extra.get(i)
                        && value.is_finite()
                    {
                        min = min.min(*value);
                        max = max.max(*value);
                        found = true;
                    }
                }
            }
        }
        if !found {
            return autoscale_without_values(template);
        }
        let first_close = if start < end {
            (start..end)
                .find_map(|i| series.get(i))
                .map(|bar| bar.close)
        } else {
            None
        };
        autoscale_with_bounds(min, max, template, first_close)
    }

    #[test]
    fn block_backed_price_autoscale_matches_naive_across_ranges_modes_and_extras() {
        let mut series =
            Series::from_closed("AUTO", Period::Min1, (0..205).map(bar)).expect("valid bars");
        let last_ts = 1_700_000_000_000 + 204 * 60_000;
        series
            .apply_tick(Tick {
                ts: last_ts + 60_000,
                price: 250.0,
                volume_delta: 2.0,
            })
            .expect("valid forming tick");
        assert_eq!(series.len(), 206);
        let extra: Vec<f64> = (0..220)
            .map(|i| {
                if i % 7 == 3 {
                    f64::NAN
                } else if i == 150 {
                    500.0
                } else {
                    90.0 + (i % 13) as f64 * 0.4
                }
            })
            .collect();
        let extra = &extra[..];
        let ranges = [
            0..1usize,
            0..63,
            0..64,
            0..65,
            0..128,
            0..135,
            0..192,
            0..205,
            0..206,
            0..999,
            1..64,
            17..333,
            63..65,
            64..128,
            128..129,
            130..200,
            190..206,
            205..206,
            206..206,
            300..400,
        ];
        for range in ranges {
            for mode in [
                PriceScaleMode::Linear,
                PriceScaleMode::Log,
                PriceScaleMode::Percent,
            ] {
                let template = template(mode);
                let naive = naive_autoscale_price(&series, range.clone(), &template, &[]);
                assert_eq!(
                    autoscale_price(&series, range.clone(), &template, &[]),
                    naive,
                    "autoscale_price mode={mode:?} range={range:?}"
                );
                assert_eq!(
                    autoscale_price_with_blocks(&series, range.clone(), &template, &[]),
                    naive,
                    "autoscale_price_with_blocks mode={mode:?} range={range:?}"
                );
                let naive_extra =
                    naive_autoscale_price(&series, range.clone(), &template, &[extra]);
                assert_eq!(
                    autoscale_price(&series, range.clone(), &template, &[extra]),
                    naive_extra,
                    "autoscale_price with extra mode={mode:?} range={range:?}"
                );
            }
        }
    }
}
