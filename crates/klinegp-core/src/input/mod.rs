//! P3 输入事件、交互状态机与图表状态。

mod overlay;
mod pane;
mod state;
mod state_machine;

pub use crate::layout::PaneId;
pub use crate::overlay::OverlayId;
pub use overlay::OverlayInteractionContext;
pub use pane::PaneInteractionContext;
pub use state::{
    Action, ChartState, CrosshairState, DEFAULT_HISTORY_CAPACITY, OverlayEditSnapshot,
};
pub use state_machine::{
    DRAG_START_THRESHOLD_PX, InputEvent, InputOutcome, Interaction, InteractionContext,
    InteractionMachine, KEYBOARD_PAN_FRACTION, KEYBOARD_ZOOM_FACTOR, Key, Modifiers, MouseButton,
    WHEEL_ZOOM_SENSITIVITY,
};
