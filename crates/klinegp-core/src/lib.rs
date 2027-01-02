//! KLineGP 纯计算内核。
//!
//! 本 crate 不依赖 GPUI；数据模型、坐标换算、主图布局、轴刻度、场景生成与主题都在这里。
//! 所有几何量使用 scene-local 逻辑像素（f64，原点在 View 左上角、y 向下），
//! 时间统一为 UTC 毫秒，价格使用原始数值单位。

pub mod axis;
pub mod axis_formatter;
pub mod axis_scale;
pub mod data;
pub mod format;
pub mod geometry;
pub mod i18n;
pub mod indicator;
pub mod input;
pub mod layout;
pub mod loader;
pub mod marker;
pub mod overlay;
pub mod realtime;
pub mod scale;
pub mod scene;
pub mod svg_export;
pub mod theme;
pub mod timezone;
pub mod tooltip_formatter;

pub use axis::{
    AXIS_LABEL_FONT_SIZE, MIN_PRICE_LABEL_SPACING, MIN_TIME_LABEL_SPACING, PRICE_AXIS_LABEL_INSET,
    PriceTick, TIME_LABEL_EDGE_MARGIN, TimeTick, format_time_label, format_tooltip_time,
    price_ticks, price_ticks_with_options, time_ticks, time_ticks_with_zone,
};
pub use axis_formatter::{AxisTickFormatters, PriceLabelContext, TimeLabelContext};
pub use axis_scale::{AxisScale, PaneAxisScales, compute_axis_scales, resolve_indicator_axis_id};
pub use data::{
    Bar, BarDropReason, BarError, BarOutcome, DropReason, Period, PeriodSpec, PeriodUnit, Series,
    SeriesError, SymbolId, SymbolMeta, Tick, TickError, TickOutcome,
};
pub use format::{
    BigNumberStyle, DisplayOptions, MAX_PRICE_PRECISION, TimeZoneOffset, format_big_number,
    format_change_percent_with_options, format_decimal, format_price_with_options,
    format_time_label_in_zone, format_tooltip_time_in_zone, format_volume_with_options,
};
pub use geometry::{Point, Rect};
pub use i18n::Locale;
pub use indicator::{
    CustomIndicatorKey, DialogKeyOutcome, Indicator, IndicatorBinding, IndicatorBuildError,
    IndicatorCatalog, IndicatorCatalogBuilder, IndicatorDefId, IndicatorDefinition,
    IndicatorDefinitionError, IndicatorEntry, IndicatorId, IndicatorKey, IndicatorKind,
    IndicatorOutputSnapshot, IndicatorOutputStyle, IndicatorParamError, IndicatorParamSpec,
    IndicatorParams, IndicatorRegistry, IndicatorRuntime, IndicatorSet, IndicatorSnapshot,
    IndicatorSnapshotSpec, IndicatorSpec, IndicatorState, MAX_INDICATOR_LINE_WIDTH,
    MIN_INDICATOR_LINE_WIDTH, OUTPUT_BLOCK_SIZE, OutputBlocks, OutputColor, OutputDraw, OutputId,
    OutputSpec, ParamDialog, SyncStats, create_indicator, default_analysis_indicators,
};
pub use input::{
    Action, ChartState, CrosshairState, DEFAULT_HISTORY_CAPACITY, DRAG_START_THRESHOLD_PX,
    InputEvent, InputOutcome, Interaction, InteractionContext, InteractionMachine,
    KEYBOARD_PAN_FRACTION, KEYBOARD_ZOOM_FACTOR, Key, Modifiers, MouseButton, OverlayEditSnapshot,
    OverlayInteractionContext, PaneInteractionContext, WHEEL_ZOOM_SENSITIVITY,
};
pub use layout::{
    AxisLayoutOptions, AxisRange, COMPACT_PRICE_AXIS_BREAKPOINT, COMPACT_PRICE_AXIS_WIDTH,
    ChartLayout, DEFAULT_PANE_GAP, DEFAULT_PRICE_AXIS_WIDTH, DEFAULT_TIME_AXIS_HEIGHT,
    DIVIDER_HIT_TOLERANCE, DividerMachine, MIN_PANE_HEIGHT, MainChartLayout, Pane, PaneId,
    PaneKind, PaneLayout, PaneYAxisLayout, SolvedLayout, SolvedYAxis, YAxis, YAxisId, YAxisSide,
    divider_at, normalize_ratios, pane_heights, resize_divider, solve_layout, solve_y_axes,
};
pub use loader::{
    BoxFuture, DEFAULT_LOAD_LIMIT, DataLoader, DataLoaderController, LoadApply, LoadError,
    LoadKind, LoadRequest, LoadResponse, LoadStatus, RealtimeBar, RealtimeSink, RealtimeSinkClosed,
    RealtimeSubscribeFuture, RealtimeSubscription, RealtimeUpdate, RequestTicket, SubscribeRequest,
};
pub use marker::{
    ChartMarker, MARKER_ANCHOR_GAP, MARKER_BUBBLE_HEIGHT, MARKER_BUBBLE_PAD_X,
    MARKER_BUBBLE_RADIUS, MARKER_CARD_ACCENT_WIDTH, MARKER_CARD_MAX_WIDTH, MARKER_DOT_DIAMETER,
    MARKER_EDGE_MARGIN, MARKER_FLAG_HEIGHT, MARKER_FLAG_PAD_X, MARKER_FLAG_RADIUS,
    MARKER_FONT_SIZE, MARKER_LEADER_WIDTH, MARKER_STACK_GAP, MarkerAnchor, MarkerAnchorField,
    MarkerBubbleLayout, MarkerCardKind, MarkerCardLayout, MarkerDetail, MarkerError,
    MarkerFrameLayout, MarkerId, MarkerLayoutStats, MarkerShape, MarkerSide, MarkerStyle,
    MarkerTextField, hit_marker_bubble, hit_marker_card, layout_marker_bubbles, layout_marker_card,
    layout_marker_frame, layout_marker_frame_panes, validate_markers,
};
pub use overlay::{
    DataPoint, FIB_RETRACEMENT_LEVELS, FIBONACCI_EXTENSION_LEVELS, HexColorError,
    OVERLAY_BRUSH_MAX_ANCHORS, OVERLAY_CLIPBOARD_FORMAT_VERSION, OVERLAY_DEFAULT_LINE_WIDTH,
    OVERLAY_FILL_ALPHA, OVERLAY_HANDLE_HIT_RADIUS, OVERLAY_HANDLE_RADIUS, OVERLAY_HIT_TOLERANCE,
    OVERLAY_LABEL_FONT_SIZE, OVERLAY_MAX_LINE_WIDTH, OVERLAY_MIN_LINE_WIDTH,
    OVERLAY_SNAP_TOLERANCE_PX, OVERLAY_TEXT_FONT_SIZE, OVERLAY_TEXT_MAX_CHARS, Overlay,
    OverlayClipboard, OverlayClipboardError, OverlayColor, OverlayError, OverlayFilter, OverlayHit,
    OverlayId, OverlayKind, OverlayLineStyle, OverlayPart, OverlayRemoval, OverlayStyle,
    OverlayStylePatch, SnapOptions, allocate_overlay_ids, fib_levels, format_hex_color,
    hit_test_overlay, next_overlay_id, overlay_screen_points, parse_hex_color,
    select_overlays_in_rect, snap_point, validate_overlay_text, validate_overlays,
};
pub use realtime::DirtyFlag;
pub use scale::{
    AutoScale, DEFAULT_BAR_WIDTH, DEFAULT_RIGHT_PADDING_RATIO, MAX_BAR_WIDTH, MAX_LEFT_BLANK_RATIO,
    MIN_BAR_WIDTH, PriceScale, PriceScaleMode, ScaleError, ScaleWarning, VISIBLE_OVERSCAN_BARS,
    Viewport, auto_follow_right, autoscale_outputs, autoscale_outputs_with_blocks, autoscale_price,
    autoscale_price_with_blocks, clamp_viewport, index_to_x, is_auto_follow, price_to_y,
    visible_range, x_to_index, y_to_price, zoom_at,
};
pub use scene::{
    AREA_FILL_ALPHA, AREA_LINE_WIDTH, AREA_POINT_RADIUS, AXIS_BUBBLE_CORNER_RADIUS,
    AXIS_BUBBLE_HEIGHT, BuildStats, BuiltScene, CROSSHAIR_TEXT_WIDTH_FACTOR, ChartSceneInput,
    ChartStyle, ClipId, DIALOG_WIDTH, Dash, DialogLayout, INDICATOR_BAND_DENSE_BAR_WIDTH,
    INDICATOR_BAND_FILL_ALPHA, INDICATOR_CIRCLE_RADIUS, INDICATOR_LINE_WIDTH, LEGEND_FONT_SIZE,
    LEGEND_HIT_HEIGHT, LEGEND_HIT_PAD_X, LEGEND_ITEM_GAP, LEGEND_LINE_HEIGHT, LEGEND_PAD_LEFT,
    LEGEND_PAD_RIGHT, LEGEND_PAD_TOP, LEGEND_TEXT_WIDTH_FACTOR, LOAD_BANNER_FONT_SIZE,
    LOAD_BANNER_HEIGHT, LOAD_BANNER_MARGIN, Layer, LegendAction, LegendHit, LoadBannerLayout,
    LodLevel, OverlayRenderContext, PriceAxisStyle, Prim, Scene, SceneBuilder, SceneMetrics,
    ScenePrim, TOOLTIP_CORNER_RADIUS, TOOLTIP_EDGE_MARGIN, TOOLTIP_FONT_SIZE, TOOLTIP_GAP,
    TOOLTIP_LINE_HEIGHT, TOOLTIP_PAD_X, TOOLTIP_PAD_Y, TextAlign, TextBaseline, build_background,
    build_candles, build_candles_with_style, build_crosshair, build_crosshair_with_options,
    build_crosshair_with_options_and_tooltip_formatter, build_grid, build_indicator_band,
    build_indicator_band_with_blocks, build_indicator_circles, build_indicator_circles_with_blocks,
    build_indicator_circles_with_blocks_and_style, build_indicator_circles_with_style,
    build_indicator_histogram, build_indicator_histogram_with_blocks,
    build_indicator_histogram_with_blocks_and_style, build_indicator_histogram_with_style,
    build_indicator_lines, build_indicator_lines_with_blocks,
    build_indicator_lines_with_blocks_and_style, build_indicator_lines_with_style,
    build_indicator_step, build_indicator_step_with_blocks, build_last_price_line,
    build_last_price_line_with_style, build_legends, build_legends_with_locale,
    build_legends_with_locale_and_crosshair, build_load_banner, build_load_banner_with_locale,
    build_markers, build_overlays, build_overlays_with_context, build_overlays_with_selection,
    build_pane_axes, build_pane_axes_with_y_axis_ticks,
    build_pane_axes_with_y_axis_ticks_with_style, build_pane_background, build_pane_crosshair,
    build_pane_crosshair_with_options, build_pane_crosshair_with_options_and_tooltip_formatter,
    build_pane_crosshair_with_options_and_tooltip_formatter_and_style, build_pane_grid,
    build_param_dialog, build_price_axis, build_time_axis, compose_chart_scene, decide_lod,
    hide_ticks_under_price_bubble, last_price_tag_geometry, last_price_tag_geometry_with_style,
    layout_param_dialog, legend_hit, price_tick_text_overlaps_bubble,
    price_tick_text_overlaps_bubble_with_font_size, resolved_indicator_color,
};
pub use svg_export::{SvgExportError, SvgExportOptions, export_scene_svg};
pub use theme::{Color, Theme, ThemeOverrides};
#[cfg(feature = "iana-timezone")]
pub use timezone::iana::{IanaTimeZone, IanaTimeZoneError};
pub use timezone::{ChartTimeZone, TimeZoneResolver};
pub use tooltip_formatter::{MAX_TOOLTIP_LINES, TooltipContext, TooltipFormatter};
