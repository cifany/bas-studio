//! BAS visual editing workbench.
//!
//! The view is intentionally thin: core mutations go through
//! `bas_engine::ops`, and optional features are discovered at runtime through
//! `module_host` and invoked over its JSON interface. Every frame is rendered
//! by `bas_engine::render::CairoRenderer`; this file only owns layout,
//! interaction state and GPUI wiring.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bas_engine::ast::{DefKind, Script};
use bas_engine::ops;
use bas_engine::value::parse_hex_color;
use bas_engine::{CheckReport, Compiled, RenderOptions};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState, SliderValue};
use gpui_kit::component::{Disableable as _, StyledExt as _};
use gpui_kit::*;
use serde_json::{Value, json};

use crate::engine::{self, EnginePreview, STAGE_H, STAGE_W};
use crate::module_host::{ModuleAction, ModuleField, ModuleHost, ModuleManifest, ModuleReply};
use crate::online::{self, HelperStatus, Manuscript};
use crate::palette::{self, *};

const SIDEBAR_W: f32 = 252.0;
const INSPECTOR_W: f32 = 340.0;
const SCRIPT_W: f32 = 520.0;
const HEADER_H: f32 = 58.0;
const TIMELINE_H: f32 = 168.0;
const FOOTER_H: f32 = 26.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WorkMode {
    Visual,
    Script,
}

struct StageDrag {
    name: String,
    mouse_x: f32,
    mouse_y: f32,
    base_x_pct: f64,
    base_y_pct: f64,
}

struct ModuleControl {
    field: ModuleField,
    slider: Entity<SliderState>,
}

struct ModulePanel {
    manifest: ModuleManifest,
    controls: Vec<ModuleControl>,
    values: HashMap<String, f64>,
    error: Option<String>,
    collapsed: bool,
}

fn resolve_from_root(typed: &str) -> PathBuf {
    let p = PathBuf::from(typed.trim());
    if p.is_absolute() {
        p
    } else {
        online::project_root().join(p)
    }
}

fn fmt_time(ms: f64) -> String {
    let ms = ms.max(0.0);
    let total_s = ms / 1000.0;
    let minutes = (total_s / 60.0).floor() as u64;
    let seconds = total_s - minutes as f64 * 60.0;
    format!("{minutes:02}:{seconds:06.3}")
}

fn fmt_secs(ms: f64) -> String {
    format!("{:.2}s", ms / 1000.0)
}

fn short_text(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for ch in text.chars().take(max_chars) {
        out.push(ch);
    }
    if text.chars().count() > max_chars {
        out.push_str("...");
    }
    if out.is_empty() {
        "（空）".to_string()
    } else {
        out
    }
}

fn kind_label(kind: DefKind) -> &'static str {
    match kind {
        DefKind::Text => "文字",
        DefKind::Path => "路径",
        DefKind::Button => "按钮",
    }
}

fn kind_color(kind: DefKind) -> u32 {
    match kind {
        DefKind::Text => CLIP_TEXT,
        DefKind::Path => CLIP_PATH,
        DefKind::Button => CLIP_BUTTON,
    }
}

fn new_slider(
    min: f32,
    max: f32,
    step: f32,
    value: f32,
    cx: &mut Context<Workbench>,
) -> Entity<SliderState> {
    cx.new(|_| {
        SliderState::new()
            .min(min)
            .max(max)
            .step(step)
            .default_value(value)
    })
}

pub struct Workbench {
    editor: Entity<TextareaState>,
    path_input: Entity<InputState>,
    bvid_input: Entity<InputState>,
    token_input: Entity<InputState>,
    content_input: Entity<InputState>,
    color_input: Entity<InputState>,

    font_slider: Entity<SliderState>,
    x_slider: Entity<SliderState>,
    y_slider: Entity<SliderState>,
    batch_count_slider: Entity<SliderState>,
    stagger_slider: Entity<SliderState>,

    module_host: Arc<Mutex<ModuleHost>>,
    module_panels: Vec<ModulePanel>,
    module_task: Option<Task<()>>,

    preview: Option<Arc<RenderImage>>,
    engine: Option<EnginePreview>,
    script: Option<Script>,
    compiled: Option<Compiled>,
    report: Option<CheckReport>,
    compile_error: Option<String>,
    source: String,
    script_revision: u64,
    duration_ms: f64,
    time_ms: f64,
    playing: bool,
    play_task: Option<Task<()>>,
    frames: u64,
    status: String,

    selected: Option<String>,
    mode: WorkMode,
    focus_handle: FocusHandle,
    stage_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    timeline_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    drag: Option<StageDrag>,
    drag_last_update: Option<Instant>,
    scrubbing: bool,

    font_pct: f64,
    x_pct: f64,
    y_pct: f64,
    batch_count: usize,
    stagger_ms: f64,

    helper: HelperStatus,
    token_required: bool,
    manuscript: Option<Manuscript>,
    online_message: String,
    job: Option<String>,
    send_armed: bool,
    send_armed_at: Option<Instant>,

    _subscriptions: Vec<Subscription>,
    _poll_task: Option<Task<()>>,
}

fn module_actions(panel: &crate::module_host::ModulePanel) -> Vec<ModuleAction> {
    panel.actions.clone()
}

fn build_module_panels(host: &ModuleHost, cx: &mut Context<Workbench>) -> Vec<ModulePanel> {
    let mut panels = Vec::new();
    for module in host.modules() {
        let mut controls = Vec::new();
        let mut values = HashMap::new();
        for field in &module.manifest.panel.fields {
            // v1 renders numeric fields only; modules can add other kinds
            // without breaking older workbenches.
            if !field.kind.is_empty() && field.kind != "number" {
                continue;
            }
            let min = field.min.min(field.max);
            let max = field.max.max(min + 1.0);
            let value = field.default_value.clamp(min, max);
            let step = if field.step > 0.0 {
                field.step
            } else {
                (max - min) / 100.0
            };
            let slider = new_slider(min as f32, max as f32, step as f32, value as f32, cx);
            values.insert(field.id.clone(), value);
            controls.push(ModuleControl {
                field: field.clone(),
                slider,
            });
        }
        panels.push(ModulePanel {
            // Dense packs (dozens of actions) start collapsed so the module
            // list stays navigable; the small reference module stays open.
            collapsed: module.manifest.panel.actions.len() > 2,
            manifest: module.manifest.clone(),
            controls,
            values,
            error: module.load_error.clone(),
        });
    }
    panels
}

fn format_module_value(field: &ModuleField, value: f64) -> String {
    let decimals = field.decimals.min(4);
    let number = format!("{value:.decimals$}");
    if field.unit.is_empty() {
        number
    } else {
        format!("{number}{}", field.unit)
    }
}

impl Workbench {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let root = online::project_root();
        let module_host = ModuleHost::discover(&root);
        let demo_path = root.join("rust/demo.bas");
        let source = std::fs::read_to_string(&demo_path).unwrap_or_else(|_| {
            String::from(
                "def text hello { content = \"BAS Workbench\" fontSize = 8% x = 50% y = 50% anchorX = 0.5 anchorY = 0.5 color = 0xF2EDE3 alpha = 1 duration = 3s }\nset hello { alpha = 1 } 0.4s\n",
            )
        });
        let token = online::read_token();
        let token_required = token.is_empty();

        let compiled = engine::compile_source(&source).ok();
        let (script, compiled, report, duration_ms, compile_error) = match compiled {
            Some(cs) => {
                let d = cs.compiled.duration_ms;
                (Some(cs.script), Some(cs.compiled), Some(cs.report), d, None)
            }
            None => (None, None, None, 0.0, Some("示例脚本编译失败".to_string())),
        };
        let selected = compiled.as_ref().and_then(|c| {
            c.objects
                .iter()
                .find(|o| o.name == "title")
                .or_else(|| c.objects.iter().find(|o| o.base.kind == DefKind::Text))
                .map(|o| o.name.clone())
        });

        let editor = cx.new(|cx| TextareaState::new(window, cx).default_value(source.clone()));
        let path_input = cx.new(|cx| InputState::new(window, cx).default_value("rust/demo.bas"));
        let bvid_input = cx.new(|cx| InputState::new(window, cx).placeholder("BV1xxxxxxxxx"));
        let token_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(token)
                .placeholder("helper.token")
        });
        let content_input = cx.new(|cx| InputState::new(window, cx).placeholder("弹幕内容"));
        let color_input = cx.new(|cx| InputState::new(window, cx).placeholder("#F2EDE3"));

        let font_slider = new_slider(1.0, 30.0, 0.5, 7.0, cx);
        let x_slider = new_slider(0.0, 100.0, 0.5, 50.0, cx);
        let y_slider = new_slider(0.0, 100.0, 0.5, 50.0, cx);
        let batch_count_slider = new_slider(1.0, 20.0, 1.0, 4.0, cx);
        let stagger_slider = new_slider(0.0, 1200.0, 20.0, 180.0, cx);
        let module_panels = build_module_panels(&module_host, cx);
        let module_status = if let Some(warning) = module_host.warnings().first() {
            format!("模块宿主：{warning}")
        } else if module_panels.is_empty() {
            "就绪 · 未发现模块".to_string()
        } else {
            format!("就绪 · 已发现 {} 个模块", module_panels.len())
        };
        let module_host = Arc::new(Mutex::new(module_host));

        let mut this = Self {
            editor,
            path_input,
            bvid_input,
            token_input,
            content_input,
            color_input,
            font_slider,
            x_slider,
            y_slider,
            batch_count_slider,
            stagger_slider,
            module_host,
            module_panels,
            module_task: None,
            preview: None,
            engine: EnginePreview::new().ok(),
            script,
            compiled,
            report,
            compile_error,
            source,
            script_revision: 0,
            duration_ms,
            time_ms: 1600.0_f64.min(duration_ms.max(1.0)),
            playing: false,
            play_task: None,
            frames: 0,
            status: module_status,
            selected,
            mode: WorkMode::Visual,
            focus_handle: cx.focus_handle(),
            stage_bounds: Rc::new(RefCell::new(None)),
            timeline_bounds: Rc::new(RefCell::new(None)),
            drag: None,
            drag_last_update: None,
            scrubbing: false,
            font_pct: 7.0,
            x_pct: 50.0,
            y_pct: 50.0,
            batch_count: 4,
            stagger_ms: 180.0,
            helper: HelperStatus::offline("正在检测本地助手..."),
            token_required,
            manuscript: None,
            online_message: String::new(),
            job: None,
            send_armed: false,
            send_armed_at: None,
            _subscriptions: Vec::new(),
            _poll_task: None,
        };
        this.refresh_preview();
        this.sync_inspector_fields(window, cx);
        window.focus(&this.focus_handle, cx);

        let editor_sub = cx.subscribe(&this.editor, |this, _, _: &InputEvent, cx| {
            this.on_editor_change(cx);
        });
        let content_sub = cx.subscribe(&this.content_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.on_content_change(cx);
            }
        });
        let color_sub = cx.subscribe(&this.color_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.on_color_change(cx);
            }
        });

        let font_sub = cx.subscribe(&this.font_slider, |this, _, event: &SliderEvent, cx| {
            if let SliderEvent::Change(SliderValue::Single(v)) = event {
                this.font_pct = (*v as f64).clamp(1.0, 30.0);
                this.commit_font(cx);
            }
        });
        let x_sub = cx.subscribe(&this.x_slider, |this, _, event: &SliderEvent, cx| {
            if let SliderEvent::Change(SliderValue::Single(v)) = event {
                this.x_pct = (*v as f64).clamp(0.0, 100.0);
                this.commit_position(cx);
            }
        });
        let y_sub = cx.subscribe(&this.y_slider, |this, _, event: &SliderEvent, cx| {
            if let SliderEvent::Change(SliderValue::Single(v)) = event {
                this.y_pct = (*v as f64).clamp(0.0, 100.0);
                this.commit_position(cx);
            }
        });
        let batch_count_sub = cx.subscribe(
            &this.batch_count_slider,
            |this, _, event: &SliderEvent, cx| {
                if let SliderEvent::Change(SliderValue::Single(v)) = event {
                    this.batch_count = (*v as usize).clamp(1, 20);
                    cx.notify();
                }
            },
        );
        let stagger_sub = cx.subscribe(&this.stagger_slider, |this, _, event: &SliderEvent, cx| {
            if let SliderEvent::Change(SliderValue::Single(v)) = event {
                this.stagger_ms = (*v as f64).clamp(0.0, 1200.0);
                cx.notify();
            }
        });
        let mut module_subs = Vec::new();
        for (panel_index, panel) in this.module_panels.iter().enumerate() {
            for control in &panel.controls {
                let field_id = control.field.id.clone();
                let sub = cx.subscribe(&control.slider, move |this, _, event: &SliderEvent, cx| {
                    if let SliderEvent::Change(SliderValue::Single(value)) = event {
                        if let Some(panel) = this.module_panels.get_mut(panel_index) {
                            panel.values.insert(field_id.clone(), *value as f64);
                        }
                        cx.notify();
                    }
                });
                module_subs.push(sub);
            }
        }

        this._subscriptions.extend([
            editor_sub,
            content_sub,
            color_sub,
            font_sub,
            x_sub,
            y_sub,
            batch_count_sub,
            stagger_sub,
        ]);
        this._subscriptions.extend(module_subs);

        this.refresh_helper(cx);
        this._poll_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(4)).await;
                if this
                    .update(cx, |this, cx| {
                        this.refresh_helper(cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));

        if std::env::var("BAS_AUTOPLAY").ok().as_deref() == Some("1") {
            this.toggle_play(window, cx);
        }

        this
    }

    // ---------------------------------------------------------------------
    // State and backend mutations
    // ---------------------------------------------------------------------

    fn token(&self, cx: &App) -> String {
        let typed = self.token_input.read(cx).value().to_string();
        if typed.trim().is_empty() {
            online::read_token()
        } else {
            typed.trim().to_string()
        }
    }

    fn selected_index(&self) -> Option<usize> {
        let name = self.selected.as_deref()?;
        self.compiled.as_ref()?.object_index(name)
    }

    fn selected_object(&self) -> Option<&bas_engine::CompiledObject> {
        let index = self.selected_index()?;
        self.compiled.as_ref()?.objects.get(index)
    }

    fn ensure_selection(&mut self) {
        let still_valid = self
            .selected
            .as_deref()
            .map(|name| {
                self.compiled
                    .as_ref()
                    .and_then(|c| c.object_index(name))
                    .is_some()
            })
            .unwrap_or(false);
        if !still_valid {
            self.selected = self.compiled.as_ref().and_then(|c| {
                c.objects
                    .iter()
                    .find(|o| o.name == "title")
                    .or_else(|| c.objects.iter().find(|o| o.base.kind == DefKind::Text))
                    .or_else(|| c.objects.first())
                    .map(|o| o.name.clone())
            });
        }
    }

    fn apply_source(&mut self, cx: &mut Context<Self>) -> bool {
        self.script_revision = self.script_revision.wrapping_add(1);
        match engine::compile_source(&self.source) {
            Ok(cs) => {
                self.duration_ms = cs.compiled.duration_ms;
                self.time_ms = self.time_ms.min(self.duration_ms.max(1.0));
                self.script = Some(cs.script);
                self.compiled = Some(cs.compiled);
                self.report = Some(cs.report);
                self.compile_error = None;
                self.ensure_selection();
                self.refresh_preview();
                cx.notify();
                true
            }
            Err(err) => {
                self.compile_error = Some(err.clone());
                self.status = format!("编译失败：{err}");
                cx.notify();
                false
            }
        }
    }

    fn on_editor_change(&mut self, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value().to_string();
        if text == self.source {
            return;
        }
        self.source = text;
        if self.apply_source(cx) {
            self.status = "脚本已重新解析".to_string();
            cx.notify();
        }
    }

    fn install_script(&mut self, script: Script, cx: &mut Context<Self>) {
        self.script_revision = self.script_revision.wrapping_add(1);
        let source = bas_engine::serialize::to_source(&script);
        self.source = source;
        self.script = Some(script);
        match engine::compile_source(&self.source) {
            Ok(cs) => {
                self.duration_ms = cs.compiled.duration_ms;
                self.compiled = Some(cs.compiled);
                self.report = Some(cs.report);
                self.compile_error = None;
            }
            Err(err) => {
                self.compile_error = Some(err.clone());
                self.status = format!("操作后编译失败：{err}");
            }
        }
        self.ensure_selection();
        self.refresh_preview();
        cx.notify();
    }

    fn mutate<R>(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Script) -> bas_engine::Result<R>,
    ) -> Option<R> {
        let Some(mut script) = self.script.clone() else {
            self.status = "没有可编辑的脚本".to_string();
            cx.notify();
            return None;
        };
        match f(&mut script) {
            Ok(value) => {
                self.install_script(script, cx);
                Some(value)
            }
            Err(err) => {
                self.status = format!("操作失败：{err}");
                cx.notify();
                None
            }
        }
    }

    fn sync_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.source.clone();
        self.editor
            .update(cx, |state, cx| state.set_value(source, window, cx));
    }

    fn sync_inspector_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(obj) = self.selected_object() else {
            return;
        };
        let content = obj.base.text_content().to_string();
        let font_pct = if obj.base.font_size > 0.0 {
            obj.base.font_size / STAGE_W * 100.0
        } else {
            7.0
        };
        let color = format!("#{:06X}", obj.base.color.to_u32());
        let transform = obj.base.transform;
        let x_pct = if transform.x_pct {
            transform.x
        } else {
            transform.x / STAGE_W * 100.0
        };
        let y_pct = if transform.y_pct {
            transform.y
        } else {
            transform.y / STAGE_H * 100.0
        };

        self.font_pct = font_pct.clamp(1.0, 30.0);
        self.x_pct = x_pct.clamp(0.0, 100.0);
        self.y_pct = y_pct.clamp(0.0, 100.0);

        self.content_input
            .update(cx, |state, cx| state.set_value(content, window, cx));
        self.color_input
            .update(cx, |state, cx| state.set_value(color, window, cx));
        self.font_slider.update(cx, |state, cx| {
            state.set_value(self.font_pct as f32, window, cx)
        });
        self.x_slider.update(cx, |state, cx| {
            state.set_value(self.x_pct as f32, window, cx)
        });
        self.y_slider.update(cx, |state, cx| {
            state.set_value(self.y_pct as f32, window, cx)
        });
    }

    fn commit_font(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let value = self.font_pct;
        if self
            .mutate(cx, |s| ops::set_font_size(s, &id, value))
            .is_some()
        {
            self.status = format!("字号已更新为 {value:.1}%");
        }
    }

    fn commit_position(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let (x, y) = (self.x_pct, self.y_pct);
        if self
            .mutate(cx, |s| ops::set_position(s, &id, x, y))
            .is_some()
        {
            self.status = format!("坐标已更新为 ({x:.1}%, {y:.1}%)");
        }
    }

    fn set_position_live(&mut self, name: &str, x: f64, y: f64, cx: &mut Context<Self>) {
        let Some(mut script) = self.script.clone() else {
            return;
        };
        if ops::set_position(&mut script, name, x, y).is_err() {
            return;
        }
        match engine::compile_script(&script) {
            Ok(cs) => {
                self.script = Some(cs.script);
                self.compiled = Some(cs.compiled);
                self.report = Some(cs.report);
                self.compile_error = None;
                self.script_revision = self.script_revision.wrapping_add(1);
                self.refresh_preview();
                cx.notify();
            }
            Err(err) => {
                self.compile_error = Some(err.clone());
                self.status = format!("拖拽编译失败：{err}");
                cx.notify();
            }
        }
    }

    fn on_content_change(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let Some(obj) = self.selected_object() else {
            return;
        };
        let current = obj.base.text_content().to_string();
        let value = self.content_input.read(cx).value().to_string();
        if value == current {
            return;
        }
        if self
            .mutate(cx, |s| ops::set_content(s, &id, &value))
            .is_some()
        {
            self.status = "弹幕内容已更新".to_string();
        }
    }

    fn on_color_change(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let Some(obj) = self.selected_object() else {
            return;
        };
        let current = obj.base.color.to_u32();
        let raw = self.color_input.read(cx).value().to_string();
        let trimmed = raw.trim();
        if trimmed.len() < 7 {
            return;
        }
        let Some(rgb) = parse_hex_color(trimmed) else {
            self.status = "颜色格式应为 #RRGGBB".to_string();
            cx.notify();
            return;
        };
        if rgb == current {
            return;
        }
        if self.mutate(cx, |s| ops::set_color(s, &id, rgb)).is_some() {
            self.status = format!("颜色已更新为 #{rgb:06X}");
        }
    }

    fn duplicate_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        if let Some(new_id) = self.mutate(cx, |s| ops::duplicate_element(s, &id, 2.2, 1.8)) {
            self.selected = Some(new_id.clone());
            self.status = format!("已复制弹幕：{new_id}");
            self.sync_inspector_fields(window, cx);
            cx.notify();
        }
    }

    fn batch_clone_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        let count = self.batch_count.max(1);
        let stagger = self.stagger_ms.max(0.0);
        if let Some(ids) = self.mutate(cx, |s| {
            ops::batch_clone_element(s, &id, count, 2.2, 1.6, stagger)
        }) {
            if let Some(last) = ids.last().cloned() {
                self.selected = Some(last);
            }
            self.status = format!("已批量复制 {count} 条，时间轴错位 {stagger:.0}ms");
            self.sync_inspector_fields(window, cx);
            cx.notify();
        }
    }

    fn module_context(&self, panel_index: usize) -> Option<Value> {
        let panel = self.module_panels.get(panel_index)?;
        let selected = self.selected.clone()?;
        let params = panel
            .values
            .iter()
            .map(|(key, value)| (key.clone(), json!(*value)))
            .collect::<serde_json::Map<String, Value>>();
        Some(json!({
            "script": self.source,
            "selected": selected,
            "stage_w": STAGE_W,
            "stage_h": STAGE_H,
            "params": params,
        }))
    }

    fn run_module_action(
        &mut self,
        panel_index: usize,
        action: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.module_task.is_some() {
            self.status = "模块正在执行上一个动作".to_string();
            cx.notify();
            return;
        }
        let Some(context) = self.module_context(panel_index) else {
            self.status = "请先选择一条弹幕，再调用模块".to_string();
            cx.notify();
            return;
        };
        self.playing = false;
        self.play_task = None;
        let source_snapshot = self.source.clone();
        let selected_snapshot = self.selected.clone();
        let revision_snapshot = self.script_revision;

        let host = Arc::clone(&self.module_host);
        let action = action.to_string();
        let handle = window.window_handle();
        let (reply_tx, reply_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let result = match host.lock() {
                Ok(mut host) => host.invoke(panel_index, &action, &context),
                Err(_) => Err("模块宿主锁不可用".to_string()),
            };
            let _ = reply_tx.send(result);
        });
        self.status = "模块执行中...".to_string();

        self.module_task = Some(cx.spawn(async move |this, cx| {
            let result = loop {
                match reply_rx.try_recv() {
                    Ok(result) => break result,
                    Err(TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(16))
                            .await;
                    }
                    Err(TryRecvError::Disconnected) => {
                        break Err("模块工作线程已断开".to_string());
                    }
                }
            };
            let _ = cx.update_window(handle, |_, window, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.finish_module_action(
                        panel_index,
                        result,
                        source_snapshot,
                        selected_snapshot,
                        revision_snapshot,
                        window,
                        cx,
                    );
                });
            });
        }));
        cx.notify();
    }

    fn finish_module_action(
        &mut self,
        panel_index: usize,
        result: Result<ModuleReply, String>,
        source_snapshot: String,
        selected_snapshot: Option<String>,
        revision_snapshot: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.module_task = None;
        if self.script_revision != revision_snapshot
            || self.source != source_snapshot
            || self.selected != selected_snapshot
        {
            self.status = "模块结果已过期：脚本或选中对象已变化".to_string();
            cx.notify();
            return;
        }
        match result {
            Ok(reply) => {
                let mut script_ok = true;
                if let Some(source) = reply.script {
                    self.source = source;
                    script_ok = self.apply_source(cx);
                }
                if !script_ok {
                    let error = self
                        .compile_error
                        .clone()
                        .unwrap_or_else(|| "模块返回的脚本无法编译".to_string());
                    if let Some(panel) = self.module_panels.get_mut(panel_index) {
                        panel.error = Some(error.clone());
                    }
                    self.status = format!("模块脚本编译失败：{error}");
                    cx.notify();
                    return;
                }
                if let Some(selected) = reply.selected {
                    let exists = self
                        .compiled
                        .as_ref()
                        .is_some_and(|compiled| compiled.object_index(&selected).is_some());
                    if exists {
                        self.selected = Some(selected);
                    }
                }
                for (field_id, value) in reply.params {
                    self.set_module_control_value(panel_index, &field_id, value, window, cx);
                }
                if let Some(focus_time_ms) = reply.focus_time_ms {
                    self.time_ms = focus_time_ms.clamp(0.0, self.duration_ms.max(1.0));
                    self.refresh_preview();
                }
                if let Some(panel) = self.module_panels.get_mut(panel_index) {
                    panel.error = None;
                }
                self.status = reply.status;
                self.sync_editor(window, cx);
                self.sync_inspector_fields(window, cx);
                cx.notify();
            }
            Err(error) => {
                if let Some(panel) = self.module_panels.get_mut(panel_index) {
                    panel.error = Some(error.clone());
                }
                self.status = format!("模块调用失败：{error}");
                cx.notify();
            }
        }
    }

    fn set_module_control_value(
        &mut self,
        panel_index: usize,
        field_id: &str,
        value: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = self.module_panels.get_mut(panel_index) else {
            return;
        };
        panel.values.insert(field_id.to_string(), value);
        let index = panel
            .controls
            .iter()
            .position(|control| control.field.id == field_id);
        if let Some(control) = index.and_then(|index| panel.controls.get(index)) {
            control
                .slider
                .update(cx, |state, cx| state.set_value(value as f32, window, cx));
        }
    }

    // ---------------------------------------------------------------------
    // Preview / playback
    // ---------------------------------------------------------------------

    fn refresh_preview(&mut self) {
        let (Some(compiled), Some(engine)) = (self.compiled.as_ref(), self.engine.as_mut()) else {
            return;
        };
        match engine.frame(compiled, self.time_ms) {
            Ok(image) => {
                self.preview = Some(image);
                self.frames = self.frames.wrapping_add(1);
            }
            Err(err) => self.status = err,
        }
    }

    fn toggle_play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.playing {
            self.playing = false;
            self.play_task = None;
            self.status = "已暂停".to_string();
            cx.notify();
            return;
        }
        if self.duration_ms <= 0.0 {
            self.status = "没有可播放的时长".to_string();
            cx.notify();
            return;
        }
        if self.time_ms >= self.duration_ms {
            self.time_ms = 0.0;
        }
        self.playing = true;
        self.status = "播放中".to_string();
        let start = Instant::now();
        let base = self.time_ms;
        let handle = window.window_handle();
        self.play_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                let keep_going = cx
                    .update_window(handle, |_, window, cx| {
                        this.update(cx, |this, cx| this.tick_playback(start, base, window, cx))
                            .unwrap_or(false)
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
        cx.notify();
    }

    fn tick_playback(
        &mut self,
        start: Instant,
        base: f64,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.playing {
            return false;
        }
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        let duration = self.duration_ms.max(1.0);
        self.time_ms = (base + elapsed) % duration;
        self.refresh_preview();
        cx.notify();
        true
    }

    fn seek_time(&mut self, time_ms: f64) {
        self.time_ms = time_ms.clamp(0.0, self.duration_ms.max(1.0));
        self.refresh_preview();
    }

    // ---------------------------------------------------------------------
    // Stage interaction
    // ---------------------------------------------------------------------

    fn window_to_stage(&self, position: Point<Pixels>) -> Option<(f64, f64)> {
        let bounds = (*self.stage_bounds.borrow())?;
        let w = bounds.size.width.as_f32().max(1.0);
        let h = bounds.size.height.as_f32().max(1.0);
        let x = (position.x.as_f32() - bounds.origin.x.as_f32()) / w;
        let y = (position.y.as_f32() - bounds.origin.y.as_f32()) / h;
        Some((x as f64 * STAGE_W, y as f64 * STAGE_H))
    }

    fn on_stage_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((sx, sy)) = self.window_to_stage(event.position) else {
            return;
        };
        let Some(compiled) = self.compiled.as_ref() else {
            return;
        };
        let Some(name) = ops::hit_test(compiled, self.time_ms, sx, sy) else {
            return;
        };
        let Some(index) = compiled.object_index(&name) else {
            return;
        };
        let parented = compiled.objects[index].parent.is_some();
        let transform = compiled.objects[index].base.transform;
        let base_x_pct = if transform.x_pct {
            transform.x
        } else {
            transform.x / STAGE_W * 100.0
        };
        let base_y_pct = if transform.y_pct {
            transform.y
        } else {
            transform.y / STAGE_H * 100.0
        };
        self.selected = Some(name.clone());
        self.x_pct = base_x_pct.clamp(0.0, 100.0);
        self.y_pct = base_y_pct.clamp(0.0, 100.0);
        if parented {
            self.drag = None;
            self.scrubbing = false;
            self.drag_last_update = None;
            window.focus(&self.focus_handle, cx);
            self.sync_inspector_fields(window, cx);
            self.status = format!("{name} 是父级子对象，坐标由父级级联控制；请拖动父对象");
            cx.notify();
            return;
        }
        self.drag = Some(StageDrag {
            name,
            mouse_x: event.position.x.as_f32(),
            mouse_y: event.position.y.as_f32(),
            base_x_pct,
            base_y_pct,
        });
        self.scrubbing = false;
        // Let the first move through immediately; throttle only subsequent
        // moves so a fast single-event drag cannot be dropped.
        self.drag_last_update = None;
        window.focus(&self.focus_handle, cx);
        self.sync_inspector_fields(window, cx);
        cx.notify();
    }

    fn on_stage_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !event.dragging() {
            return;
        }
        let Some(drag) = self.drag.as_ref() else {
            return;
        };
        let Some(bounds) = *self.stage_bounds.borrow() else {
            return;
        };
        let width = bounds.size.width.as_f32().max(1.0);
        let height = bounds.size.height.as_f32().max(1.0);
        let dx = (event.position.x.as_f32() - drag.mouse_x) / width * 100.0;
        let dy = (event.position.y.as_f32() - drag.mouse_y) / height * 100.0;
        let new_x = (drag.base_x_pct + dx as f64).clamp(0.0, 100.0);
        let new_y = (drag.base_y_pct + dy as f64).clamp(0.0, 100.0);
        if (new_x - self.x_pct).abs() < 0.05 && (new_y - self.y_pct).abs() < 0.05 {
            return;
        }
        let name = drag.name.clone();
        let now = Instant::now();
        if let Some(last) = self.drag_last_update {
            if now.duration_since(last) < Duration::from_millis(16) {
                return;
            }
        }
        self.drag_last_update = Some(now);
        self.x_pct = new_x;
        self.y_pct = new_y;
        self.set_position_live(&name, new_x, new_y, cx);
    }

    fn on_stage_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drag_last_update = None;
        let Some(drag) = self.drag.take() else {
            return;
        };
        let moved = (self.x_pct - drag.base_x_pct).abs() > 0.01
            || (self.y_pct - drag.base_y_pct).abs() > 0.01;
        if moved {
            if let Some(script) = &self.script {
                self.source = bas_engine::serialize::to_source(script);
            }
            self.sync_inspector_fields(window, cx);
            self.status = format!("已回写坐标 ({:.1}%, {:.1}%)", self.x_pct, self.y_pct);
            cx.notify();
        }
    }

    // ---------------------------------------------------------------------
    // Timeline interaction
    // ---------------------------------------------------------------------

    fn on_timeline_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(bounds) = *self.timeline_bounds.borrow() else {
            return;
        };
        let width = bounds.size.width.as_f32().max(1.0);
        let x = (event.position.x.as_f32() - bounds.origin.x.as_f32()) / width;
        self.scrubbing = true;
        self.playing = false;
        self.play_task = None;
        self.seek_time(x as f64 * self.duration_ms);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn on_timeline_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.scrubbing || !event.dragging() {
            return;
        }
        let Some(bounds) = *self.timeline_bounds.borrow() else {
            return;
        };
        let width = bounds.size.width.as_f32().max(1.0);
        let x = ((event.position.x.as_f32() - bounds.origin.x.as_f32()) / width).clamp(0.0, 1.0);
        self.seek_time(x as f64 * self.duration_ms);
        cx.notify();
    }

    fn on_timeline_up(&mut self, cx: &mut Context<Self>) {
        if self.scrubbing {
            self.scrubbing = false;
            self.status = format!("播放头定位到 {}", fmt_time(self.time_ms));
            cx.notify();
        }
    }

    // ---------------------------------------------------------------------
    // Online helper (kept from the original workbench)
    // ---------------------------------------------------------------------

    fn refresh_helper(&mut self, cx: &mut Context<Self>) {
        let token = self.token(cx);
        let mut helper = online::poll_helper(&token);
        if helper.token_required {
            self.token_required = true;
        }
        if helper.online {
            self.token_required = helper.token_required;
        }
        if let Some(job) = helper.job.clone().or_else(|| self.job.clone()) {
            if let Ok(p) = online::progress(&job, &token) {
                let done = p
                    .get("done")
                    .and_then(serde_json::Value::as_i64)
                    .or_else(|| p.get("sent").and_then(serde_json::Value::as_i64))
                    .unwrap_or(0);
                let total = p
                    .get("count")
                    .and_then(serde_json::Value::as_i64)
                    .or_else(|| p.get("total").and_then(serde_json::Value::as_i64))
                    .unwrap_or(0);
                let state = p
                    .get("state")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("");
                let next = p
                    .get("nextIn")
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(0.0);
                if !state.is_empty() {
                    self.online_message = if state == "running" && next > 0.0 {
                        format!("发送任务 {job} · 已发 {done}/{total} · {next:.1}s 后下一条")
                    } else {
                        format!("发送任务 {job} · 已发 {done}/{total} · {state}")
                    };
                }
            }
            self.job = Some(job);
        }
        helper.message = self.online_message.clone();
        self.helper = helper;
        cx.notify();
    }

    fn load_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = online::project_root().join("rust/demo.bas");
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                self.source = text;
                let applied = self.apply_source(cx);
                self.sync_editor(window, cx);
                self.path_input
                    .update(cx, |state, cx| state.set_value("rust/demo.bas", window, cx));
                if applied {
                    self.status = format!("已载入 {}", path.display());
                }
                self.sync_inspector_fields(window, cx);
            }
            Err(err) => {
                self.status = format!("载入示例失败：{err}");
                cx.notify();
            }
        }
    }

    fn open_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.path_input.read(cx).value().to_string();
        let path = resolve_from_root(&typed);
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                self.source = text;
                let applied = self.apply_source(cx);
                self.sync_editor(window, cx);
                if applied {
                    self.status = format!("已打开 {}", path.display());
                }
                self.sync_inspector_fields(window, cx);
            }
            Err(err) => {
                self.status = format!("打开失败 {}：{err}", path.display());
                cx.notify();
            }
        }
    }

    fn save_path(&mut self, cx: &mut Context<Self>) {
        let typed = self.path_input.read(cx).value().to_string();
        let path = resolve_from_root(&typed);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&path, &self.source) {
            Ok(()) => self.status = format!("已保存 {}", path.display()),
            Err(err) => self.status = format!("保存失败：{err}"),
        }
        cx.notify();
    }

    fn export_png(&mut self, cx: &mut Context<Self>) {
        let Some(compiled) = self.compiled.as_ref() else {
            self.status = "没有可导出的编译结果".to_string();
            cx.notify();
            return;
        };
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let dir = online::project_root().join("var/shots");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("bas-gui-{stamp}.png"));
        let bg = STAGE_BG;
        let opts = RenderOptions {
            width: 1920,
            height: 1080,
            background: Some(bas_engine::render::Color32::rgba(
                ((bg >> 16) & 0xFF) as u8,
                ((bg >> 8) & 0xFF) as u8,
                (bg & 0xFF) as u8,
                255,
            )),
            text_shadow: true,
        };
        match bas_engine::render::render_png(compiled, self.time_ms, &path, &opts) {
            Ok(_) => self.status = format!("已导出 1920×1080 PNG：{}", path.display()),
            Err(err) => self.status = format!("导出失败：{err}"),
        }
        cx.notify();
    }

    fn resolve_bvid(&mut self, cx: &mut Context<Self>) {
        let bvid = self.bvid_input.read(cx).value().to_string();
        let token = self.token(cx);
        match online::resolve(&bvid, &token) {
            Ok(m) => {
                self.online_message = format!(
                    "稿件：{} · {} · {:.1}s · cid {}",
                    m.title, m.owner, m.duration, m.cid
                );
                self.manuscript = Some(m);
            }
            Err(err) => self.online_message = format!("解析失败：{err}"),
        }
        cx.notify();
    }

    fn send_current(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.manuscript.clone() else {
            self.online_message = "请先解析 BV 稿件".to_string();
            cx.notify();
            return;
        };
        if !self.helper.dry {
            let fresh = self
                .send_armed_at
                .map(|t| t.elapsed() < Duration::from_secs(10))
                .unwrap_or(false);
            if !self.send_armed || !fresh {
                self.send_armed = true;
                self.send_armed_at = Some(Instant::now());
                self.online_message = format!(
                    "实发保护：{} 秒内再次点击「确认发送」才会提交到 B 站稿件 {}",
                    10, m.bvid
                );
                cx.notify();
                return;
            }
        }
        self.send_armed = false;
        self.send_armed_at = None;
        let token = self.token(cx);
        match online::send(&m.bvid, m.cid, self.time_ms, &self.source, &token) {
            Ok(job) => {
                self.online_message = format!(
                    "已提交发送任务 {job}（progress={:.0}ms，{} 字节）",
                    self.time_ms,
                    self.source.len()
                );
                self.job = Some(job);
            }
            Err(err) => self.online_message = format!("发送失败：{err}"),
        }
        cx.notify();
    }

    fn open_login(&mut self, cx: &mut Context<Self>) {
        let url = self.helper.login_url.clone();
        match std::process::Command::new("xdg-open").arg(&url).spawn() {
            Ok(_) => self.online_message = format!("已打开登录页 {url}"),
            Err(err) => self.online_message = format!("无法打开浏览器：{err}"),
        }
        cx.notify();
    }

    // ---------------------------------------------------------------------
    // Small view helpers
    // ---------------------------------------------------------------------

    fn badge(&self, text: impl Into<SharedString>, fg: Hsla, bg: Hsla) -> Div {
        div()
            .px_2()
            .py_0p5()
            .rounded(px(3.0))
            .bg(bg)
            .text_color(fg)
            .text_xs()
            .child(text.into())
    }

    fn card(&self) -> Div {
        div()
            .w_full()
            .rounded(px(5.0))
            .border_1()
            .border_color(opaque(BORDER))
            .bg(opaque(PANEL_RAISED))
            .p_3()
            .v_flex()
            .gap_2()
    }

    fn section_title(&self, title: &str) -> Div {
        div()
            .text_xs()
            .font_semibold()
            .text_color(opaque(TEXT_MUTED))
            .child(title.to_string())
    }

    fn param_row(&self, label: &str, value: String, slider: &Entity<SliderState>) -> Div {
        div()
            .h_flex()
            .gap_2()
            .child(
                div()
                    .w(px(78.0))
                    .text_xs()
                    .text_color(opaque(TEXT_MUTED))
                    .child(label.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Slider::new(slider).horizontal()),
            )
            .child(
                div()
                    .w(px(54.0))
                    .text_xs()
                    .text_color(opaque(TEXT))
                    .child(value),
            )
    }

    fn selected_box(&self) -> Option<bas_engine::ElementBox> {
        let name = self.selected.as_deref()?;
        let compiled = self.compiled.as_ref()?;
        ops::layout_boxes(compiled, self.time_ms)
            .into_iter()
            .find(|b| b.name == name)
    }

    // ---------------------------------------------------------------------
    // Render: header / sidebar / stage / inspector / timeline
    // ---------------------------------------------------------------------

    fn render_header(&self, cx: &mut Context<Self>) -> Div {
        let helper_color = if self.helper.online {
            opaque(SUCCESS)
        } else {
            opaque(DANGER)
        };
        let helper_label = if self.helper.online {
            if self.helper.dry {
                format!("助手在线 · DRY · {:.0}s", self.helper.gap)
            } else {
                format!("助手在线 · 实发 · {:.0}s", self.helper.gap)
            }
        } else {
            "助手离线".to_string()
        };
        let login_color = if self.helper.login {
            opaque(PRIMARY)
        } else {
            opaque(TEXT_FAINT)
        };
        let login_label = if !self.helper.online {
            "未连接".to_string()
        } else if !self.helper.login {
            "未登录".to_string()
        } else if self.helper.uname.is_empty() {
            "已登录".to_string()
        } else {
            format!("已登录 · {}", self.helper.uname)
        };
        let login_button = if self.helper.login {
            "账号"
        } else {
            "登录"
        };
        div()
            .h(px(HEADER_H))
            .w_full()
            .h_flex()
            .items_center()
            .gap_3()
            .px_5()
            .border_b_1()
            .border_color(opaque(BORDER))
            .bg(opaque(PANEL))
            .child(
                div()
                    .w(px(30.0))
                    .h(px(30.0))
                    .rounded(px(5.0))
                    .border_1()
                    .border_color(opaque(PRIMARY))
                    .h_flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .font_semibold()
                    .text_color(opaque(PRIMARY))
                    .child("B"),
            )
            .child(
                div()
                    .v_flex()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(opaque(TEXT))
                            .child("BAS 在线工作台"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(opaque(TEXT_FAINT))
                            .child("GPUI Kit 0.12 · 原生 BAS 引擎"),
                    ),
            )
            .child(div().w(px(1.0)).h(px(24.0)).bg(opaque(BORDER)))
            .child(
                div()
                    .h_flex()
                    .gap_0p5()
                    .p_0p5()
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(opaque(BORDER))
                    .bg(opaque(PANEL_RAISED))
                    .child(
                        div()
                            .id("mode-visual")
                            .px_2()
                            .py_1()
                            .rounded(px(3.0))
                            .bg(if self.mode == WorkMode::Visual {
                                opaque(PRIMARY)
                            } else {
                                palette::alpha(PANEL_RAISED, 0.0)
                            })
                            .text_xs()
                            .text_color(if self.mode == WorkMode::Visual {
                                opaque(PRIMARY_FG)
                            } else {
                                opaque(TEXT_MUTED)
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.mode = WorkMode::Visual;
                                this.sync_inspector_fields(window, cx);
                                cx.notify();
                            }))
                            .child("可视化剪辑"),
                    )
                    .child(
                        div()
                            .id("mode-script")
                            .px_2()
                            .py_1()
                            .rounded(px(3.0))
                            .bg(if self.mode == WorkMode::Script {
                                opaque(PRIMARY)
                            } else {
                                palette::alpha(PANEL_RAISED, 0.0)
                            })
                            .text_xs()
                            .text_color(if self.mode == WorkMode::Script {
                                opaque(PRIMARY_FG)
                            } else {
                                opaque(TEXT_MUTED)
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.mode = WorkMode::Script;
                                this.sync_editor(window, cx);
                                cx.notify();
                            }))
                            .child("脚本对照"),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .h_flex()
                    .gap_1()
                    .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(helper_color))
                    .child(div().text_xs().text_color(helper_color).child(helper_label)),
            )
            .child(div().text_xs().text_color(login_color).child(login_label))
            .child(
                div()
                    .px_2()
                    .py_1()
                    .rounded(px(3.0))
                    .border_1()
                    .border_color(opaque(BORDER))
                    .text_xs()
                    .text_color(opaque(TEXT_MUTED))
                    .child("Space 播放 / 暂停"),
            )
            .child(
                Button::new("export-png")
                    .label("导出 PNG")
                    .outline()
                    .compact()
                    .on_click(cx.listener(|this, _, _, cx| this.export_png(cx))),
            )
            .child(
                Button::new("open-login")
                    .label(login_button)
                    .outline()
                    .compact()
                    .on_click(cx.listener(|this, _, _, cx| this.open_login(cx))),
            )
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> Div {
        let count = self.compiled.as_ref().map(|c| c.objects.len()).unwrap_or(0);
        let mut list = div().v_flex().gap_1().p_2();
        if let Some(compiled) = self.compiled.as_ref() {
            for (i, obj) in compiled.objects.iter().enumerate() {
                let selected = self.selected.as_deref() == Some(obj.name.as_str());
                let name = obj.name.clone();
                let content = short_text(obj.base.text_content(), 14);
                let kind = kind_label(obj.base.kind);
                let lifetime = fmt_secs(obj.lifetime_ms);
                let row = div()
                    .id(format!("object-row-{i}"))
                    .w_full()
                    .px_2()
                    .py_2()
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(if selected {
                        opaque(PRIMARY)
                    } else {
                        opaque(BORDER)
                    })
                    .bg(if selected {
                        palette::alpha(PRIMARY, 0.14)
                    } else {
                        opaque(PANEL_RAISED)
                    })
                    .v_flex()
                    .gap_1()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.selected = Some(name.clone());
                        this.sync_inspector_fields(window, cx);
                        this.status = format!("已选中 {}", name);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(if selected {
                                        opaque(PRIMARY)
                                    } else {
                                        opaque(TEXT)
                                    })
                                    .child(obj.name.clone()),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(opaque(TEXT_FAINT))
                                    .child(lifetime),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .gap_2()
                            .child(self.badge(
                                kind,
                                opaque(PRIMARY_FG),
                                opaque(kind_color(obj.base.kind)),
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(opaque(TEXT_MUTED))
                                    .child(content),
                            ),
                    );
                list = list.child(row);
            }
        } else {
            list = list.child(
                div()
                    .text_xs()
                    .text_color(opaque(TEXT_FAINT))
                    .child("暂无编译对象"),
            );
        }

        let stats = self.report.as_ref().map(|r| {
            (
                r.stats.objects,
                r.stats.keyframes,
                r.stats.bytes,
                r.errors.len(),
                r.warnings.len(),
            )
        });

        let mut file_card = div()
            .p_3()
            .border_t_1()
            .border_color(opaque(BORDER))
            .v_flex()
            .gap_2()
            .child(self.section_title("工程文件"))
            .child(
                div()
                    .w_full()
                    .child(Input::new(&self.path_input).appearance(false)),
            )
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        Button::new("open")
                            .label("打开")
                            .outline()
                            .compact()
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_path(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("save")
                            .label("保存")
                            .outline()
                            .compact()
                            .on_click(cx.listener(|this, _, _, cx| this.save_path(cx))),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("load-demo")
                            .label("载入示例")
                            .ghost()
                            .compact()
                            .on_click(
                                cx.listener(|this, _, window, cx| this.load_demo(window, cx)),
                            ),
                    ),
            );
        if let Some((objects, keyframes, bytes, errors, warnings)) = stats {
            file_card = file_card.child(
                div()
                    .h_flex()
                    .gap_1()
                    .child(self.badge(
                        format!("{objects} 对象"),
                        opaque(TEXT),
                        opaque(PANEL_RAISED),
                    ))
                    .child(self.badge(
                        format!("{keyframes} 关键帧"),
                        opaque(TEXT),
                        opaque(PANEL_RAISED),
                    ))
                    .child(self.badge(
                        format!("{bytes} B"),
                        opaque(TEXT_MUTED),
                        opaque(PANEL_RAISED),
                    )),
            );
            if errors > 0 {
                file_card = file_card.child(
                    div()
                        .text_xs()
                        .text_color(opaque(DANGER))
                        .child(format!("预算错误 {errors} 项")),
                );
            } else if warnings > 0 {
                file_card = file_card.child(
                    div()
                        .text_xs()
                        .text_color(opaque(WARNING))
                        .child(format!("预算警告 {warnings} 项")),
                );
            }
        }

        div()
            .w(px(SIDEBAR_W))
            .h_full()
            .v_flex()
            .bg(opaque(SIDEBAR))
            .border_r_1()
            .border_color(opaque(BORDER))
            .child(
                div()
                    .h(px(44.0))
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_b_1()
                    .border_color(opaque(BORDER))
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(opaque(TEXT))
                            .child("弹幕对象"),
                    )
                    .child(div().flex_1())
                    .child(self.badge(format!("{count}"), opaque(PRIMARY_FG), opaque(PRIMARY))),
            )
            .child(
                div()
                    .id("sidebar-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(list),
            )
            .child(file_card)
    }

    fn render_stage(&self, cx: &mut Context<Self>) -> Div {
        let stage_bounds = self.stage_bounds.clone();
        let selected_box = self.selected_box();
        let mut stage = div()
            .relative()
            .w_full()
            .aspect_ratio(16.0 / 9.0)
            .rounded(px(6.0))
            .overflow_hidden()
            .border_1()
            .border_color(opaque(BORDER_STRONG))
            .bg(opaque(STAGE_BG))
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(b) = bounds.first() {
                    *stage_bounds.borrow_mut() = Some(*b);
                }
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event, window, cx| this.on_stage_down(event, window, cx)),
            )
            .on_mouse_move(cx.listener(|this, event, _, cx| this.on_stage_move(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.on_stage_up(window, cx)),
            );

        let preview: AnyElement = if let Some(image) = &self.preview {
            img(image.clone())
                .w_full()
                .h_full()
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else {
            div()
                .size_full()
                .h_flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(opaque(TEXT_MUTED))
                .child("等待引擎渲染")
                .into_any_element()
        };
        stage = stage.child(preview);

        if let Some(b) = selected_box {
            let left = (b.x / STAGE_W).clamp(0.0, 1.0) as f32;
            let top = (b.y / STAGE_H).clamp(0.0, 1.0) as f32;
            let width = (b.width / STAGE_W).clamp(0.004, 1.0) as f32;
            let height = (b.height / STAGE_H).clamp(0.004, 1.0) as f32;
            stage = stage.child(
                div()
                    .absolute()
                    .left(relative(left))
                    .top(relative(top))
                    .w(relative(width))
                    .h(relative(height))
                    .rounded(px(3.0))
                    .border_1()
                    .border_color(opaque(PRIMARY))
                    .bg(palette::alpha(PRIMARY, 0.09))
                    .child(
                        div()
                            .absolute()
                            .top(px(2.0))
                            .left(px(2.0))
                            .px_1()
                            .py_0p5()
                            .rounded(px(2.0))
                            .bg(palette::alpha(STAGE_BG, 0.88))
                            .text_xs()
                            .text_color(opaque(PRIMARY))
                            .child(b.name.clone()),
                    ),
            );
        }

        div()
            .w_full()
            .v_flex()
            .gap_2()
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(opaque(TEXT_MUTED))
                            .child("预览舞台"),
                    )
                    .child(self.badge("960 × 540", opaque(TEXT_MUTED), opaque(PANEL_RAISED)))
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_xs()
                            .text_color(opaque(TEXT_FAINT))
                            .child("点击选中 · 拖拽回写坐标"),
                    ),
            )
            .child(stage)
    }

    fn render_transport(&self, cx: &mut Context<Self>) -> Div {
        div()
            .w_full()
            .h_flex()
            .gap_3()
            .px_1()
            .child(
                Button::new("play")
                    .label(if self.playing { "暂停" } else { "播放" })
                    .primary()
                    .compact()
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_play(window, cx))),
            )
            .child(div().text_xs().text_color(opaque(TEXT)).child(format!(
                "{} / {}",
                fmt_time(self.time_ms),
                fmt_time(self.duration_ms)
            )))
            .child(div().flex_1())
            .child(div().text_xs().text_color(opaque(TEXT_FAINT)).child(
                if self.selected.is_some() {
                    "选中对象已锁定到检查器"
                } else {
                    "尚未选中弹幕"
                },
            ))
    }

    fn render_stats(&self, _cx: &mut Context<Self>) -> Div {
        let mut row = div().w_full().h_flex().items_center().gap_2();
        if let Some(report) = &self.report {
            row = row
                .child(self.badge(
                    format!("{} 对象", report.stats.objects),
                    opaque(TEXT_MUTED),
                    opaque(PANEL_RAISED),
                ))
                .child(self.badge(
                    format!("{} 段", report.stats.segments),
                    opaque(TEXT_MUTED),
                    opaque(PANEL_RAISED),
                ))
                .child(self.badge(
                    format!("{} 关键帧", report.stats.keyframes),
                    opaque(TEXT_MUTED),
                    opaque(PANEL_RAISED),
                ))
                .child(self.badge(
                    format!("{:.1}s", report.stats.duration_ms / 1000.0),
                    opaque(TEXT_MUTED),
                    opaque(PANEL_RAISED),
                ));
            if report.errors.is_empty() {
                row = row.child(self.badge("预算通过", opaque(PRIMARY_FG), opaque(SUCCESS)));
            } else {
                row = row.child(self.badge(
                    format!("预算错误 {}", report.errors.len()),
                    opaque(TEXT),
                    opaque(DANGER),
                ));
            }
        }
        if let Some(err) = &self.compile_error {
            row = row.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(opaque(DANGER))
                    .child(err.clone()),
            );
        }
        row
    }

    fn render_visual_inspector(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut body = div().v_flex().gap_3().p_3();
        let Some(obj) = self.selected_object() else {
            return div()
                .flex_1()
                .min_h_0()
                .v_flex()
                .items_center()
                .justify_center()
                .gap_2()
                .p_4()
                .child(
                    div()
                        .text_sm()
                        .text_color(opaque(TEXT_MUTED))
                        .child("在舞台或时间轴选择一条弹幕"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(opaque(TEXT_FAINT))
                        .child("选中后可编辑内容、字号、颜色、坐标并应用特效"),
                )
                .into_any_element();
        };

        let color = obj.base.color.to_u32();
        let kind = obj.base.kind;
        let lifetime = obj.lifetime_ms;
        let name = obj.name.clone();

        let basic_card = self
            .card()
            .child(self.section_title("基础属性"))
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        div()
                            .w(px(58.0))
                            .text_xs()
                            .text_color(opaque(TEXT_MUTED))
                            .child("内容"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.content_input)),
                    ),
            )
            .child(self.param_row("字号", format!("{:.1}%", self.font_pct), &self.font_slider))
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        div()
                            .w(px(58.0))
                            .text_xs()
                            .text_color(opaque(TEXT_MUTED))
                            .child("颜色"),
                    )
                    .child(
                        div()
                            .w(px(16.0))
                            .h(px(16.0))
                            .rounded(px(3.0))
                            .border_1()
                            .border_color(opaque(BORDER_STRONG))
                            .bg(opaque(color)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.color_input)),
                    ),
            )
            .child(self.param_row("X 坐标", format!("{:.1}%", self.x_pct), &self.x_slider))
            .child(self.param_row("Y 坐标", format!("{:.1}%", self.y_pct), &self.y_slider))
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(self.badge(
                        kind_label(kind),
                        opaque(PRIMARY_FG),
                        opaque(kind_color(kind)),
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(opaque(TEXT_FAINT))
                            .child(format!("{} · 生命周期 {}", name, fmt_secs(lifetime))),
                    ),
            );

        let actions_card = self
            .card()
            .child(self.section_title("快捷动作"))
            .child(
                Button::new("duplicate")
                    .label("复制当前弹幕")
                    .primary()
                    .compact()
                    .w_full()
                    .on_click(
                        cx.listener(|this, _, window, cx| this.duplicate_selected(window, cx)),
                    ),
            )
            .child(self.param_row(
                "复制数量",
                format!("{}", self.batch_count),
                &self.batch_count_slider,
            ))
            .child(self.param_row(
                "延迟 stagger",
                format!("{:.0}ms", self.stagger_ms),
                &self.stagger_slider,
            ))
            .child(
                Button::new("batch-clone")
                    .label("错位批量复制")
                    .outline()
                    .compact()
                    .w_full()
                    .on_click(
                        cx.listener(|this, _, window, cx| this.batch_clone_selected(window, cx)),
                    ),
            );

        body = body.child(basic_card).child(actions_card);
        for panel_index in 0..self.module_panels.len() {
            body = body.child(self.render_module_panel(panel_index, cx));
        }

        if let Some(err) = &self.compile_error {
            body = body.child(
                div()
                    .w_full()
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(opaque(DANGER))
                    .bg(palette::alpha(DANGER, 0.10))
                    .p_2()
                    .text_xs()
                    .text_color(opaque(DANGER))
                    .child(err.clone()),
            );
        }

        body = body.child(self.render_online(cx));

        div()
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .id("inspector-scroll")
            .child(body)
            .into_any_element()
    }

    fn render_module_panel(&self, panel_index: usize, cx: &mut Context<Self>) -> Div {
        let panel = &self.module_panels[panel_index];
        let manifest = &panel.manifest;
        let collapsed = panel.collapsed;
        let action_count = manifest.panel.actions.len();
        let toggle_label = if collapsed {
            format!("展开 · {action_count} 动作")
        } else {
            "收起".to_string()
        };
        let mut card = self
            .card()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .child(self.section_title(&manifest.panel.title))
                    .child(self.badge("独立模块", opaque(PRIMARY_FG), opaque(PRIMARY)))
                    .child(div().flex_1())
                    .child(
                        Button::new(format!("module-toggle-{}", manifest.id))
                            .label(toggle_label)
                            .ghost()
                            .compact()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(panel) = this.module_panels.get_mut(panel_index) {
                                    panel.collapsed = !panel.collapsed;
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(opaque(TEXT_FAINT))
                            .child(format!("{} · v{}", manifest.id, manifest.version)),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(opaque(TEXT_FAINT))
                    .child(manifest.description.clone()),
            );
        if !manifest.panel.subtitle.is_empty() {
            card = card.child(
                div()
                    .text_xs()
                    .text_color(opaque(TEXT_MUTED))
                    .child(manifest.panel.subtitle.clone()),
            );
        }
        if collapsed {
            return card.child(
                div()
                    .text_xs()
                    .text_color(opaque(TEXT_FAINT))
                    .child(format!(
                        "{} 个动作已收起 · 点击标题右侧「展开」查看全部预设",
                        action_count
                    )),
            );
        }
        for control in &panel.controls {
            let value = panel
                .values
                .get(&control.field.id)
                .copied()
                .unwrap_or(control.field.default_value);
            card = card.child(self.param_row(
                &control.field.label,
                format_module_value(&control.field, value),
                &control.slider,
            ));
        }
        if let Some(error) = &panel.error {
            card = card.child(
                div()
                    .w_full()
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(opaque(DANGER))
                    .bg(palette::alpha(DANGER, 0.10))
                    .p_2()
                    .text_xs()
                    .text_color(opaque(DANGER))
                    .child(error.clone()),
            );
        }
        // Preset packs can declare dozens of actions. A two-column wrap keeps
        // the generic module panel usable without hardcoding any module ids.
        let mut action_grid = div().w_full().h_flex().flex_wrap().gap_1();
        for action in module_actions(&manifest.panel) {
            let action_id = action.id.clone();
            let primary = action.kind == "primary";
            let button = Button::new(format!("module-action-{}-{}", manifest.id, action.id))
                .label(action.label.clone())
                .compact()
                .w_full();
            let button = if primary {
                button.primary()
            } else if action.kind == "outline" {
                button.outline()
            } else {
                button.ghost()
            };
            action_grid = action_grid.child(
                div().w(px(132.0)).child(button.on_click(cx.listener(
                    move |this, _, window, cx| {
                        this.run_module_action(panel_index, &action_id, window, cx)
                    },
                ))),
            );
        }
        card = card.child(action_grid);
        card.child(
            div()
                .text_xs()
                .text_color(opaque(TEXT_FAINT))
                .child("动作由模块清单声明 · 返回值通过接口回传"),
        )
    }

    fn render_script_panel(&self, cx: &mut Context<Self>) -> Div {
        let lines = self.source.lines().count();
        div()
            .flex_1()
            .min_h_0()
            .v_flex()
            .bg(opaque(APP_BG))
            .child(
                div()
                    .h(px(40.0))
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_b_1()
                    .border_color(opaque(BORDER))
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(opaque(TEXT_MUTED))
                            .child("脚本代码对照"),
                    )
                    .child(self.badge(
                        format!("{lines} 行"),
                        opaque(TEXT_MUTED),
                        opaque(PANEL_RAISED),
                    ))
                    .child(div().flex_1())
                    .child(
                        Button::new("reparse")
                            .label("重新解析")
                            .outline()
                            .compact()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.source = this.editor.read(cx).value().to_string();
                                if this.apply_source(cx) {
                                    this.status = "已重新解析脚本".to_string();
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .child(Textarea::new(&self.editor).h_full().w_full()),
            )
            .child(
                div()
                    .h(px(28.0))
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_t_1()
                    .border_color(opaque(BORDER))
                    .child(
                        div()
                            .text_xs()
                            .text_color(opaque(TEXT_FAINT))
                            .child("直接编辑后自动解析；视觉操作会同步回写此脚本"),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_xs()
                            .text_color(opaque(TEXT_FAINT))
                            .child(format!("{} 字节", self.source.len())),
                    ),
            )
    }

    fn render_online(&self, cx: &mut Context<Self>) -> Div {
        let hint = if self.helper.online {
            if self.helper.token_required && !self.helper.token_ok {
                "助手启用了连接密钥，请填入 Token".to_string()
            } else if !self.helper.login {
                "未登录，请打开登录页扫码或导入浏览器登录态".to_string()
            } else if self.helper.dry {
                let who = if self.helper.uname.is_empty() {
                    "已登录".to_string()
                } else {
                    format!("已登录：{}", self.helper.uname)
                };
                format!("{who} · DRY 模拟发送，不会真正发到 B 站")
            } else if self.helper.uname.is_empty() {
                "本地助手已连接，账号已登录".to_string()
            } else {
                format!("本地助手已连接，账号：{}", self.helper.uname)
            }
        } else {
            "助手未运行，可在项目根目录执行 python3 run.py dry".to_string()
        };
        let send_label = if self.manuscript.is_some() {
            if self.helper.dry {
                "发送（DRY）"
            } else if self.send_armed {
                "确认发送"
            } else {
                "发送（实发）"
            }
        } else {
            "发送"
        };
        div()
            .w_full()
            .rounded(px(5.0))
            .border_1()
            .border_color(opaque(BORDER))
            .bg(opaque(PANEL))
            .p_3()
            .v_flex()
            .gap_2()
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(self.section_title("在线发布"))
                    .child(div().flex_1())
                    .child(self.badge(
                        if self.helper.online {
                            "HELPER"
                        } else {
                            "OFFLINE"
                        },
                        if self.helper.online {
                            opaque(PRIMARY_FG)
                        } else {
                            opaque(TEXT)
                        },
                        if self.helper.online {
                            opaque(SUCCESS)
                        } else {
                            opaque(DANGER)
                        },
                    )),
            )
            .child(div().text_xs().text_color(opaque(TEXT_FAINT)).child(hint))
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Input::new(&self.bvid_input)))
                    .child(
                        Button::new("resolve")
                            .label("解析")
                            .outline()
                            .compact()
                            .on_click(cx.listener(|this, _, _, cx| this.resolve_bvid(cx))),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.token_input)),
                    )
                    .child(
                        Button::new("send")
                            .label(send_label)
                            .compact()
                            .disabled(self.manuscript.is_none())
                            .on_click(cx.listener(|this, _, _, cx| this.send_current(cx))),
                    ),
            )
            .child(
                div()
                    .min_h(px(18.0))
                    .text_xs()
                    .text_color(
                        if self.online_message.starts_with("发送失败")
                            || self.online_message.starts_with("解析失败")
                        {
                            opaque(DANGER)
                        } else {
                            opaque(TEXT_FAINT)
                        },
                    )
                    .child(if self.online_message.is_empty() {
                        "BV 解析后可发送当前脚本".to_string()
                    } else {
                        self.online_message.clone()
                    }),
            )
    }

    fn render_inspector(&self, cx: &mut Context<Self>) -> Div {
        let width = if self.mode == WorkMode::Script {
            SCRIPT_W
        } else {
            INSPECTOR_W
        };
        let mut panel = div()
            .w(px(width))
            .h_full()
            .v_flex()
            .bg(opaque(PANEL))
            .border_l_1()
            .border_color(opaque(BORDER));
        panel = panel.child(
            div()
                .h(px(44.0))
                .h_flex()
                .items_center()
                .gap_2()
                .px_3()
                .border_b_1()
                .border_color(opaque(BORDER))
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(opaque(TEXT))
                        .child(if self.mode == WorkMode::Script {
                            "脚本对照"
                        } else {
                            "检查器"
                        }),
                )
                .child(div().flex_1())
                .child(
                    div().text_xs().text_color(opaque(TEXT_FAINT)).child(
                        self.selected
                            .clone()
                            .unwrap_or_else(|| "未选择".to_string()),
                    ),
                ),
        );
        if self.mode == WorkMode::Script {
            panel.child(self.render_script_panel(cx))
        } else {
            panel.child(self.render_visual_inspector(cx))
        }
    }

    fn render_timeline(&self, cx: &mut Context<Self>) -> Div {
        let duration = self.duration_ms.max(1.0);
        let clips = match (&self.script, &self.compiled) {
            (Some(script), Some(compiled)) => ops::timeline_clips(script, compiled),
            _ => Vec::new(),
        };
        let timeline_bounds = self.timeline_bounds.clone();
        let playhead = (self.time_ms / duration).clamp(0.0, 1.0) as f32;

        let mut rows = div()
            .id("timeline-rows")
            .absolute()
            .top(px(18.0))
            .left_0()
            .right_0()
            .bottom_0()
            .overflow_y_scroll()
            .p_1()
            .v_flex()
            .gap_1();
        for (i, clip) in clips.iter().enumerate() {
            let left = (clip.start_ms / duration).clamp(0.0, 1.0) as f32;
            let width =
                ((clip.end_ms - clip.start_ms).max(80.0) / duration).clamp(0.004, 1.0) as f32;
            let selected = self.selected.as_deref() == Some(clip.name.as_str());
            let name = clip.name.clone();
            let label = format!("{}  {}", clip.name, fmt_secs(clip.end_ms - clip.start_ms));
            rows = rows.child(
                div().h(px(19.0)).w_full().relative().child(
                    div()
                        .id(format!("clip-{i}"))
                        .absolute()
                        .left(relative(left))
                        .top(px(1.0))
                        .h(px(17.0))
                        .w(relative(width))
                        .min_w(px(42.0))
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(if selected {
                            opaque(PRIMARY)
                        } else {
                            palette::alpha(PRIMARY_FG, 0.18)
                        })
                        .bg(if selected {
                            opaque(PRIMARY)
                        } else {
                            opaque(kind_color(clip.kind))
                        })
                        .px_1()
                        .h_flex()
                        .items_center()
                        .overflow_hidden()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                this.selected = Some(name.clone());
                                this.sync_inspector_fields(window, cx);
                                this.status = format!("已选中 {}", name);
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_xs()
                                .text_color(opaque(PRIMARY_FG))
                                .child(label),
                        ),
                ),
            );
        }

        div()
            .h(px(TIMELINE_H))
            .w_full()
            .v_flex()
            .bg(opaque(PANEL))
            .border_t_1()
            .border_color(opaque(BORDER))
            .child(
                div()
                    .h(px(30.0))
                    .h_flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(opaque(TEXT_MUTED))
                            .child("时间轴"),
                    )
                    .child(self.badge(
                        format!("{} CLIPS", clips.len()),
                        opaque(TEXT_MUTED),
                        opaque(PANEL_RAISED),
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(opaque(TEXT_FAINT))
                            .child("拖拽红色播放头定位 · 点击 Clip 选中弹幕"),
                    )
                    .child(div().flex_1())
                    .child(div().text_xs().text_color(opaque(TEXT)).child(format!(
                        "{} / {}",
                        fmt_time(self.time_ms),
                        fmt_time(duration)
                    ))),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .bg(opaque(STAGE_BG))
                    .on_children_prepainted(move |bounds, _, _| {
                        if let Some(b) = bounds.first() {
                            *timeline_bounds.borrow_mut() = Some(*b);
                        }
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event, window, cx| {
                            this.on_timeline_down(event, window, cx)
                        }),
                    )
                    .on_mouse_move(
                        cx.listener(|this, event, _, cx| this.on_timeline_move(event, cx)),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.on_timeline_up(cx)),
                    )
                    .child(div().absolute().top_0().left_0().size_full())
                    .children((0..10).map(|i| {
                        div()
                            .absolute()
                            .left(relative(i as f32 / 10.0))
                            .top_0()
                            .bottom_0()
                            .w(px(1.0))
                            .bg(palette::alpha(BORDER, 0.70))
                    }))
                    .child(
                        div()
                            .absolute()
                            .top(px(2.0))
                            .left(px(6.0))
                            .text_xs()
                            .text_color(opaque(TEXT_FAINT))
                            .child("00:00"),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(2.0))
                            .right(px(8.0))
                            .text_xs()
                            .text_color(opaque(TEXT_FAINT))
                            .child(fmt_time(duration)),
                    )
                    .child(rows)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(relative(playhead))
                            .w(px(1.5))
                            .bg(opaque(PLAYHEAD))
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left(px(-5.0))
                                    .w(px(12.0))
                                    .h(px(12.0))
                                    .rounded(px(2.0))
                                    .bg(opaque(PLAYHEAD))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, event, window, cx| {
                                            this.on_timeline_down(event, window, cx)
                                        }),
                                    ),
                            ),
                    ),
            )
    }

    fn render_footer(&self, _cx: &mut Context<Self>) -> Div {
        div()
            .h(px(FOOTER_H))
            .w_full()
            .h_flex()
            .items_center()
            .gap_2()
            .px_5()
            .border_t_1()
            .border_color(opaque(BORDER))
            .bg(opaque(PANEL))
            .child(
                div()
                    .text_xs()
                    .text_color(if self.compile_error.is_some() {
                        opaque(DANGER)
                    } else {
                        opaque(TEXT_MUTED)
                    })
                    .child(self.status.clone()),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .text_color(opaque(TEXT_FAINT))
                    .child(format!("{} 模块", self.module_panels.len())),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(opaque(TEXT_FAINT))
                    .child(format!("{} 帧 · 960×540 · Cairo/Pango", self.frames)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(opaque(TEXT_FAINT))
                    .child(if self.playing { "PLAYING" } else { "IDLE" }),
            )
    }
}

impl Render for Workbench {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .v_flex()
            .bg(opaque(APP_BG))
            .text_color(opaque(TEXT))
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if !this.focus_handle.is_focused(window) {
                    return;
                }
                let space = event.keystroke.key == "space"
                    || event.keystroke.key_char.as_deref() == Some(" ");
                if space && !event.keystroke.modifiers.modified() {
                    this.toggle_play(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(self.render_header(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .h_flex()
                    .child(self.render_sidebar(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .v_flex()
                            .p_4()
                            .gap_3()
                            .child(self.render_stage(cx))
                            .child(self.render_transport(cx))
                            .child(self.render_stats(cx)),
                    )
                    .child(self.render_inspector(cx)),
            )
            .child(self.render_timeline(cx))
            .child(self.render_footer(cx))
    }
}
