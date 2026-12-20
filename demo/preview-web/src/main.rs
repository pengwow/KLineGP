//! KLineGP Web 预览入口：单线程 GPUI Web + Trunk。
//!
//! 构建与部署说明见同目录 README.md；设计边界见
//! `docs/superpowers/specs/2026-12-20-klinegp-preview-web-design.md`。

mod data;
mod preview;

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    Application, ApplicationHandle, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use gpui_platform::WebBackendPreference;
use gpui_platform_web::{CanvasFontFallback, WebPlatform};
use preview::PreviewApp;

const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Bold.ttf");

thread_local! {
    // wasm 的平台事件循环由浏览器驱动；必须持有 ApplicationHandle，否则 App 会随返回值被释放。
    static APPLICATION: RefCell<Option<ApplicationHandle>> = const { RefCell::new(None) };
}

fn log_error(message: &str) {
    web_sys::console::error_1(&message.into());
}

/// 可选调试开关：`?backend=webgl` 强制 WebGL2，`?backend=webgpu` 强制 WebGPU；
/// 不传时保持 GPUI 默认的 Auto（WebGPU 优先、失败回退 WebGL2）。
fn requested_backend() -> WebBackendPreference {
    let search = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default();
    for parameter in search.trim_start_matches('?').split('&') {
        match parameter {
            "backend=webgl" => return WebBackendPreference::WebGl,
            "backend=webgpu" => return WebBackendPreference::WebGpu,
            _ => {}
        }
    }
    WebBackendPreference::Auto
}

fn web_application() -> Application {
    match requested_backend() {
        WebBackendPreference::Auto => gpui_platform::single_threaded_web(),
        backend => {
            let platform = WebPlatform::new_with_backend_and_font_fallback(
                false,
                backend,
                CanvasFontFallback::default(),
            );
            Application::with_platform(Rc::new(platform))
        }
    }
}

fn main() {
    gpui_platform::web_init();

    let series = match data::build_demo_series() {
        Ok(series) => series,
        Err(error) => {
            log_error(&format!(
                "KLineGP preview: failed to build demo series: {error}"
            ));
            return;
        }
    };

    let handle = web_application().run_embedded(move |cx| {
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

        let bounds = Bounds::centered(None, size(px(1280.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("KLineGP Preview — Synthetic data".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_window, cx| cx.new(|cx| PreviewApp::new(series, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });

    APPLICATION.with(|slot| *slot.borrow_mut() = Some(handle));
}
