//! Local-only, synthetic account ledger. All public views come from one domain service.
#![forbid(unsafe_code)]
mod api;
mod data;
mod projection;

pub use api::{app, schema_sdl};
pub use data::{Ledger, Problem};
pub use projection::{Entry, Statement};

pub mod roster;
