//! A remote member's life in a room: it joins, waits for what is addressed to it, answers the
//! senders through its model, acknowledges, and leaves (ADR-0007).
//!
//! It is the member's one room consumer. Every batch is read whole and acknowledged once kept; the
//! provider is called only when a batch holds a message or a signal addressed to the member by
//! another member (INV-004). Spending has a bound (`max_replies`, `max_tokens`) and so do failures:
//! a call is tried at most [`ATTEMPTS`] times, a refusal ends the member, and so do
//! [`FAILED_BATCHES`] batches in a row that could not be answered. A refusal that may mean the
//! context was too long is first asked again, at most [`SHRINKS`] times, with half of it.

use super::context::{self, Said};
use super::profile::Endpoint;
use super::provider::{Model, ProviderError, Reply};
use crate::bus::ChatError;
use crate::chat::client::ChatClient;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::Write;
use std::time::{Duration, Instant};

/// The answers a member gives when `--max-replies` is not set.
pub const DEFAULT_MAX_REPLIES: u32 = 10;
/// How long a member waits for something addressed to it when `--listen` is not set.
pub const DEFAULT_LISTEN: Duration = Duration::from_secs(3600);
/// The longest one provider call may take.
pub const CALL_TIMEOUT: Duration = Duration::from_secs(300);
/// Calls made for one batch, the first included.
pub const ATTEMPTS: u32 = 3;
/// Batches in a row that could not be answered before the member gives up.
pub const FAILED_BATCHES: u32 = 3;
/// The waits before the second and the third call when the provider named none.
const BACKOFF: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(4)];
/// One `wait` call lasts at most this long; listening longer is several calls.
const WAIT_SLICE: u64 = 30;
/// The most characters one batch may hold (the service's own ceiling).
const BUDGET_CHARS: u64 = 1_048_576;
/// Once this many addressed events have accumulated, answer at the end of the current page.
const ADDRESSED_PER_REPLY: usize = 256;
/// The longest room message, in bytes (the service's own limit).
const MESSAGE_LIMIT: usize = 65_536;
/// What ends an answer cut to fit one room message.
const CUT_ANSWER: &str = "\n\n[mukade cut this answer: it was longer than a room message]";
/// What ends an answer the provider stopped at the output limit.
const AT_LIMIT: &str = "\n\n[the model stopped at its output limit: this answer may be incomplete]";
/// History kept in memory, in characters per token of the window: the context never uses more.
const KEPT_PER_TOKEN: usize = 4;
/// The fewest tokens the conversation must have left in the window.
pub const MIN_HISTORY: u64 = 256;
/// How many times one batch is asked again with half the conversation after a refusal that may
/// mean it was too long.
pub const SHRINKS: u32 = 2;
/// A call whose prompt the provider counted at less than a part in this of what it counted
/// before for as much estimated text has lost some of its context.
const CUT_FALL: u128 = 2;
/// Before any call to compare with, a cut shows as a count under a part in this of the estimate,
/// which can be six times what a tokenizer counts (the scripts of India with Gemma).
const FIRST_CUT: u64 = 8;

/// What the command line decided for this member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub room_id: String,
    /// The room's name, for the system text and the report.
    pub room: String,
    /// The endpoint profile's name: the member's default name.
    pub endpoint: String,
    /// A name asked for explicitly: no other is tried.
    pub name: Option<String>,
    /// `peer` or `lead`.
    pub role: String,
    pub max_replies: u32,
    /// The output limit of one answer, at most half the profile's window.
    pub max_tokens: u32,
    /// How long the member waits with nothing addressed to it before it leaves.
    pub listen: Duration,
}

/// Why the member stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It gave `max_replies` answers.
    MaxReplies,
    /// Nothing was addressed to it for `listen`.
    Idle,
    /// The room was closed.
    RoomClosed,
    /// The provider refused it, or too many batches in a row failed: the reason, for the user.
    ProviderFailure(String),
    /// The user stopped it.
    Stopped,
    /// The host retired it, or it is no longer in the room.
    Retired,
    /// The host gave it a role that cannot send (worker, observer).
    RoleChanged,
}

impl Outcome {
    pub fn reason(&self) -> &'static str {
        match self {
            Outcome::MaxReplies => "max_replies",
            Outcome::Idle => "listen",
            Outcome::RoomClosed => "room_closed",
            Outcome::ProviderFailure(_) => "provider_failure",
            Outcome::Stopped => "stopped",
            Outcome::Retired => "retired",
            Outcome::RoleChanged => "role_changed",
        }
    }

    /// The end a refusal of the room means, when it means one: the room closed or deleted, the
    /// member retired, a role that cannot send.
    pub fn of_refusal(error: &ChatError) -> Option<Self> {
        match error.code.as_str() {
            "room_closed" | "resource_deleted" | "room_not_found" => Some(Outcome::RoomClosed),
            "stale_member" | "member_not_found" => Some(Outcome::Retired),
            "role_refused" => Some(Outcome::RoleChanged),
            _ => None,
        }
    }
}

/// A room call's result, or the end its refusal means.
fn ended<T>(result: Result<T, ChatError>) -> Result<Result<T, Outcome>, ChatError> {
    match result {
        Ok(value) => Ok(Ok(value)),
        Err(error) => match Outcome::of_refusal(&error) {
            Some(outcome) => Ok(Err(outcome)),
            None => Err(error),
        },
    }
}

/// A member in a room, as long as it is there.
pub struct Member<'c> {
    client: &'c ChatClient,
    model: Model,
    settings: Settings,
    window: u32,
    member_id: String,
    member_handle: String,
    name: String,
    role: String,
    history: Vec<Said>,
    /// The events this member posted (answers and notices): its answers are already in
    /// `history`, after what they answered, and its notices are not part of the conversation.
    posted: HashSet<u64>,
    replies: u32,
    failed_in_row: u32,
    left: bool,
    /// The most estimated tokens the conversation may take, once the provider refused a longer one.
    limit: Option<u64>,
    /// The prompt tokens the provider counted, and the estimate, of the call where it counted the
    /// most for each estimated token: what a later count is compared with to see a cut.
    counted: Option<(u64, u64)>,
}

fn request_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// The names a member tries, in order: the one asked for, or the profile's name and then the same
/// with `-2` … `-9`, each within the 32 characters of a member name.
pub fn names(settings: &Settings) -> Vec<String> {
    if let Some(name) = &settings.name {
        return vec![name.clone()];
    }
    let base = settings.endpoint.as_str();
    let mut names = vec![base.to_string()];
    let stem = &base[..base.len().min(30)];
    names.extend((2..=9).map(|n| format!("{stem}-{n}")));
    names
}

/// The answer as one room message: control characters dropped, cut to the message limit.
pub fn room_text(answer: &str) -> String {
    let clean: String = answer
        .trim()
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect();
    if clean.len() <= MESSAGE_LIMIT {
        return clean;
    }
    let mut end = MESSAGE_LIMIT - CUT_ANSWER.len();
    while !clean.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{CUT_ANSWER}", &clean[..end])
}

/// Whether the profile's window leaves the conversation room once the answer, the margin and the
/// system text are set aside.
pub fn check_window(
    endpoint: &Endpoint,
    settings: &Settings,
    model: &str,
) -> Result<(), ChatError> {
    if settings.max_tokens == 0 || settings.max_tokens > endpoint.context_window / 2 {
        return Err(ChatError::new(
            "invalid_arguments",
            format!(
                "--max-tokens is from 1 to half the endpoint's context window ({})",
                endpoint.context_window / 2
            ),
        ));
    }
    // The longest name the member may get and the longer role's rules: the real system text is
    // never larger than the one checked.
    let name = names(settings)
        .into_iter()
        .max_by_key(String::len)
        .unwrap_or_default();
    let left = ["peer", "lead"]
        .into_iter()
        .map(|role| {
            let system = context::system_text(&name, &settings.room, role, model);
            context::history_budget(&system, endpoint.context_window, settings.max_tokens)
        })
        .min()
        .unwrap_or(0);
    if left < MIN_HISTORY {
        return Err(ChatError::new(
            "invalid_arguments",
            format!(
                "a context window of {} tokens leaves {left} for the conversation once {} are kept for the answer; lower --max-tokens or declare the model's real window",
                endpoint.context_window, settings.max_tokens
            ),
        ));
    }
    Ok(())
}

/// What a context holds, for the report.
fn covered(context: &context::Context) -> Value {
    json!({"first_event": context.first_event.map(|n| n.to_string()),
           "last_event": context.last_event.map(|n| n.to_string()),
           "events": context.events,
           "estimated_tokens": context.estimated_tokens})
}

fn write_line(out: &mut impl Write, value: &Value) {
    // The report is for whoever runs the member: a closed output does not stop the member.
    let _ = writeln!(out, "{value}").and_then(|_| out.flush());
}

/// What a batch addressed to the member asks of it.
#[derive(Default)]
struct Addressed {
    /// The addressed event that woke this member.
    trigger: Option<u64>,
    /// The events it answers.
    events: Vec<String>,
    /// Who wrote them, in order, once each.
    senders: Vec<String>,
}

impl<'c> Member<'c> {
    /// Join the room as harness `remote` (never as the host, never with a session), with the
    /// first name the room has not used.
    pub async fn join(
        client: &'c ChatClient,
        endpoint: &Endpoint,
        model: Model,
        settings: Settings,
    ) -> Result<Self, ChatError> {
        check_window(endpoint, &settings, model.name())?;
        let mut last = None;
        for name in names(&settings) {
            let joined = client
                .call(
                    "join",
                    json!({"request_id": request_id(), "room_id": settings.room_id,
                           "harness": super::HARNESS, "role": settings.role, "name": name}),
                )
                .await;
            match joined {
                Ok(joined) => {
                    let text = |key: &str| joined[key].as_str().unwrap_or_default().to_string();
                    return Ok(Self {
                        client,
                        model,
                        window: endpoint.context_window,
                        member_id: text("member_id"),
                        member_handle: text("member_handle"),
                        name: text("name"),
                        role: settings.role.clone(),
                        settings,
                        history: Vec::new(),
                        posted: HashSet::new(),
                        replies: 0,
                        failed_in_row: 0,
                        left: false,
                        limit: None,
                        counted: None,
                    });
                }
                Err(error) if error.code == "member_name_taken" => last = Some(error),
                Err(error) => return Err(error),
            }
        }
        // A room never gives a name twice, so each run takes the next one.
        Err(match (&settings.name, last) {
            (None, Some(_)) => ChatError::new(
                "member_name_taken",
                format!(
                    "this room already used the names {0} and {0}-2 … {0}-9; choose another with --name",
                    settings.endpoint
                ),
            ),
            (_, last) => {
                last.unwrap_or_else(|| ChatError::new("member_name_taken", "no name was free"))
            }
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn member_id(&self) -> &str {
        &self.member_id
    }

    pub fn replies(&self) -> u32 {
        self.replies
    }

    /// The line that says the member is in the room.
    pub fn joined_line(&self) -> Value {
        json!({"status": "joined", "room": self.settings.room, "room_id": self.settings.room_id,
               "member": self.name, "member_id": self.member_id, "harness": super::HARNESS,
               "role": self.role, "endpoint": self.settings.endpoint, "model": self.model.name(),
               "max_replies": self.settings.max_replies, "max_tokens": self.settings.max_tokens,
               "listen_seconds": self.settings.listen.as_secs()})
    }

    /// Answer what is addressed to the member until a bound is reached, reporting each answer on
    /// `out`. The room closed, the member retired or given a role that cannot send are ends; any
    /// other failure of the room is returned as an error.
    pub async fn serve(&mut self, out: &mut impl Write) -> Result<Outcome, ChatError> {
        let mut deadline = Instant::now() + self.settings.listen;
        loop {
            if self.replies >= self.settings.max_replies {
                return Ok(Outcome::MaxReplies);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(Outcome::Idle);
            }
            let slice = (left.as_secs() + u64::from(left.subsec_nanos() > 0)).min(WAIT_SLICE);
            let staged = self
                .client
                .call(
                    "wait",
                    json!({"room_id": self.settings.room_id, "member_handle": self.member_handle,
                           "addressed_only": true, "timeout_seconds": slice,
                           "budget_chars": BUDGET_CHARS}),
                )
                .await;
            let staged = match ended(staged)? {
                Ok(staged) => staged,
                Err(outcome) => return Ok(outcome),
            };
            if !staged["batch_id"].is_string() {
                if staged["status"].as_str() == Some("room_closed") {
                    return Ok(Outcome::RoomClosed);
                }
                continue;
            }
            let addressed = match ended(self.take_turn(staged).await)? {
                Ok(Some(addressed)) => addressed,
                Ok(None) => continue,
                Err(outcome) => return Ok(outcome),
            };
            if let Some(outcome) = self.answer(addressed, out).await? {
                return Ok(outcome);
            }
            deadline = Instant::now() + self.settings.listen;
        }
    }

    /// Keep a bounded history through the first page's snapshot; newer events are for another turn.
    async fn take_turn(&mut self, mut staged: Value) -> Result<Option<Addressed>, ChatError> {
        let through = staged["high_water"]
            .as_str()
            .ok_or_else(|| {
                ChatError::new(
                    "invalid_response",
                    "the chat service did not give a room snapshot",
                )
            })?
            .to_string();
        let mut addressed = Addressed {
            trigger: staged["trigger_event_id"]
                .as_str()
                .and_then(|id| id.parse().ok()),
            ..Addressed::default()
        };
        while let Some(batch) = staged["batch_id"].as_str() {
            if let Some(items) = staged["items"].as_array() {
                self.keep(items, &mut addressed);
            }
            self.client
                .call(
                    "ack",
                    json!({"room_id": self.settings.room_id, "member_handle": self.member_handle,
                           "batch_id": batch}),
                )
                .await?;
            if staged["remaining"].as_i64().unwrap_or(0) <= 0
                || addressed.events.len() >= ADDRESSED_PER_REPLY
            {
                break;
            }
            staged = self
                .client
                .call(
                    "read",
                    json!({"room_id": self.settings.room_id, "member_handle": self.member_handle,
                           "budget_chars": BUDGET_CHARS, "through_event_id": through}),
                )
                .await?;
        }
        Ok((!addressed.events.is_empty()).then_some(addressed))
    }

    /// Keep what a page adds to the conversation and the reply's addresses.
    fn keep(&mut self, items: &[Value], addressed: &mut Addressed) {
        for item in items {
            if item["kind"] == "role"
                && item["payload"]["member_id"] == self.member_id.as_str()
                && let Some(role) = item["payload"]["role"].as_str()
            {
                self.role = role.to_string();
            }
            let Some(said) = Said::from_event(item, &self.member_id) else {
                continue;
            };
            if said.mine && self.posted.remove(&said.event_id) {
                continue;
            }
            if said.to_me {
                addressed.events.push(said.event_id.to_string());
                if let Some(sender) = item["actor"]["name"].as_str()
                    && !addressed.senders.iter().any(|s| s == sender)
                {
                    addressed.senders.push(sender.to_string());
                }
            }
            self.history.push(said);
        }
        // Keep the question and a recent suffix. Include the message crossing the limit: it can
        // still add its ending to the prompt, and the room bounds each individual message.
        let mut left = (self.window as usize).saturating_mul(KEPT_PER_TOKEN);
        let question = self.history.iter().rposition(|said| said.to_me);
        let pinned = |index: usize, said: &Said| {
            Some(index) == question || Some(said.event_id) == addressed.trigger
        };
        let mut first = self.history.len();
        while first > 0 && left > 0 {
            first -= 1;
            if !pinned(first, &self.history[first]) {
                left = left.saturating_sub(self.history[first].text.chars().count());
            }
        }
        let mut index = 0;
        self.history.retain(|said| {
            let keep = index >= first || pinned(index, said);
            index += 1;
            keep
        });
    }

    /// The model's answer, after at most [`ATTEMPTS`] calls.
    async fn ask(&self, context: &context::Context) -> (Result<Reply, ProviderError>, u32) {
        let mut attempt = 0;
        loop {
            attempt += 1;
            match self.model.ask(context, self.settings.max_tokens).await {
                Err(error) if error.retryable() && attempt < ATTEMPTS => {
                    let wait = error
                        .retry_after()
                        .unwrap_or(BACKOFF[(attempt - 1) as usize]);
                    tokio::time::sleep(wait).await;
                }
                done => return (done, attempt),
            }
        }
    }

    /// Answer one batch: the reply, or a notice to the senders. `Some` when the member must stop.
    async fn answer(
        &mut self,
        addressed: Addressed,
        out: &mut impl Write,
    ) -> Result<Option<Outcome>, ChatError> {
        // A role that cannot send is no reason to spend: the host may have changed it meanwhile.
        if !matches!(self.role.as_str(), "peer" | "lead") {
            return Ok(Some(Outcome::RoleChanged));
        }
        let system = context::system_text(
            &self.name,
            &self.settings.room,
            &self.role,
            self.model.name(),
        );
        let (mut context, mut included) = self.context(&system, addressed.trigger);
        if context.turns.is_empty() {
            // Nothing to ask: the window holds no message. Never a call without a question.
            write_line(
                out,
                &json!({"status": "skipped", "answered": [], "out_of_context": addressed.events,
                        "context": covered(&context), "reason": "empty_context"}),
            );
            return Ok(None);
        }
        let (mut result, mut attempts) = self.ask(&context).await;
        // A refusal that may mean the context is longer than the model takes (a window declared
        // larger than the server's, or text the estimate undercounts): the same batch is asked
        // again with half of what was sent, and the member keeps that limit.
        let mut refused = None;
        for _ in 0..SHRINKS {
            let Err(error) = &result else { break };
            let sent = context
                .estimated_tokens
                .saturating_sub(context::system_tokens(&context.system));
            if !error.may_be_too_long() || sent / 2 < MIN_HISTORY {
                break;
            }
            self.limit = Some(sent / 2);
            let (smaller, smaller_ids) = self.context(&system, addressed.trigger);
            if smaller.turns.is_empty() {
                break;
            }
            refused.get_or_insert((context.estimated_tokens, error.status().unwrap_or(0)));
            context = smaller;
            included = smaller_ids;
            let (again, more) = self.ask(&context).await;
            result = again;
            attempts += more;
        }
        let (answered, omitted): (Vec<_>, Vec<_>) = addressed
            .events
            .iter()
            .partition(|id| id.parse::<u64>().is_ok_and(|id| included.contains(&id)));
        let mut line =
            json!({"answered": answered, "context": covered(&context), "attempts": attempts});
        if !omitted.is_empty() {
            line["out_of_context"] = json!(omitted);
        }
        let reply = match result {
            Ok(reply) => reply,
            Err(error) => {
                self.failed_in_row += 1;
                line["status"] = json!("failed");
                line["reason"] = json!(error.kind());
                line["error"] = json!(error.to_string());
                if let Some(usage) = error.usage() {
                    // The provider answered, and billed it: it counts against --max-replies.
                    self.replies += 1;
                    line["usage"] = json!(usage);
                    line["replies"] = json!(self.replies);
                }
                write_line(out, &line);
                let notice = format!("{} could not answer: {error}", self.name);
                if let Err(outcome) = ended(self.notice(&addressed.senders, &notice).await)? {
                    return Ok(Some(outcome));
                }
                if error.refusal() {
                    return Ok(Some(Outcome::ProviderFailure(error.to_string())));
                }
                if self.failed_in_row >= FAILED_BATCHES {
                    return Ok(Some(Outcome::ProviderFailure(format!(
                        "{FAILED_BATCHES} batches in a row could not be answered; the last: {error}"
                    ))));
                }
                return Ok(self.at_most());
            }
        };
        self.failed_in_row = 0;
        self.replies += 1;
        // An answer cut by the output limit says so to the room, not only to the report.
        let text = if reply.truncated {
            room_text(&format!("{}{AT_LIMIT}", reply.text.trim_end()))
        } else {
            room_text(&reply.text)
        };
        line["status"] = json!("replied");
        line["to"] = json!(addressed.senders);
        line["usage"] = json!(reply.usage);
        line["truncated"] = json!(reply.truncated);
        line["replies"] = json!(self.replies);
        if let Some(model) = reply
            .provider_model
            .as_deref()
            .map(context::masked)
            .filter(|model| !self.model.contains_key(model))
        {
            line["provider_model"] = json!(model);
        }
        // Every answer counts towards what a later one is compared with, even one sent smaller.
        let cut = self.cut_warning(&reply, context.estimated_tokens);
        if let (Some((estimated, status)), Some(limit)) = (refused, self.limit) {
            line["context_limit"] = json!(limit);
            line["warning"] = json!(format!(
                "the provider refused a context of about {estimated} estimated tokens (HTTP {status}) and took one of {}: the member now sends at most {limit} of conversation; declare the model's real window (chat endpoints add --replace --context-window)",
                context.estimated_tokens
            ));
        } else if let Some(warning) = cut {
            line["warning"] = json!(warning);
        }
        let sent = if reply.withheld || self.model.contains_key(&text) {
            Err(ChatError::new(
                "secret_refused",
                "the answer contained the configured provider key",
            ))
        } else {
            self.send(&text, &addressed.senders).await
        };
        match sent {
            Ok(sent) => {
                line["event_id"] = sent["event_id"].clone();
                if let Some(id) = sent["event_id"].as_str().and_then(|id| id.parse().ok()) {
                    // The answer follows what it answered, wherever the room put it.
                    self.posted.insert(id);
                    self.history.push(Said {
                        event_id: id,
                        mine: true,
                        to_me: false,
                        text: context::masked(&text),
                    });
                }
                write_line(out, &line);
            }
            Err(error) if error.code == "secret_refused" => {
                // The model wrote something that looks like a credential: it is not posted. The
                // line, with what the call spent, comes first: the notice may fail.
                line["status"] = json!("withheld");
                line["error"] = json!(error.message);
                write_line(out, &line);
                let notice = format!(
                    "{}'s answer was not posted: {}; it looked like a credential",
                    self.name, error.message
                );
                if let Err(outcome) = ended(self.notice(&addressed.senders, &notice).await)? {
                    return Ok(Some(outcome));
                }
            }
            Err(error) => {
                // What was spent is reported even when the answer could not be posted.
                line["status"] = json!("unsent");
                line["error"] = json!(error.code);
                write_line(out, &line);
                return match Outcome::of_refusal(&error) {
                    Some(outcome) => Ok(Some(outcome)),
                    None => Err(error),
                };
            }
        }
        Ok(self.at_most())
    }

    /// The context for the next call, within the window and the limit a refusal set.
    fn context(&self, system: &str, trigger: Option<u64>) -> (context::Context, Vec<u64>) {
        let budget = context::history_budget(system, self.window, self.settings.max_tokens)
            .min(self.limit.unwrap_or(u64::MAX));
        context::build_for_turn(system.to_string(), &self.history, budget, trigger)
    }

    /// The end once `--max-replies` answers are spent.
    fn at_most(&self) -> Option<Outcome> {
        (self.replies >= self.settings.max_replies).then_some(Outcome::MaxReplies)
    }

    /// A warning when the provider counted far fewer prompt tokens than the context holds: a
    /// server that cuts the context silently (Ollama does) answers without part of it. The count
    /// is compared with what the provider counted before for as much estimated text, which is
    /// what its tokenizer gives the room's text; before any, with the estimate itself.
    fn cut_warning(&mut self, reply: &Reply, estimated: u64) -> Option<String> {
        let prompt = reply.usage.prompt_tokens.filter(|n| *n > 0)?;
        let estimated = estimated.max(1);
        let cut = match self.counted {
            Some((before, for_estimated)) => {
                u128::from(prompt) * u128::from(for_estimated) * CUT_FALL
                    < u128::from(before) * u128::from(estimated)
            }
            None => prompt.saturating_mul(FIRST_CUT) < estimated,
        };
        if cut {
            return Some(format!(
                "the provider counted {prompt} prompt tokens for about {estimated} estimated: it may have cut the context; check the server's context length"
            ));
        }
        let more = self.counted.is_none_or(|(before, for_estimated)| {
            u128::from(prompt) * u128::from(for_estimated)
                > u128::from(before) * u128::from(estimated)
        });
        if more {
            self.counted = Some((prompt, estimated));
        }
        None
    }

    /// Post `text` to the senders; to the room alone when one of them has left.
    async fn send(&self, text: &str, to: &[String]) -> Result<Value, ChatError> {
        let args = |recipients: &[String]| {
            json!({"request_id": request_id(), "room_id": self.settings.room_id,
                   "member_handle": self.member_handle, "text": text,
                   "recipients": recipients})
        };
        match self.client.call("send", args(to)).await {
            Err(error) if error.code == "recipient_not_found" => {
                self.client.call("send", args(&[])).await
            }
            other => other,
        }
    }

    /// A short notice to the senders; it is not an answer, does not count as one, and is not part
    /// of the conversation the model reads.
    async fn notice(&mut self, to: &[String], text: &str) -> Result<(), ChatError> {
        let sent = self.send(&context::masked(text), to).await?;
        if let Some(id) = sent["event_id"].as_str().and_then(|id| id.parse().ok()) {
            self.posted.insert(id);
        }
        Ok(())
    }

    /// Leave the room, once. A room that is closed or a member already retired is out already: not
    /// a failure. Any other refusal is returned: the member may still be listed in the room.
    pub async fn leave(&mut self) -> Result<(), ChatError> {
        if std::mem::replace(&mut self.left, true) {
            return Ok(());
        }
        let left = self
            .client
            .call(
                "leave",
                json!({"request_id": request_id(), "room_id": self.settings.room_id,
                       "member_handle": self.member_handle}),
            )
            .await;
        match left {
            Err(error) if Outcome::of_refusal(&error).is_none() => Err(error),
            _ => Ok(()),
        }
    }

    /// The final line of the report when the room failed: what was spent is still counted.
    pub fn failed_line(&self, error: &ChatError) -> Value {
        json!({"status": "done", "reason": "error", "replies": self.replies, "member": self.name,
               "error": error.code})
    }

    /// The final line of the report.
    pub fn done_line(&self, outcome: &Outcome) -> Value {
        let mut line = json!({"status": "done", "reason": outcome.reason(),
                              "replies": self.replies, "member": self.name});
        if let Outcome::ProviderFailure(why) = outcome {
            line["error"] = json!(why);
        }
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(endpoint: &str, name: Option<&str>) -> Settings {
        Settings {
            room_id: "r".into(),
            room: "design".into(),
            endpoint: endpoint.into(),
            name: name.map(str::to_string),
            role: "peer".into(),
            max_replies: DEFAULT_MAX_REPLIES,
            max_tokens: 1024,
            listen: DEFAULT_LISTEN,
        }
    }

    #[test]
    fn a_member_tries_the_profiles_name_then_numbered_ones() {
        let tried = names(&settings("gpt", None));
        assert_eq!(tried.len(), 9);
        assert_eq!(tried[0], "gpt");
        assert_eq!(tried[1], "gpt-2");
        assert_eq!(tried[8], "gpt-9");
        assert_eq!(names(&settings("gpt", Some("critic"))), ["critic"]);
        let long = "a".repeat(32);
        for name in names(&settings(&long, None)) {
            assert!(
                name.len() <= 32 && super::super::profile::valid_name(&name),
                "{name}"
            );
        }
    }

    #[test]
    fn the_window_must_leave_room_for_the_conversation() {
        let endpoint = Endpoint {
            protocol: super::super::Protocol::OpenaiChat,
            base_url: "http://127.0.0.1:1/v1/".into(),
            model: "m".into(),
            key_env: None,
            key: None,
            context_window: 1_024,
            max_output: 512,
            output_field: None,
            registry: None,
            schema_mode: None,
            extra_body: None,
            system_mode: None,
        };
        let mut s = settings("gpt", None);
        s.max_tokens = 512;
        assert_eq!(
            check_window(&endpoint, &s, "m").unwrap_err().code,
            "invalid_arguments"
        );
        s.max_tokens = 64;
        check_window(&endpoint, &s, "m").unwrap();
        s.max_tokens = 513;
        assert!(check_window(&endpoint, &s, "m").is_err());
    }

    #[test]
    fn an_answer_fits_one_room_message() {
        assert_eq!(room_text("  hello\u{7}\n"), "hello");
        let long = "é".repeat(40_000);
        let text = room_text(&long);
        assert!(text.len() <= MESSAGE_LIMIT, "{}", text.len());
        assert!(text.ends_with(CUT_ANSWER));
    }
}
