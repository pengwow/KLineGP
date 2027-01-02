//! 价格/时间轴刻度生成与 UTC 时间标签格式化（scene-local 逻辑 px / UTC 毫秒）。

use crate::data::{Bar, Period, PeriodSpec, PeriodUnit, Series};
use crate::format::{
    DisplayOptions, MAX_PRICE_PRECISION, format_decimal, format_time_label_in_zone,
};
use crate::geometry::Rect;
use crate::scale::{PriceScale, PriceScaleMode, Viewport, index_to_x, price_to_y, x_to_index};
use crate::timezone::ChartTimeZone;

/// 价格轴相邻标签最小间距，逻辑 px。
pub const MIN_PRICE_LABEL_SPACING: f64 = 70.0;
/// 时间轴相邻标签最小间距，逻辑 px。
pub const MIN_TIME_LABEL_SPACING: f64 = 80.0;
/// 轴标签字号，逻辑 px。
pub const AXIS_LABEL_FONT_SIZE: f64 = 12.0;
/// 价格轴文字距绘图区右缘的内缩，逻辑 px。
pub const PRICE_AXIS_LABEL_INSET: f64 = 8.0;
/// 时间轴标签中心距绘图区左右边缘的最小留白，逻辑 px。
pub const TIME_LABEL_EDGE_MARGIN: f64 = 34.0;

/// 一个价格轴刻度：原始价格值、y 坐标与已格式化的标签。
#[derive(Clone, Debug, PartialEq)]
pub struct PriceTick {
    /// 刻度对应的实际价格（价格单位；Percent 模式也是原始价格，而非百分比）。
    pub value: f64,
    /// 刻度在绘图区内的 y 坐标（scene-local 逻辑 px）。
    pub y: f64,
    /// 已格式化的标签文本（Linear/Log 为实际价格，Percent 带 %）。
    pub label: String,
}

/// 一个时间轴刻度：全局 bar 下标、x 坐标与已格式化的 UTC 标签。
#[derive(Clone, Debug, PartialEq)]
pub struct TimeTick {
    /// bar 在 Series 中的 0 基下标（始终为时间步长的全局倍数）。
    pub index: usize,
    /// 刻度在绘图区内的 x 坐标（scene-local 逻辑 px）。
    pub x: f64,
    /// 已格式化的 UTC 标签文本。
    pub label: String,
}

/// 同侧间距比较的数值容差（逻辑 px）。
const SPACING_TOLERANCE: f64 = 1e-9;
/// 最多可容纳的价格刻度区间数（防止异常极小 min_spacing 造成超大循环）。
const MAX_PRICE_INTERVALS: f64 = 10_000.0;
/// 价格刻度候选数的安全上限。
const MAX_PRICE_CANDIDATES: usize = 100_000;
/// 时间刻度数量的安全上限。
const MAX_TIME_TICKS: usize = 100_000;
/// 固定小数位上限（避免极端步长产生过长字符串）。
const MAX_DECIMALS: usize = 15;
/// 一日的毫秒数。
const MS_PER_DAY: i64 = 86_400_000;

/// 求不小于 `raw` 的 nice step：1/2/5×10^n。非法输入返回 NaN。
fn nice_step(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 {
        return f64::NAN;
    }
    let exponent = raw.log10().floor();
    if !exponent.is_finite() {
        return f64::NAN;
    }
    let base = 10.0_f64.powi(exponent as i32);
    if !base.is_finite() || base <= 0.0 {
        // 极端次正规/溢出区间：退回 raw 本身，仍为正有限步长。
        return raw;
    }
    let fraction = raw / base;
    let nice = if fraction <= 1.0 {
        1.0
    } else if fraction <= 2.0 {
        2.0
    } else if fraction <= 5.0 {
        5.0
    } else {
        10.0
    };
    let step = nice * base;
    if step.is_finite() && step > 0.0 {
        step
    } else {
        raw
    }
}

/// 求不小于 `raw` 的 nice 整数步长（1/2/5×10^n，n>=0；最小 1）。
fn nice_int_step(raw: f64) -> Option<usize> {
    if raw.is_nan() || raw < 0.0 {
        return None;
    }
    // 最小步长 1 根 bar；raw 下溢到 0 时也取 1。
    if raw <= 1.0 {
        return Some(1);
    }
    if !raw.is_finite() {
        return None;
    }
    let exponent = raw.log10().floor();
    if !exponent.is_finite() {
        return None;
    }
    let base = 10.0_f64.powi(exponent as i32);
    if !base.is_finite() || base <= 0.0 {
        return None;
    }
    let fraction = raw / base;
    let nice = if fraction <= 1.0 {
        1.0
    } else if fraction <= 2.0 {
        2.0
    } else if fraction <= 5.0 {
        5.0
    } else {
        10.0
    };
    let step_f = nice * base;
    if !step_f.is_finite() || step_f < 1.0 {
        return Some(1);
    }
    if step_f >= usize::MAX as f64 {
        return None;
    }
    let step = step_f.round();
    if step < 1.0 {
        Some(1)
    } else {
        Some(step as usize)
    }
}

/// 由 nice step 决定固定小数位（避免逐帧小数位变化）。
fn decimals_for_step(step: f64) -> usize {
    if !step.is_finite() || step <= 0.0 {
        return 0;
    }
    let mut decimals = 0usize;
    let mut threshold = 1.0_f64;
    while decimals < MAX_DECIMALS && step < threshold * (1.0 - 1e-12) {
        threshold /= 10.0;
        decimals += 1;
    }
    decimals
}

/// 用固定小数位格式化数值，并把 -0.0 归一化为 0.0。
fn format_fixed(value: f64, decimals: usize) -> String {
    let normalized = if value == 0.0 { 0.0 } else { value };
    format!("{normalized:.decimals$}")
}

/// 按展示选项格式化刻度数值；legacy 等价参数走旧路径以保持超过 12 位小数时的旧输出。
fn format_tick_number(value: f64, decimals: usize, options: &DisplayOptions) -> String {
    if options.price_precision.is_none() && !options.group_thousands && !options.trim_trailing_zeros
    {
        format_fixed(value, decimals)
    } else {
        format_decimal(
            value,
            decimals,
            options.group_thousands,
            options.trim_trailing_zeros,
        )
    }
}

/// 计算价格轴刻度（按 y 升序，相邻 y 间距 >= `min_spacing_px`）。
///
/// 支持 Linear / Log / Percent：
/// - Linear 在原始价格空间、Log 在 `ln(price)` 空间、Percent 在相对
///   `reference_price` 的百分比空间按全局 nice step 倍数（1/2/5×10^n）生成候选；
/// - 过滤到 `[scale.min, scale.max]` 与 plot 内部，换算 y 后按 y 升序；
/// - 标签小数位固定由步长决定；Percent 标签带 `%`；Log 用实际价格标注；
/// - 非法 scale/plot/min_spacing、内高容纳不下一个最小间距时返回空 Vec。
///
/// `min_spacing_px` 单位为逻辑 px。
pub fn price_ticks(scale: &PriceScale, plot: Rect, min_spacing_px: f64) -> Vec<PriceTick> {
    price_ticks_with_options(scale, plot, min_spacing_px, &DisplayOptions::legacy())
}

/// 按展示选项计算价格轴刻度（按 y 升序，相邻 y 间距 >= `min_spacing_px`）。
///
/// 候选生成与旧 [`price_ticks`] 相同：Linear 在原始价格空间、Log 在 `ln(price)`
/// 空间、Percent 在相对 `reference_price` 的百分比空间按 nice step 倍数生成，过滤到
/// `[scale.min, scale.max]` 与 plot 内部后换算 y。格式化遵循 `options`：
/// `price_precision == Some` 时强制该小数位（夹到 0..=12），`None` 沿用 nice-step
/// 小数位；Linear/Log 对实际价格做千分位/尾零折叠，Percent 对 mapped 百分比值
/// 格式化后追加 `%`。非法 scale/plot/min_spacing 返回空 Vec。
///
/// `min_spacing_px` 单位为逻辑 px。
pub fn price_ticks_with_options(
    scale: &PriceScale,
    plot: Rect,
    min_spacing_px: f64,
    options: &DisplayOptions,
) -> Vec<PriceTick> {
    if scale.validate().is_err()
        || !plot.is_valid()
        || !min_spacing_px.is_finite()
        || min_spacing_px <= 0.0
    {
        return Vec::new();
    }

    let inner_top = plot.top() + scale.top_pad_ratio * plot.height;
    let inner_bottom = plot.bottom() - scale.bottom_pad_ratio * plot.height;
    let inner_height = inner_bottom - inner_top;
    if !inner_height.is_finite() || inner_height <= 0.0 {
        return Vec::new();
    }
    let intervals = (inner_height / min_spacing_px)
        .floor()
        .min(MAX_PRICE_INTERVALS);
    if !intervals.is_finite() || intervals < 1.0 {
        return Vec::new();
    }

    // 映射空间：Linear=price, Log=ln(price), Percent=相对基期的百分比。
    let (mapped_min, mapped_max, reference) = match scale.mode {
        PriceScaleMode::Linear => (scale.min, scale.max, None),
        PriceScaleMode::Log => (scale.min.ln(), scale.max.ln(), None),
        PriceScaleMode::Percent => {
            let Some(reference) = scale.reference_price else {
                return Vec::new();
            };
            // 等价于 (price/reference - 1) * 100，但先做减法与乘法可减少边界舍入误差。
            let mapped_min = (scale.min - reference) * 100.0 / reference;
            let mapped_max = (scale.max - reference) * 100.0 / reference;
            (mapped_min, mapped_max, Some(reference))
        }
    };
    if !mapped_min.is_finite() || !mapped_max.is_finite() || mapped_max <= mapped_min {
        return Vec::new();
    }
    let span = mapped_max - mapped_min;
    if !span.is_finite() || span <= 0.0 {
        return Vec::new();
    }
    let step = nice_step(span / intervals);
    if !step.is_finite() || step <= 0.0 {
        return Vec::new();
    }

    // 按全局 step 倍数生成候选（不依赖可见区间起点）；容差只吸收浮点舍入，
    // 不会改变候选仍在全局 nice step 网格上的事实。
    let mapped_tol = 1e-12 * (1.0 + mapped_min.abs().max(mapped_max.abs()));
    let first_k = ((mapped_min - mapped_tol) / step).ceil();
    let last_k = ((mapped_max + mapped_tol) / step).floor();
    if !first_k.is_finite() || !last_k.is_finite() || last_k < first_k {
        return Vec::new();
    }
    let count_f = last_k - first_k + 1.0;
    if !count_f.is_finite() || count_f <= 0.0 || count_f > MAX_PRICE_CANDIDATES as f64 {
        return Vec::new();
    }
    let candidate_count = count_f as usize;
    let mut candidates: Vec<(f64, f64, f64)> = Vec::with_capacity(candidate_count);
    for offset in 0..candidate_count {
        let k = first_k + offset as f64;
        let mapped = k * step;
        if !mapped.is_finite()
            || mapped < mapped_min - mapped_tol
            || mapped > mapped_max + mapped_tol
        {
            continue;
        }
        let raw_value = match scale.mode {
            PriceScaleMode::Linear => mapped,
            PriceScaleMode::Log => mapped.exp(),
            PriceScaleMode::Percent => {
                let Some(reference) = reference else {
                    continue;
                };
                // 先乘后除，避免 (1 + pct/100) 在域端点产生 1 ulp 越界。
                reference + (reference * mapped) / 100.0
            }
        };
        if !raw_value.is_finite() {
            continue;
        }
        // 只把落在边界容差内的候选夹到域端点；真正越界的候选丢弃。
        let value_tol = 1e-12 * (1.0 + scale.min.abs().max(scale.max.abs()));
        let value = if raw_value < scale.min {
            if scale.min - raw_value <= value_tol {
                scale.min
            } else {
                continue;
            }
        } else if raw_value > scale.max {
            if raw_value - scale.max <= value_tol {
                scale.max
            } else {
                continue;
            }
        } else {
            raw_value
        };
        let y = price_to_y(scale, value, plot);
        // 过滤到 plot 内边界（严格内部，避免标签在上下边缘溢出）。
        if !y.is_finite() || y <= plot.top() || y >= plot.bottom() {
            continue;
        }
        candidates.push((mapped, value, y));
    }
    candidates.sort_by(|a, b| a.2.total_cmp(&b.2));

    let decimals = match scale.mode {
        PriceScaleMode::Linear | PriceScaleMode::Percent => decimals_for_step(step),
        PriceScaleMode::Log => {
            // Log 的步长在 ln 空间：至少保留步长本身决定的小数位，同时参考最小
            // 价格增量，避免极小价格被四舍五入成相同标签。
            let price_span = scale.min * step.exp_m1().abs();
            let price_decimals = if price_span.is_finite() && price_span > 0.0 {
                decimals_for_step(price_span)
            } else {
                0
            };
            decimals_for_step(step).max(price_decimals)
        }
    };

    let decimals = match options.price_precision {
        Some(precision) => usize::from(precision).min(MAX_PRICE_PRECISION),
        None => decimals,
    };

    let mut ticks = Vec::with_capacity(candidates.len());
    let mut last_y = f64::NEG_INFINITY;
    for (mapped, value, y) in candidates {
        if !ticks.is_empty() && y - last_y < min_spacing_px - SPACING_TOLERANCE {
            continue;
        }
        let label = match scale.mode {
            PriceScaleMode::Linear | PriceScaleMode::Log => {
                format_tick_number(value, decimals, options)
            }
            PriceScaleMode::Percent => {
                format!("{}%", format_tick_number(mapped, decimals, options))
            }
        };
        ticks.push(PriceTick { value, y, label });
        last_y = y;
    }
    ticks
}

/// 计算时间轴刻度（x 升序；索引始终为全局步长倍数）。
///
/// 步长只由 `vp.bar_width`（逻辑 px / bar）与 `min_spacing_px`（逻辑 px）决定：
/// 取不小于 `min_spacing_px / bar_width` 的 nice 整数 1/2/5×10^n。候选下标
/// `k * step`（k>=0），过滤到 `index < series.len()` 且
/// `x ∈ [plot.left()+TIME_LABEL_EDGE_MARGIN, plot.right()-TIME_LABEL_EDGE_MARGIN]`。
/// 平移视口不会改变步长或全局锚点；非法输入/空序列返回空 Vec。
pub fn time_ticks(
    series: &Series,
    vp: &Viewport,
    plot: Rect,
    min_spacing_px: f64,
) -> Vec<TimeTick> {
    time_ticks_with_options(series, vp, plot, min_spacing_px, &DisplayOptions::legacy())
}

/// 按展示选项计算时间轴刻度（x 升序；索引始终为全局步长倍数）。
///
/// 步长/候选/边界过滤与旧 [`time_ticks`] 完全相同；标签使用 `options.timezone` 的
/// 固定 UTC 偏移时区经 [`format_time_label_in_zone`] 生成（秒周期 `HH:mm:ss`、
/// 分钟/小时周期 `HH:mm`、日周期 `MM-DD`、周/月周期 `YYYY-MM`、年周期 `YYYY`）。
/// 不支持 DST / IANA 规则；时区
/// 标签不追加后缀。非法输入/空序列返回空 Vec。
pub fn time_ticks_with_options(
    series: &Series,
    vp: &Viewport,
    plot: Rect,
    min_spacing_px: f64,
    options: &DisplayOptions,
) -> Vec<TimeTick> {
    time_ticks_with_label(series, vp, plot, min_spacing_px, |bar| {
        format_time_label_in_zone(bar.ts, series.period(), options.timezone)
    })
}

/// 按展示选项与逐时间戳解析的时区计算时间轴刻度（x 升序；索引始终为全局步长倍数）。
///
/// 步长/候选/边界过滤与 [`time_ticks_with_options`] 完全相同；标签对每根 bar
/// 独立取 `time_zone.offset_at(bar.ts)` 并用 [`format_time_label_in_zone`] 生成
/// （秒周期 `HH:mm:ss`、分钟/小时周期 `HH:mm`、日周期 `MM-DD`、周/月周期
/// `YYYY-MM`、年周期 `YYYY`）。因此可见区间跨 DST 切换时，切换前后的刻度各按
/// 自己时间戳的偏移显示；不追加时区后缀。非法输入/空序列返回空 Vec。
///
/// `options` 暂时保留以对齐旧签名（时区已完全由 `time_zone` 逐点解析）。
pub fn time_ticks_with_zone(
    series: &Series,
    vp: &Viewport,
    plot: Rect,
    min_spacing_px: f64,
    options: &DisplayOptions,
    time_zone: &ChartTimeZone,
) -> Vec<TimeTick> {
    let _ = options;
    time_ticks_with_label(series, vp, plot, min_spacing_px, |bar| {
        format_time_label_in_zone(bar.ts, series.period(), time_zone.offset_at(bar.ts))
    })
}

/// 时间轴刻度的共享实现：步长/候选/边界过滤固定，标签由 `label_for` 按 bar 提供。
fn time_ticks_with_label(
    series: &Series,
    vp: &Viewport,
    plot: Rect,
    min_spacing_px: f64,
    label_for: impl Fn(Bar) -> String,
) -> Vec<TimeTick> {
    if series.is_empty()
        || !plot.is_valid()
        || !vp.bar_width.is_finite()
        || vp.bar_width <= 0.0
        || !vp.right.is_finite()
        || !min_spacing_px.is_finite()
        || min_spacing_px <= 0.0
    {
        return Vec::new();
    }
    let x_min = plot.left() + TIME_LABEL_EDGE_MARGIN;
    let x_max = plot.right() - TIME_LABEL_EDGE_MARGIN;
    if x_min > x_max {
        return Vec::new();
    }
    let Some(step) = nice_int_step(min_spacing_px / vp.bar_width) else {
        return Vec::new();
    };
    let idx_min = x_to_index(vp, x_min, plot);
    let idx_max = x_to_index(vp, x_max, plot);
    if !idx_min.is_finite() || !idx_max.is_finite() {
        return Vec::new();
    }
    let step_f = step as f64;
    let first_k = (idx_min / step_f).ceil().max(0.0);
    let max_k = (series.len() - 1) / step;
    let last_k = (idx_max / step_f).floor();
    if !first_k.is_finite() || !last_k.is_finite() || last_k < first_k {
        return Vec::new();
    }
    if first_k > max_k as f64 || last_k < 0.0 {
        return Vec::new();
    }
    let start_k = first_k as usize;
    let end_k = (last_k as usize).min(max_k);
    if start_k > end_k {
        return Vec::new();
    }
    let count = end_k - start_k + 1;
    if count > MAX_TIME_TICKS {
        return Vec::new();
    }
    let mut ticks = Vec::with_capacity(count.min(4096));
    for k in start_k..=end_k {
        let Some(index) = k.checked_mul(step) else {
            break;
        };
        if index >= series.len() {
            break;
        }
        let Some(bar) = series.get(index) else {
            continue;
        };
        let x = index_to_x(vp, index as f64, plot);
        if !x.is_finite() || x < x_min || x > x_max {
            continue;
        }
        let label = label_for(bar);
        ticks.push(TimeTick { index, x, label });
    }
    ticks
}

/// 将 UTC 毫秒时间戳按周期格式化为标签（不依赖系统时区/当前时间）。
///
/// - 秒周期：`HH:mm:ss`；
/// - 分钟/小时周期：`HH:mm`（UTC，分钟截断）；
/// - 日周期：`MM-DD`；
/// - 周/月周期：`YYYY-MM`；
/// - 年周期：`YYYY`。
///
/// 使用纯整数 UTC 日历换算，支持负时间戳（1970 年之前）。
pub fn format_time_label(ts_ms: i64, period: Period) -> String {
    match period {
        Period::Second1
        | Period::Second5
        | Period::Second15
        | Period::Second30
        | Period::Custom(PeriodSpec {
            unit: PeriodUnit::Second,
            ..
        }) => {
            let total_seconds = ts_ms.rem_euclid(MS_PER_DAY) / 1_000;
            let hour = total_seconds / 3_600;
            let minute = (total_seconds % 3_600) / 60;
            let second = total_seconds % 60;
            format!("{hour:02}:{minute:02}:{second:02}")
        }
        Period::Min1
        | Period::Min5
        | Period::Min15
        | Period::Min30
        | Period::Hour1
        | Period::Hour4
        | Period::Custom(PeriodSpec {
            unit: PeriodUnit::Minute | PeriodUnit::Hour,
            ..
        }) => {
            let ms_of_day = ts_ms.rem_euclid(MS_PER_DAY);
            let total_minutes = ms_of_day / 60_000;
            let hour = total_minutes / 60;
            let minute = total_minutes % 60;
            format!("{hour:02}:{minute:02}")
        }
        Period::Day1
        | Period::Custom(PeriodSpec {
            unit: PeriodUnit::Day,
            ..
        }) => {
            let days = ts_ms.div_euclid(MS_PER_DAY);
            let (_, month, day) = civil_from_days(days);
            format!("{month:02}-{day:02}")
        }
        Period::Week1
        | Period::Month1
        | Period::Custom(PeriodSpec {
            unit: PeriodUnit::Week | PeriodUnit::Month,
            ..
        }) => {
            let days = ts_ms.div_euclid(MS_PER_DAY);
            let (year, month, _) = civil_from_days(days);
            if year < 0 {
                format!("-{:04}-{month:02}", year.unsigned_abs())
            } else {
                format!("{year:04}-{month:02}")
            }
        }
        Period::Year1
        | Period::Custom(PeriodSpec {
            unit: PeriodUnit::Year,
            ..
        }) => {
            let days = ts_ms.div_euclid(MS_PER_DAY);
            let (year, _, _) = civil_from_days(days);
            if year < 0 {
                format!("-{:04}", year.unsigned_abs())
            } else {
                format!("{year:04}")
            }
        }
    }
}

/// 将 UTC 毫秒时间戳格式化为 tooltip 时间标签：`YYYY-MM-DD HH:mm`。
///
/// 始终使用 UTC，不依赖系统时区；分钟由日内毫秒截断。负时间戳（1970 年之前）
/// 按欧几里得日/日内毫秒换算；负年份带 `-` 号且年份至少 4 位。
pub fn format_tooltip_time(ts_ms: i64) -> String {
    let days = ts_ms.div_euclid(MS_PER_DAY);
    let ms_of_day = ts_ms.rem_euclid(MS_PER_DAY);
    let (year, month, day) = civil_from_days(days);
    let total_minutes = ms_of_day / 60_000;
    let hour = total_minutes / 60;
    let minute = total_minutes % 60;
    if year < 0 {
        format!(
            "-{:04}-{month:02}-{day:02} {hour:02}:{minute:02}",
            year.unsigned_abs()
        )
    } else {
        format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
    }
}

/// 自 1970-01-01 起的天数（可负）转 UTC 公历年月日（Howard Hinnant civil_from_days）。
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let day = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let month = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = if month <= 2 { year + 1 } else { year };
    (year, month as u32, day as u32)
}
