//! 嵌入模式与宿主桥接协议。
//!
//! 从 URL 查询串解析语言与布局，并在第一帧布局前写入文档属性；嵌入模式下再安装
//! `klinegp-preview` v1 的 `postMessage` 桥，严格校验宿主命令并发布真实状态快照。

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gpui::AppContext as _;
use gpui::{ApplicationHandle, Entity};
use klinegp::{Locale, Period};
use serde::Serialize;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use crate::preview::{PlaybackSpeed, PreviewApp};

const PROTOCOL: &str = "klinegp-preview";
const VERSION: u64 = 1;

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

/// 协议里的主题 id，序列化为 `dark` / `light`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ThemeId {
    Dark,
    Light,
}

impl ThemeId {
    pub(crate) fn from_light(light: bool) -> Self {
        if light { Self::Light } else { Self::Dark }
    }

    pub(crate) fn is_light(self) -> bool {
        self == Self::Light
    }

    fn parse(value: &serde_json::Value) -> Option<Self> {
        match value.as_str()? {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

/// 协议里的周期 id，使用图表既有的九个周期字符串。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) enum PeriodId {
    #[serde(rename = "1m")]
    Min1,
    #[serde(rename = "5m")]
    Min5,
    #[serde(rename = "15m")]
    Min15,
    #[serde(rename = "30m")]
    Min30,
    #[serde(rename = "1h")]
    Hour1,
    #[serde(rename = "4h")]
    Hour4,
    #[serde(rename = "1d")]
    Day1,
    #[serde(rename = "1w")]
    Week1,
    #[serde(rename = "1M")]
    Month1,
}

impl PeriodId {
    pub(crate) fn from_period(period: Period) -> Self {
        match period {
            Period::Min1 => Self::Min1,
            Period::Min5 => Self::Min5,
            Period::Min15 => Self::Min15,
            Period::Min30 => Self::Min30,
            Period::Hour1 => Self::Hour1,
            Period::Hour4 => Self::Hour4,
            Period::Day1 => Self::Day1,
            Period::Week1 => Self::Week1,
            Period::Month1 => Self::Month1,
            Period::Year1 => Self::Month1,
            // 嵌入协议只定义旧九个周期；秒周期与自定义周期回退到最近的旧 ID。
            _ => Self::Min1,
        }
    }

    pub(crate) fn period(self) -> Period {
        match self {
            Self::Min1 => Period::Min1,
            Self::Min5 => Period::Min5,
            Self::Min15 => Period::Min15,
            Self::Min30 => Period::Min30,
            Self::Hour1 => Period::Hour1,
            Self::Hour4 => Period::Hour4,
            Self::Day1 => Period::Day1,
            Self::Week1 => Period::Week1,
            Self::Month1 => Period::Month1,
        }
    }

    fn parse(value: &serde_json::Value) -> Option<Self> {
        match value.as_str()? {
            "1m" => Some(Self::Min1),
            "5m" => Some(Self::Min5),
            "15m" => Some(Self::Min15),
            "30m" => Some(Self::Min30),
            "1h" => Some(Self::Hour1),
            "4h" => Some(Self::Hour4),
            "1d" => Some(Self::Day1),
            "1w" => Some(Self::Week1),
            "1M" => Some(Self::Month1),
            _ => None,
        }
    }
}

/// 协议里的回放速度 id，映射到既有的私有 PlaybackSpeed。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) enum SpeedId {
    #[serde(rename = "1x")]
    One,
    #[serde(rename = "4x")]
    Four,
    #[serde(rename = "16x")]
    Sixteen,
}

impl SpeedId {
    pub(crate) fn from_speed(speed: PlaybackSpeed) -> Self {
        match speed {
            PlaybackSpeed::One => Self::One,
            PlaybackSpeed::Four => Self::Four,
            PlaybackSpeed::Sixteen => Self::Sixteen,
        }
    }

    pub(crate) fn playback_speed(self) -> PlaybackSpeed {
        match self {
            Self::One => PlaybackSpeed::One,
            Self::Four => PlaybackSpeed::Four,
            Self::Sixteen => PlaybackSpeed::Sixteen,
        }
    }

    fn parse(value: &serde_json::Value) -> Option<Self> {
        match value.as_str()? {
            "1x" => Some(Self::One),
            "4x" => Some(Self::Four),
            "16x" => Some(Self::Sixteen),
            _ => None,
        }
    }
}

/// `ready` / `state` 携带的真实预览快照；字段顺序与协议一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct BridgeState {
    pub(crate) playing: bool,
    pub(crate) theme: ThemeId,
    pub(crate) period: PeriodId,
    pub(crate) speed: SpeedId,
}

/// 宿主发来的 target-value 命令；只由严格解析器构造。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HostCommand {
    SetPlaying { request_id: u32, playing: bool },
    SetTheme { request_id: u32, theme: ThemeId },
    SetPeriod { request_id: u32, period: PeriodId },
    SetSpeed { request_id: u32, speed: SpeedId },
    Reset { request_id: u32 },
}

impl HostCommand {
    pub(crate) fn request_id(self) -> u32 {
        match self {
            Self::SetPlaying { request_id, .. }
            | Self::SetTheme { request_id, .. }
            | Self::SetPeriod { request_id, .. }
            | Self::SetSpeed { request_id, .. }
            | Self::Reset { request_id } => request_id,
        }
    }
}

fn has_exact_keys(object: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> bool {
    object.len() == keys.len() && keys.iter().all(|key| object.contains_key(*key))
}

/// 严格解析一条宿主命令；任何缺失、多余或类型不符的字段都会返回 `None`。
pub(crate) fn parse_host_command(raw: &str) -> Option<HostCommand> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let object = value.as_object()?;
    if object.get("protocol")?.as_str()? != PROTOCOL {
        return None;
    }
    if object.get("version")?.as_u64()? != VERSION {
        return None;
    }
    let request_id = object.get("requestId")?.as_u64()?;
    if request_id == 0 || request_id > u64::from(u32::MAX) {
        return None;
    }
    let request_id = request_id as u32;
    let command = object.get("type")?.as_str()?;
    match command {
        "setPlaying" => {
            if !has_exact_keys(
                object,
                &["protocol", "version", "type", "requestId", "playing"],
            ) {
                return None;
            }
            let playing = object.get("playing")?.as_bool()?;
            Some(HostCommand::SetPlaying {
                request_id,
                playing,
            })
        }
        "setTheme" => {
            if !has_exact_keys(
                object,
                &["protocol", "version", "type", "requestId", "theme"],
            ) {
                return None;
            }
            let theme = ThemeId::parse(object.get("theme")?)?;
            Some(HostCommand::SetTheme { request_id, theme })
        }
        "setPeriod" => {
            if !has_exact_keys(
                object,
                &["protocol", "version", "type", "requestId", "period"],
            ) {
                return None;
            }
            let period = PeriodId::parse(object.get("period")?)?;
            Some(HostCommand::SetPeriod { request_id, period })
        }
        "setSpeed" => {
            if !has_exact_keys(
                object,
                &["protocol", "version", "type", "requestId", "speed"],
            ) {
                return None;
            }
            let speed = SpeedId::parse(object.get("speed")?)?;
            Some(HostCommand::SetSpeed { request_id, speed })
        }
        "reset" => {
            if !has_exact_keys(object, &["protocol", "version", "type", "requestId"]) {
                return None;
            }
            Some(HostCommand::Reset { request_id })
        }
        _ => None,
    }
}

type MessageListener = Closure<dyn FnMut(web_sys::MessageEvent)>;

/// 嵌入预览的浏览器侧桥：保留消息监听器，发布 ready/state，并回复请求 id。
pub(crate) struct EmbedBridge {
    ready: Cell<bool>,
    ready_scheduled: Cell<bool>,
    last_sent: RefCell<Option<BridgeState>>,
    listener: RefCell<Option<MessageListener>>,
}

impl EmbedBridge {
    pub(crate) fn new() -> Rc<Self> {
        Rc::new(Self {
            ready: Cell::new(false),
            ready_scheduled: Cell::new(false),
            last_sent: RefCell::new(None),
            listener: RefCell::new(None),
        })
    }

    pub(crate) fn ready(&self) -> bool {
        self.ready.get()
    }

    pub(crate) fn ready_scheduled(&self) -> bool {
        self.ready_scheduled.get()
    }

    pub(crate) fn mark_ready_scheduled(&self) {
        self.ready_scheduled.set(true);
    }

    /// 安装唯一的 `message` 监听器。闭包只持弱桥引用，避免桥与监听器互相保活。
    pub(crate) fn install(
        bridge: &Rc<Self>,
        handle: Rc<ApplicationHandle>,
        entity: Entity<PreviewApp>,
    ) {
        let Some(window) = web_sys::window() else {
            return;
        };
        if bridge.listener.borrow().is_some() {
            return;
        }
        let weak: Weak<Self> = Rc::downgrade(bridge);
        let listener = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(
            move |event: web_sys::MessageEvent| {
                let Some(bridge) = weak.upgrade() else {
                    return;
                };
                // 只有 ready 之后、且来自同源父窗口的命令才允许进入 GPUI。
                if !bridge.ready.get() || !event_comes_from_parent(&event) {
                    return;
                }
                let Some(command) = command_from_event(&event) else {
                    return;
                };
                handle.update(|cx| {
                    cx.update_entity(&entity, |view, cx| {
                        view.apply_host_command(command, cx);
                    });
                });
            },
        );
        if window
            .add_event_listener_with_callback("message", listener.as_ref().unchecked_ref())
            .is_ok()
        {
            *bridge.listener.borrow_mut() = Some(listener);
        }
    }

    /// 首个渲染帧之后宣布 ready，并把它携带的快照记为最近发送值。
    pub(crate) fn announce_ready(&self, state: BridgeState) {
        if self.ready.replace(true) {
            return;
        }
        *self.last_sent.borrow_mut() = Some(state);
        self.post(&serde_json::json!({
            "protocol": PROTOCOL,
            "version": VERSION,
            "type": "ready",
            "state": state,
        }));
    }

    /// 渲染驱动发布：仅在 ready 之后且快照确实变化时发送，不做周期性心跳。
    pub(crate) fn publish_state(&self, state: BridgeState) {
        if !self.ready.get() {
            return;
        }
        {
            let mut last_sent = self.last_sent.borrow_mut();
            if *last_sent == Some(state) {
                return;
            }
            *last_sent = Some(state);
        }
        self.post(&serde_json::json!({
            "protocol": PROTOCOL,
            "version": VERSION,
            "type": "state",
            "state": state,
        }));
    }

    /// 回复一条命令；无操作命令同样确认，并记录快照以防随后渲染重复发送。
    pub(crate) fn reply(&self, state: BridgeState, request_id: u32) {
        if !self.ready.get() {
            return;
        }
        *self.last_sent.borrow_mut() = Some(state);
        self.post(&serde_json::json!({
            "protocol": PROTOCOL,
            "version": VERSION,
            "type": "state",
            "requestId": request_id,
            "state": state,
        }));
    }

    fn post(&self, message: &serde_json::Value) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let Ok(origin) = window.location().origin() else {
            return;
        };
        let Ok(Some(parent)) = window.parent() else {
            return;
        };
        // 没有父窗口（完整 Demo 顶层页面）时什么都不发送。
        let parent_value: &JsValue = parent.as_ref();
        let self_value: &JsValue = window.as_ref();
        if parent_value == self_value {
            return;
        }
        let Ok(text) = serde_json::to_string(message) else {
            return;
        };
        let Ok(value) = js_sys::JSON::parse(&text) else {
            return;
        };
        // targetOrigin 始终是当前文档的精确同源 origin，绝不使用 "*"。
        let _ = parent.post_message(&value, &origin);
    }
}

fn event_comes_from_parent(event: &web_sys::MessageEvent) -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let Ok(origin) = window.location().origin() else {
        return false;
    };
    if event.origin() != origin {
        return false;
    }
    let Ok(Some(parent)) = window.parent() else {
        return false;
    };
    let Some(source) = event.source() else {
        return false;
    };
    let source: &JsValue = source.as_ref();
    let parent: &JsValue = parent.as_ref();
    let self_value: &JsValue = window.as_ref();
    // JS 对象身份：父窗口必须存在且不是顶层窗口自己。
    parent != self_value && source == parent
}

fn command_from_event(event: &web_sys::MessageEvent) -> Option<HostCommand> {
    let json = js_sys::JSON::stringify(&event.data()).ok()?;
    // `JSON.stringify(undefined)` (also functions/symbols) returns `undefined`, not a
    // string; converting that as a JsString would throw. Only parse actual JSON text.
    let json: JsValue = json.unchecked_into();
    let text = json.as_string()?;
    parse_host_command(&text)
}
