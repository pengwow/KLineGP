#![cfg(feature = "gpui-test-support")]
//! P25 界面本地化：GPUI 配置、运行时切换、场景 chrome、工具栏与无障碍摘要。

use std::sync::Arc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    Bar, BoxFuture, DEFAULT_LOAD_LIMIT, DataLoader, DataPoint, LoadApply, LoadError, LoadRequest,
    LoadResponse, Locale, Overlay, OverlayId, OverlayKind, Period, RequestTicket, Series, SymbolId,
    Theme,
};
use klinegp_gpui::{ChartConfig, KLineChartView};

const SYMBOL: &str = "P25-LOCALE";
const START_MS: i64 = 1_704_067_200_000;
const BAR_MS: i64 = 60_000;

fn make_series(count: usize, period: Period) -> Series {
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
    Series::from_closed(SymbolId(SYMBOL.to_owned()), period, bars)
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

fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

struct PendingLoader;

impl DataLoader for PendingLoader {
    fn load(&self, _request: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        Box::pin(std::future::pending())
    }
}

const EN_TOOLBAR: [&str; 22] = [
    "Select",
    "Trend Line",
    "Ray",
    "Horizontal Line",
    "Vertical Line",
    "Rectangle",
    "Fibonacci",
    "Retracement",
    "Horizontal Ray",
    "Horizontal Segment",
    "Vertical Ray",
    "Vertical Segment",
    "Straight Line",
    "Price Line",
    "Parallel Channel",
    "Parallel Lines",
    "Brush",
    "Annotation",
    "Tag",
    "Delete",
    "Lock",
    "Theme",
];

const ZH_TOOLBAR: [&str; 22] = [
    "选择",
    "趋势线",
    "射线",
    "水平线",
    "垂直线",
    "矩形",
    "斐波那契",
    "回撤",
    "水平射线",
    "水平线段",
    "垂直射线",
    "垂直线段",
    "直线",
    "价格线",
    "平行通道",
    "平行直线",
    "画笔",
    "标注",
    "标签",
    "删除",
    "锁定",
    "主题",
];

fn toolbar_labels(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<String> {
    let layout = snapshot(cx, view, |view| view.overlay_toolbar_layout()).expect("toolbar layout");
    layout
        .buttons
        .into_iter()
        .map(|button| button.label.to_owned())
        .collect()
}

#[gpui::test]
fn config_locale_switches_all_chrome_live_and_keeps_state(cx: &mut TestAppContext) {
    let config = ChartConfig {
        locale: Locale::EnUs,
        overlay_toolbar: true,
        theme_toggle: true,
        ..ChartConfig::default()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(30, Period::Min1), config, Theme::dark(), cx)
    });
    assert_eq!(snapshot(cx, &view, |view| view.locale()), Locale::EnUs);
    view.update(cx, |view, _| view.set_loader(Arc::new(PendingLoader)));
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    draw(cx);

    let english_texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    assert!(english_texts.iter().any(|text| text == "Params"));
    assert!(english_texts.iter().any(|text| text == "Loading…"));
    assert!(
        !english_texts
            .iter()
            .any(|text| text == "参数" || text == "加载中…")
    );
    assert!(english_texts.iter().all(|text| !has_cjk(text)));
    assert_eq!(toolbar_labels(cx, &view), EN_TOOLBAR);
    let english_summary = snapshot(cx, &view, |view| view.accessibility_summary());
    assert_eq!(
        english_summary.as_ref(),
        "K-line chart P25-LOCALE, period 1 minute, 30 bars, 0 overlays, dark theme"
    );
    let viewport_before = snapshot(cx, &view, |view| view.viewport());
    let indicator_keys_before = snapshot(cx, &view, |view| {
        view.indicators()
            .entries()
            .iter()
            .map(|entry| entry.builtin_key().cloned().expect("builtin indicator"))
            .collect::<Vec<_>>()
    });
    let macd_id = snapshot(cx, &view, |view| {
        view.indicators()
            .entries()
            .iter()
            .find(|entry| {
                entry
                    .builtin_key()
                    .is_some_and(|key| key.kind == klinegp_core::IndicatorKind::Macd)
            })
            .map(|entry| entry.id())
            .expect("default indicators include MACD")
    });
    assert!(view.update(cx, |view, cx| view.open_param_dialog(macd_id, cx)));
    draw(cx);
    let dialog_texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    for expected in [
        "Indicator Settings · MACD",
        "Fast",
        "Slow",
        "Signal",
        "Cancel",
        "OK",
        "Params",
        "Loading…",
    ] {
        assert!(
            dialog_texts.iter().any(|text| text == expected),
            "missing {expected:?}"
        );
    }
    assert!(dialog_texts.iter().all(|text| !has_cjk(text)));
    let scene_before = snapshot(cx, &view, |view| view.scene_for_tests()).expect("scene cache");
    assert!(!view.update(cx, |view, cx| view.set_locale(Locale::EnUs, cx)));
    assert!(view.update(cx, |view, cx| view.set_locale(Locale::ZhCn, cx)));
    assert_eq!(snapshot(cx, &view, |view| view.locale()), Locale::ZhCn);
    let dialog_after = snapshot(cx, &view, |view| {
        let dialog = view.param_dialog().expect("dialog remains open");
        (
            dialog.locale(),
            dialog.title(),
            dialog.labels().to_vec(),
            dialog.fields().to_vec(),
        )
    });
    assert_eq!(
        dialog_after,
        (
            Locale::ZhCn,
            "指标参数 · MACD".to_owned(),
            vec!["快线", "慢线", "信号"],
            vec!["12".to_owned(), "26".to_owned(), "9".to_owned()]
        )
    );
    assert_eq!(snapshot(cx, &view, |view| view.viewport()), viewport_before);
    let indicator_keys_after = snapshot(cx, &view, |view| {
        view.indicators()
            .entries()
            .iter()
            .map(|entry| entry.builtin_key().cloned().expect("builtin indicator"))
            .collect::<Vec<_>>()
    });
    assert_eq!(indicator_keys_after, indicator_keys_before);
    assert_eq!(snapshot(cx, &view, |view| view.series().len()), 30);
    assert_eq!(snapshot(cx, &view, |view| view.overlays().len()), 0);
    draw(cx);
    let chinese_texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    for expected in [
        "指标参数 · MACD",
        "快线",
        "慢线",
        "信号",
        "取消",
        "确定",
        "参数",
        "加载中…",
    ] {
        assert!(
            chinese_texts.iter().any(|text| text == expected),
            "missing {expected:?}"
        );
    }
    for stale in [
        "Indicator Settings · MACD",
        "Fast",
        "Cancel",
        "Params",
        "Loading…",
    ] {
        assert!(
            !chinese_texts.iter().any(|text| text == stale),
            "stale English text {stale:?}"
        );
    }
    assert_eq!(toolbar_labels(cx, &view), ZH_TOOLBAR);
    let chinese_summary = snapshot(cx, &view, |view| view.accessibility_summary());
    assert_eq!(
        chinese_summary.as_ref(),
        "K 线图 P25-LOCALE，周期 1 分钟，共 30 根 K 线，0 个画线，深色主题"
    );
    let scene_after = snapshot(cx, &view, |view| view.scene_for_tests()).expect("new scene cache");
    assert!(
        !Arc::ptr_eq(&scene_before, &scene_after),
        "locale switch rebuilds the shared scene"
    );
}

#[gpui::test]
fn default_chinese_switches_to_english_for_error_dialog_and_selection_summary(
    cx: &mut TestAppContext,
) {
    let config = ChartConfig {
        overlay_toolbar: true,
        theme_toggle: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(30, Period::Min5), config, Theme::dark(), cx)
    });
    assert_eq!(snapshot(cx, &view, |view| view.locale()), Locale::ZhCn);
    view.update(cx, |view, _| view.set_loader(Arc::new(PendingLoader)));
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    let ticket = RequestTicket {
        generation: 1,
        kind: klinegp_core::LoadKind::Latest,
        request: LoadRequest {
            symbol: SymbolId(SYMBOL.to_owned()),
            period: Period::Min5,
            before_ts: None,
            limit: DEFAULT_LOAD_LIMIT,
        },
    };
    let failed = view.update(cx, |view, cx| {
        view.apply_load_result(&ticket, Err(LoadError::new("network down", true)), cx)
    });
    assert_eq!(failed, LoadApply::Failed { retryable: true });
    draw(cx);
    assert_eq!(toolbar_labels(cx, &view), ZH_TOOLBAR);
    let zh_texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    assert!(
        zh_texts
            .iter()
            .any(|text| text == "加载失败：network down · 点击重试")
    );
    let zh_summary = snapshot(cx, &view, |view| view.accessibility_summary());
    assert_eq!(
        zh_summary.as_ref(),
        "K 线图 P25-LOCALE，周期 5 分钟，共 30 根 K 线，0 个画线，深色主题"
    );

    assert!(view.update(cx, |view, cx| view.set_locale(Locale::EnUs, cx)));
    draw(cx);
    let en_texts = snapshot(cx, &view, |view| view.scene_texts_for_tests());
    assert!(
        en_texts
            .iter()
            .any(|text| text == "Load failed: network down · Click to retry")
    );
    assert!(
        !en_texts
            .iter()
            .any(|text| text.contains('：') || text.contains("点击重试"))
    );
    assert_eq!(toolbar_labels(cx, &view), EN_TOOLBAR);
    let en_summary = snapshot(cx, &view, |view| view.accessibility_summary());
    assert_eq!(
        en_summary.as_ref(),
        "K-line chart P25-LOCALE, period 5 minutes, 30 bars, 0 overlays, dark theme"
    );
    assert!(snapshot(cx, &view, |view| view.load_retry_rect()).is_some());

    let overlay = Overlay::new(
        OverlayId(11),
        OverlayKind::TrendLine,
        [
            DataPoint {
                time_ms: (START_MS + 5 * BAR_MS) as f64,
                price: 101.0,
            },
            DataPoint {
                time_ms: (START_MS + 15 * BAR_MS) as f64,
                price: 104.0,
            },
        ],
    )
    .expect("valid overlay");
    view.update(cx, |view, cx| view.replace_overlays(vec![overlay], cx))
        .expect("replace overlays");
    assert!(view.update(cx, |view, cx| view.select_overlay(OverlayId(11), cx)));
    let selected = snapshot(cx, &view, |view| view.accessibility_summary());
    assert_eq!(
        selected.as_ref(),
        "K-line chart P25-LOCALE, period 5 minutes, 30 bars, 1 overlays, selected Trend Line, dark theme"
    );
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::HorizontalLine), cx)
    }));
    let tool = snapshot(cx, &view, |view| view.accessibility_summary());
    assert_eq!(
        tool.as_ref(),
        "K-line chart P25-LOCALE, period 5 minutes, 30 bars, 1 overlays, active tool Horizontal Line, dark theme"
    );
    assert!(view.update(cx, |view, cx| view.toggle_theme(cx)));
    let light = snapshot(cx, &view, |view| view.accessibility_summary());
    assert_eq!(
        light.as_ref(),
        "K-line chart P25-LOCALE, period 5 minutes, 30 bars, 1 overlays, active tool Horizontal Line, light theme"
    );
    assert!(!has_cjk(&light));
    assert!(view.update(cx, |view, cx| view.set_locale(Locale::ZhCn, cx)));
    let back = snapshot(cx, &view, |view| view.accessibility_summary());
    assert_eq!(
        back.as_ref(),
        "K 线图 P25-LOCALE，周期 5 分钟，共 30 根 K 线，1 个画线，当前工具水平线，浅色主题"
    );
    let keys = snapshot(cx, &view, |view| {
        view.overlays()
            .iter()
            .map(|overlay| (overlay.id, overlay.kind))
            .collect::<Vec<_>>()
    });
    assert_eq!(keys, vec![(OverlayId(11), OverlayKind::TrendLine)]);
}
