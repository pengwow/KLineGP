//! core `Color` 到 GPUI 颜色的唯一转换入口。
//!
//! 所有绘制颜色与文本 run 颜色都必须经由本模块转换； painter 与 text 不自行重算
//! 0..255 → 0.0..1.0 的通道值。

use gpui::{Hsla, Rgba};
use klinegp_core::Color;

/// 将 core sRGB（直通 alpha，0..=255）转换为 GPUI `Rgba`（0.0..=1.0）。
///
/// 这是 `Color → Rgba` 的唯一换算入口；四个通道均按 `u8 as f32 / 255.0` 转换。
pub fn rgba(color: Color) -> Rgba {
    Rgba {
        r: f32::from(color.r) / 255.0,
        g: f32::from(color.g) / 255.0,
        b: f32::from(color.b) / 255.0,
        a: f32::from(color.a) / 255.0,
    }
}

/// 将 core sRGB 颜色转换为 GPUI `Hsla`（用于 `TextRun` 的烘焙颜色）。
///
/// 只通过 [`rgba`] 完成通道换算，再交给 GPUI 的 `Rgba → Hsla` 实现。
pub fn hsla(color: Color) -> Hsla {
    rgba(color).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color(r: u8, g: u8, b: u8, a: u8) -> Color {
        Color { r, g, b, a }
    }

    #[test]
    fn rgba_converts_every_u8_channel_without_premultiplication() {
        let converted = rgba(color(255, 128, 0, 64));
        assert_eq!(converted.r, 1.0);
        assert!((converted.g - 128.0 / 255.0).abs() < 1e-7);
        assert_eq!(converted.b, 0.0);
        assert!((converted.a - 64.0 / 255.0).abs() < 1e-7);
        assert_eq!(rgba(color(0, 0, 0, 0)), Rgba::default());
        assert_eq!(rgba(color(255, 255, 255, 255)).a, 1.0);
    }

    #[test]
    fn hsla_uses_the_single_rgba_conversion() {
        let source = color(0xF8, 0x51, 0x49, 0x80);
        let expected: Hsla = rgba(source).into();
        let actual = hsla(source);
        assert!((actual.a - expected.a).abs() < 1e-6);
        assert!((actual.h - expected.h).abs() < 1e-6);
        assert!((actual.s - expected.s).abs() < 1e-6);
        assert!((actual.l - expected.l).abs() < 1e-6);
    }
}
