//! Minimal client for the local BAS helper (`server/`, 127.0.0.1:8767).
//!
//! The helper intentionally binds to loopback and requires a token header for
//! every sensitive endpoint. We talk plain HTTP/1.1 over `std::net::TcpStream`
//! so the GUI does not need an async HTTP stack of its own.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

pub const HELPER_ADDR: &str = "127.0.0.1:8767";

/// Locate the bas-moon project root both in `cargo run` and in a copied binary.
pub fn project_root() -> PathBuf {
    if let Ok(p) = std::env::var("BAS_ROOT") {
        return PathBuf::from(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors() {
            if anc.join("run.py").exists() && anc.join("rust").exists() {
                return anc.to_path_buf();
            }
        }
    }
    // Development fallback: gui/ -> bas-moon/
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Read the token the helper writes to `var/log/helper.token`, if enabled.
pub fn read_token() -> String {
    if let Ok(t) = std::env::var("BAS_TOKEN") {
        let t = t.trim().to_string();
        if !t.is_empty() {
            return t;
        }
    }
    let path = project_root().join("var/log/helper.token");
    std::fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// A compact result of one helper request.
#[derive(Clone, Debug)]
pub struct HttpReply {
    pub status: u16,
    pub json: Value,
}

impl HttpReply {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
            && self.json.get("ok").and_then(Value::as_bool).unwrap_or(true)
    }
    pub fn error(&self) -> String {
        self.json
            .get("error")
            .and_then(Value::as_str)
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("HTTP {}", self.status))
    }
}

fn request(
    method: &str,
    path: &str,
    token: &str,
    body: Option<&Value>,
) -> Result<HttpReply, String> {
    let mut stream = TcpStream::connect_timeout(
        &HELPER_ADDR
            .parse()
            .map_err(|e| format!("bad address: {e}"))?,
        Duration::from_millis(1200),
    )
    .map_err(|e| format!("本地助手未启动（{e}）"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let payload = body
        .map(|v| serde_json::to_vec(v).map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or_default();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {HELPER_ADDR}\r\nOrigin: http://{HELPER_ADDR}\r\nAccept: application/json\r\nConnection: close\r\n"
    );
    if !token.is_empty() {
        req.push_str(&format!("X-BAS-Token: {token}\r\n"));
    }
    if body.is_some() {
        req.push_str("Content-Type: application/json; charset=utf-8\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", payload.len()));
    }
    req.push_str("\r\n");
    stream
        .write_all(req.as_bytes())
        .and_then(|_| stream.write_all(&payload))
        .map_err(|e| format!("写入助手失败: {e}"))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| format!("读取助手失败: {e}"))?;
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| "助手响应不完整".to_string())?;
    let head = String::from_utf8_lossy(&raw[..split]);
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| format!("无法解析助手状态行: {head}"))?;
    let body_raw = &raw[split + 4..];
    let json = if body_raw.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(body_raw).unwrap_or_else(
            |_| json!({ "ok": false, "error": String::from_utf8_lossy(body_raw).to_string() }),
        )
    };
    Ok(HttpReply { status, json })
}

pub fn get(path: &str, token: &str) -> Result<HttpReply, String> {
    request("GET", path, token, None)
}

pub fn post(path: &str, token: &str, body: &Value) -> Result<HttpReply, String> {
    request("POST", path, token, Some(body))
}

#[derive(Clone, Debug, Default)]
pub struct HelperStatus {
    pub online: bool,
    pub dry: bool,
    pub gap: f64,
    pub login: bool,
    pub uname: String,
    pub token_required: bool,
    pub token_ok: bool,
    pub job: Option<String>,
    pub login_url: String,
    pub message: String,
}

impl HelperStatus {
    pub fn from_value(v: &Value) -> Self {
        let user = v.get("user").cloned().unwrap_or_else(|| json!({}));
        Self {
            online: true,
            dry: v.get("dry").and_then(Value::as_bool).unwrap_or(false),
            gap: v.get("gap").and_then(Value::as_f64).unwrap_or(0.0),
            login: user
                .get("isLogin")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            uname: user
                .get("uname")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            token_required: v
                .get("tokenRequired")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            token_ok: v.get("tokenOk").and_then(Value::as_bool).unwrap_or(false),
            job: v.get("job").and_then(Value::as_str).map(str::to_string),
            login_url: v
                .get("loginUrl")
                .and_then(Value::as_str)
                .unwrap_or("http://127.0.0.1:8767/login")
                .to_string(),
            message: String::new(),
        }
    }
    pub fn offline(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            ..Default::default()
        }
    }
}

/// `GET /api/session` — public, no token needed.
pub fn poll_helper(token: &str) -> HelperStatus {
    match get("/api/session", token) {
        Ok(r) if r.ok() => HelperStatus::from_value(&r.json),
        Ok(r) => HelperStatus::offline(format!("助手返回错误：{}", r.error())),
        Err(e) => HelperStatus::offline(e),
    }
}

#[derive(Clone, Debug, Default)]
pub struct Manuscript {
    pub bvid: String,
    pub title: String,
    pub duration: f64,
    pub cid: i64,
    pub owner: String,
}

pub fn resolve(bvid: &str, token: &str) -> Result<Manuscript, String> {
    let quoted: String = bvid
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    let r = get(&format!("/resolve?bvid={quoted}"), token)?;
    if !r.ok() {
        return Err(r.error());
    }
    let m = r
        .json
        .get("manuscript")
        .cloned()
        .unwrap_or_else(|| json!({}));
    Ok(Manuscript {
        bvid: m
            .get("bvid")
            .and_then(Value::as_str)
            .unwrap_or(bvid)
            .to_string(),
        title: m
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        duration: m.get("duration").and_then(Value::as_f64).unwrap_or(0.0),
        cid: m.get("cid").and_then(Value::as_i64).unwrap_or(0),
        owner: m
            .get("owner")
            .and_then(|o| o.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    })
}

pub fn send(
    bvid: &str,
    cid: i64,
    progress_ms: f64,
    text: &str,
    token: &str,
) -> Result<String, String> {
    let body = json!({
        "bvid": bvid,
        "cid": cid,
        "chunks": [{
            "i": 0,
            "name": "BAS Workbench",
            "progress": progress_ms.max(0.0).round() as i64,
            "text": text,
        }],
    });
    let r = post("/send", token, &body)?;
    if !r.ok() {
        return Err(r.error());
    }
    r.json
        .get("job")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "助手没有返回任务 id".to_string())
}

pub fn progress(job: &str, token: &str) -> Result<Value, String> {
    let r = get(&format!("/progress?job={job}"), token)?;
    if !r.ok() {
        return Err(r.error());
    }
    Ok(r.json.get("progress").cloned().unwrap_or_else(|| json!({})))
}
