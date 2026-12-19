//! P23 多 Y 轴模型：稳定轴 id、内外置几何、增删改与指标轴绑定。

use klinegp_core::geometry::Rect;
use klinegp_core::indicator::{
    IndicatorBinding, IndicatorId, IndicatorKey, IndicatorSet, default_analysis_indicators,
};
use klinegp_core::input::PaneId;
use klinegp_core::layout::{
    ChartLayout, DEFAULT_PRICE_AXIS_WIDTH, DEFAULT_TIME_AXIS_HEIGHT, Pane, PaneKind, YAxis,
    YAxisId, YAxisSide, solve_layout, solve_y_axes,
};
use klinegp_core::scale::PriceScaleMode;

const AVAILABLE: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
const PLOT_HEIGHT: f64 = 572.0;

fn axis(id: u32, side: YAxisSide, inside: bool, mode: PriceScaleMode) -> YAxis {
    YAxis::new(YAxisId(id), side, mode).with_inside(inside)
}

fn layout_with(panes_axes: Vec<Vec<YAxis>>) -> ChartLayout {
    let mut panes = Vec::new();
    for (index, axes) in panes_axes.into_iter().enumerate() {
        panes.push(Pane {
            id: PaneId(index as u32),
            kind: if index == 0 {
                PaneKind::Main
            } else {
                PaneKind::Volume
            },
            height_ratio: 1.0,
            y_axes: axes,
            indicators: vec![],
        });
    }
    ChartLayout {
        panes,
        x_axis_height: DEFAULT_TIME_AXIS_HEIGHT,
        y_axis_width: DEFAULT_PRICE_AXIS_WIDTH,
        gap: 0.0,
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect::new(x, y, width, height)
}

#[test]
fn y_axis_defaults_builder_and_copy_are_stable() {
    let default_axis = YAxis::default();
    assert_eq!(default_axis, YAxis::right_linear());
    assert_eq!(
        default_axis,
        YAxis::new(YAxisId::PRIMARY, YAxisSide::Right, PriceScaleMode::Linear)
    );
    assert_eq!(default_axis.id, YAxisId::PRIMARY);
    assert_eq!(default_axis.side, YAxisSide::Right);
    assert!(!default_axis.inside);
    assert_eq!(default_axis.mode, PriceScaleMode::Linear);
    let custom = axis(7, YAxisSide::Left, true, PriceScaleMode::Log);
    let copied = custom;
    assert_eq!(copied.id, YAxisId(7));
    assert_eq!(copied.side, YAxisSide::Left);
    assert!(copied.inside);
    assert_eq!(copied.mode, PriceScaleMode::Log);
}

#[test]
fn layout_axis_mutators_validate_ids_and_shift_primary_after_removal() {
    let mut layout = ChartLayout::single_main();
    let pane_id = PaneId(0);
    assert_eq!(layout.y_axes(pane_id).map(|axes| axes.len()), Some(1));
    assert_eq!(
        layout.y_axis(pane_id, YAxisId::PRIMARY).map(|axis| axis.id),
        Some(YAxisId::PRIMARY)
    );
    assert!(layout.pane(pane_id).is_some());
    assert!(layout.pane(PaneId(9)).is_none());
    assert!(layout.y_axes(PaneId(9)).is_none());
    assert!(layout.y_axis(pane_id, YAxisId(9)).is_none());

    let primary = axis(0, YAxisSide::Right, false, PriceScaleMode::Linear);
    assert!(
        !layout.add_y_axis(pane_id, primary),
        "duplicate id rejected"
    );
    let second = axis(1, YAxisSide::Left, false, PriceScaleMode::Log);
    assert!(layout.add_y_axis(pane_id, second));
    assert_eq!(layout.y_axes(pane_id).map(|axes| axes.len()), Some(2));
    assert_eq!(layout.y_axis(pane_id, YAxisId(1)), Some(&second));
    assert!(
        !layout.add_y_axis(PaneId(9), second),
        "unknown pane rejected"
    );

    let same = second;
    assert!(
        !layout.update_y_axis(pane_id, same),
        "unchanged update rejected"
    );
    let changes = axis(1, YAxisSide::Right, true, PriceScaleMode::Linear);
    assert!(layout.update_y_axis(pane_id, changes));
    assert_eq!(layout.y_axis(pane_id, YAxisId(1)), Some(&changes));
    assert!(!layout.update_y_axis(
        pane_id,
        axis(8, YAxisSide::Right, false, PriceScaleMode::Linear)
    ));
    assert!(!layout.remove_y_axis(pane_id, YAxisId(8)));

    assert!(layout.remove_y_axis(pane_id, YAxisId(0)));
    let remaining = layout.y_axes(pane_id).expect("pane still present");
    assert_eq!(remaining.len(), 1);
    assert_eq!(
        remaining[0].id,
        YAxisId(1),
        "next configured axis becomes primary"
    );
    assert_eq!(
        layout
            .pane(pane_id)
            .and_then(Pane::primary_y_axis)
            .map(|a| a.id),
        Some(YAxisId(1))
    );

    // 主轴移除后，未绑定（None）指标会由解析层跟随新的第一轴；旧 id 可追加为普通副轴。
    let re_added = axis(0, YAxisSide::Left, false, PriceScaleMode::Linear);
    assert!(layout.add_y_axis(pane_id, re_added));
    assert_eq!(layout.y_axes(pane_id).map(|axes| axes.len()), Some(2));
    assert_eq!(
        layout
            .pane(pane_id)
            .and_then(Pane::primary_y_axis)
            .map(|a| a.id),
        Some(YAxisId(1))
    );
    assert!(layout.remove_y_axis(pane_id, YAxisId(1)));
    assert!(layout.remove_y_axis(pane_id, YAxisId(0)));
    assert!(layout.y_axes(pane_id).is_some_and(<[YAxis]>::is_empty));
    assert_eq!(layout.pane(pane_id).and_then(Pane::primary_y_axis), None);
    assert!(layout.add_y_axis(pane_id, YAxis::right_linear()));
    assert_eq!(
        layout.pane(pane_id).and_then(Pane::primary_y_axis),
        Some(YAxis::right_linear())
    );
}

#[test]
fn external_and_inside_axes_solve_to_non_overlapping_rects() {
    let layout = layout_with(vec![vec![
        YAxis::right_linear(),
        axis(1, YAxisSide::Left, false, PriceScaleMode::Log),
        axis(2, YAxisSide::Right, false, PriceScaleMode::Linear),
        axis(3, YAxisSide::Right, true, PriceScaleMode::Linear),
        axis(4, YAxisSide::Left, true, PriceScaleMode::Linear),
    ]]);
    let solved = solve_layout(&layout, AVAILABLE);
    assert_eq!(solved.panes.len(), 1);
    let pane = &solved.panes[0];
    // 左 1 个外置轴 76px，右 2 个外置轴共 152px；两个 inside 轴不占绘图区宽度。
    assert_eq!(pane.left_axis, rect(0.0, 0.0, 76.0, PLOT_HEIGHT));
    assert_eq!(pane.plot, rect(76.0, 0.0, 772.0, PLOT_HEIGHT));
    assert_eq!(pane.price_axis, rect(848.0, 0.0, 152.0, PLOT_HEIGHT));
    assert_eq!(solved.x_axis, rect(76.0, PLOT_HEIGHT, 772.0, 28.0));

    let layouts = solve_y_axes(&layout, &solved);
    assert_eq!(layouts.len(), 1);
    let pane_axes = &layouts[0];
    assert_eq!(pane_axes.pane_id, PaneId(0));
    assert_eq!(pane_axes.axes.len(), 5);
    assert_eq!(
        pane_axes.primary_axis().map(|a| a.axis_id),
        Some(YAxisId::PRIMARY)
    );
    for (solved_axis, expected) in pane_axes.axes.iter().zip([
        (
            YAxisId::PRIMARY,
            YAxisSide::Right,
            false,
            rect(848.0, 0.0, 76.0, PLOT_HEIGHT),
        ),
        (
            YAxisId(1),
            YAxisSide::Left,
            false,
            rect(0.0, 0.0, 76.0, PLOT_HEIGHT),
        ),
        (
            YAxisId(2),
            YAxisSide::Right,
            false,
            rect(924.0, 0.0, 76.0, PLOT_HEIGHT),
        ),
        (
            YAxisId(3),
            YAxisSide::Right,
            true,
            rect(772.0, 0.0, 76.0, PLOT_HEIGHT),
        ),
        (
            YAxisId(4),
            YAxisSide::Left,
            true,
            rect(76.0, 0.0, 76.0, PLOT_HEIGHT),
        ),
    ]) {
        assert_eq!(
            (solved_axis.axis_id, solved_axis.side, solved_axis.inside),
            (expected.0, expected.1, expected.2)
        );
        assert_eq!(solved_axis.rect, expected.3, "axis {:?}", expected.0);
    }
    assert_eq!(pane_axes.axis(YAxisId(3)), pane_axes.axes.get(3));
    assert!(pane_axes.axis(YAxisId(99)).is_none());
    // 外置轴按轴带顺序排列且互不重叠，inside 轴完整落在 plot 内。
    for (i, a) in pane_axes.axes.iter().enumerate() {
        for b in pane_axes.axes.iter().skip(i + 1) {
            let overlaps_x =
                a.rect.x < b.rect.x + b.rect.width && b.rect.x < a.rect.x + a.rect.width;
            let overlaps_y =
                a.rect.y < b.rect.y + b.rect.height && b.rect.y < a.rect.y + a.rect.height;
            assert!(
                !(overlaps_x && overlaps_y) || (a.inside || b.inside),
                "external bands must not overlap"
            );
        }
        if a.inside {
            assert!(a.rect.left() >= pane.plot.left() && a.rect.right() <= pane.plot.right());
        }
    }
}

#[test]
fn single_external_axis_matches_legacy_geometry_and_inside_only_does_not_shrink_plot() {
    let single = layout_with(vec![vec![YAxis::right_linear()]]);
    let solved = solve_layout(&single, AVAILABLE);
    assert_eq!(solved.panes[0].plot, rect(0.0, 0.0, 924.0, PLOT_HEIGHT));
    assert_eq!(
        solved.panes[0].price_axis,
        rect(924.0, 0.0, 76.0, PLOT_HEIGHT)
    );
    let axes = solve_y_axes(&single, &solved);
    assert_eq!(axes[0].axes.len(), 1);
    assert_eq!(axes[0].axes[0].rect, solved.panes[0].price_axis);

    let inside = layout_with(vec![vec![axis(
        5,
        YAxisSide::Right,
        true,
        PriceScaleMode::Linear,
    )]]);
    let solved_inside = solve_layout(&inside, AVAILABLE);
    assert_eq!(
        solved_inside.panes[0].plot,
        rect(0.0, 0.0, 1000.0, PLOT_HEIGHT)
    );
    assert_eq!(
        solved_inside.panes[0].price_axis,
        rect(1000.0, 0.0, 0.0, PLOT_HEIGHT)
    );
    let inside_axes = solve_y_axes(&inside, &solved_inside);
    assert_eq!(inside_axes[0].axes[0].axis_id, YAxisId(5));
    assert!(inside_axes[0].axes[0].inside);
    assert_eq!(
        inside_axes[0].axes[0].rect,
        rect(924.0, 0.0, 76.0, PLOT_HEIGHT)
    );
}

#[test]
fn multiple_inside_axes_are_clamped_to_plot_and_empty_axes_stay_empty() {
    let pure_inside = layout_with(vec![vec![
        axis(1, YAxisSide::Left, true, PriceScaleMode::Linear),
        axis(2, YAxisSide::Left, true, PriceScaleMode::Linear),
        axis(3, YAxisSide::Right, true, PriceScaleMode::Linear),
    ]]);
    let solved = solve_layout(&pure_inside, Rect::new(0.0, 0.0, 120.0, 600.0));
    let pane = &solved.panes[0];
    assert_eq!(pane.plot, rect(0.0, 0.0, 120.0, PLOT_HEIGHT));
    assert_eq!(pane.price_axis.width, 0.0);
    let axes = solve_y_axes(&pure_inside, &solved);
    let rects: Vec<Rect> = axes[0].axes.iter().map(|a| a.rect).collect();
    // 单位宽度 = min(76*3, 120)/3 = 40，左内置依次 0..40、40..80，右内置 80..120，互不重叠。
    assert_eq!(
        rects,
        vec![
            rect(0.0, 0.0, 40.0, PLOT_HEIGHT),
            rect(40.0, 0.0, 40.0, PLOT_HEIGHT),
            rect(80.0, 0.0, 40.0, PLOT_HEIGHT)
        ]
    );
    for a in &axes[0].axes {
        assert!(a.inside);
        assert!(a.rect.left() >= pane.plot.left() && a.rect.right() <= pane.plot.right());
    }

    let empty = layout_with(vec![
        vec![],
        vec![axis(9, YAxisSide::Left, false, PriceScaleMode::Log)],
    ]);
    let solved_empty = solve_layout(&empty, AVAILABLE);
    assert_eq!(solved_empty.panes[0].plot.width, 1000.0);
    assert_eq!(solved_empty.panes[0].price_axis.width, 0.0);
    assert_eq!(
        solved_empty.panes[1].plot,
        rect(76.0, PLOT_HEIGHT / 2.0, 924.0, PLOT_HEIGHT / 2.0)
    );
    let aligned = solve_y_axes(&empty, &solved_empty);
    assert_eq!(aligned.len(), 2);
    assert_eq!(aligned[0].pane_id, PaneId(0));
    assert!(aligned[0].axes.is_empty());
    assert_eq!(aligned[1].pane_id, PaneId(1));
    assert_eq!(aligned[1].axes.len(), 1);
    assert_eq!(
        aligned[1].primary_axis().map(|a| a.axis_id),
        Some(YAxisId(9))
    );
    assert_eq!(aligned[1].axes[0].rect, solved_empty.panes[1].left_axis);
}

#[test]
fn indicator_set_tracks_axis_binding_and_revision() {
    let bindings = vec![
        IndicatorBinding {
            id: IndicatorId(0),
            pane: PaneId(0),
            key: IndicatorKey::ma(5),
            y_axis_id: Some(YAxisId(1)),
        },
        IndicatorBinding {
            id: IndicatorId(1),
            pane: PaneId(0),
            key: IndicatorKey::vol(),
            y_axis_id: Some(YAxisId(1)),
        },
        IndicatorBinding {
            id: IndicatorId(2),
            pane: PaneId(1),
            key: IndicatorKey::rsi(&[6, 12, 24]),
            y_axis_id: None,
        },
    ];
    let mut set = IndicatorSet::from_bindings(&bindings);
    assert_eq!(set.len(), 3);
    assert_eq!(set.entries()[0].y_axis_id(), Some(YAxisId(1)));
    assert_eq!(set.entries()[2].y_axis_id(), None);
    assert_eq!(
        set.entry(IndicatorId(0)).map(|e| e.y_axis_id()),
        Some(Some(YAxisId(1)))
    );
    assert_eq!(set.entry(IndicatorId(99)).map(|e| e.y_axis_id()), None);

    let revision = set.revision();
    assert!(set.add_with_axis(
        IndicatorId(3),
        PaneId(0),
        IndicatorKey::ma(10),
        Some(YAxisId(2))
    ));
    assert!(set.revision() > revision);
    let revision = set.revision();
    assert!(
        !set.add_with_axis(IndicatorId(3), PaneId(0), IndicatorKey::ma(10), None),
        "duplicate id"
    );
    assert_eq!(set.revision(), revision);
    let entry = set.entry(IndicatorId(3)).expect("added entry");
    assert_eq!(entry.y_axis_id(), Some(YAxisId(2)));
    assert!(
        entry.visible().iter().all(|visible| *visible),
        "new outputs default visible"
    );

    assert!(
        !set.set_axis(IndicatorId(3), Some(YAxisId(2))),
        "same binding rejected"
    );
    assert_eq!(set.revision(), revision);
    assert!(
        set.set_axis(IndicatorId(3), Some(YAxisId(9))),
        "set layer accepts id, view normalizes unknown"
    );
    assert_eq!(
        set.entry(IndicatorId(3)).and_then(|e| e.y_axis_id()),
        Some(YAxisId(9))
    );
    assert_eq!(set.revision(), revision.wrapping_add(1));
    let revision = set.revision();
    assert!(set.set_axis(IndicatorId(3), None));
    assert_eq!(set.entry(IndicatorId(3)).and_then(|e| e.y_axis_id()), None);
    assert_eq!(set.revision(), revision.wrapping_add(1));
    assert!(!set.set_axis(IndicatorId(99), None));
    assert_eq!(set.revision(), revision.wrapping_add(1));

    // 旧 add 默认绑定主轴；新增绑定 None 的默认分析指标也保持旧行为。
    let mut legacy = IndicatorSet::new();
    assert!(legacy.add(IndicatorId(0), PaneId(0), IndicatorKey::ma(20)));
    assert_eq!(legacy.entries()[0].y_axis_id(), None);
    let defaults = default_analysis_indicators();
    assert_eq!(defaults.len(), 5);
    assert!(defaults.iter().all(|binding| binding.y_axis_id.is_none()));
    let default_set = IndicatorSet::from_bindings(&defaults);
    assert_eq!(default_set.len(), 5);
    assert!(
        default_set
            .entries()
            .iter()
            .all(|entry| entry.y_axis_id().is_none())
    );
}
