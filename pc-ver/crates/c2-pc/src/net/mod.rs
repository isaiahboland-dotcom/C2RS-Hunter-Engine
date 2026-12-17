//! Multiplayer network session adapters (P6: read-only observer client).
//!
//! All multiplayer networking in `c2-pc` is gated behind `#[cfg(feature = "multiplayer")]`.

pub mod observer;

pub use observer::ObserverSession;
