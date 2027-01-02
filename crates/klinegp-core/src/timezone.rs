//! 图表时区契约：每个时间戳独立解析偏移与标签。
//!
//! [`ChartTimeZone`] 是场景与格式化层共享的时区句柄：固定偏移直接复用
//! [`TimeZoneOffset`]，规则型时区由宿主通过 [`TimeZoneResolver`] 提供，并在每次
//! 格式化各自的时间戳时查询 `offset_at`/`label_at`，因此同一可见区间跨越夏令时
//! （DST）切换时，切换前后的刻度、气泡与 tooltip 各按自己的时间戳解析。
//!
//! 本模块不依赖任何日期库：默认构建只支持固定偏移，IANA 规则由宿主或 feature
//! 提供的 resolver 实现；时间戳单位始终是 UTC 毫秒。

#[cfg(feature = "iana-timezone")]
pub mod iana;

use crate::format::{TimeZoneOffset, format_tooltip_time_in_zone};
use std::fmt;
use std::sync::Arc;

/// 宿主提供的时区规则：按 UTC 毫秒时间戳解析固定偏移与显示标签。
///
/// 实现者必须保证 `offset_at` 对同一时间戳返回稳定结果；`label_at` 默认返回
/// 偏移标签（如 `UTC+8`），需要缩写或 IANA 名称时自行覆盖；`identifier` 返回
/// 可选的 IANA 标识（如 `America/New_York`）。
pub trait TimeZoneResolver: Send + Sync + 'static {
    /// 返回该 UTC 时间戳在该时区的固定偏移（东为正）。
    fn offset_at(&self, utc_ms: i64) -> TimeZoneOffset;

    /// 返回该 UTC 时间戳的显示标签；默认使用偏移标签。
    fn label_at(&self, utc_ms: i64) -> String {
        self.offset_at(utc_ms).label()
    }

    /// 返回可选的 IANA 时区标识。
    fn identifier(&self) -> Option<&str> {
        None
    }
}

/// 图表时区：固定偏移，或由宿主提供的逐时间戳规则解析器。
///
/// `Clone` 但非 `Copy`；相等性按语义比较——固定偏移按值，resolver 按
/// `Arc::ptr_eq`（同一 Arc 的克隆相等，不同实例不等），不同变体永不相等。
#[derive(Clone)]
pub struct ChartTimeZone(Inner);

#[derive(Clone)]
enum Inner {
    Fixed(TimeZoneOffset),
    Resolver(Arc<dyn TimeZoneResolver>),
}

impl ChartTimeZone {
    /// 由固定 UTC 偏移构造。
    pub fn fixed(offset: TimeZoneOffset) -> Self {
        Self(Inner::Fixed(offset))
    }

    /// 由宿主 resolver 构造，按时间戳逐点解析。
    pub fn resolver(resolver: Arc<dyn TimeZoneResolver>) -> Self {
        Self(Inner::Resolver(resolver))
    }

    /// 由 IANA 时区标识构造 resolver（需要 `iana-timezone` feature）。
    ///
    /// 空串或未知标识返回 [`iana::IanaTimeZoneError`]；成功时按逐时间戳规则解析。
    #[cfg(feature = "iana-timezone")]
    pub fn iana(identifier: &str) -> Result<Self, iana::IanaTimeZoneError> {
        Ok(Self::resolver(Arc::new(iana::IanaTimeZone::new(
            identifier,
        )?)))
    }

    /// 返回该 UTC 时间戳在该时区的固定偏移。
    pub fn offset_at(&self, utc_ms: i64) -> TimeZoneOffset {
        match &self.0 {
            Inner::Fixed(offset) => *offset,
            Inner::Resolver(resolver) => resolver.offset_at(utc_ms),
        }
    }

    /// 返回该 UTC 时间戳的显示标签：固定偏移用偏移标签，resolver 用其 `label_at`。
    pub fn label_at(&self, utc_ms: i64) -> String {
        match &self.0 {
            Inner::Fixed(offset) => offset.label(),
            Inner::Resolver(resolver) => resolver.label_at(utc_ms),
        }
    }

    /// 把 UTC 毫秒时间戳格式化为 `YYYY-MM-DD HH:mm`；`show_suffix` 为真时追加
    /// `" " + label_at(ts_ms)`。
    pub fn format_tooltip_time(&self, ts_ms: i64, show_suffix: bool) -> String {
        let mut text = format_tooltip_time_in_zone(ts_ms, self.offset_at(ts_ms));
        if show_suffix {
            text.push(' ');
            text.push_str(&self.label_at(ts_ms));
        }
        text
    }

    /// 固定偏移时区返回其偏移；resolver 返回 `None`。
    pub fn fixed_offset(&self) -> Option<TimeZoneOffset> {
        match &self.0 {
            Inner::Fixed(offset) => Some(*offset),
            Inner::Resolver(_) => None,
        }
    }

    /// 返回 resolver 的 IANA 标识；固定偏移或未提供标识时为 `None`。
    pub fn identifier(&self) -> Option<&str> {
        match &self.0 {
            Inner::Fixed(_) => None,
            Inner::Resolver(resolver) => resolver.identifier(),
        }
    }
}

impl Default for ChartTimeZone {
    fn default() -> Self {
        Self::fixed(TimeZoneOffset::UTC)
    }
}

impl PartialEq for ChartTimeZone {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Inner::Fixed(left), Inner::Fixed(right)) => left == right,
            (Inner::Resolver(left), Inner::Resolver(right)) => Arc::ptr_eq(left, right),
            _ => false,
        }
    }
}

impl fmt::Debug for ChartTimeZone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Inner::Fixed(offset) => f.debug_tuple("ChartTimeZone").field(offset).finish(),
            Inner::Resolver(_) => f.write_str("ChartTimeZone(resolver)"),
        }
    }
}
