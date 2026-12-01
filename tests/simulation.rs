use physics_studio_rust::{scene::validate_response, simulation::validate};
use serde_json::{Value, json};
const PROBLEM: &str =
    "Một vật có khối lượng 2 kg, vận tốc ban đầu 3 m/s. Cho g = 10 m/s², bỏ qua ma sát.";
fn project() -> Value {
    json!({"title":"Cơ học","summary":"Mô hình kiểm thử","analysis":{},"scene":{"duration":3,"bounds":{"xMin":-10,"xMax":10,"yMin":-5,"yMax":10,"zMin":-1,"zMax":1},"groundY":null,"entities":[{"id":"ball","shape":"sphere","size":0.2,"position":{"x":0,"y":3,"z":0},"motion":{"kind":"static"}}]},"simulation":{"version":1,"engine":"rapier3d","quantities":[{"id":"m","label":"Khối lượng","value":2,"unit":"kg","source":{"kind":"given","quote":"2 kg"}},{"id":"g","label":"Trọng lực","value":10,"unit":"m/s2","source":{"kind":"given","quote":"10 m/s²"}},{"id":"v","label":"Vận tốc ban đầu","value":3,"unit":"m/s","source":{"kind":"given","quote":"3 m/s"}}],"gravity":{"magnitude":"g"},"bodies":[{"entityId":"ball","type":"dynamic","mass":"m","initialVelocity":{"x":"v"},"interactive":true}],"forces":[],"joints":[],"assumptions":[]}})
}
fn check(v: Value, p: &str) -> Result<Vec<String>, String> {
    let response = validate_response(v)?;
    validate(
        response.simulation.as_ref().unwrap(),
        response.scene.as_ref().unwrap(),
        Some(p),
    )
}
#[test]
fn given_values_must_be_in_original_problem() {
    assert!(check(project(), PROBLEM).is_ok());
    let mut v = project();
    v["simulation"]["quantities"][0]["value"] = json!(20);
    assert!(check(v, PROBLEM).is_err());
    let mut v = project();
    v["simulation"]["quantities"][0]["source"]["quote"] = json!("20 kg");
    assert!(check(v, PROBLEM).is_err());
}
#[test]
fn conversions_are_computed_locally_not_invented() {
    let mut v = project();
    v["simulation"]["quantities"][2]["value"] = json!(10);
    v["simulation"]["quantities"][2]["source"]["quote"] = json!("36 km/h");
    assert!(check(v, "Vật 2 kg đi với 36 km/h. Cho g = 10 m/s².").is_ok());
}
#[test]
fn unknown_code_laws_refs_and_unit_mismatches_are_rejected() {
    let mut v = project();
    v["simulation"]["script"] = json!("fetch('secret')");
    assert!(check(v, PROBLEM).is_err());
    let mut v = project();
    v["simulation"]["gravity"]["magnitude"] = json!("m");
    assert!(check(v, PROBLEM).is_err());
    let mut v = project();
    v["simulation"]["bodies"][0]["entityId"] = json!("invented");
    assert!(check(v, PROBLEM).is_err());
}
#[test]
fn assumptions_are_explicit_not_disguised_as_givens() {
    let mut v = project();
    v["simulation"]["quantities"][0]["source"] =
        json!({"kind":"assumption","reason":"Chọn khối lượng thử nghiệm vì đề chưa cung cấp."});
    let notices = check(v, PROBLEM).unwrap();
    assert!(notices.iter().any(|s| s.contains("Chọn khối lượng")));
    let mut v = project();
    v["simulation"]["quantities"][0]["source"] = json!({"kind":"assumption","reason":""});
    assert!(check(v, PROBLEM).is_err());
}
#[test]
fn unsupported_domains_cannot_be_disguised_as_interactive_rigid_bodies() {
    assert!(
        check(
            project(),
            "Một khối gỗ nổi cân bằng trong bể nước, 2 kg, 3 m/s, 10 m/s²."
        )
        .is_err()
    );
}

#[test]
fn planar_rotation_is_available_only_to_declared_simulation_bodies() {
    let mut v = project();
    v["scene"]["entities"][0]["rotation"] = json!({"x":0,"y":0,"z":0.5});
    assert!(check(v.clone(), PROBLEM).is_ok());
    v.as_object_mut().unwrap().remove("simulation");
    assert!(validate_response(v).is_err());
}

#[test]
fn latex_units_are_verified_and_ambiguous_grouping_is_rejected() {
    let mut v = project();
    v["simulation"]["quantities"][1]["source"]["quote"] = json!(r"10\,m/s^2");
    assert!(check(v, r"Một vật 2 kg, 3 m/s. Cho g=10\,m/s^2.").is_ok());
    let mut v = project();
    v["simulation"]["quantities"][0]["source"]["quote"] = json!("1.000 kg");
    v["simulation"]["quantities"][0]["value"] = json!(1000);
    assert!(check(v, "1.000 kg, 3 m/s, 10 m/s²").is_err());
}

#[test]
fn unsupported_interaction_explains_the_domain_instead_of_only_missing_body() {
    let mut v = project();
    v["simulation"] = Value::Null;
    v["warnings"] = json!(["Bộ giải chưa hỗ trợ phản ứng hóa học của baking soda và giấm."]);
    let response = validate_response(v).unwrap();
    let message = physics_studio_rust::simulation::require_interactive(&response)
        .err()
        .unwrap();
    assert!(message.contains("phản ứng hóa học"), "{message}");
    assert!(message.contains("minh họa"), "{message}");
}

#[test]
fn reaction_preflight_does_not_confuse_mechanical_motion_of_a_cup() {
    use physics_studio_rust::simulation::unsupported_interaction_reason;
    assert!(
        unsupported_interaction_reason(
            "Trộn baking soda với giấm để tạo khí CO2 trong phản ứng hóa học."
        )
        .is_some()
    );
    assert!(unsupported_interaction_reason("NaHCO3 tác dụng với CH3COOH tạo khí CO₂.").is_some());
    assert!(
        unsupported_interaction_reason("Một cốc giấm trượt trên mặt phẳng nghiêng 30 độ.")
            .is_none()
    );
    assert!(unsupported_interaction_reason(PROBLEM).is_none());
}

fn water_project() -> Value {
    let mut v = project();
    v["scene"] = json!({"dimension":"2d","duration":15,"bounds":{"xMin":-1,"xMax":1,"yMin":-1,"yMax":1,"zMin":-1,"zMax":1},"groundY":null,"entities":[{"id":"wood","shape":"box","size":0.2,"height":0.2,"position":{"x":0,"y":0.2},"motion":{"kind":"static"}},{"id":"water","shape":"box","size":1.4,"height":0.8,"position":{"x":0,"y":-0.4},"motion":{"kind":"static"}}]});
    v["simulation"] = json!({"version":1,"engine":"rapier3d","quantities":[{"id":"rw","label":"Gỗ","value":600,"unit":"kg/m3","source":{"kind":"given","quote":"600 kg/m³"}},{"id":"rf","label":"Nước","value":1000,"unit":"kg/m3","source":{"kind":"given","quote":"1.000 kg/m³"}},{"id":"g","label":"Trọng trường","value":10,"unit":"m/s2","source":{"kind":"given","quote":"10 m/s²"}},{"id":"depth","label":"Độ sâu khối","value":0.2,"unit":"m","source":{"kind":"given","quote":"20 cm"}}],"gravity":{"magnitude":"g"},"bodies":[{"entityId":"wood","type":"dynamic","density":"rw","depth":"depth","interactive":true}],"fluids":[{"id":"pool","entityId":"water","density":"rf","bodies":["wood"]}]});
    v
}
const WATER: &str = "Khối gỗ cạnh 20 cm, khối lượng riêng 600 kg/m³ thả vào bể nước khối lượng riêng 1.000 kg/m³. Cho g=10 m/s².";
#[test]
fn hydrostatic_graph_validates_density_sources_and_rejects_fake_water_colliders() {
    assert!(check(water_project(), WATER).is_ok());
    let mut v = water_project();
    v["simulation"]["fluids"][0]["density"] = json!("g");
    assert!(check(v, WATER).is_err());
    let mut v = water_project();
    v["simulation"]["bodies"]
        .as_array_mut()
        .unwrap()
        .push(json!({"entityId":"water","type":"fixed"}));
    assert!(check(v, WATER).is_err());
    let mut v = water_project();
    v["simulation"]["fluids"] = json!([]);
    assert!(check(v, WATER).is_err());
    let mut v = water_project();
    v["simulation"]["bodies"][0]["mass"] = json!("rw");
    assert!(check(v, WATER).is_err());
}
