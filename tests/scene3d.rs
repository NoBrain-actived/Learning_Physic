use physics_studio_rust::scene::validate_response;
use serde_json::{Value, json};
#[test]
fn spatial_distance_and_ground_contact_use_xyz_geometry() {
    let mut value = fixture();
    value["scene"]["groundY"] = json!(0);
    let e = &mut value["scene"]["entities"][0];
    e["position"] = json!({"x":0,"y":4,"z":1});
    e["dimensions"]["y"] = json!(2);
    e["motion"] = json!({"kind":"ballistic","velocity":{"x":0,"y":0,"z":1},"acceleration":{"x":0,"y":-2,"z":0},"stopAtGround":true});
    let parsed = validate_response(value).unwrap();
    let s = parsed.scene.unwrap();
    let point = physics_studio_rust::scene::position_at(&s.entities[0], 3., s.ground_y);
    assert!((point.y - 1.).abs() < 1e-8);
    assert!((point.z - (1. + 3f64.sqrt())).abs() < 1e-8);
    let mut value = fixture();
    value["scene"]["entities"][0]["motion"] = json!({"kind":"static"});
    let mut other = value["scene"]["entities"][0].clone();
    other["id"] = json!("other");
    other["position"]["z"] = json!(4);
    value["scene"]["entities"]
        .as_array_mut()
        .unwrap()
        .push(other);
    value["scene"]["constraints"] = json!([{"kind":"distance","a":"ball","b":"other","value":3}]);
    assert!(validate_response(value).is_ok());
}
fn fixture() -> Value {
    json!({"title":"Quả cầu trong không gian","summary":"Chuyển động theo trục z.","analysis":{},"scene":{"dimension":"3d","duration":3,"bounds":{"xMin":-10,"xMax":10,"yMin":-10,"yMax":10,"zMin":-10,"zMax":10},"groundY":null,"entities":[{"id":"ball","shape":"sphere","size":0.5,"position":{"x":0,"y":0,"z":1},"dimensions":{"x":1,"y":1,"z":1},"motion":{"kind":"ballistic","velocity":{"x":0,"y":0,"z":2},"acceleration":{"x":0,"y":0,"z":0}}}]}})
}
#[test]
fn opt_in_3d_accepts_true_z_motion() {
    assert!(validate_response(fixture()).is_ok());
}
#[test]
fn default_2d_still_rejects_z() {
    let mut v = fixture();
    v["scene"].as_object_mut().unwrap().remove("dimension");
    assert!(validate_response(v).is_err());
}
#[test]
fn depth_extents_and_dimensions_are_checked() {
    let mut v = fixture();
    v["scene"]["bounds"]["zMax"] = json!(7.1);
    assert!(validate_response(v).is_err());
    let mut v = fixture();
    v["scene"]["entities"][0]["dimensions"]["z"] = json!(-1);
    assert!(validate_response(v).is_err());
}
#[test]
fn composite_geometry_is_opt_in_and_bounded() {
    let mut v = fixture();
    let e = &mut v["scene"]["entities"][0];
    e["shape"] = json!("model");
    e["parts"] = json!([{"shape":"box","position":{"x":0,"y":0,"z":0},"dimensions":{"x":2,"y":1,"z":2},"rotation":{"x":0,"y":0.3,"z":0},"color":"#774422"}]);
    assert!(validate_response(v.clone()).is_ok());
    v["scene"]["entities"][0]["parts"][0]["position"]["z"] = json!(1000);
    assert!(validate_response(v).is_err());
}
#[test]
fn imported_asset_paths_cannot_point_outside_the_lab_route() {
    let mut v = fixture();
    v["blender"] = json!({"jobId":"job-1","url":"https://example.com/model.glb","version":"5.3","entityIds":["ball"]});
    assert!(validate_response(v).is_err());
}
