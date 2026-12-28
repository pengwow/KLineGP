#![cfg(feature = "gpui-test-support")]
//! P48 无头 GPUI 测试：运行时窗格 API、高度比例、最大化与主图专属层。

use std::sync::Arc;

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::indicator::{
    Indicator, IndicatorBuildError, IndicatorDefinition, IndicatorParamSpec, IndicatorParams,
    IndicatorSpec, IndicatorState, OutputColor, OutputDraw, OutputId, OutputSpec,
};
use klinegp_core::{
    Bar, ChartLayout, ChartMarker, CustomIndicatorKey, DataPoint, DisplayOptions, IndicatorBinding,
    IndicatorId, IndicatorKey, Interaction, Layer, MarkerAnchor, MarkerDetail, MarkerId,
    MarkerSide, Overlay, OverlayId, OverlayKind, PaneId, PaneKind, Period, Prim, Scene, Series,
    SolvedLayout, SvgExportOptions, Theme, Viewport, YAxis, YAxisId, divider_at, solve_layout,
};
use klinegp_gpui::{ChartConfig, KLineChartView, PaneInsert};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;
const CUSTOM_ID: &str = "acme.pane-line";
const CUSTOM_PARAMS: [IndicatorParamSpec; 1] = [IndicatorParamSpec::integer("周期", 2.0, 1.0, 8.0)];

fn make_bars(count: usize) -> Vec<Bar> {
    let mut bars = Vec::with_capacity(count);
    for i in 0..count {
        let base = 100.0 + (i % 17) as f64 * 0.25;
        let open = base;
        let close = base + if i % 2 == 0 { 0.35 } else { -0.15 };
        let high = open.max(close) + 0.2;
        let low = open.min(close) - 0.2;
        bars.push(Bar {
            ts: BASE_TS + i as i64 * STEP_MS,
            open,
            high,
            low,
            close,
            volume: 1_000.0 + i as f64,
        });
    }
    bars
}

fn make_series(count: usize) -> Series {
    Series::from_closed("P48-GPUI", Period::Min1, make_bars(count))
        .expect("valid deterministic test series")
}

fn make_series_with_last_close(count: usize, last_close: f64) -> Series {
    let mut bars = make_bars(count);
    let last = bars.last_mut().expect("at least one bar");
    last.close = last_close;
    last.high = last.high.max(last_close);
    last.low = last.low.min(last_close);
    Series::from_closed("P48-GPUI", Period::Min1, bars).expect("valid deterministic test series")
}

fn open_view(
    cx: &mut TestAppContext,
    series: Series,
    config: ChartConfig,
) -> (Entity<KLineChartView>, &mut VisualTestContext) {
    cx.add_window_view(|_window, cx| KLineChartView::new(series, config, Theme::dark(), cx))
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

fn solved_layout(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> SolvedLayout {
    read(cx, view, |view| {
        view.solved_layout()
            .expect("a draw must have cached a solved layout")
    })
}

fn layout_snapshot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> ChartLayout {
    read(cx, view, |view| view.layout().clone())
}

fn viewport_snapshot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Viewport {
    read(cx, view, |view| view.viewport())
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

fn hover_point(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
}

fn start_divider_drag(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) {
    let solved = solved_layout(cx, view);
    let x = solved.panes[0].plot.left() + solved.panes[0].plot.width * 0.5;
    let boundary_y = (solved.panes[0].outer.bottom() + solved.panes[1].outer.top()) / 2.0;
    assert_eq!(
        divider_at(&solved, klinegp_core::Point { x, y: boundary_y }),
        Some(0)
    );
    let start = screen_point(x, boundary_y);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(
        read(cx, view, |view| view.resizing_divider()),
        Some(0),
        "divider drag must be active"
    );
}

// ---- 最小自定义指标定义（单输出，带一个整数参数） ----

struct PaneLine {
    outputs: Vec<OutputSpec>,
}

struct PaneLineState;

impl Indicator for PaneLine {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        0
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(PaneLineState)
    }
}

impl IndicatorState for PaneLineState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        out[0] = bar.close;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(PaneLineState)
    }
}

struct PaneLineDef;

impl IndicatorDefinition for PaneLineDef {
    fn id(&self) -> &str {
        CUSTOM_ID
    }

    fn name(&self) -> &str {
        "PANE LINE"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &CUSTOM_PARAMS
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
        Ok(Box::new(PaneLine {
            outputs: vec![OutputSpec {
                id: OutputId(0),
                name: "LINE".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            }],
        }))
    }
}

fn register_custom(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) {
    view.update(cx, |view, _| view.register_indicator(Arc::new(PaneLineDef)))
        .expect("valid custom definition");
}

// ---- 快照辅助 ----

#[derive(Clone, Debug, PartialEq)]
struct IndicatorSnapshot {
    entries: Vec<(IndicatorId, PaneId, IndicatorSpec, Option<YAxisId>)>,
    revision: u64,
}

fn indicator_snapshot(view: &KLineChartView) -> IndicatorSnapshot {
    IndicatorSnapshot {
        entries: view
            .indicators()
            .entries()
            .iter()
            .map(|entry| {
                (
                    entry.id(),
                    entry.pane(),
                    entry.spec().clone(),
                    entry.y_axis_id(),
                )
            })
            .collect(),
        revision: view.indicators().revision(),
    }
}

#[derive(Clone, Debug, PartialEq)]
struct DialogSnapshot {
    indicator: IndicatorId,
    fields: Vec<String>,
    active: Option<usize>,
    error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct ViewSnapshot {
    layout: ChartLayout,
    indicators: IndicatorSnapshot,
    solved: Option<SolvedLayout>,
    selected: Option<OverlayId>,
    viewport: Viewport,
    dialog: Option<DialogSnapshot>,
    convert_ok: bool,
}

fn view_snapshot(view: &KLineChartView) -> ViewSnapshot {
    ViewSnapshot {
        layout: view.layout().clone(),
        indicators: indicator_snapshot(view),
        solved: view.solved_layout(),
        selected: view.selected_overlay(),
        viewport: view.viewport(),
        dialog: view.param_dialog().map(|dialog| DialogSnapshot {
            indicator: dialog.indicator(),
            fields: dialog.fields().to_vec(),
            active: dialog.active_field(),
            error: dialog.error().map(str::to_string),
        }),
        convert_ok: view.convert_to_pixel(PaneId(0), 0.0, 100.0).is_some(),
    }
}

#[derive(Clone, Debug, PartialEq)]
struct MaximizeSnapshot {
    layout: ChartLayout,
    maximized: Option<PaneId>,
    solved: Option<SolvedLayout>,
    crosshair: Option<klinegp_core::CrosshairState>,
    interaction: Interaction,
    overlays: Vec<Overlay>,
    viewport: Viewport,
}

fn maximize_snapshot(view: &KLineChartView) -> MaximizeSnapshot {
    MaximizeSnapshot {
        layout: view.layout().clone(),
        maximized: view.maximized_pane(),
        solved: view.solved_layout(),
        crosshair: view.state().crosshair(),
        interaction: view.interaction(),
        overlays: view.overlays().to_vec(),
        viewport: view.viewport(),
    }
}

fn marker_label_pos(scene: &Scene, label: &str) -> Option<(f64, f64)> {
    scene
        .prims
        .iter()
        .find_map(|item| match (&item.prim, item.layer) {
            (Prim::Text { text, pos, .. }, Layer::Marker) if text.as_str() == label => {
                Some((pos.x, pos.y))
            }
            _ => None,
        })
}

fn overlay_count(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> usize {
    read(cx, view, |view| view.overlays().len())
}

#[gpui::test]
fn create_indicator_pane_inserts_after_and_end_with_defaults_and_sync(cx: &mut TestAppContext) {
    let series = make_series(120);
    let (view, cx) = open_view(cx, series.clone(), ChartConfig::single_pane());
    draw(cx);

    let overlay_id = view.update(cx, |view, cx| {
        let id = view
            .create_overlay(
                OverlayKind::HorizontalLine,
                [DataPoint {
                    time_ms: BASE_TS as f64 + 10.0 * STEP_MS as f64,
                    price: 100.0,
                }],
                cx,
            )
            .expect("valid overlay");
        assert!(view.select_overlay(id, cx));
        id
    });
    draw(cx);
    let plot = solved_layout(cx, &view).panes[0].plot;
    hover_point(cx, rect_center(plot));
    assert!(read(cx, &view, |view| view.state().crosshair().is_some()));
    let viewport_before = viewport_snapshot(cx, &view);
    let selection_before = read(cx, &view, |view| view.selected_overlay());
    let tool_before = read(cx, &view, |view| view.active_overlay_tool());
    let crosshair_before = read(cx, &view, |view| view.state().crosshair());
    assert_eq!(selection_before, Some(overlay_id));
    assert_eq!(tool_before, None);
    assert!(crosshair_before.is_some());

    let created = view.update(cx, |view, cx| {
        view.create_indicator_pane(IndicatorKey::ma(5), PaneInsert::After(PaneId(0)), cx)
    });
    assert_eq!(created, Some((PaneId(1), IndicatorId(0))));
    let layout = layout_snapshot(cx, &view);
    assert_eq!(
        layout.panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        vec![PaneId(0), PaneId(1)]
    );
    let pane = &layout.panes[1];
    assert_eq!(pane.kind, PaneKind::Indicator(IndicatorId(0)));
    assert_eq!(pane.height_ratio, 0.16);
    assert_eq!(pane.y_axes, vec![YAxis::right_linear()]);
    assert_eq!(pane.indicators, vec![IndicatorId(0)]);
    assert_eq!(
        layout.panes[0].height_ratio, 1.0,
        "existing ratio untouched"
    );
    let (entry_ok, values_len, kwargs_ok) = read(cx, &view, |view| {
        let entry = view.indicators().entry(IndicatorId(0)).expect("new entry");
        let values = entry.values(0).expect("MA output");
        (
            entry.pane() == PaneId(1) && entry.builtin_key() == Some(&IndicatorKey::ma(5)),
            values.len(),
            entry.is_visible(0) && values.iter().any(|value| value.is_finite()),
        )
    });
    assert!(entry_ok);
    assert_eq!(values_len, series.len());
    assert!(kwargs_ok, "output visible and finite");
    assert_eq!(viewport_snapshot(cx, &view), viewport_before);
    assert_eq!(
        read(cx, &view, |view| view.selected_overlay()),
        selection_before
    );
    assert_eq!(
        read(cx, &view, |view| view.active_overlay_tool()),
        tool_before
    );
    assert_eq!(
        read(cx, &view, |view| view.state().crosshair()),
        crosshair_before
    );

    // 活动工具与十字光标同时存在时创建第二个窗格也不得改变它们。
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::Rect), cx)
    }));
    draw(cx);
    let plot = solved_layout(cx, &view).panes[0].plot;
    hover_point(cx, rect_center(plot));
    assert_eq!(read(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(
        read(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::Rect)
    );
    assert!(read(cx, &view, |view| view.state().crosshair().is_some()));
    let viewport_before = viewport_snapshot(cx, &view);
    let selection_before = read(cx, &view, |view| view.selected_overlay());
    let tool_before = read(cx, &view, |view| view.active_overlay_tool());
    let crosshair_before = read(cx, &view, |view| view.state().crosshair());

    let created = view.update(cx, |view, cx| {
        view.create_indicator_pane(IndicatorKey::rsi(&[6, 12, 24]), PaneInsert::End, cx)
    });
    assert_eq!(created, Some((PaneId(2), IndicatorId(1))));
    let layout = layout_snapshot(cx, &view);
    assert_eq!(
        layout.panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        vec![PaneId(0), PaneId(1), PaneId(2)]
    );
    let pane = &layout.panes[2];
    assert_eq!(pane.kind, PaneKind::Indicator(IndicatorId(1)));
    assert_eq!(pane.height_ratio, 0.16);
    assert_eq!(pane.y_axes, vec![YAxis::right_linear()]);
    assert_eq!(pane.indicators, vec![IndicatorId(1)]);
    assert_eq!(viewport_snapshot(cx, &view), viewport_before);
    assert_eq!(
        read(cx, &view, |view| view.selected_overlay()),
        selection_before
    );
    assert_eq!(
        read(cx, &view, |view| view.active_overlay_tool()),
        tool_before
    );
    assert_eq!(
        read(cx, &view, |view| view.state().crosshair()),
        crosshair_before
    );
}

#[gpui::test]
fn create_registered_indicator_pane_inserts_custom_runtime_and_syncs(cx: &mut TestAppContext) {
    let series = make_series(100);
    let (view, cx) = open_view(cx, series.clone(), ChartConfig::single_pane());
    register_custom(cx, &view);
    draw(cx);

    let key = CustomIndicatorKey::new(CUSTOM_ID, [3.0]);
    let created = view.update(cx, |view, cx| {
        view.create_registered_indicator_pane(key.clone(), PaneInsert::After(PaneId(0)), cx)
    });
    assert_eq!(created, Ok((PaneId(1), IndicatorId(0))));
    let layout = layout_snapshot(cx, &view);
    assert_eq!(
        layout.panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        vec![PaneId(0), PaneId(1)]
    );
    let pane = &layout.panes[1];
    assert_eq!(pane.kind, PaneKind::Indicator(IndicatorId(0)));
    assert_eq!(pane.height_ratio, 0.16);
    assert_eq!(pane.y_axes, vec![YAxis::right_linear()]);
    assert_eq!(pane.indicators, vec![IndicatorId(0)]);
    let (spec_ok, values_ok) = read(cx, &view, |view| {
        let entry = view
            .indicators()
            .entry(IndicatorId(0))
            .expect("custom entry");
        (
            entry.spec() == &IndicatorSpec::Custom(key.clone()) && entry.pane() == PaneId(1),
            entry
                .values(0)
                .is_some_and(|values| values.len() == series.len()),
        )
    });
    assert!(spec_ok, "entry spec is the custom key");
    assert!(values_ok, "custom output synced with series");

    let removed = view.update(cx, |view, cx| view.remove_pane(PaneId(1), cx));
    assert!(removed);
    let layout = layout_snapshot(cx, &view);
    assert_eq!(
        layout.panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        vec![PaneId(0)]
    );
    assert!(read(cx, &view, |view| view
        .indicators()
        .entry(IndicatorId(0))
        .is_none()));
    assert!(read(cx, &view, |view| view
        .indicators()
        .entries()
        .is_empty()));
}

#[gpui::test]
fn create_indicator_panes_are_atomic_for_bad_keys_placements_and_custom_build_errors(
    cx: &mut TestAppContext,
) {
    let series = make_series(80);
    let (view, cx) = open_view(cx, series, ChartConfig::default());
    register_custom(cx, &view);
    draw(cx);
    assert!(view.update(cx, |view, cx| view.open_param_dialog(IndicatorId(3), cx)));
    draw(cx);
    let baseline = read(cx, &view, view_snapshot);
    assert!(baseline.dialog.is_some(), "dialog is part of the baseline");
    assert!(baseline.convert_ok, "scene cache is usable in the baseline");

    // 内置无效参数 key
    let result = view.update(cx, |view, cx| {
        view.create_indicator_pane(IndicatorKey::ma(0), PaneInsert::End, cx)
    });
    assert_eq!(result, None);
    assert_eq!(read(cx, &view, view_snapshot), baseline);

    // 未知 After 目标
    let result = view.update(cx, |view, cx| {
        view.create_indicator_pane(IndicatorKey::ma(5), PaneInsert::After(PaneId(999)), cx)
    });
    assert_eq!(result, None);
    assert_eq!(read(cx, &view, view_snapshot), baseline);

    // 自定义未注册定义：保留真实 registry 构建错误
    let unknown_key = CustomIndicatorKey::new("acme.unregistered", [3.0]);
    let (result, expected) = view.update(cx, |view, cx| {
        let expected = view
            .indicator_registry()
            .build(&unknown_key)
            .err()
            .expect("unregistered definition must fail");
        let result =
            view.create_registered_indicator_pane(unknown_key.clone(), PaneInsert::End, cx);
        (result, expected)
    });
    assert_eq!(result, Err(expected));
    assert_eq!(read(cx, &view, view_snapshot), baseline);

    // 自定义合法定义但非法参数：保留真实 registry 构建错误
    let bad_key = CustomIndicatorKey::new(CUSTOM_ID, [99.0]);
    let (result, expected) = view.update(cx, |view, cx| {
        let expected = view
            .indicator_registry()
            .build(&bad_key)
            .err()
            .expect("invalid params must fail");
        let result = view.create_registered_indicator_pane(bad_key.clone(), PaneInsert::End, cx);
        (result, expected)
    });
    assert_eq!(result, Err(expected));
    assert_eq!(read(cx, &view, view_snapshot), baseline);
}

#[gpui::test]
fn pane_and_indicator_id_exhaustion_fail_without_partial_state(cx: &mut TestAppContext) {
    // pane id 耗尽：布局中存在 PaneId(u32::MAX)
    let mut exhausted_layout = ChartLayout::single_main();
    exhausted_layout.panes.push(klinegp_core::Pane {
        id: PaneId(u32::MAX),
        kind: PaneKind::Volume,
        height_ratio: 0.16,
        y_axes: vec![YAxis::right_linear()],
        indicators: Vec::new(),
    });
    let config = ChartConfig {
        layout: exhausted_layout,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = open_view(cx, make_series(60), config);
    draw(cx);
    let baseline = read(cx, &view, view_snapshot);
    let result = view.update(cx, |view, cx| {
        view.create_indicator_pane(IndicatorKey::ma(5), PaneInsert::End, cx)
    });
    assert_eq!(result, None);
    assert_eq!(read(cx, &view, view_snapshot), baseline);

    // indicator id 耗尽：已有的最大 IndicatorId 为 u32::MAX
    let binding = IndicatorBinding {
        id: IndicatorId(u32::MAX),
        pane: PaneId(0),
        key: IndicatorKey::ma(5),
        y_axis_id: None,
    };
    let config = ChartConfig {
        indicators: vec![binding],
        ..ChartConfig::single_pane()
    };
    let (view, cx) = open_view(cx, make_series(60), config);
    register_custom(cx, &view);
    draw(cx);
    let baseline = read(cx, &view, view_snapshot);
    let result = view.update(cx, |view, cx| {
        view.create_indicator_pane(IndicatorKey::ma(5), PaneInsert::End, cx)
    });
    assert_eq!(result, None);
    assert_eq!(read(cx, &view, view_snapshot), baseline);
    let result = view.update(cx, |view, cx| {
        view.create_registered_indicator_pane(
            CustomIndicatorKey::new(CUSTOM_ID, [3.0]),
            PaneInsert::End,
            cx,
        )
    });
    let error = result.expect_err("indicator id exhaustion fails for registered pane");
    assert!(
        matches!(&error, IndicatorBuildError::Invalid(message) if message.contains("cannot create indicator pane")),
        "unexpected error: {error:?}"
    );
    assert_eq!(read(cx, &view, view_snapshot), baseline);
}

#[gpui::test]
fn pane_ids_are_stable_after_removal_and_volume_is_removable(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, make_series(80), ChartConfig::default());
    draw(cx);

    let first = view.update(cx, |view, cx| {
        view.create_indicator_pane(IndicatorKey::ma(5), PaneInsert::End, cx)
    });
    assert!(first.is_some());
    assert_eq!(first.expect("created").0, PaneId(4));
    let second = view.update(cx, |view, cx| {
        view.create_indicator_pane(IndicatorKey::ma(10), PaneInsert::End, cx)
    });
    assert_eq!(second.expect("created").0, PaneId(5));

    assert!(view.update(cx, |view, cx| view.remove_pane(PaneId(4), cx)));
    let layout = layout_snapshot(cx, &view);
    assert_eq!(
        layout.panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        vec![PaneId(0), PaneId(1), PaneId(2), PaneId(3), PaneId(5)]
    );
    assert!(read(cx, &view, |view| {
        view.indicators()
            .entries()
            .iter()
            .all(|entry| entry.pane() != PaneId(4))
    }));

    let third = view.update(cx, |view, cx| {
        view.create_indicator_pane(IndicatorKey::ma(15), PaneInsert::After(PaneId(5)), cx)
    });
    assert_eq!(third.expect("created").0, PaneId(6));
    let layout = layout_snapshot(cx, &view);
    assert_eq!(
        layout.panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        vec![
            PaneId(0),
            PaneId(1),
            PaneId(2),
            PaneId(3),
            PaneId(5),
            PaneId(6)
        ]
    );

    // Volume 窗格可删除，同时清理其 VOL 指标。
    assert!(view.update(cx, |view, cx| view.remove_pane(PaneId(1), cx)));
    let layout = layout_snapshot(cx, &view);
    assert_eq!(
        layout.panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        vec![PaneId(0), PaneId(2), PaneId(3), PaneId(5), PaneId(6)]
    );
    assert!(read(cx, &view, |view| {
        view.indicators().entry(IndicatorId(2)).is_none()
            && view.indicators().builtin_key(IndicatorId(2)).is_none()
    }));
    assert!(
        layout
            .panes
            .iter()
            .all(|pane| !pane.indicators.contains(&IndicatorId(2)))
    );

    // 主图与未知 pane 均被拒绝且零副作用。
    let before = read(cx, &view, view_snapshot);
    assert!(!view.update(cx, |view, cx| view.remove_pane(PaneId(0), cx)));
    assert_eq!(read(cx, &view, view_snapshot), before);
    assert!(!view.update(cx, |view, cx| view.remove_pane(PaneId(999), cx)));
    assert_eq!(read(cx, &view, view_snapshot), before);
}

#[gpui::test]
fn remove_pane_cleans_indicators_dialog_crosshair_and_divider(cx: &mut TestAppContext) {
    // 1) 参数弹窗与指标集合清理
    let (view, cx) = open_view(cx, make_series(100), ChartConfig::default());
    draw(cx);
    assert!(view.update(cx, |view, cx| view.open_param_dialog(IndicatorId(3), cx)));
    draw(cx);
    assert!(read(cx, &view, |view| view.param_dialog().is_some()));
    assert!(view.update(cx, |view, cx| view.remove_pane(PaneId(2), cx)));
    assert!(read(cx, &view, |view| view.param_dialog().is_none()));
    assert_eq!(
        read(cx, &view, |view| view.interaction()),
        Interaction::Idle
    );
    assert_eq!(read(cx, &view, |view| view.state().crosshair()), None);
    assert!(read(cx, &view, |view| view
        .indicators()
        .entry(IndicatorId(3))
        .is_none()));
    let layout = layout_snapshot(cx, &view);
    assert_eq!(
        layout.panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        vec![PaneId(0), PaneId(1), PaneId(3)]
    );
    assert_eq!(layout.panes[1].kind, PaneKind::Volume);
    assert_eq!(layout.panes[2].kind, PaneKind::Indicator(IndicatorId(4)));

    // 2) 十字光标与交互清理（无弹窗）
    let (view, cx) = open_view(cx, make_series(100), ChartConfig::default());
    draw(cx);
    let plot = solved_layout(cx, &view).panes[0].plot;
    hover_point(cx, rect_center(plot));
    assert!(read(cx, &view, |view| view.state().crosshair().is_some()));
    assert!(view.update(cx, |view, cx| view.remove_pane(PaneId(2), cx)));
    assert_eq!(read(cx, &view, |view| view.state().crosshair()), None);
    assert_eq!(
        read(cx, &view, |view| view.interaction()),
        Interaction::Idle
    );
    assert!(read(cx, &view, |view| view
        .indicators()
        .entry(IndicatorId(3))
        .is_none()));

    // 3) 分隔条拖动清理
    let (view, cx) = open_view(cx, make_series(100), ChartConfig::default());
    draw(cx);
    start_divider_drag(cx, &view);
    assert!(view.update(cx, |view, cx| view.remove_pane(PaneId(2), cx)));
    assert_eq!(read(cx, &view, |view| view.resizing_divider()), None);

    // 4) 绘图草稿清理
    let (view, cx) = open_view(cx, make_series(100), ChartConfig::default());
    draw(cx);
    let plot = solved_layout(cx, &view).panes[0].plot;
    let point = (
        plot.left() + plot.width * 0.25,
        plot.top() + plot.height * 0.3,
    );
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::TrendLine), cx)
    }));
    draw(cx);
    let at = screen_point(point.0, point.1);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(overlay_count(cx, &view), 1);
    assert!(read(cx, &view, |view| view.selected_overlay().is_some()));
    assert!(matches!(
        read(cx, &view, |view| view.interaction()),
        Interaction::DrawingOverlay { .. }
    ));
    assert!(view.update(cx, |view, cx| view.remove_pane(PaneId(2), cx)));
    assert_eq!(overlay_count(cx, &view), 0);
    assert_eq!(read(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(
        read(cx, &view, |view| view.interaction()),
        Interaction::Idle
    );
    assert_eq!(read(cx, &view, |view| view.state().crosshair()), None);
}

#[gpui::test]
fn removing_maximized_pane_or_last_indicator_restores_full_layout(cx: &mut TestAppContext) {
    // 1) remove_pane 删除最大化窗格：恢复最大化并刷新完整布局
    let (view, cx) = open_view(cx, make_series(100), ChartConfig::default());
    draw(cx);
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(2)), cx)));
    assert!(view.update(cx, |view, cx| view.remove_pane(PaneId(2), cx)));
    assert_eq!(read(cx, &view, |view| view.maximized_pane()), None);
    let layout = layout_snapshot(cx, &view);
    assert_eq!(
        layout.panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        vec![PaneId(0), PaneId(1), PaneId(3)]
    );
    let solved = solved_layout(cx, &view);
    assert_eq!(
        solved
            .panes
            .iter()
            .map(|pane| pane.pane_id)
            .collect::<Vec<_>>(),
        vec![PaneId(0), PaneId(1), PaneId(3)]
    );
    draw(cx);
    assert!(read(cx, &view, |view| {
        view.convert_to_pixel(PaneId(0), 0.0, 100.0).is_some()
            && view.visible_range(PaneId(0)).is_some()
    }));

    // 2) remove_indicator 自动删除最大化窗格
    let (view, cx) = open_view(cx, make_series(100), ChartConfig::default());
    draw(cx);
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(2)), cx)));
    assert!(view.update(cx, |view, cx| view.remove_indicator(IndicatorId(3), cx)));
    assert_eq!(read(cx, &view, |view| view.maximized_pane()), None);
    let layout = layout_snapshot(cx, &view);
    assert_eq!(
        layout.panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        vec![PaneId(0), PaneId(1), PaneId(3)]
    );
    let solved = solved_layout(cx, &view);
    assert_eq!(solved.panes.len(), 3);
    assert_eq!(solved.panes[0].pane_id, PaneId(0));
    draw(cx);
    assert!(read(cx, &view, |view| {
        view.convert_to_pixel(PaneId(0), 0.0, 100.0).is_some()
    }));

    // 3) remove_pane 删除非最大化窗格：保持最大化目标
    let (view, cx) = open_view(cx, make_series(100), ChartConfig::default());
    draw(cx);
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(2)), cx)));
    assert!(view.update(cx, |view, cx| view.remove_pane(PaneId(3), cx)));
    assert_eq!(
        read(cx, &view, |view| view.maximized_pane()),
        Some(PaneId(2))
    );
    let solved = solved_layout(cx, &view);
    assert_eq!(solved.panes.len(), 1);
    assert_eq!(solved.panes[0].pane_id, PaneId(2));

    // 4) remove_indicator 自动删除非最大化窗格：保持最大化目标
    let (view, cx) = open_view(cx, make_series(100), ChartConfig::default());
    draw(cx);
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(2)), cx)));
    assert!(view.update(cx, |view, cx| view.remove_indicator(IndicatorId(4), cx)));
    assert_eq!(
        read(cx, &view, |view| view.maximized_pane()),
        Some(PaneId(2))
    );
    let solved = solved_layout(cx, &view);
    assert_eq!(solved.panes.len(), 1);
    assert_eq!(solved.panes[0].pane_id, PaneId(2));
    let layout = layout_snapshot(cx, &view);
    assert_eq!(
        layout.panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        vec![PaneId(0), PaneId(1), PaneId(2)]
    );
}

#[gpui::test]
fn maximize_uses_one_pane_temporary_layout_and_hides_panes_from_queries(cx: &mut TestAppContext) {
    let series = make_series(120);
    let (view, cx) = open_view(cx, series.clone(), ChartConfig::default());
    draw(cx);
    let layout_before = layout_snapshot(cx, &view);
    let series_revision = read(cx, &view, |view| view.series().revision());
    let indicator_revision = read(cx, &view, |view| view.indicators().revision());
    let viewport_before = viewport_snapshot(cx, &view);

    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(2)), cx)));
    assert_eq!(
        read(cx, &view, |view| view.maximized_pane()),
        Some(PaneId(2))
    );
    assert_eq!(
        layout_snapshot(cx, &view),
        layout_before,
        "full layout untouched"
    );
    draw(cx);
    let solved = solved_layout(cx, &view);
    assert_eq!(solved.panes.len(), 1);
    assert_eq!(solved.panes[0].pane_id, PaneId(2));
    let target_pane = layout_before
        .panes
        .iter()
        .find(|pane| pane.id == PaneId(2))
        .cloned()
        .expect("pane 2 config");
    let mut temp_layout = layout_before.clone();
    temp_layout.panes = vec![target_pane.clone()];
    let expected = solve_layout(&temp_layout, solved.available);
    assert_eq!(
        solved, expected,
        "solved geometry comes from one-pane temporary layout"
    );
    assert_eq!(solved.x_axis.top(), solved.panes[0].outer.bottom());
    assert_eq!(solved.x_axis, expected.x_axis);

    for hidden in [PaneId(0), PaneId(1), PaneId(3)] {
        assert_eq!(read(cx, &view, |view| view.visible_range(hidden)), None);
        assert_eq!(
            read(cx, &view, |view| view.convert_to_pixel(hidden, 0.0, 100.0)),
            None
        );
        assert_eq!(
            read(cx, &view, |view| view.convert_from_pixel(
                hidden,
                klinegp_core::Point { x: 120.0, y: 120.0 }
            )),
            None
        );
        assert_eq!(
            read(cx, &view, |view| view.convert_to_pixel_on_axis(
                hidden,
                YAxisId::PRIMARY,
                0.0,
                100.0
            )),
            None
        );
        assert_eq!(
            read(cx, &view, |view| view.convert_from_pixel_on_axis(
                hidden,
                YAxisId::PRIMARY,
                klinegp_core::Point { x: 120.0, y: 120.0 }
            )),
            None
        );
        assert!(read(cx, &view, |view| view.y_axis_layouts(hidden)).is_none());
        assert!(read(cx, &view, |view| view.axis_scales(hidden).is_none()));
        assert!(read(cx, &view, |view| view.price_scale(hidden)).is_none());
    }

    // 目标 pane 的查询与轴几何正确
    let target_range = read(cx, &view, |view| view.visible_range(PaneId(2)));
    assert!(target_range.is_some());
    assert!(
        read(cx, &view, |view| view.convert_to_pixel(
            PaneId(2),
            0.0,
            100.0
        ))
        .is_some()
    );
    assert!(
        read(cx, &view, |view| view.convert_from_pixel(
            PaneId(2),
            klinegp_core::Point { x: 120.0, y: 120.0 }
        ))
        .is_some()
    );
    assert!(
        read(cx, &view, |view| view.convert_to_pixel_on_axis(
            PaneId(2),
            YAxisId::PRIMARY,
            0.0,
            100.0
        ))
        .is_some()
    );
    assert!(
        read(cx, &view, |view| view.convert_from_pixel_on_axis(
            PaneId(2),
            YAxisId::PRIMARY,
            klinegp_core::Point { x: 120.0, y: 120.0 }
        ))
        .is_some()
    );
    let axis_layout =
        read(cx, &view, |view| view.y_axis_layouts(PaneId(2))).expect("target y axis layout");
    assert_eq!(axis_layout.pane_id, PaneId(2));
    assert_eq!(axis_layout.axes.len(), 1);
    let primary = axis_layout.primary_axis().expect("primary axis");
    assert_eq!(primary.axis_id, YAxisId::PRIMARY);
    assert_eq!(primary.rect, solved.panes[0].price_axis);
    assert!(read(cx, &view, |view| view
        .axis_scales(PaneId(2))
        .is_some()));
    assert!(read(cx, &view, |view| view
        .price_scale(PaneId(2))
        .is_some()));

    // 数据、指标与视口未变
    assert_eq!(read(cx, &view, |view| view.series().len()), series.len());
    assert_eq!(
        read(cx, &view, |view| view.series().revision()),
        series_revision
    );
    assert_eq!(
        read(cx, &view, |view| view.indicators().revision()),
        indicator_revision
    );
    assert_eq!(viewport_snapshot(cx, &view), viewport_before);
    assert_eq!(layout_snapshot(cx, &view), layout_before);
}

#[gpui::test]
fn maximize_restore_resets_transients_and_rebuilds_input(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, make_series(120), ChartConfig::default());
    draw(cx);
    let overlay_id = view.update(cx, |view, cx| {
        let id = view
            .create_overlay(
                OverlayKind::HorizontalLine,
                [DataPoint {
                    time_ms: BASE_TS as f64 + 10.0 * STEP_MS as f64,
                    price: 100.0,
                }],
                cx,
            )
            .expect("valid overlay");
        assert!(view.select_overlay(id, cx));
        id
    });
    draw(cx);
    let solved = solved_layout(cx, &view);
    let main_plot = solved.panes[0].plot;
    hover_point(cx, rect_center(main_plot));
    assert!(read(cx, &view, |view| view.state().crosshair().is_some()));
    start_divider_drag(cx, &view);

    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(1)), cx)));
    assert_eq!(read(cx, &view, |view| view.state().crosshair()), None);
    assert_eq!(
        read(cx, &view, |view| view.interaction()),
        Interaction::Idle
    );
    assert_eq!(read(cx, &view, |view| view.resizing_divider()), None);
    assert_eq!(
        read(cx, &view, |view| view.selected_overlay()),
        Some(overlay_id)
    );
    draw(cx);
    let maximized_solved = solved_layout(cx, &view);
    assert_eq!(maximized_solved.panes.len(), 1);
    assert_eq!(maximized_solved.panes[0].pane_id, PaneId(1));
    let target_plot = maximized_solved.panes[0].plot;
    hover_point(cx, rect_center(target_plot));
    let crosshair = read(cx, &view, |view| view.state().crosshair())
        .expect("hovering maximized pane sets crosshair");
    assert!(
        crosshair.y >= target_plot.top() - 1e-9 && crosshair.y <= target_plot.bottom() + 1e-9,
        "crosshair y {} not in target plot {:?}",
        crosshair.y,
        target_plot
    );

    assert!(view.update(cx, |view, cx| view.set_pane_maximized(None, cx)));
    assert_eq!(read(cx, &view, |view| view.state().crosshair()), None);
    assert_eq!(
        read(cx, &view, |view| view.interaction()),
        Interaction::Idle
    );
    assert_eq!(
        read(cx, &view, |view| view.selected_overlay()),
        Some(overlay_id)
    );
    draw(cx);
    let full_solved = solved_layout(cx, &view);
    assert_eq!(full_solved.panes.len(), 4);
    let main_plot = full_solved.panes[0].plot;
    hover_point(cx, rect_center(main_plot));
    let crosshair = read(cx, &view, |view| view.state().crosshair())
        .expect("hovering main plot after restore sets crosshair");
    assert!(
        crosshair.y >= main_plot.top() - 1e-9 && crosshair.y <= main_plot.bottom() + 1e-9,
        "crosshair y {} not in main plot {:?}",
        crosshair.y,
        main_plot
    );

    // 恢复后同值 / 未知 / 未最大化 None 均为零副作用失败
    assert!(!view.update(cx, |view, cx| view.set_pane_maximized(None, cx)));
    let before = read(cx, &view, maximize_snapshot);
    assert!(!view.update(cx, |view, cx| view.set_pane_maximized(None, cx)));
    assert_eq!(read(cx, &view, maximize_snapshot), before);
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(1)), cx)));
    let before = read(cx, &view, maximize_snapshot);
    assert!(!view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(1)), cx)));
    assert_eq!(read(cx, &view, maximize_snapshot), before);
    assert!(!view.update(cx, |view, cx| {
        view.set_pane_maximized(Some(PaneId(999)), cx)
    }));
    assert_eq!(read(cx, &view, maximize_snapshot), before);

    // 最大化目标可直接切换
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(3)), cx)));
    assert_eq!(
        read(cx, &view, |view| view.maximized_pane()),
        Some(PaneId(3))
    );
    draw(cx);
    let switched = solved_layout(cx, &view);
    assert_eq!(switched.panes.len(), 1);
    assert_eq!(switched.panes[0].pane_id, PaneId(3));

    // 独立子场景：草稿在最大化时被清除且恢复后不再出现
    let (view, cx) = open_view(cx, make_series(120), ChartConfig::default());
    draw(cx);
    let plot = solved_layout(cx, &view).panes[0].plot;
    let at = screen_point(
        plot.left() + plot.width * 0.3,
        plot.top() + plot.height * 0.4,
    );
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::TrendLine), cx)
    }));
    draw(cx);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(overlay_count(cx, &view), 1);
    assert!(read(cx, &view, |view| view.selected_overlay().is_some()));
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(2)), cx)));
    assert_eq!(overlay_count(cx, &view), 0);
    assert_eq!(read(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(
        read(cx, &view, |view| view.interaction()),
        Interaction::Idle
    );
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(None, cx)));
    draw(cx);
    assert_eq!(overlay_count(cx, &view), 0);
    assert_eq!(read(cx, &view, |view| view.selected_overlay()), None);
}

#[gpui::test]
fn height_ratio_changes_config_only_until_next_draw_or_restore(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, make_series(120), ChartConfig::default());
    draw(cx);
    let overlay_id = view.update(cx, |view, cx| {
        let id = view
            .create_overlay(
                OverlayKind::HorizontalLine,
                [DataPoint {
                    time_ms: BASE_TS as f64 + 10.0 * STEP_MS as f64,
                    price: 100.0,
                }],
                cx,
            )
            .expect("valid overlay");
        assert!(view.select_overlay(id, cx));
        id
    });
    draw(cx);
    let main_plot = solved_layout(cx, &view).panes[0].plot;
    hover_point(cx, rect_center(main_plot));
    assert!(read(cx, &view, |view| view.state().crosshair().is_some()));
    let before_solved = solved_layout(cx, &view);
    let before_heights = before_solved
        .panes
        .iter()
        .map(|pane| pane.outer.height)
        .collect::<Vec<_>>();
    let crosshair_before = read(cx, &view, |view| view.state().crosshair());

    let (stale_solved, cache_invalidated) = view.update(cx, |view, cx| {
        assert!(view.set_pane_height_ratio(PaneId(1), 0.4, cx));
        (
            view.solved_layout(),
            view.export_svg(&SvgExportOptions::default()).is_err(),
        )
    });
    let layout = layout_snapshot(cx, &view);
    assert_eq!(layout.panes[1].height_ratio, 0.4);
    assert_eq!(
        stale_solved,
        Some(before_solved.clone()),
        "solved layout must stay stale until the next draw"
    );
    assert!(
        cache_invalidated,
        "scene cache is invalidated by the ratio change"
    );
    assert_eq!(
        read(cx, &view, |view| view.state().crosshair()),
        crosshair_before
    );
    assert_eq!(
        read(cx, &view, |view| view.selected_overlay()),
        Some(overlay_id)
    );

    draw(cx);
    let after_solved = solved_layout(cx, &view);
    let after_heights = after_solved
        .panes
        .iter()
        .map(|pane| pane.outer.height)
        .collect::<Vec<_>>();
    assert!(
        after_heights[1] > before_heights[1] + 1.0,
        "pane 1 must grow: {before_heights:?} -> {after_heights:?}"
    );
    let total: f64 = after_heights.iter().sum::<f64>() + after_solved.x_axis.height;
    assert!(
        (total - after_solved.available.height).abs() < 1e-6,
        "total height {total} vs available {}",
        after_solved.available.height
    );

    // 非法值与未知 pane 均失败且零副作用
    let layout_before = layout_snapshot(cx, &view);
    let solved_before = solved_layout(cx, &view);
    let viewport_before = viewport_snapshot(cx, &view);
    for (pane, ratio) in [
        (PaneId(1), 0.0),
        (PaneId(1), -0.25),
        (PaneId(1), f64::NAN),
        (PaneId(1), f64::INFINITY),
        (PaneId(1), f64::NEG_INFINITY),
        (PaneId(999), 0.3),
        (PaneId(1), 0.4),
    ] {
        let result = view.update(cx, |view, cx| view.set_pane_height_ratio(pane, ratio, cx));
        assert!(!result, "ratio {ratio} for pane {pane:?} must be rejected");
        assert_eq!(layout_snapshot(cx, &view), layout_before);
        assert_eq!(solved_layout(cx, &view), solved_before);
        assert_eq!(viewport_snapshot(cx, &view), viewport_before);
    }

    // 最大化期间可写隐藏 pane 比例，但单 pane 几何不变；恢复后新比例生效
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(2)), cx)));
    draw(cx);
    let single_before = solved_layout(cx, &view);
    assert_eq!(single_before.panes.len(), 1);
    assert!(view.update(cx, |view, cx| view.set_pane_height_ratio(
        PaneId(1),
        0.5,
        cx
    )));
    assert_eq!(layout_snapshot(cx, &view).panes[1].height_ratio, 0.5);
    draw(cx);
    assert_eq!(solved_layout(cx, &view), single_before);
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(None, cx)));
    draw(cx);
    let restored = solved_layout(cx, &view);
    assert_eq!(restored.panes.len(), 4);
    let expected = solve_layout(&layout_snapshot(cx, &view), restored.available);
    assert_eq!(restored, expected);
    let restored_height = restored.panes[1].outer.height;
    assert!(
        restored_height > after_heights[1] + 1.0,
        "restored pane 1 must reflect 0.5 ratio: {restored_height} vs {}",
        after_heights[1]
    );
}

#[gpui::test]
fn maximized_indicator_omits_main_owned_layers_hits_and_drawing(cx: &mut TestAppContext) {
    let series = make_series_with_last_close(100, 12345.67);
    let bar10 = series.get(10).expect("bar 10");
    let bar70 = series.get(70).expect("bar 70");
    let config = ChartConfig {
        show_last_price_line: true,
        display: DisplayOptions {
            price_precision: Some(2),
            group_thousands: false,
            ..Default::default()
        },
        ..ChartConfig::single_pane()
    };
    let (view, cx) = open_view(cx, series, config);
    draw(cx);

    let overlay_id = view.update(cx, |view, cx| {
        let id = view
            .create_overlay(
                OverlayKind::SimpleAnnotation,
                [DataPoint {
                    time_ms: bar10.ts as f64,
                    price: bar10.close,
                }],
                cx,
            )
            .expect("valid text overlay");
        assert!(view.set_overlay_text(id, "UNIQUE-OVERLAY-TEXT", cx));
        assert!(view.select_overlay(id, cx));
        id
    });
    assert!(view.update(cx, |view, cx| {
        view.replace_markers(
            vec![
                ChartMarker::new(
                    MarkerId(1),
                    MarkerAnchor::Bar {
                        time_ms: bar70.ts as f64,
                        side: MarkerSide::Above,
                    },
                    "UNIQUE-MARKER-LABEL",
                )
                .expect("valid marker")
                .with_detail(MarkerDetail {
                    title: Some("UNIQUE-MARKER-TITLE".to_owned()),
                    summary: None,
                    lines: Vec::new(),
                }),
            ],
            cx,
        )
        .is_ok()
    }));
    draw(cx);

    let svg = read(cx, &view, |view| {
        view.export_svg(&SvgExportOptions::default())
            .expect("rendered scene exports")
    });
    assert!(
        svg.contains("12345.67"),
        "last price label missing from svg"
    );
    assert!(
        svg.contains("UNIQUE-OVERLAY-TEXT"),
        "overlay text missing from svg"
    );
    assert!(
        svg.contains("UNIQUE-MARKER-LABEL"),
        "marker label missing from svg"
    );
    assert!(
        read(cx, &view, |view| view.convert_to_pixel(
            PaneId(0),
            10.0,
            bar10.close
        ))
        .is_some()
    );
    let handles = read(cx, &view, |view| view.overlay_handle_rects());
    assert!(!handles.is_empty(), "selected overlay handle must exist");
    let overlay_hit_point = rect_center(handles[0].rect);
    assert!(
        read(cx, &view, |view| view.overlay_hit_at(klinegp_core::Point {
            x: overlay_hit_point.x.to_f64(),
            y: overlay_hit_point.y.to_f64(),
        }))
        .is_some()
    );
    let marker_point = {
        let scene = read(cx, &view, |view| view.scene_for_tests().expect("scene"));
        marker_label_pos(&scene, "UNIQUE-MARKER-LABEL").expect("marker label position")
    };
    click_point(cx, screen_point(marker_point.0, marker_point.1));
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    assert_eq!(handles[0].overlay_id, overlay_id);

    // 创建指标窗格并最大化它：主图专属层消失
    let created = view.update(cx, |view, cx| {
        view.create_indicator_pane(IndicatorKey::ma(5), PaneInsert::After(PaneId(0)), cx)
    });
    assert_eq!(created, Some((PaneId(1), IndicatorId(0))));
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(1)), cx)));
    draw(cx);
    assert!(
        read(cx, &view, |view| view.overlay_hit_at(klinegp_core::Point {
            x: overlay_hit_point.x.to_f64(),
            y: overlay_hit_point.y.to_f64(),
        }))
        .is_none()
    );
    assert!(read(cx, &view, |view| view.overlay_handle_rects()).is_empty());
    assert_eq!(read(cx, &view, |view| view.hovered_marker()), None);
    assert_eq!(read(cx, &view, |view| view.active_marker()), None);
    let svg = read(cx, &view, |view| {
        view.export_svg(&SvgExportOptions::default())
            .expect("maximized scene exports")
    });
    assert!(
        !svg.contains("12345.67"),
        "last price lines hidden with main"
    );
    assert!(
        !svg.contains("UNIQUE-OVERLAY-TEXT"),
        "overlay hidden with main"
    );
    assert!(
        !svg.contains("UNIQUE-MARKER-LABEL"),
        "marker hidden with main"
    );

    // 活动 Overlay 工具不能在指标窗格开始绘制
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::TrendLine), cx)
    }));
    draw(cx);
    let maximized_plot = solved_layout(cx, &view).panes[0].plot;
    let count_before = overlay_count(cx, &view);
    let p1 = screen_point(
        maximized_plot.left() + maximized_plot.width * 0.25,
        maximized_plot.top() + maximized_plot.height * 0.3,
    );
    let p2 = screen_point(
        maximized_plot.left() + maximized_plot.width * 0.7,
        maximized_plot.top() + maximized_plot.height * 0.65,
    );
    click_point(cx, p1);
    click_point(cx, p2);
    assert_eq!(
        overlay_count(cx, &view),
        count_before,
        "overlay drawing must not start on an indicator pane while main is hidden"
    );

    // 取消最大化后主图专属层恢复
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(None, cx)));
    assert_eq!(
        read(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::TrendLine)
    );
    assert!(view.update(cx, |view, cx| view.set_overlay_tool(None, cx)));
    assert!(view.update(cx, |view, cx| view.select_overlay(overlay_id, cx)));
    draw(cx);
    let handles = read(cx, &view, |view| view.overlay_handle_rects());
    assert!(!handles.is_empty());
    assert!(
        read(cx, &view, |view| view.overlay_hit_at(klinegp_core::Point {
            x: rect_center(handles[0].rect).x.to_f64(),
            y: rect_center(handles[0].rect).y.to_f64(),
        }))
        .is_some()
    );
    let svg = read(cx, &view, |view| {
        view.export_svg(&SvgExportOptions::default())
            .expect("restored scene exports")
    });
    assert!(svg.contains("UNIQUE-OVERLAY-TEXT"));
    assert!(svg.contains("UNIQUE-MARKER-LABEL"));

    // 最大化主图同样保持主图可见
    assert!(view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(0)), cx)));
    draw(cx);
    assert!(!read(cx, &view, |view| view.overlay_handle_rects()).is_empty());
    let svg = read(cx, &view, |view| {
        view.export_svg(&SvgExportOptions::default())
            .expect("maximized main scene exports")
    });
    assert!(svg.contains("12345.67"));
    assert!(svg.contains("UNIQUE-OVERLAY-TEXT"));
    assert!(svg.contains("UNIQUE-MARKER-LABEL"));
}
