use crate::diff::compute_diff;
use crate::hash::hash_content;
use forge_protocol::{ChangeKind, PendingFile, ReviewStatus};

/// One staged edit. Lives in `Overlay.files`, never written to disk directly.
#[derive(Debug, Clone)]
pub struct StagedFile {
    pub path: String,
    pub kind: ChangeKind,
    pub original: Option<String>,
    pub original_hash: Option<String>,
    pub content: String,
    pub session_id: String,
    pub status: ReviewStatus,
    pub mentioned: bool,
}

impl StagedFile {
    pub fn proposed_hash(&self) -> String {
        hash_content(&self.content)
    }

    pub fn to_pending(&self) -> PendingFile {
        let original = self.original.as_deref().unwrap_or("");
        let diff = compute_diff(&self.path, original, &self.content);
        PendingFile {
            path: self.path.clone(),
            kind: self.kind.clone(),
            status: self.status.clone(),
            session_id: self.session_id.clone(),
            original_hash: self.original_hash.clone(),
            proposed_hash: diff.proposed_hash,
            additions: diff.additions,
            deletions: diff.deletions,
            mentioned_in_summary: self.mentioned,
        }
    }
}
