//! Trust-rule regression tests: the agent can never write to disk and
//! architecture violations suspend the run until the user decides.

use async_trait::async_trait;
use forge_agents::providers::{ChatRequest, LlmProvider, StreamChunk, ToolCallReq};
use forge_agents::runner::ConflictDecisionPayload;
use forge_agents::{Budget, RunnerDeps, SessionRunner};
use forge_audit::AuditLog;
use forge_context::ContextGate;
use forge_index::{ProjectIndex, Rules};
use forge_overlay::Overlay;
use forge_protocol::{ConflictDecision, CoreEvent, Role, SessionInfo, SessionState};
use forge_term::TermManager;
use futures::stream::BoxStream;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;
use tokio::sync::{broadcast, oneshot};

fn write_project(root: &std::path::Path) {
    fs::create_dir_all(root.join(".forge")).unwrap();
    fs::write(root.join(".forge/context.toml"), "mode = \"warn\"\n").unwrap();
    fs::write(
        root.join(".forge/rules.toml"),
        r#"
[[layer]]
name = "api"
paths = ["src/api/**"]
may_import = ["handlers"]
[[layer]]
name = "handlers"
paths = ["src/handlers/**"]
may_import = ["db"]
[[layer]]
name = "db"
paths = ["src/db/**"]
may_import = []
"#,
    )
    .unwrap();
    fs::create_dir_all(root.join("src/api")).unwrap();
    fs::create_dir_all(root.join("src/db")).unwrap();
    fs::write(root.join("src/db/schema.ts"), "export const db = {};\n").unwrap();
}

async fn build_deps(
    root: &std::path::Path,
    calls: Arc<AtomicUsize>,
    tx_slot: Arc<Mutex<Option<oneshot::Sender<ConflictDecisionPayload>>>>,
) -> (
    RunnerDeps,
    broadcast::Receiver<CoreEvent>,
    Arc<Mutex<Overlay>>,
    Arc<forge_agents::Store>,
) {
    let (tx, rx) = broadcast::channel::<CoreEvent>(256);
    let overlay = Arc::new(Mutex::new(Overlay::new(root.to_path_buf())));
    let index = Arc::new(Mutex::new(ProjectIndex::build(root)));
    let rules = Arc::new(Rules::load(root).unwrap());
    let audit = Arc::new(Mutex::new(
        AuditLog::open(root.join(".forge/audit.log")).unwrap(),
    ));
    let store = Arc::new(forge_agents::Store::open(&root.join(".forge/forge.db")).unwrap());
    let term = Arc::new(TermManager::new(root.to_path_buf(), tx.clone()));

    let tool_deps = forge_agents::tools::ToolDeps {
        root: root.to_path_buf(),
        overlay: overlay.clone(),
        index,
        rules,
        term,
        audit,
        settings: forge_protocol::Settings::default(),
        approved_commands: Arc::new(Mutex::new(std::collections::HashSet::new())),
    };
    let deps = RunnerDeps {
        root: root.to_path_buf(),
        gate: Arc::new(ContextGate::new(root.to_path_buf())),
        provider: Arc::new(MockProvider { calls }),
        tool_deps,
        store: store.clone(),
        bus: tx,
        budget: Arc::new(Mutex::new(Budget::new(5.0))),
        conflict_rx_factory: Arc::new(move |_id: String| {
            let (dtx, drx) = oneshot::channel();
            *tx_slot.lock().unwrap() = Some(dtx);
            drx
        }),
    };
    (deps, rx, overlay, store)
}

struct MockProvider {
    calls: Arc<AtomicUsize>,
}

#[async_trait]
impl LlmProvider for MockProvider {
    async fn stream(
        &self,
        _req: ChatRequest,
    ) -> forge_protocol::ForgeResult<BoxStream<'static, forge_protocol::ForgeResult<StreamChunk>>>
    {
        let n = self.calls.fetch_add(1, Ordering::SeqCst);
        let chunks: Vec<forge_protocol::ForgeResult<StreamChunk>> = if n == 0 {
            vec![
                Ok(StreamChunk::ToolCall(ToolCallReq {
                    id: "call-1".into(),
                    name: "write_file".into(),
                    args: serde_json::json!({
                        "path": "src/api/routes.ts",
                        "content": "import { db } from '../db/schema';\nexport const r = db;\n"
                    }),
                })),
                Ok(StreamChunk::Done),
            ]
        } else {
            vec![
                Ok(StreamChunk::Text(
                    "Changed file: src/api/routes.ts".to_string(),
                )),
                Ok(StreamChunk::Done),
            ]
        };
        Ok(Box::pin(futures::stream::iter(chunks)))
    }
}

fn session() -> SessionInfo {
    SessionInfo {
        id: "sess-trust".into(),
        name: "Backend".into(),
        role: Role::Backend,
        state: SessionState::Idle,
        model: "deepseek-flash".into(),
        provider: "deepseek".into(),
        progress: 0.0,
        step_label: String::new(),
        started_at: 0,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn architecture_violation_suspends_until_resolved() {
    let dir = TempDir::new().unwrap();
    write_project(dir.path());
    let calls = Arc::new(AtomicUsize::new(0));
    let tx_slot: Arc<Mutex<Option<oneshot::Sender<ConflictDecisionPayload>>>> =
        Arc::new(Mutex::new(None));
    let (deps, mut rx, overlay, _store) =
        build_deps(dir.path(), calls.clone(), tx_slot.clone()).await;
    let runner = Arc::new(SessionRunner::new(session(), deps));
    let handle = runner.spawn("add a route".to_string());

    // Wait until the run is suspended on the architecture conflict.
    let waiting = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(CoreEvent::SessionUpdated(info)) = rx.recv().await {
                if info.state == SessionState::WaitingForUser {
                    return;
                }
            }
        }
    })
    .await;
    waiting.expect("runner must suspend on the conflict");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "provider must not be called again while suspended"
    );

    // The staged file must exist in the overlay and never on disk.
    assert!(!dir.path().join("src/api/routes.ts").exists());
    assert_eq!(overlay.lock().unwrap().list().len(), 1);

    // No further provider call while suspended.
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // Resolve the conflict; the loop resumes.
    let sender = tx_slot.lock().unwrap().take().expect("conflict sender");
    sender
        .send(ConflictDecisionPayload {
            conflict_id: "conflict".into(),
            decision: ConflictDecision::Approve,
        })
        .unwrap();

    let idle = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(CoreEvent::SessionUpdated(info)) = rx.recv().await {
                if info.state == SessionState::Idle {
                    return;
                }
            }
        }
    })
    .await;
    idle.expect("runner must resume after resolve_conflict");
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    handle.await.unwrap();

    // Nothing reached disk: review is still pending.
    assert!(!dir.path().join("src/api/routes.ts").exists());
    assert_eq!(overlay.lock().unwrap().pending_count(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn discuss_keeps_the_run_suspended() {
    let dir = TempDir::new().unwrap();
    write_project(dir.path());
    let calls = Arc::new(AtomicUsize::new(0));
    let tx_slot: Arc<Mutex<Option<oneshot::Sender<ConflictDecisionPayload>>>> =
        Arc::new(Mutex::new(None));
    let (deps, mut rx, overlay, _store) =
        build_deps(dir.path(), calls.clone(), tx_slot.clone()).await;
    let runner = Arc::new(SessionRunner::new(session(), deps));
    let handle = runner.spawn("add a route".to_string());

    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(CoreEvent::SessionUpdated(info)) = rx.recv().await {
                if info.state == SessionState::WaitingForUser {
                    return;
                }
            }
        }
    })
    .await
    .expect("runner must suspend on the conflict");

    let sender = tx_slot.lock().unwrap().take().expect("conflict sender");
    sender
        .send(ConflictDecisionPayload {
            conflict_id: "conflict".into(),
            decision: ConflictDecision::Discuss,
        })
        .unwrap();

    handle.await.unwrap();

    let last = tokio::time::timeout(Duration::from_secs(5), async {
        let mut last = None;
        loop {
            match rx.recv().await {
                Ok(CoreEvent::SessionUpdated(info)) => last = Some(info.state),
                Ok(_) => {}
                Err(_) => break,
            }
        }
        last
    })
    .await
    .ok()
    .flatten();
    assert_eq!(last, Some(SessionState::WaitingForUser));
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "discuss must not resume the loop"
    );
    assert_eq!(overlay.lock().unwrap().pending_count(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn keep_rejects_the_staged_file() {
    let dir = TempDir::new().unwrap();
    write_project(dir.path());
    let calls = Arc::new(AtomicUsize::new(0));
    let tx_slot: Arc<Mutex<Option<oneshot::Sender<ConflictDecisionPayload>>>> =
        Arc::new(Mutex::new(None));
    let (deps, mut rx, overlay, _store) =
        build_deps(dir.path(), calls.clone(), tx_slot.clone()).await;
    let runner = Arc::new(SessionRunner::new(session(), deps));
    let handle = runner.spawn("add a route".to_string());

    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(CoreEvent::SessionUpdated(info)) = rx.recv().await {
                if info.state == SessionState::WaitingForUser {
                    return;
                }
            }
        }
    })
    .await
    .expect("runner must suspend on the conflict");

    let sender = tx_slot.lock().unwrap().take().expect("conflict sender");
    sender
        .send(ConflictDecisionPayload {
            conflict_id: "conflict".into(),
            decision: ConflictDecision::Keep,
        })
        .unwrap();

    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(CoreEvent::SessionUpdated(info)) = rx.recv().await {
                if info.state == SessionState::Idle {
                    return;
                }
            }
        }
    })
    .await
    .expect("runner must resume after keep");
    handle.await.unwrap();

    assert_eq!(overlay.lock().unwrap().pending_count(), 0);
    assert!(!dir.path().join("src/api/routes.ts").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_cancels_a_suspended_run() {
    let dir = TempDir::new().unwrap();
    write_project(dir.path());
    let calls = Arc::new(AtomicUsize::new(0));
    let tx_slot: Arc<Mutex<Option<oneshot::Sender<ConflictDecisionPayload>>>> =
        Arc::new(Mutex::new(None));
    let (deps, mut rx, overlay, _store) =
        build_deps(dir.path(), calls.clone(), tx_slot.clone()).await;
    let runner = Arc::new(SessionRunner::new(session(), deps));
    let handle = runner.clone().spawn("add a route".to_string());

    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(CoreEvent::SessionUpdated(info)) = rx.recv().await {
                if info.state == SessionState::WaitingForUser {
                    return;
                }
            }
        }
    })
    .await
    .expect("runner must suspend on the conflict");

    // What stop_session/stop_all call.
    runner.cancel();
    handle.await.unwrap();

    assert_eq!(
        overlay.lock().unwrap().pending_count(),
        0,
        "offending file must be rejected"
    );
    assert!(!dir.path().join("src/api/routes.ts").exists());
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "no provider call after stop"
    );

    let log = std::fs::read_to_string(dir.path().join(".forge/audit.log")).unwrap();
    assert!(
        log.contains("\"reason\":\"stopped\""),
        "audit must record the stop"
    );
    assert!(log.contains("conflictResolved"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stopping_an_idle_session_is_a_noop() {
    let dir = TempDir::new().unwrap();
    write_project(dir.path());
    let calls = Arc::new(AtomicUsize::new(0));
    let tx_slot: Arc<Mutex<Option<oneshot::Sender<ConflictDecisionPayload>>>> =
        Arc::new(Mutex::new(None));
    let (deps, mut rx, overlay, _store) = build_deps(dir.path(), calls.clone(), tx_slot).await;
    let runner = Arc::new(SessionRunner::new(session(), deps));
    runner.cancel();
    let handle = runner.clone().spawn("add a route".to_string());
    handle.await.unwrap();

    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(overlay.lock().unwrap().pending_count(), 0);
    let mut last = SessionState::Idle;
    loop {
        match rx.try_recv() {
            Ok(CoreEvent::SessionUpdated(info)) => last = info.state,
            Ok(_) => {}
            Err(_) => break,
        }
    }
    assert_eq!(last, SessionState::Idle);
}

struct RunCommandProvider {
    calls: Arc<AtomicUsize>,
    times: usize,
    command: &'static str,
}

#[async_trait]
impl LlmProvider for RunCommandProvider {
    async fn stream(
        &self,
        _req: ChatRequest,
    ) -> forge_protocol::ForgeResult<BoxStream<'static, forge_protocol::ForgeResult<StreamChunk>>>
    {
        let n = self.calls.fetch_add(1, Ordering::SeqCst);
        let chunks: Vec<forge_protocol::ForgeResult<StreamChunk>> = if n < self.times {
            vec![
                Ok(StreamChunk::ToolCall(ToolCallReq {
                    id: format!("call-{n}"),
                    name: "run_command".into(),
                    args: serde_json::json!({ "command": self.command }),
                })),
                Ok(StreamChunk::Done),
            ]
        } else {
            vec![
                Ok(StreamChunk::Text("done".to_string())),
                Ok(StreamChunk::Done),
            ]
        };
        Ok(Box::pin(futures::stream::iter(chunks)))
    }
}

async fn run_shell_flow(
    times: usize,
    decision: ConflictDecision,
    tag: &str,
) -> (TempDir, Arc<forge_agents::Store>, Arc<AtomicUsize>) {
    let dir = TempDir::new().unwrap();
    let root = dir.path().to_path_buf();
    write_project(&root);
    let calls = Arc::new(AtomicUsize::new(0));
    let tx_slot: Arc<Mutex<Option<oneshot::Sender<ConflictDecisionPayload>>>> =
        Arc::new(Mutex::new(None));
    let (mut deps, mut rx, _overlay, store) =
        build_deps(&root, calls.clone(), tx_slot.clone()).await;
    deps.provider = Arc::new(RunCommandProvider {
        calls: calls.clone(),
        times,
        command: "echo forge",
    });
    let runner = Arc::new(SessionRunner::new(
        SessionInfo {
            id: format!("sess-{tag}"),
            ..session()
        },
        deps,
    ));
    let handle = runner.clone().spawn("run it".to_string());

    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(CoreEvent::SessionUpdated(info)) = rx.recv().await {
                if info.state == SessionState::WaitingForUser {
                    return;
                }
            }
        }
    })
    .await
    .expect("shell conflict must suspend");

    let sender = tx_slot.lock().unwrap().take().expect("conflict sender");
    sender
        .send(ConflictDecisionPayload {
            conflict_id: "conflict".into(),
            decision,
        })
        .unwrap();

    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let Ok(CoreEvent::SessionUpdated(info)) = rx.recv().await {
                if info.state == SessionState::Idle {
                    return;
                }
            }
        }
    })
    .await
    .expect("run must resume");
    handle.await.unwrap();
    (dir, store, calls)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn approving_a_shell_command_runs_it() {
    let (dir, store, _calls) = run_shell_flow(1, ConflictDecision::Approve, "approve").await;
    let history = store.load_history("sess-approve").unwrap();
    let tool_msgs: Vec<_> = history.iter().filter(|m| m.role == "tool").collect();
    assert!(tool_msgs.iter().any(|m| m.content.contains("forge")));
    let log = std::fs::read_to_string(dir.path().join(".forge/audit.log")).unwrap();
    assert!(log.contains("commandApproved"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn approved_command_is_not_asked_again() {
    let (_dir, store, calls) = run_shell_flow(2, ConflictDecision::Approve, "twice").await;
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    let history = store.load_history("sess-twice").unwrap();
    let tool_msgs: Vec<_> = history.iter().filter(|m| m.role == "tool").collect();
    assert_eq!(tool_msgs.len(), 2);
    assert!(tool_msgs.iter().all(|m| m.content.contains("forge")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn denying_a_shell_command_does_not_run_it() {
    let (dir, store, _calls) = run_shell_flow(1, ConflictDecision::Keep, "deny").await;
    let history = store.load_history("sess-deny").unwrap();
    assert!(history
        .iter()
        .filter(|m| m.role == "tool")
        .any(|m| m.content.contains("denied")));
    let log = std::fs::read_to_string(dir.path().join(".forge/audit.log")).unwrap();
    assert!(!log.contains("commandApproved"));
}
