#![cfg(feature = "gpui-test-support")]
//! Task 7：`ChartLinkGroup` 句柄与成员关系（登记/去重/切换/释放清理/attach 不追溯同步）。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gpui::{
    AppContext, Context, Entity, IntoElement, Modifiers, ParentElement, Render, Styled,
    TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use klinegp_core::{
    Bar, CrosshairState, InputEvent, Key, Modifiers as CoreModifiers, PaneId, Period,
    Point as CorePoint, Rect, Series, Theme, Viewport, clamp_viewport, index_to_x, x_to_index,
};
use klinegp_gpui::{ChartConfig, ChartEvent, ChartEventListener, ChartLinkGroup, KLineChartView};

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
    Series::from_closed("LINK-GROUP", Period::Min1, bars).expect("valid deterministic series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

/// 不挂窗口的 View：测试释放语义时可真正回收实体（窗口 root 会保持强引用）。
fn unmounted_view(cx: &mut TestAppContext) -> Entity<KLineChartView> {
    cx.update(|cx| {
        cx.new(|cx| {
            KLineChartView::new(
                make_series(80),
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        })
    })
}

#[gpui::test]
fn set_link_group_attaches_and_is_idempotent(cx: &mut TestAppContext) {
    let view = unmounted_view(cx);
    let group = ChartLinkGroup::new();
    assert_eq!(group.member_count(), 0, "a fresh group has no members");

    let attached = cx.update(|cx| {
        view.update(cx, |view, cx| {
            assert!(
                view.link_group().is_none(),
                "a newly constructed view belongs to no group"
            );
            view.set_link_group(Some(group.clone()), cx)
        })
    });
    assert!(attached, "attaching an unlinked view changes membership");
    assert_eq!(group.member_count(), 1, "the view is registered once");
    assert!(
        cx.update(|cx| view.read_with(cx, |view, _| view.link_group().is_some())),
        "link_group() reflects the attached group"
    );

    let again =
        cx.update(|cx| view.update(cx, |view, cx| view.set_link_group(Some(group.clone()), cx)));
    assert!(!again, "setting the same shared group again is a no-op");
    assert_eq!(group.member_count(), 1, "same view is not registered twice");

    let other = unmounted_view(cx);
    assert!(
        cx.update(|cx| other.update(cx, |view, cx| view.set_link_group(Some(group.clone()), cx))),
        "a second view attaches to the same group"
    );
    assert_eq!(group.member_count(), 2, "both views are members");
}

#[gpui::test]
fn switching_groups_and_clearing_updates_membership(cx: &mut TestAppContext) {
    let view_a = unmounted_view(cx);
    let view_b = unmounted_view(cx);
    let first = ChartLinkGroup::new();
    let second = ChartLinkGroup::new();

    assert!(
        cx.update(|cx| view_a.update(cx, |view, cx| view.set_link_group(Some(first.clone()), cx))),
        "view_a joins the first group"
    );
    assert!(
        cx.update(|cx| view_b.update(cx, |view, cx| view.set_link_group(Some(second.clone()), cx))),
        "view_b joins the second group"
    );
    assert_eq!(first.member_count(), 1);
    assert_eq!(second.member_count(), 1);

    let switched =
        cx.update(|cx| view_a.update(cx, |view, cx| view.set_link_group(Some(second.clone()), cx)));
    assert!(switched, "switching to a different group returns true");
    assert_eq!(
        first.member_count(),
        0,
        "the old group drops the view on switch"
    );
    assert_eq!(second.member_count(), 2, "the new group holds both views");
    assert!(
        cx.update(|cx| view_a.read_with(cx, |view, _| view.link_group().is_some())),
        "the switched view keeps a group handle"
    );

    let cleared = cx.update(|cx| view_a.update(cx, |view, cx| view.set_link_group(None, cx)));
    assert!(cleared, "clearing an attached group returns true");
    assert_eq!(
        second.member_count(),
        1,
        "clearing removes only the cleared view"
    );
    assert!(
        cx.update(|cx| view_a.read_with(cx, |view, _| view.link_group().is_none())),
        "link_group() is None after clearing"
    );
    let cleared_again = cx.update(|cx| view_a.update(cx, |view, cx| view.set_link_group(None, cx)));
    assert!(
        !cleared_again,
        "clearing an already detached view is a no-op"
    );
    assert_eq!(second.member_count(), 1);

    let cleared_b = cx.update(|cx| view_b.update(cx, |view, cx| view.set_link_group(None, cx)));
    assert!(cleared_b, "view_b leaves the second group");
    assert_eq!(second.member_count(), 0, "the second group is empty");
    assert_eq!(first.member_count(), 0, "the first group stayed empty");
}

#[gpui::test]
fn dropped_view_is_pruned_without_panic(cx: &mut TestAppContext) {
    let survivor = unmounted_view(cx);
    let doomed = unmounted_view(cx);
    let group = ChartLinkGroup::new();

    assert!(
        cx.update(|cx| survivor.update(cx, |view, cx| view.set_link_group(Some(group.clone()), cx))),
        "survivor joins"
    );
    assert!(
        cx.update(|cx| doomed.update(cx, |view, cx| view.set_link_group(Some(group.clone()), cx))),
        "doomed view joins"
    );
    assert_eq!(group.member_count(), 2);

    drop(doomed);
    // GPUI 在下一次 App 更新时释放引用计数归零的实体并运行其 Drop。
    cx.update(|_| {});
    assert_eq!(
        group.member_count(),
        1,
        "the released member is lazily pruned and does not panic"
    );
    assert_eq!(group.member_count(), 1, "repeated pruning is stable");

    assert!(
        cx.update(|cx| survivor.update(cx, |view, cx| view.set_link_group(None, cx))),
        "the surviving view can still leave after pruning"
    );
    assert_eq!(group.member_count(), 0, "empty after the survivor leaves");
}

#[gpui::test]
fn clones_share_membership_and_attach_does_not_sync_state(cx: &mut TestAppContext) {
    let (view_a, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let view_b = cx.update(|_, cx| {
        cx.new(|cx| {
            KLineChartView::new(
                make_series(80),
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        })
    });

    let viewport_a = Viewport {
        right: 30.0,
        bar_width: 9.0,
        right_padding_ratio: 0.1,
    };
    let viewport_b = Viewport {
        right: 12.0,
        bar_width: 4.0,
        right_padding_ratio: 0.25,
    };
    cx.update(|_, cx| {
        view_a.update(cx, |view, cx| view.set_viewport(viewport_a, cx));
        view_b.update(cx, |view, cx| view.set_viewport(viewport_b, cx));
    });
    draw(cx);

    // 只在窗口视图上悬停出十字光标；view_b 没有 crosshair。
    let plot = cx.update(|_, cx| {
        view_a.read_with(cx, |view, _| {
            view.solved_layout()
                .expect("a draw must have cached a solved layout")
                .panes[0]
                .plot
        })
    });
    let at = point(
        px((plot.left() + plot.width * 0.5) as f32),
        px((plot.top() + plot.height * 0.5) as f32),
    );
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);

    let events: Arc<Mutex<Vec<ChartEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let listener = ChartEventListener::new().with_handler(move |event| {
        sink.lock().expect("event capture lock").push(event.clone());
    });
    cx.update(|_, cx| {
        view_a.update(cx, |view, _| {
            assert!(view.set_event_listener(listener.clone()));
        });
    });

    let state_a = cx.update(|_, cx| {
        view_a.read_with(cx, |view, _| (view.viewport(), view.state().crosshair()))
    });
    let state_b = cx.update(|_, cx| {
        view_b.read_with(cx, |view, _| (view.viewport(), view.state().crosshair()))
    });
    assert_ne!(
        state_a.0, state_b.0,
        "the two views start with distinct viewports"
    );
    assert!(
        state_a.1.is_some(),
        "hovering the window view must produce a crosshair"
    );
    assert!(state_b.1.is_none(), "view_b has no crosshair");

    let group = ChartLinkGroup::new();
    let handle = group.clone();
    cx.update(|_, cx| {
        assert!(
            view_a.update(cx, |view, cx| view.set_link_group(Some(group.clone()), cx)),
            "view_a joins through the original handle"
        );
        assert!(
            view_b.update(cx, |view, cx| view.set_link_group(Some(handle.clone()), cx)),
            "view_b joins through a clone"
        );
    });
    assert_eq!(group.member_count(), 2, "clones share one membership table");
    assert_eq!(
        handle.member_count(),
        2,
        "the cloned handle observes the same members"
    );
    assert!(
        events.lock().expect("event capture lock").is_empty(),
        "attach must not emit chart events"
    );

    let after_attach_a = cx.update(|_, cx| {
        view_a.read_with(cx, |view, _| (view.viewport(), view.state().crosshair()))
    });
    let after_attach_b = cx.update(|_, cx| {
        view_b.read_with(cx, |view, _| (view.viewport(), view.state().crosshair()))
    });
    assert_eq!(
        after_attach_a, state_a,
        "attach must not change view_a viewport or crosshair"
    );
    assert_eq!(
        after_attach_b, state_b,
        "attach must not change view_b viewport or crosshair"
    );
    assert_ne!(
        after_attach_a.0, after_attach_b.0,
        "attach performs no immediate viewport sync"
    );
    assert!(
        after_attach_a.1.is_some(),
        "view_a keeps its local crosshair"
    );
    assert!(
        after_attach_b.1.is_none(),
        "attach does not copy view_a crosshair onto view_b"
    );

    // 重绘也不得触发追溯同步。
    draw(cx);
    let after_draw_a = cx.update(|_, cx| {
        view_a.read_with(cx, |view, _| (view.viewport(), view.state().crosshair()))
    });
    let after_draw_b = cx.update(|_, cx| {
        view_b.read_with(cx, |view, _| (view.viewport(), view.state().crosshair()))
    });
    assert_eq!(
        after_draw_a, after_attach_a,
        "drawing keeps view_a unchanged"
    );
    assert_eq!(
        after_draw_b, after_attach_b,
        "drawing keeps view_b unchanged"
    );
}

// ---- Task 8: main-pane time-window viewport sync ----

fn make_period_series_from(period: Period, step_ms: i64, count: usize, start_ts: i64) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let open = 100.0 + index as f64 * 0.35 + (index % 5) as f64 * 0.2;
            let close = open + if index.is_multiple_of(2) { 0.4 } else { -0.25 };
            Bar {
                ts: start_ts + index as i64 * step_ms,
                open,
                high: open.max(close) + 0.5,
                low: open.min(close) - 0.5,
                close,
                volume: 1000.0 + index as f64 * 15.0,
            }
        })
        .collect();
    Series::from_closed("LINK-GROUP", period, bars).expect("valid deterministic series")
}

fn make_period_series(period: Period, step_ms: i64, count: usize) -> Series {
    make_period_series_from(period, step_ms, count, BASE_TS)
}

/// 测试根视图：把多个图表作为子元素放进同一个窗口，`draw` 才能一次性建立各 View 的布局。
/// `None` 宽度表示 `flex_1`（随窗口宽度变化），`Some` 是固定宽度。
struct LinkHost {
    views: Vec<(Entity<KLineChartView>, Option<f32>)>,
}

impl Render for LinkHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = div().flex().size_full();
        for (view, width) in &self.views {
            let child = div().h_full().child(view.clone());
            let child = match width {
                Some(width) => child.w(px(*width)).flex_none(),
                None => child.flex_1(),
            };
            row = row.child(child);
        }
        row
    }
}

fn link_host(
    cx: &mut TestAppContext,
    specs: Vec<(Series, ChartConfig, Option<f32>)>,
) -> (Vec<Entity<KLineChartView>>, &mut VisualTestContext) {
    let created: Rc<RefCell<Vec<Entity<KLineChartView>>>> = Rc::new(RefCell::new(Vec::new()));
    let record = Rc::clone(&created);
    let (_, cx) = cx.add_window_view(move |_window, cx| {
        let views = specs
            .into_iter()
            .map(|(series, config, width)| {
                let view = cx.new(|cx| KLineChartView::new(series, config, Theme::dark(), cx));
                record.borrow_mut().push(view.clone());
                (view, width)
            })
            .collect();
        LinkHost { views }
    });
    let views = created.borrow().clone();
    (views, cx)
}

fn main_plot(view: &Entity<KLineChartView>, cx: &mut VisualTestContext) -> Option<Rect> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout()?
                .panes
                .into_iter()
                .find(|pane| pane.pane_id == PaneId(0))
                .map(|pane| pane.plot)
        })
    })
}

/// 独立于实现计算主 pane 当前可见时间窗口：`x_to_index(viewport, plot 左右边界)` → `float_index_to_time`。
fn visible_window(view: &Entity<KLineChartView>, cx: &mut VisualTestContext) -> Option<(f64, f64)> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let plot = view
                .solved_layout()?
                .panes
                .into_iter()
                .find(|pane| pane.pane_id == PaneId(0))?
                .plot;
            if !plot.is_valid() {
                return None;
            }
            let viewport = view.viewport();
            let left = x_to_index(&viewport, plot.left(), plot);
            let right = x_to_index(&viewport, plot.right(), plot);
            let t_left = view.series().float_index_to_time(left)?;
            let t_right = view.series().float_index_to_time(right)?;
            (t_left.is_finite() && t_right.is_finite() && t_right > t_left)
                .then_some((t_left, t_right))
        })
    })
}

fn viewport_of(view: &Entity<KLineChartView>, cx: &mut VisualTestContext) -> Viewport {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()))
}

fn attach(cx: &mut VisualTestContext, views: &[&Entity<KLineChartView>], group: &ChartLinkGroup) {
    cx.update(|_, cx| {
        for view in views {
            assert!(
                view.update(cx, |view, cx| view.set_link_group(Some(group.clone()), cx)),
                "view joins the link group"
            );
        }
    });
}

fn listen(
    view: &Entity<KLineChartView>,
    cx: &mut VisualTestContext,
) -> Arc<Mutex<Vec<ChartEvent>>> {
    let events: Arc<Mutex<Vec<ChartEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let listener = ChartEventListener::new().with_handler(move |event| {
        sink.lock().expect("event capture lock").push(event.clone());
    });
    cx.update(|_, cx| {
        view.update(cx, |view, _| {
            assert!(view.set_event_listener(listener));
        });
    });
    events
}

fn take_events(events: &Arc<Mutex<Vec<ChartEvent>>>) -> Vec<ChartEvent> {
    std::mem::take(&mut *events.lock().expect("event capture lock"))
}

fn visible_range_events(events: &[ChartEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, ChartEvent::VisibleRangeChanged { .. }))
        .count()
}

fn viewport_action_events(events: &[ChartEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, ChartEvent::ViewportAction { .. }))
        .count()
}

fn assert_windows_close(actual: (f64, f64), expected: (f64, f64), tolerance_ms: f64, label: &str) {
    assert!(
        (actual.0 - expected.0).abs() <= tolerance_ms
            && (actual.1 - expected.1).abs() <= tolerance_ms,
        "{label}: window {actual:?} differs from {expected:?} by more than {tolerance_ms} ms"
    );
}

#[gpui::test]
fn linked_views_share_time_window_same_period(cx: &mut TestAppContext) {
    let source_series = make_period_series(Period::Min1, STEP_MS, 80);
    let target_series = make_period_series(Period::Min1, STEP_MS, 80);
    let target_data = target_series.clone();
    let source_config = ChartConfig {
        bar_width: 8.0,
        ..ChartConfig::single_pane()
    };
    let target_config = ChartConfig {
        bar_width: 4.0,
        right_padding_ratio: 0.15,
        ..ChartConfig::single_pane()
    };
    let (views, cx) = link_host(
        cx,
        vec![
            (source_series, source_config, Some(600.0)),
            (target_series, target_config, Some(380.0)),
        ],
    );
    let (source, target) = (&views[0], &views[1]);
    draw(cx);
    let source_plot = main_plot(source, cx).expect("source main plot");
    let target_plot = main_plot(target, cx).expect("target main plot");
    assert_ne!(
        source_plot.width, target_plot.width,
        "the views have different widths"
    );

    let group = ChartLinkGroup::new();
    attach(cx, &[source, target], &group);
    let before_source = visible_window(source, cx).expect("source window before sync");
    let before_target = visible_window(target, cx).expect("target window before sync");
    assert_ne!(
        before_source, before_target,
        "attach does not sync existing viewports"
    );

    let viewport = Viewport {
        right: 50.0,
        bar_width: 9.0,
        right_padding_ratio: 0.1,
    };
    cx.update(|_, cx| source.update(cx, |view, cx| view.set_viewport(viewport, cx)));
    draw(cx);

    let source_window = visible_window(source, cx).expect("source window after set_viewport");
    let target_window = visible_window(target, cx).expect("target window after sync");
    assert_ne!(source_window, before_source, "the source window changed");
    assert_ne!(target_window, before_target, "the target window followed");
    assert_windows_close(target_window, source_window, 1.0, "same-period link");

    // target bar_width/right match the translation of the source window on target plot series.
    let target_viewport = viewport_of(target, cx);
    let j_left = target_data
        .time_to_float_index(source_window.0)
        .expect("target left index");
    let j_right = target_data
        .time_to_float_index(source_window.1)
        .expect("target right index");
    let expected_bar_width = target_plot.width / (j_right - j_left);
    assert!(
        (target_viewport.right - j_right).abs() < 1e-9,
        "target right = {j_right}: {target_viewport:?}"
    );
    assert!(
        (target_viewport.bar_width - expected_bar_width).abs() < 1e-9,
        "target bar_width = {expected_bar_width}: {target_viewport:?}"
    );
    assert_eq!(
        target_viewport.right_padding_ratio, 0.15,
        "target keeps its own right padding ratio"
    );
}

#[gpui::test]
fn cross_period_link_maps_by_timestamps(cx: &mut TestAppContext) {
    let source_series = make_period_series(Period::Min1, STEP_MS, 80);
    let target_series = make_period_series(Period::Min5, STEP_MS * 5, 20);
    let target_data = target_series.clone();
    let (views, cx) = link_host(
        cx,
        vec![
            (source_series, ChartConfig::single_pane(), Some(600.0)),
            (target_series, ChartConfig::single_pane(), Some(420.0)),
        ],
    );
    let (source, target) = (&views[0], &views[1]);
    draw(cx);
    let target_plot = main_plot(target, cx).expect("target main plot");
    let group = ChartLinkGroup::new();
    attach(cx, &[source, target], &group);
    let before_target = visible_window(target, cx).expect("target window before sync");

    let viewport = Viewport {
        right: 41.3,
        bar_width: 11.0,
        right_padding_ratio: 0.08,
    };
    cx.update(|_, cx| source.update(cx, |view, cx| view.set_viewport(viewport, cx)));
    draw(cx);

    let source_window = visible_window(source, cx).expect("source window after set_viewport");
    let target_window = visible_window(target, cx).expect("target window after sync");
    assert_ne!(target_window, before_target, "the 5m target moved");
    assert_windows_close(target_window, source_window, 1.0, "cross-period link");

    let target_viewport = viewport_of(target, cx);
    let j_left = target_data
        .time_to_float_index(source_window.0)
        .expect("target left index");
    let j_right = target_data
        .time_to_float_index(source_window.1)
        .expect("target right index");
    assert!(
        j_left.fract() != 0.0 && j_right.fract() != 0.0,
        "5m indices are interpolated, not snapped: {j_left}, {j_right}"
    );
    assert!(
        (target_viewport.right - j_right).abs() < 1e-9,
        "target right = mapped right index {j_right}: {target_viewport:?}"
    );
    assert!(
        (target_viewport.bar_width - target_plot.width / (j_right - j_left)).abs() < 1e-9,
        "target bar_width spans the mapped 5m index range: {target_viewport:?}"
    );
    assert_eq!(target_viewport.right_padding_ratio, 0.08);
}

#[gpui::test]
fn target_without_layout_or_invalid_range_skips_without_state_change(cx: &mut TestAppContext) {
    let source_series = make_period_series(Period::Min1, STEP_MS, 80);
    let healthy_series = make_period_series(Period::Min1, STEP_MS, 80);
    let daily_series = make_period_series(Period::Day1, 86_400_000, 40);
    let (views, cx) = link_host(
        cx,
        vec![
            (source_series, ChartConfig::single_pane(), Some(560.0)),
            (healthy_series, ChartConfig::single_pane(), Some(320.0)),
            (daily_series, ChartConfig::single_pane(), Some(300.0)),
        ],
    );
    let (source, healthy, daily) = (&views[0], &views[1], &views[2]);
    // Never drawn: no solved layout / main plot, so syncing must skip it.
    let unlaid = cx.update(|_, cx| {
        cx.new(|cx| {
            KLineChartView::new(
                make_period_series(Period::Min1, STEP_MS, 80),
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        })
    });
    draw(cx);
    assert!(
        main_plot(daily, cx).is_some(),
        "the daily view has a layout"
    );
    assert!(
        main_plot(&unlaid, cx).is_none(),
        "the unlaid view has no main plot"
    );

    let group = ChartLinkGroup::new();
    attach(cx, &[source, healthy, daily, &unlaid], &group);
    let healthy_events = listen(healthy, cx);
    let daily_events = listen(daily, cx);
    let unlaid_events = listen(&unlaid, cx);

    let healthy_before = viewport_of(healthy, cx);
    let healthy_window_before = visible_window(healthy, cx).expect("healthy window before");
    let daily_before = viewport_of(daily, cx);
    let daily_window_before = visible_window(daily, cx).expect("daily window before");
    let unlaid_before = viewport_of(&unlaid, cx);

    let viewport = Viewport {
        right: 55.0,
        bar_width: 9.0,
        right_padding_ratio: 0.08,
    };
    cx.update(|_, cx| source.update(cx, |view, cx| view.set_viewport(viewport, cx)));
    draw(cx);

    // The healthy member still synchronizes in the same round.
    let source_window = visible_window(source, cx).expect("source window");
    let healthy_window = visible_window(healthy, cx).expect("healthy window after");
    assert_ne!(
        viewport_of(healthy, cx),
        healthy_before,
        "healthy member synced"
    );
    assert_ne!(healthy_window, healthy_window_before);
    assert_windows_close(healthy_window, source_window, 1.0, "healthy member link");
    let healthy_events_taken = take_events(&healthy_events);
    assert_eq!(
        visible_range_events(&healthy_events_taken),
        1,
        "healthy member emits one VisibleRangeChanged: {healthy_events_taken:?}"
    );
    assert_eq!(
        viewport_action_events(&healthy_events_taken),
        0,
        "linked application emits no ViewportAction: {healthy_events_taken:?}"
    );

    // The daily target's translated bar_width would exceed MAX_BAR_WIDTH: skip without state change.
    assert_eq!(
        viewport_of(daily, cx),
        daily_before,
        "out-of-range target keeps its viewport"
    );
    assert_eq!(
        visible_window(daily, cx).expect("daily window after"),
        daily_window_before,
        "out-of-range target keeps its window"
    );
    assert!(
        take_events(&daily_events).is_empty(),
        "out-of-range target emits no events"
    );

    // The never-drawn target has no main pane plot: skip without state change or panic.
    assert_eq!(
        viewport_of(&unlaid, cx),
        unlaid_before,
        "target without layout keeps its viewport"
    );
    assert!(visible_window(&unlaid, cx).is_none());
    assert!(
        take_events(&unlaid_events).is_empty(),
        "target without layout emits no events"
    );
}

#[gpui::test]
fn target_data_boundary_clamps_and_does_not_feedback(cx: &mut TestAppContext) {
    let source_series = make_period_series(Period::Min1, STEP_MS, 80);
    let target_series = make_period_series(Period::Min1, STEP_MS, 20);
    let target_data = target_series.clone();
    let (views, cx) = link_host(
        cx,
        vec![
            (source_series, ChartConfig::single_pane(), Some(600.0)),
            (target_series, ChartConfig::single_pane(), Some(360.0)),
        ],
    );
    let (source, target) = (&views[0], &views[1]);
    draw(cx);
    let target_plot = main_plot(target, cx).expect("target main plot");
    let group = ChartLinkGroup::new();
    attach(cx, &[source, target], &group);

    let source_events = listen(source, cx);
    let target_events = listen(target, cx);
    let target_before = viewport_of(target, cx);

    let viewport = Viewport {
        right: 30.0,
        bar_width: 9.0,
        right_padding_ratio: 0.08,
    };
    cx.update(|_, cx| source.update(cx, |view, cx| view.set_viewport(viewport, cx)));
    draw(cx);

    let source_window = visible_window(source, cx).expect("source window");
    let target_viewport = viewport_of(target, cx);
    let target_window = visible_window(target, cx).expect("target window");
    assert_ne!(target_viewport, target_before, "target viewport updated");
    assert!(
        target_window != source_window,
        "target window is clamped to its data boundary, not copied: source {source_window:?}, target {target_window:?}"
    );
    let target_first = BASE_TS as f64;
    let target_last = (BASE_TS + 19 * STEP_MS) as f64;
    assert!(
        source_window.0 < target_first,
        "source window starts before the target's first bar"
    );
    assert!(
        source_window.1 > target_last,
        "source window ends after the target's last bar"
    );

    // The target result equals clamp_viewport of the raw translated viewport.
    let j_left = target_data
        .time_to_float_index(source_window.0)
        .expect("target left index");
    let j_right = target_data
        .time_to_float_index(source_window.1)
        .expect("target right index");
    let raw = Viewport {
        right: j_right,
        bar_width: target_plot.width / (j_right - j_left),
        right_padding_ratio: 0.08,
    };
    let expected = clamp_viewport(raw, target_data.len(), target_plot.width);
    assert!(
        (target_viewport.right - expected.right).abs() < 1e-9,
        "target right is the data-boundary clamp {}: {target_viewport:?}",
        expected.right
    );
    assert!(
        (target_viewport.bar_width - expected.bar_width).abs() < 1e-9,
        "target bar_width follows the clamp: {target_viewport:?}"
    );
    assert!(
        target_viewport.right < j_right,
        "raw right {j_right} was clamped to {}",
        target_viewport.right
    );

    let source_events_taken = take_events(&source_events);
    assert_eq!(
        visible_range_events(&source_events_taken),
        1,
        "source emits one VisibleRangeChanged for its local change: {source_events_taken:?}"
    );
    assert_eq!(
        viewport_action_events(&source_events_taken),
        0,
        "set_viewport emits no ViewportAction: {source_events_taken:?}"
    );
    let target_events_taken = take_events(&target_events);
    assert_eq!(
        visible_range_events(&target_events_taken),
        1,
        "target emits exactly one VisibleRangeChanged: {target_events_taken:?}"
    );
    assert_eq!(
        viewport_action_events(&target_events_taken),
        0,
        "linked application emits no ViewportAction: {target_events_taken:?}"
    );
    assert_eq!(
        target_events_taken.len(),
        1,
        "target emits no other event: {target_events_taken:?}"
    );

    // A redraw must not feed the clamped target window back to the source.
    let source_viewport_after = viewport_of(source, cx);
    let target_viewport_after = viewport_of(target, cx);
    draw(cx);
    assert_eq!(
        viewport_of(source, cx),
        source_viewport_after,
        "no feedback rewrites the source viewport"
    );
    assert_eq!(
        viewport_of(target, cx),
        target_viewport_after,
        "target stays stable after redraw"
    );
    assert!(
        take_events(&source_events).is_empty(),
        "no extra source event on redraw"
    );
    assert!(
        take_events(&target_events).is_empty(),
        "no extra target event on redraw"
    );
}

#[gpui::test]
fn resize_triggers_resync_of_time_window(cx: &mut TestAppContext) {
    // Pair A: flexible source + fixed target, so resizing the window changes only the source plot.
    // Pair B: fixed multi-pane source + fixed target, for maximize/restore layout changes.
    let a_source = make_period_series(Period::Min1, STEP_MS, 80);
    let a_target = make_period_series(Period::Min1, STEP_MS, 80);
    let b_source = make_period_series(Period::Min1, STEP_MS, 80);
    let b_target = make_period_series(Period::Min1, STEP_MS, 80);
    let (views, cx) = link_host(
        cx,
        vec![
            (a_source, ChartConfig::single_pane(), None),
            (a_target, ChartConfig::single_pane(), Some(320.0)),
            (b_source, ChartConfig::default(), Some(420.0)),
            (b_target, ChartConfig::single_pane(), Some(360.0)),
        ],
    );
    let (a_source, a_target, b_source, b_target) = (&views[0], &views[1], &views[2], &views[3]);
    draw(cx);
    let a_source_plot_before = main_plot(a_source, cx).expect("pair A source plot");
    let a_target_plot_before = main_plot(a_target, cx).expect("pair A target plot");
    assert!(
        main_plot(b_source, cx).is_some(),
        "pair B source has a layout"
    );

    let group_a = ChartLinkGroup::new();
    attach(cx, &[a_source, a_target], &group_a);
    let group_b = ChartLinkGroup::new();
    attach(cx, &[b_source, b_target], &group_b);

    let a_source_before = visible_window(a_source, cx).expect("pair A source window before");
    let a_target_before = visible_window(a_target, cx).expect("pair A target window before");
    let a_target_vp_before = viewport_of(a_target, cx);
    let a_target_events = listen(a_target, cx);

    cx.simulate_resize(size(px(1400.0), px(700.0)));
    draw(cx);

    let a_source_plot_after = main_plot(a_source, cx).expect("pair A source plot after resize");
    let a_target_plot_after = main_plot(a_target, cx).expect("pair A target plot after resize");
    assert!(
        a_source_plot_after.width < a_source_plot_before.width,
        "the source plot narrowed ({:?} -> {:?})",
        a_source_plot_before.width,
        a_source_plot_after.width
    );
    assert_eq!(
        a_target_plot_after.width, a_target_plot_before.width,
        "the target plot width is fixed"
    );
    let a_source_after = visible_window(a_source, cx).expect("pair A source window after");
    let a_target_after = visible_window(a_target, cx).expect("pair A target window after");
    assert_ne!(
        a_source_after, a_source_before,
        "resize changed the source window"
    );
    assert_ne!(
        viewport_of(a_target, cx),
        a_target_vp_before,
        "the target viewport was resynced"
    );
    assert_ne!(a_target_after, a_target_before);
    assert_windows_close(a_target_after, a_source_after, 1.0, "resize resync");
    let events = take_events(&a_target_events);
    assert_eq!(
        visible_range_events(&events),
        1,
        "the resized target emits one VisibleRangeChanged: {events:?}"
    );
    assert_eq!(
        viewport_action_events(&events),
        0,
        "resize resync emits no ViewportAction: {events:?}"
    );
    assert_eq!(
        events.len(),
        1,
        "no extra target events on resize: {events:?}"
    );

    let a_source_vp = viewport_of(a_source, cx);
    draw(cx);
    assert_eq!(
        viewport_of(a_source, cx),
        a_source_vp,
        "a further redraw does not feed the target state back"
    );
    assert!(
        take_events(&a_target_events).is_empty(),
        "no extra target event after the resync redraw"
    );

    // Pair B: maximizing a non-main pane hides the source main pane (no broadcast);
    // restoring it changes the source's visible window again and resyncs the target.
    let b_source_before = visible_window(b_source, cx).expect("pair B source window before");
    let b_target_before = visible_window(b_target, cx).expect("pair B target window before");
    let b_target_vp_before = viewport_of(b_target, cx);
    assert_ne!(
        b_source_before, b_target_before,
        "pair B starts from different windows"
    );
    assert!(cx.update(|_, cx| {
        b_source.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(2)), cx))
    }));
    draw(cx);
    assert!(
        main_plot(b_source, cx).is_none(),
        "maximizing another pane hides the source main pane"
    );
    assert_eq!(
        viewport_of(b_target, cx),
        b_target_vp_before,
        "a source without a main pane does not broadcast"
    );
    assert_eq!(visible_window(b_target, cx), Some(b_target_before));

    assert!(
        cx.update(|_, cx| { b_source.update(cx, |view, cx| view.set_pane_maximized(None, cx)) })
    );
    draw(cx);
    assert!(
        main_plot(b_source, cx).is_some(),
        "restoring brings the source main pane back"
    );
    let b_source_restored = visible_window(b_source, cx).expect("pair B source window restored");
    let b_target_after = visible_window(b_target, cx).expect("pair B target window after");
    assert_ne!(
        viewport_of(b_target, cx),
        b_target_vp_before,
        "restoring the source main pane resyncs the target"
    );
    assert_windows_close(
        b_target_after,
        b_source_restored,
        1.0,
        "maximize/restore resync",
    );
}

#[gpui::test]
fn detach_or_switch_stops_viewport_sync(cx: &mut TestAppContext) {
    let source_series = make_period_series(Period::Min1, STEP_MS, 80);
    let first_series = make_period_series(Period::Min1, STEP_MS, 80);
    let second_series = make_period_series(Period::Min1, STEP_MS, 80);
    let (views, cx) = link_host(
        cx,
        vec![
            (source_series, ChartConfig::single_pane(), Some(560.0)),
            (first_series, ChartConfig::single_pane(), Some(320.0)),
            (second_series, ChartConfig::single_pane(), Some(320.0)),
        ],
    );
    let (source, first, second) = (&views[0], &views[1], &views[2]);
    draw(cx);
    let group_one = ChartLinkGroup::new();
    let group_two = ChartLinkGroup::new();
    attach(cx, &[source, first], &group_one);
    attach(cx, &[second], &group_two);

    let first_before = visible_window(first, cx).expect("first window before");
    let second_before = visible_window(second, cx).expect("second window before");
    let first_vp_before = viewport_of(first, cx);
    let second_vp_before = viewport_of(second, cx);

    // Detach the source: local changes no longer reach the old member.
    cx.update(|_, cx| {
        assert!(source.update(cx, |view, cx| view.set_link_group(None, cx)));
    });
    let viewport_one = Viewport {
        right: 45.0,
        bar_width: 9.0,
        right_padding_ratio: 0.08,
    };
    cx.update(|_, cx| source.update(cx, |view, cx| view.set_viewport(viewport_one, cx)));
    draw(cx);
    assert_eq!(
        viewport_of(first, cx),
        first_vp_before,
        "detached old member keeps its viewport"
    );
    assert_eq!(
        visible_window(first, cx),
        Some(first_before),
        "detached old member keeps its window"
    );
    assert_eq!(
        viewport_of(second, cx),
        second_vp_before,
        "the unrelated group is untouched by detach"
    );
    assert_eq!(group_one.member_count(), 1, "source left the old group");

    // Switch the source into the other group: only its new member follows.
    cx.update(|_, cx| {
        assert!(source.update(cx, |view, cx| {
            view.set_link_group(Some(group_two.clone()), cx)
        }));
    });
    let viewport_two = Viewport {
        right: 60.0,
        bar_width: 9.0,
        right_padding_ratio: 0.08,
    };
    cx.update(|_, cx| source.update(cx, |view, cx| view.set_viewport(viewport_two, cx)));
    draw(cx);
    let source_window = visible_window(source, cx).expect("source window after switch");
    let second_window = visible_window(second, cx).expect("second window after switch");
    assert_ne!(
        viewport_of(second, cx),
        second_vp_before,
        "the new group member follows the source"
    );
    assert_ne!(second_window, second_before);
    assert_windows_close(second_window, source_window, 1.0, "switched-group sync");
    assert_eq!(
        viewport_of(first, cx),
        first_vp_before,
        "the old group member no longer follows"
    );
    assert_eq!(
        visible_window(first, cx),
        Some(first_before),
        "the old group member window is unchanged"
    );
    assert_eq!(
        group_one.member_count(),
        1,
        "source stays out of the old group"
    );
    assert_eq!(group_two.member_count(), 2, "source joined the new group");
}

// ---- Task 9: crosshair sync ----

fn crosshair_of(
    view: &Entity<KLineChartView>,
    cx: &mut VisualTestContext,
) -> Option<CrosshairState> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.state().crosshair()))
}

fn send_input(
    view: &Entity<KLineChartView>,
    cx: &mut VisualTestContext,
    event: InputEvent,
) -> bool {
    cx.update(|_, cx| view.update(cx, |view, cx| view.handle_input_event(event, cx)))
}

fn hover_bar(
    view: &Entity<KLineChartView>,
    cx: &mut VisualTestContext,
    plot: Rect,
    viewport: &Viewport,
    index: f64,
    y_fraction: f64,
) -> bool {
    let pos = CorePoint {
        x: index_to_x(viewport, index, plot),
        y: plot.top() + plot.height * y_fraction,
    };
    send_input(view, cx, InputEvent::MouseMove { pos, pressed: None })
}

fn crosshair_events(events: &[ChartEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, ChartEvent::CrosshairChanged { .. }))
        .count()
}

#[gpui::test]
fn crosshair_maps_to_containing_bar_across_periods(cx: &mut TestAppContext) {
    let source_series = make_period_series(Period::Min1, STEP_MS, 80);
    let target_series = make_period_series(Period::Min5, STEP_MS * 5, 20);
    let (views, cx) = link_host(
        cx,
        vec![
            (source_series, ChartConfig::single_pane(), Some(600.0)),
            (target_series, ChartConfig::single_pane(), Some(420.0)),
        ],
    );
    let (source, target) = (&views[0], &views[1]);
    draw(cx);
    let source_plot = main_plot(source, cx).expect("source main plot");
    let target_plot = main_plot(target, cx).expect("target main plot");
    let group = ChartLinkGroup::new();
    attach(cx, &[source, target], &group);
    let source_viewport = viewport_of(source, cx);

    // Hover the 1m source bar centered at ts = BASE + 37 min.
    assert!(
        hover_bar(source, cx, source_plot, &source_viewport, 37.0, 0.25),
        "hovering the source plot is consumed"
    );
    let source_crosshair = crosshair_of(source, cx).expect("the source hover sets a crosshair");
    assert_eq!(
        source_crosshair.index, 37,
        "the source snaps to the hovered 1m bar"
    );
    let target_crosshair =
        crosshair_of(target, cx).expect("the crosshair was synced to the target");
    assert_eq!(
        target_crosshair.index, 7,
        "ts BASE+37m is contained by the 5m target bar starting at BASE+35m"
    );
    let ratio = ((source_crosshair.y - source_plot.top()) / source_plot.height).clamp(0.0, 1.0);
    let expected_y = target_plot.top() + ratio * target_plot.height;
    assert!(
        (target_crosshair.y - expected_y).abs() < 1e-9,
        "target y {} is the mapped normalized y {} (ratio {ratio})",
        target_crosshair.y,
        expected_y
    );

    // Leaving the source clears both crosshairs.
    assert!(send_input(source, cx, InputEvent::Leave));
    assert_eq!(
        crosshair_of(source, cx),
        None,
        "Leave clears the source crosshair"
    );
    assert_eq!(
        crosshair_of(target, cx),
        None,
        "Leave clears the target crosshair"
    );

    // Escape also propagates a clear after re-establishing the crosshair.
    assert!(hover_bar(
        source,
        cx,
        source_plot,
        &source_viewport,
        37.0,
        0.25
    ));
    assert_eq!(
        crosshair_of(target, cx).map(|crosshair| crosshair.index),
        Some(7),
        "re-hovering re-syncs the containing target bar"
    );
    assert!(send_input(
        source,
        cx,
        InputEvent::Key {
            key: Key::Escape,
            modifiers: CoreModifiers::default(),
        }
    ));
    assert_eq!(
        crosshair_of(source, cx),
        None,
        "Escape clears the source crosshair"
    );
    assert_eq!(
        crosshair_of(target, cx),
        None,
        "Escape clears the target crosshair"
    );
}

#[gpui::test]
fn crosshair_clears_when_target_has_no_containing_bar_or_is_out_of_plot(cx: &mut TestAppContext) {
    let source_series = make_period_series(Period::Min1, STEP_MS, 80);
    // 5m target whose first bar starts at BASE+20m: early source bars have no containing bar.
    let late_series =
        make_period_series_from(Period::Min5, STEP_MS * 5, 20, BASE_TS + 20 * STEP_MS);
    let same_series = make_period_series(Period::Min1, STEP_MS, 80);
    let (views, cx) = link_host(
        cx,
        vec![
            (source_series, ChartConfig::single_pane(), Some(420.0)),
            (late_series, ChartConfig::single_pane(), Some(170.0)),
            (same_series, ChartConfig::single_pane(), Some(170.0)),
        ],
    );
    let (source, late, same) = (&views[0], &views[1], &views[2]);
    draw(cx);
    let source_plot = main_plot(source, cx).expect("source main plot");
    // right=30.7 with bar_width=20 puts the source window at indices ~[9.7, 30.7].
    cx.update(|_, cx| {
        source.update(cx, |view, cx| {
            view.set_viewport(
                Viewport {
                    right: 30.7,
                    bar_width: 20.0,
                    right_padding_ratio: 0.08,
                },
                cx,
            )
        });
    });
    let source_viewport = viewport_of(source, cx);
    assert!(
        (source_viewport.right - 30.7).abs() < 1e-9,
        "source viewport is kept: {source_viewport:?}"
    );
    let group = ChartLinkGroup::new();
    attach(cx, &[source, late, same], &group);

    // Bar 25 (ts BASE+25m) maps onto late bar 1 and same-period bar 25.
    assert!(hover_bar(
        source,
        cx,
        source_plot,
        &source_viewport,
        25.0,
        0.3
    ));
    assert_eq!(
        crosshair_of(late, cx).map(|crosshair| crosshair.index),
        Some(1),
        "ts BASE+25m is contained by the late 5m bar starting at BASE+25m"
    );
    assert_eq!(
        crosshair_of(same, cx).map(|crosshair| crosshair.index),
        Some(25),
        "the same-period target mirrors bar 25"
    );

    // Bar 15 (ts BASE+15m) is before the late target's first bar (BASE+20m): clear, not stale.
    assert!(hover_bar(
        source,
        cx,
        source_plot,
        &source_viewport,
        15.0,
        0.3
    ));
    assert_eq!(
        crosshair_of(source, cx).map(|crosshair| crosshair.index),
        Some(15),
        "the source still shows bar 15"
    );
    assert_eq!(
        crosshair_of(late, cx),
        None,
        "a timestamp before the target's first bar clears the target crosshair"
    );
    assert_eq!(
        crosshair_of(same, cx).map(|crosshair| crosshair.index),
        Some(15),
        "the same-period target still maps bar 15"
    );

    // Hover at the right edge: x_to_index = 30.695 rounds to source bar 31. Both viewports
    // end at 30.7, so the same-period target's bar 31 center is outside its plot -> clear.
    let edge = CorePoint {
        x: source_plot.right() - 0.1,
        y: source_plot.top() + source_plot.height * 0.6,
    };
    assert!(send_input(
        source,
        cx,
        InputEvent::MouseMove {
            pos: edge,
            pressed: None,
        }
    ));
    let source_edge = crosshair_of(source, cx).expect("the source keeps its edge crosshair");
    assert_eq!(
        source_edge.index, 31,
        "the source snaps to bar 31 just past the right boundary"
    );
    assert_eq!(
        crosshair_of(same, cx),
        None,
        "a containing bar whose center is outside the target plot clears the target crosshair"
    );
    assert_eq!(
        crosshair_of(late, cx).map(|crosshair| crosshair.index),
        Some(2),
        "ts BASE+31m is contained by the late 5m bar starting at BASE+30m, inside its plot"
    );
}

#[gpui::test]
fn crosshair_sync_event_batch_and_no_rebroadcast(cx: &mut TestAppContext) {
    let source_series = make_period_series(Period::Min1, STEP_MS, 80);
    let target_series = make_period_series(Period::Min1, STEP_MS, 80);
    let (views, cx) = link_host(
        cx,
        vec![
            (source_series, ChartConfig::single_pane(), Some(600.0)),
            (target_series, ChartConfig::single_pane(), Some(380.0)),
        ],
    );
    let (source, target) = (&views[0], &views[1]);
    draw(cx);
    let source_plot = main_plot(source, cx).expect("source main plot");
    let group = ChartLinkGroup::new();
    attach(cx, &[source, target], &group);

    let source_viewport = viewport_of(source, cx);
    assert!(hover_bar(
        source,
        cx,
        source_plot,
        &source_viewport,
        40.0,
        0.3
    ));
    assert!(
        crosshair_of(source, cx).is_some(),
        "the source hover sets a crosshair"
    );
    assert!(
        crosshair_of(target, cx).is_some(),
        "the target mirrored the crosshair"
    );

    let source_events = listen(source, cx);
    let target_events = listen(target, cx);
    let source_viewport_before = viewport_of(source, cx);
    let target_viewport_before = viewport_of(target, cx);
    assert!(
        crosshair_of(target, cx).is_some(),
        "the target has a crosshair before the batch"
    );

    // ArrowLeft pans the source and clears its crosshair in one local input event, so the
    // broadcast carries both a changed time window and a cleared crosshair.
    assert!(send_input(
        source,
        cx,
        InputEvent::Key {
            key: Key::ArrowLeft,
            modifiers: CoreModifiers::default(),
        }
    ));
    assert_ne!(
        viewport_of(source, cx),
        source_viewport_before,
        "the source window moved"
    );
    assert_eq!(
        crosshair_of(source, cx),
        None,
        "ArrowLeft clears the source crosshair"
    );
    assert_ne!(
        viewport_of(target, cx),
        target_viewport_before,
        "the target window followed"
    );
    assert_eq!(
        crosshair_of(target, cx),
        None,
        "the target crosshair was cleared"
    );

    let target_taken = take_events(&target_events);
    assert_eq!(
        target_taken.len(),
        2,
        "the target emits exactly one viewport and one crosshair event: {target_taken:?}"
    );
    assert!(
        matches!(target_taken[0], ChartEvent::VisibleRangeChanged { .. }),
        "VisibleRangeChanged precedes CrosshairChanged: {target_taken:?}"
    );
    assert!(
        matches!(
            target_taken[1],
            ChartEvent::CrosshairChanged { crosshair: None }
        ),
        "CrosshairChanged follows with the cleared crosshair: {target_taken:?}"
    );
    assert_eq!(
        viewport_action_events(&target_taken),
        0,
        "linked application emits no ViewportAction: {target_taken:?}"
    );
    assert_eq!(
        visible_range_events(&target_taken),
        1,
        "the viewport event is emitted once: {target_taken:?}"
    );
    assert_eq!(
        crosshair_events(&target_taken),
        1,
        "the crosshair event is emitted once: {target_taken:?}"
    );

    let source_taken = take_events(&source_events);
    assert_eq!(
        visible_range_events(&source_taken),
        1,
        "the source emits its own single viewport event: {source_taken:?}"
    );
    assert_eq!(
        crosshair_events(&source_taken),
        1,
        "the source gets only its own crosshair clear and no rebroadcast: {source_taken:?}"
    );
    assert!(
        matches!(
            source_taken
                .iter()
                .find(|event| matches!(event, ChartEvent::CrosshairChanged { .. })),
            Some(ChartEvent::CrosshairChanged { crosshair: None })
        ),
        "the source's only crosshair event is its local clear: {source_taken:?}"
    );

    // Redraw: snapshots already reflect the synced state, so nobody broadcasts again.
    draw(cx);
    assert!(
        take_events(&source_events).is_empty(),
        "no rebroadcast reaches the source after a redraw"
    );
    assert!(
        take_events(&target_events).is_empty(),
        "no extra target events after a redraw"
    );
}

#[gpui::test]
fn crosshair_is_not_synced_across_unlinked_views(cx: &mut TestAppContext) {
    let source_series = make_period_series(Period::Min1, STEP_MS, 80);
    let peer_series = make_period_series(Period::Min1, STEP_MS, 80);
    let outsider_series = make_period_series(Period::Min1, STEP_MS, 80);
    let (views, cx) = link_host(
        cx,
        vec![
            (source_series, ChartConfig::single_pane(), Some(520.0)),
            (peer_series, ChartConfig::single_pane(), Some(300.0)),
            (outsider_series, ChartConfig::single_pane(), Some(300.0)),
        ],
    );
    let (source, peer, outsider) = (&views[0], &views[1], &views[2]);
    draw(cx);
    let source_plot = main_plot(source, cx).expect("source main plot");
    cx.update(|_, cx| {
        source.update(cx, |view, cx| {
            view.set_viewport(
                Viewport {
                    right: 50.0,
                    bar_width: 10.0,
                    right_padding_ratio: 0.08,
                },
                cx,
            )
        });
    });
    let group = ChartLinkGroup::new();
    attach(cx, &[source, peer], &group);
    let source_viewport = viewport_of(source, cx);
    let outsider_viewport_before = viewport_of(outsider, cx);

    assert!(hover_bar(
        source,
        cx,
        source_plot,
        &source_viewport,
        20.0,
        0.4
    ));
    assert_eq!(
        crosshair_of(peer, cx).map(|crosshair| crosshair.index),
        Some(20),
        "the linked peer mirrors bar 20"
    );
    assert_eq!(
        crosshair_of(outsider, cx),
        None,
        "an unlinked view gets no crosshair"
    );
    assert_eq!(
        viewport_of(outsider, cx),
        outsider_viewport_before,
        "an unlinked view keeps its viewport"
    );

    // A view in another group stays unaffected by the source.
    let other_group = ChartLinkGroup::new();
    attach(cx, &[outsider], &other_group);
    assert!(hover_bar(
        source,
        cx,
        source_plot,
        &source_viewport,
        30.0,
        0.4
    ));
    assert_eq!(
        crosshair_of(peer, cx).map(|crosshair| crosshair.index),
        Some(30),
        "the linked peer follows to bar 30"
    );
    assert_eq!(
        crosshair_of(outsider, cx),
        None,
        "a view in another group stays untouched"
    );
    assert_eq!(
        viewport_of(outsider, cx),
        outsider_viewport_before,
        "the other group's viewport is untouched"
    );

    // After the peer leaves the group, further source changes and clears no longer reach it.
    let peer_before = crosshair_of(peer, cx);
    assert!(
        cx.update(|_, cx| peer.update(cx, |view, cx| view.set_link_group(None, cx))),
        "the peer leaves the group"
    );
    assert!(hover_bar(
        source,
        cx,
        source_plot,
        &source_viewport,
        40.0,
        0.4
    ));
    assert_eq!(
        crosshair_of(peer, cx),
        peer_before,
        "a detached peer keeps its last synced crosshair"
    );
    assert_eq!(
        crosshair_of(peer, cx).map(|crosshair| crosshair.index),
        Some(30),
        "the detached peer still shows bar 30"
    );
    assert!(send_input(source, cx, InputEvent::Leave));
    assert_eq!(
        crosshair_of(source, cx),
        None,
        "the source cleared its own crosshair"
    );
    assert_eq!(
        crosshair_of(peer, cx),
        peer_before,
        "a detached peer does not receive the clear"
    );
    assert_eq!(
        crosshair_of(outsider, cx),
        None,
        "the other group never receives the crosshair"
    );
}
