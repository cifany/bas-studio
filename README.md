# BAS Studio · BAS 弹幕可视化工作台

这是本次用 **GPUI Kit 0.12.0** 构建的 `bas-workbench` 原生 GUI，以及它依赖的 Rust BAS 引擎、Python 本地助手和浏览器登录态适配。

当前 GUI 已升级为**弹幕可视化剪辑工作台**：莫奈色系、4–6px 微圆角、无纯黑底；
左侧对象列表、中央舞台、右侧检查器、底部时间轴，支持拖拽坐标、播放头、
错位批量复制，并提供脚本代码对照。参数化乱飞是独立的 `modules/fly-danmaku` 进程模块；
另有 **16 个预设模块、240 个命名预设**（入场、循环、退场、轨道、飞行、拖尾、弹性、
竖排、弧形、散点、描边、光环、星火、粒子、波纹、转场），全部通过
`modules/index.json` + `module.json` 接口加载，不内嵌特效代码。
模块开发接口与维护规范见 [`modules/README.md`](modules/README.md)，预设索引见
[`modules/PRESETS.md`](modules/PRESETS.md)。截图见 `gui/assets/visual-editor.png`。

## 内容

```text
bas-workbench-delivery/
├─ gui/
│  ├─ src/                         # GPUI 源码（main / workbench / module_host / engine / online）
│  ├─ target/release/bas-workbench # 已编译 Linux x86_64 可执行文件，约 59 MiB
│  ├─ assets/                      # 截图、播放录屏、导出对比、登录页截图
│  ├─ Cargo.toml / Cargo.lock
│  ├─ README.md / VERIFY.md / PLAN.md / API-NOTES.md
│  └─ run.sh                       # 原生 Wayland / X11 / Xvfb 启动器
├─ rust/                           # bas-engine 源码 + demo.bas（不包含 target/）
├─ modules/
│  ├─ README.md                    # 模块开发接口与维护规范
│  ├─ PRESETS.md                   # 16 个预设模块 / 240 个命名预设索引
│  ├─ index.json                   # 模块目录清单（17 个模块）
│  ├─ fly-danmaku/                 # 独立乱飞模块（crate + 可执行文件 + 协议）
│  ├─ preset-pack/                 # 16 个预设模块共用的 Rust 效果引擎
│  └─ preset-*/                    # 入场 / 循环 / 退场 / … 预设模块
├─ server/                         # 本地助手：BV 解析、登录态、发送队列
├─ bas-studio/studio/offline/      # BAS Studio 主入口（浏览器页面）
├─ studio/                         # 旧版/参考页面
├─ run.py                          # 助手启动入口
└─ BAS-MOON-README.md              # 原仓库 README 副本
```

不包含 `var/`（登录令牌/日志）、`data/` 和任何构建缓存；这些会在运行时重新生成。

安装包：`dist/bas-workbench_0.2.0_amd64.deb`。模块分发包：
`dist/bas-workbench-presets-0.2.0.zip`。GitHub Releases：
<https://github.com/cifany/bas-studio/releases>。

## 安装（Debian / Ubuntu）

```bash
sudo apt install ./dist/bas-workbench_0.2.0_amd64.deb
bas-workbench
```

安装包把 GUI、Rust 引擎示例、Python 助手、17 个模块和离线 BAS Studio 放到
`/opt/bas-workbench/`，并注册 `bas-workbench` 命令、桌面菜单项与图标。安装后
`BAS_ROOT` 由启动器固定为 `/opt/bas-workbench`，模块面板应显示「已发现 17 个模块」。
卸载：`sudo apt remove bas-workbench`。

## 1. 启动

### 纯 Wayland（当前 Niri 环境）

在图形会话终端中：

```bash
cd /home/cifany/bas\ sto/bas-workbench-delivery
python3 run.py start        # 实际使用；或先 python3 run.py dry 做模拟演示

cd gui
./run.sh
```

`./run.sh` 在普通桌面启动时，如果助手尚未运行，会以**真实发送**模式启动；截图/无头
`./run.sh screenshot` 自动使用 DRY。若你已手动运行 `python3 run.py dry`，GUI 会提示当前
助手处于 DRY 模拟发送，需先 `python3 run.py stop && python3 run.py start` 才会真实发送。

`run.sh` 检测到当前会话的 `WAYLAND_DISPLAY` 时会走 GPUI 原生 Wayland 后端，
不再经过 Xwayland；也可以显式加 `DISPLAY_SERVER=1`。

如果当前终端没有继承图形会话环境：

```bash
export XDG_RUNTIME_DIR=/run/user/$(id -u)
export WAYLAND_DISPLAY=wayland-1    # 用 ls "$XDG_RUNTIME_DIR"/wayland-* 确认
cd /home/cifany/bas\ sto/bas-workbench-delivery/gui
DISPLAY_SERVER=1 ./run.sh
```

### X11 / Xwayland

```bash
cd /home/cifany/bas\ sto/bas-workbench-delivery/gui
DISPLAY=:0 ./run.sh
```

### 无桌面 / 截图

```bash
cd /home/cifany/bas\ sto/bas-workbench-delivery/gui
./run.sh screenshot /tmp/workbench.png
```

### 助手单独启动

```bash
cd /home/cifany/bas\ sto/bas-workbench-delivery
python3 run.py dry       # 1 秒/条，模拟发送
python3 run.py start     # 真实发送，72 秒/条
python3 run.py stop
```

助手状态页：`http://127.0.0.1:8767/`
登录页：`http://127.0.0.1:8767/login`

登录页的「手机号登录」页会列出 Firefox / Chrome / Edge / Chromium profile；
Linux Chromium `v10` cookie 会自动尝试系统密钥环和 `peanuts` 回退。

## 2. 工作台使用

1. 左侧编辑 `.bas`，自动解析/编译/预算检查；
2. 右侧预览，点「播放/暂停」或用时间轴拖动；
3. 点「导出 PNG」导出当前时间点的 1920×1080 PNG 到 `var/shots/`；
4. 在「在线发布」输入 BV 号 → 「解析 BV 稿件」；
5. 调整当前时间（即弹幕 `progress`）→「发送到稿件」。

当前助手模式为 `dry` 时是模拟发送；`start` 时是真实发送，第一次点击后需在
10 秒内再点「确认发送」。

## 3. 性能与占用

测量环境：Debian 13 / Linux x86_64 / Niri 原生 Wayland / Intel UHD 630 (Mesa) /
Rust 1.100.1。GUI 为 release 构建，助手已在后台运行。

| 指标 | 实测值 |
|---|---|
| 二进制大小 | 61,513,512 bytes ≈ **59 MiB** |
| 交付目录 | **65 MiB**（含预编译二进制、模块、源码、截图/录屏） |
| 原生 Wayland 启动到窗口出现 | **0.36 s**（缓存热）/ 约 **1.4 s**（首次） |
| 空闲 CPU（稳定后 30 s 采样） | **低于 0.1%**（单核百分比） |
| 空闲 RSS | **约 211–216 MiB**（216–221 MiB 区间） |
| 空闲 VSZ | **约 2.13 GiB**（虚拟地址空间，含图形/字体映射） |
| 线程数 | **25** |
| 文件描述符 | **45** |
| 30 FPS 播放 CPU | **约 9.1%**（自动播放 30 s 的 CPU ticks 差值） |
| 播放时 RSS | **约 255 MiB**（260,876 KiB） |
| 助手进程 RSS | **约 24–27 MiB** |
| 引擎渲染基准 | 1920×1080，demo.bas，300 帧：**705.83 FPS**；解析 0.056 ms、编译 0.043 ms、采样 0.024 ms |

说明：

- GUI 播放上限是代码固定的 **30 FPS**，引擎本身在 1920×1080 下远高于 30 FPS，余量很大。
- 空闲 CPU 会受窗口是否被遮挡、Niri 合成器和软件/硬件 Vulkan 影响；以上是当前机器
  `WAYLAND_DISPLAY=wayland-1`、原生 Wayland 窗口可见时的实测值。
- 启动耗时从执行 `run.sh` 到 Niri 报告「BAS 在线工作台」窗口出现，助手已预先运行；
0.36 s 是交付包实测，1.4 s 是较早一次冷启动测量。

### 自动播放演示/基准

```bash
BAS_AUTOPLAY=1 DISPLAY_SERVER=1 ./run.sh
```

启动后自动播放，便于观察帧率/CPU；正常使用不要设置该环境变量。

## 4. 已验证

- `cargo build --release --locked` 通过
- 原生 Wayland 启动，Niri 窗口 PID 直接来自 `bas-workbench`，不是 Xwayland 子进程
- `python3 run.py check`：**8/8 必检通过**
- `tests/test_core.py`：**14/14 passed**
- 引擎 `cargo test`：**15 unit + 12 ops passed**
- 乱飞模块 `cargo test`：**8 passed**（轨迹、确定性、JSON 协议）
- 预设模块 `cargo test`：**3 passed**（16 类 × 15 个预设全量编译、父子拒绝、确定性）
- 预设协议巡检：`python3 tools/check_presets.py` → **16 模块 / 240 动作 / 0 失败**
- 预设 BAS 预算（bas-core）：最大 26 对象 / 9,145 字节 / 3.9 秒，远低于现代档 512 / 108KB / 13s
- GUI 导出 1920×1080 与 `bas-rs render` 同帧对比 MAE≈0.0016
- 浏览器 profile：Firefox / Edge 均被扫描；Firefox 导入后 `/api/session` 返回 `isLogin:true`

## 5. 已知限制

- Windows Chromium DPAPI、macOS Keychain、Chromium `v20` cookie 尚未自动解密；
  这些环境请用 Firefox 导入或扫码。
- GUI 未内置 WebView，登录页用系统浏览器打开。
- 浏览器 profile 导入在 `/login` 页面完成，不在 GPUI 窗口内直接选择。
- 无 GPU 的 Xvfb 环境使用 Mesa lavapipe 软件 Vulkan；原生 Wayland 使用当前 Mesa 图形栈。
