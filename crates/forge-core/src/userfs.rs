//! User-initiated filesystem operations (spec 13 W3).
//!
//! Trust boundary: only the user's UI calls these; agent tools must not depend
//! on this module and still write only through the overlay. Every path goes
//! through `safe_join`, and `.forge/**` / `.git/**` are always refused.

use forge_overlay::{atomic_write, hash_content, read_to_string_opt, safe_join};
use forge_protocol::{ForgeError, ForgeResult};
use std::path::{Path, PathBuf};

fn is_protected_relative(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    lower == ".forge"
        || lower.starts_with(".forge/")
        || lower == ".git"
        || lower.starts_with(".git/")
}

/// Resolve a user path inside the project, rejecting escapes and protected
/// rule/git directories on every platform.
pub fn user_path(root: &Path, rel: &str) -> ForgeResult<PathBuf> {
    let abs = safe_join(root, rel)?;
    let normalized = rel.replace('\\', "/");
    if is_protected_relative(&normalized) {
        return Err(ForgeError::protected_path(
            match normalized.split('/').next() {
                Some(".forge") => "Edit project rules in the Architecture tab",
                _ => "the .git directory is not editable from File View",
            },
        ));
    }
    Ok(abs)
}

pub fn create_file(root: &Path, rel: &str) -> ForgeResult<()> {
    let abs = user_path(root, rel)?;
    if abs.exists() {
        return Err(ForgeError::invalid(format!("file already exists: {rel}")));
    }
    if let Some(parent) = abs.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ForgeError::io(format!("mkdir {}: {e}", parent.display())))?;
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&abs)
        .map_err(|e| ForgeError::io(format!("create {rel}: {e}")))?;
    Ok(())
}

pub fn create_dir(root: &Path, rel: &str) -> ForgeResult<()> {
    let abs = user_path(root, rel)?;
    std::fs::create_dir_all(&abs).map_err(|e| ForgeError::io(format!("mkdir {rel}: {e}")))?;
    Ok(())
}

pub fn rename(root: &Path, from: &str, to: &str) -> ForgeResult<()> {
    let src = user_path(root, from)?;
    let dst = user_path(root, to)?;
    if !src.exists() {
        return Err(ForgeError::not_found(format!(
            "rename source missing: {from}"
        )));
    }
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ForgeError::io(format!("mkdir {}: {e}", parent.display())))?;
    }
    std::fs::rename(&src, &dst)
        .map_err(|e| ForgeError::io(format!("rename {from} -> {to}: {e}")))?;
    Ok(())
}

fn copy_recursive(src: &Path, dst: &Path) -> ForgeResult<()> {
    let meta = std::fs::metadata(src)
        .map_err(|e| ForgeError::io(format!("copy {}: {e}", src.display())))?;
    if meta.is_dir() {
        std::fs::create_dir_all(dst)
            .map_err(|e| ForgeError::io(format!("mkdir {}: {e}", dst.display())))?;
        for entry in std::fs::read_dir(src)
            .map_err(|e| ForgeError::io(format!("read_dir {}: {e}", src.display())))?
            .flatten()
        {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if matches!(name_str.as_ref(), ".git" | ".forge") {
                continue;
            }
            copy_recursive(&entry.path(), &dst.join(&name))?;
        }
        Ok(())
    } else {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| ForgeError::io(format!("mkdir {}: {e}", parent.display())))?;
        }
        std::fs::copy(src, dst)
            .map(|_| ())
            .map_err(|e| ForgeError::io(format!("copy {}: {e}", src.display())))
    }
}

pub fn copy(root: &Path, from: &str, to: &str) -> ForgeResult<()> {
    let src = user_path(root, from)?;
    let dst = user_path(root, to)?;
    if !src.exists() {
        return Err(ForgeError::not_found(format!(
            "copy source missing: {from}"
        )));
    }
    if dst.exists() {
        return Err(ForgeError::invalid(format!(
            "copy destination exists: {to}"
        )));
    }
    copy_recursive(&src, &dst)
}

/// Delete a user file/folder. With `permanent == false` this uses the OS trash;
/// if the trash is unavailable the caller gets a clear error and can ask the
/// user to confirm a permanent delete (`permanent == true`).
pub fn delete(root: &Path, rel: &str, permanent: bool) -> ForgeResult<()> {
    let abs = user_path(root, rel)?;
    if !abs.exists() {
        return Err(ForgeError::not_found(format!(
            "delete target missing: {rel}"
        )));
    }
    if permanent {
        let meta =
            std::fs::metadata(&abs).map_err(|e| ForgeError::io(format!("stat {rel}: {e}")))?;
        if meta.is_dir() {
            std::fs::remove_dir_all(&abs)
                .map_err(|e| ForgeError::io(format!("delete dir {rel}: {e}")))?;
        } else {
            std::fs::remove_file(&abs)
                .map_err(|e| ForgeError::io(format!("delete file {rel}: {e}")))?;
        }
        return Ok(());
    }
    trash::delete(&abs).map_err(|e| {
        ForgeError::io(format!(
            "could not move {rel} to the OS trash ({e}); confirm permanent delete"
        ))
    })
}

/// Save a user-edited file. When `expected_hash` is supplied and the disk
/// content no longer matches, fail with `hashMismatch` so the UI can show the
/// save conflict dialog. Returns the new content hash.
pub fn write_file(
    root: &Path,
    rel: &str,
    content: &str,
    expected_hash: Option<&str>,
) -> ForgeResult<String> {
    let abs = user_path(root, rel)?;
    if let Some(expected) = expected_hash {
        match read_to_string_opt(&abs)? {
            Some(current) if hash_content(&current) == expected => {}
            Some(_) => {
                return Err(ForgeError::hash_mismatch(format!(
                    "disk content for {rel} changed since it was opened"
                )))
            }
            None => {
                return Err(ForgeError::hash_mismatch(format!(
                    "disk file for {rel} was removed since it was opened"
                )))
            }
        }
    }
    atomic_write(&abs, content)?;
    Ok(hash_content(content))
}

/// Open the file or its folder in the OS file manager.
pub fn reveal(root: &Path, rel: &str) -> ForgeResult<()> {
    let abs = if rel.is_empty() {
        root.to_path_buf()
    } else {
        user_path(root, rel)?
    };
    let target = if abs.is_dir() {
        abs.clone()
    } else {
        abs.parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| root.to_path_buf())
    };
    let mut cmd = if cfg!(target_os = "windows") {
        let mut c = std::process::Command::new("explorer");
        if abs.is_file() {
            c.arg(format!("/select,{}", abs.display()));
        } else {
            c.arg(&target);
        }
        c
    } else if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg("-R").arg(&abs);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(&target);
        c
    };
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| ForgeError::io(format!("open file manager: {e}")))
}
