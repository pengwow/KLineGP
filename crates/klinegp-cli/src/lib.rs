//! Native command-line entry point facade.
//!
//! The platform-neutral terminal application and renderer live in
//! `klinegp-tui` (with its `app` feature); this crate adds the crossterm loop.

pub use klinegp_tui::{
    CELL_HEIGHT, CELL_WIDTH, Input, TuiApp, terminal_bindings, terminal_layout, terminal_scene,
};
pub use klinegp_tui::{app, data};
