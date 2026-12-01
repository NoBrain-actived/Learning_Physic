use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    Json,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use physics_studio_rust::{
    api::{AiProvider, AppState, HttpAiProvider, ProviderError, ProviderResponse, app_router},
    config::{AiConfig, AppConfig},
};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Mutex;
use tower::ServiceExt;

#[derive(Clone)]
struct StubProvider {
    result: Result<ProviderResponse, ProviderError>,
}

#[derive(Clone)]
struct RecordingProvider {
    calls: Arc<Mutex<Vec<String>>>,
    result: Result<ProviderResponse, ProviderError>,
}

#[async_trait]
impl AiProvider for RecordingProvider {
    async fn analyze(
        &self,
        config: &AiConfig,
        _problem: &str,
    ) -> Result<ProviderResponse, ProviderError> {
        self.calls.lock().unwrap().push(config.model.clone());
        self.result.clone()
    }
}

#[async_trait]
impl AiProvider for StubProvider {
    async fn analyze(
        &self,
        _config: &AiConfig,
        _problem: &str,
    ) -> Result<ProviderResponse, ProviderError> {
        self.result.clone()
    }
}

fn ai_config(key: Option<&str>, model: &str) -> AiConfig {
    AiConfig {
        api_key: key.map(str::to_owned),
        base_url: "https://example.invalid/v1".to_owned(),
        model: model.to_owned(),
        timeout_seconds: 30,
        strict_json_schema: false,
        redact_api_key: true,
    }
}

fn config(cloud_key: Option<&str>, with_local: bool) -> AppConfig {
    AppConfig {
        cloud: ai_config(cloud_key, "cloud-model"),
        local: with_local.then(|| {
            let mut local = ai_config(Some("local"), "local-model");
            local.redact_api_key = false;
            local.strict_json_schema = true;
            local
        }),
        port: 3000,
        static_root: PathBuf::from("web/dist"),
    }
}

async fn send_with_provider(provider: Arc<dyn AiProvider>, key: &str) -> (StatusCode, String) {
    send_with_state_and_provider(AppState::new(config(Some(key), false)), provider, "api").await
}

async fn send_with_state_and_provider(
    state: AppState,
    provider: Arc<dyn AiProvider>,
    selected: &str,
) -> (StatusCode, String) {
    let app = app_router(state.with_provider(provider));
    let request = Request::builder()
        .method("POST")
        .uri("/api/analyze")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"problem": "Mô phỏng chuyển động của một vật trong không gian.", "provider": selected}).to_string(),
        ))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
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
    let state = AppState::new(config(None, false));
    let (status, value) = send(state.clone(), "GET", "/api/status", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        value,
        json!({
            "providers": {
                "api": {"available": false, "model": "cloud-model"},
                "local": {"available": false, "model": Value::Null}
            },
            "defaultProvider": Value::Null
        })
    );

    let (status, value) = send(state, "GET", "/api/demo", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["source"], "demo");
    assert!(value["scene"]["entities"].as_array().unwrap().len() >= 2);
    assert_eq!(value["scene"]["bounds"]["zMin"], -1.0);
    assert_eq!(value["scene"]["bounds"]["zMax"], 1.0);
}

#[tokio::test]
async fn status_reports_both_providers_without_credentials() {
    let state = AppState::new(config(Some("cloud-secret"), true));
    let (status, value) = send(state, "GET", "/api/status", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        value["providers"]["api"],
        json!({"available": true, "model": "cloud-model"})
    );
    assert_eq!(
        value["providers"]["local"],
        json!({"available": true, "model": "local-model"})
    );
    assert_eq!(value["defaultProvider"], "api");
    let serialized = value.to_string();
    assert!(!serialized.contains("cloud-secret"));
    assert!(!serialized.contains("https://example.invalid"));
}

#[tokio::test]
async fn status_defaults_to_local_when_cloud_is_unavailable() {
    let state = AppState::new(config(None, true));
    let (status, value) = send(state, "GET", "/api/status", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["defaultProvider"], "local");
}

#[tokio::test]
async fn analyze_routes_explicit_provider_to_its_configuration() {
    for (selected, expected_model) in [("api", "cloud-model"), ("local", "local-model")] {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let provider = Arc::new(RecordingProvider {
            calls: calls.clone(),
            result: Ok(ProviderResponse {
                model: expected_model.to_owned(),
                content: provider_content(),
            }),
        });
        let (status, body) = send_with_state_and_provider(
            AppState::new(config(Some("secret"), true)),
            provider,
            selected,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(calls.lock().unwrap().as_slice(), [expected_model]);
    }
}

#[tokio::test]
async fn analyze_rejects_unavailable_or_unknown_provider_without_calling_ai() {
    for selected in ["local", "other"] {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let provider = Arc::new(RecordingProvider {
            calls: calls.clone(),
            result: Ok(ProviderResponse {
                model: "unused".to_owned(),
                content: provider_content(),
            }),
        });
        let (status, _) = send_with_state_and_provider(
            AppState::new(config(Some("secret"), false)),
            provider,
            selected,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(calls.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn provider_failure_does_not_fall_back() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let provider = Arc::new(RecordingProvider {
        calls: calls.clone(),
        result: Err(ProviderError::Request("local failed".to_owned())),
    });
    let (status, _) = send_with_state_and_provider(
        AppState::new(config(Some("secret"), true)),
        provider,
        "local",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(calls.lock().unwrap().as_slice(), ["local-model"]);
}

#[tokio::test]
async fn analyze_rejects_short_input_before_provider() {
    let state = AppState::new(config(Some("secret"), true));
    let (status, value) = send(
        state,
        "POST",
        "/api/analyze",
        Some(json!({"problem": "ngắn", "provider": "api"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(value["error"].as_str().unwrap().contains("15"));
}

#[tokio::test]
async fn analyze_requires_server_side_ai_configuration() {
    let state = AppState::new(config(None, false));
    let (status, value) = send(
        state,
        "POST",
        "/api/analyze",
        Some(json!({"problem": "Mô phỏng một vật rơi tự do.", "provider": "api"})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(value["source"], Value::Null);
}

#[tokio::test]
async fn valid_provider_json_is_validated_and_returned() {
    let state = AppState::new(config(Some("secret"), true));
    let (status, value) = send(
        state,
        "POST",
        "/api/analyze",
        Some(json!({"problem": "Mô phỏng chuyển động của một con lắc đơn.", "provider": "api"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["source"], "ai");
    assert_eq!(value["providerModel"], "provider-model");
    assert_eq!(value["scene"]["entities"][0]["id"], "bob");
}

#[tokio::test]
async fn generic_provider_scene_with_nonzero_z_is_rejected_instead_of_flattened() {
    let mut content: Value = serde_json::from_str(&provider_content()).unwrap();
    content["scene"]["bounds"]["zMin"] = json!(-8);
    content["scene"]["bounds"]["zMax"] = json!(12);
    content["scene"]["entities"][0]["position"]["z"] = json!(7);
    content["scene"]["entities"][0]["motion"]["amplitude"]["z"] = json!(3);
    content["scene"]["entities"].as_array_mut().unwrap().extend([
        json!({
            "id": "vector", "label": "v", "shape": "line", "color": "#FF826E", "size": 0.1,
            "position": {"x": 0, "y": 0, "z": 5}, "points": [{"x": 0, "y": 0, "z": 4}, {"x": 2, "y": 1, "z": 6}],
            "motion": {"kind": "ballistic", "velocity": {"x": 0.1, "y": 0.2, "z": 9}, "acceleration": {"x": 0, "y": -0.1, "z": -4}, "stopAtGround": false}, "trail": false
        }),
        json!({
            "id": "key", "label": "A", "shape": "sphere", "color": "#52D6D3", "size": 0.2,
            "position": {"x": 0, "y": 0, "z": -7}, "motion": {"kind": "keyframes", "frames": [
                {"t": 0, "x": 0, "y": 0, "z": 2}, {"t": 1, "x": 1, "y": 1, "z": 8}, {"t": 4, "x": 1, "y": 1, "z": 8}
            ]}, "trail": false
        }),
    ]);
    let provider = Arc::new(StubProvider {
        result: Ok(ProviderResponse {
            model: "generic-model".to_owned(),
            content: content.to_string(),
        }),
    });
    let (status, body) = send_with_state_and_provider(
        AppState::new(config(Some("secret"), false)),
        provider,
        "api",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
    assert!(body.contains("2D"), "{body}");
}

#[tokio::test]
async fn api_rejects_oversized_json_bodies_before_deserializing_projects() {
    let app = app_router(AppState::new(config(None, false)));
    let request = Request::builder()
        .method("POST")
        .uri("/api/projects")
        .header("content-type", "application/json")
        .body(Body::from(format!(
            "{{\"response\":{{}},\"padding\":\"{}\"}}",
            "x".repeat(300_001)
        )))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn importing_a_nonplanar_scene_is_rejected_without_rewriting_coordinates() {
    let mut imported: Value = serde_json::from_str(&provider_content()).unwrap();
    imported["scene"]["entities"][0]["position"]["z"] = json!(1.0);
    let (status, result) = send(
        AppState::new(config(None, false)),
        "POST",
        "/api/projects",
        Some(json!({
            "response": imported,
            "problem": "Mô phỏng một vật trong không gian ba chiều."
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(result["error"].as_str().unwrap().contains("2D"));
}

#[tokio::test]
async fn invalid_provider_json_returns_no_scene() {
    let provider = Arc::new(StubProvider {
        result: Ok(ProviderResponse {
            model: "bad-model".to_owned(),
            content: "{\"title\":\"x\"}".to_owned(),
        }),
    });
    let app = app_router(AppState::new(config(Some("secret"), false)).with_provider(provider));
    let request = Request::builder()
        .method("POST")
        .uri("/api/analyze")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"problem": "Mô phỏng một vật chuyển động thẳng đều.", "provider": "api"})
                .to_string(),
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
    let app = app_router(AppState::new(config(Some("secret-key"), false)).with_provider(provider));
    let request = Request::builder()
        .method("POST")
        .uri("/api/analyze")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"problem": "Mô phỏng một vật chuyển động với gia tốc không đổi.", "provider": "api"}).to_string(),
        ))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    let bytes = to_bytes(response.into_body(), 1_000_000).await.unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("secret-key"));
}

#[tokio::test]
async fn successful_provider_content_and_model_cannot_reflect_api_key() {
    for response in [
        ProviderResponse {
            model: "safe-model".to_owned(),
            content: provider_content().replace("Con lắc đơn", "secret-key"),
        },
        ProviderResponse {
            model: "secret-key".to_owned(),
            content: provider_content(),
        },
    ] {
        let (status, body) = send_with_provider(
            Arc::new(StubProvider {
                result: Ok(response),
            }),
            "secret-key",
        )
        .await;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert!(!body.contains("secret-key"));
    }
}

#[tokio::test]
async fn managed_local_placeholder_is_not_treated_as_a_secret() {
    let cfg = config(None, true);
    let provider = Arc::new(StubProvider {
        result: Ok(ProviderResponse {
            model: "Qwen3-4B-Q4_K_M".to_owned(),
            content: provider_content().replace("Con lắc đơn", "Mô phỏng local"),
        }),
    });
    let (status, body) = send_with_state_and_provider(AppState::new(cfg), provider, "local").await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn oversized_injected_provider_content_is_rejected() {
    let response = ProviderResponse {
        model: "safe".to_owned(),
        content: "x".repeat(200_001),
    };
    let (status, _) = send_with_provider(
        Arc::new(StubProvider {
            result: Ok(response),
        }),
        "secret",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
}

#[tokio::test]
async fn http_provider_supports_openai_reasoning_models_for_threejs() {
    let captured = Arc::new(Mutex::new(Value::Null));
    let seen = captured.clone();
    let upstream=axum::Router::new().route("/chat/completions",axum::routing::post(move |Json(body):Json<Value>| {
        let cutoff=body["messages"][1]["content"]=="truncate";
        *seen.lock().unwrap()=body;
        async move {if cutoff {Json(json!({"choices":[{"finish_reason":"length","message":{"content":""}}]}))} else {Json(json!({"choices":[{"finish_reason":"stop","message":{"content":provider_content()}}]}))}}
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let task = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
    let mut cfg = ai_config(Some("secret"), "gpt-6-luna");
    cfg.base_url = format!("http://{address}");
    HttpAiProvider::new()
        .analyze(&cfg, "Một tàu biển chuyển động thẳng nhanh dần đều.")
        .await
        .unwrap();
    let body = captured.lock().unwrap();
    assert_eq!(body["max_completion_tokens"], 16384);
    assert_eq!(body["reasoning_effort"], "low");
    assert_eq!(body["response_format"]["type"], "json_object");
    assert!(body.get("max_tokens").is_none());
    assert!(body.get("temperature").is_none());
    assert!(body.get("chat_template_kwargs").is_none());
    drop(body);
    let error = HttpAiProvider::new()
        .analyze(&cfg, "truncate")
        .await
        .unwrap_err();
    assert!(format!("{error:?}").contains("Truncated"));
    task.abort();
}

#[tokio::test]
async fn http_provider_sends_the_complete_scene_contract() {
    let captured = Arc::new(Mutex::new(Value::Null));
    let seen = captured.clone();
    let upstream = axum::Router::new().route("/chat/completions", axum::routing::post(move |Json(body): Json<Value>| {
        let seen = seen.clone();
        async move {
            *seen.lock().unwrap() = body;
            Json(json!({"model":"upstream", "choices":[{"message":{"content": provider_content()}}]}))
        }
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
    let mut cfg = ai_config(Some("secret"), "test-model");
    cfg.base_url = format!("http://{address}");
    cfg.strict_json_schema = true;
    let result = HttpAiProvider::new()
        .analyze(&cfg, "Một vật rơi tự do từ độ cao hai mươi mét.")
        .await
        .unwrap();
    assert_eq!(result.model, "test-model");
    let body = captured.lock().unwrap();
    assert_eq!(body["response_format"]["type"], "json_schema");
    assert_eq!(
        body["response_format"]["json_schema"]["name"],
        "physics_scene"
    );
    assert_eq!(body["chat_template_kwargs"]["enable_thinking"], false);
    let schema = &body["response_format"]["json_schema"]["schema"];
    assert!(
        schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!("analysis"))
    );
    assert!(
        schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!("scene"))
    );
    assert_eq!(
        schema["properties"]["scene"]["anyOf"][1]["properties"]["entities"]["type"],
        "array"
    );
    let variants =
        schema["properties"]["scene"]["anyOf"][1]["properties"]["entities"]["items"]["oneOf"]
            .as_array()
            .expect("shape-specific entity variants");
    assert_eq!(
        schema["properties"]["scene"]["anyOf"][1]["properties"]["bounds"]["properties"]["zMin"]["const"],
        -1
    );
    assert_eq!(
        schema["properties"]["scene"]["anyOf"][1]["properties"]["bounds"]["properties"]["zMax"]["const"],
        1
    );
    assert!(
        variants
            .iter()
            .all(|item| item["properties"]["shape"]["const"] != "cylinder")
    );
    assert!(
        variants
            .iter()
            .all(|item| item["properties"]["position"]["properties"]["z"]["const"] == 0)
    );
    assert!(variants.iter().all(|item| {
        item["properties"]["motion"]["oneOf"][3]["properties"]["frames"]["items"]["properties"]["z"]
            ["const"]
            == 0
    }));
    for shape in ["line", "polyline"] {
        let variant = variants
            .iter()
            .find(|item| item["properties"]["shape"]["const"] == shape)
            .unwrap();
        assert!(
            variant["required"]
                .as_array()
                .unwrap()
                .contains(&json!("points"))
        );
    }
    for shape in ["box"] {
        let variant = variants
            .iter()
            .find(|item| item["properties"]["shape"]["const"] == shape)
            .unwrap();
        assert!(
            variant["required"]
                .as_array()
                .unwrap()
                .contains(&json!("height"))
        );
    }
    let prompt = body["messages"][0]["content"].as_str().unwrap();
    for required in [
        "visualPlan",
        "bounds",
        "entities",
        "ballistic",
        "Tiếng Việt",
        "CHỈ VẼ HÌNH 2D",
        "Mọi tọa độ z phải bằng 0",
        "VIDEO MINH HỌA GIÁO DỤC 2D",
        "bài toán và bài vật lí",
    ] {
        assert!(
            prompt.contains(required),
            "missing {required} in system prompt"
        );
    }
    assert!(!prompt.contains("Nếu không phải vật lí"));
}

#[tokio::test]
async fn http_provider_keeps_json_object_for_generic_providers() {
    let captured = Arc::new(Mutex::new(Value::Null));
    let seen = captured.clone();
    let upstream = axum::Router::new().route("/chat/completions", axum::routing::post(move |Json(body): Json<Value>| {
        let seen = seen.clone();
        async move {
            *seen.lock().unwrap() = body;
            Json(json!({"model":"upstream", "choices":[{"message":{"content": provider_content()}}]}))
        }
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
    let mut cfg = ai_config(Some("secret"), "test-model");
    cfg.base_url = format!("http://{address}");
    HttpAiProvider::new()
        .analyze(&cfg, "Một vật rơi tự do từ độ cao hai mươi mét.")
        .await
        .unwrap();
    let body = captured.lock().unwrap();
    assert_eq!(body["response_format"], json!({"type": "json_object"}));
    assert!(body.get("chat_template_kwargs").is_none());
}

#[tokio::test]
async fn http_provider_rejects_chunked_oversized_bodies() {
    let upstream = axum::Router::new().route(
        "/chat/completions",
        axum::routing::post(|| async {
            let chunks = futures_util::stream::iter((0..5).map(|_| {
                Ok::<_, std::convert::Infallible>(axum::body::Bytes::from(vec![b'x'; 50_000]))
            }));
            axum::response::Response::new(Body::from_stream(chunks))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
    let mut cfg = ai_config(Some("secret"), "test-model");
    cfg.base_url = format!("http://{address}");
    let error = HttpAiProvider::new()
        .analyze(&cfg, "Một vật rơi tự do từ độ cao hai mươi mét.")
        .await
        .unwrap_err();
    assert!(matches!(error, ProviderError::ResponseTooLarge));
}
