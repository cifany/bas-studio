# bas-rs · BAS 原生引擎（Rust）

这是一个**单 crate、扁平目录**的 BAS（B 站高级弹幕 mode=9）引擎实现。没有第三方 Rust
依赖；所有模块都直接放在 `rust/` 根目录，没有 `src/` 子目录、没有多 crate workspace、
没有嵌套的 `core/` 或 `renderer/` 目录。

```text
rust/
├─ Cargo.toml      唯一的包清单（所有依赖/feature 都在这里）
├─ lib.rs          库入口，导出 Parser / compile / render
├─ ast.rs          BAS 对象与 set 链
├─ value.rs        Value / Attrs / 颜色值
├─ lexer.rs        UTF-8 词法分析，带行列号
├─ parser.rs       def text|path|button + set/then set
├─ timeline.rs     时间轴编译、通道分组、采样、parent 级联
├─ validate.rs     legacy/safe/modern 预算
├─ path.rs         无依赖 SVG path 解析（含 A 弧线）
├─ cairo.rs        Cairo + Pango 原生位图渲染（默认 feature）
├─ render.rs       RenderOptions / FrameStats / 后端入口
├─ svg.rs          纯 Rust SVG 输出（无系统库也能用）
├─ main.rs         bas-rs 命令行
├─ tests.rs        引擎单元测试
└─ README.md
```

## 构建与测试

```bash
cd rust
cargo test                 # 15 个单元测试 + 12 项 ops 集成测试（含 Cairo 像素测试）
cargo build --release
```

如果系统没有 Cairo/Pango，可只构建解析器与 SVG 后端：

```bash
cargo test --no-default-features
cargo build --release --no-default-features
```

默认 `cairo` feature 直接链接系统 `libcairo` / `libpango`，不下载任何 Rust crate。
这是刻意选择：CJK 字形、HarfBuzz 排版和系统字体回退都复用浏览器同一套 FreeType/Pango
栈，比在 Rust 里重新打包字体和 shaping 更可靠。

## CLI

```bash
# 校验一个 .bas 的语法、对象/字节/时长预算
./target/release/bas-rs check ../data/scenes/s1.bas

# 查看对象、链、关键帧、parent
./target/release/bas-rs inspect ../data/scenes/s10.bas --json

# 求任意时刻的状态（不渲染，适合调试时间轴）
./target/release/bas-rs eval ../data/scenes/s1.bas --at 1000 --json

# 原生渲染一张 PNG（默认 960x540；可任意放大）
./target/release/bas-rs render ../data/scenes/s1.bas \
  --at 1000 --out /tmp/frame.png --width 1920 --height 1080 --bg 0x0b0f14

# 渲染一个时间区间
./target/release/bas-rs frames ../data/scenes/s1.bas \
  --start 0 --end 3000 --fps 60 --out-dir /tmp/frames

# 性能基准（采样 + 可选原生渲染）
./target/release/bas-rs bench ../bas-studio/design/astro-fluid/build_fluid2.bas \
  --frames 1200 --render --json

# 无 Cairo 环境：SVG 输出
./target/release/bas-rs svg ../data/scenes/s1.bas --at 1000 --out /tmp/frame.svg
```

## 库 API

```rust
use bas_engine::{load_file, RenderOptions};

let compiled = load_file("data/scenes/s1.bas", 960.0, 540.0)?;

// 任意毫秒采样；返回每个对象当前的状态（None = 已结束）
for state in compiled.sample(1000.0).into_iter().flatten() {
    println!("{} x={} y={} alpha={} content={}",
        state.name, state.transform.x, state.transform.y,
        state.alpha, state.content);
}

// 原生位图
let opts = RenderOptions { width: 1920, height: 1080, ..Default::default() };
bas_engine::render::render_png(&compiled, 1000.0, "/tmp/frame.png", &opts)?;
```

## 已实现的 BAS 语义

- `def text` / `def path` / `def button`，属性表支持 number、`%`、`0xRRGGBB`、
  `ms`/`s`、字符串（含 `\n`、`\uXXXX` 等转义）、数组、对象。
- `set` 从 t=0 开始；`then set` 接在同一条链后面，duration 累加。
- 每个 `set` 链独立从 0 开始；不同链的同一属性按后声明优先。
- `x/y/rotateX/rotateY/rotateZ/scale` 共用一个 transform 通道；只写其中一个时，其余
  会按参考引擎的规则回落到上一个 `set` 的原始值或 def 值（即“写 transform 要写全”的坑）。
- `alpha`、`color` 是独立通道，可单独插值。
- `content` / `fontSize` 是瞬变：**在第 N 段开始时生效**（参考引擎在上一段
  `animationend` 时读取下一段的 valueEnd），不是在本段结束时才生效。
- `parent`：子坐标 x/y 的百分比相对父内容盒；父的 rotateZ/scale/alpha 向下继承，
  颜色不继承。`defSize` 对文本父盒使用 `fontSize` 作为宽高基准。
- 对象寿命由 `duration` 兜底动画控制；预算统计使用实际链结束时间。
- 预算：`legacy 24 obj / 7200 B / 13 s`、`safe 384 / 100000 / 13 s`、
  `modern 512 / 108000 / 13 s`。
- `path` 支持 M/L/H/V/C/S/Q/T/A/Z，A 弧线采样成折线后由 Cairo 填充。

## 性能

本机 release 构建实测（单线程，960×540，Pango 文本渲染）：

| 输入 | 对象 | 段 | parse | compile | sample (1200 帧) | 渲染 |
|---|---:|---:|---:|---:|---:|---:|
| `build_fluid2.bas` | 174 | 1311 | 2.8 ms | 0.44 ms | 3.27 ms（63.8 M object/s） | 481 fps |
| 512 对象压力脚本 | 512 | 1024 | 6.2 ms | 1.26 ms | 6.12 ms（50.2 M object/s） | 655 fps |

渲染数字依赖字体和机器；它衡量的是“采样 + Pango layout + Cairo 光栅化”的完整帧，
不是只跑解析。Pango layout 按对象缓存，内容/字号变化时才重建。

## 当前边界

- 只实现项目生产链路实际使用的 BAS 子集；完整 BAS 的 `let` / `apply` / 模板 /
  变量表达式尚未实现，遇到时会给出明确错误，而不是静默算错。
- 每段 easing 目前按线性处理（项目现有 `.bas` 未使用 easing 属性）。
- `rotateX/rotateY` 会被解析和采样，但 Cairo 二位后端只渲染 `rotateZ`；`path`
  动画遵循参考引擎，只支持平移。
- 位图后端依赖系统 Cairo/Pango（Linux 常见）；无系统库时用 `svg` 子命令。

## 设计原则

1. **扁平**：一个 crate、根级模块、所有依赖声明在一个 `Cargo.toml`。
   特效模块不在引擎内；例如乱飞由独立的 `modules/fly-danmaku` 进程模块提供。
2. **不碰 DOM**：时间轴采样是纯数据计算，适合服务端、CLI、桌面端或未来 WASM。
3. **参考引擎优先**：变换分组、content/fontSize 瞬变、parent 盒坐标、预算口径都按
   `studio/vendor/bas.js` 反查结果实现，并用真实场景做了逐帧对照。

## 演示片

`demo.bas` 是可直接作为**一条 mode=9 弹幕**发送的 6 秒示例（5 个对象 / 1704 B），
包含文字淡入、颜色/位置切换、`content` 瞬变和 parent 级联旋转。仓库里的
`demo.mp4`、`demo.gif`、`demo.png` 都是引擎实际渲染出来的预览。
