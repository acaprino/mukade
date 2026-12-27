//! Stateless Gemini Interactions. In genai 0.7.7 the assistant message groups
//! signatures on the first call and drops summaries. Keep the original ordered
//! steps only for the lifetime of this tool loop. Never replay a provider body.
use super::super::vision::{Vision, json_contains_image};
use super::{ChatRequest, ChatRole, Model, ProviderError, ToolResult};
use serde_json::{Value, json};
use std::collections::HashSet;

pub(super) fn accepted(
    body: Option<&Value>,
    reason: Option<&str>,
    truncated: bool,
    calls: bool,
) -> bool {
    let expected = if calls {
        "requires_action"
    } else {
        "completed"
    };
    (truncated || reason == Some(expected))
        && body.is_some_and(|b| {
            b.get("error").is_none_or(Value::is_null)
                && b.get("errors")
                    .is_none_or(|v| v.as_array().is_some_and(Vec::is_empty))
        })
}

pub(super) struct History {
    input: Vec<Value>,
    ids: HashSet<String>,
}

impl History {
    // Replay the first request as sent. The original context predates the
    // prepended system message, which can include structured output instructions.
    pub(super) fn new(request: &ChatRequest) -> Self {
        let input = request
            .messages
            .iter()
            .map(|message| {
                let kind = match message.role {
                    ChatRole::User => "user_input",
                    ChatRole::Assistant => "model_output",
                    _ => unreachable!("only text turns precede the first tool call"),
                };
                let text = message.content.joined_texts().unwrap_or_default();
                json!({"type":kind, "content":[{"type":"text","text":text}]})
            })
            .collect();
        Self {
            input,
            ids: HashSet::new(),
        }
    }

    pub(super) fn has_calls(&self) -> bool {
        !self.ids.is_empty()
    }

    pub(super) fn push_turn(
        &mut self,
        body: Option<Value>,
        model: &Model,
        vision: bool,
    ) -> Result<(), ProviderError> {
        let invalid = ProviderError::BadResponse("unsafe or unsupported Interactions tool history");
        let Some(Value::Array(steps)) = body.and_then(|mut b| b.get_mut("steps").map(Value::take))
        else {
            return Err(invalid);
        };
        // Accept only model-generated text, thoughts and fresh function calls.
        // Echoed results, user input, media and unknown steps invalidate the whole batch.
        let mut pending = HashSet::new();
        for step in &steps {
            if (vision && json_contains_image(step)) || contains_key(step, model) {
                return Err(invalid);
            }
            let valid = match step["type"].as_str() {
                Some("thought") => {
                    step.get("signature").is_none_or(Value::is_string)
                        && step.get("summary").is_none_or(text_parts)
                }
                Some("model_output") => text_parts(&step["content"]),
                Some("function_call") => {
                    step["id"].as_str().is_some_and(|id| {
                        !id.trim().is_empty()
                            && !self.ids.contains(id)
                            && pending.insert(id.to_owned())
                    }) && step["name"]
                        .as_str()
                        .is_some_and(|name| !name.trim().is_empty())
                        && step["arguments"].is_object()
                }
                _ => false,
            };
            if !valid {
                return Err(invalid);
            }
        }
        if pending.is_empty() {
            return Err(invalid);
        }
        self.ids.extend(pending);
        self.input.extend(steps);
        Ok(())
    }

    pub(super) fn push_results(&mut self, results: Vec<ToolResult>) {
        self.input.extend(results.into_iter().map(|result| {
            json!({
                "type":"function_result","call_id":result.call_id,"name":result.name,
                "result":[{"type":"text","text":result.content}]
            })
        }));
    }

    pub(super) fn continuation(&self, vision: Option<&mut Vision>) -> Value {
        let mut input = self.input.clone();
        // Like other adapters, only the outbound copy gets this round's images.
        if let Some(vision) = vision {
            let mut content = Vec::new();
            for image in vision.take_round() {
                content.push(json!({"type":"text","text":image.label}));
                content.push(json!({"type":"image","mime_type":image.mime,"data":image.data}));
            }
            if !content.is_empty() {
                input.push(json!({"type":"user_input","content":content}));
            }
        }
        let mut body = json!({});
        body["input"] = Value::Array(input);
        body
    }
}

// Inspect decoded strings directly so JSON escaping cannot hide a credential.
fn contains_key(value: &Value, model: &Model) -> bool {
    match value {
        Value::String(s) => model.contains_key(s),
        Value::Array(values) => values.iter().any(|v| contains_key(v, model)),
        Value::Object(map) => map
            .iter()
            .any(|(key, v)| model.contains_key(key) || contains_key(v, model)),
        _ => false,
    }
}

fn text_parts(value: &Value) -> bool {
    value.as_array().is_some_and(|parts| {
        parts
            .iter()
            .all(|p| p["type"] == "text" && p["text"].is_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use genai::chat::ChatMessage;

    #[test]
    fn replay_keeps_prepended_instructions_on_only_the_first_user_turn() {
        let request = ChatRequest::new(vec![
            ChatMessage::user("first"),
            ChatMessage::assistant("answer"),
            ChatMessage::user("second"),
        ]);
        let request = super::super::prepended_system(request, "system");
        let body = History::new(&request).continuation(None);
        assert_eq!(body["input"][0]["content"][0]["text"], "system\n\nfirst");
        assert_eq!(body["input"][1]["type"], "model_output");
        assert_eq!(body["input"][2]["content"][0]["text"], "second");
    }
}
