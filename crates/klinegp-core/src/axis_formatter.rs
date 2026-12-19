//! 轴刻度标签的自定义格式化回调。
//!
//! 回调只替换展示文本，不改变刻度位置、范围、网格、十字光标或数据值；
//! 空/纯空白/含控制字符的回调结果回退到内置标签。

use std::fmt;
use std::sync::Arc;

use crate::data::Period;
use crate::format::TimeZoneOffset;
use crate::layout::{PaneId, YAxisId};
use crate::scale::PriceScaleMode;

/// 价格轴刻度标签回调的只读上下文。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PriceLabelContext {
    /// 刻度所属 pane。
    pub pane: PaneId,
    /// 刻度所属轴 id；空 `y_axes` 的隐式主轴为 `YAxisId::PRIMARY`。
    pub axis_id: YAxisId,
    /// 该轴最终采用的缩放模式（含主轴覆盖与降级结果）。
    pub mode: PriceScaleMode,
    /// 原始价格值；Percent 模式也传原始价格而非百分比。
    pub value: f64,
}

/// 时间轴刻度标签回调的只读上下文。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeLabelContext {
    /// 当前 Series 周期。
    pub period: Period,
    /// 该时间步长的全局 0 基 bar 下标。
    pub index: usize,
    /// 该刻度对应 bar 的 UTC 毫秒时间戳。
    pub timestamp_ms: i64,
    /// 当前展示选项使用的固定 UTC 偏移时区。
    pub timezone: TimeZoneOffset,
}

type PriceLabelFn = Arc<dyn Fn(PriceLabelContext, &str) -> String + Send + Sync>;
type TimeLabelFn = Arc<dyn Fn(TimeLabelContext, &str) -> String + Send + Sync>;

/// 可克隆的价格/时间轴标签格式化器集合。
///
/// 未设置的回调使用内置格式化标签；闭包通过 `Arc` 共享，相等性按指针身份比较。
/// `Debug` 只显示是否设置了价格/时间回调，不泄露闭包内部状态。
#[derive(Clone, Default)]
pub struct AxisTickFormatters {
    price: Option<PriceLabelFn>,
    time: Option<TimeLabelFn>,
}

impl AxisTickFormatters {
    /// 空格式化器：价格与时间标签都沿用内置文本。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置价格轴标签回调；回调参数为只读上下文与当前内置标签，返回替换文本。
    pub fn with_price<F>(mut self, formatter: F) -> Self
    where
        F: Fn(PriceLabelContext, &str) -> String + Send + Sync + 'static,
    {
        self.price = Some(Arc::new(formatter));
        self
    }

    /// 设置时间轴标签回调；回调参数为只读上下文与当前内置标签，返回替换文本。
    pub fn with_time<F>(mut self, formatter: F) -> Self
    where
        F: Fn(TimeLabelContext, &str) -> String + Send + Sync + 'static,
    {
        self.time = Some(Arc::new(formatter));
        self
    }

    /// 是否设置了价格回调。
    pub fn has_price(&self) -> bool {
        self.price.is_some()
    }

    /// 是否设置了时间回调。
    pub fn has_time(&self) -> bool {
        self.time.is_some()
    }

    /// 返回价格标签：未设置回调或输出为空/控制字符时回退到内置 `fallback`。
    pub fn format_price_label(&self, context: PriceLabelContext, fallback: &str) -> String {
        match self.price.as_ref() {
            Some(formatter) => clean_custom_label(formatter(context, fallback), fallback),
            None => fallback.to_owned(),
        }
    }

    /// 返回时间标签：未设置回调或输出为空/控制字符时回退到内置 `fallback`。
    pub fn format_time_label(&self, context: TimeLabelContext, fallback: &str) -> String {
        match self.time.as_ref() {
            Some(formatter) => clean_custom_label(formatter(context, fallback), fallback),
            None => fallback.to_owned(),
        }
    }
}

fn clean_custom_label(label: String, fallback: &str) -> String {
    if label.trim().is_empty() || label.chars().any(char::is_control) {
        fallback.to_owned()
    } else {
        label
    }
}

impl fmt::Debug for AxisTickFormatters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AxisTickFormatters")
            .field("price", &self.price.is_some())
            .field("time", &self.time.is_some())
            .finish()
    }
}

impl PartialEq for AxisTickFormatters {
    fn eq(&self, other: &Self) -> bool {
        let price_same = match (&self.price, &other.price) {
            (None, None) => true,
            (Some(left), Some(right)) => Arc::ptr_eq(left, right),
            _ => false,
        };
        let time_same = match (&self.time, &other.time) {
            (None, None) => true,
            (Some(left), Some(right)) => Arc::ptr_eq(left, right),
            _ => false,
        };
        price_same && time_same
    }
}

impl Eq for AxisTickFormatters {}
