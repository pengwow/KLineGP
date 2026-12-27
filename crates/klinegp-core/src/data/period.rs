//! K 线周期、单位与自定义跨度。

use serde::{Deserialize, Serialize};

/// K 线周期。`Series` 只存它用于展示与请求语义，不做 tick 到 bar 的桶对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Period {
    /// 1 分钟。
    Min1,
    /// 5 分钟。
    Min5,
    /// 15 分钟。
    Min15,
    /// 30 分钟。
    Min30,
    /// 1 小时。
    Hour1,
    /// 4 小时。
    Hour4,
    /// 1 日。
    Day1,
    /// 1 周。
    Week1,
    /// 1 月。
    Month1,
    /// 1 秒。
    Second1,
    /// 5 秒。
    Second5,
    /// 15 秒。
    Second15,
    /// 30 秒。
    Second30,
    /// 1 年。
    Year1,
    /// 任意正整数跨度与单位组合。
    Custom(PeriodSpec),
}

/// 自定义周期的单位与跨度。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PeriodSpec {
    /// 时间单位。
    pub unit: PeriodUnit,
    /// 单位个数；调用方应使用大于等于 1 的跨度。
    pub span: u32,
}

/// 自定义周期的时间单位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PeriodUnit {
    /// 秒。
    Second,
    /// 分钟。
    Minute,
    /// 小时。
    Hour,
    /// 日。
    Day,
    /// 周。
    Week,
    /// 月。
    Month,
    /// 年。
    Year,
}

impl PeriodUnit {
    fn fixed_nominal_ms(self) -> Option<i64> {
        match self {
            Self::Second => Some(1_000),
            Self::Minute => Some(60_000),
            Self::Hour => Some(3_600_000),
            Self::Day => Some(86_400_000),
            Self::Week | Self::Month | Self::Year => None,
        }
    }

    fn suffix(self) -> char {
        match self {
            Self::Second => 's',
            Self::Minute => 'm',
            Self::Hour => 'h',
            Self::Day => 'd',
            Self::Week => 'w',
            Self::Month => 'M',
            Self::Year => 'Y',
        }
    }
}

impl Period {
    /// 固定长度周期的名义毫秒数。
    ///
    /// 秒、分钟、小时与日周期返回固定毫秒数；周、月、年以及 `Custom` 中的周、月、年
    /// 单位长度随日历变化，返回 `None`。`Custom` 的固定单位在跨度为 0 或乘法溢出时
    /// 也返回 `None`。
    pub fn nominal_ms(self) -> Option<i64> {
        match self {
            Self::Min1 => Some(60_000),
            Self::Min5 => Some(300_000),
            Self::Min15 => Some(900_000),
            Self::Min30 => Some(1_800_000),
            Self::Hour1 => Some(3_600_000),
            Self::Hour4 => Some(14_400_000),
            Self::Day1 => Some(86_400_000),
            Self::Second1 => Some(1_000),
            Self::Second5 => Some(5_000),
            Self::Second15 => Some(15_000),
            Self::Second30 => Some(30_000),
            Self::Week1 | Self::Month1 | Self::Year1 => None,
            Self::Custom(spec) if spec.span == 0 => None,
            Self::Custom(spec) => spec
                .unit
                .fixed_nominal_ms()
                .and_then(|unit_ms| unit_ms.checked_mul(i64::from(spec.span))),
        }
    }

    /// 是否为日内周期。
    ///
    /// 秒、分钟与小时周期为真，日为假；`Custom` 仅在跨度大于 0 且单位为秒、分钟或
    /// 小时时为真。
    pub fn is_intraday(self) -> bool {
        match self {
            Self::Min1
            | Self::Min5
            | Self::Min15
            | Self::Min30
            | Self::Hour1
            | Self::Hour4
            | Self::Second1
            | Self::Second5
            | Self::Second15
            | Self::Second30 => true,
            Self::Day1 | Self::Week1 | Self::Month1 | Self::Year1 => false,
            Self::Custom(spec) => {
                spec.span >= 1
                    && matches!(
                        spec.unit,
                        PeriodUnit::Second | PeriodUnit::Minute | PeriodUnit::Hour
                    )
            }
        }
    }

    /// 周期的短标签：分钟 `m`、月 `M`、秒 `s`、年 `Y`，如 `1h`、`15s`、`3M`、`2Y`。
    pub fn label(self) -> String {
        match self {
            Self::Min1 => "1m".to_owned(),
            Self::Min5 => "5m".to_owned(),
            Self::Min15 => "15m".to_owned(),
            Self::Min30 => "30m".to_owned(),
            Self::Hour1 => "1h".to_owned(),
            Self::Hour4 => "4h".to_owned(),
            Self::Day1 => "1d".to_owned(),
            Self::Week1 => "1w".to_owned(),
            Self::Month1 => "1M".to_owned(),
            Self::Second1 => "1s".to_owned(),
            Self::Second5 => "5s".to_owned(),
            Self::Second15 => "15s".to_owned(),
            Self::Second30 => "30s".to_owned(),
            Self::Year1 => "1Y".to_owned(),
            Self::Custom(spec) => format!("{}{}", spec.span, spec.unit.suffix()),
        }
    }
}
