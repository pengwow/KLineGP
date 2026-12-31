#![cfg(feature = "gpui-test-support")]
//! Task 7：`ChartLinkGroup` 句柄与成员关系（登记/去重/切换/释放清理/attach 不追溯同步）。

use std::sync::{Arc, Mutex};

use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use klinegp_core::{Bar, Period, Series, Theme, Viewport};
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
