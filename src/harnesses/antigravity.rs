//! Antigravity CLI (`agy`): one SQLite database per conversation under
//! `~/.gemini/antigravity-cli/conversations`. A source only for now (ADR-0006): mukade reads its
//! conversations and writes none.

use super::{Harness, StoreStats};
use crate::hop::HopError;
use crate::model::{HarnessId, Session};
use crate::reader::Reader;
use crate::roots::StoreRoots;
use crate::summary::{Reply, SummarizeOpts, SummaryCommand};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Why `--compaction summary` is refused for an Antigravity CLI conversation.
const NO_SUMMARY: &str = "--compaction summary is not available from an Antigravity CLI \
                          conversation: agy has no run that saves nothing (`agy -p` always records \
                          a conversation). Hop the whole conversation, or use --compaction native";

pub(super) struct Antigravity;

impl Harness for Antigravity {
    fn id(&self) -> HarnessId {
        HarnessId::Antigravity
    }

    /// winget's package on Windows (seen on the owner's machine). Elsewhere the official script is
    /// not verified, so no command is named. agy is not an npm package and its store cannot be
    /// isolated: it has no sandbox install.
    fn system_install_command(&self) -> Option<&'static str> {
        cfg!(windows).then_some("winget install Google.AntigravityCLI")
    }

    fn reader(&self) -> &'static dyn Reader {
        &crate::reader::antigravity::Antigravity
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<Session> {
        crate::reader::antigravity::read_file(path)
    }

    fn user_origin(&self, raw: Option<&Value>) -> crate::reader::origin::Origin {
        raw.map_or(crate::reader::origin::Origin::Unknown, |row| {
            crate::reader::antigravity::user_origin(row)
        })
    }

    fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path> {
        roots.agy_home.as_deref()
    }

    fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf> {
        &mut roots.agy_home
    }

    /// Nothing: agy has no variable that moves its store (it ignores `HOME` and `USERPROFILE` on
    /// Windows), and `MUKADE_AGY_HOME` is mukade's own.
    fn apply_store_env(&self, _roots: &StoreRoots, _command: &mut std::process::Command) {}

    fn store_stats(&self, roots: &StoreRoots) -> StoreStats {
        super::listed_stats(self, roots)
    }

    fn summary_command(
        &self,
        _session: &Session,
        _opts: &SummarizeOpts,
        _scratch: &Path,
    ) -> Result<SummaryCommand, HopError> {
        Err(HopError::Unsupported(NO_SUMMARY.into()))
    }

    fn parse_summary_reply(
        &self,
        _stdout: &str,
        _output_file: Option<&str>,
    ) -> Result<Reply, String> {
        Err("Antigravity CLI has no summary run".into())
    }
}
