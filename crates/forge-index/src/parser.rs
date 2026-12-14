use crate::scanner::Lang;
use std::collections::HashSet;
use tree_sitter::Parser;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRef {
    pub raw: String,
    pub line: u32,
}

fn language_for(lang: Lang) -> Option<tree_sitter::Language> {
    match lang {
        Lang::TypeScript => Some(tree_sitter_typescript::language_typescript()),
        Lang::Tsx => Some(tree_sitter_typescript::language_tsx()),
        Lang::JavaScript => Some(tree_sitter_javascript::language()),
        Lang::Rust => Some(tree_sitter_rust::language()),
    }
}

pub fn extract_imports(lang: Lang, source: &str) -> Vec<ImportRef> {
    let mut parser = Parser::new();
    let Some(language) = language_for(lang) else {
        return Vec::new();
    };
    if parser.set_language(&language).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(source, None) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    match lang {
        Lang::TypeScript | Lang::Tsx | Lang::JavaScript => {
            collect_js_imports(tree.root_node(), source.as_bytes(), &mut out);
        }
        Lang::Rust => {
            collect_rust_imports(tree.root_node(), source.as_bytes(), &mut out);
        }
    }
    out
}

fn collect_js_imports(node: tree_sitter::Node, src: &[u8], out: &mut Vec<ImportRef>) {
    let kind = node.kind();
    if kind == "import_statement" || kind == "export_statement" {
        if let Some(spec) = node.child_by_field_name("source") {
            if let Ok(text) = spec.utf8_text(src) {
                let raw = strip_quotes(text);
                out.push(ImportRef {
                    raw,
                    line: node.start_position().row as u32 + 1,
                });
            }
        }
    }
    if kind == "call_expression" {
        if let Some(func) = node.child_by_field_name("function") {
            if func.kind() == "identifier" || func.kind() == "import" {
                if let Ok(name) = func.utf8_text(src) {
                    if name == "require" || name == "import" {
                        if let Some(args) = node.child_by_field_name("arguments") {
                            if let Some(first) = args.named_child(0) {
                                if let Ok(text) = first.utf8_text(src) {
                                    let raw = strip_quotes(text);
                                    out.push(ImportRef {
                                        raw,
                                        line: node.start_position().row as u32 + 1,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_js_imports(child, src, out);
    }
}

fn collect_rust_imports(node: tree_sitter::Node, src: &[u8], out: &mut Vec<ImportRef>) {
    let kind = node.kind();
    if kind == "use_declaration" {
        // Collect the path text after `use`.
        if let Ok(text) = node.utf8_text(src) {
            let trimmed = text.trim_start_matches("use ").trim_end_matches(';').trim();
            if !trimmed.is_empty() {
                out.push(ImportRef {
                    raw: trimmed.to_string(),
                    line: node.start_position().row as u32 + 1,
                });
            }
        }
    }
    if kind == "mod_item" {
        // `mod x;` -> raw = "x"
        if let Ok(text) = node.utf8_text(src) {
            if let Some(rest) = text
                .trim_start_matches("mod ")
                .trim_end_matches(';')
                .split_whitespace()
                .next()
            {
                if !rest.is_empty() {
                    out.push(ImportRef {
                        raw: rest.to_string(),
                        line: node.start_position().row as u32 + 1,
                    });
                }
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_rust_imports(child, src, out);
    }
}

fn strip_quotes(s: &str) -> String {
    let t = s.trim();
    let t = t.trim_matches('"');
    let t = t.trim_matches('\'');
    let t = t.trim_matches('`');
    t.to_string()
}

/// Resolve an import to a project-relative path if it is a project-local file.
pub fn resolve_import(from: &str, raw: &str, known: &HashSet<String>) -> Option<String> {
    // Try TS/JS relative imports.
    if raw.starts_with("./") || raw.starts_with("../") {
        let base = parent_dir(from);
        let combined = normalize_join(&base, raw);
        for cand in candidate_paths_ts(&combined) {
            if known.contains(&cand) {
                return Some(cand);
            }
        }
        return None;
    }
    // Try Rust crate:: paths.
    if let Some(rest) = raw.strip_prefix("crate::") {
        let segs: Vec<&str> = rest.split("::").collect();
        // Try src/<segs...>.rs and src/<segs...>/mod.rs, walking up from leaf.
        for take in (1..=segs.len()).rev() {
            let mut p = String::from("src/");
            p.push_str(&segs[..take].join("/"));
            for cand in [format!("{p}.rs"), format!("{p}/mod.rs")] {
                if known.contains(&cand) {
                    return Some(cand);
                }
            }
        }
        // Try src/<first>.rs
        if let Some(first) = segs.first() {
            let cand = format!("src/{first}.rs");
            if known.contains(&cand) {
                return Some(cand);
            }
        }
        return None;
    }
    // Bare packages: ignore.
    None
}

fn parent_dir(p: &str) -> String {
    match p.rfind('/') {
        Some(i) => p[..i].to_string(),
        None => String::new(),
    }
}

fn normalize_join(base: &str, rel: &str) -> String {
    let mut parts: Vec<&str> = base.split('/').filter(|s| !s.is_empty()).collect();
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn candidate_paths_ts(base: &str) -> Vec<String> {
    // Try base + .ts/.tsx/.js/.jsx/.mjs/.cjs, then base/index.*
    let mut out = Vec::new();
    for ext in ["ts", "tsx", "js", "jsx", "mjs", "cjs"] {
        out.push(format!("{base}.{ext}"));
    }
    for ext in ["ts", "tsx", "js", "jsx", "mjs", "cjs"] {
        out.push(format!("{base}/index.{ext}"));
    }
    // Rust crate paths as fallback (some projects mix).
    out.push(format!("{base}.rs"));
    out.push(format!("{base}/mod.rs"));
    out
}
