#![cfg(feature = "gpui-test-support")]
//! 0.7.0 Task 1：workspace v1 捕获、严格 JSON 编解码与校验。

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};
use klinegp_core::indicator::{
    Indicator, IndicatorBuildError, IndicatorDefinition, IndicatorParamSpec, IndicatorParams,
    IndicatorState, OutputColor, OutputDraw, OutputId, OutputSpec,
};
use klinegp_core::{
    AxisRange, Bar, ChartLayout, ChartMarker, ChartStyle, ChartTimeZone, Color, CustomIndicatorKey,
    DataPoint, DisplayOptions, IndicatorDefId, IndicatorId, IndicatorOutputSnapshot,
    IndicatorOutputStyle, IndicatorSnapshotSpec, InputEvent, Layer, MIN_TIME_LABEL_SPACING,
    MarkerAnchor, MarkerDetail, MarkerId, MarkerSide, Overlay, OverlayId, OverlayKind,
    OverlayStyle, PaneId, PaneKind, Period, Point as CorePoint, PriceScaleMode, Prim, Series,
    Theme, ThemeOverrides, TimeZoneOffset, TimeZoneResolver, YAxis, YAxisId, YAxisSide,
    time_ticks_with_zone,
};
use klinegp_gpui::{
    ChartConfig, ChartEvent, KLineChartView, PaneInsert, RestoreOptions, RestoreReport,
    RestoreStrategy, WORKSPACE_FORMAT_VERSION, WorkspaceEnvelope, WorkspaceError,
    WorkspaceTimeZone, apply_workspace, capture_workspace, deserialize_workspace,
    serialize_workspace,
};
use serde_json::{Value, json};

const CUSTOM_ID: &str = "acme.workspace-probe";
const PANE: PaneId = PaneId(0);
const SECONDARY: YAxisId = YAxisId(1);
const TERTIARY: YAxisId = YAxisId(2);
const STEP: i64 = 60_000;
const BASE_TS: i64 = 1_704_067_200_000;
const CUSTOM_PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::integer("period", 2.0, 1.0, 8.0)];

fn tz(minutes: i32) -> TimeZoneOffset {
    TimeZoneOffset::new(minutes).expect("valid timezone offset")
}

struct FixedResolver(TimeZoneOffset);

impl TimeZoneResolver for FixedResolver {
    fn offset_at(&self, _utc_ms: i64) -> TimeZoneOffset {
        self.0
    }
}

struct ProbeIndicator {
    outputs: Vec<OutputSpec>,
}

struct ProbeState;

impl IndicatorState for ProbeState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        out[0] = bar.close;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(ProbeState)
    }
}

impl Indicator for ProbeIndicator {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        0
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(ProbeState)
    }
}

struct ProbeDef;

impl IndicatorDefinition for ProbeDef {
    fn id(&self) -> &str {
        CUSTOM_ID
    }

    fn name(&self) -> &str {
        "PROBE"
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
        Ok(Box::new(ProbeIndicator {
            outputs: vec![OutputSpec {
                id: OutputId(0),
                name: "PROBE".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            }],
        }))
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
    Series::from_closed("P0.7-WORKSPACE", Period::Min1, bars).expect("valid deterministic series")
}

fn rich_config() -> ChartConfig {
    let mut layout = ChartLayout::analysis_default();
    let reverse_fixed = YAxis::new(SECONDARY, YAxisSide::Left, PriceScaleMode::Linear)
        .with_reverse(true)
        .with_range(90.0, 130.0);
    let log_fixed = YAxis::new(TERTIARY, YAxisSide::Right, PriceScaleMode::Log)
        .with_inside(true)
        .with_range(10.0, 1000.0);
    assert!(layout.add_y_axis(PANE, reverse_fixed));
    assert!(layout.add_y_axis(PANE, log_fixed));
    ChartConfig {
        chart_style: ChartStyle::Area,
        display: DisplayOptions {
            price_precision: Some(3),
            volume_precision: Some(1),
            group_thousands: false,
            trim_trailing_zeros: false,
            show_timezone_suffix: true,
        },
        time_zone: ChartTimeZone::fixed(tz(330)),
        theme_overrides: ThemeOverrides {
            bg: Some(Color {
                r: 1,
                g: 2,
                b: 3,
                a: 4,
            }),
            up: Some(Color {
                r: 5,
                g: 6,
                b: 7,
                a: 8,
            }),
            crosshair: Some(Color {
                r: 9,
                g: 10,
                b: 11,
                a: 12,
            }),
            ..ThemeOverrides::default()
        },
        layout,
        ..ChartConfig::default()
    }
}

fn anchors_for(kind: OverlayKind) -> Vec<DataPoint> {
    let count = if kind.is_freehand() {
        3
    } else {
        kind.anchor_count()
    };
    (0..count)
        .map(|index| DataPoint {
            time_ms: BASE_TS as f64 + index as f64 * STEP as f64,
            price: 100.0 + index as f64 * 1.5,
        })
        .collect()
}

fn all_overlays() -> Vec<Overlay> {
    OverlayKind::ALL
        .iter()
        .enumerate()
        .map(|(index, kind)| {
            let mut overlay = Overlay::new(OverlayId(index as u32 + 1), *kind, anchors_for(*kind))
                .expect("valid representative overlay");
            if kind.is_textual() {
                overlay = overlay.with_text(format!("标注 {}", index + 1));
            }
            if *kind == OverlayKind::Rect {
                overlay.style = OverlayStyle {
                    line_width: 2.5,
                    fill: false,
                    show_labels: false,
                    ..OverlayStyle::default()
                };
            }
            if *kind == OverlayKind::SimpleTag {
                overlay.locked = true;
                overlay.visible = false;
                overlay.style = OverlayStyle {
                    line_width: 3.0,
                    ..OverlayStyle::default()
                };
            }
            overlay
        })
        .collect()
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

fn rich_view(cx: &mut TestAppContext) -> (Entity<KLineChartView>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), rich_config(), Theme::dark(), cx)
    });
    view.update(cx, |view, _| view.register_indicator(Arc::new(ProbeDef)))
        .expect("valid custom definition");
    let custom_id = view
        .update(cx, |view, cx| {
            view.create_registered_indicator_on_axis(
                PANE,
                CustomIndicatorKey::new(CUSTOM_ID, [2.0]),
                Some(TERTIARY),
                cx,
            )
        })
        .expect("registered custom indicator creates");
    view.update(cx, |view, cx| {
        view.replace_overlays(all_overlays(), cx)
            .expect("valid overlays");
    });
    view.update(cx, |view, cx| {
        assert!(view.set_indicator_output_style(
            IndicatorId(0),
            0,
            IndicatorOutputStyle {
                color: Some(Color {
                    r: 200,
                    g: 100,
                    b: 50,
                    a: 255,
                }),
                line_width: Some(2.5),
            },
            cx,
        ));
        assert!(view.toggle_indicator_output(IndicatorId(3), 1, cx));
        assert!(view.set_indicator_output_style(
            custom_id,
            0,
            IndicatorOutputStyle {
                color: Some(Color {
                    r: 20,
                    g: 30,
                    b: 40,
                    a: 255,
                }),
                line_width: Some(1.25),
            },
            cx,
        ));
        assert!(view.toggle_indicator_output(custom_id, 0, cx));
    });
    draw(cx);
    (view, cx)
}

fn capture(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> WorkspaceEnvelope {
    read(cx, view, |view| {
        capture_workspace(view).expect("workspace captures")
    })
}

fn captured_value(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Value {
    let text = read(cx, view, |view| {
        serialize_workspace(&capture_workspace(view).expect("workspace captures"))
            .expect("workspace serializes")
    });
    serde_json::from_str(&text).expect("serialized workspace is JSON")
}

fn parse_error(value: &Value) -> WorkspaceError {
    deserialize_workspace(&value.to_string()).expect_err("workspace must be rejected")
}

#[gpui::test]
fn capture_serialize_deserialize_roundtrip_is_lossless(cx: &mut TestAppContext) {
    let (view, cx) = rich_view(cx);
    let envelope = capture(cx, &view);
    assert_eq!(envelope.version, WORKSPACE_FORMAT_VERSION);
    assert_eq!(WORKSPACE_FORMAT_VERSION, 2);
    assert_eq!(envelope.time_zone, WorkspaceTimeZone::Fixed(tz(330)));
    assert_eq!(envelope.overlays.version, 2);
    assert_eq!(envelope.overlays.overlays.len(), OverlayKind::ALL.len());
    assert_eq!(envelope.overlays.overlays.len(), 18);
    assert!(
        envelope
            .overlays
            .overlays
            .iter()
            .any(|overlay| matches!(overlay.kind, OverlayKind::Brush))
    );
    assert!(
        envelope
            .overlays
            .overlays
            .iter()
            .any(|overlay| overlay.kind.is_textual())
    );
    assert_eq!(envelope.indicators.len(), 6);
    assert!(envelope.indicators.iter().any(|indicator| {
        matches!(
            &indicator.snapshot.spec,
            IndicatorSnapshotSpec::Custom { definition, params }
                if definition.as_str() == CUSTOM_ID && params == &[2.0]
        )
    }));
    let ma20 = envelope
        .indicators
        .iter()
        .find(|indicator| indicator.id == IndicatorId(0))
        .expect("default MA20 present");
    assert!(!ma20.snapshot.outputs.is_empty());
    assert!(ma20.snapshot.outputs[0].style.is_some());
    let macd = envelope
        .indicators
        .iter()
        .find(|indicator| indicator.id == IndicatorId(3))
        .expect("default MACD present");
    assert_eq!(macd.snapshot.outputs.len(), 3);
    assert!(macd.snapshot.outputs[0].visible);
    assert!(!macd.snapshot.outputs[1].visible);
    let custom = envelope
        .indicators
        .iter()
        .find(|indicator| {
            indicator.snapshot.spec
                == IndicatorSnapshotSpec::Custom {
                    definition: klinegp_core::IndicatorDefId::new(CUSTOM_ID),
                    params: vec![2.0],
                }
        })
        .expect("custom indicator present");
    assert_eq!(custom.snapshot.y_axis_id, Some(TERTIARY));
    assert!(!custom.snapshot.outputs[0].visible);
    assert_eq!(
        custom.snapshot.outputs[0]
            .style
            .and_then(|style| style.line_width),
        Some(1.25)
    );
    assert_eq!(envelope.panes.len(), 4);
    assert_eq!(envelope.panes[0].pane, PANE);
    assert_eq!(envelope.panes[0].kind, PaneKind::Main);
    assert_eq!(envelope.panes[0].y_axes.len(), 3);
    assert_eq!(envelope.panes[0].y_axes[0].id, YAxisId::PRIMARY);
    assert_eq!(envelope.panes[0].y_axes[1].id, SECONDARY);
    assert!(envelope.panes[0].y_axes[1].reverse);
    assert_eq!(
        envelope.panes[0].y_axes[1].range,
        klinegp_core::AxisRange::Fixed {
            min: 90.0,
            max: 130.0
        }
    );
    assert_eq!(envelope.panes[0].y_axes[2].id, TERTIARY);
    assert_eq!(envelope.panes[0].y_axes[2].mode, PriceScaleMode::Log);
    assert_eq!(envelope.chart_style, ChartStyle::Area);
    assert_eq!(envelope.display, rich_config().display);
    assert_eq!(envelope.theme_overrides, rich_config().theme_overrides);

    let json = serialize_workspace(&envelope).expect("serialize");
    let value: Value = serde_json::from_str(&json).expect("JSON value");
    assert_eq!(value["version"], json!(2));
    assert!(
        value["display"].get("timezone_minutes").is_none(),
        "v2 display must not carry timezone_minutes"
    );
    assert_eq!(
        value["time_zone"],
        json!({"kind": "fixed", "offset_minutes": 330})
    );
    let top_keys: Vec<&str> = value
        .as_object()
        .expect("top-level object")
        .keys()
        .map(String::as_str)
        .collect();
    let mut top_keys = top_keys;
    top_keys.sort_unstable();
    assert_eq!(
        top_keys,
        [
            "chart_style",
            "display",
            "indicators",
            "overlays",
            "panes",
            "theme_overrides",
            "time_zone",
            "version"
        ]
    );
    assert!(!json.contains("screen"));
    assert!(!json.contains("viewport"));
    assert!(!json.contains("selected"));
    assert!(!json.contains("series"));
    let decoded = deserialize_workspace(&json).expect("deserialize");
    assert_eq!(decoded, envelope);
    assert_eq!(serialize_workspace(&decoded).expect("re-serialize"), json);
}

fn legacy_v1_workspace_json() -> Value {
    json!({
        "version": 1,
        "overlays": {"version": 1, "overlays": []},
        "indicators": [],
        "panes": [{
            "pane": 0,
            "kind": {"type": "main"},
            "height_ratio": 1.0,
            "y_axes": [{
                "id": 0,
                "side": "Right",
                "inside": false,
                "mode": "Linear",
                "reverse": false,
                "range": "Auto"
            }]
        }],
        "chart_style": "candle_solid",
        "display": {
            "price_precision": null,
            "volume_precision": null,
            "group_thousands": true,
            "trim_trailing_zeros": true,
            "timezone_minutes": 480,
            "show_timezone_suffix": true
        },
        "theme_overrides": {}
    })
}

#[gpui::test]
fn legacy_v1_workspace_reads_as_fixed_time_zone(cx: &mut TestAppContext) {
    let value = legacy_v1_workspace_json();
    let envelope = deserialize_workspace(&value.to_string()).expect("v1 workspace accepted");
    assert_eq!(envelope.version, 2);
    assert_eq!(envelope.time_zone, WorkspaceTimeZone::Fixed(tz(480)));
    assert!(envelope.display.show_timezone_suffix);
    assert_eq!(
        envelope.display,
        DisplayOptions {
            show_timezone_suffix: true,
            ..DisplayOptions::default()
        }
    );
    assert_eq!(envelope.overlays.version, 2);

    // v1 的 timezone_minutes 越界与缺失分别报 InvalidDisplay 与 Json 错误。
    let mut invalid = legacy_v1_workspace_json();
    invalid["display"]["timezone_minutes"] = json!(999);
    assert!(matches!(
        parse_error(&invalid),
        WorkspaceError::InvalidDisplay {
            field: "timezone_minutes",
            ..
        }
    ));
    let mut missing = legacy_v1_workspace_json();
    missing["display"]
        .as_object_mut()
        .expect("display object")
        .remove("timezone_minutes");
    assert!(matches!(parse_error(&missing), WorkspaceError::Json(_)));

    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    assert_eq!(
        read(cx, &view, |view| view.time_zone().clone()),
        ChartTimeZone::default()
    );
    let report = view
        .update(cx, |view, cx| {
            apply_workspace(view, cx, &envelope, &RestoreOptions::default())
        })
        .expect("v1 workspace applies");
    assert!(report.skipped_indicators.is_empty());
    assert_eq!(
        read(cx, &view, |view| view.time_zone().clone()),
        ChartTimeZone::fixed(tz(480))
    );
    assert!(read(cx, &view, |view| {
        view.display_options().show_timezone_suffix
    }));
    draw(cx);

    // 应用后场景时间轴刻度按 UTC+8 显示。
    let series = read(cx, &view, |view| view.series().clone());
    let viewport = read(cx, &view, |view| view.viewport());
    let plot = read(cx, &view, |view| {
        view.solved_layout().expect("solved after draw").panes[0].plot
    });
    let display = DisplayOptions {
        show_timezone_suffix: true,
        ..DisplayOptions::default()
    };
    let ticks = time_ticks_with_zone(
        &series,
        &viewport,
        plot,
        MIN_TIME_LABEL_SPACING,
        &display,
        &ChartTimeZone::fixed(tz(480)),
    );
    assert!(!ticks.is_empty(), "expected visible time ticks");
    let texts = read(cx, &view, |view| view.scene_texts_for_tests());
    for tick in &ticks {
        assert!(
            texts.contains(&tick.label),
            "UTC+8 tick {} missing from scene texts {texts:?}",
            tick.label
        );
    }

    // 再次写出归一为 v2：顶层 time_zone 为 Fixed，display 不含 timezone_minutes。
    let written = read(cx, &view, |view| {
        serialize_workspace(&capture_workspace(view).expect("workspace captures"))
            .expect("workspace serializes")
    });
    let written_value: Value = serde_json::from_str(&written).expect("JSON value");
    assert_eq!(written_value["version"], json!(2));
    assert_eq!(
        written_value["time_zone"],
        json!({"kind": "fixed", "offset_minutes": 480})
    );
    assert!(written_value["display"].get("timezone_minutes").is_none());
    assert_eq!(
        deserialize_workspace(&written).expect("written v2 re-reads"),
        capture(cx, &view)
    );
}

#[gpui::test]
fn custom_resolver_snapshot_is_rejected(cx: &mut TestAppContext) {
    let config = ChartConfig {
        time_zone: ChartTimeZone::resolver(Arc::new(FixedResolver(tz(480)))),
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(60), config, Theme::dark(), cx)
    });
    draw(cx);
    match read(cx, &view, |view| capture_workspace(view)) {
        Err(WorkspaceError::UnsupportedTimeZone { reason }) => assert_eq!(
            reason,
            "chart time zone uses a custom resolver and cannot be serialized"
        ),
        other => panic!("expected UnsupportedTimeZone, got {:?}", other.map(|_| ())),
    }
}

#[cfg(not(feature = "iana-timezone"))]
#[gpui::test]
fn iana_wire_requires_feature(cx: &mut TestAppContext) {
    let (view, cx) = rich_view(cx);
    let base = captured_value(cx, &view);

    let mut value = base.clone();
    value["time_zone"] = json!({"kind": "iana", "identifier": "Asia/Shanghai"});
    match parse_error(&value) {
        WorkspaceError::UnsupportedTimeZone { reason } => assert_eq!(
            reason,
            "IANA time zones require the `iana-timezone` feature"
        ),
        other => panic!("expected UnsupportedTimeZone, got {other:?}"),
    }
    let mut value = base.clone();
    value["time_zone"] = json!({"kind": "iana", "identifier": ""});
    match parse_error(&value) {
        WorkspaceError::UnsupportedTimeZone { reason } => {
            assert_eq!(reason, "time zone identifier must be non-empty")
        }
        other => panic!("expected UnsupportedTimeZone, got {other:?}"),
    }

    // 程序化信封同样在 apply 校验路径被拒绝且 View 不变。
    let before = capture(cx, &view);
    let mut envelope = before.clone();
    envelope.time_zone = WorkspaceTimeZone::Iana("Asia/Shanghai".to_owned());
    let result = view.update(cx, |view, cx| {
        apply_workspace(view, cx, &envelope, &RestoreOptions::default())
    });
    assert!(matches!(
        result,
        Err(WorkspaceError::UnsupportedTimeZone { .. })
    ));
    assert_eq!(capture(cx, &view), before);
}

#[cfg(feature = "iana-timezone")]
#[gpui::test]
fn iana_time_zone_roundtrips_and_applies(cx: &mut TestAppContext) {
    let config = ChartConfig {
        time_zone: ChartTimeZone::iana("Asia/Shanghai").expect("iana"),
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), config, Theme::dark(), cx)
    });
    draw(cx);

    let envelope = capture(cx, &view);
    assert_eq!(
        envelope.time_zone,
        WorkspaceTimeZone::Iana("Asia/Shanghai".to_owned())
    );
    let json = read(cx, &view, |view| {
        serialize_workspace(&capture_workspace(view).expect("workspace captures"))
            .expect("workspace serializes")
    });
    let value: Value = serde_json::from_str(&json).expect("serialized workspace is JSON");
    assert_eq!(
        value["time_zone"],
        json!({"kind": "iana", "identifier": "Asia/Shanghai"})
    );
    let parsed = deserialize_workspace(&json).expect("iana workspace re-reads");
    assert_eq!(parsed, envelope);
    assert_eq!(
        parsed.time_zone,
        WorkspaceTimeZone::Iana("Asia/Shanghai".to_owned())
    );

    // 恢复到一个 UTC View：应用后时区变为 Asia/Shanghai，场景时间轴刻度按 +8 显示。
    let (target, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    assert_eq!(
        read(cx, &target, |view| {
            view.time_zone().identifier().map(str::to_owned)
        }),
        None,
        "default view starts at fixed UTC"
    );
    target
        .update(cx, |view, cx| {
            apply_workspace(view, cx, &parsed, &RestoreOptions::default())
        })
        .expect("iana workspace applies");
    assert_eq!(
        read(cx, &target, |view| {
            view.time_zone().identifier().map(str::to_owned)
        }),
        Some("Asia/Shanghai".to_owned())
    );
    draw(cx);

    let series = read(cx, &target, |view| view.series().clone());
    let viewport = read(cx, &target, |view| view.viewport());
    let plot = read(cx, &target, |view| {
        view.solved_layout().expect("solved after draw").panes[0].plot
    });
    let display = read(cx, &target, |view| *view.display_options());
    let zone = ChartTimeZone::iana("Asia/Shanghai").expect("iana");
    let ticks = time_ticks_with_zone(
        &series,
        &viewport,
        plot,
        MIN_TIME_LABEL_SPACING,
        &display,
        &zone,
    );
    assert!(!ticks.is_empty(), "expected visible time ticks");
    let texts = read(cx, &target, |view| view.scene_texts_for_tests());
    for tick in &ticks {
        assert!(
            texts.contains(&tick.label),
            "UTC+8 tick {} missing from scene {texts:?}",
            tick.label
        );
    }
    // 标签确实带 +8：Asia/Shanghai 与 UTC 的刻度文本不同（UTC 刻度为 00:xx，+8 为 08:xx）。
    let utc_ticks = klinegp_core::time_ticks(&series, &viewport, plot, MIN_TIME_LABEL_SPACING);
    assert!(!utc_ticks.is_empty());
    assert!(
        ticks.iter().any(|tick| !utc_ticks
            .iter()
            .any(|utc| utc.index == tick.index && utc.label == tick.label)),
        "expected at least one +8 tick label to differ from UTC"
    );
}

#[cfg(feature = "iana-timezone")]
#[gpui::test]
fn iana_unknown_identifier_is_rejected_with_feature(cx: &mut TestAppContext) {
    let (view, cx) = rich_view(cx);
    let base = captured_value(cx, &view);

    let mut value = base.clone();
    value["time_zone"] = json!({"kind": "iana", "identifier": "Not/AZone"});
    match parse_error(&value) {
        WorkspaceError::UnsupportedTimeZone { reason } => {
            assert_eq!(reason, "unknown time zone identifier: Not/AZone")
        }
        other => panic!("expected UnsupportedTimeZone, got {other:?}"),
    }

    let mut value = base.clone();
    value["time_zone"] = json!({"kind": "iana", "identifier": ""});
    match parse_error(&value) {
        WorkspaceError::UnsupportedTimeZone { reason } => {
            assert_eq!(reason, "time zone identifier must be non-empty")
        }
        other => panic!("expected UnsupportedTimeZone, got {other:?}"),
    }

    // 程序化信封同样在 apply 校验路径被拒绝且 View 不变。
    let before = capture(cx, &view);
    let mut envelope = before.clone();
    envelope.time_zone = WorkspaceTimeZone::Iana("Not/AZone".to_owned());
    let result = view.update(cx, |view, cx| {
        apply_workspace(view, cx, &envelope, &RestoreOptions::default())
    });
    assert!(matches!(
        result,
        Err(WorkspaceError::UnsupportedTimeZone { .. })
    ));
    assert_eq!(capture(cx, &view), before);
}

#[gpui::test]
fn workspace_version_and_unknown_fields_are_rejected(cx: &mut TestAppContext) {
    let (view, cx) = rich_view(cx);
    let base = captured_value(cx, &view);
    assert!(deserialize_workspace(&base.to_string()).is_ok());

    for found in [0_u32, 3, 99] {
        let mut value = base.clone();
        value["version"] = json!(found);
        assert!(matches!(
            parse_error(&value),
            WorkspaceError::UnsupportedVersion { found: actual, expected: 2 } if actual == found
        ));
    }
    let mut value = base.clone();
    value["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["panes"][0]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["display"]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["panes"][0]["y_axes"][0]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["overlays"]["overlays"][0]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["overlays"]["overlays"][0]["style"]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["overlays"]["overlays"][0]["anchors"][0]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["indicators"][0]["snapshot"]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["indicators"][0]["snapshot"]["spec"]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["indicators"][0]["snapshot"]["outputs"][0]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["indicators"][0]["snapshot"]["outputs"][0]["style"]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["theme_overrides"]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["indicators"][0]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["time_zone"]["offset_minutes"] = json!(999);
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::InvalidDisplay {
            field: "time_zone.offset_minutes",
            ..
        }
    ));
    let mut value = base.clone();
    value["time_zone"]["kind"] = json!("bogus");
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["time_zone"]["unexpected"] = json!(1);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["display"]["timezone_minutes"] = json!(480);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["display"]["price_precision"] = json!(13);
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::InvalidDisplay { .. }
    ));
    let mut value = base.clone();
    value["panes"][0]["height_ratio"] = json!(0.0);
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::InvalidHeightRatio { .. }
    ));
    let mut value = base.clone();
    value["panes"][0]["y_axes"][1]["range"] = json!({"Fixed": {"min": 130.0, "max": 90.0}});
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::InvalidYAxis { .. }
    ));
    let mut value = base.clone();
    value["panes"][0]["y_axes"][2]["range"] = json!({"Fixed": {"min": 0.0, "max": 1000.0}});
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::InvalidYAxis { .. }
    ));
    let mut value = base.clone();
    value["panes"][0]["y_axes"][0]["id"] = json!(9);
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::InvalidYAxis { .. }
    ));
    let mut value = base.clone();
    value["panes"][0]["y_axes"][1]["id"] = json!(0);
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::InvalidYAxis { .. }
    ));
    let mut value = base.clone();
    value["panes"][0]["y_axes"][0]["id"] = json!(0.5);
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value.as_object_mut().expect("object").remove("chart_style");
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
}

#[gpui::test]
fn invalid_nested_overlays_and_duplicate_ids_are_rejected(cx: &mut TestAppContext) {
    let (view, cx) = rich_view(cx);
    let base = captured_value(cx, &view);
    let mut value = base.clone();
    value["overlays"]["overlays"][1]["id"] = value["overlays"]["overlays"][0]["id"].clone();
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::DuplicateOverlayId { .. }
    ));
    let mut value = base.clone();
    value["overlays"]["version"] = json!(3);
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::UnsupportedOverlayVersion { .. }
    ));
    let mut value = base.clone();
    value["indicators"][1]["id"] = value["indicators"][0]["id"].clone();
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::DuplicateIndicatorId { .. }
    ));
    let mut value = base.clone();
    value["panes"][1]["pane"] = value["panes"][0]["pane"].clone();
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::DuplicatePaneId { .. }
    ));
    let mut value = base.clone();
    value["panes"][0]["kind"] = json!({"type": "indicator", "id": 9999});
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::UnknownIndicatorInPane { .. }
    ));
    let mut value = base.clone();
    value["panes"][0]["kind"] = json!({"type": "bogus"});
    assert!(matches!(parse_error(&value), WorkspaceError::Json(_)));
    let mut value = base.clone();
    value["indicators"][0]["snapshot"]["pane"] = json!(999);
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::UnknownPane { .. }
    ));
    let mut value = base.clone();
    value["indicators"][0]["snapshot"]["y_axis_id"] = json!(999);
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::MissingYAxis { .. }
    ));
    let mut value = base.clone();
    value["indicators"][0]["snapshot"]["spec"]["kind"] = json!("ma");
    value["indicators"][0]["snapshot"]["spec"]["params"] = json!([20.0]);
    value["indicators"][0]["snapshot"]["outputs"] = json!([
        {"visible": true},
        {"visible": true},
        {"visible": true}
    ]);
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::InvalidIndicator { .. }
    ));
    let mut value = base.clone();
    value["indicators"][0]["snapshot"]["spec"]["kind"] = json!("ma");
    value["indicators"][0]["snapshot"]["spec"]["params"] = json!([20.0]);
    value["indicators"][0]["snapshot"]["outputs"] = json!([
        {"visible": true, "style": {"line_width": 9.0}}
    ]);
    assert!(matches!(
        parse_error(&value),
        WorkspaceError::InvalidIndicator { .. }
    ));

    let envelope = capture(cx, &view);
    let mut invalid = envelope.clone();
    invalid.overlays.overlays[0].anchors[0].price = f64::NAN;
    assert!(matches!(
        serialize_workspace(&invalid).expect_err("non-finite anchor must fail"),
        WorkspaceError::InvalidOverlay { index: 0, .. }
    ));
    let mut invalid = envelope.clone();
    invalid.version = 1;
    assert!(matches!(
        serialize_workspace(&invalid).expect_err("unsupported version"),
        WorkspaceError::UnsupportedVersion {
            found: 1,
            expected: 2
        }
    ));
}

#[gpui::test]
fn old_overlay_envelope_is_normalized_on_write(cx: &mut TestAppContext) {
    let (view, cx) = rich_view(cx);
    let mut value = captured_value(cx, &view);
    value["overlays"] = json!({
        "version": 1,
        "overlays": [{
            "id": 7,
            "kind": "TrendLine",
            "anchors": [
                {"time_ms": 1704067200000.0, "price": 100.0},
                {"time_ms": 1704067260000.0, "price": 101.0}
            ],
            "style": {
                "color_index": 2,
                "line_width": 1.5,
                "line_style": "Solid",
                "fill": true,
                "show_labels": true
            },
            "locked": false,
            "visible": true
        }]
    });
    let decoded = deserialize_workspace(&value.to_string()).expect("legacy v1 overlay accepted");
    assert_eq!(
        decoded.overlays.version, 2,
        "deserialized overlay envelope normalizes to v2"
    );
    assert_eq!(decoded.overlays.overlays.len(), 1);
    let overlay = &decoded.overlays.overlays[0];
    assert_eq!(overlay.id, OverlayId(7));
    assert_eq!(overlay.kind, OverlayKind::TrendLine);
    assert_eq!(overlay.anchors.len(), 2);
    assert_eq!(overlay.anchors[0].price, 100.0);
    assert_eq!(overlay.anchors[1].time_ms, 1_704_067_260_000.0);
    let written = serialize_workspace(&decoded).expect("serialize normalized workspace");
    let written_value: Value = serde_json::from_str(&written).expect("JSON value");
    assert_eq!(written_value["overlays"]["version"], json!(2));
    assert!(
        written_value["overlays"]["overlays"][0]["style"]
            .get("color")
            .is_some()
    );
    assert!(
        written_value["overlays"]["overlays"][0]["style"]
            .get("color_index")
            .is_none()
    );
    assert!(!written.contains("color_index"));
    let reparsed = deserialize_workspace(&written).expect("normalized workspace re-reads");
    assert_eq!(reparsed, decoded);
}

#[gpui::test]
fn capture_does_not_mutate_view(cx: &mut TestAppContext) {
    let (view, cx) = rich_view(cx);
    let before_scene = read(cx, &view, |view| {
        view.scene_for_tests().expect("scene after draw")
    });
    let before_revision = read(cx, &view, |view| view.state().revision());
    let before_overlays = read(cx, &view, |view| view.overlays().to_vec());
    let before_indicators = read(cx, &view, |view| view.indicator_instances());
    let before_selected = read(cx, &view, |view| view.selected_overlay());
    let envelope = capture(cx, &view);
    assert_eq!(envelope.overlays.overlays, before_overlays);
    assert_eq!(envelope.indicators, before_indicators);
    let after_scene = read(cx, &view, |view| {
        view.scene_for_tests().expect("scene after draw")
    });
    assert!(Arc::ptr_eq(&before_scene, &after_scene));
    assert_eq!(
        read(cx, &view, |view| view.state().revision()),
        before_revision
    );
    assert_eq!(
        read(cx, &view, |view| view.selected_overlay()),
        before_selected
    );
    assert_eq!(
        read(cx, &view, |view| view.overlays().to_vec()),
        before_overlays
    );
    assert_eq!(
        read(cx, &view, |view| view.indicator_instances()),
        before_indicators
    );
}

fn series_summary(view: &KLineChartView) -> (usize, Period, usize, u64, u64) {
    let series = view.series();
    (
        series.len(),
        series.period(),
        series.len_closed(),
        series.revision(),
        series.epoch(),
    )
}

fn marker_scene_position(view: &KLineChartView, label: &str) -> Option<(f64, f64)> {
    let scene = view.scene_for_tests()?;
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

fn apply_strict(
    view: &Entity<KLineChartView>,
    cx: &mut VisualTestContext,
    envelope: &WorkspaceEnvelope,
) -> Result<RestoreReport, WorkspaceError> {
    view.update(cx, |view, cx| {
        apply_workspace(view, cx, envelope, &RestoreOptions::default())
    })
}

#[gpui::test]
fn workspace_roundtrip_apply_restores_capture_equality(cx: &mut TestAppContext) {
    let (view, cx) = rich_view(cx);
    let envelope = capture(cx, &view);
    let series_before = read(cx, &view, series_summary);
    let viewport_before = read(cx, &view, |view| view.viewport());
    let locale_before = read(cx, &view, |view| view.locale());
    let hotkeys_before = read(cx, &view, |view| view.hotkeys().clone());
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::Rect), cx));
        assert!(view.select_overlay(OverlayId(1), cx));
        assert!(view.set_overlay_locked(OverlayId(1), true, cx));
        assert!(view.open_param_dialog(IndicatorId(0), cx));
    });
    draw(cx);
    assert_eq!(
        read(cx, &view, |view| view.selected_overlay()),
        Some(OverlayId(1))
    );
    assert_eq!(
        read(cx, &view, |view| view.active_overlay_tool()),
        Some(OverlayKind::Rect)
    );
    assert!(read(cx, &view, |view| view.param_dialog().is_some()));
    assert!(read(cx, &view, |view| view.state().history_depth().0 > 0));
    let report = apply_strict(&view, cx, &envelope).expect("roundtrip restores");
    assert!(report.skipped_indicators.is_empty());
    assert_eq!(read(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(read(cx, &view, |view| view.active_overlay_tool()), None);
    assert!(read(cx, &view, |view| view.param_dialog().is_none()));
    assert_eq!(read(cx, &view, |view| view.state().history_depth()), (0, 0));
    assert_eq!(read(cx, &view, |view| view.state().crosshair()), None);
    assert_eq!(capture(cx, &view), envelope);
    assert_eq!(read(cx, &view, series_summary), series_before);
    assert_eq!(read(cx, &view, |view| view.viewport()), viewport_before);
    assert_eq!(read(cx, &view, |view| view.locale()), locale_before);
    assert_eq!(
        read(cx, &view, |view| view.hotkeys().clone()),
        hotkeys_before
    );
}

#[gpui::test]
fn strict_failure_is_atomic_and_silent(cx: &mut TestAppContext) {
    let (view, cx) = rich_view(cx);
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::Rect), cx));
        assert!(view.select_overlay(OverlayId(1), cx));
        assert!(view.set_overlay_locked(OverlayId(1), true, cx));
        assert!(view.open_param_dialog(IndicatorId(0), cx));
    });
    draw(cx);
    let before = capture(cx, &view);
    let revision = read(cx, &view, |view| view.state().revision());
    let history = read(cx, &view, |view| view.state().history_depth());
    let selection = read(cx, &view, |view| view.selected_overlay());
    let tool = read(cx, &view, |view| view.active_overlay_tool());
    let dialog_open = read(cx, &view, |view| view.param_dialog().is_some());
    let scene = read(cx, &view, |view| {
        view.scene_for_tests().expect("scene cached")
    });
    let counter = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&counter);
    view.update(cx, |view, _| {
        view.subscribe_chart_events(move |_| {
            sink.fetch_add(1, Ordering::SeqCst);
        });
    });
    assert_eq!(counter.load(Ordering::SeqCst), 0);
    let check = |cx: &mut VisualTestContext| {
        assert_eq!(capture(cx, &view), before);
        assert_eq!(read(cx, &view, |view| view.state().revision()), revision);
        assert_eq!(
            read(cx, &view, |view| view.state().history_depth()),
            history
        );
        assert_eq!(read(cx, &view, |view| view.selected_overlay()), selection);
        assert_eq!(read(cx, &view, |view| view.active_overlay_tool()), tool);
        assert_eq!(
            read(cx, &view, |view| view.param_dialog().is_some()),
            dialog_open
        );
        let after_scene = read(cx, &view, |view| {
            view.scene_for_tests().expect("scene cached")
        });
        assert!(Arc::ptr_eq(&scene, &after_scene));
        assert_eq!(counter.load(Ordering::SeqCst), 0);
    };
    let strict = RestoreOptions {
        strategy: RestoreStrategy::Strict,
    };
    let try_apply = |cx: &mut VisualTestContext, env: &WorkspaceEnvelope| {
        view.update(cx, |view, cx| apply_workspace(view, cx, env, &strict))
    };
    let mut invalid = before.clone();
    invalid.panes[0].height_ratio = 0.0;
    assert!(matches!(
        try_apply(cx, &invalid),
        Err(WorkspaceError::InvalidHeightRatio { index: 0, .. })
    ));
    check(cx);
    let mut invalid = before.clone();
    invalid.time_zone = WorkspaceTimeZone::Fixed(tz(480));
    invalid.panes[0].height_ratio = 0.0;
    assert!(matches!(
        try_apply(cx, &invalid),
        Err(WorkspaceError::InvalidHeightRatio { index: 0, .. })
    ));
    assert_eq!(
        read(cx, &view, |view| view.time_zone().clone()),
        ChartTimeZone::fixed(tz(330)),
        "failed apply must not change the view time zone"
    );
    check(cx);
    let mut invalid = before.clone();
    invalid.panes[0].y_axes[0].range = AxisRange::Fixed {
        min: 120.0,
        max: 100.0,
    };
    assert!(matches!(
        try_apply(cx, &invalid),
        Err(WorkspaceError::InvalidYAxis { .. })
    ));
    check(cx);
    let mut invalid = before.clone();
    invalid.panes.swap(0, 1);
    assert!(matches!(
        try_apply(cx, &invalid),
        Err(WorkspaceError::PaneMismatch { .. })
    ));
    check(cx);
    let mut invalid = before.clone();
    invalid.indicators[1].id = invalid.indicators[0].id;
    assert!(matches!(
        try_apply(cx, &invalid),
        Err(WorkspaceError::DuplicateIndicatorId { index: 1, .. })
    ));
    check(cx);
    let mut invalid = before.clone();
    invalid.indicators[0]
        .snapshot
        .outputs
        .push(IndicatorOutputSnapshot::default());
    assert!(matches!(
        try_apply(cx, &invalid),
        Err(WorkspaceError::InvalidIndicator { index: 0, .. })
    ));
    check(cx);
    let mut invalid = before.clone();
    invalid.indicators[0].snapshot.outputs[0].style = Some(IndicatorOutputStyle {
        color: None,
        line_width: Some(99.0),
    });
    assert!(matches!(
        try_apply(cx, &invalid),
        Err(WorkspaceError::InvalidIndicator { index: 0, .. })
    ));
    check(cx);
    let mut invalid = before.clone();
    let custom_index = invalid
        .indicators
        .iter()
        .position(|indicator| {
            matches!(
                indicator.snapshot.spec,
                IndicatorSnapshotSpec::Custom { .. }
            )
        })
        .expect("custom indicator present");
    invalid.indicators[custom_index].snapshot.spec = IndicatorSnapshotSpec::Custom {
        definition: IndicatorDefId::new("missing.workspace.def"),
        params: vec![2.0],
    };
    assert!(matches!(
        try_apply(cx, &invalid),
        Err(WorkspaceError::UnknownIndicator { index, id, .. })
            if index == custom_index && id == IndicatorId(5)
    ));
    check(cx);
    let mut invalid = before.clone();
    invalid.panes[0].kind = PaneKind::Indicator(IndicatorId(0));
    assert!(matches!(
        try_apply(cx, &invalid),
        Err(WorkspaceError::PaneMismatch { .. })
    ));
    check(cx);
    assert!(matches!(
        deserialize_workspace("{"),
        Err(WorkspaceError::Json(_))
    ));
    check(cx);
}

#[gpui::test]
fn skip_unknown_reports_and_applies_rest_atomically(cx: &mut TestAppContext) {
    let envelope = {
        let (source, cx) = rich_view(cx);
        capture(cx, &source)
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), rich_config(), Theme::dark(), cx)
    });
    draw(cx);
    view.update(cx, |view, cx| {
        view.replace_overlays(all_overlays().into_iter().take(1).collect(), cx)
            .expect("valid overlays");
        assert!(view.set_overlay_tool(Some(OverlayKind::Rect), cx));
        assert!(view.select_overlay(OverlayId(1), cx));
        assert!(view.set_overlay_locked(OverlayId(1), true, cx));
        assert!(view.open_param_dialog(IndicatorId(0), cx));
    });
    let plot = read(cx, &view, |view| {
        view.solved_layout().expect("solved after draw").panes[0].plot
    });
    view.update(cx, |view, cx| {
        assert!(view.handle_input_event(
            InputEvent::MouseMove {
                pos: CorePoint {
                    x: plot.left() + plot.width * 0.5,
                    y: plot.top() + plot.height * 0.5,
                },
                pressed: None,
            },
            cx,
        ));
    });
    assert!(read(cx, &view, |view| view.state().crosshair().is_some()));
    let series_before = read(cx, &view, series_summary);
    let viewport_before = read(cx, &view, |view| view.viewport());
    let locale_before = read(cx, &view, |view| view.locale());
    let hotkeys_before = read(cx, &view, |view| view.hotkeys().clone());
    let markers_before = read(cx, &view, |view| view.markers().to_vec());
    let before = capture(cx, &view);
    let revision = read(cx, &view, |view| view.state().revision());
    let history = read(cx, &view, |view| view.state().history_depth());
    let selection = read(cx, &view, |view| view.selected_overlay());
    let tool = read(cx, &view, |view| view.active_overlay_tool());
    let dialog_open = read(cx, &view, |view| view.param_dialog().is_some());
    assert!(dialog_open);
    let strict = RestoreOptions {
        strategy: RestoreStrategy::Strict,
    };
    let result = view.update(cx, |view, cx| apply_workspace(view, cx, &envelope, &strict));
    assert!(matches!(
        result,
        Err(WorkspaceError::UnknownIndicator {
            index: 5,
            id: IndicatorId(5),
            ..
        })
    ));
    assert_eq!(capture(cx, &view), before);
    assert_eq!(read(cx, &view, |view| view.state().revision()), revision);
    assert_eq!(
        read(cx, &view, |view| view.state().history_depth()),
        history
    );
    assert_eq!(read(cx, &view, |view| view.selected_overlay()), selection);
    assert_eq!(read(cx, &view, |view| view.active_overlay_tool()), tool);
    assert_eq!(
        read(cx, &view, |view| view.param_dialog().is_some()),
        dialog_open
    );
    assert!(read(cx, &view, |view| view.state().crosshair().is_some()));
    let options = RestoreOptions {
        strategy: RestoreStrategy::SkipUnknown,
    };
    let report = view
        .update(cx, |view, cx| {
            apply_workspace(view, cx, &envelope, &options)
        })
        .expect("skip-unknown applies");
    assert_eq!(report.skipped_indicators.len(), 1);
    let skipped = &report.skipped_indicators[0];
    assert_eq!(skipped.index, 5);
    assert_eq!(skipped.id, IndicatorId(5));
    assert_eq!(skipped.definition, Some(IndicatorDefId::new(CUSTOM_ID)));
    assert!(!skipped.reason.is_empty());
    let applied = capture(cx, &view);
    assert_eq!(applied.overlays, envelope.overlays);
    assert_eq!(applied.panes, envelope.panes);
    assert_eq!(applied.chart_style, envelope.chart_style);
    assert_eq!(applied.display, envelope.display);
    assert_eq!(applied.theme_overrides, envelope.theme_overrides);
    let expected: Vec<_> = envelope
        .indicators
        .iter()
        .filter(|indicator| indicator.id != IndicatorId(5))
        .cloned()
        .collect();
    assert_eq!(applied.indicators, expected);
    assert_eq!(read(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(read(cx, &view, |view| view.active_overlay_tool()), None);
    assert!(read(cx, &view, |view| view.param_dialog().is_none()));
    assert_eq!(read(cx, &view, |view| view.state().crosshair()), None);
    assert_eq!(read(cx, &view, |view| view.state().history_depth()), (0, 0));
    assert_eq!(read(cx, &view, series_summary), series_before);
    assert_eq!(read(cx, &view, |view| view.viewport()), viewport_before);
    assert_eq!(read(cx, &view, |view| view.locale()), locale_before);
    assert_eq!(
        read(cx, &view, |view| view.hotkeys().clone()),
        hotkeys_before
    );
    assert_eq!(
        read(cx, &view, |view| view.markers().to_vec()),
        markers_before
    );
}

#[gpui::test]
fn skipped_indicator_in_use_is_hard_error(cx: &mut TestAppContext) {
    let (layout, envelope) = {
        let (source, cx) = cx.add_window_view(|_window, cx| {
            KLineChartView::new(
                make_series(120),
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        });
        source
            .update(cx, |view, _| view.register_indicator(Arc::new(ProbeDef)))
            .expect("valid custom definition");
        source
            .update(cx, |view, cx| {
                view.create_registered_indicator_pane(
                    CustomIndicatorKey::new(CUSTOM_ID, [2.0]),
                    PaneInsert::End,
                    cx,
                )
            })
            .expect("custom indicator pane creates");
        draw(cx);
        let layout = read(cx, &source, |view| view.layout().clone());
        let envelope = capture(cx, &source);
        (layout, envelope)
    };
    assert_eq!(envelope.panes.len(), 2);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig {
                layout,
                indicators: Vec::new(),
                ..ChartConfig::single_pane()
            },
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let before = capture(cx, &view);
    let revision = read(cx, &view, |view| view.state().revision());
    let history = read(cx, &view, |view| view.state().history_depth());
    let strict = RestoreOptions {
        strategy: RestoreStrategy::Strict,
    };
    let result = view.update(cx, |view, cx| apply_workspace(view, cx, &envelope, &strict));
    assert!(matches!(
        result,
        Err(WorkspaceError::UnknownIndicator {
            index: 0,
            id: IndicatorId(0),
            ..
        })
    ));
    let options = RestoreOptions {
        strategy: RestoreStrategy::SkipUnknown,
    };
    let result = view.update(cx, |view, cx| {
        apply_workspace(view, cx, &envelope, &options)
    });
    match result {
        Err(WorkspaceError::SkippedIndicatorInUse { index, id, pane }) => {
            assert_eq!(index, 0);
            assert_eq!(id, IndicatorId(0));
            assert_eq!(pane, PaneId(1));
        }
        other => panic!(
            "expected SkippedIndicatorInUse, got {:?}",
            other.map(|_| ())
        ),
    }
    assert_eq!(capture(cx, &view), before);
    assert_eq!(read(cx, &view, |view| view.state().revision()), revision);
    assert_eq!(
        read(cx, &view, |view| view.state().history_depth()),
        history
    );
}

#[gpui::test]
fn restore_clears_edit_state_and_does_not_touch_data_or_viewport(cx: &mut TestAppContext) {
    let (view, cx) = rich_view(cx);
    let envelope = capture(cx, &view);
    let original_viewport = read(cx, &view, |view| view.viewport());
    let mut changed = original_viewport;
    changed.bar_width = (changed.bar_width * 1.25).clamp(2.0, 40.0);
    changed.right = (changed.right - 8.0).max(1.0);
    view.update(cx, |view, cx| view.set_viewport(changed, cx));
    draw(cx);
    let viewport_before = read(cx, &view, |view| view.viewport());
    assert_ne!(viewport_before, original_viewport);
    let series_before = read(cx, &view, series_summary);
    let locale_before = read(cx, &view, |view| view.locale());
    let hotkeys_before = read(cx, &view, |view| view.hotkeys().clone());
    let markers = vec![
        ChartMarker::new(
            MarkerId(1),
            MarkerAnchor::Bar {
                time_ms: (BASE_TS + 110 * STEP) as f64,
                side: MarkerSide::Above,
            },
            "事件 A",
        )
        .expect("valid marker")
        .with_detail(MarkerDetail {
            title: Some("事件 A 标题".to_owned()),
            summary: Some("摘要".to_owned()),
            lines: vec!["详情".to_owned()],
        }),
    ];
    view.update(cx, |view, cx| {
        view.replace_markers(markers.clone(), cx)
            .expect("valid markers");
    });
    draw(cx);
    let marker_pos =
        read(cx, &view, |view| marker_scene_position(view, "事件 A")).expect("marker renders");
    cx.simulate_mouse_move(
        point(px(marker_pos.0 as f32), px(marker_pos.1 as f32)),
        None,
        Modifiers::none(),
    );
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(1))
    );
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::Rect), cx));
        assert!(view.select_overlay(OverlayId(1), cx));
        assert!(view.set_overlay_locked(OverlayId(1), true, cx));
        assert!(view.open_param_dialog(IndicatorId(0), cx));
    });
    assert!(read(cx, &view, |view| view.param_dialog().is_some()));
    let plot = read(cx, &view, |view| {
        view.solved_layout().expect("solved layout").panes[0].plot
    });
    view.update(cx, |view, cx| {
        assert!(view.handle_input_event(
            InputEvent::MouseMove {
                pos: CorePoint {
                    x: plot.left() + plot.width * 0.5,
                    y: plot.top() + plot.height * 0.5,
                },
                pressed: None,
            },
            cx,
        ));
    });
    assert!(read(cx, &view, |view| view.state().crosshair().is_some()));
    assert!(read(cx, &view, |view| view.state().history_depth().0 > 0));
    let report = apply_strict(&view, cx, &envelope).expect("restore applies");
    assert!(report.skipped_indicators.is_empty());
    assert_eq!(read(cx, &view, |view| view.selected_overlay()), None);
    assert_eq!(read(cx, &view, |view| view.active_overlay_tool()), None);
    assert!(read(cx, &view, |view| view.param_dialog().is_none()));
    assert_eq!(read(cx, &view, |view| view.hovered_marker()), None);
    assert_eq!(read(cx, &view, |view| view.active_marker()), None);
    assert_eq!(read(cx, &view, |view| view.state().crosshair()), None);
    assert_eq!(read(cx, &view, |view| view.state().history_depth()), (0, 0));
    assert_eq!(capture(cx, &view), envelope);
    assert_eq!(read(cx, &view, series_summary), series_before);
    assert_eq!(read(cx, &view, |view| view.viewport()), viewport_before);
    assert_eq!(read(cx, &view, |view| view.locale()), locale_before);
    assert_eq!(
        read(cx, &view, |view| view.hotkeys().clone()),
        hotkeys_before
    );
    assert_eq!(read(cx, &view, |view| view.markers().to_vec()), markers);
    // 第二段：悬停/固定 Marker 状态同样在恢复时清空，宿主 markers 列表保留。
    draw(cx);
    let marker_pos = read(cx, &view, |view| marker_scene_position(view, "事件 A"))
        .expect("marker renders after restore");
    let at = point(px(marker_pos.0 as f32), px(marker_pos.1 as f32));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    assert_eq!(
        read(cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(1))
    );
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    assert_eq!(
        read(cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    let report = apply_strict(&view, cx, &envelope).expect("second restore applies");
    assert!(report.skipped_indicators.is_empty());
    assert_eq!(read(cx, &view, |view| view.hovered_marker()), None);
    assert_eq!(read(cx, &view, |view| view.active_marker()), None);
    assert_eq!(read(cx, &view, |view| view.markers().to_vec()), markers);
    assert_eq!(capture(cx, &view), envelope);
    assert_eq!(read(cx, &view, series_summary), series_before);
    assert_eq!(read(cx, &view, |view| view.viewport()), viewport_before);
    assert_eq!(read(cx, &view, |view| view.locale()), locale_before);
    assert_eq!(
        read(cx, &view, |view| view.hotkeys().clone()),
        hotkeys_before
    );
}

#[gpui::test]
fn workspace_restore_clears_history_and_emits_history_changed(cx: &mut TestAppContext) {
    let (view, cx) = rich_view(cx);
    let envelope = capture(cx, &view);
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_locked(OverlayId(1), true, cx));
    });
    assert_eq!(read(cx, &view, |view| view.history_depth()), (1, 0));
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    view.update(cx, |view, _| {
        view.subscribe_chart_events(move |event| {
            sink.lock().expect("events lock").push(event.clone());
        });
    });
    let report = apply_strict(&view, cx, &envelope).expect("restore applies");
    assert!(report.skipped_indicators.is_empty());
    assert_eq!(read(cx, &view, |view| view.history_depth()), (0, 0));
    assert!(!read(cx, &view, |view| view.can_undo()));
    assert!(!read(cx, &view, |view| view.can_redo()));
    let recorded = events.lock().expect("events lock").clone();
    let history: Vec<_> = recorded
        .iter()
        .filter_map(|event| match event {
            ChartEvent::HistoryChanged {
                can_undo,
                can_redo,
                undo_depth,
                redo_depth,
            } => Some((*can_undo, *can_redo, *undo_depth, *redo_depth)),
            _ => None,
        })
        .collect();
    assert_eq!(history, vec![(false, false, 0, 0)]);
    assert!(matches!(
        recorded.last(),
        Some(ChartEvent::HistoryChanged { .. })
    ));
}
