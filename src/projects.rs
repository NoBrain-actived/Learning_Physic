//! Validated scene library. Reopening never invokes an AI provider.
use axum::{
    Json, Router,
    extract::Path as RoutePath,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    io::Read,
    path::{Path, PathBuf},
};
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    version: u32,
    id: String,
    created_at: u128,
    problem: String,
    provider: String,
    fingerprint: String,
    response: Value,
}
const MAX_PROJECT_BYTES: u64 = 250_000;
const MAX_PROJECTS: usize = 200;
fn root() -> PathBuf {
    PathBuf::from("projects")
}
fn path(id: &str) -> Option<PathBuf> {
    if crate::tasks::valid_id(id) {
        Some(root().join(format!("{id}.json")))
    } else {
        None
    }
}
pub fn fingerprint(config: &crate::config::AiConfig, provider: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    (
        "scene-contract-v4-strict-planar",
        provider,
        &config.base_url,
        &config.model,
    )
        .hash(&mut hash);
    if provider == "api" && crate::pipeline::enabled() {
        for slot in ["ANALYZE", "GENERATE", "REVIEW"] {
            for suffix in ["BASE_URL", "MODEL", "API_MODE", "REASONING_EFFORT"] {
                std::env::var(format!("{slot}_{suffix}"))
                    .unwrap_or_default()
                    .hash(&mut hash);
            }
        }
    }
    format!("{:016x}", hash.finish())
}
async fn read(path: &Path) -> Option<Saved> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let meta = std::fs::symlink_metadata(&path).ok()?;
        if !meta.file_type().is_file() || meta.len() > MAX_PROJECT_BYTES {
            return None;
        }
        let file = std::fs::File::open(&path).ok()?;
        let meta = file.metadata().ok()?;
        if !meta.is_file() || meta.len() > MAX_PROJECT_BYTES {
            return None;
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        file.take(MAX_PROJECT_BYTES + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() as u64 > MAX_PROJECT_BYTES {
            return None;
        }
        let saved: Saved = serde_json::from_slice(&bytes).ok()?;
        let expected_id = path.file_stem()?.to_str()?;
        if saved.version != 2 || saved.id != expected_id {
            return None;
        }
        let checked = crate::scene::validate_response(saved.response.clone()).ok()?;
        crate::simulation::validate_project(&checked, &saved.problem).ok()?;
        Some(saved)
    })
    .await
    .ok()
    .flatten()
}
async fn recent_project_paths(directory: &Path, limit: usize) -> Vec<PathBuf> {
    if limit == 0 {
        return Vec::new();
    }
    let mut latest = BinaryHeap::with_capacity(limit + 1);
    if let Ok(mut dir) = tokio::fs::read_dir(directory).await {
        while let Ok(Some(file)) = dir.next_entry().await {
            let path = file.path();
            if !file.file_type().await.is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "json") {
                continue;
            }
            let timestamp = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .and_then(|id| id.split_once('-'))
                .and_then(|(timestamp, _)| timestamp.parse::<u128>().ok())
                .unwrap_or_default();
            latest.push(Reverse((timestamp, path)));
            if latest.len() > limit {
                latest.pop();
            }
        }
    }
    latest.into_iter().map(|Reverse((_, path))| path).collect()
}
async fn recent() -> Vec<Saved> {
    let mut entries = Vec::new();
    for path in recent_project_paths(&root(), MAX_PROJECTS).await {
        if let Some(saved) = read(&path).await {
            entries.push(saved);
        }
    }
    entries.sort_by_key(|s| std::cmp::Reverse(s.created_at));
    entries
}
fn response(saved: &Saved, cached: bool) -> Value {
    let mut v = saved.response.clone();
    v["source"] = json!("saved");
    v["projectId"] = json!(saved.id);
    v["problem"] = json!(saved.problem);
    v["cached"] = json!(cached);
    v
}
pub async fn cached(problem: &str, provider: &str, fingerprint: &str) -> Option<Value> {
    recent()
        .await
        .into_iter()
        .find(|s| s.problem == problem && s.provider == provider && s.fingerprint == fingerprint)
        .map(|s| response(&s, true))
}
pub async fn save(
    value: &Value,
    problem: &str,
    provider: &str,
    fingerprint: &str,
) -> Result<String, String> {
    let validated = crate::scene::validate_response(value.clone())?;
    crate::simulation::validate_project(&validated, problem)?;
    let mut clean = serde_json::to_value(validated).map_err(|_| "Không mã hóa được project.")?;
    if let Some(model) = value.get("providerModel").and_then(Value::as_str) {
        clean["providerModel"] = json!(model);
    }
    let id = crate::tasks::new_id();
    let created_at = id
        .split('-')
        .next()
        .and_then(|v| v.parse().ok())
        .unwrap_or_default();
    let saved = Saved {
        version: 2,
        id: id.clone(),
        created_at,
        problem: problem.into(),
        provider: provider.into(),
        fingerprint: fingerprint.into(),
        response: clean,
    };
    let bytes = serde_json::to_vec_pretty(&saved).map_err(|_| "Không mã hóa được project.")?;
    if bytes.len() as u64 > MAX_PROJECT_BYTES {
        return Err("Project quá lớn.".into());
    }
    tokio::fs::create_dir_all(root())
        .await
        .map_err(|_| "Không tạo được thư viện project.")?;
    let final_path = path(&id).unwrap();
    let temp = root().join(format!(".{id}-{}.pending", crate::tasks::new_id()));
    let write = async {
        use tokio::io::AsyncWriteExt;
        let mut file = tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .await?;
        file.write_all(&bytes).await?;
        file.sync_all().await?;
        drop(file);
        tokio::fs::rename(&temp, &final_path).await
    }
    .await;
    if write.is_err() {
        let _ = tokio::fs::remove_file(&temp).await;
        return Err("Không ghi được project một cách an toàn.".into());
    }
    Ok(id)
}
pub fn routes() -> Router<crate::api::AppState> {
    Router::new()
        .route("/api/projects", get(list).post(import))
        .route("/api/projects/{id}", get(open))
}
async fn list() -> Json<Value> {
    Json(json!(recent().await.into_iter().map(|s|json!({"id":s.id,"title":s.response["title"],"createdAt":s.created_at,"problem":s.problem,"kind":"scene"})).collect::<Vec<_>>()))
}
async fn open(RoutePath(id): RoutePath<String>) -> Response {
    if let Some(p) = path(&id) {
        if let Some(s) = read(&p).await {
            return Json(response(&s, false)).into_response();
        }
    }
    (
        StatusCode::NOT_FOUND,
        Json(json!({"error":"Không tìm thấy project hợp lệ."})),
    )
        .into_response()
}
#[derive(Deserialize)]
struct Import {
    response: Value,
    #[serde(default)]
    problem: String,
}
async fn import(headers: axum::http::HeaderMap, Json(input): Json<Import>) -> Response {
    if input
        .response
        .pointer("/scene/dimension")
        .and_then(Value::as_str)
        == Some("3d")
    {
        return crate::blender::import_project(input.response, &input.problem, headers).await;
    }
    if input.problem.chars().count() > 6000 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error":"Đề bài quá dài."})),
        )
            .into_response();
    }
    match save(&input.response, &input.problem, "import", "").await {
        Ok(id) => open(RoutePath(id)).await,
        Err(message) => (StatusCode::BAD_REQUEST, Json(json!({"error":message}))).into_response(),
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn project_index_selection_reads_only_the_newest_bounded_files() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["100-0.json", "200-0.json", "300-0.json", "400-0.json"] {
            tokio::fs::write(dir.path().join(name), "{}").await.unwrap();
        }
        tokio::fs::create_dir(dir.path().join("500-0.json"))
            .await
            .unwrap();
        let mut ids = super::recent_project_paths(dir.path(), 2)
            .await
            .into_iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        ids.sort();
        assert_eq!(ids, ["300-0.json", "400-0.json"]);
        assert!(super::recent_project_paths(dir.path(), 0).await.is_empty());
    }
}
