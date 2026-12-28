//! 实时订阅的公开状态与内部订阅句柄守卫。

use klinegp_core::RealtimeSubscription;

/// 手动实时订阅会话的当前状态。
///
/// 由 [`crate::KLineChartView::realtime_status`] 读取；变化通过
/// [`crate::ChartEvent::RealtimeStatusChanged`] 通知宿主。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RealtimeStatus {
    /// 当前没有实时订阅（初始状态、已停止，或已被加载/替换数据清理）。
    Idle,
    /// 当前加载器不支持实时订阅（`DataLoader::subscribe` 返回 `None`）。
    Unsupported,
    /// 订阅请求已受理，正在等待 `DataLoader::subscribe` 返回的 future 完成。
    Subscribing,
    /// 订阅已建立，可经 loader 提供的 sink 接收实时更新。
    Subscribed,
    /// 订阅失败或实时更新通道已关闭。
    Error {
        /// 面向用户/日志的错误消息。
        message: String,
        /// 是否值得重新发起订阅。
        retryable: bool,
    },
}

/// 订阅 future 成功后对句柄的所有权守卫。
///
/// 句柄未被 View 接管（例如 epoch 已过期或 View 已释放）时，在 `Drop` 中立即退订。
pub(crate) struct SubscriptionGuard(pub(crate) Option<Box<dyn RealtimeSubscription>>);

impl SubscriptionGuard {
    /// 接管一个刚成功返回的订阅句柄。
    pub(crate) fn new(subscription: Box<dyn RealtimeSubscription>) -> Self {
        Self(Some(subscription))
    }

    /// 取出句柄交给 View；之后本守卫不再负责退订。
    pub(crate) fn take(&mut self) -> Option<Box<dyn RealtimeSubscription>> {
        self.0.take()
    }
}

impl Drop for SubscriptionGuard {
    fn drop(&mut self) {
        if let Some(subscription) = self.0.take() {
            subscription.unsubscribe();
        }
    }
}
