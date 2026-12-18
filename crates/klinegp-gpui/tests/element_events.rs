#![cfg(feature = "gpui-test-support")]
//! P2 自定义 Element 的无真实桌面输入测试。
//!
//! 用 GPUI 的 `TestAppContext` / `VisualTestContext` 驱动与平台输入同形的
//! `MouseDown/Move/Up` 与 `ScrollEvent`，验证 `window.on_mouse_event` 注册、hitbox、
//! `capture_pointer` 路径以及 View 的基础拖动/滚轮状态更新。

use gpui::{
    Entity, Modifiers, MouseButton, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext,
    TouchPhase, VisualTestContext, point, px, size,
};
use klinegp_core::{
    Bar, MainChartLayout, Period, Rect, Series, Theme, Viewport, clamp_viewport, x_to_index,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

fn make_series(count: usize) -> Series {
    let start = 1_704_067_200_000_i64;
    let mut bars = Vec::with_capacity(count);
    for i in 0..count {
        let base = 100.0 + (i % 17) as f64 * 0.25;
        let open = base;
        let close = base + if i % 2 == 0 { 0.35 } else { -0.15 };
        let high = open.max(close) + 0.2;
        let low = open.min(close) - 0.2;
        bars.push(Bar {
            ts: start + i as i64 * 60_000,
            open,
            high,
            low,
            close,
            volume: 1_000.0 + i as f64,
        });
    }
    Series::from_closed("EVENT-TEST", Period::Min1, bars).expect("valid deterministic test series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn read_viewport(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Viewport {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()))
}

#[gpui::test]
fn custom_element_receives_drag_wheel_via_window_on_mouse_event(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    draw(cx);
    let stats = cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()));
    assert!(stats.width > 200.0 && stats.height > 200.0, "{stats:?}");
    assert!(
        stats.paint.texts > 0,
        "axis labels should have been painted"
    );
    assert_eq!(stats.paint.skipped_total(), 0);
    assert_eq!(stats.axis_overlaps, 0);
    assert_eq!(stats.axis_overflows, 0);
    let layout = MainChartLayout::from_available(Rect::new(0.0, 0.0, stats.width, stats.height));
    assert!(layout.is_usable());
    let plot = layout.plot;
    let x0 = plot.left() + plot.width * 0.5;
    let y0 = plot.top() + plot.height * 0.5;
    let p0 = point(px(x0 as f32), px(y0 as f32));

    // 初始 hover：使上一帧的 hitbox 在鼠标位置被命中，随后才派发 down。
    cx.simulate_mouse_move(p0, None, Modifiers::none());
    draw(cx);
    let viewport_before = read_viewport(cx, &view);
    let series_len = 300usize;

    cx.simulate_mouse_down(p0, MouseButton::Left, Modifiers::none());
    draw(cx);
    let p1 = point(px((x0 + 24.0) as f32), px(y0 as f32));
    cx.simulate_mouse_move(p1, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let viewport_after_drag = read_viewport(cx, &view);
    let expected_after_drag = clamp_viewport(
        Viewport {
            right: viewport_before.right - 24.0 / viewport_before.bar_width,
            ..viewport_before
        },
        series_len,
        plot.width,
    );
    assert!(
        (viewport_after_drag.right - expected_after_drag.right).abs() < 1e-9,
        "right {} != expected {}",
        viewport_after_drag.right,
        expected_after_drag.right
    );
    assert_eq!(viewport_after_drag.bar_width, viewport_before.bar_width);

    cx.simulate_mouse_up(p1, MouseButton::Left, Modifiers::none());
    draw(cx);
    let after_up = read_viewport(cx, &view);
    cx.simulate_mouse_move(
        point(px((x0 + 44.0) as f32), px(y0 as f32)),
        None,
        Modifiers::none(),
    );
    draw(cx);
    let after_moved_without_button = read_viewport(cx, &view);
    assert_eq!(
        after_moved_without_button, after_up,
        "pan must stop after mouse up"
    );

    // wheel up（Lines 正值）必须放大，并以指针 x 为锚保持连续索引不漂移。
    let anchor_x = x0 + 44.0;
    let anchor_index_before = x_to_index(&after_up, anchor_x, plot);
    cx.simulate_event(ScrollEvent {
        position: point(px(anchor_x as f32), px(y0 as f32)),
        delta: ScrollDelta::Lines(point(0.0, 3.0)),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
    draw(cx);
    let after_wheel_up = read_viewport(cx, &view);
    assert!(
        after_wheel_up.bar_width > after_up.bar_width,
        "wheel up must zoom in: {} -> {}",
        after_up.bar_width,
        after_wheel_up.bar_width
    );
    let anchor_index_after = x_to_index(&after_wheel_up, anchor_x, plot);
    assert!(
        (anchor_index_after - anchor_index_before).abs() < 1e-9,
        "anchor drifted: {anchor_index_before} -> {anchor_index_after}"
    );
    let after_wheel_stats = cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()));
    assert_eq!(after_wheel_stats.axis_overlaps, 0);
    assert_eq!(after_wheel_stats.axis_overflows, 0);
    assert_eq!(after_wheel_stats.paint.skipped_total(), 0);
    assert!(
        after_wheel_stats.text_cache.hits > 0,
        "second+ frames should hit text cache"
    );
}

#[gpui::test]
fn resize_theme_and_scale_factor_changes_invalidate_layout_and_text_cache(cx: &mut TestAppContext) {
    let series = make_series(300);
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    draw(cx);
    let initial = cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()));
    assert!(initial.width > 300.0 && initial.height > 200.0);
    assert_eq!(initial.axis_overlaps, 0);
    assert_eq!(initial.axis_overflows, 0);

    cx.simulate_resize(size(px(640.0), px(480.0)));
    draw(cx);
    let resized = cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()));
    assert!(
        (resized.width - 640.0).abs() < 1.0,
        "resized width {}",
        resized.width
    );
    assert!(
        (resized.height - 480.0).abs() < 1.0,
        "resized height {}",
        resized.height
    );
    assert_eq!(resized.paint.skipped_total(), 0);
    assert_eq!(resized.axis_overlaps, 0);
    assert_eq!(resized.axis_overflows, 0);
    let misses_before_theme = resized.text_cache.misses;

    // set_theme 只替换主题并清文本缓存/失效场景，不重建 Entity。
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_theme(Theme::light(), cx));
    });
    draw(cx);
    let themed = cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()));
    assert!((themed.width - resized.width).abs() < 1e-9);
    assert!(themed.text_cache.misses > misses_before_theme);
    assert_eq!(themed.paint.skipped_total(), 0);
    assert_eq!(themed.axis_overlaps, 0);
    assert_eq!(themed.axis_overflows, 0);

    // 模拟跨显示器 scale_factor 变化：缓存失效并重建文本，布局仍正确。
    cx.simulate_scale_factor_change(1.0);
    draw(cx);
    let scaled = cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()));
    assert_eq!(scaled.scale_factor, 1.0);
    assert_eq!(scaled.paint.skipped_total(), 0);
    assert_eq!(scaled.axis_overlaps, 0);
    assert_eq!(scaled.axis_overflows, 0);
    assert!((scaled.width - themed.width).abs() < 1.0);
}
