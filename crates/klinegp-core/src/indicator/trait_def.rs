//! 指标输出元数据与 `Indicator` / `IndicatorState` 协议（价格为原始数值单位）。

use smol_str::SmolStr;

use crate::data::{Bar, Series};

/// 输出下标（0 基，与 `Indicator::outputs` 的顺序一致）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OutputId(pub usize);

/// 输出的绘制语义。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OutputDraw {
    /// 折线。
    Line,
    /// 以零为基线的柱状图。
    Histogram,
    /// 按 bar 位置绘制的圆点（每个有限值一个圆；密集缩放时按像素列取最后一个有限值）。
    Circle,
    /// 阶梯线：值保持到下一个有限值（先水平后垂直），NaN 断开。
    Step,
    /// 带状填充：在自身边界线与 `other` 输出边界线之间做闭合带状填充。
    ///
    /// `other` 必须指向另一输出（非自引用），且该输出的 `draw` 为 `Line` 或 `Step`。
    /// 填充仅在非密集缩放（`bar_width >= 1.0`）且 `other` 输出可见时绘制，填充色取自身解析色
    /// 叠加 `INDICATOR_BAND_FILL_ALPHA`（透明描边）；其余情况只绘制自身边界线。
    Band {
        /// 另一条边界线的输出下标。
        other: OutputId,
    },
}

/// 输出的颜色语义；显示层按 Theme 的调色板/成交量色/涨跌色解析。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutputColor {
    /// 使用 `theme.series_palette[index % 8]`。
    Palette(u8),
    /// 成交量色：按 bar 方向 `close >= open -> theme.volume_up`，否则 `theme.volume_down`。
    Volume,
    /// 符号色：值 `>= 0 -> theme.up`，否则 `theme.down`。
    Sign,
    /// 区间中价色：值 `< (bar.high + bar.low) / 2 -> theme.up`，否则 `theme.down`。
    /// 缺少对应 bar 时该点不绘制。
    Midpoint,
    /// 相对前值色：当前值 `>` 上一 bar 的原始输出值（缺失或非有限视为负无穷）
    /// 时 `theme.up`，否则 `theme.down`；首根 bar 因而按上升着色。
    Rising,
}

/// 单个指标输出的元数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputSpec {
    /// 输出下标（0 基）。
    pub id: OutputId,
    /// 图例/输出显示名（如 `MA`、`DIF`、`RSI6`）。
    pub name: SmolStr,
    /// 绘制语义。
    pub draw: OutputDraw,
    /// 颜色语义。
    pub color: OutputColor,
}

/// 指标定义：元数据 + 全量参考实现 + 增量状态工厂。
pub trait Indicator: Send + Sync {
    /// 输出定义（顺序固定，下标即 `OutputId`）。
    fn outputs(&self) -> &[OutputSpec];

    /// 前 `warmup` 根 bar（下标 `0..warmup`）所有输出均为缺失。
    ///
    /// 下标 `>= warmup` 开始可能有值；单个输出仍可用 NaN 延后（例如 RSI 的各周期）。
    fn warmup(&self) -> usize;

    /// 创建从空状态开始、逐根推进的增量状态。
    fn create_state(&self) -> Box<dyn IndicatorState>;

    /// 全量参考实现：output-major `[output][bar]`。
    ///
    /// 长度等于 `series.len()`（含 forming），缺失位置为 `f64::NAN`。
    ///
    /// 默认实现从空状态逐根重放同一套 `step_with_turnover` 与 forming 快照，
    /// 让外部 Rust 指标只需维护一份增量算法。内置指标覆盖此方法保留独立参考实现对拍。
    fn recompute_all(&self, series: &Series) -> Vec<Vec<f64>> {
        let output_count = self.outputs().len();
        let mut outputs = vec![Vec::with_capacity(series.len()); output_count];
        let mut buffer = vec![f64::NAN; output_count];
        let mut state = self.create_state();
        for (index, bar) in series.closed().iter().enumerate() {
            state.step_with_turnover(bar, series.turnover_at(index), &mut buffer);
            for (output, value) in outputs.iter_mut().zip(buffer.iter()) {
                output.push(*value);
            }
        }
        if let Some(forming) = series.forming() {
            let mut working = state.snapshot();
            working.step_with_turnover(
                forming,
                series.turnover_at(series.closed().len()),
                &mut buffer,
            );
            for (output, value) in outputs.iter_mut().zip(buffer.iter()) {
                output.push(*value);
            }
        }
        outputs
    }
}

/// 指标增量状态；每次 `step` 输入一根 bar，输出当前 bar 的各输出值。
pub trait IndicatorState: Send {
    /// 推进一根 bar；`out.len() == outputs().len()`，缺失写 `f64::NAN`。
    fn step(&mut self, bar: &Bar, out: &mut [f64]);

    /// 带成交额上下文推进一根 bar。
    ///
    /// `turnover` 是该 bar 已知的成交额（有限、非负）；`None` 表示宿主未提供或该位置
    /// 未知。默认实现忽略上下文并调用 [`Self::step`]，既有自定义/内置状态无需改动。
    /// 依赖成交额的指标（如 AVP）覆盖本方法；`step` 本身仍必须以无上下文方式可调用。
    fn step_with_turnover(&mut self, bar: &Bar, _turnover: Option<f64>, out: &mut [f64]) {
        self.step(bar, out);
    }

    /// 常量大小状态快照（用于 forming 重算），不得复制历史输出。
    fn snapshot(&self) -> Box<dyn IndicatorState>;
}
