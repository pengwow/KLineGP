//! P3 图表状态与 `Action`：所有状态修改的唯一落点是 `ChartState::apply`。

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
}

/// 图表交互状态：视口、自动跟随、十字光标与单调 revision。
#[derive(Clone, Debug, PartialEq)]
pub struct ChartState {
    viewport: Viewport,
    auto_follow: bool,
    crosshair: Option<CrosshairState>,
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
    /// 创建初始状态，revision 为 0。
    ///
    /// `bar_width` / `right_padding_ratio` 按 `clamp_viewport` 同规则归一化；
    /// 有限的 `viewport.right` 保留，非有限（含 NaN）归一为 0。状态不负责 clamp
    /// 到数据范围——由 `InteractionMachine::handle` / `data_changed` 产出动作完成。
    pub fn new(viewport: Viewport, auto_follow: bool) -> Self {
        Self {
            viewport: normalize_viewport(viewport),
            auto_follow,
            crosshair: None,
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

    /// 状态 revision：每次成功修改状态都 `wrapping_add(1)`，初始 0；可作 Scene 缓存 key。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 应用一条动作；仅当状态真发生变化时更新 revision 并返回 `true`。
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
}
