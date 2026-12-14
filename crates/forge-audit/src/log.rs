use crate::entry::{compute_hash, AuditEntry, AuditKind, GENESIS_PREV_HASH};
use forge_protocol::{ForgeError, ForgeResult};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct VerifyReport {
    pub ok: bool,
    pub entries: u64,
    pub first_bad_seq: Option<u64>,
}

pub struct AuditLog {
    path: PathBuf,
    last_hash: String,
    next_seq: u64,
}

impl AuditLog {
    /// Open (or create) the log, continuing the chain from the last entry.
    pub fn open(path: PathBuf) -> ForgeResult<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| ForgeError::io(format!("mkdir {}: {e}", parent.display())))?;
        }
        let (last_hash, next_seq) = read_tail(&path)?;
        if !path.exists() {
            File::create(&path)
                .map_err(|e| ForgeError::io(format!("create {}: {e}", path.display())))?;
        }
        Ok(Self {
            path,
            last_hash,
            next_seq,
        })
    }

    pub fn append(
        &mut self,
        session_id: Option<&str>,
        kind: AuditKind,
        detail: serde_json::Value,
    ) -> ForgeResult<AuditEntry> {
        let ts = chrono::Utc::now().timestamp_millis();
        let prev_hash = self.last_hash.clone();
        let seq = self.next_seq;
        let hash = compute_hash(&prev_hash, seq, ts, session_id, &kind, &detail)?;
        let entry = AuditEntry {
            seq,
            ts,
            session_id: session_id.map(|s| s.to_string()),
            kind,
            detail,
            prev_hash,
            hash: hash.clone(),
        };
        let line = serde_json::to_string(&entry)?;
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|e| ForgeError::io(format!("open {}: {e}", self.path.display())))?;
        f.write_all(line.as_bytes())
            .map_err(|e| ForgeError::io(format!("write {}: {e}", self.path.display())))?;
        f.write_all(b"\n")
            .map_err(|e| ForgeError::io(format!("write nl {}: {e}", self.path.display())))?;
        f.flush()
            .map_err(|e| ForgeError::io(format!("flush {}: {e}", self.path.display())))?;
        self.last_hash = hash;
        self.next_seq = seq + 1;
        tracing::debug!(seq, "audit appended");
        Ok(entry)
    }

    /// Recompute the whole chain and report the first bad seq.
    pub fn verify(path: &Path) -> ForgeResult<VerifyReport> {
        let f = File::open(path)
            .map_err(|e| ForgeError::io(format!("open {}: {e}", path.display())))?;
        let reader = BufReader::new(f);
        let mut prev_hash = GENESIS_PREV_HASH.to_string();
        let mut entries: u64 = 0;
        let mut first_bad = None;
        for line in reader.lines() {
            let line = line.map_err(|e| ForgeError::io(format!("read {}: {e}", path.display())))?;
            if line.trim().is_empty() {
                continue;
            }
            let entry: AuditEntry = serde_json::from_str(&line)?;
            let expected = compute_hash(
                &prev_hash,
                entry.seq,
                entry.ts,
                entry.session_id.as_deref(),
                &entry.kind,
                &entry.detail,
            )?;
            if (entry.prev_hash != prev_hash || entry.hash != expected) && first_bad.is_none() {
                first_bad = Some(entry.seq);
            }
            prev_hash = entry.hash.clone();
            entries += 1;
        }
        Ok(VerifyReport {
            ok: first_bad.is_none(),
            entries,
            first_bad_seq: first_bad,
        })
    }

    pub fn tail(&self, n: usize) -> ForgeResult<Vec<AuditEntry>> {
        let f = File::open(&self.path)
            .map_err(|e| ForgeError::io(format!("open {}: {e}", self.path.display())))?;
        let reader = BufReader::new(f);
        let mut all = Vec::new();
        for line in reader.lines() {
            let line =
                line.map_err(|e| ForgeError::io(format!("read {}: {e}", self.path.display())))?;
            if line.trim().is_empty() {
                continue;
            }
            let entry: AuditEntry = serde_json::from_str(&line)?;
            all.push(entry);
        }
        let start = all.len().saturating_sub(n);
        Ok(all.split_off(start))
    }
}

fn read_tail(path: &Path) -> ForgeResult<(String, u64)> {
    if !path.exists() {
        return Ok((GENESIS_PREV_HASH.to_string(), 0));
    }
    let f =
        File::open(path).map_err(|e| ForgeError::io(format!("open {}: {e}", path.display())))?;
    let reader = BufReader::new(f);
    let mut last: Option<AuditEntry> = None;
    for line in reader.lines() {
        let line = line.map_err(|e| ForgeError::io(format!("read {}: {e}", path.display())))?;
        if line.trim().is_empty() {
            continue;
        }
        let entry: AuditEntry = serde_json::from_str(&line)?;
        last = Some(entry);
    }
    match last {
        Some(e) => Ok((e.hash, e.seq + 1)),
        None => Ok((GENESIS_PREV_HASH.to_string(), 0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn tmp_log() -> (TempDir, AuditLog) {
        let d = TempDir::new().unwrap();
        let l = AuditLog::open(d.path().join("audit.log")).unwrap();
        (d, l)
    }

    #[test]
    fn chain_verifies() {
        let (d, mut l) = tmp_log();
        l.append(Some("s1"), AuditKind::ToolCall, serde_json::json!({"n": 1}))
            .unwrap();
        l.append(None, AuditKind::Warning, serde_json::json!({"w": true}))
            .unwrap();
        let r = AuditLog::verify(&d.path().join("audit.log")).unwrap();
        assert!(r.ok);
        assert_eq!(r.entries, 2);
    }

    #[test]
    fn tamper_breaks_chain() {
        let (d, mut l) = tmp_log();
        l.append(Some("s1"), AuditKind::Staged, serde_json::json!({"p": "a"}))
            .unwrap();
        l.append(
            Some("s1"),
            AuditKind::Accepted,
            serde_json::json!({"p": "a"}),
        )
        .unwrap();
        let path = d.path().join("audit.log");
        let content = fs::read_to_string(&path).unwrap();
        let mut lines: Vec<&str> = content.lines().collect();
        lines[0] = r#"{"seq":0,"ts":1,"sessionId":"s1","kind":"staged","detail":{"p":"tampered"},"prevHash":"0000000000000000000000000000000000000000000000000000000000000000","hash":"bad"}"#;
        fs::write(&path, lines.join("\n") + "\n").unwrap();
        let r = AuditLog::verify(&path).unwrap();
        assert!(!r.ok);
        assert_eq!(r.first_bad_seq, Some(0));
    }

    #[test]
    fn reopen_continues_chain() {
        let (d, mut l) = tmp_log();
        l.append(None, AuditKind::ContextLoaded, serde_json::json!({"f": 4}))
            .unwrap();
        let path = d.path().join("audit.log");
        drop(l);
        let mut l2 = AuditLog::open(path.clone()).unwrap();
        l2.append(None, AuditKind::ToolCall, serde_json::json!({"n": 2}))
            .unwrap();
        let r = AuditLog::verify(&path).unwrap();
        assert!(r.ok);
        assert_eq!(r.entries, 2);
    }
}
