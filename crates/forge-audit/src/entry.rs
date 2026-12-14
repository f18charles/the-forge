use forge_protocol::ForgeResult;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuditKind {
    ContextLoaded,
    ToolCall,
    Staged,
    Accepted,
    Rejected,
    ConflictRaised,
    ConflictResolved,
    CommandApproved,
    UserFileOp,
    RulesModified,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub seq: u64,
    pub ts: i64,
    pub session_id: Option<String>,
    pub kind: AuditKind,
    pub detail: serde_json::Value,
    pub prev_hash: String,
    pub hash: String,
}

pub const GENESIS_PREV_HASH: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

/// Canonical JSON: sort object keys. serde_json already preserves insertion order
/// for maps, so we normalize by round-tripping through BTreeMap.
fn canonicalize(v: &serde_json::Value) -> serde_json::Value {
    match v {
        serde_json::Value::Object(m) => {
            let sorted: std::collections::BTreeMap<String, serde_json::Value> = m
                .iter()
                .map(|(k, v)| (k.clone(), canonicalize(v)))
                .collect();
            serde_json::Value::Object(sorted.into_iter().collect())
        }
        serde_json::Value::Array(a) => {
            serde_json::Value::Array(a.iter().map(canonicalize).collect())
        }
        other => other.clone(),
    }
}

/// hash = hex(sha256(prev_hash + canonical_json(seq, ts, sessionId, kind, detail)))
pub fn compute_hash(
    prev_hash: &str,
    seq: u64,
    ts: i64,
    session_id: Option<&str>,
    kind: &AuditKind,
    detail: &serde_json::Value,
) -> ForgeResult<String> {
    let obj = serde_json::json!({
        "seq": seq,
        "ts": ts,
        "sessionId": session_id,
        "kind": kind,
        "detail": canonicalize(detail),
    });
    let s = serde_json::to_string(&canonicalize(&obj))?;
    let mut h = Sha256::new();
    h.update(prev_hash.as_bytes());
    h.update(s.as_bytes());
    Ok(hex::encode(h.finalize()))
}
