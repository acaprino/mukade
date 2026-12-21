//! Small helpers the readers share for working with decoded source records.

use crate::model::{Attachment, Entry, Kind, MetaKind, ResultContent, Session};
use anyhow::{Context, Result};
use serde_json::Value;

/// Below this size, threads cost more than they save.
const PARALLEL_FROM: usize = 2 * 1024 * 1024;
const MAX_THREADS: usize = 8;

/// Decode a JSON Lines file into records, skipping blank lines. A leading UTF-8 BOM (Pi writes
/// one on Windows) is tolerated. A last line that does not parse is what a hard kill during an
/// append leaves: it is returned apart, as text, instead of failing the whole session; a bad line
/// anywhere else is an error naming its line.
///
/// A large file is cut at line breaks and decoded on several threads. Whatever is not clean
/// (a cut-off last line, a bad line) is decided again by the one-thread path, which defines the
/// result and the error.
pub fn rows_from_lines(text: &str, what: &str) -> Result<(Vec<Value>, Option<String>)> {
    let _span = crate::timing::span("parse json lines");
    let text = text.trim_start_matches('\u{feff}');
    if let Some(clean) = decode_in_parallel(text) {
        return Ok((clean, None));
    }
    decode_in_order(text, what)
}

/// The reference decoding: one thread, line by line.
fn decode_in_order(text: &str, what: &str) -> Result<(Vec<Value>, Option<String>)> {
    let lines: Vec<(usize, &str)> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .collect();
    let mut rows = Vec::new();
    for (k, (n, line)) in lines.iter().enumerate() {
        match serde_json::from_str::<Value>(line) {
            Ok(row) => rows.push(row),
            Err(_) if k + 1 == lines.len() => return Ok((rows, Some((*line).to_string()))),
            Err(error) => return Err(error).with_context(|| format!("{what}:{}", n + 1)),
        }
    }
    Ok((rows, None))
}

/// Every record of a large text, decoded on several threads, or `None` when the text is small or
/// any line does not decode (the caller then takes the one-thread path).
fn decode_in_parallel(text: &str) -> Option<Vec<Value>> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(MAX_THREADS);
    if text.len() < PARALLEL_FROM || threads < 2 {
        return None;
    }
    // Cut points just after a line break, so every piece is whole lines (and valid UTF-8).
    let bytes = text.as_bytes();
    let mut bounds = vec![0usize];
    for k in 1..threads {
        let guess = (text.len() / threads * k).max(*bounds.last()?);
        match bytes[guess..].iter().position(|b| *b == b'\n') {
            Some(at) => bounds.push(guess + at + 1),
            None => break,
        }
    }
    bounds.push(text.len());
    bounds.dedup();
    let pieces: Vec<&str> = bounds.windows(2).map(|w| &text[w[0]..w[1]]).collect();
    let decoded: Vec<Option<Vec<Value>>> = std::thread::scope(|scope| {
        let handles: Vec<_> = pieces
            .iter()
            .map(|piece| {
                scope.spawn(move || {
                    piece
                        .lines()
                        .filter(|line| !line.trim().is_empty())
                        .map(|line| serde_json::from_str::<Value>(line).ok())
                        .collect::<Option<Vec<Value>>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("a decoding thread does not panic"))
            .collect()
    });
    let mut rows = Vec::new();
    for piece in decoded {
        rows.extend(piece?);
    }
    Some(rows)
}

/// A JSON Lines file, read and decoded.
pub struct Jsonl {
    pub rows: Vec<Value>,
    /// The exact UTF-8 bytes decoded into `rows`, retained for combined fingerprints.
    pub source_bytes: std::sync::Arc<String>,
    /// The file's last line when a hard kill cut it off mid-write.
    pub unfinished: Option<String>,
    /// The SHA-256 of the file's bytes, still being computed.
    pub sha256: PendingDigest,
}

/// A digest being computed on its own thread.
pub struct PendingDigest(std::thread::JoinHandle<String>);

impl PendingDigest {
    /// The digest, waiting for the thread if it is not done.
    pub fn wait(self) -> String {
        self.0.join().expect("the hashing thread does not panic")
    }
}

/// Read a JSON Lines file. Its digest is computed on a second thread, starting while the lines are
/// decoded and finishing while the caller builds its entries: the fingerprint costs no wall time.
pub fn read_jsonl(path: &std::path::Path) -> Result<Jsonl> {
    let (text, cut) = {
        let _span = crate::timing::span("read file");
        let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
        decode_cut_tail(bytes).with_context(|| format!("read {}", path.display()))?
    };
    let text = std::sync::Arc::new(text);
    let hashed = std::sync::Arc::clone(&text);
    let sha256 = PendingDigest(std::thread::spawn(move || {
        let _span = crate::timing::span("fingerprint (parallel)");
        match cut {
            Some(bytes) => crate::sha256::sha256_hex(&bytes),
            None => crate::sha256::sha256_hex(hashed.as_bytes()),
        }
    }));
    let (rows, unfinished) = rows_from_lines(&text, &path.display().to_string())?;
    Ok(Jsonl {
        rows,
        source_bytes: text,
        unfinished,
        sha256,
    })
}

/// A session file as text. A hard kill can cut the last line inside a character: the complete lines
/// must be UTF-8, and only the last one is decoded as best it can, so that it becomes the unfinished
/// entry rather than make the whole session unreadable. The file's own bytes are returned with it
/// then, for its digest.
fn decode_cut_tail(bytes: Vec<u8>) -> Result<(String, Option<Vec<u8>>)> {
    match String::from_utf8(bytes) {
        Ok(text) => Ok((text, None)),
        Err(error) => {
            let bytes = error.into_bytes();
            let start = bytes
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(0, |at| at + 1);
            let head = std::str::from_utf8(&bytes[..start])?;
            let text = format!("{head}{}", String::from_utf8_lossy(&bytes[start..]));
            Ok((text, Some(bytes)))
        }
    }
}

/// Keep a cut-off last line at the end of a session, as text.
pub fn keep_unfinished(session: &mut Session, line: Option<String>) {
    if let Some(line) = line {
        session
            .entries
            .push(unfinished_entry(line, session.entries.len()));
    }
}

/// The entry a cut-off last line becomes, placed after `before` entries.
pub fn unfinished_entry(line: String, before: usize) -> Entry {
    Entry {
        id: fallback_id("unfinished", before),
        kind: Kind::Meta {
            kind: MetaKind::Unfinished,
        },
        raw: vec![Value::String(line)],
    }
}

/// A string at a JSON pointer, when present.
pub fn str_at(value: &Value, pointer: &str) -> Option<String> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// How much of a session file [`peek_ends`] reads at each end. Claude Code's own picker reads the
/// two ends of a session file, Pi writes the display name a rename gave it near the end, and a
/// store holds single sessions over 100 MB: a list must not read every byte of every one. A file no
/// bigger than the two windows together is read whole; in a bigger one a record written between
/// them is missed, and the caller's own fallback decides what the session is called.
pub const PEEK_HEAD_BYTES: u64 = 128 * 1024;
pub const PEEK_TAIL_BYTES: u64 = 384 * 1024;

/// The longest record [`peek_ends`] decodes. A session record can hold a pasted image, and a list
/// builds no JSON it does not need: Pi's header, which is all a listing ever reads of it, is a few
/// hundred bytes.
const MAX_RECORD_BYTES: usize = 1024 * 1024;

/// When a file was last written, as an RFC 3339 UTC time with milliseconds: the last activity of a
/// session whose harness only ever appends to its transcript (a Codex rollout). `None` when the
/// file system does not say.
pub fn modified_rfc3339(path: &std::path::Path) -> Option<String> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let time: chrono::DateTime<chrono::Utc> = modified.into();
    Some(time.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

/// Read a session file's two ends, feeding every record to `into`: the first [`PEEK_HEAD_BYTES`],
/// then the last [`PEEK_TAIL_BYTES`] — or the whole file when it fits the two. A file that cannot
/// be opened yields nothing. A line that is not a whole record (the tail window's first one), is
/// longer than [`MAX_RECORD_BYTES`], is not UTF-8 or is not JSON is skipped, so a damaged
/// transcript never hides the session. What it returns is why a read would refuse the file, as
/// far as the two ends tell: a line that is not UTF-8 or not JSON with another line after it (a
/// read takes a last line cut short, and refuses a damaged one before it).
pub fn peek_ends(path: &std::path::Path, into: &mut dyn FnMut(Value)) -> Option<String> {
    use std::io::{BufReader, Seek, SeekFrom};
    let Ok(mut handle) = std::fs::File::open(path) else {
        return None;
    };
    let size = handle.metadata().map(|m| m.len()).unwrap_or(0);
    let mut damage = Damage::default();
    // One reader for the head and, when the file fits the two windows, the rest of it: a second
    // reader would start where the first one's buffer ended, losing the rows in between.
    let mut reader = BufReader::new(&mut handle);
    window(&mut reader, PEEK_HEAD_BYTES, into, &mut damage);
    if size <= PEEK_HEAD_BYTES + PEEK_TAIL_BYTES {
        window(&mut reader, u64::MAX, into, &mut damage);
        return damage.found;
    }
    drop(reader);
    if handle
        .seek(SeekFrom::End(-(PEEK_TAIL_BYTES as i64)))
        .is_ok()
    {
        // The tail window's first line is a record's second half, but it is a line after the
        // head's last one.
        damage.cut_first = true;
        let mut tail = BufReader::new(&mut handle);
        window(&mut tail, PEEK_TAIL_BYTES, into, &mut damage);
    }
    damage.found
}

/// Why a read would refuse the file, as its first line tells ([`peek_ends`]): for a listing that
/// reads no more of it than its header.
pub fn first_line_damage(path: &std::path::Path) -> Option<String> {
    let mut reader = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    let mut damage = Damage::default();
    window(&mut reader, 1, &mut |_| {}, &mut damage);
    if damage.pending.is_some() {
        window(&mut reader, 1, &mut |_| {}, &mut damage);
    }
    damage.found
}

/// What [`window`] saw of a damaged line: one not yet known to have a line after it, and one
/// that has.
#[derive(Default)]
struct Damage {
    pending: Option<&'static str>,
    found: Option<String>,
    /// The next line is a record's second half (the tail window's first): not read as one.
    cut_first: bool,
}

/// Feed every record of `path` whose line contains `needle` to `into`, from the first line to the
/// last: for a fact a listing needs from the whole file, where the two ends [`peek_ends`] reads may
/// miss it. Only the lines that name it are decoded, each at most [`MAX_RECORD_BYTES`].
pub fn scan_containing(path: &std::path::Path, needle: &str, into: &mut dyn FnMut(Value)) {
    use std::io::BufRead;
    let Ok(file) = std::fs::File::open(path) else {
        return;
    };
    let mut reader = std::io::BufReader::new(file);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        if line.len() > MAX_RECORD_BYTES || !line.contains(needle) {
            continue;
        }
        if let Ok(row) = serde_json::from_str::<Value>(line.trim_start_matches('\u{feff}').trim()) {
            into(row);
        }
    }
}

/// Feed every record of at most `budget` bytes of `reader` to `into`, noting in `damage` a line
/// that is not UTF-8 or not JSON.
fn window<R: std::io::BufRead>(
    reader: &mut R,
    budget: u64,
    into: &mut dyn FnMut(Value),
    damage: &mut Damage,
) {
    let mut read = 0u64;
    let mut line = Vec::new();
    while read < budget {
        line.clear();
        let Ok(bytes) = reader.read_until(b'\n', &mut line) else {
            return;
        };
        if bytes == 0 {
            return;
        }
        read += bytes as u64;
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        if let Some(why) = damage.pending.take() {
            damage
                .found
                .get_or_insert_with(|| format!("{why}: a read of the session refuses it"));
        }
        if std::mem::take(&mut damage.cut_first) || line.len() > MAX_RECORD_BYTES {
            continue;
        }
        let Ok(text) = std::str::from_utf8(&line) else {
            damage.pending = Some("a line of its file is not UTF-8");
            continue;
        };
        // Pi writes a BOM on Windows.
        match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}').trim()) {
            Ok(row) => into(row),
            Err(_) => damage.pending = Some("a line of its file is not JSON"),
        }
    }
}

/// A title from a store's own text: one line of at most 200 characters, whitespace folded to single
/// spaces and the rest cut with an ellipsis — how Claude Code's picker shows a prompt, and how
/// `writer::claude_code::last_prompt` writes one. `None` when the text says nothing.
pub fn title_line(text: Option<&str>) -> Option<String> {
    const MAX_CHARS: usize = 200;
    let line = text?.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return None;
    }
    Some(if line.chars().count() <= MAX_CHARS {
        line
    } else {
        format!(
            "{}…",
            line.chars().take(MAX_CHARS).collect::<String>().trim_end()
        )
    })
}

/// The text of a `content` value that is either a string or an array of `{type:"text",text}`.
pub fn text_of_content(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Array(blocks) => {
            let text = blocks_text(blocks);
            if text.is_empty() { None } else { Some(text) }
        }
        _ => None,
    }
}

/// The text of content blocks, joined the way the harness joined them.
pub fn blocks_text(blocks: &[Value]) -> String {
    blocks
        .iter()
        .filter_map(|b| b.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Attachments from a harness's user-content blocks. Their complete records stay in `raw` so a
/// destination can preserve any fields that are not part of the shared model.
pub fn attachments(blocks: &[Value]) -> Vec<Attachment> {
    blocks
        .iter()
        .filter(|block| {
            let kind = block.get("type").and_then(Value::as_str).unwrap_or("");
            !matches!(
                kind,
                "text" | "input_text" | "output_text" | "tool_result" | "tool_use"
            )
        })
        .map(|block| Attachment {
            kind: block
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string(),
            path: block
                .get("path")
                .or_else(|| block.get("file_path"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            raw: block.clone(),
        })
        .collect()
}

/// A tool result's content: plain text when every block is text, the blocks themselves otherwise.
pub fn result_content(blocks: &[Value]) -> ResultContent {
    if blocks
        .iter()
        .any(|b| b.get("type").and_then(Value::as_str) != Some("text"))
    {
        ResultContent::Blocks(blocks.to_vec())
    } else {
        ResultContent::Text(blocks_text(blocks))
    }
}

/// An entry id for a record that does not carry one of its own; unique within the session.
pub fn fallback_id(prefix: &str, index: usize) -> String {
    format!("{prefix}-{index}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A listing says a session is unreadable where a read refuses it: a line before the last
    /// that is not UTF-8 or not JSON. A last line cut short is not one, nor a file too big for
    /// the two windows whose damage lies between them.
    #[test]
    fn a_peek_says_why_a_read_would_refuse_the_file() {
        let scratch = crate::scratch::Scratch::new("peek-damage");
        let peek = |name: &str, bytes: &[u8]| {
            let path = scratch.join(name);
            std::fs::write(&path, bytes).unwrap();
            let mut rows = 0;
            let why = peek_ends(&path, &mut |_| rows += 1);
            let first = first_line_damage(&path);
            (why, first, rows)
        };
        let row: &[u8] = b"{\"a\":1}\n";
        let (why, first, rows) = peek("bytes", &[&b"\xff\xfe\n"[..], row].concat());
        assert!(why.unwrap().contains("not UTF-8"));
        assert!(first.unwrap().contains("not UTF-8"));
        assert_eq!(rows, 1, "the rows after it are still read");
        let (why, first, _) = peek("text", &[row, b"not json\n", row].concat());
        assert!(why.unwrap().contains("not JSON"));
        assert_eq!(first, None, "its first line is whole");
        for (name, bytes) in [
            ("cut", [row, &b"{\"a\":"[..]].concat()),
            ("cut-bytes", [row, &b"\xff"[..]].concat()),
            ("blank", [row, b"\n  \n", row].concat()),
            ("empty", Vec::new()),
        ] {
            assert_eq!(peek(name, &bytes).0, None, "{name}");
        }
    }

    #[test]
    fn blank_lines_and_a_byte_order_mark_are_not_records() {
        let (rows, tail) = rows_from_lines("\u{feff}{\"a\":1}\n\n  \n{\"b\":2}\n", "t").unwrap();
        assert_eq!(rows.len(), 2);
        assert!(tail.is_none());
    }

    /// A text large enough to be decoded on several threads gives the same records, in the same
    /// order, as the one-thread path, and the same answer for a cut-off last line and for a bad
    /// line in the middle.
    #[test]
    fn a_large_text_decodes_the_same_on_several_threads() {
        let line = |n: usize| format!("{{\"n\":{n},\"pad\":\"{}\"}}\n", "x".repeat(200));
        let text: String = (0..20_000).map(line).collect();
        assert!(text.len() > PARALLEL_FROM);
        let (rows, tail) = rows_from_lines(&text, "big").unwrap();
        assert!(tail.is_none());
        assert_eq!(rows.len(), 20_000);
        assert!(
            rows.iter().enumerate().all(|(i, r)| r["n"] == i),
            "native order"
        );

        let cut = format!("{text}{{\"n\":20000,\"pad\":\"x");
        let (rows, tail) = rows_from_lines(&cut, "big").unwrap();
        assert_eq!(rows.len(), 20_000);
        assert_eq!(tail.as_deref(), Some("{\"n\":20000,\"pad\":\"x"));

        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        lines[12_345] = "{broken".into();
        let error = rows_from_lines(&lines.join("\n"), "big.jsonl").unwrap_err();
        assert!(
            format!("{error:#}").contains("big.jsonl:12346"),
            "{error:#}"
        );
    }

    #[test]
    fn only_a_cut_off_last_line_is_kept_apart() {
        let (rows, tail) = rows_from_lines("{\"a\":1}\n{\"b\":", "t").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(tail.as_deref(), Some("{\"b\":"));
        let error = rows_from_lines("{\"a\":1}\n{bad\n{\"c\":3}\n", "t.jsonl").unwrap_err();
        assert!(format!("{error:#}").contains("t.jsonl:2"), "{error:#}");
    }

    /// A hard kill that cuts the last line inside a character leaves the session readable: the
    /// complete lines are rows, the cut one the unfinished line, and the digest is of the file.
    #[test]
    fn a_last_line_cut_inside_a_character_is_the_unfinished_line() {
        let dir = crate::scratch::Scratch::new("json-cut-utf8");
        let path = dir.join("session.jsonl");
        let mut bytes = b"{\"a\":\"caf\xc3\xa9\"}\n{\"b\":\"caf".to_vec();
        bytes.push(0xc3);
        std::fs::write(&path, &bytes).unwrap();
        let file = read_jsonl(&path).unwrap();
        assert_eq!(file.rows, vec![serde_json::json!({"a": "café"})]);
        assert_eq!(file.unfinished.as_deref(), Some("{\"b\":\"caf\u{fffd}"));
        assert_eq!(file.sha256.wait(), crate::sha256::sha256_hex(&bytes));

        std::fs::write(&path, b"{\"a\":\"\xff\"}\n{\"b\":1}\n").unwrap();
        assert!(
            read_jsonl(&path).is_err(),
            "a bad byte in a complete line stays an error"
        );
    }

    /// The capture fingerprints the bytes it parsed, not the file as it is later: a source that
    /// changes while a hop runs cannot make the manifest describe a different session.
    #[test]
    fn a_capture_keeps_the_bytes_that_were_parsed_even_if_the_file_changes() {
        let dir = crate::scratch::Scratch::new("json-capture");
        let path = dir.join("session.jsonl");
        let original = "{\"type\":\"user\",\"text\":\"before\"}\n";
        std::fs::write(&path, original).unwrap();
        let capture = read_jsonl(&path).unwrap();
        std::fs::write(&path, "{\"type\":\"user\",\"text\":\"after\"}\n").unwrap();
        assert_eq!(capture.source_bytes.as_bytes(), original.as_bytes());
        assert_eq!(
            capture.sha256.wait(),
            crate::sha256::sha256_hex(original.as_bytes())
        );
        assert_eq!(capture.rows[0]["text"], "before");
    }
}
