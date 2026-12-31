//! Task 6：框选命中几何覆盖全部 Overlay 类型与可见/锁定边界。

use klinegp_core::{
    Bar, DataPoint, Overlay, OverlayId, OverlayKind, Period, Point, PriceScale, PriceScaleMode,
    Rect, Series, Viewport, index_to_x, price_to_y, select_overlays_in_rect,
};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn base_series() -> Series {
    let bars = (0..30).map(|index| {
        let close = 20.0 + index as f64 * 2.0;
        Bar {
            ts: BASE_TS + index as i64 * STEP,
            open: close - 0.5,
            high: close + 1.5,
            low: close - 1.5,
            close,
            volume: 100.0 + index as f64,
        }
    });
    Series::from_closed("MARQUEE", Period::Min1, bars).expect("valid test series")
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

    fn point(&self, index: f64, price: f64) -> DataPoint {
        DataPoint {
            time_ms: BASE_TS as f64 + index * STEP as f64,
            price,
        }
    }

    fn screen(&self, point: DataPoint) -> Point {
        let index = self
            .series
            .time_to_float_index(point.time_ms)
            .expect("time maps to index");
        Point {
            x: index_to_x(&self.viewport, index, self.plot),
            y: price_to_y(&self.price_scale, point.price, self.plot),
        }
    }

    fn select(&self, overlays: &[Overlay], rect: Rect) -> Vec<OverlayId> {
        select_overlays_in_rect(
            overlays,
            &self.series,
            &self.viewport,
            self.plot,
            &self.price_scale,
            rect,
        )
    }
}

#[test]
fn marquee_selects_intersecting_visible_geometry() {
    let frame = Frame::new();
    let cases: Vec<(OverlayKind, Vec<DataPoint>, Rect, Rect)> = vec![
        (
            OverlayKind::TrendLine,
            vec![frame.point(5.0, 50.0), frame.point(15.0, 50.0)],
            Rect::new(180.0, 90.0, 40.0, 20.0),
            Rect::new(300.0, 20.0, 40.0, 30.0),
        ),
        (
            OverlayKind::Ray,
            vec![frame.point(5.0, 50.0), frame.point(10.0, 50.0)],
            Rect::new(280.0, 90.0, 40.0, 20.0),
            Rect::new(20.0, 90.0, 40.0, 20.0),
        ),
        (
            OverlayKind::HorizontalLine,
            vec![frame.point(5.0, 50.0)],
            Rect::new(280.0, 90.0, 40.0, 20.0),
            Rect::new(280.0, 150.0, 40.0, 20.0),
        ),
        (
            OverlayKind::VerticalLine,
            vec![frame.point(10.0, 50.0)],
            Rect::new(190.0, 150.0, 20.0, 30.0),
            Rect::new(300.0, 150.0, 40.0, 30.0),
        ),
        (
            OverlayKind::Rect,
            vec![frame.point(5.0, 20.0), frame.point(15.0, 80.0)],
            Rect::new(180.0, 90.0, 40.0, 20.0),
            Rect::new(300.0, 150.0, 40.0, 30.0),
        ),
        (
            OverlayKind::Fibonacci,
            vec![frame.point(5.0, 20.0), frame.point(15.0, 80.0)],
            Rect::new(190.0, 95.0, 20.0, 10.0),
            Rect::new(300.0, 150.0, 40.0, 30.0),
        ),
        (
            OverlayKind::FibRetracement,
            vec![frame.point(5.0, 20.0), frame.point(15.0, 80.0)],
            Rect::new(190.0, 95.0, 20.0, 10.0),
            Rect::new(300.0, 150.0, 40.0, 30.0),
        ),
        (
            OverlayKind::HorizontalRay,
            vec![frame.point(5.0, 50.0), frame.point(10.0, 50.0)],
            Rect::new(280.0, 90.0, 40.0, 20.0),
            Rect::new(20.0, 90.0, 40.0, 20.0),
        ),
        (
            OverlayKind::HorizontalSegment,
            vec![frame.point(5.0, 50.0), frame.point(15.0, 60.0)],
            Rect::new(180.0, 90.0, 40.0, 20.0),
            Rect::new(300.0, 150.0, 40.0, 30.0),
        ),
        (
            OverlayKind::VerticalRay,
            vec![frame.point(10.0, 50.0), frame.point(12.0, 60.0)],
            Rect::new(190.0, 20.0, 20.0, 30.0),
            Rect::new(190.0, 130.0, 20.0, 30.0),
        ),
        (
            OverlayKind::VerticalSegment,
            vec![frame.point(10.0, 50.0), frame.point(12.0, 60.0)],
            Rect::new(190.0, 84.0, 20.0, 8.0),
            Rect::new(190.0, 140.0, 20.0, 20.0),
        ),
        (
            OverlayKind::StraightLine,
            vec![frame.point(5.0, 20.0), frame.point(15.0, 80.0)],
            Rect::new(190.0, 90.0, 20.0, 20.0),
            Rect::new(20.0, 20.0, 40.0, 30.0),
        ),
        (
            OverlayKind::PriceLine,
            vec![frame.point(5.0, 50.0)],
            Rect::new(280.0, 90.0, 40.0, 20.0),
            Rect::new(280.0, 150.0, 40.0, 20.0),
        ),
        (
            OverlayKind::ParallelChannel,
            vec![
                frame.point(5.0, 30.0),
                frame.point(15.0, 60.0),
                frame.point(5.0, 60.0),
            ],
            Rect::new(190.0, 105.0, 20.0, 10.0),
            Rect::new(300.0, 140.0, 40.0, 30.0),
        ),
        (
            OverlayKind::ParallelStraightLine,
            vec![
                frame.point(5.0, 30.0),
                frame.point(15.0, 60.0),
                frame.point(5.0, 60.0),
            ],
            Rect::new(190.0, 105.0, 20.0, 10.0),
            Rect::new(300.0, 140.0, 40.0, 30.0),
        ),
        (
            OverlayKind::Brush,
            vec![
                frame.point(5.0, 50.0),
                frame.point(12.0, 50.0),
                frame.point(15.0, 50.0),
            ],
            Rect::new(170.0, 90.0, 30.0, 20.0),
            Rect::new(300.0, 150.0, 40.0, 30.0),
        ),
        (
            OverlayKind::SimpleAnnotation,
            vec![frame.point(5.0, 50.0)],
            Rect::new(165.0, 90.0, 25.0, 20.0),
            Rect::new(300.0, 150.0, 40.0, 30.0),
        ),
        (
            OverlayKind::SimpleTag,
            vec![frame.point(5.0, 50.0)],
            Rect::new(165.0, 90.0, 25.0, 20.0),
            Rect::new(300.0, 150.0, 40.0, 30.0),
        ),
    ];

    for (index, (kind, anchors, inside, outside)) in cases.into_iter().enumerate() {
        let id = OverlayId(index as u32 + 1);
        let overlay = Overlay::new(id, kind, anchors.clone()).expect("overlay validates");
        assert_eq!(
            frame.select(std::slice::from_ref(&overlay), inside),
            vec![id],
            "{kind:?}: intersecting visible geometry should select"
        );

        let first = frame.screen(anchors[0]);
        let anchor_only = Rect::new(first.x - 2.0, first.y - 2.0, 4.0, 4.0);
        assert_eq!(
            frame.select(std::slice::from_ref(&overlay), anchor_only),
            vec![id],
            "{kind:?}: anchor inside rectangle should select"
        );
        assert!(
            frame
                .select(std::slice::from_ref(&overlay), outside)
                .is_empty(),
            "{kind:?}: unrelated rectangle must not select"
        );

        let mut hidden = overlay.clone();
        hidden.visible = false;
        assert!(
            frame.select(&[hidden], inside).is_empty(),
            "{kind:?}: hidden objects never participate"
        );

        let mut locked = overlay.clone();
        locked.locked = true;
        assert_eq!(
            frame.select(&[locked], inside),
            vec![id],
            "{kind:?}: locked objects may be selected"
        );
    }
}

#[test]
fn marquee_returns_objects_in_drawing_order_and_respects_fill() {
    let frame = Frame::new();
    let a = Overlay::new(
        OverlayId(3),
        OverlayKind::HorizontalLine,
        [frame.point(5.0, 70.0)],
    )
    .expect("line 3");
    let b = Overlay::new(
        OverlayId(1),
        OverlayKind::HorizontalLine,
        [frame.point(5.0, 50.0)],
    )
    .expect("line 1");
    let c = Overlay::new(
        OverlayId(2),
        OverlayKind::HorizontalLine,
        [frame.point(5.0, 30.0)],
    )
    .expect("line 2");
    assert_eq!(
        frame.select(&[a, b, c], Rect::new(180.0, 50.0, 40.0, 100.0)),
        vec![OverlayId(3), OverlayId(1), OverlayId(2)],
        "result follows the input (drawing) order"
    );

    let interior = Rect::new(190.0, 121.0, 20.0, 6.0);
    for kind in [OverlayKind::Fibonacci, OverlayKind::FibRetracement] {
        let id = OverlayId(10);
        let mut fib = Overlay::new(id, kind, [frame.point(5.0, 20.0), frame.point(15.0, 80.0)])
            .expect("fib validates");
        fib.style.fill = false;
        assert!(
            frame
                .select(std::slice::from_ref(&fib), interior)
                .is_empty(),
            "{kind:?}: interior without fill and without a line is not selected"
        );
        fib.style.fill = true;
        assert_eq!(
            frame.select(&[fib], interior),
            vec![id],
            "{kind:?}: filled band covers interior rectangle"
        );
    }

    let channel_interior = Rect::new(190.0, 70.0, 20.0, 20.0);
    let mut channel = Overlay::new(
        OverlayId(20),
        OverlayKind::ParallelChannel,
        [
            frame.point(5.0, 30.0),
            frame.point(15.0, 60.0),
            frame.point(5.0, 60.0),
        ],
    )
    .expect("channel validates");
    channel.style.fill = true;
    assert_eq!(
        frame.select(std::slice::from_ref(&channel), channel_interior),
        vec![OverlayId(20)]
    );
    channel.style.fill = false;
    assert!(frame.select(&[channel], channel_interior).is_empty());

    let parallel = Overlay::new(
        OverlayId(21),
        OverlayKind::ParallelStraightLine,
        [
            frame.point(5.0, 30.0),
            frame.point(15.0, 60.0),
            frame.point(5.0, 60.0),
        ],
    )
    .expect("parallel lines validate");
    assert!(frame.select(&[parallel], channel_interior).is_empty());
}
