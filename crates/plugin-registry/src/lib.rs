//! Native plugin adapters and list reconciliation, adapted from the Apache-2.0
//! registry of acaprino/muro v0.0.14. Only explicitly listed plugins are resolved.
mod holds;
mod native;
mod process_tree;
mod service;
mod sources;
mod storage;
mod sync_status;

pub use native::HARNESSES;
pub use service::request;
