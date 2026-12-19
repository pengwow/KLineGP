//! P9 指标输出分块摘要与块版 autoscale 的精确性测试。

use klinegp_core::{
    Bar, IndicatorSet, OutputBlocks, Period, PriceScale, PriceScaleMode, Series, Tick,
    autoscale_outputs, autoscale_outputs_with_blocks, autoscale_price, autoscale_price_with_blocks,
    default_analysis_indicators,
};

fn bars(n: usize) -> Vec<Bar> {
    let mut out = Vec::with_capacity(n);
    let mut close = 100.0;
    for i in 0..n {
        let open = close;
        let delta = ((i as f64) * 0.37).sin() * 1.5 + ((i as f64) * 0.071).cos() * 0.7;
        close = (open + delta).max(1.0);
        out.push(Bar {
            ts: 1_704_067_200_000 + i as i64 * 60_000,
            open,
            high: open.max(close) + 0.5 + (i % 7) as f64 * 0.03,
            low: open.min(close) - 0.4 - (i % 5) as f64 * 0.02,
            close,
            volume: 1000.0 + (i % 13) as f64 * 17.0,
        });
    }
    out
}

fn naive_min_max(values: &[f64], start: usize, end: usize) -> Option<(f64, f64)> {
    let end = end.min(values.len());
    let start = start.min(end);
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    let mut found = false;
    for &value in &values[start..end] {
        if value.is_finite() {
            min = min.min(value);
            max = max.max(value);
            found = true;
        }
    }
    found.then_some((min, max))
}

fn naive_any_nonfinite(values: &[f64], start: usize, end: usize) -> bool {
    let end = end.min(values.len());
    let start = start.min(end);
    values[start..end].iter().any(|value| !value.is_finite())
}

fn naive_last_finite(values: &[f64], start: usize, end: usize) -> Option<(usize, f64)> {
    let end = end.min(values.len());
    let start = start.min(end);
    (start..end)
        .rev()
        .find_map(|index| values[index].is_finite().then_some((index, values[index])))
}

fn check_block_queries(values: &[f64], blocks: &OutputBlocks) {
    assert_eq!(blocks.covered_len() % klinegp_core::OUTPUT_BLOCK_SIZE, 0);
    let len = values.len();
    let mut starts = vec![0usize, 1, 7, 31, 63, 64, 65, 127, 128, 129];
    starts.extend([len.saturating_sub(65), len.saturating_sub(1), len]);
    for &start in &starts {
        let start = start.min(len);
        for delta in [0usize, 1, 2, 7, 63, 64, 65, 100, 300] {
            let end = (start + delta).min(len);
            assert_eq!(
                blocks.min_max(values, start..end),
                naive_min_max(values, start, end),
                "min_max [{start},{end}) len={len}"
            );
            assert_eq!(
                blocks.any_nonfinite(values, start..end),
                naive_any_nonfinite(values, start, end),
                "any_nonfinite [{start},{end}) len={len}"
            );
            assert_eq!(
                blocks.last_finite(values, start..end),
                naive_last_finite(values, start, end),
                "last_finite [{start},{end}) len={len}"
            );
            // 越界 end / 反向区间按切片长度截断。
            assert_eq!(
                blocks.min_max(values, start..end + 17),
                naive_min_max(values, start, (end + 17).min(len)),
                "oob min_max [{start},{end}) len={len}"
            );
        }
    }
    assert_eq!(blocks.min_max(values, 0..0), None);
    assert_eq!(blocks.last_finite(values, 0..0), None);
    assert!(!blocks.any_nonfinite(values, 0..0));
    // 反向区间（用变量构造，避免 clippy 的 reversed_empty_ranges 字面量告警）。
    let reversed_start = 50usize;
    let reversed_end = 10usize;
    let reversed = reversed_start..reversed_end;
    assert_eq!(blocks.min_max(values, reversed.clone()), None);
    assert_eq!(blocks.last_finite(values, reversed.clone()), None);
    assert!(!blocks.any_nonfinite(values, reversed));
}

fn template(mode: PriceScaleMode) -> PriceScale {
    PriceScale {
        reverse: false,
        mode,
        min: 0.0,
        max: 1.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

#[test]
fn indicator_runtime_blocks_match_naive_and_survive_forming_and_append() {
    let mut series = Series::from_closed("TEST", Period::Min1, bars(700)).expect("valid bars");
    let mut set = IndicatorSet::from_bindings(&default_analysis_indicators());
    set.sync_all(&series);
    let total_outputs: usize = set
        .entries()
        .iter()
        .map(|entry| entry.outputs().len())
        .sum();
    assert!(total_outputs >= 5);
    for entry in set.entries() {
        for output_index in 0..entry.outputs().len() {
            let values = entry.values(output_index).expect("output values");
            let blocks = entry.output_blocks(output_index).expect("output blocks");
            assert_eq!(values.len(), 700);
            assert_eq!(blocks.covered_len(), 700 / 64 * 64);
            check_block_queries(values, blocks);
        }
    }

    // forming 行：开始 forming 后 blocks 仍只覆盖 committed closed；含尾部的查询仍精确。
    let last = series.get(series.len() - 1).expect("last closed bar");
    let tick_ts = last.ts + 60_000;
    let tick = Tick {
        ts: tick_ts,
        price: last.close + 1.0,
        volume_delta: 25.0,
    };
    let _ = series.apply_tick(tick).expect("forming tick");
    set.sync_all(&series);
    for entry in set.entries() {
        for output_index in 0..entry.outputs().len() {
            let values = entry.values(output_index).expect("output values");
            let blocks = entry.output_blocks(output_index).expect("output blocks");
            assert_eq!(values.len(), 701);
            assert_eq!(blocks.covered_len(), 700 / 64 * 64);
            check_block_queries(values, blocks);
        }
    }

    // 再推进一个 bucket：旧 forming 滚入 closed，新 forming 成为暂态；新增闭包可能跨块。
    let tick = Tick {
        ts: tick_ts + 60_000,
        price: last.close + 1.5,
        volume_delta: 10.0,
    };
    let _ = series.apply_tick(tick).expect("rolled tick");
    set.sync_all(&series);
    for entry in set.entries() {
        for output_index in 0..entry.outputs().len() {
            let values = entry.values(output_index).expect("output values");
            let blocks = entry.output_blocks(output_index).expect("output blocks");
            assert_eq!(values.len(), 702);
            // 701 closed? 700 closed + rolled 1 = 701 + forming 1 = 702。
            assert_eq!(blocks.covered_len(), 701 / 64 * 64);
            check_block_queries(values, blocks);
        }
    }

    // 全量 rebuild（例如 set_data）后摘要与新输出一致。
    set.rebuild_all(&series);
    for entry in set.entries() {
        for output_index in 0..entry.outputs().len() {
            let values = entry.values(output_index).expect("output values");
            let blocks = entry.output_blocks(output_index).expect("output blocks");
            check_block_queries(values, blocks);
        }
    }
}

#[test]
fn block_autoscale_matches_naive_for_panes_and_templates() {
    let series = Series::from_closed("TEST", Period::Min1, bars(700)).expect("valid bars");
    let mut set = IndicatorSet::from_bindings(&default_analysis_indicators());
    set.sync_all(&series);
    let outputs: Vec<(&[f64], &OutputBlocks)> = set
        .entries()
        .iter()
        .flat_map(|entry| {
            (0..entry.outputs().len()).filter_map(move |output| {
                Some((entry.values(output)?, entry.output_blocks(output)?))
            })
        })
        .collect();
    let slices: Vec<&[f64]> = outputs.iter().map(|(values, _)| *values).collect();
    let ranges = [
        0..700usize,
        17..333,
        63..65,
        128..129,
        640..700,
        0..1,
        700..700,
        600..800,
    ];
    for range in ranges {
        for mode in [
            PriceScaleMode::Linear,
            PriceScaleMode::Log,
            PriceScaleMode::Percent,
        ] {
            let template = template(mode);
            assert_eq!(
                autoscale_outputs_with_blocks(range.clone(), &template, &outputs),
                autoscale_outputs(range.clone(), &template, &slices),
                "outputs mode={mode:?} range={range:?}"
            );
            assert_eq!(
                autoscale_price_with_blocks(&series, range.clone(), &template, &outputs),
                autoscale_price(&series, range.clone(), &template, &slices),
                "price mode={mode:?} range={range:?}"
            );
        }
    }
    // 只取一个 pane 的部分输出（与 View 的按 pane 调用一致）。
    let main: Vec<_> = outputs.iter().copied().take(2).collect();
    let main_slices: Vec<_> = main.iter().map(|(values, _)| *values).collect();
    let linear = template(PriceScaleMode::Linear);
    assert_eq!(
        autoscale_price_with_blocks(&series, 30..690, &linear, &main),
        autoscale_price(&series, 30..690, &linear, &main_slices)
    );
}
