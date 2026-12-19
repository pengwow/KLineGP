//! P3 图表状态与 `Action`：常规交互状态修改经 `ChartState::apply`；宿主导入与动态文本
//! 编辑由 `replace_overlays` / `set_overlay_text` 原子校验后直接落盘并 bump revision。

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
    selected_overlay: Option<OverlayId>,
    active_overlay_tool: Option<OverlayKind>,
    revision: u64,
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
            selected_overlay: None,
            active_overlay_tool: None,
            revision: 0,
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

    /// 当前选中的 overlay id（`None` 表示没有选择）。
    pub fn selected_overlay(&self) -> Option<OverlayId> {
        self.selected_overlay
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

    /// 应用一条动作；仅当状态真发生变化时更新 revision 并返回 `true`。
    ///
    /// 非法/无变化动作不修改任何字段，也不 bump revision。
    pub fn apply(&mut self, action: Action) -> bool {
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
                let clears_selection = tool.is_some() && self.selected_overlay.is_some();
                if self.active_overlay_tool == tool && !clears_selection {
                    false
                } else {
                    self.active_overlay_tool = tool;
                    if clears_selection {
                        self.selected_overlay = None;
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
                            self.selected_overlay = Some(id);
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
                if next != self.selected_overlay {
                    self.selected_overlay = next;
                    true
                } else {
                    false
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
                        if self.selected_overlay == Some(id) {
                            self.selected_overlay = None;
                        }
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
                        if !visible && self.selected_overlay == Some(id) {
                            self.selected_overlay = None;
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
            || self.selected_overlay.is_some()
            || self.active_overlay_tool.is_some();
        self.overlays = overlays;
        self.selected_overlay = None;
        self.active_overlay_tool = None;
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
        let id = self.next_overlay_id().ok_or(OverlayError::IdExhausted)?;
        let overlay = Overlay::new(id, kind, anchors)?;
        self.overlays.push(overlay);
        self.revision = self.revision.wrapping_add(1);
        Ok(id)
    }
}
