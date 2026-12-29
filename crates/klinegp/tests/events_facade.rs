//! 门面 crate 重导出检查：事件类型与 `ViewportActionKind` 可从 `klinegp` 直接导入。

use klinegp::{
    Bar, ChartEvent, ChartLayout, CustomHotkeyBinding, HotkeyBindingError, PaneId, Viewport,
    ViewportActionKind,
};

#[test]
fn facade_exposes_new_event_variants_and_viewport_action_kind() {
    let key = klinegp::HotkeyKey::Character('k');
    let modifiers = klinegp::Modifiers::default();
    let custom_binding = CustomHotkeyBinding::new("my-action", key, modifiers)
        .expect("non-empty custom hotkey id is valid");
    assert_eq!(custom_binding.id.as_str(), "my-action");
    assert_eq!(custom_binding.key, key);
    assert_eq!(custom_binding.modifiers, modifiers);
    assert_eq!(
        CustomHotkeyBinding::new("  ", key, modifiers),
        Err(HotkeyBindingError::EmptyId)
    );

    let layout = ChartLayout::single_main();
    let bar = Bar {
        ts: 1_704_067_200_000,
        open: 100.0,
        high: 102.0,
        low: 99.0,
        close: 101.0,
        volume: 1234.0,
    };
    let viewport = Viewport {
        right: 42.0,
        bar_width: 8.0,
        right_padding_ratio: 0.08,
    };
    let events = vec![
        ChartEvent::PanesChanged {
            panes: layout.panes.clone(),
            maximized: Some(PaneId(0)),
        },
        ChartEvent::ViewportAction {
            pane: PaneId(0),
            kind: ViewportActionKind::Zoom,
            viewport,
        },
        ChartEvent::CandleBarClicked {
            pane: PaneId(0),
            data_index: 3,
            bar,
        },
        ChartEvent::PaneDividerDragged {
            divider_index: 0,
            left: PaneId(0),
            right: PaneId(1),
        },
        ChartEvent::CustomHotkey {
            id: "my-action".into(),
        },
    ];

    for event in &events {
        let cloned = event.clone();
        assert_eq!(&cloned, event, "new event variants are Clone + PartialEq");
    }

    let zoom = ViewportActionKind::Zoom;
    let copied = zoom;
    assert_eq!(zoom, copied, "ViewportActionKind is Copy + PartialEq");
    assert_ne!(ViewportActionKind::Zoom, ViewportActionKind::Scroll);
}
