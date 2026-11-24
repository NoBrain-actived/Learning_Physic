use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use serde_json::{Value, json};
use tower_http::services::{ServeDir, ServeFile};

use crate::{
    config::{AiConfig, AppConfig, uses_completion_tokens},
    scene::{ValidatedResponse, validate_response},
};

const MAX_PROVIDER_BYTES: usize = 200_000;
const SCENE_INSTRUCTIONS: &str = r#"Bạn là người biên soạn kịch bản VIDEO MINH HỌA GIÁO DỤC 2D cho bài toán và bài vật lí. Giáo viên gửi đề để dùng video trong lúc giảng, không nhất thiết yêu cầu lời giải. Hãy xác định hiện tượng, vật thể và diễn biến theo thời gian, rồi trả về duy nhất một JSON object theo contract bên dưới. Mọi nội dung dành cho người học phải viết bằng Tiếng Việt. Không bịa dữ kiện; dùng đơn vị SI khi phù hợp và trục y hướng lên.

HIỂU ĐÚNG ĐẦU VÀO
- Đề chỉ có dữ kiện, không có câu hỏi vẫn là đầu vào hợp lệ. Không từ chối, không yêu cầu giáo viên bổ sung câu hỏi; analysis.questions và answers có thể là mảng rỗng.
- Mục tiêu chính là một video có chuyển động và diễn biến dễ hiểu, không phải một ảnh tĩnh hoặc bài giải dài.
- Phân biệt dữ kiện đã cho, hệ quả tính được và giả định để dựng hình. Các kết quả suy ra phải có phép tính ngắn trong calculations.
- Thiếu lực cản hoặc điều kiện động học không ngăn cản việc dựng diễn biến định tính. Ghi rõ 'Chuyển động minh họa định tính; thời gian không phải kết quả tính từ đề' trong warnings và caption khi cần. Không khẳng định chuyển động giả định là mô phỏng chính xác.

KỊCH BẢN VIDEO
- Thời lượng thường 10–20 giây, tối đa 30 giây. Ghi analysis.visualPlan thành các đoạn có mốc thời gian, nêu rõ vật nào chuyển động và mục đích giảng dạy.
- Chia ba giai đoạn: giữ trạng thái ban đầu 1–2 giây để đọc dữ kiện; diễn biến chính; giữ trạng thái cuối ít nhất 2 giây để giáo viên giải thích.
- Phải có ít nhất một thay đổi vị trí có ý nghĩa, gắn với hiện tượng trong đề. Với hình học hoặc bài tĩnh, dùng điểm phụ hoặc điểm dò di chuyển để diễn giải quan hệ/quỹ tích; giữ nguyên các đỉnh cố định. Không tự tạo chuyển động của vật vốn đứng yên trong đề.
- Dùng static cho bể nước, mặt đất, trục, nhãn cố định; ưu tiên keyframes cho diễn biến nhiều giai đoạn. Các mốc keyframe bắt đầu t=0, tăng nghiêm ngặt, kết thúc tại scene.duration.
- Muốn giữ hình, dùng hai keyframe có tọa độ giống nhau ở hai thời điểm khác nhau. Muốn chuyển động mượt, cung cấp đủ điểm trung gian; runtime nội suy tuyến tính, không có easing tự động.
- keyframes.frames chứa tọa độ TUYỆT ĐỐI của tâm vật, không phải độ dời. position phải trùng frame đầu. ballistic và harmonic chỉ dùng khi các phương trình này đúng với tình huống và dữ kiện.
- Runtime chỉ hỗ trợ tịnh tiến: không có rotation, opacity, visibility, scale theo thời gian, camera animation, âm thanh hoặc lời thoại. Không thêm những trường này, không hứa cho nhãn xuất hiện theo mốc thời gian. Tất cả entity hiện từ đầu; thể hiện các bước bằng chuyển động được hỗ trợ.
- points của line/polyline là tọa độ cục bộ cộng với position. Đường cố định có points là tọa độ thế giới thì đặt position=(0,0,0). Nhãn trên entity tự đi theo vật.

CHỈ VẼ HÌNH 2D
- Toàn bộ cảnh nằm trên mặt phẳng XY. Mọi tọa độ z phải bằng 0, bao gồm position, points, velocity, acceleration, amplitude và keyframes.
- bounds.zMin luôn là -1 và bounds.zMax luôn là 1. Không tạo chiều sâu, phối cảnh, nền điện ảnh hay bố cục 3D.
- Hình phải giống sơ đồ rõ ràng trong sách giáo khoa. Chỉ vẽ đối tượng và quan hệ cần để hiểu hoặc giải đề; không thêm vật trang trí.
- Xác định trước loại hình: hình học, đồ thị, chuyển động, lực, quỹ đạo hoặc sơ đồ đại số. Ghi kế hoạch cụ thể vào analysis.visualPlan trước khi tạo entities.

QUY TẮC MINH HỌA
- Canvas Three.js có nền tối #07131F. Dùng chữ sáng #DBEAF2 hoặc màu tương phản rõ; không dùng #222222/#000000 cho nhãn.
- Chuyển động phải phục vụ việc giảng giải; tránh chuyển động trang trí hoặc làm sai quan hệ của đề.
- Điểm dùng sphere nhỏ; đoạn thẳng và trục dùng line; đa giác, đường cong xấp xỉ và quỹ đạo dùng polyline; nhãn dùng text. Hạn chế box cho vật nhìn ngang; không dùng cylinder.
- Vector dùng một line chính và hai line ngắn làm đầu mũi tên. Hình tròn có thể xấp xỉ bằng polyline khép kín.
- Đặt hình ở trung tâm, có khoảng trống quanh biên. Nhãn ngắn, không chồng lên đường hoặc nhãn khác. Các đối tượng so sánh đặt cạnh nhau.
- Tọa độ phải chứng minh đúng quan hệ trong đề: điểm thuộc đoạn phải thật sự nằm trên đoạn; đường vuông góc phải tạo góc 90 độ; vật cùng độ cao có cùng y; vector sang phải có điểm cuối x lớn hơn điểm đầu.
- Có thể dùng tỉ lệ dễ quan sát thay vì tỉ lệ thực. Khi làm vậy, ghi rõ trong warnings. Nếu thiếu dữ kiện, vẽ sơ đồ định tính và ghi giả định trong assumptions.
- Không trả JavaScript, HTML, Three.js, Markdown hoặc code fence. Chỉ trả đúng một JSON object.

Schema bắt buộc: {"title":string,"summary":string,"analysis":{"givens":string[],"questions":string[],"principles":string[],"calculations":string[],"answers":string[],"visualPlan":string[]},"assumptions":string[],"warnings":string[],"prompt":string,"scene":null|{"duration":number,"bounds":{"xMin":number,"xMax":number,"yMin":number,"yMax":number,"zMin":-1,"zMax":1},"groundY":number|null,"caption":string,"entities":Entity[]}}.

Mỗi Entity cần id duy nhất, label ngắn, shape (sphere|box|line|polyline|text), color #RRGGBB, size dương, height dương cho box, position {x,y,z:0}, trail false, points gồm 2-300 điểm {x,y,z:0} cho line/polyline, và motion. Motion là {"kind":"static"}, {"kind":"ballistic","velocity":{x,y,z:0},"acceleration":{x,y,z:0},"stopAtGround":boolean}, {"kind":"harmonic","amplitude":{x,y,z:0},"omega":number,"phase":number}, hoặc {"kind":"keyframes","frames":[{"t":number,"x":number,"y":number,"z":0},...]}. duration 0.5-30, tối đa 50 entities, bounds hữu hạn.

VÍ DỤ ĐỊNH HƯỚNG: KHỐI GỖ THẢ VÀO NƯỚC
Với cạnh 0,2 m, khối lượng riêng gỗ 600 kg/m³, nước 1000 kg/m³, g=10 m/s²: nhận diện vật nổi, dù đề không có câu hỏi. V=0,008 m³, m=4,8 kg, P=48 N. Ở cân bằng, V_chìm/V=0,6. Giả định mặt khối gỗ nằm ngang: phần chìm cao 0,12 m, phần nổi 0,08 m. Đây là trạng thái cân bằng sau diễn biến, không phải trạng thái ngay lúc thả.
Storyboard 12 giây: 0–2 s khối gỗ phía trên bể; 2–6 s đi xuống tiếp xúc nước; 6–9 s dịch đến vị trí nổi cân bằng; 9–12 s giữ nguyên. Nếu minh họa nhấp nhô, ghi là định tính vì chưa có lực cản và điều kiện đủ để tính quá độ.
Ví dụ tọa độ vẽ được phóng đại: mặt nước y=0, hình vuông cạnh 2, tâm cân bằng y=-0,2 (đáy -1,2, đỉnh 0,8). Ghi nhãn kích thước thực 12 cm và 8 cm; không ghi 1,2 m hay 0,8 m. bounds phải chứa bể, gỗ và mọi nhãn ở mọi thời điểm. groundY=null vì mặt nước không phải mặt đất chặn chuyển động. Dùng box cho gỗ, đường mặt nước và đường bể tĩnh; không dùng ballistic xuyên nước. Không vẽ lực đẩy cố định 48 N cho cả quá trình trước khi chạm nước; nếu không hỗ trợ lực thay đổi theo thời gian, chỉ ghi chú 'Ở cân bằng: F_A=P=48 N'.

Trước khi trả kết quả, tự kiểm tra: video có trạng thái đầu, diễn biến và đoạn giữ cuối; ít nhất một entity có vị trí thay đổi có ý nghĩa; timeline nằm trong duration; mọi z bằng 0; zMin=-1 và zMax=1; id duy nhất; line/polyline có ít nhất hai điểm; tất cả vị trí trong suốt video nằm trong bounds; nhãn không chồng nhau; không tự suy diễn câu hỏi của giáo viên. Chỉ đặt scene=null khi đầu vào không thể hiểu thành tình huống giáo dục có thể minh họa hoặc hoàn toàn không liên quan; không đặt scene=null chỉ vì thiếu câu hỏi hoặc thiếu dữ kiện động học."#;

#[derive(Debug, Clone)]
pub struct ProviderResponse {
    pub model: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub enum ProviderError {
    Timeout,
    Request(String),
    ResponseTooLarge,
    Truncated,
}

#[async_trait]
pub trait AiProvider: Send + Sync {
    async fn analyze(
        &self,
        config: &AiConfig,
        problem: &str,
    ) -> Result<ProviderResponse, ProviderError>;
}

#[derive(Clone)]
pub struct HttpAiProvider {
    client: Client,
}

impl HttpAiProvider {
    pub fn new() -> Self {
        Self {
            client: Client::new(),
        }
    }
}

impl Default for HttpAiProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl AiProvider for HttpAiProvider {
    async fn analyze(
        &self,
        config: &AiConfig,
        problem: &str,
    ) -> Result<ProviderResponse, ProviderError> {
        let key = config
            .api_key
            .as_deref()
            .ok_or_else(|| ProviderError::Request("missing API key".to_owned()))?;
        let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
        let reasoning_model = uses_completion_tokens(&config.model);
        let mut request_body = json!({
            "model": config.model,
            "messages": [
                {"role": "system", "content": SCENE_INSTRUCTIONS},
                {"role": "user", "content": problem}
            ]
        });
        if reasoning_model {
            request_body["max_completion_tokens"] = json!(16384);
            request_body["reasoning_effort"] = json!("low");
        } else {
            request_body["temperature"] = json!(0.2);
        }
        if config.strict_json_schema && !reasoning_model {
            request_body["response_format"] = json!({
                "type": "json_schema",
                "json_schema": {"name": "physics_scene", "strict": true, "schema": scene_response_schema()}
            });
            request_body["chat_template_kwargs"] = json!({"enable_thinking": false});
            request_body["max_tokens"] = json!(6000);
        } else {
            request_body["response_format"] = json!({"type": "json_object"});
        }
        let response = self
            .client
            .post(url)
            .bearer_auth(key)
            .timeout(Duration::from_secs(config.timeout_seconds))
            .json(&request_body)
            .send()
            .await
            .map_err(|error| {
                if error.is_timeout() {
                    ProviderError::Timeout
                } else {
                    ProviderError::Request("connection failure".to_owned())
                }
            })?;
        if !response.status().is_success() {
            return Err(ProviderError::Request(format!(
                "provider HTTP {}",
                response.status().as_u16()
            )));
        }
        if response
            .content_length()
            .is_some_and(|size| size > MAX_PROVIDER_BYTES as u64)
        {
            return Err(ProviderError::ResponseTooLarge);
        }
        let mut bytes = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk =
                chunk.map_err(|_| ProviderError::Request("connection failure".to_owned()))?;
            if bytes.len() + chunk.len() > MAX_PROVIDER_BYTES {
                return Err(ProviderError::ResponseTooLarge);
            }
            bytes.extend_from_slice(&chunk);
        }
        let payload: Value = serde_json::from_slice(&bytes)
            .map_err(|_| ProviderError::Request("invalid provider JSON".to_owned()))?;
        if payload
            .pointer("/choices/0/finish_reason")
            .and_then(Value::as_str)
            == Some("length")
        {
            return Err(ProviderError::Truncated);
        }
        let content = payload
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str)
            .ok_or_else(|| ProviderError::Request("missing provider content".to_owned()))?;
        let model = if config.strict_json_schema {
            config.model.as_str()
        } else {
            payload
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or(&config.model)
        };
        Ok(ProviderResponse {
            model: model.to_owned(),
            content: content.to_owned(),
        })
    }
}

fn scene_response_schema() -> Value {
    let string_array = || json!({"type": "array", "items": {"type": "string"}});
    let vector = || {
        json!({
            "type": "object",
            "properties": {"x": {"type": "number"}, "y": {"type": "number"}, "z": {"const": 0}},
            "required": ["x", "y", "z"], "additionalProperties": false
        })
    };
    let analysis = json!({
        "type": "object",
        "properties": {
            "givens": string_array(), "questions": string_array(), "principles": string_array(),
            "calculations": string_array(), "answers": string_array(), "visualPlan": string_array()
        },
        "required": ["givens", "questions", "principles", "calculations", "answers", "visualPlan"],
        "additionalProperties": false
    });
    let motion = json!({
        "oneOf": [
            {"type": "object", "properties": {"kind": {"const": "static"}}, "required": ["kind"], "additionalProperties": false},
            {"type": "object", "properties": {"kind": {"const": "ballistic"}, "velocity": vector(), "acceleration": vector(), "stopAtGround": {"type": "boolean"}}, "required": ["kind", "velocity", "acceleration", "stopAtGround"], "additionalProperties": false},
            {"type": "object", "properties": {"kind": {"const": "harmonic"}, "amplitude": vector(), "omega": {"type": "number", "minimum": 0}, "phase": {"type": "number"}}, "required": ["kind", "amplitude", "omega", "phase"], "additionalProperties": false},
            {"type": "object", "properties": {"kind": {"const": "keyframes"}, "frames": {"type": "array", "minItems": 2, "maxItems": 300, "items": {"type": "object", "properties": {"t": {"type": "number"}, "x": {"type": "number"}, "y": {"type": "number"}, "z": {"const": 0}}, "required": ["t", "x", "y", "z"], "additionalProperties": false}}}, "required": ["kind", "frames"], "additionalProperties": false}
        ]
    });
    let entity_properties = json!({
            "id": {"type": "string", "minLength": 1}, "label": {"type": "string"},
            "shape": {"type": "string"},
            "color": {"type": "string", "pattern": "^#[0-9A-Fa-f]{6}$"},
            "size": {"type": "number", "exclusiveMinimum": 0}, "height": {"type": "number", "exclusiveMinimum": 0},
            "position": vector(), "motion": motion, "trail": {"type": "boolean"},
            "points": {"type": "array", "minItems": 2, "maxItems": 300, "items": vector()}
    });
    let entity_variant = |shape: &str, extra_required: &[&str]| {
        let mut properties = entity_properties.clone();
        properties["shape"] = json!({"const": shape});
        let mut required = vec![
            "id", "label", "shape", "color", "size", "position", "motion", "trail",
        ];
        required.extend_from_slice(extra_required);
        json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false})
    };
    let entity = json!({"oneOf": [
        entity_variant("sphere", &[]), entity_variant("text", &[]),
        entity_variant("box", &["height"]),
        entity_variant("line", &["points"]), entity_variant("polyline", &["points"])
    ]});
    let bounds = json!({
        "type": "object",
        "properties": {"xMin": {"type": "number"}, "xMax": {"type": "number"}, "yMin": {"type": "number"}, "yMax": {"type": "number"}, "zMin": {"const": -1}, "zMax": {"const": 1}},
        "required": ["xMin", "xMax", "yMin", "yMax", "zMin", "zMax"], "additionalProperties": false
    });
    let scene = json!({
        "type": "object",
        "properties": {
            "duration": {"type": "number", "minimum": 0.5, "maximum": 30}, "bounds": bounds,
            "groundY": {"anyOf": [{"type": "number"}, {"type": "null"}]}, "caption": {"type": "string"},
            "entities": {"type": "array", "minItems": 1, "maxItems": 50, "items": entity}
        },
        "required": ["duration", "bounds", "groundY", "caption", "entities"], "additionalProperties": false
    });
    json!({
        "type": "object",
        "properties": {
            "title": {"type": "string", "minLength": 1}, "summary": {"type": "string", "minLength": 1},
            "analysis": analysis, "assumptions": string_array(), "warnings": string_array(), "prompt": {"type": "string"},
            "scene": {"anyOf": [{"type": "null"}, scene]}
        },
        "required": ["title", "summary", "analysis", "assumptions", "warnings", "prompt", "scene"],
        "additionalProperties": false
    })
}

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    provider: Arc<dyn AiProvider>,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config,
            provider: Arc::new(HttpAiProvider::new()),
        }
    }

    pub fn with_provider(mut self, provider: Arc<dyn AiProvider>) -> Self {
        self.provider = provider;
        self
    }
}

pub fn app_router(state: AppState) -> Router {
    let index = state.config.static_root.join("index.html");
    let video = state.config.static_root.join("video.html");
    let assets = state.config.static_root.join("assets");
    Router::new()
        .merge(crate::video::routes())
        .route("/api/status", get(status))
        .route("/api/demo", get(demo))
        .route("/api/analyze", post(analyze))
        .route("/favicon.ico", get(|| async { StatusCode::NO_CONTENT }))
        .route_service("/", ServeFile::new(index.clone()))
        .route_service("/classic", ServeFile::new(index))
        .route_service("/video", ServeFile::new(video))
        .nest_service("/assets", ServeDir::new(assets))
        .with_state(state)
}

async fn status(State(state): State<AppState>) -> Json<Value> {
    let api_available = state.config.cloud.api_key.is_some();
    let local_available = state.config.local.is_some();
    let default_provider = if api_available {
        Some("api")
    } else if local_available {
        Some("local")
    } else {
        None
    };
    Json(json!({
        "providers": {
            "api": {"available": api_available, "model": state.config.cloud.model},
            "local": {
                "available": local_available,
                "model": state.config.local.as_ref().map(|config| config.model.as_str())
            }
        },
        "defaultProvider": default_provider,
    }))
}

async fn demo() -> Response {
    let mut value = serde_json::to_value(demo_response()).expect("demo response serializes");
    value
        .as_object_mut()
        .unwrap()
        .insert("source".to_owned(), json!("demo"));
    Json(value).into_response()
}

#[derive(Deserialize)]
struct AnalyzeRequest {
    problem: String,
    provider: String,
}

async fn analyze(State(state): State<AppState>, Json(request): Json<AnalyzeRequest>) -> Response {
    let problem = request.problem.trim();
    if !(15..=6000).contains(&problem.chars().count()) {
        return error(
            StatusCode::BAD_REQUEST,
            "Đề bài phải có từ 15 đến 6.000 ký tự.",
        );
    }
    let selected_config = match request.provider.as_str() {
        "api" if state.config.cloud.api_key.is_some() => &state.config.cloud,
        "local" if state.config.local.is_some() => state.config.local.as_ref().unwrap(),
        "api" | "local" => {
            return error(
                StatusCode::BAD_REQUEST,
                "Nguồn AI đã chọn hiện không khả dụng.",
            );
        }
        _ => return error(StatusCode::BAD_REQUEST, "Nguồn AI không hợp lệ."),
    };
    let provider_response = match state.provider.analyze(selected_config, problem).await {
        Ok(response) => response,
        Err(ProviderError::Timeout) => {
            return error(
                StatusCode::GATEWAY_TIMEOUT,
                "API AI chưa phản hồi trong thời gian cho phép.",
            );
        }
        Err(ProviderError::Truncated) => {
            return error(
                StatusCode::BAD_GATEWAY,
                "AI đã hết ngân sách token trước khi trả đủ cảnh Three.js. Cảnh chưa được dựng; hãy rút gọn yêu cầu hoặc dùng model phù hợp hơn.",
            );
        }
        Err(ProviderError::Request(_)) | Err(ProviderError::ResponseTooLarge) => {
            return error(
                StatusCode::BAD_GATEWAY,
                "Không thể nhận cảnh hợp lệ từ nhà cung cấp AI.",
            );
        }
    };
    if provider_response.content.len() > MAX_PROVIDER_BYTES
        || (selected_config.redact_api_key
            && selected_config.api_key.as_deref().is_some_and(|key| {
                !key.is_empty()
                    && (provider_response.content.contains(key)
                        || provider_response.model.contains(key))
            }))
    {
        return error(
            StatusCode::BAD_GATEWAY,
            "Không thể nhận cảnh hợp lệ từ nhà cung cấp AI.",
        );
    }
    let cleaned = provider_response
        .content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    let mut raw: Value = match serde_json::from_str(cleaned) {
        Ok(value) => value,
        Err(_) => {
            return error(
                StatusCode::BAD_GATEWAY,
                "AI trả JSON sai định dạng; không có cảnh thay thế.",
            );
        }
    };
    canonicalize_2d(&mut raw);
    let validated = match validate_response(raw) {
        Ok(value) => value,
        Err(reason) => {
            eprintln!("AI scene validation failed: {reason}");
            return error(
                StatusCode::BAD_GATEWAY,
                "AI trả cảnh không hợp lệ; không có cảnh thay thế.",
            );
        }
    };
    let mut value = serde_json::to_value(validated).expect("validated response serializes");
    let object = value.as_object_mut().unwrap();
    object.insert("source".to_owned(), json!("ai"));
    object.insert("problem".to_owned(), json!(problem));
    object.insert("providerModel".to_owned(), json!(provider_response.model));
    Json(value).into_response()
}

fn canonicalize_2d(raw: &mut Value) {
    let Some(scene) = raw.get_mut("scene").and_then(Value::as_object_mut) else {
        return;
    };
    if let Some(bounds) = scene.get_mut("bounds").and_then(Value::as_object_mut) {
        bounds.insert("zMin".to_owned(), json!(-1));
        bounds.insert("zMax".to_owned(), json!(1));
    }
    let Some(entities) = scene.get_mut("entities").and_then(Value::as_array_mut) else {
        return;
    };
    for entity in entities {
        force_vector_2d(entity.get_mut("position"));
        if let Some(points) = entity.get_mut("points").and_then(Value::as_array_mut) {
            for point in points {
                force_vector_2d(Some(point));
            }
        }
        let Some(motion) = entity.get_mut("motion").and_then(Value::as_object_mut) else {
            continue;
        };
        for key in ["velocity", "acceleration", "amplitude"] {
            force_vector_2d(motion.get_mut(key));
        }
        if let Some(frames) = motion.get_mut("frames").and_then(Value::as_array_mut) {
            for frame in frames {
                force_vector_2d(Some(frame));
            }
        }
    }
}

fn force_vector_2d(value: Option<&mut Value>) {
    if let Some(vector) = value.and_then(Value::as_object_mut) {
        vector.insert("z".to_owned(), json!(0));
    }
}

fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({"error": message, "source": null}))).into_response()
}

fn demo_response() -> ValidatedResponse {
    validate_response(json!({
        "title": "Hai vật rơi trong chân không",
        "summary": "Hai vật có khối lượng khác nhau nhưng cùng gia tốc nên chạm đất đồng thời sau 2 giây.",
        "analysis": {
            "givens": ["h = 20 m", "g = 10 m/s²", "v₀ = 0"],
            "questions": ["Hai vật chạm đất khi nào?"],
            "principles": ["h = gt²/2"],
            "calculations": ["t = √(2h/g) = 2 s"],
            "answers": ["Cả hai chạm đất tại t = 2 s."],
            "visualPlan": ["Hai hình cầu bằng kích thước rơi song song."]
        },
        "assumptions": ["Chân không, bỏ qua lực cản không khí."],
        "warnings": [],
        "prompt": "Two equal-size educational spheres falling side by side in vacuum from 20 metres.",
        "scene": {
            "duration": 4.0,
            "bounds": {"xMin": -5.0, "xMax": 5.0, "yMin": -1.0, "yMax": 22.0, "zMin": -1.0, "zMax": 1.0},
            "groundY": 0.0,
            "caption": "Chân không · h = 20 m · g = 10 m/s²",
            "entities": [
                {"id": "iron", "label": "Sắt · 5 kg", "shape": "sphere", "color": "#FF826E", "size": 0.55, "position": {"x": -1.6, "y": 20.0, "z": 0.0}, "motion": {"kind": "ballistic", "velocity": {"x": 0.0, "y": 0.0, "z": 0.0}, "acceleration": {"x": 0.0, "y": -10.0, "z": 0.0}, "stopAtGround": true}, "trail": true},
                {"id": "plastic", "label": "Nhựa · 0,5 kg", "shape": "sphere", "color": "#52D6D3", "size": 0.55, "position": {"x": 1.6, "y": 20.0, "z": 0.0}, "motion": {"kind": "ballistic", "velocity": {"x": 0.0, "y": 0.0, "z": 0.0}, "acceleration": {"x": 0.0, "y": -10.0, "z": 0.0}, "stopAtGround": true}, "trail": true}
            ]
        }
    })).expect("built-in demo is valid")
}
