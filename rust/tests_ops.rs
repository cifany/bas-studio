use bas_engine::{
    DefKind, Parser, Script, Value, batch_clone_element, compile, duplicate_element, hit_test,
    layout_boxes, refresh_source_bytes, set_color, set_content, set_font_size, set_position,
    timeline_clips, to_source,
};

fn parse(source: &str) -> Script {
    Parser::parse(source).expect("test source should parse")
}

fn demo() -> Script {
    parse(include_str!("demo.bas"))
}

fn count_chains(script: &Script, target: &str) -> usize {
    script
        .chains
        .iter()
        .filter(|chain| chain.target == target)
        .count()
}

const CLONE_SOURCE: &str = r#"
def text hero {
    content = "A" x = 50% y = 40% alpha = 1 duration = 1000ms
}
set hero { x = 40% y = 30% } 500ms
then set hero { x = 60% } 500ms
"#;

const STAGGER_SOURCE: &str = r#"
def text a {
    content = "x" x = 50% y = 50% alpha = 1 duration = 2s
}
set a { alpha = 0 x = 50% } 200ms
then set a { alpha = 1 } 800ms
"#;

#[test]
fn serialize_public_api_round_trips_demo_and_refreshes_bytes() {
    let mut script = demo();
    let once = to_source(&script);
    let reparsed = parse(&once);
    assert_eq!(script.defs.len(), reparsed.defs.len());
    assert_eq!(script.chains.len(), reparsed.chains.len());
    for (a, b) in script.defs.iter().zip(&reparsed.defs) {
        assert_eq!(a.name, b.name);
        assert_eq!(a.kind, b.kind);
        assert_eq!(a.attrs, b.attrs);
    }
    for (a, b) in script.chains.iter().zip(&reparsed.chains) {
        assert_eq!(a.target, b.target);
        assert_eq!(a.segments.len(), b.segments.len());
        for (sa, sb) in a.segments.iter().zip(&b.segments) {
            assert_eq!(sa.attrs, sb.attrs);
            assert!((sa.duration_ms - sb.duration_ms).abs() < 1e-9);
        }
    }
    assert_eq!(to_source(&reparsed), once);
    refresh_source_bytes(&mut script);
    assert_eq!(script.source_bytes, once.len());
}

#[test]
fn duplicate_element_deep_copies_def_and_chains() {
    let mut script = parse(CLONE_SOURCE);
    let original_def = script.def("hero").cloned().expect("hero");
    let new_id = duplicate_element(&mut script, "hero", 10.0, -20.0).expect("duplicate");
    assert_eq!(new_id, "hero_copy");
    assert_eq!(script.defs.len(), 2);
    assert_eq!(count_chains(&script, "hero"), 1);
    assert_eq!(count_chains(&script, &new_id), 1);

    let clone = script.def(&new_id).expect("clone");
    assert_eq!(
        clone.attrs.get("content"),
        original_def.attrs.get("content")
    );
    assert_eq!(clone.attrs.get("alpha"), Some(&Value::Number(1.0)));
    assert_eq!(clone.attrs.get("x"), Some(&Value::Percent(60.0)));
    assert_eq!(clone.attrs.get("y"), Some(&Value::Percent(20.0)));

    let original_chain = script
        .chains
        .iter()
        .find(|chain| chain.target == "hero")
        .expect("original chain");
    let clone_chain = script
        .chains
        .iter()
        .find(|chain| chain.target == new_id)
        .expect("clone chain");
    assert_eq!(clone_chain.segments.len(), original_chain.segments.len());
    for (a, b) in clone_chain.segments.iter().zip(&original_chain.segments) {
        assert_eq!(a.attrs, b.attrs);
        assert!((a.duration_ms - b.duration_ms).abs() < 1e-9);
    }
    assert_eq!(script.source_bytes, to_source(&script).len());
}

#[test]
fn duplicate_element_keeps_parent_and_uses_pixel_semantics_for_numbers() {
    let mut script = parse(
        r#"
        def text parent { content = "P" x = 10% y = 10% }
        def text child { content = "C" parent = "parent" x = 480 y = 270 duration = 1s }
        "#,
    );
    let id = duplicate_element(&mut script, "child", 12.0, -5.0).expect("duplicate");
    let clone = script.def(&id).expect("clone");
    assert_eq!(clone.attrs.get_str("parent"), Some("parent"));
    assert_eq!(clone.attrs.get("x"), Some(&Value::Number(492.0)));
    assert_eq!(clone.attrs.get("y"), Some(&Value::Number(265.0)));
    // Child objects are deliberately not duplicated.
    assert_eq!(script.defs.len(), 3);
    assert!(script.def("parent_copy").is_none());
}

#[test]
fn duplicate_element_generates_unique_ids_and_clamps_percent_only() {
    let mut script = parse(
        r#"
        def text a { content = "A" x = 95% y = 2% duration = 1s }
        set a {} 1s
        "#,
    );
    let first = duplicate_element(&mut script, "a", 10.0, -10.0).unwrap();
    let second = duplicate_element(&mut script, "a", 0.0, 0.0).unwrap();
    let third = duplicate_element(&mut script, "a", 0.0, 0.0).unwrap();
    assert_eq!(first, "a_copy");
    assert_eq!(second, "a_copy2");
    assert_eq!(third, "a_copy3");
    assert_eq!(
        script.def(&first).unwrap().attrs.get("x"),
        Some(&Value::Percent(100.0))
    );
    assert_eq!(
        script.def(&first).unwrap().attrs.get("y"),
        Some(&Value::Percent(0.0))
    );
    assert!(duplicate_element(&mut script, "missing", 0.0, 0.0).is_err());
}

#[test]
fn batch_clone_applies_offsets_hold_segments_and_duration_extension() {
    let mut script = parse(STAGGER_SOURCE);
    let ids = batch_clone_element(&mut script, "a", 3, 5.0, 0.0, 100.0).expect("batch clone");
    assert_eq!(ids, vec!["a_copy", "a_copy2", "a_copy3"]);
    assert_eq!(script.defs.len(), 4);

    for (i, id) in ids.iter().enumerate() {
        let def = script.def(id).expect("clone def");
        assert_eq!(
            def.attrs.get("x"),
            Some(&Value::Percent(50.0 + 5.0 * i as f64))
        );
        if i == 0 {
            // Zero delay: no hold and no visibility change; the first copy is
            // immediately visible like the original.
            assert_eq!(def.attrs.get("alpha"), Some(&Value::Number(1.0)));
            assert_eq!(def.attrs.get("duration"), Some(&Value::Time(2000.0)));
        } else {
            let delay = 100.0 * i as f64;
            assert_eq!(def.attrs.get("alpha"), Some(&Value::Number(0.0)));
            assert_eq!(
                def.attrs.get("duration"),
                Some(&Value::Time(2000.0 + delay))
            );
            let chain = script
                .chains
                .iter()
                .find(|chain| chain.target == *id)
                .expect("clone chain");
            let hold = &chain.segments[0];
            assert_eq!(hold.attrs.len(), 1);
            assert_eq!(hold.attrs.get_num("alpha"), Some(0.0));
            assert!((hold.duration_ms - delay).abs() < 1e-9);
            assert_eq!(chain.segments.len(), 3);
        }
    }
    assert_eq!(script.source_bytes, to_source(&script).len());
}

#[test]
fn staggered_clone_of_pure_motion_object_restores_visibility() {
    let mut script = parse(
        r#"
        def text mover { content = "M" fontSize = 10% x = 20% y = 20% alpha = 1 duration = 1s }
        set mover { x = 40% } 1s
        "#,
    );
    let ids = batch_clone_element(&mut script, "mover", 2, 0.0, 0.0, 500.0).expect("batch");
    assert_eq!(ids.len(), 2);
    let chain = script
        .chains
        .iter()
        .find(|chain| chain.target == "mover_copy2")
        .expect("delayed clone chain");
    assert_eq!(chain.segments[0].attrs.get_num("alpha"), Some(0.0));
    assert_eq!(chain.segments[1].attrs.get_num("alpha"), Some(1.0));
    assert_eq!(chain.segments[1].duration_ms, 0.0);
    let compiled = compile(&script, 960.0, 540.0).expect("compile");
    let boxes = layout_boxes(&compiled, 700.0);
    let clone = boxes
        .iter()
        .find(|element| element.name == "mover_copy2")
        .expect("delayed clone visible after its hold");
    assert!(clone.alpha > 0.5);
}

#[test]
fn batch_clone_rejects_invalid_counts() {
    let mut script = parse(STAGGER_SOURCE);
    assert!(batch_clone_element(&mut script, "a", 0, 0.0, 0.0, 0.0).is_err());
    assert!(batch_clone_element(&mut script, "a", 65, 0.0, 0.0, 0.0).is_err());
    assert!(batch_clone_element(&mut script, "missing", 1, 0.0, 0.0, 0.0).is_err());
    assert!(batch_clone_element(&mut script, "a", 1, 0.0, 0.0, -1.0).is_err());
}

#[test]
fn base_setters_cover_text_button_path_and_clamping() {
    let mut script = parse(
        r#"
        def text t { content = "old" x = -10% y = 150% duration = 1s }
        def button b { text = "ok" duration = 1s }
        def path p { d = "M0 0 L1 1" duration = 1s }
        "#,
    );
    set_position(&mut script, "t", -25.0, 175.0).unwrap();
    assert_eq!(
        script.def("t").unwrap().attrs.get("x"),
        Some(&Value::Percent(0.0))
    );
    assert_eq!(
        script.def("t").unwrap().attrs.get("y"),
        Some(&Value::Percent(100.0))
    );

    set_content(&mut script, "t", "new").unwrap();
    set_content(&mut script, "b", "pressed").unwrap();
    assert_eq!(
        script.def("t").unwrap().attrs.get_str("content"),
        Some("new")
    );
    assert_eq!(
        script.def("b").unwrap().attrs.get_str("text"),
        Some("pressed")
    );
    assert!(set_content(&mut script, "p", "nope").is_err());

    set_font_size(&mut script, "t", 0.1).unwrap();
    assert_eq!(
        script.def("t").unwrap().attrs.get("fontSize"),
        Some(&Value::Percent(0.5))
    );
    set_font_size(&mut script, "t", 250.0).unwrap();
    assert_eq!(
        script.def("t").unwrap().attrs.get("fontSize"),
        Some(&Value::Percent(100.0))
    );

    set_color(&mut script, "t", 0x01FF_FFFF).unwrap();
    assert_eq!(
        script.def("t").unwrap().attrs.get("color"),
        Some(&Value::Hex(0xFF_FFFF))
    );
    assert!(set_position(&mut script, "missing", 0.0, 0.0).is_err());
    assert_eq!(script.source_bytes, to_source(&script).len());
}

#[test]
fn timeline_clips_report_hold_offsets_and_cap_end_to_duration() {
    let mut script = parse(STAGGER_SOURCE);
    let ids = batch_clone_element(&mut script, "a", 3, 5.0, 0.0, 100.0).unwrap();
    let compiled = compile(&script, 960.0, 540.0).expect("compile");
    let clips = timeline_clips(&script, &compiled);
    assert_eq!(clips.len(), compiled.objects.len());
    assert_eq!(clips[0].name, "a");
    assert_eq!(clips[0].kind, DefKind::Text);
    assert!((clips[0].start_ms - 0.0).abs() < 1e-9);
    for (i, id) in ids.iter().enumerate() {
        let clip = clips
            .iter()
            .find(|clip| clip.name == *id)
            .expect("clip for clone");
        assert!((clip.start_ms - 100.0 * i as f64).abs() < 1e-9);
        assert!(clip.end_ms <= compiled.duration_ms + 1e-9);
        assert!(clip.end_ms >= clip.start_ms);
    }
}

#[test]
fn layout_boxes_estimates_text_button_and_path_geometry() {
    let script = parse(
        r#"
        def text t { content = "AB" fontSize = 10% x = 50% y = 50% anchorX = 0.5 anchorY = 0.5 duration = 2s }
        def button b { text = "OK" fontSize = 10% x = 20% y = 20% anchorX = 0.5 anchorY = 0.5 duration = 2s }
        def path p { d = "M0 0 L10 10" width = 200 height = 100 x = 80% y = 80% anchorX = 0.5 anchorY = 0.5 duration = 2s }
        "#,
    );
    let compiled = compile(&script, 1000.0, 500.0).unwrap();
    let boxes = layout_boxes(&compiled, 100.0);
    assert_eq!(boxes.len(), 3);
    let text = boxes.iter().find(|b| b.name == "t").unwrap();
    assert!((text.width - 116.0).abs() < 1e-9);
    assert!((text.height - 125.0).abs() < 1e-9);
    assert!((text.x - 442.0).abs() < 1e-9);
    assert!((text.y - 187.5).abs() < 1e-9);
    let button = boxes.iter().find(|b| b.name == "b").unwrap();
    assert!((button.width - 156.0).abs() < 1e-9);
    assert!((button.height - 145.0).abs() < 1e-9);
    let path = boxes.iter().find(|b| b.name == "p").unwrap();
    assert!((path.width - 200.0).abs() < 1e-9);
    assert!((path.height - 100.0).abs() < 1e-9);
}

#[test]
fn hit_test_respects_rotation_z_order_and_alpha() {
    let script = parse(
        r#"
        def text back { content = "AB" fontSize = 10% x = 50% y = 50% anchorX = 0.5 anchorY = 0.5 rotateZ = 0 duration = 2s }
        def text front { content = "AB" fontSize = 10% x = 50% y = 50% anchorX = 0.5 anchorY = 0.5 rotateZ = 90 duration = 2s }
        "#,
    );
    let compiled = compile(&script, 1000.0, 500.0).unwrap();
    assert_eq!(
        hit_test(&compiled, 100.0, 500.0, 250.0).as_deref(),
        Some("front")
    );
    // 60px to the right is outside the unrotated 116x125 box but inside the
    // 90-degree rotated one.
    assert_eq!(
        hit_test(&compiled, 100.0, 560.0, 250.0).as_deref(),
        Some("front")
    );
    assert_eq!(hit_test(&compiled, 100.0, 900.0, 250.0), None);

    let script = parse(
        r#"
        def text back { content = "AB" fontSize = 10% x = 50% y = 50% anchorX = 0.5 anchorY = 0.5 zIndex = 5 duration = 2s }
        def text front { content = "AB" fontSize = 10% x = 50% y = 50% anchorX = 0.5 anchorY = 0.5 zIndex = 0 duration = 2s }
        "#,
    );
    let compiled = compile(&script, 1000.0, 500.0).unwrap();
    assert_eq!(
        hit_test(&compiled, 100.0, 500.0, 250.0).as_deref(),
        Some("back")
    );

    let script = parse(
        r#"
        def text invisible { content = "AB" fontSize = 10% x = 50% y = 50% anchorX = 0.5 anchorY = 0.5 alpha = 0 duration = 2s }
        "#,
    );
    let compiled = compile(&script, 1000.0, 500.0).unwrap();
    let boxes = layout_boxes(&compiled, 100.0);
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].alpha, 0.0);
    // Fully transparent objects are not click targets in the editor.
    assert_eq!(hit_test(&compiled, 100.0, 500.0, 250.0), None);
    assert_eq!(hit_test(&compiled, 100.0, 900.0, 250.0), None);
}

#[test]
fn edited_scripts_remain_parser_compatible() {
    let mut script = parse(STAGGER_SOURCE);
    batch_clone_element(&mut script, "a", 3, 5.0, 2.0, 120.0).unwrap();
    set_content(&mut script, "a", "quote: \" slash: \\ moon: 月").unwrap();
    let source = to_source(&script);
    let reparsed = parse(&source);
    assert_eq!(reparsed.defs.len(), script.defs.len());
    assert_eq!(reparsed.chains.len(), script.chains.len());
    assert_eq!(to_source(&reparsed), source);
}
