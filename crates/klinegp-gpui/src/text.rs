//! 文本整形缓存：只在 prepaint 为 Scene 中实际出现的 Text 图元调用 GPUI 整形。
//!
//! 缓存 key 含文本、字号、字重、字体族、scale_factor 与文本颜色，因此颜色/字体/
//! 缩放变化不会复用旧样式的 `ShapedLine`；命中时返回共享 `Arc<ShapedLine>`。

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{FontWeight, Pixels, ShapedLine, SharedString, TextRun, Window, px};
use klinegp_core::Color;

use crate::theme::hsla;

/// 文本缓存容量硬上限（项）。
pub const MAX_TEXT_CACHE_CAPACITY: usize = 1024;
/// 默认文本缓存容量（项）。
pub const DEFAULT_TEXT_CACHE_CAPACITY: usize = 1024;
/// 未配置 `font_family` 时使用的 GPUI 默认字体族。
const DEFAULT_FONT_FAMILY: &str = ".SystemUIFont";

/// 单条已整形文本的缓存 key。
///
/// 至少包含：文本、字号 f64 位模式、字重 f32 位模式、字体族、scale_factor f32
/// 位模式与 core 文本颜色。P2 的文本 run 固定无下划线/删除线/背景色。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TextKey {
    /// 文本内容（UTF-8）。
    pub text: SharedString,
    /// 字号（逻辑 px）的 f64 位模式；不是截断后的整数。
    pub size_bits: u64,
    /// 字重（GPUI `FontWeight.0`）的 f32 位模式。
    pub weight_bits: u32,
    /// 字体族；`None` 表示 GPUI 默认字体族 `.SystemUIFont`。
    pub font_family: Option<SharedString>,
    /// 窗口 scale_factor 的 f32 位模式。
    pub scale_factor_bits: u32,
    /// 文本颜色（core sRGB 直通 alpha）；ShapedLine 的 run 烘焙了该颜色。
    pub color: Color,
}

impl TextKey {
    /// 构造 key；`font_size` 单位为逻辑 px，`scale_factor` 为窗口逻辑到设备像素倍率。
    pub fn new(
        text: impl Into<SharedString>,
        font_size: f64,
        weight: FontWeight,
        font_family: Option<SharedString>,
        scale_factor: f32,
        color: Color,
    ) -> Self {
        Self {
            text: text.into(),
            size_bits: font_size.to_bits(),
            weight_bits: weight.0.to_bits(),
            font_family,
            scale_factor_bits: scale_factor.to_bits(),
            color,
        }
    }

    fn font_size(&self) -> Pixels {
        px(f64::from_bits(self.size_bits) as f32)
    }

    fn font_weight(&self) -> FontWeight {
        FontWeight(f32::from_bits(self.weight_bits))
    }
}

/// 文本缓存的累计统计快照；`entries` 是当前项数，其余计数字段为累计口径。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextCacheStats {
    /// 命中次数。
    pub hits: u64,
    /// 未命中并实际整形的次数。
    pub misses: u64,
    /// 因容量上限淘汰的项数。
    pub evictions: u64,
    /// 当前缓存项数。
    pub entries: usize,
    /// `hits / (hits + misses)`；无请求时为 0.0。
    pub hit_rate: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TextEnvironment {
    scale_factor_bits: u32,
    font_family: Option<SharedString>,
}

struct TextCacheEntry {
    line: Arc<ShapedLine>,
    last_used: u64,
}

/// 有界 LRU 文本缓存；只在 prepaint 中调用 [`TextCache::get_or_shape`]。
pub struct TextCache {
    capacity: usize,
    entries: HashMap<TextKey, TextCacheEntry>,
    clock: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
    environment: Option<TextEnvironment>,
}

impl TextCache {
    /// 创建容量至多 [`MAX_TEXT_CACHE_CAPACITY`] 的缓存；0 表示不保存条目（仅整形）。
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.min(MAX_TEXT_CACHE_CAPACITY),
            entries: HashMap::new(),
            clock: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
            environment: None,
        }
    }

    /// 当前配置的容量上限（项），恒不超过 1024。
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// 在 prepaint 中取缓存中的 `ShapedLine`；未命中时调用 GPUI `shape_line` 并缓存。
    ///
    /// 当 `scale_factor` 或字体族相对上次调用变化时，先清空条目（不计入 evictions）。
    /// `window` 仅用于访问 TextSystem；该方法绝不能在 paint 阶段调用。
    pub fn get_or_shape(&mut self, key: TextKey, window: &Window) -> Arc<ShapedLine> {
        let environment = TextEnvironment {
            scale_factor_bits: key.scale_factor_bits,
            font_family: key.font_family.clone(),
        };
        if self.environment.as_ref() != Some(&environment) {
            self.entries.clear();
            self.environment = Some(environment);
        }

        self.clock = self.clock.wrapping_add(1);
        if let Some(entry) = self.entries.get_mut(&key) {
            entry.last_used = self.clock;
            self.hits = self.hits.wrapping_add(1);
            return Arc::clone(&entry.line);
        }

        self.misses = self.misses.wrapping_add(1);
        let line = Arc::new(shape_line_for_key(&key, window));
        if self.capacity > 0 {
            if self.entries.len() >= self.capacity {
                let oldest = self
                    .entries
                    .iter()
                    .min_by_key(|(_, entry)| entry.last_used)
                    .map(|(old_key, _)| old_key.clone());
                if let Some(old_key) = oldest {
                    self.entries.remove(&old_key);
                    self.evictions = self.evictions.wrapping_add(1);
                }
            }
            self.entries.insert(
                key,
                TextCacheEntry {
                    line: Arc::clone(&line),
                    last_used: self.clock,
                },
            );
        }
        line
    }

    /// 清空当前条目与字体/缩放环境标记；累计统计保留，不计入 evictions。
    pub fn clear(&mut self) {
        self.entries.clear();
        self.environment = None;
    }

    /// 将累计 hits/misses/evictions 清零（不改变条目）。
    pub fn reset_stats(&mut self) {
        self.hits = 0;
        self.misses = 0;
        self.evictions = 0;
    }

    /// 当前缓存统计快照；`hit_rate` 为累计 `hits / (hits + misses)`。
    pub fn stats(&self) -> TextCacheStats {
        TextCacheStats {
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
            entries: self.entries.len(),
            hit_rate: hit_rate(self.hits, self.misses),
        }
    }
}

fn hit_rate(hits: u64, misses: u64) -> f64 {
    let total = hits.saturating_add(misses);
    if total == 0 {
        0.0
    } else {
        hits as f64 / total as f64
    }
}

fn shape_line_for_key(key: &TextKey, window: &Window) -> ShapedLine {
    let family = match key.font_family.clone() {
        Some(family) => family,
        None => SharedString::from(DEFAULT_FONT_FAMILY),
    };
    let mut font = gpui::font(family);
    font.weight = key.font_weight();
    let run = TextRun {
        len: key.text.len(),
        font,
        color: hsla(key.color),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(key.text.clone(), key.font_size(), &[run], None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_key() -> TextKey {
        TextKey::new(
            "KLineGP 100.00",
            12.0,
            FontWeight::NORMAL,
            Some(SharedString::from("PingFang SC")),
            2.0,
            Color {
                r: 139,
                g: 148,
                b: 158,
                a: 255,
            },
        )
    }

    #[test]
    fn text_key_changes_with_every_style_input() {
        let base = base_key();
        assert_eq!(base, base.clone());
        assert_ne!(
            base,
            TextKey {
                text: "other".into(),
                ..base.clone()
            }
        );
        assert_ne!(
            base,
            TextKey {
                size_bits: 16.0_f64.to_bits(),
                ..base.clone()
            }
        );
        assert_ne!(
            base,
            TextKey {
                weight_bits: FontWeight::BOLD.0.to_bits(),
                ..base.clone()
            }
        );
        assert_ne!(
            base,
            TextKey {
                font_family: None,
                ..base.clone()
            }
        );
        assert_ne!(
            base,
            TextKey {
                scale_factor_bits: 1.0_f32.to_bits(),
                ..base.clone()
            }
        );
        let other_color = Color {
            r: 255,
            ..base.color
        };
        assert_ne!(
            base,
            TextKey {
                color: other_color,
                ..base.clone()
            }
        );
    }

    #[test]
    fn cache_capacity_is_capped_at_1024_and_zero_is_valid() {
        assert_eq!(
            TextCache::new(usize::MAX).capacity(),
            MAX_TEXT_CACHE_CAPACITY
        );
        assert_eq!(TextCache::new(7).capacity(), 7);
        assert_eq!(TextCache::new(0).capacity(), 0);
        let cache = TextCache::new(100);
        let stats = cache.stats();
        assert_eq!(stats.entries, 0);
        assert_eq!(stats.hit_rate, 0.0);
        assert_eq!(stats.hits, 0);
        assert_eq!(stats.misses, 0);
    }

    #[test]
    fn hit_rate_and_default_stats_are_well_defined() {
        assert_eq!(hit_rate(0, 0), 0.0);
        assert_eq!(hit_rate(3, 1), 0.75);
        assert_eq!(hit_rate(0, 5), 0.0);
        let stats = TextCache::new(4).stats();
        assert_eq!(stats, TextCacheStats::default());
    }
}
