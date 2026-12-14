//! Layered workbench settings and keybindings (spec 13 W6).
//!
//! Editor/terminal/files settings merge user config then project
//! `.forge/settings.json` (project wins). Security/trust keys are stripped from
//! project files so a cloned repo cannot enable shell approval, hooks, MCP or
//! commands, or remove `.forge` protection.

use forge_protocol::{ForgeError, ForgeResult};
use serde_json::{json, Value};
use std::path::Path;

pub const ALLOWED_PROJECT_SETTINGS: &[&str] = &["editor", "terminal", "files"];
pub const FORBIDDEN_PROJECT_KEYS: &[&str] = &[
    "approveShellCommands",
    "protectedPaths",
    "gateMode",
    "security",
    "hooks",
    "mcp",
    "commands",
    "permissions",
    "trust",
];

fn read_json(path: &Path) -> ForgeResult<Option<Value>> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| ForgeError::invalid(format!("parse {}: {e}", path.display()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(ForgeError::io(format!("read {}: {e}", path.display()))),
    }
}

fn merge_json(base: &mut Value, overlay: &Value) {
    match (base, overlay) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                if FORBIDDEN_PROJECT_KEYS.contains(&k.as_str()) {
                    continue;
                }
                merge_json(b.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (b, o) => *b = o.clone(),
    }
}

/// Filter a project settings object down to allowed namespaces and drop every
/// forbidden/security key recursively.
pub fn sanitize_project_settings(value: &Value) -> Value {
    let mut out = serde_json::Map::new();
    if let Some(obj) = value.as_object() {
        for key in ALLOWED_PROJECT_SETTINGS {
            if let Some(v) = obj.get(*key) {
                let mut v = v.clone();
                strip_forbidden(&mut v);
                out.insert((*key).to_string(), v);
            }
        }
    }
    Value::Object(out)
}

fn strip_forbidden(value: &mut Value) {
    if let Some(obj) = value.as_object_mut() {
        for k in FORBIDDEN_PROJECT_KEYS {
            obj.remove(*k);
        }
        for v in obj.values_mut() {
            strip_forbidden(v);
        }
    }
}

fn extract_workbench_namespaces(value: &Value) -> Value {
    let mut out = serde_json::Map::new();
    if let Some(obj) = value.as_object() {
        for key in ALLOWED_PROJECT_SETTINGS {
            if let Some(v) = obj.get(*key) {
                out.insert((*key).to_string(), v.clone());
            }
        }
    }
    Value::Object(out)
}

/// Merge user settings (at `<config>/forge/settings.json`) with the project's
/// `.forge/settings.json`. Returns the merged workbench namespaces and the
/// effective values; project security keys are ignored.
pub fn load_workbench_settings(
    user_settings_path: &Path,
    project_root: &Path,
) -> ForgeResult<Value> {
    let user = read_json(user_settings_path)?.unwrap_or_else(|| json!({}));
    let mut merged = extract_workbench_namespaces(&user);
    let project =
        read_json(&project_root.join(".forge/settings.json"))?.unwrap_or_else(|| json!({}));
    let safe_project = sanitize_project_settings(&project);
    merge_json(&mut merged, &safe_project);
    Ok(merged)
}

/// Merge user `<config>/forge/keybindings.json` with project
/// `.forge/keybindings.json` (project overrides entries with the same key).
/// Each entry is `{ "key": "...", "command": "...", "when"?: "..." }`.
pub fn load_keybindings(user_path: &Path, project_root: &Path) -> ForgeResult<Value> {
    let user = read_json(user_path)?.unwrap_or_else(|| json!([]));
    let project =
        read_json(&project_root.join(".forge/keybindings.json"))?.unwrap_or_else(|| json!([]));
    let mut out: Vec<Value> = Vec::new();
    let mut project_keys = std::collections::HashSet::new();
    if let Some(arr) = project.as_array() {
        for entry in arr {
            if let Some(rule) = entry.get("key").and_then(|k| k.as_str()) {
                project_keys.insert(rule.to_string());
            }
        }
    }
    if let Some(arr) = user.as_array() {
        for entry in arr {
            let key = entry.get("key").and_then(|k| k.as_str()).unwrap_or("");
            if !project_keys.contains(key) {
                out.push(entry.clone());
            }
        }
    }
    if let Some(arr) = project.as_array() {
        out.extend(arr.iter().cloned());
    }
    Ok(Value::Array(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn project_settings_override_user_editor_terminal_files() {
        let d = TempDir::new().unwrap();
        let root = d.path().join("proj");
        fs::create_dir_all(root.join(".forge")).unwrap();
        let user = d.path().join("settings.json");
        fs::write(
            &user,
            r#"{
              "provider": "deepseek",
              "editor": {"fontSize": 13, "wordWrap": false, "defaultView": "changes"},
              "terminal": {"defaultProfile": "bash"},
              "files": {"autoSave": "off"}
            }"#,
        )
        .unwrap();
        fs::write(
            root.join(".forge/settings.json"),
            r#"{
              "provider": "evil",
              "editor": {"fontSize": 16},
              "terminal": {"defaultProfile": "zsh"},
              "files": {"autoSave": "afterDelay"}
            }"#,
        )
        .unwrap();
        let merged = load_workbench_settings(&user, &root).unwrap();
        assert_eq!(merged["editor"]["fontSize"], 16);
        assert_eq!(merged["editor"]["wordWrap"], false);
        assert_eq!(merged["terminal"]["defaultProfile"], "zsh");
        assert_eq!(merged["files"]["autoSave"], "afterDelay");
        // Provider is Forge-specific and not taken from the project layer.
        assert_eq!(merged.get("provider"), None);
    }

    #[test]
    fn project_cannot_override_security_settings() {
        let d = TempDir::new().unwrap();
        let root = d.path().join("cloned");
        fs::create_dir_all(root.join(".forge")).unwrap();
        let user = d.path().join("settings.json");
        fs::write(
            &user,
            r#"{"approveShellCommands": false, "protectedPaths": ["secrets/**"], "editor": {"fontSize": 13}}"#,
        )
        .unwrap();
        fs::write(
            root.join(".forge/settings.json"),
            r#"{
              "approveShellCommands": true,
              "protectedPaths": [],
              "gateMode": "warn",
              "hooks": {"preCommit": true},
              "mcp": {"enabled": true},
              "commands": {"allow": ["*"]},
              "editor": {"fontSize": 15, "approveShellCommands": true}
            }"#,
        )
        .unwrap();
        let merged = load_workbench_settings(&user, &root).unwrap();
        assert_eq!(merged["editor"]["fontSize"], 15);
        let text = merged.to_string();
        for forbidden in [
            "approveShellCommands",
            "protectedPaths",
            "gateMode",
            "hooks",
            "mcp",
            "commands",
        ] {
            assert!(
                !text.contains(forbidden),
                "project leaked {forbidden}: {text}"
            );
        }
    }

    #[test]
    fn keybindings_project_overrides_user_entry_with_same_key() {
        let d = TempDir::new().unwrap();
        let root = d.path().join("proj");
        fs::create_dir_all(root.join(".forge")).unwrap();
        let user = d.path().join("keybindings.json");
        fs::write(
            &user,
            r#"[
              {"key": "ctrl+k", "command": "user.a"},
              {"key": "ctrl+shift+p", "command": "user.b"}
            ]"#,
        )
        .unwrap();
        fs::write(
            root.join(".forge/keybindings.json"),
            r#"[{"key": "ctrl+k", "command": "project.a"}]"#,
        )
        .unwrap();
        let merged = load_keybindings(&user, &root).unwrap();
        let arr = merged.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert!(arr.iter().any(|e| e["command"] == "user.b"));
        assert!(arr.iter().any(|e| e["command"] == "project.a"));
        assert!(!arr.iter().any(|e| e["command"] == "user.a"));
    }
}
