//! 集成测试共享辅助模块；被多个测试目标引用，并非每个目标都使用全部辅助。
#![allow(dead_code)]

pub mod realtime_loader;

use gpui::Subscription;

/// 观察目标 View 的 `notify` 次数；`_sub` 持有观察订阅。
pub struct NotifyCounter {
    /// 已累计的通知次数。
    pub count: usize,
    /// 观察订阅；离开作用域即停止计数。
    pub _sub: Option<Subscription>,
}

impl NotifyCounter {
    /// 当前累计的通知次数。
    pub fn count(&self) -> usize {
        self.count
    }
}
