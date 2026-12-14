//! Rule-integrity guard for shell commands (spec 13 W4).
//!
//! Before/after every executed shell command we snapshot `.forge/context/**`,
//! `.forge/rules.toml` and `.forge/context.toml`. If any bytes changed, the
//! snapshot is restored immediately, the change is audited and a conflict card
//! is raised with the attempted diff.

use forge_audit::{AuditKind, AuditLog};
use forge_protocol::{Conflict, ConflictStatus};
use similar::TextDiff;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct RuleSnapshot {
    pub files: BTreeMap<String, String>,
}

fn collect(root: &Path, rel: &str, out: &mut BTreeMap<String, String>) {
    let abs = root.join(rel);
    if abs.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&abs) {
            let mut names: Vec<_> = entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            names.sort();
            for name in names {
                collect(root, &format!("{rel}/{name}"), out);
            }
        }
    } else if abs.is_file() {
        if let Ok(text) = std::fs::read_to_string(&abs) {
            out.insert(rel.to_string(), text);
        }
    }
}

pub fn snapshot(root: &Path) -> RuleSnapshot {
    let mut files = BTreeMap::new();
    collect(root, ".forge/context", &mut files);
    collect(root, ".forge/rules.toml", &mut files);
    collect(root, ".forge/context.toml", &mut files);
    RuleSnapshot { files }
}

pub fn changed_paths(before: &RuleSnapshot, after: &RuleSnapshot) -> Vec<String> {
    let mut paths = Vec::new();
    for (path, content) in &after.files {
        if before.files.get(path) != Some(content) {
            paths.push(path.clone());
        }
    }
    for path in before.files.keys() {
        if !after.files.contains_key(path) {
            paths.push(path.clone());
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

fn diff_text(path: &str, before: &str, after: &str) -> String {
    let diff = TextDiff::from_lines(before, after);
    let body: String = diff
        .unified_diff()
        .context_radius(2)
        .header(&format!("a/{path}"), &format!("b/{path}"))
        .to_string();
    body.lines()
        .map(|l| format!("{path}: {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn restore(root: &Path, before: &RuleSnapshot, after: &RuleSnapshot) {
    // Remove files that the command created inside the guarded set.
    for path in after.files.keys() {
        if !before.files.contains_key(path) {
            let abs: PathBuf = root.join(path);
            let _ = std::fs::remove_file(abs);
        }
    }
    for (path, content) in &before.files {
        let abs = root.join(path);
        if let Some(parent) = abs.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(abs, content.as_bytes());
    }
}

/// Detect rule changes after a shell command, revert them, audit, and return a
/// conflict card describing the attempted diff.
pub fn guard_after_command(
    root: &Path,
    before: &RuleSnapshot,
    mut audit: Option<&mut AuditLog>,
) -> Option<Conflict> {
    let after = snapshot(root);
    let paths = changed_paths(before, &after);
    if paths.is_empty() {
        return None;
    }
    let mut diffs = Vec::new();
    for path in &paths {
        let old = before.files.get(path).map(String::as_str).unwrap_or("");
        let new = after.files.get(path).map(String::as_str).unwrap_or("");
        diffs.push(diff_text(path, old, new));
    }
    restore(root, before, &after);
    if let Some(a) = audit.as_deref_mut() {
        let _ = a.append(
            None,
            AuditKind::RulesModified,
            serde_json::json!({"paths": paths, "reverted": true}),
        );
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let mut evidence = paths.clone();
    evidence.push(diffs.join("\n"));
    Some(Conflict {
        id: format!("rules-{}", uuid::Uuid::new_v4()),
        session_id: String::new(),
        rule_source: "projectRules".to_string(),
        rule: "projectRulesChanged".to_string(),
        description: "A command modified your project rules — changes were reverted".to_string(),
        evidence,
        proposed_flow: vec![
            "Project rules restored (Revert)".to_string(),
            "Review the attempted diff".to_string(),
        ],
        reasoning: diffs.join("\n"),
        status: ConflictStatus::Open,
        created_at: now,
    })
}
