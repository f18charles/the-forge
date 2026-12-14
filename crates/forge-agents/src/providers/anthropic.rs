use super::{ChatRequest, LlmProvider, StreamChunk, ToolCallReq};
use async_trait::async_trait;
use forge_protocol::{ForgeError, ForgeResult};
use futures::stream::BoxStream;
use futures::StreamExt;
use serde_json::json;

pub struct AnthropicProvider {
    base_url: String,
    api_key: String,
    headers: std::collections::BTreeMap<String, String>,
    client: reqwest::Client,
}

impl AnthropicProvider {
    pub fn new(
        base_url: String,
        api_key: String,
        headers: std::collections::BTreeMap<String, String>,
    ) -> Self {
        let base_url = if base_url.is_empty() {
            "https://api.anthropic.com".to_string()
        } else {
            base_url
        };
        Self {
            base_url,
            api_key,
            headers,
            client: super::http_client(),
        }
    }
}

#[async_trait]
impl LlmProvider for AnthropicProvider {
    async fn stream(
        &self,
        req: ChatRequest,
    ) -> ForgeResult<BoxStream<'static, ForgeResult<StreamChunk>>> {
        let url = format!("{}/v1/messages", self.base_url.trim_end_matches('/'));
        let (system, messages) = to_anthropic_messages(&req.messages);
        let mut body = json!({
            "model": req.model,
            "messages": messages,
            "stream": true,
            "max_tokens": req.max_tokens,
        });
        if !req.tools.is_empty() {
            body["tools"] = json!(req
                .tools
                .iter()
                .map(|t| json!({
                    "name": t.name,
                    "description": t.description,
                    "input_schema": t.schema
                }))
                .collect::<Vec<_>>());
        }
        if let Some(system) = system {
            body["system"] = json!(system);
        }
        let cancel = req.cancel.clone();
        let resp = super::send_with_retry(
            || {
                let mut builder = self
                    .client
                    .post(&url)
                    .header("Accept", "text/event-stream")
                    .header("x-api-key", &self.api_key)
                    .header("anthropic-version", "2023-06-01")
                    .json(&body);
                for (name, value) in &self.headers {
                    builder = builder.header(name.as_str(), value.as_str());
                }
                builder
            },
            &cancel,
        )
        .await?;
        let st = AnthropicState::default();
        let byte_stream = resp.bytes_stream();
        let s = futures::stream::unfold((byte_stream, st), |(mut bs, mut st)| async move {
            loop {
                if let Some(c) = st.next_chunk() {
                    return Some((c, (bs, st)));
                }
                match bs.next().await {
                    Some(Ok(bytes)) => st.buf.push_str(&String::from_utf8_lossy(&bytes)),
                    Some(Err(e)) => {
                        return Some((Err(ForgeError::provider(format!("stream: {e}"))), (bs, st)))
                    }
                    None => return None,
                }
            }
        });
        Ok(Box::pin(s))
    }
}

#[derive(Default)]
struct AnthropicState {
    buf: String,
    current_tool: Option<PartialTool>,
    usage_input: u64,
    usage_output: u64,
    done: bool,
    pending_done: bool,
    truncated: bool,
}

#[derive(Default)]
struct PartialTool {
    id: String,
    name: String,
    json: String,
}

impl AnthropicState {
    fn next_chunk(&mut self) -> Option<ForgeResult<StreamChunk>> {
        loop {
            if self.pending_done {
                self.pending_done = false;
                return Some(Ok(StreamChunk::Done));
            }
            let nl = self.buf.find('\n')?;
            let line = self.buf[..nl].to_string();
            self.buf.drain(..=nl);
            let line = line.trim_end_matches('\r').trim();
            if line.is_empty() || line.starts_with(':') {
                continue;
            }
            let data = match line.strip_prefix("data:") {
                Some(d) => d.trim(),
                None => continue,
            };
            let v: serde_json::Value = match serde_json::from_str(data) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let ty = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
            match ty {
                "error" => {
                    let message = v
                        .get("error")
                        .and_then(|e| e.get("message"))
                        .and_then(|m| m.as_str())
                        .unwrap_or("stream error");
                    return Some(Err(ForgeError::provider(format!(
                        "HTTP 500: provider stream error: {message}"
                    ))));
                }
                "content_block_start" => {
                    if let Some(block) = v.get("content_block") {
                        if block.get("type").and_then(|t| t.as_str()) == Some("tool_use") {
                            self.current_tool = Some(PartialTool {
                                id: block
                                    .get("id")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                name: block
                                    .get("name")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                json: String::new(),
                            });
                        }
                    }
                }
                "content_block_delta" => {
                    if let Some(delta) = v.get("delta") {
                        let dt = delta.get("type").and_then(|t| t.as_str()).unwrap_or("");
                        if dt == "text_delta" {
                            if let Some(text) = delta.get("text").and_then(|t| t.as_str()) {
                                if !text.is_empty() {
                                    return Some(Ok(StreamChunk::Text(text.to_string())));
                                }
                            }
                        } else if dt == "input_json_delta" {
                            if let Some(p) = delta.get("partial_json").and_then(|t| t.as_str()) {
                                if let Some(t) = &mut self.current_tool {
                                    t.json.push_str(p);
                                }
                            }
                        }
                    }
                }
                "content_block_stop" => {
                    if let Some(t) = self.current_tool.take() {
                        let args = serde_json::from_str(&t.json).unwrap_or(serde_json::json!({}));
                        return Some(Ok(StreamChunk::ToolCall(ToolCallReq {
                            id: t.id,
                            name: t.name,
                            args,
                        })));
                    }
                }
                "message_delta" => {
                    if let Some(u) = v.get("usage") {
                        if let Some(o) = u.get("output_tokens").and_then(|x| x.as_u64()) {
                            self.usage_output = o;
                        }
                    }
                    if let Some(reason) = v
                        .get("delta")
                        .and_then(|d| d.get("stop_reason"))
                        .and_then(|r| r.as_str())
                    {
                        if reason == "max_tokens" && !self.truncated {
                            self.truncated = true;
                            return Some(Err(ForgeError::provider(
                                "max_tokens reached — the reply was cut off; raise the limit or shorten the task",
                            )));
                        }
                    }
                }
                "message_start" => {
                    if let Some(m) = v.get("message") {
                        if let Some(u) = m.get("usage") {
                            if let Some(i) = u.get("input_tokens").and_then(|x| x.as_u64()) {
                                self.usage_input = i;
                            }
                        }
                    }
                }
                "message_stop" => {
                    if !self.done {
                        self.done = true;
                        self.pending_done = true;
                        return Some(Ok(StreamChunk::Usage {
                            input: self.usage_input,
                            cache_hit: 0,
                            output: self.usage_output,
                        }));
                    }
                    return Some(Ok(StreamChunk::Done));
                }
                _ => {}
            }
        }
    }
}
/// Convert internal messages to Anthropic messages: system extracted to the
/// top level, tool calls as `tool_use` blocks, results as `tool_result` blocks.
pub fn to_anthropic_messages(
    msgs: &[super::ChatMessage],
) -> (Option<String>, Vec<serde_json::Value>) {
    use serde_json::json;

    let mut system: Vec<String> = Vec::new();
    let mut out: Vec<serde_json::Value> = Vec::new();
    let mut pending_results: Vec<serde_json::Value> = Vec::new();

    for m in msgs {
        if m.role == "tool" {
            pending_results.push(json!({
                "type": "tool_result",
                "tool_use_id": m.tool_call_id.clone().unwrap_or_default(),
                "content": m.content
            }));
            continue;
        }
        flush_tool_results(&mut out, &mut pending_results);
        match m.role.as_str() {
            "system" => {
                if !m.content.is_empty() {
                    system.push(m.content.clone());
                }
            }
            "user" => out.push(json!({"role": "user", "content": m.content})),
            "assistant" => {
                if m.tool_calls.is_empty() {
                    out.push(json!({"role": "assistant", "content": m.content}));
                } else {
                    let mut blocks = Vec::new();
                    if !m.content.is_empty() {
                        blocks.push(json!({"type": "text", "text": m.content}));
                    }
                    for tc in &m.tool_calls {
                        blocks.push(json!({
                            "type": "tool_use",
                            "id": tc.id,
                            "name": tc.name,
                            "input": tc.args
                        }));
                    }
                    out.push(json!({"role": "assistant", "content": blocks}));
                }
            }
            _ => {}
        }
    }
    flush_tool_results(&mut out, &mut pending_results);

    let system = if system.is_empty() {
        None
    } else {
        Some(system.join("\n"))
    };
    (system, out)
}

/// Anthropic requires alternating roles; consecutive tool results become one
/// user message with several `tool_result` blocks.
fn flush_tool_results(out: &mut Vec<serde_json::Value>, pending: &mut Vec<serde_json::Value>) {
    if !pending.is_empty() {
        out.push(serde_json::json!({
            "role": "user",
            "content": std::mem::take(pending)
        }));
    }
}

#[cfg(test)]
mod wire_format_tests {
    use super::*;
    use crate::providers::{ChatMessage, ToolCallReq};
    use serde_json::json;

    fn msg(
        role: &str,
        content: &str,
        tool_calls: Vec<ToolCallReq>,
        tool_call_id: Option<&str>,
    ) -> ChatMessage {
        ChatMessage {
            role: role.to_string(),
            content: content.to_string(),
            tool_calls,
            tool_call_id: tool_call_id.map(|s| s.to_string()),
            reasoning_content: None,
        }
    }

    #[test]
    fn golden_anthropic_wire_format() {
        let msgs = vec![
            msg("system", "You are Forge", vec![], None),
            msg("user", "hi", vec![], None),
            msg(
                "assistant",
                "",
                vec![ToolCallReq {
                    id: "call_1".into(),
                    name: "read_file".into(),
                    args: json!({"path": "a.ts"}),
                }],
                None,
            ),
            msg("tool", "file body", vec![], Some("call_1")),
            msg("assistant", "done", vec![], None),
        ];
        let (system, out) = to_anthropic_messages(&msgs);
        assert_eq!(system.as_deref(), Some("You are Forge"));
        assert_eq!(
            json!(out),
            json!([
                {"role": "user", "content": "hi"},
                {
                    "role": "assistant",
                    "content": [{
                        "type": "tool_use",
                        "id": "call_1",
                        "name": "read_file",
                        "input": {"path": "a.ts"}
                    }]
                },
                {
                    "role": "user",
                    "content": [{
                        "type": "tool_result",
                        "tool_use_id": "call_1",
                        "content": "file body"
                    }]
                },
                {"role": "assistant", "content": "done"}
            ])
        );
    }

    #[test]
    fn parallel_tool_results_merge_into_one_user_message() {
        let msgs = vec![
            msg(
                "assistant",
                "",
                vec![
                    ToolCallReq {
                        id: "a".into(),
                        name: "read_file".into(),
                        args: json!({"path": "x"}),
                    },
                    ToolCallReq {
                        id: "b".into(),
                        name: "read_file".into(),
                        args: json!({"path": "y"}),
                    },
                ],
                None,
            ),
            msg("tool", "x body", vec![], Some("a")),
            msg("tool", "y body", vec![], Some("b")),
        ];
        let (_, out) = to_anthropic_messages(&msgs);
        assert_eq!(out.len(), 2, "results must merge: {out:?}");
        assert_eq!(out[1]["role"], json!("user"));
        assert_eq!(out[1]["content"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn empty_system_is_omitted() {
        let (system, _) = to_anthropic_messages(&[msg("user", "hi", vec![], None)]);
        assert!(system.is_none());
    }
}
