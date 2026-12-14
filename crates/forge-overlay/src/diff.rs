use crate::hash::hash_content;
use forge_protocol::{DiffLine, DiffOp, FileDiff};
use similar::{ChangeTag, TextDiff};

/// Line diff between `original` and `proposed`. Counts are additions/deletions.
/// Trailing-newline handling: we split on '\n' and drop a trailing empty element
/// so we never invent a phantom last line.
pub fn compute_diff(path: &str, original: &str, proposed: &str) -> FileDiff {
    let mut lines = Vec::new();
    let mut additions: u32 = 0;
    let mut deletions: u32 = 0;
    let mut old_no: u32 = 1;
    let mut new_no: u32 = 1;

    let diff = TextDiff::from_lines(original, proposed);
    for change in diff.iter_all_changes() {
        let text = change.value().trim_end_matches('\n').to_string();
        match change.tag() {
            ChangeTag::Equal => {
                lines.push(DiffLine {
                    op: DiffOp::Context,
                    old_no: Some(old_no),
                    new_no: Some(new_no),
                    text,
                });
                old_no += 1;
                new_no += 1;
            }
            ChangeTag::Delete => {
                deletions += 1;
                lines.push(DiffLine {
                    op: DiffOp::Remove,
                    old_no: Some(old_no),
                    new_no: None,
                    text,
                });
                old_no += 1;
            }
            ChangeTag::Insert => {
                additions += 1;
                lines.push(DiffLine {
                    op: DiffOp::Add,
                    old_no: None,
                    new_no: Some(new_no),
                    text,
                });
                new_no += 1;
            }
        }
    }

    // If the file did not end with a newline, `from_lines` still yields a final
    // segment without a trailing '\n'; that is a real line. If the input ended
    // with '\n', we get an empty trailing segment we already dropped via
    // trim_end_matches('\n') — but `similar` does not emit a phantom line, so we
    // do not need to strip anything further. The trim above only strips the
    // newline marker, not empty lines.
    let _ = (old_no, new_no);

    FileDiff {
        path: path.to_string(),
        original: original.to_string(),
        proposed: proposed.to_string(),
        proposed_hash: hash_content(proposed),
        lines,
        additions,
        deletions,
    }
}
