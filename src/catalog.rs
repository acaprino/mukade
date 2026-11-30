//! The harness catalog: one versioned JSON file that names, per harness and per platform, the
//! binary, the canonical install locations, the store variable and default, the store's layout,
//! the folder its own configuration lives in, the lineage it records and the resume command mukade
//! returns.
//!
//! `catalog/harnesses.json` ships inside the executable (`include_str!`), so the single-file build
//! still needs nothing beside it. The catalog is data, not a second source of truth about the
//! formats: a reader still decides what a store holds, and `detect` still reports what it saw.
//!
//! Platform selection is a compile-time fact (`windows`, `macos`, `linux`), and a location that
//! needs a variable the platform does not have (`{app_data}` elsewhere) is skipped rather than
//! guessed at. `{home}` is `USERPROFILE` on Windows and `HOME` elsewhere; `{xdg_data_home}` is
//! `XDG_DATA_HOME`, else `{home}/.local/share`; `{xdg_config_home}` is `XDG_CONFIG_HOME`, else
//! `{home}/.config`.

use crate::model::HarnessId;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The catalog as it ships.
const CATALOG_JSON: &str = include_str!("../catalog/harnesses.json");

#[derive(Debug, Deserialize)]
pub struct Catalog {
    pub schema: String,
    pub harnesses: Vec<Entry>,
}

/// One harness's entry.
#[derive(Debug, Deserialize)]
pub struct Entry {
    pub id: HarnessId,
    pub display: String,
    pub binary: Binary,
    pub store: Store,
    /// The folder the harness keeps its own settings, plugins and MCP servers in. `None` where the
    /// catalog has not established it (DeepSeek Harness).
    #[serde(default)]
    pub config: Option<Config>,
    pub lineage: Lineage,
    /// The argv mukade returns as the native resume command. `{exe}`, `{id}` and `{file}` are
    /// filled in by [`resume`].
    pub resume: Vec<String>,
    /// The argv that opens the session interactively in the harness's own TUI.
    #[serde(default)]
    pub interactive_resume: Vec<String>,
    /// The argv that starts a new interactive session with a first prompt; `{exe}` and `{prompt}`
    /// are filled in by [`interactive_start`]. Empty: the form has not been verified.
    #[serde(default)]
    pub interactive_start: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Binary {
    pub name: String,
    pub flag: String,
    pub env: String,
    pub locations: Locations,
    /// Where a self-contained (portable or custom) installation keeps its executable, relative to
    /// the store's folder or one of its nearest ancestors. Read by [`crate::detect`].
    #[serde(default)]
    pub beside_store: Locations,
}

#[derive(Debug, Default, Deserialize)]
pub struct Locations {
    #[serde(default)]
    pub windows: Vec<String>,
    #[serde(default)]
    pub macos: Vec<String>,
    #[serde(default)]
    pub linux: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Store {
    pub env: String,
    /// The variable is mukade's own: it moves where mukade reads the store, never the harness,
    /// which has no variable of its own (Antigravity CLI).
    #[serde(default)]
    pub env_is_mukades_own: bool,
    pub default: String,
    /// The default on a platform whose convention differs from [`Store::default`].
    #[serde(default)]
    pub default_on: PlatformDefault,
    /// OpenCode's store is the SQLite database itself, not a directory.
    pub root_is_a_file: bool,
    pub layout: Vec<String>,
}

/// A harness's configuration folder. It is the store's folder for every harness but OpenCode,
/// whose store is a database under the data directory and whose configuration is under
/// `XDG_CONFIG_HOME`.
#[derive(Debug, Deserialize)]
pub struct Config {
    /// The variable that moves the folder; `None` when only the tokens' own variables do.
    #[serde(default)]
    pub env: Option<String>,
    pub default: String,
    #[serde(default)]
    pub default_on: PlatformDefault,
}

/// A default per platform key; `None` keeps the entry's own `default`.
#[derive(Debug, Default, Deserialize)]
pub struct PlatformDefault {
    #[serde(default)]
    pub windows: Option<String>,
    #[serde(default)]
    pub macos: Option<String>,
    #[serde(default)]
    pub linux: Option<String>,
}

impl PlatformDefault {
    /// The default of `platform`, else `fallback`.
    fn on<'a>(&'a self, platform: &str, fallback: &'a str) -> &'a str {
        let own = match platform {
            "windows" => &self.windows,
            "macos" => &self.macos,
            _ => &self.linux,
        };
        own.as_deref().unwrap_or(fallback)
    }
}

#[derive(Debug, Deserialize)]
pub struct Lineage {
    pub recorded: bool,
    pub fields: Vec<String>,
    pub note: String,
}

/// The variables a location is expanded with. Kept as a value so tests can state them instead of
/// reading the machine they run on.
#[derive(Debug, Clone, Default)]
pub struct Vars {
    pub home: Option<PathBuf>,
    pub app_data: Option<PathBuf>,
    pub local_app_data: Option<PathBuf>,
    pub xdg_data_home: Option<PathBuf>,
    pub xdg_config_home: Option<PathBuf>,
}

impl Vars {
    /// The variables this process has.
    pub fn from_env() -> Self {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let home = var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .or_else(|| var("HOME"))
            .or_else(|| var("USERPROFILE"));
        Vars {
            home,
            app_data: var("APPDATA"),
            local_app_data: var("LOCALAPPDATA"),
            xdg_data_home: var("XDG_DATA_HOME"),
            xdg_config_home: var("XDG_CONFIG_HOME"),
        }
    }
}

/// The platform key a location list is read from.
pub fn platform() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

/// The catalog, parsed once.
pub fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(CATALOG_JSON).expect("catalog/harnesses.json is valid at build time")
    })
}

/// One harness's entry. Every [`HarnessId`] has one: a test holds the catalog to that.
pub fn entry(harness: HarnessId) -> &'static Entry {
    catalog()
        .harnesses
        .iter()
        .find(|entry| entry.id == harness)
        .expect("the catalog covers every supported harness")
}

/// The well-known binary locations of a platform, expanded. An entry that needs an unset variable
/// is skipped: a location that cannot be named is not a candidate.
pub fn binary_candidates_with(harness: HarnessId, platform: &str, vars: &Vars) -> Vec<PathBuf> {
    let entry = entry(harness);
    let list = match platform {
        "windows" => &entry.binary.locations.windows,
        "macos" => &entry.binary.locations.macos,
        _ => &entry.binary.locations.linux,
    };
    list.iter()
        .filter_map(|location| expand(location, vars))
        .collect()
}

/// The executable paths a self-contained installation may keep beside its store, relative to the
/// store's folder or an ancestor of it, for a platform.
pub fn engines_beside_store(harness: HarnessId, platform: &str) -> &'static [String] {
    let entry = entry(harness);
    match platform {
        "windows" => &entry.binary.beside_store.windows,
        "macos" => &entry.binary.beside_store.macos,
        _ => &entry.binary.beside_store.linux,
    }
}

/// [`binary_candidates_with`] for this machine's platform and variables.
pub fn binary_candidates(harness: HarnessId) -> Vec<PathBuf> {
    binary_candidates_with(harness, platform(), &Vars::from_env())
}

/// The harness's default store on this platform, when its own convention names one.
pub fn store_default(harness: HarnessId) -> Option<PathBuf> {
    store_default_with(harness, &Vars::from_env())
}

/// [`store_default`] with the variables stated.
pub fn store_default_with(harness: HarnessId, vars: &Vars) -> Option<PathBuf> {
    store_default_on(harness, platform(), vars)
}

/// [`store_default`] on a platform, with the variables stated.
pub fn store_default_on(harness: HarnessId, platform: &str, vars: &Vars) -> Option<PathBuf> {
    let store = &entry(harness).store;
    expand(store.default_on.on(platform, &store.default), vars)
}

/// The harness's default configuration folder on a platform, with the variables stated. `None`
/// when the catalog has not established it or a token cannot be expanded.
pub fn config_default_on(harness: HarnessId, platform: &str, vars: &Vars) -> Option<PathBuf> {
    let config = entry(harness).config.as_ref()?;
    expand(config.default_on.on(platform, &config.default), vars)
}

/// [`config_default_on`] for this machine's platform.
pub fn config_default_with(harness: HarnessId, vars: &Vars) -> Option<PathBuf> {
    config_default_on(harness, platform(), vars)
}

/// The variable that moves a harness's configuration folder, when one does.
pub fn config_env(harness: HarnessId) -> Option<&'static str> {
    entry(harness).config.as_ref()?.env.as_deref()
}

/// Where the harness keeps its configuration on this machine, and why: its variable when set
/// (`"environment"`), else its own default (`"default"`).
pub fn config_root(harness: HarnessId) -> Option<(PathBuf, &'static str)> {
    let set = config_env(harness)
        .and_then(std::env::var_os)
        .filter(|value| !value.is_empty());
    match set {
        Some(value) => Some((PathBuf::from(value), "environment")),
        None => config_default_with(harness, &Vars::from_env()).map(|path| (path, "default")),
    }
}

/// The variable that points a harness at its store.
pub fn store_env(harness: HarnessId) -> &'static str {
    &entry(harness).store.env
}

/// The variable a caller sets to name a custom executable for a harness.
pub fn binary_env(harness: HarnessId) -> &'static str {
    &entry(harness).binary.env
}

/// The command-line flag that names a custom executable for a harness.
pub fn binary_flag(harness: HarnessId) -> &'static str {
    &entry(harness).binary.flag
}

/// Whether the harness's store records which session a session was forked from.
pub fn lineage_recorded(harness: HarnessId) -> bool {
    entry(harness).lineage.recorded
}

/// Whether the store root is the SQLite file itself (OpenCode) rather than a directory.
pub fn store_is_file(harness: HarnessId) -> bool {
    entry(harness).store.root_is_a_file
}

/// The patterns a store's layout makes, for a person reading the inventory.
pub fn layout(harness: HarnessId) -> &'static [String] {
    &entry(harness).store.layout
}

/// The native resume command, with the executable and the session filled in.
pub fn resume(harness: HarnessId, exe: &str, id: &str, file: Option<&Path>) -> Vec<String> {
    entry(harness)
        .resume
        .iter()
        .map(|part| match part.as_str() {
            "{exe}" => exe.to_string(),
            "{id}" => id.to_string(),
            "{file}" => file
                .map(|file| file.display().to_string())
                .unwrap_or_else(|| id.to_string()),
            other => other.to_string(),
        })
        .collect()
}

/// The command that opens a session interactively in the harness's own terminal UI.
pub fn interactive_resume(
    harness: HarnessId,
    exe: &str,
    id: &str,
    file: Option<&Path>,
) -> Vec<String> {
    let template = if entry(harness).interactive_resume.is_empty() {
        &entry(harness).resume
    } else {
        &entry(harness).interactive_resume
    };
    template
        .iter()
        .map(|part| match part.as_str() {
            "{exe}" => exe.to_string(),
            "{id}" => id.to_string(),
            "{file}" => file
                .map(|file| file.display().to_string())
                .unwrap_or_else(|| id.to_string()),
            other => other.to_string(),
        })
        .collect()
}

/// The command that starts a new interactive session with `prompt` as its first message. `None`
/// for a harness whose form has not been verified.
pub fn interactive_start(harness: HarnessId, exe: &str, prompt: &str) -> Option<Vec<String>> {
    let template = &entry(harness).interactive_start;
    if template.is_empty() {
        return None;
    }
    Some(
        template
            .iter()
            .map(|part| match part.as_str() {
                "{exe}" => exe.to_string(),
                "{prompt}" => prompt.to_string(),
                other => other.to_string(),
            })
            .collect(),
    )
}

/// Expand `{home}` and the data-directory tokens of a catalog path. A token the platform does not
/// provide makes the whole location unknown (`None`), never a path with a literal `{token}` in it.
pub fn expand(location: &str, vars: &Vars) -> Option<PathBuf> {
    // Only the catalog text is a template. Directory names may contain tokens themselves, or
    // native filename bytes that cannot be represented by a Rust string.
    let mut path = std::ffi::OsString::new();
    let mut rest = location;
    while let Some((literal, after_open)) = rest.split_once('{') {
        path.push(literal.replace('/', std::path::MAIN_SEPARATOR_STR));
        let (token, after_close) = after_open.split_once('}')?;
        let directory = match token {
            "home" => vars.home.clone(),
            "app_data" => vars.app_data.clone(),
            "local_app_data" => vars.local_app_data.clone(),
            "xdg_data_home" => vars.xdg_data_home.clone().or_else(|| {
                vars.home
                    .as_ref()
                    .map(|home| home.join(".local").join("share"))
            }),
            "xdg_config_home" => vars
                .xdg_config_home
                .clone()
                .or_else(|| vars.home.as_ref().map(|home| home.join(".config"))),
            _ => return None,
        }?;
        path.push(directory);
        rest = after_close;
    }
    path.push(rest.replace('/', std::path::MAIN_SEPARATOR_STR));
    Some(path.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars() -> Vars {
        Vars {
            home: Some(PathBuf::from("/home/user")),
            app_data: Some(PathBuf::from("/app-data")),
            local_app_data: Some(PathBuf::from("/local-app-data")),
            xdg_data_home: None,
            xdg_config_home: None,
        }
    }

    #[test]
    fn the_catalog_covers_every_harness_once() {
        assert_eq!(catalog().schema, "mukade.harness-catalog/1");
        assert_eq!(catalog().harnesses.len(), HarnessId::ALL.len());
        for harness in HarnessId::ALL {
            let entry = entry(harness);
            assert_eq!(entry.id, harness);
            assert!(!entry.display.is_empty());
            assert!(!entry.store.layout.is_empty());
            assert_eq!(entry.binary.env, crate::exe::env_var_name(harness));
        }
    }

    #[test]
    fn every_platform_states_its_own_binary_locations() {
        for harness in HarnessId::ALL {
            let entry = entry(harness);
            assert!(
                entry.binary.locations.windows.iter().all(|l| !l.is_empty()),
                "{harness:?}"
            );
            // macOS and Linux may be PATH-only, but the list must exist, not be missing.
            assert!(entry.binary.locations.macos.len() < 4);
            assert!(entry.binary.locations.linux.len() < 4);
        }
        let windows = binary_candidates_with(HarnessId::ClaudeCode, "windows", &vars());
        assert!(windows.iter().any(|path| path.ends_with("claude.exe")));
        let linux = binary_candidates_with(HarnessId::ClaudeCode, "linux", &vars());
        assert!(linux.iter().any(|path| path.ends_with("claude")));
    }

    #[test]
    fn a_token_the_platform_lacks_makes_the_location_unknown() {
        let unix = Vars {
            home: Some(PathBuf::from("/home/user")),
            ..Vars::default()
        };
        let windows_only = binary_candidates_with(HarnessId::Codex, "windows", &unix);
        assert!(windows_only.is_empty(), "{windows_only:?}");
        assert_eq!(
            binary_candidates_with(HarnessId::Codex, "windows", &vars()),
            vec![PathBuf::from(
                "/local-app-data/Programs/OpenAI/Codex/bin/codex.exe"
            )]
        );
        // An unknown token is not left in a path as text.
        assert!(expand("{nonesuch}/x", &unix).is_none());
    }

    #[test]
    fn expanding_home_treats_token_names_in_the_directory_as_literal() {
        let home = PathBuf::from("/profiles/{app_data}");
        let vars = Vars {
            home: Some(home.clone()),
            ..vars()
        };
        assert_eq!(
            store_default_with(HarnessId::Pi, &vars),
            Some(home.join(".pi").join("agent"))
        );
    }

    #[test]
    fn a_store_default_falls_back_to_the_local_data_directory() {
        assert_eq!(
            store_default_with(HarnessId::OpenCode, &vars()),
            Some(PathBuf::from(
                "/home/user/.local/share/opencode/opencode.db"
            ))
        );
        assert_eq!(
            store_default_with(HarnessId::Pi, &vars()),
            Some(PathBuf::from("/home/user/.pi/agent"))
        );
        assert!(store_is_file(HarnessId::OpenCode));
        assert!(!store_is_file(HarnessId::ClaudeCode));
    }

    /// Hermes keeps its home in the local data directory on Windows and in `~/.hermes` elsewhere.
    #[test]
    fn a_platform_may_name_its_own_store_default() {
        assert_eq!(
            store_default_on(HarnessId::Hermes, "windows", &vars()),
            Some(PathBuf::from("/local-app-data/hermes"))
        );
        assert_eq!(
            store_default_on(HarnessId::Hermes, "linux", &vars()),
            Some(PathBuf::from("/home/user/.hermes"))
        );
        assert_eq!(
            store_default_on(HarnessId::DeepSeekHarness, "windows", &vars()),
            Some(PathBuf::from("/home/user/.dsh"))
        );
    }

    /// The configuration folder is the store's folder, except OpenCode's, which follows
    /// `XDG_CONFIG_HOME`; DeepSeek Harness's is not established.
    #[test]
    fn every_harness_states_its_configuration_folder() {
        let linux = |harness| config_default_on(harness, "linux", &vars());
        let windows = |harness| config_default_on(harness, "windows", &vars());
        for harness in [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Pi] {
            assert_eq!(linux(harness), store_default_on(harness, "linux", &vars()));
            assert_eq!(config_env(harness), Some(store_env(harness)));
        }
        assert_eq!(
            windows(HarnessId::Hermes),
            Some(PathBuf::from("/local-app-data/hermes"))
        );
        assert_eq!(config_env(HarnessId::Hermes), Some("HERMES_HOME"));
        assert_eq!(
            windows(HarnessId::OpenCode),
            Some(PathBuf::from("/home/user/.config/opencode"))
        );
        let xdg = Vars {
            xdg_config_home: Some(PathBuf::from("/xdg-config")),
            ..vars()
        };
        assert_eq!(
            config_default_on(HarnessId::OpenCode, "linux", &xdg),
            Some(PathBuf::from("/xdg-config/opencode"))
        );
        assert_eq!(config_env(HarnessId::OpenCode), None);
        assert_eq!(linux(HarnessId::DeepSeekHarness), None);
        assert_eq!(
            linux(HarnessId::Antigravity),
            Some(PathBuf::from("/home/user/.gemini/config"))
        );
        assert_eq!(config_env(HarnessId::Antigravity), None);
        assert_eq!(
            linux(HarnessId::AntigravityIde),
            Some(PathBuf::from("/home/user/.gemini/config"))
        );
        assert_eq!(config_env(HarnessId::AntigravityIde), None);
        assert_eq!(linux(HarnessId::VsCodeCopilot), None);
        assert_eq!(config_env(HarnessId::VsCodeCopilot), None);
    }

    /// agy, Antigravity IDE and VS Code Copilot have no variable that moves their stores: the
    /// catalog's are mukade's own.
    #[test]
    fn antigravity_is_read_from_its_own_folder_under_gemini() {
        for platform in ["windows", "macos", "linux"] {
            assert_eq!(
                store_default_on(HarnessId::Antigravity, platform, &vars()),
                Some(PathBuf::from("/home/user/.gemini/antigravity-cli"))
            );
            assert_eq!(
                store_default_on(HarnessId::AntigravityIde, platform, &vars()),
                Some(PathBuf::from("/home/user/.gemini/antigravity"))
            );
        }
        assert_eq!(
            store_default_on(HarnessId::VsCodeCopilot, "windows", &vars()),
            Some(PathBuf::from("/app-data/Code/User"))
        );
        assert_eq!(
            store_default_on(HarnessId::VsCodeCopilot, "macos", &vars()),
            Some(PathBuf::from(
                "/home/user/Library/Application Support/Code/User"
            ))
        );
        assert_eq!(
            store_default_on(HarnessId::VsCodeCopilot, "linux", &vars()),
            Some(PathBuf::from("/home/user/.config/Code/User"))
        );
        assert_eq!(store_env(HarnessId::Antigravity), "MUKADE_AGY_HOME");
        assert!(entry(HarnessId::Antigravity).store.env_is_mukades_own);
        assert_eq!(store_env(HarnessId::AntigravityIde), "MUKADE_AGY_IDE_HOME");
        assert!(entry(HarnessId::AntigravityIde).store.env_is_mukades_own);
        assert_eq!(
            store_env(HarnessId::VsCodeCopilot),
            "MUKADE_VSCODE_COPILOT_HOME"
        );
        assert!(entry(HarnessId::VsCodeCopilot).store.env_is_mukades_own);
        assert!(
            HarnessId::ALL
                .into_iter()
                .filter(|h| entry(*h).store.env_is_mukades_own)
                .eq([
                    HarnessId::Antigravity,
                    HarnessId::AntigravityIde,
                    HarnessId::VsCodeCopilot,
                ])
        );
        assert_eq!(
            binary_candidates_with(HarnessId::Antigravity, "windows", &vars()),
            [
                PathBuf::from("/local-app-data/agy/bin/agy.exe"),
                PathBuf::from("/local-app-data/Microsoft/WinGet/Links/agy.exe"),
            ]
        );
        assert_eq!(
            binary_candidates_with(HarnessId::Antigravity, "linux", &vars()),
            [PathBuf::from("/home/user/.local/bin/agy")]
        );
        assert_eq!(
            binary_candidates_with(HarnessId::AntigravityIde, "windows", &vars()),
            [PathBuf::from(
                "/local-app-data/Programs/Antigravity IDE/bin/antigravity-ide.cmd"
            )]
        );
        assert!(binary_candidates_with(HarnessId::AntigravityIde, "linux", &vars()).is_empty());
    }

    #[test]
    fn the_resume_command_is_the_one_the_catalog_names() {
        let claude = resume(HarnessId::ClaudeCode, "claude", "abc", None);
        assert_eq!(claude, ["claude", "-p", "--resume", "abc"]);
        let opencode = resume(HarnessId::OpenCode, "opencode", "ses_1", None);
        assert_eq!(
            opencode,
            ["opencode", "run", "--standalone", "--session", "ses_1"]
        );
        let pi = resume(
            HarnessId::Pi,
            "pi",
            "id",
            Some(Path::new("/sessions/id.jsonl")),
        );
        assert_eq!(pi, ["pi", "-p", "--session", "/sessions/id.jsonl"]);
    }

    /// The argv the desktop app's resume runs, exactly, for every harness. DeepSeek Harness has no
    /// terminal UI: its interactive resume is the headless one (the refusal is in tests/harnesses.rs).
    #[test]
    fn every_harness_has_the_exact_interactive_resume_argv() {
        let file = Path::new("/tmp/session.jsonl");
        let tail = |harness| interactive_resume(harness, "exe", "abc", Some(file))[1..].to_vec();
        assert_eq!(tail(HarnessId::ClaudeCode), ["--resume", "abc"]);
        assert_eq!(tail(HarnessId::Codex), ["resume", "abc"]);
        assert_eq!(
            tail(HarnessId::OpenCode),
            ["mini", "--standalone", "--session", "abc"]
        );
        assert_eq!(tail(HarnessId::Pi), ["--session", "/tmp/session.jsonl"]);
        assert_eq!(tail(HarnessId::Hermes), ["--resume", "abc"]);
        assert_eq!(
            tail(HarnessId::DeepSeekHarness),
            ["--profile", "headless", "--session-id", "abc"]
        );
        assert_eq!(tail(HarnessId::Antigravity), ["--conversation", "abc"]);
        // `-p` takes the prompt as its value (agy 1.5.19), so it comes last.
        assert_eq!(
            resume(HarnessId::Antigravity, "agy", "abc", None)[1..],
            ["--conversation", "abc", "--output-format", "json", "-p"]
        );
        assert!(resume(HarnessId::AntigravityIde, "antigravity-ide", "abc", None).is_empty());
        assert!(
            interactive_resume(HarnessId::AntigravityIde, "antigravity-ide", "abc", None)
                .is_empty()
        );
        assert!(resume(HarnessId::VsCodeCopilot, "code", "abc", None).is_empty());
        assert!(interactive_resume(HarnessId::VsCodeCopilot, "code", "abc", None).is_empty());
    }

    #[test]
    fn claude_code_codex_and_antigravity_start_with_a_prompt_and_no_other_harness_does() {
        assert_eq!(
            interactive_start(HarnessId::Antigravity, "agy", "p q"),
            Some(vec!["agy".into(), "-i".into(), "p q".into()])
        );
        assert_eq!(
            interactive_start(HarnessId::ClaudeCode, "claude", "p q"),
            Some(vec!["claude".into(), "p q".into()])
        );
        assert_eq!(
            interactive_start(HarnessId::Codex, "codex", "p"),
            Some(vec!["codex".into(), "p".into()])
        );
        for other in [
            HarnessId::OpenCode,
            HarnessId::Pi,
            HarnessId::Hermes,
            HarnessId::DeepSeekHarness,
            HarnessId::AntigravityIde,
            HarnessId::VsCodeCopilot,
        ] {
            assert_eq!(interactive_start(other, "x", "p"), None);
        }
    }
}
