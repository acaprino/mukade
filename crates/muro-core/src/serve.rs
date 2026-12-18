//! `muro --serve`: the window's plugin requests, one JSON object a line, in the protocol of
//! `mukade serve` (`mukade.serve/1`), so the window keeps one way of asking. The process lives as
//! long as the window: the jobs a request starts (an adaptation, a project build) run on threads
//! of this process, as they did inside `mukade serve`.
//!
//! ```text
//! out  {"schema":"mukade.serve/1","version":"…"}                  once, first
//! in   {"id":1,"op":"plugins","args":{"action":"list","payload":{}}}
//! out  {"id":1,"ok":true,"result":{…}}
//! out  {"id":2,"ok":false,"error":{"kind":"failed","message":"…","exit_code":null}}
//! ```
//!
//! Answers come in the order the work ends. At the end of its input the process finishes the
//! requests it has and exits.
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};
use std::sync::{Arc, Mutex};

pub const SCHEMA: &str = "mukade.serve/1";

/// The one operation this process answers.
pub const OPERATION: &str = "plugins";

/// The longest request line read: a plugin request is a few kilobytes.
const MAX_LINE: usize = 16 * 1024 * 1024;

/// Serve standard input until it ends; the answers go to standard output.
pub fn run() -> anyhow::Result<()> {
    let output = Arc::new(Mutex::new(io::stdout()));
    let emit = |output: &Mutex<io::Stdout>, value: &Value| -> bool {
        let mut out = output.lock().unwrap_or_else(|p| p.into_inner());
        writeln!(out, "{value}").and_then(|()| out.flush()).is_ok()
    };
    if !emit(
        &output,
        &json!({"schema": SCHEMA, "version": env!("CARGO_PKG_VERSION")}),
    ) {
        return Ok(());
    }
    let mut workers = Vec::new();
    let mut stdin = io::stdin().lock();
    loop {
        let mut line = Vec::new();
        let read = (&mut stdin)
            .take(MAX_LINE as u64 + 1)
            .read_until(b'\n', &mut line)?;
        if read == 0 {
            break;
        }
        if line.len() > MAX_LINE && line.last() != Some(&b'\n') {
            // Drop the rest of the line, then refuse it.
            let mut rest = Vec::new();
            stdin.read_until(b'\n', &mut rest)?;
            let refused = error_answer(None, "refused", format!("longer than {MAX_LINE} bytes"));
            if !emit(&output, &refused) {
                break;
            }
            continue;
        }
        let Ok(line) = String::from_utf8(line) else {
            if !emit(&output, &error_answer(None, "refused", "not UTF-8".into())) {
                break;
            }
            continue;
        };
        if line.trim().is_empty() {
            continue;
        }
        let output = output.clone();
        workers.push(std::thread::spawn(move || emit(&output, &answer(&line))));
        workers.retain(|worker| !worker.is_finished());
    }
    // The window is gone or done: what it asked for is finished before the process ends.
    for worker in workers {
        let _ = worker.join();
    }
    Ok(())
}

/// The answer to one request line.
pub fn answer(line: &str) -> Value {
    let request: Value = match serde_json::from_str(line) {
        Ok(request) => request,
        Err(error) => return error_answer(None, "refused", format!("invalid request: {error}")),
    };
    let id = request.get("id").and_then(Value::as_u64);
    if request["op"] != OPERATION {
        let op = request["op"].as_str().unwrap_or("");
        return error_answer(
            id,
            "refused",
            format!("muro --serve answers only `{OPERATION}`, not `{op}`"),
        );
    }
    let (Some(action), Some(payload)) = (
        request["args"]["action"].as_str(),
        request["args"].get("payload"),
    ) else {
        return error_answer(
            id,
            "refused",
            format!("{OPERATION}: expected {{\"action\",\"payload\"}}"),
        );
    };
    let payload = payload.clone();
    let outcome = std::panic::catch_unwind(|| crate::request(action, payload));
    match outcome {
        Ok(Ok(result)) => json!({"id": id, "ok": true, "result": result}),
        Ok(Err(error)) => error_answer(id, "failed", format!("{error:#}")),
        Err(_) => error_answer(id, "failed", format!("{OPERATION} stopped unexpectedly")),
    }
}

fn error_answer(id: Option<u64>, kind: &str, message: String) -> Value {
    let exit_code = (kind == "refused").then_some(2);
    json!({"id": id, "ok": false, "error": {"kind": kind, "message": message, "exit_code": exit_code}})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plugin_requests_are_answered() {
        let other = answer(r#"{"id":3,"op":"sessions","args":{}}"#);
        assert_eq!(
            (other["id"].as_u64(), &other["ok"]),
            (Some(3), &json!(false))
        );
        assert_eq!(other["error"]["kind"], "refused");
        let shapeless = answer(r#"{"id":4,"op":"plugins","args":{"action":"list"}}"#);
        assert_eq!(shapeless["error"]["kind"], "refused");
        let unknown = answer(r#"{"id":5,"op":"plugins","args":{"action":"nope","payload":{}}}"#);
        assert_eq!(unknown["error"]["kind"], "failed");
        assert!(
            unknown["error"]["message"]
                .as_str()
                .unwrap()
                .contains("Unsupported plugin action")
        );
        assert_eq!(answer("{").as_object().unwrap()["ok"], false);
    }
}
