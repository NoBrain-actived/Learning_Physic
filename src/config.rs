use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub api_key: Option<String>,
    pub base_url: String,
    pub model: String,
    pub timeout_seconds: u64,
    pub port: u16,
    pub static_root: PathBuf,
    pub strict_json_schema: bool,
    pub redact_api_key: bool,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv();
        Self {
            api_key: std::env::var("AI_API_KEY")
                .ok()
                .filter(|value| !value.trim().is_empty()),
            base_url: std::env::var("AI_BASE_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1".to_owned()),
            model: std::env::var("AI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_owned()),
            timeout_seconds: std::env::var("AI_TIMEOUT_SECONDS")
                .ok()
                .and_then(|value| value.parse().ok())
                .filter(|value| (1..=600).contains(value))
                .unwrap_or(180),
            port: std::env::var("PORT")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(3000),
            static_root: std::env::var_os("STATIC_ROOT")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("web/dist")),
            strict_json_schema: std::env::var("AI_STRICT_JSON_SCHEMA")
                .ok()
                .is_some_and(|value| {
                    matches!(
                        value.trim().to_ascii_lowercase().as_str(),
                        "1" | "true" | "yes" | "on"
                    )
                }),
            redact_api_key: std::env::var("AI_REDACT_API_KEY").ok().is_none_or(|value| {
                !matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "0" | "false" | "no" | "off"
                )
            }),
        }
    }
}
