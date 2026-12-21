//! Rust 自定义指标的定义协议、注册表与实例身份。
//!
//! 自定义指标由宿主在编译期实现并注册；注册表属于一个图表会话，不使用全局状态。
//! 计算仍由现有的 `Indicator` / `IndicatorState` 与 `IndicatorRuntime` 完成。

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use smol_str::SmolStr;
use thiserror::Error;

use super::key::{IndicatorKey, IndicatorParams, format_param_value};
use super::runtime::IndicatorRuntime;
use super::{Indicator, OutputSpec};

/// 自定义指标的稳定定义 id（同一注册表内唯一，例如 `acme.vwap-band`）。
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IndicatorDefId(SmolStr);

impl IndicatorDefId {
    /// 由字符串构造定义 id；是否可用于注册由 [`IndicatorRegistry::register`] 校验。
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
    /// 由定义 id 与参数构造键；参数合法性由注册表在构建时校验。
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
    /// 同一注册表内已有相同定义 id。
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
        if self.definitions.contains_key(&id) {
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
        self.definitions.insert(id, definition);
        Ok(())
    }

    /// 按定义 id 与参数构建一个自定义指标运行时。
    pub fn build(&self, key: &CustomIndicatorKey) -> Result<IndicatorRuntime, IndicatorBuildError> {
        let definition = self
            .definitions
            .get(&key.definition)
            .ok_or_else(|| IndicatorBuildError::UnknownDefinition(key.definition.clone()))?;
        validate_params(definition.parameters(), &key.params)
            .map_err(IndicatorBuildError::Invalid)?;
        let indicator = definition.build(&key.params).map_err(|error| match error {
            IndicatorBuildError::Invalid(message) => IndicatorBuildError::Invalid(message),
            IndicatorBuildError::UnknownDefinition(id) => {
                IndicatorBuildError::UnknownDefinition(id)
            }
        })?;
        validate_outputs(indicator.outputs()).map_err(IndicatorBuildError::Invalid)?;
        let display_name = custom_display_name(definition.name(), &key.params);
        Ok(IndicatorRuntime::new(
            IndicatorSpec::Custom(key.clone()),
            indicator,
            display_name,
        ))
    }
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
