use super::{ToolDeps, ToolOutcome};
use crate::providers::ToolSpec;
use forge_protocol::{Conflict, ConflictStatus};
use serde_json::json;

pub fn spec() -> ToolSpec {
    ToolSpec {
        name: "raise_conflict".to_string(),
        description: "Report an architecture contradiction the agent noticed. Suspends the loop until the user decides.".to_string(),
        schema: json!({
            "type": "object",
            "properties": {
                "ruleSource": { "type": "string" },
                "rule": { "type": "string" },
                "description": { "type": "string" },
                "evidence": { "type": "array", "items": { "type": "string" } },
                "proposedFlow": { "type": "array", "items": { "type": "string" } },
                "reasoning": { "type": "string" }
            },
            "required": ["ruleSource", "rule", "description", "proposedFlow", "reasoning"]
        }),
    }
}

pub async fn run(deps: &ToolDeps, session_id: &str, args: &serde_json::Value) -> ToolOutcome {
    let _ = deps;
    let rule_source = args
        .get("ruleSource")
        .and_then(|s| s.as_str())
        .unwrap_or(".forge/rules.toml");
    let rule = args.get("rule").and_then(|s| s.as_str()).unwrap_or("");
    let description = args
        .get("description")
        .and_then(|s| s.as_str())
        .unwrap_or("");
    let evidence: Vec<String> = args
        .get("evidence")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let proposed_flow: Vec<String> = args
        .get("proposedFlow")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let reasoning = args.get("reasoning").and_then(|s| s.as_str()).unwrap_or("");

    ToolOutcome::NeedsUser(Conflict {
        id: format!("agent-{}", uuid::Uuid::new_v4()),
        session_id: session_id.to_string(),
        rule_source: rule_source.to_string(),
        rule: rule.to_string(),
        description: description.to_string(),
        evidence,
        proposed_flow,
        reasoning: reasoning.to_string(),
        status: ConflictStatus::Open,
        created_at: now_ms(),
    })
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
