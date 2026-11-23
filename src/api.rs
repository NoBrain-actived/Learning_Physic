use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use reqwest::Client;
use serde::Deserialize;
use serde_json::{Value, json};
use tower_http::services::{ServeDir, ServeFile};

use crate::{
    config::AppConfig,
    scene::{ValidatedResponse, validate_response},
};

const SCENE_INSTRUCTIONS: &str = r#"Turn the Vietnamese physics problem into a concise analysis and a deterministic 3D scene. Return only JSON. Never invent missing physical quantities. Use SI units, y up, and shapes sphere, box, cylinder, line, polyline, or text. Motions are static, ballistic, harmonic, or keyframes. If the problem is insufficient, provide a static labelled diagram; if it is not physics, set scene to null."#;

#[derive(Debug, Clone)]
pub struct ProviderResponse {
    pub model: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub enum ProviderError {
    Timeout,
    Request(String),
}

#[async_trait]
pub trait AiProvider: Send + Sync {
    async fn analyze(
        &self,
        config: &AppConfig,
        problem: &str,
    ) -> Result<ProviderResponse, ProviderError>;
}

#[derive(Clone)]
struct HttpAiProvider {
    client: Client,
}

#[async_trait]
impl AiProvider for HttpAiProvider {
    async fn analyze(
        &self,
        config: &AppConfig,
        problem: &str,
    ) -> Result<ProviderResponse, ProviderError> {
        let key = config
            .api_key
            .as_deref()
            .ok_or_else(|| ProviderError::Request("missing API key".to_owned()))?;
        let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
        let response = self
            .client
            .post(url)
            .bearer_auth(key)
            .timeout(Duration::from_secs(config.timeout_seconds))
            .json(&json!({
                "model": config.model,
                "response_format": {"type": "json_object"},
                "temperature": 0.2,
                "messages": [
                    {"role": "system", "content": SCENE_INSTRUCTIONS},
                    {"role": "user", "content": problem}
                ]
            }))
            .send()
            .await
            .map_err(|error| {
                if error.is_timeout() {
                    ProviderError::Timeout
                } else {
                    ProviderError::Request("connection failure".to_owned())
                }
            })?;
        if !response.status().is_success() {
            return Err(ProviderError::Request(format!(
                "provider HTTP {}",
                response.status().as_u16()
            )));
        }
        let payload: Value = response
            .json()
            .await
            .map_err(|_| ProviderError::Request("invalid provider JSON".to_owned()))?;
        let content = payload
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .ok_or_else(|| ProviderError::Request("missing provider content".to_owned()))?;
        let model = payload
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(&config.model);
        Ok(ProviderResponse {
            model: model.to_owned(),
            content: content.to_owned(),
        })
    }
}

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    provider: Arc<dyn AiProvider>,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config,
            provider: Arc::new(HttpAiProvider {
                client: Client::new(),
            }),
        }
    }

    pub fn with_provider(mut self, provider: Arc<dyn AiProvider>) -> Self {
        self.provider = provider;
        self
    }
}

pub fn app_router(state: AppState) -> Router {
    Router::new()
        .route("/api/status", get(status))
        .route("/api/demo", get(demo))
        .route("/api/analyze", post(analyze))
        .route("/favicon.ico", get(|| async { StatusCode::NO_CONTENT }))
        .route_service("/", ServeFile::new("web/dist/index.html"))
        .nest_service("/assets", ServeDir::new("web/dist/assets"))
        .with_state(state)
}

async fn status(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "ai": state.config.api_key.is_some(),
        "model": state.config.model,
        "timeoutSeconds": state.config.timeout_seconds,
    }))
}

async fn demo() -> Response {
    let mut value = serde_json::to_value(demo_response()).expect("demo response serializes");
    value
        .as_object_mut()
        .unwrap()
        .insert("source".to_owned(), json!("demo"));
    Json(value).into_response()
}

#[derive(Deserialize)]
struct AnalyzeRequest {
    problem: String,
}

async fn analyze(State(state): State<AppState>, Json(request): Json<AnalyzeRequest>) -> Response {
    let problem = request.problem.trim();
    if !(15..=6000).contains(&problem.chars().count()) {
        return error(
            StatusCode::BAD_REQUEST,
            "Đề bài phải có từ 15 đến 6.000 ký tự.",
        );
    }
    if state.config.api_key.is_none() {
        return error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Chưa cấu hình API AI. Bạn vẫn có thể mở cảnh mẫu.",
        );
    }
    let provider_response = match state.provider.analyze(&state.config, problem).await {
        Ok(response) => response,
        Err(ProviderError::Timeout) => {
            return error(
                StatusCode::GATEWAY_TIMEOUT,
                "API AI chưa phản hồi trong thời gian cho phép.",
            );
        }
        Err(ProviderError::Request(_)) => {
            return error(
                StatusCode::BAD_GATEWAY,
                "Không thể nhận cảnh hợp lệ từ nhà cung cấp AI.",
            );
        }
    };
    let cleaned = provider_response
        .content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    let raw: Value = match serde_json::from_str(cleaned) {
        Ok(value) => value,
        Err(_) => {
            return error(
                StatusCode::BAD_GATEWAY,
                "AI trả JSON sai định dạng; không có cảnh thay thế.",
            );
        }
    };
    let validated = match validate_response(raw) {
        Ok(value) => value,
        Err(_) => {
            return error(
                StatusCode::BAD_GATEWAY,
                "AI trả cảnh không hợp lệ; không có cảnh thay thế.",
            );
        }
    };
    let mut value = serde_json::to_value(validated).expect("validated response serializes");
    let object = value.as_object_mut().unwrap();
    object.insert("source".to_owned(), json!("ai"));
    object.insert("problem".to_owned(), json!(problem));
    object.insert("providerModel".to_owned(), json!(provider_response.model));
    Json(value).into_response()
}

fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({"error": message, "source": null}))).into_response()
}

fn demo_response() -> ValidatedResponse {
    validate_response(json!({
        "title": "Hai vật rơi trong chân không",
        "summary": "Hai vật có khối lượng khác nhau nhưng cùng gia tốc nên chạm đất đồng thời sau 2 giây.",
        "analysis": {
            "givens": ["h = 20 m", "g = 10 m/s²", "v₀ = 0"],
            "questions": ["Hai vật chạm đất khi nào?"],
            "principles": ["h = gt²/2"],
            "calculations": ["t = √(2h/g) = 2 s"],
            "answers": ["Cả hai chạm đất tại t = 2 s."],
            "visualPlan": ["Hai hình cầu bằng kích thước rơi song song."]
        },
        "assumptions": ["Chân không, bỏ qua lực cản không khí."],
        "warnings": [],
        "prompt": "Two equal-size educational spheres falling side by side in vacuum from 20 metres.",
        "scene": {
            "duration": 4.0,
            "bounds": {"xMin": -5.0, "xMax": 5.0, "yMin": -1.0, "yMax": 22.0, "zMin": -3.0, "zMax": 3.0},
            "groundY": 0.0,
            "caption": "Chân không · h = 20 m · g = 10 m/s²",
            "entities": [
                {"id": "iron", "label": "Sắt · 5 kg", "shape": "sphere", "color": "#FF826E", "size": 0.55, "position": {"x": -1.6, "y": 20.0, "z": 0.0}, "motion": {"kind": "ballistic", "velocity": {"x": 0.0, "y": 0.0, "z": 0.0}, "acceleration": {"x": 0.0, "y": -10.0, "z": 0.0}, "stopAtGround": true}, "trail": true},
                {"id": "plastic", "label": "Nhựa · 0,5 kg", "shape": "sphere", "color": "#52D6D3", "size": 0.55, "position": {"x": 1.6, "y": 20.0, "z": 0.0}, "motion": {"kind": "ballistic", "velocity": {"x": 0.0, "y": 0.0, "z": 0.0}, "acceleration": {"x": 0.0, "y": -10.0, "z": 0.0}, "stopAtGround": true}, "trail": true}
            ]
        }
    })).expect("built-in demo is valid")
}
