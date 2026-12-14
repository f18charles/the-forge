//! W4: project rules are protected from silent shell changes and agent edits.

use forge_agents::rules_guard::{guard_after_command, snapshot};
use forge_agents::tools::{write_file, ToolDeps, ToolOutcome};
use forge_audit::{AuditKind, AuditLog};
use forge_context::{ContextGate, ContextManifest, ContextSpec};
use forge_index::{ProjectIndex, Rules};
use forge_overlay::Overlay;
use forge_protocol::{GateMode, Settings};
use forge_term::TermManager;
use std::fs;
use std::sync::{Arc, Mutex};
use tempfile::TempDir;

fn make_project() -> TempDir {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join(".forge/context")).unwrap();
    let manifest = ContextManifest {
        mode: GateMode::Hard,
        files: vec![ContextSpec {
            name: "AGENTS.md".into(),
            path: "context/AGENTS.md".into(),
            enabled: true,
        }],
    };
    let _ = manifest;
    fs::write(
        root.join(".forge/context.toml"),
        "mode = \"hard\"\n\n[[files]]\nname = \"AGENTS.md\"\npath = \"context/AGENTS.md\"\nenabled = true\n",
    )
    .unwrap();
    fs::write(root.join(".forge/context/AGENTS.md"), "# Rules\n").unwrap();
    fs::write(root.join(".forge/rules.toml"), "mode = \"hard\"\n").unwrap();
    dir
}

fn tool_deps(root: &std::path::Path) -> (ToolDeps, Arc<Mutex<AuditLog>>) {
    let (tx, _rx) = tokio::sync::broadcast::channel(8);
    let audit = Arc::new(Mutex::new(
        AuditLog::open(root.join(".forge/audit.log")).unwrap(),
    ));
    let deps = ToolDeps {
        root: root.to_path_buf(),
        overlay: Arc::new(Mutex::new(Overlay::new(root.to_path_buf()))),
        index: Arc::new(Mutex::new(ProjectIndex::build(root))),
        rules: Arc::new(Rules::load(root).unwrap_or_else(|_| {
            fs::write(root.join(".forge/rules.toml"), "").ok();
            Rules::load(root).unwrap()
        })),
        term: Arc::new(TermManager::new(root.to_path_buf(), tx)),
        audit: audit.clone(),
        settings: Settings::default(),
        approved_commands: Arc::new(Mutex::new(Default::default())),
    };
    (deps, audit)
}

#[tokio::test]
async fn shell_command_that_edits_rules_is_reverted_and_raises_conflict() {
    let dir = make_project();
    let root = dir.path();
    let (deps, audit) = tool_deps(root);
    let before = snapshot(root);
    assert!(before.files.contains_key(".forge/rules.toml"));

    // A fake command that edits .forge/rules.toml (UTF-8 on both shells).
    let cmd = if cfg!(windows) {
        "Add-Content -Path .forge/rules.toml -Value '# tampered' -Encoding Ascii"
    } else {
        "echo '# tampered' >> .forge/rules.toml"
    };
    let _ = deps
        .term
        .run_to_completion(cmd, std::time::Duration::from_secs(30))
        .await
        .unwrap();
    // Confirm the command really changed the file before the guard.
    assert!(fs::read_to_string(root.join(".forge/rules.toml"))
        .unwrap()
        .contains("# tampered"));

    let conflict = {
        let mut a = audit.lock().unwrap();
        guard_after_command(root, &before, Some(&mut a))
    }
    .expect("guard should raise a conflict");
    assert_eq!(conflict.rule_source, "projectRules");
    assert_eq!(conflict.rule, "projectRulesChanged");
    assert!(conflict.description.contains("modified your project rules"));
    assert!(conflict.reasoning.contains("tampered"));
    assert!(conflict.proposed_flow.iter().any(|f| f.contains("Revert")));
    assert_eq!(
        fs::read_to_string(root.join(".forge/rules.toml")).unwrap(),
        "mode = \"hard\"\n",
        "rules must be restored"
    );

    let entries = audit.lock().unwrap().tail(10).unwrap();
    assert!(entries.iter().any(|e| e.kind == AuditKind::RulesModified));
}

#[tokio::test]
async fn run_command_tool_turns_rule_change_into_conflict() {
    let dir = make_project();
    let root = dir.path();
    let (deps, _audit) = tool_deps(root);
    let command = if cfg!(windows) {
        "Add-Content -Path .forge/rules.toml -Value '# changed' -Encoding Ascii"
    } else {
        "echo '# changed' >> .forge/rules.toml"
    };
    let args = serde_json::json!({
        "command": command,
        "approved": true
    });
    match forge_agents::tools::run_command::run(&deps, &args).await {
        ToolOutcome::NeedsUser(c) => {
            assert_eq!(c.rule, "projectRulesChanged");
            assert_eq!(
                fs::read_to_string(root.join(".forge/rules.toml")).unwrap(),
                "mode = \"hard\"\n"
            );
        }
        _ => panic!("expected a project rules conflict"),
    }
}

#[tokio::test]
async fn agent_edit_of_forge_is_always_protected() {
    let dir = make_project();
    let root = dir.path();
    let (deps, _audit) = tool_deps(root);
    assert!(deps.settings.protected_paths.is_empty());
    let args = serde_json::json!({
        "path": ".forge/rules.toml",
        "content": "changed"
    });
    match write_file::run(&deps, "s1", &args).await {
        ToolOutcome::NeedsUser(c) => {
            assert_eq!(c.rule_source, "protectedPaths");
            assert!(c.rule.contains(".forge"));
            assert_eq!(
                fs::read_to_string(root.join(".forge/rules.toml")).unwrap(),
                "mode = \"hard\"\n"
            );
        }
        _ => panic!("expected protected path conflict"),
    }
    // Also covered by ContextGate import (keeps the dependency list honest).
    let _gate = ContextGate::new(root.to_path_buf());
}
