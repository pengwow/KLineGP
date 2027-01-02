use std::sync::Arc;

use klinegp_agg::{AggregationConfig, AggregationConfigError, TickAggregator, TradingSession};
use klinegp_core::{ChartTimeZone, Period, PeriodSpec, PeriodUnit, TimeZoneOffset};

struct AlwaysOpen;

impl TradingSession for AlwaysOpen {
    fn is_open(&self, _utc_ms: i64) -> bool {
        true
    }
}

#[test]
fn config_new_defaults_to_utc_and_no_session() {
    let config = AggregationConfig::new([Period::Min1]);
    assert_eq!(config.timezone, ChartTimeZone::fixed(TimeZoneOffset::UTC));
    assert!(config.session.is_none());
    assert_eq!(config.periods, vec![Period::Min1]);
}

#[test]
fn empty_periods_rejected() {
    let config = AggregationConfig::new(Vec::<Period>::new());
    assert!(matches!(
        TickAggregator::new(config).err(),
        Some(AggregationConfigError::EmptyPeriods)
    ));
}

#[test]
fn duplicate_periods_rejected() {
    let config = AggregationConfig::new([Period::Min1, Period::Min1]);
    assert_eq!(
        TickAggregator::new(config).err(),
        Some(AggregationConfigError::DuplicatePeriod(Period::Min1))
    );
}

#[test]
fn zero_span_custom_rejected() {
    for period in [
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Minute,
            span: 0,
        }),
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Month,
            span: 0,
        }),
    ] {
        let config = AggregationConfig::new([period]);
        assert_eq!(
            TickAggregator::new(config).err(),
            Some(AggregationConfigError::InvalidPeriod(period))
        );
    }
}

#[test]
fn duplicate_is_reported_before_invalid_period() {
    let invalid = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Minute,
        span: 0,
    });
    let config = AggregationConfig::new([invalid, Period::Min1, invalid]);
    assert_eq!(
        TickAggregator::new(config).err(),
        Some(AggregationConfigError::DuplicatePeriod(invalid))
    );

    let config = AggregationConfig::new([invalid, Period::Min1]);
    assert_eq!(
        TickAggregator::new(config).err(),
        Some(AggregationConfigError::InvalidPeriod(invalid))
    );
}

#[test]
fn large_fixed_custom_is_accepted_and_aligned() {
    // Contract check: 1_000 * u32::MAX fits in i64 (no fixed unit can overflow
    // with a u32 span), so nominal_ms() is Some(ms) with ms > 0 and the period
    // is valid per the Interfaces validity rule.
    let period = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Second,
        span: u32::MAX,
    });
    assert_eq!(period.nominal_ms(), Some(4_294_967_295_000));
    let config = AggregationConfig::new([period]);
    let mut agg = TickAggregator::new(config).expect("large fixed custom is valid");
    let batch = agg.push(klinegp_agg::TradeTick {
        ts_ms: 4_294_967_295_001,
        price: 10.0,
        volume: 1.0,
        turnover: None,
    });
    assert_eq!(batch.updates.len(), 1);
    assert_eq!(batch.updates[0].bar.ts, 4_294_967_295_000);
}

#[test]
fn calendar_periods_accepted() {
    let periods = [
        Period::Week1,
        Period::Month1,
        Period::Year1,
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Week,
            span: 2,
        }),
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Month,
            span: 2,
        }),
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Year,
            span: 2,
        }),
    ];
    let config = AggregationConfig::new(periods);
    assert!(TickAggregator::new(config).is_ok());
}

#[test]
fn with_timezone_and_session() {
    let timezone = ChartTimeZone::fixed(TimeZoneOffset::new(8 * 60).expect("valid offset"));
    let session: Arc<dyn TradingSession> = Arc::new(AlwaysOpen);
    let config = AggregationConfig::new([Period::Min1])
        .with_timezone(timezone.clone())
        .with_session(session.clone());
    assert_eq!(config.timezone, timezone);
    assert!(config.session.is_some());
    let aggregator = TickAggregator::new(config.clone()).expect("valid config");
    assert_eq!(aggregator.config().periods, config.periods);
    assert_eq!(aggregator.config().timezone, timezone);
    assert!(aggregator.config().session.is_some());
}
