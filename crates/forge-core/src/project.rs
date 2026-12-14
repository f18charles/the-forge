use forge_protocol::{ForgeError, ForgeResult};
use std::path::{Path, PathBuf};

pub struct Project {
    pub root: PathBuf,
    pub name: String,
}

impl Project {
    pub fn open(path: &str) -> ForgeResult<Self> {
        let root = std::fs::canonicalize(path)
            .map_err(|e| ForgeError::not_found(format!("project {path}: {e}")))?;
        let name = root
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "project".to_string());
        let forge_dir = root.join(".forge");
        if !forge_dir.exists() {
            install_templates(&root)?;
        }
        ensure_gitignore(&root)?;
        Ok(Project { root, name })
    }

    pub fn overlay(&self) -> forge_overlay::Overlay {
        forge_overlay::Overlay::new(self.root.clone())
    }

    pub fn audit_path(&self) -> PathBuf {
        self.root.join(".forge").join("audit.log")
    }

    pub fn db_path(&self) -> PathBuf {
        self.root.join(".forge").join("forge.db")
    }
}

fn install_templates(root: &Path) -> ForgeResult<()> {
    let forge_dir = root.join(".forge");
    std::fs::create_dir_all(forge_dir.join("context"))
        .map_err(|e| ForgeError::io(format!("mkdir .forge: {e}")))?;
    let files: &[(&str, &str)] = &[
        (
            "context.toml",
            include_str!("../../../templates/forge-project/.forge/context.toml"),
        ),
        (
            "rules.toml",
            include_str!("../../../templates/forge-project/.forge/rules.toml"),
        ),
        (
            "context/AGENTS.md",
            include_str!("../../../templates/forge-project/.forge/context/AGENTS.md"),
        ),
        (
            "context/skills.md",
            include_str!("../../../templates/forge-project/.forge/context/skills.md"),
        ),
        (
            "context/ARCHITECTURE.md",
            include_str!("../../../templates/forge-project/.forge/context/ARCHITECTURE.md"),
        ),
        (
            "context/conventions.md",
            include_str!("../../../templates/forge-project/.forge/context/conventions.md"),
        ),
    ];
    for (rel, content) in files {
        let dst = forge_dir.join(rel);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| ForgeError::io(format!("mkdir {}: {e}", parent.display())))?;
        }
        std::fs::write(&dst, content)
            .map_err(|e| ForgeError::io(format!("write {}: {e}", dst.display())))?;
    }
    Ok(())
}

fn ensure_gitignore(root: &Path) -> ForgeResult<()> {
    let p = root.join(".gitignore");
    let mut body = std::fs::read_to_string(&p).unwrap_or_default();
    for entry in [".forge/forge.db", ".forge/audit.log"] {
        if !body.lines().any(|l| l.trim() == entry) {
            if !body.is_empty() && !body.ends_with('\n') {
                body.push('\n');
            }
            body.push_str(entry);
            body.push('\n');
        }
    }
    std::fs::write(&p, body).map_err(|e| ForgeError::io(format!("write .gitignore: {e}")))?;
    Ok(())
}
