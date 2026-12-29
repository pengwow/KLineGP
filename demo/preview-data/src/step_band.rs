//! 0.4 新输出类型演示指标：上轨用 `Step` 阶梯线、下轨用 `Band { other }` 带状输出。
//!
//! 输出 0 `UPPER` 是最近 N 根 bar 的最高价（`OutputDraw::Step`）；输出 1 `BAND` 是
//! 最近 N 根 bar 的最低价（`OutputDraw::Band { other: OutputId(0) }`）。`Band` 自身
//! 负责画下轨边界线，并在 `other`（上轨）可见且非密集缩放时填充两轨之间的区域，
//! 因此只需要两个输出通道、图例也正好两项。

use std::collections::VecDeque;
use std::sync::Arc;

use klinegp_core::{
    Bar, CustomIndicatorKey, Indicator, IndicatorBuildError, IndicatorDefinition,
    IndicatorParamSpec, IndicatorParams, IndicatorState, OutputColor, OutputDraw, OutputId,
    OutputSpec,
};

/// 自定义定义 id：只影响运行时身份，不进入内置 `IndicatorKind`。
pub const STEP_BAND_DEFINITION_ID: &str = "demo.step-band";
/// 工作台默认窗口长度。
pub const STEP_BAND_DEFAULT_PERIOD: f64 = 20.0;

/// 参数标签使用 API 要求的编译期静态文本；用双语标签同时服务中英文预览。
const STEP_BAND_PARAMS: [IndicatorParamSpec; 1] = [IndicatorParamSpec::integer(
    "窗口 / Window",
    STEP_BAND_DEFAULT_PERIOD,
    2.0,
    240.0,
)];

/// 阶梯通道自定义指标定义：元数据 + 一组数值参数 + 计算实例工厂。
#[derive(Clone, Copy, Debug, Default)]
pub struct StepBandDef;

impl IndicatorDefinition for StepBandDef {
    fn id(&self) -> &str {
        STEP_BAND_DEFINITION_ID
    }

    fn name(&self) -> &str {
        "STEPBAND"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &STEP_BAND_PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = match params.as_slice() {
            [period] => *period,
            _ => {
                return Err(IndicatorBuildError::invalid(
                    "expected one window parameter",
                ));
            }
        };
        if !period.is_finite() || period.fract() != 0.0 || !(2.0..=240.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "window must be an integer between 2 and 240",
            ));
        }
        Ok(Box::new(StepBand::new(period as usize)))
    }
}

/// 默认窗口的阶梯通道构造参数。
pub fn step_band_key() -> CustomIndicatorKey {
    CustomIndicatorKey::new(STEP_BAND_DEFINITION_ID, [STEP_BAND_DEFAULT_PERIOD])
}

/// 返回可注册进 `IndicatorCatalog` 或 `KLineChartView::register_indicator` 的定义对象。
pub fn step_band_definition() -> Arc<dyn IndicatorDefinition> {
    Arc::new(StepBandDef)
}

struct StepBand {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl StepBand {
    fn new(period: usize) -> Self {
        let outputs = vec![
            OutputSpec {
                id: OutputId(0),
                name: "UPPER".into(),
                draw: OutputDraw::Step,
                color: OutputColor::Palette(0),
            },
            // Band 自身即下轨边界，other 指向上轨（Step）输出；填充由 Band 在非密集缩放且 other 可见时绘制。
            OutputSpec {
                id: OutputId(1),
                name: "BAND".into(),
                draw: OutputDraw::Band { other: OutputId(0) },
                color: OutputColor::Palette(2),
            },
        ];
        Self { period, outputs }
    }
}

struct StepBandState {
    period: usize,
    window: VecDeque<(f64, f64)>,
}

impl Indicator for StepBand {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(StepBandState {
            period: self.period,
            window: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for StepBandState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.window.push_back((bar.high, bar.low));
        if self.window.len() > self.period {
            self.window.pop_front();
        }
        if self.window.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let upper = self
            .window
            .iter()
            .map(|(high, _)| *high)
            .fold(f64::NEG_INFINITY, f64::max);
        let lower = self
            .window
            .iter()
            .map(|(_, low)| *low)
            .fold(f64::INFINITY, f64::min);
        out[0] = upper;
        out[1] = lower;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            window: self.window.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(high: f64, low: f64) -> Bar {
        Bar {
            ts: 0,
            open: (high + low) / 2.0,
            high,
            low,
            close: (high + low) / 2.0,
            volume: 1.0,
        }
    }

    #[test]
    fn definition_exposes_step_and_band_outputs() {
        let definition = StepBandDef;
        assert_eq!(definition.id(), STEP_BAND_DEFINITION_ID);
        assert_eq!(definition.name(), "STEPBAND");
        let params = definition.parameters();
        assert_eq!(params.len(), 1);
        assert_eq!(params[0].label, "窗口 / Window");
        assert_eq!(params[0].default, STEP_BAND_DEFAULT_PERIOD);
        assert_eq!((params[0].min, params[0].max), (2.0, 240.0));
        assert!(params[0].integer);

        let indicator = definition
            .build(&IndicatorParams::new([3.0]))
            .expect("valid three-bar step band");
        assert_eq!(indicator.warmup(), 2);
        let outputs = indicator.outputs();
        assert_eq!(outputs.len(), 2);
        assert_eq!(outputs[0].name, "UPPER");
        assert_eq!(outputs[0].draw, OutputDraw::Step);
        assert_eq!(outputs[1].name, "BAND");
        assert_eq!(outputs[1].draw, OutputDraw::Band { other: OutputId(0) });
        assert_eq!(
            step_band_key(),
            CustomIndicatorKey::new(STEP_BAND_DEFINITION_ID, [20.0])
        );
        assert!(definition.build(&IndicatorParams::new([1.0])).is_err());
        assert!(definition.build(&IndicatorParams::new([2.5])).is_err());
    }

    #[test]
    fn incremental_state_emits_upper_and_lower_after_warmup() {
        let indicator = StepBandDef
            .build(&IndicatorParams::new([3.0]))
            .expect("valid step band");
        let mut state = indicator.create_state();
        let mut out = [0.0; 2];

        state.step(&bar(105.0, 100.0), &mut out);
        assert!(out.iter().all(|value| value.is_nan()));
        state.step(&bar(108.0, 102.0), &mut out);
        assert!(out.iter().all(|value| value.is_nan()));
        state.step(&bar(110.0, 99.0), &mut out);
        assert_eq!(out, [110.0, 99.0]);

        let mut committed_snapshot = state.snapshot();
        let mut next = [0.0; 2];
        state.step(&bar(120.0, 90.0), &mut out);
        assert_eq!(out, [120.0, 90.0]);
        committed_snapshot.step(&bar(106.0, 101.0), &mut next);
        assert_eq!(next, [110.0, 99.0]);
    }
}
