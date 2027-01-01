//! `ChartLinkGroup`：GPUI 多视图联动的共享句柄、成员表与主 pane 时间窗口同步。
//!
//! 组内只保存 `WeakEntity<KLineChartView>`，不延长视图生命周期；已释放成员在下一次
//! 成员操作或同步前惰性清理。`sync_from` 在更新任何对端前先快照成员并释放组内部
//! `RefCell` 借用；`syncing` 守卫（RAII，panic/unwind 也复位）阻止联动应用回灌。

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AppContext, EntityId, WeakEntity};
use klinegp_core::{MAX_BAR_WIDTH, MIN_BAR_WIDTH, Rect, Series, Viewport, x_to_index};

use crate::view::KLineChartView;

/// 组内共享状态；`syncing` 为同步入口的防回灌守卫（同步轮次期间为 true）。
struct LinkGroupInner {
    members: Vec<WeakEntity<KLineChartView>>,
    syncing: bool,
}

/// 源视图共享给对端的十字光标：吸附 bar 的起始时间与源 plot 内归一化 y 比例。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CrosshairShare {
    /// 源十字光标吸附 bar 的 `ts`（UTC 毫秒）。
    pub time_ms: f64,
    /// 源 plot 内归一化 y 比例，已 clamp 到 `[0, 1]`。
    pub y_ratio: f64,
}

/// 源视图主 pane 的可见时间窗口（UTC 毫秒）与十字光标快照，联动的换算基准。
///
/// 只有源主 pane plot 有效且时间窗口可换算时才存在；`crosshair` 为 `None` 表示源当前
/// 没有十字光标，对端应清除自己的十字光标。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LinkViewState {
    pub time_window: (f64, f64),
    pub crosshair: Option<CrosshairShare>,
}

/// 在 `series` 中定位包含 `time_ms` 的 bar：满足 `ts_i <= time_ms` 的最大下标 `i`。
///
/// 时间落在 `[ts_i, ts_{i+1})` 内或最后一根及其之后；`time_ms` 早于首根 `ts`、序列为空
/// 或 `time_ms` 非有限时返回 `None`。二分查找，O(log n)。
pub(crate) fn containing_bar_index(series: &Series, time_ms: f64) -> Option<usize> {
    if !time_ms.is_finite() || series.is_empty() {
        return None;
    }
    // 找第一个 `ts > time_ms` 的下标；它前一个就是满足 `ts_i <= time_ms` 的最大下标。
    let mut low = 0usize;
    let mut high = series.len();
    while low < high {
        let mid = low + (high - low) / 2;
        let ts = series.get(mid)?.ts as f64;
        if ts <= time_ms {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    // `then_some` evaluates its argument eagerly, so the `low == 0` case must not subtract.
    if low > 0 { Some(low - 1) } else { None }
}

/// 源 plot 内 y 坐标 → 归一化 y 比例（clamp 到 `[0, 1]`）。
///
/// plot 无效（含高度非正/非有限）或 `y` 非有限时返回 `None`（调用方视为无有效十字光标）。
pub(crate) fn crosshair_y_ratio(plot: Rect, y: f64) -> Option<f64> {
    if !plot.is_valid() || !y.is_finite() {
        return None;
    }
    let ratio = ((y - plot.top()) / plot.height).clamp(0.0, 1.0);
    ratio.is_finite().then_some(ratio)
}

/// 源归一化 y 比例 → 目标 plot 内 y 坐标：`plot.top() + y_ratio * plot.height`。
///
/// plot 无效或比例/y 非有限时返回 `None`（对端清除十字光标）。
pub(crate) fn mapped_crosshair_y(plot: Rect, y_ratio: f64) -> Option<f64> {
    if !plot.is_valid() || !y_ratio.is_finite() {
        return None;
    }
    let y = plot.top() + y_ratio * plot.height;
    y.is_finite().then_some(y)
}

/// 用 `series` 与 `plot` 把 `viewport` 的左右边界换算为可见时间窗口 `(t_left, t_right)`。
///
/// 左右边界先经 `x_to_index` 取连续索引，再用 `float_index_to_time` 映射为时间；要求
/// plot 有效、序列非空、viewport 可换算、结果有限且 `t_right > t_left`，否则返回 `None`。
pub(crate) fn time_window_from_viewport(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
) -> Option<(f64, f64)> {
    if !plot.is_valid() || series.is_empty() {
        return None;
    }
    if !viewport.right.is_finite() || !viewport.bar_width.is_finite() || viewport.bar_width <= 0.0 {
        return None;
    }
    let left_index = x_to_index(viewport, plot.left(), plot);
    let right_index = x_to_index(viewport, plot.right(), plot);
    let t_left = series.float_index_to_time(left_index)?;
    let t_right = series.float_index_to_time(right_index)?;
    if !t_left.is_finite() || !t_right.is_finite() {
        return None;
    }
    if t_right <= t_left {
        return None;
    }
    Some((t_left, t_right))
}

/// 把源时间窗口 `time_window` 换算为目标 `series`/`plot` 上的视口。
///
/// 目标连续索引 `j_left`/`j_right` 由 `time_to_float_index` 得到；
/// `bar_width = plot.width / (j_right - j_left)`、`right = j_right`，并保留调用方给定的
/// 目标 `right_padding_ratio`。要求有限、`t_right > t_left`、`j_right > j_left` 且
/// `bar_width ∈ [MIN_BAR_WIDTH, MAX_BAR_WIDTH]`；不满足时返回 `None`，不做夹取失真同步。
pub(crate) fn viewport_for_time_window(
    series: &Series,
    plot: Rect,
    target_padding_ratio: f64,
    time_window: (f64, f64),
) -> Option<Viewport> {
    if !plot.is_valid() || series.is_empty() {
        return None;
    }
    let (t_left, t_right) = time_window;
    if !t_left.is_finite() || !t_right.is_finite() {
        return None;
    }
    if t_right <= t_left {
        return None;
    }
    let j_left = series.time_to_float_index(t_left)?;
    let j_right = series.time_to_float_index(t_right)?;
    if !j_left.is_finite() || !j_right.is_finite() {
        return None;
    }
    if j_right <= j_left {
        return None;
    }
    let bar_width = plot.width / (j_right - j_left);
    if !bar_width.is_finite() || !(MIN_BAR_WIDTH..=MAX_BAR_WIDTH).contains(&bar_width) {
        return None;
    }
    Some(Viewport {
        right: j_right,
        bar_width,
        right_padding_ratio: target_padding_ratio,
    })
}

/// 把源视图主 pane 的可见时间窗口换算成目标视图的视口（设计 §6.2）。
///
/// 源窗口由 `origin_series`/`origin_viewport`/`origin_plot` 决定；目标按自身
/// `target_series`/`target_plot` 换算 `bar_width` 与 `right`，并保留自己的
/// `target_padding_ratio`。任何一个必要条件不满足都返回 `None`（跳过该成员）。
///
/// 同步路径的对端只有 [`LinkViewState`] 的 `time_window`，因此 `apply_linked_state`
/// 直接复用同一换算实现 [`viewport_for_time_window`]；本函数由单元测试直接覆盖。
#[allow(dead_code)] // 纯换算入口：单元测试直接覆盖；视图路径经 viewport_for_time_window 复用。
pub(crate) fn translated_viewport(
    origin_series: &Series,
    origin_viewport: &Viewport,
    origin_plot: Rect,
    target_series: &Series,
    target_plot: Rect,
    target_padding_ratio: f64,
) -> Option<Viewport> {
    let window = time_window_from_viewport(origin_series, origin_viewport, origin_plot)?;
    viewport_for_time_window(target_series, target_plot, target_padding_ratio, window)
}

impl LinkGroupInner {
    /// 移除已释放（无法升级）的弱引用，返回清理后的存活成员数。
    fn prune(&mut self) -> usize {
        self.members.retain(|member| member.upgrade().is_some());
        self.members.len()
    }
}

/// 多视图联动组的共享句柄（可克隆；非 `Send`/`Sync`，只在 GPUI 主线程使用）。
///
/// 宿主创建组并把克隆交给各 `KLineChartView`；所有克隆共享同一成员表。
#[derive(Clone)]
pub struct ChartLinkGroup {
    inner: Rc<RefCell<LinkGroupInner>>,
}

impl ChartLinkGroup {
    /// 创建空联动组。
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(LinkGroupInner {
                members: Vec::new(),
                syncing: false,
            })),
        }
    }

    /// 当前仍存活（可升级）的成员数；顺带清理已释放成员的弱引用。
    pub fn member_count(&self) -> usize {
        self.inner.borrow_mut().prune()
    }

    /// 是否为同一共享成员表（同一组的所有克隆）。
    pub(crate) fn same_group(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }

    /// 登记成员弱引用；同一 `EntityId` 不重复登记。
    pub(crate) fn register(&self, member: WeakEntity<KLineChartView>) {
        let id = member.entity_id();
        let mut inner = self.inner.borrow_mut();
        inner.prune();
        if inner
            .members
            .iter()
            .any(|existing| existing.entity_id() == id)
        {
            return;
        }
        inner.members.push(member);
    }

    /// 按实体 ID 移除成员（不存在时无操作）。
    pub(crate) fn unregister(&self, id: EntityId) {
        self.inner
            .borrow_mut()
            .members
            .retain(|member| member.entity_id() != id);
    }

    /// 当前是否处于联动应用轮次（同步守卫）。
    pub(crate) fn is_syncing(&self) -> bool {
        self.inner.borrow().syncing
    }

    /// 以源视图 `origin_id` 的时间窗口快照向组内其他存活成员同步视口。
    ///
    /// 若已处于同步轮次（`is_syncing`）直接返回；进入时先置位守卫（RAII 在退出、包括
    /// panic/unwind 时复位），再快照成员弱引用并释放组内部 `RefCell` 借用，随后逐个
    /// `WeakEntity::update` 调用对端的内部应用入口。已释放/升级失败的对端被忽略并清理，
    /// 不中断其他成员，也不在持有组借用期间更新对端（避免 `RefCell` 重入 panic）。
    pub(crate) fn sync_from<C: AppContext>(
        &self,
        origin_id: EntityId,
        state: LinkViewState,
        cx: &mut C,
    ) {
        {
            let mut inner = self.inner.borrow_mut();
            if inner.syncing {
                return;
            }
            inner.syncing = true;
        }
        // RAII guard: 即使对端更新 unwind，也要复位 syncing，避免联动永久失效。
        struct SyncingGuard<'a> {
            inner: &'a RefCell<LinkGroupInner>,
        }
        impl Drop for SyncingGuard<'_> {
            fn drop(&mut self) {
                if let Ok(mut inner) = self.inner.try_borrow_mut() {
                    inner.syncing = false;
                }
            }
        }
        let _guard = SyncingGuard { inner: &self.inner };

        // 先快照并释放借用：对端应用路径可能读取属组/守卫，绝不能在持有借用时更新对端。
        let members: Vec<WeakEntity<KLineChartView>> = {
            let mut inner = self.inner.borrow_mut();
            inner.prune();
            inner.members.clone()
        };
        let mut released = Vec::new();
        for member in members {
            if member.entity_id() == origin_id {
                continue;
            }
            if member
                .update(cx, |view, cx| view.apply_linked_state(&state, cx))
                .is_err()
            {
                released.push(member.entity_id());
            }
        }
        if !released.is_empty() {
            let mut inner = self.inner.borrow_mut();
            inner
                .members
                .retain(|member| !released.contains(&member.entity_id()));
        }
    }
}

impl Default for ChartLinkGroup {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use klinegp_core::{Bar, Period, Rect, Series, Viewport};

    const BASE_TS: i64 = 1_704_067_200_000;

    fn series(period: Period, step_ms: i64, count: usize) -> Series {
        let bars: Vec<Bar> = (0..count)
            .map(|index| Bar {
                ts: BASE_TS + index as i64 * step_ms,
                open: 100.0 + index as f64 * 0.1,
                high: 101.0 + index as f64 * 0.1,
                low: 99.0 + index as f64 * 0.1,
                close: 100.5 + index as f64 * 0.1,
                volume: 1000.0,
            })
            .collect();
        Series::from_closed("LINK-UNIT", period, bars).expect("deterministic unit-test bars")
    }

    #[test]
    fn translated_viewport_maps_same_period_and_cross_period_windows() {
        let origin_series = series(Period::Min1, 60_000, 80);
        let origin_plot = Rect::new(0.0, 0.0, 400.0, 300.0);
        let origin_viewport = Viewport {
            right: 30.7,
            bar_width: 8.0,
            right_padding_ratio: 0.1,
        };
        let origin_left_index = x_to_index(&origin_viewport, origin_plot.left(), origin_plot);
        let origin_right_index = x_to_index(&origin_viewport, origin_plot.right(), origin_plot);
        let origin_t_left = origin_series
            .float_index_to_time(origin_left_index)
            .expect("origin left time");
        let origin_t_right = origin_series
            .float_index_to_time(origin_right_index)
            .expect("origin right time");

        // Same period: the 50-bar window keeps its span but stretches to the target width.
        let same_target_plot = Rect::new(20.0, 40.0, 320.0, 200.0);
        let same = translated_viewport(
            &origin_series,
            &origin_viewport,
            origin_plot,
            &origin_series,
            same_target_plot,
            0.2,
        )
        .expect("same-period window maps");
        assert!(
            (same.right - 30.7).abs() < 1e-9,
            "right stays on source window end"
        );
        assert!(
            (same.bar_width - 320.0 / 50.0).abs() < 1e-9,
            "bar_width fills the target plot over the same 50 bars: {same:?}"
        );
        let same_left_index = x_to_index(&same, same_target_plot.left(), same_target_plot);
        let same_right_index = x_to_index(&same, same_target_plot.right(), same_target_plot);
        let same_t_left = origin_series
            .float_index_to_time(same_left_index)
            .expect("mapped left time");
        let same_t_right = origin_series
            .float_index_to_time(same_right_index)
            .expect("mapped right time");
        assert!((same_t_left - origin_t_left).abs() < 1e-6);
        assert!((same_t_right - origin_t_right).abs() < 1e-6);

        // Cross period: 1m origin, 5m target aligned to the same timestamps.
        let target_5m = series(Period::Min5, 5 * 60_000, 20);
        let target_plot = Rect::new(10.0, 20.0, 300.0, 180.0);
        let cross = translated_viewport(
            &origin_series,
            &origin_viewport,
            origin_plot,
            &target_5m,
            target_plot,
            0.08,
        )
        .expect("cross-period window maps");
        let j_left = target_5m
            .time_to_float_index(origin_t_left)
            .expect("target left index");
        let j_right = target_5m
            .time_to_float_index(origin_t_right)
            .expect("target right index");
        assert!(j_right > j_left);
        assert!(
            (cross.right - j_right).abs() < 1e-9,
            "right maps to target index"
        );
        assert!(
            (cross.bar_width - target_plot.width / (j_right - j_left)).abs() < 1e-9,
            "bar_width fills the target plot over the mapped index span: {cross:?}"
        );
        let cross_left_index = x_to_index(&cross, target_plot.left(), target_plot);
        let cross_right_index = x_to_index(&cross, target_plot.right(), target_plot);
        let cross_t_left = target_5m
            .float_index_to_time(cross_left_index)
            .expect("cross mapped left time");
        let cross_t_right = target_5m
            .float_index_to_time(cross_right_index)
            .expect("cross mapped right time");
        assert!(
            (cross_t_left - origin_t_left).abs() < 1e-6,
            "cross-period left maps by timestamp"
        );
        assert!(
            (cross_t_right - origin_t_right).abs() < 1e-6,
            "cross-period right maps by timestamp"
        );
        assert!(
            j_left.fract() != 0.0 && j_right.fract() != 0.0,
            "5m indices are interpolated, not rounded: {j_left}, {j_right}"
        );
    }

    #[test]
    fn translated_viewport_rejects_invalid_span_or_out_of_range_bar_width() {
        let origin_series = series(Period::Min1, 60_000, 80);
        let origin_plot = Rect::new(0.0, 0.0, 400.0, 300.0);
        let viewport = Viewport {
            right: 30.0,
            bar_width: 8.0,
            right_padding_ratio: 0.1,
        };
        let target_series = series(Period::Min1, 60_000, 80);
        let target_plot = Rect::new(0.0, 0.0, 320.0, 240.0);

        // bar_width too large for MAX_BAR_WIDTH: a 2-bar window stretched over 320 px.
        let wide_origin = Viewport {
            bar_width: 200.0,
            ..viewport
        };
        let too_large = translated_viewport(
            &origin_series,
            &wide_origin,
            origin_plot,
            &target_series,
            target_plot,
            0.08,
        );
        assert!(
            too_large.is_none(),
            "bar_width above MAX_BAR_WIDTH is rejected: {too_large:?}"
        );

        // bar_width too small for MIN_BAR_WIDTH: a 50-bar window squeezed into 0.04 px.
        let narrow_target_plot = Rect::new(0.0, 0.0, 0.04, 240.0);
        let too_small = translated_viewport(
            &origin_series,
            &viewport,
            origin_plot,
            &target_series,
            narrow_target_plot,
            0.08,
        );
        assert!(
            too_small.is_none(),
            "bar_width below MIN_BAR_WIDTH is rejected: {too_small:?}"
        );

        // Degenerate origin spans: empty data, one bar (zero time span), NaN bar_width.
        let empty_origin = Series::new("EMPTY", Period::Min1);
        assert!(
            translated_viewport(
                &empty_origin,
                &viewport,
                origin_plot,
                &target_series,
                target_plot,
                0.08,
            )
            .is_none(),
            "empty origin series is rejected"
        );
        let single_bar_origin = series(Period::Min1, 60_000, 1);
        assert!(
            translated_viewport(
                &single_bar_origin,
                &viewport,
                origin_plot,
                &target_series,
                target_plot,
                0.08,
            )
            .is_none(),
            "single-bar origin has a zero time span"
        );
        let nan_origin = Viewport {
            bar_width: f64::NAN,
            ..viewport
        };
        assert!(
            translated_viewport(
                &origin_series,
                &nan_origin,
                origin_plot,
                &target_series,
                target_plot,
                0.08,
            )
            .is_none(),
            "non-finite origin conversion is rejected"
        );

        // Degenerate target spans: empty and single-bar target (j_right == j_left).
        let empty_target = Series::new("EMPTY-TARGET", Period::Min5);
        assert!(
            translated_viewport(
                &origin_series,
                &viewport,
                origin_plot,
                &empty_target,
                target_plot,
                0.08,
            )
            .is_none(),
            "empty target series is rejected"
        );
        let single_bar_target = series(Period::Min5, 5 * 60_000, 1);
        assert!(
            translated_viewport(
                &origin_series,
                &viewport,
                origin_plot,
                &single_bar_target,
                target_plot,
                0.08,
            )
            .is_none(),
            "single-bar target maps any time to one index"
        );
    }

    #[test]
    fn translated_viewport_keeps_target_padding_ratio() {
        let origin_series = series(Period::Min1, 60_000, 80);
        let target_series = series(Period::Min5, 5 * 60_000, 20);
        let origin_plot = Rect::new(0.0, 0.0, 400.0, 300.0);
        let target_plot = Rect::new(12.0, 18.0, 300.0, 200.0);
        let origin_viewport = Viewport {
            right: 30.0,
            bar_width: 8.0,
            right_padding_ratio: 0.05,
        };
        let origin_left_index = x_to_index(&origin_viewport, origin_plot.left(), origin_plot);
        let origin_right_index = x_to_index(&origin_viewport, origin_plot.right(), origin_plot);
        let t_left = origin_series
            .float_index_to_time(origin_left_index)
            .expect("origin left time");
        let t_right = origin_series
            .float_index_to_time(origin_right_index)
            .expect("origin right time");
        let j_left = target_series
            .time_to_float_index(t_left)
            .expect("target left index");
        let j_right = target_series
            .time_to_float_index(t_right)
            .expect("target right index");
        let expected_bar_width = target_plot.width / (j_right - j_left);

        for target_padding in [0.0, 0.08, 0.125, 0.3, 1.0] {
            let vp = translated_viewport(
                &origin_series,
                &origin_viewport,
                origin_plot,
                &target_series,
                target_plot,
                target_padding,
            )
            .expect("mapped viewport");
            assert_eq!(
                vp.right_padding_ratio, target_padding,
                "target padding ratio is preserved, never taken from the origin"
            );
            assert!((vp.right - j_right).abs() < 1e-9);
            assert!((vp.bar_width - expected_bar_width).abs() < 1e-9);
            assert_ne!(
                vp.right_padding_ratio, origin_viewport.right_padding_ratio,
                "origin padding 0.05 must not leak into the target"
            );
        }
    }

    #[test]
    fn containing_bar_index_uses_open_time_interval_and_last_bar() {
        let series = series(Period::Min1, 60_000, 5);
        let first = BASE_TS as f64;
        let step = 60_000.0;

        assert_eq!(
            containing_bar_index(&series, first - 1.0),
            None,
            "a timestamp before the first bar has no containing bar"
        );
        assert_eq!(
            containing_bar_index(&series, first),
            Some(0),
            "exactly at the first bar ts selects that bar"
        );
        assert_eq!(
            containing_bar_index(&series, first + 1.5 * step),
            Some(1),
            "a time in the open interval [ts_1, ts_2) selects bar 1"
        );
        assert_eq!(
            containing_bar_index(&series, first + 2.0 * step - 0.001),
            Some(1),
            "just before ts_2 still belongs to bar 1"
        );
        assert_eq!(
            containing_bar_index(&series, first + 2.0 * step),
            Some(2),
            "exactly at ts_2 selects bar 2 (half-open interval)"
        );
        assert_eq!(
            containing_bar_index(&series, first + 10.0 * step),
            Some(4),
            "after the last bar ts returns the last bar"
        );
        assert_eq!(
            containing_bar_index(&series, first + 4.0 * step),
            Some(4),
            "exactly at the last bar ts returns the last bar"
        );
        assert_eq!(
            containing_bar_index(&series, f64::NAN),
            None,
            "non-finite time is rejected"
        );
        assert_eq!(containing_bar_index(&series, f64::INFINITY), None);
        assert_eq!(containing_bar_index(&series, f64::NEG_INFINITY), None);

        let empty = Series::new("EMPTY", Period::Min1);
        assert_eq!(
            containing_bar_index(&empty, first),
            None,
            "an empty series has no containing bar"
        );
    }

    #[test]
    fn crosshair_y_ratio_is_clamped_and_mapped() {
        let source_plot = Rect::new(10.0, 20.0, 300.0, 200.0);
        assert_eq!(crosshair_y_ratio(source_plot, 20.0), Some(0.0));
        assert_eq!(crosshair_y_ratio(source_plot, 120.0), Some(0.5));
        assert_eq!(crosshair_y_ratio(source_plot, 220.0), Some(1.0));
        assert_eq!(
            crosshair_y_ratio(source_plot, -30.0),
            Some(0.0),
            "a y above the source plot clamps to ratio 0"
        );
        assert_eq!(
            crosshair_y_ratio(source_plot, 999.0),
            Some(1.0),
            "a y below the source plot clamps to ratio 1"
        );
        assert_eq!(crosshair_y_ratio(source_plot, f64::NAN), None);
        assert_eq!(
            crosshair_y_ratio(Rect::new(0.0, 0.0, 0.0, 200.0), 50.0),
            None,
            "a zero-width plot is invalid"
        );

        let target_plot = Rect::new(0.0, 50.0, 400.0, 100.0);
        assert_eq!(mapped_crosshair_y(target_plot, 0.0), Some(50.0));
        assert_eq!(mapped_crosshair_y(target_plot, 0.25), Some(75.0));
        assert_eq!(mapped_crosshair_y(target_plot, 1.0), Some(150.0));
        assert_eq!(mapped_crosshair_y(target_plot, f64::NAN), None);
        assert_eq!(mapped_crosshair_y(target_plot, f64::INFINITY), None);
        assert_eq!(
            mapped_crosshair_y(Rect::new(0.0, 0.0, 0.0, 100.0), 0.5),
            None,
            "an invalid target plot clears the crosshair"
        );
    }
}
