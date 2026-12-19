//! P27 SVG 导出：根尺寸/选项、图元映射、裁剪、转义与错误校验。

use klinegp_core::{
    ClipId, Color, Dash, Layer, Point, Prim, Rect, Scene, SceneBuilder, ScenePrim, SvgExportError,
    SvgExportOptions, TextAlign, TextBaseline, export_scene_svg,
};

fn text_prim(text: &str) -> Prim {
    Prim::Text {
        pos: Point { x: 12.5, y: 24.0 },
        text: text.into(),
        size: 12.0,
        color: Color {
            r: 240,
            g: 241,
            b: 242,
            a: 255,
        },
        align: TextAlign::Left,
        baseline: TextBaseline::Top,
    }
}

fn synthetic_scene(prims: Vec<Prim>) -> Scene {
    Scene {
        clips: Vec::new(),
        prims: prims
            .into_iter()
            .map(|prim| ScenePrim {
                layer: Layer::Axis,
                clip: None,
                prim,
            })
            .collect(),
    }
}

#[test]
fn exports_deterministic_root_background_font_and_escaped_text() {
    let mut builder = SceneBuilder::new();
    builder.push(
        Layer::Axis,
        None,
        Prim::Text {
            pos: Point { x: 12.5, y: 24.0 },
            text: "A < B & \"C\" > 'D' \u{7}".into(),
            size: 13.0,
            color: Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255,
            },
            align: TextAlign::Center,
            baseline: TextBaseline::Middle,
        },
    );
    let scene = builder.finish();
    let options = SvgExportOptions::new()
        .with_background(Color {
            r: 17,
            g: 34,
            b: 51,
            a: 255,
        })
        .with_font_family("Font \"A\" & B")
        .with_scale(2.0);
    let svg = export_scene_svg(&scene, 320.0, 200.0, &options).expect("valid svg export");
    assert_eq!(
        svg,
        export_scene_svg(&scene, 320.0, 200.0, &options).unwrap()
    );
    assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\""));
    assert!(svg.contains("width=\"640\" height=\"400\" viewBox=\"0 0 320 200\">"));
    assert!(
        svg.contains("  <rect x=\"0\" y=\"0\" width=\"320\" height=\"200\" fill=\"#112233\"/>\n")
    );
    assert!(svg.contains("font-family=\"Font &quot;A&quot; &amp; B\""));
    assert!(svg.contains("font-size=\"13\""));
    assert!(svg.contains("text-anchor=\"middle\""));
    assert!(svg.contains("dominant-baseline=\"central\""));
    assert!(svg.contains("fill=\"#ff0000\""));
    assert!(svg.contains(">A &lt; B &amp; &quot;C&quot; &gt; &apos;D&apos; \u{FFFD}</text>"));
    assert!(!svg.contains("A < B"));
    assert!(svg.ends_with("</svg>\n"));
    assert!(!svg.contains("NaN"));
}

#[test]
fn maps_quad_line_polyline_text_and_skips_invalid_primitives() {
    let prims = vec![
        Prim::Quad {
            rect: Rect::new(10.0, 20.0, 40.0, 30.0),
            color: Color {
                r: 1,
                g: 2,
                b: 3,
                a: 128,
            },
            corner_radius: 10.0,
        },
        Prim::Quad {
            rect: Rect::new(0.0, 0.0, 20.0, 10.0),
            color: Color {
                r: 10,
                g: 20,
                b: 30,
                a: 255,
            },
            corner_radius: 99.0,
        },
        Prim::Quad {
            rect: Rect::new(f64::NAN, 0.0, 10.0, 10.0),
            color: Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            corner_radius: 0.0,
        },
        Prim::Line {
            from: Point { x: 0.0, y: 0.0 },
            to: Point { x: 10.0, y: 10.0 },
            width: 2.0,
            color: Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255,
            },
            dash: None,
        },
        Prim::Line {
            from: Point { x: 2.0, y: 3.0 },
            to: Point { x: 20.0, y: 30.0 },
            width: 1.25,
            color: Color {
                r: 0,
                g: 255,
                b: 0,
                a: 128,
            },
            dash: Some(Dash { on: 6.0, off: 3.0 }),
        },
        Prim::Line {
            from: Point { x: 5.0, y: 5.0 },
            to: Point { x: 5.0, y: 5.0 },
            width: 1.0,
            color: Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            dash: None,
        },
        Prim::Line {
            from: Point { x: 0.0, y: 0.0 },
            to: Point { x: 10.0, y: 0.0 },
            width: 0.0,
            color: Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            dash: None,
        },
        Prim::Polyline {
            points: vec![
                Point { x: 0.0, y: 0.0 },
                Point { x: 10.0, y: 0.0 },
                Point { x: 10.0, y: 10.0 },
            ]
            .into(),
            width: 1.5,
            color: Color {
                r: 0,
                g: 255,
                b: 0,
                a: 255,
            },
            closed: false,
            fill: Some(Color {
                r: 0,
                g: 0,
                b: 255,
                a: 128,
            }),
        },
        Prim::Polyline {
            points: vec![
                Point { x: 1.0, y: 1.0 },
                Point { x: 9.0, y: 1.0 },
                Point { x: 9.0, y: 9.0 },
            ]
            .into(),
            width: 2.0,
            color: Color {
                r: 255,
                g: 128,
                b: 0,
                a: 255,
            },
            closed: true,
            fill: None,
        },
        Prim::Polyline {
            points: vec![Point { x: 1.0, y: 1.0 }].into(),
            width: 1.0,
            color: Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            closed: false,
            fill: None,
        },
        Prim::Text {
            pos: Point { x: 30.0, y: 40.0 },
            text: "Top".into(),
            size: 10.0,
            color: Color {
                r: 8,
                g: 9,
                b: 10,
                a: 255,
            },
            align: TextAlign::Left,
            baseline: TextBaseline::Top,
        },
        Prim::Text {
            pos: Point { x: 50.0, y: 60.0 },
            text: "Bottom".into(),
            size: 11.0,
            color: Color {
                r: 8,
                g: 9,
                b: 10,
                a: 255,
            },
            align: TextAlign::Right,
            baseline: TextBaseline::Bottom,
        },
        Prim::Text {
            pos: Point { x: 0.0, y: 0.0 },
            text: "Invalid size".into(),
            size: 0.0,
            color: Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            align: TextAlign::Left,
            baseline: TextBaseline::Top,
        },
        Prim::Text {
            pos: Point { x: 0.0, y: 0.0 },
            text: "".into(),
            size: 10.0,
            color: Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            align: TextAlign::Left,
            baseline: TextBaseline::Top,
        },
    ];
    let scene = synthetic_scene(prims);
    let svg = export_scene_svg(&scene, 200.0, 120.0, &SvgExportOptions::default()).unwrap();
    assert_eq!(
        svg.matches("<rect ").count(),
        2,
        "background and invalid quad are skipped"
    );
    assert!(svg.contains("rx=\"10\" ry=\"10\""));
    assert!(svg.contains("fill=\"#010203\" fill-opacity=\"0.5019607843137255\""));
    assert!(
        svg.contains("rx=\"5\" ry=\"5\""),
        "large radius clamps to half the shorter side"
    );
    assert_eq!(
        svg.matches("<line ").count(),
        2,
        "degenerate and invalid-width lines skipped"
    );
    assert!(svg.contains("x1=\"0\" y1=\"0\" x2=\"10\" y2=\"10\""));
    assert!(svg.contains("stroke-dasharray=\"6 3\""));
    assert!(svg.contains("stroke=\"#00ff00\" stroke-opacity=\"0.5019607843137255\""));
    assert!(svg.contains("<polyline points=\"0,0 10,0 10,10\" fill=\"#0000ff\" fill-opacity=\"0.5019607843137255\" stroke-width=\"1.5\" stroke=\"#00ff00\"/>"));
    assert!(svg.contains(
        "<polygon points=\"1,1 9,1 9,9\" fill=\"none\" stroke-width=\"2\" stroke=\"#ff8000\"/>"
    ));
    assert_eq!(svg.matches("<polyline ").count(), 1);
    assert_eq!(svg.matches("<polygon ").count(), 1);
    assert_eq!(svg.matches("<text ").count(), 2);
    assert!(svg.contains("x=\"30\" y=\"40\" font-family=\"sans-serif\" font-size=\"10\" font-weight=\"400\" text-anchor=\"start\" dominant-baseline=\"text-before-edge\" fill=\"#08090a\">Top</text>"));
    assert!(svg.contains(
        "text-anchor=\"end\" dominant-baseline=\"text-after-edge\" fill=\"#08090a\">Bottom</text>"
    ));
    assert!(!svg.contains("Invalid size"));
    assert!(!svg.contains("NaN"));
    assert!(!svg.contains("inf"));
}

#[test]
fn emits_only_referenced_valid_clips_and_skips_invalid_or_missing_clips() {
    let clips = vec![
        Rect::new(10.0, 10.0, 50.0, 40.0),
        Rect::new(0.0, 0.0, 0.0, 10.0),
        Rect::new(0.0, 0.0, 20.0, 20.0),
    ];
    let make = |label: &str, clip: Option<ClipId>| ScenePrim {
        layer: Layer::Axis,
        clip,
        prim: text_prim(label),
    };
    let scene = Scene {
        clips,
        prims: vec![
            make("Visible clip", Some(ClipId(0))),
            make("Invalid clip rect", Some(ClipId(1))),
            make("Missing clip id", Some(ClipId(99))),
            make("No clip", None),
        ],
    };
    let svg = export_scene_svg(&scene, 180.0, 90.0, &SvgExportOptions::default()).unwrap();
    assert!(svg.contains("  <defs>\n    <clipPath id=\"clip-0\"><rect x=\"10\" y=\"10\" width=\"50\" height=\"40\"/></clipPath>\n  </defs>\n"));
    assert!(svg.contains("clip-path=\"url(#clip-0)\">Visible clip</text>"));
    assert_eq!(svg.matches("clip-path=").count(), 1);
    assert!(!svg.contains("clip-1"));
    assert!(
        !svg.contains("clip-2"),
        "valid but unreferenced clip is omitted"
    );
    assert!(!svg.contains("clip-99"));
    assert!(!svg.contains("Invalid clip rect"));
    assert!(!svg.contains("Missing clip id"));
    assert!(svg.contains(">No clip</text>"));
}

#[test]
fn rejects_invalid_dimensions_and_scale_and_honors_default_font_and_scale() {
    let scene = synthetic_scene(vec![text_prim("Default")]);
    let default = SvgExportOptions::default();
    assert_eq!(default.font_family, None);
    assert_eq!(default.background, None);
    assert_eq!(default.scale, 1.0);
    for (width, height, scale, expected) in [
        (0.0, 10.0, 1.0, SvgExportError::InvalidWidth),
        (f64::NAN, 10.0, 1.0, SvgExportError::InvalidWidth),
        (f64::INFINITY, 10.0, 1.0, SvgExportError::InvalidWidth),
        (100.0, 0.0, 1.0, SvgExportError::InvalidHeight),
        (100.0, -1.0, 1.0, SvgExportError::InvalidHeight),
        (100.0, f64::NAN, 1.0, SvgExportError::InvalidHeight),
        (100.0, 40.0, 0.0, SvgExportError::InvalidScale),
        (100.0, 40.0, -2.0, SvgExportError::InvalidScale),
        (100.0, 40.0, f64::NAN, SvgExportError::InvalidScale),
        (100.0, 40.0, f64::INFINITY, SvgExportError::InvalidScale),
        (f64::MAX, 40.0, 2.0, SvgExportError::InvalidScale),
    ] {
        assert_eq!(
            export_scene_svg(
                &scene,
                width,
                height,
                &SvgExportOptions {
                    scale,
                    ..SvgExportOptions::default()
                }
            ),
            Err(expected)
        );
    }
    let svg = export_scene_svg(
        &scene,
        100.0,
        40.0,
        &SvgExportOptions {
            scale: 2.5,
            font_family: Some("   ".to_owned()),
            ..SvgExportOptions::default()
        },
    )
    .unwrap();
    assert!(svg.contains("width=\"250\" height=\"100\" viewBox=\"0 0 100 40\">"));
    assert!(svg.contains("font-family=\"sans-serif\""));
    assert!(!svg.contains("<defs>"));
    let empty = export_scene_svg(&Scene::default(), 100.0, 40.0, &default).unwrap();
    assert!(empty.contains("<svg "));
    assert!(!empty.contains("<rect "));
    assert!(!empty.contains("<defs>"));
    assert_eq!(
        SvgExportError::NotRendered.to_string(),
        "chart has not been rendered"
    );
}
