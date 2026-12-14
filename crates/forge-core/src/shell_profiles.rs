//! Shell profile detection with an injectable probe so both OS layouts can be
//! tested on one machine (spec 13 W2).

use forge_protocol::ShellProfile;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsKind {
    Unix,
    Windows,
}

pub trait FsProbe {
    fn exists(&self, path: &str) -> bool;
    fn read_to_string(&self, path: &str) -> Option<String>;
    fn path_dirs(&self) -> Vec<String>;
    fn list_wsl_distros(&self) -> Vec<String>;
}

pub struct RealProbe;

impl FsProbe for RealProbe {
    fn exists(&self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }

    fn read_to_string(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn path_dirs(&self) -> Vec<String> {
        std::env::var_os("PATH")
            .map(|p| {
                std::env::split_paths(&p)
                    .map(|d| d.to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn list_wsl_distros(&self) -> Vec<String> {
        let out = match std::process::Command::new("wsl")
            .args(["-l", "-q"])
            .output()
        {
            Ok(o) => o.stdout,
            Err(_) => return Vec::new(),
        };
        decode_listing(&out)
    }
}

fn decode_listing(bytes: &[u8]) -> Vec<String> {
    // `wsl -l -q` emits UTF-16LE on Windows; other platforms emit UTF-8.
    let is_utf16 = bytes.len() >= 2
        && (bytes[1] == 0 || bytes.iter().filter(|&&b| b == 0).count() > bytes.len() / 4);
    let text = if is_utf16 {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).to_string()
    };
    text.replace('\0', "")
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with("Windows Subsystem"))
        .collect()
}

fn dedup(mut profiles: Vec<ShellProfile>) -> Vec<ShellProfile> {
    let mut seen = std::collections::HashSet::new();
    profiles.retain(|p| seen.insert(p.id.clone()));
    profiles
}

fn shell_name(id: &str) -> &'static str {
    match id {
        "bash" => "Bash",
        "zsh" => "Zsh",
        "fish" => "Fish",
        "sh" => "sh",
        "dash" => "dash",
        "ksh" => "ksh",
        "tcsh" => "tcsh",
        "csh" => "csh",
        _ => "Shell",
    }
}

pub fn detect_profiles(os: OsKind, probe: &dyn FsProbe) -> Vec<ShellProfile> {
    match os {
        OsKind::Unix => detect_unix(probe),
        OsKind::Windows => detect_windows(probe),
    }
}

fn detect_unix(probe: &dyn FsProbe) -> Vec<ShellProfile> {
    let Some(listing) = probe.read_to_string("/etc/shells") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in listing.lines() {
        let path = line.trim();
        if path.is_empty() || path.starts_with('#') || !probe.exists(path) {
            continue;
        }
        let id = path.rsplit('/').next().unwrap_or(path).to_string();
        if id.is_empty() {
            continue;
        }
        out.push(ShellProfile {
            name: shell_name(&id).to_string(),
            id,
            path: path.to_string(),
            args: Vec::new(),
        });
    }
    dedup(out)
}

fn find_in_path(probe: &dyn FsProbe, exe: &str) -> Option<String> {
    for dir in probe.path_dirs() {
        let candidate = format!("{}{}{}", dir.trim_end_matches(['/', '\\']), '\\', exe);
        if probe.exists(&candidate) {
            return Some(candidate);
        }
        let candidate = format!("{}{}{}", dir.trim_end_matches(['/', '\\']), '/', exe);
        if probe.exists(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn detect_windows(probe: &dyn FsProbe) -> Vec<ShellProfile> {
    let mut out = Vec::new();
    let sys = "C:\\Windows\\System32";

    let powershell = format!("{sys}\\WindowsPowerShell\\v1.0\\powershell.exe");
    if probe.exists(&powershell) {
        out.push(ShellProfile {
            id: "powershell".into(),
            name: "Windows PowerShell".into(),
            path: powershell,
            args: vec!["-NoLogo".into()],
        });
    }

    let pwsh = [
        "C:\\Program Files\\PowerShell\\7\\pwsh.exe".to_string(),
        "C:\\Program Files\\PowerShell\\7-preview\\pwsh.exe".to_string(),
    ]
    .into_iter()
    .find(|p| probe.exists(p))
    .or_else(|| find_in_path(probe, "pwsh.exe"));
    if let Some(path) = pwsh {
        out.push(ShellProfile {
            id: "pwsh".into(),
            name: "PowerShell 7".into(),
            path,
            args: vec!["-NoLogo".into()],
        });
    }

    let cmd = format!("{sys}\\cmd.exe");
    if probe.exists(&cmd) {
        out.push(ShellProfile {
            id: "cmd".into(),
            name: "Command Prompt".into(),
            path: cmd,
            args: Vec::new(),
        });
    }

    let git_bash = [
        "C:\\Program Files\\Git\\bin\\bash.exe".to_string(),
        "C:\\Program Files (x86)\\Git\\bin\\bash.exe".to_string(),
        "C:\\Program Files\\Git\\usr\\bin\\bash.exe".to_string(),
    ]
    .into_iter()
    .find(|p| probe.exists(p))
    .or_else(|| find_in_path(probe, "bash.exe"));
    if let Some(path) = git_bash {
        out.push(ShellProfile {
            id: "git-bash".into(),
            name: "Git Bash".into(),
            path,
            args: vec!["--login".into(), "-i".into()],
        });
    }

    let wsl_exe = format!("{sys}\\wsl.exe");
    for distro in probe.list_wsl_distros() {
        let distro = distro.trim().to_string();
        if distro.is_empty() {
            continue;
        }
        let safe = distro
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect::<String>();
        out.push(ShellProfile {
            id: format!("wsl-{safe}"),
            name: format!("WSL: {distro}"),
            path: wsl_exe.clone(),
            args: vec!["-d".into(), distro],
        });
    }

    dedup(out)
}

pub fn list_shell_profiles() -> Vec<ShellProfile> {
    let os = if cfg!(windows) {
        OsKind::Windows
    } else {
        OsKind::Unix
    };
    detect_profiles(os, &RealProbe)
}

pub fn find_profile(id: &str) -> Option<ShellProfile> {
    if id.is_empty() {
        return list_shell_profiles().into_iter().next();
    }
    list_shell_profiles().into_iter().find(|p| p.id == id)
}

/// Test double: a tiny in-memory filesystem for both OS layouts.
pub struct FakeProbe {
    pub files: HashMap<String, String>,
    pub dirs: Vec<String>,
    pub wsl: Vec<String>,
}

impl FakeProbe {
    pub fn new() -> Self {
        Self {
            files: HashMap::new(),
            dirs: Vec::new(),
            wsl: Vec::new(),
        }
    }
    pub fn file(mut self, path: &str, content: &str) -> Self {
        self.files.insert(path.to_string(), content.to_string());
        self
    }
    pub fn path_dir(mut self, dir: &str) -> Self {
        self.dirs.push(dir.to_string());
        self
    }
    pub fn wsl(mut self, distros: &[&str]) -> Self {
        self.wsl = distros.iter().map(|s| s.to_string()).collect();
        self
    }
}

impl Default for FakeProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl FsProbe for FakeProbe {
    fn exists(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }
    fn read_to_string(&self, path: &str) -> Option<String> {
        self.files.get(path).cloned()
    }
    fn path_dirs(&self) -> Vec<String> {
        self.dirs.clone()
    }
    fn list_wsl_distros(&self) -> Vec<String> {
        self.wsl.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_reads_etc_shells_and_keeps_only_existing() {
        let probe = FakeProbe::new().file(
            "/etc/shells",
            "# comment\n/bin/sh\n/bin/bash\n/bin/zsh\n/usr/bin/fish\n/bin/missing\n",
        );
        // FakeProbe only has files; register the existing shells as entries.
        let mut probe = probe;
        for p in ["/bin/sh", "/bin/bash", "/bin/zsh"] {
            probe.files.insert(p.to_string(), String::new());
        }
        let profiles = detect_profiles(OsKind::Unix, &probe);
        let ids: Vec<&str> = profiles.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["sh", "bash", "zsh"]);
        assert_eq!(profiles[1].path, "/bin/bash");
        assert_eq!(profiles[1].name, "Bash");
    }

    #[test]
    fn windows_detects_shells_git_bash_and_wsl() {
        let mut probe = FakeProbe::new()
            .file(
                "C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe",
                "",
            )
            .file("C:\\Windows\\System32\\cmd.exe", "")
            .file("C:\\Program Files\\Git\\bin\\bash.exe", "")
            .path_dir("C:\\Tools")
            .file("C:\\Tools\\pwsh.exe", "")
            .wsl(&["Ubuntu-24.04", "Debian"]);
        // add trailing newline style junk handled by list_wsl_distros real parser
        probe.wsl.push("".into());
        let profiles = detect_profiles(OsKind::Windows, &probe);
        let ids: Vec<&str> = profiles.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "powershell",
                "pwsh",
                "cmd",
                "git-bash",
                "wsl-ubuntu-24-04",
                "wsl-debian"
            ]
        );
        assert_eq!(profiles[1].path, "C:\\Tools\\pwsh.exe");
        assert_eq!(profiles[4].args, vec!["-d", "Ubuntu-24.04"]);
        assert!(profiles.iter().all(|p| !p.path.is_empty()));
    }

    #[test]
    fn windows_missing_pwsh_and_git_bash_are_omitted() {
        let probe = FakeProbe::new()
            .file("C:\\Windows\\System32\\cmd.exe", "")
            .path_dir("C:\\Empty");
        let ids: Vec<String> = detect_profiles(OsKind::Windows, &probe)
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(ids, vec!["cmd"]);
    }

    #[test]
    fn wsl_utf16_listing_is_decoded() {
        let text = "Ubuntu-24.04\r\nDebian\r\n\0";
        let utf16: Vec<u8> = "Ubuntu-24.04\r\nDebian\r\n\0"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        let parsed = decode_listing(&utf16);
        assert_eq!(parsed, vec!["Ubuntu-24.04", "Debian"]);
        assert_eq!(
            decode_listing(text.as_bytes()),
            vec!["Ubuntu-24.04", "Debian"]
        );
    }

    #[test]
    fn real_detection_does_not_panic() {
        let _ = list_shell_profiles();
    }
}
