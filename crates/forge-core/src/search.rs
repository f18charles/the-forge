//! Project search commands (spec 13 W5) using the `ignore` crate.

use forge_protocol::{SearchFile, SearchFilesResult, SearchTextResult, TextMatch};
use globset::{Glob, GlobSet, GlobSetBuilder};
use ignore::WalkBuilder;
use regex::RegexBuilder;
use std::collections::BTreeMap;
use std::path::Path;

pub const MAX_RESULTS: usize = 5_000;

fn excluded_component(name: &str) -> bool {
    matches!(name, ".forge" | ".git" | "node_modules" | "target")
}

fn build_globset(patterns: &[String]) -> Result<Option<GlobSet>, String> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut b = GlobSetBuilder::new();
    for pat in patterns {
        let glob = Glob::new(pat).map_err(|e| format!("invalid glob {pat}: {e}"))?;
        b.add(glob);
    }
    b.build().map(Some).map_err(|e| e.to_string())
}

fn walk_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            !excluded_component(&e.file_name().to_string_lossy())
        })
        .build();
    for entry in walker.flatten() {
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if !rel.is_empty() {
            out.push(rel);
        }
    }
    out.sort();
    out
}

/// List project files matching `query` (case-insensitive substring).
/// `staged` maps overlay paths to content; staged files are included even if
/// they do not exist on disk, marked `staged: true`.
pub fn search_files(
    root: &Path,
    query: &str,
    limit: usize,
    staged: &BTreeMap<String, String>,
) -> SearchFilesResult {
    let cap = limit.min(MAX_RESULTS).max(1);
    let needle = query.to_lowercase();
    let mut files: Vec<SearchFile> = Vec::new();
    let mut truncated = false;
    let mut seen = std::collections::HashSet::new();

    for path in walk_files(root) {
        if !path.to_lowercase().contains(&needle) {
            continue;
        }
        if files.len() >= cap {
            truncated = true;
            break;
        }
        seen.insert(path.clone());
        files.push(SearchFile {
            staged: staged.contains_key(&path),
            path,
        });
    }
    if !truncated {
        for path in staged.keys() {
            if seen.contains(path) || !path.to_lowercase().contains(&needle) {
                continue;
            }
            if files.len() >= cap {
                truncated = true;
                break;
            }
            files.push(SearchFile {
                path: path.clone(),
                staged: true,
            });
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    SearchFilesResult { files, truncated }
}

fn split_patterns(value: Option<&str>) -> Vec<String> {
    value
        .unwrap_or("")
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Search file contents. `include`/`exclude` are comma-separated globs.
/// Staged overlay content replaces disk content and marks the match `staged`.
#[allow(clippy::too_many_arguments)]
pub fn search_text(
    root: &Path,
    pattern: &str,
    is_regex: bool,
    case_sensitive: bool,
    include: Option<&str>,
    exclude: Option<&str>,
    limit: usize,
    staged: &BTreeMap<String, String>,
) -> Result<SearchTextResult, String> {
    let cap = limit.min(MAX_RESULTS).max(1);
    let expr = if is_regex {
        pattern.to_string()
    } else {
        regex::escape(pattern)
    };
    let re = RegexBuilder::new(&expr)
        .case_insensitive(!case_sensitive)
        .build()
        .map_err(|e| format!("invalid pattern: {e}"))?;
    let include_set = build_globset(&split_patterns(include))?;
    let exclude_set = build_globset(&split_patterns(exclude))?;

    let mut candidates = walk_files(root);
    for path in staged.keys() {
        if !candidates.contains(path) {
            candidates.push(path.clone());
        }
    }
    candidates.sort();

    let mut matches = Vec::new();
    let mut truncated = false;
    for path in candidates {
        if let Some(set) = &include_set {
            if !set.is_match(&path) {
                continue;
            }
        }
        if let Some(set) = &exclude_set {
            if set.is_match(&path) {
                continue;
            }
        }
        let (content, is_staged) = match staged.get(&path) {
            Some(c) => (c.clone(), true),
            None => {
                let abs = root.join(&path);
                match std::fs::read_to_string(&abs) {
                    Ok(c) => (c, false),
                    Err(_) => continue,
                }
            }
        };
        if content.contains('\0') {
            continue;
        }
        for (idx, line) in content.lines().enumerate() {
            for m in re.find_iter(line) {
                if matches.len() >= cap {
                    truncated = true;
                    break;
                }
                matches.push(TextMatch {
                    path: path.clone(),
                    line: (idx + 1) as u32,
                    column: (line[..m.start()].chars().count() + 1) as u32,
                    text: line.to_string(),
                    staged: is_staged,
                });
            }
            if truncated {
                break;
            }
        }
        if truncated {
            break;
        }
    }
    Ok(SearchTextResult { matches, truncated })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn project() -> TempDir {
        let d = TempDir::new().unwrap();
        let root = d.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        std::fs::create_dir_all(root.join(".forge")).unwrap();
        std::fs::create_dir_all(root.join("target")).unwrap();
        std::fs::write(root.join("src/main.ts"), "export const Answer = 42\n").unwrap();
        std::fs::write(root.join("src/other.rs"), "fn answer() {}\nlet x = 1;\n").unwrap();
        std::fs::write(root.join("README.md"), "# Readme\nAnswer here\n").unwrap();
        std::fs::write(root.join("node_modules/pkg/x.ts"), "Answer\n").unwrap();
        std::fs::write(root.join("target/x.ts"), "Answer\n").unwrap();
        std::fs::write(root.join(".forge/rules.toml"), "Answer\n").unwrap();
        d
    }

    #[test]
    fn search_files_matches_paths_and_hides_protected_dirs() {
        let d = project();
        let res = search_files(d.path(), "a", 100, &BTreeMap::new());
        let paths: Vec<String> = res.files.iter().map(|f| f.path.clone()).collect();
        assert!(paths.contains(&"src/main.ts".into()));
        assert!(!paths.iter().any(|p| p.contains("node_modules")
            || p.contains("target")
            || p.starts_with(".forge")));
        assert!(!res.truncated);
    }

    #[test]
    fn search_files_returns_staged_files_with_marker() {
        let d = project();
        let staged: BTreeMap<String, String> =
            [("src/brand-new.ts".to_string(), "x".to_string())].into();
        let res = search_files(d.path(), "new", 100, &staged);
        let hit = res
            .files
            .iter()
            .find(|f| f.path == "src/brand-new.ts")
            .unwrap();
        assert!(hit.staged);
        assert!(search_files(d.path(), "src", 1, &staged).truncated);
    }

    #[test]
    fn search_text_regex_and_case_handling() {
        let d = project();
        let insensitive = search_text(
            d.path(),
            "answer",
            false,
            false,
            None,
            None,
            100,
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(insensitive.matches.iter().any(|m| m.path == "src/main.ts"));
        assert!(insensitive.matches.iter().any(|m| m.path == "README.md"));
        assert!(!insensitive
            .matches
            .iter()
            .any(|m| m.path.contains("node_modules") || m.path.starts_with(".forge")));

        let sensitive = search_text(
            d.path(),
            "answer",
            false,
            true,
            None,
            None,
            100,
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(sensitive.matches.iter().all(|m| m.path != "src/main.ts"));

        let regex = search_text(
            d.path(),
            "Answer\\s*=\\s*\\d+",
            true,
            false,
            None,
            None,
            100,
            &BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(regex.matches.len(), 1);
        assert_eq!(regex.matches[0].path, "src/main.ts");
        assert_eq!(regex.matches[0].line, 1);
        assert_eq!(regex.matches[0].column, 14);
        assert!(search_text(d.path(), "(", true, false, None, None, 10, &BTreeMap::new()).is_err());
    }

    #[test]
    fn search_text_include_and_exclude_globs() {
        let d = project();
        let inc = search_text(
            d.path(),
            "answer",
            false,
            false,
            Some("*.rs"),
            None,
            100,
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(inc.matches.iter().all(|m| m.path.ends_with(".rs")));
        assert_eq!(inc.matches.len(), 1);
        let exc = search_text(
            d.path(),
            "answer",
            false,
            false,
            None,
            Some("src/**"),
            100,
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(exc.matches.iter().all(|m| !m.path.starts_with("src/")));
        assert!(exc.matches.iter().any(|m| m.path == "README.md"));
    }

    #[test]
    fn search_text_uses_staged_content_and_marks_it() {
        let d = project();
        let staged: BTreeMap<String, String> = [(
            "src/main.ts".to_string(),
            "const stagedOnlyMarker = 1\n".to_string(),
        )]
        .into();
        let res = search_text(
            d.path(),
            "stagedOnlyMarker",
            false,
            false,
            None,
            None,
            100,
            &staged,
        )
        .unwrap();
        assert_eq!(res.matches.len(), 1);
        assert!(res.matches[0].staged);
        // Old disk content is replaced by the overlay view.
        let old = search_text(
            d.path(),
            "export const Answer",
            false,
            false,
            None,
            None,
            100,
            &staged,
        )
        .unwrap();
        assert_eq!(old.matches.len(), 0);
    }

    #[test]
    fn respects_gitignore() {
        let d = project();
        std::fs::create_dir_all(d.path().join(".git")).unwrap();
        std::fs::write(d.path().join(".gitignore"), "ignored.ts\n").unwrap();
        std::fs::write(d.path().join("ignored.ts"), "Answer\n").unwrap();
        let res = search_text(
            d.path(),
            "Answer",
            false,
            false,
            None,
            None,
            100,
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(!res.matches.iter().any(|m| m.path == "ignored.ts"));
    }
}
