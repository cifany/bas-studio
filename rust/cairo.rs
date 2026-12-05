//! Cairo/Pango backend. This is deliberately a hand-written, dependency-free
//! binding to the system text stack. It avoids a Rust font/raster dependency
//! and uses the same FreeType/HarfBuzz stack as the browser.

use std::ffi::{c_char, c_int, c_void, CString};
use std::path::Path;

use crate::ast::DefKind;
use crate::error::{Error, Result};
use crate::path::{parse_path, PathCmd};
use crate::render::{FrameStats, RenderOptions};
use crate::timeline::{Compiled, ObjectState};

type CairoSurface = c_void;
type Cairo = c_void;
type PangoLayout = c_void;
type PangoFontDescription = c_void;

#[repr(C)]
#[derive(Clone, Copy)]
struct CairoMatrix {
    xx: f64,
    yx: f64,
    xy: f64,
    yy: f64,
    x0: f64,
    y0: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PangoRectangle {
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
}

#[link(name = "cairo")]
extern "C" {
    fn cairo_image_surface_create(format: c_int, width: c_int, height: c_int) -> *mut CairoSurface;
    fn cairo_surface_destroy(surface: *mut CairoSurface);
    fn cairo_surface_write_to_png(surface: *mut CairoSurface, filename: *const c_char) -> c_int;
    fn cairo_surface_status(surface: *mut CairoSurface) -> c_int;
    fn cairo_surface_flush(surface: *mut CairoSurface);
    fn cairo_image_surface_get_data(surface: *mut CairoSurface) -> *mut u8;
    fn cairo_image_surface_get_stride(surface: *mut CairoSurface) -> c_int;
    fn cairo_create(target: *mut CairoSurface) -> *mut Cairo;
    fn cairo_destroy(cr: *mut Cairo);
    fn cairo_status(cr: *mut Cairo) -> c_int;
    fn cairo_set_source_rgba(cr: *mut Cairo, r: f64, g: f64, b: f64, a: f64);
    fn cairo_paint(cr: *mut Cairo);
    fn cairo_set_operator(cr: *mut Cairo, op: c_int);
    fn cairo_save(cr: *mut Cairo);
    fn cairo_restore(cr: *mut Cairo);
    fn cairo_transform(cr: *mut Cairo, matrix: *const CairoMatrix);
    fn cairo_translate(cr: *mut Cairo, tx: f64, ty: f64);
    fn cairo_scale(cr: *mut Cairo, sx: f64, sy: f64);
    fn cairo_move_to(cr: *mut Cairo, x: f64, y: f64);
    fn cairo_line_to(cr: *mut Cairo, x: f64, y: f64);
    fn cairo_curve_to(cr: *mut Cairo, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64);
    fn cairo_close_path(cr: *mut Cairo);
    fn cairo_new_path(cr: *mut Cairo);
    fn cairo_new_sub_path(cr: *mut Cairo);
    fn cairo_fill(cr: *mut Cairo);
    fn cairo_fill_preserve(cr: *mut Cairo);
    fn cairo_stroke(cr: *mut Cairo);
    fn cairo_stroke_preserve(cr: *mut Cairo);
    fn cairo_set_line_width(cr: *mut Cairo, width: f64);
    fn cairo_arc(cr: *mut Cairo, xc: f64, yc: f64, radius: f64, angle1: f64, angle2: f64);
}

#[link(name = "pangocairo-1.0")]
extern "C" {
    fn pango_cairo_create_layout(cr: *mut Cairo) -> *mut PangoLayout;
    fn pango_cairo_update_layout(cr: *mut Cairo, layout: *mut PangoLayout);
    fn pango_cairo_show_layout(cr: *mut Cairo, layout: *mut PangoLayout);
    fn pango_cairo_layout_path(cr: *mut Cairo, layout: *mut PangoLayout);
}

#[link(name = "pango-1.0")]
extern "C" {
    fn pango_layout_set_text(layout: *mut PangoLayout, text: *const c_char, length: c_int);
    fn pango_layout_set_font_description(
        layout: *mut PangoLayout,
        desc: *const PangoFontDescription,
    );
    fn pango_layout_get_pixel_extents(
        layout: *mut PangoLayout,
        ink_rect: *mut PangoRectangle,
        logical_rect: *mut PangoRectangle,
    );
    fn pango_font_description_new() -> *mut PangoFontDescription;
    fn pango_font_description_free(desc: *mut PangoFontDescription);
    fn pango_font_description_set_family(desc: *mut PangoFontDescription, family: *const c_char);
    fn pango_font_description_set_absolute_size(desc: *mut PangoFontDescription, size: f64);
    fn pango_font_description_set_weight(desc: *mut PangoFontDescription, weight: c_int);
}

#[link(name = "gobject-2.0")]
extern "C" {
    fn g_object_unref(obj: *mut c_void);
}

const CAIRO_FORMAT_ARGB32: c_int = 0;
const CAIRO_OPERATOR_OVER: c_int = 0;
const CAIRO_OPERATOR_SOURCE: c_int = 1;

pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

fn resolve(v: f64, is_percent: bool, basis: f64) -> f64 {
    if is_percent {
        basis * v / 100.0
    } else {
        v
    }
}

#[derive(Clone, Copy)]
struct Mat {
    xx: f64,
    yx: f64,
    xy: f64,
    yy: f64,
    x0: f64,
    y0: f64,
}

impl Mat {
    fn translate(x: f64, y: f64) -> Self {
        Self {
            xx: 1.0,
            yx: 0.0,
            xy: 0.0,
            yy: 1.0,
            x0: x,
            y0: y,
        }
    }

    fn scale(s: f64) -> Self {
        Self {
            xx: s,
            yx: 0.0,
            xy: 0.0,
            yy: s,
            x0: 0.0,
            y0: 0.0,
        }
    }

    fn scale_xy(sx: f64, sy: f64) -> Self {
        Self {
            xx: sx,
            yx: 0.0,
            xy: 0.0,
            yy: sy,
            x0: 0.0,
            y0: 0.0,
        }
    }

    fn rotate(deg: f64) -> Self {
        let r = deg.to_radians();
        let c = r.cos();
        let s = r.sin();
        Self {
            xx: c,
            yx: s,
            xy: -s,
            yy: c,
            x0: 0.0,
            y0: 0.0,
        }
    }

    /// `self * rhs`: apply rhs first, then self.
    fn mul(self, rhs: Self) -> Self {
        Self {
            xx: self.xx * rhs.xx + self.xy * rhs.yx,
            yx: self.yx * rhs.xx + self.yy * rhs.yx,
            xy: self.xx * rhs.xy + self.xy * rhs.yy,
            yy: self.yx * rhs.xy + self.yy * rhs.yy,
            x0: self.xx * rhs.x0 + self.xy * rhs.y0 + self.x0,
            y0: self.yx * rhs.x0 + self.yy * rhs.y0 + self.y0,
        }
    }

    fn to_cairo(self) -> CairoMatrix {
        CairoMatrix {
            xx: self.xx,
            yx: self.yx,
            xy: self.xy,
            yy: self.yy,
            x0: self.x0,
            y0: self.y0,
        }
    }
}

struct TextCache {
    layout: *mut PangoLayout,
    desc: *mut PangoFontDescription,
    content: String,
    family: String,
    bold: bool,
    font_size: f64,
    width: f64,
    height: f64,
    ink_y: f64,
}

impl Drop for TextCache {
    fn drop(&mut self) {
        unsafe {
            if !self.desc.is_null() {
                pango_font_description_free(self.desc);
            }
            if !self.layout.is_null() {
                g_object_unref(self.layout as *mut c_void);
            }
        }
    }
}

pub struct CairoRenderer {
    width: u32,
    height: u32,
    surface: *mut CairoSurface,
    cr: *mut Cairo,
    texts: Vec<Option<TextCache>>,
}

impl CairoRenderer {
    pub fn new(width: u32, height: u32) -> Result<Self> {
        if width == 0 || height == 0 {
            return Err(Error::at("render size must be non-zero", 0, 0));
        }
        unsafe {
            let surface =
                cairo_image_surface_create(CAIRO_FORMAT_ARGB32, width as c_int, height as c_int);
            if surface.is_null() || cairo_surface_status(surface) != 0 {
                return Err(Error::at("cannot create Cairo image surface", 0, 0));
            }
            let cr = cairo_create(surface);
            if cr.is_null() || cairo_status(cr) != 0 {
                cairo_surface_destroy(surface);
                return Err(Error::at("cannot create Cairo context", 0, 0));
            }
            Ok(Self {
                width,
                height,
                surface,
                cr,
                texts: Vec::new(),
            })
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn clear(&mut self, background: Option<[f64; 4]>) {
        unsafe {
            cairo_save(self.cr);
            cairo_set_operator(self.cr, CAIRO_OPERATOR_SOURCE);
            if let Some([r, g, b, a]) = background {
                cairo_set_source_rgba(self.cr, r, g, b, a);
            } else {
                cairo_set_source_rgba(self.cr, 0.0, 0.0, 0.0, 0.0);
            }
            cairo_paint(self.cr);
            cairo_set_operator(self.cr, CAIRO_OPERATOR_OVER);
            cairo_restore(self.cr);
        }
    }

    pub fn draw(
        &mut self,
        compiled: &Compiled,
        t_ms: f64,
        opts: &RenderOptions,
    ) -> Result<FrameStats> {
        let bg = opts.background.map(|c| {
            [
                c.r as f64 / 255.0,
                c.g as f64 / 255.0,
                c.b as f64 / 255.0,
                c.a as f64 / 255.0,
            ]
        });
        self.clear(bg);
        let mut states = compiled.sample(t_ms);
        // Ensure the cache has a slot per object.
        if self.texts.len() < compiled.objects.len() {
            self.texts.resize_with(compiled.objects.len(), || None);
        }

        let mut stats = FrameStats {
            objects: states.iter().flatten().count(),
            roots: compiled.roots.len(),
            ..Default::default()
        };
        let mut roots = compiled.roots.clone();
        roots.sort_by(|&a, &b| {
            states[a]
                .map(|s| s.z_index)
                .unwrap_or(0.0)
                .total_cmp(&states[b].map(|s| s.z_index).unwrap_or(0.0))
                .then(a.cmp(&b))
        });

        for root in roots {
            let Some(state) = states.get(root).and_then(|s| *s) else {
                continue;
            };
            let (w, h) = self.measure_content(&state)?;
            let t = state.transform;
            let x = resolve(t.x, t.x_pct, compiled.stage_w);
            let y = resolve(t.y, t.y_pct, compiled.stage_h);
            let world = Mat::scale_xy(
                opts.width as f64 / compiled.stage_w.max(1e-9),
                opts.height as f64 / compiled.stage_h.max(1e-9),
            )
            .mul(Mat::translate(x, y))
            .mul(Mat::rotate(t.rotate_z))
            .mul(Mat::scale(t.scale))
            .mul(Mat::translate(
                -state.base.anchor_x * w,
                -state.base.anchor_y * h,
            ));
            self.draw_object(root, world, 1.0, &mut states, compiled, opts, &mut stats)?;
        }

        unsafe {
            cairo_surface_flush(self.surface);
            if cairo_status(self.cr) != 0 || cairo_surface_status(self.surface) != 0 {
                return Err(Error::at("Cairo reported an error while drawing", 0, 0));
            }
        }
        Ok(stats)
    }

    /// `world` is the final item transform, including the object's own anchor
    /// translation. Children are composed relative to that inner content box.
    fn draw_object(
        &mut self,
        idx: usize,
        world: Mat,
        parent_alpha: f64,
        states: &mut Vec<Option<ObjectState<'_>>>,
        compiled: &Compiled,
        opts: &RenderOptions,
        stats: &mut FrameStats,
    ) -> Result<()> {
        let Some(state) = states.get(idx).and_then(|s| *s) else {
            return Ok(());
        };
        let (w, h) = self.measure_content(&state)?;
        let (bw, bh) = self.measure_box(&state)?;
        let alpha = (state.alpha * parent_alpha).clamp(0.0, 1.0);

        if alpha > 0.001 {
            match state.base.kind {
                DefKind::Text => {
                    self.draw_text(idx, &state, world, alpha, opts, stats)?;
                }
                DefKind::Button => {
                    self.draw_button(idx, &state, world, alpha, w, h, opts, stats)?;
                }
                DefKind::Path => {
                    self.draw_path(&state, world, alpha, w, h, opts, stats)?;
                }
            }
        }

        // Children are inside the parent's inner content box. x/y percentages
        // therefore use the parent's measured content width/height, not the
        // stage size. This is the key behaviour behind parent cascades.
        let mut children = compiled.objects[idx].children.clone();
        children.sort_by(|&a, &b| {
            states[a]
                .map(|s| s.z_index)
                .unwrap_or(0.0)
                .total_cmp(&states[b].map(|s| s.z_index).unwrap_or(0.0))
                .then(a.cmp(&b))
        });
        for child in children {
            let Some(cs) = states.get(child).and_then(|s| *s) else {
                continue;
            };
            let (cw, ch) = self.measure_content(&cs)?;
            let ct = cs.transform;
            let child_local =
                Mat::translate(resolve(ct.x, ct.x_pct, bw), resolve(ct.y, ct.y_pct, bh))
                    .mul(Mat::rotate(ct.rotate_z))
                    .mul(Mat::scale(ct.scale))
                    .mul(Mat::translate(
                        -cs.base.anchor_x * cw,
                        -cs.base.anchor_y * ch,
                    ));
            self.draw_object(
                child,
                world.mul(child_local),
                alpha,
                states,
                compiled,
                opts,
                stats,
            )?;
        }
        Ok(())
    }

    fn measure_content(&mut self, state: &ObjectState<'_>) -> Result<(f64, f64)> {
        match state.base.kind {
            DefKind::Text | DefKind::Button => {
                let text = state.content;
                let m = self.text_metrics(
                    state.index,
                    text,
                    &state.base.font_family,
                    state.base.bold,
                    state.font_size,
                )?;
                if state.base.kind == DefKind::Button {
                    Ok((m.0 + 40.0, state.font_size + 20.0))
                } else {
                    Ok((m.0, state.font_size))
                }
            }
            DefKind::Path => {
                let vb = state.base.view_box;
                let w = if state.base.width > 0.0 {
                    state.base.width
                } else {
                    vb[2] * state.transform.scale
                };
                let h = if state.base.height > 0.0 {
                    state.base.height
                } else {
                    vb[3] * state.transform.scale
                };
                Ok((w, h))
            }
        }
    }

    /// Content box used as the percentage basis for child coordinates. The
    /// reference engine's `defSize()` uses `fontSize` as a text parent's box
    /// width; this is why cascades use x=46% independent of resolution.
    fn measure_box(&mut self, state: &ObjectState<'_>) -> Result<(f64, f64)> {
        match state.base.kind {
            DefKind::Text => Ok((
                if state.base.width > 0.0 {
                    state.base.width
                } else {
                    state.font_size
                },
                if state.base.height > 0.0 {
                    state.base.height
                } else {
                    state.font_size
                },
            )),
            DefKind::Button | DefKind::Path => self.measure_content(state),
        }
    }

    fn text_metrics(
        &mut self,
        idx: usize,
        content: &str,
        family: &str,
        bold: bool,
        font_size: f64,
    ) -> Result<(f64, f64)> {
        if self.texts.len() <= idx {
            self.texts.resize_with(idx + 1, || None);
        }
        let need_new_layout = self.texts[idx].is_none();
        if need_new_layout {
            let layout = unsafe { pango_cairo_create_layout(self.cr) };
            if layout.is_null() {
                return Err(Error::at("Pango could not create a layout", 0, 0));
            }
            let desc = unsafe { pango_font_description_new() };
            if desc.is_null() {
                unsafe { g_object_unref(layout as *mut c_void) };
                return Err(Error::at("Pango could not create a font description", 0, 0));
            }
            self.texts[idx] = Some(TextCache {
                layout,
                desc,
                content: String::new(),
                family: String::new(),
                bold: !bold,
                font_size: 0.0,
                width: 0.0,
                height: 0.0,
                ink_y: 0.0,
            });
        }
        let cache = self.texts[idx].as_mut().unwrap();
        let changed = cache.content != content
            || cache.family != family
            || cache.bold != bold
            || (cache.font_size - font_size).abs() > 1e-9;
        if changed {
            let fam =
                CString::new(family).map_err(|_| Error::at("font family contains NUL", 0, 0))?;
            let txt = CString::new(content).map_err(|_| Error::at("text contains NUL", 0, 0))?;
            unsafe {
                pango_font_description_set_family(cache.desc, fam.as_ptr());
                pango_font_description_set_absolute_size(cache.desc, font_size.max(0.01) * 1024.0);
                pango_font_description_set_weight(cache.desc, if bold { 700 } else { 400 });
                pango_layout_set_font_description(cache.layout, cache.desc);
                pango_layout_set_text(cache.layout, txt.as_ptr(), -1);
                pango_cairo_update_layout(self.cr, cache.layout);
                let mut ink = PangoRectangle::default();
                let mut logical = PangoRectangle::default();
                pango_layout_get_pixel_extents(cache.layout, &mut ink, &mut logical);
                cache.width = logical.width.max(0) as f64;
                cache.height = logical.height.max(0) as f64;
                cache.ink_y = ink.y as f64;
            }
            cache.content.clear();
            cache.content.push_str(content);
            cache.family.clear();
            cache.family.push_str(family);
            cache.bold = bold;
            cache.font_size = font_size;
        }
        Ok((cache.width, cache.height))
    }

    fn text_cache_ink_y(&self, idx: usize) -> f64 {
        self.texts
            .get(idx)
            .and_then(|x| x.as_ref())
            .map(|c| c.ink_y)
            .unwrap_or(0.0)
    }

    fn apply_matrix(&mut self, m: Mat) {
        unsafe {
            let cm = m.to_cairo();
            cairo_transform(self.cr, &cm);
        }
    }

    fn draw_text(
        &mut self,
        idx: usize,
        state: &ObjectState<'_>,
        world: Mat,
        alpha: f64,
        opts: &RenderOptions,
        stats: &mut FrameStats,
    ) -> Result<()> {
        let content = if state.base.kind == DefKind::Button {
            state.base.text.as_str()
        } else {
            state.content
        };
        let (_, _) = self.text_metrics(
            idx,
            content,
            &state.base.font_family,
            state.base.bold,
            state.font_size,
        )?;
        let ink_y = self.text_cache_ink_y(idx);
        unsafe {
            cairo_save(self.cr);
            self.apply_matrix(world);
            cairo_move_to(self.cr, 0.0, -ink_y);
            if opts.text_shadow && state.base.text_shadow {
                let a = 0.65 * alpha;
                for (dx, dy) in [(1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (-1.0, 0.0)] {
                    cairo_save(self.cr);
                    cairo_translate(self.cr, dx, dy);
                    cairo_set_source_rgba(self.cr, 0.0, 0.0, 0.0, a);
                    let layout = self.texts[idx].as_ref().unwrap().layout;
                    pango_cairo_show_layout(self.cr, layout);
                    cairo_restore(self.cr);
                }
                cairo_move_to(self.cr, 0.0, -ink_y);
            }
            let col = state.color;
            if state.base.stroke_width > 0.0 {
                let layout = self.texts[idx].as_ref().unwrap().layout;
                pango_cairo_layout_path(self.cr, layout);
                cairo_set_line_width(self.cr, state.base.stroke_width);
                let sc = state.base.stroke_color;
                cairo_set_source_rgba(self.cr, sc.r, sc.g, sc.b, alpha);
                cairo_stroke_preserve(self.cr);
                cairo_set_source_rgba(self.cr, col.r, col.g, col.b, alpha);
                cairo_fill(self.cr);
            } else {
                cairo_set_source_rgba(self.cr, col.r, col.g, col.b, alpha);
                let layout = self.texts[idx].as_ref().unwrap().layout;
                pango_cairo_show_layout(self.cr, layout);
            }
            cairo_restore(self.cr);
        }
        stats.text_runs += 1;
        Ok(())
    }

    fn draw_button(
        &mut self,
        idx: usize,
        state: &ObjectState<'_>,
        world: Mat,
        alpha: f64,
        w: f64,
        h: f64,
        _opts: &RenderOptions,
        stats: &mut FrameStats,
    ) -> Result<()> {
        let content = state.content;
        self.text_metrics(
            idx,
            content,
            &state.base.font_family,
            state.base.bold,
            state.font_size,
        )?;
        let ink_y = self.text_cache_ink_y(idx);
        unsafe {
            cairo_save(self.cr);
            self.apply_matrix(world);
            // Rounded-ish button background.
            let r = 3.0f64.min(w * 0.5).min(h * 0.5);
            rounded_rect(self.cr, 0.0, 0.0, w, h, r);
            let fc = state.base.fill_color;
            cairo_set_source_rgba(self.cr, fc.r, fc.g, fc.b, state.base.fill_alpha * alpha);
            cairo_fill(self.cr);
            if state.base.border_width > 0.0 {
                rounded_rect(self.cr, 0.0, 0.0, w, h, r);
                cairo_set_line_width(self.cr, state.base.border_width);
                let bc = state.base.border_color;
                cairo_set_source_rgba(self.cr, bc.r, bc.g, bc.b, state.base.border_alpha * alpha);
                cairo_stroke(self.cr);
            }
            cairo_move_to(self.cr, 20.0, 10.0 - ink_y);
            let tc = state.base.text_color;
            cairo_set_source_rgba(self.cr, tc.r, tc.g, tc.b, state.base.text_alpha * alpha);
            let layout = self.texts[idx].as_ref().unwrap().layout;
            pango_cairo_show_layout(self.cr, layout);
            cairo_restore(self.cr);
        }
        stats.text_runs += 1;
        Ok(())
    }

    fn draw_path(
        &mut self,
        state: &ObjectState<'_>,
        world: Mat,
        alpha: f64,
        w: f64,
        h: f64,
        _opts: &RenderOptions,
        stats: &mut FrameStats,
    ) -> Result<()> {
        let cmds = match parse_path(&state.base.d) {
            Ok(v) => v,
            Err(_) => return Ok(()),
        };
        let vb = state.base.view_box;
        unsafe {
            cairo_save(self.cr);
            self.apply_matrix(world);
            cairo_scale(self.cr, w / vb[2].max(1e-9), h / vb[3].max(1e-9));
            cairo_translate(self.cr, -vb[0], -vb[1]);
            cairo_new_path(self.cr);
            for c in &cmds {
                match *c {
                    PathCmd::MoveTo(x, y) => cairo_move_to(self.cr, x, y),
                    PathCmd::LineTo(x, y) => cairo_line_to(self.cr, x, y),
                    PathCmd::CurveTo(x1, y1, x2, y2, x, y) => {
                        cairo_curve_to(self.cr, x1, y1, x2, y2, x, y)
                    }
                    PathCmd::Close => cairo_close_path(self.cr),
                }
            }
            let fc = state.base.fill_color;
            cairo_set_source_rgba(self.cr, fc.r, fc.g, fc.b, state.base.fill_alpha * alpha);
            cairo_fill_preserve(self.cr);
            if state.base.border_width > 0.0 {
                cairo_set_line_width(self.cr, state.base.border_width);
                let bc = state.base.border_color;
                cairo_set_source_rgba(self.cr, bc.r, bc.g, bc.b, state.base.border_alpha * alpha);
                cairo_stroke(self.cr);
            } else {
                cairo_new_path(self.cr);
            }
            cairo_restore(self.cr);
        }
        stats.paths += 1;
        Ok(())
    }

    pub fn save_png(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let c = CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| Error::at("PNG path contains NUL", 0, 0))?;
        unsafe {
            let status = cairo_surface_write_to_png(self.surface, c.as_ptr());
            if status != 0 {
                return Err(Error::at(
                    format!("cannot write PNG {}", path.display()),
                    0,
                    0,
                ));
            }
        }
        Ok(())
    }

    pub fn rgba(&mut self) -> Result<RgbaImage> {
        unsafe {
            cairo_surface_flush(self.surface);
            let stride = cairo_image_surface_get_stride(self.surface) as usize;
            let data = cairo_image_surface_get_data(self.surface);
            if data.is_null() {
                return Err(Error::at("Cairo surface has no pixel data", 0, 0));
            }
            let w = self.width as usize;
            let h = self.height as usize;
            let mut out = vec![0u8; w * h * 4];
            for y in 0..h {
                let row = data.add(y * stride);
                for x in 0..w {
                    let p = row.add(x * 4);
                    let b = *p as u32;
                    let g = *p.add(1) as u32;
                    let r = *p.add(2) as u32;
                    let a = *p.add(3) as u32;
                    let o = (y * w + x) * 4;
                    if a == 0 {
                        out[o] = 0;
                        out[o + 1] = 0;
                        out[o + 2] = 0;
                        out[o + 3] = 0;
                    } else if a == 255 {
                        out[o] = r as u8;
                        out[o + 1] = g as u8;
                        out[o + 2] = b as u8;
                        out[o + 3] = 255;
                    } else {
                        out[o] = ((r * 255 + a / 2) / a).min(255) as u8;
                        out[o + 1] = ((g * 255 + a / 2) / a).min(255) as u8;
                        out[o + 2] = ((b * 255 + a / 2) / a).min(255) as u8;
                        out[o + 3] = a as u8;
                    }
                }
            }
            Ok(RgbaImage {
                width: self.width,
                height: self.height,
                data: out,
            })
        }
    }
}

unsafe fn rounded_rect(cr: *mut Cairo, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.max(0.0);
    cairo_new_sub_path(cr);
    cairo_arc(cr, x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cairo_arc(
        cr,
        x + w - r,
        y + h - r,
        r,
        0.0,
        std::f64::consts::FRAC_PI_2,
    );
    cairo_arc(
        cr,
        x + r,
        y + h - r,
        r,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
    );
    cairo_arc(
        cr,
        x + r,
        y + r,
        r,
        std::f64::consts::PI,
        3.0 * std::f64::consts::FRAC_PI_2,
    );
    cairo_close_path(cr);
}

impl Drop for CairoRenderer {
    fn drop(&mut self) {
        unsafe {
            self.texts.clear();
            if !self.cr.is_null() {
                cairo_destroy(self.cr);
            }
            if !self.surface.is_null() {
                cairo_surface_destroy(self.surface);
            }
        }
    }
}

pub fn render_png(
    compiled: &Compiled,
    t_ms: f64,
    path: impl AsRef<Path>,
    opts: &RenderOptions,
) -> Result<FrameStats> {
    let mut r = CairoRenderer::new(opts.width, opts.height)?;
    let stats = r.draw(compiled, t_ms, opts)?;
    r.save_png(path)?;
    Ok(stats)
}

pub fn render_rgba(
    compiled: &Compiled,
    t_ms: f64,
    opts: &RenderOptions,
) -> Result<(FrameStats, RgbaImage)> {
    let mut r = CairoRenderer::new(opts.width, opts.height)?;
    let stats = r.draw(compiled, t_ms, opts)?;
    let img = r.rgba()?;
    Ok((stats, img))
}
