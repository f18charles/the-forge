use super::{ToolDeps, ToolOutcome};
use crate::providers::ToolSpec;
use serde_json::json;

pub fn spec() -> ToolSpec {
    ToolSpec {
        name: "list_dir".to_string(),
        description:
            "List a project-relative directory to depth 2. Respects .gitignore. Skips .forge."
                .to_string(),
        schema: json!({
            "type": "object",
            "properties": { "path": { "type": "string" } },
            "required": ["path"]
        }),
    }
}

pub async fn run(deps: &ToolDeps, args: &serde_json::Value) -> ToolOutcome {
    let path = args.get("path").and_then(|p| p.as_str()).unwrap_or("");
    let base = if path.is_empty() {
        deps.root.clone()
    } else {
        match forge_overlay::safe_join(&deps.root, path) {
            Ok(p) => p,
            Err(e) => return ToolOutcome::Err(e.message),
        }
    };
    let walker = ignore::WalkBuilder::new(&base)
        .max_depth(Some(2))
        .hidden(false)
        .git_ignore(true)
        .filter_entry(|e| e.file_name() != ".forge")
        .build();
    let mut out = String::new();
    for entry in walker.flatten() {
        let p = entry.path();
        if p == base {
            continue;
        }
        let rel = p.strip_prefix(&deps.root).unwrap_or(p);
        let s = rel.to_string_lossy().replace('\\', "/");
        if p.is_dir() {
            out.push_str(&s);
            out.push_str("/\n");
        } else {
            out.push_str(&s);
            out.push('\n');
        }
    }
    if out.is_empty() {
        return ToolOutcome::Ok("(empty)".to_string());
    }
    ToolOutcome::Ok(out)
}
