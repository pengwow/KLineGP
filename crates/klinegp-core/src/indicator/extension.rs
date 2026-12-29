//! Rust 自定义指标的定义协议、注册表与实例身份。
//!
//! 自定义指标由宿主在编译期实现并注册；注册表属于一个图表会话，不使用全局状态。
//! 计算仍由现有的 `Indicator` / `IndicatorState` 与 `IndicatorRuntime` 完成。

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use smol_str::SmolStr;
use thiserror::Error;

use super::key::{IndicatorKey, IndicatorParams, format_param_value};
use super::runtime::IndicatorRuntime;
use super::{Indicator, OutputDraw, OutputSpec};

/// 自定义指标的稳定定义 id（同一注册表或目录内唯一，例如 `acme.vwap-band`）。
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IndicatorDefId(SmolStr);

impl IndicatorDefId {
    /// 由字符串构造定义 id；是否可用于注册由 [`IndicatorRegistry::register`] 或 [`IndicatorCatalogBuilder::register`] 校验。
    pub fn new(id: impl Into<SmolStr>) -> Self {
        Self(id.into())
    }

    /// 定义 id 的字符串形式。
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// 定义 id 的注册合法性：非空、最多 128 字节 ASCII 标识符，允许 `.`、`_`、`-`、`:`。
    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
            && self.0.len() <= 128
            && self.0.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b':')
            })
    }
}

impl fmt::Display for IndicatorDefId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.as_str())
    }
}

impl From<&str> for IndicatorDefId {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for IndicatorDefId {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

/// 自定义指标的实例键：定义 id 加同序数值参数。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CustomIndicatorKey {
    /// 已注册的定义 id。
    pub definition: IndicatorDefId,
    /// 与定义 `parameters()` 一一对应的数值参数。
    pub params: IndicatorParams,
}

impl CustomIndicatorKey {
    /// 由定义 id 与参数构造键；参数合法性由注册表或目录在构建时校验。
    pub fn new(
        definition: impl Into<IndicatorDefId>,
        params: impl IntoIterator<Item = f64>,
    ) -> Self {
        Self {
            definition: definition.into(),
            params: IndicatorParams::new(params),
        }
    }
}

/// 指标实例的身份：内置指标键，或宿主注册的 Rust 自定义指标键。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IndicatorSpec {
    /// 内置的 27 个指标。
    Builtin(IndicatorKey),
    /// 宿主注册的自定义指标。
    Custom(CustomIndicatorKey),
}

impl IndicatorSpec {
    /// 该实例的参数切片。
    pub fn params(&self) -> &IndicatorParams {
        match self {
            Self::Builtin(key) => &key.params,
            Self::Custom(key) => &key.params,
        }
    }

    /// 内置指标键；自定义实例返回 `None`。
    pub fn as_builtin(&self) -> Option<&IndicatorKey> {
        match self {
            Self::Builtin(key) => Some(key),
            Self::Custom(_) => None,
        }
    }

    /// 自定义指标键；内置实例返回 `None`。
    pub fn as_custom(&self) -> Option<&CustomIndicatorKey> {
        match self {
            Self::Builtin(_) => None,
            Self::Custom(key) => Some(key),
        }
    }
}

impl From<IndicatorKey> for IndicatorSpec {
    fn from(key: IndicatorKey) -> Self {
        Self::Builtin(key)
    }
}

/// 自定义指标的一个数值参数描述。标签是编译期静态文本，首版只支持数值输入。
#[derive(Clone, Debug, PartialEq)]
pub struct IndicatorParamSpec {
    /// 参数弹窗中的字段标签。
    pub label: &'static str,
    /// 新建实例时使用的默认值。
    pub default: f64,
    /// 允许的最小值（含）。
    pub min: f64,
    /// 允许的最大值（含）。
    pub max: f64,
    /// 是否要求整数。
    pub integer: bool,
}

impl IndicatorParamSpec {
    /// 构造一个参数描述；`min`/`max`/`default` 的合法性在注册时校验。
    pub const fn new(label: &'static str, default: f64, min: f64, max: f64, integer: bool) -> Self {
        Self {
            label,
            default,
            min,
            max,
            integer,
        }
    }

    /// 构造整数参数描述。
    pub const fn integer(label: &'static str, default: f64, min: f64, max: f64) -> Self {
        Self::new(label, default, min, max, true)
    }

    /// 构造小数参数描述。
    pub const fn decimal(label: &'static str, default: f64, min: f64, max: f64) -> Self {
        Self::new(label, default, min, max, false)
    }

    /// 校验参数元数据自身是否合法。
    fn validate(&self) -> Result<(), String> {
        if self.label.trim().is_empty() {
            return Err("parameter label must not be empty".to_owned());
        }
        if !self.default.is_finite() || !self.min.is_finite() || !self.max.is_finite() {
            return Err(format!(
                "parameter `{}` bounds and default must be finite",
                self.label
            ));
        }
        if self.min > self.max {
            return Err(format!(
                "parameter `{}` has min greater than max",
                self.label
            ));
        }
        if self.default < self.min || self.default > self.max {
            return Err(format!(
                "parameter `{}` default is out of range",
                self.label
            ));
        }
        if self.integer
            && (self.min.fract() != 0.0 || self.max.fract() != 0.0 || self.default.fract() != 0.0)
        {
            return Err(format!(
                "integer parameter `{}` has non-integer metadata",
                self.label
            ));
        }
        Ok(())
    }

    /// 校验一个参数值，错误为可直接显示的参数说明。
    fn validate_value(&self, index: usize, value: f64) -> Result<(), String> {
        if !value.is_finite() {
            return Err(format!(
                "parameter #{} (`{}`) must be finite",
                index + 1,
                self.label
            ));
        }
        if self.integer && value.fract() != 0.0 {
            return Err(format!(
                "parameter #{} (`{}`) must be an integer",
                index + 1,
                self.label
            ));
        }
        if value < self.min || value > self.max {
            return Err(format!(
                "parameter #{} (`{}`) is out of range {}..={}",
                index + 1,
                self.label,
                self.min,
                self.max
            ));
        }
        Ok(())
    }
}

/// 构建自定义指标失败的公开错误。
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum IndicatorBuildError {
    /// 定义 id 未注册。
    #[error("unknown indicator definition `{0}`")]
    UnknownDefinition(IndicatorDefId),
    /// 参数非法，或定义工厂拒绝这组参数。
    #[error("{0}")]
    Invalid(String),
}

impl IndicatorBuildError {
    /// 用一段可显示的错误文本构造失败结果。
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}

/// 注册自定义指标定义失败的公开错误。
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum IndicatorDefinitionError {
    /// 定义元数据或默认参数构建不合法。
    #[error("invalid indicator definition: {0}")]
    Invalid(String),
    /// 同一注册表或目录内已有相同定义 id。
    #[error("indicator definition `{0}` is already registered")]
    Duplicate(IndicatorDefId),
}

/// Rust 自定义指标定义：元数据 + 由同序数值参数构建计算实例的工厂。
///
/// 实现者只需提供一份确定性的增量计算；默认 `Indicator::recompute_all`
/// 会从空状态重放同一实现。若需要独立的数学参考结果，可自行覆盖它。
pub trait IndicatorDefinition: Send + Sync {
    /// 稳定定义 id（例如 `acme.vwap-band`）。
    fn id(&self) -> &str;

    /// 图表图例与参数弹窗使用的基础显示名（不含自动追加的参数）。
    fn name(&self) -> &str;

    /// 数值参数描述；顺序即实例参数顺序。默认无参数。
    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &[]
    }

    /// 按已校验的参数构建计算实例。
    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>;
}

/// 每个图表会话持有的自定义指标定义注册表（不含内置指标）。
#[derive(Default)]
pub struct IndicatorRegistry {
    definitions: BTreeMap<IndicatorDefId, Arc<dyn IndicatorDefinition>>,
}

impl fmt::Debug for IndicatorRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IndicatorRegistry")
            .field("definitions", &self.definitions.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl IndicatorRegistry {
    /// 空注册表；内置指标不在此表中。
    pub fn new() -> Self {
        Self::default()
    }

    /// 已注册定义数量。
    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    /// 是否还没有自定义定义。
    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }

    /// 按定义 id 取已注册定义。
    pub fn definition(&self, id: &IndicatorDefId) -> Option<&Arc<dyn IndicatorDefinition>> {
        self.definitions.get(id)
    }

    /// 注册一个定义；先校验元数据并用默认参数试建，成功后才写入注册表。
    pub fn register(
        &mut self,
        definition: Arc<dyn IndicatorDefinition>,
    ) -> Result<(), IndicatorDefinitionError> {
        let id = validate_new_definition(&self.definitions, definition.as_ref())?;
        self.definitions.insert(id, definition);
        Ok(())
    }

    /// 按定义 id 与参数构建一个自定义指标运行时。
    pub fn build(&self, key: &CustomIndicatorKey) -> Result<IndicatorRuntime, IndicatorBuildError> {
        build_from_map(&self.definitions, key)
    }
}

/// 跨图表实例共享的只读自定义指标目录（不含内置指标）。
///
/// 构建完成后内容不可变，宿主可用 `Arc<IndicatorCatalog>` 在多个图表 View 之间共享同一份
/// 指标库，避免逐个 View 重复注册。定义解析由 View 决定优先级（本地注册表优先、目录兜底）；
/// 替换或清除目录只影响后续新建/参数更新，不会重建已有实例的运行时。
#[derive(Clone, Default)]
pub struct IndicatorCatalog {
    definitions: Arc<BTreeMap<IndicatorDefId, Arc<dyn IndicatorDefinition>>>,
}

impl fmt::Debug for IndicatorCatalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IndicatorCatalog")
            .field("len", &self.definitions.len())
            .field("definitions", &self.definitions.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl IndicatorCatalog {
    /// 创建目录构建器。
    pub fn builder() -> IndicatorCatalogBuilder {
        IndicatorCatalogBuilder::new()
    }

    /// 按定义 id 获取定义；内部使用 `Arc` 共享，返回克隆句柄而不暴露内部 map 借用。
    pub fn get(&self, id: &IndicatorDefId) -> Option<Arc<dyn IndicatorDefinition>> {
        self.definitions.get(id).cloned()
    }

    /// 目录内定义数量。
    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    /// 目录是否为空。
    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }

    /// 按定义 id 字典序（`BTreeMap` 键序）迭代全部定义 id。
    pub fn ids(&self) -> impl Iterator<Item = &IndicatorDefId> {
        self.definitions.keys()
    }

    /// 按定义 id 与参数从目录构建运行时；未注册 id 返回 `UnknownDefinition`。
    pub fn build(&self, key: &CustomIndicatorKey) -> Result<IndicatorRuntime, IndicatorBuildError> {
        build_from_map(&self.definitions, key)
    }
}

/// `IndicatorCatalog` 的分步构建器；全部定义注册成功后再 `build` 成不可变目录。
#[derive(Default)]
pub struct IndicatorCatalogBuilder {
    definitions: BTreeMap<IndicatorDefId, Arc<dyn IndicatorDefinition>>,
}

impl IndicatorCatalogBuilder {
    /// 空构建器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一个定义：复用与 `IndicatorRegistry` 相同的元数据/默认参数/输出校验。
    ///
    /// 校验失败或 id 重复时不写入，已注册的其他定义保持不变。
    pub fn register(
        &mut self,
        definition: Arc<dyn IndicatorDefinition>,
    ) -> Result<(), IndicatorDefinitionError> {
        let id = validate_new_definition(&self.definitions, definition.as_ref())?;
        self.definitions.insert(id, definition);
        Ok(())
    }

    /// 冻结为只读目录；后续修改需重新构建目录并由宿主显式替换。
    pub fn build(self) -> IndicatorCatalog {
        IndicatorCatalog {
            definitions: Arc::new(self.definitions),
        }
    }
}

/// 新定义注册校验：严格按 `id/name 基本校验 → 目标表判重 → 参数/默认值/试建/输出校验` 的顺序执行。
///
/// 判重必须放在默认参数试建之前：既保持注册表既有行为，也避免重复定义触发多余的工厂 `build` 副作用。
/// 成功时返回可直接用于插入的定义 id。
fn validate_new_definition(
    definitions: &BTreeMap<IndicatorDefId, Arc<dyn IndicatorDefinition>>,
    definition: &dyn IndicatorDefinition,
) -> Result<IndicatorDefId, IndicatorDefinitionError> {
    let id = IndicatorDefId::new(definition.id());
    if !id.is_valid() {
        return Err(IndicatorDefinitionError::Invalid(format!(
            "definition id `{id}` must be a non-empty ASCII identifier (max 128 bytes; . _ - : allowed)"
        )));
    }
    if definition.name().trim().is_empty() {
        return Err(IndicatorDefinitionError::Invalid(
            "definition name must not be empty".to_owned(),
        ));
    }
    if definitions.contains_key(&id) {
        return Err(IndicatorDefinitionError::Duplicate(id));
    }
    let specs = definition.parameters();
    for (index, spec) in specs.iter().enumerate() {
        spec.validate().map_err(|reason| {
            IndicatorDefinitionError::Invalid(format!("parameter #{}: {reason}", index + 1))
        })?;
    }
    let defaults = IndicatorParams::new(specs.iter().map(|spec| spec.default));
    validate_params(specs, &defaults).map_err(|error| {
        IndicatorDefinitionError::Invalid(format!("default parameters rejected: {error}"))
    })?;
    let prototype = definition.build(&defaults).map_err(|error| {
        IndicatorDefinitionError::Invalid(format!("default build failed: {error}"))
    })?;
    validate_outputs(prototype.outputs()).map_err(IndicatorDefinitionError::Invalid)?;
    Ok(id)
}

/// 从定义表构建运行时；本地注册表与共享目录共用，保证参数校验与错误文本一致。
fn build_from_map(
    definitions: &BTreeMap<IndicatorDefId, Arc<dyn IndicatorDefinition>>,
    key: &CustomIndicatorKey,
) -> Result<IndicatorRuntime, IndicatorBuildError> {
    let definition = definitions
        .get(&key.definition)
        .ok_or_else(|| IndicatorBuildError::UnknownDefinition(key.definition.clone()))?;
    validate_params(definition.parameters(), &key.params).map_err(IndicatorBuildError::Invalid)?;
    let indicator = definition.build(&key.params)?;
    validate_outputs(indicator.outputs()).map_err(IndicatorBuildError::Invalid)?;
    let display_name = custom_display_name(definition.name(), &key.params);
    Ok(IndicatorRuntime::new(
        IndicatorSpec::Custom(key.clone()),
        indicator,
        display_name,
    ))
}

fn validate_params(specs: &[IndicatorParamSpec], params: &IndicatorParams) -> Result<(), String> {
    if specs.len() != params.len() {
        return Err(format!(
            "expected {} parameters, got {}",
            specs.len(),
            params.len()
        ));
    }
    for (index, (spec, value)) in specs.iter().zip(params.as_slice()).enumerate() {
        spec.validate_value(index, *value)?;
    }
    Ok(())
}

fn validate_outputs(outputs: &[OutputSpec]) -> Result<(), String> {
    if outputs.is_empty() {
        return Err("indicator must declare at least one output".to_owned());
    }
    for (index, output) in outputs.iter().enumerate() {
        if output.id.0 != index {
            return Err(format!("output #{} must have id {index}", index + 1));
        }
        if output.name.trim().is_empty() {
            return Err(format!("output #{} must have a non-empty name", index + 1));
        }
        if let OutputDraw::Band { other } = output.draw {
            // Band 的填充边界必须引用另一条非自引用输出，且对方绘制语义为线（Line/Step），
            // 否则跨输出配对会出现自环、越界或柱/点混合的未定义几何。
            if other.0 >= outputs.len() {
                return Err(format!(
                    "output #{} band other output index {} out of range",
                    index + 1,
                    other.0
                ));
            }
            if other.0 == index {
                return Err(format!(
                    "output #{} band other output must not reference itself",
                    index + 1
                ));
            }
            if !matches!(outputs[other.0].draw, OutputDraw::Line | OutputDraw::Step) {
                return Err(format!(
                    "output #{} band other output must be Line or Step",
                    index + 1
                ));
            }
        }
    }
    for left in 0..outputs.len() {
        for right in (left + 1)..outputs.len() {
            if outputs[left].name == outputs[right].name {
                return Err(format!(
                    "output name `{}` is duplicated",
                    outputs[left].name
                ));
            }
        }
    }
    Ok(())
}

/// 自定义指标显示名：无参数为 `name`，否则与内置指标一致为 `NAME(p1,p2)`。
fn custom_display_name(name: &str, params: &IndicatorParams) -> SmolStr {
    if params.is_empty() {
        return SmolStr::new(name);
    }
    let args = params
        .as_slice()
        .iter()
        .map(|value| format_param_value(*value))
        .collect::<Vec<_>>()
        .join(",");
    SmolStr::new(format!("{name}({args})"))
}
