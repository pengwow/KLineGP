#![cfg(feature = "gpui-test-support")]
//! 完整 Demo 的响应式价格轴：通过真实 GPUI 窗口 resize + draw 验证布局、场景、缓存与状态保留。

use std::sync::Arc;

use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use klinegp_core::{
    Bar, ChartStyle, DisplayOptions, Layer, Period, Prim, Rect, Scene, Series, Theme,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const START_MS: i64 = 1_704_067_200_000;
const BAR_MS: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let close = if index + 1 == count {
                150.0
            } else {
                120.0 + (index % 17) as f64 * 0.4
            };
            Bar {
                ts: START_MS + index as i64 * BAR_MS,
                open: close - 0.2,
                high: close + 0.6,
                low: close - 0.6,
                close,
                volume: 900.0 + (index % 11) as f64 * 70.0,
            }
        })
        .collect();
    Series::from_closed("PRICE-AXIS", Period::Min1, bars).expect("valid deterministic series")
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

fn price_axis_config(responsive: bool) -> ChartConfig {
    let mut config = ChartConfig::single_pane();
    config.show_last_price_line = true;
    config.responsive_price_axis = responsive;
    config.display = DisplayOptions {
        price_precision: Some(2),
        trim_trailing_zeros: false,
        ..DisplayOptions::default()
    };
    config
}

/// 取最新价气泡 (矩形, 文本字号)，文本固定为 `150.00`（6 字符）。
fn last_price_bubble(scene: &Scene, theme: &Theme) -> (Rect, f64) {
    let bubble = scene
        .prims
        .iter()
        .find_map(|item| match &item.prim {
            Prim::Quad { rect, color, .. }
                if item.layer == Layer::Overlay && *color == theme.series_palette[0] =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .expect("latest price bubble quad in the overlay layer");
    let text_size = scene
        .prims
        .iter()
        .find_map(|item| match &item.prim {
            Prim::Text { text, size, .. }
                if item.layer == Layer::Overlay && text.as_str() == "150.00" =>
            {
                Some(*size)
            }
            _ => None,
        })
        .expect("latest price text 150.00");
    (bubble, text_size)
}

fn assert_compact(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Arc<Scene> {
    let solved = snapshot(cx, view, |view| {
        view.solved_layout().expect("solved layout after draw")
    });
    assert_eq!(solved.panes.len(), 1);
    assert_eq!(solved.panes[0].price_axis.width, 56.0, "compact axis width");
    let scene = snapshot(cx, view, |view| {
        view.scene_for_tests().expect("scene after draw")
    });
    let (bubble, text_size) = last_price_bubble(&scene, &Theme::dark());
    assert_eq!(bubble.width, 56.0, "compact bubble fills the 56px axis");
    assert_eq!(bubble.height, 18.0, "compact bubble height");
    assert_eq!(text_size, 11.0, "compact bubble text size");
    assert_eq!(
        snapshot(cx, view, |view| view.axis_layout_options().y_axis_width),
        76.0,
        "wide baseline y_axis_width is not overwritten"
    );
    scene
}

fn assert_wide(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Arc<Scene> {
    let solved = snapshot(cx, view, |view| {
        view.solved_layout().expect("solved layout after draw")
    });
    assert_eq!(solved.panes[0].price_axis.width, 76.0, "wide axis width");
    let scene = snapshot(cx, view, |view| {
        view.scene_for_tests().expect("scene after draw")
    });
    let (bubble, text_size) = last_price_bubble(&scene, &Theme::dark());
    assert_eq!(bubble.width, 76.0, "wide bubble spans the 76px axis");
    assert_eq!(bubble.height, 20.0, "wide bubble height");
    assert_eq!(text_size, 12.0, "wide bubble text size");
    scene
}

#[gpui::test]
fn responsive_price_axis_switches_with_viewport_and_preserves_chart_state(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(180), price_axis_config(true), Theme::dark(), cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();

    // 窄屏：390px 使用紧凑价格轴 56px / 18px 气泡 / 11px 文本。
    cx.simulate_resize(size(px(390.0), px(844.0)));
    draw(cx);
    let _ = assert_compact(cx, &view);
    // 记录一个运行时样式状态，随后跨多次 resize 验证它没有被重建/重置。
    assert!(view.update(cx, |view, cx| view.set_chart_style(ChartStyle::Area, cx)));
    draw(cx);
    let compact_scene = assert_compact(cx, &view);
    let baseline_viewport = snapshot(cx, &view, |view| view.viewport());
    let baseline_style = snapshot(cx, &view, |view| view.chart_style());
    assert_eq!(baseline_style, ChartStyle::Area);

    // 同尺寸再画一帧：状态未变，应复用缓存场景（不抖动、不重复构建）。
    draw(cx);
    let cached = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("cached scene")
    });
    assert!(Arc::ptr_eq(&compact_scene, &cached));

    // 断点边界：1279px 仍紧凑；1280px 恢复标准样式与 76px 轴宽。
    cx.simulate_resize(size(px(1279.0), px(720.0)));
    draw(cx);
    let scene_1279 = assert_compact(cx, &view);
    assert!(!Arc::ptr_eq(&compact_scene, &scene_1279));
    cx.simulate_resize(size(px(1280.0), px(720.0)));
    draw(cx);
    let wide_scene = assert_wide(cx, &view);
    assert!(!Arc::ptr_eq(&scene_1279, &wide_scene));

    // 1440px 宽屏保持标准；缩回 390px 自动恢复紧凑，无需重建实体或重置状态。
    cx.simulate_resize(size(px(1440.0), px(980.0)));
    draw(cx);
    let _ = assert_wide(cx, &view);
    cx.simulate_resize(size(px(390.0), px(844.0)));
    draw(cx);
    let _ = assert_compact(cx, &view);
    assert_eq!(
        snapshot(cx, &view, |view| view.viewport()),
        baseline_viewport
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.chart_style()),
        baseline_style
    );
}

#[gpui::test]
fn responsive_price_axis_defaults_off_and_keeps_standard_axis_at_390px(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(180),
            price_axis_config(false),
            Theme::dark(),
            cx,
        )
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.simulate_resize(size(px(390.0), px(844.0)));
    draw(cx);
    let solved = snapshot(cx, &view, |view| {
        view.solved_layout().expect("solved layout")
    });
    assert_eq!(solved.panes[0].price_axis.width, 76.0);
    let scene = snapshot(cx, &view, |view| view.scene_for_tests().expect("scene"));
    let (bubble, text_size) = last_price_bubble(&scene, &Theme::dark());
    assert_eq!(bubble.width, 76.0);
    assert_eq!(bubble.height, 20.0);
    assert_eq!(text_size, 12.0);
    assert_eq!(
        snapshot(cx, &view, |view| view.axis_layout_options().y_axis_width),
        76.0
    );
}
