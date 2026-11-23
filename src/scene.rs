use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidatedResponse {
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
    pub duration: f64,
    pub bounds: Bounds,
    pub ground_y: Option<f64>,
    #[serde(default)]
    pub caption: String,
    pub entities: Vec<Entity>,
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
        return Ok(response);
    };
    if !(0.5..=30.0).contains(&scene.duration) || !scene.duration.is_finite() {
        return Err("Thời lượng cảnh phải từ 0,5 đến 30 giây.".to_owned());
    }
    if !valid_bounds(scene.bounds) {
        return Err("Giới hạn không gian của cảnh không hợp lệ.".to_owned());
    }
    if scene.entities.is_empty() || scene.entities.len() > 50 {
        return Err("Cảnh phải có từ 1 đến 50 vật thể.".to_owned());
    }

    let mut ids = HashSet::new();
    for entity in &scene.entities {
        if entity.id.trim().is_empty() || !ids.insert(entity.id.as_str()) {
            return Err("ID vật thể bị thiếu hoặc trùng lặp.".to_owned());
        }
        if !["sphere", "box", "cylinder", "line", "polyline", "text"]
            .contains(&entity.shape.as_str())
        {
            return Err(format!("Hình dạng '{}' chưa được hỗ trợ.", entity.shape));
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
        validate_motion(entity, scene)?;
    }
    Ok(response)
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
            if *stop_at_ground
                && scene
                    .ground_y
                    .is_none_or(|ground| entity.position.y < ground)
            {
                return Err(format!("Vật '{}' thiếu mặt đất hợp lệ.", entity.id));
            }
            Ok(())
        }
        Motion::Harmonic {
            amplitude,
            omega,
            phase,
        } => {
            if !valid_vector(*amplitude) || !omega.is_finite() || *omega < 0.0 || !phase.is_finite()
            {
                return Err(format!("Dao động của '{}' không hợp lệ.", entity.id));
            }
            Ok(())
        }
        Motion::Keyframes { frames } => {
            if frames.len() < 2 || frames.len() > 300 || frames[0].t != 0.0 {
                return Err(format!("Mốc chuyển động của '{}' không hợp lệ.", entity.id));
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

pub fn contact_time(entity: &Entity, ground_y: f64) -> f64 {
    let Motion::Ballistic {
        velocity,
        acceleration,
        ..
    } = entity.motion
    else {
        return f64::INFINITY;
    };
    let height = entity.position.y - ground_y;
    if height == 0.0 && velocity.y <= 0.0 {
        return 0.0;
    }
    if acceleration.y.abs() < 1e-12 {
        return if velocity.y < 0.0 {
            -height / velocity.y
        } else {
            f64::INFINITY
        };
    }
    let discriminant = velocity.y * velocity.y - 2.0 * acceleration.y * height;
    if discriminant < 0.0 {
        return f64::INFINITY;
    }
    let root = discriminant.sqrt();
    [
        (-velocity.y + root) / acceleration.y,
        (-velocity.y - root) / acceleration.y,
    ]
    .into_iter()
    .filter(|time| *time >= 0.0 && velocity.y + acceleration.y * time <= 0.0)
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
            let wave = (omega * time + phase).cos();
            Vector3 {
                x: entity.position.x + amplitude.x * wave,
                y: entity.position.y + amplitude.y * wave,
                z: entity.position.z + amplitude.z * wave,
            }
        }
        Motion::Keyframes { frames } => interpolate_frames(frames, time),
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
