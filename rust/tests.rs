use crate::parser::Parser;
use crate::timeline::compile;

fn eval(src: &str, at: f64) -> Vec<(String, f64, f64, f64, String)> {
    let script = Parser::parse(src).expect("parse");
    let c = compile(&script, 960.0, 540.0).expect("compile");
    c.sample(at)
        .into_iter()
        .flatten()
        .map(|s| {
            (
                s.name.to_string(),
                s.transform.x,
                s.transform.y,
                s.alpha,
                s.content.to_string(),
            )
        })
        .collect()
}

#[test]
fn parser_accepts_units_comments_and_escapes() {
    let src = r#"
        # a comment
        def text a1 { content = "月\"色" fontSize = 3.4% x = 50% y = 66% color = 0xffe066 duration = 4s }
        set a1 {} 4000ms
        then set a1 { alpha = 0.5 } 500ms
    "#;
    let script = Parser::parse(src).unwrap();
    assert_eq!(script.defs.len(), 1);
    assert_eq!(script.chains.len(), 1);
    assert_eq!(script.chains[0].segments.len(), 2);
    assert_eq!(script.chains[0].segments[1].duration_ms, 500.0);
    assert_eq!(script.defs[0].attrs.get_str("content"), Some("月\"色"));
}

#[test]
fn interpolation_is_linear_and_holds_at_end() {
    let src = r#"
        def text a { content = "A" x = 0% y = 50% fontSize = 10% duration = 3s }
        set a { x = 0% } 1s
        then set a { x = 100% } 1s
    "#;
    let v0 = eval(src, 0.0);
    assert!((v0[0].1 - 0.0).abs() < 1e-9);
    let v = eval(src, 1500.0);
    assert!((v[0].1 - 50.0).abs() < 1e-9);
    let v = eval(src, 2500.0);
    assert!((v[0].1 - 100.0).abs() < 1e-9);
}

#[test]
fn transform_group_resets_to_def_when_a_different_channel_is_between() {
    let src = r#"
        def text a { content = "A" x = 10% y = 10% fontSize = 10% duration = 5s }
        set a { x = 20% } 1s
        then set a { alpha = 1 } 1s
        then set a { y = 30% } 1s
    "#;
    let v = eval(src, 2500.0);
    // x resets to the def 10%; y interpolates 10% -> 30%.
    assert!((v[0].1 - 10.0).abs() < 1e-9, "x={}", v[0].1);
    assert!((v[0].2 - 20.0).abs() < 1e-9, "y={}", v[0].2);
}

#[test]
fn content_and_font_size_switch_at_segment_end() {
    let src = r#"
        def text a { content = "A" fontSize = 10% duration = 4s }
        set a {} 1s
        then set a { content = "B" fontSize = 20% } 1s
    "#;
    assert_eq!(eval(src, 900.0)[0].4, "A");
    // Official bas.js applies segment N's content on the previous
    // animation's `animationend`, i.e. at the start of segment N.
    assert_eq!(eval(src, 1000.0)[0].4, "B");
    assert_eq!(eval(src, 1900.0)[0].4, "B");
    let script = Parser::parse(src).unwrap();
    let c = compile(&script, 960.0, 540.0).unwrap();
    let s = c.sample(1000.0)[0].unwrap();
    assert!((s.font_size - 192.0).abs() < 1e-9);
}

#[test]
fn percent_coordinates_are_not_resolved_to_stage_for_children() {
    let src = r#"
        def text p { content = "P" x = 50% y = 50% fontSize = 20% anchorX = 0.5 anchorY = 0.5 }
        def text c { content = "C" x = 46% y = 0% fontSize = 10% anchorX = 0.5 anchorY = 0.5 parent = "p" }
    "#;
    let script = Parser::parse(src).unwrap();
    let c = compile(&script, 960.0, 540.0).unwrap();
    let p = c.object_index("p").unwrap();
    let ch = c.object_index("c").unwrap();
    assert_eq!(c.objects[ch].parent, Some(p));
    let st = c.sample(0.0)[ch].unwrap();
    assert!((st.transform.x - 46.0).abs() < 1e-9);
    assert!(st.transform.x_pct);
}

#[test]
fn parent_cycle_is_rejected() {
    let src = r#"
        def text a { x = 0% parent = "b" }
        def text b { x = 0% parent = "a" }
    "#;
    let script = Parser::parse(src).unwrap();
    assert!(compile(&script, 960.0, 540.0).is_err());
}

#[test]
fn budget_limits_are_enforced() {
    let mut src = String::new();
    for i in 0..30 {
        src.push_str(&format!(
            "def text a{i} {{ content = \"x\" duration = 1s }}\n"
        ));
    }
    let script = Parser::parse(&src).unwrap();
    let c = compile(&script, 960.0, 540.0).unwrap();
    let report = crate::validate::check_compiled(&c, crate::Tier::Legacy);
    assert!(!report.ok());
}

#[test]
fn svg_renderer_contains_real_text() {
    let src = r#"
        def text a { content = "月" x = 50% y = 50% fontSize = 10% color = 0xffe066 }
        set a {} 2000ms
    "#;
    let script = Parser::parse(src).unwrap();
    let c = compile(&script, 960.0, 540.0).unwrap();
    let opts = crate::render::RenderOptions::default();
    let svg = crate::render::render_svg(&c, 100.0, &opts);
    assert!(svg.contains("<text"));
    assert!(svg.contains("月"));
    assert!(svg.contains("translate("));
}

#[cfg(feature = "cairo")]
#[test]
fn cairo_renderer_draws_pixels() {
    let src = r#"
        def text a { content = "█" x = 50% y = 50% fontSize = 20% color = 0xffffff fontFamily = "Noto Sans CJK SC" anchorX = 0.5 anchorY = 0.5 duration = 2s }
        set a {} 2s
    "#;
    let script = Parser::parse(src).unwrap();
    let c = compile(&script, 960.0, 540.0).unwrap();
    let opts = crate::render::RenderOptions {
        width: 320,
        height: 180,
        ..Default::default()
    };
    let (_stats, img) = crate::render::render_rgba(&c, 100.0, &opts).unwrap();
    assert_eq!(img.data.len(), 320 * 180 * 4);
    assert!(img
        .data
        .chunks_exact(4)
        .any(|p| p[0] > 100 || p[1] > 100 || p[2] > 100));
}

#[test]
fn all_project_scenes_parse_compile_and_sample() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/scenes");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut count = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|x| x.to_str()) != Some("bas") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let script = Parser::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let c =
            compile(&script, 960.0, 540.0).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for t in [0.0, c.duration_ms * 0.5, (c.duration_ms - 1.0).max(0.0)] {
            let _ = c.sample(t);
        }
        count += 1;
    }
    assert!(
        count >= 15,
        "expected the published scene set, found {count}"
    );
}
