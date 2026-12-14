//! Agent tools. A `ToolSet` can only be constructed from a `ContextToken`,
//! which only the context gate issues — trust rule 1 enforced by the type system.

pub mod list_dir;
pub mod raise_conflict;
pub mod read_file;
pub mod run_command;
pub mod search;
pub mod write_file;

use crate::providers::ToolSpec;
use forge_audit::{AuditKind, AuditLog};
use forge_context::ContextToken;
use forge_index::{ProjectIndex, Rules};
use forge_overlay::Overlay;
use forge_protocol::{Conflict, Settings};
use forge_term::TermManager;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct ToolDeps {
    pub root: PathBuf,
    pub overlay: Arc<Mutex<Overlay>>,
    pub index: Arc<Mutex<ProjectIndex>>,
    pub rules: Arc<Rules>,
    pub term: Arc<TermManager>,
    pub audit: Arc<Mutex<AuditLog>>,
    pub settings: Settings,
    /// Commands the user already approved in this project; never ask twice.
    pub approved_commands: Arc<Mutex<HashSet<String>>>,
}

pub enum ToolOutcome {
    Ok(String),
    NeedsUser(Conflict),
    Err(String),
}

pub struct ToolSet {
    session_id: String,
    deps: ToolDeps,
    _token: ContextToken,
}

impl ToolSet {
    pub fn new(token: ContextToken, deps: ToolDeps, session_id: String) -> Self {
        Self {
            session_id,
            deps,
            _token: token,
        }
    }

    pub fn specs(&self) -> Vec<ToolSpec> {
        vec![
            read_file::spec(),
            list_dir::spec(),
            search::spec(),
            write_file::spec(),
            run_command::spec(),
            raise_conflict::spec(),
        ]
    }

    pub async fn call(&self, name: &str, args: serde_json::Value) -> ToolOutcome {
        self.audit(name, &args);
        match name {
            "read_file" => read_file::run(&self.deps, &args).await,
            "list_dir" => list_dir::run(&self.deps, &args).await,
            "search" => search::run(&self.deps, &args).await,
            "write_file" => write_file::run(&self.deps, &self.session_id, &args).await,
            "run_command" => run_command::run(&self.deps, &args).await,
            "raise_conflict" => raise_conflict::run(&self.deps, &self.session_id, &args).await,
            other => ToolOutcome::Err(format!("unknown tool: {other}")),
        }
    }

    fn audit(&self, name: &str, args: &serde_json::Value) {
        let path = args.get("path").and_then(|p| p.as_str()).unwrap_or("");
        let cmd = args.get("command").and_then(|p| p.as_str()).unwrap_or("");
        let pattern = args.get("pattern").and_then(|p| p.as_str()).unwrap_or("");
        let detail = serde_json::json!({
            "tool": name,
            "path": path,
            "command": cmd,
            "pattern": pattern,
        });
        if let Ok(mut a) = self.deps.audit.lock() {
            let _ = a.append(Some(&self.session_id), AuditKind::ToolCall, detail);
        }
    }
}
