//! Stable, parser-compatible serialization of [`Script`] back to BAS source.
//!
//! The writer is intentionally conservative: it only emits syntax accepted by
//! [`crate::parser::Parser`] and preserves the insertion order of [`Attrs`].
//! Attribute values are formatted with [`Value`]'s `Display` implementation;
//! strings (including strings nested in arrays/objects) use an explicit
//! BAS-safe quoting routine because the lexer's escape vocabulary is smaller
//! than Rust's `Debug` escape vocabulary.

use crate::ast::{Chain, Def, Script, Segment};
use crate::value::{Attrs, Value};

/// Serialize a script to canonical BAS source.
///
/// The output is deterministic: definitions are emitted in order, followed by
/// chains in order, each chain using one `set` and zero or more `then set`
/// statements. The function never mutates `script`; call
/// [`refresh_source_bytes`] after editing a script if `source_bytes` is used
/// for budget reporting.
pub fn to_source(script: &Script) -> String {
    let mut blocks: Vec<String> = Vec::with_capacity(script.defs.len() + script.chains.len());
    for def in &script.defs {
        blocks.push(def_source(def));
    }
    for chain in &script.chains {
        blocks.push(chain_source(chain));
    }
    let mut out = blocks.join("\n\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

/// Recompute `script.source_bytes` from the canonical serialized form.
///
/// Mutating operations in [`crate::ops`] call this
/// after every successful edit so budget checks see the current source size.
pub fn refresh_source_bytes(script: &mut Script) {
    script.source_bytes = to_source(script).len();
}

fn def_source(def: &Def) -> String {
    let mut out = String::with_capacity(64 + def.attrs.len() * 24);
    out.push_str("def ");
    out.push_str(def.kind.as_str());
    out.push(' ');
    out.push_str(&def.name);
    out.push_str(" {\n");
    write_attrs(&mut out, &def.attrs);
    out.push('}');
    out
}

fn chain_source(chain: &Chain) -> String {
    let mut out = String::with_capacity(64 + chain.segments.len() * 48);
    if chain.segments.is_empty() {
        // The parser cannot represent an empty chain, but keeping a valid
        // placeholder is safer than emitting a dangling header.
        out.push_str("set ");
        out.push_str(&chain.target);
        out.push_str(" {\n} 0ms");
        return out;
    }
    for (index, segment) in chain.segments.iter().enumerate() {
        if index != 0 {
            out.push('\n');
            out.push_str("then ");
        }
        out.push_str("set ");
        out.push_str(&chain.target);
        out.push_str(" {\n");
        write_attrs(&mut out, &segment.attrs);
        out.push_str("} ");
        write_duration(&mut out, segment);
        out.push_str("ms");
    }
    out
}

fn write_duration(out: &mut String, segment: &Segment) {
    // Parsed scripts always have finite, non-negative durations. Clamp
    // hand-built ASTs too so the emitted source stays re-parsable.
    let ms = if segment.duration_ms.is_finite() {
        segment.duration_ms.max(0.0)
    } else {
        0.0
    };
    out.push_str(&ms.to_string());
}

fn write_attrs(out: &mut String, attrs: &Attrs) {
    for (key, value) in attrs.iter() {
        out.push_str("  ");
        write_key(out, key);
        out.push_str(" = ");
        write_value(out, value);
        out.push('\n');
    }
}

fn write_key(out: &mut String, key: &str) {
    if is_ident(key) {
        out.push_str(key);
    } else {
        write_quoted(out, key);
    }
}

/// BAS identifiers accept the same character classes as the lexer.
fn is_ident(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first == '_' || first.is_alphabetic()) && chars.all(|c| c == '_' || c.is_alphanumeric())
}

fn write_value(out: &mut String, value: &Value) {
    match value {
        Value::Str(text) => write_quoted(out, text),
        Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index != 0 {
                    out.push_str(", ");
                }
                write_value(out, item);
            }
            out.push(']');
        }
        Value::Object(items) => {
            out.push('{');
            for (index, (key, item)) in items.iter().enumerate() {
                if index != 0 {
                    out.push_str(", ");
                }
                write_key(out, key);
                out.push_str(" = ");
                write_value(out, item);
            }
            out.push('}');
        }
        // Number/Percent/Time/Hex/Ident/Bool formatting is already valid BAS
        // and exact for values produced by the parser.
        other => out.push_str(&other.to_string()),
    }
}

/// Emit a double-quoted BAS string.
///
/// Only escapes understood by `lexer::Lexer::string` are used. Any other
/// character, including non-ASCII and control characters, is emitted raw;
/// the lexer accepts raw characters inside a string, so this is lossless.
fn write_quoted(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            other => out.push(other),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Parser;

    fn parse(source: &str) -> Script {
        Parser::parse(source).expect("test source must parse")
    }

    fn assert_same_script(left: &Script, right: &Script) {
        assert_eq!(left.defs.len(), right.defs.len(), "definition count");
        for (a, b) in left.defs.iter().zip(&right.defs) {
            assert_eq!(a.name, b.name, "definition name");
            assert_eq!(a.kind, b.kind, "definition kind for {}", a.name);
            assert_eq!(
                a.attrs.len(),
                b.attrs.len(),
                "attribute count for {}",
                a.name
            );
            for ((ka, va), (kb, vb)) in a.attrs.iter().zip(b.attrs.iter()) {
                assert_eq!(ka, kb, "attribute order/key for {}", a.name);
                assert_eq!(va, vb, "attribute value for {}.{ka}", a.name);
            }
        }
        assert_eq!(left.chains.len(), right.chains.len(), "chain count");
        for (a, b) in left.chains.iter().zip(&right.chains) {
            assert_eq!(a.target, b.target, "chain target");
            assert_eq!(a.segments.len(), b.segments.len(), "segment count");
            for (sa, sb) in a.segments.iter().zip(&b.segments) {
                assert!((sa.duration_ms - sb.duration_ms).abs() < 1e-9, "duration");
                assert_eq!(sa.attrs, sb.attrs, "segment attrs");
            }
        }
    }

    #[test]
    fn demo_round_trips_through_parser() {
        let original = parse(include_str!("demo.bas"));
        let source = to_source(&original);
        let reparsed = parse(&source);
        assert_same_script(&original, &reparsed);
        assert_eq!(to_source(&reparsed), source, "serialization must be stable");
        assert_eq!(reparsed.source_bytes, source.len());
    }

    #[test]
    fn strings_and_nested_values_are_safely_escaped() {
        let original = parse(
            r#"
            def text s {
                content = "quote: \" slash: \\ newline:\n tab:\t nul:\0 moon: 月"
                labels = ["a\"b", "月", "c\\d"]
                meta = { name = "x\"y", count = 2 }
                duration = 4s
            }
            set s { alpha = 0 } 1s
            "#,
        );
        let source = to_source(&original);
        let reparsed = parse(&source);
        assert_same_script(&original, &reparsed);
        assert_eq!(
            reparsed.defs[0].attrs.get_str("content"),
            Some("quote: \" slash: \\ newline:\n tab:\t nul:\0 moon: 月")
        );
    }

    #[test]
    fn refresh_source_bytes_tracks_canonical_output() {
        let mut script = parse(include_str!("demo.bas"));
        refresh_source_bytes(&mut script);
        assert_eq!(script.source_bytes, to_source(&script).len());
    }
}
