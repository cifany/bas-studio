use std::collections::HashMap;

use crate::ast::{Def, DefKind, Script};
use crate::error::{Error, Result};
use crate::value::{Attrs, Value};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Default for Color {
    fn default() -> Self {
        Self {
            r: 1.0,
            g: 1.0,
            b: 1.0,
        }
    }
}

impl Color {
    pub fn from_u32(v: u32) -> Self {
        Self {
            r: ((v >> 16) & 0xFF) as f64 / 255.0,
            g: ((v >> 8) & 0xFF) as f64 / 255.0,
            b: (v & 0xFF) as f64 / 255.0,
        }
    }

    pub fn to_u32(self) -> u32 {
        let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        (c(self.r) << 16) | (c(self.g) << 8) | c(self.b)
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
        }
    }

    pub fn is_transparent(self) -> bool {
        self.r <= 0.0 && self.g <= 0.0 && self.b <= 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub x: f64,
    pub y: f64,
    /// Whether x/y are percentages of the containing content box. The BAS
    /// language uses this distinction to make parent cascades work.
    pub x_pct: bool,
    pub y_pct: bool,
    pub rotate_x: f64,
    pub rotate_y: f64,
    pub rotate_z: f64,
    pub scale: f64,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            x_pct: false,
            y_pct: false,
            rotate_x: 0.0,
            rotate_y: 0.0,
            rotate_z: 0.0,
            scale: 1.0,
        }
    }
}

impl Transform {
    fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
            x_pct: other.x_pct,
            y_pct: other.y_pct,
            rotate_x: self.rotate_x + (other.rotate_x - self.rotate_x) * t,
            rotate_y: self.rotate_y + (other.rotate_y - self.rotate_y) * t,
            rotate_z: self.rotate_z + (other.rotate_z - self.rotate_z) * t,
            scale: self.scale + (other.scale - self.scale) * t,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct BaseAttrs {
    pub kind: DefKind,
    pub content: String,
    pub text: String,
    pub font_size: f64,
    pub font_family: String,
    pub bold: bool,
    pub text_shadow: bool,
    pub stroke_width: f64,
    pub stroke_color: Color,
    pub color: Color,
    pub alpha: f64,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub z_index: f64,
    pub transform: Transform,
    pub parent: Option<String>,
    pub width: f64,
    pub height: f64,
    pub d: String,
    pub view_box: [f64; 4],
    pub fill_color: Color,
    pub fill_alpha: f64,
    pub border_color: Color,
    pub border_alpha: f64,
    pub border_width: f64,
    pub text_color: Color,
    pub text_alpha: f64,
    pub duration_ms: Option<f64>,
}

impl BaseAttrs {
    pub fn from_def(def: &Def, stage_w: f64, stage_h: f64) -> Result<Self> {
        let a = &def.attrs;
        let content = a.get_str("content").unwrap_or("请输入内容").to_string();
        let text = a.get_str("text").unwrap_or("请输入内容").to_string();
        let font_size = size(a, "fontSize", stage_w, 25.0);
        let font_family = a.get_str("fontFamily").unwrap_or("SimHei").to_string();
        let bold = a.get_bool("bold").unwrap_or(true);
        let text_shadow = a.get_bool("textShadow").unwrap_or(true);
        let stroke_width = a.get_num("strokeWidth").unwrap_or(0.0).max(0.0);
        let stroke_color = parse_color(a, "strokeColor", 0xFFFFFF);
        let color = parse_color(a, "color", 0xFFFFFF);
        let alpha = a.get_num("alpha").unwrap_or(1.0).clamp(0.0, 1.0);
        let anchor_x = anchor(a, "anchorX");
        let anchor_y = anchor(a, "anchorY");
        let z_index = a.get_num("zIndex").unwrap_or(0.0);
        let scale = a.get_num("scale").unwrap_or(1.0);
        let (x, x_pct) = coord_raw(a, "x");
        let (y, y_pct) = coord_raw(a, "y");
        let rotate_x = a.get_num("rotateX").unwrap_or(0.0);
        let rotate_y = a.get_num("rotateY").unwrap_or(0.0);
        let rotate_z = a.get_num("rotateZ").unwrap_or(0.0);
        let parent = a.get_str("parent").map(ToOwned::to_owned);
        let width = size(a, "width", stage_w, 0.0);
        let height = size(a, "height", stage_h, 0.0);
        let d = a.get_str("d").unwrap_or("").to_string();
        let view_box = parse_view_box(a.get_str("viewBox").unwrap_or("0 0 100 100"));
        let fill_color = parse_color(a, "fillColor", 0xFFFFFF);
        let fill_alpha = a.get_num("fillAlpha").unwrap_or(1.0).clamp(0.0, 1.0);
        let border_color = parse_color(a, "borderColor", 0x000000);
        let border_alpha = a.get_num("borderAlpha").unwrap_or(1.0).clamp(0.0, 1.0);
        let border_width = a.get_num("borderWidth").unwrap_or(0.0).max(0.0);
        let text_color = parse_color(a, "textColor", 0x000000);
        let text_alpha = a.get_num("textAlpha").unwrap_or(1.0).clamp(0.0, 1.0);
        let duration_ms = match a.get("duration") {
            Some(Value::Time(ms)) => Some(*ms),
            Some(Value::Number(ms)) => Some(*ms),
            _ => None,
        };
        Ok(Self {
            kind: def.kind,
            content,
            text,
            font_size,
            font_family,
            bold,
            text_shadow,
            stroke_width,
            stroke_color,
            color,
            alpha,
            anchor_x,
            anchor_y,
            z_index,
            transform: Transform {
                x,
                y,
                x_pct,
                y_pct,
                rotate_x,
                rotate_y,
                rotate_z,
                scale,
            },
            parent,
            width,
            height,
            d,
            view_box,
            fill_color,
            fill_alpha,
            border_color,
            border_alpha,
            border_width,
            text_color,
            text_alpha,
            duration_ms,
        })
    }

    pub fn text_content(&self) -> &str {
        match self.kind {
            DefKind::Text => &self.content,
            DefKind::Button => &self.text,
            DefKind::Path => "",
        }
    }
}

fn coord_raw(a: &Attrs, key: &str) -> (f64, bool) {
    match a.get(key) {
        Some(Value::Percent(v)) => (*v, true),
        Some(Value::Number(v)) => (*v, false),
        Some(Value::Time(v)) => (*v, false),
        _ => (0.0, false),
    }
}

fn size(a: &Attrs, key: &str, basis: f64, default: f64) -> f64 {
    match a.get(key) {
        Some(Value::Percent(v)) => basis * v / 100.0,
        Some(Value::Number(v)) => *v,
        _ => default,
    }
}

fn anchor(a: &Attrs, key: &str) -> f64 {
    match a.get(key) {
        Some(Value::Percent(v)) => *v / 100.0,
        Some(Value::Number(v)) => *v,
        _ => 0.0,
    }
}

fn parse_color(a: &Attrs, key: &str, default: u32) -> Color {
    Color::from_u32(a.get_color(key).unwrap_or(default))
}

fn parse_view_box(s: &str) -> [f64; 4] {
    let mut nums = s
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|x| !x.is_empty())
        .filter_map(|x| x.parse::<f64>().ok());
    let mut out = [0.0, 0.0, 100.0, 100.0];
    for slot in &mut out {
        if let Some(v) = nums.next() {
            *slot = v;
        }
    }
    if out[2] <= 0.0 {
        out[2] = 100.0;
    }
    if out[3] <= 0.0 {
        out[3] = 100.0;
    }
    out
}

#[derive(Clone, Debug)]
pub struct TfSeg {
    pub start_ms: f64,
    pub end_ms: f64,
    pub from: Transform,
    pub to: Transform,
    pub order: u32,
}

#[derive(Clone, Debug)]
pub struct ScalarSeg {
    pub start_ms: f64,
    pub end_ms: f64,
    pub from: f64,
    pub to: f64,
    pub order: u32,
}

#[derive(Clone, Debug)]
pub struct ColorSeg {
    pub start_ms: f64,
    pub end_ms: f64,
    pub from: Color,
    pub to: Color,
    pub order: u32,
}

#[derive(Clone, Debug)]
pub struct StrEvent {
    pub at_ms: f64,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct NumEvent {
    pub at_ms: f64,
    pub value: f64,
}

#[derive(Clone, Debug)]
pub struct CompiledObject {
    pub def_index: usize,
    pub name: String,
    pub base: BaseAttrs,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub tf: Vec<TfSeg>,
    pub alpha: Vec<ScalarSeg>,
    pub color: Vec<ColorSeg>,
    pub content_events: Vec<StrEvent>,
    pub font_events: Vec<NumEvent>,
    pub z_events: Vec<NumEvent>,
    pub lifetime_ms: f64,
    pub chain_ms: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub objects: usize,
    pub chains: usize,
    pub segments: usize,
    pub bytes: usize,
    pub duration_ms: f64,
    pub keyframes: usize,
}

#[derive(Clone, Debug)]
pub struct Compiled {
    pub objects: Vec<CompiledObject>,
    pub roots: Vec<usize>,
    pub duration_ms: f64,
    pub stage_w: f64,
    pub stage_h: f64,
    pub stats: Stats,
}

impl Compiled {
    pub fn object_index(&self, name: &str) -> Option<usize> {
        self.objects.iter().position(|o| o.name == name)
    }

    /// Sample every object at `t_ms`. `None` means the object has ended.
    /// The returned states borrow strings from the compiled program.
    pub fn sample<'a>(&'a self, t_ms: f64) -> Vec<Option<ObjectState<'a>>> {
        let mut out = Vec::with_capacity(self.objects.len());
        self.sample_into(t_ms, &mut out);
        out
    }

    pub fn sample_into<'a>(&'a self, t_ms: f64, out: &mut Vec<Option<ObjectState<'a>>>) {
        out.clear();
        out.reserve(self.objects.len());
        for (i, obj) in self.objects.iter().enumerate() {
            out.push(self.sample_one(i, obj, t_ms));
        }
    }

    fn sample_one<'a>(
        &'a self,
        index: usize,
        obj: &'a CompiledObject,
        t: f64,
    ) -> Option<ObjectState<'a>> {
        if !t.is_finite() || t < 0.0 || t >= obj.lifetime_ms {
            return None;
        }
        let transform = sample_tf(&obj.tf, t).unwrap_or(obj.base.transform);
        let alpha = sample_scalar(&obj.alpha, t).unwrap_or(obj.base.alpha);
        let color = sample_color(&obj.color, t).unwrap_or(obj.base.color);
        let content = latest_str(&obj.content_events, t).unwrap_or_else(|| obj.base.text_content());
        let font_size = latest_num(&obj.font_events, t).unwrap_or(obj.base.font_size);
        let z_index = latest_num(&obj.z_events, t).unwrap_or(obj.base.z_index);
        Some(ObjectState {
            index,
            base: &obj.base,
            name: &obj.name,
            parent: obj.parent,
            transform,
            alpha,
            color,
            content,
            font_size,
            z_index,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ObjectState<'a> {
    pub index: usize,
    pub base: &'a BaseAttrs,
    pub name: &'a str,
    pub parent: Option<usize>,
    pub transform: Transform,
    pub alpha: f64,
    pub color: Color,
    pub content: &'a str,
    pub font_size: f64,
    pub z_index: f64,
}

fn sample_tf(segs: &[TfSeg], t: f64) -> Option<Transform> {
    if segs.is_empty() {
        return None;
    }
    let idx = segs.partition_point(|s| s.start_ms <= t);
    if idx == 0 {
        return None;
    }
    let s = &segs[idx - 1];
    if t >= s.end_ms || s.end_ms <= s.start_ms {
        Some(s.to)
    } else {
        let u = ((t - s.start_ms) / (s.end_ms - s.start_ms)).clamp(0.0, 1.0);
        Some(s.from.lerp(s.to, u))
    }
}

fn sample_scalar(segs: &[ScalarSeg], t: f64) -> Option<f64> {
    if segs.is_empty() {
        return None;
    }
    let idx = segs.partition_point(|s| s.start_ms <= t);
    if idx == 0 {
        return None;
    }
    let s = &segs[idx - 1];
    if t >= s.end_ms || s.end_ms <= s.start_ms {
        Some(s.to)
    } else {
        let u = ((t - s.start_ms) / (s.end_ms - s.start_ms)).clamp(0.0, 1.0);
        Some(s.from + (s.to - s.from) * u)
    }
}

fn sample_color(segs: &[ColorSeg], t: f64) -> Option<Color> {
    if segs.is_empty() {
        return None;
    }
    let idx = segs.partition_point(|s| s.start_ms <= t);
    if idx == 0 {
        return None;
    }
    let s = &segs[idx - 1];
    if t >= s.end_ms || s.end_ms <= s.start_ms {
        Some(s.to)
    } else {
        let u = ((t - s.start_ms) / (s.end_ms - s.start_ms)).clamp(0.0, 1.0);
        Some(s.from.lerp(s.to, u))
    }
}

fn latest_str(events: &[StrEvent], t: f64) -> Option<&str> {
    let idx = events.partition_point(|e| e.at_ms <= t);
    if idx == 0 {
        None
    } else {
        Some(events[idx - 1].value.as_str())
    }
}

fn latest_num(events: &[NumEvent], t: f64) -> Option<f64> {
    let idx = events.partition_point(|e| e.at_ms <= t);
    if idx == 0 {
        None
    } else {
        Some(events[idx - 1].value)
    }
}

fn attr_tf(a: &Attrs, key: &str) -> Option<(f64, bool)> {
    match key {
        "x" | "y" => match a.get(key) {
            Some(Value::Percent(v)) => Some((*v, true)),
            Some(Value::Number(v)) => Some((*v, false)),
            _ => None,
        },
        "scale" => a.get_num(key).map(|v| (v, false)),
        "rotateX" | "rotateY" | "rotateZ" => a.get_num(key).map(|v| (v, false)),
        _ => None,
    }
}

fn tf_value(t: &Transform, key: &str) -> f64 {
    match key {
        "x" => t.x,
        "y" => t.y,
        "rotateX" => t.rotate_x,
        "rotateY" => t.rotate_y,
        "rotateZ" => t.rotate_z,
        "scale" => t.scale,
        _ => 0.0,
    }
}

fn tf_value_pct(t: &Transform, key: &str) -> bool {
    match key {
        "x" => t.x_pct,
        "y" => t.y_pct,
        _ => false,
    }
}

fn set_tf_value(t: &mut Transform, key: &str, v: f64) {
    match key {
        "x" => t.x = v,
        "y" => t.y = v,
        "rotateX" => t.rotate_x = v,
        "rotateY" => t.rotate_y = v,
        "rotateZ" => t.rotate_z = v,
        "scale" => t.scale = v,
        _ => {}
    }
}

fn set_tf_pct(t: &mut Transform, key: &str, pct: bool) {
    match key {
        "x" => t.x_pct = pct,
        "y" => t.y_pct = pct,
        _ => {}
    }
}

pub fn compile(script: &Script, stage_w: f64, stage_h: f64) -> Result<Compiled> {
    let mut name_to_idx = HashMap::with_capacity(script.defs.len());
    for (i, d) in script.defs.iter().enumerate() {
        name_to_idx.insert(d.name.as_str(), i);
    }

    let mut objects = Vec::with_capacity(script.defs.len());
    for def in &script.defs {
        let base = BaseAttrs::from_def(def, stage_w, stage_h)?;
        if let Some(parent) = &base.parent {
            if !name_to_idx.contains_key(parent.as_str()) {
                return Err(Error::at(
                    format!("object `{}` references missing parent `{parent}`", def.name),
                    0,
                    0,
                ));
            }
        }
        objects.push(CompiledObject {
            def_index: name_to_idx[def.name.as_str()],
            name: def.name.clone(),
            base,
            parent: None,
            children: Vec::new(),
            tf: Vec::new(),
            alpha: Vec::new(),
            color: Vec::new(),
            content_events: Vec::new(),
            font_events: Vec::new(),
            z_events: Vec::new(),
            lifetime_ms: 0.0,
            chain_ms: 0.0,
        });
    }

    let mut order = 0u32;
    let mut segment_count = 0usize;
    for chain in &script.chains {
        let Some(&idx) = name_to_idx.get(chain.target.as_str()) else {
            return Err(Error::at(
                format!("set targets unknown object `{}`", chain.target),
                0,
                0,
            ));
        };
        let mut delay = 0.0f64;
        let mut prev: Option<&Attrs> = None;
        for seg in &chain.segments {
            let start = delay;
            let end = delay + seg.duration_ms;
            segment_count += 1;

            let mut from_tf = objects[idx].base.transform;
            let mut to_tf = from_tf;
            let mut has_tf = false;
            for key in ["x", "y", "rotateX", "rotateY", "rotateZ", "scale"] {
                let (from, from_pct) = if let Some(prev_attrs) = prev {
                    match prev_attrs.get(key) {
                        Some(Value::Percent(p)) => (*p, true),
                        Some(Value::Number(n)) => (*n, false),
                        _ => (
                            tf_value(&objects[idx].base.transform, key),
                            tf_value_pct(&objects[idx].base.transform, key),
                        ),
                    }
                } else {
                    (
                        tf_value(&objects[idx].base.transform, key),
                        tf_value_pct(&objects[idx].base.transform, key),
                    )
                };
                set_tf_value(&mut from_tf, key, from);
                set_tf_pct(&mut from_tf, key, from_pct);
                if let Some((v, pct)) = attr_tf(&seg.attrs, key) {
                    has_tf = true;
                    set_tf_value(&mut to_tf, key, v);
                    set_tf_pct(&mut to_tf, key, pct);
                } else {
                    set_tf_value(&mut to_tf, key, from);
                    set_tf_pct(&mut to_tf, key, from_pct);
                }
            }
            if has_tf {
                objects[idx].tf.push(TfSeg {
                    start_ms: start,
                    end_ms: end,
                    from: from_tf,
                    to: to_tf,
                    order,
                });
            }

            if seg.attrs.contains("alpha") {
                let from = prev
                    .and_then(|a| a.get_num("alpha"))
                    .unwrap_or(objects[idx].base.alpha);
                let to = seg.attrs.get_num("alpha").unwrap_or(from);
                objects[idx].alpha.push(ScalarSeg {
                    start_ms: start,
                    end_ms: end,
                    from,
                    to,
                    order,
                });
            }
            if seg.attrs.contains("color") {
                let from = prev
                    .and_then(|a| a.get_color("color"))
                    .map(Color::from_u32)
                    .unwrap_or(objects[idx].base.color);
                let to = seg
                    .attrs
                    .get_color("color")
                    .map(Color::from_u32)
                    .unwrap_or(from);
                objects[idx].color.push(ColorSeg {
                    start_ms: start,
                    end_ms: end,
                    from,
                    to,
                    order,
                });
            }
            if seg.attrs.contains("content") || seg.attrs.contains("text") {
                let value = seg
                    .attrs
                    .get_str("content")
                    .or_else(|| seg.attrs.get_str("text"))
                    .unwrap_or("")
                    .to_string();
                // The reference engine's `transience()` is called on every
                // `animationend`, and indexes the *next* segment. The first
                // segment is applied at init. Therefore a segment's
                // content/fontSize becomes visible at its own start, not end.
                objects[idx].content_events.push(StrEvent {
                    at_ms: start,
                    value,
                });
            }
            if seg.attrs.contains("fontSize") {
                let value = size(&seg.attrs, "fontSize", stage_w, objects[idx].base.font_size);
                objects[idx].font_events.push(NumEvent {
                    at_ms: start,
                    value,
                });
            }
            if seg.attrs.contains("zIndex") {
                let value = seg
                    .attrs
                    .get_num("zIndex")
                    .unwrap_or(objects[idx].base.z_index);
                objects[idx].z_events.push(NumEvent { at_ms: end, value });
            }

            prev = Some(&seg.attrs);
            delay = end;
            order = order.wrapping_add(1);
        }
        objects[idx].chain_ms = objects[idx].chain_ms.max(delay);
    }

    for obj in &mut objects {
        obj.tf.sort_by(|a, b| {
            a.start_ms
                .total_cmp(&b.start_ms)
                .then(a.order.cmp(&b.order))
        });
        obj.alpha.sort_by(|a, b| {
            a.start_ms
                .total_cmp(&b.start_ms)
                .then(a.order.cmp(&b.order))
        });
        obj.color.sort_by(|a, b| {
            a.start_ms
                .total_cmp(&b.start_ms)
                .then(a.order.cmp(&b.order))
        });
        obj.content_events
            .sort_by(|a, b| a.at_ms.total_cmp(&b.at_ms));
        obj.font_events.sort_by(|a, b| a.at_ms.total_cmp(&b.at_ms));
        obj.z_events.sort_by(|a, b| a.at_ms.total_cmp(&b.at_ms));

        // `duration` is the engine's fallback animation length. It controls
        // how long the DOM node exists (and therefore can keep a final pose
        // visible after the last `then set`). For budget calculations the
        // published manifests use the chain end instead, so keep both values.
        let chain_life = obj.chain_ms;
        obj.lifetime_ms = match obj.base.duration_ms {
            Some(d) if d > 0.0 => d,
            _ if chain_life > 0.0 => chain_life,
            _ => 4000.0,
        };
    }

    // Resolve parent indices and build child lists in definition order.
    for i in 0..objects.len() {
        let parent_name = objects[i].base.parent.clone();
        if let Some(name) = parent_name {
            if let Some(&p) = name_to_idx.get(name.as_str()) {
                objects[i].parent = Some(p);
                objects[p].children.push(i);
            }
        }
    }

    // Parent cycles are a hard error: the original engine would recurse forever
    // or silently drop the subtree.
    for i in 0..objects.len() {
        let mut seen = vec![false; objects.len()];
        let mut cur = Some(i);
        while let Some(c) = cur {
            if seen[c] {
                return Err(Error::at(
                    format!("parent cycle involving `{}`", objects[c].name),
                    0,
                    0,
                ));
            }
            seen[c] = true;
            cur = objects[c].parent;
        }
    }

    let roots = objects
        .iter()
        .enumerate()
        .filter(|(_, o)| o.parent.is_none())
        .map(|(i, _)| i)
        .collect::<Vec<_>>();

    let duration_ms = objects
        .iter()
        .map(|o| {
            if o.chain_ms > 0.0 {
                o.chain_ms
            } else {
                o.lifetime_ms
            }
        })
        .fold(0.0f64, f64::max);

    let keyframes = objects
        .iter()
        .map(|o| o.tf.len() + o.alpha.len() + o.color.len())
        .sum();

    Ok(Compiled {
        stats: Stats {
            objects: objects.len(),
            chains: script.chains.len(),
            segments: segment_count,
            bytes: script.source_bytes,
            duration_ms,
            keyframes,
        },
        objects,
        roots,
        duration_ms,
        stage_w,
        stage_h,
    })
}
