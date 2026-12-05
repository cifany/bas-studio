//! Adapter between the flat `bas-engine` crate and GPUI's image element.

use std::sync::Arc;

use bas_engine::ast::Script;
use bas_engine::render::{CairoRenderer, RenderOptions};
use bas_engine::{CheckReport, Compiled, Parser, Tier, check_compiled, compile, validate_script};
use gpui_kit::RenderImage;

use crate::palette;

pub const STAGE_W: f64 = 960.0;
pub const STAGE_H: f64 = 540.0;
pub const PREVIEW_W: u32 = 960;
pub const PREVIEW_H: u32 = 540;

pub struct EnginePreview {
    renderer: CairoRenderer,
    opts: RenderOptions,
}

impl EnginePreview {
    pub fn new() -> Result<Self, String> {
        let renderer = CairoRenderer::new(PREVIEW_W, PREVIEW_H)
            .map_err(|e| format!("初始化 Cairo 渲染器失败：{e}"))?;
        let bg = palette::STAGE_BG;
        Ok(Self {
            renderer,
            opts: RenderOptions {
                width: PREVIEW_W,
                height: PREVIEW_H,
                background: Some(bas_engine::render::Color32::rgba(
                    ((bg >> 16) & 0xFF) as u8,
                    ((bg >> 8) & 0xFF) as u8,
                    (bg & 0xFF) as u8,
                    255,
                )),
                text_shadow: true,
            },
        })
    }

    /// Render one frame and convert BGRA/ARGB Cairo output to a GPUI texture.
    pub fn frame(&mut self, compiled: &Compiled, t_ms: f64) -> Result<Arc<RenderImage>, String> {
        self.renderer
            .draw(compiled, t_ms, &self.opts)
            .map_err(|e| format!("渲染失败：{e}"))?;
        let rgba = self
            .renderer
            .rgba()
            .map_err(|e| format!("读取像素失败：{e}"))?;
        // GPUI's RenderImage is BGRA (assets.rs documents the texture layout),
        // while bas-engine's Cairo bridge returns R,G,B,A. Swap red and blue.
        let mut data = rgba.data;
        for pixel in data.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        let buffer = image::RgbaImage::from_raw(rgba.width, rgba.height, data)
            .ok_or_else(|| "像素缓冲区尺寸不匹配".to_string())?;
        let frame = image::Frame::new(buffer);
        Ok(Arc::new(RenderImage::new(vec![frame])))
    }
}

pub struct CompiledScript {
    pub script: Script,
    pub compiled: Compiled,
    pub report: CheckReport,
}

/// Structurally validate and compile an already parsed script.
///
/// Used by live canvas drags: the AST is mutated in place and recompiled
/// without re-serializing or re-parsing the whole source on every mouse move.
pub fn compile_script(script: &Script) -> Result<CompiledScript, String> {
    let structural = validate_script(script);
    if !structural.is_empty() {
        return Err(structural.join("; "));
    }
    let compiled = compile(script, STAGE_W, STAGE_H).map_err(|e| e.to_string())?;
    let report = check_compiled(&compiled, Tier::Modern);
    Ok(CompiledScript {
        script: script.clone(),
        compiled,
        report,
    })
}

/// Parse, structurally validate and compile a script at the workbench stage size.
pub fn compile_source(source: &str) -> Result<CompiledScript, String> {
    let script = Parser::parse(source).map_err(|e| e.to_string())?;
    compile_script(&script)
}
