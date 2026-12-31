//! 场景描述：`Prim`、`Layer`、`ClipId`、`SceneBuilder`、LOD、蜡烛与 chrome builder。

mod builder;
mod candle;
mod chart_style;
mod chrome;
pub mod compose;
mod crosshair;
pub mod dialog;
pub mod indicator;
mod layer;
pub mod legend;
pub mod load_status;
mod lod;
pub mod marker;
pub mod overlay;
pub mod pane;
mod prim;

pub use builder::SceneBuilder;
pub use candle::{
    AREA_FILL_ALPHA, AREA_LINE_WIDTH, AREA_POINT_RADIUS, BuildStats, build_candles,
    build_candles_with_style,
};
pub use chart_style::ChartStyle;
pub use chrome::{build_background, build_grid, build_price_axis, build_time_axis};
pub use compose::{
    BuiltScene, ChartSceneInput, SceneMetrics, compose_chart_scene, hide_ticks_under_price_bubble,
};
pub use crosshair::{
    AXIS_BUBBLE_CORNER_RADIUS, AXIS_BUBBLE_HEIGHT, CROSSHAIR_TEXT_WIDTH_FACTOR,
    TOOLTIP_CORNER_RADIUS, TOOLTIP_EDGE_MARGIN, TOOLTIP_FONT_SIZE, TOOLTIP_GAP,
    TOOLTIP_LINE_HEIGHT, TOOLTIP_PAD_X, TOOLTIP_PAD_Y, build_crosshair,
    build_crosshair_with_options, build_crosshair_with_options_and_tooltip_formatter,
};
pub use dialog::{DIALOG_WIDTH, DialogLayout, build_param_dialog, layout_param_dialog};
pub use indicator::{
    INDICATOR_BAND_DENSE_BAR_WIDTH, INDICATOR_BAND_FILL_ALPHA, INDICATOR_CIRCLE_RADIUS,
    INDICATOR_LINE_WIDTH, build_indicator_band, build_indicator_band_with_blocks,
    build_indicator_circles, build_indicator_circles_with_blocks,
    build_indicator_circles_with_blocks_and_style, build_indicator_circles_with_style,
    build_indicator_histogram, build_indicator_histogram_with_blocks,
    build_indicator_histogram_with_blocks_and_style, build_indicator_histogram_with_style,
    build_indicator_lines, build_indicator_lines_with_blocks,
    build_indicator_lines_with_blocks_and_style, build_indicator_lines_with_style,
    build_indicator_step, build_indicator_step_with_blocks, resolved_indicator_color,
};
pub use layer::{ClipId, Layer};
pub use legend::{
    LEGEND_FONT_SIZE, LEGEND_HIT_HEIGHT, LEGEND_HIT_PAD_X, LEGEND_ITEM_GAP, LEGEND_LINE_HEIGHT,
    LEGEND_PAD_LEFT, LEGEND_PAD_RIGHT, LEGEND_PAD_TOP, LEGEND_TEXT_WIDTH_FACTOR, LegendAction,
    LegendHit, build_legends, build_legends_with_locale, build_legends_with_locale_and_crosshair,
    legend_hit,
};
pub use load_status::{
    LOAD_BANNER_FONT_SIZE, LOAD_BANNER_HEIGHT, LOAD_BANNER_MARGIN, LoadBannerLayout,
    build_load_banner, build_load_banner_with_locale,
};
pub use lod::{LodLevel, decide_lod};
pub use marker::build_markers;
pub use overlay::{
    OverlayRenderContext, build_overlays, build_overlays_with_context,
    build_overlays_with_selection,
};
pub use pane::{
    PriceAxisStyle, build_last_price_line, build_last_price_line_with_style, build_pane_axes,
    build_pane_axes_with_y_axis_ticks, build_pane_axes_with_y_axis_ticks_with_style,
    build_pane_background, build_pane_crosshair, build_pane_crosshair_with_options,
    build_pane_crosshair_with_options_and_tooltip_formatter,
    build_pane_crosshair_with_options_and_tooltip_formatter_and_style, build_pane_grid,
    last_price_tag_geometry, last_price_tag_geometry_with_style, price_tick_text_overlaps_bubble,
    price_tick_text_overlaps_bubble_with_font_size,
};
pub use prim::{Dash, Prim, Scene, ScenePrim, TextAlign, TextBaseline};
