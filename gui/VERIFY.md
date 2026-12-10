# 验收记录

日期：2026-12-06（0.2.0 记录，Asia/Shanghai）；2026-12-10（v0.3.0 复验，Asia/Shanghai，见第 9 节）
环境：Debian 13 / x86_64 / Rust 1.100.1 / Xvfb 21.1 / Mesa lavapipe / Cairo 1.18 / Pango 1.56

> 说明：第 1–8.1 节为历史验收记录，保留原始数字（含早期 `1 模块` 与 0.2.0 的
> 17 个模块）；0.3.0 当前数据见第 9 节。

## 1. 引擎测试

```text
$ cd rust && cargo test
test result: ok. 15 + 12 passed; 0 failed; 0 ignored
```

## 1.1 独立乱飞模块

```text
$ cd modules/fly-danmaku && cargo test --locked
running 8 tests
test result: ok. 8 passed; 0 failed; 0 ignored

$ printf '{"id":1,"method":"describe"}\n' | ./target/release/bas-module-fly-danmaku
{"id":1,"module_id":"fly-danmaku","name":"乱飞弹幕","ok":true,"protocol":"bas-module/1","version":"1.0.0"}
```

工作台启动日志/界面状态显示 `1 模块`；点击模块面板的「应用乱飞效果」后，对象数从
5 增至 8，时间轴出现 3 个 `title_copy*` Clip，状态栏为
`模块已生成 3 条散射 · 角度 15°–165°`。

```text
$ cd gui && cargo test --locked --bin bas-workbench
running 2 tests
test module_host::tests::module_process_drop_without_protocol_does_not_deadlock ... ok
test module_host::tests::wrong_protocol_handshake_does_not_deadlock ... ok
test result: ok. 2 passed; 0 failed
```

## 2. GUI 构建

```text
$ cd gui && cargo build --release --locked
    Finished `release` profile [optimized] target(s) in 4m 53s（增量；首次约 5 分钟）
$ ls -lh target/release/bas-workbench
-rwxr-xr-x 1 cifany cifany 59M 12月 6日 01:38 target/release/bas-workbench
$ stat -c '%s bytes' target/release/bas-workbench
61513512 bytes

$ cd modules/fly-danmaku && cargo build --release --locked
    Finished `release` profile [optimized] target(s) in 4.64s
$ ls -lh target/release/bas-module-fly-danmaku
-rwxr-xr-x 1 cifany cifany 531K 12月 5日 12:08 target/release/bas-module-fly-danmaku
```

## 3. 窗口与截图

```text
$ cd gui && ./run.sh screenshot /tmp/final-workbench.png
截图: /tmp/final-workbench.png
sha256 d424be4878b5bd150f9be5764ccf2c3c74827b536bf497e40c8acff0d6ee675b
```

截图内容：视觉剪辑页、Cairo 实时预览（月色真美/父级级联）、模块面板
（`fly-danmaku · v1.0.0`、7 个清单字段、独立模块徽章）、对象/预算徽章、时间轴
1600/6000ms、顶部 `未登录` 状态、底部 `1 模块` 状态（启动只登记清单，首次点击动作时启动进程并 `describe` 握手）。

模块调用截图 `assets/module-fly-demo.png`（sha256 `ccc49b90f80765ed43d3e49d7eb3d0f3811479c396db05cf8ba6bb45ae1d58a6`）：点击「应用乱飞效果」后对象数从 5 增至 8，
时间轴出现 3 个 `title_copy*` Clip，状态栏显示
`模块已生成 3 条散射 · 角度 15°–165°`。`assets/script-compare.png` 显示模块返回的
BAS 源码已同步回脚本对照面板。

## 4. 实时播放

通过 xdotool 点击「播放」，2 秒后暂停：

- 时间显示从 `0 / 6000 ms` 变为 `2169 / 6000 ms`
- 底部帧计数从 `1 帧` 增至 `56–63 帧`（30 FPS）
- 画面出现旋转圆环、轨道星点、标题「月色真美」与副标题
- 录屏：`assets/demo.gif` / `assets/demo.mp4`

## 5. 解析错误路径

将编辑器内容替换为 `def text x { content = }`：

- 状态栏：`编译失败：expected a value, found } (1:24)`（红色）
- 统计行显示同样错误
- 预览保留上一帧，不崩溃
- 截图：`assets/compile-error.png`

## 6. 导出与像素比对

在滑块精确设置为 `3150 / 6000 ms` 时点击「导出 PNG」：

```text
$ identify assets/export-3150.png
PNG 1920x1080 8-bit sRGB
$ cd rust && ./target/release/bas-rs render demo.bas --at 3150 \
    --out assets/cli-3150.png --width 1920 --height 1080 --bg 0x0b0f14
$ compare -metric MAE assets/export-3150.png assets/cli-3150.png null:
104.55 (0.00159533)
```

MAE = 0.0016（归一化），约 0.41/255，视觉一致；差异来自文本抗锯齿/时间浮点取整，
不是两套渲染实现。

## 7. 在线助手（DRY）

```text
$ cd bas-moon && DRY=1 GAP=1 python3 -m server
$ curl -H 'Host: 127.0.0.1:8767' http://127.0.0.1:8767/api/session
{"ok":true,"dry":true,"gap":1.0,"tokenRequired":false,...}

GUI: 助手在线 · DRY · 1s
BV:  BV1KQns6TEJG → 月が綺麗ねと言われたい！ / 初音ミク bas弹幕演示 · 缓慢9 · 147.0s · cid 42969858177
发送结果: 任务 63b91771 · 已发 1/1 · done
助手日志: [02:25:16] 新任务 63b91771：BV1KQns6TEJG / 1 条，间隔 1.0s，DRY=True
          [02:25:16] #0 progress=0ms code=0
```

## 7.1 复验（release 二进制，2026-12-05 02:39）

用 `run.sh` 同一套 Xvfb + release 二进制重新启动，经真实鼠标/键盘事件操作：

```text
BV 输入框输入 BV1KQns6TEJG → 点击「解析 BV 稿件」
→ 点击「发送到稿件（DRY）」
GUI: 已提交发送任务 4c3a5dee（progress=0ms，1704 字节）
助手: [02:39:21] 新任务 4c3a5dee：BV1KQns6TEJG / 1 条，间隔 1.0s，DRY=True
      [02:39:21] #0 progress=0ms code=0
```

窗口截图 `/tmp/e2e-sent.png` 1440×900。另用 `./run.sh screenshot` 冷启动截图成功
（1440×900，exit 0）。

## 7.2 浏览器登录态（Firefox / Chromium 系）

此前 `/login` 只扫描 `$HOME`；助手从 root 启动时 `$HOME=/root`，所以实际桌面用户的
Firefox/Chrome/Edge profile 全部找不到。现已改为扫描当前用户 + 本机普通用户 home，
并增加 Chromium 系登录态导入：

```text
$ python3 -c 'from server import browser; print(browser.profiles())'
Firefox · default-esr · cifany
Edge · Default · cifany

$ POST /api/browser/import  {path: Firefox cookies.sqlite}
{"ok": true, "user": {"isLogin": true, ...}, "source": "firefox"}

$ POST /api/browser/import  {path: Edge Default/Cookies}
Chromium v10 解密成功；该 Edge 会话本身已过期，B 站返回未登录（不是解密错误）
```

- Firefox `/login` 页面显示 `找到 2 个浏览器 profile`，下拉可见 Firefox 与 Edge；
  通过页面按钮导入 Firefox 后页面显示「导入成功」。
- 设置 `BAS_TOKEN=test-token` 时：无令牌 `/api/browser/profiles` 返回 401；
  带 `X-BAS-Token` 返回 2 个 profile；登录页先显示令牌输入框，填入后正常显示二维码和 profile。
- `tests/test_core.py` 新增 profile 扫描与 Chromium v10 解密测试，**14/14 passed**。
- 截图：`assets/browser-login.png`。

## 7.3 原生 Wayland 与性能

- `run.sh` 保留会话的 `WAYLAND_DISPLAY`，GPUI `select_backend` 优先选择 Wayland；
  无 `DISPLAY`、仅 `WAYLAND_DISPLAY=wayland-1` 启动成功。
- Niri 窗口 PID 为 `bas-workbench` 本身（非 `xwayland-satellite`）。
- 启动到窗口出现：交付包热缓存 **0.36 s**；较早冷启动约 **1.4 s**。
- 空闲 30 s 采样：CPU **低于 0.1%**（单核），RSS **216–221 MiB**，
  VSZ 2.18 GiB，25 线程，45 个 FD。
- `BAS_AUTOPLAY=1` 30 FPS 播放 30 s：约 **9.1% CPU**，RSS **约 255 MiB**。
- 引擎基准 `bas-rs bench demo.bas --frames 300 --width 1920 --height 1080 --render`：
  **705.83 FPS**，parse 0.056 ms / compile 0.043 ms / sample 0.024 ms。
- release 二进制 61,513,512 bytes（约 59 MiB）；模块二进制 543,176 bytes。

## 8. 结论（0.2.0）

- 五类证据齐备：编译成功、窗口截图、同引擎像素比对、助手端到端（DRY）发送、浏览器登录态导入。
- 真实发送未在本次验收中触发（需要用户 B 站登录态与目标 BV），GUI 对实发做了二次确认。

## 8.1 0.2.0：240 个命名预设复验（2026-12-06）

```bash
cd modules/preset-pack && cargo test --locked      # 3 passed
cargo build --release --locked
cd ../.. && python3 tools/gen_preset_modules.py    # 16 modules, 240 presets
python3 tools/check_presets.py                     # 240 actions, 0 failures
node tools/check_presets.js                        # worst 26 objects / 9145 B / 3900 ms
cd gui && ./run.sh screenshot /tmp/preset-panel.png
```

- 模块面板状态：`就绪 · 已发现 17 个模块`。
- 选中 `title` 后点击「入场动画 → 淡入」，状态栏显示
  `已应用预设 · 入场动画 · 淡入`，对象存活时长从 6.00s 变为 1.85s，关键帧 16。
- 预览在 0.825s 显示淡入中的标题；模块返回的 BAS 通过 `Parser`、`load_str` 和
  现代档预算复核。

## 9. v0.3.0 复验（2026-12-10）

0.3.0 在保留上述 0.2.0 记录的基础上，新增 20 个主题包并重新跑预设引擎、协议和预算巡检。

```text
$ cd modules/preset-pack && cargo test --release
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cd ../.. && python3 tools/check_presets.py
{"profile": "default", "modules": 36, "actions": 1040, "failures": []}

$ node tools/check_presets.js
{"actions": 1040, "worst": {"objects": 26, "bytes": 37145, "durationMs": 3900}, "failures": []}

$ PRESET_PROFILE=stress python3 tools/check_presets.py
{"profile": "stress", "modules": 36, "actions": 1040, "failures": []}

$ node tools/check_presets.js var/preset-stress.json
{"actions": 1040, "worst": {"objects": 49, "bytes": 99706, "durationMs": 11760}, "failures": []}
```

- 预设总量：16 个经典模块 × 15 = 240，20 个主题模块 × 40 = 800，合计 **36 个模块 /
  1040 个命名预设**。
- 压力参数：`count=24`、`intensity=2`、`duration=8000`、`stagger=400`；1040 个动作
  全部返回成功，bas-core 最坏 49 对象 / 99,706 字节 / 11,760 ms。
- 默认档最坏 26 对象 / 37,145 字节 / 3,900 ms，低于现代档 512 / 108KB / 13s。
- 模块面板：`就绪 · 已发现 37 个模块`（36 个预设模块 + `fly-danmaku`）；每模块 40 个
  动作时按钮按两列换行布局显示。
- 主题模块共享 `modules/preset-pack` Rust 引擎；`src/themes.rs` 定义 20 个主题的
  调色板 / Glyph / 风格，`src/themed.rs` 定义 20 个运动配方（每个配方含标准与 `·强`）。
- 预设引擎输出 `scale` / `rotateX` / `rotateY` 关键帧；协议仍为 `bas-module/1`，
  5 个数字字段和清单动作声明不变。
