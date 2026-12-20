//! The panel: drawing on a leased display, and handing the lease over.
//!
//! The broker gets a lease from the compositor and sends its file descriptor to the daemon with
//! [`handover::send`]. The daemon draws on it with [`Panel`].

pub mod handover;
mod panel;

pub use panel::{Panel, PanelError};
