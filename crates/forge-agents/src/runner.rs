use crate::budget::Budget;
use crate::prompt::{parse_summary_files, system_prompt};
use crate::providers::{ChatMessage, ChatRequest, LlmProvider, StreamChunk};
use crate::store::Store;
use crate::tools::{ToolDeps, ToolOutcome, ToolSet};
use forge_audit::AuditKind;
use forge_context::ContextGate;
use forge_protocol::{
    Conflict, ConflictDecision, ConflictStatus, CoreEvent, ErrorItem, ErrorSource, ForgeError,
    PendingFile, Role, SessionInfo, SessionState, TranscriptAppended, TranscriptItem,
    UsageBreakdown, UsageInfo,
};
use futures::StreamExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, oneshot, Notify};
use tokio::task::JoinHandle;
use uuid::Uuid;

/// Payload the UI sends back when the user resolves a conflict.
#[derive(Debug, Clone)]
pub struct ConflictDecisionPayload {
    pub conflict_id: String,
    pub decision: ConflictDecision,
}

pub struct RunnerDeps {
    pub root: std::path::PathBuf,
    pub gate: Arc<ContextGate>,
    pub provider: Arc<dyn LlmProvider>,
    pub tool_deps: ToolDeps,
    pub store: Arc<Store>,
    pub bus: broadcast::Sender<CoreEvent>,
    pub budget: Arc<Mutex<Budget>>,
    pub conflict_rx_factory:
        Arc<dyn Fn(String) -> oneshot::Receiver<ConflictDecisionPayload> + Send + Sync>,
}

pub struct SessionRunner {
    session: Mutex<SessionInfo>,
    deps: RunnerDeps,
    cancelled: Arc<AtomicBool>,
    cancel_notify: Arc<Notify>,
}

impl SessionRunner {
    pub fn new(session: SessionInfo, deps: RunnerDeps) -> Self {
        Self {
            session: Mutex::new(session),
            deps,
            cancelled: Arc::new(AtomicBool::new(false)),
            cancel_notify: Arc::new(Notify::new()),
        }
    }

    pub fn session_id(&self) -> String {
        self.session
            .lock()
            .map(|s| s.id.clone())
            .unwrap_or_default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        self.cancel_notify.notify_waiters();
    }

    fn set_state(&self, state: SessionState, step: &str, progress: f64) {
        let mut info = match self.session.lock() {
            Ok(s) => s,
            Err(_) => return,
        };
        info.state = state;
        info.step_label = step.to_string();
        info.progress = progress.clamp(0.0, 1.0);
        let _ = self.deps.store.save_session(&info);
        let _ = self.deps.bus.send(CoreEvent::SessionUpdated(info.clone()));
    }

    fn append_item(&self, item: TranscriptItem) {
        let sid = self.session_id();
        let _ = self.deps.store.append_transcript(&sid, &item);
        let _ = self
            .deps
            .bus
            .send(CoreEvent::TranscriptAppended(TranscriptAppended {
                session_id: sid,
                item,
            }));
    }

    fn emit_error(&self, message: String) {
        let sid = self.session_id();
        self.append_item(TranscriptItem::Error {
            id: Uuid::new_v4().to_string(),
            message: message.clone(),
            ts: now_ms(),
        });
        let _ = self.deps.bus.send(CoreEvent::ErrorRaised(ErrorItem {
            id: Uuid::new_v4().to_string(),
            source: ErrorSource::Agent,
            title: "Agent error".to_string(),
            detail: message,
            session_id: Some(sid),
            process_id: None,
            ts: now_ms(),
        }));
    }

    pub fn spawn(self: Arc<Self>, user_text: String) -> JoinHandle<()> {
        tokio::spawn(async move {
            if let Err(e) = self.run(user_text).await {
                let msg = match crate::providers::diagnostics::classify_message(&e.message) {
                    Some(provider) => format!("{} — {}", provider.message, provider.hint),
                    None => e.message,
                };
                self.emit_error(msg);
                self.set_state(SessionState::Error, "error", 0.0);
            }
        })
    }

    async fn run(&self, user_text: String) -> Result<(), ForgeError> {
        let sid = self.session_id();
        self.set_state(SessionState::Running, "starting", 0.0);

        // 1. Append user message.
        self.append_item(TranscriptItem::UserMessage {
            id: Uuid::new_v4().to_string(),
            text: user_text.clone(),
            ts: now_ms(),
        });

        // 2. Context gate.
        let (token, bundle) = match self.deps.gate.pass(&sid) {
            Ok(v) => v,
            Err(e) => {
                self.emit_error(format!("context gate: {}", e.message));
                self.set_state(SessionState::Error, "context", 0.0);
                return Ok(());
            }
        };
        let status = self.deps.gate.status()?;
        let _ = self.deps.bus.send(CoreEvent::ContextStatusChanged(status));
        self.append_item(TranscriptItem::ContextLoaded {
            id: Uuid::new_v4().to_string(),
            files: bundle.files.clone(),
            tokens: bundle.tokens as u64,
            ts: now_ms(),
        });
        if let Ok(mut a) = self.deps.tool_deps.audit.lock() {
            let _ = a.append(
                Some(&sid),
                AuditKind::ContextLoaded,
                serde_json::json!({"files": bundle.files, "tokens": bundle.tokens}),
            );
        }

        // 3. Build toolset + message history.
        let toolset = ToolSet::new(token, self.deps.tool_deps.clone(), sid.clone());
        let specs = toolset.specs();
        let role = self
            .session
            .lock()
            .map(|s| s.role.clone())
            .unwrap_or(Role::Custom);
        let mut history: Vec<ChatMessage> = self.deps.store.load_history(&sid)?;
        let sys = ChatMessage {
            role: "system".into(),
            content: system_prompt(role.clone(), &bundle),
            tool_calls: Vec::new(),
            tool_call_id: None,
            reasoning_content: None,
        };
        let user_msg = ChatMessage {
            role: "user".into(),
            content: user_text.clone(),
            tool_calls: Vec::new(),
            tool_call_id: None,
            reasoning_content: None,
        };
        let reasoning_level = self.deps.tool_deps.settings.reasoning.for_role(&role);
        self.deps.store.append_history(&sid, &user_msg)?;

        let tokens = |text: &str| (text.chars().count() / 4) as u64;
        let empty_bundle = forge_context::ContextBundle {
            text: String::new(),
            files: Vec::new(),
            tokens: 0,
            warnings: Vec::new(),
        };
        let mut breakdown = UsageBreakdown {
            system_prompt: tokens(&system_prompt(role.clone(), &empty_bundle)),
            context_bundle: bundle.tokens as u64,
            estimated: true,
            ..UsageBreakdown::default()
        };
        breakdown.user_messages += tokens(&user_text);

        // 4. Loop.
        let mut staged_this_run: Vec<String> = Vec::new();
        let mut final_text = String::new();
        let mut consecutive_text_only = 0;
        for step in 0..40 {
            if self.cancelled.load(Ordering::Relaxed) {
                self.set_state(SessionState::Idle, "cancelled", 1.0);
                return Ok(());
            }
            self.set_state(
                SessionState::Running,
                &format!("step {}", step + 1),
                (step as f64) / 40.0,
            );

            let mut msgs: Vec<ChatMessage> = Vec::with_capacity(history.len() + 2);
            msgs.push(sys.clone());
            msgs.extend(history.clone());
            msgs.push(user_msg.clone());
            let input_chars: usize = msgs.iter().map(|m| m.content.chars().count()).sum();
            breakdown.history += tokens(
                &history
                    .iter()
                    .map(|m| m.content.clone())
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
            breakdown.user_messages += tokens(&user_text);

            let req = ChatRequest {
                model: self
                    .session
                    .lock()
                    .map(|s| s.model.clone())
                    .unwrap_or_default(),
                messages: msgs,
                tools: specs.clone(),
                max_tokens: 8192,
                reasoning: reasoning_level,
                cancel: Some(self.cancelled.clone()),
            };

            let stream = self.deps.provider.stream(req).await?;
            let agent_item_id = Uuid::new_v4().to_string();
            let mut agent_text = String::new();
            let mut reasoning_text = String::new();
            let mut tool_calls: Vec<crate::providers::ToolCallReq> = Vec::new();
            let mut last_emit = Instant::now();
            let mut pending_emit = String::new();
            let mut usage: Option<UsageInfo> = None;
            let mut stream = stream;

            while let Some(chunk) = stream.next().await {
                if self.cancelled.load(Ordering::Relaxed) {
                    break;
                }
                let chunk = chunk?;
                match chunk {
                    StreamChunk::Text(t) => {
                        agent_text.push_str(&t);
                        pending_emit.push_str(&t);
                        if last_emit.elapsed() >= Duration::from_millis(50) {
                            let _ = self.deps.bus.send(CoreEvent::StreamDelta(
                                forge_protocol::StreamDelta {
                                    session_id: sid.clone(),
                                    item_id: agent_item_id.clone(),
                                    text: std::mem::take(&mut pending_emit),
                                },
                            ));
                            last_emit = Instant::now();
                        }
                    }
                    StreamChunk::Reasoning(t) => reasoning_text.push_str(&t),
                    StreamChunk::ToolCall(tc) => tool_calls.push(tc),
                    StreamChunk::Usage {
                        input,
                        cache_hit,
                        output,
                    } => {
                        if let Ok(mut b) = self.deps.budget.lock() {
                            let model = self
                                .session
                                .lock()
                                .map(|s| s.model.clone())
                                .unwrap_or_default();
                            usage = Some(b.add(&model, input, cache_hit, output));
                        }
                    }
                    StreamChunk::Done => break,
                }
            }
            if !pending_emit.is_empty() {
                let _ = self
                    .deps
                    .bus
                    .send(CoreEvent::StreamDelta(forge_protocol::StreamDelta {
                        session_id: sid.clone(),
                        item_id: agent_item_id.clone(),
                        text: pending_emit,
                    }));
            }
            if self.cancelled.load(Ordering::Relaxed) {
                self.set_state(SessionState::Idle, "cancelled", 1.0);
                return Ok(());
            }
            breakdown.output += tokens(&agent_text);
            breakdown.reasoning += tokens(&reasoning_text);
            if usage.is_none() {
                // Provider omitted usage: estimate from text length.
                let output_chars = agent_text.chars().count() + reasoning_text.chars().count();
                if let Ok(mut b) = self.deps.budget.lock() {
                    let model = self
                        .session
                        .lock()
                        .map(|s| s.model.clone())
                        .unwrap_or_default();
                    usage = Some(b.add_estimated(
                        &model,
                        (input_chars / 4) as u64,
                        (output_chars / 4) as u64,
                    ));
                }
            }
            if let Some(mut u) = usage.clone() {
                u.breakdown = breakdown.clone();
                if let Ok(mut b) = self.deps.budget.lock() {
                    b.set_breakdown(breakdown.clone());
                }
                let _ = self.deps.bus.send(CoreEvent::UsageUpdated(u));
            }
            if let Some(u) = usage {
                if u.cost_usd > 0.0 {
                    if let Ok(b) = self.deps.budget.lock() {
                        if b.exceeded() {
                            self.emit_error("session budget exceeded".to_string());
                            self.set_state(SessionState::Error, "budget", 0.0);
                            return Ok(());
                        }
                    }
                }
            }

            if !reasoning_text.trim().is_empty() {
                self.append_item(TranscriptItem::Reasoning {
                    id: Uuid::new_v4().to_string(),
                    text: reasoning_text.clone(),
                    ts: now_ms(),
                });
            }

            if agent_text.trim().is_empty() && tool_calls.is_empty() {
                break;
            }

            // Append agent message.
            self.append_item(TranscriptItem::AgentMessage {
                id: agent_item_id.clone(),
                text: agent_text.clone(),
                ts: now_ms(),
            });
            final_text = agent_text.clone();

            let assistant = ChatMessage {
                role: "assistant".into(),
                content: agent_text.clone(),
                tool_calls: tool_calls.clone(),
                tool_call_id: None,
                reasoning_content: if reasoning_text.is_empty() {
                    None
                } else {
                    Some(reasoning_text.clone())
                },
            };
            self.deps.store.append_history(&sid, &assistant)?;
            history.push(assistant);

            if tool_calls.is_empty() {
                consecutive_text_only += 1;
                if consecutive_text_only >= 1 {
                    break;
                }
                continue;
            }
            consecutive_text_only = 0;

            // 5. Execute tool calls.
            for tc in tool_calls {
                let started = Instant::now();
                let tool_item_id = Uuid::new_v4().to_string();
                self.append_item(TranscriptItem::ToolCall {
                    id: tool_item_id.clone(),
                    name: tc.name.clone(),
                    summary: summarize_args(&tc.args),
                    status: forge_protocol::ToolCallStatus::Running,
                    duration_ms: None,
                    ts: now_ms(),
                });

                let outcome = toolset.call(&tc.name, tc.args.clone()).await;
                let duration = started.elapsed().as_millis() as u64;
                let (status, content, suspended) = match outcome {
                    ToolOutcome::Ok(s) => {
                        let pending = s.starts_with("staged for review:");
                        if pending {
                            if let Some(p) = extract_path(&s) {
                                staged_this_run.push(p);
                            }
                        }
                        (forge_protocol::ToolCallStatus::Ok, s, false)
                    }
                    ToolOutcome::Err(e) => (
                        forge_protocol::ToolCallStatus::Error,
                        format!("error: {e}"),
                        false,
                    ),
                    ToolOutcome::NeedsUser(conflict) => {
                        let Some((c, suspended)) = self.handle_conflict(conflict, &sid).await?
                        else {
                            // Stopped while waiting: the conflict was kept and the
                            // offending file rejected, so nothing proceeds.
                            self.set_state(SessionState::Idle, "stopped", 1.0);
                            return Ok(());
                        };
                        (forge_protocol::ToolCallStatus::Ok, c, suspended)
                    }
                };

                self.append_item(TranscriptItem::ToolCall {
                    id: tool_item_id,
                    name: tc.name.clone(),
                    summary: summarize_args(&tc.args),
                    status,
                    duration_ms: Some(duration),
                    ts: now_ms(),
                });

                if tc.name == "read_file" {
                    breakdown.file_reads += tokens(&content);
                } else {
                    breakdown.tool_outputs += tokens(&content);
                }
                let tool_msg = ChatMessage {
                    role: "tool".into(),
                    content,
                    tool_calls: Vec::new(),
                    tool_call_id: Some(tc.id.clone()),
                    reasoning_content: None,
                };
                self.deps.store.append_history(&sid, &tool_msg)?;
                history.push(tool_msg);

                if suspended {
                    // Rule 5: "discuss" keeps the loop suspended. Finalize what
                    // was already staged so nothing becomes invisible to review.
                    self.finalize(&final_text, &staged_this_run)?;
                    self.set_state(SessionState::WaitingForUser, "discussing", 0.5);
                    return Ok(());
                }
            }
        }

        // 6. Finalize.
        self.finalize(&final_text, &staged_this_run)?;
        self.set_state(SessionState::Idle, "done", 1.0);
        Ok(())
    }

    /// Mark summary files, publish the pending list, and request review for files
    /// staged during this run.
    fn finalize(&self, final_text: &str, staged_this_run: &[String]) -> Result<(), ForgeError> {
        let files = parse_summary_files(final_text);
        if let Ok(mut ov) = self.deps.tool_deps.overlay.lock() {
            ov.mark_mentioned(&files);
        }
        let pending: Vec<PendingFile> = staged_this_run
            .iter()
            .filter_map(|p| {
                self.deps
                    .tool_deps
                    .overlay
                    .lock()
                    .ok()
                    .and_then(|ov| ov.list().into_iter().find(|pf| &pf.path == p))
            })
            .collect();
        if !pending.is_empty() {
            let _ = self.deps.bus.send(CoreEvent::PendingChanged(
                self.deps
                    .tool_deps
                    .overlay
                    .lock()
                    .map(|ov| ov.list())
                    .unwrap_or_default(),
            ));
            for p in pending {
                self.append_item(TranscriptItem::ReviewRequest {
                    id: Uuid::new_v4().to_string(),
                    path: p.path,
                    additions: p.additions,
                    deletions: p.deletions,
                    kind: p.kind,
                    ts: now_ms(),
                });
            }
        }
        Ok(())
    }

    async fn handle_conflict(
        &self,
        mut conflict: Conflict,
        sid: &str,
    ) -> Result<Option<(String, bool)>, ForgeError> {
        // Store and emit.
        if conflict.session_id.is_empty() {
            conflict.session_id = sid.to_string();
        }
        let cid = conflict.id.clone();
        let rx = (self.deps.conflict_rx_factory)(cid.clone());
        let _ = self
            .deps
            .bus
            .send(CoreEvent::ConflictRaised(conflict.clone()));
        self.append_item(TranscriptItem::ConflictRaised {
            id: Uuid::new_v4().to_string(),
            conflict_id: cid.clone(),
            ts: now_ms(),
        });
        if let Ok(mut a) = self.deps.tool_deps.audit.lock() {
            let _ = a.append(
                Some(sid),
                AuditKind::ConflictRaised,
                serde_json::json!({"conflict_id": cid, "rule": conflict.rule}),
            );
        }
        self.set_state(SessionState::WaitingForUser, "waiting", 0.5);

        // Suspend until decision, or until the run is stopped.
        let payload = tokio::select! {
            r = rx => r.map_err(|_| {
                ForgeError::internal("conflict decision channel closed before decision".to_string())
            })?,
            _ = self.cancel_notify.notified() => {
                // Rule 5 on stop: keep the architecture, reject the offending
                // file, record the decision, and leave the session idle.
                if let Some(e) = conflict.evidence.first() {
                    let path = strip_line_suffix(e);
                    if let Ok(mut ov) = self.deps.tool_deps.overlay.lock() {
                        let _ = ov.reject(path);
                    }
                }
                let mut kept = conflict.clone();
                kept.status = ConflictStatus::Kept;
                let _ = self.deps.bus.send(CoreEvent::ConflictUpdated(kept));
                if let Ok(mut a) = self.deps.tool_deps.audit.lock() {
                    let _ = a.append(
                        Some(sid),
                        AuditKind::ConflictResolved,
                        serde_json::json!({"decision": "keep", "reason": "stopped"}),
                    );
                }
                return Ok(None);
            }
        };

        // Record resolution in conflict status.
        if let Ok(mut a) = self.deps.tool_deps.audit.lock() {
            let _ = a.append(
                Some(sid),
                AuditKind::ConflictResolved,
                serde_json::json!({
                    "conflict_id": payload.conflict_id,
                    "decision": format!("{:?}", payload.decision),
                }),
            );
        }

        if conflict.rule == "projectRulesChanged" {
            let content = match payload.decision {
                ConflictDecision::Approve => {
                    "user acknowledged the attempted rule change; project rules were restored"
                        .to_string()
                }
                ConflictDecision::Keep => "project rules kept; changes stayed reverted".to_string(),
                ConflictDecision::Discuss => {
                    self.set_state(SessionState::WaitingForUser, "discussing", 0.5);
                    return Ok(Some((
                        "user wants to discuss the attempted rule change; nothing proceeds until they reply".to_string(),
                        true,
                    )));
                }
            };
            self.set_state(SessionState::Running, "resuming", 0.6);
            return Ok(Some((content, false)));
        }

        let content = match payload.decision {
            ConflictDecision::Approve => {
                if conflict.rule_source == "shell" {
                    // Rule 6: an approved command runs now, with capped output.
                    let cmd = conflict.evidence.first().cloned().unwrap_or_default();
                    if let Ok(mut set) = self.deps.tool_deps.approved_commands.lock() {
                        set.insert(cmd.clone());
                    }
                    if let Ok(mut a) = self.deps.tool_deps.audit.lock() {
                        let _ = a.append(
                            Some(sid),
                            AuditKind::CommandApproved,
                            serde_json::json!({"command": cmd}),
                        );
                    }
                    let before = crate::rules_guard::snapshot(&self.deps.root);
                    let result = self
                        .deps
                        .tool_deps
                        .term
                        .run_to_completion(&cmd, Duration::from_secs(120))
                        .await;
                    let rules_conflict = {
                        let mut audit = self.deps.tool_deps.audit.lock().ok();
                        crate::rules_guard::guard_after_command(
                            &self.deps.root,
                            &before,
                            audit.as_deref_mut(),
                        )
                    };
                    if let Some(mut c) = rules_conflict {
                        c.session_id = sid.to_string();
                        let _ = self.deps.bus.send(CoreEvent::ConflictRaised(c.clone()));
                        self.append_item(TranscriptItem::ConflictRaised {
                            id: Uuid::new_v4().to_string(),
                            conflict_id: c.id,
                            ts: now_ms(),
                        });
                    }
                    match result {
                        Ok(r) => {
                            let code = r
                                .exit_code
                                .map(|c| c.to_string())
                                .unwrap_or_else(|| "timeout".to_string());
                            format!(
                                "exit {code}
{}",
                                r.output
                            )
                        }
                        Err(e) => format!("error: {}", e.message),
                    }
                } else {
                    "approved by user, continue".to_string()
                }
            }
            ConflictDecision::Keep => {
                if conflict.rule_source == "shell" {
                    "user denied this command".to_string()
                } else {
                    // Reject the staged file. Architecture evidence is "path:line";
                    // protected-path evidence is the raw path.
                    if let Some(e) = conflict.evidence.first() {
                        let path = strip_line_suffix(e);
                        if let Ok(mut ov) = self.deps.tool_deps.overlay.lock() {
                            let _ = ov.reject(path);
                        }
                    }
                    "user kept the architecture; re-plan within the rules".to_string()
                }
            }
            ConflictDecision::Discuss => {
                // Rule 5: "discuss" keeps the loop suspended and shows a chat prompt.
                self.set_state(SessionState::WaitingForUser, "discussing", 0.5);
                return Ok(Some((
                    "user wants to discuss; nothing proceeds until they reply".to_string(),
                    true,
                )));
            }
        };
        self.set_state(SessionState::Running, "resuming", 0.6);
        Ok(Some((content, false)))
    }
}

/// Strip a trailing ":<line>" from an evidence entry such as "src/api/x.ts:12".
fn strip_line_suffix(evidence: &str) -> &str {
    match evidence.rsplit_once(':') {
        Some((path, line)) if !line.is_empty() && line.chars().all(|c| c.is_ascii_digit()) => path,
        _ => evidence,
    }
}

fn summarize_args(args: &serde_json::Value) -> String {
    let path = args.get("path").and_then(|p| p.as_str()).unwrap_or("");
    let cmd = args.get("command").and_then(|p| p.as_str()).unwrap_or("");
    let pattern = args.get("pattern").and_then(|p| p.as_str()).unwrap_or("");
    if !path.is_empty() {
        path.to_string()
    } else if !cmd.is_empty() {
        cmd.to_string()
    } else if !pattern.is_empty() {
        pattern.to_string()
    } else {
        String::new()
    }
}

fn extract_path(s: &str) -> Option<String> {
    let after = s.strip_prefix("staged for review: ")?;
    let end = after.find(" (+")?;
    Some(after[..end].to_string())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// Silence unused import warning when ConflictStatus is only referenced in the store's docs.
#[allow(dead_code)]
fn _phantom(c: ConflictStatus) -> ConflictStatus {
    c
}
