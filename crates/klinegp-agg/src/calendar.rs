//! Civil calendar conversion and local-timezone bucket boundaries.
//!
//! Fixed nominal-duration periods align to the UTC epoch. Calendar periods
//! resolve the earliest UTC instant whose local wall-clock time in the
//! configured [`ChartTimeZone`] falls in the bucket's local interval `[L, E)`,
//! using bounded offset probes around the local bucket start. All arithmetic
//! uses i128 intermediates and clamps to the i64 range, so no `i64` timestamp
//! can overflow or panic.

use klinegp_core::{ChartTimeZone, Period, PeriodUnit};

const MS_PER_DAY: i64 = 86_400_000;
const MS_PER_HOUR: i64 = 3_600_000;
const MS_PER_MINUTE: i64 = 60_000;
/// Bounded search radius on either side of the local bucket start, wide enough
/// to cover the largest supported UTC offset (14 hours) and a DST gap.
const SEARCH_RADIUS_MS: i64 = 48 * MS_PER_HOUR;

/// Clamps an i128 millisecond value to the representable `i64` range.
fn clamp_i128_to_i64(value: i128) -> i64 {
    value.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant's
/// `days_from_civil` algorithm).
fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    days_from_civil_i64(i64::from(year), month, day)
}

/// `days_from_civil` with an `i64` year, used when a large custom span pushes
/// a calendar bucket outside the `i32` year range.
fn days_from_civil_i64(year: i64, month: u8, day: u8) -> i64 {
    let month = i64::from(month);
    let day = i64::from(day);
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Proleptic Gregorian date for days since 1970-01-01 (Howard Hinnant's
/// `civil_from_days` algorithm).
fn civil_from_days(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = y + i64::from(month <= 2);
    (year as i32, month as u8, day as u8)
}

/// Returns the UTC bucket start for a validated period.
///
/// Fixed nominal durations align to the UTC epoch and ignore `timezone`.
/// Calendar periods use the earliest UTC instant whose local time in
/// `timezone` falls in the bucket's local interval, so DST gaps resolve to the
/// first instant after the jump and repeated local times to their first
/// occurrence.
pub(crate) fn bucket_start(period: Period, ts_ms: i64, timezone: &ChartTimeZone) -> i64 {
    if let Some(ms) = period.nominal_ms() {
        debug_assert!(
            ms > 0,
            "aggregation periods are validated to have positive nominal_ms"
        );
        let ms = i128::from(ms);
        return clamp_i128_to_i64(i128::from(ts_ms).div_euclid(ms) * ms);
    }
    let (local_start, local_end) = local_bucket_interval(period, ts_ms, timezone);
    resolve_local_boundary(local_start, local_end, timezone)
}

/// Returns the bucket's local wall-clock interval `[L, E)` in milliseconds
/// since the epoch, treating the local wall clock as if it were UTC.
///
/// The local time of `ts_ms` is `ts_ms + offset_at(ts_ms)`. Week buckets
/// start on Monday 00:00 with 1969-12-29 (the Monday of the epoch week) as the
/// span anchor; month buckets start on day 1 at 00:00 anchored at 1970-01;
/// year buckets start on January 1 anchored at 1970.
pub(crate) fn local_bucket_interval(
    period: Period,
    ts_ms: i64,
    timezone: &ChartTimeZone,
) -> (i64, i64) {
    let offset_ms = i128::from(timezone.offset_at(ts_ms).minutes()) * i128::from(MS_PER_MINUTE);
    let local_ms = clamp_i128_to_i64(i128::from(ts_ms) + offset_ms);
    let days = local_ms.div_euclid(MS_PER_DAY);
    let (start_day, end_day) = match period {
        Period::Week1 => week_bucket_days(days, 1),
        Period::Month1 => month_bucket_days(days, 1),
        Period::Year1 => year_bucket_days(days, 1),
        Period::Custom(spec) => {
            let span = i64::from(spec.span);
            match spec.unit {
                PeriodUnit::Week => week_bucket_days(days, span),
                PeriodUnit::Month => month_bucket_days(days, span),
                PeriodUnit::Year => year_bucket_days(days, span),
                _ => unreachable!("validated custom fixed unit must have nominal_ms"),
            }
        }
        _ => unreachable!("validated calendar period must be week/month/year"),
    };
    (
        clamp_i128_to_i64(i128::from(start_day) * i128::from(MS_PER_DAY)),
        clamp_i128_to_i64(i128::from(end_day) * i128::from(MS_PER_DAY)),
    )
}

/// Returns the earliest UTC millisecond whose local time in `timezone` falls
/// in `[local_start_ms, local_end_ms)`.
///
/// Offsets are probed once per hour across a 48-hour window around
/// `local_start_ms`; adjacent probes with different offsets are bisected to
/// the first millisecond of the new offset, yielding constant-offset segments
/// `[s, e)` with offset `o`. A segment maps to the local range
/// `[s + o*60_000, e + o*60_000)`; when that range intersects `[L, E)`, the
/// candidate start is `max(s, L - o*60_000)`. The minimum candidate wins.
pub(crate) fn resolve_local_boundary(
    local_start_ms: i64,
    local_end_ms: i64,
    timezone: &ChartTimeZone,
) -> i64 {
    let local_start = i128::from(local_start_ms);
    let local_end = i128::from(local_end_ms);
    let window_start = clamp_i128_to_i64(local_start - i128::from(SEARCH_RADIUS_MS));
    let window_end = clamp_i128_to_i64(local_start + i128::from(SEARCH_RADIUS_MS));

    // Probe at window_start and every hour after it, ending at window_end.
    let mut probes = Vec::with_capacity(98);
    let mut probe = i128::from(window_start);
    let end = i128::from(window_end);
    loop {
        probes.push(probe as i64);
        if probe >= end {
            break;
        }
        probe = (probe + i128::from(MS_PER_HOUR)).min(end);
    }

    // Constant-offset segment boundaries: window_start, each first instant of
    // an offset change found between adjacent probes, and window_end.
    let mut boundaries = Vec::with_capacity(probes.len());
    boundaries.push(window_start);
    for pair in probes.windows(2) {
        let (prev, next) = (pair[0], pair[1]);
        let prev_offset = timezone.offset_at(prev).minutes();
        if timezone.offset_at(next).minutes() == prev_offset {
            continue;
        }
        // First millisecond in (prev, next] whose offset differs from prev's.
        let mut lo = prev;
        let mut hi = next;
        while i128::from(hi) - i128::from(lo) > 1 {
            let mid = (i128::from(lo) + i128::from(hi)) / 2;
            let mid = mid as i64;
            if timezone.offset_at(mid).minutes() == prev_offset {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        if boundaries.last() != Some(&hi) {
            boundaries.push(hi);
        }
    }
    if boundaries.last() != Some(&window_end) {
        boundaries.push(window_end);
    }

    let mut best: Option<i64> = None;
    for segment in boundaries.windows(2) {
        let (start, stop) = (segment[0], segment[1]);
        if start >= stop {
            continue;
        }
        let offset_ms = i128::from(timezone.offset_at(start).minutes()) * i128::from(MS_PER_MINUTE);
        let segment_local_start = i128::from(start) + offset_ms;
        let segment_local_end = i128::from(stop) + offset_ms;
        if segment_local_start < local_end && local_start < segment_local_end {
            let candidate = clamp_i128_to_i64(i128::from(start).max(local_start - offset_ms));
            best = Some(match best {
                Some(current) => current.min(candidate),
                None => candidate,
            });
        }
    }

    match best {
        Some(candidate) => candidate,
        // Only a resolver whose offsets are inconsistent with the window can
        // leave it without a candidate; fall back without panicking.
        None => {
            let offset_ms = i128::from(timezone.offset_at(local_start_ms).minutes())
                * i128::from(MS_PER_MINUTE);
            clamp_i128_to_i64(local_start - offset_ms)
        }
    }
}

fn week_bucket_days(days: i64, span: i64) -> (i64, i64) {
    debug_assert!(span > 0, "validated period spans are positive");
    let week_index = (days + 3).div_euclid(7);
    let bucket_week = week_index.div_euclid(span) * span;
    let start_day = bucket_week * 7 - 3;
    (start_day, start_day + span * 7)
}

fn month_bucket_days(days: i64, span: i64) -> (i64, i64) {
    debug_assert!(span > 0, "validated period spans are positive");
    let (year, month, _) = civil_from_days(days);
    let month_index = (i64::from(year) - 1970) * 12 + i64::from(month - 1);
    let bucket = month_index.div_euclid(span) * span;
    (
        month_index_start_day(bucket),
        month_index_start_day(bucket + span),
    )
}

fn month_index_start_day(month_index: i64) -> i64 {
    let start_year = 1970 + month_index.div_euclid(12);
    let start_month = month_index.rem_euclid(12) as u8 + 1;
    match i32::try_from(start_year) {
        Ok(start_year) => days_from_civil(start_year, start_month, 1),
        Err(_) => days_from_civil_i64(start_year, start_month, 1),
    }
}

fn year_bucket_days(days: i64, span: i64) -> (i64, i64) {
    debug_assert!(span > 0, "validated period spans are positive");
    let (year, _, _) = civil_from_days(days);
    let bucket_year = 1970 + (i64::from(year) - 1970).div_euclid(span) * span;
    (
        year_start_day(bucket_year),
        year_start_day(bucket_year + span),
    )
}

fn year_start_day(year: i64) -> i64 {
    match i32::try_from(year) {
        Ok(year) => days_from_civil(year, 1, 1),
        Err(_) => days_from_civil_i64(year, 1, 1),
    }
}

#[cfg(test)]
mod tests {
    use super::{civil_from_days, days_from_civil};

    #[test]
    fn epoch_is_day_zero() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
    }

    #[test]
    fn leap_day_round_trips() {
        let days = days_from_civil(2024, 2, 29);
        assert_eq!(days, 19_782);
        assert_eq!(civil_from_days(days), (2024, 2, 29));
    }
}
