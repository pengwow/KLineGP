//! 图表焦点内的可配置快捷键绑定。
//!
//! 默认不添加自定义绑定、保留原有方向键/翻页/缩放/Escape 行为；宿主可添加或覆盖
//! 绑定，或关闭内置键处理。匹配在参数弹窗编辑之后、core 输入状态机之前进行。

use gpui::Keystroke;
use klinegp_core::Modifiers;

/// 快捷键使用的规范化按键。
///
/// `Character` 表示单个可打印 ASCII 键并统一为小写；方向、翻页、缩放、编辑键使用
/// 具名变体，避免把物理键位字符串带进配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HotkeyKey {
    /// 单个可打印 ASCII 字符（字母归一为小写）。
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
    DeleteSelectedOverlay,
    /// 切换深色/浅色基主题（保留主题覆盖）。
    ToggleTheme,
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

/// 图表快捷键配置；默认保留全部内置键且没有自定义绑定。
///
/// 自定义绑定在列表末尾追加；同一按键与修饰键多次绑定时最后一个生效。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyBindings {
    builtin_enabled: bool,
    bindings: Vec<HotkeyBinding>,
}

impl Default for HotkeyBindings {
    fn default() -> Self {
        Self {
            builtin_enabled: true,
            bindings: Vec::new(),
        }
    }
}

impl HotkeyBindings {
    /// 与 default 相同：启用内置导航键，无自定义绑定。
    pub fn new() -> Self {
        Self::default()
    }

    /// 是否在未命中自定义绑定时继续执行原有内置键盘导航。
    pub fn builtin_enabled(&self) -> bool {
        self.builtin_enabled
    }

    /// 启用或禁用未命中自定义绑定时的内置键盘导航（默认启用）。
    pub fn with_builtin_enabled(mut self, enabled: bool) -> Self {
        self.builtin_enabled = enabled;
        self
    }

    /// 追加一条绑定；返回新配置，不修改原值。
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

    /// 当前自定义绑定列表（按追加顺序）。
    pub fn bindings(&self) -> &[HotkeyBinding] {
        &self.bindings
    }

    /// 查找自定义绑定；同一按键/修饰键以后追加的条目为准。
    pub fn action_for(&self, key: HotkeyKey, modifiers: Modifiers) -> Option<HotkeyAction> {
        self.bindings
            .iter()
            .rev()
            .find(|binding| binding.key == key && binding.modifiers == modifiers)
            .map(|binding| binding.action)
    }
}
