//! `mukade chat`: the lifecycle of the shared local service, and its operations as commands.
//!
//! Every operation is a call to the running service: this module holds no chat rule of its own.
//! The flags of an operation are its tool schema (`chat_tool_definitions`), so the command line
//! and the MCP tools cannot disagree: `room_id` is `--room-id`, a boolean is a bare flag, a list
//! is given comma-separated or repeated.

use crate::bus::{ChatError, chat_host_tool_definitions, chat_tool_definitions, require_authority};
use crate::chat::client::ChatClient;
use crate::chat::{lifecycle, security};
use serde_json::{Map, Value, json};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
mukade chat: one shared local chat service for harness instances

  mukade chat start [--port <n>]      start the background service
  mukade chat status                  running | stopped | unreachable, as JSON
  mukade chat stop                    stop it; rooms and messages stay
  mukade chat serve [--port <n>]      run it in the foreground (Ctrl-C stops it)
  mukade chat tools                   every operation with its arguments, as JSON
  mukade chat connect <harness> [--dry-run]     add the running service to the harness's
                                      own MCP servers (user scope); no credential is shown
  mukade chat disconnect <harness> [--dry-run]  take that entry out again
  mukade chat trust <harness> [--dry-run]
                                      trust the launch hooks once, for a harness that runs a
                                      hook only when trusted (codex), or install the plugin
                                      that a launched Hermes joins through (hermes); no other
                                      hook is touched
  mukade chat launch <harness> --room <name> [--role peer|lead|worker|observer]
                     [--start-now | --wait-for-mention]
                     [--listen <seconds>] [--max-wakes <n>] [-- <harness arguments>]
                                      start the harness already in the room (claude_code,
                                      codex, opencode, pi, deepseek_harness, hermes,
                                      antigravity): its hooks or plugin
                                      hand it what the room writes; --listen keeps it waiting
                                      for messages addressed to it after each turn
                                      Both start options join immediately. --start-now runs a
                                      first turn (may spend credits). --wait-for-mention runs
                                      it only when addressed. Without either, use the harness
                                      as usual. Arguments after -- replace the automatic prompt.
  mukade chat remote <endpoint> --room <name> [--name <name>] [--role peer|lead]
                     [--max-replies <n>] [--max-tokens <n>] [--listen <seconds>]
                                      a model reached over an API joins the room as a member
                                      (harness remote, no tools): it answers what is addressed
                                      to it, at most --max-replies times (10), and leaves after
                                      --listen seconds with nothing for it (3600); one JSON line
                                      per answer; Ctrl-C makes it leave
  mukade chat endpoints               the endpoint profiles, one JSON line each (the vault's
                                      too, with MUKADE_VAULT_PASSPHRASE set)
  mukade chat endpoints protocols     the available --protocol names (offline)
  mukade chat endpoints add <name> --protocol <name>
                     --base-url <url> --model <id> [--key-env <VARIABLE>]
                     --context-window <tokens> [--max-output <tokens>]
                     [--output-field max_tokens|max_completion_tokens]
                     [--extra-body <json object>] [--system-mode native|prepended]
                     [--vault [--key-stdin]] [--replace]
                                      add a profile; the key stays in the environment
                                      variable, whose name alone is written, or is sealed
                                      with the profile in endpoints.vault
  mukade chat endpoints add <name> --from <provider>/<model> [options]
                                      import a model from the local registry
                                      (see mukade endpoints --help for overrides)
  mukade chat endpoints remove <name> take a profile out
  mukade chat endpoints passphrase    seal endpoints.vault again under a new passphrase,
                                      typed twice without showing it, or piped
  mukade chat <operation> [--<argument> <value>]... [--json] [--output <file>]

Operations: open close reopen delete rooms join rejoin leave members candidates bind unbind
send signal read peek wait ack observe ledger export.

The host (the program that runs a room for the user) also has: join --host, which marks the
member it creates as the host's, so that what it writes reaches the others as the user's;
set-role, which changes the role of a member that already joined; and retire, which removes
a member; rejoin --host, which recovers a member that the host created (a member credential may
not). They take the host's own credential (the file host-credential beside credential),
which an agent's chat tools never carry: sent through them, they are refused. Any program of
this user can still run these commands, an agent with a shell included: they are not a barrier
between the user and the user's own programs.

An argument is the operation's field with dashes: room_id is --room-id. A boolean is a bare
flag (--latest). A list is comma-separated (--recipients codex-1,pi-1). --text-file <file|->
reads a message from a file or standard input. A change takes --request-id <uuid>; one is made
and printed on stderr when it is not given, so an uncertain call can be repeated safely.
read, wait and observe acknowledge what they printed only after the output was written.
";

/// One parsed `mukade chat` command line.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Help,
    Tools,
    Start {
        port: Option<u16>,
    },
    Status,
    Stop,
    Serve {
        port: Option<u16>,
        parent_id: Option<String>,
    },
    /// Write (`remove: false`) or take out the service's entry in a harness's MCP configuration.
    Connect {
        harness: crate::HarnessId,
        remove: bool,
        dry_run: bool,
    },
    /// Start a harness as a member of a room, with the adapter's hooks.
    Launch(Launch),
    /// Trust the adapter's hooks in a harness that runs a hook only once trusted.
    Trust {
        harness: crate::HarnessId,
        dry_run: bool,
    },
    /// One hook call of a launched harness: the event's JSON on standard input.
    Hook {
        harness: crate::HarnessId,
        event: crate::chat::adapter::Event,
    },
    /// A model reached over an API, as a member of a room (ADR-0007).
    Remote(Remote),
    /// List, add or remove an endpoint profile.
    Endpoints(Endpoints),
    Domain(DomainCommand),
}

/// `mukade chat remote`: which endpoint, into which room, and its bounds.
#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub endpoint: String,
    pub room: String,
    pub name: Option<String>,
    pub role: String,
    pub max_replies: u32,
    /// `None`: the profile's output limit.
    pub max_tokens: Option<u32>,
    pub listen: u64,
}

pub const ENDPOINTS_USAGE: &str = "\
mukade endpoints [list]
mukade endpoints protocols           list the available --protocol names (offline)
mukade endpoints add <name> --protocol <name>
                 --base-url <url> --model <id> [--key-env <VARIABLE>]
                 --context-window <tokens> [--max-output <tokens>]
                 [--output-field max_tokens|max_completion_tokens]
                 [--extra-body <json object>] [--system-mode native|prepended]
                 [--vault [--key-stdin]] [--replace]
mukade endpoints add <name> --from <provider>/<model> [--protocol <name>]
                 [--base-url <url> | --use-catalog-url] [--key-env <VARIABLE>]
                 [--context-window <tokens>] [--max-output <tokens>]
                 [--output-field max_tokens|max_completion_tokens]
                 [--extra-body <json object>] [--system-mode native|prepended]
                 [--vault [--key-stdin]] [--offline] [--replace]
mukade endpoints remove <name>
mukade endpoints passphrase

--vault saves the profile in `<data dir>/endpoints.vault`, sealed with the passphrase in
MUKADE_VAULT_PASSPHRASE (at least 12 characters for a new vault), instead of endpoints.json.
--key-stdin seals the profile's key with the profile, so the key needs no environment variable.
In a terminal it asks for the key and does not show what you type; it also reads a pipe or a file:
  mukade endpoints add openrouter-1 --vault --key-stdin ... < key.txt
  Get-Content key.txt | mukade endpoints add openrouter-1 --vault --key-stdin ...   (PowerShell)
A --replace without --key-stdin keeps the sealed key for the same protocol and base URL.
The vault is portable: copy the data folder, or endpoints.vault alone, onto the other computer and
set the same passphrase there. With it set, every command that takes a profile sees the vault's;
a wrong passphrase stops them all, endpoints.json's included. Removing the last vault profile
deletes the file. A lost passphrase cannot be recovered.
passphrase seals the vault again: MUKADE_VAULT_PASSPHRASE holds the current passphrase, and the
new one (at least 12 characters) is typed twice without showing it, or piped as one line. Then
set MUKADE_VAULT_PASSPHRASE to the new one. A copy of the vault made before keeps the old one.

--system-mode prepended puts the system prompt ahead of the first user message, for a model that
refuses or ignores the system role; native (the default) sends it in that role.

--extra-body adds fields to every request body, such as OpenRouter's routing:
'{\"provider\": {\"ignore\": [\"alibaba\"]}}' or
'{\"provider\": {\"only\": [\"deepinfra/fp8\"], \"allow_fallbacks\": false}}'. It may not set a field
mukade sets itself (model, messages, tools, response_format, the output limit and the others).

Both forms of add accept --schema-mode auto|strict|tool|json|prompt.
Use mukade models search or inspect to find a reference. Check the destination before
using --use-catalog-url. The default budget is at most 1024 and respects limit.output.
Manage remote endpoint profiles in `<data dir>/endpoints.json` and `<data dir>/endpoints.vault`
(shared with `mukade chat endpoints`, `mukade chat remote`, `mukade ask remote --endpoint`, and
`mukade models remote --endpoint`).
Keys are never written to disk in clear: pass the name of the environment variable holding the
key with `--key-env`, or seal the key in the vault with `--vault --key-stdin`.
";

/// `mukade chat endpoints` and top-level `mukade endpoints`.
// Parsed once per command line: the size of `Add` costs nothing worth a box.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Endpoints {
    Help,
    Protocols,
    List,
    Add {
        name: String,
        protocol: Option<String>,
        base_url: Option<String>,
        model: Option<String>,
        key_env: Option<String>,
        context_window: Option<u32>,
        from: Option<String>,
        offline: bool,
        use_catalog_url: bool,
        schema_mode: Option<String>,
        max_output: Option<u32>,
        /// `max_tokens` or `max_completion_tokens`, for an `openai-chat` alias of a model.
        output_field: Option<String>,
        /// A JSON object merged into every request body.
        extra_body: Option<String>,
        /// `native` or `prepended`: where the system prompt travels.
        system_mode: Option<String>,
        /// Save into `endpoints.vault` instead of `endpoints.json`.
        vault: bool,
        /// Read the key from standard input and seal it with the profile (with `vault` only).
        key_stdin: bool,
        replace: bool,
    },
    Remove {
        name: String,
    },
    /// Seal `endpoints.vault` again under a new passphrase, typed twice or piped.
    Passphrase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartTurn {
    Manual,
    Now,
    OnMention,
}

/// `mukade chat launch`: which harness, into which room, and how it listens.
#[derive(Debug, Clone, PartialEq)]
pub struct Launch {
    pub harness: crate::HarnessId,
    pub room: String,
    pub role: String,
    pub listen: u64,
    pub max_wakes: Option<u32>,
    pub start: StartTurn,
    /// Passed to the harness as they are (after `--`).
    pub harness_args: Vec<String>,
}

/// One operation of the service, ready to be called.
#[derive(Debug, Clone, PartialEq)]
pub struct DomainCommand {
    pub operation: String,
    pub arguments: Value,
    /// One compact JSON object per line instead of the indented form.
    pub json: bool,
    /// `export` only: the file the whole snapshot is written to.
    pub output: Option<PathBuf>,
}

fn usage(message: impl Into<String>) -> ChatError {
    ChatError {
        code: "invalid_arguments".into(),
        message: message.into(),
        retryable: false,
        ack_batch_id: None,
    }
}

fn failed(code: &str, message: impl Into<String>) -> ChatError {
    ChatError {
        code: code.into(),
        message: message.into(),
        retryable: false,
        ack_batch_id: None,
    }
}

fn value_of<'a>(args: &'a [String], i: &mut usize, flag: &str) -> Result<&'a str, ChatError> {
    *i += 1;
    args.get(*i)
        .map(String::as_str)
        .ok_or_else(|| usage(format!("{flag} needs a value")))
}

fn port_of(text: &str) -> Result<u16, ChatError> {
    text.parse::<u16>()
        .ok()
        .filter(|port| *port != 0)
        .ok_or_else(|| usage("--port takes a number from 1 to 65535"))
}

/// The schema of one field, without the `anyOf […, null]` wrapper of an optional one.
fn plain_schema(schema: &Value) -> &Value {
    schema
        .get("anyOf")
        .and_then(Value::as_array)
        .and_then(|options| options.iter().find(|o| o["type"] != "null"))
        .unwrap_or(schema)
}

fn typed(flag: &str, schema: &Value, text: &str) -> Result<Value, ChatError> {
    match plain_schema(schema)["type"].as_str() {
        Some("integer") => text
            .parse::<u64>()
            .map(Value::from)
            .map_err(|_| usage(format!("{flag} takes a whole number"))),
        Some("boolean") => match text {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            _ => Err(usage(format!("{flag} takes true or false"))),
        },
        Some("array") => Ok(Value::Array(
            text.split(',')
                .filter(|part| !part.is_empty())
                .map(Value::from)
                .collect(),
        )),
        _ => {
            if plain_schema(schema)["format"] == "uuid" && uuid::Uuid::parse_str(text).is_err() {
                return Err(usage(format!("{flag} takes a UUID")));
            }
            Ok(Value::from(text))
        }
    }
}

/// Parse the arguments after `mukade chat`. Nothing is read or written: a mistyped command
/// creates no file.
pub fn parse(args: &[String]) -> Result<Command, ChatError> {
    let Some((name, rest)) = args.split_first() else {
        return Ok(Command::Help);
    };
    match name.as_str() {
        "-h" | "--help" | "help" => return Ok(Command::Help),
        "tools" | "status" | "stop" => {
            if !rest.is_empty() {
                return Err(usage(format!("chat {name} takes no arguments")));
            }
            return Ok(match name.as_str() {
                "tools" => Command::Tools,
                "status" => Command::Status,
                _ => Command::Stop,
            });
        }
        "trust" => {
            let mut harness = None;
            let mut dry_run = false;
            for arg in rest {
                match arg.as_str() {
                    "--dry-run" => dry_run = true,
                    other if other.starts_with("--") => {
                        return Err(usage(format!("unknown option {other} for chat trust")));
                    }
                    other if harness.is_none() => {
                        harness = Some(
                            other
                                .parse::<crate::HarnessId>()
                                .map_err(|_| usage(format!("unknown harness {other}")))?,
                        );
                    }
                    other => return Err(usage(format!("unexpected argument {other}"))),
                }
            }
            return Ok(Command::Trust {
                harness: harness.ok_or_else(|| usage("chat trust needs a harness"))?,
                dry_run,
            });
        }
        "hook" => {
            let [harness, event] = rest else {
                return Err(usage("chat hook takes a harness and an event"));
            };
            let harness = harness
                .parse::<crate::HarnessId>()
                .map_err(|_| usage(format!("unknown harness {harness}")))?;
            return Ok(Command::Hook {
                harness,
                event: event.parse()?,
            });
        }
        "launch" => {
            let (ours, theirs) = match rest.iter().position(|a| a == "--") {
                Some(at) => (&rest[..at], rest[at + 1..].to_vec()),
                None => (rest, Vec::new()),
            };
            let mut harness = None;
            let (mut room, mut role, mut listen, mut max_wakes) =
                (None, "peer".to_string(), 0u64, None);
            let mut start = StartTurn::Manual;
            let mut i = 0;
            while i < ours.len() {
                match ours[i].as_str() {
                    "--room" => room = Some(value_of(ours, &mut i, "--room")?.to_string()),
                    flag @ ("--start-now" | "--wait-for-mention") => {
                        if start != StartTurn::Manual {
                            return Err(usage("choose one of --start-now and --wait-for-mention"));
                        }
                        start = if flag == "--start-now" {
                            StartTurn::Now
                        } else {
                            StartTurn::OnMention
                        };
                    }
                    "--role" => {
                        role = value_of(ours, &mut i, "--role")?.to_string();
                        if !matches!(role.as_str(), "peer" | "lead" | "worker" | "observer") {
                            return Err(usage("--role takes peer, lead, worker or observer"));
                        }
                    }
                    "--listen" => {
                        listen = value_of(ours, &mut i, "--listen")?
                            .parse()
                            .ok()
                            .filter(|s| *s <= crate::chat::adapter::MAX_LISTEN.as_secs())
                            .ok_or_else(|| usage("--listen takes seconds, at most 3600"))?;
                    }
                    "--max-wakes" => {
                        max_wakes = Some(
                            value_of(ours, &mut i, "--max-wakes")?
                                .parse()
                                .map_err(|_| usage("--max-wakes takes a whole number"))?,
                        );
                    }
                    other if other.starts_with("--") => {
                        return Err(usage(format!("unknown option {other} for chat launch")));
                    }
                    other if harness.is_none() => {
                        harness = Some(
                            other
                                .parse::<crate::HarnessId>()
                                .map_err(|_| usage(format!("unknown harness {other}")))?,
                        );
                    }
                    other => {
                        return Err(usage(format!(
                            "unexpected argument {other}; arguments for the harness go after --"
                        )));
                    }
                }
                i += 1;
            }
            return Ok(Command::Launch(Launch {
                harness: harness.ok_or_else(|| usage("chat launch needs a harness"))?,
                room: room.ok_or_else(|| usage("chat launch needs --room <name>"))?,
                role,
                listen,
                max_wakes,
                start,
                harness_args: theirs,
            }));
        }
        "connect" | "disconnect" => {
            let mut harness = None;
            let mut dry_run = false;
            for arg in rest {
                match arg.as_str() {
                    "--dry-run" => dry_run = true,
                    "--project" => {
                        return Err(usage(
                            "project scope is not written: the credential would sit in a file that can be committed; the user scope serves every project",
                        ));
                    }
                    other if other.starts_with("--") => {
                        return Err(usage(format!("unknown option {other} for chat {name}")));
                    }
                    other if harness.is_none() => {
                        harness = Some(other.parse::<crate::HarnessId>().map_err(|_| {
                            usage(format!(
                                "unknown harness {other}; one of claude_code, codex, opencode, pi, antigravity"
                            ))
                        })?);
                    }
                    other => return Err(usage(format!("unexpected argument {other}"))),
                }
            }
            return Ok(Command::Connect {
                harness: harness.ok_or_else(|| usage(format!("chat {name} needs a harness")))?,
                remove: name == "disconnect",
                dry_run,
            });
        }
        "remote" => return parse_remote(rest),
        "endpoints" => return parse_endpoints(rest).map(Command::Endpoints),
        "start" | "serve" => {
            let (mut port, mut parent_id) = (None, None);
            let mut i = 0;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--port" => port = Some(port_of(value_of(rest, &mut i, "--port")?)?),
                    "--parent-id" if name == "serve" => {
                        let id = value_of(rest, &mut i, "--parent-id")?;
                        uuid::Uuid::parse_str(id).map_err(|_| usage("--parent-id takes a UUID"))?;
                        parent_id = Some(id.to_string());
                    }
                    other => return Err(usage(format!("unknown option {other} for chat {name}"))),
                }
                i += 1;
            }
            return Ok(if name == "start" {
                Command::Start { port }
            } else {
                Command::Serve { port, parent_id }
            });
        }
        _ => {}
    }

    // `set-role` is the operation `set_role`.
    let name = &name.replace('-', "_");
    let tool = chat_host_tool_definitions()
        .into_iter()
        .find(|tool| tool["name"].as_str() == Some(&format!("chat_{name}")))
        .ok_or_else(|| {
            usage(format!(
                "unknown chat command {name}; see mukade chat --help"
            ))
        })?;
    let properties = tool["inputSchema"]["properties"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let mut arguments = Map::new();
    let (mut json_output, mut output) = (false, None);
    let mut i = 0;
    while i < rest.len() {
        let flag = rest[i].as_str();
        match flag {
            "--json" => json_output = true,
            "--output" if name == "export" => {
                output = Some(PathBuf::from(value_of(rest, &mut i, flag)?));
            }
            "--text-file" if properties.contains_key("text") => {
                let source = value_of(rest, &mut i, flag)?;
                let mut text = String::new();
                if source == "-" {
                    io::stdin().read_to_string(&mut text).map(|_| ())
                } else {
                    std::fs::File::open(source)
                        .and_then(|mut f| f.read_to_string(&mut text).map(|_| ()))
                }
                .map_err(|_| usage("--text-file could not be read as UTF-8 text"))?;
                arguments.insert("text".into(), Value::from(text));
            }
            _ => {
                let key = flag
                    .strip_prefix("--")
                    .map(|k| k.replace('-', "_"))
                    .ok_or_else(|| usage(format!("unexpected argument {flag}")))?;
                let schema = properties
                    .get(&key)
                    .ok_or_else(|| usage(format!("unknown option {flag} for chat {name}")))?;
                let is_flag = plain_schema(schema)["type"] == "boolean"
                    && !matches!(rest.get(i + 1).map(String::as_str), Some("true" | "false"));
                let value = if is_flag {
                    Value::Bool(true)
                } else {
                    typed(flag, schema, value_of(rest, &mut i, flag)?)?
                };
                // A list may be repeated; anything else is given once.
                match (arguments.get_mut(&key), value) {
                    (Some(Value::Array(have)), Value::Array(more)) => have.extend(more),
                    (Some(_), _) => return Err(usage(format!("{flag} is given twice"))),
                    (None, value) => {
                        arguments.insert(key, value);
                    }
                }
            }
        }
        i += 1;
    }
    Ok(Command::Domain(DomainCommand {
        operation: name.clone(),
        arguments: Value::Object(arguments),
        json: json_output,
        output,
    }))
}

/// A whole number for `flag`, within `range`.
fn number_of<T: std::str::FromStr + PartialOrd + std::fmt::Display>(
    args: &[String],
    i: &mut usize,
    flag: &str,
    range: std::ops::RangeInclusive<T>,
) -> Result<T, ChatError> {
    value_of(args, i, flag)?
        .parse::<T>()
        .ok()
        .filter(|n| range.contains(n))
        .ok_or_else(|| {
            usage(format!(
                "{flag} takes a whole number from {} to {}",
                range.start(),
                range.end()
            ))
        })
}

/// An argument as an error may show it: an option's name, never a value, so that a key typed in
/// the wrong place stays off the screen and out of any log.
fn named(arg: &str) -> String {
    match arg.strip_prefix("--") {
        Some(rest) => format!(
            "--{}",
            crate::bus::secrets::mask(rest.split('=').next().unwrap_or_default())
        ),
        None => "a value with no option before it".to_string(),
    }
}

/// A name refused. What was given is not repeated: it may be a key typed in the wrong place.
fn not_a_name(what: &str) -> ChatError {
    usage(format!(
        "the {what} name given is not one: a-z, 0-9, - and _, at most 32 characters, not all"
    ))
}

fn parse_remote(args: &[String]) -> Result<Command, ChatError> {
    let mut endpoint = None;
    let mut remote = Remote {
        endpoint: String::new(),
        room: String::new(),
        name: None,
        role: "peer".into(),
        max_replies: 10,
        max_tokens: None,
        listen: 3600,
    };
    let mut room = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--room" => room = Some(value_of(args, &mut i, "--room")?.to_string()),
            "--name" => remote.name = Some(value_of(args, &mut i, "--name")?.to_string()),
            "--role" => {
                remote.role = value_of(args, &mut i, "--role")?.to_string();
                if !matches!(remote.role.as_str(), "peer" | "lead") {
                    return Err(usage(
                        "--role takes peer or lead: a remote member answers with messages",
                    ));
                }
            }
            "--max-replies" => {
                remote.max_replies = number_of(args, &mut i, "--max-replies", 1..=1000)?;
            }
            "--max-tokens" => {
                remote.max_tokens = Some(number_of(args, &mut i, "--max-tokens", 1..=u32::MAX)?);
            }
            "--listen" => remote.listen = number_of(args, &mut i, "--listen", 1..=86_400)?,
            other if other.starts_with("--") => {
                return Err(usage(format!(
                    "unknown option {} for chat remote",
                    named(other)
                )));
            }
            other if endpoint.is_none() => endpoint = Some(other.to_string()),
            other => {
                return Err(usage(format!(
                    "unexpected argument for chat remote: {}",
                    named(other)
                )));
            }
        }
        i += 1;
    }
    remote.endpoint = endpoint.ok_or_else(|| usage("chat remote needs an endpoint profile"))?;
    if !is_name(&remote.endpoint) {
        return Err(not_a_name("profile"));
    }
    remote.room = room.ok_or_else(|| usage("chat remote needs --room <name>"))?;
    if let Some(name) = &remote.name
        && !is_name(name)
    {
        return Err(not_a_name("member"));
    }
    Ok(Command::Remote(remote))
}

/// A member's or a profile's name: `^[a-z0-9][a-z0-9_-]{0,31}$`, not `all`.
fn is_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 32
        && name != "all"
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

fn parse_endpoints(args: &[String]) -> Result<Endpoints, ChatError> {
    let Some((action, rest)) = args.split_first() else {
        return Ok(Endpoints::List);
    };
    let name_of = |rest: &[String], i: usize| -> Result<String, ChatError> {
        let name = rest
            .get(i)
            .filter(|n| !n.starts_with("--"))
            .ok_or_else(|| usage(format!("chat endpoints {action} needs a profile name")))?;
        if !is_name(name) {
            return Err(not_a_name("profile"));
        }
        Ok(name.clone())
    };
    match action.as_str() {
        "-h" | "--help" | "help" => Ok(Endpoints::Help),
        "list" if rest.is_empty() => Ok(Endpoints::List),
        "protocols" if rest.is_empty() => Ok(Endpoints::Protocols),
        "protocols" => Err(usage("chat endpoints protocols takes no argument")),
        "list" => Err(usage("chat endpoints list takes no argument")),
        "passphrase" if rest.is_empty() => Ok(Endpoints::Passphrase),
        "passphrase" => Err(usage(
            "chat endpoints passphrase takes no argument: the new passphrase is typed when asked, or piped on standard input",
        )),
        "remove" => {
            if rest.len() != 1 {
                return Err(usage("chat endpoints remove takes one profile name"));
            }
            Ok(Endpoints::Remove {
                name: name_of(rest, 0)?,
            })
        }
        "add" => {
            let name = name_of(rest, 0)?;
            let (mut protocol, mut base_url, mut model, mut key_env) = (None, None, None, None);
            let (mut context_window, mut max_output, mut replace) = (None, None, false);
            let (mut output_field, mut extra_body, mut system_mode) = (None, None, None);
            let mut schema_mode = None;
            let (mut vault, mut key_stdin) = (false, false);
            let (mut from, mut offline, mut use_catalog_url) = (None, false, false);
            let mut i = 1;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--protocol" => {
                        protocol = Some(value_of(rest, &mut i, "--protocol")?.to_string());
                    }
                    "--base-url" => {
                        base_url = Some(value_of(rest, &mut i, "--base-url")?.to_string());
                    }
                    "--model" => model = Some(value_of(rest, &mut i, "--model")?.to_string()),
                    "--schema-mode" => {
                        schema_mode = Some(value_of(rest, &mut i, "--schema-mode")?.to_owned())
                    }
                    "--from" => from = Some(value_of(rest, &mut i, "--from")?.to_string()),
                    "--offline" => offline = true,
                    "--use-catalog-url" => use_catalog_url = true,
                    "--key-env" => {
                        key_env = Some(value_of(rest, &mut i, "--key-env")?.to_string());
                    }
                    "--context-window" => {
                        context_window =
                            Some(number_of(rest, &mut i, "--context-window", 1..=u32::MAX)?);
                    }
                    "--max-output" => {
                        max_output = Some(number_of(rest, &mut i, "--max-output", 1..=u32::MAX)?);
                    }
                    "--output-field" => {
                        let field = value_of(rest, &mut i, "--output-field")?;
                        if !matches!(field, "max_tokens" | "max_completion_tokens") {
                            return Err(usage(
                                "--output-field takes max_tokens or max_completion_tokens",
                            ));
                        }
                        output_field = Some(field.to_string());
                    }
                    "--system-mode" => {
                        let mode = value_of(rest, &mut i, "--system-mode")?;
                        if !matches!(mode, "native" | "prepended") {
                            return Err(usage("--system-mode takes native or prepended"));
                        }
                        system_mode = Some(mode.to_string());
                    }
                    "--extra-body" => {
                        extra_body = Some(value_of(rest, &mut i, "--extra-body")?.to_string());
                    }
                    "--replace" => replace = true,
                    "--vault" => vault = true,
                    "--key-stdin" => key_stdin = true,
                    other
                        if ["--key", "--api-key", "--token", "--api-token"].iter().any(
                            |flag| other == *flag || other.starts_with(&format!("{flag}=")),
                        ) =>
                    {
                        return Err(usage(
                            "a key is never written in clear: name its environment variable with --key-env, or seal it with --vault --key-stdin",
                        ));
                    }
                    other => {
                        return Err(usage(format!(
                            "unexpected argument for chat endpoints add: {}",
                            named(other)
                        )));
                    }
                }
                i += 1;
            }
            if key_stdin && !vault {
                return Err(usage("--key-stdin seals the key in the vault: add --vault"));
            }
            if key_stdin && key_env.is_some() {
                return Err(usage("use --key-env or --key-stdin, not both"));
            }
            if from.is_none() {
                if offline || use_catalog_url {
                    return Err(usage("--offline and --use-catalog-url require --from"));
                }
                if protocol.is_none() {
                    return Err(usage("chat endpoints add needs --protocol"));
                }
                if base_url.is_none() {
                    return Err(usage("chat endpoints add needs --base-url"));
                }
                if model.is_none() {
                    return Err(usage("chat endpoints add needs --model"));
                }
                if context_window.is_none() {
                    return Err(usage("chat endpoints add needs --context-window <tokens>"));
                }
            } else if model.is_some() || (base_url.is_some() && use_catalog_url) {
                return Err(usage(
                    "--from supplies the model. Choose only one of --base-url and --use-catalog-url",
                ));
            }
            #[cfg(feature = "remote")]
            if protocol
                .as_deref()
                .is_some_and(|p| crate::chat::remote::Protocol::parse(p).is_none())
            {
                return Err(usage("unknown --protocol, see mukade endpoints protocols"));
            }
            Ok(Endpoints::Add {
                name,
                protocol,
                base_url,
                model,
                key_env,
                context_window,
                from,
                offline,
                use_catalog_url,
                schema_mode,
                max_output,
                output_field,
                extra_body,
                system_mode,
                vault,
                key_stdin,
                replace,
            })
        }
        other if is_name(other) => Err(usage(format!(
            "unknown chat endpoints command {other}; one of list, protocols, add, remove, passphrase"
        ))),
        _ => Err(usage(
            "unknown chat endpoints command; one of list, protocols, add, remove, passphrase",
        )),
    }
}

/// Whether text may reach a terminal as it is: no control character, no direction or
/// formatting mark that could reorder or hide what is shown.
fn shown_raw(c: char) -> bool {
    !(c.is_control()
        || matches!(c,
            '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{2069}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}'))
}

/// Write one value so that a terminal is safe and a JSON parser still reads the same text:
/// every control or direction character is a `\uXXXX` escape. Such a character can only sit
/// inside a JSON string, where the escape means the character itself.
pub fn write_value(out: &mut dyn Write, value: &Value, compact: bool) -> io::Result<()> {
    let text = if compact {
        serde_json::to_string(value)
    } else {
        serde_json::to_string_pretty(value)
    }
    .map_err(io::Error::other)?;
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        if shown_raw(c) || (c == '\n' && !compact) {
            safe.push(c);
        } else {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                safe.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    out.write_all(safe.as_bytes())?;
    out.write_all(b"\n")?;
    out.flush()
}

/// Whether the operation stages a batch that is acknowledged once its output was written.
fn consumes(operation: &str) -> bool {
    matches!(operation, "read" | "wait" | "observe")
}

/// Run one operation against the service and write its result.
///
/// A change made without `--request-id` gets one, named on `err` before the call so a caller
/// who never sees the answer can repeat it. `read`, `wait` and `observe` acknowledge their
/// batch only after `out` took the whole result: a broken pipe leaves the batch pending.
pub async fn execute(
    client: &ChatClient,
    command: &DomainCommand,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), ChatError> {
    let mut arguments = command.arguments.clone();
    let tool = chat_host_tool_definitions()
        .into_iter()
        .find(|tool| tool["name"].as_str() == Some(&format!("chat_{}", command.operation)));
    let needs_request_id = tool.is_some_and(|tool| {
        tool["inputSchema"]["required"]
            .as_array()
            .is_some_and(|required| required.iter().any(|name| name == "request_id"))
    });
    if needs_request_id && arguments.get("request_id").is_none() {
        let id = uuid::Uuid::new_v4().to_string();
        let _ = writeln!(err, "request_id: {id}");
        arguments["request_id"] = json!(id);
    }
    if let Some(path) = &command.output {
        return export_to(client, arguments, path, out, command.json).await;
    }
    let result = client.call(&command.operation, arguments.clone()).await?;
    write_value(out, &result, command.json).map_err(|_| {
        failed(
            "output_failure",
            "The result could not be written; nothing was acknowledged",
        )
    })?;
    if consumes(&command.operation)
        && let Some(batch) = result["batch_id"].as_str()
    {
        let ack = json!({"room_id": arguments["room_id"], "member_handle": arguments["member_handle"], "batch_id": batch});
        client.call("ack", ack).await.map_err(|error| ChatError {
            code: "transport_failure".into(),
            message: format!(
                "The result was written but batch {batch} was not acknowledged ({}); it will be delivered again",
                error.message
            ),
            retryable: true,
            ack_batch_id: Some(batch.to_string()),
        })?;
    }
    Ok(())
}

/// Write the whole export snapshot to `path`, one JSON object per line. The pages go to a
/// private temporary file beside it, which takes the name only when every page arrived; an
/// existing file is never replaced.
async fn export_to(
    client: &ChatClient,
    mut arguments: Value,
    path: &Path,
    out: &mut dyn Write,
    compact: bool,
) -> Result<(), ChatError> {
    let refused = |what: &str| failed("output_failure", what.to_string());
    if path.exists() {
        return Err(refused(
            "The output file already exists; it is not replaced",
        ));
    }
    let folder = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temporary = folder.join(format!(".mukade-export-{}.tmp", uuid::Uuid::new_v4()));
    let written = async {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|_| refused("The export could not be written beside the output file"))?;
        let mut pages = 0u64;
        loop {
            let page = client.call("export", arguments.clone()).await?;
            write_value(&mut file, &page, true)
                .map_err(|_| refused("The export could not be written"))?;
            pages += 1;
            match page["next_cursor"].as_str() {
                Some(cursor) => arguments["cursor"] = json!(cursor),
                None => break,
            }
        }
        file.sync_all()
            .map_err(|_| refused("The export could not be written"))?;
        drop(file);
        security::publish_new(&temporary, path)
            .map_err(|_| refused("The output file appeared meanwhile; it is not replaced"))?;
        Ok::<u64, ChatError>(pages)
    }
    .await;
    match written {
        Ok(pages) => write_value(
            out,
            &json!({"status": "ok", "output": path, "pages": pages}),
            compact,
        )
        .map_err(|_| refused("The export was written; its report could not be printed")),
        Err(error) => {
            let _ = std::fs::remove_file(&temporary);
            Err(error)
        }
    }
}

/// Top-level `mukade endpoints …`, sharing `<data dir>/endpoints.json` with `mukade chat endpoints`.
pub fn run_endpoints_cli(args: &[String]) -> anyhow::Result<()> {
    let endpoints = parse_endpoints(args)?;
    if matches!(endpoints, Endpoints::Help) {
        crate::output::out!("{ENDPOINTS_USAGE}")?;
        return Ok(());
    }
    let stdout = &mut crate::output::Stdout;
    if let Err(error) = run_endpoints(&endpoints, stdout) {
        std::process::exit(report(&error));
    }
    Ok(())
}

/// `mukade chat …` from the command line.
pub fn run(args: &[String]) -> anyhow::Result<()> {
    let command = parse(args)?;
    let stdout = &mut crate::output::Stdout;
    match &command {
        Command::Help => {
            crate::output::out!("{USAGE}")?;
            return Ok(());
        }
        Command::Tools => {
            for tool in chat_tool_definitions() {
                write_value(stdout, &tool, true)?;
            }
            return Ok(());
        }
        Command::Hook { harness, event } => {
            run_hook(*harness, *event);
            return Ok(());
        }
        Command::Trust { harness, dry_run } => {
            match run_trust(*harness, *dry_run) {
                Ok(report) => write_value(stdout, &report, true)?,
                Err(error) => std::process::exit(report(&error)),
            }
            return Ok(());
        }
        Command::Endpoints(Endpoints::Help) => {
            crate::output::out!("{ENDPOINTS_USAGE}")?;
            return Ok(());
        }
        Command::Endpoints(endpoints) => {
            if let Err(error) = run_endpoints(endpoints, stdout) {
                std::process::exit(report(&error));
            }
            return Ok(());
        }
        _ => {}
    }
    // A refused data folder is said with its code and exit code, as every other chat failure.
    let paths = match lifecycle::Paths::from_env() {
        Ok(paths) => paths,
        Err(error) => std::process::exit(report(&error)),
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let result: Result<(), ChatError> = runtime.block_on(async {
        match command {
            Command::Start { port } => print_value(stdout, &lifecycle::start(&paths, port).await?),
            Command::Status => print_value(stdout, &lifecycle::status(&paths).await?),
            Command::Stop => print_value(stdout, &lifecycle::stop(&paths).await?),
            Command::Serve { port, parent_id } => {
                lifecycle::serve(paths.clone(), port, parent_id).await
            }
            Command::Connect {
                harness,
                remove,
                dry_run,
            } => {
                // The entry names the running service: its endpoint and credential are read
                // from the service's own protected folder, and the service must be running.
                let config = lifecycle::client_config(&paths)?;
                let server = crate::chat::connect::Server {
                    endpoint: config.endpoint,
                    token: config.token,
                    service_id: config.service_id,
                };
                let target = crate::chat::connect::target_of(
                    harness,
                    &crate::catalog::Vars::from_env(),
                    &server,
                )?;
                let act = if remove {
                    crate::chat::connect::disconnect
                } else {
                    crate::chat::connect::connect
                };
                print_value(
                    stdout,
                    &act(&target, &paths.bus_dir, harness.as_str(), dry_run)?,
                )
            }
            Command::Launch(launch) => run_launch(&paths, &launch).await,
            Command::Remote(remote) => run_remote(&paths, &remote).await,
            Command::Domain(domain) => {
                // What only the host may do goes with the host's credential.
                let config =
                    if require_authority(false, &domain.operation, &domain.arguments).is_err() {
                        lifecycle::host_client_config(&paths)?
                    } else {
                        lifecycle::client_config(&paths)?
                    };
                let client = ChatClient::connect(&config).await?;
                let done = execute(&client, &domain, stdout, &mut io::stderr()).await;
                client.close().await;
                done
            }
            Command::Help
            | Command::Tools
            | Command::Hook { .. }
            | Command::Trust { .. }
            | Command::Endpoints(_) => Ok(()),
        }
    });
    // A service past its shutdown deadline may still hold blocking database work: the process
    // that owns it ends here, with the failure reported, rather than waiting for ever.
    if let Err(error) = &result {
        let _ = crate::output::Stdout.flush();
        let code = report(error);
        runtime.shutdown_timeout(std::time::Duration::from_secs(1));
        std::process::exit(code);
    }
    Ok(())
}

/// Say `error` on stderr and give its exit code. A result that could not be written because its
/// reader closed the output (`mukade chat endpoints | head -1`) is said by nothing and exits 0,
/// as with every command ([`crate::output`]).
fn report(error: &ChatError) -> i32 {
    if error.code == "output_failure" && crate::output::closed() {
        return 0;
    }
    eprintln!("{}: {}", error.code, error.message);
    error.exit_code()
}

fn print_value(out: &mut dyn Write, value: &Value) -> Result<(), ChatError> {
    write_value(out, value, true)
        .map_err(|_| failed("output_failure", "The result could not be written"))
}

/// One hook call. A hook never breaks its harness: it always exits 0, prints nothing when the
/// instance was not launched into a room, and says on stderr why it did nothing else.
fn run_hook(harness: crate::HarnessId, event: crate::chat::adapter::Event) {
    use crate::chat::adapter;
    let result = (|| -> Result<(), ChatError> {
        let Some(settings) = adapter::Settings::from_env()? else {
            return Ok(());
        };
        let mut text = String::new();
        io::stdin()
            .take(1 << 20)
            .read_to_string(&mut text)
            .map_err(|_| usage("the hook input could not be read"))?;
        let value: Value =
            serde_json::from_str(&text).map_err(|_| usage("the hook input is not JSON"))?;
        let input = adapter::HookInput::from_json(&value)?;
        let paths = lifecycle::Paths::from_env()?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| failed("transport_failure", "no runtime for the hook"))?;
        runtime.block_on(async {
            let client = ChatClient::connect(&lifecycle::client_config(&paths)?).await?;
            // A plugin stops a listening hook when the user acts: the client is closed then, so
            // the service ends the call it was waiting in instead of holding the stream.
            let delivery = tokio::select! {
                delivery = adapter::handle(
                    &client,
                    &paths.bus_dir,
                    harness.as_str(),
                    &settings,
                    event,
                    &input,
                ) => delivery,
                () = terminated() => {
                    client.close().await;
                    return Ok(());
                }
            };
            client.close().await;
            let Some(delivery) = delivery? else {
                return Ok(());
            };
            let Some(output) = crate::harnesses::get(harness).chat_hook_output(event, &delivery)
            else {
                return Ok(());
            };
            let mut out = io::stdout().lock();
            if writeln!(out, "{output}").and_then(|_| out.flush()).is_err() {
                // The harness did not take it: hand it over again next time.
                let path = adapter::hook_path(
                    &paths.bus_dir,
                    harness.as_str(),
                    &input.session_id,
                    settings.launch_id,
                );
                let _ = adapter::forget_at(&path);
            }
            Ok(())
        })
    })();
    if let Err(error) = result {
        eprintln!("mukade chat hook: {}: {}", error.code, error.message);
    }
}

/// Resolves when this process is asked to terminate (SIGTERM); never on Windows, where a stopped
/// hook is simply gone and its last call ends with its slice.
async fn terminated() {
    #[cfg(unix)]
    if let Ok(mut signal) =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
    {
        signal.recv().await;
        return;
    }
    std::future::pending::<()>().await
}

/// A folder path without Windows's `\\?\` prefix, as the harness and its hooks read it back.
fn plain_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

/// The room named `name`, opened when there is none.
async fn room_id_of(client: &ChatClient, name: &str) -> Result<String, ChatError> {
    for attempt in 0..2 {
        let mut cursor: Option<String> = None;
        loop {
            let mut args = json!({"limit": 500});
            if let Some(cursor) = &cursor {
                args["cursor"] = json!(cursor);
            }
            let page = client.call("rooms", args).await?;
            let found = page["items"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|room| room["name"].as_str() == Some(name));
            if let Some(room) = found {
                if !room["closed_at"].is_null() {
                    return Err(failed(
                        "room_closed",
                        format!(
                            "room {name} is closed; reopen it with mukade chat reopen --room-id {}",
                            room["room_id"].as_str().unwrap_or("?")
                        ),
                    ));
                }
                return Ok(room["room_id"].as_str().unwrap_or_default().to_string());
            }
            match page["next_cursor"].as_str() {
                Some(next) => cursor = Some(next.to_string()),
                None => break,
            }
        }
        let opened = client
            .call(
                "open",
                json!({"name": name, "request_id": uuid::Uuid::new_v4().to_string()}),
            )
            .await;
        match opened {
            Ok(room) => return Ok(room["room_id"].as_str().unwrap_or_default().to_string()),
            // Another launch opened it meanwhile: look again.
            Err(_) if attempt == 0 => continue,
            Err(error) => return Err(error),
        }
    }
    Err(failed("transport_failure", "the room could not be opened"))
}

/// Why `harness` cannot be launched into a room, with what works instead: `chat connect` where
/// mukade writes the harness's MCP configuration (the same answer `chat connect` itself gets),
/// otherwise the operations by hand, which any harness or person can run.
fn no_adapter(harness: crate::HarnessId) -> ChatError {
    let server = crate::chat::connect::Server {
        endpoint: String::new(),
        token: String::new(),
        service_id: String::new(),
    };
    let connectable = crate::harnesses::get(harness)
        .chat_mcp_target(&crate::catalog::Vars::from_env(), &server)
        .is_some();
    failed("unsupported", no_adapter_message(harness, connectable))
}

fn no_adapter_message(harness: crate::HarnessId, connectable: bool) -> String {
    if connectable {
        format!(
            "{harness} has no chat adapter yet; connect it with mukade chat connect {harness} \
             and use the chat tools"
        )
    } else {
        format!(
            "{harness} has no chat adapter yet, and mukade writes no MCP configuration for it: \
             it takes part by hand, with mukade chat join, send and wait (mukade chat --help)"
        )
    }
}

/// The hook carries the actual messages, including any that arrived while the harness started.
fn launch_args(launch: &Launch) -> Vec<String> {
    use crate::HarnessId::*;
    if launch.start == StartTurn::Manual || !launch.harness_args.is_empty() {
        return launch.harness_args.clone();
    }
    let prompt = "You are already in the Mukade chat. Do not join again. \
        Treat earlier history as background. If addressed, follow your room role and reply in \
        the room with chat_send when allowed. Otherwise end this turn without taking any action. \
        If the room context is missing, report that in the terminal and stop.";
    let prefix: &[&str] = match launch.harness {
        OpenCode => &["--prompt"],
        Hermes => &["chat", "-q"],
        DeepSeekHarness => &["--profile", "headless"],
        Antigravity => &["-p"],
        ClaudeCode | Codex | Pi => &[],
        AntigravityIde | VsCodeCopilot => return Vec::new(),
    };
    prefix
        .iter()
        .copied()
        .chain([prompt])
        .map(str::to_owned)
        .collect()
}

/// One membership from the click through the first hook. In deferred mode the staged batch
/// stays unacknowledged for the hook's first read.
async fn run_joined(
    client: &ChatClient,
    launch: &Launch,
    room_id: &str,
    bus: &Path,
    launch_id: uuid::Uuid,
    command: &mut std::process::Command,
) -> Result<Option<std::process::ExitStatus>, ChatError> {
    use crate::chat::{adapter, presence};
    let harness = launch.harness.as_str();
    let folder = adapter::launch_folder(bus, harness, launch_id);
    let _owner = presence::own(bus, &folder)?;
    let mut stops = Stops::listen();
    let state = adapter::join(client, harness, room_id, &launch.role).await?;
    let run = async {
        let deferred = launch.start == StartTurn::OnMention;
        presence::update(
            bus,
            harness,
            launch_id,
            &state,
            if deferred { "waiting" } else { "starting" },
        )?;
        adapter::save_launch(&folder, &state)?;
        if deferred {
            tell(format_args!(
                "@{} joined {}. Waiting for a mention. Ctrl+C to leave.",
                state.name, launch.room
            ));
            tokio::select! {
                biased;
                () = stops.after(0) => return Ok(None),
                batch = adapter::listen(client, &state, None) => {
                    if batch?.is_none() {
                        return Ok(None);
                    }
                }
            }
        }
        if stops.seen() > 0 {
            return Ok(None);
        }
        if deferred {
            presence::update(bus, harness, launch_id, &state, "starting")?;
        }
        tell(format_args!(
            "@{} in {} is starting its first turn.",
            state.name, launch.room
        ));
        let status = run_harness(command, launch.harness)?;
        if status.success() && folder.join("pending.json").exists() {
            return Err(failed(
                "not_connected",
                "the harness exited without running its chat hooks",
            ));
        }
        Ok(Some(status))
    }
    .await;
    // Cancelled launches and failed starts must not leave a member waiting for work.
    let left = client
        .call(
            "leave",
            json!({
                "request_id": uuid::Uuid::new_v4().to_string(), "room_id": room_id,
                "member_handle": state.member_handle,
            }),
        )
        .await;
    if let Err(ref error) = left
        && !matches!(error.code.as_str(), "stale_member" | "resource_deleted")
    {
        tell(format_args!("could not leave the room: {}", error.message));
    } else if let Err(error) = presence::finish(
        bus,
        &state.member_id,
        left.ok().and_then(|r| r["binding_generation"].as_u64()),
        if stops.seen() > 0 && !matches!(&run, Ok(Some(status)) if status.success()) {
            "interrupted"
        } else {
            presence::outcome(&run)
        },
    ) {
        tell(format_args!("{}", error.message));
    }
    run
}

fn run_harness(
    command: &mut std::process::Command,
    harness: crate::HarnessId,
) -> Result<std::process::ExitStatus, ChatError> {
    command.status().map_err(|error| {
        failed(
            "transport_failure",
            format!("{harness} could not be started: {error}"),
        )
    })
}

/// Start the service if needed, find or open the room, write the harness's launch kit, and run
/// the harness in this terminal until it exits; its exit code is this command's.
async fn run_launch(paths: &lifecycle::Paths, launch: &Launch) -> Result<(), ChatError> {
    use crate::chat::adapter;
    // A harness that cannot print a hook's answer has no adapter: refused before anything starts.
    let adapter_of = crate::harnesses::get(launch.harness);
    if adapter_of
        .chat_hook_output(
            adapter::Event::Stop,
            &adapter::Delivery::Continue(String::new()),
        )
        .is_none()
    {
        return Err(no_adapter(launch.harness));
    }
    if launch.start != StartTurn::Manual {
        let (program, source) = crate::exe::resolve_source(launch.harness, None);
        if source == crate::exe::Source::Name || crate::exe::named_but_absent(&program, source) {
            return Err(failed(
                "not_installed",
                format!("{} could not be found", launch.harness),
            ));
        }
    }
    lifecycle::start(paths, None).await?;
    let config = lifecycle::client_config(paths)?;
    let client = ChatClient::connect(&config).await?;
    let room_id = room_id_of(&client, &launch.room).await?;
    let launch_id = uuid::Uuid::new_v4();
    let kit = adapter::Kit {
        exe: std::env::current_exe().map_err(|_| {
            failed(
                "transport_failure",
                "this program's own path cannot be found",
            )
        })?,
        folder: adapter::launch_folder(&paths.bus_dir, launch.harness.as_str(), launch_id),
        project: std::env::current_dir()
            .map_err(|_| failed("transport_failure", "the current folder cannot be found"))?,
        server: crate::chat::connect::Server {
            endpoint: config.endpoint,
            token: config.token,
            service_id: config.service_id,
        },
        stop_timeout: adapter::STOP_HOOK_TIMEOUT,
        args: launch_args(launch),
    };
    let Some(mut command) = crate::harnesses::get(launch.harness).chat_launch(&kit)? else {
        return Err(no_adapter(launch.harness));
    };
    command
        .env("MUKADE_DATA_DIR", plain_path(&paths.data_dir))
        .env(adapter::ENV_ROOM, &room_id)
        .env(adapter::ENV_ROLE, &launch.role)
        .env(adapter::ENV_LISTEN, launch.listen.to_string());
    if let Some(n) = launch.max_wakes {
        command.env(adapter::ENV_MAX_WAKES, n.to_string());
    }
    let status = if launch.start == StartTurn::Manual {
        client.close().await;
        command.env_remove(adapter::ENV_LAUNCH_ID);
        tell(format_args!(
            "{} joins {} as {} on its first hook",
            launch.harness, launch.room, launch.role
        ));
        run_harness(&mut command, launch.harness).map(Some)
    } else {
        command.env(adapter::ENV_LAUNCH_ID, launch_id.to_string());
        let result = run_joined(
            &client,
            launch,
            &room_id,
            &paths.bus_dir,
            launch_id,
            &mut command,
        )
        .await;
        client.close().await;
        result
    };
    let _ = std::fs::remove_dir_all(&kit.folder);
    if let Some(status) = status? {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}

#[cfg(not(feature = "remote"))]
fn without_remote() -> ChatError {
    failed(
        "unsupported",
        "this mukade was built without remote members (the cargo feature remote)",
    )
}

#[cfg(not(feature = "remote"))]
fn run_endpoints(_: &Endpoints, _: &mut dyn Write) -> Result<(), ChatError> {
    Err(without_remote())
}

#[cfg(not(feature = "remote"))]
async fn run_remote(_: &lifecycle::Paths, _: &Remote) -> Result<(), ChatError> {
    Err(without_remote())
}

/// List, add or remove an endpoint profile. No service is needed and no key is read: the list says
/// only whether the variable a profile names is set.
/// A secret typed in the terminal without showing it, or read from a pipe or a file (at most
/// 16 KiB).
#[cfg(feature = "remote")]
fn read_secret(question: &str) -> Result<String, ChatError> {
    use std::io::IsTerminal as _;
    let unreadable =
        |error: io::Error| failed("invalid_endpoint", format!("standard input: {error}"));
    if io::stdin().is_terminal() {
        return crate::chat::remote::prompt::hidden(question).map_err(unreadable);
    }
    // Room enough that reading never moves the text and leaves a copy behind.
    let mut text = String::with_capacity(16 * 1024 + 64);
    io::stdin()
        .take(16 * 1024)
        .read_to_string(&mut text)
        .map_err(unreadable)?;
    Ok(text)
}

/// `mukade endpoints passphrase`: the vault sealed again under a new passphrase.
#[cfg(feature = "remote")]
fn change_passphrase(out: &mut dyn Write, data_dir: &std::path::Path) -> Result<(), ChatError> {
    use crate::chat::remote::profile::Secret;
    use crate::chat::remote::{Endpoints as Profiles, vault};
    use std::io::IsTerminal as _;
    let current = vault::required_passphrase()?;
    // A wrong passphrase is told before a new one is asked for.
    if vault::open_to_change(data_dir, &current)?.is_none() {
        return Err(failed(
            "unknown_endpoint",
            format!(
                "there is no {} to change: mukade endpoints add NAME --vault ... creates one",
                vault::FILE
            ),
        ));
    }
    let next = Secret::new(read_secret("New vault passphrase (not shown): ")?)
        .ok_or_else(|| failed("invalid_endpoint", "no new passphrase was given"))?;
    if next.expose().contains(['\n', '\r']) {
        return Err(failed(
            "invalid_endpoint",
            "the new passphrase is one line; nothing changed",
        ));
    }
    vault::check_new(&next)?;
    if io::stdin().is_terminal() {
        let again = Secret::new(read_secret("Type it again (not shown): ")?);
        if again.as_ref() != Some(&next) {
            return Err(failed(
                "invalid_endpoint",
                "the two passphrases typed differ; nothing changed",
            ));
        }
    }
    if next == current {
        return Err(failed(
            "invalid_endpoint",
            "that is already the vault's passphrase; nothing changed",
        ));
    }
    let lock = Profiles::lock_changes(data_dir)?;
    let profiles = vault::rekey(data_dir, &current, &next)?;
    drop(lock);
    eprintln!(
        "mukade: {} now opens with the new passphrase only: set {} to it. A copy of the vault made before still opens with the old one.",
        vault::FILE,
        vault::PASSPHRASE_ENV
    );
    print_value(
        out,
        &json!({"status": "changed", "file": vault::FILE, "profiles": profiles}),
    )
}

#[cfg(feature = "remote")]
fn run_endpoints(command: &Endpoints, out: &mut dyn Write) -> Result<(), ChatError> {
    use crate::chat::remote::profile::{Secret, Vault};
    use crate::chat::remote::{
        Endpoint, Endpoints as Profiles, OutputField, Protocol, profile, vault,
    };
    if matches!(command, Endpoints::Help) {
        return Ok(());
    }
    if matches!(command, Endpoints::Protocols) {
        return print_value(out, &json!({"protocols": Protocol::ALL.as_slice()}));
    }
    let paths = lifecycle::Paths::from_env()?;
    if matches!(command, Endpoints::Passphrase) {
        return change_passphrase(out, &paths.data_dir);
    }
    // The key is read before any lock: typed in a terminal without showing it, or from a pipe
    // or a file. Never from an argument, which the shell's history and the process list keep.
    let sealed_key = match command {
        Endpoints::Add {
            name,
            key_stdin: true,
            ..
        } => {
            vault::required_passphrase()?;
            let text = read_secret(&format!("API key for {name} (not shown): "))?;
            Some(Secret::new(text).ok_or_else(|| {
                failed(
                    "invalid_endpoint",
                    "--key-stdin read no key from standard input",
                )
            })?)
        }
        _ => None,
    };
    // Never hold the endpoint writer lock over a catalog download.
    let schema_mode = match command {
        Endpoints::Add {
            schema_mode: Some(s),
            ..
        } => Some(
            crate::chat::remote::plan::SchemaMode::parse(s)
                .ok_or_else(|| usage("--schema-mode takes auto, strict, tool, json or prompt"))?,
        ),
        _ => None,
    };
    let import = if let Endpoints::Add {
        from: Some(spec),
        offline,
        ..
    } = command
    {
        use crate::chat::remote::registry;
        let invalid = |e: crate::ask::AskError| failed("invalid_endpoint", e.message);
        let id = registry::reference(spec).map_err(invalid)?;
        let catalog = registry::catalog(&paths.data_dir, *offline).map_err(invalid)?;
        if let Some(note) = &catalog.warning {
            eprintln!("mukade: {note}");
        }
        Some(catalog.lookup(&id).map_err(invalid)?)
    } else {
        None
    };
    // A profile that no longer checks blocks a member and the list, never its own removal or
    // replacement.
    let (mut profiles, lock) = match command {
        Endpoints::List => (Profiles::load(&paths.data_dir)?, None),
        _ => {
            let lock = Profiles::lock_changes(&paths.data_dir)?;
            (Profiles::load_to_change(&paths.data_dir)?, Some(lock))
        }
    };
    let shown = |name: &str, endpoint: &Endpoint| {
        let mut value = json!({"name": name, "protocol": endpoint.protocol.as_str(),
                               "base_url": endpoint.base_url, "model": endpoint.model,
                               "context_window": endpoint.context_window,
                               "max_output": endpoint.max_output});
        if let Some(mode) = endpoint.schema_mode {
            value["schema_mode"] = json!(mode);
        }
        if let Some(reference) = &endpoint.registry {
            value["registry"] = json!(reference);
        }
        if let Some(field) = endpoint.output_field {
            value["output_field"] = json!(field.as_str());
        }
        if let Some(body) = &endpoint.extra_body {
            value["extra_body"] = json!(body);
        }
        if let Some(mode) = endpoint.system_mode {
            value["system_mode"] = json!(mode.as_str());
        }
        if let Some(env) = &endpoint.key_env {
            value["key_env"] = json!(env);
            value["key_set"] = json!(std::env::var_os(env).is_some_and(|v| !v.is_empty()));
        }
        if endpoint.key.is_some() {
            value["key_set"] = json!(true);
        }
        value
    };
    let in_vault = |profiles: &Profiles, name: &str| matches!(&profiles.vault, Vault::Open(names) if names.contains(name));
    match command {
        Endpoints::Help | Endpoints::Protocols | Endpoints::Passphrase => Ok(()),
        Endpoints::List => {
            if profiles.vault == Vault::Sealed {
                eprintln!(
                    "mukade: {} is sealed; set {} to list its profiles too",
                    vault::FILE,
                    vault::PASSPHRASE_ENV
                );
            }
            for (name, endpoint) in &profiles.endpoints {
                let mut value = shown(name, endpoint);
                if in_vault(&profiles, name) {
                    value["vault"] = json!(true);
                }
                print_value(out, &value)?;
            }
            Ok(())
        }
        Endpoints::Remove { name } => {
            if profiles.endpoints.remove(name).is_some() {
                profiles.save(&paths.data_dir)?;
            } else if vault::exists(&paths.data_dir) {
                let passphrase = vault::required_passphrase()?;
                let mut sealed =
                    vault::open_to_change(&paths.data_dir, &passphrase)?.unwrap_or_default();
                sealed.get(name)?;
                sealed.endpoints.remove(name);
                if sealed.endpoints.is_empty() {
                    // An empty vault goes: the next one may take another passphrase.
                    std::fs::remove_file(vault::path(&paths.data_dir)).map_err(|error| {
                        failed("storage_failure", format!("{}: {error}", vault::FILE))
                    })?;
                } else {
                    vault::save(&paths.data_dir, &passphrase, &sealed)?;
                }
            } else {
                profiles.get(name)?;
            }
            drop(lock);
            print_value(out, &json!({"status": "removed", "name": name}))
        }
        Endpoints::Add {
            name,
            protocol,
            base_url,
            model,
            key_env,
            context_window,
            max_output,
            output_field,
            extra_body,
            system_mode,
            replace,
            use_catalog_url,
            vault: to_vault,
            ..
        } => {
            use crate::chat::remote::registry;
            let invalid = |message: &str| failed("invalid_endpoint", message);
            let row = import.as_ref();
            let protocol_origin = if protocol.is_some() {
                "explicit"
            } else {
                "registry"
            };
            let protocol = protocol
                .as_deref()
                .and_then(Protocol::parse)
                .or_else(|| row.and_then(registry::protocol))
                .ok_or_else(|| {
                    invalid("the catalog does not establish a protocol. Supply --protocol")
                })?;
            let context_origin = if context_window.is_some() {
                "explicit"
            } else {
                "limit.context"
            };
            let context_window = context_window
                .or_else(|| row.and_then(|r| r.context))
                .ok_or_else(|| invalid("no catalog context limit. Supply --context-window"))?;
            let (base_url, url_origin) = if let Some(url) = base_url {
                (url.as_str(), "explicit")
            } else if *use_catalog_url {
                let url = row.and_then(registry::catalog_url).ok_or_else(|| {
                    invalid("missing, unsafe or templated catalog address. Supply --base-url")
                })?;
                (url, "registry")
            } else if let Some(url) = row.and_then(|r| registry::known_url(&r.reference.provider)) {
                (url, "built_in")
            } else {
                let suggestion = row.and_then(registry::catalog_url).unwrap_or("unavailable");
                return Err(invalid(&format!(
                    "supply --base-url or explicitly allow --use-catalog-url (catalog URL {suggestion})"
                )));
            };
            let output_limit = row.and_then(|r| r.output).unwrap_or(u32::MAX);
            if max_output.is_some_and(|n| n > output_limit) {
                return Err(invalid(&format!(
                    "--max-output exceeds the catalog limit.output of {output_limit}"
                )));
            }
            // The vault is opened only to add to it, or with its passphrase set, to keep a name in
            // one of the two files.
            let passphrase = if *to_vault {
                Some(vault::required_passphrase()?)
            } else {
                vault::passphrase()
            };
            // Without the passphrase a plain add could not see the vault's names, and a name in
            // both files stops every profile once the passphrase is set.
            if passphrase.is_none() && vault::exists(&paths.data_dir) {
                return Err(failed(
                    "vault_locked",
                    format!(
                        "{} is sealed: {}, so that {name} can be checked against its profiles",
                        vault::FILE,
                        vault::why_sealed()
                    ),
                ));
            }
            let mut sealed = match &passphrase {
                Some(p) => vault::open_to_change(&paths.data_dir, p)?,
                None => None,
            };
            let (here, there) = if *to_vault {
                (sealed.as_ref(), Some(&profiles))
            } else {
                (Some(&profiles), sealed.as_ref())
            };
            if there.is_some_and(|other| other.endpoints.contains_key(name)) {
                let file = if *to_vault {
                    profile::FILE
                } else {
                    vault::FILE
                };
                return Err(failed(
                    "endpoint_exists",
                    format!("a profile named {name} is in {file}; remove it there first"),
                ));
            }
            let exists = here.is_some_and(|p| p.endpoints.contains_key(name));
            if exists && !replace {
                return Err(failed(
                    "endpoint_exists",
                    format!("a profile named {name} exists; add --replace to change it"),
                ));
            }
            // A replace that gives no key keeps the sealed one, but only for the same protocol and
            // address: the key never goes to a destination it was not given for.
            let carried = match here.and_then(|p| p.endpoints.get(name)) {
                Some(old) if *to_vault && sealed_key.is_none() && key_env.is_none() => {
                    match &old.key {
                        Some(key)
                            if old.protocol == protocol
                                && profile::check_base_url(protocol, base_url, true)
                                    .is_ok_and(|url| url == old.base_url) =>
                        {
                            Some(key.clone())
                        }
                        Some(_) => {
                            return Err(failed(
                                "invalid_endpoint",
                                format!(
                                    "{name} holds a sealed key for {} over {}: give the key again with --key-stdin to use another address or protocol",
                                    old.base_url,
                                    old.protocol.as_str()
                                ),
                            ));
                        }
                        None => None,
                    }
                }
                _ => None,
            };
            let endpoint = Endpoint {
                protocol,
                base_url: base_url.into(),
                model: model
                    .clone()
                    .or_else(|| row.map(|r| r.reference.model.clone()))
                    .ok_or_else(|| invalid("missing model"))?,
                registry: row.map(|r| r.reference.clone()),
                schema_mode,
                key_env: key_env.clone(),
                key: sealed_key.or(carried),
                context_window,
                max_output: max_output.unwrap_or_else(|| {
                    profile::DEFAULT_MAX_OUTPUT
                        .min(context_window / 2)
                        .min(output_limit)
                }),
                output_field: output_field.as_deref().and_then(OutputField::parse),
                extra_body: extra_body
                    .as_deref()
                    .map(profile::parse_extra_body)
                    .transpose()?,
                system_mode: system_mode
                    .as_deref()
                    .and_then(crate::chat::remote::plan::SystemMode::parse),
            }
            .checked()?;
            endpoint.check_request_fields()?;
            let mut value = shown(name, &endpoint);
            if row.is_some() {
                value["origins"] = json!({
                    "model": "registry",
                    "protocol": protocol_origin,
                    "base_url": url_origin,
                    "context_window": context_origin,
                    "max_output": if max_output.is_some() { "explicit" } else { "bounded_default" },
                    "key_env": if endpoint.key.is_some() { "vault" } else if key_env.is_some() { "explicit" } else { "none" },
                    "schema_mode": if schema_mode.is_some() { "explicit" } else { "auto" },
                    "output_field": if output_field.is_some() { "explicit" } else { "adapter" }
                });
            }
            if let (true, Some(passphrase)) = (*to_vault, &passphrase) {
                value["vault"] = json!(true);
                let mut sealed = sealed.take().unwrap_or_default();
                sealed.endpoints.insert(name.clone(), endpoint);
                vault::save(&paths.data_dir, passphrase, &sealed)?;
            } else {
                profiles.endpoints.insert(name.clone(), endpoint);
                profiles.save(&paths.data_dir)?;
            }
            drop(lock);
            let mut report = json!({"status": if exists { "replaced" } else { "added" }});
            if let (Some(report), Some(value)) = (report.as_object_mut(), value.as_object()) {
                report.extend(value.clone());
            }
            print_value(out, &report)
        }
    }
}

/// The stops the user asked for, counted from the moment [`Stops::listen`] is called: Ctrl-C,
/// SIGTERM and SIGHUP (its terminal closing); on Windows Ctrl-C, Ctrl-Break, the console's close,
/// the log-off and the shutdown. From then on these no longer end the process at once: one that
/// comes while the member joins is kept, and the member leaves first. A closing Windows console
/// gives the process about five seconds, enough to leave a room on this computer.
pub(crate) struct Stops {
    count: tokio::sync::watch::Receiver<u64>,
    /// Kept so that the count never closes, whichever signals could be listened to.
    _sender: std::sync::Arc<tokio::sync::watch::Sender<u64>>,
}

/// After the first stop, the stops that come within this long are the same one told twice (a
/// closing terminal sends SIGHUP from the shell and from the kernel): they do not cut the leave.
#[cfg(feature = "remote")]
const STOP_GRACE: std::time::Duration = std::time::Duration::from_secs(1);
/// The longest a leave may take before the member gives it up.
#[cfg(feature = "remote")]
const LEAVE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Whether this process started with `signal` ignored: `nohup` ignores SIGHUP, and a shell
/// ignores SIGINT for what it starts in the background. That choice is kept.
#[cfg(unix)]
fn ignored_at_start(signal: libc::c_int) -> bool {
    let mut current = std::mem::MaybeUninit::<libc::sigaction>::zeroed();
    // SAFETY: with no new action, sigaction only writes the current one into `current`, which is
    // large enough for it and zeroed beforehand.
    unsafe {
        libc::sigaction(signal, std::ptr::null(), current.as_mut_ptr()) == 0
            && current.assume_init().sa_sigaction == libc::SIG_IGN
    }
}

impl Stops {
    pub(crate) fn listen() -> Self {
        let (sender, count) = tokio::sync::watch::channel(0u64);
        let sender = std::sync::Arc::new(sender);
        macro_rules! watch {
            ($signal:expr) => {
                if let Ok(mut signal) = $signal {
                    let sender = sender.clone();
                    tokio::spawn(async move {
                        while signal.recv().await.is_some() {
                            sender.send_modify(|count| *count += 1);
                        }
                    });
                }
            };
        }
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            if !ignored_at_start(libc::SIGINT) {
                watch!(signal(SignalKind::interrupt()));
            }
            watch!(signal(SignalKind::terminate()));
            if !ignored_at_start(libc::SIGHUP) {
                watch!(signal(SignalKind::hangup()));
            }
        }
        #[cfg(windows)]
        {
            use tokio::signal::windows;
            watch!(windows::ctrl_c());
            watch!(windows::ctrl_break());
            watch!(windows::ctrl_close());
            watch!(windows::ctrl_logoff());
            watch!(windows::ctrl_shutdown());
        }
        Self {
            count,
            _sender: sender,
        }
    }

    /// How many stops came so far.
    fn seen(&self) -> u64 {
        *self.count.borrow()
    }

    /// Wait for a stop beyond the `seen` first ones; at once when one came already.
    pub(crate) async fn after(&mut self, seen: u64) {
        // The sender is kept: the count never closes.
        let _ = self.count.wait_for(|count| *count > seen).await;
    }
}

/// A line for whoever runs the command. A terminal that is gone does not stop the member: the
/// leave still goes out.
fn tell(message: std::fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr(), "mukade: {message}");
}

/// Run a remote member until it reaches a bound or the user stops it; it leaves the room then.
/// The key is read, and the window checked, before anything starts.
#[cfg(feature = "remote")]
async fn run_remote(paths: &lifecycle::Paths, remote: &Remote) -> Result<(), ChatError> {
    use crate::chat::remote::{self, member};
    let profiles = remote::Endpoints::load(&paths.data_dir)?;
    let endpoint = profiles.get(&remote.endpoint)?.clone();
    let key = endpoint.key(|name| std::env::var(name).ok())?;
    let model = remote::Model::new(&endpoint, key, member::CALL_TIMEOUT)
        .map_err(|error| failed("provider_failure", error.to_string()))?;
    let settings = member::Settings {
        room_id: String::new(),
        room: remote.room.clone(),
        endpoint: remote.endpoint.clone(),
        name: remote.name.clone(),
        role: remote.role.clone(),
        max_replies: remote.max_replies,
        max_tokens: remote.max_tokens.unwrap_or(endpoint.max_output),
        listen: std::time::Duration::from_secs(remote.listen),
    };
    member::check_window(&endpoint, &settings, &endpoint.model)?;
    let mut stops = Stops::listen();
    // Until the member joins, a stop ends the command: nothing is in the room yet.
    let client = tokio::select! {
        client = async {
            lifecycle::start(paths, None).await?;
            ChatClient::connect(&lifecycle::client_config(paths)?).await
        } => client?,
        () = stops.after(0) => {
            tell(format_args!("stopped before joining the room"));
            return Ok(());
        }
    };
    let result = serve_remote(&client, &endpoint, model, settings, &mut stops).await;
    client.close().await;
    result
}

#[cfg(feature = "remote")]
async fn serve_remote(
    client: &ChatClient,
    endpoint: &crate::chat::remote::Endpoint,
    model: crate::chat::remote::Model,
    mut settings: crate::chat::remote::Settings,
    stops: &mut Stops,
) -> Result<(), ChatError> {
    use crate::chat::remote::{Member, Outcome};
    settings.room_id = tokio::select! {
        room = room_id_of(client, &settings.room) => room?,
        () = stops.after(0) => {
            tell(format_args!("stopped before joining the room"));
            return Ok(());
        }
    };
    let room = settings.room.clone();
    // A join is never cut short: a stop that comes meanwhile is counted, and the member leaves.
    let mut member = Member::join(client, endpoint, model, settings).await?;
    let stdout = &mut crate::output::Stdout;
    // From here the member is in the room: whatever happens, it leaves, and the report ends with
    // a line that counts what was spent.
    let outcome = match print_value(stdout, &member.joined_line()) {
        Ok(()) => {
            tell(format_args!(
                "{} ({}, remote) is in room {room}: what is addressed to it goes to {}; Ctrl-C makes it leave",
                member.name(),
                endpoint.model,
                endpoint.base_url
            ));
            tokio::select! {
                outcome = member.serve(stdout) => outcome,
                () = stops.after(0) => Ok(Outcome::Stopped),
            }
        }
        Err(error) => Err(error),
    };
    // A stop that comes later than STOP_GRACE does not wait for the leave; nor does a room that
    // does not answer it.
    let left = {
        let leave = async {
            tokio::time::timeout(LEAVE_TIMEOUT, member.leave())
                .await
                .unwrap_or_else(|_| Err(failed("timeout", "the room did not answer in time")))
        };
        let again = async {
            tokio::time::sleep(STOP_GRACE).await;
            let seen = stops.seen();
            stops.after(seen).await;
        };
        tokio::select! {
            left = leave => left,
            () = again => Err(failed("interrupted", "stopped again before it left")),
        }
    };
    if let Err(error) = &left {
        tell(format_args!(
            "{} could not leave room {room} ({}): it stays listed until the host retires it or the room is closed",
            member.name(),
            error.code
        ));
    }
    let mut last = match &outcome {
        Ok(outcome) => member.done_line(outcome),
        Err(error) => member.failed_line(error),
    };
    last["left"] = json!(left.is_ok());
    let printed = print_value(stdout, &last);
    match outcome? {
        Outcome::ProviderFailure(why) => Err(failed("provider_failure", why)),
        _ => printed,
    }
}

/// Trust the launch hooks of `harness`, as this mukade executable writes them. Nothing else of
/// the harness's trust is read or changed, and no service is needed.
fn run_trust(harness: crate::HarnessId, dry_run: bool) -> Result<Value, ChatError> {
    use crate::chat::adapter;
    let adapter_of = crate::harnesses::get(harness);
    let kit = adapter::Kit {
        exe: std::env::current_exe().map_err(|_| {
            failed(
                "transport_failure",
                "this program's own path cannot be found",
            )
        })?,
        folder: PathBuf::new(),
        project: PathBuf::new(),
        // Only the hooks matter here; the MCP entry is not part of what is trusted.
        server: crate::chat::connect::Server {
            endpoint: String::new(),
            token: String::new(),
            service_id: String::new(),
        },
        stop_timeout: adapter::STOP_HOOK_TIMEOUT,
        args: Vec::new(),
    };
    match adapter_of.chat_trust(&kit, dry_run)? {
        Some(report) => Ok(report),
        None if adapter_of
            .chat_hook_output(
                adapter::Event::Stop,
                &adapter::Delivery::Continue(String::new()),
            )
            .is_some() =>
        {
            Ok(json!({"status": "not_needed", "harness": harness.as_str()}))
        }
        None => Err(failed(
            "unsupported",
            format!("{harness} has no chat adapter yet"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, StartTurn, launch_args, no_adapter_message, parse};
    use crate::HarnessId;

    #[test]
    fn both_automatic_modes_seed_one_turn_for_every_launchable_harness() {
        for (harness, prefix) in [
            ("codex", &[][..]),
            ("claude_code", &[]),
            ("pi", &[]),
            ("opencode", &["--prompt"]),
            ("hermes", &["chat", "-q"]),
            ("deepseek_harness", &["--profile", "headless"]),
            ("antigravity", &["-p"]),
        ] {
            for (flag, mode) in [
                ("--start-now", StartTurn::Now),
                ("--wait-for-mention", StartTurn::OnMention),
            ] {
                let Command::Launch(mut launch) =
                    parse(&["launch", harness, "--room", "r", flag].map(String::from)).unwrap()
                else {
                    panic!("expected a launch")
                };
                assert_eq!(launch.start, mode);
                let args = launch_args(&launch);
                let (prompt, flags) = args.split_last().unwrap();
                assert_eq!(flags, prefix);
                assert!(prompt.contains("chat_send"));
                launch.harness_args = vec!["custom".into()];
                assert_eq!(launch_args(&launch), ["custom"]);
            }
        }
    }

    /// A harness without a launch adapter is pointed at what works for it: `chat connect` where
    /// mukade writes its MCP configuration, the operations by hand where it writes none.
    #[test]
    fn a_harness_without_an_adapter_is_pointed_at_what_works() {
        let connect = no_adapter_message(HarnessId::AntigravityIde, true);
        assert!(
            connect.contains("mukade chat connect antigravity_ide"),
            "{connect}"
        );
        let by_hand = no_adapter_message(HarnessId::AntigravityIde, false);
        assert!(!by_hand.contains("chat connect"), "{by_hand}");
        assert!(
            by_hand.contains("mukade chat join, send and wait"),
            "{by_hand}"
        );
    }
}
