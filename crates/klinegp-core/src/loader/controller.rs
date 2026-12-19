//! `DataLoaderController`：generation 计数、in-flight 去重与响应校验的纯状态机。

use super::types::{
    DEFAULT_LOAD_LIMIT, LoadApply, LoadError, LoadKind, LoadRequest, LoadResponse, LoadStatus,
    RequestTicket,
};
use crate::data::{Bar, Period, Series, SymbolId};

/// 数据加载控制器：维护 symbol/period、generation、加载状态与 in-flight 标记。
///
/// 控制器不持有 `Series`，由调用方在 apply/request/retry 时传入；也不驱动异步任务，
/// 调用方拿着返回的 `RequestTicket` 发起请求，再按 `ticket.generation` 交回响应。
/// generation 不匹配的响应整包丢弃，保证切换 symbol/period 后的旧请求不会闪回。
pub struct DataLoaderController {
    symbol: SymbolId,
    period: Period,
    page_size: usize,
    generation: u64,
    status: LoadStatus,
    has_more_older: bool,
    latest_in_flight: bool,
    older_in_flight: bool,
    failed_kind: Option<LoadKind>,
}

impl DataLoaderController {
    /// 创建控制器：`page_size == 0` 时回退到 [`DEFAULT_LOAD_LIMIT`]；初始 `Idle`、
    /// generation 为 0、没有 in-flight 请求。
    pub fn new(symbol: SymbolId, period: Period, page_size: usize) -> Self {
        Self {
            symbol,
            period,
            page_size: if page_size == 0 {
                DEFAULT_LOAD_LIMIT
            } else {
                page_size
            },
            generation: 0,
            status: LoadStatus::Idle,
            has_more_older: false,
            latest_in_flight: false,
            older_in_flight: false,
            failed_kind: None,
        }
    }

    /// 当前标的。
    pub fn symbol(&self) -> &SymbolId {
        &self.symbol
    }

    /// 当前周期。
    pub fn period(&self) -> Period {
        self.period
    }

    /// 实际使用的每页数量（`0` 已在构造时替换为默认值）。
    pub fn page_size(&self) -> usize {
        self.page_size
    }

    /// 当前 generation；每次 `refresh` / `switch` / Latest 重试都会递增。
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// 当前加载状态。
    pub fn status(&self) -> &LoadStatus {
        &self.status
    }

    /// 当前是否还有更早历史可向前翻页。
    pub fn has_more_older(&self) -> bool {
        self.has_more_older
    }

    /// 是否有最新页请求正在等待响应。
    pub fn is_loading_latest(&self) -> bool {
        self.latest_in_flight
    }

    /// 是否有向前翻页请求正在等待响应。
    pub fn is_loading_older(&self) -> bool {
        self.older_in_flight
    }

    /// 构造最新页请求票：`before_ts = None`、`limit = page_size`。
    fn latest_ticket(&self) -> RequestTicket {
        RequestTicket {
            generation: self.generation,
            kind: LoadKind::Latest,
            request: LoadRequest {
                symbol: self.symbol.clone(),
                period: self.period,
                before_ts: None,
                limit: self.page_size,
            },
        }
    }

    /// 构造向前翻页请求票：`before_ts = Some(oldest_ts)`、`limit = page_size`。
    fn older_ticket(&self, oldest_ts: i64) -> RequestTicket {
        RequestTicket {
            generation: self.generation,
            kind: LoadKind::Older,
            request: LoadRequest {
                symbol: self.symbol.clone(),
                period: self.period,
                before_ts: Some(oldest_ts),
                limit: self.page_size,
            },
        }
    }

    /// 显式刷新最新页（也用于首次加载与 Latest 重试路径）。
    ///
    /// generation 递增 1、状态置为 `Loading`、清空 in-flight 与失败来源；不修改调用方
    /// 的 `Series`（是否清空由调用方决定）。返回 Latest ticket 并置 latest in-flight。
    pub fn refresh(&mut self) -> RequestTicket {
        self.generation = self.generation.wrapping_add(1);
        self.status = LoadStatus::Loading;
        self.latest_in_flight = true;
        self.older_in_flight = false;
        self.failed_kind = None;
        self.latest_ticket()
    }

    /// 切换 symbol/period。无论是否与当前相同都递增 generation。
    ///
    /// 更新 symbol/period、状态置为 `Loading`、`has_more_older = false`、清空 in-flight
    /// 与失败来源，返回 Latest ticket 并置 latest in-flight。调用方负责立刻清空
    /// `Series` 并重置视口。
    pub fn switch(&mut self, symbol: SymbolId, period: Period) -> RequestTicket {
        self.generation = self.generation.wrapping_add(1);
        self.symbol = symbol;
        self.period = period;
        self.status = LoadStatus::Loading;
        self.has_more_older = false;
        self.latest_in_flight = true;
        self.older_in_flight = false;
        self.failed_kind = None;
        self.latest_ticket()
    }

    /// 在外部直接替换数据后重置控制器（回到 `Idle`，不主动发起请求）。
    ///
    /// generation 继续 `wrapping_add(1)` 而**不复位为 0**：此前任何 in-flight 的
    /// Latest/Older ticket 都来自旧 generation，即使调用方随后立刻 `refresh`/`retry`
    /// 让 generation 继续增长，旧响应也永远不会与新会话的 generation 重合。
    /// 更新 symbol/period、清空 `has_more_older` 与 in-flight/失败来源；`page_size` 保留。
    /// 返回新的 generation。
    pub fn reset(&mut self, symbol: SymbolId, period: Period) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.symbol = symbol;
        self.period = period;
        self.status = LoadStatus::Idle;
        self.has_more_older = false;
        self.latest_in_flight = false;
        self.older_in_flight = false;
        self.failed_kind = None;
        self.generation
    }

    /// 请求向前翻页一页。
    ///
    /// 仅当状态为 `Loaded`、还有更早历史、没有 older 请求在途且序列非空时返回
    /// `Some(ticket)` 并置 older in-flight；否则返回 `None`（不重复请求）。
    pub fn request_older(&mut self, series: &Series) -> Option<RequestTicket> {
        if self.status != LoadStatus::Loaded || !self.has_more_older || self.older_in_flight {
            return None;
        }
        let oldest = series.get(0)?.ts;
        self.older_in_flight = true;
        Some(self.older_ticket(oldest))
    }

    /// 错误重试：仅当状态为可重试的 `Error` 时返回 `Some(ticket)`，否则返回 `None`
    /// 且状态不变。
    ///
    /// 失败来源为 Latest（或没有记录）时 generation 递增并返回 Latest ticket；失败来源
    /// 为 Older 时保持 generation：仍有最老 bar 且 `has_more_older` 则返回 Older ticket，
    /// 否则退化为 Latest（generation 递增）。
    pub fn retry(&mut self, series: &Series) -> Option<RequestTicket> {
        let LoadStatus::Error { retryable, .. } = self.status else {
            return None;
        };
        if !retryable {
            return None;
        }
        if self.failed_kind == Some(LoadKind::Older)
            && self.has_more_older
            && let Some(oldest) = series.get(0).map(|bar| bar.ts)
        {
            self.status = LoadStatus::Loading;
            self.older_in_flight = true;
            self.latest_in_flight = false;
            self.failed_kind = None;
            return Some(self.older_ticket(oldest));
        }
        self.generation = self.generation.wrapping_add(1);
        self.status = LoadStatus::Loading;
        self.latest_in_flight = true;
        self.older_in_flight = false;
        self.failed_kind = None;
        Some(self.latest_ticket())
    }

    /// 应用最新页响应。
    ///
    /// generation 不匹配时返回 `Stale` 且完全不改状态/标记/序列；匹配但没有 latest
    /// in-flight 时返回 `Ignored`。成功响应会校验并用当前 symbol/period 构造新序列
    /// 整体替换 `*series`；`LoadResponse::turnover` 为 `Some` 时同时校验并替换成交额列，
    /// 为 `None` 时新序列没有成交额。失败或非法响应进入 `Error` 且不修改 `*series`。
    pub fn apply_latest(
        &mut self,
        generation: u64,
        result: Result<LoadResponse, LoadError>,
        series: &mut Series,
    ) -> LoadApply {
        if generation != self.generation {
            return LoadApply::Stale;
        }
        if !self.latest_in_flight {
            return LoadApply::Ignored;
        }

        match result {
            Ok(response) => {
                let LoadResponse {
                    bars,
                    turnover,
                    has_more_older,
                } = response;
                let replacement = match turnover {
                    Some(turnover) => Series::from_closed_with_turnover(
                        self.symbol.clone(),
                        self.period,
                        bars,
                        turnover,
                    ),
                    None => Series::from_closed(self.symbol.clone(), self.period, bars),
                };
                match replacement {
                    Ok(replacement) => {
                        *series = replacement;
                        self.status = LoadStatus::Loaded;
                        self.has_more_older = has_more_older;
                        self.latest_in_flight = false;
                        self.older_in_flight = false;
                        self.failed_kind = None;
                        LoadApply::Replaced { has_more_older }
                    }
                    Err(error) => {
                        let message = format!("invalid latest response: {error}");
                        self.fail_latest(message, true);
                        LoadApply::Failed { retryable: true }
                    }
                }
            }
            Err(error) => {
                let LoadError { message, retryable } = error;
                self.fail_latest(message, retryable);
                LoadApply::Failed { retryable }
            }
        }
    }

    /// 记录最新页失败：进入 `Error`、清 latest in-flight、标记失败来源为 Latest。
    fn fail_latest(&mut self, message: String, retryable: bool) {
        self.status = LoadStatus::Error { message, retryable };
        self.latest_in_flight = false;
        self.failed_kind = Some(LoadKind::Latest);
    }

    /// 应用向前翻页响应。
    ///
    /// generation 不匹配时返回 `Stale` 且无任何副作用；匹配但没有 older in-flight
    /// 时返回 `Ignored`。成功响应只保留 `ts < 最老 bar.ts` 的 bars 并校验其合法性与
    /// 严格递增；若响应带成交额，先要求其与整页 bars 等长并与 bars 同步过滤，再校验
    /// 保留前缀的值。`k > 0` 时把 bars 与可用成交额原子前插（响应不带列但序列已有列时
    /// 新前缀记为未知），`k == 0` 时不前插且 `has_more_older = false`。失败或非法响应
    /// 进入 `Error` 且不修改序列。
    pub fn apply_older(
        &mut self,
        generation: u64,
        result: Result<LoadResponse, LoadError>,
        series: &mut Series,
    ) -> LoadApply {
        if generation != self.generation {
            return LoadApply::Stale;
        }
        if !self.older_in_flight {
            return LoadApply::Ignored;
        }

        match result {
            Err(error) => {
                let LoadError { message, retryable } = error;
                self.fail_older(message, retryable);
                LoadApply::Failed { retryable }
            }
            Ok(response) => {
                let LoadResponse {
                    bars,
                    turnover,
                    has_more_older,
                } = response;
                if let Some(turnover) = &turnover
                    && turnover.len() != bars.len()
                {
                    self.fail_older(
                        format!(
                            "invalid older response: turnover length mismatch: expected {}, got {}",
                            bars.len(),
                            turnover.len()
                        ),
                        true,
                    );
                    return LoadApply::Failed { retryable: true };
                }
                let Some(oldest) = series.get(0).map(|bar| bar.ts) else {
                    self.fail_older(
                        "invalid older response: series has no bars".to_owned(),
                        true,
                    );
                    return LoadApply::Failed { retryable: true };
                };
                let mut accepted = Vec::new();
                let mut accepted_turnover = Vec::new();
                for (index, bar) in bars.into_iter().enumerate() {
                    if bar.ts < oldest {
                        if let Some(turnover) = &turnover {
                            accepted_turnover.push(turnover[index]);
                        }
                        accepted.push(bar);
                    }
                }
                if let Err(message) = validate_older_bars(&accepted) {
                    self.fail_older(message, true);
                    return LoadApply::Failed { retryable: true };
                }
                if accepted.is_empty() {
                    self.status = LoadStatus::Loaded;
                    self.has_more_older = false;
                    self.older_in_flight = false;
                    self.failed_kind = None;
                    return LoadApply::Prepended {
                        count: 0,
                        has_more_older: false,
                    };
                }
                let prepend_result = if turnover.is_some() {
                    series.prepend_closed_with_turnover(accepted, accepted_turnover)
                } else {
                    series.prepend_closed(accepted)
                };
                match prepend_result {
                    Ok(count) => {
                        self.status = LoadStatus::Loaded;
                        self.has_more_older = has_more_older;
                        self.older_in_flight = false;
                        self.failed_kind = None;
                        LoadApply::Prepended {
                            count,
                            has_more_older,
                        }
                    }
                    Err(error) => {
                        let message = format!("invalid older response: {error}");
                        self.fail_older(message, true);
                        LoadApply::Failed { retryable: true }
                    }
                }
            }
        }
    }

    /// 记录向前翻页失败：进入 `Error`、清 older in-flight、标记失败来源为 Older；
    /// `has_more_older` 保持原值以便重试。
    fn fail_older(&mut self, message: String, retryable: bool) {
        self.status = LoadStatus::Error { message, retryable };
        self.older_in_flight = false;
        self.failed_kind = Some(LoadKind::Older);
    }
}

/// 校验保留的 older bars：每根 `Bar::validate` 且 ts 严格递增。
fn validate_older_bars(bars: &[Bar]) -> Result<(), String> {
    let mut previous: Option<i64> = None;
    for (index, bar) in bars.iter().enumerate() {
        bar.validate()
            .map_err(|error| format!("invalid older response: bar {index}: {error}"))?;
        if let Some(previous) = previous
            && bar.ts <= previous
        {
            return Err(format!(
                "invalid older response: non-increasing timestamp at bar {index}: previous {previous}, got {}",
                bar.ts
            ));
        }
        previous = Some(bar.ts);
    }
    Ok(())
}
