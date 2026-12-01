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
#[test]
fn composition_rejects_active_markup_css_and_javascript_capability_escapes() {
    for svg in [
        "<svg onload = 'alert(1)'></svg>",
        "<svg><rect ONCLICK='alert(1)'/></svg>",
        "<svg><use href\n= '&#x68;ttps://example.invalid/a'/></svg>",
        "<!DOCTYPE svg [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><svg>&x;</svg>",
        "<svg><style>@import 'https://example.invalid/a';</style></svg>",
        "<svg><rect style='fill:u\\72l(https://example.invalid/a)'/></svg>",
        "<svg xmlns='http://www.w3.org/1999/xhtml'><script/></svg>",
        "<svg><g></svg>",
        "<svg></svg><img src=x onerror=alert(1)>",
    ] {
        let mut c: Composition = serde_json::from_str(include_str!("../render/demo.json")).unwrap();
        c.svg = svg.into();
        assert!(c.validate().is_err(), "accepted SVG: {svg}");
    }
    for css in [
        "@import 'https://example.invalid/style.css';",
        "rect{fill:u\\72l(https://example.invalid/a)}",
        "rect{filter:url(//127.0.0.1:3000/api)}",
        "@keyframes run{to{opacity:0}}",
    ] {
        let mut c: Composition = serde_json::from_str(include_str!("../render/demo.json")).unwrap();
        c.css = css.into();
        assert!(c.validate().is_err(), "accepted CSS: {css}");
    }
    for animation in [
        "globalThis['fe'+'tch']('http://127.0.0.1:3000');",
        "tl.to.constructor('return globalThis')();",
        "tl['to']('#wood',{x:1});",
        "tl.to('#wood',{onComplete:()=>fetch('/api')});",
        "tl.set('#wood',{attr:{onload:'alert(1)'}});",
        "tl.set('#wood',{text:'<img src=x onerror=alert(1)>'});",
        "tl.set('#wood',{css:{backgroundImage:'url(http://127.0.0.1/)'}});",
        "const ease=p=>{while(true){}};tl.to('#wood',{x:1,ease});",
        "const ease=p=>document.location;tl.to('#wood',{x:1,ease});",
        "const vars={get x(){return fetch('/api')}};tl.to('#wood',vars);",
        "while(true){}",
    ] {
        let mut c: Composition = serde_json::from_str(include_str!("../render/demo.json")).unwrap();
        c.animation = animation.into();
        assert!(c.validate().is_err(), "accepted JS: {animation}");
    }
}

#[test]
fn checked_in_gsap_compositions_and_pure_easing_remain_supported() {
    for source in [
        include_str!("../render/demo.json"),
        include_str!("../render/cargo-ship.json"),
    ] {
        let c: Composition = serde_json::from_str(source).unwrap();
        c.validate().unwrap();
    }
    let mut c: Composition = serde_json::from_str(include_str!("../render/demo.json")).unwrap();
    c.animation = "const tl = gsap.timeline({paused:true}); const motionEase=p=>(2*p+p*p)/3; tl.fromTo('#wood',{y:0},{y:156,duration:4,ease:motionEase},2);".into();
    c.validate().unwrap();
    c.title = "x".repeat(200_001);
    assert!(
        c.validate().is_err(),
        "title must count towards the size limit"
    );
}

#[test]
fn composition_metadata_arrays_are_bounded_before_the_browser_renders_them() {
    let mut composition: Composition =
        serde_json::from_str(include_str!("../render/demo.json")).unwrap();
    composition.storyboard = vec!["step".into(); 201];
    assert!(composition.validate().is_err());
    composition.storyboard.clear();
    composition.warnings = vec!["note".into(); 201];
    assert!(composition.validate().is_err());
    composition.warnings.clear();
    composition.storyboard = vec!["x".repeat(2_001)];
    assert!(composition.validate().is_err());
}
#[test]
fn large_valid_animation_does_not_deadlock_the_parser_pipe() {
    let mut c: Composition = serde_json::from_str(include_str!("../render/demo.json")).unwrap();
    let tween = "tl.to('#wood',{x:1},0);";
    c.animation = (0..1200)
        .map(|_| format!("/*{}*/{tween}", "x".repeat(96)))
        .collect();
    assert!(c.animation.len() > 100_000);
    c.validate().unwrap();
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
    c.svg =
        "<svg><defs><linearGradient id='water'/></defs><rect id='wood' fill='url(#water)'/></svg>"
            .into();
    c.animation = "tl.to('#wood',{opacity:1,duration:1},0);".into();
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
