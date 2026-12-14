use crate::bus::EventBus;
use crate::git::git_info;
use crate::project::Project;
use crate::settings::{get_api_key, load_settings, populate_key_state, save_settings, set_api_key};
use crate::watcher::WatcherHandle;
use forge_agents::runner::ConflictDecisionPayload;
use forge_agents::{build_provider, Budget, RunnerDeps, SessionRunner, Store};
use forge_audit::AuditLog;
use forge_context::ContextGate;
use forge_index::{ProjectIndex, Rules};
use forge_overlay::Overlay;
use forge_protocol::{
    ArchGraph, Conflict, ConflictDecision, ConflictStatus, CoreEvent, DirEntry, ErrorItem,
    ErrorSource, FileContent, FileDiff, ForgeError, ForgeResult, ModelInfo, PendingFile,
    ProviderTestResult, Role, SessionInfo, SessionState, Settings, ShellProfile, Snapshot,
};
use forge_term::TermManager;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::{broadcast, oneshot};

struct ProjectState {
    project: Project,
    overlay: Arc<Mutex<Overlay>>,
    index: Arc<Mutex<ProjectIndex>>,
    rules: Arc<Rules>,
    store: Arc<Store>,
    audit: Arc<Mutex<AuditLog>>,
    runners: Mutex<HashMap<String, Arc<SessionRunner>>>,
    conflicts: Arc<Mutex<HashMap<String, Conflict>>>,
    approved_commands: Arc<Mutex<std::collections::HashSet<String>>>,
    _watcher: Option<WatcherHandle>,
}

pub struct Core {
    bus: EventBus,
    term: Arc<TermManager>,
    state: Mutex<Option<ProjectState>>,
    settings: Mutex<Settings>,
    budget: Arc<Mutex<Budget>>,
    conflict_waiters: Arc<Mutex<HashMap<String, oneshot::Sender<ConflictDecisionPayload>>>>,
}

impl Core {
    pub fn new() -> Arc<Core> {
        let settings = load_settings();
        let bus = EventBus::new();
        let term = Arc::new(TermManager::new(PathBuf::from("."), bus.sender()));
        let budget = Arc::new(Mutex::new(Budget::new(settings.session_budget_usd)));
        Arc::new(Self {
            bus,
            term,
            state: Mutex::new(None),
            settings: Mutex::new(settings),
            budget,
            conflict_waiters: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.bus.subscribe()
    }

    pub async fn open_project(self: &Arc<Self>, path: &str) -> ForgeResult<Snapshot> {
        let project = Project::open(path)?;
        self.term.set_root(project.root.clone());
        let overlay = Arc::new(Mutex::new(project.overlay()));
        let index = Arc::new(Mutex::new(ProjectIndex::build(&project.root)));
        let rules = Arc::new(Rules::load(&project.root)?);
        let store = Arc::new(Store::open(&project.db_path())?);
        let audit = Arc::new(Mutex::new(AuditLog::open(project.audit_path())?));
        let watcher = WatcherHandle::spawn(project.root.clone(), self.bus.sender());

        // Restore prior sessions into the transcripts map.
        let sessions = store.load_sessions().unwrap_or_default();
        let mut transcripts = std::collections::BTreeMap::new();
        for s in &sessions {
            transcripts.insert(
                s.id.clone(),
                store.load_transcript(&s.id).unwrap_or_default(),
            );
        }

        // Track conflicts so a resync or snapshot can restore a suspended run.
        let conflicts: Arc<Mutex<HashMap<String, Conflict>>> = Arc::new(Mutex::new(HashMap::new()));
        {
            let tracked = conflicts.clone();
            let mut rx = self.bus.subscribe();
            tokio::spawn(async move {
                loop {
                    match rx.recv().await {
                        Ok(CoreEvent::ConflictRaised(c)) | Ok(CoreEvent::ConflictUpdated(c)) => {
                            tracked.lock().unwrap().insert(c.id.clone(), c);
                        }
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
            });
        }

        let st = ProjectState {
            project,
            overlay,
            index,
            rules,
            store,
            audit,
            runners: Mutex::new(HashMap::new()),
            conflicts,
            approved_commands: Arc::new(Mutex::new(std::collections::HashSet::new())),
            _watcher: watcher,
        };
        let mut guard = self.state.lock().unwrap();
        *guard = Some(st);
        drop(guard);

        let snap = self.snapshot()?;
        self.bus.emit(CoreEvent::Snapshot(snap.clone()));
        Ok(snap)
    }

    pub fn snapshot(&self) -> ForgeResult<Snapshot> {
        let guard = self.state.lock().unwrap();
        let Some(st) = guard.as_ref() else {
            return Ok(Snapshot {
                settings: self.settings.lock().unwrap().clone(),
                ..Snapshot::default()
            });
        };
        let sessions = st.store.load_sessions().unwrap_or_default();
        let mut transcripts = std::collections::BTreeMap::new();
        for s in &sessions {
            transcripts.insert(
                s.id.clone(),
                st.store.load_transcript(&s.id).unwrap_or_default(),
            );
        }
        let pending = st.overlay.lock().unwrap().list();
        let context = ContextGate::new(st.project.root.clone()).status()?;
        let arch = st.index.lock().unwrap().to_arch_graph(&st.rules, &[]);
        let git = git_info(&st.project.root);
        let mut conflicts_list: Vec<Conflict> =
            st.conflicts.lock().unwrap().values().cloned().collect();
        conflicts_list.sort_by_key(|c| c.created_at);
        let processes = self.term.list();
        let usage = self.budget.lock().unwrap().usage();
        let settings = self.settings.lock().unwrap().clone();
        Ok(Snapshot {
            project_root: Some(st.project.root.to_string_lossy().to_string()),
            project_name: st.project.name.clone(),
            git,
            sessions,
            transcripts,
            pending,
            conflicts: conflicts_list,
            processes,
            errors: Vec::new(),
            usage_breakdown: usage.breakdown.clone(),
            usage,
            context,
            settings,
            arch,
        })
    }

    fn require_state(&self) -> ForgeResult<()> {
        if self.state.lock().unwrap().is_none() {
            return Err(ForgeError::not_found("no project open"));
        }
        Ok(())
    }

    pub async fn list_dir(&self, path: &str) -> ForgeResult<Vec<DirEntry>> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        let base = if path.is_empty() {
            st.project.root.clone()
        } else {
            forge_overlay::safe_join(&st.project.root, path)?
        };
        let ov = st.overlay.lock().unwrap();
        let mut out = Vec::new();
        if let Ok(read) = std::fs::read_dir(&base) {
            for e in read.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name == ".forge" || name == "node_modules" || name == "target" || name == ".git"
                {
                    continue;
                }
                let rel = e
                    .path()
                    .strip_prefix(&st.project.root)
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|_| name.clone());
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                out.push(DirEntry {
                    name,
                    path: rel,
                    is_dir,
                });
            }
        }
        // Overlay-added files.
        for pf in ov.list() {
            if pf.kind == forge_protocol::ChangeKind::New {
                let parent = pf.path.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
                if parent == path {
                    let name = pf.path.rsplit('/').next().unwrap_or(&pf.path).to_string();
                    if !out.iter().any(|e| e.path == pf.path) {
                        out.push(DirEntry {
                            name,
                            path: pf.path,
                            is_dir: false,
                        });
                    }
                }
            }
        }
        Ok(out)
    }

    pub async fn read_file(&self, path: &str) -> ForgeResult<FileContent> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        let ov = st.overlay.lock().unwrap();
        let content = ov
            .read_through(path)?
            .ok_or_else(|| ForgeError::not_found(format!("file not found: {path}")))?;
        let hash = forge_overlay::hash_content(&content);
        let language = language_for(path);
        Ok(FileContent {
            path: path.to_string(),
            content,
            hash,
            language,
        })
    }

    pub async fn create_session(
        self: &Arc<Self>,
        role: Role,
        name: &str,
    ) -> ForgeResult<SessionInfo> {
        self.require_state()?;
        let settings = self.settings.lock().unwrap().clone();
        let info = forge_agents::agent::new_session(role, name, &settings);
        {
            let guard = self.state.lock().unwrap();
            let st = guard.as_ref().unwrap();
            st.store.save_session(&info)?;
        }
        self.bus.emit(CoreEvent::SessionUpdated(info.clone()));
        Ok(info)
    }

    pub async fn send_prompt(self: &Arc<Self>, session_id: &str, text: &str) -> ForgeResult<()> {
        self.require_state()?;
        let settings = self.settings.lock().unwrap().clone();

        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        let sessions = st.store.load_sessions()?;
        let session = sessions
            .into_iter()
            .find(|s| s.id == session_id)
            .ok_or_else(|| ForgeError::not_found(format!("session {session_id}")))?;

        let provider_cfg = self
            .provider_for(&settings, &session.provider)
            .ok_or_else(|| {
                ForgeError::provider(format!("unknown provider: {}", session.provider))
            })?;
        let api_key = get_api_key(&provider_cfg.id);
        let supports_reasoning = provider_cfg.supports_reasoning_for(&session.model);
        let provider = build_provider(&provider_cfg, api_key, supports_reasoning)?;

        let budget = self.budget.clone();
        let bus_sender = self.bus.sender();
        let conflict_rx_factory = self.make_conflict_factory();
        let deps = RunnerDeps {
            root: st.project.root.clone(),
            gate: Arc::new(ContextGate::new(st.project.root.clone())),
            provider,
            tool_deps: forge_agents::tools::ToolDeps {
                root: st.project.root.clone(),
                overlay: st.overlay.clone(),
                index: st.index.clone(),
                rules: st.rules.clone(),
                term: self.term.clone(),
                audit: st.audit.clone(),
                settings: settings.clone(),
                approved_commands: st.approved_commands.clone(),
            },
            store: st.store.clone(),
            bus: bus_sender,
            budget,
            conflict_rx_factory,
        };
        let runner = Arc::new(SessionRunner::new(session, deps));
        st.runners
            .lock()
            .unwrap()
            .insert(session_id.to_string(), runner.clone());
        drop(guard);
        runner.spawn(text.to_string());
        Ok(())
    }

    fn make_conflict_factory(
        self: &Arc<Self>,
    ) -> Arc<dyn Fn(String) -> oneshot::Receiver<ConflictDecisionPayload> + Send + Sync> {
        let waiters = self.conflict_waiters.clone();
        Arc::new(move |conflict_id: String| {
            let (tx, rx) = oneshot::channel();
            waiters.lock().unwrap().insert(conflict_id, tx);
            rx
        })
    }

    pub async fn stop_session(&self, id: &str) -> ForgeResult<()> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        if let Some(r) = st.runners.lock().unwrap().get(id) {
            r.cancel();
        }
        Ok(())
    }

    pub async fn stop_all(&self) -> ForgeResult<()> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        for r in st.runners.lock().unwrap().values() {
            r.cancel();
        }
        self.term.shutdown();
        Ok(())
    }

    pub async fn get_file_diff(&self, path: &str) -> ForgeResult<FileDiff> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        let diff = st.overlay.lock().unwrap().diff(path);
        diff
    }

    pub async fn update_pending_file(&self, path: &str, content: &str) -> ForgeResult<PendingFile> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        let p = st
            .overlay
            .lock()
            .unwrap()
            .update_by_user(path, content.to_string())?;
        self.bus
            .emit(CoreEvent::PendingChanged(st.overlay.lock().unwrap().list()));
        Ok(p)
    }

    pub async fn accept_file(&self, path: &str, content_hash: &str) -> ForgeResult<()> {
        self.require_state()?;
        {
            let guard = self.state.lock().unwrap();
            let st = guard.as_ref().unwrap();
            st.overlay.lock().unwrap().accept(path, content_hash)?;
            if let Ok(mut a) = st.audit.lock() {
                let _ = a.append(
                    None,
                    forge_audit::AuditKind::Accepted,
                    serde_json::json!({"path": path}),
                );
            }
            if let Ok(mut idx) = st.index.lock() {
                if let Ok(Some(c)) = st.overlay.lock().unwrap().read_through(path) {
                    idx.update_file(path, &c);
                }
            }
            self.bus
                .emit(CoreEvent::PendingChanged(st.overlay.lock().unwrap().list()));
            self.bus
                .emit(CoreEvent::FsChanged(forge_protocol::FsChanged {
                    paths: vec![path.to_string()],
                }));
            self.bus
                .emit(CoreEvent::GitUpdated(git_info(&st.project.root)));
            let arch = st.index.lock().unwrap().to_arch_graph(&st.rules, &[]);
            self.bus.emit(CoreEvent::ArchUpdated(arch));
        }
        Ok(())
    }

    pub async fn reject_file(&self, path: &str) -> ForgeResult<()> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        st.overlay.lock().unwrap().reject(path)?;
        if let Ok(mut a) = st.audit.lock() {
            let _ = a.append(
                None,
                forge_audit::AuditKind::Rejected,
                serde_json::json!({"path": path}),
            );
        }
        self.bus
            .emit(CoreEvent::PendingChanged(st.overlay.lock().unwrap().list()));
        self.bus
            .emit(CoreEvent::FsChanged(forge_protocol::FsChanged {
                paths: vec![path.to_string()],
            }));
        Ok(())
    }

    pub async fn resolve_conflict(&self, id: &str, d: ConflictDecision) -> ForgeResult<Conflict> {
        let status = match d {
            ConflictDecision::Approve => ConflictStatus::Approved,
            ConflictDecision::Keep => ConflictStatus::Kept,
            ConflictDecision::Discuss => ConflictStatus::Discussing,
        };

        // Update the tracked record first so the returned conflict is the real one.
        let updated = {
            let guard = self.state.lock().unwrap();
            let st = guard
                .as_ref()
                .ok_or_else(|| ForgeError::not_found("no project open"))?;
            let mut map = st.conflicts.lock().unwrap();
            let c = map
                .get_mut(id)
                .ok_or_else(|| ForgeError::not_found(format!("unknown conflict: {id}")))?;
            c.status = status;
            c.clone()
        };

        let tx = self.conflict_waiters.lock().unwrap().remove(id);
        if let Some(tx) = tx {
            let _ = tx.send(ConflictDecisionPayload {
                conflict_id: id.to_string(),
                decision: d.clone(),
            });
        }
        self.bus.emit(CoreEvent::ConflictUpdated(updated.clone()));
        Ok(updated)
    }

    pub async fn read_context_file(&self, name: &str) -> ForgeResult<String> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        let m = forge_context::load_manifest(&st.project.root)?;
        forge_context::read_context_file(&st.project.root, &m, name)
    }

    pub async fn write_context_file(&self, name: &str, content: &str) -> ForgeResult<()> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        let m = forge_context::load_manifest(&st.project.root)?;
        forge_context::write_context_file(&st.project.root, &m, name, content)
    }

    pub async fn reorder_context_files(
        &self,
        order: &[String],
    ) -> ForgeResult<forge_protocol::ContextStatus> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        let gate = ContextGate::new(st.project.root.clone());
        let status = gate.reorder(order)?;
        self.bus
            .emit(CoreEvent::ContextStatusChanged(status.clone()));
        Ok(status)
    }

    pub async fn get_arch_graph(&self) -> ForgeResult<ArchGraph> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        let graph = st.index.lock().unwrap().to_arch_graph(&st.rules, &[]);
        Ok(graph)
    }

    pub fn list_shell_profiles(&self) -> Vec<ShellProfile> {
        crate::shell_profiles::list_shell_profiles()
    }

    pub async fn term_open(
        &self,
        label: &str,
        command: &str,
        profile_id: Option<&str>,
    ) -> ForgeResult<forge_protocol::ProcessInfo> {
        if let Some(id) = profile_id {
            let profile = crate::shell_profiles::find_profile(id)
                .ok_or_else(|| ForgeError::not_found(format!("shell profile: {id}")))?;
            return self.term.open_profile(label, &profile.path, &profile.args);
        }
        if command.is_empty() {
            let default_id = self
                .settings
                .lock()
                .unwrap()
                .terminal
                .default_profile
                .clone();
            if let Some(profile) = crate::shell_profiles::find_profile(&default_id) {
                return self.term.open_profile(label, &profile.path, &profile.args);
            }
        }
        self.term.open(label, command)
    }
    pub async fn term_input(&self, id: &str, data: &str) -> ForgeResult<()> {
        self.term.input(id, data)
    }
    pub async fn term_resize(&self, id: &str, cols: u16, rows: u16) -> ForgeResult<()> {
        self.term.resize(id, cols, rows)
    }
    pub async fn term_close(&self, id: &str) -> ForgeResult<()> {
        self.term.close(id)
    }

    pub async fn get_settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    fn provider_for(
        &self,
        settings: &Settings,
        provider_id: &str,
    ) -> Option<forge_protocol::ProviderConfig> {
        let id = if provider_id.is_empty() {
            &settings.provider
        } else {
            provider_id
        };
        settings
            .providers
            .iter()
            .find(|p| p.id == id)
            .or_else(|| {
                settings
                    .providers
                    .iter()
                    .find(|p| p.id == settings.provider)
            })
            .cloned()
    }

    pub async fn test_provider(
        &self,
        provider_id: &str,
        model_id: &str,
    ) -> ForgeResult<ProviderTestResult> {
        let settings = self.settings.lock().unwrap().clone();
        let cfg = settings
            .providers
            .iter()
            .find(|p| p.id == provider_id)
            .cloned()
            .ok_or_else(|| ForgeError::not_found(format!("unknown provider: {provider_id}")))?;
        let key = get_api_key(provider_id);
        Ok(forge_agents::providers::diagnostics::test_connection(&cfg, key, model_id).await)
    }

    pub async fn list_models(&self, provider_id: &str) -> ForgeResult<Vec<ModelInfo>> {
        let settings = self.settings.lock().unwrap().clone();
        let cfg = settings
            .providers
            .iter()
            .find(|p| p.id == provider_id)
            .cloned()
            .ok_or_else(|| ForgeError::not_found(format!("unknown provider: {provider_id}")))?;
        let key = get_api_key(provider_id);
        forge_agents::providers::diagnostics::fetch_models(&cfg, key).await
    }

    pub async fn save_settings(&self, mut s: Settings) -> ForgeResult<Settings> {
        populate_key_state(&mut s);
        save_settings(&s)?;
        let mut g = self.settings.lock().unwrap();
        *g = s.clone();
        Ok(s)
    }

    pub fn set_api_key(&self, provider_id: &str, key: &str) -> ForgeResult<Settings> {
        let mut settings = self.settings.lock().unwrap().clone();
        if !settings.providers.iter().any(|p| p.id == provider_id) {
            return Err(ForgeError::not_found(format!(
                "unknown provider: {provider_id}"
            )));
        }
        set_api_key(provider_id, key)?;
        for provider in &mut settings.providers {
            if provider.id == provider_id {
                provider.api_key_set = true;
            }
        }
        save_settings(&settings)?;
        *self.settings.lock().unwrap() = settings.clone();
        Ok(settings)
    }

    pub fn clear_api_key(&self, provider_id: &str) -> ForgeResult<Settings> {
        let mut settings = self.settings.lock().unwrap().clone();
        if !settings.providers.iter().any(|p| p.id == provider_id) {
            return Err(ForgeError::not_found(format!(
                "unknown provider: {provider_id}"
            )));
        }
        crate::settings::clear_api_key(provider_id)?;
        for provider in &mut settings.providers {
            if provider.id == provider_id {
                provider.api_key_set = false;
            }
        }
        save_settings(&settings)?;
        *self.settings.lock().unwrap() = settings.clone();
        Ok(settings)
    }

    fn user_op(
        &self,
        op: &str,
        path: &str,
        extra: serde_json::Value,
        changed: Vec<String>,
    ) -> ForgeResult<()> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        if let Ok(mut a) = st.audit.lock() {
            a.append(
                None,
                forge_audit::AuditKind::UserFileOp,
                serde_json::json!({"op": op, "path": path, "detail": extra}),
            )?;
        }
        if !changed.is_empty() {
            self.bus
                .emit(CoreEvent::FsChanged(forge_protocol::FsChanged {
                    paths: changed,
                }));
        }
        self.bus
            .emit(CoreEvent::GitUpdated(git_info(&st.project.root)));
        Ok(())
    }

    pub async fn fs_create_file(&self, path: &str) -> ForgeResult<()> {
        self.require_state()?;
        {
            let guard = self.state.lock().unwrap();
            let st = guard.as_ref().unwrap();
            crate::userfs::create_file(&st.project.root, path)?;
        }
        self.user_op(
            "create_file",
            path,
            serde_json::json!({}),
            vec![path.to_string()],
        )
    }

    pub async fn fs_create_dir(&self, path: &str) -> ForgeResult<()> {
        self.require_state()?;
        {
            let guard = self.state.lock().unwrap();
            let st = guard.as_ref().unwrap();
            crate::userfs::create_dir(&st.project.root, path)?;
        }
        self.user_op(
            "create_dir",
            path,
            serde_json::json!({}),
            vec![path.to_string()],
        )
    }

    pub async fn fs_rename(&self, from: &str, to: &str) -> ForgeResult<()> {
        self.require_state()?;
        {
            let guard = self.state.lock().unwrap();
            let st = guard.as_ref().unwrap();
            crate::userfs::rename(&st.project.root, from, to)?;
        }
        self.user_op(
            "rename",
            from,
            serde_json::json!({"to": to}),
            vec![from.to_string(), to.to_string()],
        )
    }

    pub async fn fs_delete(&self, path: &str, permanent: bool) -> ForgeResult<()> {
        self.require_state()?;
        {
            let guard = self.state.lock().unwrap();
            let st = guard.as_ref().unwrap();
            crate::userfs::delete(&st.project.root, path, permanent)?;
        }
        self.user_op(
            "delete",
            path,
            serde_json::json!({"permanent": permanent}),
            vec![path.to_string()],
        )
    }

    pub async fn fs_copy(&self, from: &str, to: &str) -> ForgeResult<()> {
        self.require_state()?;
        {
            let guard = self.state.lock().unwrap();
            let st = guard.as_ref().unwrap();
            crate::userfs::copy(&st.project.root, from, to)?;
        }
        self.user_op(
            "copy",
            from,
            serde_json::json!({"to": to}),
            vec![from.to_string(), to.to_string()],
        )
    }

    pub async fn fs_write_file(
        &self,
        path: &str,
        content: &str,
        expected_hash: Option<&str>,
    ) -> ForgeResult<String> {
        self.require_state()?;
        let hash = {
            let guard = self.state.lock().unwrap();
            let st = guard.as_ref().unwrap();
            let hash = crate::userfs::write_file(&st.project.root, path, content, expected_hash)?;
            if let Ok(mut idx) = st.index.lock() {
                idx.update_file(path, content);
            }
            if let Ok(mut ov) = st.overlay.lock() {
                if ov.list().iter().any(|p| p.path == path) {
                    let _ = ov.update_by_user(path, content.to_string());
                }
            }
            hash
        };
        self.user_op(
            "write_file",
            path,
            serde_json::json!({"bytes": content.len()}),
            vec![path.to_string()],
        )?;
        Ok(hash)
    }

    pub async fn fs_reveal(&self, path: &str) -> ForgeResult<()> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        crate::userfs::reveal(&st.project.root, path)
    }

    fn staged_view(st: &ProjectState) -> std::collections::BTreeMap<String, String> {
        let mut out = std::collections::BTreeMap::new();
        if let Ok(ov) = st.overlay.lock() {
            for p in ov.list() {
                if p.kind == forge_protocol::ChangeKind::Deleted {
                    continue;
                }
                if let Ok(Some(content)) = ov.read_through(&p.path) {
                    out.insert(p.path, content);
                }
            }
        }
        out
    }

    pub async fn search_files(
        &self,
        query: &str,
        limit: usize,
    ) -> ForgeResult<forge_protocol::SearchFilesResult> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        let staged = Self::staged_view(st);
        Ok(crate::search::search_files(
            &st.project.root,
            query,
            limit,
            &staged,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn search_text(
        &self,
        pattern: &str,
        regex: bool,
        case_sensitive: bool,
        include: Option<&str>,
        exclude: Option<&str>,
        limit: usize,
    ) -> ForgeResult<forge_protocol::SearchTextResult> {
        self.require_state()?;
        let guard = self.state.lock().unwrap();
        let st = guard.as_ref().unwrap();
        let staged = Self::staged_view(st);
        crate::search::search_text(
            &st.project.root,
            pattern,
            regex,
            case_sensitive,
            include,
            exclude,
            limit,
            &staged,
        )
        .map_err(ForgeError::invalid)
    }

    pub fn shutdown(&self) {
        self.term.shutdown();
    }
}

fn language_for(path: &str) -> String {
    let ext = path.rsplit('.').next().unwrap_or("");
    match ext {
        "ts" => "typescript",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "javascript",
        "rs" => "rust",
        "json" => "json",
        "md" => "markdown",
        "toml" => "toml",
        "css" => "css",
        "html" => "html",
        _ => "plaintext",
    }
    .to_string()
}

// Silence: ErrorSource/ErrorItem imported for future enrichment.
#[allow(dead_code)]
fn _phantom(_e: ErrorSource, _i: Option<ErrorItem>, _s: Option<SessionState>) {}
