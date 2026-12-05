# BAS 在线工作台（GPUI Kit）执行书

> 目标：使用 `longbridge/gpui-kit` 0.12（GPUI 0.3.15）编译一个原生桌面 GUI，
> 与 `bas-moon` 仓库里的「弹幕生成测试与检验」适配实现（Rust `bas-engine`）在线联动，
> 覆盖「编辑 → 解析/预算校验 → 实时预览 → 时间轴 → 导出 → 本地助手登录/解析稿件/发送」全链路。

## 0. 结论先行

- 交付物是新 crate：`gui/`（包名 `bas-workbench`），不修改引擎目录 `rust/` 的扁平结构。
- 所有弹幕计算与渲染来自 `bas-engine`；GUI 不重写时间轴、不调用浏览器 `bas.js`。
- 「在线」通过仓库自带本地助手 `server/`（`127.0.0.1:8767`）完成：
  扫码登录、BV 稿件解析、按 72s 限频发送、任务进度。
- 验收以「真实编译 + Xvfb 窗口截图 + 引擎帧像素比对 + 助手 API 联通」四项证据为准。

## 1. 环境与前置条件

| 项 | 本机状态 | 说明 |
|---|---|---|
| OS | Debian 13 (trixie), x86_64 | 容器/工作站 |
| Rust | 1.100.1 stable (rustup) | 原系统 1.85 太旧；GPUI 依赖要求 ≥1.92 |
| 图形 | Xvfb :99 + Mesa lavapipe | `libvulkan.so.1` 与 `lvp_icd.json` 存在 |
| 文本 | Cairo 1.18 / Pango 1.56 / Noto CJK | 与浏览器同源字体栈 |
| 助手 | Python 3，`python3 run.py dry` | 干跑不调用 B 站，1s/条 |

安装/检查命令：

```bash
rustup default stable && rustc --version        # 1.100.1
pkg-config --modversion cairo pangocairo-1.0     # 1.18 / 1.56
fc-list :lang=zh | head                          # Noto Sans CJK
ls /usr/share/vulkan/icd.d/lvp_icd.json         # 软件 Vulkan
```

## 2. 目录与文件职责

```text
gui/
├─ Cargo.toml          # gpui-kit 0.12 + bas-engine(path ../rust) + image + serde_json
├─ Cargo.lock          # 锁定依赖（含 GPUI 快照）
├─ PLAN.md             # 本执行书
├─ README.md           # 交付说明（运行、截图、在线流程、限制）
├─ API-NOTES.md        # 子智能体核验的 GPUI 0.12 API 笔记（源文件行号引用）
├─ run.sh              # 一键 Xvfb 启动 + 截图辅助脚本
└─ src/
   ├─ main.rs          # 应用入口：gpui_kit::init、暗色主题、1440×900 窗口
   ├─ workbench.rs     # 视图与状态机：编辑器/预览/时间轴/统计/在线面板
   ├─ engine.rs        # bas-engine 适配：compile_source、Cairo 帧 → GPUI RenderImage(BGRA)
   └─ online.rs        # 本地助手 HTTP 客户端（TcpStream 手写 HTTP/1.1）
```

## 3. 状态机与数据流

```text
TextareaState(脚本)
   │ InputEvent::Change
   ▼
compile_source() ── Parser → validate_script → compile → check_compiled
   │  Ok(Compiled, CheckReport)                  │ Err(message + line:col)
   ▼                                             ▼
Compiled + duration_ms                       错误横幅（保留上一帧）
   │
   ├─ refresh_preview(): CairoRenderer.draw(t) → rgba() → R/B 交换 → RenderImage
   │
   ├─ SliderState(0..13000ms) ←拖动→ time_ms → refresh_preview
   │
   └─ 播放任务（30 FPS）：cx.spawn + timer(33ms) + update_window → tick_playback
```

在线数据流：

```text
GET  /api/session（4s 轮询，公开） → 助手在线/DRY/登录/tokenOk/job
GET  /resolve?bvid=BV...（X-BAS-Token） → 标题/时长/cid/UP
POST /send {bvid,cid,chunks:[{progress,text}]} → job
GET  /progress?job=... → sent/total/state
```

## 4. 分阶段执行步骤（含验收）

### 阶段 A：环境与依赖（已完成）
1. `rustup default stable`（1.100.1）。
2. `cargo check` 通过 gpui-kit hello world；记录首次编译 4m41s。
3. 核验 Vulkan/ICD、Cairo/Pango、Noto CJK 字体。

**验收**：`cargo check` 退出码 0；`rustc --version` ≥1.92。

### 阶段 B：引擎适配（已完成）
1. `engine::compile_source`：`Parser::parse` → `validate_script` → `compile(960,540)` → `check_compiled(Modern)`。
2. `EnginePreview` 复用 `CairoRenderer`，每帧 `draw` + `rgba`。
3. **关键点**：Cairo 输出 RGBA，GPUI `RenderImage` 要求 BGRA，逐像素 `swap(0,2)`。
4. 帧尺寸 960×540，背景 `#0b0f14`，文字阴影开启。

**验收**：`cargo test`（引擎 12 项）+ GUI 首帧与 `bas-rs render` PNG 视觉一致（像素 MAE < 2）。

### 阶段 C：界面（已完成代码，待截图验收）
1. 顶栏：标题、助手状态灯、登录态、导出 PNG、打开登录页。
2. 左栏：脚本路径 + 打开/保存 + 多行 `Textarea` + 载入示例。
3. 右栏：16:9 预览、播放/暂停、0–13s 滑块、对象/字节/段/时长/预算徽章。
4. 底部：编译状态 + 帧计数 + 引擎标识。
5. 在线面板：BV 输入、解析稿件、发送当前脚本、Token 输入、助手提示。

**验收**：1440×900 窗口在 Xvfb 下截图，无黑屏、无布局溢出、CJK 正常。

### 阶段 D：在线联动（已完成代码，待联调）
1. 启动 `python3 run.py dry`，GUI 轮询 `/api/session` 应显示「助手在线 · DRY」。
2. 输入合法 BV → `/resolve` → 显示标题/时长/cid。
3. 发送当前脚本 → `/send` → 返回 job → `/progress` 轮询。
4. 助手未启动时：状态「助手离线」，所有网络按钮返回明确错误，不 panic。

**验收**：dry 模式下完整走通 resolve→send→progress；真实发送需用户登录态与 BV，默认不触发。

### 阶段 E：构建与交付
1. `cargo build --release`（LTO 由依赖决定；预留 20 分钟）。
2. `./run.sh` 启动 Xvfb + 助手 + GUI，`import -window` 截图。
3. 导出当前帧 PNG（GUI 按钮）+ 生成 demo GIF/MP4 预览。
4. 写 README（构建、运行、在线、限制）。
5. `present` 截图、二进制、README、demo 预览。

## 5. 验收矩阵

| # | 检查 | 命令/证据 | 通过标准 |
|---|---|---|---|
| 1 | Rust 编译 | `cd gui && cargo build --release` | 退出码 0 |
| 2 | 引擎单测 | `cd rust && cargo test` | 12 passed |
| 3 | 窗口启动 | Xvfb :99 + `./target/release/bas-workbench` | 进程存活 ≥5s，无 panic |
| 4 | 截图 | `import -display :99 -window <id> shot.png` | 非全黑，UI 完整 |
| 5 | 帧一致 | GUI 导出 PNG vs `bas-rs render` | 同尺寸 MAE < 2 |
| 6 | 助手联通 | `curl /api/session` + GUI 状态 | 显示在线/DRY |
| 7 | 解析稿件 | 合法 BV + token | 展示标题/cid |
| 8 | 发送 dry | `/send` | 返回 job，进度可查 |
| 9 | 错误路径 | 助手停止 + 非法脚本 | 明确错误，UI 不崩 |

## 6. 风险与对策

| 风险 | 影响 | 对策 |
|---|---|---|
| GPUI 依赖要求新 Rust | 编译失败 | rustup stable 1.100.1 |
| GPUI 无 GPU | 窗口黑屏 | Xvfb + lavapipe；`ZED_HEADLESS` 必须 unset |
| RenderImage 通道序 | 红蓝互换 | 已做 BGRA swap，像素比对验证 |
| 真实发送误触 | 账号风险 | 实发需二次确认；dry 模式明确标识 |
| 助手 token | 401 | 自动读 `var/log/helper.token`，UI 可覆盖 |
| 大依赖编译慢 | 交付延迟 | 后台编译 + 子智能体并行研究 API |

## 7. 子智能体分工

| 角色 | 任务 | 产出 |
|---|---|---|
| `gpui-api-research` | 阅读 registry 源码，核验图像/编辑器/滑块/定时器/窗口/后端 API | `API-NOTES.md`（55KB，含文件行号） |
| lead | 架构、编码、编译、联调、验收 | `gui/` 全部源码与证据 |
| 验收子智能体（按需） | 独立运行构建/截图/比对，挑刺 | 验收报告 |

> 子智能体模型：本会话仅暴露 `muai/cn:deepseek-v4.1-flash`，已优先用于 API 研究；
> “hy4” 在当前 provider 列表中不存在，无法指定。

## 8. 已知边界

- GUI 是原生桌面应用（X11/Wayland），不是浏览器网页；「在线」指连接本地助手与 B 站账号链路。
- 文件打开采用路径输入，未接系统文件选择器（减少依赖与平台差异）。
- 助手 HTTP 请求在 UI 线程同步执行（仅 loopback，通常 <10ms；B 站解析可能数百 ms）。
- 预览 30 FPS；导出 PNG 为 1920×1080，帧序列/GIF 导出暂由 CLI 完成。
- 引擎自身的 BAS 子集限制（easing 线性、rotateX/Y 不渲染等）继承自 `rust/README.md`。
