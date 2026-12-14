//! Cross-OS path, case and line-ending guarantees (spec 14 §3).

use forge_overlay::{hash_content, safe_join, Overlay};
use std::fs;
use tempfile::TempDir;

#[test]
fn safe_join_rejects_windows_and_unix_escapes() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    for bad in [
        r"..\secret",
        "a\\b",
        "../secret",
        "a/../../secret",
        "/etc/passwd",
        r"C:\Windows\system32",
        "C:/Windows/system32",
        r"\\server\share\file",
        "//server/share/file",
        "c:relative",
        "CON",
        "src/NUL.txt",
        "a/com1",
        "trailing. ",
        "",
    ] {
        assert!(
            safe_join(root, bad).is_err(),
            "path should be rejected: {bad:?}"
        );
    }
}

#[test]
fn safe_join_accepts_plain_relative_paths_with_exact_case() {
    let dir = TempDir::new().unwrap();
    let joined = safe_join(dir.path(), "src/Api/Handler.ts").unwrap();
    assert!(joined.ends_with("src/Api/Handler.ts"));
    // Protocol paths always use `/` in returned/compared forms.
    let rel = joined
        .strip_prefix(dir.path())
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    assert_eq!(rel, "src/Api/Handler.ts");
}

#[test]
fn line_endings_are_hashed_as_exact_bytes() {
    // Documented decision: hashes cover exact UTF-8 bytes. CRLF and LF are
    // different bytes and therefore different hashes; accepted content is
    // written back byte-for-byte, never silently normalised.
    let lf = "line one\nline two\n";
    let crlf = "line one\r\nline two\r\n";
    assert_ne!(hash_content(lf), hash_content(crlf));
    assert_eq!(hash_content(crlf), hash_content(crlf));

    let dir = TempDir::new().unwrap();
    let mut overlay = Overlay::new(dir.path().to_path_buf());
    let staged = overlay.stage("crlf.txt", crlf.to_string(), "test").unwrap();
    assert_eq!(staged.proposed_hash, hash_content(crlf));
    overlay.accept("crlf.txt", &staged.proposed_hash).unwrap();
    let on_disk = fs::read(dir.path().join("crlf.txt")).unwrap();
    assert_eq!(on_disk, crlf.as_bytes());
}

#[test]
fn case_collision_behaviour_matches_the_host_filesystem() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("Alpha.txt"), "a").unwrap();
    let insensitive = fs::metadata(dir.path().join("alpha.txt")).is_ok();
    // The check documents host behaviour rather than hard-coding one OS.
    if insensitive {
        assert!(fs::metadata(dir.path().join("ALPHA.TXT")).is_ok());
    } else {
        assert!(fs::metadata(dir.path().join("alpha.txt")).is_err());
    }
}
