//! LLM providers: OpenAI-compatible (DeepSeek/OpenAI/Ollama) and Anthropic.

pub mod anthropic;
pub mod openai_compat;

use forge_protocol::{ForgeError, ForgeResult, Settings};
use futures::stream::BoxStream;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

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
}

#[derive(Debug, Clone)]
pub enum StreamChunk {
    Text(String),
    ToolCall(ToolCallReq),
    Usage { input: u64, cache_hit: u64, output: u64 },
    Done,
}

#[async_trait::async_trait]
pub trait LlmProvider: Send + Sync {
    async fn stream(
        &self,
        req: ChatRequest,
    ) -> ForgeResult<BoxStream<'static, ForgeResult<StreamChunk>>>;
}

pub fn build_provider(s: &Settings, api_key: Option<String>) -> ForgeResult<Arc<dyn LlmProvider>> {
    match s.provider.as_str() {
        "anthropic" => {
            let key = api_key.ok_or_else(|| ForgeError::provider("anthropic requires an API key"))?;
            Ok(Arc::new(AnthropicProvider::new(s.base_url.clone(), key)))
        }
        "deepseek" | "openai" => {
            let key = api_key.ok_or_else(|| {
                ForgeError::provider(format!("{} requires an API key", s.provider))
            })?;
            Ok(Arc::new(OpenAiCompatProvider::new(s.base_url.clone(), key)))
        }
        "ollama" => Ok(Arc::new(OpenAiCompatProvider::new(
            s.base_url.clone(),
            api_key.unwrap_or_default(),
        ))),
        other => Err(ForgeError::provider(format!("unknown provider: {other}"))),
    }
}