# BAS Workbench v0.3.0 · 36 个预设模块、1040 个命名预设

BAS 弹幕可视化工作台的模块化扩展版：保留原有 GPUI 工作台、Cairo/Pango 预览、时间轴、
PNG 导出与本地发送助手。继续提供 0.2.0 的 16 个经典预设模块（240 个命名预设），本版
新增 20 个主题包（800 个命名预设），合计 **36 个独立 `bas-module/1` 预设模块、
1040 个命名预设**。全部模块通过现有「模块面板」入口加载，不修改宿主协议、不内嵌特效代码。

## 安装（Debian / Ubuntu amd64）

```bash
sudo apt install ./dist/bas-workbench_0.3.0_amd64.deb
bas-workbench
```

安装包会把 GUI、Rust 引擎、Python 助手、37 个模块（36 个预设模块 +
`fly-danmaku`）和离线 BAS Studio 安装到 `/opt/bas-workbench/`，并注册应用菜单、图标和
`bas-workbench` 命令。启动后模块面板应显示「已发现 37 个模块」。

预设模块也可单独使用分发包：`dist/bas-workbench-presets-0.3.0.zip`。

## 预设总量

| 组成 | 模块数 | 每模块预设 | 小计 |
| --- | ---: | ---: | ---: |
| 经典 `preset-*` 模块 | 16 | 15 | 240 |
| 主题包 | 20 | 40 | 800 |
| **合计** | **36** | — | **1040** |

## 主题包（20 × 40 = 800）

每个主题模块 = **20 个运动配方 × 2 个强度模式（标准 / ·强）**，动作 id 为
`p01`..`p40`；其中 `p01`..`p20` 为标准配方，`p21`..`p40` 为同配方 `·强` 变体。

| 模块 | 主题 | 预设 |
| --- | --- | ---: |
| `preset-cyber` | 赛博霓虹 | 40 |
| `preset-glitch` | 故障信号 | 40 |
| `preset-matrix` | 数据矩阵 | 40 |
| `preset-hologram` | 全息投影 | 40 |
| `preset-neon` | 霓虹招牌 | 40 |
| `preset-pixel` | 像素游戏 | 40 |
| `preset-vaporwave` | 蒸汽波 | 40 |
| `preset-ink` | 水墨国风 | 40 |
| `preset-blossom` | 春日花信 | 40 |
| `preset-summer` | 夏日海岸 | 40 |
| `preset-autumn` | 秋日落叶 | 40 |
| `preset-winter` | 冬日雪境 | 40 |
| `preset-ocean` | 深海幻境 | 40 |
| `preset-forest` | 森林秘境 | 40 |
| `preset-fire` | 火焰熔岩 | 40 |
| `preset-ice` | 冰雪极光 | 40 |
| `preset-retro` | 复古港风 | 40 |
| `preset-comic` | 漫画爆裂 | 40 |
| `preset-festival` | 节日庆典 | 40 |
| `preset-space` | 星空宇宙 | 40 |

完整动作 id、字段与测试命令见 [`modules/PRESETS.md`](modules/PRESETS.md) 和
[`modules/README.md`](modules/README.md)。

## 模块接口兼容

- 协议仍为 `bas-module/1`；每个预设模块由 `module.json` 声明 **5 个数字字段**和动作，
  宿主把 `action.id` 原样传给模块进程，不硬编码业务参数。
- 20 个主题模块共享 `modules/preset-pack` Rust 引擎；每个主题模块仍有独立
  `module.json`、独立可执行文件和独立进程生命周期。
- 新增 `modules/preset-pack/src/themes.rs`（20 个主题的调色板 / Glyph / 风格）和
  `modules/preset-pack/src/themed.rs`（20 个运动配方）。
- 主题目录源文件为 `modules/theme-catalog.json`；生成器为
  `tools/gen_theme_modules.py`，经典生成器 `tools/gen_preset_modules.py` 会自动调用
  主题生成器。
- 预设引擎新增 `scale` / `rotateX` / `rotateY` 关键帧输出支持；`bas-engine` 可解析和
  采样这三个属性，Cairo 二维预览仍只渲染 `rotateZ`。
- GUI 模块面板的动作按钮改为两列换行布局，适配每模块 40 个动作；安装后应显示
  「已发现 37 个模块」。
- 预设会替换选中对象的动画链；父子对象会返回明确错误，避免局部坐标错位。

## 测试数据

| 项目 | 结果 |
| --- | --- |
| `cd modules/preset-pack && cargo test --release` | **5 passed**（16 个经典模块 × 15 + 20 个主题模块 × 40 全量编译、父子拒绝、确定性） |
| 协议巡检 `python3 tools/check_presets.py` | **36 模块 / 1040 动作 / 0 失败** |
| 压力巡检 `PRESET_PROFILE=stress python3 tools/check_presets.py` | **36 模块 / 1040 动作 / 0 失败**（20 字标题；`count=24`、`intensity=2`、`duration=8000`、`stagger=400`） |
| bas-core 预算（默认档） | 最坏 **26 对象 / 37,145 字节 / 3,900 ms** |
| bas-core 预算（压力档） | 最坏 **49 对象 / 99,706 字节 / 11,760 ms** |

复现命令：

```bash
cd modules/preset-pack && cargo test --release
cd ../.. && python3 tools/gen_preset_modules.py
python3 tools/check_presets.py
node tools/check_presets.js
PRESET_PROFILE=stress python3 tools/check_presets.py
node tools/check_presets.js var/preset-stress.json
```

协议巡检报告写入 `var/preset-check.json` 与 `var/preset-stress.json`；预算复核沿用
离线 `bas-core.js` 的对象数 / 字节数 / 时长限制。

## 资产

本 Release 同时上传此前修改过的界面与对照资产：

- `visual-editor.png` · 可视化剪辑工作台
- `module-panel.png` · 模块面板（由清单生成）
- `module-fly-demo.png` · 乱飞模块演示
- `preset-module-demo.png` · 预设模块面板与「入场动画 → 淡入」效果
- `preset-library.png` · 主题预设库总览（37 个模块、节日庆典 40 个动作）
- `script-compare.png` · 脚本代码对照
- `fly-demo.png` · 乱飞效果
- `export-3150.png` / `export-1214.png` · 1920×1080 导出对照
- `cli-3150.png` / `cli-1214.png` · CLI 同帧对照
- `browser-login.png` · 浏览器登录页
- `demo.gif` / `demo.mp4` · 播放录屏

安装包与预设分发包的 SHA256 见 Release 页面下方的 `SHA256SUMS` 资产。Release 页面
（v0.3.0）：<https://github.com/cifany/bas-studio/releases/tag/v0.3.0>。
