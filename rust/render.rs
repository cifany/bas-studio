use crate::timeline::Compiled;

#[derive(Clone, Copy, Debug, Default)]
pub struct Color32 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color32 {
    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };

    pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

#[derive(Clone, Debug)]
pub struct RenderOptions {
    pub width: u32,
    pub height: u32,
    pub background: Option<Color32>,
    pub text_shadow: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            width: 960,
            height: 540,
            background: Some(Color32::BLACK),
            text_shadow: true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct FrameStats {
    pub objects: usize,
    pub text_runs: usize,
    pub paths: usize,
    pub roots: usize,
}

#[cfg(feature = "cairo")]
pub use crate::cairo::{render_png, render_rgba, CairoRenderer, RgbaImage};

#[cfg(feature = "cairo")]
use crate::error::Result;
#[cfg(feature = "cairo")]
use std::path::Path;

#[cfg(feature = "cairo")]
pub fn render_png_default(
    compiled: &Compiled,
    t_ms: f64,
    path: impl AsRef<Path>,
) -> Result<FrameStats> {
    let opts = RenderOptions::default();
    render_png(compiled, t_ms, path, &opts)
}

/// Always available: render one frame to portable SVG. Useful on systems
/// without Cairo/Pango and for visual diffing in a browser.
pub fn render_svg(compiled: &Compiled, t_ms: f64, opts: &RenderOptions) -> String {
    crate::svg::render(compiled, t_ms, opts)
}
