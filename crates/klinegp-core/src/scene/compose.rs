//! 共享场景组装：把图表状态与已求解布局转成渲染无关的 `Scene`。
//!
//! GPUI 与终端渲染器都必须经过这里，避免各自维护轴、指标、LOD、图例、
//! 最新价线与标记的语义。所有间距、字号相关判定都来自 [`SceneMetrics`]。

use crate::axis::{
    AXIS_LABEL_FONT_SIZE, MIN_PRICE_LABEL_SPACING, MIN_TIME_LABEL_SPACING, PriceTick, TimeTick,
    price_ticks_with_options, time_ticks_with_zone,
};
use crate::axis_formatter::{PriceLabelContext, TimeLabelContext};
use crate::axis_scale::{PaneAxisScales, resolve_indicator_axis_id};
use crate::geometry::Rect;
use crate::indicator::{IndicatorEntry, OutputDraw, OutputSpec};
use crate::layout::{PaneKind, SolvedLayout, solve_y_axes};
use crate::marker::layout_marker_frame_panes;
use crate::scale::{PriceScale, Viewport};
use crate::scene::{
    Layer, OverlayRenderContext, Prim, Scene, SceneBuilder, build_candles_with_style,
    build_indicator_band, build_indicator_band_with_blocks,
    build_indicator_circles_with_blocks_and_style, build_indicator_circles_with_style,
    build_indicator_histogram_with_blocks_and_style, build_indicator_histogram_with_style,
    build_indicator_lines_with_blocks_and_style, build_indicator_lines_with_style,
    build_indicator_step, build_indicator_step_with_blocks, build_last_price_line_with_style,
    build_legends_with_locale_and_crosshair, build_load_banner_with_locale, build_markers,
    build_overlays_with_selection, build_pane_axes_with_y_axis_ticks_with_style,
    build_pane_background, build_pane_crosshair_with_options_and_tooltip_formatter_and_style,
    build_pane_grid, build_param_dialog, last_price_tag_geometry_with_style,
    price_tick_text_overlaps_bubble_with_font_size,
};
use crate::theme::{Color, Theme};
use crate::timezone::ChartTimeZone;
use crate::tooltip_formatter::TooltipFormatter;

/// 组装场景时使用的字号/间距度量（逻辑 px）。GPUI 使用默认像素常量；
/// 终端渲染器按 cell 尺寸提供自己的值。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneMetrics {
    /// 相邻价格刻度文本的最小间距。
    pub min_price_label_spacing: f64,
    /// 相邻时间刻度文本的最小间距。
    pub min_time_label_spacing: f64,
    /// 轴标签字号；用于估算时间标签半宽并检查是否越界。
    pub axis_label_font_size: f64,
}

impl Default for SceneMetrics {
    fn default() -> Self {
        Self {
            min_price_label_spacing: MIN_PRICE_LABEL_SPACING,
            min_time_label_spacing: MIN_TIME_LABEL_SPACING,
            axis_label_font_size: AXIS_LABEL_FONT_SIZE,
        }
    }
}

/// 一次完整场景组装的全部输入。字段与 GPUI 既有 `build_scene_data` 一一对应，
/// 另加终端可调的 [`SceneMetrics`]。
pub struct ChartSceneInput<'a> {
    /// 行情序列。
    pub series: &'a crate::data::Series,
    /// 视口（可见区间与 bar 宽度）。
    pub viewport: &'a crate::scale::Viewport,
    /// 主题。
    pub theme: &'a crate::theme::Theme,
    /// K 线样式。
    pub chart_style: crate::scene::ChartStyle,
    /// 窗格配置。
    pub chart_layout: &'a crate::layout::ChartLayout,
    /// 已求解布局。
    pub solved: &'a crate::layout::SolvedLayout,
    /// 每个 pane、每个轴的价格比例尺。
    pub axis_scales: &'a [crate::axis_scale::PaneAxisScales],
    /// 已同步的指标集合。
    pub indicators: &'a crate::indicator::IndicatorSet,
    /// 用户叠加层。
    pub overlays: &'a [crate::overlay::Overlay],
    /// 当前选中的叠加层。
    pub selected_overlay: Option<crate::overlay::OverlayId>,
    /// 当前全部选中的叠加层（按绘制顺序）；多选时绘制非手柄高亮。
    pub selected_overlays: &'a [crate::overlay::OverlayId],
    /// 活动框选矩形（scene-local 逻辑 px）；未框选时为 None。
    pub marquee: Option<Rect>,
    /// 当前十字光标状态。
    pub crosshair: Option<crate::input::CrosshairState>,
    /// 参数弹窗状态。
    pub dialog: Option<&'a crate::indicator::ParamDialog>,
    /// 加载状态。
    pub load_status: &'a crate::loader::LoadStatus,
    /// 数值/时间格式化选项。
    pub display_options: &'a crate::format::DisplayOptions,
    /// 图表时区：每个时间戳独立解析本地偏移与标签（轴刻度、气泡、tooltip 与回调）。
    pub time_zone: &'a ChartTimeZone,
    /// 语言。
    pub locale: crate::i18n::Locale,
    /// 轴标签回调。
    pub tick_formatters: &'a crate::axis_formatter::AxisTickFormatters,
    /// tooltip 文本回调。
    pub tooltip_formatter: &'a crate::tooltip_formatter::TooltipFormatter,
    /// 是否绘制最新价线与其标签。
    pub show_last_price_line: bool,
    /// 价格轴刻度/气泡样式。
    pub price_axis_style: crate::scene::PriceAxisStyle,
    /// 图表标记。
    pub markers: &'a [crate::marker::ChartMarker],
    /// 悬停的标记。
    pub hovered_marker: Option<crate::marker::MarkerId>,
    /// 激活的标记。
    pub active_marker: Option<crate::marker::MarkerId>,
    /// 是否允许绘制标记详情卡。
    pub marker_cards_allowed: bool,
    /// 字号/间距度量。
    pub metrics: SceneMetrics,
}

/// 组装完成后的场景及宿主绘制所需的布局元数据。
pub struct BuiltScene {
    /// 渲染无关的图元场景。
    pub scene: Scene,
    /// 按 pane、再按轴分组的刻度（pane 内轴顺序同配置 `y_axes`）；
    /// 已剔除被最新价气泡压住的刻度文本，网格线仍使用未过滤的刻度。
    pub price_ticks: Vec<Vec<Vec<crate::axis::PriceTick>>>,
    /// 共享时间轴刻度。
    pub time_ticks: Vec<crate::axis::TimeTick>,
    /// 图例命中区域。
    pub legend_hits: Vec<crate::scene::LegendHit>,
    /// 参数弹窗布局（若已打开）。
    pub dialog_layout: Option<crate::scene::DialogLayout>,
    /// 标签重叠计数。
    pub axis_overlaps: usize,
    /// 标签越界计数。
    pub axis_overflows: usize,
    /// 指标输出产生的图元数。
    pub indicator_prims: usize,
    /// 加载横幅布局（若加载状态需要显示）。
    pub load_banner: Option<crate::scene::LoadBannerLayout>,
    /// 标记帧布局。
    pub marker_layout: crate::marker::MarkerFrameLayout,
}

/// 按给定输入组装完整图表场景。
pub fn compose_chart_scene(input: &ChartSceneInput<'_>) -> BuiltScene {
    let series = input.series;
    let viewport = input.viewport;
    let theme = input.theme;
    let chart_style = input.chart_style;
    let chart_layout = input.chart_layout;
    let solved = input.solved;
    let axis_scales = input.axis_scales;
    let indicators = input.indicators;
    let overlays = input.overlays;
    let selected_overlay = input.selected_overlay;
    let selected_overlays = input.selected_overlays;
    let marquee = input.marquee;
    let crosshair = input.crosshair;
    let dialog = input.dialog;
    let load_status = input.load_status;
    let display_options = input.display_options;
    let time_zone = input.time_zone;
    let locale = input.locale;
    let tick_formatters = input.tick_formatters;
    let tooltip_formatter = input.tooltip_formatter;
    let show_last_price_line = input.show_last_price_line;
    let price_axis_style = input.price_axis_style;
    let markers = input.markers;
    let hovered_marker = input.hovered_marker;
    let active_marker = input.active_marker;
    let marker_cards_allowed = input.marker_cards_allowed;
    let metrics = input.metrics;

    let main_visible = chart_layout
        .panes
        .first()
        .is_some_and(|pane| matches!(pane.kind, PaneKind::Main));
    let pane_axes = solve_y_axes(chart_layout, solved);
    let primary_plot = solved.panes.first().map(|pane| pane.plot);
    let primary_price_scale = axis_scales
        .first()
        .and_then(PaneAxisScales::primary)
        .map(|axis| &axis.scale);
    let primary_price_axis = pane_axes
        .first()
        .and_then(|layout| layout.primary_axis().map(|axis| axis.rect))
        .or_else(|| solved.panes.first().map(|pane| pane.price_axis))
        .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
    // 最新价标签气泡：与 `build_last_price_line` 共用同一几何。先算出矩形，供下方
    // 在绘制价格轴时把被气泡压住的刻度文本剔除；网格线仍按完整刻度绘制。
    let last_price_bubble = if show_last_price_line && main_visible {
        primary_plot
            .zip(primary_price_scale)
            .and_then(|(plot, scale)| {
                let last_bar = series.last()?;
                last_price_tag_geometry_with_style(
                    plot,
                    primary_price_axis,
                    last_bar.close,
                    scale,
                    display_options,
                    &price_axis_style,
                )
                .map(|(bubble, _)| bubble)
            })
    } else {
        None
    };
    let price_ticks_by_pane = solved
        .panes
        .iter()
        .enumerate()
        .map(|(index, pane)| {
            axis_scales
                .get(index)
                .map(|scales| scales.axes.as_slice())
                .unwrap_or(&[])
                .iter()
                .map(|axis_scale| {
                    let mut ticks = price_ticks_with_options(
                        &axis_scale.scale,
                        pane.plot,
                        metrics.min_price_label_spacing,
                        display_options,
                    );
                    if tick_formatters.has_price() {
                        for tick in &mut ticks {
                            let context = PriceLabelContext {
                                pane: axis_scale.pane_id,
                                axis_id: axis_scale.axis_id,
                                mode: axis_scale.scale.mode,
                                value: tick.value,
                            };
                            let label = tick_formatters.format_price_label(context, &tick.label);
                            tick.label = label;
                        }
                    }
                    ticks
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<Vec<Vec<PriceTick>>>>();
    let primary_price_ticks = price_ticks_by_pane
        .iter()
        .map(|pane_ticks| pane_ticks.first().cloned().unwrap_or_default())
        .collect::<Vec<Vec<PriceTick>>>();
    let primary_price_scales = axis_scales
        .iter()
        .filter_map(|pane| pane.primary().map(|axis| axis.scale))
        .collect::<Vec<PriceScale>>();
    let mut time_tick_vec = solved
        .panes
        .first()
        .map(|pane| {
            time_ticks_with_zone(
                series,
                viewport,
                pane.plot,
                metrics.min_time_label_spacing,
                display_options,
                time_zone,
            )
        })
        .unwrap_or_default();
    if tick_formatters.has_time() {
        for tick in &mut time_tick_vec {
            if let Some(bar) = series.get(tick.index) {
                let context = TimeLabelContext {
                    period: series.period(),
                    index: tick.index,
                    timestamp_ms: bar.ts,
                    timezone: time_zone.offset_at(bar.ts),
                };
                let label = tick_formatters.format_time_label(context, &tick.label);
                tick.label = label;
            }
        }
    }
    // 被最新价标签气泡压住的价格刻度文本不绘制：只过滤首 pane 主轴（`ticks[0]`，
    // 与 `build_pane_axes_with_y_axis_ticks` 的绘制顺序一致）中垂直相交的刻度；
    // 网格线仍用未过滤的 `primary_price_ticks`，被剔除的刻度也不计入标签重叠统计。
    let mut drawn_price_ticks = price_ticks_by_pane.clone();
    hide_ticks_under_price_bubble(
        &mut drawn_price_ticks,
        last_price_bubble,
        price_axis_style.label_font_size,
    );
    let (axis_overlaps, axis_overflows) =
        axis_checks(solved, &drawn_price_ticks, &time_tick_vec, metrics);

    let mut builder = SceneBuilder::new();
    let _ = build_pane_background(&mut builder, solved, theme);
    let _ = build_pane_grid(
        &mut builder,
        solved,
        &primary_price_ticks,
        &time_tick_vec,
        theme,
    );
    for (index, pane_layout) in solved.panes.iter().enumerate() {
        let is_main = chart_layout
            .panes
            .get(index)
            .is_some_and(|pane| matches!(pane.kind, PaneKind::Main));
        if is_main
            && let Some(scale) = axis_scales
                .get(index)
                .and_then(PaneAxisScales::primary)
                .map(|axis| &axis.scale)
        {
            let _ = build_candles_with_style(
                &mut builder,
                series,
                viewport,
                scale,
                pane_layout.plot,
                theme,
                chart_style,
            );
        }
    }
    let mut indicator_prims = 0usize;
    for entry in indicators.entries() {
        let Some(index) = solved
            .panes
            .iter()
            .position(|pane| pane.pane_id == entry.pane())
        else {
            continue;
        };
        let Some(pane) = chart_layout.panes.get(index) else {
            continue;
        };
        let Some(pane_scales) = axis_scales.get(index) else {
            continue;
        };
        let axis_id = resolve_indicator_axis_id(entry, &pane.y_axes);
        let Some(axis_scale) = pane_scales.axis(axis_id) else {
            continue;
        };
        let scale = &axis_scale.scale;
        let plot = solved.panes[index].plot;
        let outputs = entry.outputs();
        for (output_index, spec) in outputs.iter().enumerate() {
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
                        viewport,
                        plot,
                        scale,
                        output,
                        blocks,
                        spec,
                        style,
                        theme,
                    ),
                    None => build_indicator_lines_with_style(
                        &mut builder,
                        viewport,
                        plot,
                        scale,
                        output,
                        spec,
                        style,
                        theme,
                    ),
                },
                OutputDraw::Histogram => match blocks {
                    Some(blocks) => build_indicator_histogram_with_blocks_and_style(
                        &mut builder,
                        series,
                        viewport,
                        plot,
                        scale,
                        output,
                        blocks,
                        spec,
                        style,
                        theme,
                    ),
                    None => build_indicator_histogram_with_style(
                        &mut builder,
                        series,
                        viewport,
                        plot,
                        scale,
                        output,
                        spec,
                        style,
                        theme,
                    ),
                },
                OutputDraw::Circle => match blocks {
                    Some(blocks) => build_indicator_circles_with_blocks_and_style(
                        &mut builder,
                        series,
                        viewport,
                        plot,
                        scale,
                        output,
                        blocks,
                        spec,
                        style,
                        theme,
                    ),
                    None => build_indicator_circles_with_style(
                        &mut builder,
                        series,
                        viewport,
                        plot,
                        scale,
                        output,
                        spec,
                        style,
                        theme,
                    ),
                },
                OutputDraw::Step => match blocks {
                    Some(blocks) => build_indicator_step_with_blocks(
                        &mut builder,
                        viewport,
                        plot,
                        scale,
                        output,
                        blocks,
                        spec,
                        style,
                        theme,
                    ),
                    None => build_indicator_step(
                        &mut builder,
                        viewport,
                        plot,
                        scale,
                        output,
                        spec,
                        style,
                        theme,
                    ),
                },
                OutputDraw::Band { .. } => build_band_output_prims(
                    &mut builder,
                    viewport,
                    plot,
                    scale,
                    entry,
                    output_index,
                    spec,
                    theme,
                ),
            };
        }
    }
    let _ = build_pane_axes_with_y_axis_ticks_with_style(
        &mut builder,
        solved,
        &pane_axes,
        &drawn_price_ticks,
        &time_tick_vec,
        theme,
        &price_axis_style,
    );
    let legend_hits = build_legends_with_locale_and_crosshair(
        &mut builder,
        solved,
        chart_layout,
        indicators,
        theme,
        locale,
        crosshair.map(|state| state.index),
        display_options,
    );
    if main_visible && let (Some(plot), Some(price_scale)) = (primary_plot, primary_price_scale) {
        let overlay_context = OverlayRenderContext {
            price_axis: primary_price_axis,
            display: display_options,
        };
        let _ = build_overlays_with_selection(
            &mut builder,
            overlays,
            selected_overlay,
            selected_overlays,
            series,
            viewport,
            plot,
            price_scale,
            theme,
            Some(&overlay_context),
        );
        if show_last_price_line && let Some(last_bar) = series.last() {
            let _ = build_last_price_line_with_style(
                &mut builder,
                plot,
                primary_price_axis,
                last_bar.close,
                price_scale,
                theme,
                display_options,
                &price_axis_style,
            );
        }
    }
    // 浮层打开时只暂不产出详情卡（hovered 数据也隐藏），气泡照常绘制；active 状态保留在 View。
    // 标记布局/构建不受 main_visible 限制：始终对所有生效 pane 计算（markers 为空时等价 no-op）。
    let card_hovered = marker_cards_allowed.then_some(hovered_marker).flatten();
    let card_active = marker_cards_allowed.then_some(active_marker).flatten();
    let marker_layout = layout_marker_frame_panes(
        series,
        viewport,
        solved,
        axis_scales,
        markers,
        card_hovered,
        card_active,
    );
    let _ = build_markers(&mut builder, &marker_layout, markers, solved, theme);
    if main_visible
        && let (Some(rect), Some(plot)) = (marquee, primary_plot)
        && plot.is_valid()
        && rect.x.is_finite()
        && rect.y.is_finite()
        && rect.width.is_finite()
        && rect.height.is_finite()
    {
        let left = rect.left().max(plot.left());
        let right = rect.right().min(plot.right());
        let top = rect.top().max(plot.top());
        let bottom = rect.bottom().min(plot.bottom());
        if right >= left && bottom >= top {
            let selection = Rect::new(
                left,
                top,
                (right - left).max(1e-9),
                (bottom - top).max(1e-9),
            );
            let clip = builder.clip(plot);
            builder.push(
                Layer::Crosshair,
                Some(clip),
                Prim::Quad {
                    rect: selection,
                    color: Color {
                        a: 0x33,
                        ..theme.crosshair
                    },
                    corner_radius: 0.0,
                },
            );
            let corners = [
                (
                    crate::geometry::Point {
                        x: selection.left(),
                        y: selection.top(),
                    },
                    crate::geometry::Point {
                        x: selection.right(),
                        y: selection.top(),
                    },
                ),
                (
                    crate::geometry::Point {
                        x: selection.right(),
                        y: selection.top(),
                    },
                    crate::geometry::Point {
                        x: selection.right(),
                        y: selection.bottom(),
                    },
                ),
                (
                    crate::geometry::Point {
                        x: selection.right(),
                        y: selection.bottom(),
                    },
                    crate::geometry::Point {
                        x: selection.left(),
                        y: selection.bottom(),
                    },
                ),
                (
                    crate::geometry::Point {
                        x: selection.left(),
                        y: selection.bottom(),
                    },
                    crate::geometry::Point {
                        x: selection.left(),
                        y: selection.top(),
                    },
                ),
            ];
            for (from, to) in corners {
                builder.push(
                    Layer::Crosshair,
                    Some(clip),
                    Prim::Line {
                        from,
                        to,
                        width: 1.0,
                        color: theme.crosshair,
                        dash: None,
                    },
                );
            }
        }
    }
    // 标记详情卡（hover/active）显示时只抑制 OHLC tooltip 文本框：复用现有 formatter
    // 的空行回调，不改宿主配置；十字线与轴气泡照常绘制。
    let suppressed_tooltip_formatter;
    let active_tooltip_formatter = if marker_layout.card.is_some() {
        suppressed_tooltip_formatter = TooltipFormatter::new().with_lines(|_, _| Vec::new());
        &suppressed_tooltip_formatter
    } else {
        tooltip_formatter
    };
    let _ = build_pane_crosshair_with_options_and_tooltip_formatter_and_style(
        &mut builder,
        series,
        viewport,
        solved,
        &primary_price_scales,
        theme,
        crosshair,
        display_options,
        time_zone,
        active_tooltip_formatter,
        &price_axis_style,
    );
    let dialog_layout =
        dialog.map(|dialog| build_param_dialog(&mut builder, solved.available, dialog, theme));
    let load_banner =
        build_load_banner_with_locale(&mut builder, solved.available, load_status, theme, locale);
    BuiltScene {
        scene: builder.finish(),
        price_ticks: drawn_price_ticks,
        time_ticks: time_tick_vec,
        legend_hits,
        dialog_layout,
        axis_overlaps,
        axis_overflows,
        indicator_prims,
        load_banner,
        marker_layout,
    }
}

/// 构建单个 `Band` 输出的场景图元：始终画自身边界线，仅在 `other` 非自引用、未越界、
/// 可见且有数值时叠加填充；否则降级只画自身线（`other` 边界线由它自己的输出项按可见性绘制）。
/// 降级路径同样传入 `self` 的样式覆盖，避免隐藏 `other` 时自身线丢失覆盖色/线宽。
#[expect(clippy::too_many_arguments)]
fn build_band_output_prims(
    builder: &mut SceneBuilder,
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    entry: &IndicatorEntry,
    output_index: usize,
    self_spec: &OutputSpec,
    theme: &Theme,
) -> usize {
    let Some(output) = entry.values(output_index) else {
        return 0;
    };
    let OutputDraw::Band { other } = self_spec.draw else {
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
            Some(self_blocks) => build_indicator_band_with_blocks(
                builder,
                viewport,
                plot,
                scale,
                output,
                other_values,
                self_blocks,
                self_spec,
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
                self_spec,
                other_spec,
                style,
                theme,
            ),
        },
        None => match self_blocks {
            Some(blocks) => build_indicator_lines_with_blocks_and_style(
                builder, viewport, plot, scale, output, blocks, self_spec, style, theme,
            ),
            None => build_indicator_lines_with_style(
                builder, viewport, plot, scale, output, self_spec, style, theme,
            ),
        },
    }
}

/// 从各 pane 各轴的刻度列表中剔除被最新价标签气泡压住的刻度文本。
///
/// 只过滤首 pane 主轴（`price_ticks[0][0]`，与 `build_pane_axes_with_y_axis_ticks`
/// 绘制 `pane_axes[0].axes[0]` 时取用的列表一致）；其它 pane/轴、网格线以及原始
/// 未过滤列表保持不动。`bubble` 为 `None` 或无效时尚无已绘制的气泡，列表不变。
pub fn hide_ticks_under_price_bubble(
    price_ticks: &mut [Vec<Vec<PriceTick>>],
    bubble: Option<Rect>,
    label_font_size: f64,
) {
    let Some(bubble) = bubble.filter(Rect::is_valid) else {
        return;
    };
    let Some(ticks) = price_ticks
        .first_mut()
        .and_then(|pane_ticks| pane_ticks.first_mut())
    else {
        return;
    };
    ticks.retain(|tick| {
        !price_tick_text_overlaps_bubble_with_font_size(tick.y, bubble, label_font_size)
    });
}

/// 统计标签重叠与越界，用于宿主诊断；间距与字号来自 `metrics`。
pub fn axis_checks(
    solved: &SolvedLayout,
    price_ticks_by_pane: &[Vec<Vec<PriceTick>>],
    time_ticks: &[TimeTick],
    metrics: SceneMetrics,
) -> (usize, usize) {
    let mut overlaps = 0usize;
    let mut overflows = 0usize;
    for (pane, pane_ticks) in solved.panes.iter().zip(price_ticks_by_pane.iter()) {
        for ticks in pane_ticks {
            for pair in ticks.windows(2) {
                if pair[1].y - pair[0].y < metrics.min_price_label_spacing - 1e-6 {
                    overlaps += 1;
                }
            }
            for tick in ticks {
                if !tick.y.is_finite()
                    || tick.y < pane.plot.top() - 1e-6
                    || tick.y > pane.plot.bottom() + 1e-6
                {
                    overflows += 1;
                }
            }
        }
    }
    for pair in time_ticks.windows(2) {
        if pair[1].x - pair[0].x < metrics.min_time_label_spacing - 1e-6 {
            overlaps += 1;
        }
    }
    let Some(first_pane) = solved.panes.first() else {
        return (overlaps, overflows);
    };
    for tick in time_ticks {
        if !tick.x.is_finite() {
            overflows += 1;
            continue;
        }
        let half_width =
            tick.label.chars().count() as f64 * metrics.axis_label_font_size * 0.62 / 2.0;
        if tick.x - half_width < first_pane.plot.left() - 1e-6
            || tick.x + half_width > first_pane.plot.right() + 1e-6
        {
            overflows += 1;
        }
    }
    (overlaps, overflows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    use crate::axis::{PriceTick, TimeTick};
    use crate::axis_formatter::{AxisTickFormatters, TimeLabelContext};
    use crate::axis_scale::compute_axis_scales;
    use crate::data::{Bar, Period, Series};
    use crate::format::{DisplayOptions, TimeZoneOffset, format_time_label_in_zone};
    use crate::geometry::Rect;
    use crate::i18n::Locale;
    use crate::indicator::{IndicatorSet, default_analysis_indicators};
    use crate::input::CrosshairState;
    use crate::layout::{ChartLayout, solve_layout};
    use crate::loader::LoadStatus;
    use crate::scale::Viewport;
    use crate::scene::PriceAxisStyle;
    use crate::theme::Theme;
    use crate::timezone::{ChartTimeZone, TimeZoneResolver};
    use crate::tooltip_formatter::TooltipFormatter;

    fn sample_series() -> Series {
        let base_ts: i64 = 1_704_067_200_000;
        let bars: Vec<Bar> = (0..180)
            .map(|index| {
                let open = 100.0 + index as f64 * 0.35 + (index % 5) as f64 * 0.2;
                let close = open + if index % 2 == 0 { 0.4 } else { -0.25 };
                Bar {
                    ts: base_ts + index as i64 * 60_000,
                    open,
                    high: open.max(close) + 0.5,
                    low: open.min(close) - 0.5,
                    close,
                    volume: 1000.0 + index as f64 * 15.0,
                }
            })
            .collect();
        Series::from_closed("COMPOSE-TEST", Period::Min1, bars).expect("valid series")
    }

    fn compose_fixture(layout: &ChartLayout, metrics: SceneMetrics) -> BuiltScene {
        compose_fixture_with_marquee(layout, metrics, None)
    }

    fn compose_fixture_with_marquee(
        layout: &ChartLayout,
        metrics: SceneMetrics,
        marquee: Option<Rect>,
    ) -> BuiltScene {
        let series = sample_series();
        let mut indicators = IndicatorSet::from_bindings(&default_analysis_indicators());
        let _ = indicators.sync_all(&series);
        let viewport = Viewport {
            right: series.len() as f64,
            ..Viewport::default()
        };
        let available = Rect::new(0.0, 0.0, 900.0, 520.0);
        let solved = solve_layout(layout, available);
        let axis_scales =
            compute_axis_scales(&series, &viewport, layout, &solved, &indicators, None);
        let theme = Theme::dark();
        let display_options = DisplayOptions::default();
        let time_zone = ChartTimeZone::default();
        let tick_formatters = AxisTickFormatters::new();
        let tooltip_formatter = TooltipFormatter::new();
        let load_status = LoadStatus::Idle;
        let input = ChartSceneInput {
            series: &series,
            viewport: &viewport,
            theme: &theme,
            chart_style: crate::scene::ChartStyle::CandleSolid,
            chart_layout: layout,
            solved: &solved,
            axis_scales: &axis_scales,
            indicators: &indicators,
            overlays: &[],
            selected_overlay: None,
            selected_overlays: &[],
            marquee,
            crosshair: None,
            dialog: None,
            load_status: &load_status,
            display_options: &display_options,
            time_zone: &time_zone,
            locale: Locale::EnUs,
            tick_formatters: &tick_formatters,
            tooltip_formatter: &tooltip_formatter,
            show_last_price_line: true,
            price_axis_style: PriceAxisStyle::standard(),
            markers: &[],
            hovered_marker: None,
            active_marker: None,
            marker_cards_allowed: true,
            metrics,
        };
        compose_chart_scene(&input)
    }

    #[test]
    fn marquee_rect_is_drawn_only_while_active() {
        let layout = ChartLayout::single_main();
        let rest = compose_fixture(&layout, SceneMetrics::default());
        let marquee = Rect::new(100.0, 100.0, 200.0, 120.0);
        let active = compose_fixture_with_marquee(&layout, SceneMetrics::default(), Some(marquee));
        assert_eq!(active.scene.prims.len(), rest.scene.prims.len() + 5);

        let fill_color = crate::theme::Color {
            a: 0x33,
            ..Theme::dark().crosshair
        };
        let fills: Vec<_> = active
            .scene
            .prims
            .iter()
            .filter(|scene_prim| {
                matches!(
                    &scene_prim.prim,
                    crate::scene::Prim::Quad { rect, color, .. }
                        if *rect == marquee && *color == fill_color
                )
            })
            .collect();
        assert_eq!(fills.len(), 1);
        assert_eq!(fills[0].layer, crate::scene::Layer::Crosshair);
        assert!(fills[0].clip.is_some());

        let border_count = |built: &BuiltScene| {
            built
                .scene
                .prims
                .iter()
                .filter(|scene_prim| {
                    matches!(
                        &scene_prim.prim,
                        crate::scene::Prim::Line { width, color, .. }
                            if *width == 1.0 && *color == Theme::dark().crosshair
                    )
                })
                .count()
        };
        assert_eq!(border_count(&active), border_count(&rest) + 4);
        assert!(!rest.scene.prims.iter().any(|scene_prim| {
            matches!(&scene_prim.prim,
                crate::scene::Prim::Quad { color, .. } if *color == fill_color)
        }));
    }

    fn price_tick(y: f64) -> PriceTick {
        PriceTick {
            value: y,
            y,
            label: format!("{y}"),
        }
    }

    #[test]
    fn default_analysis_layout_composes_candles_ticks_and_legends() {
        let built = compose_fixture(&ChartLayout::analysis_default(), SceneMetrics::default());
        assert!(!built.scene.prims.is_empty());
        assert_eq!(built.price_ticks.len(), 4);
        assert!(!built.price_ticks[0][0].is_empty());
        assert!(!built.time_ticks.is_empty());
        assert!(!built.legend_hits.is_empty());
        assert!(built.indicator_prims > 0);
        assert!(
            built
                .scene
                .prims
                .iter()
                .any(|prim| matches!(prim.prim, crate::scene::Prim::Quad { .. }))
        );
    }

    #[test]
    fn single_pane_last_price_line_composes() {
        let mut layout = ChartLayout::single_main();
        layout.panes[0].indicators = vec![crate::indicator::IndicatorId(0)];
        let built = compose_fixture(&layout, SceneMetrics::default());
        assert_eq!(built.price_ticks.len(), 1);
        assert!(!built.price_ticks[0][0].is_empty());
        assert!(!built.time_ticks.is_empty());
        assert!(!built.scene.prims.is_empty());
    }

    #[test]
    fn scene_metrics_change_tick_density() {
        let layout = ChartLayout::analysis_default();
        let dense = compose_fixture(&layout, SceneMetrics::default());
        let sparse = compose_fixture(
            &layout,
            SceneMetrics {
                min_price_label_spacing: 300.0,
                min_time_label_spacing: 400.0,
                axis_label_font_size: 12.0,
            },
        );
        assert!(
            sparse.price_ticks[0][0].len() < dense.price_ticks[0][0].len(),
            "price ticks: dense={} sparse={}",
            dense.price_ticks[0][0].len(),
            sparse.price_ticks[0][0].len()
        );
        assert!(
            sparse.time_ticks.len() < dense.time_ticks.len(),
            "time ticks: dense={} sparse={}",
            dense.time_ticks.len(),
            sparse.time_ticks.len()
        );
    }

    #[test]
    fn hide_ticks_under_price_bubble_only_filters_first_pane_primary_axis() {
        let mut ticks = vec![
            vec![
                vec![price_tick(100.0), price_tick(200.0)],
                vec![price_tick(100.0)],
            ],
            vec![vec![price_tick(100.0)]],
        ];
        let bubble = Rect::new(0.0, 85.0, 50.0, 30.0);
        hide_ticks_under_price_bubble(&mut ticks, Some(bubble), 12.0);
        assert_eq!(ticks[0][0].len(), 1);
        assert_eq!(ticks[0][0][0].y, 200.0);
        assert_eq!(ticks[0][1].len(), 1);
        assert_eq!(ticks[1][0].len(), 1);
    }

    #[test]
    fn hide_ticks_under_price_bubble_without_bubble_is_noop() {
        let original = vec![vec![vec![price_tick(100.0)]]];
        let mut ticks = original.clone();
        hide_ticks_under_price_bubble(&mut ticks, None, 12.0);
        assert_eq!(ticks, original);
    }

    #[test]
    fn axis_checks_report_overlap_with_configured_spacing() {
        let solved = solve_layout(
            &ChartLayout::single_main(),
            Rect::new(0.0, 0.0, 600.0, 400.0),
        );
        let ticks = vec![vec![vec![price_tick(100.0), price_tick(110.0)]]];
        let time = vec![TimeTick {
            index: 0,
            x: solved.panes[0].plot.left() + 1.0,
            label: "2024-01-01".to_owned(),
        }];
        let metrics = SceneMetrics {
            min_price_label_spacing: 20.0,
            min_time_label_spacing: 10.0,
            axis_label_font_size: 12.0,
        };
        let (overlaps, overflows) = axis_checks(&solved, &ticks, &time, metrics);
        assert_eq!(overlaps, 1);
        assert_eq!(overflows, 1);
    }

    fn test_offset(minutes: i32) -> TimeZoneOffset {
        TimeZoneOffset::new(minutes).expect("valid test offset")
    }

    const DST_SWITCH_MS: i64 = 1_710_054_000_000; // 2024-03-10T07:00:00Z
    const DST_SERIES_START_MS: i64 = 1_710_046_800_000; // 2024-03-10T05:00:00Z
    const DST_BAR_STEP_MS: i64 = 15 * 60_000;

    /// 美国东部 2024 春季 DST：07:00 UTC 前 UTC-5，之后 UTC-4。
    struct DstStepZone;

    impl TimeZoneResolver for DstStepZone {
        fn offset_at(&self, utc_ms: i64) -> TimeZoneOffset {
            if utc_ms >= DST_SWITCH_MS {
                test_offset(-240)
            } else {
                test_offset(-300)
            }
        }
    }

    fn dst_15m_series() -> Series {
        let bars: Vec<Bar> = (0..16)
            .map(|index| {
                let open = 100.0 + index as f64 * 0.5;
                let close = open + 0.25;
                Bar {
                    ts: DST_SERIES_START_MS + index as i64 * DST_BAR_STEP_MS,
                    open,
                    high: open.max(close) + 0.5,
                    low: open.min(close) - 0.5,
                    close,
                    volume: 1000.0 + index as f64 * 15.0,
                }
            })
            .collect();
        Series::from_closed("COMPOSE-DST", Period::Min15, bars).expect("valid 15m dst series")
    }

    #[test]
    fn compose_resolves_time_zone_per_tick_tooltip_and_context() {
        let series = dst_15m_series();
        let layout = ChartLayout::single_main();
        let mut indicators = IndicatorSet::from_bindings(&default_analysis_indicators());
        let _ = indicators.sync_all(&series);
        let viewport = Viewport {
            right: 16.0,
            bar_width: 30.0,
            right_padding_ratio: 0.0,
        };
        let available = Rect::new(0.0, 0.0, 900.0, 520.0);
        let solved = solve_layout(&layout, available);
        let axis_scales =
            compute_axis_scales(&series, &viewport, &layout, &solved, &indicators, None);
        let theme = Theme::dark();
        // 旧 options.timezone 故意设为 UTC+8：场景必须只认 time_zone 的逐点解析。
        let options = DisplayOptions {
            timezone: test_offset(480),
            show_timezone_suffix: true,
            ..DisplayOptions::default()
        };
        let zone = ChartTimeZone::resolver(Arc::new(DstStepZone));
        let recorded = Arc::new(Mutex::new(Vec::<TimeLabelContext>::new()));
        let sink = Arc::clone(&recorded);
        let tick_formatters = AxisTickFormatters::new().with_time(move |context, fallback| {
            sink.lock().expect("context log lock").push(context);
            fallback.to_owned()
        });
        let tooltip_formatter = TooltipFormatter::new();
        let load_status = LoadStatus::Idle;
        let crosshair_index = 8; // 2024-03-10 07:00 UTC：切换后第一根
        let plot = solved.panes[0].plot;
        let input = ChartSceneInput {
            series: &series,
            viewport: &viewport,
            theme: &theme,
            chart_style: crate::scene::ChartStyle::CandleSolid,
            chart_layout: &layout,
            solved: &solved,
            axis_scales: &axis_scales,
            indicators: &indicators,
            overlays: &[],
            selected_overlay: None,
            selected_overlays: &[],
            marquee: None,
            crosshair: Some(CrosshairState {
                index: crosshair_index,
                y: plot.top() + plot.height / 2.0,
            }),
            dialog: None,
            load_status: &load_status,
            display_options: &options,
            locale: Locale::EnUs,
            tick_formatters: &tick_formatters,
            tooltip_formatter: &tooltip_formatter,
            show_last_price_line: true,
            price_axis_style: PriceAxisStyle::standard(),
            markers: &[],
            hovered_marker: None,
            active_marker: None,
            marker_cards_allowed: true,
            time_zone: &zone,
            // 每根 bar 一个刻度（30px 间距下 20px 最小间距取步长 1），便于逐 tick 断言。
            metrics: SceneMetrics {
                min_time_label_spacing: 20.0,
                ..SceneMetrics::default()
            },
        };
        let built = compose_chart_scene(&input);

        // 时间轴刻度逐点使用各自 bar 的解析偏移（不是 options.timezone=UTC+8）。
        assert!(!built.time_ticks.is_empty());
        for tick in &built.time_ticks {
            let bar = series.get(tick.index).expect("tick index in series");
            assert_eq!(
                tick.label,
                format_time_label_in_zone(bar.ts, Period::Min15, zone.offset_at(bar.ts)),
                "tick {} must use its own resolved offset",
                tick.index
            );
        }
        let before = built
            .time_ticks
            .iter()
            .find(|tick| tick.index == 7)
            .expect("pre-switch tick at 06:45 UTC");
        let after = built
            .time_ticks
            .iter()
            .find(|tick| tick.index == 8)
            .expect("post-switch tick at 07:00 UTC");
        assert_eq!(before.label, "01:45");
        assert_eq!(after.label, "03:00");

        // 回调上下文逐 tick 携带该 bar 的解析偏移，切换前后不同。
        let contexts = recorded.lock().expect("context log lock").clone();
        assert_eq!(contexts.len(), built.time_ticks.len());
        for context in &contexts {
            let bar = series.get(context.index).expect("context index in series");
            assert_eq!(context.timestamp_ms, bar.ts);
            assert_eq!(context.timezone, zone.offset_at(bar.ts));
        }
        assert!(
            contexts
                .iter()
                .any(|context| context.index == 7 && context.timezone == test_offset(-300))
        );
        assert!(
            contexts
                .iter()
                .any(|context| context.index == 8 && context.timezone == test_offset(-240))
        );
        assert_ne!(test_offset(-300), test_offset(-240));

        // 场景文本：切换后 bar 的时间气泡与带解析后缀的 tooltip。
        let bar = series.get(crosshair_index).expect("crosshair bar");
        let texts: Vec<String> = built
            .scene
            .prims
            .iter()
            .filter_map(|scene_prim| match &scene_prim.prim {
                Prim::Text { text, .. } => Some(text.to_string()),
                _ => None,
            })
            .collect();
        let bubble = format_time_label_in_zone(bar.ts, Period::Min15, zone.offset_at(bar.ts));
        assert_eq!(bubble, "03:00");
        assert!(
            texts.iter().any(|text| text == &bubble),
            "missing resolved bubble {bubble:?} in {texts:?}"
        );
        let tooltip = zone.format_tooltip_time(bar.ts, true);
        assert_eq!(tooltip, "2024-03-10 03:00 UTC-4");
        assert!(
            built.scene.prims.iter().any(|scene_prim| {
                scene_prim.layer == Layer::Tooltip
                    && matches!(&scene_prim.prim, Prim::Text { text, .. } if text.as_str() == tooltip)
            }),
            "missing resolved tooltip {tooltip:?} in {texts:?}"
        );
        assert!(
            texts.iter().all(|text| !text.contains("UTC+8")),
            "options.timezone leaked into scene: {texts:?}"
        );
    }
}
