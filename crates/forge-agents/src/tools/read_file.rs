use super::{ToolDeps, ToolOutcome};
use crate::providers::ToolSpec;
use serde_json::json;

const CAP: usize = 200 * 1024;

pub fn spec() -> ToolSpec {
    ToolSpec {
        name: "read_file".to_string(),
        description: "Read a project-relative file. Returns its content.".to_string(),
        schema: json!({
            "type": "object",
            "properties": { "path": { "type": "string" } },
            "required": ["path"]
        }),
    }
}

pub async fn run(deps: &ToolDeps, args: &serde_json::Value) -> ToolOutcome {
    let Some(path) = args.get("path").and_then(|p| p.as_str()) else {
        return ToolOutcome::Err("missing path".to_string());
    };
    let ov = match deps.overlay.lock() {
        Ok(o) => o,
        Err(_) => return ToolOutcome::Err("overlay poisoned".to_string()),
    };
    match ov.read_through(path) {
        Ok(Some(mut s)) => {
            if s.len() > CAP {
                s.truncate(CAP);
                s.push_str("\n[truncated]");
            }
            ToolOutcome::Ok(s)
        }
        Ok(None) => ToolOutcome::Err(format!("not found: {path}")),
        Err(e) => ToolOutcome::Err(e.message),
    }
}
