//! Standalone preset pack module protocol (`bas-module/1`).
//!
//! Every `preset-*` directory ships the same executable under its own name.
//! The executable reads that module's `module.json` at runtime, so the
//! manifest stays the single source of truth for ids, labels and actions.

pub mod effects;

use std::path::{Path, PathBuf};

use bas_engine::Parser;
use serde_json::{json, Value};

pub const PROTOCOL: &str = "bas-module/1";

#[derive(Clone, Debug)]
pub struct Manifest {
    pub protocol: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub panel_title: String,
    pub subtitle: String,
    pub actions: Vec<Action>,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug)]
pub struct Action {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub id: String,
    pub default: f64,
}

impl Manifest {
    pub fn load_from_dir(dir: &Path) -> Result<Self, String> {
        let path = dir.join("module.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| format!("invalid {}: {error}", path.display()))?;
        Self::from_json(&value)
    }

    pub fn from_json(value: &Value) -> Result<Self, String> {
        let panel = value.get("panel").ok_or("manifest is missing panel")?;
        let actions = panel
            .get("actions")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| {
                        Some(Action {
                            id: row.get("id")?.as_str()?.to_string(),
                            label: row.get("label")?.as_str()?.to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let fields = panel
            .get("fields")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| {
                        Some(Field {
                            id: row.get("id")?.as_str()?.to_string(),
                            default: row.get("default").and_then(Value::as_f64).unwrap_or(0.0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(Self {
            protocol: value
                .get("protocol")
                .and_then(Value::as_str)
                .unwrap_or(PROTOCOL)
                .to_string(),
            id: value
                .get("id")
                .and_then(Value::as_str)
                .ok_or("manifest is missing id")?
                .to_string(),
            name: value
                .get("name")
                .and_then(Value::as_str)
                .ok_or("manifest is missing name")?
                .to_string(),
            version: value
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or("1.0.0")
                .to_string(),
            description: value
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            panel_title: panel
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("预设")
                .to_string(),
            subtitle: panel
                .get("subtitle")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            actions,
            fields,
        })
    }
}

/// Resolve the module directory from the executable path:
/// `modules/<id>/target/release/<id>` -> `modules/<id>`.
pub fn module_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|error| format!("current_exe: {error}"))?;
    let mut dir = exe
        .parent()
        .ok_or("executable has no parent directory")?
        .to_path_buf();
    if dir.file_name().and_then(|name| name.to_str()) == Some("release")
        || dir.file_name().and_then(|name| name.to_str()) == Some("debug")
    {
        dir = dir.parent().ok_or("release directory has no parent")?.to_path_buf();
        dir = dir.parent().ok_or("target directory has no parent")?.to_path_buf();
    }
    Ok(dir)
}

pub fn load_manifest() -> Result<Manifest, String> {
    Manifest::load_from_dir(&module_dir()?)
}

pub fn handle_request_for(request: &Value, manifest: &Manifest) -> Value {
    match request.get("method").and_then(Value::as_str) {
        Some("describe") => json!({
            "ok": true,
            "protocol": manifest.protocol,
            "module_id": manifest.id,
            "name": manifest.name,
            "version": manifest.version,
        }),
        Some("invoke") => match invoke(request, manifest) {
            Ok(response) => response,
            Err(error) => json!({"ok": false, "error": error}),
        },
        Some(other) => json!({"ok": false, "error": format!("unknown method `{other}`")}),
        None => json!({"ok": false, "error": "missing method"}),
    }
}

pub fn handle_request(request: &Value) -> Value {
    match load_manifest() {
        Ok(manifest) => handle_request_for(request, &manifest),
        Err(error) => json!({"ok": false, "error": error}),
    }
}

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

fn invoke(request: &Value, manifest: &Manifest) -> Result<Value, String> {
    let action_id = request
        .get("action")
        .and_then(Value::as_str)
        .ok_or("missing action")?;
    let action = manifest
        .actions
        .iter()
        .find(|action| action.id == action_id)
        .ok_or_else(|| format!("unknown action `{action_id}`"))?;
    let variant = parse_variant(action_id)
        .ok_or_else(|| format!("action `{action_id}` is not a numbered preset"))?;
    let kind = kind_for_module(&manifest.id)
        .ok_or_else(|| format!("module `{}` has no preset kind", manifest.id))?;
    let context = request.get("context").cloned().unwrap_or_else(|| json!({}));
    let source = context
        .get("script")
        .and_then(Value::as_str)
        .ok_or("context.script is required")?;
    let selected = context
        .get("selected")
        .and_then(Value::as_str)
        .ok_or("context.selected is required")?;
    let stage_w = number(&context, "stage_w", 960.0)?;
    let stage_h = number(&context, "stage_h", 540.0)?;
    let params = context.get("params").cloned().unwrap_or_else(|| json!({}));
    let params = effects::Params::from_json(&params).map_err(|error| error.to_string())?;
    let script = Parser::parse(source).map_err(|error| error.to_string())?;
    let outcome = effects::apply(kind, variant, script, selected, stage_w, stage_h, params)
        .map_err(|error| error.to_string())?;
    let source = bas_engine::serialize::to_source(&outcome.script);
    Ok(json!({
        "ok": true,
        "status": format!("已应用预设 · {} · {}", manifest.name, action.label),
        "script": source,
        "selected": outcome.selected,
        "focus_time_ms": outcome.focus_time_ms,
        "report": {
            "module": manifest.id,
            "preset": action.id,
            "label": action.label,
            "action_label": action.label,
        }
    }))
}

fn parse_variant(action: &str) -> Option<u8> {
    let digits = action.strip_prefix('p')?;
    let value = digits.parse::<u8>().ok()?;
    (1..=15).contains(&value).then_some(value)
}

pub fn kind_for_module(id: &str) -> Option<&'static str> {
    Some(match id {
        "preset-enter" => "enter",
        "preset-loop" => "loop",
        "preset-exit" => "exit",
        "preset-orbit" => "orbit",
        "preset-flight" => "flight",
        "preset-trail" => "trail",
        "preset-spring" => "spring",
        "preset-vertical" => "vertical",
        "preset-arc" => "arc",
        "preset-scatter" => "scatter",
        "preset-outline" => "outline",
        "preset-halo" => "halo",
        "preset-spark" => "spark",
        "preset-particles" => "particles",
        "preset-ripple" => "ripple",
        "preset-transition" => "transition",
        _ => return None,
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
