//! Deterministic visual presets shared by every `preset-*` module.
//!
//! The workbench only knows the manifest fields and action ids. Everything in
//! this file is module-owned: coordinate math, keyframe sampling, cloning and
//! BAS serialization. Every preset replaces the selected object's animation
//! chains so repeated clicks are deterministic instead of layering stale
//! transforms.

use bas_engine::ast::{Chain, Def, DefKind, Script, Segment};
use bas_engine::error::{Error, Result};
use bas_engine::serialize;
use bas_engine::value::{Attrs, Value};

#[path = "themes.rs"]
pub mod themes;
#[path = "themed.rs"]
mod themed;

const MIN_DURATION_MS: f64 = 300.0;
const MAX_DURATION_MS: f64 = 8000.0;

/// Numeric panel values shared by every preset module.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub intensity: f64,
    pub duration_ms: f64,
    pub stagger_ms: f64,
    pub count: usize,
    pub seed: u64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            intensity: 1.0,
            duration_ms: 1500.0,
            stagger_ms: 60.0,
            count: 6,
            seed: 2026,
        }
    }
}

impl Params {
    pub fn from_json(params: &serde_json::Value) -> Result<Self> {
        let number = |key: &str, default: f64| -> Result<f64> {
            match params.get(key) {
                None => Ok(default),
                Some(serde_json::Value::Number(value)) => value
                    .as_f64()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| Error::at(format!("parameter `{key}` must be finite"), 0, 0)),
                Some(_) => Err(Error::at(
                    format!("parameter `{key}` must be a number"),
                    0,
                    0,
                )),
            }
        };
        let intensity = number("intensity", 1.0)?.clamp(0.2, 2.0);
        let duration_ms = number("duration_ms", 1500.0)?.clamp(MIN_DURATION_MS, MAX_DURATION_MS);
        let stagger_ms = number("stagger_ms", 60.0)?.clamp(0.0, 400.0);
        let count = number("count", 6.0)?.round().clamp(1.0, 24.0) as usize;
        let seed = number("seed", 2026.0)?.max(0.0) as u64;
        Ok(Self {
            intensity,
            duration_ms,
            stagger_ms,
            count,
            seed,
        })
    }
}

/// One keyframe in stage percentages. Missing fields keep the previous value.
#[derive(Clone, Copy, Debug, Default)]
struct Key {
    t: f64,
    x: Option<f64>,
    y: Option<f64>,
    rz: Option<f64>,
    rx: Option<f64>,
    ry: Option<f64>,
    scale: Option<f64>,
    alpha: Option<f64>,
    color: Option<u32>,
    font_size: Option<f64>,
}

impl Key {
    fn at(t: f64) -> Self {
        Self {
            t,
            ..Default::default()
        }
    }

    fn xy(mut self, x: f64, y: f64) -> Self {
        self.x = Some(x);
        self.y = Some(y);
        self
    }

    fn rz(mut self, rz: f64) -> Self {
        self.rz = Some(rz);
        self
    }

    fn rx(mut self, rx: f64) -> Self {
        self.rx = Some(rx);
        self
    }

    fn ry(mut self, ry: f64) -> Self {
        self.ry = Some(ry);
        self
    }

    fn scale(mut self, scale: f64) -> Self {
        self.scale = Some(scale.clamp(0.01, 12.0));
        self
    }

    fn alpha(mut self, alpha: f64) -> Self {
        self.alpha = Some(alpha);
        self
    }

    fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    fn font(mut self, font: f64) -> Self {
        self.font_size = Some(font);
        self
    }
}

/// Mutable effect context for one selected object.
pub struct Ctx {
    script: Script,
    id: String,
    base_x: f64,
    base_y: f64,
    base_rz: f64,
    base_rx: f64,
    base_ry: f64,
    base_scale: f64,
    base_alpha: f64,
    base_size: f64,
    base_color: u32,
    base_font: String,
    text: String,
    stage_w: f64,
    stage_h: f64,
    params: Params,
    rng: SplitMix64,
    /// End of the authored animation, used to size the object lifetime.
    focus_time: f64,
    /// Interesting mid-animation frame shown after applying the preset.
    preview_time: f64,
}

#[derive(Debug)]
pub struct Outcome {
    pub script: Script,
    pub selected: String,
    pub focus_time_ms: f64,
}

/// Presets target the object as the viewer sees it after its existing
/// entrance chain, not the raw definition alpha (which is commonly 0 while a
/// chain fades the object in). Prefer the last non-zero alpha keyframe, then
/// the definition value, and finally fall back to fully visible.
fn visible_alpha(script: &Script, id: &str, def: &Def) -> f64 {
    let mut alpha = 0.0f64;
    for chain in script.chains.iter().filter(|chain| chain.target == id) {
        for segment in &chain.segments {
            if let Some(value) = segment.attrs.get_num("alpha") {
                if value > 0.0 {
                    alpha = value;
                }
            }
        }
    }
    if alpha <= 0.0 {
        alpha = def.attrs.get_num("alpha").unwrap_or(1.0);
    }
    if alpha <= 0.0 {
        1.0
    } else {
        alpha.clamp(0.0, 1.0)
    }
}

impl Ctx {
    pub fn new(
        script: Script,
        selected: &str,
        stage_w: f64,
        stage_h: f64,
        params: Params,
    ) -> Result<Self> {
        if !(stage_w.is_finite() && stage_w > 0.0 && stage_h.is_finite() && stage_h > 0.0) {
            return Err(Error::at("stage dimensions must be finite and positive", 0, 0));
        }
        let def = script
            .def(selected)
            .ok_or_else(|| Error::at(format!("object `{selected}` not found"), 0, 0))?;
        if def.attrs.contains("parent") {
            return Err(Error::at(
                "preset modules do not support parented objects; detach the parent first",
                0,
                0,
            ));
        }
        let base_x = coord(&def.attrs, "x", 50.0, stage_w, true)?;
        let base_y = coord(&def.attrs, "y", 50.0, stage_h, false)?;
        let base_rz = def.attrs.get_num("rotateZ").unwrap_or(0.0);
        let base_rx = def.attrs.get_num("rotateX").unwrap_or(0.0);
        let base_ry = def.attrs.get_num("rotateY").unwrap_or(0.0);
        let base_scale = def.attrs.get_num("scale").unwrap_or(1.0);
        let base_alpha = visible_alpha(&script, selected, def);
        let base_size = def.attrs.get_num("fontSize").unwrap_or(3.0).clamp(0.2, 80.0);
        let base_color = def.attrs.get_color("color").unwrap_or(0xFF_FFFF);
        let base_font = def
            .attrs
            .get_str("fontFamily")
            .unwrap_or("Noto Sans CJK SC")
            .to_string();
        let text = def
            .attrs
            .get_str("content")
            .or_else(|| def.attrs.get_str("text"))
            .unwrap_or("")
            .to_string();
        Ok(Self {
            script,
            id: selected.to_string(),
            base_x,
            base_y,
            base_rz,
            base_rx,
            base_ry,
            base_scale,
            base_alpha,
            base_size,
            base_color,
            base_font,
            text,
            stage_w,
            stage_h,
            params,
            rng: SplitMix64::new(params.seed ^ 0xA5A5_5A5A_1234_5678),
            focus_time: params.duration_ms * 0.55,
            preview_time: params.duration_ms * 0.55,
        })
    }

    fn p(&self) -> Params {
        self.params
    }

    fn rand(&mut self) -> f64 {
        self.rng.next_f64()
    }

    fn rand_signed(&mut self) -> f64 {
        self.rand() * 2.0 - 1.0
    }

    fn aspect(&self) -> f64 {
        self.stage_w / self.stage_h
    }

    /// Compress per-object stagger so a long title cannot push the returned
    /// script past the modern 13s duration budget.
    fn clamp_stagger_to_budget(&mut self, budget_ms: f64) {
        let text_steps = self.text_chars().len().saturating_sub(1);
        let count_steps = self.params.count.saturating_sub(1);
        let steps = text_steps.max(count_steps).max(1) as f64;
        let max_stagger = ((budget_ms - self.params.duration_ms) / steps).max(0.0);
        self.params.stagger_ms = self.params.stagger_ms.min(max_stagger);
    }

    /// Replace every chain targeting the selected object.
    fn replace_chains(&mut self, segments: Vec<Segment>) {
        self.script.chains.retain(|chain| chain.target != self.id);
        if !segments.is_empty() {
            self.script.chains.push(Chain {
                target: self.id.clone(),
                segments,
            });
        }
    }

    fn set_def(&mut self, id: &str, key: &str, value: Value) -> Result<()> {
        let def = self
            .script
            .defs
            .iter_mut()
            .find(|def| def.name == id)
            .ok_or_else(|| Error::at(format!("object `{id}` not found"), 0, 0))?;
        def.attrs.insert(key, value);
        Ok(())
    }

    fn set_base_pose(&mut self, x: f64, y: f64, rz: f64) -> Result<()> {
        self.set_def(&self.id.clone(), "x", Value::Percent(x))?;
        self.set_def(&self.id.clone(), "y", Value::Percent(y))?;
        self.set_def(&self.id.clone(), "rotateZ", Value::Number(rz))?;
        Ok(())
    }

    fn set_base_alpha(&mut self, alpha: f64) -> Result<()> {
        self.set_def(&self.id.clone(), "alpha", Value::Number(alpha.clamp(0.0, 1.0)))
    }

    fn set_base_transform(&mut self, scale: f64, rx: f64, ry: f64) -> Result<()> {
        self.set_def(
            &self.id.clone(),
            "scale",
            Value::Number(scale.clamp(0.01, 12.0)),
        )?;
        self.set_def(
            &self.id.clone(),
            "rotateX",
            Value::Number(rx.clamp(-1080.0, 1080.0)),
        )?;
        self.set_def(
            &self.id.clone(),
            "rotateY",
            Value::Number(ry.clamp(-1080.0, 1080.0)),
        )
    }

    fn prepare_themed(
        &mut self,
        x: f64,
        y: f64,
        rz: f64,
        alpha: f64,
        font: f64,
    ) -> Result<()> {
        self.prepare_selected(x, y, rz, alpha, font)?;
        self.set_base_transform(self.base_scale, self.base_rx, self.base_ry)
    }

    fn set_base_font(&mut self, size: f64) -> Result<()> {
        self.set_def(
            &self.id.clone(),
            "fontSize",
            Value::Percent(size.clamp(0.1, 90.0)),
        )
    }

    fn set_duration(&mut self, total_ms: f64) -> Result<()> {
        self.set_def(
            &self.id.clone(),
            "duration",
            Value::Time(total_ms.max(1.0)),
        )
    }

    fn finish(mut self) -> Result<Outcome> {
        self.set_duration(self.focus_time.max(self.params.duration_ms) + 350.0)?;
        serialize::refresh_source_bytes(&mut self.script);
        // Round-trip through the parser so a module can never return a script
        // the host cannot parse. This mirrors the host's validation contract.
        let source = serialize::to_source(&self.script);
        let reparsed = bas_engine::Parser::parse(&source)?;
        bas_engine::load_str(&source, self.stage_w, self.stage_h)?;
        let end = self
            .focus_time
            .clamp(0.0, reparsed.source_bytes as f64 + self.params.duration_ms);
        let preview = self.preview_time.clamp(0.0, end);
        Ok(Outcome {
            script: reparsed,
            selected: self.id,
            focus_time_ms: preview,
        })
    }

    /// Build a chain from keyframes. The first key must be the starting pose.
    fn animate(&mut self, id: &str, keys: &[Key]) -> Result<()> {
        if keys.is_empty() {
            return Ok(());
        }
        let mut state = KeyState::from_keys(keys);
        let mut segments = Vec::with_capacity(keys.len().saturating_sub(1));
        let mut prev_t = keys[0].t.max(0.0);
        for key in keys.iter().skip(1) {
            let t = key.t.max(prev_t);
            let duration = (t - prev_t).max(0.0);
            state.apply(key);
            let mut attrs = Attrs::new();
            if let (Some(x), Some(y)) = (state.x, state.y) {
                attrs.insert("x", Value::Percent(x));
                attrs.insert("y", Value::Percent(y));
            }
            if let Some(rz) = state.rz {
                attrs.insert("rotateZ", Value::Number(rz));
            }
            if let Some(rx) = state.rx {
                attrs.insert("rotateX", Value::Number(rx));
            }
            if let Some(ry) = state.ry {
                attrs.insert("rotateY", Value::Number(ry));
            }
            if let Some(scale) = state.scale {
                attrs.insert("scale", Value::Number(scale.clamp(0.01, 12.0)));
            }
            if let Some(alpha) = state.alpha {
                attrs.insert("alpha", Value::Number(alpha.clamp(0.0, 1.0)));
            }
            if let Some(color) = state.color {
                attrs.insert("color", Value::Hex(color & 0x00FF_FFFF));
            }
            if let Some(font) = state.font_size {
                attrs.insert("fontSize", Value::Percent(font.clamp(0.1, 90.0)));
            }
            segments.push(Segment {
                attrs,
                duration_ms: duration,
            });
            prev_t = t;
        }
        if let Some(chain) = self.script.chains.iter_mut().find(|c| c.target == id) {
            chain.segments.extend(segments);
        } else {
            self.script.chains.push(Chain {
                target: id.to_string(),
                segments,
            });
        }
        Ok(())
    }

    fn prepare_selected(&mut self, x: f64, y: f64, rz: f64, alpha: f64, font: f64) -> Result<()> {
        self.replace_chains(Vec::new());
        self.set_base_pose(x, y, rz)?;
        self.set_base_alpha(alpha)?;
        self.set_base_font(font)?;
        Ok(())
    }

    fn unique_name(&mut self, hint: &str) -> String {
        let mut index = 1usize;
        loop {
            let name = format!("{hint}{index}");
            if self.script.def(&name).is_none() {
                return name;
            }
            index += 1;
        }
    }

    fn add_text(
        &mut self,
        glyph: &str,
        x: f64,
        y: f64,
        size: f64,
        color: u32,
        alpha: f64,
        font: &str,
    ) -> String {
        let name = self.unique_name("p");
        let attrs = Attrs::from_iter([
            ("content".to_string(), Value::Str(glyph.to_string())),
            ("x".to_string(), Value::Percent(x)),
            ("y".to_string(), Value::Percent(y)),
            (
                "fontSize".to_string(),
                Value::Percent(size.clamp(0.1, 90.0)),
            ),
            ("alpha".to_string(), Value::Number(alpha.clamp(0.0, 1.0))),
            ("color".to_string(), Value::Hex(color & 0x00FF_FFFF)),
            ("anchorX".to_string(), Value::Number(0.5)),
            ("anchorY".to_string(), Value::Number(0.5)),
            ("fontFamily".to_string(), Value::Str(font.to_string())),
            ("duration".to_string(), Value::Time(self.params.duration_ms + 600.0)),
        ]);
        self.script.defs.push(Def {
            name: name.clone(),
            kind: DefKind::Text,
            attrs,
        });
        name
    }

    fn clone_visual(&mut self, id: &str, dx: f64, dy: f64) -> Result<String> {
        let def = self
            .script
            .def(id)
            .cloned()
            .ok_or_else(|| Error::at(format!("object `{id}` not found"), 0, 0))?;
        let name = self.unique_name("q");
        let mut copy = def;
        copy.name = name.clone();
        let x = coord(&copy.attrs, "x", self.base_x, self.stage_w, true)? + dx;
        let y = coord(&copy.attrs, "y", self.base_y, self.stage_h, false)? + dy;
        copy.attrs.insert("x", Value::Percent(x));
        copy.attrs.insert("y", Value::Percent(y));
        copy.attrs.insert("alpha", Value::Number(1.0));
        copy.attrs
            .insert("duration", Value::Time(self.params.duration_ms + 700.0));
        self.script.defs.push(copy);
        Ok(name)
    }

    fn text_chars(&self) -> Vec<char> {
        self.text
            .chars()
            .filter(|ch| !ch.is_whitespace() && *ch != '\0')
            .collect()
    }

    fn char_width(ch: char) -> f64 {
        let cp = ch as u32;
        if cp >= 0x2E80 {
            1.0
        } else if ch.is_ascii_punctuation() {
            0.45
        } else if ch.is_ascii() {
            0.55
        } else {
            0.8
        }
    }

    fn split_text(&mut self, x: f64, y: f64, size: f64, alpha: f64) -> Result<Vec<String>> {
        let chars = self.text_chars();
        if chars.is_empty() {
            return Ok(Vec::new());
        }
        let total: f64 = chars.iter().map(|ch| Self::char_width(*ch) * size).sum();
        let mut cursor = x - total / 2.0;
        let mut ids = Vec::with_capacity(chars.len());
        for ch in chars {
            let width = Self::char_width(ch) * size;
            let name = self.unique_name("c");
            let attrs = Attrs::from_iter([
                ("content".to_string(), Value::Str(ch.to_string())),
                ("x".to_string(), Value::Percent(cursor)),
                ("y".to_string(), Value::Percent(y)),
                (
                    "fontSize".to_string(),
                    Value::Percent(size.clamp(0.1, 90.0)),
                ),
                ("alpha".to_string(), Value::Number(alpha.clamp(0.0, 1.0))),
                (
                    "color".to_string(),
                    Value::Hex(self.base_color & 0x00FF_FFFF),
                ),
                ("anchorX".to_string(), Value::Number(0.0)),
                ("anchorY".to_string(), Value::Number(0.5)),
                (
                    "fontFamily".to_string(),
                    Value::Str(self.base_font.clone()),
                ),
                (
                    "duration".to_string(),
                    Value::Time(self.params.duration_ms + 700.0),
                ),
            ]);
            self.script.defs.push(Def {
                name: name.clone(),
                kind: DefKind::Text,
                attrs,
            });
            ids.push(name);
            cursor += width;
        }
        // Hide the original object once its glyphs are represented by clones.
        self.set_base_alpha(0.0)?;
        self.replace_chains(Vec::new());
        Ok(ids)
    }

    fn add_ring(
        &mut self,
        cx: f64,
        cy: f64,
        radius: f64,
        color: u32,
        alpha: f64,
    ) -> String {
        // A "◯" is a square glyph whose ink diameter is close to one em.
        let size = (radius * 2.0).clamp(0.5, 60.0);
        self.add_text("◯", cx, cy, size, color, alpha, &self.base_font.clone())
    }

}

struct KeyState {
    x: Option<f64>,
    y: Option<f64>,
    rz: Option<f64>,
    rx: Option<f64>,
    ry: Option<f64>,
    scale: Option<f64>,
    alpha: Option<f64>,
    color: Option<u32>,
    font_size: Option<f64>,
}

impl KeyState {
    fn from_keys(keys: &[Key]) -> Self {
        let first = keys[0];
        Self {
            x: first.x,
            y: first.y,
            rz: first.rz,
            rx: first.rx,
            ry: first.ry,
            scale: first.scale,
            alpha: first.alpha,
            color: first.color,
            font_size: first.font_size,
        }
    }

    fn apply(&mut self, key: &Key) {
        if let Some(v) = key.x {
            self.x = Some(v);
        }
        if let Some(v) = key.y {
            self.y = Some(v);
        }
        if let Some(v) = key.rz {
            self.rz = Some(v);
        }
        if let Some(v) = key.rx {
            self.rx = Some(v);
        }
        if let Some(v) = key.ry {
            self.ry = Some(v);
        }
        if let Some(v) = key.scale {
            self.scale = Some(v);
        }
        if let Some(v) = key.alpha {
            self.alpha = Some(v);
        }
        if let Some(v) = key.color {
            self.color = Some(v);
        }
        if let Some(v) = key.font_size {
            self.font_size = Some(v);
        }
    }
}

fn coord(attrs: &Attrs, key: &str, default: f64, stage: f64, horizontal: bool) -> Result<f64> {
    let _ = horizontal;
    match attrs.get(key) {
        None => Ok(default),
        Some(Value::Percent(value)) => Ok(*value),
        Some(Value::Number(value)) => Ok(*value / stage * 100.0),
        Some(_) => Err(Error::at(format!("attribute `{key}` is not numeric"), 0, 0)),
    }
}

/// SplitMix64 with a fixed seed per call; deterministic across platforms.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }
}






fn sample_curve<F>(ctx: &mut Ctx, steps: usize, mut f: F) -> Vec<Key>
where
    F: FnMut(f64, &mut Ctx) -> (f64, f64, f64),
{
    let steps = steps.max(4);
    let duration = ctx.p().duration_ms;
    let mut keys = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let (x, y, rz) = f(t, ctx);
        keys.push(Key::at(t * duration).xy(x, y).rz(rz));
    }
    keys
}

/// Apply one preset by module kind and 1-based variant.
pub fn apply(
    kind: &str,
    variant: u8,
    script: Script,
    selected: &str,
    stage_w: f64,
    stage_h: f64,
    params: Params,
) -> Result<Outcome> {
    let mut ctx = Ctx::new(script, selected, stage_w, stage_h, params)?;
    ctx.clamp_stagger_to_budget(11_400.0);
    if let Some(theme) = themes::find(kind) {
        themed::apply_theme(&mut ctx, theme, variant)?;
        return ctx.finish();
    }
    match kind {
        "enter" => enter(&mut ctx, variant)?,
        "loop" => looping(&mut ctx, variant)?,
        "exit" => exit(&mut ctx, variant)?,
        "orbit" => orbit(&mut ctx, variant)?,
        "flight" => flight(&mut ctx, variant)?,
        "trail" => trail(&mut ctx, variant)?,
        "spring" => spring(&mut ctx, variant)?,
        "vertical" => vertical(&mut ctx, variant)?,
        "arc" => arc(&mut ctx, variant)?,
        "scatter" => scatter(&mut ctx, variant)?,
        "outline" => outline(&mut ctx, variant)?,
        "halo" => halo(&mut ctx, variant)?,
        "spark" => spark(&mut ctx, variant)?,
        "particles" => particles(&mut ctx, variant)?,
        "ripple" => ripple(&mut ctx, variant)?,
        "transition" => transition(&mut ctx, variant)?,
        other => {
            return Err(Error::at(format!("unknown preset kind `{other}`"), 0, 0));
        }
    }
    ctx.finish()
}

fn enter(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, bz, ba) = (ctx.base_x, ctx.base_y, ctx.base_rz, ctx.base_alpha);
    let size = ctx.base_size;
    match variant {
        1 => {
            ctx.prepare_selected(bx, by, bz, 0.0, size)?;
            let id = ctx.id.clone();
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).rz(bz).alpha(0.0),
                    Key::at(dur).xy(bx, by).rz(bz).alpha(ba),
                ],
            )?;
        }
        2..=5 => {
            let (dx, dy) = match variant {
                2 => (-42.0 * i, 0.0),
                3 => (42.0 * i, 0.0),
                4 => (0.0, -34.0 * i),
                _ => (0.0, 34.0 * i),
            };
            ctx.prepare_selected(bx + dx, by + dy, bz, 0.0, size)?;
            let id = ctx.id.clone();
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx + dx, by + dy).rz(bz).alpha(0.0),
                    Key::at(dur * 0.78).xy(bx, by).rz(bz).alpha(ba),
                    Key::at(dur).xy(bx, by).rz(bz).alpha(ba),
                ],
            )?;
        }
        6 => {
            ctx.prepare_selected(bx, by, bz, 0.0, size * 0.35)?;
            let id = ctx.id.clone();
            ctx.animate(
                &id,
                &[
                    Key::at(0.0)
                        .xy(bx, by)
                        .rz(bz)
                        .alpha(0.0)
                        .font(size * 0.35),
                    Key::at(dur * 0.55)
                        .xy(bx, by)
                        .rz(bz)
                        .alpha(ba)
                        .font(size * 1.12),
                    Key::at(dur).xy(bx, by).rz(bz).alpha(ba).font(size),
                ],
            )?;
        }
        7 => {
            ctx.prepare_selected(bx, by, bz - 170.0 * i, 0.0, size)?;
            let id = ctx.id.clone();
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).rz(bz - 170.0 * i).alpha(0.0),
                    Key::at(dur).xy(bx, by).rz(bz).alpha(ba),
                ],
            )?;
        }
        8 => {
            let id = ctx.id.clone();
            let keys = sample_curve(ctx, 24, |t, c| {
                let angle = -std::f64::consts::PI * 1.4 * (1.0 - t);
                let radius = (1.0 - t) * 38.0 * c.p().intensity;
                (
                    c.base_x + angle.cos() * radius,
                    c.base_y + angle.sin() * radius * c.aspect(),
                    c.base_rz - 180.0 * (1.0 - t),
                )
            });
            ctx.prepare_selected(
                keys[0].x.unwrap_or(bx),
                keys[0].y.unwrap_or(by),
                keys[0].rz.unwrap_or(bz),
                0.0,
                size,
            )?;
            let mut keys = keys;
            keys[0].alpha = Some(0.0);
            if let Some(last) = keys.last_mut() {
                last.alpha = Some(ba);
            }
            ctx.animate(&id, &keys)?;
        }
        9 => {
            ctx.prepare_selected(bx, by, bz - 120.0 * i, 0.0, size * 0.55)?;
            let id = ctx.id.clone();
            ctx.animate(
                &id,
                &[
                    Key::at(0.0)
                        .xy(bx, by)
                        .rz(bz - 120.0 * i)
                        .alpha(0.0)
                        .font(size * 0.55),
                    Key::at(dur * 0.72)
                        .xy(bx, by)
                        .rz(bz)
                        .alpha(ba)
                        .font(size),
                    Key::at(dur).xy(bx, by).rz(bz).alpha(ba).font(size),
                ],
            )?;
        }
        10 => {
            ctx.prepare_selected(bx, by, bz, 0.0, size)?;
            let id = ctx.id.clone();
            let steps = 7;
            let mut keys = Vec::new();
            for n in 0..=steps {
                let t = n as f64 / steps as f64;
                let alpha = if n == 0 {
                    0.0
                } else if n % 2 == 1 {
                    0.25
                } else {
                    ba
                };
                keys.push(Key::at(dur * t).xy(bx, by).rz(bz).alpha(alpha));
            }
            ctx.animate(&id, &keys)?;
        }
        11 => {
            let ids = ctx.split_text(bx, by, size, 0.0)?;
            for (n, id) in ids.iter().enumerate() {
                let delay = n as f64 * p.stagger_ms;
                ctx.set_def(id, "alpha", Value::Number(0.0))?;
                ctx.animate(
                    id,
                    &[
                        Key::at(0.0).alpha(0.0),
                        Key::at(delay.max(1.0)).alpha(0.0),
                        Key::at(delay + dur * 0.65).alpha(ba),
                    ],
                )?;
            }
        }
        12 => {
            let ids = ctx.split_text(bx, by, size, 0.0)?;
            for (n, id) in ids.iter().enumerate() {
                let delay = n as f64 * p.stagger_ms;
                let from_x = bx - 16.0 * i;
                ctx.set_def(id, "x", Value::Percent(from_x))?;
                ctx.animate(
                    id,
                    &[
                        Key::at(0.0).xy(from_x, by).alpha(0.0),
                        Key::at(delay.max(1.0)).xy(from_x, by).alpha(0.0),
                        Key::at(delay + dur * 0.8).xy(bx, by).alpha(ba),
                    ],
                )?;
            }
        }
        13 => {
            let ids = ctx.split_text(bx, by, size, 0.0)?;
            for (n, id) in ids.iter().enumerate() {
                let delay = n as f64 * p.stagger_ms;
                let from_y = by - 18.0 * i;
                ctx.set_def(id, "y", Value::Percent(from_y))?;
                ctx.animate(
                    id,
                    &[
                        Key::at(0.0).xy(bx, from_y).alpha(0.0),
                        Key::at(delay.max(1.0)).xy(bx, from_y).alpha(0.0),
                        Key::at(delay + dur * 0.55).xy(bx, by + 2.4).alpha(ba),
                        Key::at(delay + dur).xy(bx, by).alpha(ba),
                    ],
                )?;
            }
        }
        14 => {
            ctx.prepare_selected(bx, by, bz, 0.0, size)?;
            let id = ctx.id.clone();
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).rz(bz).alpha(0.0),
                    Key::at(dur * 0.7).xy(bx, by).rz(bz).alpha(ba),
                    Key::at(dur).xy(bx, by).rz(bz).alpha(ba),
                ],
            )?;
            let count = p.count.max(4);
            for n in 0..count {
                let angle = std::f64::consts::TAU * n as f64 / count as f64;
                let radius = 8.0 + 14.0 * ctx.rand();
                let x = bx + angle.cos() * radius * i;
                let y = by + angle.sin() * radius * i * ctx.aspect();
                let glyph = if n % 3 == 0 { "✦" } else if n % 3 == 1 { "·" } else { "✧" };
                let sid = ctx.add_text(glyph, bx, by, size * 0.7, 0xFFE6A8, 0.0, &ctx.base_font.clone());
                ctx.animate(
                    &sid,
                    &[
                        Key::at(0.0).xy(bx, by).alpha(0.0),
                        Key::at(dur * 0.35 + n as f64 * 18.0)
                            .xy(x, y)
                            .alpha(0.9),
                        Key::at(dur).xy(x, y).alpha(0.0),
                    ],
                )?;
            }
        }
        _ => {
            let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
            return enter(ctx, pick);
        }
    }
    Ok(())
}

fn looping(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, bz, ba, size) = (ctx.base_x, ctx.base_y, ctx.base_rz, ctx.base_alpha, ctx.base_size);
    ctx.prepare_selected(bx, by, bz, ba, size)?;
    let id = ctx.id.clone();
    let steps = 32;
    let mut keys = Vec::with_capacity(steps + 1);
    for n in 0..=steps {
        let t = n as f64 / steps as f64;
        let phase = t * std::f64::consts::TAU;
        let (dx, dy, rz, alpha, color) = match variant {
            1 => ((phase).sin() * 10.0 * i, 0.0, 0.0, ba, None),
            2 => (0.0, 0.0, 0.0, (ba * (0.55 + 0.45 * (phase).sin())).clamp(0.0, 1.0), None),
            3 => {
                let beat = ((phase * 2.0).sin().max(0.0)).powi(8);
                (0.0, 0.0, 0.0, (ba * (0.45 + 0.55 * beat)).clamp(0.0, 1.0), None)
            }
            4 => (0.0, 0.0, (phase).sin() * 8.0 * i, ba, None),
            5 => (0.0, 0.0, 360.0 * t, ba, None),
            6 => {
                let pulse = (phase * 2.0).sin();
                (0.0, 0.0, 0.0, (ba * (0.5 + 0.5 * pulse)).clamp(0.0, 1.0), None)
            }
            7 => (0.0, (phase).sin() * 6.0 * i, 0.0, ba, None),
            8 => (
                (phase * 7.0).sin() * 2.4 * i,
                (phase * 9.0).cos() * 2.0 * i,
                (phase * 11.0).sin() * 3.0,
                ba,
                None,
            ),
            9 => (
                0.0,
                0.0,
                0.0,
                ba,
                Some(rainbow(t * 0.85 + ctx.rand() * 0.05)),
            ),
            10 => (
                (phase).sin() * 8.0 * i,
                (phase * 2.0).cos() * 4.0 * i,
                (phase).cos() * 6.0,
                ba,
                None,
            ),
            11 => (
                (phase).cos() * 10.0 * i,
                (phase).sin() * 10.0 * i * ctx.aspect(),
                360.0 * t,
                ba,
                None,
            ),
            12 => {
                let flip = (phase).sin() * 7.0;
                (0.0, 0.0, flip, ba, None)
            }
            13 => {
                let on = ((phase * 4.0).sin() > -0.15) as i32 as f64;
                (0.0, 0.0, 0.0, ba * (0.25 + 0.75 * on), None)
            }
            14 => {
                let damp = (-1.2 * t).exp();
                (0.0, (phase * 3.0).sin() * 9.0 * damp * i, 0.0, ba, None)
            }
            _ => {
                let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
                return looping(ctx, pick);
            }
        };
        let mut key = Key::at(dur * t).xy(bx + dx, by + dy).rz(bz + rz).alpha(alpha);
        if let Some(c) = color {
            key = key.color(c);
        }
        keys.push(key);
    }
    ctx.animate(&id, &keys)?;
    Ok(())
}

fn exit(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, bz, ba, size) = (ctx.base_x, ctx.base_y, ctx.base_rz, ctx.base_alpha, ctx.base_size);
    let id = ctx.id.clone();
    match variant {
        1 => {
            ctx.prepare_selected(bx, by, bz, ba, size)?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).rz(bz).alpha(ba),
                    Key::at(dur).xy(bx, by).rz(bz).alpha(0.0),
                ],
            )?;
        }
        2..=5 => {
            let (dx, dy) = match variant {
                2 => (-48.0 * i, 0.0),
                3 => (48.0 * i, 0.0),
                4 => (0.0, -40.0 * i),
                _ => (0.0, 40.0 * i),
            };
            ctx.prepare_selected(bx, by, bz, ba, size)?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).rz(bz).alpha(ba),
                    Key::at(dur * 0.85).xy(bx + dx, by + dy).rz(bz).alpha(0.0),
                    Key::at(dur).xy(bx + dx, by + dy).rz(bz).alpha(0.0),
                ],
            )?;
        }
        6 => {
            ctx.prepare_selected(bx, by, bz, ba, size)?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).rz(bz).alpha(ba).font(size),
                    Key::at(dur * 0.7)
                        .xy(bx, by)
                        .rz(bz)
                        .alpha(0.0)
                        .font(size * 0.15),
                    Key::at(dur).xy(bx, by).rz(bz).alpha(0.0).font(size * 0.1),
                ],
            )?;
        }
        7 => {
            ctx.prepare_selected(bx, by, bz, ba, size)?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).rz(bz).alpha(ba),
                    Key::at(dur).xy(bx, by).rz(bz + 220.0 * i).alpha(0.0),
                ],
            )?;
        }
        8 => {
            let keys = sample_curve(ctx, 24, |t, c| {
                let angle = std::f64::consts::PI * 1.2 * t;
                let radius = t * 42.0 * c.p().intensity;
                (
                    c.base_x + angle.cos() * radius,
                    c.base_y + angle.sin() * radius * c.aspect(),
                    c.base_rz + 180.0 * t,
                )
            });
            ctx.prepare_selected(bx, by, bz, ba, size)?;
            let mut keys = keys;
            if let Some(last) = keys.last_mut() {
                last.alpha = Some(0.0);
            }
            ctx.animate(&id, &keys)?;
        }
        9 => {
            ctx.prepare_selected(bx, by, bz, ba, size)?;
            let steps = 9;
            let mut keys = Vec::new();
            for n in 0..=steps {
                let t = n as f64 / steps as f64;
                let alpha = if n == steps {
                    0.0
                } else if n % 2 == 1 {
                    0.15
                } else {
                    ba
                };
                keys.push(Key::at(dur * t).xy(bx, by).rz(bz).alpha(alpha));
            }
            ctx.animate(&id, &keys)?;
        }
        10 => {
            let ids = ctx.split_text(bx, by, size, ba)?;
            for (n, cid) in ids.iter().enumerate() {
                let delay = n as f64 * p.stagger_ms;
                ctx.animate(
                    cid,
                    &[
                        Key::at(0.0).alpha(ba),
                        Key::at(delay.max(1.0)).alpha(ba),
                        Key::at(delay + dur * 0.6).alpha(0.0),
                    ],
                )?;
            }
        }
        11 => {
            let ids = ctx.split_text(bx, by, size, ba)?;
            for (n, cid) in ids.iter().enumerate() {
                let delay = n as f64 * p.stagger_ms;
                let dx = -28.0 * i;
                let dy = (n as f64 - ids.len() as f64 / 2.0) * 2.2;
                ctx.animate(
                    cid,
                    &[
                        Key::at(0.0).xy(bx, by).alpha(ba),
                        Key::at(delay.max(1.0)).xy(bx, by).alpha(ba),
                        Key::at(delay + dur * 0.8).xy(bx + dx, by + dy).alpha(0.0),
                    ],
                )?;
            }
        }
        12 => {
            ctx.prepare_selected(bx, by, bz, ba, size)?;
            let count = p.count.max(6);
            for n in 0..count {
                let angle = std::f64::consts::TAU * n as f64 / count as f64;
                let dx = angle.cos() * 22.0 * i;
                let dy = angle.sin() * 22.0 * i * ctx.aspect();
                let cid = ctx.clone_visual(&id, 0.0, 0.0)?;
                ctx.set_def(&cid, "alpha", Value::Number(ba))?;
                ctx.animate(
                    &cid,
                    &[
                        Key::at(0.0).xy(bx, by).alpha(ba),
                        Key::at(dur * (0.55 + n as f64 * 0.01))
                            .xy(bx + dx, by + dy)
                            .alpha(0.0),
                    ],
                )?;
            }
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).alpha(ba),
                    Key::at(dur * 0.55).xy(bx, by).alpha(0.0),
                ],
            )?;
        }
        13 => {
            ctx.prepare_selected(bx, by, bz, ba, size)?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).rz(bz).alpha(ba),
                    Key::at(dur * 0.75).xy(bx + 4.0, by + 34.0 * i).rz(bz + 35.0).alpha(0.0),
                ],
            )?;
        }
        14 => {
            ctx.prepare_selected(bx, by, bz, ba, size)?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).rz(bz).alpha(ba),
                    Key::at(dur * 0.8).xy(bx - 3.0, by - 32.0 * i).rz(bz - 12.0).alpha(0.0),
                ],
            )?;
        }
        _ => {
            let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
            return exit(ctx, pick);
        }
    }
    Ok(())
}

fn orbit(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, bz) = (ctx.base_x, ctx.base_y, ctx.base_rz);
    let size = ctx.base_size;
    let id = ctx.id.clone();
    let steps = 36;
    let mut keys = Vec::with_capacity(steps + 1);
    for n in 0..=steps {
        let t = n as f64 / steps as f64;
        let phase = t * std::f64::consts::TAU;
        let (dx, dy, rz) = match variant {
            1 => (phase.cos() * 16.0 * i, phase.sin() * 16.0 * i * ctx.aspect(), 360.0 * t),
            2 => (phase.cos() * 24.0 * i, phase.sin() * 10.0 * i * ctx.aspect(), 360.0 * t),
            3 => {
                let r = (4.0 + 20.0 * t) * i;
                (phase.cos() * r, phase.sin() * r * ctx.aspect(), 360.0 * t)
            }
            4 => (phase.sin() * 20.0 * i, (phase * 2.0).sin() * 10.0 * i * ctx.aspect(), 0.0),
            5 => ((phase * 3.0).sin() * 20.0 * i, (phase * 2.0).sin() * 12.0 * i * ctx.aspect(), 0.0),
            6 => {
                let r = (18.0 * (phase * 3.0).cos()).abs() * i;
                (phase.cos() * r, phase.sin() * r * ctx.aspect(), 360.0 * t)
            }
            7 => {
                let swing = (phase).sin() * 0.85;
                (swing.sin() * 22.0 * i, (1.0 - swing.cos()) * 18.0 * i * ctx.aspect(), swing.to_degrees())
            }
            8 => {
                let r = (14.0 + 6.0 * (phase * 4.0).sin()) * i;
                (phase.cos() * r, phase.sin() * r * ctx.aspect(), 360.0 * t)
            }
            9 => (
                phase.cos() * 20.0 * i + (phase * 5.0).cos() * 3.0,
                phase.sin() * 20.0 * i * ctx.aspect() + (phase * 5.0).sin() * 3.0,
                360.0 * t,
            ),
            10 => (
                phase.cos() * 22.0 * i,
                phase.sin() * 12.0 * i * ctx.aspect() + 6.0,
                360.0 * t,
            ),
            11 => (
                phase.cos() * 18.0 * i,
                phase.sin() * 8.0 * i * ctx.aspect() + (phase * 6.0).sin() * 3.0,
                360.0 * t,
            ),
            12 => {
                let r = (3.0 + 24.0 * t) * i;
                (phase.cos() * r, phase.sin() * r * ctx.aspect(), 360.0 * t)
            }
            13 => (
                6.0 + phase.cos() * 22.0 * i,
                phase.sin() * 12.0 * i * ctx.aspect(),
                360.0 * t,
            ),
            14 => {
                let angle = phase + 0.5;
                (angle.cos() * 18.0 * i, angle.sin() * 18.0 * i * ctx.aspect(), 360.0 * t)
            }
            _ => {
                let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
                return orbit(ctx, pick);
            }
        };
        keys.push(Key::at(dur * t).xy(bx + dx, by + dy).rz(bz + rz).alpha(ctx.base_alpha));
    }
    ctx.prepare_selected(
        keys[0].x.unwrap_or(bx),
        keys[0].y.unwrap_or(by),
        keys[0].rz.unwrap_or(bz),
        ctx.base_alpha,
        size,
    )?;
    ctx.animate(&id, &keys)?;
    Ok(())
}

fn flight(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, bz) = (ctx.base_x, ctx.base_y, ctx.base_rz);
    let size = ctx.base_size;
    let id = ctx.id.clone();
    let steps = 30;
    let mut keys = Vec::with_capacity(steps + 1);
    for n in 0..=steps {
        let t = n as f64 / steps as f64;
        let phase = t * std::f64::consts::TAU;
        let (x, y, rz) = match variant {
            1 => (bx + 55.0 * t * i, by, bz),
            2 => (bx + 50.0 * t * i, by + (phase * 2.0).sin() * 9.0 * i, bz + (phase * 2.0).cos() * 9.0),
            3 => (bx + 42.0 * t * i, by - (t * std::f64::consts::PI).sin() * 28.0 * i, bz - 22.0 * t),
            4 => (bx + 38.0 * t * i, by - 34.0 * (t * std::f64::consts::PI).sin() * i, bz),
            5 => (bx + 36.0 * (t * std::f64::consts::PI).sin() * i, by - 18.0 * (t * std::f64::consts::PI).sin() * i, bz),
            6 => (bx + 34.0 * t * (phase * 2.0).cos() * i, by + 20.0 * (phase * 2.0).sin() * i * ctx.aspect(), bz + 180.0 * t),
            7 => (bx + 46.0 * t * i, by - (phase * 2.0).sin().abs() * 20.0 * i, bz),
            8 => (bx + 26.0 * t * i, by + 18.0 * t * i, bz + 8.0 * t),
            9 => (bx - 32.0 + 64.0 * t * i, by, bz),
            10 => (bx + (phase).sin() * 10.0 * i, by - 44.0 * t * i, bz),
            11 => (bx + (phase).sin() * 8.0 * i, by + 44.0 * t * i, bz),
            12 => (bx + 22.0 * (phase).cos() * i, by + 18.0 * (phase).sin() * i * ctx.aspect(), bz + 360.0 * t),
            13 => (bx + 28.0 * (phase).sin() * i, by + 16.0 * (phase * 2.0).sin() * i * ctx.aspect(), bz),
            14 => {
                let pick = (ctx.rand() * 13.0).floor() as u8 + 1;
                return flight(ctx, pick);
            }
            _ => (bx + 32.0 * t * i, by + 20.0 * (t * std::f64::consts::PI).sin() * (phase * 1.5).cos() * i, bz + 18.0 * t),
        };
        keys.push(Key::at(dur * t).xy(x, y).rz(rz).alpha(ctx.base_alpha));
    }
    ctx.prepare_selected(bx, by, bz, ctx.base_alpha, size)?;
    ctx.animate(&id, &keys)?;
    Ok(())
}

fn trail(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, bz) = (ctx.base_x, ctx.base_y, ctx.base_rz);
    let ba = ctx.base_alpha;
    let count = p.count.clamp(2, 18);
    let id = ctx.id.clone();
    // Base object stays in place but fades slightly; copies carry the trail.
    ctx.prepare_selected(bx, by, bz, ba, ctx.base_size)?;
    for n in 0..count {
        let t = n as f64 / count.max(1) as f64;
        let (dx, dy, alpha, color) = match variant {
            1 => (-(n as f64) * 2.6 * i, 0.0, ba * (1.0 - t) * 0.55, None),
            2 => {
                let angle = std::f64::consts::TAU * t;
                (angle.cos() * 6.0 * i, angle.sin() * 6.0 * i * ctx.aspect(), ba * (1.0 - t) * 0.5, None)
            }
            3 => (-(n as f64) * 2.0, (t * std::f64::consts::TAU).sin() * 7.0 * i, ba * (1.0 - t) * 0.5, None),
            4 => (-(n as f64) * 3.0 * i, -(n as f64) * 1.2 * i, ba * (1.0 - t) * 0.6, None),
            5 => (0.0, 0.0, ba * (1.0 - t) * 0.35, None),
            6 => {
                let angle = -0.9 + t * 1.8;
                (angle.cos() * 18.0 * i, angle.sin() * 18.0 * i * ctx.aspect(), ba * (1.0 - t) * 0.45, None)
            }
            7 => (0.0, -(n as f64) * 3.0 * i, ba * (1.0 - t) * 0.5, None),
            8 => (0.0, 0.0, ba * (1.0 - t) * 0.45, Some(rainbow(t))),
            9 => {
                let side = if n % 2 == 0 { -1.0 } else { 1.0 };
                (side * (n as f64 * 1.7) * i, 0.0, ba * (1.0 - t) * 0.5, None)
            }
            10 => {
                let angle = std::f64::consts::TAU * t;
                (angle.cos() * 10.0 * i, angle.sin() * 10.0 * i * ctx.aspect(), ba * (1.0 - t) * 0.4, Some(rainbow(t + 0.3)))
            }
            11 => (-(n as f64) * 2.2 * i, -(n as f64) * 1.5 * i, ba * (1.0 - t) * 0.5, Some(0xFFE6A8)),
            12 => (-(n as f64) * 3.2 * i, 0.0, ba * (1.0 - t) * 0.7, None),
            13 => ((t * std::f64::consts::TAU).sin() * 9.0 * i, -(n as f64) * 2.0, ba * (1.0 - t) * 0.5, None),
            14 => (ctx.rand_signed() * 12.0 * i, ctx.rand_signed() * 8.0 * i, ba * (1.0 - t) * 0.4, None),
            _ => {
                let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
                return trail(ctx, pick);
            }
        };
        let cid = ctx.clone_visual(&id, dx, dy)?;
        ctx.set_def(&cid, "alpha", Value::Number(alpha.max(0.0)))?;
        if let Some(c) = color {
            ctx.set_def(&cid, "color", Value::Hex(c))?;
        }
        let delay = n as f64 * (p.stagger_ms * 0.35).max(4.0);
        let start_x = bx + dx;
        let start_y = by + dy;
        ctx.animate(
            &cid,
            &[
                Key::at(0.0).xy(start_x, start_y).alpha(alpha.max(0.0)),
                Key::at(delay.max(1.0)).xy(start_x, start_y).alpha(alpha.max(0.0)),
                Key::at(delay + dur * 0.8).xy(bx - dx * 0.2, by - dy * 0.2).alpha(0.0),
            ],
        )?;
    }
    Ok(())
}

fn spring(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, bz, ba, size) = (ctx.base_x, ctx.base_y, ctx.base_rz, ctx.base_alpha, ctx.base_size);
    let id = ctx.id.clone();
    let steps = 48;
    let mut keys = Vec::with_capacity(steps + 1);
    for n in 0..=steps {
        let t = n as f64 / steps as f64;
        let phase = t * std::f64::consts::TAU;
        let decay = (-2.6 * t).exp();
        let (dx, dy, rz, alpha) = match variant {
            1 => (0.0, (phase * 2.0).sin() * 18.0 * decay * i, 0.0, ba),
            2 => ((phase * 2.0).cos() * 18.0 * decay * i, 0.0, 0.0, ba),
            3 => (0.0, (phase * 2.2).sin().abs() * 14.0 * decay * i, 0.0, ba),
            4 => (0.0, -22.0 * (1.0 - t).powi(2) * i, 0.0, ba),
            5 => {
                let bounce = ((phase * 3.0).sin().abs()) * decay;
                (0.0, -18.0 * bounce * i, 0.0, ba)
            }
            6 => (0.0, 0.0, (phase * 2.0).sin() * 16.0 * decay * i, ba),
            7 => {
                let swing = (phase * 1.5).sin() * 0.9 * decay;
                (swing.sin() * 16.0 * i, (1.0 - swing.cos()) * 12.0 * i * ctx.aspect(), swing.to_degrees(), ba)
            }
            8 => ((phase * 2.5).cos() * 20.0 * decay * i, 0.0, 0.0, ba),
            9 => (
                (phase * 7.0).sin() * 2.4 * decay * i,
                (phase * 9.0).cos() * 2.0 * decay * i,
                (phase * 11.0).sin() * 3.0 * decay,
                ba,
            ),
            10 => (0.0, 0.0, 0.0, (ba * (0.55 + 0.45 * (phase * 2.0).sin())).clamp(0.0, 1.0)),
            11 => (0.0, (phase).sin() * 10.0 * i, (phase).cos() * 4.0, ba),
            12 => (18.0 * (1.0 - decay) * i, 0.0, 0.0, ba),
            13 => (0.0, (phase * 0.5).sin() * 5.0 * i, 0.0, ba),
            14 => (0.0, -34.0 * (1.0 - t).powi(2) * i + (phase * 3.0).sin() * 3.0, 0.0, ba),
            _ => {
                let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
                return spring(ctx, pick);
            }
        };
        keys.push(Key::at(dur * t).xy(bx + dx, by + dy).rz(bz + rz).alpha(alpha));
    }
    ctx.prepare_selected(bx, by, bz, ba, size)?;
    ctx.animate(&id, &keys)?;
    Ok(())
}

fn vertical(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, size, ba) = (ctx.base_x, ctx.base_y, ctx.base_size, ctx.base_alpha);
    let chars = ctx.text_chars();
    if chars.is_empty() {
        return Err(Error::at("竖排预设需要选中带文字的对象", 0, 0));
    }
    let font = ctx.base_font.clone();
    let color = ctx.base_color;
    // Hide the source object; every glyph gets its own object so vertical and
    // per-character motion remain possible in BAS.
    ctx.set_base_alpha(0.0)?;
    ctx.replace_chains(Vec::new());
    let line = size * ctx.aspect() * 1.06;
    let columns = match variant {
        10 => 2,
        11 => 3,
        _ => 1,
    };
    let per_col = (chars.len() + columns - 1) / columns;
    let total_h = per_col as f64 * line;
    let mut handles = Vec::new();
    for (n, ch) in chars.into_iter().enumerate() {
        let col = n / per_col.max(1);
        let row = n % per_col.max(1);
        let (x, y) = match variant {
            2 => (bx - 12.0, by - total_h / 2.0 + row as f64 * line),
            3 => (bx + 12.0, by - total_h / 2.0 + row as f64 * line),
            12 => (bx, by - total_h / 2.0 + row as f64 * line),
            _ => (
                bx + (col as f64 - (columns as f64 - 1.0) / 2.0) * size * 1.5,
                by - total_h / 2.0 + row as f64 * line,
            ),
        };
        let cid = ctx.add_text(&ch.to_string(), x, y, size, color, 0.0, &font);
        handles.push((cid, x, y, n));
    }
    for (n, (cid, x, y, _)) in handles.iter().enumerate() {
        let delay = n as f64 * p.stagger_ms * 0.6;
        match variant {
            1 | 12 => {
                ctx.animate(
                    cid,
                    &[
                        Key::at(0.0).xy(*x, *y).alpha(0.0),
                        Key::at(delay.max(1.0)).xy(*x, *y).alpha(0.0),
                        Key::at(delay + dur * 0.65).xy(*x, *y).alpha(ba),
                    ],
                )?;
            }
            4 | 9 => {
                ctx.set_def(cid, "fontSize", Value::Percent(size * 0.2))?;
                ctx.animate(
                    cid,
                    &[
                        Key::at(0.0).alpha(0.0).font(size * 0.2),
                        Key::at(delay.max(1.0)).alpha(0.0).font(size * 0.2),
                        Key::at(delay + dur * 0.55).alpha(ba).font(size),
                    ],
                )?;
            }
            5 => {
                let from_x = x + 14.0 * i;
                ctx.set_def(cid, "x", Value::Percent(from_x))?;
                ctx.animate(
                    cid,
                    &[
                        Key::at(0.0).xy(from_x, *y).alpha(0.0),
                        Key::at(delay.max(1.0)).xy(from_x, *y).alpha(0.0),
                        Key::at(delay + dur * 0.7).xy(*x, *y).alpha(ba),
                    ],
                )?;
            }
            6 => {
                ctx.animate(
                    cid,
                    &[
                        Key::at(0.0).xy(*x, *y).alpha(0.0),
                        Key::at(delay.max(1.0)).xy(*x, *y).alpha(ba),
                        Key::at(dur * 0.5).xy(*x + 2.0, *y).alpha(ba),
                        Key::at(dur * 0.75).xy(*x - 2.0, *y).alpha(ba),
                        Key::at(dur).xy(*x, *y).alpha(ba),
                    ],
                )?;
            }
            7 => {
                let rz = (n as f64 - 2.0) * 6.0;
                ctx.set_def(cid, "rotateZ", Value::Number(rz))?;
                ctx.animate(
                    cid,
                    &[
                        Key::at(0.0).xy(*x, *y).rz(rz).alpha(0.0),
                        Key::at(delay.max(1.0)).xy(*x, *y).rz(rz).alpha(0.0),
                        Key::at(delay + dur * 0.65).xy(*x, *y).rz(0.0).alpha(ba),
                    ],
                )?;
            }
            8 => {
                // A shallow arc for the vertical column.
                let span = 0.9;
                let theta = -span / 2.0 + span * n as f64 / handles.len().max(1) as f64;
                let ax = bx + theta.sin() * 14.0 * i;
                let ay = by + (1.0 - theta.cos()) * 14.0 * i * ctx.aspect();
                ctx.animate(
                    cid,
                    &[
                        Key::at(0.0).xy(ax, ay).alpha(0.0),
                        Key::at(delay.max(1.0)).xy(ax, ay).alpha(0.0),
                        Key::at(delay + dur * 0.75).xy(ax, ay).alpha(ba),
                    ],
                )?;
            }
            13 => {
                ctx.set_def(cid, "fontFamily", Value::Str("Noto Serif CJK SC".to_string()))?;
                ctx.animate(
                    cid,
                    &[
                        Key::at(0.0).xy(*x, *y).alpha(0.0),
                        Key::at(delay.max(1.0)).xy(*x, *y).alpha(0.0),
                        Key::at(delay + dur * 0.8).xy(*x, *y).alpha(ba),
                    ],
                )?;
            }
            14 => {
                let glow = ctx.add_text("○", *x, *y, size * 1.8, rainbow(0.12), 0.0, &font);
                ctx.animate(
                    &glow,
                    &[
                        Key::at(0.0).xy(*x, *y).alpha(0.0),
                        Key::at(delay.max(1.0)).xy(*x, *y).alpha(0.0),
                        Key::at(delay + dur * 0.5).xy(*x, *y).alpha(0.22),
                        Key::at(dur).xy(*x, *y).alpha(0.0),
                    ],
                )?;
                ctx.animate(
                    cid,
                    &[
                        Key::at(0.0).xy(*x, *y).alpha(0.0),
                        Key::at(delay.max(1.0)).xy(*x, *y).alpha(0.0),
                        Key::at(delay + dur * 0.7).xy(*x, *y).alpha(ba),
                    ],
                )?;
            }
            _ => {
                ctx.animate(
                    cid,
                    &[
                        Key::at(0.0).xy(*x, *y).alpha(0.0),
                        Key::at(delay.max(1.0)).xy(*x, *y).alpha(0.0),
                        Key::at(delay + dur * 0.7).xy(*x, *y).alpha(ba),
                    ],
                )?;
            }
        }
    }
    if variant == 12 {
        let seal = ctx.add_text("▣", bx, by, size * 4.2, 0xC0392B, 0.0, &font);
        ctx.animate(
            &seal,
            &[
                Key::at(0.0).alpha(0.0),
                Key::at(dur * 0.15).alpha(0.18),
                Key::at(dur * 0.85).alpha(0.18),
                Key::at(dur).alpha(0.0),
            ],
        )?;
    }
    if variant == 15 {
        let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
        return vertical(ctx, pick);
    }
    Ok(())
}

fn arc(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, size, ba) = (ctx.base_x, ctx.base_y, ctx.base_size, ctx.base_alpha);
    let chars = ctx.text_chars();
    if chars.is_empty() {
        return Err(Error::at("弧形预设需要选中带文字的对象", 0, 0));
    }
    let font = ctx.base_font.clone();
    let color = ctx.base_color;
    ctx.set_base_alpha(0.0)?;
    ctx.replace_chains(Vec::new());
    let n = chars.len().max(2);
    let (radius, start, span, cx, cy) = match variant {
        1 => (22.0 * i, -std::f64::consts::PI * 0.85, std::f64::consts::PI * 0.7, bx, by + 12.0),
        2 => (22.0 * i, std::f64::consts::PI * 0.15, std::f64::consts::PI * 0.7, bx, by - 12.0),
        3 => (22.0 * i, std::f64::consts::PI * 0.55, std::f64::consts::PI * 0.7, bx + 12.0, by),
        4 => (22.0 * i, -std::f64::consts::PI * 0.45, std::f64::consts::PI * 0.7, bx - 12.0, by),
        5 => (20.0 * i, -std::f64::consts::PI * 0.9, std::f64::consts::PI * 0.9, bx, by),
        6 => (20.0 * i, 0.0, std::f64::consts::TAU, bx, by),
        7 => (24.0 * i, -std::f64::consts::PI * 0.7, std::f64::consts::PI * 1.4, bx, by),
        8 => (26.0 * i, -std::f64::consts::PI * 0.85, std::f64::consts::PI * 0.85, bx, by + 10.0),
        9 => (24.0 * i, -std::f64::consts::PI * 0.95, std::f64::consts::PI * 1.1, bx, by + 8.0),
        10 => (18.0 * i, 0.0, std::f64::consts::TAU, bx, by),
        11 => (20.0 * i, -0.6, 1.2, bx, by + 8.0),
        12 => (18.0 * i, -std::f64::consts::PI, std::f64::consts::PI * 1.6, bx, by),
        13 => (22.0 * i, -std::f64::consts::PI * 0.8, std::f64::consts::PI * 1.6, bx, by),
        14 => (18.0 * i, -std::f64::consts::PI * 0.5, std::f64::consts::PI * 1.2, bx, by),
        _ => {
            let pick = (ctx.rand() * 13.0).floor() as u8 + 1;
            return arc(ctx, pick);
        }
    };
    for (idx, ch) in chars.into_iter().enumerate() {
        let t = idx as f64 / (n - 1) as f64;
        let angle = start + span * t;
        let x = cx + angle.cos() * radius;
        let y = cy + angle.sin() * radius * ctx.aspect();
        let rz = angle.to_degrees() + 90.0;
        let cid = ctx.add_text(&ch.to_string(), x, y, size, color, 0.0, &font);
        ctx.set_def(&cid, "rotateZ", Value::Number(rz))?;
        let delay = idx as f64 * p.stagger_ms * 0.5;
        let mut keys = vec![
            Key::at(0.0).xy(x, y).rz(rz).alpha(0.0),
            Key::at(delay.max(1.0)).xy(x, y).rz(rz).alpha(0.0),
            Key::at(delay + dur * 0.8).xy(x, y).rz(rz).alpha(ba),
        ];
        if variant == 12 {
            keys.push(Key::at(dur * 0.5).xy(x, y).rz(rz + 8.0).alpha(ba));
            keys.push(Key::at(dur).xy(x, y).rz(rz).alpha(ba));
        }
        ctx.animate(&cid, &keys)?;
    }
    Ok(())
}

fn scatter(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, size, ba) = (ctx.base_x, ctx.base_y, ctx.base_size, ctx.base_alpha);
    let chars = ctx.text_chars();
    let font = ctx.base_font.clone();
    let color = ctx.base_color;
    if chars.is_empty() {
        return Err(Error::at("散点预设需要选中带文字的对象", 0, 0));
    }
    ctx.set_base_alpha(0.0)?;
    ctx.replace_chains(Vec::new());
    let centers: Vec<(f64, f64)> = chars
        .iter()
        .enumerate()
        .map(|(n, _)| {
            let angle = std::f64::consts::TAU * n as f64 / chars.len().max(1) as f64;
            let radius = match variant {
                2 | 3 => 24.0 * i,
                4 => 10.0 * i,
                5 => 18.0 * i,
                6..=8 => 32.0 * i,
                14 => 16.0 * i,
                _ => 26.0 * i,
            };
            let jitter = 0.75 + ctx.rand() * 0.5;
            (
                bx + angle.cos() * radius * jitter,
                by + angle.sin() * radius * jitter * ctx.aspect(),
            )
        })
        .collect();
    for (n, ch) in chars.into_iter().enumerate() {
        let (tx, ty) = centers[n];
        let start = match variant {
            3 => (bx, by),
            6 => (tx, by - 38.0),
            7 => (tx, by - 30.0),
            8 => (tx, by - 34.0),
            9 => (tx, by + 10.0),
            10 => (tx, by + 26.0),
            11 => (tx, ty),
            12 => (bx, by),
            13 => {
                let cols = 6.0;
                (bx - 20.0 + (n as f64 % cols) * 7.0, by - 12.0 + (n as f64 / cols).floor() * 6.0)
            }
            14 => (bx, by),
            _ => (bx + ctx.rand_signed() * 30.0, by + ctx.rand_signed() * 20.0),
        };
        let cid = ctx.add_text(&ch.to_string(), start.0, start.1, size, color, 0.0, &font);
        let delay = n as f64 * p.stagger_ms * 0.55;
        let mut keys = vec![Key::at(0.0).xy(start.0, start.1).alpha(0.0)];
        if variant == 3 {
            keys.push(Key::at(dur * 0.55).xy(tx, ty).alpha(ba));
            keys.push(Key::at(dur).xy(tx, ty).alpha(ba));
        } else if variant == 4 {
            keys.push(Key::at(delay.max(1.0)).xy(start.0, start.1).alpha(0.0));
            for k in 1..=8 {
                let t = k as f64 / 8.0;
                let angle = std::f64::consts::TAU * t;
                keys.push(
                    Key::at(delay + dur * t)
                        .xy(tx + angle.cos() * 3.0, ty + angle.sin() * 3.0 * ctx.aspect())
                        .alpha(ba),
                );
            }
        } else if (6..=8).contains(&variant) {
            keys.push(Key::at(delay.max(1.0)).xy(start.0, start.1).alpha(0.0));
            keys.push(Key::at(delay + dur * 0.75).xy(tx, ty).alpha(ba));
            keys.push(Key::at(dur).xy(tx, ty + 4.0).alpha(0.0));
        } else {
            keys.push(Key::at(delay.max(1.0)).xy(start.0, start.1).alpha(0.0));
            keys.push(Key::at(delay + dur * 0.7).xy(tx, ty).alpha(ba));
            keys.push(Key::at(dur).xy(tx, ty).alpha(ba));
        }
        ctx.animate(&cid, &keys)?;
    }
    if variant == 15 {
        let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
        return scatter(ctx, pick);
    }
    Ok(())
}

fn outline(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, bz, ba) = (ctx.base_x, ctx.base_y, ctx.base_rz, ctx.base_alpha);
    let id = ctx.id.clone();
    ctx.prepare_selected(bx, by, bz, ba, ctx.base_size)?;
    let count = match variant {
        1 => 8,
        2 => 2,
        3 => 3,
        4 => 6,
        12 => 10,
        _ => p.count.clamp(2, 12),
    };
    for n in 0..count {
        let angle = std::f64::consts::TAU * n as f64 / count as f64;
        let radius = match variant {
            1 => 0.9,
            2 => 1.8,
            3 => 2.6,
            4 => 2.2,
            5 => 3.0,
            6 => 4.0,
            7 => 2.0,
            8 => 2.6,
            9 => 1.4,
            10 => 2.8,
            11 => 3.2,
            12 => n as f64 * 0.9,
            13 => 2.4,
            _ => 2.0,
        } * i;
        let dx = angle.cos() * radius;
        let dy = angle.sin() * radius * ctx.aspect();
        let cid = ctx.clone_visual(&id, dx, dy)?;
        let color = match variant {
            4 => rainbow(n as f64 / count.max(1) as f64),
            8 => lerp_color(ctx.base_color, rainbow(0.55), n as f64 / count.max(1) as f64),
            9 => 0x39FF14,
            10 => 0xF6C453,
            11 => 0x2B2B2B,
            12 => if n % 2 == 0 { 0xFF2E63 } else { 0x3BC9FF },
            _ => ctx.base_color,
        };
        ctx.set_def(&cid, "color", Value::Hex(color))?;
        let alpha = if variant == 2 { 0.38 } else { (0.55 - n as f64 * 0.03).max(0.12) };
        ctx.set_def(&cid, "alpha", Value::Number(alpha))?;
        let mut keys = vec![
            Key::at(0.0).xy(bx + dx, by + dy).alpha(alpha),
            Key::at(dur * 0.7).xy(bx + dx * 1.05, by + dy * 1.05).alpha(alpha * 0.8),
            Key::at(dur).xy(bx + dx, by + dy).alpha(alpha),
        ];
        if variant == 12 {
            keys = vec![
                Key::at(0.0).xy(bx + dx, by + dy).alpha(alpha),
                Key::at(dur * 0.2).xy(bx + dx * 1.8, by + dy * 0.4).alpha(alpha * 0.4),
                Key::at(dur * 0.35).xy(bx + dx, by + dy).alpha(alpha),
            ];
        }
        ctx.animate(&cid, &keys)?;
    }
    if variant == 13 {
        // 3D-ish stack: vertical offsets with decreasing alpha.
        for n in 0..4 {
            let cid = ctx.clone_visual(&id, n as f64 * 0.8, n as f64 * 1.2)?;
            ctx.set_def(&cid, "alpha", Value::Number(0.35 - n as f64 * 0.06))?;
        }
    }
    if variant == 15 {
        let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
        return outline(ctx, pick);
    }
    Ok(())
}

fn halo(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, ba) = (ctx.base_x, ctx.base_y, ctx.base_alpha);
    let color = ctx.base_color;
    let font = ctx.base_font.clone();
    let base_r = (4.0 + ctx.base_size * 1.8).max(6.0) * i;
    let count = match variant {
        2 => 2,
        3 => 3,
        7 => 3,
        11 => 6,
        12 => 5,
        _ => 1,
    };
    for n in 0..count {
        let radius = base_r + n as f64 * 4.2;
        let ring_color = if variant == 7 || variant == 11 {
            rainbow(n as f64 / count.max(1) as f64)
        } else if variant == 9 {
            0xFFE6A8
        } else {
            color
        };
        let alpha = if variant == 8 { 0.14 } else { (0.38 - n as f64 * 0.04).max(0.12) };
        let rid = ctx.add_ring(bx, by, radius, ring_color, alpha);
        let mut keys = vec![
            Key::at(0.0).alpha(alpha),
            Key::at(dur * 0.5).alpha(alpha * 0.55),
            Key::at(dur).alpha(alpha),
        ];
        if variant == 4 || variant == 12 {
            keys = vec![
                Key::at(0.0).alpha(0.0),
                Key::at(dur * 0.2 + n as f64 * 80.0).alpha(alpha * 1.5),
                Key::at(dur * 0.7).alpha(alpha * 0.3),
                Key::at(dur).alpha(0.0),
            ];
        } else if variant == 6 {
            keys = vec![
                Key::at(0.0).alpha(0.0),
                Key::at(dur * 0.15 + n as f64 * 90.0).alpha(alpha * 1.4),
                Key::at(dur * 0.85).alpha(0.0),
            ];
        }
        if variant == 5 {
            ctx.set_def(&rid, "rotateZ", Value::Number(0.0))?;
            keys = vec![
                Key::at(0.0).rz(0.0).alpha(alpha),
                Key::at(dur).rz(360.0 * i).alpha(alpha),
            ];
        }
        ctx.animate(&rid, &keys)?;
    }
    if variant == 9 || variant == 10 {
        let dots = if variant == 9 { 12 } else { 7 };
        for n in 0..dots {
            let angle = std::f64::consts::TAU * n as f64 / dots as f64;
            let r = base_r + 1.2;
            let x = bx + angle.cos() * r;
            let y = by + angle.sin() * r * ctx.aspect();
            let sid = ctx.add_text("✦", x, y, ctx.base_size * 0.55, 0xFFE6A8, 0.0, &font);
            ctx.animate(
                &sid,
                &[
                    Key::at(0.0).xy(x, y).alpha(0.0),
                    Key::at(dur * 0.3 + n as f64 * 30.0).xy(x, y).alpha(0.9),
                    Key::at(dur).xy(x, y).alpha(0.0),
                ],
            )?;
        }
    }
    if variant == 14 {
        for n in 0..MATH_RAYS {
            let angle = std::f64::consts::TAU * n as f64 / MATH_RAYS as f64;
            let x = bx + angle.cos() * base_r * 1.4;
            let y = by + angle.sin() * base_r * 1.4 * ctx.aspect();
            let rid = ctx.add_text("─", x, y, ctx.base_size * 0.7, 0xFFD27A, 0.0, &font);
            ctx.set_def(&rid, "rotateZ", Value::Number(angle.to_degrees()))?;
            ctx.animate(
                &rid,
                &[
                    Key::at(0.0).alpha(0.0),
                    Key::at(dur * 0.25 + n as f64 * 12.0).alpha(0.55),
                    Key::at(dur).alpha(0.0),
                ],
            )?;
        }
    }
    if variant == 15 {
        let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
        return halo(ctx, pick);
    }
    let _ = ba;
    Ok(())
}

const MATH_RAYS: usize = 24;

fn spark(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, ba, size) = (ctx.base_x, ctx.base_y, ctx.base_alpha, ctx.base_size);
    let font = ctx.base_font.clone();
    let count = p.count.clamp(6, 28);
    for n in 0..count {
        let angle = std::f64::consts::TAU * n as f64 / count as f64 + ctx.rand() * 0.4;
        let radius = (6.0 + ctx.rand() * 18.0) * i;
        let sx = bx + angle.cos() * radius;
        let sy = by + angle.sin() * radius * ctx.aspect();
        let glyph = match variant {
            1 | 4 => "✦",
            2 | 8 => "✧",
            3 | 5 => "·",
            6 => "✺",
            7 => "·",
            9 => "✧",
            10 => "·",
            11 => "•",
            12 => "✺",
            13 => "✦",
            14 => "·",
            _ => "✦",
        };
        let col = match variant {
            6 => rainbow(n as f64 / count as f64),
            7 => 0xBFE8FF,
            8 => 0xFFD27A,
            9 => 0xFFF2B0,
            13 => rainbow(n as f64 / count as f64 + 0.2),
            _ => ctx.base_color,
        };
        let sid = ctx.add_text(glyph, sx, sy, (size * 0.55).max(1.0), col, 0.0, &font);
        let delay = n as f64 * p.stagger_ms * 0.35;
        let mut keys = vec![
            Key::at(0.0).xy(sx, sy).alpha(0.0),
            Key::at(delay.max(1.0)).xy(sx, sy).alpha(0.0),
            Key::at(delay + dur * 0.45).xy(sx, sy).alpha(0.95),
            Key::at(dur).xy(sx, sy).alpha(0.0),
        ];
        match variant {
            2 | 4 => {
                let tx = sx + 18.0 * i;
                let ty = sy + 12.0 * i;
                keys = vec![
                    Key::at(0.0).xy(sx, sy).alpha(0.0),
                    Key::at(dur * 0.25).xy(sx, sy).alpha(0.95),
                    Key::at(dur).xy(tx, ty).alpha(0.0),
                ];
            }
            3 => {
                keys = vec![
                    Key::at(0.0).xy(sx, sy).alpha(0.0),
                    Key::at(dur * 0.4).xy(sx + 2.0, sy - 4.0).alpha(0.85),
                    Key::at(dur).xy(sx - 2.0, sy + 2.0).alpha(0.0),
                ];
            }
            5 => {
                for k in 1..=6 {
                    let t = k as f64 / 6.0;
                    let a = angle + t * 1.2;
                    let r = radius * (1.0 - t * 0.3);
                    keys.push(
                        Key::at(dur * t)
                            .xy(bx + a.cos() * r, by + a.sin() * r * ctx.aspect())
                            .alpha(0.8 * (1.0 - t)),
                    );
                }
            }
            8 => {
                let tx = bx + angle.cos() * (radius + 14.0);
                let ty = by + angle.sin() * (radius + 14.0) * ctx.aspect();
                keys = vec![
                    Key::at(0.0).xy(sx, sy).alpha(0.0),
                    Key::at(dur * 0.2).xy(sx, sy).alpha(1.0),
                    Key::at(dur).xy(tx, ty).alpha(0.0),
                ];
            }
            10 => {
                keys = vec![
                    Key::at(0.0).xy(sx, sy).alpha(0.0),
                    Key::at(dur * 0.3).xy(sx, sy).alpha(0.7),
                    Key::at(dur * 0.45).xy(sx, sy).alpha(0.15),
                    Key::at(dur * 0.65).xy(sx, sy).alpha(0.8),
                    Key::at(dur).xy(sx, sy).alpha(0.0),
                ];
            }
            12 => {
                let tx = bx + angle.cos() * (radius + 24.0);
                let ty = by + angle.sin() * (radius + 24.0) * ctx.aspect();
                keys = vec![
                    Key::at(0.0).xy(sx, sy).alpha(0.0),
                    Key::at(dur * 0.4).xy(tx, ty).alpha(0.6),
                    Key::at(dur).xy(tx * 1.05, ty * 1.05).alpha(0.0),
                ];
            }
            _ => {}
        }
        ctx.animate(&sid, &keys)?;
    }
    let _ = ba;
    if variant == 15 {
        let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
        return spark(ctx, pick);
    }
    Ok(())
}

fn particles(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let font = ctx.base_font.clone();
    let count = p.count.clamp(12, 34);
    for n in 0..count {
        let u = n as f64 / count as f64;
        let (glyph, col, size, sx, sy, vx, vy, sway) = match variant {
            1 => ("❅", 0xE8F4FF, 2.2, ctx.rand() * 100.0, -8.0 - ctx.rand() * 20.0, ctx.rand_signed() * 2.0, 18.0 + ctx.rand() * 14.0, 4.0),
            2 => ("│", 0xBFD8FF, 1.4, ctx.rand() * 100.0, -8.0, 1.0, 34.0, 0.8),
            3 => ("❀", 0xFFC6DE, 2.4, ctx.rand() * 100.0, -6.0, ctx.rand_signed() * 3.0, 12.0 + ctx.rand() * 8.0, 6.0),
            4 => ("❁", 0xD89A5C, 2.6, ctx.rand() * 100.0, -6.0, ctx.rand_signed() * 4.0, 10.0 + ctx.rand() * 8.0, 8.0),
            5 => ("○", 0xBFE8FF, 2.2, ctx.rand() * 100.0, 108.0, ctx.rand_signed() * 2.0, -10.0 - ctx.rand() * 8.0, 3.0),
            6 => ("▪", rainbow(u), 2.0, ctx.rand() * 100.0, -6.0, ctx.rand_signed() * 4.0, 14.0 + ctx.rand() * 10.0, 5.0),
            7 => ("·", 0x9A9A9A, 1.8, ctx.rand() * 100.0, 108.0, ctx.rand_signed() * 2.0, -8.0 - ctx.rand() * 6.0, 2.0),
            8 => ("✿", 0xFFE6A8, 2.0, ctx.rand() * 100.0, -6.0, ctx.rand_signed() * 3.0, 9.0 + ctx.rand() * 6.0, 5.0),
            9 => ("✦", 0xFFF2B0, 1.8, ctx.rand() * 100.0, ctx.rand() * 100.0, ctx.rand_signed() * 2.0, ctx.rand_signed() * 2.0, 1.5),
            10 => ("✧", 0xE8D8FF, 2.2, ctx.rand() * 100.0, -6.0, ctx.rand_signed() * 5.0, 8.0 + ctx.rand() * 6.0, 9.0),
            11 => ("•", 0xF6E27A, 1.6, ctx.rand() * 100.0, ctx.rand() * 100.0, ctx.rand_signed() * 3.0, ctx.rand_signed() * 2.0, 3.0),
            12 => ("✺", 0xFFB86A, 1.8, ctx.rand() * 100.0, -4.0, ctx.rand_signed() * 4.0, 22.0 + ctx.rand() * 12.0, 2.0),
            13 => ("·", 0xC8D8FF, 1.2, ctx.rand() * 100.0, ctx.rand() * 100.0, ctx.rand_signed() * 1.2, ctx.rand_signed() * 1.2, 1.0),
            14 => ("○", rainbow(u), 2.0, ctx.rand() * 100.0, 108.0, ctx.rand_signed() * 3.0, -12.0 - ctx.rand() * 10.0, 4.0),
            _ => {
                let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
                return particles(ctx, pick);
            }
        };
        let size = size * i.max(0.7);
        let sid = ctx.add_text(glyph, sx, sy, size, col, 0.7, &font);
        let drift = ctx.rand_signed() * sway;
        let mut keys = Vec::new();
        for k in 0..=6 {
            let t = k as f64 / 6.0;
            let x = sx + vx * t * 6.0 + (t * std::f64::consts::TAU * 1.5).sin() * drift;
            let y = sy + vy * t * 6.0;
            keys.push(Key::at(dur * t).xy(x, y).alpha(if k == 6 { 0.0 } else { 0.75 }));
        }
        ctx.animate(&sid, &keys)?;
    }
    Ok(())
}

fn ripple(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by) = (ctx.base_x, ctx.base_y);
    let color = ctx.base_color;
    let count = match variant {
        1 => 3,
        2 => 4,
        3 => 5,
        4 => 6,
        5 => 4,
        6 => 5,
        7 => 4,
        8 => 4,
        9 => 5,
        10 => 6,
        11 => 6,
        12 => 5,
        13 => 4,
        14 => 7,
        _ => {
            let pick = (ctx.rand() * 13.0).floor() as u8 + 1;
            return ripple(ctx, pick);
        }
    };
    for n in 0..count {
        let radius = (6.0 + n as f64 * 4.5) * i;
        let col = match variant {
            11 => rainbow(n as f64 / count as f64),
            9 => 0xFFD27A,
            _ => color,
        };
        let rid = ctx.add_ring(bx, by, radius, col, 0.0);
        let delay = n as f64 * (dur * 0.12);
        ctx.animate(
            &rid,
            &[
                Key::at(0.0).alpha(0.0),
                Key::at(delay.max(1.0)).alpha(0.0),
                Key::at(delay + dur * 0.25).alpha(0.55),
                Key::at(delay + dur * 0.75).alpha(0.15),
                Key::at(dur).alpha(0.0),
            ],
        )?;
    }
    Ok(())
}

fn transition(ctx: &mut Ctx, variant: u8) -> Result<()> {
    let p = ctx.p();
    let dur = p.duration_ms;
    let i = p.intensity;
    let (bx, by, bz, ba, size) = (ctx.base_x, ctx.base_y, ctx.base_rz, ctx.base_alpha, ctx.base_size);
    let id = ctx.id.clone();
    let old = ctx.clone_visual(&id, 0.0, 0.0)?;
    ctx.set_def(&old, "alpha", Value::Number(ba))?;
    ctx.set_def(&id, "alpha", Value::Number(0.0))?;
    match variant {
        1 | 13 => {
            ctx.animate(
                &old,
                &[
                    Key::at(0.0).xy(bx, by).alpha(ba),
                    Key::at(dur).xy(bx, by).alpha(0.0),
                ],
            )?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).alpha(0.0),
                    Key::at(dur).xy(bx, by).alpha(ba),
                ],
            )?;
        }
        2..=5 => {
            let (dx, dy) = match variant {
                2 => (-48.0 * i, 0.0),
                3 => (48.0 * i, 0.0),
                4 => (0.0, -36.0 * i),
                _ => (0.0, 36.0 * i),
            };
            ctx.animate(
                &old,
                &[
                    Key::at(0.0).xy(bx, by).alpha(ba),
                    Key::at(dur).xy(bx + dx, by + dy).alpha(0.0),
                ],
            )?;
            ctx.set_def(&id, "x", Value::Percent(bx - dx))?;
            ctx.set_def(&id, "y", Value::Percent(by - dy))?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx - dx, by - dy).alpha(0.0),
                    Key::at(dur).xy(bx, by).alpha(ba),
                ],
            )?;
        }
        6 => {
            ctx.animate(
                &old,
                &[
                    Key::at(0.0).xy(bx, by).alpha(ba).font(size),
                    Key::at(dur * 0.8).xy(bx, by).alpha(0.0).font(size * 1.8),
                ],
            )?;
            ctx.set_def(&id, "fontSize", Value::Percent(size * 0.3))?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).alpha(0.0).font(size * 0.3),
                    Key::at(dur * 0.7).xy(bx, by).alpha(ba).font(size),
                    Key::at(dur).xy(bx, by).alpha(ba).font(size),
                ],
            )?;
        }
        7 => {
            ctx.animate(
                &old,
                &[
                    Key::at(0.0).xy(bx, by).rz(bz).alpha(ba),
                    Key::at(dur).xy(bx, by).rz(bz + 180.0).alpha(0.0),
                ],
            )?;
            ctx.set_def(&id, "rotateZ", Value::Number(bz - 180.0))?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).rz(bz - 180.0).alpha(0.0),
                    Key::at(dur).xy(bx, by).rz(bz).alpha(ba),
                ],
            )?;
        }
        8 => {
            ctx.animate(
                &old,
                &[
                    Key::at(0.0).xy(bx, by).alpha(ba),
                    Key::at(dur * 0.5).xy(bx - 20.0, by).alpha(0.0),
                ],
            )?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx + 20.0, by).alpha(0.0),
                    Key::at(dur * 0.5).xy(bx, by).alpha(ba),
                    Key::at(dur).xy(bx, by).alpha(ba),
                ],
            )?;
        }
        9 => {
            for n in 0..6 {
                let cid = ctx.clone_visual(&id, 0.0, 0.0)?;
                let dx = (n as f64 - 2.5) * 4.0;
                ctx.set_def(&cid, "alpha", Value::Number(ba * 0.5))?;
                ctx.animate(
                    &cid,
                    &[
                        Key::at(0.0).xy(bx, by).alpha(ba * 0.5),
                        Key::at(dur * (0.3 + n as f64 * 0.05)).xy(bx + dx, by + 2.0).alpha(0.0),
                    ],
                )?;
            }
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).alpha(0.0),
                    Key::at(dur * 0.8).xy(bx, by).alpha(ba),
                ],
            )?;
        }
        10 => {
            ctx.animate(
                &old,
                &[
                    Key::at(0.0).xy(bx, by).alpha(ba),
                    Key::at(dur * 0.5).xy(bx, by).alpha(0.0),
                ],
            )?;
            let flash = ctx.add_text("▮", bx, by, size * 6.0, 0xFFFFFF, 0.0, &ctx.base_font.clone());
            ctx.animate(
                &flash,
                &[
                    Key::at(0.0).alpha(0.0),
                    Key::at(dur * 0.2).alpha(0.8),
                    Key::at(dur * 0.55).alpha(0.0),
                ],
            )?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).alpha(0.0),
                    Key::at(dur * 0.55).xy(bx, by).alpha(ba),
                ],
            )?;
        }
        11 => {
            let top = ctx.clone_visual(&id, 0.0, -1.8)?;
            let bottom = ctx.clone_visual(&id, 0.0, 1.8)?;
            ctx.set_def(&top, "alpha", Value::Number(ba))?;
            ctx.set_def(&bottom, "alpha", Value::Number(ba))?;
            ctx.animate(
                &top,
                &[
                    Key::at(0.0).xy(bx, by - 1.8).alpha(ba),
                    Key::at(dur).xy(bx, by - 14.0).alpha(0.0),
                ],
            )?;
            ctx.animate(
                &bottom,
                &[
                    Key::at(0.0).xy(bx, by + 1.8).alpha(ba),
                    Key::at(dur).xy(bx, by + 14.0).alpha(0.0),
                ],
            )?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).alpha(0.0),
                    Key::at(dur * 0.7).xy(bx, by).alpha(ba),
                ],
            )?;
        }
        12 => {
            for n in 0..12 {
                let angle = std::f64::consts::TAU * n as f64 / 12.0;
                let cid = ctx.clone_visual(&id, 0.0, 0.0)?;
                ctx.set_def(&cid, "alpha", Value::Number(ba * 0.35))?;
                ctx.animate(
                    &cid,
                    &[
                        Key::at(0.0).xy(bx, by).alpha(ba * 0.35),
                        Key::at(dur * 0.8).xy(bx + angle.cos() * 30.0, by + angle.sin() * 20.0 * ctx.aspect()).alpha(0.0),
                    ],
                )?;
            }
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).alpha(0.0),
                    Key::at(dur).xy(bx, by).alpha(ba),
                ],
            )?;
        }
        14 => {
            let keys = sample_curve(ctx, 20, |t, c| {
                let angle = std::f64::consts::TAU * t;
                let r = 22.0 * (1.0 - t);
                (
                    c.base_x + angle.cos() * r,
                    c.base_y + angle.sin() * r * c.aspect(),
                    c.base_rz + 180.0 * t,
                )
            });
            ctx.animate(&old, &keys)?;
            ctx.animate(
                &id,
                &[
                    Key::at(0.0).xy(bx, by).alpha(0.0),
                    Key::at(dur).xy(bx, by).alpha(ba),
                ],
            )?;
        }
        _ => {
            let pick = (ctx.rand() * 14.0).floor() as u8 + 1;
            return transition(ctx, pick);
        }
    }
    Ok(())
}

fn rainbow(t: f64) -> u32 {
    let h = (t.rem_euclid(1.0)) * 360.0;
    let s = 0.72;
    let v = 0.95;
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let to = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    (to(r) << 16) | (to(g) << 8) | to(b)
}

fn lerp_color(a: u32, b: u32, t: f64) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |sa: u32, sb: u32| {
        let va = (sa & 0xFF) as f64;
        let vb = (sb & 0xFF) as f64;
        (va + (vb - va) * t).round().clamp(0.0, 255.0) as u32
    };
    (mix(a >> 16, b >> 16) << 16) | (mix(a >> 8, b >> 8) << 8) | mix(a, b)
}
