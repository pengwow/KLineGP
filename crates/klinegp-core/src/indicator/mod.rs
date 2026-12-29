//! 指标引擎：参数键与校验、27 个内置指标、编译期 Rust 自定义指标、增量运行时、指标集合与参数弹窗状态。

pub mod blocks;
pub mod builtins;
pub mod dialog;
mod extended;
mod extended_ref;
pub mod extension;
pub mod key;
pub mod runtime;
pub mod set;
pub mod snapshot;
pub mod trait_def;

pub use blocks::{OUTPUT_BLOCK_SIZE, OutputBlocks};
pub use builtins::create_indicator;
pub use dialog::{DialogKeyOutcome, ParamDialog};
pub use extension::{
    CustomIndicatorKey, IndicatorBuildError, IndicatorCatalog, IndicatorCatalogBuilder,
    IndicatorDefId, IndicatorDefinition, IndicatorDefinitionError, IndicatorParamSpec,
    IndicatorRegistry, IndicatorSpec,
};
pub use key::{IndicatorKey, IndicatorKind, IndicatorParamError, IndicatorParams};
pub use runtime::{IndicatorRuntime, SyncStats};
pub use set::{
    IndicatorBinding, IndicatorEntry, IndicatorOutputStyle, IndicatorSet, MAX_INDICATOR_LINE_WIDTH,
    MIN_INDICATOR_LINE_WIDTH, default_analysis_indicators,
};
pub use snapshot::{IndicatorOutputSnapshot, IndicatorSnapshot, IndicatorSnapshotSpec};
pub use trait_def::{Indicator, IndicatorState, OutputColor, OutputDraw, OutputId, OutputSpec};

/// 指标实例 id（不透明 u32，由 `IndicatorSet` 分配/引用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IndicatorId(pub u32);
