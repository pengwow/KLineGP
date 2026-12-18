//! 图表布局：P2 单主图兼容布局与 P4 多 pane 布局求解、比例归一与分隔条拖动。

use crate::geometry::{Point, Rect};
use crate::indicator::IndicatorId;
use crate::scale::PriceScaleMode;

/// 默认右侧价格轴宽度，逻辑 px。
pub const DEFAULT_PRICE_AXIS_WIDTH: f64 = 76.0;
/// 默认底部时间轴高度，逻辑 px。
pub const DEFAULT_TIME_AXIS_HEIGHT: f64 = 28.0;
/// 每个 pane 最小高度，逻辑 px。
pub const MIN_PANE_HEIGHT: f64 = 60.0;
/// 默认 pane 间距，逻辑 px。
pub const DEFAULT_PANE_GAP: f64 = 0.0;
/// 分隔条命中半宽，逻辑 px。
pub const DIVIDER_HIT_TOLERANCE: f64 = 4.0;

/// P2 主图布局：外层可用矩形、绘图区、右侧价格轴与底部时间轴。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MainChartLayout {
    /// 可用矩形（也是背景填充区域），scene-local 逻辑 px。
    pub outer: Rect,
    /// 绘图区（蜡烛、网格、指标线所在），scene-local 逻辑 px。
    pub plot: Rect,
    /// 右侧价格轴区域，scene-local 逻辑 px。
    pub price_axis: Rect,
    /// 底部时间轴区域，scene-local 逻辑 px。
    pub time_axis: Rect,
}

impl MainChartLayout {
    /// 由可用矩形求解主图布局（scene-local 逻辑 px）。
    ///
    /// 常规尺寸下 `plot` 从 `available` 右侧扣除 76 逻辑 px、底部扣除 28 逻辑 px；
    /// `price_axis` 位于绘图区右侧（与绘图区等高），`time_axis` 位于绘图区下方
    /// （与绘图区等宽）。非法或极小矩形不会 panic：只把尺寸夹到非负，得到的布局由
    /// `is_usable` 返回 `false`。
    pub fn from_available(available: Rect) -> Self {
        let outer = available;
        let plot_width = (available.width - DEFAULT_PRICE_AXIS_WIDTH).max(0.0);
        let plot_height = (available.height - DEFAULT_TIME_AXIS_HEIGHT).max(0.0);
        let plot = Rect::new(available.x, available.y, plot_width, plot_height);
        let price_axis = Rect::new(
            plot.right(),
            available.y,
            (available.width - plot_width).max(0.0),
            plot_height,
        );
        let time_axis = Rect::new(
            available.x,
            plot.bottom(),
            plot_width,
            (available.height - plot_height).max(0.0),
        );
        Self {
            outer,
            plot,
            price_axis,
            time_axis,
        }
    }

    /// 布局是否可用：`outer` 与 `plot` 有效，且两个轴矩形四个分量有限、宽高非负。
    pub fn is_usable(&self) -> bool {
        fn non_negative_axis(rect: &Rect) -> bool {
            rect.x.is_finite()
                && rect.y.is_finite()
                && rect.width.is_finite()
                && rect.height.is_finite()
                && rect.width >= 0.0
                && rect.height >= 0.0
        }
        self.outer.is_valid()
            && self.plot.is_valid()
            && non_negative_axis(&self.price_axis)
            && non_negative_axis(&self.time_axis)
    }
}

/// pane 的不透明标识（0 基；由布局配置按顺序分配）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(pub u32);

/// pane 的语义类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PaneKind {
    /// 主图：蜡烛与主图指标。
    Main,
    /// 成交量副图。
    Volume,
    /// 指标副图；携带该 pane 对应的指标实例 id。
    Indicator(IndicatorId),
}

/// 价格轴所在侧。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum YAxisSide {
    /// 绘图区左侧。
    Left,
    /// 绘图区右侧。
    Right,
}

/// 一个 pane 的价格轴配置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct YAxis {
    /// 价格轴所在侧。
    pub side: YAxisSide,
    /// 价格轴模式（线性 / 对数 / 百分比）。
    pub mode: PriceScaleMode,
}

/// 一个 pane 的布局配置。
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    /// pane 标识。
    pub id: PaneId,
    /// pane 语义类型。
    pub kind: PaneKind,
    /// 高度权重（归一化前）；求解时按比例分配高度。
    pub height_ratio: f64,
    /// 该 pane 的价格轴；默认仅右侧 Linear。
    pub y_axes: Vec<YAxis>,
    /// 该 pane 引用的指标实例 id（顺序即图例顺序）。
    pub indicators: Vec<IndicatorId>,
}

/// 多 pane 图表的完整布局配置。
#[derive(Clone, Debug, PartialEq)]
pub struct ChartLayout {
    /// 从上到下排列的 pane 配置。
    pub panes: Vec<Pane>,
    /// 底部共享时间轴高度，逻辑 px。
    pub x_axis_height: f64,
    /// 每个 pane 价格轴宽度，逻辑 px。
    pub y_axis_width: f64,
    /// 相邻 pane 之间的间距，逻辑 px。
    pub gap: f64,
}

/// 求解后的单个 pane 几何（scene-local 逻辑 px）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneLayout {
    /// 对应的 pane 标识。
    pub pane_id: PaneId,
    /// 整个 pane（含左右价格轴；不含 gap 与时间轴）。
    pub outer: Rect,
    /// 仅绘图区（不含价格轴与时间轴）。
    pub plot: Rect,
    /// 右侧价格轴区域；没有右轴时宽为 0。
    pub price_axis: Rect,
    /// 左侧价格轴区域；没有左轴时宽为 0。
    pub left_axis: Rect,
}

/// 一次布局求解的结果。
#[derive(Clone, Debug, PartialEq)]
pub struct SolvedLayout {
    /// 按配置顺序排列的 pane 几何。
    pub panes: Vec<PaneLayout>,
    /// 底部共享时间轴矩形（只在最底 pane 下方出现一次）。
    pub x_axis: Rect,
    /// 求解使用的可用矩形（与输入的可用矩形相同）。
    pub available: Rect,
}

impl ChartLayout {
    /// P3 兼容的单主图配置：单 pane Main、ratio 1、无指标、右侧 Linear 轴、
    /// 时间轴高 28、价格轴宽 76、gap 0。
    pub fn single_main() -> Self {
        Self {
            panes: vec![Pane {
                id: PaneId(0),
                kind: PaneKind::Main,
                height_ratio: 1.0,
                y_axes: vec![YAxis {
                    side: YAxisSide::Right,
                    mode: PriceScaleMode::Linear,
                }],
                indicators: Vec::new(),
            }],
            x_axis_height: DEFAULT_TIME_AXIS_HEIGHT,
            y_axis_width: DEFAULT_PRICE_AXIS_WIDTH,
            gap: DEFAULT_PANE_GAP,
        }
    }

    /// P4 默认 4 pane 配置：主图（MA20 + MA60）、VOL、MACD、RSI，
    /// 高度比例 `[0.52, 0.16, 0.16, 0.16]`，gap 0。
    pub fn analysis_default() -> Self {
        let right_linear = vec![YAxis {
            side: YAxisSide::Right,
            mode: PriceScaleMode::Linear,
        }];
        Self {
            panes: vec![
                Pane {
                    id: PaneId(0),
                    kind: PaneKind::Main,
                    height_ratio: 0.52,
                    y_axes: right_linear.clone(),
                    indicators: vec![IndicatorId(0), IndicatorId(1)],
                },
                Pane {
                    id: PaneId(1),
                    kind: PaneKind::Volume,
                    height_ratio: 0.16,
                    y_axes: right_linear.clone(),
                    indicators: vec![IndicatorId(2)],
                },
                Pane {
                    id: PaneId(2),
                    kind: PaneKind::Indicator(IndicatorId(3)),
                    height_ratio: 0.16,
                    y_axes: right_linear.clone(),
                    indicators: vec![IndicatorId(3)],
                },
                Pane {
                    id: PaneId(3),
                    kind: PaneKind::Indicator(IndicatorId(4)),
                    height_ratio: 0.16,
                    y_axes: right_linear,
                    indicators: vec![IndicatorId(4)],
                },
            ],
            x_axis_height: DEFAULT_TIME_AXIS_HEIGHT,
            y_axis_width: DEFAULT_PRICE_AXIS_WIDTH,
            gap: DEFAULT_PANE_GAP,
        }
    }

    /// 求解此配置在 `available` 下的多 pane 布局（等价于 `solve_layout(self, available)`）。
    pub fn solve(&self, available: Rect) -> SolvedLayout {
        solve_layout(self, available)
    }
}

/// 归一化高度权重：非有限与非正权重记 0；全 0 时等权；结果总和为 1。
///
/// 空切片返回空 `Vec`。
pub fn normalize_ratios(ratios: &[f64]) -> Vec<f64> {
    let n = ratios.len();
    if n == 0 {
        return Vec::new();
    }
    let mut weights: Vec<f64> = ratios
        .iter()
        .map(|&r| if r.is_finite() && r > 0.0 { r } else { 0.0 })
        .collect();
    // 先除以最大权重再求和，避免极大有限值相加溢出为无穷。
    let max_weight = weights.iter().copied().fold(0.0_f64, f64::max);
    if max_weight > 0.0 {
        for w in &mut weights {
            *w /= max_weight;
        }
    } else {
        weights.fill(1.0);
    }
    let total: f64 = weights.iter().sum();
    if !total.is_finite() || total <= 0.0 {
        weights.fill(1.0);
    }
    let total: f64 = weights.iter().sum();
    let mut out: Vec<f64> = weights.iter().map(|w| w / total).collect();
    // 把浮点残差加回最大权重项，使总和精确为 1，且不改变 0 权重项。
    let sum: f64 = out.iter().sum();
    if sum.is_finite() && sum != 1.0 {
        let mut max_index = None;
        let mut max_value = 0.0_f64;
        for (i, value) in out.iter().enumerate() {
            if *value > max_value {
                max_value = *value;
                max_index = Some(i);
            }
        }
        if let Some(index) = max_index {
            out[index] += 1.0 - sum;
        }
    }
    out
}

/// 把高度权重换算为像素高度：先归一化，再做最小高度 60 px 的 water-filling。
///
/// `pane_space` 为所有 pane 可占的总高度（不含时间轴与 gap）。当
/// `pane_space >= ratios.len() * 60` 时每个 pane 高度至少 60 且总和等于 `pane_space`
/// （浮点误差内）；空间不足时退化为等分，不 panic（可能低于最小高度）。
/// 非有限或非正的 `pane_space` 返回全 0；空 `ratios` 返回空 `Vec`。
pub fn pane_heights(ratios: &[f64], pane_space: f64) -> Vec<f64> {
    let n = ratios.len();
    if n == 0 {
        return Vec::new();
    }
    if !pane_space.is_finite() || pane_space <= 0.0 {
        return vec![0.0; n];
    }
    let min_total = MIN_PANE_HEIGHT * n as f64;
    if pane_space < min_total {
        // 空间不足以让所有 pane 达到最小高度：等分退化，不 panic。
        return vec![pane_space / n as f64; n];
    }
    let weights = normalize_ratios(ratios);
    let mut pinned = vec![false; n];
    loop {
        let pinned_count = pinned.iter().filter(|&&p| p).count();
        let unpinned_count = n - pinned_count;
        if unpinned_count == 0 {
            break;
        }
        let free = pane_space - pinned_count as f64 * MIN_PANE_HEIGHT;
        let weight_sum: f64 = (0..n).filter(|&i| !pinned[i]).map(|i| weights[i]).sum();
        let mut newly_pinned = false;
        for i in 0..n {
            if pinned[i] {
                continue;
            }
            let alloc = if weight_sum > 0.0 {
                weights[i] / weight_sum * free
            } else {
                free / unpinned_count as f64
            };
            if alloc < MIN_PANE_HEIGHT {
                pinned[i] = true;
                newly_pinned = true;
            }
        }
        if !newly_pinned {
            break;
        }
    }
    let pinned_count = pinned.iter().filter(|&&p| p).count();
    let unpinned_count = n - pinned_count;
    let free = (pane_space - pinned_count as f64 * MIN_PANE_HEIGHT).max(0.0);
    let weight_sum: f64 = (0..n).filter(|&i| !pinned[i]).map(|i| weights[i]).sum();
    (0..n)
        .map(|i| {
            if pinned[i] {
                MIN_PANE_HEIGHT
            } else if unpinned_count == 0 {
                0.0
            } else if weight_sum > 0.0 {
                weights[i] / weight_sum * free
            } else {
                free / unpinned_count as f64
            }
        })
        .collect()
}

/// 求解多 pane 布局（纯函数、确定性、不 panic）。
///
/// `available` 非法（非有限或宽高 <= 0）或 `spec.panes` 为空时返回无 pane、零时间轴的
/// 结果（`available` 原样保留）。配置中的非法 `x_axis_height` / `y_axis_width` / `gap`
/// 分别回退到 28 / 76 / 0；`x_axis_height` 不超过 `available.height`。
pub fn solve_layout(spec: &ChartLayout, available: Rect) -> SolvedLayout {
    let empty = || SolvedLayout {
        panes: Vec::new(),
        x_axis: Rect::new(0.0, 0.0, 0.0, 0.0),
        available,
    };
    if !available.x.is_finite()
        || !available.y.is_finite()
        || !available.width.is_finite()
        || !available.height.is_finite()
        || available.width <= 0.0
        || available.height <= 0.0
        || spec.panes.is_empty()
    {
        return empty();
    }

    let n = spec.panes.len();
    let x_axis_height = if spec.x_axis_height.is_finite() && spec.x_axis_height >= 0.0 {
        spec.x_axis_height.min(available.height)
    } else {
        DEFAULT_TIME_AXIS_HEIGHT.min(available.height)
    };
    let y_axis_width = if spec.y_axis_width.is_finite() && spec.y_axis_width >= 0.0 {
        spec.y_axis_width
    } else {
        DEFAULT_PRICE_AXIS_WIDTH
    };
    let gap = if spec.gap.is_finite() && spec.gap >= 0.0 {
        spec.gap
    } else {
        DEFAULT_PANE_GAP
    };
    let pane_space = (available.height - x_axis_height - gap * (n - 1) as f64).max(0.0);
    let ratios: Vec<f64> = spec.panes.iter().map(|pane| pane.height_ratio).collect();
    let heights = pane_heights(&ratios, pane_space);

    let mut panes = Vec::with_capacity(n);
    let mut y = available.y;
    for (pane, &height) in spec.panes.iter().zip(heights.iter()) {
        let has_left = pane.y_axes.iter().any(|axis| axis.side == YAxisSide::Left);
        let has_right = pane.y_axes.iter().any(|axis| axis.side == YAxisSide::Right);
        let left_w = if has_left {
            y_axis_width.min(available.width)
        } else {
            0.0
        };
        let right_w = if has_right {
            (available.width - left_w).max(0.0).min(y_axis_width)
        } else {
            0.0
        };
        let plot_w = (available.width - left_w - right_w).max(0.0);
        let outer = Rect::new(available.x, y, available.width, height);
        let plot = Rect::new(available.x + left_w, y, plot_w, height);
        let left_axis = Rect::new(available.x, y, left_w, height);
        let price_axis = Rect::new(plot.right(), y, right_w, height);
        panes.push(PaneLayout {
            pane_id: pane.id,
            outer,
            plot,
            price_axis,
            left_axis,
        });
        y += height + gap;
    }

    let last = &panes[n - 1];
    let remaining = (available.bottom() - last.outer.bottom()).max(0.0);
    let x_axis = Rect::new(
        last.plot.x,
        last.outer.bottom(),
        last.plot.width,
        remaining.min(x_axis_height),
    );
    SolvedLayout {
        panes,
        x_axis,
        available,
    }
}

/// 命中分隔条：返回 `Some(i)` 表示 pane `i` 与 `i+1` 之间。
///
/// 分隔线位于两 pane `outer` 边界的中点（即 gap 的中线）；纵向命中半宽为
/// `DIVIDER_HIT_TOLERANCE`（含边界），横向要求 `x` 落在 `available` 的左右边界内
/// （含边界）。多个命中选择最靠上（索引最小）的一个；无命中返回 `None`。
pub fn divider_at(solved: &SolvedLayout, pos: Point) -> Option<usize> {
    if !pos.x.is_finite() || !pos.y.is_finite() || solved.panes.len() < 2 {
        return None;
    }
    if pos.x < solved.available.left() || pos.x > solved.available.right() {
        return None;
    }
    for i in 0..solved.panes.len() - 1 {
        let boundary = (solved.panes[i].outer.bottom() + solved.panes[i + 1].outer.top()) / 2.0;
        if (pos.y - boundary).abs() <= DIVIDER_HIT_TOLERANCE {
            return Some(i);
        }
    }
    None
}

/// 以基线像素高度计算拖动后的高度：相邻 pair 受最小高度约束，其余不变。
///
/// pair 总高不足 `2 * MIN_PANE_HEIGHT` 时等分 pair；否则把前一个 pane 的高度
/// clamp 到 `[MIN_PANE_HEIGHT, pair_total - MIN_PANE_HEIGHT]`，后一个取剩余。
fn resized_heights(heights: &[f64], divider: usize, dy: f64) -> Option<Vec<f64>> {
    let n = heights.len();
    if divider + 1 >= n || !dy.is_finite() {
        return None;
    }
    let first = heights[divider];
    let second = heights[divider + 1];
    if !first.is_finite() || !second.is_finite() {
        return None;
    }
    let pair_total = first + second;
    if !pair_total.is_finite() || pair_total <= 0.0 {
        return None;
    }
    let mut next = heights.to_vec();
    if pair_total < 2.0 * MIN_PANE_HEIGHT {
        next[divider] = pair_total / 2.0;
        next[divider + 1] = pair_total / 2.0;
    } else {
        let low = MIN_PANE_HEIGHT;
        let high = pair_total - MIN_PANE_HEIGHT;
        let candidate = (first + dy).clamp(low, high);
        next[divider] = candidate;
        next[divider + 1] = pair_total - candidate;
    }
    Some(next)
}

/// 按像素位移 `dy` 调整相邻两 pane 的权重并返回新的归一化比例。
///
/// `ratios` 为当前高度权重，`pane_space` 为所有 pane 的总像素高度；先按
/// `pane_heights` 还原当前像素高度，再对 `divider` 与 `divider + 1` 应用 `dy` 并
/// 受最小高度约束，最后归一化为总和 1 的新比例。索引非法、输入非有限、空间不足
/// 或结果没有变化时返回 `None`。
pub fn resize_divider(
    ratios: &[f64],
    divider: usize,
    dy: f64,
    pane_space: f64,
) -> Option<Vec<f64>> {
    let n = ratios.len();
    if n < 2 || divider + 1 >= n || !dy.is_finite() {
        return None;
    }
    if !pane_space.is_finite() || pane_space <= 0.0 {
        return None;
    }
    let heights = pane_heights(ratios, pane_space);
    let next = resized_heights(&heights, divider, dy)?;
    let epsilon = 1e-9 * pane_space.max(1.0);
    if next
        .iter()
        .zip(heights.iter())
        .all(|(new, old)| (new - old).abs() <= epsilon)
    {
        return None;
    }
    Some(normalize_ratios(&next))
}

/// 正在进行的拖动快照。
#[derive(Clone, Debug)]
struct DividerDrag {
    divider: usize,
    start_y: f64,
    start_heights: Vec<f64>,
    last_heights: Vec<f64>,
    pane_space: f64,
}

/// 分隔条拖动状态机：记录 `begin` 时的像素高度快照，`update` 始终由起点计算位移。
#[derive(Clone, Debug, Default)]
pub struct DividerMachine {
    drag: Option<DividerDrag>,
}

impl DividerMachine {
    /// 创建未拖动的状态机（等价于 `Default::default()`）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 当前是否正在拖动分隔条。
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// 当前拖动的分隔条索引（`i` 表示 pane `i` 与 `i+1` 之间）；未拖动返回 `None`。
    pub fn divider(&self) -> Option<usize> {
        self.drag.as_ref().map(|drag| drag.divider)
    }

    /// 以当前 `solved` 的 pane 像素高度为起点开始拖动。
    ///
    /// 索引非法（没有相邻 pane）、`solved` 的高度非法、`y` 非有限或已在拖动中
    /// 返回 `false`，且不改变状态。
    pub fn begin(&mut self, divider: usize, y: f64, solved: &SolvedLayout) -> bool {
        if self.drag.is_some() || !y.is_finite() {
            return false;
        }
        let n = solved.panes.len();
        if divider + 1 >= n || n < 2 {
            return false;
        }
        let mut heights = Vec::with_capacity(n);
        for pane in &solved.panes {
            let height = pane.outer.height;
            if !height.is_finite() || height <= 0.0 {
                return false;
            }
            heights.push(height);
        }
        let pane_space: f64 = heights.iter().sum();
        if !pane_space.is_finite() || pane_space <= 0.0 {
            return false;
        }
        self.drag = Some(DividerDrag {
            divider,
            start_y: y,
            start_heights: heights.clone(),
            last_heights: heights,
            pane_space,
        });
        true
    }

    /// 由起始高度快照 + `(y - start_y)` 计算新比例（经最小高度 clamp、总和 1）。
    ///
    /// 未在拖动、`y` 非有限或结果与上次输出没有变化（含到达最小高度边界）返回 `None`。
    pub fn update(&mut self, y: f64) -> Option<Vec<f64>> {
        let drag = self.drag.as_mut()?;
        if !y.is_finite() {
            return None;
        }
        let dy = y - drag.start_y;
        if !dy.is_finite() {
            return None;
        }
        let next = resized_heights(&drag.start_heights, drag.divider, dy)?;
        let epsilon = 1e-9 * drag.pane_space.max(1.0);
        if next
            .iter()
            .zip(drag.last_heights.iter())
            .all(|(new, old)| (new - old).abs() <= epsilon)
        {
            return None;
        }
        drag.last_heights = next.clone();
        Some(normalize_ratios(&next))
    }

    /// 结束拖动并清除状态；当前比例保持调用方最后收到的结果。返回此前是否在拖动。
    pub fn end(&mut self) -> bool {
        self.drag.take().is_some()
    }

    /// 取消拖动并清除状态，不产出新比例。返回此前是否在拖动。
    ///
    /// 已写回调用方的比例由调用方决定是否恢复；本方法只负责丢弃拖动快照。
    pub fn cancel(&mut self) -> bool {
        self.drag.take().is_some()
    }
}
