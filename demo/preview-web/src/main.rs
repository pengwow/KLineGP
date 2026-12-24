//! KLineGP Web 预览入口：单线程 GPUI Web + Trunk。
//!
//! 构建与部署说明见同目录 README.md。

mod embed;
mod matrix;
mod preview;

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use embed::EmbedBridge;
use gpui::prelude::*;
use gpui::{
    Application, ApplicationHandle, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use gpui_platform::WebBackendPreference;
use gpui_platform_web::{CanvasFontFallback, WebPlatform};
use klinegp_preview_data as data;
use preview::PreviewApp;

const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Bold.ttf");

thread_local! {
    // wasm 的平台事件循环由浏览器驱动；必须持有 ApplicationHandle，否则 App 会随返回值被释放。
    static APPLICATION: RefCell<Option<Rc<ApplicationHandle>>> = const { RefCell::new(None) };
}

fn log_error(message: &str) {
    web_sys::console::error_1(&message.into());
}

fn current_search() -> String {
    web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default()
}

/// 可选调试开关：`?backend=webgl` 强制 WebGL2，`?backend=webgpu` 强制 WebGPU；
/// 不传时保持 GPUI 默认的 Auto（WebGPU 优先、失败回退 WebGL2）。
fn backend_from_search(search: &str) -> WebBackendPreference {
    for parameter in search.trim_start_matches('?').split('&') {
        match parameter {
            "backend=webgl" => return WebBackendPreference::WebGl,
            "backend=webgpu" => return WebBackendPreference::WebGpu,
            _ => {}
        }
    }
    WebBackendPreference::Auto
}

/// 矩阵视图在创建时按当前 URL 决定后端标签。
fn requested_backend() -> WebBackendPreference {
    backend_from_search(&current_search())
}

fn web_application(search: &str) -> Application {
    // 图表使用 IBM Plex Sans；中文字符允许按 GPUI Web 的 Canvas 回退使用浏览器字体，
    // 避免为少量界面文案打包整套 CJK 字体。
    let platform = WebPlatform::new_with_backend_and_font_fallback(
        false,
        backend_from_search(search),
        CanvasFontFallback::EmojiAndCjk,
    );
    Application::with_platform(Rc::new(platform))
}

fn main() {
    gpui_platform::web_init();

    // 查询串只在启动时读取一次：嵌入模式与后端选择共用同一份内容。
    let search = current_search();
    let embed_mode = embed::embed_mode_from_search(&search);
    embed::apply_document_attributes(embed_mode);

    let series = match data::build_demo_series(data::DEFAULT_SYMBOL_INDEX, klinegp::Period::Min1) {
        Ok(series) => series,
        Err(error) => {
            log_error(&format!(
                "KLineGP preview: failed to build demo series: {error}"
            ));
            return;
        }
    };

    let embed_bridge = embed_mode.map(|_| EmbedBridge::new());

    let handle = web_application(&search).run_embedded(move |cx| {
        // Web 端 GPUI 没有系统字体；KLineGP 默认的 .SystemUIFont 映射到 IBM Plex Sans，
        // 因此在创建首个窗口前必须注册随 WASM 内置的字体。
        if let Err(error) = cx
            .text_system()
            .add_fonts(vec![Cow::Borrowed(FONT_REGULAR), Cow::Borrowed(FONT_BOLD)])
        {
            log_error(&format!(
                "KLineGP preview: failed to register bundled fonts: {error:#}"
            ));
            return;
        }

        let height = if embed_mode.is_some() { 596. } else { 720. };
        let bounds = Bounds::centered(None, size(px(1280.), px(height)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("KLineGP Preview — Synthetic data".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| {
                let entity =
                    cx.new(|cx| PreviewApp::new(series, embed_mode, embed_bridge.clone(), cx));
                // Web 平台在异步图形初始化后才创建窗口；此时线程局部已持有同一个
                // Rc<ApplicationHandle>，实体一出现就可以安装消息监听器。
                if let (Some(bridge), Some(handle)) = (
                    embed_bridge.as_ref(),
                    APPLICATION.with(|slot| slot.borrow().clone()),
                ) {
                    EmbedBridge::install(bridge, handle, entity.clone());
                }
                entity
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });

    let handle = Rc::new(handle);
    APPLICATION.with(|slot| *slot.borrow_mut() = Some(Rc::clone(&handle)));
}
