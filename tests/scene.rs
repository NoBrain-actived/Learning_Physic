use approx::assert_abs_diff_eq;
use physics_studio_rust::scene::{Entity, contact_time, position_at, validate_response};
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
            "bounds": {"xMin": -5.0, "xMax": 5.0, "yMin": -1.0, "yMax": 22.0, "zMin": -1.0, "zMax": 1.0},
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
    let contact = 3.9f64.sqrt();
    assert_abs_diff_eq!(contact_time(entity, 0.0), contact, epsilon = 1e-9);
    let position = position_at(entity, 4.0, Some(0.0));
    assert_abs_diff_eq!(position.x, -1.0 + 2.0 * contact, epsilon = 1e-9);
    assert_abs_diff_eq!(position.y, entity.size, epsilon = 1e-9);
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
    keyframes["scene"]["entities"][0]["position"] = json!({"x":0,"y":0,"z":0});
    keyframes["scene"]["entities"][0]["motion"] = json!({
        "kind": "keyframes", "frames": [
            {"t": 0.0, "x": 0.0, "y": 0.0, "z": 0.0},
            {"t": 2.0, "x": 4.0, "y": 6.0, "z": 0.0},
            {"t": 4.0, "x": 4.0, "y": 6.0, "z": 0.0}
        ]
    });
    let parsed = validate_response(keyframes).unwrap();
    let p = position_at(&parsed.scene.unwrap().entities[0], 1.0, None);
    assert_abs_diff_eq!(p.x, 2.0, epsilon = 1e-9);
    assert_abs_diff_eq!(p.y, 3.0, epsilon = 1e-9);
    assert_abs_diff_eq!(p.z, 0.0, epsilon = 1e-9);
}

#[test]
fn trajectory_and_shape_must_stay_in_bounds() {
    let mut v = response();
    v["scene"]["entities"][0]["motion"]["velocity"]["x"] = json!(100);
    assert!(validate_response(v).unwrap_err().contains("ngoài khung"));
    let mut v = response();
    v["scene"]["entities"][0]["size"] = json!(100);
    assert!(validate_response(v).is_err());
    let mut v = response();
    v["scene"]["entities"][0]["motion"] =
        json!({"kind":"harmonic","amplitude":{"x":10,"y":0,"z":0},"omega":10000,"phase":0});
    assert!(validate_response(v).is_err());
}
#[test]
fn keyframes_require_matching_origin_and_complete_timeline() {
    let mut v = response();
    v["scene"]["entities"][0]["motion"] =
        json!({"kind":"keyframes","frames":[{"t":0,"x":0,"y":0,"z":0},{"t":4,"x":1,"y":0,"z":0}]});
    assert!(
        validate_response(v.clone())
            .unwrap_err()
            .contains("frame đầu")
    );
    v["scene"]["entities"][0]["position"] = json!({"x":0,"y":0,"z":0});
    v["scene"]["entities"][0]["motion"]["frames"][1]["t"] = json!(2);
    assert!(validate_response(v).unwrap_err().contains("duration"));
}
#[test]
fn declared_geometry_is_verified() {
    let mut v = response();
    v["scene"]["entities"] = json!([
        {"id":"a","shape":"line","position":{"x":0,"y":0},"motion":{"kind":"static"},"points":[{"x":0,"y":0},{"x":2,"y":0}]},
        {"id":"b","shape":"line","position":{"x":0,"y":0},"motion":{"kind":"static"},"points":[{"x":0,"y":0},{"x":1,"y":1}]}
    ]);
    v["scene"]["constraints"] = json!([{"kind":"perpendicular","a":"a","b":"b"}]);
    assert!(
        validate_response(v.clone())
            .unwrap_err()
            .contains("ràng buộc góc")
    );
    v["scene"]["entities"][1]["points"][1]["x"] = json!(0);
    assert!(validate_response(v).is_ok());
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

#[test]
fn non_planar_scene_coordinates_are_rejected_instead_of_flattened() {
    let mut value = response();
    value["scene"]["entities"][0]["position"]["z"] = json!(0.25);
    assert!(validate_response(value).unwrap_err().contains("2D"));

    let mut value = response();
    value["scene"]["entities"][0]["motion"]["velocity"]["z"] = json!(1.0);
    assert!(validate_response(value).unwrap_err().contains("2D"));

    let mut value = response();
    value["scene"]["entities"][0]["shape"] = json!("line");
    value["scene"]["entities"][0]["points"] = json!([
        {"x": 0.0, "y": 0.0, "z": 0.0}, {"x": 1.0, "y": 0.0, "z": 0.1}
    ]);
    assert!(validate_response(value).unwrap_err().contains("2D"));

    let mut value = response();
    value["scene"]["entities"][0]["motion"]["acceleration"]["z"] = json!(0.1);
    assert!(validate_response(value).unwrap_err().contains("2D"));

    let mut value = response();
    value["scene"]["entities"][0]["motion"] = json!({
        "kind": "harmonic", "amplitude": {"x": 0.0, "y": 0.0, "z": 0.1},
        "omega": 1.0, "phase": 0.0
    });
    assert!(validate_response(value).unwrap_err().contains("2D"));

    let mut value = response();
    value["scene"]["entities"][0]["motion"] = json!({
        "kind": "keyframes", "frames": [
            {"t": 0.0, "x": -1.0, "y": 20.0, "z": 0.0},
            {"t": 4.0, "x": -1.0, "y": 20.0, "z": 0.1}
        ]
    });
    assert!(validate_response(value).unwrap_err().contains("2D"));

    let mut value = response();
    value["scene"]["bounds"]["zMin"] = json!(0.25);
    assert!(validate_response(value).unwrap_err().contains("z=0"));

    let mut legacy_bounds = response();
    legacy_bounds["scene"]["bounds"]["zMin"] = json!(-5.0);
    legacy_bounds["scene"]["bounds"]["zMax"] = json!(5.0);
    assert!(validate_response(legacy_bounds).is_ok());
}

#[test]
fn line_points_are_local_offsets_and_degenerate_lines_are_rejected() {
    let mut value = response();
    value["scene"]["entities"] = json!([{
        "id": "segment", "shape": "line", "position": {"x": 2.0, "y": 1.0},
        "motion": {"kind": "static"},
        "points": [{"x": -1.0, "y": 0.0}, {"x": 1.0, "y": 0.0}]
    }, {
        "id": "point", "shape": "sphere", "size": 0.1,
        "position": {"x": 2.5, "y": 1.0}, "motion": {"kind": "static"}
    }]);
    value["scene"]["constraints"] = json!([
        {"kind": "onLine", "point": "point", "line": "segment"}
    ]);
    assert!(validate_response(value).is_ok());

    let mut value = response();
    value["scene"]["entities"][0]["shape"] = json!("line");
    value["scene"]["entities"][0]["points"] = json!([
        {"x": 1.0, "y": 1.0}, {"x": 1.0, "y": 1.0}
    ]);
    assert!(
        validate_response(value)
            .unwrap_err()
            .contains("độ dài bằng 0")
    );
}

#[test]
fn cylinder_extents_and_ground_contact_use_its_two_dimensional_footprint() {
    let mut value = response();
    value["scene"]["entities"][0]["shape"] = json!("cylinder");
    value["scene"]["entities"][0]["size"] = json!(0.5);
    value["scene"]["entities"][0]["height"] = json!(2.0);
    value["scene"]["entities"][0]["position"] = json!({"x": 4.75, "y": 1.0, "z": 0.0});
    value["scene"]["entities"][0]["motion"] = json!({
        "kind": "ballistic", "velocity": {"x": 0.0, "y": 0.0, "z": 0.0},
        "acceleration": {"x": 0.0, "y": -1.0, "z": 0.0}, "stopAtGround": true
    });
    assert!(
        validate_response(value.clone())
            .unwrap_err()
            .contains("ngoài khung")
    );
    value["scene"]["entities"][0]["position"]["x"] = json!(0.0);
    let parsed = validate_response(value).unwrap();
    let entity = &parsed.scene.unwrap().entities[0];
    assert_abs_diff_eq!(contact_time(entity, 0.0), 0.0, epsilon = 1e-9);
}

#[test]
fn contact_time_uses_stable_roots_for_cancellation_and_overflow() {
    let mut scene = response();
    scene["scene"]["entities"][0]["position"]["y"] = json!(1.5);
    scene["scene"]["entities"][0]["motion"] = json!({
        "kind": "ballistic", "velocity": {"x": 0.0, "y": -1e16, "z": 0.0},
        "acceleration": {"x": 0.0, "y": 1.0, "z": 0.0}, "stopAtGround": false
    });
    let entity: Entity = serde_json::from_value(scene["scene"]["entities"][0].clone()).unwrap();
    assert_abs_diff_eq!(contact_time(&entity, 0.0), 1e-16, epsilon = 1e-30);

    let mut scene = response();
    scene["scene"]["entities"][0]["position"]["y"] = json!(1e200);
    scene["scene"]["entities"][0]["motion"] = json!({
        "kind": "ballistic", "velocity": {"x": 0.0, "y": -1e200, "z": 0.0},
        "acceleration": {"x": 0.0, "y": -1e200, "z": 0.0}, "stopAtGround": false
    });
    let entity: Entity = serde_json::from_value(scene["scene"]["entities"][0].clone()).unwrap();
    assert_abs_diff_eq!(
        contact_time(&entity, 0.0),
        3.0_f64.sqrt() - 1.0,
        epsilon = 1e-14
    );

    let mut scene = response();
    scene["scene"]["entities"][0]["shape"] = json!("text");
    scene["scene"]["entities"][0]["position"]["y"] = json!(1e300);
    scene["scene"]["entities"][0]["motion"] = json!({
        "kind": "ballistic", "velocity": {"x": 0.0, "y": 0.0, "z": 0.0},
        "acceleration": {"x": 0.0, "y": -1e-300, "z": 0.0}, "stopAtGround": false
    });
    let entity: Entity = serde_json::from_value(scene["scene"]["entities"][0].clone()).unwrap();
    assert_abs_diff_eq!(
        contact_time(&entity, 0.0),
        2.0_f64.sqrt() * 1e300,
        epsilon = 1e286
    );
}

#[test]
fn harmonic_phase_stays_finite_when_omega_times_time_overflows() {
    let mut value = response();
    value["scene"]["entities"][0]["motion"] = json!({
        "kind": "harmonic", "amplitude": {"x": 1.0, "y": 0.0, "z": 0.0},
        "omega": 1e308, "phase": 1e308
    });
    let entity: Entity = serde_json::from_value(value["scene"]["entities"][0].clone()).unwrap();
    let position = position_at(&entity, 2.0, None);
    assert!(position.x.is_finite());
    assert!(position.y.is_finite());
}

#[test]
fn invalid_bounds_constraints_and_extreme_motion_are_rejected() {
    let mut value = response();
    value["scene"]["bounds"]["xMin"] = json!(-1e308);
    value["scene"]["bounds"]["xMax"] = json!(1e308);
    assert!(validate_response(value).unwrap_err().contains("Giới hạn"));

    let mut value = response();
    value["scene"]["entities"][0]["motion"]["velocity"]["x"] = json!(1e308);
    assert!(
        validate_response(value)
            .unwrap_err()
            .contains("ngoài khung")
    );

    let mut value = response();
    value["scene"]["groundY"] = json!(30.0);
    assert!(validate_response(value).unwrap_err().contains("Mặt đất"));

    let mut value = response();
    value["scene"]["constraints"] = json!([
        {"kind": "distance", "a": "ball-a", "b": "missing", "value": 1.0, "tolerance": 0.01}
    ]);
    assert!(
        validate_response(value)
            .unwrap_err()
            .contains("không tồn tại")
    );

    let mut value = response();
    value["scene"]["entities"] = json!([{
        "id": "a", "shape": "sphere", "size": 0.1,
        "position": {"x": 0.0, "y": 1.0}, "motion": {"kind": "static"}
    }, {
        "id": "b", "shape": "sphere", "size": 0.1,
        "position": {"x": 2.0, "y": 1.0}, "motion": {"kind": "static"}
    }]);
    value["scene"]["groundY"] = Value::Null;
    value["scene"]["constraints"] = json!([
        {"kind": "distance", "a": "a", "b": "b", "value": 2.0, "tolerance": 0.01}
    ]);
    assert!(validate_response(value.clone()).is_ok());
    value["scene"]["entities"][1]["motion"] = json!({
        "kind": "harmonic", "amplitude": {"x": 0.0, "y": 0.0},
        "omega": 1.0, "phase": 0.0
    });
    assert!(
        validate_response(value)
            .unwrap_err()
            .contains("chỉ kiểm chứng điểm tĩnh")
    );

    let mut value = response();
    value["scene"]["entities"][0]["motion"] = json!({
        "kind": "harmonic", "amplitude": {"x": 0.0, "y": 0.0, "z": 0.0},
        "omega": 1e308, "phase": 0.0
    });
    assert!(validate_response(value).unwrap_err().contains("Dao động"));
}
