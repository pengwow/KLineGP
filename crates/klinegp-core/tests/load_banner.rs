//! P5 加载状态胶囊：文本/命中区、布局边界、主题配色、截断与 `Layer::Status`。

use klinegp_core::geometry::{Point, Rect};
use klinegp_core::loader::LoadStatus;
use klinegp_core::scene::load_status::*;
use klinegp_core::scene::{Layer, Prim, Scene, SceneBuilder, TextAlign, TextBaseline};
use klinegp_core::theme::{Color, Theme};

const AVAILABLE: Rect = Rect::new(0.0, 0.0, 400.0, 200.0);
const PAD_X: f64 = 8.0;
const CORNER_RADIUS: f64 = 4.0;

#[derive(Clone, Debug)]
struct QuadInfo {
    rect: Rect,
    color: Color,
    corner_radius: f64,
}

#[derive(Clone, Debug)]
struct TextInfo {
    pos: Point,
    text: String,
    size: f64,
    color: Color,
    align: TextAlign,
    baseline: TextBaseline,
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        close(actual, expected),
        "{what}: expected {expected}, got {actual}"
    );
}

fn assert_inside(inner: Rect, outer: Rect) {
    assert!(
        inner.left() >= outer.left() - 1e-9
            && inner.right() <= outer.right() + 1e-9
            && inner.top() >= outer.top() - 1e-9
            && inner.bottom() <= outer.bottom() + 1e-9,
        "rect {inner:?} must stay inside {outer:?}"
    );
}

fn build(available: Rect, status: &LoadStatus, theme: &Theme) -> (Scene, Option<LoadBannerLayout>) {
    let mut builder = SceneBuilder::new();
    let layout = build_load_banner(&mut builder, available, status, theme);
    (builder.finish(), layout)
}

fn quads(scene: &Scene) -> Vec<QuadInfo> {
    scene
        .prims
        .iter()
        .filter_map(|prim| match &prim.prim {
            Prim::Quad {
                rect,
                color,
                corner_radius,
            } => Some(QuadInfo {
                rect: *rect,
                color: *color,
                corner_radius: *corner_radius,
            }),
            _ => None,
        })
        .collect()
}

fn texts(scene: &Scene) -> Vec<TextInfo> {
    scene
        .prims
        .iter()
        .filter_map(|prim| match &prim.prim {
            Prim::Text {
                pos,
                text,
                size,
                color,
                align,
                baseline,
            } => Some(TextInfo {
                pos: *pos,
                text: text.to_string(),
                size: *size,
                color: *color,
                align: *align,
                baseline: *baseline,
            }),
            _ => None,
        })
        .collect()
}

fn estimate_width(text: &str) -> f64 {
    let text_width: f64 = text
        .chars()
        .map(|ch| {
            if ch.is_ascii() {
                LOAD_BANNER_FONT_SIZE * 0.62
            } else {
                LOAD_BANNER_FONT_SIZE
            }
        })
        .sum();
    text_width + 2.0 * PAD_X
}

#[test]
fn idle_and_loaded_draw_nothing() {
    let theme = Theme::dark();
    for status in [LoadStatus::Idle, LoadStatus::Loaded] {
        let (scene, layout) = build(AVAILABLE, &status, &theme);
        assert_eq!(layout, None);
        assert!(scene.prims.is_empty());
        assert!(scene.clips.is_empty());
    }
}

#[test]
fn loading_banner_has_expected_text_geometry_and_styles() {
    let theme = Theme::dark();
    let (scene, layout) = build(AVAILABLE, &LoadStatus::Loading, &theme);
    let layout = layout.expect("loading banner layout");
    assert_eq!(layout.text, "加载中…");
    assert_eq!(layout.retry_rect, None);
    assert_eq!(layout.rect.height, LOAD_BANNER_HEIGHT);
    assert_eq!(LOAD_BANNER_HEIGHT, 26.0);
    assert_eq!(LOAD_BANNER_FONT_SIZE, 12.0);
    assert_eq!(LOAD_BANNER_MARGIN, 10.0);
    assert_close(
        layout.rect.top(),
        AVAILABLE.top() + LOAD_BANNER_MARGIN,
        "top inset",
    );
    assert_close(
        layout.rect.right(),
        AVAILABLE.right() - LOAD_BANNER_MARGIN,
        "right inset",
    );
    assert_close(
        layout.rect.width,
        estimate_width(&layout.text),
        "estimated width",
    );
    assert_inside(layout.rect, AVAILABLE);

    assert_eq!(scene.prims.len(), 2);
    assert!(scene.clips.is_empty());
    let quad_list = quads(&scene);
    let text_list = texts(&scene);
    assert_eq!(quad_list.len(), 1);
    assert_eq!(text_list.len(), 1);
    let quad = &quad_list[0];
    let text = &text_list[0];
    assert_eq!(quad.rect, layout.rect);
    assert_eq!(quad.color, theme.tooltip_bg);
    assert_close(quad.corner_radius, CORNER_RADIUS, "corner radius");
    assert_eq!(text.text, layout.text);
    assert_eq!(text.size, LOAD_BANNER_FONT_SIZE);
    assert_eq!(text.color, theme.tooltip_text);
    assert_eq!(text.align, TextAlign::Left);
    assert_eq!(text.baseline, TextBaseline::Middle);
    assert_close(text.pos.x, quad.rect.left() + PAD_X, "text left pad");
    assert_close(
        text.pos.y,
        quad.rect.top() + LOAD_BANNER_HEIGHT / 2.0,
        "text vertical center",
    );
    assert!(text.pos.x > quad.rect.left() && text.pos.x < quad.rect.right());
    assert!(text.pos.y > quad.rect.top() && text.pos.y < quad.rect.bottom());
    for prim in &scene.prims {
        assert_eq!(prim.layer, Layer::Status);
        assert_eq!(prim.clip, None);
    }
}

#[test]
fn error_banner_non_retryable_uses_message_without_retry_hint() {
    let theme = Theme::dark();
    let status = LoadStatus::Error {
        message: "gateway down".to_owned(),
        retryable: false,
    };
    let (scene, layout) = build(AVAILABLE, &status, &theme);
    let layout = layout.expect("error banner layout");
    assert_eq!(layout.text, "加载失败：gateway down");
    assert_eq!(layout.retry_rect, None);
    assert_inside(layout.rect, AVAILABLE);
    assert_close(
        layout.rect.width,
        estimate_width(&layout.text),
        "estimated width",
    );
    assert_eq!(texts(&scene)[0].text, layout.text);
}

#[test]
fn error_banner_retryable_appends_hint_and_sets_retry_rect_to_banner() {
    let theme = Theme::dark();
    let status = LoadStatus::Error {
        message: "timeout".to_owned(),
        retryable: true,
    };
    let (scene, layout) = build(AVAILABLE, &status, &theme);
    let layout = layout.expect("retryable error layout");
    assert_eq!(layout.text, "加载失败：timeout · 点击重试");
    assert_eq!(layout.retry_rect, Some(layout.rect));
    assert_inside(layout.rect, AVAILABLE);
    assert_eq!(quads(&scene)[0].rect, layout.rect);
    assert_eq!(texts(&scene)[0].text, layout.text);
    assert_close(
        layout.rect.width,
        estimate_width(&layout.text),
        "estimated width",
    );
}

#[test]
fn chinese_error_message_width_keeps_full_retry_hint_inside_available() {
    let theme = Theme::dark();
    let available = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let status = LoadStatus::Error {
        message: "模拟网络超时".to_owned(),
        retryable: true,
    };
    let (scene, layout) = build(available, &status, &theme);
    let layout = layout.expect("Chinese retryable error layout");
    assert_eq!(layout.text, "加载失败：模拟网络超时 · 点击重试");
    assert_eq!(layout.retry_rect, Some(layout.rect));
    assert_inside(layout.rect, available);
    assert_close(
        layout.rect.right(),
        available.right() - LOAD_BANNER_MARGIN,
        "right inset",
    );
    assert_close(
        layout.rect.width,
        estimate_width(&layout.text),
        "CJK glyph widths must be part of the banner width",
    );
    assert!(estimate_width(&layout.text) >= 12.0 * 15.0 + 2.0 * PAD_X - 1e-9);
    assert_eq!(texts(&scene)[0].text, layout.text);
}

#[test]
fn banner_quad_and_text_positions_stay_inside_available() {
    let theme = Theme::dark();
    let available = Rect::new(13.5, 7.25, 320.0, 120.0);
    let statuses = [
        LoadStatus::Loading,
        LoadStatus::Error {
            message: "network".to_owned(),
            retryable: false,
        },
        LoadStatus::Error {
            message: "network".to_owned(),
            retryable: true,
        },
    ];
    for status in statuses {
        let (scene, layout) = build(available, &status, &theme);
        let layout = layout.expect("banner expected");
        let quad = &quads(&scene)[0];
        let text = &texts(&scene)[0];
        assert_inside(layout.rect, available);
        assert_inside(quad.rect, available);
        assert_eq!(quad.rect, layout.rect);
        assert_close(
            quad.rect.right(),
            available.right() - LOAD_BANNER_MARGIN,
            "right inset",
        );
        assert_close(
            quad.rect.top(),
            available.top() + LOAD_BANNER_MARGIN,
            "top inset",
        );
        assert!(text.pos.x >= quad.rect.left() && text.pos.x <= quad.rect.right());
        assert!(text.pos.y >= quad.rect.top() && text.pos.y <= quad.rect.bottom());
        assert!(text.pos.x >= available.left() && text.pos.x <= available.right());
        assert!(text.pos.y >= available.top() && text.pos.y <= available.bottom());
        if let Some(retry_rect) = layout.retry_rect {
            assert_eq!(retry_rect, layout.rect);
            assert_inside(retry_rect, available);
        }
    }
}

#[test]
fn banner_quad_and_text_colors_come_from_theme_tokens() {
    let mut theme = Theme::dark();
    theme.tooltip_bg = Color {
        r: 1,
        g: 2,
        b: 3,
        a: 4,
    };
    theme.tooltip_text = Color {
        r: 250,
        g: 240,
        b: 230,
        a: 220,
    };
    let status = LoadStatus::Error {
        message: "boom".to_owned(),
        retryable: true,
    };
    let (scene, _) = build(AVAILABLE, &status, &theme);
    let quad = &quads(&scene)[0];
    let text = &texts(&scene)[0];
    assert_eq!(quad.color, theme.tooltip_bg);
    assert_eq!(text.color, theme.tooltip_text);
    assert_ne!(quad.color, Theme::dark().tooltip_bg);
    assert_ne!(text.color, Theme::dark().tooltip_text);

    let light = Theme::light();
    let (light_scene, _) = build(AVAILABLE, &status, &light);
    assert_eq!(quads(&light_scene)[0].color, light.tooltip_bg);
    assert_eq!(texts(&light_scene)[0].color, light.tooltip_text);
}

#[test]
fn invalid_available_returns_none_without_registering_prims() {
    let theme = Theme::dark();
    let invalid = [
        Rect::new(0.0, 0.0, 0.0, 200.0),
        Rect::new(0.0, 0.0, 400.0, 0.0),
        Rect::new(0.0, 0.0, -10.0, 200.0),
        Rect::new(0.0, 0.0, 400.0, -10.0),
        Rect::new(f64::NAN, 0.0, 400.0, 200.0),
        Rect::new(0.0, f64::NAN, 400.0, 200.0),
        Rect::new(0.0, 0.0, f64::NAN, 200.0),
        Rect::new(0.0, 0.0, 400.0, f64::INFINITY),
        Rect::new(f64::NEG_INFINITY, 0.0, 400.0, 200.0),
        Rect::new(f64::MAX, 0.0, f64::MAX, 200.0),
    ];
    for available in invalid {
        for status in [
            LoadStatus::Loading,
            LoadStatus::Error {
                message: "boom".to_owned(),
                retryable: true,
            },
        ] {
            let (scene, layout) = build(available, &status, &theme);
            assert_eq!(layout, None, "available {available:?} must be rejected");
            assert!(scene.prims.is_empty());
        }
    }
}

#[test]
fn too_small_available_returns_none_without_panicking() {
    let theme = Theme::dark();
    let too_small = [
        Rect::new(0.0, 0.0, 10.0, 200.0),
        Rect::new(0.0, 0.0, 30.0, 200.0),
        Rect::new(0.0, 0.0, 43.0, 200.0),
        Rect::new(0.0, 0.0, 400.0, 20.0),
        Rect::new(0.0, 0.0, 400.0, 45.0),
        Rect::new(0.0, 0.0, 43.0, 45.0),
    ];
    for available in too_small {
        let (scene, layout) = build(available, &LoadStatus::Loading, &theme);
        assert_eq!(layout, None, "available {available:?} cannot fit banner");
        assert!(scene.prims.is_empty());
    }
}

#[test]
fn long_error_message_is_truncated_with_ellipsis_and_stays_inside_available() {
    let theme = Theme::dark();
    let available = Rect::new(5.0, 5.0, 200.0, 100.0);
    let message = "错".repeat(200);
    let status = LoadStatus::Error {
        message: message.clone(),
        retryable: false,
    };
    let (scene, layout) = build(available, &status, &theme);
    let layout = layout.expect("truncated banner layout");
    assert_eq!(layout.text, format!("加载失败：{}…", "错".repeat(7)));
    assert!(!layout.text.contains(&message));
    assert_eq!(layout.retry_rect, None);
    assert_inside(layout.rect, available);
    assert_eq!(quads(&scene)[0].rect, layout.rect);
    assert_eq!(texts(&scene)[0].text, layout.text);
    assert!(estimate_width(&layout.text) <= layout.rect.width + 1e-9);
    assert!(layout.rect.width <= available.width - 2.0 * LOAD_BANNER_MARGIN + 1e-9);
}

#[test]
fn long_retryable_message_keeps_retry_hint_and_retry_rect() {
    let theme = Theme::dark();
    let available = Rect::new(0.0, 0.0, 240.0, 100.0);
    let message = "错".repeat(300);
    let status = LoadStatus::Error {
        message,
        retryable: true,
    };
    let (scene, layout) = build(available, &status, &theme);
    let layout = layout.expect("truncated retryable layout");
    assert_eq!(
        layout.text,
        format!("加载失败：{}… · 点击重试", "错".repeat(4))
    );
    assert!(estimate_width(&layout.text) <= layout.rect.width + 1e-9);
    assert!(layout.rect.width <= available.width - 2.0 * LOAD_BANNER_MARGIN + 1e-9);
    assert!(layout.text.starts_with("加载失败："));
    assert!(layout.text.ends_with(" · 点击重试"));
    assert!(layout.text.contains('…'));
    assert_eq!(layout.retry_rect, Some(layout.rect));
    assert_inside(layout.rect, available);
    assert_eq!(quads(&scene)[0].rect, layout.rect);
    assert_eq!(texts(&scene)[0].text, layout.text);
}

#[test]
fn narrow_loading_banner_truncates_with_ellipsis_and_stays_inside() {
    let theme = Theme::dark();
    let available = Rect::new(0.0, 0.0, 60.0, 60.0);
    let (scene, layout) = build(available, &LoadStatus::Loading, &theme);
    let layout = layout.expect("narrow loading banner");
    assert_eq!(layout.text, "加…");
    assert_eq!(layout.retry_rect, None);
    assert_inside(layout.rect, available);
    assert_eq!(quads(&scene)[0].rect, layout.rect);
    assert_eq!(texts(&scene)[0].text, layout.text);
}

#[test]
fn empty_error_message_still_renders_prefix() {
    let theme = Theme::dark();
    let status = LoadStatus::Error {
        message: String::new(),
        retryable: false,
    };
    let (scene, layout) = build(AVAILABLE, &status, &theme);
    let layout = layout.expect("empty message banner");
    assert_eq!(layout.text, "加载失败：");
    assert_eq!(layout.retry_rect, None);
    assert_inside(layout.rect, AVAILABLE);
    assert_eq!(texts(&scene)[0].text, layout.text);
}

#[test]
fn layer_status_is_appended_after_legend_and_banner_uses_it_without_clip() {
    let ordered = [
        Layer::Background,
        Layer::Grid,
        Layer::Series,
        Layer::Axis,
        Layer::Overlay,
        Layer::Crosshair,
        Layer::Tooltip,
        Layer::Legend,
        Layer::Status,
    ];
    for pair in ordered.windows(2) {
        assert!(pair[0] < pair[1], "layer order must be ascending");
    }
    assert_eq!(ordered.last(), Some(&Layer::Status));

    let theme = Theme::dark();
    let (scene, _) = build(
        AVAILABLE,
        &LoadStatus::Error {
            message: "x".to_owned(),
            retryable: true,
        },
        &theme,
    );
    assert_eq!(scene.prims.len(), 2);
    assert!(scene.prims.iter().all(|prim| prim.layer == Layer::Status));
    assert!(scene.prims.iter().all(|prim| prim.clip.is_none()));
    assert!(scene.clips.is_empty());
    assert!(matches!(scene.prims[0].prim, Prim::Quad { .. }));
    assert!(matches!(scene.prims[1].prim, Prim::Text { .. }));
}
