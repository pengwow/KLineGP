//! 场景 builder：裁剪矩形去重、确定性图元收集与稳定排序。

use super::layer::{ClipId, Layer};
use super::prim::{Prim, Scene, ScenePrim};
use crate::geometry::Rect;

/// 收集图元与裁剪矩形的场景构造器；`finish` 后按 `(layer, kind_rank, 插入序)` 稳定排序。
#[derive(Clone, Debug, Default)]
pub struct SceneBuilder {
    clips: Vec<Rect>,
    items: Vec<ScenePrim>,
}

impl SceneBuilder {
    /// 创建空 builder（等价于 `Default::default()`）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 追加裁剪矩形（逻辑 px，精确 `Rect` 相等则复用已有 id），返回其 `ClipId`。
    pub fn clip(&mut self, rect: Rect) -> ClipId {
        if let Some(index) = self.clips.iter().position(|existing| *existing == rect) {
            return ClipId(index as u32);
        }
        let index = self.clips.len();
        self.clips.push(rect);
        ClipId(index as u32)
    }

    /// 追加一个图元；同一 `(layer, kind)` 内保持 push 的相对顺序。
    pub fn push(&mut self, layer: Layer, clip: Option<ClipId>, prim: Prim) {
        self.items.push(ScenePrim { layer, clip, prim });
    }

    /// 已追加但尚未排序的图元数量。
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// 是否尚未追加任何图元。
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// 稳定排序后产出场景：先按 `Layer`，再按 Quad→Line→Polyline→Text，最后插入序。
    pub fn finish(mut self) -> Scene {
        self.items
            .sort_by_key(|item| (item.layer, item.prim.kind_rank()));
        Scene {
            clips: self.clips,
            prims: self.items,
        }
    }
}
