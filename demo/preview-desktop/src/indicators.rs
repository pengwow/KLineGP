//! Indicator selection and the explicit pane layout handed to `KLineChartView`.

use klinegp::{
    ChartLayout, IndicatorBinding, IndicatorId, IndicatorKey, Locale, Pane, PaneId, PaneKind, YAxis,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IndicatorChoice {
    Ma,
    Ema,
    Boll,
    Vol,
    Macd,
    Rsi,
    Kdj,
    Wr,
    Channel,
}

impl IndicatorChoice {
    pub(crate) const MAIN: [Self; 4] = [Self::Ma, Self::Ema, Self::Boll, Self::Channel];
    pub(crate) const SUB: [Self; 5] = [Self::Vol, Self::Macd, Self::Rsi, Self::Kdj, Self::Wr];

    pub(crate) fn label(self, locale: Locale) -> &'static str {
        let en = locale == Locale::EnUs;
        match self {
            Self::Ma => {
                if en {
                    "Moving Average (MA 5, 10, 30, 60)"
                } else {
                    "移动平均线 (MA 5, 10, 30, 60)"
                }
            }
            Self::Ema => {
                if en {
                    "Exponential MA (EMA 20)"
                } else {
                    "指数平滑均线 (EMA 20)"
                }
            }
            Self::Boll => {
                if en {
                    "Bollinger Bands (BOLL 20, 2)"
                } else {
                    "布林线 (BOLL 20, 2)"
                }
            }
            Self::Vol => {
                if en {
                    "Volume (VOL)"
                } else {
                    "成交量 (VOL)"
                }
            }
            Self::Macd => "MACD (12, 26, 9)",
            Self::Rsi => {
                if en {
                    "Relative Strength (RSI 6, 12, 24)"
                } else {
                    "相对强弱指标 (RSI 6, 12, 24)"
                }
            }
            Self::Kdj => {
                if en {
                    "Stochastic (KDJ 9, 3, 3)"
                } else {
                    "随机指标 (KDJ 9, 3, 3)"
                }
            }
            Self::Wr => {
                if en {
                    "Williams %R (WR 6, 10, 14)"
                } else {
                    "威廉指标 (WR 6, 10, 14)"
                }
            }
            Self::Channel => {
                if en {
                    "High-Low Channel · Rust custom (20)"
                } else {
                    "最高最低通道 · Rust 自定义 (20)"
                }
            }
        }
    }

    pub(crate) fn checked(self, selection: &IndicatorSelection) -> bool {
        match self {
            Self::Ma => selection.ma,
            Self::Ema => selection.ema,
            Self::Boll => selection.boll,
            Self::Vol => selection.vol,
            Self::Macd => selection.macd,
            Self::Rsi => selection.rsi,
            Self::Kdj => selection.kdj,
            Self::Wr => selection.wr,
            Self::Channel => selection.channel,
        }
    }

    pub(crate) fn set(self, selection: &mut IndicatorSelection, checked: bool) {
        let slot = match self {
            Self::Ma => &mut selection.ma,
            Self::Ema => &mut selection.ema,
            Self::Boll => &mut selection.boll,
            Self::Vol => &mut selection.vol,
            Self::Macd => &mut selection.macd,
            Self::Rsi => &mut selection.rsi,
            Self::Kdj => &mut selection.kdj,
            Self::Wr => &mut selection.wr,
            Self::Channel => &mut selection.channel,
        };
        *slot = checked;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IndicatorSelection {
    pub(crate) ma: bool,
    pub(crate) ema: bool,
    pub(crate) boll: bool,
    pub(crate) vol: bool,
    pub(crate) macd: bool,
    pub(crate) rsi: bool,
    pub(crate) kdj: bool,
    pub(crate) wr: bool,
    /// 编译期 Rust 自定义指标；构建 ChartConfig 后由 View 注册并创建。
    pub(crate) channel: bool,
}

impl Default for IndicatorSelection {
    fn default() -> Self {
        Self {
            ma: true,
            ema: false,
            boll: false,
            vol: true,
            macd: true,
            rsi: true,
            kdj: false,
            wr: false,
            channel: true,
        }
    }
}

fn bind_indicator(
    bindings: &mut Vec<IndicatorBinding>,
    next_id: &mut u32,
    pane: PaneId,
    key: IndicatorKey,
) -> IndicatorId {
    let id = IndicatorId(*next_id);
    *next_id += 1;
    bindings.push(IndicatorBinding {
        id,
        pane,
        key,
        y_axis_id: None,
    });
    id
}

pub(crate) fn build_layout_and_indicators(
    selection: &IndicatorSelection,
) -> (ChartLayout, Vec<IndicatorBinding>) {
    let sub_count = [
        selection.vol,
        selection.macd,
        selection.rsi,
        selection.kdj,
        selection.wr,
    ]
    .into_iter()
    .filter(|selected| *selected)
    .count();
    let (main_ratio, sub_ratio) = match sub_count {
        0 => (1.0, 0.0),
        1 => (0.72, 0.28),
        2 => (0.60, 0.20),
        3 => (0.52, 0.16),
        _ => {
            let ratio = 0.44 / sub_count as f64;
            (0.56, ratio)
        }
    };
    let mut bindings = Vec::new();
    let mut next_id = 0_u32;
    let mut main_indicators = Vec::new();
    if selection.ma {
        for period in [5, 10, 30, 60] {
            main_indicators.push(bind_indicator(
                &mut bindings,
                &mut next_id,
                PaneId(0),
                IndicatorKey::ma(period),
            ));
        }
    }
    if selection.ema {
        main_indicators.push(bind_indicator(
            &mut bindings,
            &mut next_id,
            PaneId(0),
            IndicatorKey::ema(20),
        ));
    }
    if selection.boll {
        main_indicators.push(bind_indicator(
            &mut bindings,
            &mut next_id,
            PaneId(0),
            IndicatorKey::boll(20, 2.0),
        ));
    }
    let mut panes = vec![Pane {
        id: PaneId(0),
        kind: PaneKind::Main,
        height_ratio: main_ratio,
        y_axes: vec![YAxis::right_linear()],
        indicators: main_indicators,
    }];
    let mut push_pane = |kind: PaneKind, key: IndicatorKey, volume: bool| {
        let pane_id = PaneId(panes.len() as u32);
        let id = bind_indicator(&mut bindings, &mut next_id, pane_id, key);
        panes.push(Pane {
            id: pane_id,
            kind: if volume { PaneKind::Volume } else { kind },
            height_ratio: sub_ratio,
            y_axes: vec![YAxis::right_linear()],
            indicators: vec![id],
        });
    };
    if selection.vol {
        push_pane(PaneKind::Volume, IndicatorKey::vol(), true);
    }
    if selection.macd {
        let pane_id = PaneId(panes.len() as u32);
        let id = bind_indicator(
            &mut bindings,
            &mut next_id,
            pane_id,
            IndicatorKey::macd(12, 26, 9),
        );
        panes.push(Pane {
            id: pane_id,
            kind: PaneKind::Indicator(id),
            height_ratio: sub_ratio,
            y_axes: vec![YAxis::right_linear()],
            indicators: vec![id],
        });
    }
    if selection.rsi {
        let pane_id = PaneId(panes.len() as u32);
        let id = bind_indicator(
            &mut bindings,
            &mut next_id,
            pane_id,
            IndicatorKey::rsi(&[6, 12, 24]),
        );
        panes.push(Pane {
            id: pane_id,
            kind: PaneKind::Indicator(id),
            height_ratio: sub_ratio,
            y_axes: vec![YAxis::right_linear()],
            indicators: vec![id],
        });
    }
    if selection.kdj {
        let pane_id = PaneId(panes.len() as u32);
        let id = bind_indicator(
            &mut bindings,
            &mut next_id,
            pane_id,
            IndicatorKey::kdj(9, 3, 3),
        );
        panes.push(Pane {
            id: pane_id,
            kind: PaneKind::Indicator(id),
            height_ratio: sub_ratio,
            y_axes: vec![YAxis::right_linear()],
            indicators: vec![id],
        });
    }
    if selection.wr {
        let pane_id = PaneId(panes.len() as u32);
        let id = bind_indicator(
            &mut bindings,
            &mut next_id,
            pane_id,
            IndicatorKey::wr(&[6, 10, 14]),
        );
        panes.push(Pane {
            id: pane_id,
            kind: PaneKind::Indicator(id),
            height_ratio: sub_ratio,
            y_axes: vec![YAxis::right_linear()],
            indicators: vec![id],
        });
    }
    let mut layout = ChartLayout::single_main();
    layout.panes = panes;
    (layout, bindings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_selection_matches_the_four_pane_layout() {
        let selection = IndicatorSelection::default();
        let (layout, bindings) = build_layout_and_indicators(&selection);
        assert_eq!(layout.panes.len(), 4);
        assert_eq!(layout.panes[0].indicators.len(), 4);
        assert_eq!(bindings.len(), 7);
        assert!(matches!(layout.panes[1].kind, PaneKind::Volume));
        assert!(
            selection.channel,
            "workbench shows the custom channel by default"
        );
    }

    #[test]
    fn main_choices_include_the_custom_channel_and_toggle_its_selection() {
        assert!(IndicatorChoice::MAIN.contains(&IndicatorChoice::Channel));
        let mut selection = IndicatorSelection::default();
        assert!(IndicatorChoice::Channel.checked(&selection));
        IndicatorChoice::Channel.set(&mut selection, false);
        assert!(!IndicatorChoice::Channel.checked(&selection));
        assert!(selection.ma && selection.vol && selection.macd && selection.rsi);
    }

    #[test]
    fn disabling_every_sub_indicator_leaves_only_the_main_pane() {
        let mut selection = IndicatorSelection::default();
        for choice in IndicatorChoice::SUB {
            choice.set(&mut selection, false);
        }
        let (layout, bindings) = build_layout_and_indicators(&selection);
        assert_eq!(layout.panes.len(), 1);
        assert_eq!(bindings.len(), 4);
        assert!((layout.panes[0].height_ratio - 1.0).abs() < f64::EPSILON);
    }
}
