use super::{ToolDeps, ToolOutcome};
use crate::providers::ToolSpec;
use forge_audit::AuditKind;
use forge_index::check_staged;
use forge_protocol::{Conflict, ConflictStatus};
use serde_json::json;

pub fn spec() -> ToolSpec {
    ToolSpec {
        name: "write_file".to_string(),
        description: "Stage a file for human review. Never writes to disk directly.".to_string(),
        schema: json!({
            "type": "object",
            "properties": {
                "path": { "type": "string" },
                "content": { "type": "string" }
            },
            "required": ["path", "content"]
        }),
    }
}

pub async fn run(deps: &ToolDeps, session_id: &str, args: &serde_json::Value) -> ToolOutcome {
    let Some(path) = args.get("path").and_then(|p| p.as_str()) else {
        return ToolOutcome::Err("missing path".to_string());
    };
    let Some(content) = args.get("content").and_then(|c| c.as_str()) else {
        return ToolOutcome::Err("missing content".to_string());
    };

    // (1) protected path check. `.forge/**` is always protected and cannot be
    // removed by settings (spec 13 W4).
    if let Some(rule) = protected_rule(&deps.settings, path) {
        return ToolOutcome::NeedsUser(Conflict {
            id: format!("protected-{}", uuid::Uuid::new_v4()),
            session_id: session_id.to_string(),
            rule_source: "protectedPaths".to_string(),
            rule,
            description: format!("Agent wants to edit protected file {path}."),
            evidence: vec![path.to_string()],
            proposed_flow: vec![
                "Approve editing this protected file".to_string(),
                "Keep it unchanged".to_string(),
            ],
            reasoning: String::new(),
            status: ConflictStatus::Open,
            created_at: chrono_now_ms(),
        });
    }
    // (2) Stage.
    let pending = match deps.overlay.lock() {
        Ok(mut ov) => match ov.stage(path, content.to_string(), session_id) {
            Ok(p) => p,
            Err(e) => return ToolOutcome::Err(e.message),
        },
        Err(_) => return ToolOutcome::Err("overlay poisoned".to_string()),
    };

    // (3) Audit the staging before any rule check: every staged file is logged,
    // even when the check then asks the user (trust rule 7).
    if let Ok(mut a) = deps.audit.lock() {
        let _ = a.append(
            Some(session_id),
            AuditKind::Staged,
            json!({
                "path": path,
                "additions": pending.additions,
                "deletions": pending.deletions,
            }),
        );
    }

    // (4) Update index with staged content and run the rules check.
    let staged_all: Vec<(String, String)> = match deps.overlay.lock() {
        Ok(ov) => ov
            .list()
            .into_iter()
            .filter_map(|p| ov.read_through(&p.path).ok().flatten().map(|c| (p.path, c)))
            .collect(),
        Err(_) => Vec::new(),
    };
    let violations = {
        let mut idx = match deps.index.lock() {
            Ok(i) => i,
            Err(_) => return ToolOutcome::Err("index poisoned".to_string()),
        };
        idx.update_file(path, content);
        check_staged(&idx, &deps.rules, &staged_all)
    };

    if !violations.is_empty() {
        let conflict =
            forge_index::violation_to_conflict(&violations, session_id, ".forge/rules.toml");
        return ToolOutcome::NeedsUser(conflict);
    }

    ToolOutcome::Ok(format!(
        "staged for review: {} (+{} −{})",
        path, pending.additions, pending.deletions
    ))
}

/// Returns the rule label when the path is protected. `.forge/**` is built in.
pub fn protected_rule(settings: &forge_protocol::Settings, path: &str) -> Option<String> {
    let lower = path.replace('\\', "/").to_ascii_lowercase();
    if lower == ".forge" || lower.starts_with(".forge/") {
        return Some("protected path: .forge/** (always protected)".to_string());
    }
    for pat in &settings.protected_paths {
        if let Ok(g) = globset::Glob::new(pat) {
            if g.compile_matcher().is_match(path) {
                return Some(format!("protected path: {pat}"));
            }
        }
    }
    None
}

fn chrono_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
