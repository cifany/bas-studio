# BAS Workbench v0.2.0 · 240 个预设模块

BAS 弹幕可视化工作台的模块化扩展版：保留原有 GPUI 工作台、Cairo/Pango 预览、时间轴、
PNG 导出与本地发送助手，同时新增 **16 个独立 `bas-module/1` 预设模块、240 个命名预设**。
全部模块通过现有「模块面板」入口加载，不修改宿主协议、不内嵌特效代码。

## 安装（Debian / Ubuntu amd64）

```bash
sudo apt install ./bas-workbench_0.2.0_amd64.deb
bas-workbench
```

安装包会把 GUI、Rust 引擎、Python 助手、17 个模块和离线 BAS Studio 安装到
`/opt/bas-workbench/`，并注册应用菜单、图标和 `bas-workbench` 命令。启动后模块面板
应显示「已发现 17 个模块」。

## 预设一览（16 × 15 = 240）

| 模块 | 名称 | 预设 |
| --- | --- | --- |
| `preset-enter` | 入场动画 | 淡入、四向滑入、弹入、旋转、螺旋、翻转、闪烁、逐字、星光、随机 |
| `preset-loop` | 循环律动 | 行波、呼吸、心跳、摇摆、旋转、脉冲、漂浮、抖动、彩虹、波浪、轨道、翻转、闪烁、弹簧、随机 |
| `preset-exit` | 退场动画 | 淡出、四向飞出、缩小、旋转、螺旋、闪烁、逐字淡出、逐字飞散、破碎、坠落、升腾、随机 |
| `preset-orbit` | 环绕轨道 | 圆周、椭圆、螺旋、8 字、利萨如、玫瑰、摆锤、双环、卫星、行星、陀螺、扩散环、偏心、斜轨道、随机 |
| `preset-flight` | 飞行路径 | 直线、之字、俯冲、抛物线、回旋、螺旋、弹跳、漂移、穿越、上升、下降、圆周、8 字、曲线、随机 |
| `preset-trail` | 拖尾残影 | 彗尾、残影、蛇形、链条、幽灵、丝带、流光、拖影、双影、三影、星轨、尾迹、跟随、残像、随机 |
| `preset-spring` | 弹性物理 | 弹簧、阻尼、回弹、重力、弹跳、摇摆、钟摆、弹性、抖动、脉冲、波浪、惯性、悬浮、落地、随机 |
| `preset-vertical` | 竖排文字 | 居中、左右对齐、逐字、滑入、波浪、旋转、弧形、错落、双列、三列、印章、诗句、霓虹、随机 |
| `preset-arc` | 弧形文字 | 上弧、下弧、左右弧、半圆、整圆、波浪弧、彩虹弧、拱桥、环形、扇形、螺旋弧、双弧、立体弧、随机 |
| `preset-scatter` | 散点文字 | 散点、聚拢、爆炸、星云、蜂群、雨点、花瓣、雪花、萤火、气泡、光点、碎片、矩阵、螺旋、随机 |
| `preset-outline` | 描边重影 | 描边、双影、三影、彩虹影、偏移影、扩散影、旋转影、渐变影、霓虹/金色/水墨/故障/立体/呼吸描边、随机 |
| `preset-halo` | 光环霓虹 | 单环、双环、三环、脉冲、旋转、扩散、霓虹、光晕、星环、月环、彩虹环、波纹环、透镜、日冕、随机 |
| `preset-spark` | 星火流萤 | 星火、流星、萤火、火花、星尘、极光、光雨、星爆、闪耀、闪烁、光点、星云、烟花、银河、随机 |
| `preset-particles` | 粒子天气 | 雪、雨、樱花、落叶、气泡、彩纸、灰烬、花粉、星光、蒲公英、萤火、流星雨、光尘、泡泡、随机 |
| `preset-ripple` | 波纹场景 | 水波、双波、三波、扩散、脉冲、同心圆、雷达、声波、地震、光波、彩虹波、涟漪、潮汐、漩涡、随机 |
| `preset-transition` | 转场组合 | 交叉淡化、四向滑动、缩放、旋转、推拉、故障、闪白、分割、溶解、翻页、环绕、随机 |

完整动作 id、字段与测试命令见 [`modules/PRESETS.md`](modules/PRESETS.md) 和
[`modules/README.md`](modules/README.md)。

## 模块接口兼容

- 协议仍为 `bas-module/1`；每个模块由 `module.json` 声明 5 个数字字段和 15 个动作。
- 宿主仍只负责发现清单、渲染滑杆、把 `action.id` 原样传给模块进程。
- 模块返回 `script / selected / focus_time_ms / status`；宿主重新解析、编译并同步编辑器。
- 16 个模块复用同一份 Rust 效果引擎（`modules/preset-pack`），但每个模块目录有独立
  `module.json`、独立可执行文件和独立进程生命周期，符合现有模块面板与懒加载方式。
- 预设会替换选中对象的动画链；父子对象会返回明确错误，避免局部坐标错位。

## 资产

本 Release 同时上传此前修改过的界面与对照资产：

- `visual-editor.png` · 可视化剪辑工作台
- `module-panel.png` · 模块面板（由清单生成）
- `module-fly-demo.png` · 乱飞模块演示
- `preset-module-demo.png` · 预设模块面板与「入场动画 → 淡入」效果
- `script-compare.png` · 脚本代码对照
- `fly-demo.png` · 乱飞效果
- `export-3150.png` / `export-1214.png` · 1920×1080 导出对照
- `cli-3150.png` / `cli-1214.png` · CLI 同帧对照
- `browser-login.png` · 浏览器登录页
- `demo.gif` / `demo.mp4` · 播放录屏

## 校验

构建与测试：

```bash
cd modules/preset-pack && cargo test --locked && cargo build --release --locked
cd ../.. && python3 tools/gen_preset_modules.py
python3 tools/check_presets.py          # 240 actions, 0 failures
node tools/check_presets.js             # worst 26 objects / 9145 B / 3900 ms
cd gui && ./run.sh screenshot /tmp/preset-panel.png
```

安装包 SHA256 与模块分发包 SHA256 见 Release 页面下方的 `SHA256SUMS` 资产。
