use super::{ToolDeps, ToolOutcome};
use crate::providers::ToolSpec;
use globset::Glob;
use regex::Regex;
use serde_json::json;

pub fn spec() -> ToolSpec {
    ToolSpec {
        name: "search".to_string(),
        description:
            "Regex search across project files. Returns up to 50 matches as path:line: text."
                .to_string(),
        schema: json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string" },
                "glob": { "type": "string" }
            },
            "required": ["pattern"]
        }),
    }
}

pub async fn run(deps: &ToolDeps, args: &serde_json::Value) -> ToolOutcome {
    let Some(pattern) = args.get("pattern").and_then(|p| p.as_str()) else {
        return ToolOutcome::Err("missing pattern".to_string());
    };
    let glob_pat = args.get("glob").and_then(|g| g.as_str());
    let glob = match glob_pat {
        Some(g) => match Glob::new(g) {
            Ok(g) => Some(g.compile_matcher()),
            Err(e) => return ToolOutcome::Err(format!("bad glob: {e}")),
        },
        None => None,
    };
    let re = match Regex::new(pattern) {
        Ok(r) => r,
        Err(e) => return ToolOutcome::Err(format!("bad regex: {e}")),
    };
    let ov = match deps.overlay.lock() {
        Ok(o) => o,
        Err(_) => return ToolOutcome::Err("overlay poisoned".to_string()),
    };
    let mut out = String::new();
    let mut count = 0usize;
    // Walk project.
    let walker = ignore::WalkBuilder::new(&deps.root)
        .hidden(false)
        .git_ignore(true)
        .filter_entry(|e| {
            let n = e.file_name().to_string_lossy();
            n != ".forge" && n != "node_modules" && n != "target" && n != ".git"
        })
        .build();
    for entry in walker.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let rel = match p.strip_prefix(&deps.root) {
            Ok(r) => r.to_string_lossy().replace('\\', "/"),
            Err(_) => continue,
        };
        if let Some(g) = &glob {
            if !g.is_match(&rel) {
                continue;
            }
        }
        let content = match ov.read_through(&rel) {
            Ok(Some(c)) => c,
            _ => continue,
        };
        for (i, line) in content.lines().enumerate() {
            if re.is_match(line) {
                out.push_str(&format!("{}:{}: {}\n", rel, i + 1, line));
                count += 1;
                if count >= 50 {
                    out.push_str("[truncated at 50 matches]\n");
                    return ToolOutcome::Ok(out);
                }
            }
        }
    }
    if out.is_empty() {
        ToolOutcome::Ok("(no matches)".to_string())
    } else {
        ToolOutcome::Ok(out)
    }
}
