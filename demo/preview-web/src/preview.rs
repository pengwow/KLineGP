//! 预览宿主视图：顶栏（品牌 + 语言切换 + Synthetic data 声明）和填满余下区域的 KLineGP 图表。

use gpui::prelude::*;
use gpui::{
    Context, Entity, FontWeight, IntoElement, ParentElement, Render, Role, Styled, Window, div, px,
    rgb,
};
use klinegp::{ChartConfig, KLineChartView, Locale, Series, Theme};

pub struct PreviewApp {
    chart: Entity<KLineChartView>,
    boot_hidden: bool,
    locale: Locale,
}

impl PreviewApp {
    pub fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let mut config = ChartConfig::default();
        let locale = Locale::EnUs;
        config.locale = locale;
        config.diagnostics = false;
        // 把现有的画线能力带进预览：分组工具栏、选中 Overlay 的样式面板与主题切换按钮。
        config.overlay_toolbar = true;
        config.overlay_toolbar_groups = true;
        config.overlay_style_editor = true;
        config.theme_toggle = true;

        let chart = cx.new(|cx| KLineChartView::new(series, config, Theme::dark(), cx));
        Self {
            chart,
            boot_hidden: false,
            locale,
        }
    }

    /// 切换图表与宿主顶栏的语言；不重置图表状态，也不持久化到下次加载。
    fn set_locale(&mut self, locale: Locale, cx: &mut Context<Self>) {
        if self.locale == locale {
            return;
        }
        self.locale = locale;
        self.chart.update(cx, |chart, cx| {
            let _ = chart.set_locale(locale, cx);
        });
        sync_document_language(locale);
        cx.notify();
    }

    fn hide_boot_placeholder(&mut self) {
        if let Some(document) = web_sys::window().and_then(|window| window.document()) {
            if let Some(boot) = document.get_element_by_id("boot") {
                boot.remove();
            }
        }
        self.boot_hidden = true;
    }
}

/// 同步浏览器标签页与屏幕阅读器看到的文档语言。
fn sync_document_language(locale: Locale) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if let Some(root) = document.document_element() {
        let _ = root.set_attribute("lang", locale.as_str());
    }
    document.set_title(match locale {
        Locale::EnUs => "KLineGP Preview — GPUI Web",
        Locale::ZhCn => "KLineGP 预览 — GPUI Web",
    });
}

fn locale_button(
    id: &'static str,
    label: &'static str,
    active: bool,
    locale: Locale,
    cx: &mut Context<PreviewApp>,
) -> impl IntoElement {
    let mut button = div()
        .id(id)
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(13.))
        .bg(if active { rgb(0x2f6feb) } else { rgb(0x182231) })
        .text_color(if active { rgb(0xffffff) } else { rgb(0xb9c6d8) })
        .text_size(px(12.))
        .font_weight(if active {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        })
        .cursor_pointer()
        .tab_index(0)
        .focusable()
        .role(Role::Button)
        .aria_label(label)
        .focus_visible(|style| style.border_1().border_color(rgb(0x93c5fd)))
        .on_click(cx.listener(move |view, _event, _window, cx| view.set_locale(locale, cx)));
    if !active {
        button = button.hover(|style| style.bg(rgb(0x243348)));
    }
    button.child(label)
}

impl Render for PreviewApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.boot_hidden {
            // 第一帧可见即移除 HTML 加载占位。占位是 fixed 覆盖层，不参与 canvas 布局。
            self.hide_boot_placeholder();
        }

        let (title, subtitle) = match self.locale {
            Locale::EnUs => ("KLineGP Preview", "Synthetic data · GPUI Web (WASM)"),
            Locale::ZhCn => ("KLineGP 预览", "合成数据 · GPUI Web (WASM)"),
        };
        let locale_switch = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(16.))
            .border_1()
            .border_color(rgb(0x33465f))
            .bg(rgb(0x0d1219))
            .child(locale_button(
                "preview-locale-en",
                "English",
                self.locale == Locale::EnUs,
                Locale::EnUs,
                cx,
            ))
            .child(locale_button(
                "preview-locale-zh",
                "中文",
                self.locale == Locale::ZhCn,
                Locale::ZhCn,
                cx,
            ));

        let header = div()
            .flex_none()
            .h(px(42.))
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px_4()
            .bg(rgb(0x10151d))
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xe6edf3))
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(14.))
                    .child(div().text_sm().text_color(rgb(0x8b98a9)).child(subtitle))
                    .child(div().w(px(1.)).h(px(20.)).bg(rgb(0x2a3545)))
                    .child(locale_switch),
            );

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x0b0e14))
            .child(header)
            .child(div().flex_1().w_full().child(self.chart.clone()))
    }
}
