//! Small, allocation-light formatters shared by the desktop shell and panels.

use klinegp::{BigNumberStyle, ChartStyle, Locale, PriceScaleMode, format_big_number};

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

/// 宿主大数格式默认跟随界面语言：英文用 K/M/B/T，中文用 万/亿/万亿。
pub(crate) fn default_big_number_style(locale: Locale) -> BigNumberStyle {
    if locale == Locale::EnUs {
        BigNumberStyle::International
    } else {
        BigNumberStyle::Chinese
    }
}

/// 以 2 位小数缩写宿主计数（Tick 数、K 线数等），仅用于宿主文本展示。
pub(crate) fn format_big_count(value: u64, style: BigNumberStyle) -> String {
    format_big_number(value as f64, 2, style)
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

pub(crate) fn format_quantity(quantity: f64, style: BigNumberStyle) -> String {
    format_big_number(quantity.max(0.0), 2, style)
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
        assert_eq!(
            format_big_number(123_456_789.0, 2, BigNumberStyle::International),
            "123.46M"
        );
        assert_eq!(
            format_big_number(123_456_789.0, 2, BigNumberStyle::Chinese),
            "1.23亿"
        );
        assert_eq!(
            format_big_number(999_999.6, 2, BigNumberStyle::International),
            "1.00M"
        );
        assert_eq!(
            format_big_number(999.0, 2, BigNumberStyle::International),
            "999.00"
        );
        assert_eq!(
            default_big_number_style(Locale::EnUs),
            BigNumberStyle::International
        );
        assert_eq!(
            default_big_number_style(Locale::ZhCn),
            BigNumberStyle::Chinese
        );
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
