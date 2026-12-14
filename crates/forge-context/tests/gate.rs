use forge_context::{ContextGate, ContextManifest, ContextSpec};
use forge_protocol::GateMode;
use std::fs;
use tempfile::TempDir;

fn write_ctx(root: &std::path::Path, name: &str, body: &str) {
    let dir = root.join(".forge").join("context");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(name), body).unwrap();
}

fn write_manifest(root: &std::path::Path, mode: GateMode) {
    let m = ContextManifest {
        mode,
        files: vec![
            ContextSpec {
                name: "AGENTS.md".into(),
                path: "context/AGENTS.md".into(),
                enabled: true,
            },
            ContextSpec {
                name: "skills.md".into(),
                path: "context/skills.md".into(),
                enabled: true,
            },
            ContextSpec {
                name: "ARCHITECTURE.md".into(),
                path: "context/ARCHITECTURE.md".into(),
                enabled: true,
            },
            ContextSpec {
                name: "conventions.md".into(),
                path: "context/conventions.md".into(),
                enabled: true,
            },
        ],
    };
    let dir = root.join(".forge");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("context.toml"),
        toml::to_string_pretty(&m).unwrap(),
    )
    .unwrap();
}

#[test]
fn hard_mode_missing_file_fails() {
    let d = TempDir::new().unwrap();
    write_manifest(d.path(), GateMode::Hard);
    write_ctx(d.path(), "AGENTS.md", "a");
    write_ctx(d.path(), "skills.md", "b");
    // missing ARCHITECTURE.md and conventions.md
    let gate = ContextGate::new(d.path().to_path_buf());
    let err = gate.pass("s1").unwrap_err();
    assert!(matches!(
        err.code,
        forge_protocol::ErrorCode::ContextNotLoaded
    ));
}

#[test]
fn warn_mode_succeeds_with_warnings() {
    let d = TempDir::new().unwrap();
    write_manifest(d.path(), GateMode::Warn);
    write_ctx(d.path(), "AGENTS.md", "a");
    let gate = ContextGate::new(d.path().to_path_buf());
    let (_tok, b) = gate.pass("s1").unwrap();
    assert!(!b.warnings.is_empty());
}

#[test]
fn order_is_respected() {
    let d = TempDir::new().unwrap();
    write_manifest(d.path(), GateMode::Hard);
    write_ctx(d.path(), "AGENTS.md", "AAA");
    write_ctx(d.path(), "skills.md", "SSS");
    write_ctx(d.path(), "ARCHITECTURE.md", "RRR");
    write_ctx(d.path(), "conventions.md", "CCC");
    let gate = ContextGate::new(d.path().to_path_buf());
    let (_t, b) = gate.pass("s1").unwrap();
    let agents_pos = b.text.find("=== AGENTS.md ===").unwrap();
    let skills_pos = b.text.find("=== skills.md ===").unwrap();
    let arch_pos = b.text.find("=== ARCHITECTURE.md ===").unwrap();
    assert!(agents_pos < skills_pos && skills_pos < arch_pos);
}

#[test]
fn reorder_changes_order() {
    let d = TempDir::new().unwrap();
    write_manifest(d.path(), GateMode::Hard);
    write_ctx(d.path(), "AGENTS.md", "AAA");
    write_ctx(d.path(), "skills.md", "SSS");
    write_ctx(d.path(), "ARCHITECTURE.md", "RRR");
    write_ctx(d.path(), "conventions.md", "CCC");
    let gate = ContextGate::new(d.path().to_path_buf());
    let new_order = vec![
        "conventions.md".to_string(),
        "skills.md".to_string(),
        "AGENTS.md".to_string(),
        "ARCHITECTURE.md".to_string(),
    ];
    let status = gate.reorder(&new_order).unwrap();
    assert_eq!(status.files[0].name, "conventions.md");
    let (_t, b) = gate.pass("s1").unwrap();
    assert!(
        b.text.find("=== conventions.md ===").unwrap() < b.text.find("=== skills.md ===").unwrap()
    );
}

#[test]
fn disabled_files_skipped() {
    let d = TempDir::new().unwrap();
    let mut m = ContextManifest::default();
    m.files[1].enabled = false;
    let dir = d.path().join(".forge");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("context.toml"),
        toml::to_string_pretty(&m).unwrap(),
    )
    .unwrap();
    write_ctx(d.path(), "AGENTS.md", "a");
    write_ctx(d.path(), "ARCHITECTURE.md", "r");
    write_ctx(d.path(), "conventions.md", "c");
    let gate = ContextGate::new(d.path().to_path_buf());
    let (_t, b) = gate.pass("s1").unwrap();
    assert!(!b.files.contains(&"skills.md".to_string()));
}

#[test]
fn token_carries_session_id() {
    let d = TempDir::new().unwrap();
    write_manifest(d.path(), GateMode::Hard);
    write_ctx(d.path(), "AGENTS.md", "a");
    write_ctx(d.path(), "skills.md", "b");
    write_ctx(d.path(), "ARCHITECTURE.md", "c");
    write_ctx(d.path(), "conventions.md", "d");
    let gate = ContextGate::new(d.path().to_path_buf());
    let (tok, _b) = gate.pass("s-abc").unwrap();
    assert_eq!(tok.session_id(), "s-abc");
    assert!(tok.issued_at() > 0);
}

#[test]
fn status_and_bundle_token_counts_agree() {
    let d = TempDir::new().unwrap();
    write_manifest(d.path(), GateMode::Hard);
    write_ctx(d.path(), "AGENTS.md", "alpha");
    write_ctx(d.path(), "skills.md", "beta");
    write_ctx(d.path(), "ARCHITECTURE.md", "gamma");
    write_ctx(d.path(), "conventions.md", "delta");
    let gate = ContextGate::new(d.path().to_path_buf());
    let (_t, bundle) = gate.pass("s1").unwrap();
    let status = gate.status().unwrap();
    assert_eq!(bundle.tokens as u64, status.tokens);
}
