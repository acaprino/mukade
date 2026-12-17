/// Whether `c` is safe to show on a terminal without control or bidi formatting effects.
pub fn is_safe_display_char(c: char) -> bool {
    !(c.is_control()
        || matches!(
            c,
            '\u{061C}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{2069}'
                | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFB}'
        ))
}

use crate::{Reference, Variant};
use serde_json::Value;

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| !c.is_whitespace() && is_safe_display_char(c))
}

pub fn clean_text(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter_map(|c| match c {
            '\n' | '\r' | '\t' => Some(' '),
            c if is_safe_display_char(c) => Some(c),
            _ => None,
        })
        .take(1024)
        .collect();
    let text = cleaned.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn limit(value: &Value) -> Option<Option<u32>> {
    if value.is_null() {
        return Some(None);
    }
    match value.as_u64()? {
        0 => Some(None),
        n @ 1..=100_000_000 => Some(Some(n as u32)),
        _ => None,
    }
}

fn variant(provider: &str, p: &Value, id: &str, m: &Value) -> Option<Variant> {
    let reference = Reference::new(provider, id)?;
    if !m.is_object()
        || m.get("type").is_some_and(|t| !t.is_string())
        || m.get("id").is_some_and(|v| v != id)
        || m.get("limit")
            .is_some_and(|v| !v.is_null() && !v.is_object())
    {
        return None;
    }
    let text = |v: &Value| v.as_str().and_then(clean_text);
    let setting = |key: &str| {
        m["provider"]
            .get(key)
            .or_else(|| m.get(key))
            .or_else(|| p.get(key))
            .and_then(Value::as_str)
            .filter(|s| s.len() <= 2048 && s.chars().all(is_safe_display_char))
            .map(String::from)
    };
    let efforts = m["reasoning_options"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| o["type"] == "effort")
        .filter_map(|o| o["values"].as_array())
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| valid_id(s))
        .take(64)
        .map(str::to_owned)
        .collect::<Vec<_>>();
    Some(Variant {
        reference,
        provider_name: text(&p["name"]),
        name: text(&m["name"]),
        family: text(&m["family"]),
        canonical: text(&m["canonical_model_id"]),
        npm: setting("npm"),
        api: setting("api"),
        shape: setting("shape").filter(|s| matches!(s.as_str(), "completions" | "responses")),
        context: limit(&m["limit"]["context"])?,
        output: limit(&m["limit"]["output"])?,
        tools: m["tool_call"].as_bool(),
        structured: m["structured_output"].as_bool(),
        reasoning: m["reasoning"].as_bool(),
        images: m["modalities"]["input"]
            .as_array()
            .map(|a| a.iter().any(|v| v == "image")),
        efforts: (!efforts.is_empty()).then_some(efforts),
        status: text(&m["status"]),
    })
}

#[derive(Default)]
pub(crate) struct Import {
    pub providers: usize,
    pub variants: Vec<Variant>,
    pub skipped: usize,
}

pub(crate) fn parse(body: &[u8]) -> Result<Import, &'static str> {
    let Value::Object(data) = serde_json::from_slice(body).map_err(|_| "invalid registry JSON")?
    else {
        return Err("expected an object of providers");
    };
    let mut import = Import::default();
    for (provider, p) in data {
        let models = p["models"]
            .as_object()
            .ok_or("provider has no models object")?;
        let valid = valid_id(&provider)
            && !provider.contains('/')
            && p.get("id").is_none_or(|v| v == &provider);
        let before = import.variants.len();
        for (id, m) in models {
            if m["type"].as_str().is_some_and(|kind| kind != "chat") {
                continue;
            }
            // Bound the expansion of shared provider metadata into individual variants.
            if import.variants.len() >= 100_000 {
                return Err("more than 100000 chat variants");
            }
            if valid && let Some(row) = variant(&provider, &p, id, m) {
                import.variants.push(row);
            } else {
                import.skipped += 1;
            }
        }
        if import.variants.len() > before {
            import.providers += 1;
        }
    }
    Ok(import)
}
