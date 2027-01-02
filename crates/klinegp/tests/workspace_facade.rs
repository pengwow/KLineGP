//! 门面 crate 重导出检查：workspace 类型与函数可从 `klinegp` 直接导入。

use klinegp::{
    ChartStyle, DisplayOptions, Overlay, RestoreOptions, RestoreReport, RestoreStrategy,
    ThemeOverrides, TimeZoneOffset, WORKSPACE_FORMAT_VERSION, WORKSPACE_OVERLAY_FORMAT_VERSION,
    WorkspaceEnvelope, WorkspaceError, WorkspaceOverlays, WorkspaceTimeZone, apply_workspace,
    capture_workspace, deserialize_overlays, deserialize_workspace, serialize_overlays,
    serialize_workspace,
};

fn minimal_envelope() -> WorkspaceEnvelope {
    WorkspaceEnvelope {
        version: WORKSPACE_FORMAT_VERSION,
        overlays: WorkspaceOverlays {
            version: WORKSPACE_OVERLAY_FORMAT_VERSION,
            overlays: Vec::new(),
        },
        indicators: Vec::new(),
        panes: Vec::new(),
        chart_style: ChartStyle::default(),
        display: DisplayOptions::default(),
        time_zone: WorkspaceTimeZone::Fixed(TimeZoneOffset::UTC),
        theme_overrides: ThemeOverrides::default(),
    }
}

#[test]
fn minimal_workspace_roundtrips_through_facade() {
    let envelope = minimal_envelope();
    let json = serialize_workspace(&envelope).expect("minimal workspace serializes");
    let restored = deserialize_workspace(&json).expect("serialized workspace parses");
    assert_eq!(restored, envelope);
    assert_eq!(restored.version, WORKSPACE_FORMAT_VERSION);
    assert_eq!(restored.version, 2);
    assert_eq!(
        restored.time_zone,
        WorkspaceTimeZone::Fixed(TimeZoneOffset::UTC)
    );
    assert_eq!(restored.overlays.version, WORKSPACE_OVERLAY_FORMAT_VERSION);
}

#[test]
fn workspace_and_overlay_functions_resolve_from_facade() {
    let options = RestoreOptions::default();
    assert_eq!(options.strategy, RestoreStrategy::Strict);
    let report = RestoreReport {
        skipped_indicators: Vec::new(),
    };
    assert!(report.skipped_indicators.is_empty());
    let _capture = capture_workspace;
    let _apply = apply_workspace;
    let _error: Option<WorkspaceError> = None;

    let json = serialize_overlays(&[]).expect("empty overlay list serializes");
    let restored: Vec<Overlay> = deserialize_overlays(&json).expect("empty overlay list parses");
    assert!(restored.is_empty());
}
