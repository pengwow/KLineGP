#![cfg(feature = "gpui-test-support")]
//! Rust 自定义指标的 GPUI View 验收：注册、创建、图例、参数弹窗、轴绑定与每 View 隔离。

use std::collections::VecDeque;
use std::sync::Arc;

use gpui::{
    AppContext, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext,
    point, px,
};
use klinegp_core::indicator::{
    Indicator, IndicatorBuildError, IndicatorDefinition, IndicatorDefinitionError,
    IndicatorParamSpec, IndicatorParams, IndicatorSpec, IndicatorState, OutputColor, OutputDraw,
    OutputId, OutputSpec,
};
use klinegp_core::{
    Bar, CustomIndicatorKey, IndicatorId, LegendAction, LegendHit, PaneId, Period, PriceScaleMode,
    Prim, SceneBuilder, Series, Theme, YAxis, YAxisId, YAxisSide, build_legends,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const DEF_ID: &str = "acme.window-range";
const PANE: PaneId = PaneId(0);
const SECONDARY: YAxisId = YAxisId(1);
const STEP: i64 = 60_000;
const BASE_TS: i64 = 1_704_067_200_000;

const WINDOW_PARAMS: [IndicatorParamSpec; 1] = [IndicatorParamSpec::integer("周期", 3.0, 1.0, 8.0)];

fn window_outputs() -> Vec<OutputSpec> {
    vec![
        OutputSpec {
            id: OutputId(0),
            name: "RANGE".into(),
            draw: OutputDraw::Line,
            color: OutputColor::Palette(0),
        },
        OutputSpec {
            id: OutputId(1),
            name: "BIAS".into(),
            draw: OutputDraw::Histogram,
            color: OutputColor::Sign,
        },
        OutputSpec {
            id: OutputId(2),
            name: "MID".into(),
            draw: OutputDraw::Circle,
            color: OutputColor::Palette(1),
        },
    ]
}

struct WindowRange {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl WindowRange {
    fn new(period: usize) -> Self {
        assert!(period > 0);
        Self {
            period,
            outputs: window_outputs(),
        }
    }
}

struct WindowState {
    period: usize,
    closes: VecDeque<f64>,
}

impl Indicator for WindowRange {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(WindowState {
            period: self.period,
            closes: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for WindowState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.closes.push_back(bar.close);
        if self.closes.len() > self.period {
            self.closes.pop_front();
        }
        if self.closes.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for close in &self.closes {
            low = low.min(*close);
            high = high.max(*close);
        }
        let mid = (low + high) / 2.0;
        out[0] = high - low;
        out[1] = bar.close - mid;
        out[2] = mid;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            closes: self.closes.clone(),
        })
    }
}

struct WindowRangeDef {
    id: &'static str,
    name: &'static str,
}

impl WindowRangeDef {
    fn window() -> Self {
        Self {
            id: DEF_ID,
            name: "WINDOW",
        }
    }

    fn invalid_id() -> Self {
        Self {
            id: "bad id",
            name: "WINDOW",
        }
    }
}

impl IndicatorDefinition for WindowRangeDef {
    fn id(&self) -> &str {
        self.id
    }

    fn name(&self) -> &str {
        self.name
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &WINDOW_PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = params
            .as_slice()
            .first()
            .copied()
            .ok_or_else(|| IndicatorBuildError::invalid("missing period"))?;
        if !period.is_finite() || period.fract() != 0.0 || !(1.0..=8.0).contains(&period) {
            return Err(IndicatorBuildError::invalid("unsupported period"));
        }
        Ok(Box::new(WindowRange::new(period as usize)))
    }
}

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let close = 100.0 + (index % 17) as f64 * 0.45;
            Bar {
                ts: BASE_TS + index as i64 * STEP,
                open: close - 0.2,
                high: close + 0.6,
                low: close - 0.6,
                close,
                volume: 900.0 + (index % 11) as f64 * 70.0,
            }
        })
        .collect();
    Series::from_closed("P42-CUSTOM", Period::Min1, bars).expect("valid deterministic series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn read<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn legend_hits(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<LegendHit> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let solved = view
                .solved_layout()
                .expect("legend geometry needs a solved layout");
            let mut builder = SceneBuilder::new();
            build_legends(
                &mut builder,
                &solved,
                view.layout(),
                view.indicators(),
                view.theme(),
            )
        })
    })
}

fn screen_point(x: f64, y: f64) -> Point<Pixels> {
    point(px(x as f32), px(y as f32))
}

fn rect_center(rect: klinegp_core::Rect) -> Point<Pixels> {
    screen_point(
        rect.left() + rect.width / 2.0,
        rect.top() + rect.height / 2.0,
    )
}

fn click_point(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);
}

fn scene_texts(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<String> {
    read(cx, view, |view| {
        view.scene_for_tests()
            .expect("scene after draw")
            .prims
            .iter()
            .filter_map(|scene_prim| match &scene_prim.prim {
                Prim::Text { text, .. } => Some(text.to_string()),
                _ => None,
            })
            .collect()
    })
}

#[gpui::test]
fn registered_custom_indicator_creates_legend_edits_params_and_removes(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(64),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    assert_eq!(read(cx, &view, |view| view.indicators().len()), 0);
    view.update(cx, |view, _| {
        view.register_indicator(Arc::new(WindowRangeDef::window()))
    })
    .expect("valid custom definition");
    assert_eq!(read(cx, &view, |view| view.indicator_registry().len()), 1);

    let key = CustomIndicatorKey::new(DEF_ID, [3.0]);
    let id = view
        .update(cx, |view, cx| {
            view.create_registered_indicator(PANE, key.clone(), cx)
        })
        .expect("registered custom indicator creates");
    assert_eq!(id, IndicatorId(0), "first instance id in an empty view");
    draw(cx);

    let entry_ok = read(cx, &view, |view| {
        let entry = view.indicators().entry(id).expect("custom entry");
        let range = entry.values(0).expect("range output");
        entry.spec() == &IndicatorSpec::Custom(key.clone())
            && entry.builtin_key().is_none()
            && entry.display_name() == "WINDOW(3)"
            && entry.outputs().len() == 3
            && entry.outputs()[0].draw == OutputDraw::Line
            && entry.outputs()[1].draw == OutputDraw::Histogram
            && entry.outputs()[2].draw == OutputDraw::Circle
            && entry.is_visible(0)
            && entry.is_visible(1)
            && entry.is_visible(2)
            && entry.runtime().warmup() == 2
            && range.len() == 64
            && range[..2].iter().all(|value| value.is_nan())
            && range[2..].iter().all(|value| value.is_finite())
            && (0..3).all(|output| {
                entry
                    .values(output)
                    .is_some_and(|values| values.len() == 64)
            })
            && view.layout().panes.len() == 1
            && view.layout().panes[0].indicators == [id]
    });
    assert!(entry_ok, "custom runtime metadata, values and pane binding");
    let stats = read(cx, &view, |view| view.frame_stats());
    assert_eq!(stats.indicator_count, 1);
    assert!(stats.indicator_prims > 0);
    assert_eq!(stats.paint.skipped_total(), 0);
    let texts = scene_texts(cx, &view);
    assert!(
        texts.iter().any(|text| text == "WINDOW(3)"),
        "legend must show the custom display name: {texts:?}"
    );

    let hits = legend_hits(cx, &view);
    for output in 0..3 {
        assert!(
            hits.iter().any(|hit| {
                hit.action
                    == LegendAction::ToggleOutput {
                        indicator: id,
                        output,
                    }
            }),
            "missing legend toggle for output {output}"
        );
    }
    assert!(
        hits.iter()
            .any(|hit| hit.action == LegendAction::EditParams { indicator: id }),
        "custom numeric parameters expose the parameter legend entry"
    );
    let toggle_rect = hits
        .iter()
        .find(|hit| {
            hit.action
                == LegendAction::ToggleOutput {
                    indicator: id,
                    output: 1,
                }
        })
        .expect("histogram toggle hit")
        .rect;
    click_point(cx, rect_center(toggle_rect));
    assert_eq!(
        read(cx, &view, |view| {
            view.indicators()
                .entry(id)
                .expect("entry")
                .visible()
                .to_vec()
        }),
        vec![true, false, true]
    );

    let revision_before = read(cx, &view, |view| view.indicators().revision());
    assert!(view.update(cx, |view, cx| view.open_param_dialog(id, cx)));
    let dialog = read(cx, &view, |view| {
        let dialog = view.param_dialog().expect("custom dialog opens");
        (
            dialog.title(),
            dialog.labels().to_vec(),
            dialog.fields().to_vec(),
            dialog.active_field(),
            dialog.original_custom_key().cloned(),
            dialog.original_key().cloned(),
            dialog.kind(),
        )
    });
    assert_eq!(dialog.0, "指标参数 · WINDOW");
    assert_eq!(dialog.1, vec!["周期"]);
    assert_eq!(dialog.2, vec!["3".to_owned()]);
    assert_eq!(dialog.3, Some(0));
    assert_eq!(dialog.4, Some(key.clone()));
    assert!(dialog.5.is_none());
    assert!(dialog.6.is_none());
    draw(cx);
    cx.simulate_keystrokes("backspace");
    cx.simulate_input("5");
    cx.simulate_keystrokes("enter");
    assert!(read(cx, &view, |view| view.param_dialog().is_none()));

    let updated_key = CustomIndicatorKey::new(DEF_ID, [5.0]);
    let updated = read(cx, &view, |view| {
        let entry = view
            .indicators()
            .entry(id)
            .expect("same entry after update");
        let range = entry.values(0).expect("range output");
        (
            entry.spec().clone(),
            entry.display_name().to_owned(),
            entry.runtime().warmup(),
            entry.visible().to_vec(),
            range[..4].iter().all(|value| value.is_nan()),
            range[4..].iter().all(|value| value.is_finite()),
            view.indicators().revision(),
        )
    });
    assert_eq!(updated.0, IndicatorSpec::Custom(updated_key.clone()));
    assert_eq!(updated.1, "WINDOW(5)");
    assert_eq!(updated.2, 4);
    assert_eq!(
        updated.3,
        vec![true, false, true],
        "visibility survives param update"
    );
    assert!(updated.4);
    assert!(updated.5);
    assert!(updated.6 > revision_before);
    draw(cx);
    let texts = scene_texts(cx, &view);
    assert!(
        texts.iter().any(|text| text == "WINDOW(5)"),
        "legend updates to the new parameter display name: {texts:?}"
    );

    // 弹窗只解析数字；范围越界由注册表拒绝，弹窗保留现场并显示错误。
    assert!(view.update(cx, |view, cx| view.open_param_dialog(id, cx)));
    draw(cx);
    cx.simulate_keystrokes("backspace");
    cx.simulate_input("99");
    cx.simulate_keystrokes("enter");
    let error = read(cx, &view, |view| {
        let dialog = view
            .param_dialog()
            .expect("invalid confirm keeps dialog open");
        (
            dialog.fields().to_vec(),
            dialog.error().unwrap_or("").to_owned(),
            view.indicators().spec(id).cloned(),
        )
    });
    assert_eq!(error.0, vec!["99".to_owned()]);
    assert!(error.1.contains("out of range"), "error: {}", error.1);
    assert_eq!(error.2, Some(IndicatorSpec::Custom(updated_key.clone())));
    draw(cx);
    assert!(read(cx, &view, |view| view.param_dialog().is_some()));
    cx.simulate_keystrokes("escape");
    assert!(read(cx, &view, |view| view.param_dialog().is_none()));
    assert_eq!(
        read(cx, &view, |view| view.indicators().spec(id).cloned()),
        Some(IndicatorSpec::Custom(updated_key))
    );

    assert!(view.update(cx, |view, cx| view.remove_indicator(id, cx)));
    assert_eq!(read(cx, &view, |view| view.indicators().len()), 0);
    assert!(read(cx, &view, |view| view.layout().panes[0]
        .indicators
        .is_empty()));
    draw(cx);
    assert_eq!(
        read(cx, &view, |view| view.frame_stats().indicator_count),
        0
    );
}

#[gpui::test]
fn custom_registry_is_per_view_and_axis_parameter_errors_are_atomic(cx: &mut TestAppContext) {
    let series = make_series(48);
    let other = cx.update(|cx| {
        cx.new(|cx| {
            KLineChartView::new(
                series.clone(),
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        })
    });
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    draw(cx);
    assert!(other.read_with(cx, |view, _| view.indicator_registry().is_empty()));

    assert!(matches!(
        view.update(cx, |view, _| {
            view.register_indicator(Arc::new(WindowRangeDef::invalid_id()))
        }),
        Err(IndicatorDefinitionError::Invalid(message)) if message.contains("definition id")
    ));
    assert_eq!(read(cx, &view, |view| view.indicator_registry().len()), 0);
    view.update(cx, |view, _| {
        view.register_indicator(Arc::new(WindowRangeDef::window()))
    })
    .expect("valid registration");
    assert!(matches!(
        view.update(cx, |view, _| {
            view.register_indicator(Arc::new(WindowRangeDef::window()))
        }),
        Err(IndicatorDefinitionError::Duplicate(id)) if id.as_str() == DEF_ID
    ));
    assert_eq!(read(cx, &view, |view| view.indicator_registry().len()), 1);
    assert!(other.read_with(cx, |view, _| view.indicator_registry().is_empty()));

    let key = CustomIndicatorKey::new(DEF_ID, [3.0]);
    assert!(matches!(
        other.update(cx, |view, cx| {
            view.create_registered_indicator(PANE, key.clone(), cx)
        }),
        Err(IndicatorBuildError::UnknownDefinition(id)) if id.as_str() == DEF_ID
    ));
    assert_eq!(other.read_with(cx, |view, _| view.indicators().len()), 0);

    let revision_before = read(cx, &view, |view| view.indicators().revision());
    assert!(matches!(
        view.update(cx, |view, cx| {
            view.create_registered_indicator(PaneId(99), key.clone(), cx)
        }),
        Err(IndicatorBuildError::Invalid(message)) if message.contains("unknown pane")
    ));
    assert!(matches!(
        view.update(cx, |view, cx| {
            view.create_registered_indicator(
                PANE,
                CustomIndicatorKey::new(DEF_ID, [0.0]),
                cx,
            )
        }),
        Err(IndicatorBuildError::Invalid(message)) if message.contains("out of range")
    ));
    assert_eq!(read(cx, &view, |view| view.indicators().len()), 0);
    assert_eq!(
        read(cx, &view, |view| view.indicators().revision()),
        revision_before
    );
    assert!(read(cx, &view, |view| {
        view.layout().panes.len() == 1 && view.layout().panes[0].indicators.is_empty()
    }));

    let id = view
        .update(cx, |view, cx| {
            view.create_registered_indicator(PANE, key.clone(), cx)
        })
        .expect("failed creates must not consume the first indicator id");
    assert_eq!(id, IndicatorId(0));
    let revision = read(cx, &view, |view| view.indicators().revision());
    assert!(
        !view
            .update(cx, |view, cx| {
                view.set_registered_indicator_params(id, key.clone(), cx)
            })
            .expect("same parameters are a successful no-op")
    );
    assert_eq!(
        read(cx, &view, |view| view.indicators().revision()),
        revision
    );
    assert!(matches!(
        view.update(cx, |view, cx| {
            view.set_registered_indicator_params(
                id,
                CustomIndicatorKey::new(DEF_ID, [99.0]),
                cx,
            )
        }),
        Err(IndicatorBuildError::Invalid(message)) if message.contains("out of range")
    ));
    assert!(matches!(
        view.update(cx, |view, cx| {
            view.set_registered_indicator_params(
                id,
                CustomIndicatorKey::new("acme.other", [3.0]),
                cx,
            )
        }),
        Err(IndicatorBuildError::Invalid(message)) if message.contains("definition")
    ));
    assert!(
        matches!(
            view.update(cx, |view, cx| {
                view.set_registered_indicator_params(id, key.clone(), cx)
            }),
            Ok(false)
        ),
        "rejected updates were not applied"
    );
    assert!(matches!(
        view.update(cx, |view, cx| {
            view.set_registered_indicator_params(IndicatorId(999), key.clone(), cx)
        }),
        Err(IndicatorBuildError::Invalid(message)) if message.contains("unknown indicator")
    ));
    assert_eq!(
        read(cx, &view, |view| view.indicators().spec(id).cloned()),
        Some(IndicatorSpec::Custom(key.clone()))
    );

    assert!(view.update(cx, |view, cx| {
        view.add_y_axis(
            PANE,
            YAxis::new(SECONDARY, YAxisSide::Right, PriceScaleMode::Linear),
            cx,
        )
    }));
    let second = view
        .update(cx, |view, cx| {
            view.create_registered_indicator_on_axis(
                PANE,
                CustomIndicatorKey::new(DEF_ID, [2.0]),
                Some(SECONDARY),
                cx,
            )
        })
        .expect("custom indicator binds an existing secondary axis");
    let third = view
        .update(cx, |view, cx| {
            view.create_registered_indicator_on_axis(
                PANE,
                CustomIndicatorKey::new(DEF_ID, [4.0]),
                Some(YAxisId(999)),
                cx,
            )
        })
        .expect("unknown axis is normalized to the pane primary axis");
    assert_eq!(second, IndicatorId(1));
    assert_eq!(third, IndicatorId(2));
    assert_eq!(
        read(cx, &view, |view| {
            view.indicators().entry(id).map(|e| e.y_axis_id())
        }),
        Some(None)
    );
    assert_eq!(
        read(cx, &view, |view| {
            view.indicators().entry(second).map(|e| e.y_axis_id())
        }),
        Some(Some(SECONDARY))
    );
    assert_eq!(
        read(cx, &view, |view| {
            view.indicators().entry(third).map(|e| e.y_axis_id())
        }),
        Some(None)
    );

    assert!(view.update(cx, |view, cx| view.toggle_indicator_output(second, 0, cx)));
    assert!(
        view.update(cx, |view, cx| {
            view.set_registered_indicator_params(second, CustomIndicatorKey::new(DEF_ID, [6.0]), cx)
        })
        .expect("valid parameter update")
    );
    let retained = read(cx, &view, |view| {
        let entry = view.indicators().entry(second).expect("second entry");
        (
            entry.display_name().to_owned(),
            entry.y_axis_id(),
            entry.visible().to_vec(),
            entry.runtime().warmup(),
        )
    });
    assert_eq!(retained.0, "WINDOW(6)");
    assert_eq!(
        retained.1,
        Some(SECONDARY),
        "parameter update keeps axis binding"
    );
    assert_eq!(retained.2, vec![false, true, true]);
    assert_eq!(retained.3, 5);

    assert!(view.update(cx, |view, cx| view.remove_indicator(second, cx)));
    assert_eq!(
        read(cx, &view, |view| view.layout().panes[0].indicators.to_vec()),
        vec![id, third]
    );
    assert!(read(cx, &view, |view| view
        .indicators()
        .entry(second)
        .is_none()));
    assert!(other.read_with(cx, |view, _| view.indicators().is_empty()));
    draw(cx);
    assert_eq!(
        read(cx, &view, |view| view.frame_stats().indicator_count),
        2
    );
}
