#![cfg(feature = "gpui-test-support")]
//! SymbolMeta 覆盖优先级、场景缓存、无障碍与切换生命周期。

use std::sync::Arc;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use klinegp_core::{
    Bar, BoxFuture, DataLoader, DisplayOptions, Layer, LoadError, LoadRequest, LoadResponse,
    Period, Prim, Scene, Series, SymbolId, SymbolMeta, Theme,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const SYMBOL: &str = "P43-META";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

fn make_series(symbol: &str, count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| Bar {
            ts: BASE_TS + index as i64 * STEP_MS,
            open: 100.0,
            high: 101.5,
            low: 99.5,
            close: 100.25,
            volume: 1000.0,
        })
        .collect();
    Series::from_closed(SymbolId::from(symbol), Period::Min1, bars)
        .expect("valid deterministic series")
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

fn layer_texts(scene: &Scene, layer: Layer) -> Vec<String> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == layer)
        .filter_map(|item| match &item.prim {
            Prim::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

fn tooltip_texts(scene: &Scene) -> Vec<String> {
    layer_texts(scene, Layer::Tooltip)
}

fn cached_scene(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Arc<Scene> {
    snapshot(cx, view, |view| {
        view.scene_for_tests().expect("scene cached after draw")
    })
}

struct PendingLoader;

impl DataLoader for PendingLoader {
    fn load(&self, _request: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        Box::pin(std::future::pending())
    }
}

#[gpui::test]
fn symbol_meta_overrides_axis_tooltip_and_accessibility(cx: &mut TestAppContext) {
    let mut config = ChartConfig::single_pane();
    config.show_last_price_line = true;
    config.display = DisplayOptions {
        price_precision: Some(2),
        volume_precision: Some(4),
        trim_trailing_zeros: false,
        ..DisplayOptions::default()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(SYMBOL, 30), config, Theme::dark(), cx)
    });
    draw(cx);
    hover_plot(cx, &view);

    let scene = cached_scene(cx, &view);
    let baseline = tooltip_texts(&scene);
    assert!(
        baseline.iter().any(|text| text == "O 100.00"),
        "global price precision must format tooltip: {baseline:?}"
    );
    assert!(
        baseline.iter().any(|text| text == "Vol 1,000.0000"),
        "global volume precision must format tooltip: {baseline:?}"
    );

    let before = snapshot(cx, &view, |view| {
        (
            view.series().revision(),
            view.series().len(),
            view.viewport(),
            view.indicators().len(),
        )
    });
    let meta = SymbolMeta {
        price_precision: Some(4),
        volume_precision: Some(1),
        display_name: Some("BTC/USDT".into()),
    };
    assert!(view.update(cx, |view, cx| view.set_symbol_meta(Some(meta.clone()), cx)));
    draw(cx);
    hover_plot(cx, &view);

    let scene = cached_scene(cx, &view);
    let effective = tooltip_texts(&scene);
    assert!(
        effective.iter().any(|text| text == "O 100.0000"),
        "symbol price precision must format tooltip: {effective:?}"
    );
    assert!(
        effective.iter().any(|text| text == "Vol 1,000.0"),
        "symbol volume precision must format tooltip: {effective:?}"
    );
    let texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    assert!(
        texts.iter().any(|text| text == "100.2500"),
        "symbol price precision must format price axis/last price: {texts:?}"
    );
    let summary = snapshot(cx, &view, |view| view.accessibility_summary().to_string());
    assert!(summary.contains("BTC/USDT"), "{summary}");

    let after = snapshot(cx, &view, |view| {
        (
            view.series().revision(),
            view.series().len(),
            view.viewport(),
            view.indicators().len(),
        )
    });
    assert_eq!(
        before, after,
        "meta must not change series, viewport or indicators"
    );

    let cached = cached_scene(cx, &view);
    assert!(!view.update(cx, |view, cx| view.set_symbol_meta(Some(meta), cx)));
    draw(cx);
    let cached_after_noop = cached_scene(cx, &view);
    assert!(
        Arc::ptr_eq(&cached, &cached_after_noop),
        "equal normalized meta must keep the scene cache"
    );

    assert!(view.update(cx, |view, cx| view.set_symbol_meta(None, cx)));
    draw(cx);
    hover_plot(cx, &view);
    let scene = cached_scene(cx, &view);
    let restored = tooltip_texts(&scene);
    assert!(
        restored.iter().any(|text| text == "O 100.00"),
        "{restored:?}"
    );
    assert!(
        restored.iter().any(|text| text == "Vol 1,000.0000"),
        "{restored:?}"
    );
    let summary = snapshot(cx, &view, |view| view.accessibility_summary().to_string());
    assert!(!summary.contains("BTC/USDT"), "{summary}");
}

#[gpui::test]
fn symbol_meta_clamps_and_follows_switch_lifecycle(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(SYMBOL, 30),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    let clamped = SymbolMeta {
        price_precision: Some(255),
        volume_precision: Some(255),
        display_name: Some("CLAMPED".into()),
    };
    assert!(view.update(cx, |view, cx| view.set_symbol_meta(Some(clamped), cx)));
    let stored = snapshot(cx, &view, |view| view.symbol_meta().cloned()).expect("stored meta");
    assert_eq!(stored.price_precision, Some(12));
    assert_eq!(stored.volume_precision, Some(12));
    assert!(!view.update(cx, |view, cx| view.set_symbol_meta(
        Some(SymbolMeta {
            price_precision: Some(255),
            volume_precision: Some(12),
            display_name: Some("CLAMPED".into()),
        }),
        cx,
    )));

    assert!(view.update(cx, |view, cx| {
        view.set_data(make_series("P43-DATA", 30), cx);
        view.symbol_meta().is_none()
    }));
    let persisted = SymbolMeta {
        price_precision: Some(3),
        volume_precision: None,
        display_name: Some("PERSIST".into()),
    };
    assert!(view.update(cx, |view, cx| view.set_symbol_meta(Some(persisted), cx)));
    assert!(!view.update(cx, |view, cx| {
        view.switch_symbol(SymbolId::from("P43-NO-LOADER"), cx)
    }));
    assert!(snapshot(cx, &view, |view| view.symbol_meta().is_some()));
    view.update(cx, |view, _| view.set_loader(Arc::new(PendingLoader)));
    assert!(view.update(cx, |view, cx| view.switch_period(Period::Min5, cx)));
    assert!(snapshot(cx, &view, |view| view.symbol_meta().is_some()));
    let summary = snapshot(cx, &view, |view| view.accessibility_summary().to_string());
    assert!(summary.contains("PERSIST"), "{summary}");

    assert!(view.update(cx, |view, cx| {
        view.switch_symbol(SymbolId::from("P43-OTHER"), cx)
    }));
    assert!(snapshot(cx, &view, |view| view.symbol_meta().is_none()));
    let summary = snapshot(cx, &view, |view| view.accessibility_summary().to_string());
    assert!(!summary.contains("PERSIST"), "{summary}");
}
