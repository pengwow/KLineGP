//! Small, allocation-light formatters shared by the desktop shell and panels.

use klinegp::{ChartStyle, Locale, PriceScaleMode};

pub(crate) const TIMEZONE_OFFSETS: [i32; 6] = [0, -480, -300, 60, 480, 540];

pub(crate) fn localized(locale: Locale, en: &'static str, zh: &'static str) -> &'static str {
    if locale == Locale::EnUs { en } else { zh }
}

pub(crate) fn format_count(value: u64) -> String {
    let digits = value.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (len - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

pub(crate) fn format_price(price: f64, decimals: usize) -> String {
    format!("{price:.decimals$}")
}

pub(crate) fn format_signed_price(change: f64, decimals: usize) -> String {
    if change > 0.0 {
        format!("+{change:.decimals$}")
    } else if change < 0.0 {
        format!("-{:.decimals$}", change.abs())
    } else {
        format!("{:.decimals$}", 0.0)
    }
}

pub(crate) fn format_signed_percent(change_percent: f64) -> String {
    if change_percent > 0.0 {
        format!("+{change_percent:.2}%")
    } else if change_percent < 0.0 {
        format!("-{:.2}%", change_percent.abs())
    } else {
        "0.00%".to_string()
    }
}

pub(crate) fn format_quantity(quantity: f64) -> String {
    format_count(quantity.max(0.0).round() as u64)
}

pub(crate) fn timezone_label(minutes: i32) -> String {
    match minutes {
        0 => "UTC".to_string(),
        value if value > 0 => format!("UTC+{}", value / 60),
        value => format!("UTC-{}", value.abs() / 60),
    }
}

pub(crate) fn chart_style_label(style: ChartStyle, locale: Locale) -> &'static str {
    match style {
        ChartStyle::CandleSolid => localized(locale, "Solid", "全实心"),
        ChartStyle::CandleStroke => localized(locale, "Hollow", "全空心"),
        ChartStyle::CandleUpStroke => localized(locale, "Up hollow", "涨空心"),
        ChartStyle::CandleDownStroke => localized(locale, "Down hollow", "跌空心"),
        ChartStyle::Ohlc => "OHLC",
        ChartStyle::Area => localized(locale, "Area", "面积图"),
    }
}

pub(crate) fn price_scale_mode_label(mode: PriceScaleMode, locale: Locale) -> &'static str {
    match mode {
        PriceScaleMode::Linear => localized(locale, "Linear", "线性"),
        PriceScaleMode::Percent => localized(locale, "Percent", "百分比"),
        PriceScaleMode::Log => localized(locale, "Log", "对数"),
    }
}

pub(crate) fn svg_filename(symbol: &str, period: &str) -> String {
    format!(
        "klinegp-{}-{}.svg",
        symbol.to_ascii_lowercase(),
        period.to_ascii_lowercase()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_counts_prices_and_timezones() {
        assert_eq!(format_count(20_000), "20,000");
        assert_eq!(format_count(0), "0");
        assert_eq!(format_signed_price(1.25, 2), "+1.25");
        assert_eq!(format_signed_price(-1.25, 2), "-1.25");
        assert_eq!(format_signed_percent(0.0), "0.00%");
        assert_eq!(timezone_label(480), "UTC+8");
        assert_eq!(timezone_label(-300), "UTC-5");
        assert_eq!(
            svg_filename("KLINE-DEMO", "1H"),
            "klinegp-kline-demo-1h.svg"
        );
    }
}
