use crate::ast::Script;
use crate::error::{Error, Result};
use crate::timeline::{Compiled, Stats};
use crate::value::{Attrs, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Legacy,
    Safe,
    Modern,
}

impl Tier {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "legacy" => Some(Tier::Legacy),
            "safe" => Some(Tier::Safe),
            "modern" | "default" => Some(Tier::Modern),
            _ => None,
        }
    }

    pub fn limits(self) -> Limits {
        match self {
            Tier::Legacy => Limits {
                objects: 24,
                bytes: 7_200,
                duration_ms: 13_000.0,
            },
            Tier::Safe => Limits {
                objects: 384,
                bytes: 100_000,
                duration_ms: 13_000.0,
            },
            Tier::Modern => Limits {
                objects: 512,
                bytes: 108_000,
                duration_ms: 13_000.0,
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub objects: usize,
    pub bytes: usize,
    pub duration_ms: f64,
}

#[derive(Clone, Debug, Default)]
pub struct CheckReport {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub stats: Stats,
}

impl CheckReport {
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Structural checks that do not need a stage size.
pub fn validate_script(script: &Script) -> Vec<String> {
    let mut errors = Vec::new();
    let mut names = std::collections::HashSet::new();
    for d in &script.defs {
        if !names.insert(d.name.as_str()) {
            errors.push(format!("duplicate object `{}`", d.name));
        }
        validate_attrs(&d.attrs, &mut errors, &format!("def {}", d.name));
    }
    for ch in &script.chains {
        if script.def(&ch.target).is_none() {
            errors.push(format!("set targets unknown object `{}`", ch.target));
        }
        if ch.segments.is_empty() {
            errors.push(format!("set chain for `{}` has no segments", ch.target));
        }
        for (i, seg) in ch.segments.iter().enumerate() {
            if !seg.duration_ms.is_finite() || seg.duration_ms < 0.0 {
                errors.push(format!(
                    "set {} segment {i} has an invalid duration",
                    ch.target
                ));
            }
            validate_attrs(
                &seg.attrs,
                &mut errors,
                &format!("set {} segment {i}", ch.target),
            );
        }
    }
    errors
}

fn validate_attrs(attrs: &Attrs, errors: &mut Vec<String>, where_: &str) {
    for (k, v) in attrs.iter() {
        if !value_finite(v) {
            errors.push(format!("{where_}: attribute `{k}` is not finite"));
        }
        if k == "fontSize" {
            if let Some(n) = v.number() {
                if n <= 0.0 {
                    errors.push(format!("{where_}: fontSize must be positive"));
                }
            }
        }
    }
}

fn value_finite(v: &Value) -> bool {
    match v {
        Value::Number(n) | Value::Percent(n) | Value::Time(n) => n.is_finite(),
        Value::Hex(_) | Value::Bool(_) | Value::Str(_) | Value::Ident(_) => true,
        Value::Array(a) => a.iter().all(value_finite),
        Value::Object(a) => a.iter().all(|(_, v)| value_finite(v)),
    }
}

pub fn check_compiled(compiled: &Compiled, tier: Tier) -> CheckReport {
    let mut report = CheckReport {
        stats: compiled.stats.clone(),
        ..Default::default()
    };
    let l = tier.limits();
    if compiled.stats.objects > l.objects {
        report.errors.push(format!(
            "object budget exceeded: {} > {} ({:?})",
            compiled.stats.objects, l.objects, tier
        ));
    }
    if compiled.stats.bytes > l.bytes {
        report.errors.push(format!(
            "byte budget exceeded: {} > {} ({:?})",
            compiled.stats.bytes, l.bytes, tier
        ));
    }
    if compiled.duration_ms > l.duration_ms {
        report.errors.push(format!(
            "duration budget exceeded: {:.0}ms > {:.0}ms ({:?})",
            compiled.duration_ms, l.duration_ms, tier
        ));
    }
    for obj in &compiled.objects {
        if obj.base.kind == crate::ast::DefKind::Text && obj.base.content.is_empty() {
            report
                .warnings
                .push(format!("object `{}` has empty content", obj.name));
        }
        if obj.base.kind == crate::ast::DefKind::Path && obj.base.d.is_empty() {
            report
                .warnings
                .push(format!("path `{}` has empty `d`", obj.name));
        }
        if !obj.children.is_empty() && obj.base.alpha < 1.0 {
            report.warnings.push(format!(
                "parent object `{}` has alpha < 1; it will fade its whole child subtree",
                obj.name
            ));
        }
    }
    report
}

pub fn validate_and_compile(script: &Script, tier: Tier, w: f64, h: f64) -> Result<CheckReport> {
    let structural = validate_script(script);
    if !structural.is_empty() {
        return Err(Error::at(structural.join("; "), 0, 0));
    }
    let compiled = crate::timeline::compile(script, w, h)?;
    Ok(check_compiled(&compiled, tier))
}
