//! 参数弹窗的纯状态机：字段编辑、校验与键盘语义（不依赖 GPUI）。

use super::IndicatorId;
use super::key::{IndicatorKey, IndicatorKind, format_param_value};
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
    /// Escape 取消弹窗。
    Cancelled,
}

/// 参数弹窗状态：指标 id、原 key、各字段文本、焦点与校验错误。
#[derive(Clone, Debug)]
pub struct ParamDialog {
    indicator: IndicatorId,
    original: IndicatorKey,
    fields: Vec<String>,
    labels: &'static [&'static str],
    active: Option<usize>,
    error: Option<String>,
}

impl ParamDialog {
    /// 以原 key 的参数文本打开弹窗；0 参数时 fields 为空、active 为 None。
    pub fn new(indicator: IndicatorId, key: IndicatorKey) -> Self {
        let fields = key
            .params
            .as_slice()
            .iter()
            .map(|value| format_param_value(*value))
            .collect::<Vec<_>>();
        let active = if fields.is_empty() { None } else { Some(0) };
        let labels = key.kind.param_labels();
        Self {
            indicator,
            original: key,
            fields,
            labels,
            active,
            error: None,
        }
    }

    /// 供 view 打开弹窗：key 无参数（如 VOL）返回 `None`。
    pub fn try_new(indicator: IndicatorId, key: IndicatorKey) -> Option<Self> {
        if key.params.is_empty() {
            None
        } else {
            Some(Self::new(indicator, key))
        }
    }

    /// 该弹窗对应的指标实例 id。
    pub fn indicator(&self) -> IndicatorId {
        self.indicator
    }

    /// 打开弹窗时的原始 key（取消时不变）。
    pub fn original_key(&self) -> &IndicatorKey {
        &self.original
    }

    /// 指标种类。
    pub fn kind(&self) -> IndicatorKind {
        self.original.kind
    }

    /// 弹窗标题：`指标参数 · MACD`。
    pub fn title(&self) -> String {
        format!("指标参数 · {}", self.original.kind.name())
    }

    /// 参数字段标签（与 fields 对齐）。
    pub fn labels(&self) -> &'static [&'static str] {
        self.labels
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

    /// 把焦点设到指定字段；越界返回 false。
    pub fn activate_field(&mut self, index: usize) -> bool {
        if index < self.fields.len() {
            self.active = Some(index);
            true
        } else {
            false
        }
    }

    /// 向当前字段输入一个字符：仅接受 `0`..=`9` 或 `.`，字段最长 12 字符。
    ///
    /// 成功写入返回 true 并清除错误；非法字符、无焦点或超出上限返回 false。
    pub fn input_char(&mut self, ch: char) -> bool {
        if !(ch.is_ascii_digit() || ch == '.') {
            return false;
        }
        let Some(index) = self.active else {
            return false;
        };
        let Some(field) = self.fields.get_mut(index) else {
            return false;
        };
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

    /// 解析各字段为 f64，构造并校验 `IndicatorKey`；失败时设置 `error` 并返回文案。
    pub fn confirm(&mut self) -> Result<IndicatorKey, &str> {
        let mut values = Vec::with_capacity(self.fields.len());
        for (index, field) in self.fields.iter().enumerate() {
            match field.parse::<f64>() {
                Ok(value) => values.push(value),
                Err(_) => {
                    self.error = Some(format!("第 {} 个参数不是有效数字", index + 1));
                    return Err(self.error.as_deref().unwrap_or("参数无效"));
                }
            }
        }
        let key = IndicatorKey::new(self.original.kind, values);
        match key.validate() {
            Ok(()) => {
                self.error = None;
                Ok(key)
            }
            Err(error) => {
                self.error = Some(error.to_string());
                Err(self.error.as_deref().unwrap_or("参数无效"))
            }
        }
    }

    /// 翻译弹窗内的按键：Escape→Cancelled；Enter→confirm；Backspace/Delete→删字符；
    /// Tab→下一字段（循环）；其它带字符的按键→input_char。
    pub fn key_input(&mut self, key: Key, key_char: Option<char>) -> DialogKeyOutcome {
        match key {
            Key::Escape => DialogKeyOutcome::Cancelled,
            Key::Enter => match self.confirm() {
                Ok(key) => DialogKeyOutcome::Submitted(key),
                Err(_) => DialogKeyOutcome::Changed,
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
