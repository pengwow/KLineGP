//! P25 界面本地化：语言标签、指标参数文案、弹窗与场景 builder 的双语行为。

use klinegp_core::indicator::{IndicatorId, IndicatorKey, IndicatorParamError};
use klinegp_core::scene::{
    Prim, Scene, SceneBuilder, build_legends, build_legends_with_locale, build_load_banner,
    build_load_banner_with_locale, build_param_dialog,
};
use klinegp_core::{
    ChartLayout, IndicatorKind, IndicatorSet, LoadStatus, Locale, ParamDialog, Rect, Theme,
    default_analysis_indicators,
};

fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn texts(scene: &Scene) -> Vec<String> {
    scene
        .prims
        .iter()
        .filter_map(|prim| match &prim.prim {
            Prim::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

fn replace_field(dialog: &mut ParamDialog, text: &str) {
    while dialog.backspace() {}
    for ch in text.chars() {
        assert!(dialog.input_char(ch), "input_char rejected {ch:?}");
    }
}

#[test]
fn locale_tags_round_trip_and_default_is_chinese() {
    assert_eq!(Locale::default(), Locale::ZhCn);
    assert_eq!(Locale::ALL, [Locale::ZhCn, Locale::EnUs]);
    assert_eq!(Locale::ZhCn.as_str(), "zh-CN");
    assert_eq!(Locale::EnUs.as_str(), "en-US");
    for locale in Locale::ALL {
        assert_eq!(Locale::parse(locale.as_str()), Some(locale));
        let json = serde_json::to_string(&locale).expect("serialize locale");
        assert_eq!(serde_json::from_str::<Locale>(&json).unwrap(), locale);
    }
    assert_eq!(serde_json::to_string(&Locale::ZhCn).unwrap(), "\"zh-cn\"");
    assert_eq!(serde_json::to_string(&Locale::EnUs).unwrap(), "\"en-us\"");
    assert_eq!(Locale::parse("ZH_cn"), Some(Locale::ZhCn));
    assert_eq!(Locale::parse("EN_us"), Some(Locale::EnUs));
    assert_eq!(Locale::parse("fr-FR"), None);
    assert_eq!(Locale::parse(""), None);
    assert!(serde_json::from_str::<Locale>("\"fr-fr\"").is_err());
}

#[test]
fn every_indicator_has_complete_english_and_legacy_chinese_labels() {
    for kind in IndicatorKind::ALL {
        let zh = kind.param_labels();
        let en = kind.param_labels_for(Locale::EnUs);
        assert_eq!(zh, kind.param_labels_for(Locale::ZhCn));
        assert_eq!(zh.len(), kind.param_count(), "zh labels for {kind:?}");
        assert_eq!(en.len(), zh.len(), "en label count for {kind:?}");
        assert!(en.iter().all(|label| !label.is_empty() && !has_cjk(label)));
        assert!(
            en.iter().all(|label| label.is_ascii()),
            "en labels for {kind:?}"
        );
    }
    assert_eq!(
        IndicatorKind::Macd.param_labels_for(Locale::EnUs),
        &["Fast", "Slow", "Signal"]
    );
    assert_eq!(
        IndicatorKind::Kdj.param_labels_for(Locale::EnUs),
        &["Period", "K Smoothing", "D Smoothing"]
    );
    assert_eq!(
        IndicatorKind::Cr.param_labels_for(Locale::EnUs),
        &[
            "Period",
            "MA1 Period",
            "MA2 Period",
            "MA3 Period",
            "MA4 Period"
        ]
    );
    assert_eq!(
        IndicatorKind::Sar.param_labels_for(Locale::EnUs),
        &["Start Factor", "Acceleration Step", "Max Factor"]
    );
    assert_eq!(
        IndicatorKind::Ao.param_labels_for(Locale::EnUs),
        &["Short Period", "Long Period"]
    );
    assert_eq!(
        IndicatorKind::Vol.param_labels_for(Locale::EnUs),
        &[] as &[&str]
    );
    assert_eq!(IndicatorKind::Boll.param_labels(), &["周期", "倍数"]);
    assert_eq!(IndicatorKind::Ao.param_labels(), &["短周期", "长周期"]);
}

#[test]
fn dialog_locale_is_preserved_per_instance_and_switches_in_place() {
    let key = IndicatorKey::macd(12, 26, 9);
    let legacy = ParamDialog::new(IndicatorId(3), key.clone());
    assert_eq!(legacy.locale(), Locale::ZhCn);
    assert_eq!(legacy.title(), "指标参数 · MACD");
    assert_eq!(legacy.labels(), &["快线", "慢线", "信号"]);
    assert!(
        ParamDialog::try_new_with_locale(IndicatorId(4), IndicatorKey::vol(), Locale::EnUs)
            .is_none()
    );

    let mut dialog = ParamDialog::new_with_locale(IndicatorId(3), key, Locale::EnUs);
    assert_eq!(dialog.locale(), Locale::EnUs);
    assert_eq!(dialog.title(), "Indicator Settings · MACD");
    assert_eq!(dialog.labels(), &["Fast", "Slow", "Signal"]);
    assert_eq!(dialog.fields(), &["12", "26", "9"]);
    assert_eq!(dialog.active_field(), Some(0));
    assert!(!dialog.set_locale(Locale::EnUs));
    assert_eq!(dialog.fields(), &["12", "26", "9"]);

    replace_field(&mut dialog, "");
    let error = dialog.confirm().unwrap_err().to_owned();
    assert_eq!(error, "Parameter 1 is not a valid number");
    assert_eq!(dialog.error(), Some(error.as_str()));
    assert_eq!(dialog.fields(), &["", "26", "9"]);
    assert_eq!(dialog.active_field(), Some(0));

    assert!(dialog.set_locale(Locale::ZhCn));
    assert_eq!(dialog.error(), None, "old-language error is cleared");
    assert_eq!(dialog.title(), "指标参数 · MACD");
    assert_eq!(dialog.labels(), &["快线", "慢线", "信号"]);
    assert_eq!(dialog.fields(), &["", "26", "9"]);
    assert_eq!(dialog.active_field(), Some(0));
    let error = dialog.confirm().unwrap_err().to_owned();
    assert_eq!(error, "第 1 个参数不是有效数字");

    replace_field(&mut dialog, "30");
    assert!(dialog.confirm().is_err());
    assert_eq!(dialog.error(), Some("MACD 快线周期必须小于慢线周期"));
    assert!(dialog.set_locale(Locale::EnUs));
    assert_eq!(dialog.error(), None);
    assert!(dialog.confirm().is_err());
    assert_eq!(
        dialog.error(),
        Some("invalid indicator parameter relation: MACD fast must be less than slow")
    );
    assert!(dialog.set_locale(Locale::ZhCn));
    assert!(dialog.confirm().is_err());
    assert_eq!(dialog.error(), Some("MACD 快线周期必须小于慢线周期"));
}

#[test]
fn indicator_param_errors_have_bilingual_messages() {
    let errors = [
        (
            IndicatorParamError::WrongCount {
                expected: 2,
                got: 1,
            },
            "参数个数不符：期望 2 个，实际 1 个",
            "expected 2 parameters, got 1",
        ),
        (
            IndicatorParamError::NonFinite,
            "指标参数不是有限数",
            "indicator parameter is not finite",
        ),
        (
            IndicatorParamError::NotInteger { index: 1 },
            "指标参数下标 1 必须是整数",
            "indicator parameter at index 1 must be an integer",
        ),
        (
            IndicatorParamError::OutOfRange { index: 2 },
            "指标参数下标 2 超出允许范围",
            "indicator parameter at index 2 is out of range",
        ),
        (
            IndicatorParamError::InvalidRelation("SMA weight must not exceed period"),
            "SMA 权重不能超过周期",
            "invalid indicator parameter relation: SMA weight must not exceed period",
        ),
        (
            IndicatorParamError::InvalidRelation("AO short period must be less than long period"),
            "AO 短周期必须小于长周期",
            "invalid indicator parameter relation: AO short period must be less than long period",
        ),
        (
            IndicatorParamError::InvalidRelation("SAR start factor must not exceed max factor"),
            "SAR 起始加速因子不能超过加速上限",
            "invalid indicator parameter relation: SAR start factor must not exceed max factor",
        ),
        (
            IndicatorParamError::InvalidRelation("custom relation"),
            "指标参数关系无效：custom relation",
            "invalid indicator parameter relation: custom relation",
        ),
    ];
    for (error, zh, en) in errors {
        assert_eq!(error.localized_message(Locale::ZhCn), zh);
        assert_eq!(error.localized_message(Locale::EnUs), en);
        assert_eq!(error.to_string(), en);
    }
}

#[test]
fn english_legend_load_banner_and_dialog_texts_follow_locale_contract() {
    let chart: ChartLayout = ChartLayout::analysis_default();
    let solved = chart.solve(Rect::new(0.0, 0.0, 1000.0, 600.0));
    let set = IndicatorSet::from_bindings(&default_analysis_indicators());
    let theme = Theme::dark();

    let mut zh_builder = SceneBuilder::new();
    let zh_hits = build_legends(&mut zh_builder, &solved, &chart, &set, &theme);
    let zh_legend = zh_builder.finish();
    let mut en_builder = SceneBuilder::new();
    let en_hits =
        build_legends_with_locale(&mut en_builder, &solved, &chart, &set, &theme, Locale::EnUs);
    let en_legend = en_builder.finish();
    assert_eq!(en_hits.len(), zh_hits.len());
    for (en, zh) in en_hits.iter().zip(zh_hits.iter()) {
        assert_eq!(
            en.action, zh.action,
            "locale preserves legend actions and order"
        );
        assert_eq!(
            en.rect.y, zh.rect.y,
            "default width keeps legend rows stable"
        );
        assert_eq!(en.rect.height, zh.rect.height);
        assert!(en.rect.width > 0.0 && en.rect.x >= 0.0);
    }
    assert!(
        en_hits[1].rect.width > zh_hits[1].rect.width,
        "longer English params label gets a wider hit target"
    );
    assert_eq!(en_legend.prims.len(), zh_legend.prims.len());
    let zh_texts = texts(&zh_legend);
    let en_texts = texts(&en_legend);
    assert!(zh_texts.iter().any(|text| text == "参数"));
    assert!(!en_texts.iter().any(|text| text == "参数" || has_cjk(text)));
    assert_eq!(
        en_texts
            .iter()
            .filter(|text| text.as_str() == "Params")
            .count(),
        4
    );

    let available = Rect::new(0.0, 0.0, 400.0, 200.0);
    let cases = [
        (LoadStatus::Loading, "加载中…", "Loading…"),
        (
            LoadStatus::Error {
                message: "gateway down".to_owned(),
                retryable: false,
            },
            "加载失败：gateway down",
            "Load failed: gateway down",
        ),
        (
            LoadStatus::Error {
                message: "timeout".to_owned(),
                retryable: true,
            },
            "加载失败：timeout · 点击重试",
            "Load failed: timeout · Click to retry",
        ),
    ];
    for (status, zh, en) in cases {
        let mut builder = SceneBuilder::new();
        let zh_layout = build_load_banner(&mut builder, available, &status, &theme).unwrap();
        let _ = builder.finish();
        let mut builder = SceneBuilder::new();
        let en_layout =
            build_load_banner_with_locale(&mut builder, available, &status, &theme, Locale::EnUs)
                .unwrap();
        let scene = builder.finish();
        assert_eq!(zh_layout.text, zh);
        assert_eq!(en_layout.text, en);
        assert!(!has_cjk(&en_layout.text));
        assert!(texts(&scene).iter().any(|text| text == en));
    }
    let narrow = Rect::new(0.0, 0.0, 300.0, 200.0);
    let status = LoadStatus::Error {
        message: "gateway down".to_owned(),
        retryable: true,
    };
    let mut builder = SceneBuilder::new();
    let layout =
        build_load_banner_with_locale(&mut builder, narrow, &status, &theme, Locale::EnUs).unwrap();
    let _ = builder.finish();
    assert!(layout.text.starts_with("Load failed: "));
    assert!(layout.text.ends_with(" · Click to retry"));
    assert!(layout.text.contains('…'));
    assert!(!layout.text.contains("gateway down"));
    assert!(layout.retry_rect.is_some());
    assert!(layout.rect.right() <= narrow.right() + 1e-9);

    let available = Rect::new(0.0, 0.0, 800.0, 600.0);
    let zh_dialog = ParamDialog::new(IndicatorId(3), IndicatorKey::macd(12, 26, 9));
    let en_dialog =
        ParamDialog::new_with_locale(IndicatorId(3), IndicatorKey::macd(12, 26, 9), Locale::EnUs);
    let mut builder = SceneBuilder::new();
    let zh_layout = build_param_dialog(&mut builder, available, &zh_dialog, &theme);
    let zh_scene = builder.finish();
    let mut builder = SceneBuilder::new();
    let en_layout = build_param_dialog(&mut builder, available, &en_dialog, &theme);
    let en_scene = builder.finish();
    assert_eq!(
        en_layout, zh_layout,
        "title/language does not change dialog geometry"
    );
    let zh_dialog_texts = texts(&zh_scene);
    let en_dialog_texts = texts(&en_scene);
    assert!(zh_dialog_texts.iter().any(|text| text == "指标参数 · MACD"));
    assert!(zh_dialog_texts.iter().any(|text| text == "取消"));
    assert!(zh_dialog_texts.iter().any(|text| text == "确定"));
    assert!(
        en_dialog_texts
            .iter()
            .any(|text| text == "Indicator Settings · MACD")
    );
    for label in ["Fast", "Slow", "Signal", "Cancel", "OK"] {
        assert!(
            en_dialog_texts.iter().any(|text| text == label),
            "missing dialog text {label}"
        );
    }
    assert!(en_dialog_texts.iter().all(|text| !has_cjk(text)));
}
