use std::path::PathBuf;

pub(crate) fn uses_completion_tokens(model: &str) -> bool {
    let model = model.to_ascii_lowercase();
    ["gpt-5", "gpt-6", "o1", "o3", "o4"]
        .iter()
        .any(|prefix| model.starts_with(prefix))
}

#[derive(Debug, Clone)]
pub struct AiConfig {
    pub api_key: Option<String>,
    pub base_url: String,
    pub model: String,
    pub timeout_seconds: u64,
    pub strict_json_schema: bool,
    pub redact_api_key: bool,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub cloud: AiConfig,
    pub local: Option<AiConfig>,
    pub port: u16,
    pub static_root: PathBuf,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv();
        let cloud = AiConfig {
            api_key: nonempty_env("AI_API_KEY"),
            base_url: std::env::var("AI_BASE_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1".to_owned()),
            model: std::env::var("AI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_owned()),
            timeout_seconds: bounded_timeout("AI_TIMEOUT_SECONDS", 180),
            strict_json_schema: env_bool("AI_STRICT_JSON_SCHEMA", false),
            redact_api_key: env_bool("AI_REDACT_API_KEY", true),
        };
        let local = nonempty_env("LOCAL_AI_BASE_URL").map(|base_url| {
            let api_key = nonempty_env("LOCAL_AI_API_KEY").unwrap_or_else(|| "local".to_owned());
            AiConfig {
                redact_api_key: env_bool("LOCAL_AI_REDACT_API_KEY", local_redact_default(&api_key)),
                api_key: Some(api_key),
                base_url,
                model: std::env::var("LOCAL_AI_MODEL")
                    .unwrap_or_else(|_| "Qwen3-4B-Q4_K_M".to_owned()),
                timeout_seconds: bounded_timeout("LOCAL_AI_TIMEOUT_SECONDS", 600),
                strict_json_schema: env_bool("LOCAL_AI_STRICT_JSON_SCHEMA", true),
            }
        });
        Self {
            cloud,
            local,
            port: std::env::var("PORT")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(3001),
            static_root: std::env::var_os("STATIC_ROOT")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("web/dist")),
        }
    }
}

fn nonempty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn bounded_timeout(name: &str, fallback: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|value| (1..=600).contains(value))
        .unwrap_or(fallback)
}

fn env_bool(name: &str, fallback: bool) -> bool {
    let value = std::env::var(name).ok();
    parse_bool(value.as_deref(), fallback)
}

fn parse_bool(value: Option<&str>, fallback: bool) -> bool {
    match value.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
        Some("1" | "true" | "yes" | "on") => true,
        Some("0" | "false" | "no" | "off") => false,
        _ => fallback,
    }
}

fn local_redact_default(api_key: &str) -> bool {
    api_key != "local"
}

#[cfg(test)]
mod tests {
    use super::{local_redact_default, parse_bool};

    #[test]
    fn boolean_parser_uses_fallback_for_blank_or_unknown_values() {
        assert!(parse_bool(Some(""), true));
        assert!(parse_bool(Some("sometimes"), true));
        assert!(!parse_bool(Some("sometimes"), false));
        assert!(!parse_bool(Some("off"), true));
        assert!(parse_bool(Some("yes"), false));
    }

    #[test]
    fn only_managed_local_placeholder_disables_redaction_by_default() {
        assert!(!local_redact_default("local"));
        assert!(local_redact_default("private-local-key"));
    }
}
