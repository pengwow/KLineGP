#![cfg(feature = "gpui-test-support")]
//! P27 View SVG 导出：已绘制场景、缩放/字体/转义、缓存失效与状态不变性。

use std::sync::Arc;

use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    AxisTickFormatters, Bar, Locale, Period, Series, SvgExportError, SvgExportOptions, SymbolId,
    Theme,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const SYMBOL: &str = "P27-SVG";
const START_MS: i64 = 1_704_067_200_000;
const BAR_MS: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let close = 100.0 + (index % 17) as f64 * 0.45;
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
    Series::from_closed(SymbolId(SYMBOL.to_owned()), Period::Min1, bars).expect("valid series")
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

fn number(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        value.to_string()
    }
}

#[gpui::test]
fn exports_current_scene_with_vector_primitives_custom_labels_and_scaling(cx: &mut TestAppContext) {
    let formatters =
        AxisTickFormatters::new().with_price(|_context, fallback| format!("<P & \"{fallback}\">"));
    let config = ChartConfig {
        tick_formatters: formatters,
        ..ChartConfig::default()
    };
    let unrendered = cx.update(|cx| {
        cx.new(|cx| {
            KLineChartView::new(
                make_series(4),
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        })
    });
    for _ in 0..2 {
        let result = cx.update(|cx| {
            unrendered.read_with(cx, |view, _| view.export_svg(&SvgExportOptions::default()))
        });
        assert_eq!(
            result,
            Err(SvgExportError::NotRendered),
            "an undrawn entity exports nothing and export does not draw it"
        );
    }
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(48), config, Theme::dark(), cx)
    });
    draw(cx);
    let (width, height) = snapshot(cx, &view, |view| {
        let stats = view.frame_stats();
        (stats.width, stats.height)
    });
    assert!(width > 0.0 && height > 0.0);
    let scene_before = snapshot(cx, &view, |view| view.scene_for_tests()).expect("scene cache");
    let viewport_before = snapshot(cx, &view, |view| view.viewport());
    let svg = snapshot(cx, &view, |view| {
        view.export_svg(&SvgExportOptions::default())
    })
    .expect("rendered view exports");
    assert_eq!(
        svg,
        snapshot(cx, &view, |view| view
            .export_svg(&SvgExportOptions::default()))
        .unwrap(),
        "repeated exports are deterministic"
    );
    assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\""));
    assert!(svg.contains(&format!(
        "width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\"",
        number(width),
        number(height),
        number(width),
        number(height)
    )));
    assert!(svg.contains("font-family=\"sans-serif\""));
    assert!(svg.contains("<rect "), "candles/background export as quads");
    assert!(svg.contains("<line "), "wicks/grid export as lines");
    assert!(
        svg.contains("<polyline "),
        "indicator lines export as polylines"
    );
    assert!(svg.contains("<text "), "axes and legends export as text");
    assert!(
        svg.contains("&lt;P &amp; &quot;"),
        "custom price labels are XML-escaped"
    );
    assert!(svg.contains("&quot;&gt;</text>"));
    assert!(
        !svg.contains("<P & \""),
        "raw custom markup never enters the SVG"
    );
    assert!(
        svg.contains(">MA(20)</text>"),
        "default indicator legend is exported as text"
    );
    assert!(svg.ends_with("</svg>\n"));

    let scaled = snapshot(cx, &view, |view| {
        view.export_svg(
            &SvgExportOptions::new()
                .with_scale(2.0)
                .with_font_family("P27 & \"Font\""),
        )
    })
    .expect("scaled export");
    assert!(scaled.contains(&format!(
        "width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\"",
        number(width * 2.0),
        number(height * 2.0),
        number(width),
        number(height)
    )));
    assert!(scaled.contains("font-family=\"P27 &amp; &quot;Font&quot;\""));
    assert!(!scaled.contains("font-family=\"sans-serif\""));
    let scene_after = snapshot(cx, &view, |view| view.scene_for_tests()).expect("scene cache");
    assert!(
        Arc::ptr_eq(&scene_before, &scene_after),
        "export does not rebuild or mutate scene"
    );
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport_before);
    assert_eq!(snapshot(cx, &view, |view| view.series().len()), 48);
}

#[gpui::test]
fn locale_switch_invalidates_export_until_redraw_then_exports_new_chrome(cx: &mut TestAppContext) {
    let config = ChartConfig {
        locale: Locale::EnUs,
        ..ChartConfig::default()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(40), config, Theme::dark(), cx)
    });
    draw(cx);
    let english = snapshot(cx, &view, |view| {
        view.export_svg(&SvgExportOptions::default())
    })
    .expect("english scene export");
    assert!(
        english.contains(">Params</text>"),
        "english legend chip exported"
    );
    assert!(!english.contains(">参数</text>"));
    assert!(!english.contains("Loading…"));

    assert!(view.update(cx, |view, cx| view.set_locale(Locale::ZhCn, cx)));
    match snapshot(cx, &view, |view| {
        view.export_svg(&SvgExportOptions::default())
    }) {
        Ok(immediate) => assert!(
            !immediate.contains(">Params</text>"),
            "if the test host redraws immediately, no stale English chrome is exported"
        ),
        Err(SvgExportError::NotRendered) => {}
        Err(other) => panic!("unexpected export error after locale switch: {other:?}"),
    }
    draw(cx);
    let chinese = snapshot(cx, &view, |view| {
        view.export_svg(&SvgExportOptions::default())
    })
    .expect("chinese scene export after redraw");
    assert!(
        chinese.contains(">参数</text>"),
        "chinese legend chip exported"
    );
    assert!(!chinese.contains(">Params</text>"));
    assert_ne!(english, chinese);
    assert!(chinese.ends_with("</svg>\n"));
    assert_eq!(snapshot(cx, &view, |view| view.series().len()), 40);
}
