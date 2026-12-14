//! LLM providers: OpenAI-compatible (DeepSeek/OpenAI/Ollama) and Anthropic.
//! Providers are chosen by data (`ProviderConfig`), never by a closed enum.

pub mod anthropic;
pub mod diagnostics;
pub mod openai_compat;

use forge_protocol::{ForgeError, ForgeResult, ProviderConfig, ProviderKind, ReasoningLevel};
use futures::stream::BoxStream;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// One initial request plus up to three retries.
const MAX_ATTEMPTS: u32 = 4;

pub use anthropic::AnthropicProvider;
pub use openai_compat::OpenAiCompatProvider;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub tool_calls: Vec<ToolCallReq>,
    #[serde(default)]
    pub tool_call_id: Option<String>,
    /// Chain-of-thought returned by thinking models. Must be echoed back on
    /// later requests that carry tools (DeepSeek returns 400 otherwise).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallReq {
    pub id: String,
    pub name: String,
    pub args: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub schema: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<ToolSpec>,
    pub max_tokens: u32,
    pub reasoning: ReasoningLevel,
    /// Set by the runner so a cancel aborts retry sleeps promptly.
    #[serde(skip)]
    pub cancel: Option<Arc<AtomicBool>>,
}

#[derive(Debug, Clone)]
pub enum StreamChunk {
    Text(String),
    Reasoning(String),
    ToolCall(ToolCallReq),
    Usage {
        input: u64,
        cache_hit: u64,
        output: u64,
    },
    Done,
}

#[async_trait::async_trait]
pub trait LlmProvider: Send + Sync {
    async fn stream(
        &self,
        req: ChatRequest,
    ) -> ForgeResult<BoxStream<'static, ForgeResult<StreamChunk>>>;
}

/// Build a provider from its registry entry. Local providers may omit the key.
pub fn build_provider(
    cfg: &ProviderConfig,
    api_key: Option<String>,
    supports_reasoning: bool,
) -> ForgeResult<Arc<dyn LlmProvider>> {
    match cfg.kind {
        ProviderKind::Anthropic => {
            let key = api_key
                .filter(|k| !k.is_empty())
                .ok_or_else(|| ForgeError::provider(format!("{} requires an API key", cfg.name)))?;
            let _ = supports_reasoning;
            Ok(Arc::new(AnthropicProvider::new(
                cfg.base_url.clone(),
                key,
                cfg.headers.clone(),
            )))
        }
        ProviderKind::OpenAi => Ok(Arc::new(OpenAiCompatProvider::new(
            cfg.base_url.clone(),
            api_key.unwrap_or_default(),
            cfg.headers.clone(),
            supports_reasoning,
        ))),
    }
}

/// Shared HTTP client policy: bounded connect, long streaming reads, rustls.
pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .read_timeout(std::time::Duration::from_secs(60))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

/// Exponential backoff with jitter, in milliseconds.
pub fn backoff(attempt: u32) -> Duration {
    let base = 500u64.saturating_mul(1u64 << attempt.min(5));
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    Duration::from_millis(base + nanos % 250)
}

pub fn retry_after(resp: &reqwest::Response) -> Option<Duration> {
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

fn cancelled(cancel: &Option<Arc<AtomicBool>>) -> bool {
    cancel
        .as_ref()
        .map(|c| c.load(Ordering::Relaxed))
        .unwrap_or(false)
}

/// Sleep in short slices so a cancelled session stops promptly.
async fn sleep_or_cancel(total: Duration, cancel: &Option<Arc<AtomicBool>>) -> ForgeResult<()> {
    let mut remaining = total;
    while !remaining.is_zero() {
        if cancelled(cancel) {
            return Err(ForgeError::provider("cancelled"));
        }
        let step = remaining.min(Duration::from_millis(100));
        tokio::time::sleep(step).await;
        remaining = remaining.saturating_sub(step);
    }
    if cancelled(cancel) {
        return Err(ForgeError::provider("cancelled"));
    }
    Ok(())
}

/// Retry network errors, 429 and 5xx with backoff; honor `Retry-After`.
/// Other 4xx are returned immediately. Shared by both provider kinds.
pub async fn send_with_retry<F>(
    make: F,
    cancel: &Option<Arc<AtomicBool>>,
) -> ForgeResult<reqwest::Response>
where
    F: Fn() -> reqwest::RequestBuilder,
{
    let mut attempt = 0u32;
    loop {
        if cancelled(cancel) {
            return Err(ForgeError::provider("cancelled"));
        }
        match make().send().await {
            Ok(resp) => {
                let status = resp.status();
                if status.is_success() {
                    return Ok(resp);
                }
                let retryable = status.as_u16() == 429 || status.is_server_error();
                if retryable && attempt + 1 < MAX_ATTEMPTS {
                    let wait = retry_after(&resp).unwrap_or_else(|| backoff(attempt));
                    attempt += 1;
                    sleep_or_cancel(wait, cancel).await?;
                    continue;
                }
                let text = resp.text().await.unwrap_or_default();
                // Never include the key in the error.
                let excerpt: String = text.chars().take(300).collect();
                return Err(ForgeError::provider(format!("HTTP {status}: {excerpt}")));
            }
            Err(e) => {
                let retryable = e.is_timeout() || e.is_connect();
                if retryable && attempt + 1 < MAX_ATTEMPTS {
                    attempt += 1;
                    sleep_or_cancel(backoff(attempt), cancel).await?;
                    continue;
                }
                return Err(ForgeError::provider(format!("request failed: {e}")));
            }
        }
    }
}
