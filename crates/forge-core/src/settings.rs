use forge_protocol::{ForgeError, ForgeResult, Settings};
use std::path::PathBuf;

const SERVICE: &str = "forge";
const USER: &str = "api-key";

fn config_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("forge").join("settings.json")
}

pub fn load_settings() -> Settings {
    let p = config_path();
    if let Ok(s) = std::fs::read_to_string(&p) {
        if let Ok(mut v) = serde_json::from_str::<Settings>(&s) {
            migrate_settings(&mut v);
            v.api_key_set = get_api_key().is_some();
            return v;
        }
    }
    Settings { api_key_set: get_api_key().is_some(), ..Settings::default() }
}

pub fn save_settings(s: &Settings) -> ForgeResult<()> {
    save_settings_to(&config_path(), s)
}

/// Write settings without ever persisting the API key (trust rule 8).
pub fn save_settings_to(p: &std::path::Path, s: &Settings) -> ForgeResult<()> {
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ForgeError::io(format!("mkdir {}: {e}", parent.display())))?;
    }
    let mut clone = s.clone();
    clone.api_key_set = false;
    let json = serde_json::to_string_pretty(&clone)?;
    std::fs::write(p, json)
        .map_err(|e| ForgeError::io(format!("write {}: {e}", p.display())))?;
    Ok(())
}

pub fn get_api_key() -> Option<String> {
    let entry = keyring::Entry::new(SERVICE, USER).ok()?;
    entry.get_password().ok()
}

pub fn set_api_key(key: &str) -> ForgeResult<()> {
    let entry = keyring::Entry::new(SERVICE, USER)
        .map_err(|e| ForgeError::internal(format!("keyring: {e}")))?;
    entry
        .set_password(key)
        .map_err(|e| ForgeError::internal(format!("keyring set: {e}")))?;
    Ok(())
}

/// Rewrite legacy DeepSeek model names to the accepted IDs.
pub fn migrate_settings(s: &mut Settings) {
    let fix = |m: &mut String| {
        *m = match m.as_str() {
            "deepseek-pro" => "deepseek-v4-pro".to_string(),
            "deepseek-chat" | "deepseek-reasoner" => "deepseek-flash".to_string(),
            other => other.to_string(),
        };
    };
    fix(&mut s.models.architect);
    fix(&mut s.models.builder);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_model_ids_are_migrated() {
        let old = r#"{
            "provider": "deepseek",
            "baseUrl": "https://api.deepseek.com",
            "apiKeySet": false,
            "models": { "architect": "deepseek-pro", "builder": "deepseek-chat" },
            "sessionBudgetUsd": 5.0,
            "gateMode": "hard",
            "rereadContext": true,
            "approveShellCommands": true,
            "protectedPaths": [],
            "editor": { "fontSize": 13, "wordWrap": false, "defaultView": "changes" },
            "theme": "materialDark"
        }"#;
        let mut s: Settings = serde_json::from_str(old).unwrap();
        migrate_settings(&mut s);
        assert_eq!(s.models.architect, "deepseek-v4-pro");
        assert_eq!(s.models.builder, "deepseek-flash");
    }

    #[test]
    fn reasoner_model_migrates_to_flash() {
        let mut s = Settings::default();
        s.models.architect = "deepseek-reasoner".to_string();
        s.models.builder = "deepseek-reasoner".to_string();
        migrate_settings(&mut s);
        assert_eq!(s.models.architect, "deepseek-flash");
        assert_eq!(s.models.builder, "deepseek-flash");
    }

    #[test]
    fn current_ids_are_left_alone() {
        let mut s = Settings::default();
        migrate_settings(&mut s);
        assert_eq!(s.models.architect, "deepseek-v4-pro");
        assert_eq!(s.models.builder, "deepseek-flash");
    }
}