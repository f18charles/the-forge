use forge_protocol::{ForgeError, ForgeResult};
use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub paths: Vec<String>,
    #[serde(default)]
    pub may_import: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RulesFile {
    #[serde(default)]
    pub layer: Vec<Layer>,
}

pub struct Rules {
    pub layers: Vec<Layer>,
    globsets: Vec<GlobSet>,
}

impl Rules {
    pub fn load(root: &Path) -> ForgeResult<Rules> {
        let p = root.join(".forge").join("rules.toml");
        if !p.exists() {
            return Ok(Rules {
                layers: Vec::new(),
                globsets: Vec::new(),
            });
        }
        let s = std::fs::read_to_string(&p)
            .map_err(|e| ForgeError::io(format!("read {}: {e}", p.display())))?;
        let parsed: RulesFile = toml::from_str(&s)
            .map_err(|e| ForgeError::invalid(format!("parse {}: {e}", p.display())))?;
        let mut globsets = Vec::new();
        for layer in &parsed.layer {
            let mut b = GlobSetBuilder::new();
            for pat in &layer.paths {
                let g =
                    Glob::new(pat).map_err(|e| ForgeError::invalid(format!("glob {pat}: {e}")))?;
                b.add(g);
            }
            globsets.push(
                b.build()
                    .map_err(|e| ForgeError::invalid(format!("globset {}: {e}", layer.name)))?,
            );
        }
        Ok(Rules {
            layers: parsed.layer,
            globsets,
        })
    }

    pub fn layer_of(&self, path: &str) -> Option<&Layer> {
        for (i, l) in self.layers.iter().enumerate() {
            if let Some(gs) = self.globsets.get(i) {
                if gs.is_match(path) {
                    return Some(l);
                }
            }
        }
        None
    }

    pub fn allows(&self, from: &str, to: &str) -> bool {
        let Some(fl) = self.layer_of(from) else {
            return true;
        };
        let Some(tl) = self.layer_of(to) else {
            return true;
        };
        if fl.name == tl.name {
            return true;
        }
        fl.may_import.contains(&tl.name)
    }

    pub fn rule_text(&self, from: &str, to: &str) -> String {
        let Some(fl) = self.layer_of(from) else {
            return String::new();
        };
        let Some(_tl) = self.layer_of(to) else {
            return String::new();
        };
        format!("{} may only import: {}", fl.name, fl.may_import.join(", "))
    }
}
