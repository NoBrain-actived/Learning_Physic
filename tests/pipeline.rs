use axum::{Json, Router, routing::post};
use physics_studio_rust::pipeline::{Contract, PipelineConfig, Slot};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
#[tokio::test]
async fn provider_json_error_is_visible_without_any_slot_credentials() {
    use axum::response::IntoResponse;
    let router=Router::new().route("/responses",post(|Json(body):Json<Value>|async move{
        if body["model"]=="ANALYZE-model"{
            Json(json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"{\"givens\":[],\"principles\":[],\"visualPlan\":[],\"assumptions\":[]}"}]}]})).into_response()
        }else{(axum::http::StatusCode::BAD_REQUEST,Json(json!({"error":{"message":"Invalid parameter; credential GENERATE-secret; related REVIEW-secret","param":"input"}}))).into_response()}
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let config = PipelineConfig {
        analyze: slot("ANALYZE", url.clone()),
        generate: slot("GENERATE", url.clone()),
        review: slot("REVIEW", url),
    };
    let dir = tempfile::tempdir().unwrap();
    let error = config
        .run(
            Contract::Svg,
            "Một vật chuyển động thẳng đều.",
            "SVG JSON project",
            dir.path(),
        )
        .await
        .err()
        .unwrap();
    assert!(error.contains("GENERATE"));
    assert!(error.contains("400"));
    assert!(error.contains("Invalid parameter"));
    assert!(!error.contains("-secret"));
    assert!(error.contains("[REDACTED]"));
    assert!(
        !std::fs::read_to_string(dir.path().join("error.txt"))
            .unwrap()
            .contains("-secret")
    );
    task.abort();
}
#[tokio::test]
async fn responses_json_mode_marks_input_even_when_problem_never_mentions_json() {
    use axum::response::IntoResponse;
    let fixture: Value = serde_json::from_str(include_str!("../render/demo.json")).unwrap();
    let router=Router::new().route("/responses",post(move |Json(body):Json<Value>|{
        let json_input=body["input"].as_str().unwrap_or_default().to_ascii_lowercase().contains("json");
        let answer=if body["model"]=="ANALYZE-model"{json!({"givens":[],"principles":[],"visualPlan":[],"assumptions":[]})}else if body["model"]=="GENERATE-model"{fixture.clone()}else{json!({"approved":true,"issues":[],"replacement":null})};
        async move {
            if !json_input{return (axum::http::StatusCode::BAD_REQUEST,Json(json!({"error":{"message":"Response input messages must contain the word 'json'","param":"input"}}))).into_response();}
            Json(json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":answer.to_string()}]}]})).into_response()
        }
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let config = PipelineConfig {
        analyze: slot("ANALYZE", url.clone()),
        generate: slot("GENERATE", url.clone()),
        review: slot("REVIEW", url),
    };
    let dir = tempfile::tempdir().unwrap();
    let result = config
        .run(
            Contract::Svg,
            "Một vật chuyển động thẳng đều.",
            "Return the SVG project",
            dir.path(),
        )
        .await;
    task.abort();
    assert!(result.is_ok(), "{}", result.err().unwrap_or_default());
}

async fn mock(reply: Value, seen: Arc<Mutex<Vec<Value>>>) -> (String, tokio::task::JoinHandle<()>) {
    let router = Router::new().route("/responses", post(move |headers: axum::http::HeaderMap, Json(body): Json<Value>| {
        seen.lock().unwrap().push(json!({"key":headers["authorization"].to_str().unwrap(),"body":body}));
        let text = reply.to_string();
        async move { Json(json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":text}]}]})) }
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (url, task)
}

fn slot(name: &str, url: String) -> Slot {
    Slot::new(
        name,
        &url,
        &format!("{name}-model"),
        &format!("{name}-secret"),
        "responses",
        "",
        10,
    )
    .unwrap()
}

#[tokio::test]
async fn three_slots_use_distinct_credentials_and_urls_in_order() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let composition: Value = serde_json::from_str(include_str!("../render/demo.json")).unwrap();
    let (a, at) = mock(json!({"givens":["v=2m/s"],"principles":["chuyển động đều"],"visualPlan":["bóng sang phải"],"assumptions":[]}), seen.clone()).await;
    let (g, gt) = mock(composition.clone(), seen.clone()).await;
    let (r, rt) = mock(
        json!({"approved":true,"issues":[],"replacement":null}),
        seen.clone(),
    )
    .await;
    let config = PipelineConfig {
        analyze: slot("ANALYZE", a),
        generate: slot("GENERATE", g),
        review: slot("REVIEW", r),
    };
    let dir = tempfile::tempdir().unwrap();
    let result = config
        .run(
            Contract::Svg,
            "Bóng chuyển động đều",
            "Return SVG Composition JSON",
            dir.path(),
        )
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&result.content).unwrap()["title"],
        composition["title"]
    );
    let calls = seen.lock().unwrap();
    assert_eq!(calls.len(), 3);
    for (i, name) in ["ANALYZE", "GENERATE", "REVIEW"].iter().enumerate() {
        assert_eq!(calls[i]["key"], format!("Bearer {name}-secret"));
        assert_eq!(calls[i]["body"]["model"], format!("{name}-model"));
    }
    assert!(calls[1]["body"].to_string().contains("v=2m/s"));
    assert!(calls[2]["body"].to_string().contains("replacement"));
    for file in std::fs::read_dir(dir.path()).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        assert!(!text.contains("-secret"));
    }
    at.abort();
    gt.abort();
    rt.abort();
}

#[test]
fn missing_slots_never_fall_back_to_legacy_credentials() {
    let values = std::collections::HashMap::from([("AI_API_KEY".into(), "legacy-secret".into())]);
    let error = PipelineConfig::from_values(&values).err().unwrap();
    assert!(error.contains("ANALYZE_BASE_URL"));
    assert!(error.contains("GENERATE_API_KEY"));
    assert!(error.contains("REVIEW_MODEL"));
    assert!(!error.contains("legacy-secret"));
    assert!(
        Slot::new(
            "REVIEW",
            "https://api.xingchiapi.com/v1",
            "model",
            "secret",
            "auto",
            "minimal",
            600
        )
        .is_err()
    );
}

#[tokio::test]
async fn review_replacement_is_validated_without_a_fourth_call() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut replacement: Value = serde_json::from_str(include_str!("../render/demo.json")).unwrap();
    replacement["title"] = json!("Bản đã được kiểm tra");
    let (a, at) = mock(
        json!({"givens":[],"principles":[],"visualPlan":[],"assumptions":[]}),
        seen.clone(),
    )
    .await;
    let (g, gt) = mock(json!({"title":"invalid project"}), seen.clone()).await;
    let (r, rt) = mock(
        json!({"approved":false,"issues":["Thiếu SVG"],"replacement":replacement}),
        seen.clone(),
    )
    .await;
    let config = PipelineConfig {
        analyze: slot("ANALYZE", a),
        generate: slot("GENERATE", g),
        review: slot("REVIEW", r),
    };
    let dir = tempfile::tempdir().unwrap();
    let result = config
        .run(Contract::Svg, "test input", "SVG contract", dir.path())
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&result.content).unwrap()["title"],
        "Bản đã được kiểm tra"
    );
    assert_eq!(seen.lock().unwrap().len(), 3);
    at.abort();
    gt.abort();
    rt.abort();
}

#[tokio::test]
async fn failed_generation_names_the_slot_and_never_calls_review() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (a, at) = mock(
        json!({"givens":[],"principles":[],"visualPlan":[],"assumptions":[]}),
        seen.clone(),
    )
    .await;
    let (r, rt) = mock(
        json!({"approved":true,"issues":[],"replacement":null}),
        seen.clone(),
    )
    .await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let gt = tokio::spawn(async move {
        axum::serve(
            listener,
            Router::new().route(
                "/responses",
                post(|| async { (axum::http::StatusCode::BAD_REQUEST, "GENERATE-secret") }),
            ),
        )
        .await
        .unwrap()
    });
    let config = PipelineConfig {
        analyze: slot("ANALYZE", a),
        generate: slot("GENERATE", format!("http://{address}")),
        review: slot("REVIEW", r),
    };
    let dir = tempfile::tempdir().unwrap();
    let error = config
        .run(Contract::Svg, "test input", "SVG contract", dir.path())
        .await
        .err()
        .unwrap();
    assert!(error.contains("GENERATE"));
    assert!(error.contains("400"));
    assert!(!error.contains("GENERATE-secret"));
    let saved_error = std::fs::read_to_string(dir.path().join("error.txt")).unwrap();
    assert!(!saved_error.contains("GENERATE-secret"));
    assert_eq!(seen.lock().unwrap().len(), 1);
    at.abort();
    gt.abort();
    rt.abort();
}

#[tokio::test]
async fn chat_completions_slot_uses_its_own_protocol() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let plan = json!({"givens":[],"principles":[],"visualPlan":[],"assumptions":[]});
    let capture = seen.clone();
    let router = Router::new().route(
        "/chat/completions",
        post(
            move |headers: axum::http::HeaderMap, Json(body): Json<Value>| {
                assert_eq!(headers["authorization"], "Bearer ANALYZE-secret");
                capture.lock().unwrap().push(body.clone());
                let text = plan.to_string();
                async move {
                    Json(json!({"choices":[{"finish_reason":"stop","message":{"content":text}}]}))
                }
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let at = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let generated: Value = serde_json::from_str(include_str!("../render/demo.json")).unwrap();
    let other = Arc::new(Mutex::new(Vec::new()));
    let (g, gt) = mock(generated, other.clone()).await;
    let (r, rt) = mock(
        json!({"approved":true,"issues":[],"replacement":null}),
        other.clone(),
    )
    .await;
    let analyze = Slot::new(
        "ANALYZE",
        &format!("http://{address}"),
        "chat-model",
        "ANALYZE-secret",
        "chat_completions",
        "",
        15,
    )
    .unwrap();
    let config = PipelineConfig {
        analyze,
        generate: slot("GENERATE", g),
        review: slot("REVIEW", r),
    };
    let dir = tempfile::tempdir().unwrap();
    config
        .run(Contract::Svg, "test input", "SVG contract", dir.path())
        .await
        .unwrap();
    assert_eq!(seen.lock().unwrap()[0]["model"], "chat-model");
    assert!(seen.lock().unwrap()[0]["messages"].is_array());
    at.abort();
    gt.abort();
    rt.abort();
}

#[tokio::test]
async fn review_cannot_approve_invalid_svg() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (a, at) = mock(
        json!({"givens":[],"principles":[],"visualPlan":[],"assumptions":[]}),
        seen.clone(),
    )
    .await;
    let (g, gt) = mock(json!({"title":"Incomplete"}), seen.clone()).await;
    let (r, rt) = mock(
        json!({"approved":true,"issues":[],"replacement":null}),
        seen.clone(),
    )
    .await;
    let config = PipelineConfig {
        analyze: slot("ANALYZE", a),
        generate: slot("GENERATE", g),
        review: slot("REVIEW", r),
    };
    let dir = tempfile::tempdir().unwrap();
    assert!(
        config
            .run(Contract::Svg, "test input", "SVG contract", dir.path())
            .await
            .is_err()
    );
    at.abort();
    gt.abort();
    rt.abort();
}

#[tokio::test]
async fn interactive_request_cannot_accept_animation_with_null_simulation() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (a, at) = mock(
        json!({"givens":[],"principles":[],"visualPlan":[],"assumptions":[]}),
        seen.clone(),
    )
    .await;
    let (g,gt)=mock(json!({"title":"Incline","summary":"Animation only","analysis":{},"warnings":["Motion uses kinematics, not contacts"],"scene":{"duration":3,"bounds":{"xMin":-10,"xMax":10,"yMin":-10,"yMax":10},"groundY":null,"entities":[{"id":"block","shape":"box","size":1,"position":{"x":0,"y":0},"motion":{"kind":"static"}}]},"simulation":null}),seen.clone()).await;
    let (r, rt) = mock(
        json!({"approved":true,"issues":[],"replacement":null}),
        seen.clone(),
    )
    .await;
    let config = PipelineConfig {
        analyze: slot("ANALYZE", a),
        generate: slot("GENERATE", g),
        review: slot("REVIEW", r),
    };
    let dir = tempfile::tempdir().unwrap();
    let result = config
        .run(
            Contract::ThreeJs,
            "A block slides on a 30 degree incline.",
            "INTERACTIVE MODE (opt-in)",
            dir.path(),
        )
        .await;
    at.abort();
    gt.abort();
    rt.abort();
    assert!(
        result.is_err(),
        "animation with simulation:null must not fulfill an interactive request"
    );
}

#[test]
fn reasoning_analysis_budget_includes_room_for_hidden_reasoning() {
    let a = Slot::new(
        "ANALYZE",
        "https://example.invalid/v1",
        "deepseek-v4-pro",
        "fake",
        "responses",
        "medium",
        30,
    )
    .unwrap();
    assert_eq!(a.max_output_tokens, 32768);
    let b = slot("ANALYZE", "http://127.0.0.1:1".into());
    assert_eq!(b.max_output_tokens, 16384);
    assert_eq!(a.with_output_limit(49152).unwrap().max_output_tokens, 49152);
    assert!(
        slot("ANALYZE", "http://127.0.0.1:1".into())
            .with_output_limit(0)
            .is_err()
    );
}
#[tokio::test]
async fn incomplete_analysis_reports_reason_usage_and_does_not_retry() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let router=Router::new().route("/responses",post({let seen=seen.clone();move |Json(body):Json<Value>|{seen.lock().unwrap().push(body);async {Json(json!({"status":"incomplete","incomplete_details":{"reason":"max_output_tokens"},"usage":{"output_tokens":32768,"output_tokens_details":{"reasoning_tokens":32760}},"output":[]}))}}}));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let config = PipelineConfig {
        analyze: Slot::new(
            "ANALYZE",
            &url,
            "test-model",
            "fake",
            "responses",
            "medium",
            30,
        )
        .unwrap(),
        generate: slot("GENERATE", url.clone()),
        review: slot("REVIEW", url),
    };
    let dir = tempfile::tempdir().unwrap();
    let error = config
        .run(
            Contract::ThreeJs,
            "A block slides on a slope.",
            "scene contract",
            dir.path(),
        )
        .await
        .err()
        .unwrap();
    server.abort();
    assert!(error.contains("max_output_tokens"), "{error}");
    assert!(error.contains("32760"), "{error}");
    assert!(error.contains("32768"), "{error}");
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn slot_output_limit_is_explicit_and_validated() {
    let mut values = std::collections::HashMap::new();
    for name in ["ANALYZE", "GENERATE", "REVIEW"] {
        for (field, value) in [
            ("BASE_URL", "https://example.invalid/v1"),
            ("MODEL", "test-model"),
            ("API_KEY", "fake"),
        ] {
            values.insert(format!("{name}_{field}"), value.to_string());
        }
    }
    values.insert("ANALYZE_MAX_OUTPUT_TOKENS".into(), "24576".into());
    assert_eq!(
        PipelineConfig::from_values(&values)
            .unwrap()
            .analyze
            .max_output_tokens,
        24576
    );
    values.insert("ANALYZE_MAX_OUTPUT_TOKENS".into(), "typo".into());
    assert!(
        PipelineConfig::from_values(&values)
            .err()
            .unwrap()
            .contains("ANALYZE_MAX_OUTPUT_TOKENS")
    );
}
