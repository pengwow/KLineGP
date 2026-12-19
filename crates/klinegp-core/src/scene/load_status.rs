//! P5 加载状态胶囊场景：Loading / Error 提示、重试命中区与可用区域截断。

use super::builder::SceneBuilder;
use super::layer::Layer;
use super::prim::{Prim, TextAlign, TextBaseline};
use crate::geometry::{Point, Rect};
use crate::i18n::Locale;
use crate::loader::LoadStatus;
use crate::theme::Theme;

/// 加载状态胶囊距可用区域边缘的内缩（逻辑 px）。
pub const LOAD_BANNER_MARGIN: f64 = 10.0;
/// 加载状态胶囊高度（逻辑 px）。
pub const LOAD_BANNER_HEIGHT: f64 = 26.0;
/// 加载状态胶囊字号（逻辑 px）。
pub const LOAD_BANNER_FONT_SIZE: f64 = 12.0;

const LOAD_BANNER_PAD_X: f64 = 8.0;
const LOAD_BANNER_CORNER_RADIUS: f64 = 4.0;
const LOAD_BANNER_TEXT_WIDTH_FACTOR: f64 = 0.62;

/// 加载状态胶囊的布局结果（scene-local 逻辑 px）。
#[derive(Clone, Debug, PartialEq)]
pub struct LoadBannerLayout {
    /// 胶囊背景矩形（也是可点击重试的命中矩形）。
    pub rect: Rect,
    /// 实际绘制的文本（过长时已截断并追加 `…`）。
    pub text: String,
    /// 可重试错误的点击命中矩形；非重试状态为 `None`。
    pub retry_rect: Option<Rect>,
}

/// 单字符宽度估算：ASCII 按 0.62em，CJK/全角等非 ASCII 字符按 1em（避免中文文案越出胶囊被裁切）。
fn char_width(ch: char) -> f64 {
    if ch.is_ascii() {
        LOAD_BANNER_FONT_SIZE * LOAD_BANNER_TEXT_WIDTH_FACTOR
    } else {
        LOAD_BANNER_FONT_SIZE
    }
}

/// 文本宽度估算：逐字符 ASCII 0.62em、非 ASCII 1em 求和。
fn estimate_text_width(text: &str) -> f64 {
    text.chars().map(char_width).sum()
}

/// 将文本截断到估算宽度不超过 `max_width`，发生截断时末尾替换为 `…`。
fn truncate_to_width(text: &str, max_width: f64) -> String {
    if estimate_text_width(text) <= max_width + 1e-9 {
        return text.to_owned();
    }
    let ellipsis = '…';
    let ellipsis_width = char_width(ellipsis);
    if ellipsis_width > max_width + 1e-9 {
        return String::new();
    }
    let budget = max_width - ellipsis_width;
    let mut truncated = String::new();
    let mut used = 0.0;
    for ch in text.chars() {
        let width = char_width(ch);
        if used + width > budget + 1e-9 {
            break;
        }
        truncated.push(ch);
        used += width;
    }
    if truncated.is_empty() {
        return String::new();
    }
    truncated.push(ellipsis);
    truncated
}

/// 在 `available` 右上角绘制加载状态胶囊（`Layer::Status`、无 clip）。
///
/// Loading 显示 `加载中…`；Error 显示 `加载失败：{message}`，可重试时追加
/// ` · 点击重试` 且 `retry_rect = Some(rect)`；Idle / Loaded 不登记任何图元并返回
/// `None`。背景使用 `theme.tooltip_bg`、文本使用 `theme.tooltip_text`、圆角 4；
/// 文本宽度估算为逐字符 ASCII `12 * 0.62`、非 ASCII `12` 求和再加左右各 8 padding，矩形右上角内缩
/// [`LOAD_BANNER_MARGIN`]。可用区域非法或放不下时返回 `None`；过长消息截断并追加
/// `…`，保证矩形位于 `available` 内。
pub fn build_load_banner(
    builder: &mut SceneBuilder,
    available: Rect,
    status: &LoadStatus,
    theme: &Theme,
) -> Option<LoadBannerLayout> {
    build_load_banner_with_locale(builder, available, status, theme, Locale::ZhCn)
}

/// 按界面语言构建加载状态胶囊；截断、宽度估算与命中区规则同默认中文入口。
pub fn build_load_banner_with_locale(
    builder: &mut SceneBuilder,
    available: Rect,
    status: &LoadStatus,
    theme: &Theme,
    locale: Locale,
) -> Option<LoadBannerLayout> {
    if !available.is_valid() {
        return None;
    }
    let available_right = available.x + available.width;
    let available_bottom = available.y + available.height;
    if !available_right.is_finite() || !available_bottom.is_finite() {
        return None;
    }
    let max_width = available.width - 2.0 * LOAD_BANNER_MARGIN;
    if max_width <= 0.0 {
        return None;
    }
    if available.height < 2.0 * LOAD_BANNER_MARGIN + LOAD_BANNER_HEIGHT {
        return None;
    }
    let max_text_width = max_width - 2.0 * LOAD_BANNER_PAD_X;
    if max_text_width < char_width('…') {
        return None;
    }

    let loading_text = locale.loading_text();
    let error_prefix = locale.error_prefix();
    let retry_suffix = locale.retry_suffix();
    let full_text = match status {
        LoadStatus::Idle | LoadStatus::Loaded => return None,
        LoadStatus::Loading => loading_text.to_owned(),
        LoadStatus::Error { message, retryable } => format!(
            "{error_prefix}{message}{}",
            if *retryable { retry_suffix } else { "" }
        ),
    };
    let retryable = matches!(
        status,
        LoadStatus::Error {
            retryable: true,
            ..
        }
    );

    let text = if estimate_text_width(&full_text) <= max_text_width + 1e-9 {
        full_text
    } else if retryable {
        let reserved =
            estimate_text_width(error_prefix) + estimate_text_width(retry_suffix) + char_width('…');
        let message_budget = max_text_width - reserved;
        if message_budget > 0.0 {
            let message_text = match status {
                LoadStatus::Error { message, .. } => message.as_str(),
                _ => "",
            };
            let mut kept = String::new();
            let mut used = 0.0;
            for ch in message_text.chars() {
                let width = char_width(ch);
                if used + width > message_budget + 1e-9 {
                    break;
                }
                kept.push(ch);
                used += width;
            }
            if !kept.is_empty() || message_text.is_empty() {
                format!("{error_prefix}{kept}…{retry_suffix}")
            } else {
                truncate_to_width(&full_text, max_text_width)
            }
        } else {
            truncate_to_width(&full_text, max_text_width)
        }
    } else {
        truncate_to_width(&full_text, max_text_width)
    };
    if text.is_empty() {
        return None;
    }

    let width = (estimate_text_width(&text) + 2.0 * LOAD_BANNER_PAD_X).min(max_width);
    if !width.is_finite() || width <= 0.0 {
        return None;
    }
    let x = (available_right - LOAD_BANNER_MARGIN - width).max(available.x + LOAD_BANNER_MARGIN);
    let rect = Rect::new(
        x,
        available.y + LOAD_BANNER_MARGIN,
        width,
        LOAD_BANNER_HEIGHT,
    );
    if !rect.is_valid() {
        return None;
    }
    let retry_rect = retryable.then_some(rect);

    builder.push(
        Layer::Status,
        None,
        Prim::Quad {
            rect,
            color: theme.tooltip_bg,
            corner_radius: LOAD_BANNER_CORNER_RADIUS,
        },
    );
    builder.push(
        Layer::Status,
        None,
        Prim::Text {
            pos: Point {
                x: rect.x + LOAD_BANNER_PAD_X,
                y: rect.y + LOAD_BANNER_HEIGHT / 2.0,
            },
            text: text.as_str().into(),
            size: LOAD_BANNER_FONT_SIZE,
            color: theme.tooltip_text,
            align: TextAlign::Left,
            baseline: TextBaseline::Middle,
        },
    );

    Some(LoadBannerLayout {
        rect,
        text,
        retry_rect,
    })
}
