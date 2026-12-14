use crate::providers::ChatMessage;
use forge_protocol::{ForgeError, ForgeResult, SessionInfo, TranscriptItem};
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::Mutex;

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn open(path: &Path) -> ForgeResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| ForgeError::io(format!("mkdir {}: {e}", parent.display())))?;
        }
        let conn = Connection::open(path)
            .map_err(|e| ForgeError::io(format!("open db {}: {e}", path.display())))?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|e| ForgeError::io(format!("wal: {e}")))?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS sessions(id TEXT PRIMARY KEY, json TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS transcript(session_id TEXT NOT NULL, seq INTEGER NOT NULL, json TEXT NOT NULL, PRIMARY KEY(session_id, seq));
            CREATE TABLE IF NOT EXISTS history(session_id TEXT NOT NULL, seq INTEGER NOT NULL, json TEXT NOT NULL, PRIMARY KEY(session_id, seq));
            CREATE TABLE IF NOT EXISTS usage(session_id TEXT PRIMARY KEY, input INTEGER, output INTEGER, cost REAL);
            "#,
        )
        .map_err(|e| ForgeError::io(format!("schema: {e}")))?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn save_session(&self, s: &SessionInfo) -> ForgeResult<()> {
        let json = serde_json::to_string(s)?;
        let c = self
            .conn
            .lock()
            .map_err(|_| ForgeError::internal("db poisoned"))?;
        c.execute(
            "INSERT INTO sessions(id, json) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET json = excluded.json",
            params![s.id, json],
        )
        .map_err(|e| ForgeError::io(format!("save_session: {e}")))?;
        Ok(())
    }

    pub fn load_sessions(&self) -> ForgeResult<Vec<SessionInfo>> {
        let c = self
            .conn
            .lock()
            .map_err(|_| ForgeError::internal("db poisoned"))?;
        let mut stmt = c
            .prepare("SELECT json FROM sessions")
            .map_err(|e| ForgeError::io(format!("load_sessions prep: {e}")))?;
        let rows = stmt
            .query_map([], |row| {
                let s: String = row.get(0)?;
                Ok(s)
            })
            .map_err(|e| ForgeError::io(format!("load_sessions query: {e}")))?;
        let mut out = Vec::new();
        for r in rows.flatten() {
            if let Ok(s) = serde_json::from_str::<SessionInfo>(&r) {
                out.push(s);
            }
        }
        Ok(out)
    }

    pub fn append_transcript(&self, sid: &str, item: &TranscriptItem) -> ForgeResult<()> {
        let json = serde_json::to_string(item)?;
        let c = self
            .conn
            .lock()
            .map_err(|_| ForgeError::internal("db poisoned"))?;
        let seq: i64 = c
            .query_row(
                "SELECT COALESCE(MAX(seq), -1) + 1 FROM transcript WHERE session_id = ?1",
                params![sid],
                |row| row.get(0),
            )
            .map_err(|e| ForgeError::io(format!("transcript seq: {e}")))?;
        c.execute(
            "INSERT INTO transcript(session_id, seq, json) VALUES (?1, ?2, ?3)",
            params![sid, seq, json],
        )
        .map_err(|e| ForgeError::io(format!("append_transcript: {e}")))?;
        Ok(())
    }

    pub fn load_transcript(&self, sid: &str) -> ForgeResult<Vec<TranscriptItem>> {
        let c = self
            .conn
            .lock()
            .map_err(|_| ForgeError::internal("db poisoned"))?;
        let mut stmt = c
            .prepare("SELECT json FROM transcript WHERE session_id = ?1 ORDER BY seq")
            .map_err(|e| ForgeError::io(format!("load_transcript prep: {e}")))?;
        let rows = stmt
            .query_map(params![sid], |row| {
                let s: String = row.get(0)?;
                Ok(s)
            })
            .map_err(|e| ForgeError::io(format!("load_transcript query: {e}")))?;
        let mut out = Vec::new();
        for r in rows.flatten() {
            if let Ok(it) = serde_json::from_str::<TranscriptItem>(&r) {
                out.push(it);
            }
        }
        Ok(out)
    }

    pub fn append_history(&self, sid: &str, m: &ChatMessage) -> ForgeResult<()> {
        let json = serde_json::to_string(m)?;
        let c = self
            .conn
            .lock()
            .map_err(|_| ForgeError::internal("db poisoned"))?;
        let seq: i64 = c
            .query_row(
                "SELECT COALESCE(MAX(seq), -1) + 1 FROM history WHERE session_id = ?1",
                params![sid],
                |row| row.get(0),
            )
            .map_err(|e| ForgeError::io(format!("history seq: {e}")))?;
        c.execute(
            "INSERT INTO history(session_id, seq, json) VALUES (?1, ?2, ?3)",
            params![sid, seq, json],
        )
        .map_err(|e| ForgeError::io(format!("append_history: {e}")))?;
        Ok(())
    }

    pub fn load_history(&self, sid: &str) -> ForgeResult<Vec<ChatMessage>> {
        let c = self
            .conn
            .lock()
            .map_err(|_| ForgeError::internal("db poisoned"))?;
        let mut stmt = c
            .prepare("SELECT json FROM history WHERE session_id = ?1 ORDER BY seq")
            .map_err(|e| ForgeError::io(format!("load_history prep: {e}")))?;
        let rows = stmt
            .query_map(params![sid], |row| {
                let s: String = row.get(0)?;
                Ok(s)
            })
            .map_err(|e| ForgeError::io(format!("load_history query: {e}")))?;
        let mut out = Vec::new();
        for r in rows.flatten() {
            if let Ok(m) = serde_json::from_str::<ChatMessage>(&r) {
                out.push(m);
            }
        }
        Ok(out)
    }
}
