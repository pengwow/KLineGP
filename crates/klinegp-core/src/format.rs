//! 展示层数字/时间格式化：千分位、小数折叠、价格/成交量精度与固定 UTC 偏移时区。
//!
//! 本模块只做纯计算，不依赖系统时区、当前时间或外部日期库；时间戳单位始终为
//! UTC 毫秒。时区只支持固定 UTC 偏移（分钟），不支持 IANA 规则或夏令时（DST）。

use crate::axis::{format_time_label, format_tooltip_time};
use crate::data::{Period, SymbolMeta};

/// 价格/小数允许的最大小数位（超出会被夹到该值）。
pub const MAX_PRICE_PRECISION: usize = 12;
/// 固定时区偏移允许的绝对值上限：14 小时 = 840 分钟。
const MAX_TIMEZONE_MINUTES: i32 = 840;
/// 每分钟的毫秒数。
const MS_PER_MINUTE: i64 = 60_000;

/// 固定 UTC 偏移时区；内部单位为分钟，东半球为正（UTC+8 为 `480`）。
///
/// 仅支持固定偏移，不处理 IANA 时区或夏令时（DST）切换；允许范围 `[-840, 840]`
/// 分钟（UTC-14..=UTC+14）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeZoneOffset(i32);

impl TimeZoneOffset {
    /// UTC 零偏移（`UTC`）。
    pub const UTC: Self = Self(0);

    /// 由分钟偏移构造时区（东为正）；超出 `[-840, 840]` 时返回 `None`。
    pub fn new(minutes: i32) -> Option<Self> {
        if (-MAX_TIMEZONE_MINUTES..=MAX_TIMEZONE_MINUTES).contains(&minutes) {
            Some(Self(minutes))
        } else {
            None
        }
    }

    /// 返回分钟偏移（东为正）。
    pub fn minutes(self) -> i32 {
        self.0
    }

    /// 返回用于显示/时区后缀的标签：`UTC`、`UTC+8`、`UTC+5:30`、`UTC-3` 等。
    pub fn label(self) -> String {
        if self.0 == 0 {
            return "UTC".to_owned();
        }
        let sign = if self.0 < 0 { '-' } else { '+' };
        let absolute = self.0.unsigned_abs();
        let hours = absolute / 60;
        let minutes = absolute % 60;
        if minutes == 0 {
            format!("UTC{sign}{hours}")
        } else {
            format!("UTC{sign}{hours}:{minutes:02}")
        }
    }
}

/// 展示格式化选项：价格精度、成交量精度、千分位、小数折叠、固定时区与 tooltip 时区后缀。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayOptions {
    /// symbol 价格精度；`None` 表示按刻度步长 / tooltip 数值自适应（2..=12），
    /// `Some` 时强制该小数位并夹到 `0..=MAX_PRICE_PRECISION`。
    pub price_precision: Option<u8>,
    /// 全局成交量精度；`None` 表示现有固定 2 位小数，`Some` 时强制该小数位并夹到
    /// `0..=MAX_PRICE_PRECISION`。
    pub volume_precision: Option<u8>,
    /// 是否在整数部分插入千分位 `,`（只影响整数部分）。
    pub group_thousands: bool,
    /// 是否折叠小数尾零与末尾小数点（如 `1,234.00 -> 1,234`）。
    pub trim_trailing_zeros: bool,
    /// 时间轴标签与 tooltip 使用的固定 UTC 偏移时区。
    pub timezone: TimeZoneOffset,
    /// tooltip 时间末尾是否追加时区标签（如 ` UTC+8`）。
    pub show_timezone_suffix: bool,
}

impl Default for DisplayOptions {
    fn default() -> Self {
        Self {
            price_precision: None,
            volume_precision: None,
            group_thousands: true,
            trim_trailing_zeros: true,
            timezone: TimeZoneOffset::UTC,
            show_timezone_suffix: false,
        }
    }
}

impl DisplayOptions {
    /// P0–P6 旧版行为：不分组、不折叠小数、UTC、无时区后缀、价格精度自适应。
    pub fn legacy() -> Self {
        Self {
            price_precision: None,
            volume_precision: None,
            group_thousands: false,
            trim_trailing_zeros: false,
            timezone: TimeZoneOffset::UTC,
            show_timezone_suffix: false,
        }
    }

    /// 按本选项格式化价格：精度取 `price_precision` 或按值自适应 2..=12。
    pub fn format_price(self, value: f64) -> String {
        format_price_with_options(value, &self)
    }

    /// 按本选项格式化成交量（精度取 `volume_precision`，缺省 2 位；受 group/trim
    /// 影响，不含 `Vol ` 前缀）。
    pub fn format_volume(self, value: f64) -> String {
        format_volume_with_options(value, &self)
    }

    /// 返回叠加标的元数据后的有效显示选项。
    ///
    /// 标的的价格/成交量精度优先于全局字段；标的字段为 `None` 时保留全局值，
    /// `meta` 为 `None` 时返回当前选项的副本。
    pub fn with_symbol_meta(self, meta: Option<&SymbolMeta>) -> Self {
        let Some(meta) = meta else {
            return self;
        };
        Self {
            price_precision: meta.price_precision.or(self.price_precision),
            volume_precision: meta.volume_precision.or(self.volume_precision),
            ..self
        }
    }

    /// 按本选项时区格式化 tooltip 时间（`YYYY-MM-DD HH:mm`），可选追加时区后缀。
    pub fn format_tooltip_time(self, ts_ms: i64) -> String {
        let base = format_tooltip_time_in_zone(ts_ms, self.timezone);
        if self.show_timezone_suffix {
            format!("{base} {}", self.timezone.label())
        } else {
            base
        }
    }
}

/// 固定小数位格式化数值：`-0.0`（及舍入到零的负数）归一为正零、可选千分位与尾零折叠。
///
/// `decimals` 会被夹到 `0..=MAX_PRICE_PRECISION`；非有限值返回 `NaN` / `inf` / `-inf`，
/// 不 panic。千分位只作用于整数部分；trim 只折叠小数尾零与末尾小数点。
pub fn format_decimal(
    value: f64,
    decimals: usize,
    group_thousands: bool,
    trim_trailing_zeros: bool,
) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-inf".to_owned()
        } else {
            "inf".to_owned()
        };
    }
    let decimals = decimals.min(MAX_PRICE_PRECISION);
    let normalized = if value == 0.0 { 0.0 } else { value };
    let raw = format!("{normalized:.decimals$}");
    let (negative, unsigned) = match raw.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, raw.as_str()),
    };
    let (integer_part, fraction_part) = match unsigned.split_once('.') {
        Some((integer, fraction)) => (integer, fraction),
        None => (unsigned, ""),
    };
    let all_zero = integer_part.chars().all(|digit| digit == '0')
        && fraction_part.chars().all(|digit| digit == '0');
    let negative = negative && !all_zero;

    let mut result = String::new();
    if negative {
        result.push('-');
    }
    if group_thousands {
        push_grouped_integer(&mut result, integer_part);
    } else {
        result.push_str(integer_part);
    }
    if !fraction_part.is_empty() {
        let fraction = if trim_trailing_zeros {
            fraction_part.trim_end_matches('0')
        } else {
            fraction_part
        };
        if !fraction.is_empty() {
            result.push('.');
            result.push_str(fraction);
        }
    }
    result
}

/// 把纯数字整数部分按每 3 位插入 `,` 后追加到 `out`。
fn push_grouped_integer(out: &mut String, digits: &str) {
    let length = digits.len();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (length - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
}

/// 大数缩写风格：国际千进位后缀或中文万进位后缀。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BigNumberStyle {
    /// 千/百万/十亿/万亿：后缀 K / M / B / T。
    International,
    /// 万/亿/万亿：后缀 万 / 亿 / 万亿。
    Chinese,
}

/// 按指定风格将大数缩写为带后缀的字符串，小数位夹到 `0..=MAX_PRICE_PRECISION`。
///
/// 低于最小档位或非有限值时不加后缀、不加千分位，固定保留 `decimals` 位小数；
/// 是否升档按四舍五入后的显示值判断，避免出现 `"1000.00K"` 这类应升未升的结果。
pub fn format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String {
    let decimals = usize::from(decimals).min(MAX_PRICE_PRECISION);
    // 档位按阈值从大到小排列，最高档固定在下标 0，升档即向 idx - 1 移动。
    let tiers: &[(f64, &str)] = match style {
        BigNumberStyle::International => &[(1e12, "T"), (1e9, "B"), (1e6, "M"), (1e3, "K")],
        BigNumberStyle::Chinese => &[(1e12, "万亿"), (1e8, "亿"), (1e4, "万")],
    };

    // inf 也满足 >= 阈值比较，非有限值必须提前短路，避免拼出 "infT" 之类后缀。
    if !value.is_finite() {
        return format_decimal(value, decimals, false, false);
    }

    let abs = value.abs();
    let Some(mut idx) = tiers.iter().position(|(threshold, _)| abs >= *threshold) else {
        // 低于最小档（含 ±0.0）不加后缀，统一走无千分位固定小数位格式化。
        return format_decimal(value, decimals, false, false);
    };

    loop {
        let threshold = tiers[idx].0;
        let formatted = format_decimal(value / threshold, decimals, false, false);
        if idx == 0 {
            // 已是最高档不再继续升档（如 1.5e15 -> "1500.00T"）。
            return format!("{formatted}{}", tiers[idx].1);
        }
        // 升档基数为相邻档位阈值之比（1000 或 10000）；用显示字符串解析回数值，
        // 保证升档判断与最终输出的四舍五入结果严格一致。
        let promotion_base = tiers[idx - 1].0 / threshold;
        let rounded_abs = formatted.parse::<f64>().map_or(0.0, f64::abs);
        if rounded_abs >= promotion_base {
            idx -= 1;
        } else {
            return format!("{formatted}{}", tiers[idx].1);
        }
    }
}

/// 价格自适应小数位：至少 2 位；绝对值小于 1 时按首位有效数字提高，最多 12 位。
fn adaptive_price_decimals(value: f64) -> usize {
    let absolute = value.abs();
    if absolute == 0.0 || absolute >= 1.0 || !absolute.is_finite() {
        return 2;
    }
    let exponent = (-absolute.log10()).ceil();
    if !exponent.is_finite() || exponent <= 0.0 {
        return 2;
    }
    (2usize.saturating_add(exponent as usize)).min(MAX_PRICE_PRECISION)
}

/// 按展示选项格式化价格：`price_precision` 为 `Some` 时强制该小数位（夹到 0..=12），
/// 否则沿用旧自适应规则；再按 `group_thousands` / `trim_trailing_zeros` 格式化。
pub fn format_price_with_options(value: f64, options: &DisplayOptions) -> String {
    let decimals = match options.price_precision {
        Some(precision) => usize::from(precision).min(MAX_PRICE_PRECISION),
        None => adaptive_price_decimals(value),
    };
    format_decimal(
        value,
        decimals,
        options.group_thousands,
        options.trim_trailing_zeros,
    )
}

/// 按展示选项格式化成交量：`volume_precision` 为 `Some` 时强制该小数位（夹到
/// `0..=MAX_PRICE_PRECISION`），否则沿用固定 2 位；受 `group_thousands` 与
/// `trim_trailing_zeros` 影响；`Vol ` 前缀由调用方拼接。
pub fn format_volume_with_options(value: f64, options: &DisplayOptions) -> String {
    let decimals = options
        .volume_precision
        .map(|precision| usize::from(precision).min(MAX_PRICE_PRECISION))
        .unwrap_or(2);
    format_decimal(
        value,
        decimals,
        options.group_thousands,
        options.trim_trailing_zeros,
    )
}

/// 按展示选项格式化涨跌幅百分比：正数带 `+`、负数带 `-`，负零/舍入到零归为
/// `+0...%`；精度取 `price_precision.unwrap_or(2)`（夹到 0..=12），并受
/// `group_thousands` / `trim_trailing_zeros` 影响。
pub fn format_change_percent_with_options(value: f64, options: &DisplayOptions) -> String {
    let decimals = options
        .price_precision
        .map(|precision| usize::from(precision).min(MAX_PRICE_PRECISION))
        .unwrap_or(2);
    let magnitude = format_decimal(
        value,
        decimals,
        options.group_thousands,
        options.trim_trailing_zeros,
    );
    if !value.is_finite() {
        return format!("{magnitude}%");
    }
    if magnitude.starts_with('-') {
        format!("{magnitude}%")
    } else {
        format!("+{magnitude}%")
    }
}

/// 把 UTC 毫秒时间戳偏移到给定时区（使用饱和加法，极值不 panic）。
fn shift_timestamp(ts_ms: i64, timezone: TimeZoneOffset) -> i64 {
    ts_ms.saturating_add(i64::from(timezone.minutes()) * MS_PER_MINUTE)
}

/// 按固定 UTC 偏移时区与 period 自适应格式格式化时间轴标签。
///
/// 偏移后的时间复用既有 UTC 规则：分钟/小时周期 `HH:mm`、`Day1` `MM-DD`、
/// `Week1`/`Month1` `YYYY-MM`、秒周期 `HH:mm:ss`、年周期 `YYYY`，以及自定义周期
/// 按单位对应的相同规则。只支持固定偏移，不处理 DST / IANA 规则。
pub fn format_time_label_in_zone(ts_ms: i64, period: Period, timezone: TimeZoneOffset) -> String {
    format_time_label(shift_timestamp(ts_ms, timezone), period)
}

/// 按固定 UTC 偏移时区把 UTC 毫秒时间戳格式化为 tooltip 时间 `YYYY-MM-DD HH:mm`。
///
/// 使用饱和加法偏移；只支持固定偏移，不处理 DST / IANA 规则；不追加时区后缀
/// （后缀由 [`DisplayOptions::format_tooltip_time`] 控制）。
pub fn format_tooltip_time_in_zone(ts_ms: i64, timezone: TimeZoneOffset) -> String {
    format_tooltip_time(shift_timestamp(ts_ms, timezone))
}
