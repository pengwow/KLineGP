//! Application state and actions for the native KLineGP desktop demo.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::{Theme as KitTheme, ThemeMode};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled,
    Task, Window, div, px,
};
use klinegp::{
    BigNumberStyle, ChartConfig, ChartEvent, ChartStyle, ChartTimeZone, Color, CustomHotkeyBinding,
    DataPoint, DisplayOptions, HotkeyBindings, HotkeyKey, IndicatorCatalog, IndicatorId,
    IndicatorOutputStyle, IndicatorSpec, KLineChartView, Locale, Modifiers, OverlayColor,
    OverlayFilter, OverlayKind, OverlayLineStyle, OverlayRemoval, OverlayStyle, PaneId, PaneInsert,
    Period, PriceScaleMode, Series, SvgExportOptions, SymbolMeta, Theme as ChartTheme, TickOutcome,
    TimeZoneOffset, deserialize_overlays, serialize_overlays,
};
use klinegp_preview_data as data;

use crate::format::{default_big_number_style, localized, svg_filename};
use crate::indicators::{
    IndicatorChoice, IndicatorSelection, build_layout_and_indicators, pane_ratio_updates,
    selected_sub_count,
};
use crate::matrix::{MatrixConfig, MatrixView};
use crate::playback::{PlaybackSpeed, PlaybackState};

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
/// 未设置 `KLINE_OVERLAY_PATH` 时画线持久化演示使用的默认文件名。
const OVERLAY_DEMO_FILE: &str = "klinegp-overlays-demo.json";
/// 未设置 `KLINE_SNAPSHOT_EXPORT_PATH` 时指标快照导出演示使用的默认文件名。
const SNAPSHOT_DEMO_FILE: &str = "klinegp-indicator-snapshots-demo.json";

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
    /// 宿主大数显示风格（仅宿主文本；不影响图表轴/图例格式化）。默认跟随界面语言。
    pub(crate) big_number_style: BigNumberStyle,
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
            big_number_style: BigNumberStyle::Chinese,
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
        config.time_zone = ChartTimeZone::fixed(self.timezone());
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
    /// 0.4 共享只读指标目录：工作台每次建图/重建都挂载同一 `Arc`，矩阵不接入。
    catalog: Arc<IndicatorCatalog>,
    /// 自定义热键回调只入队动作 id，由 `hotkey_task` 定时消费并更新 View。
    pending_hotkeys: Arc<Mutex<Vec<String>>>,
    hotkey_task: Option<Task<()>>,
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

/// 工作台创建统一的图表工厂：挂载共享目录、按选择创建自定义指标、配置自定义热键与事件订阅，
/// 并预置 0.4 演示画线。矩阵格子不走此入口，保持其固定负载不变。
fn new_workbench_chart(
    series: Series,
    config: ChartConfig,
    theme: ChartTheme,
    selection: &IndicatorSelection,
    catalog: &Arc<IndicatorCatalog>,
    pending_hotkeys: &Arc<Mutex<Vec<String>>>,
    cx: &mut Context<DesktopApp>,
) -> Entity<KLineChartView> {
    let chart = cx.new(|cx| KLineChartView::new(series, config, theme, cx));
    chart.update(cx, |view, cx| {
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
        // 事件回调是 Fn(&ChartEvent) 且不得重入修改 View：只把动作 id 入队，由宿主定时任务消费。
        let queue = Arc::clone(pending_hotkeys);
        view.subscribe_chart_events(move |event| {
            if let ChartEvent::CustomHotkey { id } = event {
                let mut pending = queue
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                pending.push(id.to_string());
            }
        });
        seed_demo_overlays(view, cx);
    });
    chart
}

impl DesktopApp {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let state = DemoState::default();
        let series = data::build_demo_series(state.symbol_index, state.period)
            .expect("the deterministic demo series should always be valid");
        let config = state.chart_config();
        let catalog = data::build_demo_catalog();
        let pending_hotkeys = Arc::new(Mutex::new(Vec::new()));
        let chart = new_workbench_chart(
            series,
            config,
            state.chart_theme(),
            &state.indicators,
            &catalog,
            &pending_hotkeys,
            cx,
        );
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
            catalog,
            pending_hotkeys,
            hotkey_task: None,
        };
        app.refresh_watch_quotes();
        app.sync_symbol_meta(cx);
        app.spawn_hotkey_loop(cx);
        app
    }

    /// 周期 50 ms 消费自定义热键动作队列；回调本身只入队，这里在安全时机修改 View。
    fn spawn_hotkey_loop(&mut self, cx: &mut Context<Self>) {
        let pending = Arc::clone(&self.pending_hotkeys);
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
                if actions.is_empty() {
                    continue;
                }
                let alive = weak
                    .update(cx, |app, cx| {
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
                NoticeKind::Error,
                format!("Unhandled custom hotkey: {other}"),
                cx,
            ),
        }
    }

    /// 循环 STEPBAND 指定输出的样式覆盖：默认 → 强调 → 粗线 → 默认（清除覆盖）。
    pub(crate) fn cycle_step_band_style(&mut self, output: usize, cx: &mut Context<Self>) {
        let Some(id) = find_custom_indicator(
            self.chart.read(cx),
            data::step_band::STEP_BAND_DEFINITION_ID,
        ) else {
            self.set_notice(
                NoticeKind::Error,
                self.both("Enable STEPBAND first", "请先勾选 STEPBAND"),
                cx,
            );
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
            NoticeKind::Success,
            format!(
                "STEPBAND {label} style changed={changed} color={:?} width={:?}",
                readback.color, readback.line_width
            ),
            cx,
        );
    }

    /// 批量删除未锁定画线（`OverlayFilter { locked: Some(false) }`），锁定画线保留并计入 `skipped_locked`。
    pub(crate) fn clear_unlocked_overlays(&mut self, cx: &mut Context<Self>) {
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
        self.set_notice(NoticeKind::Success, text, cx);
    }

    /// 用 0.4 宿主 API 给当前选中的未锁定画线应用固定 hex 颜色。
    pub(crate) fn apply_demo_hex_color(&mut self, cx: &mut Context<Self>) {
        let result = self.chart.update(cx, |chart, cx| {
            chart.set_selected_overlay_hex_color(DEMO_HEX_PRESET, cx)
        });
        match result {
            Ok(true) => self.set_notice(
                NoticeKind::Success,
                format!(
                    "{} {DEMO_HEX_PRESET}",
                    self.both("Overlay color applied:", "已应用画线颜色：")
                ),
                cx,
            ),
            Ok(false) => self.set_notice(
                NoticeKind::Error,
                self.both(
                    "Select an unlocked overlay first",
                    "请先选中一条未锁定的画线",
                ),
                cx,
            ),
            Err(error) => self.set_notice(
                NoticeKind::Error,
                format!(
                    "{}: {error}",
                    self.both("Invalid hex color", "Hex 颜色格式错误")
                ),
                cx,
            ),
        }
    }

    /// 画线持久化演示路径：`KLINE_OVERLAY_PATH` 覆盖，否则写到当前目录的演示文件。
    fn overlay_demo_path() -> PathBuf {
        std::env::var_os("KLINE_OVERLAY_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::current_dir()
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join(OVERLAY_DEMO_FILE)
            })
    }

    /// 用 `overlay_store` v2 写出当前画线（`version: 2`、`color`、snake_case 线型）。
    pub(crate) fn save_overlays(&mut self, cx: &mut Context<Self>) {
        let overlays = self.chart.read(cx).overlays().to_vec();
        let count = overlays.len();
        let json = match serialize_overlays(&overlays) {
            Ok(json) => json,
            Err(error) => {
                self.set_notice(
                    NoticeKind::Error,
                    format!(
                        "{}: {error}",
                        self.both("Overlay save failed", "保存画线失败")
                    ),
                    cx,
                );
                return;
            }
        };
        let path = Self::overlay_demo_path();
        match std::fs::write(&path, json) {
            Ok(()) => self.set_notice(
                NoticeKind::Success,
                format!(
                    "{} {} ({} {}, v2)",
                    self.both("Overlays saved:", "画线已保存："),
                    path.display(),
                    count,
                    self.both("items", "条")
                ),
                cx,
            ),
            Err(error) => self.set_notice(
                NoticeKind::Error,
                format!(
                    "{}: {error}",
                    self.both("Overlay save failed", "保存画线失败")
                ),
                cx,
            ),
        }
    }

    /// 从演示路径读取 JSON 并替换当前画线（兼容 v1，自动升级到内存中的 v2 样式）。
    pub(crate) fn load_overlays(&mut self, cx: &mut Context<Self>) {
        let path = Self::overlay_demo_path();
        match std::fs::read_to_string(&path) {
            Ok(text) => self.apply_overlays_json(&text, cx),
            Err(error) => self.set_notice(
                NoticeKind::Error,
                format!(
                    "{}: {error}",
                    self.both("Overlay load failed", "加载画线失败")
                ),
                cx,
            ),
        }
    }

    /// 加载内置 0.3（v1）示例画线：`color_index` 映射为 `Palette`，再次保存写出 v2。
    pub(crate) fn load_legacy_v1_overlays(&mut self, cx: &mut Context<Self>) {
        let json = legacy_v1_overlays_json(self.chart.read(cx).series());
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
                        NoticeKind::Success,
                        format!(
                            "{} {} {}",
                            self.both("Overlays loaded:", "已加载画线："),
                            count,
                            self.both("items", "条")
                        ),
                        cx,
                    ),
                    Err(error) => self.set_notice(
                        NoticeKind::Error,
                        format!(
                            "{}: {error}",
                            self.both("Overlay apply failed", "应用画线失败")
                        ),
                        cx,
                    ),
                }
            }
            Err(error) => self.set_notice(
                NoticeKind::Error,
                format!(
                    "{}: {error}",
                    self.both("Overlay load failed", "加载画线失败")
                ),
                cx,
            ),
        }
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
        let previous_default = default_big_number_style(self.state.locale);
        if self.state.big_number_style == previous_default {
            self.state.big_number_style = default_big_number_style(locale);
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
        let speed = self.playback.speed;
        let mut playback = PlaybackState::new(self.state.symbol_index, self.state.period, &series);
        playback.speed = speed;
        let chart = new_workbench_chart(
            series,
            config,
            theme,
            &self.state.indicators,
            &self.catalog,
            &self.pending_hotkeys,
            cx,
        );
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
        let time_zone = ChartTimeZone::fixed(self.state.timezone());
        self.chart.update(cx, |chart, cx| {
            let _ = chart.set_time_zone(time_zone, cx);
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

    pub(crate) fn set_big_number_style(&mut self, style: BigNumberStyle, cx: &mut Context<Self>) {
        if self.state.big_number_style == style {
            return;
        }
        self.state.big_number_style = style;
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
        self.state.big_number_style = default_big_number_style(Locale::ZhCn);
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
        SharedString::from(
            self.playback
                .status_text(self.state.locale, self.state.big_number_style),
        )
    }

    /// 指标快照导出演示路径：`KLINE_SNAPSHOT_EXPORT_PATH` 覆盖，否则写到当前目录的演示文件。
    fn snapshot_demo_path() -> PathBuf {
        std::env::var_os("KLINE_SNAPSHOT_EXPORT_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::current_dir()
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join(SNAPSHOT_DEMO_FILE)
            })
    }

    /// 导出当前指标实例配置快照（只读捕获，不恢复、不改状态，`workspace_store` 在 0.5）。
    pub(crate) fn export_indicator_snapshots(&mut self, cx: &mut Context<Self>) {
        let snapshots = self.chart.read(cx).indicator_snapshots();
        let count = snapshots.len();
        let json = match serde_json::to_string_pretty(&snapshots) {
            Ok(json) => json,
            Err(error) => {
                self.set_notice(
                    NoticeKind::Error,
                    format!(
                        "{}: {error}",
                        self.both("Snapshot export failed", "指标快照导出失败")
                    ),
                    cx,
                );
                return;
            }
        };
        let path = Self::snapshot_demo_path();
        match std::fs::write(&path, json) {
            Ok(()) => self.set_notice(
                NoticeKind::Success,
                format!(
                    "{} {} ({} {})",
                    self.both("Snapshots exported:", "指标快照已导出："),
                    path.display(),
                    count,
                    self.both("indicators", "个指标")
                ),
                cx,
            ),
            Err(error) => self.set_notice(
                NoticeKind::Error,
                format!(
                    "{}: {error}",
                    self.both("Snapshot export failed", "指标快照导出失败")
                ),
                cx,
            ),
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use klinegp::{
        IndicatorDefId, IndicatorKind, IndicatorOutputSnapshot, IndicatorSnapshot,
        IndicatorSnapshotSpec, OverlayLineStyle,
    };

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
        // 未按 Ctrl 的 l 不是自定义动作，交回内置导航/画布处理。
        assert!(
            hotkeys
                .custom_action_for(HotkeyKey::Character('l'), plain)
                .is_none()
        );
        assert!(CustomHotkeyBinding::new("  ", HotkeyKey::Character('b'), plain).is_err());
        assert!(
            CustomHotkeyBinding::new("a".repeat(129), HotkeyKey::Character('b'), plain).is_err()
        );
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
        assert!(!overlays[0].locked);
        assert!(overlays[1].locked);
        assert_eq!(overlays[1].style.color, OverlayColor::Palette(3));
        assert_eq!(overlays[1].style.line_style, OverlayLineStyle::Dashed);

        let v2 = serialize_overlays(&overlays).expect("rewrite as v2");
        assert!(v2.contains("\"version\":2"));
        assert!(!v2.contains("color_index"));
        assert!(v2.contains("\"line_style\":\"solid\""));
        assert!(v2.contains("\"line_style\":\"dashed\""));
        let round_trip = deserialize_overlays(&v2).expect("v2 must deserialize");
        assert_eq!(round_trip, overlays);
    }

    #[test]
    fn indicator_snapshot_export_json_shape() {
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
        let json =
            serde_json::to_string_pretty(&vec![builtin, custom]).expect("snapshots must serialize");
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
