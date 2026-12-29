//! Minimal deterministic input helpers for the spike: CSV plus synthetic data.

use std::fs;
use std::path::Path;

use klinegp_core::{Bar, Period, Series};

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
}
