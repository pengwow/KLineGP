//! P3 图表状态与 `Action`：常规交互状态修改经 `ChartState::apply`；宿主导入与动态文本
//! 编辑由 `replace_overlays` / `set_overlay_text` 原子校验后直接落盘并 bump revision。

use std::collections::VecDeque;

use crate::overlay::validate_overlays;
use crate::overlay::{
    DataPoint, OVERLAY_BRUSH_MAX_ANCHORS, Overlay, OverlayError, OverlayId, OverlayKind,
    OverlayStyle,
};
use crate::scale::{
    DEFAULT_BAR_WIDTH, DEFAULT_RIGHT_PADDING_RATIO, MAX_BAR_WIDTH, MIN_BAR_WIDTH, Viewport,
};

/// 十字光标状态：吸附的 bar 下标与指针的水平线 y 坐标。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrosshairState {
    /// 吸附后的 0 基 bar 下标（已夹到 `[0, series_len - 1]`）。
    pub index: usize,
    /// 水平线 y 坐标，scene-local 逻辑 px（已夹到 plot 内）。
    pub y: f64,
}

/// Overlay 编辑历史的默认容量；`ChartConfig.history_capacity = 0` 可禁用。
pub const DEFAULT_HISTORY_CAPACITY: usize = 100;

/// 一次可撤销编辑前后的 Overlay 与选择快照。
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayEditSnapshot {
    /// 快照时刻的全部 Overlay（绘制顺序）。
    pub overlays: Vec<Overlay>,
    /// 快照时刻的选择 id 列表（按 Overlay 绘制顺序）。
    pub selected: Vec<OverlayId>,
    /// 快照时刻的 primary id；`None` 表示没有主选对象。
    pub primary: Option<OverlayId>,
}

/// `ChartState::apply` 接受的状态动作；由 `InteractionMachine` 产出，不直接修改状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// 用给定视口替换当前视口；状态本身不隐式 clamp。
    SetViewport(Viewport),
    /// 设置自动跟随开关。
    SetAutoFollow(bool),
    /// 设置或清除十字光标（`None` 表示清除）。
    SetCrosshair(Option<CrosshairState>),
    /// 设置或取消活动画线工具；激活工具（`Some`）会清空当前选择，`None` 保留选择。
    SetOverlayTool(Option<OverlayKind>),
    /// 以首个锚点开始绘制新对象；`id` 由调用方通过 `next_overlay_id` 取得。
    ///
    /// 首锚点按 `anchor_count` 复制占位（画笔仅一个起点），默认样式、未锁定、可见、
    /// 选中新对象并清空活动工具。
    BeginOverlay {
        /// 新对象 id。
        id: OverlayId,
        /// 对象工具类型。
        kind: OverlayKind,
        /// 首个锚点（时间 UTC ms、价格原始单位）。
        anchor: DataPoint,
    },
    /// 更新指定对象的单个锚点（仅未锁定对象，非法锚点被拒绝）。
    /// 下标为 `u16`，覆盖画笔上限 1024 个锚点，不会在整体拖动或回滚时截断。
    UpdateOverlayAnchor {
        /// 目标对象 id。
        id: OverlayId,
        /// 0 基锚点下标。
        index: u16,
        /// 新锚点（时间 UTC ms、价格原始单位）。
        point: DataPoint,
    },
    /// 向自由画笔末尾追加一个采样锚点；仅未锁定 `Brush`、有限、与末点不同且未达上限时生效。
    AppendOverlayAnchor {
        /// 目标画笔 id。
        id: OverlayId,
        /// 新的末端锚点（时间 UTC ms、价格原始单位）。
        point: DataPoint,
    },
    /// 选中或取消选中对象；不存在或不可见的 id 视作取消选择。
    SelectOverlay(Option<OverlayId>),
    /// 切换某个可见对象的选择状态（仅该对象；primary 随添加/移除更新）。
    ToggleOverlaySelection(OverlayId),
    /// 清空全部选择；无选择时为无变化。
    ClearOverlaySelection,
    /// 选中全部可见对象；primary 取绘制顺序最后一个。
    SelectAllOverlays,
    /// 删除全部选中的未锁定对象（一条历史）；锁定对象保留在选择中。
    DeleteSelectedOverlays,
    /// 把当前全部选中的未锁定对象按同一数据位移平移；原子校验后一次写入。
    TranslateSelectedOverlays {
        /// 时间位移（UTC 毫秒）。
        time_delta_ms: f64,
        /// 价格位移（原始价格单位）。
        price_delta: f64,
    },
    /// 删除未锁定的对象（锁定对象与不存在的 id 被拒绝）。
    DeleteOverlay(OverlayId),
    /// 设置对象锁定状态。
    SetOverlayLocked {
        /// 目标对象 id。
        id: OverlayId,
        /// 是否锁定。
        locked: bool,
    },
    /// 设置对象可见性；隐藏被选中的对象会同时清空选择。
    SetOverlayVisible {
        /// 目标对象 id。
        id: OverlayId,
        /// 是否可见。
        visible: bool,
    },
    /// 设置对象样式（仅未锁定对象，样式校验失败被拒绝）。
    SetOverlayStyle {
        /// 目标对象 id。
        id: OverlayId,
        /// 新样式。
        style: OverlayStyle,
    },
}

/// 图表交互状态：视口、自动跟随、十字光标、overlay 对象与单调 revision。
#[derive(Clone, Debug, PartialEq)]
pub struct ChartState {
    viewport: Viewport,
    auto_follow: bool,
    crosshair: Option<CrosshairState>,
    overlays: Vec<Overlay>,
    selected_overlays: Vec<OverlayId>,
    selected_primary: Option<OverlayId>,
    active_overlay_tool: Option<OverlayKind>,
    revision: u64,
    undo_stack: VecDeque<OverlayEditSnapshot>,
    redo_stack: VecDeque<OverlayEditSnapshot>,
    history_capacity: usize,
    transaction_depth: usize,
    transaction_baseline: Option<OverlayEditSnapshot>,
}

/// 与 `clamp_viewport` 相同的字段归一化；非有限 `right` 归一为 0，有限值保留。
fn normalize_viewport(mut viewport: Viewport) -> Viewport {
    viewport.bar_width = if viewport.bar_width.is_finite() {
        viewport.bar_width.clamp(MIN_BAR_WIDTH, MAX_BAR_WIDTH)
    } else {
        DEFAULT_BAR_WIDTH
    };
    viewport.right_padding_ratio = if viewport.right_padding_ratio.is_finite() {
        viewport.right_padding_ratio.clamp(0.0, 1.0)
    } else {
        DEFAULT_RIGHT_PADDING_RATIO
    };
    if !viewport.right.is_finite() {
        viewport.right = 0.0;
    }
    viewport
}

impl ChartState {
    /// 创建初始状态，revision 为 0，overlay 列表为空且无选择/工具。
    ///
    /// `bar_width` / `right_padding_ratio` 按 `clamp_viewport` 同规则归一化；
    /// 有限的 `viewport.right` 保留，非有限（含 NaN）归一为 0。状态不负责 clamp
    /// 到数据范围——由 `InteractionMachine::handle` / `data_changed` 产出动作完成。
    pub fn new(viewport: Viewport, auto_follow: bool) -> Self {
        Self {
            viewport: normalize_viewport(viewport),
            auto_follow,
            crosshair: None,
            overlays: Vec::new(),
            selected_overlays: Vec::new(),
            selected_primary: None,
            active_overlay_tool: None,
            revision: 0,
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            history_capacity: DEFAULT_HISTORY_CAPACITY,
            transaction_depth: 0,
            transaction_baseline: None,
        }
    }

    /// 当前视口副本。
    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// 是否处于自动跟随（新数据到达后贴右）。
    pub fn auto_follow(&self) -> bool {
        self.auto_follow
    }

    /// 当前十字光标（`None` 表示隐藏）。
    pub fn crosshair(&self) -> Option<CrosshairState> {
        self.crosshair
    }

    /// 全部 overlay 对象（按绘制/插入顺序；先绘制者在前）。
    pub fn overlays(&self) -> &[Overlay] {
        &self.overlays
    }

    /// 按 id 查找 overlay 对象。
    pub fn overlay(&self, id: OverlayId) -> Option<&Overlay> {
        self.overlays.iter().find(|overlay| overlay.id == id)
    }

    /// 当前选中的 primary overlay id（`None` 表示没有选择）；兼容单选接口。
    pub fn selected_overlay(&self) -> Option<OverlayId> {
        self.selected_primary
    }

    /// 当前选中的全部 overlay id，按 Overlay 绘制顺序排列且无重复。
    pub fn selected_overlays(&self) -> &[OverlayId] {
        &self.selected_overlays
    }

    /// 用候选列表设置选择：去重、丢弃未知/隐藏 id 并按绘制顺序排序；
    /// `primary` 不在结果中时取最后一个选中对象或 `None`。返回是否发生变化。
    pub fn select_overlays(&mut self, ids: &[OverlayId], primary: Option<OverlayId>) -> bool {
        let changed = self.set_selection_inner(ids, primary);
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    /// 切换单个可见对象的选择状态；未知/隐藏 id 返回 false。
    /// 添加时成为 primary；移除 primary 时改取绘制顺序最后一个，移除其它对象不影响 primary。
    pub fn toggle_overlay_selection(&mut self, id: OverlayId) -> bool {
        let Some(overlay) = self.overlays.iter().find(|overlay| overlay.id == id) else {
            return false;
        };
        if !overlay.visible {
            return false;
        }
        let mut ids = self.selected_overlays.clone();
        let primary = if let Some(index) = ids.iter().position(|selected| *selected == id) {
            ids.remove(index);
            if self.selected_primary == Some(id) {
                None
            } else {
                self.selected_primary
            }
        } else {
            ids.push(id);
            Some(id)
        };
        let changed = self.set_selection_inner(&ids, primary);
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    /// 清空当前选择；本来没有选择时返回 false。
    pub fn clear_overlay_selection(&mut self) -> bool {
        let changed = !self.selected_overlays.is_empty() || self.selected_primary.is_some();
        self.selected_overlays.clear();
        self.selected_primary = None;
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    /// 选中全部可见对象，primary 取绘制顺序最后一个；无可见对象时清空选择。
    pub fn select_all_overlays(&mut self) -> bool {
        let ids: Vec<OverlayId> = self
            .overlays
            .iter()
            .filter(|overlay| overlay.visible)
            .map(|overlay| overlay.id)
            .collect();
        let primary = ids.last().copied();
        let changed = self.set_selection_inner(&ids, primary);
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    /// 归一化并写入选择状态，不 bump revision；供内部动作与公开方法共享。
    fn set_selection_inner(&mut self, ids: &[OverlayId], primary: Option<OverlayId>) -> bool {
        let selected: Vec<OverlayId> = self
            .overlays
            .iter()
            .filter(|overlay| overlay.visible && ids.contains(&overlay.id))
            .map(|overlay| overlay.id)
            .collect();
        let primary = primary
            .filter(|id| selected.contains(id))
            .or_else(|| selected.last().copied());
        if self.selected_overlays == selected && self.selected_primary == primary {
            return false;
        }
        self.selected_overlays = selected;
        self.selected_primary = primary;
        true
    }

    /// 从选择中移除一个已删除/隐藏的对象，并在必要时把 primary 回退到最后一个。
    fn remove_from_selection(&mut self, id: OverlayId) {
        if let Some(index) = self
            .selected_overlays
            .iter()
            .position(|selected| *selected == id)
        {
            self.selected_overlays.remove(index);
        }
        if self.selected_primary == Some(id) {
            self.selected_primary = self.selected_overlays.last().copied();
        }
    }

    /// 当前活动画线工具（`None` 表示处于选择模式）。
    pub fn active_overlay_tool(&self) -> Option<OverlayKind> {
        self.active_overlay_tool
    }

    /// 下一个可用的 overlay id：从 1 起取当前最大 id + 1；无可用 id 时返回 `None`。
    pub fn next_overlay_id(&self) -> Option<OverlayId> {
        crate::overlay::next_overlay_id(&self.overlays)
    }

    /// 状态 revision：每次成功修改状态都 `wrapping_add(1)`，初始 0；可作 Scene 缓存 key。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 当前历史容量。
    pub fn history_capacity(&self) -> usize {
        self.history_capacity
    }

    /// 设置历史容量；事务中返回 `false`。与当前值相同也返回 `false`。
    ///
    /// 缩容会按最旧优先裁剪两个栈；容量 `0` 清空并禁用历史。
    pub fn set_history_capacity(&mut self, capacity: usize) -> bool {
        if self.transaction_depth > 0 || self.history_capacity == capacity {
            return false;
        }
        self.history_capacity = capacity;
        if capacity == 0 {
            self.undo_stack.clear();
            self.redo_stack.clear();
        } else {
            while self.undo_stack.len() > capacity {
                self.undo_stack.pop_front();
            }
            while self.redo_stack.len() > capacity {
                self.redo_stack.pop_front();
            }
        }
        true
    }

    /// 当前历史栈深度：`(可撤销数, 可重做数)`。
    pub fn history_depth(&self) -> (usize, usize) {
        (self.undo_stack.len(), self.redo_stack.len())
    }

    /// 是否可以撤销（事务进行中返回 `false`）。
    pub fn can_undo(&self) -> bool {
        self.transaction_depth == 0 && !self.undo_stack.is_empty()
    }

    /// 是否可以重做（事务进行中返回 `false`）。
    pub fn can_redo(&self) -> bool {
        self.transaction_depth == 0 && !self.redo_stack.is_empty()
    }

    /// 撤销一步 Overlay 编辑；事务中或没有历史时返回 `false`。
    ///
    /// 恢复 Overlay 与有效且可见的选择、清空活动工具，不改视口、十字光标或自动跟随；
    /// 每次真实变化 bump revision 一次。
    pub fn undo(&mut self) -> bool {
        if self.transaction_depth > 0 {
            return false;
        }
        let Some(snapshot) = self.undo_stack.pop_back() else {
            return false;
        };
        if self.history_capacity > 0 {
            self.push_redo(self.edit_snapshot());
        }
        self.restore_edit_snapshot(snapshot);
        true
    }

    /// 重做一步 Overlay 编辑；事务中或没有重做历史时返回 `false`。
    pub fn redo(&mut self) -> bool {
        if self.transaction_depth > 0 {
            return false;
        }
        let Some(snapshot) = self.redo_stack.pop_back() else {
            return false;
        };
        if self.history_capacity > 0 {
            let current = self.edit_snapshot();
            self.push_undo_stack(current);
        }
        self.restore_edit_snapshot(snapshot);
        true
    }

    /// 清空撤销/重做历史，不改当前 Overlay 与选择；事务中或本来为空时返回 `false`。
    pub fn clear_edit_history(&mut self) -> bool {
        if self.transaction_depth > 0 {
            return false;
        }
        let had_history = !self.undo_stack.is_empty() || !self.redo_stack.is_empty();
        self.undo_stack.clear();
        self.redo_stack.clear();
        had_history
    }

    /// 开启一个 Overlay 编辑事务；已处于事务中（嵌套 begin）返回 `false`。
    ///
    /// 最外层记录基线，事务内多个 Overlay 编辑合并为一条历史；取消会恢复基线。
    pub fn begin_edit_transaction(&mut self) -> bool {
        if self.transaction_depth > 0 {
            return false;
        }
        self.transaction_depth = 1;
        self.transaction_baseline = Some(self.edit_snapshot());
        true
    }

    /// 提交最外层事务；仅在 Overlay 内容变化且容量非零时压入一条历史并清空 redo。
    pub fn commit_edit_transaction(&mut self) -> bool {
        if self.transaction_depth == 0 {
            return false;
        }
        self.transaction_depth = 0;
        if let Some(baseline) = self.transaction_baseline.take()
            && self.history_capacity > 0
            && self.overlays != baseline.overlays
        {
            self.push_undo(baseline);
        }
        true
    }

    /// 取消事务并恢复基线 Overlay 与选择；无事务时返回 `false`。
    pub fn cancel_edit_transaction(&mut self) -> bool {
        if self.transaction_depth == 0 {
            return false;
        }
        self.transaction_depth = 0;
        if let Some(baseline) = self.transaction_baseline.take() {
            self.restore_edit_snapshot(baseline);
        }
        true
    }

    fn edit_snapshot(&self) -> OverlayEditSnapshot {
        OverlayEditSnapshot {
            overlays: self.overlays.clone(),
            selected: self.selected_overlays.clone(),
            primary: self.selected_primary,
        }
    }

    fn push_undo(&mut self, snapshot: OverlayEditSnapshot) {
        self.push_undo_stack(snapshot);
        self.redo_stack.clear();
    }

    fn push_undo_stack(&mut self, snapshot: OverlayEditSnapshot) {
        if self.history_capacity == 0 {
            return;
        }
        self.undo_stack.push_back(snapshot);
        while self.undo_stack.len() > self.history_capacity {
            self.undo_stack.pop_front();
        }
    }

    fn push_redo(&mut self, snapshot: OverlayEditSnapshot) {
        if self.history_capacity == 0 {
            return;
        }
        self.redo_stack.push_back(snapshot);
        while self.redo_stack.len() > self.history_capacity {
            self.redo_stack.pop_front();
        }
    }

    fn restore_edit_snapshot(&mut self, snapshot: OverlayEditSnapshot) {
        let next_selected: Vec<OverlayId> = snapshot
            .overlays
            .iter()
            .filter(|overlay| overlay.visible && snapshot.selected.contains(&overlay.id))
            .map(|overlay| overlay.id)
            .collect();
        let next_primary = snapshot
            .primary
            .filter(|id| next_selected.contains(id))
            .or_else(|| next_selected.last().copied());
        let changed = self.overlays != snapshot.overlays
            || self.selected_overlays != next_selected
            || self.selected_primary != next_primary
            || self.active_overlay_tool.is_some();
        self.overlays = snapshot.overlays;
        self.selected_overlays = next_selected;
        self.selected_primary = next_primary;
        self.active_overlay_tool = None;
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// 应用一条动作；仅当状态真发生变化时更新 revision 并返回 `true`。
    ///
    /// 非法/无变化动作不修改任何字段，也不 bump revision。
    pub fn apply(&mut self, action: Action) -> bool {
        if !Self::records_history(&action) {
            return self.apply_inner(action);
        }
        let before = (self.transaction_depth == 0 && self.history_capacity > 0)
            .then(|| self.edit_snapshot());
        let changed = self.apply_inner(action);
        if changed && let Some(before) = before {
            self.push_undo(before);
        }
        changed
    }

    fn records_history(action: &Action) -> bool {
        matches!(
            action,
            Action::BeginOverlay { .. }
                | Action::UpdateOverlayAnchor { .. }
                | Action::AppendOverlayAnchor { .. }
                | Action::DeleteSelectedOverlays
                | Action::TranslateSelectedOverlays { .. }
                | Action::DeleteOverlay(_)
                | Action::SetOverlayLocked { .. }
                | Action::SetOverlayVisible { .. }
                | Action::SetOverlayStyle { .. }
        )
    }

    fn apply_inner(&mut self, action: Action) -> bool {
        let changed = match action {
            Action::SetViewport(viewport) => {
                if self.viewport != viewport {
                    self.viewport = viewport;
                    true
                } else {
                    false
                }
            }
            Action::SetAutoFollow(auto_follow) => {
                if self.auto_follow != auto_follow {
                    self.auto_follow = auto_follow;
                    true
                } else {
                    false
                }
            }
            Action::SetCrosshair(crosshair) => {
                if self.crosshair != crosshair {
                    self.crosshair = crosshair;
                    true
                } else {
                    false
                }
            }
            Action::SetOverlayTool(tool) => {
                let clears_selection = tool.is_some() && !self.selected_overlays.is_empty();
                if self.active_overlay_tool == tool && !clears_selection {
                    false
                } else {
                    self.active_overlay_tool = tool;
                    if clears_selection {
                        self.selected_overlays.clear();
                        self.selected_primary = None;
                    }
                    true
                }
            }
            Action::BeginOverlay { id, kind, anchor } => {
                if self.overlays.iter().any(|overlay| overlay.id == id) {
                    false
                } else {
                    let anchors = std::iter::repeat_n(anchor, kind.anchor_count());
                    match Overlay::new(id, kind, anchors) {
                        Ok(overlay) => {
                            self.overlays.push(overlay);
                            self.selected_overlays = vec![id];
                            self.selected_primary = Some(id);
                            self.active_overlay_tool = None;
                            true
                        }
                        Err(_) => false,
                    }
                }
            }
            Action::UpdateOverlayAnchor { id, index, point } => {
                match self.overlays.iter_mut().find(|overlay| overlay.id == id) {
                    Some(overlay) if !overlay.locked => {
                        let index = index as usize;
                        if index >= overlay.anchors.len() || overlay.anchors[index] == point {
                            false
                        } else {
                            let previous = overlay.anchors[index];
                            overlay.anchors[index] = point;
                            if overlay.validate().is_err() {
                                overlay.anchors[index] = previous;
                                false
                            } else {
                                true
                            }
                        }
                    }
                    _ => false,
                }
            }
            Action::AppendOverlayAnchor { id, point } => {
                let append = match self.overlays.iter_mut().find(|overlay| overlay.id == id) {
                    Some(overlay)
                        if overlay.kind.is_freehand()
                            && !overlay.locked
                            && overlay.anchors.len() < OVERLAY_BRUSH_MAX_ANCHORS
                            && point.is_finite()
                            && overlay.anchors.last().is_none_or(|last| *last != point) =>
                    {
                        Some(overlay)
                    }
                    _ => None,
                };
                if let Some(overlay) = append {
                    overlay.anchors.push(point);
                    true
                } else {
                    false
                }
            }
            Action::SelectOverlay(id) => {
                let next = id.filter(|id| {
                    self.overlays
                        .iter()
                        .any(|overlay| overlay.id == *id && overlay.visible)
                });
                let ids: Vec<OverlayId> = next.into_iter().collect();
                self.set_selection_inner(&ids, next)
            }
            Action::ToggleOverlaySelection(id) => {
                let visible = self
                    .overlays
                    .iter()
                    .any(|overlay| overlay.id == id && overlay.visible);
                if !visible {
                    false
                } else {
                    let mut ids = self.selected_overlays.clone();
                    let primary =
                        if let Some(index) = ids.iter().position(|selected| *selected == id) {
                            ids.remove(index);
                            if self.selected_primary == Some(id) {
                                None
                            } else {
                                self.selected_primary
                            }
                        } else {
                            ids.push(id);
                            Some(id)
                        };
                    self.set_selection_inner(&ids, primary)
                }
            }
            Action::ClearOverlaySelection => {
                let changed = !self.selected_overlays.is_empty() || self.selected_primary.is_some();
                self.selected_overlays.clear();
                self.selected_primary = None;
                changed
            }
            Action::SelectAllOverlays => {
                let ids: Vec<OverlayId> = self
                    .overlays
                    .iter()
                    .filter(|overlay| overlay.visible)
                    .map(|overlay| overlay.id)
                    .collect();
                let primary = ids.last().copied();
                self.set_selection_inner(&ids, primary)
            }
            Action::DeleteSelectedOverlays => {
                let removable: Vec<OverlayId> = self
                    .selected_overlays
                    .iter()
                    .copied()
                    .filter(|id| {
                        self.overlays
                            .iter()
                            .any(|overlay| overlay.id == *id && !overlay.locked)
                    })
                    .collect();
                if removable.is_empty() {
                    false
                } else {
                    self.overlays
                        .retain(|overlay| !removable.contains(&overlay.id));
                    for id in removable {
                        self.remove_from_selection(id);
                    }
                    true
                }
            }
            Action::DeleteOverlay(id) => {
                match self
                    .overlays
                    .iter()
                    .position(|overlay| overlay.id == id && !overlay.locked)
                {
                    Some(index) => {
                        self.overlays.remove(index);
                        self.remove_from_selection(id);
                        true
                    }
                    None => false,
                }
            }
            Action::SetOverlayLocked { id, locked } => {
                match self.overlays.iter_mut().find(|overlay| overlay.id == id) {
                    Some(overlay) if overlay.locked != locked => {
                        overlay.locked = locked;
                        true
                    }
                    _ => false,
                }
            }
            Action::SetOverlayVisible { id, visible } => {
                match self.overlays.iter().position(|overlay| overlay.id == id) {
                    Some(index) if self.overlays[index].visible != visible => {
                        self.overlays[index].visible = visible;
                        if !visible {
                            self.remove_from_selection(id);
                        }
                        true
                    }
                    _ => false,
                }
            }
            Action::SetOverlayStyle { id, style } => {
                if style.validate().is_err() {
                    false
                } else {
                    match self.overlays.iter_mut().find(|overlay| overlay.id == id) {
                        Some(overlay) if !overlay.locked && overlay.style != style => {
                            overlay.style = style;
                            true
                        }
                        _ => false,
                    }
                }
            }
            Action::TranslateSelectedOverlays {
                time_delta_ms,
                price_delta,
            } => {
                let ids: Vec<OverlayId> = self.selected_overlays.clone();
                self.translate_overlays_inner(&ids, time_delta_ms, price_delta)
            }
        };
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        changed
    }

    /// 按迭代顺序应用多条动作；只要有一条真变化就返回 `true`。
    ///
    /// 等价于依次调用 `apply`：每条真变化的动作各自让 revision 加一。
    pub fn apply_actions(&mut self, actions: impl IntoIterator<Item = Action>) -> bool {
        let mut changed = false;
        for action in actions {
            changed |= self.apply(action);
        }
        changed
    }

    /// 用给定列表整体替换 overlay 对象（宿主导入持久化数据）。
    ///
    /// 先校验每个对象（锚点数量/有限性/样式）与 id 唯一，全部通过后替换并清空选择与
    /// 活动工具；任何错误都不改变当前状态。成功且状态发生变化时 bump revision。
    pub fn replace_overlays(&mut self, overlays: Vec<Overlay>) -> Result<(), OverlayError> {
        validate_overlays(&overlays)?;
        let changed = self.overlays != overlays
            || !self.selected_overlays.is_empty()
            || self.selected_primary.is_some()
            || self.active_overlay_tool.is_some();
        self.overlays = overlays;
        self.selected_overlays.clear();
        self.selected_primary = None;
        self.active_overlay_tool = None;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.transaction_depth = 0;
        self.transaction_baseline = None;
        if changed {
            self.revision = self.revision.wrapping_add(1);
        }
        Ok(())
    }

    /// 更新指定文本类 Overlay 的文本；未知 id、非文本类、锁定对象、同值或校验失败返回 false。
    ///
    /// 仅替换文本，不改变选择、活动工具、其他对象或视口；成功 bump revision。
    /// 文本为动态 String，不能放入保持 `Copy` 的 `Action`，因此与 `replace_overlays` 一样
    /// 作为宿主直接编辑入口，并复用同一 `Overlay::validate` 规则；失败不修改状态。
    pub fn set_overlay_text(&mut self, id: OverlayId, text: impl Into<String>) -> bool {
        let before = (self.transaction_depth == 0 && self.history_capacity > 0)
            .then(|| self.edit_snapshot());
        let text = text.into();
        let Some(index) = self.overlays.iter().position(|overlay| overlay.id == id) else {
            return false;
        };
        let candidate = {
            let overlay = &self.overlays[index];
            if overlay.locked
                || !overlay.kind.is_textual()
                || overlay.text.as_deref() == Some(text.as_str())
            {
                return false;
            }
            let mut candidate = overlay.clone();
            candidate.text = Some(text);
            if candidate.validate().is_err() {
                return false;
            }
            candidate
        };
        self.overlays[index] = candidate;
        self.revision = self.revision.wrapping_add(1);
        if let Some(before) = before {
            self.push_undo(before);
        }
        true
    }

    /// 程序化新增一个已完成锚点的 Overlay，成功返回新分配的 id。
    ///
    /// id 延续 `next_overlay_id` 的最大值加一规则；完整校验锚点数、有限值与
    /// 默认样式，失败不修改状态。新对象默认未锁定、可见、使用默认样式，不改变
    /// 当前选择或活动画线工具，不取消正在进行的交互。成功时 bump revision。
    pub fn add_overlay(
        &mut self,
        kind: OverlayKind,
        anchors: impl IntoIterator<Item = DataPoint>,
    ) -> Result<OverlayId, OverlayError> {
        let before = (self.transaction_depth == 0 && self.history_capacity > 0)
            .then(|| self.edit_snapshot());
        let id = self.next_overlay_id().ok_or(OverlayError::IdExhausted)?;
        let overlay = Overlay::new(id, kind, anchors)?;
        self.overlays.push(overlay);
        self.revision = self.revision.wrapping_add(1);
        if let Some(before) = before {
            self.push_undo(before);
        }
        Ok(id)
    }

    /// 原子追加一批已完成的 Overlay（宿主粘贴/再制入口）。
    ///
    /// 先校验每个对象合法且 id 在批次内与现有列表中均唯一；任一失败不修改状态。
    /// 成功时按给定顺序追加、bump revision；不在事务中时记录一条历史。
    /// 不改变选择、活动工具或视口。
    pub fn insert_overlays(&mut self, overlays: Vec<Overlay>) -> Result<(), OverlayError> {
        validate_overlays(&overlays)?;
        for (index, overlay) in overlays.iter().enumerate() {
            if self
                .overlays
                .iter()
                .any(|existing| existing.id == overlay.id)
            {
                return Err(OverlayError::DuplicateId {
                    index,
                    id: overlay.id,
                });
            }
        }
        if overlays.is_empty() {
            return Ok(());
        }
        let before = (self.transaction_depth == 0 && self.history_capacity > 0)
            .then(|| self.edit_snapshot());
        self.overlays.extend(overlays);
        self.revision = self.revision.wrapping_add(1);
        if let Some(before) = before {
            self.push_undo(before);
        }
        Ok(())
    }

    /// 把给定 id 中未锁定的对象按同一时间/价格位移平移；未知与锁定对象
    /// 被跳过。所有可移动对象先校验后再一次写入，任一非法或非有限结果整批拒绝，
    /// 不改变任何对象。成功时按现有直接编辑入口记录一条历史（事务中合并）并 bump revision。
    pub fn translate_overlays(
        &mut self,
        ids: &[OverlayId],
        time_delta_ms: f64,
        price_delta: f64,
    ) -> bool {
        let before = (self.transaction_depth == 0 && self.history_capacity > 0)
            .then(|| self.edit_snapshot());
        let changed = self.translate_overlays_inner(ids, time_delta_ms, price_delta);
        if changed {
            self.revision = self.revision.wrapping_add(1);
            if let Some(before) = before {
                self.push_undo(before);
            }
        }
        changed
    }

    /// 原子平移实现：不修改 revision / 历史，供动作与公开方法共享。
    fn translate_overlays_inner(
        &mut self,
        ids: &[OverlayId],
        time_delta_ms: f64,
        price_delta: f64,
    ) -> bool {
        if !time_delta_ms.is_finite() || !price_delta.is_finite() {
            return false;
        }
        let mut candidates: Vec<(usize, Overlay)> = Vec::new();
        let mut seen: Vec<OverlayId> = Vec::new();
        for id in ids {
            if seen.contains(id) {
                continue;
            }
            seen.push(*id);
            let Some(index) = self.overlays.iter().position(|overlay| overlay.id == *id) else {
                continue;
            };
            let overlay = &self.overlays[index];
            if overlay.locked {
                continue;
            }
            let Some(next) = overlay.translate_anchors(time_delta_ms, price_delta) else {
                return false;
            };
            if next != *overlay {
                candidates.push((index, next));
            }
        }
        if candidates.is_empty() {
            return false;
        }
        for (index, overlay) in candidates {
            self.overlays[index] = overlay;
        }
        true
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;
    use crate::scale::Viewport;

    fn point(price: f64) -> DataPoint {
        DataPoint {
            time_ms: 1_704_067_200_000.0,
            price,
        }
    }

    fn trend() -> Overlay {
        Overlay::new(
            OverlayId(1),
            OverlayKind::TrendLine,
            [point(100.0), point(101.0)],
        )
        .expect("valid trend")
    }

    fn trend_with_id(id: u32) -> Overlay {
        Overlay::new(
            OverlayId(id),
            OverlayKind::TrendLine,
            [point(100.0), point(101.0)],
        )
        .expect("valid trend")
    }

    fn brush() -> Overlay {
        Overlay::new(
            OverlayId(1),
            OverlayKind::Brush,
            [point(100.0), point(100.5)],
        )
        .expect("valid brush")
    }

    fn text_overlay() -> Overlay {
        Overlay::new(OverlayId(1), OverlayKind::SimpleAnnotation, [point(100.0)])
            .expect("valid text overlay")
            .with_text("旧文本")
    }

    fn seeded(overlays: Vec<Overlay>) -> ChartState {
        let mut state = ChartState::new(Viewport::default(), false);
        state
            .replace_overlays(overlays)
            .expect("valid initial overlays");
        state
    }

    fn snapshot(state: &ChartState) -> (Vec<Overlay>, Option<OverlayId>) {
        (state.overlays().to_vec(), state.selected_overlay())
    }

    fn assert_action_roundtrip(mut state: ChartState, action: Action) {
        let before = snapshot(&state);
        assert!(state.apply(action), "action must change state: {action:?}");
        let after = snapshot(&state);
        assert_eq!(
            state.history_depth(),
            (1, 0),
            "one history entry: {action:?}"
        );
        assert!(state.can_undo());
        assert!(state.undo(), "undo: {action:?}");
        assert_eq!(snapshot(&state), before, "undo restores before: {action:?}");
        assert_eq!(state.history_depth(), (0, 1));
        assert!(state.can_redo());
        assert!(state.redo(), "redo: {action:?}");
        assert_eq!(snapshot(&state), after, "redo restores after: {action:?}");
        assert_eq!(state.history_depth(), (1, 0));
    }

    #[test]
    fn every_overlay_mutation_roundtrips_through_undo_and_redo() {
        assert_action_roundtrip(
            seeded(vec![]),
            Action::BeginOverlay {
                id: OverlayId(1),
                kind: OverlayKind::TrendLine,
                anchor: point(100.0),
            },
        );
        assert_action_roundtrip(
            seeded(vec![trend()]),
            Action::UpdateOverlayAnchor {
                id: OverlayId(1),
                index: 0,
                point: point(105.0),
            },
        );
        assert_action_roundtrip(
            seeded(vec![brush()]),
            Action::AppendOverlayAnchor {
                id: OverlayId(1),
                point: point(101.0),
            },
        );
        assert_action_roundtrip(seeded(vec![trend()]), Action::DeleteOverlay(OverlayId(1)));
        assert_action_roundtrip(
            seeded(vec![trend()]),
            Action::SetOverlayLocked {
                id: OverlayId(1),
                locked: true,
            },
        );
        assert_action_roundtrip(
            seeded(vec![trend()]),
            Action::SetOverlayVisible {
                id: OverlayId(1),
                visible: false,
            },
        );
        assert_action_roundtrip(
            seeded(vec![trend()]),
            Action::SetOverlayStyle {
                id: OverlayId(1),
                style: OverlayStyle {
                    line_width: 3.0,
                    ..OverlayStyle::default()
                },
            },
        );

        let mut state = seeded(vec![]);
        let before = snapshot(&state);
        assert_eq!(
            state
                .add_overlay(OverlayKind::Rect, [point(100.0), point(110.0)])
                .expect("add_overlay succeeds"),
            OverlayId(1)
        );
        let after = snapshot(&state);
        assert_eq!(state.history_depth(), (1, 0));
        assert!(state.undo());
        assert_eq!(snapshot(&state), before);
        assert!(state.redo());
        assert_eq!(snapshot(&state), after);

        let mut state = seeded(vec![text_overlay()]);
        let before = snapshot(&state);
        assert!(state.set_overlay_text(OverlayId(1), "新文本"));
        let after = snapshot(&state);
        assert_eq!(after.0[0].text.as_deref(), Some("新文本"));
        assert_eq!(state.history_depth(), (1, 0));
        assert!(state.undo());
        assert_eq!(snapshot(&state), before);
        assert!(state.redo());
        assert_eq!(snapshot(&state), after);

        // 无变化/非法编辑不产生历史。
        let mut state = seeded(vec![trend()]);
        assert!(!state.apply(Action::UpdateOverlayAnchor {
            id: OverlayId(1),
            index: 0,
            point: point(100.0),
        }));
        assert!(!state.apply(Action::SetOverlayLocked {
            id: OverlayId(1),
            locked: false,
        }));
        assert!(!state.apply(Action::DeleteOverlay(OverlayId(99))));
        assert!(!state.apply(Action::SetOverlayStyle {
            id: OverlayId(1),
            style: OverlayStyle {
                line_width: 99.0,
                ..OverlayStyle::default()
            },
        }));
        assert_eq!(state.history_depth(), (0, 0));

        // replace_overlays 成功后清空历史；校验失败保持历史与状态。
        let mut state = seeded(vec![trend()]);
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(1),
            locked: true,
        }));
        assert_eq!(state.history_depth(), (1, 0));
        state
            .replace_overlays(vec![brush()])
            .expect("valid replacement");
        assert_eq!(state.history_depth(), (0, 0));
        assert_eq!(state.overlays()[0].kind, OverlayKind::Brush);
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(1),
            locked: true,
        }));
        let before = snapshot(&state);
        let error = state
            .replace_overlays(vec![trend(), trend()])
            .expect_err("duplicate ids must fail");
        assert!(matches!(error, OverlayError::DuplicateId { .. }));
        assert_eq!(snapshot(&state), before);
        assert_eq!(state.history_depth(), (1, 0));
    }

    #[test]
    fn selection_viewport_tool_and_crosshair_do_not_create_history() {
        let mut state = seeded(vec![trend(), trend_with_id(2)]);
        let mut viewport = state.viewport();
        viewport.right += 25.0;
        assert!(state.apply(Action::SetViewport(viewport)));
        assert!(state.apply(Action::SetAutoFollow(true)));
        assert!(state.apply(Action::SetCrosshair(Some(CrosshairState {
            index: 3,
            y: 12.5,
        }))));
        assert!(state.apply(Action::SetOverlayTool(Some(OverlayKind::Rect))));
        assert!(state.apply(Action::SelectOverlay(Some(OverlayId(1)))));
        assert!(!state.apply(Action::SetViewport(viewport)));
        assert_eq!(state.history_depth(), (0, 0));
        assert!(!state.can_undo());
        assert!(!state.undo());
        assert!(state.apply(Action::SetOverlayTool(None)));
        assert!(!state.apply(Action::SelectOverlay(Some(OverlayId(1)))));
        assert_eq!(state.history_depth(), (0, 0));
        assert!(state.apply(Action::UpdateOverlayAnchor {
            id: OverlayId(1),
            index: 0,
            point: point(103.0),
        }));
        assert_eq!(state.history_depth(), (1, 0));
        assert!(state.apply(Action::SelectOverlay(Some(OverlayId(2)))));
        assert_eq!(state.selected_overlay(), Some(OverlayId(2)));
        assert!(state.undo());
        assert_eq!(state.selected_overlay(), Some(OverlayId(1)));
        assert_eq!(state.viewport(), viewport);
        assert_eq!(
            state.crosshair(),
            Some(CrosshairState { index: 3, y: 12.5 })
        );
        assert!(state.auto_follow());
    }

    #[test]
    fn transaction_merges_many_steps_into_one_entry() {
        let mut state = seeded(vec![trend()]);
        let baseline = snapshot(&state);
        assert!(state.begin_edit_transaction());
        assert!(!state.begin_edit_transaction(), "nested begin is rejected");
        for step in 0..100 {
            if step % 2 == 0 {
                assert!(state.apply(Action::UpdateOverlayAnchor {
                    id: OverlayId(1),
                    index: 0,
                    point: point(101.0 + step as f64 * 0.01),
                }));
            } else {
                assert!(state.apply(Action::SetOverlayStyle {
                    id: OverlayId(1),
                    style: OverlayStyle {
                        line_width: 1.5 + (step % 5) as f64 * 0.1,
                        ..OverlayStyle::default()
                    },
                }));
            }
        }
        assert_eq!(state.history_depth(), (0, 0));
        assert!(!state.can_undo());
        assert!(!state.undo());
        assert!(!state.redo());
        let final_state = snapshot(&state);
        assert!(state.commit_edit_transaction());
        assert!(!state.commit_edit_transaction());
        assert_eq!(state.history_depth(), (1, 0));
        assert!(state.can_undo());
        assert!(state.undo());
        assert_eq!(snapshot(&state), baseline);
        assert!(state.redo());
        assert_eq!(snapshot(&state), final_state);

        // 嵌套 begin 被拒绝后，单个 commit 仍只产生一条历史。
        assert!(state.begin_edit_transaction());
        assert!(!state.begin_edit_transaction());
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(1),
            locked: true,
        }));
        assert!(state.commit_edit_transaction());
        assert_eq!(state.history_depth(), (2, 0));
    }

    #[test]
    fn cancel_and_capacity() {
        // cancel 恢复基线与选择，不污染已有 redo。
        let mut state = seeded(vec![trend()]);
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(1),
            locked: true,
        }));
        assert!(state.undo());
        assert_eq!(state.history_depth(), (0, 1));
        assert!(state.apply(Action::SelectOverlay(Some(OverlayId(1)))));
        let baseline = snapshot(&state);
        assert!(state.begin_edit_transaction());
        assert!(state.apply(Action::UpdateOverlayAnchor {
            id: OverlayId(1),
            index: 0,
            point: point(104.0),
        }));
        assert!(state.apply(Action::SelectOverlay(None)));
        assert!(state.cancel_edit_transaction());
        assert!(!state.cancel_edit_transaction());
        assert_eq!(snapshot(&state), baseline);
        assert_eq!(state.history_depth(), (0, 1));
        assert!(state.redo());
        assert!(state.overlays()[0].locked);

        // 新编辑清空 redo。
        let mut state = seeded(vec![trend()]);
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(1),
            locked: true,
        }));
        assert!(state.undo());
        assert_eq!(state.history_depth(), (0, 1));
        assert!(state.apply(Action::SetOverlayVisible {
            id: OverlayId(1),
            visible: false,
        }));
        assert_eq!(state.history_depth(), (1, 0));

        // 容量 2：第三条编辑淘汰最旧；两次 undo 后无法继续。
        let mut state = seeded(vec![trend()]);
        assert_eq!(state.history_capacity(), DEFAULT_HISTORY_CAPACITY);
        assert!(!state.set_history_capacity(DEFAULT_HISTORY_CAPACITY));
        assert!(state.set_history_capacity(2));
        assert!(state.apply(Action::UpdateOverlayAnchor {
            id: OverlayId(1),
            index: 0,
            point: point(101.0),
        }));
        assert!(state.apply(Action::UpdateOverlayAnchor {
            id: OverlayId(1),
            index: 0,
            point: point(102.0),
        }));
        assert!(state.apply(Action::UpdateOverlayAnchor {
            id: OverlayId(1),
            index: 0,
            point: point(103.0),
        }));
        assert_eq!(state.history_depth(), (2, 0));
        assert!(state.undo());
        assert!(state.undo());
        assert!(!state.undo());
        assert_eq!(state.overlays()[0].anchors[0].price, 101.0);
        assert_eq!(state.history_depth(), (0, 2));

        // 缩容裁剪最旧；clear_edit_history 不改当前状态。
        assert!(state.set_history_capacity(1));
        assert_eq!(state.history_depth(), (0, 1));
        assert!(state.clear_edit_history());
        assert_eq!(state.history_depth(), (0, 0));
        assert!(!state.clear_edit_history());

        // 容量 0：普通编辑与事务均不记录，事务取消仍恢复基线。
        assert!(state.set_history_capacity(0));
        assert!(state.apply(Action::SetOverlayStyle {
            id: OverlayId(1),
            style: OverlayStyle {
                line_width: 2.5,
                ..OverlayStyle::default()
            },
        }));
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(1),
            locked: true,
        }));
        assert_eq!(state.history_depth(), (0, 0));
        assert!(state.begin_edit_transaction());
        assert!(
            !state.set_history_capacity(3),
            "capacity cannot change in transaction"
        );
        assert!(state.apply(Action::SetOverlayVisible {
            id: OverlayId(1),
            visible: false,
        }));
        assert!(state.commit_edit_transaction());
        assert_eq!(state.history_depth(), (0, 0));
        assert!(state.begin_edit_transaction());
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(1),
            locked: false,
        }));
        assert!(state.cancel_edit_transaction());
        assert!(snapshot(&state).0[0].locked);

        // 重新启用后可记录。
        assert!(state.set_history_capacity(3));
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(1),
            locked: false,
        }));
        assert_eq!(state.history_depth(), (1, 0));
    }

    #[test]
    fn undo_redo_preserve_viewport_and_crosshair() {
        let mut state = seeded(vec![trend()]);
        let mut viewport = state.viewport();
        viewport.right += 42.0;
        assert!(state.apply(Action::SetViewport(viewport)));
        assert!(state.apply(Action::SetAutoFollow(true)));
        assert!(state.apply(Action::SetCrosshair(Some(CrosshairState {
            index: 2,
            y: 20.0,
        }))));
        assert!(state.apply(Action::SetOverlayTool(Some(OverlayKind::Rect))));
        assert!(state.apply(Action::UpdateOverlayAnchor {
            id: OverlayId(1),
            index: 1,
            point: point(108.0),
        }));
        assert!(state.undo());
        assert_eq!(state.viewport(), viewport);
        assert!(state.auto_follow());
        assert_eq!(
            state.crosshair(),
            Some(CrosshairState { index: 2, y: 20.0 })
        );
        assert_eq!(state.active_overlay_tool(), None);
        assert!(state.redo());
        assert_eq!(state.viewport(), viewport);
        assert!(state.auto_follow());
        assert_eq!(state.overlays()[0].anchors[1].price, 108.0);
    }

    #[test]
    fn selection_restored_only_when_visible_and_valid() {
        let mut state = seeded(vec![trend(), trend_with_id(2)]);
        assert!(state.apply(Action::SelectOverlay(Some(OverlayId(2)))));
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(2),
            locked: true,
        }));
        assert!(state.apply(Action::SetOverlayVisible {
            id: OverlayId(2),
            visible: false,
        }));
        assert_eq!(state.selected_overlay(), None);
        // 编辑前隐藏对象 2，undo 不应恢复不可见/无效的选择。
        assert!(state.undo(), "undo visible edit");
        assert_eq!(state.selected_overlay(), Some(OverlayId(2)));
        assert!(state.undo(), "undo lock edit");
        assert_eq!(state.selected_overlay(), Some(OverlayId(2)));
    }
}

#[cfg(test)]
mod selection_tests {
    use super::*;
    use crate::scale::Viewport;

    fn point(price: f64) -> DataPoint {
        DataPoint {
            time_ms: 1_704_067_200_000.0,
            price,
        }
    }

    fn state_with(count: usize) -> ChartState {
        let mut state = ChartState::new(
            Viewport {
                right: 10.0,
                bar_width: 8.0,
                right_padding_ratio: 0.0,
            },
            false,
        );
        for index in 0..count {
            state
                .add_overlay(OverlayKind::HorizontalLine, [point(100.0 + index as f64)])
                .expect("overlay adds");
        }
        state.clear_edit_history();
        state
    }

    #[test]
    fn selection_order_primary_toggle_and_filtering() {
        let mut state = state_with(4);
        // 隐藏 3 号：传入候选应被丢弃。
        assert!(state.apply(Action::SetOverlayVisible {
            id: OverlayId(3),
            visible: false,
        }));
        assert!(state.select_overlays(
            &[
                OverlayId(4),
                OverlayId(2),
                OverlayId(2),
                OverlayId(99),
                OverlayId(3),
            ],
            Some(OverlayId(99)),
        ));
        assert_eq!(
            state.selected_overlays(),
            &[OverlayId(2), OverlayId(4)],
            "dedupe, filter and order by draw order"
        );
        assert_eq!(state.selected_overlay(), Some(OverlayId(4)));
        assert!(!state.select_overlays(&[OverlayId(2), OverlayId(4)], Some(OverlayId(4)),));

        // 旧单选动作保持单选语义。
        assert!(state.apply(Action::SelectOverlay(Some(OverlayId(2)))));
        assert_eq!(state.selected_overlays(), &[OverlayId(2)]);
        assert_eq!(state.selected_overlay(), Some(OverlayId(2)));

        // 切换添加成为 primary；移除 primary 回退到最后一个；移除其它不改变 primary。
        assert!(state.toggle_overlay_selection(OverlayId(4)));
        assert_eq!(state.selected_overlays(), &[OverlayId(2), OverlayId(4)]);
        assert_eq!(state.selected_overlay(), Some(OverlayId(4)));
        assert!(state.toggle_overlay_selection(OverlayId(2)));
        assert_eq!(state.selected_overlays(), &[OverlayId(4)]);
        assert_eq!(state.selected_overlay(), Some(OverlayId(4)));
        assert!(state.toggle_overlay_selection(OverlayId(4)));
        assert!(state.selected_overlays().is_empty());
        assert_eq!(state.selected_overlay(), None);
        assert!(
            !state.toggle_overlay_selection(OverlayId(3)),
            "hidden cannot toggle"
        );
        assert!(!state.toggle_overlay_selection(OverlayId(99)));

        // SelectAll 只选可见对象；隐藏 primary 后回退，删除后选择清理。
        assert!(state.apply(Action::SelectAllOverlays));
        assert_eq!(
            state.selected_overlays(),
            &[OverlayId(1), OverlayId(2), OverlayId(4)]
        );
        assert_eq!(state.selected_overlay(), Some(OverlayId(4)));
        assert!(state.apply(Action::SetOverlayVisible {
            id: OverlayId(4),
            visible: false,
        }));
        assert_eq!(state.selected_overlays(), &[OverlayId(1), OverlayId(2)]);
        assert_eq!(state.selected_overlay(), Some(OverlayId(2)));
        assert!(state.apply(Action::DeleteOverlay(OverlayId(1))));
        assert_eq!(state.selected_overlays(), &[OverlayId(2)]);
        assert!(state.apply(Action::ClearOverlaySelection));
        assert!(state.selected_overlays().is_empty());
        assert!(!state.apply(Action::ClearOverlaySelection));
    }

    #[test]
    fn delete_selected_action_keeps_locked_and_is_single_history_entry() {
        let mut state = state_with(4);
        assert!(state.apply(Action::SelectAllOverlays));
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(2),
            locked: true,
        }));
        assert_eq!(state.history_depth(), (1, 0));
        let revision = state.revision();
        assert!(state.apply(Action::DeleteSelectedOverlays));
        assert_eq!(state.revision(), revision.wrapping_add(1));
        let remaining: Vec<OverlayId> = state.overlays().iter().map(|o| o.id).collect();
        assert_eq!(remaining, vec![OverlayId(2)]);
        assert_eq!(state.selected_overlays(), &[OverlayId(2)]);
        assert_eq!(state.selected_overlay(), Some(OverlayId(2)));
        assert_eq!(state.history_depth(), (2, 0), "one batch entry");
        assert!(state.undo());
        let restored: Vec<OverlayId> = state.overlays().iter().map(|o| o.id).collect();
        assert_eq!(
            restored,
            vec![OverlayId(1), OverlayId(2), OverlayId(3), OverlayId(4)]
        );
        assert_eq!(
            state.selected_overlays(),
            &[OverlayId(1), OverlayId(2), OverlayId(3), OverlayId(4)]
        );
        assert_eq!(state.selected_overlay(), Some(OverlayId(4)));
    }

    #[test]
    fn history_snapshot_restores_multi_selection_and_primary_after_filtering() {
        let mut state = state_with(4);
        assert!(state.select_overlays(
            &[OverlayId(1), OverlayId(2), OverlayId(3)],
            Some(OverlayId(2)),
        ));
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(1),
            locked: true,
        }));
        assert!(state.select_overlays(&[OverlayId(4)], Some(OverlayId(4))));
        assert!(state.undo());
        assert_eq!(
            state.selected_overlays(),
            &[OverlayId(1), OverlayId(2), OverlayId(3)]
        );
        assert_eq!(state.selected_overlay(), Some(OverlayId(2)));
        assert!(state.select_overlays(&[OverlayId(1), OverlayId(3)], Some(OverlayId(1))));
        assert!(state.apply(Action::SetOverlayVisible {
            id: OverlayId(1),
            visible: false,
        }));
        assert_eq!(state.selected_overlays(), &[OverlayId(3)]);
        assert_eq!(state.selected_overlay(), Some(OverlayId(3)));
        assert!(state.undo());
        assert_eq!(state.selected_overlays(), &[OverlayId(1), OverlayId(3)]);
        assert_eq!(state.selected_overlay(), Some(OverlayId(1)));
    }

    #[test]
    fn translate_overlays_is_atomic_and_single_history_entry() {
        let mut state = state_with(3);
        assert!(state.apply(Action::SetOverlayLocked {
            id: OverlayId(2),
            locked: true,
        }));
        assert!(state.apply(Action::SelectAllOverlays));
        state.clear_edit_history();

        assert!(state.translate_overlays(
            &[
                OverlayId(1),
                OverlayId(2),
                OverlayId(3),
                OverlayId(1),
                OverlayId(99),
            ],
            0.0,
            5.0,
        ));
        let prices = |state: &ChartState| -> Vec<f64> {
            state
                .overlays()
                .iter()
                .map(|overlay| overlay.anchors[0].price)
                .collect()
        };
        assert_eq!(prices(&state), vec![105.0, 101.0, 107.0]);
        assert_eq!(
            state.selected_overlays(),
            &[OverlayId(1), OverlayId(2), OverlayId(3)]
        );
        assert_eq!(state.history_depth(), (1, 0));

        let revision = state.revision();
        assert!(!state.translate_overlays(&[OverlayId(1)], f64::NAN, 0.0));
        assert_eq!(state.revision(), revision);
        assert_eq!(state.history_depth(), (1, 0));
        assert!(state.undo());
        assert_eq!(prices(&state), vec![100.0, 101.0, 102.0]);
        assert_eq!(state.history_depth(), (0, 1));

        // 事务内多次平移只在提交时记一条历史。
        assert!(state.begin_edit_transaction());
        assert!(state.translate_overlays(&[OverlayId(1)], 0.0, 1.0));
        assert!(state.translate_overlays(&[OverlayId(1)], 0.0, 2.0));
        assert_eq!(state.history_depth(), (0, 1));
        assert!(state.commit_edit_transaction());
        assert_eq!(state.history_depth(), (1, 0));
        assert_eq!(prices(&state), vec![103.0, 101.0, 102.0]);
        assert!(state.undo());
        assert_eq!(prices(&state), vec![100.0, 101.0, 102.0]);
    }

    #[test]
    fn translate_overlays_rejects_entire_batch_when_any_candidate_fails() {
        let mut state = ChartState::new(
            Viewport {
                right: 10.0,
                bar_width: 8.0,
                right_padding_ratio: 0.0,
            },
            false,
        );
        state
            .add_overlay(OverlayKind::HorizontalLine, [point(100.0)])
            .expect("normal overlay adds");
        state
            .add_overlay(
                OverlayKind::HorizontalLine,
                [DataPoint {
                    price: f64::MAX,
                    ..point(100.0)
                }],
            )
            .expect("max-price overlay adds");
        state.clear_edit_history();
        let before = state.overlays().to_vec();
        let revision = state.revision();
        assert!(!state.translate_overlays(&[OverlayId(1), OverlayId(2)], 0.0, f64::MAX));
        assert_eq!(state.overlays(), before.as_slice());
        assert_eq!(state.revision(), revision);
        assert_eq!(state.history_depth(), (0, 0));
        assert!(
            state.overlays()[1]
                .translate_anchors(0.0, f64::MAX)
                .is_none()
        );
    }

    #[test]
    fn insert_overlays_is_atomic_and_single_history_entry() {
        let mut state = state_with(2);
        let before = state.overlays().to_vec();
        let revision = state.revision();
        let incoming = Overlay::new(OverlayId(10), OverlayKind::HorizontalLine, [point(200.0)])
            .expect("incoming overlay");
        let mut duplicate = incoming.clone();
        duplicate.id = OverlayId(2);
        assert_eq!(
            state.insert_overlays(vec![incoming.clone(), duplicate]),
            Err(OverlayError::DuplicateId {
                index: 1,
                id: OverlayId(2),
            })
        );
        assert_eq!(state.overlays(), before.as_slice());
        assert_eq!(state.revision(), revision);
        assert_eq!(state.history_depth(), (0, 0));

        assert!(state.insert_overlays(vec![incoming.clone()]).is_ok());
        assert_eq!(state.overlays().len(), 3);
        assert_eq!(state.history_depth(), (1, 0));
        assert!(state.undo());
        assert_eq!(state.overlays(), before.as_slice());
        assert_eq!(state.history_depth(), (0, 1));

        assert!(state.begin_edit_transaction());
        assert!(state.insert_overlays(vec![incoming]).is_ok());
        assert!(
            state
                .insert_overlays(vec![
                    Overlay::new(OverlayId(11), OverlayKind::HorizontalLine, [point(201.0)],)
                        .expect("second incoming overlay"),
                ])
                .is_ok()
        );
        assert!(state.commit_edit_transaction());
        assert_eq!(state.overlays().len(), 4);
        assert_eq!(state.history_depth(), (1, 0));
        assert!(state.undo());
        assert_eq!(state.overlays(), before.as_slice());
    }
}
