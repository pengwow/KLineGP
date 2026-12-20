//! 预览宿主视图：顶栏（品牌 + Synthetic data 声明）和填满余下区域的 KLineGP 图表。

use gpui::prelude::*;
use gpui::{
    Context, Entity, FontWeight, IntoElement, ParentElement, Render, Styled, Window, div, px, rgb,
};
use klinegp::{ChartConfig, KLineChartView, Locale, Series, Theme};

pub struct PreviewApp {
    chart: Entity<KLineChartView>,
    boot_hidden: bool,
}

impl PreviewApp {
    pub fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let mut config = ChartConfig::default();
        config.locale = Locale::EnUs;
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
        }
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

impl Render for PreviewApp {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if !self.boot_hidden {
            // 第一帧可见即移除 HTML 加载占位。占位是 fixed 覆盖层，不参与 canvas 布局。
            self.hide_boot_placeholder();
        }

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
                    .child("KLineGP Preview"),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x8b98a9))
                    .child("Synthetic data · GPUI Web (WASM)"),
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
