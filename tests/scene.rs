use approx::assert_abs_diff_eq;
use physics_studio_rust::scene::{contact_time, position_at, validate_response};
use serde_json::{Value, json};

fn response() -> Value {
    json!({
        "title": "Hai quả cầu rơi",
        "summary": "Hai vật rơi đồng thời trong chân không.",
        "analysis": {
            "givens": ["h = 20 m", "g = 10 m/s²"],
            "questions": ["Khi nào chạm đất?"],
            "principles": ["y = y0 + v0t + at²/2"],
            "calculations": ["t = 2 s"],
            "answers": ["Cùng chạm đất sau 2 s"],
            "visualPlan": ["Hai hình cầu rơi thẳng đứng"]
        },
        "assumptions": ["Bỏ qua lực cản"],
        "warnings": [],
        "prompt": "Two spheres falling in a calm educational scene.",
        "scene": {
            "duration": 4.0,
            "bounds": {"xMin": -5.0, "xMax": 5.0, "yMin": -1.0, "yMax": 22.0, "zMin": -3.0, "zMax": 3.0},
            "groundY": 0.0,
            "caption": "Rơi tự do trong chân không",
            "entities": [{
                "id": "ball-a", "label": "A · 5 kg", "shape": "sphere", "color": "#52D6D3", "size": 0.5,
                "position": {"x": -1.0, "y": 20.0, "z": 0.0},
                "motion": {"kind": "ballistic", "velocity": {"x": 2.0, "y": 0.0, "z": 0.0}, "acceleration": {"x": 0.0, "y": -10.0, "z": 0.0}, "stopAtGround": true},
                "trail": true
            }]
        }
    })
}

#[test]
fn valid_response_preserves_scene_contract() {
    let parsed = validate_response(response()).expect("valid scene");
    let scene = parsed.scene.expect("scene exists");
    assert_eq!(scene.entities.len(), 1);
    assert_eq!(scene.entities[0].id, "ball-a");
}

#[test]
fn duplicate_entity_ids_are_rejected() {
    let mut value = response();
    let entity = value["scene"]["entities"][0].clone();
    value["scene"]["entities"]
        .as_array_mut()
        .unwrap()
        .push(entity);
    assert!(validate_response(value).unwrap_err().contains("trùng"));
}

#[test]
fn duration_and_entity_count_are_bounded() {
    let mut value = response();
    value["scene"]["duration"] = json!(31.0);
    assert!(validate_response(value).is_err());

    let mut value = response();
    value["scene"]["entities"] = json!([]);
    assert!(validate_response(value).is_err());
}

#[test]
fn ballistic_motion_freezes_all_axes_at_ground_contact() {
    let parsed = validate_response(response()).unwrap();
    let entity = &parsed.scene.unwrap().entities[0];
    assert_abs_diff_eq!(contact_time(entity, 0.0), 2.0, epsilon = 1e-9);
    let position = position_at(entity, 4.0, Some(0.0));
    assert_abs_diff_eq!(position.x, 3.0, epsilon = 1e-9);
    assert_abs_diff_eq!(position.y, 0.0, epsilon = 1e-9);
}

#[test]
fn harmonic_and_keyframe_motion_are_evaluated() {
    let mut harmonic = response();
    harmonic["scene"]["entities"][0]["motion"] = json!({
        "kind": "harmonic", "amplitude": {"x": 2.0, "y": 0.0, "z": 0.0}, "omega": 2.0, "phase": 0.0
    });
    let parsed = validate_response(harmonic).unwrap();
    let p = position_at(&parsed.scene.unwrap().entities[0], 0.0, Some(0.0));
    assert_abs_diff_eq!(p.x, 1.0, epsilon = 1e-9);

    let mut keyframes = response();
    keyframes["scene"]["entities"][0]["motion"] = json!({
        "kind": "keyframes", "frames": [
            {"t": 0.0, "x": 0.0, "y": 0.0, "z": 0.0},
            {"t": 2.0, "x": 4.0, "y": 6.0, "z": 2.0}
        ]
    });
    let parsed = validate_response(keyframes).unwrap();
    let p = position_at(&parsed.scene.unwrap().entities[0], 1.0, None);
    assert_abs_diff_eq!(p.x, 2.0, epsilon = 1e-9);
    assert_abs_diff_eq!(p.y, 3.0, epsilon = 1e-9);
    assert_abs_diff_eq!(p.z, 1.0, epsilon = 1e-9);
}

#[test]
fn degenerate_geometry_is_rejected() {
    let mut box_scene = response();
    box_scene["scene"]["entities"][0]["shape"] = json!("box");
    box_scene["scene"]["entities"][0]["height"] = json!(0.0);
    assert!(
        validate_response(box_scene)
            .unwrap_err()
            .contains("chiều cao")
    );

    let mut line_scene = response();
    line_scene["scene"]["entities"][0]["shape"] = json!("line");
    line_scene["scene"]["entities"][0]["points"] = json!([{"x": 0.0, "y": 0.0, "z": 0.0}]);
    assert!(
        validate_response(line_scene)
            .unwrap_err()
            .contains("2 đến 300")
    );
}
