//! Connection test, model listing, and error classification for providers.
//! Never logs keys or full response bodies.

use forge_protocol::{
    ForgeError, ForgeResult, ModelInfo, ProviderConfig, ProviderError, ProviderErrorKind,
    ProviderKind, ProviderTestResult,
};
use std::time::{Duration, Instant};

pub fn classify(status: u16, body: &str) -> ProviderError {
    let lower = body.to_lowercase();
    let kind = match status {
        401 | 403 => ProviderErrorKind::Auth,
        404 => ProviderErrorKind::ModelNotFound,
        400 if lower.contains("model") => ProviderErrorKind::ModelNotFound,
        429 => ProviderErrorKind::RateLimit,
        500..=599 => ProviderErrorKind::Server,
        _ => ProviderErrorKind::BadRequest,
    };
    ProviderError {
        kind,
        message: format!("HTTP {status}: {}", excerpt(body)),
        hint: hint_for(kind).to_string(),
    }
}

pub fn classify_reqwest(e: &reqwest::Error) -> ProviderError {
    let lower = e.to_string().to_lowercase();
    let kind = if e.is_timeout() {
        ProviderErrorKind::Timeout
    } else if lower.contains("tls") || lower.contains("certificate") {
        ProviderErrorKind::Tls
    } else {
        ProviderErrorKind::Network
    };
    ProviderError {
        kind,
        message: e.to_string(),
        hint: hint_for(kind).to_string(),
    }
}

fn hint_for(kind: ProviderErrorKind) -> &'static str {
    match kind {
        ProviderErrorKind::Auth => "Check the API key for this provider in Settings.",
        ProviderErrorKind::ModelNotFound => {
            "Check the model ID: DeepSeek accepts deepseek-flash and deepseek-v4-pro."
        }
        ProviderErrorKind::RateLimit => "The provider is rate limiting; wait and retry.",
        ProviderErrorKind::Network => "Check the base URL and your network connection.",
        ProviderErrorKind::Tls => "The TLS certificate could not be verified; check the base URL.",
        ProviderErrorKind::Timeout => "The provider did not answer in time; retry shortly.",
        ProviderErrorKind::BadRequest => {
            "The request was rejected; check the provider settings and model."
        }
        ProviderErrorKind::Server => "The provider failed; retry shortly.",
    }
}

fn excerpt(body: &str) -> String {
    body.chars().take(200).collect()
}

/// Recover a classified provider error from a `ForgeError` message produced by
/// a provider request ("HTTP <status>: <body>" or "request failed: ...").
pub fn classify_message(message: &str) -> Option<ProviderError> {
    if let Some(rest) = message.strip_prefix("HTTP ") {
        let (status, body) = rest.split_once(':')?;
        let token = status.split_whitespace().next()?;
        let status: u16 = token.trim().parse().ok()?;
        return Some(classify(status, body.trim_start()));
    }
    if message.starts_with("request failed") || message.starts_with("stream:") {
        let kind = if message.to_lowercase().contains("timed out") {
            ProviderErrorKind::Timeout
        } else {
            ProviderErrorKind::Network
        };
        return Some(ProviderError {
            kind,
            message: message.to_string(),
            hint: hint_for(kind).to_string(),
        });
    }
    None
}

fn base(cfg: &ProviderConfig) -> String {
    cfg.base_url.trim_end_matches('/').to_string()
}

fn models_url(cfg: &ProviderConfig) -> String {
    match cfg.kind {
        ProviderKind::Anthropic => format!("{}/v1/models", base(cfg)),
        ProviderKind::OpenAi => format!("{}/models", base(cfg)),
    }
}

fn chat_url(cfg: &ProviderConfig) -> String {
    match cfg.kind {
        ProviderKind::Anthropic => format!("{}/v1/messages", base(cfg)),
        ProviderKind::OpenAi => format!("{}/chat/completions", base(cfg)),
    }
}

fn authorized(
    cfg: &ProviderConfig,
    key: Option<&str>,
    builder: reqwest::RequestBuilder,
) -> reqwest::RequestBuilder {
    let mut builder = builder;
    for (name, value) in &cfg.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    match cfg.kind {
        ProviderKind::Anthropic => {
            builder = builder
                .header("anthropic-version", "2023-06-01")
                .header("x-api-key", key.unwrap_or(""));
        }
        ProviderKind::OpenAi => {
            if let Some(key) = key.filter(|k| !k.is_empty()) {
                builder = builder.bearer_auth(key);
            }
        }
    }
    builder
}

/// Send a tiny request (`max_tokens` <= 16) to prove key, URL and model work.
pub async fn test_connection(
    cfg: &ProviderConfig,
    key: Option<String>,
    model: &str,
) -> ProviderTestResult {
    let body = match cfg.kind {
        ProviderKind::Anthropic => serde_json::json!({
            "model": model,
            "max_tokens": 16,
            "messages": [{"role": "user", "content": "ping"}],
        }),
        ProviderKind::OpenAi => serde_json::json!({
            "model": model,
            "max_tokens": 16,
            "messages": [{"role": "user", "content": "ping"}],
        }),
    };
    let started = Instant::now();
    let request = super::http_client()
        .post(chat_url(cfg))
        .timeout(Duration::from_secs(20))
        .json(&body);
    let response = authorized(cfg, key.as_deref(), request).send().await;
    let latency_ms = started.elapsed().as_millis() as u64;
    match response {
        Ok(resp) => {
            let status = resp.status();
            if status.is_success() {
                ProviderTestResult {
                    ok: true,
                    latency_ms,
                    error: None,
                }
            } else {
                let text = resp.text().await.unwrap_or_default();
                ProviderTestResult {
                    ok: false,
                    latency_ms,
                    error: Some(classify(status.as_u16(), &text)),
                }
            }
        }
        Err(e) => ProviderTestResult {
            ok: false,
            latency_ms,
            error: Some(classify_reqwest(&e)),
        },
    }
}

/// `GET {baseUrl}/models` (Anthropic: `GET /v1/models`).
pub async fn fetch_models(
    cfg: &ProviderConfig,
    key: Option<String>,
) -> ForgeResult<Vec<ModelInfo>> {
    let request = super::http_client()
        .get(models_url(cfg))
        .timeout(Duration::from_secs(20));
    let resp = authorized(cfg, key.as_deref(), request)
        .send()
        .await
        .map_err(|e| ForgeError::provider(classify_reqwest(&e).message))?;
    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        let err = classify(status.as_u16(), &text);
        return Err(ForgeError::provider(format!(
            "{} — {}",
            err.message, err.hint
        )));
    }
    let value: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| ForgeError::provider(format!("model list: {e}")))?;
    let entries = value
        .get("data")
        .and_then(|d| d.as_array())
        .ok_or_else(|| ForgeError::provider("model list: no data array"))?;
    let mut out = Vec::new();
    for entry in entries {
        let Some(id) = entry.get("id").and_then(|i| i.as_str()) else {
            continue;
        };
        let name = entry
            .get("display_name")
            .or_else(|| entry.get("name"))
            .and_then(|n| n.as_str())
            .unwrap_or(id);
        out.push(ModelInfo {
            id: id.to_string(),
            name: name.to_string(),
            context_window: entry
                .get("context_length")
                .or_else(|| entry.get("context_window"))
                .and_then(|c| c.as_u64()),
            supports_tools: true,
            supports_reasoning: false,
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_map_to_error_kinds() {
        assert_eq!(classify(401, "{}").kind, ProviderErrorKind::Auth);
        assert_eq!(classify(403, "{}").kind, ProviderErrorKind::Auth);
        assert_eq!(classify(404, "{}").kind, ProviderErrorKind::ModelNotFound);
        assert_eq!(
            classify(400, r#"{"error":{"message":"unknown model: foo"}}"#).kind,
            ProviderErrorKind::ModelNotFound
        );
        assert_eq!(
            classify(400, r#"{"error":"bad tools"}"#).kind,
            ProviderErrorKind::BadRequest
        );
        assert_eq!(classify(429, "{}").kind, ProviderErrorKind::RateLimit);
        assert_eq!(classify(503, "{}").kind, ProviderErrorKind::Server);
    }

    #[test]
    fn every_error_has_a_hint() {
        for status in [400, 401, 404, 429, 500] {
            assert!(!classify(status, "{}").hint.is_empty());
        }
    }

    #[test]
    fn provider_messages_are_classified() {
        let e = classify_message("HTTP 401: invalid api key").expect("classified");
        assert_eq!(e.kind, ProviderErrorKind::Auth);
        assert!(e.hint.contains("API key"));
        let e = classify_message("HTTP 404: model not found").expect("classified");
        assert_eq!(e.kind, ProviderErrorKind::ModelNotFound);
        assert!(classify_message("context gate: not loaded").is_none());
        assert_eq!(
            classify_message("request failed: dns error").unwrap().kind,
            ProviderErrorKind::Network
        );
    }

    #[test]
    fn bodies_are_truncated() {
        let body = "x".repeat(1000);
        assert!(classify(500, &body).message.len() < 250);
    }

    #[test]
    fn model_list_urls_differ_per_kind() {
        let mut cfg = ProviderConfig {
            id: "a".into(),
            name: "A".into(),
            kind: ProviderKind::OpenAi,
            base_url: "https://api.example.com/v1".into(),
            headers: Default::default(),
            models: vec![],
            api_key_set: false,
        };
        assert_eq!(models_url(&cfg), "https://api.example.com/v1/models");
        cfg.kind = ProviderKind::Anthropic;
        cfg.base_url = "https://api.anthropic.com".into();
        assert_eq!(models_url(&cfg), "https://api.anthropic.com/v1/models");
    }
}
