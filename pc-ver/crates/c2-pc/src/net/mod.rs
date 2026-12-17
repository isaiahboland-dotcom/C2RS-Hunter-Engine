//! Multiplayer network session adapters (P6: observer client, P9: active hunter client).
//!
//! All multiplayer networking in `c2-pc` is gated behind `#[cfg(feature = "multiplayer")]`.

pub mod hunter;
pub mod observer;

pub use hunter::HunterSession;
pub use observer::ObserverSession;
