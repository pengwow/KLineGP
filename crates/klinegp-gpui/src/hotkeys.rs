//! 图表焦点内的可配置快捷键绑定。
//!
//! 默认不添加显式自定义绑定、保留原有方向键/翻页/缩放/Escape 行为，并提供隐式的
//! 平台主修饰键编辑绑定（复制/剪切/粘贴/再制/全选）、Delete/Backspace 批量删除与
//! `[`/`]` 标记导航（PreviousMarker/NextMarker）。两类显式绑定：
//! `with_binding` 映射到内置 `HotkeyAction` 并直接执行图表动作（同键下优先）；
//! `with_custom_binding` 映射到应用自定义动作 id，命中后发出 `ChartEvent::CustomHotkey`。
//! 也可通过 `with_builtin_enabled(false)` 关闭兜底的内置键处理（不影响两类显式绑定）。
//! 匹配在参数弹窗编辑之后、core 输入状态机之前进行。

use gpui::Keystroke;
use klinegp_core::Modifiers;
use smol_str::SmolStr;
use thiserror::Error;

/// 快捷键使用的规范化按键。
///
/// `Character` 表示单个可打印 ASCII 键并统一为小写；方向、翻页、缩放、编辑键使用
/// 具名变体，避免把物理键位字符串带进配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HotkeyKey {
    /// 单个可打印 ASCII 字符（字母归一为小写）；手动构造该变体时请传 ASCII 小写字母，
    /// 运行时 [`HotkeyKey::from_keystroke`] 已归一为小写。
    Character(char),
    /// 左方向键。
    ArrowLeft,
    /// 右方向键。
    ArrowRight,
    /// 上方向键。
    ArrowUp,
    /// 下方向键。
    ArrowDown,
    /// Home。
    Home,
    /// End。
    End,
    /// PageUp。
    PageUp,
    /// PageDown。
    PageDown,
    /// 放大键（`+` / `=`）。
    Plus,
    /// 缩小键（`-` / `_`）。
    Minus,
    /// Escape。
    Escape,
    /// Delete。
    Delete,
    /// Backspace。
    Backspace,
    /// Enter / Return。
    Enter,
    /// Tab。
    Tab,
    /// 空格键。
    Space,
}

impl HotkeyKey {
    /// 从 GPUI keystroke 的物理键名解析规范化按键；未知键返回 `None`。
    ///
    /// 字母键统一为小写；`+`/`=` 归为 `Plus`，`-`/`_` 归为 `Minus`；
    /// 支持的方向/翻页/编辑键与 `key_from_keystroke` 保持同一命名习惯。
    pub fn from_keystroke(keystroke: &Keystroke) -> Option<Self> {
        let key = keystroke.key.to_ascii_lowercase();
        let named = match key.as_str() {
            "left" | "arrowleft" => Some(Self::ArrowLeft),
            "right" | "arrowright" => Some(Self::ArrowRight),
            "up" | "arrowup" => Some(Self::ArrowUp),
            "down" | "arrowdown" => Some(Self::ArrowDown),
            "home" => Some(Self::Home),
            "end" => Some(Self::End),
            "pageup" => Some(Self::PageUp),
            "pagedown" => Some(Self::PageDown),
            "+" | "=" => Some(Self::Plus),
            "-" | "_" => Some(Self::Minus),
            "escape" | "esc" => Some(Self::Escape),
            "delete" => Some(Self::Delete),
            "backspace" => Some(Self::Backspace),
            "enter" | "return" => Some(Self::Enter),
            "tab" => Some(Self::Tab),
            "space" => Some(Self::Space),
            _ => None,
        };
        if named.is_some() {
            return named;
        }
        let mut chars = key.chars();
        match (chars.next(), chars.next()) {
            (Some(ch), None) if ch.is_ascii_graphic() => {
                Some(Self::Character(ch.to_ascii_lowercase()))
            }
            _ => match keystroke.key_char.as_deref() {
                Some("+") => Some(Self::Plus),
                Some("-") => Some(Self::Minus),
                Some(" ") => Some(Self::Space),
                _ => None,
            },
        }
    }
}

/// 可由快捷键触发的图表动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HotkeyAction {
    /// 向左平移一小步（默认 Left）。
    ScrollLeft,
    /// 向右平移一小步（默认 Right）。
    ScrollRight,
    /// 向左翻一页（默认 PageUp）。
    ScrollPageUp,
    /// 向右翻一页（默认 PageDown）。
    ScrollPageDown,
    /// 跳到允许的最左位置（默认 Home）。
    ScrollToStart,
    /// 跳到最右自动跟随位置（默认 End）。
    ScrollToEnd,
    /// 回到实时/最新位置并恢复自动跟随。
    ScrollToRealTime,
    /// 以绘图区中心为锚放大（默认 `+`/`=`）。
    ZoomIn,
    /// 以绘图区中心为锚缩小（默认 `-`/`_`）。
    ZoomOut,
    /// 取消交互/清除十字光标（默认 Escape）。
    Cancel,
    /// 删除当前选中的未锁定 Overlay。
    /// 兼容旧宿主；不再带默认键位，默认 Delete/Backspace 使用 [`Self::DeleteSelectedOverlays`]。
    DeleteSelectedOverlay,
    /// 复制全部选中对象到 View 内部剪贴板片段。
    CopySelectedOverlays,
    /// 剪切全部选中的未锁定对象；含锁定对象时整体拒绝。
    CutSelectedOverlays,
    /// 将 View 内部片段粘贴到当前序列。
    PasteOverlays,
    /// 再制全部选中对象（时间偏移为相邻 closed bar 跨度中位数 ×10）。
    DuplicateSelectedOverlays,
    /// 选中全部可见对象。
    SelectAllOverlays,
    /// 删除全部选中的未锁定对象。
    DeleteSelectedOverlays,
    /// 切换深色/浅色基主题（保留主题覆盖）。
    ToggleTheme,
    /// 固定并显示时间上前一个可导航的事件标记（默认 `[`；无目标时不消费该键）。
    PreviousMarker,
    /// 固定并显示时间上后一个可导航的事件标记（默认 `]`；无目标时不消费该键）。
    NextMarker,
    /// 吞掉该键但不执行动作。
    Suppress,
}

/// 一条按键、修饰键与动作的绑定；匹配要求全部五个修饰键精确相等。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HotkeyBinding {
    /// 规范化按键。
    pub key: HotkeyKey,
    /// 必须精确匹配的修饰键快照（默认全 false）。
    pub modifiers: Modifiers,
    /// 匹配后执行的动作。
    pub action: HotkeyAction,
}

impl HotkeyBinding {
    /// 构造一条绑定。
    pub const fn new(key: HotkeyKey, modifiers: Modifiers, action: HotkeyAction) -> Self {
        Self {
            key,
            modifiers,
            action,
        }
    }
}

/// 应用自定义快捷键绑定：命中后派发 `ChartEvent::CustomHotkey`。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CustomHotkeyBinding {
    /// 应用自定义动作标识（非空且不超过 128 字节）。
    pub id: SmolStr,
    /// 触发按键。
    pub key: HotkeyKey,
    /// 触发修饰键组合。
    pub modifiers: Modifiers,
}

/// 构造 [`CustomHotkeyBinding`] 时的参数校验错误。
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum HotkeyBindingError {
    /// 动作 id 为空或只包含空白字符。
    #[error("custom hotkey id must not be empty or whitespace")]
    EmptyId,
    /// 动作 id 超过 128 字节。
    #[error("custom hotkey id must be at most 128 bytes")]
    IdTooLong,
}

impl CustomHotkeyBinding {
    /// 构造一条应用自定义快捷键绑定；`id` 非全空白且 UTF-8 字节长度不超过 128。
    pub fn new(
        id: impl Into<SmolStr>,
        key: HotkeyKey,
        modifiers: Modifiers,
    ) -> Result<Self, HotkeyBindingError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(HotkeyBindingError::EmptyId);
        }
        if id.len() > 128 {
            return Err(HotkeyBindingError::IdTooLong);
        }
        Ok(Self { id, key, modifiers })
    }
}

/// 图表快捷键配置；默认保留全部内置键且没有显式自定义绑定。
///
/// `with_binding` 添加映射到内置 `HotkeyAction` 的绑定；`with_custom_binding` 添加映射到应用
/// 动作 id 的自定义绑定。同一按键与修饰键下，`with_binding` 绑定优先于 `with_custom_binding`；
/// 同类绑定内部按追加顺序排列，后追加者优先。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyBindings {
    builtin_enabled: bool,
    bindings: Vec<HotkeyBinding>,
    custom_bindings: Vec<CustomHotkeyBinding>,
}

impl Default for HotkeyBindings {
    fn default() -> Self {
        Self {
            builtin_enabled: true,
            bindings: Vec::new(),
            custom_bindings: Vec::new(),
        }
    }
}

/// 平台主修饰键：macOS 为 Command，其他平台为 Control。
fn platform_primary_modifiers() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers {
            platform: true,
            ..Modifiers::default()
        }
    } else {
        Modifiers {
            control: true,
            ..Modifiers::default()
        }
    }
}

impl HotkeyBindings {
    /// 与 default 相同：启用内置导航键，无自定义绑定。
    pub fn new() -> Self {
        Self::default()
    }

    /// 当前平台的默认绑定表：主修饰键 + C/X/V/D/A、Delete/Backspace，以及
    /// 无修饰键的 `[`（PreviousMarker）与 `]`（NextMarker）。
    ///
    /// 这些绑定不属于显式 [`Self::bindings`] 列表；View 在显式动作绑定与自定义绑定
    /// 均未命中后才查询，因此不会覆盖用户自定义绑定。每个按键组合只出现一次。
    pub fn default_bindings() -> Vec<HotkeyBinding> {
        let primary = platform_primary_modifiers();
        vec![
            HotkeyBinding::new(
                HotkeyKey::Character('c'),
                primary,
                HotkeyAction::CopySelectedOverlays,
            ),
            HotkeyBinding::new(
                HotkeyKey::Character('x'),
                primary,
                HotkeyAction::CutSelectedOverlays,
            ),
            HotkeyBinding::new(
                HotkeyKey::Character('v'),
                primary,
                HotkeyAction::PasteOverlays,
            ),
            HotkeyBinding::new(
                HotkeyKey::Character('d'),
                primary,
                HotkeyAction::DuplicateSelectedOverlays,
            ),
            HotkeyBinding::new(
                HotkeyKey::Character('a'),
                primary,
                HotkeyAction::SelectAllOverlays,
            ),
            HotkeyBinding::new(
                HotkeyKey::Delete,
                Modifiers::default(),
                HotkeyAction::DeleteSelectedOverlays,
            ),
            HotkeyBinding::new(
                HotkeyKey::Backspace,
                Modifiers::default(),
                HotkeyAction::DeleteSelectedOverlays,
            ),
            HotkeyBinding::new(
                HotkeyKey::Character('['),
                Modifiers::default(),
                HotkeyAction::PreviousMarker,
            ),
            HotkeyBinding::new(
                HotkeyKey::Character(']'),
                Modifiers::default(),
                HotkeyAction::NextMarker,
            ),
        ]
    }

    /// 查询当前平台默认键位动作（编辑键与 `[`/`]` 标记导航）；关闭内置键处理后返回 `None`。
    pub fn default_action_for(&self, key: HotkeyKey, modifiers: Modifiers) -> Option<HotkeyAction> {
        if !self.builtin_enabled {
            return None;
        }
        Self::default_bindings()
            .into_iter()
            .find(|binding| binding.key == key && binding.modifiers == modifiers)
            .map(|binding| binding.action)
    }

    /// 是否在未命中显式绑定（含内置动作绑定与应用自定义绑定）时继续执行原有内置键盘导航。
    pub fn builtin_enabled(&self) -> bool {
        self.builtin_enabled
    }

    /// 启用或禁用未命中显式绑定时的内置键盘导航（默认启用；不影响已添加的显式绑定）。
    pub fn with_builtin_enabled(mut self, enabled: bool) -> Self {
        self.builtin_enabled = enabled;
        self
    }

    /// 追加一条内置动作绑定（映射到 `HotkeyAction`）；返回新配置，不修改原值。
    ///
    /// 与 [`Self::with_custom_binding`] 绑到同一按键和修饰键时，内置动作绑定优先执行。
    pub fn with_binding(
        mut self,
        key: HotkeyKey,
        modifiers: Modifiers,
        action: HotkeyAction,
    ) -> Self {
        self.bindings
            .push(HotkeyBinding::new(key, modifiers, action));
        self
    }

    /// 当前内置动作绑定列表（按追加顺序）。
    pub fn bindings(&self) -> &[HotkeyBinding] {
        &self.bindings
    }

    /// 查找内置动作绑定；同一按键/修饰键以后追加的条目为准。
    pub fn action_for(&self, key: HotkeyKey, modifiers: Modifiers) -> Option<HotkeyAction> {
        self.bindings
            .iter()
            .rev()
            .find(|binding| binding.key == key && binding.modifiers == modifiers)
            .map(|binding| binding.action)
    }

    /// 追加一条应用自定义快捷键绑定（映射到自定义动作 id，命中后发出 `ChartEvent::CustomHotkey`）。
    ///
    /// 同一按键与修饰键多次绑定时后追加的优先；若同一组合还存在 [`Self::with_binding`]
    /// 添加的内置动作绑定，则内置动作绑定先匹配，自定义绑定不会触发。
    pub fn with_custom_binding(mut self, binding: CustomHotkeyBinding) -> Self {
        self.custom_bindings.push(binding);
        self
    }

    /// 当前应用自定义快捷键绑定列表（按追加顺序）。
    pub fn custom_bindings(&self) -> &[CustomHotkeyBinding] {
        &self.custom_bindings
    }

    /// 查找应用自定义动作 id；同一按键/修饰键以后追加的条目为准。
    ///
    /// 公开字段允许绕过 [`CustomHotkeyBinding::new`] 构造非法 id，这里会忽略空白或超过
    /// 128 字节的无效 id 条目，避免把不可路由的事件发给宿主。
    pub fn custom_action_for(&self, key: HotkeyKey, modifiers: Modifiers) -> Option<&SmolStr> {
        self.custom_bindings
            .iter()
            .rev()
            .find(|binding| {
                binding.key == key
                    && binding.modifiers == modifiers
                    && !binding.id.trim().is_empty()
                    && binding.id.len() <= 128
            })
            .map(|binding| &binding.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding(id: impl Into<smol_str::SmolStr>) -> CustomHotkeyBinding {
        CustomHotkeyBinding::new(id, HotkeyKey::Character('k'), Modifiers::default())
            .expect("valid non-empty id within 128 bytes")
    }

    #[test]
    fn custom_hotkey_binding_validates_id_boundaries() {
        for invalid in ["", "   ", "\t\n"] {
            assert_eq!(
                CustomHotkeyBinding::new(invalid, HotkeyKey::Character('k'), Modifiers::default()),
                Err(HotkeyBindingError::EmptyId),
                "whitespace-only id must be rejected"
            );
        }
        assert_eq!(
            CustomHotkeyBinding::new(
                "a".repeat(129),
                HotkeyKey::Character('k'),
                Modifiers::default()
            ),
            Err(HotkeyBindingError::IdTooLong)
        );

        // 按字节数而非字符数限制：多字节字符也不能绕过 128 字节上限。
        let multibyte_129 = "é".repeat(64) + "a";
        assert_eq!(multibyte_129.len(), 129);
        assert_eq!(
            CustomHotkeyBinding::new(
                multibyte_129,
                HotkeyKey::Character('k'),
                Modifiers::default()
            ),
            Err(HotkeyBindingError::IdTooLong)
        );

        let max_id = "a".repeat(128);
        let max_binding = CustomHotkeyBinding::new(
            max_id.clone(),
            HotkeyKey::Character('k'),
            Modifiers::default(),
        )
        .expect("128 bytes is allowed");
        assert_eq!(max_binding.id.as_str(), max_id);

        let exact = CustomHotkeyBinding::new(
            "my-action",
            HotkeyKey::ArrowLeft,
            Modifiers {
                control: true,
                ..Modifiers::default()
            },
        )
        .expect("normal id is accepted");
        assert_eq!(exact.id.as_str(), "my-action");
        assert_eq!(exact.key, HotkeyKey::ArrowLeft);
        assert!(exact.modifiers.control);
    }

    #[test]
    fn custom_action_for_is_last_wins_and_ignores_empty_public_id() {
        let plain = Modifiers::default();
        let ctrl = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        let key = HotkeyKey::Character('k');
        let bindings = HotkeyBindings::new()
            .with_custom_binding(CustomHotkeyBinding::new("a", key, plain).unwrap())
            .with_custom_binding(CustomHotkeyBinding::new("b", key, plain).unwrap())
            .with_custom_binding(CustomHotkeyBinding::new("ctrl-a", key, ctrl).unwrap());

        assert_eq!(bindings.custom_bindings().len(), 3);
        assert_eq!(
            bindings.custom_action_for(key, plain).map(|id| id.as_str()),
            Some("b")
        );
        assert_eq!(
            bindings.custom_action_for(key, ctrl).map(|id| id.as_str()),
            Some("ctrl-a")
        );
        assert_eq!(
            bindings.custom_action_for(HotkeyKey::Character('j'), plain),
            None
        );

        // 字段公开允许字面量构造，查询侧必须兜底忽略绕过 new 构造的空 id（含后追加覆盖场景）。
        let bypassed = HotkeyBindings::new()
            .with_custom_binding(binding("valid"))
            .with_custom_binding(CustomHotkeyBinding {
                id: smol_str::SmolStr::default(),
                key,
                modifiers: plain,
            });
        assert_eq!(
            bypassed.custom_action_for(key, plain).map(|id| id.as_str()),
            Some("valid"),
            "empty public id appended later must be skipped"
        );

        // 结构体字面量绕过 new：全空白 id 与超过 128 字节的 id 同样不可路由，须被查询侧忽略。
        let whitespace_bypass = HotkeyBindings::new()
            .with_custom_binding(binding("valid"))
            .with_custom_binding(CustomHotkeyBinding {
                id: "   ".into(),
                key,
                modifiers: plain,
            });
        assert_eq!(
            whitespace_bypass
                .custom_action_for(key, plain)
                .map(|id| id.as_str()),
            Some("valid"),
            "whitespace-only public id must be skipped"
        );
        assert_eq!(
            HotkeyBindings::new()
                .with_custom_binding(CustomHotkeyBinding {
                    id: "   ".into(),
                    key,
                    modifiers: plain,
                })
                .custom_action_for(key, plain),
            None
        );
        assert_eq!(
            HotkeyBindings::new()
                .with_custom_binding(CustomHotkeyBinding {
                    id: "a".repeat(129).into(),
                    key,
                    modifiers: plain,
                })
                .custom_action_for(key, plain),
            None,
            "id longer than 128 bytes must be skipped even when constructed via struct literal"
        );
    }

    #[test]
    fn default_edit_bindings_use_platform_primary_and_stay_separate() {
        let bindings = HotkeyBindings::new();
        assert!(bindings.bindings().is_empty());
        let primary = super::platform_primary_modifiers();
        for (key, action) in [
            (
                HotkeyKey::Character('c'),
                HotkeyAction::CopySelectedOverlays,
            ),
            (HotkeyKey::Character('x'), HotkeyAction::CutSelectedOverlays),
            (HotkeyKey::Character('v'), HotkeyAction::PasteOverlays),
            (
                HotkeyKey::Character('d'),
                HotkeyAction::DuplicateSelectedOverlays,
            ),
            (HotkeyKey::Character('a'), HotkeyAction::SelectAllOverlays),
        ] {
            assert_eq!(bindings.default_action_for(key, primary), Some(action));
            assert_eq!(
                bindings.default_action_for(key, Modifiers::default()),
                None,
                "plain keys must not trigger default edits"
            );
            assert_eq!(
                bindings.action_for(key, primary),
                None,
                "defaults are not explicit bindings"
            );
        }
        for key in [HotkeyKey::Delete, HotkeyKey::Backspace] {
            assert_eq!(
                bindings.default_action_for(key, Modifiers::default()),
                Some(HotkeyAction::DeleteSelectedOverlays)
            );
            assert_eq!(
                bindings.default_action_for(key, primary),
                None,
                "Delete/Backspace defaults are not primary-modified"
            );
        }
        let disabled = bindings.clone().with_builtin_enabled(false);
        assert_eq!(
            disabled.default_action_for(HotkeyKey::Character('c'), primary),
            None,
            "builtin_enabled(false) also disables default edits"
        );
        let defaults = HotkeyBindings::default_bindings();
        assert_eq!(defaults.len(), 9);
        for (index, first) in defaults.iter().enumerate() {
            for second in &defaults[index + 1..] {
                assert_ne!((first.key, first.modifiers), (second.key, second.modifiers));
            }
        }
    }

    #[test]
    fn default_brackets_navigate_markers_and_respect_builtin_gate() {
        let bindings = HotkeyBindings::new();
        assert_eq!(
            bindings.default_action_for(HotkeyKey::Character('['), Modifiers::default()),
            Some(HotkeyAction::PreviousMarker)
        );
        assert_eq!(
            bindings.default_action_for(HotkeyKey::Character(']'), Modifiers::default()),
            Some(HotkeyAction::NextMarker)
        );
        assert_eq!(
            bindings.action_for(HotkeyKey::Character('['), Modifiers::default()),
            None,
            "default brackets are not explicit bindings"
        );
        assert_eq!(
            bindings.default_action_for(
                HotkeyKey::Character(']'),
                Modifiers {
                    shift: true,
                    ..Modifiers::default()
                }
            ),
            None,
            "modifiers must match exactly"
        );

        let disabled = HotkeyBindings::new().with_builtin_enabled(false);
        for key in [HotkeyKey::Character('['), HotkeyKey::Character(']')] {
            assert_eq!(
                disabled.default_action_for(key, Modifiers::default()),
                None,
                "builtin_enabled(false) also disables default marker navigation"
            );
        }

        let explicit = disabled.with_binding(
            HotkeyKey::Character(']'),
            Modifiers::default(),
            HotkeyAction::NextMarker,
        );
        assert_eq!(
            explicit.default_action_for(HotkeyKey::Character(']'), Modifiers::default()),
            None
        );
        assert_eq!(
            explicit.action_for(HotkeyKey::Character(']'), Modifiers::default()),
            Some(HotkeyAction::NextMarker),
            "explicit bindings still resolve with builtin disabled"
        );

        let overridden = HotkeyBindings::new().with_binding(
            HotkeyKey::Character(']'),
            Modifiers::default(),
            HotkeyAction::PreviousMarker,
        );
        assert_eq!(
            overridden.action_for(HotkeyKey::Character(']'), Modifiers::default()),
            Some(HotkeyAction::PreviousMarker),
            "explicit binding wins over the default bracket action"
        );
        assert_eq!(
            overridden.default_action_for(HotkeyKey::Character(']'), Modifiers::default()),
            Some(HotkeyAction::NextMarker),
            "the default remains as the fallback before explicit lookup"
        );
        assert_eq!(
            HotkeyKey::from_keystroke(&Keystroke::parse("[").expect("valid keystroke")),
            Some(HotkeyKey::Character('['))
        );
        assert_eq!(
            HotkeyKey::from_keystroke(&Keystroke::parse("]").expect("valid keystroke")),
            Some(HotkeyKey::Character(']'))
        );
    }
}
