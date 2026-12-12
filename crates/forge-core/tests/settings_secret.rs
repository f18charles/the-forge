//! Trust rule 8: the API key never reaches settings.json or any serialized
//! user-visible payload.

use forge_core::settings::save_settings_to;
use forge_protocol::Settings;
use std::fs;
use tempfile::TempDir;

const FAKE_KEY: &str = "sk-test-do-not-leak-1234567890";

#[test]
fn api_key_never_written_to_settings_file() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("settings.json");
    let settings = Settings { api_key_set: true, ..Settings::default() };
    save_settings_to(&path, &settings).unwrap();
    let body = fs::read_to_string(&path).unwrap();
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(json.get("apiKey").is_none());
    assert!(!body.contains(FAKE_KEY));
    assert_eq!(json.get("apiKeySet").and_then(|v| v.as_bool()), Some(false));
}

#[test]
fn settings_serialization_has_no_key_field() {
    let settings = Settings { api_key_set: true, ..Settings::default() };
    let json = serde_json::to_string(&settings).unwrap();
    assert!(!json.contains(FAKE_KEY));
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(parsed.get("apiKey").is_none());
}
