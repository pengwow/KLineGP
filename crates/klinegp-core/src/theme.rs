//! core 主题 token 与 light/dark 预设（sRGB、直通 alpha，不是预乘 alpha）。

use serde::{Deserialize, Serialize};

/// sRGB 颜色，直通（非预乘）alpha。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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
    /// 在现有主题上叠加局部覆盖，返回新主题；未覆盖的 token 沿用 `self`，不修改 `self`。
    pub fn with_overrides(&self, overrides: &ThemeOverrides) -> Theme {
        overrides.apply_to(self)
    }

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

/// 主题 token 的局部覆盖层；每个 `None` 字段沿用基主题值。
///
/// 与 [`Theme`] 字段同名同单位（sRGB 直通 alpha）。`series_palette` 只能整体覆盖 8 色，
/// 不支持单色下标补丁；未覆盖的字段保持不变。默认值所有字段为 `None`，叠加后与基主题相等。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeOverrides {
    /// 绘图区背景色覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<Color>,
    /// 网格线颜色覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<Color>,
    /// 坐标轴线颜色覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_line: Option<Color>,
    /// 坐标轴文字颜色覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_text: Option<Color>,
    /// 上涨 / 平盘颜色覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up: Option<Color>,
    /// 下跌颜色覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub down: Option<Color>,
    /// 上涨成交量柱颜色覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_up: Option<Color>,
    /// 下跌成交量柱颜色覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_down: Option<Color>,
    /// 十字光标颜色覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crosshair: Option<Color>,
    /// tooltip 背景色覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip_bg: Option<Color>,
    /// tooltip 文字颜色覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip_text: Option<Color>,
    /// 指标/系列 8 色调色板的整体覆盖。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series_palette: Option<[Color; 8]>,
}

impl ThemeOverrides {
    /// 空覆盖层：所有字段沿用基主题。
    pub const fn new() -> Self {
        Self {
            bg: None,
            grid: None,
            axis_line: None,
            axis_text: None,
            up: None,
            down: None,
            volume_up: None,
            volume_down: None,
            crosshair: None,
            tooltip_bg: None,
            tooltip_text: None,
            series_palette: None,
        }
    }

    /// 是否没有任何 token 被覆盖。
    pub fn is_empty(&self) -> bool {
        self.bg.is_none()
            && self.grid.is_none()
            && self.axis_line.is_none()
            && self.axis_text.is_none()
            && self.up.is_none()
            && self.down.is_none()
            && self.volume_up.is_none()
            && self.volume_down.is_none()
            && self.crosshair.is_none()
            && self.tooltip_bg.is_none()
            && self.tooltip_text.is_none()
            && self.series_palette.is_none()
    }

    /// 将覆盖层叠加到 `base` 上并返回新主题；未覆盖的 token 沿用 `base`。
    pub fn apply_to(&self, base: &Theme) -> Theme {
        let mut theme = base.clone();
        if let Some(value) = self.bg {
            theme.bg = value;
        }
        if let Some(value) = self.grid {
            theme.grid = value;
        }
        if let Some(value) = self.axis_line {
            theme.axis_line = value;
        }
        if let Some(value) = self.axis_text {
            theme.axis_text = value;
        }
        if let Some(value) = self.up {
            theme.up = value;
        }
        if let Some(value) = self.down {
            theme.down = value;
        }
        if let Some(value) = self.volume_up {
            theme.volume_up = value;
        }
        if let Some(value) = self.volume_down {
            theme.volume_down = value;
        }
        if let Some(value) = self.crosshair {
            theme.crosshair = value;
        }
        if let Some(value) = self.tooltip_bg {
            theme.tooltip_bg = value;
        }
        if let Some(value) = self.tooltip_text {
            theme.tooltip_text = value;
        }
        if let Some(value) = self.series_palette {
            theme.series_palette = value;
        }
        theme
    }

    /// 链式设置绘图区背景色覆盖。
    pub const fn with_bg(mut self, color: Color) -> Self {
        self.bg = Some(color);
        self
    }

    /// 链式设置网格线颜色覆盖。
    pub const fn with_grid(mut self, color: Color) -> Self {
        self.grid = Some(color);
        self
    }

    /// 链式设置坐标轴线颜色覆盖。
    pub const fn with_axis_line(mut self, color: Color) -> Self {
        self.axis_line = Some(color);
        self
    }

    /// 链式设置坐标轴文字颜色覆盖。
    pub const fn with_axis_text(mut self, color: Color) -> Self {
        self.axis_text = Some(color);
        self
    }

    /// 链式设置上涨 / 平盘颜色覆盖。
    pub const fn with_up(mut self, color: Color) -> Self {
        self.up = Some(color);
        self
    }

    /// 链式设置下跌颜色覆盖。
    pub const fn with_down(mut self, color: Color) -> Self {
        self.down = Some(color);
        self
    }

    /// 链式设置上涨成交量柱颜色覆盖。
    pub const fn with_volume_up(mut self, color: Color) -> Self {
        self.volume_up = Some(color);
        self
    }

    /// 链式设置下跌成交量柱颜色覆盖。
    pub const fn with_volume_down(mut self, color: Color) -> Self {
        self.volume_down = Some(color);
        self
    }

    /// 链式设置十字光标颜色覆盖。
    pub const fn with_crosshair(mut self, color: Color) -> Self {
        self.crosshair = Some(color);
        self
    }

    /// 链式设置 tooltip 背景色覆盖。
    pub const fn with_tooltip_bg(mut self, color: Color) -> Self {
        self.tooltip_bg = Some(color);
        self
    }

    /// 链式设置 tooltip 文字颜色覆盖。
    pub const fn with_tooltip_text(mut self, color: Color) -> Self {
        self.tooltip_text = Some(color);
        self
    }

    /// 链式整体设置指标/系列 8 色调色板覆盖。
    pub const fn with_series_palette(mut self, palette: [Color; 8]) -> Self {
        self.series_palette = Some(palette);
        self
    }
}
