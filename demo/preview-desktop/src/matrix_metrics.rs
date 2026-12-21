//! Pure statistics for the performance matrix: no GPUI, no clocks.
//!
//! Definitions follow `docs/superpowers/specs/2026-12-21-klinegp-matrix-performance-design.md`
//! with one correction proven by the first multi-instance probe: a chart's
//! `frame_work_us` spans from its own `render` entry to its paint end, so the spans
//! of 16 charts in one frame overlap (all renders precede all paints) and their sum
//! exceeds the frame wall time. It is therefore kept only as `span_sum_us`
//! (diagnostic). The additive "chart work" used by the HUD and the gates is the sum
//! of the three exclusive per-chart stages: `scene_build_us + scene_shape_us +
//! paint_us`. It excludes the host shell/HUD, GPUI layout, present and GPU.
//!
//! Frame interval = wall time between successive after-paint callbacks. All
//! percentiles use nearest-rank (ceil(p * n) - 1), never a mean-only summary.

/// Frames painted before sampling starts. They are not included in any statistic.
pub(crate) const WARMUP_FRAMES: u32 = 60;
/// Number of valid frame samples in one complete run.
pub(crate) const SAMPLE_FRAMES: usize = 600;
/// Target cadence used for the 60 Hz reference budget. This is a label, not a
/// hardware refresh-rate probe.
pub(crate) const TARGET_FRAME_MS: f64 = 1000.0 / 60.0;
/// A frame is "long" when its interval exceeds 1.2 × the 60 Hz reference.
pub(crate) const LONG_FRAME_MS: f64 = TARGET_FRAME_MS * 1.2;

/// One valid sample frame. All durations are wall-clock measurements from the UI
/// thread; `work_us` and its parts only cover chart elements, not the host shell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FrameSample {
    pub(crate) interval_ms: f64,
    /// Σ over charts of (scene_build_us + scene_shape_us + paint_us). Exclusive
    /// stages, additive across charts and identical to `scene_us + shape_us + paint_us`.
    pub(crate) work_us: f64,
    pub(crate) scene_us: f64,
    pub(crate) shape_us: f64,
    pub(crate) paint_us: f64,
    /// Diagnostic only: Σ over charts of `FrameStats.frame_work_us` (each chart's own
    /// render-entry → paint-end span). Spans overlap between charts; never treat this
    /// as CPU time or compare it with the frame interval.
    pub(crate) span_sum_us: f64,
    /// Largest single-chart `frame_work_us` span in this frame (diagnostic).
    pub(crate) max_chart_span_us: f64,
    pub(crate) hits: u64,
    pub(crate) misses: u64,
    pub(crate) axis_overlaps: u64,
    pub(crate) axis_overflows: u64,
    pub(crate) ticks: u32,
}

/// Nearest-rank percentile of an already sorted slice.
pub(crate) fn nearest_rank(sorted: &[f64], percentile: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let p = percentile.clamp(0.0, 1.0);
    let rank = (p * sorted.len() as f64).ceil().max(1.0) as usize;
    sorted[rank.min(sorted.len()) - 1]
}

/// Standard distribution over values (unit is decided by the caller).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Dist {
    pub(crate) count: usize,
    pub(crate) p50: f64,
    pub(crate) p95: f64,
    pub(crate) p99: f64,
    pub(crate) max: f64,
    pub(crate) mean: f64,
}

impl Dist {
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn is_empty(&self) -> bool {
        self.count == 0
    }
}

pub(crate) fn distribution(values: &[f64]) -> Dist {
    if values.is_empty() {
        return Dist::default();
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    Dist {
        count: sorted.len(),
        p50: nearest_rank(&sorted, 0.50),
        p95: nearest_rank(&sorted, 0.95),
        p99: nearest_rank(&sorted, 0.99),
        max: *sorted.last().unwrap_or(&0.0),
        mean: sorted.iter().sum::<f64>() / sorted.len() as f64,
    }
}

/// Everything the HUD and the JSON report need from one run.
#[derive(Clone, Debug, Default)]
pub(crate) struct MatrixSummary {
    pub(crate) count: usize,
    pub(crate) invalid_frames: usize,
    pub(crate) warmup_frames: u32,
    pub(crate) complete: bool,
    /// Frame interval, milliseconds of wall-clock ("real cadence").
    pub(crate) interval: Dist,
    /// Chart core work per frame (Σ scene_build + scene_shape + paint), µs. Additive.
    pub(crate) work: Dist,
    pub(crate) scene: Dist,
    pub(crate) shape: Dist,
    pub(crate) paint: Dist,
    /// Diagnostic: Σ per-chart render→paint spans per frame, µs (overlapping intervals).
    pub(crate) span_sum: Dist,
    pub(crate) max_chart_span: Dist,
    pub(crate) mean_fps: f64,
    pub(crate) long_frames: usize,
    pub(crate) long_frame_pct: f64,
    pub(crate) hit_rate: f64,
    pub(crate) axis_overlap_frames: usize,
    pub(crate) axis_overflows: u64,
    pub(crate) ticks_applied: u64,
    pub(crate) tick_rate: f64,
    /// Worst per-chart P95 across the run; 0 when no chart has samples.
    pub(crate) slowest_chart_p95_us: f64,
    pub(crate) slowest_chart_index: usize,
}

/// Aggregate all recorded samples. `per_chart_work[i]` contains the `frame_work_us`
/// of chart `i` for every valid sample in order; it may be empty for an empty run.
pub(crate) fn summarize(
    samples: &[FrameSample],
    per_chart_work: &[Vec<f64>],
    ticks_applied: u64,
    invalid_frames: usize,
    warmup_frames: u32,
    complete: bool,
) -> MatrixSummary {
    let count = samples.len();
    let intervals: Vec<f64> = samples.iter().map(|s| s.interval_ms).collect();
    let work: Vec<f64> = samples.iter().map(|s| s.work_us).collect();
    let scene: Vec<f64> = samples.iter().map(|s| s.scene_us).collect();
    let shape: Vec<f64> = samples.iter().map(|s| s.shape_us).collect();
    let paint: Vec<f64> = samples.iter().map(|s| s.paint_us).collect();
    let span_sum: Vec<f64> = samples.iter().map(|s| s.span_sum_us).collect();
    let max_chart_span: Vec<f64> = samples.iter().map(|s| s.max_chart_span_us).collect();
    let interval = distribution(&intervals);
    let total_ms: f64 = intervals.iter().sum();
    let mean_fps = if total_ms > 0.0 {
        count as f64 / (total_ms / 1000.0)
    } else {
        0.0
    };
    let long_frames = intervals.iter().filter(|v| **v > LONG_FRAME_MS).count();
    let hits: u64 = samples.iter().map(|s| s.hits).sum();
    let misses: u64 = samples.iter().map(|s| s.misses).sum();
    let requested = hits.saturating_add(misses);
    let hit_rate = if requested > 0 {
        hits as f64 / requested as f64
    } else {
        0.0
    };
    let axis_overlap_frames = samples.iter().filter(|s| s.axis_overlaps > 0).count();
    let axis_overflows: u64 = samples.iter().map(|s| s.axis_overflows).sum();

    let mut slowest_chart_p95_us = 0.0;
    let mut slowest_chart_index = 0usize;
    for (index, values) in per_chart_work.iter().enumerate() {
        if values.is_empty() {
            continue;
        }
        let d = distribution(values);
        if d.p95 > slowest_chart_p95_us {
            slowest_chart_p95_us = d.p95;
            slowest_chart_index = index;
        }
    }

    // Only ticks delivered during the sampled frames (warm-up ticks are excluded).
    let ticks_in_samples: u64 = samples.iter().map(|s| s.ticks as u64).sum();
    let tick_seconds = total_ms / 1000.0;
    let tick_rate = if tick_seconds > 0.0 {
        ticks_in_samples as f64 / tick_seconds
    } else {
        0.0
    };

    MatrixSummary {
        count,
        invalid_frames,
        warmup_frames,
        complete,
        interval,
        work: distribution(&work),
        scene: distribution(&scene),
        shape: distribution(&shape),
        paint: distribution(&paint),
        span_sum: distribution(&span_sum),
        max_chart_span: distribution(&max_chart_span),
        mean_fps,
        long_frames,
        long_frame_pct: if count > 0 {
            long_frames as f64 / count as f64 * 100.0
        } else {
            0.0
        },
        hit_rate,
        axis_overlap_frames,
        axis_overflows,
        ticks_applied,
        tick_rate,
        slowest_chart_p95_us,
        slowest_chart_index,
    }
}

/// HUD colour hint: only a presentation hint, never a replacement for raw numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Health {
    Nominal,
    Warn,
}

pub(crate) fn health(summary: &MatrixSummary) -> Health {
    if summary.count == 0 {
        return Health::Nominal;
    }
    if summary.interval.p95 > TARGET_FRAME_MS * 1.25
        || summary.long_frame_pct >= 1.0
        || summary.axis_overlap_frames > 0
        || summary.axis_overflows > 0
    {
        Health::Warn
    } else {
        Health::Nominal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(interval_ms: f64, work_us: f64) -> FrameSample {
        FrameSample {
            interval_ms,
            work_us,
            scene_us: work_us * 0.3,
            shape_us: work_us * 0.05,
            paint_us: work_us * 0.65,
            span_sum_us: work_us * 3.0,
            max_chart_span_us: work_us * 0.6,
            hits: 90,
            misses: 10,
            axis_overlaps: 0,
            axis_overflows: 0,
            ticks: 16,
        }
    }

    #[test]
    fn nearest_rank_matches_the_reference_convention() {
        let values: Vec<f64> = (1..=100).map(|v| v as f64).collect();
        assert_eq!(nearest_rank(&values, 0.50), 50.0);
        assert_eq!(nearest_rank(&values, 0.95), 95.0);
        assert_eq!(nearest_rank(&values, 0.99), 99.0);
        assert_eq!(nearest_rank(&values[..1], 0.95), 1.0);
        assert_eq!(nearest_rank(&[], 0.95), 0.0);
    }

    #[test]
    fn distribution_uses_sorted_nearest_rank_not_input_order() {
        let d = distribution(&[5.0, 1.0, 4.0, 2.0, 3.0]);
        assert_eq!(d.count, 5);
        assert_eq!(d.p50, 3.0);
        assert_eq!(d.p95, 5.0);
        assert_eq!(d.max, 5.0);
        assert_eq!(d.mean, 3.0);
    }

    #[test]
    fn summarize_aggregates_frames_and_long_frames() {
        let mut samples = Vec::new();
        for i in 0..100 {
            let mut s = sample(if i >= 97 { 25.0 } else { 16.0 }, 4000.0);
            s.axis_overlaps = if i == 3 { 2 } else { 0 };
            samples.push(s);
        }
        let per_chart = vec![vec![2000.0; 100], vec![3000.0; 100]];
        let summary = summarize(&samples, &per_chart, 1600, 2, WARMUP_FRAMES, true);
        assert_eq!(summary.count, 100);
        assert_eq!(summary.invalid_frames, 2);
        assert!(summary.complete);
        assert_eq!(summary.long_frames, 3);
        assert!((summary.long_frame_pct - 3.0).abs() < 1e-9);
        assert_eq!(summary.axis_overlap_frames, 1);
        assert_eq!(summary.axis_overflows, 0);
        assert_eq!(summary.hit_rate, 0.9);
        assert_eq!(summary.ticks_applied, 1600);
        assert_eq!(summary.work.p50, 4000.0);
        assert_eq!(summary.paint.p50, 2600.0);
        assert_eq!(summary.span_sum.p50, 12000.0);
        assert!(summary.tick_rate > 0.0 && summary.tick_rate < 1000.0);
        assert_eq!(summary.slowest_chart_p95_us, 3000.0);
        assert_eq!(summary.slowest_chart_index, 1);
        assert!(summary.mean_fps > 60.0 && summary.mean_fps < 63.0);
    }

    #[test]
    fn empty_samples_are_all_zero_and_nominal() {
        let summary = summarize(&[], &[], 0, 0, WARMUP_FRAMES, false);
        assert_eq!(summary.count, 0);
        assert!(summary.work.is_empty());
        assert_eq!(summary.mean_fps, 0.0);
        assert_eq!(health(&summary), Health::Nominal);
    }

    #[test]
    fn health_warns_on_long_frames_or_axis_overlaps() {
        let mut samples: Vec<FrameSample> = (0..100).map(|_| sample(16.7, 4000.0)).collect();
        let nominal = summarize(&samples, &[], 0, 0, WARMUP_FRAMES, true);
        assert_eq!(health(&nominal), Health::Nominal);
        for i in 90..100 {
            samples[i].interval_ms = 21.0;
        }
        let warn = summarize(&samples, &[], 0, 0, WARMUP_FRAMES, true);
        assert_eq!(health(&warn), Health::Warn);
        assert_eq!(warn.long_frames, 10);
    }
}
