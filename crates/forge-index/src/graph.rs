use crate::parser::{extract_imports, resolve_import, ImportRef};
use crate::rules::Rules;
use crate::scanner::{lang_for, scan_project};
use forge_protocol::{ArchEdge, ArchGraph, ArchNode, ChangeKind, NodeKind, NodeStatus};
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ResolvedImport {
    pub target: String,
    pub line: u32,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
struct FileEntry {
    lang: crate::scanner::Lang,
    imports: Vec<ImportRef>,
    resolved: Vec<ResolvedImport>,
}

pub struct ProjectIndex {
    files: HashMap<String, FileEntry>,
    known: HashSet<String>,
}

impl ProjectIndex {
    pub fn build(root: &Path) -> ProjectIndex {
        let scanned = scan_project(root);
        let known: HashSet<String> = scanned.iter().map(|s| s.path.clone()).collect();
        let mut files = HashMap::new();
        for sf in scanned {
            let content = std::fs::read_to_string(root.join(&sf.path)).unwrap_or_default();
            let imports = extract_imports(sf.lang, &content);
            let resolved = imports
                .iter()
                .filter_map(|imp| {
                    resolve_import(&sf.path, &imp.raw, &known).map(|t| ResolvedImport {
                        target: t,
                        line: imp.line,
                    })
                })
                .collect();
            files.insert(
                sf.path,
                FileEntry {
                    lang: sf.lang,
                    imports,
                    resolved,
                },
            );
        }
        ProjectIndex { files, known }
    }

    pub fn update_file(&mut self, path: &str, content: &str) {
        let Some(lang) = lang_for(path) else {
            return;
        };
        let imports = extract_imports(lang, content);
        let resolved = imports
            .iter()
            .filter_map(|imp| {
                resolve_import(path, &imp.raw, &self.known).map(|t| ResolvedImport {
                    target: t,
                    line: imp.line,
                })
            })
            .collect();
        self.known.insert(path.to_string());
        self.files.insert(
            path.to_string(),
            FileEntry {
                lang,
                imports,
                resolved,
            },
        );
    }

    pub fn remove_file(&mut self, path: &str) {
        self.files.remove(path);
        self.known.remove(path);
    }

    pub fn imports_of(&self, path: &str) -> Vec<ResolvedImport> {
        self.files
            .get(path)
            .map(|f| f.resolved.clone())
            .unwrap_or_default()
    }

    /// All project-relative paths the index knows about (scanned files).
    pub fn known_paths(&self) -> &HashSet<String> {
        &self.known
    }

    pub fn to_arch_graph(&self, rules: &Rules, changed: &[(String, ChangeKind)]) -> ArchGraph {
        if rules.layers.is_empty() {
            return top_level_module_graph(self, changed);
        }
        let mut nodes: HashMap<String, ArchNode> = HashMap::new();
        let mut edges: HashSet<(String, String)> = HashSet::new();
        for layer in &rules.layers {
            let mut status = NodeStatus::Planned;
            let mut has_files = false;
            for path in self.files.keys() {
                if let Some(l) = rules.layer_of(path) {
                    if l.name == layer.name {
                        has_files = true;
                        if let Some((_, ck)) = changed.iter().find(|(p, _)| p == path) {
                            status = match ck {
                                ChangeKind::New => NodeStatus::New,
                                ChangeKind::Modified => NodeStatus::Modified,
                                ChangeKind::Deleted => NodeStatus::Modified,
                            };
                        } else if matches!(status, NodeStatus::Planned | NodeStatus::Unchanged) {
                            status = NodeStatus::Unchanged;
                        }
                    }
                }
            }
            if !has_files {
                status = NodeStatus::Planned;
            }
            nodes.insert(
                layer.name.clone(),
                ArchNode {
                    id: layer.name.clone(),
                    label: layer.name.clone(),
                    kind: NodeKind::Layer,
                    status,
                    path: None,
                },
            );
            for dep in &layer.may_import {
                edges.insert((layer.name.clone(), dep.clone()));
            }
        }
        for (from, entry) in self.files.iter() {
            let Some(fl) = rules.layer_of(from) else {
                continue;
            };
            for ri in &entry.resolved {
                let Some(tl) = rules.layer_of(&ri.target) else {
                    continue;
                };
                if fl.name != tl.name {
                    edges.insert((fl.name.clone(), tl.name.clone()));
                }
            }
        }
        ArchGraph {
            nodes: nodes.into_values().collect(),
            edges: edges
                .into_iter()
                .map(|(from, to)| ArchEdge { from, to })
                .collect(),
        }
    }
}

fn top_level_module_graph(index: &ProjectIndex, changed: &[(String, ChangeKind)]) -> ArchGraph {
    let mut nodes: HashMap<String, ArchNode> = HashMap::new();
    let mut edges: HashSet<(String, String)> = HashSet::new();
    for (path, entry) in index.files.iter() {
        if !path.starts_with("src/") {
            continue;
        }
        let Some(rest) = path.strip_prefix("src/") else {
            continue;
        };
        let Some(first) = rest.split('/').next() else {
            continue;
        };
        if first.is_empty() {
            continue;
        }
        let mut status = NodeStatus::Unchanged;
        if let Some((_, ck)) = changed.iter().find(|(p, _)| p == path) {
            status = match ck {
                ChangeKind::New => NodeStatus::New,
                ChangeKind::Modified => NodeStatus::Modified,
                ChangeKind::Deleted => NodeStatus::Modified,
            };
        }
        nodes.entry(first.to_string()).or_insert_with(|| ArchNode {
            id: first.to_string(),
            label: first.to_string(),
            kind: NodeKind::Module,
            status,
            path: None,
        });
        for ri in &entry.resolved {
            if let Some(rest) = ri.target.strip_prefix("src/") {
                if let Some(t) = rest.split('/').next() {
                    if t != first && !t.is_empty() {
                        edges.insert((first.to_string(), t.to_string()));
                    }
                }
            }
        }
    }
    ArchGraph {
        nodes: nodes.into_values().collect(),
        edges: edges
            .into_iter()
            .map(|(from, to)| ArchEdge { from, to })
            .collect(),
    }
}
