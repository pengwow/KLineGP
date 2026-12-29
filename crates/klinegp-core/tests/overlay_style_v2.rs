use klinegp_core::{
    Bar, Color, Dash, DataPoint, HexColorError, OVERLAY_FILL_ALPHA, Overlay, OverlayColor,
    OverlayError, OverlayId, OverlayKind, OverlayLineStyle, OverlayStyle, Period, PriceScale,
    PriceScaleMode, Prim, Rect, Scene, SceneBuilder, Series, SvgExportOptions, Theme, Viewport,
    build_overlays, export_scene_svg, format_hex_color, parse_hex_color,
};
use serde_json::{Value, json};

const BASE_TS: i64 = 1_700_000_000_000;

fn point(time_ms: f64, price: f64) -> DataPoint {
    DataPoint { time_ms, price }
}

fn trend_line(id: u32) -> Overlay {
    Overlay::new(
        OverlayId(id),
        OverlayKind::TrendLine,
        [
            point(BASE_TS as f64, 30.0),
            point(BASE_TS as f64 + 600_000.0, 60.0),
        ],
    )
    .expect("valid trend line")
}

fn build_scene(overlay: &Overlay, theme: &Theme) -> Scene {
    let bars = (0..30).map(|index| {
        let close = 20.0 + index as f64 * 2.0;
        Bar {
            ts: BASE_TS + index as i64 * 60_000,
            open: close - 0.5,
            high: close + 1.5,
            low: close - 1.5,
            close,
            volume: 100.0,
        }
    });
    let series = Series::from_closed("TEST", Period::Min1, bars).expect("valid series");
    let viewport = Viewport {
        right: 30.0,
        bar_width: 10.0,
        right_padding_ratio: 0.0,
    };
    let plot = Rect::new(0.0, 0.0, 400.0, 200.0);
    let price_scale = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 0.0,
        max: 100.0,
        top_pad_ratio: 0.0,
        bottom_pad_ratio: 0.0,
        reference_price: None,
    };
    let mut builder = SceneBuilder::new();
    build_overlays(
        &mut builder,
        std::slice::from_ref(overlay),
        None,
        &series,
        &viewport,
        plot,
        &price_scale,
        theme,
    );
    builder.finish()
}

#[test]
fn dotted_line_style_serializes_snake_case_and_roundtrips() {
    let value = serde_json::to_value(OverlayLineStyle::Dotted).expect("serialize dotted");
    assert_eq!(value, json!("dotted"));
    let decoded: OverlayLineStyle = serde_json::from_value(value).expect("deserialize dotted");
    assert_eq!(decoded, OverlayLineStyle::Dotted);

    assert_eq!(
        serde_json::to_value(OverlayLineStyle::Solid).expect("solid"),
        json!("solid")
    );
    assert_eq!(
        serde_json::to_value(OverlayLineStyle::Dashed).expect("dashed"),
        json!("dashed")
    );
    // v1 旧文档把线型写成 PascalCase（"Solid"/"Dashed"），反序列化必须继续兼容；补 "Dotted" 别名保持三者对称。
    for (raw, expected) in [
        ("\"Solid\"", OverlayLineStyle::Solid),
        ("\"Dashed\"", OverlayLineStyle::Dashed),
        ("\"Dotted\"", OverlayLineStyle::Dotted),
        ("\"solid\"", OverlayLineStyle::Solid),
        ("\"dashed\"", OverlayLineStyle::Dashed),
        ("\"dotted\"", OverlayLineStyle::Dotted),
    ] {
        let decoded: OverlayLineStyle = serde_json::from_str(raw).expect("legacy line style");
        assert_eq!(decoded, expected, "{raw}");
    }
}

#[test]
fn overlay_color_palette_serde_and_validation() {
    let color = OverlayColor::Palette(3);
    let value = serde_json::to_value(color).expect("serialize palette");
    assert_eq!(value, json!({"palette": 3}));
    let decoded: OverlayColor = serde_json::from_value(value).expect("deserialize palette");
    assert_eq!(decoded, color);
    assert_eq!(color.validate(), Ok(()));

    let invalid = OverlayColor::Palette(8);
    assert_eq!(
        invalid.validate(),
        Err(OverlayError::InvalidColorIndex { color_index: 8 })
    );
}

#[test]
fn overlay_color_custom_serde_roundtrip() {
    let color = OverlayColor::Custom(Color {
        r: 1,
        g: 2,
        b: 3,
        a: 128,
    });
    let value = serde_json::to_value(color).expect("serialize custom");
    assert_eq!(value, json!({"custom": {"r": 1, "g": 2, "b": 3, "a": 128}}));
    let decoded: OverlayColor = serde_json::from_value(value).expect("deserialize custom");
    assert_eq!(decoded, color);
    assert_eq!(color.validate(), Ok(()));
}

#[test]
fn overlay_color_resolve_palette_custom_and_out_of_range() {
    let theme = Theme::dark();
    assert_eq!(
        OverlayColor::Palette(2).resolve(&theme),
        theme.series_palette[2]
    );
    // 越界下标直接 resolve 时按 % 8 回绕，避免未经过 validate 的渲染路径越界 panic。
    assert_eq!(
        OverlayColor::Palette(9).resolve(&theme),
        theme.series_palette[1]
    );

    let custom = Color {
        r: 10,
        g: 20,
        b: 30,
        a: 40,
    };
    assert_eq!(OverlayColor::Custom(custom).resolve(&theme), custom);
    assert_eq!(
        OverlayColor::Custom(custom).resolve(&Theme::light()),
        custom,
        "自定义色不随主题变化"
    );
}

#[test]
fn overlay_style_default_and_validate_order() {
    let default = OverlayStyle::default();
    assert_eq!(default.color, OverlayColor::Palette(0));
    assert_eq!(default.line_width, 1.5);
    assert_eq!(default.line_style, OverlayLineStyle::Solid);
    assert!(default.fill);
    assert!(default.show_labels);
    assert_eq!(default.validate(), Ok(()));

    // 颜色与线宽同时非法时先报颜色错误，保持 v1 的校验顺序。
    let both_invalid = OverlayStyle {
        color: OverlayColor::Palette(8),
        line_width: 99.0,
        ..default
    };
    assert_eq!(
        both_invalid.validate(),
        Err(OverlayError::InvalidColorIndex { color_index: 8 })
    );

    let custom_style = OverlayStyle {
        color: OverlayColor::Custom(Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        }),
        line_style: OverlayLineStyle::Dotted,
        ..default
    };
    assert_eq!(custom_style.validate(), Ok(()));
}

#[test]
fn overlay_style_v2_serializes_color_without_color_index() {
    let style = OverlayStyle {
        color: OverlayColor::Palette(3),
        ..OverlayStyle::default()
    };
    let value = serde_json::to_value(style).expect("serialize style");
    assert_eq!(value.get("color"), Some(&json!({"palette": 3})));
    assert!(value.get("color_index").is_none());
}

#[test]
fn overlay_style_deserializes_v1_color_index_and_rewrites_as_v2() {
    let v1 = r#"{"color_index":3,"line_width":1.5,"line_style":"dashed","fill":true,"show_labels":true}"#;
    let style: OverlayStyle = serde_json::from_str(v1).expect("v1 style must deserialize");
    assert_eq!(style.color, OverlayColor::Palette(3));
    assert_eq!(style.line_style, OverlayLineStyle::Dashed);
    assert_eq!(style.validate(), Ok(()));

    let v2_value = serde_json::to_value(style).expect("serialize as v2");
    assert_eq!(v2_value.get("color"), Some(&json!({"palette": 3})));
    assert!(v2_value.get("color_index").is_none());
    let reread: OverlayStyle =
        serde_json::from_value(v2_value).expect("re-read rewritten v2 style");
    assert_eq!(reread, style);
}

#[test]
fn overlay_style_prefers_v2_color_over_legacy_color_index() {
    let custom = Color {
        r: 200,
        g: 100,
        b: 50,
        a: 255,
    };
    let value = json!({
        "color": {"custom": {"r": 200, "g": 100, "b": 50, "a": 255}},
        "color_index": 5,
        "line_width": 1.5,
        "line_style": "solid",
        "fill": true,
        "show_labels": true,
    });
    let style: OverlayStyle = serde_json::from_value(value).expect("both fields present");
    assert_eq!(style.color, OverlayColor::Custom(custom));
}

#[test]
fn overlay_style_missing_both_colors_reports_missing_color() {
    let value = json!({
        "line_width": 1.5,
        "line_style": "solid",
        "fill": true,
        "show_labels": true,
    });
    let error = serde_json::from_value::<OverlayStyle>(value)
        .expect_err("missing both color and color_index must fail");
    assert!(
        error.to_string().contains("color"),
        "unexpected error message: {error}"
    );
}

#[test]
fn overlay_style_deserialize_keeps_v1_validation_boundary_and_required_fields() {
    // v1 派生的 Deserialize 不在反序列化时调用 validate()，语义校验交给 Overlay/Envelope::validate。
    let invalid_color = json!({
        "color": {"palette": 8},
        "line_width": 1.5,
        "line_style": "solid",
        "fill": true,
        "show_labels": true,
    });
    let style: OverlayStyle =
        serde_json::from_value(invalid_color).expect("deserialize does not run validate");
    assert_eq!(
        style.validate(),
        Err(OverlayError::InvalidColorIndex { color_index: 8 })
    );

    // 原 v1 字段没有 serde(default)，其余必填字段不能因引入 wire 结构而变成可选。
    let missing_line_style = json!({
        "color": {"palette": 1},
        "line_width": 1.5,
        "fill": true,
        "show_labels": true,
    });
    assert!(serde_json::from_value::<OverlayStyle>(missing_line_style).is_err());
}

#[test]
fn legacy_overlay_v1_json_deserializes_and_validates() {
    let base = trend_line(7);
    for line_style in ["\"dashed\"", "\"Solid\"", "\"Dashed\""] {
        let mut value: Value = serde_json::to_value(&base).expect("overlay value");
        value["style"] = json!({
            "color_index": 3,
            "line_width": 1.5,
            "line_style": serde_json::from_str::<Value>(line_style).unwrap(),
            "fill": true,
            "show_labels": true,
        });
        let decoded: Overlay =
            serde_json::from_value(value).expect("legacy v1 overlay JSON must deserialize");
        assert_eq!(decoded.style.color, OverlayColor::Palette(3));
        assert_eq!(decoded.validate(), Ok(()));
        let rewritten = serde_json::to_value(&decoded).expect("rewrite v2 overlay");
        assert_eq!(rewritten["style"]["color"], json!({"palette": 3}));
        assert!(rewritten["style"].get("color_index").is_none());
    }
}

#[test]
fn parse_hex_color_accepts_rrggbb_rrggbbaa_and_whitespace() {
    assert_eq!(
        parse_hex_color("#ff0000"),
        Ok(Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255
        })
    );
    assert_eq!(
        parse_hex_color("#FF000080"),
        Ok(Color {
            r: 255,
            g: 0,
            b: 0,
            a: 128
        })
    );
    assert_eq!(
        parse_hex_color("#000000"),
        Ok(Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255
        })
    );
    assert_eq!(
        parse_hex_color(" #1a2B3c "),
        Ok(Color {
            r: 0x1a,
            g: 0x2b,
            b: 0x3c,
            a: 255
        })
    );
}

#[test]
fn parse_hex_color_rejects_invalid_inputs() {
    for input in [
        "",
        "   ",
        "red",
        "ff0000",
        "#123",
        "#1234567",
        "#123456789",
        "##123456",
        "#gggggg",
        "###",
        "#12345\n",
        "#1234567\n",
        "#１２３４５６",
        // 去掉 # 后字节数恰为 6/8 但含多字节 UTF-8，守住“先验 ASCII hex 再按字节切”的防 panic 边界。
        "#中文",
        "#💡ab",
        "#中文ab",
    ] {
        assert_eq!(
            parse_hex_color(input),
            Err(HexColorError::InvalidFormat),
            "input {input:?} must be rejected"
        );
    }
}

#[test]
fn format_hex_color_outputs_uppercase_rrggbb_and_is_inverse() {
    assert_eq!(
        format_hex_color(Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255
        }),
        "#FF0000"
    );
    assert_eq!(
        format_hex_color(Color {
            r: 0x1a,
            g: 0x2b,
            b: 0x3c,
            a: 255
        }),
        "#1A2B3C"
    );
    // 面板显示固定为 #RRGGBB，忽略 alpha；解析回来后 alpha 归一为 255。
    let with_alpha = Color {
        r: 0x12,
        g: 0x34,
        b: 0x56,
        a: 0x80,
    };
    assert_eq!(format_hex_color(with_alpha), "#123456");
    assert_eq!(
        parse_hex_color(&format_hex_color(with_alpha)),
        Ok(Color {
            a: 255,
            ..with_alpha
        })
    );
}

#[test]
fn scene_resolves_palette_and_custom_colors_for_strokes_and_fills() {
    let theme = Theme::dark();
    let mut palette_overlay = trend_line(1);
    palette_overlay.style.color = OverlayColor::Palette(2);
    let palette_scene = build_scene(&palette_overlay, &theme);
    let palette_line_colors: Vec<Color> = palette_scene
        .prims
        .iter()
        .filter_map(|item| match item.prim {
            Prim::Line { color, .. } => Some(color),
            _ => None,
        })
        .collect();
    assert!(!palette_line_colors.is_empty());
    assert!(
        palette_line_colors
            .iter()
            .all(|color| *color == theme.series_palette[2])
    );

    let custom = Color {
        r: 12,
        g: 200,
        b: 77,
        a: 255,
    };
    let mut custom_rect = Overlay::new(
        OverlayId(2),
        OverlayKind::Rect,
        [
            point(BASE_TS as f64, 60.0),
            point(BASE_TS as f64 + 600_000.0, 40.0),
        ],
    )
    .expect("valid rect");
    custom_rect.style.color = OverlayColor::Custom(custom);
    custom_rect.style.fill = true;
    let custom_scene = build_scene(&custom_rect, &theme);

    let mut stroke_count = 0;
    let mut fill_checked = false;
    for item in &custom_scene.prims {
        match item.prim {
            Prim::Line { color, .. } => {
                assert_eq!(color, custom, "rect border must use exact custom RGBA");
                stroke_count += 1;
            }
            Prim::Quad { color, .. } => {
                assert_eq!(
                    color,
                    Color {
                        a: OVERLAY_FILL_ALPHA,
                        ..custom
                    },
                    "rect fill keeps custom RGB and applies OVERLAY_FILL_ALPHA"
                );
                fill_checked = true;
            }
            _ => {}
        }
    }
    assert_eq!(stroke_count, 4);
    assert!(fill_checked);
}

#[test]
fn dotted_overlay_produces_dotted_lines_and_svg_dasharray() {
    let theme = Theme::dark();
    let mut item = trend_line(9);
    item.style.line_style = OverlayLineStyle::Dotted;
    let scene = build_scene(&item, &theme);

    let mut line_count = 0;
    for prim in &scene.prims {
        match &prim.prim {
            Prim::Line { dash, .. } => {
                assert_eq!(
                    *dash,
                    Some(Dash { on: 1.5, off: 3.0 }),
                    "dotted line style must use dot dash pattern"
                );
                line_count += 1;
            }
            Prim::Polyline { .. } => panic!("TrendLine must emit Prim::Line, not Polyline"),
            _ => {}
        }
    }
    assert!(line_count > 0);

    let svg = export_scene_svg(&scene, 400.0, 200.0, &SvgExportOptions::default())
        .expect("export svg succeeds");
    assert!(
        svg.contains("stroke-dasharray=\"1.5 3\""),
        "SVG output must carry dotted dasharray: {svg}"
    );
}
