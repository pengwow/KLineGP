//! P5 数据加载抽象：请求/响应类型、`DataLoader` trait 与 generation 状态机。
//!
//! 本模块只依赖 `std`，不绑定任何异步运行时；异步由调用方驱动 `BoxFuture`。

mod controller;
mod realtime;
mod types;

pub use controller::DataLoaderController;
pub use realtime::{
    RealtimeBar, RealtimeSink, RealtimeSinkClosed, RealtimeSubscribeFuture, RealtimeSubscription,
    RealtimeUpdate, SubscribeRequest,
};
pub use types::{
    BoxFuture, DEFAULT_LOAD_LIMIT, DataLoader, LoadApply, LoadError, LoadKind, LoadRequest,
    LoadResponse, LoadStatus, RequestTicket,
};
