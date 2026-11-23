use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use physics_studio_rust::{
    api::{AiProvider, AppState, ProviderError, ProviderResponse, app_router},
    config::AppConfig,
};
use serde_json::{Value, json};
use tower::ServiceExt;

#[derive(Clone)]
struct StubProvider {
    result: Result<ProviderResponse, ProviderError>,
}

#[async_trait]
impl AiProvider for StubProvider {
    async fn analyze(
        &self,
        _config: &AppConfig,
        _problem: &str,
    ) -> Result<ProviderResponse, ProviderError> {
        self.result.clone()
    }
}

fn config(key: Option<&str>) -> AppConfig {
    AppConfig {
        api_key: key.map(str::to_owned),
        base_url: "https://example.invalid/v1".to_owned(),
        model: "test-model".to_owned(),
        timeout_seconds: 30,
        port: 3000,
    }
}

fn provider_content() -> String {
    json!({
        "title": "Con lắc đơn", "summary": "Minh họa dao động điều hòa góc nhỏ.",
        "analysis": {"givens": [], "questions": [], "principles": [], "calculations": [], "answers": [], "visualPlan": []},
        "assumptions": [], "warnings": [], "prompt": "A minimal pendulum scene.",
        "scene": {"duration": 4.0, "bounds": {"xMin": -3.0, "xMax": 3.0, "yMin": -3.0, "yMax": 3.0}, "groundY": null, "caption": "Con lắc", "entities": [{
            "id": "bob", "label": "Vật nặng", "shape": "sphere", "color": "#52D6D3", "size": 0.4,
            "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "motion": {"kind": "harmonic", "amplitude": {"x": 1.0, "y": 0.0, "z": 0.0}, "omega": 2.0, "phase": 0.0}
        }]}
    }).to_string()
}

async fn send(
    state: AppState,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let provider = Arc::new(StubProvider {
        result: Ok(ProviderResponse {
            model: "provider-model".to_owned(),
            content: provider_content(),
        }),
    });
    let app = app_router(state.with_provider(provider));
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json");
    let request = request
        .body(Body::from(
            body.map(|value| value.to_string()).unwrap_or_default(),
        ))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn status_and_demo_work_without_ai_configuration() {
    let state = AppState::new(config(None));
    let (status, value) = send(state.clone(), "GET", "/api/status", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        value,
        json!({"ai": false, "model": "test-model", "timeoutSeconds": 30})
    );

    let (status, value) = send(state, "GET", "/api/demo", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["source"], "demo");
    assert!(value["scene"]["entities"].as_array().unwrap().len() >= 2);
}

#[tokio::test]
async fn analyze_rejects_short_input_before_provider() {
    let state = AppState::new(config(Some("secret")));
    let (status, value) = send(
        state,
        "POST",
        "/api/analyze",
        Some(json!({"problem": "ngắn"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(value["error"].as_str().unwrap().contains("15"));
}

#[tokio::test]
async fn analyze_requires_server_side_ai_configuration() {
    let state = AppState::new(config(None));
    let (status, value) = send(
        state,
        "POST",
        "/api/analyze",
        Some(json!({"problem": "Mô phỏng một vật rơi tự do."})),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(value["source"], Value::Null);
}

#[tokio::test]
async fn valid_provider_json_is_validated_and_returned() {
    let state = AppState::new(config(Some("secret")));
    let (status, value) = send(
        state,
        "POST",
        "/api/analyze",
        Some(json!({"problem": "Mô phỏng chuyển động của một con lắc đơn."})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["source"], "ai");
    assert_eq!(value["providerModel"], "provider-model");
    assert_eq!(value["scene"]["entities"][0]["id"], "bob");
}

#[tokio::test]
async fn invalid_provider_json_returns_no_scene() {
    let provider = Arc::new(StubProvider {
        result: Ok(ProviderResponse {
            model: "bad-model".to_owned(),
            content: "{\"title\":\"x\"}".to_owned(),
        }),
    });
    let app = app_router(AppState::new(config(Some("secret"))).with_provider(provider));
    let request = Request::builder()
        .method("POST")
        .uri("/api/analyze")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"problem": "Mô phỏng một vật chuyển động thẳng đều."}).to_string(),
        ))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(value.get("scene").is_none());
}

#[tokio::test]
async fn provider_errors_never_expose_api_key() {
    let provider = Arc::new(StubProvider {
        result: Err(ProviderError::Request(
            "upstream rejected secret-key".to_owned(),
        )),
    });
    let app = app_router(AppState::new(config(Some("secret-key"))).with_provider(provider));
    let request = Request::builder()
        .method("POST")
        .uri("/api/analyze")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"problem": "Mô phỏng một vật chuyển động với gia tốc không đổi."}).to_string(),
        ))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("secret-key"));
}
