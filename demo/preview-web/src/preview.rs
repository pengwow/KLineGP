//! 预览宿主：顶栏控制、合成标的/周期切换、指标/时区/设置弹层，以及 KLineGP 图表实体。

use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, ElementId, Entity, FontWeight, Image, ImageFormat, IntoElement,
    ParentElement, Render, Role, SharedString, Stateful, Styled, Task, Window, div, img, px, rgb,
};
use klinegp::{
    BigNumberStyle, ChartConfig, ChartEvent, ChartLayout, ChartMarker, ChartStyle, ChartTimeZone,
    Color, CustomHotkeyBinding, DataPoint, DisplayOptions, HotkeyBindings, HotkeyKey,
    IndicatorBinding, IndicatorCatalog, IndicatorId, IndicatorKey, IndicatorKind,
    IndicatorOutputStyle, IndicatorSnapshot, IndicatorSpec, KLineChartView, Locale, MarkerAnchor,
    MarkerDetail, MarkerId, MarkerShape, MarkerSide, MarkerStyle, Modifiers, OverlayColor,
    OverlayFilter, OverlayKind, OverlayLineStyle, OverlayRemoval, OverlayStyle, Pane, PaneId,
    PaneInsert, PaneKind, Period, PriceScaleMode, Series, SymbolMeta, Theme, TickOutcome,
    TimeZoneOffset, YAxis, deserialize_overlays, format_big_number, serialize_overlays,
};
use wasm_bindgen::{JsCast, JsValue};

use crate::embed::{BridgeState, EmbedBridge, EmbedMode, HostCommand, PeriodId, SpeedId, ThemeId};
use crate::matrix::MatrixView;

use klinegp_preview_data::{self as data, SYMBOLS, TIMEFRAMES};

const BG: u32 = 0x0a0e14;
const CHROME_TOP: u32 = 0x10151d;
const CHROME_SUB: u32 = 0x0c1118;
const BORDER: u32 = 0x1f2b3a;
const SURFACE: u32 = 0x131b26;
const SURFACE_HOVER: u32 = 0x1b2737;
const TEXT: u32 = 0xe6edf3;
const MUTED: u32 = 0x8b98a9;
const ACCENT: u32 = 0x2f6feb;
const ACCENT_HOVER: u32 = 0x3d7ff5;
const MODAL_BG: u32 = 0x111823;
const MODAL_BORDER: u32 = 0x2c3c50;
const MODAL_ROW: u32 = 0x0f1620;
const MODAL_SELECTED: u32 = 0x182b45;
const MODAL_SELECTED_BORDER: u32 = 0x365f97;
const FOCUS_RING: u32 = 0x93c5fd;
const TIMEZONE_OFFSETS: [i32; 6] = [0, -480, -300, 60, 480, 540];
const MARKET_PANEL_WIDTH: f32 = 252.0;
const MARKET_PANEL_PADDING: f32 = 12.0;
const RECENT_TRADES_VISIBLE: usize = 3;
/// 完整 Demo 在视口窄于该宽度时切换为紧凑布局：盘口不再占用图表行宽，改为可开关的浮层，
/// 顶栏也改为可换行的紧凑排布。原桌面顶栏在 1280px 以下会横向裁切次要控件，
/// 因此与站点宽屏断点对齐：1280px 及以上的宽屏保持原桌面布局，嵌入模式不受该阈值影响。
const COMPACT_LAYOUT_WIDTH: f32 = 1280.0;
const MARKET_BID: u32 = 0x3fb950;
const MARKET_ASK: u32 = 0xf85149;
/// 顶栏 GitHub 入口打开的仓库地址。
const GITHUB_URL: &str = "https://github.com/pengwow/KLineGP";
/// 预置演示画线的自定义颜色（琥珀色）：让 0.4 样式面板的 hex 输入框一选中就能看到非调色板值。
const DEMO_OVERLAY_COLOR: Color = Color {
    r: 240,
    g: 180,
    b: 40,
    a: 255,
};
/// 宿主 hex 颜色 API 演示用预设值。
const DEMO_HEX_PRESET: &str = "#7C4DFF";
/// 0.4 自定义热键动作 id（`ChartEvent::CustomHotkey { id }` 携带）。
const TOGGLE_BAND_STYLE_ACTION: &str = "demo.toggle-band-style";
const CLEAR_UNLOCKED_ACTION: &str = "demo.clear-unlocked-overlays";
/// 顶栏品牌位内嵌的 30×30 品牌标记，由 GPUI 的 SVG 解码器栅格化后绘制。
static BRAND_MARK: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        include_bytes!("../assets/brand-mark.svg").to_vec(),
    ))
});

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Symbols,
    Indicators,
    Timezone,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Chart,
    Matrix,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IndicatorChoice {
    Ma,
    Ema,
    Boll,
    Vol,
    Macd,
    Rsi,
    Kdj,
    Wr,
    Channel,
    StepBand,
}

impl IndicatorChoice {
    const MAIN: [Self; 5] = [
        Self::Ma,
        Self::Ema,
        Self::Boll,
        Self::Channel,
        Self::StepBand,
    ];
    const SUB: [Self; 5] = [Self::Vol, Self::Macd, Self::Rsi, Self::Kdj, Self::Wr];

    fn label(self, locale: Locale) -> &'static str {
        let en = locale == Locale::EnUs;
        match self {
            Self::Ma => {
                if en {
                    "Moving Average (MA)"
                } else {
                    "移动平均线 (MA)"
                }
            }
            Self::Ema => {
                if en {
                    "Exponential MA (EMA)"
                } else {
                    "指数平滑均线 (EMA)"
                }
            }
            Self::Boll => {
                if en {
                    "Bollinger Bands (BOLL)"
                } else {
                    "布林线 (BOLL)"
                }
            }
            Self::Vol => {
                if en {
                    "Volume (VOL)"
                } else {
                    "成交量 (VOL)"
                }
            }
            Self::Macd => "MACD",
            Self::Rsi => {
                if en {
                    "Relative Strength (RSI)"
                } else {
                    "相对强弱指标 (RSI)"
                }
            }
            Self::Kdj => {
                if en {
                    "Stochastic (KDJ)"
                } else {
                    "随机指标 (KDJ)"
                }
            }
            Self::Wr => {
                if en {
                    "Williams %R (WR)"
                } else {
                    "威廉指标 (WR)"
                }
            }
            Self::Channel => {
                if en {
                    "High-Low Channel · Rust custom (20)"
                } else {
                    "最高最低通道 · Rust 自定义 (20)"
                }
            }
            Self::StepBand => {
                if en {
                    "Step + Band · catalog custom (20)"
                } else {
                    "阶梯 + 带状 · 目录自定义 (20)"
                }
            }
        }
    }

    /// 内置指标种类；`CHANNEL` / `STEPBAND` 是自定义指标，没有内置种类。
    fn builtin_kind(self) -> Option<IndicatorKind> {
        match self {
            Self::Ma => Some(IndicatorKind::Ma),
            Self::Ema => Some(IndicatorKind::Ema),
            Self::Boll => Some(IndicatorKind::Boll),
            Self::Vol => Some(IndicatorKind::Vol),
            Self::Macd => Some(IndicatorKind::Macd),
            Self::Rsi => Some(IndicatorKind::Rsi),
            Self::Kdj => Some(IndicatorKind::Kdj),
            Self::Wr => Some(IndicatorKind::Wr),
            Self::Channel | Self::StepBand => None,
        }
    }

    /// 自定义指标的定义 id；内置指标返回 `None`。用于按 `IndicatorSpec::Custom` 精确匹配实例，
    /// 避免同一主图有多个自定义指标时按 `builtin_key().is_none()` 误删其它实例。
    fn custom_definition_id(self) -> Option<&'static str> {
        match self {
            Self::Channel => Some(data::custom_indicator::CHANNEL_DEFINITION_ID),
            Self::StepBand => Some(data::step_band::STEP_BAND_DEFINITION_ID),
            _ => None,
        }
    }

    /// 勾选自定义指标时用于 `create_registered_indicator` 的键。
    fn custom_key(self) -> Option<klinegp::CustomIndicatorKey> {
        match self {
            Self::Channel => Some(data::custom_indicator::channel_key()),
            Self::StepBand => Some(data::step_band::step_band_key()),
            _ => None,
        }
    }

    /// 勾选该选项时运行时创建的内置指标键；`CHANNEL` 走自定义指标注册表。
    fn builtin_keys(self) -> Vec<IndicatorKey> {
        match self {
            Self::Ma => vec![
                IndicatorKey::ma(5),
                IndicatorKey::ma(10),
                IndicatorKey::ma(30),
                IndicatorKey::ma(60),
            ],
            Self::Ema => vec![IndicatorKey::ema(20)],
            Self::Boll => vec![IndicatorKey::boll(20, 2.0)],
            Self::Vol => vec![IndicatorKey::vol()],
            Self::Macd => vec![IndicatorKey::macd(12, 26, 9)],
            Self::Rsi => vec![IndicatorKey::rsi(&[6, 12, 24])],
            Self::Kdj => vec![IndicatorKey::kdj(9, 3, 3)],
            Self::Wr => vec![IndicatorKey::wr(&[6, 10, 14])],
            Self::Channel | Self::StepBand => Vec::new(),
        }
    }

    /// 按指标种类匹配已有实例，这样图例里改过参数的实例仍归属原选项。
    fn matches_key(self, key: &IndicatorKey) -> bool {
        self.builtin_kind() == Some(key.kind)
    }

    fn is_sub(self) -> bool {
        Self::SUB.contains(&self)
    }

    fn is_custom(self) -> bool {
        matches!(self, Self::Channel | Self::StepBand)
    }

    fn checked(self, selection: &IndicatorSelection) -> bool {
        match self {
            Self::Ma => selection.ma,
            Self::Ema => selection.ema,
            Self::Boll => selection.boll,
            Self::Vol => selection.vol,
            Self::Macd => selection.macd,
            Self::Rsi => selection.rsi,
            Self::Kdj => selection.kdj,
            Self::Wr => selection.wr,
            Self::Channel => selection.channel,
            Self::StepBand => selection.step_band,
        }
    }

    fn toggle(self, selection: &mut IndicatorSelection) {
        let slot = match self {
            Self::Ma => &mut selection.ma,
            Self::Ema => &mut selection.ema,
            Self::Boll => &mut selection.boll,
            Self::Vol => &mut selection.vol,
            Self::Macd => &mut selection.macd,
            Self::Rsi => &mut selection.rsi,
            Self::Kdj => &mut selection.kdj,
            Self::Wr => &mut selection.wr,
            Self::Channel => &mut selection.channel,
            Self::StepBand => &mut selection.step_band,
        };
        *slot = !*slot;
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct IndicatorSelection {
    pub(crate) ma: bool,
    pub(crate) ema: bool,
    pub(crate) boll: bool,
    pub(crate) vol: bool,
    pub(crate) macd: bool,
    pub(crate) rsi: bool,
    pub(crate) kdj: bool,
    pub(crate) wr: bool,
    /// 编译期 Rust 自定义指标；通过共享目录创建。
    pub(crate) channel: bool,
    /// 0.4 新输出类型演示指标（Step + Band），同样由共享目录提供定义。
    pub(crate) step_band: bool,
}

impl Default for IndicatorSelection {
    fn default() -> Self {
        Self {
            ma: true,
            ema: false,
            boll: false,
            vol: true,
            macd: true,
            rsi: true,
            kdj: false,
            wr: false,
            channel: true,
            step_band: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct MarketDataSettings {
    enabled: bool,
    depth: usize,
    recent_trades: bool,
}

impl Default for MarketDataSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            depth: data::DEFAULT_ORDER_BOOK_DEPTH,
            recent_trades: true,
        }
    }
}

struct DemoState {
    locale: Locale,
    symbol_index: usize,
    period: Period,
    light_theme: bool,
    chart_style: ChartStyle,
    price_scale_mode: PriceScaleMode,
    timezone_minutes: i32,
    zoom_enabled: bool,
    scroll_enabled: bool,
    indicators: IndicatorSelection,
    market: MarketDataSettings,
    /// 宿主大数显示风格（仅宿主文本；不影响图表轴/图例格式化）。默认跟随界面语言。
    big_number_style: BigNumberStyle,
}

impl Default for DemoState {
    fn default() -> Self {
        Self {
            locale: Locale::EnUs,
            symbol_index: data::DEFAULT_SYMBOL_INDEX,
            period: Period::Min1,
            light_theme: false,
            chart_style: ChartStyle::CandleSolid,
            price_scale_mode: PriceScaleMode::Linear,
            timezone_minutes: 0,
            zoom_enabled: true,
            scroll_enabled: true,
            indicators: IndicatorSelection::default(),
            market: MarketDataSettings::default(),
            big_number_style: BigNumberStyle::International,
        }
    }
}

pub struct PreviewApp {
    chart: Entity<KLineChartView>,
    matrix: Option<Entity<MatrixView>>,
    view: ViewMode,
    embed_mode: Option<EmbedMode>,
    embed_bridge: Option<Rc<EmbedBridge>>,
    boot_hidden: bool,
    state: DemoState,
    panel: Option<Panel>,
    playback: PlaybackState,
    playback_task: Option<Task<()>>,
    /// 紧凑视口下盘口浮层是否展开；宽屏与嵌入模式始终忽略该状态。
    narrow_market_open: bool,
    /// 0.4 共享只读指标目录：工作台每次建图/重建都挂载同一 `Arc`，矩阵不接入。
    catalog: Arc<IndicatorCatalog>,
    /// 自定义热键回调只入队动作 id，由 `hotkey_task` 定时消费并更新 View。
    pending_hotkeys: Arc<Mutex<Vec<String>>>,
    hotkey_task: Option<Task<()>>,
    /// `HistoryChanged` 只置脏标记，由同一个 50 ms 轮询通知 PreviewApp 刷新 Undo/Redo 按钮。
    history_dirty: Arc<AtomicBool>,
    /// 宿主操作/自定义热键的轻量反馈（显示为底部浮层提示）。
    notice: Option<SharedString>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlaybackSpeed {
    One,
    Four,
    Sixteen,
}

impl PlaybackSpeed {
    const ALL: [Self; 3] = [Self::One, Self::Four, Self::Sixteen];

    fn label(self) -> &'static str {
        match self {
            Self::One => "1×",
            Self::Four => "4×",
            Self::Sixteen => "16×",
        }
    }

    fn interval(self) -> Duration {
        match self {
            Self::One => Duration::from_millis(500),
            Self::Four => Duration::from_millis(125),
            Self::Sixteen => Duration::from_millis(31),
        }
    }
}

struct PlaybackState {
    playing: bool,
    speed: PlaybackSpeed,
    ticks: u64,
    rolled: u64,
    last_price: Option<f64>,
    reference_price: f64,
    base_closed: usize,
    feed: Option<data::TickFeed>,
    order_book: Option<data::OrderBookFeed>,
    recent_trades: VecDeque<data::TradePrint>,
}

impl PlaybackState {
    fn new(state: &DemoState, series: &Series) -> Self {
        let reference_price = series.last().map(|bar| bar.close).unwrap_or(0.0);
        Self {
            playing: false,
            speed: PlaybackSpeed::One,
            ticks: 0,
            rolled: 0,
            last_price: None,
            reference_price,
            base_closed: series.len_closed(),
            feed: series
                .last()
                .map(|last_bar| data::TickFeed::new(state.symbol_index, state.period, last_bar)),
            order_book: series.last().map(|last_bar| {
                data::OrderBookFeed::new(state.symbol_index, state.period, last_bar.close)
            }),
            recent_trades: VecDeque::with_capacity(data::RECENT_TRADES_LIMIT),
        }
    }

    fn total_bars(&self) -> u64 {
        self.base_closed as u64 + self.rolled + u64::from(self.ticks > 0)
    }
}

pub(crate) fn localized(locale: Locale, en: &'static str, zh: &'static str) -> &'static str {
    if locale == Locale::EnUs { en } else { zh }
}

pub(crate) fn format_count(value: u64) -> String {
    let digits = value.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (len - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// 宿主大数格式默认跟随界面语言：英文用 K/M/B/T，中文用 万/亿/万亿。
pub(crate) fn default_big_number_style(locale: Locale) -> BigNumberStyle {
    if locale == Locale::EnUs {
        BigNumberStyle::International
    } else {
        BigNumberStyle::Chinese
    }
}

/// 以 2 位小数缩写宿主计数（Tick 数、K 线数等），仅用于宿主文本展示。
pub(crate) fn format_big_count(value: u64, style: BigNumberStyle) -> String {
    format_big_number(value as f64, 2, style)
}

pub(crate) fn format_price(price: f64) -> String {
    format!("{:.*}", data::price_decimals(price), price)
}

fn format_signed_price(change: f64, decimals: usize) -> String {
    if change > 0.0 {
        format!("+{:.*}", decimals, change)
    } else if change < 0.0 {
        format!("-{:.*}", decimals, change.abs())
    } else {
        format!("{:.*}", decimals, 0.0)
    }
}

pub(crate) fn format_signed_percent(change_percent: f64) -> String {
    if change_percent > 0.0 {
        format!("+{change_percent:.2}%")
    } else if change_percent < 0.0 {
        format!("-{:.2}%", change_percent.abs())
    } else {
        "0.00%".to_string()
    }
}

fn format_quantity(quantity: f64, style: BigNumberStyle) -> String {
    format_big_number(quantity.max(0.0), 2, style)
}

/// 盘口面板的明暗两套色板。亮色主题下必须脱离硬编码深色，保证面板背景、文字、
/// 卡片与深度条和浅色图表一致，并维持小字号文本的可读对比度。
#[derive(Clone, Copy)]
struct MarketPalette {
    panel_bg: u32,
    border: u32,
    heading: u32,
    muted: u32,
    primary: u32,
    body: u32,
    subtle: u32,
    meta: u32,
    empty_text: u32,
    spread_value: u32,
    status_live: u32,
    status_paused: u32,
    status_ready: u32,
    bid_text: u32,
    ask_text: u32,
    bid_bar: u32,
    ask_bar: u32,
    bid_card_bg: u32,
    bid_card_border: u32,
    bid_card_value: u32,
    ask_card_bg: u32,
    ask_card_border: u32,
    ask_card_value: u32,
    neutral_card_bg: u32,
    neutral_card_border: u32,
    neutral_card_value: u32,
    spread_border: u32,
    empty_bg: u32,
    empty_border: u32,
}

impl MarketPalette {
    fn for_theme(light: bool) -> Self {
        if light {
            Self {
                panel_bg: 0xf6f8fa,
                border: 0xd0d7de,
                heading: 0x57606a,
                muted: 0x57606a,
                primary: 0x1f2328,
                body: 0x1f2328,
                subtle: 0x57606a,
                meta: 0x57606a,
                empty_text: 0x57606a,
                spread_value: 0x1f2328,
                status_live: 0x1a7f37,
                status_paused: 0x8a5a00,
                status_ready: 0x57606a,
                bid_text: 0x1a7f37,
                ask_text: 0xcf222e,
                bid_bar: 0x7ccf8e,
                ask_bar: 0xe88a90,
                bid_card_bg: 0xe6f6ea,
                bid_card_border: 0xa6e3b0,
                bid_card_value: 0x116329,
                ask_card_bg: 0xffebe9,
                ask_card_border: 0xffc9c4,
                ask_card_value: 0xa40e26,
                neutral_card_bg: 0xffffff,
                neutral_card_border: 0xd0d7de,
                neutral_card_value: 0x1f2328,
                spread_border: 0xd0d7de,
                empty_bg: 0xffffff,
                empty_border: 0xd0d7de,
            }
        } else {
            Self {
                panel_bg: 0x0d141d,
                border: BORDER,
                heading: 0x8fa6c2,
                muted: MUTED,
                primary: TEXT,
                body: 0xc6d2e2,
                subtle: 0x7f8ea3,
                meta: 0x718298,
                empty_text: 0x77879a,
                spread_value: 0xb5c2d3,
                status_live: 0x3fb950,
                status_paused: 0xe3b341,
                status_ready: 0x607089,
                bid_text: 0x7fc596,
                ask_text: 0xf08a8f,
                bid_bar: 0x276240,
                ask_bar: 0x7a2d36,
                bid_card_bg: 0x0f1d19,
                bid_card_border: 0x1d3a2c,
                bid_card_value: MARKET_BID,
                ask_card_bg: 0x211517,
                ask_card_border: 0x47242a,
                ask_card_value: MARKET_ASK,
                neutral_card_bg: 0x121b27,
                neutral_card_border: 0x263447,
                neutral_card_value: 0xd6deea,
                spread_border: 0x1a2635,
                empty_bg: 0x0b1118,
                empty_border: 0x1a2635,
            }
        }
    }
}

fn market_book_row(
    price: f64,
    quantity: f64,
    cumulative: f64,
    max_cumulative: f64,
    color: u32,
    bar_color: u32,
    palette: &MarketPalette,
    big_number_style: BigNumberStyle,
) -> AnyElement {
    let bar_width: f32 = if max_cumulative > 0.0 {
        (((cumulative / max_cumulative) as f32) * 42.0).clamp(2.0, 42.0)
    } else {
        2.0
    };
    div()
        .h(px(17.))
        .w_full()
        .flex()
        .items_center()
        .child(
            div()
                .w(px(72.))
                .text_size(px(11.))
                .text_color(rgb(color))
                .child(format_price(price)),
        )
        .child(
            div()
                .w(px(52.))
                .text_size(px(10.))
                .text_color(rgb(palette.body))
                .text_right()
                .child(format_quantity(quantity, big_number_style)),
        )
        .child(
            div()
                .w(px(52.))
                .text_size(px(10.))
                .text_color(rgb(palette.subtle))
                .text_right()
                .child(format_quantity(cumulative, big_number_style)),
        )
        .child(
            div().flex_1().flex().justify_end().child(
                div()
                    .w(px(bar_width))
                    .h(px(8.))
                    .rounded(px(2.))
                    .bg(rgb(bar_color).opacity(0.74)),
            ),
        )
        .into_any_element()
}

fn market_stat_card(
    label: &'static str,
    value: String,
    value_color: u32,
    background: u32,
    border: u32,
    label_color: u32,
) -> AnyElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(1.))
        .px(px(7.))
        .py(px(4.))
        .rounded(px(6.))
        .bg(rgb(background))
        .border_1()
        .border_color(rgb(border))
        .child(
            div()
                .text_size(px(9.))
                .text_color(rgb(label_color))
                .child(label),
        )
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(value_color))
                .child(value),
        )
        .into_any_element()
}

fn chart_style_label(style: ChartStyle, locale: Locale) -> &'static str {
    match style {
        ChartStyle::CandleSolid => localized(locale, "Solid", "全实心"),
        ChartStyle::CandleStroke => localized(locale, "Hollow", "全空心"),
        ChartStyle::CandleUpStroke => localized(locale, "Up hollow", "涨空心"),
        ChartStyle::CandleDownStroke => localized(locale, "Down hollow", "跌空心"),
        ChartStyle::Ohlc => "OHLC",
        ChartStyle::Area => localized(locale, "Area", "面积图"),
    }
}

fn price_scale_mode_label(mode: PriceScaleMode, locale: Locale) -> &'static str {
    match mode {
        PriceScaleMode::Linear => localized(locale, "Linear", "线性"),
        PriceScaleMode::Percent => localized(locale, "Percent", "百分比"),
        PriceScaleMode::Log => localized(locale, "Log", "对数"),
    }
}

fn bind_indicator(
    bindings: &mut Vec<IndicatorBinding>,
    next_id: &mut u32,
    pane: PaneId,
    key: IndicatorKey,
) -> IndicatorId {
    let id = IndicatorId(*next_id);
    *next_id += 1;
    bindings.push(IndicatorBinding {
        id,
        pane,
        key,
        y_axis_id: None,
    });
    id
}

/// 副图数量对应的主图 / 副图高度比例；`build_layout_and_indicators` 与运行时
/// 窗格增删共用同一公式。
fn pane_ratios(sub_count: usize) -> (f64, f64) {
    match sub_count {
        0 => (1.0, 0.0),
        1 => (0.72, 0.28),
        2 => (0.60, 0.20),
        3 => (0.52, 0.16),
        _ => {
            let ratio = 0.44 / sub_count as f64;
            (0.56, ratio)
        }
    }
}

fn selected_sub_count(selection: &IndicatorSelection) -> usize {
    IndicatorChoice::SUB
        .into_iter()
        .filter(|choice| choice.checked(selection))
        .count()
}

/// 需要更新高度比例的窗格；跳过当前值已等于目标值的窗格，因为
/// `KLineChartView::set_pane_height_ratio` 对未变化的值返回 false。
fn pane_ratio_updates(panes: &[(PaneId, f64)], sub_count: usize) -> Vec<(PaneId, f64)> {
    let (main_ratio, sub_ratio) = pane_ratios(sub_count);
    panes
        .iter()
        .filter_map(|&(pane, current)| {
            let target = if pane == PaneId(0) {
                main_ratio
            } else {
                sub_ratio
            };
            (current != target).then_some((pane, target))
        })
        .collect()
}

fn demo_symbol_meta(display_name: &str) -> SymbolMeta {
    SymbolMeta {
        price_precision: Some(2),
        volume_precision: Some(0),
        display_name: Some(display_name.into()),
    }
}

fn demo_symbol_description(locale: Locale, symbol_index: usize) -> &'static str {
    let symbol = &SYMBOLS[symbol_index.min(SYMBOLS.len() - 1)];
    if locale == Locale::EnUs {
        symbol.description_en
    } else {
        symbol.description_zh
    }
}

/// 运行时切换指标：只增删指标实例 / 窗格并重新平衡高度；任何一步失败都返回错误，
/// 由调用方用 `rebuild_chart` 从选择状态回退。
fn toggle_indicator_runtime(
    chart: &mut KLineChartView,
    choice: IndicatorChoice,
    checked: bool,
    next: &IndicatorSelection,
    cx: &mut Context<KLineChartView>,
) -> Result<(), String> {
    let label = choice.label(Locale::EnUs);
    if choice.is_custom() {
        if checked {
            let key = choice
                .custom_key()
                .ok_or_else(|| format!("{label} has no custom key"))?;
            if let Err(error) = chart.create_registered_indicator(PaneId(0), key, cx) {
                return Err(error.to_string());
            }
        } else {
            // 同一主图可能有 CHANNEL 与 STEPBAND 两个自定义指标，必须按定义 id 精确匹配，
            // 不能只看 `builtin_key().is_none()` 否则会误删另一个自定义实例。
            let definition = choice
                .custom_definition_id()
                .ok_or_else(|| format!("{label} has no custom definition id"))?;
            let id = chart
                .indicators()
                .entries()
                .iter()
                .find(|entry| {
                    entry.pane() == PaneId(0)
                        && matches!(
                            entry.spec(),
                            IndicatorSpec::Custom(key) if key.definition.as_str() == definition
                        )
                })
                .map(|entry| entry.id())
                .ok_or_else(|| format!("{label} indicator is not present"))?;
            if !chart.remove_indicator(id, cx) {
                return Err(format!("cannot remove {label} indicator {}", id.0));
            }
        }
        return Ok(());
    }

    if choice.is_sub() {
        if checked {
            let key = choice
                .builtin_keys()
                .into_iter()
                .next()
                .ok_or_else(|| format!("{label} has no built-in key"))?;
            if chart
                .create_indicator_pane(key, PaneInsert::End, cx)
                .is_none()
            {
                return Err(format!("cannot create {label} indicator pane"));
            }
        } else {
            let pane = chart
                .indicators()
                .entries()
                .iter()
                .find(|entry| {
                    entry
                        .builtin_key()
                        .is_some_and(|key| choice.matches_key(key))
                })
                .map(|entry| entry.pane())
                .ok_or_else(|| format!("{label} indicator pane is not present"))?;
            if !chart.remove_pane(pane, cx) {
                return Err(format!("cannot remove {label} indicator pane {}", pane.0));
            }
        }
        // 与 build_layout_and_indicators 相同公式，重新平衡主图 / 副图高度。
        // 已等于目标值的窗格跳过：set_pane_height_ratio 对未变化的值返回 false。
        let panes: Vec<(PaneId, f64)> = chart
            .layout()
            .panes
            .iter()
            .map(|pane| (pane.id, pane.height_ratio))
            .collect();
        for (pane, ratio) in pane_ratio_updates(&panes, selected_sub_count(next)) {
            if !chart.set_pane_height_ratio(pane, ratio, cx) {
                return Err(format!("cannot set pane {} height ratio", pane.0));
            }
        }
        return Ok(());
    }

    if checked {
        for key in choice.builtin_keys() {
            if chart.create_indicator(PaneId(0), key, cx).is_none() {
                return Err(format!("cannot create {label} indicator"));
            }
        }
        Ok(())
    } else {
        let ids: Vec<IndicatorId> = chart
            .indicators()
            .entries()
            .iter()
            .filter(|entry| {
                entry
                    .builtin_key()
                    .is_some_and(|key| choice.matches_key(key))
            })
            .map(|entry| entry.id())
            .collect();
        if ids.is_empty() {
            return Err(format!("{label} indicator is not present"));
        }
        for id in ids {
            if !chart.remove_indicator(id, cx) {
                return Err(format!("cannot remove {label} indicator {}", id.0));
            }
        }
        Ok(())
    }
}

pub(crate) fn build_layout_and_indicators(
    selection: &IndicatorSelection,
) -> (ChartLayout, Vec<IndicatorBinding>) {
    let sub_count = selected_sub_count(selection);
    let (main_ratio, sub_ratio) = pane_ratios(sub_count);
    let mut bindings = Vec::new();
    let mut next_id = 0_u32;
    let mut main_indicators = Vec::new();
    if selection.ma {
        for period in [5, 10, 30, 60] {
            main_indicators.push(bind_indicator(
                &mut bindings,
                &mut next_id,
                PaneId(0),
                IndicatorKey::ma(period),
            ));
        }
    }
    if selection.ema {
        main_indicators.push(bind_indicator(
            &mut bindings,
            &mut next_id,
            PaneId(0),
            IndicatorKey::ema(20),
        ));
    }
    if selection.boll {
        main_indicators.push(bind_indicator(
            &mut bindings,
            &mut next_id,
            PaneId(0),
            IndicatorKey::boll(20, 2.0),
        ));
    }
    let mut panes = vec![Pane {
        id: PaneId(0),
        kind: PaneKind::Main,
        height_ratio: main_ratio,
        y_axes: vec![YAxis::right_linear()],
        indicators: main_indicators,
    }];
    let mut push_pane = |kind: PaneKind, key: IndicatorKey, volume: bool| {
        let pane_id = PaneId(panes.len() as u32);
        let id = bind_indicator(&mut bindings, &mut next_id, pane_id, key);
        panes.push(Pane {
            id: pane_id,
            kind: if volume { PaneKind::Volume } else { kind },
            height_ratio: sub_ratio,
            y_axes: vec![YAxis::right_linear()],
            indicators: vec![id],
        });
    };
    if selection.vol {
        push_pane(PaneKind::Volume, IndicatorKey::vol(), true);
    }
    if selection.macd {
        let pane_id = PaneId(panes.len() as u32);
        let id = bind_indicator(
            &mut bindings,
            &mut next_id,
            pane_id,
            IndicatorKey::macd(12, 26, 9),
        );
        panes.push(Pane {
            id: pane_id,
            kind: PaneKind::Indicator(id),
            height_ratio: sub_ratio,
            y_axes: vec![YAxis::right_linear()],
            indicators: vec![id],
        });
    }
    if selection.rsi {
        let pane_id = PaneId(panes.len() as u32);
        let id = bind_indicator(
            &mut bindings,
            &mut next_id,
            pane_id,
            IndicatorKey::rsi(&[6, 12, 24]),
        );
        panes.push(Pane {
            id: pane_id,
            kind: PaneKind::Indicator(id),
            height_ratio: sub_ratio,
            y_axes: vec![YAxis::right_linear()],
            indicators: vec![id],
        });
    }
    if selection.kdj {
        let pane_id = PaneId(panes.len() as u32);
        let id = bind_indicator(
            &mut bindings,
            &mut next_id,
            pane_id,
            IndicatorKey::kdj(9, 3, 3),
        );
        panes.push(Pane {
            id: pane_id,
            kind: PaneKind::Indicator(id),
            height_ratio: sub_ratio,
            y_axes: vec![YAxis::right_linear()],
            indicators: vec![id],
        });
    }
    if selection.wr {
        let pane_id = PaneId(panes.len() as u32);
        let id = bind_indicator(
            &mut bindings,
            &mut next_id,
            pane_id,
            IndicatorKey::wr(&[6, 10, 14]),
        );
        panes.push(Pane {
            id: pane_id,
            kind: PaneKind::Indicator(id),
            height_ratio: sub_ratio,
            y_axes: vec![YAxis::right_linear()],
            indicators: vec![id],
        });
    }
    let mut layout = ChartLayout::single_main();
    layout.panes = panes;
    (layout, bindings)
}

/// 为单图工作台示例生成只读事件标记。
///
/// 只读取 `Series` 公开的已收盘 bar 数据，锚点全部来自当前 symbol/period 的确定性
/// 合成行情时间戳与实际价格；不硬编码像素或刻度。示例同时覆盖 Bar 锚点、Point
/// 锚点、Above/Below 以及与 `示例 A` 同根同侧的气泡避让。文案只表示“示例”，
/// 不是策略结论或买卖建议；数据只属于 preview-web 宿主，不进入 overlay_store。
fn demo_markers(series: &Series, locale: Locale) -> Vec<ChartMarker> {
    let bars = series.closed();
    let count = bars.len();
    if count < 80 {
        return Vec::new();
    }
    let en = locale == Locale::EnUs;
    let t = |en_text: &'static str, zh_text: &'static str| if en { en_text } else { zh_text };
    let same_side_bar = &bars[count - 72];
    let below_bar = &bars[count - 52];
    let point_bar = &bars[count - 34];
    let range = (point_bar.high - point_bar.low).abs();
    let point_price = if range > 0.0 && range.is_finite() {
        point_bar.high + range * 0.5
    } else {
        point_bar.high
    };
    let mut markers = Vec::with_capacity(4);

    let same_side_anchor = MarkerAnchor::Bar {
        time_ms: same_side_bar.ts as f64,
        side: MarkerSide::Above,
    };
    let first = ChartMarker::new(MarkerId(1), same_side_anchor, t("Example A", "示例 A"))
        .expect("demo marker A must be valid")
        .with_style(MarkerStyle {
            color: OverlayColor::Palette(0),
            shape: MarkerShape::Bubble,
        })
        .with_detail(MarkerDetail {
            title: Some(t("Example A · synthetic event", "示例 A · 合成事件").to_owned()),
            summary: Some(
                t(
                    "Hover preview: a synthetic example marker, not a strategy signal.",
                    "悬停摘要：示例标记，仅用于演示，不代表策略信号。",
                )
                .to_owned(),
            ),
            lines: vec![
                t(
                    "Example marker generated by the preview-web host from synthetic bars.",
                    "示例标记，由 preview-web 宿主基于合成行情生成。",
                )
                .to_owned(),
                t(
                    "Anchor: Bar anchor, snapped just above the high of this candle.",
                    "锚点：Bar 锚点，贴靠该根 K 线的最高点上方。",
                )
                .to_owned(),
                t(
                    "Hover for the summary; click to pin the full detail; Esc or click outside to close.",
                    "悬停显示摘要，点击固定展开；按 Esc 或点击外部关闭。",
                )
                .to_owned(),
            ],
        });
    first
        .validate()
        .expect("demo marker A detail must be valid");
    markers.push(first);

    let second = ChartMarker::new(MarkerId(2), same_side_anchor, t("Example B", "示例 B"))
        .expect("demo marker B must be valid")
        .with_style(MarkerStyle {
            color: OverlayColor::Palette(1),
            shape: MarkerShape::Bubble,
        })
        .with_detail(MarkerDetail {
            title: Some(t("Example B · same-side stacking", "示例 B · 同侧避让").to_owned()),
            summary: Some(
                t(
                    "Hover preview: an example bubble on the same side as Example A.",
                    "悬停摘要：与示例 A 同根同侧的示例气泡。",
                )
                .to_owned(),
            ),
            lines: vec![
                t("Example marker, not a strategy signal.", "示例标记，非策略信号。").to_owned(),
                t(
                    "It shares the above side of the same bar with Example A; layout stacks the bubbles to avoid overlap.",
                    "与示例 A 位于同一根 K 线的上方一侧，布局自动错开避免重叠。",
                )
                .to_owned(),
            ],
        });
    second
        .validate()
        .expect("demo marker B detail must be valid");
    markers.push(second);

    let third = ChartMarker::new(
        MarkerId(3),
        MarkerAnchor::Bar {
            time_ms: below_bar.ts as f64,
            side: MarkerSide::Below,
        },
        t("Example C", "示例 C"),
    )
    .expect("demo marker C must be valid")
    .with_style(MarkerStyle {
        color: OverlayColor::Palette(2),
        shape: MarkerShape::Bubble,
    })
    .with_detail(MarkerDetail {
        title: Some(t("Example C · Bar anchor below", "示例 C · Bar 锚点下方").to_owned()),
        summary: Some(
            t(
                "Hover preview: Example C, below the low of this candle.",
                "悬停摘要：示例 C，位于该根 K 线最低点下方。",
            )
            .to_owned(),
        ),
        lines: vec![
            t(
                "Example marker, not a strategy signal.",
                "示例标记，非策略信号。",
            )
            .to_owned(),
            t(
                "Anchor: Bar anchor Below, snapped to the low of this candle.",
                "锚点：Bar 锚点 Below，贴靠该根 K 线的最低点。",
            )
            .to_owned(),
        ],
    });
    third
        .validate()
        .expect("demo marker C detail must be valid");
    markers.push(third);

    let fourth = ChartMarker::new(
        MarkerId(4),
        MarkerAnchor::Point {
            time_ms: point_bar.ts as f64,
            price: point_price,
            side: MarkerSide::Above,
        },
        t("Example D", "示例 D"),
    )
    .expect("demo marker D must be valid")
    .with_style(MarkerStyle {
        color: OverlayColor::Palette(3),
        shape: MarkerShape::Bubble,
    })
    .with_detail(MarkerDetail {
        title: Some(t("Example D · Point anchor", "示例 D · Point 锚点").to_owned()),
        summary: Some(
            t(
                "Hover preview: Example D, at an exact time and price point.",
                "悬停摘要：示例 D，使用时间与价格构成的精确点。",
            )
            .to_owned(),
        ),
        lines: vec![
            t("Example marker, not a strategy signal.", "示例标记，非策略信号。").to_owned(),
            t(
                "Anchor: Point anchor; time is this candle's timestamp and price is an offset above its high.",
                "锚点：Point 锚点，时间取该根 K 线时间，价格取该根 K 线高点上方。",
            )
            .to_owned(),
            t(
                "The price offset comes from this candle's own range, never from pixels or scale ticks.",
                "价格偏移由该根 K 线自身振幅得出，不依赖像素或刻度。",
            )
            .to_owned(),
        ],
    });
    fourth
        .validate()
        .expect("demo marker D detail must be valid");
    markers.push(fourth);

    markers
}

/// 0.4 自定义热键：保留 `HotkeyBindings::new()` 的内置导航，只叠加应用动作绑定。
/// 优先级为「显式内置绑定 > 自定义绑定 > builtin_enabled 内置导航」，`b` 不占用方向键/缩放键。
fn build_demo_hotkeys() -> HotkeyBindings {
    HotkeyBindings::new()
        .with_custom_binding(
            CustomHotkeyBinding::new(
                TOGGLE_BAND_STYLE_ACTION,
                HotkeyKey::Character('b'),
                Modifiers::default(),
            )
            .expect("valid custom hotkey binding"),
        )
        .with_custom_binding(
            CustomHotkeyBinding::new(
                CLEAR_UNLOCKED_ACTION,
                HotkeyKey::Character('l'),
                Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            )
            .expect("valid custom hotkey binding"),
        )
}

/// 单输出样式覆盖的预设：默认 → 强调色 → 粗线 → 默认。
fn style_accent() -> IndicatorOutputStyle {
    IndicatorOutputStyle {
        color: Some(Color {
            r: 240,
            g: 180,
            b: 40,
            a: 255,
        }),
        line_width: Some(2.5),
    }
}

fn style_alternate() -> IndicatorOutputStyle {
    IndicatorOutputStyle {
        color: Some(Color {
            r: 56,
            g: 200,
            b: 210,
            a: 255,
        }),
        line_width: Some(4.0),
    }
}

/// 返回下一档样式；`None` 表示回到默认（调用 `clear_indicator_output_style`）。
fn next_output_style(current: IndicatorOutputStyle) -> Option<IndicatorOutputStyle> {
    if current == style_accent() {
        Some(style_alternate())
    } else if current == style_alternate() {
        None
    } else {
        Some(style_accent())
    }
}

/// 按自定义定义 id 在当前指标集合中查找实例；用户可能通过图例/参数弹窗删除实例，不保存死 id。
fn find_custom_indicator(chart: &KLineChartView, definition_id: &str) -> Option<IndicatorId> {
    chart
        .indicators()
        .entries()
        .iter()
        .find_map(|entry| match entry.spec() {
            IndicatorSpec::Custom(key) if key.definition.as_str() == definition_id => {
                Some(entry.id())
            }
            _ => None,
        })
}

/// 生成 0.3 格式（v1）的示例画线文档：使用当前序列末尾时间/价格，保证加载后落在视口内。
fn legacy_v1_overlays_json(series: &Series) -> String {
    let (last_ts, last_close) = series
        .last()
        .map(|bar| (bar.ts as f64, bar.close))
        .unwrap_or((1_704_067_200_000.0, 100.0));
    let prev_ts = last_ts - 5.0 * 60_000.0;
    format!(
        r#"{{"version":1,"overlays":[
  {{"id":1,"kind":"TrendLine","anchors":[{{"time_ms":{prev_ts},"price":{p0}}},{{"time_ms":{last_ts},"price":{p1}}}],"style":{{"color_index":0,"line_width":1.5,"line_style":"Solid","fill":true,"show_labels":true}},"locked":false,"visible":true}},
  {{"id":2,"kind":"HorizontalLine","anchors":[{{"time_ms":{last_ts},"price":{p2}}}],"style":{{"color_index":3,"line_width":2.0,"line_style":"Dashed","fill":false,"show_labels":true}},"locked":true,"visible":true}}
]}}"#,
        p0 = last_close * 0.985,
        p1 = last_close * 1.005,
        p2 = last_close * 1.025,
    )
}

/// 预置演示画线：一条 `OverlayColor::Custom` + `Dotted` 的未锁定线（选中后打开样式面板即可看到
/// v2 线型按钮与 hex 输入框），一条锁定线（批量清理时跳过，演示 `skipped_locked`）。
fn seed_demo_overlays(view: &mut KLineChartView, cx: &mut Context<KLineChartView>) {
    let Some(last) = view.series().last() else {
        return;
    };
    let last_ts = last.ts as f64;
    let last_close = last.close;
    let point_at = |price: f64| DataPoint {
        time_ms: last_ts,
        price,
    };
    if let Ok(id) = view.create_overlay(
        OverlayKind::HorizontalLine,
        [point_at(last_close * 1.02)],
        cx,
    ) {
        let style = OverlayStyle {
            color: OverlayColor::Custom(DEMO_OVERLAY_COLOR),
            line_style: OverlayLineStyle::Dotted,
            line_width: 1.5,
            ..OverlayStyle::default()
        };
        let _ = view.set_overlay_style(id, style, cx);
        // 先设样式再选中：样式面板会显示 hex 输入框与 Dotted 激活态。
        let _ = view.select_overlay(id, cx);
    }
    if let Ok(id) = view.create_overlay(
        OverlayKind::HorizontalLine,
        [point_at(last_close * 0.98)],
        cx,
    ) {
        let _ = view.set_overlay_locked(id, true, cx);
    }
}

/// 创建单图工作台用的 `KLineChartView`：挂载共享目录、按选择创建自定义指标、配置自定义热键与
/// 事件订阅，并预置 0.4 演示画线。矩阵格子不调用此入口，保持固定负载不变。
fn new_workbench_chart(
    series: Series,
    config: ChartConfig,
    theme: Theme,
    locale: Locale,
    selection: &IndicatorSelection,
    catalog: &Arc<IndicatorCatalog>,
    pending_hotkeys: &Arc<Mutex<Vec<String>>>,
    history_dirty: &Arc<AtomicBool>,
    seed_demo: bool,
    cx: &mut Context<PreviewApp>,
) -> Entity<KLineChartView> {
    let markers = demo_markers(&series, locale);
    let chart = cx.new(|cx| KLineChartView::new(series, config, theme, cx));
    chart.update(cx, |view, cx| {
        view.replace_markers(markers, cx)
            .expect("bundled demo markers must be valid");
        // 共享只读目录只影响后续新建/改参与参数弹窗解析；必须在创建实例之前挂载（不触发 notify）。
        view.set_indicator_catalog(Some(Arc::clone(catalog)));
        if selection.channel {
            view.create_registered_indicator(PaneId(0), data::custom_indicator::channel_key(), cx)
                .expect("bundled CHANNEL must build from the shared catalog");
        }
        if selection.step_band {
            view.create_registered_indicator(PaneId(0), data::step_band::step_band_key(), cx)
                .expect("bundled STEPBAND must build from the shared catalog");
        }
        let _ = view.set_hotkeys(build_demo_hotkeys());
        // 事件回调是 Fn(&ChartEvent) 且不得重入修改 View：热键只入队，历史变化只置脏，
        // 统一由宿主 50 ms 轮询在安全时机消费。
        let queue = Arc::clone(pending_hotkeys);
        let history_dirty = Arc::clone(history_dirty);
        view.subscribe_chart_events(move |event| match event {
            ChartEvent::CustomHotkey { id } => {
                let mut pending = queue
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                pending.push(id.to_string());
            }
            ChartEvent::HistoryChanged { .. } => {
                history_dirty.store(true, Ordering::Relaxed);
            }
            _ => {}
        });
        // 嵌入预览（文档中心首页终端）保持精简，不预置演示画线，避免样式面板默认弹出遮挡小图。
        if seed_demo {
            seed_demo_overlays(view, cx);
        }
    });
    chart
}

fn checkbox_box(checked: bool) -> Div {
    let mut outer = div()
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(if checked { ACCENT } else { 0x495b73 }));
    if checked {
        outer = outer
            .bg(rgb(ACCENT))
            .child(div().size(px(7.)).rounded(px(2.)).bg(rgb(0xffffff)));
    }
    outer
}

pub(crate) fn tab_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    radius: f32,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    div()
        .id(id)
        .h(px(28.))
        .px(px(10.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius))
        .bg(rgb(if selected { ACCENT } else { 0x141c28 }))
        .border_1()
        .border_color(rgb(if selected { ACCENT } else { 0x253246 }))
        .text_color(rgb(if selected { 0xffffff } else { 0xc6d2e2 }))
        .text_size(px(12.))
        .font_weight(if selected {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        })
        .cursor_pointer()
        .tab_index(0)
        .focusable()
        .role(Role::Button)
        .aria_label(label.clone())
        .hover(move |style| style.bg(rgb(if selected { ACCENT_HOVER } else { 0x202d40 })))
        .focus_visible(|style| style.border_color(rgb(FOCUS_RING)))
        .child(label)
}

pub(crate) fn action_button(
    id: &'static str,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    div()
        .id(id)
        .h(px(28.))
        .px(px(10.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .bg(rgb(if active { 0x1b2c46 } else { SURFACE }))
        .border_1()
        .border_color(rgb(if active { 0x3b65a0 } else { BORDER }))
        .text_color(rgb(if active { 0xe6f0ff } else { 0xb8c4d4 }))
        .text_size(px(12.))
        .cursor_pointer()
        .tab_index(0)
        .focusable()
        .role(Role::Button)
        .aria_label(label.clone())
        .hover(move |style| {
            style
                .bg(rgb(if active { 0x223858 } else { SURFACE_HOVER }))
                .border_color(rgb(0x3d5678))
        })
        .focus_visible(|style| style.border_color(rgb(FOCUS_RING)))
        .child(label)
}

/// 历史按钮沿用操作按钮外观；不可用时降低不透明度，点击仍给出“没有可撤销/可重做”的提示。
fn history_action_button(
    id: &'static str,
    label: impl Into<SharedString>,
    enabled: bool,
) -> Stateful<Div> {
    let button = action_button(id, label, false);
    if enabled { button } else { button.opacity(0.4) }
}

/// Undo/Redo 成功与空栈时的本地化提示文本（纯映射，便于单测）。
fn history_action_notice(redo: bool, changed: bool, locale: Locale) -> &'static str {
    let en = match (redo, changed) {
        (false, true) => "Undid last overlay edit",
        (false, false) => "Nothing to undo",
        (true, true) => "Redid last overlay edit",
        (true, false) => "Nothing to redo",
    };
    let zh = match (redo, changed) {
        (false, true) => "已撤销上一步画线编辑",
        (false, false) => "没有可撤销的操作",
        (true, true) => "已重做上一步画线编辑",
        (true, false) => "没有可重做的操作",
    };
    localized(locale, en, zh)
}

fn sync_document_language(locale: Locale) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if let Some(root) = document.document_element() {
        let _ = root.set_attribute("lang", locale.as_str());
    }
    document.set_title(match locale {
        Locale::EnUs => "KLineGP Preview — GPUI Web",
        Locale::ZhCn => "KLineGP 预览 — GPUI Web",
    });
}

fn toggle_fullscreen() {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if document.fullscreen_element().is_some() {
        document.exit_fullscreen();
    } else if let Some(root) = document.document_element() {
        let _ = root.request_fullscreen();
    }
}

/// 指标快照 JSON（只读捕获；Demo 不提供恢复，`workspace_store` 在 0.5）。
fn snapshots_json(snapshots: &[IndicatorSnapshot]) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(snapshots)
}

/// 把文本作为 JSON 文件通过浏览器 Blob 下载（画线导出演示）。
fn download_text(text: &str, filename: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or_else(|| "window unavailable".to_string())?;
    let document = window
        .document()
        .ok_or_else(|| "document unavailable".to_string())?;
    let parts = js_sys::Array::new();
    parts.push(&JsValue::from_str(text));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("application/json;charset=utf-8");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(parts.as_ref(), &options)
        .map_err(|error| format!("blob: {error:?}"))?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|error| format!("object URL: {error:?}"))?;
    let anchor = document
        .create_element("a")
        .ok()
        .and_then(|element| element.dyn_into::<web_sys::HtmlAnchorElement>().ok())
        .ok_or_else(|| "download anchor unavailable".to_string())?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    anchor.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}

impl DemoState {
    fn theme(&self) -> Theme {
        if self.light_theme {
            Theme::light()
        } else {
            Theme::dark()
        }
    }

    fn timezone(&self) -> TimeZoneOffset {
        TimeZoneOffset::new(self.timezone_minutes).unwrap_or(TimeZoneOffset::UTC)
    }

    fn display_options(&self) -> DisplayOptions {
        let mut display = DisplayOptions::default();
        display.show_timezone_suffix = true;
        display
    }

    fn chart_config(&self) -> ChartConfig {
        let (layout, indicators) = build_layout_and_indicators(&self.indicators);
        let mut config = ChartConfig::default();
        config.locale = self.locale;
        config.chart_style = self.chart_style;
        config.price_scale_mode = self.price_scale_mode;
        config.layout = layout;
        config.indicators = indicators;
        config.display = self.display_options();
        config.time_zone = ChartTimeZone::fixed(self.timezone());
        config.diagnostics = false;
        config.overlay_toolbar = true;
        config.overlay_toolbar_groups = true;
        config.overlay_style_editor = true;
        config.theme_toggle = false;
        config.show_last_price_line = true;
        config.zoom_enabled = self.zoom_enabled;
        config.scroll_enabled = self.scroll_enabled;
        // 完整 Demo：视口 < 1280 时右侧价格轴与最新价气泡跟随紧凑布局收缩；
        // embed 宿主在 PreviewApp::new / rebuild_chart 中显式关闭，Matrix 轻量格
        // 使用默认 false，不改变既有尺寸。
        config.responsive_price_axis = true;
        config
    }
}

impl PreviewApp {
    pub fn new(
        series: Series,
        embed_mode: Option<EmbedMode>,
        embed_bridge: Option<Rc<EmbedBridge>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut state = DemoState::default();
        if let Some(mode) = embed_mode {
            state.locale = mode.lang.locale();
        }
        let mut config = state.chart_config();
        // 嵌入模式（首页小电视 / 宿主协议）保持既有固定逻辑视口与标准价格轴；
        // 只有完整 Demo 才跟随浏览器视口启用响应式价格轴。
        config.responsive_price_axis = embed_mode.is_none();
        let theme = state.theme();
        let playback = PlaybackState::new(&state, &series);
        let catalog = data::build_demo_catalog();
        let pending_hotkeys = Arc::new(Mutex::new(Vec::new()));
        let history_dirty = Arc::new(AtomicBool::new(false));
        let chart = new_workbench_chart(
            series,
            config,
            theme,
            state.locale,
            &state.indicators,
            &catalog,
            &pending_hotkeys,
            &history_dirty,
            embed_mode.is_none(),
            cx,
        );
        // 嵌入模式强制单图 Chart：不初始化矩阵，也不受 matrix 查询参数影响。
        let matrix_requested = embed_mode.is_none() && crate::matrix::url_requests_matrix();
        let matrix = matrix_requested
            .then(|| cx.new(|cx| MatrixView::new_from_url(state.locale, state.light_theme, cx)));
        let view = if matrix.is_some() {
            ViewMode::Matrix
        } else {
            ViewMode::Chart
        };
        if embed_mode.is_some() {
            sync_document_language(state.locale);
        }
        let mut app = Self {
            chart,
            matrix,
            view,
            embed_mode,
            embed_bridge,
            boot_hidden: false,
            state,
            panel: None,
            playback,
            playback_task: None,
            narrow_market_open: false,
            catalog,
            pending_hotkeys,
            hotkey_task: None,
            history_dirty,
            notice: None,
        };
        app.sync_symbol_meta(cx);
        app.spawn_hotkey_loop(cx);
        app
    }

    /// 周期 50 ms 消费自定义热键动作队列与历史脏标记；回调本身只入队/置脏，这里在安全时机
    /// 修改 View 或通知顶栏刷新 Undo/Redo 按钮。
    fn spawn_hotkey_loop(&mut self, cx: &mut Context<Self>) {
        let pending = Arc::clone(&self.pending_hotkeys);
        let history_dirty = Arc::clone(&self.history_dirty);
        let task = cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let actions: Vec<String> = {
                    let mut queue = pending
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    std::mem::take(&mut *queue)
                };
                let history_changed = history_dirty.swap(false, Ordering::Relaxed);
                if actions.is_empty() && !history_changed {
                    continue;
                }
                let alive = weak
                    .update(cx, |app, cx| {
                        if history_changed {
                            cx.notify();
                        }
                        for action in actions {
                            app.handle_custom_hotkey_action(&action, cx);
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        });
        self.hotkey_task = Some(task);
    }

    fn handle_custom_hotkey_action(&mut self, action: &str, cx: &mut Context<Self>) {
        match action {
            TOGGLE_BAND_STYLE_ACTION => self.cycle_step_band_style(0, cx),
            CLEAR_UNLOCKED_ACTION => self.clear_unlocked_overlays(cx),
            other => self.set_notice(
                SharedString::from(format!("Unhandled custom hotkey: {other}")),
                cx,
            ),
        }
    }

    /// 宿主提供的撤销入口：Undo/Redo 没有默认快捷键，由顶栏按钮调用 View API。
    fn undo_overlay_edit(&mut self, cx: &mut Context<Self>) {
        let changed = self.chart.update(cx, |chart, cx| chart.undo(cx));
        let text = history_action_notice(false, changed, self.state.locale);
        self.set_notice(text, cx);
    }

    /// 宿主提供的重做入口；门禁与通知方式同 Undo。
    fn redo_overlay_edit(&mut self, cx: &mut Context<Self>) {
        let changed = self.chart.update(cx, |chart, cx| chart.redo(cx));
        let text = history_action_notice(true, changed, self.state.locale);
        self.set_notice(text, cx);
    }

    fn set_notice(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.notice = Some(text.into());
        cx.notify();
    }

    /// 循环 STEPBAND 指定输出的样式覆盖：默认 → 强调 → 粗线 → 默认（清除覆盖）。
    fn cycle_step_band_style(&mut self, output: usize, cx: &mut Context<Self>) {
        let Some(id) = find_custom_indicator(
            self.chart.read(cx),
            data::step_band::STEP_BAND_DEFINITION_ID,
        ) else {
            self.set_notice(self.both("Enable STEPBAND first", "请先勾选 STEPBAND"), cx);
            return;
        };
        let current = self
            .chart
            .read(cx)
            .indicator_output_style(id, output)
            .unwrap_or_default();
        let changed = match next_output_style(current) {
            Some(next) => self.chart.update(cx, |chart, cx| {
                chart.set_indicator_output_style(id, output, next, cx)
            }),
            None => self.chart.update(cx, |chart, cx| {
                chart.clear_indicator_output_style(id, output, cx)
            }),
        };
        let readback = self
            .chart
            .read(cx)
            .indicator_output_style(id, output)
            .unwrap_or_default();
        let label = if output == 0 { "UPPER" } else { "BAND" };
        self.set_notice(
            SharedString::from(format!(
                "STEPBAND {label} style changed={changed} color={:?} width={:?}",
                readback.color, readback.line_width
            )),
            cx,
        );
    }

    /// 批量删除未锁定画线（`OverlayFilter { locked: Some(false) }`），锁定画线保留并计入 `skipped_locked`。
    fn clear_unlocked_overlays(&mut self, cx: &mut Context<Self>) {
        let filter = OverlayFilter {
            locked: Some(false),
            ..OverlayFilter::default()
        };
        let report = self
            .chart
            .update(cx, |chart, cx| chart.remove_overlays_matching(&filter, cx));
        self.notify_overlay_removal(&report, cx);
    }

    fn notify_overlay_removal(&mut self, report: &OverlayRemoval, cx: &mut Context<Self>) {
        let text = format!(
            "{}: removed={} skipped_locked={} skipped_unknown={}",
            self.both("Overlay cleanup", "画线清理"),
            report.removed.len(),
            report.skipped_locked.len(),
            report.skipped_unknown.len()
        );
        self.set_notice(SharedString::from(text), cx);
    }

    /// 用 0.4 宿主 API 给当前选中的未锁定画线应用固定 hex 颜色。
    fn apply_demo_hex_color(&mut self, cx: &mut Context<Self>) {
        let result = self.chart.update(cx, |chart, cx| {
            chart.set_selected_overlay_hex_color(DEMO_HEX_PRESET, cx)
        });
        let text = match result {
            Ok(true) => format!(
                "{} {DEMO_HEX_PRESET}",
                self.both("Overlay color applied:", "已应用画线颜色：")
            ),
            Ok(false) => self
                .both(
                    "Select an unlocked overlay first",
                    "请先选中一条未锁定的画线",
                )
                .to_string(),
            Err(error) => format!(
                "{}: {error}",
                self.both("Invalid hex color", "Hex 颜色格式错误")
            ),
        };
        self.set_notice(SharedString::from(text), cx);
    }

    /// 导出当前指标实例配置快照（只读捕获，不恢复、不改状态）。
    fn export_indicator_snapshots(&mut self, cx: &mut Context<Self>) {
        let snapshots = self.chart.read(cx).indicator_snapshots();
        let count = snapshots.len();
        match snapshots_json(&snapshots) {
            Ok(json) => match download_text(&json, "klinegp-indicator-snapshots.json") {
                Ok(()) => self.set_notice(
                    SharedString::from(format!(
                        "{} klinegp-indicator-snapshots.json ({} {})",
                        self.both("Snapshots exported:", "指标快照已导出："),
                        count,
                        self.both("indicators", "个指标")
                    )),
                    cx,
                ),
                Err(error) => self.set_notice(SharedString::from(error), cx),
            },
            Err(error) => self.set_notice(
                SharedString::from(format!(
                    "{}: {error}",
                    self.both("Snapshot export failed", "指标快照导出失败")
                )),
                cx,
            ),
        }
    }

    /// 用 `overlay_store` v2 导出当前画线 JSON（浏览器 Blob 下载）。
    fn export_overlays_json(&mut self, cx: &mut Context<Self>) {
        let overlays = self.chart.read(cx).overlays().to_vec();
        let count = overlays.len();
        match serialize_overlays(&overlays) {
            Ok(json) => {
                let symbol = SYMBOLS
                    .get(self.state.symbol_index)
                    .map(|symbol| symbol.code)
                    .unwrap_or("demo")
                    .to_ascii_lowercase();
                let period = data::period_label(self.state.period).to_ascii_lowercase();
                let filename = format!("klinegp-overlays-{symbol}-{period}.json");
                match download_text(&json, &filename) {
                    Ok(()) => self.set_notice(
                        SharedString::from(format!(
                            "{} {filename} ({} {}, v2)",
                            self.both("Overlays exported:", "画线已导出："),
                            count,
                            self.both("items", "条")
                        )),
                        cx,
                    ),
                    Err(error) => self.set_notice(SharedString::from(error), cx),
                }
            }
            Err(error) => self.set_notice(
                SharedString::from(format!(
                    "{}: {error}",
                    self.both("Overlay export failed", "导出画线失败")
                )),
                cx,
            ),
        }
    }

    /// 加载内置 0.3（v1）示例画线：`color_index` 映射为 `Palette`；再次导出即为 v2。
    fn load_legacy_v1_overlays(&mut self, cx: &mut Context<Self>) {
        let json = legacy_v1_overlays_json(self.chart.read(cx).series());
        self.apply_overlays_json(&json, cx);
    }

    /// 加载内置 v2 示例画线（由 v1 示例经 `serialize_overlays` 升级得到，验证 v2 读取路径）。
    fn load_v2_sample_overlays(&mut self, cx: &mut Context<Self>) {
        let v1 = legacy_v1_overlays_json(self.chart.read(cx).series());
        let json =
            match deserialize_overlays(&v1).and_then(|overlays| serialize_overlays(&overlays)) {
                Ok(json) => json,
                Err(error) => {
                    self.set_notice(
                        SharedString::from(format!(
                            "{}: {error}",
                            self.both("Overlay load failed", "加载画线失败")
                        )),
                        cx,
                    );
                    return;
                }
            };
        self.apply_overlays_json(&json, cx);
    }

    fn apply_overlays_json(&mut self, text: &str, cx: &mut Context<Self>) {
        match deserialize_overlays(text) {
            Ok(overlays) => {
                let count = overlays.len();
                let result = self
                    .chart
                    .update(cx, |chart, cx| chart.replace_overlays(overlays, cx));
                match result {
                    Ok(()) => self.set_notice(
                        SharedString::from(format!(
                            "{} {} {}",
                            self.both("Overlays loaded:", "已加载画线："),
                            count,
                            self.both("items", "条")
                        )),
                        cx,
                    ),
                    Err(error) => self.set_notice(
                        SharedString::from(format!(
                            "{}: {error}",
                            self.both("Overlay apply failed", "应用画线失败")
                        )),
                        cx,
                    ),
                }
            }
            Err(error) => self.set_notice(
                SharedString::from(format!(
                    "{}: {error}",
                    self.both("Overlay load failed", "加载画线失败")
                )),
                cx,
            ),
        }
    }

    fn both(&self, en: &'static str, zh: &'static str) -> &'static str {
        localized(self.state.locale, en, zh)
    }

    /// 标的级展示精度与当前语言的显示名；`set_data` 会清空它，所以数据 / 语言 /
    /// 建图后都要重新写回。
    fn sync_symbol_meta(&mut self, cx: &mut Context<Self>) {
        let meta = demo_symbol_meta(demo_symbol_description(
            self.state.locale,
            self.state.symbol_index,
        ));
        self.chart.update(cx, |chart, cx| {
            let _ = chart.set_symbol_meta(Some(meta), cx);
        });
    }

    /// 当前真实预览状态；桥接的 ready/state/reply 都从这里读取。
    pub(crate) fn bridge_state(&self) -> BridgeState {
        BridgeState {
            playing: self.playback.playing,
            theme: ThemeId::from_light(self.state.light_theme),
            period: PeriodId::from_period(self.state.period),
            speed: SpeedId::from_speed(self.playback.speed),
        }
    }

    /// 把一条已严格解析的宿主命令应用到真实应用状态，并回复实际操作后的快照。
    pub(crate) fn apply_host_command(&mut self, command: HostCommand, cx: &mut Context<Self>) {
        match command {
            HostCommand::SetPlaying { playing, .. } => {
                if self.playback.playing != playing {
                    self.toggle_playback(cx);
                }
            }
            HostCommand::SetTheme { theme, .. } => {
                let light = theme.is_light();
                if self.state.light_theme != light {
                    self.set_theme(light, cx);
                }
            }
            HostCommand::SetPeriod { period, .. } => {
                let period = period.period();
                if self.state.period != period {
                    self.select_period(period, cx);
                }
            }
            HostCommand::SetSpeed { speed, .. } => {
                let speed = speed.playback_speed();
                if self.playback.speed != speed {
                    self.set_playback_speed(speed, cx);
                }
            }
            HostCommand::Reset { .. } => {
                self.reload_data(cx);
            }
        }
        if let Some(bridge) = self.embed_bridge.as_ref() {
            bridge.reply(self.bridge_state(), command.request_id());
        }
    }

    /// 渲染驱动桥接：第一帧后安排一次 ready；此后每次渲染尝试发布真实快照。
    fn sync_embed_bridge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bridge) = self.embed_bridge.as_ref().cloned() else {
            return;
        };
        if bridge.ready() {
            bridge.publish_state(self.bridge_state());
            return;
        }
        if bridge.ready_scheduled() {
            return;
        }
        bridge.mark_ready_scheduled();
        cx.on_next_frame(window, |view, _window, _cx| {
            let Some(bridge) = view.embed_bridge.as_ref().cloned() else {
                return;
            };
            bridge.announce_ready(view.bridge_state());
        });
    }

    fn show_matrix(&mut self, cx: &mut Context<Self>) {
        if self.view == ViewMode::Matrix || self.embed_mode.is_some() {
            return;
        }
        // The matrix and single-chart tick playback must not compete for the
        // same main thread. Keep the single chart state, paused.
        self.playback.playing = false;
        self.playback_task = None;
        self.panel = None;
        if self.matrix.is_none() {
            let locale = self.state.locale;
            let light_theme = self.state.light_theme;
            self.matrix = Some(cx.new(|cx| MatrixView::new(locale, light_theme, cx)));
        }
        self.view = ViewMode::Matrix;
        if let Some(matrix) = self.matrix.as_ref() {
            matrix.update(cx, |matrix, cx| matrix.on_show(cx));
        }
        cx.notify();
    }

    fn show_chart(&mut self, cx: &mut Context<Self>) {
        if self.view == ViewMode::Chart {
            return;
        }
        if let Some(matrix) = self.matrix.as_ref() {
            matrix.update(cx, |matrix, cx| matrix.pause_for_hide(cx));
        }
        self.view = ViewMode::Chart;
        self.panel = None;
        sync_document_language(self.state.locale);
        cx.notify();
    }

    fn hide_boot_placeholder(&mut self) {
        if let Some(document) = web_sys::window().and_then(|window| window.document()) {
            if let Some(boot) = document.get_element_by_id("boot") {
                boot.remove();
            }
        }
        self.boot_hidden = true;
    }

    fn close_panel(&mut self, cx: &mut Context<Self>) {
        if self.panel.is_some() {
            self.panel = None;
            cx.notify();
        }
    }

    fn toggle_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        self.panel = if self.panel == Some(panel) {
            None
        } else {
            Some(panel)
        };
        cx.notify();
    }

    fn set_locale(&mut self, locale: Locale, cx: &mut Context<Self>) {
        if self.state.locale == locale {
            return;
        }
        let previous_default = default_big_number_style(self.state.locale);
        if self.state.big_number_style == previous_default {
            self.state.big_number_style = default_big_number_style(locale);
        }
        self.state.locale = locale;
        self.chart.update(cx, |chart, cx| {
            let _ = chart.set_locale(locale, cx);
            let markers = demo_markers(chart.series(), locale);
            let _ = chart.replace_markers(markers, cx);
        });
        self.sync_symbol_meta(cx);
        if let Some(matrix) = self.matrix.as_ref() {
            matrix.update(cx, |matrix, cx| matrix.set_locale(locale, cx));
        }
        if self.view == ViewMode::Chart {
            sync_document_language(locale);
        }
        cx.notify();
    }

    fn reload_data(&mut self, cx: &mut Context<Self>) {
        match data::build_demo_series(self.state.symbol_index, self.state.period) {
            Ok(series) => {
                let speed = self.playback.speed;
                let playing = self.playback.playing;
                self.playback_task = None;
                let mut playback = PlaybackState::new(&self.state, &series);
                playback.speed = speed;
                // Period, symbol and reset change the data, not the play/pause
                // intent. Resume the tick loop when it was active; a paused
                // preview stays paused.
                playback.playing = playing;
                self.playback = playback;
                // 新系列的时间戳与价格都变了，示例标记必须按新数据重新生成并替换。
                let markers = demo_markers(&series, self.state.locale);
                self.chart.update(cx, |chart, cx| {
                    chart.set_data(series, cx);
                    chart
                        .replace_markers(markers, cx)
                        .expect("bundled demo markers must be valid");
                });
                self.sync_symbol_meta(cx);
                if playing {
                    self.spawn_playback_loop(cx);
                }
                cx.notify();
            }
            Err(error) => {
                web_sys::console::error_1(
                    &format!("KLineGP preview: failed to build demo series: {error}").into(),
                );
            }
        }
    }

    fn select_period(&mut self, period: Period, cx: &mut Context<Self>) {
        if self.state.period == period {
            return;
        }
        self.state.period = period;
        self.reload_data(cx);
    }

    fn select_symbol(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= SYMBOLS.len() {
            return;
        }
        let changed = self.state.symbol_index != index;
        self.state.symbol_index = index;
        self.panel = None;
        if changed {
            self.reload_data(cx);
        } else {
            cx.notify();
        }
    }

    fn rebuild_chart(&mut self, cx: &mut Context<Self>) {
        let series = match data::build_demo_series(self.state.symbol_index, self.state.period) {
            Ok(series) => series,
            Err(error) => {
                web_sys::console::error_1(
                    &format!("KLineGP preview: failed to rebuild chart: {error}").into(),
                );
                return;
            }
        };
        let mut config = self.state.chart_config();
        config.responsive_price_axis = self.embed_mode.is_none();
        let theme = self.state.theme();
        let speed = self.playback.speed;
        let playing = self.playback.playing;
        let mut playback = PlaybackState::new(&self.state, &series);
        playback.speed = speed;
        // Rebuilding the chart (indicators, price scale, restore defaults) also
        // keeps the current play/pause intent and resumes an active tick loop.
        playback.playing = playing;
        let chart = new_workbench_chart(
            series,
            config,
            theme,
            self.state.locale,
            &self.state.indicators,
            &self.catalog,
            &self.pending_hotkeys,
            &self.history_dirty,
            self.embed_mode.is_none(),
            cx,
        );
        self.playback_task = None;
        self.playback = playback;
        self.chart = chart;
        self.sync_symbol_meta(cx);
        if playing {
            self.spawn_playback_loop(cx);
        }
        cx.notify();
    }

    fn spawn_playback_loop(&mut self, cx: &mut Context<Self>) {
        let interval = self.playback.speed.interval();
        let task = cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor().timer(interval).await;
                let keep_going = weak
                    .update(cx, |view, cx| {
                        if !view.playback.playing {
                            return false;
                        }
                        view.push_playback_tick(cx);
                        view.playback.playing
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        });
        self.playback_task = Some(task);
    }

    fn toggle_playback(&mut self, cx: &mut Context<Self>) {
        if self.playback.playing {
            self.playback.playing = false;
            self.playback_task = None;
            cx.notify();
            return;
        }
        if self.playback.feed.is_none() {
            return;
        }
        self.playback.playing = true;
        self.spawn_playback_loop(cx);
        cx.notify();
    }

    fn set_playback_speed(&mut self, speed: PlaybackSpeed, cx: &mut Context<Self>) {
        if self.playback.speed == speed {
            return;
        }
        self.playback.speed = speed;
        if self.playback.playing {
            self.playback_task = None;
            self.spawn_playback_loop(cx);
        }
        cx.notify();
    }

    fn push_playback_tick(&mut self, cx: &mut Context<Self>) {
        let Some(feed) = self.playback.feed.as_mut() else {
            self.playback.playing = false;
            return;
        };
        let tick = feed.next_tick();
        let result = self.chart.update(cx, |chart, cx| {
            let outcome = chart.push_tick(tick);
            cx.notify();
            outcome
        });
        match result {
            Ok(TickOutcome::Dropped(reason)) => {
                web_sys::console::warn_1(
                    &format!("KLineGP preview: tick playback dropped a tick: {reason:?}").into(),
                );
                self.playback.playing = false;
            }
            Ok(outcome) => {
                let previous = self
                    .playback
                    .last_price
                    .unwrap_or(self.playback.reference_price);
                let side = if tick.price >= previous {
                    data::TradeSide::Buy
                } else {
                    data::TradeSide::Sell
                };
                self.playback.ticks = self.playback.ticks.saturating_add(1);
                self.playback.last_price = Some(tick.price);
                if matches!(outcome, TickOutcome::RolledForming) {
                    self.playback.rolled = self.playback.rolled.saturating_add(1);
                }
                if let Some(order_book) = self.playback.order_book.as_mut() {
                    order_book.advance(&tick);
                }
                self.playback.recent_trades.push_front(data::TradePrint {
                    price: tick.price,
                    quantity: tick.volume_delta,
                    side,
                });
                while self.playback.recent_trades.len() > data::RECENT_TRADES_LIMIT {
                    self.playback.recent_trades.pop_back();
                }
            }
            Err(error) => {
                web_sys::console::error_1(
                    &format!("KLineGP preview: tick playback failed: {error}").into(),
                );
                self.playback.playing = false;
            }
        }
        cx.notify();
    }

    fn playback_status(&self) -> SharedString {
        let ticks = format_big_count(self.playback.ticks, self.state.big_number_style);
        let bars = format_big_count(self.playback.total_bars(), self.state.big_number_style);
        let speed = self.playback.speed.label();
        let mut status = match (
            self.state.locale,
            self.playback.playing,
            self.playback.ticks == 0,
        ) {
            (Locale::EnUs, true, _) => format!("Playing {speed} · Ticks {ticks} · Bars {bars}"),
            (Locale::ZhCn, true, _) => format!("播放中 {speed} · Tick {ticks} · K 线 {bars} 根"),
            (Locale::EnUs, false, true) => format!("Ready · Ticks {ticks} · Bars {bars}"),
            (Locale::ZhCn, false, true) => format!("待播放 · Tick {ticks} · K 线 {bars} 根"),
            (Locale::EnUs, false, false) => format!("Paused · Ticks {ticks} · Bars {bars}"),
            (Locale::ZhCn, false, false) => format!("已暂停 · Tick {ticks} · K 线 {bars} 根"),
        };
        if let Some(price) = self.playback.last_price {
            let price = format_price(price);
            match self.state.locale {
                Locale::EnUs => status.push_str(&format!(" · Last {price}")),
                Locale::ZhCn => status.push_str(&format!(" · 最新价 {price}")),
            }
        }
        SharedString::from(status)
    }

    fn render_tick_bar(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let playing = self.playback.playing;
        let play_label = if playing {
            self.both("Pause", "暂停")
        } else {
            self.both("Play ticks", "播放 Tick")
        };
        let play = tab_button("preview-playback-toggle", play_label, playing, 7.0)
            .on_click(cx.listener(|view, _, _, cx| view.toggle_playback(cx)));
        let reset = action_button("preview-playback-reset", self.both("Reset", "重置"), false)
            .on_click(cx.listener(|view, _, _, cx| view.reload_data(cx)));
        let speeds = PlaybackSpeed::ALL
            .iter()
            .enumerate()
            .map(|(index, speed)| {
                let speed = *speed;
                tab_button(
                    ("preview-playback-speed", index),
                    speed.label(),
                    self.playback.speed == speed,
                    7.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_playback_speed(speed, cx)))
            })
            .collect::<Vec<_>>();
        let dot_color = if playing {
            0x3fb950
        } else if self.playback.ticks == 0 {
            0x607089
        } else {
            0xe3b341
        };
        let mut left = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .mr(px(6.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0x8fa6c2))
                    .child(self.both("Tick playback", "Tick 模拟播放")),
            )
            .child(play)
            .child(reset)
            .child(
                div()
                    .ml(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .p(px(2.))
                    .rounded(px(8.))
                    .bg(rgb(0x080c12))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .children(speeds),
            );
        if compact {
            left = left.flex_wrap().gap_y(px(4.));
        }
        let status = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().size(px(7.)).rounded(px(999.)).bg(rgb(dot_color)))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(0xb5c2d3))
                    .child(self.playback_status()),
            );
        let mut bar = div()
            .flex_none()
            .w_full()
            .flex()
            .bg(rgb(0x0b1118))
            .border_b_1()
            .border_color(rgb(BORDER));
        if compact {
            bar = bar
                .flex_col()
                .items_start()
                .gap(px(4.))
                .px(px(10.))
                .py(px(6.))
                .child(left)
                .child(status);
        } else {
            bar = bar
                .h(px(38.))
                .items_center()
                .justify_between()
                .px(px(14.))
                .child(left)
                .child(status);
        }
        bar.into_any_element()
    }

    fn set_theme(&mut self, light: bool, cx: &mut Context<Self>) {
        if self.state.light_theme == light {
            return;
        }
        self.state.light_theme = light;
        let theme = self.state.theme();
        self.chart
            .update(cx, |chart, cx| chart.set_theme(theme, cx));
        if let Some(matrix) = self.matrix.as_ref() {
            matrix.update(cx, |matrix, cx| matrix.set_theme(light, cx));
        }
        cx.notify();
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.set_theme(!self.state.light_theme, cx);
    }

    fn set_style(&mut self, style: ChartStyle, cx: &mut Context<Self>) {
        if self.state.chart_style == style {
            return;
        }
        self.state.chart_style = style;
        self.chart.update(cx, |chart, cx| {
            let _ = chart.set_chart_style(style, cx);
        });
        cx.notify();
    }

    fn set_price_mode(&mut self, mode: PriceScaleMode, cx: &mut Context<Self>) {
        if self.state.price_scale_mode == mode {
            return;
        }
        self.state.price_scale_mode = mode;
        self.rebuild_chart(cx);
    }

    fn set_timezone(&mut self, minutes: i32, cx: &mut Context<Self>) {
        if TimeZoneOffset::new(minutes).is_none() {
            return;
        }
        self.state.timezone_minutes = minutes;
        self.panel = None;
        let options = self.state.display_options();
        let time_zone = ChartTimeZone::fixed(self.state.timezone());
        self.chart.update(cx, |chart, cx| {
            let _ = chart.set_time_zone(time_zone, cx);
            let _ = chart.set_display_options(options, cx);
        });
        cx.notify();
    }

    fn set_zoom_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.state.zoom_enabled == enabled {
            return;
        }
        self.state.zoom_enabled = enabled;
        self.chart.update(cx, |chart, _cx| {
            let _ = chart.set_zoom_enabled(enabled);
        });
        cx.notify();
    }

    fn set_scroll_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.state.scroll_enabled == enabled {
            return;
        }
        self.state.scroll_enabled = enabled;
        self.chart.update(cx, |chart, _cx| {
            let _ = chart.set_scroll_enabled(enabled);
        });
        cx.notify();
    }

    fn set_market_panel_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.state.market.enabled == enabled {
            return;
        }
        self.state.market.enabled = enabled;
        if !enabled {
            self.narrow_market_open = false;
        }
        cx.notify();
    }

    fn set_market_depth(&mut self, depth: usize, cx: &mut Context<Self>) {
        if !data::ORDER_BOOK_DEPTH_OPTIONS.contains(&depth) || self.state.market.depth == depth {
            return;
        }
        self.state.market.depth = depth;
        cx.notify();
    }

    fn toggle_narrow_market(&mut self, cx: &mut Context<Self>) {
        self.narrow_market_open = !self.narrow_market_open;
        cx.notify();
    }

    fn close_narrow_market(&mut self, cx: &mut Context<Self>) {
        if self.narrow_market_open {
            self.narrow_market_open = false;
            cx.notify();
        }
    }

    fn set_market_recent_trades(&mut self, recent_trades: bool, cx: &mut Context<Self>) {
        if self.state.market.recent_trades == recent_trades {
            return;
        }
        self.state.market.recent_trades = recent_trades;
        cx.notify();
    }

    fn set_big_number_style(&mut self, style: BigNumberStyle, cx: &mut Context<Self>) {
        if self.state.big_number_style == style {
            return;
        }
        self.state.big_number_style = style;
        cx.notify();
    }

    fn reset_settings(&mut self, cx: &mut Context<Self>) {
        self.state.light_theme = false;
        self.state.chart_style = ChartStyle::CandleSolid;
        self.state.price_scale_mode = PriceScaleMode::Linear;
        self.state.timezone_minutes = 0;
        self.state.zoom_enabled = true;
        self.state.scroll_enabled = true;
        self.state.market = MarketDataSettings::default();
        self.state.big_number_style = default_big_number_style(self.state.locale);
        self.narrow_market_open = false;
        self.rebuild_chart(cx);
        if let Some(matrix) = self.matrix.as_ref() {
            matrix.update(cx, |matrix, cx| matrix.set_theme(false, cx));
        }
    }

    fn toggle_indicator(&mut self, choice: IndicatorChoice, cx: &mut Context<Self>) {
        let checked = !choice.checked(&self.state.indicators);
        let mut next = self.state.indicators;
        choice.toggle(&mut next);
        let outcome = self.chart.update(cx, |chart, cx| {
            toggle_indicator_runtime(chart, choice, checked, &next, cx)
        });
        match outcome {
            Ok(()) => {
                self.state.indicators = next;
                cx.notify();
            }
            Err(error) => {
                self.rebuild_chart(cx);
                web_sys::console::error_1(
                    &format!("KLineGP preview: indicator update failed; chart rebuilt: {error}")
                        .into(),
                );
            }
        }
    }

    fn export_png(&self) {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let Some(canvas) = document
            .query_selector("canvas")
            .ok()
            .flatten()
            .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok())
        else {
            return;
        };
        let Ok(data_url) = canvas.to_data_url_with_type("image/png") else {
            return;
        };
        let Some(anchor) = document
            .create_element("a")
            .ok()
            .and_then(|element| element.dyn_into::<web_sys::HtmlAnchorElement>().ok())
        else {
            return;
        };
        let symbol = SYMBOLS
            .get(self.state.symbol_index)
            .map(|symbol| symbol.code)
            .unwrap_or("demo")
            .to_ascii_lowercase();
        let period = data::period_label(self.state.period).to_ascii_lowercase();
        anchor.set_href(&data_url);
        anchor.set_download(&format!("klinegp-{symbol}-{period}.png"));
        anchor.click();
    }

    fn render_market_panel(&self, overlay: bool, cx: &mut Context<Self>) -> AnyElement {
        let palette = MarketPalette::for_theme(self.state.light_theme);
        let Some(order_book) = self.playback.order_book.as_ref() else {
            return div().into_any_element();
        };
        let snapshot = order_book.snapshot();
        let depth = self
            .state
            .market
            .depth
            .min(snapshot.asks.len())
            .min(snapshot.bids.len());
        if depth == 0 {
            return div().into_any_element();
        }

        let price = snapshot.last_price;
        let reference = self.playback.reference_price;
        let change = price - reference;
        let change_percent = if reference > 0.0 {
            change / reference * 100.0
        } else {
            0.0
        };
        let change_color = if change > 0.0 {
            palette.bid_text
        } else if change < 0.0 {
            palette.ask_text
        } else {
            palette.muted
        };
        let last_color = if change == 0.0 {
            palette.primary
        } else {
            change_color
        };
        let decimals = data::price_decimals(price);
        let (status_label, status_color) = if self.playback.playing {
            (self.both("LIVE · SIM", "模拟中"), palette.status_live)
        } else if self.playback.ticks > 0 {
            (self.both("PAUSED", "已暂停"), palette.status_paused)
        } else {
            (self.both("READY", "待播放"), palette.status_ready)
        };
        let best_bid = snapshot
            .bids
            .first()
            .map(|level| level.price)
            .unwrap_or(price);
        let best_ask = snapshot
            .asks
            .first()
            .map(|level| level.price)
            .unwrap_or(price);
        let visible_bid_total: f64 = snapshot
            .bids
            .iter()
            .take(depth)
            .map(|level| level.quantity)
            .sum();
        let visible_ask_total: f64 = snapshot
            .asks
            .iter()
            .take(depth)
            .map(|level| level.quantity)
            .sum();
        let visible_total = visible_bid_total + visible_ask_total;
        let bid_ratio = if visible_total > 0.0 {
            visible_bid_total / visible_total
        } else {
            0.5
        };
        let inner_width = MARKET_PANEL_WIDTH - MARKET_PANEL_PADDING * 2.0;
        let bid_width = (inner_width * bid_ratio as f32).clamp(0.0, inner_width);
        let max_cumulative = visible_bid_total.max(visible_ask_total).max(1.0);

        let mut header_right = div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(div().size(px(6.)).rounded(px(999.)).bg(rgb(status_color)))
            .child(
                div()
                    .text_size(px(9.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(status_color))
                    .child(status_label),
            );
        if overlay {
            header_right = header_right.child(
                div()
                    .id("preview-market-panel-close")
                    .size(px(20.))
                    .ml(px(2.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(5.))
                    .bg(rgb(palette.neutral_card_bg))
                    .border_1()
                    .border_color(rgb(palette.border))
                    .cursor_pointer()
                    .tab_index(0)
                    .focusable()
                    .role(Role::Button)
                    .aria_label(self.both("Close market depth", "关闭盘口深度"))
                    .hover(|style| style.bg(rgb(palette.bid_card_bg)))
                    .focus_visible(|style| style.border_color(rgb(FOCUS_RING)))
                    .on_click(cx.listener(|view, _, _, cx| view.close_narrow_market(cx)))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(palette.muted))
                            .child("×"),
                    ),
            );
        }
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(palette.heading))
                    .child(self.both("Market depth", "盘口深度")),
            )
            .child(header_right);

        let last_row = div()
            .mt(px(6.))
            .flex()
            .items_end()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(palette.muted))
                            .child(self.both("Last price", "最新价")),
                    )
                    .child(
                        div()
                            .text_size(px(23.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(last_color))
                            .child(format_price(price)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(change_color))
                            .child(format_signed_price(change, decimals)),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(change_color))
                            .child(format_signed_percent(change_percent)),
                    ),
            );

        let stat_cards = div()
            .mt(px(6.))
            .flex()
            .gap(px(6.))
            .child(market_stat_card(
                self.both("Best bid", "买一"),
                format_price(best_bid),
                palette.bid_card_value,
                palette.bid_card_bg,
                palette.bid_card_border,
                palette.muted,
            ))
            .child(market_stat_card(
                self.both("Best ask", "卖一"),
                format_price(best_ask),
                palette.ask_card_value,
                palette.ask_card_bg,
                palette.ask_card_border,
                palette.muted,
            ))
            .child(market_stat_card(
                self.both("Spread", "价差"),
                format!("{:.*}", decimals, snapshot.spread),
                palette.neutral_card_value,
                palette.neutral_card_bg,
                palette.neutral_card_border,
                palette.muted,
            ));

        let bid_label = format!("{} {:.0}%", self.both("Bids", "买盘"), bid_ratio * 100.0);
        let ask_label = format!(
            "{} {:.0}%",
            self.both("Asks", "卖盘"),
            (1.0 - bid_ratio) * 100.0
        );
        let imbalance = div()
            .mt(px(7.))
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(9.))
                    .text_color(rgb(palette.muted))
                    .child(div().text_color(rgb(palette.bid_text)).child(bid_label))
                    .child(div().text_color(rgb(palette.ask_text)).child(ask_label)),
            )
            .child(
                div()
                    .h(px(4.))
                    .w_full()
                    .flex()
                    .child(div().h(px(4.)).w(px(bid_width)).bg(rgb(MARKET_BID)))
                    .child(div().h(px(4.)).flex_1().bg(rgb(MARKET_ASK))),
            );

        let book_meta = format!(
            "{} {} · #{:04}",
            depth,
            self.both("levels", "档"),
            snapshot.sequence
        );
        let book_header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(palette.heading))
                    .child(self.both("Order book", "订单簿")),
            )
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(rgb(palette.meta))
                    .child(book_meta),
            );
        let book_columns = div()
            .mt(px(3.))
            .flex()
            .items_center()
            .h(px(14.))
            .text_size(px(9.))
            .text_color(rgb(palette.meta))
            .child(div().w(px(72.)).child(self.both("Price", "价格")))
            .child(
                div()
                    .w(px(52.))
                    .text_right()
                    .child(self.both("Size", "数量")),
            )
            .child(
                div()
                    .w(px(52.))
                    .text_right()
                    .child(self.both("Total", "累计")),
            )
            .child(
                div()
                    .flex_1()
                    .text_right()
                    .child(self.both("Depth", "深度")),
            );

        let mut ask_rows = Vec::with_capacity(depth);
        let mut cumulative = 0.0;
        for level in snapshot.asks.iter().take(depth) {
            cumulative += level.quantity;
            ask_rows.push(market_book_row(
                level.price,
                level.quantity,
                cumulative,
                max_cumulative,
                palette.ask_text,
                palette.ask_bar,
                &palette,
                self.state.big_number_style,
            ));
        }
        ask_rows.reverse();

        let mut bid_rows = Vec::with_capacity(depth);
        let mut cumulative = 0.0;
        for level in snapshot.bids.iter().take(depth) {
            cumulative += level.quantity;
            bid_rows.push(market_book_row(
                level.price,
                level.quantity,
                cumulative,
                max_cumulative,
                palette.bid_text,
                palette.bid_bar,
                &palette,
                self.state.big_number_style,
            ));
        }

        let spread_row = div()
            .h(px(17.))
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .border_t_1()
            .border_b_1()
            .border_color(rgb(palette.spread_border))
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(rgb(palette.muted))
                    .child(self.both("Spread", "价差")),
            )
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(rgb(palette.spread_value))
                    .child(format!("{:.*}", decimals, snapshot.spread)),
            );

        let book_section = div()
            .mt(px(8.))
            .flex()
            .flex_col()
            .child(book_header)
            .child(book_columns)
            .child(div().mt(px(2.)).flex().flex_col().children(ask_rows))
            .child(spread_row)
            .child(div().flex().flex_col().children(bid_rows));

        let recent_section: Option<AnyElement> = if self.state.market.recent_trades {
            let mut trade_rows = Vec::with_capacity(RECENT_TRADES_VISIBLE);
            for trade in self
                .playback
                .recent_trades
                .iter()
                .take(RECENT_TRADES_VISIBLE)
            {
                let (side_label, side_color) = match trade.side {
                    data::TradeSide::Buy => (self.both("Buy", "买盘"), palette.bid_text),
                    data::TradeSide::Sell => (self.both("Sell", "卖盘"), palette.ask_text),
                };
                trade_rows.push(
                    div()
                        .h(px(16.))
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .w(px(72.))
                                .text_size(px(11.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(side_color))
                                .child(format_price(trade.price)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(10.))
                                .text_color(rgb(palette.body))
                                .text_right()
                                .child(format_quantity(
                                    trade.quantity,
                                    self.state.big_number_style,
                                )),
                        )
                        .child(
                            div()
                                .w(px(40.))
                                .text_size(px(10.))
                                .text_color(rgb(side_color))
                                .text_right()
                                .child(side_label),
                        ),
                );
            }
            let recent_content =
                if trade_rows.is_empty() {
                    div()
                        .h(px(48.))
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .bg(rgb(palette.empty_bg))
                        .border_1()
                        .border_color(rgb(palette.empty_border))
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(rgb(palette.empty_text))
                                .child(self.both(
                                    "Play ticks to see recent trades",
                                    "播放 Tick 查看最近成交",
                                )),
                        )
                        .into_any_element()
                } else {
                    div()
                        .w_full()
                        .min_h(px(48.))
                        .flex()
                        .flex_col()
                        .children(trade_rows)
                        .into_any_element()
                };
            Some(
                div()
                    .mt(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(palette.heading))
                                    .child(self.both("Recent trades", "最近成交")),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .text_color(rgb(palette.meta))
                                    .child(self.both("Last 3", "最近 3 笔")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .h(px(14.))
                            .text_size(px(9.))
                            .text_color(rgb(palette.meta))
                            .child(div().w(px(72.)).child(self.both("Price", "价格")))
                            .child(div().flex_1().text_right().child(self.both("Size", "数量")))
                            .child(
                                div()
                                    .w(px(40.))
                                    .text_right()
                                    .child(self.both("Side", "方向")),
                            ),
                    )
                    .child(recent_content)
                    .into_any_element(),
            )
        } else {
            None
        };

        let mut panel = div()
            .flex_none()
            .w(px(MARKET_PANEL_WIDTH))
            .h_full()
            .flex()
            .flex_col()
            .px(px(MARKET_PANEL_PADDING))
            .pt(px(10.))
            .pb(px(8.))
            .bg(rgb(palette.panel_bg))
            .border_l_1()
            .border_color(rgb(palette.border))
            .child(header)
            .child(last_row)
            .child(stat_cards)
            .child(imbalance)
            .child(book_section);
        if let Some(recent) = recent_section {
            panel = panel.child(recent);
        }
        panel.into_any_element()
    }

    fn render_header(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let symbol_code = SYMBOLS
            .get(self.state.symbol_index)
            .map(|symbol| symbol.code)
            .unwrap_or(SYMBOLS[0].code);

        let brand = div()
            .flex()
            .items_center()
            .gap(px(9.))
            .child(img(Arc::clone(&*BRAND_MARK)).flex_none().size(px(30.)))
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(TEXT))
                    .child("KLineGP"),
            );

        let view_switch = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(9.))
            .bg(rgb(0x0b1017))
            .border_1()
            .border_color(rgb(0x33465f))
            .child(
                tab_button(
                    "preview-view-chart",
                    self.both("Chart", "图表"),
                    self.view == ViewMode::Chart,
                    6.0,
                )
                .on_click(cx.listener(|view, _, _, cx| view.show_chart(cx))),
            )
            .child(
                tab_button(
                    "preview-view-matrix",
                    self.both("Matrix", "性能矩阵"),
                    self.view == ViewMode::Matrix,
                    6.0,
                )
                .on_click(cx.listener(|view, _, _, cx| view.show_matrix(cx))),
            );

        let symbol_button = div()
            .id("preview-symbol-button")
            .h(px(28.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(px(7.))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER))
            .cursor_pointer()
            .tab_index(0)
            .focusable()
            .role(Role::Button)
            .aria_label(self.both("Open symbol picker", "选择合成标的"))
            .hover(|style| style.bg(rgb(SURFACE_HOVER)).border_color(rgb(0x3d5678)))
            .focus_visible(|style| style.border_color(rgb(FOCUS_RING)))
            .on_click(cx.listener(|view, _, _, cx| view.toggle_panel(Panel::Symbols, cx)))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(TEXT))
                    .child(symbol_code),
            )
            .child(div().text_size(px(12.)).text_color(rgb(MUTED)).child("›"));

        let timeframe_buttons = TIMEFRAMES
            .iter()
            .enumerate()
            .map(|(index, period)| {
                let period = *period;
                tab_button(
                    ("preview-timeframe", index),
                    data::period_label(period),
                    self.state.period == period,
                    7.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.select_period(period, cx)))
            })
            .collect::<Vec<_>>();
        let mut timeframes = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(9.))
            .bg(rgb(0x0b1017))
            .border_1()
            .border_color(rgb(BORDER))
            .children(timeframe_buttons);
        if compact {
            timeframes = timeframes.flex_wrap().gap_y(px(2.));
        }

        let language_switch = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(16.))
            .bg(rgb(0x0b1017))
            .border_1()
            .border_color(rgb(0x33465f))
            .child(
                tab_button(
                    "preview-locale-en",
                    "English",
                    self.state.locale == Locale::EnUs,
                    13.0,
                )
                .on_click(cx.listener(|view, _, _, cx| view.set_locale(Locale::EnUs, cx))),
            )
            .child(
                tab_button(
                    "preview-locale-zh",
                    "中文",
                    self.state.locale == Locale::ZhCn,
                    13.0,
                )
                .on_click(cx.listener(|view, _, _, cx| view.set_locale(Locale::ZhCn, cx))),
            );

        let synthetic_badge = div()
            .h(px(24.))
            .px(px(8.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .bg(rgb(0x162231))
            .border_1()
            .border_color(rgb(0x24354a))
            .text_size(px(11.))
            .text_color(rgb(0x9fb3cc))
            .child(self.both("Synthetic data", "合成数据"));

        // 只给单图工作台加示例标记说明；Matrix 保持原样，不显示标记也不加徽章。
        let marker_badge = div()
            .h(px(24.))
            .px(px(8.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .bg(rgb(0x162231))
            .border_1()
            .border_color(rgb(0x24354a))
            .text_size(px(11.))
            .text_color(rgb(0x9fb3cc))
            .child(self.both(
                "Example markers · not strategy signals",
                "示例标记，非策略信号",
            ));

        let github_link = action_button("preview-github-link", "GitHub ↗", false)
            .role(Role::Link)
            .aria_label(self.both(
                "Open the KLineGP project on GitHub",
                "在 GitHub 打开 KLineGP 仓库",
            ))
            .on_click(cx.listener(|_, _, _, cx| cx.open_url(GITHUB_URL)));

        let top_theme_label = if self.state.light_theme {
            self.both("Theme: Light", "主题：浅色")
        } else {
            self.both("Theme: Dark", "主题：深色")
        };
        let top_theme = action_button("preview-matrix-theme", top_theme_label, false)
            .on_click(cx.listener(|view, _, _, cx| view.toggle_theme(cx)));
        let top_row = if compact {
            // 窄屏：不保留一行塞满的桌面排布，而是把主要控件分组换行；
            // 营销徽章、GitHub 外链与右侧说明在紧凑布局中隐藏，优先保留图表操作。
            let mut primary = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .child(brand)
                .child(view_switch)
                .child(language_switch);
            if self.view == ViewMode::Chart {
                primary = primary.child(symbol_button);
            } else {
                primary = primary.child(top_theme);
            }
            let mut row = div()
                .flex_none()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(6.))
                .px(px(10.))
                .py(px(7.))
                .bg(rgb(CHROME_TOP))
                .border_b_1()
                .border_color(rgb(BORDER))
                .child(primary);
            if self.view == ViewMode::Chart {
                row = row.child(timeframes);
            }
            row
        } else {
            let mut top_left = div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(brand)
                .child(view_switch);
            if self.view == ViewMode::Chart {
                top_left = top_left.child(symbol_button).child(timeframes);
            }
            let mut top_right = div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(synthetic_badge);
            if self.view == ViewMode::Chart {
                top_right = top_right.child(marker_badge);
            }
            top_right = top_right.child(language_switch).child(github_link);
            if self.view == ViewMode::Matrix {
                top_right = top_right.child(top_theme);
            }
            div()
                .flex_none()
                .h(px(46.))
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .px(px(14.))
                .bg(rgb(CHROME_TOP))
                .border_b_1()
                .border_color(rgb(BORDER))
                .child(top_left)
                .child(top_right)
        };

        if self.view == ViewMode::Matrix {
            return div()
                .flex_none()
                .w_full()
                .flex()
                .flex_col()
                .child(top_row)
                .into_any_element();
        }

        let indicators = action_button(
            "preview-open-indicators",
            self.both("Indicators", "指标"),
            self.panel == Some(Panel::Indicators),
        )
        .on_click(cx.listener(|view, _, _, cx| view.toggle_panel(Panel::Indicators, cx)));
        let timezone = action_button(
            "preview-open-timezone",
            self.both("Timezone", "时区"),
            self.panel == Some(Panel::Timezone),
        )
        .on_click(cx.listener(|view, _, _, cx| view.toggle_panel(Panel::Timezone, cx)));
        let settings = action_button(
            "preview-open-settings",
            self.both("Settings", "设置"),
            self.panel == Some(Panel::Settings),
        )
        .on_click(cx.listener(|view, _, _, cx| view.toggle_panel(Panel::Settings, cx)));
        let theme_label = if self.state.light_theme {
            self.both("Theme: Light", "主题：浅色")
        } else {
            self.both("Theme: Dark", "主题：深色")
        };
        let theme = action_button("preview-toggle-theme", theme_label, false)
            .on_click(cx.listener(|view, _, _, cx| view.toggle_theme(cx)));
        let export = action_button(
            "preview-export-png",
            self.both("Export PNG", "导出 PNG"),
            false,
        )
        .on_click(cx.listener(|view, _, _, _| view.export_png()));
        let fullscreen =
            action_button("preview-fullscreen", self.both("Fullscreen", "全屏"), false)
                .on_click(cx.listener(|_view, _, _, _| toggle_fullscreen()));
        let can_undo = self.chart.read(cx).can_undo();
        let can_redo = self.chart.read(cx).can_redo();
        let undo =
            history_action_button("preview-undo-overlay", self.both("Undo", "撤销"), can_undo)
                .aria_label(self.both(
                    "Undo last overlay edit (no default shortcut)",
                    "撤销上一步画线编辑（无默认快捷键）",
                ))
                .on_click(cx.listener(|view, _, _, cx| view.undo_overlay_edit(cx)));
        let redo =
            history_action_button("preview-redo-overlay", self.both("Redo", "重做"), can_redo)
                .aria_label(self.both(
                    "Redo last overlay edit (no default shortcut)",
                    "重做上一步画线编辑（无默认快捷键）",
                ))
                .on_click(cx.listener(|view, _, _, cx| view.redo_overlay_edit(cx)));

        let mut actions = div().flex().items_center().gap(px(5.));
        if compact {
            if self.state.market.enabled {
                let depth_open = self.narrow_market_open;
                let depth_label = if depth_open {
                    self.both("Hide depth", "收起盘口")
                } else {
                    self.both("Market depth", "盘口")
                };
                actions = actions.child(
                    action_button("preview-toggle-market-panel", depth_label, depth_open)
                        .aria_label(self.both(
                            "Show or hide the market depth panel",
                            "显示或隐藏盘口深度面板",
                        ))
                        .on_click(cx.listener(|view, _, _, cx| view.toggle_narrow_market(cx))),
                );
            }
            actions = actions.flex_wrap().gap_y(px(4.));
        }
        actions = actions
            .child(undo)
            .child(redo)
            .child(indicators)
            .child(timezone)
            .child(settings)
            .child(theme)
            .child(export)
            .child(fullscreen);
        let right_note = div()
            .text_size(px(11.))
            .text_color(rgb(MUTED))
            .child(self.both(
                "Synthetic data · GPUI Web (WASM)",
                "合成数据 · GPUI Web (WASM)",
            ));
        let bottom_row = if compact {
            div()
                .flex_none()
                .w_full()
                .flex()
                .flex_col()
                .items_start()
                .px(px(10.))
                .py(px(6.))
                .bg(rgb(CHROME_SUB))
                .border_b_1()
                .border_color(rgb(BORDER))
                .child(actions)
        } else {
            div()
                .flex_none()
                .h(px(40.))
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .px(px(14.))
                .bg(rgb(CHROME_SUB))
                .border_b_1()
                .border_color(rgb(BORDER))
                .child(actions)
                .child(right_note)
        };

        div()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .child(top_row)
            .child(bottom_row)
            .child(self.render_tick_bar(compact, cx))
            .into_any_element()
    }

    fn modal_card(
        &self,
        title: &'static str,
        width: f32,
        body: AnyElement,
        cx: &mut Context<Self>,
    ) -> Div {
        let close = div()
            .id("preview-modal-close")
            .size(px(26.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .bg(rgb(SURFACE))
            .border_1()
            .border_color(rgb(BORDER))
            .cursor_pointer()
            .tab_index(0)
            .focusable()
            .role(Role::Button)
            .aria_label(self.both("Close", "关闭"))
            .hover(|style| style.bg(rgb(0x243348)))
            .focus_visible(|style| style.border_color(rgb(FOCUS_RING)))
            .on_click(cx.listener(|view, _, _, cx| view.close_panel(cx)))
            .child(div().text_size(px(16.)).text_color(rgb(TEXT)).child("×"));
        div()
            .w(px(width))
            .flex()
            .flex_col()
            .gap(px(14.))
            .p(px(20.))
            .rounded(px(12.))
            .bg(rgb(MODAL_BG))
            .border_1()
            .border_color(rgb(MODAL_BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(TEXT))
                            .child(title),
                    )
                    .child(close),
            )
            .child(body)
            .occlude()
    }

    fn render_symbols_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        for (index, symbol) in SYMBOLS.iter().enumerate() {
            let selected = self.state.symbol_index == index;
            let description = if self.state.locale == Locale::EnUs {
                symbol.description_en
            } else {
                symbol.description_zh
            };
            rows.push(
                div()
                    .id(("preview-symbol-option", index))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(12.))
                    .py(px(10.))
                    .rounded(px(8.))
                    .bg(rgb(if selected { MODAL_SELECTED } else { MODAL_ROW }))
                    .border_1()
                    .border_color(rgb(if selected {
                        MODAL_SELECTED_BORDER
                    } else {
                        BORDER
                    }))
                    .cursor_pointer()
                    .tab_index(0)
                    .focusable()
                    .role(Role::Button)
                    .aria_label(symbol.code)
                    .hover(|style| style.bg(rgb(0x1b2a3f)))
                    .focus_visible(|style| style.border_color(rgb(FOCUS_RING)))
                    .on_click(cx.listener(move |view, _, _, cx| view.select_symbol(index, cx)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(TEXT))
                                    .child(symbol.code),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(MUTED))
                                    .child(description),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(0x8fb8ff))
                            .child(if selected {
                                self.both("Active", "当前")
                            } else {
                                ""
                            }),
                    )
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child(self.both(
                        "Deterministic synthetic data. No market feed or API keys.",
                        "确定性合成数据，不接入真实行情或 API Key。",
                    )),
            )
            .children(rows)
            .into_any_element()
    }

    fn render_timezone_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        for (index, minutes) in TIMEZONE_OFFSETS.iter().copied().enumerate() {
            let Some(offset) = TimeZoneOffset::new(minutes) else {
                continue;
            };
            let selected = self.state.timezone_minutes == minutes;
            rows.push(
                div()
                    .id(("preview-timezone", index))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(12.))
                    .py(px(9.))
                    .rounded(px(8.))
                    .bg(rgb(if selected { MODAL_SELECTED } else { MODAL_ROW }))
                    .border_1()
                    .border_color(rgb(if selected {
                        MODAL_SELECTED_BORDER
                    } else {
                        BORDER
                    }))
                    .cursor_pointer()
                    .tab_index(0)
                    .focusable()
                    .role(Role::Button)
                    .aria_label(offset.label())
                    .hover(|style| style.bg(rgb(0x1b2a3f)))
                    .focus_visible(|style| style.border_color(rgb(FOCUS_RING)))
                    .on_click(cx.listener(move |view, _, _, cx| view.set_timezone(minutes, cx)))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(if selected {
                                FontWeight::BOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(rgb(TEXT))
                            .child(offset.label()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(0x8fb8ff))
                            .child(if selected {
                                self.both("Active", "当前")
                            } else {
                                ""
                            }),
                    )
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(7.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child(self.both(
                        "Fixed UTC offsets. Daylight saving rules are not applied.",
                        "固定 UTC 偏移，不处理夏令时规则。",
                    )),
            )
            .children(rows)
            .into_any_element()
    }

    fn indicator_rows(
        &self,
        choices: &[IndicatorChoice],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        choices
            .iter()
            .map(|choice| {
                let choice = *choice;
                let selected = choice.checked(&self.state.indicators);
                let label = choice.label(self.state.locale);
                div()
                    .id(("preview-indicator", choice as usize))
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(7.))
                    .bg(rgb(if selected { 0x152238 } else { MODAL_ROW }))
                    .border_1()
                    .border_color(rgb(if selected { 0x2e4d77 } else { 0x1d2938 }))
                    .cursor_pointer()
                    .tab_index(0)
                    .focusable()
                    .role(Role::Button)
                    .aria_label(label)
                    .hover(|style| style.bg(rgb(0x1a283c)))
                    .focus_visible(|style| style.border_color(rgb(FOCUS_RING)))
                    .on_click(cx.listener(move |view, _, _, cx| view.toggle_indicator(choice, cx)))
                    .child(checkbox_box(selected))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(if selected { TEXT } else { 0xc3cfde }))
                            .child(label),
                    )
                    .into_any_element()
            })
            .collect()
    }

    fn render_indicators_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let main_rows = self.indicator_rows(&IndicatorChoice::MAIN, cx);
        let sub_rows = self.indicator_rows(&IndicatorChoice::SUB, cx);
        let demo_controls = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .child(
                action_button(
                    "preview-stepband-upper-style",
                    self.both("UPPER style", "UPPER 样式"),
                    false,
                )
                .on_click(cx.listener(|view, _, _, cx| view.cycle_step_band_style(0, cx))),
            )
            .child(
                action_button(
                    "preview-stepband-band-style",
                    self.both("BAND style", "BAND 样式"),
                    false,
                )
                .on_click(cx.listener(|view, _, _, cx| view.cycle_step_band_style(1, cx))),
            )
            .child(
                action_button(
                    "preview-apply-hex",
                    self.both("Apply #7C4DFF", "应用 #7C4DFF"),
                    false,
                )
                .on_click(cx.listener(|view, _, _, cx| view.apply_demo_hex_color(cx))),
            )
            .child(
                action_button(
                    "preview-clear-unlocked",
                    self.both("Clear unlocked", "清除未锁定"),
                    false,
                )
                .on_click(cx.listener(|view, _, _, cx| view.clear_unlocked_overlays(cx))),
            )
            .child(
                action_button(
                    "preview-export-overlays",
                    self.both("Export overlays JSON", "导出画线 JSON"),
                    false,
                )
                .on_click(cx.listener(|view, _, _, cx| view.export_overlays_json(cx))),
            )
            .child(
                action_button(
                    "preview-load-v1-overlays",
                    self.both("Load v1 sample", "加载 v1 示例"),
                    false,
                )
                .on_click(cx.listener(|view, _, _, cx| view.load_legacy_v1_overlays(cx))),
            )
            .child(
                action_button(
                    "preview-load-v2-overlays",
                    self.both("Load v2 sample", "加载 v2 示例"),
                    false,
                )
                .on_click(cx.listener(|view, _, _, cx| view.load_v2_sample_overlays(cx))),
            )
            .child(
                action_button(
                    "preview-export-snapshots",
                    self.both("Export snapshots JSON", "导出指标快照"),
                    false,
                )
                .on_click(cx.listener(|view, _, _, cx| view.export_indicator_snapshots(cx))),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(section_label(self.both("Main chart overlays", "主图叠加")))
            .child(div().flex().flex_col().gap(px(4.)).children(main_rows))
            .child(section_label(self.both("Lower panes", "副图")))
            .child(div().flex().flex_col().gap(px(4.)).children(sub_rows))
            .child(section_label(self.both("0.4 DEMO CONTROLS", "0.4 演示控制")))
            .child(demo_controls)
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child(self.both(
                        "Hotkeys: b cycles STEPBAND UPPER style; Ctrl+L clears unlocked overlays. Style presets cycle Default → Accent → Alternate.",
                        "热键：b 切换 STEPBAND 上轨样式；Ctrl+L 清除未锁定画线。样式预设按 默认 → 强调 → 粗线 循环。",
                    )),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child(self.both(
                        "Undo / Redo have no default shortcut: use the Undo / Redo buttons in the top action bar. Web selection: Ctrl+click to toggle, Shift+drag to marquee; Ctrl+C/X/V/D edit overlays.",
                        "撤销 / 重做没有默认快捷键：请使用顶栏的“撤销 / 重做”按钮。Web 端选择：Ctrl+点击切换多选、Shift+拖动框选；Ctrl+C/X/V/D 编辑画线。",
                    )),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child(self.both(
                        "Indicator changes apply instantly at runtime and preserve tick playback, drawings and zoom. CHANNEL and STEPBAND are custom indicators provided by the shared catalog.",
                        "指标变更在运行时即时生效，保留 Tick 回放、绘图与缩放。CHANNEL 与 STEPBAND 是共享目录提供的自定义指标。",
                    )),
            )
            .into_any_element()
    }

    fn render_settings_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme_buttons = [false, true]
            .into_iter()
            .enumerate()
            .map(|(index, light)| {
                let label = if light {
                    self.both("Light", "浅色")
                } else {
                    self.both("Dark", "深色")
                };
                tab_button(
                    ("preview-theme-option", index),
                    label,
                    self.state.light_theme == light,
                    7.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_theme(light, cx)))
            })
            .collect::<Vec<_>>();
        let style_buttons = ChartStyle::ALL
            .iter()
            .enumerate()
            .map(|(index, style)| {
                let style = *style;
                tab_button(
                    ("preview-style-option", index),
                    chart_style_label(style, self.state.locale),
                    self.state.chart_style == style,
                    7.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_style(style, cx)))
            })
            .collect::<Vec<_>>();
        let price_buttons = [
            PriceScaleMode::Linear,
            PriceScaleMode::Percent,
            PriceScaleMode::Log,
        ]
        .into_iter()
        .enumerate()
        .map(|(index, mode)| {
            tab_button(
                ("preview-price-option", index),
                price_scale_mode_label(mode, self.state.locale),
                self.state.price_scale_mode == mode,
                7.0,
            )
            .on_click(cx.listener(move |view, _, _, cx| view.set_price_mode(mode, cx)))
        })
        .collect::<Vec<_>>();
        let market_panel_buttons = [true, false]
            .into_iter()
            .enumerate()
            .map(|(index, enabled)| {
                let label = if enabled {
                    self.both("On", "开启")
                } else {
                    self.both("Off", "关闭")
                };
                tab_button(
                    ("preview-market-panel-option", index),
                    label,
                    self.state.market.enabled == enabled,
                    7.0,
                )
                .on_click(
                    cx.listener(move |view, _, _, cx| view.set_market_panel_enabled(enabled, cx)),
                )
            })
            .collect::<Vec<_>>();
        let market_depth_buttons = data::ORDER_BOOK_DEPTH_OPTIONS
            .iter()
            .enumerate()
            .map(|(index, depth)| {
                let depth = *depth;
                tab_button(
                    ("preview-market-depth-option", index),
                    format!("{depth}"),
                    self.state.market.depth == depth,
                    7.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_market_depth(depth, cx)))
            })
            .collect::<Vec<_>>();
        let recent_trade_buttons = [true, false]
            .into_iter()
            .enumerate()
            .map(|(index, shown)| {
                let label = if shown {
                    self.both("On", "显示")
                } else {
                    self.both("Off", "隐藏")
                };
                tab_button(
                    ("preview-market-trades-option", index),
                    label,
                    self.state.market.recent_trades == shown,
                    7.0,
                )
                .on_click(
                    cx.listener(move |view, _, _, cx| view.set_market_recent_trades(shown, cx)),
                )
            })
            .collect::<Vec<_>>();
        let zoom_buttons = [true, false]
            .into_iter()
            .enumerate()
            .map(|(index, enabled)| {
                let label = if enabled {
                    self.both("On", "开启")
                } else {
                    self.both("Off", "关闭")
                };
                tab_button(
                    ("preview-zoom-option", index),
                    label,
                    self.state.zoom_enabled == enabled,
                    7.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_zoom_enabled(enabled, cx)))
            })
            .collect::<Vec<_>>();
        let pan_buttons = [true, false]
            .into_iter()
            .enumerate()
            .map(|(index, enabled)| {
                let label = if enabled {
                    self.both("On", "开启")
                } else {
                    self.both("Off", "关闭")
                };
                tab_button(
                    ("preview-pan-option", index),
                    label,
                    self.state.scroll_enabled == enabled,
                    7.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_scroll_enabled(enabled, cx)))
            })
            .collect::<Vec<_>>();
        let big_number_buttons = [BigNumberStyle::International, BigNumberStyle::Chinese]
            .into_iter()
            .enumerate()
            .map(|(index, style)| {
                let label = match style {
                    BigNumberStyle::International => "K/M/B/T",
                    BigNumberStyle::Chinese => "万/亿/万亿",
                };
                tab_button(
                    ("preview-big-number-option", index),
                    label,
                    self.state.big_number_style == style,
                    7.0,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.set_big_number_style(style, cx)))
            })
            .collect::<Vec<_>>();
        let reset = action_button(
            "preview-settings-reset",
            self.both("Restore defaults", "恢复默认"),
            false,
        )
        .on_click(cx.listener(|view, _, _, cx| view.reset_settings(cx)));
        let done = tab_button(
            "preview-settings-done",
            self.both("Done", "完成"),
            true,
            7.0,
        )
        .on_click(cx.listener(|view, _, _, cx| view.close_panel(cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(section_block(
                self.both("Chart theme", "图表主题"),
                div()
                    .flex()
                    .gap(px(6.))
                    .children(theme_buttons)
                    .into_any_element(),
            ))
            .child(section_block(
                self.both("Candle style", "蜡烛形态"),
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(style_buttons)
                    .into_any_element(),
            ))
            .child(section_block(
                self.both("Price axis", "价格轴"),
                div()
                    .flex()
                    .gap(px(6.))
                    .children(price_buttons)
                    .into_any_element(),
            ))
            .child(section_block(
                self.both("Interaction", "交互"),
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(0xc3cfde))
                                    .child(self.both("Zoom gestures", "缩放手势")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .children(zoom_buttons),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(0xc3cfde))
                                    .child(self.both("Pan gestures", "平移手势")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .children(pan_buttons),
                            ),
                    )
                    .into_any_element(),
            ))
            .child(section_block(
                self.both("Market data", "盘口数据"),
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(0xc3cfde))
                                    .child(self.both("Market data panel", "动态盘口面板")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .children(market_panel_buttons),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(0xc3cfde))
                                    .child(self.both("Order book depth", "订单簿档位")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .children(market_depth_buttons),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(0xc3cfde))
                                    .child(self.both("Recent trades", "最近成交")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .children(recent_trade_buttons),
                            ),
                    )
                    .into_any_element(),
            ))
            .child(section_block(
                self.both("Big-number format (host UI)", "大数格式（宿主展示）"),
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .children(big_number_buttons),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(MUTED))
                            .child(self.both(
                                "Host-only display for volumes, recent trades and counters; chart axes and tooltips keep their existing formatting.",
                                "仅用于宿主成交量、最近成交与计数文本；不改变图表价格轴与 tooltip 的格式化。",
                            )),
                    )
                    .into_any_element(),
            ))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(MUTED))
                    .child(self.both(
                    "Zoom/pan gesture switches and market data options apply instantly without interrupting tick playback. Price axis changes or Restore defaults rebuild the chart and stop playback; Restore defaults also resets interaction and market data options.",
                    "缩放/平移手势与盘口数据选项即时生效，不打断 Tick 播放；切换价格轴或恢复默认会重建图表并停止播放，恢复默认同时重置交互与盘口选项。",
                )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(reset)
                    .child(done),
            )
            .into_any_element()
    }

    fn render_panel(&self, panel: Panel, max_width: f32, cx: &mut Context<Self>) -> AnyElement {
        let (title, width, body): (&str, f32, AnyElement) = match panel {
            Panel::Symbols => (
                self.both("Synthetic symbols", "选择合成标的"),
                420.0,
                self.render_symbols_body(cx),
            ),
            Panel::Indicators => (
                self.both("Indicators", "指标"),
                460.0,
                self.render_indicators_body(cx),
            ),
            Panel::Timezone => (
                self.both("Timezone", "时区"),
                360.0,
                self.render_timezone_body(cx),
            ),
            Panel::Settings => (
                self.both("Chart settings", "图表设置"),
                500.0,
                self.render_settings_body(cx),
            ),
        };
        // 窄屏下弹层不得超过视口，避免设置/指标面板在手机上被裁切。
        let width = width.min((max_width - 24.0).max(280.0));
        let card = self.modal_card(title, width, body, cx);
        div()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("preview-modal-backdrop")
                    .absolute()
                    .top(px(0.))
                    .left(px(0.))
                    .size_full()
                    .bg(rgb(0x05070b).opacity(0.72))
                    .on_click(cx.listener(|view, _, _, cx| view.close_panel(cx))),
            )
            .child(card)
            .occlude()
            .into_any_element()
    }
}

fn section_label(label: &'static str) -> Div {
    div()
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(0x8fa6c2))
        .child(label)
}

fn section_block(label: &'static str, content: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(7.))
        .child(section_label(label))
        .child(content)
        .into_any_element()
}

impl Render for PreviewApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.boot_hidden {
            self.hide_boot_placeholder();
        }
        self.sync_embed_bridge(window, cx);
        let viewport_width = f32::from(window.viewport_size().width);
        // 嵌入模式保持固定 1280×596 的受控尺寸；只有完整 Demo 根据真实视口切换紧凑布局。
        let compact = self.embed_mode.is_none() && viewport_width < COMPACT_LAYOUT_WIDTH;
        if !compact {
            self.narrow_market_open = false;
        }
        // 嵌入模式从第一帧起就不生成顶栏（含 Tick 状态条）；完整 Demo 保持原样。
        let header = if self.embed_mode.is_none() {
            Some(self.render_header(compact, cx))
        } else {
            None
        };
        if self.view == ViewMode::Matrix {
            let Some(matrix) = self.matrix.as_ref().cloned() else {
                return div().size_full().bg(rgb(BG)).into_any_element();
            };
            return div()
                .size_full()
                .relative()
                .flex()
                .flex_col()
                .bg(rgb(BG))
                .children(header)
                .child(div().flex_1().min_h(px(0.)).w_full().child(matrix))
                .into_any_element();
        }
        let panel = self
            .panel
            .map(|panel| self.render_panel(panel, viewport_width, cx));
        // 宽屏：盘口侧栏与图表并排；紧凑屏：默认收起，展开后覆盖在图表右侧而不挤压图表行宽。
        let market_inline = if self.state.market.enabled && !compact {
            Some(self.render_market_panel(false, cx))
        } else {
            None
        };
        let market_overlay = if compact && self.state.market.enabled && self.narrow_market_open {
            Some(self.render_market_panel(true, cx))
        } else {
            None
        };
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .children(header)
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .relative()
                    .flex()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .child(self.chart.clone()),
                    )
                    .children(market_inline)
                    .children(market_overlay.map(|panel| {
                        div()
                            .absolute()
                            .top(px(0.))
                            .right(px(0.))
                            .bottom(px(0.))
                            .w(px(MARKET_PANEL_WIDTH))
                            .occlude()
                            .child(panel)
                    })),
            )
            .children(panel)
            .children(self.notice.clone().map(|text| {
                div()
                    .absolute()
                    .bottom(px(16.))
                    .left(px(0.))
                    .right(px(0.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(6.))
                            .rounded(px(8.))
                            .bg(rgb(0x111823))
                            .border_1()
                            .border_color(rgb(0x3b65a0))
                            .text_size(px(12.))
                            .text_color(rgb(TEXT))
                            .child(text),
                    )
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_notice_is_localized_and_distinguishes_noop() {
        assert_eq!(
            history_action_notice(false, true, Locale::EnUs),
            "Undid last overlay edit"
        );
        assert_eq!(
            history_action_notice(false, false, Locale::EnUs),
            "Nothing to undo"
        );
        assert_eq!(
            history_action_notice(true, true, Locale::ZhCn),
            "已重做上一步画线编辑"
        );
        assert_eq!(
            history_action_notice(true, false, Locale::ZhCn),
            "没有可重做的操作"
        );
    }

    #[test]
    fn pane_ratios_matches_the_layout_formula() {
        assert_eq!(pane_ratios(0), (1.0, 0.0));
        assert_eq!(pane_ratios(1), (0.72, 0.28));
        assert_eq!(pane_ratios(2), (0.60, 0.20));
        assert_eq!(pane_ratios(3), (0.52, 0.16));
        assert_eq!(pane_ratios(4), (0.56, 0.11));
        assert_eq!(pane_ratios(5), (0.56, 0.088));

        let selection = IndicatorSelection::default();
        let (layout, _) = build_layout_and_indicators(&selection);
        let (main_ratio, sub_ratio) = pane_ratios(selected_sub_count(&selection));
        assert_eq!(layout.panes[0].height_ratio, main_ratio);
        assert_eq!(layout.panes.len(), 4);
        for pane in &layout.panes[1..] {
            assert_eq!(pane.height_ratio, sub_ratio);
        }
    }

    #[test]
    fn fifth_sub_pane_skips_panes_already_at_the_target_ratio() {
        // 4 → 5 个副图时主图目标仍为 0.56；只有比例发生变化的窗格会进入更新列表。
        let (main4, sub4) = pane_ratios(4);
        let (main5, sub5) = pane_ratios(5);
        assert_eq!(main4, main5);
        let mut panes = vec![
            (PaneId(0), main4),
            (PaneId(1), sub4),
            (PaneId(2), sub4),
            (PaneId(3), sub4),
            (PaneId(4), sub4),
        ];
        // 新增的第 5 个副图窗格默认高度比例 0.16。
        panes.push((PaneId(5), 0.16));
        let updates = pane_ratio_updates(&panes, 5);
        assert!(
            updates.iter().all(|(pane, _)| *pane != PaneId(0)),
            "main pane is already at target: {updates:?}"
        );
        assert_eq!(
            updates.len(),
            5,
            "four old sub panes plus the new one: {updates:?}"
        );
        for (pane, target) in updates {
            let entry = panes.iter_mut().find(|(id, _)| *id == pane).unwrap();
            entry.1 = target;
        }
        for (pane, ratio) in &panes {
            let target = if *pane == PaneId(0) { main5 } else { sub5 };
            assert_eq!(*ratio, target);
        }
    }

    #[test]
    fn indicator_key_mapping_matches_the_layout() {
        assert_eq!(IndicatorChoice::MAIN.len(), 5);
        assert_eq!(IndicatorChoice::SUB.len(), 5);
        assert!(IndicatorChoice::Channel.is_custom());
        assert!(IndicatorChoice::Channel.builtin_kind().is_none());
        assert!(IndicatorChoice::Channel.builtin_keys().is_empty());
        assert!(IndicatorChoice::StepBand.is_custom());
        assert!(IndicatorChoice::StepBand.builtin_kind().is_none());
        assert!(IndicatorChoice::StepBand.builtin_keys().is_empty());
        assert_eq!(
            IndicatorChoice::Channel.custom_definition_id(),
            Some(data::custom_indicator::CHANNEL_DEFINITION_ID)
        );
        assert_eq!(
            IndicatorChoice::StepBand.custom_definition_id(),
            Some(data::step_band::STEP_BAND_DEFINITION_ID)
        );
        assert!(IndicatorChoice::Ma.custom_definition_id().is_none());
        assert_eq!(
            IndicatorChoice::StepBand.custom_key(),
            Some(data::step_band::step_band_key())
        );

        for choice in IndicatorChoice::MAIN {
            assert!(!choice.is_sub());
        }
        for choice in IndicatorChoice::SUB {
            assert!(choice.is_sub());
            assert!(!choice.is_custom());
            assert_eq!(choice.builtin_keys().len(), 1);
            let key = &choice.builtin_keys()[0];
            assert!(choice.matches_key(key));
            assert_eq!(choice.builtin_kind(), Some(key.kind));
        }

        let ma_keys = IndicatorChoice::Ma.builtin_keys();
        assert_eq!(ma_keys.len(), 4);
        assert_eq!(
            ma_keys,
            vec![
                IndicatorKey::ma(5),
                IndicatorKey::ma(10),
                IndicatorKey::ma(30),
                IndicatorKey::ma(60),
            ]
        );
        assert!(IndicatorChoice::Ma.matches_key(&IndicatorKey::ma(7)));
        assert!(!IndicatorChoice::Ma.matches_key(&IndicatorKey::ema(20)));
        assert!(IndicatorChoice::Ema.matches_key(&IndicatorKey::ema(20)));
        assert!(IndicatorChoice::Boll.matches_key(&IndicatorKey::boll(20, 2.0)));
    }

    #[test]
    fn interaction_gestures_default_to_enabled() {
        let state = DemoState::default();
        assert!(state.zoom_enabled);
        assert!(state.scroll_enabled);
    }

    #[test]
    fn step_band_default_selection_is_enabled() {
        let selection = IndicatorSelection::default();
        assert!(selection.channel);
        assert!(selection.step_band);
    }

    #[test]
    fn next_output_style_cycles_default_accent_alternate() {
        assert_eq!(
            next_output_style(IndicatorOutputStyle::default()),
            Some(style_accent())
        );
        assert_eq!(next_output_style(style_accent()), Some(style_alternate()));
        assert_eq!(next_output_style(style_alternate()), None);
        assert!(style_accent().validate());
        assert!(style_alternate().validate());
    }

    #[test]
    fn demo_hotkeys_route_custom_actions() {
        let hotkeys = build_demo_hotkeys();
        let plain = Modifiers::default();
        let ctrl = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        assert_eq!(
            hotkeys
                .custom_action_for(HotkeyKey::Character('b'), plain)
                .map(|id| id.as_str()),
            Some(TOGGLE_BAND_STYLE_ACTION)
        );
        assert_eq!(
            hotkeys
                .custom_action_for(HotkeyKey::Character('l'), ctrl)
                .map(|id| id.as_str()),
            Some(CLEAR_UNLOCKED_ACTION)
        );
        assert!(
            hotkeys
                .custom_action_for(HotkeyKey::Character('l'), plain)
                .is_none()
        );
        assert!(CustomHotkeyBinding::new("  ", HotkeyKey::Character('b'), plain).is_err());
    }

    #[test]
    fn legacy_v1_overlays_fixture_upgrades_to_v2() {
        let series =
            data::build_demo_series(data::DEFAULT_SYMBOL_INDEX, Period::Min1).expect("demo series");
        let v1 = legacy_v1_overlays_json(&series);
        let overlays = deserialize_overlays(&v1).expect("v1 fixture must deserialize");
        assert_eq!(overlays.len(), 2);
        assert_eq!(overlays[0].style.color, OverlayColor::Palette(0));
        assert_eq!(overlays[0].style.line_style, OverlayLineStyle::Solid);
        assert!(overlays[1].locked);
        assert_eq!(overlays[1].style.color, OverlayColor::Palette(3));
        assert_eq!(overlays[1].style.line_style, OverlayLineStyle::Dashed);

        let v2 = serialize_overlays(&overlays).expect("rewrite as v2");
        assert!(v2.contains("\"version\":2"));
        assert!(!v2.contains("color_index"));
        assert!(v2.contains("\"line_style\":\"solid\""));
        let round_trip = deserialize_overlays(&v2).expect("v2 must deserialize");
        assert_eq!(round_trip, overlays);
    }

    #[test]
    fn host_big_number_formatting_matches_style() {
        assert_eq!(
            format_quantity(123_456_789.0, BigNumberStyle::International),
            "123.46M"
        );
        assert_eq!(
            format_quantity(123_456_789.0, BigNumberStyle::Chinese),
            "1.23亿"
        );
        assert_eq!(
            format_quantity(999_999.6, BigNumberStyle::International),
            "1.00M"
        );
        assert_eq!(
            format_quantity(999.0, BigNumberStyle::International),
            "999.00"
        );
        assert_eq!(
            default_big_number_style(Locale::EnUs),
            BigNumberStyle::International
        );
        assert_eq!(
            default_big_number_style(Locale::ZhCn),
            BigNumberStyle::Chinese
        );
    }

    #[test]
    fn indicator_snapshot_export_json_shape() {
        use klinegp::{IndicatorDefId, IndicatorOutputSnapshot, IndicatorSnapshotSpec};
        let builtin = IndicatorSnapshot {
            spec: IndicatorSnapshotSpec::Builtin {
                kind: IndicatorKind::Ma,
                params: vec![5.0, 10.0],
            },
            pane: PaneId(0),
            y_axis_id: None,
            outputs: vec![IndicatorOutputSnapshot::default()],
        };
        let custom = IndicatorSnapshot {
            spec: IndicatorSnapshotSpec::Custom {
                definition: IndicatorDefId::new("demo.high-low-channel"),
                params: vec![20.0],
            },
            pane: PaneId(0),
            y_axis_id: None,
            outputs: vec![
                IndicatorOutputSnapshot {
                    visible: true,
                    style: Some(style_accent()),
                },
                IndicatorOutputSnapshot {
                    visible: false,
                    style: None,
                },
            ],
        };
        let json = snapshots_json(&[builtin, custom]).expect("snapshots must serialize");
        assert!(json.contains("\"type\": \"builtin\""));
        assert!(json.contains("\"kind\": \"ma\""));
        assert!(json.contains("\"type\": \"custom\""));
        assert!(json.contains("\"definition\": \"demo.high-low-channel\""));
        let value: serde_json::Value = serde_json::from_str(&json).expect("valid json");
        let outputs = value[0]["outputs"].as_array().expect("outputs array");
        assert!(outputs[0].get("style").is_none());
        assert_eq!(outputs[0]["visible"], serde_json::json!(true));
        let custom_outputs = value[1]["outputs"].as_array().expect("outputs array");
        assert!(custom_outputs[0].get("style").is_some());
        assert_eq!(custom_outputs[1]["visible"], serde_json::json!(false));
    }
}
