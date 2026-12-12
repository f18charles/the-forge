use super::{ChatRequest, LlmProvider, StreamChunk, ToolCallReq};
use async_trait::async_trait;
use forge_protocol::{ForgeError, ForgeResult};
use futures::stream::BoxStream;
use futures::StreamExt;
use serde_json::json;

pub struct OpenAiCompatProvider {
    base_url: String,
    api_key: String,
    client: reqwest::Client,
}

impl OpenAiCompatProvider {
    pub fn new(base_url: String, api_key: String) -> Self {
        Self {
            base_url,
            api_key,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl LlmProvider for OpenAiCompatProvider {
    async fn stream(
        &self,
        req: ChatRequest,
    ) -> ForgeResult<BoxStream<'static, ForgeResult<StreamChunk>>> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let body = json!({
            "model": req.model,
            "messages": req.messages,
            "tools": req.tools.iter().map(|t| json!({
                "type": "function",
                "function": { "name": t.name, "description": t.description, "parameters": t.schema }
            })).collect::<Vec<_>>(),
            "stream": true,
            "stream_options": { "include_usage": true },
            "max_tokens": req.max_tokens,
        });
        let mut builder = self.client.post(&url).json(&body);
        if !self.api_key.is_empty() {
            builder = builder.bearer_auth(&self.api_key);
        }
        let resp = builder
            .send()
            .await
            .map_err(|e| ForgeError::provider(format!("request failed: {e}")))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            // Never include the key in the error.
            let excerpt: String = body.chars().take(300).collect();
            return Err(ForgeError::provider(format!("HTTP {status}: {excerpt}")));
        }
        // Accumulators for tool calls by index.
        let state = OpenAiStreamState {
            buf: String::new(),
            tool_acc: std::collections::BTreeMap::new(),
            usage_emitted: false,
        };
        let byte_stream = resp.bytes_stream();
        let s = futures::stream::unfold(
            (byte_stream, state),
            |(mut bs, mut st)| async move {
                loop {
                    // Try to produce a chunk from the buffer first.
                    if let Some(chunk) = st.next_chunk() {
                        return Some((Ok(chunk), (bs, st)));
                    }
                    match bs.next().await {
                        Some(Ok(bytes)) => {
                            st.buf.push_str(&String::from_utf8_lossy(&bytes));
                        }
                        Some(Err(e)) => {
                            return Some((Err(ForgeError::provider(format!("stream: {e}"))), (bs, st)))
                        }
                        None => {
                            if !st.usage_emitted {
                                st.usage_emitted = true;
                                if let Some(u) = st.final_usage.take() {
                                    return Some((Ok(u), (bs, st)));
                                }
                            }
                            // Flush any pending tool calls.
                            if let Some(tc) = st.flush_tool() {
                                return Some((Ok(tc), (bs, st)));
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

struct OpenAiStreamState {
    buf: String,
    tool_acc: std::collections::BTreeMap<usize, ToolCallReq>,
    usage_emitted: bool,
}

impl OpenAiStreamState {
    fn next_chunk(&mut self) -> Option<StreamChunk> {
        loop {
            let nl = self.buf.find('\n')?;
            let line = self.buf[..nl].to_string();
            self.buf.drain(..=nl);
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if !line.starts_with("data:") {
                continue;
            }
            let data = line["data:".len()..].trim();
            if data == "[DONE]" {
                return Some(StreamChunk::Done);
            }
            let v: serde_json::Value = match serde_json::from_str(data) {
                Ok(v) => v,
                Err(_) => continue,
            };
            if let Some(choices) = v.get("choices").and_then(|c| c.as_array()) {
                for c in choices {
                    if let Some(delta) = c.get("delta") {
                        if let Some(text) = delta.get("content").and_then(|t| t.as_str()) {
                            if !text.is_empty() {
                                return Some(StreamChunk::Text(text.to_string()));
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
                        if fr != "null" && !fr.is_empty() {
                            if let Some(tc) = self.flush_tool() {
                                return Some(tc);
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
                return Some(StreamChunk::Usage { input, cache_hit, output });
            }
        }
    }

    fn flush_tool(&mut self) -> Option<StreamChunk> {
        let idx = *self.tool_acc.keys().next()?;
        let mut tc = self.tool_acc.remove(&idx)?;
        // Normalize args: string -> JSON.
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