//! A native BAS (bilibili advanced danmaku, mode=9) engine.
//!
//! The crate is intentionally a single flat library:
//!
//! - [`parser`] turns BAS source into a compact AST.
//! - [`timeline`] compiles `set`/`then set` into per-channel tracks and samples
//!   any video timestamp without DOM or CSS.
//! - [`validate`] enforces the published 24/384/512-object budgets.
//! - [`render`] draws a sampled frame with Cairo/Pango (default feature) or
//!   emits portable SVG.
//!
//! No third-party Rust crates are used. The optional `cairo` feature binds to
//! the system Cairo/Pango libraries, which are the same text stack used by the
//! browser on Linux and give high-quality CJK glyphs at native speed.

pub mod ast;
pub mod error;
pub mod lexer;
pub mod ops;
pub mod parser;
pub mod serialize;
pub mod timeline;
pub mod validate;
pub mod value;

#[cfg(feature = "cairo")]
pub mod cairo;
pub mod path;
pub mod render;
pub mod svg;

pub use ast::{Chain, Def, DefKind, Script, Segment};
pub use error::{Error, Pos, Result};
pub use ops::{
    batch_clone_element, duplicate_element, hit_test, layout_boxes, set_color, set_content,
    set_font_size, set_position, timeline_clips, Clip, ElementBox,
};
pub use parser::Parser;
pub use render::{FrameStats, RenderOptions};
pub use serialize::{refresh_source_bytes, to_source};
pub use timeline::{
    compile, BaseAttrs, Color, Compiled, CompiledObject, ObjectState, Stats, Transform,
};
pub use validate::{check_compiled, validate_script, CheckReport, Limits, Tier};
pub use value::{Attrs, Value};

/// Parse and compile a BAS source string.
pub fn load_str(source: &str, width: f64, height: f64) -> Result<Compiled> {
    let script = Parser::parse(source)?;
    let structural = validate_script(&script);
    if !structural.is_empty() {
        return Err(Error::at(structural.join("; "), 0, 0));
    }
    compile(&script, width, height)
}

/// Parse a BAS file and compile it for a stage size.
pub fn load_file(path: impl AsRef<std::path::Path>, width: f64, height: f64) -> Result<Compiled> {
    let path = path.as_ref();
    let text = std::fs::read_to_string(path)
        .map_err(|e| Error::at(format!("cannot read {}: {e}", path.display()), 0, 0))?;
    load_str(&text, width, height)
}

#[cfg(test)]
mod tests;
