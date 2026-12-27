//! 加载请求、响应、错误、状态与 `DataLoader` trait 定义。

use std::future::Future;
use std::pin::Pin;

use crate::data::{Bar, Period, SymbolId};

use super::realtime::{RealtimeSink, RealtimeSubscribeFuture, SubscribeRequest};

/// 装箱的 `Send + 'static` 异步结果，用于屏蔽具体 future 类型（不依赖任何运行时）。
pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

/// `DataLoader::load` 的请求参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadRequest {
    /// 标的标识符。
    pub symbol: SymbolId,
    /// K 线周期。
    pub period: Period,
    /// 只请求该时间戳（UTC 毫秒）之前的 bar；`None` 表示最新一页。
    pub before_ts: Option<i64>,
    /// 本页最多请求的 bar 数量。
    pub limit: usize,
}

/// `DataLoader::load` 的成功响应。
#[derive(Clone, Debug, PartialEq)]
pub struct LoadResponse {
    /// 一页 bar（已收盘），按时间严格递增。
    pub bars: Vec<Bar>,
    /// 可选成交额列，必须与 `bars` 等长、每项有限非负；`None` 表示本页没有该列。
    ///
    /// 最新页提供该列时替换序列的成交额；按时间取子集的前插页会同步过滤此列。
    /// 若序列已有成交额而某页未提供，新前插的位置记为未知；不会把未知伪造成零。
    pub turnover: Option<Vec<f64>>,
    /// 是否还存在更早的历史数据可供继续向前翻页。
    pub has_more_older: bool,
}

impl LoadResponse {
    /// 构造不带成交额列的响应。
    pub fn new(bars: Vec<Bar>, has_more_older: bool) -> Self {
        Self {
            bars,
            turnover: None,
            has_more_older,
        }
    }
}

/// 加载失败的描述与是否可重试。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadError {
    /// 面向用户/日志的错误消息。
    pub message: String,
    /// 是否值得重试（例如网络超时可重试，数据不存在不可重试）。
    pub retryable: bool,
}

impl LoadError {
    /// 构造一个加载错误。
    pub fn new(message: impl Into<String>, retryable: bool) -> Self {
        Self {
            message: message.into(),
            retryable,
        }
    }
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for LoadError {}

/// 数据加载器抽象：由宿主实现（同步 fake、线程池或 UI 执行器均可）。
pub trait DataLoader: Send + Sync {
    /// 发起一次加载并返回延迟就绪的 future；调用方按返回的请求结果交回状态机。
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>;

    /// 发起实时订阅。
    ///
    /// 返回 `None` 表示该 loader 不支持实时订阅；返回 `Some(future)` 表示已受理异步订阅。
    /// future 成功后，宿主通过 sink 推送 Tick/Bar；失败时不得再向 sink 发送。
    fn subscribe(
        &self,
        req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        let _ = (req, sink);
        None
    }
}

/// 加载请求的类别：最新页替换或向前翻页。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadKind {
    /// 最新一页（替换整个序列）。
    Latest,
    /// 更早的一页（前插到序列头部）。
    Older,
}

/// 控制器当前的加载状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadStatus {
    /// 尚未发起过加载。
    Idle,
    /// 已发起请求，等待响应。
    Loading,
    /// 最近一次加载成功。
    Loaded,
    /// 最近一次加载失败。
    Error {
        /// 错误消息。
        message: String,
        /// 是否可重试。
        retryable: bool,
    },
}

impl LoadStatus {
    /// 当前是否为 `Loading`。
    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading)
    }

    /// 若为 `Error`，返回错误消息与是否可重试；否则返回 `None`。
    pub fn error(&self) -> Option<(&str, bool)> {
        match self {
            Self::Error { message, retryable } => Some((message.as_str(), *retryable)),
            Self::Idle | Self::Loading | Self::Loaded => None,
        }
    }
}

/// 一次请求的票据：包含 generation、类别与请求参数，用于把异步响应交回控制器。
#[derive(Clone, Debug, PartialEq)]
pub struct RequestTicket {
    /// 发起请求时的 generation；响应返回时必须匹配，否则整包丢弃。
    pub generation: u64,
    /// 请求类别（Latest / Older）。
    pub kind: LoadKind,
    /// 交给 `DataLoader::load` 的请求。
    pub request: LoadRequest,
}

/// `apply_latest` / `apply_older` 的应用结果，供调用方决定如何更新视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadApply {
    /// generation 不匹配：整包丢弃，不修改任何状态、标记或序列。
    Stale,
    /// generation 匹配但没有对应 in-flight 请求（重复/伪造响应）：无副作用。
    Ignored,
    /// 最新页成功替换了序列。
    Replaced {
        /// 响应给出的是否还有更早历史。
        has_more_older: bool,
    },
    /// 向前翻页成功；`count` 为实际前插的 bar 数量（可为 0）。
    Prepended {
        /// 实际前插数量。
        count: usize,
        /// 是否还有更早历史。
        has_more_older: bool,
    },
    /// 已进入 `Error` 状态。
    Failed {
        /// 本次失败是否可重试。
        retryable: bool,
    },
}

/// 默认每页加载数量。
pub const DEFAULT_LOAD_LIMIT: usize = 500;
