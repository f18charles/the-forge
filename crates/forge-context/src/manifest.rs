use forge_protocol::{ForgeError, ForgeResult, GateMode};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContextSpec {
    pub name: String,
    pub path: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContextManifest {
    #[serde(default = "default_mode")]
    pub mode: GateMode,
    #[serde(default)]
    pub files: Vec<ContextSpec>,
}

fn default_mode() -> GateMode {
    GateMode::Hard
}

impl Default for ContextManifest {
    fn default() -> Self {
        Self {
            mode: GateMode::Hard,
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
        }
    }
}

fn manifest_path(root: &Path) -> std::path::PathBuf {
    root.join(".forge").join("context.toml")
}

pub fn load_manifest(root: &Path) -> ForgeResult<ContextManifest> {
    let p = manifest_path(root);
    if !p.exists() {
        return Ok(ContextManifest::default());
    }
    let s = std::fs::read_to_string(&p)
        .map_err(|e| ForgeError::io(format!("read {}: {e}", p.display())))?;
    let m: ContextManifest = toml::from_str(&s)
        .map_err(|e| ForgeError::invalid(format!("parse {}: {e}", p.display())))?;
    Ok(m)
}

pub fn save_manifest(root: &Path, m: &ContextManifest) -> ForgeResult<()> {
    let p = manifest_path(root);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ForgeError::io(format!("mkdir {}: {e}", parent.display())))?;
    }
    let s = toml::to_string_pretty(m)
        .map_err(|e| ForgeError::invalid(format!("serialize context.toml: {e}")))?;
    std::fs::write(&p, s.as_bytes())
        .map_err(|e| ForgeError::io(format!("write {}: {e}", p.display())))?;
    Ok(())
}
