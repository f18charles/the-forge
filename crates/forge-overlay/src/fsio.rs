use forge_protocol::{ForgeError, ForgeResult};
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

/// Windows device names are invalid (or refer to devices) on Windows; reject
/// them on every platform so a project authored on Linux still checks out and
/// opens on Windows.
fn is_reserved_windows_name(segment: &str) -> bool {
    let trimmed = segment.trim_end_matches(['.', ' ']);
    let base = trimmed.split('.').next().unwrap_or("");
    let upper = base.to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[3].is_ascii_digit()
            && upper.as_bytes()[3] != b'0')
}

/// Join a project-relative path onto `root`, rejecting escapes.
/// Protocol paths always use `/`, never backslashes, drive letters or UNC
/// prefixes. Trust rule: agents only ever name project-relative paths; we
/// hard-fail otherwise.
pub fn safe_join(root: &Path, rel: &str) -> ForgeResult<PathBuf> {
    if rel.is_empty() {
        return Err(ForgeError::path_escapes("empty path"));
    }
    if rel.contains('\0') {
        return Err(ForgeError::path_escapes(format!("NUL in path: {rel}")));
    }
    if rel.contains('\\') {
        return Err(ForgeError::path_escapes(format!(
            "backslash in path: {rel}"
        )));
    }
    // Reject Windows drive prefixes ("C:/...") and UNC-style "//server/share"
    // on every platform; on Unix `C:/foo` is otherwise a legal relative path.
    let bytes = rel.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(ForgeError::path_escapes(format!(
            "drive prefix in path: {rel}"
        )));
    }
    if rel.starts_with('/') || rel.starts_with("//") {
        return Err(ForgeError::path_escapes(format!("absolute path: {rel}")));
    }
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(ForgeError::path_escapes(format!("absolute path: {rel}")));
    }
    for c in p.components() {
        if matches!(c, Component::ParentDir) {
            return Err(ForgeError::path_escapes(format!("parent segment in {rel}")));
        }
        if let Component::Normal(segment) = c {
            let segment = segment.to_string_lossy();
            if segment.ends_with('.') || segment.ends_with(' ') {
                return Err(ForgeError::invalid(format!(
                    "trailing dot/space in path: {rel}"
                )));
            }
            if is_reserved_windows_name(&segment) {
                return Err(ForgeError::invalid(format!(
                    "reserved Windows name in path: {rel}"
                )));
            }
        }
    }
    let joined = root.join(p);
    let canon_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let norm = normalize_lexical(&joined);
    if !norm.starts_with(&canon_root) && !norm.starts_with(root) {
        return Err(ForgeError::path_escapes(format!("escapes root: {rel}")));
    }
    Ok(joined)
}

fn normalize_lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn read_to_string_opt(path: &Path) -> ForgeResult<Option<String>> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(ForgeError::io(format!("read {}: {e}", path.display()))),
    }
}

/// Write via temp file in same dir + fsync + rename over target.
pub fn atomic_write(path: &Path, content: &str) -> ForgeResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| ForgeError::invalid(format!("no parent for {}", path.display())))?;
    fs::create_dir_all(parent)
        .map_err(|e| ForgeError::io(format!("mkdir {}: {e}", parent.display())))?;
    let tmp_name = format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("file"),
        std::process::id()
    );
    let tmp = parent.join(tmp_name);
    {
        let mut f = fs::File::create(&tmp)
            .map_err(|e| ForgeError::io(format!("create {}: {e}", tmp.display())))?;
        f.write_all(content.as_bytes())
            .map_err(|e| ForgeError::io(format!("write {}: {e}", tmp.display())))?;
        f.sync_all()
            .map_err(|e| ForgeError::io(format!("fsync {}: {e}", tmp.display())))?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        ForgeError::io(format!(
            "rename {} -> {}: {e}",
            tmp.display(),
            path.display()
        ))
    })?;
    Ok(())
}
