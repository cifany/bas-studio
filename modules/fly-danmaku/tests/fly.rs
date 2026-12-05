use std::collections::HashSet;

use bas_engine::{serialize::to_source, Parser, Script, Segment, Value as BasValue};
use bas_module_fly_danmaku::fly::{apply_burst_fly, apply_custom_angle_fly, FlyConfig};
use bas_module_fly_danmaku::handle_request;
use serde_json::json;

const SOURCE: &str = r#"
def text a {
    content = "x" x = 50% y = 50% fontSize = 4% anchorX = 0.5 anchorY = 0.5 duration = 1s
}
set a { alpha = 0 } 200ms
then set a { alpha = 1 } 800ms
"#;

fn parse(source: &str) -> Script {
    Parser::parse(source).expect("test source should parse")
}

fn fly_script() -> Script {
    parse(SOURCE)
}

fn last_fly_segment<'a>(script: &'a Script, id: &str) -> &'a Segment {
    script
        .chains
        .iter()
        .filter(|chain| chain.target == id)
        .last()
        .and_then(|chain| chain.segments.last())
        .expect("fly segment")
}

fn apply_once(
    mut script: Script,
    cfg: &FlyConfig,
) -> (Script, bas_module_fly_danmaku::fly::FlyReport) {
    let report = apply_custom_angle_fly(&mut script, "a", cfg, 960.0, 540.0).expect("fly");
    (script, report)
}

#[test]
fn custom_fly_is_deterministic_and_matches_angle_direction() {
    let cfg = FlyConfig {
        min_angle_deg: 0.0,
        max_angle_deg: 360.0,
        distance: 240.0,
        duration_ms: 1000.0,
        rotate_speed: 540.0,
        seed: 42,
    };
    let (script_a, report_a) = apply_once(fly_script(), &cfg);
    let (_, report_b) = apply_once(fly_script(), &cfg);
    assert_eq!(report_a, report_b);
    assert_eq!(report_a.element_ids, vec!["a"]);
    assert_eq!(report_a.angles_deg.len(), 1);
    assert!((report_a.start_ms - 1000.0).abs() < 1e-9);
    let angle = report_a.angles_deg[0];
    assert!((0.0..=360.0).contains(&angle));

    let segment = last_fly_segment(&script_a, "a");
    let expected_x = 50.0 + angle.to_radians().cos() * cfg.distance / 960.0 * 100.0;
    let expected_y = 50.0 - angle.to_radians().sin() * cfg.distance / 540.0 * 100.0;
    let x = segment.attrs.get_num("x").expect("x");
    let y = segment.attrs.get_num("y").expect("y");
    assert!((x - expected_x).abs() < 1e-9);
    assert!((y - expected_y).abs() < 1e-9);
    assert!((segment.attrs.get_num("rotateZ").expect("rotate") - 540.0).abs() < 1e-9);
    assert_eq!(segment.attrs.get("alpha"), Some(&BasValue::Number(1.0)));
    assert!((segment.duration_ms - 1000.0).abs() < 1e-9);
    assert_eq!(
        script_a.def("a").unwrap().attrs.get("duration"),
        Some(&BasValue::Time(2200.0))
    );
    assert_eq!(script_a.source_bytes, to_source(&script_a).len());
}

#[test]
fn custom_fly_clamps_to_axis_intervals() {
    let up = FlyConfig {
        min_angle_deg: 90.0,
        max_angle_deg: 90.0,
        distance: 270.0,
        duration_ms: 500.0,
        rotate_speed: 0.0,
        seed: 7,
    };
    let (script, report) = apply_once(fly_script(), &up);
    assert_eq!(report.angles_deg, vec![90.0]);
    let segment = last_fly_segment(&script, "a");
    assert!((segment.attrs.get_num("x").unwrap() - 50.0).abs() < 1e-9);
    assert!((segment.attrs.get_num("y").unwrap() - 0.0).abs() < 1e-9);

    let right = FlyConfig {
        min_angle_deg: 0.0,
        max_angle_deg: 0.0,
        seed: 9,
        ..up
    };
    let (script, report) = apply_once(fly_script(), &right);
    assert_eq!(report.angles_deg, vec![0.0]);
    let segment = last_fly_segment(&script, "a");
    let expected_x = 50.0 + 270.0 / 960.0 * 100.0;
    assert!((segment.attrs.get_num("x").unwrap() - expected_x).abs() < 1e-9);
    assert!((segment.attrs.get_num("y").unwrap() - 50.0).abs() < 1e-9);
}

#[test]
fn custom_fly_validates_configuration() {
    let base = FlyConfig::default();
    let cases = [
        FlyConfig {
            min_angle_deg: 400.0,
            ..base.clone()
        },
        FlyConfig {
            max_angle_deg: -1.0,
            ..base.clone()
        },
        FlyConfig {
            min_angle_deg: 200.0,
            max_angle_deg: 100.0,
            ..base.clone()
        },
        FlyConfig {
            distance: 0.0,
            ..base.clone()
        },
        FlyConfig {
            duration_ms: 0.0,
            ..base.clone()
        },
    ];
    for cfg in cases {
        let mut script = fly_script();
        assert!(apply_custom_angle_fly(&mut script, "a", &cfg, 960.0, 540.0).is_err());
    }
    let mut script = fly_script();
    assert!(apply_custom_angle_fly(&mut script, "a", &base, 0.0, 540.0).is_err());
    assert!(apply_custom_angle_fly(&mut script, "missing", &base, 960.0, 540.0).is_err());
}

#[test]
fn burst_fly_creates_unique_ids_and_angles() {
    let cfg = FlyConfig {
        min_angle_deg: 0.0,
        max_angle_deg: 360.0,
        distance: 180.0,
        duration_ms: 700.0,
        rotate_speed: 120.0,
        seed: 11,
    };
    let mut script = fly_script();
    let report = apply_burst_fly(&mut script, "a", 5, &cfg, 960.0, 540.0).expect("burst");
    assert_eq!(report.element_ids.len(), 5);
    assert_eq!(report.angles_deg.len(), 5);
    assert!((report.start_ms - 0.0).abs() < 1e-9);
    assert_eq!(script.defs.len(), 6);
    let unique: HashSet<&String> = report.element_ids.iter().collect();
    assert_eq!(unique.len(), 5);
    for (id, angle) in report.element_ids.iter().zip(&report.angles_deg) {
        assert!((0.0..=360.0).contains(angle));
        let def = script.def(id).expect("burst def");
        assert_eq!(def.attrs.get("alpha"), Some(&BasValue::Number(1.0)));
        assert_eq!(
            def.attrs.get("duration"),
            Some(&BasValue::Time(cfg.duration_ms + 200.0))
        );
        let chains: Vec<_> = script
            .chains
            .iter()
            .filter(|chain| chain.target == *id)
            .collect();
        assert_eq!(chains.len(), 1);
        assert_eq!(chains[0].segments.len(), 1);
        assert!((chains[0].segments[0].duration_ms - cfg.duration_ms).abs() < 1e-9);
    }

    let mut again = fly_script();
    let report_again = apply_burst_fly(&mut again, "a", 5, &cfg, 960.0, 540.0).unwrap();
    assert_eq!(report, report_again);
    assert_eq!(to_source(&script), to_source(&again));
}

#[test]
fn burst_fly_rejects_invalid_counts() {
    let cfg = FlyConfig::default();
    let mut script = fly_script();
    assert!(apply_burst_fly(&mut script, "a", 0, &cfg, 960.0, 540.0).is_err());
    assert!(apply_burst_fly(&mut script, "a", 33, &cfg, 960.0, 540.0).is_err());
    assert!(apply_burst_fly(&mut script, "missing", 1, &cfg, 960.0, 540.0).is_err());
}

#[test]
fn protocol_apply_and_reroll_are_module_owned() {
    let response = handle_request(&json!({
        "id": 2,
        "method": "invoke",
        "action": "apply",
        "context": {
            "script": SOURCE,
            "selected": "a",
            "stage_w": 960.0,
            "stage_h": 540.0,
            "params": {
                "min_angle_deg": 15.0,
                "max_angle_deg": 165.0,
                "distance": 320.0,
                "duration_ms": 1200.0,
                "rotate_speed": 90.0,
                "count": 3.0,
                "seed": 2026.0
            }
        }
    }));
    assert_eq!(response["ok"], true);
    let selected = response["selected"].as_str().unwrap();
    assert!(selected.starts_with("a_"));
    assert!(response["script"].as_str().unwrap().contains(selected));
    assert!(response["focus_time_ms"].as_f64().unwrap() > 0.0);

    let reroll = handle_request(&json!({
        "method": "invoke",
        "action": "reroll",
        "context": {"params": {"seed": 2026.0}}
    }));
    assert_eq!(reroll["ok"], true);
    assert_ne!(reroll["params"]["seed"].as_f64(), Some(2026.0));
}

#[test]
fn edited_scripts_remain_parser_compatible() {
    let mut script = fly_script();
    apply_custom_angle_fly(&mut script, "a", &FlyConfig::default(), 960.0, 540.0).unwrap();
    let source = to_source(&script);
    let reparsed = parse(&source);
    assert_eq!(reparsed.defs.len(), script.defs.len());
    assert_eq!(reparsed.chains.len(), script.chains.len());
    assert_eq!(to_source(&reparsed), source);
}

#[test]
fn fly_rejects_parented_objects() {
    let mut script = parse(
        r#"
        def text parent { content = "P" x = 50% y = 50% width = 200 height = 200 duration = 2s }
        def text child { content = "C" x = 50% y = 50% parent = "parent" duration = 2s }
        set child { alpha = 1 } 500ms
        "#,
    );
    let cfg = FlyConfig::default();
    assert!(apply_custom_angle_fly(&mut script, "child", &cfg, 960.0, 540.0).is_err());
    assert!(apply_burst_fly(&mut script, "child", 3, &cfg, 960.0, 540.0).is_err());
}
