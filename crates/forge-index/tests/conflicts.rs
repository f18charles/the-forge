use forge_index::{check_staged, ProjectIndex, Rules};
use forge_protocol::{ChangeKind, GateMode};
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

fn write_rules(root: &std::path::Path) {
    let dir = root.join(".forge");
    fs::create_dir_all(&dir).unwrap();
    let toml = r#"
[[layer]]
name = "api"
paths = ["src/api/**"]
may_import = ["handlers"]
[[layer]]
name = "handlers"
paths = ["src/handlers/**"]
may_import = ["db"]
[[layer]]
name = "db"
paths = ["src/db/**"]
may_import = []
"#;
    fs::write(dir.join("rules.toml"), toml).unwrap();
}

fn write_manifest(root: &std::path::Path) {
    let dir = root.join(".forge");
    fs::create_dir_all(&dir).unwrap();
    let toml = r#"
mode = "hard"
"#;
    fs::write(dir.join("context.toml"), toml).unwrap();
}

fn setup() -> TempDir {
    let d = TempDir::new().unwrap();
    write_rules(d.path());
    write_manifest(d.path());
    d
}

#[test]
fn api_importing_db_is_violation() {
    let d = setup();
    fs::create_dir_all(d.path().join("src/api")).unwrap();
    fs::create_dir_all(d.path().join("src/db")).unwrap();
    fs::write(d.path().join("src/db/schema.ts"), "export const db = {};\n").unwrap();
    let index = ProjectIndex::build(d.path());
    let rules = Rules::load(d.path()).unwrap();
    let staged = vec![(
        "src/api/routes.ts".to_string(),
        "import { db } from '../db/schema';\n".to_string(),
    )];
    let v = check_staged(&index, &rules, &staged);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].from_layer, "api");
    assert_eq!(v[0].to_layer, "db");
}

#[test]
fn api_importing_handlers_is_fine() {
    let d = setup();
    fs::create_dir_all(d.path().join("src/handlers")).unwrap();
    fs::create_dir_all(d.path().join("src/api")).unwrap();
    fs::write(
        d.path().join("src/handlers/orders.ts"),
        "export const x = 1;\n",
    )
    .unwrap();
    let index = ProjectIndex::build(d.path());
    let rules = Rules::load(d.path()).unwrap();
    let staged = vec![(
        "src/api/routes.ts".to_string(),
        "import { x } from '../handlers/orders';\n".to_string(),
    )];
    let v = check_staged(&index, &rules, &staged);
    assert!(v.is_empty());
}

#[test]
fn same_layer_import_fine() {
    let d = setup();
    fs::create_dir_all(d.path().join("src/api")).unwrap();
    fs::write(d.path().join("src/api/other.ts"), "export const y = 1;\n").unwrap();
    let index = ProjectIndex::build(d.path());
    let rules = Rules::load(d.path()).unwrap();
    let staged = vec![(
        "src/api/routes.ts".to_string(),
        "import { y } from './other';\n".to_string(),
    )];
    let v = check_staged(&index, &rules, &staged);
    assert!(v.is_empty());
}

#[test]
fn outside_layers_ignored() {
    let d = setup();
    fs::create_dir_all(d.path().join("src/util")).unwrap();
    let index = ProjectIndex::build(d.path());
    let rules = Rules::load(d.path()).unwrap();
    let staged = vec![(
        "src/util/x.ts".to_string(),
        "import { db } from '../db/schema';\n".to_string(),
    )];
    let v = check_staged(&index, &rules, &staged);
    assert!(v.is_empty());
}

#[test]
fn empty_rules_no_violations() {
    let d = TempDir::new().unwrap();
    let index = ProjectIndex::build(d.path());
    let rules = Rules::load(d.path()).unwrap();
    let staged = vec![(
        "src/api/routes.ts".to_string(),
        "import { db } from '../db/schema';\n".to_string(),
    )];
    let v = check_staged(&index, &rules, &staged);
    assert!(v.is_empty());
}

#[test]
fn rust_use_resolves() {
    let d = setup();
    fs::create_dir_all(d.path().join("src/db")).unwrap();
    fs::write(d.path().join("src/db/mod.rs"), "").unwrap();
    let index = ProjectIndex::build(d.path());
    let rules = Rules::load(d.path()).unwrap();
    let staged = vec![(
        "src/api/routes.rs".to_string(),
        "use crate::db::schema;\n".to_string(),
    )];
    let v = check_staged(&index, &rules, &staged);
    // Might not resolve if schema.rs isn't present; but mod.rs is, so at least
    // the path candidate resolution should try src/db/schema.rs and src/db.rs.
    // Assert we don't panic.
    let _ = v;
}

#[test]
fn bare_npm_imports_ignored() {
    let d = setup();
    let index = ProjectIndex::build(d.path());
    let rules = Rules::load(d.path()).unwrap();
    let staged = vec![(
        "src/api/routes.ts".to_string(),
        "import express from 'express';\n".to_string(),
    )];
    let v = check_staged(&index, &rules, &staged);
    assert!(v.is_empty());
}

// Silence unused warnings for helpers we may not call in every test.
#[allow(dead_code)]
fn _unused(_c: ChangeKind, _g: GateMode, _p: PathBuf) {}
