//! Bounded, declarative rigid-body graphs. Never executes model-authored code.
use crate::scene::{Scene, ValidatedResponse};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SimulationSpec {
    pub version: u8,
    pub engine: String,
    pub quantities: Vec<Quantity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gravity: Option<Gravity>,
    pub bodies: Vec<Body>,
    #[serde(default)]
    pub forces: Vec<Force>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fluids: Vec<Fluid>,
    #[serde(default)]
    pub joints: Vec<Joint>,
    #[serde(default)]
    pub assumptions: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quantity {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub unit: String,
    pub source: Source,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Source {
    Given { quote: String },
    Assumption { reason: String },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gravity {
    pub magnitude: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Body {
    pub entity_id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub friction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restitution: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damping: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_velocity: Option<Velocity>,
    #[serde(default)]
    pub interactive: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collider: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Fluid {
    pub id: String,
    pub entity_id: String,
    pub density: String,
    pub bodies: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linear_drag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angular_damping: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Velocity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Xyz {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Force {
    pub id: String,
    pub body: String,
    pub direction: Xyz,
    pub magnitude: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Joint {
    pub id: String,
    pub kind: String,
    pub a: String,
    pub b: String,
    pub anchor_a: Xyz,
    pub anchor_b: Xyz,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stiffness: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damping: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<Xyz>,
}
fn norm(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn xyz(v: &Xyz) -> bool {
    [v.x, v.y, v.z]
        .iter()
        .all(|n| n.is_finite() && n.abs() <= 10000.)
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn given(q: &Quantity, quote: &str, problem: &str) -> bool {
    let quote = norm(quote);
    if quote.is_empty() || quote.len() > 320 || !norm(problem).contains(&quote) {
        return false;
    }
    if q.value == 0.
        && ((q.unit == "m/s" && ["đứng yên", "thả nhẹ"].iter().any(|v| quote.contains(v)))
            || (q.unit == "1" && quote.contains("bỏ qua ma sát")))
    {
        return true;
    }
    // A single number and its unit must appear in the cited original text.
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"^\s*([+-]?\d+(?:[.,]\d+)?)\s*(.*)$").unwrap());
    let Some(c) = re.captures(&quote) else {
        return false;
    };
    let raw = &c[1];
    // Ambiguous locale grouping is rejected rather than guessed.
    if raw.contains('.')
        && raw.split('.').nth(1).is_some_and(|s| s.len() == 3)
        && !raw.starts_with("0.")
    {
        if q.unit != "kg/m3" || !norm(problem).contains("khối lượng riêng") {
            return false;
        }
    }
    let number = if q.unit == "kg/m3"
        && raw.contains('.')
        && raw.split('.').nth(1).is_some_and(|s| s.len() == 3)
        && !raw.starts_with("0.")
    {
        raw.replace('.', "")
    } else {
        raw.replace(',', ".")
    };
    let Ok(n) = number.parse::<f64>() else {
        return false;
    };
    let unit = c[2]
        .trim()
        .replace('²', "2")
        .replace('³', "3")
        .replace(' ', "")
        .replace(r"\,", "")
        .replace(r"\;", "")
        .replace(r"\mathrm{", "")
        .replace(r"\text{", "")
        .replace('}', "");
    let (canonical, factor) = match unit.as_str() {
        "kg" => ("kg", 1.),
        "g" => ("kg", 0.001),
        "m" => ("m", 1.),
        "cm" => ("m", 0.01),
        "mm" => ("m", 0.001),
        "s" | "giây" => ("s", 1.),
        "m/s" => ("m/s", 1.),
        "km/h" => ("m/s", 1. / 3.6),
        "m/s2" | "m/s^2" => ("m/s2", 1.),
        "n" => ("N", 1.),
        "n/m" => ("N/m", 1.),
        "kg/s" => ("kg/s", 1.),
        "kg/m3" | "kg/m^3" => ("kg/m3", 1.),
        "rad" => ("rad", 1.),
        "°" => ("rad", std::f64::consts::PI / 180.),
        "1/s" => ("1/s", 1.),
        "" => ("1", 1.),
        _ => return false,
    };
    canonical == q.unit && (n * factor - q.value).abs() <= 1e-8_f64.max(q.value.abs() * 1e-8)
}
pub fn validate(
    spec: &SimulationSpec,
    scene: &Scene,
    problem: Option<&str>,
) -> Result<Vec<String>, String> {
    let fail = |s: &str| Err(format!("SimulationSpec: {s}"));
    if scene.duration > 600. {
        return fail("simulation duration exceeds 600 seconds");
    }
    if spec.version != 1 || spec.engine != "rapier3d" {
        return fail("engine/version không được hỗ trợ");
    }
    if spec.quantities.len() > 64
        || spec.bodies.is_empty()
        || spec.bodies.len() > 32
        || spec.forces.len() > 32
        || spec.joints.len() > 32
        || spec.assumptions.len() > 20
        || spec.fluids.len() > 4
    {
        return fail("vượt giới hạn đồ thị");
    }
    if let Some(p) = problem {
        let p = norm(p);
        if ["mạch điện", "thấu kính", "khúc xạ"]
            .iter()
            .any(|v| p.contains(v))
        {
            return fail("dạng bài này chưa có bộ giải được kiểm chứng; không tạo tương tác giả");
        }
        if ["bể nước", "nổi cân bằng", "archimedes", "ác-si-mét"]
            .iter()
            .any(|v| p.contains(v))
            && spec.fluids.is_empty()
        {
            return fail(
                "Bài lực nổi cần khai báo fluids thủy tĩnh, không dùng đồ thị vật rắn để giả lực nổi",
            );
        }
    }
    let mut notes=vec!["Hình học, điểm neo, tiếp xúc và lựa chọn mô hình cần giáo viên kiểm tra; kiểm tra dữ kiện không chứng nhận toàn bộ nội dung vật lí.".into()];
    let mut qs = HashMap::new();
    for q in &spec.quantities {
        if !id(&q.id)
            || q.label.trim().is_empty()
            || q.label.len() > 160
            || !q.value.is_finite()
            || q.value.abs() > 1e6
            || ![
                "kg", "m", "s", "m/s", "m/s2", "N", "N/m", "kg/s", "1", "rad", "1/s", "kg/m3",
            ]
            .contains(&q.unit.as_str())
            || qs.insert(q.id.as_str(), q).is_some()
        {
            return fail("đại lượng không hợp lệ hoặc trùng id");
        }
        match &q.source {
            Source::Given { quote } => {
                if quote.trim().is_empty()
                    || quote.len() > 320
                    || problem.is_some_and(|p| !given(q, quote, p))
                {
                    return fail("giá trị hoặc trích dẫn không khớp đề gốc / đơn vị chưa hỗ trợ");
                }
            }
            Source::Assumption { reason } => {
                if reason.trim().chars().count() < 10 || reason.len() > 500 {
                    return fail("giả định phải giải thích rõ");
                }
                notes.push(format!("{}: {}", q.label, reason));
            }
        }
    }
    let reference = |r: &str, u: &str, min: f64, max: f64| -> Result<(), String> {
        match qs.get(r) {
            Some(q) if q.unit == u && q.value >= min && q.value <= max => Ok(()),
            _ => Err(format!(
                "SimulationSpec: tham chiếu {r} sai đơn vị/phạm vi ({u})"
            )),
        }
    };
    if let Some(g) = &spec.gravity {
        reference(&g.magnitude, "m/s2", 0., 1000.)?;
    }
    let mut bodies = HashSet::new();
    for b in &spec.bodies {
        let Some(e) = scene.entities.iter().find(|e| e.id == b.entity_id) else {
            return fail("vật thể không tồn tại");
        };
        if e.angular_velocity.x != 0. || e.angular_velocity.y != 0. || e.angular_velocity.z != 0. {
            return fail("initial angular velocity is not supported by this graph version");
        }
        if !matches!(e.motion, crate::scene::Motion::Static) {
            return fail(
                "graph bodies must have static scene motion; solver owns their trajectory",
            );
        }
        if !bodies.insert(b.entity_id.as_str()) || !["dynamic", "fixed"].contains(&b.kind.as_str())
        {
            return fail("body type/id không hợp lệ");
        }
        if b.kind == "dynamic" {
            match (&b.mass, &b.density) {
                (Some(m), None) => reference(m, "kg", 1e-6, 1e6)?,
                (None, Some(rho)) => {
                    reference(rho, "kg/m3", 1e-6, 1e6)?;
                    if e.shape != "box" || !e.parts.is_empty() {
                        return fail("density mass hiện chỉ hỗ trợ box");
                    }
                    if !scene.is_3d() {
                        reference(
                            b.depth
                                .as_deref()
                                .ok_or("density body2D cần depth theo mét")?,
                            "m",
                            1e-6,
                            10000.,
                        )?;
                    }
                }
                _ => return fail("dynamic body cần đúng một trong mass hoặc density"),
            }
        } else if b.mass.is_some()
            || b.density.is_some()
            || b.depth.is_some()
            || b.initial_velocity.is_some()
            || b.interactive
        {
            return fail("fixed body không nhận mass/density/depth/velocity/interactive");
        }
        if let Some(depth) = &b.depth {
            reference(depth, "m", 1e-6, 10000.)?;
        }
        if let Some(rho) = &b.density {
            let volume = if scene.is_3d() {
                let d = e.dimensions.ok_or("density body cần dimensions")?;
                d.x * d.y * d.z
            } else {
                e.size * e.height * qs[b.depth.as_deref().unwrap()].value
            };
            let mass = volume * qs[rho.as_str()].value;
            if !mass.is_finite() || mass <= 0. || mass > 1e6 {
                return fail("khối lượng suy từ density và geometry vượt giới hạn");
            }
        }
        if scene.is_3d() && b.depth.is_some() {
            return fail("3D dùng dimensions.z, không nhận depth");
        }
        for (r, u, lo, hi) in [
            (&b.friction, "1", 0., 5.),
            (&b.restitution, "1", 0., 1.),
            (&b.damping, "1/s", 0., 100.),
        ] {
            if let Some(r) = r {
                reference(r, u, lo, hi)?;
            }
        }
        if let Some(v) = &b.initial_velocity {
            for r in [&v.x, &v.y, &v.z].into_iter().flatten() {
                reference(r, "m/s", -10000., 10000.)?;
            }
            if !scene.is_3d() && v.z.as_ref().is_some_and(|r| qs[r.as_str()].value != 0.) {
                return fail("vận tốc z phải bằng 0 trong 2D");
            }
        }
        let c = b.collider.as_deref().unwrap_or("auto");
        if !["auto", "box", "sphere", "cylinder", "none"].contains(&c) {
            return fail("collider chưa hỗ trợ");
        }
        if (!e.parts.is_empty() || e.shape == "model") && c != "box" && c != "none" {
            return fail("composite models require explicit box proxy or no collider");
        }
        if c == "auto"
            && (!e.parts.is_empty() || !["box", "sphere", "cylinder"].contains(&e.shape.as_str()))
        {
            return fail("cần khai báo collider proxy rõ ràng cho model/composite");
        }
        if (c == "sphere" || (c == "auto" && e.shape == "sphere"))
            && e.dimensions
                .as_ref()
                .is_some_and(|d| (d.x - d.y).abs() > 1e-6 || (d.x - d.z).abs() > 1e-6)
        {
            return fail("sphere requires uniform dimensions");
        }
        if (c == "cylinder" || (c == "auto" && e.shape == "cylinder"))
            && e.dimensions
                .as_ref()
                .is_some_and(|d| (d.x - d.z).abs() > 1e-6)
        {
            return fail("cylinder requires circular cross section");
        }
        if c != "auto" {
            notes.push(format!(
                "{} dùng collider {c}; kiểm tra độ khớp hình học.",
                b.entity_id
            ));
        }
    }
    let mut used_fluid_bodies = HashSet::new();
    let mut water_regions: Vec<([f64; 3], [f64; 3])> = Vec::new();
    let mut fluid_ids = HashSet::new();
    for f in &spec.fluids {
        if !id(&f.id)
            || !fluid_ids.insert(&f.id)
            || f.bodies.is_empty()
            || f.bodies.len() > 32
            || spec.gravity.is_none()
        {
            return fail("fluid id/body list/gravity không hợp lệ");
        }
        let water = scene
            .entities
            .iter()
            .find(|e| e.id == f.entity_id)
            .ok_or("fluid entity không tồn tại")?;
        if water.shape != "box"
            || !water.parts.is_empty()
            || water.rotation.x != 0.
            || water.rotation.y != 0.
            || water.rotation.z != 0.
            || !matches!(water.motion, crate::scene::Motion::Static)
            || bodies.contains(f.entity_id.as_str())
        {
            return fail("fluid phải là box nước tĩnh không xoay, không phải rigid body/collider");
        }
        let d = if scene.is_3d() {
            water.dimensions.unwrap()
        } else {
            crate::scene::Vector3 {
                x: water.size,
                y: water.height,
                z: 20000.,
            }
        };
        let p = water.position;
        let lo = [
            p.x - d.x / 2.,
            p.y - d.y / 2.,
            if scene.is_3d() {
                p.z - d.z / 2.
            } else {
                -10000.
            },
        ];
        let hi = [
            p.x + d.x / 2.,
            p.y + d.y / 2.,
            if scene.is_3d() {
                p.z + d.z / 2.
            } else {
                10000.
            },
        ];
        if water_regions
            .iter()
            .any(|(a, b)| (0..3).all(|i| hi[i].min(b[i]) - lo[i].max(a[i]) > 1e-9))
        {
            return fail("không hỗ trợ các thể tích fluid chồng lên nhau");
        }
        water_regions.push((lo, hi));
        reference(&f.density, "kg/m3", 1e-6, 1e6)?;
        if let Some(c) = &f.linear_drag {
            reference(c, "kg/s", 0., 1e5)?;
        }
        if let Some(c) = &f.angular_damping {
            reference(c, "1/s", 0., 100.)?;
        }
        for target in &f.bodies {
            if !used_fluid_bodies.insert(target) {
                return fail("mỗi body chỉ được gán một fluid");
            }
            let b = spec
                .bodies
                .iter()
                .find(|b| &b.entity_id == target)
                .ok_or("fluid tham chiếu body lạ")?;
            let e = scene.entities.iter().find(|e| &e.id == target).unwrap();
            if b.kind != "dynamic"
                || e.shape != "box"
                || !e.parts.is_empty()
                || !matches!(b.collider.as_deref(), None | Some("auto") | Some("box"))
            {
                return fail("buoyancy hiện chỉ hỗ trợ dynamic box collider");
            }
            if !scene.is_3d() {
                reference(
                    b.depth
                        .as_deref()
                        .ok_or("buoyancy2D cần depth vật theo mét")?,
                    "m",
                    1e-6,
                    10000.,
                )?;
            }
        }
        notes.push("Nước đứng yên, mặt nước và thể tích bể cố định; không sóng, nước bắn hay chuyển động bể. Hệ số cản nếu có là giả định cần kiểm tra.".into());
    }
    let mut ids = HashSet::new();
    for f in &spec.forces {
        let d = &f.direction;
        let length = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
        if !id(&f.id)
            || !ids.insert(&f.id)
            || !bodies.contains(f.body.as_str())
            || !spec
                .bodies
                .iter()
                .any(|b| b.entity_id == f.body && b.kind == "dynamic")
            || !xyz(d)
            || (length - 1.).abs() > 1e-6
            || (!scene.is_3d() && d.z != 0.)
        {
            return fail("lực phải có body động và hướng đơn vị hợp lệ");
        }
        reference(&f.magnitude, "N", 0., 1e6)?;
    }
    for j in &spec.joints {
        if !id(&j.id)
            || !ids.insert(&j.id)
            || j.a == j.b
            || !bodies.contains(j.a.as_str())
            || !bodies.contains(j.b.as_str())
            || !xyz(&j.anchor_a)
            || !xyz(&j.anchor_b)
        {
            return fail("joint/anchor/reference không hợp lệ");
        }
        match j.kind.as_str() {
            "rope" => reference(
                j.length.as_deref().ok_or("Thiếu rope length")?,
                "m",
                1e-5,
                10000.,
            )?,
            "spring" => {
                reference(
                    j.length.as_deref().ok_or("Thiếu spring length")?,
                    "m",
                    1e-5,
                    10000.,
                )?;
                reference(
                    j.stiffness.as_deref().ok_or("Thiếu spring stiffness")?,
                    "N/m",
                    0.,
                    1e6,
                )?;
                reference(
                    j.damping.as_deref().ok_or("Thiếu spring damping")?,
                    "kg/s",
                    0.,
                    1e6,
                )?;
            }
            "spherical" => {}
            "revolute" => {
                let a = j.axis.as_ref().ok_or("Thiếu revolute axis")?;
                if !xyz(a) || ((a.x * a.x + a.y * a.y + a.z * a.z) - 1.).abs() > 1e-6 {
                    return fail("trục joint phải là vector đơn vị");
                }
            }
            _ => return fail("joint chưa được hỗ trợ"),
        }
    }
    for s in &spec.assumptions {
        if s.trim().len() < 10 || s.len() > 500 {
            return fail("giả định quá ngắn/dài");
        }
        notes.push(s.clone());
    }
    Ok(notes)
}
pub fn validate_project(
    response: &ValidatedResponse,
    problem: &str,
) -> Result<Vec<String>, String> {
    match (&response.simulation, &response.scene) {
        (Some(s), Some(scene)) => validate(s, scene, Some(problem)),
        (Some(_), None) => Err("SimulationSpec cần scene".into()),
        _ => Ok(vec![]),
    }
}

pub fn require_interactive(response: &ValidatedResponse) -> Result<(), String> {
    if response.simulation.as_ref().is_some_and(|s| {
        s.bodies
            .iter()
            .any(|b| b.kind == "dynamic" && b.interactive)
    }) {
        Ok(())
    } else {
        let reasons = response
            .warnings
            .iter()
            .filter(|s| !s.trim().is_empty())
            .take(2)
            .map(|s| s.chars().take(350).collect::<String>())
            .collect::<Vec<_>>()
            .join(" ");
        if response.simulation.is_none() && !reasons.is_empty() {
            return Err(format!(
                "Chưa tạo được thí nghiệm tương tác. Nhà cung cấp báo: {reasons} Bộ giải hiện hỗ trợ cơ học vật rắn và thủy tĩnh cho hình hộp trong nước đứng yên. Nếu chỉ cần minh họa, bỏ chọn yêu cầu tương tác để tạo hoạt ảnh; không coi đó là mô phỏng đã kiểm chứng. Không tự gọi lại AI."
            ));
        }
        Err("Đã yêu cầu tương tác nhưng AI chưa khai báo vật động kéo được. Cần đồ thị simulation có dynamic body interactive=true; không dùng hoạt ảnh thay thế, không tự gọi lại AI.".into())
    }
}

/// A narrow preflight for an explicitly unsupported reaction, not a general
/// subject classifier. Mentioning a cup of vinegar alone is not enough.
pub fn unsupported_interaction_reason(problem: &str) -> Option<&'static str> {
    let p = norm(problem);
    let soda = ["baking soda", "nahco3", "nahco₃", "muối nở"]
        .iter()
        .any(|s| p.contains(s));
    let acid = ["giấm", "ch3cooh", "ch₃cooh"].iter().any(|s| p.contains(s));
    let reaction = ["phản ứng", "tác dụng", "trộn", "tạo khí"]
        .iter()
        .any(|s| p.contains(s));
    if soda && acid && reaction {
        Some(
            "Chưa hỗ trợ mô phỏng tương tác phản ứng baking soda–giấm: Rapier chỉ giải cơ học vật rắn, không tính phản ứng hóa học, dòng chất lỏng hay bọt khí. Bỏ chọn yêu cầu tương tác nếu bạn chỉ cần hoạt ảnh minh họa. Chưa gọi AI cho yêu cầu này.",
        )
    } else {
        None
    }
}
