//! 界面本地化：语言标识与共享文案。
//!
//! 这里只负责展示层文字，不改变数字、时间格式或图表数据语义。旧版默认中文。

use serde::{Deserialize, Serialize};

/// 界面语言。序列化标签为 `zh-cn` 与 `en-us`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Locale {
    /// 简体中文（默认，与历史版本一致）。
    #[default]
    ZhCn,
    /// 美式英语。
    EnUs,
}

impl Locale {
    /// 全部受支持语言，顺序稳定。
    pub const ALL: [Self; 2] = [Self::ZhCn, Self::EnUs];

    /// BCP 47 风格展示标签。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ZhCn => "zh-CN",
            Self::EnUs => "en-US",
        }
    }

    /// 解析语言标签；忽略 ASCII 大小写，并接受下划线分隔。
    pub fn parse(tag: &str) -> Option<Self> {
        if tag.eq_ignore_ascii_case("zh-CN") || tag.eq_ignore_ascii_case("zh_cn") {
            Some(Self::ZhCn)
        } else if tag.eq_ignore_ascii_case("en-US") || tag.eq_ignore_ascii_case("en_us") {
            Some(Self::EnUs)
        } else {
            None
        }
    }

    /// 加载状态文案。
    pub const fn loading_text(self) -> &'static str {
        match self {
            Self::ZhCn => "加载中…",
            Self::EnUs => "Loading…",
        }
    }

    /// 加载失败前缀（含分隔符）。
    pub const fn error_prefix(self) -> &'static str {
        match self {
            Self::ZhCn => "加载失败：",
            Self::EnUs => "Load failed: ",
        }
    }

    /// 可重试错误的后缀（含分隔符）。
    pub const fn retry_suffix(self) -> &'static str {
        match self {
            Self::ZhCn => " · 点击重试",
            Self::EnUs => " · Click to retry",
        }
    }

    /// 图例中的参数入口。
    pub const fn params_label(self) -> &'static str {
        match self {
            Self::ZhCn => "参数",
            Self::EnUs => "Params",
        }
    }

    /// 指标参数弹窗标题前缀。
    pub const fn dialog_title_prefix(self) -> &'static str {
        match self {
            Self::ZhCn => "指标参数",
            Self::EnUs => "Indicator Settings",
        }
    }

    /// 参数弹窗取消按钮。
    pub const fn cancel_label(self) -> &'static str {
        match self {
            Self::ZhCn => "取消",
            Self::EnUs => "Cancel",
        }
    }

    /// 参数弹窗确认按钮。
    pub const fn ok_label(self) -> &'static str {
        match self {
            Self::ZhCn => "确定",
            Self::EnUs => "OK",
        }
    }

    /// 参数不是有效数字时的错误文案；`index` 为 1 基序号。
    pub fn invalid_number_message(self, index: usize) -> String {
        match self {
            Self::ZhCn => format!("第 {index} 个参数不是有效数字"),
            Self::EnUs => format!("Parameter {index} is not a valid number"),
        }
    }

    /// 没有具体错误消息时的回退文案。
    pub const fn invalid_param_fallback(self) -> &'static str {
        match self {
            Self::ZhCn => "参数无效",
            Self::EnUs => "Invalid parameter",
        }
    }
}
