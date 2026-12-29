//! Platform-neutral terminal chart application state.
//!
//! `app` owns the terminal viewport and input semantics; `data` provides the
//! deterministic synthetic series and CSV loader. Native hosts add a terminal
//! backend (crossterm) and browser hosts add a canvas/keyboard adapter.

pub mod app;
pub mod data;

pub use app::{
    CELL_HEIGHT, CELL_WIDTH, DEFAULT_BAR_CELLS, Input, MIN_BAR_CELLS, PlaybackSnapshot,
    PlaybackSpeed, ThemeMode, TuiApp, terminal_bindings, terminal_layout, terminal_scene,
};
