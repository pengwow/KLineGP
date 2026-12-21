//! 参数弹窗的纯状态机：字段编辑、校验与键盘语义（不依赖 GPUI）。

use super::IndicatorId;
use super::extension::{CustomIndicatorKey, IndicatorParamSpec};
use super::key::{IndicatorKey, IndicatorKind, format_param_value};
use crate::i18n::Locale;
use crate::input::Key;

/// `ParamDialog::key_input` 的处理结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogKeyOutcome {
    /// 该按键未改变任何弹窗状态。
    Ignored,
    /// 字段、焦点或错误状态发生变化，UI 需要重绘。
    Changed,
    /// Enter 确认成功，返回新参数键。
    Submitted(IndicatorKey),
    /// Enter 确认成功，返回新的 Rust 自定义指标参数键（合法性仍由注册表构建校验）。
    SubmittedCustom(CustomIndicatorKey),
    /// Escape 取消弹窗。
    Cancelled,
}

/// 参数弹窗对应的指标身份：内置指标沿用原校验路径，自定义指标由注册表校验参数。
#[derive(Clone, Debug)]
enum DialogSource {
    Builtin(IndicatorKey),
    Custom {
        key: CustomIndicatorKey,
        name: String,
    },
}

/// 参数弹窗状态：指标 id、原 key、各字段文本、焦点与校验错误。
#[derive(Clone, Debug)]
pub struct ParamDialog {
    indicator: IndicatorId,
    source: DialogSource,
    fields: Vec<String>,
    labels: Vec<&'static str>,
    locale: Locale,
    active: Option<usize>,
    error: Option<String>,
}

impl ParamDialog {
    /// 以原 key 的参数文本打开简体中文弹窗；0 参数时 fields 为空、active 为 None。
    pub fn new(indicator: IndicatorId, key: IndicatorKey) -> Self {
        Self::new_with_locale(indicator, key, Locale::ZhCn)
    }

    /// 按指定界面语言打开弹窗；字段文本、焦点与参数校验语义与旧版一致。
    pub fn new_with_locale(indicator: IndicatorId, key: IndicatorKey, locale: Locale) -> Self {
        let fields = key
            .params
            .as_slice()
            .iter()
            .map(|value| format_param_value(*value))
            .collect::<Vec<_>>();
        let active = if fields.is_empty() { None } else { Some(0) };
        let labels = key.kind.param_labels_for(locale).to_vec();
        Self {
            indicator,
            source: DialogSource::Builtin(key),
            fields,
            labels,
            locale,
            active,
            error: None,
        }
    }

    /// 以自定义指标定义提供的名称与参数描述打开弹窗。
    ///
    /// 标签来自编译期静态元数据，不随界面语言变化；标题前缀仍随 locale 变化。
    /// 自定义参数的取值范围和跨参数约束由注册表/定义在确认时校验，弹窗只负责解析输入。
    pub fn new_custom_with_locale(
        indicator: IndicatorId,
        key: CustomIndicatorKey,
        name: &str,
        parameters: &[IndicatorParamSpec],
        locale: Locale,
    ) -> Self {
        let fields = key
            .params
            .as_slice()
            .iter()
            .map(|value| format_param_value(*value))
            .collect::<Vec<_>>();
        let active = if fields.is_empty() { None } else { Some(0) };
        let labels = parameters.iter().map(|spec| spec.label).collect();
        Self {
            indicator,
            source: DialogSource::Custom {
                key,
                name: name.to_owned(),
            },
            fields,
            labels,
            locale,
            active,
            error: None,
        }
    }

    /// 供 view 打开简体中文自定义指标参数弹窗；无参数返回 None。
    pub fn try_new_custom_with_locale(
        indicator: IndicatorId,
        key: CustomIndicatorKey,
        name: &str,
        parameters: &[IndicatorParamSpec],
        locale: Locale,
    ) -> Option<Self> {
        if key.params.is_empty() {
            None
        } else {
            Some(Self::new_custom_with_locale(
                indicator, key, name, parameters, locale,
            ))
        }
    }

    /// 供 view 打开简体中文弹窗：key 无参数（如 VOL）返回 `None`。
    pub fn try_new(indicator: IndicatorId, key: IndicatorKey) -> Option<Self> {
        Self::try_new_with_locale(indicator, key, Locale::ZhCn)
    }

    /// 按指定界面语言打开弹窗；无参数指标返回 `None`。
    pub fn try_new_with_locale(
        indicator: IndicatorId,
        key: IndicatorKey,
        locale: Locale,
    ) -> Option<Self> {
        if key.params.is_empty() {
            None
        } else {
            Some(Self::new_with_locale(indicator, key, locale))
        }
    }

    /// 当前界面语言。
    pub fn locale(&self) -> Locale {
        self.locale
    }

    /// 切换弹窗语言：更新标题与字段标签并清除旧语言错误，保留字段、焦点与原 key。
    /// 相同语言返回 false 且不修改状态。
    pub fn set_locale(&mut self, locale: Locale) -> bool {
        if self.locale == locale {
            return false;
        }
        self.locale = locale;
        if let DialogSource::Builtin(key) = &self.source {
            self.labels = key.kind.param_labels_for(locale).to_vec();
        }
        self.error = None;
        true
    }

    /// 该弹窗对应的指标实例 id。
    pub fn indicator(&self) -> IndicatorId {
        self.indicator
    }

    /// 打开弹窗时的原始内置 key；自定义指标弹窗返回 None。
    pub fn original_key(&self) -> Option<&IndicatorKey> {
        match &self.source {
            DialogSource::Builtin(key) => Some(key),
            DialogSource::Custom { .. } => None,
        }
    }

    /// 打开弹窗时的原始自定义 key；内置指标弹窗返回 None。
    pub fn original_custom_key(&self) -> Option<&CustomIndicatorKey> {
        match &self.source {
            DialogSource::Builtin(_) => None,
            DialogSource::Custom { key, .. } => Some(key),
        }
    }

    /// 内置指标种类；自定义指标弹窗返回 None。
    pub fn kind(&self) -> Option<IndicatorKind> {
        match &self.source {
            DialogSource::Builtin(key) => Some(key.kind),
            DialogSource::Custom { .. } => None,
        }
    }

    /// 弹窗标题：中文为 `指标参数 · MACD`，英文为 `Indicator Settings · MACD`。
    pub fn title(&self) -> String {
        let name = match &self.source {
            DialogSource::Builtin(key) => key.kind.name(),
            DialogSource::Custom { name, .. } => name.as_str(),
        };
        format!("{} · {}", self.locale.dialog_title_prefix(), name)
    }

    /// 参数字段标签（与 fields 对齐）。
    pub fn labels(&self) -> &[&'static str] {
        &self.labels
    }

    /// 当前字段文本（与标签对齐）。
    pub fn fields(&self) -> &[String] {
        &self.fields
    }

    /// 当前焦点字段下标；0 参数时为 None。
    pub fn active_field(&self) -> Option<usize> {
        self.active
    }

    /// 当前校验错误文案；无错误为 None。
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// 由宿主写入外部校验错误（例如注册表拒绝跨参数约束），保留弹窗与输入。
    pub fn set_error(&mut self, message: impl Into<String>) {
        self.error = Some(message.into());
    }

    /// 把焦点设到指定字段；越界返回 false。
    pub fn activate_field(&mut self, index: usize) -> bool {
        if index < self.fields.len() {
            self.active = Some(index);
            true
        } else {
            false
        }
    }

    /// 向当前字段输入一个字符：接受 `0`..=`9` 或 `.`；自定义指标还可在空字段首位输入 `-`。
    /// 字段最长 12 字符。
    ///
    /// 成功写入返回 true 并清除错误；非法字符、无焦点或超出上限返回 false。
    pub fn input_char(&mut self, ch: char) -> bool {
        if !(ch.is_ascii_digit() || ch == '.' || ch == '-') {
            return false;
        }
        let allow_negative = matches!(self.source, DialogSource::Custom { .. });
        let Some(index) = self.active else {
            return false;
        };
        let Some(field) = self.fields.get_mut(index) else {
            return false;
        };
        if ch == '-' && !(allow_negative && field.is_empty()) {
            return false;
        }
        if field.chars().count() >= 12 {
            return false;
        }
        field.push(ch);
        self.error = None;
        true
    }

    /// 删除当前字段末字符并清除错误；返回是否有可见状态变化。
    pub fn backspace(&mut self) -> bool {
        let removed = match self.active.and_then(|index| self.fields.get_mut(index)) {
            Some(field) => field.pop().is_some(),
            None => false,
        };
        let cleared = self.error.take().is_some();
        removed || cleared
    }

    /// 解析各字段为 f64；失败时设置 `error` 并返回文案。
    fn parse_values(&mut self) -> Result<Vec<f64>, ()> {
        let mut values = Vec::with_capacity(self.fields.len());
        for (index, field) in self.fields.iter().enumerate() {
            match field.parse::<f64>() {
                Ok(value) => values.push(value),
                Err(_) => {
                    self.error = Some(self.locale.invalid_number_message(index + 1));
                    return Err(());
                }
            }
        }
        Ok(values)
    }

    /// 解析各字段为 f64，构造并校验 `IndicatorKey`；失败时设置 `error` 并返回文案。
    /// 仅用于内置指标弹窗；自定义指标请调用 `confirm_custom`。
    pub fn confirm(&mut self) -> Result<IndicatorKey, &str> {
        let values = match self.parse_values() {
            Ok(values) => values,
            Err(()) => {
                return Err(self
                    .error
                    .as_deref()
                    .unwrap_or(self.locale.invalid_param_fallback()));
            }
        };
        let kind = match &self.source {
            DialogSource::Builtin(key) => key.kind,
            DialogSource::Custom { .. } => {
                self.error = Some("not a built-in indicator dialog".to_owned());
                return Err(self.error.as_deref().unwrap_or("invalid parameters"));
            }
        };
        let key = IndicatorKey::new(kind, values);
        match key.validate() {
            Ok(()) => {
                self.error = None;
                Ok(key)
            }
            Err(error) => {
                self.error = Some(error.localized_message(self.locale));
                Err(self
                    .error
                    .as_deref()
                    .unwrap_or(self.locale.invalid_param_fallback()))
            }
        }
    }

    /// 解析自定义指标的数值字段并返回新键；取值范围与跨参数约束由注册表校验。
    /// 仅用于自定义指标弹窗；内置指标请调用 `confirm`。
    pub fn confirm_custom(&mut self) -> Result<CustomIndicatorKey, &str> {
        let values = match self.parse_values() {
            Ok(values) => values,
            Err(()) => {
                return Err(self
                    .error
                    .as_deref()
                    .unwrap_or(self.locale.invalid_param_fallback()));
            }
        };
        let definition = match &self.source {
            DialogSource::Builtin(_) => {
                self.error = Some("not a registered indicator dialog".to_owned());
                return Err(self.error.as_deref().unwrap_or("invalid parameters"));
            }
            DialogSource::Custom { key, .. } => key.definition.clone(),
        };
        self.error = None;
        Ok(CustomIndicatorKey::new(definition, values))
    }

    /// 翻译弹窗内的按键：Escape→Cancelled；Enter→confirm；Backspace/Delete→删字符；
    /// Tab→下一字段（循环）；其它带字符的按键→input_char。
    pub fn key_input(&mut self, key: Key, key_char: Option<char>) -> DialogKeyOutcome {
        match key {
            Key::Escape => DialogKeyOutcome::Cancelled,
            Key::Enter => match &self.source {
                DialogSource::Builtin(_) => match self.confirm() {
                    Ok(key) => DialogKeyOutcome::Submitted(key),
                    Err(_) => DialogKeyOutcome::Changed,
                },
                DialogSource::Custom { .. } => match self.confirm_custom() {
                    Ok(key) => DialogKeyOutcome::SubmittedCustom(key),
                    Err(_) => DialogKeyOutcome::Changed,
                },
            },
            Key::Backspace | Key::Delete => {
                if self.backspace() {
                    DialogKeyOutcome::Changed
                } else {
                    DialogKeyOutcome::Ignored
                }
            }
            Key::Tab => {
                if self.focus_next() {
                    DialogKeyOutcome::Changed
                } else {
                    DialogKeyOutcome::Ignored
                }
            }
            _ => match key_char {
                Some(ch) if self.input_char(ch) => DialogKeyOutcome::Changed,
                _ => DialogKeyOutcome::Ignored,
            },
        }
    }

    /// Tab 焦点循环到下一字段；单字段或无字段时无变化。
    fn focus_next(&mut self) -> bool {
        if self.fields.is_empty() {
            return false;
        }
        let next = match self.active {
            Some(index) if index + 1 < self.fields.len() => index + 1,
            _ => 0,
        };
        if self.active == Some(next) {
            false
        } else {
            self.active = Some(next);
            true
        }
    }
}
