//! core 主题 token 与 light/dark 预设（sRGB、直通 alpha，不是预乘 alpha）。

use serde::{Deserialize, Serialize};

/// sRGB 颜色，直通（非预乘）alpha。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Color {
    /// 红通道（0..=255）。
    pub r: u8,
    /// 绿通道（0..=255）。
    pub g: u8,
    /// 蓝通道（0..=255）。
    pub b: u8,
    /// 直通 alpha（0..=255）。
    pub a: u8,
}

/// 图表主题 token；由宿主注入，不是全局单例。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    /// 绘图区背景色。
    pub bg: Color,
    /// 网格线颜色。
    pub grid: Color,
    /// 坐标轴线颜色。
    pub axis_line: Color,
    /// 坐标轴文字颜色。
    pub axis_text: Color,
    /// 上涨 / 平盘颜色（预设为红涨绿跌）。
    pub up: Color,
    /// 下跌颜色。
    pub down: Color,
    /// 上涨成交量柱颜色。
    pub volume_up: Color,
    /// 下跌成交量柱颜色。
    pub volume_down: Color,
    /// 十字光标颜色。
    pub crosshair: Color,
    /// tooltip 背景色。
    pub tooltip_bg: Color,
    /// tooltip 文字颜色。
    pub tooltip_text: Color,
    /// 指标/系列调色板（8 色）。
    pub series_palette: [Color; 8],
}

/// 编译期构造颜色的小工具。
const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

/// 不透明颜色。
const fn rgb(r: u8, g: u8, b: u8) -> Color {
    rgba(r, g, b, 0xFF)
}

impl Theme {
    /// 深色主题预设（v1 基线，红涨绿跌）。
    pub fn dark() -> Self {
        Self {
            bg: rgb(0x0D, 0x11, 0x17),
            grid: rgb(0x21, 0x26, 0x2D),
            axis_line: rgb(0x30, 0x36, 0x3D),
            axis_text: rgb(0x8B, 0x94, 0x9E),
            up: rgb(0xF8, 0x51, 0x49),
            down: rgb(0x3F, 0xB9, 0x50),
            volume_up: rgba(0xF8, 0x51, 0x49, 0x80),
            volume_down: rgba(0x3F, 0xB9, 0x50, 0x80),
            crosshair: rgb(0xC9, 0xD1, 0xD9),
            tooltip_bg: rgb(0x16, 0x1B, 0x22),
            tooltip_text: rgb(0xE6, 0xED, 0xF3),
            series_palette: [
                rgb(0x58, 0xA6, 0xFF),
                rgb(0xF2, 0xCC, 0x60),
                rgb(0xD2, 0xA8, 0xFF),
                rgb(0x56, 0xD4, 0xDD),
                rgb(0x7E, 0xE7, 0x87),
                rgb(0xFF, 0x7B, 0x72),
                rgb(0xFF, 0xA6, 0x57),
                rgb(0x79, 0xC0, 0xFF),
            ],
        }
    }

    /// 浅色主题预设（v1 基线，红涨绿跌）。
    pub fn light() -> Self {
        Self {
            bg: rgb(0xFF, 0xFF, 0xFF),
            grid: rgb(0xEA, 0xEE, 0xF2),
            axis_line: rgb(0xD0, 0xD7, 0xDE),
            axis_text: rgb(0x57, 0x60, 0x6A),
            up: rgb(0xCF, 0x22, 0x2E),
            down: rgb(0x1A, 0x7F, 0x37),
            volume_up: rgba(0xCF, 0x22, 0x2E, 0x80),
            volume_down: rgba(0x1A, 0x7F, 0x37, 0x80),
            crosshair: rgb(0x24, 0x29, 0x2F),
            tooltip_bg: rgb(0xF6, 0xF8, 0xFA),
            tooltip_text: rgb(0x1F, 0x23, 0x28),
            series_palette: [
                rgb(0x09, 0x69, 0xDA),
                rgb(0x9A, 0x67, 0x00),
                rgb(0x82, 0x50, 0xDF),
                rgb(0x1B, 0x7C, 0x83),
                rgb(0x1A, 0x7F, 0x37),
                rgb(0xCF, 0x22, 0x2E),
                rgb(0xBC, 0x4C, 0x00),
                rgb(0x05, 0x50, 0xAE),
            ],
        }
    }
}
