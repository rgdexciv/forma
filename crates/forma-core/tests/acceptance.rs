//! The two acceptance scenarios from the build brief, run against the same
//! `Engine` API the browser calls.

use forma_core::{Chan, Engine, Group};
use serde_json::Value;

fn json(s: String) -> Value {
    serde_json::from_str(&s).expect("engine returns valid JSON")
}

/// A shaky hand-drawn rectangle around (1,1)-(5,4), as packed xy.
fn shaky_rectangle() -> Vec<f32> {
    let corners = [(1.08, 0.93), (5.06, 1.07), (4.94, 4.05), (0.95, 3.92)];
    let mut out = Vec::new();
    for i in 0..4 {
        let (ax, ay) = corners[i];
        let (bx, by) = corners[(i + 1) % 4];
        for k in 0..30 {
            let t = k as f32 / 30.0;
            let wobble = 0.03 * ((i * 30 + k) as f32 * 1.7).sin();
            out.push(ax + (bx - ax) * t + wobble);
            out.push(ay + (by - ay) * t - wobble);
        }
    }
    out.push(corners[0].0);
    out.push(corners[0].1);
    out
}

#[test]
fn double_volume_test() {
    let mut e = Engine::new();

    // Draw a rectangle: the rationalizer snaps it to 4 cm x 3 cm.
    let shape = json(e.rationalize(&shaky_rectangle(), 1.0));
    assert_eq!(shape["shape"]["kind"], "rectangle");
    assert_eq!(shape["shape"]["w"], 4.0);
    assert_eq!(shape["shape"]["d"], 3.0);
    assert!(e.set_shape(&shape["shape"].to_string()));

    // Extrude to 5 cm: V = 60 cm³.
    assert!(e.extrude(5.0));
    let m = json(e.metrics());
    assert!((m["volume"].as_f64().unwrap() - 60.0).abs() < 1e-9);
    let ptr_before = e.ptr(Group::Solid, Chan::Positions);
    let len_before = e.len(Group::Solid, Chan::Positions);

    // Drag height to 10 cm: V = 120 cm³, base area stays 12 cm².
    assert!(e.extrude(10.0));
    let m = json(e.metrics());
    assert!((m["volume"].as_f64().unwrap() - 120.0).abs() < 1e-9);
    assert!((m["base_area"].as_f64().unwrap() - 12.0).abs() < 1e-9);
    // The drag rewrote the vertex buffer in place: same address, same size.
    assert_eq!(e.ptr(Group::Solid, Chan::Positions), ptr_before);
    assert_eq!(e.len(Group::Solid, Chan::Positions), len_before);

    // The equation agrees with the geometry going forward.
    let v = e.evaluate("V = w * d * h", "w,d,h", &[4.0, 3.0, 10.0], 0);
    assert_eq!(v, 120.0);

    // Lock w and d, enter V = 96: height solves to 8.00 cm.
    let s = json(e.solve("V = w * d * h", "h", "V,w,d,h", &[96.0, 4.0, 3.0, 10.0], 1e-6, 1e6));
    assert_eq!(s["ok"], true);
    let h = s["value"].as_f64().unwrap();
    assert_eq!(format!("{h:.2}"), "8.00");
    assert!(e.extrude(h));
    assert!((json(e.metrics())["volume"].as_f64().unwrap() - 96.0).abs() < 1e-9);
}

fn triangle_truss(apex_height: f64) -> String {
    format!(
        r#"{{"axes":[0,2],"nodes":[[0,0,0],[4,0,0],[2,0,{apex_height}]],
            "members":[{{"a":0,"b":1}},{{"a":0,"b":2}},{{"a":1,"b":2}}],
            "supports":[{{"node":0,"fixed":[true,true,true]}},{{"node":1,"fixed":[false,false,true]}}],
            "loads":[{{"node":2,"force":[0,0,-500]}}]}}"#
    )
}

#[test]
fn truss_load_test() {
    let mut e = Engine::new();
    let tall = json(e.truss_solve(&triangle_truss(3.0)));
    assert_eq!(tall["ok"], true);
    // One ribbon quad per member, four scalars each.
    assert_eq!(e.len(Group::Truss, Chan::Scalars), 12);
    assert_eq!(e.len(Group::Truss, Chan::Indices), 18);
    let heat_tall = tall["utilization"][1].as_f64().unwrap();

    // Drag the apex down: compression grows and the heatmap scalar moves toward -1 (peak red).
    let mut last_compression = tall["max_compression"].as_f64().unwrap();
    let mut last_heat = heat_tall;
    for h in [2.5, 2.0, 1.5, 1.0] {
        let r = json(e.truss_solve(&triangle_truss(h)));
        let c = r["max_compression"].as_f64().unwrap();
        let heat = r["utilization"][1].as_f64().unwrap();
        assert!(c > last_compression, "compression should grow as the apex drops");
        assert!(heat < last_heat, "heat should move toward peak red");
        last_compression = c;
        last_heat = heat;
    }
    assert!(last_heat <= -0.99, "flat truss reaches peak red: {last_heat}");
    // Rafters are in compression, the tie in tension, throughout.
    let r = json(e.truss_solve(&triangle_truss(1.0)));
    assert!(r["forces"][1].as_f64().unwrap() < 0.0 && r["forces"][2].as_f64().unwrap() < 0.0);
    assert!(r["forces"][0].as_f64().unwrap() > 0.0);
}

#[test]
fn engine_round_trip_smoke() {
    let mut e = Engine::new();
    assert_eq!(json(e.parse("V = w * d * h"))["vars"], serde_json::json!(["V", "w", "d", "h"]));
    assert_eq!(json(e.parse("2 +"))["ok"], false);

    assert!(e.set_shape(r#"{"kind":"circle","cx":0,"cy":0,"r":2}"#));
    assert!(e.extrude(5.0));
    let cut = json(e.slice(0.0, 0.0, 1.0, 0.0, 0.0, 1.0));
    assert!((cut["area"].as_f64().unwrap() - std::f64::consts::PI * 4.0).abs() < 0.03);
    assert!(e.len(Group::SectionLine, Chan::Indices) > 0);
    assert!(e.unfold(1.0, false));
    assert_eq!(e.len(Group::Unfold, Chan::Positions), e.len(Group::Solid, Chan::Positions));

    assert!(e.set_shape(r#"{"kind":"rectangle","cx":0,"cy":0,"w":4,"d":3,"angle":0}"#));
    assert!(e.extrude(5.0));
    assert_eq!(json(e.fill_cubes(1.0))["count"], 60);
    assert_eq!(e.len(Group::Cubes, Chan::Positions), 180);

    let units = json(e.check_units("V = w * d + h", "V,w,d,h", &[3.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0], "cm", "kN"));
    assert_eq!(units["ok"], false);
    assert!(units["issues"][0].as_str().unwrap().contains("cm"));

    let eig = json(e.eigen(&[2.0, 1.0, 0.0, 1.0, 2.0, 0.0, 0.0, 0.0, 1.0]));
    assert!((eig["det"].as_f64().unwrap() - 3.0).abs() < 1e-12);

    e.lattice_build(3);
    assert!(e.warp(&[2.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], 1.0));
    assert_eq!(e.len(Group::Warp, Chan::Positions), e.len(Group::Solid, Chan::Positions));
    assert!(e.len(Group::Lattice, Chan::Positions) > 0);

    assert_eq!(json(e.surface_set("x^2 + y^2"))["ok"], true);
    json(e.surface_mesh(16, 2.0, 0.0));
    assert_eq!(e.len(Group::Surface, Chan::Scalars), 17 * 17);
    assert!(e.surface_descend(1.0, 1.0, 0.0, 0.1, 50, 2.0) > 5);

    assert_eq!(json(e.field_set("-y", "x", "0"))["ok"], true);
    e.field_seed(100, 2.0, 7);
    e.field_step(0.0, 0.02);
    assert_eq!(e.len(Group::Particles, Chan::Positions), 300);
    assert!(e.field_flux_sphere(0.0, 0.0, 0.0, 1.0, 0.0).abs() < 1e-9);

    let ids = json(Engine::atlas_search("pythagoras", "", ""));
    assert_eq!(ids[0], "pythagorean-theorem");

    e.history_push("Open", "", "a");
    e.history_push("Edit", "", "b");
    assert_eq!(e.history_undo().as_deref(), Some("a"));
    assert_eq!(e.history_redo().as_deref(), Some("b"));
}
