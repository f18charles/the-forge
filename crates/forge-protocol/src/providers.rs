//! Provider registry: data-driven provider presets and per-provider models.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderKind {
    #[serde(rename = "openai")]
    OpenAi,
    #[serde(rename = "anthropic")]
    Anthropic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub context_window: Option<u64>,
    pub supports_tools: bool,
    pub supports_reasoning: bool,
}

impl ModelInfo {
    pub fn simple(id: &str) -> Self {
        Self {
            id: id.to_string(),
            name: id.to_string(),
            context_window: None,
            supports_tools: true,
            supports_reasoning: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub kind: ProviderKind,
    pub base_url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub models: Vec<ModelInfo>,
    #[serde(default)]
    pub api_key_set: bool,
}

impl ProviderConfig {
    fn new(id: &str, name: &str, kind: ProviderKind, base_url: &str) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            kind,
            base_url: base_url.to_string(),
            headers: BTreeMap::new(),
            models: Vec::new(),
            api_key_set: false,
        }
    }

    fn with_models(mut self, models: Vec<ModelInfo>) -> Self {
        self.models = models;
        self
    }

    /// True only when the registry entry for this model declares reasoning
    /// support. Providers that did not declare it must never receive the
    /// DeepSeek-specific `thinking` parameter.
    pub fn supports_reasoning_for(&self, model: &str) -> bool {
        self.models
            .iter()
            .find(|m| m.id == model)
            .map(|m| m.supports_reasoning)
            .unwrap_or(false)
    }
}

/// Built-in provider presets. Data, not code paths: adding a provider here is
/// enough, and users can add custom OpenAI-compatible endpoints at runtime.
pub fn default_providers() -> Vec<ProviderConfig> {
    vec![
        ProviderConfig::new(
            "deepseek",
            "DeepSeek",
            ProviderKind::OpenAi,
            "https://api.deepseek.com",
        )
        .with_models(vec![
            ModelInfo {
                id: "deepseek-flash".to_string(),
                name: "DeepSeek Flash".to_string(),
                context_window: Some(1_000_000),
                supports_tools: true,
                supports_reasoning: true,
            },
            ModelInfo {
                id: "deepseek-v4-pro".to_string(),
                name: "DeepSeek V4 Pro".to_string(),
                context_window: Some(1_000_000),
                supports_tools: true,
                supports_reasoning: true,
            },
        ]),
        ProviderConfig::new(
            "openai",
            "OpenAI",
            ProviderKind::OpenAi,
            "https://api.openai.com/v1",
        ),
        ProviderConfig::new(
            "anthropic",
            "Anthropic",
            ProviderKind::Anthropic,
            "https://api.anthropic.com",
        ),
        ProviderConfig::new(
            "gemini",
            "Google Gemini",
            ProviderKind::OpenAi,
            "https://generativelanguage.googleapis.com/v1beta/openai",
        ),
        ProviderConfig::new(
            "openrouter",
            "OpenRouter",
            ProviderKind::OpenAi,
            "https://openrouter.ai/api/v1",
        ),
        ProviderConfig::new(
            "groq",
            "Groq",
            ProviderKind::OpenAi,
            "https://api.groq.com/openai/v1",
        ),
        ProviderConfig::new(
            "mistral",
            "Mistral",
            ProviderKind::OpenAi,
            "https://api.mistral.ai/v1",
        ),
        ProviderConfig::new("xai", "xAI", ProviderKind::OpenAi, "https://api.x.ai/v1"),
        ProviderConfig::new(
            "together",
            "Together",
            ProviderKind::OpenAi,
            "https://api.together.xyz/v1",
        ),
        ProviderConfig::new(
            "ollama",
            "Ollama (local)",
            ProviderKind::OpenAi,
            "http://localhost:11434/v1",
        ),
        ProviderConfig::new(
            "lmstudio",
            "LM Studio (local)",
            ProviderKind::OpenAi,
            "http://localhost:1234/v1",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_unique_ids_and_urls() {
        let presets = default_providers();
        let mut ids = std::collections::HashSet::new();
        for p in &presets {
            assert!(ids.insert(p.id.clone()), "duplicate provider id {}", p.id);
            assert!(!p.base_url.is_empty(), "{} has no base url", p.id);
        }
        assert!(ids.contains("deepseek"));
        assert!(ids.contains("lmstudio"));
    }

    #[test]
    fn deepseek_preset_lists_accepted_models() {
        let ds = default_providers()
            .into_iter()
            .find(|p| p.id == "deepseek")
            .unwrap();
        let ids: Vec<_> = ds.models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["deepseek-flash", "deepseek-v4-pro"]);
        assert!(ds.models.iter().all(|m| m.supports_reasoning));
    }

    #[test]
    fn reasoning_support_is_declared_per_model() {
        let ds = default_providers()
            .into_iter()
            .find(|p| p.id == "deepseek")
            .unwrap();
        assert!(ds.supports_reasoning_for("deepseek-flash"));
        assert!(!ds.supports_reasoning_for("unknown-model"));
        let openai = default_providers()
            .into_iter()
            .find(|p| p.id == "openai")
            .unwrap();
        assert!(!openai.supports_reasoning_for("gpt-4.1"));
    }

    #[test]
    fn kind_serializes_with_the_wire_names() {
        assert_eq!(
            serde_json::to_string(&ProviderKind::OpenAi).unwrap(),
            "\"openai\""
        );
        assert_eq!(
            serde_json::to_string(&ProviderKind::Anthropic).unwrap(),
            "\"anthropic\""
        );
    }
}
