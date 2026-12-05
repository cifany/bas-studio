//! Standalone fly-danmaku module protocol.
//!
//! The workbench knows nothing about fly parameters. It reads the module
//! manifest, renders the declared fields, then forwards the selected source
//! and parameter map over JSON Lines. This crate owns all fly math and all
//! validation.

pub mod fly;

use bas_engine::serialize::to_source;
use bas_engine::Parser;
use fly::{apply_burst_fly, apply_custom_angle_fly, FlyConfig};
use serde_json::{json, Value};

pub const PROTOCOL: &str = "bas-module/1";

/// Handle one JSON request and return one JSON response. Kept as a pure
/// function so the module protocol can be tested without spawning a process.
pub fn handle_request(request: &Value) -> Value {
    let method = request.get("method").and_then(Value::as_str);
    match method {
        Some("describe") => describe(),
        Some("invoke") => match invoke(request) {
            Ok(response) => response,
            Err(error) => json!({"ok": false, "error": error}),
        },
        Some(other) => json!({"ok": false, "error": format!("unknown method `{other}`")}),
        None => json!({"ok": false, "error": "missing method"}),
    }
}

/// Add the request id to a response and serialize it as one stdout line.
pub fn handle_line(line: &str) -> String {
    let request: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(error) => {
            return serde_json::to_string(&json!({
                "id": Value::Null,
                "ok": false,
                "error": format!("invalid json: {error}")
            }))
            .unwrap_or_else(|_| "{\"ok\":false,\"error\":\"serialize failure\"}".to_string());
        }
    };
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let mut response = handle_request(&request);
    if let Value::Object(ref mut map) = response {
        map.insert("id".to_string(), id);
    }
    serde_json::to_string(&response).unwrap_or_else(|error| {
        format!("{{\"id\":null,\"ok\":false,\"error\":\"serialize failure: {error}\"}}")
    })
}

fn describe() -> Value {
    let manifest: Value =
        serde_json::from_str(include_str!("../module.json")).unwrap_or(Value::Null);
    json!({
        "ok": true,
        "protocol": manifest.get("protocol").cloned().unwrap_or(Value::Null),
        "module_id": manifest.get("id").cloned().unwrap_or(Value::Null),
        "name": manifest.get("name").cloned().unwrap_or(Value::Null),
        "version": manifest.get("version").cloned().unwrap_or(Value::Null),
    })
}

fn invoke(request: &Value) -> Result<Value, String> {
    let action = request
        .get("action")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing action".to_string())?;
    let context = request.get("context").cloned().unwrap_or_else(|| json!({}));
    match action {
        "apply" => apply(&context),
        "reroll" => reroll(&context),
        other => Err(format!("unknown action `{other}`")),
    }
}

fn apply(context: &Value) -> Result<Value, String> {
    let source = context
        .get("script")
        .and_then(Value::as_str)
        .ok_or_else(|| "context.script is required".to_string())?;
    let selected = context
        .get("selected")
        .and_then(Value::as_str)
        .ok_or_else(|| "context.selected is required".to_string())?;
    let stage_w = number(context, "stage_w", 960.0)?;
    let stage_h = number(context, "stage_h", 540.0)?;
    let params = context.get("params").cloned().unwrap_or_else(|| json!({}));
    let count = number(&params, "count", 1.0)?.round() as i64;
    if !(1..=32).contains(&count) {
        return Err("count must be between 1 and 32".to_string());
    }
    let cfg = fly_config(&params)?;

    let mut script = Parser::parse(source).map_err(|error| error.to_string())?;
    let report = if count > 1 {
        apply_burst_fly(
            &mut script,
            selected,
            count as usize,
            &cfg,
            stage_w,
            stage_h,
        )
    } else {
        apply_custom_angle_fly(&mut script, selected, &cfg, stage_w, stage_h)
    }
    .map_err(|error| error.to_string())?;

    let source = to_source(&script);
    let first_angle = report.angles_deg.first().copied().unwrap_or(0.0);
    let focus_time_ms = report.start_ms + (cfg.duration_ms * 0.55).clamp(200.0, 900.0);
    let status = if count > 1 {
        format!(
            "模块已生成 {count} 条散射 · 角度 {:.0}°–{:.0}°",
            cfg.min_angle_deg, cfg.max_angle_deg
        )
    } else {
        format!("模块已应用乱飞 · 发射角 {first_angle:.1}°")
    };
    Ok(json!({
        "ok": true,
        "status": status,
        "script": source,
        "selected": report.element_ids.first().cloned().unwrap_or_else(|| selected.to_string()),
        "focus_time_ms": focus_time_ms,
        "report": {
            "element_ids": report.element_ids,
            "angles_deg": report.angles_deg,
            "start_ms": report.start_ms,
        }
    }))
}

fn reroll(context: &Value) -> Result<Value, String> {
    let params = context.get("params").cloned().unwrap_or_else(|| json!({}));
    let current = number(&params, "seed", 1.0)?;
    if !current.is_finite() || current < 0.0 {
        return Err("seed must be a non-negative finite number".to_string());
    }
    let next = (current as u64)
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407)
        % 10_000;
    Ok(json!({
        "ok": true,
        "status": format!("模块已重新生成随机种子 {next}"),
        "params": {"seed": next as f64}
    }))
}

fn fly_config(params: &Value) -> Result<FlyConfig, String> {
    let seed = number(params, "seed", 1.0)?;
    if !seed.is_finite() || seed < 0.0 {
        return Err("seed must be a non-negative finite number".to_string());
    }
    Ok(FlyConfig {
        min_angle_deg: number(params, "min_angle_deg", 0.0)?,
        max_angle_deg: number(params, "max_angle_deg", 360.0)?,
        distance: number(params, "distance", 420.0)?,
        duration_ms: number(params, "duration_ms", 1200.0)?,
        rotate_speed: number(params, "rotate_speed", 540.0)?,
        seed: seed as u64,
    })
}

fn number(object: &Value, key: &str, default: f64) -> Result<f64, String> {
    match object.get(key) {
        None => Ok(default),
        Some(Value::Number(value)) => value
            .as_f64()
            .filter(|value| value.is_finite())
            .ok_or_else(|| format!("parameter `{key}` must be finite")),
        Some(_) => Err(format!("parameter `{key}` must be a number")),
    }
}
