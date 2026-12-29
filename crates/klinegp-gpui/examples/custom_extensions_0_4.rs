//! KLineGP 0.4 M1 扩展与样式综合示例：共享指标目录、Step/Band 绘制、逐输出样式、自定义热键与 Overlay 批量过滤。
//!
//! 运行：`cargo run -p klinegp-gpui --example custom_extensions_0_4`（关闭窗口或按 Cmd+Q 退出）。
//!
//! 窗口左右并排挂两个 `KLineChartView`，共享同一个 `Arc<IndicatorCatalog>`：
//! - 左侧 View：把 `demo.step-band` 放在主图 `PaneId(0)`（上轨 10 周期阶梯线 + 布林带状填充），覆盖输出 0 样式；
//! - 右侧 View：通过同一目录用 `create_registered_indicator_pane` 新建副图实例，演示跨 View 共享目录而不必逐个注册。
//!
//! 先点击某个图表使其获得键盘焦点，再试自定义热键：
//! - `b`：派发 `demo.toggle-band-style`，切换该 View 上轨输出的 `IndicatorOutputStyle` 覆盖；
//! - `Ctrl+C`：派发 `demo.clear-bands`，调用 `remove_overlays_matching` 清理未锁定 Overlay（锁定的水平线会保留）。
//!
//! 启动时会立即在日志中打印 `OverlayRemoval` 的三个分类字段，以及 `format_big_number` 的两种缩写结果。

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{
    App, Bounds, Context, Entity, Render, SharedString, Task, Window, WindowBounds, WindowOptions,
    div, prelude::*, px, size,
};
use gpui_platform::application;
use klinegp_core::{
    Bar, BigNumberStyle, Color, CustomIndicatorKey, DataPoint, Indicator, IndicatorBuildError,
    IndicatorCatalog, IndicatorDefinition, IndicatorId, IndicatorOutputStyle, IndicatorParamSpec,
    IndicatorParams, IndicatorSnapshotSpec, IndicatorState, Modifiers, OutputColor, OutputDraw,
    OutputId, OutputSpec, OverlayFilter, OverlayKind, OverlayRemoval, PaneId, Period, Series,
    Theme, format_big_number,
};
use klinegp_gpui::{
    ChartConfig, ChartEvent, CustomHotkeyBinding, HotkeyBindings, HotkeyKey, KLineChartView,
    PaneInsert,
};

const DEF_ID: &str = "demo.step-band";
const TOGGLE_STYLE_ACTION: &str = "demo.toggle-band-style";
const CLEAR_BANDS_ACTION: &str = "demo.clear-bands";

const WINDOW_WIDTH: f64 = 1440.0;
const WINDOW_HEIGHT: f64 = 760.0;
const BAR_COUNT: usize = 240;
const BAR_MS: i64 = 60_000;
const START_TS: i64 = 1_704_067_200_000;

const PARAMS: [IndicatorParamSpec; 1] = [IndicatorParamSpec::integer("周期", 10.0, 2.0, 120.0)];

/// 收盘价布林带状的阶梯通道：上轨为 `Step`，下轨与填充合并为一个 `Band` 输出。
struct StepBand {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl StepBand {
    fn new(period: usize) -> Self {
        let outputs = vec![
            OutputSpec {
                id: OutputId(0),
                name: "Upper".into(),
                draw: OutputDraw::Step,
                color: OutputColor::Palette(0),
            },
            OutputSpec {
                id: OutputId(1),
                name: "Band".into(),
                draw: OutputDraw::Band { other: OutputId(0) },
                color: OutputColor::Palette(2),
            },
        ];
        Self { period, outputs }
    }
}

/// 只存收盘价滚动窗口即可同时算上下轨；`snapshot` 深拷贝后供 forming bar 隔离重算，不污染 committed 状态。
struct StepBandState {
    period: usize,
    closes: VecDeque<f64>,
}

impl Indicator for StepBand {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(StepBandState {
            period: self.period,
            closes: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for StepBandState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.closes.push_back(bar.close);
        if self.closes.len() > self.period {
            self.closes.pop_front();
        }
        if self.closes.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let count = self.period as f64;
        let mean = self.closes.iter().sum::<f64>() / count;
        let variance = self
            .closes
            .iter()
            .map(|close| {
                let delta = *close - mean;
                delta * delta
            })
            .sum::<f64>()
            / count;
        let offset = 2.0 * variance.sqrt();
        // Band 自身 values 放一条边界（这里是下轨），另一条边界由 other（输出 0 上轨 Step）提供：
        // 上轨由输出 0 自己画 Step 阶梯线，Band 负责下轨线 + 两轨之间的半透明填充，图例保持 2 项干净。
        out[0] = mean + offset;
        out[1] = mean - offset;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            closes: self.closes.clone(),
        })
    }
}

struct StepBandDef;

impl IndicatorDefinition for StepBandDef {
    fn id(&self) -> &str {
        DEF_ID
    }

    fn name(&self) -> &str {
        "StepBand"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = match params.as_slice() {
            [period] => *period,
            _ => {
                return Err(IndicatorBuildError::invalid(
                    "expected one period parameter",
                ));
            }
        };
        if !period.is_finite() || period.fract() != 0.0 || !(2.0..=120.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "period must be an integer between 2 and 120",
            ));
        }
        Ok(Box::new(StepBand::new(period as usize)))
    }
}

/// 构建一次不可变目录，随后用 `Arc` 分发给任意多个 View；注册时已校验 `Band.other` 引用合法性。
fn build_shared_catalog() -> Arc<IndicatorCatalog> {
    let mut builder = IndicatorCatalog::builder();
    builder
        .register(Arc::new(StepBandDef))
        .expect("StepBand definition is valid");
    Arc::new(builder.build())
}

/// 保留 `HotkeyBindings::new()` 的内置方向键/缩放行为，只叠加应用自定义动作绑定。
fn build_hotkey_bindings() -> HotkeyBindings {
    HotkeyBindings::new()
        .with_custom_binding(
            CustomHotkeyBinding::new(
                TOGGLE_STYLE_ACTION,
                HotkeyKey::Character('b'),
                Modifiers::default(),
            )
            .expect("valid binding"),
        )
        .with_custom_binding(
            CustomHotkeyBinding::new(
                CLEAR_BANDS_ACTION,
                HotkeyKey::Character('c'),
                Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            )
            .expect("valid binding"),
        )
}

fn accent_style() -> IndicatorOutputStyle {
    IndicatorOutputStyle {
        color: Some(Color {
            r: 240,
            g: 180,
            b: 40,
            a: 255,
        }),
        line_width: Some(2.0),
    }
}

fn alternate_style() -> IndicatorOutputStyle {
    IndicatorOutputStyle {
        color: Some(Color {
            r: 56,
            g: 200,
            b: 210,
            a: 255,
        }),
        line_width: Some(3.5),
    }
}

fn build_series(symbol: &str, phase_offset: f64) -> Series {
    let mut bars = Vec::with_capacity(BAR_COUNT);
    let mut previous_close: f64 = 100.0;
    for index in 0..BAR_COUNT {
        let phase = index as f64 + phase_offset;
        let center = 108.0 + (phase * 0.06).sin() * 8.0 + (phase * 0.017).cos() * 3.0;
        let open = previous_close;
        let close = center + (phase * 0.23).sin() * 0.9;
        let high = open.max(close) + 0.6 + (phase * 0.19).cos().abs() * 0.5;
        let low = open.min(close) - 0.6 - (phase * 0.13).sin().abs() * 0.5;
        previous_close = close;
        bars.push(Bar {
            ts: START_TS + index as i64 * BAR_MS,
            open,
            high,
            low,
            close,
            volume: 1_000.0 + (index % 13) as f64 * 60.0,
        });
    }
    Series::from_closed(symbol, Period::Min1, bars).expect("valid generated series")
}

#[derive(Clone, Copy)]
enum StepBandPlacement {
    MainPane,
    SubPane,
}

/// 配置共享目录、按目录创建自定义指标、覆盖并回读单输出样式；返回新建实例的 `IndicatorId` 供后续样式切换使用。
fn configure_extensions(
    view: &mut KLineChartView,
    catalog: &Arc<IndicatorCatalog>,
    placement: StepBandPlacement,
    cx: &mut Context<KLineChartView>,
) -> IndicatorId {
    // 同一 Arc<IndicatorCatalog> 可跨多个 View 共享，避免逐个 View 调 register_indicator；
    // 目录只影响后续新建/改参，View 本地注册表中的同名定义仍优先于目录。
    let catalog_changed = view.set_indicator_catalog(Some(Arc::clone(catalog)));
    let indicator_id = match placement {
        StepBandPlacement::MainPane => view
            .create_registered_indicator(PaneId(0), CustomIndicatorKey::new(DEF_ID, [10.0_f64]), cx)
            .expect("shared catalog creates main-pane StepBand"),
        StepBandPlacement::SubPane => {
            let (pane, id) = view
                .create_registered_indicator_pane(
                    CustomIndicatorKey::new(DEF_ID, [20.0_f64]),
                    PaneInsert::End,
                    cx,
                )
                .expect("shared catalog creates sub-pane StepBand");
            println!("[custom_extensions_0_4] created sub-pane {pane:?} for {DEF_ID}");
            id
        }
    };

    // line_width 合法区间为 [0.5, 8.0]；与当前覆盖相同时返回 false 且不触发重绘。
    // 注意：Band 的填充色取输出 1 自身解析色，输出 0 的颜色覆盖只改上轨线颜色，不会改填充色。
    let style_changed = view.set_indicator_output_style(indicator_id, 0, accent_style(), cx);
    let readback = view.indicator_output_style(indicator_id, 0);
    println!(
        "[custom_extensions_0_4] set_indicator_catalog changed={catalog_changed} indicator={indicator_id:?} style_changed={style_changed} output0_style={readback:?}"
    );

    // 快照持久化时 serde JSON 中 spec 的 tag 为 "type"（自定义为 "custom"，内置为 "builtin" 且 kind 用
    // IndicatorKind 的 snake_case 字符串如 "boll"）；这里仅用 std 打印字段，不依赖额外序列化 crate。
    for snapshot in view.indicator_snapshots() {
        if let IndicatorSnapshotSpec::Custom { definition, params } = &snapshot.spec
            && definition.as_str() == DEF_ID
        {
            println!(
                "[custom_extensions_0_4] snapshot definition={} params={params:?} pane={:?} outputs_len={} output0_style={:?}",
                definition.as_str(),
                snapshot.pane,
                snapshot.outputs_len(),
                snapshot.output_style(0),
            );
        }
    }

    indicator_id
}

/// 安装自定义热键并订阅图表事件；回调只把动作 id 入队，不在回调里重入修改 View。
fn configure_hotkeys(view: &mut KLineChartView, pending_actions: &Arc<Mutex<Vec<String>>>) {
    let hotkeys_changed = view.set_hotkeys(build_hotkey_bindings());
    let queue = Arc::clone(pending_actions);
    // subscribe_chart_events 闭包是 Fn(&ChartEvent) + Send + Sync，同步执行且文档要求不得重入修改当前 View，
    // 因此这里只记录/打印并入队；真正的 remove_overlays_matching / set_indicator_output_style 交给宿主定时任务。
    // ChartEvent 标了 #[non_exhaustive]：多分支 match 必须写 `_ => {}`，这里只关心单一种类故用 if let
    // 天然忽略其余/未来新增事件变体，同时符合 clippy::single_match 规范。
    let subscription = view.subscribe_chart_events(move |event| {
        if let ChartEvent::CustomHotkey { id } = event {
            println!("[custom_extensions_0_4] ChartEvent::CustomHotkey id={id}");
            let mut pending = queue
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            pending.push(id.to_string());
        }
    });
    println!(
        "[custom_extensions_0_4] set_hotkeys changed={hotkeys_changed} subscription={subscription:?}"
    );
}

/// 预置锁定与未锁定 Overlay，演示 `OverlayFilter` 查询、`remove_overlays` 与 `remove_overlays_matching`。
fn demo_overlay_filters(view: &mut KLineChartView, cx: &mut Context<KLineChartView>) {
    let (last_ts, last_close) = view
        .series()
        .last()
        .map(|bar| (bar.ts as f64, bar.close))
        .unwrap_or((START_TS as f64, 100.0));
    let point_at = |price: f64| DataPoint {
        time_ms: last_ts,
        price,
    };

    // 未锁定水平线留在图上，稍后按 Ctrl+C 可被 remove_overlays_matching 清掉。
    view.create_overlay(
        OverlayKind::HorizontalLine,
        [point_at(last_close * 1.015)],
        cx,
    )
    .expect("create unlocked horizontal line");

    // 锁定水平线同时留在图上，用于验证批量删除不会强行删除锁定对象。
    let locked_id = view
        .create_overlay(
            OverlayKind::HorizontalLine,
            [point_at(last_close * 0.985)],
            cx,
        )
        .expect("create locked horizontal line");
    view.set_overlay_locked(locked_id, true, cx);

    let price_id = view
        .create_overlay(OverlayKind::PriceLine, [point_at(last_close)], cx)
        .expect("create price line");
    view.create_overlay(
        OverlayKind::Ray,
        [point_at(last_close), point_at(last_close * 1.01)],
        cx,
    )
    .expect("create ray overlay");

    // 先创建再单独删除，得到一个“当前已不存在”的真实 id，用来演示 skipped_unknown 字段。
    let stale_id = view
        .create_overlay(
            OverlayKind::HorizontalLine,
            [point_at(last_close * 1.03)],
            cx,
        )
        .expect("create temporary overlay");
    view.remove_overlay(stale_id, cx);

    let unlocked_filter = OverlayFilter {
        kind: None,
        locked: Some(false),
        visible: None,
    };
    let unlocked_ids = view.overlay_ids(&unlocked_filter);
    println!("[custom_extensions_0_4] overlay_ids(locked=false) = {unlocked_ids:?}");

    // 输入重复 id 只处理首次出现；锁定对象与未知 id 不会被删除，分别进入 skipped_locked / skipped_unknown。
    let by_ids: OverlayRemoval =
        view.remove_overlays(&[price_id, locked_id, stale_id, price_id], cx);
    println!(
        "[custom_extensions_0_4] remove_overlays report: removed={:?} skipped_locked={:?} skipped_unknown={:?}",
        by_ids.removed, by_ids.skipped_locked, by_ids.skipped_unknown,
    );

    // 字段为 None 的维度不限制；remove_overlays_matching 等价于先 overlay_ids(filter) 再 remove_overlays。
    let ray_filter = OverlayFilter {
        kind: Some(OverlayKind::Ray),
        locked: Some(false),
        visible: None,
    };
    let by_filter: OverlayRemoval = view.remove_overlays_matching(&ray_filter, cx);
    println!(
        "[custom_extensions_0_4] remove_overlays_matching(Ray) report: removed={:?} skipped_locked={:?} skipped_unknown={:?}",
        by_filter.removed, by_filter.skipped_locked, by_filter.skipped_unknown,
    );
}

/// 在回调外安全执行自定义热键对应的图表修改。
fn handle_custom_action(
    view: &mut KLineChartView,
    indicator_id: IndicatorId,
    action_id: &str,
    cx: &mut Context<KLineChartView>,
) {
    match action_id {
        TOGGLE_STYLE_ACTION => {
            let current = view
                .indicator_output_style(indicator_id, 0)
                .unwrap_or_default();
            // 两套非默认样式互切，保证每次按 b 都能产生实际变化（同值 set 会返回 false 不重绘）。
            let next = if current == accent_style() {
                alternate_style()
            } else {
                accent_style()
            };
            let changed = view.set_indicator_output_style(indicator_id, 0, next, cx);
            let readback = view.indicator_output_style(indicator_id, 0);
            println!(
                "[custom_extensions_0_4] toggle style indicator={indicator_id:?} changed={changed} style={readback:?}"
            );
        }
        CLEAR_BANDS_ACTION => {
            // default 过滤条件三个维度全为 None，锁定对象也会作为候选传入再记入 skipped_locked 保留下来。
            let report: OverlayRemoval =
                view.remove_overlays_matching(&OverlayFilter::default(), cx);
            println!(
                "[custom_extensions_0_4] clear unlocked overlays: removed={} skipped_locked={} skipped_unknown={}",
                report.removed.len(),
                report.skipped_locked.len(),
                report.skipped_unknown.len(),
            );
        }
        other => {
            println!("[custom_extensions_0_4] unhandled custom action id={other}");
        }
    }
}

struct ChartSlot {
    chart: Entity<KLineChartView>,
    indicator_id: IndicatorId,
    pending_actions: Arc<Mutex<Vec<String>>>,
}

/// 在 `cx.new` + `chart.update` 边界内拿到 `&mut KLineChartView` 和它的 `Context` 做完整配置。
fn build_configured_slot(
    symbol: &str,
    phase_offset: f64,
    catalog: &Arc<IndicatorCatalog>,
    placement: StepBandPlacement,
    cx: &mut App,
) -> ChartSlot {
    let series = build_series(symbol, phase_offset);
    let chart =
        cx.new(|cx| KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx));
    let (indicator_id, pending_actions) = chart.update(cx, |view, cx| {
        let indicator_id = configure_extensions(view, catalog, placement, cx);
        let pending_actions = Arc::new(Mutex::new(Vec::new()));
        configure_hotkeys(view, &pending_actions);
        demo_overlay_filters(view, cx);
        (indicator_id, pending_actions)
    });
    ChartSlot {
        chart,
        indicator_id,
        pending_actions,
    }
}

struct DemoHost {
    slots: Vec<ChartSlot>,
    status_text: String,
    started: bool,
    driver_task: Option<Task<()>>,
}

impl DemoHost {
    fn new(slots: Vec<ChartSlot>, status_text: String) -> Self {
        Self {
            slots,
            status_text,
            started: false,
            driver_task: None,
        }
    }

    /// 首帧之后启动低频定时任务，轮询事件回调投递的自定义热键队列，把 View 修改放到非重入上下文执行。
    fn start(&mut self, window: &Window, cx: &mut Context<Self>) {
        let task = cx.spawn_in(window, async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                if weak
                    .update(cx, |this, cx| {
                        this.drain_custom_hotkeys(cx);
                    })
                    .is_err()
                {
                    // 窗口关闭后 weak 无法 upgrade，任务自然退出，不残留后台轮询。
                    break;
                }
            }
        });
        self.driver_task = Some(task);
    }

    fn drain_custom_hotkeys(&mut self, cx: &mut Context<Self>) {
        for slot in &self.slots {
            // 先取出并清空队列、释放锁，再去 update View，避免持锁跨 UI 更新。
            let actions = {
                let mut pending = slot
                    .pending_actions
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                std::mem::take(&mut *pending)
            };
            if actions.is_empty() {
                continue;
            }
            let indicator_id = slot.indicator_id;
            slot.chart.update(cx, |view, cx| {
                for action in actions {
                    handle_custom_action(view, indicator_id, &action, cx);
                }
            });
        }
    }
}

impl Render for DemoHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.started {
            self.started = true;
            cx.on_next_frame(window, |this, window, cx| {
                this.start(window, cx);
            });
        }
        let mut charts_row = div().flex().flex_row().flex_1().w_full();
        for slot in &self.slots {
            charts_row = charts_row.child(div().flex_1().h_full().child(slot.chart.clone()));
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().w_full().p(px(8.0)).child(self.status_text.clone()))
            .child(charts_row)
    }
}

fn main() {
    application().run(move |cx| {
        let catalog = build_shared_catalog();
        let international = format_big_number(123_456_789.0, 2, BigNumberStyle::International);
        let chinese = format_big_number(123_456_789.0, 2, BigNumberStyle::Chinese);
        println!(
            "[custom_extensions_0_4] format_big_number: International={international} Chinese={chinese}"
        );
        let status_text = format!(
            "点击左图或右图获得焦点：按 b 切换上轨样式，按 Ctrl+C 清理未锁定 Overlay（锁定线保留）  |  format_big_number: {international} / {chinese}"
        );
        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH as f32), px(WINDOW_HEIGHT as f32)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some(SharedString::from(format!("KLineGP 0.4 扩展与样式 · {international}"))),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| {
                let left = build_configured_slot(
                    "STEP-MAIN",
                    0.0,
                    &catalog,
                    StepBandPlacement::MainPane,
                    cx,
                );
                let right = build_configured_slot(
                    "STEP-SUBPANE",
                    17.0,
                    &catalog,
                    StepBandPlacement::SubPane,
                    cx,
                );
                cx.new(|_cx| DemoHost::new(vec![left, right], status_text))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use klinegp_core::IndicatorRuntime;
    use klinegp_gpui::HotkeyBindingError;

    fn build_runtime_from_catalog(period: f64) -> IndicatorRuntime {
        let catalog = build_shared_catalog();
        catalog
            .build(&CustomIndicatorKey::new(DEF_ID, [period]))
            .expect("catalog builds StepBand runtime")
    }

    #[test]
    fn shared_catalog_builds_step_and_band_runtime() {
        let catalog = build_shared_catalog();
        assert_eq!(catalog.len(), 1);

        let mut runtime = build_runtime_from_catalog(10.0);
        let outputs = runtime.outputs();
        assert_eq!(outputs.len(), 2);
        assert_eq!(outputs[0].draw, OutputDraw::Step);
        assert_eq!(outputs[1].draw, OutputDraw::Band { other: OutputId(0) });

        let series = build_series("TEST", 0.0);
        runtime.sync(&series);
        assert_eq!(runtime.warmup(), 9);
        assert_eq!(runtime.value(0, 0), None);
        let last_index = series.len() - 1;
        let upper = runtime
            .value(0, last_index)
            .expect("upper ready after warmup");
        let lower = runtime
            .value(1, last_index)
            .expect("lower ready after warmup");
        assert!(upper > lower, "upper band should stay above lower band");
        assert!(
            catalog
                .build(&CustomIndicatorKey::new(DEF_ID, [0.5]))
                .is_err()
        );
    }

    #[test]
    fn format_big_number_international_and_chinese() {
        assert_eq!(
            format_big_number(123_456_789.0, 2, BigNumberStyle::International),
            "123.46M"
        );
        assert_eq!(
            format_big_number(123_456_789.0, 2, BigNumberStyle::Chinese),
            "1.23亿"
        );
    }

    #[test]
    fn custom_hotkey_binding_validation_and_lookup() {
        let bindings = build_hotkey_bindings();
        assert_eq!(bindings.custom_bindings().len(), 2);
        assert_eq!(
            bindings
                .custom_action_for(HotkeyKey::Character('b'), Modifiers::default())
                .map(|id| id.as_str()),
            Some(TOGGLE_STYLE_ACTION)
        );
        let ctrl = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        assert_eq!(
            bindings
                .custom_action_for(HotkeyKey::Character('c'), ctrl)
                .map(|id| id.as_str()),
            Some(CLEAR_BANDS_ACTION)
        );
        assert_eq!(
            CustomHotkeyBinding::new("   ", HotkeyKey::Character('b'), Modifiers::default()),
            Err(HotkeyBindingError::EmptyId)
        );
        assert_eq!(
            CustomHotkeyBinding::new(
                "x".repeat(129),
                HotkeyKey::Character('b'),
                Modifiers::default()
            ),
            Err(HotkeyBindingError::IdTooLong)
        );
    }
}
