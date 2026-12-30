//! Render KLineGP [`klinegp_core::Scene`] values into a terminal cell buffer.
//!
//! The crate is a rasterizer, not an application: it never creates a terminal,
//! reads events, or touches files. Host TUI applications own the event loop and
//! pass a `ratatui_core::buffer::Buffer` to [`render_scene`].
//!
//! ## Fidelity
//!
//! - `Quad` fills use cell background colour (or a redundant glyph in mono mode).
//! - `Line`/`Polyline` use Unicode Braille sub-cells (2×4 per cell); widths
//!   collapse to one dot and anti-aliasing is lost.
//! - `Text` maps one logical row per cell row, truncating at the clip edge;
//!   wide (CJK) characters occupy their display width.
//! - Each cell has one foreground colour, owned by the first Braille primitive
//!   that claims it; later overlapping lines only add dots and keep that colour.
//!
//! ## Application state (`app` feature)
//!
//! Enable the optional `app` feature to use the platform-neutral terminal
//! application state ([`TuiApp`], [`Input`], playback and theme controls) and
//! the deterministic data helpers in [`data`]. The app layer still owns no
//! terminal backend: native hosts add crossterm, browser hosts add a canvas
//! and keyboard adapter.

mod render;

#[cfg(feature = "app")]
pub mod app;
#[cfg(feature = "app")]
pub mod data;

pub use render::{
    ColorMode, RenderOptions, RenderStats, composite, fill_buffer, quantize_color, render_scene,
    to_ansi, to_plain_text,
};

#[cfg(feature = "app")]
pub use app::{
    CELL_HEIGHT, CELL_WIDTH, DEFAULT_BAR_CELLS, Input, MIN_BAR_CELLS, PlaybackSnapshot,
    PlaybackSpeed, PointerInput, ThemeMode, TuiApp, terminal_bindings, terminal_layout,
    terminal_scene,
};

/// Virtual logical-pixel width of one terminal cell used by the CLI default.
pub const DEFAULT_CELL_WIDTH: f64 = 8.0;
/// Virtual logical-pixel height of one terminal cell used by the CLI default.
pub const DEFAULT_CELL_HEIGHT: f64 = 16.0;
