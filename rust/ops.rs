//! Direct editing operations on the parsed BAS [`Script`] model.
//!
//! Everything here works on `ast::Script`: there is no second document model.
//! Mutating helpers write the updated source size through
//! [`crate::serialize::refresh_source_bytes`] before returning.

use crate::ast::{Chain, Def, DefKind, Script, Segment};
use crate::error::{Error, Result};
use crate::serialize;
use crate::timeline::Compiled;
use crate::value::{Attrs, Value};

/// A single object lifetime row for an editor timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub name: String,
    pub start_ms: f64,
    pub end_ms: f64,
    pub kind: DefKind,
}

/// Screen-space bounds used by editor selection and hit testing.
///
/// `x`/`y` are the unrotated top-left corner after anchor and scale handling;
/// `rotation_deg` is applied around the box center by [`hit_test`].
#[derive(Clone, Debug, PartialEq)]
pub struct ElementBox {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation_deg: f64,
    pub alpha: f64,
}

fn missing(id: &str) -> Error {
    Error::at(format!("object `{id}` not found"), 0, 0)
}

fn def_mut<'a>(script: &'a mut Script, id: &str) -> Result<&'a mut Def> {
    script
        .defs
        .iter_mut()
        .find(|d| d.name == id)
        .ok_or_else(|| missing(id))
}

fn require_finite(value: f64, what: &str) -> Result<()> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(Error::at(format!("{what} must be finite"), 0, 0))
    }
}

fn unique_copy_name(script: &Script, id: &str) -> String {
    let mut n = 0usize;
    loop {
        let candidate = if n == 0 {
            format!("{id}_copy")
        } else {
            format!("{id}_copy{}", n + 1)
        };
        if script.def(&candidate).is_none() {
            return candidate;
        }
        n += 1;
    }
}

fn offset_coord(attrs: &mut Attrs, key: &str, delta: f64) {
    let Some(value) = attrs.get(key).cloned() else {
        return;
    };
    match value {
        // Percentage coordinates stay percentages and are clamped to the
        // canonical 0..100 range.
        Value::Percent(v) => {
            attrs.insert(key, Value::Percent((v + delta).clamp(0.0, 100.0)));
        }
        // Numbers are pixel offsets in BAS. The same numeric delta is used,
        // but pixel coordinates are deliberately not clamped to 100.
        Value::Number(v) => {
            attrs.insert(key, Value::Number(v + delta));
        }
        _ => {}
    }
}

fn duration_attr(def: &Def) -> Option<f64> {
    match def.attrs.get("duration") {
        Some(Value::Time(v)) | Some(Value::Number(v)) if v.is_finite() => Some(*v),
        _ => None,
    }
}

fn chain_duration(script: &Script, target: &str) -> f64 {
    script
        .chains
        .iter()
        .filter(|chain| chain.target == target)
        .map(|chain| {
            chain
                .segments
                .iter()
                .map(|s| s.duration_ms.max(0.0))
                .sum::<f64>()
        })
        .fold(0.0, f64::max)
}

/// Lifetime used by the compiler when `duration` is absent.
fn object_lifetime(script: &Script, id: &str) -> Result<f64> {
    let def = script.def(id).ok_or_else(|| missing(id))?;
    if let Some(duration) = duration_attr(def) {
        if duration > 0.0 {
            return Ok(duration);
        }
    }
    let chain = chain_duration(script, id);
    Ok(if chain > 0.0 { chain } else { 4000.0 })
}

fn duration_from_base(base_lifetime: f64, delay: f64) -> Value {
    Value::Time(base_lifetime + delay)
}

/// Deep-copy one object and every `set` chain that targets it.
///
/// ```text
/// duplicate_element(script, "hero", 5.0, -2.0)
/// ```
///
/// `dx_pct`/`dy_pct` have deliberately dual semantics, matching how BAS
/// stores coordinates: `Percent` values receive a percentage-point delta,
/// while plain `Number` values receive a pixel delta. Percent coordinates are
/// clamped to 0..100; pixel coordinates are not.
///
/// The duplicate keeps the original `parent` attribute but child objects are
/// not duplicated. Returns the generated unique id (`id_copy`, `id_copy2`,
/// ...).
pub fn duplicate_element(
    script: &mut Script,
    id: &str,
    dx_pct: f64,
    dy_pct: f64,
) -> Result<String> {
    require_finite(dx_pct, "dx_pct")?;
    require_finite(dy_pct, "dy_pct")?;
    let index = script.def_index(id).ok_or_else(|| missing(id))?;
    let new_id = unique_copy_name(script, id);

    // Deep clone: Attrs and all nested Value data are owned.
    let mut def = script.defs[index].clone();
    def.name = new_id.clone();
    offset_coord(&mut def.attrs, "x", dx_pct);
    offset_coord(&mut def.attrs, "y", dy_pct);

    let mut chains = Vec::new();
    for chain in &script.chains {
        if chain.target == id {
            let mut clone = chain.clone();
            clone.target = new_id.clone();
            chains.push(clone);
        }
    }

    script.defs.push(def);
    script.chains.extend(chains);
    serialize::refresh_source_bytes(script);
    Ok(new_id)
}

/// Create `count` staggered deep copies of an object.
///
/// Copy `i` (zero based) is offset by `i * step_x` / `i * step_y` and, when
/// `i * stagger_ms > 0`, gets a leading pure `alpha = 0` hold segment followed
/// by the original chains. The base alpha is set to zero and the object
/// `duration` is extended by the delay, so the delay survives even when the
/// script is published to the browser (where there is no separate `start`
/// property). `stagger_ms == 0` leaves both alpha and duration untouched.
pub fn batch_clone_element(
    script: &mut Script,
    id: &str,
    count: usize,
    step_x: f64,
    step_y: f64,
    stagger_ms: f64,
) -> Result<Vec<String>> {
    if count == 0 || count > 64 {
        return Err(Error::at("clone count must be between 1 and 64", 0, 0));
    }
    require_finite(step_x, "step_x")?;
    require_finite(step_y, "step_y")?;
    require_finite(stagger_ms, "stagger_ms")?;
    if stagger_ms < 0.0 {
        return Err(Error::at("stagger_ms must be non-negative", 0, 0));
    }
    let base_lifetime = object_lifetime(script, id)?;
    let base_alpha = script
        .def(id)
        .and_then(|def| def.attrs.get_num("alpha"))
        .unwrap_or(1.0);
    let has_alpha_animation = script
        .chains
        .iter()
        .filter(|chain| chain.target == id)
        .any(|chain| chain.segments.iter().any(|seg| seg.attrs.contains("alpha")));
    let mut ids = Vec::with_capacity(count);

    for i in 0..count {
        let dx = i as f64 * step_x;
        let dy = i as f64 * step_y;
        let new_id = duplicate_element(script, id, dx, dy)?;
        let delay = i as f64 * stagger_ms;

        if delay > 0.0 {
            // The delayed copy starts transparent so the hold segment keeps
            // it hidden until its turn. The first copy has no delay and keeps
            // the original visibility.
            {
                let def = script
                    .defs
                    .iter_mut()
                    .find(|d| d.name == new_id)
                    .ok_or_else(|| missing(&new_id))?;
                def.attrs.insert("alpha", Value::Number(0.0));
                def.attrs
                    .insert("duration", duration_from_base(base_lifetime, delay));
            }

            let hold = Segment {
                attrs: Attrs::from_iter([("alpha".to_string(), Value::Number(0.0))]),
                duration_ms: delay,
            };
            // If the source has a visible base alpha but no alpha keyframes,
            // the hold segment would otherwise hide the clone forever. Restore
            // the base alpha at the end of the hold so pure-motion objects
            // still appear on their staggered turn.
            let restore = (base_alpha > 0.0 && !has_alpha_animation).then(|| Segment {
                attrs: Attrs::from_iter([("alpha".to_string(), Value::Number(base_alpha))]),
                duration_ms: 0.0,
            });
            let mut inserted = false;
            for chain in &mut script.chains {
                if chain.target == new_id {
                    chain.segments.insert(0, hold.clone());
                    if let Some(restore) = &restore {
                        chain.segments.insert(1, restore.clone());
                    }
                    inserted = true;
                }
            }
            if !inserted {
                let mut segments = vec![hold];
                if let Some(restore) = restore {
                    segments.push(restore);
                }
                script.chains.push(Chain {
                    target: new_id.clone(),
                    segments,
                });
            }
        }

        ids.push(new_id);
    }

    serialize::refresh_source_bytes(script);
    Ok(ids)
}

/// Set the object's base position as percentages, clamped to 0..100.
pub fn set_position(script: &mut Script, id: &str, x_pct: f64, y_pct: f64) -> Result<()> {
    require_finite(x_pct, "x_pct")?;
    require_finite(y_pct, "y_pct")?;
    let def = def_mut(script, id)?;
    def.attrs
        .insert("x", Value::Percent(x_pct.clamp(0.0, 100.0)));
    def.attrs
        .insert("y", Value::Percent(y_pct.clamp(0.0, 100.0)));
    serialize::refresh_source_bytes(script);
    Ok(())
}

/// Update the base content of a text or button object.
///
/// Text objects store `content`; buttons store `text`. Path objects have no
/// textual content and return an error. Animation segments are left untouched.
pub fn set_content(script: &mut Script, id: &str, content: &str) -> Result<()> {
    let def = def_mut(script, id)?;
    let key = match def.kind {
        DefKind::Text => "content",
        DefKind::Button => "text",
        DefKind::Path => {
            return Err(Error::at(
                format!("object `{id}` is a path and has no text content"),
                0,
                0,
            ));
        }
    };
    def.attrs.insert(key, Value::Str(content.to_string()));
    serialize::refresh_source_bytes(script);
    Ok(())
}

/// Set `fontSize` as a percentage, clamped to 0.5..100.
pub fn set_font_size(script: &mut Script, id: &str, size_pct: f64) -> Result<()> {
    require_finite(size_pct, "size_pct")?;
    let def = def_mut(script, id)?;
    def.attrs
        .insert("fontSize", Value::Percent(size_pct.clamp(0.5, 100.0)));
    serialize::refresh_source_bytes(script);
    Ok(())
}

/// Set the object's base color, masking to 24-bit RGB.
pub fn set_color(script: &mut Script, id: &str, rgb: u32) -> Result<()> {
    let def = def_mut(script, id)?;
    def.attrs.insert("color", Value::Hex(rgb & 0x00FF_FFFF));
    serialize::refresh_source_bytes(script);
    Ok(())
}

fn is_alpha_hold(segment: &Segment) -> bool {
    segment.attrs.len() == 1 && segment.attrs.get_num("alpha") == Some(0.0)
}

fn leading_hold_ms(chain: &Chain) -> f64 {
    let mut total = 0.0;
    for segment in &chain.segments {
        if is_alpha_hold(segment) {
            total += segment.duration_ms.max(0.0);
        } else {
            break;
        }
    }
    total
}

fn object_start_ms(script: &Script, name: &str) -> f64 {
    let mut chains = script
        .chains
        .iter()
        .filter(|chain| chain.target == name)
        .peekable();
    if chains.peek().is_none() {
        return 0.0;
    }
    chains.map(leading_hold_ms).fold(f64::INFINITY, f64::min)
}

/// One clip row per compiled object.
///
/// A leading run of pure `alpha = 0` segments is treated as a visibility
/// delay (the staggered-clone convention), so `start_ms` is the sum of that
/// prefix. `end_ms` is the larger of the compiled lifetime and the chain end,
/// capped by the compiled program duration.
pub fn timeline_clips(script: &Script, compiled: &Compiled) -> Vec<Clip> {
    compiled
        .objects
        .iter()
        .map(|object| {
            let kind = script
                .defs
                .get(object.def_index)
                .map(|def| def.kind)
                .unwrap_or(DefKind::Text);
            let start_ms = object_start_ms(script, &object.name);
            // `chain_ms` is measured from zero and already includes the
            // leading stagger hold, so adding `start_ms` again would make
            // delayed clips too long.
            let end_ms = object
                .lifetime_ms
                .max(object.chain_ms)
                .min(compiled.duration_ms);
            Clip {
                name: object.name.clone(),
                start_ms,
                end_ms,
                kind,
            }
        })
        .collect()
}

fn resolve(value: f64, percent: bool, basis: f64) -> f64 {
    if percent {
        basis * value / 100.0
    } else {
        value
    }
}

fn text_width(text: &str, font_size: f64) -> f64 {
    let mut width = 0.0;
    for ch in text.chars() {
        width += if ch == ' ' {
            0.3
        } else if ch == '\n' || ch == '\r' {
            0.0
        } else if ch.is_ascii() {
            0.58
        } else {
            1.0
        };
    }
    width * font_size
}

fn object_size(state: &crate::timeline::ObjectState<'_>) -> (f64, f64) {
    let font_size = state.font_size.max(0.0);
    match state.base.kind {
        DefKind::Text => (text_width(state.content, font_size), font_size * 1.25),
        DefKind::Button => (
            text_width(state.content, font_size) + 40.0,
            font_size * 1.25 + 20.0,
        ),
        DefKind::Path => {
            let width = if state.base.width > 0.0 {
                state.base.width
            } else {
                state.base.view_box[2]
            };
            let height = if state.base.height > 0.0 {
                state.base.height
            } else {
                state.base.view_box[3]
            };
            (width, height)
        }
    }
}

fn object_box_size(state: &crate::timeline::ObjectState<'_>) -> (f64, f64) {
    match state.base.kind {
        DefKind::Text => (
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
        ),
        _ => object_size(state),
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
    fn identity() -> Self {
        Self {
            xx: 1.0,
            yx: 0.0,
            xy: 0.0,
            yy: 1.0,
            x0: 0.0,
            y0: 0.0,
        }
    }

    fn translate(x: f64, y: f64) -> Self {
        Self {
            x0: x,
            y0: y,
            ..Self::identity()
        }
    }

    fn scale(s: f64) -> Self {
        Self {
            xx: s,
            yy: s,
            ..Self::identity()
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

    fn apply(self, x: f64, y: f64) -> (f64, f64) {
        (
            self.xx * x + self.xy * y + self.x0,
            self.yx * x + self.yy * y + self.y0,
        )
    }
}

fn compose_world(
    compiled: &Compiled,
    states: &[Option<crate::timeline::ObjectState<'_>>],
    index: usize,
    cache: &mut [Option<Mat>],
    alphas: &mut [f64],
) -> Option<(Mat, f64)> {
    if let Some(matrix) = cache[index] {
        return Some((matrix, alphas[index]));
    }
    let state = states.get(index).and_then(|state| *state)?;
    let (width, height) = object_size(&state);
    let scale = if state.transform.scale.is_finite() {
        state.transform.scale
    } else {
        1.0
    };
    let local_anchor = Mat::translate(-state.base.anchor_x * width, -state.base.anchor_y * height);
    let rotation = Mat::rotate(state.transform.rotate_z);
    let scaling = Mat::scale(scale);

    let (matrix, alpha) = if let Some(parent_index) = compiled.objects[index].parent {
        let (parent_world, parent_alpha) =
            compose_world(compiled, states, parent_index, cache, alphas)?;
        let parent = states.get(parent_index).and_then(|state| *state)?;
        let (box_width, box_height) = object_box_size(&parent);
        let local = Mat::translate(
            resolve(state.transform.x, state.transform.x_pct, box_width),
            resolve(state.transform.y, state.transform.y_pct, box_height),
        )
        .mul(rotation)
        .mul(scaling)
        .mul(local_anchor);
        (parent_world.mul(local), state.alpha * parent_alpha)
    } else {
        let local = Mat::translate(
            resolve(state.transform.x, state.transform.x_pct, compiled.stage_w),
            resolve(state.transform.y, state.transform.y_pct, compiled.stage_h),
        )
        .mul(rotation)
        .mul(scaling)
        .mul(local_anchor);
        (local, state.alpha)
    };

    cache[index] = Some(matrix);
    alphas[index] = alpha;
    Some((matrix, alpha))
}

struct LayoutEntry {
    order: usize,
    z_index: f64,
    element: ElementBox,
}

fn layout_entries(compiled: &Compiled, t_ms: f64) -> Vec<LayoutEntry> {
    let states = compiled.sample(t_ms);
    let mut cache = vec![None; states.len()];
    let mut alphas = vec![1.0; states.len()];
    let mut entries = Vec::with_capacity(states.len());
    for order in 0..states.len() {
        let Some(state) = states[order] else {
            continue;
        };
        let Some((matrix, alpha)) =
            compose_world(compiled, &states, order, &mut cache, &mut alphas)
        else {
            continue;
        };
        let (width, height) = object_size(&state);
        let corners = [
            matrix.apply(0.0, 0.0),
            matrix.apply(width, 0.0),
            matrix.apply(width, height),
            matrix.apply(0.0, height),
        ];
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for (x, y) in corners {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        entries.push(LayoutEntry {
            order,
            z_index: state.z_index,
            element: ElementBox {
                name: state.name.to_string(),
                x: min_x,
                y: min_y,
                width: (max_x - min_x).max(0.0),
                height: (max_y - min_y).max(0.0),
                // The editor overlay uses axis-aligned boxes; rotation and
                // parent cascades are already baked into the corners above.
                rotation_deg: 0.0,
                alpha,
            },
        });
    }
    entries
}

/// Estimate screen-space boxes for every object visible at `t_ms`.
///
/// Text metrics are approximate, using `font_size` as the em square: CJK and
/// other non-ASCII glyphs are 1.0 em wide, ASCII 0.58 em, and spaces 0.3 em.
/// Buttons add their 40x20 padding. Paths use `width`/`height` when present
/// and otherwise their `viewBox`. Parent transforms are composed before the
/// final axis-aligned box is returned, so nested objects line up with Cairo.
pub fn layout_boxes(compiled: &Compiled, t_ms: f64) -> Vec<ElementBox> {
    layout_entries(compiled, t_ms)
        .into_iter()
        .map(|entry| entry.element)
        .collect()
}

fn point_in_box(element: &ElementBox, x: f64, y: f64) -> bool {
    let center_x = element.x + element.width / 2.0;
    let center_y = element.y + element.height / 2.0;
    let dx = x - center_x;
    let dy = y - center_y;
    let radians = element.rotation_deg.to_radians();
    let cos = radians.cos();
    let sin = radians.sin();
    // Inverse rotation around the box center.
    let local_x = dx * cos + dy * sin;
    let local_y = -dx * sin + dy * cos;
    local_x.abs() <= element.width.abs() / 2.0 && local_y.abs() <= element.height.abs() / 2.0
}

/// Return the topmost object name under a screen point.
///
/// Hit testing evaluates boxes in reverse paint order: higher `zIndex` first,
/// then later definitions (the ones painted last) first. Callers that want to
/// exclude transparent objects can filter on [`ElementBox::alpha`].
pub fn hit_test(compiled: &Compiled, t_ms: f64, x: f64, y: f64) -> Option<String> {
    let mut entries = layout_entries(compiled, t_ms);
    entries.sort_by(|a, b| {
        a.z_index
            .total_cmp(&b.z_index)
            .then_with(|| a.order.cmp(&b.order))
    });
    for entry in entries.into_iter().rev() {
        // A fully transparent object is not a click target in the editor,
        // even though it still exists in the compiled timeline.
        if entry.element.alpha <= 0.001 {
            continue;
        }
        if point_in_box(&entry.element, x, y) {
            return Some(entry.element.name);
        }
    }
    None
}
