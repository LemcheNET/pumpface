//! The pumpface layout format: what the designer saves and the daemon draws.
//!
//! A layout is data only. It names sensors and files, but never commands. Everything read from
//! YAML goes through [`Layout::from_yaml`], which refuses a layout it cannot draw safely.

mod colour;
mod layout;
mod snapshot;
mod theme;

pub use colour::Colour;
pub use layout::*;
pub use snapshot::{DateTime, Snapshot};
pub use theme::{Theme, ThemeName};
