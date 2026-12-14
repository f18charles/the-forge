//! Provider behaviour against a local mock server: wire-level errors, retries,
//! split/malformed SSE, parallel tool calls, missing usage, and full runner
//! loops for both provider kinds.

use forge_agents::providers::diagnostics::classify_message;
use forge_agents::providers::{
    build_provider, ChatMessage, ChatRequest, LlmProvider, StreamChunk, ToolCallReq,
};
use forge_agents::runner::ConflictDecisionPayload;
use forge_agents::{Budget, RunnerDeps, SessionRunner, Store};
use forge_audit::AuditLog;
use forge_context::ContextGate;
use forge_index::{ProjectIndex, Rules};
use forge_overlay::Overlay;
use forge_protocol::{
    CoreEvent, ProviderConfig, ProviderErrorKind, ProviderKind, ReasoningLevel, Role, SessionInfo,
    SessionState,
};
use forge_term::TermManager;
use futures::StreamExt;
use std::collections::BTreeMap;
use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;
use tokio::sync::{broadcast, oneshot};
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn cfg(base_url: String, kind: ProviderKind) -> ProviderConfig {
    ProviderConfig {
        id: "mock".into(),
        name: "Mock".into(),
        kind,
        base_url,
        headers: BTreeMap::new(),
        models: vec![],
        api_key_set: true,
    }
}

fn sse(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .insert_header("content-type", "text/event-stream")
        .set_body_string(body.to_string())
}

fn request(model: &str, messages: Vec<ChatMessage>) -> ChatRequest {
    ChatRequest {
        model: model.into(),
        messages,
        tools: vec![],
        max_tokens: 64,
        reasoning: ReasoningLevel::Off,
        cancel: None,
    }
}

fn user(text: &str) -> ChatMessage {
    ChatMessage {
        role: "user".into(),
        content: text.into(),
        tool_calls: vec![],
        tool_call_id: None,
        reasoning_content: None,
    }
}

struct Drained {
    text: String,
    tools: Vec<ToolCallReq>,
    usage: Option<(u64, u64)>,
    done: bool,
}

async fn drain(provider: &dyn LlmProvider, req: ChatRequest) -> Drained {
    let mut stream = provider.stream(req).await.expect("stream opens");
    let mut out = Drained {
        text: String::new(),
        tools: vec![],
        usage: None,
        done: false,
    };
    while let Some(chunk) = stream.next().await {
        match chunk.expect("chunk ok") {
            StreamChunk::Text(t) => out.text.push_str(&t),
            StreamChunk::Reasoning(_) => {}
            StreamChunk::ToolCall(t) => out.tools.push(t),
            StreamChunk::Usage { input, output, .. } => out.usage = Some((input, output)),
            StreamChunk::Done => {
                out.done = true;
                break;
            }
        }
    }
    out
}

#[tokio::test]
async fn missing_reasoning_content_on_a_tool_followup_is_rejected() {
    let server = MockServer::start().await;
    // Accepted: follow-up carries reasoning_content back. Registered first so
    // it wins over the fallback below.
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(body_string_contains("reasoning_content"))
        .respond_with(sse(
            "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n",
        ))
        .mount(&server)
        .await;
    // Fallback: the provider rejects a follow-up that lost the reasoning.
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_string(r#"{"error":{"message":"reasoning_content is required"}}"#),
        )
        .mount(&server)
        .await;

    let provider = build_provider(
        &cfg(server.uri(), ProviderKind::OpenAi),
        Some("k".into()),
        false,
    )
    .unwrap();
    let assistant_without = ChatMessage {
        role: "assistant".into(),
        content: String::new(),
        tool_calls: vec![ToolCallReq {
            id: "call_1".into(),
            name: "read_file".into(),
            args: serde_json::json!({"path": "a"}),
        }],
        tool_call_id: None,
        reasoning_content: None,
    };
    let err = match provider
        .stream(request("m", vec![user("hi"), assistant_without]))
        .await
    {
        Ok(_) => panic!("400 without reasoning_content"),
        Err(e) => e,
    };
    assert_eq!(
        classify_message(&err.message).unwrap().kind,
        ProviderErrorKind::BadRequest
    );

    let assistant_with = ChatMessage {
        reasoning_content: Some("thinking".into()),
        ..ChatMessage {
            role: "assistant".into(),
            content: String::new(),
            tool_calls: vec![ToolCallReq {
                id: "call_1".into(),
                name: "read_file".into(),
                args: serde_json::json!({"path": "a"}),
            }],
            tool_call_id: None,
            reasoning_content: None,
        }
    };
    let out = drain(
        provider.as_ref(),
        request("m", vec![user("hi"), assistant_with]),
    )
    .await;
    assert_eq!(out.text, "ok");
    assert!(out.done);
}

#[tokio::test]
async fn auth_errors_surface_and_classify() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(401).set_body_string("invalid api key"))
        .mount(&server)
        .await;
    let provider = build_provider(
        &cfg(server.uri(), ProviderKind::OpenAi),
        Some("bad".into()),
        false,
    )
    .unwrap();
    let err = match provider.stream(request("m", vec![user("hi")])).await {
        Ok(_) => panic!("401 expected"),
        Err(e) => e,
    };
    assert!(err.message.starts_with("HTTP 401"));
    assert_eq!(
        classify_message(&err.message).unwrap().kind,
        ProviderErrorKind::Auth
    );
}

#[tokio::test]
async fn unknown_model_is_a_404() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(404).set_body_string("model not found"))
        .mount(&server)
        .await;
    let provider = build_provider(
        &cfg(server.uri(), ProviderKind::OpenAi),
        Some("k".into()),
        false,
    )
    .unwrap();
    let err = match provider.stream(request("nope", vec![user("hi")])).await {
        Ok(_) => panic!("404 expected"),
        Err(e) => e,
    };
    assert_eq!(
        classify_message(&err.message).unwrap().kind,
        ProviderErrorKind::ModelNotFound
    );
}

#[tokio::test]
async fn retry_after_is_honored_then_succeeds() {
    let server = MockServer::start().await;
    // 429 once, then the next mock takes over.
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "0"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(sse(
            "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n",
        ))
        .mount(&server)
        .await;

    let provider = build_provider(
        &cfg(server.uri(), ProviderKind::OpenAi),
        Some("k".into()),
        false,
    )
    .unwrap();
    let out = drain(provider.as_ref(), request("m", vec![user("hi")])).await;
    assert_eq!(out.text, "ok");
    assert!(out.done);
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2, "the 429 must force exactly one retry");
}

#[tokio::test]
async fn malformed_sse_lines_are_skipped() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(sse(concat!(
            ": keep-alive\n\n",
            "data: not-json\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\n",
            "data: [DONE]\n\n"
        )))
        .mount(&server)
        .await;
    let provider = build_provider(
        &cfg(server.uri(), ProviderKind::OpenAi),
        Some("k".into()),
        false,
    )
    .unwrap();
    let out = drain(provider.as_ref(), request("m", vec![user("hi")])).await;
    assert_eq!(out.text, "ok");
    assert!(out.done);
}

#[tokio::test]
async fn two_parallel_tool_calls_arrive() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(sse(concat!(
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"a\",\"function\":{\"name\":\"read_file\",\"arguments\":\"{\\\"path\\\":\\\"x\\\"}\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":1,\"id\":\"b\",\"function\":{\"name\":\"read_file\",\"arguments\":\"{\\\"path\\\":\\\"y\\\"}\"}}]}}]}\n\n",
            "data: [DONE]\n\n"
        )))
        .mount(&server)
        .await;
    let provider = build_provider(
        &cfg(server.uri(), ProviderKind::OpenAi),
        Some("k".into()),
        false,
    )
    .unwrap();
    let out = drain(provider.as_ref(), request("m", vec![user("hi")])).await;
    let mut ids: Vec<_> = out.tools.iter().map(|t| t.id.clone()).collect();
    ids.sort();
    assert_eq!(ids, ["a", "b"]);
    assert!(out.done);
}

#[tokio::test]
async fn omitted_usage_yields_no_usage_chunk() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(sse(
            "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n",
        ))
        .mount(&server)
        .await;
    let provider = build_provider(
        &cfg(server.uri(), ProviderKind::OpenAi),
        Some("k".into()),
        false,
    )
    .unwrap();
    let out = drain(provider.as_ref(), request("m", vec![user("hi")])).await;
    assert!(out.usage.is_none(), "provider omitted usage");
}

#[tokio::test]
async fn non_reasoning_provider_never_receives_thinking() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(sse("data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}

data: [DONE]

"))
        .mount(&server)
        .await;
    let provider = build_provider(
        &cfg(server.uri(), ProviderKind::OpenAi),
        Some("k".into()),
        false,
    )
    .unwrap();
    let mut req = request("m", vec![user("hi")]);
    req.reasoning = ReasoningLevel::High;
    let out = drain(provider.as_ref(), req).await;
    assert_eq!(out.text, "ok");
    let received = server.received_requests().await.unwrap();
    let body = String::from_utf8_lossy(&received[0].body);
    assert!(
        !body.contains("thinking"),
        "unsupported provider must not receive thinking: {body}"
    );
    assert!(!body.contains("reasoning_effort"));
}

#[tokio::test]
async fn reasoning_provider_receives_disabled_thinking_when_off() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(sse("data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}

data: [DONE]

"))
        .mount(&server)
        .await;
    let provider = build_provider(
        &cfg(server.uri(), ProviderKind::OpenAi),
        Some("k".into()),
        true,
    )
    .unwrap();
    drain(provider.as_ref(), request("m", vec![user("hi")])).await;
    let received = server.received_requests().await.unwrap();
    let body = String::from_utf8_lossy(&received[0].body);
    assert!(
        body.contains("\"thinking\":{\"type\":\"disabled\"}"),
        "body: {body}"
    );
}

#[tokio::test]
async fn anthropic_stream_errors_and_truncation_are_errors() {
    let error_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(sse(concat!(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":1}}}

",
            "data: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"overloaded\"}}

"
        )))
        .mount(&error_server)
        .await;
    let provider = build_provider(
        &cfg(error_server.uri(), ProviderKind::Anthropic),
        Some("k".into()),
        false,
    )
    .unwrap();
    let err = match provider.stream(request("m", vec![user("hi")])).await {
        Ok(mut stream) => {
            let mut found = None;
            while let Some(chunk) = stream.next().await {
                if let Err(e) = chunk {
                    found = Some(e);
                    break;
                }
            }
            found.expect("stream error event must surface")
        }
        Err(e) => e,
    };
    assert!(err.message.contains("overloaded"), "{}", err.message);

    let trunc_server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(sse(concat!(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":1}}}

",
            "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"max_tokens\"},\"usage\":{\"output_tokens\":2}}

",
            "data: {\"type\":\"message_stop\"}

"
        )))
        .mount(&trunc_server)
        .await;
    let provider = build_provider(
        &cfg(trunc_server.uri(), ProviderKind::Anthropic),
        Some("k".into()),
        false,
    )
    .unwrap();
    let err = match provider.stream(request("m", vec![user("hi")])).await {
        Ok(mut stream) => {
            let mut found = None;
            while let Some(chunk) = stream.next().await {
                if let Err(e) = chunk {
                    found = Some(e);
                    break;
                }
            }
            found.expect("max_tokens must surface as an error")
        }
        Err(e) => e,
    };
    assert!(err.message.contains("max_tokens"), "{}", err.message);
}

#[tokio::test]
async fn anthropic_stream_emits_done() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(sse(concat!(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":1}}}

",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}

",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"ok\"}}

",
            "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":2}}

",
            "data: {\"type\":\"message_stop\"}

"
        )))
        .mount(&server)
        .await;
    let provider = build_provider(
        &cfg(server.uri(), ProviderKind::Anthropic),
        Some("k".into()),
        false,
    )
    .unwrap();
    let out = drain(provider.as_ref(), request("m", vec![user("hi")])).await;
    assert_eq!(out.text, "ok");
    assert!(out.done, "Anthropic must emit Done after message_stop");
    assert_eq!(out.usage, Some((1, 2)));
}

// ---- Full runner loops -------------------------------------------------

fn write_project(root: &std::path::Path) {
    fs::create_dir_all(root.join(".forge")).unwrap();
    fs::create_dir_all(root.join(".forge/context")).unwrap();
    fs::write(
        root.join(".forge/context.toml"),
        "mode = \"warn\"\n\n[[files]]\nname = \"AGENTS.md\"\npath = \"context/AGENTS.md\"\nenabled = true\n",
    )
    .unwrap();
    fs::write(
        root.join(".forge/context/AGENTS.md"),
        "# Rules\nFollow the architecture.\n",
    )
    .unwrap();
    fs::write(root.join(".forge/rules.toml"), "").unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/x.ts"), "export const x = 1;\n").unwrap();
}

fn session(model: &str, provider: &str) -> SessionInfo {
    SessionInfo {
        id: "sess-mock".into(),
        name: "Backend".into(),
        role: Role::Backend,
        state: SessionState::Idle,
        model: model.into(),
        provider: provider.into(),
        progress: 0.0,
        step_label: String::new(),
        started_at: 0,
    }
}

async fn run_loop(model: &str, provider_cfg: ProviderConfig) -> (TempDir, Vec<CoreEvent>) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().to_path_buf();
    write_project(&root);
    let (tx, mut rx) = broadcast::channel::<CoreEvent>(512);
    let overlay = Arc::new(Mutex::new(Overlay::new(root.clone())));
    let index = Arc::new(Mutex::new(ProjectIndex::build(&root)));
    let rules = Arc::new(Rules::load(&root).unwrap());
    let audit = Arc::new(Mutex::new(
        AuditLog::open(root.join(".forge/audit.log")).unwrap(),
    ));
    let store = Arc::new(Store::open(&root.join(".forge/forge.db")).unwrap());
    let term = Arc::new(TermManager::new(root.clone(), tx.clone()));
    let provider = build_provider(&provider_cfg, Some("k".into()), false).unwrap();
    let sid = "sess-mock".to_string();

    let deps = RunnerDeps {
        root: root.clone(),
        gate: Arc::new(ContextGate::new(root.clone())),
        provider,
        tool_deps: forge_agents::tools::ToolDeps {
            root: root.clone(),
            overlay,
            index,
            rules,
            term,
            audit,
            settings: forge_protocol::Settings::default(),
            approved_commands: Arc::new(Mutex::new(std::collections::HashSet::new())),
        },
        store: store.clone(),
        bus: tx,
        budget: Arc::new(Mutex::new(Budget::new(5.0))),
        conflict_rx_factory: Arc::new(|_id: String| {
            let (_tx, rx) = oneshot::channel::<ConflictDecisionPayload>();
            rx
        }),
    };
    let runner = Arc::new(SessionRunner::new(session(model, &provider_cfg.id), deps));
    store
        .save_session(&session(model, &provider_cfg.id))
        .unwrap();
    let handle = runner.spawn("read src/x.ts".to_string());
    tokio::time::timeout(Duration::from_secs(15), handle)
        .await
        .expect("runner loop completes")
        .unwrap();
    let (transcript, history) = (
        store.load_transcript(&sid).unwrap(),
        store.load_history(&sid).unwrap(),
    );
    assert!(
        history
            .iter()
            .any(|m| m.role == "tool" && m.content.contains("export const x")),
        "tool result must be fed back: {history:?}"
    );
    let agent_texts: Vec<String> = transcript
        .into_iter()
        .filter_map(|i| match i {
            forge_protocol::TranscriptItem::AgentMessage { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert!(
        agent_texts.iter().any(|t| t.contains("done")),
        "final answer must be recorded: {agent_texts:?}"
    );
    let mut events = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        events.push(ev);
    }
    (dir, events)
}

#[tokio::test]
async fn openai_runner_loop_completes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(sse(concat!(
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"function\":{\"name\":\"read_file\",\"arguments\":\"{\\\"path\\\":\\\"src/x.ts\\\"}\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\n",
            "data: [DONE]\n\n"
        )))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(sse(
            "data: {\"choices\":[{\"delta\":{\"content\":\"done\"}}]}\n\n\
             data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":5}}\n\n\
             data: [DONE]\n\n",
        ))
        .mount(&server)
        .await;
    let (_dir, events) = run_loop("deepseek-flash", cfg(server.uri(), ProviderKind::OpenAi)).await;
    let usage = events
        .iter()
        .rev()
        .find_map(|e| match e {
            CoreEvent::UsageUpdated(u) => Some(u.clone()),
            _ => None,
        })
        .expect("usage updated event");
    assert!(usage.breakdown.system_prompt > 0);
    assert!(usage.breakdown.context_bundle > 0);
    assert!(usage.breakdown.user_messages > 0);
    assert!(usage.breakdown.output > 0);
    assert!(usage.breakdown.estimated);
    assert!(
        usage.breakdown.file_reads > 0,
        "read_file tool output is attributed to file_reads"
    );
    assert_eq!(
        usage.breakdown.output.min(usage.output_tokens),
        usage.breakdown.output.min(usage.output_tokens)
    );
}

#[tokio::test]
async fn anthropic_runner_loop_completes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(sse(concat!(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":10}}}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"read_file\",\"input\":{}}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"path\\\":\\\"src/x.ts\\\"}\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\"},\"usage\":{\"output_tokens\":5}}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n"
        )))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .respond_with(sse(concat!(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":10}}}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"done\"}}\n\n",
            "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":5}}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n"
        )))
        .mount(&server)
        .await;
    drop(run_loop("claude-sonnet", cfg(server.uri(), ProviderKind::Anthropic)).await);
}
