//! Visual Studio Code Copilot Chat: source-only, reading `workspaceStorage/*/chatSessions/` and
//! `globalStorage/emptyWindowChatSessions/` under VS Code's `User` directory.

use super::{Harness, StoreStats};
use crate::hop::HopError;
use crate::model::{HarnessId, Session};
use crate::reader::Reader;
use crate::roots::StoreRoots;
use crate::summary::{Reply, SummarizeOpts, SummaryCommand};
use serde_json::Value;
use std::path::{Path, PathBuf};

const NO_SUMMARY: &str = "--compaction summary is not available from a VS Code Copilot session: \
                          VS Code Copilot has no headless summary runner. Keep the whole session \
                          by omitting the compaction options";

pub(super) struct VsCodeCopilot;

impl Harness for VsCodeCopilot {
    fn id(&self) -> HarnessId {
        HarnessId::VsCodeCopilot
    }

    fn reader(&self) -> &'static dyn Reader {
        &crate::reader::vscode_copilot::VsCodeCopilot
    }

    fn read_file(&self, path: &Path) -> anyhow::Result<Session> {
        crate::reader::vscode_copilot::read_file(path)
    }

    fn user_origin(&self, raw: Option<&Value>) -> crate::reader::origin::Origin {
        raw.map_or(crate::reader::origin::Origin::Unknown, |row| {
            crate::reader::vscode_copilot::user_origin(row)
        })
    }

    fn store_root<'a>(&self, roots: &'a StoreRoots) -> Option<&'a Path> {
        roots.vscode_copilot_home.as_deref()
    }

    fn store_root_mut<'a>(&self, roots: &'a mut StoreRoots) -> &'a mut Option<PathBuf> {
        &mut roots.vscode_copilot_home
    }

    /// Nothing: VS Code has no variable that moves only its Copilot chat store;
    /// `MUKADE_VSCODE_COPILOT_HOME` is mukade's own.
    fn apply_store_env(&self, _roots: &StoreRoots, _command: &mut std::process::Command) {}

    fn store_stats(&self, roots: &StoreRoots) -> StoreStats {
        match self.reader().list(roots) {
            Ok(sessions) => StoreStats {
                sessions: Ok(sessions.len()),
                forks: None,
            },
            Err(error) => StoreStats {
                sessions: Err(error.to_string()),
                forks: None,
            },
        }
    }

    fn resume_refusal(&self, _info: &crate::reader::SessionInfo) -> Option<String> {
        Some("VS Code Copilot has no terminal resume command: open the chat in VS Code".into())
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
        Err("VS Code Copilot has no summary run".into())
    }
}
