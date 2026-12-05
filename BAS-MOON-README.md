# BAS Studio · B 站高级弹幕（mode=9）工作台

把 BAS 脚本（`def text` + `set/then set`）包装成可视化编辑：拖字幕、摆位置、加效果、生成脚本、扫码登录后按 72s 限频直接发到稿件。

```
bas-moon/
├─ rust/                 **Rust 原生引擎**（单 crate，扁平；见 rust/README.md）
├─ bas-studio/studio/offline/  **主入口**：BAS-Studio.html（离线插件版，双击即用；详见其 README）
│                             editor/ plugin-host/ project/ publish/ plugins/ release/ tools/
├─ studio/               旧版/参考实现（浏览器直接打开，无需构建；仅回归/参考用）
│   ├─ index.html        旧版单文件生成器（非主入口）
│   ├─ vendor/           bas.js（官方引擎）+ jquery.min.js（引擎依赖）
│   ├─ assets/demo.srt   示例字幕
│   ├─ docs/RULES.md     BAS 规则总结（语法/坑/预算/接口/配方）
│   └─ docs/使用说明.md   旧版界面功能说明
├─ run.py                跨平台统一入口（start/dry/stop/status/log/clean/doctor/check/profile-clean）
├─ run.sh                bash 便捷封装（等价命令）
├─ server/               本地助手（127.0.0.1:8767）
│   ├─ __main__.py       python3 -m server
│   ├─ config.py         路径/端口/限频/Origin+Host 白名单（唯一配置源）
│   ├─ httpd.py          路由 / CORS+Host 校验 / token（全端点一致）
│   ├─ auth.py           扫码登录会话（只在内存）
│   ├─ bili.py           B 站接口封装
│   ├─ browser.py        Firefox/Chrome/Edge profile 扫描 + Chromium v10 解密 + 路径白名单
│   ├─ store.py          系统密钥环（secret-tool / keychain，自动降级）
│   ├─ jobs.py           72s 限频发送队列（可打断停止 + 内存缓存）
│   ├─ cleanup.py        可选超期产物清理
│   └─ web/              登录页 / 状态页 / 二维码库
├─ pipeline/             生产流水线（按需用）
│   ├─ _paths.py         统一路径常量（与 cwd/OS 无关）
│   ├─ base.py           场景 DSL（原 gen2）
│   ├─ generate.py       manifest + .bas 生成
│   ├─ preflight.py      官方引擎预检
│   ├─ send.py           按 manifest 交给助手发送
│   ├─ verify.py         真机逐幕采样
│   ├─ rollback.py       删除已发弹幕
│   └─ analyze_*.py      画面坐标 / 文字框测量
├─ data/                 输入与产物
│   ├─ scenes/           每条弹幕的 .bas 原文
│   ├─ manifest.json     序号 / 时间 / 对象数 / 字节数
│   ├─ subs/ video/ frames/
│   └─ textgeom.json screen_map.json layout.json
├─ var/                  运行时产物
│   ├─ log/              **仅不可再生记录**：dmid 落盘（rollback 凭据），迁移时单独成包
│   ├─ shots/            截图
│   └─ firefox-profile/  调试用浏览器 profile（含凭据；只由 run.py profile-clean 显式处理）
├─ tests/                自动化自检
│   ├─ test_core.py      无浏览器/网络核心单测（run.py check 必检）
│   ├─ test_pipeline.py  pipeline 纯逻辑单测
│   ├─ test_main_entry.py 主入口契约单测
│   ├─ c.py / bidi.py    BiDi 代理客户端与常量源
│   ├─ harness/          官方引擎预检页
│   ├─ browser/          24 个旧版浏览器用例（BiDi 驱动 Firefox；`c.STUDIO_URL` 指旧版）
│   └─ probes/           6 个探针/像素对拍脚本（local_render + probe_* + verify_pixels）
├─ tools/migrate.py      工作区迁移工具（plan / pack / apply / verify / smoke）
├─ docs/                 文档
│   ├─ HANDOVER.md       活跃手册（路径/工具/自检/坑；test_core.py 按固定路径校验）
│   └─ reports/          6 份阶段性报告（审查/优化/迁移/主线/目录重构，见其 README）
├─ archive/              **历史归档**（不迁移、不维护）：legacy / tests-legacy / studio-legacy / reports-v1-v3 / phys-lab / subs-temp / migrate-old
├─ bas-studio/           **主入口产品线**：迁移只带 studio/offline/ 与 tests/offline/（约 1MB）
│                        其余 firmware/（2.7G）、HANDOVER.md（家庭网络凭证）、design/、.agent-teams/ 一律不带
└─ .workbuddy/           智能体工作记忆（本地，不迁移）
```

## 快速开始

1. **启动助手**（仓库任意目录均可）：
   ```bash
   python3 run.py start     # 真实发送，间隔 72s（跨平台，Windows/macOS/Linux 通用）
   python3 run.py dry       # 干跑：不调 B 站，1s 一条，用于试 UI
   python3 run.py status    # 看登录态 / 端口 / 是否有任务在跑
   python3 run.py stop      # 停掉
   python3 run.py doctor    # 环境自检（Python/浏览器/密钥环/端口一次看清）
   python3 run.py check     # 提交前一键检查（离线；失败退出码非 0，可直接进 CI）
   python3 run.py clean     # 清理超期运行时产物（默认保留 7 天）
   ```
   bash 用户也可用 `./run.sh [start|dry|stop|status|log|clean|doctor|check]`（功能等价）。

   `profile-clean` 是独立的调试 profile 清理入口，默认只预演：
   ```bash
   python3 run.py profile-clean                # 只看路径/体量/计划，零改动
   python3 run.py profile-clean --yes          # 原子改名到 var/firefox-profile.bak（可回滚）
   python3 run.py profile-clean --yes --purge  # 永久删除 .bak，不可恢复（建议等待 7 天）
   ```
   `clean` / `BAS_CLEANUP=1` 永不触碰 firefox-profile；只有 `profile-clean` 能处理它。
2. **打开编辑器（主入口）**：浏览器打开 `bas-studio/studio/offline/BAS-Studio.html`（Edge/Chrome 推荐，双击即可；用法见其 README）。
   助手启用连接密钥时，在编辑器底部「输出 → 一键发送」弹窗的「本地助手连接密钥」框填入启动助手时给出的密钥；
   主入口把助手地址固定为 `http://127.0.0.1:8767`，不从 URL 读取 token。
   `studio/index.html` 是旧版/参考实现，只在回归旧用例时打开；其 `?helper=…&token=…` 传参方式仅对旧版有效。
3. **登录**：打开 <http://127.0.0.1:8767/login>，两种方式：
   - **扫码**：手机 B 站 App 扫一下即登录（最稳）。
   - **手机号**：B 站网页版短信接口强制极验、且极验只认 bilibili.com 域名，本地页面过不了；
     所以做成「在浏览器里用手机号登录 B 站 → 回来点『导入登录态』」，助手只读你选中的那个
     Firefox / Chrome / Edge / Chromium profile 的 bilibili cookie，读完即进内存。
     Chrome/Edge 的 Linux `v10` cookie 会自动尝试系统密钥环和 Chromium 的 `peanuts` 回退
     （解密调用系统的 `openssl`）；助手从 root 启动时也会扫描本机普通用户的 profile。
     Windows DPAPI / macOS Keychain / Chromium `v20` 需浏览器自身密钥，暂不支持自动解密，
     请用 Firefox 导入或扫码。
   默认**不落盘**；勾「记住这台设备」才把会话写进系统密钥环（libsecret / `secret-tool`），
   下次启动自动恢复，随时可点「退出登录」清掉。
4. **发送**：编辑器里「生成脚本」→「一键发送」→ 填 BV 号 →「解析稿件」→「开始发送」。

## Rust 原生引擎（bas-rs）

`rust/` 是一个**单 crate、扁平目录**的 BAS 引擎实现：词法/语法解析、时间轴编译、预算校验、
parent 级联、Cairo/Pango 原生 PNG 渲染和纯 Rust SVG 输出都在同一个 crate 根目录，没有
嵌套子 crate，也没有第三方 Rust 依赖。

```bash
cd rust
cargo test
cargo build --release
./target/release/bas-rs check ../data/scenes/s1.bas
./target/release/bas-rs render ../data/scenes/s1.bas --at 1000   --out /tmp/frame.png --width 1920 --height 1080 --bg 0x0b0f14
./target/release/bas-rs bench ../bas-studio/design/astro-fluid/build_fluid2.bas   --frames 1200 --render --json
```

它按 `studio/vendor/bas.js` 的实际语义实现：transform 通道重置、`content`/`fontSize`
在段开始时瞬变、parent 内容盒百分比、对象 `duration` 兜底寿命。详细 API、性能数据和
当前边界见 [`rust/README.md`](rust/README.md)。

### GPUI 在线工作台（gui/）

`gui/` 是用 [GPUI Kit](https://github.com/longbridge/gpui-kit) 0.12 构建的原生桌面工作台，
直接依赖 `rust/` 的 `bas-engine`：左侧编辑 `.bas`，右侧实时预览，时间轴播放/拖动，
可导出 1920×1080 PNG，并连接本仓库 `server/` 助手完成「解析 BV 稿件 → 发送当前脚本」。

```bash
cd gui
cargo build --release
./run.sh                    # 当前 Wayland/X11；无图形环境时用 Xvfb + DRY 助手 + GUI
./run.sh screenshot out.png # 启动并截图
```

截图、验收记录与构建说明见 [`gui/README.md`](gui/README.md)、[`gui/VERIFY.md`](gui/VERIFY.md)。

## 凭据与安全

- 不再有 `cookies.env` / `cookies.json`。cookie 只在 `server/auth.Session` 里；勾「记住」才进系统密钥环，
  没勾就随进程退出消失。
- 浏览器导入是只读的：把 `cookies.sqlite` 复制到临时目录再查，原文件不动，取到的只放内存；
  且**只接受浏览器面板列出的 profile 路径**，任意文件路径会被拒绝。
- 助手只绑 `127.0.0.1`，并做 Origin 白名单 + **Host 校验**（挡 DNS rebinding）。
- 三道防线（设置令牌后全部生效）：所有会改状态/读数据的端点都要令牌；令牌只走 `X-BAS-Token` 请求头，
  不接受 URL query；cookie 导入路径白名单。
- 想加一道锁：`BAS_TOKEN=xxx python3 run.py start`（或在 `var/log/helper.token` 写一行令牌）。
  令牌**不会打印到 stdout/日志**，请用上面的带参地址打开编辑器一次。
- 密钥环跨平台：Linux 用 `secret-tool`，macOS 用系统 keychain，Windows/无密钥环时「记住设备」自动禁用，不影响其它功能。
- 真实发送时 `GAP` 强制 ≥ 5s（防误配绕过限频）；`DRY` 模式不限。非法 `PORT`/`GAP` 会回退默认值并提示。

## 调试 / 自检

```bash
python3 run.py check               # py_compile → test_core → test_pipeline → test_main_entry → migrate plan → release --check → doctor →（可选）内联 JS
python3 tests/test_core.py         # 核心逻辑单测（12 项，无需浏览器/网络）
python3 tests/test_pipeline.py     # pipeline 纯逻辑单测（11 项，不写 data/、不发网络）
python3 tests/test_main_entry.py   # 主入口契约（6 项：构建一致/CSP/插件清单）
python3 run.py doctor              # 环境自检（含主入口发行一致性）

# 浏览器端用例：先起调试浏览器（另开终端）
setsid nohup firefox --new-instance --no-remote --profile var/firefox-profile \
  --remote-debugging-port=9222 about:blank
python3 tests/bidi.py &            # 127.0.0.1:8766 的 BiDi 代理
python3 tests/browser/test_lint.py         # 失败退出码非 0，可用于 CI
```
`run.py check` 全程不启动服务、不联网、不触碰真实发送，也不需要 pytest；`node` 只用于内联 JS 语法检查，
未安装时自动跳过且不影响退出码。输出逐项 `[ OK ] / [FAIL] / [SKIP]`，任一必检失败退出码非 0，可直接进 CI；
它不跑浏览器用例——`test_lint.py` 等依赖调试 Firefox + BiDi 代理（L3），请按需单独执行。
现有 `tests/browser/*.py` 经 `c.STUDIO_URL` 打开的是旧版 `studio/index.html`，不代表主入口；主入口验收优先用 `bas-studio/tests/offline/` 的 `run.py --self-check` / `--all`，页面地址用 `c.MAIN_STUDIO_URL`。
PyInstaller 打包后使用 `check`，需把 `server/ pipeline/ tools/ tests/` 与主入口 `bas-studio/studio/offline/BAS-Studio.html`（含 `release/` 插件资源）一并打进 bundle；`studio/index.html` 仅旧版回归需要时附带。

更多用例见 `docs/HANDOVER.md` §9；核心单测在 `tests/` 顶层，浏览器用例在 `tests/browser/`，探针在 `tests/probes/`，历史调试脚本已归档到 `archive/tests-legacy/`。
测试里打开的页面地址统一用 `tests/c.py` 的 `STUDIO_URL` / `HARNESS_URL`（按 `__file__` 推导 + `as_uri()` 编码），
**不要再手写 `file:///...`**；新脚本写 `c.nav(ctx, c.STUDIO_URL)`。
`pipeline/` 脚本的路径统一由 `pipeline/_paths.py` 从仓库根推导，**在任意目录运行都可以**，不再依赖 cwd。
可选依赖见 `requirements-tests.txt`（只有 `analyze_*.py` 需要 numpy/Pillow）。

## 流水线（生产流水线，按需用）

```bash
python3 pipeline/generate.py                         # DSL → data/manifest.json + data/scenes/*.bas
python3 pipeline/preflight.py                        # 官方引擎预检（失败退出码非 0）
python3 pipeline/send.py --bvid BV... --dry-run      # 只列出要发什么
python3 pipeline/send.py --bvid BV... --yes --token  # 真正发送（--yes 确认，token 留空自动读文件）
python3 pipeline/verify.py --bvid BV...              # 真机逐幕采样验证
python3 pipeline/verify.py --dry                     # 只看验证计划
python3 pipeline/rollback.py --list                  # 看会删什么
python3 pipeline/rollback.py --yes                   # 确认删除（默认读 helper_sent.json）
python3 pipeline/probe_live.py --bvid BV... --mode rate --yes   # 真实发送探针：--bvid 必填 + --yes 确认
```
所有 `--helper` 默认值都读环境变量 `PORT`（单一配置源 `server/config.py`）；令牌留空自动读 `var/log/helper.token`。

`var/` 运行时产物可选自动轮转：`BAS_CLEANUP=1 python3 run.py start`（默认保留 7 天，
`BAS_CLEANUP_DAYS` 可改）；默认不删任何数据。

## 跨平台说明

- 所有路径从 `server/config.py` / `pipeline/_paths.py` / `tests/c.py` 按文件位置推导，与工作目录和操作系统无关；
  不使用硬编码用户目录，也不依赖 `curl` / `setsid` / `secret-tool` 等单一平台工具。
- 登录态导入自动扫描 Linux / macOS / Windows 的 Firefox 与 Chrome/Edge 等 profile 路径。
- 优先用 `python3 run.py ...` 作为统一入口；`run.sh` 为 bash 环境的便捷封装。
- 本机回环请求一律不走系统代理（`http_proxy` 不会再把 `127.0.0.1` 的请求转给代理）。

## 迁移到其它位置 / 环境

**原则：只复制，不移动。** 旧位置原样保留，就是回滚点。不要手敲 `tar --exclude`（`--exclude` 放在文件参数之后会静默失效，实测会泄漏 87 项），用工具：

```bash
python3 tools/migrate.py plan                      # 先看会带什么 + 敏感扫描（命中即中止）
python3 tools/migrate.py pack                      # → var/migrate/ 下：核心包 + 记录包 + sha256 清单
python3 tools/migrate.py apply "<核心包.tar.gz>" --dir "<目标目录>" --records "<记录包.tar.gz>"
python3 tools/migrate.py verify --dir "<目标目录>"               # 按清单独立复验
python3 tools/migrate.py smoke --dir "<目标目录>" --port 8799    # L1 单测 + L2 干跑冒烟（不碰真实发送）
```

- **核心包**（约 2.4MB / 183 文件，归档后实测）：`server/ pipeline/ studio/ tests/ docs/ data/ rust/` **+ `bas-studio/studio/offline/`（主入口及 `release/`、`plugins/`、`editor/`、`plugin-host/`、`project/`、`publish/`、`tools/`）+ `bas-studio/tests/offline/`**（不含 `frames/`、`video/`，`--with-media` 可带）+ 入口脚本。
- **记录包**（单独交付，**不进 git / 网盘**）：`var/log/helper_sent.json` 等——已发弹幕的 dmid，丢了就无法 rollback。
- **不带**：`var/firefox-profile`（调试浏览器 profile，含登录 cookie，新环境重新扫码即可）、`archive/`、`.workbuddy/`、`*.log`、`*.token`；`bas-studio/` 下只排除 `firmware/`、`HANDOVER.md`、`design/`、`docs/`、`.agent-teams/`——**不能整目录排除 `bas-studio/`，否则主入口不会被迁移**。
- **换端口时**旧版编辑器可用 `?helper=http://127.0.0.1:<端口>` 覆盖；**主入口 `BAS-Studio.html` 把助手地址固定为 `http://127.0.0.1:8767`，换端口即无法一键发送**，迁移时请保持 8767。
- **真实迁移前**：先等在途发送任务跑完 → `python3 run.py stop` → 再 `pack`（避免 `helper_sent.json` 正在被写时读到半截）。
- 验证分层：L0 `apply` 自带的 sha256 对账 + 无写死路径 → L1/L2 `smoke` → L3（BiDi 跑 `test_lint.py`，需调试 Firefox，按需）。
- 什么时候可以清理旧位置：新位置 L0–L2 全绿、完成过一次真实发送且新记录落在新位置的 `helper_sent.json`、旧位置完整保留 7 天以上。
- 回滚：新位置停服后，在旧目录 `python3 run.py start` 重新扫码即可；若两边都产生过发送记录，按 `dmid` 去重取并集写回 `var/log/helper_sent.json`。
- 改动代码前的快照：`~/.local/state/bas-moon/snapshots/`（本次 P3 改动前已存一份，附 `.sha256`）。

详细的问题梳理、目标与约束、风险登记册、验证与回滚见 `docs/reports/工作区迁移方案.md`。
