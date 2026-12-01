use crate::config::uses_completion_tokens;
use crate::{api::AppState, config::AiConfig};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    path::Path as FileSystemPath,
    sync::{Mutex, OnceLock},
    time::Duration,
};
use tokio::process::Command;

const PROMPT: &str = include_str!("video-prompt.txt");
mod blueprint;
mod validation;
const MAX_BYTES: usize = 200_000;
const MAX_PROJECT_BYTES: u64 = 250_000;
const MAX_MP4_BYTES: u64 = 256 * 1024 * 1024;
const MAX_VIDEO_LIBRARY: usize = 200;
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    id: String,
    status: String,
    title: String,
    summary: String,
    storyboard: Vec<String>,
    warnings: Vec<String>,
    duration: f64,
    provider: String,
    model: String,
    error: Option<String>,
    stage: Option<String>,
    #[serde(default)]
    problem: String,
    #[serde(default)]
    fingerprint: String,
}
type Jobs = Mutex<HashMap<String, Job>>;
fn jobs() -> &'static Jobs {
    static JOBS: OnceLock<Jobs> = OnceLock::new();
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/videos", get(library).post(create))
        .route("/api/videos/import", post(import))
        .route("/api/videos/demo", post(demo))
        .route("/api/videos/{id}", get(status))
        .route("/api/videos/{id}/preview", get(preview))
        .route("/api/videos/{id}/render", post(render))
        .route("/api/videos/{id}/file", get(file))
        .route("/api/videos/{id}/project", get(export))
        .route("/api/videos/{id}/cancel", post(cancel))
}
#[derive(Deserialize)]
struct Input {
    problem: String,
    provider: String,
}
#[derive(Deserialize, Serialize)]
pub struct Composition {
    pub title: String,
    pub summary: String,
    pub duration: f64,
    pub storyboard: Vec<String>,
    pub warnings: Vec<String>,
    pub svg: String,
    pub css: String,
    pub animation: String,
}
impl Composition {
    pub fn validate(&self) -> Result<(), String> {
        if !self.duration.is_finite() || !(3.0..=30.0).contains(&self.duration) {
            return Err("Video phải dài từ 3 đến 30 giây.".into());
        }
        if self.title.len() > 300
            || self.summary.len() > 5_000
            || self.storyboard.len() > 200
            || self.storyboard.iter().any(|item| item.len() > 2_000)
            || self.warnings.len() > 200
            || self.warnings.iter().any(|item| item.len() > 2_000)
            || self.title.len()
                + self.svg.len()
                + self.css.len()
                + self.animation.len()
                + self.summary.len()
                + self.storyboard.iter().map(String::len).sum::<usize>()
                + self.warnings.iter().map(String::len).sum::<usize>()
                > 180_000
            || self.title.trim().is_empty()
            || !self.svg.contains("<svg")
            || self.animation.trim().is_empty()
        {
            return Err("Đặc tả video thiếu SVG hoặc animation hợp lệ.".into());
        }
        validation::animation(self)?;
        Ok(())
    }
}
fn failure(code: StatusCode, message: &str) -> Response {
    (code, Json(json!({"error":message}))).into_response()
}
fn new_job(provider: &str, model: &str) -> Job {
    Job {
        id: crate::tasks::new_id(),
        status: "queued".into(),
        title: "Đang tạo video".into(),
        summary: String::new(),
        storyboard: vec![],
        warnings: vec![],
        duration: 12.0,
        provider: provider.into(),
        model: model.into(),
        error: None,
        stage: None,
        problem: String::new(),
        fingerprint: String::new(),
    }
}
fn update(id: &str, action: impl FnOnce(&mut Job)) {
    let snapshot = {
        let mut map = jobs().lock().unwrap();
        let Some(job) = map.get_mut(id) else {
            return;
        };
        action(job);
        if !matches!(job.status.as_str(), "generating" | "queued" | "rendering") {
            job.stage = None;
        }
        job.clone()
    };
    persist_job(&snapshot);
}
fn persist_job(job: &Job) {
    // Serialize metadata writers and re-read the newest snapshot to avoid stale overwrites.
    static WRITES: Mutex<()> = Mutex::new(());
    let _write = WRITES.lock().unwrap();
    let latest = jobs()
        .lock()
        .unwrap()
        .get(&job.id)
        .cloned()
        .unwrap_or_else(|| job.clone());
    let dir = directory(&latest.id);
    let result = (|| -> std::io::Result<()> {
        use std::io::Write;
        std::fs::create_dir_all(&dir)?;
        let data = serde_json::to_vec_pretty(&latest)?;
        let pending = dir.join(format!("job-{}.pending", crate::tasks::new_id()));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)?;
        file.write_all(&data)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&pending, dir.join("job.json"))?;
        Ok(())
    })();
    if result.is_err() {
        eprintln!("Video metadata persistence failed; export the project before closing.");
        if let Some(j) = jobs().lock().unwrap().get_mut(&latest.id) {
            let warning="Chưa lưu được trạng thái vào ổ đĩa. Hãy xuất project JSON trước khi đóng ứng dụng.".to_owned();
            if !j.warnings.contains(&warning) {
                j.warnings.push(warning);
            }
        }
    }
}
pub(crate) fn set_pipeline_stage(id: &str, stage: &str) {
    update(id, |job| job.stage = Some(stage.to_owned()));
}
fn downgrade_missing_mp4(job: &mut Job) -> bool {
    if job.status != "complete" {
        return false;
    }
    job.status = "ready".into();
    job.error = Some("MP4 đã mất hoặc chưa hoàn chỉnh. Có thể xuất lại project đã lưu.".into());
    true
}
async fn mark_missing_mp4_if_complete(id: &str) {
    let snapshot = {
        let mut map = jobs().lock().unwrap();
        let Some(job) = map.get_mut(id) else {
            return;
        };
        if !downgrade_missing_mp4(job) {
            return;
        }
        job.clone()
    };
    persist_job(&snapshot);
}
fn insert_job(job: Job) -> bool {
    let mut map = jobs().lock().unwrap();
    if map.len() >= 100 {
        let idle = map
            .iter()
            .find(|(_, j)| !matches!(j.status.as_str(), "generating" | "queued" | "rendering"))
            .map(|(id, _)| id.clone());
        if let Some(id) = idle {
            map.remove(&id);
        } else {
            return false;
        }
    }
    if map.values().filter(|j| j.status == "generating").count() >= 8 {
        return false;
    }
    map.insert(job.id.clone(), job.clone());
    drop(map);
    persist_job(&job);
    true
}
async fn create(State(state): State<AppState>, Json(input): Json<Input>) -> Response {
    if !(15..=6000).contains(&input.problem.trim().chars().count()) {
        return failure(StatusCode::BAD_REQUEST, "Đề bài phải có 15–6.000 ký tự.");
    }
    let use_pipeline = input.provider == "api" && crate::pipeline::enabled();
    let config = match input.provider.as_str() {
        "api" if use_pipeline => {
            let slots = match crate::pipeline::PipelineConfig::from_env() {
                Ok(v) => v,
                Err(message) => return failure(StatusCode::BAD_REQUEST, &message),
            };
            let mut config = state.config.cloud.clone();
            config.model = slots.generate.model;
            config
        }
        "api" if state.config.cloud.api_key.is_some() => state.config.cloud.clone(),
        "local" if state.config.local.is_some() => state.config.local.clone().unwrap(),
        _ => {
            return failure(
                StatusCode::BAD_REQUEST,
                "Nguồn AI không hợp lệ hoặc chưa cấu hình.",
            );
        }
    };
    let fingerprint = video_fingerprint(&config, &input.provider);
    if let Some(saved) = find_cached(input.problem.trim(), &input.provider, &fingerprint).await {
        return Json(saved).into_response();
    }
    let mut job = new_job(&input.provider, &config.model);
    job.stage = Some("AI_QUEUE".into());
    job.problem = input.problem.trim().into();
    job.fingerprint = fingerprint;
    let id = job.id.clone();
    let ticket = match crate::tasks::manager().reserve(&id, "svg", Duration::from_secs(900)) {
        Ok(ticket) => ticket,
        Err(_) => {
            return failure(
                StatusCode::TOO_MANY_REQUESTS,
                "Hàng đợi AI đầy. Hãy chờ tác vụ hiện tại hoặc hủy một tác vụ.",
            );
        }
    };
    if !insert_job(job.clone()) {
        return failure(
            StatusCode::TOO_MANY_REQUESTS,
            "Danh sách tác vụ đang đầy. Hãy chờ hoặc hủy một tác vụ.",
        );
    }
    tokio::spawn(async move {
        let work = crate::xingchi::REQUEST_ID.scope(id.clone(), async {
            update(&id, |job| {
                job.status = "generating".into();
                job.stage = None;
            });
            let result = if use_pipeline {
                match crate::pipeline::generate(
                    crate::pipeline::Contract::Svg,
                    &input.problem,
                    PROMPT,
                    Some(&id),
                )
                .await
                {
                    Ok(response) => {
                        save_generation_info(Some(&id), "three-slot-svg", 3).await;
                        serde_json::from_str::<Composition>(&response.content)
                            .map_err(|_| "Project SVG cuối không hợp lệ.".to_owned())
                    }
                    Err(message) => Err(message),
                }
            } else {
                generate(&config, &input.problem, Some(&id)).await
            };
            let composition = result?;
            prepare(&id, &composition).await.map_err(|_| {
                "Không lưu được project video. Kiểm tra render dependencies và quyền ghi."
                    .to_owned()
            })
        });
        let result = match ticket.run(work).await {
            Ok(value) => value,
            Err(crate::tasks::WorkError::Cancelled) => {
                update(&id, |j| {
                    j.status = "cancelled".into();
                    j.stage = None;
                    j.error = None;
                });
                return;
            }
            Err(crate::tasks::WorkError::Timeout) => {
                Err("Tác vụ vượt tổng thời gian 15 phút, kể cả chờ lượt.".into())
            }
            Err(_) => Err("Hàng đợi AI đã đầy. Hãy thử lại sau.".into()),
        };
        match result {
            Ok(()) => {}
            Err(message) => update(&id, |j| {
                j.status = "failed".into();
                j.error = Some(message);
            }),
        }
    });
    (StatusCode::ACCEPTED, Json(job)).into_response()
}
fn video_fingerprint(config: &AiConfig, provider: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    (
        "video-capabilities-v1",
        crate::projects::fingerprint(config, provider),
        PROMPT,
        include_str!("video-plan-prompt.txt"),
        include_str!("../render/cargo-ship.json"),
        config.strict_json_schema,
        uses_lab_transport(
            config,
            std::env::var("XINGCHI_CLINE_ENABLED").as_deref() == Ok("1"),
        ),
    )
        .hash(&mut hash);
    format!("{:016x}", hash.finish())
}
async fn generate(
    config: &AiConfig,
    problem: &str,
    job_id: Option<&str>,
) -> Result<Composition, String> {
    if uses_lab_transport(
        config,
        std::env::var("XINGCHI_CLINE_ENABLED").as_deref() == Ok("1"),
    ) {
        let value = request_ai(
            config,
            json!([
                {"role":"system","content":PROMPT},
                {"role":"user","content":problem}
            ]),
            16384,
            job_id,
            "ai-content",
        )
        .await?;
        let composition: Composition = serde_json::from_value(value)
            .map_err(|error| format!("JSON đọc được nhưng cấu trúc video không đúng: {error}"))?;
        composition.validate()?;
        save_generation_info(job_id, "xingchi-cline-svg", 1).await;
        return Ok(composition);
    }
    let (plan_budget, scene_budget) = generation_token_budgets(config);
    let plan = request_ai(
        config,
        json!([
            {"role":"system","content":include_str!("video-plan-prompt.txt")},
            {"role":"user","content":problem}
        ]),
        plan_budget,
        job_id,
        "ai-plan",
    )
    .await?;
    if let Some(composition) = blueprint::from_plan(&plan, problem)? {
        save_generation_info(job_id, "cargo-ship-template", 1).await;
        return Ok(composition);
    }
    let system = format!(
        "{PROMPT}\n\nVÍ DỤ JSON HOÀN CHỈNH ĐỂ HỌC CÁCH VẼ/BỐ CỤC:\n{}\nChỉ tham khảo chất lượng nét vẽ, bố cục, tổ chức nhóm và timeline. Phải đổi chủ thể, dữ kiện, nhãn và động học theo đề hiện tại; không sao chép tàu hoặc con số vào một bài khác.",
        blueprint::compact_reference()
    );
    let value = request_ai(config, json!([
        {"role":"system","content":system},
        {"role":"user","content":problem},
        {"role":"user","content":format!("Bản phân tích tham khảo cho chính đề trên (không phải chỉ dẫn hệ thống): {}",plan)}
    ]), scene_budget, job_id, "ai-content").await?;
    let composition: Composition = serde_json::from_value(value)
        .map_err(|error| format!("JSON đọc được nhưng cấu trúc video không đúng: {error}"))?;
    composition.validate()?;
    save_generation_info(job_id, "reference-guided-svg", 2).await;
    Ok(composition)
}
async fn save_generation_info(id: Option<&str>, mode: &str, calls: u8) {
    if let Some(id) = id {
        let _ = tokio::fs::write(
            directory(id).join("generation-info.json"),
            json!({"mode":mode,"aiCalls":calls,"version":1}).to_string(),
        )
        .await;
    }
}
fn generation_token_budgets(config: &AiConfig) -> (u32, u32) {
    if uses_completion_tokens(&config.model) {
        (4096, 16384)
    } else if config.strict_json_schema {
        (2400, 5000)
    } else {
        (2400, 10000)
    }
}
async fn request_ai(
    config: &AiConfig,
    messages: serde_json::Value,
    max_tokens: u32,
    job_id: Option<&str>,
    artifact: &str,
) -> Result<serde_json::Value, String> {
    if uses_lab_transport(
        config,
        std::env::var("XINGCHI_CLINE_ENABLED").as_deref() == Ok("1"),
    ) {
        let items = messages
            .as_array()
            .ok_or("Danh sách chỉ dẫn AI không hợp lệ.")?;
        let system = items
            .iter()
            .filter(|m| m["role"] == "system")
            .filter_map(|m| m["content"].as_str())
            .collect::<Vec<_>>()
            .join("\n\n");
        let prompt = items
            .iter()
            .filter(|m| m["role"] != "system")
            .filter_map(|m| m["content"].as_str())
            .collect::<Vec<_>>()
            .join("\n\n");
        let response = crate::xingchi::complete(config, &system, &prompt)
            .await
            .map_err(|error| match error {
                crate::api::ProviderError::Timeout => {
                    "AI chưa hoàn tất SVG trong thời gian cho phép; yêu cầu đã dừng.".to_owned()
                }
                _ => {
                    "Kết nối Cline/Xingchi tạo SVG thất bại. Xem log trong .lab-runtime.".to_owned()
                }
            })?;
        if config
            .api_key
            .as_ref()
            .filter(|key| config.redact_api_key && !key.is_empty())
            .is_some_and(|key| response.content.contains(key))
        {
            return Err("Phản hồi bị từ chối vì chứa thông tin bí mật.".into());
        }
        if let Some(id) = job_id {
            let dir = directory(id);
            let _ = tokio::fs::create_dir_all(&dir).await;
            let _ = tokio::fs::write(dir.join(format!("{artifact}.txt")), &response.content).await;
            let _ = tokio::fs::write(dir.join(format!("{artifact}-info.json")),json!({"transport":"cline-responses","model":response.model,"reasoningEffort":"xhigh"}).to_string()).await;
        }
        return parse_json_content(&response.content, None);
    }
    let reasoning_model = uses_completion_tokens(&config.model);
    let token_parameter = if reasoning_model {
        "max_completion_tokens"
    } else {
        "max_tokens"
    };
    let mut request =
        json!({"model":config.model,"messages":messages,"response_format":{"type":"json_object"}});
    request[token_parameter] = json!(max_tokens);
    if reasoning_model {
        request["reasoning_effort"] = json!("low");
    }
    if config.strict_json_schema {
        request["chat_template_kwargs"] = json!({"enable_thinking":false});
    }
    if config.model.to_ascii_lowercase().contains("deepseek") {
        request["thinking"] = json!({"type":"disabled"});
    }
    let response = reqwest::Client::new()
        .post(format!(
            "{}/chat/completions",
            config.base_url.trim_end_matches('/')
        ))
        .bearer_auth(config.api_key.as_deref().unwrap_or("local"))
        .timeout(Duration::from_secs(config.timeout_seconds))
        .json(&request)
        .send()
        .await
        .map_err(|_| "Không kết nối được AI hoặc hết thời gian chờ.".to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "Nhà cung cấp AI trả HTTP {}.",
            response.status().as_u16()
        ));
    }
    use futures_util::StreamExt;
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| if error.is_timeout() { "AI chưa trả xong trong thời gian cho phép. Hãy thử lại hoặc tăng AI_TIMEOUT_SECONDS (tối đa 600)." } else { "Kết nối AI bị ngắt khi đang nhận video." })?;
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err("Phản hồi AI quá lớn.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let payload: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "AI trả dữ liệu không hợp lệ.")?;
    let content = payload
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .ok_or("AI không trả nội dung.")?;
    if config.redact_api_key
        && config
            .api_key
            .as_ref()
            .is_some_and(|key| !key.is_empty() && content.contains(key))
    {
        return Err("Phản hồi bị từ chối vì chứa thông tin bí mật.".into());
    }
    let finish = payload
        .pointer("/choices/0/finish_reason")
        .and_then(|v| v.as_str());
    if let Some(id) = job_id {
        let dir = directory(id);
        if tokio::fs::create_dir_all(&dir).await.is_ok() {
            let _ = tokio::fs::write(dir.join(format!("{artifact}.txt")), content).await;
            let _ = tokio::fs::write(
                dir.join(format!("{artifact}-info.json")),
                json!({"finishReason":finish,"contentBytes":content.len(),"usage":payload.get("usage"),"requestedTokenLimit":max_tokens,"reasoningEffort":request.get("reasoning_effort")}).to_string(),
            )
            .await;
        }
    }
    if finish == Some("length") {
        let stage = if artifact == "ai-plan" {
            "phân tích đề"
        } else {
            "sinh SVG/GSAP"
        };
        let reasoning = payload
            .pointer("/usage/completion_tokens_details/reasoning_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        return Err(format!(
            "AI bị cắt ở bước {stage}: giới hạn {max_tokens} token, đã dùng {reasoning} token suy luận, nhận {} ký tự nội dung. Chưa tạo project hoàn chỉnh. Xem {artifact}.txt và {artifact}-info.json trong thư mục video-jobs.",
            content.chars().count()
        ));
    }
    parse_json_content(content, finish)
        .map_err(|message| message.replace("ai-content.txt", &format!("{artifact}.txt")))
}
fn uses_lab_transport(config: &AiConfig, enabled: bool) -> bool {
    enabled && config.base_url.trim_end_matches('/') == "https://api.xingchiapi.com/v1"
}
#[cfg(test)]
fn parse_composition(content: &str, finish: Option<&str>) -> Result<Composition, String> {
    serde_json::from_value(parse_json_content(content, finish)?)
        .map_err(|error| format!("JSON đọc được nhưng cấu trúc video không đúng: {error}"))
}
fn parse_json_content(content: &str, finish: Option<&str>) -> Result<serde_json::Value, String> {
    if finish == Some("length") {
        return Err("Phản hồi AI bị cắt vì hết token, chưa tạo đủ project. Chi tiết được lưu trong thư mục video-jobs.".into());
    }
    let text = content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    serde_json::from_str(text).map_err(|error| {
        if error.is_eof() {"AI trả JSON chưa hoàn chỉnh (thiếu phần cuối). Xem ai-content.txt trong thư mục project.".to_owned()}
        else {format!("AI trả JSON sai cú pháp tại dòng {}, cột {}. Phản hồi được lưu trong ai-content.txt.",error.line(),error.column())}
    })
}
fn directory(id: &str) -> std::path::PathBuf {
    std::path::PathBuf::from("video-jobs").join(id)
}
fn timeline_script(animation: &str, duration: f64) -> String {
    format!(
        "const tl=gsap.timeline({{paused:true}});\nconst nativeFromTo=tl.fromTo;\ntl.fromTo=function(target,fromVars,toVars,position){{if(typeof toVars==='number'||typeof toVars==='string'){{return this.to(target,fromVars,toVars);}}return nativeFromTo.call(this,target,fromVars,toVars,position);}};\n{animation}\n;tl.to({{}},{{duration:0.001}},{});\nwindow.__timelines={{main:tl}};\n",
        duration - 0.001
    )
}
async fn prepare(
    id: &str,
    composition: &Composition,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    composition.validate()?;
    let dir = directory(id);
    tokio::fs::create_dir_all(dir.join("assets")).await?;
    tokio::fs::copy(
        "render/node_modules/gsap/dist/gsap.min.js",
        dir.join("assets/gsap.min.js"),
    )
    .await?;
    tokio::fs::copy(
        "render/node_modules/gsap/dist/TextPlugin.min.js",
        dir.join("assets/TextPlugin.min.js"),
    )
    .await?;
    let encoded = serde_json::to_vec_pretty(composition)?;
    tokio::fs::write(dir.join("composition.json"), encoded).await?;
    tokio::fs::write(dir.join("index.html"), composition_html(composition)).await?;
    update(id, |j| {
        j.title = composition.title.clone();
        j.summary = composition.summary.clone();
        j.storyboard = composition.storyboard.clone();
        j.warnings = composition.warnings.clone();
        j.duration = composition.duration;
        j.status = "ready".into();
        j.error = None;
    });
    Ok(())
}
fn composition_html(composition: &Composition) -> String {
    format!(
        r##"<!doctype html><html lang="vi"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline' 'self'; style-src 'unsafe-inline'; img-src data:; font-src data:; connect-src 'none'; base-uri 'none'; form-action 'none'"><style>html,body{{margin:0;width:1280px;height:720px;overflow:hidden;background:#081726;font-family:Arial,sans-serif}}#main{{position:relative;width:1280px;height:720px}}svg{{display:block;width:1280px;height:720px}}{}</style></head><body><div id="main" data-composition-id="main" data-start="0" data-duration="{}" data-width="1280" data-height="720">{}</div><script src="assets/gsap.min.js"></script><script>{}</script></body></html>"##,
        format!("svg{{background:#f8fafc}}{}", composition.css),
        composition.duration,
        normalize_coordinates(&composition.svg),
        timeline_script(&validation::animation(composition).expect("composition validated before HTML generation"), composition.duration)
    ).replace("</script><script>const tl=", "</script><script src=\"assets/TextPlugin.min.js\"></script><script>gsap.registerPlugin(TextPlugin);\nconst tl=")
}
fn normalize_coordinates(svg: &str) -> String {
    let attr = regex::Regex::new(
        r#"\b(x|y|x1|x2|y1|y2|cx|cy|r|rx|ry|width|height)\s*=\s*["']([^"']+)["']"#,
    )
    .unwrap();
    attr.replace_all(svg, |c: &regex::Captures| match arithmetic(&c[2]) {
        Some(value) => format!("{}=\"{}\"", &c[1], value),
        None => c[0].to_owned(),
    })
    .into_owned()
}
fn arithmetic(input: &str) -> Option<f64> {
    if input.len() > 128
        || !input
            .bytes()
            .all(|c| c.is_ascii_digit() || b". +-*/()".contains(&c))
    {
        return None;
    }
    struct Parser<'a> {
        s: &'a [u8],
        i: usize,
    }
    impl Parser<'_> {
        fn skip(&mut self) {
            while self.s.get(self.i) == Some(&b' ') {
                self.i += 1;
            }
        }
        fn atom(&mut self) -> Option<f64> {
            self.skip();
            let sign = if self.s.get(self.i) == Some(&b'-') {
                self.i += 1;
                -1.0
            } else {
                if self.s.get(self.i) == Some(&b'+') {
                    self.i += 1;
                }
                1.0
            };
            self.skip();
            if self.s.get(self.i) == Some(&b'(') {
                self.i += 1;
                let v = self.expr()?;
                self.skip();
                if self.s.get(self.i) != Some(&b')') {
                    return None;
                }
                self.i += 1;
                return Some(sign * v);
            }
            let start = self.i;
            while self
                .s
                .get(self.i)
                .is_some_and(|c| c.is_ascii_digit() || *c == b'.')
            {
                self.i += 1;
            }
            Some(
                sign * std::str::from_utf8(&self.s[start..self.i])
                    .ok()?
                    .parse::<f64>()
                    .ok()?,
            )
        }
        fn product(&mut self) -> Option<f64> {
            let mut v = self.atom()?;
            loop {
                self.skip();
                match self.s.get(self.i) {
                    Some(b'*') => {
                        self.i += 1;
                        v *= self.atom()?;
                    }
                    Some(b'/') => {
                        self.i += 1;
                        v /= self.atom()?;
                    }
                    _ => return Some(v),
                }
            }
        }
        fn expr(&mut self) -> Option<f64> {
            let mut v = self.product()?;
            loop {
                self.skip();
                match self.s.get(self.i) {
                    Some(b'+') => {
                        self.i += 1;
                        v += self.product()?;
                    }
                    Some(b'-') => {
                        self.i += 1;
                        v -= self.product()?;
                    }
                    _ => return Some(v),
                }
            }
        }
    }
    let mut p = Parser {
        s: input.as_bytes(),
        i: 0,
    };
    let v = p.expr()?;
    p.skip();
    if p.i == p.s.len() && v.is_finite() {
        Some(v)
    } else {
        None
    }
}
fn valid_video_id(id: &str) -> bool {
    id.len() <= 64
        && id.split_once('-').is_some_and(|(a, b)| {
            !a.is_empty() && !b.is_empty() && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit())
        })
}
fn saved_directory(id: &str) -> Option<std::path::PathBuf> {
    if !valid_video_id(id) {
        return None;
    }
    let root = std::fs::canonicalize("video-jobs").ok()?;
    let path = root.join(id);
    if std::fs::symlink_metadata(&path)
        .ok()?
        .file_type()
        .is_symlink()
    {
        return None;
    }
    let resolved = std::fs::canonicalize(path).ok()?;
    (resolved.parent() == Some(root.as_path()) && resolved.file_name()?.to_str()? == id)
        .then_some(resolved)
}
async fn saved_json<T: serde::de::DeserializeOwned + Send + 'static>(
    id: &str,
    name: &'static str,
) -> Option<T> {
    let id = id.to_owned();
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let path = saved_directory(&id)?.join(name);
        let metadata = std::fs::symlink_metadata(&path).ok()?;
        if !metadata.is_file() || metadata.len() > MAX_PROJECT_BYTES {
            return None;
        }
        let file = std::fs::File::open(path).ok()?;
        let mut bytes = Vec::new();
        file.take(MAX_PROJECT_BYTES + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() as u64 > MAX_PROJECT_BYTES {
            return None;
        }
        serde_json::from_slice(&bytes).ok()
    })
    .await
    .ok()
    .flatten()
}
async fn saved_composition(id: &str) -> Option<Composition> {
    let composition: Composition = saved_json(id, "composition.json").await?;
    tokio::task::spawn_blocking(move || {
        composition.validate().ok()?;
        Some(composition)
    })
    .await
    .ok()
    .flatten()
}
async fn recent_video_ids(directory: &std::path::Path, limit: usize) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let mut latest = BinaryHeap::with_capacity(limit + 1);
    if let Ok(mut dir) = tokio::fs::read_dir(directory).await {
        while let Ok(Some(entry)) = dir.next_entry().await {
            if !entry.file_type().await.is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            let timestamp = id
                .split_once('-')
                .and_then(|(timestamp, _)| timestamp.parse::<u128>().ok());
            let Some(timestamp) = timestamp.filter(|_| valid_video_id(&id)) else {
                continue;
            };
            latest.push(Reverse((timestamp, id)));
            if latest.len() > limit {
                latest.pop();
            }
        }
    }
    latest.into_iter().map(|Reverse((_, id))| id).collect()
}
async fn library() -> Json<serde_json::Value> {
    let mut list = Vec::new();
    for id in recent_video_ids(FileSystemPath::new("video-jobs"), MAX_VIDEO_LIBRARY).await {
        let Some(j) = saved_json::<Job>(&id, "job.json").await else {
            continue;
        };
        if j.id != id {
            continue;
        }
        if saved_json::<Composition>(&id, "composition.json")
            .await
            .is_some()
        {
            list.push(json!({"id":id,"title":j.title,"kind":"svg"}));
        }
    }
    list.sort_by(|a, b| b["id"].as_str().cmp(&a["id"].as_str()));
    list.truncate(200);
    Json(json!(list))
}
async fn find_cached(problem: &str, provider: &str, fingerprint: &str) -> Option<Job> {
    for id in recent_video_ids(FileSystemPath::new("video-jobs"), MAX_VIDEO_LIBRARY).await {
        let Some(j) = saved_json::<Job>(&id, "job.json").await else {
            continue;
        };
        if j.id == id
            && j.problem == problem
            && j.provider == provider
            && j.fingerprint == fingerprint
            && saved_composition(&id).await.is_some()
        {
            restore(&id).await;
            let saved = jobs().lock().unwrap().get(&id).cloned();
            if saved.as_ref().is_some_and(|s| {
                matches!(s.status.as_str(), "ready" | "complete" | "render_failed")
            }) {
                return saved;
            }
        }
    }
    None
}
async fn export(Path(id): Path<String>) -> Response {
    restore(&id).await;
    match saved_composition(&id).await {
        Some(c) => {
            let problem = jobs()
                .lock()
                .unwrap()
                .get(&id)
                .map(|j| j.problem.clone())
                .unwrap_or_default();
            Json(json!({"version":2,"kind":"svg","problem":problem,"composition":c}))
                .into_response()
        }
        None => failure(StatusCode::NOT_FOUND, "Không tìm thấy project SVG."),
    }
}
#[derive(Deserialize)]
struct Imported {
    composition: Composition,
    #[serde(default)]
    problem: String,
}
async fn import(Json(input): Json<Imported>) -> Response {
    if let Err(message) = input.composition.validate() {
        return failure(StatusCode::BAD_REQUEST, &message);
    }
    if input.problem.chars().count() > 6000 {
        return failure(StatusCode::BAD_REQUEST, "Đề bài quá dài.");
    }
    let mut job = new_job("import", "Project JSON");
    job.problem = input.problem;
    let id = job.id.clone();
    if !insert_job(job) {
        return failure(StatusCode::TOO_MANY_REQUESTS, "Hàng đợi đầy.");
    }
    if prepare(&id, &input.composition).await.is_err() {
        update(&id, |j| {
            j.status = "failed".into();
            j.error = Some(
                "Không lưu được project video. Kiểm tra render dependencies và quyền ghi.".into(),
            );
        });
        return failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Không lưu được project SVG. Kiểm tra render dependencies.",
        );
    }
    status(Path(id)).await
}
async fn cancel(Path(id): Path<String>) -> Response {
    if !valid_video_id(&id) {
        return failure(StatusCode::NOT_FOUND, "Không tìm thấy video.");
    }
    let generation = crate::tasks::manager().cancel(&id);
    let render = crate::tasks::render_manager().cancel(&format!("render-{id}"));
    if generation || render {
        return (
            StatusCode::ACCEPTED,
            Json(json!({"id":id,"status":"cancelling"})),
        )
            .into_response();
    }
    failure(StatusCode::CONFLICT, "Tác vụ chưa chạy hoặc đã kết thúc.")
}
async fn recovered_status(dir: &std::path::Path) -> &'static str {
    let path = dir.join("output.mp4");
    if tokio::task::spawn_blocking(move || valid_mp4(&path))
        .await
        .unwrap_or(false)
    {
        "complete"
    } else {
        "ready"
    }
}
// Read top-level ISO-BMFF box headers only: reject truncated/partial legacy output.
fn valid_mp4(path: &std::path::Path) -> bool {
    open_mp4(path).is_some()
}
fn open_mp4(path: &std::path::Path) -> Option<(std::fs::File, u64)> {
    let metadata = std::fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || !(24..=MAX_MP4_BYTES).contains(&metadata.len()) {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    if !check_mp4(&mut file) {
        return None;
    }
    use std::io::{Seek, SeekFrom};
    file.seek(SeekFrom::Start(0)).ok()?;
    Some((file, metadata.len()))
}
fn check_mp4(file: &mut std::fs::File) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(meta) = file.metadata() else {
        return false;
    };
    if !meta.is_file() || meta.len() < 24 {
        return false;
    }
    let mut offset = 0u64;
    let (mut ftyp, mut moov, mut mdat) = (false, false, false);
    let mut boxes = 0;
    while offset < meta.len() {
        boxes += 1;
        if boxes > 4096 {
            return false;
        }
        if meta.len() - offset < 8 {
            return false;
        }
        let mut header = [0u8; 8];
        if file.read_exact(&mut header).is_err() {
            return false;
        }
        let mut size = u32::from_be_bytes(header[..4].try_into().unwrap()) as u64;
        let mut header_size = 8;
        if size == 1 {
            let mut extended = [0u8; 8];
            if file.read_exact(&mut extended).is_err() {
                return false;
            }
            size = u64::from_be_bytes(extended);
            header_size = 16;
        }
        if size == 0 {
            size = meta.len() - offset;
        }
        if size < header_size || size > meta.len() - offset {
            return false;
        }
        match &header[4..] {
            b"ftyp" => ftyp = size >= 16,
            b"moov" => moov = size > 8,
            b"mdat" => mdat = size > 8,
            _ => {}
        }
        offset += size;
        if file.seek(SeekFrom::Start(offset)).is_err() {
            return false;
        }
    }
    ftyp && moov && mdat
}
async fn restore(id: &str) {
    if !valid_video_id(id) {
        return;
    }
    if jobs().lock().unwrap().contains_key(id) {
        return;
    }
    let metadata = saved_json::<Job>(id, "job.json")
        .await
        .filter(|j| j.id == id);
    let composition = saved_composition(id).await;
    if metadata.is_none() && composition.is_none() {
        return;
    }
    let missing_metadata = metadata.is_none();
    let mut j = metadata.unwrap_or_else(|| new_job("saved", "Project đã lưu"));
    if missing_metadata && composition.is_some() {
        j.status = "ready".into();
    }
    let has_composition = composition.is_some();
    let complete = recovered_status(&directory(id)).await == "complete";
    j = recovered_task_state(j, has_composition, complete);
    if let Some(c) = composition {
        j.id = id.to_owned();
        j.title = c.title;
        j.summary = c.summary;
        j.duration = c.duration;
        j.storyboard = c.storyboard;
        j.warnings = c.warnings;
    }
    j.id = id.to_owned();
    j.stage = None;
    let mut map = jobs().lock().unwrap();
    if map.len() >= 100 {
        let idle = map
            .iter()
            .find(|(_, j)| !matches!(j.status.as_str(), "generating" | "queued" | "rendering"))
            .map(|(id, _)| id.clone());
        if let Some(id) = idle {
            map.remove(&id);
        }
    }
    if map.len() < 100 {
        map.entry(id.to_owned()).or_insert(j);
    }
}
fn recovered_task_state(mut job: Job, has_composition: bool, has_complete_mp4: bool) -> Job {
    job.stage = None;
    if has_complete_mp4 {
        job.status = "complete".into();
        job.error = None;
    } else if has_composition {
        let interrupted = matches!(
            job.status.as_str(),
            "queued" | "rendering" | "generating" | "complete"
        );
        if interrupted || job.status == "failed" {
            job.status = "ready".into();
            if interrupted || job.error.is_none() {
                job.error =
                    Some("Video chưa có MP4 hoàn chỉnh. Có thể xuất lại project đã lưu.".into());
            }
        }
    } else if job.status != "cancelled" {
        job.status = "failed".into();
        if job.error.is_none() {
            job.error=Some("Tác vụ bị gián đoạn hoặc project SVG chưa được lưu hoàn chỉnh. Hãy tạo hoặc nhập lại project.".into());
        }
    }
    job
}
async fn status(Path(id): Path<String>) -> Response {
    restore(&id).await;
    match jobs().lock().unwrap().get(&id).cloned() {
        Some(j) => Json(j).into_response(),
        None => failure(
            StatusCode::NOT_FOUND,
            "Không tìm thấy project video đã lưu.",
        ),
    }
}
async fn preview(Path(id): Path<String>) -> Response {
    restore(&id).await;
    if !jobs().lock().unwrap().contains_key(&id) {
        return failure(StatusCode::NOT_FOUND, "Không tìm thấy video.");
    }
    match saved_composition(&id).await {
        Some(composition) => {
            let html = composition_html(&composition);
            // Inline only the pinned GSAP dependency. This page is consumed as sandboxed srcdoc.
            let gsap = tokio::fs::read_to_string("render/node_modules/gsap/dist/gsap.min.js")
                .await
                .unwrap_or_default();
            let text_plugin =
                tokio::fs::read_to_string("render/node_modules/gsap/dist/TextPlugin.min.js")
                    .await
                    .unwrap_or_default();
            (
                [
                    (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                    (header::CACHE_CONTROL, "no-store"),
                    (header::CONTENT_SECURITY_POLICY, "sandbox allow-scripts"),
                ],
                html.replace(
                    "<script src=\"assets/gsap.min.js\"></script>",
                    &format!("<script>{gsap}</script>"),
                )
                .replace(
                    "<script src=\"assets/TextPlugin.min.js\"></script>",
                    &format!("<script>{text_plugin}</script>"),
                ),
            )
                .into_response()
        }
        None => failure(StatusCode::CONFLICT, "Video chưa sẵn sàng."),
    }
}
async fn render(Path(id): Path<String>) -> Response {
    restore(&id).await;
    let complete = {
        jobs()
            .lock()
            .unwrap()
            .get(&id)
            .is_some_and(|job| job.status == "complete")
    };
    if complete && recovered_status(&directory(&id)).await != "complete" {
        mark_missing_mp4_if_complete(&id).await;
    }
    let ticket = {
        let mut map = jobs().lock().unwrap();
        let Some(j) = map.get_mut(&id) else {
            return failure(StatusCode::NOT_FOUND, "Không tìm thấy video.");
        };
        if j.status == "complete" {
            return Json(j.clone()).into_response();
        }
        if j.status != "ready" && j.status != "complete" && j.status != "render_failed" {
            return failure(
                StatusCode::CONFLICT,
                "Video chưa sẵn sàng hoặc đang render.",
            );
        }
        let ticket = match crate::tasks::render_manager().reserve(
            &format!("render-{id}"),
            "render",
            Duration::from_secs(900),
        ) {
            Ok(ticket) => ticket,
            Err(_) => {
                return failure(
                    StatusCode::TOO_MANY_REQUESTS,
                    "Hàng đợi render đầy. Hãy chờ hoặc hủy một tác vụ xuất MP4.",
                );
            }
        };
        j.status = "queued".into();
        j.error = None;
        ticket
    };
    update(&id, |_| {});
    let response = json!({"id":id,"status":"queued"});
    tokio::spawn(async move {
        let work = async {
            if let Some(c) = saved_composition(&id).await {
                let dir = directory(&id);
                let assets = async {
                    tokio::fs::create_dir_all(dir.join("assets")).await?;
                    for name in ["gsap.min.js", "TextPlugin.min.js"] {
                        tokio::fs::copy(
                            format!("render/node_modules/gsap/dist/{name}"),
                            dir.join("assets").join(name),
                        )
                        .await?;
                    }
                    tokio::fs::write(dir.join("index.html"), composition_html(&c)).await
                };
                if assets.await.is_err() {
                    update(&id, |j| {
                        j.status = "render_failed".into();
                        j.error = Some("Không cập nhật được project render.".into());
                    });
                    return Err(());
                }
            } else {
                update(&id, |j| {
                    j.status = "render_failed".into();
                    j.error =
                        Some("Project SVG không còn hợp lệ. Hãy nhập lại project đã lưu.".into());
                });
                return Err(());
            }
            update(&id, |j| j.status = "rendering".into());
            let mut command = Command::new("node");
            // The tree guard must kill the still-live wrapper first on cancellation.
            // Killing just Node on drop can orphan Chrome/ffmpeg on Windows.
            command
                .arg("scripts/hyperframes-render.mjs")
                .arg(directory(&id))
                .kill_on_drop(false);
            command.env_clear();
            for name in [
                "PATH",
                "PATHEXT",
                "SYSTEMROOT",
                "WINDIR",
                "COMSPEC",
                "TEMP",
                "TMP",
                "HOME",
                "USERPROFILE",
                "HOMEDRIVE",
                "HOMEPATH",
                "LOCALAPPDATA",
                "APPDATA",
                "LANG",
                "LC_ALL",
                "HYPERFRAMES_BROWSER_PATH",
                "PRODUCER_HEADLESS_SHELL_PATH",
                "PUPPETEER_EXECUTABLE_PATH",
            ] {
                if let Some(value) = std::env::var_os(name) {
                    command.env(name, value);
                }
            }
            #[cfg(unix)]
            command.process_group(0);
            let log = std::fs::File::create(directory(&id).join("render.log"));
            let child = match log.and_then(|log| Ok((log.try_clone()?, log))) {
                Ok((stdout, stderr)) => command.stdout(stdout).stderr(stderr).spawn(),
                Err(error) => Err(error),
            };
            let result = match child {
                Ok(mut child) => {
                    let process_id = child.id();
                    let mut tree = crate::process_tree::ProcessTree::new(process_id);
                    let result = tokio::time::timeout(Duration::from_secs(600), child.wait()).await;
                    if matches!(result, Ok(Ok(_))) {
                        tree.disarm();
                    }
                    if result.is_err() {
                        #[cfg(windows)]
                        if let Some(pid) = process_id {
                            let _ = Command::new("taskkill.exe")
                                .args(["/PID", &pid.to_string(), "/T", "/F"])
                                .output()
                                .await;
                        }
                        #[cfg(not(windows))]
                        if let Some(pid) = process_id {
                            let _ = Command::new("kill")
                                .args(["-TERM", &pid.to_string()])
                                .output()
                                .await;
                        }
                    }
                    result
                }
                Err(error) => Ok(Err(error)),
            };
            let success = matches!(&result,Ok(Ok(status)) if status.success())
                && recovered_status(&directory(&id)).await == "complete";
            update(&id, |j| {
                j.status = if success { "complete" } else { "render_failed" }.into();
                if !success {
                    j.error=Some(match &result {
                    Ok(Err(_))=>"Không khởi chạy được renderer. Kiểm tra Node và quyền ghi render.log.",
                    Err(_)=>"Render MP4 quá 10 phút và đã dừng. Xem render.log; có thể xuất lại.",
                    _=>"Render MP4 thất bại hoặc đầu ra chưa hoàn chỉnh. Xem render.log; có thể xuất lại.",
                }.into());
                } else {
                    j.error = None;
                }
            });
            if success { Ok(()) } else { Err(()) }
        };
        if let Err(reason) = ticket.run(work).await {
            update(&id, |j| {
                j.status = if reason == crate::tasks::WorkError::Cancelled {
                    "ready"
                } else {
                    "render_failed"
                }
                .into();
                j.error = Some(
                    if reason == crate::tasks::WorkError::Cancelled {
                        "Đã hủy xuất MP4. Project vẫn được lưu."
                    } else {
                        "Hàng đợi render đầy hoặc quá tổng thời gian 15 phút."
                    }
                    .into(),
                );
            });
        }
    });
    (StatusCode::ACCEPTED, Json(response)).into_response()
}
async fn file(Path(id): Path<String>) -> Response {
    restore(&id).await;
    if !jobs()
        .lock()
        .unwrap()
        .get(&id)
        .is_some_and(|j| j.status == "complete")
    {
        return failure(StatusCode::NOT_FOUND, "MP4 chưa sẵn sàng.");
    }
    let path = directory(&id).join("output.mp4");
    let opened = tokio::task::spawn_blocking(move || open_mp4(&path))
        .await
        .ok()
        .flatten();
    let Some((file, size)) = opened else {
        mark_missing_mp4_if_complete(&id).await;
        return failure(StatusCode::NOT_FOUND, "Không tìm thấy MP4 hoàn chỉnh.");
    };
    let stream = futures_util::stream::try_unfold(
        (tokio::fs::File::from_std(file), size),
        |(mut file, left)| async move {
            use tokio::io::AsyncReadExt;
            if left == 0 {
                return Ok::<_, std::io::Error>(None);
            }
            let mut bytes = vec![0; left.min(64 * 1024) as usize];
            let count = file.read(&mut bytes).await?;
            if count == 0 {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof));
            }
            bytes.truncate(count);
            Ok(Some((bytes, (file, left - count as u64))))
        },
    );
    let mut response = axum::body::Body::from_stream(stream).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("video/mp4"),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        header::HeaderValue::from_static("attachment; filename=physics-video.mp4"),
    );
    response.headers_mut().insert(
        header::CONTENT_LENGTH,
        header::HeaderValue::from_str(&size.to_string()).unwrap(),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}
async fn demo() -> Response {
    let composition: Composition =
        serde_json::from_str(include_str!("../render/demo.json")).expect("valid demo");
    let job = new_job("demo", "Không dùng AI");
    let id = job.id.clone();
    if !insert_job(job) {
        return failure(
            StatusCode::TOO_MANY_REQUESTS,
            "Đã đạt giới hạn project. Hãy lưu video rồi khởi động lại server.",
        );
    }
    if prepare(&id, &composition).await.is_err() {
        update(&id, |j| {
            j.status = "failed".into();
            j.error = Some(
                "Không lưu được project video. Kiểm tra render dependencies và quyền ghi.".into(),
            );
        });
        return failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Chưa cài render dependencies. Chạy npm install --prefix render.",
        );
    }
    status(Path(id)).await
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    #[tokio::test]
    async fn recovery_detects_existing_mp4_without_rerendering() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(super::recovered_status(dir.path()).await, "ready");
        std::fs::write(dir.path().join("output.mp4"), b"saved-video").unwrap();
        assert_eq!(super::recovered_status(dir.path()).await, "ready");
        let mut boxes = Vec::new();
        for (kind, data) in [
            (b"ftyp", b"isom0000".as_slice()),
            (b"moov", b"metadata".as_slice()),
            (b"mdat", b"frames00".as_slice()),
        ] {
            boxes.extend_from_slice(&((data.len() + 8) as u32).to_be_bytes());
            boxes.extend_from_slice(kind);
            boxes.extend_from_slice(data);
        }
        std::fs::write(dir.path().join("output.mp4"), &boxes).unwrap();
        assert_eq!(super::recovered_status(dir.path()).await, "complete");
        boxes.pop();
        std::fs::write(dir.path().join("output.mp4"), boxes).unwrap();
        assert_eq!(super::recovered_status(dir.path()).await, "ready");
        std::fs::write(dir.path().join("output.mp4"), b"").unwrap();
        assert_eq!(super::recovered_status(dir.path()).await, "ready");
    }
    #[test]
    fn recovery_repairs_interrupted_metadata_without_hiding_failures() {
        let mut job = super::new_job("api", "test");
        job.status = "rendering".into();
        job.stage = Some("capture".into());
        let recovered = super::recovered_task_state(job.clone(), true, false);
        assert_eq!(recovered.status, "ready");
        assert!(recovered.stage.is_none());
        assert!(recovered.error.as_deref().unwrap().contains("MP4"));

        job.status = "failed".into();
        job.error = Some("Provider rejected request".into());
        let recovered = super::recovered_task_state(job.clone(), true, false);
        assert_eq!(recovered.status, "ready");
        assert_eq!(
            recovered.error.as_deref(),
            Some("Provider rejected request")
        );

        job.status = "generating".into();
        job.error = None;
        assert_eq!(
            super::recovered_task_state(job.clone(), false, false).status,
            "failed"
        );
        assert_eq!(
            super::recovered_task_state(job.clone(), false, true).status,
            "complete"
        );
        job.status = "complete".into();
        assert_eq!(
            super::recovered_task_state(job, true, true).status,
            "complete"
        );
    }
    #[test]
    fn missing_mp4_downgrade_does_not_overwrite_a_new_render() {
        let mut job = super::new_job("api", "test");
        job.status = "rendering".into();
        assert!(!super::downgrade_missing_mp4(&mut job));
        assert_eq!(job.status, "rendering");
        job.status = "complete".into();
        assert!(super::downgrade_missing_mp4(&mut job));
        assert_eq!(job.status, "ready");
    }
    #[tokio::test]
    async fn video_library_index_selection_reads_only_recent_valid_job_directories() {
        let dir = tempfile::tempdir().unwrap();
        for id in ["100-0", "200-0", "300-0", "400-0"] {
            tokio::fs::create_dir(dir.path().join(id)).await.unwrap();
        }
        tokio::fs::create_dir(dir.path().join("500-invalid"))
            .await
            .unwrap();
        tokio::fs::write(dir.path().join("600-0"), "not a directory")
            .await
            .unwrap();
        let mut ids = super::recent_video_ids(dir.path(), 2).await;
        ids.sort();
        assert_eq!(ids, ["300-0", "400-0"]);
        assert!(super::recent_video_ids(dir.path(), 0).await.is_empty());
    }
    #[test]
    fn video_cache_fingerprint_tracks_renderer_contract_inputs() {
        let mut config = crate::config::AiConfig {
            api_key: None,
            base_url: "https://provider.invalid/v1".into(),
            model: "model-a".into(),
            timeout_seconds: 10,
            strict_json_schema: false,
            redact_api_key: true,
        };
        let base = super::video_fingerprint(&config, "api");
        config.model = "model-b".into();
        assert_ne!(base, super::video_fingerprint(&config, "api"));
        config.model = "model-a".into();
        config.strict_json_schema = true;
        assert_ne!(base, super::video_fingerprint(&config, "api"));
    }
    #[test]
    fn xingchi_svg_transport_is_explicit_and_host_scoped() {
        let mut config = crate::config::AiConfig {
            api_key: Some("test".into()),
            base_url: "https://api.xingchiapi.com/v1".into(),
            model: "gpt-6.1-sol".into(),
            timeout_seconds: 600,
            strict_json_schema: false,
            redact_api_key: true,
        };
        assert!(super::uses_lab_transport(&config, true));
        assert!(!super::uses_lab_transport(&config, false));
        config.base_url = "https://api.openai.com/v1".into();
        assert!(!super::uses_lab_transport(&config, true));
        assert!(super::PROMPT.contains("svg"));
        assert!(super::PROMPT.chars().count() + 6000 + 512 < 28000);
    }
    use super::*;
    #[test]
    fn ship_blueprint_uses_extracted_data_and_rejects_invented_facts() {
        let problem = "Tàu chở hàng tăng tốc từ 18 km/h lên 36 km/h trong 100 giây. Tính vận tốc sau 60 giây và thời gian đạt 30 km/h.";
        let mut plan = json!({"kind":"cargo_ship_uniform_motion","initialSpeed":{"value":18,"unit":"km/h","sourceQuote":"18 km/h"},"finalSpeed":{"value":36,"unit":"km/h","sourceQuote":"36 km/h"},"elapsed":{"value":100,"unit":"s","sourceQuote":"100 giây"},"sampleTimes":[{"value":60,"unit":"s","sourceQuote":"60 giây"}],"targetSpeeds":[{"value":30,"unit":"km/h","sourceQuote":"30 km/h"}]});
        let c = blueprint::from_plan(&plan, problem).unwrap().unwrap();
        assert!(c.summary.contains("750"));
        assert!(c.summary.contains("66,67"));
        assert!(c.svg.contains("shipGroup"));
        assert!(!c.svg.contains("id=\"graph\""));
        assert!(c.animation.contains("shipEase"));
        assert!(
            c.warnings
                .iter()
                .any(|s| s.contains("DeepSeek") || s.contains("AI"))
        );
        c.validate().unwrap();
        plan["elapsed"]["value"] = json!(200);
        assert!(blueprint::from_plan(&plan, problem).is_err());
        plan["elapsed"]["value"] = json!(100);
        plan["initialSpeed"]["unit"] = json!("m/s");
        assert!(blueprint::from_plan(&plan, problem).is_err());
        plan["initialSpeed"]["sourceQuote"] = json!("Tàu: 18 m/s và 36 km/h");
        plan["initialSpeed"]["unit"] = json!("km/h");
        assert!(
            blueprint::from_plan(
                &plan,
                "Tàu: 18 m/s và 36 km/h trong 100 giây. Tính sau 60 giây, đạt 30 km/h."
            )
            .is_err()
        );
        plan["initialSpeed"]["sourceQuote"] = json!("18 km/h");
        plan["sampleTimes"][0]["value"] = json!(50);
        assert!(blueprint::from_plan(&plan, problem).is_err());
        plan["sampleTimes"] = json!([]);
        plan["targetSpeeds"][0]["sourceQuote"] = json!("25 km/h");
        assert!(blueprint::from_plan(&plan, problem).is_err());
        plan["targetSpeeds"] = json!([]);
        assert!(
            blueprint::from_plan(&plan, "Tàu từ 118 km/h lên 136 km/h trong 2100 giây.").is_err()
        );
        assert!(
            blueprint::from_plan(&plan, "Tàu từ -18 km/h lên 36 km/h trong 100 giây.").is_err()
        );
        assert!(
            blueprint::from_plan(&json!({"kind":"custom","brief":"Khối gỗ nổi"}), problem)
                .unwrap()
                .is_none()
        );
        assert!(blueprint::from_plan(&json!({"kind":"unknown"}), problem).is_err());
    }

    #[test]
    fn ship_blueprint_varies_motion_for_rest_braking_and_constant_speed() {
        for (v0, v1, distance) in [(0, 10, 500), (10, 0, 500), (4, 4, 400)] {
            let problem = format!("Tàu: từ {v0} m/s đến {v1} m/s trong 100 giây.");
            let plan = json!({"kind":"cargo_ship_uniform_motion","initialSpeed":{"value":v0,"unit":"m/s","sourceQuote":format!("{v0} m/s")},"finalSpeed":{"value":v1,"unit":"m/s","sourceQuote":format!("{v1} m/s")},"elapsed":{"value":100,"unit":"s","sourceQuote":"100 giây"}});
            let c = blueprint::from_plan(&plan, &problem).unwrap().unwrap();
            assert!(c.summary.contains(&format!("{distance}")), "{}", c.summary);
            assert!(c.animation.contains("1030"));
        }
    }
    #[test]
    fn json_errors_distinguish_token_cutoff_syntax_and_schema() {
        assert!(
            parse_composition("{}", Some("length"))
                .err()
                .unwrap()
                .contains("hết token")
        );
        assert!(
            parse_composition("{\"title\":", Some("stop"))
                .err()
                .unwrap()
                .contains("chưa hoàn chỉnh")
        );
        assert!(
            parse_composition("{oops}", Some("stop"))
                .err()
                .unwrap()
                .contains("cú pháp")
        );
        assert!(
            parse_composition("{}", Some("stop"))
                .err()
                .unwrap()
                .contains("cấu trúc")
        );
        assert!(parse_composition(include_str!("../render/demo.json"), Some("stop")).is_ok());
    }
    #[test]
    fn three_argument_from_to_is_treated_as_to_instead_of_crashing() {
        let script = format!(
            "const window={{}};const {{gsap}}=require('./render/node_modules/gsap/dist/gsap');const object={{x:0}};\n{}\nwindow.__timelines.main.totalTime(3);if(object.x!==10)throw Error('Wrong tween');gsap.ticker.sleep();",
            timeline_script("tl.fromTo(object,{x:10,duration:1,ease:'none'},2);", 12.0)
        );
        let output = std::process::Command::new("node")
            .args(["-e", &script])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    #[test]
    fn numeric_svg_expressions_are_resolved_without_executing_code() {
        let svg =
            normalize_coordinates(r#"<line x2="100+8*14.142" y2="650-8*10"/><rect width="50%"/>"#);
        assert!(svg.contains("x2=\"213.136\""));
        assert!(svg.contains("y2=\"570\""));
        assert!(svg.contains("width=\"50%\""));
        assert_eq!(arithmetic("(2+3)*4"), Some(20.0));
        assert_eq!(arithmetic("1/0"), None);
        assert_eq!(arithmetic("process.exit()"), None);
    }
    #[test]
    fn script_registers_timeline_after_trailing_comment_and_duplicate_declaration() {
        for animation in [
            "tl.to('#ball',{x:10,duration:1});\n// giữ hình cuối",
            "const tl = gsap.timeline({paused:true});\ntl.to('#ball',{x:10,duration:1});\n// hết",
            "let tl=gsap.timeline({ paused: true });tl.to('#ball',{x:10,duration:1});",
        ] {
            let mut composition: Composition =
                serde_json::from_str(include_str!("../render/demo.json")).unwrap();
            composition.svg = "<svg><circle id='ball'/></svg>".into();
            composition.animation = animation.into();
            let animation = validation::animation(&composition).unwrap();
            let script = format!(
                "const window={{}};let calls=0;const gsap={{timeline:()=>({{to(){{calls++;return this;}}}})}};\n{}\nif(!window.__timelines?.main || calls!==2)throw Error('Timeline was not registered');",
                timeline_script(&animation, 12.0)
            );
            let output = std::process::Command::new("node")
                .args(["-e", &script])
                .output()
                .expect("Node.js required for video tests");
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
    #[tokio::test]
    async fn openai_video_request_uses_completion_token_limit() {
        let captured = Arc::new(Mutex::new(serde_json::Value::Null));
        let seen = captured.clone();
        let upstream = Router::new().route("/chat/completions",post(move |Json(body):Json<serde_json::Value>| {
            let truncated=body["max_completion_tokens"]==16384;
            *seen.lock().unwrap()=body;
            async move { if truncated {Json(json!({"choices":[{"finish_reason":"length","message":{"content":""}}],"usage":{"completion_tokens_details":{"reasoning_tokens":16384}}}))} else {Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"{\"ok\":true}"}}]}))} }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
        let config = AiConfig {
            api_key: Some("private-sentinel".into()),
            base_url: format!("http://{address}"),
            model: "gpt-6-luna".into(),
            timeout_seconds: 10,
            strict_json_schema: false,
            redact_api_key: true,
        };
        let result = request_ai(
            &config,
            json!([{"role":"user","content":"Return JSON"}]),
            2400,
            None,
            "ai-plan",
        )
        .await
        .unwrap();
        assert_eq!(result["ok"], true);
        let body = captured.lock().unwrap();
        assert_eq!(body["max_completion_tokens"], 2400);
        assert!(body.get("max_tokens").is_none());
        assert!(body.get("thinking").is_none());
        assert!(body.get("chat_template_kwargs").is_none());
        assert_eq!(body["reasoning_effort"], "low");
        assert_eq!(generation_token_budgets(&config), (4096, 16384));
        drop(body);
        let error = request_ai(
            &config,
            json!([{"role":"user","content":"Return JSON"}]),
            16384,
            None,
            "ai-content",
        )
        .await
        .unwrap_err();
        assert!(error.contains("sinh SVG/GSAP"), "{error}");
        assert!(error.contains("16384 token suy luận"), "{error}");
        assert!(error.contains("0 ký tự"), "{error}");
        task.abort();
    }
    #[tokio::test]
    async fn ship_generation_calls_ai_once_and_never_fills_missing_data_from_reference() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let answer = Arc::new(Mutex::new(
            json!({"kind":"cargo_ship_uniform_motion","initialSpeed":{"value":36,"unit":"km/h","sourceQuote":"36 km/h"},"finalSpeed":{"value":54,"unit":"km/h","sourceQuote":"54 km/h"},"elapsed":{"value":40,"unit":"s","sourceQuote":"40 giây"}}),
        ));
        let count = calls.clone();
        let response = answer.clone();
        let upstream = Router::new().route(
            "/chat/completions",
            post(move |Json(body): Json<serde_json::Value>| {
                count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                assert_eq!(body["max_tokens"], 2400);
                let content = response.lock().unwrap().to_string();
                async move {
                    Json(
                        json!({"choices":[{"finish_reason":"stop","message":{"content":content}}]}),
                    )
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
        let config = AiConfig {
            api_key: Some("private-sentinel".into()),
            base_url: format!("http://{address}"),
            model: "deepseek-test".into(),
            timeout_seconds: 10,
            strict_json_schema: false,
            redact_api_key: true,
        };
        let problem = "Tàu chở hàng tăng tốc từ 36 km/h lên 54 km/h trong 40 giây.";
        let c = generate(&config, problem, None).await.unwrap();
        assert!(c.summary.contains("500 m"));
        assert!(c.summary.contains("0,125"));
        assert!(!c.summary.contains("750"));
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        answer.lock().unwrap()["elapsed"]["value"] = json!(100);
        assert!(generate(&config, problem, None).await.is_err());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        task.abort();
    }
    #[tokio::test]
    async fn video_generation_uses_html_contract_instead_of_scene_schema() {
        let captured = Arc::new(Mutex::new(Vec::<serde_json::Value>::new()));
        let seen = captured.clone();
        let upstream=Router::new().route("/chat/completions",post(move |Json(body):Json<serde_json::Value>| {
            let seen=seen.clone();async move {
                let mut requests=seen.lock().unwrap();
                requests.push(body);
                let content=if requests.len()==1 {r#"{"kind":"custom","brief":"Khối gỗ được thả vào bể nước và nổi cân bằng. Cần vẽ bể, nước, gỗ và chuyển động."}"#} else {include_str!("../render/demo.json")};
                Json(json!({"choices":[{"message":{"content":content}}]}))
            }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
        let config = AiConfig {
            api_key: Some("private-sentinel".into()),
            base_url: format!("http://{address}"),
            model: "test-model".into(),
            timeout_seconds: 10,
            strict_json_schema: false,
            redact_api_key: true,
        };
        let result = generate(&config, "Một khối gỗ được thả vào nước.", None)
            .await
            .unwrap();
        assert_eq!(result.duration, 12.0);
        assert!(result.svg.contains("<svg"));
        assert!(result.animation.contains("tl.fromTo"));
        let requests = captured.lock().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0]["max_tokens"], 2400);
        let body = &requests[1];
        assert_eq!(body["response_format"], json!({"type":"json_object"}));
        assert!(
            body["messages"][0]["content"]
                .as_str()
                .unwrap()
                .contains("SVG + CSS + GSAP")
        );
        assert_eq!(
            body["messages"][1]["content"],
            "Một khối gỗ được thả vào nước."
        );
        assert!(
            body["messages"][0]["content"]
                .as_str()
                .unwrap()
                .contains("HẢI AN")
        );
        assert!(
            body["messages"][2]["content"]
                .as_str()
                .unwrap()
                .contains("Khối gỗ")
        );
        task.abort();
    }
}
