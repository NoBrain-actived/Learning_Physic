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
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{process::Command, sync::Semaphore};

const PROMPT: &str = include_str!("video-prompt.txt");
mod blueprint;
const MAX_BYTES: usize = 200_000;
#[derive(Clone, Serialize)]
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
}
type Jobs = Mutex<HashMap<String, Job>>;
fn jobs() -> &'static Jobs {
    static JOBS: OnceLock<Jobs> = OnceLock::new();
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}
fn slots() -> Arc<Semaphore> {
    static SLOTS: OnceLock<Arc<Semaphore>> = OnceLock::new();
    SLOTS.get_or_init(|| Arc::new(Semaphore::new(1))).clone()
}
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/videos", post(create))
        .route("/api/videos/demo", post(demo))
        .route("/api/videos/{id}", get(status))
        .route("/api/videos/{id}/preview", get(preview))
        .route("/api/videos/{id}/render", post(render))
        .route("/api/videos/{id}/file", get(file))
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
        if self.svg.len() + self.css.len() + self.animation.len() > 150_000
            || self.title.trim().is_empty()
            || !self.svg.contains("<svg")
            || self.animation.trim().is_empty()
        {
            return Err("Đặc tả video thiếu SVG hoặc animation hợp lệ.".into());
        }
        let markup = self.svg.to_ascii_lowercase();
        if let Some(component) = [
            "<script",
            "<iframe",
            "<object",
            "<embed",
            "<foreignobject",
            "<image",
            "<use",
            "<animate",
            "<set",
            "<a ",
            "href=",
            "href =",
        ]
        .iter()
        .find(|x| markup.contains(**x))
        {
            return Err(format!(
                "Video chứa thành phần không được hỗ trợ: {component}. Dùng hình SVG tĩnh và điều khiển chuyển động bằng GSAP trong animation; không dùng thẻ animation SVG hoặc tài nguyên ngoài."
            ));
        }
        if self.animation.to_ascii_lowercase().contains("</script")
            || self.css.to_ascii_lowercase().contains("</style")
        {
            return Err("Mã video chứa thẻ đóng script/style không hợp lệ.".into());
        }
        Ok(())
    }
}
fn failure(code: StatusCode, message: &str) -> Response {
    (code, Json(json!({"error":message}))).into_response()
}
fn new_job(provider: &str, model: &str) -> Job {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    Job {
        id: format!(
            "{}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis(),
            SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ),
        status: "generating".into(),
        title: "Đang tạo video".into(),
        summary: String::new(),
        storyboard: vec![],
        warnings: vec![],
        duration: 12.0,
        provider: provider.into(),
        model: model.into(),
        error: None,
    }
}
fn update(id: &str, action: impl FnOnce(&mut Job)) {
    if let Some(job) = jobs().lock().unwrap().get_mut(id) {
        action(job);
    }
}
fn insert_job(job: Job) -> bool {
    let mut map = jobs().lock().unwrap();
    if map.len() >= 100 || map.values().filter(|j| j.status == "generating").count() >= 4 {
        return false;
    }
    map.insert(job.id.clone(), job);
    true
}
async fn create(State(state): State<AppState>, Json(input): Json<Input>) -> Response {
    if !(15..=6000).contains(&input.problem.trim().chars().count()) {
        return failure(StatusCode::BAD_REQUEST, "Đề bài phải có 15–6.000 ký tự.");
    }
    let config = match input.provider.as_str() {
        "api" if state.config.cloud.api_key.is_some() => state.config.cloud.clone(),
        "local" if state.config.local.is_some() => state.config.local.clone().unwrap(),
        _ => {
            return failure(
                StatusCode::BAD_REQUEST,
                "Nguồn AI không hợp lệ hoặc chưa cấu hình.",
            );
        }
    };
    let job = new_job(&input.provider, &config.model);
    let id = job.id.clone();
    if !insert_job(job.clone()) {
        return failure(
            StatusCode::TOO_MANY_REQUESTS,
            "Đã đạt giới hạn project hoặc tác vụ AI. Hãy chờ hoặc khởi động lại server sau khi lưu video.",
        );
    }
    tokio::spawn(async move {
        match generate(&config, &input.problem, Some(&id)).await {
            Ok(composition) => {
                if let Err(_) = prepare(&id, &composition).await {
                    update(&id, |j| {
                        j.status = "failed".into();
                        j.error = Some(
                            "Không tạo được project video. Kiểm tra dependency render.".into(),
                        );
                    });
                }
            }
            Err(message) => update(&id, |j| {
                j.status = "failed".into();
                j.error = Some(message);
            }),
        }
    });
    (StatusCode::ACCEPTED, Json(job)).into_response()
}
async fn generate(
    config: &AiConfig,
    problem: &str,
    job_id: Option<&str>,
) -> Result<Composition, String> {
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
fn uses_completion_tokens(model: &str) -> bool {
    let model = model.to_ascii_lowercase();
    ["gpt-5", "gpt-6", "o1", "o3", "o4"]
        .iter()
        .any(|prefix| model.starts_with(prefix))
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
    let declaration = regex::Regex::new(r"\b(?:const|let|var)\s+tl\s*=\s*gsap\.timeline\s*\(\s*\{\s*paused\s*:\s*true\s*,?\s*\}\s*\)\s*;?").unwrap();
    let animation = declaration.replace_all(animation, "");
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
    });
    Ok(())
}
fn composition_html(composition: &Composition) -> String {
    format!(
        r##"<!doctype html><html lang="vi"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline' 'self'; style-src 'unsafe-inline'; img-src data:; font-src data:; connect-src 'none'; base-uri 'none'; form-action 'none'"><style>html,body{{margin:0;width:1280px;height:720px;overflow:hidden;background:#081726;font-family:Arial,sans-serif}}#main{{position:relative;width:1280px;height:720px}}svg{{display:block;width:1280px;height:720px}}{}</style></head><body><div id="main" data-composition-id="main" data-start="0" data-duration="{}" data-width="1280" data-height="720">{}</div><script src="assets/gsap.min.js"></script><script>{}</script></body></html>"##,
        format!("svg{{background:#f8fafc}}{}", composition.css),
        composition.duration,
        normalize_coordinates(&composition.svg),
        timeline_script(&composition.animation, composition.duration)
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
async fn saved_composition(id: &str) -> Option<Composition> {
    let (a, b) = id.split_once('-')?;
    if a.is_empty()
        || b.is_empty()
        || !a.bytes().all(|c| c.is_ascii_digit())
        || !b.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let bytes = tokio::fs::read(directory(id).join("composition.json"))
        .await
        .ok()?;
    let composition: Composition = serde_json::from_slice(&bytes).ok()?;
    composition.validate().ok()?;
    Some(composition)
}
async fn restore(id: &str) {
    if jobs().lock().unwrap().contains_key(id) {
        return;
    }
    if let Some(c) = saved_composition(id).await {
        let mut j = new_job("saved", "Project đã lưu");
        j.id = id.to_owned();
        j.title = c.title;
        j.summary = c.summary;
        j.duration = c.duration;
        j.storyboard = c.storyboard;
        j.warnings = c.warnings;
        j.status = "ready".into();
        let mut map = jobs().lock().unwrap();
        if map.len() < 100 {
            map.entry(id.to_owned()).or_insert(j);
        }
    }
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
    {
        let mut map = jobs().lock().unwrap();
        let Some(j) = map.get_mut(&id) else {
            return failure(StatusCode::NOT_FOUND, "Không tìm thấy video.");
        };
        if j.status != "ready" && j.status != "complete" && j.status != "render_failed" {
            return failure(
                StatusCode::CONFLICT,
                "Video chưa sẵn sàng hoặc đang render.",
            );
        }
        j.status = "queued".into();
        j.error = None;
    }
    let response = json!({"id":id,"status":"queued"});
    tokio::spawn(async move {
        let _permit = slots().acquire_owned().await.unwrap();
        let _ = tokio::fs::copy(
            "render/node_modules/gsap/dist/TextPlugin.min.js",
            directory(&id).join("assets/TextPlugin.min.js"),
        )
        .await;
        if let Some(c) = saved_composition(&id).await {
            if tokio::fs::write(directory(&id).join("index.html"), composition_html(&c))
                .await
                .is_err()
            {
                update(&id, |j| {
                    j.status = "render_failed".into();
                    j.error = Some("Không cập nhật được project render.".into());
                });
                return;
            }
        }
        update(&id, |j| j.status = "rendering".into());
        let child = Command::new("node")
            .arg("scripts/hyperframes-render.mjs")
            .arg(directory(&id))
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn();
        let result = match child {
            Ok(child) => {
                let process_id = child.id();
                let result =
                    tokio::time::timeout(Duration::from_secs(600), child.wait_with_output()).await;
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
        let success = matches!(&result,Ok(Ok(output)) if output.status.success())
            && tokio::fs::metadata(directory(&id).join("output.mp4"))
                .await
                .is_ok();
        if let Ok(Ok(output)) = &result {
            let _ = tokio::fs::write(
                directory(&id).join("render.log"),
                [output.stdout.as_slice(), output.stderr.as_slice()].concat(),
            )
            .await;
        }
        update(&id, |j| {
            j.status = if success { "complete" } else { "render_failed" }.into();
            if !success {
                j.error=Some("Render MP4 thất bại hoặc quá 10 phút. Xem video-jobs/<id>/render.log; có thể thử xuất lại.".into());
            }
        });
    });
    (StatusCode::ACCEPTED, Json(response)).into_response()
}
async fn file(Path(id): Path<String>) -> Response {
    if !jobs()
        .lock()
        .unwrap()
        .get(&id)
        .is_some_and(|j| j.status == "complete")
    {
        return failure(StatusCode::NOT_FOUND, "MP4 chưa sẵn sàng.");
    }
    match tokio::fs::read(directory(&id).join("output.mp4")).await {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, "video/mp4"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=physics-video.mp4",
                ),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => failure(StatusCode::NOT_FOUND, "Không tìm thấy MP4."),
    }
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
        return failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Chưa cài render dependencies. Chạy npm install --prefix render.",
        );
    }
    status(Path(id)).await
}

#[cfg(test)]
mod tests {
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
            let script = format!(
                "const window={{}};let calls=0;const gsap={{timeline:()=>({{to(){{calls++;return this;}}}})}};\n{}\nif(!window.__timelines?.main || calls!==2)throw Error('Timeline was not registered');",
                timeline_script(animation, 12.0)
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
