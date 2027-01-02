//! P7 headless 场景构建性能基准与 15% 回归门禁。
//!
//! 固定合成 100,000 根 1 分钟 bar + 默认 P4 四 pane/五指标 + 七种可见 Overlay，
//! 在 release 下连续 630 帧（30 预热 + 600 采样）平移视口；每个采样帧重复构建
//! 16 次并取最小值（best-of-16），以压低微秒级计时的调度噪声。逐帧计时完整纯场景构建：
//! layout → indicator sync → autoscale → ticks → candles/indicators → axes/legend/overlay → Scene finish。
//!
//! 用法：
//! `p7_bench [--json]` 输出结果；
//! `p7_bench --all-indicators` 使用全部 27 个内置指标的默认键作为补充信息负载
//! （只用于观察成本，不能与默认 5 指标基线比较）；
//! `p7_bench --write-baseline docs/benchmarks/p7-baseline.json` 写本机基线；
//! `p7_bench --baseline docs/benchmarks/p7-baseline.json [--max-regression 0.15]` 回归门禁
//! （P95 超过 baseline*1.15 → exit 3；机器不匹配 → exit 4；基线/参数非法 → exit 2）。

use std::hint::black_box;
use std::time::Instant;

use klinegp_core::{
    Bar, ChartLayout, ChartTimeZone, DisplayOptions, IndicatorBinding, IndicatorId, IndicatorKey,
    IndicatorKind, IndicatorSet, MIN_PRICE_LABEL_SPACING, MIN_TIME_LABEL_SPACING, OutputDraw,
    Overlay, OverlayId, OverlayKind, PaneId, PaneKind, Period, PriceScale, PriceScaleMode,
    SceneBuilder, Series, SolvedLayout, SymbolId, Theme, Viewport, auto_follow_right,
    autoscale_outputs, autoscale_price, build_candles, build_indicator_circles,
    build_indicator_histogram, build_indicator_lines, build_legends, build_overlays,
    build_pane_axes, build_pane_background, build_pane_grid, clamp_viewport,
    default_analysis_indicators, price_ticks_with_options, solve_layout, time_ticks_with_zone,
    visible_range,
};

const BARS: usize = 100_000;
const WARMUP_FRAMES: usize = 30;
const MEASURED_FRAMES: usize = 600;
/// 每个采样帧内重复构建的次数；取最小值以压低微秒级计时的调度噪声。
const REPEATS_PER_FRAME: usize = 16;
const WIDTH: f64 = 1280.0;
const HEIGHT: f64 = 720.0;
const BAR_WIDTH: f64 = 8.0;
const RIGHT_PADDING_RATIO: f64 = 0.08;
const SCHEMA: &str = "klinegp.scene_bench.v1";
const DEFAULT_MAX_REGRESSION: f64 = 0.15;

struct SplitMix64(u64);

impl SplitMix64 {
    fn next_unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / ((1_u64 << 53) as f64)
    }
}

fn generate_series() -> Option<Series> {
    let mut rng = SplitMix64(0x4B4C_494E_4547_5000);
    let start_ts: i64 = 1_704_067_200_000;
    let mut bars = Vec::with_capacity(BARS);
    let mut prev_close = 100.0_f64;
    for index in 0..BARS {
        let open = if index == 0 { 100.0 } else { prev_close };
        let close = open * (1.0 + (rng.next_unit() - 0.5) * 0.01);
        let high = open.max(close) * (1.0 + rng.next_unit() * 0.002);
        let low = open.min(close) * (1.0 - rng.next_unit() * 0.002);
        let volume = 1000.0 + rng.next_unit() * 9000.0;
        prev_close = close;
        bars.push(Bar {
            ts: start_ts + index as i64 * 60_000,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    match Series::from_closed(SymbolId::from("P7-BENCH"), Period::Min1, bars) {
        Ok(series) => Some(series),
        Err(error) => {
            eprintln!("[p7-bench] failed to build series: {error}");
            None
        }
    }
}

fn bench_overlays(series: &Series) -> Vec<Overlay> {
    let anchor = |index: usize, price_offset: f64| -> Option<klinegp_core::DataPoint> {
        let bar = series.get(index)?;
        Some(klinegp_core::DataPoint {
            time_ms: bar.ts as f64,
            price: bar.close + price_offset,
        })
    };
    let mut overlays = Vec::new();
    let spec: [(u32, OverlayKind, usize, f64, usize, f64); 7] = [
        (1, OverlayKind::TrendLine, BARS - 600, -0.2, BARS - 150, 0.3),
        (2, OverlayKind::Ray, BARS - 500, 0.1, BARS - 250, -0.4),
        (3, OverlayKind::HorizontalLine, BARS - 400, 0.25, 0, 0.0),
        (4, OverlayKind::VerticalLine, BARS - 250, 0.0, 0, 0.0),
        (5, OverlayKind::Rect, BARS - 550, -0.5, BARS - 350, 0.5),
        (6, OverlayKind::Fibonacci, BARS - 300, -0.6, BARS - 100, 0.6),
        (
            7,
            OverlayKind::FibRetracement,
            BARS - 520,
            0.5,
            BARS - 120,
            -0.5,
        ),
    ];
    for (id, kind, i0, off0, i1, off1) in spec {
        let anchors: Vec<klinegp_core::DataPoint> = if kind.anchor_count() == 1 {
            anchor(i0, off0).into_iter().collect()
        } else {
            match (anchor(i0, off0), anchor(i1, off1)) {
                (Some(a), Some(b)) => vec![a, b],
                _ => Vec::new(),
            }
        };
        if let Ok(overlay) = Overlay::new(OverlayId(id), kind, anchors) {
            overlays.push(overlay);
        }
    }
    overlays
}

fn compute_price_scales(
    series: &Series,
    viewport: &Viewport,
    layout: &ChartLayout,
    solved: &SolvedLayout,
    indicators: &IndicatorSet,
    options: &DisplayOptions,
) -> (
    Vec<PriceScale>,
    Vec<Vec<klinegp_core::PriceTick>>,
    Vec<klinegp_core::TimeTick>,
) {
    let main_template = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 0.0,
        max: 1.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let mut scales = Vec::with_capacity(solved.panes.len());
    for (index, pane_layout) in solved.panes.iter().enumerate() {
        let visible = visible_range(viewport, pane_layout.plot, series.len());
        let mut outputs: Vec<&[f64]> = Vec::new();
        for entry in indicators.entries() {
            if entry.pane() != pane_layout.pane_id {
                continue;
            }
            for output_index in 0..entry.outputs().len() {
                if entry.is_visible(output_index)
                    && let Some(values) = entry.values(output_index)
                    && !values.is_empty()
                {
                    outputs.push(values);
                }
            }
        }
        let is_main = layout
            .panes
            .get(index)
            .is_some_and(|pane| matches!(pane.kind, PaneKind::Main));
        let scale = if is_main {
            autoscale_price(series, visible, &main_template, &outputs).scale
        } else {
            autoscale_outputs(
                visible,
                &PriceScale {
                    mode: PriceScaleMode::Linear,
                    ..main_template
                },
                &outputs,
            )
            .scale
        };
        scales.push(scale);
    }
    let price_ticks: Vec<Vec<klinegp_core::PriceTick>> = solved
        .panes
        .iter()
        .zip(scales.iter())
        .map(|(pane, scale)| {
            price_ticks_with_options(scale, pane.plot, MIN_PRICE_LABEL_SPACING, options)
        })
        .collect();
    let time_ticks = solved
        .panes
        .first()
        .map(|pane| {
            time_ticks_with_zone(
                series,
                viewport,
                pane.plot,
                MIN_TIME_LABEL_SPACING,
                options,
                &ChartTimeZone::default(),
            )
        })
        .unwrap_or_default();
    (scales, price_ticks, time_ticks)
}

fn build_frame_scene(
    series: &Series,
    indicators: &mut IndicatorSet,
    layout: &ChartLayout,
    overlays: &[Overlay],
    theme: &Theme,
    options: &DisplayOptions,
    frame: usize,
) -> usize {
    let _ = indicators.sync_all(series);
    let solved = solve_layout(layout, klinegp_core::Rect::new(0.0, 0.0, WIDTH, HEIGHT));
    let pan_plot = solved
        .panes
        .first()
        .map(|pane| pane.plot)
        .unwrap_or(klinegp_core::Rect::new(0.0, 0.0, WIDTH, HEIGHT));
    let follow_right =
        auto_follow_right(series.len(), BAR_WIDTH, pan_plot.width, RIGHT_PADDING_RATIO);
    let viewport = clamp_viewport(
        Viewport {
            right: follow_right - frame as f64 * 0.37,
            bar_width: BAR_WIDTH,
            right_padding_ratio: RIGHT_PADDING_RATIO,
        },
        series.len(),
        pan_plot.width,
    );
    let (scales, price_ticks, time_ticks) =
        compute_price_scales(series, &viewport, layout, &solved, indicators, options);
    let mut builder = SceneBuilder::new();
    let _ = build_pane_background(&mut builder, &solved, theme);
    let _ = build_pane_grid(&mut builder, &solved, &price_ticks, &time_ticks, theme);
    for (index, pane_layout) in solved.panes.iter().enumerate() {
        let is_main = layout
            .panes
            .get(index)
            .is_some_and(|pane| matches!(pane.kind, PaneKind::Main));
        if is_main && let Some(scale) = scales.get(index) {
            let _ = build_candles(
                &mut builder,
                series,
                &viewport,
                scale,
                pane_layout.plot,
                theme,
            );
        }
    }
    for entry in indicators.entries() {
        let Some(index) = solved
            .panes
            .iter()
            .position(|pane| pane.pane_id == entry.pane())
        else {
            continue;
        };
        let Some(scale) = scales.get(index) else {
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
            match spec.draw {
                OutputDraw::Line => {
                    let _ = build_indicator_lines(
                        &mut builder,
                        &viewport,
                        plot,
                        scale,
                        output,
                        spec,
                        theme,
                    );
                }
                OutputDraw::Histogram => {
                    let _ = build_indicator_histogram(
                        &mut builder,
                        series,
                        &viewport,
                        plot,
                        scale,
                        output,
                        spec,
                        theme,
                    );
                }
                OutputDraw::Circle => {
                    let _ = build_indicator_circles(
                        &mut builder,
                        series,
                        &viewport,
                        plot,
                        scale,
                        output,
                        spec,
                        theme,
                    );
                }
                // 未知的未来绘制语义不参与基准绘制。
                _ => {}
            }
        }
    }
    let _ = build_pane_axes(&mut builder, &solved, &price_ticks, &time_ticks, theme);
    let _ = build_legends(&mut builder, &solved, layout, indicators, theme);
    if let Some(main) = solved.panes.first() {
        let _ = build_overlays(
            &mut builder,
            overlays,
            Some(OverlayId(5)),
            series,
            &viewport,
            main.plot,
            &scales[0],
            theme,
        );
    }
    let scene = black_box(builder.finish());
    black_box(scene.clips.len());
    scene.prims.len()
}

fn nearest_rank(sorted: &[f64], probability: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let rank = ((probability * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

fn machine_name() -> String {
    std::env::var("KLINE_GP_BENCH_MACHINE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| format!("{} {}", std::env::consts::OS, std::env::consts::ARCH))
}

fn usage() {
    eprintln!(
        "usage: p7_bench [--json] [--all-indicators] [--write-baseline PATH] [--baseline PATH] [--max-regression 0.15]"
    );
}

/// 默认基线与补充全指标负载的绑定。全指标负载覆盖全部 27 个默认键，
/// 并把副图按量能/振荡类分为三组，避免所有输出堆在主图。
fn benchmark_bindings(all_indicators: bool) -> Vec<IndicatorBinding> {
    if !all_indicators {
        return default_analysis_indicators();
    }
    IndicatorKind::ALL
        .into_iter()
        .enumerate()
        .map(|(index, kind)| {
            let pane = match kind {
                IndicatorKind::Vol
                | IndicatorKind::Obv
                | IndicatorKind::Vr
                | IndicatorKind::Pvt
                | IndicatorKind::Cr
                | IndicatorKind::Brar => 1,
                IndicatorKind::Macd
                | IndicatorKind::Kdj
                | IndicatorKind::Sma
                | IndicatorKind::Bbi
                | IndicatorKind::Bias
                | IndicatorKind::Cci
                | IndicatorKind::Dmi
                | IndicatorKind::Psy
                | IndicatorKind::Dma
                | IndicatorKind::Trix
                | IndicatorKind::Wr
                | IndicatorKind::Mtm
                | IndicatorKind::Ao
                | IndicatorKind::Roc
                | IndicatorKind::Emv
                | IndicatorKind::Avp => 2,
                IndicatorKind::Rsi => 3,
                _ => 0,
            };
            IndicatorBinding {
                id: IndicatorId(index as u32),
                pane: PaneId(pane),
                key: IndicatorKey::default_for(kind),
                y_axis_id: None,
            }
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut json_only = false;
    let mut all_indicators = false;
    let mut write_baseline: Option<String> = None;
    let mut baseline_path: Option<String> = None;
    let mut max_regression = DEFAULT_MAX_REGRESSION;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json_only = true;
                index += 1;
            }
            "--all-indicators" => {
                all_indicators = true;
                index += 1;
            }
            "--help" | "-h" => {
                usage();
                return;
            }
            "--write-baseline" => {
                let Some(value) = args.get(index + 1) else {
                    usage();
                    std::process::exit(2);
                };
                write_baseline = Some(value.clone());
                index += 2;
            }
            "--baseline" => {
                let Some(value) = args.get(index + 1) else {
                    usage();
                    std::process::exit(2);
                };
                baseline_path = Some(value.clone());
                index += 2;
            }
            "--max-regression" => {
                let Some(value) = args.get(index + 1).and_then(|v| v.parse::<f64>().ok()) else {
                    usage();
                    std::process::exit(2);
                };
                if !value.is_finite() || value < 0.0 {
                    eprintln!("[p7-bench] invalid --max-regression {value}");
                    std::process::exit(2);
                }
                max_regression = value;
                index += 2;
            }
            other => {
                eprintln!("[p7-bench] unknown argument {other}");
                usage();
                std::process::exit(2);
            }
        }
    }
    if all_indicators && (write_baseline.is_some() || baseline_path.is_some()) {
        eprintln!(
            "[p7-bench] --all-indicators is an informational workload and cannot be used with baseline options"
        );
        std::process::exit(2);
    }
    let Some(series) = generate_series() else {
        std::process::exit(2);
    };
    let overlays = bench_overlays(&series);
    let layout = ChartLayout::analysis_default();
    let mut indicators = IndicatorSet::from_bindings(&benchmark_bindings(all_indicators));
    let theme = Theme::dark();
    let options = DisplayOptions::default();
    let mut samples = Vec::with_capacity(MEASURED_FRAMES);
    let mut last_prims = 0usize;
    for frame in 0..(WARMUP_FRAMES + MEASURED_FRAMES) {
        let mut best_us = f64::INFINITY;
        for _ in 0..REPEATS_PER_FRAME {
            let started = Instant::now();
            last_prims = build_frame_scene(
                &series,
                &mut indicators,
                &layout,
                &overlays,
                &theme,
                &options,
                frame,
            );
            let elapsed_us = started.elapsed().as_secs_f64() * 1_000_000.0;
            best_us = best_us.min(elapsed_us);
        }
        if frame >= WARMUP_FRAMES {
            samples.push(best_us);
        }
    }
    let _ = last_prims;
    if samples.len() != MEASURED_FRAMES {
        eprintln!(
            "[p7-bench] expected {MEASURED_FRAMES} samples, got {}",
            samples.len()
        );
        std::process::exit(2);
    }
    let mut sorted = samples.clone();
    sorted.sort_by(f64::total_cmp);
    let sum: f64 = samples.iter().sum();
    let mean = sum / samples.len() as f64;
    let p50 = nearest_rank(&sorted, 0.50);
    let p95 = nearest_rank(&sorted, 0.95);
    let p99 = nearest_rank(&sorted, 0.99);
    let max = sorted.last().copied().unwrap_or(f64::NAN);
    let machine = machine_name();
    let report = serde_json::json!({
        "schema": SCHEMA,
        "metric": "scene_build_us",
        "unit": "us",
        "aggregation": "per-frame best-of-repeats (minimum), then nearest-rank percentiles",
        "machine": machine,
        "frames": MEASURED_FRAMES,
        "warmup_frames": WARMUP_FRAMES,
        "repeats_per_frame": REPEATS_PER_FRAME,
        "bars": BARS,
        "panes": layout.panes.len(),
        "indicators": indicators.len(),
        "overlays": overlays.len(),
        "p50_us": p50,
        "p95_us": p95,
        "p99_us": p99,
        "max_us": max,
        "mean_us": mean,
        "threshold_pct": max_regression * 100.0,
        "last_frame_prims": last_prims,
    });
    let json_line = serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_owned());
    if let Some(path) = write_baseline {
        let pretty = serde_json::to_string_pretty(&report).unwrap_or_else(|_| json_line.clone());
        if let Err(error) = std::fs::write(&path, format!("{pretty}\n")) {
            eprintln!("[p7-bench] cannot write baseline {path}: {error}");
            std::process::exit(2);
        }
        println!("BENCH_JSON {json_line}");
        if !json_only {
            println!("[p7-bench] wrote baseline {path} machine={machine} p95_us={p95:.2}");
        }
        return;
    }
    if !json_only {
        println!(
            "[p7-bench] frames={} machine={machine} scene_build_us mean={mean:.2} p50={p50:.2} p95={p95:.2} p99={p99:.2} max={max:.2} last_frame_prims={last_prims}",
            samples.len()
        );
        println!("BENCH_JSON {json_line}");
    } else {
        println!("{json_line}");
    }
    if let Some(path) = baseline_path {
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("[p7-bench] cannot read baseline {path}: {error}");
                std::process::exit(2);
            }
        };
        let baseline: serde_json::Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("[p7-bench] invalid baseline JSON {path}: {error}");
                std::process::exit(2);
            }
        };
        if baseline.get("schema").and_then(|v| v.as_str()) != Some(SCHEMA)
            || baseline.get("metric").and_then(|v| v.as_str()) != Some("scene_build_us")
            || baseline.get("unit").and_then(|v| v.as_str()) != Some("us")
        {
            eprintln!("[p7-bench] baseline schema/metric/unit mismatch in {path}");
            std::process::exit(2);
        }
        let baseline_machine = baseline
            .get("machine")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if baseline_machine != machine {
            eprintln!(
                "[p7-bench] baseline machine mismatch: baseline={baseline_machine:?} current={machine:?}; generate a fixed baseline on this machine"
            );
            std::process::exit(4);
        }
        let Some(baseline_p95) = baseline.get("p95_us").and_then(|v| v.as_f64()) else {
            eprintln!("[p7-bench] baseline missing numeric p95_us");
            std::process::exit(2);
        };
        if !baseline_p95.is_finite() || baseline_p95 <= 0.0 {
            eprintln!("[p7-bench] baseline p95_us invalid: {baseline_p95}");
            std::process::exit(2);
        }
        let limit = baseline_p95 * (1.0 + max_regression);
        let regression_pct = (p95 / baseline_p95 - 1.0) * 100.0;
        let pass = p95 <= limit;
        println!(
            "[p7-bench] gate={} baseline_p95_us={baseline_p95:.2} current_p95_us={p95:.2} limit_us={limit:.2} regression_pct={regression_pct:+.2} max_regression_pct={:.2} path={path}",
            if pass { "PASS" } else { "FAIL" },
            max_regression * 100.0
        );
        if !pass {
            std::process::exit(3);
        }
    }
}
