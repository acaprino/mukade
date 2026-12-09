//! Claude Code subagent sessions: `projects/<p>/<parent-id>/subagents/agent-<agentId>.jsonl`,
//! every conversation row `isSidechain`, beside `agent-<agentId>.meta.json`, which names the agent
//! type, a description and the parent's call that started it. A child of a child is filed flat in
//! the root session's folder, its meta.json naming the agent that spawned it (`parentAgentId`).
//!
//! The agent id is unique only inside its parent, so a child's id is `<parent-id>.<agentId>`.

use crate::model::ParentKind;
use anyhow::{Context, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// What a subagent's meta.json says about it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct AgentMeta {
    /// `agentType`: the agent it ran as (`Explore`, `general-purpose`, `in_process_teammate`, …).
    pub agent_type: Option<String>,
    /// `description`: the short task the parent gave it, the name Claude Code shows it under.
    pub description: Option<String>,
    /// `toolUseId`: the parent's `Agent` call. A teammate has none.
    pub tool_use_id: Option<String>,
    /// `parentAgentId`: the agent that spawned it, for a child of a child.
    pub parent_agent_id: Option<String>,
}

/// The qualified id of agent `agent` of session `parent`.
pub(super) fn qualified(parent: &str, agent: &str) -> String {
    format!("{parent}.{agent}")
}

/// A qualified id's parent session id and agent id. A session id has no `.`; an agent id may.
pub(super) fn split(id: &str) -> Option<(&str, &str)> {
    // Each part becomes a path segment: a separator or a `..` would leave the store.
    let segment = |part: &str| !part.is_empty() && !part.contains(['/', '\\']) && part != "..";
    id.split_once('.')
        .filter(|(parent, agent)| segment(parent) && segment(agent))
}

/// The agent id a transcript's file name gives: `agent-<agentId>.jsonl`.
pub(super) fn agent_id_of(transcript: &Path) -> Option<&str> {
    transcript
        .file_name()?
        .to_str()?
        .strip_prefix("agent-")?
        .strip_suffix(".jsonl")
        .filter(|agent| !agent.is_empty())
}

/// Whether `file` is a subagent transcript: `agent-<agentId>.jsonl` in a `subagents` folder.
pub(super) fn is_transcript(file: &Path) -> bool {
    agent_id_of(file).is_some()
        && file
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|folder| folder == "subagents")
}

/// The meta.json beside a transcript.
pub(super) fn meta_file(transcript: &Path) -> Option<PathBuf> {
    let agent = agent_id_of(transcript)?;
    Some(transcript.with_file_name(format!("agent-{agent}.meta.json")))
}

/// The meta.json beside a transcript. `None` when there is none or it is not a JSON object.
pub(super) fn agent_meta(transcript: &Path) -> Option<AgentMeta> {
    read_meta(&meta_file(transcript)?)
}

/// What the meta.json `file` says. `None` when it cannot be read or is not a JSON object.
pub(super) fn read_meta(file: &Path) -> Option<AgentMeta> {
    let text = std::fs::read_to_string(file).ok()?;
    let doc: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let text_at = |key: &str| {
        doc.get(key)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    doc.is_object().then(|| AgentMeta {
        agent_type: text_at("agentType"),
        description: text_at("description"),
        tool_use_id: text_at("toolUseId"),
        parent_agent_id: text_at("parentAgentId"),
    })
}

impl AgentMeta {
    /// The cache entry of a meta.json: its stamp, then the fields it gave (`None`: no object).
    pub(super) fn to_entry(meta: Option<&AgentMeta>, size: u64, modified: u64) -> Value {
        let mut entry = serde_json::Map::new();
        entry.insert("s".into(), size.into());
        entry.insert("m".into(), modified.into());
        if let Some(meta) = meta {
            entry.insert("o".into(), true.into());
            for (key, value) in [
                ("t", &meta.agent_type),
                ("d", &meta.description),
                ("u", &meta.tool_use_id),
                ("p", &meta.parent_agent_id),
            ] {
                if let Some(value) = value {
                    entry.insert(key.into(), value.clone().into());
                }
            }
        }
        Value::Object(entry)
    }

    /// The meta.json a cache entry remembers, when the file still has the stamp it was read at:
    /// `Some(None)` for a file that held no object.
    pub(super) fn from_entry(entry: &Value, size: u64, modified: u64) -> Option<Option<AgentMeta>> {
        if entry.get("s")?.as_u64()? != size || entry.get("m")?.as_u64()? != modified {
            return None;
        }
        if entry.get("o").and_then(Value::as_bool) != Some(true) {
            return Some(None);
        }
        let text = |key: &str| entry.get(key).and_then(Value::as_str).map(str::to_owned);
        Some(Some(AgentMeta {
            agent_type: text("t"),
            description: text("d"),
            tool_use_id: text("u"),
            parent_agent_id: text("p"),
        }))
    }
}

/// Where a child came from: the agent that spawned it, when its meta.json names one, else its
/// root session; and how, with the call and the agent type its meta.json records.
pub(super) fn lineage(session: &str, meta: Option<&AgentMeta>) -> (String, ParentKind) {
    let parent = match meta.and_then(|m| m.parent_agent_id.as_deref()) {
        Some(agent) => qualified(session, agent),
        None => session.to_string(),
    };
    let agent = meta.and_then(|m| m.agent_type.clone());
    let kind = ParentKind::Spawn {
        call_id: meta.and_then(|m| m.tool_use_id.clone()),
        // A `fork` agent continues the parent's conversation (its file opens with a reference to
        // it), where any other agent starts from its own prompt.
        inherits_context: agent.as_deref() == Some("fork"),
        agent,
    };
    (parent, kind)
}

/// The entries of `dir`; none when it does not exist.
fn entries(dir: &Path) -> Result<Vec<std::fs::DirEntry>> {
    match std::fs::read_dir(dir) {
        Ok(entries) => entries
            .collect::<std::io::Result<Vec<_>>>()
            .with_context(|| format!("read {}", dir.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).with_context(|| format!("read {}", dir.display())),
    }
}

/// Every `subagents` folder under a `projects/` folder, with the id of the session whose folder
/// it is in.
fn folders(projects: &Path) -> Result<Vec<(PathBuf, String)>> {
    let mut out = Vec::new();
    for project in entries(projects)? {
        if !project.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        for session in entries(&project.path())? {
            if !session.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let Some(parent) = session.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let folder = session.path().join("subagents");
            if folder.is_dir() {
                out.push((folder, parent));
            }
        }
    }
    Ok(out)
}

/// Every subagent transcript under a `projects/` folder, with the id of the session whose folder
/// it is in, in a stable order.
pub(super) fn transcripts(projects: &Path) -> Result<Vec<(PathBuf, String)>> {
    let mut out = Vec::new();
    for (folder, parent) in folders(projects)? {
        for file in entries(&folder)? {
            let path = file.path();
            if file.file_type().is_ok_and(|t| t.is_file()) && agent_id_of(&path).is_some() {
                out.push((path, parent.clone()));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The agent id a meta.json's file name gives: `agent-<agentId>.meta.json`.
fn agent_id_of_meta(meta: &Path) -> Option<&str> {
    meta.file_name()?
        .to_str()?
        .strip_prefix("agent-")?
        .strip_suffix(".meta.json")
        .filter(|agent| !agent.is_empty())
}

/// Every subagent under a `projects/` folder that has a meta.json and no transcript beside it (one
/// Claude Code registered and never wrote, or whose transcript was deleted): the meta.json, the id
/// of the session whose folder it is in, and the agent id, in a stable order.
pub(super) fn metas_without_transcript(projects: &Path) -> Result<Vec<(PathBuf, String, String)>> {
    let mut out = Vec::new();
    for (folder, parent) in folders(projects)? {
        for file in entries(&folder)? {
            let path = file.path();
            let Some(agent) = agent_id_of_meta(&path).map(str::to_owned) else {
                continue;
            };
            if file.file_type().is_ok_and(|t| t.is_file())
                && !folder.join(format!("agent-{agent}.jsonl")).exists()
            {
                out.push((path, parent.clone(), agent));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The transcripts of agent `agent` of session `parent`, matched exactly, in every project.
pub(super) fn find(projects: &Path, parent: &str, agent: &str) -> Vec<PathBuf> {
    let name = format!("agent-{agent}.jsonl");
    let Ok(entries) = std::fs::read_dir(projects) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|project| project.path().join(parent).join("subagents").join(&name))
        .filter(|file| file.is_file())
        .collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_qualified_id_never_names_a_path() {
        assert_eq!(split("s-1./x"), None);
        assert_eq!(split(r"s-1.a\x"), None);
        assert_eq!(split("s-1..."), None);
        assert_eq!(split("..a1"), None);
        assert_eq!(split("s-1.a1.b"), Some(("s-1", "a1.b")));
    }

    #[test]
    fn a_qualified_id_splits_at_its_first_dot() {
        assert_eq!(split("s-1.a1"), Some(("s-1", "a1")));
        assert_eq!(split("s-1.amate.x-1"), Some(("s-1", "amate.x-1")));
        assert_eq!(split("s-1"), None);
        assert_eq!(split(".a1"), None);
        assert_eq!(split("s-1."), None);
    }

    #[test]
    fn only_an_agent_jsonl_in_a_subagents_folder_is_a_transcript() {
        let folder = Path::new("p").join("s").join("subagents");
        assert!(is_transcript(&folder.join("agent-a1.jsonl")));
        assert!(!is_transcript(&folder.join("agent-a1.meta.json")));
        assert!(!is_transcript(&folder.join("agent-a1.forked-skill.json")));
        assert!(!is_transcript(&folder.join("agent-.jsonl")));
        assert!(!is_transcript(&Path::new("p").join("agent-a1.jsonl")));
        assert_eq!(agent_id_of(&folder.join("agent-a1.jsonl")), Some("a1"));
    }

    #[test]
    fn a_fork_agent_inherits_its_parents_context() {
        let fork = AgentMeta {
            agent_type: Some("fork".into()),
            ..AgentMeta::default()
        };
        assert!(matches!(
            lineage("s-1", Some(&fork)).1,
            ParentKind::Spawn {
                inherits_context: true,
                ..
            }
        ));
        let explore = AgentMeta {
            agent_type: Some("Explore".into()),
            ..AgentMeta::default()
        };
        assert!(matches!(
            lineage("s-1", Some(&explore)).1,
            ParentKind::Spawn {
                inherits_context: false,
                ..
            }
        ));
    }

    #[test]
    fn a_child_of_a_child_names_the_agent_that_spawned_it() {
        let meta = AgentMeta {
            agent_type: Some("Explore".into()),
            tool_use_id: Some("toolu_1".into()),
            parent_agent_id: Some("a9".into()),
            ..AgentMeta::default()
        };
        assert_eq!(
            lineage("s-1", Some(&meta)),
            (
                "s-1.a9".to_string(),
                ParentKind::Spawn {
                    call_id: Some("toolu_1".into()),
                    agent: Some("Explore".into()),
                    inherits_context: false,
                }
            )
        );
        assert_eq!(
            lineage("s-1", None),
            ("s-1".to_string(), ParentKind::spawn())
        );
    }
}
