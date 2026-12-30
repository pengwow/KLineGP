//! Market depth panel, indicator picker, settings sheet and the about sheet.

use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _,
    button::Button,
    button::ButtonVariants as _,
    checkbox::Checkbox,
    h_flex,
    switch::Switch,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, FontWeight, Hsla, SharedString, div, px, rgba};
use klinegp::{BigNumberStyle, ChartStyle, Locale, PriceScaleMode};
use klinegp_preview_data as data;

use crate::app::{DesktopApp, Panel};
use crate::format::{
    TIMEZONE_OFFSETS, chart_style_label, format_price, format_quantity, format_signed_percent,
    format_signed_price, price_scale_mode_label, timezone_label,
};
use crate::indicators::IndicatorChoice;

const RECENT_TRADES_VISIBLE: usize = 3;
const PRICE_MODES: [PriceScaleMode; 3] = [
    PriceScaleMode::Linear,
    PriceScaleMode::Percent,
    PriceScaleMode::Log,
];

impl DesktopApp {
    pub(crate) fn render_panel(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let panel = self.panel?;
        let (title, subtitle, width, body) = match panel {
            Panel::Indicators => (
                self.both("Indicators", "指标"),
                self.both(
                    "Main-chart overlays and indicator panes",
                    "主图叠加与副图窗格",
                ),
                500.,
                self.render_indicators_body(cx),
            ),
            Panel::Settings => (
                self.both("Chart settings", "图表设置"),
                self.both(
                    "Appearance, price axis, timezone, interaction and market data",
                    "外观、价格轴、时区、交互与盘口数据",
                ),
                560.,
                self.render_settings_body(cx),
            ),
            Panel::About => (
                self.both("About KLineGP Desktop", "关于 KLineGP Desktop"),
                self.both(
                    "A native chart workbench built on gpui-kit",
                    "基于 gpui-kit 的原生图表工作台",
                ),
                520.,
                self.render_about_body(cx),
            ),
        };
        let card = self.modal_card(title, Some(subtitle.into()), width, body, cx);
        Some(
            div()
                .id("desktop-modal")
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .id("desktop-modal-backdrop")
                        .absolute()
                        .top(px(0.))
                        .left(px(0.))
                        .size_full()
                        .bg(rgba(0x000000b8))
                        .on_click(cx.listener(|this, _, _, cx| this.close_panel(cx))),
                )
                .child(card)
                .occlude()
                .into_any_element(),
        )
    }

    fn modal_card(
        &self,
        title: impl Into<SharedString>,
        subtitle: Option<SharedString>,
        width: f32,
        body: AnyElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = title.into();
        let close = Button::new("panel-close")
            .ghost()
            .xsmall()
            .icon(IconName::Close)
            .tooltip(self.both("Close", "关闭"))
            .on_click(cx.listener(|this, _, _, cx| this.close_panel(cx)));
        let mut heading = v_flex().gap(px(3.)).child(
            div()
                .text_size(px(17.))
                .font_weight(FontWeight::BOLD)
                .text_color(cx.theme().popover_foreground)
                .child(title),
        );
        if let Some(subtitle) = subtitle {
            heading = heading.child(
                div()
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground)
                    .child(subtitle),
            );
        }
        v_flex()
            .id("panel-card")
            .w(px(width))
            .max_h(px(650.))
            .gap(px(14.))
            .p(px(20.))
            .rounded(cx.theme().radius_lg)
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .shadow_lg()
            .child(
                h_flex()
                    .items_start()
                    .justify_between()
                    .gap(px(16.))
                    .child(heading)
                    .child(close),
            )
            .child(body)
            .occlude()
            .into_any_element()
    }

    fn render_indicators_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let mut main_rows = Vec::new();
        for (index, choice) in IndicatorChoice::MAIN.into_iter().enumerate() {
            let checked = choice.checked(&self.state.indicators);
            main_rows.push(
                div()
                    .h(px(27.))
                    .child(
                        Checkbox::new(("indicator-main", index))
                            .label(choice.label(self.state.locale))
                            .checked(checked)
                            .on_change(cx.listener(move |this, checked, _, cx| {
                                this.set_indicator(choice, *checked, cx)
                            })),
                    )
                    .into_any_element(),
            );
        }
        let mut sub_rows = Vec::new();
        for (index, choice) in IndicatorChoice::SUB.into_iter().enumerate() {
            let checked = choice.checked(&self.state.indicators);
            sub_rows.push(
                div()
                    .h(px(27.))
                    .child(
                        Checkbox::new(("indicator-sub", index))
                            .label(choice.label(self.state.locale))
                            .checked(checked)
                            .on_change(cx.listener(move |this, checked, _, cx| {
                                this.set_indicator(choice, *checked, cx)
                            })),
                    )
                    .into_any_element(),
            );
        }

        v_flex()
            .w_full()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(muted)
                    .child(self.both("MAIN-CHART OVERLAYS", "主图叠加")),
            )
            .child(v_flex().gap(px(2.)).children(main_rows))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(muted)
                    .child(self.both("INDICATOR PANES", "副图窗格")),
            )
            .child(v_flex().gap(px(2.)).children(sub_rows))
            .child(div().h(px(1.)).w_full().bg(border))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(muted)
                    .child(self.both("0.4 DEMO CONTROLS", "0.4 演示控制")),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap(px(6.))
                    .flex_wrap()
                    .child(
                        Button::new("demo-stepband-upper-style")
                            .secondary()
                            .xsmall()
                            .label(self.both("UPPER style", "UPPER 样式"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cycle_step_band_style(0, cx)
                            })),
                    )
                    .child(
                        Button::new("demo-stepband-band-style")
                            .secondary()
                            .xsmall()
                            .label(self.both("BAND style", "BAND 样式"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cycle_step_band_style(1, cx)
                            })),
                    )
                    .child(
                        Button::new("demo-apply-hex")
                            .secondary()
                            .xsmall()
                            .label(self.both("Apply #7C4DFF", "应用 #7C4DFF"))
                            .on_click(cx.listener(|this, _, _, cx| this.apply_demo_hex_color(cx))),
                    )
                    .child(
                        Button::new("demo-clear-unlocked")
                            .secondary()
                            .xsmall()
                            .label(self.both("Clear unlocked", "清除未锁定"))
                            .on_click(cx.listener(|this, _, _, cx| this.clear_unlocked_overlays(cx))),
                    )
                    .child(
                        Button::new("demo-save-overlays")
                            .secondary()
                            .xsmall()
                            .label(self.both("Save overlays", "保存画线"))
                            .on_click(cx.listener(|this, _, _, cx| this.save_overlays(cx))),
                    )
                    .child(
                        Button::new("demo-load-overlays")
                            .secondary()
                            .xsmall()
                            .label(self.both("Load overlays", "加载画线"))
                            .on_click(cx.listener(|this, _, _, cx| this.load_overlays(cx))),
                    )
                    .child(
                        Button::new("demo-load-v1-overlays")
                            .secondary()
                            .xsmall()
                            .label(self.both("v1 sample", "v1 示例"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.load_legacy_v1_overlays(cx)
                            })),
                    ),
            )
            .child(
                h_flex().w_full().gap(px(6.)).flex_wrap().child(
                    Button::new("demo-export-snapshots")
                        .secondary()
                        .xsmall()
                        .label(self.both("Export snapshots JSON", "导出指标快照"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.export_indicator_snapshots(cx)
                        })),
                ),
            )
            .child(div().text_size(px(10.)).text_color(muted).child(self.both(
                "Hotkeys: b cycles STEPBAND UPPER style; Ctrl+L clears unlocked overlays. Style presets cycle Default → Accent → Alternate.",
                "热键：b 切换 STEPBAND 上轨样式；Ctrl+L 清除未锁定画线。样式预设按 默认 → 强调 → 粗线 循环。",
            )))
            .child(div().text_size(px(11.)).text_color(muted).child(self.both(
                "Indicator changes apply instantly at runtime and preserve tick playback, drawings and zoom. CHANNEL and STEPBAND are custom indicators provided by the shared catalog.",
                "指标变更在运行时即时生效，保留 Tick 回放、绘图与缩放。CHANNEL 与 STEPBAND 是共享目录提供的自定义指标。",
            )))
            .child(
                h_flex().justify_end().child(
                    Button::new("indicators-done")
                        .primary()
                        .small()
                        .label(self.both("Done", "完成"))
                        .on_click(cx.listener(|this, _, _, cx| this.close_panel(cx))),
                ),
            )
            .into_any_element()
    }

    fn render_settings_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let secondary = cx.theme().secondary;

        let theme_tabs = TabBar::new("settings-theme-tabs")
            .segmented()
            .xsmall()
            .selected_index(if self.state.light_theme { 1 } else { 0 })
            .on_click(cx.listener(|this, index, _, cx| this.set_theme(*index == 1, cx)))
            .child(Tab::new().label(self.both("Dark", "深色")))
            .child(Tab::new().label(self.both("Light", "浅色")));
        let language_tabs = TabBar::new("settings-language-tabs")
            .segmented()
            .xsmall()
            .selected_index(if self.state.locale == Locale::ZhCn {
                0
            } else {
                1
            })
            .on_click(cx.listener(|this, index, _, cx| {
                let locale = if *index == 0 {
                    Locale::ZhCn
                } else {
                    Locale::EnUs
                };
                this.set_locale(locale, cx);
            }))
            .child(Tab::new().label("中文"))
            .child(Tab::new().label("English"));

        let style_index = ChartStyle::ALL
            .iter()
            .position(|style| *style == self.state.chart_style)
            .unwrap_or(0);
        let style_tabs = TabBar::new("settings-style-tabs")
            .segmented()
            .xsmall()
            .selected_index(style_index)
            .on_click(cx.listener(|this, index, _, cx| {
                if let Some(style) = ChartStyle::ALL.get(*index) {
                    this.set_style(*style, cx);
                }
            }))
            .children(
                ChartStyle::ALL
                    .iter()
                    .map(|style| Tab::new().label(chart_style_label(*style, self.state.locale))),
            );

        let price_index = PRICE_MODES
            .iter()
            .position(|mode| *mode == self.state.price_scale_mode)
            .unwrap_or(0);
        let price_tabs =
            TabBar::new("settings-price-tabs")
                .segmented()
                .xsmall()
                .selected_index(price_index)
                .on_click(cx.listener(|this, index, _, cx| {
                    if let Some(mode) = PRICE_MODES.get(*index) {
                        this.set_price_mode(*mode, cx);
                    }
                }))
                .children(PRICE_MODES.iter().map(|mode| {
                    Tab::new().label(price_scale_mode_label(*mode, self.state.locale))
                }));

        let timezone_index = TIMEZONE_OFFSETS
            .iter()
            .position(|minutes| *minutes == self.state.timezone_minutes)
            .unwrap_or(0);
        let timezone_tabs = TabBar::new("settings-timezone-tabs")
            .segmented()
            .xsmall()
            .selected_index(timezone_index)
            .on_click(cx.listener(|this, index, _, cx| {
                if let Some(minutes) = TIMEZONE_OFFSETS.get(*index) {
                    this.set_timezone(*minutes, cx);
                }
            }))
            .children(
                TIMEZONE_OFFSETS
                    .iter()
                    .map(|minutes| Tab::new().label(timezone_label(*minutes))),
            );

        let big_number_tabs = TabBar::new("settings-big-number-tabs")
            .segmented()
            .xsmall()
            .selected_index(
                if self.state.big_number_style == BigNumberStyle::International {
                    0
                } else {
                    1
                },
            )
            .on_click(cx.listener(|this, index, _, cx| {
                this.set_big_number_style(
                    if *index == 0 {
                        BigNumberStyle::International
                    } else {
                        BigNumberStyle::Chinese
                    },
                    cx,
                );
            }))
            .child(Tab::new().label("K/M/B/T"))
            .child(Tab::new().label("万/亿/万亿"));

        let depth_index = data::ORDER_BOOK_DEPTH_OPTIONS
            .iter()
            .position(|depth| *depth == self.state.market.depth)
            .unwrap_or(1);
        let depth_tabs = TabBar::new("settings-depth-tabs")
            .segmented()
            .xsmall()
            .selected_index(depth_index)
            .on_click(cx.listener(|this, index, _, cx| {
                if let Some(depth) = data::ORDER_BOOK_DEPTH_OPTIONS.get(*index) {
                    this.set_market_depth(*depth, cx);
                }
            }))
            .children(data::ORDER_BOOK_DEPTH_OPTIONS.iter().map(|depth| {
                Tab::new().label(if self.state.locale == Locale::EnUs {
                    format!("{depth} levels")
                } else {
                    format!("{depth} 档")
                })
            }));

        let appearance = h_flex()
            .w_full()
            .gap(px(24.))
            .items_start()
            .child(
                v_flex()
                    .flex_1()
                    .gap(px(5.))
                    .child(caption(self.both("THEME", "主题"), muted))
                    .child(theme_tabs),
            )
            .child(
                v_flex()
                    .flex_1()
                    .gap(px(5.))
                    .child(caption(self.both("LANGUAGE", "语言"), muted))
                    .child(language_tabs),
            );

        let market_row = |label: &'static str, checked: bool, id: &'static str| {
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().foreground)
                        .child(label),
                )
                .child(
                    Switch::new(id)
                        .checked(checked)
                        .accessibility_label(label)
                        .on_change(cx.listener(move |this, checked, _, cx| {
                            if id == "market-enabled" {
                                this.set_market_panel_enabled(*checked, cx);
                            } else {
                                this.set_market_recent_trades(*checked, cx);
                            }
                        })),
                )
                .into_any_element()
        };

        let market_section = v_flex()
            .w_full()
            .gap(px(8.))
            .p(px(10.))
            .rounded(cx.theme().radius)
            .bg(secondary)
            .border_1()
            .border_color(border)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(caption(
                        self.both("MARKET DATA PANEL", "盘口数据面板"),
                        muted,
                    ))
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(muted)
                            .child(self.both("Synthetic feed only", "仅合成数据")),
                    ),
            )
            .child(market_row(
                self.both("Show order book panel", "显示盘口面板"),
                self.state.market.enabled,
                "market-enabled",
            ))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.))
                            .child(self.both("Order book depth", "订单簿档位")),
                    )
                    .child(depth_tabs),
            )
            .child(market_row(
                self.both("Recent trades", "最近成交"),
                self.state.market.recent_trades,
                "market-recent-trades",
            ));

        let zoom_label = self.both("Zoom gestures", "缩放手势");
        let pan_label = self.both("Pan gestures", "平移手势");
        let interaction_section = v_flex()
            .w_full()
            .gap(px(8.))
            .p(px(10.))
            .rounded(cx.theme().radius)
            .bg(secondary)
            .border_1()
            .border_color(border)
            .child(caption(self.both("INTERACTION", "交互"), muted))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(cx.theme().foreground)
                            .child(zoom_label),
                    )
                    .child(
                        Switch::new("interaction-zoom")
                            .checked(self.state.zoom_enabled)
                            .accessibility_label(zoom_label)
                            .on_change(cx.listener(|this, checked, _, cx| {
                                this.set_zoom_enabled(*checked, cx)
                            })),
                    ),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(cx.theme().foreground)
                            .child(pan_label),
                    )
                    .child(
                        Switch::new("interaction-pan")
                            .checked(self.state.scroll_enabled)
                            .accessibility_label(pan_label)
                            .on_change(cx.listener(|this, checked, _, cx| {
                                this.set_scroll_enabled(*checked, cx)
                            })),
                    ),
            );

        v_flex()
            .w_full()
            .gap(px(11.))
            .child(appearance)
            .child(
                v_flex()
                    .gap(px(5.))
                    .child(caption(self.both("CANDLE STYLE", "蜡烛形态"), muted))
                    .child(style_tabs),
            )
            .child(
                v_flex()
                    .gap(px(5.))
                    .child(caption(self.both("PRICE SCALE", "价格轴"), muted))
                    .child(price_tabs),
            )
            .child(
                v_flex()
                    .gap(px(5.))
                    .child(caption(self.both("DISPLAY TIMEZONE", "显示时区"), muted))
                    .child(timezone_tabs),
            )
            .child(
                v_flex()
                    .gap(px(5.))
                    .child(caption(
                        self.both("BIG-NUMBER FORMAT (HOST UI)", "大数格式（宿主展示）"),
                        muted,
                    ))
                    .child(big_number_tabs)
                    .child(div().text_size(px(10.)).text_color(muted).child(self.both(
                        "Host-only display for volumes and counters; chart axes and tooltips keep their existing formatting.",
                        "仅用于宿主成交量与计数文本；不改变图表价格轴与 tooltip 的格式化。",
                    ))),
            )
            .child(interaction_section)
            .child(market_section)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        Button::new("settings-reset")
                            .secondary()
                            .small()
                            .icon(IconName::RotateCw)
                            .label(self.both("Restore defaults", "恢复默认"))
                            .on_click(cx.listener(|this, _, _, cx| this.reset_settings(cx))),
                    )
                    .child(
                        Button::new("settings-done")
                            .primary()
                            .small()
                            .label(self.both("Done", "完成"))
                            .on_click(cx.listener(|this, _, _, cx| this.close_panel(cx))),
                    ),
            )
            .into_any_element()
    }

    fn render_about_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let rows = [
            (
                self.both("Chart", "图表"),
                self.both(
                    "KLineGP · KLineChartView (native GPUI element)",
                    "KLineGP · KLineChartView（原生 GPUI 图元）",
                ),
            ),
            (
                self.both("Desktop shell", "桌面外壳"),
                "gpui-kit 1.0 · TitleBar, Sidebar, Tabs, StatusBar, Resizable",
            ),
            (
                self.both("Market data", "行情数据"),
                self.both(
                    "Deterministic synthetic market, tick playback and order book",
                    "确定性合成行情、Tick 回放与模拟盘口",
                ),
            ),
            (
                self.both("Boundaries", "边界"),
                self.both(
                    "Offline demo · no live feed, orders, accounts or API keys",
                    "离线演示 · 不连接实时行情、交易、账户或 API Key",
                ),
            ),
        ];
        v_flex()
            .w_full()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(19.))
                    .text_color(cx.theme().popover_foreground)
                    .child(self.both(
                        "A native desktop demo that pairs the KLineGP chart engine with the gpui-kit application shell. The chart keeps its own panes, overlays, zoom and tools; gpui-kit supplies the window chrome and controls around it.",
                        "这是一个把 KLineGP 图表引擎与 gpui-kit 桌面外壳结合起来的原生桌面 Demo。图表保留自己的窗格、Overlay、缩放和工具；gpui-kit 负责窗口外壳与周围控件。",
                    )),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(0.))
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(border)
                    .children(rows.into_iter().enumerate().map(|(index, (label, value))| {
                        h_flex()
                            .w_full()
                            .items_start()
                            .gap(px(14.))
                            .px(px(10.))
                            .py(px(7.))
                            .when(index > 0, |row| row.border_t_1().border_color(border))
                            .child(
                                div()
                                    .w(px(74.))
                                    .flex_none()
                                    .text_size(px(10.))
                                    .text_color(muted)
                                    .child(label),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(11.))
                                    .text_color(cx.theme().popover_foreground)
                                    .child(value),
                            )
                            .into_any_element()
                    })),
            )
            .child(
                div()
                    .text_size(px(10.)
                    )
                    .text_color(muted)
                    .child("v0.1.0 · Rust 1.101 · GPUI 0.3 · 2026-12-20"),
            )
            .child(
                h_flex().justify_end().child(
                    Button::new("about-done")
                        .primary()
                        .small()
                        .label(self.both("Close", "关闭"))
                        .on_click(cx.listener(|this, _, _, cx| this.close_panel(cx))),
                ),
            )
            .into_any_element()
    }

    pub(crate) fn render_market_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(order_book) = self.playback.order_book.as_ref() else {
            return div().size_full().bg(cx.theme().sidebar).into_any_element();
        };
        let snapshot = order_book.snapshot();
        let depth = self
            .state
            .market
            .depth
            .min(snapshot.asks.len())
            .min(snapshot.bids.len());
        if depth == 0 {
            return div().size_full().bg(cx.theme().sidebar).into_any_element();
        }

        let fg = cx.theme().foreground;
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let panel_bg = cx.theme().sidebar;
        let card_bg = cx.theme().secondary;
        let bid = cx.theme().success;
        let ask = cx.theme().danger;
        let warning = cx.theme().warning;

        let price = snapshot.last_price;
        let reference = self.playback.previous_close;
        let change = price - reference;
        let change_percent = if reference > 0.0 {
            change / reference * 100.0
        } else {
            0.0
        };
        let change_color = if change > 0.0 {
            bid
        } else if change < 0.0 {
            ask
        } else {
            muted
        };
        let last_color = if change == 0.0 { fg } else { change_color };
        let decimals = data::price_decimals(price);
        let (status_label, status_color) = if self.playback.playing {
            (self.both("SIM · PLAYING", "模拟中"), bid)
        } else if self.playback.ticks > 0 {
            (self.both("PAUSED", "已暂停"), warning)
        } else {
            (self.both("READY", "待播放"), muted)
        };
        let best_bid = snapshot
            .bids
            .first()
            .map(|level| level.price)
            .unwrap_or(price);
        let best_ask = snapshot
            .asks
            .first()
            .map(|level| level.price)
            .unwrap_or(price);
        let visible_bid_total: f64 = snapshot
            .bids
            .iter()
            .take(depth)
            .map(|level| level.quantity)
            .sum();
        let visible_ask_total: f64 = snapshot
            .asks
            .iter()
            .take(depth)
            .map(|level| level.quantity)
            .sum();
        let visible_total = visible_bid_total + visible_ask_total;
        let bid_ratio = if visible_total > 0.0 {
            visible_bid_total / visible_total
        } else {
            0.5
        };
        let bid_width = (180.0 * bid_ratio.clamp(0.0, 1.0)) as f32;
        let max_cumulative = visible_bid_total.max(visible_ask_total).max(1.0);

        let header = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(muted)
                    .child(self.both("MARKET DEPTH", "盘口深度")),
            )
            .child(
                h_flex()
                    .gap(px(5.))
                    .items_center()
                    .child(div().size(px(6.)).rounded(px(999.)).bg(status_color))
                    .child(
                        div()
                            .text_size(px(9.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(status_color)
                            .child(status_label),
                    ),
            );

        let last_row = h_flex()
            .w_full()
            .items_end()
            .justify_between()
            .child(
                v_flex()
                    .gap(px(0.))
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(muted)
                            .child(self.both("Last price", "最新价")),
                    )
                    .child(
                        div()
                            .text_size(px(23.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(last_color)
                            .child(format_price(price, decimals)),
                    ),
            )
            .child(
                v_flex()
                    .items_end()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(change_color)
                            .child(format_signed_price(change, decimals)),
                    )
                    .child(
                        div()
                            .text_size(px(9.))
                            .text_color(change_color)
                            .child(format_signed_percent(change_percent)),
                    ),
            );

        let stat_card = |label: &'static str, value: String, color: Hsla| {
            v_flex()
                .flex_1()
                .gap(px(1.))
                .px(px(7.))
                .py(px(5.))
                .rounded(px(6.))
                .bg(card_bg)
                .border_1()
                .border_color(border)
                .child(div().text_size(px(8.)).text_color(muted).child(label))
                .child(
                    div()
                        .text_size(px(11.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(color)
                        .child(value),
                )
                .into_any_element()
        };
        let stat_cards = h_flex()
            .w_full()
            .gap(px(6.))
            .child(stat_card(
                self.both("BEST BID", "买一"),
                format_price(best_bid, decimals),
                bid,
            ))
            .child(stat_card(
                self.both("BEST ASK", "卖一"),
                format_price(best_ask, decimals),
                ask,
            ))
            .child(stat_card(
                self.both("SPREAD", "价差"),
                format_price(snapshot.spread, decimals),
                fg,
            ));

        let imbalance = v_flex()
            .w_full()
            .gap(px(3.))
            .child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .text_size(px(9.))
                    .child(div().text_color(bid).child(format!(
                        "{} {:.0}%",
                        self.both("Bids", "买盘"),
                        bid_ratio * 100.0
                    )))
                    .child(div().text_color(ask).child(format!(
                        "{} {:.0}%",
                        self.both("Asks", "卖盘"),
                        (1.0 - bid_ratio) * 100.0
                    ))),
            )
            .child(
                h_flex()
                    .w_full()
                    .h(px(4.))
                    .gap(px(0.))
                    .rounded(px(999.))
                    .overflow_hidden()
                    .child(div().h_full().w(px(bid_width)).bg(bid))
                    .child(div().flex_1().h_full().bg(ask)),
            );

        let book_meta = format!(
            "{} {} · #{:04}",
            depth,
            self.both("levels", "档"),
            snapshot.sequence
        );
        let book_header = h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(muted)
                    .child(self.both("ORDER BOOK", "订单簿")),
            )
            .child(div().text_size(px(9.)).text_color(muted).child(book_meta));
        let book_columns = h_flex()
            .w_full()
            .h(px(15.))
            .text_size(px(9.))
            .text_color(muted)
            .child(div().w(px(66.)).child(self.both("Price", "价格")))
            .child(
                div()
                    .w(px(48.))
                    .text_right()
                    .child(self.both("Size", "数量")),
            )
            .child(
                div()
                    .w(px(48.))
                    .text_right()
                    .child(self.both("Total", "累计")),
            )
            .child(
                div()
                    .flex_1()
                    .text_right()
                    .child(self.both("Depth", "深度")),
            );

        let mut ask_rows = Vec::with_capacity(depth);
        let mut cumulative = 0.0;
        for level in snapshot.asks.iter().take(depth) {
            cumulative += level.quantity;
            ask_rows.push(book_row(
                level.price,
                level.quantity,
                cumulative,
                max_cumulative,
                ask,
                ask.opacity(0.28),
                fg,
                muted,
                decimals,
                self.state.big_number_style,
            ));
        }
        ask_rows.reverse();

        let mut bid_rows = Vec::with_capacity(depth);
        let mut cumulative = 0.0;
        for level in snapshot.bids.iter().take(depth) {
            cumulative += level.quantity;
            bid_rows.push(book_row(
                level.price,
                level.quantity,
                cumulative,
                max_cumulative,
                bid,
                bid.opacity(0.24),
                fg,
                muted,
                decimals,
                self.state.big_number_style,
            ));
        }

        let spread_row = h_flex()
            .w_full()
            .h(px(18.))
            .items_center()
            .justify_between()
            .border_t_1()
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(muted)
                    .child(self.both("Spread", "价差")),
            )
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(fg)
                    .child(format_price(snapshot.spread, decimals)),
            );

        let book_section = v_flex()
            .w_full()
            .gap(px(0.))
            .child(book_header)
            .child(book_columns)
            .child(v_flex().w_full().children(ask_rows))
            .child(spread_row)
            .child(v_flex().w_full().children(bid_rows));

        let recent_section: Option<AnyElement> = if self.state.market.recent_trades {
            let mut trade_rows = Vec::with_capacity(RECENT_TRADES_VISIBLE);
            for trade in self
                .playback
                .recent_trades
                .iter()
                .take(RECENT_TRADES_VISIBLE)
            {
                let (side_label, side_color) = match trade.side {
                    data::TradeSide::Buy => (self.both("Buy", "买盘"), bid),
                    data::TradeSide::Sell => (self.both("Sell", "卖盘"), ask),
                };
                trade_rows.push(
                    h_flex()
                        .w_full()
                        .h(px(17.))
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .w(px(66.))
                                .text_size(px(10.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(side_color)
                                .child(format_price(
                                    trade.price,
                                    data::price_decimals(trade.price),
                                )),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_right()
                                .text_size(px(10.))
                                .text_color(fg)
                                .child(format_quantity(
                                    trade.quantity,
                                    self.state.big_number_style,
                                )),
                        )
                        .child(
                            div()
                                .w(px(40.))
                                .text_right()
                                .text_size(px(10.))
                                .text_color(side_color)
                                .child(side_label),
                        )
                        .into_any_element(),
                );
            }
            let recent_content = if trade_rows.is_empty() {
                div()
                    .h(px(52.))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .bg(card_bg)
                    .border_1()
                    .border_color(border)
                    .child(div().text_size(px(10.)).text_color(muted).child(
                        self.both("Play ticks to see recent trades", "播放 Tick 查看最近成交"),
                    ))
                    .into_any_element()
            } else {
                v_flex().w_full().children(trade_rows).into_any_element()
            };
            Some(
                v_flex()
                    .w_full()
                    .gap(px(3.))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(muted)
                                    .child(self.both("RECENT TRADES", "最近成交")),
                            )
                            .child(
                                div()
                                    .text_size(px(9.))
                                    .text_color(muted)
                                    .child(self.both("Last 3", "最近 3 笔")),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(6.))
                            .h(px(14.))
                            .text_size(px(9.))
                            .text_color(muted)
                            .child(div().w(px(66.)).child(self.both("Price", "价格")))
                            .child(div().flex_1().text_right().child(self.both("Size", "数量")))
                            .child(
                                div()
                                    .w(px(40.))
                                    .text_right()
                                    .child(self.both("Side", "方向")),
                            ),
                    )
                    .child(recent_content)
                    .into_any_element(),
            )
        } else {
            None
        };

        v_flex()
            .size_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .gap(px(7.))
            .px(px(12.))
            .pt(px(10.))
            .pb(px(8.))
            .bg(panel_bg)
            .border_l_1()
            .border_color(border)
            .child(header)
            .child(last_row)
            .child(stat_cards)
            .child(imbalance)
            .child(book_section)
            .children(recent_section)
            .into_any_element()
    }
}

fn caption(text: impl Into<SharedString>, color: Hsla) -> impl IntoElement {
    let text: SharedString = text.into();
    div()
        .text_size(px(10.))
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .child(text)
}

fn book_row(
    price: f64,
    quantity: f64,
    cumulative: f64,
    max_cumulative: f64,
    price_color: Hsla,
    bar_color: Hsla,
    foreground: Hsla,
    muted: Hsla,
    decimals: usize,
    big_number_style: BigNumberStyle,
) -> AnyElement {
    let bar_width = if max_cumulative > 0.0 {
        (((cumulative / max_cumulative) as f32) * 44.0).clamp(2.0, 44.0)
    } else {
        2.0
    };
    h_flex()
        .w_full()
        .h(px(16.))
        .items_center()
        .child(
            div()
                .w(px(66.))
                .text_size(px(10.))
                .text_color(price_color)
                .child(format_price(price, decimals)),
        )
        .child(
            div()
                .w(px(48.))
                .text_right()
                .text_size(px(9.))
                .text_color(foreground)
                .child(format_quantity(quantity, big_number_style)),
        )
        .child(
            div()
                .w(px(48.))
                .text_right()
                .text_size(px(9.))
                .text_color(muted)
                .child(format_quantity(cumulative, big_number_style)),
        )
        .child(
            div().flex_1().flex().justify_end().child(
                div()
                    .w(px(bar_width))
                    .h(px(7.))
                    .rounded(px(2.))
                    .bg(bar_color),
            ),
        )
        .into_any_element()
}
