//! Themed motion recipes.
//!
//! Twenty reusable choreographies are combined with twenty palettes and motion
//! personalities. Each module exposes forty named actions: the twenty base
//! recipes plus a stronger "·强" variant that increases density, intensity and
//! afterglow without changing the module protocol.

use bas_engine::error::{Error, Result};
use bas_engine::value::Value;

use super::themes::{Style, Theme};
use super::{coord, Ctx, Key};

fn palette(theme: &Theme, index: usize) -> u32 {
    theme.colors[index % theme.colors.len()]
}

fn glyph(theme: &Theme, index: usize) -> &'static str {
    theme.glyphs[index % theme.glyphs.len()]
}

fn themed_count(ctx: &Ctx, theme: &Theme) -> usize {
    ((ctx.p().count as f64 * theme.density).round() as usize).clamp(1, 24)
}

fn samples(theme: &Theme, base: usize) -> usize {
    match theme.style {
        Style::Smooth | Style::Overshoot => base.clamp(6, 28),
        Style::Stepped => 7,
        Style::Float => (base + 4).clamp(8, 30),
    }
}

fn mark_end(ctx: &mut Ctx, total: f64) {
    ctx.focus_time = ctx.focus_time.max(total);
}

fn final_xy(ctx: &Ctx, id: &str) -> Result<(f64, f64)> {
    let def = ctx
        .script
        .def(id)
        .ok_or_else(|| Error::at(format!("object `{id}` not found"), 0, 0))?;
    Ok((
        coord(&def.attrs, "x", ctx.base_x, ctx.stage_w, true)?,
        coord(&def.attrs, "y", ctx.base_y, ctx.stage_h, false)?,
    ))
}

fn set_alpha(ctx: &mut Ctx, id: &str, alpha: f64) -> Result<()> {
    ctx.set_def(id, "alpha", Value::Number(alpha.clamp(0.0, 1.0)))
}

fn set_color(ctx: &mut Ctx, id: &str, color: u32) -> Result<()> {
    ctx.set_def(id, "color", Value::Hex(color & 0x00FF_FFFF))
}

fn set_pose(ctx: &mut Ctx, id: &str, x: f64, y: f64, rz: f64) -> Result<()> {
    ctx.set_def(id, "x", Value::Percent(x))?;
    ctx.set_def(id, "y", Value::Percent(y))?;
    ctx.set_def(id, "rotateZ", Value::Number(rz))
}

fn add_glyph(
    ctx: &mut Ctx,
    theme: &Theme,
    glyph_index: usize,
    x: f64,
    y: f64,
    size: f64,
    color: u32,
    alpha: f64,
) -> String {
    let font = ctx.base_font.clone();
    ctx.add_text(glyph(theme, glyph_index), x, y, size, color, alpha, &font)
}

fn fallback(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    ctx.prepare_themed(bx, by, bz, 0.0, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(0.65).alpha(0.0).color(palette(theme, 0)),
            Key::at(dur * 0.55).xy(bx, by).rz(bz + theme.angle * 0.2).scale(1.12).alpha(ba).color(palette(theme, 1)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    mark_end(ctx, dur);
    Ok(())
}

fn pose(ctx: &Ctx) -> (f64, f64, f64, f64, f64) {
    (
        ctx.base_x,
        ctx.base_y,
        ctx.base_rz,
        ctx.base_alpha,
        ctx.base_size,
    )
}

fn pulse(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let intensity = ctx.p().intensity;
    ctx.prepare_themed(bx, by, bz, 0.0, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(0.72).alpha(0.0).color(palette(theme, 0)),
            Key::at(dur * 0.44).xy(bx, by).rz(bz + theme.angle * 0.2).scale(1.12).alpha(ba).color(palette(theme, 1)),
            Key::at(dur * 0.72).xy(bx, by).rz(bz).scale(0.96).alpha(ba).color(palette(theme, 2)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    let count = themed_count(ctx, theme);
    for n in 0..count {
        let angle = std::f64::consts::TAU * n as f64 / count as f64 + theme.angle.to_radians();
        let r0 = 7.0 + 4.0 * (n as f64 / count as f64);
        let r1 = (23.0 + 19.0 * intensity) * theme.swirl;
        let sid = add_glyph(ctx, theme, n, bx, by, size * 0.72, palette(theme, n + 1), 0.0);
        ctx.animate(
            &sid,
            &[
                Key::at(0.0).xy(bx, by).scale(0.4).alpha(0.0),
                Key::at(dur * 0.24).xy(bx + angle.cos() * r0, by + angle.sin() * r0 * ctx.aspect()).scale(1.0).alpha(0.92),
                Key::at(dur * 0.82).xy(bx + angle.cos() * r1, by + angle.sin() * r1 * ctx.aspect()).scale(1.35).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, dur);
    Ok(())
}

fn spiral(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let stagger = ctx.p().stagger_ms;
    let intensity = ctx.p().intensity;
    let ids = ctx.split_text(bx, by, size, ba)?;
    if ids.is_empty() {
        return fallback(ctx, theme);
    }
    let mut total = dur;
    for (n, id) in ids.iter().enumerate() {
        let (fx, fy) = final_xy(ctx, id)?;
        let delay = n as f64 * stagger;
        let spin = if n % 2 == 0 { 1.0 } else { -1.0 };
        set_alpha(ctx, id, 0.0)?;
        set_pose(ctx, id, bx, by, bz - 120.0 * spin * theme.swirl)?;
        let sid = id.clone();
        let dir = spin * theme.swirl;
        let mid_r = (12.0 + 11.0 * intensity) * (0.6 + n as f64 * 0.06);
        let mid_angle = dir * 1.4 + n as f64 * 0.55 + theme.angle.to_radians();
        let key1 = Key::at(0.0)
            .xy(bx, by)
            .rz(bz - 120.0 * dir)
            .scale(0.25)
            .alpha(0.0)
            .color(palette(theme, n));
        let key2 = Key::at(delay + dur * 0.46)
            .xy(bx + mid_angle.cos() * mid_r, by + mid_angle.sin() * mid_r * ctx.aspect())
            .rz(bz + 80.0 * dir)
            .scale(0.8)
            .alpha(ba * 0.8)
            .color(palette(theme, n + 1));
        let key3 = Key::at(delay + dur)
            .xy(fx, fy)
            .rz(bz)
            .scale(1.0)
            .alpha(ba)
            .color(ctx.base_color);
        ctx.animate(&sid, &[key1, key2, key3])?;
        set_pose(ctx, id, fx, fy, bz)?;
        total = total.max(delay + dur);
    }
    let count = (themed_count(ctx, theme) / 2).max(2);
    for n in 0..count {
        let angle = std::f64::consts::TAU * n as f64 / count as f64 + theme.angle.to_radians();
        let r = 20.0 + 12.0 * intensity;
        let sid = add_glyph(ctx, theme, n + 2, bx, by, size * 0.5, palette(theme, n + 2), 0.0);
        ctx.animate(
            &sid,
            &[
                Key::at(0.0).xy(bx, by).scale(0.2).alpha(0.0),
                Key::at(dur * 0.4).xy(bx + angle.cos() * r, by + angle.sin() * r * ctx.aspect()).scale(1.0).alpha(0.7),
                Key::at(dur).xy(bx + angle.cos() * r * 1.7, by + angle.sin() * r * 1.7 * ctx.aspect()).scale(1.5).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, total);
    Ok(())
}

fn burst(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let intensity = ctx.p().intensity;
    ctx.prepare_themed(bx, by, bz, 0.0, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(0.18).alpha(0.0),
            Key::at(dur * 0.34).xy(bx, by).rz(bz).scale(1.14).alpha(ba).color(palette(theme, 0)),
            Key::at(dur * 0.58).xy(bx, by).rz(bz).scale(0.96).alpha(ba).color(palette(theme, 1)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    let count = themed_count(ctx, theme);
    for n in 0..count {
        let angle = std::f64::consts::TAU * n as f64 / count as f64 + theme.angle.to_radians();
        let radius = (28.0 + 18.0 * intensity) * (0.55 + ctx.rand() * 0.7) * theme.swirl;
        let cid = ctx.clone_visual(&id, 0.0, 0.0)?;
        set_alpha(ctx, &cid, ba)?;
        set_color(ctx, &cid, palette(theme, n))?;
        ctx.set_def(&cid, "scale", Value::Number(0.35))?;
        ctx.animate(
            &cid,
            &[
                Key::at(0.0).xy(bx, by).rz(bz).scale(0.25).alpha(ba),
                Key::at(dur * 0.7)
                    .xy(bx + angle.cos() * radius, by + angle.sin() * radius * ctx.aspect())
                    .rz(bz + 140.0 * theme.swirl)
                    .scale(1.25)
                    .alpha(0.25),
                Key::at(dur * 1.05)
                    .xy(bx + angle.cos() * radius * 1.45, by + angle.sin() * radius * 1.45 * ctx.aspect())
                    .rz(bz + 260.0 * theme.swirl)
                    .scale(0.6)
                    .alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, dur * 1.05);
    Ok(())
}

fn rain(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let stagger = ctx.p().stagger_ms;
    let ids = ctx.split_text(bx, by, size, ba)?;
    if ids.is_empty() {
        return fallback(ctx, theme);
    }
    let mut total = dur;
    for (n, id) in ids.iter().enumerate() {
        let (fx, fy) = final_xy(ctx, id)?;
        let delay = n as f64 * stagger * 0.7;
        let start_y = -12.0 - n as f64 * 3.0;
        set_alpha(ctx, id, 0.0)?;
        set_pose(ctx, id, fx, start_y, bz + (n as f64 - 2.0) * 4.0)?;
        let sid = id.clone();
        ctx.animate(
            &sid,
            &[
                Key::at(0.0).xy(fx, start_y).rz(bz - 18.0).scale(0.7).alpha(0.0).color(palette(theme, n)),
                Key::at(delay + dur * 0.72).xy(fx, fy).rz(bz + (n as f64 - 2.0) * 2.0).scale(1.0).alpha(ba).color(ctx.base_color),
                Key::at(delay + dur).xy(fx, fy).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
            ],
        )?;
        set_pose(ctx, id, fx, fy, bz)?;
        total = total.max(delay + dur);
    }
    let drops = themed_count(ctx, theme).min(10);
    for n in 0..drops {
        let x = bx - 28.0 + (n as f64 / drops.max(1) as f64) * 56.0;
        let sid = add_glyph(ctx, theme, n + 1, x, -10.0, size * 0.5, palette(theme, n + 1), 0.0);
        ctx.animate(
            &sid,
            &[
                Key::at(0.0).xy(x, -10.0).scale(0.5).alpha(0.0),
                Key::at(dur * 0.3).alpha(0.75),
                Key::at(dur * 1.05).xy(x, 110.0).scale(0.9).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, total);
    Ok(())
}

fn orbit(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let count = themed_count(ctx, theme);
    ctx.prepare_themed(bx, by, bz, ba, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(0.92).alpha(ba).color(ctx.base_color),
            Key::at(dur * 0.5).xy(bx, by).rz(bz + theme.angle * 0.4).scale(1.06).alpha(ba).color(palette(theme, 0)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    for n in 0..count {
        let phase = std::f64::consts::TAU * n as f64 / count as f64 + theme.angle.to_radians();
        let radius = (18.0 + 10.0 * ctx.p().intensity) * theme.swirl;
        let start_x = bx + phase.cos() * radius;
        let start_y = by + phase.sin() * radius * ctx.aspect();
        let cid = ctx.clone_visual(&id, start_x - bx, start_y - by)?;
        set_alpha(ctx, &cid, 0.9)?;
        set_color(ctx, &cid, palette(theme, n))?;
        ctx.set_def(&cid, "scale", Value::Number(0.55))?;
        let steps = samples(theme, 18);
        let mut keys = Vec::with_capacity(steps + 1);
        for step in 0..=steps {
            let t = step as f64 / steps as f64;
            let angle = phase + std::f64::consts::TAU * t * if n % 2 == 0 { 1.0 } else { -1.0 };
            let r = radius * (1.0 - 0.28 * t);
            keys.push(
                Key::at(dur * t)
                    .xy(bx + angle.cos() * r, by + angle.sin() * r * ctx.aspect())
                    .rz(bz + 360.0 * t * theme.swirl)
                    .scale(0.55 + 0.45 * (1.0 - t))
                    .alpha(0.9 * (1.0 - t * 0.82)),
            );
        }
        if let Some(last) = keys.last_mut() {
            last.alpha = Some(0.0);
        }
        ctx.animate(&cid, &keys)?;
    }
    mark_end(ctx, dur);
    Ok(())
}

fn mirror(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    ctx.prepare_themed(bx, by, bz, ba, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(0.9).alpha(ba),
            Key::at(dur * 0.3).xy(bx, by).rz(bz).scale(1.06).alpha(ba).color(palette(theme, 0)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    let count = themed_count(ctx, theme).min(10);
    for n in 0..count {
        let side = if n % 2 == 0 { -1.0 } else { 1.0 };
        let distance = (8.0 + (n / 2) as f64 * 5.5) * ctx.p().intensity;
        let cid = ctx.clone_visual(&id, 0.0, 0.0)?;
        set_alpha(ctx, &cid, ba * 0.55)?;
        set_color(ctx, &cid, palette(theme, n + 1))?;
        ctx.animate(
            &cid,
            &[
                Key::at(0.0).xy(bx, by).rz(bz).ry(0.0).scale(1.0).alpha(ba * 0.55),
                Key::at(dur * 0.62)
                    .xy(bx + side * distance, by)
                    .rz(bz + side * 12.0)
                    .ry(side * 150.0)
                    .scale(0.9)
                    .alpha(ba * 0.3),
                Key::at(dur)
                    .xy(bx + side * distance * 1.35, by)
                    .rz(bz + side * 20.0)
                    .ry(side * 180.0)
                    .scale(0.65)
                    .alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, dur);
    Ok(())
}

fn wave(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let stagger = ctx.p().stagger_ms;
    let ids = ctx.split_text(bx, by, size, ba)?;
    if ids.is_empty() {
        return fallback(ctx, theme);
    }
    let mut total = dur;
    let amp = (8.0 + 5.0 * ctx.p().intensity) * theme.swirl;
    for (n, id) in ids.iter().enumerate() {
        let (fx, fy) = final_xy(ctx, id)?;
        let delay = n as f64 * stagger * 0.35;
        set_alpha(ctx, id, 0.0)?;
        let steps = samples(theme, 16);
        let mut keys = Vec::with_capacity(steps + 1);
        for step in 0..=steps {
            let t = step as f64 / steps as f64;
            let phase = std::f64::consts::TAU * (t * 1.4 + n as f64 * 0.16);
            let x = fx + phase.sin() * amp * 0.35;
            let y = fy + phase.sin() * amp;
            let alpha = if t < 0.18 { ba * (t / 0.18) } else { ba };
            keys.push(
                Key::at(delay + dur * t)
                    .xy(x, y)
                    .rz(bz + phase.cos() * 8.0 * theme.swirl)
                    .scale(1.0 + 0.06 * phase.sin())
                    .alpha(alpha)
                    .color(if t > 0.88 { ctx.base_color } else { palette(theme, n) }),
            );
        }
        ctx.animate(id, &keys)?;
        total = total.max(delay + dur);
    }
    mark_end(ctx, total);
    Ok(())
}

fn scan(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    ctx.prepare_themed(bx, by, bz, ba, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(1.0).alpha(ba),
            Key::at(dur * 0.5).xy(bx, by).rz(bz).scale(1.0).alpha(ba * 0.78).color(palette(theme, 0)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    let count = themed_count(ctx, theme).min(12);
    for n in 0..count {
        let offset = -32.0 + (n as f64 / count.max(1) as f64) * 64.0;
        let cid = ctx.clone_visual(&id, offset, 0.0)?;
        set_alpha(ctx, &cid, ba * 0.35)?;
        set_color(ctx, &cid, palette(theme, n))?;
        ctx.set_def(&cid, "scale", Value::Number(0.96))?;
        ctx.animate(
            &cid,
            &[
                Key::at(0.0).xy(bx + offset, by).scale(0.94).alpha(0.0),
                Key::at(dur * 0.2).alpha(ba * 0.38),
                Key::at(dur * 0.72).xy(bx + offset * 0.15, by).scale(1.04).alpha(ba * 0.28),
                Key::at(dur).xy(bx, by).scale(0.9).alpha(0.0),
            ],
        )?;
    }
    for n in 0..3 {
        let y = by - 10.0 + n as f64 * 10.0;
        let sid = add_glyph(ctx, theme, n + 2, bx - 34.0, y, size * 0.42, palette(theme, n + 2), 0.0);
        ctx.animate(
            &sid,
            &[
                Key::at(0.0).xy(bx - 34.0, y).scale(0.7).alpha(0.0),
                Key::at(dur * 0.2).alpha(0.85),
                Key::at(dur * 0.9).xy(bx + 34.0, y).scale(0.7).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, dur);
    Ok(())
}

fn weave(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let stagger = ctx.p().stagger_ms;
    let ids = ctx.split_text(bx, by, size, ba)?;
    if ids.is_empty() {
        return fallback(ctx, theme);
    }
    let mut total = dur;
    for (n, id) in ids.iter().enumerate() {
        let (fx, fy) = final_xy(ctx, id)?;
        let delay = n as f64 * stagger * 0.4;
        set_alpha(ctx, id, 0.0)?;
        let steps = samples(theme, 14);
        let mut keys = Vec::with_capacity(steps + 1);
        for step in 0..=steps {
            let t = step as f64 / steps as f64;
            let phase = std::f64::consts::TAU * (t * 1.2 + n as f64 * 0.22);
            let envelope = (1.0 - t).powf(1.4);
            keys.push(
                Key::at(delay + dur * t)
                    .xy(
                        fx + phase.sin() * 6.0 * envelope,
                        fy + phase.cos() * 7.0 * envelope * theme.swirl,
                    )
                    .rz(bz + phase.sin() * 12.0 * envelope)
                    .scale(0.82 + 0.18 * t)
                    .alpha(if t < 0.16 { ba * t / 0.16 } else { ba })
                    .color(if t > 0.85 { ctx.base_color } else { palette(theme, n) }),
            );
        }
        ctx.animate(id, &keys)?;
        total = total.max(delay + dur);
    }
    mark_end(ctx, total);
    Ok(())
}

fn stardust(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let intensity = ctx.p().intensity;
    ctx.prepare_themed(bx, by, bz, 0.0, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(0.9).alpha(0.0),
            Key::at(dur * 0.68).xy(bx, by).rz(bz).scale(1.02).alpha(ba).color(palette(theme, 0)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    let count = themed_count(ctx, theme);
    for n in 0..count {
        let angle = ctx.rand() * std::f64::consts::TAU;
        let radius = (22.0 + 24.0 * ctx.rand() + 10.0 * intensity) * theme.swirl;
        let sx = bx + angle.cos() * radius;
        let sy = by + angle.sin() * radius * ctx.aspect();
        let glyph_size = size * (0.45 + 0.35 * ctx.rand());
        let sid = add_glyph(ctx, theme, n, sx, sy, glyph_size, palette(theme, n), 0.0);
        let end_x = bx + (ctx.rand() - 0.5) * 8.0;
        let end_y = by + (ctx.rand() - 0.5) * 5.0;
        ctx.animate(
            &sid,
            &[
                Key::at(0.0).xy(sx, sy).scale(1.1).alpha(0.0),
                Key::at(dur * 0.3).alpha(0.9),
                Key::at(dur * 0.78).xy(end_x, end_y).scale(0.25).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, dur);
    Ok(())
}

fn tide(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    ctx.prepare_themed(bx, by, bz, ba, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(1.0).alpha(ba),
            Key::at(dur * 0.5).xy(bx, by + 1.8).rz(bz + theme.angle * 0.15).scale(1.02).alpha(ba).color(palette(theme, 0)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    let count = themed_count(ctx, theme).min(14);
    for n in 0..count {
        let side = if n % 2 == 0 { -1.0 } else { 1.0 };
        let row = (n / 2) as f64;
        let offset = side * (10.0 + row * 4.0);
        let cid = ctx.clone_visual(&id, offset, 0.0)?;
        set_alpha(ctx, &cid, ba * 0.4)?;
        set_color(ctx, &cid, palette(theme, n))?;
        ctx.set_def(&cid, "scale", Value::Number(0.9))?;
        ctx.animate(
            &cid,
            &[
                Key::at(0.0).xy(bx + offset, by).scale(0.9).alpha(0.0),
                Key::at(dur * 0.22).alpha(ba * 0.34),
                Key::at(dur * 0.55)
                    .xy(bx - offset * 0.8, by + (row + 1.0) * 2.2 * side)
                    .scale(1.04)
                    .alpha(ba * 0.28),
                Key::at(dur).xy(bx + offset * 1.5, by).scale(0.72).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, dur);
    Ok(())
}

fn flip3d(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    ctx.prepare_themed(bx, by, bz, 0.0, size)?;
    let id = ctx.id.clone();
    ctx.set_def(&id, "rotateY", Value::Number(-180.0))?;
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).ry(-180.0).scale(0.55).alpha(0.0).color(palette(theme, 0)),
            Key::at(dur * 0.55).xy(bx, by).rz(bz).ry(8.0).scale(1.12).alpha(ba).color(palette(theme, 1)),
            Key::at(dur * 0.78).xy(bx, by).rz(bz).ry(-3.0).scale(0.98).alpha(ba),
            Key::at(dur).xy(bx, by).rz(bz).ry(ctx.base_ry).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    for n in 0..3 {
        let angle = std::f64::consts::TAU * n as f64 / 3.0 + theme.angle.to_radians();
        let r = 18.0 + 8.0 * ctx.p().intensity;
        let sid = add_glyph(ctx, theme, n + 1, bx, by, size * 0.6, palette(theme, n + 1), 0.0);
        ctx.animate(
            &sid,
            &[
                Key::at(0.0).xy(bx, by).scale(0.4).alpha(0.0),
                Key::at(dur * 0.48).xy(bx + angle.cos() * r, by + angle.sin() * r * ctx.aspect()).scale(1.0).alpha(0.75),
                Key::at(dur).xy(bx + angle.cos() * r * 1.6, by + angle.sin() * r * 1.6 * ctx.aspect()).scale(1.4).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, dur);
    Ok(())
}

fn shuttle(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    ctx.prepare_themed(bx, by, bz, ba, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(1.0).alpha(ba),
            Key::at(dur * 0.3).xy(bx + 26.0 * ctx.p().intensity, by).rz(bz + 6.0).scale(1.04).alpha(ba).color(palette(theme, 0)),
            Key::at(dur * 0.62).xy(bx - 22.0 * ctx.p().intensity, by).rz(bz - 6.0).scale(0.98).alpha(ba).color(palette(theme, 1)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    let count = themed_count(ctx, theme).min(12);
    for n in 0..count {
        let back = 6.0 + n as f64 * 4.0;
        let cid = ctx.clone_visual(&id, -back, 0.0)?;
        set_alpha(ctx, &cid, ba * 0.32)?;
        set_color(ctx, &cid, palette(theme, n))?;
        ctx.set_def(&cid, "scale", Value::Number(0.9))?;
        ctx.animate(
            &cid,
            &[
                Key::at(0.0).xy(bx - back, by).scale(0.85).alpha(0.0),
                Key::at(dur * 0.28).xy(bx - back * 0.4, by).scale(1.0).alpha(ba * 0.28),
                Key::at(dur * 0.62).xy(bx - back * 1.4, by).scale(0.85).alpha(ba * 0.18),
                Key::at(dur).xy(bx - back * 2.0, by).scale(0.7).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, dur);
    Ok(())
}

fn breathe(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    ctx.prepare_themed(bx, by, bz, ba, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(0.82).alpha(ba * 0.8),
            Key::at(dur * 0.28).xy(bx, by).rz(bz).scale(1.14).alpha(ba).color(palette(theme, 0)),
            Key::at(dur * 0.52).xy(bx, by).rz(bz).scale(0.94).alpha(ba).color(palette(theme, 1)),
            Key::at(dur * 0.76).xy(bx, by).rz(bz).scale(1.08).alpha(ba).color(palette(theme, 2)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    let count = (themed_count(ctx, theme) / 2).max(2);
    for n in 0..count {
        let radius = 20.0 + n as f64 * 4.0;
        let sid = ctx.add_ring(
            bx,
            by,
            radius,
            palette(theme, n),
            0.0,
        );
        ctx.animate(
            &sid,
            &[
                Key::at(0.0).scale(0.4).alpha(0.0),
                Key::at(dur * 0.35).scale(1.0).alpha(0.42),
                Key::at(dur * 0.75).scale(1.5).alpha(0.16),
                Key::at(dur).scale(1.9).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, dur);
    Ok(())
}

fn chase(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let count = themed_count(ctx, theme).max(3);
    ctx.prepare_themed(bx, by, bz, ba, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(1.0).alpha(ba),
            Key::at(dur * 0.5).xy(bx, by).rz(bz + theme.angle * 0.5).scale(1.06).alpha(ba).color(palette(theme, 0)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    for n in 0..count {
        let phase = std::f64::consts::TAU * n as f64 / count as f64 + theme.angle.to_radians();
        let radius = (20.0 + 9.0 * ctx.p().intensity) * theme.swirl;
        let start_x = bx + phase.cos() * radius;
        let start_y = by + phase.sin() * radius * ctx.aspect();
        let cid = ctx.clone_visual(&id, start_x - bx, start_y - by)?;
        set_alpha(ctx, &cid, ba * 0.55)?;
        set_color(ctx, &cid, palette(theme, n))?;
        ctx.set_def(&cid, "scale", Value::Number(0.5))?;
        let steps = samples(theme, 20);
        let mut keys = Vec::with_capacity(steps + 1);
        for step in 0..=steps {
            let t = step as f64 / steps as f64;
            let angle = phase + std::f64::consts::TAU * t * 1.6;
            let r = radius * (0.7 + 0.3 * t);
            keys.push(
                Key::at(dur * t)
                    .xy(bx + angle.cos() * r, by + angle.sin() * r * ctx.aspect())
                    .rz(bz + 300.0 * t)
                    .scale(0.5 + 0.4 * t)
                    .alpha(ba * 0.55 * (1.0 - t)),
            );
        }
        ctx.animate(&cid, &keys)?;
    }
    mark_end(ctx, dur);
    Ok(())
}

fn bloom(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let stagger = ctx.p().stagger_ms;
    let ids = ctx.split_text(bx, by, size, ba)?;
    if ids.is_empty() {
        return fallback(ctx, theme);
    }
    let mut total = dur;
    for (n, id) in ids.iter().enumerate() {
        let (fx, fy) = final_xy(ctx, id)?;
        let delay = n as f64 * stagger * 0.45;
        set_alpha(ctx, id, 0.0)?;
        set_pose(ctx, id, bx, by, bz - 90.0 * theme.swirl)?;
        let key1 = Key::at(0.0)
            .xy(bx, by)
            .rz(bz - 90.0)
            .scale(0.18)
            .alpha(0.0)
            .color(palette(theme, n));
        let key2 = Key::at(delay + dur * 0.58)
            .xy(fx, fy)
            .rz(bz + 8.0)
            .scale(1.16)
            .alpha(ba)
            .color(palette(theme, n + 1));
        let key3 = Key::at(delay + dur)
            .xy(fx, fy)
            .rz(bz)
            .scale(1.0)
            .alpha(ba)
            .color(ctx.base_color);
        ctx.animate(id, &[key1, key2, key3])?;
        set_pose(ctx, id, fx, fy, bz)?;
        total = total.max(delay + dur);
    }
    for n in 0..4 {
        let radius = 22.0 + n as f64 * 7.0;
        let ring = ctx.add_ring(bx, by, radius, palette(theme, n + 1), 0.0);
        ctx.animate(
            &ring,
            &[
                Key::at(0.0).scale(0.3).alpha(0.0),
                Key::at(dur * 0.5).scale(1.0).alpha(0.38),
                Key::at(dur).scale(1.7).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, total);
    Ok(())
}

fn fold(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    ctx.prepare_themed(bx, by, bz, 0.0, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).rx(-90.0).scale(0.7).alpha(0.0),
            Key::at(dur * 0.5).xy(bx, by).rz(bz).rx(12.0).scale(1.08).alpha(ba).color(palette(theme, 0)),
            Key::at(dur * 0.75).xy(bx, by).rz(bz).rx(-3.0).scale(0.98).alpha(ba),
            Key::at(dur).xy(bx, by).rz(bz).rx(ctx.base_rx).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    let count = themed_count(ctx, theme).min(10);
    for n in 0..count {
        let side = if n % 2 == 0 { -1.0 } else { 1.0 };
        let offset = side * (7.0 + (n / 2) as f64 * 5.0);
        let cid = ctx.clone_visual(&id, offset, 0.0)?;
        set_alpha(ctx, &cid, ba * 0.5)?;
        set_color(ctx, &cid, palette(theme, n))?;
        ctx.set_def(&cid, "rotateX", Value::Number(0.0))?;
        ctx.animate(
            &cid,
            &[
                Key::at(0.0).xy(bx + offset, by).rx(0.0).scale(0.8).alpha(0.0),
                Key::at(dur * 0.28).xy(bx + offset, by).rx(0.0).scale(1.0).alpha(ba * 0.42),
                Key::at(dur * 0.66)
                    .xy(bx + offset * 1.2, by)
                    .rx(side * 90.0)
                    .scale(0.82)
                    .alpha(ba * 0.2),
                Key::at(dur).xy(bx + offset * 1.5, by).rx(side * 110.0).scale(0.5).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, dur);
    Ok(())
}

fn drift(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let stagger = ctx.p().stagger_ms;
    let ids = ctx.split_text(bx, by, size, ba)?;
    if ids.is_empty() {
        return fallback(ctx, theme);
    }
    let mut total = dur;
    for (n, id) in ids.iter().enumerate() {
        let (fx, fy) = final_xy(ctx, id)?;
        let delay = n as f64 * stagger * 0.32;
        let start_x = fx + (ctx.rand() - 0.5) * 12.0;
        let start_y = fy + 18.0 + ctx.rand() * 10.0;
        set_alpha(ctx, id, 0.0)?;
        let start_rz = bz + (ctx.rand() - 0.5) * 24.0;
        set_pose(ctx, id, start_x, start_y, start_rz)?;
        let sid = id.clone();
        ctx.animate(
            &sid,
            &[
                Key::at(0.0).xy(start_x, start_y).rz(bz - 18.0).scale(0.7).alpha(0.0).color(palette(theme, n)),
                Key::at(delay + dur * 0.7).xy(fx, fy).rz(bz).scale(1.0).alpha(ba).color(palette(theme, n + 1)),
                Key::at(delay + dur).xy(fx, fy).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
            ],
        )?;
        set_pose(ctx, id, fx, fy, bz)?;
        total = total.max(delay + dur);
    }
    for n in 0..6 {
        let x = bx - 30.0 + n as f64 * 12.0;
        let sid = add_glyph(ctx, theme, n, x, by + 20.0, size * 0.4, palette(theme, n), 0.0);
        let end_x = x + (ctx.rand() - 0.5) * 10.0;
        ctx.animate(
            &sid,
            &[
                Key::at(0.0).xy(x, by + 20.0).scale(0.5).alpha(0.0),
                Key::at(dur * 0.3).alpha(0.55),
                Key::at(dur * 0.9).xy(end_x, by - 24.0).scale(0.8).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, total);
    Ok(())
}

fn matrix(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, bz, ba, size) = pose(ctx);
    let dur = ctx.p().duration_ms;
    let stagger = ctx.p().stagger_ms;
    ctx.prepare_themed(bx, by, bz, 0.0, size)?;
    let id = ctx.id.clone();
    ctx.animate(
        &id,
        &[
            Key::at(0.0).xy(bx, by).rz(bz).scale(0.9).alpha(0.0),
            Key::at(dur * 0.7).xy(bx, by).rz(bz).scale(1.04).alpha(ba).color(palette(theme, 0)),
            Key::at(dur).xy(bx, by).rz(bz).scale(1.0).alpha(ba).color(ctx.base_color),
        ],
    )?;
    let count = themed_count(ctx, theme);
    let columns = ((count as f64).sqrt().ceil() as usize).clamp(2, 6);
    for n in 0..count {
        let col = n % columns;
        let row = n / columns;
        let x = bx - 26.0 + col as f64 * 12.0;
        let target_y = by - 8.0 + row as f64 * 5.0;
        let delay = n as f64 * stagger * 0.35;
        let sid = add_glyph(
            ctx,
            theme,
            n,
            x,
            -18.0,
            size * 0.42,
            palette(theme, n),
            0.0,
        );
        ctx.animate(
            &sid,
            &[
                Key::at(0.0).xy(x, -18.0).scale(0.7).alpha(0.0),
                Key::at(delay + dur * 0.42).xy(x, target_y).scale(1.0).alpha(0.8),
                Key::at(delay + dur * 0.82).xy(x, target_y + 8.0).scale(0.8).alpha(0.18),
                Key::at(delay + dur).xy(x, target_y + 14.0).scale(0.55).alpha(0.0),
            ],
        )?;
    }
    mark_end(ctx, dur + count as f64 * stagger * 0.35);
    Ok(())
}

fn random(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    // Salt the deterministic draw with the theme id so all twenty packs do not
    // collapse onto the same random recipe for the default seed.
    let salt = theme
        .id
        .bytes()
        .fold(0u64, |hash, byte| hash.wrapping_mul(131).wrapping_add(byte as u64));
    let pick = (((ctx.rand() * 19.0).floor() as u64 + salt) % 19) as u8 + 1;
    apply_recipe(ctx, theme, pick)
}

fn strong_afterglow(ctx: &mut Ctx, theme: &Theme) -> Result<()> {
    let (bx, by, _, _, size) = pose(ctx);
    let radius = 10.0 + 5.0 * ctx.p().intensity;
    let ring = ctx.add_ring(bx, by, radius, palette(theme, 3), 0.0);
    let duration = ctx.p().duration_ms;
    ctx.animate(
        &ring,
        &[
            Key::at(0.0).xy(bx, by).scale(0.55).alpha(0.0),
            Key::at(duration * 0.32)
                .xy(bx, by)
                .scale(1.05)
                .alpha(0.32),
            Key::at(duration * 0.82)
                .xy(bx, by)
                .scale(1.85)
                .alpha(0.0),
        ],
    )?;
    // Keep the decorative ring inside the same stage-sized effect even when
    // the user picks very short durations.
    let _ = size;
    Ok(())
}

fn apply_recipe(ctx: &mut Ctx, theme: &Theme, recipe: u8) -> Result<()> {
    match recipe {
        1 => pulse(ctx, theme),
        2 => spiral(ctx, theme),
        3 => burst(ctx, theme),
        4 => rain(ctx, theme),
        5 => orbit(ctx, theme),
        6 => mirror(ctx, theme),
        7 => wave(ctx, theme),
        8 => scan(ctx, theme),
        9 => weave(ctx, theme),
        10 => stardust(ctx, theme),
        11 => tide(ctx, theme),
        12 => flip3d(ctx, theme),
        13 => shuttle(ctx, theme),
        14 => breathe(ctx, theme),
        15 => chase(ctx, theme),
        16 => bloom(ctx, theme),
        17 => fold(ctx, theme),
        18 => drift(ctx, theme),
        19 => matrix(ctx, theme),
        20 => random(ctx, theme),
        other => Err(Error::at(format!("unknown themed recipe `{other}`"), 0, 0)),
    }
}

pub fn apply_theme(ctx: &mut Ctx, theme: &Theme, variant: u8) -> Result<()> {
    let (recipe, strong) = if variant > 20 {
        (variant - 20, true)
    } else {
        (variant, false)
    };
    if !(1..=20).contains(&recipe) {
        return Err(Error::at(
            format!("themed preset variant must be 1..=40, got {variant}"),
            0,
            0,
        ));
    }
    if strong {
        ctx.params.count = ((ctx.params.count as f64 * 1.4).round() as usize).clamp(1, 24);
        ctx.params.intensity = (ctx.params.intensity * 1.25).clamp(0.2, 2.0);
        ctx.params.duration_ms = (ctx.params.duration_ms * 1.15).clamp(300.0, 8000.0);
        ctx.params.stagger_ms = (ctx.params.stagger_ms * 0.82).clamp(0.0, 400.0);
    }
    // Strong mode changes duration/count, so re-apply the shared timing cap.
    ctx.clamp_stagger_to_budget(11_400.0);
    apply_recipe(ctx, theme, recipe)?;
    if strong {
        strong_afterglow(ctx, theme)?;
    }
    Ok(())
}
