//! 0.4 共享只读指标目录：一次构建，任意多个 `KLineChartView` 通过 `Arc` 共享。
//!
//! 目录只影响后续新建指标、改参与参数弹窗元数据解析；单个 View 本地注册表
//! （`register_indicator`）里的同名定义仍然优先于目录。

use std::sync::Arc;

use klinegp_core::IndicatorCatalog;

use crate::custom_indicator::channel_definition;
use crate::step_band::step_band_definition;

/// 构建演示共享目录：`CHANNEL`（0.3 自定义指标）与 `STEPBAND`（0.4 Step + Band 输出）。
///
/// 注册阶段会校验定义元数据与输出结构（包括 `Band.other` 的越界/自引用/绘制类型检查），
/// 因此构建失败属于编译期演示定义错误，直接 panic 暴露。
pub fn build_demo_catalog() -> Arc<IndicatorCatalog> {
    let mut builder = IndicatorCatalog::builder();
    builder
        .register(channel_definition())
        .expect("bundled CHANNEL definition must be valid");
    builder
        .register(step_band_definition())
        .expect("bundled STEPBAND definition must be valid");
    Arc::new(builder.build())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::custom_indicator::CHANNEL_DEFINITION_ID;
    use crate::step_band::STEP_BAND_DEFINITION_ID;
    use klinegp_core::{CustomIndicatorKey, IndicatorDefId};

    #[test]
    fn catalog_registers_both_demo_indicators_and_builds_instances() {
        let catalog = build_demo_catalog();
        assert_eq!(catalog.len(), 2);
        assert!(!catalog.is_empty());
        let channel_id = IndicatorDefId::new(CHANNEL_DEFINITION_ID);
        let step_band_id = IndicatorDefId::new(STEP_BAND_DEFINITION_ID);
        assert!(catalog.get(&channel_id).is_some());
        assert!(catalog.get(&step_band_id).is_some());

        let channel = catalog
            .build(&CustomIndicatorKey::new(CHANNEL_DEFINITION_ID, [20.0]))
            .expect("catalog builds CHANNEL");
        assert_eq!(channel.outputs().len(), 3);
        let step_band = catalog
            .build(&CustomIndicatorKey::new(STEP_BAND_DEFINITION_ID, [20.0]))
            .expect("catalog builds STEPBAND");
        assert_eq!(step_band.outputs().len(), 2);
    }
}
