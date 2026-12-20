//! romhop core: no GUI/CLI dependencies, sync (no async runtime). See docs/superpowers/specs/2026-11-30-rust-rewrite-design.md.
pub mod cancel;
pub mod config;
pub mod download;
pub mod error;
pub(crate) mod fsutil;
pub mod library;
pub mod local_index;
pub mod mapping_cache;
pub mod model;
pub mod paths;
pub mod platform_map;
pub mod platform_names;
pub mod platform_resolve;
pub mod romm_client;
mod romm_content;
pub mod scan;
pub mod token;

pub use cancel::CancelToken;
pub use error::{Error, Result};
pub use model::{Overrides, Rom, RomStream};
