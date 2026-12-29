//! Indicator selection and the explicit pane layout handed to `KLineChartView`.

use klinegp::{
    ChartLayout, CustomIndicatorKey, IndicatorBinding, IndicatorId, IndicatorKey, IndicatorKind,
    Locale, Pane, PaneId, PaneKind, YAxis,
};
use klinegp_preview_data as data;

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
    StepBand,
}

impl IndicatorChoice {
    pub(crate) const MAIN: [Self; 5] = [
        Self::Ma,
        Self::Ema,
        Self::Boll,
        Self::Channel,
        Self::StepBand,
    ];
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
            Self::StepBand => {
                if en {
                    "Step + Band · catalog custom (20)"
                } else {
                    "阶梯 + 带状 · 目录自定义 (20)"
                }
            }
        }
    }

    /// 内置指标种类；`CHANNEL` / `STEPBAND` 是自定义指标，没有内置种类。
    pub(crate) fn builtin_kind(self) -> Option<IndicatorKind> {
        match self {
            Self::Ma => Some(IndicatorKind::Ma),
            Self::Ema => Some(IndicatorKind::Ema),
            Self::Boll => Some(IndicatorKind::Boll),
            Self::Vol => Some(IndicatorKind::Vol),
            Self::Macd => Some(IndicatorKind::Macd),
            Self::Rsi => Some(IndicatorKind::Rsi),
            Self::Kdj => Some(IndicatorKind::Kdj),
            Self::Wr => Some(IndicatorKind::Wr),
            Self::Channel | Self::StepBand => None,
        }
    }

    /// 自定义指标的定义 id；内置指标返回 `None`。用于运行时按 `IndicatorSpec::Custom` 精确匹配实例，
    /// 避免同一主图上有多个自定义指标时只按 `builtin_key().is_none()` 误删其它实例。
    pub(crate) fn custom_definition_id(self) -> Option<&'static str> {
        match self {
            Self::Channel => Some(data::custom_indicator::CHANNEL_DEFINITION_ID),
            Self::StepBand => Some(data::step_band::STEP_BAND_DEFINITION_ID),
            _ => None,
        }
    }

    /// 勾选自定义指标时用于 `create_registered_indicator` 的键。
    pub(crate) fn custom_key(self) -> Option<CustomIndicatorKey> {
        match self {
            Self::Channel => Some(data::custom_indicator::channel_key()),
            Self::StepBand => Some(data::step_band::step_band_key()),
            _ => None,
        }
    }

    /// 勾选该选项时运行时创建的内置指标键；`CHANNEL` 走自定义指标注册表。
    pub(crate) fn builtin_keys(self) -> Vec<IndicatorKey> {
        match self {
            Self::Ma => vec![
                IndicatorKey::ma(5),
                IndicatorKey::ma(10),
                IndicatorKey::ma(30),
                IndicatorKey::ma(60),
            ],
            Self::Ema => vec![IndicatorKey::ema(20)],
            Self::Boll => vec![IndicatorKey::boll(20, 2.0)],
            Self::Vol => vec![IndicatorKey::vol()],
            Self::Macd => vec![IndicatorKey::macd(12, 26, 9)],
            Self::Rsi => vec![IndicatorKey::rsi(&[6, 12, 24])],
            Self::Kdj => vec![IndicatorKey::kdj(9, 3, 3)],
            Self::Wr => vec![IndicatorKey::wr(&[6, 10, 14])],
            Self::Channel | Self::StepBand => Vec::new(),
        }
    }

    /// 按指标种类匹配已有实例，这样图例里改过参数的实例仍归属原选项。
    pub(crate) fn matches_key(self, key: &IndicatorKey) -> bool {
        self.builtin_kind() == Some(key.kind)
    }

    pub(crate) fn is_sub(self) -> bool {
        Self::SUB.contains(&self)
    }

    pub(crate) fn is_custom(self) -> bool {
        matches!(self, Self::Channel | Self::StepBand)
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
            Self::StepBand => selection.step_band,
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
            Self::StepBand => &mut selection.step_band,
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
    /// 编译期 Rust 自定义指标；通过共享目录创建。
    pub(crate) channel: bool,
    /// 0.4 新输出类型演示指标（Step + Band），同样由共享目录提供定义。
    pub(crate) step_band: bool,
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
            step_band: true,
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

/// 副图数量对应的主图 / 副图高度比例；`build_layout_and_indicators` 与运行时
/// 窗格增删共用同一公式。
pub(crate) fn pane_ratios(sub_count: usize) -> (f64, f64) {
    match sub_count {
        0 => (1.0, 0.0),
        1 => (0.72, 0.28),
        2 => (0.60, 0.20),
        3 => (0.52, 0.16),
        _ => {
            let ratio = 0.44 / sub_count as f64;
            (0.56, ratio)
        }
    }
}

pub(crate) fn selected_sub_count(selection: &IndicatorSelection) -> usize {
    IndicatorChoice::SUB
        .into_iter()
        .filter(|choice| choice.checked(selection))
        .count()
}

/// 需要更新高度比例的窗格；跳过当前值已等于目标值的窗格，因为
/// `KLineChartView::set_pane_height_ratio` 对未变化的值返回 false。
pub(crate) fn pane_ratio_updates(panes: &[(PaneId, f64)], sub_count: usize) -> Vec<(PaneId, f64)> {
    let (main_ratio, sub_ratio) = pane_ratios(sub_count);
    panes
        .iter()
        .filter_map(|&(pane, current)| {
            let target = if pane == PaneId(0) {
                main_ratio
            } else {
                sub_ratio
            };
            (current != target).then_some((pane, target))
        })
        .collect()
}

pub(crate) fn build_layout_and_indicators(
    selection: &IndicatorSelection,
) -> (ChartLayout, Vec<IndicatorBinding>) {
    let sub_count = selected_sub_count(selection);
    let (main_ratio, sub_ratio) = pane_ratios(sub_count);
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
        assert!(IndicatorChoice::MAIN.contains(&IndicatorChoice::StepBand));
        let mut selection = IndicatorSelection::default();
        assert!(IndicatorChoice::Channel.checked(&selection));
        assert!(IndicatorChoice::StepBand.checked(&selection));
        IndicatorChoice::Channel.set(&mut selection, false);
        assert!(!IndicatorChoice::Channel.checked(&selection));
        assert!(
            selection.step_band,
            "toggling CHANNEL keeps STEPBAND selected"
        );
        IndicatorChoice::StepBand.set(&mut selection, false);
        assert!(!IndicatorChoice::StepBand.checked(&selection));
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

    #[test]
    fn pane_ratios_matches_the_layout_formula() {
        assert_eq!(pane_ratios(0), (1.0, 0.0));
        assert_eq!(pane_ratios(1), (0.72, 0.28));
        assert_eq!(pane_ratios(2), (0.60, 0.20));
        assert_eq!(pane_ratios(3), (0.52, 0.16));
        assert_eq!(pane_ratios(4), (0.56, 0.11));
        assert_eq!(pane_ratios(5), (0.56, 0.088));

        for (selection, sub_count) in [
            (IndicatorSelection::default(), 3),
            (
                IndicatorSelection {
                    ma: true,
                    vol: true,
                    macd: false,
                    rsi: false,
                    ..IndicatorSelection::default()
                },
                1,
            ),
        ] {
            let (layout, _) = build_layout_and_indicators(&selection);
            let (main_ratio, sub_ratio) = pane_ratios(sub_count);
            assert_eq!(layout.panes[0].height_ratio, main_ratio);
            for pane in &layout.panes[1..] {
                assert_eq!(pane.height_ratio, sub_ratio);
            }
        }
    }

    #[test]
    fn fifth_sub_pane_skips_panes_already_at_the_target_ratio() {
        // 4 → 5 个副图时主图目标仍为 0.56；只有比例发生变化的窗格会进入更新列表。
        let (main4, sub4) = pane_ratios(4);
        let (main5, sub5) = pane_ratios(5);
        assert_eq!(main4, main5);
        let mut panes = vec![
            (PaneId(0), main4),
            (PaneId(1), sub4),
            (PaneId(2), sub4),
            (PaneId(3), sub4),
            (PaneId(4), sub4),
        ];
        // 新增的第 5 个副图窗格默认高度比例 0.16。
        panes.push((PaneId(5), 0.16));
        let updates = pane_ratio_updates(&panes, 5);
        assert!(
            updates.iter().all(|(pane, _)| *pane != PaneId(0)),
            "main pane is already at target: {updates:?}"
        );
        assert_eq!(
            updates.len(),
            5,
            "four old sub panes plus the new one: {updates:?}"
        );
        for (pane, target) in updates {
            let entry = panes.iter_mut().find(|(id, _)| *id == pane).unwrap();
            entry.1 = target;
        }
        for (pane, ratio) in &panes {
            let target = if *pane == PaneId(0) { main5 } else { sub5 };
            assert_eq!(*ratio, target);
        }
    }

    #[test]
    fn indicator_key_mapping_matches_the_layout() {
        assert_eq!(IndicatorChoice::MAIN.len(), 5);
        assert_eq!(IndicatorChoice::SUB.len(), 5);
        assert!(IndicatorChoice::Channel.is_custom());
        assert!(IndicatorChoice::Channel.builtin_kind().is_none());
        assert!(IndicatorChoice::Channel.builtin_keys().is_empty());
        assert!(IndicatorChoice::StepBand.is_custom());
        assert!(IndicatorChoice::StepBand.builtin_kind().is_none());
        assert!(IndicatorChoice::StepBand.builtin_keys().is_empty());
        assert_eq!(
            IndicatorChoice::Channel.custom_definition_id(),
            Some(data::custom_indicator::CHANNEL_DEFINITION_ID)
        );
        assert_eq!(
            IndicatorChoice::StepBand.custom_definition_id(),
            Some(data::step_band::STEP_BAND_DEFINITION_ID)
        );
        assert!(IndicatorChoice::Ma.custom_definition_id().is_none());
        assert_eq!(
            IndicatorChoice::StepBand.custom_key(),
            Some(data::step_band::step_band_key())
        );

        for choice in IndicatorChoice::MAIN {
            assert!(!choice.is_sub());
        }
        for choice in IndicatorChoice::SUB {
            assert!(choice.is_sub());
            assert!(!choice.is_custom());
            assert_eq!(choice.builtin_keys().len(), 1);
            let key = &choice.builtin_keys()[0];
            assert!(choice.matches_key(key));
            assert_eq!(choice.builtin_kind(), Some(key.kind));
        }

        let ma_keys = IndicatorChoice::Ma.builtin_keys();
        assert_eq!(ma_keys.len(), 4);
        assert_eq!(
            ma_keys,
            vec![
                IndicatorKey::ma(5),
                IndicatorKey::ma(10),
                IndicatorKey::ma(30),
                IndicatorKey::ma(60),
            ]
        );
        assert!(IndicatorChoice::Ma.matches_key(&IndicatorKey::ma(7)));
        assert!(!IndicatorChoice::Ma.matches_key(&IndicatorKey::ema(20)));
        assert!(IndicatorChoice::Ema.matches_key(&IndicatorKey::ema(20)));
        assert!(IndicatorChoice::Boll.matches_key(&IndicatorKey::boll(20, 2.0)));
    }
}
