//! Civil calendar conversion and bucket-boundary calculation.
//!
//! Task 1 computes UTC calendar buckets (offset zero); timezone-aware local
//! boundaries are layered on later without changing the fixed-duration rule.
//! All bucket arithmetic uses i128 intermediates and clamps to the i64 range,
//! so no `i64` timestamp can overflow or panic.

use klinegp_core::{Period, PeriodUnit};

const MS_PER_DAY: i64 = 86_400_000;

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
/// Fixed nominal durations align to the UTC epoch. Calendar periods use UTC
/// civil time (offset zero), Monday-based weeks, and anchors at 1970-01-01
/// for month/year spans and at its Monday (1969-12-29) for week spans.
pub(crate) fn bucket_start_utc(period: Period, ts_ms: i64) -> i64 {
    if let Some(ms) = period.nominal_ms() {
        debug_assert!(
            ms > 0,
            "aggregation periods are validated to have positive nominal_ms"
        );
        let ms = i128::from(ms);
        return clamp_i128_to_i64(i128::from(ts_ms).div_euclid(ms) * ms);
    }
    let days = ts_ms.div_euclid(MS_PER_DAY);
    let start_day = match period {
        Period::Week1 => week_bucket_start_day(days, 1),
        Period::Month1 => month_bucket_start_day(days, 1),
        Period::Year1 => year_bucket_start_day(days, 1),
        Period::Custom(spec) => {
            let span = i64::from(spec.span);
            match spec.unit {
                PeriodUnit::Week => week_bucket_start_day(days, span),
                PeriodUnit::Month => month_bucket_start_day(days, span),
                PeriodUnit::Year => year_bucket_start_day(days, span),
                _ => unreachable!("validated custom fixed unit must have nominal_ms"),
            }
        }
        _ => unreachable!("validated calendar period must be week/month/year"),
    };
    clamp_i128_to_i64(i128::from(start_day) * i128::from(MS_PER_DAY))
}

fn week_bucket_start_day(days: i64, span: i64) -> i64 {
    debug_assert!(span > 0, "validated period spans are positive");
    let week_index = (days + 3).div_euclid(7);
    let bucket_week = week_index.div_euclid(span) * span;
    bucket_week * 7 - 3
}

fn month_bucket_start_day(days: i64, span: i64) -> i64 {
    debug_assert!(span > 0, "validated period spans are positive");
    let (year, month, _) = civil_from_days(days);
    let month_index = (i64::from(year) - 1970) * 12 + i64::from(month - 1);
    let bucket = month_index.div_euclid(span) * span;
    let start_year = 1970 + bucket.div_euclid(12);
    let start_month = bucket.rem_euclid(12) as u8 + 1;
    match i32::try_from(start_year) {
        Ok(start_year) => days_from_civil(start_year, start_month, 1),
        Err(_) => days_from_civil_i64(start_year, start_month, 1),
    }
}

fn year_bucket_start_day(days: i64, span: i64) -> i64 {
    debug_assert!(span > 0, "validated period spans are positive");
    let (year, _, _) = civil_from_days(days);
    let bucket_year = 1970 + (i64::from(year) - 1970).div_euclid(span) * span;
    days_from_civil_i64(bucket_year, 1, 1)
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
