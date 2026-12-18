//! 实时脏标记：合并多次 tick 更新，每帧最多消费一次。

/// 实时更新脏标记。
///
/// `mark` 只置位并累计 `marks`，不会重复消费；`take` 在 dirty 时清位、累计 `consumes`
/// 并返回 `true`，否则返回 `false`。`marks` / `consumes` 为生命周期累计统计，`clear`
/// 只清除待消费的 dirty 位，不回退统计。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DirtyFlag {
    dirty: bool,
    marks: u64,
    consumes: u64,
}

impl DirtyFlag {
    /// 创建干净的标记（dirty=false，统计均为 0）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 当前是否待消费。
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// 标记 dirty 并累计 `marks`（无论是否已 dirty）；返回本次是否从 clean 变为 dirty。
    pub fn mark(&mut self) -> bool {
        self.marks = self.marks.wrapping_add(1);
        let was_dirty = self.dirty;
        self.dirty = true;
        !was_dirty
    }

    /// 消费一次脏标记：原本 dirty 则清为 clean、`consumes += 1` 并返回 `true`；
    /// 否则返回 `false`（不会多消费）。
    pub fn take(&mut self) -> bool {
        if self.dirty {
            self.dirty = false;
            self.consumes = self.consumes.wrapping_add(1);
            true
        } else {
            false
        }
    }

    /// 累计 `mark` 调用次数。
    pub fn marks(&self) -> u64 {
        self.marks
    }

    /// 累计成功消费（`take` 返回 `true`）次数。
    pub fn consumes(&self) -> u64 {
        self.consumes
    }

    /// 清除待消费的 dirty 位（保留 `marks` / `consumes` 累计统计）。
    pub fn clear(&mut self) {
        self.dirty = false;
    }
}
