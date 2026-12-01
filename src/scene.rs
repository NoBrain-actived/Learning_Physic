use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidatedResponse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simulation: Option<crate::simulation::SimulationSpec>,
    pub title: String,
    pub summary: String,
    pub analysis: Analysis,
    #[serde(default)]
    pub assumptions: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub prompt: String,
    pub scene: Option<Scene>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blender: Option<BlenderAsset>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlenderAsset {
    pub job_id: String,
    pub url: String,
    pub version: String,
    pub entity_ids: Vec<String>,
    #[serde(default)]
    pub geometry_hash: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    #[serde(default)]
    pub givens: Vec<String>,
    #[serde(default)]
    pub questions: Vec<String>,
    #[serde(default)]
    pub principles: Vec<String>,
    #[serde(default)]
    pub calculations: Vec<String>,
    #[serde(default)]
    pub answers: Vec<String>,
    #[serde(default)]
    pub visual_plan: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimension: Option<String>,
    pub duration: f64,
    pub bounds: Bounds,
    pub ground_y: Option<f64>,
    #[serde(default)]
    pub caption: String,
    pub entities: Vec<Entity>,
    /// Optional geometric assertions supplied with the scene, checked throughout its timeline.
    #[serde(default)]
    pub constraints: Vec<GeometryConstraint>,
}
impl Scene {
    pub fn is_3d(&self) -> bool {
        self.dimension.as_deref() == Some("3d")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum GeometryConstraint {
    Distance {
        a: String,
        b: String,
        value: f64,
        #[serde(default = "default_tolerance")]
        tolerance: f64,
    },
    Perpendicular {
        a: String,
        b: String,
    },
    Parallel {
        a: String,
        b: String,
    },
    OnLine {
        point: String,
        line: String,
    },
}
fn default_tolerance() -> f64 {
    0.01
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bounds {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
    #[serde(default = "default_z_min")]
    pub z_min: f64,
    #[serde(default = "default_z_max")]
    pub z_max: f64,
}

const fn default_z_min() -> f64 {
    -5.0
}
const fn default_z_max() -> f64 {
    5.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entity {
    pub id: String,
    #[serde(default)]
    pub label: String,
    pub shape: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_size")]
    pub size: f64,
    #[serde(default = "default_height")]
    pub height: f64,
    pub position: Vector3,
    pub motion: Motion,
    #[serde(default)]
    pub trail: bool,
    #[serde(default)]
    pub points: Vec<Vector3>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<Vector3>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation: Vector3,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angular_velocity: Vector3,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<ModelPart>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelPart {
    pub shape: String,
    #[serde(default)]
    pub position: Vector3,
    pub dimensions: Vector3,
    #[serde(default)]
    pub rotation: Vector3,
    #[serde(default = "default_color")]
    pub color: String,
}
fn is_zero(v: &Vector3) -> bool {
    v.x == 0.0 && v.y == 0.0 && v.z == 0.0
}

fn default_color() -> String {
    "#52D6D3".to_owned()
}
const fn default_size() -> f64 {
    0.5
}
const fn default_height() -> f64 {
    1.0
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Vector3 {
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub z: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Motion {
    Static,
    Ballistic {
        velocity: Vector3,
        acceleration: Vector3,
        #[serde(default, rename = "stopAtGround")]
        stop_at_ground: bool,
    },
    Harmonic {
        amplitude: Vector3,
        omega: f64,
        phase: f64,
    },
    Keyframes {
        frames: Vec<Keyframe>,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Keyframe {
    pub t: f64,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub z: f64,
}

pub fn validate_response(value: Value) -> Result<ValidatedResponse, String> {
    let response: ValidatedResponse = serde_json::from_value(value)
        .map_err(|error| format!("JSON cảnh không đúng cấu trúc: {error}"))?;

    if response.title.trim().is_empty() || response.summary.trim().is_empty() {
        return Err("AI thiếu tiêu đề hoặc tóm tắt.".to_owned());
    }
    let Some(scene) = response.scene.as_ref() else {
        if response.blender.is_some() || response.simulation.is_some() {
            return Err("Asset Blender cần scene 3D.".into());
        }
        return Ok(response);
    };
    if scene
        .dimension
        .as_deref()
        .is_some_and(|v| v != "2d" && v != "3d")
    {
        return Err("dimension chỉ nhận 2d hoặc 3d.".into());
    }
    if !(0.5..=30.0).contains(&scene.duration) || !scene.duration.is_finite() {
        return Err("Thời lượng cảnh phải từ 0,5 đến 30 giây.".to_owned());
    }
    if !valid_bounds(scene.bounds) {
        return Err("Giới hạn không gian của cảnh không hợp lệ.".to_owned());
    }
    if !scene.is_3d() && (scene.bounds.z_min > 0.0 || scene.bounds.z_max < 0.0) {
        return Err("Bounds 2D phải chứa mặt phẳng z=0.".into());
    }
    if scene.entities.is_empty() || scene.entities.len() > 50 {
        return Err("Cảnh phải có từ 1 đến 50 vật thể.".to_owned());
    }
    if scene.is_3d()
        && (scene
            .entities
            .iter()
            .map(|e| e.parts.len().max(1))
            .sum::<usize>()
            > 512
            || [
                scene.bounds.x_min,
                scene.bounds.x_max,
                scene.bounds.y_min,
                scene.bounds.y_max,
                scene.bounds.z_min,
                scene.bounds.z_max,
            ]
            .iter()
            .any(|v| v.abs() > 1e6))
    {
        return Err("Cảnh 3D giới hạn 512 bộ phận và bounds ±1.000.000m.".into());
    }
    if scene
        .ground_y
        .is_some_and(|y| !y.is_finite() || y < scene.bounds.y_min || y > scene.bounds.y_max)
    {
        return Err("Mặt đất phải nằm trong bounds và có tọa độ hữu hạn.".into());
    }
    if scene.bounds.x_max - scene.bounds.x_min < 1e-6
        || scene.bounds.y_max - scene.bounds.y_min < 1e-6
    {
        return Err("Khung hình quá nhỏ để hiển thị ổn định.".into());
    }

    let mut ids = HashSet::new();
    for entity in &scene.entities {
        if entity.id.trim().is_empty() || !ids.insert(entity.id.as_str()) {
            return Err("ID vật thể bị thiếu hoặc trùng lặp.".to_owned());
        }
        if !(scene.is_3d() && entity.shape == "model")
            && !["sphere", "box", "cylinder", "line", "polyline", "text"]
                .contains(&entity.shape.as_str())
        {
            return Err(format!("Hình dạng '{}' chưa được hỗ trợ.", entity.shape));
        }
        if !scene.is_3d()
            && (has_nonzero_z(entity)
                || entity.dimensions.is_some()
                || entity.rotation.x != 0.0
                || entity.rotation.y != 0.0
                || !entity.rotation.z.is_finite()
                || entity.rotation.z.abs() > 10000.0
                || (entity.rotation.z != 0.0
                    && !response.simulation.as_ref().is_some_and(|s| {
                        s.bodies.iter().any(|b| b.entity_id == entity.id)
                            && ["box", "sphere", "cylinder"].contains(&entity.shape.as_str())
                    }))
                || !is_zero(&entity.angular_velocity)
                || !entity.parts.is_empty())
        {
            return Err(format!(
                "Cảnh 2D không hỗ trợ tọa độ z khác 0 ('{}').",
                entity.id
            ));
        }
        if scene.is_3d() {
            validate_3d_entity(entity)?;
        }
        if !valid_vector(entity.position) || !entity.size.is_finite() || entity.size <= 0.0 {
            return Err(format!(
                "Kích thước hoặc vị trí của '{}' không hợp lệ.",
                entity.id
            ));
        }
        if !valid_color(&entity.color) {
            return Err(format!("Màu của '{}' phải có dạng #RRGGBB.", entity.id));
        }
        if ["box", "cylinder"].contains(&entity.shape.as_str())
            && (!entity.height.is_finite() || entity.height <= 0.0)
        {
            return Err(format!("Vật '{}' phải có chiều cao dương.", entity.id));
        }
        if ["line", "polyline"].contains(&entity.shape.as_str())
            && (!(2..=300).contains(&entity.points.len())
                || !entity.points.iter().copied().all(valid_vector))
        {
            return Err(format!(
                "Đường '{}' phải có từ 2 đến 300 điểm hợp lệ.",
                entity.id
            ));
        }
        if ["line", "polyline"].contains(&entity.shape.as_str())
            && entity.points.iter().skip(1).all(|point| {
                point.x == entity.points[0].x
                    && point.y == entity.points[0].y
                    && (!scene.is_3d() || point.z == entity.points[0].z)
            })
        {
            return Err(format!("Đường '{}' có độ dài bằng 0.", entity.id));
        }
        validate_motion(entity, scene)?;
        validate_extent(entity, scene)?;
    }
    validate_constraints(scene)?;
    if let Some(asset) = &response.blender {
        let expected: HashSet<_> = scene.entities.iter().map(|e| e.id.as_str()).collect();
        let actual: HashSet<_> = asset.entity_ids.iter().map(String::as_str).collect();
        if asset.geometry_hash != geometry_fingerprint(scene)
            || !scene.is_3d()
            || !crate::tasks::valid_id(&asset.job_id)
            || asset.url != format!("/api/blender/models/{}", asset.job_id)
            || actual != expected
            || asset.entity_ids.len() != expected.len()
        {
            return Err("Asset Blender phải dùng route nội bộ và đủ ID vật thể 3D.".into());
        }
    }
    if let Some(spec) = &response.simulation {
        crate::simulation::validate(spec, scene, None)?;
    }
    Ok(response)
}

fn valid_dimensions(v: Vector3) -> bool {
    valid_vector(v) && [v.x, v.y, v.z].iter().all(|x| *x > 0.0 && *x <= 10000.0)
}
fn validate_3d_entity(e: &Entity) -> Result<(), String> {
    if [
        e.rotation.x,
        e.rotation.y,
        e.rotation.z,
        e.angular_velocity.x,
        e.angular_velocity.y,
        e.angular_velocity.z,
    ]
    .iter()
    .any(|v| !v.is_finite() || v.abs() > 10000.)
    {
        return Err("Góc/tốc độ quay 3D phải hữu hạn và trong ±10000.".into());
    }
    if e.id.len() > 64
        || !e
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        || !valid_vector(e.rotation)
        || !valid_vector(e.angular_velocity)
    {
        return Err("ID/rotation/angularVelocity 3D không hợp lệ.".into());
    }
    if e.dimensions.is_some_and(|v| !valid_dimensions(v)) {
        return Err("dimensions 3D phải dương, hữu hạn, tối đa 10000m.".into());
    }
    if !["text", "line", "polyline"].contains(&e.shape.as_str()) && e.dimensions.is_none() {
        return Err("Vật thể đặc 3D cần dimensions XYZ rõ ràng.".into());
    }
    if e.parts.len() > 64
        || (e.shape == "model" && e.parts.is_empty())
        || (e.shape != "model" && !e.parts.is_empty())
    {
        return Err("Model 3D cần 1-64 parts; chỉ shape model mới có parts.".into());
    }
    for p in &e.parts {
        if !["box", "sphere", "cylinder", "cone", "torus"].contains(&p.shape.as_str())
            || !valid_dimensions(p.dimensions)
            || !valid_vector(p.position)
            || !valid_vector(p.rotation)
            || !valid_color(&p.color)
        {
            return Err("Part 3D không đúng contract.".into());
        }
    }
    if matches!(
        e.motion,
        Motion::Ballistic {
            stop_at_ground: true,
            ..
        }
    ) && (e.shape == "model" || !is_zero(&e.rotation) || !is_zero(&e.angular_velocity))
    {
        return Err("Dừng tại mặt đất 3D hiện chỉ hỗ trợ primitive không xoay; model cần keyframes/solver riêng.".into());
    }
    Ok(())
}
pub fn geometry_fingerprint(scene: &Scene) -> String {
    let geometry:Vec<_>=scene.entities.iter().map(|e|serde_json::json!({"id":e.id,"shape":e.shape,"color":e.color,"size":e.size,"height":e.height,"dimensions":e.dimensions,"points":e.points,"parts":e.parts})).collect();
    let bytes = serde_json::to_vec(&geometry).unwrap_or_default();
    let hash = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ (*b as u64)).wrapping_mul(0x100000001b3)
    });
    format!("{hash:016x}")
}

fn has_nonzero_z(entity: &Entity) -> bool {
    entity.position.z != 0.0
        || entity.points.iter().any(|point| point.z != 0.0)
        || match &entity.motion {
            Motion::Static => false,
            Motion::Ballistic {
                velocity,
                acceleration,
                ..
            } => velocity.z != 0.0 || acceleration.z != 0.0,
            Motion::Harmonic { amplitude, .. } => amplitude.z != 0.0,
            Motion::Keyframes { frames } => frames.iter().any(|frame| frame.z != 0.0),
        }
}

fn valid_bounds(bounds: Bounds) -> bool {
    [
        bounds.x_min,
        bounds.x_max,
        bounds.y_min,
        bounds.y_max,
        bounds.z_min,
        bounds.z_max,
    ]
    .into_iter()
    .all(f64::is_finite)
        && bounds.x_max > bounds.x_min
        && bounds.y_max > bounds.y_min
        && bounds.z_max > bounds.z_min
        && (bounds.x_max - bounds.x_min).is_finite()
        && (bounds.y_max - bounds.y_min).is_finite()
        && (bounds.z_max - bounds.z_min).is_finite()
}

fn valid_vector(vector: Vector3) -> bool {
    [vector.x, vector.y, vector.z]
        .into_iter()
        .all(f64::is_finite)
}

fn valid_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn validate_motion(entity: &Entity, scene: &Scene) -> Result<(), String> {
    match &entity.motion {
        Motion::Static => Ok(()),
        Motion::Ballistic {
            velocity,
            acceleration,
            stop_at_ground,
        } => {
            if !valid_vector(*velocity) || !valid_vector(*acceleration) {
                return Err(format!("Chuyển động của '{}' không hợp lệ.", entity.id));
            }
            if *stop_at_ground {
                let Some(ground) = scene.ground_y else {
                    return Err(format!("Vật '{}' thiếu mặt đất hợp lệ.", entity.id));
                };
                let bottom = entity.position.y + lower_y(entity);
                if !bottom.is_finite() || bottom < ground - 1e-8 {
                    return Err(format!("Vật '{}' thiếu mặt đất hợp lệ.", entity.id));
                }
            }
            Ok(())
        }
        Motion::Harmonic {
            amplitude,
            omega,
            phase,
        } => {
            if !valid_vector(*amplitude)
                || !omega.is_finite()
                || *omega < 0.0
                || !phase.is_finite()
                || !(*omega * scene.duration).is_finite()
            {
                return Err(format!("Dao động của '{}' không hợp lệ.", entity.id));
            }
            Ok(())
        }
        Motion::Keyframes { frames } => {
            if frames.len() < 2 || frames.len() > 300 || frames[0].t != 0.0 {
                return Err(format!("Mốc chuyển động của '{}' không hợp lệ.", entity.id));
            }
            let first = &frames[0];
            if (first.x - entity.position.x).abs() > 1e-7
                || (first.y - entity.position.y).abs() > 1e-7
                || (first.z - entity.position.z).abs() > 1e-7
            {
                return Err(format!("Vị trí '{}' phải trùng keyframe đầu.", entity.id));
            }
            if (frames.last().unwrap().t - scene.duration).abs() > 1e-7 {
                return Err(format!(
                    "Keyframe cuối của '{}' phải kết thúc tại duration (thêm frame giữ hình nếu cần).",
                    entity.id
                ));
            }
            for (index, frame) in frames.iter().enumerate() {
                if !frame.t.is_finite()
                    || frame.t < 0.0
                    || frame.t > scene.duration
                    || ![frame.x, frame.y, frame.z].into_iter().all(f64::is_finite)
                    || (index > 0 && frame.t <= frames[index - 1].t)
                {
                    return Err(format!(
                        "Các mốc của '{}' phải tăng dần trong thời lượng cảnh.",
                        entity.id
                    ));
                }
            }
            Ok(())
        }
    }
}

// Analytic extrema: no frame-rate sampling gaps for ballistic/keyframe bounds.
fn axis_range(entity: &Entity, duration: f64, ground: Option<f64>, axis: usize) -> (f64, f64) {
    let component = |v: Vector3| [v.x, v.y, v.z][axis];
    let origin = component(entity.position);
    match &entity.motion {
        Motion::Static => (origin, origin),
        Motion::Keyframes { frames } => {
            frames
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), f| {
                    let v = [f.x, f.y, f.z][axis];
                    (lo.min(v), hi.max(v))
                })
        }
        Motion::Ballistic {
            velocity,
            acceleration,
            stop_at_ground,
        } => {
            let end = if *stop_at_ground {
                ground.map_or(duration, |g| duration.min(contact_time(entity, g)))
            } else {
                duration
            };
            let v = component(*velocity);
            let a = component(*acceleration);
            let at = |t: f64| origin + v * t + 0.5 * a * t * t;
            let (mut lo, mut hi) = (origin.min(at(end)), origin.max(at(end)));
            if a.abs() > 1e-12 {
                let peak = -v / a;
                if peak > 0.0 && peak < end {
                    lo = lo.min(at(peak));
                    hi = hi.max(at(peak));
                }
            }
            (lo, hi)
        }
        Motion::Harmonic {
            amplitude,
            omega,
            phase,
        } => {
            let amp = component(*amplitude);
            if *omega == 0.0 {
                let v = origin + amp * phase.cos();
                return (v, v);
            }
            let start = phase.rem_euclid(std::f64::consts::TAU);
            let span = omega * duration;
            if span >= std::f64::consts::TAU {
                return (origin - amp.abs(), origin + amp.abs());
            }
            let end = start + span;
            let (mut lo, mut hi) = (
                (origin + amp * start.cos()).min(origin + amp * end.cos()),
                (origin + amp * start.cos()).max(origin + amp * end.cos()),
            );
            let first = (start / std::f64::consts::PI).ceil() as i64;
            let last = (end / std::f64::consts::PI).floor() as i64;
            for k in first..=last {
                let v = origin + if k % 2 == 0 { amp } else { -amp };
                lo = lo.min(v);
                hi = hi.max(v);
            }
            (lo, hi)
        }
    }
}
fn validate_extent(entity: &Entity, scene: &Scene) -> Result<(), String> {
    if scene.is_3d() {
        return validate_3d_extent(entity, scene);
    }
    for axis in 0..2 {
        let (mut lo, mut hi) = axis_range(entity, scene.duration, scene.ground_y, axis);
        match entity.shape.as_str() {
            "line" | "polyline" => {
                let points = entity
                    .points
                    .iter()
                    .map(|p| if axis == 0 { p.x } else { p.y });
                let (pmin, pmax) = points.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                    (a.min(v), b.max(v))
                });
                lo += pmin;
                hi += pmax;
            }
            "text" => {} // Pixel-sized labels are fitted by the renderer, not world geometry.
            "box" => {
                let radius = if axis == 0 {
                    entity.size / 2.0
                } else {
                    entity.height / 2.0
                };
                lo -= radius;
                hi += radius;
            }
            "cylinder" => {
                let radius = if axis == 0 {
                    entity.size
                } else {
                    entity.height / 2.0
                };
                lo -= radius;
                hi += radius;
            }
            _ => {
                lo -= entity.size;
                hi += entity.size;
            }
        }
        if entity.rotation.z != 0.0 {
            let (rx, ry) = match entity.shape.as_str() {
                "box" => (entity.size / 2., entity.height / 2.),
                "cylinder" => (entity.size, entity.height / 2.),
                _ => (entity.size, entity.size),
            };
            let (sin, cos) = entity.rotation.z.sin_cos();
            let old = if axis == 0 { rx } else { ry };
            let rotated = if axis == 0 {
                rx * cos.abs() + ry * sin.abs()
            } else {
                rx * sin.abs() + ry * cos.abs()
            };
            lo += old - rotated;
            hi += rotated - old;
        }
        let (min, max) = if axis == 0 {
            (scene.bounds.x_min, scene.bounds.x_max)
        } else {
            (scene.bounds.y_min, scene.bounds.y_max)
        };
        let epsilon = ((max - min) * 1e-8).max(1e-7);
        if !lo.is_finite() || !hi.is_finite() || lo < min - epsilon || hi > max + epsilon {
            return Err(format!(
                "Vật '{}' ra ngoài khung trên trục {}: [{lo:.4}, {hi:.4}], bounds [{min:.4}, {max:.4}].",
                entity.id,
                if axis == 0 { "X" } else { "Y" }
            ));
        }
    }
    Ok(())
}
fn validate_3d_extent(e: &Entity, s: &Scene) -> Result<(), String> {
    let mut lo = [0.0_f64; 3];
    let mut hi = [0.0_f64; 3];
    let mut points = Vec::new();
    if ["line", "polyline"].contains(&e.shape.as_str()) {
        points.extend(e.points.iter().map(|p| [p.x, p.y, p.z]));
    } else if e.shape != "text" {
        let part_points = |pos: Vector3, d: Vector3, r: Vector3| {
            let half = if is_zero(&r) {
                [d.x / 2., d.y / 2., d.z / 2.]
            } else {
                let radius = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt() / 2.;
                [radius; 3]
            };
            let mut out = Vec::new();
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    for z in [-1., 1.] {
                        out.push([
                            pos.x + x * half[0],
                            pos.y + y * half[1],
                            pos.z + z * half[2],
                        ]);
                    }
                }
            }
            out
        };
        if e.shape == "model" {
            for p in &e.parts {
                points.extend(part_points(p.position, p.dimensions, p.rotation));
            }
        } else {
            points.extend(part_points(
                Vector3::default(),
                e.dimensions.unwrap(),
                Vector3::default(),
            ));
        }
    }
    if !is_zero(&e.rotation) || !is_zero(&e.angular_velocity) {
        let radius = points
            .iter()
            .map(|p| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt())
            .fold(0.0_f64, f64::max);
        lo = [-radius; 3];
        hi = [radius; 3];
    } else {
        for p in points {
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
    }
    for axis in 0..3 {
        let (min, max) = axis_range(e, s.duration, s.ground_y, axis);
        let bmin = [s.bounds.x_min, s.bounds.y_min, s.bounds.z_min][axis];
        let bmax = [s.bounds.x_max, s.bounds.y_max, s.bounds.z_max][axis];
        if min + lo[axis] < bmin - 1e-7 || max + hi[axis] > bmax + 1e-7 {
            return Err(format!(
                "Vật '{}' ra ngoài bounds 3D trên trục {}.",
                e.id, axis
            ));
        }
    }
    Ok(())
}
fn validate_constraints(scene: &Scene) -> Result<(), String> {
    if scene.is_3d()
        && scene
            .constraints
            .iter()
            .any(|c| !matches!(c, GeometryConstraint::Distance { .. }))
    {
        return Err("3D hiện chỉ kiểm chứng ràng buộc distance tĩnh; không chấp nhận ràng buộc phẳng cho 3D.".into());
    }
    if scene.constraints.len() > 50 {
        return Err("Tối đa 50 ràng buộc hình học.".into());
    }
    let find = |id: &str| {
        scene
            .entities
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| format!("Ràng buộc tham chiếu ID '{id}' không tồn tại."))
    };
    let direction = |entity: &Entity| -> Result<(f64, f64), String> {
        if !["line", "polyline"].contains(&entity.shape.as_str()) || entity.points.len() != 2 {
            return Err(format!(
                "Ràng buộc cần đoạn thẳng hai điểm: '{}'.",
                entity.id
            ));
        }
        let a = entity.points[0];
        let b = entity.points[1];
        let (x, y) = (b.x - a.x, b.y - a.y);
        if !x.is_finite() || !y.is_finite() || !x.hypot(y).is_finite() || x.hypot(y) < 1e-9 {
            return Err("Đoạn thẳng ràng buộc có độ dài bằng 0.".into());
        }
        Ok((x, y))
    };
    for c in &scene.constraints {
        match c {
            GeometryConstraint::Distance {
                a,
                b,
                value,
                tolerance,
            } => {
                let (a, b) = (find(a)?, find(b)?);
                if !value.is_finite()
                    || *value < 0.0
                    || !tolerance.is_finite()
                    || *tolerance <= 0.0
                    || *tolerance > 0.1
                {
                    return Err("Khoảng cách/tolerance hình học không hợp lệ.".into());
                }
                // Nonlinear moving constraints need an explicit solver, not a sampling claim.
                if !matches!(a.motion, Motion::Static) || !matches!(b.motion, Motion::Static) {
                    return Err("Distance hiện chỉ kiểm chứng điểm tĩnh; không dùng cho quỹ đạo chưa có solver.".into());
                }
                let distance = (a.position.x - b.position.x)
                    .hypot(a.position.y - b.position.y)
                    .hypot(if scene.is_3d() {
                        a.position.z - b.position.z
                    } else {
                        0.0
                    });
                if !distance.is_finite() || (distance - value).abs() > *tolerance {
                    return Err(format!(
                        "Khoảng cách {}–{} không khớp dữ kiện hình học.",
                        a.id, b.id
                    ));
                }
            }
            GeometryConstraint::Parallel { a, b } | GeometryConstraint::Perpendicular { a, b } => {
                let u = direction(find(a)?)?;
                let v = direction(find(b)?)?;
                let ul = u.0.hypot(u.1);
                let vl = v.0.hypot(v.1);
                let u = (u.0 / ul, u.1 / ul);
                let v = (v.0 / vl, v.1 / vl);
                let error = if matches!(c, GeometryConstraint::Parallel { .. }) {
                    (u.0 * v.1 - u.1 * v.0).abs()
                } else {
                    (u.0 * v.0 + u.1 * v.1).abs()
                };
                if !error.is_finite() || error > 1e-5 {
                    return Err(format!("Hai đoạn '{a}' và '{b}' không thỏa ràng buộc góc."));
                }
            }
            GeometryConstraint::OnLine { point, line } => {
                let p = find(point)?;
                let l = find(line)?;
                let d = direction(l)?;
                if !matches!(p.motion, Motion::Static) || !matches!(l.motion, Motion::Static) {
                    return Err("OnLine hiện chỉ kiểm chứng hình học tĩnh.".into());
                }
                let a = l.points[0];
                let x = p.position.x - l.position.x - a.x;
                let y = p.position.y - l.position.y - a.y;
                let length = d.0.hypot(d.1);
                let error = (x * (d.1 / length) - y * (d.0 / length)).abs();
                if !error.is_finite() || error > 1e-5 {
                    return Err(format!("Điểm '{point}' không thuộc đường '{line}'."));
                }
            }
        }
    }
    Ok(())
}

/// Local bottom of the visible shape; contact uses its surface, not its center.
fn lower_y(entity: &Entity) -> f64 {
    if let Some(dimensions) = entity.dimensions {
        return -dimensions.y / 2.;
    }
    match entity.shape.as_str() {
        "sphere" => -entity.size,
        "box" | "cylinder" => -entity.height / 2.0,
        "line" | "polyline" => entity
            .points
            .iter()
            .map(|p| p.y)
            .fold(f64::INFINITY, f64::min),
        _ => 0.0,
    }
}

pub fn contact_time(entity: &Entity, ground_y: f64) -> f64 {
    let Motion::Ballistic {
        velocity,
        acceleration,
        ..
    } = entity.motion
    else {
        return f64::INFINITY;
    };
    let height = entity.position.y + lower_y(entity) - ground_y;
    if !height.is_finite() || !velocity.y.is_finite() || !acceleration.y.is_finite() {
        return f64::INFINITY;
    }
    if height == 0.0 && velocity.y <= 0.0 {
        return 0.0;
    }
    if acceleration.y == 0.0 {
        return if velocity.y < 0.0 {
            -height / velocity.y
        } else {
            f64::INFINITY
        };
    }
    let scale = velocity.y.abs().max(acceleration.y.abs()).max(height.abs());
    let normalized_velocity = velocity.y / scale;
    let normalized_acceleration = acceleration.y / scale;
    let normalized_height = height / scale;
    let quadratic = 0.5 * normalized_acceleration;
    if quadratic == 0.0 {
        if height > 0.0 && acceleration.y < 0.0 {
            let sqrt_height = height.sqrt();
            let time_scale = std::f64::consts::SQRT_2 * sqrt_height / (-acceleration.y).sqrt();
            let beta = (velocity.y / sqrt_height) * (time_scale / sqrt_height);
            if time_scale.is_finite() && beta.is_finite() {
                let sqrt_discriminant = beta.hypot(2.0);
                let scaled_time = if beta >= 0.0 {
                    beta / 2.0 + sqrt_discriminant / 2.0
                } else {
                    1.0 / (sqrt_discriminant / 2.0 - beta / 2.0)
                };
                return scaled_time * time_scale;
            }
        }
        return if velocity.y < 0.0 {
            -height / velocity.y
        } else {
            f64::INFINITY
        };
    }
    let discriminant =
        normalized_velocity.mul_add(normalized_velocity, -4.0 * quadratic * normalized_height);
    if discriminant < 0.0 {
        return f64::INFINITY;
    }
    let sqrt_discriminant = discriminant.sqrt();
    let signed_root = if normalized_velocity < 0.0 {
        -sqrt_discriminant
    } else {
        sqrt_discriminant
    };
    let q = -0.5 * (normalized_velocity + signed_root);
    let roots = if q == 0.0 {
        let root = -normalized_velocity / (2.0 * quadratic);
        [root, root]
    } else {
        [q / quadratic, normalized_height / q]
    };
    roots
        .into_iter()
        .filter(|time| {
            *time >= 0.0 && normalized_acceleration.mul_add(*time, normalized_velocity) <= 0.0
        })
        .fold(f64::INFINITY, f64::min)
}

pub fn position_at(entity: &Entity, time: f64, ground_y: Option<f64>) -> Vector3 {
    match &entity.motion {
        Motion::Static => entity.position,
        Motion::Ballistic {
            velocity,
            acceleration,
            stop_at_ground,
        } => {
            let t = if *stop_at_ground {
                ground_y.map_or(time, |ground| time.min(contact_time(entity, ground)))
            } else {
                time
            };
            Vector3 {
                x: entity.position.x + velocity.x * t + 0.5 * acceleration.x * t * t,
                y: entity.position.y + velocity.y * t + 0.5 * acceleration.y * t * t,
                z: entity.position.z + velocity.z * t + 0.5 * acceleration.z * t * t,
            }
        }
        Motion::Harmonic {
            amplitude,
            omega,
            phase,
        } => {
            let product = omega * time;
            let elapsed_phase = if product.is_finite() {
                product.rem_euclid(std::f64::consts::TAU)
            } else {
                multiply_modulo_tau(*omega, time)
            };
            let wave = (elapsed_phase + phase.rem_euclid(std::f64::consts::TAU)).cos();
            Vector3 {
                x: entity.position.x + amplitude.x * wave,
                y: entity.position.y + amplitude.y * wave,
                z: entity.position.z + amplitude.z * wave,
            }
        }
        Motion::Keyframes { frames } => interpolate_frames(frames, time),
    }
}

fn multiply_modulo_tau(left: f64, right: f64) -> f64 {
    if !left.is_finite() || !right.is_finite() {
        return f64::NAN;
    }
    let tau = std::f64::consts::TAU;
    let mut addend = left.abs().rem_euclid(tau);
    let mut integer = right.abs().floor();
    let fraction = right.abs() - integer;
    let mut result: f64 = 0.0;
    while integer >= 1.0 {
        if integer.rem_euclid(2.0) >= 1.0 {
            result = (result + addend).rem_euclid(tau);
        }
        addend = (addend * 2.0).rem_euclid(tau);
        integer = (integer / 2.0).floor();
    }
    result = (result + addend * fraction).rem_euclid(tau);
    if left.is_sign_negative() ^ right.is_sign_negative() {
        -result
    } else {
        result
    }
}

fn interpolate_frames(frames: &[Keyframe], time: f64) -> Vector3 {
    if time <= 0.0 {
        return Vector3 {
            x: frames[0].x,
            y: frames[0].y,
            z: frames[0].z,
        };
    }
    for pair in frames.windows(2) {
        let [start, end] = pair else { unreachable!() };
        if time <= end.t {
            let amount = (time - start.t) / (end.t - start.t);
            return Vector3 {
                x: start.x + (end.x - start.x) * amount,
                y: start.y + (end.y - start.y) * amount,
                z: start.z + (end.z - start.z) * amount,
            };
        }
    }
    let last = frames.last().expect("validated keyframes are non-empty");
    Vector3 {
        x: last.x,
        y: last.y,
        z: last.z,
    }
}
