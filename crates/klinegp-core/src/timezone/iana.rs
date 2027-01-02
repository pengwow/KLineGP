//! `iana-timezone` feature：基于 jiff 内置 tzdb 的 IANA 时区解析器。
//!
//! 解析器在构造时一次性校验并保存 `jiff::tz::TimeZone`，之后每次 `offset_at`
//! 只按 UTC 毫秒时间戳查询规则，不读系统时区/文档或当前时间。

use crate::format::TimeZoneOffset;
use crate::timezone::TimeZoneResolver;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use thiserror::Error;

/// 基于 IANA 规则（jiff 内置 tzdb）的逐时间戳时区解析器。
#[derive(Clone, Debug)]
pub struct IanaTimeZone {
    identifier: String,
    zone: TimeZone,
}

impl IanaTimeZone {
    /// 按 IANA 标识（如 `Asia/Shanghai`、`America/New_York`）构造解析器。
    ///
    /// 空串或未知标识返回 [`IanaTimeZoneError::UnknownIdentifier`]，不 panic。
    pub fn new(identifier: &str) -> Result<Self, IanaTimeZoneError> {
        match TimeZone::get(identifier) {
            Ok(zone) => Ok(Self {
                identifier: identifier.to_owned(),
                zone,
            }),
            Err(_) => Err(IanaTimeZoneError::UnknownIdentifier(identifier.to_owned())),
        }
    }

    /// 返回构造时保存的 IANA 标识。
    pub fn identifier(&self) -> &str {
        &self.identifier
    }
}

impl TimeZoneResolver for IanaTimeZone {
    fn offset_at(&self, utc_ms: i64) -> TimeZoneOffset {
        let Ok(timestamp) = Timestamp::from_millisecond(utc_ms) else {
            return TimeZoneOffset::UTC;
        };
        // 秒级余数向零截断（仅历史 LMT 偏移出现）；偏移构造越界时回退 UTC。
        let minutes = self.zone.to_offset(timestamp).seconds() / 60;
        TimeZoneOffset::new(minutes).unwrap_or(TimeZoneOffset::UTC)
    }

    fn identifier(&self) -> Option<&str> {
        Some(&self.identifier)
    }
}

/// IANA 时区标识解析错误。
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum IanaTimeZoneError {
    /// 空标识或未知 IANA 标识。
    #[error("unknown time zone identifier: {0}")]
    UnknownIdentifier(String),
}
