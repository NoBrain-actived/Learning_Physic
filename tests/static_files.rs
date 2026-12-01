use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use physics_studio_rust::{
    api::{AppState, app_router},
    config::{AiConfig, AppConfig},
};
use std::{fs, path::Path};
use tower::ServiceExt;

fn state(root: &Path) -> AppState {
    AppState::new(AppConfig {
        cloud: AiConfig {
            api_key: None,
            base_url: "https://example.invalid/v1".to_owned(),
            model: "test-model".to_owned(),
            timeout_seconds: 30,
            strict_json_schema: false,
            redact_api_key: true,
        },
        local: None,
        port: 3000,
        static_root: root.to_path_buf(),
    })
}

#[tokio::test]
async fn production_bundle_is_served_but_environment_files_are_not() {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir(temp.path().join("assets")).unwrap();
    fs::write(
        temp.path().join("index.html"),
        r#"<title>Physics Studio Rust</title><script src="/assets/app.js"></script>"#,
    )
    .unwrap();
    fs::write(temp.path().join("assets/app.js"), "console.log('ok')").unwrap();
    fs::write(
        temp.path().join("video.html"),
        "<title>SVG video archive</title>",
    )
    .unwrap();
    let app = app_router(state(temp.path()));
    let response = app
        .clone()
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    assert_eq!(response.headers()["x-frame-options"], "SAMEORIGIN");
    assert!(
        response.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("script-src 'self'")
    );
    let csp = response.headers()["content-security-policy"]
        .to_str()
        .unwrap();
    assert!(csp.contains("'wasm-unsafe-eval'"));
    assert!(!csp.contains("'unsafe-eval'"));
    let html = String::from_utf8(
        to_bytes(response.into_body(), 1_000_000)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("Physics Studio Rust"));
    let marker = "src=\"";
    let start = html.find(marker).expect("built page has module script") + marker.len();
    let asset = &html[start..start + html[start..].find('"').unwrap()];
    let asset_response = app
        .clone()
        .oneshot(Request::get(asset).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(asset_response.status(), StatusCode::OK);

    let icon_response = app
        .clone()
        .oneshot(Request::get("/favicon.ico").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(icon_response.status(), StatusCode::NO_CONTENT);

    let archive_response = app
        .clone()
        .oneshot(Request::get("/video").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(archive_response.status(), StatusCode::OK);
    assert!(
        archive_response.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("'unsafe-inline'")
    );
    let archive_html = to_bytes(archive_response.into_body(), 10000).await.unwrap();
    assert!(String::from_utf8_lossy(&archive_html).contains("SVG video archive"));

    let secret_response = app
        .oneshot(Request::get("/.env").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(secret_response.status(), StatusCode::NOT_FOUND);
}
