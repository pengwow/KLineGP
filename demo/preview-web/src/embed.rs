//! 嵌入模式：从 URL 查询串解析语言与布局，并在第一帧布局前写入文档属性。
//!
//! 本模块不做网络访问，也不读取运行中的 UI 状态；嵌入模式必须在打开首个窗口前确定。

use klinegp::Locale;

/// 嵌入模式的语言，由 URL 的 `lang` 参数决定；未知或缺失值回退为英语。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmbedLang {
    En,
    Zh,
}

impl EmbedLang {
    /// URL 使用的短语言代码，同时写入 `html[data-klinegp-embed]`。
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Zh => "zh",
        }
    }

    /// 图表与预览界面使用的既有语言枚举。
    pub const fn locale(self) -> Locale {
        match self {
            Self::En => Locale::EnUs,
            Self::Zh => Locale::ZhCn,
        }
    }
}

/// URL 带来的嵌入模式；目前只有语言。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmbedMode {
    pub lang: EmbedLang,
}

/// 解析查询串中的嵌入模式。
///
/// 只有 `embed=1` 开启嵌入；缺失或任何其他值（如 `embed=0`）返回 `None`。
/// 嵌入时仅 `lang=zh` 选择中文，其余（缺失或未知）回退英语。`backend`、`matrix`
/// 等其他参数在此忽略。
pub fn embed_mode_from_search(search: &str) -> Option<EmbedMode> {
    let mut embedded = false;
    let mut lang = EmbedLang::En;
    for parameter in search.trim_start_matches('?').split('&') {
        match parameter {
            "embed=1" => embedded = true,
            "lang=zh" => lang = EmbedLang::Zh,
            _ => {}
        }
    }
    embedded.then_some(EmbedMode { lang })
}

/// 把语言与嵌入标记写到 `<html>`，在首个窗口打开前调用。
///
/// `lang` 使用 Locale 的 BCP 47 标签（`en-US` / `zh-CN`）；两个
/// `data-klinegp-embed*` 属性只在嵌入模式下出现，完整 Demo 不受影响。
pub fn apply_document_attributes(mode: Option<EmbedMode>) {
    let Some(root) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.document_element())
    else {
        return;
    };
    if let Some(mode) = mode {
        let _ = root.set_attribute("lang", mode.lang.locale().as_str());
        let _ = root.set_attribute("data-klinegp-embed", mode.lang.code());
        let _ = root.set_attribute("data-klinegp-embed-view", "chart");
    }
}
