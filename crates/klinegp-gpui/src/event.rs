//! GPUI 输入事件到 scene-local 逻辑坐标与 core `InputEvent` 的纯换算辅助。
//!
//! 本模块不依赖 View 状态：保留 P2 的单位换算 / 按钮枚举 / 滚轮方向 helper，并新增
//! GPUI 鼠标、滚轮、键盘到 core `InputEvent` 的翻译；不执行状态机，也不修改任何状态。
//! 所有位置输入均为窗口逻辑 px，输出为 scene-local 逻辑 px（f64）。

use gpui::{
    KeyDownEvent, Keystroke, Modifiers as GpuiModifiers, MouseButton as GpuiMouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent,
};
use klinegp_core::{
    InputEvent, Key, Modifiers as CoreModifiers, MouseButton as CoreMouseButton, Point as CorePoint,
};

/// 滚轮缩放灵敏度：`factor = exp(-dy_spec * 0.002)`，`dy_spec` 单位为逻辑 px。
///
/// 直接复用 core 的常量，保证 GPUI 翻译与纯计算状态机只有同一数值来源。
pub use klinegp_core::WHEEL_ZOOM_SENSITIVITY;

/// 简短指针按钮枚举（core 不依赖 GPUI 类型）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerButton {
    /// 左键。
    Left,
    /// 右键。
    Right,
    /// 中键。
    Middle,
    /// 导航键或未知按钮。
    Other,
}

/// 与平台无关的修饰键状态快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PointerModifiers {
    /// Control（macOS 上为 Control 键）。
    pub control: bool,
    /// Alt / Option。
    pub alt: bool,
    /// Shift。
    pub shift: bool,
    /// Command（macOS）/ Windows 键 / Super 键。
    pub platform: bool,
    /// Fn 功能键。
    pub function: bool,
}

/// 将窗口逻辑像素位置减去 `bounds.origin`，返回 scene-local 逻辑 px（f64）。
///
/// `position` 与 `origin` 均为窗口逻辑 px；返回值单位同为逻辑 px，但轴类型改为 f64
/// 以交给 core 的布局/视口函数。
pub fn local_position(position: Point<Pixels>, origin: Point<Pixels>) -> Point<f64> {
    Point {
        x: (position.x - origin.x).to_f64(),
        y: (position.y - origin.y).to_f64(),
    }
}

/// 将 GPUI `ScrollDelta` 统一为逻辑 px：`Pixels` 直取，`Lines` 乘 `line_height`。
///
/// `line_height` 单位为逻辑 px；返回值 `x`/`y` 均为逻辑 px。
pub fn scroll_pixel_delta(delta: ScrollDelta, line_height: Pixels) -> Point<Pixels> {
    delta.pixel_delta(line_height)
}

/// 把 GPUI 原始滚动 delta 归一为规格使用的 `dy_spec`（逻辑 px）。
///
/// P0 在 macOS / GPUI 0.3.0 实测：滚轮向上产生正的 `pixel_delta.y`，而规格约定
/// 向上为负（向上放大）。因此在事件边界取反：`dy_spec = -pixel_delta.y`。
pub fn scroll_dy_spec(delta: ScrollDelta, line_height: Pixels) -> f64 {
    -scroll_pixel_delta(delta, line_height).y.to_f64()
}

/// 将规格 `dy_spec`（逻辑 px，向上为负）转换为缩放倍率。
///
/// `factor = exp(-dy_spec * 0.002)`；向上滚（`dy_spec < 0`）时 `factor > 1` 放大。
pub fn wheel_factor(dy_spec: f64) -> f64 {
    if !dy_spec.is_finite() {
        return 1.0;
    }
    (-dy_spec * WHEEL_ZOOM_SENSITIVITY).exp()
}

/// 一步滚轮事件对应的缩放倍率（已包含方向归一与 `exp` 公式）。
pub fn wheel_zoom_factor(delta: ScrollDelta, line_height: Pixels) -> f64 {
    wheel_factor(scroll_dy_spec(delta, line_height))
}

/// 将 GPUI `MouseButton` 映射为 core 的 [`CoreMouseButton`]。
///
/// 导航键（后退/前进）在 P3 中统一视为 `Other`，不会被状态机消费。
pub fn mouse_button_to_core(button: GpuiMouseButton) -> CoreMouseButton {
    match button {
        GpuiMouseButton::Left => CoreMouseButton::Left,
        GpuiMouseButton::Right => CoreMouseButton::Right,
        GpuiMouseButton::Middle => CoreMouseButton::Middle,
        GpuiMouseButton::Navigate(_) => CoreMouseButton::Other,
    }
}

/// 将 GPUI `Modifiers` 快照映射为 core 的 [`CoreModifiers`]（保留全部五个字段）。
pub fn modifiers_to_core(modifiers: &GpuiModifiers) -> CoreModifiers {
    CoreModifiers {
        control: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        platform: modifiers.platform,
        function: modifiers.function,
    }
}

/// 将 GPUI `MouseButton` 映射为简短 [`PointerButton`]（P2 兼容 helper）。
pub fn pointer_button(button: GpuiMouseButton) -> PointerButton {
    match button {
        GpuiMouseButton::Left => PointerButton::Left,
        GpuiMouseButton::Right => PointerButton::Right,
        GpuiMouseButton::Middle => PointerButton::Middle,
        GpuiMouseButton::Navigate(_) => PointerButton::Other,
    }
}

/// 将 GPUI `Modifiers` 快照映射为 [`PointerModifiers`]（P2 兼容 helper）。
pub fn pointer_modifiers(modifiers: &GpuiModifiers) -> PointerModifiers {
    PointerModifiers {
        control: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        platform: modifiers.platform,
        function: modifiers.function,
    }
}

/// 把 GPUI 键盘事件里的 key / key_char 归一为 core [`Key`]。
///
/// 支持 `left` / `right` / `home` / `end` / `pageup` / `pagedown` / `escape` /
/// `delete` / `backspace` / `+` / `=` / `-` / `_`（ASCII 大小写不敏感），并在
/// `key_char` 为 `+` 或 `-` 时补足跨键盘布局的识别。未知键返回 `Key::Other`。
///
/// core 没有独立 Backspace 变体，因此将 Backspace 视作 Delete；P3 对两者均不消费、
/// 不产生 Action，不会改变图表状态。
pub fn key_from_keystroke(keystroke: &Keystroke) -> Key {
    let key = keystroke.key.to_ascii_lowercase();
    match key.as_str() {
        "left" | "arrowleft" => Key::ArrowLeft,
        "right" | "arrowright" => Key::ArrowRight,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "escape" | "esc" => Key::Escape,
        "delete" | "backspace" => Key::Delete,
        "+" | "=" => Key::Plus,
        "-" | "_" => Key::Minus,
        _ => match keystroke.key_char.as_deref() {
            Some("+") => Key::Plus,
            Some("-") => Key::Minus,
            _ => Key::Other,
        },
    }
}

fn core_point(position: Point<f64>) -> CorePoint {
    CorePoint {
        x: position.x,
        y: position.y,
    }
}

/// 将 GPUI 的 MouseDown 转为 scene-local 的 core [`InputEvent::MouseDown`]。
///
/// 鼠标选择只识别平台主修饰键：macOS 取 Command，其他平台取 Ctrl，并统一映射到
/// core `Modifiers.platform`；Shift/Alt/Fn 等其他修饰键不触发多选切换。
pub fn mouse_down_core(event: &MouseDownEvent, origin: Point<Pixels>) -> InputEvent {
    let mut modifiers = modifiers_to_core(&event.modifiers);
    modifiers.platform = if cfg!(target_os = "macos") {
        event.modifiers.platform
    } else {
        event.modifiers.control
    };
    InputEvent::MouseDown {
        pos: core_point(local_position(event.position, origin)),
        button: mouse_button_to_core(event.button),
        modifiers,
    }
}

/// 将 GPUI 的 MouseMove 转为 scene-local 的 core [`InputEvent::MouseMove`]。
pub fn mouse_move_core(event: &MouseMoveEvent, origin: Point<Pixels>) -> InputEvent {
    InputEvent::MouseMove {
        pos: core_point(local_position(event.position, origin)),
        pressed: event.pressed_button.map(mouse_button_to_core),
    }
}

/// 将 GPUI 的 MouseUp 转为 scene-local 的 core [`InputEvent::MouseUp`]。
pub fn mouse_up_core(event: &MouseUpEvent, origin: Point<Pixels>) -> InputEvent {
    InputEvent::MouseUp {
        pos: core_point(local_position(event.position, origin)),
        button: mouse_button_to_core(event.button),
    }
}

/// 将 GPUI Scroll 转为 core [`InputEvent::Wheel`]。
///
/// `delta_y` 取 P2 已验证方向的 `dy_spec`（向上为负）；`delta_x` 保留原始
/// `pixel_delta.x` 的 f64 值（P3 不消费）。`line_height` 与 delta 同为单位逻辑 px。
pub fn scroll_core(event: &ScrollEvent, origin: Point<Pixels>, line_height: Pixels) -> InputEvent {
    let pixel = scroll_pixel_delta(event.delta, line_height);
    InputEvent::Wheel {
        pos: core_point(local_position(event.position, origin)),
        delta_x: pixel.x.to_f64(),
        delta_y: -pixel.y.to_f64(),
    }
}

/// 将 GPUI 的 KeyDown 转为 core [`InputEvent::Key`]，携带同一 keystroke 的修饰键。
pub fn key_down_core(event: &KeyDownEvent) -> InputEvent {
    InputEvent::Key {
        key: key_from_keystroke(&event.keystroke),
        modifiers: modifiers_to_core(&event.keystroke.modifiers),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{NavigationDirection, point, px};

    #[test]
    fn local_position_subtracts_window_origin_and_changes_units_to_f64() {
        let local = local_position(point(px(300.0), px(95.0)), point(px(95.0), px(40.0)));
        assert_eq!(local.x, 205.0);
        assert_eq!(local.y, 55.0);
        let same_origin = local_position(point(px(12.5), px(-3.0)), point(px(0.0), px(0.0)));
        assert_eq!(same_origin.x, 12.5);
        assert_eq!(same_origin.y, -3.0);
    }

    #[test]
    fn lines_scroll_uses_line_height_and_inverts_the_measured_wheel_sign() {
        let line_height = px(26.0);
        let wheel_up = ScrollDelta::Lines(point(0.0, 3.0));
        let wheel_down = ScrollDelta::Lines(point(0.0, -3.0));
        assert_eq!(scroll_pixel_delta(wheel_up, line_height).y, px(78.0));
        assert_eq!(scroll_dy_spec(wheel_up, line_height), -78.0);
        assert_eq!(scroll_dy_spec(wheel_down, line_height), 78.0);
        assert!(wheel_factor(scroll_dy_spec(wheel_up, line_height)) > 1.0);
        assert!(wheel_factor(scroll_dy_spec(wheel_down, line_height)) < 1.0);
        let expected_up = (78.0_f64 * 0.002).exp();
        assert!((wheel_zoom_factor(wheel_up, line_height) - expected_up).abs() < 1e-12);
    }

    #[test]
    fn pixel_scroll_is_taken_as_logical_pixels_directly() {
        let delta_up = ScrollDelta::Pixels(point(px(0.0), px(10.0)));
        let delta_down = ScrollDelta::Pixels(point(px(0.0), px(-10.0)));
        let line_height = px(26.0);
        assert_eq!(scroll_pixel_delta(delta_up, line_height).y, px(10.0));
        assert_eq!(scroll_dy_spec(delta_up, line_height), -10.0);
        assert!(wheel_zoom_factor(delta_up, line_height) > 1.0);
        assert!(wheel_zoom_factor(delta_down, line_height) < 1.0);
        assert_eq!(wheel_factor(f64::NAN), 1.0);
    }

    #[test]
    fn button_and_modifier_mappings_are_exhaustive_conversions() {
        assert_eq!(pointer_button(GpuiMouseButton::Left), PointerButton::Left);
        assert_eq!(pointer_button(GpuiMouseButton::Right), PointerButton::Right);
        assert_eq!(
            pointer_button(GpuiMouseButton::Middle),
            PointerButton::Middle
        );
        assert_eq!(
            pointer_button(GpuiMouseButton::Navigate(NavigationDirection::Back)),
            PointerButton::Other
        );
        assert_eq!(
            mouse_button_to_core(GpuiMouseButton::Left),
            CoreMouseButton::Left
        );
        assert_eq!(
            mouse_button_to_core(GpuiMouseButton::Right),
            CoreMouseButton::Right
        );
        assert_eq!(
            mouse_button_to_core(GpuiMouseButton::Middle),
            CoreMouseButton::Middle
        );
        assert_eq!(
            mouse_button_to_core(GpuiMouseButton::Navigate(NavigationDirection::Forward)),
            CoreMouseButton::Other
        );
        let modifiers = GpuiModifiers {
            control: true,
            alt: false,
            shift: true,
            platform: false,
            function: true,
        };
        let mapped = pointer_modifiers(&modifiers);
        assert_eq!(
            mapped,
            PointerModifiers {
                control: true,
                alt: false,
                shift: true,
                platform: false,
                function: true,
            }
        );
        assert_eq!(
            pointer_modifiers(&GpuiModifiers::none()),
            PointerModifiers::default()
        );
        let core = modifiers_to_core(&modifiers);
        assert_eq!(
            core,
            CoreModifiers {
                control: true,
                alt: false,
                shift: true,
                platform: false,
                function: true,
            }
        );
        assert_eq!(
            modifiers_to_core(&GpuiModifiers::none()),
            CoreModifiers::default()
        );
    }

    #[test]
    fn core_mouse_translations_subtract_origin_and_map_buttons() {
        let origin = point(px(10.0), px(20.0));
        let position = point(px(110.0), px(70.0));
        let down = MouseDownEvent {
            button: GpuiMouseButton::Left,
            position,
            ..Default::default()
        };
        assert_eq!(
            mouse_down_core(&down, origin),
            InputEvent::MouseDown {
                pos: CorePoint { x: 100.0, y: 50.0 },
                button: CoreMouseButton::Left,
                modifiers: CoreModifiers::default(),
            }
        );
        let moved = MouseMoveEvent {
            position,
            pressed_button: Some(GpuiMouseButton::Right),
            ..Default::default()
        };
        assert_eq!(
            mouse_move_core(&moved, origin),
            InputEvent::MouseMove {
                pos: CorePoint { x: 100.0, y: 50.0 },
                pressed: Some(CoreMouseButton::Right),
            }
        );
        let up = MouseUpEvent {
            button: GpuiMouseButton::Middle,
            position,
            ..Default::default()
        };
        assert_eq!(
            mouse_up_core(&up, origin),
            InputEvent::MouseUp {
                pos: CorePoint { x: 100.0, y: 50.0 },
                button: CoreMouseButton::Middle,
            }
        );
    }

    #[test]
    fn core_scroll_translation_uses_dy_spec_and_keeps_raw_delta_x() {
        let origin = point(px(15.0), px(5.0));
        let position = point(px(45.0), px(25.0));
        let event = ScrollEvent {
            position,
            delta: ScrollDelta::Lines(point(2.0, 3.0)),
            modifiers: GpuiModifiers::none(),
            touch_phase: gpui::TouchPhase::Moved,
            source: gpui::ScrollSource::Pointer,
        };
        assert_eq!(
            scroll_core(&event, origin, px(26.0)),
            InputEvent::Wheel {
                pos: CorePoint { x: 30.0, y: 20.0 },
                delta_x: 52.0,
                delta_y: -78.0,
            }
        );
        let pixel_event = ScrollEvent {
            delta: ScrollDelta::Pixels(point(px(-4.0), px(-10.0))),
            ..event
        };
        assert_eq!(
            scroll_core(&pixel_event, origin, px(26.0)),
            InputEvent::Wheel {
                pos: CorePoint { x: 30.0, y: 20.0 },
                delta_x: -4.0,
                delta_y: 10.0,
            }
        );
        assert_eq!(WHEEL_ZOOM_SENSITIVITY, klinegp_core::WHEEL_ZOOM_SENSITIVITY);
    }

    fn keystroke(key: &str, key_char: Option<&str>, modifiers: GpuiModifiers) -> Keystroke {
        Keystroke {
            key: key.to_string(),
            key_char: key_char.map(str::to_string),
            modifiers,
        }
    }

    #[test]
    fn keystroke_keys_and_key_chars_map_to_core_keys() {
        let none = GpuiModifiers::none();
        let cases = [
            ("left", Key::ArrowLeft),
            ("right", Key::ArrowRight),
            ("home", Key::Home),
            ("end", Key::End),
            ("pageup", Key::PageUp),
            ("pagedown", Key::PageDown),
            ("escape", Key::Escape),
            ("delete", Key::Delete),
            ("backspace", Key::Delete),
            ("+", Key::Plus),
            ("=", Key::Plus),
            ("-", Key::Minus),
            ("_", Key::Minus),
            ("unknown", Key::Other),
        ];
        for (text, expected) in cases {
            assert_eq!(
                key_from_keystroke(&keystroke(text, None, none)),
                expected,
                "{text}"
            );
        }
        assert_eq!(
            key_from_keystroke(&keystroke("q", Some("+"), none)),
            Key::Plus
        );
        assert_eq!(
            key_from_keystroke(&keystroke("q", Some("-"), none)),
            Key::Minus
        );
        assert_eq!(
            key_from_keystroke(&keystroke("q", Some("x"), none)),
            Key::Other
        );
        assert_eq!(
            key_from_keystroke(&keystroke("RIGHT", None, none)),
            Key::ArrowRight
        );
    }

    #[test]
    fn key_down_translation_carries_mapped_key_and_modifiers() {
        let modifiers = GpuiModifiers {
            control: true,
            alt: true,
            shift: true,
            platform: true,
            function: true,
        };
        let event = KeyDownEvent {
            keystroke: keystroke("right", None, modifiers),
            is_held: false,
            prefer_character_input: false,
        };
        assert_eq!(
            key_down_core(&event),
            InputEvent::Key {
                key: Key::ArrowRight,
                modifiers: CoreModifiers {
                    control: true,
                    alt: true,
                    shift: true,
                    platform: true,
                    function: true,
                },
            }
        );
    }
}
