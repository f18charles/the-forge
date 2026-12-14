//! Live check against the real DeepSeek API. Ignored by default: it needs a
//! real key and spends a few cents.
//!
//! Run:
//! ```text
//! $env:DEEPSEEK_API_KEY = "sk-..."
//! cargo test -p forge-agents --test live_deepseek -- --ignored --nocapture
//! ```

use forge_agents::providers::{build_provider, ChatMessage, ChatRequest, StreamChunk, ToolSpec};
use forge_protocol::{ProviderConfig, ProviderKind, ReasoningLevel};
use futures::StreamExt;
use std::collections::BTreeMap;

fn config() -> ProviderConfig {
    ProviderConfig {
        id: "deepseek".into(),
        name: "DeepSeek".into(),
        kind: ProviderKind::OpenAi,
        base_url: "https://api.deepseek.com".into(),
        headers: BTreeMap::new(),
        models: vec![],
        api_key_set: true,
    }
}

fn request(reasoning: ReasoningLevel) -> ChatRequest {
    ChatRequest {
        model: "deepseek-flash".into(),
        messages: vec![ChatMessage {
            role: "user".into(),
            content: "Reply with the single word: ok".into(),
            tool_calls: vec![],
            tool_call_id: None,
            reasoning_content: None,
        }],
        tools: vec![ToolSpec {
            name: "read_file".into(),
            description: "Read a file".into(),
            schema: serde_json::json!({
                "type": "object",
                "properties": { "path": { "type": "string" } },
                "required": ["path"]
            }),
        }],
        max_tokens: 32,
        reasoning,
        cancel: None,
    }
}

async fn run(reasoning: ReasoningLevel) {
    let key = std::env::var("DEEPSEEK_API_KEY").expect("DEEPSEEK_API_KEY is required");
    let provider = build_provider(&config(), Some(key), true).unwrap();
    let mut stream = provider
        .stream(request(reasoning))
        .await
        .expect("request ok");
    let mut text = String::new();
    let mut reasoning_seen = false;
    while let Some(chunk) = stream.next().await {
        match chunk.expect("chunk ok") {
            StreamChunk::Text(t) => text.push_str(&t),
            StreamChunk::Reasoning(_) => reasoning_seen = true,
            StreamChunk::Usage { input, output, .. } => {
                println!("usage: input={input} output={output}");
            }
            StreamChunk::ToolCall(tc) => println!("tool call: {}", tc.name),
            StreamChunk::Done => break,
        }
    }
    println!("reasoning={reasoning:?} reasoning_seen={reasoning_seen} text={text:?}");
    assert!(!text.trim().is_empty(), "the model must answer something");
}

#[tokio::test]
#[ignore = "needs DEEPSEEK_API_KEY and spends real money"]
async fn live_deepseek_flash_without_reasoning() {
    run(ReasoningLevel::Off).await;
}

#[tokio::test]
#[ignore = "needs DEEPSEEK_API_KEY and spends real money"]
async fn live_deepseek_flash_with_high_reasoning() {
    run(ReasoningLevel::High).await;
}
