//! gpui-kit shell: title bar, sidebar, workspace header, playback controls and
//! the status bar. The chart itself is always the KLineGP entity.

use gpui_kit::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarGroup, SidebarHeader, SidebarMenu, SidebarMenuItem,
};
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _, TitleBar, button::Button,
    button::ButtonVariants as _, h_flex, h_resizable, resizable_panel, v_flex,
};
use gpui_kit::{
    AnyElement, Context, ElementId, FontWeight, IntoElement, ParentElement as _, Styled as _, div,
    px,
};
use klinegp_preview_data as data;

use crate::app::{DesktopApp, NoticeKind, Panel, Screen};
use crate::format::{format_price, format_signed_percent, format_signed_price};
use crate::playback::PlaybackSpeed;

impl DesktopApp {
    pub(crate) fn render_shell(&mut self, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(
                h_flex()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .child(self.render_sidebar(cx))
                    .child(self.render_workspace(cx)),
            )
            .child(self.render_status_bar(cx))
            .into_any_element()
    }

    pub(crate) fn render_title_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let light = self.state.light_theme;
        let theme_tip = if light {
            self.both("Switch to dark theme", "切换到深色主题")
        } else {
            self.both("Switch to light theme", "切换到浅色主题")
        };
        let about_tip = self.both("About this demo", "关于此 Demo");

        let brand = h_flex()
            .gap(px(8.))
            .items_center()
            .child(brand_mark(cx))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::BOLD)
                    .child("KLineGP"),
            )
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(cx.theme().muted_foreground)
                    .child("DESKTOP"),
            )
            .child(div().mx(px(2.)).h(px(14.)).w(px(1.)).bg(cx.theme().border))
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(cx.theme().muted_foreground)
                    .child(self.both("Offline market workbench", "离线行情工作台")),
            );

        let workbench_active = self.screen == Screen::Workbench;
        let matrix_active = self.screen == Screen::Matrix;
        let workbench_button = Button::new("view-workbench")
            .xsmall()
            .icon(IconName::ChartPie)
            .label(self.both("Chart", "单图"))
            .on_click(cx.listener(|this, _, _, cx| this.show_workbench(cx)));
        let matrix_button = Button::new("view-matrix")
            .xsmall()
            .icon(IconName::LayoutDashboard)
            .label(self.both("Matrix", "性能矩阵"))
            .on_click(cx.listener(|this, _, _, cx| this.show_matrix(cx)));
        let (workbench_button, matrix_button) = if workbench_active {
            (workbench_button.primary(), matrix_button.ghost())
        } else if matrix_active {
            (workbench_button.ghost(), matrix_button.primary())
        } else {
            (workbench_button.ghost(), matrix_button.ghost())
        };
        let actions = h_flex()
            .gap(px(3.))
            .items_center()
            .child(workbench_button)
            .child(matrix_button)
            .child(div().mx(px(4.)).h(px(14.)).w(px(1.)).bg(cx.theme().border))
            .child(
                Button::new("title-theme")
                    .ghost()
                    .xsmall()
                    .icon(if light { IconName::Moon } else { IconName::Sun })
                    .tooltip(theme_tip)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx))),
            )
            .child(
                Button::new("title-about")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Info)
                    .tooltip(about_tip)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_panel(Panel::About, cx))),
            );

        TitleBar::new()
            .child(brand)
            .child(actions)
            .into_any_element()
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let collapsed = self.sidebar_collapsed;
        let mut saved = Vec::with_capacity(data::SYMBOLS.len());
        for index in 0..data::SYMBOLS.len() {
            let symbol = &data::SYMBOLS[index];
            let price = self.live_price(index);
            let price_text = format_price(price, data::price_decimals(price));
            let pct = self.watch_change_percent(index);
            let pct_text = format_signed_percent(pct);
            let price_color = cx.theme().foreground;
            let delta_color = if pct > 0.0 {
                cx.theme().success
            } else if pct < 0.0 {
                cx.theme().danger
            } else {
                cx.theme().muted_foreground
            };
            let item = SidebarMenuItem::new(symbol.code)
                .id(ElementId::Name(format!("watch-symbol-{index}").into()))
                .icon(if index == self.state.symbol_index {
                    IconName::StarFill
                } else {
                    IconName::Star
                })
                .active(index == self.state.symbol_index)
                .accessibility_label(symbol.code)
                .on_click(cx.listener(move |this, _, _, cx| this.select_symbol(index, cx)))
                .suffix(move |_, _| {
                    v_flex()
                        .items_end()
                        .gap(px(1.))
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(price_color)
                                .child(price_text.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(9.))
                                .text_color(delta_color)
                                .child(pct_text.clone()),
                        )
                        .into_any_element()
                });
            saved.push(item);
        }

        let header = if collapsed {
            div()
                .text_size(px(10.))
                .font_weight(FontWeight::BOLD)
                .text_color(cx.theme().muted_foreground)
                .child("K")
                .into_any_element()
        } else {
            h_flex()
                .gap(px(6.))
                .items_center()
                .child(div().size(px(6.)).rounded(px(999.)).bg(cx.theme().success))
                .child(
                    div()
                        .text_size(px(10.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(cx.theme().muted_foreground)
                        .child(self.both("MARKET WORKSPACE", "行情工作台")),
                )
                .into_any_element()
        };

        let footer = if collapsed {
            div().child(IconName::Info).into_any_element()
        } else {
            v_flex()
                .gap(px(3.))
                .child(
                    h_flex()
                        .gap(px(5.))
                        .items_center()
                        .child(div().size(px(6.)).rounded(px(999.)).bg(cx.theme().success))
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(cx.theme().muted_foreground)
                                .child(self.both("Synthetic data · Offline", "合成数据 · 离线")),
                        ),
                )
                .child(
                    div()
                        .text_size(px(9.))
                        .text_color(cx.theme().muted_foreground)
                        .child("gpui-kit 1.0 · KLineGP 0.1"),
                )
                .into_any_element()
        };

        Sidebar::new("desktop-sidebar")
            .w(px(238.))
            .h_full()
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .collapsible(SidebarCollapsible::Icon)
            .collapsed(collapsed)
            .header(SidebarHeader::new().child(header))
            .child(
                SidebarGroup::new(self.both("Watchlist", "自选列表"))
                    .child(SidebarMenu::new().children(saved)),
            )
            .child(
                SidebarGroup::new(self.both("Explore", "查看")).child(
                    SidebarMenu::new()
                        .child(
                            SidebarMenuItem::new(self.both("Indicators", "指标"))
                                .id("sidebar-indicators")
                                .icon(IconName::Settings2)
                                .active(self.panel == Some(Panel::Indicators))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_panel(Panel::Indicators, cx)
                                })),
                        )
                        .child(
                            SidebarMenuItem::new(self.both("Chart settings", "图表设置"))
                                .id("sidebar-settings")
                                .icon(IconName::Settings)
                                .active(self.panel == Some(Panel::Settings))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_panel(Panel::Settings, cx)
                                })),
                        )
                        .child(
                            SidebarMenuItem::new(self.both("About", "关于"))
                                .id("sidebar-about")
                                .icon(IconName::Info)
                                .active(self.panel == Some(Panel::About))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_panel(Panel::About, cx)
                                })),
                        ),
                ),
            )
            .footer(footer)
            .into_any_element()
    }

    fn render_workspace(&mut self, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .h_full()
            .child(self.render_workspace_header(cx))
            .child(self.render_chart_controls(cx))
            .child(self.render_chart_area(cx))
            .into_any_element()
    }

    fn render_workspace_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let code = self.symbol_code();
        let initial = code.chars().next().unwrap_or('K');
        let description = self.symbol_description();
        let price = self.playback.display_price();
        let decimals = data::price_decimals(price);
        let change = self.playback.change();
        let pct = self.playback.change_percent();
        let change_color = if change > 0.0 {
            cx.theme().success
        } else if change < 0.0 {
            cx.theme().danger
        } else {
            cx.theme().muted_foreground
        };
        let toggle_icon = if self.sidebar_collapsed {
            IconName::PanelLeftOpen
        } else {
            IconName::PanelLeftClose
        };
        let toggle_tip = if self.sidebar_collapsed {
            self.both("Show sidebar", "展开侧栏")
        } else {
            self.both("Collapse sidebar", "折叠侧栏")
        };

        let identity = h_flex()
            .gap(px(10.))
            .items_center()
            .min_w(px(0.))
            .child(
                Button::new("sidebar-toggle")
                    .ghost()
                    .small()
                    .icon(toggle_icon)
                    .tooltip(toggle_tip)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx))),
            )
            .child(
                div()
                    .size(px(32.))
                    .rounded(px(8.))
                    .bg(cx.theme().primary)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(16.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(cx.theme().primary_foreground)
                    .child(initial.to_string()),
            )
            .child(
                v_flex()
                    .gap(px(1.))
                    .min_w(px(0.))
                    .child(
                        h_flex()
                            .gap(px(7.))
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(code),
                            )
                            .child(
                                div()
                                    .px(px(5.))
                                    .py(px(1.))
                                    .rounded(px(4.))
                                    .bg(cx.theme().primary.opacity(0.14))
                                    .text_color(cx.theme().primary)
                                    .text_size(px(8.))
                                    .font_weight(FontWeight::BOLD)
                                    .child("SIM"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(cx.theme().muted_foreground)
                            .child(description),
                    ),
            );

        let quote = h_flex().gap(px(8.)).items_end().child(
            v_flex()
                .gap(px(1.))
                .child(
                    div()
                        .text_size(px(9.))
                        .text_color(cx.theme().muted_foreground)
                        .child(self.both("Last price · vs. prior close", "最新价 · 相对前收")),
                )
                .child(
                    h_flex()
                        .gap(px(7.))
                        .items_center()
                        .child(
                            div()
                                .text_size(px(20.))
                                .font_weight(FontWeight::BOLD)
                                .child(format_price(price, decimals)),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(change_color)
                                .child(format_signed_price(change, decimals)),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(change_color)
                                .child(format_signed_percent(pct)),
                        ),
                ),
        );

        let button = |id: &'static str, icon, label: &'static str, active: bool| {
            let button = Button::new(id).small().icon(icon).label(label);
            if active {
                button.primary()
            } else {
                button.secondary()
            }
        };
        let actions = h_flex()
            .gap(px(6.))
            .items_center()
            .child(
                button(
                    "header-indicators",
                    IconName::Settings2,
                    self.both("Indicators", "指标"),
                    self.panel == Some(Panel::Indicators),
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_panel(Panel::Indicators, cx))),
            )
            .child(
                button(
                    "header-settings",
                    IconName::Settings,
                    self.both("Settings", "设置"),
                    self.panel == Some(Panel::Settings),
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_panel(Panel::Settings, cx))),
            )
            .child(
                button(
                    "header-export",
                    IconName::FileText,
                    self.both("Export SVG", "导出 SVG"),
                    false,
                )
                .tooltip(self.both(
                    "Export the chart scene as a vector SVG file",
                    "将图表场景导出为矢量 SVG 文件",
                ))
                .on_click(cx.listener(|this, _, _, cx| this.export_svg(cx))),
            );

        h_flex()
            .h(px(56.))
            .flex_none()
            .w_full()
            .px(px(14.))
            .gap(px(12.))
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(
                h_flex()
                    .gap(px(16.))
                    .items_center()
                    .min_w(px(0.))
                    .child(identity)
                    .child(quote),
            )
            .child(actions)
            .into_any_element()
    }

    fn render_chart_controls(&self, cx: &mut Context<Self>) -> AnyElement {
        let selected_timeframe = data::TIMEFRAMES
            .iter()
            .position(|period| *period == self.state.period)
            .unwrap_or(0);
        let playing = self.playback.playing;
        let play_label = if playing {
            self.both("Pause", "暂停")
        } else {
            self.both("Play ticks", "播放 Tick")
        };

        let timeframe_tabs = TabBar::new("timeframe-tabs")
            .segmented()
            .xsmall()
            .selected_index(selected_timeframe)
            .on_click(cx.listener(|this, index, _, cx| {
                if let Some(period) = data::TIMEFRAMES.get(*index) {
                    this.select_period(*period, cx);
                }
            }))
            .children(
                data::TIMEFRAMES
                    .iter()
                    .map(|period| Tab::new().label(data::period_label(*period))),
            );

        let speed_tabs = TabBar::new("playback-speed")
            .segmented()
            .xsmall()
            .selected_index(self.playback.speed.index())
            .on_click(cx.listener(|this, index, _, cx| {
                this.set_playback_speed(PlaybackSpeed::from_index(*index), cx)
            }))
            .children(
                PlaybackSpeed::ALL
                    .iter()
                    .map(|speed| Tab::new().label(speed.label())),
            );

        h_flex()
            .h(px(42.))
            .flex_none()
            .w_full()
            .px(px(14.))
            .gap(px(8.))
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(
                h_flex()
                    .gap(px(3.))
                    .items_center()
                    .child(
                        div()
                            .mr(px(4.))
                            .text_size(px(9.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.both("INTERVAL", "周期")),
                    )
                    .child(timeframe_tabs),
            )
            .child(
                h_flex()
                    .gap(px(6.))
                    .items_center()
                    .child(
                        div()
                            .mr(px(2.))
                            .text_size(px(9.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(cx.theme().muted_foreground)
                            .child(self.both("SIMULATED TAPE", "模拟回放")),
                    )
                    .child(
                        Button::new("playback-toggle")
                            .primary()
                            .small()
                            .icon(if playing {
                                IconName::Pause
                            } else {
                                IconName::Play
                            })
                            .label(play_label)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_playback(cx))),
                    )
                    .child(
                        Button::new("playback-reset")
                            .secondary()
                            .small()
                            .icon(IconName::RotateCw)
                            .label(self.both("Reset", "重置"))
                            .on_click(cx.listener(|this, _, _, cx| this.reload_data(cx))),
                    )
                    .child(speed_tabs),
            )
            .into_any_element()
    }

    fn render_chart_area(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if !self.state.market.enabled {
            return div()
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .child(self.chart.clone())
                .into_any_element();
        }

        div()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(
                h_resizable("desktop-chart-market")
                    .child(
                        resizable_panel().child(
                            div()
                                .size_full()
                                .min_w(px(0.))
                                .min_h(px(0.))
                                .child(self.chart.clone()),
                        ),
                    )
                    .child(
                        resizable_panel()
                            .size(px(292.))
                            .size_range(px(252.)..px(380.))
                            .fixed()
                            .child(self.render_market_panel(cx)),
                    ),
            )
            .into_any_element()
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let dot_color = if self.playback.playing {
            cx.theme().success
        } else if self.playback.ticks == 0 {
            cx.theme().muted_foreground
        } else {
            cx.theme().warning
        };
        let notice_color = self.notice.as_ref().map(|notice| match notice.kind {
            NoticeKind::Success => cx.theme().success,
            NoticeKind::Error => cx.theme().danger,
        });

        let mut bar = StatusBar::new()
            .w_full()
            .left(
                h_flex()
                    .gap(px(6.))
                    .items_center()
                    .child(div().size(px(6.)).rounded(px(999.)).bg(dot_color))
                    .child(self.status_line()),
            )
            .right(self.both("Synthetic data · Offline", "合成数据 · 离线"))
            .right("GPUI + gpui-kit");
        if let Some(notice) = &self.notice {
            bar = bar.child(
                div()
                    .text_color(notice_color.unwrap_or_else(|| cx.theme().muted_foreground))
                    .child(notice.text.clone()),
            );
        }
        bar.into_any_element()
    }
}

fn brand_mark(cx: &mut Context<DesktopApp>) -> AnyElement {
    div()
        .size(px(22.))
        .rounded(px(6.))
        .bg(cx.theme().primary)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(cx.theme().primary_foreground)
        .child("K")
        .into_any_element()
}
