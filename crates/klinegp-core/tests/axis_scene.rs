//! P23 多轴刻度场景：每条已求解轴独立轴线、锚点与对齐；空轴列表保持旧右轴回退。

use klinegp_core::axis::PriceTick;
use klinegp_core::geometry::Rect;
use klinegp_core::input::PaneId;
use klinegp_core::layout::{
    ChartLayout, DEFAULT_PRICE_AXIS_WIDTH, DEFAULT_TIME_AXIS_HEIGHT, Pane, PaneKind, YAxis,
    YAxisId, YAxisSide, solve_layout, solve_y_axes,
};
use klinegp_core::scale::PriceScaleMode;
use klinegp_core::scene::{
    Layer, Prim, SceneBuilder, TextAlign, build_pane_axes_with_y_axis_ticks,
};
use klinegp_core::theme::Theme;

const AVAILABLE: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);

fn tick(label: &str, y: f64) -> PriceTick {
    PriceTick {
        value: y,
        y,
        label: label.to_string(),
    }
}

fn axis(id: u32, side: YAxisSide, inside: bool) -> YAxis {
    let mode = if inside {
        PriceScaleMode::Linear
    } else {
        PriceScaleMode::Log
    };
    YAxis::new(YAxisId(id), side, mode).with_inside(inside)
}

fn layout(axes: Vec<YAxis>) -> ChartLayout {
    ChartLayout {
        panes: vec![Pane {
            id: PaneId(0),
            kind: PaneKind::Main,
            height_ratio: 1.0,
            y_axes: axes,
            indicators: vec![],
        }],
        x_axis_height: DEFAULT_TIME_AXIS_HEIGHT,
        y_axis_width: DEFAULT_PRICE_AXIS_WIDTH,
        gap: 0.0,
    }
}

#[test]
fn four_axes_draw_distinct_lines_and_side_specific_labels() {
    let layout = layout(vec![
        axis(0, YAxisSide::Right, false),
        axis(1, YAxisSide::Left, false),
        axis(2, YAxisSide::Left, true),
        axis(3, YAxisSide::Right, true),
    ]);
    let solved = solve_layout(&layout, AVAILABLE);
    let pane_axes = solve_y_axes(&layout, &solved);
    assert_eq!(pane_axes[0].axes.len(), 4);
    let ticks = vec![vec![
        vec![tick("R1", 10.0), tick("R2", 100.0)],
        vec![tick("L1", 20.0)],
        vec![tick("LI1", 30.0)],
        vec![tick("RI1", 40.0)],
    ]];
    let mut builder = SceneBuilder::new();
    let count = build_pane_axes_with_y_axis_ticks(
        &mut builder,
        &solved,
        &pane_axes,
        &ticks,
        &[],
        &Theme::dark(),
    );
    // 4 条竖轴 + 5 个刻度文本 + 底部时间轴线（无时间刻度）。
    assert_eq!(count, 10);
    let scene = builder.finish();
    assert_eq!(scene.prims.len(), count);

    let vertical_x = scene
        .prims
        .iter()
        .filter_map(|item| match &item.prim {
            Prim::Line { from, to, .. } if from.x == to.x && from.y == 0.0 && to.y == 572.0 => {
                Some(from.x)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    // 右外置主轴线在 plot 右边界 924；左外置在 plot 左边界 76；
    // 左内置线在 152（其带右边界）；右内置线在 848（其带左边界）。
    assert_eq!(vertical_x, vec![924.0, 76.0, 152.0, 848.0]);
    let horizontal = scene.prims.iter().find_map(|item| match &item.prim {
        Prim::Line { from, to, .. } if from.y == to.y && from.y == 572.0 => Some((from.x, to.x)),
        _ => None,
    });
    assert_eq!(
        horizontal,
        Some((76.0, 924.0)),
        "time axis spans the plot width"
    );

    let labels = scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Axis)
        .filter_map(|item| match &item.prim {
            Prim::Text {
                pos, text, align, ..
            } => Some((text.to_string(), pos.x, *align)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        labels,
        vec![
            ("R1".to_string(), 932.0, TextAlign::Left),
            ("R2".to_string(), 932.0, TextAlign::Left),
            ("L1".to_string(), 68.0, TextAlign::Right),
            ("LI1".to_string(), 84.0, TextAlign::Left),
            ("RI1".to_string(), 916.0, TextAlign::Right),
        ]
    );
    assert!(scene.prims.iter().all(|item| item.layer == Layer::Axis));
}

#[test]
fn empty_axis_list_falls_back_to_legacy_right_axis_using_first_tick_group() {
    let layout = layout(vec![]);
    let solved = solve_layout(&layout, AVAILABLE);
    let pane_axes = solve_y_axes(&layout, &solved);
    assert!(pane_axes[0].axes.is_empty());
    let ticks = vec![vec![vec![tick("OLD", 50.0)]]];
    let mut builder = SceneBuilder::new();
    let count = build_pane_axes_with_y_axis_ticks(
        &mut builder,
        &solved,
        &pane_axes,
        &ticks,
        &[],
        &Theme::dark(),
    );
    // 旧右轴竖线 + 1 个标签 + 时间轴线。
    assert_eq!(count, 3);
    let scene = builder.finish();
    let vertical = scene.prims.iter().find_map(|item| match &item.prim {
        Prim::Line { from, to, .. } if from.x == to.x && from.y == 0.0 && to.y == 572.0 => {
            Some(from.x)
        }
        _ => None,
    });
    assert_eq!(vertical, Some(1000.0));
    let label = scene.prims.iter().find_map(|item| match &item.prim {
        Prim::Text {
            pos, text, align, ..
        } => Some((text.to_string(), pos.x, *align)),
        _ => None,
    });
    assert_eq!(label, Some(("OLD".to_string(), 1008.0, TextAlign::Left)));
}
