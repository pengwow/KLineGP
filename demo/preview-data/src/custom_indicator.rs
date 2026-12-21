//! 编译期 Rust 自定义指标 demo：最近 N 根 bar 的最高价 / 最低价 / 中价通道。
//!
//! 该定义属于 `preview-data`，由 Web 预览与桌面预览在每个工作台 `KLineChartView`
//! 创建后显式注册并创建实例；它不进入内置指标枚举，也不进入矩阵性能负载。

use std::collections::VecDeque;
use std::sync::Arc;

use klinegp_core::{
    Bar, CustomIndicatorKey, Indicator, IndicatorBuildError, IndicatorDefinition,
    IndicatorParamSpec, IndicatorParams, IndicatorState, OutputColor, OutputDraw, OutputId,
    OutputSpec,
};

/// 自定义定义 id：只影响运行时身份，不进入内置 `IndicatorKind`。
pub const CHANNEL_DEFINITION_ID: &str = "demo.high-low-channel";
/// 工作台默认窗口长度。
pub const CHANNEL_DEFAULT_PERIOD: f64 = 20.0;

/// 参数标签使用 API 要求的编译期静态文本；用双语标签同时服务中英文预览。
const CHANNEL_PARAMS: [IndicatorParamSpec; 1] = [IndicatorParamSpec::integer(
    "窗口 / Window",
    CHANNEL_DEFAULT_PERIOD,
    2.0,
    240.0,
)];

/// 自定义指标定义：元数据 + 一组数值参数 + 计算实例工厂。
#[derive(Clone, Copy, Debug, Default)]
pub struct HighLowChannelDef;

impl IndicatorDefinition for HighLowChannelDef {
    fn id(&self) -> &str {
        CHANNEL_DEFINITION_ID
    }

    fn name(&self) -> &str {
        "CHANNEL"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &CHANNEL_PARAMS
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
        Ok(Box::new(HighLowChannel::new(period as usize)))
    }
}

/// 默认窗口中价 / 最高 / 最低通道的运行时构造参数。
pub fn channel_key() -> CustomIndicatorKey {
    CustomIndicatorKey::new(CHANNEL_DEFINITION_ID, [CHANNEL_DEFAULT_PERIOD])
}

/// 返回可交给 `KLineChartView::register_indicator` 的定义对象。
pub fn channel_definition() -> Arc<dyn IndicatorDefinition> {
    Arc::new(HighLowChannelDef)
}

struct HighLowChannel {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl HighLowChannel {
    fn new(period: usize) -> Self {
        let outputs = vec![
            OutputSpec {
                id: OutputId(0),
                name: "UPPER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            },
            OutputSpec {
                id: OutputId(1),
                name: "LOWER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(1),
            },
            OutputSpec {
                id: OutputId(2),
                name: "MID".into(),
                draw: OutputDraw::Circle,
                color: OutputColor::Palette(2),
            },
        ];
        Self { period, outputs }
    }
}

struct HighLowState {
    period: usize,
    window: VecDeque<(f64, f64)>,
}

impl Indicator for HighLowChannel {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(HighLowState {
            period: self.period,
            window: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for HighLowState {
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
        out[2] = (upper + lower) / 2.0;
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
    fn definition_exposes_static_metadata_and_builds_valid_channels() {
        let definition = HighLowChannelDef;
        assert_eq!(definition.id(), CHANNEL_DEFINITION_ID);
        assert_eq!(definition.name(), "CHANNEL");
        let params = definition.parameters();
        assert_eq!(params.len(), 1);
        assert_eq!(params[0].label, "窗口 / Window");
        assert_eq!(params[0].default, CHANNEL_DEFAULT_PERIOD);
        assert_eq!((params[0].min, params[0].max), (2.0, 240.0));
        assert!(params[0].integer);

        let indicator = definition
            .build(&IndicatorParams::new([3.0]))
            .expect("valid three-bar channel");
        assert_eq!(indicator.warmup(), 2);
        assert_eq!(indicator.outputs().len(), 3);
        assert_eq!(indicator.outputs()[0].name, "UPPER");
        assert_eq!(indicator.outputs()[1].name, "LOWER");
        assert_eq!(indicator.outputs()[2].name, "MID");
        assert_eq!(indicator.outputs()[2].draw, OutputDraw::Circle);
        assert_eq!(
            channel_key(),
            CustomIndicatorKey::new(CHANNEL_DEFINITION_ID, [20.0])
        );
        assert!(definition.build(&IndicatorParams::new([1.0])).is_err());
        assert!(definition.build(&IndicatorParams::new([2.5])).is_err());
    }

    #[test]
    fn incremental_state_emits_channel_after_warmup_and_snapshot_is_independent() {
        let indicator = HighLowChannelDef
            .build(&IndicatorParams::new([3.0]))
            .expect("valid channel");
        let mut state = indicator.create_state();
        let mut out = [0.0; 3];

        state.step(&bar(105.0, 100.0), &mut out);
        assert!(out.iter().all(|value| value.is_nan()));
        state.step(&bar(108.0, 102.0), &mut out);
        assert!(out.iter().all(|value| value.is_nan()));
        state.step(&bar(110.0, 104.0), &mut out);
        assert_eq!(out, [110.0, 100.0, 105.0]);

        let mut committed_snapshot = state.snapshot();
        let mut next = [0.0; 3];
        state.step(&bar(120.0, 90.0), &mut next);
        assert_eq!(next, [120.0, 90.0, 105.0]);
        committed_snapshot.step(&bar(106.0, 101.0), &mut next);
        assert_eq!(next, [110.0, 101.0, 105.5]);
    }
}
