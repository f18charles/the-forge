//! The context gate.
//!
//! Trust rule 1: no agent tool can exist until every enabled context file has
//! been loaded, in the configured order. The proof of that is a
//! [`ContextToken`], and the only code that can create one is
//! [`ContextGate::pass`] in this module.

use crate::loader::{estimate_tokens, load_all};
use crate::manifest::{load_manifest, save_manifest};
use forge_protocol::{ContextFileState, ContextStatus, ForgeError, ForgeResult, GateMode};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::warn;

/// Proof that the context files were read for one session.
///
/// The fields are private and there is no public constructor, so code outside
/// this module cannot forge a token. Anything that needs to prove the gate was
/// passed (for example `ToolSet::new`) takes a `ContextToken` by value.
///
/// ```compile_fail
/// use forge_context::ContextToken;
/// // Private fields: a token cannot be built by hand.
/// let _forged = ContextToken { session_id: String::new(), issued_at: 1 };
/// ```
#[derive(Debug, Clone)]
pub struct ContextToken {
    session_id: String,
    issued_at: i64,
}

impl ContextToken {
    /// Private on purpose (not even `pub(crate)`): only `ContextGate::pass`,
    /// in this module, can mint a token.
    fn issue(session_id: &str) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(1);
        Self {
            session_id: session_id.to_string(),
            issued_at: now.max(1),
        }
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    /// Unix milliseconds.
    pub fn issued_at(&self) -> i64 {
        self.issued_at
    }
}

/// What the agent reads before it may touch code.
#[derive(Debug, Clone)]
pub struct ContextBundle {
    /// Each file as `=== <name> ===\n<content>\n`, in run order.
    pub text: String,
    /// Names of the files that were loaded, in run order.
    pub files: Vec<String>,
    pub tokens: u32,
    pub warnings: Vec<String>,
}

pub struct ContextGate {
    root: PathBuf,
}

impl ContextGate {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Reload the manifest and every enabled context file, then issue a token.
    ///
    /// * `hard` mode: any missing enabled file fails with `contextNotLoaded`.
    /// * `warn` mode: the token is still issued and the missing names are
    ///   returned in `bundle.warnings` so the caller can surface and audit them.
    pub fn pass(&self, session_id: &str) -> ForgeResult<(ContextToken, ContextBundle)> {
        let manifest = load_manifest(&self.root)?;
        let result = load_all(&self.root, &manifest)?;
        let mut warnings = Vec::new();

        if !result.missing.is_empty() {
            let list = result.missing.join(", ");
            match manifest.mode {
                GateMode::Hard => {
                    return Err(ForgeError::context_not_loaded(format!(
                        "missing context files: {list}"
                    )));
                }
                GateMode::Warn => {
                    warn!(missing = %list, "context gate passed in warn mode with missing files");
                    warnings.push(format!("missing context files: {list}"));
                }
            }
        }

        if result.loaded.is_empty() {
            // Not an error (the user may have disabled every file), but it
            // means the agent starts with no project rules, so make it visible.
            warnings.push("no context files are enabled; the agent has no project rules".to_string());
        }

        let mut text = String::new();
        let mut files = Vec::with_capacity(result.loaded.len());
        for f in &result.loaded {
            text.push_str("=== ");
            text.push_str(&f.name);
            text.push_str(" ===\n");
            text.push_str(&f.content);
            text.push('\n');
            files.push(f.name.clone());
        }
        let tokens = estimate_tokens(&text);

        let token = ContextToken::issue(session_id);
        Ok((
            token,
            ContextBundle {
                text,
                files,
                tokens,
                warnings,
            },
        ))
    }

    /// Current state of the context files as the UI shows it. `loaded` is true
    /// when the file is enabled and exists on disk right now.
    pub fn status(&self) -> ForgeResult<ContextStatus> {
        let manifest = load_manifest(&self.root)?;
        let result = load_all(&self.root, &manifest)?;

        let files = manifest
            .files
            .iter()
            .enumerate()
            .map(|(i, spec)| ContextFileState {
                name: spec.name.clone(),
                path: spec.path.clone(),
                order: i as u32,
                enabled: spec.enabled,
                loaded: spec.enabled && result.loaded.iter().any(|l| l.name == spec.name),
            })
            .collect();

        let tokens: u64 = result
            .loaded
            .iter()
            .map(|f| estimate_tokens(&f.content) as u64)
            .sum();

        Ok(ContextStatus {
            files,
            all_loaded: result.missing.is_empty(),
            tokens,
            mode: manifest.mode,
        })
    }

    /// Rewrite the run order. Unknown or duplicate names are rejected. Files
    /// not mentioned keep their relative order and go after the listed ones.
    pub fn reorder(&self, order: &[String]) -> ForgeResult<ContextStatus> {
        let mut manifest = load_manifest(&self.root)?;

        let mut seen: HashSet<&str> = HashSet::new();
        let mut new_files = Vec::with_capacity(manifest.files.len());
        for name in order {
            if !seen.insert(name.as_str()) {
                return Err(ForgeError::invalid(format!(
                    "duplicate context file in order: {name}"
                )));
            }
            let spec = manifest
                .files
                .iter()
                .find(|s| &s.name == name)
                .ok_or_else(|| ForgeError::invalid(format!("unknown context file: {name}")))?;
            new_files.push(spec.clone());
        }
        for spec in &manifest.files {
            if !seen.contains(spec.name.as_str()) {
                new_files.push(spec.clone());
            }
        }

        manifest.files = new_files;
        save_manifest(&self.root, &manifest)?;
        self.status()
    }
}