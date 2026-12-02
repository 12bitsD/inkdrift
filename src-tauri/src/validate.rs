use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

// Backend-side input validation, ported from the Electron zod schemas. Every
// command re-validates; nothing is trusted from the frontend.

#[derive(Debug, thiserror::Error)]
pub enum ValidateError {
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, ValidateError>;

fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(ValidateError::Invalid(message.into()))
}

pub const RESERVED_REQUEST_KEYS: &[&str] = &[
    "model",
    "messages",
    "input",
    "instructions",
    "system",
    "stream",
    "tools",
    "max_tokens",
    "max_output_tokens",
    "__proto__",
    "constructor",
    "prototype",
];

pub fn prompt(value: &str) -> Result<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > 100_000 {
        return invalid("Prompt must be 1-100000 characters");
    }
    Ok(trimmed.to_owned())
}

pub fn model_id(value: &str) -> Result<()> {
    if value.is_empty() || value.len() > 160 {
        return invalid("Model id must be 1-160 characters");
    }
    Ok(())
}

pub fn base_url(value: &str) -> Result<String> {
    if value.is_empty() || value.len() > 2_048 {
        return invalid("Base URL must be 1-2048 characters");
    }
    let parsed = url::Url::parse(value).map_err(|_| {
        ValidateError::Invalid("Base URL must be a valid URL".into())
    })?;
    if let Some(violation) = base_url_violation(&parsed) {
        return invalid(violation);
    }
    Ok(value.trim_end_matches('/').to_owned())
}

fn base_url_violation(parsed: &url::Url) -> Option<&'static str> {
    let scheme_ok = parsed.scheme() == "http" || parsed.scheme() == "https";
    if !scheme_ok {
        return Some("Base URL must use HTTP or HTTPS");
    }
    let host = parsed.host_str().unwrap_or("");
    if parsed.scheme() == "http" && !is_loopback_host(host) {
        return Some("Remote providers must use HTTPS");
    }
    let has_auth = !parsed.username().is_empty() || parsed.password().is_some();
    let has_query = parsed.query().is_some() || parsed.fragment().is_some();
    if has_auth || has_query {
        return Some("Base URL cannot contain credentials, query, or fragment");
    }
    if host.is_empty() {
        return Some("Base URL must include a host");
    }
    None
}

fn is_loopback_host(hostname: &str) -> bool {
    let normalized = hostname
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
        .unwrap_or(hostname);
    if normalized == "localhost" || normalized == "::1" {
        return true;
    }
    let octets: Vec<&str> = normalized.split('.').collect();
    octets.len() == 4 && octets[0] == "127"
}

pub fn extra_body(value: &Value) -> Result<()> {
    let entries = match value.as_object() {
        Some(entries) => entries,
        None => return invalid("Extra parameters must be an object"),
    };
    for key in entries.keys() {
        if key.trim().is_empty() {
            return invalid("Extra parameter keys cannot be blank");
        }
        if RESERVED_REQUEST_KEYS.contains(&key.as_str()) {
            return invalid("Extra parameters contain managed keys");
        }
    }
    let serialized = serde_json::to_string(value).map_err(|_| {
        ValidateError::Invalid(
            "Extra parameters must be JSON-serializable".into(),
        )
    })?;
    if serialized.len() > 32_768 {
        return invalid("Extra parameters must be 32 KB or smaller");
    }
    Ok(())
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInput {
    pub id: Uuid,
    pub name: String,
    pub provider_type: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub api_route: Option<String>,
    pub model_id: String,
    pub timeout_ms: u64,
    pub max_output_tokens: u32,
    #[serde(default)]
    pub temperature: Option<f64>,
    #[serde(default)]
    pub top_p: Option<f64>,
    #[serde(default)]
    pub top_k: Option<u32>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub anthropic_thinking: Option<String>,
    #[serde(default)]
    pub thinking_budget_tokens: Option<u32>,
    #[serde(default)]
    pub extra_body: Option<Value>,
    // The UI submits the key field verbatim, so edits send "". Blank means
    // "no new key"; trim real keys once at the IPC boundary.
    #[serde(default, deserialize_with = "deserialize_api_key")]
    pub api_key: Option<String>,
    #[serde(default)]
    pub fork_from_id: Option<Uuid>,
}

fn deserialize_api_key<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<String>::deserialize(deserializer)?;
    Ok(value.and_then(|key| {
        let trimmed = key.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    }))
}

pub fn profile(input: &ProfileInput) -> Result<()> {
    profile_identity(input)?;
    profile_limits(input)?;
    profile_sampling(input)?;
    profile_reasoning(input)?;
    if let Some(body) = &input.extra_body {
        extra_body(body)?;
    }
    if input.api_key.as_ref().is_some_and(|key| key.len() > 4_096) {
        return invalid("API key must be at most 4096 characters");
    }
    Ok(())
}

fn profile_identity(input: &ProfileInput) -> Result<()> {
    if input.name.trim().is_empty() || input.name.len() > 80 {
        return invalid("Profile name must be 1-80 characters");
    }
    if input.provider_type != "openai" && input.provider_type != "anthropic" {
        return invalid("Provider must be openai or anthropic");
    }
    model_id(&input.model_id)?;
    base_url(&input.base_url)?;
    if let Some(route) = &input.api_route {
        let valid = ["auto", "chat_completions", "responses"];
        if !valid.contains(&route.as_str()) {
            return invalid("Invalid OpenAI route");
        }
    }
    Ok(())
}

fn profile_limits(input: &ProfileInput) -> Result<()> {
    if !(1_000..=900_000).contains(&input.timeout_ms) {
        return invalid("Timeout must be 1000-900000 ms");
    }
    if !(256..=1_000_000).contains(&input.max_output_tokens) {
        return invalid("Max output tokens must be 256-1000000");
    }
    Ok(())
}

fn profile_sampling(input: &ProfileInput) -> Result<()> {
    let temperature_max = if input.provider_type == "anthropic" {
        1.0
    } else {
        2.0
    };
    if let Some(value) = input.temperature {
        if !(0.0..=temperature_max).contains(&value) {
            return invalid("Temperature is outside the supported range");
        }
    }
    if let Some(value) = input.top_p {
        if !(0.0..=1.0).contains(&value) {
            return invalid("Top P must be between 0 and 1");
        }
    }
    if input.top_k == Some(0) {
        return invalid("Top K must be at least 1");
    }
    Ok(())
}

fn profile_reasoning(input: &ProfileInput) -> Result<()> {
    if let Some(effort) = &input.reasoning_effort {
        let valid = ["none", "minimal", "low", "medium", "high", "xhigh"];
        if !valid.contains(&effort.as_str()) {
            return invalid("Invalid reasoning effort");
        }
    }
    if let Some(thinking) = &input.anthropic_thinking {
        let valid = ["default", "enabled", "disabled"];
        if !valid.contains(&thinking.as_str()) {
            return invalid("Invalid Anthropic thinking mode");
        }
    }
    if let Some(budget) = input.thinking_budget_tokens {
        if !(1_024..=1_000_000).contains(&budget) {
            return invalid("Thinking budget must be 1024-1000000 tokens");
        }
    }
    if input.provider_type == "anthropic"
        && input.anthropic_thinking.as_deref() == Some("enabled")
    {
        match input.thinking_budget_tokens {
            None => {
                return invalid(
                    "Thinking budget is required when thinking is enabled",
                );
            }
            Some(budget) if budget >= input.max_output_tokens => {
                return invalid(
                    "Thinking budget must be less than max output tokens",
                );
            }
            _ => {}
        }
    }
    Ok(())
}

pub const DEFAULT_EPISODE_ROUNDS: u32 = 50;

pub fn episode(prompt_value: &str, max_rounds: u32) -> Result<String> {
    prompt(prompt_value)?;
    if !(1..=50).contains(&max_rounds) {
        return invalid("Episode rounds must be 1-50");
    }
    Ok(prompt_value.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn valid_input() -> ProfileInput {
        ProfileInput {
            id: Uuid::new_v4(),
            name: "OpenAI".to_owned(),
            provider_type: "openai".to_owned(),
            base_url: "https://api.openai.com/v1".to_owned(),
            api_route: Some("auto".to_owned()),
            model_id: "gpt-5.5".to_owned(),
            timeout_ms: 60_000,
            max_output_tokens: 8_192,
            temperature: Some(1.0),
            top_p: None,
            top_k: None,
            reasoning_effort: None,
            anthropic_thinking: None,
            thinking_budget_tokens: None,
            extra_body: None,
            api_key: None,
            fork_from_id: None,
        }
    }

    #[test]
    fn blank_api_key_deserializes_to_none() {
        let mut value = json!({
            "id": Uuid::new_v4(),
            "name": "P",
            "providerType": "openai",
            "baseUrl": "https://api.openai.com/v1",
            "modelId": "m",
            "timeoutMs": 60000,
            "maxOutputTokens": 8192,
            "apiKey": "   ",
        });
        let input: ProfileInput =
            serde_json::from_value(value.clone()).unwrap();
        assert_eq!(input.api_key, None);
        value["apiKey"] = json!("  sk-x  ");
        let input: ProfileInput = serde_json::from_value(value).unwrap();
        assert_eq!(input.api_key.as_deref(), Some("sk-x"));
    }

    #[test]
    fn base_url_rules() {
        assert!(base_url("https://api.openai.com/v1").is_ok());
        assert!(base_url("http://localhost:11434/v1").is_ok());
        assert!(base_url("http://127.0.0.1:8080").is_ok());
        assert!(base_url("http://192.168.1.10:8080").is_err());
        assert!(base_url("https://user:pw@api.openai.com").is_err());
        assert!(base_url("https://api.openai.com/v1?q=1").is_err());
        assert!(base_url("ftp://api.openai.com").is_err());
    }

    #[test]
    fn profile_rules() {
        assert!(profile(&valid_input()).is_ok());
        let mut input = valid_input();
        input.temperature = Some(1.5);
        input.provider_type = "anthropic".to_owned();
        assert!(profile(&input).is_err());
        let mut input = valid_input();
        input.model_id = "m".repeat(161);
        assert!(profile(&input).is_err());
        let mut input = valid_input();
        input.timeout_ms = 500;
        assert!(profile(&input).is_err());
        let mut input = valid_input();
        input.extra_body = Some(json!({"model": "gpt-4"}));
        assert!(profile(&input).is_err());
        let mut input = valid_input();
        input.extra_body = Some(json!({"reasoning_effort": "low"}));
        assert!(profile(&input).is_ok());
    }

    #[test]
    fn thinking_budget_rules() {
        let mut input = valid_input();
        input.provider_type = "anthropic".to_owned();
        input.anthropic_thinking = Some("enabled".to_owned());
        assert!(profile(&input).is_err());
        input.thinking_budget_tokens = Some(16_384);
        input.max_output_tokens = 8_192;
        assert!(profile(&input).is_err());
        input.max_output_tokens = 32_768;
        assert!(profile(&input).is_ok());
    }

    #[test]
    fn prompt_rules() {
        assert!(prompt("  hi  ").is_ok());
        assert_eq!(prompt("  hi  ").unwrap(), "hi");
        assert!(prompt("   ").is_err());
        assert!(prompt(&"x".repeat(100_001)).is_err());
    }
}
