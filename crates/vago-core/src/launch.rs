//! Interactive launches. The desktop reads this same catalogue for its controls and preview.
//! Only known selectors cross the bridge. The executable always comes from the resolved copy.
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
struct Launch {
    id: String,
    command: Vec<String>,
    flags: Vec<Flag>,
}

#[derive(Deserialize)]
struct Flag {
    id: String,
    args: Vec<String>,
    #[serde(default)]
    mode: bool,
}

fn launches() -> &'static [Launch] {
    static ALL: OnceLock<Vec<Launch>> = OnceLock::new();
    ALL.get_or_init(|| {
        serde_json::from_str(include_str!("../catalog/launch.json"))
            .expect("invalid embedded launch catalogue")
    })
}

/// Resolve exactly the flags for the installed harness. Run in catalogue order, including
/// the profile subcommand (e.g. `dsh web`) even when the caller supplied no switches.
pub fn arguments(harness: &str, flags: &[String]) -> Result<Vec<String>, String> {
    let spec = launches()
        .iter()
        .find(|entry| entry.id == harness)
        .ok_or_else(|| format!("Cannot start {harness} in a terminal"))?;
    let mut args = spec.command[1..].to_vec();
    let mut mode = false;
    let mut count = 0;
    for flag in &spec.flags {
        if flags.contains(&flag.id) {
            if flag.mode && mode {
                return Err(format!("Choose only one launch mode for {harness}"));
            }
            mode |= flag.mode;
            count += 1;
            args.extend_from_slice(&flag.args);
        }
    }
    if count != flags.len() {
        return Err(format!(
            "Unknown or repeated launch flag for {harness}. Available flags: {}",
            spec.flags
                .iter()
                .map(|f| f.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_program_has_an_interactive_launch_and_explicit_flags() {
        let entries = launches();
        assert_eq!(entries.len(), crate::catalog::HARNESS_IDS.len());
        for entry in entries {
            let program = crate::catalog::entry(&entry.id).unwrap();
            assert_eq!(program.binary.name, entry.command[0]);
            let base = arguments(&entry.id, &[]).unwrap();
            assert_eq!(base, entry.command[1..]);
            for flag in &entry.flags {
                let mut expected = base.clone();
                expected.extend_from_slice(&flag.args);
                assert_eq!(
                    arguments(&entry.id, std::slice::from_ref(&flag.id)).unwrap(),
                    expected
                );
            }
        }
        assert_eq!(
            arguments("deepseek_harness", &["free-port".into()]).unwrap(),
            ["web", "--port", "0"]
        );
        assert!(arguments("codex", &["yolo".into(), "read-only".into()]).is_err());
        assert!(arguments("codex", &["yolo".into(), "yolo".into()]).is_err());
        assert!(arguments("claude_code", &["yolo".into()]).is_err());
        assert!(arguments("vscode_copilot", &[]).is_err());
    }
}
