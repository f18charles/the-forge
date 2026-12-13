use super::{ChatRequest, LlmProvider, StreamChunk, ToolCallReq};
use async_trait::async_trait;
use forge_protocol::{ForgeError, ForgeResult};
use futures::stream::BoxStream;
use futures::StreamExt;
use serde_json::json;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// One initial request plus up to three retries.
const MAX_ATTEMPTS: u32 = 4;

pub struct OpenAiCompatProvider {
    base_url: String,
    api_key: String,
    headers: std::collections::BTreeMap<String, String>,
    client: reqwest::Client,
}

impl OpenAiCompatProvider {
    pub fn new(
        base_url: String,
        api_key: String,
        headers: std::collections::BTreeMap<String, String>,
    ) -> Self {
        Self { base_url, api_key, headers, client: super::http_client() }
    }

    /// Retry network errors, 429 and 5xx with backoff; honor `Retry-After`.
    /// Other 4xx are returned immediately.
    async fn send_with_retry(
        &self,
        url: &str,
        body: &serde_json::Value,
    ) -> ForgeResult<reqwest::Response> {
        let mut attempt = 0u32;
        loop {
            let mut builder = self
                .client
                .post(url)
                .header("Accept", "text/event-stream")
                .json(body);
            for (name, value) in &self.headers {
                builder = builder.header(name.as_str(), value.as_str());
            }
            if !self.api_key.is_empty() {
                builder = builder.bearer_auth(&self.api_key);
            }
            match builder.send().await {
                Ok(resp) => {
                    let status = resp.status();
                    if status.is_success() {
                        return Ok(resp);
                    }
                    let retryable = status.as_u16() == 429 || status.is_server_error();
                    if retryable && attempt + 1 < MAX_ATTEMPTS {
                        let wait = retry_after(&resp).unwrap_or_else(|| backoff(attempt));
                        attempt += 1;
                        tokio::time::sleep(wait).await;
                        continue;
                    }
                    let text = resp.text().await.unwrap_or_default();
                    // Never include the key in the error.
                    let excerpt: String = text.chars().take(300).collect();
                    return Err(ForgeError::provider(format!("HTTP {status}: {excerpt}")));
                }
                Err(e) => {
                    let retryable = e.is_timeout() || e.is_connect() || e.is_request();
                    if retryable && attempt + 1 < MAX_ATTEMPTS {
                        attempt += 1;
                        tokio::time::sleep(backoff(attempt)).await;
                        continue;
                    }
                    return Err(ForgeError::provider(format!("request failed: {e}")));
                }
            }
        }
    }
}

fn retry_after(resp: &reqwest::Response) -> Option<Duration> {
    let secs = resp
        .headers()
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()?;
    Some(Duration::from_secs(secs.min(60)))
}

fn backoff(attempt: u32) -> Duration {
    let base = 500u64.saturating_mul(1u64 << attempt.min(5));
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    Duration::from_millis(base + nanos % 250)
}

#[async_trait]
impl LlmProvider for OpenAiCompatProvider {
    async fn stream(
        &self,
        req: ChatRequest,
    ) -> ForgeResult<BoxStream<'static, ForgeResult<StreamChunk>>> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let mut body = json!({
            "model": req.model,
            "messages": to_openai_messages(&req.messages),
            "tools": req.tools.iter().map(|t| json!({
                "type": "function",
                "function": { "name": t.name, "description": t.description, "parameters": t.schema }
            })).collect::<Vec<_>>(),
            "stream": true,
            "stream_options": { "include_usage": true },
            "max_tokens": req.max_tokens,
        });
        if let (Some(obj), serde_json::Value::Object(extra)) =
            (body.as_object_mut(), thinking_params(req.reasoning))
        {
            for (key, value) in extra {
                obj.insert(key, value);
            }
        }
        let resp = self.send_with_retry(&url, &body).await?;
        let byte_stream = resp.bytes_stream();
        let state = OpenAiStreamState::default();
        let s = futures::stream::unfold(
            (byte_stream, state),
            |(mut bs, mut st)| async move {
                loop {
                    if let Some(chunk) = st.next_chunk() {
                        return Some((chunk, (bs, st)));
                    }
                    match bs.next().await {
                        Some(Ok(bytes)) => st.buf.push_str(&String::from_utf8_lossy(&bytes)),
                        Some(Err(e)) => {
                            return Some((Err(ForgeError::provider(format!("stream: {e}"))), (bs, st)))
                        }
                        None => {
                            st.ended = true;
                            if let Some(chunk) = st.next_chunk() {
                                return Some((chunk, (bs, st)));
                            }
                            return None;
                        }
                    }
                }
            },
        );
        Ok(Box::pin(s))
    }
}

#[derive(Default)]
struct OpenAiStreamState {
    buf: String,
    tool_acc: std::collections::BTreeMap<usize, ToolCallReq>,
    ended: bool,
    done_sent: bool,
}

impl OpenAiStreamState {
    fn next_chunk(&mut self) -> Option<ForgeResult<StreamChunk>> {
        loop {
            let Some(nl) = self.buf.find('\n') else {
                return if self.ended { self.finish() } else { None };
            };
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
            if data == "[DONE]" {
                self.ended = true;
                return self.finish();
            }
            let v: serde_json::Value = match serde_json::from_str(data) {
                Ok(v) => v,
                Err(_) => continue,
            };
            if let Some(choices) = v.get("choices").and_then(|c| c.as_array()) {
                for c in choices {
                    if let Some(delta) = c.get("delta") {
                        if let Some(rc) = delta.get("reasoning_content").and_then(|t| t.as_str()) {
                            if !rc.is_empty() {
                                return Some(Ok(StreamChunk::Reasoning(rc.to_string())));
                            }
                        }
                        if let Some(text) = delta.get("content").and_then(|t| t.as_str()) {
                            if !text.is_empty() {
                                return Some(Ok(StreamChunk::Text(text.to_string())));
                            }
                        }
                        if let Some(tcs) = delta.get("tool_calls").and_then(|t| t.as_array()) {
                            for tc in tcs {
                                let idx = tc
                                    .get("index")
                                    .and_then(|i| i.as_u64())
                                    .unwrap_or(0) as usize;
                                let entry = self.tool_acc.entry(idx).or_insert_with(|| ToolCallReq {
                                    id: String::new(),
                                    name: String::new(),
                                    args: serde_json::Value::Null,
                                });
                                if let Some(id) = tc.get("id").and_then(|s| s.as_str()) {
                                    entry.id = id.to_string();
                                }
                                if let Some(f) = tc.get("function") {
                                    if let Some(n) = f.get("name").and_then(|s| s.as_str()) {
                                        entry.name = n.to_string();
                                    }
                                    if let Some(a) = f.get("arguments").and_then(|s| s.as_str()) {
                                        let cur = match &entry.args {
                                            serde_json::Value::String(s) => s.clone(),
                                            serde_json::Value::Null => String::new(),
                                            other => other.to_string(),
                                        };
                                        entry.args = serde_json::Value::String(cur + a);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(fr) = c.get("finish_reason").and_then(|f| f.as_str()) {
                        if fr == "length" {
                            return Some(Err(ForgeError::provider(
                                "finish_reason: length — the reply hit max_tokens; raise the limit or shorten the task",
                            )));
                        }
                        if fr != "null" && !fr.is_empty() {
                            if let Some(tc) = self.flush_tool() {
                                return Some(Ok(tc));
                            }
                        }
                    }
                }
            }
            if let Some(usage) = v.get("usage") {
                let input = usage.get("prompt_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
                let output = usage.get("completion_tokens").and_then(|x| x.as_u64()).unwrap_or(0);
                let cache_hit = usage
                    .get("prompt_cache_hit_tokens")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0);
                return Some(Ok(StreamChunk::Usage { input, cache_hit, output }));
            }
        }
    }

    /// Flush every pending tool call, then emit `Done` exactly once.
    fn finish(&mut self) -> Option<ForgeResult<StreamChunk>> {
        if let Some(tc) = self.flush_tool() {
            return Some(Ok(tc));
        }
        if !self.done_sent {
            self.done_sent = true;
            return Some(Ok(StreamChunk::Done));
        }
        None
    }

    fn flush_tool(&mut self) -> Option<StreamChunk> {
        let idx = *self.tool_acc.keys().next()?;
        let mut tc = self.tool_acc.remove(&idx)?;
        if let serde_json::Value::String(s) = &tc.args {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(s) {
                tc.args = parsed;
            } else {
                tc.args = serde_json::json!({});
            }
        }
        Some(StreamChunk::ToolCall(tc))
    }
}

/// Convert internal messages to the exact OpenAI chat-completion wire format:
/// assistant tool calls as `{id, type:"function", function:{name, arguments}}`,
/// tool results as `role:"tool"`, and no empty `tool_calls` arrays.
pub fn to_openai_messages(msgs: &[super::ChatMessage]) -> Vec<serde_json::Value> {
    use serde_json::{json, Map, Value};
    msgs.iter()
        .map(|m| {
            let mut obj = Map::new();
            obj.insert("role".to_string(), json!(m.role));
            match m.role.as_str() {
                "assistant" => {
                    obj.insert(
                        "content".to_string(),
                        if m.content.is_empty() && !m.tool_calls.is_empty() {
                            Value::Null
                        } else {
                            json!(m.content)
                        },
                    );
                    if let Some(reasoning) = &m.reasoning_content {
                        obj.insert("reasoning_content".to_string(), json!(reasoning));
                    }
                    if !m.tool_calls.is_empty() {
                        obj.insert(
                            "tool_calls".to_string(),
                            json!(m
                                .tool_calls
                                .iter()
                                .map(|tc| json!({
                                    "id": tc.id,
                                    "type": "function",
                                    "function": {
                                        "name": tc.name,
                                        "arguments": render_arguments(&tc.args)
                                    }
                                }))
                                .collect::<Vec<_>>()),
                        );
                    }
                }
                "tool" => {
                    if let Some(id) = &m.tool_call_id {
                        obj.insert("tool_call_id".to_string(), json!(id));
                    }
                    obj.insert("content".to_string(), json!(m.content));
                }
                _ => {
                    obj.insert("content".to_string(), json!(m.content));
                }
            }
            Value::Object(obj)
        })
        .collect()
}

fn render_arguments(args: &serde_json::Value) -> String {
    match args {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Body fields that enable or disable thinking for this request.
pub fn thinking_params(level: forge_protocol::ReasoningLevel) -> serde_json::Value {
    use forge_protocol::ReasoningLevel;
    match level {
        ReasoningLevel::Off => serde_json::json!({"thinking": {"type": "disabled"}}),
        ReasoningLevel::Low => {
            serde_json::json!({"thinking": {"type": "enabled"}, "reasoning_effort": "low"})
        }
        ReasoningLevel::High => {
            serde_json::json!({"thinking": {"type": "enabled"}, "reasoning_effort": "high"})
        }
        ReasoningLevel::Max => {
            serde_json::json!({"thinking": {"type": "enabled"}, "reasoning_effort": "max"})
        }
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

    fn history() -> Vec<ChatMessage> {
        vec![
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
        ]
    }

    #[test]
    fn golden_openai_wire_format() {
        let out = to_openai_messages(&history());
        assert_eq!(
            json!(out),
            json!([
                {"role": "system", "content": "You are Forge"},
                {"role": "user", "content": "hi"},
                {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [{
                        "id": "call_1",
                        "type": "function",
                        "function": {"name": "read_file", "arguments": "{\"path\":\"a.ts\"}"}
                    }]
                },
                {"role": "tool", "tool_call_id": "call_1", "content": "file body"},
                {"role": "assistant", "content": "done"}
            ])
        );
    }

    #[test]
    fn assistant_keeps_text_alongside_tool_calls() {
        let out = to_openai_messages(&[msg(
            "assistant",
            "let me look",
            vec![ToolCallReq { id: "c".into(), name: "n".into(), args: json!({}) }],
            None,
        )]);
        assert_eq!(out[0]["content"], json!("let me look"));
        assert_eq!(out[0]["tool_calls"][0]["function"]["arguments"], json!("{}"));
    }

    #[test]
    fn plain_messages_have_no_tool_keys() {
        let out = to_openai_messages(&[msg("user", "hi", vec![], None)]);
        assert_eq!(json!(out), json!([{"role": "user", "content": "hi"}]));
    }
    #[test]
    fn reasoning_content_is_echoed_on_assistant_messages() {
        let mut m = msg("assistant", "done", vec![], None);
        m.reasoning_content = Some("because".to_string());
        let out = to_openai_messages(&[m]);
        assert_eq!(out[0]["reasoning_content"], json!("because"));
    }

    #[test]
    fn thinking_params_follow_the_level() {
        use forge_protocol::ReasoningLevel;
        assert_eq!(
            thinking_params(ReasoningLevel::Off),
            json!({"thinking": {"type": "disabled"}})
        );
        for (level, effort) in [
            (ReasoningLevel::Low, "low"),
            (ReasoningLevel::High, "high"),
            (ReasoningLevel::Max, "max"),
        ] {
            assert_eq!(
                thinking_params(level),
                json!({"thinking": {"type": "enabled"}, "reasoning_effort": effort})
            );
        }
    }

    fn state_with(buf: &str) -> OpenAiStreamState {
        OpenAiStreamState { buf: buf.to_string(), ..Default::default() }
    }

    #[test]
    fn parses_reasoning_delta() {
        let mut st = state_with(
            "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"think\"}}]}\n\n",
        );
        match st.next_chunk() {
            Some(Ok(StreamChunk::Reasoning(t))) => assert_eq!(t, "think"),
            other => panic!("expected reasoning chunk, got {other:?}"),
        }
    }

    #[test]
    fn crlf_and_comments_are_tolerated() {
        let mut st = state_with(
            ": keep-alive\r\ndata:{\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\r\n\r\n",
        );
        match st.next_chunk() {
            Some(Ok(StreamChunk::Text(t))) => assert_eq!(t, "hi"),
            other => panic!("expected text chunk, got {other:?}"),
        }
    }

    #[test]
    fn finish_flushes_every_pending_tool_call() {
        let mut st = state_with(concat!(
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"a\",\"function\":{\"name\":\"one\",\"arguments\":\"{}\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":1,\"id\":\"b\",\"function\":{\"name\":\"two\",\"arguments\":\"{}\"}}]}}]}\n\n",
            "data: [DONE]\n\n"
        ));
        let mut tools = Vec::new();
        let mut done = false;
        while let Some(chunk) = st.next_chunk() {
            match chunk.unwrap() {
                StreamChunk::ToolCall(t) => tools.push(t.name),
                StreamChunk::Done => {
                    done = true;
                    break;
                }
                _ => {}
            }
        }
        assert_eq!(tools, ["one", "two"]);
        assert!(done);
        assert!(st.next_chunk().is_none(), "stream must end after Done");
    }

    #[test]
    fn length_finish_reason_is_an_error() {
        let mut st = state_with("data: {\"choices\":[{\"finish_reason\":\"length\"}]}\n\n");
        match st.next_chunk() {
            Some(Err(e)) => assert!(e.message.contains("max_tokens")),
            other => panic!("expected length error, got {other:?}"),
        }
    }

    #[test]
    fn backoff_grows_with_attempts() {
        assert!(backoff(0) >= Duration::from_millis(500));
        assert!(backoff(3) >= Duration::from_millis(4000));
    }

    #[test]
    fn events_split_across_chunks_are_reassembled() {
        let mut st = state_with("data: {\"choices\":[{\"delta\":{\"cont");
        assert!(st.next_chunk().is_none(), "partial line must wait");
        st.buf.push_str("ent\":\"hi\"}}]}\n\n");
        match st.next_chunk() {
            Some(Ok(StreamChunk::Text(t))) => assert_eq!(t, "hi"),
            other => panic!("expected text chunk, got {other:?}"),
        }
    }

}
