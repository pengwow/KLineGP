#![cfg(feature = "gpui-test-support")]
//! P22 六种主图形态的 GPUI 场景验证：构造配置、运行时切换、缓存失效与相同形态空操作。

use std::sync::Arc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{AREA_FILL_ALPHA, Bar, ChartStyle, Layer, Period, Prim, Series, Theme};
use klinegp_gpui::{ChartConfig, KLineChartView};

fn make_series(count: usize) -> Series {
    let start = 1_704_067_200_000_i64;
    let mut bars = Vec::with_capacity(count);
    for index in 0..count {
        let base = 100.0 + (index % 17) as f64 * 0.45;
        let (open, close) = match index % 4 {
            0 => (base, base + 0.85),
            1 => (base + 0.85, base),
            2 => (base + 0.1, base + 0.55),
            _ => (base, base),
        };
        bars.push(Bar {
            ts: start + index as i64 * 60_000,
            open,
            high: open.max(close) + 0.4,
            low: open.min(close) - 0.35,
            close,
            volume: 900.0 + (index % 11) as f64 * 70.0,
        });
    }
    Series::from_closed("P22-GPUI", Period::Min1, bars).expect("valid deterministic series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn series_prims(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<Prim> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.scene_for_tests()
                .expect("scene exists after draw")
                .prims
                .iter()
                .filter(|sp| sp.layer == Layer::Series)
                .map(|sp| sp.prim.clone())
                .collect()
        })
    })
}

fn style(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> ChartStyle {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.chart_style()))
}

#[gpui::test]
fn runtime_style_switches_rebuild_scene_preserve_view_and_restore_solid(cx: &mut TestAppContext) {
    let config = ChartConfig {
        chart_style: ChartStyle::CandleSolid,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(90), config, Theme::dark(), cx)
    });
    draw(cx);
    assert_eq!(style(cx, &view), ChartStyle::CandleSolid);
    let viewport_before = cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()));
    let solid_prims = series_prims(cx, &view);
    assert!(
        solid_prims.iter().any(|p| matches!(p, Prim::Quad { .. })),
        "default solid candles contain bodies"
    );
    assert!(
        solid_prims.iter().any(|p| matches!(p, Prim::Line { .. })),
        "default solid candles contain wicks"
    );
    assert!(
        !solid_prims
            .iter()
            .any(|p| matches!(p, Prim::Polyline { .. }))
    );
    let paint = cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats().paint));
    assert_eq!(paint.skipped_total(), 0, "solid paint has no skipped paths");

    // 相同值：返回 false，不失效缓存、不请求重绘。
    let cached = cx.update(|_, cx| {
        view.read_with(cx, |view, _| view.scene_for_tests().expect("cached scene"))
    });
    let changed = view.update(cx, |view, cx| {
        view.set_chart_style(ChartStyle::CandleSolid, cx)
    });
    assert!(!changed);
    let still_cached = cx.update(|_, cx| {
        view.read_with(cx, |view, _| view.scene_for_tests().expect("cached scene"))
    });
    assert!(Arc::ptr_eq(&cached, &still_cached));

    let mut stroke_prims = Vec::new();
    let mut ohlc_prims = Vec::new();
    for candidate in ChartStyle::ALL {
        let previous = style(cx, &view);
        let changed = view.update(cx, |view, cx| view.set_chart_style(candidate, cx));
        assert_eq!(
            changed,
            candidate != previous,
            "{candidate:?}: change signal"
        );
        if changed {
            draw(cx);
        }
        assert_eq!(style(cx, &view), candidate);
        let paint = cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats().paint));
        assert_eq!(
            paint.skipped_total(),
            0,
            "{candidate:?}: all newly generated primitives are paintable"
        );
        let prims = series_prims(cx, &view);
        assert!(
            !prims.is_empty(),
            "{candidate:?}: series primitives present"
        );
        match candidate {
            ChartStyle::CandleSolid => {
                assert!(prims.iter().any(|p| matches!(p, Prim::Quad { .. })));
                assert!(prims.iter().any(|p| matches!(p, Prim::Line { .. })));
            }
            ChartStyle::CandleStroke => {
                assert!(
                    prims.iter().all(|p| matches!(p, Prim::Line { .. })),
                    "all candles hollow => only border/wick lines"
                );
                stroke_prims = prims;
            }
            ChartStyle::CandleUpStroke | ChartStyle::CandleDownStroke => {
                assert!(prims.iter().any(|p| matches!(p, Prim::Quad { .. })));
                assert!(prims.iter().any(|p| matches!(p, Prim::Line { .. })));
                assert!(!prims.iter().any(|p| matches!(p, Prim::Polyline { .. })));
            }
            ChartStyle::Ohlc => {
                assert!(
                    prims.iter().all(|p| matches!(p, Prim::Line { .. })),
                    "OHLC has no filled candle body"
                );
                ohlc_prims = prims;
            }
            ChartStyle::Area => {
                assert!(
                    prims.iter().all(|p| matches!(p, Prim::Polyline { .. })),
                    "continuous finite closes yield one fill polygon and one open line"
                );
                assert_eq!(prims.len(), 2);
                let mut fills = 0;
                let mut open_lines = 0;
                for prim in &prims {
                    match prim {
                        Prim::Polyline {
                            closed: true,
                            fill: Some(fill),
                            ..
                        } => {
                            fills += 1;
                            assert_eq!(fill.a, AREA_FILL_ALPHA);
                        }
                        Prim::Polyline {
                            closed: false,
                            fill: None,
                            width,
                            color,
                            ..
                        } => {
                            open_lines += 1;
                            assert_eq!(*width, klinegp_core::AREA_LINE_WIDTH);
                            assert_eq!(*color, Theme::dark().series_palette[0]);
                        }
                        other => panic!("unexpected area primitive: {other:?}"),
                    }
                }
                assert_eq!((fills, open_lines), (1, 1));
            }
        }
    }
    assert_ne!(
        stroke_prims, ohlc_prims,
        "hollow candles differ from OHLC bars"
    );

    let changed = view.update(cx, |view, cx| {
        view.set_chart_style(ChartStyle::CandleSolid, cx)
    });
    assert!(changed);
    draw(cx);
    assert_eq!(series_prims(cx, &view), solid_prims, "solid scene restored");
    let paint = cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats().paint));
    assert_eq!(
        paint.skipped_total(),
        0,
        "restored solid paint has no skipped paths"
    );
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport())),
        viewport_before,
        "style changes do not alter viewport or interaction state"
    );
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().len())),
        0,
        "single-pane test fixture keeps indicators empty"
    );
}

#[gpui::test]
fn chart_config_accepts_non_default_area_style_at_construction(cx: &mut TestAppContext) {
    let config = ChartConfig {
        chart_style: ChartStyle::Area,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(60), config, Theme::dark(), cx)
    });
    draw(cx);
    assert_eq!(style(cx, &view), ChartStyle::Area);
    let prims = series_prims(cx, &view);
    assert_eq!(prims.len(), 2);
    assert!(prims.iter().all(|p| matches!(p, Prim::Polyline { .. })));
    assert!(matches!(
        &prims[0],
        Prim::Polyline { closed: true, fill: Some(fill), .. } if fill.a == AREA_FILL_ALPHA
    ));
    assert!(matches!(
        &prims[1],
        Prim::Polyline {
            closed: false,
            fill: None,
            ..
        }
    ));
}
