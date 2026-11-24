use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use physics_studio_rust::{
    api::{AppState, app_router},
    config::{AiConfig, AppConfig},
    video::Composition,
};
use serde_json::{Value, json};
use tower::ServiceExt;
fn state() -> AppState {
    AppState::new(AppConfig {
        cloud: AiConfig {
            api_key: None,
            base_url: "https://unused.invalid".into(),
            model: "test".into(),
            timeout_seconds: 10,
            strict_json_schema: false,
            redact_api_key: true,
        },
        local: None,
        port: 3000,
        static_root: "web/dist".into(),
    })
}
#[test]
fn composition_rejects_external_markup_and_unbounded_duration() {
    let mut c: Composition = serde_json::from_str(include_str!("../render/demo.json")).unwrap();
    assert!(c.validate().is_ok());
    c.duration = 3600.;
    assert!(c.validate().is_err());
    c.duration = 12.;
    c.svg
        .push_str("<script src='https://example.com'></script>");
    assert!(c.validate().is_err());
}
#[tokio::test]
async fn video_route_rejects_unknown_and_unconfigured_provider() {
    for provider in ["local", "other", "api"] {
        let response = app_router(state())
            .oneshot(
                Request::post("/api/videos")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({"provider":provider,"problem":"Một khối gỗ được thả nhẹ vào nước."})
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
}

#[test]
fn unsupported_animation_identifies_the_tag_and_supported_alternative() {
    let mut c: Composition = serde_json::from_str(include_str!("../render/demo.json")).unwrap();
    c.svg =
        "<svg><circle><animate attributeName='cx' values='0;10' dur='2s'/></circle></svg>".into();
    let error = c.validate().unwrap_err();
    assert!(error.contains("<animate"), "{error}");
    assert!(error.contains("GSAP"), "{error}");
    c.svg = "<svg><defs><linearGradient id='water'/></defs><rect fill='url(#water)'/></svg>".into();
    assert!(c.validate().is_ok());
}
#[tokio::test]
async fn unknown_project_cannot_read_arbitrary_file() {
    let response = app_router(state())
        .oneshot(
            Request::get("/api/videos/not-a-job/file")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let value: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 10000).await.unwrap()).unwrap();
    assert!(value.get("error").is_some());
}
