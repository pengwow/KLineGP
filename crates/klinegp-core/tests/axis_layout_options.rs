use klinegp_core::{
    AxisLayoutOptions, ChartLayout, DEFAULT_PANE_GAP, DEFAULT_PRICE_AXIS_WIDTH,
    DEFAULT_TIME_AXIS_HEIGHT, PaneId, PriceScaleMode, Rect, YAxis, YAxisId, YAxisSide,
    solve_layout, solve_y_axes,
};

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "{what}: expected {expected}, got {actual}"
    );
}

fn two_pane_layout() -> ChartLayout {
    let mut layout = ChartLayout::single_main();
    let mut second = layout.panes[0].clone();
    second.id = PaneId(1);
    layout.panes.push(second);
    layout
}

#[test]
fn options_default_builders_and_roundtrip() {
    let defaults = AxisLayoutOptions::default();
    assert_eq!(defaults.x_axis_height, DEFAULT_TIME_AXIS_HEIGHT);
    assert_eq!(defaults.y_axis_width, DEFAULT_PRICE_AXIS_WIDTH);
    assert_eq!(defaults.gap, DEFAULT_PANE_GAP);
    assert_eq!(defaults, AxisLayoutOptions::new(28.0, 76.0, 0.0));
    assert!(defaults.is_valid());
    assert_eq!(
        ChartLayout::analysis_default().axis_layout_options(),
        defaults
    );

    let custom = defaults
        .with_x_axis_height(20.0)
        .with_y_axis_width(64.0)
        .with_gap(6.0);
    assert_eq!(custom, AxisLayoutOptions::new(20.0, 64.0, 6.0));
    assert!(custom.is_valid());

    let mut layout = ChartLayout::single_main();
    assert!(layout.set_axis_layout_options(custom));
    assert_eq!(layout.axis_layout_options(), custom);
    assert_eq!(layout.x_axis_height, 20.0);
    assert_eq!(layout.y_axis_width, 64.0);
    assert_eq!(layout.gap, 6.0);
    assert!(
        !layout.set_axis_layout_options(custom),
        "same options are a no-op"
    );
    assert_eq!(layout.axis_layout_options(), custom);

    // 单项变化也提交全部三个值；同一布局未变化时返回 false。
    let next = custom.with_gap(12.0);
    assert!(layout.set_axis_layout_options(next));
    assert_eq!(layout.axis_layout_options(), next);
    assert!(!layout.set_axis_layout_options(next));
}

#[test]
fn invalid_options_are_reported_and_rejected_without_mutation() {
    let invalid = [
        AxisLayoutOptions::new(f64::NAN, 76.0, 0.0),
        AxisLayoutOptions::new(f64::INFINITY, 76.0, 0.0),
        AxisLayoutOptions::new(f64::NEG_INFINITY, 76.0, 0.0),
        AxisLayoutOptions::new(-0.5, 76.0, 0.0),
        AxisLayoutOptions::new(28.0, f64::NAN, 0.0),
        AxisLayoutOptions::new(28.0, f64::INFINITY, 0.0),
        AxisLayoutOptions::new(28.0, -1.0, 0.0),
        AxisLayoutOptions::new(28.0, 76.0, f64::NAN),
        AxisLayoutOptions::new(28.0, 76.0, f64::INFINITY),
        AxisLayoutOptions::new(28.0, 76.0, -0.01),
    ];
    let mut layout = ChartLayout::single_main();
    let original = layout.axis_layout_options();
    for options in invalid {
        assert!(!options.is_valid(), "must reject {options:?}");
        assert!(!layout.set_axis_layout_options(options));
        assert_eq!(layout.axis_layout_options(), original);
        assert_eq!(layout, ChartLayout::single_main());
    }
}

#[test]
fn zero_dimensions_are_valid_and_negative_zero_is_canonicalized() {
    let zeros = AxisLayoutOptions::new(0.0, 0.0, 0.0);
    assert!(zeros.is_valid());
    let mut layout = ChartLayout::single_main();
    assert!(layout.set_axis_layout_options(zeros));
    assert_eq!(layout.axis_layout_options(), zeros);
    assert!(!layout.set_axis_layout_options(zeros));

    let mut layout = ChartLayout::single_main();
    let negative_zero = AxisLayoutOptions::new(-0.0, -0.0, -0.0);
    assert!(negative_zero.is_valid());
    assert!(layout.set_axis_layout_options(negative_zero));
    let stored = layout.axis_layout_options();
    assert_eq!(stored, zeros);
    assert!(stored.x_axis_height.is_sign_positive());
    assert!(stored.y_axis_width.is_sign_positive());
    assert!(stored.gap.is_sign_positive());
    assert!(!layout.set_axis_layout_options(zeros));
}

#[test]
fn runtime_options_drive_solved_pane_axis_and_time_axis_geometry() {
    let mut layout = two_pane_layout();
    let left_secondary = YAxis::new(YAxisId(1), YAxisSide::Left, PriceScaleMode::Linear);
    assert!(layout.add_y_axis(PaneId(0), left_secondary));
    let options = AxisLayoutOptions::new(20.0, 60.0, 10.0);
    assert!(layout.set_axis_layout_options(options));
    let solved = solve_layout(&layout, Rect::new(0.0, 0.0, 500.0, 300.0));
    assert_eq!(solved.panes.len(), 2);

    let first = solved.panes[0];
    let second = solved.panes[1];
    close(first.outer.height, 135.0, "first pane height");
    close(second.outer.y, 145.0, "second pane y after 10px gap");
    close(second.outer.height, 135.0, "second pane height");
    // 首个 pane 左右各一个外置轴；第二个 pane 只有右轴。
    close(first.left_axis.width, 60.0, "left external axis width");
    close(first.plot.x, 60.0, "plot x after left axis");
    close(first.plot.width, 380.0, "plot width after both axes");
    close(first.price_axis.x, 440.0, "first right axis x");
    close(first.price_axis.width, 60.0, "first right axis width");
    close(second.plot.width, 440.0, "second plot width after one axis");
    close(second.price_axis.x, 440.0, "second right axis x");
    close(second.price_axis.width, 60.0, "second right axis width");

    let axis_layouts = solve_y_axes(&layout, &solved);
    let first_axes = &axis_layouts[0];
    assert_eq!(first_axes.axes.len(), 2);
    let right = first_axes.axis(YAxisId::PRIMARY).expect("right axis");
    let left = first_axes.axis(YAxisId(1)).expect("left axis");
    close(right.rect.x, 440.0, "right axis rect x");
    close(right.rect.width, 60.0, "right axis rect width");
    close(left.rect.x, 0.0, "left axis rect x");
    close(left.rect.width, 60.0, "left axis rect width");
    assert_eq!(axis_layouts[1].axes.len(), 1);
    close(
        axis_layouts[1].axes[0].rect.width,
        60.0,
        "second axis width",
    );

    close(solved.x_axis.x, 0.0, "time axis x");
    close(solved.x_axis.y, 280.0, "time axis y");
    close(
        solved.x_axis.width,
        440.0,
        "time axis follows last pane plot",
    );
    close(solved.x_axis.height, 20.0, "time axis height");

    // 0 合法：无轴宽/间距/时间轴时绘制区占满。
    assert!(layout.set_axis_layout_options(AxisLayoutOptions::new(0.0, 0.0, 0.0)));
    let zero = solve_layout(&layout, Rect::new(0.0, 0.0, 500.0, 300.0));
    close(
        zero.panes[0].plot.width,
        500.0,
        "zero width plot fills available",
    );
    close(
        zero.panes[0].plot.height,
        150.0,
        "zero gap/axis height pane height",
    );
    close(zero.panes[1].outer.y, 150.0, "zero gap second pane y");
    close(zero.x_axis.height, 0.0, "zero time axis height");
    assert_eq!(zero.panes[0].price_axis.width, 0.0);
    assert_eq!(zero.panes[0].left_axis.width, 0.0);
}
