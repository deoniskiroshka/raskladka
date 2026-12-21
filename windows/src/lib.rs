pub mod core;

#[cfg(windows)]
pub mod win;

pub use core::{Detector, LayoutMap, Script, SessionEffect, SessionInput, TypingSession};
