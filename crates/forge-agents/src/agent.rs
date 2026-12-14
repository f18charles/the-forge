use forge_protocol::{Role, SessionInfo, SessionState, Settings};
use uuid::Uuid;

pub struct AgentSpec {
    pub session: SessionInfo,
}

pub fn new_session(role: Role, name: &str, settings: &Settings) -> SessionInfo {
    let choice = match role {
        Role::Architect => settings.models.architect.clone(),
        _ => settings.models.builder.clone(),
    };
    SessionInfo {
        id: Uuid::new_v4().to_string(),
        name: name.to_string(),
        role,
        state: SessionState::Idle,
        model: choice.model,
        provider: choice.provider,
        progress: 0.0,
        step_label: String::new(),
        started_at: now_ms(),
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
