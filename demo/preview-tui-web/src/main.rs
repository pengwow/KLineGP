//! Browser bridge for the existing terminal chart application.
//!
//! The CLI owns argument parsing and a crossterm terminal. This demo keeps
//! only the platform-neutral `TuiApp` state and the `klinegp-tui` cell
//! renderer, compiled to WebAssembly for the browser page in `index.html`.

use klinegp_core::Period;
use klinegp_tui::{ColorMode, to_ansi};
use klinegp_tui_app::app::{Input, PlaybackSpeed, ThemeMode, TuiApp};
use klinegp_tui_app::data::{period_from_id, period_id};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use wasm_bindgen::prelude::*;

/// A browser-owned TUI session. Keys are mapped here so the browser uses the
/// same semantic [`Input`] actions as the native command-line loop.
#[wasm_bindgen]
pub struct TuiDemo {
    app: TuiApp,
}

#[wasm_bindgen]
impl TuiDemo {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<TuiDemo, JsValue> {
        let app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)
            .map_err(|error| JsValue::from_str(&error))?;
        Ok(Self { app })
    }

    /// Returns 0 for an unhandled key, 1 when the frame should be redrawn,
    /// and 2 when the host should end the session.
    pub fn handle_key(&mut self, key: &str, ctrl: bool) -> i32 {
        if ctrl && key.eq_ignore_ascii_case("c") {
            return 2;
        }
        let lowered = key.to_ascii_lowercase();
        let input = match lowered.as_str() {
            "q" | "escape" => return 2,
            "h" | "a" | "arrowleft" => Input::PanLeft,
            "l" | "d" | "arrowright" => Input::PanRight,
            "+" | "=" => Input::ZoomIn,
            "-" | "_" => Input::ZoomOut,
            "f" => Input::Follow,
            "r" => Input::Reset,
            " " => {
                self.app.toggle_playing();
                return 1;
            }
            "s" => {
                self.app.cycle_speed();
                return 1;
            }
            "p" => {
                self.app.cycle_period();
                return 1;
            }
            "t" => {
                self.app.toggle_theme();
                return 1;
            }
            _ => return 0,
        };
        self.app.handle_input(input);
        1
    }

    /// Apply a target play/pause value from the host. Returns whether the
    /// app state changed; the caller should always redraw.
    pub fn set_playing(&mut self, playing: bool) -> bool {
        self.app.set_playing(playing)
    }

    /// Apply a target theme id (`dark` or `light`).
    pub fn set_theme(&mut self, theme: &str) -> bool {
        ThemeMode::parse(theme)
            .map(|theme| self.app.set_theme_mode(theme))
            .unwrap_or(false)
    }

    /// Apply a target speed id (`1x`, `4x` or `16x`).
    pub fn set_speed(&mut self, speed: &str) -> bool {
        PlaybackSpeed::parse(speed)
            .map(|speed| self.app.set_speed(speed))
            .unwrap_or(false)
    }

    /// Apply a target period id and rebuild the synthetic data.
    pub fn set_period(&mut self, period: &str) -> bool {
        period_from_id(period)
            .map(|period| self.app.set_period(period))
            .unwrap_or(false)
    }

    /// Restart data while preserving period, speed, theme and play intent.
    pub fn reset_data(&mut self) -> bool {
        self.app.reset_session()
    }

    /// Advance one synthetic tick when playing.
    pub fn advance_tick(&mut self) -> bool {
        self.app.advance_tick()
    }

    /// Authoritative four-field snapshot for the host protocol.
    pub fn snapshot(&self) -> String {
        let snapshot = self.app.playback_snapshot();
        format!(
            r#"{{"playing":{},"theme":"{}","period":"{}","speed":"{}"}}"#,
            snapshot.playing,
            snapshot.theme.id(),
            period_id(snapshot.period),
            snapshot.speed.id()
        )
    }

    /// Render a full ANSI frame for the requested cell grid.
    pub fn render(&mut self, cols: u16, rows: u16) -> String {
        if cols == 0 || rows == 0 {
            return String::new();
        }
        let area = Rect::new(0, 0, cols, rows);
        let mut buffer = Buffer::empty(area);
        self.app.render(area, &mut buffer);
        to_ansi(&buffer, area)
    }
}

fn main() {}
