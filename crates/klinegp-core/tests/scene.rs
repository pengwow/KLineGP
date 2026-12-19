//! P1.3 主题、场景 builder、LOD 与蜡烛 builder 验收测试（规格 §5）。

use std::collections::BTreeMap;

use klinegp_core::data::{Bar, Period, Series, Tick};
use klinegp_core::geometry::{Point, Rect};
use klinegp_core::scale::{
    PriceScale, PriceScaleMode, Viewport, auto_follow_right, clamp_viewport, index_to_x,
    price_to_y, visible_range,
};
use klinegp_core::scene::{
    BuildStats, ClipId, Dash, Layer, LodLevel, Prim, Scene, SceneBuilder, ScenePrim, TextAlign,
    TextBaseline, build_candles, decide_lod,
};
use klinegp_core::theme::{Color, Theme};

const EPS: f64 = 1e-9;

fn plot() -> Rect {
    Rect::new(20.0, 10.0, 400.0, 300.0)
}

fn small_bars() -> Vec<Bar> {
    vec![
        // 上涨
        Bar {
            ts: 1_000,
            open: 100.0,
            high: 110.0,
            low: 99.0,
            close: 105.0,
            volume: 10.0,
        },
        // 下跌
        Bar {
            ts: 61_000,
            open: 105.0,
            high: 106.0,
            low: 90.0,
            close: 95.0,
            volume: 11.0,
        },
        // 平盘 / 十字星
        Bar {
            ts: 121_000,
            open: 95.0,
            high: 96.0,
            low: 94.0,
            close: 95.0,
            volume: 12.0,
        },
        // 长影线
        Bar {
            ts: 181_000,
            open: 95.0,
            high: 130.0,
            low: 80.0,
            close: 98.0,
            volume: 13.0,
        },
    ]
}

fn small_series() -> Series {
    Series::from_closed("FIX", Period::Min1, small_bars()).expect("valid small fixture")
}

fn price_scale() -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 75.0,
        max: 135.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

fn bar_width_for(lod: LodLevel) -> f64 {
    match lod {
        LodLevel::Full => 10.0,
        LodLevel::Thin => 2.0,
        LodLevel::Line => 1.0,
        LodLevel::Column => 0.4,
    }
}

fn viewport_for(lod: LodLevel, plot_width: f64) -> Viewport {
    clamp_viewport(
        Viewport {
            right: f64::NAN,
            bar_width: bar_width_for(lod),
            right_padding_ratio: 0.08,
        },
        4,
        plot_width,
    )
}

fn build_small(lod: LodLevel, theme: &Theme) -> (Scene, BuildStats, Viewport) {
    let series = small_series();
    let scale = price_scale();
    let p = plot();
    let vp = viewport_for(lod, p.width);
    let mut builder = SceneBuilder::new();
    let stats = build_candles(&mut builder, &series, &vp, &scale, p, theme);
    (builder.finish(), stats, vp)
}

fn rect_approx(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < EPS
        && (a.y - b.y).abs() < EPS
        && (a.width - b.width).abs() < EPS
        && (a.height - b.height).abs() < EPS
}

fn point_approx(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < EPS && (a.y - b.y).abs() < EPS
}

fn kind_rank(prim: &Prim) -> u8 {
    match prim {
        Prim::Quad { .. } => 0,
        Prim::Line { .. } => 1,
        Prim::Polyline { .. } => 2,
        Prim::Text { .. } => 3,
    }
}

fn expect_quad(prim: &ScenePrim) -> (Rect, Color, f64, Option<ClipId>) {
    match &prim.prim {
        Prim::Quad {
            rect,
            color,
            corner_radius,
        } => (*rect, *color, *corner_radius, prim.clip),
        other => panic!("expected Quad, got {other:?}"),
    }
}

fn expect_line(prim: &ScenePrim) -> (Point, Point, f64, Color, Option<Dash>, Option<ClipId>) {
    match &prim.prim {
        Prim::Line {
            from,
            to,
            width,
            color,
            dash,
        } => (*from, *to, *width, *color, *dash, prim.clip),
        other => panic!("expected Line, got {other:?}"),
    }
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

// ---------------------------------------------------------------- Theme

#[test]
fn theme_tokens() {
    let dark = Theme::dark();
    let light = Theme::light();

    // 规格 §5.4 v1 基线值。
    assert_eq!(dark.bg, rgba(0x0D, 0x11, 0x17, 0xFF));
    assert_eq!(dark.grid, rgba(0x21, 0x26, 0x2D, 0xFF));
    assert_eq!(dark.axis_line, rgba(0x30, 0x36, 0x3D, 0xFF));
    assert_eq!(dark.axis_text, rgba(0x8B, 0x94, 0x9E, 0xFF));
    assert_eq!(dark.up, rgba(0xF8, 0x51, 0x49, 0xFF));
    assert_eq!(dark.down, rgba(0x3F, 0xB9, 0x50, 0xFF));
    assert_eq!(dark.volume_up, rgba(0xF8, 0x51, 0x49, 0x80));
    assert_eq!(dark.volume_down, rgba(0x3F, 0xB9, 0x50, 0x80));
    assert_eq!(dark.crosshair, rgba(0xC9, 0xD1, 0xD9, 0xFF));
    assert_eq!(dark.tooltip_bg, rgba(0x16, 0x1B, 0x22, 0xFF));
    assert_eq!(dark.tooltip_text, rgba(0xE6, 0xED, 0xF3, 0xFF));
    assert_eq!(
        dark.series_palette,
        [
            rgba(0x58, 0xA6, 0xFF, 0xFF),
            rgba(0xF2, 0xCC, 0x60, 0xFF),
            rgba(0xD2, 0xA8, 0xFF, 0xFF),
            rgba(0x56, 0xD4, 0xDD, 0xFF),
            rgba(0x7E, 0xE7, 0x87, 0xFF),
            rgba(0xFF, 0x7B, 0x72, 0xFF),
            rgba(0xFF, 0xA6, 0x57, 0xFF),
            rgba(0x79, 0xC0, 0xFF, 0xFF),
        ]
    );

    assert_eq!(light.bg, rgba(0xFF, 0xFF, 0xFF, 0xFF));
    assert_eq!(light.grid, rgba(0xEA, 0xEE, 0xF2, 0xFF));
    assert_eq!(light.axis_line, rgba(0xD0, 0xD7, 0xDE, 0xFF));
    assert_eq!(light.axis_text, rgba(0x57, 0x60, 0x6A, 0xFF));
    assert_eq!(light.up, rgba(0xCF, 0x22, 0x2E, 0xFF));
    assert_eq!(light.down, rgba(0x1A, 0x7F, 0x37, 0xFF));
    assert_eq!(light.volume_up, rgba(0xCF, 0x22, 0x2E, 0x80));
    assert_eq!(light.volume_down, rgba(0x1A, 0x7F, 0x37, 0x80));
    assert_eq!(light.crosshair, rgba(0x24, 0x29, 0x2F, 0xFF));
    assert_eq!(light.tooltip_bg, rgba(0xF6, 0xF8, 0xFA, 0xFF));
    assert_eq!(light.tooltip_text, rgba(0x1F, 0x23, 0x28, 0xFF));
    assert_eq!(
        light.series_palette,
        [
            rgba(0x09, 0x69, 0xDA, 0xFF),
            rgba(0x9A, 0x67, 0x00, 0xFF),
            rgba(0x82, 0x50, 0xDF, 0xFF),
            rgba(0x1B, 0x7C, 0x83, 0xFF),
            rgba(0x1A, 0x7F, 0x37, 0xFF),
            rgba(0xCF, 0x22, 0x2E, 0xFF),
            rgba(0xBC, 0x4C, 0x00, 0xFF),
            rgba(0x05, 0x50, 0xAE, 0xFF),
        ]
    );

    // 8 色 palette 全部不透明且互不相同；dark 与 light 是独立预设。
    for theme in [&dark, &light] {
        assert_eq!(theme.series_palette.len(), 8);
        for i in 0..8 {
            assert_eq!(theme.series_palette[i].a, 255);
            for j in (i + 1)..8 {
                assert_ne!(theme.series_palette[i], theme.series_palette[j]);
            }
        }
    }
    assert_ne!(dark, light);

    // Color 的通道可读、可比较、可序列化。
    let c = rgba(1, 2, 3, 4);
    assert_eq!((c.r, c.g, c.b, c.a), (1, 2, 3, 4));
    let json = serde_json::to_string(&dark).expect("serialize theme");
    let back: Theme = serde_json::from_str(&json).expect("deserialize theme");
    assert_eq!(back, dark);
}

// ---------------------------------------------------------------- LOD

#[test]
fn decide_lod_boundaries() {
    assert_eq!(decide_lod(0.59), LodLevel::Column);
    assert_eq!(decide_lod(0.6), LodLevel::Line);
    assert_eq!(decide_lod(1.49), LodLevel::Line);
    assert_eq!(decide_lod(1.5), LodLevel::Thin);
    assert_eq!(decide_lod(2.99), LodLevel::Thin);
    assert_eq!(decide_lod(3.0), LodLevel::Full);

    // 0、负数、NaN -> Column。
    assert_eq!(decide_lod(0.0), LodLevel::Column);
    assert_eq!(decide_lod(-0.0), LodLevel::Column);
    assert_eq!(decide_lod(-1.0), LodLevel::Column);
    assert_eq!(decide_lod(-100.0), LodLevel::Column);
    assert_eq!(decide_lod(f64::NAN), LodLevel::Column);
    assert_eq!(decide_lod(f64::NEG_INFINITY), LodLevel::Column);

    // 严格位于边界上的更大值。
    assert_eq!(decide_lod(0.600_000_1), LodLevel::Line);
    assert_eq!(decide_lod(1.500_000_1), LodLevel::Thin);
    assert_eq!(decide_lod(3.000_000_1), LodLevel::Full);
    assert_eq!(decide_lod(64.0), LodLevel::Full);
}

// ---------------------------------------------------------------- SceneBuilder

fn sp(layer: Layer, clip: Option<ClipId>, prim: Prim) -> ScenePrim {
    ScenePrim { layer, clip, prim }
}

#[test]
fn scene_builder_order_and_clip() {
    let color = rgba(10, 20, 30, 255);
    let color2 = rgba(40, 50, 60, 255);

    let rect_a = Rect::new(0.0, 0.0, 100.0, 80.0);
    let rect_b = Rect::new(20.0, 10.0, 50.0, 40.0);

    let mut b = SceneBuilder::new();
    assert_eq!(b.len(), 0);
    let id_a = b.clip(rect_a);
    let id_a_again = b.clip(rect_a);
    let id_b = b.clip(rect_b);
    assert_eq!(id_a, ClipId(0));
    assert_eq!(id_a_again, ClipId(0), "same rect must reuse clip id");
    assert_eq!(id_b, ClipId(1), "different rect gets next id");
    // 重复 clip 不新增条目。
    assert_eq!(b.clip(rect_a), id_a);
    assert_eq!(b.clip(rect_b), id_b);

    let quad_bg = Prim::Quad {
        rect: Rect::new(0.0, 0.0, 400.0, 300.0),
        color,
        corner_radius: 0.0,
    };
    let quad_axis = Prim::Quad {
        rect: Rect::new(0.0, 0.0, 40.0, 20.0),
        color: color2,
        corner_radius: 2.0,
    };
    let quad_s1 = Prim::Quad {
        rect: Rect::new(10.0, 10.0, 5.0, 20.0),
        color,
        corner_radius: 0.0,
    };
    let quad_s2 = Prim::Quad {
        rect: Rect::new(20.0, 10.0, 5.0, 15.0),
        color: color2,
        corner_radius: 0.0,
    };
    let line_grid = Prim::Line {
        from: Point { x: 0.0, y: 50.0 },
        to: Point { x: 400.0, y: 50.0 },
        width: 1.0,
        color: color2,
        dash: Some(Dash { on: 4.0, off: 2.0 }),
    };
    let line_s1 = Prim::Line {
        from: Point { x: 12.5, y: 10.0 },
        to: Point { x: 12.5, y: 30.0 },
        width: 1.0,
        color,
        dash: None,
    };
    let line_s2 = Prim::Line {
        from: Point { x: 22.5, y: 10.0 },
        to: Point { x: 22.5, y: 25.0 },
        width: 1.0,
        color: color2,
        dash: None,
    };
    let poly_s = Prim::Polyline {
        points: smallvec::smallvec![
            Point { x: 1.0, y: 2.0 },
            Point { x: 3.0, y: 4.0 },
            Point { x: 5.0, y: 6.5 }
        ],
        width: 1.5,
        color,
        closed: true,
        fill: Some(color2),
    };
    let poly_cross = Prim::Polyline {
        points: smallvec::smallvec![Point { x: 9.0, y: 9.0 }, Point { x: 19.0, y: 19.0 }],
        width: 1.0,
        color: color2,
        closed: false,
        fill: None,
    };
    let text_bg = Prim::Text {
        pos: Point { x: 4.0, y: 5.0 },
        text: "bg".into(),
        size: 12.0,
        color,
        align: TextAlign::Left,
        baseline: TextBaseline::Top,
    };
    let text_s = Prim::Text {
        pos: Point { x: 30.0, y: 40.0 },
        text: "series".into(),
        size: 10.0,
        color: color2,
        align: TextAlign::Center,
        baseline: TextBaseline::Middle,
    };
    let text_overlay = Prim::Text {
        pos: Point { x: 50.0, y: 60.0 },
        text: "overlay".into(),
        size: 11.0,
        color,
        align: TextAlign::Right,
        baseline: TextBaseline::Bottom,
    };
    let text_tooltip = Prim::Text {
        pos: Point { x: 70.0, y: 80.0 },
        text: "tooltip".into(),
        size: 13.0,
        color,
        align: TextAlign::Left,
        baseline: TextBaseline::Top,
    };

    // 故意打乱 push 顺序，覆盖全部 Layer 与全部 Prim 类型。
    b.push(Layer::Tooltip, None, text_tooltip.clone());
    b.push(Layer::Series, Some(id_a), line_s1.clone());
    b.push(Layer::Axis, None, quad_axis.clone());
    b.push(Layer::Background, None, quad_bg.clone());
    b.push(Layer::Series, Some(id_a), quad_s1.clone());
    b.push(Layer::Background, None, text_bg.clone());
    b.push(Layer::Series, Some(id_b), poly_s.clone());
    b.push(Layer::Series, Some(id_a), text_s.clone());
    b.push(Layer::Series, Some(id_a), line_s2.clone());
    b.push(Layer::Series, Some(id_a), quad_s2.clone());
    b.push(Layer::Grid, None, line_grid.clone());
    b.push(Layer::Overlay, None, text_overlay.clone());
    b.push(Layer::Crosshair, None, poly_cross.clone());
    assert_eq!(b.len(), 13);

    let scene = b.finish();
    assert_eq!(scene.clips, vec![rect_a, rect_b]);
    assert_eq!(scene.clip_rect(ClipId(0)), Some(rect_a));
    assert_eq!(scene.clip_rect(id_b), Some(rect_b));
    assert_eq!(scene.clip_rect(ClipId(2)), None);
    assert_eq!(scene.clip_rect(ClipId(u32::MAX)), None);

    let expected = vec![
        sp(Layer::Background, None, quad_bg),
        sp(Layer::Background, None, text_bg),
        sp(Layer::Grid, None, line_grid),
        sp(Layer::Series, Some(id_a), quad_s1),
        sp(Layer::Series, Some(id_a), quad_s2),
        sp(Layer::Series, Some(id_a), line_s1),
        sp(Layer::Series, Some(id_a), line_s2),
        sp(Layer::Series, Some(id_b), poly_s),
        sp(Layer::Series, Some(id_a), text_s),
        sp(Layer::Axis, None, quad_axis),
        sp(Layer::Overlay, None, text_overlay),
        sp(Layer::Crosshair, None, poly_cross),
        sp(Layer::Tooltip, None, text_tooltip),
    ];
    assert_eq!(scene.prims, expected);

    // 独立断言排序键非降；同 (layer, kind) 相对顺序即插入顺序。
    for w in scene.prims.windows(2) {
        let prev = (&w[0].layer, kind_rank(&w[0].prim));
        let next = (&w[1].layer, kind_rank(&w[1].prim));
        assert!(prev <= next, "order violated: {prev:?} > {next:?}");
    }
    // Layer 的声明顺序即 z 序。
    assert!(Layer::Background < Layer::Grid);
    assert!(Layer::Grid < Layer::Series);
    assert!(Layer::Series < Layer::Axis);
    assert!(Layer::Axis < Layer::Overlay);
    assert!(Layer::Overlay < Layer::Crosshair);
    assert!(Layer::Crosshair < Layer::Tooltip);

    // 默认构造与 new 等价；空 builder finish 得到空 Scene。
    assert_eq!(SceneBuilder::default().len(), 0);
    assert_eq!(SceneBuilder::new().finish(), Scene::default());
}

// ---------------------------------------------------------------- build_candles

#[test]
fn build_candles_full_thin_line_column() {
    let scale = price_scale();
    let p = plot();
    let theme = Theme::dark();
    let bars = small_bars();
    let expected_colors = [
        theme.up,   // 上涨
        theme.down, // 下跌
        theme.up,   // 平盘归 up
        theme.up,   // 长影线上涨
    ];

    for &lod in &[
        LodLevel::Full,
        LodLevel::Thin,
        LodLevel::Line,
        LodLevel::Column,
    ] {
        let (scene, stats, vp) = build_small(lod, &theme);
        assert_eq!(stats.lod, lod);
        assert_eq!(stats.visible_bars, 4, "{lod:?}");
        assert_eq!(stats.skipped_non_finite, 0, "{lod:?}");
        assert_eq!(scene.clips, vec![p], "{lod:?}");
        // 所有图元均在 Series 层且引用裁剪矩形。
        for prim in &scene.prims {
            assert_eq!(prim.layer, Layer::Series);
            assert_eq!(prim.clip, Some(ClipId(0)));
            assert_eq!(scene.clip_rect(prim.clip.expect("clip")), Some(p));
        }
        // finish 后的稳定排序：同层 Quad 在前，随后 Line（无 Polyline/Text）。
        for w in scene.prims.windows(2) {
            let a = (&w[0].layer, kind_rank(&w[0].prim));
            let b = (&w[1].layer, kind_rank(&w[1].prim));
            assert!(a <= b, "{lod:?} order {a:?} > {b:?}");
        }
        assert!(
            scene
                .prims
                .iter()
                .all(|prim| matches!(prim.prim, Prim::Quad { .. } | Prim::Line { .. }))
        );

        match lod {
            LodLevel::Full | LodLevel::Thin => {
                let body_w = if lod == LodLevel::Thin {
                    1.0
                } else {
                    (vp.bar_width * 0.7).max(1.0)
                };
                assert_eq!(stats.emitted, 8, "{lod:?}");
                assert_eq!(scene.prims.len(), 8);
                // 4 个 Quad 在前，4 个 Line 在后。
                for i in 0..4 {
                    let bar = bars[i];
                    let x = index_to_x(&vp, i as f64, p);
                    let y_high = price_to_y(&scale, bar.high, p);
                    let y_low = price_to_y(&scale, bar.low, p);
                    let y_open = price_to_y(&scale, bar.open, p);
                    let y_close = price_to_y(&scale, bar.close, p);
                    let mut top = y_open.min(y_close);
                    let mut bottom = y_open.max(y_close);
                    if bottom - top < 1.0 {
                        let mid = (top + bottom) / 2.0;
                        top = mid - 0.5;
                        bottom = mid + 0.5;
                    }
                    let expected_rect = Rect::new(x - body_w / 2.0, top, body_w, bottom - top);

                    let (rect, color, corner_radius, clip) = expect_quad(&scene.prims[i]);
                    assert!(
                        rect_approx(rect, expected_rect),
                        "{lod:?} bar {i} rect {rect:?} != {expected_rect:?}"
                    );
                    assert_eq!(color, expected_colors[i], "{lod:?} bar {i}");
                    assert_eq!(corner_radius, 0.0);
                    assert_eq!(clip, Some(ClipId(0)));
                    assert!(rect.height >= 1.0, "{lod:?} bar {i} body height");

                    let (from, to, width, line_color, dash, line_clip) =
                        expect_line(&scene.prims[4 + i]);
                    assert!(point_approx(from, Point { x, y: y_high }));
                    assert!(point_approx(to, Point { x, y: y_low }));
                    assert_eq!(width, 1.0);
                    assert_eq!(line_color, expected_colors[i]);
                    assert_eq!(dash, None);
                    assert_eq!(line_clip, Some(ClipId(0)));
                }

                // 十字星（索引 2）实体高度至少 1px；Full body 宽 = max(1, bw*0.7)=7。
                let (doji_rect, _, _, _) = expect_quad(&scene.prims[2]);
                assert!(doji_rect.height >= 1.0 - EPS);
                assert!((doji_rect.height - 1.0).abs() < EPS);
                if lod == LodLevel::Full {
                    assert!((doji_rect.width - 7.0).abs() < EPS);
                } else {
                    assert!((doji_rect.width - 1.0).abs() < EPS);
                }
            }
            LodLevel::Line => {
                assert_eq!(stats.emitted, 4);
                assert_eq!(scene.prims.len(), 4);
                assert!(
                    scene
                        .prims
                        .iter()
                        .all(|p| matches!(p.prim, Prim::Line { .. }))
                );
                for i in 0..4 {
                    let bar = bars[i];
                    let x = index_to_x(&vp, i as f64, p);
                    let y_high = price_to_y(&scale, bar.high, p);
                    let y_low = price_to_y(&scale, bar.low, p);
                    let (from, to, width, color, dash, clip) = expect_line(&scene.prims[i]);
                    assert!(point_approx(from, Point { x, y: y_high }));
                    assert!(point_approx(to, Point { x, y: y_low }));
                    assert_eq!(width, 1.0);
                    assert_eq!(color, expected_colors[i]);
                    assert_eq!(dash, None);
                    assert_eq!(clip, Some(ClipId(0)));
                }
            }
            LodLevel::Column => {
                // 独立参考：按像素列聚合 range 内每根 bar。
                let cols = p.width.ceil().max(0.0) as usize;
                let mut buckets: BTreeMap<usize, (f64, f64, f64, f64)> = BTreeMap::new();
                for (i, bar) in bars.iter().enumerate() {
                    let x = index_to_x(&vp, i as f64, p);
                    if x < p.left() || x >= p.right() {
                        continue;
                    }
                    let col = ((x - p.left()).floor() as usize).min(cols - 1);
                    buckets
                        .entry(col)
                        .and_modify(|b| {
                            b.0 = b.0.min(bar.low);
                            b.1 = b.1.max(bar.high);
                            b.3 = bar.close;
                        })
                        .or_insert((bar.low, bar.high, bar.open, bar.close));
                }
                assert_eq!(
                    buckets.len(),
                    3,
                    "small fixture should span 3 pixel columns"
                );
                assert_eq!(stats.emitted, buckets.len());
                assert_eq!(scene.prims.len(), buckets.len());
                for (out_idx, (col, (min_low, max_high, first_open, last_close))) in
                    buckets.iter().enumerate()
                {
                    let (from, to, width, color, dash, clip) = expect_line(&scene.prims[out_idx]);
                    let x_col = p.left() + *col as f64 + 0.5;
                    assert!((from.x - x_col).abs() < EPS);
                    assert!((to.x - x_col).abs() < EPS);
                    assert!(
                        (from.y - price_to_y(&scale, *max_high, p)).abs() < EPS,
                        "bucket {col} y_hi"
                    );
                    assert!(
                        (to.y - price_to_y(&scale, *min_low, p)).abs() < EPS,
                        "bucket {col} y_lo"
                    );
                    let expected = if *last_close >= *first_open {
                        theme.up
                    } else {
                        theme.down
                    };
                    assert_eq!(color, expected, "bucket {col} color");
                    assert_eq!(width, 1.0);
                    assert_eq!(dash, None);
                    assert_eq!(clip, Some(ClipId(0)));
                }
                // 桶顺序按 col 升序。
                let xs: Vec<f64> = scene.prims.iter().map(|p| expect_line(p).0.x).collect();
                assert!(xs.windows(2).all(|w| w[0] < w[1]));
                // 输出桶数必不超过 ceil(plot.width)。
                assert!(stats.emitted <= cols);
            }
        }
    }
}

#[test]
fn build_candles_uses_injected_theme_colors_only() {
    let series = small_series();
    let scale = price_scale();
    let p = plot();
    let vp = viewport_for(LodLevel::Full, p.width);

    let dark = Theme::dark();
    let mut custom = dark.clone();
    custom.up = rgba(1, 2, 3, 255);
    custom.down = rgba(4, 5, 6, 255);

    let mut b_dark = SceneBuilder::new();
    let s_dark = build_candles(&mut b_dark, &series, &vp, &scale, p, &dark);
    let scene_dark = b_dark.finish();

    let mut b_custom = SceneBuilder::new();
    let s_custom = build_candles(&mut b_custom, &series, &vp, &scale, p, &custom);
    let scene_custom = b_custom.finish();

    let mut b_light = SceneBuilder::new();
    let s_light = build_candles(&mut b_light, &series, &vp, &scale, p, &Theme::light());
    let scene_light = b_light.finish();

    assert_eq!(s_dark, s_custom);
    assert_eq!(s_dark, s_light);

    // 只换 Theme：颜色字段变，几何完全不变。
    assert_eq!(strip_colors(&scene_dark), strip_colors(&scene_custom));
    assert_eq!(strip_colors(&scene_dark), strip_colors(&scene_light));
    assert_ne!(scene_dark, scene_custom);

    // 颜色只来自 theme.up/down：上涨（0,3）与平盘（2）用 up，下跌（1）用 down。
    let expected = [custom.up, custom.down, custom.up, custom.up];
    for i in 0..4 {
        let (_, color, _, _) = expect_quad(&scene_custom.prims[i]);
        assert_eq!(color, expected[i], "quad bar {i}");
        let (_, _, _, line_color, _, _) = expect_line(&scene_custom.prims[4 + i]);
        assert_eq!(line_color, expected[i], "wick bar {i}");
    }
    for prim in &scene_custom.prims {
        let color = match &prim.prim {
            Prim::Quad { color, .. } | Prim::Line { color, .. } => *color,
            other => panic!("unexpected prim {other:?}"),
        };
        assert!(color == custom.up || color == custom.down);
    }
}

fn strip_colors(scene: &Scene) -> Scene {
    let zero = rgba(0, 0, 0, 0);
    let prims = scene
        .prims
        .iter()
        .map(|sp| {
            let prim = match &sp.prim {
                Prim::Quad {
                    rect,
                    corner_radius,
                    ..
                } => Prim::Quad {
                    rect: *rect,
                    color: zero,
                    corner_radius: *corner_radius,
                },
                Prim::Line {
                    from,
                    to,
                    width,
                    dash,
                    ..
                } => Prim::Line {
                    from: *from,
                    to: *to,
                    width: *width,
                    color: zero,
                    dash: *dash,
                },
                Prim::Polyline {
                    points,
                    width,
                    closed,
                    ..
                } => Prim::Polyline {
                    points: points.clone(),
                    width: *width,
                    color: zero,
                    closed: *closed,
                    fill: None,
                },
                Prim::Text {
                    pos,
                    text,
                    size,
                    align,
                    baseline,
                    ..
                } => Prim::Text {
                    pos: *pos,
                    text: text.clone(),
                    size: *size,
                    color: zero,
                    align: *align,
                    baseline: *baseline,
                },
            };
            ScenePrim {
                layer: sp.layer,
                clip: sp.clip,
                prim,
            }
        })
        .collect();
    Scene {
        clips: scene.clips.clone(),
        prims,
    }
}

#[test]
fn build_candles_skips_non_finite() {
    let series = small_series();
    let p = plot();
    let theme = Theme::dark();

    // 非法 scale（min == max）：price_to_y 返回 NaN，所有可见 bar 都被跳过并计数。
    let bad_scale = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 100.0,
        max: 100.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    for &lod in &[
        LodLevel::Full,
        LodLevel::Thin,
        LodLevel::Line,
        LodLevel::Column,
    ] {
        let vp = viewport_for(lod, p.width);
        let mut builder = SceneBuilder::new();
        let stats = build_candles(&mut builder, &series, &vp, &bad_scale, p, &theme);
        assert_eq!(stats.lod, lod);
        assert_eq!(stats.visible_bars, 4, "{lod:?}");
        assert_eq!(stats.skipped_non_finite, 4, "{lod:?}");
        assert_eq!(stats.emitted, 0, "{lod:?}");
        let scene = builder.finish();
        assert!(scene.prims.is_empty(), "{lod:?}");
        // 非法 plot/bar_width 的提前返回才不添加 clip；这里 plot 合法，clip 已被添加。
        assert_eq!(scene.clips, vec![p], "{lod:?}");
    }

    // 多种非法 scale：NaN 域、Percent 缺基期。
    let bad_scales = [
        PriceScale {
            min: f64::NAN,
            ..bad_scale
        },
        PriceScale {
            max: f64::INFINITY,
            ..bad_scale
        },
        PriceScale {
            reverse: false,
            mode: PriceScaleMode::Percent,
            min: 75.0,
            max: 135.0,
            top_pad_ratio: 0.08,
            bottom_pad_ratio: 0.08,
            reference_price: None,
        },
        PriceScale {
            reverse: false,
            mode: PriceScaleMode::Log,
            min: -10.0,
            max: 135.0,
            top_pad_ratio: 0.08,
            bottom_pad_ratio: 0.08,
            reference_price: None,
        },
    ];
    for bad in &bad_scales {
        let vp = viewport_for(LodLevel::Full, p.width);
        let mut builder = SceneBuilder::new();
        let stats = build_candles(&mut builder, &series, &vp, bad, p, &theme);
        assert_eq!(stats.visible_bars, 4, "{bad:?}");
        assert_eq!(stats.skipped_non_finite, 4, "{bad:?}");
        assert_eq!(stats.emitted, 0, "{bad:?}");
        assert!(builder.finish().prims.is_empty());
    }
}

#[test]
fn build_candles_invalid_inputs_and_empty_series() {
    let series = small_series();
    let scale = price_scale();
    let theme = Theme::dark();
    let p = plot();

    // 非法 plot 或 bar_width：不追加图元、不添加 clip、stats 除 lod 外全 0。
    let bad_cases = [
        (Rect::new(0.0, 0.0, 0.0, 300.0), 8.0),
        (Rect::new(0.0, 0.0, 400.0, -1.0), 8.0),
        (Rect::new(f64::NAN, 0.0, 400.0, 300.0), 8.0),
        (Rect::new(0.0, 0.0, f64::INFINITY, 300.0), 8.0),
        (p, 0.0),
        (p, -1.0),
        (p, f64::NAN),
        (p, f64::INFINITY),
    ];
    for (bad_plot, bw) in bad_cases {
        let vp = Viewport {
            right: 10.0,
            bar_width: bw,
            right_padding_ratio: 0.08,
        };
        let mut builder = SceneBuilder::new();
        let stats = build_candles(&mut builder, &series, &vp, &scale, bad_plot, &theme);
        assert_eq!(stats.lod, decide_lod(bw));
        assert_eq!(stats.visible_bars, 0, "plot={bad_plot:?} bw={bw}");
        assert_eq!(stats.emitted, 0);
        assert_eq!(stats.skipped_non_finite, 0);
        let scene = builder.finish();
        assert!(scene.clips.is_empty());
        assert!(scene.prims.is_empty());
    }

    // 空序列：合法 plot 仍会登记 clip，但没有图元。
    let empty = Series::new("EMPTY", Period::Min1);
    let vp = viewport_for(LodLevel::Full, p.width);
    let mut builder = SceneBuilder::new();
    let stats = build_candles(&mut builder, &empty, &vp, &scale, p, &theme);
    assert_eq!(
        stats,
        BuildStats {
            lod: LodLevel::Full,
            visible_bars: 0,
            emitted: 0,
            skipped_non_finite: 0,
        }
    );
    let scene = builder.finish();
    assert_eq!(scene.clips, vec![p]);
    assert!(scene.prims.is_empty());

    // 单根 bar：四档都不 panic，输出数量符合各自形态。
    let one = Series::from_closed(
        "ONE",
        Period::Min1,
        [Bar {
            ts: 0,
            open: 10.0,
            high: 11.0,
            low: 9.0,
            close: 10.5,
            volume: 1.0,
        }],
    )
    .expect("valid single bar");
    let one_scale = PriceScale {
        min: 0.0,
        max: 20.0,
        ..price_scale()
    };
    for &lod in &[
        LodLevel::Full,
        LodLevel::Thin,
        LodLevel::Line,
        LodLevel::Column,
    ] {
        let vp = clamp_viewport(
            Viewport {
                right: 0.0,
                bar_width: bar_width_for(lod),
                right_padding_ratio: 0.08,
            },
            1,
            p.width,
        );
        let mut builder = SceneBuilder::new();
        let stats = build_candles(&mut builder, &one, &vp, &one_scale, p, &theme);
        assert_eq!(stats.lod, lod);
        assert_eq!(stats.visible_bars, 1);
        assert_eq!(stats.skipped_non_finite, 0);
        let expected_emitted = match lod {
            LodLevel::Full | LodLevel::Thin => 2,
            LodLevel::Line | LodLevel::Column => 1,
        };
        assert_eq!(stats.emitted, expected_emitted, "{lod:?}");
        assert_eq!(builder.finish().prims.len(), expected_emitted);
    }
}

#[test]
fn candles_100k_column_prim_budget() {
    const N: usize = 100_000;
    let bars = (0..N).map(|i| {
        let base = 100.0 + (i % 100) as f64 * 0.01;
        let close = if i % 2 == 0 { base + 0.1 } else { base - 0.1 };
        Bar {
            ts: 1_704_067_200_000 + i as i64 * 60_000,
            open: base,
            high: base + 0.5,
            low: base - 0.5,
            close,
            volume: 1000.0 + (i % 1000) as f64,
        }
    });
    let series = Series::from_closed("BIG", Period::Min1, bars).expect("valid 100k series");
    assert_eq!(series.len(), N);

    let p = Rect::new(20.0, 10.0, 1290.0, 720.0);
    let bw = 0.5;
    let right = klinegp_core::scale::auto_follow_right(N, bw, p.width, 0.08);
    let vp = Viewport {
        right,
        bar_width: bw,
        right_padding_ratio: 0.08,
    };
    let scale = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 99.0,
        max: 102.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let mut builder = SceneBuilder::new();
    let stats = build_candles(&mut builder, &series, &vp, &scale, p, &Theme::dark());
    println!(
        "100k Column budget: lod={:?} visible_bars={} emitted={} skipped={}",
        stats.lod, stats.visible_bars, stats.emitted, stats.skipped_non_finite
    );
    assert_eq!(stats.lod, LodLevel::Column);
    assert_eq!(stats.skipped_non_finite, 0);
    assert!(stats.visible_bars > 0);
    assert!(
        stats.emitted <= 1300,
        "emitted {} must be <= 1300 (plot.width + 10)",
        stats.emitted
    );
    assert!(stats.emitted <= p.width.ceil() as usize);
    let scene = builder.finish();
    assert_eq!(scene.prims.len(), stats.emitted);
    assert!(scene.prims.iter().all(|sp| sp.layer == Layer::Series
        && sp.clip == Some(ClipId(0))
        && matches!(sp.prim, Prim::Line { .. })));
}

/// 超宽 plot（列数 > COLUMN_DENSE_LIMIT）时 Column 聚合走稀疏回退：
/// 少量 bar 分散在极宽 plot 上，不分配巨型 Vec，结果仍按列升序且计数正确。
#[test]
fn candles_column_sparse_fallback_on_ultrawide_plot() {
    let bars: Vec<Bar> = (0..200)
        .map(|i| {
            let open = 100.0 + (i % 20) as f64 * 0.05;
            Bar {
                ts: 1_704_067_200_000 + i as i64 * 60_000,
                open,
                high: open + 0.6,
                low: open - 0.6,
                close: if i % 2 == 0 { open + 0.2 } else { open - 0.2 },
                volume: 100.0 + i as f64,
            }
        })
        .collect();
    let series = Series::from_closed("WIDE", Period::Min1, bars).expect("valid series");
    let p = Rect::new(0.0, 0.0, 66_000.0, 300.0);
    let vp = Viewport {
        right: 200.0,
        bar_width: 0.1,
        right_padding_ratio: 0.08,
    };
    let scale = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 90.0,
        max: 125.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let mut builder = SceneBuilder::new();
    let stats = build_candles(&mut builder, &series, &vp, &scale, p, &Theme::dark());
    assert_eq!(stats.lod, LodLevel::Column);
    assert_eq!(stats.skipped_non_finite, 0);
    assert!(stats.visible_bars > 0);
    assert!(stats.emitted > 0);
    assert!(stats.emitted <= stats.visible_bars);
    assert!(stats.emitted <= 200);
    let scene = builder.finish();
    assert_eq!(scene.prims.len(), stats.emitted);
    // 输出按 x 升序（列升序）；稀疏 BTreeMap 与 Dense 共用 into_sorted 路径。
    let mut last_x = f64::NEG_INFINITY;
    for sp in &scene.prims {
        match &sp.prim {
            Prim::Line { from, to, .. } => {
                assert_eq!(from.x, to.x);
                assert!(from.x >= last_x);
                last_x = from.x;
                assert!(from.x >= p.left() && from.x <= p.right());
                assert!(from.y.is_finite() && to.y.is_finite());
            }
            other => panic!("unexpected primitive: {other:?}"),
        }
    }
}

fn dense_bars(n: usize) -> Vec<Bar> {
    (0..n)
        .map(|i| {
            let open = 100.0 + ((i * 7) % 23) as f64 * 0.05;
            let close = open + (((i * 5) % 11) as f64 - 5.0) * 0.03;
            Bar {
                ts: 1_700_000_000_000 + i as i64 * 60_000,
                open,
                high: open.max(close) + 0.3 + (i % 5) as f64 * 0.02,
                low: open.min(close) - 0.3 - (i % 3) as f64 * 0.02,
                close,
                volume: 1000.0 + (i % 97) as f64,
            }
        })
        .collect()
}

fn dense_series(n: usize, with_forming: bool) -> Series {
    let bars = dense_bars(n);
    let last = bars.last().copied().expect("non-empty fixture");
    let mut series = Series::from_closed("DENSE", Period::Min1, bars).expect("valid series");
    if with_forming {
        let outcome = series
            .apply_tick(Tick {
                ts: last.ts + 60_000,
                price: last.close + 0.1,
                volume_delta: 5.0,
            })
            .expect("valid forming tick");
        assert!(matches!(
            outcome,
            klinegp_core::data::TickOutcome::StartedForming
        ));
    }
    series
}

type ColumnLine = (f64, f64, f64, Color);

/// 独立逐 bar reference：与 P9 Column 分支相同语义（无块摘要）。
fn column_reference(
    series: &Series,
    vp: &Viewport,
    price: &PriceScale,
    plot: Rect,
    theme: &Theme,
) -> (usize, usize, usize, Vec<ColumnLine>) {
    let range = visible_range(vp, plot, series.len());
    let cols = plot.width.ceil().max(0.0) as usize;
    let mut buckets: BTreeMap<usize, (f64, f64, f64, f64, usize)> = BTreeMap::new();
    let mut skipped = 0usize;
    if cols > 0 {
        for i in range.clone() {
            let Some(bar) = series.get(i) else {
                continue;
            };
            let y_high = price_to_y(price, bar.high, plot);
            let y_low = price_to_y(price, bar.low, plot);
            if !y_high.is_finite() || !y_low.is_finite() {
                skipped += 1;
                continue;
            }
            let x = index_to_x(vp, i as f64, plot);
            if x < plot.left() || x >= plot.right() {
                continue;
            }
            let col = ((x - plot.left()).floor() as usize).min(cols - 1);
            buckets
                .entry(col)
                .and_modify(|(min_low, max_high, _first_open, last_close, count)| {
                    *min_low = min_low.min(bar.low);
                    *max_high = max_high.max(bar.high);
                    *last_close = bar.close;
                    *count += 1;
                })
                .or_insert((bar.low, bar.high, bar.open, bar.close, 1));
        }
    }
    let mut lines = Vec::new();
    for (col, (min_low, max_high, first_open, last_close, count)) in buckets {
        let x_col = plot.left() + col as f64 + 0.5;
        let y_hi = price_to_y(price, max_high, plot);
        let y_lo = price_to_y(price, min_low, plot);
        if !y_hi.is_finite() || !y_lo.is_finite() {
            skipped += count;
            continue;
        }
        let color = if last_close >= first_open {
            theme.up
        } else {
            theme.down
        };
        lines.push((x_col, y_hi, y_lo, color));
    }
    (range.len(), lines.len(), skipped, lines)
}

fn actual_column_lines(scene: &Scene) -> Vec<ColumnLine> {
    scene
        .prims
        .iter()
        .map(|sp| match &sp.prim {
            Prim::Line {
                from, to, color, ..
            } => {
                assert_eq!(from.x, to.x);
                (from.x, from.y, to.y, *color)
            }
            other => panic!("unexpected Column primitive: {other:?}"),
        })
        .collect()
}

#[test]
fn candles_column_block_summary_matches_naive_exactly() {
    let plot = Rect::new(0.0, 0.0, 100.0, 200.0);
    let price = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 90.0,
        max: 125.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let theme = Theme::dark();
    let n = 65_536usize;
    let full_vp = Viewport {
        right: auto_follow_right(n, 0.001, plot.width, 0.08),
        bar_width: 0.001,
        right_padding_ratio: 0.08,
    };
    // range 结束于非块边界，且包含 forming/尾部不足 64 的块。
    let partial_vp = Viewport {
        right: 40_001.0,
        bar_width: 0.001,
        right_padding_ratio: 0.08,
    };
    for (with_forming, vp) in [(false, full_vp), (true, full_vp), (false, partial_vp)] {
        let series = dense_series(n, with_forming);
        let (expected_visible, expected_emitted, expected_skipped, expected_lines) =
            column_reference(&series, &vp, &price, plot, &theme);
        let mut builder = SceneBuilder::new();
        let stats = build_candles(&mut builder, &series, &vp, &price, plot, &theme);
        let scene = builder.finish();
        assert_eq!(stats.lod, LodLevel::Column);
        assert_eq!(
            stats.visible_bars, expected_visible,
            "forming={with_forming}"
        );
        assert_eq!(stats.emitted, expected_emitted, "forming={with_forming}");
        assert_eq!(
            stats.skipped_non_finite, expected_skipped,
            "forming={with_forming}"
        );
        assert_eq!(scene.prims.len(), stats.emitted);
        assert_eq!(
            actual_column_lines(&scene),
            expected_lines,
            "block summary vs naive (forming={with_forming}, right={})",
            vp.right
        );
    }

    // 非法 scale：块极值不可绘时必须回退逐 bar，并保持 skipped 计数精确。
    let bad_scale = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 100.0,
        max: 100.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let series = dense_series(n, false);
    let (expected_visible, expected_emitted, expected_skipped, expected_lines) =
        column_reference(&series, &full_vp, &bad_scale, plot, &theme);
    assert_eq!(expected_visible, n);
    assert_eq!(expected_emitted, 0);
    assert_eq!(expected_skipped, n);
    let mut builder = SceneBuilder::new();
    let stats = build_candles(&mut builder, &series, &full_vp, &bad_scale, plot, &theme);
    let scene = builder.finish();
    assert_eq!(stats.lod, LodLevel::Column);
    assert_eq!(stats.visible_bars, expected_visible);
    assert_eq!(stats.emitted, expected_emitted);
    assert_eq!(stats.skipped_non_finite, expected_skipped);
    assert!(scene.prims.is_empty());
    assert!(expected_lines.is_empty());
}

#[test]
fn candles_column_noninteger_plot_and_varied_widths_match_naive() {
    // 非整数 plot 原点/尺寸会改变列取整与整块列判定；宽块跨度（0.59px/bar 时
    // 一个 64-bar 块可跨约 38 列）与 forming 尾部走逐 bar 回退。
    let plot = Rect::new(3.25, 7.5, 101.75, 190.5);
    let n = 65_536usize;
    let full_vp = Viewport {
        right: auto_follow_right(n, 0.001, plot.width, 0.08),
        bar_width: 0.001,
        right_padding_ratio: 0.08,
    };
    let wide_block_vp = Viewport {
        right: auto_follow_right(n, 0.59, plot.width, 0.08),
        bar_width: 0.59,
        right_padding_ratio: 0.08,
    };
    let theme = Theme::dark();
    let scales = [
        PriceScale {
            reverse: false,
            mode: PriceScaleMode::Linear,
            min: 90.0,
            max: 125.0,
            top_pad_ratio: 0.08,
            bottom_pad_ratio: 0.08,
            reference_price: None,
        },
        PriceScale {
            reverse: false,
            mode: PriceScaleMode::Log,
            min: 90.0,
            max: 125.0,
            top_pad_ratio: 0.08,
            bottom_pad_ratio: 0.08,
            reference_price: None,
        },
    ];
    let cases = [
        ("full", full_vp, false),
        ("full-forming", full_vp, true),
        (
            "partial",
            Viewport {
                right: 40_001.0,
                ..full_vp
            },
            true,
        ),
        ("wide-block-forming", wide_block_vp, true),
    ];
    for price in scales {
        for (label, vp, with_forming) in cases {
            let series = dense_series(n, with_forming);
            let (expected_visible, expected_emitted, expected_skipped, expected_lines) =
                column_reference(&series, &vp, &price, plot, &theme);
            let mut builder = SceneBuilder::new();
            let stats = build_candles(&mut builder, &series, &vp, &price, plot, &theme);
            let scene = builder.finish();
            assert_eq!(stats.lod, LodLevel::Column);
            assert_eq!(stats.visible_bars, expected_visible, "{label} {price:?}");
            assert_eq!(stats.emitted, expected_emitted, "{label} {price:?}");
            assert_eq!(
                stats.skipped_non_finite, expected_skipped,
                "{label} {price:?}"
            );
            assert_eq!(scene.prims.len(), stats.emitted);
            assert_eq!(
                actual_column_lines(&scene),
                expected_lines,
                "block summary vs naive ({label}, {price:?})"
            );
        }
    }
}
