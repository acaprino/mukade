//! Deterministic Fleet Surface compilation, uniform Umbrella Folding, and managed Codex AGENTS.md
//! synchronization across active Mukade plugins on a target harness (ADR-0045).
//!
//! Operates strictly on verified adapter trees without LLM calls or mutating `.mp` archives or
//! `project-cache`. Derived staged artifacts live under `<data_dir>/artifacts/<derived_digest>/plugin`.

use crate::{native, storage::*};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub(crate) const CODEX_AGENTS_BEGIN: &str = "<!-- mukade:system:begin -->";
pub(crate) const CODEX_AGENTS_END: &str = "<!-- mukade:system:end -->";

const LEGACY_BEGIN: &str = "<!-- muro:system:begin -->";
const LEGACY_END: &str = "<!-- muro:system:end -->";
const LAUNCHERS: [&str; 2] = ["mukade.py", "muro.py"];

const ANTIGRAVITY_RULES_LIMIT: usize = 24_000;
const ANTIGRAVITY_POLICY_TIMEOUT: u64 = 30;
const FACTORY_CLASSIFY_RULES: &str = include_str!("../../../factory/prompts/classify.md");

const WORKING_DIRECTORY: &str = "Work in the current checkout. Reuse its dependencies and valid build outputs, and run checks scoped to the task. If the user explicitly requests an isolated checkout, use a Git worktree. For that request, reuse the worktree already assigned to this task. If a new worktree is needed, use the host's native Git worktree tool when available, or run `git worktree add` if the host has no such tool. Use one directory in system temp only when a tool needs scratch files. When the task ends or fails, remove only the scratch files you created in that directory. The coordinator's state directory is reserved for its own metadata.";

const ANTIGRAVITY_POLICY_HOOK: &str = "\"\"\"Generated: print this plugin's policy for agy's SessionStart hook. Reads only ../policy.md.\"\"\"\nimport json\nimport sys\nfrom pathlib import Path\n\ntext = (Path(__file__).resolve().parent.parent / \"policy.md\").read_text(encoding=\"utf-8\")\nsys.stdout.buffer.write(json.dumps({\"injectSteps\": [{\"systemMessage\": {\"systemMessage\": text}}]},\n                                   ensure_ascii=False).encode(\"utf-8\"))\n";

#[derive(Debug, Clone)]
pub(crate) struct MukadeCapability {
    pub id: String,
    pub title: String,
    pub when: String,
    pub after: Vec<String>,
    pub reads: Vec<String>,
    pub needs_capabilities: Vec<String>,
    pub outputs: Vec<String>,
    pub intent_ids: Vec<String>,
    pub resumable: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct MukadeEntry {
    pub name: String,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct MukadePackageMeta {
    pub slug: String,
    pub name: String,
    pub command: String,
    pub description: String,
    pub install_policy: String,
    pub replaces: Vec<String>,
    pub capabilities: Vec<MukadeCapability>,
    pub entries: Vec<MukadeEntry>,
    pub always_on: String,
    pub native_classify: bool,
}

impl MukadePackageMeta {
    pub(crate) fn unfolded_skill_count(&self) -> usize {
        if self.capabilities.is_empty() {
            0
        } else if self.entries.is_empty() {
            1
        } else {
            self.entries.len() + 1
        }
    }

    pub(crate) fn exposed_skill_count(&self, folded: bool) -> usize {
        if self.capabilities.is_empty() {
            0
        } else if folded || self.entries.is_empty() {
            1
        } else {
            self.entries.len() + 1
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct CodexAgentsPlan {
    pub before_sha256: Option<String>,
    pub desired_content: Option<String>,
    pub needs_change: bool,
}

fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_file())
}

fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_dir())
}

fn normalize_lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

fn string_vec(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            item.as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        })
        .collect()
}

fn parse_capability_file(path: &Path) -> Result<MukadeCapability> {
    let raw = normalize_lf(&fs::read_to_string(path)?);
    let mut lines = raw.lines();
    ensure!(
        lines.next().map(str::trim) == Some("---"),
        "{}: missing capability frontmatter",
        path.display()
    );
    let mut front_lines = Vec::new();
    let mut found_end = false;
    for line in &mut lines {
        if line.trim() == "---" {
            found_end = true;
            break;
        }
        front_lines.push(line);
    }
    ensure!(
        found_end,
        "{}: unterminated capability frontmatter",
        path.display()
    );
    let body_lines: Vec<&str> = lines.collect();

    let mut front = serde_json::Map::new();
    for line in front_lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (key, raw_val) = trimmed
            .split_once(':')
            .with_context(|| format!("{}: malformed frontmatter line", path.display()))?;
        let raw_val = raw_val.trim();
        let parsed = match serde_json::from_str::<Value>(raw_val) {
            Ok(val) => val,
            Err(_) => {
                let unquoted = raw_val
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .or_else(|| {
                        raw_val
                            .strip_prefix('\'')
                            .and_then(|s| s.strip_suffix('\''))
                    })
                    .unwrap_or(raw_val);
                Value::String(unquoted.to_owned())
            }
        };
        front.insert(key.trim().to_owned(), parsed);
    }

    let id = front
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .with_context(|| format!("{}: missing capability id", path.display()))?
        .to_owned();
    let title = body_lines
        .iter()
        .find_map(|line| line.strip_prefix("# ").map(|h| h.trim().to_owned()))
        .unwrap_or_else(|| id.clone());
    let when = front
        .get("when")
        .and_then(Value::as_str)
        .unwrap_or("—")
        .to_owned();
    let after = front.get("after").map_or_else(Vec::new, string_vec);
    let reads = front.get("reads").map_or_else(Vec::new, string_vec);
    let outputs = front.get("outputs").map_or_else(Vec::new, string_vec);
    let needs_capabilities = front
        .get("needs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item["capability"].as_str().map(str::to_owned))
        .collect();
    let intent_ids = front
        .get("intents")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item["id"].as_str().map(str::to_owned))
        .collect();
    let resumable = front
        .get("resumable")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    Ok(MukadeCapability {
        id,
        title,
        when,
        after,
        reads,
        needs_capabilities,
        outputs,
        intent_ids,
        resumable,
    })
}

fn read_capabilities(cap_dir: &Path) -> Result<Vec<MukadeCapability>> {
    if !is_real_dir(cap_dir) {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = fs::read_dir(cap_dir)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.extension().and_then(|e| e.to_str()) == Some("md") && is_regular_file(path)
        })
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| parse_capability_file(path))
        .collect()
}

fn read_entries(entries_path: &Path) -> Result<Vec<MukadeEntry>> {
    if !is_regular_file(entries_path) {
        return Ok(Vec::new());
    }
    let doc: Value = serde_json::from_slice(&fs::read(entries_path)?)?;
    let mut out = Vec::new();
    for item in doc["entries"].as_array().into_iter().flatten() {
        if let Some(name) = item["name"].as_str().filter(|s| !s.is_empty()) {
            out.push(MukadeEntry {
                name: name.to_owned(),
                capabilities: string_vec(&item["capabilities"]),
            });
        }
    }
    Ok(out)
}

/// Inspect an adapter root and parse Mukade coordinator package metadata when present.
/// Non-Mukade native plugins and `hermes-mcp` companions return `Ok(None)`.
pub(crate) fn read_mukade_package(adapter_dir: &Path) -> Result<Option<MukadePackageMeta>> {
    let skills_dir = adapter_dir.join("skills");
    if !is_real_dir(&skills_dir) {
        return Ok(None);
    }
    let mut coordinator_dir: Option<PathBuf> = None;
    for entry in fs::read_dir(&skills_dir)? {
        let entry = entry?;
        let candidate = entry.path();
        if is_real_dir(&candidate)
            && is_regular_file(&candidate.join("sources.json"))
            && LAUNCHERS
                .iter()
                .any(|name| is_regular_file(&candidate.join(name)))
        {
            coordinator_dir = Some(candidate);
            break;
        }
    }
    let Some(skill_dir) = coordinator_dir else {
        return Ok(None);
    };

    let manifest: Value = serde_json::from_slice(&fs::read(skill_dir.join("sources.json"))?)?;
    let plugin = &manifest["plugin"];
    let (Some(slug), Some(name), Some(command)) = (
        plugin["slug"].as_str().filter(|s| !s.is_empty()),
        plugin["name"].as_str().filter(|s| !s.is_empty()),
        plugin["command"].as_str().filter(|s| !s.is_empty()),
    ) else {
        return Ok(None);
    };
    crate::storage::id(slug)?;
    crate::storage::id(command)?;

    let capabilities = read_capabilities(&skill_dir.join("capabilities"))?;
    let entries = read_entries(&skill_dir.join("entries.json"))?;
    let always_on = if is_regular_file(&skill_dir.join("delivery.json")) {
        let delivery: Value = serde_json::from_slice(&fs::read(skill_dir.join("delivery.json"))?)?;
        delivery["always_on"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_owned()
    } else {
        String::new()
    };
    let classify_path = skill_dir.join("prompts").join("classify.md");
    let uses_factory_runtime = ["mukade", "muro"]
        .iter()
        .any(|name| is_regular_file(&skill_dir.join(format!("{name}-runtime.zip"))))
        || ["mukade", "muro"]
            .iter()
            .all(|name| !is_real_dir(&skill_dir.join(name)));
    let has_native_entry_prose = entries.iter().any(|entry| {
        fs::read_to_string(skills_dir.join(&entry.name).join("SKILL.md"))
            .is_ok_and(|md| md.contains("For one authorized, independent operation"))
    });
    let native_classify = has_native_entry_prose
        || (uses_factory_runtime
            && is_regular_file(&classify_path)
            && fs::read_to_string(&classify_path)
                .map(|text| {
                    let text = text.replacen(
                        "You are the host AI executing Muro.",
                        "You are the host AI executing Mukade.",
                        1,
                    );
                    normalize_lf(&text) == normalize_lf(FACTORY_CLASSIFY_RULES)
                })
                .unwrap_or(false));

    Ok(Some(MukadePackageMeta {
        slug: slug.to_owned(),
        name: name.to_owned(),
        command: command.to_owned(),
        description: plugin["description"].as_str().unwrap_or("").to_owned(),
        install_policy: plugin["install_policy"]
            .as_str()
            .unwrap_or("auto")
            .to_owned(),
        replaces: string_vec(&plugin["replaces"]),
        capabilities,
        entries,
        always_on,
        native_classify,
    }))
}

/// Compile one shared `# Mukade system` block across canonically ordered Mukade packages.
pub(crate) fn fleet_system_block(packages: &[MukadePackageMeta], folded: bool) -> String {
    system_block(packages, folded, false)
}

fn system_block(packages: &[MukadePackageMeta], folded: bool, prefer_native: bool) -> String {
    let with_skills: Vec<&MukadePackageMeta> = packages
        .iter()
        .filter(|p| !p.capabilities.is_empty())
        .collect();
    if with_skills.is_empty() {
        return String::new();
    }
    let mut lines = vec![
        "# Mukade system".to_owned(),
        String::new(),
        "These plugins built with Mukade are active on this host so that the work of the skills and plugins they absorb is done through these skills:".to_owned(),
        String::new(),
    ];
    for pkg in &with_skills {
        if !folded && !pkg.entries.is_empty() {
            for entry in &pkg.entries {
                let covered: Vec<&str> = entry
                    .capabilities
                    .iter()
                    .map(|cid| {
                        pkg.capabilities
                            .iter()
                            .find(|c| &c.id == cid)
                            .map_or(cid.as_str(), |c| c.title.as_str())
                    })
                    .collect();
                lines.push(format!(
                    "- `{}` ({}): {}",
                    entry.name,
                    pkg.name,
                    covered.join("; ")
                ));
            }
            lines.push(format!(
                "- `{}` ({}): the whole {} catalog, when the work spans several `{}-*` skills or none of them fits",
                pkg.command, pkg.name, pkg.name, pkg.command
            ));
        } else {
            let covered: Vec<&str> = pkg.capabilities.iter().map(|c| c.title.as_str()).collect();
            lines.push(format!(
                "- `{}` ({}): {}",
                pkg.command,
                pkg.name,
                covered.join("; ")
            ));
        }
    }

    let with_replaces: Vec<&MukadePackageMeta> =
        packages.iter().filter(|p| !p.replaces.is_empty()).collect();
    if !with_replaces.is_empty() {
        lines.push(String::new());
        lines.push(
            "Absorbed originals replaced by active Mukade plugins (never invoke directly):"
                .to_owned(),
        );
        for pkg in &with_replaces {
            lines.push(format!(
                "- {} (`{}`): {}",
                pkg.name,
                pkg.command,
                pkg.replaces.join(", ")
            ));
        }
    }

    let rules = fleet_system_rules(
        &with_skills,
        folded,
        !with_replaces.is_empty(),
        prefer_native,
    );
    lines.push(String::new());
    for (index, rule) in rules.iter().enumerate() {
        lines.push(format!("{}. {rule}", index + 1));
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn fleet_system_rules(
    with_skills: &[&MukadePackageMeta],
    folded: bool,
    has_replaces: bool,
    prefer_native: bool,
) -> Vec<String> {
    let mut rules = if prefer_native {
        vec!["Use these packaged methods only for work the selected native workflows do not cover. Never repeat a native step through a package.".to_owned()]
    } else {
        vec![
        "Before you do work one of these skills covers, invoke that skill: when the work is the request, when it comes up inside a larger task, and for each later change to it. Do not do it by hand first. Skip invocation only for a trivial, self-contained edit whose exact change the user already specified and that needs none of a skill's method, craft or coordination.".to_owned(),
        "When a request or reported symptom touches more than one domain in this catalog, invoke every matching skill across plugins together before starting, not only the first domain that matches.".to_owned(),
    ]
    };
    if !folded && with_skills.iter().any(|pkg| !pkg.entries.is_empty()) {
        rules.push(
            "Within a multi-skill plugin, name every one of its skills the result needs in the first call; for an independent request, follow the selected skill's own procedure.".to_owned(),
        );
    }
    rules.push(WORKING_DIRECTORY.to_owned());
    rules.push(
        "Tell the user about the work and its choices, not about skills, plans or steps."
            .to_owned(),
    );
    if has_replaces {
        rules.push("Do not invoke any absorbed skill or plugin listed above: the Mukade skills stand in for it.".to_owned());
    }
    rules
}

/// Combined Codex system prompt (`Fleet System Block` + each active Mukade plugin's `always_on` in slug order).
pub(crate) fn codex_system_prompt(packages: &[MukadePackageMeta], prefer_native: bool) -> String {
    let block = system_block(packages, false, prefer_native);
    let mut sections: Vec<&str> = Vec::new();
    if !block.trim().is_empty() {
        sections.push(block.trim());
    }
    for pkg in packages {
        if !pkg.always_on.trim().is_empty() {
            sections.push(pkg.always_on.trim());
        }
    }
    if sections.is_empty() {
        String::new()
    } else {
        format!("{}\n", sections.join("\n\n"))
    }
}

/// Policy payload for one non-Codex Mukade plugin: first canonical slug carries `Fleet System Block + always_on`,
/// while remaining `N - 1` active Mukade plugins carry only their own `always_on`.
pub(crate) fn non_codex_plugin_policy(
    system_block: &str,
    pkg: &MukadePackageMeta,
    is_carrier: bool,
) -> String {
    let own = pkg.always_on.trim();
    if is_carrier {
        let block = system_block.trim();
        match (!block.is_empty(), !own.is_empty()) {
            (true, true) => format!("{block}\n\n{own}\n"),
            (true, false) => format!("{block}\n"),
            (false, true) => format!("{own}\n"),
            (false, false) => String::new(),
        }
    } else if !own.is_empty() {
        format!("{own}\n")
    } else {
        String::new()
    }
}

fn char_len(text: &str) -> usize {
    text.chars().count()
}

fn take_chars(text: &str, max_chars: usize) -> &str {
    match text.char_indices().nth(max_chars) {
        Some((idx, _)) => &text[..idx],
        None => text,
    }
}

/// Standalone single-skill coordinator description (`<= 1024` chars) preserving semantic triggers.
pub(crate) fn folded_skill_description(pkg: &MukadePackageMeta) -> String {
    let custom = pkg.description.trim().replace(':', ";");
    let mut prefix = if !custom.is_empty() {
        let normalized = if custom.to_ascii_lowercase().starts_with("use when") {
            custom
        } else {
            let mut chars = custom.chars();
            match chars.next() {
                Some(first) if !chars.as_str().is_empty() => {
                    format!("Use when {}{}", first.to_lowercase(), chars.as_str())
                }
                _ => custom,
            }
        };
        format!("{}. ", normalized.trim_end_matches('.'))
    } else if !pkg.capabilities.is_empty() {
        let topics: Vec<String> = pkg
            .capabilities
            .iter()
            .map(|cap| {
                if cap.intent_ids.is_empty() {
                    cap.title.clone()
                } else {
                    format!("{} ({})", cap.title, cap.intent_ids.join(", "))
                }
            })
            .collect();
        let joined = topics.join("; ").replace(':', ";");
        if joined.is_empty() {
            String::new()
        } else {
            format!("Use when working on {joined}. ")
        }
    } else {
        String::new()
    };

    let base_suffix = format!(
        "Use {} also when this work comes up inside a larger task.",
        pkg.name
    );
    let suffix = if !pkg.replaces.is_empty() {
        let full_never = format!(
            " Never invoke a skill it absorbs: {}.",
            pkg.replaces.join(", ")
        );
        let short_never = " Never invoke a skill it absorbs (listed in Mukade system).";
        if char_len(&prefix) + char_len(&base_suffix) + char_len(&full_never) <= 1024 {
            format!("{base_suffix}{full_never}")
        } else {
            format!("{base_suffix}{short_never}")
        }
    } else {
        base_suffix
    };

    let budget = 1024usize.saturating_sub(char_len(&suffix));
    if !prefix.is_empty() && char_len(&prefix) > budget {
        let clipped = take_chars(&prefix, budget.saturating_sub(4));
        let word_cut = clipped.rsplit_once(' ').map_or(clipped, |(head, _)| head);
        let trimmed = word_cut.trim_end_matches(['.', ',', ';', ' ']);
        prefix = format!("{trimmed}... ");
    }
    let combined = format!("{prefix}{suffix}");
    take_chars(&combined, 1024).to_owned()
}

fn yaml_scalar(text: &str) -> String {
    let first = text.chars().next();
    let plain = !text.is_empty()
        && text == text.trim()
        && !text.contains(": ")
        && !text.contains(" #")
        && !text.ends_with(':')
        && !text.contains('\n')
        && first.is_some_and(|ch| !"!&*-?[]{}|>@`%\"'#,".contains(ch));
    if plain {
        text.to_owned()
    } else {
        serde_json::to_string(text).unwrap_or_else(|_| format!("\"{}\"", text.replace('"', "\\\"")))
    }
}

fn native_work_section(pkg: &MukadePackageMeta, launcher: &str, server: &str) -> String {
    if !pkg.native_classify || pkg.capabilities.is_empty() {
        return String::new();
    }
    let consumed: BTreeSet<&str> = pkg
        .capabilities
        .iter()
        .flat_map(|c| c.reads.iter().map(String::as_str))
        .collect();
    let mut prerequisites: BTreeSet<&str> = pkg
        .capabilities
        .iter()
        .flat_map(|c| c.after.iter().map(String::as_str))
        .collect();
    prerequisites.extend(
        pkg.capabilities
            .iter()
            .flat_map(|c| c.needs_capabilities.iter().map(String::as_str)),
    );

    let mut lines = Vec::new();
    let mut coordinated_titles = Vec::new();
    for cap in &pkg.capabilities {
        if !cap.after.is_empty()
            || !cap.needs_capabilities.is_empty()
            || cap.resumable
            || cap.when != "—"
        {
            coordinated_titles.push(cap.title.as_str());
            continue;
        }
        let mut details = Vec::new();
        if !cap.reads.is_empty() {
            details.push("load saved inputs first");
        }
        if prerequisites.contains(cap.id.as_str())
            || cap
                .outputs
                .iter()
                .any(|out| consumed.contains(out.as_str()))
        {
            details.push("save outputs for other capabilities");
        }
        let note = if details.is_empty() {
            String::new()
        } else {
            format!(" ({})", details.join(", "))
        };
        lines.push(format!(
            "- [{}](capabilities/{}.md){note}",
            cap.title, cap.id
        ));
    }
    if lines.is_empty() {
        return String::new();
    }
    let mut links = lines.join("\n");
    if !coordinated_titles.is_empty() {
        links.push_str("\n\nUse Coordinated work for ");
        links.push_str(&coordinated_titles.join(", "));
        links.push('.');
    }
    let install = if pkg.install_policy == "confirm" {
        "Name the missing dependency, its official source and destination and ask before installing."
    } else {
        "Announce a missing dependency's source and destination, install it as directed and verify it."
    };
    format!(
        "For one authorized, independent operation, choose the matching procedure.\n\
If the whole result needs more than one procedure, use Coordinated work before starting any part.\n\
Use it also for a proposal, a continuation of mapped work or a request to resume later.\n\n\
{links}\n\n\
1. For a link marked **load saved inputs first**, call `coordinate` on `{server}`\n   \
with action `inputs`, absolute project and capability ID (the filename without .md) before opening it.\n   \
CLI: `python \"{launcher}\" inputs --project \"<project>\" --capability <id>`. Also use this check before\n   \
changing files, sending data or saving a handoff, or if you need `<state_dir>`. For an active map,\n   \
continue under Coordinated work.\n\
2. Open the linked file relative to this skill. Match the intent and exclusions, follow its packaged originals,\n   \
verify tools and hook permissions, and run the applicable intent checks. Use the launcher's folder as\n   \
`<package_root>`. {install} A declined or failed installation blocks only the work that needs it.\n   \
Keep the procedure's chosen engine.\n\
3. Before answering, deliver the declared outputs. If the file prescribes a record, the link says to save\n   \
outputs, or the user asked to save them, submit every output using `coordinate` (action `record`,\n   \
`direct=true`, project, capability, outputs as payload). Each output value is a nonempty string:\n   \
serialize a structured value to a JSON string. CLI: use one line,\n   \
`python \"{launcher}\" record --project \"<project>\" --direct --capability <id> --outputs-json '<json>'`.\n   \
A check you could not run belongs in the evidence. Report a failed handoff.\n"
    )
}

/// Render the standalone single-skill `<command>/SKILL.md` for a folded multi-entry Mukade plugin.
fn folded_umbrella_skill_md(
    pkg: &MukadePackageMeta,
    harness: &str,
    server: &str,
    filename: &str,
) -> String {
    let command = &pkg.command;
    let name = &pkg.name;
    let (launcher, allowed) = if harness == "claude-code" {
        let claude_launcher = format!("${{CLAUDE_PLUGIN_ROOT}}/skills/{command}/{filename}");
        let root = "${CLAUDE_PLUGIN_ROOT}";
        let allow_line = format!(
            "allowed-tools: Bash(python {claude_launcher} *) Bash(python \"{claude_launcher}\" *) \
PowerShell(python {claude_launcher} *) PowerShell(python \"{claude_launcher}\" *) \
Read({root}/**) Read(/{root}/**)\n"
        );
        (claude_launcher, allow_line)
    } else {
        (format!("<skill-directory>/{filename}"), String::new())
    };
    let desc = folded_skill_description(pkg);
    let front = format!(
        "---\nname: {command}\ndescription: {}\n{allowed}---\n",
        yaml_scalar(&desc)
    );
    let intro = format!("{front}\n# {name}\n\n{WORKING_DIRECTORY}\n\n");
    let local_work = native_work_section(pkg, &launcher, server);
    let method = if local_work.is_empty() {
        "This file holds no method. "
    } else {
        "Beyond the procedures linked above, this file holds no method. "
    };
    let install_block = if pkg.install_policy == "confirm" {
        "   When the step needs a runtime dependency that is missing (a package, a\n   \
command-line tool, an application), state in one line what is needed, from\n   \
which official source and where it goes. Ask the user for explicit approval before installing\n   \
any missing runtime dependency; never switch to another engine, and a\n   \
declined or failed install blocks only the work that depends on it."
    } else {
        "   When the step needs a runtime dependency that is missing (a package, a\n   \
command-line tool, an application), install it as the instructions say: state\n   \
in one line what is installed, from where and to where, then check it answers\n   \
and continue. Do not stop to ask whether to install and do not switch to\n   \
another engine; a failed install blocks only the work that depends on it."
    };

    format!(
        "{intro}{local_work}\n\
## Coordinated work\n\n\
For dependencies, multiple operations, resumable work, an active map, or an uncertain match, use the coordinated workflow before starting.\n\
`GUIDE.html` in the `{command}` skill folder documents the available work.\n\n\
This skill holds for the rest of the conversation. For a later request or a part of a larger task you are doing,\n\
invoke this skill again before using it. The invocation is what lets the host run its launcher calls.\n\
Speak to the user about the work. Run routing and record calls without announcing or recapping them.\n\n\
{method}What {name} knows about coordinated work (the procedure, the criteria and the checks of what it\n\
absorbs) comes back from the coordinator, with the step. Until you have a step's instructions the work is done\n\
by hand, however small the task and however short the file: size is no reason to skip the calls. A task for one\n\
capability takes two calls to reach its instructions (the catalog, then your decision), with no map and no\n\
approval, and one to hand its result over.\n\n\
Use the `coordinate` tool of the `{server}` server for the actions below. Its\n\
arguments, with `project` the absolute project directory in every call:\n\n\
- read the catalog: `{{\"action\": \"plan\", \"project\": \"<project>\", \"task\": \"<user task>\"}}`, with `\"focus\": [\"<capability id>\"]` to read capabilities in full\n\
- decide: `{{\"action\": \"plan\", \"project\": \"<project>\", \"task\": \"<same task>\", \"payload\": {{<decision>}}}}`,\n  \
with `\"confirm\": true` when the user asked for the work to be done\n\
- hand a step over: `{{\"action\": \"step\", \"project\": \"<project>\", \"map_id\": \"<map_id>\", \"capability\": \"<step_id>\",\n  \
\"payload\": {{\"outputs\": {{\"<name>\": \"<text>\"}}, \"checks\": [{{\"name\": \"<check>\", \"status\": \"pass\", \"evidence\": \"<what was run or observed>\"}}]}}}}`\n\
- hand over the result of a `direct` answer: `{{\"action\": \"record\", \"project\": \"<project>\", \"direct\": true,\n  \
\"capability\": \"<capability>\", \"payload\": {{\"<name>\": \"<text>\"}}}}`\n\
- `resume` takes nothing more; `complete` takes `map_id`; `check` takes `map_id`, `capability` and the check\n  \
objects as `payload`. The options of the launcher examples have the same names: `new`, `amend`, `brief`\n  \
and `verify_files` are true or false, `stack` and `preserve_completed` are arrays like `focus`.\n\n\
`payload` is the JSON object itself, never its text, and every output value is text. An answer\n\
carries the arguments of the call that follows it (`submit_arguments`, and at the end\n\
`submit_check_arguments` and `submit_complete_arguments`): send them with your values in place of the `<…>`\n\
marks. If the server is unavailable, use the Python commands below. Pass JSON inline or via stdin. When a\n\
file is needed for shell escaping, use a unique temporary file outside the project and remove it even on failure.\n\n\
1. Read the user's task and relevant project context. Run:\n   \
`python {launcher} plan --compact --brief --task \"<user task>\" --project \"<current project>\"`.\n\
2. For `classification-required`, open the returned absolute `classification_rules` path\n   \
(older runtimes use `prompts/classify.md` beside the launcher). Reuse\n   \
those rules when already in context. Entries marked `brief` are part of the same catalog.\n   \
If a brief entry is relevant, include it in `--focus <ids>` alongside the areas already in focus.\n   \
A capability in focus through a skill's name lists its tools by name; what it uses each for comes with\n   \
its step, and before that when `--focus` names the capability itself. `needs_to_judge`, when present,\n   \
names the capabilities whose selection carries a `needs` judgment for each prerequisite listed, also\n   \
for one that does not apply.\n   \
The plan covers the whole request. Interpret it by meaning. Check tools, hook permissions and prerequisites.\n   \
Submit the decision as the plan payload, with the returned task, stack_tokens and catalog_digest.\n   \
Reuse applicable stack options such as `--stack stack:css-only`.\n   \
`python {launcher} plan --task \"<same task>\" --project \"<current project>\" --classification-json <decision-json>`.\n   \
For a `selected` decision with the work authorized, add `--confirm` to that same call.\n   \
For `no_match` or `needs_clarification`, stop and explain the result or ask its questions.\n\
3. Follow the active capability and run its applicable checks. Use the returned `package_root`,\n   \
`state_dir` and `recorded_outputs`. Open the relevant sections of named packaged originals\n   \
as needed. Reuse the brief and approvals already in the conversation.\n   \
If `direct`, record its `required_outputs` with `direct=true` before answering.\n   \
CLI uses `record --direct --capability <capability> --outputs-json <json>` in the same project.\n\
{install_block}\n\n\
## Classification rules\n\n\
Read `prompts/classify.md` beside the launcher for the decision. For an active map,\n\
use the commands below to continue or refine the work.\n\n\
## For coordinated or resumable work\n\n\
- If `confirm` (the call had no `--confirm`), repeat with `--confirm`. Show the ordered deliverables\n  \
and get approval first unless the result says `approval: not-needed`. Use `resume` for the same work.\n\
- If the user wants a fresh task saved for later and there is no active map, use `--new` with its\n  \
confirmed selection even for one step. If `active_map` is true, resume or amend the existing work;\n  \
start a replacement only when requested.\n\
- For a change to an active request, classify again with `--amend`. To replace an active map\n  \
with separate work or start again after a catalog change, use `--new`.\n  \
Preserve completed steps only when their outputs and upstream inputs still apply. Inspect the\n  \
previous evidence before passing `--preserve-completed`. Repeat the work when validity is uncertain.\n\
- A step can run in an isolated agent when no user input is needed. Keep user decisions in the main session.\n  \
Pi runs all steps there. Follow `submit` for each step before starting any of its `remaining_steps`.\n  \
Send `{{\"outputs\": {{...}}, \"checks\": [...]}}` for the bound step and its listed checks.\n\
- Use `submit_check` for remaining checks by their `checks_by_capability` owner, then `submit_complete`.\n  \
Record `name`, `status` and evidence. Use `pass` or `fail` from actual checks, `not-tested`\n  \
with a reason when a check could not run, or `not-applicable` when its declared condition does not hold.\n  \
Leave the saved map and source plugins intact. On a stale map or wrong step, report the error.\n"
    )
}

fn json_ascii_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 16);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if c.is_ascii() => out.push(c),
            c if (c as u32) <= 0xFFFF => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => {
                let code = (c as u32) - 0x10000;
                let high = 0xD800 + ((code >> 10) & 0x3FF);
                let low = 0xDC00 + (code & 0x3FF);
                out.push_str(&format!("\\u{high:04x}\\u{low:04x}"));
            }
        }
    }
    out.push('"');
    out
}

fn write_pretty_json_lf(path: &Path, value: &Value) -> Result<()> {
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    fs::write(path, text)?;
    Ok(())
}

fn remove_file_and_empty_parent(file: &Path, stop_at: &Path) -> Result<()> {
    if is_regular_file(file) {
        fs::remove_file(file)?;
    }
    if let Some(parent) = file.parent()
        && parent != stop_at
        && is_real_dir(parent)
        && fs::read_dir(parent)?.next().is_none()
    {
        fs::remove_dir(parent)?;
    }
    Ok(())
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.is_empty() || !clean.len().is_multiple_of(4) {
        return None;
    }
    let val = |b: u8| -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some(u32::from(b - b'A')),
            b'a'..=b'z' => Some(u32::from(b - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(b - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for (idx, chunk) in clean.as_chunks::<4>().0.iter().enumerate() {
        let last = idx + 1 == clean.len() / 4;
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        if (pad2 && (!last || !pad3)) || (pad3 && !last) {
            return None;
        }
        let c = if pad2 { 0 } else { val(chunk[2])? };
        let d = if pad3 { 0 } else { val(chunk[3])? };
        let triple = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((triple >> 16) & 0xFF) as u8);
        if !pad2 {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if !pad3 {
            out.push((triple & 0xFF) as u8);
        }
    }
    Some(out)
}

fn is_mukade_session_context_command(cmd: &str) -> bool {
    if LAUNCHERS.iter().any(|name| cmd.contains(*name)) && cmd.contains("session-context") {
        return true;
    }
    for (prefix, close) in [("b64decode('", '\''), ("b64decode(\"", '"')] {
        if let Some(after) = cmd.split_once(prefix).map(|(_, rest)| rest)
            && let Some((b64, _)) = after.split_once(close)
            && let Some(bytes) = decode_base64(b64)
            && let Ok(payload) = serde_json::from_slice::<Value>(&bytes)
            && let Some(run) = payload["run"].as_array()
        {
            let has_launcher = run.iter().any(|item| {
                item.as_str().is_some_and(|arg| {
                    arg.rsplit(['/', '\\'])
                        .next()
                        .is_some_and(|name| LAUNCHERS.contains(&name))
                })
            });
            let has_action = run
                .iter()
                .any(|item| item.as_str() == Some("session-context"));
            if has_launcher && has_action {
                return true;
            }
        }
    }
    false
}

pub(crate) fn has_codex_session_context_hook(root: &Path) -> bool {
    let hooks_file = root.join("hooks").join("hooks.json");
    let Ok(bytes) = fs::read(&hooks_file) else {
        return false;
    };
    let Ok(doc) = serde_json::from_slice::<Value>(&bytes) else {
        return false;
    };
    doc["hooks"]
        .as_object()
        .into_iter()
        .flatten()
        .flat_map(|(_, groups)| groups.as_array().into_iter().flatten())
        .flat_map(|group| group["hooks"].as_array().into_iter().flatten())
        .any(|hook| {
            hook["command"]
                .as_str()
                .is_some_and(is_mukade_session_context_command)
        })
}

pub(crate) fn installed_has_system_block(root: &Path) -> bool {
    [
        root.join("policy.md"),
        root.join("rules").join("AGENTS.md"),
        root.join("hooks").join("policy.mjs"),
        root.join("extensions").join("policy.ts"),
        root.join("plugins").join("policy.js"),
        root.join("__init__.py"),
    ]
    .iter()
    .filter(|path| is_regular_file(path))
    .filter_map(|path| fs::read_to_string(path).ok())
    .any(|text| text.contains("# Mukade system") || text.contains("# Muro system"))
}

pub(crate) fn installed_meta_reflecting_disk(
    base_dir: &Path,
    installed_dir: &Path,
) -> Result<Option<MukadePackageMeta>> {
    let Some(mut meta) = read_mukade_package(base_dir)? else {
        return Ok(None);
    };
    if !meta.entries.is_empty()
        && !meta.entries.iter().any(|entry| {
            is_regular_file(
                &installed_dir
                    .join("skills")
                    .join(&entry.name)
                    .join("SKILL.md"),
            )
        })
    {
        meta.entries.clear();
    }
    Ok(Some(meta))
}

fn strip_codex_session_hooks(root: &Path) -> Result<()> {
    let policy_path = root.join("policy.md");
    if is_regular_file(&policy_path) {
        fs::remove_file(&policy_path)?;
    }
    let hooks_file = root.join("hooks").join("hooks.json");
    if !is_regular_file(&hooks_file) {
        return Ok(());
    }
    let mut doc: Value = serde_json::from_slice(&fs::read(&hooks_file)?)?;
    if let Some(events) = doc.get_mut("hooks").and_then(Value::as_object_mut) {
        for groups in events.values_mut() {
            if let Some(group_arr) = groups.as_array_mut() {
                for group in group_arr.iter_mut() {
                    if let Some(hooks) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                        hooks.retain(|hook| {
                            !hook["command"]
                                .as_str()
                                .is_some_and(is_mukade_session_context_command)
                        });
                    }
                }
                group_arr.retain(|group| {
                    group["hooks"]
                        .as_array()
                        .is_some_and(|hooks| !hooks.is_empty())
                });
            }
        }
        events.retain(|_, groups| groups.as_array().is_some_and(|arr| !arr.is_empty()));
    }
    let has_hooks = doc["hooks"]
        .as_object()
        .is_some_and(|events| !events.is_empty());
    if has_hooks {
        write_pretty_json_lf(&hooks_file, &doc)
    } else {
        remove_file_and_empty_parent(&hooks_file, root)?;
        drop_codex_hooks_pointer(root, &hooks_file)
    }
}

/// The root Agent Plugins manifest names the hooks file in `extensions.com.openai.hooks`; once the
/// strip has removed that file the pointer must go too, or Codex is handed a manifest naming a file
/// the artifact no longer has. `.codex-plugin/plugin.json` is left alone: Mukade writes no hooks there.
fn drop_codex_hooks_pointer(root: &Path, hooks_file: &Path) -> Result<()> {
    let manifest = root.join("plugin.json");
    match fs::symlink_metadata(&manifest) {
        Ok(meta) => {
            ensure!(
                !meta.file_type().is_symlink(),
                "Linked Codex plugin.json is not supported"
            );
            ensure!(
                meta.file_type().is_file(),
                "Codex plugin.json is not a regular file"
            );
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err.into()),
    }
    let mut doc: Value = serde_json::from_slice(&fs::read(&manifest)?)?;
    let Some(extensions) = doc.get_mut("extensions").and_then(Value::as_object_mut) else {
        return Ok(());
    };
    let Some(openai) = extensions
        .get_mut("com.openai")
        .and_then(Value::as_object_mut)
    else {
        return Ok(());
    };
    // Only the pointer to the removed file dangles; one naming another file still resolves.
    let names_removed_file = openai
        .get("hooks")
        .and_then(Value::as_str)
        .is_some_and(|pointer| root.join(pointer) == hooks_file);
    if !names_removed_file {
        return Ok(());
    }
    openai.remove("hooks");
    if openai.is_empty() {
        extensions.remove("com.openai");
    }
    if extensions.is_empty()
        && let Some(obj) = doc.as_object_mut()
    {
        obj.remove("extensions");
    }
    write_pretty_json_lf(&manifest, &doc)
}

fn rewrite_claude_policy(root: &Path, slug: &str, desired_policy: &str) -> Result<()> {
    let policy_path = root.join("policy.md");
    let module_path = root.join("hooks").join("policy.mjs");
    let hooks_json_path = root.join("hooks").join("hooks.json");

    if desired_policy.trim().is_empty() {
        if is_regular_file(&policy_path) {
            fs::remove_file(&policy_path)?;
        }
        remove_file_and_empty_parent(&module_path, root)?;
        if is_regular_file(&hooks_json_path) {
            let mut doc: Value = serde_json::from_slice(&fs::read(&hooks_json_path)?)?;
            if let Some(mods) = doc.get_mut("modules").and_then(Value::as_array_mut) {
                mods.retain(|item| item.as_str() != Some("./policy.mjs"));
                if mods.is_empty()
                    && let Some(obj) = doc.as_object_mut()
                {
                    obj.remove("modules");
                }
            }
            let has_hooks = doc["hooks"].as_object().is_some_and(|h| !h.is_empty());
            let has_mods = doc["modules"].as_array().is_some_and(|m| !m.is_empty());
            if has_hooks || has_mods {
                write_pretty_json_lf(&hooks_json_path, &doc)?;
            } else {
                remove_file_and_empty_parent(&hooks_json_path, root)?;
            }
        }
        return Ok(());
    }

    fs::write(&policy_path, desired_policy)?;
    fs::create_dir_all(root.join("hooks"))?;
    let section_id = json_ascii_string(&format!("{slug}:policy"));
    let text = json_ascii_string(desired_policy);
    let module = format!(
        "// Generated from this release's policy.md. Claude Code loads this ES module.\n\
const POLICY = {{ id: {section_id}, text: {text}, scope: \"session\" }};\n\n\
export function register(on) {{\n  \
on(\"prompt.compose\", async ($, event, next) => {{\n    \
const prompt = await next(event);\n    \
const sections = prompt.sections.filter(section => section.id !== POLICY.id);\n    \
return {{ ...prompt, sections: [...sections, POLICY] }};\n  \
}});\n\
}}\n"
    );
    fs::write(&module_path, module)?;

    let mut doc = if is_regular_file(&hooks_json_path) {
        serde_json::from_slice::<Value>(&fs::read(&hooks_json_path)?)?
    } else {
        json!({})
    };
    let obj = doc
        .as_object_mut()
        .context("Claude hooks.json must be an object")?;
    let mods = obj
        .entry("modules")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .context("Claude hooks.json modules must be an array")?;
    if !mods
        .iter()
        .any(|item| item.as_str() == Some("./policy.mjs"))
    {
        mods.push(json!("./policy.mjs"));
    }
    write_pretty_json_lf(&hooks_json_path, &doc)
}

fn rewrite_antigravity_policy(root: &Path, slug: &str, desired_policy: &str) -> Result<()> {
    let policy_path = root.join("policy.md");
    let rules_file = root.join("rules").join("AGENTS.md");
    let hook_script = root.join("hooks").join("policy.py");
    let hooks_json = root.join("hooks.json");

    remove_file_and_empty_parent(&rules_file, root)?;
    remove_file_and_empty_parent(&hook_script, root)?;

    let mut events_doc = if is_regular_file(&hooks_json) {
        serde_json::from_slice::<Value>(&fs::read(&hooks_json)?)?
    } else {
        json!({})
    };
    if let Some(plugin_events) = events_doc.get_mut(slug).and_then(Value::as_object_mut)
        && let Some(session_handlers) = plugin_events
            .get_mut("SessionStart")
            .and_then(Value::as_array_mut)
    {
        session_handlers.retain(|item| item["command"].as_str() != Some("python hooks/policy.py"));
        if session_handlers.is_empty() {
            plugin_events.remove("SessionStart");
        }
    }

    if desired_policy.trim().is_empty() {
        if is_regular_file(&policy_path) {
            fs::remove_file(&policy_path)?;
        }
    } else {
        fs::write(&policy_path, desired_policy)?;
        if desired_policy.len() <= ANTIGRAVITY_RULES_LIMIT {
            fs::create_dir_all(root.join("rules"))?;
            fs::write(&rules_file, desired_policy)?;
        } else {
            fs::create_dir_all(root.join("hooks"))?;
            fs::write(&hook_script, ANTIGRAVITY_POLICY_HOOK)?;
            let obj = events_doc
                .as_object_mut()
                .context("Antigravity hooks.json must be an object")?;
            let plugin_events = obj
                .entry(slug.to_owned())
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .context("Antigravity plugin events must be an object")?;
            let handlers = plugin_events
                .entry("SessionStart".to_owned())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .context("Antigravity SessionStart must be an array")?;
            handlers.insert(
                0,
                json!({"type": "command", "command": "python hooks/policy.py", "timeout": ANTIGRAVITY_POLICY_TIMEOUT}),
            );
        }
    }

    let has_events = events_doc
        .get(slug)
        .and_then(Value::as_object)
        .is_some_and(|ev| !ev.is_empty());
    if has_events {
        write_pretty_json_lf(&hooks_json, &events_doc)
    } else {
        if is_regular_file(&hooks_json) {
            fs::remove_file(&hooks_json)?;
        }
        Ok(())
    }
}

fn rewrite_pi_policy(root: &Path, slug: &str, desired_policy: &str) -> Result<()> {
    fs::write(root.join("policy.md"), desired_policy)?;
    let ext_dir = root.join("extensions");
    let ext_file = ext_dir.join("policy.js");
    let section_key = json_ascii_string(&format!("mukade_policy_{slug}"));
    if is_regular_file(&ext_file) {
        let current = normalize_lf(&fs::read_to_string(&ext_file)?);
        let legacy = json_ascii_string(&format!("muro_policy_{slug}"));
        let section_key = if current.contains(&legacy) {
            legacy
        } else {
            section_key
        };
        let unconditional =
            format!("    event.systemPromptOptions.sections[{section_key}] = policy;\n");
        let guarded = format!(
            "    if (policy.trim()) {{\n      event.systemPromptOptions.sections[{section_key}] = policy;\n    }} else {{\n      delete event.systemPromptOptions.sections[{section_key}];\n    }}\n"
        );
        if current.contains(&unconditional) {
            fs::write(&ext_file, current.replace(&unconditional, &guarded))?;
        }
    } else if !desired_policy.trim().is_empty() {
        fs::create_dir_all(&ext_dir)?;
        let script = format!(
            "import {{ readFileSync }} from \"node:fs\";\n\n\
const policy = readFileSync(new URL(\"../policy.md\", import.meta.url), \"utf8\");\n\
export default function packagePolicy(pi) {{\n  \
pi.on(\"before_agent_start\", (event) => {{\n    \
if (policy.trim()) {{\n      event.systemPromptOptions.sections[{section_key}] = policy;\n    }}\n  \
}});\n\
}}\n"
        );
        fs::write(&ext_file, script)?;
        let pkg_json = root.join("package.json");
        if is_regular_file(&pkg_json) {
            let mut doc: Value = serde_json::from_slice(&fs::read(&pkg_json)?)?;
            if let Some(exts) = doc["pi"]["extensions"].as_array_mut()
                && !exts
                    .iter()
                    .any(|item| item.as_str() == Some("./extensions/policy.js"))
            {
                exts.insert(0, json!("./extensions/policy.js"));
                write_pretty_json_lf(&pkg_json, &doc)?;
            }
        }
    }
    Ok(())
}

fn rewrite_opencode_policy(root: &Path, desired_policy: &str) -> Result<()> {
    fs::write(root.join("policy.md"), desired_policy)?;
    let index_path = root.join("index.js");
    if is_regular_file(&index_path) {
        let mut js = normalize_lf(&fs::read_to_string(&index_path)?);
        let unguarded =
            "if (!event.system.some((part) => part.type === \"text\" && part.text === policy))";
        let guarded = "if (policy.trim() && !event.system.some((part) => part.type === \"text\" && part.text === policy))";
        if js.contains(unguarded) {
            js = js.replace(unguarded, guarded);
            fs::write(&index_path, js)?;
        } else if !desired_policy.trim().is_empty() && !js.contains("./policy.md") {
            let needle = "const skills = JSON.parse(readFileSync(new URL(\"./skills.json\", import.meta.url), \"utf8\"));\n";
            let hook_needle = "      }\n    });\n";
            let hook_block = "      }\n    });\n    const appendPolicy = (event) => {\n      if (policy.trim() && !event.system.some((part) => part.type === \"text\" && part.text === policy)) {\n        event.system.push({type: \"text\", text: policy});\n      }\n    };\n    for (const kind of [\"context\", \"compaction\", \"generate\", \"title\"]) {\n      await ctx.session.hook(kind, appendPolicy);\n    }\n";
            if js.contains(needle) && js.contains(hook_needle) {
                js = js.replacen(
                    needle,
                    &format!("{needle}const policy = readFileSync(new URL(\"./policy.md\", import.meta.url), \"utf8\");\n"),
                    1,
                );
                js = js.replacen(hook_needle, hook_block, 1);
                fs::write(&index_path, js)?;
            }
        }
    }
    Ok(())
}

fn hermes_policy_registration(slug: &str, name: &str) -> String {
    let mut section_id = format!("{slug}.always-on");
    if section_id.len() > 128 {
        let suffix = format!(".{}.always-on", sha256_hex(slug.as_bytes()));
        let keep = 128usize.saturating_sub(suffix.len());
        section_id = format!("{}{suffix}", &slug[..keep]);
    }
    let warning_msg = json_ascii_string(&format!(
        "{name} always-on policy is not active: upgrade Hermes to a version with register_system_prompt_section, then reload the plugin and start a new session. The packaged skills remain available."
    ));
    let section_lit = json_ascii_string(&section_id);
    format!(
        "\n    register_section = getattr(ctx, \"register_system_prompt_section\", None)\n\
    if not callable(register_section):\n\
        import warnings\n\
        warnings.warn(\n\
            {warning_msg},\n\
            RuntimeWarning, stacklevel=2,\n\
        )\n\
    else:\n\
        # The build already bounded the policy (one allowance per contributing source); never cut it here.\n\
        policy = (root / \"policy.md\").read_text(encoding=\"utf-8\")\n\
        if len(policy) <= 4000:\n\
            register_section({section_lit}, policy, position=\"after_memory\", max_chars=4000)\n\
        else:\n\
\n\
            pieces = []\n\
            for paragraph in policy.strip().split(\"\\n\\n\"):\n\
                if pieces and len(pieces[-1]) + 2 + len(paragraph) <= 8000:\n\
                    pieces[-1] += \"\\n\\n\" + paragraph\n\
                else:\n\
                    pieces.append(paragraph)\n\
\n\
            def sent(piece, history):\n\
                for message in history or ():\n\
                    if not isinstance(message, dict):\n\
                        continue\n\
                    for value in (message.get(\"api_content\"), message.get(\"content\")):\n\
                        parts = value if isinstance(value, list) else [value]\n\
                        for part in parts:\n\
                            text = part.get(\"text\") if isinstance(part, dict) else part\n\
                            if isinstance(text, str) and piece in text:\n\
                                return True\n\
                return False\n\
\n\
            def deliver(piece):\n\
                # Once per session, and again when compression dropped it; never the same text twice.\n\
                def policy_context(conversation_history=None, **_):\n\
                    return None if sent(piece, conversation_history) else {{\"context\": piece}}\n\
                return policy_context\n\
\n\
            for piece in pieces:\n\
                ctx.register_hook(\"pre_llm_call\", deliver(piece))\n"
    )
}

fn rewrite_hermes_policy(root: &Path, slug: &str, name: &str, desired_policy: &str) -> Result<()> {
    let policy_path = root.join("policy.md");
    if desired_policy.trim().is_empty() {
        if is_regular_file(&policy_path) {
            fs::remove_file(&policy_path)?;
        }
    } else {
        fs::write(&policy_path, desired_policy)?;
    }
    let init_path = root.join("__init__.py");
    if !is_regular_file(&init_path) {
        return Ok(());
    }
    let py = normalize_lf(&fs::read_to_string(&init_path)?);
    let reminder_marker = "\n    reminder = (root / \"reminder.md\")";
    let reminder_tail = py.find(reminder_marker).map(|idx| &py[idx..]).unwrap_or("");
    let base_register = "\"\"\"Generated native Hermes registration. No work runs until the host loads it.\"\"\"\n\
from pathlib import Path\n\n\n\
def register(ctx):\n\
    root = Path(__file__).resolve().parent\n\
    for skill in sorted((root / \"skills\").glob(\"*/SKILL.md\")):\n\
        ctx.register_skill(skill.parent.name, skill)\n";
    let mut rebuilt = String::from(base_register);
    if !desired_policy.trim().is_empty() {
        rebuilt.push_str(&hermes_policy_registration(slug, name));
    }
    rebuilt.push_str(reminder_tail);
    if !rebuilt.ends_with('\n') {
        rebuilt.push('\n');
    }
    fs::write(&init_path, rebuilt)?;
    Ok(())
}

fn rebuild_opencode_skills_json(root: &Path) -> Result<()> {
    let skills_dir = root.join("skills");
    let mut dirs: Vec<PathBuf> = fs::read_dir(&skills_dir)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| is_real_dir(path) && is_regular_file(&path.join("SKILL.md")))
        .collect();
    dirs.sort();

    let mut packaged = Vec::with_capacity(dirs.len());
    for dir in dirs {
        let skill_path = dir.join("SKILL.md");
        let text = normalize_lf(&fs::read_to_string(&skill_path)?);
        let stripped = text.strip_prefix("---\n").with_context(|| {
            format!(
                "Generated skill has no frontmatter: {}",
                skill_path.display()
            )
        })?;
        let (frontmatter, body) = stripped.split_once("\n---\n").with_context(|| {
            format!(
                "Generated skill has malformed frontmatter: {}",
                skill_path.display()
            )
        })?;
        let mut name = String::new();
        let mut description = String::new();
        for line in frontmatter.lines() {
            if let Some((key, value)) = line.split_once(':') {
                let key = key.trim();
                let value = value.trim();
                let decoded = if value.starts_with('"') {
                    serde_json::from_str::<String>(value).unwrap_or_else(|_| value.to_owned())
                } else {
                    value.to_owned()
                };
                if key == "name" {
                    name = decoded;
                } else if key == "description" {
                    description = decoded;
                }
            }
        }
        ensure!(
            !name.is_empty() && !description.is_empty(),
            "Skill missing name or description"
        );
        let dir_name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .context("Invalid skill directory name")?;
        packaged.push(json!({
            "id": name,
            "name": name,
            "description": description,
            "path": format!("skills/{dir_name}/SKILL.md"),
            "content": body.trim(),
        }));
    }
    write_pretty_json_lf(&root.join("skills.json"), &Value::Array(packaged))
}

fn fold_skills_in_place<F>(
    root: &Path,
    harness: &str,
    pkg: &MukadePackageMeta,
    is_user_only: F,
) -> Result<()>
where
    F: Fn(&str, &Path) -> bool,
{
    if pkg.capabilities.is_empty() {
        return Ok(());
    }
    let skills_dir = root.join("skills");
    if !is_real_dir(&skills_dir) {
        return Ok(());
    }
    for entry in fs::read_dir(&skills_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !is_real_dir(&path) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name != pkg.command && !is_user_only(harness, &path) {
            fs::remove_dir_all(&path)?;
        }
    }
    let coordinator_md = skills_dir.join(&pkg.command).join("SKILL.md");
    // A folded skill must still target the server that its original adapter registered.
    let legacy = format!("{}-coordinator", pkg.slug);
    let server = if is_regular_file(&coordinator_md)
        && fs::read_to_string(&coordinator_md)?.contains(&format!(
            "Use the `coordinate` tool of the `{legacy}` server"
        )) {
        &legacy
    } else {
        &pkg.slug
    };
    let filename = LAUNCHERS
        .into_iter()
        .find(|name| is_regular_file(&skills_dir.join(&pkg.command).join(name)))
        .context("Missing packaged plugin launcher")?;
    fs::write(
        &coordinator_md,
        folded_umbrella_skill_md(pkg, harness, server, filename),
    )?;

    let reminder_path = root.join("reminder.md");
    if is_regular_file(&reminder_path) {
        let folded_reminder = format!(
            "Mukade reminder ({}): invoke `{}` before covered work; skip only for trivial user-specified edits.",
            pkg.name, pkg.command
        );
        fs::write(&reminder_path, folded_reminder)?;
    }
    if harness == "opencode" && is_regular_file(&root.join("skills.json")) {
        rebuild_opencode_skills_json(root)?;
    }
    Ok(())
}

/// Cache of verified Fleet-derived artifact digests keyed on the exact derivation inputs.
static DERIVED_CACHE: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, String>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// Materialize a deterministic Fleet-derived staged artifact under `<data_dir>/artifacts/<derived_digest>/plugin`
/// without mutating `<project-cache>` or the cached base adapter.
#[allow(clippy::too_many_arguments)]
pub(crate) fn derive_mukade_artifact<F>(
    data_dir: &Path,
    harness: &str,
    plugin_id: &str,
    base_artifact: &Value,
    pkg: &MukadePackageMeta,
    desired_policy: &str,
    folded: bool,
    re_derived_from_stable_cache: bool,
    is_user_only: F,
) -> Result<Value>
where
    F: Fn(&str, &Path) -> bool,
{
    let base_dir = base_artifact["source_path"]
        .as_str()
        .map(Path::new)
        .filter(|p| is_real_dir(p))
        .unwrap_or_else(|| Path::new(base_artifact["path"].as_str().unwrap_or("")));
    ensure!(
        is_real_dir(base_dir),
        "Base adapter directory is missing: {}",
        base_dir.display()
    );

    let artifacts_root = data_dir.join("artifacts");
    fs::create_dir_all(&artifacts_root)?;
    let source_digest = base_artifact["source_digest"]
        .as_str()
        .unwrap_or(str_field(base_artifact, "digest")?);
    let cache_key = {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        for piece in [
            artifacts_root.to_string_lossy().as_ref(),
            base_dir.to_string_lossy().as_ref(),
            source_digest,
            harness,
            &pkg.slug,
            &pkg.name,
            &pkg.command,
            desired_policy,
        ] {
            hasher.update((piece.len() as u64).to_le_bytes());
            hasher.update(piece.as_bytes());
        }
        hasher.update([u8::from(folded), u8::from(!pkg.capabilities.is_empty())]);
        format!("{:x}", hasher.finalize())
    };
    let cached_digest = DERIVED_CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&cache_key)
        .cloned();
    let (derived_digest, final_dir) = if let Some(digest) = cached_digest
        && is_real_dir(&artifacts_root.join(&digest).join("plugin"))
    {
        let dir = artifacts_root.join(&digest).join("plugin");
        (digest, dir)
    } else {
        let staging = tempfile::tempdir_in(&artifacts_root)?;
        let work = staging.path().join("plugin");
        copy_tree(base_dir, &work)?;

        match harness {
            "codex" => strip_codex_session_hooks(&work)?,
            "claude-code" => rewrite_claude_policy(&work, &pkg.slug, desired_policy)?,
            "antigravity" => rewrite_antigravity_policy(&work, &pkg.slug, desired_policy)?,
            "pi" => rewrite_pi_policy(&work, &pkg.slug, desired_policy)?,
            "opencode" => rewrite_opencode_policy(&work, desired_policy)?,
            "deepseek" => fs::write(work.join("policy.md"), desired_policy)?,
            "hermes" => rewrite_hermes_policy(&work, &pkg.slug, &pkg.name, desired_policy)?,
            _ => {}
        }
        if folded && !pkg.capabilities.is_empty() {
            fold_skills_in_place(&work, harness, pkg, is_user_only)?;
        }

        let derived_digest = tree_hash(&work)?;
        let final_dir = artifacts_root.join(&derived_digest).join("plugin");
        if final_dir.exists() {
            ensure!(
                tree_hash(&final_dir)? == derived_digest,
                "Cached derived artifact is corrupt: {}",
                final_dir.display()
            );
        } else {
            if let Some(parent) = final_dir.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(&work, &final_dir)?;
        }
        DERIVED_CACHE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(cache_key, derived_digest.clone());
        (derived_digest, final_dir)
    };

    let name = str_field(base_artifact, "name")?;
    str_field(base_artifact, "version")?;
    let native_id = native::native_id(harness, plugin_id, name, &final_dir)?;

    let mut derived = base_artifact.clone();
    derived["path"] = json!(final_dir);
    derived["digest"] = json!(derived_digest);
    derived["native_id"] = json!(native_id);
    derived["source_path"] = json!(base_dir);
    derived["source_digest"] = json!(source_digest);
    if re_derived_from_stable_cache {
        derived["source"] = json!(base_dir);
        derived["retained"] = json!(true);
    }
    Ok(derived)
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn read_codex_agents_file(codex_root: &Path) -> Result<Option<(String, String)>> {
    let path = codex_root.join("AGENTS.md");
    match fs::symlink_metadata(&path) {
        Ok(meta) => {
            ensure!(
                !meta.file_type().is_symlink(),
                "Linked Codex AGENTS.md is not supported"
            );
            ensure!(
                meta.file_type().is_file(),
                "Codex AGENTS.md is not a regular file"
            );
            let bytes = fs::read(&path)?;
            let text =
                String::from_utf8(bytes.clone()).context("Codex AGENTS.md must be valid UTF-8")?;
            Ok(Some((text, sha256_hex(&bytes))))
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.into()),
    }
}

/// Compute the desired `<CODEX_HOME>/AGENTS.md` text (`None` means delete the file).
pub(crate) fn merge_codex_agents_text(
    existing: Option<&str>,
    desired_prompt: &str,
) -> Result<Option<String>> {
    let trimmed_prompt = desired_prompt.trim();
    ensure!(
        [
            CODEX_AGENTS_BEGIN,
            CODEX_AGENTS_END,
            LEGACY_BEGIN,
            LEGACY_END
        ]
        .iter()
        .all(|marker| !trimmed_prompt.contains(*marker)),
        "Mukade system prompt cannot contain Codex AGENTS.md markers"
    );
    let Some(raw_existing) = existing else {
        if trimmed_prompt.is_empty() {
            return Ok(None);
        }
        return Ok(Some(format!(
            "{CODEX_AGENTS_BEGIN}\n{trimmed_prompt}\n{CODEX_AGENTS_END}\n"
        )));
    };

    let existing_lf = normalize_lf(raw_existing);
    let (begin, end) = if existing_lf.contains(LEGACY_BEGIN) || existing_lf.contains(LEGACY_END) {
        ensure!(
            !existing_lf.contains(CODEX_AGENTS_BEGIN) && !existing_lf.contains(CODEX_AGENTS_END),
            "Mixed legacy and current plugin markers in Codex AGENTS.md"
        );
        (LEGACY_BEGIN, LEGACY_END)
    } else {
        (CODEX_AGENTS_BEGIN, CODEX_AGENTS_END)
    };
    let begin_count = existing_lf.matches(begin).count();
    let end_count = existing_lf.matches(end).count();
    ensure!(
        begin_count <= 1 && end_count <= 1 && begin_count == end_count,
        "Malformed Mukade markers in Codex AGENTS.md; restore or remove {begin} / {end}"
    );

    if begin_count == 1 {
        let begin_idx = existing_lf.find(begin).unwrap_or(0);
        let end_start = existing_lf.find(end).unwrap_or(0);
        ensure!(
            begin_idx < end_start,
            "Malformed Mukade markers in Codex AGENTS.md; begin marker must precede end marker"
        );
        let before = &existing_lf[..begin_idx];
        let after = &existing_lf[end_start + end.len()..];
        if trimmed_prompt.is_empty() {
            let before_trim = before.trim_end_matches('\n');
            let after_trim = after.trim_start_matches('\n');
            return match (
                !before_trim.trim().is_empty(),
                !after_trim.trim().is_empty(),
            ) {
                (false, false) => Ok(None),
                (true, false) => Ok(Some(format!("{before_trim}\n"))),
                (false, true) => Ok(Some(after_trim.to_owned())),
                (true, true) => Ok(Some(format!("{before_trim}\n\n{after_trim}"))),
            };
        }
        let block = format!("{CODEX_AGENTS_BEGIN}\n{trimmed_prompt}\n{CODEX_AGENTS_END}");
        let mut merged = format!("{before}{block}{after}");
        if !merged.ends_with('\n') {
            merged.push('\n');
        }
        return Ok(Some(merged));
    }

    if trimmed_prompt.is_empty() {
        return Ok(Some(raw_existing.to_owned()));
    }
    let block = format!("{CODEX_AGENTS_BEGIN}\n{trimmed_prompt}\n{CODEX_AGENTS_END}\n");
    if existing_lf.trim().is_empty() {
        Ok(Some(block))
    } else {
        Ok(Some(format!(
            "{}\n\n{block}",
            existing_lf.trim_end_matches('\n')
        )))
    }
}

pub(crate) fn plan_codex_agents(
    codex_root: &Path,
    desired_prompt: &str,
) -> Result<CodexAgentsPlan> {
    let current = read_codex_agents_file(codex_root)?;
    let before_sha256 = current.as_ref().map(|(_, sha)| sha.clone());
    let existing_text = current.as_ref().map(|(text, _)| text.as_str());
    let desired_content = merge_codex_agents_text(existing_text, desired_prompt)?;
    let needs_change = match (existing_text, desired_content.as_deref()) {
        (None, None) => false,
        (Some(cur), Some(want)) => normalize_lf(cur) != normalize_lf(want),
        _ => true,
    };
    Ok(CodexAgentsPlan {
        before_sha256,
        desired_content,
        needs_change,
    })
}

pub(crate) fn verify_codex_agents_unchanged(
    codex_root: &Path,
    expected_sha256: Option<&str>,
) -> Result<()> {
    let current = read_codex_agents_file(codex_root)?;
    let actual = current.as_ref().map(|(_, sha)| sha.as_str());
    ensure!(
        actual == expected_sha256,
        "Codex AGENTS.md changed since plan; calculate a new plan"
    );
    Ok(())
}

pub(crate) fn write_codex_agents_atomic(
    codex_root: &Path,
    desired_content: Option<&str>,
) -> Result<()> {
    let path = codex_root.join("AGENTS.md");
    if let Ok(meta) = fs::symlink_metadata(&path) {
        ensure!(
            !meta.file_type().is_symlink(),
            "Linked Codex AGENTS.md is not supported"
        );
    }
    match desired_content {
        Some(content) => {
            let mut tmp = tempfile::NamedTempFile::new_in(codex_root)?;
            tmp.write_all(content.as_bytes())?;
            tmp.as_file().sync_all()?;
            tmp.persist(&path).map_err(|err| err.error)?;
        }
        None => {
            if path.exists() {
                fs::remove_file(&path)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pkg(slug: &str, name: &str, replaces: Vec<String>) -> MukadePackageMeta {
        MukadePackageMeta {
            slug: slug.to_owned(),
            name: name.to_owned(),
            command: slug.to_owned(),
            description: format!(
                "Use when fixing frustrating UX, missing immediate feedback, or {name} flows."
            ),
            install_policy: "auto".to_owned(),
            replaces,
            capabilities: vec![
                MukadeCapability {
                    id: "cap-a".to_owned(),
                    title: "Capability A".to_owned(),
                    when: "—".to_owned(),
                    after: vec![],
                    reads: vec![],
                    needs_capabilities: vec![],
                    outputs: vec!["out_a".to_owned()],
                    intent_ids: vec![format!("{slug}.a")],
                    resumable: false,
                },
                MukadeCapability {
                    id: "cap-b".to_owned(),
                    title: "Capability B".to_owned(),
                    when: "—".to_owned(),
                    after: vec![],
                    reads: vec![],
                    needs_capabilities: vec![],
                    outputs: vec!["out_b".to_owned()],
                    intent_ids: vec![format!("{slug}.b")],
                    resumable: false,
                },
            ],
            entries: vec![
                MukadeEntry {
                    name: format!("{slug}-a"),
                    capabilities: vec!["cap-a".to_owned()],
                },
                MukadeEntry {
                    name: format!("{slug}-b"),
                    capabilities: vec!["cap-b".to_owned()],
                },
            ],
            always_on: format!("# {name} policy\n\nFollow {name} rules."),
            native_classify: true,
        }
    }

    #[test]
    fn codex_agents_marker_lifecycle_preserves_user_content_and_cleans_up_empty_file() {
        let prompt = "# Mukade system\n\n1. Co-invoke skills.";
        // 1. Fresh creation -> cleaned up to None when prompt becomes empty.
        let created = merge_codex_agents_text(None, prompt).unwrap().unwrap();
        assert!(created.starts_with(CODEX_AGENTS_BEGIN));
        assert!(created.trim_end().ends_with(CODEX_AGENTS_END));
        assert_eq!(merge_codex_agents_text(Some(&created), "").unwrap(), None);

        // 2. Existing user instructions before and after -> preserved verbatim across update & removal.
        let user_doc = "# Personal Codex instructions\n\nAlways reply in Italian.\n";
        let with_mukade = merge_codex_agents_text(Some(user_doc), prompt)
            .unwrap()
            .unwrap();
        assert!(with_mukade.starts_with("# Personal Codex instructions\n\nAlways reply in Italian.\n\n<!-- mukade:system:begin -->"));
        let updated = merge_codex_agents_text(Some(&with_mukade), "# Mukade system\n\nUpdated.")
            .unwrap()
            .unwrap();
        assert_eq!(updated.matches(CODEX_AGENTS_BEGIN).count(), 1);
        assert!(updated.contains("Updated."));
        assert!(!updated.contains("1. Co-invoke skills."));
        let removed = merge_codex_agents_text(Some(&updated), "")
            .unwrap()
            .unwrap();
        assert_eq!(removed, user_doc);
    }

    #[test]
    fn folding_keeps_the_server_of_new_and_existing_plugins() {
        let pkg = sample_pkg("beta", "Beta", vec![]);
        for (server, filename) in [("beta", "mukade.py"), ("beta-coordinator", "muro.py")] {
            let root = tempfile::tempdir().unwrap();
            let folder = root.path().join("skills/beta");
            fs::create_dir_all(&folder).unwrap();
            let skill = folder.join("SKILL.md");
            fs::write(folder.join(filename), "# launcher\n").unwrap();
            let action = format!("Use the `coordinate` tool of the `{server}` server");
            fs::write(&skill, &action).unwrap();
            fold_skills_in_place(root.path(), "codex", &pkg, |_, _| false).unwrap();
            let text = fs::read_to_string(skill).unwrap();
            assert!(text.contains(&action));
            assert!(text.contains(&format!("<skill-directory>/{filename}")));
            assert!(text.contains(&format!("call `coordinate` on `{server}`")));
            assert!(text.contains("Use Beta also when this work comes up inside a larger task."));
        }
    }

    #[test]
    fn folded_description_never_truncates_semantic_triggers_with_many_replaces() {
        let many: Vec<String> = (0..46)
            .map(|i| format!("absorbed-original-skill-{i:02}"))
            .collect();
        let pkg = sample_pkg("beta", "Beta", many.clone());
        let desc = folded_skill_description(&pkg);
        assert!(char_len(&desc) <= 1024);
        assert!(desc.contains("missing immediate feedback"));
        assert!(desc.contains("listed in Mukade system"));
        let block = fleet_system_block(&[pkg], true);
        for item in &many {
            assert!(block.contains(item));
        }
    }

    /// A Mukade `session-context` hook command in the trampoline shape `mukade.delivery._command` emits.
    fn session_context_trampoline() -> String {
        // Real payload shape emitted by `mukade.delivery._command`:
        // {"run": ["python", "<package_root>/muro.py", "session-context", "--hook-event", "SessionStart"], "root": "${PLUGIN_ROOT}/skills/alpha"}
        let b64 = "eyJydW4iOiBbInB5dGhvbiIsICI8cGFja2FnZV9yb290Pi9tdXJvLnB5IiwgInNlc3Npb24tY29udGV4dCIsICItLWhvb2stZXZlbnQiLCAiU2Vzc2lvblN0YXJ0Il0sICJyb290IjogIiR7UExVR0lOX1JPT1R9L3NraWxscy9hbHBoYSJ9";
        format!(
            "python -c \"import base64,json,os,shutil,string,subprocess,sys;p=json.loads(base64.b64decode('{b64}'));sys.exit(0)\""
        )
    }

    /// A Codex adapter as `mukade/adapters.py` lays it out: root manifest (no trailing newline, as
    /// Python's `json.dumps` writes it), `policy.md` and `hooks/hooks.json` with the given hooks.
    fn codex_artifact(root: &Path, manifest: &Value, session_hooks: &[String]) -> String {
        let manifest_text = serde_json::to_string_pretty(manifest).unwrap();
        fs::write(root.join("plugin.json"), &manifest_text).unwrap();
        fs::write(root.join("policy.md"), "# Alpha policy\n").unwrap();
        fs::create_dir_all(root.join("hooks")).unwrap();
        let hooks: Vec<Value> = session_hooks
            .iter()
            .map(|command| json!({"type": "command", "command": command}))
            .collect();
        let doc = json!({"hooks": {"SessionStart": [{"matcher": "startup", "hooks": hooks}]}});
        fs::write(
            root.join("hooks").join("hooks.json"),
            serde_json::to_string_pretty(&doc).unwrap(),
        )
        .unwrap();
        manifest_text
    }

    fn portable_manifest(extensions: Option<Value>) -> Value {
        let mut manifest = json!({
            "$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
            "name": "alpha",
            "version": "1.0.0",
            "description": "Alpha",
        });
        if let Some(extensions) = extensions {
            manifest["extensions"] = extensions;
        }
        manifest
    }

    #[test]
    fn codex_strip_removing_hooks_file_drops_its_root_manifest_pointer() {
        let dir = tempfile::tempdir().unwrap();
        let pointer = json!({"com.openai": {"hooks": "./hooks/hooks.json"}});
        codex_artifact(
            dir.path(),
            &portable_manifest(Some(pointer)),
            &[session_context_trampoline()],
        );

        strip_codex_session_hooks(dir.path()).unwrap();

        assert!(!dir.path().join("policy.md").exists());
        assert!(!dir.path().join("hooks").exists());
        let text = fs::read_to_string(dir.path().join("plugin.json")).unwrap();
        assert!(text.ends_with("}\n") && !text.contains('\r'), "{text:?}");
        let doc: Value = serde_json::from_str(&text).unwrap();
        // Emptied containers go too: the manifest is the one an adapter without hooks carries.
        assert_eq!(doc, portable_manifest(None));

        // Sibling extension keys stay; only the dangling pointer is removed.
        let dir = tempfile::tempdir().unwrap();
        let extensions = json!({
            "com.openai": {"hooks": "hooks/hooks.json", "other": true},
            "org.example": {"x": 1},
        });
        codex_artifact(
            dir.path(),
            &portable_manifest(Some(extensions)),
            &[session_context_trampoline()],
        );
        strip_codex_session_hooks(dir.path()).unwrap();
        let doc: Value =
            serde_json::from_slice(&fs::read(dir.path().join("plugin.json")).unwrap()).unwrap();
        assert_eq!(
            doc["extensions"],
            json!({"com.openai": {"other": true}, "org.example": {"x": 1}})
        );
    }

    #[test]
    fn codex_strip_keeping_other_hooks_keeps_the_root_manifest_pointer() {
        let dir = tempfile::tempdir().unwrap();
        let pointer = json!({"com.openai": {"hooks": "./hooks/hooks.json"}});
        let manifest_text = codex_artifact(
            dir.path(),
            &portable_manifest(Some(pointer)),
            &[
                session_context_trampoline(),
                "python3 ./scripts/audit.py".to_owned(),
            ],
        );

        strip_codex_session_hooks(dir.path()).unwrap();

        let hooks = fs::read_to_string(dir.path().join("hooks").join("hooks.json")).unwrap();
        assert!(!hooks.contains("b64decode"), "{hooks}");
        assert!(hooks.contains("python3 ./scripts/audit.py"), "{hooks}");
        assert_eq!(
            fs::read_to_string(dir.path().join("plugin.json")).unwrap(),
            manifest_text
        );
    }

    #[test]
    fn codex_strip_leaves_a_root_manifest_without_the_pointer_byte_identical() {
        // No pointer at all, and a pointer naming another file, which still resolves.
        for extensions in [None, Some(json!({"com.openai": {"hooks": "./other.json"}}))] {
            let dir = tempfile::tempdir().unwrap();
            let manifest_text = codex_artifact(
                dir.path(),
                &portable_manifest(extensions),
                &[session_context_trampoline()],
            );

            strip_codex_session_hooks(dir.path()).unwrap();

            assert!(!dir.path().join("hooks").exists());
            assert_eq!(
                fs::read(dir.path().join("plugin.json")).unwrap(),
                manifest_text.as_bytes()
            );
        }
    }

    #[test]
    fn codex_strip_without_a_root_manifest_creates_none() {
        // A Codex adapter that has no root manifest has no pointer to drop.
        let dir = tempfile::tempdir().unwrap();
        let pointer = json!({"com.openai": {"hooks": "./hooks/hooks.json"}});
        codex_artifact(
            dir.path(),
            &portable_manifest(Some(pointer)),
            &[session_context_trampoline()],
        );
        fs::remove_file(dir.path().join("plugin.json")).unwrap();

        strip_codex_session_hooks(dir.path()).unwrap();

        assert!(!dir.path().join("policy.md").exists());
        assert!(!dir.path().join("hooks").exists());
        assert!(!dir.path().join("plugin.json").exists());
    }

    #[cfg(unix)]
    #[test]
    fn codex_strip_refuses_a_linked_root_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let pointer = json!({"com.openai": {"hooks": "./hooks/hooks.json"}});
        codex_artifact(
            dir.path(),
            &portable_manifest(Some(pointer)),
            &[session_context_trampoline()],
        );
        let target = outside.path().join("plugin.json");
        fs::rename(dir.path().join("plugin.json"), &target).unwrap();
        std::os::unix::fs::symlink(&target, dir.path().join("plugin.json")).unwrap();
        let before = fs::read(&target).unwrap();

        let err = strip_codex_session_hooks(dir.path()).unwrap_err();

        assert!(
            err.to_string().contains("Linked Codex plugin.json"),
            "{err}"
        );
        assert_eq!(fs::read(&target).unwrap(), before);
    }

    #[test]
    fn legacy_plugin_instructions_are_replaced_in_place_without_duplicate_blocks() {
        let old = format!("before\n{LEGACY_BEGIN}\n# Muro system\n{LEGACY_END}\nafter\n");
        let updated = merge_codex_agents_text(Some(&old), "# Mukade system")
            .unwrap()
            .unwrap();
        assert_eq!(
            updated,
            format!("before\n{CODEX_AGENTS_BEGIN}\n# Mukade system\n{CODEX_AGENTS_END}\nafter\n")
        );
        assert!(merge_codex_agents_text(Some(&(old + &updated)), "new").is_err());
        assert!(merge_codex_agents_text(None, LEGACY_END).is_err());
        assert!(is_mukade_session_context_command(
            "python mukade.py session-context"
        ));
        assert!(is_mukade_session_context_command(
            "python muro.py session-context"
        ));
    }

    #[test]
    fn base64_trampoline_session_context_hooks_are_detected_and_markers_are_rejected_in_prompt() {
        let trampoline = session_context_trampoline();
        assert!(is_mukade_session_context_command(&trampoline));

        // Declared non-session-context trampoline must not be matched:
        // {"run": ["python", "<package_root>/custom.py"], "root": "${PLUGIN_ROOT}/skills/alpha"}
        let custom_b64 = "eyJydW4iOiBbInB5dGhvbiIsICI8cGFja2FnZV9yb290Pi9jdXN0b20ucHkiXSwgInJvb3QiOiAiJHtQTFVHSU5fUk9PVH0vc2tpbGxzL2FscGhhIn0=";
        let custom_cmd = format!(
            "python -c \"import base64,json;p=json.loads(base64.b64decode('{custom_b64}'))\""
        );
        assert!(!is_mukade_session_context_command(&custom_cmd));

        // Marker injection inside desired_prompt must fail closed.
        assert!(merge_codex_agents_text(None, "Rule <!-- mukade:system:end --> injected").is_err());
    }

    #[test]
    fn read_mukade_package_rejects_invalid_slug_or_command_and_pi_policy_escapes_keys() {
        let dir = tempfile::tempdir().unwrap();
        let coord = dir.path().join("skills").join("coord");
        fs::create_dir_all(&coord).unwrap();
        fs::write(coord.join("mukade.py"), "# launcher\n").unwrap();
        for bad in ["../escape", "bad\"quote", "UpperCase", "slash/name"] {
            fs::write(
                coord.join("sources.json"),
                serde_json::to_vec(&json!({
                    "plugin": { "slug": bad, "name": "Bad", "command": "ok-cmd" }
                }))
                .unwrap(),
            )
            .unwrap();
            assert!(
                read_mukade_package(dir.path()).is_err(),
                "expected invalid slug {bad:?} to fail"
            );
            fs::write(
                coord.join("sources.json"),
                serde_json::to_vec(&json!({
                    "plugin": { "slug": "ok-slug", "name": "Bad", "command": bad }
                }))
                .unwrap(),
            )
            .unwrap();
            assert!(
                read_mukade_package(dir.path()).is_err(),
                "expected invalid command {bad:?} to fail"
            );
        }

        let pi_root = tempfile::tempdir().unwrap();
        rewrite_pi_policy(pi_root.path(), "alpha\"];alert(1);//", "# Policy\n").unwrap();
        let policy_js = fs::read_to_string(pi_root.path().join("extensions/policy.js")).unwrap();
        assert!(
            policy_js.contains(r#"sections["mukade_policy_alpha\"];alert(1);//"] = policy;"#),
            "{policy_js}"
        );
    }
}
