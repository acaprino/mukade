use mukade_model_registry::{Outcome, Reference, Registry};
use serde_json::json;
use std::path::Path;

fn memory() -> Registry {
    Registry::open(Path::new(":memory:")).unwrap()
}

#[test]
fn routes_stay_distinct_and_only_known_chat_metadata_survives() {
    let data = json!({
        "one":{"npm":"one","api":"https://one.example","models":{
            "org/model":{"id":"org/model","family":"Alpha","canonical_model_id":"shared",
                "name":"New\nName\u{202e}","tool_call":true,"structured_output":false,
                "modalities":{"input":["text","image"]},"reasoning_options":[{"type":"effort","values":["high","low"]}],
                "provider":{"npm":"model","shape":"completions"},
                "limit":{"context":40000,"output":512},"extra":"discard-me"},
            "embedding":{"type":"embedding"}
        }},
        "two":{"models":{"org/model":{"type":"chat","canonical_model_id":"shared","limit":{"output":0}}}}
    });
    let mut db = memory();
    assert_eq!(
        db.apply(data.to_string().as_bytes(), "a", None, "url", "1")
            .unwrap(),
        Outcome::Applied
    );
    let id = Reference::parse("one/org/model").unwrap();
    let row = db.variant(&id).unwrap().unwrap();
    assert_eq!(row.reference.model, "org/model");
    assert_eq!(row.name.as_deref(), Some("New Name"));
    assert_eq!(row.npm.as_deref(), Some("model"));
    assert_eq!(row.shape.as_deref(), Some("completions"));
    assert_eq!(row.api.as_deref(), Some("https://one.example"));
    assert_eq!((row.context, row.output), (Some(40000), Some(512)));
    assert_eq!(
        (row.structured, row.tools, row.images),
        (Some(false), Some(true), Some(true))
    );
    assert_eq!(row.efforts.as_ref().unwrap(), &["high", "low"]);
    assert!(!serde_json::to_string(&row).unwrap().contains("discard-me"));
    assert_eq!(db.search("ALPHA", None).unwrap().len(), 1);
    assert_eq!(db.search("shared", None).unwrap().len(), 2);
    let two = db.search("", Some("two")).unwrap().pop().unwrap();
    assert_eq!(
        (two.output, two.context, two.structured, two.images),
        (None, None, None, None)
    );
    assert!(db.search("%", None).unwrap().is_empty());
    assert!(Reference::parse("/wrong").is_none());
    assert!(Reference::parse("org/escape\u{1b}").is_none());
    assert!(Reference::parse("org/--flag").is_none());
}

#[test]
fn unchanged_rejected_and_restored_snapshots_preserve_both_good_versions() {
    let mut db = memory();
    let first = br#"{"x":{"models":{"one":{},"two":{},"three":{}}}}"#;
    let second = br#"{"x":{"models":{"two":{},"three":{},"four":{}}}}"#;
    let mut apply = |body: &[u8], hash: &str| db.apply(body, hash, None, "url", "1").unwrap();
    assert_eq!(apply(first, "a"), Outcome::Applied);
    assert_eq!(apply(second, "b"), Outcome::Applied);
    assert_eq!(
        db.apply(second, "b", Some("new"), "url", "2").unwrap(),
        Outcome::Unchanged
    );
    for body in [
        "invalid JSON",
        "null",
        "{}",
        r#"{"x":{"models":{"truncated":{}}}}"#,
        r#"{"x":{"models":{"two":{},"three":{},"four":{"limit":{"context":-1}}}}}"#,
        r#"{"x":{"models":{"one":{"id":"different"},"two":{},"three":{}}}}"#,
    ] {
        assert!(matches!(
            db.apply(body.as_bytes(), "bad", None, "url", "3").unwrap(),
            Outcome::Rejected(_)
        ));
    }
    let status = db.status().unwrap();
    let current = status.current.unwrap();
    assert_eq!(current.sha256, "b");
    assert_eq!(current.checked_at, "2");
    assert_eq!(current.etag.as_deref(), Some("new"));
    assert_eq!(status.previous.unwrap().sha256, "a");
    assert!(status.rejected.unwrap().reason.is_some());
    db.swap_previous("4").unwrap();
    assert!(db.touch(current.id, "stale").is_err());
    assert_eq!(db.search("one", None).unwrap().len(), 1);
    assert!(db.search("four", None).unwrap().is_empty());
    db.swap_previous("5").unwrap();
    assert_eq!(db.search("four", None).unwrap().len(), 1);
    assert_eq!(db.status().unwrap().current.unwrap().checked_at, "5");
}

#[test]
fn five_percent_invalid_is_the_boundary_and_a_missing_previous_is_atomic() {
    let mut db = memory();
    let mut models = json!({"bad":{"limit":{"context":100000001}}});
    for n in 1..20 {
        models[format!("ok-{n}")] = json!({});
    }
    let body = json!({"x":{"models":models}}).to_string();
    assert_eq!(
        db.apply(body.as_bytes(), "a", None, "url", "1").unwrap(),
        Outcome::Applied
    );
    assert!(db.swap_previous("2").is_err());
    let current = db.status().unwrap().current.unwrap();
    assert_eq!((current.variants, current.skipped), (19, 1));
    assert_eq!(db.search("", None).unwrap().len(), 19);
}
