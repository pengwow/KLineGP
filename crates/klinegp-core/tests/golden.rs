//! P1.4 四档 LOD 的 golden JSON 快照测试。
//!
//! 默认模式只读比较；仅当环境变量 `KLineGP_UPDATE_GOLDEN=1` 时才重写快照
//! （只应在人工确认输出变化后使用）。

mod common;

use std::collections::BTreeMap;

use klinegp_core::geometry::{Point, Rect};
use klinegp_core::scale::{PriceScale, Viewport, index_to_x, price_to_y};
use klinegp_core::scene::{
    BuildStats, ClipId, Dash, Layer, LodLevel, Prim, Scene, SceneBuilder, ScenePrim, build_candles,
    decide_lod,
};
use klinegp_core::theme::Theme;
use smallvec::SmallVec;

const EPS: f64 = 1e-9;
const NORMALIZE_SCALE: f64 = 1_000_000.0;
const UPDATE_ENV: &str = "KLineGP_UPDATE_GOLDEN";

/// (名字, LOD, bar_width 逻辑 px / bar)
const LODS: [(&str, LodLevel, f64); 4] = [
    ("full", LodLevel::Full, 6.0),
    ("thin", LodLevel::Thin, 2.0),
    ("line", LodLevel::Line, 1.0),
    ("column", LodLevel::Column, 0.4),
];

fn lod_config(name: &str) -> (LodLevel, f64) {
    LODS.iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, lod, bw)| (*lod, *bw))
        .unwrap_or_else(|| panic!("unknown golden case {name}"))
}

fn kind_rank(prim: &Prim) -> u8 {
    match prim {
        Prim::Quad { .. } => 0,
        Prim::Line { .. } => 1,
        Prim::Polyline { .. } => 2,
        Prim::Text { .. } => 3,
    }
}

fn is_up(close: f64, open: f64) -> bool {
    close >= open
}

fn expect_quad(prim: &ScenePrim) -> (Rect, klinegp_core::theme::Color, f64) {
    match &prim.prim {
        Prim::Quad {
            rect,
            color,
            corner_radius,
        } => (*rect, *color, *corner_radius),
        other => panic!("expected Quad, got {other:?}"),
    }
}

fn expect_line(prim: &ScenePrim) -> (Point, Point, f64, klinegp_core::theme::Color, Option<Dash>) {
    match &prim.prim {
        Prim::Line {
            from,
            to,
            width,
            color,
            dash,
        } => (*from, *to, *width, *color, *dash),
        other => panic!("expected Line, got {other:?}"),
    }
}

fn rect_close(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < EPS
        && (a.y - b.y).abs() < EPS
        && (a.width - b.width).abs() < EPS
        && (a.height - b.height).abs() < EPS
}

fn point_close(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < EPS && (a.y - b.y).abs() < EPS
}

/// 构建某一档 LOD 的原始场景并断言 stats。
fn build_case(name: &str) -> (Scene, BuildStats, Viewport, PriceScale, Theme, LodLevel) {
    let (lod, bw) = lod_config(name);
    let series = common::series();
    let plot = common::plot();
    let vp = common::viewport(bw);
    let price = common::price_scale(&series);
    let theme = common::theme();
    let mut builder = SceneBuilder::new();
    let stats = build_candles(&mut builder, &series, &vp, &price, plot, &theme);
    assert_eq!(stats.lod, lod, "{name}: LOD");
    assert_eq!(stats.lod, decide_lod(bw), "{name}: decide_lod");
    assert_eq!(
        stats.visible_bars,
        common::BAR_COUNT,
        "{name}: visible bars"
    );
    assert_eq!(stats.skipped_non_finite, 0, "{name}: skipped");
    (builder.finish(), stats, vp, price, theme, lod)
}

fn assert_scene_invariants(
    name: &str,
    scene: &Scene,
    vp: &Viewport,
    price: &PriceScale,
    theme: &Theme,
    lod: LodLevel,
) {
    let plot = common::plot();
    let bars = common::bars();

    // 裁剪表与引用合法：build_candles 自己 clip(plot)，所有图元引用 ClipId(0)。
    assert_eq!(scene.clips, vec![plot], "{name}: clips");
    assert_eq!(scene.clip_rect(ClipId(0)), Some(plot));
    assert_eq!(scene.clip_rect(ClipId(1)), None);
    for sp in &scene.prims {
        assert_eq!(sp.layer, Layer::Series, "{name}: layer");
        assert_eq!(sp.clip, Some(ClipId(0)), "{name}: clip ref");
        assert!(matches!(sp.prim, Prim::Quad { .. } | Prim::Line { .. }));
    }

    // 稳定排序：Layer 非降，同层 kind_rank 非降（Quad 0 然后 Line 1）。
    for w in scene.prims.windows(2) {
        let a = (w[0].layer, kind_rank(&w[0].prim));
        let b = (w[1].layer, kind_rank(&w[1].prim));
        assert!(a <= b, "{name}: order {a:?} > {b:?}");
    }
    assert!(
        scene
            .prims
            .windows(2)
            .all(|w| !(kind_rank(&w[0].prim) == 1 && kind_rank(&w[1].prim) == 0))
    );

    match lod {
        LodLevel::Full | LodLevel::Thin => {
            assert_eq!(scene.prims.len(), bars.len() * 2, "{name}: prim count");
            let body_w = if lod == LodLevel::Thin {
                1.0
            } else {
                (vp.bar_width * 0.7).max(1.0)
            };
            for (i, bar) in bars.iter().enumerate() {
                let x = index_to_x(vp, i as f64, plot);
                let y_high = price_to_y(price, bar.high, plot);
                let y_low = price_to_y(price, bar.low, plot);
                let y_open = price_to_y(price, bar.open, plot);
                let y_close = price_to_y(price, bar.close, plot);
                let mut top = y_open.min(y_close);
                let mut bottom = y_open.max(y_close);
                if bottom - top < 1.0 {
                    let mid = (top + bottom) / 2.0;
                    top = mid - 0.5;
                    bottom = mid + 0.5;
                }
                let expected_color = if is_up(bar.close, bar.open) {
                    theme.up
                } else {
                    theme.down
                };
                let expected_rect = Rect::new(x - body_w / 2.0, top, body_w, bottom - top);

                // 同层 Quad 全在 Line 之前，且各自保持插入顺序（第 i 根 bar）。
                let (rect, color, corner_radius) = expect_quad(&scene.prims[i]);
                assert!(
                    rect_close(rect, expected_rect),
                    "{name}: bar {i} quad rect {rect:?} vs {expected_rect:?}"
                );
                assert_eq!(color, expected_color, "{name}: bar {i} quad color");
                assert_eq!(corner_radius, 0.0, "{name}: bar {i} corner_radius");
                assert!(rect.height >= 1.0 - EPS, "{name}: bar {i} min body height");

                let (from, to, width, line_color, dash) = expect_line(&scene.prims[bars.len() + i]);
                assert!(
                    point_close(from, Point { x, y: y_high }),
                    "{name}: bar {i} wick from"
                );
                assert!(
                    point_close(to, Point { x, y: y_low }),
                    "{name}: bar {i} wick to"
                );
                assert_eq!(width, 1.0, "{name}: bar {i} wick width");
                assert_eq!(line_color, expected_color, "{name}: bar {i} wick color");
                assert_eq!(dash, None, "{name}: bar {i} dash");
            }
            // 同一类内的 x 随 bar 下标严格递增（插入序稳定）。
            let quad_x: Vec<f64> = (0..bars.len())
                .map(|i| expect_quad(&scene.prims[i]).0.x)
                .collect();
            assert!(quad_x.windows(2).all(|w| w[0] < w[1]), "{name}: quad order");
            let line_x: Vec<f64> = (0..bars.len())
                .map(|i| expect_line(&scene.prims[bars.len() + i]).0.x)
                .collect();
            assert!(line_x.windows(2).all(|w| w[0] < w[1]), "{name}: wick order");
        }
        LodLevel::Line => {
            assert_eq!(scene.prims.len(), bars.len(), "{name}: prim count");
            assert!(
                scene
                    .prims
                    .iter()
                    .all(|sp| matches!(sp.prim, Prim::Line { .. }))
            );
            for (i, bar) in bars.iter().enumerate() {
                let x = index_to_x(vp, i as f64, plot);
                let y_high = price_to_y(price, bar.high, plot);
                let y_low = price_to_y(price, bar.low, plot);
                let expected_color = if is_up(bar.close, bar.open) {
                    theme.up
                } else {
                    theme.down
                };
                let (from, to, width, color, dash) = expect_line(&scene.prims[i]);
                assert!(point_close(from, Point { x, y: y_high }));
                assert!(point_close(to, Point { x, y: y_low }));
                assert_eq!(width, 1.0);
                assert_eq!(color, expected_color, "{name}: bar {i} color");
                assert_eq!(dash, None);
            }
            let xs: Vec<f64> = scene.prims.iter().map(|p| expect_line(p).0.x).collect();
            assert!(xs.windows(2).all(|w| w[0] < w[1]), "{name}: line order");
        }
        LodLevel::Column => {
            // 独立参考聚合（BTreeMap 升序）。
            let cols = plot.width.ceil().max(0.0) as usize;
            let mut buckets: BTreeMap<usize, (f64, f64, f64, f64)> = BTreeMap::new();
            for (i, bar) in bars.iter().enumerate() {
                let x = index_to_x(vp, i as f64, plot);
                if x < plot.left() || x >= plot.right() {
                    continue;
                }
                let col = ((x - plot.left()).floor() as usize).min(cols - 1);
                buckets
                    .entry(col)
                    .and_modify(|b| {
                        b.0 = b.0.min(bar.low);
                        b.1 = b.1.max(bar.high);
                        b.3 = bar.close;
                    })
                    .or_insert((bar.low, bar.high, bar.open, bar.close));
            }
            assert!(!buckets.is_empty(), "{name}: expected non-empty columns");
            assert_eq!(
                scene.prims.len(),
                buckets.len(),
                "{name}: column prim count"
            );
            assert!(
                scene.prims.len() <= cols,
                "{name}: column count <= ceil(width)"
            );
            for (out_idx, (col, (min_low, max_high, first_open, last_close))) in
                buckets.iter().enumerate()
            {
                let (from, to, width, color, dash) = expect_line(&scene.prims[out_idx]);
                let x_col = plot.left() + *col as f64 + 0.5;
                assert!(
                    (from.x - x_col).abs() < EPS && (to.x - x_col).abs() < EPS,
                    "{name}: column {col} x"
                );
                let y_hi = price_to_y(price, *max_high, plot);
                let y_lo = price_to_y(price, *min_low, plot);
                assert!(
                    (from.y - y_hi).abs() < EPS && (to.y - y_lo).abs() < EPS,
                    "{name}: column {col} y"
                );
                let expected_color = if *last_close >= *first_open {
                    theme.up
                } else {
                    theme.down
                };
                assert_eq!(color, expected_color, "{name}: column {col} color");
                assert_eq!(width, 1.0);
                assert_eq!(dash, None);
            }
            let xs: Vec<f64> = scene.prims.iter().map(|p| expect_line(p).0.x).collect();
            assert!(xs.windows(2).all(|w| w[0] < w[1]), "{name}: column order");
        }
    }
}

fn round_geometry(value: f64) -> f64 {
    if !value.is_finite() {
        // 场景 builder 已跳过非有限几何；这里保留原值便于问题暴露。
        return value;
    }
    let rounded = (value * NORMALIZE_SCALE).round() / NORMALIZE_SCALE;
    if rounded == 0.0 { 0.0 } else { rounded }
}

fn normalize_point(p: Point) -> Point {
    Point {
        x: round_geometry(p.x),
        y: round_geometry(p.y),
    }
}

fn normalize_rect(r: Rect) -> Rect {
    Rect {
        x: round_geometry(r.x),
        y: round_geometry(r.y),
        width: round_geometry(r.width),
        height: round_geometry(r.height),
    }
}

/// 规范化：所有几何 f64（坐标/尺寸/线宽/圆角/虚线/字号）四舍五入到 1e-6 的整数倍；
/// 颜色、文本与枚举保持不变。
fn normalize_scene(scene: &Scene) -> Scene {
    let prims = scene
        .prims
        .iter()
        .map(|sp| {
            let prim = match &sp.prim {
                Prim::Quad {
                    rect,
                    color,
                    corner_radius,
                } => Prim::Quad {
                    rect: normalize_rect(*rect),
                    color: *color,
                    corner_radius: round_geometry(*corner_radius),
                },
                Prim::Line {
                    from,
                    to,
                    width,
                    color,
                    dash,
                } => Prim::Line {
                    from: normalize_point(*from),
                    to: normalize_point(*to),
                    width: round_geometry(*width),
                    color: *color,
                    dash: dash.map(|d| Dash {
                        on: round_geometry(d.on),
                        off: round_geometry(d.off),
                    }),
                },
                Prim::Polyline {
                    points,
                    width,
                    color,
                    closed,
                    fill,
                } => Prim::Polyline {
                    points: points
                        .iter()
                        .map(|p| normalize_point(*p))
                        .collect::<SmallVec<[Point; 8]>>(),
                    width: round_geometry(*width),
                    color: *color,
                    closed: *closed,
                    fill: *fill,
                },
                Prim::Text {
                    pos,
                    text,
                    size,
                    color,
                    align,
                    baseline,
                } => Prim::Text {
                    pos: normalize_point(*pos),
                    text: text.clone(),
                    size: round_geometry(*size),
                    color: *color,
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
        clips: scene.clips.iter().map(|r| normalize_rect(*r)).collect(),
        prims,
    }
}

fn golden_case(name: &str) {
    let (scene, _stats, vp, price, theme, lod) = build_case(name);
    assert_scene_invariants(name, &scene, &vp, &price, &theme, lod);

    let normalized = normalize_scene(&scene);
    let mut json = serde_json::to_string_pretty(&normalized).expect("serialize golden scene");
    json.push('\n');

    let update = std::env::var_os(UPDATE_ENV).as_deref() == Some(std::ffi::OsStr::new("1"));
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden");
    let path = dir.join(format!("{name}.json"));

    if update {
        std::fs::create_dir_all(&dir).expect("create golden directory");
        std::fs::write(&path, &json).expect("write golden snapshot");
        let read_back = std::fs::read_to_string(&path).expect("read back golden snapshot");
        assert_eq!(read_back, json, "{name}: written snapshot must round-trip");
    } else {
        let expected = std::fs::read_to_string(&path).unwrap_or_else(|error| {
            panic!(
                "golden snapshot {} missing/unreadable ({error}); generate only after manual confirmation with {UPDATE_ENV}=1 cargo test -p klinegp-core --test golden",
                path.display()
            )
        });
        assert_eq!(
            expected, json,
            "{name}: golden snapshot mismatch; review diff and update only after manual confirmation with {UPDATE_ENV}=1"
        );
    }
}

#[test]
fn golden_full() {
    let (lod, bw) = lod_config("full");
    assert_eq!(lod, LodLevel::Full);
    assert_eq!(decide_lod(bw), LodLevel::Full);
    golden_case("full");
}

#[test]
fn golden_thin() {
    let (lod, bw) = lod_config("thin");
    assert_eq!(lod, LodLevel::Thin);
    assert_eq!(decide_lod(bw), LodLevel::Thin);
    golden_case("thin");
}

#[test]
fn golden_line() {
    let (lod, bw) = lod_config("line");
    assert_eq!(lod, LodLevel::Line);
    assert_eq!(decide_lod(bw), LodLevel::Line);
    golden_case("line");
}

#[test]
fn golden_column() {
    let (lod, bw) = lod_config("column");
    assert_eq!(lod, LodLevel::Column);
    assert_eq!(decide_lod(bw), LodLevel::Column);
    golden_case("column");
}
