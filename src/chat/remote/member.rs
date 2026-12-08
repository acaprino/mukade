//! A remote member's life in a room: it joins, waits for what is addressed to it, answers the
//! senders through its model, acknowledges, and leaves (ADR-0007).
//!
//! It is the member's one room consumer. Every batch is read whole and acknowledged once kept; the
//! provider is called only when a batch holds a message or a signal addressed to the member by
//! another member (INV-004). Spending has a bound (`max_replies`, `max_tokens`) and so do failures:
//! a call is tried at most [`ATTEMPTS`] times, a refusal ends the member, and so do
//! [`FAILED_BATCHES`] batches in a row that could not be answered.

use super::context::{self, Said};
use super::profile::Endpoint;
use super::provider::{Model, ProviderError, Reply};
use crate::bus::ChatError;
use crate::chat::client::ChatClient;
use serde_json::{Value, json};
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
/// The longest room message, in bytes (the service's own limit).
const MESSAGE_LIMIT: usize = 65_536;
/// What ends an answer cut to fit one room message.
const CUT_ANSWER: &str = "\n\n[mukade cut this answer: it was longer than a room message]";
/// History kept in memory, in characters per token of the window: the context never uses more.
const KEPT_PER_TOKEN: usize = 4;
/// The fewest tokens the conversation must have left in the window.
pub const MIN_HISTORY: u64 = 256;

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
}

impl Outcome {
    pub fn reason(&self) -> &'static str {
        match self {
            Outcome::MaxReplies => "max_replies",
            Outcome::Idle => "listen",
            Outcome::RoomClosed => "room_closed",
            Outcome::ProviderFailure(_) => "provider_failure",
            Outcome::Stopped => "stopped",
        }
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
    replies: u32,
    failed_in_row: u32,
    left: bool,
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
    let system = context::system_text(&settings.endpoint, &settings.room, &settings.role, model);
    let left = context::history_budget(&system, endpoint.context_window, settings.max_tokens);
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

fn write_line(out: &mut impl Write, value: &Value) {
    // The report is for whoever runs the member: a closed output does not stop the member.
    let _ = writeln!(out, "{value}").and_then(|_| out.flush());
}

/// What a batch addressed to the member asks of it.
struct Addressed {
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
                        replies: 0,
                        failed_in_row: 0,
                        left: false,
                    });
                }
                Err(error) if error.code == "member_name_taken" => last = Some(error),
                Err(error) => return Err(error),
            }
        }
        Err(last.unwrap_or_else(|| ChatError::new("member_name_taken", "no name was free")))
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
    /// `out`. A failure of the room itself is returned as an error.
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
                .await?;
            if !staged["batch_id"].is_string() {
                if staged["status"].as_str() == Some("room_closed") {
                    return Ok(Outcome::RoomClosed);
                }
                continue;
            }
            let items = self.take_whole(staged).await?;
            let Some(addressed) = self.keep(&items) else {
                continue;
            };
            if let Some(outcome) = self.answer(addressed, out).await? {
                return Ok(outcome);
            }
            deadline = Instant::now() + self.settings.listen;
        }
    }

    /// Every event up to the end of the room, batch after batch, each acknowledged once read.
    async fn take_whole(&self, mut staged: Value) -> Result<Vec<Value>, ChatError> {
        let mut items = Vec::new();
        loop {
            items.extend(staged["items"].as_array().cloned().unwrap_or_default());
            let Some(batch) = staged["batch_id"].as_str() else {
                return Ok(items);
            };
            self.client
                .call(
                    "ack",
                    json!({"room_id": self.settings.room_id, "member_handle": self.member_handle,
                           "batch_id": batch}),
                )
                .await?;
            if staged["remaining"].as_i64().unwrap_or(0) <= 0 {
                return Ok(items);
            }
            staged = self
                .client
                .call(
                    "read",
                    json!({"room_id": self.settings.room_id, "member_handle": self.member_handle,
                           "budget_chars": BUDGET_CHARS}),
                )
                .await?;
        }
    }

    /// Keep the events of a batch; what in it is addressed to the member, if anything.
    fn keep(&mut self, items: &[Value]) -> Option<Addressed> {
        let mut addressed = Addressed {
            events: Vec::new(),
            senders: Vec::new(),
        };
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
        // What can no longer fit in the window is not kept.
        let limit = (self.window as usize).saturating_mul(KEPT_PER_TOKEN);
        let mut total: usize = self.history.iter().map(|s| s.text.len()).sum();
        let mut drop = 0;
        while total > limit && drop + 1 < self.history.len() {
            total -= self.history[drop].text.len();
            drop += 1;
        }
        self.history.drain(..drop);
        (!addressed.events.is_empty()).then_some(addressed)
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
        let system = context::system_text(
            &self.name,
            &self.settings.room,
            &self.role,
            self.model.name(),
        );
        let context = context::build(system, &self.history, self.window, self.settings.max_tokens);
        let covered = json!({"first_event": context.first_event.map(|n| n.to_string()),
                             "last_event": context.last_event.map(|n| n.to_string()),
                             "events": context.events,
                             "estimated_tokens": context.estimated_tokens});
        let (result, attempts) = self.ask(&context).await;
        let reply = match result {
            Ok(reply) => reply,
            Err(error) => {
                self.failed_in_row += 1;
                self.notice(
                    &addressed.senders,
                    &format!("{} could not answer: {error}", self.name),
                )
                .await?;
                write_line(
                    out,
                    &json!({"status": "failed", "answered": addressed.events, "context": covered,
                            "reason": error.kind(), "error": error.to_string(),
                            "attempts": attempts}),
                );
                if error.refusal() {
                    return Ok(Some(Outcome::ProviderFailure(error.to_string())));
                }
                if self.failed_in_row >= FAILED_BATCHES {
                    return Ok(Some(Outcome::ProviderFailure(format!(
                        "{FAILED_BATCHES} batches in a row could not be answered; the last: {error}"
                    ))));
                }
                return Ok(None);
            }
        };
        self.failed_in_row = 0;
        self.replies += 1;
        let text = room_text(&reply.text);
        let mut line = json!({"status": "replied", "answered": addressed.events,
                              "to": addressed.senders, "context": covered,
                              "usage": reply.usage, "truncated": reply.truncated,
                              "attempts": attempts, "replies": self.replies});
        if let Some(model) = &reply.provider_model {
            line["provider_model"] = json!(context::masked(model));
        }
        // A server that cuts the context silently (Ollama does) counts far fewer tokens.
        if let Some(prompt) = reply.usage.prompt_tokens
            && prompt.saturating_mul(2) < context.estimated_tokens
        {
            line["warning"] = json!(format!(
                "the provider counted {prompt} prompt tokens for about {} sent: it may have cut the context; check the server's context length",
                context.estimated_tokens
            ));
        }
        match self.send(&text, &addressed.senders).await {
            Ok(sent) => {
                line["event_id"] = sent["event_id"].clone();
            }
            Err(error) if error.code == "secret_refused" => {
                // The model wrote something that looks like a credential: it is not posted.
                line["status"] = json!("withheld");
                line["error"] = json!(error.message);
                self.notice(
                    &addressed.senders,
                    &format!(
                        "{}'s answer was not posted: {}; it looked like a credential",
                        self.name, error.message
                    ),
                )
                .await?;
            }
            Err(error) => return Err(error),
        }
        write_line(out, &line);
        Ok((self.replies >= self.settings.max_replies).then_some(Outcome::MaxReplies))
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

    /// A short notice to the senders; it is not an answer and does not count as one.
    async fn notice(&self, to: &[String], text: &str) -> Result<(), ChatError> {
        self.send(&context::masked(text), to).await.map(|_| ())
    }

    /// Leave the room, once. A room that is closed or a member already retired is not a failure.
    pub async fn leave(&mut self) {
        if std::mem::replace(&mut self.left, true) {
            return;
        }
        let _ = self
            .client
            .call(
                "leave",
                json!({"request_id": request_id(), "room_id": self.settings.room_id,
                       "member_handle": self.member_handle}),
            )
            .await;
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
            context_window: 1_024,
            max_output: 512,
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
