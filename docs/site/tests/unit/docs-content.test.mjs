import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { LOCALES } from '../../locales.mjs';

const TEST_DIR = dirname(fileURLToPath(import.meta.url));
const SITE_DIR = resolve(TEST_DIR, '../..');
const FORBIDDEN = new RegExp(['kline', 'charts'].join(''), 'i');

const PAGES = {
  'data-integration': {
    title: {
      en: 'Data Integration',
      zh: '数据接入',
      ja: 'データ連携',
      ko: '데이터 연동',
      de: 'Datenanbindung',
      fr: 'Intégration des données',
      es: 'Integración de datos',
      'pt-br': 'Integração de dados'
    },
    tokens: [
      'Bar', 'Tick', 'Series', 'Period', 'DataLoader', 'LoadRequest', 'LoadResponse',
      'LoadError', 'LoadStatus', 'RequestTicket', 'LoadKind', 'TickOutcome', 'DropReason',
      'before_ts', 'has_more_older', 'generation', 'push_tick', 'set_loader', 'load_latest',
      'load_older', 'retry_load', 'switch_symbol', 'switch_period', 'load_page_size',
      'Second1', 'Second5', 'Second15', 'Second30', 'Year1', 'PeriodSpec', 'PeriodUnit',
      'Custom', 'label', 'RealtimeStatus', 'RealtimeSink', 'RealtimeSinkClosed',
      'RealtimeUpdate', 'RealtimeBar', 'RealtimeSubscription', 'SubscribeRequest',
      'restart_realtime', 'stop_realtime', 'realtime_status', 'push_bar', 'apply_bar',
      'BarOutcome', 'BarDropReason', 'subscribe'
    ]
  },
  indicators: {
    title: {
      en: 'Indicators',
      zh: '指标',
      ja: 'インジケーター',
      ko: '지표',
      de: 'Indikatoren',
      fr: 'Indicateurs',
      es: 'Indicadores',
      'pt-br': 'Indicadores'
    },
    tokens: [
      'Ma', 'Ema', 'Vol', 'Macd', 'Boll', 'Kdj', 'Rsi', 'Sma', 'Bbi', 'Bias',
      'Brar', 'Cci', 'Dmi', 'Cr', 'Psy', 'Dma', 'Trix', 'Obv', 'Vr', 'Wr',
      'Mtm', 'Sar', 'Ao', 'Roc', 'Pvt', 'Emv', 'Avp',
      'IndicatorKind', 'IndicatorKey', 'default_params', 'IndicatorId', 'IndicatorBinding',
      'create_indicator', 'create_indicator_on_axis', 'remove_indicator',
      'toggle_indicator_output', 'set_indicator_key', 'open_param_dialog',
      'confirm_param_dialog', 'cancel_param_dialog', 'set_indicator_axis',
      'IndicatorDefinition', 'register_indicator', 'create_registered_indicator',
      'IndicatorParamSpec', 'IndicatorState', 'OutputSpec',
      'create_indicator_pane', 'remove_pane'
    ]
  },
  overlays: {
    title: {
      en: 'Overlays & Drawing',
      zh: '画线与覆盖物',
      ja: '描画とオーバーレイ',
      ko: '드로잉과 오버레이',
      de: 'Zeichnen & Overlays',
      fr: 'Dessin et Overlays',
      es: 'Dibujo y Overlays',
      'pt-br': 'Desenho e Overlays'
    },
    tokens: [
      'TrendLine', 'Ray', 'HorizontalLine', 'VerticalLine', 'Rect',
      'Fibonacci', 'FibRetracement', 'HorizontalRay', 'HorizontalSegment', 'VerticalRay',
      'VerticalSegment', 'StraightLine', 'PriceLine', 'ParallelChannel', 'ParallelStraightLine',
      'Brush', 'SimpleAnnotation', 'SimpleTag', 'OverlayStyle', 'SnapOptions',
      'overlay_toolbar', 'overlay_toolbar_groups', 'overlay_style_editor', 'create_overlay', 'select_overlay',
      'delete_selected_overlay', 'set_overlay_locked', 'set_overlay_visible', 'replace_overlays', 'set_overlay_style',
      'set_overlay_text', 'set_overlay_tool', 'overlay_store', 'serialize_overlays', 'deserialize_overlays',
      'OVERLAY_FORMAT_VERSION', 'OverlayLineStyle', 'line_width', 'line_style', 'show_labels',
      'fill', 'remove_overlay', 'OverlayColor', 'Dotted', 'OverlayFilter',
      'remove_overlays', 'parse_hex_color'
    ]
  },
  'api-view': {
    title: {
      en: 'View API Reference',
      zh: 'View API 速查',
      ja: 'View API リファレンス',
      ko: 'View API 빠른 참조',
      de: 'View-API-Referenz',
      fr: 'Référence de l’API View',
      es: 'Referencia de la API de View',
      'pt-br': 'Referência da API View'
    },
    tokens: [
      'new', 'set_data', 'set_turnover', 'set_loader', 'load_latest', 'load_older',
      'retry_load', 'switch_symbol', 'switch_period', 'push_tick', 'set_viewport',
      'scroll_to_real_time', 'zoom_at_coordinate', 'convert_to_pixel',
      'convert_from_pixel', 'visible_range', 'create_indicator',
      'create_indicator_on_axis', 'remove_indicator', 'toggle_indicator_output',
      'set_indicator_key', 'open_param_dialog', 'create_registered_indicator',
      'set_registered_indicator_params', 'add_y_axis', 'update_y_axis', 'remove_y_axis',
      'set_indicator_axis', 'create_overlay', 'replace_overlays', 'set_overlay_style',
      'set_overlay_text', 'overlay_toolbar_layout', 'apply_overlay_toolbar_action',
      'markers', 'replace_markers', 'clear_markers', 'dismiss_marker_detail',
      'set_theme', 'set_theme_overrides', 'toggle_theme', 'set_locale',
      'set_display_options', 'set_chart_style', 'set_tick_formatters',
      'set_tooltip_formatter', 'set_hotkeys', 'event_listener',
      'subscribe_chart_events', 'unsubscribe_chart_events', 'export_svg',
      'frame_stats', 'accessibility_summary', 'handle_input_event',
      'push_bar', 'realtime_status', 'restart_realtime', 'stop_realtime',
      'create_indicator_pane', 'create_registered_indicator_pane', 'remove_pane',
      'set_pane_height_ratio', 'set_pane_maximized', 'maximized_pane',
      'remove_overlay', 'zoom_enabled', 'scroll_enabled', 'set_zoom_enabled',
      'set_scroll_enabled', 'PanesChanged', 'ViewportAction'
    ]
  },
  'custom-indicators': {
    title: {
      en: 'Custom Indicators',
      zh: '自定义指标',
      ja: 'カスタムインジケーター',
      ko: '사용자 정의 지표',
      de: 'Eigene Indikatoren',
      fr: 'Indicateurs personnalisés',
      es: 'Indicadores personalizados',
      'pt-br': 'Indicadores personalizados'
    },
    tokens: [
      'IndicatorDefinition', 'Indicator', 'IndicatorState', 'IndicatorParamSpec',
      'IndicatorRegistry', 'IndicatorSpec', 'CustomIndicatorKey', 'IndicatorDefId',
      'IndicatorDefinitionError', 'IndicatorBuildError', 'OutputSpec', 'OutputDraw',
      'OutputColor', 'OutputId', 'step_with_turnover', 'snapshot', 'recompute_all',
      'IndicatorParams', 'register_indicator', 'create_registered_indicator',
      'create_registered_indicator_on_axis', 'set_registered_indicator_params',
      'indicator_registry', 'warmup', 'example.high-low-channel',
      'create_registered_indicator_pane', 'IndicatorCatalog', 'IndicatorOutputStyle',
      'IndicatorSnapshot', 'Step', 'Band'
    ]
  },
  'axes-and-formatting': {
    title: {
      en: 'Axes & Formatting',
      zh: '坐标轴与显示',
      ja: '軸とフォーマット',
      ko: '축과 서식',
      de: 'Achsen & Formatierung',
      fr: 'Axes et formatage',
      es: 'Ejes y formato',
      'pt-br': 'Eixos e formatação'
    },
    tokens: [
      'YAxis', 'YAxisId', 'YAxisSide', 'AxisRange', 'PriceScaleMode', 'inside', 'reverse',
      'Linear', 'Log', 'Percent', 'AxisLayoutOptions', 'DEFAULT_TIME_AXIS_HEIGHT',
      'DEFAULT_PRICE_AXIS_WIDTH', 'DEFAULT_PANE_GAP', 'DisplayOptions', 'TimeZoneOffset',
      'price_precision', 'group_thousands', 'trim_trailing_zeros', 'show_timezone_suffix',
      'AxisTickFormatters', 'PriceLabelContext', 'TimeLabelContext', 'TooltipFormatter',
      'TooltipContext', 'MAX_TOOLTIP_LINES', 'add_y_axis', 'update_y_axis', 'remove_y_axis',
      'set_indicator_axis', 'set_axis_layout_options', 'convert_to_pixel_on_axis',
      'convert_from_pixel_on_axis', 'set_tick_formatters', 'set_tooltip_formatter',
      'set_display_options', 'SymbolMeta', 'volume_precision', 'with_symbol_meta',
      'BigNumberStyle', 'format_big_number', 'International', 'Chinese'
    ]
  },
  events: {
    title: {
      en: 'Events',
      zh: '事件',
      ja: 'イベント',
      ko: '이벤트',
      de: 'Ereignisse',
      fr: 'Événements',
      es: 'Eventos',
      'pt-br': 'Eventos'
    },
    tokens: [
      'ChartEvent', 'ChartEventListener', 'ChartEventSubscriptionId', 'VisibleRangeChanged',
      'CrosshairChanged', 'OverlaysChanged', 'SelectionChanged', 'OverlayToolChanged',
      'MarkersChanged', 'MarkerInteractionChanged', 'Viewport', 'CrosshairState',
      'OverlayKind', 'ChartMarker', 'MarkerId', 'event_listener', 'set_event_listener',
      'subscribe_chart_events', 'unsubscribe_chart_events', 'clear_chart_event_subscriptions',
      'chart_event_subscription_count', 'with_handler', 'add_handler', 'remove_handler',
      'dispatch', 'RealtimeStatusChanged', 'RealtimeStatus',
      'PanesChanged', 'ViewportAction', 'ViewportActionKind', 'CandleBarClicked',
      'PaneDividerDragged', 'Pane', 'PaneId', 'Bar', 'CustomHotkey', 'SmolStr'
    ]
  },
  markers: {
    title: {
      en: 'Event Markers',
      zh: '事件标记',
      ja: 'イベントマーカー',
      ko: '이벤트 마커',
      de: 'Ereignismarkierungen',
      fr: 'Marqueurs d’événements',
      es: 'Marcadores de eventos',
      'pt-br': 'Marcadores de eventos'
    },
    tokens: [
      'ChartMarker', 'MarkerId', 'MarkerAnchor', 'MarkerSide', 'MarkerStyle', 'MarkerDetail',
      'MarkerError', 'MarkerTextField', 'MarkerAnchorField', 'validate_markers',
      'replace_markers', 'clear_markers', 'markers()', 'hovered_marker', 'active_marker',
      'dismiss_marker_detail', 'Bar', 'Point', 'Above', 'Below', 'color_index', 'lines',
      'DuplicateId', 'InvalidLabel', 'InvalidDetail', 'TextTooLong', 'InvalidColorIndex',
      'NonFiniteAnchor', 'MarkerInteractionChanged', 'MarkersChanged'
    ]
  },
  theming: {
    title: {
      en: 'Theming',
      zh: '主题与外观',
      ja: 'テーマと外観',
      ko: '테마와 화면 표시',
      de: 'Design & Darstellung',
      fr: 'Thèmes et apparence',
      es: 'Temas y apariencia',
      'pt-br': 'Temas e aparência'
    },
    tokens: [
      'Theme', 'ThemeOverrides', 'Color', 'Theme::dark', 'Theme::light', 'bg', 'grid',
      'axis_line', 'axis_text', 'up', 'down', 'volume_up', 'volume_down', 'crosshair',
      'tooltip_bg', 'tooltip_text', 'series_palette', 'set_theme', 'set_theme_overrides',
      'clear_theme_overrides', 'toggle_theme', 'is_light_theme', 'with_overrides',
      'apply_to', 'Locale', 'ZhCn', 'EnUs', 'set_locale', 'font_family', 'ChartStyle',
      'CandleSolid', 'CandleStroke', 'CandleUpStroke', 'CandleDownStroke', 'Ohlc', 'Area',
      'set_chart_style', 'rgba', 'hsla', 'OverlayColor'
    ]
  },
  'api-config': {
    title: {
      en: 'Configuration & Layout',
      zh: '配置与布局',
      ja: '設定とレイアウト',
      ko: '설정과 레이아웃',
      de: 'Konfiguration & Layout',
      fr: 'Configuration et mise en page',
      es: 'Configuración y diseño',
      'pt-br': 'Configuração e layout'
    },
    tokens: [
      'ChartConfig', 'chart_style', 'price_scale_mode', 'bar_width', 'right_padding_ratio',
      'font_family', 'diagnostics', 'layout', 'indicators', 'load_page_size', 'overlay_toolbar',
      'display', 'theme_toggle', 'overlay_toolbar_groups', 'overlay_style_editor',
      'show_last_price_line', 'responsive_price_axis', 'locale', 'tick_formatters',
      'tooltip_formatter', 'theme_overrides', 'hotkeys', 'single_pane', 'analysis_default',
      'single_main', 'ChartLayout', 'Pane', 'PaneKind', 'PaneId', 'IndicatorBinding',
      'default_analysis_indicators', 'AxisLayoutOptions', 'DEFAULT_BAR_WIDTH',
      'DEFAULT_RIGHT_PADDING_RATIO', 'DEFAULT_LOAD_LIMIT', 'DEFAULT_PRICE_AXIS_WIDTH',
      'DEFAULT_TIME_AXIS_HEIGHT', 'DEFAULT_PANE_GAP', 'MIN_PANE_HEIGHT',
      'COMPACT_PRICE_AXIS_BREAKPOINT', 'COMPACT_PRICE_AXIS_WIDTH', 'volume_precision',
      'zoom_enabled', 'scroll_enabled'
    ]
  },
  'api-types': {
    title: {
      en: 'Core Data Types',
      zh: '核心数据类型',
      ja: 'コアデータ型',
      ko: '핵심 데이터 타입',
      de: 'Kern-Datentypen',
      fr: 'Types de données de base',
      es: 'Tipos de datos base',
      'pt-br': 'Tipos de dados principais'
    },
    tokens: [
      'Bar', 'Tick', 'Period', 'SymbolId', 'Series',
      'DataLoader', 'LoadRequest', 'LoadResponse', 'LoadError', 'LoadKind',
      'LoadStatus', 'RequestTicket', 'LoadApply', 'DEFAULT_LOAD_LIMIT', 'TickOutcome',
      'DropReason', 'IndicatorKind', 'IndicatorId', 'IndicatorKey', 'IndicatorBinding',
      'IndicatorSpec', 'CustomIndicatorKey', 'IndicatorDefinition', 'IndicatorState', 'IndicatorParamSpec',
      'OutputSpec', 'Overlay', 'OverlayId', 'OverlayKind', 'OverlayStyle',
      'OverlayLineStyle', 'DataPoint', 'SnapOptions', 'OverlayEnvelope', 'ChartMarker',
      'MarkerId', 'MarkerAnchor', 'MarkerSide', 'MarkerStyle', 'MarkerDetail',
      'MarkerError', 'Viewport', 'PaneId', 'PaneInsert', 'PaneKind',
      'ChartLayout', 'Pane', 'YAxis', 'YAxisId', 'YAxisSide',
      'AxisRange', 'AxisLayoutOptions', 'PriceScaleMode', 'PriceScale', 'Theme',
      'ThemeOverrides', 'Color', 'DisplayOptions', 'TimeZoneOffset', 'Locale',
      'AxisTickFormatters', 'TimeLabelContext', 'TooltipFormatter', 'TooltipContext', 'MAX_TOOLTIP_LINES',
      'ChartEvent', 'ChartEventListener', 'ChartEventSubscriptionId', 'RealtimeStatusChanged', 'PanesChanged',
      'ViewportAction', 'ViewportActionKind', 'CandleBarClicked', 'PaneDividerDragged', 'overlay_store',
      'SymbolMeta', 'PeriodSpec', 'PeriodUnit', 'volume_precision', 'OverlayColor',
      'OverlayFilter', 'OverlayRemoval', 'IndicatorCatalog', 'IndicatorOutputStyle', 'IndicatorSnapshot',
      'CustomHotkeyBinding', 'BigNumberStyle', 'format_big_number', 'CustomHotkey'
    ]
  },
  faq: {
    title: {
      en: 'FAQ & Troubleshooting',
      zh: '常见问题',
      ja: 'FAQ とトラブルシューティング',
      ko: 'FAQ 및 문제 해결',
      de: 'FAQ & Fehlerbehebung',
      fr: 'FAQ et dépannage',
      es: 'Preguntas frecuentes',
      'pt-br': 'Perguntas frequentes'
    },
    tokens: [
      'gpui = "=0.3.0"', '1.101', 'edition 2024', 'Series', 'Bar', 'push_tick', 'cx.notify',
      'set_loader', 'load_latest', 'load_older', 'TimeZoneOffset', 'DisplayOptions',
      'register_indicator', 'create_registered_indicator', 'IndicatorBuildError',
      'set_registered_indicator_params', 'open_param_dialog', 'overlay_toolbar',
      'overlay_style_editor', 'overlay_store', 'replace_markers', 'MarkerDetail', 'WebGPU',
      'WebGL2', 'embed=1', 'export_svg', 'P95', '15%', 'macOS arm64'
    ]
  },
  migration: {
    title: {
      en: 'Versions & Compatibility',
      zh: '版本与兼容',
      ja: 'バージョンと互換性',
      ko: '버전과 호환성',
      de: 'Versionen & Kompatibilität',
      fr: 'Versions et compatibilité',
      es: 'Versiones y compatibilidad',
      'pt-br': 'Versões e compatibilidade'
    },
    tokens: [
      '0.2.0', '0.1.0', 'SemVer', 'ChartEvent', 'MarkersChanged',
      'MarkerInteractionChanged', 'Layer', 'Marker', 'OverlayToolChanged', 'ChartMarker',
      'MarkerId', 'MarkerAnchor', 'MarkerSide', 'MarkerStyle', 'MarkerDetail', 'MarkerError',
      'validate_markers', 'markers', 'replace_markers', 'clear_markers', 'hovered_marker',
      'active_marker', 'dismiss_marker_detail', 'overlay_store', 'gpui = "=0.3.0"',
      '1.101', 'edition 2024', 'Apache-2.0', 'macOS arm64', 'non_exhaustive',
      'volume_precision', 'PeriodSpec', 'PeriodUnit', 'set_symbol_meta',
      'ChartConfig', 'zoom_enabled', 'scroll_enabled',
      'PanesChanged', 'ViewportAction', 'ViewportActionKind', 'CandleBarClicked',
      'PaneDividerDragged'
    ]
  },
  charts: {
    title: {
      en: 'Charts & Panes',
      zh: '图表与窗格',
      ja: 'チャートとペイン',
      ko: '차트와 패널',
      de: 'Charts & Bereiche',
      fr: 'Graphiques et panneaux',
      es: 'Gráficos y paneles',
      'pt-br': 'Gráficos e painéis'
    },
    tokens: [
      'ChartStyle', 'CandleSolid', 'CandleStroke', 'CandleUpStroke', 'CandleDownStroke',
      'Ohlc', 'Area', 'set_chart_style', 'ChartStyle::ALL', 'as_str', 'ChartLayout', 'Pane',
      'PaneKind', 'PaneId', 'height_ratio', 'DIVIDER_HIT_TOLERANCE', 'MIN_PANE_HEIGHT',
      'DEFAULT_TIME_AXIS_HEIGHT', 'DEFAULT_PRICE_AXIS_WIDTH', 'DEFAULT_PANE_GAP',
      'analysis_default', 'single_pane', 'solved_layout', 'resizing_divider',
      'show_last_price_line', 'push_tick', 'set_data', 'TooltipFormatter',
      'MAX_TOOLTIP_LINES', 'CrosshairChanged', 'LodLevel', 'Full', 'Thin', 'Line',
      'Column', 'decide_lod', '64-bar', 'bar_width',
      'PaneInsert', 'create_indicator_pane', 'remove_pane', 'set_pane_height_ratio',
      'set_pane_maximized', 'maximized_pane', 'PanesChanged', 'PaneDividerDragged'
    ]
  },
  interaction: {
    title: {
      en: 'Interaction & Hotkeys',
      zh: '交互与快捷键',
      ja: '操作とショートカット',
      ko: '상호작용과 단축키',
      de: 'Interaktion & Tastenkürzel',
      fr: 'Interaction et raccourcis',
      es: 'Interacción y atajos',
      'pt-br': 'Interação e atalhos'
    },
    tokens: [
      'HotkeyKey', 'HotkeyAction', 'HotkeyBinding', 'HotkeyBindings', 'Modifiers',
      'Character', 'ArrowLeft', 'ArrowRight', 'Home', 'End',
      'PageUp', 'PageDown', 'Plus', 'Minus', 'Escape',
      'Delete', 'Tab', 'Space', 'ScrollLeft', 'ScrollRight',
      'ScrollPageUp', 'ScrollPageDown', 'ScrollToStart', 'ScrollToEnd', 'ScrollToRealTime',
      'ZoomIn', 'ZoomOut', 'Cancel', 'DeleteSelectedOverlay', 'ToggleTheme',
      'Suppress', 'with_builtin_enabled', 'with_binding', 'action_for', 'set_hotkeys',
      'hotkeys', 'DRAG_START_THRESHOLD_PX', 'WHEEL_ZOOM_SENSITIVITY', 'KEYBOARD_PAN_FRACTION', 'KEYBOARD_ZOOM_FACTOR',
      'FocusLost', 'accessibility_summary', 'resizing_divider', 'CrosshairChanged', 'zoom_enabled',
      'scroll_enabled', 'set_zoom_enabled', 'set_scroll_enabled', 'ViewportAction', 'ViewportActionKind',
      'CandleBarClicked', 'PaneDividerDragged', 'CustomHotkeyBinding', 'with_custom_binding', 'CustomHotkey',
      'HotkeyBindingError', 'custom_action_for'
    ]
  },
  examples: {
    title: {
      en: 'Examples & Recipes',
      zh: '示例与配方',
      ja: 'サンプルとレシピ',
      ko: '예제와 레시피',
      de: 'Beispiele & Rezepte',
      fr: 'Exemples et recettes',
      es: 'Ejemplos y recetas',
      'pt-br': 'Exemplos e receitas'
    },
    tokens: [
      'basic_candles', 'loader_demo', 'realtime_feed', 'p6_overlay_demo',
      'custom_indicator', 'p0_spike', 'p7_bench', 'p8_scale_bench',
      'p10_fullview_bench', 'p17b_workloads', '--crosshair-demo', '--frame-bench',
      '--p6-demo', '--showcase', 'ChartConfig', 'Series::new', 'Period', 'set_data',
      'push_tick', 'Tick', 'serialize_overlays', 'deserialize_overlays',
      'replace_overlays', 'overlay_store', 'CustomIndicatorKey', 'register_indicator',
      'create_registered_indicator', 'ChartEvent', 'VisibleRangeChanged',
      'subscribe_chart_events', 'unsubscribe_chart_events', 'ThemeOverrides',
      'set_theme_overrides', 'AxisTickFormatters', 'TooltipFormatter',
      'SvgExportOptions', 'export_svg', 'set_chart_style', 'ChartStyle', 'toggle_theme',
      'realtime_subscription', 'showcase_0_3', 'custom_extensions_0_4', 'push_bar', 'SymbolMeta',
      'set_symbol_meta', 'create_indicator_pane', 'remove_overlay', 'PanesChanged',
      'ViewportAction'
    ]
  },
  errors: {
    title: {
      en: 'Errors & Validation',
      zh: '错误与校验',
      ja: 'エラーと検証',
      ko: '오류와 검증',
      de: 'Fehler & Validierung',
      fr: 'Erreurs et validation',
      es: 'Errores y validación',
      'pt-br': 'Erros e validação'
    },
    tokens: [
      'BarError', 'TickError', 'SeriesError', 'LoadError', 'LoadStatus', 'ScaleError',
      'ScaleWarning', 'OverlayError', 'MarkerError', 'IndicatorParamError',
      'IndicatorDefinitionError', 'IndicatorBuildError', 'OverlayEnvelopeError',
      'SvgExportError', 'NonFinite', 'InvalidOhlc', 'NegativeVolume',
      'NonIncreasingTimestamp', 'PrependNotOlder', 'InvalidTick', 'TurnoverLength',
      'InvalidTurnover', 'WrongCount', 'NotInteger', 'OutOfRange', 'InvalidRelation',
      'localized_message', 'UnknownDefinition', 'Duplicate', 'WrongAnchorCount',
      'InvalidLineWidth', 'TooManyAnchors', 'UnexpectedText', 'IdExhausted',
      'UnsupportedVersion', 'InvalidOverlay', 'InvalidDetail', 'InvalidColorIndex',
      'NonFiniteAnchor', 'NonPositiveLogRange', 'NonPositiveForLog',
      'PercentReferenceFallback', 'NotRendered', 'OVERLAY_FORMAT_VERSION', 'validate',
      'validate_overlays', 'validate_markers', 'retryable', 'retry_load', 'LoadApply',
      'Stale', 'Ignored'
    ]
  },
  'ai-assistants': {
    title: {
      en: 'AI Assistants & LLMs',
      zh: 'AI 助手与大模型',
      ja: 'AI アシスタントと LLM',
      ko: 'AI 어시스턴트와 LLM',
      de: 'KI-Assistenten & LLMs',
      fr: 'Assistants IA et LLM',
      es: 'Asistentes de IA y LLM',
      'pt-br': 'Assistentes de IA e LLMs'
    },
    tokens: [
      'llms.txt', 'llms-full.txt', 'SKILL.md', 'ai/skills/klinegp',
      'gpui = "=0.3.0"', 'cargo check',
      'https://pengwow.github.io/KLineGP/llms.txt',
      'https://pengwow.github.io/KLineGP/ai/skills/klinegp/SKILL.md'
    ]
  },
  environment: {
    title: {
      en: 'Environment & Platforms',
      zh: '环境与平台',
      ja: '環境とプラットフォーム',
      ko: '환경과 플랫폼',
      de: 'Umgebung & Plattformen',
      fr: 'Environnement et plateformes',
      es: 'Entorno y plataformas',
      'pt-br': 'Ambiente e plataformas'
    },
    tokens: [
      '1.101.0', 'edition 2024', 'rust-toolchain.toml', 'gpui = "=0.3.0"',
      'gpui_platform', 'font-kit', 'wayland', 'runtime_shaders', 'x11', 'multithreaded',
      'wasm32-unknown-unknown', 'gpui-test-support', 'p17-present-probe',
      'TestAppContext', 'gpui/profiler', 'WebGPU', 'WebGL2', 'Node 22', 'VitePress',
      'Trunk', '0.22.2', 'wasm-bindgen-cli', '0.2.130', 'embed=1', '1280', '596',
      'macOS arm64', 'Apple M4', '15%', 'P95', 'package.json', 'node_modules',
      'ubuntu-latest', 'windows-latest', 'Linux x86_64', 'Windows x86_64',
      'cargo check --workspace --all-targets', 'cargo test -p klinegp-core --all-targets',
      'cargo test -p klinegp-gpui --features gpui-test-support'
    ]
  },
  terminal: {
    title: {
      en: 'Terminal TUI',
      zh: '终端 TUI',
      ja: 'ターミナル TUI',
      ko: '터미널 TUI',
      de: 'Terminal-TUI',
      fr: 'TUI terminal',
      es: 'TUI de terminal',
      'pt-br': 'TUI de terminal'
    },
    tokens: [
      'TuiApp', 'Input', 'PointerInput', 'replace_overlays', 'replace_markers',
      'apply_tick', 'apply_bar', 'non_exhaustive', 'CursorLeft', 'TogglePlayback',
      '--play', '--speed', '--theme', '--once', '--ansi', '30x12'
    ]
  },
  aggregation: {
    title: {
      en: 'Tick Aggregation',
      zh: '逐笔聚合',
      ja: 'ティック集約',
      ko: '틱 집계',
      de: 'Tick-Aggregation',
      fr: 'Agrégation des ticks',
      es: 'Agregación de ticks',
      'pt-br': 'Agregação de ticks'
    },
    tokens: [
      'klinegp-agg', 'TradeTick', 'AggregationConfig', 'TradingSession', 'TickAggregator',
      'AggregationBatch', 'PeriodUpdate', 'ClosedBar', 'TickIssue', 'TickDisposition',
      'TickField', 'seed', 'snapshot', 'iana-timezone', 'Day1', 'Week1', 'Month1', 'Year1',
      'Custom', 'with_timezone', 'with_session', 'is_open', 'push', 'NotTradingTime',
      'OutOfOrder', 'Duplicate', 'InvalidTick', 'SeedError', 'AggregationConfigError',
      'ChartTimeZone', 'Bar', 'Period'
    ]
  },
  'local-development': {
    title: {
      en: 'Local Development',
      zh: '本地开发与贡献',
      ja: 'ローカル開発と貢献',
      ko: '로컬 개발과 기여',
      de: 'Lokale Entwicklung',
      fr: 'Développement local',
      es: 'Desarrollo local',
      'pt-br': 'Desenvolvimento local'
    },
    tokens: [
      'klinegp-core', 'klinegp-gpui', 'klinegp', 'preview-web', 'preview-desktop',
      'preview-data', 'docs/site', 'cargo fmt', 'cargo clippy', 'cargo test',
      'gpui-test-support', 'trunk', 'wasm32-unknown-unknown', 'bench_gate.sh',
      'frame_gate.sh', 'fullview_gate.sh', '--update', '15%', 'P95', 'npm ci',
      'docs:dev', 'docs:build', 'test:unit', 'test:browser', 'assemble', 'check:site',
      'docs-map.mjs', 'allSlugs', 'docs-content.test.mjs', 'Node 22', 'VitePress',
      'docs/benchmark.md', 'docs/releasing.md', 'CHANGELOG.md', 'feat', 'fix', 'docs',
      'refactor', 'test', 'chore', 'demo/preview-desktop/Cargo.toml'
    ]
  }
};

function guideFile(locale, slug) {
  const dir = locale.dir ? resolve(SITE_DIR, locale.dir, 'guide') : resolve(SITE_DIR, 'guide');
  return resolve(dir, slug + '.md');
}

function readFrontmatter(source) {
  const block = /^---\r?\n([\s\S]*?)\r?\n---/.exec(source)?.[1];
  assert.ok(block, 'frontmatter block');
  return Object.fromEntries(
    block
      .split(/\r?\n/)
      .filter((line) => /^[A-Za-z0-9_-]+:/.test(line))
      .map((line) => {
        const index = line.indexOf(':');
        return [line.slice(0, index), line.slice(index + 1).trim()];
      })
  );
}

function fenceCount(markdown) {
  return (markdown.match(/^```/gm) || []).length;
}

function relativeLinks(markdown) {
  return [...markdown.matchAll(/\]\(([^)#\s]+\.md)(?:#[^)]+)?\)/g)]
    .map((match) => match[1])
    .filter((target) => !target.includes('://'));
}

function escapeRegExp(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

// 词边界匹配：避免 `Ma` 命中 `Macd`、`Cr` 命中 `Create` 之类的子串误判
function tokenPattern(token) {
  return new RegExp('(?<![A-Za-z0-9_])' + escapeRegExp(token) + '(?![A-Za-z0-9_])');
}

test('new guide pages exist in all eight locales with matching titles, H1, fences and links', () => {
  for (const [slug, spec] of Object.entries(PAGES)) {
    const englishFile = guideFile(LOCALES[0], slug);
    assert.ok(existsSync(englishFile), LOCALES[0].code + '/' + slug + ' missing');
    const english = readFileSync(englishFile, 'utf8');
    for (const locale of LOCALES) {
      const file = guideFile(locale, slug);
      assert.ok(existsSync(file), locale.code + '/' + slug + ' missing');
      const source = readFileSync(file, 'utf8');
      const meta = readFrontmatter(source);
      assert.equal(meta.title, spec.title[locale.code], locale.code + '/' + slug + ' title');
      assert.ok(meta.description && meta.description.length > 10, locale.code + '/' + slug + ' description');
      const h1 = /^# (.+)$/m.exec(source)?.[1]?.trim();
      assert.equal(h1, spec.title[locale.code], locale.code + '/' + slug + ' H1');
      assert.equal(
        fenceCount(source),
        fenceCount(english),
        locale.code + '/' + slug + ' code fence parity'
      );
      const dir = dirname(file);
      for (const target of relativeLinks(source)) {
        const name = target.split('/').pop();
        assert.ok(existsSync(resolve(dir, name)), locale.code + '/' + slug + ' link target ' + target);
      }
    }
  }
});

test('new guide pages carry the required technical tokens in every locale', () => {
  for (const [slug, spec] of Object.entries(PAGES)) {
    for (const locale of LOCALES) {
      const file = guideFile(locale, slug);
      assert.ok(existsSync(file), locale.code + '/' + slug + ' missing');
      const source = readFileSync(file, 'utf8');
      for (const token of spec.tokens) {
        assert.match(
          source,
          tokenPattern(token),
          locale.code + '/' + slug + ' missing token: ' + token
        );
      }
    }
  }
});

test('new guide pages avoid the forbidden reference-site keyword and internal records', () => {
  for (const slug of Object.keys(PAGES)) {
    for (const locale of LOCALES) {
      const file = guideFile(locale, slug);
      assert.ok(existsSync(file), locale.code + '/' + slug + ' missing');
      const source = readFileSync(file, 'utf8');
      assert.equal(FORBIDDEN.test(source), false, locale.code + '/' + slug + ' has forbidden keyword');
      assert.equal(/\/(?:superpowers|adr|research)\//i.test(source), false, locale.code + '/' + slug + ' internal link');
      assert.equal(/\/docs\/benchmarks\//i.test(source), false, locale.code + '/' + slug + ' baseline link');
    }
  }
});

test('getting-started install pins match the workspace version in every locale', () => {
  const workspaceToml = readFileSync(resolve(SITE_DIR, '../..', 'Cargo.toml'), 'utf8');
  const version = /^\[workspace\.package\][\s\S]*?^version\s*=\s*"([^"]+)"/m.exec(workspaceToml)?.[1];
  assert.ok(version && /^\d+\.\d+\.\d+$/.test(version), 'workspace semver version');
  for (const locale of LOCALES) {
    const source = readFileSync(guideFile(locale, 'getting-started'), 'utf8');
    assert.ok(source.includes(`klinegp = "${version}"`), locale.code + ' klinegp pin');
    assert.ok(source.includes(`klinegp-core = "${version}"`), locale.code + ' klinegp-core pin');
    for (const match of source.matchAll(/klinegp-core = "([^"]+)"/g)) {
      assert.equal(match[1], version, locale.code + ' klinegp-core version');
    }
  }
});
