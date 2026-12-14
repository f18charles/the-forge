use forge_overlay::{hash_content, safe_join, Overlay};
use std::fs;
use tempfile::TempDir;

fn setup() -> (TempDir, Overlay) {
    let dir = TempDir::new().unwrap();
    let overlay = Overlay::new(dir.path().to_path_buf());
    (dir, overlay)
}

#[test]
fn stage_new_does_not_create_on_disk() {
    let (dir, mut ov) = setup();
    let p = ov.stage("src/new.rs", "hello\n".into(), "s1").unwrap();
    assert!(matches!(p.kind, forge_protocol::ChangeKind::New));
    assert!(!dir.path().join("src/new.rs").exists());
}

#[test]
fn accept_writes_file() {
    let (dir, mut ov) = setup();
    let p = ov.stage("a.txt", "hi\n".into(), "s1").unwrap();
    ov.accept("a.txt", &p.proposed_hash).unwrap();
    assert_eq!(
        fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "hi\n"
    );
    assert_eq!(ov.pending_count(), 0);
}

#[test]
fn accept_with_wrong_hash_fails_and_marks_stale() {
    let (_dir, mut ov) = setup();
    let _ = ov.stage("a.txt", "hi\n".into(), "s1").unwrap();
    let err = ov.accept("a.txt", "deadbeef").unwrap_err();
    assert!(matches!(err.code, forge_protocol::ErrorCode::HashMismatch));
    let list = ov.list();
    assert_eq!(list.len(), 1);
    assert!(matches!(
        list[0].status,
        forge_protocol::ReviewStatus::Stale
    ));
}

#[test]
fn accept_fails_if_disk_changed_after_staging() {
    let (dir, mut ov) = setup();
    fs::write(dir.path().join("a.txt"), "original\n").unwrap();
    let p = ov.stage("a.txt", "new\n".into(), "s1").unwrap();
    fs::write(dir.path().join("a.txt"), "changed\n").unwrap();
    let err = ov.accept("a.txt", &p.proposed_hash).unwrap_err();
    assert!(matches!(err.code, forge_protocol::ErrorCode::HashMismatch));
}

#[test]
fn reject_leaves_disk_untouched() {
    let (dir, mut ov) = setup();
    fs::write(dir.path().join("a.txt"), "keep\n").unwrap();
    let _ = ov.stage("a.txt", "no\n".into(), "s1").unwrap();
    ov.reject("a.txt").unwrap();
    assert_eq!(
        fs::read_to_string(dir.path().join("a.txt")).unwrap(),
        "keep\n"
    );
}

#[test]
fn read_through_returns_staged() {
    let (dir, mut ov) = setup();
    fs::write(dir.path().join("a.txt"), "disk\n").unwrap();
    let _ = ov.stage("a.txt", "staged\n".into(), "s1").unwrap();
    assert_eq!(
        ov.read_through("a.txt").unwrap().as_deref(),
        Some("staged\n")
    );
    assert_eq!(ov.read_through("b.txt").unwrap(), None);
}

#[test]
fn safe_join_rejects_escapes() {
    let (dir, _ov) = setup();
    assert!(safe_join(dir.path(), "../x").is_err());
    assert!(safe_join(dir.path(), "/etc/passwd").is_err());
    assert!(safe_join(dir.path(), "a\\b").is_err());
    assert!(safe_join(dir.path(), "").is_err());
    assert!(safe_join(dir.path(), "ok/path.txt").is_ok());
}

#[test]
fn user_edit_invalidates_old_hash() {
    let (_dir, mut ov) = setup();
    let p = ov.stage("a.txt", "one\n".into(), "s1").unwrap();
    ov.update_by_user("a.txt", "two\n".into()).unwrap();
    let err = ov.accept("a.txt", &p.proposed_hash).unwrap_err();
    assert!(matches!(err.code, forge_protocol::ErrorCode::HashMismatch));
}

#[test]
fn restage_resets_to_pending() {
    let (_dir, mut ov) = setup();
    let _ = ov.stage("a.txt", "one\n".into(), "s1").unwrap();
    let _ = ov.accept("a.txt", "bad").unwrap_err(); // marks stale
    let p = ov.stage("a.txt", "two\n".into(), "s2").unwrap();
    assert!(matches!(p.status, forge_protocol::ReviewStatus::Pending));
}

#[test]
fn diff_counts_new_and_modified() {
    let (dir, mut ov) = setup();
    fs::write(dir.path().join("m.txt"), "a\nb\nc\n").unwrap();
    let p = ov.stage("m.txt", "a\nB\nc\nd\n".into(), "s1").unwrap();
    assert!(p.additions >= 1);
    assert!(p.deletions >= 1);
    let p2 = ov.stage("n.txt", "x\ny\n".into(), "s1").unwrap();
    assert_eq!(p2.additions, 2);
    assert_eq!(p2.deletions, 0);
}

#[test]
fn accept_delete_removes_from_disk() {
    let (dir, mut ov) = setup();
    fs::write(dir.path().join("d.txt"), "bye\n").unwrap();
    let p = ov.stage_delete("d.txt", "s1").unwrap();
    ov.accept("d.txt", &p.proposed_hash).unwrap();
    assert!(!dir.path().join("d.txt").exists());
}

#[test]
fn hash_is_stable() {
    assert_eq!(hash_content("hello"), hash_content("hello"));
    assert_ne!(hash_content("hello"), hash_content("hello\n"));
}
