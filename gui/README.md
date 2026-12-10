# BAS 在线工作台（GPUI Kit）

用 [longbridge/gpui-kit](https://github.com/longbridge/gpui-kit) 0.12 构建的原生桌面工作台，
对接 `bas-moon/rust` 的 **BAS 引擎（bas-engine）**，把「可视化剪辑 → 脚本对照 → 解析/预算校验 →
实时预览 → 时间轴播放 → 特效生成 → PNG 导出 → 本地助手登录/解析稿件/发送」串成一条可操作的 GUI 链路。

当前版本是面向弹幕的**视频剪辑器式工作台**：左侧对象列表、中央 16:9 预览舞台、右侧检查器、
底部时间轴；支持点击选中、拖拽改写起点坐标、播放头拖拽、错位批量复制，以及通过
独立进程模块加载的参数化乱飞轨迹和 **1040 个命名预设**（36 个 `preset-*` 模块：
16 个经典模块 × 15 + 20 个主题模块 × 40）。

![可视化剪辑](assets/visual-editor.png)

![脚本代码对照](assets/script-compare.png)

![独立乱飞模块](assets/module-fly-demo.png)

![预设模块面板](assets/preset-module-demo.png)

![主题预设库](assets/preset-library.png)

> 截图来自实际 Xvfb 窗口，不是设计稿；预览是 `bas-engine` 实时 Cairo/Pango 渲染。
> 莫奈色系、4–6px 微圆角、无纯黑底、无 emoji 图标。完整色板见 `MONET-DESIGN.md`。

## 为什么不是「套壳」

- 编辑器里的 `.bas` 直接交给 `bas_engine::Parser::parse` → `compile` → `check_compiled`，
  没有调用浏览器 `bas.js`，也没有预渲染视频。
- 预览每一帧调用 `bas_engine::render::CairoRenderer::draw` + `rgba()`，再把像素上传给 GPUI。
  播放 30 FPS（`cx.spawn` + 33ms timer），截图时状态栏可见累计帧数。
- 导出 PNG 走 `bas_engine::render::render_png`，与 CLI `bas-rs render` 同引擎、同参数。

## 功能

| 区域 | 能力 |
|---|---|
| 预览舞台 | 960×540 Cairo/Pango 实时帧、16:9、点击命中选中、选中框、拖拽回写坐标 |
| 对象列表 | 全部弹幕对象、类型、内容摘要、生命周期、点击切换选中 |
| 检查器 | 内容、字号、颜色、X/Y 坐标；复制、错位批量复制 |
| 模块面板 | 启动时发现 `modules/index.json`，按模块清单声明动态渲染数字字段与动作；当前 37 个模块；动作按钮两列换行，适配每模块 40 个动作 |
| 乱飞参数 | 由 `fly-danmaku` 模块声明：最小/最大角度、距离、持续时间、自旋速度、散射份数、随机种子、换方向 |
| 预设模块 | 36 个 `preset-*` 模块：16 个经典模块每模块 15 个、20 个主题模块每模块 40 个；共享 `preset-pack` Rust 效果引擎，共 1040 个预设 |
| 时间轴 | 播放/暂停（Space）、红色播放头拖拽、全部 Clip、点击 Clip 选中 |
| 脚本对照 | 可视化操作实时回写 BAS 源码；可直接编辑并重新解析 |
| 校验 | 对象/字节/段/关键帧/时长徽章，Modern 512/108KB/13s 预算 |
| 文件 | 相对/绝对路径打开、保存（默认 `rust/demo.bas`）、载入示例 |
| 导出 | 1920×1080 PNG（当前时间点），输出到 `var/shots/` |
| 在线 | 本地助手状态、扫码登录入口、BV 解析、发送当前脚本、任务进度 |

## 独立模块架构

完整模块开发接口（`module.json` schema、`bas-module/1` JSON Lines、生命周期、超时、
安全约束、最小骨架、测试清单）见 [`../modules/README.md`](../modules/README.md)。
全部预设的名称、模块 id 与动作 id 见 [`../modules/PRESETS.md`](../modules/PRESETS.md)。

乱飞弹幕不是工作台里的分支逻辑，也不是 `bas-engine` 的编译期内置功能。它是一个独立
crate + 独立进程：

```text
modules/
├─ index.json                    # 模块目录清单
└─ fly-danmaku/
   ├─ module.json                # 能力、面板字段、动作、可执行文件路径
   ├─ src/fly.rs                 # 乱飞业务纯函数
   ├─ src/lib.rs                 # JSON Lines 协议：describe / invoke
   ├─ src/main.rs                # stdin/stdout 模块服务
   ├─ tests/fly.rs               # 8 项测试
   └─ target/release/bas-module-fly-danmaku
```

启动流程：

1. `gui/src/module_host.rs::ModuleHost::discover` 读取 `modules/index.json`；
2. 逐个读取 `module.json`，按 `panel.fields` / `panel.actions` 动态生成滑杆和动作按钮；
3. 启动时只登记清单；首次点击动作在后台线程启动模块进程，发送 `{"method":"describe"}`，
   校验 `bas-module/1` 协议和模块 id（握手 1s、调用 2s 超时，超时会杀进程）；
4. 点击动作时发送 `{"method":"invoke","action":"<清单 action id>","context":{script, selected, stage_w, stage_h, params}}`；
5. 模块在自己的进程内解析 AST、计算轨迹、序列化 BAS，返回 `script / selected / focus_time_ms / status`；
6. 工作台只安装返回的新脚本并刷新舞台，不理解任何乱飞参数。

「换一个方向」同样走接口：清单声明 `action.id = "reroll"`，模块返回 `params.seed`，宿主
只把返回值写回清单声明的字段。新增模块只需增加一个 `module.json` + 可执行文件，并在
`modules/index.json` 登记，不需要改 `workbench.rs`。v1 支持 `kind:"number"` 字段；不支持的
字段类型会在加载阶段明确报错。父级子对象暂不支持乱飞，模块会返回明确错误，避免把舞台
百分比写进父级局部坐标。

![模块面板由清单生成](assets/module-panel.png)

## 可视化剪辑与后端硬路径

前端保持零业务计算：舞台命中、选中框、时间轴 Clip、复制、错位延迟全部由 `rust/` 的
`bas-engine` 纯函数完成；乱飞轨迹由独立模块进程完成。GUI 只负责渲染、转发参数和接收模块
返回的新脚本，不包含任何角度/距离/随机数计算。

| 前端动作 | 真实硬路径 |
|---|---|
| 复制当前弹幕 | `bas_engine::ops::duplicate_element(&mut script, id, dx, dy)` |
| 错位批量复制 | `bas_engine::ops::batch_clone_element(&mut script, id, count, step_x, step_y, stagger_ms)` |
| 拖拽回写坐标 | `bas_engine::ops::set_position(&mut script, id, x_pct, y_pct)` |
| 内容/字号/颜色 | `bas_engine::ops::set_content / set_font_size / set_color` |
| 模块发现/握手 | `gui/src/module_host.rs` 读取 `modules/index.json`、`module.json`，启动进程并 `describe` |
| 单条/多条乱飞 | JSON `invoke(apply)` → `modules/fly-danmaku` 内部的 `fly::apply_custom_angle_fly / apply_burst_fly` |
| 换方向 | JSON `invoke(reroll)` → 模块返回 `params.seed`，工作台只更新字段 |
| AST 回写脚本 | `bas_engine::serialize::to_source(&script)` |
| 舞台命中/选中框 | `bas_engine::ops::hit_test / layout_boxes` |
| 时间轴 Clip | `bas_engine::ops::timeline_clips(&script, &compiled)` |

`rust/ops.rs`、`rust/serialize.rs` 直接操作现有的 `Script / Def / Chain / Segment`，没有
第二套弹幕数据模型。乱飞逻辑已经整体移出引擎，位于独立的
`modules/fly-danmaku` crate；它同样复用 `bas_engine::ast / ops / serialize`，不复制模型。

## 构建

### 环境

- Rust **1.100.1 stable**（GPUI 依赖要求 ≥ 1.92；系统自带 1.85 不够）
- Linux 系统库：Cairo、Pango、fontconfig、freetype、xkbcommon、xkbcommon-x11、X11/Wayland
- 无 GPU 时用 Xvfb + Mesa lavapipe（本机验证环境）

Debian/Ubuntu 参考：

```bash
sudo apt install build-essential pkg-config libcairo2-dev libpango1.0-dev \
  libfontconfig1-dev libfreetype-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libx11-dev libwayland-dev libvulkan1 mesa-vulkan-drivers xvfb \
  xdotool imagemagick
rustup default stable
# 本机 PATH 若仍指向系统 1.85，用登录 shell 或显式加载 rustup：
source "$HOME/.cargo/env"
cargo --version   # 应为 1.100.1 或更高（GPUI 依赖要求 ≥1.92）
```

### 编译与测试

```bash
cd modules/fly-danmaku
cargo build --release --locked   # 独立模块，产物 530 KB 左右
cargo test --locked              # 8 项模块测试：轨迹、确定性、协议

cd ../preset-pack
cargo build --release --locked   # 36 个预设模块共享引擎
cargo test --release             # 5 passed：经典 16 × 15 + 主题 20 × 40 全量编译
cd ../..
python3 tools/gen_preset_modules.py   # 生成 16 个经典 module.json，并自动调用主题生成器

cd gui
cargo build --release --locked   # 首次会编译整个 GPUI 依赖树，约 10–20 分钟
cargo test                       # GUI crate 自身：2 项模块进程生命周期/坏协议回归测试
cd ../rust && cargo test         # 引擎 15 项单测 + 12 项 ops 集成测试
```

产物：`gui/target/release/bas-workbench`、`modules/fly-danmaku/target/release/bas-module-fly-danmaku`
以及 36 个 `modules/preset-*/target/release/preset-*`。安装包：
`packaging/build-deb.sh` → `dist/bas-workbench_0.3.0_amd64.deb`。预设分发包：
`tools/package_presets.py` → `dist/bas-workbench-presets-0.3.0.zip`。

## 运行

```bash
cd gui
./run.sh                      # 无桌面/远程：自动启动空闲 Xvfb (:99+) + GUI；默认真实发送
./run.sh screenshot out.png   # 无头截图后退出（自动 DRY）
DISPLAY_SERVER=1 ./run.sh              # 纯 Wayland（Niri/Sway/GNOME Wayland）
DISPLAY=:0 DISPLAY_SERVER=1 ./run.sh   # X11 / Xwayland
```

普通启动时如果助手尚未运行，`run.sh` 会以真实发送模式启动；显式 `DRY=1 ./run.sh` 可强制
模拟发送。已有 `python3 run.py dry` 助手不会被自动重启，GUI 顶部和在线面板会显示 DRY 提示。

纯 Wayland 终端若没有继承会话环境，先执行：

```bash
export XDG_RUNTIME_DIR=/run/user/$(id -u)
export WAYLAND_DISPLAY=wayland-1   # 用 ls "$XDG_RUNTIME_DIR"/wayland-* 确认
```

桌面终端如果没设置 `DISPLAY`，先执行 `export DISPLAY=:0`（Niri/Xwayland 常见）再启动。
不要把 `run.sh` 用 `sudo` 跑；助手和 GUI 应以桌面用户身份运行。
演示/性能基准可加 `BAS_AUTOPLAY=1`，启动后自动播放。

手动运行（已有桌面）：

```bash
cd gui
./target/release/bas-workbench
```

如果窗口黑屏：确认 `ZED_HEADLESS` 未设置、`DISPLAY` 指向有效 X server；GPUI 0.3.15 不认
`WINIT_UNIX_BACKEND`。

## 在线助手

工作台连接仓库自带 `server/`（`127.0.0.1:8767`），不直接接触 B 站接口。

```bash
cd bas-moon
python3 run.py start    # 实际使用：真实发送，默认 72s/条
python3 run.py dry      # 备选：不调 B 站，1s/条，适合验证 UI（截图使用）
```

使用步骤：

1. 启动助手；工作台右上角显示「助手在线 · DRY/实发」。
2. 点「打开登录页」扫码登录，或切到「手机号登录」导入浏览器登录态。
   登录页会扫描 Firefox / Chrome / Edge / Chromium 的 profile；Chrome/Edge 的
   Linux `v10` cookie 会自动尝试系统密钥环和 `peanuts` 回退。助手从 root 启动时
   会自动扫描本机普通用户目录，不再只查 `$HOME`。若助手设置了 `BAS_TOKEN`，
   登录页会提示填连接令牌，令牌只走 `X-BAS-Token` 请求头。
3. 在「在线发布」输入 BV 号 → 「解析 BV 稿件」→ 显示标题/时长/cid。

![浏览器登录态导入](assets/browser-login.png)
4. 调整播放时间（即弹幕 `progress`）→「发送到稿件」。
   - **DRY** 模式：直接排队模拟发送。
   - **实发**模式：第一次点击进入 10 秒确认窗口，按钮变为「确认发送」，再次点击才提交，
     避免误触。
5. 面板显示任务 id 与 `已发/总数` 进度。

Token：助手启用连接密钥时，工作台自动读取 `var/log/helper.token`；也可在 Token 输入框覆盖。
所有敏感请求通过 `X-BAS-Token` 请求头发送，不放在 URL。

### 登录后发送不了/没有反应

1. 看顶部状态：应显示 `已登录 · 用户名`；如果仍是 `未登录`，重新打开登录页完成扫码或 browser
   profile 导入。
2. 看顶部是否显示 `DRY`：`DRY` 是模拟发送，不会真正发到 B 站。普通 `./run.sh` 在助手未运行时
   会以实发模式启动；如果你之前手动运行过 `python3 run.py dry`，先执行
   `python3 run.py stop && python3 run.py start`，再重新打开工作台。
3. 右键/顶部「账号」可以重新打开登录页；登录页里可以注销后重登。
4. 实发模式有 10 秒二次确认：第一次点击「发送（实发）」只是进入确认，第二次点击「确认发送」才提交；
   顶部/在线面板会显示任务进度。
5. 如果提示 `助手未运行`，在项目根目录执行 `python3 run.py start`，或直接重新执行 `gui/run.sh`。

## 目录

```text
gui/
├─ Cargo.toml           # gpui-kit 0.12 + bas-engine(path ../rust) + image + serde_json
├─ src/main.rs          # 应用入口：gpui_kit::init、暗色主题、1440×900 窗口
├─ src/workbench.rs     # 可视化工作台：舞台、检查器、时间轴、脚本对照、在线面板
├─ src/module_host.rs   # 通用 JSON Lines 模块宿主：发现、握手、调用、参数回传
├─ src/palette.rs       # 莫奈色系主题（非纯黑、4–6px 微圆角）
├─ src/engine.rs        # bas-engine 适配 + Cairo RGBA→GPUI BGRA 转换
├─ src/online.rs        # 本地助手 HTTP/1.1 客户端（TcpStream，无额外 HTTP 依赖）
├─ assets/              # 截图、导出对比、浏览器登录态截图
├─ API-NOTES.md         # GPUI 0.12 基础 API 笔记（源码行号）
├─ API-INTERACTION-NOTES.md # 拖拽/键盘/滚动交互 API 核验
├─ MONET-DESIGN.md      # 莫奈色系与微圆角视觉规范
├─ PLAN.md              # 详细执行书/验收矩阵
└─ run.sh               # Xvfb + 助手 + GUI + 截图
```

## 已验证

| 项 | 结果 |
|---|---|
| `cargo build --release` | release 产物构建成功（见 `target/release/bas-workbench`） |
| `cd ../rust && cargo test` | **15 unit + 12 ops passed; 0 failed** |
| `cd ../modules/fly-danmaku && cargo test` | **8 passed; 0 failed** |
| `cd ../modules/preset-pack && cargo test --release` | **5 passed; 0 failed**（16 个经典模块 × 15 + 20 个主题模块 × 40） |
| 预设协议巡检 | `python3 tools/check_presets.py` → **36 模块 / 1040 动作 / 0 失败** |
| 预设预算巡检 | 默认档最坏 **26 对象 / 37,145 字节 / 3,900 ms**；压力档 **49 对象 / 99,706 字节 / 11,760 ms** |
| 模块加载 | 启动显示 `已发现 37 个模块`（36 个预设模块 + `fly-danmaku`）；首次点击动作启动独立进程并通过 `describe` 握手 |
| 模块调用 | 点击「应用乱飞效果」生成 3 条散射，节点从 5 → 8，时间轴新增 3 个 Clip |
| Xvfb 启动 | 1440×900 窗口正常显示，CJK/emoji/中文排版正常 |
| 原生 Wayland | Niri 下窗口 PID 直接属于 bas-workbench（非 Xwayland），启动约 0.36 s（热）/1.4 s（首次） |
| 播放 | 30 FPS 循环，截图状态栏 52–60 帧；时间轴/画面同步 |
| 解析错误 | 非法脚本显示 `expected a value, found } (1:24)`，保留上一帧，不崩溃 |
| 导出 PNG | 输出 1920×1080；与 `bas-rs render --at 3150` 对比 MAE≈0.0016（0.41/255） |
| 助手状态 | 显示「助手在线 · DRY · 1s」 |
| BV 解析 | `BV1KQns6TEJG` → 标题/UP/147.0s/cid 42969858177 |
| DRY 发送 | 任务 `63b91771`，`已发 1/1 · done` |
| 浏览器登录态 | Firefox / Edge profile 均被发现；Firefox 导入后 `/api/session` 返回 `isLogin:true` |

对比图：`assets/export-3150.png`（GUI 导出）与 `assets/cli-3150.png`（CLI 渲染）。
录屏：`assets/demo.gif` / `assets/demo.mp4`（1440×900，release 版，播放 0→6s 循环）。

## 已知限制

- 原生桌面应用（X11/Wayland），不是浏览器网页；「在线」指本地助手 + B 站账号链路。
- 浏览器登录态导入在本地助手的 `/login` 页面完成，GUI 用系统默认浏览器打开它，不自带 WebView。
- Chromium 系 Linux `v10` cookie 可自动解密；Windows DPAPI / macOS Keychain / Chromium `v20`
  需要浏览器自身密钥，当前未做自动解密，请用 Firefox 导入或扫码。
- 文件打开使用路径输入，未接系统文件选择器。
- 助手请求在 UI 线程同步执行（仅 loopback；B 站解析可能数百 ms），未做后台线程池。
- 预览固定 30 FPS；如需 60 FPS 可改 `tick_playback` 的 33ms 定时。
- 引擎能力边界继承 `rust/README.md`：easing 线性、Cairo 预览只渲染 `rotateZ`
  （`rotateX`/`rotateY` 仅解析和采样）、path 只平移等。
- GUI 未实现帧序列/GIF 导出；可用 `bas-rs frames` CLI。
- 父级子对象（如 `parent = "ring"` 的 `orbit`）的命中框已按父级矩阵级联计算；舞台拖拽只对根对象开放，子对象坐标需通过父级或脚本调整，避免把父级百分比误写成舞台百分比。
- `fly-danmaku` v1 同样不接受 `parent` 非空对象；模块会返回明确错误，而不是生成错位的舞台百分比。
