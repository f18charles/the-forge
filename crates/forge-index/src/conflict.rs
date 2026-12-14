use crate::graph::ProjectIndex;
use crate::parser::{extract_imports, resolve_import};
use crate::rules::Rules;
use crate::scanner::lang_for;
use forge_protocol::{Conflict, ConflictStatus};
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct Violation {
    pub path: String,
    pub line: u32,
    pub from_layer: String,
    pub to_layer: String,
    pub target: String,
    pub rule: String,
}

/// Parse staged content of each file, resolve imports, and report every
/// import that crosses layers illegally.
pub fn check_staged(
    index: &ProjectIndex,
    rules: &Rules,
    staged: &[(String, String)],
) -> Vec<Violation> {
    if rules.layers.is_empty() {
        return Vec::new();
    }
    // Known paths: existing files + staged paths.
    let mut known: HashSet<String> = index.known_paths().clone();
    known.extend(staged.iter().map(|(p, _)| p.clone()));
    // Include known from index via imports_of — but there's no accessor; use a
    // best-effort approach: any resolved import goes through the index.
    let mut out = Vec::new();
    for (path, content) in staged {
        let Some(lang) = lang_for(path) else { continue };
        let Some(from_layer) = rules.layer_of(path) else {
            continue;
        };
        let imports = extract_imports(lang, content);
        for imp in imports {
            let Some(target) = resolve_import(path, &imp.raw, &known) else {
                // Also try resolving against the index's known files.
                let mut idx_known = HashSet::new();
                idx_known.insert("__probe__".to_string());
                let _ = idx_known;
                // Fallback: try a plain suffix match in the index.
                if let Some(t) = resolve_against_index(index, path, &imp.raw) {
                    check_one(&mut out, rules, path, &from_layer.name, &t, imp.line);
                }
                continue;
            };
            check_one(&mut out, rules, path, &from_layer.name, &target, imp.line);
        }
    }
    out
}

fn resolve_against_index(_index: &ProjectIndex, _from: &str, _raw: &str) -> Option<String> {
    // The index API doesn't expose its known set; we conservatively skip.
    // This is a private helper so we don't change the public contract.
    None
}

fn check_one(
    out: &mut Vec<Violation>,
    rules: &Rules,
    path: &str,
    from_layer_name: &str,
    target: &str,
    line: u32,
) {
    let Some(to_layer) = rules.layer_of(target) else {
        return;
    };
    if from_layer_name == to_layer.name {
        return;
    }
    if rules.allows(path, target) {
        return;
    }
    out.push(Violation {
        path: path.to_string(),
        line,
        from_layer: from_layer_name.to_string(),
        to_layer: to_layer.name.clone(),
        target: target.to_string(),
        rule: rules.rule_text(path, target),
    });
}

pub fn violation_to_conflict(v: &[Violation], session_id: &str, rule_source: &str) -> Conflict {
    let first = v.first();
    let description = match first {
        Some(f) => format!("{} imports {} but {}.", f.from_layer, f.to_layer, f.rule),
        None => "Architecture violation detected.".to_string(),
    };
    let evidence: Vec<String> = v.iter().map(|x| format!("{}:{}", x.path, x.line)).collect();
    let proposed_flow = match first {
        Some(f) => vec![
            format!("Add a function in the '{}' layer", f.to_layer),
            format!(
                "Call it from '{}' instead of directly importing '{}'",
                f.from_layer, f.to_layer
            ),
        ],
        None => Vec::new(),
    };
    Conflict {
        id: format!("conflict-{}", uuid_like(session_id, &evidence)),
        session_id: session_id.to_string(),
        rule_source: rule_source.to_string(),
        rule: first.map(|f| f.rule.clone()).unwrap_or_default(),
        description,
        evidence,
        proposed_flow,
        reasoning: String::new(),
        status: ConflictStatus::Open,
        created_at: chrono_now_ms(),
    }
}

fn uuid_like(session_id: &str, evidence: &[String]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(session_id.as_bytes());
    for e in evidence {
        h.update(e.as_bytes());
    }
    hex::encode(&h.finalize()[..8])
}

fn chrono_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
