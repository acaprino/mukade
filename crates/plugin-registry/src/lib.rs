//! Native plugin adapters and list reconciliation, adapted from the Apache-2.0
//! registry of acaprino/muro v0.0.14. Only explicitly listed plugins are resolved.
pub mod ai;
mod holds;
pub mod instructions;
mod native;
pub mod process_tree;
pub mod projects;
pub mod service;
mod sources;
mod storage;
mod sync_status;
pub mod watch;

pub use native::{HARNESSES, unwrap_npm_launcher};
pub use service::request;

pub use storage::seen_hashes;
pub use storage::tree_hash as artifact_digest;

mod fleet;
