//! 完整 bar 更新（`Series::apply_bar`）的结果与丢弃原因。

/// `Series::apply_bar` 的成功结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarOutcome {
    /// 同桶（同 ts）传入的完整 bar 全量替换当前 forming。
    UpdatedForming,
    /// 更晚 ts 的 bar 使旧 forming 原样收盘并成为新的 forming。
    RolledForming,
    /// 原本没有 forming，传入 bar 成为第一根 forming。
    StartedForming,
    /// bar 被丢弃，`Series` 状态不变。
    Dropped(BarDropReason),
}

/// 完整 bar 被 `Series::apply_bar` 丢弃的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarDropReason {
    /// bar 时间早于当前 forming 的桶起始时间（UTC 毫秒）。
    StaleLowerTs {
        /// 被丢弃 bar 的桶起始时间，UTC 毫秒。
        bar_ts: i64,
        /// 当前 forming 的桶起始时间，UTC 毫秒。
        forming_ts: i64,
    },
    /// 没有 forming，且 bar 时间不晚于最后一根 closed bar 的起始时间（UTC 毫秒）。
    AlreadyClosed {
        /// 被丢弃 bar 的桶起始时间，UTC 毫秒。
        bar_ts: i64,
        /// 最后一根 closed bar 的起始时间，UTC 毫秒。
        last_closed_ts: i64,
    },
}
