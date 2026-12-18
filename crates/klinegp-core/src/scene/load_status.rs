//! P5 加载状态胶囊场景：Loading / Error 提示、重试命中区与可用区域截断。

use super::builder::SceneBuilder;
use super::layer::Layer;
use super::prim::{Prim, TextAlign, TextBaseline};
use crate::geometry::{Point, Rect};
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
const LOADING_TEXT: &str = "加载中…";
const ERROR_PREFIX: &str = "加载失败：";
const RETRY_SUFFIX: &str = " · 点击重试";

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

/// 文本宽度估算：字符数 * 字号 * 0.62。
fn estimate_text_width(text: &str) -> f64 {
    text.chars().count() as f64 * LOAD_BANNER_FONT_SIZE * LOAD_BANNER_TEXT_WIDTH_FACTOR
}

/// 将文本截断到不超过 `max_chars` 个字符；发生截断时末尾替换为 `…`。
fn truncate_to_chars(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let mut truncated: String = text.chars().take(max_chars - 1).collect();
    truncated.push('…');
    truncated
}

/// 在 `available` 右上角绘制加载状态胶囊（`Layer::Status`、无 clip）。
///
/// Loading 显示 `加载中…`；Error 显示 `加载失败：{message}`，可重试时追加
/// ` · 点击重试` 且 `retry_rect = Some(rect)`；Idle / Loaded 不登记任何图元并返回
/// `None`。背景使用 `theme.tooltip_bg`、文本使用 `theme.tooltip_text`、圆角 4；
/// 文本宽度估算为 `chars * 12 * 0.62 + 左右各 8 padding`，矩形右上角内缩
/// [`LOAD_BANNER_MARGIN`]。可用区域非法或放不下时返回 `None`；过长消息截断并追加
/// `…`，保证矩形位于 `available` 内。
pub fn build_load_banner(
    builder: &mut SceneBuilder,
    available: Rect,
    status: &LoadStatus,
    theme: &Theme,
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
    let char_width = LOAD_BANNER_FONT_SIZE * LOAD_BANNER_TEXT_WIDTH_FACTOR;
    if max_text_width < char_width {
        return None;
    }
    let max_chars = (max_text_width / char_width).floor() as usize;
    if max_chars == 0 {
        return None;
    }

    let full_text = match status {
        LoadStatus::Idle | LoadStatus::Loaded => return None,
        LoadStatus::Loading => LOADING_TEXT.to_owned(),
        LoadStatus::Error { message, retryable } => format!(
            "{ERROR_PREFIX}{message}{}",
            if *retryable { RETRY_SUFFIX } else { "" }
        ),
    };
    let retryable = matches!(
        status,
        LoadStatus::Error {
            retryable: true,
            ..
        }
    );

    let text = if full_text.chars().count() <= max_chars {
        full_text
    } else if retryable {
        let prefix_chars = ERROR_PREFIX.chars().count();
        let suffix_chars = RETRY_SUFFIX.chars().count();
        if max_chars >= prefix_chars + suffix_chars + 2 {
            let keep = max_chars - prefix_chars - suffix_chars - 1;
            let message_text = match status {
                LoadStatus::Error { message, .. } => message.as_str(),
                _ => "",
            };
            let truncated: String = message_text.chars().take(keep).collect();
            format!("{ERROR_PREFIX}{truncated}…{RETRY_SUFFIX}")
        } else {
            truncate_to_chars(&full_text, max_chars)
        }
    } else {
        truncate_to_chars(&full_text, max_chars)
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
