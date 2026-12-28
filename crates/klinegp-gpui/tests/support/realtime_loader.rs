//! P46/P47 集成测试共用的可编排 `DataLoader` 假实现。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use async_channel::{Sender, bounded};
use klinegp_core::{
    BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse, RealtimeSink,
    RealtimeSubscribeFuture, RealtimeSubscription, SubscribeRequest,
};

/// `load` 的应答策略。
pub enum LoadReply {
    /// 立即返回给定结果。
    Ready(Result<LoadResponse, LoadError>),
    /// 挂起，直到测试调用 [`FakeRealtimeLoader::complete_load`]。
    Pending,
}

/// `subscribe` 的应答策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubscribeReply {
    /// 返回 `None`（不支持实时订阅）。
    Unsupported,
    /// 立即完成并返回可用的假订阅句柄。
    Ready,
    /// 立即以固定错误失败（`subscribe failed`，可重试）。
    Error,
    /// 挂起，直到测试调用 `complete_subscribe_ok` 或 `complete_subscribe_err`。
    Pending,
}

type LoadResult = Result<LoadResponse, LoadError>;
type SubscribeResult = Result<Box<dyn RealtimeSubscription>, LoadError>;

struct FakeRealtimeLoaderState {
    load_reply: LoadReply,
    subscribe_reply: SubscribeReply,
    load_requests: Vec<LoadRequest>,
    subscribe_requests: Vec<SubscribeRequest>,
    sinks: Vec<RealtimeSink>,
    pending_loads: VecDeque<Sender<LoadResult>>,
    pending_subscribes: VecDeque<Sender<SubscribeResult>>,
}

/// 可编排的 `DataLoader` 假实现：记录请求、按策略完成或挂起、保存每次订阅收到的 sink。
pub struct FakeRealtimeLoader {
    state: Mutex<FakeRealtimeLoaderState>,
    unsubscribe_count: Arc<AtomicUsize>,
    explicit_unsubscribe_count: Arc<AtomicUsize>,
}

impl FakeRealtimeLoader {
    /// 新建加载器：默认 load 挂起、subscribe 不支持；测试通过 setter 显式编排。
    pub fn new() -> Self {
        Self {
            state: Mutex::new(FakeRealtimeLoaderState {
                load_reply: LoadReply::Pending,
                subscribe_reply: SubscribeReply::Unsupported,
                load_requests: Vec::new(),
                subscribe_requests: Vec::new(),
                sinks: Vec::new(),
                pending_loads: VecDeque::new(),
                pending_subscribes: VecDeque::new(),
            }),
            unsubscribe_count: Arc::new(AtomicUsize::new(0)),
            explicit_unsubscribe_count: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn lock(&self) -> MutexGuard<'_, FakeRealtimeLoaderState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// 设置 `load` 的应答策略。
    pub fn set_load_reply(&self, reply: LoadReply) {
        self.lock().load_reply = reply;
    }

    /// 设置 `subscribe` 的应答策略。
    pub fn set_subscribe_reply(&self, reply: SubscribeReply) {
        self.lock().subscribe_reply = reply;
    }

    /// 已收到的 load 请求（按调用顺序）。
    pub fn load_requests(&self) -> Vec<LoadRequest> {
        self.lock().load_requests.clone()
    }

    /// 已收到的 subscribe 请求（按调用顺序）。
    pub fn subscribe_requests(&self) -> Vec<SubscribeRequest> {
        self.lock().subscribe_requests.clone()
    }

    /// 第 `index` 次 subscribe 收到的 sink 克隆。
    pub fn sink(&self, index: usize) -> RealtimeSink {
        self.lock()
            .sinks
            .get(index)
            .cloned()
            .expect("subscribe sink exists")
    }

    /// 丢弃全部已保存的 sink 克隆（关闭对应更新通道）。
    pub fn drop_sinks(&self) {
        self.lock().sinks.clear();
    }

    /// 累计订阅释放次数（`unsubscribe` 与 `Drop` 幂等计数，重复调用只计一次）。
    pub fn unsubscribe_count(&self) -> usize {
        self.unsubscribe_count.load(Ordering::SeqCst)
    }

    /// 仅统计显式 `RealtimeSubscription::unsubscribe` 调用（不含 `Drop` 清理），
    /// 用于区分迟到句柄是否被显式退订。
    pub fn explicit_unsubscribe_count(&self) -> usize {
        self.explicit_unsubscribe_count.load(Ordering::SeqCst)
    }

    /// 完成队首挂起的 load。
    pub fn complete_load(&self, result: LoadResult) {
        let sender = self
            .lock()
            .pending_loads
            .pop_front()
            .expect("pending load exists");
        let _ = sender.try_send(result);
    }

    /// 以可用的假订阅句柄完成队首挂起的 subscribe。
    pub fn complete_subscribe_ok(&self) {
        let subscription: Box<dyn RealtimeSubscription> = Box::new(FakeSubscription::new(
            Arc::clone(&self.unsubscribe_count),
            Arc::clone(&self.explicit_unsubscribe_count),
        ));
        let sender = self
            .lock()
            .pending_subscribes
            .pop_front()
            .expect("pending subscribe exists");
        let _ = sender.try_send(Ok(subscription));
    }

    /// 以指定错误完成队首挂起的 subscribe。
    pub fn complete_subscribe_err(&self, message: &str, retryable: bool) {
        let sender = self
            .lock()
            .pending_subscribes
            .pop_front()
            .expect("pending subscribe exists");
        let _ = sender.try_send(Err(LoadError::new(message, retryable)));
    }
}

impl Default for FakeRealtimeLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl DataLoader for FakeRealtimeLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<LoadResult> {
        let (reply, receiver) = {
            let mut state = self.lock();
            state.load_requests.push(req);
            match state.load_reply {
                LoadReply::Ready(ref result) => (Some(result.clone()), None),
                LoadReply::Pending => {
                    let (sender, receiver) = bounded::<LoadResult>(1);
                    state.pending_loads.push_back(sender);
                    (None, Some(receiver))
                }
            }
        };
        match (reply, receiver) {
            (Some(result), None) => Box::pin(async move { result }),
            (None, Some(receiver)) => Box::pin(async move {
                receiver
                    .recv()
                    .await
                    .unwrap_or_else(|_| Err(LoadError::new("fake load sender dropped", false)))
            }),
            _ => unreachable!("load reply shape mismatch"),
        }
    }

    fn subscribe(
        &self,
        req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        let reply = {
            let mut state = self.lock();
            state.subscribe_requests.push(req);
            state.sinks.push(sink);
            state.subscribe_reply
        };
        match reply {
            SubscribeReply::Unsupported => None,
            SubscribeReply::Error => Some(Box::pin(async {
                Err(LoadError::new("subscribe failed", true))
            })),
            SubscribeReply::Ready => {
                let subscription: Box<dyn RealtimeSubscription> = Box::new(FakeSubscription::new(
                    Arc::clone(&self.unsubscribe_count),
                    Arc::clone(&self.explicit_unsubscribe_count),
                ));
                Some(Box::pin(async move { Ok(subscription) }))
            }
            SubscribeReply::Pending => {
                let (sender, receiver) = bounded::<SubscribeResult>(1);
                self.lock().pending_subscribes.push_back(sender);
                Some(Box::pin(async move {
                    receiver.recv().await.unwrap_or_else(|_| {
                        Err(LoadError::new("fake subscribe sender dropped", false))
                    })
                }))
            }
        }
    }
}

/// 幂等的假订阅句柄：`unsubscribe()` 与 `Drop` 共享同一释放标志，只计一次。
pub struct FakeSubscription {
    unsubscribe_count: Arc<AtomicUsize>,
    explicit_unsubscribe_count: Arc<AtomicUsize>,
    active: AtomicBool,
}

impl FakeSubscription {
    /// 以共享的释放计数器创建仍处于活跃状态的订阅。
    pub fn new(
        unsubscribe_count: Arc<AtomicUsize>,
        explicit_unsubscribe_count: Arc<AtomicUsize>,
    ) -> Self {
        Self {
            unsubscribe_count,
            explicit_unsubscribe_count,
            active: AtomicBool::new(true),
        }
    }
}

impl RealtimeSubscription for FakeSubscription {
    fn unsubscribe(&self) {
        if self.active.swap(false, Ordering::SeqCst) {
            self.unsubscribe_count.fetch_add(1, Ordering::SeqCst);
            self.explicit_unsubscribe_count
                .fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl Drop for FakeSubscription {
    fn drop(&mut self) {
        if self.active.swap(false, Ordering::SeqCst) {
            self.unsubscribe_count.fetch_add(1, Ordering::SeqCst);
        }
    }
}
