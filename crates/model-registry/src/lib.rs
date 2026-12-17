//! Validated chat-model snapshots. No network, provider SDK, credentials or request history.
mod ingest;
mod store;
pub use ingest::{clean_text, is_safe_display_char, valid_id};
use serde::{Deserialize, Serialize};
pub use store::Registry;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub provider: String,
    pub model: String,
}

impl Reference {
    pub fn new(provider: &str, model: &str) -> Option<Self> {
        (valid_id(provider) && !provider.contains('/') && valid_id(model)).then(|| Self {
            provider: provider.into(),
            model: model.into(),
        })
    }

    pub fn parse(spec: &str) -> Option<Self> {
        let (provider, model) = spec.split_once('/')?;
        Self::new(provider, model)
    }

    pub fn spec(&self) -> String {
        format!("{}/{}", self.provider, self.model)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Variant {
    #[serde(flatten)]
    pub reference: Reference,
    pub provider_name: Option<String>,
    pub name: Option<String>,
    pub family: Option<String>,
    pub canonical: Option<String>,
    pub npm: Option<String>,
    pub api: Option<String>,
    pub shape: Option<String>,
    pub context: Option<u32>,
    pub output: Option<u32>,
    pub tools: Option<bool>,
    pub structured: Option<bool>,
    pub reasoning: Option<bool>,
    pub images: Option<bool>,
    pub efforts: Option<Vec<String>>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub id: i64,
    pub fetched_at: String,
    pub checked_at: String,
    pub source_url: String,
    pub etag: Option<String>,
    pub sha256: String,
    pub bytes: u32,
    pub providers: u32,
    pub variants: u32,
    pub skipped: u32,
    pub reason: Option<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Status {
    pub current: Option<Snapshot>,
    pub previous: Option<Snapshot>,
    pub rejected: Option<Snapshot>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Applied,
    Unchanged,
    Rejected(&'static str),
}
