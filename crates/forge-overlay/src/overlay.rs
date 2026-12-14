use crate::diff::compute_diff;
use crate::fsio::{atomic_write, read_to_string_opt, safe_join};
use crate::hash::hash_content;
use crate::staged::StagedFile;
use forge_protocol::{ChangeKind, FileDiff, ForgeError, ForgeResult, PendingFile, ReviewStatus};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// In-memory staging area. Agents never write to disk; only `accept` does.
pub struct Overlay {
    root: PathBuf,
    files: BTreeMap<String, StagedFile>,
}

impl Overlay {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            files: BTreeMap::new(),
        }
    }

    /// Stage an agent write. Reads current disk content as `original`.
    /// kind=new if file absent. Re-staging replaces content and resets status to Pending.
    pub fn stage(
        &mut self,
        path: &str,
        content: String,
        session_id: &str,
    ) -> ForgeResult<PendingFile> {
        let abs = safe_join(&self.root, path)?;
        let existing = read_to_string_opt(&abs)?;
        let (kind, original, original_hash) = match existing {
            Some(s) => (
                ChangeKind::Modified,
                Some(s.clone()),
                Some(hash_content(&s)),
            ),
            None => (ChangeKind::New, None, None),
        };
        let staged = StagedFile {
            path: path.to_string(),
            kind,
            original,
            original_hash,
            content,
            session_id: session_id.to_string(),
            status: ReviewStatus::Pending,
            mentioned: false,
        };
        tracing::info!(path, session_id, "staged file");
        let pending = staged.to_pending();
        self.files.insert(path.to_string(), staged);
        Ok(pending)
    }

    /// Stage a delete of an existing file. Errors if the file is not on disk.
    pub fn stage_delete(&mut self, path: &str, session_id: &str) -> ForgeResult<PendingFile> {
        let abs = safe_join(&self.root, path)?;
        let existing = read_to_string_opt(&abs)?
            .ok_or_else(|| ForgeError::not_found(format!("delete of missing file: {path}")))?;
        let staged = StagedFile {
            path: path.to_string(),
            kind: ChangeKind::Deleted,
            original: Some(existing.clone()),
            original_hash: Some(hash_content(&existing)),
            content: String::new(),
            session_id: session_id.to_string(),
            status: ReviewStatus::Pending,
            mentioned: false,
        };
        tracing::info!(path, session_id, "staged delete");
        let pending = staged.to_pending();
        self.files.insert(path.to_string(), staged);
        Ok(pending)
    }

    /// User edited the staged file in the editor. Replaces content, status back to Pending.
    pub fn update_by_user(&mut self, path: &str, content: String) -> ForgeResult<PendingFile> {
        let staged = self
            .files
            .get_mut(path)
            .ok_or_else(|| ForgeError::not_found(format!("no staged file: {path}")))?;
        staged.content = content;
        staged.status = ReviewStatus::Pending;
        // Trust rule: user edits change the hash, so the old reviewed hash no longer accepts.
        Ok(staged.to_pending())
    }

    /// What agents and the UI should see: staged content if present, else disk content.
    pub fn read_through(&self, path: &str) -> ForgeResult<Option<String>> {
        if let Some(s) = self.files.get(path) {
            if matches!(s.kind, ChangeKind::Deleted) {
                return Ok(None);
            }
            return Ok(Some(s.content.clone()));
        }
        let abs = safe_join(&self.root, path)?;
        read_to_string_opt(&abs)
    }

    /// All staged files in a reviewable state, sorted by path.
    pub fn list(&self) -> Vec<PendingFile> {
        self.files
            .values()
            .filter(|f| matches!(f.status, ReviewStatus::Pending | ReviewStatus::Stale))
            .map(|f| f.to_pending())
            .collect()
    }

    pub fn diff(&self, path: &str) -> ForgeResult<FileDiff> {
        let staged = self
            .files
            .get(path)
            .ok_or_else(|| ForgeError::not_found(format!("no staged file: {path}")))?;
        let original = staged.original.as_deref().unwrap_or("");
        Ok(compute_diff(path, original, &staged.content))
    }

    /// THE ONLY function that writes agent content to disk.
    /// - Fails with hashMismatch (marks Stale) if hash_content(staged.content) != expected_hash.
    /// - Fails with hashMismatch (marks Stale) if the file on disk changed since staging.
    pub fn accept(&mut self, path: &str, expected_hash: &str) -> ForgeResult<()> {
        let staged = self
            .files
            .get(path)
            .ok_or_else(|| ForgeError::not_found(format!("no staged file: {path}")))?;

        let actual = staged.proposed_hash();
        if actual != expected_hash {
            self.mark_stale(path);
            return Err(ForgeError::hash_mismatch(format!(
                "staged content hash {actual} != reviewed {expected_hash}"
            )));
        }

        let abs = safe_join(&self.root, path)?;
        // Verify disk hasn't changed since staging (trust rule 3).
        if let Some(orig_hash) = &staged.original_hash {
            let current = read_to_string_opt(&abs)?;
            match current {
                Some(s) if hash_content(&s) == *orig_hash => {}
                _ => {
                    self.mark_stale(path);
                    return Err(ForgeError::hash_mismatch(format!(
                        "disk content for {path} changed since staging"
                    )));
                }
            }
        }

        match staged.kind {
            ChangeKind::Deleted => {
                if abs.exists() {
                    std::fs::remove_file(&abs)
                        .map_err(|e| ForgeError::io(format!("remove {}: {e}", abs.display())))?;
                }
            }
            ChangeKind::New | ChangeKind::Modified => {
                atomic_write(&abs, &staged.content)?;
            }
        }
        tracing::info!(path, "accepted");
        self.files.remove(path);
        Ok(())
    }

    pub fn reject(&mut self, path: &str) -> ForgeResult<()> {
        if self.files.remove(path).is_none() {
            return Err(ForgeError::not_found(format!("no staged file: {path}")));
        }
        tracing::info!(path, "rejected");
        Ok(())
    }

    /// Record which staged paths the agent listed in its final summary.
    /// Files not listed get `mentionedInSummary = false` so the UI can highlight them.
    pub fn mark_mentioned(&mut self, paths: &[String]) {
        for f in self.files.values_mut() {
            f.mentioned = paths.iter().any(|p| p == &f.path);
        }
    }

    pub fn pending_count(&self) -> usize {
        self.files
            .values()
            .filter(|f| matches!(f.status, ReviewStatus::Pending))
            .count()
    }

    fn mark_stale(&mut self, path: &str) {
        if let Some(f) = self.files.get_mut(path) {
            f.status = ReviewStatus::Stale;
        }
    }
}
