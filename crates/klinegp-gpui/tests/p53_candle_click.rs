#![cfg(feature = "gpui-test-support")]
//! P53 主图单击：CandleBarClicked 的 forming 下标、3px 阈值、右键与禁滚、
//! 非蜡烛/隐藏主图静默、高优先级表面与固定事件顺序表。

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent, ScrollSource,
    TestAppContext, TouchPhase, VisualTestContext, point, px,
};
use klinegp_core::indicator::IndicatorId;
use klinegp_core::{
    Bar, BoxFuture, ChartMarker, DataLoader, DataPoint, Interaction, Layer, LegendAction,
    LegendHit, LoadApply, LoadError, LoadKind, LoadRequest, LoadResponse, MARKER_BUBBLE_RADIUS,
    MarkerAnchor, MarkerDetail, MarkerId, MarkerSide, OverlayKind, PaneId, Period,
    Point as CorePoint, Prim, Rect, RequestTicket, Scene, SceneBuilder, Series, SolvedLayout,
    SymbolId, Theme, Tick, TickOutcome, build_legends, divider_at, index_to_x, x_to_index,
};
use klinegp_gpui::{
    ChartConfig, ChartEvent, ChartEventListener, KLineChartView, OverlayToolbarAction,
};

const SYMBOL: &str = "P53-CANDLE-CLICK";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let open = 100.0 + index as f64 * 0.35 + (index % 5) as f64 * 0.2;
            let close = open + if index.is_multiple_of(2) { 0.4 } else { -0.25 };
            Bar {
                ts: BASE_TS + index as i64 * STEP_MS,
                open,
                high: open.max(close) + 0.5,
                low: open.min(close) - 0.5,
                close,
                volume: 1000.0 + index as f64 * 15.0,
            }
        })
        .collect();
    Series::from_closed(SYMBOL, Period::Min1, bars).expect("valid deterministic series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn snapshot<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn take_events(events: &Arc<Mutex<Vec<ChartEvent>>>) -> Vec<ChartEvent> {
    std::mem::take(&mut *events.lock().expect("event capture lock"))
}

/// 永不完成的 loader：让最新页请求停在 Loading，测试用同步 apply_load_result 驱动替换路径。
struct PendingLoader;

impl DataLoader for PendingLoader {
    fn load(&self, _req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        Box::pin(std::future::pending())
    }
}

fn install_listener(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> (ChartEventListener, Arc<Mutex<Vec<ChartEvent>>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let listener = ChartEventListener::new().with_handler(move |event| {
        sink.lock().expect("event capture lock").push(event.clone());
    });
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, _| view.set_event_listener(listener.clone())) })
    );
    (listener, events)
}

fn open_view(
    cx: &mut TestAppContext,
    config: ChartConfig,
    count: usize,
) -> (Entity<KLineChartView>, &mut VisualTestContext) {
    cx.add_window_view(move |_window, cx| {
        KLineChartView::new(make_series(count), config, Theme::dark(), cx)
    })
}

fn click_config() -> ChartConfig {
    ChartConfig {
        bar_width: 20.0,
        ..ChartConfig::single_pane()
    }
}

fn screen_point(x: f64, y: f64) -> Point<Pixels> {
    point(px(x as f32), px(y as f32))
}

fn rect_center(rect: Rect) -> Point<Pixels> {
    screen_point(
        rect.left() + rect.width / 2.0,
        rect.top() + rect.height / 2.0,
    )
}

fn plot_center(plot: Rect) -> CorePoint {
    CorePoint {
        x: plot.left() + plot.width * 0.5,
        y: plot.top() + plot.height * 0.5,
    }
}

fn solved_layout(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> SolvedLayout {
    snapshot(cx, view, |view| {
        view.solved_layout()
            .expect("a draw must have cached a solved layout")
    })
}

/// 不预先移动鼠标的左键/右键按下-松开点击。
fn click_no_move(cx: &mut VisualTestContext, at: Point<Pixels>, button: MouseButton) {
    cx.simulate_mouse_down(at, button, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(at, button, Modifiers::none());
    draw(cx);
}

fn scroll_to_right(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) {
    let _ = cx.update(|_, cx| view.update(cx, |view, cx| view.scroll_to_real_time(cx)));
    draw(cx);
}

/// 指定主图蜡烛的点击坐标：x 四分之一像素对齐、y 为整数像素并位于主图 plot 中部。
fn target_click_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    target: usize,
) -> (f64, f64) {
    snapshot(cx, view, |view| {
        let bar = view.series().get(target).expect("target bar");
        let point = view
            .convert_to_pixel(PaneId(0), target as f64, bar.close)
            .expect("target pixel");
        let plot = view.solved_layout().expect("solved layout").panes[0].plot;
        (
            (point.x * 4.0).round() / 4.0,
            (plot.top() + plot.height * 0.5).round(),
        )
    })
}

/// 替换后的序列在给定像素点命中的主图蜡烛（必须有效，否则测试夹具失效）。
fn replaced_series_hit(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    position: CorePoint,
) -> (usize, Bar) {
    snapshot(cx, view, |view| {
        let raw = view
            .convert_from_pixel(PaneId(0), position)
            .expect("replacement geometry available")
            .index;
        let index = raw.round() as usize;
        let bar = view
            .series()
            .get(index)
            .unwrap_or_else(|| panic!("release point must hit a new-series candle: raw={raw}"));
        (index, bar)
    })
}

/// 在替换后的序列上重新点击同一位置必须仍能发射，证明释放点确实是有效主图蜡烛槽位。
fn assert_fresh_click_emits(
    cx: &mut VisualTestContext,
    events: &Arc<Mutex<Vec<ChartEvent>>>,
    at: Point<Pixels>,
    expected_index: usize,
    expected_bar: Bar,
) {
    click_no_move(cx, at, MouseButton::Left);
    let fresh = take_events(events);
    assert!(
        fresh.iter().any(|event| matches!(
            event,
            ChartEvent::CandleBarClicked { pane, data_index, bar }
                if *pane == PaneId(0)
                    && *data_index == expected_index
                    && *bar == expected_bar
        )),
        "a fresh click on the new series must still emit CandleBarClicked: {fresh:?}"
    );
}

fn event_names(events: &[ChartEvent]) -> Vec<&'static str> {
    events.iter().map(variant_name).collect()
}

fn variant_name(event: &ChartEvent) -> &'static str {
    match event {
        ChartEvent::VisibleRangeChanged { .. } => "VisibleRangeChanged",
        ChartEvent::CrosshairChanged { .. } => "CrosshairChanged",
        ChartEvent::OverlaysChanged { .. } => "OverlaysChanged",
        ChartEvent::SelectionChanged { .. } => "SelectionChanged",
        ChartEvent::OverlayToolChanged { .. } => "OverlayToolChanged",
        ChartEvent::MarkersChanged { .. } => "MarkersChanged",
        ChartEvent::MarkerInteractionChanged { .. } => "MarkerInteractionChanged",
        ChartEvent::RealtimeStatusChanged { .. } => "RealtimeStatusChanged",
        ChartEvent::PanesChanged { .. } => "PanesChanged",
        ChartEvent::ViewportAction { .. } => "ViewportAction",
        ChartEvent::CandleBarClicked { .. } => "CandleBarClicked",
        ChartEvent::PaneDividerDragged { .. } => "PaneDividerDragged",
        _ => "Unknown",
    }
}

fn legend_hits(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<LegendHit> {
    snapshot(cx, view, |view| {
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
}

fn toggle_hit(hits: &[LegendHit], id: IndicatorId, output: usize) -> Rect {
    hits.iter()
        .find(|hit| {
            hit.action
                == LegendAction::ToggleOutput {
                    indicator: id,
                    output,
                }
        })
        .expect("toggle legend hit")
        .rect
}

fn marker(id: u64, index: usize, side: MarkerSide, label: &str, with_detail: bool) -> ChartMarker {
    let marker = ChartMarker::new(
        MarkerId(id),
        MarkerAnchor::Bar {
            time_ms: (BASE_TS + index as i64 * STEP_MS) as f64,
            side,
        },
        label,
    )
    .expect("valid marker");
    if with_detail {
        marker.with_detail(MarkerDetail {
            title: Some(format!("{label} 标题")),
            summary: Some(format!("{label} 摘要")),
            lines: vec![format!("{label} 详情一"), format!("{label} 详情二")],
        })
    } else {
        marker
    }
}

fn marker_center(scene: &Scene, label: &str) -> (f64, f64) {
    scene
        .prims
        .iter()
        .find_map(|item| match (&item.prim, item.layer) {
            (Prim::Text { text, pos, .. }, Layer::Marker) if text.as_str() == label => {
                Some((pos.x, pos.y))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no marker bubble with label {label:?}"))
}

fn marker_bubble_rect(scene: &Scene, label: &str) -> Rect {
    let (cx, cy) = marker_center(scene, label);
    let contains = |rect: &Rect| {
        cx >= rect.left() && cx <= rect.right() && cy >= rect.top() && cy <= rect.bottom()
    };
    scene
        .prims
        .iter()
        .find_map(|item| match (&item.prim, item.layer) {
            (
                Prim::Quad {
                    rect,
                    corner_radius,
                    ..
                },
                Layer::Marker,
            ) if (corner_radius - MARKER_BUBBLE_RADIUS).abs() < 1e-9 && contains(rect) => {
                Some(*rect)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no marker bubble quad for {label:?}"))
}

#[gpui::test]
fn left_click_on_forming_candle_emits_crosshair_then_bar_click(cx: &mut TestAppContext) {
    let (view, vcx) = open_view(cx, click_config(), 120);
    draw(vcx);
    let tick = Tick {
        ts: BASE_TS + 120 * STEP_MS,
        price: 160.0,
        volume_delta: 10.0,
    };
    let outcome = vcx.update(|_, cx| view.update(cx, |view, _| view.push_tick(tick)));
    assert!(
        matches!(outcome, Ok(TickOutcome::StartedForming)),
        "a later tick must start a forming bar: {outcome:?}"
    );
    draw(vcx);
    scroll_to_right(vcx, &view);

    let (len, closed_len, bar) = snapshot(vcx, &view, |view| {
        let len = view.series().len();
        (
            len,
            view.series().len_closed(),
            view.series().get(len - 1).expect("forming bar"),
        )
    });
    let data_index = len - 1;
    assert!(
        closed_len < len,
        "the clicked bar must be the forming bar, closed={closed_len}, len={len}"
    );

    let at = snapshot(vcx, &view, |view| {
        let x = view
            .convert_to_pixel(PaneId(0), data_index as f64, bar.close)
            .expect("forming bar converts to a pixel")
            .x;
        let plot = view
            .solved_layout()
            .expect("solved layout after draw")
            .panes[0]
            .plot;
        screen_point(x, plot.top() + plot.height * 0.5)
    });

    let (_listener, events) = install_listener(vcx, &view);
    assert!(
        take_events(&events).is_empty(),
        "installing a listener must not replay history"
    );

    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(vcx);
    assert!(
        take_events(&events).is_empty(),
        "mouse down alone must not emit events"
    );
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(vcx);
    let emitted = take_events(&events);
    assert_eq!(
        emitted.len(),
        2,
        "up emits crosshair then candle click: {emitted:?}"
    );
    assert!(
        matches!(
            emitted[0],
            ChartEvent::CrosshairChanged { crosshair: Some(_) }
        ),
        "first event is CrosshairChanged: {emitted:?}"
    );
    let current = snapshot(vcx, &view, |view| {
        view.series().get(data_index).expect("current forming bar")
    });
    assert_eq!(bar, current, "event bar must equal the current series bar");
    assert_eq!(
        emitted[1],
        ChartEvent::CandleBarClicked {
            pane: PaneId(0),
            data_index,
            bar: current,
        },
        "second event carries pane, forming-inclusive index and current bar"
    );
    let ChartEvent::CandleBarClicked {
        bar: emitted_bar, ..
    } = &emitted[1]
    else {
        unreachable!("asserted variant above");
    };
    assert_eq!(
        (
            emitted_bar.ts,
            emitted_bar.open,
            emitted_bar.high,
            emitted_bar.low,
            emitted_bar.close,
            emitted_bar.volume,
        ),
        (
            current.ts,
            current.open,
            current.high,
            current.low,
            current.close,
            current.volume,
        ),
        "OHLCV must match the current forming bar"
    );
}

#[gpui::test]
fn click_threshold_button_and_disabled_scroll(cx: &mut TestAppContext) {
    // 3px 阈值内仍是点击。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        let target = snapshot(vcx, &view, |view| view.series().len() - 2);
        let (x, y, bar) = snapshot(vcx, &view, |view| {
            let bar = view.series().get(target).expect("target bar");
            let point = view
                .convert_to_pixel(PaneId(0), target as f64, bar.close)
                .expect("target pixel");
            let plot = view.solved_layout().expect("solved layout").panes[0].plot;
            (
                (point.x * 4.0).round() / 4.0,
                (plot.top() + plot.height * 0.5).round(),
                bar,
            )
        });
        let at = screen_point(x, y);
        let (_listener, events) = install_listener(vcx, &view);
        assert!(take_events(&events).is_empty());

        vcx.simulate_mouse_move(at, None, Modifiers::none());
        draw(vcx);
        let hover = take_events(&events);
        assert!(
            hover
                .iter()
                .any(|event| matches!(event, ChartEvent::CrosshairChanged { crosshair: Some(_) })),
            "hover must set the crosshair: {hover:?}"
        );
        for (label, px_x) in [("down", x), ("moved", x + 3.0)] {
            let index = snapshot(vcx, &view, |view| {
                view.convert_from_pixel(PaneId(0), CorePoint { x: px_x, y })
                    .expect("pixel maps to a coordinate")
                    .index
                    .round() as usize
            });
            assert_eq!(
                index, target,
                "{label} point must stay in the target candle slot"
            );
        }

        vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        draw(vcx);
        let _ = take_events(&events);
        vcx.simulate_mouse_move(
            screen_point(x + 3.0, y),
            Some(MouseButton::Left),
            Modifiers::none(),
        );
        draw(vcx);
        assert!(
            take_events(&events).is_empty(),
            "a move within the 3px threshold must not emit events"
        );
        vcx.simulate_mouse_up(
            screen_point(x + 3.0, y),
            MouseButton::Left,
            Modifiers::none(),
        );
        draw(vcx);
        assert_eq!(
            take_events(&events),
            vec![ChartEvent::CandleBarClicked {
                pane: PaneId(0),
                data_index: target,
                bar,
            }],
            "releasing within the threshold emits only CandleBarClicked"
        );
    }

    // 超过 3px 的拖动不是点击。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        let target = snapshot(vcx, &view, |view| view.series().len() - 2);
        let (x, y) = snapshot(vcx, &view, |view| {
            let bar = view.series().get(target).expect("target bar");
            let point = view
                .convert_to_pixel(PaneId(0), target as f64, bar.close)
                .expect("target pixel");
            let plot = view.solved_layout().expect("solved layout").panes[0].plot;
            (
                (point.x * 4.0).round() / 4.0,
                (plot.top() + plot.height * 0.5).round(),
            )
        });
        let (_listener, events) = install_listener(vcx, &view);
        assert!(take_events(&events).is_empty());
        let before_viewport = snapshot(vcx, &view, |view| view.viewport());
        let at = screen_point(x, y);
        vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        draw(vcx);
        vcx.simulate_mouse_move(
            screen_point(x + 4.0, y),
            Some(MouseButton::Left),
            Modifiers::none(),
        );
        draw(vcx);
        vcx.simulate_mouse_up(
            screen_point(x + 4.0, y),
            MouseButton::Left,
            Modifiers::none(),
        );
        draw(vcx);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "a drag beyond the threshold must not emit CandleBarClicked: {emitted:?}"
        );
        assert!(
            emitted.iter().all(|event| matches!(
                event,
                ChartEvent::VisibleRangeChanged { .. }
                    | ChartEvent::CrosshairChanged { .. }
                    | ChartEvent::ViewportAction { .. }
            )),
            "a drag may only emit viewport/crosshair events: {emitted:?}"
        );
        assert_ne!(
            snapshot(vcx, &view, |view| view.viewport()),
            before_viewport,
            "the drag must have panned the viewport"
        );
    }

    // 右键不是主图单击。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        let target = snapshot(vcx, &view, |view| view.series().len() - 2);
        let at = snapshot(vcx, &view, |view| {
            let bar = view.series().get(target).expect("target bar");
            let point = view
                .convert_to_pixel(PaneId(0), target as f64, bar.close)
                .expect("target pixel");
            let plot = view.solved_layout().expect("solved layout").panes[0].plot;
            screen_point(point.x, plot.top() + plot.height * 0.5)
        });
        let (_listener, events) = install_listener(vcx, &view);
        assert!(take_events(&events).is_empty());
        click_no_move(vcx, at, MouseButton::Right);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "right button must not emit CandleBarClicked: {emitted:?}"
        );
    }

    // scroll_enabled=false 不门控点击通知。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        assert!(
            vcx.update(|_, cx| view.update(cx, |view, _| view.set_scroll_enabled(false))),
            "disabling scroll must change the switch"
        );
        draw(vcx);
        let target = snapshot(vcx, &view, |view| view.series().len() - 2);
        let (x, y, bar) = snapshot(vcx, &view, |view| {
            let bar = view.series().get(target).expect("target bar");
            let point = view
                .convert_to_pixel(PaneId(0), target as f64, bar.close)
                .expect("target pixel");
            let plot = view.solved_layout().expect("solved layout").panes[0].plot;
            (
                (point.x * 4.0).round() / 4.0,
                (plot.top() + plot.height * 0.5).round(),
                bar,
            )
        });
        let (_listener, events) = install_listener(vcx, &view);
        assert!(take_events(&events).is_empty());
        click_no_move(vcx, screen_point(x, y), MouseButton::Left);
        let emitted = take_events(&events);
        let clicks: Vec<&ChartEvent> = emitted
            .iter()
            .filter(|event| matches!(event, ChartEvent::CandleBarClicked { .. }))
            .collect();
        assert_eq!(
            clicks.len(),
            1,
            "disabled scroll still emits one bar click: {emitted:?}"
        );
        assert_eq!(
            clicks[0],
            &ChartEvent::CandleBarClicked {
                pane: PaneId(0),
                data_index: target,
                bar,
            },
            "disabled scroll bar click carries pane, index and bar"
        );
    }
}

#[gpui::test]
fn non_candle_points_and_hidden_main_do_not_click(cx: &mut TestAppContext) {
    // 四 pane 默认布局：点击非主图 pane 不发。
    {
        let (view, vcx) = open_view(cx, ChartConfig::default(), 300);
        draw(vcx);
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        let solved = solved_layout(vcx, &view);
        let plot = solved
            .panes
            .iter()
            .find(|pane| pane.pane_id == PaneId(1))
            .expect("volume pane")
            .plot;
        let center = plot_center(plot);
        click_no_move(vcx, screen_point(center.x, center.y), MouseButton::Left);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "clicking a non-main pane must not emit CandleBarClicked: {emitted:?}"
        );
    }

    // 单 pane：右侧留白与价格轴不发。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        let (plot, len) = snapshot(vcx, &view, |view| {
            (
                view.solved_layout().expect("solved layout").panes[0].plot,
                view.series().len(),
            )
        });
        let y = plot.top() + plot.height * 0.5;
        let padding = CorePoint {
            x: plot.right() - 2.0,
            y,
        };
        let raw = snapshot(vcx, &view, |view| {
            view.convert_from_pixel(PaneId(0), padding)
                .expect("padding maps to a coordinate")
                .index
        });
        assert!(
            raw.round() >= len as f64,
            "right padding must map beyond the series: raw={raw}, len={len}"
        );
        click_no_move(vcx, screen_point(padding.x, padding.y), MouseButton::Left);
        let padding_events = take_events(&events);
        assert!(
            padding_events
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "right padding must not emit CandleBarClicked: {padding_events:?}"
        );
        let axis = CorePoint {
            x: plot.right() + 2.0,
            y,
        };
        click_no_move(vcx, screen_point(axis.x, axis.y), MouseButton::Left);
        let axis_events = take_events(&events);
        assert!(
            axis_events
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "price axis must not emit CandleBarClicked: {axis_events:?}"
        );
    }

    // 主图隐藏：最大化指标 pane 后，指标 pane 与原先主图坐标都不发。
    {
        let (view, vcx) = open_view(cx, ChartConfig::default(), 300);
        draw(vcx);
        let original_main = solved_layout(vcx, &view).panes[0].plot;
        let original_center = plot_center(original_main);
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        assert!(
            vcx.update(|_, cx| view.update(cx, |view, cx| {
                view.set_pane_maximized(Some(PaneId(2)), cx)
            })),
            "maximizing the indicator pane must change state"
        );
        draw(vcx);
        let solved = solved_layout(vcx, &view);
        assert_eq!(solved.panes.len(), 1, "maximized layout shows one pane");
        assert_eq!(solved.panes[0].pane_id, PaneId(2));
        let _ = take_events(&events);
        let metric_center = plot_center(solved.panes[0].plot);
        click_no_move(
            vcx,
            screen_point(metric_center.x, metric_center.y),
            MouseButton::Left,
        );
        let metric_events = take_events(&events);
        assert!(
            metric_events
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "maximized indicator pane must not emit CandleBarClicked: {metric_events:?}"
        );
        click_no_move(
            vcx,
            screen_point(original_center.x, original_center.y),
            MouseButton::Left,
        );
        let old_main_events = take_events(&events);
        assert!(
            old_main_events
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "hidden main chart coordinates must not emit CandleBarClicked: {old_main_events:?}"
        );
    }
}

#[gpui::test]
fn priority_surfaces_do_not_emit_bar_click(cx: &mut TestAppContext) {
    // 图例命中项。
    {
        let (view, vcx) = open_view(cx, ChartConfig::default(), 300);
        draw(vcx);
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        let hits = legend_hits(vcx, &view);
        let rect = toggle_hit(&hits, IndicatorId(0), 0);
        click_no_move(vcx, rect_center(rect), MouseButton::Left);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "legend click must not emit CandleBarClicked: {emitted:?}"
        );
        assert!(
            !snapshot(vcx, &view, |view| {
                view.indicators().is_visible(IndicatorId(0), 0)
            }),
            "legend click must still toggle the indicator output"
        );
    }

    // 穿过蜡烛的 Overlay 命中点。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        let (index_a, index_b) = (100usize, 110usize);
        let (bar_a, bar_b) = snapshot(vcx, &view, |view| {
            (
                view.series().get(index_a).expect("anchor bar a"),
                view.series().get(index_b).expect("anchor bar b"),
            )
        });
        let anchor_a = DataPoint {
            time_ms: (BASE_TS + index_a as i64 * STEP_MS) as f64,
            price: bar_a.close,
        };
        let anchor_b = DataPoint {
            time_ms: (BASE_TS + index_b as i64 * STEP_MS) as f64,
            price: bar_b.close,
        };
        let overlay = vcx
            .update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.create_overlay(OverlayKind::TrendLine, [anchor_a, anchor_b], cx)
                })
            })
            .expect("valid trend line");
        draw(vcx);
        let mid = snapshot(vcx, &view, |view| {
            let a = view
                .convert_to_pixel(PaneId(0), index_a as f64, bar_a.close)
                .expect("anchor a pixel");
            let b = view
                .convert_to_pixel(PaneId(0), index_b as f64, bar_b.close)
                .expect("anchor b pixel");
            CorePoint {
                x: (a.x + b.x) / 2.0,
                y: (a.y + b.y) / 2.0,
            }
        });
        assert!(
            snapshot(vcx, &view, |view| view.overlay_hit_at(mid).is_some()),
            "the chosen point must hit the overlay"
        );
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        click_no_move(vcx, screen_point(mid.x, mid.y), MouseButton::Left);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "overlay hit must not emit CandleBarClicked: {emitted:?}"
        );
        assert_eq!(
            snapshot(vcx, &view, |view| view.selected_overlay()),
            Some(overlay),
            "overlay click must still select the overlay"
        );
    }

    // 活动 Overlay 工具。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        assert!(
            vcx.update(|_, cx| view.update(cx, |view, cx| {
                view.set_overlay_tool(Some(OverlayKind::TrendLine), cx)
            })),
            "activating the trend line tool must change state"
        );
        draw(vcx);
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        let target = snapshot(vcx, &view, |view| view.series().len() - 2);
        let at = snapshot(vcx, &view, |view| {
            let bar = view.series().get(target).expect("target bar");
            let point = view
                .convert_to_pixel(PaneId(0), target as f64, bar.close)
                .expect("target pixel");
            let plot = view.solved_layout().expect("solved layout").panes[0].plot;
            screen_point(point.x, plot.top() + plot.height * 0.5)
        });
        click_no_move(vcx, at, MouseButton::Left);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "active overlay tool must not emit CandleBarClicked: {emitted:?}"
        );
        assert_eq!(
            snapshot(vcx, &view, |view| view.active_overlay_tool()),
            None,
            "the first mouse down consumes the one-shot drawing tool"
        );
        assert!(
            matches!(
                snapshot(vcx, &view, |view| view.interaction()),
                Interaction::DrawingOverlay { .. }
            ),
            "clicking the candle must still start the overlay drawing session"
        );
        assert_eq!(
            snapshot(vcx, &view, |view| view.overlays().len()),
            1,
            "the drawing session must have created the draft overlay"
        );
    }

    // 带详情的标记气泡。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        let markers = vec![marker(1, 110, MarkerSide::Above, "事件 A", true)];
        vcx.update(|_, cx| view.update(cx, |view, cx| view.replace_markers(markers, cx)))
            .expect("valid markers");
        draw(vcx);
        let scene = snapshot(vcx, &view, |view| {
            view.scene_for_tests().expect("scene cached after draw")
        });
        let bubble = marker_bubble_rect(&scene, "事件 A");
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        click_no_move(vcx, rect_center(bubble), MouseButton::Left);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "marker bubble click must not emit CandleBarClicked: {emitted:?}"
        );
        assert_eq!(
            snapshot(vcx, &view, |view| view.active_marker()),
            Some(MarkerId(1)),
            "marker bubble click must still pin the marker detail"
        );
    }

    // 工具栏按钮。
    {
        let config = ChartConfig {
            overlay_toolbar: true,
            ..click_config()
        };
        let (view, vcx) = open_view(cx, config, 120);
        draw(vcx);
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        let button = snapshot(vcx, &view, |view| {
            view.overlay_toolbar_button_rect(OverlayToolbarAction::Tool(OverlayKind::TrendLine))
        })
        .expect("toolbar button rect after draw");
        click_no_move(vcx, rect_center(button), MouseButton::Left);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "toolbar click must not emit CandleBarClicked: {emitted:?}"
        );
        assert_eq!(
            snapshot(vcx, &view, |view| view.active_overlay_tool()),
            Some(OverlayKind::TrendLine),
            "toolbar click must still activate the tool"
        );
    }

    // 参数弹窗打开时。
    {
        let (view, vcx) = open_view(cx, ChartConfig::default(), 300);
        draw(vcx);
        assert!(
            vcx.update(|_, cx| view.update(cx, |view, cx| {
                view.open_param_dialog(IndicatorId(0), cx)
            })),
            "opening the parameter dialog must succeed"
        );
        draw(vcx);
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        let plot = solved_layout(vcx, &view).panes[0].plot;
        let at = CorePoint {
            x: plot.left() + plot.width * 0.25,
            y: plot.top() + plot.height * 0.25,
        };
        click_no_move(vcx, screen_point(at.x, at.y), MouseButton::Left);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "param dialog open must not emit CandleBarClicked: {emitted:?}"
        );
        assert!(
            snapshot(vcx, &view, |view| view.param_dialog().is_some()),
            "the parameter dialog stays open"
        );
    }
}

#[gpui::test]
fn new_events_follow_the_documented_order_table(cx: &mut TestAppContext) {
    // 最大化非主 pane（先 hover 产生 crosshair）。
    {
        let (view, vcx) = open_view(cx, ChartConfig::default(), 300);
        draw(vcx);
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        let plot = solved_layout(vcx, &view).panes[0].plot;
        let hover = plot_center(plot);
        vcx.simulate_mouse_move(screen_point(hover.x, hover.y), None, Modifiers::none());
        draw(vcx);
        let hovered = take_events(&events);
        assert!(
            hovered
                .iter()
                .any(|event| matches!(event, ChartEvent::CrosshairChanged { crosshair: Some(_) })),
            "hover must establish a crosshair before maximizing: {hovered:?}"
        );
        assert!(
            vcx.update(|_, cx| view.update(cx, |view, cx| {
                view.set_pane_maximized(Some(PaneId(2)), cx)
            })),
            "maximizing must change state"
        );
        assert_eq!(
            event_names(&take_events(&events)),
            vec!["VisibleRangeChanged", "CrosshairChanged", "PanesChanged"],
            "maximize non-main pane order"
        );
    }

    // 分隔条拖动松开（无 hover、直接按下、有位移）。
    {
        let (view, vcx) = open_view(cx, ChartConfig::default(), 300);
        draw(vcx);
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        let solved = solved_layout(vcx, &view);
        let x = solved.panes[0].plot.left() + solved.panes[0].plot.width * 0.5;
        let boundary = (solved.panes[0].outer.bottom() + solved.panes[1].outer.top()) / 2.0;
        assert_eq!(
            divider_at(&solved, CorePoint { x, y: boundary }),
            Some(0),
            "the chosen point must hit divider 0"
        );
        let start = screen_point(x, boundary);
        vcx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        draw(vcx);
        assert!(
            take_events(&events).is_empty(),
            "starting a divider drag without transient changes emits nothing"
        );
        let moved = screen_point(x, boundary + 30.0);
        vcx.simulate_mouse_move(moved, Some(MouseButton::Left), Modifiers::none());
        draw(vcx);
        assert!(
            take_events(&events).is_empty(),
            "dragging a divider emits nothing before release"
        );
        vcx.simulate_mouse_up(moved, MouseButton::Left, Modifiers::none());
        draw(vcx);
        assert_eq!(
            event_names(&take_events(&events)),
            vec!["PanesChanged", "PaneDividerDragged"],
            "divider release order"
        );
    }

    // 滚轮（无 hover）。
    {
        let (view, vcx) = open_view(cx, ChartConfig::default(), 300);
        draw(vcx);
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        let plot = solved_layout(vcx, &view).panes[0].plot;
        let center = plot_center(plot);
        vcx.simulate_event(ScrollEvent {
            position: screen_point(center.x, center.y),
            delta: ScrollDelta::Lines(point(0.0, 3.0)),
            modifiers: Modifiers::none(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        });
        draw(vcx);
        assert_eq!(
            event_names(&take_events(&events)),
            vec!["VisibleRangeChanged", "ViewportAction"],
            "wheel order"
        );
    }

    // 主图按下/松开（不预先移动鼠标）。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        let data_index = snapshot(vcx, &view, |view| view.series().len() - 1);
        let at = snapshot(vcx, &view, |view| {
            let bar = view.series().get(data_index).expect("last bar");
            let x = view
                .convert_to_pixel(PaneId(0), data_index as f64, bar.close)
                .expect("last bar pixel")
                .x;
            let plot = view.solved_layout().expect("solved layout").panes[0].plot;
            screen_point(x, plot.top() + plot.height * 0.5)
        });
        let (_listener, events) = install_listener(vcx, &view);
        let _ = take_events(&events);
        vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        draw(vcx);
        vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        draw(vcx);
        assert_eq!(
            event_names(&take_events(&events)),
            vec!["CrosshairChanged", "CandleBarClicked"],
            "main press/release order"
        );
    }
}

#[gpui::test]
fn narrow_bar_click_across_slot_boundary_does_not_emit_bar_click(cx: &mut TestAppContext) {
    let config = ChartConfig {
        bar_width: 8.0,
        ..ChartConfig::single_pane()
    };
    let (view, vcx) = open_view(cx, config, 300);
    draw(vcx);
    scroll_to_right(vcx, &view);
    let (x_down, x_up, y, down_index, release_index) = snapshot(vcx, &view, |view| {
        let viewport = view.viewport();
        let plot = view.solved_layout().expect("solved layout").panes[0].plot;
        let len = view.series().len();
        let center_x = plot.left() + plot.width * 0.5;
        let target = (x_to_index(&viewport, center_x, plot).round() as usize).clamp(0, len - 2);
        let boundary = index_to_x(&viewport, target as f64 + 0.5, plot);
        // 四分之一像素对齐：按下在槽位边界左侧 0.5–0.75px，松开向右 2px（总距离 2px <= 3px）。
        let x_down = ((boundary * 4.0).floor() - 2.0) / 4.0;
        let x_up = x_down + 2.0;
        let down = x_to_index(&viewport, x_down, plot).round() as usize;
        let release = x_to_index(&viewport, x_up, plot).round() as usize;
        let y = (plot.top() + plot.height * 0.5).round();
        (x_down, x_up, y, down, release)
    });
    assert_eq!(
        down_index + 1,
        release_index,
        "press and release must round to neighboring candle slots"
    );
    let x_up_distance = x_up - x_down;
    assert!(
        (1.0..=3.0).contains(&x_up_distance),
        "inter-point distance is within the click threshold: {x_up_distance}"
    );
    let (_listener, events) = install_listener(vcx, &view);
    assert!(take_events(&events).is_empty());
    vcx.simulate_mouse_down(
        screen_point(x_down, y),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(vcx);
    let _ = take_events(&events);
    vcx.simulate_mouse_move(
        screen_point(x_up, y),
        Some(MouseButton::Left),
        Modifiers::none(),
    );
    draw(vcx);
    let moved = take_events(&events);
    assert!(
        moved
            .iter()
            .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
        "a move inside the threshold must not emit CandleBarClicked: {moved:?}"
    );
    vcx.simulate_mouse_up(screen_point(x_up, y), MouseButton::Left, Modifiers::none());
    draw(vcx);
    let emitted = take_events(&events);
    assert!(
        emitted
            .iter()
            .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
        "press and release rounding to different candle slots must not emit CandleBarClicked: {emitted:?}"
    );
}

#[gpui::test]
fn series_replacement_clears_in_flight_click_candidate(cx: &mut TestAppContext) {
    // set_data 替换序列。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        let target = snapshot(vcx, &view, |view| view.series().len() - 2);
        let (x, y) = target_click_point(vcx, &view, target);
        let at = screen_point(x, y);
        let (_listener, events) = install_listener(vcx, &view);
        assert!(take_events(&events).is_empty());
        vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        draw(vcx);
        let _ = take_events(&events);
        vcx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.set_data(make_series(120), cx);
            });
        });
        draw(vcx);
        let (expected_index, expected_bar) = replaced_series_hit(vcx, &view, CorePoint { x, y });
        let _ = take_events(&events);
        vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        draw(vcx);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "set_data must clear the in-flight click candidate: {emitted:?}"
        );
        assert_fresh_click_emits(vcx, &events, at, expected_index, expected_bar);
    }

    // load_latest 成功替换（LoadApply::Replaced）路径。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        let bars = snapshot(vcx, &view, |view| view.series().closed().to_vec());
        vcx.update(|_, cx| view.update(cx, |view, _| view.set_loader(Arc::new(PendingLoader))));
        let target = snapshot(vcx, &view, |view| view.series().len() - 2);
        let (x, y) = target_click_point(vcx, &view, target);
        let at = screen_point(x, y);
        let (_listener, events) = install_listener(vcx, &view);
        assert!(take_events(&events).is_empty());
        vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        draw(vcx);
        let _ = take_events(&events);
        assert!(vcx.update(|_, cx| view.update(cx, |view, cx| view.load_latest(cx))));
        let ticket = snapshot(vcx, &view, |view| RequestTicket {
            generation: view.loader_generation(),
            kind: LoadKind::Latest,
            request: LoadRequest {
                symbol: SymbolId(SYMBOL.to_owned()),
                period: Period::Min1,
                before_ts: None,
                limit: 16,
            },
        });
        let applied = vcx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.apply_load_result(
                    &ticket,
                    Ok(LoadResponse {
                        bars: bars.clone(),
                        turnover: None,
                        has_more_older: false,
                    }),
                    cx,
                )
            })
        });
        assert_eq!(
            applied,
            LoadApply::Replaced {
                has_more_older: false
            },
            "the latest response must replace the series"
        );
        draw(vcx);
        let (expected_index, expected_bar) = replaced_series_hit(vcx, &view, CorePoint { x, y });
        let _ = take_events(&events);
        vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        draw(vcx);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "LoadApply::Replaced must clear the in-flight click candidate: {emitted:?}"
        );
        assert_fresh_click_emits(vcx, &events, at, expected_index, expected_bar);
    }

    // switch_period 清空序列并经由 LoadApply::Replaced 替换（覆盖 switch_loaded）。
    {
        let (view, vcx) = open_view(cx, click_config(), 120);
        draw(vcx);
        scroll_to_right(vcx, &view);
        let bars = snapshot(vcx, &view, |view| view.series().closed().to_vec());
        vcx.update(|_, cx| view.update(cx, |view, _| view.set_loader(Arc::new(PendingLoader))));
        let target = snapshot(vcx, &view, |view| view.series().len() - 2);
        let (x, y) = target_click_point(vcx, &view, target);
        let at = screen_point(x, y);
        let (_listener, events) = install_listener(vcx, &view);
        assert!(take_events(&events).is_empty());
        vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        draw(vcx);
        let _ = take_events(&events);
        assert!(
            vcx.update(|_, cx| {
                view.update(cx, |view, cx| view.switch_period(Period::Min5, cx))
            })
        );
        draw(vcx);
        let ticket = snapshot(vcx, &view, |view| RequestTicket {
            generation: view.loader_generation(),
            kind: LoadKind::Latest,
            request: LoadRequest {
                symbol: SymbolId(SYMBOL.to_owned()),
                period: Period::Min5,
                before_ts: None,
                limit: 16,
            },
        });
        let applied = vcx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.apply_load_result(
                    &ticket,
                    Ok(LoadResponse {
                        bars: bars.clone(),
                        turnover: None,
                        has_more_older: false,
                    }),
                    cx,
                )
            })
        });
        assert_eq!(
            applied,
            LoadApply::Replaced {
                has_more_older: false
            },
            "the switched period response must replace the series"
        );
        draw(vcx);
        let (expected_index, expected_bar) = replaced_series_hit(vcx, &view, CorePoint { x, y });
        let _ = take_events(&events);
        vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        draw(vcx);
        let emitted = take_events(&events);
        assert!(
            emitted
                .iter()
                .all(|event| !matches!(event, ChartEvent::CandleBarClicked { .. })),
            "switch_loaded plus replacement must clear the in-flight click candidate: {emitted:?}"
        );
        assert_fresh_click_emits(vcx, &events, at, expected_index, expected_bar);
    }
}
