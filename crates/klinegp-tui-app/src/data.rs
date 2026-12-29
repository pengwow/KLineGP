//! Deterministic input for the terminal app: CSV files and synthetic series.
//!
//! The synthetic generator is a self-contained SplitMix64 random walk (same
//! algorithm and seeds as the project's preview data) so the CLI does not need
//! a dependency on the demo crates.

use std::fs;
use std::path::Path;

use klinegp_core::{Bar, Period, PeriodSpec, PeriodUnit, Series, Tick};

/// One synthetic symbol and its deterministic generator parameters.
pub struct DemoSymbol {
    /// Symbol code shown in the title.
    pub code: &'static str,
    seed: u64,
    start_price: f64,
    volatility: f64,
    volume_scale: f64,
}

/// Built-in synthetic symbols (not real market data).
pub const SYMBOLS: [DemoSymbol; 3] = [
    DemoSymbol {
        code: "KLINE-DEMO",
        seed: 0x4B4C_494E_4547_5000,
        start_price: 100.0,
        volatility: 1.0,
        volume_scale: 1.0,
    },
    DemoSymbol {
        code: "ALPHA",
        seed: 0x414C_5048_412D_0001,
        start_price: 182.4,
        volatility: 1.65,
        volume_scale: 1.4,
    },
    DemoSymbol {
        code: "BETA",
        seed: 0x4245_5441_2D00_0002,
        start_price: 68.5,
        volatility: 0.6,
        volume_scale: 0.75,
    },
];

const END_TS_MS: i64 = 1_797_696_000_000;
const MINUTE_MS: i64 = 60_000;
const DAY_MS: i64 = 86_400_000;

/// Human-readable timeframe label used in titles and help.
pub fn period_label(period: Period) -> &'static str {
    match period {
        Period::Min1 => "1m",
        Period::Min5 => "5m",
        Period::Min15 => "15m",
        Period::Min30 => "30m",
        Period::Hour1 => "1H",
        Period::Hour4 => "4H",
        Period::Day1 => "D",
        Period::Week1 => "W",
        Period::Month1 => "M",
        Period::Second1 => "1s",
        Period::Second5 => "5s",
        Period::Second15 => "15s",
        Period::Second30 => "30s",
        Period::Year1 => "1Y",
        _ => "?",
    }
}

/// Stable period id used by the host bridge and browser controls.
pub fn period_id(period: Period) -> &'static str {
    match period {
        Period::Min1 => "1m",
        Period::Min5 => "5m",
        Period::Min15 => "15m",
        Period::Min30 => "30m",
        Period::Hour1 => "1h",
        Period::Hour4 => "4h",
        Period::Day1 => "1d",
        Period::Week1 => "1w",
        Period::Month1 => "1M",
        _ => "?",
    }
}

/// Parse one of the nine period ids supported by the browser controls.
pub fn period_from_id(id: &str) -> Option<Period> {
    match id {
        "1m" => Some(Period::Min1),
        "5m" => Some(Period::Min5),
        "15m" => Some(Period::Min15),
        "30m" => Some(Period::Min30),
        "1h" => Some(Period::Hour1),
        "4h" => Some(Period::Hour4),
        "1d" => Some(Period::Day1),
        "1w" => Some(Period::Week1),
        "1M" => Some(Period::Month1),
        _ => None,
    }
}

fn bar_count(period: Period) -> usize {
    match period {
        Period::Min1 => 20_000,
        Period::Min5 => 12_000,
        Period::Min15 => 6_000,
        Period::Min30 => 4_000,
        Period::Hour1 => 4_000,
        Period::Hour4 => 2_000,
        Period::Day1 => 1_200,
        Period::Week1 => 600,
        Period::Month1 => 360,
        Period::Second1 | Period::Second5 | Period::Second15 | Period::Second30 => 20_000,
        Period::Year1 => 360,
        _ => 360,
    }
}

fn step_ms(period: Period) -> i64 {
    period.nominal_ms().unwrap_or(match period {
        Period::Week1
        | Period::Custom(PeriodSpec {
            unit: PeriodUnit::Week,
            ..
        }) => 7 * DAY_MS,
        Period::Month1
        | Period::Custom(PeriodSpec {
            unit: PeriodUnit::Month,
            ..
        }) => 30 * DAY_MS,
        Period::Year1
        | Period::Custom(PeriodSpec {
            unit: PeriodUnit::Year,
            ..
        }) => 365 * DAY_MS,
        _ => DAY_MS,
    })
}

fn period_seed(period: Period) -> u64 {
    let ordinal = match period {
        Period::Min1 => 0_u64,
        Period::Min5 => 1,
        Period::Min15 => 2,
        Period::Min30 => 3,
        Period::Hour1 => 4,
        Period::Hour4 => 5,
        Period::Day1 => 6,
        Period::Week1 => 7,
        Period::Month1 => 8,
        Period::Second1 => 9,
        Period::Second5 => 10,
        Period::Second15 => 11,
        Period::Second30 => 12,
        Period::Year1 => 13,
        _ => 14,
    };
    0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(ordinal)
}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
    }
}

fn generate_bars(symbol: &DemoSymbol, period: Period) -> Vec<Bar> {
    let count = bar_count(period);
    let step = step_ms(period);
    let start = END_TS_MS - (count as i64 - 1) * step;
    let minutes = step as f64 / MINUTE_MS as f64;
    let horizon = minutes.sqrt().min(4.0);
    let step_scale = 0.008 * symbol.volatility * horizon;
    let wick_scale = 0.002 * horizon;
    let volume_scale = symbol.volume_scale * minutes.sqrt().min(8.0);
    let seed = symbol.seed ^ period_seed(period);
    let mut rng = SplitMix64::new(seed);
    let mut prev_close = symbol.start_price;
    let mut bars = Vec::with_capacity(count);
    for i in 0..count {
        let u1 = rng.next_unit();
        let u2 = rng.next_unit();
        let u3 = rng.next_unit();
        let u4 = rng.next_unit();
        let open = if i == 0 {
            symbol.start_price
        } else {
            prev_close
        };
        let close = (open * (1.0 + (u1 - 0.5) * step_scale)).max(0.01);
        let high = open.max(close) * (1.0 + u2 * wick_scale);
        let low = (open.min(close) * (1.0 - u3 * wick_scale)).max(0.001);
        let volume = (1000.0 + u4 * 9000.0) * volume_scale;
        prev_close = close;
        bars.push(Bar {
            ts: start + i as i64 * step,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    bars
}

/// Number of synthetic ticks per bar.
pub const TICKS_PER_BAR: u32 = 16;

const TICK_SEED_SALT: u64 = 0x5449_434B_504C_4159;

/// Deterministic tick source matching the GPUI preview's synthetic feed.
///
/// Ticks stay inside the current bar bucket for [`TICKS_PER_BAR`] updates
/// before rolling to the next bucket, which lets the terminal demo show both
/// forming-bar updates and closed-bar rollover without any network access.
pub struct TickFeed {
    rng: SplitMix64,
    price: f64,
    next_ts: i64,
    step_ms: i64,
    ticks_in_bar: u32,
    tick_move: f64,
    volume_per_bar: f64,
    volume_scale: f64,
}

impl TickFeed {
    /// Create a feed starting after the last closed bar.
    pub fn new(symbol_index: usize, period: Period, last_bar: Bar) -> Result<Self, String> {
        let symbol = SYMBOLS
            .get(symbol_index)
            .ok_or_else(|| format!("symbol index out of range: {symbol_index}"))?;
        let step = step_ms(period);
        let minutes = step as f64 / MINUTE_MS as f64;
        let horizon = minutes.sqrt().min(4.0);
        let tick_move = 0.008 * symbol.volatility * horizon / (TICKS_PER_BAR as f64).sqrt();
        let volume_scale = symbol.volume_scale * minutes.sqrt().min(8.0);
        let mut rng = SplitMix64::new(symbol.seed ^ period_seed(period) ^ TICK_SEED_SALT);
        let volume_per_bar = (1000.0 + rng.next_unit() * 9000.0) * volume_scale;
        Ok(Self {
            rng,
            price: last_bar.close,
            next_ts: last_bar.ts.saturating_add(step),
            step_ms: step,
            ticks_in_bar: 0,
            tick_move,
            volume_per_bar,
            volume_scale,
        })
    }

    /// Generate the next tick aligned to a bar bucket start.
    pub fn next_tick(&mut self) -> Tick {
        if self.ticks_in_bar >= TICKS_PER_BAR {
            self.next_ts = self.next_ts.saturating_add(self.step_ms);
            self.ticks_in_bar = 0;
            self.volume_per_bar = (1000.0 + self.rng.next_unit() * 9000.0) * self.volume_scale;
        }
        let drift = (self.rng.next_unit() - 0.5) * 2.0 * self.tick_move;
        let price = (self.price * (1.0 + drift)).max(0.01);
        self.price = price;
        let volume_delta =
            (self.volume_per_bar / TICKS_PER_BAR as f64) * (0.6 + self.rng.next_unit() * 0.8);
        self.ticks_in_bar += 1;
        Tick {
            ts: self.next_ts,
            price,
            volume_delta,
        }
    }
}

/// Build a deterministic synthetic closed-bar series.
pub fn build_synthetic_series(symbol_index: usize, period: Period) -> Result<Series, String> {
    let symbol = SYMBOLS
        .get(symbol_index)
        .ok_or_else(|| format!("symbol index out of range: {symbol_index}"))?;
    Series::from_closed(symbol.code, period, generate_bars(symbol, period))
        .map_err(|error| format!("failed to build synthetic series: {error}"))
}

/// Parse comma-separated rows: `ts,open,high,low,close[,volume]`.
/// A non-numeric first row is treated as a header. `ts` is Unix milliseconds.
pub fn parse_csv(input: &str) -> Result<Vec<Bar>, String> {
    let mut bars = Vec::new();
    for (line_index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        if fields.len() < 5 {
            return Err(format!(
                "line {}: expected ts,open,high,low,close[,volume]",
                line_index + 1
            ));
        }
        let Ok(ts) = fields[0].parse::<i64>() else {
            if line_index == 0 {
                continue;
            }
            return Err(format!("line {}: invalid timestamp", line_index + 1));
        };
        let parse = |value: &str, name: &str| -> Result<f64, String> {
            value
                .parse::<f64>()
                .map_err(|_| format!("line {}: invalid {name}", line_index + 1))
        };
        let open = parse(fields[1], "open")?;
        let high = parse(fields[2], "high")?;
        let low = parse(fields[3], "low")?;
        let close = parse(fields[4], "close")?;
        let volume = fields
            .get(5)
            .filter(|value| !value.is_empty())
            .map(|value| parse(value, "volume"))
            .transpose()?
            .unwrap_or(0.0);
        bars.push(Bar {
            ts,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    if bars.is_empty() {
        return Err("no data rows found".to_owned());
    }
    Ok(bars)
}

/// Load a CSV file into a closed-bar KLineGP series.
pub fn load_csv(path: &Path, period: Period) -> Result<Series, String> {
    let content = fs::read_to_string(path)
        .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
    let bars = parse_csv(&content)?;
    Series::from_closed(
        path.file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("CSV"),
        period,
        bars,
    )
    .map_err(|error| format!("invalid series: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_header_and_optional_volume() {
        let bars =
            parse_csv("ts,open,high,low,close,volume\n1,10,12,9,11,100\n2,11,13,10,12\n").unwrap();
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0].ts, 1);
        assert_eq!(bars[0].high, 12.0);
        assert_eq!(bars[1].volume, 0.0);
    }

    #[test]
    fn rejects_bad_rows() {
        assert!(parse_csv("").is_err());
        assert!(parse_csv("ts,open,high,low,close\n1,2,3").is_err());
        assert!(parse_csv("ts,open,high,low,close\n1,x,3,2,1").is_err());
    }

    #[test]
    fn synthetic_series_is_deterministic_and_valid() {
        let first = build_synthetic_series(0, Period::Hour1).unwrap();
        let second = build_synthetic_series(0, Period::Hour1).unwrap();
        assert_eq!(first.len(), second.len());
        assert!(first.len() > 100);
        let mut previous_ts = i64::MIN;
        for index in 0..first.len() {
            let a = first.get(index).unwrap();
            let b = second.get(index).unwrap();
            assert_eq!(a, b);
            assert!(a.ts > previous_ts);
            previous_ts = a.ts;
            assert!(a.high >= a.open.max(a.close));
            assert!(a.low <= a.open.min(a.close));
            assert!(a.volume >= 0.0);
        }
        let other = build_synthetic_series(1, Period::Hour1).unwrap();
        assert_ne!(first.get(0).unwrap().close, other.get(0).unwrap().close);
        assert!(build_synthetic_series(99, Period::Hour1).is_err());
    }

    #[test]
    fn period_ids_round_trip_the_supported_periods() {
        for period in [
            Period::Min1,
            Period::Min5,
            Period::Min15,
            Period::Min30,
            Period::Hour1,
            Period::Hour4,
            Period::Day1,
            Period::Week1,
            Period::Month1,
        ] {
            assert_eq!(period_from_id(period_id(period)), Some(period));
        }
        assert_eq!(period_from_id("1H"), None);
        assert_eq!(period_from_id("2m"), None);
    }

    #[test]
    fn tick_feed_is_deterministic_and_rolls_after_sixteen_ticks() {
        let series = build_synthetic_series(0, Period::Hour1).unwrap();
        let last = *series.closed().last().unwrap();
        let mut first = TickFeed::new(0, Period::Hour1, last).unwrap();
        let mut second = TickFeed::new(0, Period::Hour1, last).unwrap();
        let ticks: Vec<_> = (0..17).map(|_| first.next_tick()).collect();
        for (index, tick) in ticks.iter().enumerate() {
            let again = second.next_tick();
            assert_eq!(tick, &again);
            assert!(tick.price > 0.0);
            assert!(tick.volume_delta > 0.0);
            if index < 16 {
                assert_eq!(tick.ts, last.ts + 3_600_000);
            } else {
                assert_eq!(tick.ts, last.ts + 2 * 3_600_000);
            }
        }
        assert_eq!(ticks[16].ts, ticks[15].ts + 3_600_000);
        assert!(TickFeed::new(99, Period::Hour1, last).is_err());
    }
}
