//! 实时订阅的公开契约：请求、更新、发送端与订阅句柄类型。

use std::sync::Arc;

use thiserror::Error;

use crate::data::{Bar, Period, SymbolId, Tick};
use crate::loader::types::{BoxFuture, LoadError};

/// `DataLoader::subscribe` 的请求参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubscribeRequest {
    /// 标的标识符。
    pub symbol: SymbolId,
    /// K 线周期。
    pub period: Period,
}

/// 一根来自实时源的完整 bar；`turnover` 为 `None` 时保持当前 forming 的成交额位置不变。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RealtimeBar {
    /// 实时推送的完整 bar。
    pub bar: Bar,
    /// 可选成交额列的值。
    pub turnover: Option<f64>,
}

/// 实时源推送的增量更新。
#[derive(Clone, Debug, PartialEq)]
pub enum RealtimeUpdate {
    /// 对齐到 bar 桶的行情增量 tick。
    Tick(Tick),
    /// 完整 bar 更新。
    Bar(RealtimeBar),
}

/// 库产生的线程安全发送端；宿主在订阅回调线程调用 `send`，不阻塞等待 UI。
#[derive(Clone)]
pub struct RealtimeSink {
    callback: Arc<dyn Fn(RealtimeUpdate) -> Result<(), RealtimeSinkClosed> + Send + Sync>,
}

impl RealtimeSink {
    /// 用回调构造发送端；回调在 `send` 的调用线程执行。
    pub fn new<F>(f: F) -> Self
    where
        F: Fn(RealtimeUpdate) -> Result<(), RealtimeSinkClosed> + Send + Sync + 'static,
    {
        Self {
            callback: Arc::new(f),
        }
    }

    /// 发送一条更新；回调返回错误时原样返回。
    pub fn send(&self, update: RealtimeUpdate) -> Result<(), RealtimeSinkClosed> {
        (self.callback)(update)
    }
}

/// 实时发送端已关闭（订阅已停止或被替换）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("realtime sink is closed")]
pub struct RealtimeSinkClosed;

/// 订阅句柄；`unsubscribe` 必须幂等、可从任意线程调用、不得阻塞等待网络 IO。
pub trait RealtimeSubscription: Send + Sync {
    /// 停止订阅并释放底层资源。
    fn unsubscribe(&self);
}

/// `DataLoader::subscribe` 返回的异步订阅结果。
pub type RealtimeSubscribeFuture = BoxFuture<Result<Box<dyn RealtimeSubscription>, LoadError>>;
