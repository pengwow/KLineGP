//! 编译期 Rust 自定义指标最小示例：在 View 上注册 `HighLowChannelDef`，再创建一个实例。
//!
//! 运行：`cargo run -p klinegp-gpui --example custom_indicator`。
//! 图表图例中的「参数」入口可修改窗口长度，数值范围由注册表校验；
//! 定义在宿主的 Rust crate 中实现，不需要脚本、动态库或热加载。

use std::collections::VecDeque;
use std::sync::Arc;

use gpui::{
    Bounds, Context, Entity, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_platform::application;
use klinegp_core::{
    Bar, CustomIndicatorKey, Indicator, IndicatorBuildError, IndicatorDefinition,
    IndicatorParamSpec, IndicatorParams, IndicatorState, OutputColor, OutputDraw, OutputId,
    OutputSpec, PaneId, Period, Series, Theme,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const DEF_ID: &str = "example.high-low-channel";
const WIDTH: f64 = 1240.0;
const HEIGHT: f64 = 720.0;
const BAR_COUNT: usize = 480;
const BAR_MS: i64 = 60_000;
const START_TS: i64 = 1_704_067_200_000;

const PARAMS: [IndicatorParamSpec; 1] = [IndicatorParamSpec::integer("窗口", 20.0, 2.0, 240.0)];

/// 最近 N 根 bar 的最高价 / 最低价 / 中价通道。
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

/// 宿主只需要写一份增量状态；默认 `Indicator::recompute_all` 会重放同一实现。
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

/// 编译期定义：稳定 id、显示名、数值参数元数据，以及按参数构建计算实例的工厂。
struct HighLowChannelDef;

impl IndicatorDefinition for HighLowChannelDef {
    fn id(&self) -> &str {
        DEF_ID
    }

    fn name(&self) -> &str {
        "CHANNEL"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = match params.as_slice() {
            [period] => *period,
            _ => return Err(IndicatorBuildError::invalid("expected one period")),
        };
        if !period.is_finite() || period.fract() != 0.0 || !(2.0..=240.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "period must be an integer between 2 and 240",
            ));
        }
        Ok(Box::new(HighLowChannel::new(period as usize)))
    }
}

fn build_series() -> Series {
    let mut bars = Vec::with_capacity(BAR_COUNT);
    let mut previous_close: f64 = 100.0;
    for index in 0..BAR_COUNT {
        let phase = index as f64;
        let center = 112.0 + (phase * 0.055).sin() * 9.0 + (phase * 0.013).cos() * 2.5;
        let open = previous_close;
        let close = center + (phase * 0.21).sin() * 0.8;
        let high = open.max(close) + 0.55 + (phase * 0.17).cos().abs() * 0.5;
        let low = open.min(close) - 0.55 - (phase * 0.11).sin().abs() * 0.5;
        previous_close = close;
        bars.push(Bar {
            ts: START_TS + index as i64 * BAR_MS,
            open,
            high,
            low,
            close,
            volume: 1_000.0 + (index % 17) as f64 * 40.0,
        });
    }
    Series::from_closed("CUSTOM-EXAMPLE", Period::Min1, bars).expect("valid generated series")
}

struct ExampleHost {
    chart: Entity<KLineChartView>,
}

impl Render for ExampleHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}

fn main() {
    let series = build_series();
    application().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(WIDTH as f32), px(HEIGHT as f32)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("KLineGP · custom_indicator".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| {
                let chart = cx.new(|cx| {
                    KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
                });
                let indicator_id = chart.update(cx, |view, cx| {
                    // 注册表属于这个 View；重复定义若已存在则会返回错误。
                    view.register_indicator(Arc::new(HighLowChannelDef))
                        .expect("valid custom indicator definition");
                    view.create_registered_indicator(
                        PaneId(0),
                        CustomIndicatorKey::new(DEF_ID, [20.0]),
                        cx,
                    )
                    .expect("registered custom indicator creates")
                });
                println!(
                    "[custom_indicator] created {indicator_id:?}; click the 参数 chip in the legend to edit the window"
                );
                cx.new(|_cx| ExampleHost { chart })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
