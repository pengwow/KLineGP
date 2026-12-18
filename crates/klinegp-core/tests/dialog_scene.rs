//! P4 参数弹窗场景：布局几何、绘制图元、活动字段光标/边框、错误文本与按钮命中。

use klinegp_core::geometry::{Point, Rect};
use klinegp_core::indicator::{IndicatorId, IndicatorKey, ParamDialog};
use klinegp_core::scene::dialog::{DIALOG_WIDTH, build_param_dialog, layout_param_dialog};
use klinegp_core::scene::{Layer, Prim, Scene, SceneBuilder, TextAlign, TextBaseline};
use klinegp_core::theme::{Color, Theme};

fn macd_dialog() -> ParamDialog {
    ParamDialog::new(IndicatorId(3), IndicatorKey::macd(12, 26, 9))
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn assert_close(a: f64, b: f64) {
    assert!(close(a, b), "expected {b}, got {a}");
}

#[derive(Clone, Debug, PartialEq)]
struct TextInfo {
    text: String,
    pos: Point,
    size: f64,
    color: Color,
    align: TextAlign,
    baseline: TextBaseline,
}

fn text_infos(scene: &Scene) -> Vec<TextInfo> {
    scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Text {
                pos,
                text,
                size,
                color,
                align,
                baseline,
            } => Some(TextInfo {
                text: text.to_string(),
                pos: *pos,
                size: *size,
                color: *color,
                align: *align,
                baseline: *baseline,
            }),
            _ => None,
        })
        .collect()
}

fn text_info<'a>(infos: &'a [TextInfo], text: &str) -> &'a TextInfo {
    infos
        .iter()
        .find(|info| info.text == text)
        .unwrap_or_else(|| panic!("text {text:?} not drawn"))
}

fn rect_inside(inner: Rect, outer: Rect) -> bool {
    inner.left() >= outer.left() - 1e-9
        && inner.right() <= outer.right() + 1e-9
        && inner.top() >= outer.top() - 1e-9
        && inner.bottom() <= outer.bottom() + 1e-9
}

fn point_close(a: Point, b: Point) -> bool {
    close(a.x, b.x) && close(a.y, b.y)
}

fn edge_close(a: Point, b: Point) -> bool {
    point_close(a, b)
}

/// 统计与 rect 四条边一致的 1px 线图元数量。
fn border_edge_count(scene: &Scene, rect: Rect, color: Color) -> usize {
    let left = rect.left();
    let right = rect.right();
    let top = rect.top();
    let bottom = rect.bottom();
    let edges = [
        (Point { x: left, y: top }, Point { x: right, y: top }),
        (
            Point { x: right, y: top },
            Point {
                x: right,
                y: bottom,
            },
        ),
        (
            Point {
                x: right,
                y: bottom,
            },
            Point { x: left, y: bottom },
        ),
        (Point { x: left, y: bottom }, Point { x: left, y: top }),
    ];
    scene
        .prims
        .iter()
        .filter(|sp| match &sp.prim {
            Prim::Line {
                from,
                to,
                width,
                color: line_color,
                dash,
            } => {
                *line_color == color
                    && close(*width, 1.0)
                    && dash.is_none()
                    && edges.iter().any(|(a, b)| {
                        (edge_close(*from, *a) && edge_close(*to, *b))
                            || (edge_close(*from, *b) && edge_close(*to, *a))
                    })
            }
            _ => false,
        })
        .count()
}

fn quad_at(scene: &Scene, rect: Rect) -> Option<(Color, f64)> {
    scene.prims.iter().find_map(|sp| match &sp.prim {
        Prim::Quad {
            rect: quad_rect,
            color,
            corner_radius,
        } if *quad_rect == rect => Some((*color, *corner_radius)),
        _ => None,
    })
}

fn assert_rect_finite_nonnegative(rect: Rect) {
    assert!(rect.x.is_finite());
    assert!(rect.y.is_finite());
    assert!(rect.width.is_finite() && rect.width >= 0.0);
    assert!(rect.height.is_finite() && rect.height >= 0.0);
}

fn prim_geometry_finite(prim: &Prim) -> bool {
    match prim {
        Prim::Quad {
            rect,
            corner_radius,
            ..
        } => {
            rect.x.is_finite()
                && rect.y.is_finite()
                && rect.width.is_finite()
                && rect.height.is_finite()
                && corner_radius.is_finite()
        }
        Prim::Line {
            from, to, width, ..
        } => {
            from.x.is_finite()
                && from.y.is_finite()
                && to.x.is_finite()
                && to.y.is_finite()
                && width.is_finite()
        }
        Prim::Polyline { points, width, .. } => {
            points.iter().all(|p| p.x.is_finite() && p.y.is_finite()) && width.is_finite()
        }
        Prim::Text { pos, size, .. } => pos.x.is_finite() && pos.y.is_finite() && size.is_finite(),
    }
}

#[test]
fn layout_param_dialog_centers_width_and_height_and_field_rows() {
    assert_eq!(DIALOG_WIDTH, 320.0);
    let dialog = macd_dialog();
    let available = Rect::new(100.0, 50.0, 800.0, 600.0);
    let layout = layout_param_dialog(available, &dialog);

    assert_eq!(layout.panel, Rect::new(340.0, 249.0, 320.0, 202.0));
    assert_eq!(layout.title, Point { x: 354.0, y: 261.0 });
    assert_eq!(layout.field_rects.len(), 3);
    let expected_y = [306.0, 340.0, 374.0];
    for (index, rect) in layout.field_rects.iter().enumerate() {
        assert_close_rect(
            *rect,
            Rect::new(340.0 + 96.0, expected_y[index], 320.0 - 96.0 - 14.0, 24.0),
        );
        assert_rect_finite_nonnegative(*rect);
        assert!(rect_inside(*rect, layout.panel));
    }
    for pair in layout.field_rects.windows(2) {
        assert_eq!(pair[1].y - pair[0].y, 34.0);
    }
    assert_eq!(layout.ok_rect, Rect::new(574.0, 411.0, 72.0, 26.0));
    assert_eq!(layout.cancel_rect, Rect::new(490.0, 411.0, 72.0, 26.0));
    assert_eq!(layout.ok_rect.left() - layout.cancel_rect.right(), 12.0);
    assert_eq!(layout.panel.right() - layout.ok_rect.right(), 14.0);
    assert_eq!(layout.panel.bottom() - layout.ok_rect.bottom(), 14.0);
    assert!(rect_inside(layout.ok_rect, layout.panel));
    assert!(rect_inside(layout.cancel_rect, layout.panel));
    assert_eq!(layout.ok_rect.width, 72.0);
    assert_eq!(layout.ok_rect.height, 26.0);
}

fn assert_close_rect(actual: Rect, expected: Rect) {
    assert!(
        close(actual.x, expected.x),
        "rect x {actual:?} != {expected:?}"
    );
    assert!(
        close(actual.y, expected.y),
        "rect y {actual:?} != {expected:?}"
    );
    assert!(
        close(actual.width, expected.width),
        "rect width {actual:?} != {expected:?}"
    );
    assert!(
        close(actual.height, expected.height),
        "rect height {actual:?} != {expected:?}"
    );
}

#[test]
fn layout_error_adds_18px_and_small_areas_clamp_without_panicking() {
    let dialog = macd_dialog();
    let available = Rect::new(100.0, 50.0, 800.0, 600.0);
    let normal = layout_param_dialog(available, &dialog);
    assert_eq!(normal.panel.height, 202.0);

    let mut errored = ParamDialog::new(IndicatorId(3), IndicatorKey::macd(30, 20, 9));
    assert!(errored.confirm().is_err());
    let with_error = layout_param_dialog(available, &errored);
    assert_eq!(with_error.panel.height, normal.panel.height + 18.0);
    assert_eq!(with_error.panel.width, normal.panel.width);
    assert_eq!(with_error.panel.x, normal.panel.x);
    // 面板因更高的错误块而重新居中；字段相对面板的位置应保持一致。
    for (error_rect, normal_rect) in with_error.field_rects.iter().zip(normal.field_rects.iter()) {
        assert_eq!(error_rect.x, normal_rect.x);
        assert_eq!(error_rect.width, normal_rect.width);
        assert_eq!(error_rect.height, normal_rect.height);
        assert_close(
            error_rect.y - with_error.panel.y,
            normal_rect.y - normal.panel.y,
        );
    }
    for rect in &with_error.field_rects {
        assert!(rect_inside(*rect, with_error.panel));
    }
    assert!(rect_inside(with_error.ok_rect, with_error.panel));
    assert!(rect_inside(with_error.cancel_rect, with_error.panel));

    // 窄：宽度 = min(320, available.width-16)，布局不 panic；field/按钮仍在面板内。
    let narrow_available = Rect::new(0.0, 0.0, 150.0, 500.0);
    let narrow = layout_param_dialog(narrow_available, &dialog);
    assert_eq!(narrow.panel.width, 134.0);
    assert_eq!(narrow.panel.x, 8.0);
    assert_eq!(narrow.panel.height, 202.0);
    for rect in &narrow.field_rects {
        assert_rect_finite_nonnegative(*rect);
        assert!(rect_inside(*rect, narrow.panel));
    }
    assert!(rect_inside(narrow.ok_rect, narrow.panel));
    assert!(rect_inside(narrow.cancel_rect, narrow.panel));
    // 可用宽度不足 184px 时按钮等比缩窄以保持在面板内，仍高 26、间距 12。
    assert!(narrow.ok_rect.width > 0.0 && narrow.ok_rect.width <= 72.0);
    assert_eq!(narrow.ok_rect.width, narrow.cancel_rect.width);
    assert_eq!(narrow.ok_rect.height, 26.0);
    assert_eq!(narrow.ok_rect.left() - narrow.cancel_rect.right(), 12.0);

    // 矮：高度 = min(desired, available.height-16) 且仍居中。
    let short_available = Rect::new(0.0, 0.0, 200.0, 120.0);
    let short = layout_param_dialog(short_available, &dialog);
    assert_eq!(short.panel.width, 184.0);
    assert_eq!(short.panel.height, 104.0);
    assert_eq!(short.panel.x, 8.0);
    assert_eq!(short.panel.y, 8.0);
    assert_eq!(short.field_rects.len(), 3);
    for rect in &short.field_rects {
        assert_rect_finite_nonnegative(*rect);
    }
    assert_rect_finite_nonnegative(short.ok_rect);
    assert_rect_finite_nonnegative(short.cancel_rect);

    // 极小和非法 available 不 panic 且数值有限、宽高非负。
    for bad in [
        Rect::new(0.0, 0.0, 1.0, 1.0),
        Rect::new(0.0, 0.0, 10.0, 10.0),
        Rect::new(0.0, 0.0, 80.0, 40.0),
        Rect::new(-5.0, -5.0, 25.0, 20.0),
        Rect::new(0.0, 0.0, 0.0, 600.0),
        Rect::new(f64::NAN, f64::INFINITY, f64::NAN, f64::NAN),
    ] {
        let layout = layout_param_dialog(bad, &dialog);
        assert_rect_finite_nonnegative(layout.panel);
        assert!(layout.title.x.is_finite() && layout.title.y.is_finite());
        assert_eq!(layout.field_rects.len(), dialog.fields().len());
        for rect in &layout.field_rects {
            assert_rect_finite_nonnegative(*rect);
        }
        assert_rect_finite_nonnegative(layout.ok_rect);
        assert_rect_finite_nonnegative(layout.cancel_rect);
        if bad.width.is_finite() && bad.width >= 0.0 {
            assert!(layout.panel.width <= bad.width + 1e-9);
        }
        if bad.height.is_finite() && bad.height >= 0.0 {
            assert!(layout.panel.height <= bad.height + 1e-9);
        }
        // build 也不 panic，返回同一 layout，所有图元坐标有限。
        let theme = Theme::dark();
        let mut builder = SceneBuilder::new();
        let returned = build_param_dialog(&mut builder, bad, &dialog, &theme);
        assert_eq!(returned, layout);
        let scene = builder.finish();
        assert!(scene.prims.iter().all(|sp| prim_geometry_finite(&sp.prim)));
    }
}

#[test]
fn build_param_dialog_draws_title_fields_cursor_active_border_and_buttons() {
    let theme = Theme::dark();
    let available = Rect::new(100.0, 50.0, 800.0, 600.0);
    let dialog = macd_dialog();
    let mut builder = SceneBuilder::new();
    let layout = build_param_dialog(&mut builder, available, &dialog, &theme);
    assert_eq!(layout, layout_param_dialog(available, &dialog));
    let scene = builder.finish();
    assert!(!scene.prims.is_empty());
    for sp in &scene.prims {
        assert_eq!(sp.layer, Layer::Tooltip);
        assert_eq!(sp.clip, None);
    }
    let infos = text_infos(&scene);
    assert_eq!(infos.len(), 1 + 3 + 3 + 2, "title+labels+values+buttons");

    // 面板 Quad 与 4 条边框。
    assert_eq!(quad_at(&scene, layout.panel), Some((theme.tooltip_bg, 6.0)));
    assert_eq!(border_edge_count(&scene, layout.panel, theme.axis_line), 4);

    // 标题。
    let title = text_info(&infos, "指标参数 · MACD");
    assert_eq!(title.pos, layout.title);
    assert_eq!(title.size, 13.0);
    assert_eq!(title.color, theme.tooltip_text);
    assert_eq!(title.align, TextAlign::Left);
    assert_eq!(title.baseline, TextBaseline::Top);

    let labels = ["快线", "慢线", "信号"];
    let expected_values = ["12|", "26", "9"];
    for (index, rect) in layout.field_rects.iter().enumerate() {
        let middle_y = rect.top() + rect.height / 2.0;
        let label = text_info(&infos, labels[index]);
        assert_eq!(
            label.pos,
            Point {
                x: layout.panel.x + 14.0,
                y: middle_y
            }
        );
        assert_eq!(label.size, 12.0);
        assert_eq!(label.color, theme.axis_text);
        assert_eq!(label.align, TextAlign::Left);
        assert_eq!(label.baseline, TextBaseline::Middle);

        // 输入框 Quad（theme.bg）与值文本。
        assert_eq!(quad_at(&scene, *rect), Some((theme.bg, 0.0)));
        let value = text_info(&infos, expected_values[index]);
        assert_eq!(
            value.pos,
            Point {
                x: rect.left() + 8.0,
                y: middle_y
            }
        );
        assert_eq!(value.size, 12.0);
        assert_eq!(value.color, theme.tooltip_text);
        assert_eq!(value.align, TextAlign::Left);
        assert_eq!(value.baseline, TextBaseline::Middle);
    }
    // 活动字段 0 的边框为 palette[0]，其余字段为 axis_line。
    assert_eq!(
        border_edge_count(&scene, layout.field_rects[0], theme.series_palette[0]),
        4
    );
    let palette0_lines = scene
        .prims
        .iter()
        .filter(
            |sp| matches!(&sp.prim, Prim::Line { color, .. } if *color == theme.series_palette[0]),
        )
        .count();
    assert_eq!(palette0_lines, 4);
    assert_eq!(
        border_edge_count(&scene, layout.field_rects[1], theme.axis_line),
        4
    );
    assert_eq!(
        border_edge_count(&scene, layout.field_rects[0], theme.axis_line),
        0
    );

    // 底部取消/确定按钮的 Quad、文字颜色、对齐与 layout 一致。
    assert_eq!(quad_at(&scene, layout.cancel_rect), Some((theme.bg, 0.0)));
    assert_eq!(
        border_edge_count(&scene, layout.cancel_rect, theme.axis_line),
        4
    );
    assert_eq!(
        quad_at(&scene, layout.ok_rect),
        Some((theme.series_palette[0], 0.0))
    );
    let cancel = text_info(&infos, "取消");
    assert_eq!(
        cancel.pos,
        Point {
            x: layout.cancel_rect.x + 36.0,
            y: layout.cancel_rect.y + 13.0
        }
    );
    assert_eq!(cancel.color, theme.axis_text);
    assert_eq!(cancel.align, TextAlign::Center);
    assert_eq!(cancel.baseline, TextBaseline::Middle);
    assert_eq!(cancel.size, 12.0);
    let ok = text_info(&infos, "确定");
    assert_eq!(
        ok.pos,
        Point {
            x: layout.ok_rect.x + 36.0,
            y: layout.ok_rect.y + 13.0
        }
    );
    assert_eq!(ok.color, theme.tooltip_text);
    assert_eq!(ok.align, TextAlign::Center);
    assert_eq!(ok.baseline, TextBaseline::Middle);
    assert_eq!(ok.size, 12.0);

    // 所有文本锚点均在面板内，且无 error 文本（主题 down 的颜色不出现于 Text）。
    for info in &infos {
        assert!(info.pos.x >= layout.panel.left() && info.pos.x <= layout.panel.right());
        assert!(info.pos.y >= layout.panel.top() && info.pos.y <= layout.panel.bottom());
    }
    assert!(
        !scene
            .prims
            .iter()
            .any(|sp| matches!(&sp.prim, Prim::Text { color, .. } if *color == theme.down))
    );

    // 焦点切换到字段 2：光标移动到 9，活动边框移至 field_rects[2]。
    let mut moved = macd_dialog();
    assert!(moved.activate_field(2));
    let mut builder = SceneBuilder::new();
    let moved_layout = build_param_dialog(&mut builder, available, &moved, &theme);
    assert_eq!(moved_layout, layout);
    let moved_scene = builder.finish();
    let moved_infos = text_infos(&moved_scene);
    assert!(moved_infos.iter().any(|info| info.text == "9|"));
    assert!(moved_infos.iter().any(|info| info.text == "12"));
    assert!(!moved_infos.iter().any(|info| info.text == "12|"));
    assert_eq!(
        border_edge_count(&moved_scene, layout.field_rects[2], theme.series_palette[0]),
        4
    );
    assert_eq!(
        border_edge_count(&moved_scene, layout.field_rects[0], theme.series_palette[0]),
        0
    );
}

#[test]
fn build_param_dialog_draws_error_text_within_panel_and_extra_height() {
    let theme = Theme::dark();
    let available = Rect::new(100.0, 50.0, 800.0, 600.0);
    let mut dialog = ParamDialog::new(IndicatorId(3), IndicatorKey::macd(30, 20, 9));
    assert!(dialog.confirm().is_err());
    let message = dialog.error().expect("validation error").to_owned();
    assert!(!message.is_empty());

    let layout = layout_param_dialog(available, &dialog);
    assert_eq!(layout.panel.height, 220.0);
    let mut builder = SceneBuilder::new();
    let returned = build_param_dialog(&mut builder, available, &dialog, &theme);
    assert_eq!(returned, layout);
    let scene = builder.finish();
    let infos = text_infos(&scene);
    let error = text_info(&infos, &message);
    assert_eq!(error.size, 11.0);
    assert_eq!(error.color, theme.down);
    assert_eq!(error.align, TextAlign::Left);
    assert_eq!(error.baseline, TextBaseline::Top);
    assert_eq!(error.pos.x, layout.panel.x + 14.0);
    let fields_bottom = layout.field_rects.last().unwrap().bottom();
    assert!(error.pos.y >= fields_bottom);
    assert!(error.pos.y + 11.0 <= layout.panel.bottom());
    assert!(error.pos.y >= layout.panel.top());
    assert!(error.pos.x <= layout.panel.right());
    // 错误只画一条，且没有覆盖按钮。
    assert_eq!(infos.iter().filter(|info| info.text == message).count(), 1);
    assert!(error.pos.y + 11.0 <= layout.ok_rect.top());

    // 无错误对话框不画 down 色文字，也不画该错误文案。
    let no_error = macd_dialog();
    let mut builder = SceneBuilder::new();
    build_param_dialog(&mut builder, available, &no_error, &theme);
    let no_error_scene = builder.finish();
    assert!(
        !text_infos(&no_error_scene)
            .iter()
            .any(|info| info.text == message)
    );
    assert!(
        !no_error_scene
            .prims
            .iter()
            .any(|sp| matches!(&sp.prim, Prim::Text { color, .. } if *color == theme.down))
    );
}

#[test]
fn build_param_dialog_handles_zero_field_and_tiny_areas_without_panicking() {
    let theme = Theme::dark();
    let dialog = macd_dialog();
    for available in [
        Rect::new(0.0, 0.0, 1.0, 1.0),
        Rect::new(0.0, 0.0, 10.0, 10.0),
        Rect::new(0.0, 0.0, 80.0, 40.0),
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(-20.0, -10.0, 30.0, 25.0),
    ] {
        let layout = layout_param_dialog(available, &dialog);
        let mut builder = SceneBuilder::new();
        let returned = build_param_dialog(&mut builder, available, &dialog, &theme);
        assert_eq!(returned, layout);
        let scene = builder.finish();
        assert!(scene.prims.iter().all(|sp| prim_geometry_finite(&sp.prim)));
        for sp in &scene.prims {
            assert_eq!(sp.layer, Layer::Tooltip);
            assert_eq!(sp.clip, None);
        }
        // 极矮时错误文本被跳过而不是画出面板；无错误时至少不会 panic。
        if available.height < 60.0 {
            let infos = text_infos(&scene);
            for info in infos {
                if info.color == theme.down {
                    assert!(info.pos.y + info.size <= layout.panel.bottom() + 1e-9);
                }
            }
        }
    }

    // 0 字段的 VOL 弹窗（虽然 view 用 try_new 不打开）也能得出有限布局并绘制。
    let vol = ParamDialog::new(IndicatorId(2), IndicatorKey::vol());
    let layout = layout_param_dialog(Rect::new(0.0, 0.0, 400.0, 300.0), &vol);
    assert_eq!(layout.panel.height, 100.0);
    assert!(layout.field_rects.is_empty());
    let mut builder = SceneBuilder::new();
    let returned = build_param_dialog(
        &mut builder,
        Rect::new(0.0, 0.0, 400.0, 300.0),
        &vol,
        &theme,
    );
    assert_eq!(returned, layout);
    let scene = builder.finish();
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|sp| sp.layer == Layer::Tooltip)
            .count(),
        scene.prims.len()
    );
    assert!(
        text_infos(&scene)
            .iter()
            .any(|info| info.text == "指标参数 · VOL")
    );
    assert!(text_infos(&scene).iter().any(|info| info.text == "取消"));
    assert!(text_infos(&scene).iter().any(|info| info.text == "确定"));
}
