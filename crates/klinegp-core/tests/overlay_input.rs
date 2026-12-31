//! P6 overlay 状态与输入交互验收测试（计划 §3、§5）。

use klinegp_core::data::{Bar, Period, Series};
use klinegp_core::geometry::{Point, Rect};
use klinegp_core::input::{
    Action, ChartState, CrosshairState, InputEvent, InputOutcome, Interaction, InteractionMachine,
    Key, Modifiers, MouseButton, OverlayInteractionContext, PaneInteractionContext,
};
use klinegp_core::layout::{
    ChartLayout, Pane, PaneId, PaneKind, SolvedLayout, YAxis, YAxisId, YAxisSide, solve_layout,
};
use klinegp_core::overlay::{
    DataPoint, Overlay, OverlayColor, OverlayId, OverlayKind, OverlayLineStyle, OverlayStyle,
    SnapOptions, hit_test_overlay, overlay_screen_points, snap_point,
};
use klinegp_core::scale::{
    PriceScale, PriceScaleMode, Viewport, autoscale_price, index_to_x, price_to_y, x_to_index,
    y_to_price,
};

const COUNT: usize = 20;
const START_TS: i64 = 1_700_000_000_000;

fn bars() -> Vec<Bar> {
    (0..COUNT)
        .map(|i| {
            let base = 100.0 + i as f64 * 0.5;
            // 非均匀时间戳：每四根的间隔不同，用来验证连续时间映射。
            let ts = START_TS + i as i64 * 60_000 + (i as i64 % 4) * 7_000;
            Bar {
                ts,
                open: base,
                high: base + 2.0,
                low: base - 1.5,
                close: base + 0.8,
                volume: 100.0 + i as f64,
            }
        })
        .collect()
}

fn test_series() -> Series {
    Series::from_closed("P6", Period::Min1, bars()).expect("valid series")
}

fn one_pane_layout() -> ChartLayout {
    ChartLayout {
        panes: vec![Pane {
            id: PaneId(0),
            kind: PaneKind::Main,
            height_ratio: 1.0,
            y_axes: vec![YAxis {
                reverse: false,
                range: klinegp_core::AxisRange::Auto,
                id: YAxisId::PRIMARY,
                side: YAxisSide::Right,
                inside: false,
                mode: PriceScaleMode::Linear,
            }],
            indicators: vec![],
        }],
        x_axis_height: 24.0,
        y_axis_width: 60.0,
        gap: 0.0,
    }
}

fn price_scale_for(series: &Series) -> PriceScale {
    let template = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 0.0,
        max: 1.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let auto = autoscale_price(series, 0..series.len(), &template, &[]);
    assert_eq!(auto.scale.validate(), Ok(()));
    auto.scale
}

struct Fx {
    series: Series,
    solved: SolvedLayout,
    scale: PriceScale,
    state: ChartState,
}

impl Fx {
    fn new() -> Self {
        let series = test_series();
        let solved = solve_layout(&one_pane_layout(), Rect::new(0.0, 0.0, 500.0, 324.0));
        let scale = price_scale_for(&series);
        let plot = solved.panes[0].plot;
        let viewport = Viewport {
            right: (COUNT - 1) as f64,
            bar_width: plot.width / COUNT as f64,
            right_padding_ratio: 0.0,
        };
        let state = ChartState::new(viewport, false);
        Self {
            series,
            solved,
            scale,
            state,
        }
    }

    fn plot(&self) -> Rect {
        self.solved.panes[0].plot
    }

    fn mid_price(&self) -> f64 {
        (self.scale.min + self.scale.max) / 2.0
    }

    fn point(&self, index: f64, price: f64) -> DataPoint {
        DataPoint {
            time_ms: self
                .series
                .float_index_to_time(index)
                .expect("index maps to time"),
            price,
        }
    }

    fn screen(&self, point: DataPoint) -> Point {
        let index = self
            .series
            .time_to_float_index(point.time_ms)
            .expect("time maps to index");
        Point {
            x: index_to_x(&self.state.viewport(), index, self.plot()),
            y: price_to_y(&self.scale, point.price, self.plot()),
        }
    }

    fn snap(&self, pos: Point, kind: OverlayKind) -> DataPoint {
        snap_point(
            &self.series,
            &self.state.viewport(),
            self.plot(),
            &self.scale,
            pos,
            &SnapOptions::for_kind(kind),
        )
        .expect("snap point")
    }

    /// 通过公开 Action 加入对象（BeginOverlay + 剩余锚点 Update）；加入后该对象被选中。
    fn add(&mut self, kind: OverlayKind, anchors: &[DataPoint]) -> OverlayId {
        if kind.is_freehand() {
            assert!(!anchors.is_empty());
            assert!(anchors.len() <= klinegp_core::OVERLAY_BRUSH_MAX_ANCHORS);
        } else {
            assert_eq!(anchors.len(), kind.anchor_count());
        }
        let id = self.state.next_overlay_id().expect("free id");
        assert!(self.state.apply(Action::BeginOverlay {
            id,
            kind,
            anchor: anchors[0],
        }));
        for (index, anchor) in anchors.iter().enumerate().skip(1) {
            if kind.is_freehand() {
                assert!(
                    self.state
                        .apply(Action::AppendOverlayAnchor { id, point: *anchor })
                );
            } else {
                assert!(self.state.apply(Action::UpdateOverlayAnchor {
                    id,
                    index: index as u16,
                    point: *anchor,
                }));
            }
        }
        id
    }

    fn send(&mut self, machine: &mut InteractionMachine, event: InputEvent) -> InputOutcome {
        let ctx = PaneInteractionContext {
            solved: &self.solved,
            series_len: self.series.len(),
        };
        let octx = OverlayInteractionContext {
            series: &self.series,
            price_scale: &self.scale,
        };
        let out = machine.handle_layout_with_overlays(&self.state, &ctx, Some(&octx), event);
        self.state.apply_actions(out.actions.iter().copied());
        out
    }
}

fn mouse_down(pos: Point, button: MouseButton) -> InputEvent {
    InputEvent::MouseDown {
        pos,
        button,
        modifiers: Default::default(),
    }
}

fn mouse_move(pos: Point, pressed: Option<MouseButton>) -> InputEvent {
    InputEvent::MouseMove { pos, pressed }
}

fn mouse_up(pos: Point, button: MouseButton) -> InputEvent {
    InputEvent::MouseUp { pos, button }
}

fn wheel(pos: Point, delta_y: f64) -> InputEvent {
    InputEvent::Wheel {
        pos,
        delta_x: 0.0,
        delta_y,
    }
}

fn key(key: Key) -> InputEvent {
    InputEvent::Key {
        key,
        modifiers: Modifiers::default(),
    }
}

fn begin_action(out: &InputOutcome) -> Option<(OverlayId, OverlayKind, DataPoint)> {
    out.actions.iter().find_map(|action| match *action {
        Action::BeginOverlay { id, kind, anchor } => Some((id, kind, anchor)),
        _ => None,
    })
}

fn anchor_update(out: &InputOutcome, index: u16) -> Option<DataPoint> {
    out.actions.iter().find_map(|action| match *action {
        Action::UpdateOverlayAnchor {
            index: got, point, ..
        } if got == index => Some(point),
        _ => None,
    })
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    let tolerance = expected.abs().max(1.0) * 1e-9;
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: actual={actual}, expected={expected}"
    );
}

fn assert_point_close(actual: DataPoint, expected: DataPoint, what: &str) {
    assert_close(actual.time_ms, expected.time_ms, &format!("{what}.time_ms"));
    assert_close(actual.price, expected.price, &format!("{what}.price"));
}

// ---------------------------------------------------------------------------
// ChartState / Action
// ---------------------------------------------------------------------------

#[test]
fn action_remains_copy() {
    fn assert_copy<T: Copy>() {}
    assert_copy::<Action>();
}

#[test]
fn state_tool_selection_and_begin_overlay_semantics() {
    let mut state = ChartState::new(Viewport::default(), false);
    let rev0 = state.revision();
    assert_eq!(state.next_overlay_id(), Some(OverlayId(1)));
    assert!(state.overlays().is_empty());
    assert_eq!(state.selected_overlay(), None);
    assert_eq!(state.active_overlay_tool(), None);

    assert!(state.apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine))));
    assert_eq!(state.active_overlay_tool(), Some(OverlayKind::TrendLine));
    assert_eq!(state.revision(), rev0 + 1);
    // 同工具重复设置不 bump；Nothing changed。
    assert!(!state.apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine))));
    assert_eq!(state.revision(), rev0 + 1);

    let anchor = DataPoint {
        time_ms: 1_000.0,
        price: 2.0,
    };
    assert!(state.apply(Action::BeginOverlay {
        id: OverlayId(1),
        kind: OverlayKind::TrendLine,
        anchor,
    }));
    let overlay = state.overlay(OverlayId(1)).expect("overlay exists");
    assert_eq!(overlay.kind, OverlayKind::TrendLine);
    assert_eq!(overlay.anchors.len(), 2);
    assert_eq!(overlay.anchors[0], anchor);
    assert_eq!(overlay.anchors[1], anchor);
    assert_eq!(overlay.style, OverlayStyle::default());
    assert!(!overlay.locked);
    assert!(overlay.visible);
    assert_eq!(state.selected_overlay(), Some(OverlayId(1)));
    assert_eq!(state.active_overlay_tool(), None);
    assert_eq!(state.next_overlay_id(), Some(OverlayId(2)));

    // 重复 id 拒绝，不改状态也不 bump。
    let rev = state.revision();
    assert!(!state.apply(Action::BeginOverlay {
        id: OverlayId(1),
        kind: OverlayKind::Rect,
        anchor,
    }));
    assert_eq!(state.revision(), rev);
    assert_eq!(state.overlays().len(), 1);

    // 非有限锚点被 Overlay::new 校验拒绝。
    let rev = state.revision();
    assert!(!state.apply(Action::BeginOverlay {
        id: OverlayId(2),
        kind: OverlayKind::TrendLine,
        anchor: DataPoint {
            time_ms: f64::NAN,
            price: 1.0,
        },
    }));
    assert_eq!(state.revision(), rev);
    assert_eq!(state.overlays().len(), 1);

    // 激活工具清空选择；SetOverlayTool(None) 保留选择。
    assert!(state.apply(Action::SetOverlayTool(Some(OverlayKind::Rect))));
    assert_eq!(state.selected_overlay(), None);
    assert!(state.apply(Action::SelectOverlay(Some(OverlayId(1)))));
    assert!(state.apply(Action::SetOverlayTool(None)));
    assert_eq!(state.selected_overlay(), Some(OverlayId(1)));
    assert_eq!(state.active_overlay_tool(), None);

    // 单锚点工具：BeginOverlay 立即完成，只生成一个锚点。
    assert!(state.apply(Action::BeginOverlay {
        id: OverlayId(2),
        kind: OverlayKind::HorizontalLine,
        anchor,
    }));
    let single = state.overlay(OverlayId(2)).expect("single anchor overlay");
    assert_eq!(single.anchors.len(), 1);
    assert_eq!(single.anchors[0], anchor);
    assert_eq!(state.selected_overlay(), Some(OverlayId(2)));
}

#[test]
fn state_update_anchor_respects_lock_and_validation() {
    let mut state = ChartState::new(Viewport::default(), false);
    let a0 = DataPoint {
        time_ms: 10.0,
        price: 20.0,
    };
    let a1 = DataPoint {
        time_ms: 30.0,
        price: 40.0,
    };
    assert!(state.apply(Action::BeginOverlay {
        id: OverlayId(1),
        kind: OverlayKind::TrendLine,
        anchor: a0,
    }));
    let b0 = DataPoint {
        time_ms: 11.0,
        price: 21.0,
    };
    let rev = state.revision();
    assert!(state.apply(Action::UpdateOverlayAnchor {
        id: OverlayId(1),
        index: 0,
        point: b0,
    }));
    assert_eq!(state.revision(), rev + 1);
    assert_eq!(state.overlay(OverlayId(1)).expect("o").anchors[0], b0);

    // 同值不 bump、越界下标拒绝、NaN 拒绝且状态不变。
    let rev = state.revision();
    assert!(!state.apply(Action::UpdateOverlayAnchor {
        id: OverlayId(1),
        index: 0,
        point: b0,
    }));
    assert!(!state.apply(Action::UpdateOverlayAnchor {
        id: OverlayId(1),
        index: 2,
        point: a1,
    }));
    assert!(!state.apply(Action::UpdateOverlayAnchor {
        id: OverlayId(1),
        index: 1,
        point: DataPoint {
            time_ms: f64::INFINITY,
            price: 3.0,
        },
    }));
    assert!(!state.apply(Action::UpdateOverlayAnchor {
        id: OverlayId(9),
        index: 0,
        point: a1,
    }));
    assert_eq!(state.revision(), rev);
    assert_eq!(state.overlay(OverlayId(1)).expect("o").anchors[1], a0);

    // 锁定后不可改锚点/样式/删除；解锁后恢复。
    assert!(state.apply(Action::SetOverlayLocked {
        id: OverlayId(1),
        locked: true,
    }));
    assert_eq!(state.selected_overlay(), Some(OverlayId(1)));
    assert!(!state.apply(Action::SetOverlayLocked {
        id: OverlayId(1),
        locked: true,
    }));
    let rev = state.revision();
    assert!(!state.apply(Action::UpdateOverlayAnchor {
        id: OverlayId(1),
        index: 1,
        point: a1,
    }));
    assert!(!state.apply(Action::SetOverlayStyle {
        id: OverlayId(1),
        style: OverlayStyle::default(),
    }));
    assert!(!state.apply(Action::DeleteOverlay(OverlayId(1))));
    assert_eq!(state.revision(), rev);
    assert_eq!(state.overlays().len(), 1);

    assert!(state.apply(Action::SetOverlayLocked {
        id: OverlayId(1),
        locked: false,
    }));
    assert!(state.apply(Action::UpdateOverlayAnchor {
        id: OverlayId(1),
        index: 1,
        point: a1,
    }));
    assert_eq!(state.overlay(OverlayId(1)).expect("o").anchors[1], a1);
}

#[test]
fn state_visibility_selection_and_delete() {
    let mut state = ChartState::new(Viewport::default(), false);
    let anchor = DataPoint {
        time_ms: 1.0,
        price: 5.0,
    };
    assert!(state.apply(Action::BeginOverlay {
        id: OverlayId(1),
        kind: OverlayKind::Rect,
        anchor,
    }));
    assert!(state.apply(Action::BeginOverlay {
        id: OverlayId(2),
        kind: OverlayKind::Rect,
        anchor,
    }));
    assert_eq!(state.selected_overlay(), Some(OverlayId(2)));

    assert!(state.apply(Action::SetOverlayVisible {
        id: OverlayId(2),
        visible: false,
    }));
    assert_eq!(state.selected_overlay(), None);
    assert!(!state.overlay(OverlayId(2)).expect("o").visible);
    // 隐藏对象不能被选择（视为取消选择）；不存在的 id 也一样。
    assert!(!state.apply(Action::SelectOverlay(Some(OverlayId(2)))));
    assert!(!state.apply(Action::SelectOverlay(Some(OverlayId(99)))));
    assert_eq!(state.selected_overlay(), None);
    assert!(!state.apply(Action::SetOverlayVisible {
        id: OverlayId(2),
        visible: false,
    }));

    assert!(state.apply(Action::SetOverlayVisible {
        id: OverlayId(2),
        visible: true,
    }));
    assert!(state.apply(Action::SelectOverlay(Some(OverlayId(2)))));
    assert_eq!(state.selected_overlay(), Some(OverlayId(2)));
    assert!(!state.apply(Action::SelectOverlay(Some(OverlayId(2)))));

    // 删除未选中对象不动选择；删除选中对象清空选择。
    assert!(state.apply(Action::DeleteOverlay(OverlayId(1))));
    assert_eq!(state.selected_overlay(), Some(OverlayId(2)));
    assert_eq!(state.overlays().len(), 1);
    assert!(state.apply(Action::SetOverlayLocked {
        id: OverlayId(2),
        locked: true,
    }));
    assert!(!state.apply(Action::DeleteOverlay(OverlayId(2))));
    assert_eq!(state.overlays().len(), 1);
    assert!(!state.apply(Action::DeleteOverlay(OverlayId(77))));
    assert!(state.apply(Action::SetOverlayLocked {
        id: OverlayId(2),
        locked: false,
    }));
    assert!(state.apply(Action::DeleteOverlay(OverlayId(2))));
    assert_eq!(state.selected_overlay(), None);
    assert!(state.overlays().is_empty());
}

#[test]
fn state_style_validation_and_apply() {
    let mut state = ChartState::new(Viewport::default(), false);
    let anchor = DataPoint {
        time_ms: 1.0,
        price: 5.0,
    };
    assert!(state.apply(Action::BeginOverlay {
        id: OverlayId(1),
        kind: OverlayKind::TrendLine,
        anchor,
    }));
    let rev = state.revision();
    let bad_color = OverlayStyle {
        color: OverlayColor::Palette(8),
        ..OverlayStyle::default()
    };
    let bad_width = OverlayStyle {
        line_width: 0.1,
        ..OverlayStyle::default()
    };
    let nan_width = OverlayStyle {
        line_width: f64::NAN,
        ..OverlayStyle::default()
    };
    assert!(!state.apply(Action::SetOverlayStyle {
        id: OverlayId(1),
        style: bad_color,
    }));
    assert!(!state.apply(Action::SetOverlayStyle {
        id: OverlayId(1),
        style: bad_width,
    }));
    assert!(!state.apply(Action::SetOverlayStyle {
        id: OverlayId(1),
        style: nan_width,
    }));
    assert!(!state.apply(Action::SetOverlayStyle {
        id: OverlayId(1),
        style: OverlayStyle::default(),
    }));
    assert_eq!(state.revision(), rev);

    let style = OverlayStyle {
        color: OverlayColor::Palette(3),
        line_width: 2.5,
        line_style: OverlayLineStyle::Dashed,
        fill: false,
        show_labels: false,
    };
    assert!(state.apply(Action::SetOverlayStyle {
        id: OverlayId(1),
        style,
    }));
    assert_eq!(state.revision(), rev + 1);
    assert_eq!(state.overlay(OverlayId(1)).expect("o").style, style);
    assert!(!state.apply(Action::SetOverlayStyle {
        id: OverlayId(1),
        style,
    }));

    assert!(state.apply(Action::SetOverlayLocked {
        id: OverlayId(1),
        locked: true,
    }));
    let rev = state.revision();
    assert!(!state.apply(Action::SetOverlayStyle {
        id: OverlayId(1),
        style: OverlayStyle::default(),
    }));
    assert_eq!(state.revision(), rev);
}

#[test]
fn state_next_overlay_id_gaps_and_overflow() {
    let mut state = ChartState::new(Viewport::default(), false);
    let anchor = DataPoint {
        time_ms: 1.0,
        price: 5.0,
    };
    let make = |id: u32| {
        Overlay::new(OverlayId(id), OverlayKind::TrendLine, [anchor, anchor])
            .expect("valid overlay")
    };
    assert!(
        state
            .replace_overlays(vec![make(7), make(3), make(5)])
            .is_ok()
    );
    assert_eq!(state.next_overlay_id(), Some(OverlayId(8)));

    assert!(state.replace_overlays(vec![make(u32::MAX)]).is_ok());
    assert_eq!(state.next_overlay_id(), None);

    assert!(state.replace_overlays(vec![make(0)]).is_ok());
    assert_eq!(state.next_overlay_id(), Some(OverlayId(1)));
}

#[test]
fn state_replace_overlays_is_atomic_and_bumps_revision_once() {
    let mut state = ChartState::new(Viewport::default(), false);
    let anchor = DataPoint {
        time_ms: 10.0,
        price: 20.0,
    };
    let overlay = |id: u32, price: f64| {
        Overlay::new(
            OverlayId(id),
            OverlayKind::TrendLine,
            [
                anchor,
                DataPoint {
                    time_ms: 30.0,
                    price,
                },
            ],
        )
        .expect("valid overlay")
    };
    assert!(state.apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine))));
    let before = state.clone();
    let rev = state.revision();

    let duplicate = vec![overlay(1, 21.0), overlay(1, 22.0)];
    assert_eq!(
        state.replace_overlays(duplicate),
        Err(klinegp_core::overlay::OverlayError::DuplicateId {
            index: 1,
            id: OverlayId(1),
        })
    );
    assert_eq!(state, before);

    let mut wrong_count = overlay(2, 21.0);
    wrong_count.anchors.pop();
    assert!(state.replace_overlays(vec![wrong_count]).is_err());
    assert_eq!(state, before);

    let mut non_finite = overlay(2, 21.0);
    non_finite.anchors[0].price = f64::NAN;
    assert!(state.replace_overlays(vec![non_finite]).is_err());
    assert_eq!(state, before);

    let mut bad_style = overlay(2, 21.0);
    bad_style.style.line_width = 99.0;
    assert!(state.replace_overlays(vec![bad_style]).is_err());
    assert_eq!(state, before);
    assert_eq!(state.revision(), rev);

    let valid = vec![overlay(5, 21.0), overlay(2, 22.0)];
    assert!(state.replace_overlays(valid.clone()).is_ok());
    assert_eq!(state.revision(), rev + 1);
    assert_eq!(state.overlays(), valid.as_slice());
    assert_eq!(state.selected_overlay(), None);
    assert_eq!(state.active_overlay_tool(), None);

    // 成功且相同的替换不 bump。
    assert!(state.replace_overlays(valid.clone()).is_ok());
    assert_eq!(state.revision(), rev + 1);

    // 选择被清空也是状态变化，必须 bump revision（缓存 key 一致）。
    assert!(state.apply(Action::SelectOverlay(Some(OverlayId(5)))));
    let selected_rev = state.revision();
    assert!(state.replace_overlays(valid).is_ok());
    assert_eq!(state.selected_overlay(), None);
    assert_eq!(state.revision(), selected_rev + 1);
}

// ---------------------------------------------------------------------------
// 交互：两段式绘制 / 取消
// ---------------------------------------------------------------------------

#[test]
fn click_click_trend_line_creates_with_second_anchor_on_hover() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine)))
    );
    let p1 = fx.screen(fx.point(4.0, fx.mid_price()));
    let p2 = fx.screen(fx.point(12.0, fx.mid_price() + 1.0));

    let down = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
    assert!(down.consumed);
    assert_eq!(
        down.actions.len(),
        1,
        "only BeginOverlay expected: {:?}",
        down.actions
    );
    let (id, kind, a0) = begin_action(&down).expect("BeginOverlay");
    assert_eq!((id, kind), (OverlayId(1), OverlayKind::TrendLine));
    assert_eq!(a0, fx.snap(p1, OverlayKind::TrendLine));
    assert_eq!(fx.state.active_overlay_tool(), None);
    assert_eq!(fx.state.selected_overlay(), Some(id));
    let overlay = fx.state.overlay(id).expect("draft");
    assert_eq!(overlay.anchors.len(), 2);
    assert_eq!(overlay.anchors[0], a0);
    assert_eq!(overlay.anchors[1], a0);
    assert_eq!(
        machine.interaction(),
        Interaction::DrawingOverlay { id, step: 1 }
    );
    assert!(machine.has_active_pointer_session());
    assert!(!machine.has_pending_pan());

    // 第一次点击松手（无位移）不完成草稿，等待第二段。
    let up = fx.send(&mut machine, mouse_up(p1, MouseButton::Left));
    assert!(up.consumed);
    assert!(up.actions.is_empty());
    assert_eq!(
        machine.interaction(),
        Interaction::DrawingOverlay { id, step: 1 }
    );

    // hover 预览：第二锚点随指针吸附更新。
    let hover = fx.send(&mut machine, mouse_move(p2, None));
    assert!(hover.consumed);
    assert_eq!(
        anchor_update(&hover, 1),
        Some(fx.snap(p2, OverlayKind::TrendLine))
    );
    assert_eq!(
        fx.state.overlay(id).expect("draft").anchors[1],
        fx.snap(p2, OverlayKind::TrendLine)
    );

    // 第二次点击完成。
    let second = fx.send(&mut machine, mouse_down(p2, MouseButton::Left));
    assert!(second.consumed);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());
    assert_eq!(fx.state.selected_overlay(), Some(id));
    let overlay = fx.state.overlay(id).expect("completed");
    assert_eq!(overlay.anchors.len(), 2);
    assert_eq!(overlay.anchors[1], fx.snap(p2, OverlayKind::TrendLine));

    let up2 = fx.send(&mut machine, mouse_up(p2, MouseButton::Left));
    assert!(!up2.consumed);
    assert!(up2.actions.is_empty());
}

#[test]
fn press_drag_release_completes_two_anchor_drawing() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::Ray)))
    );
    let p1 = fx.screen(fx.point(3.0, fx.mid_price()));
    let p2 = fx.screen(fx.point(13.0, fx.mid_price() - 1.0));

    let down = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
    let (id, kind, _) = begin_action(&down).expect("BeginOverlay");
    assert_eq!(kind, OverlayKind::Ray);
    assert_eq!(
        machine.interaction(),
        Interaction::DrawingOverlay { id, step: 1 }
    );

    let mv = fx.send(&mut machine, mouse_move(p2, Some(MouseButton::Left)));
    assert!(mv.consumed);
    assert_eq!(anchor_update(&mv, 1), Some(fx.snap(p2, OverlayKind::Ray)));
    assert_eq!(
        machine.interaction(),
        Interaction::DrawingOverlay { id, step: 1 }
    );
    assert_eq!(
        fx.state.overlay(id).expect("draft").anchors[1],
        fx.snap(p2, OverlayKind::Ray)
    );

    let up = fx.send(&mut machine, mouse_up(p2, MouseButton::Left));
    assert!(up.consumed);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());
    assert_eq!(fx.state.active_overlay_tool(), None);
    assert_eq!(fx.state.overlays().len(), 1);
    assert_eq!(
        fx.state.overlay(id).expect("done").anchors[1],
        fx.snap(p2, OverlayKind::Ray)
    );
}

#[test]
fn single_anchor_tools_complete_on_first_click() {
    for kind in [OverlayKind::HorizontalLine, OverlayKind::VerticalLine] {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        assert!(fx.state.apply(Action::SetOverlayTool(Some(kind))));
        let pos = fx.screen(fx.point(6.0, fx.mid_price()));
        let out = fx.send(&mut machine, mouse_down(pos, MouseButton::Left));
        assert!(out.consumed);
        let (id, got_kind, anchor) = begin_action(&out).expect("BeginOverlay");
        assert_eq!(got_kind, kind);
        assert_eq!(anchor, fx.snap(pos, kind));
        assert_eq!(fx.state.overlays().len(), 1);
        assert_eq!(fx.state.overlay(id).expect("overlay").anchors.len(), 1);
        assert_eq!(fx.state.active_overlay_tool(), None);
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert!(!machine.has_active_pointer_session());

        let up = fx.send(&mut machine, mouse_up(pos, MouseButton::Left));
        assert!(!up.consumed);
        assert!(up.actions.is_empty());
        assert_eq!(fx.state.overlays().len(), 1);
        assert_eq!(fx.state.overlay(id).expect("overlay").anchors[0], anchor);
    }
}

#[test]
fn escape_and_right_click_cancel_draft() {
    // ESC 取消草稿并删除。
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine)))
    );
    let p1 = fx.screen(fx.point(4.0, fx.mid_price()));
    let p2 = fx.screen(fx.point(11.0, fx.mid_price()));
    let down = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
    let (id, _, _) = begin_action(&down).expect("BeginOverlay");
    let _ = fx.send(&mut machine, mouse_up(p1, MouseButton::Left));
    let _ = fx.send(&mut machine, mouse_move(p2, None));

    let esc = fx.send(&mut machine, key(Key::Escape));
    assert!(esc.consumed);
    assert!(
        esc.actions
            .iter()
            .any(|a| matches!(a, Action::DeleteOverlay(del) if *del == id))
    );
    assert!(fx.state.overlays().is_empty());
    assert_eq!(fx.state.selected_overlay(), None);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());

    // 右键取消草稿。
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine)))
    );
    let p1 = fx.screen(fx.point(4.0, fx.mid_price()));
    let down = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
    let (id, _, _) = begin_action(&down).expect("BeginOverlay");
    let right = fx.send(&mut machine, mouse_down(p2, MouseButton::Right));
    assert!(right.consumed);
    assert!(
        right
            .actions
            .iter()
            .any(|a| matches!(a, Action::DeleteOverlay(del) if *del == id))
    );
    assert!(fx.state.overlays().is_empty());
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());
}

#[test]
fn leave_and_focus_lost_cancel_draft_and_clear_crosshair() {
    for event in [InputEvent::Leave, InputEvent::FocusLost] {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        assert!(
            fx.state
                .apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine)))
        );
        let p1 = fx.screen(fx.point(4.0, fx.mid_price()));
        let down = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
        let (id, _, _) = begin_action(&down).expect("BeginOverlay");
        assert!(fx.state.apply(Action::SetCrosshair(Some(CrosshairState {
            index: 2,
            y: 12.0,
        }))));

        let out = fx.send(&mut machine, event);
        assert!(out.consumed);
        assert!(
            out.actions
                .iter()
                .any(|a| matches!(a, Action::DeleteOverlay(del) if *del == id))
        );
        assert!(
            out.actions
                .iter()
                .any(|a| matches!(a, Action::SetCrosshair(None)))
        );
        assert!(fx.state.overlays().is_empty());
        assert_eq!(fx.state.crosshair(), None);
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert!(!machine.has_active_pointer_session());
    }
}

#[test]
fn escape_during_drag_restores_original_anchors() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let a0 = fx.point(4.0, fx.scale.min + (fx.scale.max - fx.scale.min) * 0.3);
    let a1 = fx.point(14.0, fx.scale.min + (fx.scale.max - fx.scale.min) * 0.7);
    let id = fx.add(OverlayKind::TrendLine, &[a0, a1]);
    assert_eq!(fx.state.selected_overlay(), Some(id));

    let down_pos = fx.screen(a0);
    let down = fx.send(&mut machine, mouse_down(down_pos, MouseButton::Left));
    assert!(down.consumed);
    assert_eq!(
        machine.interaction(),
        Interaction::DraggingOverlay {
            id,
            anchor: Some(0)
        }
    );
    let dest = Point {
        x: down_pos.x + 42.0,
        y: down_pos.y + 25.0,
    };
    let mv = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
    assert!(mv.consumed);
    assert!(anchor_update(&mv, 0).is_some());
    assert_ne!(fx.state.overlay(id).expect("o").anchors[0], a0);

    let esc = fx.send(&mut machine, key(Key::Escape));
    assert!(esc.consumed);
    assert_eq!(
        anchor_update(&esc, 0),
        Some(a0),
        "ESC restores the dragged anchor"
    );
    let overlay = fx.state.overlay(id).expect("restored");
    assert_eq!(overlay.anchors[0], a0);
    assert_eq!(overlay.anchors[1], a1);
    assert_eq!(fx.state.selected_overlay(), Some(id));
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());
}

#[test]
fn right_click_during_drag_restores_original_anchors() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let a0 = fx.point(4.0, fx.scale.min + (fx.scale.max - fx.scale.min) * 0.3);
    let a1 = fx.point(14.0, fx.scale.min + (fx.scale.max - fx.scale.min) * 0.7);
    let id = fx.add(OverlayKind::TrendLine, &[a0, a1]);
    let down_pos = fx.screen(a0);
    let _ = fx.send(&mut machine, mouse_down(down_pos, MouseButton::Left));
    assert!(matches!(
        machine.interaction(),
        Interaction::DraggingOverlay { .. }
    ));
    let dest = Point {
        x: down_pos.x + 42.0,
        y: down_pos.y + 25.0,
    };
    let _ = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
    assert_ne!(fx.state.overlay(id).expect("o").anchors[0], a0);

    let right = fx.send(&mut machine, mouse_down(dest, MouseButton::Right));
    assert!(right.consumed);
    assert_eq!(
        anchor_update(&right, 0),
        Some(a0),
        "right click restores the dragged anchor"
    );
    let overlay = fx.state.overlay(id).expect("restored");
    assert_eq!(overlay.anchors[0], a0);
    assert_eq!(overlay.anchors[1], a1);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());

    let up = fx.send(&mut machine, mouse_up(dest, MouseButton::Left));
    assert!(!up.consumed);
    assert!(up.actions.is_empty());
    assert_eq!(fx.state.overlay(id).expect("o").anchors[0], a0);
}

#[test]
fn leave_during_drag_restores_anchors_and_clears_crosshair() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let a0 = fx.point(5.0, fx.mid_price());
    let a1 = fx.point(15.0, fx.mid_price() + 1.0);
    let id = fx.add(OverlayKind::TrendLine, &[a0, a1]);
    let pos = fx.screen(a0);
    let down = fx.send(&mut machine, mouse_down(pos, MouseButton::Left));
    assert!(down.consumed);
    assert!(matches!(
        machine.interaction(),
        Interaction::DraggingOverlay { .. }
    ));
    assert!(fx.state.apply(Action::SetCrosshair(Some(CrosshairState {
        index: 0,
        y: 10.0,
    }))));
    let dest = Point {
        x: pos.x + 30.0,
        y: pos.y - 18.0,
    };
    let _ = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
    assert_ne!(fx.state.overlay(id).expect("o").anchors[0], a0);

    let out = fx.send(&mut machine, InputEvent::Leave);
    assert!(out.consumed);
    assert_eq!(anchor_update(&out, 0), Some(a0));
    assert!(
        out.actions
            .iter()
            .any(|a| matches!(a, Action::SetCrosshair(None)))
    );
    assert_eq!(fx.state.overlay(id).expect("o").anchors[0], a0);
    assert_eq!(fx.state.overlay(id).expect("o").anchors[1], a1);
    assert_eq!(fx.state.crosshair(), None);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());
}

// ---------------------------------------------------------------------------
// 交互：拖动 / 锁定 / 删除 / 优先级
// ---------------------------------------------------------------------------

#[test]
fn body_drag_translates_all_anchors_through_time_mapping() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let span = fx.scale.max - fx.scale.min;
    let a0 = fx.point(4.0, fx.scale.min + span * 0.3);
    let a1 = fx.point(14.0, fx.scale.min + span * 0.7);
    let id = fx.add(OverlayKind::TrendLine, &[a0, a1]);
    assert!(fx.state.apply(Action::SelectOverlay(None)));

    let s0 = fx.screen(a0);
    let s1 = fx.screen(a1);
    let mid = Point {
        x: (s0.x + s1.x) / 2.0,
        y: (s0.y + s1.y) / 2.0,
    };
    let down = fx.send(&mut machine, mouse_down(mid, MouseButton::Left));
    assert!(down.consumed);
    assert!(
        down.actions
            .iter()
            .any(|a| matches!(a, Action::SelectOverlay(Some(selected)) if *selected == id))
    );
    assert_eq!(fx.state.selected_overlay(), Some(id));
    assert_eq!(
        machine.interaction(),
        Interaction::DraggingOverlay { id, anchor: None }
    );
    assert!(!machine.has_pending_pan());

    let dest = Point {
        x: mid.x + 33.0,
        y: mid.y - 27.0,
    };
    let vp = fx.state.viewport();
    let start_index = x_to_index(&vp, mid.x, fx.plot());
    let cur_index = x_to_index(&vp, dest.x, fx.plot());
    let delta_index = cur_index - start_index;
    let delta_price =
        y_to_price(&fx.scale, dest.y, fx.plot()) - y_to_price(&fx.scale, mid.y, fx.plot());
    let expected: Vec<DataPoint> = [a0, a1]
        .iter()
        .map(|orig| {
            let orig_index = fx
                .series
                .time_to_float_index(orig.time_ms)
                .expect("orig index");
            DataPoint {
                time_ms: fx
                    .series
                    .float_index_to_time(orig_index + delta_index)
                    .expect("mapped time"),
                price: orig.price + delta_price,
            }
        })
        .collect();

    let mv = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
    assert!(mv.consumed);
    let overlay = fx.state.overlay(id).expect("dragging");
    assert_point_close(overlay.anchors[0], expected[0], "anchor0");
    assert_point_close(overlay.anchors[1], expected[1], "anchor1");
    assert_ne!(overlay.anchors[0], a0);
    assert_ne!(overlay.anchors[1], a1);

    let up = fx.send(&mut machine, mouse_up(dest, MouseButton::Left));
    assert!(up.consumed);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());
    let overlay = fx.state.overlay(id).expect("dropped");
    assert_point_close(overlay.anchors[0], expected[0], "anchor0 after up");
    assert_point_close(overlay.anchors[1], expected[1], "anchor1 after up");
}

#[test]
fn handle_drag_only_updates_that_anchor_with_snap() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let span = fx.scale.max - fx.scale.min;
    let a0 = fx.point(4.0, fx.scale.min + span * 0.3);
    let a1 = fx.point(14.0, fx.scale.min + span * 0.7);
    let id = fx.add(OverlayKind::TrendLine, &[a0, a1]);
    assert_eq!(fx.state.selected_overlay(), Some(id));

    let handle1 = fx.screen(a1);
    let down = fx.send(&mut machine, mouse_down(handle1, MouseButton::Left));
    assert!(down.consumed);
    assert_eq!(
        machine.interaction(),
        Interaction::DraggingOverlay {
            id,
            anchor: Some(1)
        }
    );

    let dest = Point {
        x: handle1.x - 38.0,
        y: handle1.y + 17.0,
    };
    let mv = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
    assert!(mv.consumed);
    assert!(anchor_update(&mv, 0).is_none(), "anchor 0 must not change");
    let expected = fx.snap(dest, OverlayKind::TrendLine);
    assert_eq!(anchor_update(&mv, 1), Some(expected));
    let overlay = fx.state.overlay(id).expect("dragging");
    assert_eq!(overlay.anchors[0], a0);
    assert_eq!(overlay.anchors[1], expected);

    let up = fx.send(&mut machine, mouse_up(dest, MouseButton::Left));
    assert!(up.consumed);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert_eq!(fx.state.overlay(id).expect("o").anchors[0], a0);
    assert_eq!(fx.state.overlay(id).expect("o").anchors[1], expected);
}

#[test]
fn horizontal_line_body_drag_only_changes_price() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let a0 = fx.point(7.0, fx.mid_price());
    let id = fx.add(OverlayKind::HorizontalLine, &[a0]);
    let plot = fx.plot();
    let start = Point {
        x: plot.left() + 30.0,
        y: fx.screen(a0).y,
    };
    let down = fx.send(&mut machine, mouse_down(start, MouseButton::Left));
    assert!(down.consumed);
    assert_eq!(
        machine.interaction(),
        Interaction::DraggingOverlay { id, anchor: None }
    );

    let dest = Point {
        x: start.x + 70.0,
        y: start.y - 30.0,
    };
    let mv = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
    assert!(mv.consumed);
    let overlay = fx.state.overlay(id).expect("dragging");
    assert_eq!(overlay.anchors.len(), 1);
    assert_eq!(overlay.anchors[0].time_ms, a0.time_ms);
    let expected_price = a0.price
        + (y_to_price(&fx.scale, dest.y, fx.plot()) - y_to_price(&fx.scale, start.y, fx.plot()));
    assert_close(overlay.anchors[0].price, expected_price, "horizontal price");
    assert_ne!(overlay.anchors[0].price, a0.price);

    let _ = fx.send(&mut machine, mouse_up(dest, MouseButton::Left));
    assert_eq!(machine.interaction(), Interaction::Idle);
}

#[test]
fn vertical_line_body_drag_only_changes_time_and_snaps_bar_center() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let a0 = fx.point(7.0, fx.mid_price());
    let id = fx.add(OverlayKind::VerticalLine, &[a0]);
    let plot = fx.plot();
    let anchor_screen = fx.screen(a0);
    let start = Point {
        x: anchor_screen.x,
        y: plot.top() + plot.height * 0.2,
    };
    let down = fx.send(&mut machine, mouse_down(start, MouseButton::Left));
    assert!(down.consumed);
    assert_eq!(
        machine.interaction(),
        Interaction::DraggingOverlay { id, anchor: None }
    );

    let vp = fx.state.viewport();
    let dest = Point {
        x: index_to_x(&vp, 10.4, plot),
        y: start.y,
    };
    let mv = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
    assert!(mv.consumed);
    let overlay = fx.state.overlay(id).expect("dragging");
    let expected_time = fx
        .series
        .float_index_to_time(10.0)
        .expect("time for bar 10");
    assert_eq!(overlay.anchors[0].time_ms, expected_time);
    assert_eq!(overlay.anchors[0].price, a0.price);
    assert_ne!(overlay.anchors[0].time_ms, a0.time_ms);

    let _ = fx.send(&mut machine, mouse_up(dest, MouseButton::Left));
    assert_eq!(machine.interaction(), Interaction::Idle);
}

#[test]
fn locked_overlay_can_be_selected_but_not_dragged_or_deleted() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let span = fx.scale.max - fx.scale.min;
    let a0 = fx.point(4.0, fx.scale.min + span * 0.3);
    let a1 = fx.point(14.0, fx.scale.min + span * 0.7);
    let id = fx.add(OverlayKind::TrendLine, &[a0, a1]);
    assert!(
        fx.state
            .apply(Action::SetOverlayLocked { id, locked: true })
    );
    assert!(fx.state.apply(Action::SelectOverlay(None)));

    let s0 = fx.screen(a0);
    let s1 = fx.screen(a1);
    let mid = Point {
        x: (s0.x + s1.x) / 2.0,
        y: (s0.y + s1.y) / 2.0,
    };
    let down = fx.send(&mut machine, mouse_down(mid, MouseButton::Left));
    assert!(down.consumed);
    assert_eq!(fx.state.selected_overlay(), Some(id));
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());
    assert!(!machine.has_pending_pan());
    assert_eq!(fx.state.overlay(id).expect("o").anchors[0], a0);

    // 选中后再点手柄位置（锁定对象不产生手柄命中）仍不拖动。
    let again = fx.send(&mut machine, mouse_down(s0, MouseButton::Left));
    assert!(again.consumed);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert_eq!(fx.state.overlay(id).expect("o").anchors[0], a0);

    let del = fx.send(&mut machine, key(Key::Delete));
    assert!(del.consumed);
    assert!(del.actions.is_empty());
    assert_eq!(fx.state.overlays().len(), 1);

    // 解锁后可拖动。
    assert!(
        fx.state
            .apply(Action::SetOverlayLocked { id, locked: false })
    );
    let unlocked = fx.send(&mut machine, mouse_down(s0, MouseButton::Left));
    assert!(unlocked.consumed);
    assert_eq!(
        machine.interaction(),
        Interaction::DraggingOverlay {
            id,
            anchor: Some(0)
        }
    );
}

#[test]
fn delete_only_removes_selected_unlocked_overlay() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let anchor = fx.point(4.0, fx.mid_price());
    let id = fx.add(
        OverlayKind::TrendLine,
        &[anchor, fx.point(12.0, fx.mid_price())],
    );
    assert_eq!(fx.state.selected_overlay(), Some(id));

    let del = fx.send(&mut machine, key(Key::Delete));
    assert!(del.consumed);
    assert!(
        del.actions
            .iter()
            .any(|a| matches!(a, Action::DeleteSelectedOverlays))
    );
    assert!(fx.state.overlays().is_empty());
    assert_eq!(fx.state.selected_overlay(), None);
    assert_eq!(machine.interaction(), Interaction::Idle);

    // 没有选择时 Delete 不产出动作、不消费。
    let none = fx.send(&mut machine, key(Key::Delete));
    assert!(!none.consumed);
    assert!(none.actions.is_empty());

    // 锁定的选中对象不删除。
    let id2 = fx.add(
        OverlayKind::TrendLine,
        &[anchor, fx.point(12.0, fx.mid_price())],
    );
    assert!(fx.state.apply(Action::SetOverlayLocked {
        id: id2,
        locked: true,
    }));
    let locked = fx.send(&mut machine, key(Key::Delete));
    assert!(locked.consumed);
    assert!(locked.actions.is_empty());
    assert_eq!(fx.state.overlays().len(), 1);
    assert_eq!(fx.state.selected_overlay(), Some(id2));
}

#[test]
fn click_selects_topmost_and_selected_handle_wins_body_priority() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let span = fx.scale.max - fx.scale.min;
    let a0 = fx.point(4.0, fx.scale.min + span * 0.3);
    let a1 = fx.point(14.0, fx.scale.min + span * 0.7);
    let first = Overlay::new(OverlayId(1), OverlayKind::TrendLine, [a0, a1]).expect("o1");
    let second = Overlay::new(OverlayId(2), OverlayKind::TrendLine, [a0, a1]).expect("o2");
    assert!(fx.state.replace_overlays(vec![first, second]).is_ok());
    assert_eq!(fx.state.selected_overlay(), None);

    let s0 = fx.screen(a0);
    let s1 = fx.screen(a1);
    let mid = Point {
        x: (s0.x + s1.x) / 2.0,
        y: (s0.y + s1.y) / 2.0,
    };
    let down = fx.send(&mut machine, mouse_down(mid, MouseButton::Left));
    assert!(down.consumed);
    assert!(
        down.actions.iter().any(
            |a| matches!(a, Action::SelectOverlay(Some(selected)) if *selected == OverlayId(2))
        )
    );
    assert_eq!(
        machine.interaction(),
        Interaction::DraggingOverlay {
            id: OverlayId(2),
            anchor: None
        }
    );
    // 取消拖动后再验证手柄优先于本体（选中对象 id1 的手柄与 id2 的锚点重合）。
    let _ = fx.send(&mut machine, key(Key::Escape));
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(fx.state.apply(Action::SelectOverlay(Some(OverlayId(1)))));
    let handle = fx.send(&mut machine, mouse_down(s0, MouseButton::Left));
    assert!(handle.consumed);
    assert!(
        handle
            .actions
            .iter()
            .all(|a| !matches!(a, Action::SelectOverlay(_)))
    );
    assert_eq!(
        machine.interaction(),
        Interaction::DraggingOverlay {
            id: OverlayId(1),
            anchor: Some(0)
        }
    );
}

// ---------------------------------------------------------------------------
// 会话不抢占 / 旧入口回归 / 安全性
// ---------------------------------------------------------------------------

#[test]
fn wheel_does_not_zoom_during_drawing_or_dragging() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine)))
    );
    let p1 = fx.screen(fx.point(4.0, fx.mid_price()));
    let p2 = fx.screen(fx.point(12.0, fx.mid_price() + 1.0));
    let _ = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
    let vp0 = fx.state.viewport();
    let w = fx.send(&mut machine, wheel(p1, -120.0));
    assert!(!w.consumed);
    assert!(w.actions.is_empty());
    assert_eq!(fx.state.viewport(), vp0);
    assert!(matches!(
        machine.interaction(),
        Interaction::DrawingOverlay { .. }
    ));
    assert!(machine.has_active_pointer_session());

    // 拖动到第二锚点过程中滚轮同样不缩放、不打断绘制。
    let _ = fx.send(&mut machine, mouse_move(p2, Some(MouseButton::Left)));
    let w = fx.send(&mut machine, wheel(p2, 240.0));
    assert!(!w.consumed);
    assert!(w.actions.is_empty());
    assert_eq!(fx.state.viewport(), vp0);
    let _ = fx.send(&mut machine, mouse_up(p2, MouseButton::Left));

    // 整体拖动期间滚轮不缩放。
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let a0 = fx.point(4.0, fx.mid_price());
    let a1 = fx.point(14.0, fx.mid_price() + 1.0);
    let id = fx.add(OverlayKind::TrendLine, &[a0, a1]);
    let s0 = fx.screen(a0);
    let s1 = fx.screen(a1);
    let mid = Point {
        x: (s0.x + s1.x) / 2.0,
        y: (s0.y + s1.y) / 2.0,
    };
    let _ = fx.send(&mut machine, mouse_down(mid, MouseButton::Left));
    assert_eq!(
        machine.interaction(),
        Interaction::DraggingOverlay { id, anchor: None }
    );
    let vp0 = fx.state.viewport();
    let w = fx.send(&mut machine, wheel(mid, -120.0));
    assert!(!w.consumed);
    assert!(w.actions.is_empty());
    assert_eq!(fx.state.viewport(), vp0);
    assert!(matches!(
        machine.interaction(),
        Interaction::DraggingOverlay { .. }
    ));
}

#[test]
fn handle_layout_without_overlay_context_keeps_old_behavior() {
    let mut fx = Fx::new();
    let span = fx.scale.max - fx.scale.min;
    let a0 = fx.point(4.0, fx.scale.min + span * 0.3);
    let a1 = fx.point(14.0, fx.scale.min + span * 0.7);
    let _ = fx.add(OverlayKind::TrendLine, &[a0, a1]);
    let s0 = fx.screen(a0);
    let s1 = fx.screen(a1);
    let mid = Point {
        x: (s0.x + s1.x) / 2.0,
        y: (s0.y + s1.y) / 2.0,
    };
    let selected_before = fx.state.selected_overlay();
    let revision_before = fx.state.revision();
    assert_eq!(selected_before, Some(OverlayId(1)));
    let ctx = PaneInteractionContext {
        solved: &fx.solved,
        series_len: fx.series.len(),
    };
    let mut machine = InteractionMachine::new();
    let out = machine.handle_layout(&fx.state, &ctx, mouse_down(mid, MouseButton::Left));
    assert!(out.consumed);
    assert!(out.actions.is_empty());
    assert!(machine.has_pending_pan());
    assert_eq!(machine.interaction(), Interaction::Idle);

    let mut machine2 = InteractionMachine::new();
    let out2 = machine2.handle_layout_with_overlays(
        &fx.state,
        &ctx,
        None,
        mouse_down(mid, MouseButton::Left),
    );
    assert_eq!(out, out2);
    assert!(machine2.has_pending_pan());
    assert_eq!(fx.state.selected_overlay(), selected_before);
    assert_eq!(fx.state.revision(), revision_before);
}

#[test]
fn non_finite_positions_and_empty_series_do_not_produce_state() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine)))
    );
    let rev = fx.state.revision();
    let nan = Point {
        x: f64::NAN,
        y: 0.0,
    };
    let out = fx.send(&mut machine, mouse_down(nan, MouseButton::Left));
    assert!(!out.consumed);
    assert!(out.actions.is_empty());
    assert!(!machine.has_active_pointer_session());
    assert_eq!(fx.state.revision(), rev);
    assert!(fx.state.overlays().is_empty());

    // 空序列：无吸附结果、无对象、无 panic。
    let series = Series::new("EMPTY", Period::Min1);
    assert!(series.is_empty());
    let solved = solve_layout(&one_pane_layout(), Rect::new(0.0, 0.0, 500.0, 324.0));
    let plot = solved.panes[0].plot;
    let scale = PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 0.0,
        max: 1.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    };
    let mut state = ChartState::new(
        Viewport {
            right: 0.0,
            bar_width: 10.0,
            right_padding_ratio: 0.0,
        },
        false,
    );
    assert!(state.apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine))));
    let ctx = PaneInteractionContext {
        solved: &solved,
        series_len: 0,
    };
    let octx = OverlayInteractionContext {
        series: &series,
        price_scale: &scale,
    };
    let mut machine = InteractionMachine::new();
    let pos = Point {
        x: plot.left() + 50.0,
        y: plot.top() + 50.0,
    };
    let out = machine.handle_layout_with_overlays(
        &state,
        &ctx,
        Some(&octx),
        mouse_down(pos, MouseButton::Left),
    );
    assert!(out.actions.is_empty());
    assert!(state.overlays().is_empty());
    assert!(!machine.has_active_pointer_session());

    // 拖动过程中遇到非有限指针：不产出动作、状态与 revision 不变。
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let span = fx.scale.max - fx.scale.min;
    let a0 = fx.point(4.0, fx.scale.min + span * 0.3);
    let a1 = fx.point(14.0, fx.scale.min + span * 0.7);
    let id = fx.add(OverlayKind::TrendLine, &[a0, a1]);
    let s0 = fx.screen(a0);
    let s1 = fx.screen(a1);
    let mid = Point {
        x: (s0.x + s1.x) / 2.0,
        y: (s0.y + s1.y) / 2.0,
    };
    let _ = fx.send(&mut machine, mouse_down(mid, MouseButton::Left));
    assert!(matches!(
        machine.interaction(),
        Interaction::DraggingOverlay { .. }
    ));
    let rev = fx.state.revision();
    let before = fx.state.overlay(id).expect("o").anchors.clone();
    let bad = fx.send(
        &mut machine,
        mouse_move(
            Point {
                x: f64::INFINITY,
                y: 0.0,
            },
            Some(MouseButton::Left),
        ),
    );
    assert!(bad.consumed);
    assert!(bad.actions.is_empty());
    assert_eq!(fx.state.revision(), rev);
    assert_eq!(fx.state.overlay(id).expect("o").anchors, before);
}

#[test]
fn reset_drops_draft_session_and_next_overlay_event_cleans_it_up() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine)))
    );
    let p1 = fx.screen(fx.point(4.0, fx.mid_price()));
    let down = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
    let (id, _, _) = begin_action(&down).expect("BeginOverlay");

    // reset() 不产出 Action：草稿仍在 state，但机器会话已清空。
    machine.reset();
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());
    assert_eq!(fx.state.overlays().len(), 1);

    let hover = fx.send(&mut machine, mouse_move(p1, None));
    assert!(
        hover
            .actions
            .iter()
            .any(|a| matches!(a, Action::DeleteOverlay(del) if *del == id))
    );
    assert!(fx.state.overlays().is_empty());

    // reset 后按 ESC 也会借下一次事件清理草稿。
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine)))
    );
    let p1 = fx.screen(fx.point(4.0, fx.mid_price()));
    let down = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
    let (id, _, _) = begin_action(&down).expect("BeginOverlay");
    machine.reset();
    let esc = fx.send(&mut machine, key(Key::Escape));
    assert!(esc.consumed);
    assert!(
        esc.actions
            .iter()
            .any(|a| matches!(a, Action::DeleteOverlay(del) if *del == id))
    );
    assert!(fx.state.overlays().is_empty());
}

// ---------------------------------------------------------------------------
// 首批固定锚点 Overlay（批次 1）：草稿、拖动、吸附、锁定/隐藏
// ---------------------------------------------------------------------------

const BATCH1_NEW_KINDS: [OverlayKind; 6] = [
    OverlayKind::HorizontalRay,
    OverlayKind::HorizontalSegment,
    OverlayKind::VerticalRay,
    OverlayKind::VerticalSegment,
    OverlayKind::StraightLine,
    OverlayKind::PriceLine,
];

fn batch1_prices(fx: &Fx) -> (f64, f64, f64) {
    let span = fx.scale.max - fx.scale.min;
    (
        fx.scale.min + 0.3 * span,
        fx.scale.min + 0.7 * span,
        fx.scale.min + 0.5 * span,
    )
}

fn batch1_anchors(fx: &Fx, kind: OverlayKind) -> Vec<DataPoint> {
    let (lo, hi, mid) = batch1_prices(fx);
    if kind == OverlayKind::PriceLine {
        vec![fx.point(8.0, mid)]
    } else {
        vec![fx.point(6.0, lo), fx.point(14.0, hi)]
    }
}

fn batch1_body_point(fx: &Fx, kind: OverlayKind) -> Point {
    let (lo, _, mid) = batch1_prices(fx);
    match kind {
        OverlayKind::HorizontalRay => fx.screen(fx.point(18.0, lo)),
        OverlayKind::HorizontalSegment => fx.screen(fx.point(10.0, lo)),
        OverlayKind::VerticalRay | OverlayKind::VerticalSegment => fx.screen(fx.point(6.0, mid)),
        OverlayKind::StraightLine => fx.screen(fx.point(10.0, mid)),
        OverlayKind::PriceLine => fx.screen(fx.point(18.0, mid)),
        other => panic!("not a batch 1 kind: {other:?}"),
    }
}

#[test]
fn batch1_two_step_tools_draw_on_second_click_and_escape_cancels_draft() {
    for kind in [
        OverlayKind::HorizontalRay,
        OverlayKind::HorizontalSegment,
        OverlayKind::VerticalRay,
        OverlayKind::VerticalSegment,
        OverlayKind::StraightLine,
    ] {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        assert!(fx.state.apply(Action::SetOverlayTool(Some(kind))));
        let p1 = fx.screen(fx.point(4.0, fx.mid_price()));
        let p2 = fx.screen(fx.point(12.0, fx.mid_price() + 1.0));

        let down = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
        assert!(down.consumed);
        let (id, got_kind, a0) = begin_action(&down).expect("BeginOverlay");
        assert_eq!((id, got_kind), (OverlayId(1), kind));
        assert_eq!(a0, fx.snap(p1, kind), "{kind:?} first anchor snap");
        assert_eq!(fx.state.active_overlay_tool(), None);
        assert_eq!(fx.state.selected_overlay(), Some(id));
        assert_eq!(
            fx.state.overlay(id).expect("draft").anchors.len(),
            kind.anchor_count()
        );
        assert_eq!(
            machine.interaction(),
            Interaction::DrawingOverlay { id, step: 1 }
        );
        assert!(machine.has_active_pointer_session());

        let up = fx.send(&mut machine, mouse_up(p1, MouseButton::Left));
        assert!(up.consumed);
        assert!(up.actions.is_empty(), "click without drag keeps the draft");
        assert_eq!(
            machine.interaction(),
            Interaction::DrawingOverlay { id, step: 1 }
        );

        let hover = fx.send(&mut machine, mouse_move(p2, None));
        assert!(hover.consumed);
        assert_eq!(
            anchor_update(&hover, 1),
            Some(fx.snap(p2, kind)),
            "{kind:?} hover preview uses kind snap options"
        );

        let second = fx.send(&mut machine, mouse_down(p2, MouseButton::Left));
        assert!(second.consumed);
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert!(!machine.has_active_pointer_session());
        assert_eq!(fx.state.active_overlay_tool(), None);
        assert_eq!(fx.state.selected_overlay(), Some(id));
        assert_eq!(
            fx.state.overlay(id).expect("completed").anchors[1],
            fx.snap(p2, kind)
        );

        // ESC 在首击后删除草稿并回到 Idle。
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        assert!(fx.state.apply(Action::SetOverlayTool(Some(kind))));
        let down = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
        let (id, _, _) = begin_action(&down).expect("BeginOverlay");
        let esc = fx.send(&mut machine, key(Key::Escape));
        assert!(esc.consumed);
        assert!(fx.state.overlays().is_empty(), "{kind:?} draft deleted");
        assert_eq!(fx.state.selected_overlay(), None);
        assert_eq!(fx.state.active_overlay_tool(), None);
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert!(!machine.has_active_pointer_session());
        let _ = id;
    }
}

#[test]
fn batch1_price_line_is_single_step_and_escape_exits_active_tool() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::PriceLine)))
    );
    let esc = fx.send(&mut machine, key(Key::Escape));
    assert!(esc.consumed);
    assert_eq!(fx.state.active_overlay_tool(), None);
    assert!(fx.state.overlays().is_empty());

    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::PriceLine)))
    );
    let pos = fx.screen(fx.point(6.0, fx.mid_price()));
    let down = fx.send(&mut machine, mouse_down(pos, MouseButton::Left));
    assert!(down.consumed);
    let (id, got_kind, anchor) = begin_action(&down).expect("BeginOverlay");
    assert_eq!(got_kind, OverlayKind::PriceLine);
    assert_eq!(anchor, fx.snap(pos, OverlayKind::PriceLine));
    assert_eq!(fx.state.overlays().len(), 1);
    assert_eq!(fx.state.overlay(id).expect("overlay").anchors.len(), 1);
    assert_eq!(fx.state.active_overlay_tool(), None);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());

    let up = fx.send(&mut machine, mouse_up(pos, MouseButton::Left));
    assert!(!up.consumed);
    assert!(up.actions.is_empty());
    assert_eq!(fx.state.overlay(id).expect("overlay").anchors[0], anchor);
}

#[test]
fn batch1_handle_drag_updates_first_anchor_and_only_the_free_dimension_of_second() {
    for kind in BATCH1_NEW_KINDS {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        let anchors = batch1_anchors(&fx, kind);
        let id = fx.add(kind, &anchors);

        if kind.anchor_count() == 2 {
            let before = fx.state.overlay(id).expect("overlay").clone();
            let points = overlay_screen_points(
                &fx.series,
                &fx.state.viewport(),
                fx.plot(),
                &fx.scale,
                &before,
            )
            .expect("handles project");
            assert_eq!(points.len(), 2);
            let dest1 =
                fx.screen(fx.point(16.0, fx.scale.min + 0.52 * (fx.scale.max - fx.scale.min)));
            let down = fx.send(&mut machine, mouse_down(points[1], MouseButton::Left));
            assert!(down.consumed, "{kind:?} second handle press");
            assert_eq!(
                machine.interaction(),
                Interaction::DraggingOverlay {
                    id,
                    anchor: Some(1)
                },
                "{kind:?} second handle starts a handle drag"
            );
            let mv = fx.send(&mut machine, mouse_move(dest1, Some(MouseButton::Left)));
            assert!(mv.consumed);
            let snapped = fx.snap(dest1, kind);
            let expected = match kind {
                OverlayKind::HorizontalRay | OverlayKind::HorizontalSegment => DataPoint {
                    time_ms: snapped.time_ms,
                    price: anchors[1].price,
                },
                OverlayKind::VerticalRay | OverlayKind::VerticalSegment => DataPoint {
                    time_ms: anchors[1].time_ms,
                    price: snapped.price,
                },
                _ => snapped,
            };
            let overlay = fx.state.overlay(id).expect("overlay");
            assert_point_close(overlay.anchors[1], expected, &format!("{kind:?} handle 1"));
            assert_eq!(
                overlay.anchors[0], before.anchors[0],
                "{kind:?} handle 1 drag must not change anchor 0"
            );
            let up = fx.send(&mut machine, mouse_up(dest1, MouseButton::Left));
            assert!(up.consumed);
            assert_eq!(machine.interaction(), Interaction::Idle);
        }

        let before = fx.state.overlay(id).expect("overlay").clone();
        let points = overlay_screen_points(
            &fx.series,
            &fx.state.viewport(),
            fx.plot(),
            &fx.scale,
            &before,
        )
        .expect("handle 0 projects");
        let dest0 = fx.screen(fx.point(8.0, fx.scale.min + 0.42 * (fx.scale.max - fx.scale.min)));
        let down = fx.send(&mut machine, mouse_down(points[0], MouseButton::Left));
        assert!(down.consumed, "{kind:?} first handle press");
        assert_eq!(
            machine.interaction(),
            Interaction::DraggingOverlay {
                id,
                anchor: Some(0)
            },
            "{kind:?} first handle starts a handle drag"
        );
        let mv = fx.send(&mut machine, mouse_move(dest0, Some(MouseButton::Left)));
        assert!(mv.consumed);
        let expected = fx.snap(dest0, kind);
        let overlay = fx.state.overlay(id).expect("overlay");
        assert_point_close(overlay.anchors[0], expected, &format!("{kind:?} handle 0"));
        if kind.anchor_count() == 2 {
            assert_eq!(
                overlay.anchors[1], before.anchors[1],
                "{kind:?} handle 0 drag must not change anchor 1"
            );
        }
        let up = fx.send(&mut machine, mouse_up(dest0, MouseButton::Left));
        assert!(up.consumed);
        assert_eq!(machine.interaction(), Interaction::Idle);
    }
}

#[test]
fn batch1_overall_drag_moves_only_the_relevant_axis_or_translates_both() {
    for kind in BATCH1_NEW_KINDS {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        let anchors = batch1_anchors(&fx, kind);
        let id = fx.add(kind, &anchors);
        let original = fx.state.overlay(id).expect("overlay").anchors.clone();
        let viewport = fx.state.viewport();
        let start = batch1_body_point(&fx, kind);
        let dest = Point {
            x: start.x + 2.5 * viewport.bar_width,
            y: start.y - 18.0,
        };
        let delta_index =
            x_to_index(&viewport, dest.x, fx.plot()) - x_to_index(&viewport, start.x, fx.plot());
        let delta_price =
            y_to_price(&fx.scale, dest.y, fx.plot()) - y_to_price(&fx.scale, start.y, fx.plot());
        assert!(delta_index.is_finite() && delta_price.is_finite());

        let expected: Vec<DataPoint> = original
            .iter()
            .map(|original| match kind {
                OverlayKind::HorizontalLine
                | OverlayKind::PriceLine
                | OverlayKind::HorizontalRay
                | OverlayKind::HorizontalSegment => DataPoint {
                    time_ms: original.time_ms,
                    price: original.price + delta_price,
                },
                OverlayKind::VerticalLine
                | OverlayKind::VerticalRay
                | OverlayKind::VerticalSegment => {
                    let original_index = fx
                        .series
                        .time_to_float_index(original.time_ms)
                        .expect("anchor index");
                    let snapped = (original_index + delta_index)
                        .round()
                        .clamp(0.0, (COUNT - 1) as f64);
                    DataPoint {
                        time_ms: fx
                            .series
                            .float_index_to_time(snapped)
                            .expect("snapped bar time"),
                        price: original.price,
                    }
                }
                _ => {
                    let original_index = fx
                        .series
                        .time_to_float_index(original.time_ms)
                        .expect("anchor index");
                    DataPoint {
                        time_ms: fx
                            .series
                            .float_index_to_time(original_index + delta_index)
                            .expect("translated time"),
                        price: original.price + delta_price,
                    }
                }
            })
            .collect();

        let down = fx.send(&mut machine, mouse_down(start, MouseButton::Left));
        assert!(down.consumed, "{kind:?} body press consumed");
        assert_eq!(
            machine.interaction(),
            Interaction::DraggingOverlay { id, anchor: None },
            "{kind:?} body drag starts"
        );
        let mv = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
        assert!(mv.consumed);
        let overlay = fx.state.overlay(id).expect("overlay");
        assert_eq!(overlay.anchors.len(), expected.len());
        for (index, (actual, expected)) in overlay.anchors.iter().zip(&expected).enumerate() {
            assert_point_close(
                *actual,
                *expected,
                &format!("{kind:?} overall anchor {index}"),
            );
        }
        let up = fx.send(&mut machine, mouse_up(dest, MouseButton::Left));
        assert!(up.consumed);
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert!(!machine.has_active_pointer_session());
        assert_eq!(
            fx.state.overlay(id).expect("overlay").anchors.len(),
            expected.len()
        );
    }
}

#[test]
fn batch1_escape_during_body_drag_restores_original_anchors() {
    for kind in BATCH1_NEW_KINDS {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        let anchors = batch1_anchors(&fx, kind);
        let id = fx.add(kind, &anchors);
        let start = batch1_body_point(&fx, kind);
        let viewport = fx.state.viewport();
        let dest = Point {
            x: start.x + 2.5 * viewport.bar_width,
            y: start.y - 18.0,
        };
        let down = fx.send(&mut machine, mouse_down(start, MouseButton::Left));
        assert!(down.consumed);
        assert_eq!(
            machine.interaction(),
            Interaction::DraggingOverlay { id, anchor: None }
        );
        let mv = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
        assert!(mv.consumed);
        assert_ne!(
            fx.state.overlay(id).expect("overlay").anchors.as_slice(),
            anchors.as_slice(),
            "{kind:?} drag must change anchors before Escape"
        );
        let esc = fx.send(&mut machine, key(Key::Escape));
        assert!(esc.consumed);
        assert_eq!(
            fx.state.overlay(id).expect("overlay").anchors.as_slice(),
            anchors.as_slice(),
            "{kind:?} Escape restores original anchors"
        );
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert!(!machine.has_active_pointer_session());
    }
}

#[test]
fn batch1_locked_overlays_do_not_drag_and_hidden_ones_do_not_hit() {
    for kind in BATCH1_NEW_KINDS {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        let anchors = batch1_anchors(&fx, kind);
        let id = fx.add(kind, &anchors);
        let points = overlay_screen_points(
            &fx.series,
            &fx.state.viewport(),
            fx.plot(),
            &fx.scale,
            fx.state.overlay(id).expect("overlay"),
        )
        .expect("anchors project");
        assert!(
            fx.state
                .apply(Action::SetOverlayLocked { id, locked: true })
        );
        let before = fx.state.overlay(id).expect("overlay").anchors.clone();
        let down = fx.send(&mut machine, mouse_down(points[0], MouseButton::Left));
        assert!(
            down.consumed,
            "{kind:?} locked body is still hit/selectable"
        );
        assert!(
            !matches!(machine.interaction(), Interaction::DraggingOverlay { .. }),
            "{kind:?} locked overlay must not start a drag"
        );
        let moved = Point {
            x: points[0].x + 33.0,
            y: points[0].y + 21.0,
        };
        let mv = fx.send(&mut machine, mouse_move(moved, Some(MouseButton::Left)));
        let _ = mv;
        assert_eq!(
            fx.state.overlay(id).expect("overlay").anchors,
            before,
            "{kind:?} locked anchors unchanged"
        );
        let _ = fx.send(&mut machine, mouse_up(moved, MouseButton::Left));

        assert!(
            fx.state
                .apply(Action::SetOverlayVisible { id, visible: false })
        );
        assert_eq!(fx.state.selected_overlay(), None);
        assert_eq!(
            hit_test_overlay(
                fx.state.overlays(),
                None,
                &fx.series,
                &fx.state.viewport(),
                fx.plot(),
                &fx.scale,
                points[0],
            ),
            None,
            "{kind:?} hidden overlay is not hit"
        );
        let _ = fx.send(&mut machine, mouse_down(points[0], MouseButton::Left));
        assert_eq!(
            fx.state.selected_overlay(),
            None,
            "{kind:?} hidden overlay cannot be selected"
        );
        assert_eq!(
            fx.state.overlay(id).expect("overlay").anchors,
            before,
            "{kind:?} hidden anchors unchanged"
        );
        assert!(!fx.state.overlay(id).expect("overlay").visible);
    }
}

// ---------------------------------------------------------------------------
// 第二批三锚点平行族：顺序放置三锚点、拖动与取消
// ---------------------------------------------------------------------------

const BATCH2_KINDS: [OverlayKind; 2] = [
    OverlayKind::ParallelChannel,
    OverlayKind::ParallelStraightLine,
];

#[test]
fn batch2_three_anchor_tools_draw_with_hover_previews_and_finish_on_third_click() {
    for kind in BATCH2_KINDS {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        assert!(fx.state.apply(Action::SetOverlayTool(Some(kind))));
        let p1 = fx.screen(fx.point(4.0, fx.mid_price()));
        let p2 = fx.screen(fx.point(12.0, fx.mid_price() + 1.0));
        let p3 = fx.screen(fx.point(8.0, fx.mid_price() + 2.0));

        let down = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
        assert!(down.consumed);
        let (id, got_kind, a0) = begin_action(&down).expect("BeginOverlay");
        assert_eq!((id, got_kind), (OverlayId(1), kind));
        assert_eq!(a0, fx.snap(p1, kind), "{kind:?} first anchor");
        let overlay = fx.state.overlay(id).expect("three-placeholder draft");
        assert_eq!(overlay.anchors.len(), 3);
        assert!(overlay.anchors.iter().all(|anchor| *anchor == a0));
        assert_eq!(fx.state.active_overlay_tool(), None);
        assert_eq!(fx.state.selected_overlay(), Some(id));
        assert_eq!(
            machine.interaction(),
            Interaction::DrawingOverlay { id, step: 1 }
        );
        assert!(machine.has_active_pointer_session());

        let up = fx.send(&mut machine, mouse_up(p1, MouseButton::Left));
        assert!(up.consumed);
        assert!(
            up.actions.is_empty(),
            "a click without drag keeps waiting for anchor 1"
        );
        assert_eq!(
            machine.interaction(),
            Interaction::DrawingOverlay { id, step: 1 }
        );

        let hover = fx.send(&mut machine, mouse_move(p2, None));
        assert!(hover.consumed);
        let a1 = fx.snap(p2, kind);
        assert_eq!(anchor_update(&hover, 1), Some(a1));
        assert_eq!(fx.state.overlay(id).expect("draft").anchors[1], a1);
        assert_eq!(fx.state.overlay(id).expect("draft").anchors[2], a0);

        let second = fx.send(&mut machine, mouse_down(p2, MouseButton::Left));
        assert!(second.consumed);
        assert_eq!(
            machine.interaction(),
            Interaction::DrawingOverlay { id, step: 2 }
        );
        assert!(machine.has_active_pointer_session());
        let after_second = fx.state.overlay(id).expect("two-anchor prefix");
        assert_eq!(&after_second.anchors[..2], &[a0, a1][..]);
        assert_eq!(
            after_second.anchors[2], a0,
            "third anchor is still a placeholder"
        );
        let up2 = fx.send(&mut machine, mouse_up(p2, MouseButton::Left));
        assert!(up2.consumed);
        assert!(up2.actions.is_empty());
        assert_eq!(
            machine.interaction(),
            Interaction::DrawingOverlay { id, step: 2 }
        );

        let hover3 = fx.send(&mut machine, mouse_move(p3, None));
        assert!(hover3.consumed);
        let a2 = fx.snap(p3, kind);
        assert_eq!(anchor_update(&hover3, 2), Some(a2));
        assert_eq!(fx.state.overlay(id).expect("draft").anchors[2], a2);

        let third = fx.send(&mut machine, mouse_down(p3, MouseButton::Left));
        assert!(third.consumed);
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert!(!machine.has_active_pointer_session());
        assert_eq!(fx.state.active_overlay_tool(), None);
        assert_eq!(fx.state.overlays().len(), 1);
        assert_eq!(fx.state.selected_overlay(), Some(id));
        let done = fx.state.overlay(id).expect("completed parallel overlay");
        assert_eq!(&done.anchors[..], &[a0, a1, a2][..]);
        let up3 = fx.send(&mut machine, mouse_up(p3, MouseButton::Left));
        assert!(!up3.consumed);
        assert!(up3.actions.is_empty());
    }
}

#[test]
fn batch2_drag_release_places_second_anchor_then_third_click_completes() {
    for kind in BATCH2_KINDS {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        assert!(fx.state.apply(Action::SetOverlayTool(Some(kind))));
        let p1 = fx.screen(fx.point(3.0, fx.mid_price()));
        let p2 = fx.screen(fx.point(13.0, fx.mid_price() - 1.0));
        let p3 = fx.screen(fx.point(9.0, fx.mid_price() + 2.0));

        let down = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
        let (id, _, a0) = begin_action(&down).expect("BeginOverlay");
        let mv = fx.send(&mut machine, mouse_move(p2, Some(MouseButton::Left)));
        let a1 = fx.snap(p2, kind);
        assert_eq!(anchor_update(&mv, 1), Some(a1));
        let up = fx.send(&mut machine, mouse_up(p2, MouseButton::Left));
        assert!(up.consumed);
        assert_eq!(
            machine.interaction(),
            Interaction::DrawingOverlay { id, step: 2 }
        );
        let draft = fx.state.overlay(id).expect("two-anchor draft");
        assert_eq!(draft.anchors[0], a0);
        assert_eq!(draft.anchors[1], a1);
        assert_eq!(
            fx.state.overlays().len(),
            1,
            "drag release must not finalize a 3-anchor tool"
        );

        let hover = fx.send(&mut machine, mouse_move(p3, None));
        let a2 = fx.snap(p3, kind);
        assert_eq!(anchor_update(&hover, 2), Some(a2));
        let click = fx.send(&mut machine, mouse_down(p3, MouseButton::Left));
        assert!(click.consumed);
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert_eq!(
            &fx.state.overlay(id).expect("done").anchors[..],
            &[a0, a1, a2][..]
        );
    }
}

#[test]
fn batch2_escape_and_right_click_cancel_after_two_anchors() {
    for kind in BATCH2_KINDS {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        assert!(fx.state.apply(Action::SetOverlayTool(Some(kind))));
        let p1 = fx.screen(fx.point(4.0, fx.mid_price()));
        let p2 = fx.screen(fx.point(12.0, fx.mid_price() + 1.0));
        let _ = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
        let _ = fx.send(&mut machine, mouse_up(p1, MouseButton::Left));
        let _ = fx.send(&mut machine, mouse_move(p2, None));
        let second = fx.send(&mut machine, mouse_down(p2, MouseButton::Left));
        assert!(second.consumed);
        let id = fx.state.overlays()[0].id;
        assert_eq!(
            machine.interaction(),
            Interaction::DrawingOverlay { id, step: 2 }
        );
        let esc = fx.send(&mut machine, key(Key::Escape));
        assert!(esc.consumed);
        assert!(
            esc.actions
                .iter()
                .any(|action| matches!(action, Action::DeleteOverlay(deleted) if *deleted == id))
        );
        assert!(fx.state.overlays().is_empty(), "{kind:?} draft deleted");
        assert_eq!(fx.state.selected_overlay(), None);
        assert_eq!(fx.state.active_overlay_tool(), None);
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert!(!machine.has_active_pointer_session());

        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        assert!(fx.state.apply(Action::SetOverlayTool(Some(kind))));
        let p1 = fx.screen(fx.point(4.0, fx.mid_price()));
        let p2 = fx.screen(fx.point(12.0, fx.mid_price() + 1.0));
        let _ = fx.send(&mut machine, mouse_down(p1, MouseButton::Left));
        let _ = fx.send(&mut machine, mouse_up(p1, MouseButton::Left));
        let _ = fx.send(&mut machine, mouse_move(p2, None));
        let _ = fx.send(&mut machine, mouse_down(p2, MouseButton::Left));
        let right = fx.send(&mut machine, mouse_down(p2, MouseButton::Right));
        assert!(right.consumed);
        assert!(
            fx.state.overlays().is_empty(),
            "{kind:?} right click deletes multi-anchor draft"
        );
        assert_eq!(machine.interaction(), Interaction::Idle);
    }
}

#[test]
fn batch2_third_handle_drag_changes_only_third_anchor_and_body_drag_moves_all_three() {
    for kind in BATCH2_KINDS {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        let anchors = vec![
            fx.point(4.0, fx.mid_price() + 1.0),
            fx.point(14.0, fx.mid_price() - 1.0),
            fx.point(9.0, fx.mid_price() + 2.0),
        ];
        let id = fx.add(kind, &anchors);
        let before = fx.state.overlay(id).expect("parallel overlay").clone();
        let points = overlay_screen_points(
            &fx.series,
            &fx.state.viewport(),
            fx.plot(),
            &fx.scale,
            &before,
        )
        .expect("three handles project");
        assert_eq!(points.len(), 3);
        let dest = fx.screen(fx.point(11.0, fx.mid_price() + 3.0));
        let down = fx.send(&mut machine, mouse_down(points[2], MouseButton::Left));
        assert!(down.consumed);
        assert_eq!(
            machine.interaction(),
            Interaction::DraggingOverlay {
                id,
                anchor: Some(2)
            }
        );
        let mv = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
        assert!(mv.consumed);
        let snapped = fx.snap(dest, kind);
        let overlay = fx.state.overlay(id).expect("overlay");
        assert_point_close(
            overlay.anchors[2],
            snapped,
            "third handle drag updates anchor 2",
        );
        assert_eq!(overlay.anchors[0], before.anchors[0]);
        assert_eq!(overlay.anchors[1], before.anchors[1]);
        let up = fx.send(&mut machine, mouse_up(dest, MouseButton::Left));
        assert!(up.consumed);
        assert_eq!(machine.interaction(), Interaction::Idle);

        // Overall drag from the channel interior / baseline midpoint translates all three anchors.
        let current = fx.state.overlay(id).expect("overlay").clone();
        let points = overlay_screen_points(
            &fx.series,
            &fx.state.viewport(),
            fx.plot(),
            &fx.scale,
            &current,
        )
        .expect("project after handle drag");
        let start = match kind {
            OverlayKind::ParallelChannel => Point {
                x: (points[0].x + points[1].x + points[2].x) / 3.0,
                y: (points[0].y + points[1].y + points[2].y) / 3.0,
            },
            OverlayKind::ParallelStraightLine => Point {
                x: (points[0].x + points[1].x) / 2.0,
                y: (points[0].y + points[1].y) / 2.0,
            },
            other => panic!("not a parallel kind: {other:?}"),
        };
        let moved = Point {
            x: start.x + 20.0,
            y: start.y + 12.0,
        };
        let before = fx.state.overlay(id).expect("overlay").clone();
        let down = fx.send(&mut machine, mouse_down(start, MouseButton::Left));
        assert!(down.consumed, "{kind:?} body drag starts");
        assert_eq!(
            machine.interaction(),
            Interaction::DraggingOverlay { id, anchor: None }
        );
        let mv = fx.send(&mut machine, mouse_move(moved, Some(MouseButton::Left)));
        assert!(mv.consumed);
        let overlay = fx.state.overlay(id).expect("overlay");
        for (index, (old, new)) in before
            .anchors
            .iter()
            .zip(overlay.anchors.iter())
            .enumerate()
        {
            assert!(
                new.time_ms > old.time_ms,
                "{kind:?} anchor {index} moved in time"
            );
            assert!(
                new.price < old.price,
                "{kind:?} anchor {index} moved down in price"
            );
        }
        let _ = fx.send(&mut machine, mouse_up(moved, MouseButton::Left));
        assert_eq!(machine.interaction(), Interaction::Idle);
    }
}

fn appended_points(out: &InputOutcome) -> Vec<(OverlayId, DataPoint)> {
    out.actions
        .iter()
        .filter_map(|action| match *action {
            Action::AppendOverlayAnchor { id, point } => Some((id, point)),
            _ => None,
        })
        .collect()
}

#[test]
fn brush_append_state_action_is_bounded_freehand_only_and_rejects_invalid_or_locked() {
    let mut state = ChartState::new(Viewport::default(), false);
    let a0 = DataPoint {
        time_ms: 10.0,
        price: 20.0,
    };
    let a1 = DataPoint {
        time_ms: 30.0,
        price: 40.0,
    };
    let id = OverlayId(1);
    assert!(state.apply(Action::BeginOverlay {
        id,
        kind: OverlayKind::Brush,
        anchor: a0
    }));
    assert_eq!(state.overlay(id).expect("brush draft").anchors.len(), 1);
    let rev = state.revision();
    assert!(
        !state.apply(Action::AppendOverlayAnchor { id, point: a0 }),
        "duplicate last point rejected"
    );
    assert!(!state.apply(Action::AppendOverlayAnchor {
        id,
        point: DataPoint {
            time_ms: f64::NAN,
            price: 1.0
        }
    }));
    assert!(!state.apply(Action::AppendOverlayAnchor {
        id,
        point: DataPoint {
            time_ms: 1.0,
            price: f64::INFINITY
        }
    }));
    assert_eq!(state.revision(), rev);
    assert!(state.apply(Action::AppendOverlayAnchor { id, point: a1 }));
    assert_eq!(
        state.overlay(id).expect("two points").anchors.as_slice(),
        &[a0, a1]
    );
    assert!(
        !state.apply(Action::AppendOverlayAnchor { id, point: a1 }),
        "consecutive duplicate rejected"
    );
    let mut next = 0usize;
    while state.overlay(id).expect("brush").anchors.len() < klinegp_core::OVERLAY_BRUSH_MAX_ANCHORS
    {
        let point = DataPoint {
            time_ms: 100.0 + next as f64,
            price: 200.0 + next as f64 * 0.5,
        };
        assert!(
            state.apply(Action::AppendOverlayAnchor { id, point }),
            "append sample {next}"
        );
        next += 1;
    }
    let toolong = DataPoint {
        time_ms: 9_000.0,
        price: 9_000.0,
    };
    let rev = state.revision();
    assert!(
        !state.apply(Action::AppendOverlayAnchor { id, point: toolong }),
        "1025th sample rejected"
    );
    assert_eq!(state.revision(), rev);
    let brush = state.overlay(id).expect("brush");
    assert_eq!(brush.anchors.len(), 1024);
    assert_eq!(brush.validate(), Ok(()));
    assert_eq!(state.selected_overlay(), Some(id));
    let last = 1023usize;
    let replacement = DataPoint {
        time_ms: 777.0,
        price: 888.0,
    };
    assert!(state.apply(Action::UpdateOverlayAnchor {
        id,
        index: last as u16,
        point: replacement
    }));
    assert_eq!(state.overlay(id).expect("brush").anchors[last], replacement);
    assert!(!state.apply(Action::UpdateOverlayAnchor {
        id,
        index: 1024,
        point: toolong
    }));
    assert!(state.apply(Action::SetOverlayLocked { id, locked: true }));
    let rev = state.revision();
    assert!(
        !state.apply(Action::AppendOverlayAnchor { id, point: toolong }),
        "locked brush rejects append"
    );
    assert!(!state.apply(Action::UpdateOverlayAnchor {
        id,
        index: 0,
        point: a1
    }));
    assert!(!state.apply(Action::DeleteOverlay(id)));
    assert_eq!(state.revision(), rev);
    assert_eq!(state.overlay(id).expect("locked brush").anchors.len(), 1024);

    let mut fixed = ChartState::new(Viewport::default(), false);
    let trend = OverlayId(2);
    assert!(fixed.apply(Action::BeginOverlay {
        id: trend,
        kind: OverlayKind::TrendLine,
        anchor: a0
    }));
    assert!(
        !fixed.apply(Action::AppendOverlayAnchor {
            id: trend,
            point: a1
        }),
        "append is brush only"
    );
    assert!(
        !fixed.apply(Action::AppendOverlayAnchor {
            id: OverlayId(99),
            point: a1
        }),
        "missing id rejected"
    );
}

#[test]
fn brush_click_without_drag_discards_draft_and_escape_or_right_click_cancels_stroke() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let p0 = fx.screen(fx.point(4.0, fx.mid_price()));
    let p1 = fx.screen(fx.point(8.0, fx.mid_price() + 1.0));
    let p2 = fx.screen(fx.point(12.0, fx.mid_price() - 1.0));
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::Brush)))
    );
    let down = fx.send(&mut machine, mouse_down(p0, MouseButton::Left));
    assert!(down.consumed);
    let (id, kind, first) = begin_action(&down).expect("BeginOverlay");
    assert_eq!(kind, OverlayKind::Brush);
    assert_eq!(first, fx.snap(p0, OverlayKind::Brush));
    assert_eq!(
        machine.interaction(),
        Interaction::DrawingOverlay { id, step: 1 }
    );
    assert_eq!(fx.state.overlay(id).expect("draft").anchors.len(), 1);
    assert_eq!(fx.state.active_overlay_tool(), None);
    assert_eq!(fx.state.selected_overlay(), Some(id));
    let up = fx.send(&mut machine, mouse_up(p0, MouseButton::Left));
    assert!(up.consumed, "brush mouse up always closes its session");
    assert_eq!(
        up.actions,
        vec![Action::DeleteOverlay(id)],
        "stationary click leaves no one-point overlay"
    );
    assert!(fx.state.overlays().is_empty());
    assert_eq!(fx.state.selected_overlay(), None);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());

    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::Brush)))
    );
    let down = fx.send(&mut machine, mouse_down(p0, MouseButton::Left));
    let (esc_id, _, _) = begin_action(&down).expect("BeginOverlay esc");
    let mv = fx.send(&mut machine, mouse_move(p1, Some(MouseButton::Left)));
    assert_eq!(appended_points(&mv).len(), 1);
    assert_eq!(fx.state.overlay(esc_id).expect("stroke").anchors.len(), 2);
    let esc = fx.send(&mut machine, key(Key::Escape));
    assert!(esc.consumed);
    assert!(
        fx.state.overlays().is_empty(),
        "Escape deletes the unfinished stroke"
    );
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert_eq!(fx.state.active_overlay_tool(), None);

    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::Brush)))
    );
    let down = fx.send(&mut machine, mouse_down(p0, MouseButton::Left));
    let (right_id, _, _) = begin_action(&down).expect("BeginOverlay right");
    let mv = fx.send(&mut machine, mouse_move(p1, Some(MouseButton::Left)));
    assert_eq!(appended_points(&mv).len(), 1);
    let right = fx.send(&mut machine, mouse_down(p2, MouseButton::Right));
    assert!(right.consumed);
    assert_eq!(right.actions, vec![Action::DeleteOverlay(right_id)]);
    assert!(fx.state.overlays().is_empty());
    assert_eq!(machine.interaction(), Interaction::Idle);
}

#[test]
fn brush_press_drag_appends_raw_samples_and_release_finishes_single_overlay() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let p0 = fx.screen(fx.point(4.0, fx.mid_price()));
    let p1 = fx.screen(fx.point(6.0, fx.mid_price() + 0.8));
    let p2 = fx.screen(fx.point(9.0, fx.mid_price() - 0.4));
    let p3 = fx.screen(fx.point(12.0, fx.mid_price() + 1.2));
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::Brush)))
    );
    let down = fx.send(&mut machine, mouse_down(p0, MouseButton::Left));
    let (id, kind, first) = begin_action(&down).expect("BeginOverlay");
    assert_eq!(kind, OverlayKind::Brush);
    assert_eq!(first, fx.snap(p0, OverlayKind::Brush));
    assert_eq!(
        fx.state.overlay(id).expect("draft").anchors.as_slice(),
        &[first]
    );
    assert_eq!(
        machine.interaction(),
        Interaction::DrawingOverlay { id, step: 1 }
    );

    let hover = fx.send(&mut machine, mouse_move(p1, None));
    assert!(hover.consumed);
    assert!(hover.actions.is_empty(), "hover does not ink the brush");
    assert_eq!(fx.state.overlay(id).expect("draft").anchors.len(), 1);

    let mv = fx.send(&mut machine, mouse_move(p1, Some(MouseButton::Left)));
    assert!(mv.consumed);
    assert_eq!(
        appended_points(&mv),
        vec![(id, fx.snap(p1, OverlayKind::Brush))],
        "append one raw sample"
    );
    assert!(
        mv.actions
            .iter()
            .all(|action| matches!(action, Action::AppendOverlayAnchor { .. }))
    );
    assert_eq!(fx.state.overlay(id).expect("stroke").anchors.len(), 2);
    assert_eq!(
        machine.interaction(),
        Interaction::DrawingOverlay { id, step: 1 }
    );

    let dup = fx.send(&mut machine, mouse_move(p1, Some(MouseButton::Left)));
    assert!(dup.consumed);
    assert!(
        dup.actions.is_empty(),
        "same snapped sample is not appended twice"
    );
    let outside_pos = Point {
        x: fx.plot().right() + 8.0,
        y: p1.y,
    };
    assert!(outside_pos.x.is_finite() && outside_pos.y.is_finite());
    let outside = fx.send(
        &mut machine,
        mouse_move(outside_pos, Some(MouseButton::Left)),
    );
    assert!(outside.consumed);
    assert!(
        outside.actions.is_empty(),
        "samples outside the plot are ignored"
    );
    let right_pressed = fx.send(&mut machine, mouse_move(p2, Some(MouseButton::Right)));
    assert!(right_pressed.consumed);
    assert!(
        right_pressed.actions.is_empty(),
        "right pressed motion never appends"
    );
    assert_eq!(fx.state.overlay(id).expect("stroke").anchors.len(), 2);

    let mv2 = fx.send(&mut machine, mouse_move(p2, Some(MouseButton::Left)));
    assert_eq!(
        appended_points(&mv2),
        vec![(id, fx.snap(p2, OverlayKind::Brush))]
    );
    assert_eq!(fx.state.overlay(id).expect("stroke").anchors.len(), 3);
    let up = fx.send(&mut machine, mouse_up(p3, MouseButton::Left));
    assert!(up.consumed);
    assert_eq!(
        appended_points(&up),
        vec![(id, fx.snap(p3, OverlayKind::Brush))],
        "release adds the final sample"
    );
    let overlay = fx.state.overlay(id).expect("finished stroke");
    assert_eq!(overlay.kind, OverlayKind::Brush);
    assert_eq!(overlay.anchors.len(), 4);
    assert_eq!(fx.state.overlays().len(), 1, "the stroke stays one overlay");
    assert_eq!(fx.state.selected_overlay(), Some(id));
    assert_eq!(fx.state.active_overlay_tool(), None);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(!machine.has_active_pointer_session());
    let after = fx.send(&mut machine, mouse_up(p3, MouseButton::Left));
    assert!(!after.consumed);
    assert!(after.actions.is_empty());
    assert_eq!(
        fx.state.overlay(id).expect("finished stroke").anchors.len(),
        4
    );
}

#[test]
fn brush_overall_drag_updates_and_restores_more_than_256_anchors() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let mid = fx.mid_price();
    let anchors: Vec<DataPoint> = (0..300usize)
        .map(|i| {
            let x = 2.0 + i as f64 * 14.0 / 299.0;
            let wave = ((i % 13) as f64 - 6.0) * 0.08;
            fx.point(x, mid + wave)
        })
        .collect();
    let id = fx.add(OverlayKind::Brush, &anchors);
    let original = fx.state.overlay(id).expect("brush").anchors.clone();
    let start_anchor = fx.screen(original[0]);
    let next_anchor = fx.screen(original[1]);
    let start = Point {
        x: (start_anchor.x + next_anchor.x) / 2.0,
        y: (start_anchor.y + next_anchor.y) / 2.0,
    };
    let dest = Point {
        x: start.x + 12.0,
        y: start.y - 9.0,
    };
    let viewport = fx.state.viewport();
    let delta_index =
        x_to_index(&viewport, dest.x, fx.plot()) - x_to_index(&viewport, start.x, fx.plot());
    let delta_price =
        y_to_price(&fx.scale, dest.y, fx.plot()) - y_to_price(&fx.scale, start.y, fx.plot());
    assert!(delta_index > 0.0 && delta_price > 0.0);
    let down = fx.send(&mut machine, mouse_down(start, MouseButton::Left));
    assert!(down.consumed);
    assert!(
        down.actions.is_empty(),
        "pressing selected brush body begins drag without handle edits"
    );
    assert_eq!(
        machine.interaction(),
        Interaction::DraggingOverlay { id, anchor: None }
    );
    let mv = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
    assert!(mv.consumed);
    assert_eq!(
        mv.actions.len(),
        300,
        "every brush anchor receives an update"
    );
    let moved = fx.state.overlay(id).expect("dragged brush").anchors.clone();
    assert_eq!(moved.len(), 300);
    for (index, (before, after)) in original.iter().zip(moved.iter()).enumerate() {
        let original_index = fx
            .series
            .time_to_float_index(before.time_ms)
            .expect("anchor index");
        let expected = DataPoint {
            time_ms: fx
                .series
                .float_index_to_time(original_index + delta_index)
                .expect("translated time"),
            price: before.price + delta_price,
        };
        assert_point_close(*after, expected, &format!("brush anchor {index}"));
        assert!(after.time_ms > before.time_ms, "anchor {index} moved right");
        assert!(after.price > before.price, "anchor {index} moved up");
    }
    assert_ne!(moved[255], original[255]);
    assert_ne!(moved[256], original[256], "index 256 must not wrap as u8");
    assert_ne!(moved[299], original[299]);
    let esc = fx.send(&mut machine, key(Key::Escape));
    assert!(esc.consumed);
    assert_eq!(
        fx.state.overlay(id).expect("restored brush").anchors,
        original
    );
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert_eq!(fx.state.selected_overlay(), Some(id));
}

#[test]
fn state_set_overlay_text_is_atomic_preserves_selection_and_tool_and_respects_lock_kind() {
    let mut state = ChartState::new(Viewport::default(), false);
    let id = OverlayId(1);
    let anchor = DataPoint {
        time_ms: 1_000.0,
        price: 20.0,
    };
    assert!(state.apply(Action::BeginOverlay {
        id,
        kind: OverlayKind::SimpleAnnotation,
        anchor
    }));
    assert_eq!(state.selected_overlay(), Some(id));
    assert_eq!(state.active_overlay_tool(), None);
    assert_eq!(
        state.overlay(id).expect("annotation").text.as_deref(),
        Some("Text")
    );
    let rev = state.revision();
    assert!(state.set_overlay_text(id, "盘前高点 A1"));
    assert_eq!(state.revision(), rev + 1);
    assert_eq!(
        state.overlay(id).expect("annotation").text.as_deref(),
        Some("盘前高点 A1")
    );
    assert_eq!(
        state.selected_overlay(),
        Some(id),
        "text edit keeps selection"
    );
    assert_eq!(state.active_overlay_tool(), None);

    let rev = state.revision();
    assert!(
        !state.set_overlay_text(id, "盘前高点 A1"),
        "same text is a no-op"
    );
    assert_eq!(state.revision(), rev);
    for bad in ["", "   ", "a\nb", "a\tb", "a\rb"] {
        assert!(!state.set_overlay_text(id, bad), "rejects {bad:?}");
        assert_eq!(state.revision(), rev, "invalid text never bumps revision");
        assert_eq!(
            state.overlay(id).expect("unchanged").text.as_deref(),
            Some("盘前高点 A1")
        );
    }
    let too_long = "字".repeat(klinegp_core::OVERLAY_TEXT_MAX_CHARS + 1);
    assert!(!state.set_overlay_text(id, too_long));
    assert_eq!(state.revision(), rev);
    assert_eq!(state.selected_overlay(), Some(id));
    assert_eq!(
        state.overlay(id).expect("unchanged").text.as_deref(),
        Some("盘前高点 A1")
    );

    assert!(state.apply(Action::SetOverlayLocked { id, locked: true }));
    let rev = state.revision();
    assert!(!state.set_overlay_text(id, "锁定后不可改"));
    assert_eq!(state.revision(), rev);
    assert_eq!(
        state.overlay(id).expect("locked").text.as_deref(),
        Some("盘前高点 A1")
    );
    assert!(state.apply(Action::SetOverlayLocked { id, locked: false }));
    assert!(state.apply(Action::SetOverlayTool(Some(OverlayKind::SimpleTag))));
    assert_eq!(state.selected_overlay(), None);
    assert_eq!(state.active_overlay_tool(), Some(OverlayKind::SimpleTag));
    let rev = state.revision();
    assert!(state.set_overlay_text(id, "突破"));
    assert_eq!(state.revision(), rev + 1);
    assert_eq!(
        state.overlay(id).expect("active edit").text.as_deref(),
        Some("突破")
    );
    assert_eq!(
        state.selected_overlay(),
        None,
        "active tool mode stays without selection"
    );
    assert_eq!(
        state.active_overlay_tool(),
        Some(OverlayKind::SimpleTag),
        "text edit does not cancel the tool"
    );

    let trend = OverlayId(2);
    assert!(state.apply(Action::BeginOverlay {
        id: trend,
        kind: OverlayKind::TrendLine,
        anchor
    }));
    let rev = state.revision();
    assert!(
        !state.set_overlay_text(trend, "not allowed"),
        "non-text overlay rejects text"
    );
    assert!(!state.set_overlay_text(OverlayId(99), "missing"));
    assert_eq!(state.revision(), rev);
    assert_eq!(state.overlay(trend).expect("trend").text, None);
    let tag = OverlayId(3);
    assert!(state.apply(Action::BeginOverlay {
        id: tag,
        kind: OverlayKind::SimpleTag,
        anchor
    }));
    assert_eq!(
        state.overlay(tag).expect("tag").text.as_deref(),
        Some("Text")
    );
    assert!(state.set_overlay_text(tag, "压力位"));
    assert_eq!(
        state.overlay(tag).expect("tag").text.as_deref(),
        Some("压力位")
    );
    assert_eq!(state.selected_overlay(), Some(tag));
}

#[test]
fn text_overlays_draw_with_one_click_and_handle_or_body_drag_keep_text() {
    for kind in [OverlayKind::SimpleAnnotation, OverlayKind::SimpleTag] {
        let mut fx = Fx::new();
        let mut machine = InteractionMachine::new();
        let p0 = fx.screen(fx.point(4.0, fx.mid_price()));
        let dest = fx.screen(fx.point(8.0, fx.mid_price() + 1.0));
        assert!(fx.state.apply(Action::SetOverlayTool(Some(kind))));
        let down = fx.send(&mut machine, mouse_down(p0, MouseButton::Left));
        assert!(down.consumed, "{kind:?} one click creates a text overlay");
        let (id, got_kind, first) = begin_action(&down).expect("BeginOverlay");
        assert_eq!((id, got_kind), (OverlayId(1), kind));
        assert_eq!(first, fx.snap(p0, kind));
        let created = fx.state.overlay(id).expect("created text overlay");
        assert_eq!(created.anchors.as_slice(), &[first]);
        assert_eq!(created.text.as_deref(), Some("Text"));
        assert_eq!(fx.state.overlays().len(), 1);
        assert_eq!(fx.state.selected_overlay(), Some(id));
        assert_eq!(fx.state.active_overlay_tool(), None);
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert!(!machine.has_active_pointer_session());
        let up = fx.send(&mut machine, mouse_up(p0, MouseButton::Left));
        assert!(!up.consumed);
        assert!(up.actions.is_empty());
        assert_eq!(
            fx.state.overlay(id).expect("finished").text.as_deref(),
            Some("Text")
        );

        // 单锚点手柄拖动：锚点吸附更新，文本和类型不变。
        let before = fx.state.overlay(id).expect("before handle drag").clone();
        let points = overlay_screen_points(
            &fx.series,
            &fx.state.viewport(),
            fx.plot(),
            &fx.scale,
            &before,
        )
        .expect("text anchor projects");
        assert_eq!(points.len(), 1);
        let hd = fx.send(&mut machine, mouse_down(points[0], MouseButton::Left));
        assert!(hd.consumed);
        assert_eq!(
            machine.interaction(),
            Interaction::DraggingOverlay {
                id,
                anchor: Some(0)
            }
        );
        let hm = fx.send(&mut machine, mouse_move(dest, Some(MouseButton::Left)));
        assert!(hm.consumed);
        let after_handle = fx.state.overlay(id).expect("after handle drag").clone();
        assert_point_close(
            after_handle.anchors[0],
            fx.snap(dest, kind),
            &format!("{kind:?} snapped text anchor"),
        );
        assert_eq!(after_handle.text, before.text);
        assert_eq!(after_handle.kind, kind);
        let hu = fx.send(&mut machine, mouse_up(dest, MouseButton::Left));
        assert!(hu.consumed);
        assert_eq!(machine.interaction(), Interaction::Idle);

        // 文本盒本体整体拖动：即使 shift 出较大位移，锚点时间与价格一起平移。
        let anchor_screen = fx.screen(after_handle.anchors[0]);
        let body = Point {
            x: anchor_screen.x + 30.0,
            y: anchor_screen.y,
        };
        assert!(
            body.x < fx.plot().right() && body.y > fx.plot().top() && body.y < fx.plot().bottom()
        );
        let before_body = fx.state.overlay(id).expect("before body drag").clone();
        let bd = fx.send(&mut machine, mouse_down(body, MouseButton::Left));
        assert!(bd.consumed, "{kind:?} text box is a body hit");
        assert_eq!(
            machine.interaction(),
            Interaction::DraggingOverlay { id, anchor: None }
        );
        let target = Point {
            x: body.x + 20.0,
            y: body.y - 12.0,
        };
        let bm = fx.send(&mut machine, mouse_move(target, Some(MouseButton::Left)));
        assert!(bm.consumed);
        let after_body = fx.state.overlay(id).expect("after body drag").clone();
        assert_eq!(after_body.anchors.len(), 1);
        assert_eq!(after_body.kind, kind);
        assert_eq!(after_body.text, before_body.text);
        assert!(
            after_body.anchors[0].time_ms > before_body.anchors[0].time_ms,
            "{kind:?} moves right"
        );
        assert!(
            after_body.anchors[0].price > before_body.anchors[0].price,
            "{kind:?} moves up"
        );
        let bu = fx.send(&mut machine, mouse_up(target, MouseButton::Left));
        assert!(bu.consumed);
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert_eq!(fx.state.selected_overlay(), Some(id));
        assert_eq!(
            fx.state.overlays().len(),
            1,
            "{kind:?} drag never creates another overlay"
        );
        assert!(fx.state.set_overlay_text(id, "盘前高点"));
        assert_eq!(
            fx.state.overlay(id).expect("edited").text.as_deref(),
            Some("盘前高点")
        );
        assert_eq!(fx.state.selected_overlay(), Some(id));
    }
}

#[test]
fn shift_blank_drag_marquees_and_cancel_keeps_selection() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let mid = fx.mid_price();
    let span = fx.scale.max - fx.scale.min;
    let low = fx.scale.min + span * 0.25;
    let high = fx.scale.min + span * 0.75;
    let a = fx.add(OverlayKind::HorizontalLine, &[fx.point(4.0, mid)]);
    let b = fx.add(OverlayKind::VerticalLine, &[fx.point(10.0, mid)]);
    assert!(fx.state.apply(Action::SelectOverlay(Some(a))));
    fx.state.clear_edit_history();

    let start = fx.screen(fx.point(14.0, low));
    let end = fx.screen(fx.point(6.0, high));
    let plot = fx.plot();
    for point in [start, end] {
        assert!(point.x >= plot.left() && point.x <= plot.right());
        assert!(point.y >= plot.top() && point.y <= plot.bottom());
    }
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let down = fx.send(
        &mut machine,
        InputEvent::MouseDown {
            pos: start,
            button: MouseButton::Left,
            modifiers: shift,
        },
    );
    assert!(down.consumed);
    assert!(matches!(machine.interaction(), Interaction::Marquee { .. }));
    assert_eq!(
        fx.state.selected_overlays(),
        &[a],
        "selection waits for release"
    );

    let moved = fx.send(&mut machine, mouse_move(end, Some(MouseButton::Left)));
    assert!(moved.consumed);
    let rect = machine
        .marquee_rect()
        .expect("marquee rectangle appears after drag");
    assert!((rect.left() - end.x.min(start.x)).abs() < 1e-9);
    assert!((rect.right() - end.x.max(start.x)).abs() < 1e-9);
    assert_eq!(fx.state.selected_overlays(), &[a]);

    let up = fx.send(&mut machine, mouse_up(end, MouseButton::Left));
    assert!(up.consumed);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert_eq!(machine.marquee_rect(), None);
    assert_eq!(fx.state.selected_overlays(), &[a, b]);
    assert_eq!(fx.state.selected_overlay(), Some(b));

    // Shift 点击空白不改变选择。
    let click = fx.screen(fx.point(16.0, low));
    assert!(
        fx.send(
            &mut machine,
            InputEvent::MouseDown {
                pos: click,
                button: MouseButton::Left,
                modifiers: shift,
            },
        )
        .consumed
    );
    assert_eq!(fx.state.selected_overlays(), &[a, b]);
    assert!(
        fx.send(&mut machine, mouse_up(click, MouseButton::Left))
            .consumed
    );
    assert_eq!(fx.state.selected_overlays(), &[a, b]);
    assert_eq!(machine.interaction(), Interaction::Idle);

    // 无 Shift 的空白拖动仍进入平移并改变视口。
    let viewport_before = fx.state.viewport();
    let pan_end = Point {
        x: click.x + 30.0,
        y: click.y,
    };
    assert!(
        fx.send(&mut machine, mouse_down(click, MouseButton::Left))
            .consumed
    );
    let pan = fx.send(&mut machine, mouse_move(pan_end, Some(MouseButton::Left)));
    assert!(pan.consumed);
    assert!(matches!(machine.interaction(), Interaction::Panning { .. }));
    assert_ne!(fx.state.viewport(), viewport_before);
    let _ = fx.send(&mut machine, mouse_up(pan_end, MouseButton::Left));
    assert_eq!(machine.interaction(), Interaction::Idle);

    // 框选期间 Esc、失焦与右键抬起只取消，不改选择。
    assert!(fx.state.select_overlays(&[a, b], Some(a)));
    for cancel_event in [
        key(Key::Escape),
        InputEvent::FocusLost,
        InputEvent::Leave,
        mouse_up(end, MouseButton::Right),
    ] {
        let _ = fx.send(
            &mut machine,
            InputEvent::MouseDown {
                pos: start,
                button: MouseButton::Left,
                modifiers: shift,
            },
        );
        let _ = fx.send(&mut machine, mouse_move(end, Some(MouseButton::Left)));
        assert!(machine.marquee_rect().is_some());
        let outcome = fx.send(&mut machine, cancel_event);
        assert!(outcome.consumed);
        assert_eq!(machine.interaction(), Interaction::Idle);
        assert_eq!(machine.marquee_rect(), None);
        assert_eq!(fx.state.selected_overlays(), &[a, b]);
        assert_eq!(fx.state.selected_overlay(), Some(a));
    }
}

#[test]
fn group_drag_applies_same_delta_to_unlocked_selection_and_cancel_restores() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let span = fx.scale.max - fx.scale.min;
    let low = fx.scale.min + span * 0.3;
    let high = fx.scale.min + span * 0.6;
    let mid = fx.mid_price();
    let a = fx.add(
        OverlayKind::TrendLine,
        &[fx.point(4.0, low), fx.point(8.0, high)],
    );
    let b = fx.add(
        OverlayKind::TrendLine,
        &[fx.point(12.0, low), fx.point(16.0, high)],
    );
    let c = fx.add(OverlayKind::HorizontalLine, &[fx.point(2.0, mid)]);
    assert!(fx.state.apply(Action::SetOverlayLocked {
        id: c,
        locked: true,
    }));
    assert!(fx.state.select_overlays(&[a, b, c], Some(a)));
    fx.state.clear_edit_history();

    let before_a = fx.state.overlay(a).expect("a").clone();
    let before_b = fx.state.overlay(b).expect("b").clone();
    let before_c = fx.state.overlay(c).expect("c").clone();
    let start = fx.screen(before_a.anchors[0]);
    let end = Point {
        x: start.x + 30.0,
        y: start.y - 15.0,
    };
    let down = fx.send(&mut machine, mouse_down(start, MouseButton::Left));
    assert!(down.consumed);
    assert_eq!(
        machine.interaction(),
        Interaction::DraggingOverlay {
            id: a,
            anchor: None,
        }
    );
    assert_eq!(fx.state.selected_overlays(), &[a, b, c]);
    let moved = fx.send(&mut machine, mouse_move(end, Some(MouseButton::Left)));
    assert!(moved.consumed);
    let after_a = fx.state.overlay(a).expect("a").clone();
    let after_b = fx.state.overlay(b).expect("b").clone();
    let after_c = fx.state.overlay(c).expect("c").clone();
    let dt = after_a.anchors[0].time_ms - before_a.anchors[0].time_ms;
    let dp = after_a.anchors[0].price - before_a.anchors[0].price;
    assert!(dt > 0.0 && dp > 0.0, "drag right/up moves both dimensions");
    for overlay in [&after_a, &after_b] {
        let originals = if overlay.id == a {
            &before_a.anchors
        } else {
            &before_b.anchors
        };
        for (index, (before, after)) in originals.iter().zip(overlay.anchors.iter()).enumerate() {
            let time_delta = after.time_ms - before.time_ms;
            assert!(
                (time_delta - dt).abs() < 1e-2,
                "anchor {index} shares time delta"
            );
            assert!(
                ((after.price - before.price) - dp).abs() < 1e-9,
                "anchor {index} shares price delta"
            );
        }
    }
    assert_eq!(after_c, before_c, "locked selected objects never move");
    let up = fx.send(&mut machine, mouse_up(end, MouseButton::Left));
    assert!(up.consumed);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert_eq!(fx.state.selected_overlays(), &[a, b, c]);
    assert_eq!(fx.state.selected_overlay(), Some(a));

    // 取消第二次成组拖动：所有对象恢复到本次按下前。
    let before_cancel_a = fx.state.overlay(a).expect("a").clone();
    let before_cancel_b = fx.state.overlay(b).expect("b").clone();
    let start2 = fx.screen(before_cancel_a.anchors[0]);
    let end2 = Point {
        x: start2.x + 20.0,
        y: start2.y - 10.0,
    };
    assert!(
        fx.send(&mut machine, mouse_down(start2, MouseButton::Left))
            .consumed
    );
    let _ = fx.send(&mut machine, mouse_move(end2, Some(MouseButton::Left)));
    assert_ne!(
        fx.state.overlay(a).expect("a").anchors,
        before_cancel_a.anchors
    );
    assert!(fx.send(&mut machine, key(Key::Escape)).consumed);
    assert_eq!(fx.state.overlay(a).expect("a"), &before_cancel_a);
    assert_eq!(fx.state.overlay(b).expect("b"), &before_cancel_b);
    assert_eq!(fx.state.selected_overlays(), &[a, b, c]);
    assert_eq!(machine.interaction(), Interaction::Idle);
}

#[test]
fn group_drag_uses_primary_anchor_and_clamps_snapped_vertical_time() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let mid = fx.mid_price();
    let a = fx.add(OverlayKind::VerticalLine, &[fx.point(5.0, mid)]);
    let b = fx.add(OverlayKind::VerticalLine, &[fx.point(10.0, mid)]);
    assert!(fx.state.select_overlays(&[a, b], Some(a)));
    let before_a = fx.state.overlay(a).expect("a").clone();
    let before_b = fx.state.overlay(b).expect("b").clone();
    let start = fx.screen(before_a.anchors[0]);
    let end = Point {
        x: fx.plot().right() - 1.0,
        y: start.y,
    };
    assert!(
        fx.send(&mut machine, mouse_down(start, MouseButton::Left))
            .consumed
    );
    assert!(
        fx.send(&mut machine, mouse_move(end, Some(MouseButton::Left)))
            .consumed
    );
    let after_a = fx.state.overlay(a).expect("a").clone();
    let after_b = fx.state.overlay(b).expect("b").clone();
    let last_index = (COUNT - 1) as f64;
    let expected_primary_time = fx
        .series
        .float_index_to_time(last_index)
        .expect("last bar time");
    assert!((after_a.anchors[0].time_ms - expected_primary_time).abs() < 1e-6);
    let dt = expected_primary_time - before_a.anchors[0].time_ms;
    assert!((after_b.anchors[0].time_ms - (before_b.anchors[0].time_ms + dt)).abs() < 1e-6);
    assert_eq!(after_a.anchors[0].price, before_a.anchors[0].price);
    assert_eq!(after_b.anchors[0].price, before_b.anchors[0].price);
    let _ = fx.send(&mut machine, mouse_up(end, MouseButton::Left));
}

#[test]
fn marquee_does_not_preempt_active_drawing_tool() {
    let mut fx = Fx::new();
    let mut machine = InteractionMachine::new();
    let plot = fx.plot();
    let pos = Point {
        x: plot.left() + plot.width * 0.5,
        y: plot.top() + plot.height * 0.5,
    };
    assert!(
        fx.state
            .apply(Action::SetOverlayTool(Some(OverlayKind::TrendLine)))
    );
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let down = fx.send(
        &mut machine,
        InputEvent::MouseDown {
            pos,
            button: MouseButton::Left,
            modifiers: shift,
        },
    );
    assert!(down.consumed);
    assert!(matches!(
        machine.interaction(),
        Interaction::DrawingOverlay { .. }
    ));
    assert_eq!(machine.marquee_rect(), None);
    assert_eq!(fx.state.overlays().len(), 1);
    let escape = fx.send(&mut machine, key(Key::Escape));
    assert!(escape.consumed);
    assert_eq!(machine.interaction(), Interaction::Idle);
    assert!(fx.state.overlays().is_empty());
}
