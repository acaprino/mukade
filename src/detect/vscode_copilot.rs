//! VS Code Copilot Chat's store: `workspaceStorage/<hash>/chatSessions/*.{jsonl,json}` and
//! `globalStorage/emptyWindowChatSessions/*.{jsonl,json}`.

use super::folder::Folder;
use super::layout::StoreLayout;
use crate::model::HarnessId;
use std::path::Path;

pub(crate) struct VsCodeCopilotLayout;

impl StoreLayout for VsCodeCopilotLayout {
    fn harness(&self) -> HarnessId {
        HarnessId::VsCodeCopilot
    }

    fn evidence(&self, folder: &Folder) -> Vec<String> {
        let mut evidence = Vec::new();
        let mut ws_sessions = 0usize;
        if let Some(ws_root) = folder.folder("workspaceStorage")
            && let Ok(entries) = std::fs::read_dir(&ws_root)
        {
            for entry in entries.flatten() {
                let cs = entry.path().join("chatSessions");
                ws_sessions += count_chat_files(&cs);
            }
        }
        if ws_sessions > 0 {
            evidence.push(format!(
                "workspaceStorage/*/chatSessions/ holds {ws_sessions} VS Code Copilot session(s)"
            ));
        }
        if let Some(global) = folder.folder("globalStorage") {
            let empty_sessions = count_chat_files(&global.join("emptyWindowChatSessions"));
            if empty_sessions > 0 {
                evidence.push(format!(
                    "globalStorage/emptyWindowChatSessions/ holds {empty_sessions} VS Code Copilot session(s)"
                ));
            }
        }
        evidence
    }

    fn session_folders(&self) -> &'static [&'static str] {
        &["workspaceStorage", "globalStorage"]
    }
}

fn count_chat_files(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| {
            let path = entry.path();
            path.is_file()
                && matches!(
                    path.extension().and_then(|e| e.to_str()),
                    Some("jsonl" | "json")
                )
        })
        .count()
}

#[cfg(test)]
mod tests {
    use crate::detect::detect_store;
    use crate::detect::tests::{scratch, touch};
    use crate::model::HarnessId;

    #[test]
    fn a_vscode_user_folder_is_recognized_by_its_chat_sessions() {
        let dir = scratch("vscode-copilot");
        touch(
            &dir.join("workspaceStorage")
                .join("abc123")
                .join("chatSessions")
                .join("sess-1.jsonl"),
            b"",
        );
        let found = detect_store(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].harness, HarnessId::VsCodeCopilot);
    }
}
