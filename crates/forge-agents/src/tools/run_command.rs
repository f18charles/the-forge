use super::{ToolDeps, ToolOutcome};
use crate::providers::ToolSpec;
use forge_protocol::{Conflict, ConflictStatus};
use serde_json::json;
use std::time::Duration;

pub fn spec() -> ToolSpec {
    ToolSpec {
        name: "run_command".to_string(),
        description: "Run a shell command in the project root. Returns exit code and output tail."
            .to_string(),
        schema: json!({
            "type": "object",
            "properties": {
                "command": { "type": "string" },
                "approved": { "type": "boolean" }
            },
            "required": ["command"]
        }),
    }
}

pub async fn run(deps: &ToolDeps, args: &serde_json::Value) -> ToolOutcome {
    let Some(cmd) = args.get("command").and_then(|c| c.as_str()) else {
        return ToolOutcome::Err("missing command".to_string());
    };
    let approved_arg = args
        .get("approved")
        .and_then(|b| b.as_bool())
        .unwrap_or(false);
    let already_approved = deps
        .approved_commands
        .lock()
        .map(|set| set.contains(cmd))
        .unwrap_or(false);
    let approved = approved_arg || already_approved;

    if deps.settings.approve_shell_commands && !approved {
        return ToolOutcome::NeedsUser(Conflict {
            id: format!("shell-{}", uuid::Uuid::new_v4()),
            session_id: String::new(),
            rule_source: "shell".to_string(),
            rule: "approveShellCommands".to_string(),
            description: format!("Agent wants to run: {cmd}"),
            evidence: vec![cmd.to_string()],
            proposed_flow: vec![format!("Run `{cmd}`"), "Cancel the command".to_string()],
            reasoning: String::new(),
            status: ConflictStatus::Open,
            created_at: now_ms(),
        });
    }

    let before = crate::rules_guard::snapshot(&deps.root);
    let result = deps
        .term
        .run_to_completion(cmd, Duration::from_secs(120))
        .await;
    let conflict = {
        let mut guard = deps.audit.lock().ok();
        crate::rules_guard::guard_after_command(&deps.root, &before, guard.as_deref_mut())
    };
    if let Some(conflict) = conflict {
        return ToolOutcome::NeedsUser(conflict);
    }
    match result {
        Ok(r) => {
            let code = r
                .exit_code
                .map(|c| c.to_string())
                .unwrap_or_else(|| "timeout".to_string());
            ToolOutcome::Ok(format!("exit {code}\n{}", r.output))
        }
        Err(e) => ToolOutcome::Err(e.message),
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
