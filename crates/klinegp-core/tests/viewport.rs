//! P1.2 视口与坐标换算验收测试（规格 §4.7 V1–V6、V9）。

use klinegp_core::geometry::Rect;
use klinegp_core::scale::{
    DEFAULT_BAR_WIDTH, DEFAULT_RIGHT_PADDING_RATIO, MAX_BAR_WIDTH, MAX_LEFT_BLANK_RATIO,
    MIN_BAR_WIDTH, VISIBLE_OVERSCAN_BARS, Viewport, auto_follow_right, clamp_viewport, index_to_x,
    visible_range, x_to_index, zoom_at,
};
use proptest::prelude::*;

const PLOTS: [Rect; 4] = [
    Rect::new(0.0, 0.0, 1000.0, 600.0),
    Rect::new(17.5, 40.25, 1290.0, 720.5),
    Rect::new(200.0, 100.0, 300.0, 180.0),
    Rect::new(0.0, 0.0, 1290.0, 800.0),
];

const BAR_WIDTHS: [f64; 4] = [0.2, 1.0, 5.0, 40.0];
const RIGHTS: [f64; 3] = [0.0, 1234.5, 999_999.5];

fn vp(right: f64, bar_width: f64) -> Viewport {
    Viewport {
        right,
        bar_width,
        right_padding_ratio: DEFAULT_RIGHT_PADDING_RATIO,
    }
}

#[test]
fn constants_and_default_match_spec() {
    assert_eq!(DEFAULT_BAR_WIDTH, 8.0);
    assert_eq!(MIN_BAR_WIDTH, 0.001);
    assert_eq!(MAX_BAR_WIDTH, 64.0);
    assert_eq!(DEFAULT_RIGHT_PADDING_RATIO, 0.08);
    assert_eq!(MAX_LEFT_BLANK_RATIO, 0.30);
    assert_eq!(VISIBLE_OVERSCAN_BARS, 1);
    assert_eq!(
        Viewport::default(),
        Viewport {
            right: 0.0,
            bar_width: 8.0,
            right_padding_ratio: 0.08,
        }
    );
}

// V1: bar_width x right x plot 矩阵 + 多个 index 的往返。
#[test]
fn round_trip_matrix() {
    for &bw in &BAR_WIDTHS {
        for &right in &RIGHTS {
            for &plot in &PLOTS {
                let view = vp(right, bw);
                let n_vis = plot.width / bw;
                let indices = [
                    right - 0.0,
                    right - 0.37,
                    right - 1.0,
                    right - 5.5_f64.min(n_vis * 0.25),
                    right - n_vis * 0.5,
                    right - n_vis + 0.2,
                ];
                for index in indices {
                    let x = index_to_x(&view, index, plot);
                    let back = x_to_index(&view, x, plot);
                    assert!(
                        (back - index).abs() < 1e-6,
                        "bw={bw} right={right} plot={plot:?} index={index} back={back}"
                    );
                }
            }
        }
    }
}

// V2: plot 内 x 的反向往返。
#[test]
fn round_trip_reverse() {
    for &bw in &BAR_WIDTHS {
        for &right in &RIGHTS {
            for &plot in &PLOTS {
                let view = vp(right, bw);
                for frac in [0.1, 0.25, 0.5, 0.75, 0.9, 0.99] {
                    let x = plot.left() + frac * plot.width;
                    let index = x_to_index(&view, x, plot);
                    let back = index_to_x(&view, index, plot);
                    assert!(
                        (back - x).abs() < 1e-6,
                        "bw={bw} right={right} plot={plot:?} x={x} back={back}"
                    );
                }
                // 右缘内侧 0.5 px。
                let x = plot.right() - 0.5;
                let back = index_to_x(&view, x_to_index(&view, x, plot), plot);
                assert!((back - x).abs() < 1e-6);
            }
        }
    }
}

// V3: zoom 锚点不变量（未 clamp 的 zoom_at 输出）。
#[test]
fn zoom_anchor_invariant() {
    for &plot in &PLOTS {
        for &bw in &BAR_WIDTHS {
            for &right in &[100.0, 1234.5, 999_999.5] {
                let view = vp(right, bw);
                let anchors = [
                    plot.left() + 0.1 * plot.width,
                    plot.left() + 0.25 * plot.width,
                    plot.left() + 0.5 * plot.width,
                    plot.left() + 0.9 * plot.width,
                    plot.right() - 0.5,
                ];
                for &anchor_x in &anchors {
                    for &factor in &[0.5, 1.0, 2.0, 1.25] {
                        let zoomed = zoom_at(&view, anchor_x, factor, plot);
                        let before = x_to_index(&view, anchor_x, plot);
                        let after = x_to_index(&zoomed, anchor_x, plot);
                        assert!(
                            (after - before).abs() < 1e-6,
                            "bw={bw} right={right} plot={plot:?} anchor={anchor_x} factor={factor} before={before} after={after}"
                        );
                        assert!(
                            zoomed.bar_width >= MIN_BAR_WIDTH && zoomed.bar_width <= MAX_BAR_WIDTH
                        );
                        assert!(zoomed.right.is_finite());
                        assert_eq!(zoomed.right_padding_ratio, view.right_padding_ratio);
                    }
                }
            }
        }
    }
}

#[test]
fn zoom_at_clamps_bar_width_and_rejects_invalid_factor() {
    // factor > 1 放大（bar_width 增大），< 1 缩小。
    let plot = PLOTS[0];
    let base = vp(100.0, 8.0);
    let zoom_in = zoom_at(&base, 500.0, 2.0, plot);
    assert!((zoom_in.bar_width - 16.0).abs() < 1e-12);
    let zoom_out = zoom_at(&base, 500.0, 0.5, plot);
    assert!((zoom_out.bar_width - 4.0).abs() < 1e-12);

    // 超上界/下界：bar_width 钳到 [MIN, MAX]，锚点仍成立。
    let high = zoom_at(&vp(100.0, 50.0), 300.0, 10.0, plot);
    assert_eq!(high.bar_width, MAX_BAR_WIDTH);
    let low = zoom_at(&vp(100.0, 0.002), 300.0, 0.1, plot);
    assert_eq!(low.bar_width, MIN_BAR_WIDTH);
    let anchor_before = x_to_index(&vp(100.0, 0.002), 300.0, plot);
    let anchor_after = x_to_index(&low, 300.0, plot);
    assert!((anchor_after - anchor_before).abs() < 1e-6);

    // 非法 factor 或非法原 bar_width：原样返回。
    for factor in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(zoom_at(&base, 500.0, factor, plot), base);
    }
    for bw in [0.0, -1.0, f64::INFINITY, f64::NEG_INFINITY] {
        let bad = vp(100.0, bw);
        assert_eq!(zoom_at(&bad, 500.0, 2.0, plot), bad);
    }
    let nan_bw = vp(100.0, f64::NAN);
    let out = zoom_at(&nan_bw, 500.0, 2.0, plot);
    assert_eq!(out.right, nan_bw.right);
    assert!(out.bar_width.is_nan());
    assert_eq!(out.right_padding_ratio, nan_bw.right_padding_ratio);
}

// V4: clamp 上下界、空序列、单根、NaN right、bar_width/ratio clamp。
#[test]
fn clamp_boundaries() {
    let plot_width: f64 = 1000.0;

    // 数据充足：len=1000, bw=5 => n_vis=200, max=999+16=1015, min=min(140,1015)=140。
    let n_vis = plot_width / 5.0;
    let max_right = 999.0 + 0.08 * n_vis;
    let min_right = ((1.0 - MAX_LEFT_BLANK_RATIO) * n_vis).min(max_right);
    assert!((max_right - 1015.0).abs() < 1e-12);
    assert!((min_right - 140.0).abs() < 1e-12);

    // 上界。
    let c = clamp_viewport(vp(5000.0, 5.0), 1000, plot_width);
    assert!((c.right - max_right).abs() < 1e-9);
    // 下界。
    let c = clamp_viewport(vp(-50.0, 5.0), 1000, plot_width);
    assert!((c.right - min_right).abs() < 1e-9);
    // 中间不动。
    let c = clamp_viewport(vp(500.0, 5.0), 1000, plot_width);
    assert_eq!(c.right, 500.0);
    // NaN / 无穷 right 落到 max_right。
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let c = clamp_viewport(vp(bad, 5.0), 1000, plot_width);
        assert_eq!(c.right, max_right);
    }

    // 空序列：right=0，其它字段仍被归一化。
    let c = clamp_viewport(vp(123.0, 5.0), 0, plot_width);
    assert_eq!(c.right, 0.0);
    // 非法 plot_width：right=0。
    for bad_width in [0.0, -100.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let c = clamp_viewport(vp(123.0, 5.0), 100, bad_width);
        assert_eq!(c.right, 0.0, "plot_width={bad_width}");
    }

    // 单根：min=max=0 + r*N_vis = 0.08 * (plot_width / bw)。
    for (len, bw) in [(1usize, 8.0), (1, 5.0)] {
        let n_vis = plot_width / bw;
        let expected = 0.08 * n_vis;
        for right in [-1e9, 0.0, expected, 1e9, f64::NAN] {
            let c = clamp_viewport(vp(right, bw), len, plot_width);
            assert!((c.right - expected).abs() < 1e-9, "right={right}");
        }
        let min_expected = ((1.0 - MAX_LEFT_BLANK_RATIO) * n_vis).min(expected);
        assert!((min_expected - expected).abs() < 1e-12);
    }

    // 数据不足以填屏：min_right == max_right，贴右。
    let bw = 8.0;
    let n_vis = plot_width / bw;
    let max_right = 2.0 + 0.08 * n_vis;
    let min_right = ((1.0 - MAX_LEFT_BLANK_RATIO) * n_vis).min(max_right);
    assert_eq!(min_right, max_right);
    for right in [-1e9, 0.0, 50.0, 1e9] {
        let c = clamp_viewport(vp(right, bw), 3, plot_width);
        assert!((c.right - max_right).abs() < 1e-9);
    }

    // bar_width clamp 到 [0.001, 64]；非有限回落默认值。
    let c = clamp_viewport(vp(10.0, 1e-9), 100, plot_width);
    assert_eq!(c.bar_width, MIN_BAR_WIDTH);
    let c = clamp_viewport(vp(10.0, 1000.0), 100, plot_width);
    assert_eq!(c.bar_width, MAX_BAR_WIDTH);
    let c = clamp_viewport(vp(10.0, 0.0), 100, plot_width);
    assert_eq!(c.bar_width, MIN_BAR_WIDTH);
    let c = clamp_viewport(vp(10.0, -5.0), 100, plot_width);
    assert_eq!(c.bar_width, MIN_BAR_WIDTH);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let c = clamp_viewport(vp(10.0, bad), 100, plot_width);
        assert_eq!(c.bar_width, DEFAULT_BAR_WIDTH);
    }

    // right_padding_ratio clamp 到 [0,1]；非有限回落默认 0.08。
    let c = clamp_viewport(
        Viewport {
            right: 10.0,
            bar_width: 8.0,
            right_padding_ratio: -1.0,
        },
        100,
        plot_width,
    );
    assert_eq!(c.right_padding_ratio, 0.0);
    let c = clamp_viewport(
        Viewport {
            right: 10.0,
            bar_width: 8.0,
            right_padding_ratio: 2.0,
        },
        100,
        plot_width,
    );
    assert_eq!(c.right_padding_ratio, 1.0);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let c = clamp_viewport(
            Viewport {
                right: 10.0,
                bar_width: 8.0,
                right_padding_ratio: bad,
            },
            100,
            plot_width,
        );
        assert_eq!(c.right_padding_ratio, DEFAULT_RIGHT_PADDING_RATIO);
    }

    // ratio=0 时上界为 len-1。
    let c = clamp_viewport(
        Viewport {
            right: 1e6,
            bar_width: 5.0,
            right_padding_ratio: 0.0,
        },
        1000,
        plot_width,
    );
    assert!((c.right - 999.0).abs() < 1e-9);

    // 极大 bar_width 下 n_vis 很小也不会 panic 或产生 nan。
    let c = clamp_viewport(vp(f64::NAN, 1e300), 100, plot_width);
    assert_eq!(c.bar_width, MAX_BAR_WIDTH);
    assert!(c.right.is_finite());
}

// V5: 自动跟随位置。
#[test]
fn auto_follow_position() {
    // 空数据返回 0。
    assert_eq!(auto_follow_right(0, 8.0, 1000.0, 0.08), 0.0);

    for &len in &[1usize, 2, 50, 1000, 100_000] {
        for &bw in &[0.2, 1.0, 5.0, 8.0, 40.0] {
            for &plot_width in &[300.0, 1000.0, 1290.0, 999.5] {
                for &ratio in &[0.0, 0.08, 0.25, 1.0] {
                    let follow = auto_follow_right(len, bw, plot_width, ratio);
                    let clamped = clamp_viewport(
                        Viewport {
                            right: f64::NAN,
                            bar_width: bw,
                            right_padding_ratio: ratio,
                        },
                        len,
                        plot_width,
                    );
                    assert!(
                        (follow - clamped.right).abs() < 1e-9,
                        "len={len} bw={bw} w={plot_width} ratio={ratio} follow={follow} clamped={}",
                        clamped.right
                    );

                    let plot = Rect::new(17.5, 40.25, plot_width, 500.0);
                    let last_center = index_to_x(&clamped, (len - 1) as f64, plot);
                    let distance_to_right_edge = plot.right() - last_center;
                    assert!(
                        (distance_to_right_edge - ratio * plot.width).abs() < 1e-6,
                        "len={len} bw={bw} w={plot_width} ratio={ratio} dist={distance_to_right_edge}"
                    );
                }
            }
        }
    }

    // 向前拖（right 变小）后仍不超过 max_right。
    let max_right = auto_follow_right(1000, 5.0, 1000.0, 0.08);
    let dragged = clamp_viewport(vp(500.0, 5.0), 1000, 1000.0);
    assert_eq!(dragged.right, 500.0);
    assert!(dragged.right <= max_right);
    // 向右拖过头被压回 max_right。
    let over = clamp_viewport(vp(max_right + 100.0, 5.0), 1000, 1000.0);
    assert!((over.right - max_right).abs() < 1e-9);
}

// V6: visible_range 相交范围 + 每侧 1 根 overscan。
#[test]
fn visible_range_overscan() {
    let plot = Rect::new(17.5, 40.0, 100.0, 300.0);
    let view = vp(100.5, 5.0);
    // n_vis=20, left=80.5; start=floor(80.5)-1=79; end=ceil(100.5)+1=102。
    assert_eq!(visible_range(&view, plot, 1000), 79..102);
    // 总上界截断。
    assert_eq!(visible_range(&view, plot, 90), 79..90);
    let r = visible_range(&view, plot, 50);
    assert!(r.is_empty());
    assert_eq!(r, 50..50);
    // 空数据。
    assert_eq!(visible_range(&view, plot, 0), 0..0);

    // 左边界：right 靠近 0，start 饱和到 0，end 仍含 overscan。
    let leftish = vp(0.5, 5.0);
    // n_vis=20,left=-19.5; start=0; end=ceil(0.5)+1=2。
    assert_eq!(visible_range(&leftish, plot, 1000), 0..2);

    // 右边界外（right 超过 total）与右端饱和。
    let far = vp(500.0, 5.0);
    // start=floor(480)-1=479, end=ceil(500)+1=501 -> min total。
    assert_eq!(visible_range(&far, plot, 1000), 479..501);
    assert_eq!(visible_range(&far, plot, 490), 479..490);
    // total=480：最后一根 479 落在 overscan 内，范围 479..480。
    assert_eq!(visible_range(&far, plot, 480), 479..480);
    // total=479：起点被截断到 479，与终点相等 => 空区间。
    let end = visible_range(&far, plot, 479);
    assert!(end.is_empty());
    assert_eq!(end, 479..479);

    // 非法 plot / 非法 viewport 返回空。
    for bad_plot in [
        Rect::new(0.0, 0.0, 0.0, 100.0),
        Rect::new(0.0, 0.0, 100.0, 0.0),
        Rect::new(0.0, 0.0, -10.0, 100.0),
        Rect::new(0.0, 0.0, 100.0, -10.0),
        Rect::new(f64::NAN, 0.0, 100.0, 100.0),
        Rect::new(0.0, 0.0, f64::INFINITY, 100.0),
    ] {
        assert_eq!(visible_range(&view, bad_plot, 1000), 0..0);
    }
    for bw in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(visible_range(&vp(100.0, bw), plot, 1000), 0..0);
    }
    for right in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(visible_range(&vp(right, 5.0), plot, 1000), 0..0);
    }

    // 覆盖所有与 plot 相交的 bar，且范围总在 [0,total] 内。
    let view = vp(100.3, 3.7);
    let plot = Rect::new(50.0, 10.0, 120.0, 200.0);
    let total = 200usize;
    let range = visible_range(&view, plot, total);
    assert!(range.start <= range.end && range.end <= total);
    for i in 0..total {
        let x = index_to_x(&view, i as f64, plot);
        // bar 占 [x-bw/2, x+bw/2]，与 plot 相交即中心在 [left-bw/2, right+bw/2]。
        let intersects =
            x >= plot.left() - view.bar_width / 2.0 && x <= plot.right() + view.bar_width / 2.0;
        if intersects {
            assert!(range.contains(&i), "bar {i} x={x} should be in {range:?}");
        }
    }
    // 每侧至少覆盖到第一个/最后一个相交 bar 的相邻一根（不越界时）。
    let first = (0..total)
        .find(|&i| {
            let x = index_to_x(&view, i as f64, plot);
            x >= plot.left() - view.bar_width / 2.0 && x <= plot.right() + view.bar_width / 2.0
        })
        .expect("at least one visible bar");
    let last = (0..total)
        .rev()
        .find(|&i| {
            let x = index_to_x(&view, i as f64, plot);
            x >= plot.left() - view.bar_width / 2.0 && x <= plot.right() + view.bar_width / 2.0
        })
        .expect("at least one visible bar");
    assert!(range.start <= first.saturating_sub(VISIBLE_OVERSCAN_BARS));
    assert!(range.end >= (last + VISIBLE_OVERSCAN_BARS + 1).min(total));
}

// V9: 有限随机 viewport/plot/len 不 panic；clamp 后 right 在界内；往返在容差内。
proptest! {
    #[test]
    fn proptest_clamp_and_roundtrip(
        right in -1.0e7f64..1.0e7,
        bar_width in -100.0f64..200.0,
        ratio in -1.0f64..2.0,
        series_len in 0usize..2000,
        plot_width in 0.0f64..5000.0,
        plot_x in -1000.0f64..1000.0,
        plot_y in -1000.0f64..1000.0,
        plot_w in 0.001f64..5000.0,
        plot_h in 0.001f64..5000.0,
        x_frac in 0.0f64..1.0,
    ) {
        let input = Viewport { right, bar_width, right_padding_ratio: ratio };
        let c = clamp_viewport(input, series_len, plot_width);
        prop_assert!(c.bar_width.is_finite());
        prop_assert!(c.bar_width >= MIN_BAR_WIDTH && c.bar_width <= MAX_BAR_WIDTH);
        prop_assert!(c.right_padding_ratio.is_finite());
        prop_assert!(c.right_padding_ratio >= 0.0 && c.right_padding_ratio <= 1.0);
        if series_len == 0 || plot_width <= 0.0 {
            prop_assert_eq!(c.right, 0.0);
        } else {
            let n_vis = plot_width / c.bar_width;
            let max_right = (series_len - 1) as f64 + c.right_padding_ratio * n_vis;
            let min_right = ((1.0 - MAX_LEFT_BLANK_RATIO) * n_vis).min(max_right);
            prop_assert!(c.right.is_finite());
            prop_assert!(c.right >= min_right - 1e-9);
            prop_assert!(c.right <= max_right + 1e-9);

            let plot = Rect::new(plot_x, plot_y, plot_w, plot_h);
            let index = c.right - x_frac * n_vis;
            let x = index_to_x(&c, index, plot);
            let back = x_to_index(&c, x, plot);
            prop_assert!((back - index).abs() < 1e-6, "index={} back={} diff={}", index, back, (back - index).abs());
        }
    }

    #[test]
    fn proptest_zoom_anchor_preserved(
        right in -1.0e5f64..1.0e6,
        bar_width in 0.01f64..100.0,
        ratio in 0.0f64..1.0,
        anchor_x in 0.0f64..1290.0,
        factor in 0.01f64..100.0,
    ) {
        let plot = Rect::new(17.5, 40.25, 1290.0, 720.5);
        let view = Viewport { right, bar_width, right_padding_ratio: ratio };
        let zoomed = zoom_at(&view, anchor_x, factor, plot);
        prop_assert!(zoomed.bar_width.is_finite());
        prop_assert!(zoomed.bar_width >= MIN_BAR_WIDTH && zoomed.bar_width <= MAX_BAR_WIDTH);
        let before = x_to_index(&view, anchor_x, plot);
        let after = x_to_index(&zoomed, anchor_x, plot);
        prop_assert!((after - before).abs() < 1e-6 * (1.0 + before.abs()), "before={} after={}", before, after);
    }
}
