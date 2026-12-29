//! Headless scene assembly for the terminal spike.
//!
//! The production GPUI view currently owns an equivalent private assembly
//! function (`build_scene_data`). This module deliberately reproduces only the
//! subset needed by the spike, using the public `klinegp-core` builders, so the
//! demo measures how much of that assembly can be shared later.

use klinegp_core::{
    ChartLayout, ChartStyle, DisplayOptions, IndicatorBinding, IndicatorEntry, IndicatorId,
    IndicatorSet, Locale, OutputDraw, OutputSpec, Pane, PaneId, PaneKind, PriceAxisStyle,
    PriceScaleMode, PriceTick, Prim, Rect, Scene, SceneBuilder, Series, SolvedLayout, Theme,
    TimeTick, Viewport, YAxis, build_candles_with_style, build_indicator_band,
    build_indicator_band_with_blocks, build_indicator_circles_with_blocks_and_style,
    build_indicator_circles_with_style, build_indicator_histogram_with_blocks_and_style,
    build_indicator_histogram_with_style, build_indicator_lines_with_blocks_and_style,
    build_indicator_lines_with_style, build_indicator_step, build_indicator_step_with_blocks,
    build_last_price_line_with_style, build_legends_with_locale_and_crosshair,
    build_pane_axes_with_y_axis_ticks_with_style, build_pane_background, build_pane_grid,
    compute_axis_scales, default_analysis_indicators, price_ticks_with_options,
    resolve_indicator_axis_id, solve_layout, solve_y_axes, time_ticks_with_options,
};

/// Indicator bindings used by the spike: MA20, MA60 and VOL.
pub fn terminal_bindings() -> Vec<IndicatorBinding> {
    default_analysis_indicators()
        .into_iter()
        .filter(|binding| matches!(binding.pane, PaneId(0) | PaneId(1)))
        .take(3)
        .collect()
}

/// Terminal-adapted two-pane layout: a main pane plus a volume pane.
///
/// Widths and heights are expressed in virtual logical pixels so the core
/// layout solver can keep using its existing px model. The caller chooses the
/// virtual size of one terminal cell.
pub fn terminal_layout(cell_width: f64, cell_height: f64) -> ChartLayout {
    let bindings = terminal_bindings();
    let main_indicators: Vec<IndicatorId> = bindings
        .iter()
        .filter(|binding| binding.pane == PaneId(0))
        .map(|binding| binding.id)
        .collect();
    let volume_indicators: Vec<IndicatorId> = bindings
        .iter()
        .filter(|binding| binding.pane == PaneId(1))
        .map(|binding| binding.id)
        .collect();

    let mut layout = ChartLayout::single_main();
    layout.y_axis_width = 12.0 * cell_width;
    layout.x_axis_height = 2.0 * cell_height;
    layout.gap = 0.0;
    layout.panes[0].height_ratio = 0.72;
    layout.panes[0].indicators = main_indicators;
    layout.panes.push(Pane {
        id: PaneId(1),
        kind: PaneKind::Volume,
        height_ratio: 0.28,
        y_axes: vec![YAxis::right_linear()],
        indicators: volume_indicators,
    });
    layout
}

/// Inputs for one renderer-independent scene build.
pub struct SceneRequest<'a> {
    pub series: &'a Series,
    pub indicators: &'a IndicatorSet,
    pub viewport: &'a Viewport,
    pub layout: &'a ChartLayout,
    pub theme: &'a Theme,
    pub display: &'a DisplayOptions,
    pub locale: Locale,
    pub available_width: f64,
    pub available_height: f64,
    pub cell_width: f64,
    pub cell_height: f64,
    pub chart_style: ChartStyle,
    pub price_scale_mode: PriceScaleMode,
    pub show_last_price_line: bool,
}

/// A finished scene plus the layout metadata the spike wants to inspect.
pub struct ComposedScene {
    pub scene: Scene,
    pub solved: SolvedLayout,
    pub price_ticks: Vec<Vec<Vec<PriceTick>>>,
    pub time_ticks: Vec<TimeTick>,
    pub indicator_prims: usize,
}

impl ComposedScene {
    /// Plot rectangle of the primary pane in scene-local virtual pixels.
    pub fn primary_plot(&self) -> Option<Rect> {
        self.solved.panes.first().map(|pane| pane.plot)
    }
}

/// Build the subset of the KLineGP scene the terminal demo needs.
pub fn compose_scene(request: &SceneRequest<'_>) -> ComposedScene {
    let available = Rect::new(0.0, 0.0, request.available_width, request.available_height);
    let solved = solve_layout(request.layout, available);
    let price_axis_style = PriceAxisStyle::standard();
    let pane_axes = solve_y_axes(request.layout, &solved);
    let axis_scales = compute_axis_scales(
        request.series,
        request.viewport,
        request.layout,
        &solved,
        request.indicators,
        Some(request.price_scale_mode),
    );

    // Labels are one terminal cell high. Give core's tick generator enough
    // spacing that quantized rows/columns do not collide.
    let min_price_spacing = 2.0 * request.cell_height;
    let min_time_spacing = 12.0 * request.cell_width;
    let price_ticks = solved
        .panes
        .iter()
        .enumerate()
        .map(|(index, pane)| {
            axis_scales
                .get(index)
                .map(|scales| {
                    scales
                        .axes
                        .iter()
                        .map(|axis| {
                            price_ticks_with_options(
                                &axis.scale,
                                pane.plot,
                                min_price_spacing,
                                request.display,
                            )
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
        .collect::<Vec<_>>();
    let primary_price_ticks = price_ticks
        .iter()
        .map(|pane_ticks| pane_ticks.first().cloned().unwrap_or_default())
        .collect::<Vec<_>>();
    let time_ticks = solved
        .panes
        .first()
        .map(|pane| {
            time_ticks_with_options(
                request.series,
                request.viewport,
                pane.plot,
                min_time_spacing,
                request.display,
            )
        })
        .unwrap_or_default();

    let main_visible = request
        .layout
        .panes
        .first()
        .is_some_and(|pane| matches!(pane.kind, PaneKind::Main));
    let primary_plot = solved.panes.first().map(|pane| pane.plot);
    let primary_price_axis = pane_axes
        .first()
        .and_then(|layout| layout.primary_axis().map(|axis| axis.rect))
        .or_else(|| solved.panes.first().map(|pane| pane.price_axis))
        .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
    let primary_price_scale = axis_scales
        .first()
        .and_then(|scales| scales.primary())
        .map(|axis| axis.scale);

    let mut builder = SceneBuilder::new();
    let _ = build_pane_background(&mut builder, &solved, request.theme);
    let _ = build_pane_grid(
        &mut builder,
        &solved,
        &primary_price_ticks,
        &time_ticks,
        request.theme,
    );

    for (index, pane_layout) in solved.panes.iter().enumerate() {
        let is_main = request
            .layout
            .panes
            .get(index)
            .is_some_and(|pane| matches!(pane.kind, PaneKind::Main));
        if is_main
            && let Some(scale) = axis_scales
                .get(index)
                .and_then(|scales| scales.primary())
                .map(|axis| &axis.scale)
        {
            let _ = build_candles_with_style(
                &mut builder,
                request.series,
                request.viewport,
                scale,
                pane_layout.plot,
                request.theme,
                request.chart_style,
            );
        }
    }

    let mut indicator_prims = 0usize;
    for entry in request.indicators.entries() {
        let Some(index) = solved
            .panes
            .iter()
            .position(|pane| pane.pane_id == entry.pane())
        else {
            continue;
        };
        let Some(pane) = request.layout.panes.get(index) else {
            continue;
        };
        let Some(pane_scales) = axis_scales.get(index) else {
            continue;
        };
        let axis_id = resolve_indicator_axis_id(entry, &pane.y_axes);
        let Some(axis_scale) = pane_scales.axis(axis_id) else {
            continue;
        };
        let plot = solved.panes[index].plot;
        for (output_index, spec) in entry.outputs().iter().enumerate() {
            if !entry.is_visible(output_index) {
                continue;
            }
            let Some(output) = entry.values(output_index) else {
                continue;
            };
            let blocks = entry.output_blocks(output_index);
            let style = entry.output_style(output_index);
            indicator_prims += match spec.draw {
                OutputDraw::Line => match blocks {
                    Some(blocks) => build_indicator_lines_with_blocks_and_style(
                        &mut builder,
                        request.viewport,
                        plot,
                        &axis_scale.scale,
                        output,
                        blocks,
                        spec,
                        style,
                        request.theme,
                    ),
                    None => build_indicator_lines_with_style(
                        &mut builder,
                        request.viewport,
                        plot,
                        &axis_scale.scale,
                        output,
                        spec,
                        style,
                        request.theme,
                    ),
                },
                OutputDraw::Histogram => match blocks {
                    Some(blocks) => build_indicator_histogram_with_blocks_and_style(
                        &mut builder,
                        request.series,
                        request.viewport,
                        plot,
                        &axis_scale.scale,
                        output,
                        blocks,
                        spec,
                        style,
                        request.theme,
                    ),
                    None => build_indicator_histogram_with_style(
                        &mut builder,
                        request.series,
                        request.viewport,
                        plot,
                        &axis_scale.scale,
                        output,
                        spec,
                        style,
                        request.theme,
                    ),
                },
                OutputDraw::Circle => match blocks {
                    Some(blocks) => build_indicator_circles_with_blocks_and_style(
                        &mut builder,
                        request.series,
                        request.viewport,
                        plot,
                        &axis_scale.scale,
                        output,
                        blocks,
                        spec,
                        style,
                        request.theme,
                    ),
                    None => build_indicator_circles_with_style(
                        &mut builder,
                        request.series,
                        request.viewport,
                        plot,
                        &axis_scale.scale,
                        output,
                        spec,
                        style,
                        request.theme,
                    ),
                },
                OutputDraw::Step => match blocks {
                    Some(blocks) => build_indicator_step_with_blocks(
                        &mut builder,
                        request.viewport,
                        plot,
                        &axis_scale.scale,
                        output,
                        blocks,
                        spec,
                        style,
                        request.theme,
                    ),
                    None => build_indicator_step(
                        &mut builder,
                        request.viewport,
                        plot,
                        &axis_scale.scale,
                        output,
                        spec,
                        style,
                        request.theme,
                    ),
                },
                OutputDraw::Band { .. } => build_band_output(
                    &mut builder,
                    request.viewport,
                    plot,
                    &axis_scale.scale,
                    entry,
                    output_index,
                    spec,
                    request.theme,
                ),
                _ => 0,
            };
        }
    }

    let _ = build_pane_axes_with_y_axis_ticks_with_style(
        &mut builder,
        &solved,
        &pane_axes,
        &price_ticks,
        &time_ticks,
        request.theme,
        &price_axis_style,
    );
    let _ = build_legends_with_locale_and_crosshair(
        &mut builder,
        &solved,
        request.layout,
        request.indicators,
        request.theme,
        request.locale,
        None,
        request.display,
    );
    if main_visible
        && request.show_last_price_line
        && let (Some(plot), Some(scale)) = (primary_plot, primary_price_scale)
        && let Some(last) = request.series.last()
    {
        let _ = build_last_price_line_with_style(
            &mut builder,
            plot,
            primary_price_axis,
            last.close,
            &scale,
            request.theme,
            request.display,
            &price_axis_style,
        );
    }

    // The GPUI legend appends a clickable "Params" action for each indicator.
    // This terminal spike has no parameter dialog, so drop that action text;
    // otherwise core's pixel-based legend spacing makes it visually collide
    // with the next legend item (observed as "MA(20)Params MA(60)").
    let mut scene = builder.finish();
    scene.prims.retain(|scene_prim| {
        !matches!(&scene_prim.prim, Prim::Text { text, .. } if text.as_str() == "Params")
    });

    ComposedScene {
        scene,
        solved,
        price_ticks,
        time_ticks,
        indicator_prims,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_band_output(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &klinegp_core::PriceScale,
    entry: &IndicatorEntry,
    output_index: usize,
    spec: &OutputSpec,
    theme: &Theme,
) -> usize {
    let OutputDraw::Band { other } = spec.draw else {
        return 0;
    };
    let Some(output) = entry.values(output_index) else {
        return 0;
    };
    let outputs = entry.outputs();
    let self_blocks = entry.output_blocks(output_index);
    let style = entry.output_style(output_index);
    let other_pair =
        if other.0 != output_index && other.0 < outputs.len() && entry.is_visible(other.0) {
            entry
                .values(other.0)
                .map(|other_values| (other_values, &outputs[other.0]))
        } else {
            None
        };
    match other_pair {
        Some((other_values, other_spec)) => match self_blocks {
            Some(blocks) => build_indicator_band_with_blocks(
                builder,
                viewport,
                plot,
                scale,
                output,
                other_values,
                blocks,
                spec,
                other_spec,
                style,
                theme,
            ),
            None => build_indicator_band(
                builder,
                viewport,
                plot,
                scale,
                output,
                other_values,
                spec,
                other_spec,
                style,
                theme,
            ),
        },
        None => match self_blocks {
            Some(blocks) => build_indicator_lines_with_blocks_and_style(
                builder, viewport, plot, scale, output, blocks, spec, style, theme,
            ),
            None => build_indicator_lines_with_style(
                builder, viewport, plot, scale, output, spec, style, theme,
            ),
        },
    }
}
