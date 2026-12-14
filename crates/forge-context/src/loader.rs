use crate::manifest::ContextManifest;
use forge_protocol::{ForgeError, ForgeResult};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub struct LoadedFile {
    pub name: String,
    pub order: u32,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct LoadResult {
    pub loaded: Vec<LoadedFile>,
    pub missing: Vec<String>,
}

/// Reject absolute paths, `..`, and backslashes. Local to this crate on purpose
/// so forge-context does not depend on forge-overlay.
fn safe_context_path(root: &Path, rel: &str) -> ForgeResult<PathBuf> {
    if rel.is_empty() {
        return Err(ForgeError::path_escapes("empty context path"));
    }
    if rel.contains('\\') {
        return Err(ForgeError::path_escapes(format!(
            "backslash in context path: {rel}"
        )));
    }
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(ForgeError::path_escapes(format!(
            "absolute context path: {rel}"
        )));
    }
    for c in p.components() {
        if matches!(c, Component::ParentDir) {
            return Err(ForgeError::path_escapes(format!(
                "parent segment in context path: {rel}"
            )));
        }
    }
    Ok(root.join(".forge").join(p))
}

/// Load enabled context files in manifest order.
pub fn load_all(root: &Path, m: &ContextManifest) -> ForgeResult<LoadResult> {
    let mut loaded = Vec::new();
    let mut missing = Vec::new();
    for (i, spec) in m.files.iter().enumerate() {
        if !spec.enabled {
            continue;
        }
        let abs = safe_context_path(root, &spec.path)?;
        match std::fs::read_to_string(&abs) {
            Ok(content) => loaded.push(LoadedFile {
                name: spec.name.clone(),
                order: i as u32,
                content,
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                missing.push(spec.name.clone());
            }
            Err(e) => {
                return Err(ForgeError::io(format!("read {}: {e}", abs.display())));
            }
        }
    }
    Ok(LoadResult { loaded, missing })
}

pub fn read_context_file(root: &Path, m: &ContextManifest, name: &str) -> ForgeResult<String> {
    let spec =
        m.files.iter().find(|s| s.name == name).ok_or_else(|| {
            ForgeError::not_found(format!("context file not in manifest: {name}"))
        })?;
    let abs = safe_context_path(root, &spec.path)?;
    std::fs::read_to_string(&abs)
        .map_err(|e| ForgeError::io(format!("read {}: {e}", abs.display())))
}

pub fn write_context_file(
    root: &Path,
    m: &ContextManifest,
    name: &str,
    content: &str,
) -> ForgeResult<()> {
    let spec =
        m.files.iter().find(|s| s.name == name).ok_or_else(|| {
            ForgeError::not_found(format!("context file not in manifest: {name}"))
        })?;
    let abs = safe_context_path(root, &spec.path)?;
    if let Some(parent) = abs.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ForgeError::io(format!("mkdir {}: {e}", parent.display())))?;
    }
    std::fs::write(&abs, content.as_bytes())
        .map_err(|e| ForgeError::io(format!("write {}: {e}", abs.display())))?;
    Ok(())
}

/// Rough token estimate: chars / 4, rounded up.
pub fn estimate_tokens(s: &str) -> u32 {
    let n = s.chars().count() as u64;
    n.div_ceil(4) as u32
}
