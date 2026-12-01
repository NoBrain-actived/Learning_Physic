//! Phase 2 is deliberately independent of Phase 1's .env and AI pipeline.
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Request},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{io::AsyncWriteExt, sync::Semaphore};

static COUNTER: AtomicU64 = AtomicU64::new(1);
static WORKERS: OnceLock<Arc<Semaphore>> = OnceLock::new();

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
fn jobs() -> PathBuf {
    root().join(".lab-runtime/story-jobs")
}
fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn id() -> String {
    format!(
        "{}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )
}
fn fail(code: StatusCode, message: &str) -> Response {
    (code, Json(json!({"message":message}))).into_response()
}
fn same_origin(headers: &HeaderMap) -> bool {
    if headers
        .get("sec-fetch-site")
        .and_then(|s| s.to_str().ok())
        .is_some_and(|s| s == "cross-site")
    {
        return false;
    }
    let Some(origin) = headers.get("origin").and_then(|s| s.to_str().ok()) else {
        return true;
    };
    let host = headers
        .get("host")
        .and_then(|s| s.to_str().ok())
        .unwrap_or("");
    origin == format!("http://{host}") || origin == format!("https://{host}")
}

pub fn routes() -> Router<crate::api::AppState> {
    Router::new()
        .route("/api/story/jobs", post(start))
        .route("/api/story/jobs/{id}", get(status))
        .route("/api/story/jobs/{id}/cancel", post(cancel))
        .route(
            "/api/story/upload/{ext}",
            post(upload).layer(DefaultBodyLimit::max(300_000_000)),
        )
        .route("/story-media/{project}/{file}", get(serve_media))
}

async fn serve_media(Path((project, file)): Path<(String, String)>, request: Request) -> Response {
    let valid_file = file.rsplit_once('.').is_some_and(|(stem, ext)| {
        valid_id(stem)
            && matches!(
                ext,
                "png" | "jpg" | "jpeg" | "webp" | "wav" | "mp3" | "mp4" | "webm" | "mkv" | "srt"
            )
    });
    if !valid_id(&project) || !valid_file {
        return fail(StatusCode::NOT_FOUND, "Không tìm thấy media.");
    }
    match tower_http::services::ServeFile::new(
        root().join("story-projects").join(project).join(file),
    )
    .try_call(request)
    .await
    {
        Ok(response) => response.into_response(),
        Err(_) => fail(StatusCode::NOT_FOUND, "Không đọc được media."),
    }
}

async fn start(headers: HeaderMap, Json(request): Json<Value>) -> Response {
    if !same_origin(&headers) {
        return fail(StatusCode::FORBIDDEN, "Chỉ nhận yêu cầu cùng nguồn.");
    }
    let action = request.get("action").and_then(Value::as_str).unwrap_or("");
    if !matches!(
        action,
        "inspect"
            | "settings"
            | "plan"
            | "load"
            | "save"
            | "generate"
            | "merge"
            | "import"
            | "new_montage"
            | "check_models"
            | "plan_assets"
            | "save_motion"
            | "generate_assets"
            | "motion_preview"
            | "draw_storyboard"
    ) {
        return fail(StatusCode::BAD_REQUEST, "Tác vụ Phase 2 không hợp lệ.");
    }
    let semaphore = WORKERS.get_or_init(|| Arc::new(Semaphore::new(1))).clone();
    // Fast reads can run while inference is active. Mutations are serialized to avoid lost edits / GPU contention.
    let permit = if matches!(action, "inspect" | "load") {
        None
    } else {
        match tokio::time::timeout(Duration::from_millis(1200), semaphore.acquire_owned()).await {
            Ok(Ok(p)) => Some(p),
            _ => {
                return fail(
                    StatusCode::CONFLICT,
                    "Phase 2 đang có tác vụ chạy. Hãy đợi hoặc hủy trước khi sửa/tạo tiếp.",
                );
            }
        }
    };
    let ident = id();
    if tokio::fs::create_dir_all(jobs()).await.is_err() {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Không tạo được thư mục tác vụ.",
        );
    }
    let state = jobs().join(format!("{ident}.json"));
    let _ = tokio::fs::write(
        jobs().join(format!("{ident}.owner")),
        std::process::id().to_string(),
    )
    .await;
    let _ = tokio::fs::write(
        &state,
        r#"{"status":"running","message":"Đang khởi động worker…"}"#,
    )
    .await;
    let cancel_file = jobs().join(format!("{ident}.cancel"));
    tokio::spawn(async move {
        let _permit = permit;
        let result: Result<(), String> = async {
            let icontent=std::env::var("PHYSICS_ICONTENT_ROOT").unwrap_or_else(|_|r"D:\Youtube\Tools\iContent-0.6.1\iContent".into());
            let python=std::env::var("PHYSICS_STORY_PYTHON").map(PathBuf::from).unwrap_or_else(|_|PathBuf::from(icontent).join(".venv/Scripts/python.exe"));
            if !python.is_file() { return Err("Không tìm thấy Python iContent. Xem PHYSICS_STORY_PYTHON trong README-PHASE2.md.".into()); }
            let mut command=tokio::process::Command::new(python);
            let log=std::fs::File::create(state.with_extension("log")).map_err(|_|"Không tạo được log worker.".to_owned())?;
            command.args(["-B","-X","utf8"]).arg(root().join("story_worker/worker.py")).arg(&state)
                .current_dir(root()).env("PYTHONUTF8","1").env("PYTHONIOENCODING","utf-8")
                .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(log).kill_on_drop(true);
            #[cfg(windows)] command.creation_flags(0x08000000);
            let mut child=command.spawn().map_err(|_|"Không khởi động được worker Phase 2.".to_owned())?;
            let mut tree=crate::process_tree::ProcessTree::new(child.id());
            if let Some(mut stdin)=child.stdin.take() {
                stdin.write_all(request.to_string().as_bytes()).await.map_err(|_|"Không gửi được tác vụ.".to_owned())?;
                drop(stdin);
            }
            let started=std::time::Instant::now();
            loop {
                if cancel_file.exists() { return Err("Đã hủy tác vụ. Các tệp hoàn tất được giữ lại; hủy local không bảo đảm hủy tính phí API.".into()); }
                if started.elapsed()>Duration::from_secs(14400) { return Err("Tác vụ vượt 4 giờ. Đã dừng worker và tiến trình con.".into()); }
                match child.try_wait() {
                    Ok(Some(exit))=>{ tree.disarm(); if !exit.success() { return Err("Worker đã dừng bất thường. Không tự chạy lại.".into()); } break; },
                    Ok(None)=>tokio::time::sleep(Duration::from_millis(250)).await,
                    Err(_)=>return Err("Không đọc được trạng thái worker.".into())
                }
            }
            Ok(())
        }.await;
        if let Err(message) = result {
            let _ = tokio::fs::write(
                state,
                json!({"status":"error","message":message}).to_string(),
            )
            .await;
        }
    });
    Json(json!({"id":ident})).into_response()
}

async fn status(Path(ident): Path<String>) -> Response {
    if !valid_id(&ident) {
        return fail(StatusCode::BAD_REQUEST, "ID không hợp lệ.");
    }
    match tokio::fs::read(jobs().join(format!("{ident}.json"))).await {
        Ok(data) => match serde_json::from_slice::<Value>(&data) {
            Ok(data) => {
                if data.get("status").and_then(Value::as_str) == Some("running") {
                    let owner = tokio::fs::read_to_string(jobs().join(format!("{ident}.owner")))
                        .await
                        .unwrap_or_default();
                    if owner != std::process::id().to_string() {
                        return Json(json!({"status":"error","message":"Máy chủ đã khởi động lại. Tác vụ cũ không tự chạy lại; mở project để dùng các phần đã lưu."})).into_response();
                    }
                }
                Json(data).into_response()
            }
            Err(_) => Json(json!({"status":"running","message":"Đang cập nhật…"})).into_response(),
        },
        Err(_) => fail(StatusCode::NOT_FOUND, "Không tìm thấy tác vụ."),
    }
}

async fn cancel(headers: HeaderMap, Path(ident): Path<String>) -> Response {
    if !same_origin(&headers) || !valid_id(&ident) || !jobs().join(format!("{ident}.json")).exists()
    {
        return fail(StatusCode::BAD_REQUEST, "Yêu cầu hủy không hợp lệ.");
    }
    let _ = tokio::fs::write(jobs().join(format!("{ident}.cancel")), b"cancel").await;
    Json(json!({"ok":true})).into_response()
}

async fn upload(headers: HeaderMap, Path(ext): Path<String>, data: Bytes) -> Response {
    if !same_origin(&headers) || !matches!(ext.as_str(), "mp4" | "webm" | "mkv") || data.is_empty()
    {
        return fail(
            StatusCode::BAD_REQUEST,
            "Chỉ tải video MP4/WebM/MKV, tối đa 300 MB.",
        );
    }
    let dir = root().join("story-projects/uploads");
    if tokio::fs::create_dir_all(&dir).await.is_err() {
        return fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Không tạo được thư mục upload.",
        );
    }
    let file = format!("upload-{}.{}", id(), ext);
    match tokio::fs::write(dir.join(&file), data).await {
        Ok(()) => Json(json!({"file":file})).into_response(),
        Err(_) => fail(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Không lưu được video upload.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_reject_paths() {
        for s in ["../x", "a/b", "a\\b", "", "."] {
            assert!(!valid_id(s));
        }
        assert!(valid_id("123-abc"));
    }
    #[test]
    fn cross_origin_write_is_blocked() {
        let mut h = HeaderMap::new();
        h.insert("host", "localhost:3001".parse().unwrap());
        h.insert("origin", "https://evil.example".parse().unwrap());
        assert!(!same_origin(&h));
        h.insert("origin", "http://localhost:3001".parse().unwrap());
        assert!(same_origin(&h));
    }
}
