//! `ChartLinkGroup`：GPUI 多视图联动的共享句柄与成员表。
//!
//! 本模块持有成员弱引用与同步守卫；时间窗口/十字光标同步入口由 Tasks 8–9 加入。
//! 组内只保存 `WeakEntity<KLineChartView>`，不延长视图生命周期；已释放成员在下一次
//! 成员操作时惰性清理。

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{EntityId, WeakEntity};

use crate::view::KLineChartView;

/// 组内共享状态；`syncing` 为后续同步入口的防回灌守卫，本任务保持 false。
struct LinkGroupInner {
    members: Vec<WeakEntity<KLineChartView>>,
    syncing: bool,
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

    /// 当前是否处于联动应用轮次（Tasks 8–9 的同步守卫；本任务恒为 false）。
    #[allow(dead_code)] // Tasks 8–9 的同步入口读取该守卫。
    pub(crate) fn is_syncing(&self) -> bool {
        self.inner.borrow().syncing
    }
}

impl Default for ChartLinkGroup {
    fn default() -> Self {
        Self::new()
    }
}
