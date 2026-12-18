//! Remote members of a room (ADR-0007): a model reached over an API takes part in a room as one
//! more member, beside the harness instances.
//!
//! A remote member joins with the member credential as harness [`HARNESS`], waits for messages
//! addressed to it, answers the senders with one message per batch through the endpoint profile's
//! provider, and acknowledges the batch. It has no tools, no files and no native session. The
//! provider is called only through [`provider`], the one module that names `genai`; what the model
//! reads is built and masked by [`context`]; the profiles are read and written by [`profile`].
//!
//! Moving a session never comes here: a hop, a summary, native compaction, an export or an import
//! makes no remote call.

pub mod context;
pub mod mcp;
pub mod member;
pub mod plan;
pub mod profile;
pub(crate) mod prompt;
pub mod provider;
pub mod registry;
pub mod vault;
pub(crate) mod vision;

pub use context::{Context, Turn, TurnRole};
pub use member::{Member, Outcome, Settings};
pub use profile::{Endpoint, Endpoints, OutputField, Protocol};
pub use provider::{
    Conversation, DEFAULT_SCHEMA_NAME, Model, ProviderError, RemoteModel, RemoteModelsPage, Reply,
    ResponseSchema, ToolCall, ToolDef, ToolResult, TurnOutcome, Usage,
};

/// The harness label every remote member joins with: it marks the member as remote in `members`,
/// in the join event and in an export.
pub const HARNESS: &str = "remote";
