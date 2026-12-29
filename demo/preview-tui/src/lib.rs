//! Isolated ratatui spike for KLineGP terminal rendering.
//!
//! This crate intentionally lives outside the root workspace. It consumes
//! `klinegp-core` directly and validates whether the renderer-independent
//! `Scene` can be mapped to a ratatui `Buffer` without GPUI.

pub mod app;
pub mod data;
pub mod render;
pub mod scene;

pub use app::{Input, TuiApp};
pub use render::{ColorMode, RenderOptions, RenderStats};
