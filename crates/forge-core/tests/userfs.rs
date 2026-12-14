//! W3 user file operations: create/rename/copy/delete/write + trust boundary.

use forge_core::userfs;
use forge_protocol::ErrorCode;
use std::fs;
use tempfile::TempDir;

#[test]
fn create_rename_copy_delete_in_temp_dir() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    userfs::create_dir(root, "docs").unwrap();
    userfs::create_file(root, "docs/a.md").unwrap();
    assert!(root.join("docs/a.md").exists());
    assert!(userfs::create_file(root, "docs/a.md").is_err());

    fs::write(root.join("docs/a.md"), "hello\n").unwrap();
    userfs::rename(root, "docs/a.md", "docs/b.md").unwrap();
    assert!(!root.join("docs/a.md").exists());
    assert_eq!(
        fs::read_to_string(root.join("docs/b.md")).unwrap(),
        "hello\n"
    );

    userfs::copy(root, "docs/b.md", "docs/c.md").unwrap();
    assert_eq!(
        fs::read_to_string(root.join("docs/c.md")).unwrap(),
        "hello\n"
    );

    userfs::delete(root, "docs/c.md", true).unwrap();
    assert!(!root.join("docs/c.md").exists());
    userfs::delete(root, "docs", true).unwrap();
    assert!(!root.join("docs").exists());
}

#[test]
fn protected_and_escaping_paths_are_rejected() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::create_dir_all(root.join(".forge/context")).unwrap();
    fs::write(root.join(".forge/rules.toml"), "rules").unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();

    for bad in [
        ".forge",
        ".forge/rules.toml",
        ".FORGE/context/AGENTS.md",
        ".git/config",
        "../outside.txt",
        "docs/../../outside.txt",
        "/etc/passwd",
        r"C:\evil.txt",
        "C:/evil.txt",
        "NUL",
    ] {
        let err = userfs::create_file(root, bad).unwrap_err();
        assert!(
            matches!(
                err.code,
                ErrorCode::ProtectedPath | ErrorCode::PathEscapes | ErrorCode::Invalid
            ),
            "{bad}: {err:?}"
        );
    }
    assert_eq!(
        fs::read_to_string(root.join(".forge/rules.toml")).unwrap(),
        "rules"
    );
}

#[test]
fn write_file_checks_expected_hash_and_returns_new_hash() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::write(root.join("a.txt"), "old\n").unwrap();
    let old_hash = forge_overlay::hash_content("old\n");

    let new_hash = userfs::write_file(root, "a.txt", "new\n", Some(&old_hash)).unwrap();
    assert_eq!(new_hash, forge_overlay::hash_content("new\n"));
    assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "new\n");

    let err = userfs::write_file(root, "a.txt", "clobber\n", Some(&old_hash)).unwrap_err();
    assert_eq!(err.code, ErrorCode::HashMismatch);
    assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "new\n");

    // New file save with no expected hash.
    let hash = userfs::write_file(root, "sub/new.txt", "fresh\n", None).unwrap();
    assert_eq!(hash, forge_overlay::hash_content("fresh\n"));
    assert_eq!(
        fs::read_to_string(root.join("sub/new.txt")).unwrap(),
        "fresh\n"
    );
}

#[test]
fn delete_to_trash_or_clear_fallback_error() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    fs::write(root.join("x.txt"), "x").unwrap();
    // Trash may or may not work in a headless container; either it moves the
    // file or the error tells the UI to confirm a permanent delete.
    match userfs::delete(root, "x.txt", false) {
        Ok(()) => assert!(!root.join("x.txt").exists()),
        Err(e) => {
            assert!(e.message.contains("confirm permanent delete"), "{e:?}");
            assert!(root.join("x.txt").exists());
            userfs::delete(root, "x.txt", true).unwrap();
            assert!(!root.join("x.txt").exists());
        }
    }
}
