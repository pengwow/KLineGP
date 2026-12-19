#![cfg(feature = "gpui-test-support")]
//! P30 主题 Token 局部覆盖：首帧配置、运行时重绘、状态保留、切换与清除缓存语义。

use std::sync::Arc;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use klinegp_core::{
    Bar, Color, CrosshairState, Layer, Period, Prim, Scene, Series, Theme, ThemeOverrides, Viewport,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const SYMBOL: &str = "P30-GPUI";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

const CUSTOM_BG: Color = Color {
    r: 11,
    g: 22,
    b: 33,
    a: 255,
};
const CUSTOM_GRID: Color = Color {
    r: 44,
    g: 55,
    b: 66,
    a: 255,
};
const CUSTOM_AXIS_TEXT: Color = Color {
    r: 77,
    g: 88,
    b: 99,
    a: 255,
};
const CUSTOM_UP: Color = Color {
    r: 210,
    g: 20,
    b: 30,
    a: 255,
};
const CUSTOM_DOWN: Color = Color {
    r: 20,
    g: 190,
    b: 60,
    a: 255,
};
const CUSTOM_CROSSHAIR: Color = Color {
    r: 120,
    g: 130,
    b: 140,
    a: 255,
};
const CUSTOM_TOOLTIP_BG: Color = Color {
    r: 15,
    g: 25,
    b: 35,
    a: 235,
};
const CUSTOM_TOOLTIP_TEXT: Color = Color {
    r: 240,
    g: 245,
    b: 250,
    a: 255,
};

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

fn hover_plot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) {
    let plot = snapshot(cx, view, |view| {
        view.solved_layout()
            .expect("solved layout before hover")
            .panes[0]
            .plot
    });
    cx.simulate_mouse_move(
        point(
            px((plot.left() + plot.width * 0.5) as f32),
            px((plot.top() + plot.height * 0.5) as f32),
        ),
        None,
        Modifiers::none(),
    );
    draw(cx);
}

fn layer_prims(scene: &Scene, layer: Layer) -> Vec<&klinegp_core::ScenePrim> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == layer)
        .collect()
}

fn prim_colors(scene: &Scene, layer: Layer) -> Vec<Color> {
    let mut colors = Vec::new();
    for item in layer_prims(scene, layer) {
        match &item.prim {
            Prim::Quad { color, .. } | Prim::Line { color, .. } | Prim::Text { color, .. } => {
                colors.push(*color);
            }
            Prim::Polyline { color, fill, .. } => {
                colors.push(*color);
                if let Some(fill) = fill {
                    colors.push(*fill);
                }
            }
        }
    }
    colors
}

fn quad_colors(scene: &Scene, layer: Layer) -> Vec<Color> {
    layer_prims(scene, layer)
        .into_iter()
        .filter_map(|item| match &item.prim {
            Prim::Quad { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

fn text_colors(scene: &Scene, layer: Layer) -> Vec<Color> {
    layer_prims(scene, layer)
        .into_iter()
        .filter_map(|item| match &item.prim {
            Prim::Text { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

fn assert_all_color(colors: &[Color], expected: Color, what: &str) {
    assert!(
        !colors.is_empty(),
        "{what}: expected at least one primitive"
    );
    assert!(
        colors.iter().all(|color| *color == expected),
        "{what}: expected all primitives to use {expected:?}, got {colors:?}"
    );
}

#[derive(Debug, PartialEq)]
struct PreservedState {
    state_revision: u64,
    crosshair: Option<CrosshairState>,
    viewport: Viewport,
    series_len: usize,
    indicator_entries: usize,
    overlay_count: usize,
}

fn preserved_state(view: &KLineChartView) -> PreservedState {
    PreservedState {
        state_revision: view.state().revision(),
        crosshair: view.state().crosshair(),
        viewport: view.viewport(),
        series_len: view.series().len(),
        indicator_entries: view.indicators().len(),
        overlay_count: view.overlays().len(),
    }
}

fn assert_tooltip_uses(scene: &Scene, background: Color, text: Color, what: &str) {
    assert_all_color(&quad_colors(scene, Layer::Tooltip), background, what);
    assert_all_color(&text_colors(scene, Layer::Tooltip), text, what);
}

#[gpui::test]
fn configured_overrides_recolor_real_scene_and_keep_other_tokens(cx: &mut TestAppContext) {
    let custom_palette = std::array::from_fn(|index| Color {
        r: 20 + index as u8,
        g: 40 + index as u8,
        b: 60 + index as u8,
        a: 255,
    });
    let overrides = ThemeOverrides::new()
        .with_bg(CUSTOM_BG)
        .with_axis_text(CUSTOM_AXIS_TEXT)
        .with_up(CUSTOM_UP)
        .with_down(CUSTOM_DOWN)
        .with_series_palette(custom_palette);
    let config = ChartConfig {
        theme_overrides: overrides,
        ..ChartConfig::single_pane()
    };
    let base = Theme::dark();
    let base_before = base.clone();
    let (view, cx) =
        cx.add_window_view(|_window, cx| KLineChartView::new(make_series(120), config, base, cx));
    draw(cx);

    let (effective, stored_base, stored_overrides, is_light) = snapshot(cx, &view, |view| {
        (
            view.theme().clone(),
            view.base_theme().clone(),
            *view.theme_overrides(),
            view.is_light_theme(),
        )
    });
    assert_eq!(effective, overrides.apply_to(&base_before));
    assert_eq!(stored_base, base_before);
    assert_eq!(stored_overrides, overrides);
    assert_eq!(effective.series_palette, custom_palette);
    assert!(
        !is_light,
        "overrides do not turn the dark base into a light theme"
    );
    assert_eq!(base_before, Theme::dark(), "base preset is never mutated");

    let scene = snapshot(cx, &view, |view| {
        view.scene_for_tests()
            .expect("scene with configured overrides")
    });
    assert_all_color(
        &quad_colors(&scene, Layer::Background),
        CUSTOM_BG,
        "background",
    );
    assert_all_color(&prim_colors(&scene, Layer::Grid), base_before.grid, "grid");
    let axis_colors = prim_colors(&scene, Layer::Axis);
    assert!(
        axis_colors.contains(&CUSTOM_AXIS_TEXT),
        "axis text uses the override"
    );
    assert!(
        axis_colors.contains(&base_before.axis_line),
        "unoverridden axis line stays on the base"
    );
    assert!(
        !axis_colors.contains(&base_before.axis_text),
        "old axis text is replaced"
    );
    let series_colors = prim_colors(&scene, Layer::Series);
    assert!(
        series_colors.contains(&CUSTOM_UP),
        "rising candles use the up override"
    );
    assert!(
        series_colors.contains(&CUSTOM_DOWN),
        "falling candles use the down override"
    );
    assert!(!series_colors.contains(&base_before.up));
    assert!(!series_colors.contains(&base_before.down));
}

#[gpui::test]
fn runtime_overrides_preserve_state_across_toggle_and_clear_with_caching(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    hover_plot(cx, &view);
    let baseline_state = snapshot(cx, &view, preserved_state);
    assert!(
        baseline_state.crosshair.is_some(),
        "hover leaves an active crosshair"
    );
    let baseline_scene = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("baseline scene after hover")
    });
    let dark = Theme::dark();
    assert_all_color(
        &quad_colors(&baseline_scene, Layer::Tooltip),
        dark.tooltip_bg,
        "baseline tooltip background",
    );
    assert_all_color(
        &text_colors(&baseline_scene, Layer::Tooltip),
        dark.tooltip_text,
        "baseline tooltip text",
    );
    assert!(prim_colors(&baseline_scene, Layer::Crosshair).contains(&dark.crosshair));

    let overrides = ThemeOverrides::new()
        .with_bg(CUSTOM_BG)
        .with_grid(CUSTOM_GRID)
        .with_axis_text(CUSTOM_AXIS_TEXT)
        .with_up(CUSTOM_UP)
        .with_down(CUSTOM_DOWN)
        .with_crosshair(CUSTOM_CROSSHAIR)
        .with_tooltip_bg(CUSTOM_TOOLTIP_BG)
        .with_tooltip_text(CUSTOM_TOOLTIP_TEXT);
    let changed =
        cx.update(|_, cx| view.update(cx, |view, cx| view.set_theme_overrides(overrides, cx)));
    assert!(changed, "new overrides report a change");
    draw(cx);

    let (effective, stored_base, stored_overrides, is_light) = snapshot(cx, &view, |view| {
        (
            view.theme().clone(),
            view.base_theme().clone(),
            *view.theme_overrides(),
            view.is_light_theme(),
        )
    });
    assert_eq!(effective, overrides.apply_to(&dark));
    assert_eq!(stored_base, dark);
    assert_eq!(stored_overrides, overrides);
    assert!(!is_light);
    assert_eq!(snapshot(cx, &view, preserved_state), baseline_state);
    let scene = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("recolored runtime scene")
    });
    assert!(
        !Arc::ptr_eq(&baseline_scene, &scene),
        "theme changes invalidate the scene cache"
    );
    assert_all_color(
        &quad_colors(&scene, Layer::Background),
        CUSTOM_BG,
        "runtime background",
    );
    assert_all_color(
        &prim_colors(&scene, Layer::Grid),
        CUSTOM_GRID,
        "runtime grid",
    );
    let axis_colors = prim_colors(&scene, Layer::Axis);
    assert!(axis_colors.contains(&CUSTOM_AXIS_TEXT));
    assert!(
        axis_colors.contains(&dark.axis_line),
        "unoverridden axis line stays dark"
    );
    let series_colors = prim_colors(&scene, Layer::Series);
    assert!(series_colors.contains(&CUSTOM_UP));
    assert!(series_colors.contains(&CUSTOM_DOWN));
    let crosshair_colors = prim_colors(&scene, Layer::Crosshair);
    assert!(crosshair_colors.contains(&CUSTOM_CROSSHAIR));
    assert!(
        crosshair_colors.contains(&CUSTOM_TOOLTIP_BG),
        "crosshair bubbles use tooltip_bg"
    );
    assert!(!crosshair_colors.contains(&dark.crosshair));
    assert_tooltip_uses(
        &scene,
        CUSTOM_TOOLTIP_BG,
        CUSTOM_TOOLTIP_TEXT,
        "runtime tooltip",
    );

    let toggled = cx.update(|_, cx| view.update(cx, |view, cx| view.toggle_theme(cx)));
    assert!(toggled, "dark base toggles to light");
    draw(cx);
    let light = Theme::light();
    let (effective, stored_base, stored_overrides, is_light) = snapshot(cx, &view, |view| {
        (
            view.theme().clone(),
            view.base_theme().clone(),
            *view.theme_overrides(),
            view.is_light_theme(),
        )
    });
    assert_eq!(stored_base, light);
    assert_eq!(effective, overrides.apply_to(&light));
    assert_eq!(
        effective.axis_line, light.axis_line,
        "unoverridden token follows the new base"
    );
    assert_ne!(effective.axis_line, dark.axis_line);
    assert_eq!(
        stored_overrides, overrides,
        "toggle keeps the override layer"
    );
    assert!(is_light, "lightness is judged from the base theme");
    assert_eq!(snapshot(cx, &view, preserved_state), baseline_state);
    let toggled_scene = snapshot(cx, &view, |view| {
        view.scene_for_tests()
            .expect("scene after toggle with overrides")
    });
    assert_all_color(
        &quad_colors(&toggled_scene, Layer::Background),
        CUSTOM_BG,
        "toggled background",
    );
    assert_all_color(
        &prim_colors(&toggled_scene, Layer::Grid),
        CUSTOM_GRID,
        "toggled grid",
    );
    let axis_colors = prim_colors(&toggled_scene, Layer::Axis);
    assert!(axis_colors.contains(&CUSTOM_AXIS_TEXT));
    assert!(
        axis_colors.contains(&light.axis_line),
        "axis line follows the light base"
    );
    assert!(!axis_colors.contains(&dark.axis_line));
    let series_colors = prim_colors(&toggled_scene, Layer::Series);
    assert!(series_colors.contains(&CUSTOM_UP));
    assert!(series_colors.contains(&CUSTOM_DOWN));
    assert!(prim_colors(&toggled_scene, Layer::Crosshair).contains(&CUSTOM_CROSSHAIR));
    assert_tooltip_uses(
        &toggled_scene,
        CUSTOM_TOOLTIP_BG,
        CUSTOM_TOOLTIP_TEXT,
        "tooltip after toggle",
    );

    let same =
        cx.update(|_, cx| view.update(cx, |view, cx| view.set_theme_overrides(overrides, cx)));
    assert!(!same, "setting identical overrides is a no-op");
    let after_noop = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("scene after no-op set")
    });
    assert!(
        Arc::ptr_eq(&toggled_scene, &after_noop),
        "no-op keeps the cached scene"
    );

    let cleared = cx.update(|_, cx| view.update(cx, |view, cx| view.clear_theme_overrides(cx)));
    assert!(cleared, "clearing active overrides reports a change");
    draw(cx);
    let (effective, stored_base, stored_overrides, is_light) = snapshot(cx, &view, |view| {
        (
            view.theme().clone(),
            view.base_theme().clone(),
            *view.theme_overrides(),
            view.is_light_theme(),
        )
    });
    assert_eq!(
        effective, light,
        "clearing restores the current light base theme"
    );
    assert_eq!(stored_base, light);
    assert!(stored_overrides.is_empty());
    assert!(is_light);
    assert_eq!(snapshot(cx, &view, preserved_state), baseline_state);
    let cleared_scene = snapshot(cx, &view, |view| {
        view.scene_for_tests()
            .expect("scene after clearing overrides")
    });
    assert_all_color(
        &quad_colors(&cleared_scene, Layer::Background),
        light.bg,
        "cleared background",
    );
    assert_all_color(
        &prim_colors(&cleared_scene, Layer::Grid),
        light.grid,
        "cleared grid",
    );
    let axis_colors = prim_colors(&cleared_scene, Layer::Axis);
    assert!(axis_colors.contains(&light.axis_line));
    assert!(axis_colors.contains(&light.axis_text));
    assert!(!axis_colors.contains(&CUSTOM_AXIS_TEXT));
    let series_colors = prim_colors(&cleared_scene, Layer::Series);
    assert!(series_colors.contains(&light.up));
    assert!(series_colors.contains(&light.down));
    assert!(!series_colors.contains(&CUSTOM_UP));
    assert!(!series_colors.contains(&CUSTOM_DOWN));
    let crosshair_colors = prim_colors(&cleared_scene, Layer::Crosshair);
    assert!(crosshair_colors.contains(&light.crosshair));
    assert!(!crosshair_colors.contains(&CUSTOM_CROSSHAIR));
    assert_tooltip_uses(
        &cleared_scene,
        light.tooltip_bg,
        light.tooltip_text,
        "cleared tooltip",
    );

    let cleared_again =
        cx.update(|_, cx| view.update(cx, |view, cx| view.clear_theme_overrides(cx)));
    assert!(
        !cleared_again,
        "clearing already empty overrides is a no-op"
    );
    let after_clear_noop = snapshot(cx, &view, |view| {
        view.scene_for_tests().expect("scene after no-op clear")
    });
    assert!(
        Arc::ptr_eq(&cleared_scene, &after_clear_noop),
        "no-op clear keeps the cached scene"
    );
}
