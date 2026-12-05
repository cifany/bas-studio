//! Generic JSON-lines module host.
//!
//! The workbench does not link feature modules. It discovers `modules/index.json`,
//! reads each module's manifest, starts its executable and talks to it over a
//! line-oriented JSON protocol. Module-specific parameters and labels stay in
//! the module manifest; the workbench only renders the declared fields.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

pub const MODULE_PROTOCOL: &str = "bas-module/1";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(1);
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
pub struct ModuleManifest {
    pub protocol: String,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub executable: String,
    pub panel: ModulePanel,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ModulePanel {
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub actions: Vec<ModuleAction>,
    #[serde(default)]
    pub fields: Vec<ModuleField>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ModuleAction {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ModuleField {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub kind: String,
    #[serde(rename = "default", default)]
    pub default_value: f64,
    #[serde(default)]
    pub min: f64,
    #[serde(default)]
    pub max: f64,
    #[serde(default)]
    pub step: f64,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub decimals: usize,
}

#[derive(Debug, Deserialize)]
struct ModuleIndex {
    #[serde(default)]
    protocol: String,
    #[serde(default)]
    modules: Vec<String>,
}

pub struct ModuleHost {
    modules: Vec<LoadedModule>,
    warnings: Vec<String>,
}

pub struct LoadedModule {
    pub manifest: ModuleManifest,
    pub load_error: Option<String>,
    dir: PathBuf,
    executable: PathBuf,
    process: Option<ModuleProcess>,
}

/// A module's response after a manifest-declared action.
#[derive(Debug, Default)]
pub struct ModuleReply {
    pub status: String,
    pub script: Option<String>,
    pub selected: Option<String>,
    pub focus_time_ms: Option<f64>,
    pub params: HashMap<String, f64>,
}

impl ModuleHost {
    pub fn discover(root: &Path) -> Self {
        let modules_dir = root.join("modules");
        let index_path = modules_dir.join("index.json");
        let mut host = Self {
            modules: Vec::new(),
            warnings: Vec::new(),
        };
        let text = match std::fs::read_to_string(&index_path) {
            Ok(text) => text,
            Err(error) => {
                host.warnings.push(format!(
                    "模块索引不可读（{}）：{error}",
                    index_path.display()
                ));
                return host;
            }
        };
        let index: ModuleIndex = match serde_json::from_str(&text) {
            Ok(index) => index,
            Err(error) => {
                host.warnings.push(format!(
                    "模块索引格式错误（{}）：{error}",
                    index_path.display()
                ));
                return host;
            }
        };
        if index.protocol != MODULE_PROTOCOL {
            host.warnings.push(format!(
                "模块协议不匹配：期望 {MODULE_PROTOCOL}，索引为 {}",
                index.protocol
            ));
            return host;
        }
        for name in index.modules {
            if name.is_empty()
                || Path::new(&name).components().any(|component| {
                    matches!(
                        component,
                        Component::ParentDir | Component::RootDir | Component::Prefix(_)
                    )
                })
            {
                host.warnings.push(format!("忽略非法模块路径：{name}"));
                continue;
            }
            match load_module(&modules_dir.join(&name)) {
                Ok(module) => {
                    if let Some(error) = &module.load_error {
                        host.warnings
                            .push(format!("{}：{error}", module.manifest.name));
                    }
                    host.modules.push(module);
                }
                Err(error) => host.warnings.push(error),
            }
        }
        host
    }

    pub fn modules(&self) -> &[LoadedModule] {
        &self.modules
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn invoke(
        &mut self,
        index: usize,
        action: &str,
        context: &Value,
    ) -> Result<ModuleReply, String> {
        let module = self
            .modules
            .get_mut(index)
            .ok_or_else(|| format!("模块索引 {index} 不存在"))?;
        if let Some(error) = &module.load_error {
            return Err(error.clone());
        }
        if module.process.is_none() {
            let dir = module.dir.clone();
            let executable = module.executable.clone();
            let module_id = module.manifest.id.clone();
            match ModuleProcess::spawn(&dir, &executable, &module_id) {
                Ok(process) => module.process = Some(process),
                Err(error) => return Err(error),
            }
        }
        let response = module.process.as_mut().expect("started above").call(
            "invoke",
            Some(action),
            Some(context),
        );
        if module
            .process
            .as_ref()
            .is_some_and(|process| process.failed.is_some())
        {
            // A timed-out or malformed process is discarded so the next click
            // can start a fresh instance instead of being permanently bricked.
            module.process = None;
        }
        let response = response?;
        Ok(ModuleReply {
            status: response
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("模块完成操作")
                .to_string(),
            script: response
                .get("script")
                .and_then(Value::as_str)
                .map(str::to_string),
            selected: response
                .get("selected")
                .and_then(Value::as_str)
                .map(str::to_string),
            focus_time_ms: response.get("focus_time_ms").and_then(Value::as_f64),
            params: response
                .get("params")
                .and_then(Value::as_object)
                .map(|object| {
                    object
                        .iter()
                        .filter_map(|(key, value)| value.as_f64().map(|value| (key.clone(), value)))
                        .collect()
                })
                .unwrap_or_default(),
        })
    }
}

fn load_module(dir: &Path) -> Result<LoadedModule, String> {
    let manifest_path = dir.join("module.json");
    let text = std::fs::read_to_string(&manifest_path)
        .map_err(|error| format!("模块清单不可读（{}）：{error}", manifest_path.display()))?;
    let manifest: ModuleManifest = serde_json::from_str(&text)
        .map_err(|error| format!("模块清单格式错误（{}）：{error}", manifest_path.display()))?;
    if manifest.protocol != MODULE_PROTOCOL {
        return Err(format!(
            "模块 {} 协议不匹配：{}",
            manifest.id, manifest.protocol
        ));
    }
    if let Some(field) = manifest
        .panel
        .fields
        .iter()
        .find(|field| !field.kind.is_empty() && field.kind != "number")
    {
        return Err(format!(
            "模块 {} 的字段 `{}` 类型 `{}` 暂不受 bas-module/1 宿主支持",
            manifest.id, field.id, field.kind
        ));
    }

    let module_dir = dir
        .canonicalize()
        .map_err(|error| format!("模块目录不可访问（{}）：{error}", dir.display()))?;
    let relative = Path::new(&manifest.executable);
    if relative.is_absolute()
        || relative.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!(
            "模块 {} 的 executable 必须是模块目录内的相对路径",
            manifest.id
        ));
    }
    let mut executable = module_dir.join(relative);
    if !executable.is_file() {
        if let Some(name) = executable.file_name() {
            let debug = module_dir.join("target/debug").join(name);
            if debug.is_file() {
                executable = debug;
            }
        }
    }
    let executable = executable.canonicalize().map_err(|error| {
        format!(
            "模块 {} 的可执行文件不可访问（{}）：{error}",
            manifest.id,
            executable.display()
        )
    })?;
    if !executable.starts_with(&module_dir) {
        return Err(format!(
            "模块 {} 的可执行文件越出模块目录：{}",
            manifest.id,
            executable.display()
        ));
    }
    Ok(LoadedModule {
        manifest,
        load_error: None,
        dir: module_dir,
        executable,
        process: None,
    })
}

struct ModuleProcess {
    tx: Option<SyncSender<WorkerRequest>>,
    child: Arc<Mutex<Child>>,
    worker: Option<JoinHandle<()>>,
    next_id: u64,
    failed: Option<String>,
}

struct WorkerRequest {
    line: String,
    reply: SyncSender<Result<Value, String>>,
}

impl ModuleProcess {
    fn spawn(dir: &Path, executable: &Path, expected_id: &str) -> Result<Self, String> {
        let mut command = Command::new(executable);
        command
            .current_dir(dir)
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = command
            .spawn()
            .map_err(|error| format!("无法启动模块 {}：{error}", executable.display()))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "模块 stdin 不可用".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "模块 stdout 不可用".to_string())?;
        let child = Arc::new(Mutex::new(child));
        let (tx, rx) = sync_channel::<WorkerRequest>(4);
        let worker = match thread::Builder::new()
            .name(format!("bas-module-{expected_id}"))
            .spawn(move || module_worker(stdin, BufReader::new(stdout), rx))
        {
            Ok(worker) => worker,
            Err(error) => {
                if let Ok(mut child) = child.lock() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
                return Err(format!("无法启动模块工作线程：{error}"));
            }
        };
        let mut process = Self {
            tx: Some(tx),
            child,
            worker: Some(worker),
            next_id: 1,
            failed: None,
        };
        let hello = process.call_with_timeout("describe", None, None, HANDSHAKE_TIMEOUT)?;
        let protocol = hello
            .get("protocol")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if protocol != MODULE_PROTOCOL {
            return Err(format!("模块协议不匹配：{protocol}"));
        }
        let module_id = hello
            .get("module_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if module_id != expected_id {
            return Err(format!(
                "模块握手 id 不匹配：清单为 {expected_id}，进程为 {module_id}"
            ));
        }
        Ok(process)
    }

    fn call(
        &mut self,
        method: &str,
        action: Option<&str>,
        context: Option<&Value>,
    ) -> Result<Value, String> {
        self.call_with_timeout(method, action, context, REQUEST_TIMEOUT)
    }

    fn call_with_timeout(
        &mut self,
        method: &str,
        action: Option<&str>,
        context: Option<&Value>,
        timeout: Duration,
    ) -> Result<Value, String> {
        if let Some(error) = &self.failed {
            return Err(error.clone());
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let mut request = json!({"id": id, "method": method});
        if let Some(action) = action {
            request["action"] = json!(action);
        }
        if let Some(context) = context {
            request["context"] = context.clone();
        }
        let line = serde_json::to_string(&request)
            .map_err(|error| format!("模块请求序列化失败：{error}"))?;
        let (reply_tx, reply_rx) = sync_channel(1);
        let Some(tx) = self.tx.as_ref() else {
            return Err(self.fail("模块工作线程已退出"));
        };
        if tx
            .send(WorkerRequest {
                line,
                reply: reply_tx,
            })
            .is_err()
        {
            return Err(self.fail("模块工作线程已退出"));
        }
        match reply_rx.recv_timeout(timeout) {
            Ok(Ok(response)) => {
                if response.get("id").and_then(Value::as_u64) != Some(id) {
                    return Err(self.fail("模块响应 id 不匹配"));
                }
                if response.get("ok").and_then(Value::as_bool) != Some(true) {
                    return Err(response
                        .get("error")
                        .and_then(Value::as_str)
                        .unwrap_or("模块返回失败")
                        .to_string());
                }
                Ok(response)
            }
            Ok(Err(error)) => Err(self.fail(&error)),
            Err(RecvTimeoutError::Timeout) => {
                Err(self.fail(&format!("模块响应超时（{}s）", timeout.as_secs())))
            }
            Err(RecvTimeoutError::Disconnected) => Err(self.fail("模块工作线程已断开")),
        }
    }

    fn fail(&mut self, reason: &str) -> String {
        self.terminate();
        self.failed = Some(reason.to_string());
        reason.to_string()
    }

    fn terminate(&self) {
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn module_worker(
    mut stdin: ChildStdin,
    mut stdout: BufReader<ChildStdout>,
    requests: Receiver<WorkerRequest>,
) {
    for request in requests {
        if writeln!(stdin, "{}", request.line)
            .and_then(|_| stdin.flush())
            .is_err()
        {
            let _ = request.reply.send(Err("写入模块失败".to_string()));
            return;
        }
        let mut response_line = String::new();
        let read_result = stdout
            .by_ref()
            .take(MAX_RESPONSE_BYTES as u64 + 1)
            .read_line(&mut response_line);
        match read_result {
            Ok(0) => {
                let _ = request.reply.send(Err("模块进程提前退出".to_string()));
                return;
            }
            Ok(_) if response_line.len() > MAX_RESPONSE_BYTES => {
                let _ = request
                    .reply
                    .send(Err("模块响应超过 4 MiB 上限".to_string()));
                return;
            }
            Ok(_) => match serde_json::from_str::<Value>(&response_line) {
                Ok(response) => {
                    let _ = request.reply.send(Ok(response));
                }
                Err(error) => {
                    let _ = request
                        .reply
                        .send(Err(format!("模块响应不是合法 JSON：{error}")));
                    return;
                }
            },
            Err(error) => {
                let _ = request.reply.send(Err(format!("读取模块失败：{error}")));
                return;
            }
        }
    }
}

impl Drop for ModuleProcess {
    fn drop(&mut self) {
        self.terminate();
        // Drop the request sender before joining: the worker's `for request in
        // requests` loop must see a disconnected channel when it is idle.
        self.tx.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_process_drop_without_protocol_does_not_deadlock() {
        let result = ModuleProcess::spawn(Path::new("/tmp"), Path::new("/bin/true"), "bad");
        assert!(result.is_err());
    }

    #[cfg(unix)]
    #[test]
    fn wrong_protocol_handshake_does_not_deadlock() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("bas-module-host-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp module dir");
        let executable = dir.join("bad-module.sh");
        std::fs::write(
            &executable,
            "#!/bin/sh\nread line\nprintf '%s\\n' '{\"ok\":true,\"protocol\":\"wrong\",\"module_id\":\"bad\"}'\n",
        )
        .expect("write fake module");
        let mut permissions = std::fs::metadata(&executable)
            .expect("fake module metadata")
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&executable, permissions).expect("chmod fake module");

        let result = ModuleProcess::spawn(&dir, &executable, "bad");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(result.is_err());
    }
}
