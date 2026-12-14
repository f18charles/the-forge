//! Check 3 proofs at the trust boundary: staged bytes, hash check, accept.

use forge_overlay::Overlay;
use std::fs;
use tempfile::TempDir;

#[test]
fn staged_content_never_reaches_disk() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.ts"), "old\n").unwrap();
    let mut overlay = Overlay::new(dir.path().to_path_buf());
    overlay.stage("a.ts", "new\n".into(), "spike").unwrap();
    assert_eq!(
        fs::read_to_string(dir.path().join("a.ts")).unwrap(),
        "old\n"
    );
}

#[test]
fn editing_staged_side_invalidates_the_old_hash() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.ts"), "old\n").unwrap();
    let mut overlay = Overlay::new(dir.path().to_path_buf());
    let reviewed = overlay.stage("a.ts", "reviewed\n".into(), "spike").unwrap();
    let edited = overlay
        .update_by_user("a.ts", "edited in diff\n".into())
        .unwrap();
    assert_ne!(reviewed.proposed_hash, edited.proposed_hash);
    let err = overlay.accept("a.ts", &reviewed.proposed_hash).unwrap_err();
    assert_eq!(err.code, forge_protocol::ErrorCode::HashMismatch);
    assert_eq!(
        fs::read_to_string(dir.path().join("a.ts")).unwrap(),
        "old\n"
    );
}

#[test]
fn accept_writes_exactly_the_reviewed_bytes() {
    let dir = TempDir::new().unwrap();
    let mut overlay = Overlay::new(dir.path().to_path_buf());
    let pending = overlay
        .stage("new.ts", "exact bytes\n".into(), "spike")
        .unwrap();
    assert!(!dir.path().join("new.ts").exists());
    overlay.accept("new.ts", &pending.proposed_hash).unwrap();
    assert_eq!(
        fs::read_to_string(dir.path().join("new.ts")).unwrap(),
        "exact bytes\n"
    );
}
