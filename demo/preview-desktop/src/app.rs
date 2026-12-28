//! Application state and actions for the native KLineGP desktop demo.

use std::path::{Path, PathBuf};

use gpui_kit::component::{Theme as KitTheme, ThemeMode};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled,
    Task, Window, div, px,
};
use klinegp::{
    ChartConfig, ChartStyle, DisplayOptions, IndicatorId, KLineChartView, Locale, PaneId,
    PaneInsert, Period, PriceScaleMode, Series, SvgExportOptions, SymbolMeta, Theme as ChartTheme,
    TickOutcome, TimeZoneOffset,
};
use klinegp_preview_data as data;

use crate::format::{localized, svg_filename};
use crate::indicators::{
    IndicatorChoice, IndicatorSelection, build_layout_and_indicators, pane_ratio_updates,
    selected_sub_count,
};
use crate::matrix::{MatrixConfig, MatrixView};
use crate::playback::{PlaybackSpeed, PlaybackState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Screen {
    Workbench,
    Matrix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Panel {
    Indicators,
    Settings,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MarketDataSettings {
    pub(crate) enabled: bool,
    pub(crate) depth: usize,
    pub(crate) recent_trades: bool,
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

#[derive(Clone, Debug)]
pub(crate) struct DemoState {
    pub(crate) locale: Locale,
    pub(crate) symbol_index: usize,
    pub(crate) period: Period,
    pub(crate) light_theme: bool,
    pub(crate) chart_style: ChartStyle,
    pub(crate) price_scale_mode: PriceScaleMode,
    pub(crate) timezone_minutes: i32,
    pub(crate) zoom_enabled: bool,
    pub(crate) scroll_enabled: bool,
    pub(crate) indicators: IndicatorSelection,
    pub(crate) market: MarketDataSettings,
}

impl Default for DemoState {
    fn default() -> Self {
        Self {
            locale: Locale::ZhCn,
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
        }
    }
}

impl DemoState {
    pub(crate) fn chart_theme(&self) -> ChartTheme {
        if self.light_theme {
            ChartTheme::light()
        } else {
            ChartTheme::dark()
        }
    }

    pub(crate) fn timezone(&self) -> TimeZoneOffset {
        TimeZoneOffset::new(self.timezone_minutes).unwrap_or(TimeZoneOffset::UTC)
    }

    pub(crate) fn display_options(&self) -> DisplayOptions {
        let mut display = DisplayOptions::default();
        display.timezone = self.timezone();
        display.show_timezone_suffix = true;
        display
    }

    pub(crate) fn chart_config(&self) -> ChartConfig {
        let (layout, indicators) = build_layout_and_indicators(&self.indicators);
        let mut config = ChartConfig::default();
        config.locale = self.locale;
        config.chart_style = self.chart_style;
        config.price_scale_mode = self.price_scale_mode;
        config.layout = layout;
        config.indicators = indicators;
        config.display = self.display_options();
        config.diagnostics = false;
        config.overlay_toolbar = true;
        config.overlay_toolbar_groups = true;
        config.overlay_style_editor = true;
        config.theme_toggle = false;
        config.show_last_price_line = true;
        config.zoom_enabled = self.zoom_enabled;
        config.scroll_enabled = self.scroll_enabled;
        config
    }
}

fn demo_symbol_meta(display_name: &str) -> SymbolMeta {
    SymbolMeta {
        price_precision: Some(2),
        volume_precision: Some(0),
        display_name: Some(display_name.into()),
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
            if let Err(error) = chart.create_registered_indicator(
                PaneId(0),
                data::custom_indicator::channel_key(),
                cx,
            ) {
                return Err(error.to_string());
            }
        } else {
            let id = chart
                .indicators()
                .entries()
                .iter()
                .find(|entry| entry.builtin_key().is_none() && entry.pane() == PaneId(0))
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

#[derive(Clone, Copy, Debug)]
pub(crate) struct WatchQuote {
    pub(crate) last_price: f64,
    pub(crate) previous_close: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoticeKind {
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub(crate) struct Notice {
    pub(crate) text: SharedString,
    pub(crate) kind: NoticeKind,
}

pub(crate) struct DesktopApp {
    pub(crate) chart: Entity<KLineChartView>,
    pub(crate) screen: Screen,
    pub(crate) matrix: Option<Entity<MatrixView>>,
    pub(crate) state: DemoState,
    pub(crate) panel: Option<Panel>,
    pub(crate) playback: PlaybackState,
    pub(crate) playback_task: Option<Task<()>>,
    pub(crate) export_task: Option<Task<()>>,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) watch_quotes: Vec<WatchQuote>,
    pub(crate) notice: Option<Notice>,
}

/// 工作台创建统一的图表工厂：先构建内置绑定，再按选项向这个 View 注册并创建
/// 编译期 Rust 自定义 CHANNEL 实例。矩阵格子不走此入口，保持其固定负载不变。
fn new_workbench_chart(
    series: Series,
    config: ChartConfig,
    theme: ChartTheme,
    show_channel: bool,
    cx: &mut Context<DesktopApp>,
) -> Entity<KLineChartView> {
    let chart = cx.new(|cx| KLineChartView::new(series, config, theme, cx));
    chart.update(cx, |view, cx| {
        // 始终注册定义，运行时勾选 CHANNEL 才能创建实例；只有初始已选中时才创建。
        view.register_indicator(data::custom_indicator::channel_definition())
            .expect("bundled demo custom indicator definition must be valid");
        if show_channel {
            view.create_registered_indicator(PaneId(0), data::custom_indicator::channel_key(), cx)
                .expect("bundled demo custom indicator must build");
        }
    });
    chart
}

impl DesktopApp {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let state = DemoState::default();
        let series = data::build_demo_series(state.symbol_index, state.period)
            .expect("the deterministic demo series should always be valid");
        let config = state.chart_config();
        let show_channel = state.indicators.channel;
        let chart = new_workbench_chart(series, config, state.chart_theme(), show_channel, cx);
        let playback = {
            let series = chart.read(cx).series();
            let mut playback = PlaybackState::new(state.symbol_index, state.period, series);
            playback.speed = PlaybackSpeed::One;
            playback
        };
        let mut screen = Screen::Workbench;
        let mut matrix = None;
        if let Some(spec) = std::env::var("KLINE_MATRIX_BENCH")
            .ok()
            .filter(|spec| !spec.trim().is_empty())
        {
            match MatrixConfig::parse_spec(&spec) {
                Some(config) => {
                    let out = std::env::var_os("KLINE_MATRIX_BENCH_OUT")
                        .map(PathBuf::from)
                        .unwrap_or_else(|| PathBuf::from("klinegp-matrix-bench.json"));
                    let light = state.light_theme;
                    matrix = Some(cx.new(|cx| MatrixView::new_bench(config, light, out, cx)));
                    screen = Screen::Matrix;
                }
                None => eprintln!("[matrix-bench] invalid KLINE_MATRIX_BENCH spec: {spec}"),
            }
        }
        let mut app = Self {
            chart,
            screen,
            matrix,
            state,
            panel: None,
            playback,
            playback_task: None,
            export_task: None,
            sidebar_collapsed: false,
            watch_quotes: Vec::new(),
            notice: None,
        };
        app.refresh_watch_quotes();
        app.sync_symbol_meta(cx);
        app
    }

    /// 标的级展示精度与当前语言的显示名；`set_data` 会清空它，所以数据 / 语言 /
    /// 建图后都要重新写回。
    fn sync_symbol_meta(&mut self, cx: &mut Context<Self>) {
        let meta = demo_symbol_meta(self.symbol_description());
        self.chart.update(cx, |chart, cx| {
            let _ = chart.set_symbol_meta(Some(meta), cx);
        });
    }

    pub(crate) fn show_workbench(&mut self, cx: &mut Context<Self>) {
        self.panel = None;
        self.screen = Screen::Workbench;
        cx.notify();
    }

    /// Switch to the performance matrix. A running single-chart playback is
    /// paused so the two views never share the CPU with independent clocks.
    pub(crate) fn show_matrix(&mut self, cx: &mut Context<Self>) {
        self.panel = None;
        if self.playback.playing {
            self.playback.playing = false;
            self.playback_task = None;
        }
        if self.matrix.is_none() {
            let light = self.state.light_theme;
            self.matrix = Some(cx.new(|cx| MatrixView::new(light, cx)));
        }
        self.screen = Screen::Matrix;
        cx.notify();
    }

    pub(crate) fn both(&self, en: &'static str, zh: &'static str) -> &'static str {
        localized(self.state.locale, en, zh)
    }

    pub(crate) fn symbol_code(&self) -> &'static str {
        data::SYMBOLS
            .get(self.state.symbol_index)
            .map(|symbol| symbol.code)
            .unwrap_or("KLINE-DEMO")
    }

    pub(crate) fn symbol_description(&self) -> &'static str {
        let symbol = &data::SYMBOLS[self.state.symbol_index.min(data::SYMBOLS.len() - 1)];
        if self.state.locale == Locale::EnUs {
            symbol.description_en
        } else {
            symbol.description_zh
        }
    }

    pub(crate) fn refresh_watch_quotes(&mut self) {
        self.watch_quotes = (0..data::SYMBOLS.len())
            .map(|index| {
                let series = data::build_demo_series(index, self.state.period).ok();
                let closed = series.as_ref().map(Series::closed).unwrap_or(&[]);
                let last_price = closed.last().map(|bar| bar.close).unwrap_or(0.0);
                let previous_close = if closed.len() >= 2 {
                    closed[closed.len() - 2].close
                } else {
                    last_price
                };
                WatchQuote {
                    last_price,
                    previous_close,
                }
            })
            .collect();
    }

    pub(crate) fn live_price(&self, index: usize) -> f64 {
        if index == self.state.symbol_index {
            self.playback.display_price()
        } else {
            self.watch_quotes
                .get(index)
                .map(|quote| quote.last_price)
                .unwrap_or(0.0)
        }
    }

    pub(crate) fn watch_change_percent(&self, index: usize) -> f64 {
        let previous = self
            .watch_quotes
            .get(index)
            .map(|quote| quote.previous_close)
            .unwrap_or(0.0);
        if previous > 0.0 {
            (self.live_price(index) - previous) / previous * 100.0
        } else {
            0.0
        }
    }

    pub(crate) fn set_notice(
        &mut self,
        kind: NoticeKind,
        text: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.notice = Some(Notice {
            text: text.into(),
            kind,
        });
        cx.notify();
    }

    pub(crate) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        cx.notify();
    }

    pub(crate) fn toggle_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        self.panel = if self.panel == Some(panel) {
            None
        } else {
            Some(panel)
        };
        cx.notify();
    }

    pub(crate) fn close_panel(&mut self, cx: &mut Context<Self>) {
        if self.panel.is_some() {
            self.panel = None;
            cx.notify();
        }
    }

    pub(crate) fn set_locale(&mut self, locale: Locale, cx: &mut Context<Self>) {
        if self.state.locale == locale {
            return;
        }
        self.state.locale = locale;
        self.chart.update(cx, |chart, cx| {
            let _ = chart.set_locale(locale, cx);
        });
        self.sync_symbol_meta(cx);
        self.notice = None;
        cx.notify();
    }

    pub(crate) fn reload_data(&mut self, cx: &mut Context<Self>) {
        match data::build_demo_series(self.state.symbol_index, self.state.period) {
            Ok(series) => {
                let speed = self.playback.speed;
                self.playback_task = None;
                let mut playback =
                    PlaybackState::new(self.state.symbol_index, self.state.period, &series);
                playback.speed = speed;
                self.playback = playback;
                self.chart
                    .update(cx, |chart, cx| chart.set_data(series, cx));
                self.sync_symbol_meta(cx);
                self.refresh_watch_quotes();
                self.notice = None;
                cx.notify();
            }
            Err(error) => {
                self.set_notice(
                    NoticeKind::Error,
                    format!(
                        "{}: {error}",
                        self.both("Failed to build data", "生成行情失败")
                    ),
                    cx,
                );
            }
        }
    }

    pub(crate) fn select_period(&mut self, period: Period, cx: &mut Context<Self>) {
        if self.state.period == period {
            return;
        }
        self.state.period = period;
        self.reload_data(cx);
    }

    pub(crate) fn select_symbol(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= data::SYMBOLS.len() {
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

    pub(crate) fn apply_kit_theme(cx: &mut Context<Self>, light: bool) {
        KitTheme::change(
            if light {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            },
            None,
            cx,
        );
    }

    pub(crate) fn rebuild_chart(&mut self, cx: &mut Context<Self>) {
        let series = match data::build_demo_series(self.state.symbol_index, self.state.period) {
            Ok(series) => series,
            Err(error) => {
                self.set_notice(
                    NoticeKind::Error,
                    format!(
                        "{}: {error}",
                        self.both("Failed to rebuild chart", "重建图表失败")
                    ),
                    cx,
                );
                return;
            }
        };
        let config = self.state.chart_config();
        let theme = self.state.chart_theme();
        let show_channel = self.state.indicators.channel;
        let speed = self.playback.speed;
        let mut playback = PlaybackState::new(self.state.symbol_index, self.state.period, &series);
        playback.speed = speed;
        let chart = new_workbench_chart(series, config, theme, show_channel, cx);
        self.playback_task = None;
        self.playback = playback;
        self.chart = chart;
        self.sync_symbol_meta(cx);
        Self::apply_kit_theme(cx, self.state.light_theme);
        self.refresh_watch_quotes();
        self.notice = None;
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

    pub(crate) fn toggle_playback(&mut self, cx: &mut Context<Self>) {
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
        self.notice = None;
        self.spawn_playback_loop(cx);
        cx.notify();
    }

    pub(crate) fn set_playback_speed(&mut self, speed: PlaybackSpeed, cx: &mut Context<Self>) {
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

    pub(crate) fn push_playback_tick(&mut self, cx: &mut Context<Self>) {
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
                self.playback.playing = false;
                self.set_notice(
                    NoticeKind::Error,
                    format!(
                        "{}: {reason:?}",
                        self.both("Tick playback stopped", "Tick 回放已停止")
                    ),
                    cx,
                );
                return;
            }
            Ok(outcome) => {
                let symbol_index = self.state.symbol_index;
                let previous = self.playback.display_price();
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
                if let Some(quote) = self.watch_quotes.get_mut(symbol_index) {
                    quote.last_price = tick.price;
                }
            }
            Err(error) => {
                self.playback.playing = false;
                self.set_notice(
                    NoticeKind::Error,
                    format!(
                        "{}: {error}",
                        self.both("Tick playback failed", "Tick 回放失败")
                    ),
                    cx,
                );
                return;
            }
        }
        cx.notify();
    }

    pub(crate) fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.set_theme(!self.state.light_theme, cx);
    }

    pub(crate) fn set_theme(&mut self, light: bool, cx: &mut Context<Self>) {
        if self.state.light_theme == light {
            return;
        }
        self.state.light_theme = light;
        let chart_theme = self.state.chart_theme();
        self.chart
            .update(cx, |chart, cx| chart.set_theme(chart_theme, cx));
        if let Some(matrix) = self.matrix.clone() {
            matrix.update(cx, |matrix, cx| matrix.set_theme(light, cx));
        }
        Self::apply_kit_theme(cx, light);
        cx.notify();
    }

    pub(crate) fn set_style(&mut self, style: ChartStyle, cx: &mut Context<Self>) {
        if self.state.chart_style == style {
            return;
        }
        self.state.chart_style = style;
        self.chart.update(cx, |chart, cx| {
            let _ = chart.set_chart_style(style, cx);
        });
        cx.notify();
    }

    pub(crate) fn set_price_mode(&mut self, mode: PriceScaleMode, cx: &mut Context<Self>) {
        if self.state.price_scale_mode == mode {
            return;
        }
        self.state.price_scale_mode = mode;
        self.rebuild_chart(cx);
    }

    pub(crate) fn set_timezone(&mut self, minutes: i32, cx: &mut Context<Self>) {
        if TimeZoneOffset::new(minutes).is_none() || self.state.timezone_minutes == minutes {
            return;
        }
        self.state.timezone_minutes = minutes;
        let options = self.state.display_options();
        self.chart.update(cx, |chart, cx| {
            let _ = chart.set_display_options(options, cx);
        });
        cx.notify();
    }

    pub(crate) fn set_zoom_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.state.zoom_enabled == enabled {
            return;
        }
        self.state.zoom_enabled = enabled;
        self.chart.update(cx, |chart, _cx| {
            let _ = chart.set_zoom_enabled(enabled);
        });
        cx.notify();
    }

    pub(crate) fn set_scroll_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.state.scroll_enabled == enabled {
            return;
        }
        self.state.scroll_enabled = enabled;
        self.chart.update(cx, |chart, _cx| {
            let _ = chart.set_scroll_enabled(enabled);
        });
        cx.notify();
    }

    pub(crate) fn set_market_panel_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.state.market.enabled == enabled {
            return;
        }
        self.state.market.enabled = enabled;
        cx.notify();
    }

    pub(crate) fn set_market_depth(&mut self, depth: usize, cx: &mut Context<Self>) {
        if !data::ORDER_BOOK_DEPTH_OPTIONS.contains(&depth) || self.state.market.depth == depth {
            return;
        }
        self.state.market.depth = depth;
        cx.notify();
    }

    pub(crate) fn set_market_recent_trades(&mut self, recent_trades: bool, cx: &mut Context<Self>) {
        if self.state.market.recent_trades == recent_trades {
            return;
        }
        self.state.market.recent_trades = recent_trades;
        cx.notify();
    }

    pub(crate) fn reset_settings(&mut self, cx: &mut Context<Self>) {
        self.state.light_theme = false;
        self.state.chart_style = ChartStyle::CandleSolid;
        self.state.price_scale_mode = PriceScaleMode::Linear;
        self.state.timezone_minutes = 0;
        self.state.zoom_enabled = true;
        self.state.scroll_enabled = true;
        self.state.market = MarketDataSettings::default();
        self.state.locale = Locale::ZhCn;
        self.rebuild_chart(cx);
    }

    pub(crate) fn set_indicator(
        &mut self,
        choice: IndicatorChoice,
        checked: bool,
        cx: &mut Context<Self>,
    ) {
        if choice.checked(&self.state.indicators) == checked {
            return;
        }
        let mut next = self.state.indicators;
        choice.set(&mut next, checked);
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
                self.set_notice(
                    NoticeKind::Error,
                    format!(
                        "{}: {error}",
                        self.both(
                            "Indicator update failed; chart rebuilt",
                            "指标更新失败，已重建图表"
                        )
                    ),
                    cx,
                );
            }
        }
    }

    pub(crate) fn export_svg(&mut self, cx: &mut Context<Self>) {
        let svg = match self.chart.read(cx).export_svg(&SvgExportOptions::default()) {
            Ok(svg) => svg,
            Err(error) => {
                self.set_notice(
                    NoticeKind::Error,
                    format!(
                        "{}: {error}",
                        self.both("SVG export failed", "SVG 导出失败")
                    ),
                    cx,
                );
                return;
            }
        };
        let filename = svg_filename(self.symbol_code(), data::period_label(self.state.period));
        if let Some(path) = std::env::var_os("KLINE_DESKTOP_EXPORT_PATH") {
            self.write_svg_to(Path::new(&path), &svg, cx);
            return;
        }
        let directory = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let receiver = cx.prompt_for_new_path(&directory, Some(&filename));
        let task = cx.spawn(async move |weak, cx| {
            let result = receiver.await;
            match result {
                Ok(Ok(Some(path))) => {
                    let _ = weak.update(cx, |app, cx| {
                        app.write_svg_to(&path, &svg, cx);
                    });
                }
                Ok(Ok(None)) => {
                    // The user dismissed the native save panel.
                }
                Ok(Err(error)) => {
                    let _ = weak.update(cx, |app, cx| {
                        app.set_notice(
                            NoticeKind::Error,
                            format!(
                                "{}: {error}",
                                app.both("Could not open save dialog", "无法打开保存对话框")
                            ),
                            cx,
                        );
                    });
                }
                Err(_) => {
                    let _ = weak.update(cx, |app, cx| {
                        app.set_notice(
                            NoticeKind::Error,
                            app.both("Save dialog was interrupted", "保存对话框已中断"),
                            cx,
                        );
                    });
                }
            }
        });
        self.export_task = Some(task);
    }

    fn write_svg_to(&mut self, path: &Path, svg: &str, cx: &mut Context<Self>) {
        match std::fs::write(path, svg) {
            Ok(()) => self.set_notice(
                NoticeKind::Success,
                format!(
                    "{} {}",
                    self.both("SVG exported:", "SVG 已导出："),
                    path.file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string())
                ),
                cx,
            ),
            Err(error) => self.set_notice(
                NoticeKind::Error,
                format!(
                    "{}: {error}",
                    self.both("SVG export failed", "SVG 导出失败")
                ),
                cx,
            ),
        }
    }

    pub(crate) fn status_line(&self) -> SharedString {
        SharedString::from(self.playback.status_text(self.state.locale))
    }
}

impl Render for DesktopApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.screen {
            Screen::Workbench => self.render_shell(cx),
            Screen::Matrix => match self.matrix.clone() {
                Some(matrix) => div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .child(matrix)
                    .into_any_element(),
                None => div().into_any_element(),
            },
        };
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .child(self.render_title_bar(cx))
            .child(content)
            .children(self.render_panel(cx))
    }
}
