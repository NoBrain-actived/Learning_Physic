//! Local Blender MCP adapter. Only trusted geometry builder code reaches Blender.
use crate::{
    api::AppState,
    scene::{BlenderAsset, geometry_fingerprint, validate_response},
};
use axum::{
    Json, Router,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::{process::Command, sync::Mutex};

const MAX_GLB: u64 = 30_000_000;
fn root() -> PathBuf {
    std::env::current_dir().unwrap_or_default()
}
fn python() -> PathBuf {
    root().join(".lab-runtime/blender-mcp-source/.venv/Scripts/python.exe")
}
fn serial() -> Arc<Mutex<()>> {
    static LOCK: OnceLock<Arc<Mutex<()>>> = OnceLock::new();
    LOCK.get_or_init(|| Arc::new(Mutex::new(()))).clone()
}
fn clean_environment(command: &mut Command) {
    for (key, _) in std::env::vars() {
        if [
            "AI_",
            "LOCAL_AI_",
            "XINGCHI_",
            "ANALYZE_",
            "GENERATE_",
            "REVIEW_",
        ]
        .iter()
        .any(|p| key.starts_with(p))
        {
            command.env_remove(key);
        }
    }
}
async fn worker(args: &[String], seconds: u64) -> Result<Value, String> {
    if !python().is_file() {
        return Err(
            "Thiếu runtime MCP Blender riêng. Xem PROCESS.md để cài runtime đã ghim.".into(),
        );
    }
    let mut command = Command::new(python());
    command
        .arg("scripts/blender_mcp_worker.py")
        .args(args)
        .kill_on_drop(true)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    clean_environment(&mut command);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let child = command
        .spawn()
        .map_err(|_| "Không khởi chạy được worker MCP Blender.".to_owned())?;
    let pid = child.id();
    let wait = child.wait_with_output();
    tokio::pin!(wait);
    let mut tree = crate::process_tree::ProcessTree::new(pid);
    let output = tokio::time::timeout(Duration::from_secs(seconds), &mut wait)
        .await
        .map_err(|_| "Blender MCP vượt thời gian chờ; worker đã dừng.".to_owned())?
        .map_err(|_| "Worker MCP bị ngắt.".to_owned())?;
    tree.disarm();
    if output.stdout.len() > 500_000 {
        return Err("Worker Blender trả kết quả quá lớn.".into());
    }
    let value: Value = serde_json::from_slice(&output.stdout).map_err(|_| {
        "Worker Blender không trả JSON hợp lệ; xem .lab-runtime/blender-profile.".to_owned()
    })?;
    if !output.status.success() || value["ok"] != true {
        return Err(format!(
            "Blender MCP: {}",
            value["error"].as_str().unwrap_or("không kết nối được")
        )
        .chars()
        .take(1000)
        .collect());
    }
    Ok(value)
}
pub async fn ensure_ready() -> Result<Value, String> {
    crate::tasks::stage("BLENDER_START");
    let lock = serial();
    let _guard = lock.lock().await;
    if let Ok(value) = worker(&["status".into()], 10).await {
        return Ok(value);
    }
    if !std::path::Path::new("D:/Blender_5.3/blender.exe").is_file() {
        return Err("Không thấy D:/Blender_5.3/blender.exe.".into());
    }
    if std::net::TcpStream::connect_timeout(
        &"127.0.0.1:9877".parse().unwrap(),
        Duration::from_millis(250),
    )
    .is_ok()
    {
        return Err("Cổng MCP 9877 đang dùng nhưng không xác minh được profile Blender của lab. Không mở/sửa phiên khác.".into());
    }
    let mut command = Command::new("powershell");
    command
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            "scripts/start-blender.ps1",
            "-Wait",
        ])
        .kill_on_drop(true)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    clean_environment(&mut command);
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let child = command
        .spawn()
        .map_err(|_| "Không khởi chạy được Blender riêng.".to_owned())?;
    let tree = crate::process_tree::ProcessTree::new(child.id());
    for _ in 0..12 {
        tokio::time::sleep(Duration::from_millis(750)).await;
        if let Ok(value) = worker(&["status".into()], 4).await {
            tokio::spawn(async move {
                let wait = child.wait_with_output();
                tokio::pin!(wait);
                let mut guard = tree;
                let _ = (&mut wait).await;
                guard.disarm();
            });
            return Ok(value);
        }
    }
    Err("Blender chưa sẵn sàng. Xem .lab-runtime/blender-profile/stderr.log.".into())
}
pub async fn build(mut value: Value) -> Result<Value, String> {
    value
        .as_object_mut()
        .ok_or("Project phải là object.")?
        .remove("blender");
    let validated = validate_response(value.clone())?;
    let scene = validated
        .scene
        .as_ref()
        .ok_or("Cần scene 3D để dựng Blender.")?;
    if !scene.is_3d() {
        return Err("Chỉ dựng Blender khi scene.dimension=3d.".into());
    }
    ensure_ready().await?;
    crate::tasks::stage("BLENDER");
    let lock = serial();
    let _guard = lock.lock().await;
    let id = crate::tasks::new_id();
    let dir = root().join(".lab-runtime/blender-jobs").join(&id);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|_| "Không tạo được thư mục Blender job.")?;
    let input = dir.join("response.json");
    tokio::fs::write(&input, serde_json::to_vec(&validated).unwrap())
        .await
        .map_err(|_| "Không lưu được dữ liệu hình học 3D.")?;
    let args = vec![
        "build".into(),
        "--input".into(),
        input.to_string_lossy().into_owned(),
        "--output-dir".into(),
        dir.to_string_lossy().into_owned(),
    ];
    let result = worker(&args, 120).await;
    let result = match result {
        Ok(v) => v,
        Err(e) => {
            let _ = tokio::fs::write(dir.join("error.txt"), &e).await;
            return Err(e);
        }
    };
    let ids: Vec<String> = serde_json::from_value(result["entityIds"].clone())
        .map_err(|_| "Blender thiếu ID model.")?;
    let asset = BlenderAsset {
        job_id: id.clone(),
        url: format!("/api/blender/models/{id}"),
        version: result["version"].as_str().unwrap_or("5.3").into(),
        entity_ids: ids,
        geometry_hash: geometry_fingerprint(scene),
    };
    // Return canonical defaults too (analysis.answers/questions may be omitted).
    let model = value.get("providerModel").cloned();
    value = serde_json::to_value(&validated).unwrap();
    if let Some(model) = model {
        value["providerModel"] = model;
    }
    value["blender"] = serde_json::to_value(&asset).unwrap();
    validate_response(value.clone())?;
    tokio::fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec(&asset).unwrap(),
    )
    .await
    .map_err(|_| "Không lưu được manifest model.")?;
    if !asset_available(&asset) {
        return Err("Blender chưa tạo được GLB hợp lệ.".into());
    }
    Ok(value)
}
pub fn asset_available(asset: &BlenderAsset) -> bool {
    if !crate::tasks::valid_id(&asset.job_id) {
        return false;
    }
    let dir = root().join(".lab-runtime/blender-jobs").join(&asset.job_id);
    let manifest = std::fs::read(dir.join("manifest.json"))
        .ok()
        .and_then(|v| serde_json::from_slice::<BlenderAsset>(&v).ok());
    if manifest
        .is_none_or(|m| m.geometry_hash != asset.geometry_hash || m.entity_ids != asset.entity_ids)
    {
        return false;
    }
    std::fs::symlink_metadata(dir.join("scene.glb"))
        .is_ok_and(|m| m.file_type().is_file() && m.len() > 20 && m.len() <= MAX_GLB)
}
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/blender/status", get(status))
        .route("/api/blender/models/{id}", get(model))
        .route("/api/blender/build", post(rebuild))
        .route("/api/blender/demo", post(demo))
}
async fn status() -> Json<Value> {
    let installed =
        python().is_file() && std::path::Path::new("D:/Blender_5.3/blender.exe").is_file();
    let result = if installed {
        worker(&["status".into()], 6).await.ok()
    } else {
        None
    };
    Json(
        json!({"installed":installed,"connected":result.is_some(),"version":result.as_ref().and_then(|v|v["version"].as_str()),"message":if installed{"Blender khởi động riêng khi chọn 3D."}else{"Chưa có Blender/runtime MCP."}}),
    )
}
async fn model(Path(id): Path<String>) -> Response {
    if !crate::tasks::valid_id(&id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let path = root()
        .join(".lab-runtime/blender-jobs")
        .join(id)
        .join("scene.glb");
    if !tokio::fs::symlink_metadata(&path)
        .await
        .is_ok_and(|m| m.file_type().is_file() && m.len() <= MAX_GLB)
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    match tokio::fs::read(path).await {
        Ok(bytes) => (
            [
                ("content-type", "model/gltf-binary"),
                ("cache-control", "private, max-age=3600"),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}
async fn rebuild(headers: axum::http::HeaderMap, Json(mut input): Json<Value>) -> Response {
    let problem = input["problem"].as_str().unwrap_or_default().to_owned();
    let value = input.get_mut("response").map(Value::take).unwrap_or(input);
    import_project(value, &problem, headers).await
}
pub(crate) async fn import_project(
    value: Value,
    problem: &str,
    headers: axum::http::HeaderMap,
) -> Response {
    if problem.chars().count() > 6000 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error":"Đề bài quá dài."})),
        )
            .into_response();
    }
    match owned_build(value, headers).await {
        Ok(mut value) => {
            value["source"] = json!("saved");
            value["problem"] = json!(problem);
            match crate::projects::save(&value, problem, "import", "").await {
                Ok(id) => value["projectId"] = json!(id),
                Err(message) => {
                    return (StatusCode::BAD_REQUEST, Json(json!({"error":message})))
                        .into_response();
                }
            };
            Json(value).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({"error":e}))).into_response(),
    }
}
async fn demo(headers: axum::http::HeaderMap) -> Response {
    let value: Value = serde_json::from_str(include_str!("../render/blender-demo.json")).unwrap();
    match owned_build(value, headers).await {
        Ok(mut v) => {
            v["source"] = json!("demo");
            Json(v).into_response()
        }
        Err(e) => (StatusCode::SERVICE_UNAVAILABLE, Json(json!({"error":e}))).into_response(),
    }
}
async fn owned_build(value: Value, headers: axum::http::HeaderMap) -> Result<Value, String> {
    let id = headers
        .get("x-lab-request-id")
        .and_then(|v| v.to_str().ok())
        .filter(|s| crate::tasks::valid_id(s))
        .map(str::to_owned)
        .unwrap_or_else(crate::tasks::new_id);
    let work = crate::xingchi::REQUEST_ID.scope(id.clone(), build(value));
    crate::tasks::manager()
        .run(&id, "blender", Duration::from_secs(180), work)
        .await
        .map_err(|e| format!("Tác vụ Blender dừng: {e:?}"))?
}
