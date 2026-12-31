//! P6 core Overlay 模型/时间映射/吸附/投影/命中测试。

use klinegp_core::{
    AXIS_BUBBLE_CORNER_RADIUS, AXIS_BUBBLE_HEIGHT, Bar, ClipId, Color, Dash, DataPoint,
    DisplayOptions, FIB_RETRACEMENT_LEVELS, FIBONACCI_EXTENSION_LEVELS, Layer, OVERLAY_FILL_ALPHA,
    OVERLAY_HANDLE_RADIUS, OVERLAY_HIT_TOLERANCE, OVERLAY_LABEL_FONT_SIZE, OVERLAY_TEXT_FONT_SIZE,
    OVERLAY_TEXT_MAX_CHARS, Overlay, OverlayColor, OverlayError, OverlayHit, OverlayId,
    OverlayKind, OverlayLineStyle, OverlayPart, OverlayRenderContext, OverlayStyle, Period, Point,
    PriceScale, PriceScaleMode, Prim, Rect, Scene, SceneBuilder, Series, SnapOptions,
    TOOLTIP_FONT_SIZE, Theme, Tick, TickOutcome, Viewport, build_overlays,
    build_overlays_with_context, build_overlays_with_selection, fib_levels, hit_test_overlay,
    index_to_x, next_overlay_id, overlay_screen_points, price_to_y, snap_point, validate_overlays,
};

const BASE_TS: i64 = 1_700_000_000_000;
const MINUTE: i64 = 60_000;

fn raw_bar(ts: i64, close: f64) -> Bar {
    Bar {
        ts,
        open: close - 0.25,
        high: close + 1.0,
        low: close - 1.0,
        close,
        volume: 100.0,
    }
}

#[test]
fn overlay_filter_and_removal_defaults_are_unconstrained_and_empty() {
    let filter = klinegp_core::OverlayFilter::default();
    assert_eq!(filter.kind, None);
    assert_eq!(filter.locked, None);
    assert_eq!(filter.visible, None);

    let mut item = Overlay::new(
        OverlayId(7),
        OverlayKind::Rect,
        [
            DataPoint {
                time_ms: BASE_TS as f64,
                price: 100.0,
            },
            DataPoint {
                time_ms: (BASE_TS + 5 * MINUTE) as f64,
                price: 105.0,
            },
        ],
    )
    .expect("valid rect overlay");
    item.locked = true;
    item.visible = false;
    assert!(
        filter.matches(&item),
        "default filter must not restrict any dimension"
    );

    let removal = klinegp_core::OverlayRemoval::default();
    assert!(removal.removed.is_empty());
    assert!(removal.skipped_locked.is_empty());
    assert!(removal.skipped_unknown.is_empty());
}

#[test]
fn style_capability_flags_match_scene_semantics() {
    let fill_kinds = [
        OverlayKind::Rect,
        OverlayKind::Fibonacci,
        OverlayKind::FibRetracement,
        OverlayKind::ParallelChannel,
    ];
    let label_kinds = [OverlayKind::Fibonacci, OverlayKind::FibRetracement];
    for kind in OverlayKind::ALL {
        assert_eq!(
            kind.supports_fill(),
            fill_kinds.contains(&kind),
            "{kind:?} fill capability"
        );
        assert_eq!(
            kind.supports_percentage_labels(),
            label_kinds.contains(&kind),
            "{kind:?} percentage-label capability"
        );
    }
    assert_eq!(fill_kinds.len(), 4);
    assert_eq!(label_kinds.len(), 2);
}

fn base_series() -> Series {
    let bars = (0..30).map(|index| {
        let close = 20.0 + index as f64 * 2.0;
        Bar {
            ts: BASE_TS + index as i64 * MINUTE,
            open: close - 0.5,
            high: close + 1.5,
            low: close - 1.5,
            close,
            volume: 100.0 + index as f64,
        }
    });
    Series::from_closed("TEST", Period::Min1, bars).expect("valid base series")
}

struct Frame {
    series: Series,
    viewport: Viewport,
    plot: Rect,
    price_scale: PriceScale,
}

impl Frame {
    fn new() -> Self {
        let plot = Rect::new(0.0, 0.0, 400.0, 200.0);
        let viewport = Viewport {
            right: 30.0,
            bar_width: 10.0,
            right_padding_ratio: 0.0,
        };
        let price_scale = PriceScale {
            reverse: false,
            mode: PriceScaleMode::Linear,
            min: 0.0,
            max: 100.0,
            top_pad_ratio: 0.0,
            bottom_pad_ratio: 0.0,
            reference_price: None,
        };
        Self {
            series: base_series(),
            viewport,
            plot,
            price_scale,
        }
    }

    /// 基序列为均匀 1 分钟 bar，屏幕 x = 100 + 10 * index。
    fn x(&self, index: f64) -> f64 {
        index_to_x(&self.viewport, index, self.plot)
    }

    /// 线性价格轴 0..100 映射到 plot 高 200：y = 200 - 2 * price。
    fn y(&self, price: f64) -> f64 {
        price_to_y(&self.price_scale, price, self.plot)
    }

    fn point(&self, index: f64, price: f64) -> DataPoint {
        DataPoint {
            time_ms: BASE_TS as f64 + index * MINUTE as f64,
            price,
        }
    }

    fn screen(&self, point: DataPoint) -> Point {
        let index = self
            .series
            .time_to_float_index(point.time_ms)
            .expect("test point must map to an index");
        Point {
            x: index_to_x(&self.viewport, index, self.plot),
            y: price_to_y(&self.price_scale, point.price, self.plot),
        }
    }

    fn build(
        &self,
        overlays: &[Overlay],
        selected: Option<OverlayId>,
        theme: &Theme,
    ) -> (Scene, usize) {
        let mut builder = SceneBuilder::new();
        let count = build_overlays(
            &mut builder,
            overlays,
            selected,
            &self.series,
            &self.viewport,
            self.plot,
            &self.price_scale,
            theme,
        );
        (builder.finish(), count)
    }

    fn build_with_selection(
        &self,
        overlays: &[Overlay],
        selected: Option<OverlayId>,
        selected_overlays: &[OverlayId],
        theme: &Theme,
    ) -> (Scene, usize) {
        let mut builder = SceneBuilder::new();
        let count = build_overlays_with_selection(
            &mut builder,
            overlays,
            selected,
            selected_overlays,
            &self.series,
            &self.viewport,
            self.plot,
            &self.price_scale,
            theme,
            None,
        );
        (builder.finish(), count)
    }

    fn hit(
        &self,
        overlays: &[Overlay],
        selected: Option<OverlayId>,
        pos: Point,
    ) -> Option<OverlayHit> {
        hit_test_overlay(
            overlays,
            selected,
            &self.series,
            &self.viewport,
            self.plot,
            &self.price_scale,
            pos,
        )
    }

    fn build_with_axis(
        &self,
        overlays: &[Overlay],
        selected: Option<OverlayId>,
        theme: &Theme,
        price_axis: Rect,
        display: &DisplayOptions,
    ) -> (Scene, usize) {
        let mut builder = SceneBuilder::new();
        let context = OverlayRenderContext {
            price_axis,
            display,
        };
        let count = build_overlays_with_context(
            &mut builder,
            overlays,
            selected,
            &self.series,
            &self.viewport,
            self.plot,
            &self.price_scale,
            theme,
            Some(&context),
        );
        (builder.finish(), count)
    }

    fn snap(&self, pos: Point, options: &SnapOptions) -> Option<DataPoint> {
        snap_point(
            &self.series,
            &self.viewport,
            self.plot,
            &self.price_scale,
            pos,
            options,
        )
    }
}

fn overlay(id: u32, kind: OverlayKind, anchors: impl IntoIterator<Item = DataPoint>) -> Overlay {
    Overlay::new(OverlayId(id), kind, anchors).expect("valid overlay fixture")
}

fn arbitrary_anchors(count: usize) -> Vec<DataPoint> {
    (0..count)
        .map(|index| DataPoint {
            time_ms: 1_704_067_200_000.0 + index as f64 * 60_000.0 + 0.25,
            price: 100.0 + index as f64 * 5.0,
        })
        .collect()
}

fn valid_anchors(frame: &Frame, kind: OverlayKind) -> Vec<DataPoint> {
    if kind.is_freehand() {
        return vec![
            frame.point(8.0, 30.0),
            frame.point(10.0, 46.0),
            frame.point(12.0, 38.0),
            frame.point(15.0, 64.0),
            frame.point(18.0, 50.0),
        ];
    }
    match kind.anchor_count() {
        1 => vec![frame.point(12.0, 50.0)],
        2 => vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
        _ => vec![
            frame.point(10.0, 40.0),
            frame.point(20.0, 60.0),
            frame.point(15.0, 80.0),
        ],
    }
}

fn sample_overlays() -> Vec<Overlay> {
    let mut result = Vec::new();
    for (index, kind) in OverlayKind::ALL.into_iter().enumerate() {
        let anchor_count = if kind.is_freehand() {
            5
        } else {
            kind.anchor_count()
        };
        let anchors: Vec<DataPoint> = (0..anchor_count)
            .map(|anchor| DataPoint {
                time_ms: 1_704_067_200_000.0 + index as f64 * 60_000.0 + anchor as f64 * 1_234.5,
                price: 100.0 + index as f64 + anchor as f64 * 2.25,
            })
            .collect();
        let mut item = overlay(index as u32 + 1, kind, anchors);
        item.style = OverlayStyle {
            color: OverlayColor::Palette((index % 8) as u8),
            line_width: 1.5 + index as f64 * 0.25,
            line_style: if index % 2 == 0 {
                OverlayLineStyle::Solid
            } else {
                OverlayLineStyle::Dashed
            },
            fill: index % 2 == 0,
            show_labels: index % 3 != 0,
        };
        item.locked = index == 2;
        item.visible = index != 3;
        result.push(item);
    }
    result
}

fn assert_close(actual: f64, expected: f64, context: &str) {
    assert!(
        (actual - expected).abs() <= 1e-9,
        "{context}: actual {actual} expected {expected}"
    );
}

fn point_close(actual: Point, expected: Point) -> bool {
    (actual.x - expected.x).abs() <= 1e-9 && (actual.y - expected.y).abs() <= 1e-9
}

fn assert_point_close(actual: Point, expected: Point, context: &str) {
    assert!(
        point_close(actual, expected),
        "{context}: actual {actual:?} expected {expected:?}"
    );
}

#[derive(Clone, Copy, Debug)]
struct LinePrim {
    from: Point,
    to: Point,
    width: f64,
    color: Color,
    dash: Option<Dash>,
}

#[derive(Clone, Copy, Debug)]
struct QuadPrim {
    rect: Rect,
    color: Color,
    corner_radius: f64,
}

#[derive(Clone, Debug)]
struct TextPrim {
    pos: Point,
    text: String,
    size: f64,
    color: Color,
}

fn overlay_lines(scene: &Scene) -> Vec<LinePrim> {
    scene
        .prims
        .iter()
        .filter_map(|item| match &item.prim {
            Prim::Line {
                from,
                to,
                width,
                color,
                dash,
            } => Some(LinePrim {
                from: *from,
                to: *to,
                width: *width,
                color: *color,
                dash: *dash,
            }),
            _ => None,
        })
        .collect()
}

fn overlay_quads(scene: &Scene) -> Vec<QuadPrim> {
    scene
        .prims
        .iter()
        .filter_map(|item| match &item.prim {
            Prim::Quad {
                rect,
                color,
                corner_radius,
            } => Some(QuadPrim {
                rect: *rect,
                color: *color,
                corner_radius: *corner_radius,
            }),
            _ => None,
        })
        .collect()
}

fn overlay_texts(scene: &Scene) -> Vec<TextPrim> {
    scene
        .prims
        .iter()
        .filter_map(|item| match &item.prim {
            Prim::Text {
                pos,
                text,
                size,
                color,
                ..
            } => Some(TextPrim {
                pos: *pos,
                text: text.to_string(),
                size: *size,
                color: *color,
            }),
            _ => None,
        })
        .collect()
}

fn assert_overlay_layer(scene: &Scene, plot: Rect) {
    assert_eq!(
        scene.clips,
        vec![plot],
        "all overlay prims share the plot clip"
    );
    for item in &scene.prims {
        assert_eq!(item.layer, Layer::Overlay);
        assert_eq!(item.clip, Some(ClipId(0)));
    }
}

fn has_segment(lines: &[LinePrim], from: Point, to: Point) -> bool {
    lines.iter().any(|line| {
        (point_close(line.from, from) && point_close(line.to, to))
            || (point_close(line.from, to) && point_close(line.to, from))
    })
}

fn handle_quads(scene: &Scene) -> Vec<QuadPrim> {
    overlay_quads(scene)
        .into_iter()
        .filter(|quad| (quad.corner_radius - OVERLAY_HANDLE_RADIUS).abs() <= 1e-9)
        .collect()
}

// ---------------------------------------------------------------- model / validation / serde

#[test]
fn overlay_kinds_anchor_counts_discrete_flags_and_fib_levels_match_contract() {
    assert_eq!(
        OverlayKind::ALL,
        [
            OverlayKind::TrendLine,
            OverlayKind::Ray,
            OverlayKind::HorizontalLine,
            OverlayKind::VerticalLine,
            OverlayKind::Rect,
            OverlayKind::Fibonacci,
            OverlayKind::FibRetracement,
            OverlayKind::HorizontalRay,
            OverlayKind::HorizontalSegment,
            OverlayKind::VerticalRay,
            OverlayKind::VerticalSegment,
            OverlayKind::StraightLine,
            OverlayKind::PriceLine,
            OverlayKind::ParallelChannel,
            OverlayKind::ParallelStraightLine,
            OverlayKind::Brush,
            OverlayKind::SimpleAnnotation,
            OverlayKind::SimpleTag,
        ]
    );
    let expected = [
        (OverlayKind::TrendLine, 2, false),
        (OverlayKind::Ray, 2, false),
        (OverlayKind::HorizontalLine, 1, true),
        (OverlayKind::VerticalLine, 1, true),
        (OverlayKind::Rect, 2, false),
        (OverlayKind::Fibonacci, 2, false),
        (OverlayKind::FibRetracement, 2, false),
        (OverlayKind::HorizontalRay, 2, true),
        (OverlayKind::HorizontalSegment, 2, true),
        (OverlayKind::VerticalRay, 2, true),
        (OverlayKind::VerticalSegment, 2, true),
        (OverlayKind::StraightLine, 2, false),
        (OverlayKind::PriceLine, 1, true),
        (OverlayKind::ParallelChannel, 3, false),
        (OverlayKind::ParallelStraightLine, 3, false),
        (OverlayKind::Brush, 1, false),
        (OverlayKind::SimpleAnnotation, 1, false),
        (OverlayKind::SimpleTag, 1, false),
    ];
    for (kind, count, discrete) in expected {
        assert_eq!(kind.anchor_count(), count, "{kind:?}");
        assert_eq!(kind.is_discrete_time(), discrete, "{kind:?}");
        let options = SnapOptions::for_kind(kind);
        assert_eq!(options.bar_center, discrete);
        if kind.is_freehand() {
            assert!(!options.snap_ohlc);
            assert_eq!(options.price_step, None);
            assert!(kind.is_freehand());
        } else {
            assert!(options.snap_ohlc);
            assert_eq!(options.price_step, Some(1.0));
        }
        assert_eq!(options.tolerance_px, 8.0);
        assert_eq!(options.crosshair, None);
    }
    assert_eq!(
        FIBONACCI_EXTENSION_LEVELS,
        [0.0, 0.618, 1.0, 1.272, 1.618, 2.618]
    );
    assert_eq!(
        FIB_RETRACEMENT_LEVELS,
        [0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0]
    );
    assert_eq!(
        fib_levels(OverlayKind::Fibonacci),
        &FIBONACCI_EXTENSION_LEVELS[..]
    );
    assert_eq!(
        fib_levels(OverlayKind::FibRetracement),
        &FIB_RETRACEMENT_LEVELS[..]
    );
    for kind in [
        OverlayKind::TrendLine,
        OverlayKind::Ray,
        OverlayKind::HorizontalLine,
        OverlayKind::VerticalLine,
        OverlayKind::Rect,
        OverlayKind::ParallelChannel,
        OverlayKind::ParallelStraightLine,
    ] {
        assert!(fib_levels(kind).is_empty());
    }
}

#[test]
fn overlay_new_validates_anchor_count_and_finiteness_and_sets_defaults() {
    for (index, kind) in OverlayKind::ALL.into_iter().enumerate() {
        let expected = kind.anchor_count();
        let anchors = arbitrary_anchors(expected);
        let item = Overlay::new(OverlayId(index as u32 + 1), kind, anchors.clone())
            .expect("valid anchors for every tool");
        assert_eq!(item.id, OverlayId(index as u32 + 1));
        assert_eq!(item.kind, kind);
        assert_eq!(item.anchors.as_slice(), anchors.as_slice());
        assert_eq!(item.style, OverlayStyle::default());
        assert!(!item.locked);
        assert!(item.visible);
        assert_eq!(item.validate(), Ok(()));

        let too_few = arbitrary_anchors(expected - 1);
        let before = too_few.clone();
        let error = Overlay::new(OverlayId(99), kind, too_few.clone())
            .expect_err("too few anchors must be rejected");
        assert_eq!(
            error,
            OverlayError::WrongAnchorCount {
                kind,
                expected,
                got: expected - 1,
            },
            "{kind:?}"
        );
        assert_eq!(
            too_few, before,
            "failed construction must not mutate caller input"
        );

        if kind.is_freehand() {
            let two = arbitrary_anchors(2);
            assert!(Overlay::new(OverlayId(99), kind, two).is_ok());
            let due = arbitrary_anchors(klinegp_core::OVERLAY_BRUSH_MAX_ANCHORS + 1);
            assert_eq!(
                Overlay::new(OverlayId(99), kind, due).expect_err("over max anchors"),
                OverlayError::TooManyAnchors {
                    kind,
                    maximum: klinegp_core::OVERLAY_BRUSH_MAX_ANCHORS,
                    got: klinegp_core::OVERLAY_BRUSH_MAX_ANCHORS + 1,
                }
            );
        } else {
            let too_many = arbitrary_anchors(expected + 1);
            let error = Overlay::new(OverlayId(99), kind, too_many)
                .expect_err("too many anchors must be rejected");
            assert_eq!(
                error,
                OverlayError::WrongAnchorCount {
                    kind,
                    expected,
                    got: expected + 1,
                },
                "{kind:?}"
            );
        }
    }

    let mut timed = arbitrary_anchors(2);
    timed[0].time_ms = f64::NAN;
    assert_eq!(
        Overlay::new(OverlayId(3), OverlayKind::TrendLine, timed).expect_err("NaN time"),
        OverlayError::NonFiniteAnchor {
            index: 0,
            field: "time_ms",
        }
    );
    let mut priced = arbitrary_anchors(2);
    priced[1].price = f64::NEG_INFINITY;
    assert_eq!(
        Overlay::new(OverlayId(3), OverlayKind::TrendLine, priced).expect_err("infinite price"),
        OverlayError::NonFiniteAnchor {
            index: 1,
            field: "price",
        }
    );
    let mut single = arbitrary_anchors(1);
    single[0].price = f64::INFINITY;
    assert_eq!(
        Overlay::new(OverlayId(3), OverlayKind::HorizontalLine, single)
            .expect_err("infinite single anchor"),
        OverlayError::NonFiniteAnchor {
            index: 0,
            field: "price",
        }
    );

    // 结构体字段可直接修改；validate 必须重复检查，失败时不改对象。
    let mut invalid = overlay(5, OverlayKind::TrendLine, arbitrary_anchors(2));
    invalid.anchors[1].price = f64::NAN;
    assert_eq!(
        invalid.validate(),
        Err(OverlayError::NonFiniteAnchor {
            index: 1,
            field: "price",
        })
    );
    invalid.anchors[1].price = 10.0;
    invalid.anchors.pop();
    assert_eq!(
        invalid.validate(),
        Err(OverlayError::WrongAnchorCount {
            kind: OverlayKind::TrendLine,
            expected: 2,
            got: 1,
        })
    );
}

#[test]
fn overlay_style_default_bounds_and_invalid_values_are_rejected() {
    let default = OverlayStyle::default();
    assert_eq!(default.color, OverlayColor::Palette(0));
    assert_eq!(default.line_width, 1.5);
    assert_eq!(default.line_style, OverlayLineStyle::Solid);
    assert!(default.fill);
    assert!(default.show_labels);
    assert_eq!(default.validate(), Ok(()));

    for color_index in 0..8 {
        let style = OverlayStyle {
            color: OverlayColor::Palette(color_index),
            ..default
        };
        assert_eq!(style.validate(), Ok(()), "color index {color_index}");
    }
    for line_width in [0.5, 1.5, 8.0] {
        let style = OverlayStyle {
            line_width,
            ..default
        };
        assert_eq!(style.validate(), Ok(()), "line width {line_width}");
    }
    for line_style in [
        OverlayLineStyle::Solid,
        OverlayLineStyle::Dashed,
        OverlayLineStyle::Dotted,
    ] {
        for fill in [false, true] {
            for show_labels in [false, true] {
                let style = OverlayStyle {
                    line_style,
                    fill,
                    show_labels,
                    ..default
                };
                assert_eq!(style.validate(), Ok(()));
            }
        }
    }

    for color_index in [8, 42, u8::MAX] {
        let style = OverlayStyle {
            color: OverlayColor::Palette(color_index),
            ..default
        };
        assert_eq!(
            style.validate(),
            Err(OverlayError::InvalidColorIndex { color_index })
        );
    }
    for line_width in [0.0, 0.499, -1.0, 8.001, f64::INFINITY, f64::NEG_INFINITY] {
        let style = OverlayStyle {
            line_width,
            ..default
        };
        assert_eq!(
            style.validate(),
            Err(OverlayError::InvalidLineWidth { line_width })
        );
    }
    let style = OverlayStyle {
        line_width: f64::NAN,
        ..default
    };
    assert!(matches!(
        style.validate(),
        Err(OverlayError::InvalidLineWidth { line_width }) if line_width.is_nan()
    ));

    let mut item = overlay(1, OverlayKind::HorizontalLine, arbitrary_anchors(1));
    item.style.color = OverlayColor::Palette(8);
    assert_eq!(
        item.validate(),
        Err(OverlayError::InvalidColorIndex { color_index: 8 })
    );
    item.style = OverlayStyle {
        line_width: f64::NAN,
        ..default
    };
    assert!(matches!(
        item.validate(),
        Err(OverlayError::InvalidLineWidth { line_width }) if line_width.is_nan()
    ));
}

#[test]
fn overlay_validate_overlays_rejects_duplicates_and_next_id_handles_overflow() {
    let first = overlay(7, OverlayKind::HorizontalLine, arbitrary_anchors(1));
    let second = overlay(7, OverlayKind::VerticalLine, arbitrary_anchors(1));
    assert_eq!(
        validate_overlays(&[first.clone(), second]),
        Err(OverlayError::DuplicateId {
            index: 1,
            id: OverlayId(7),
        })
    );
    let mut invalid = first.clone();
    invalid.style.line_width = 9.0;
    assert_eq!(
        validate_overlays(&[invalid.clone()]),
        Err(OverlayError::InvalidLineWidth { line_width: 9.0 })
    );
    assert_eq!(validate_overlays(std::slice::from_ref(&first)), Ok(()));
    assert_eq!(validate_overlays(&[]), Ok(()));

    assert_eq!(next_overlay_id(&[]), Some(OverlayId(1)));
    assert_eq!(
        next_overlay_id(std::slice::from_ref(&first)),
        Some(OverlayId(8))
    );
    let zero = overlay(0, OverlayKind::HorizontalLine, arbitrary_anchors(1));
    assert_eq!(next_overlay_id(&[zero, first.clone()]), Some(OverlayId(8)));
    let maximum = overlay(u32::MAX, OverlayKind::HorizontalLine, arbitrary_anchors(1));
    assert_eq!(next_overlay_id(&[maximum]), None);
    assert_eq!(
        next_overlay_id(&[
            first,
            overlay(42, OverlayKind::HorizontalLine, arbitrary_anchors(1))
        ]),
        Some(OverlayId(43))
    );
}

#[test]
fn overlay_serde_roundtrip_is_lossless_and_has_only_data_coordinates() {
    let original = sample_overlays();
    let json = serde_json::to_string(&original).expect("serialize overlays");
    let decoded: Vec<Overlay> = serde_json::from_str(&json).expect("deserialize overlays");
    assert_eq!(decoded, original);
    let value: serde_json::Value = serde_json::from_str(&json).expect("json value");
    assert_eq!(value.as_array().map(Vec::len), Some(OverlayKind::ALL.len()));
    assert_eq!(value.as_array().map(Vec::len), Some(18));
    for kind in OverlayKind::ALL {
        let name = serde_json::to_value(kind).expect("kind name");
        assert!(
            name.is_string(),
            "kind serializes as a stable name: {kind:?}"
        );
        assert!(
            value
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item["kind"] == name)),
            "serialized sample includes {kind:?}"
        );
    }
    let first = &value[0];
    assert!(first.get("id").is_some());
    assert!(first.get("kind").is_some());
    assert!(first.get("style").is_some());
    assert!(first.get("locked").is_some());
    assert!(first.get("visible").is_some());
    assert!(first.get("screen").is_none());
    assert!(first.get("x").is_none());
    let anchor = &first["anchors"][0];
    assert!(anchor.get("time_ms").is_some());
    assert!(anchor.get("price").is_some());
    assert!(anchor.get("index").is_none());
    assert!(anchor.get("x").is_none());
    let one = &original[5];
    let one_json = serde_json::to_string(one).expect("serialize one");
    let one_decoded: Overlay = serde_json::from_str(&one_json).expect("deserialize one");
    assert_eq!(&one_decoded, one);
}

// ---------------------------------------------------------------- Series time mapping

#[test]
fn time_mapping_handles_empty_single_and_forming_only_series() {
    let empty = Series::new("EMPTY", Period::Min1);
    assert_eq!(empty.float_index_to_time(0.0), None);
    assert_eq!(empty.float_index_to_time(1.5), None);
    assert_eq!(empty.time_to_float_index(0.0), None);
    assert_eq!(empty.time_to_float_index(BASE_TS as f64), None);

    let ts = BASE_TS + 123_456;
    let single =
        Series::from_closed("ONE", Period::Min1, [raw_bar(ts, 100.0)]).expect("single bar series");
    for index in [-100.0, -0.5, 0.0, 0.5, 42.0] {
        assert_eq!(single.float_index_to_time(index), Some(ts as f64));
    }
    for time in [0.0, ts as f64 - 10_000.0, ts as f64, ts as f64 + 10_000.0] {
        assert_eq!(single.time_to_float_index(time), Some(0.0));
    }

    let mut forming_only = Series::new("FORMING", Period::Min1);
    let tick = Tick {
        ts,
        price: 100.0,
        volume_delta: 5.0,
    };
    assert_eq!(
        forming_only.apply_tick(tick),
        Ok(TickOutcome::StartedForming)
    );
    assert_eq!(forming_only.get(0).map(|bar| bar.ts), Some(ts));
    for index in [-1.0, 0.0, 0.25, 9.0] {
        assert_eq!(forming_only.float_index_to_time(index), Some(ts as f64));
    }
    for time in [ts as f64 - 1.0, ts as f64, ts as f64 + 1.0] {
        assert_eq!(forming_only.time_to_float_index(time), Some(0.0));
    }

    for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(empty.float_index_to_time(invalid), None);
        assert_eq!(empty.time_to_float_index(invalid), None);
        assert_eq!(single.float_index_to_time(invalid), None);
        assert_eq!(single.time_to_float_index(invalid), None);
        assert_eq!(forming_only.float_index_to_time(invalid), None);
        assert_eq!(forming_only.time_to_float_index(invalid), None);
    }
}

#[test]
fn time_mapping_uses_nonuniform_segments_extrapolates_and_is_invertible() {
    let t0 = BASE_TS;
    let t1 = BASE_TS + 1_000;
    let t2 = BASE_TS + 5_000;
    let t3 = BASE_TS + 6_500;
    let mut series = Series::from_closed(
        "NONUNIFORM",
        Period::Min1,
        [raw_bar(t0, 100.0), raw_bar(t1, 101.0), raw_bar(t2, 102.0)],
    )
    .expect("closed bars");
    assert_eq!(
        series.apply_tick(Tick {
            ts: t3,
            price: 103.0,
            volume_delta: 9.0,
        }),
        Ok(TickOutcome::StartedForming)
    );
    assert_eq!(series.len(), 4, "index space includes forming");

    let expected_times = [
        (-1.0, t0 as f64 - 1_000.0),
        (-0.5, t0 as f64 - 500.0),
        (0.0, t0 as f64),
        (0.5, t0 as f64 + 500.0),
        (1.0, t1 as f64),
        (1.25, t1 as f64 + 1_000.0),
        (2.0, t2 as f64),
        (2.5, t2 as f64 + 750.0),
        (3.0, t3 as f64),
        (4.0, t3 as f64 + 1_500.0),
    ];
    for (index, expected) in expected_times {
        let actual = series
            .float_index_to_time(index)
            .expect("finite mapped time");
        assert_close(actual, expected, &format!("index {index} -> time"));
    }

    let expected_indices = [
        (t0 as f64, 0.0),
        (t1 as f64, 1.0),
        (t2 as f64, 2.0),
        (t3 as f64, 3.0),
        (t0 as f64 - 500.0, -0.5),
        (t0 as f64 + 500.0, 0.5),
        (t1 as f64 + 2_500.0, 1.625),
        (t2 as f64 + 750.0, 2.5),
        (t3 as f64 + 1_500.0, 4.0),
    ];
    for (time, expected) in expected_indices {
        let actual = series
            .time_to_float_index(time)
            .expect("finite mapped index");
        assert_close(actual, expected, &format!("time {time} -> index"));
    }

    for index in [-1.25, -0.5, 0.0, 0.25, 0.75, 1.0, 1.5, 2.25, 3.0, 3.75] {
        let time = series.float_index_to_time(index).expect("forward mapping");
        let back = series.time_to_float_index(time).expect("inverse mapping");
        assert!(
            (back - index).abs() <= 1e-6,
            "inverse of {index} was {back}"
        );
    }
    for time in [
        t0 as f64 - 740.0,
        t0 as f64 + 123.4,
        t1 as f64 + 2_300.0,
        t2 as f64 + 999.0,
        t3 as f64 + 4_000.0,
    ] {
        let index = series.time_to_float_index(time).expect("time -> index");
        let back = series.float_index_to_time(index).expect("index -> time");
        assert!(
            (back - time).abs() <= 1e-3,
            "roundtrip time {time} became {back}"
        );
    }
    assert_eq!(series.float_index_to_time(f64::MAX), None);
}

#[test]
fn time_mapping_tracks_prepend_while_anchor_time_stays_constant() {
    let frame = Frame::new();
    let mut series = frame.series.clone();
    let anchor = frame.point(10.0, 40.0);
    let before_index = series
        .time_to_float_index(anchor.time_ms)
        .expect("anchor maps before prepend");
    assert_close(before_index, 10.0, "anchor initial index");
    let older: Vec<Bar> = (-3..0)
        .map(|index| raw_bar(BASE_TS + index * MINUTE, 50.0))
        .collect();
    assert_eq!(series.prepend_closed(older), Ok(3));
    assert_eq!(series.epoch(), 1);
    let after_index = series
        .time_to_float_index(anchor.time_ms)
        .expect("anchor maps after prepend");
    assert_close(
        after_index,
        before_index + 3.0,
        "prepend shifts derived index",
    );
    let mapped_time = series
        .float_index_to_time(after_index)
        .expect("shifted index maps back");
    assert!(
        (mapped_time - anchor.time_ms).abs() <= 1e-3,
        "anchor time must not change with prepend"
    );
}

// ---------------------------------------------------------------- snapping

#[test]
fn snap_ohlc_matches_all_four_bar_values_before_round_step() {
    let frame = Frame::new();
    let bar = frame.series.get(10).expect("bar 10");
    let x = frame.x(10.0);
    let options = SnapOptions::for_kind(OverlayKind::TrendLine);
    assert!(options.snap_ohlc);
    assert_eq!(options.price_step, Some(1.0));
    assert!(!options.bar_center);

    for candidate in [bar.open, bar.high, bar.low, bar.close] {
        let result = frame
            .snap(
                Point {
                    x,
                    y: frame.y(candidate),
                },
                &options,
            )
            .expect("OHLC snap");
        assert_close(result.price, candidate, "OHLC candidate");
        assert!(
            (result.time_ms - bar.ts as f64).abs() <= 1e-6,
            "continuous time at a bar center is its timestamp"
        );
    }
    // open=39.5 is half-way between integer prices: OHLC must win over rounding to 40.
    let at_open = frame
        .snap(
            Point {
                x,
                y: frame.y(bar.open),
            },
            &options,
        )
        .expect("open snap");
    assert_close(at_open.price, bar.open, "OHLC before step");
    let mut step_only = options;
    step_only.snap_ohlc = false;
    let rounded = frame
        .snap(
            Point {
                x,
                y: frame.y(bar.open),
            },
            &step_only,
        )
        .expect("step snap");
    assert_close(rounded.price, 40.0, "round step fallback");
}

#[test]
fn snap_priority_crosshair_then_ohlc_then_custom_step_then_raw_price() {
    let frame = Frame::new();
    let mut options = SnapOptions::for_kind(OverlayKind::TrendLine);
    let bar = frame.series.get(10).expect("bar 10");
    let x = frame.x(10.0);
    let crosshair = frame.point(10.2, 45.0);
    options.crosshair = Some(crosshair);
    let pos = Point {
        x,
        y: frame.y(bar.high),
    }; // within 8px of both high and crosshair
    assert_eq!(frame.snap(pos, &options), Some(crosshair));
    // beyond the 8px crosshair tolerance, OHLC takes over.
    let far_from_crosshair = Point { x, y: 118.5 };
    let result = frame
        .snap(far_from_crosshair, &options)
        .expect("OHLC fallback after crosshair miss");
    assert_close(result.price, bar.high, "OHLC after crosshair miss");

    // Invalid crosshair coordinates are ignored and never poison snapping.
    options.crosshair = Some(DataPoint {
        time_ms: f64::NAN,
        price: 45.0,
    });
    let result = frame
        .snap(pos, &options)
        .expect("invalid crosshair falls back to OHLC");
    assert_close(result.price, bar.high, "invalid crosshair ignored");

    // custom step beats raw price only when inside tolerance; raw price otherwise.
    let raw_pos = Point {
        x,
        y: frame.y(34.4),
    };
    let custom = SnapOptions {
        snap_ohlc: true,
        price_step: Some(0.25),
        bar_center: false,
        crosshair: None,
        tolerance_px: 8.0,
    };
    let snapped = frame.snap(raw_pos, &custom).expect("custom step snap");
    assert_close(snapped.price, 34.5, "custom 0.25 step");
    let integer = SnapOptions {
        price_step: Some(1.0),
        ..custom
    };
    let snapped = frame.snap(raw_pos, &integer).expect("integer step snap");
    assert_close(snapped.price, 34.0, "integer step");
    let raw_options = SnapOptions {
        snap_ohlc: false,
        price_step: None,
        ..custom
    };
    let raw = frame.snap(raw_pos, &raw_options).expect("raw price");
    assert_close(raw.price, 34.4, "raw y_to_price");
    assert!(
        (raw.time_ms - frame.point(10.0, 0.0).time_ms).abs() <= 1e-6,
        "continuous time at bar center"
    );
}

#[test]
fn snap_time_is_continuous_or_nearest_bar_center_by_kind() {
    let frame = Frame::new();
    let pos = Point {
        x: frame.x(10.6),
        y: frame.y(80.0),
    };
    let mut continuous = SnapOptions::for_kind(OverlayKind::TrendLine);
    continuous.snap_ohlc = false;
    continuous.price_step = None;
    assert!(!continuous.bar_center);
    let result = frame.snap(pos, &continuous).expect("continuous snap");
    let expected_time = frame
        .series
        .float_index_to_time(10.6)
        .expect("continuous mapping");
    assert!(
        (result.time_ms - expected_time).abs() <= 1e-6,
        "continuous time must follow fractional index"
    );
    assert_close(result.price, 80.0, "raw price at continuous time");

    let mut discrete = SnapOptions::for_kind(OverlayKind::VerticalLine);
    discrete.snap_ohlc = false;
    discrete.price_step = None;
    assert!(discrete.bar_center);
    let result = frame.snap(pos, &discrete).expect("discrete snap");
    let nearest = frame.series.get(11).expect("bar 11");
    assert_eq!(result.time_ms, nearest.ts as f64);
    assert!(
        (result.time_ms - frame.series.get(10).expect("bar 10").ts as f64).abs() > 1.0,
        "discrete time chose the nearest bar center, not a fractional index"
    );

    // 最近 bar 超出首尾时夹到 [0, len-1]。
    let left = frame
        .snap(
            Point {
                x: 0.0,
                y: frame.y(80.0),
            },
            &discrete,
        )
        .expect("leftmost snap");
    assert_eq!(left.time_ms, frame.series.get(0).expect("bar 0").ts as f64);
    let right = frame
        .snap(
            Point {
                x: 400.0,
                y: frame.y(80.0),
            },
            &discrete,
        )
        .expect("rightmost snap");
    assert_eq!(
        right.time_ms,
        frame.series.get(29).expect("bar 29").ts as f64
    );
}

#[test]
fn snap_step_tolerance_boundary_and_invalid_inputs() {
    let frame = Frame::new();
    let x = frame.x(10.0);
    let tight = SnapOptions {
        snap_ohlc: false,
        price_step: Some(1.0),
        bar_center: false,
        crosshair: None,
        tolerance_px: 0.5,
    };
    let at_boundary = frame
        .snap(
            Point {
                x,
                y: frame.y(1.75),
            },
            &tight,
        )
        .expect("boundary snap");
    assert_close(at_boundary.price, 2.0, "distance == tolerance snaps");
    let beyond = frame
        .snap(Point { x, y: frame.y(1.7) }, &tight)
        .expect("beyond tolerance");
    assert_close(beyond.price, 1.7, "distance > tolerance leaves raw price");

    let default = SnapOptions::default();
    let pos = Point { x: 200.0, y: 100.0 };
    let empty = Series::new("EMPTY", Period::Min1);
    assert_eq!(
        snap_point(
            &empty,
            &frame.viewport,
            frame.plot,
            &frame.price_scale,
            pos,
            &default,
        ),
        None
    );
    assert_eq!(
        frame.snap(
            Point {
                x: f64::NAN,
                y: 100.0
            },
            &default
        ),
        None
    );
    assert_eq!(
        frame.snap(
            Point {
                x: 200.0,
                y: f64::INFINITY
            },
            &default
        ),
        None
    );
    let degenerate = Rect::new(0.0, 0.0, 0.0, 200.0);
    assert_eq!(
        snap_point(
            &frame.series,
            &frame.viewport,
            degenerate,
            &frame.price_scale,
            pos,
            &default,
        ),
        None
    );
    let invalid_scale = PriceScale {
        min: 100.0,
        max: 0.0,
        ..frame.price_scale
    };
    assert_eq!(
        snap_point(
            &frame.series,
            &frame.viewport,
            frame.plot,
            &invalid_scale,
            pos,
            &default,
        ),
        None
    );
    let invalid_viewport = Viewport {
        bar_width: 0.0,
        ..frame.viewport
    };
    assert_eq!(
        snap_point(
            &frame.series,
            &invalid_viewport,
            frame.plot,
            &frame.price_scale,
            pos,
            &default,
        ),
        None
    );
    let mut loose = default;
    loose.tolerance_px = f64::NAN;
    assert!(
        frame.snap(pos, &loose).is_some(),
        "invalid tolerance falls back to 8px"
    );
}

// ---------------------------------------------------------------- scene projection / clipping / theme

#[test]
fn every_overlay_kind_projects_to_overlay_layer_with_shared_clip() {
    let frame = Frame::new();
    let theme = Theme::dark();
    for kind in OverlayKind::ALL {
        let item = overlay(1, kind, valid_anchors(&frame, kind));
        let (scene, count) = frame.build(std::slice::from_ref(&item), None, &theme);
        assert!(count > 0, "{kind:?} must push primitives");
        assert_eq!(scene.prims.len(), count, "{kind:?} count");
        assert_overlay_layer(&scene, frame.plot);
    }
}

#[test]
fn trend_line_projects_clips_and_applies_style() {
    let frame = Frame::new();
    let theme = Theme::dark();
    let mut item = overlay(
        1,
        OverlayKind::TrendLine,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
    );
    item.style = OverlayStyle {
        color: OverlayColor::Palette(3),
        line_width: 2.5,
        line_style: OverlayLineStyle::Dashed,
        fill: true,
        show_labels: true,
    };
    let (scene, count) = frame.build(std::slice::from_ref(&item), None, &theme);
    assert_eq!(count, 1);
    assert_eq!(scene.prims.len(), 1);
    assert_overlay_layer(&scene, frame.plot);
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    let line = lines[0];
    assert_point_close(
        line.from,
        frame.screen(frame.point(10.0, 40.0)),
        "trend from",
    );
    assert_point_close(line.to, frame.screen(frame.point(20.0, 60.0)), "trend to");
    assert_close(line.width, 2.5, "trend width");
    assert_eq!(line.color, theme.series_palette[3]);
    assert_eq!(line.dash, Some(Dash { on: 6.0, off: 4.0 }));

    let clipped = overlay(
        2,
        OverlayKind::TrendLine,
        vec![frame.point(-15.0, 50.0), frame.point(35.0, 50.0)],
    );
    let (scene, count) = frame.build(&[clipped], None, &theme);
    assert_eq!(count, 1);
    assert_overlay_layer(&scene, frame.plot);
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    assert_point_close(
        lines[0].from,
        Point {
            x: frame.plot.left(),
            y: 100.0,
        },
        "clipped trend from",
    );
    assert_point_close(
        lines[0].to,
        Point {
            x: frame.plot.right(),
            y: 100.0,
        },
        "clipped trend to",
    );

    let outside = overlay(
        3,
        OverlayKind::TrendLine,
        vec![frame.point(-20.0, 50.0), frame.point(-15.0, 50.0)],
    );
    let (scene, count) = frame.build(&[outside], None, &theme);
    assert_eq!(count, 0, "completely clipped trend pushes nothing");
    assert!(scene.prims.is_empty());
}

#[test]
fn ray_extends_through_anchor1_and_is_clipped_to_plot() {
    let frame = Frame::new();
    let theme = Theme::dark();
    let mut inside = overlay(
        1,
        OverlayKind::Ray,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 40.0)],
    );
    inside.style.line_style = OverlayLineStyle::Dashed;
    let (scene, count) = frame.build(&[inside], None, &theme);
    assert_eq!(count, 1);
    assert_overlay_layer(&scene, frame.plot);
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    assert_point_close(lines[0].from, Point { x: 200.0, y: 120.0 }, "ray start");
    assert_point_close(lines[0].to, Point { x: 400.0, y: 120.0 }, "ray clipped end");
    assert_eq!(lines[0].dash, Some(Dash { on: 6.0, off: 4.0 }));

    let entering = overlay(
        2,
        OverlayKind::Ray,
        vec![frame.point(-15.0, 50.0), frame.point(-10.0, 50.0)],
    );
    let (scene, count) = frame.build(&[entering], None, &theme);
    assert_eq!(count, 1);
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    assert_point_close(
        lines[0].from,
        Point { x: 0.0, y: 100.0 },
        "entering ray from",
    );
    assert_point_close(lines[0].to, Point { x: 400.0, y: 100.0 }, "entering ray to");
}

#[test]
fn horizontal_and_vertical_lines_span_plot_and_skip_offscale_anchors() {
    let frame = Frame::new();
    let theme = Theme::dark();
    let horizontal = overlay(
        1,
        OverlayKind::HorizontalLine,
        vec![frame.point(10.0, 25.0)],
    );
    let (scene, count) = frame.build(&[horizontal], None, &theme);
    assert_eq!(count, 1);
    assert_overlay_layer(&scene, frame.plot);
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    assert_point_close(lines[0].from, Point { x: 0.0, y: 150.0 }, "horizontal from");
    assert_point_close(lines[0].to, Point { x: 400.0, y: 150.0 }, "horizontal to");
    assert_eq!(lines[0].width, 1.5);
    assert_eq!(lines[0].color, theme.series_palette[0]);
    assert_eq!(lines[0].dash, None);

    let vertical = overlay(2, OverlayKind::VerticalLine, vec![frame.point(12.0, 77.0)]);
    let (scene, count) = frame.build(&[vertical], None, &theme);
    assert_eq!(count, 1);
    assert_overlay_layer(&scene, frame.plot);
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    assert_point_close(lines[0].from, Point { x: 220.0, y: 0.0 }, "vertical from");
    assert_point_close(lines[0].to, Point { x: 220.0, y: 200.0 }, "vertical to");

    let horizontal_off = overlay(
        3,
        OverlayKind::HorizontalLine,
        vec![frame.point(10.0, 150.0)],
    );
    let (scene, count) = frame.build(&[horizontal_off], None, &theme);
    assert_eq!(count, 0);
    assert!(scene.prims.is_empty());
    let vertical_off = overlay(4, OverlayKind::VerticalLine, vec![frame.point(100.0, 50.0)]);
    let (scene, count) = frame.build(&[vertical_off], None, &theme);
    assert_eq!(count, 0);
    assert!(scene.prims.is_empty());
}

#[test]
fn rect_draws_fill_border_and_clips_edges_to_plot() {
    let frame = Frame::new();
    let theme = Theme::dark();
    let mut item = overlay(
        1,
        OverlayKind::Rect,
        vec![frame.point(10.0, 60.0), frame.point(20.0, 40.0)],
    );
    item.style = OverlayStyle {
        color: OverlayColor::Palette(5),
        line_width: 3.0,
        line_style: OverlayLineStyle::Solid,
        fill: true,
        show_labels: true,
    };
    let (scene, count) = frame.build(std::slice::from_ref(&item), None, &theme);
    assert_eq!(count, 5);
    assert_eq!(scene.prims.len(), 5);
    assert_overlay_layer(&scene, frame.plot);
    let quads = overlay_quads(&scene);
    assert_eq!(quads.len(), 1);
    let quad = quads[0];
    assert_close(quad.rect.x, 200.0, "rect x");
    assert_close(quad.rect.y, 80.0, "rect y");
    assert_close(quad.rect.width, 100.0, "rect width");
    assert_close(quad.rect.height, 40.0, "rect height");
    assert_eq!(
        quad.color,
        Color {
            a: OVERLAY_FILL_ALPHA,
            ..theme.series_palette[5]
        }
    );
    assert_close(quad.corner_radius, 0.0, "rect fill has no rounded corners");

    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 4);
    for line in &lines {
        assert_eq!(line.width, 3.0);
        assert_eq!(line.color, theme.series_palette[5]);
        assert_eq!(line.dash, None);
        assert!(!point_close(line.from, line.to));
    }
    assert!(has_segment(
        &lines,
        Point { x: 200.0, y: 80.0 },
        Point { x: 300.0, y: 80.0 }
    ));
    assert!(has_segment(
        &lines,
        Point { x: 300.0, y: 80.0 },
        Point { x: 300.0, y: 120.0 }
    ));
    assert!(has_segment(
        &lines,
        Point { x: 300.0, y: 120.0 },
        Point { x: 200.0, y: 120.0 }
    ));
    assert!(has_segment(
        &lines,
        Point { x: 200.0, y: 120.0 },
        Point { x: 200.0, y: 80.0 }
    ));

    let mut outline = item.clone();
    outline.style.fill = false;
    let (scene, count) = frame.build(&[outline], None, &theme);
    assert_eq!(count, 4);
    assert!(overlay_quads(&scene).is_empty());
    assert_eq!(overlay_lines(&scene).len(), 4);

    let clipped = overlay(
        2,
        OverlayKind::Rect,
        vec![frame.point(40.0, 100.0), frame.point(-10.0, 0.0)],
    );
    let (scene, count) = frame.build(&[clipped], None, &theme);
    assert_eq!(count, 4, "one clipped fill plus three visible edges");
    assert_overlay_layer(&scene, frame.plot);
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 3);
    assert!(has_segment(
        &lines,
        Point { x: 0.0, y: 0.0 },
        Point { x: 400.0, y: 0.0 }
    ));
    assert!(has_segment(
        &lines,
        Point { x: 0.0, y: 200.0 },
        Point { x: 400.0, y: 200.0 }
    ));
    assert!(has_segment(
        &lines,
        Point { x: 0.0, y: 0.0 },
        Point { x: 0.0, y: 200.0 }
    ));
    for line in &lines {
        assert!(line.from.x >= frame.plot.left() && line.from.x <= frame.plot.right());
        assert!(line.from.y >= frame.plot.top() && line.from.y <= frame.plot.bottom());
        assert!(line.to.x >= frame.plot.left() && line.to.x <= frame.plot.right());
        assert!(line.to.y >= frame.plot.top() && line.to.y <= frame.plot.bottom());
    }
    assert_eq!(overlay_quads(&scene).len(), 1);
}

fn check_fibonacci_tool(
    frame: &Frame,
    theme: &Theme,
    kind: OverlayKind,
    first_price: f64,
    second_price: f64,
    levels: &[f64],
    labels: &[&str],
) {
    let mut item = overlay(
        1,
        kind,
        vec![
            frame.point(10.0, first_price),
            frame.point(20.0, second_price),
        ],
    );
    item.style.color = OverlayColor::Palette(2);
    let (scene, count) = frame.build(std::slice::from_ref(&item), None, theme);
    assert_eq!(
        count,
        levels.len() * 2 + 1,
        "{kind:?} line+label+fill count"
    );
    assert_eq!(scene.prims.len(), count);
    assert_overlay_layer(&scene, frame.plot);

    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), levels.len(), "{kind:?} lines");
    for (line, &level) in lines.iter().zip(levels) {
        let price = first_price + level * (second_price - first_price);
        assert_point_close(
            line.from,
            Point {
                x: 200.0,
                y: frame.y(price),
            },
            "fib level line from",
        );
        assert_point_close(
            line.to,
            Point {
                x: 300.0,
                y: frame.y(price),
            },
            "fib level line to",
        );
        assert_close(line.width, 1.5, "fib line width");
        assert_eq!(line.color, theme.series_palette[2]);
        assert_eq!(line.dash, None);
    }

    let quads = overlay_quads(&scene);
    assert_eq!(quads.len(), 1, "{kind:?} fill band");
    let ys: Vec<f64> = levels
        .iter()
        .map(|level| frame.y(first_price + level * (second_price - first_price)))
        .collect();
    let top = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let bottom = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let quad = quads[0];
    assert_close(quad.rect.x, 200.0, "fib band x");
    assert_close(quad.rect.width, 100.0, "fib band width");
    assert_close(quad.rect.y, top, "fib band top");
    assert_close(quad.rect.height, bottom - top, "fib band height");
    assert_eq!(
        quad.color,
        Color {
            a: OVERLAY_FILL_ALPHA,
            ..theme.series_palette[2]
        }
    );

    let texts = overlay_texts(&scene);
    assert_eq!(texts.len(), labels.len(), "{kind:?} labels");
    for ((text, &label), &level) in texts.iter().zip(labels).zip(levels) {
        let price = first_price + level * (second_price - first_price);
        assert_eq!(text.text, label);
        assert_close(text.pos.x, 296.0, "fib label x");
        assert_close(text.pos.y, frame.y(price), "fib label y");
        assert_close(text.size, OVERLAY_LABEL_FONT_SIZE, "fib label font size");
        assert_eq!(text.color, theme.series_palette[2]);
    }

    let mut no_labels = item.clone();
    no_labels.style.show_labels = false;
    let (scene, count) = frame.build(&[no_labels], None, theme);
    assert_eq!(count, levels.len() + 1);
    assert!(overlay_texts(&scene).is_empty());
    assert_eq!(overlay_lines(&scene).len(), levels.len());

    let mut no_fill = item;
    no_fill.style.fill = false;
    let (scene, count) = frame.build(&[no_fill], None, theme);
    assert_eq!(count, levels.len() * 2);
    assert!(overlay_quads(&scene).is_empty());
    assert_eq!(overlay_texts(&scene).len(), labels.len());
}

#[test]
fn fibonacci_and_retracement_levels_labels_and_fill() {
    let frame = Frame::new();
    let theme = Theme::dark();
    check_fibonacci_tool(
        &frame,
        &theme,
        OverlayKind::Fibonacci,
        70.0,
        80.0,
        &FIBONACCI_EXTENSION_LEVELS,
        &["0%", "61.8%", "100%", "127.2%", "161.8%", "261.8%"],
    );
    check_fibonacci_tool(
        &frame,
        &theme,
        OverlayKind::FibRetracement,
        80.0,
        20.0,
        &FIB_RETRACEMENT_LEVELS,
        &["0%", "23.6%", "38.2%", "50%", "61.8%", "78.6%", "100%"],
    );
}

#[test]
fn theme_switch_recolors_same_geometry_without_global_state() {
    let frame = Frame::new();
    let mut item = overlay(
        1,
        OverlayKind::Rect,
        vec![frame.point(10.0, 60.0), frame.point(20.0, 40.0)],
    );
    item.style.color = OverlayColor::Palette(4);
    let dark = Theme::dark();
    let light = Theme::light();
    let (dark_scene, dark_count) = frame.build(std::slice::from_ref(&item), None, &dark);
    let (light_scene, light_count) = frame.build(std::slice::from_ref(&item), None, &light);
    let (again, again_count) = frame.build(std::slice::from_ref(&item), None, &dark);
    assert_eq!(dark_count, light_count);
    assert_eq!(dark_count, again_count);
    assert_eq!(
        dark_scene, again,
        "theme build is deterministic and global-state free"
    );
    let dark_lines = overlay_lines(&dark_scene);
    let light_lines = overlay_lines(&light_scene);
    assert_eq!(dark_lines.len(), light_lines.len());
    for (dark_line, light_line) in dark_lines.iter().zip(&light_lines) {
        assert_point_close(dark_line.from, light_line.from, "theme keeps geometry");
        assert_point_close(dark_line.to, light_line.to, "theme keeps geometry");
        assert_eq!(dark_line.color, dark.series_palette[4]);
        assert_eq!(light_line.color, light.series_palette[4]);
        assert_ne!(dark_line.color, light_line.color);
    }
    let dark_quad = overlay_quads(&dark_scene)[0];
    let light_quad = overlay_quads(&light_scene)[0];
    assert_eq!(dark_quad.rect, light_quad.rect);
    assert_eq!(
        dark_quad.color,
        Color {
            a: OVERLAY_FILL_ALPHA,
            ..dark.series_palette[4]
        }
    );
    assert_eq!(
        light_quad.color,
        Color {
            a: OVERLAY_FILL_ALPHA,
            ..light.series_palette[4]
        }
    );
}

#[test]
fn selected_handles_draw_for_all_kinds_and_locked_uses_secondary_color() {
    let frame = Frame::new();
    let theme = Theme::dark();
    for kind in OverlayKind::ALL {
        let item = overlay(1, kind, valid_anchors(&frame, kind));
        let expected_handles = if kind.is_freehand() {
            0
        } else {
            kind.anchor_count()
        };
        let (selected_scene, selected_count) =
            frame.build(std::slice::from_ref(&item), Some(item.id), &theme);
        let handles = handle_quads(&selected_scene);
        assert_eq!(handles.len(), expected_handles, "{kind:?} handle count");
        let expected_points = overlay_screen_points(
            &frame.series,
            &frame.viewport,
            frame.plot,
            &frame.price_scale,
            &item,
        )
        .expect("valid anchors project to handle points");
        for (handle, point) in handles.iter().zip(expected_points.iter()) {
            assert_close(
                handle.rect.x + handle.rect.width / 2.0,
                point.x,
                "handle center x",
            );
            assert_close(
                handle.rect.y + handle.rect.height / 2.0,
                point.y,
                "handle center y",
            );
            assert_close(
                handle.rect.width,
                OVERLAY_HANDLE_RADIUS * 2.0,
                "handle diameter",
            );
            assert_close(
                handle.rect.height,
                OVERLAY_HANDLE_RADIUS * 2.0,
                "handle diameter",
            );
            assert_close(handle.corner_radius, OVERLAY_HANDLE_RADIUS, "handle radius");
            assert_eq!(handle.color, theme.series_palette[0]);
        }

        let (plain_scene, plain_count) = frame.build(std::slice::from_ref(&item), None, &theme);
        assert_eq!(
            selected_count,
            plain_count + expected_handles,
            "{kind:?} selection adds only handles"
        );
        assert!(handle_quads(&plain_scene).is_empty());

        let mut locked = item.clone();
        locked.locked = true;
        let (locked_scene, locked_count) = frame.build(&[locked], Some(item.id), &theme);
        assert_eq!(
            locked_count, selected_count,
            "{kind:?} locking leaves the handle set unchanged"
        );
        let locked_handles = handle_quads(&locked_scene);
        assert_eq!(locked_handles.len(), expected_handles);
        for handle in &locked_handles {
            assert_eq!(
                handle.color, theme.axis_text,
                "{kind:?} locked handle must use secondary color"
            );
        }
    }
}

#[test]
fn scene_highlights_multi_selection_without_handles() {
    let frame = Frame::new();
    let theme = Theme::dark();
    let a = overlay(
        1,
        OverlayKind::TrendLine,
        valid_anchors(&frame, OverlayKind::TrendLine),
    );
    let b = overlay(
        2,
        OverlayKind::HorizontalLine,
        valid_anchors(&frame, OverlayKind::HorizontalLine),
    );
    let c = overlay(
        3,
        OverlayKind::Rect,
        valid_anchors(&frame, OverlayKind::Rect),
    );
    let overlays = [a.clone(), b.clone(), c.clone()];
    let (plain_scene, plain_count) = frame.build(&overlays, None, &theme);
    assert!(handle_quads(&plain_scene).is_empty());

    let (single_scene, single_count) =
        frame.build_with_selection(&overlays, Some(a.id), &[a.id], &theme);
    assert_eq!(handle_quads(&single_scene).len(), a.kind.anchor_count());
    assert_eq!(handle_quads(&single_scene).len(), 2);
    assert_eq!(
        single_count,
        plain_count + 2,
        "single selection adds only handles"
    );

    let (multi_scene, multi_count) =
        frame.build_with_selection(&overlays, Some(a.id), &[a.id, b.id], &theme);
    assert!(
        handle_quads(&multi_scene).is_empty(),
        "multi selection never draws per-point handles"
    );
    assert_eq!(
        multi_count - plain_count,
        8,
        "two selected overlays add four frame lines each"
    );
    assert_eq!(
        handle_quads(
            &frame
                .build_with_selection(&overlays, Some(c.id), &[a.id, b.id], &theme)
                .0
        )
        .len(),
        0
    );

    // 单选列表但 primary 缺失：按契约既不显示手柄，也不绘制多选边框。
    let (no_primary_scene, no_primary_count) =
        frame.build_with_selection(&overlays, None, &[a.id], &theme);
    assert!(handle_quads(&no_primary_scene).is_empty());
    assert_eq!(no_primary_count, plain_count);

    // 隐藏的对象即使出现在选择列表中也不绘制高亮。
    let mut hidden = overlays.clone();
    hidden[1].visible = false;
    let (hidden_scene, hidden_count) =
        frame.build_with_selection(&hidden, Some(a.id), &[a.id, b.id], &theme);
    assert!(handle_quads(&hidden_scene).is_empty());
    let (_, hidden_plain_count) = frame.build(&hidden, None, &theme);
    assert_eq!(hidden_count, hidden_plain_count + 4);
}

#[test]
fn scene_skips_hidden_invalid_and_nonfinite_overlays() {
    let frame = Frame::new();
    let theme = Theme::dark();
    let good = overlay(
        2,
        OverlayKind::HorizontalLine,
        vec![frame.point(10.0, 50.0)],
    );
    let mut hidden = overlay(
        1,
        OverlayKind::HorizontalLine,
        vec![frame.point(10.0, 50.0)],
    );
    hidden.visible = false;

    let (scene, count) = frame.build(std::slice::from_ref(&hidden), Some(hidden.id), &theme);
    assert_eq!(count, 0);
    assert!(scene.prims.is_empty());
    assert!(
        scene.clips.is_empty(),
        "no visible renderable overlay registers no clip"
    );

    let (scene, count) = frame.build(&[good.clone(), hidden.clone()], Some(hidden.id), &theme);
    assert_eq!(count, 1, "hidden topmost overlay must not block or draw");
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    assert_close(lines[0].from.y, 100.0, "visible sibling is drawn");

    let mut bad = overlay(
        3,
        OverlayKind::TrendLine,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
    );
    bad.anchors[0].price = f64::NAN;
    let (scene, count) = frame.build(&[bad.clone(), good.clone()], None, &theme);
    assert_eq!(count, 1, "non-finite anchor overlay is skipped");
    assert_eq!(overlay_lines(&scene).len(), 1);

    let mut wrong_count = overlay(
        4,
        OverlayKind::TrendLine,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
    );
    wrong_count.anchors.remove(1);
    let mut bad_style = good.clone();
    bad_style.id = OverlayId(5);
    bad_style.style.line_width = f64::NAN;
    let (scene, count) = frame.build(&[bad, wrong_count, bad_style, good], None, &theme);
    assert_eq!(
        count, 1,
        "wrong-anchor-count and invalid-style overlays skipped"
    );
    assert_eq!(overlay_lines(&scene).len(), 1);

    let mut builder = SceneBuilder::new();
    let invalid_plot = Rect::new(0.0, 0.0, 0.0, 100.0);
    let invalid_count = build_overlays(
        &mut builder,
        &[],
        None,
        &frame.series,
        &frame.viewport,
        invalid_plot,
        &frame.price_scale,
        &theme,
    );
    assert_eq!(invalid_count, 0);
    let invalid_scene = builder.finish();
    assert!(invalid_scene.prims.is_empty());
    assert!(invalid_scene.clips.is_empty());
}

// ---------------------------------------------------------------- hit testing

#[test]
fn hit_body_shapes_cover_all_tools_and_tolerances() {
    let frame = Frame::new();
    let body = |item: &Overlay, pos: Point| frame.hit(std::slice::from_ref(item), None, pos);

    let trend = overlay(
        1,
        OverlayKind::TrendLine,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
    );
    assert_eq!(
        body(&trend, Point { x: 250.0, y: 100.0 }),
        Some(OverlayHit {
            id: OverlayId(1),
            part: OverlayPart::Body,
        })
    );
    assert_eq!(body(&trend, Point { x: 260.0, y: 106.0 }), None);
    assert_eq!(
        body(&trend, Point { x: 350.0, y: 60.0 }),
        None,
        "trend does not extend beyond its endpoints like a ray"
    );

    let ray = overlay(
        2,
        OverlayKind::Ray,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 40.0)],
    );
    assert_eq!(
        body(&ray, Point { x: 350.0, y: 120.0 }),
        Some(OverlayHit {
            id: OverlayId(2),
            part: OverlayPart::Body,
        })
    );
    assert_eq!(body(&ray, Point { x: 150.0, y: 120.0 }), None);

    let horizontal = overlay(
        3,
        OverlayKind::HorizontalLine,
        vec![frame.point(10.0, 50.0)],
    );
    assert_eq!(
        body(&horizontal, Point { x: 350.0, y: 100.0 }),
        Some(OverlayHit {
            id: OverlayId(3),
            part: OverlayPart::Body,
        })
    );
    let vertical = overlay(4, OverlayKind::VerticalLine, vec![frame.point(12.0, 50.0)]);
    assert_eq!(
        body(&vertical, Point { x: 220.0, y: 30.0 }),
        Some(OverlayHit {
            id: OverlayId(4),
            part: OverlayPart::Body,
        })
    );

    let rect = overlay(
        5,
        OverlayKind::Rect,
        vec![frame.point(10.0, 60.0), frame.point(20.0, 40.0)],
    );
    assert_eq!(
        body(&rect, Point { x: 250.0, y: 100.0 }),
        Some(OverlayHit {
            id: OverlayId(5),
            part: OverlayPart::Body,
        }),
        "rect interior is hit"
    );
    assert_eq!(
        body(&rect, Point { x: 195.0, y: 100.0 }),
        Some(OverlayHit {
            id: OverlayId(5),
            part: OverlayPart::Body,
        }),
        "rect edge within 6px is hit"
    );
    assert_eq!(body(&rect, Point { x: 193.0, y: 100.0 }), None);

    let extension = overlay(
        6,
        OverlayKind::Fibonacci,
        vec![frame.point(10.0, 60.0), frame.point(20.0, 80.0)],
    );
    assert_eq!(
        body(&extension, Point { x: 250.0, y: 60.0 }),
        Some(OverlayHit {
            id: OverlayId(6),
            part: OverlayPart::Body,
        }),
        "fibonacci band interior is hit"
    );
    let level_y = frame.y(60.0 + 0.618 * 20.0);
    assert_eq!(
        body(
            &extension,
            Point {
                x: 260.0,
                y: level_y
            }
        ),
        Some(OverlayHit {
            id: OverlayId(6),
            part: OverlayPart::Body,
        }),
        "fibonacci horizontal level is hit"
    );
    assert_eq!(body(&extension, Point { x: 250.0, y: 95.0 }), None);

    let retracement = overlay(
        7,
        OverlayKind::FibRetracement,
        vec![frame.point(10.0, 80.0), frame.point(20.0, 20.0)],
    );
    assert_eq!(
        body(&retracement, Point { x: 250.0, y: 100.0 }),
        Some(OverlayHit {
            id: OverlayId(7),
            part: OverlayPart::Body,
        }),
        "retracement band interior is hit"
    );
    let retracement_y = frame.y(80.0 + 0.382 * (20.0 - 80.0));
    assert_eq!(
        body(
            &retracement,
            Point {
                x: 260.0,
                y: retracement_y
            }
        ),
        Some(OverlayHit {
            id: OverlayId(7),
            part: OverlayPart::Body,
        })
    );
    assert_eq!(body(&retracement, Point { x: 250.0, y: 170.0 }), None);
}

#[test]
fn hit_prefers_selected_handle_then_topmost_visible_body() {
    let frame = Frame::new();
    let selected_overlay = overlay(
        1,
        OverlayKind::TrendLine,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 40.0)],
    );
    let topmost = overlay(
        2,
        OverlayKind::HorizontalLine,
        vec![frame.point(10.0, 40.0)],
    );
    let overlays = [selected_overlay.clone(), topmost.clone()];
    // The topmost horizontal body covers the anchor; selected handle wins first.
    let hit = frame
        .hit(
            &overlays,
            Some(selected_overlay.id),
            Point { x: 208.0, y: 120.0 },
        )
        .expect("selected handle over topmost body");
    assert_eq!(
        hit,
        OverlayHit {
            id: OverlayId(1),
            part: OverlayPart::Handle(0),
        }
    );
    assert_eq!(hit.handle_index(), Some(0));
    assert_eq!(
        frame.hit(
            &overlays,
            Some(selected_overlay.id),
            Point { x: 300.0, y: 120.0 }
        ),
        Some(OverlayHit {
            id: OverlayId(1),
            part: OverlayPart::Handle(1),
        })
    );

    assert_eq!(
        frame.hit(&overlays, None, Point { x: 250.0, y: 120.0 }),
        Some(OverlayHit {
            id: OverlayId(2),
            part: OverlayPart::Body,
        }),
        "without selection the last drawn visible body wins"
    );
    let reversed = [topmost, selected_overlay];
    assert_eq!(
        frame.hit(&reversed, None, Point { x: 250.0, y: 120.0 }),
        Some(OverlayHit {
            id: OverlayId(1),
            part: OverlayPart::Body,
        }),
        "reverse draw order changes the topmost body"
    );
}

#[test]
fn hit_handle_radius_is_inclusive_and_lock_or_visibility_disables_handles() {
    let frame = Frame::new();
    let item = overlay(
        5,
        OverlayKind::TrendLine,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 40.0)],
    );
    let eight = Point { x: 200.0, y: 112.0 };
    assert_eq!(
        frame.hit(std::slice::from_ref(&item), Some(item.id), eight),
        Some(OverlayHit {
            id: OverlayId(5),
            part: OverlayPart::Handle(0),
        }),
        "8px from anchor is inside 9px handle radius but outside 6px body tolerance"
    );
    assert_eq!(
        frame.hit(
            std::slice::from_ref(&item),
            Some(item.id),
            Point { x: 200.0, y: 111.0 }
        ),
        Some(OverlayHit {
            id: OverlayId(5),
            part: OverlayPart::Handle(0),
        }),
        "exactly 9px is inclusive"
    );
    assert_eq!(
        frame.hit(
            std::slice::from_ref(&item),
            Some(item.id),
            Point { x: 200.0, y: 110.9 }
        ),
        None,
        "9.1px is outside both handle and body radii"
    );

    let mut locked = item.clone();
    locked.locked = true;
    assert_eq!(
        frame.hit(std::slice::from_ref(&locked), Some(locked.id), eight),
        None,
        "locked selected object cannot yield a handle hit at 8px"
    );
    assert_eq!(
        frame.hit(
            std::slice::from_ref(&locked),
            Some(locked.id),
            Point { x: 250.0, y: 120.0 }
        ),
        Some(OverlayHit {
            id: OverlayId(5),
            part: OverlayPart::Body,
        }),
        "locked object is still selectable by body hit"
    );
    let mut hidden = item;
    hidden.visible = false;
    assert_eq!(
        frame.hit(
            std::slice::from_ref(&hidden),
            Some(hidden.id),
            Point { x: 250.0, y: 120.0 }
        ),
        None,
        "hidden object never hits"
    );
}

#[test]
fn hit_body_tolerance_is_inclusive_and_outside_plot_returns_none() {
    let frame = Frame::new();
    let item = overlay(
        1,
        OverlayKind::HorizontalLine,
        vec![frame.point(10.0, 50.0)],
    );
    let hit = |pos: Point| frame.hit(std::slice::from_ref(&item), None, pos);
    assert_eq!(
        hit(Point { x: 250.0, y: 106.0 }),
        Some(OverlayHit {
            id: OverlayId(1),
            part: OverlayPart::Body,
        }),
        "body tolerance 6px is inclusive"
    );
    assert_eq!(
        hit(Point {
            x: 250.0,
            y: 106.0001
        }),
        None
    );
    assert_eq!(
        hit(Point { x: 250.0, y: 94.0 }),
        Some(OverlayHit {
            id: OverlayId(1),
            part: OverlayPart::Body,
        })
    );
    assert_eq!(hit(Point { x: 450.0, y: 100.0 }), None);
    assert_eq!(
        hit(Point {
            x: 250.0,
            y: f64::NAN
        }),
        None
    );
    assert_eq!(
        hit(Point { x: 400.0, y: 100.0 }),
        Some(OverlayHit {
            id: OverlayId(1),
            part: OverlayPart::Body,
        }),
        "plot right boundary is inside for hit testing"
    );
}

#[test]
fn hit_skips_hidden_invalid_and_nonfinite_overlays() {
    let frame = Frame::new();
    let good = overlay(
        1,
        OverlayKind::HorizontalLine,
        vec![frame.point(10.0, 50.0)],
    );
    let mut hidden = overlay(
        2,
        OverlayKind::HorizontalLine,
        vec![frame.point(10.0, 50.0)],
    );
    hidden.visible = false;
    let mut bad = overlay(
        3,
        OverlayKind::HorizontalLine,
        vec![frame.point(10.0, 50.0)],
    );
    bad.anchors[0].time_ms = f64::NAN;
    let mut bad_style = overlay(
        4,
        OverlayKind::HorizontalLine,
        vec![frame.point(10.0, 50.0)],
    );
    bad_style.style.color = OverlayColor::Palette(9);
    let overlays = [good.clone(), hidden.clone(), bad.clone(), bad_style];
    assert_eq!(
        frame.hit(&overlays, Some(hidden.id), Point { x: 250.0, y: 100.0 }),
        Some(OverlayHit {
            id: OverlayId(1),
            part: OverlayPart::Body,
        }),
        "hidden/bad overlays skipped; good body still hit"
    );
    assert_eq!(
        frame.hit(
            &[hidden.clone(), bad.clone()],
            Some(hidden.id),
            Point { x: 250.0, y: 100.0 }
        ),
        None
    );
    assert_eq!(
        frame.hit(
            &[bad.clone(), hidden],
            Some(OverlayId(3)),
            Point { x: 250.0, y: 100.0 }
        ),
        None
    );
}

#[test]
#[expect(clippy::type_complexity)]
fn public_overlay_exports_and_scene_path_are_available() {
    let _: fn(
        &mut SceneBuilder,
        &[Overlay],
        Option<OverlayId>,
        &Series,
        &Viewport,
        Rect,
        &PriceScale,
        &Theme,
    ) -> usize = build_overlays;
    let _: fn(
        &mut SceneBuilder,
        &[Overlay],
        Option<OverlayId>,
        &Series,
        &Viewport,
        Rect,
        &PriceScale,
        &Theme,
    ) -> usize = klinegp_core::scene::overlay::build_overlays;
    let _: fn(
        &[Overlay],
        Option<OverlayId>,
        &Series,
        &Viewport,
        Rect,
        &PriceScale,
        Point,
    ) -> Option<OverlayHit> = klinegp_core::overlay::hit_test_overlay;
    let _: fn(&Series, &Viewport, Rect, &PriceScale, Point, &SnapOptions) -> Option<DataPoint> =
        klinegp_core::overlay::snap_point;
    let _: fn(&[Overlay]) -> Result<(), OverlayError> = klinegp_core::overlay::validate_overlays;
    let _: fn(&[Overlay]) -> Option<OverlayId> = klinegp_core::overlay::next_overlay_id;
    let _: fn(OverlayKind) -> &'static [f64] = klinegp_core::overlay::fib_levels;
    let _: fn(&Series, f64) -> Option<f64> = Series::float_index_to_time;
    let _: fn(&Series, f64) -> Option<f64> = Series::time_to_float_index;
    let _: fn(&Overlay) -> Result<(), OverlayError> = Overlay::validate;
    let _: fn(&OverlayStyle) -> Result<(), OverlayError> = OverlayStyle::validate;
    let _: fn(OverlayKind) -> usize = OverlayKind::anchor_count;
    let _: fn(OverlayKind) -> bool = OverlayKind::is_discrete_time;
}

// ---------------------------------------------------------------- 首批固定锚点 Overlay（批次 1）

const BATCH1_NEW_KINDS: [OverlayKind; 6] = [
    OverlayKind::HorizontalRay,
    OverlayKind::HorizontalSegment,
    OverlayKind::VerticalRay,
    OverlayKind::VerticalSegment,
    OverlayKind::StraightLine,
    OverlayKind::PriceLine,
];

#[test]
fn batch1_horizontal_ray_and_segment_project_clip_and_use_first_price() {
    let frame = Frame::new();
    let theme = Theme::dark();

    for (label, anchors, from, to) in [
        (
            "right ray",
            vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
            Point { x: 200.0, y: 120.0 },
            Point { x: 400.0, y: 120.0 },
        ),
        (
            "left ray",
            vec![frame.point(20.0, 40.0), frame.point(10.0, 60.0)],
            Point { x: 0.0, y: 120.0 },
            Point { x: 300.0, y: 120.0 },
        ),
        (
            "ray entering from the left",
            vec![frame.point(-15.0, 50.0), frame.point(0.0, 60.0)],
            Point { x: 0.0, y: 100.0 },
            Point { x: 400.0, y: 100.0 },
        ),
        (
            "ray entering from the right",
            vec![frame.point(40.0, 50.0), frame.point(35.0, 60.0)],
            Point { x: 0.0, y: 100.0 },
            Point { x: 400.0, y: 100.0 },
        ),
    ] {
        let item = overlay(1, OverlayKind::HorizontalRay, anchors);
        let (scene, count) = frame.build(std::slice::from_ref(&item), None, &theme);
        assert_eq!(count, 1, "{label}");
        let lines = overlay_lines(&scene);
        assert_eq!(lines.len(), 1, "{label}");
        assert!(
            has_segment(&lines, from, to),
            "{label}: expected {from:?}->{to:?}, got {:?}",
            lines[0]
        );
        assert_overlay_layer(&scene, frame.plot);
    }

    let off_right = overlay(
        2,
        OverlayKind::HorizontalRay,
        vec![frame.point(40.0, 50.0), frame.point(45.0, 60.0)],
    );
    let (scene, count) = frame.build(&[off_right], None, &theme);
    assert_eq!(count, 0, "ray pointing away outside plot pushes nothing");
    assert!(scene.prims.is_empty());

    for (label, anchors, from, to) in [
        (
            "segment ignores second price",
            vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
            Point { x: 200.0, y: 120.0 },
            Point { x: 300.0, y: 120.0 },
        ),
        (
            "segment reversed uses first price",
            vec![frame.point(20.0, 60.0), frame.point(10.0, 40.0)],
            Point { x: 300.0, y: 80.0 },
            Point { x: 200.0, y: 80.0 },
        ),
    ] {
        let item = overlay(3, OverlayKind::HorizontalSegment, anchors);
        let (scene, count) = frame.build(std::slice::from_ref(&item), None, &theme);
        assert_eq!(count, 1, "{label}");
        let lines = overlay_lines(&scene);
        assert!(has_segment(&lines, from, to), "{label}: got {:?}", lines[0]);
    }

    let outside = overlay(
        4,
        OverlayKind::HorizontalSegment,
        vec![frame.point(-30.0, 50.0), frame.point(-20.0, 60.0)],
    );
    let (scene, count) = frame.build(&[outside], None, &theme);
    assert_eq!(count, 0);
    assert!(scene.prims.is_empty());

    let degenerate = overlay(
        5,
        OverlayKind::HorizontalSegment,
        vec![frame.point(10.0, 40.0), frame.point(10.0, 60.0)],
    );
    let (_, count) = frame.build(&[degenerate], None, &theme);
    assert!(count <= 1, "degenerate horizontal segment never panics");
}

#[test]
fn batch1_vertical_ray_and_segment_project_clip_and_use_first_time() {
    let frame = Frame::new();
    let theme = Theme::dark();

    for (label, anchors, from, to) in [
        (
            "down ray",
            vec![frame.point(10.0, 60.0), frame.point(20.0, 40.0)],
            Point { x: 200.0, y: 80.0 },
            Point { x: 200.0, y: 200.0 },
        ),
        (
            "up ray",
            vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
            Point { x: 200.0, y: 0.0 },
            Point { x: 200.0, y: 120.0 },
        ),
        (
            "ray entering from above",
            vec![frame.point(10.0, 110.0), frame.point(20.0, 105.0)],
            Point { x: 200.0, y: 0.0 },
            Point { x: 200.0, y: 200.0 },
        ),
    ] {
        let item = overlay(1, OverlayKind::VerticalRay, anchors);
        let (scene, count) = frame.build(std::slice::from_ref(&item), None, &theme);
        assert_eq!(count, 1, "{label}");
        let lines = overlay_lines(&scene);
        assert!(has_segment(&lines, from, to), "{label}: got {:?}", lines[0]);
        assert_overlay_layer(&scene, frame.plot);
    }

    let below = overlay(
        2,
        OverlayKind::VerticalRay,
        vec![frame.point(10.0, -60.0), frame.point(20.0, -70.0)],
    );
    let (scene, count) = frame.build(&[below], None, &theme);
    assert_eq!(count, 0, "ray pointing down below the plot pushes nothing");
    assert!(scene.prims.is_empty());

    for (label, anchors, from, to) in [
        (
            "segment ignores second time",
            vec![frame.point(10.0, 60.0), frame.point(20.0, 40.0)],
            Point { x: 200.0, y: 80.0 },
            Point { x: 200.0, y: 120.0 },
        ),
        (
            "segment reversed uses first time",
            vec![frame.point(20.0, 40.0), frame.point(10.0, 60.0)],
            Point { x: 300.0, y: 80.0 },
            Point { x: 300.0, y: 120.0 },
        ),
    ] {
        let item = overlay(3, OverlayKind::VerticalSegment, anchors);
        let (scene, count) = frame.build(std::slice::from_ref(&item), None, &theme);
        assert_eq!(count, 1, "{label}");
        let lines = overlay_lines(&scene);
        assert!(has_segment(&lines, from, to), "{label}: got {:?}", lines[0]);
    }

    let outside = overlay(
        4,
        OverlayKind::VerticalSegment,
        vec![frame.point(40.0, 40.0), frame.point(45.0, 60.0)],
    );
    let (scene, count) = frame.build(&[outside], None, &theme);
    assert_eq!(count, 0);
    assert!(scene.prims.is_empty());

    let degenerate = overlay(
        5,
        OverlayKind::VerticalSegment,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 40.0)],
    );
    let (_, count) = frame.build(&[degenerate], None, &theme);
    assert!(count <= 1, "degenerate vertical segment never panics");
}

#[test]
fn batch1_straight_line_extends_both_ways_and_clips_without_panic() {
    let frame = Frame::new();
    let theme = Theme::dark();
    let diagonal = overlay(
        1,
        OverlayKind::StraightLine,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
    );
    let (scene, count) = frame.build(std::slice::from_ref(&diagonal), None, &theme);
    assert_eq!(count, 1);
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    assert_point_close(
        lines[0].from,
        Point { x: 0.0, y: 200.0 },
        "straight line left clipping",
    );
    assert_point_close(
        lines[0].to,
        Point { x: 400.0, y: 40.0 },
        "straight line right clipping",
    );
    assert_overlay_layer(&scene, frame.plot);

    let vertical = overlay(
        2,
        OverlayKind::StraightLine,
        vec![frame.point(15.0, 20.0), frame.point(15.0, 80.0)],
    );
    let (scene, count) = frame.build(&[vertical], None, &theme);
    assert_eq!(count, 1);
    let lines = overlay_lines(&scene);
    assert!(
        has_segment(
            &lines,
            Point { x: 250.0, y: 0.0 },
            Point { x: 250.0, y: 200.0 }
        ),
        "vertical straight line spans plot height: {:?}",
        lines[0]
    );

    let horizontal = overlay(
        3,
        OverlayKind::StraightLine,
        vec![frame.point(10.0, 50.0), frame.point(20.0, 50.0)],
    );
    let (scene, count) = frame.build(&[horizontal], None, &theme);
    assert_eq!(count, 1);
    let lines = overlay_lines(&scene);
    assert!(
        has_segment(
            &lines,
            Point { x: 0.0, y: 100.0 },
            Point { x: 400.0, y: 100.0 }
        ),
        "horizontal straight line spans plot width: {:?}",
        lines[0]
    );

    let above = overlay(
        4,
        OverlayKind::StraightLine,
        vec![frame.point(10.0, 120.0), frame.point(20.0, 120.0)],
    );
    let (scene, count) = frame.build(&[above], None, &theme);
    assert_eq!(count, 0, "line entirely above plot pushes nothing");
    assert!(scene.prims.is_empty());

    let degenerate = overlay(
        5,
        OverlayKind::StraightLine,
        vec![frame.point(10.0, 50.0), frame.point(10.0, 50.0)],
    );
    let (scene, count) = frame.build(&[degenerate], None, &theme);
    assert_eq!(
        count, 0,
        "coincident projected anchors have no line direction"
    );
    assert!(scene.prims.is_empty());

    let huge = overlay(
        6,
        OverlayKind::StraightLine,
        vec![
            DataPoint {
                time_ms: f64::MAX,
                price: 1.0e300,
            },
            DataPoint {
                time_ms: -f64::MAX,
                price: -1.0e300,
            },
        ],
    );
    let (scene, count) = frame.build(&[huge], None, &theme);
    assert!(count <= 1, "huge finite anchors never panic");
    for item in &scene.prims {
        if let Prim::Line { from, to, .. } = &item.prim {
            assert!(from.x.is_finite() && from.y.is_finite());
            assert!(to.x.is_finite() && to.y.is_finite());
        }
    }
}

#[test]
fn batch1_price_line_spans_plot_and_draws_clamped_axis_label() {
    let frame = Frame::new();
    let theme = Theme::dark();
    let axis = Rect::new(400.0, 0.0, 76.0, 200.0);
    let display = DisplayOptions::default();
    let item = overlay(1, OverlayKind::PriceLine, vec![frame.point(12.0, 50.0)]);

    let (scene, count) =
        frame.build_with_axis(std::slice::from_ref(&item), None, &theme, axis, &display);
    assert_eq!(count, 3, "body line + axis bubble quad + axis label text");
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    assert!(
        has_segment(
            &lines,
            Point { x: 0.0, y: 100.0 },
            Point { x: 400.0, y: 100.0 }
        ),
        "price line spans the plot: {:?}",
        lines[0]
    );

    let bubble = overlay_quads(&scene)
        .into_iter()
        .find(|quad| (quad.corner_radius - AXIS_BUBBLE_CORNER_RADIUS).abs() <= 1e-9)
        .expect("axis label bubble quad");
    assert_eq!(
        bubble.rect,
        Rect::new(400.0, 90.0, 76.0, AXIS_BUBBLE_HEIGHT)
    );
    assert_eq!(bubble.color, theme.tooltip_bg);

    let texts = overlay_texts(&scene);
    assert_eq!(texts.len(), 1);
    assert_eq!(texts[0].text, "50");
    assert_eq!(texts[0].size, TOOLTIP_FONT_SIZE);
    assert_eq!(texts[0].color, theme.tooltip_text);
    assert_point_close(
        texts[0].pos,
        Point { x: 438.0, y: 100.0 },
        "axis label centered in price axis",
    );
    let text_item = scene
        .prims
        .iter()
        .find(|item| matches!(&item.prim, Prim::Text { .. }))
        .expect("text scene item");
    assert_eq!(text_item.layer, Layer::Overlay);
    assert_eq!(
        text_item.clip, None,
        "axis label is positioned inside the axis, not clipped to plot"
    );

    // 靠近上/下边界时标签中心夹在价格轴内，气泡不溢出轴矩形。
    for (price, expected_center_y) in [(99.5, 10.0), (0.5, 190.0)] {
        let edge = overlay(2, OverlayKind::PriceLine, vec![frame.point(12.0, price)]);
        let (scene, count) = frame.build_with_axis(&[edge], None, &theme, axis, &display);
        assert_eq!(count, 3);
        let bubble = overlay_quads(&scene)
            .into_iter()
            .find(|quad| (quad.corner_radius - AXIS_BUBBLE_CORNER_RADIUS).abs() <= 1e-9)
            .expect("edge label bubble");
        assert_close(
            bubble.rect.y + bubble.rect.height / 2.0,
            expected_center_y,
            "clamped label center",
        );
        assert!(bubble.rect.top() >= axis.top() - 1e-9);
        assert!(bubble.rect.bottom() <= axis.bottom() + 1e-9);
    }

    let precise_display = DisplayOptions {
        price_precision: Some(3),
        ..DisplayOptions::default()
    };
    let precise = overlay(3, OverlayKind::PriceLine, vec![frame.point(12.0, 12.345)]);
    let (scene, count) = frame.build_with_axis(
        std::slice::from_ref(&precise),
        None,
        &theme,
        axis,
        &precise_display,
    );
    assert_eq!(count, 3);
    assert_eq!(overlay_texts(&scene)[0].text, "12.345");

    // 锚点价格落在 plot 垂直范围外：不绘制线也不绘制标签，不 panic。
    for price in [110.0, -10.0] {
        let outside = overlay(4, OverlayKind::PriceLine, vec![frame.point(12.0, price)]);
        let (scene, count) = frame.build_with_axis(&[outside], None, &theme, axis, &display);
        assert_eq!(count, 0);
        assert!(scene.prims.is_empty());
    }

    // 零宽/过窄/过短的轴只跳过标签，线仍然绘制。
    for bad_axis in [
        Rect::new(400.0, 0.0, 0.0, 200.0),
        Rect::new(400.0, 0.0, 20.0, 200.0),
        Rect::new(400.0, 0.0, 76.0, 10.0),
    ] {
        let (scene, count) = frame.build_with_axis(
            std::slice::from_ref(&item),
            None,
            &theme,
            bad_axis,
            &display,
        );
        assert_eq!(count, 1, "label skipped for unusable axis {bad_axis:?}");
        assert_eq!(overlay_lines(&scene).len(), 1);
        assert!(overlay_texts(&scene).is_empty());
    }

    // 旧入口不传价格轴上下文：只有横跨线，不产生未定位的标签。
    let (scene, count) = frame.build(std::slice::from_ref(&item), None, &theme);
    assert_eq!(count, 1);
    assert_eq!(overlay_lines(&scene).len(), 1);
    assert!(overlay_texts(&scene).is_empty());
}

#[test]
fn batch1_hit_testing_covers_new_bodies_handles_lock_and_hidden() {
    let frame = Frame::new();
    let hit_body = |item: &Overlay, pos: Point| frame.hit(std::slice::from_ref(item), None, pos);

    let ray_right = overlay(
        1,
        OverlayKind::HorizontalRay,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
    );
    assert_eq!(
        hit_body(&ray_right, Point { x: 350.0, y: 120.0 }),
        Some(OverlayHit {
            id: OverlayId(1),
            part: OverlayPart::Body,
        })
    );
    assert_eq!(hit_body(&ray_right, Point { x: 150.0, y: 120.0 }), None);
    assert_eq!(
        hit_body(&ray_right, Point { x: 350.0, y: 126.0 }),
        Some(OverlayHit {
            id: OverlayId(1),
            part: OverlayPart::Body
        })
    );
    assert_eq!(
        hit_body(
            &ray_right,
            Point {
                x: 350.0,
                y: 126.001
            }
        ),
        None
    );

    let ray_left = overlay(
        2,
        OverlayKind::HorizontalRay,
        vec![frame.point(20.0, 40.0), frame.point(10.0, 60.0)],
    );
    assert_eq!(
        hit_body(&ray_left, Point { x: 100.0, y: 120.0 }),
        Some(OverlayHit {
            id: OverlayId(2),
            part: OverlayPart::Body,
        })
    );
    assert_eq!(hit_body(&ray_left, Point { x: 350.0, y: 120.0 }), None);

    let hseg = overlay(
        3,
        OverlayKind::HorizontalSegment,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
    );
    assert_eq!(
        hit_body(&hseg, Point { x: 250.0, y: 120.0 }),
        Some(OverlayHit {
            id: OverlayId(3),
            part: OverlayPart::Body,
        })
    );
    assert_eq!(hit_body(&hseg, Point { x: 350.0, y: 120.0 }), None);

    let vray_down = overlay(
        4,
        OverlayKind::VerticalRay,
        vec![frame.point(10.0, 60.0), frame.point(20.0, 40.0)],
    );
    assert_eq!(
        hit_body(&vray_down, Point { x: 200.0, y: 150.0 }),
        Some(OverlayHit {
            id: OverlayId(4),
            part: OverlayPart::Body,
        })
    );
    assert_eq!(hit_body(&vray_down, Point { x: 200.0, y: 50.0 }), None);

    let vray_up = overlay(
        5,
        OverlayKind::VerticalRay,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
    );
    assert_eq!(
        hit_body(&vray_up, Point { x: 200.0, y: 50.0 }),
        Some(OverlayHit {
            id: OverlayId(5),
            part: OverlayPart::Body,
        })
    );
    assert_eq!(hit_body(&vray_up, Point { x: 200.0, y: 150.0 }), None);

    let vseg = overlay(
        6,
        OverlayKind::VerticalSegment,
        vec![frame.point(10.0, 60.0), frame.point(20.0, 40.0)],
    );
    assert_eq!(
        hit_body(&vseg, Point { x: 200.0, y: 100.0 }),
        Some(OverlayHit {
            id: OverlayId(6),
            part: OverlayPart::Body,
        })
    );
    assert_eq!(hit_body(&vseg, Point { x: 200.0, y: 150.0 }), None);

    let diagonal = overlay(
        7,
        OverlayKind::StraightLine,
        vec![frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
    );
    for pos in [Point { x: 390.0, y: 44.0 }, Point { x: 10.0, y: 196.0 }] {
        assert_eq!(
            hit_body(&diagonal, pos),
            Some(OverlayHit {
                id: OverlayId(7),
                part: OverlayPart::Body,
            }),
            "straight line is hit beyond both anchors at {pos:?}"
        );
    }
    assert_eq!(hit_body(&diagonal, Point { x: 250.0, y: 120.0 }), None);

    let price_line = overlay(8, OverlayKind::PriceLine, vec![frame.point(12.0, 50.0)]);
    assert_eq!(
        hit_body(&price_line, Point { x: 350.0, y: 100.0 }),
        Some(OverlayHit {
            id: OverlayId(8),
            part: OverlayPart::Body,
        })
    );
    assert_eq!(hit_body(&price_line, Point { x: 350.0, y: 120.0 }), None);
    assert_eq!(hit_body(&price_line, Point { x: 450.0, y: 100.0 }), None);

    for kind in BATCH1_NEW_KINDS {
        let item = overlay(20, kind, valid_anchors(&frame, kind));
        let points = overlay_screen_points(
            &frame.series,
            &frame.viewport,
            frame.plot,
            &frame.price_scale,
            &item,
        )
        .expect("new kind anchors project");
        assert_eq!(points.len(), kind.anchor_count());
        for (index, point) in points.iter().enumerate() {
            assert_eq!(
                frame.hit(std::slice::from_ref(&item), Some(item.id), *point),
                Some(OverlayHit {
                    id: item.id,
                    part: OverlayPart::Handle(index),
                }),
                "{kind:?} selected handle {index} wins over body"
            );
        }
        let off_anchor = Point {
            x: points[0].x,
            y: points[0].y + 8.0,
        };
        if off_anchor.y <= frame.plot.bottom() {
            assert_eq!(
                frame.hit(std::slice::from_ref(&item), Some(item.id), off_anchor),
                Some(OverlayHit {
                    id: item.id,
                    part: OverlayPart::Handle(0),
                }),
                "{kind:?} 9px handle radius is inclusive"
            );
        }

        let mut locked = item.clone();
        locked.locked = true;
        for point in &points {
            assert_eq!(
                frame.hit(std::slice::from_ref(&locked), Some(locked.id), *point),
                Some(OverlayHit {
                    id: item.id,
                    part: OverlayPart::Body,
                }),
                "{kind:?} locked still hits body but not handle"
            );
        }
        assert_eq!(
            frame.hit(std::slice::from_ref(&locked), Some(locked.id), off_anchor),
            None,
            "{kind:?} locked handle region outside body tolerance is not hit"
        );

        let mut hidden = item.clone();
        hidden.visible = false;
        for point in &points {
            assert_eq!(
                frame.hit(std::slice::from_ref(&hidden), Some(hidden.id), *point),
                None,
                "{kind:?} hidden never hits"
            );
        }
    }
}

#[test]
fn batch1_snap_for_kind_uses_discrete_or_continuous_time() {
    let frame = Frame::new();
    let pos = Point {
        x: frame.x(10.5),
        y: frame.y(50.0),
    };
    for kind in BATCH1_NEW_KINDS {
        let options = SnapOptions::for_kind(kind);
        assert_eq!(options.bar_center, kind.is_discrete_time(), "{kind:?}");
        let snapped = frame.snap(pos, &options).expect("snap for new kind");
        if kind.is_discrete_time() {
            let expected = frame.series.get(11).expect("bar 11").ts as f64;
            assert_eq!(
                snapped.time_ms, expected,
                "{kind:?} snaps to nearest bar center"
            );
        } else {
            let expected = frame
                .series
                .float_index_to_time(10.5)
                .expect("continuous time mapping");
            assert_close(
                snapped.time_ms,
                expected,
                &format!("{kind:?} continuous time"),
            );
        }
        assert_close(snapped.price, 50.0, &format!("{kind:?} step price"));
    }
}

// ---------------------------------------------------------------- batch 2: parallel tools

fn parallel_anchors(frame: &Frame, kind: OverlayKind) -> Vec<DataPoint> {
    match kind {
        OverlayKind::ParallelChannel | OverlayKind::ParallelStraightLine => vec![
            frame.point(10.0, 40.0),
            frame.point(20.0, 60.0),
            frame.point(15.0, 80.0),
        ],
        other => panic!("not a batch 2 kind: {other:?}"),
    }
}

#[test]
fn batch2_parallel_lines_clip_fill_and_obey_style() {
    let frame = Frame::new();
    let theme = Theme::dark();
    let channel = overlay(
        1,
        OverlayKind::ParallelChannel,
        parallel_anchors(&frame, OverlayKind::ParallelChannel),
    );
    let (scene, count) = frame.build(std::slice::from_ref(&channel), None, &theme);
    assert_eq!(count, 3, "channel pushes one band fill and two borders");
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 2, "both parallel lines are visible: {lines:?}");
    assert!(has_segment(
        &lines,
        Point { x: 0.0, y: 200.0 },
        Point { x: 400.0, y: 40.0 }
    ));
    assert!(has_segment(
        &lines,
        Point { x: 0.0, y: 140.0 },
        Point { x: 350.0, y: 0.0 }
    ));
    let mut polygons = scene.prims.iter().filter_map(|item| match &item.prim {
        Prim::Polyline {
            points,
            width,
            color,
            closed,
            fill,
        } => Some((points.clone(), *width, *color, *closed, *fill)),
        _ => None,
    });
    let (points, width, color, closed, fill) = polygons.next().expect("channel band polygon");
    assert!(
        polygons.next().is_none(),
        "only one fill polygon is emitted"
    );
    assert!(closed, "channel band is a closed polygon");
    let fill = fill.expect("channel fill is present when fill=true");
    assert_eq!(fill.a, OVERLAY_FILL_ALPHA);
    assert_eq!(
        color.a, 0,
        "the polygon stroke is transparent; borders are separate lines"
    );
    assert_eq!(width, channel.style.line_width);
    assert!(
        points.iter().all(|point| point.x >= -1e-9
            && point.x <= 400.0 + 1e-9
            && point.y >= -1e-9
            && point.y <= 200.0 + 1e-9),
        "fill clipped to plot: {points:?}"
    );
    let area = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
        .map(|(p, q)| p.x * q.y - q.x * p.y)
        .sum::<f64>()
        .abs()
        / 2.0;
    assert_close(area, 23_500.0, "area of the clipped parallel band");
    assert_overlay_layer(&scene, frame.plot);

    let straight = overlay(
        2,
        OverlayKind::ParallelStraightLine,
        parallel_anchors(&frame, OverlayKind::ParallelStraightLine),
    );
    let (scene, count) = frame.build(std::slice::from_ref(&straight), None, &theme);
    assert_eq!(count, 2, "straight parallel pair draws only its two lines");
    assert_eq!(overlay_lines(&scene).len(), 2);
    assert!(
        !scene
            .prims
            .iter()
            .any(|item| matches!(item.prim, Prim::Polyline { .. }))
    );

    let mut unfilled = channel.clone();
    unfilled.style.fill = false;
    let (scene, count) = frame.build(&[unfilled], None, &theme);
    assert_eq!(count, 2, "fill=false omits the channel band");
    assert!(
        !scene
            .prims
            .iter()
            .any(|item| matches!(item.prim, Prim::Polyline { .. }))
    );

    let mut styled = channel.clone();
    styled.style = OverlayStyle {
        color: OverlayColor::Palette(3),
        line_width: 2.5,
        line_style: OverlayLineStyle::Dashed,
        fill: true,
        show_labels: false,
    };
    let (scene, _) = frame.build(&[styled], None, &theme);
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 2);
    for line in lines {
        assert_eq!(line.color, theme.series_palette[3]);
        assert_eq!(line.width, 2.5);
        assert_eq!(line.dash, Some(Dash { on: 6.0, off: 4.0 }));
    }
    let polygon = scene
        .prims
        .iter()
        .find_map(|item| match &item.prim {
            Prim::Polyline { fill, .. } => *fill,
            _ => None,
        })
        .expect("styled channel still fills");
    assert_eq!(polygon.r, theme.series_palette[3].r);
    assert_eq!(polygon.a, OVERLAY_FILL_ALPHA);
}

#[test]
fn batch2_parallel_clipping_is_independent_and_degenerate_directions_safe() {
    let frame = Frame::new();
    let theme = Theme::dark();
    // Base line lies entirely above the plot; the parallel line through anchor 2 still crosses it.
    let anchors = vec![
        frame.point(10.0, 130.0),
        frame.point(20.0, 140.0),
        frame.point(15.0, 60.0),
    ];
    let straight = overlay(1, OverlayKind::ParallelStraightLine, anchors.clone());
    let (scene, count) = frame.build(std::slice::from_ref(&straight), None, &theme);
    assert_eq!(count, 1, "only the on-screen parallel line is drawn");
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    assert!(
        has_segment(
            &lines,
            Point { x: 0.0, y: 130.0 },
            Point { x: 400.0, y: 50.0 }
        ),
        "got {:?}",
        lines[0]
    );

    let channel = overlay(2, OverlayKind::ParallelChannel, anchors);
    let (scene, count) = frame.build(std::slice::from_ref(&channel), None, &theme);
    assert_eq!(
        count, 2,
        "visible border + clipped band remain even when the base line is off-plot"
    );
    assert_eq!(overlay_lines(&scene).len(), 1);
    assert!(scene.prims.iter().any(|item| matches!(
        item.prim,
        Prim::Polyline {
            closed: true,
            fill: Some(_),
            ..
        }
    )));
    assert_overlay_layer(&scene, frame.plot);

    let degenerate = overlay(
        3,
        OverlayKind::ParallelChannel,
        vec![
            frame.point(10.0, 50.0),
            frame.point(10.0, 50.0),
            frame.point(15.0, 60.0),
        ],
    );
    let (scene, count) = frame.build(&[degenerate], None, &theme);
    assert_eq!(count, 0, "coincident base anchors have no direction");
    assert!(scene.prims.is_empty());

    let zero_width = overlay(
        4,
        OverlayKind::ParallelChannel,
        vec![
            frame.point(10.0, 40.0),
            frame.point(20.0, 60.0),
            frame.point(15.0, 50.0),
        ],
    );
    let (scene, count) = frame.build(&[zero_width], None, &theme);
    assert_eq!(
        count, 2,
        "zero-width band still draws the two coincident borders but no fill"
    );
    assert_eq!(overlay_lines(&scene).len(), 2);
    assert!(
        !scene
            .prims
            .iter()
            .any(|item| matches!(item.prim, Prim::Polyline { .. }))
    );
}

#[test]
fn batch2_parallel_hit_testing_covers_band_borders_handles_and_visibility() {
    let frame = Frame::new();
    let anchors = parallel_anchors(&frame, OverlayKind::ParallelChannel);
    let channel = overlay(1, OverlayKind::ParallelChannel, anchors.clone());
    let straight = overlay(2, OverlayKind::ParallelStraightLine, anchors);
    let hit_body = |item: &Overlay, pos: Point| frame.hit(std::slice::from_ref(item), None, pos);
    let body = Some(OverlayHit {
        id: channel.id,
        part: OverlayPart::Body,
    });
    assert_eq!(
        hit_body(&channel, Point { x: 250.0, y: 80.0 }),
        body,
        "channel band interior is hit"
    );
    assert_eq!(
        hit_body(&straight, Point { x: 250.0, y: 80.0 }),
        None,
        "parallel lines do not hit the interior"
    );
    assert_eq!(
        hit_body(&straight, Point { x: 100.0, y: 165.5 }),
        Some(OverlayHit {
            id: straight.id,
            part: OverlayPart::Body
        }),
        "baseline tolerance"
    );
    assert_eq!(
        hit_body(&straight, Point { x: 100.0, y: 105.5 }),
        Some(OverlayHit {
            id: straight.id,
            part: OverlayPart::Body
        }),
        "parallel line tolerance"
    );
    assert_eq!(
        hit_body(&straight, Point { x: 100.0, y: 166.6 }),
        None,
        "beyond baseline tolerance"
    );
    assert_eq!(
        hit_body(&straight, Point { x: 100.0, y: 93.4 }),
        None,
        "beyond parallel tolerance"
    );
    assert_eq!(
        hit_body(&channel, Point { x: 100.0, y: 93.4 }),
        None,
        "channel band is bounded by the parallel line"
    );

    for (item, id) in [(&channel, OverlayId(1)), (&straight, OverlayId(2))] {
        let points = overlay_screen_points(
            &frame.series,
            &frame.viewport,
            frame.plot,
            &frame.price_scale,
            item,
        )
        .expect("three screen anchors");
        assert_eq!(points.len(), 3);
        for (index, point) in points.iter().enumerate() {
            assert_eq!(
                frame.hit(std::slice::from_ref(item), Some(id), *point),
                Some(OverlayHit {
                    id,
                    part: OverlayPart::Handle(index)
                }),
                "third-anchor handles use the selected handle radius"
            );
        }
        let mut locked = item.clone();
        locked.locked = true;
        assert_eq!(
            frame.hit(std::slice::from_ref(&locked), Some(id), points[2]),
            Some(OverlayHit {
                id,
                part: OverlayPart::Body
            }),
            "locked parallel object still hits border but not handle"
        );
        let mut hidden = item.clone();
        hidden.visible = false;
        assert_eq!(
            frame.hit(std::slice::from_ref(&hidden), Some(id), points[2]),
            None
        );
    }
}

#[test]
fn brush_renders_open_polyline_or_dashed_segments_without_fill_or_handles() {
    let frame = Frame::new();
    let theme = Theme::dark();
    let anchors = valid_anchors(&frame, OverlayKind::Brush);
    let mut item = overlay(41, OverlayKind::Brush, anchors.clone());
    item.style = OverlayStyle {
        color: OverlayColor::Palette(3),
        line_width: 2.5,
        line_style: OverlayLineStyle::Solid,
        fill: true,
        show_labels: true,
    };
    let (scene, count) = frame.build(std::slice::from_ref(&item), Some(item.id), &theme);
    assert_eq!(
        count, 1,
        "solid brush is one Polyline, even when selected with fill=true"
    );
    assert_eq!(scene.prims.len(), 1);
    assert_overlay_layer(&scene, frame.plot);
    match &scene.prims[0].prim {
        Prim::Polyline {
            points,
            width,
            color,
            closed,
            fill,
        } => {
            assert_eq!(points.len(), anchors.len(), "all brush samples project");
            for (actual, anchor) in points.iter().zip(anchors.iter()) {
                assert_point_close(*actual, frame.screen(*anchor), "brush point");
            }
            assert_close(*width, 2.5, "brush width");
            assert_eq!(*color, theme.series_palette[3]);
            assert!(!closed, "brush is never closed");
            assert_eq!(*fill, None, "brush ignores style.fill");
        }
        other => panic!("expected brush Polyline, got {other:?}"),
    }
    assert!(
        handle_quads(&scene).is_empty(),
        "brush draws no anchor handles"
    );
    let projected = overlay_screen_points(
        &frame.series,
        &frame.viewport,
        frame.plot,
        &frame.price_scale,
        &item,
    )
    .expect("brush projects every anchor");
    assert_eq!(projected.len(), anchors.len());
    for (point, anchor) in projected.iter().zip(anchors.iter()) {
        assert_point_close(*point, frame.screen(*anchor), "public brush projection");
    }

    item.style.line_style = OverlayLineStyle::Dashed;
    let (dashed, dashed_count) = frame.build(std::slice::from_ref(&item), Some(item.id), &theme);
    assert_eq!(dashed_count, anchors.len() - 1);
    assert_eq!(
        dashed.prims.len(),
        dashed_count,
        "dashed brush has no handles or fill"
    );
    assert_overlay_layer(&dashed, frame.plot);
    let lines = overlay_lines(&dashed);
    assert_eq!(lines.len(), anchors.len() - 1);
    for (index, line) in lines.iter().enumerate() {
        assert_point_close(line.from, frame.screen(anchors[index]), "dash from");
        assert_point_close(line.to, frame.screen(anchors[index + 1]), "dash to");
        assert_close(line.width, 2.5, "dash width");
        assert_eq!(line.color, theme.series_palette[3]);
        assert!(
            line.dash.is_some(),
            "dashed brush segments carry a dash pattern"
        );
    }

    let duplicate = overlay(
        42,
        OverlayKind::Brush,
        [anchors[0], anchors[0], anchors[1], anchors[1], anchors[2]],
    );
    let (solid_scene, solid_count) = frame.build(std::slice::from_ref(&duplicate), None, &theme);
    assert_eq!(solid_count, 1);
    match &solid_scene.prims[0].prim {
        Prim::Polyline { points, .. } => {
            assert_eq!(points.len(), 3, "adjacent duplicate samples collapse")
        }
        other => panic!("expected deduplicated brush Polyline, got {other:?}"),
    }
    let single = overlay(43, OverlayKind::Brush, [anchors[0]]);
    let (empty_scene, empty_count) =
        frame.build(std::slice::from_ref(&single), Some(single.id), &theme);
    assert_eq!(empty_count, 0, "a one-point brush draft paints nothing");
    assert!(empty_scene.prims.is_empty());
}

#[test]
fn brush_hits_any_clipped_segment_tolerantly_without_handles_and_respects_lock_visibility() {
    let frame = Frame::new();
    let anchors = vec![
        frame.point(8.0, 40.0),
        frame.point(14.0, 40.0),
        frame.point(20.0, 60.0),
    ];
    let mut brush = overlay(51, OverlayKind::Brush, anchors.clone());
    let first = frame.screen(anchors[0]);
    let second = frame.screen(anchors[1]);
    let midpoint = Point {
        x: (first.x + second.x) / 2.0,
        y: first.y,
    };
    let expected = Some(OverlayHit {
        id: brush.id,
        part: OverlayPart::Body,
    });
    assert_eq!(
        frame.hit(std::slice::from_ref(&brush), Some(brush.id), first),
        expected,
        "selected brush has no handles"
    );
    assert_eq!(
        frame.hit(std::slice::from_ref(&brush), None, midpoint),
        expected
    );
    let inclusive = Point {
        x: midpoint.x,
        y: midpoint.y + OVERLAY_HIT_TOLERANCE,
    };
    assert_eq!(
        frame.hit(std::slice::from_ref(&brush), Some(brush.id), inclusive),
        expected
    );
    let outside = Point {
        x: midpoint.x,
        y: midpoint.y + OVERLAY_HIT_TOLERANCE + 0.01,
    };
    assert_eq!(frame.hit(std::slice::from_ref(&brush), None, outside), None);
    let third = frame.screen(anchors[2]);
    let second_mid = Point {
        x: (second.x + third.x) / 2.0,
        y: (second.y + third.y) / 2.0,
    };
    assert_eq!(
        frame.hit(std::slice::from_ref(&brush), None, second_mid),
        expected
    );

    brush.locked = true;
    assert_eq!(
        frame.hit(std::slice::from_ref(&brush), Some(brush.id), second_mid),
        expected,
        "locked brush stays selectable by body only"
    );
    brush.visible = false;
    assert_eq!(
        frame.hit(std::slice::from_ref(&brush), Some(brush.id), second_mid),
        None
    );
    let single = overlay(52, OverlayKind::Brush, [anchors[0]]);
    assert_eq!(
        frame.hit(std::slice::from_ref(&single), Some(single.id), first),
        None,
        "single-point draft has no hit-able segment"
    );
}

#[test]
fn brush_max_capacity_roundtrips_json_losslessly() {
    let anchors = arbitrary_anchors(klinegp_core::OVERLAY_BRUSH_MAX_ANCHORS);
    let item = overlay(61, OverlayKind::Brush, anchors);
    assert_eq!(item.anchors.len(), 1024);
    assert_eq!(item.validate(), Ok(()));
    let json = serde_json::to_string(&item).expect("serialize max brush");
    let decoded: Overlay = serde_json::from_str(&json).expect("deserialize max brush");
    assert_eq!(decoded, item);
    assert_eq!(
        decoded.anchors.len(),
        klinegp_core::OVERLAY_BRUSH_MAX_ANCHORS
    );
}

const TEXT_CHAR_WIDTH_FACTOR: f64 = 0.62;

#[test]
fn textual_kinds_validate_text_and_roundtrip_without_changing_old_json() {
    let frame = Frame::new();
    let anchor = frame.point(12.0, 50.0);
    for kind in [OverlayKind::SimpleAnnotation, OverlayKind::SimpleTag] {
        let item = overlay(71, kind, [anchor]);
        assert!(kind.is_textual());
        assert!(!kind.is_freehand());
        assert_eq!(
            item.text.as_deref(),
            Some("Text"),
            "textual kinds get a placeholder"
        );
        assert_eq!(item.validate(), Ok(()));
        let custom = item.clone().with_text("盘前高点 A1");
        assert_eq!(custom.text.as_deref(), Some("盘前高点 A1"));
        assert_eq!(custom.validate(), Ok(()));
        let json = serde_json::to_string(&custom).expect("serialize custom text");
        let value: serde_json::Value = serde_json::from_str(&json).expect("json value");
        assert_eq!(value["text"], serde_json::json!("盘前高点 A1"));
        let decoded: Overlay = serde_json::from_str(&json).expect("deserialize custom text");
        assert_eq!(decoded, custom);

        let mut missing = custom.clone();
        missing.text = None;
        assert_eq!(missing.validate(), Err(OverlayError::InvalidText { kind }));
        let mut raw_value = serde_json::to_value(&custom).expect("overlay value");
        assert!(
            raw_value
                .as_object_mut()
                .expect("object")
                .remove("text")
                .is_some()
        );
        let raw_missing: Overlay = serde_json::from_value(raw_value).expect("default None");
        assert_eq!(raw_missing.text, None);
        assert_eq!(
            raw_missing.validate(),
            Err(OverlayError::InvalidText { kind })
        );

        for bad in ["", "   ", "a\nb", "a\tb", "a\rb", "x\u{0000}y"] {
            let mut candidate = custom.clone();
            candidate.text = Some(bad.to_owned());
            assert_eq!(
                candidate.validate(),
                Err(OverlayError::InvalidText { kind }),
                "{kind:?} rejects {bad:?}"
            );
        }
        let padded = item.clone().with_text("  support  ");
        assert_eq!(
            padded.text.as_deref(),
            Some("  support  "),
            "text is preserved verbatim"
        );
        assert_eq!(padded.validate(), Ok(()));

        let max = item.clone().with_text("字".repeat(OVERLAY_TEXT_MAX_CHARS));
        assert_eq!(max.validate(), Ok(()));
        assert_eq!(
            max.text.as_deref().map(|text| text.chars().count()),
            Some(OVERLAY_TEXT_MAX_CHARS)
        );
        let too_long = item
            .clone()
            .with_text("字".repeat(OVERLAY_TEXT_MAX_CHARS + 1));
        assert_eq!(
            too_long.validate(),
            Err(OverlayError::TextTooLong {
                kind,
                maximum: OVERLAY_TEXT_MAX_CHARS,
                length: OVERLAY_TEXT_MAX_CHARS + 1,
            })
        );
    }

    for kind in OverlayKind::ALL
        .into_iter()
        .filter(|kind| !kind.is_textual())
    {
        let item = overlay(72, kind, valid_anchors(&frame, kind));
        assert_eq!(item.text, None, "{kind:?} has no default text");
        assert!(item.clone().with_text("not allowed").validate().is_err());
        let mut candidate = item;
        candidate.text = Some("not allowed".to_owned());
        assert_eq!(
            candidate.validate(),
            Err(OverlayError::UnexpectedText { kind })
        );
        let serialized = serde_json::to_value(&candidate).expect("serialize invalid text kind");
        assert_eq!(serialized["text"], serde_json::json!("not allowed"));
    }
    let plain = overlay(
        73,
        OverlayKind::TrendLine,
        [frame.point(10.0, 40.0), frame.point(20.0, 60.0)],
    );
    let plain_json = serde_json::to_value(&plain).expect("plain overlay value");
    assert!(
        plain_json.get("text").is_none(),
        "non-text overlays omit text when None"
    );
}

#[test]
fn simple_annotation_and_tag_paint_themed_text_boxes_markers_and_dashed_leaders() {
    let frame = Frame::new();
    let dark = Theme::dark();
    let light = Theme::light();
    let anchor_data = frame.point(12.0, 50.0);
    let anchor = frame.screen(anchor_data);
    let raw_width = 4.0 * OVERLAY_TEXT_FONT_SIZE * TEXT_CHAR_WIDTH_FACTOR; // ASCII "Text"
    let style = OverlayStyle {
        color: OverlayColor::Palette(5),
        line_width: 2.5,
        line_style: OverlayLineStyle::Dashed,
        fill: false,
        show_labels: false,
    };

    let mut annotation =
        overlay(81, OverlayKind::SimpleAnnotation, [anchor_data]).with_text("Text");
    annotation.style = style;
    let (scene, count) = frame.build(std::slice::from_ref(&annotation), None, &dark);
    assert_eq!(count, 3, "annotation paints leader, marker and text only");
    assert_eq!(scene.prims.len(), count);
    assert_overlay_layer(&scene, frame.plot);
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    let leader = lines[0];
    assert_point_close(leader.from, anchor, "annotation leader starts at anchor");
    assert_point_close(
        leader.to,
        Point {
            x: anchor.x + 10.0,
            y: anchor.y,
        },
        "annotation leader ends at the box edge",
    );
    assert_close(leader.width, 2.5, "annotation leader width");
    assert_eq!(leader.color, dark.series_palette[5]);
    assert!(leader.dash.is_some(), "leader honors dashed style");
    let quads = overlay_quads(&scene);
    assert_eq!(
        quads.len(),
        1,
        "annotation has a dot marker but no text background"
    );
    let marker = quads[0];
    assert_close(marker.rect.width, 6.0, "annotation marker diameter");
    assert_close(marker.rect.height, 6.0, "annotation marker diameter");
    assert_close(marker.rect.x + 3.0, anchor.x, "marker center x");
    assert_close(marker.rect.y + 3.0, anchor.y, "marker center y");
    assert_close(marker.corner_radius, 3.0, "marker is a circle");
    assert_eq!(marker.color, dark.series_palette[5]);
    let texts = overlay_texts(&scene);
    assert_eq!(texts.len(), 1);
    let annotation_text = &texts[0];
    assert_eq!(annotation_text.text, "Text");
    assert_eq!(annotation_text.size, OVERLAY_TEXT_FONT_SIZE);
    assert_eq!(annotation_text.color, dark.series_palette[5]);
    assert_close(
        annotation_text.pos.x,
        anchor.x + 10.0 + (raw_width + 8.0) / 2.0,
        "annotation text centered in its padded box",
    );
    assert_close(
        annotation_text.pos.y,
        anchor.y,
        "annotation text vertical center",
    );
    assert!(annotation_text.pos.x > anchor.x);

    let mut tag = overlay(82, OverlayKind::SimpleTag, [anchor_data]).with_text("Text");
    tag.style = style;
    let (scene, count) = frame.build(std::slice::from_ref(&tag), None, &dark);
    assert_eq!(count, 4, "tag paints background, leader, marker and text");
    assert_eq!(scene.prims.len(), count);
    assert_overlay_layer(&scene, frame.plot);
    let lines = overlay_lines(&scene);
    assert_eq!(lines.len(), 1);
    assert_point_close(lines[0].from, anchor, "tag leader start");
    assert_point_close(
        lines[0].to,
        Point {
            x: anchor.x + 10.0,
            y: anchor.y,
        },
        "tag leader end",
    );
    assert!(lines[0].dash.is_some());
    let quads = overlay_quads(&scene);
    assert_eq!(quads.len(), 2);
    let background = quads[0];
    let marker = quads[1];
    let expected_width = raw_width + 16.0;
    assert_close(background.rect.x, anchor.x + 10.0, "tag background left");
    assert_close(background.rect.y, anchor.y - 10.0, "tag background top");
    assert_close(
        background.rect.width,
        expected_width,
        "tag background width",
    );
    assert_close(background.rect.height, 20.0, "tag background height");
    assert_close(background.corner_radius, 4.0, "tag corner radius");
    assert_eq!(background.color, dark.series_palette[5]);
    assert_close(marker.rect.width, 6.0, "tag marker diameter");
    assert_close(marker.rect.x + 3.0, anchor.x, "tag marker x");
    assert_close(marker.rect.y + 3.0, anchor.y, "tag marker y");
    let texts = overlay_texts(&scene);
    assert_eq!(texts.len(), 1);
    let tag_text = &texts[0];
    assert_eq!(tag_text.text, "Text");
    assert_eq!(tag_text.size, OVERLAY_TEXT_FONT_SIZE);
    assert_eq!(
        tag_text.color, dark.bg,
        "tag text uses chart background for contrast"
    );
    assert_close(
        tag_text.pos.x,
        background.rect.x + expected_width / 2.0,
        "tag text center",
    );
    assert_close(tag_text.pos.y, anchor.y, "tag text center y");
    assert!(!style.fill, "tag paints its pill even when fill=false");
    assert!(!style.show_labels, "text kinds ignore show_labels");

    let (light_scene, light_count) = frame.build(std::slice::from_ref(&tag), None, &light);
    assert_eq!(light_count, count);
    let light_background = overlay_quads(&light_scene)[0];
    let light_text = overlay_texts(&light_scene)[0].clone();
    assert_eq!(light_background.color, light.series_palette[5]);
    assert_eq!(light_text.color, light.bg);
    assert_close(
        light_text.pos.x,
        tag_text.pos.x,
        "theme switch keeps tag geometry",
    );
    assert_close(
        light_text.pos.y,
        tag_text.pos.y,
        "theme switch keeps tag geometry",
    );
}

#[test]
fn text_layout_clamps_inside_plot_and_skips_offscale_or_unfittable_boxes() {
    let theme = Theme::dark();
    let frame = Frame::new();
    let edge = frame.point(28.0, 5.0);
    let edge_screen = frame.screen(edge);
    assert!(edge_screen.x > 360.0 && edge_screen.y > 180.0);
    let annotation = overlay(91, OverlayKind::SimpleAnnotation, [edge]).with_text("盘前高点");
    let (scene, count) = frame.build(std::slice::from_ref(&annotation), None, &theme);
    let width = 4.0 * OVERLAY_TEXT_FONT_SIZE + 8.0; // four wide CJK characters
    assert_eq!(count, 3);
    let text = overlay_texts(&scene)[0].clone();
    assert_close(
        text.pos.x,
        edge_screen.x - 10.0 - width / 2.0,
        "near-right box flips left",
    );
    assert_close(
        text.pos.y,
        frame.plot.bottom() - 4.0 - 10.0,
        "near-bottom box clamps up",
    );
    let leader = overlay_lines(&scene)[0];
    assert_point_close(leader.from, edge_screen, "clamped leader starts at anchor");
    assert_close(
        leader.to.x,
        edge_screen.x - 10.0,
        "clamped leader ends on right box edge",
    );
    assert_close(leader.to.y, text.pos.y, "clamped leader meets box center");
    assert!(text.pos.x - width / 2.0 >= frame.plot.left() + 4.0 - 1e-9);
    assert!(text.pos.y - 10.0 >= frame.plot.top() + 4.0 - 1e-9);
    assert!(text.pos.y + 10.0 <= frame.plot.bottom() - 4.0 + 1e-9);

    let offscreen =
        overlay(92, OverlayKind::SimpleTag, [frame.point(50.0, 50.0)]).with_text("Text");
    let offscreen_screen = frame.screen(offscreen.anchors[0]);
    assert!(!(offscreen_screen.x >= frame.plot.left() && offscreen_screen.x <= frame.plot.right()));
    let (scene, count) = frame.build(std::slice::from_ref(&offscreen), None, &theme);
    assert_eq!(count, 0, "offscreen anchor paints no label body");
    assert!(scene.prims.is_empty());
    assert_eq!(
        frame.hit(
            std::slice::from_ref(&offscreen),
            Some(offscreen.id),
            Point { x: 200.0, y: 100.0 }
        ),
        None
    );

    let long = overlay(93, OverlayKind::SimpleAnnotation, [frame.point(12.0, 50.0)])
        .with_text("字".repeat(OVERLAY_TEXT_MAX_CHARS));
    assert_eq!(long.validate(), Ok(()));
    let (scene, count) = frame.build(std::slice::from_ref(&long), None, &theme);
    assert_eq!(
        count, 0,
        "a valid max-length text wider than the plot is skipped safely"
    );
    assert!(scene.prims.is_empty());
    let anchor = frame.screen(long.anchors[0]);
    assert_eq!(
        frame.hit(std::slice::from_ref(&long), None, anchor),
        None,
        "no body when the label box cannot fit"
    );
    assert_eq!(
        frame.hit(std::slice::from_ref(&long), Some(long.id), anchor),
        Some(OverlayHit {
            id: long.id,
            part: OverlayPart::Handle(0)
        }),
        "selected anchor handle still exists independently of omitted text body"
    );

    let mut hidden = annotation.clone();
    hidden.visible = false;
    let (scene, count) = frame.build(std::slice::from_ref(&hidden), None, &theme);
    assert_eq!(count, 0);
    assert!(scene.prims.is_empty());
}

#[test]
fn textual_body_hit_covers_boxes_anchor_tolerance_handles_lock_and_visibility() {
    let frame = Frame::new();
    let theme = Theme::dark();
    let anchor_data = frame.point(12.0, 50.0);
    let anchor = frame.screen(anchor_data);
    for kind in [OverlayKind::SimpleAnnotation, OverlayKind::SimpleTag] {
        let mut item = overlay(95, kind, [anchor_data]).with_text("Text");
        let (scene, _) = frame.build(std::slice::from_ref(&item), None, &theme);
        let text_center = overlay_texts(&scene)[0].pos;
        let body = Some(OverlayHit {
            id: item.id,
            part: OverlayPart::Body,
        });
        assert_eq!(
            frame.hit(std::slice::from_ref(&item), None, text_center),
            body,
            "{kind:?} text box body"
        );
        assert_eq!(
            frame.hit(std::slice::from_ref(&item), Some(item.id), text_center),
            body,
            "{kind:?} box hit outside handle radius"
        );
        assert_eq!(
            frame.hit(std::slice::from_ref(&item), None, anchor),
            body,
            "{kind:?} anchor body"
        );
        let edge = Point {
            x: anchor.x + 6.0,
            y: anchor.y,
        };
        assert_eq!(
            frame.hit(std::slice::from_ref(&item), None, edge),
            body,
            "{kind:?} 6px anchor tolerance inclusive"
        );
        let gap = Point {
            x: anchor.x + 6.01,
            y: anchor.y,
        };
        assert_eq!(
            frame.hit(std::slice::from_ref(&item), None, gap),
            None,
            "{kind:?} gap beyond tolerance is empty"
        );
        let outside = Point {
            x: text_center.x + 120.0,
            y: text_center.y,
        };
        assert_eq!(
            frame.hit(std::slice::from_ref(&item), None, outside),
            None,
            "{kind:?} outside box"
        );
        assert_eq!(
            frame.hit(std::slice::from_ref(&item), Some(item.id), anchor),
            Some(OverlayHit {
                id: item.id,
                part: OverlayPart::Handle(0)
            }),
            "{kind:?} selected handle wins at anchor"
        );
        item.locked = true;
        assert_eq!(
            frame.hit(std::slice::from_ref(&item), Some(item.id), anchor),
            body,
            "{kind:?} locked still hits body"
        );
        assert_eq!(
            frame.hit(std::slice::from_ref(&item), Some(item.id), text_center),
            body
        );
        item.visible = false;
        assert_eq!(
            frame.hit(std::slice::from_ref(&item), Some(item.id), text_center),
            None
        );
        assert_eq!(
            frame.hit(std::slice::from_ref(&item), Some(item.id), anchor),
            None
        );
    }
}
