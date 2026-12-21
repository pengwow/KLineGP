//! Native KLineGP desktop demo: gpui-kit shell + the GPUI KLineChartView.
//!
//! Run with `cargo run` from this directory. The optional `driver` feature
//! exposes the in-process gpui-kit UI driver for screenshots and scripted
//! interaction; see README.md.

mod app;
mod format;
mod indicators;
mod matrix;
mod matrix_metrics;
mod panels;
mod playback;
mod shell;

use gpui_kit::component::{Theme as KitTheme, ThemeMode, TitleBar};
use gpui_kit::{
    AppContext as _, Bounds, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};

use app::DesktopApp;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            KitTheme::change(ThemeMode::Dark, None, cx);

            let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1120.), px(720.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("KLineGP Desktop — Synthetic market".into()),
                    ..TitleBar::title_bar_options()
                }),
                app_owns_titlebar_drag: true,
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |_window, cx| cx.new(|cx| DesktopApp::new(cx)))
                .detach_and_log_err(cx);
            cx.activate(true);
        });
}
