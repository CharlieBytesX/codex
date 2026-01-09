use crate::error::ApiError;
use crate::provider::Provider;
use crate::requests::headers::build_conversation_headers;
use crate::requests::headers::insert_header;
use crate::requests::headers::subagent_header;
use codex_protocol::models::ContentItem;
use codex_protocol::models::FunctionCallOutputContentItem;
use codex_protocol::models::ReasoningItemContent;
use codex_protocol::models::ResponseItem;
use codex_protocol::protocol::SessionSource;
use http::HeaderMap;
use serde_json::Value;
use serde_json::json;
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;

#[allow(dead_code)]
pub fn log_to_file(message: &str) {
    let log_file_path = std::env::var("CODEX_DEEPSEEK_DEBUG_LOG")
        .unwrap_or_else(|_| "/tmp/codex-deepseek-debug.log".to_string());

    // Use a simple timestamp without chrono
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let timestamp = format!("{:09}.{:06}", now.as_secs(), now.subsec_micros());

    let log_line = format!("[{}] {}", timestamp, message);

    // Write to file only
    if let Ok(mut file) = File::create(&log_file_path) {
        let _ = file.write_all(log_line.as_bytes());
        let _ = file.write_all(b"\n");
    }
}

#[allow(dead_code)]
pub fn log_tool_call_analysis(messages: &[Value]) {
    let mut tool_calls: Vec<String> = vec![];
    let mut tool_responses: Vec<String> = vec![];

    for (i, msg) in messages.iter().enumerate() {
        if let Some(role) = msg.get("role").and_then(Value::as_str) {
            if role == "assistant" {
                if let Some(calls) = msg.get("tool_calls").and_then(Value::as_array) {
                    for call in calls {
                        if let Some(id) = call.get("id").and_then(Value::as_str) {
                            if let Some(func) = call.get("function").and_then(|f| f.as_object()) {
                                if let Some(name) = func.get("name").and_then(|n| n.as_str()) {
                                    tool_calls.push(format!("[msg-{}] ID: {} - {}", i, id, name));
                                }
                            }
                        }
                    }
                }
            } else if role == "tool" {
                if let Some(call_id) = msg.get("tool_call_id").and_then(Value::as_str) {
                    tool_responses.push(format!("[msg-{}] ID: {}", i, call_id));
                }
            }
        }
    }

    let missing_calls: Vec<&String> = tool_calls
        .iter()
        .filter(|tc| {
            !tool_responses.iter().any(|tr| {
                tr.contains(
                    &tc.split(" - ")
                        .next()
                        .and_then(|id| id.split("] ID: ").nth(1))
                        .unwrap_or(""),
                )
            })
        })
        .collect();

    log_to_file(&format!(
        "=== TOOL ANALYSIS ===\nCalls ({}) = {}\nResponses ({}) = {}\nMissing = {}\n=====================",
        tool_calls.len(),
        if tool_calls.is_empty() {
            "none".to_string()
        } else {
            tool_calls.join(", ")
        },
        tool_responses.len(),
        if tool_responses.is_empty() {
            "none".to_string()
        } else {
            tool_responses.join(", ")
        },
        missing_calls.len()
    ));
}

/// Assembled request body plus headers for Chat Completions streaming calls.
pub struct ChatRequest {
    pub body: Value,
    pub headers: HeaderMap,
}

pub struct ChatRequestBuilder<'a> {
    model: &'a str,
    instructions: &'a str,
    input: &'a [ResponseItem],
    tools: &'a [Value],
    tool_choice: &'static str,
    parallel_tool_calls: bool,
    conversation_id: Option<String>,
    session_source: Option<SessionSource>,
}

impl<'a> ChatRequestBuilder<'a> {
    pub fn new(
        model: &'a str,
        instructions: &'a str,
        input: &'a [ResponseItem],
        tools: &'a [Value],
        tool_choice: &'static str,
        parallel_tool_calls: bool,
    ) -> Self {
        Self {
            model,
            instructions,
            input,
            tools,
            tool_choice,
            parallel_tool_calls,
            conversation_id: None,
            session_source: None,
        }
    }

    pub fn conversation_id(mut self, id: Option<String>) -> Self {
        self.conversation_id = id;
        self
    }

    pub fn session_source(mut self, source: Option<SessionSource>) -> Self {
        self.session_source = source;
        self
    }

    pub fn build(self, _provider: &Provider) -> Result<ChatRequest, ApiError> {
        // Collect tool call IDs that have corresponding outputs
        let tool_call_ids_with_outputs: std::collections::HashSet<String> = self
            .input
            .iter()
            .filter_map(|item| match item {
                ResponseItem::FunctionCallOutput { call_id, .. } => Some(call_id.clone()),
                _ => None,
            })
            .collect();

        let mut messages = Vec::<Value>::new();
        messages.push(json!({"role": "system", "content": self.instructions}));

        let input = self.input;
        let mut reasoning_by_anchor_index: HashMap<usize, String> = HashMap::new();
        let mut last_emitted_role: Option<&str> = None;
        for item in input {
            match item {
                ResponseItem::Message { role, .. } => last_emitted_role = Some(role.as_str()),
                ResponseItem::FunctionCall { call_id, .. } => {
                    // Skip tool calls that don't have corresponding outputs
                    if !tool_call_ids_with_outputs.contains(call_id) {
                        tracing::debug!("Skipping tool call {} - no output found", call_id);
                        continue;
                    }
                    last_emitted_role = Some("assistant")
                }
                ResponseItem::LocalShellCall { call_id, .. } => {
                    // LocalShellCall has optional call_id
                    if let Some(call_id) = call_id {
                        if !tool_call_ids_with_outputs.contains(call_id) {
                            tracing::debug!(
                                "Skipping local shell call {} - no output found",
                                call_id
                            );
                            continue;
                        }
                    }
                    last_emitted_role = Some("assistant")
                }
                ResponseItem::FunctionCallOutput { .. } => last_emitted_role = Some("tool"),
                ResponseItem::Reasoning { .. } | ResponseItem::Other => {}
                ResponseItem::CustomToolCall { .. } => {}
                ResponseItem::CustomToolCallOutput { .. } => {}
                ResponseItem::WebSearchCall { .. } => {}
                ResponseItem::GhostSnapshot { .. } => {}
                ResponseItem::Compaction { .. } => {}
            }
        }

        let mut last_user_index: Option<usize> = None;
        for (idx, item) in input.iter().enumerate() {
            if let ResponseItem::Message { role, .. } = item
                && role == "user"
            {
                last_user_index = Some(idx);
            }
        }

        if !matches!(last_emitted_role, Some("user")) {
            for (idx, item) in input.iter().enumerate() {
                if let Some(u_idx) = last_user_index
                    && idx <= u_idx
                {
                    continue;
                }

                if let ResponseItem::Reasoning {
                    content: Some(items),
                    ..
                } = item
                {
                    let mut text = String::new();
                    for entry in items {
                        match entry {
                            ReasoningItemContent::ReasoningText { text: segment }
                            | ReasoningItemContent::Text { text: segment } => {
                                text.push_str(segment)
                            }
                        }
                    }
                    if text.trim().is_empty() {
                        continue;
                    }

                    let mut attached = false;
                    if idx > 0
                        && let ResponseItem::Message { role, .. } = &input[idx - 1]
                        && role == "assistant"
                    {
                        reasoning_by_anchor_index
                            .entry(idx - 1)
                            .and_modify(|v| v.push_str(&text))
                            .or_insert(text.clone());
                        attached = true;
                    }

                    if !attached && idx + 1 < input.len() {
                        match &input[idx + 1] {
                            ResponseItem::FunctionCall { .. }
                            | ResponseItem::LocalShellCall { .. } => {
                                reasoning_by_anchor_index
                                    .entry(idx + 1)
                                    .and_modify(|v| v.push_str(&text))
                                    .or_insert(text.clone());
                            }
                            ResponseItem::Message { role, .. } if role == "assistant" => {
                                reasoning_by_anchor_index
                                    .entry(idx + 1)
                                    .and_modify(|v| v.push_str(&text))
                                    .or_insert(text.clone());
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        let mut last_assistant_text: Option<String> = None;
        let mut emitted_tool_call_ids: std::collections::HashSet<String> =
            std::collections::HashSet::new();

        // Pre-compute the index of each FunctionCall and FunctionCallOutput for each call_id
        let mut call_index: std::collections::HashMap<String, usize> =
            std::collections::HashMap::new();
        let mut output_index: std::collections::HashMap<String, usize> =
            std::collections::HashMap::new();
        for (idx, item) in input.iter().enumerate() {
            match item {
                ResponseItem::FunctionCall { call_id, .. } => {
                    if !call_index.contains_key(call_id) {
                        call_index.insert(call_id.clone(), idx);
                    }
                }
                ResponseItem::LocalShellCall { id, call_id, .. } => {
                    let actual_call_id = call_id.clone().or(id.clone()).unwrap_or_default();
                    if !call_index.contains_key(&actual_call_id) {
                        call_index.insert(actual_call_id, idx);
                    }
                }
                ResponseItem::CustomToolCall { call_id, .. } => {
                    if !call_index.contains_key(call_id) {
                        call_index.insert(call_id.clone(), idx);
                    }
                }
                ResponseItem::FunctionCallOutput { call_id, .. } => {
                    if !output_index.contains_key(call_id) {
                        output_index.insert(call_id.clone(), idx);
                    }
                }
                ResponseItem::CustomToolCallOutput { call_id, .. } => {
                    if !output_index.contains_key(call_id) {
                        output_index.insert(call_id.clone(), idx);
                    }
                }
                _ => {}
            }
        }

        for (idx, item) in input.iter().enumerate() {
            match item {
                ResponseItem::Message { role, content, .. } => {
                    // For assistant messages, check if they appear between a tool call and its output
                    if role == "assistant" {
                        // Check if this assistant message should be filtered out
                        // because it appears between a tool call and its response
                        let mut should_skip = false;
                        for (call_id, func_idx) in &call_index {
                            if *func_idx < idx {
                                // FunctionCall is before this message
                                if let Some(out_idx) = output_index.get(call_id) {
                                    if *out_idx > idx {
                                        // FunctionCallOutput is after this message
                                        // This means this assistant message is between tool call and response
                                        // and should be filtered out
                                        should_skip = true;
                                        break;
                                    }
                                }
                            }
                        }
                        if should_skip {
                            continue;
                        }

                        if let Some(prev) = &last_assistant_text
                            && let Some(text) = content.iter().find_map(|c| match c {
                                ContentItem::InputText { text }
                                | ContentItem::OutputText { text } => Some(text),
                                _ => None,
                            })
                            && prev == text
                        {
                            continue;
                        }
                        if let Some(text) = content.iter().find_map(|c| match c {
                            ContentItem::InputText { text } | ContentItem::OutputText { text } => {
                                Some(text)
                            }
                            _ => None,
                        }) {
                            last_assistant_text = Some(text.clone());
                        }
                    }

                    let mut text = String::new();
                    let mut items: Vec<Value> = Vec::new();
                    let mut saw_image = false;

                    for c in content {
                        match c {
                            ContentItem::InputText { text: t }
                            | ContentItem::OutputText { text: t } => {
                                text.push_str(t);
                                items.push(json!({"type":"text","text": t}));
                            }
                            ContentItem::InputImage { image_url } => {
                                saw_image = true;
                                items.push(
                                    json!({"type":"image_url","image_url": {"url": image_url}}),
                                );
                            }
                        }
                    }

                    let content_value = if role == "assistant" {
                        json!(text)
                    } else if saw_image {
                        json!(items)
                    } else {
                        json!(text)
                    };

                    let mut msg = json!({"role": role, "content": content_value});
                    if role == "assistant"
                        && let Some(reasoning) = reasoning_by_anchor_index.get(&idx)
                        && let Some(obj) = msg.as_object_mut()
                    {
                        obj.insert("reasoning".to_string(), json!(reasoning));
                    }
                    messages.push(msg);
                }
                ResponseItem::FunctionCall {
                    name,
                    arguments,
                    call_id,
                    ..
                } => {
                    emitted_tool_call_ids.insert(call_id.clone());
                    let reasoning = reasoning_by_anchor_index.get(&idx).map(String::as_str);
                    let tool_call = json!({
                        "id": call_id,
                        "type": "function",
                        "function": {
                            "name": name,
                            "arguments": arguments,
                        }
                    });
                    push_tool_call_message(&mut messages, tool_call, reasoning);
                }
                ResponseItem::LocalShellCall {
                    id,
                    call_id,
                    status,
                    action,
                } => {
                    let actual_call_id = call_id.clone().or(id.clone()).unwrap_or_default();
                    emitted_tool_call_ids.insert(actual_call_id.clone());
                    let reasoning = reasoning_by_anchor_index.get(&idx).map(String::as_str);
                    let tool_call = json!({
                        "id": actual_call_id,
                        "type": "local_shell_call",
                        "status": status,
                        "action": action,
                    });
                    push_tool_call_message(&mut messages, tool_call, reasoning);
                }
                ResponseItem::FunctionCallOutput { call_id, output } => {
                    let content_value = if let Some(items) = &output.content_items {
                        let mapped: Vec<Value> = items
                            .iter()
                            .map(|it| match it {
                                FunctionCallOutputContentItem::InputText { text } => {
                                    json!({"type":"text","text": text})
                                }
                                FunctionCallOutputContentItem::InputImage { image_url } => {
                                    json!({"type":"image_url","image_url": {"url": image_url}})
                                }
                            })
                            .collect();
                        json!(mapped)
                    } else {
                        json!(output.content)
                    };

                    messages.push(json!({
                        "role": "tool",
                        "tool_call_id": call_id,
                        "content": content_value,
                    }));
                }
                ResponseItem::CustomToolCall {
                    id: _,
                    call_id,
                    name,
                    input,
                    status: _,
                } => {
                    emitted_tool_call_ids.insert(call_id.clone());
                    let tool_call = json!({
                        "id": call_id,
                        "type": "custom",
                        "custom": {
                            "name": name,
                            "input": input,
                        }
                    });
                    let reasoning = reasoning_by_anchor_index.get(&idx).map(String::as_str);
                    push_tool_call_message(&mut messages, tool_call, reasoning);
                }
                ResponseItem::CustomToolCallOutput { call_id, output } => {
                    messages.push(json!({
                        "role": "tool",
                        "tool_call_id": call_id,
                        "content": output,
                    }));
                }
                ResponseItem::GhostSnapshot { .. } => {
                    continue;
                }
                ResponseItem::Reasoning { .. }
                | ResponseItem::WebSearchCall { .. }
                | ResponseItem::Other
                | ResponseItem::Compaction { .. } => {
                    continue;
                }
            }
        }

        let payload = json!({
            "model": self.model,
            "messages": messages,
            "stream": true,
            "tools": self.tools,
            "tool_choice": self.tool_choice,
            "parallel_tool_calls": self.parallel_tool_calls,
        });

        // Log request for debugging
        log_to_file(&format!(
            "=== BUILDING DEEPSEEK REQUEST ===\nModel: {}\nMessages count: {}\nTools count: {}",
            self.model,
            messages.len(),
            self.tools.len()
        ));
        log_tool_call_analysis(&messages);

        // Check for tool call/response mismatch
        let tool_call_count = messages
            .iter()
            .filter(|m| {
                m.get("role").and_then(Value::as_str) == Some("assistant")
                    && m.get("tool_calls").is_some()
            })
            .count();
        let tool_response_count = messages
            .iter()
            .filter(|m| m.get("role").and_then(Value::as_str) == Some("tool"))
            .count();

        if tool_call_count > 0 && tool_response_count == 0 {
            log_to_file("ERROR: Tool calls found but NO tool responses!");
        } else if tool_call_count > 0 {
            log_to_file(&format!(
                "OK: {} tool calls with {} tool responses",
                tool_call_count, tool_response_count
            ));
        }

        // Log full payload for deep debugging
        if let Ok(payload_str) = serde_json::to_string_pretty(&payload) {
            log_to_file(&format!(
                "=== FULL REQUEST PAYLOAD ===\n{}\n================================",
                payload_str
            ));
        }

        let mut headers = build_conversation_headers(self.conversation_id);
        if let Some(subagent) = subagent_header(&self.session_source) {
            insert_header(&mut headers, "x-openai-subagent", &subagent);
        }

        Ok(ChatRequest {
            body: payload,
            headers,
        })
    }
}

fn push_tool_call_message(messages: &mut Vec<Value>, tool_call: Value, reasoning: Option<&str>) {
    // Chat Completions requires that tool calls are grouped into a single assistant message
    // (with `tool_calls: [...]`) followed by tool role responses.
    // Skip if this call_id is already present (prevent duplicate tool_calls in assistant messages)
    if let Some(call_id) = tool_call.get("id").and_then(Value::as_str) {
        if let Some(Value::Object(last_msg)) = messages.last() {
            if last_msg.get("role").and_then(Value::as_str) == Some("assistant") {
                if let Some(existing_calls) = last_msg.get("tool_calls").and_then(Value::as_array) {
                    if existing_calls
                        .iter()
                        .any(|tc| tc.get("id").and_then(Value::as_str) == Some(call_id))
                    {
                        return;
                    }
                }
            }
        }
    }

    if let Some(Value::Object(obj)) = messages.last_mut()
        && obj.get("role").and_then(Value::as_str) == Some("assistant")
        && obj.get("content").is_some_and(Value::is_null)
        && let Some(tool_calls) = obj.get_mut("tool_calls").and_then(Value::as_array_mut)
    {
        tool_calls.push(tool_call);
        if let Some(reasoning) = reasoning {
            if let Some(Value::String(existing)) = obj.get_mut("reasoning") {
                if !existing.is_empty() {
                    existing.push('\n');
                }
                existing.push_str(reasoning);
            } else {
                obj.insert(
                    "reasoning".to_string(),
                    Value::String(reasoning.to_string()),
                );
            }
        }
        return;
    }

    let mut msg = json!({
        "role": "assistant",
        "content": null,
        "tool_calls": [tool_call],
    });
    if let Some(reasoning) = reasoning
        && let Some(obj) = msg.as_object_mut()
    {
        obj.insert("reasoning".to_string(), json!(reasoning));
    }
    messages.push(msg);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::RetryConfig;
    use crate::provider::WireApi;
    use codex_protocol::models::FunctionCallOutputPayload;
    use codex_protocol::protocol::SessionSource;
    use codex_protocol::protocol::SubAgentSource;
    use http::HeaderValue;
    use pretty_assertions::assert_eq;
    use std::time::Duration;

    fn provider() -> Provider {
        Provider {
            name: "openai".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            query_params: None,
            wire: WireApi::Chat,
            headers: HeaderMap::new(),
            retry: RetryConfig {
                max_attempts: 1,
                base_delay: Duration::from_millis(10),
                retry_429: false,
                retry_5xx: true,
                retry_transport: true,
            },
            stream_idle_timeout: Duration::from_secs(1),
        }
    }

    #[test]
    fn attaches_conversation_and_subagent_headers() {
        let prompt_input = vec![ResponseItem::Message {
            id: None,
            role: "user".to_string(),
            content: vec![ContentItem::InputText {
                text: "hi".to_string(),
            }],
        }];
        let req = ChatRequestBuilder::new("gpt-test", "inst", &prompt_input, &[], "auto", true)
            .conversation_id(Some("conv-1".into()))
            .session_source(Some(SessionSource::SubAgent(SubAgentSource::Review)))
            .build(&provider())
            .expect("request");

        assert_eq!(
            req.headers.get("conversation_id"),
            Some(&HeaderValue::from_static("conv-1"))
        );
        assert_eq!(
            req.headers.get("session_id"),
            Some(&HeaderValue::from_static("conv-1"))
        );
        assert_eq!(
            req.headers.get("x-openai-subagent"),
            Some(&HeaderValue::from_static("review"))
        );
    }

    #[test]
    fn groups_consecutive_tool_calls_into_a_single_assistant_message() {
        let prompt_input = vec![
            ResponseItem::Message {
                id: None,
                role: "user".to_string(),
                content: vec![ContentItem::InputText {
                    text: "read these".to_string(),
                }],
            },
            ResponseItem::FunctionCall {
                id: None,
                name: "read_file".to_string(),
                arguments: r#"{"path":"a.txt"}"#.to_string(),
                call_id: "call-a".to_string(),
            },
            ResponseItem::FunctionCall {
                id: None,
                name: "read_file".to_string(),
                arguments: r#"{"path":"b.txt"}"#.to_string(),
                call_id: "call-b".to_string(),
            },
            ResponseItem::FunctionCall {
                id: None,
                name: "read_file".to_string(),
                arguments: r#"{"path":"c.txt"}"#.to_string(),
                call_id: "call-c".to_string(),
            },
            ResponseItem::FunctionCallOutput {
                call_id: "call-a".to_string(),
                output: FunctionCallOutputPayload {
                    content: "A".to_string(),
                    ..Default::default()
                },
            },
            ResponseItem::FunctionCallOutput {
                call_id: "call-b".to_string(),
                output: FunctionCallOutputPayload {
                    content: "B".to_string(),
                    ..Default::default()
                },
            },
            ResponseItem::FunctionCallOutput {
                call_id: "call-c".to_string(),
                output: FunctionCallOutputPayload {
                    content: "C".to_string(),
                    ..Default::default()
                },
            },
        ];

        let req = ChatRequestBuilder::new("gpt-test", "inst", &prompt_input, &[], "auto", true)
            .build(&provider())
            .expect("request");

        let messages = req
            .body
            .get("messages")
            .and_then(|v| v.as_array())
            .expect("messages array");
        // system + user + assistant(tool_calls=[...]) + 3 tool outputs
        assert_eq!(messages.len(), 6);

        assert_eq!(messages[0]["role"], "system");
        assert_eq!(messages[1]["role"], "user");

        let tool_calls_msg = &messages[2];
        assert_eq!(tool_calls_msg["role"], "assistant");
        assert_eq!(tool_calls_msg["content"], serde_json::Value::Null);
        let tool_calls = tool_calls_msg["tool_calls"]
            .as_array()
            .expect("tool_calls array");
        assert_eq!(tool_calls.len(), 3);
        assert_eq!(tool_calls[0]["id"], "call-a");
        assert_eq!(tool_calls[1]["id"], "call-b");
        assert_eq!(tool_calls[2]["id"], "call-c");

        assert_eq!(messages[3]["role"], "tool");
        assert_eq!(messages[3]["tool_call_id"], "call-a");
        assert_eq!(messages[4]["role"], "tool");
        assert_eq!(messages[4]["tool_call_id"], "call-b");
        assert_eq!(messages[5]["role"], "tool");
        assert_eq!(messages[5]["tool_call_id"], "call-c");
    }
}
