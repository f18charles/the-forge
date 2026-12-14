use forge_protocol::{default_providers, ForgeError, ForgeResult, Settings};
use std::path::PathBuf;

const SERVICE: &str = "forge";
const LEGACY_USER: &str = "api-key";

fn user_for(provider_id: &str) -> String {
    format!("api-key:{provider_id}")
}

fn config_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("forge").join("settings.json")
}

pub fn load_settings() -> Settings {
    let p = config_path();
    let mut settings = match std::fs::read_to_string(&p) {
        Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(mut value) => {
                migrate_settings(&mut value);
                serde_json::from_value::<Settings>(value).unwrap_or_default()
            }
            Err(_) => Settings::default(),
        },
        Err(_) => Settings::default(),
    };
    adopt_legacy_key(&settings);
    populate_key_state(&mut settings);
    settings
}

/// Rewrite old settings JSON (provider enum + string model ids, no registry)
/// into the current shape.
pub fn migrate_settings(v: &mut serde_json::Value) {
    let Some(obj) = v.as_object_mut() else {
        *v = serde_json::to_value(Settings::default()).unwrap_or_default();
        return;
    };

    let default_provider = obj
        .get("provider")
        .and_then(|p| p.as_str())
        .unwrap_or("deepseek")
        .to_string();
    let legacy_base_url = obj
        .get("baseUrl")
        .and_then(|b| b.as_str())
        .map(str::to_string);

    // Legacy global fields are gone from the model.
    obj.remove("baseUrl");
    obj.remove("apiKeySet");

    let missing_providers = obj
        .get("providers")
        .and_then(|p| p.as_array())
        .map(|a| a.is_empty())
        .unwrap_or(true);
    if missing_providers {
        obj.insert(
            "providers".to_string(),
            serde_json::to_value(default_providers()).unwrap_or_default(),
        );
    }
    if let Some(base_url) = legacy_base_url {
        if let Some(providers) = obj.get_mut("providers").and_then(|p| p.as_array_mut()) {
            for p in providers {
                if p.get("id").and_then(|id| id.as_str()) == Some(default_provider.as_str()) {
                    p["baseUrl"] = serde_json::Value::String(base_url.clone());
                }
            }
        }
    }

    // A provider id that no longer exists must not brick every run: coerce it
    // to the first registered provider (presets start with DeepSeek).
    let known: Vec<String> = obj
        .get("providers")
        .and_then(|p| p.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|p| p.get("id").and_then(|id| id.as_str()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let first_known = known
        .first()
        .cloned()
        .unwrap_or_else(|| "deepseek".to_string());
    if !known.is_empty() && !known.contains(&default_provider) {
        obj.insert(
            "provider".to_string(),
            serde_json::Value::String(first_known.clone()),
        );
    }

    if let Some(models) = obj.get_mut("models").and_then(|m| m.as_object_mut()) {
        for role in ["architect", "builder"] {
            let Some(entry) = models.get_mut(role) else {
                continue;
            };
            if let Some(model_id) = entry.as_str() {
                let migrated = migrate_model_id(model_id);
                *entry = serde_json::json!({
                    "provider": default_provider,
                    "model": migrated
                });
            } else if let Some(provider) = entry.get("provider").and_then(|p| p.as_str()) {
                if !known.is_empty() && !known.iter().any(|k| k == provider) {
                    entry["provider"] = serde_json::Value::String(first_known.clone());
                }
            }
        }
    }
}

fn migrate_model_id(model: &str) -> String {
    match model {
        "deepseek-pro" => "deepseek-v4-pro".to_string(),
        "deepseek-chat" | "deepseek-reasoner" => "deepseek-flash".to_string(),
        other => other.to_string(),
    }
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
    for provider in &mut clone.providers {
        provider.api_key_set = false;
    }
    let json = serde_json::to_string_pretty(&clone)?;
    std::fs::write(p, json).map_err(|e| ForgeError::io(format!("write {}: {e}", p.display())))?;
    Ok(())
}

/// True when every provider entry reflects whether the keychain holds a key.
pub fn populate_key_state(s: &mut Settings) {
    for provider in &mut s.providers {
        provider.api_key_set = get_api_key(&provider.id).is_some();
    }
}

/// Copy a key saved by the pre-registry build to the default provider.
fn adopt_legacy_key(s: &Settings) {
    if get_api_key(&s.provider).is_some() {
        return;
    }
    let Some(legacy) = legacy_api_key() else {
        return;
    };
    let _ = set_api_key(&s.provider, &legacy);
}

fn legacy_api_key() -> Option<String> {
    let entry = keyring::Entry::new(SERVICE, LEGACY_USER).ok()?;
    entry.get_password().ok()
}

pub fn get_api_key(provider_id: &str) -> Option<String> {
    let entry = keyring::Entry::new(SERVICE, &user_for(provider_id)).ok()?;
    entry.get_password().ok().filter(|k| !k.is_empty())
}

/// Keychain failure text with the OS-specific fix so the UI can show it as-is.
pub fn keyring_unavailable_message(detail: &str) -> String {
    if cfg!(target_os = "windows") {
        format!(
            "OS keychain unavailable: {detail}. Fix: check Windows Credential Manager is running, then retry."
        )
    } else if cfg!(target_os = "linux") {
        format!(
            "OS keychain unavailable: {detail}. Fix: start a keyring such as gnome-keyring-daemon --start --components=secrets inside a D-Bus session (or enrol an encrypted-file fallback in Settings)."
        )
    } else {
        format!("OS keychain unavailable: {detail}. Fix: unlock the system keychain, then retry.")
    }
}

pub fn set_api_key(provider_id: &str, key: &str) -> ForgeResult<()> {
    let entry = keyring::Entry::new(SERVICE, &user_for(provider_id))
        .map_err(|e| ForgeError::internal(keyring_unavailable_message(&e.to_string())))?;
    entry
        .set_password(key)
        .map_err(|e| ForgeError::internal(keyring_unavailable_message(&e.to_string())))?;
    Ok(())
}

pub fn clear_api_key(provider_id: &str) -> ForgeResult<()> {
    let entry = keyring::Entry::new(SERVICE, &user_for(provider_id))
        .map_err(|e| ForgeError::internal(keyring_unavailable_message(&e.to_string())))?;
    let _ = entry.delete_credential();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_protocol::ReasoningLevel;

    fn legacy_json() -> serde_json::Value {
        serde_json::json!({
            "provider": "deepseek",
            "baseUrl": "https://api.deepseek.com",
            "apiKeySet": true,
            "models": { "architect": "deepseek-pro", "builder": "deepseek-chat" },
            "sessionBudgetUsd": 5.0,
            "gateMode": "hard",
            "rereadContext": true,
            "approveShellCommands": true,
            "protectedPaths": [],
            "editor": { "fontSize": 13, "wordWrap": false, "defaultView": "changes" },
            "theme": "materialDark"
        })
    }

    #[test]
    fn legacy_model_ids_are_migrated() {
        let mut v = legacy_json();
        migrate_settings(&mut v);
        let s: Settings = serde_json::from_value(v).unwrap();
        assert_eq!(s.models.architect.model, "deepseek-v4-pro");
        assert_eq!(s.models.builder.model, "deepseek-flash");
        assert_eq!(s.models.architect.provider, "deepseek");
    }

    #[test]
    fn reasoner_model_migrates_to_flash() {
        let mut v = legacy_json();
        v["models"]["architect"] = serde_json::json!("deepseek-reasoner");
        migrate_settings(&mut v);
        let s: Settings = serde_json::from_value(v).unwrap();
        assert_eq!(s.models.architect.model, "deepseek-flash");
    }

    #[test]
    fn legacy_settings_get_the_provider_registry() {
        let mut v = legacy_json();
        migrate_settings(&mut v);
        let s: Settings = serde_json::from_value(v).unwrap();
        assert!(s.providers.iter().any(|p| p.id == "deepseek"));
        assert_eq!(s.reasoning.architect, ReasoningLevel::High);
        // The legacy global key flag is not carried as provider state.
        assert!(s.providers.iter().all(|p| !p.api_key_set));
    }

    #[test]
    fn custom_provider_survives_migration() {
        let mut v = legacy_json();
        v["providers"] = serde_json::json!([{
            "id": "local",
            "name": "Local",
            "kind": "openai",
            "baseUrl": "http://localhost:9999/v1",
            "headers": {"X-Test": "1"},
            "models": [{"id": "m", "name": "m", "contextWindow": null, "supportsTools": true, "supportsReasoning": false}],
            "apiKeySet": false
        }]);
        migrate_settings(&mut v);
        let s: Settings = serde_json::from_value(v).unwrap();
        assert_eq!(s.providers.len(), 1);
        assert_eq!(
            s.providers[0].headers.get("X-Test").map(String::as_str),
            Some("1")
        );
    }

    #[test]
    fn unknown_provider_id_is_coerced() {
        let mut v = legacy_json();
        v["provider"] = serde_json::json!("some-old-provider");
        v["models"]["architect"] = serde_json::json!({
            "provider": "some-old-provider",
            "model": "deepseek-v4-pro"
        });
        migrate_settings(&mut v);
        let s: Settings = serde_json::from_value(v).unwrap();
        assert_eq!(s.provider, "deepseek");
        assert_eq!(s.models.architect.provider, "deepseek");
    }

    #[test]
    fn keyring_errors_include_a_fix() {
        let msg = keyring_unavailable_message("no secret service");
        assert!(msg.contains("no secret service"));
        assert!(msg.contains("Fix:"));
        assert!(
            msg.contains("keyring")
                || msg.contains("Credential Manager")
                || msg.contains("keychain")
        );
    }

    #[test]
    fn current_ids_are_left_alone() {
        let mut s = Settings::default();
        populate_key_state(&mut s);
        assert_eq!(s.models.architect.model, "deepseek-v4-pro");
        assert_eq!(s.models.builder.model, "deepseek-flash");
        assert_eq!(
            s.models.architect,
            forge_protocol::ModelRef::new("deepseek", "deepseek-v4-pro")
        );
    }
}
