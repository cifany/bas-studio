//! Deterministic fly-in generator for the standalone fly-danmaku module.
//!
//! Angles follow screen semantics: 0 degrees points right and 90 degrees points
//! up. Internally y grows downward, so the vertical displacement uses
//! `-sin(angle)`. Randomness is a tiny SplitMix64 implementation; the fly math
//! itself has no third-party dependencies.

use bas_engine::ast::{Chain, Script, Segment};
use bas_engine::error::{Error, Result};
use bas_engine::ops;
use bas_engine::serialize;
use bas_engine::value::{Attrs, Value};

/// Parameters for a custom-angle fly effect.
#[derive(Clone, Debug)]
pub struct FlyConfig {
    pub min_angle_deg: f64,
    pub max_angle_deg: f64,
    pub distance: f64,
    pub duration_ms: f64,
    pub rotate_speed: f64,
    pub seed: u64,
}

impl Default for FlyConfig {
    fn default() -> Self {
        Self {
            min_angle_deg: 0.0,
            max_angle_deg: 360.0,
            distance: 420.0,
            duration_ms: 1200.0,
            rotate_speed: 540.0,
            seed: 1,
        }
    }
}

/// Result of a fly application: the affected object ids, the sampled angle for
/// each one, and the playhead position where the fly effect begins.
///
/// A single-object fly starts after the object's existing chain (`start_ms` is
/// that chain length). A burst creates a fresh chain starting at zero, so its
/// `start_ms` is `0`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlyReport {
    pub element_ids: Vec<String>,
    pub angles_deg: Vec<f64>,
    pub start_ms: f64,
}

/// SplitMix64: deterministic, dependency-free, and good enough for scatter
/// effects. The state transition is the standard SplitMix64 mixer.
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

    /// Uniform in [0, 1).
    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }
}

fn validate_config(cfg: &FlyConfig, stage_w: f64, stage_h: f64) -> Result<()> {
    for (value, name) in [
        (cfg.min_angle_deg, "min_angle_deg"),
        (cfg.max_angle_deg, "max_angle_deg"),
        (cfg.distance, "distance"),
        (cfg.duration_ms, "duration_ms"),
        (cfg.rotate_speed, "rotate_speed"),
        (stage_w, "stage_w"),
        (stage_h, "stage_h"),
    ] {
        if !value.is_finite() {
            return Err(Error::at(format!("{name} must be finite"), 0, 0));
        }
    }
    if !(0.0..=360.0).contains(&cfg.min_angle_deg) || !(0.0..=360.0).contains(&cfg.max_angle_deg) {
        return Err(Error::at("fly angles must be within 0..=360 degrees", 0, 0));
    }
    if cfg.min_angle_deg > cfg.max_angle_deg {
        return Err(Error::at(
            "min_angle_deg must be less than or equal to max_angle_deg",
            0,
            0,
        ));
    }
    if cfg.distance <= 0.0 {
        return Err(Error::at("distance must be greater than zero", 0, 0));
    }
    if cfg.duration_ms <= 0.0 {
        return Err(Error::at("duration_ms must be greater than zero", 0, 0));
    }
    if stage_w <= 0.0 || stage_h <= 0.0 {
        return Err(Error::at(
            "stage dimensions must be greater than zero",
            0,
            0,
        ));
    }
    Ok(())
}

fn base_position_px(script: &Script, id: &str, stage_w: f64, stage_h: f64) -> Result<(f64, f64)> {
    let def = script
        .def(id)
        .ok_or_else(|| Error::at(format!("object `{id}` not found"), 0, 0))?;
    let x = match def.attrs.get("x") {
        Some(Value::Percent(v)) => stage_w * v / 100.0,
        Some(Value::Number(v)) => *v,
        _ => 0.0,
    };
    let y = match def.attrs.get("y") {
        Some(Value::Percent(v)) => stage_h * v / 100.0,
        Some(Value::Number(v)) => *v,
        _ => 0.0,
    };
    Ok((x, y))
}

fn is_transform_key(key: &str) -> bool {
    matches!(key, "x" | "y" | "rotateX" | "rotateY" | "rotateZ" | "scale")
}

fn current_rotate_z(script: &Script, id: &str) -> f64 {
    let base = script
        .def(id)
        .and_then(|def| def.attrs.get_num("rotateZ"))
        .unwrap_or(0.0);
    let Some(chain) = script.chains.iter().filter(|c| c.target == id).last() else {
        return base;
    };
    for segment in chain.segments.iter().rev() {
        if segment.attrs.iter().any(|(key, _)| is_transform_key(key)) {
            return segment.attrs.get_num("rotateZ").unwrap_or(base);
        }
    }
    base
}

fn object_chain_duration(script: &Script, id: &str) -> f64 {
    script
        .chains
        .iter()
        .filter(|chain| chain.target == id)
        .map(|chain| {
            chain
                .segments
                .iter()
                .map(|segment| segment.duration_ms.max(0.0))
                .sum::<f64>()
        })
        .fold(0.0, f64::max)
}

fn duration_attr(def: &bas_engine::ast::Def) -> Option<f64> {
    match def.attrs.get("duration") {
        Some(Value::Time(v)) | Some(Value::Number(v)) if v.is_finite() => Some(*v),
        _ => None,
    }
}

fn extend_duration(script: &mut Script, id: &str, minimum: f64) -> Result<()> {
    let def = script
        .defs
        .iter_mut()
        .find(|def| def.name == id)
        .ok_or_else(|| Error::at(format!("object `{id}` not found"), 0, 0))?;
    let existing = duration_attr(def).filter(|value| *value > 0.0);
    let duration = match existing {
        Some(value) => value.max(minimum),
        None => minimum,
    };
    def.attrs.insert("duration", Value::Time(duration));
    Ok(())
}

fn ensure_stage_local(script: &Script, id: &str) -> Result<()> {
    let parent = script
        .def(id)
        .and_then(|def| def.attrs.get("parent"))
        .is_some();
    if parent {
        return Err(Error::at(
            "fly module v1 does not support parented objects; detach the parent first",
            0,
            0,
        ));
    }
    Ok(())
}

fn pick_angle(cfg: &FlyConfig, seed: u64) -> f64 {
    let mut rng = SplitMix64::new(seed);
    let unit = rng.next_f64();
    let angle = cfg.min_angle_deg + (cfg.max_angle_deg - cfg.min_angle_deg) * unit;
    angle.clamp(cfg.min_angle_deg, cfg.max_angle_deg)
}

/// Append one fly segment to an object.
///
/// The object's current base position is read in screen pixels, the fly
/// direction is converted to a target percentage, and a single `x`/`y`/
/// `rotateZ` segment is appended to the last existing chain (or a new chain is
/// created). The object duration is extended to the resulting chain length
/// plus 200 ms without shortening an already longer duration.
pub fn apply_custom_angle_fly(
    script: &mut Script,
    id: &str,
    cfg: &FlyConfig,
    stage_w: f64,
    stage_h: f64,
) -> Result<FlyReport> {
    validate_config(cfg, stage_w, stage_h)?;
    if script.def(id).is_none() {
        return Err(Error::at(format!("object `{id}` not found"), 0, 0));
    }
    ensure_stage_local(script, id)?;

    let angle = pick_angle(cfg, cfg.seed);
    // The fly segment is appended after the object's existing chain; the
    // caller should move its playhead here to preview only the fly phase.
    let start_ms = object_chain_duration(script, id);
    let (base_x, base_y) = base_position_px(script, id, stage_w, stage_h)?;
    let radians = angle.to_radians();
    let target_x_px = base_x + radians.cos() * cfg.distance;
    let target_y_px = base_y - radians.sin() * cfg.distance;
    // Do not clamp: flying out of the stage is a legitimate effect.
    let target_x_pct = target_x_px / stage_w * 100.0;
    let target_y_pct = target_y_px / stage_h * 100.0;
    let rotate_z = current_rotate_z(script, id) + cfg.rotate_speed * cfg.duration_ms / 1000.0;

    let attrs = Attrs::from_iter([
        ("x".to_string(), Value::Percent(target_x_pct)),
        ("y".to_string(), Value::Percent(target_y_pct)),
        ("rotateZ".to_string(), Value::Number(rotate_z)),
        // Explicit visibility is required: a preceding chain may end at
        // alpha = 0, which would otherwise make the whole fly phase invisible.
        ("alpha".to_string(), Value::Number(1.0)),
    ]);
    let segment = Segment {
        attrs,
        duration_ms: cfg.duration_ms,
    };

    if let Some(index) = script.chains.iter().rposition(|chain| chain.target == id) {
        script.chains[index].segments.push(segment);
    } else {
        script.chains.push(Chain {
            target: id.to_string(),
            segments: vec![segment],
        });
    }

    let total = object_chain_duration(script, id);
    extend_duration(script, id, total + 200.0)?;
    serialize::refresh_source_bytes(script);

    Ok(FlyReport {
        element_ids: vec![id.to_string()],
        angles_deg: vec![angle],
        start_ms,
    })
}

/// Duplicate an object `count` times, then send every copy flying in its own
/// deterministic direction.
///
/// Copies intentionally keep only a clone of the definition; the original
/// object's chains are removed from each copy so an already finished or
/// transparent original animation cannot delay the burst. Every copy gets one
/// clean, visible flight chain starting at t=0. Seeds follow
/// `cfg.seed + i * 0x9E3779B97F4A7C15`; ids are returned in copy order. The
/// original object is left in place.
pub fn apply_burst_fly(
    script: &mut Script,
    id: &str,
    count: usize,
    cfg: &FlyConfig,
    stage_w: f64,
    stage_h: f64,
) -> Result<FlyReport> {
    if count == 0 || count > 32 {
        return Err(Error::at("burst count must be between 1 and 32", 0, 0));
    }
    validate_config(cfg, stage_w, stage_h)?;
    if script.def(id).is_none() {
        return Err(Error::at(format!("object `{id}` not found"), 0, 0));
    }
    ensure_stage_local(script, id)?;

    let mut report = FlyReport {
        element_ids: Vec::with_capacity(count),
        angles_deg: Vec::with_capacity(count),
        start_ms: 0.0,
    };

    for i in 0..count {
        let copy_id = ops::duplicate_element(script, id, 0.0, 0.0)?;
        // Deep-copy the definition but deliberately drop the inherited
        // chains: a burst must start from the base pose immediately.
        script.chains.retain(|chain| chain.target != copy_id);
        if let Some(def) = script.defs.iter_mut().find(|def| def.name == copy_id) {
            def.attrs.insert("alpha", Value::Number(1.0));
        }

        let seed = cfg
            .seed
            .wrapping_add((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let local = FlyConfig {
            seed,
            ..cfg.clone()
        };
        let one = apply_custom_angle_fly(script, &copy_id, &local, stage_w, stage_h)?;
        // `apply_custom_angle_fly` preserves a longer inherited duration. A
        // burst copy is a fresh effect, so cap its lifetime to the clean fly
        // chain plus the usual 200 ms tail.
        if let Some(def) = script.defs.iter_mut().find(|def| def.name == copy_id) {
            def.attrs
                .insert("duration", Value::Time(cfg.duration_ms + 200.0));
        }
        report.element_ids.extend(one.element_ids);
        report.angles_deg.extend(one.angles_deg);
    }

    serialize::refresh_source_bytes(script);
    Ok(report)
}
