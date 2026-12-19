//! 十字光标 OHLC tooltip 的自定义内容回调。
//!
//! 回调只替换 tooltip 的行文本与行数，不改变十字线、轴气泡、命中 pane、数据或
//! 视口；返回空内容可隐藏 tooltip，非法行整体回退到内置七行。

use std::fmt;
use std::sync::Arc;

use crate::data::{Bar, Period, Series};
use crate::layout::PaneId;

/// 自定义 tooltip 最多保留的行数；超过时只取前这么多行。
pub const MAX_TOOLTIP_LINES: usize = 32;

/// OHLC tooltip 内容回调的只读上下文。
///
/// `bar` 是当前吸附 bar 的原始 OHLCV；`previous_close` 为前一根 bar 的收盘（若存在且
/// 有限）；`change_percent` 仅在涨跌幅可计算且有限时为 `Some`，与内置 `Chg` 行口径一致。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooltipContext {
    /// 命中的 pane；单 pane 构建器为 `PaneId(0)`。
    pub pane: PaneId,
    /// 当前吸附 bar 的 0 基数据下标。
    pub index: usize,
    /// 当前 Series 周期。
    pub period: Period,
    /// 当前吸附 bar。
    pub bar: Bar,
    /// 前一根 bar 的收盘价；`index == 0` 或前值非有限时为 `None`。
    pub previous_close: Option<f64>,
    /// 相对前收的涨跌百分比；无法计算或非有限时为 `None`。
    pub change_percent: Option<f64>,
}

impl TooltipContext {
    /// 由 Series、命中 pane 与数据下标构造上下文；越界返回 `None`。
    pub fn from_series(series: &Series, pane: PaneId, index: usize) -> Option<Self> {
        let bar = series.get(index)?;
        let previous_close = if index == 0 {
            None
        } else {
            series
                .get(index - 1)
                .map(|previous| previous.close)
                .filter(|close| close.is_finite())
        };
        let change_percent = previous_close.and_then(|previous| {
            if previous == 0.0 || !bar.close.is_finite() {
                None
            } else {
                let change = (bar.close - previous) / previous * 100.0;
                change.is_finite().then_some(change)
            }
        });
        Some(Self {
            pane,
            index,
            period: series.period(),
            bar,
            previous_close,
            change_percent,
        })
    }
}

type TooltipLinesFn = Arc<dyn Fn(TooltipContext, &[String]) -> Vec<String> + Send + Sync>;

/// 可克隆的 OHLC tooltip 行内容格式化器。
///
/// 未设置回调时使用内置七行；闭包通过 `Arc` 共享，相等性按指针身份比较。
/// `Debug` 只显示是否设置了回调，不泄露闭包内部状态。
#[derive(Clone, Default)]
pub struct TooltipFormatter {
    lines: Option<TooltipLinesFn>,
}

impl TooltipFormatter {
    /// 空格式化器：tooltip 沿用内置七行。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置 tooltip 行内容回调；参数为只读上下文与当前内置七行文本，返回替换行。
    ///
    /// 返回空 `Vec` 隐藏 tooltip；非空结果最多使用前 [`MAX_TOOLTIP_LINES`] 行。
    /// 保留的任一行纯空白或含控制字符（包括换行/制表符）时整体回退内置七行。
    pub fn with_lines<F>(mut self, formatter: F) -> Self
    where
        F: Fn(TooltipContext, &[String]) -> Vec<String> + Send + Sync + 'static,
    {
        self.lines = Some(Arc::new(formatter));
        self
    }

    /// 是否设置了自定义 tooltip 行回调。
    pub fn has_lines(&self) -> bool {
        self.lines.is_some()
    }

    /// 返回最终 tooltip 行。
    ///
    /// 未设置回调时复制 `fallback`；设置回调后按其规则清理/回退。传入的 `fallback`
    /// 不被修改，回调可将其用作保留部分字段的默认内容。
    pub fn format_lines(&self, context: TooltipContext, fallback: &[String]) -> Vec<String> {
        let Some(formatter) = self.lines.as_ref() else {
            return fallback.to_vec();
        };
        let mut lines = formatter(context, fallback);
        if lines.is_empty() {
            return lines;
        }
        if lines.len() > MAX_TOOLTIP_LINES {
            lines.truncate(MAX_TOOLTIP_LINES);
        }
        if lines
            .iter()
            .any(|line| line.trim().is_empty() || line.chars().any(char::is_control))
        {
            return fallback.to_vec();
        }
        lines
    }
}

impl fmt::Debug for TooltipFormatter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TooltipFormatter")
            .field("lines", &self.lines.is_some())
            .finish()
    }
}

impl PartialEq for TooltipFormatter {
    fn eq(&self, other: &Self) -> bool {
        match (&self.lines, &other.lines) {
            (None, None) => true,
            (Some(left), Some(right)) => Arc::ptr_eq(left, right),
            _ => false,
        }
    }
}

impl Eq for TooltipFormatter {}
