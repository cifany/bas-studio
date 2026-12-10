use bas_engine::Parser;
use bas_module_preset_pack::effects::{apply, Params};

const SAMPLE: &str = r#"def text title {
  content = "月色真美"
  fontSize = 6%
  x = 50%
  y = 55%
  anchorX = 0.5
  anchorY = 0.5
  color = 0xffe6a8
  duration = 4s
}
set title { alpha = 1 } 400ms
then set title {} 2000ms
"#;

fn run(kind: &str, variant: u8) {
    let script = Parser::parse(SAMPLE).expect("sample parses");
    let params = Params::default();
    let outcome = apply(kind, variant, script, "title", 960.0, 540.0, params)
        .unwrap_or_else(|error| panic!("{kind} v{variant}: {error}"));
    let source = bas_engine::serialize::to_source(&outcome.script);
    let reparsed = Parser::parse(&source).unwrap_or_else(|error| panic!("{kind} v{variant} reparse: {error}"));
    bas_engine::load_str(&source, 960.0, 540.0)
        .unwrap_or_else(|error| panic!("{kind} v{variant} compile: {error}"));
    assert!(reparsed.def(&outcome.selected).is_some(), "{kind} v{variant} selected missing");
}

#[test]
fn all_sixteen_kinds_cover_fifteen_variants() {
    for kind in [
        "enter", "loop", "exit", "orbit", "flight", "trail", "spring", "vertical",
        "arc", "scatter", "outline", "halo", "spark", "particles", "ripple", "transition",
    ] {
        for variant in 1..=15 {
            run(kind, variant);
        }
    }
}

#[test]
fn parented_objects_are_rejected() {
    let script = Parser::parse(
        r#"def text p { content = "父" fontSize = 5% x = 50% y = 50% }
def text c { content = "子" fontSize = 5% x = 0% y = 0% parent = "p" }
set p {} 1s
set c {} 1s
"#,
    )
    .unwrap();
    let error = apply("enter", 1, script, "c", 960.0, 540.0, Params::default()).unwrap_err();
    assert!(error.to_string().contains("parented"));
}

#[test]
fn deterministic_for_same_seed() {
    let one = apply("particles", 14, Parser::parse(SAMPLE).unwrap(), "title", 960.0, 540.0, Params::default()).unwrap();
    let two = apply("particles", 14, Parser::parse(SAMPLE).unwrap(), "title", 960.0, 540.0, Params::default()).unwrap();
    assert_eq!(
        bas_engine::serialize::to_source(&one.script),
        bas_engine::serialize::to_source(&two.script)
    );
}

#[test]
fn all_twenty_themes_cover_forty_variants() {
    for theme in bas_module_preset_pack::effects::themes::THEMES {
        for variant in 1..=40 {
            run(theme.id, variant);
        }
    }
}

#[test]
fn themed_presets_are_deterministic_and_parent_safe() {
    let one = apply("cyber", 40, Parser::parse(SAMPLE).unwrap(), "title", 960.0, 540.0, Params::default()).unwrap();
    let two = apply("cyber", 40, Parser::parse(SAMPLE).unwrap(), "title", 960.0, 540.0, Params::default()).unwrap();
    assert_eq!(
        bas_engine::serialize::to_source(&one.script),
        bas_engine::serialize::to_source(&two.script)
    );
    let script = Parser::parse(
        r#"def text p { content = "父" fontSize = 5% x = 50% y = 50% }
def text c { content = "子" fontSize = 5% x = 0% y = 0% parent = "p" }
set p {} 1s
set c {} 1s
"#,
    )
    .unwrap();
    assert!(apply("ink", 1, script, "c", 960.0, 540.0, Params::default()).is_err());
}
