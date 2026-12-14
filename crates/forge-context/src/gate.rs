use crate::loader::{estimate_tokens, load_all};
use crate::manifest::{load_manifest, save_manifest};
use forge_protocol::{ContextFileState, ContextStatus, ForgeError, ForgeResult, GateMode};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Proof that every enabled context file was loaded, in the configured order,
/// before an agent may touch code (trust rule 1).
///
/// The fields are private and the only constructor is `pub(crate)`, so code
/// outside `forge-context` cannot mint a token. This is a compile-time
/// guarantee, not a convention.
///
/// ```compile_fail
/// // A token cannot be forged outside the crate.
/// use forge_context::ContextToken;
/// let _forged = ContextToken { session_id: String::new(), issued_at: 0 };
/// ```
#[derive(Debug, Clone)]
pub struct ContextToken {
    session_id: String,
    issued_at: i64,
}

impl ContextToken {
    pub(crate) fn issue(session_id: &str) -> Self {
        let issued_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        Self {
            session_id: session_id.to_string(),
            issued_at,
        }
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn issued_at(&self) -> i64 {
        self.issued_at
    }
}

#[derive(Debug, Clone, Default)]
pub struct ContextBundle {
    pub text: String,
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

    /// Reload manifest and enabled files. In hard mode a missing file fails the
    /// gate; in warn mode the token is issued and the gap is reported.
    pub fn pass(&self, session_id: &str) -> ForgeResult<(ContextToken, ContextBundle)> {
        let manifest = load_manifest(&self.root)?;
        let result = load_all(&self.root, &manifest)?;
        let mut warnings = Vec::new();

        if !result.missing.is_empty() {
            match manifest.mode {
                GateMode::Hard => {
                    return Err(ForgeError::context_not_loaded(format!(
                        "missing context files: {}",
                        result.missing.join(", ")
                    )));
                }
                GateMode::Warn => {
                    warnings.push(format!(
                        "missing context files (warn mode): {}",
                        result.missing.join(", ")
                    ));
                }
            }
        }

        let mut text = String::new();
        let mut files = Vec::with_capacity(result.loaded.len());
        for f in &result.loaded {
            text.push_str(&format!("=== {} ===\n{}\n", f.name, f.content));
            files.push(f.name.clone());
        }
        let tokens = estimate_tokens(&text);

        tracing::debug!(
            session_id,
            files = files.len(),
            tokens,
            "context gate passed"
        );

        let bundle = ContextBundle {
            text,
            files,
            tokens,
            warnings,
        };
        Ok((ContextToken::issue(session_id), bundle))
    }

    /// Current status of the context files, reflecting what is on disk now.
    pub fn status(&self) -> ForgeResult<ContextStatus> {
        let manifest = load_manifest(&self.root)?;
        let result = load_all(&self.root, &manifest)?;
        let loaded_names: Vec<&str> = result.loaded.iter().map(|f| f.name.as_str()).collect();

        let files: Vec<ContextFileState> = manifest
            .files
            .iter()
            .enumerate()
            .map(|(i, spec)| ContextFileState {
                name: spec.name.clone(),
                path: spec.path.clone(),
                order: i as u32,
                enabled: spec.enabled,
                loaded: loaded_names.contains(&spec.name.as_str()),
            })
            .collect();

        let all_loaded = files.iter().filter(|f| f.enabled).all(|f| f.loaded);
        // Same formatting as `pass`, so the two token counts always agree.
        let mut text = String::new();
        for f in &result.loaded {
            text.push_str(&format!(
                "=== {} ===
{}
",
                f.name, f.content
            ));
        }

        Ok(ContextStatus {
            files,
            all_loaded,
            tokens: estimate_tokens(&text) as u64,
            mode: manifest.mode,
        })
    }

    /// Rewrite the manifest order. Unknown names are rejected.
    pub fn reorder(&self, order: &[String]) -> ForgeResult<ContextStatus> {
        let mut manifest = load_manifest(&self.root)?;
        for name in order {
            if !manifest.files.iter().any(|s| &s.name == name) {
                return Err(ForgeError::not_found(format!(
                    "unknown context file: {name}"
                )));
            }
        }

        let mut reordered = Vec::with_capacity(manifest.files.len());
        for name in order {
            if let Some(spec) = manifest.files.iter().find(|s| &s.name == name) {
                if !reordered
                    .iter()
                    .any(|s: &crate::manifest::ContextSpec| &s.name == name)
                {
                    reordered.push(spec.clone());
                }
            }
        }
        for spec in &manifest.files {
            if !reordered.iter().any(|s| s.name == spec.name) {
                reordered.push(spec.clone());
            }
        }

        manifest.files = reordered;
        save_manifest(&self.root, &manifest)?;
        self.status()
    }
}
