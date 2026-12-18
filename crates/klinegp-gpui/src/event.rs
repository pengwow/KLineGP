//! GPUI 输入事件到 scene-local 逻辑坐标的纯换算辅助。
//!
//! 本模块不依赖 View 状态，也不包含 P3 的完整 `InputEvent` 状态机；只做单位换算、
//! 按钮/修饰键枚举化与滚轮方向归一。所有位置输入均为窗口逻辑 px，输出为
//! scene-local 逻辑 px（f64）。

use gpui::{Modifiers as GpuiModifiers, MouseButton, Pixels, Point, ScrollDelta};

/// 滚轮缩放灵敏度：`factor = exp(-dy_spec * 0.002)`，`dy_spec` 单位为逻辑 px。
pub const WHEEL_ZOOM_SENSITIVITY: f64 = 0.002;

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

/// 将 GPUI `MouseButton` 映射为简短 [`PointerButton`]。
pub fn pointer_button(button: MouseButton) -> PointerButton {
    match button {
        MouseButton::Left => PointerButton::Left,
        MouseButton::Right => PointerButton::Right,
        MouseButton::Middle => PointerButton::Middle,
        MouseButton::Navigate(_) => PointerButton::Other,
    }
}

/// 将 GPUI `Modifiers` 快照映射为 [`PointerModifiers`]。
pub fn pointer_modifiers(modifiers: &GpuiModifiers) -> PointerModifiers {
    PointerModifiers {
        control: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        platform: modifiers.platform,
        function: modifiers.function,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px};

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
        assert_eq!(pointer_button(MouseButton::Left), PointerButton::Left);
        assert_eq!(pointer_button(MouseButton::Right), PointerButton::Right);
        assert_eq!(pointer_button(MouseButton::Middle), PointerButton::Middle);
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
    }
}
