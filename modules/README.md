# BAS Workbench 模块开发接口

本文是 `modules/` 下所有独立模块的维护规范，协议版本为 `bas-module/1`。
参考实现是 [`fly-danmaku`](fly-danmaku/)，它只依赖 `bas-engine`，不链接进工作台。
预设模块 [`preset-pack`](preset-pack/) 复用同一协议，提供 36 个模块、1040 个命名动作
（16 个经典模块 × 15 + 20 个主题模块 × 40）；完整索引见 [`PRESETS.md`](PRESETS.md)。
当前 0.3.0 完整交付共 37 个模块（含 `fly-danmaku`）。

## 1. 设计约束

1. 工作台不 `use` 模块 crate，也不把模块代码编译进 `bas-workbench`。
2. 模块是独立可执行进程，通过 stdin/stdout 的 JSON Lines 协议与宿主通信。
3. 业务参数、字段标签、默认值、动作文案全部由模块的 `module.json` 声明；`gui/src/workbench.rs` 不出现具体业务参数。
4. 模块可以直接使用 `bas-engine` 的 `ast`、`ops`、`serialize`，但返回给工作台的必须是合法 BAS 源码。
5. 模块是本地受信代码，不是沙箱。只安装可信模块；宿主会限制可执行文件路径并清空继承环境变量，但不会限制模块自身能做什么。

## 2. 目录约定

```text
modules/
├─ index.json                         # 模块索引，工作台启动时读取
└─ <module-id>/
   ├─ module.json                    # 模块清单，必须存在
   ├─ Cargo.toml                     # Rust 模块可选；其他语言也可实现
   ├─ src/                           # 模块实现
   ├─ tests/                         # 单元/协议测试
   └─ target/release/<executable>    # 推荐产物位置
```

`<module-id>` 应与 `module.json` 的 `id` 一致，并只使用小写字母、数字和连字符。

## 3. `modules/index.json`

```json
{
  "protocol": "bas-module/1",
  "modules": [
    "fly-danmaku"
  ]
}
```

- `protocol` 必须等于 `bas-module/1`；
- `modules` 是模块目录名数组，路径相对 `modules/`；完整交付包含 `fly-danmaku`、16 个
  经典预设模块和 20 个主题模块，共 37 项；
- 宿主拒绝绝对路径、`..`、空字符串等越界目录名；
- 工作台启动时只读取索引和清单，不启动模块进程；首次点击动作时才懒加载可执行文件。

## 4. `module.json` 清单

完整示例：

```json
{
  "protocol": "bas-module/1",
  "id": "example-effect",
  "name": "示例特效",
  "version": "1.0.0",
  "description": "一句话说明模块能力。",
  "executable": "target/release/example-effect",
  "panel": {
    "title": "示例特效",
    "subtitle": "通过模块接口加载",
    "fields": [
      {
        "id": "distance",
        "label": "距离",
        "kind": "number",
        "default": 320.0,
        "min": 0.0,
        "max": 1200.0,
        "step": 10.0,
        "unit": "px",
        "decimals": 0
      }
    ],
    "actions": [
      {
        "id": "apply",
        "label": "应用特效",
        "kind": "primary"
      },
      {
        "id": "reroll",
        "label": "换一个方向",
        "kind": "secondary"
      }
    ]
  }
}
```

### 4.1 顶层字段

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `protocol` | string | 是 | 固定 `bas-module/1` |
| `id` | string | 是 | 模块唯一 id，需与目录名一致 |
| `name` | string | 是 | 展示名称 |
| `version` | string | 是 | 模块版本，建议语义化版本 |
| `description` | string | 否 | 面板说明 |
| `executable` | string | 是 | 可执行文件相对路径；必须在模块目录内，不能是绝对路径或含 `..` |
| `panel` | object | 是 | 面板声明 |

宿主会先尝试 `executable`；找不到时，开发期会尝试同文件名的
`target/debug/<name>`。正式交付请使用 `target/release`。

### 4.2 `panel` 字段

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `title` | string | 是 | 面板标题 |
| `subtitle` | string | 否 | 标题下方说明 |
| `fields` | array | 是 | 输入字段声明，可为空 |
| `actions` | array | 建议 | 动作声明，按数组顺序渲染；为空时面板不显示动作按钮 |

### 4.3 `fields[]`

当前宿主 v1 只支持数字滑杆字段：

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `id` | string | 是 | 参数键名，会出现在 invoke 的 `context.params` |
| `label` | string | 是 | 界面标签 |
| `kind` | string | 否 | v1 只接受 `"number"`；其他类型会在加载阶段报错 |
| `default` | number | 否 | 默认值，默认 `0` |
| `min` | number | 否 | 最小值，默认 `0` |
| `max` | number | 否 | 最大值；应大于 `min`，否则宿主会向上修正 `max` |
| `step` | number | 否 | 滑杆步长；小于等于 0 时宿主自动计算 |
| `unit` | string | 否 | 显示单位，如 `px`、`°`、`ms` |
| `decimals` | integer | 否 | 显示小数位，最多 4 位 |

字段 `id` 必须唯一。新增文本、布尔、枚举字段属于 `bas-module/2` 的扩展范围，
不要假设当前宿主会静默忽略它们。

### 4.4 `actions[]`

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `id` | string | 是 | 动作标识，invoke 时原样传回模块 |
| `label` | string | 是 | 按钮文案 |
| `kind` | string | 否 | `primary` 主按钮；`secondary`/`outline` 次要按钮；其他值按次要按钮渲染 |

工作台不硬编码 `apply`。按钮点击时，宿主把清单里的 `action.id` 原样传给模块；
模块自行决定 `apply`、`reroll`、`preview` 或其他动作。动作 `id` 在模块内必须唯一。

## 5. 进程协议 `bas-module/1`

### 5.1 传输与生命周期

- 模块从 stdin 读取一行一个 UTF-8 JSON；向 stdout 写一行一个 UTF-8 JSON；
- stdout 只能输出协议 JSON，不能输出日志、banner、进度条；调试日志请直接运行模块查看；
- 每个请求带整数 `id`，响应必须原样回传同一个 `id`；
- `describe` 握手超时 **1 秒**，`invoke` 调用超时 **2 秒**；超时后宿主 kill 进程，下次点击可重新启动；
- 单条响应上限 **4 MiB**，超限视为故障并关闭模块；
- 工作台启动时只读清单；首次动作才启动进程，握手成功后才发送 invoke；
- 模块可能被重启，因此不要在进程内保存唯一状态；每次调用需要的数据都从 `context` 读取。

### 5.2 `describe`

请求：

```json
{"id":1,"method":"describe"}
```

响应：

```json
{
  "id": 1,
  "ok": true,
  "protocol": "bas-module/1",
  "module_id": "example-effect",
  "name": "示例特效",
  "version": "1.0.0"
}
```

宿主校验 `protocol` 和 `module_id`；不匹配则拒绝加载该进程。

### 5.3 `invoke`

请求：

```json
{
  "id": 2,
  "method": "invoke",
  "action": "apply",
  "context": {
    "script": "def text title { content = \"Hello\" x = 50% y = 50% duration = 2s }",
    "selected": "title",
    "stage_w": 960.0,
    "stage_h": 540.0,
    "params": {
      "distance": 320.0
    }
  }
}
```

`context` 字段：

| 字段 | 类型 | 说明 |
|---|---|---|
| `script` | string | 当前 BAS 源码，已包含用户编辑和之前的视觉操作 |
| `selected` | string | 当前选中对象名 |
| `stage_w` | number | 舞台逻辑宽度，工作台为 960 |
| `stage_h` | number | 舞台逻辑高度，工作台为 540 |
| `params` | object | 清单字段当前值，键为字段 `id`，值为 number |

成功响应：

```json
{
  "id": 2,
  "ok": true,
  "status": "已应用示例特效",
  "script": "def text title { ... }",
  "selected": "title",
  "focus_time_ms": 820.0,
  "params": {
    "distance": 320.0
  },
  "report": {
    "note": "可选，仅用于调试"
  }
}
```

响应字段：

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| `id` | integer | 是 | 必须等于请求 id |
| `ok` | boolean | 是 | `true` 表示成功 |
| `status` | string | 否 | 工作台状态栏文案；缺省显示“模块完成操作” |
| `script` | string | 否 | 返回新 BAS 源码；宿主会重新解析、校验、编译并同步到编辑器 |
| `selected` | string | 否 | 操作后要选中的对象名；必须存在于新脚本中 |
| `focus_time_ms` | number | 否 | 操作后预览时间点，宿主会 clamp 到脚本时长 |
| `params` | object | 否 | 要写回字段的 number 值，键必须是字段 `id` |
| `report` | object | 否 | 可选调试信息，宿主当前不展示 |

失败响应：

```json
{"id": 2, "ok": false, "error": "selected object not found"}
```

宿主会显示 `error`，保留当前脚本，不崩溃。

### 5.4 脚本返回规则

- 模块应使用 `bas_engine::Parser::parse` 读取 `context.script`；
- 修改 `Script` 后使用 `bas_engine::serialize::to_source` 生成返回源码；
- 不要手工拼接 BAS 字符串绕开解析器；
- 返回的脚本必须能通过 `Parser`、结构校验和 `compile`；编译失败时宿主不会应用该结果；
- 如果模块返回 `params`，其键应在清单 `fields` 中声明；未知键会被宿主忽略或只保存在内部值表；
- `selected` 应在返回脚本中存在；否则宿主会保留原选中，不崩溃。

## 6. 宿主行为与并发

- 模块调用在后台线程执行；UI 线程只轮询结果，不阻塞窗口；
- 一次只能执行一个模块动作，执行期间再次点击会提示“模块正在执行上一个动作”；
- 请求发出时记录 `script`、选中对象和脚本修订号；返回时若用户已修改脚本或切换选中，
  结果会丢弃并提示“模块结果已过期”，避免覆盖用户编辑；
- 模块超时、协议错误、响应过大或 id 不匹配时会被 kill；模块进程下次动作会重新启动；
- 这些行为由 `gui/src/module_host.rs` 提供，模块不需要实现超时、重试或线程逻辑。

## 7. 最小 Rust 模块骨架

### 7.1 `Cargo.toml`

```toml
[package]
name = "bas-module-example"
version = "1.0.0"
edition = "2021"

[[bin]]
name = "example-effect"
path = "src/main.rs"

[dependencies]
bas-engine = { path = "../../rust", default-features = false }
serde_json = "1"
```

如果模块需要 Cairo/Pango 渲染，去掉 `default-features = false` 并确认系统库已安装。

### 7.2 `src/main.rs`

```rust
use std::io::{self, BufRead, Write};

use serde_json::{json, Value};

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(error) => {
                writeln!(stdout, "{{\"ok\":false,\"error\":\"invalid json: {error}\"}}")?;
                stdout.flush()?;
                continue;
            }
        };
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let mut response = dispatch(&request);
        response["id"] = id;
        writeln!(stdout, "{}", serde_json::to_string(&response)?)?;
        stdout.flush()?;
    }
    Ok(())
}

fn dispatch(request: &Value) -> Value {
    match request.get("method").and_then(Value::as_str) {
        Some("describe") => json!({
            "ok": true,
            "protocol": "bas-module/1",
            "module_id": "example-effect",
            "name": "示例特效",
            "version": "1.0.0"
        }),
        Some("invoke") => json!({
            "ok": false,
            "error": "implement apply/reroll here"
        }),
        _ => json!({"ok": false, "error": "unknown method"}),
    }
}
```

真实模块还应：
- 从 `request.context.script` 解析 AST；
- 从 `context.params` 读取并校验字段；
- 只对 `context.selected` 指向的对象操作；
- 返回 `script`、`status`、`selected`、`focus_time_ms` 等字段。

## 8. 新增模块检查清单

1. 创建 `modules/<module-id>/`，编写 `module.json`；
2. 实现 `describe` 和至少一个 `invoke` action；
3. 在 `modules/index.json` 的 `modules` 数组登记目录名；
4. 构建可执行文件到清单声明的路径；
5. 手工协议检查：

```bash
cd modules/<module-id>
printf '{"id":1,"method":"describe"}\n' | ./target/release/<executable>
```

6. 启动工作台，确认模块面板显示「已发现 37 个模块」（完整交付；新增模块开发期以
   实际数量为准），点击动作后状态栏出现模块返回的 `status`；
7. 检查脚本对照页能看到模块返回的新 BAS 源码；
8. 清理调试输出，确保 stdout 只有 JSON 协议行。

## 9. 测试要求

模块至少应覆盖：

- 纯业务函数：确定性、边界值、非法参数；
- 协议 `describe`：协议、`module_id`、版本；
- 协议 `invoke`：成功返回新脚本、`selected`、`params`；
- 错误路径：未知对象、非法字段、父级对象等；
- 返回的脚本能被 `bas_engine::Parser` 重新解析，并能通过 `compile`。

参考命令：

```bash
cd modules/<module-id>
cargo test --locked
cargo build --release --locked
```

工作台自身的模块宿主回归测试：

```bash
cd gui
cargo test --locked --bin bas-workbench
```

## 10. 版本与兼容

- 当前协议为 `bas-module/1`；破坏性协议变更必须升级为 `bas-module/2`，并同步修改宿主；
- 字段和动作的加法扩展优先保持向后兼容；
- v1 宿主只支持 `kind:"number"` 字段，非数字字段会在模块加载阶段报错；
- `actions` 的 id、label、kind 由模块维护；新增动作不需要修改 `workbench.rs`；
- 模块版本建议遵循语义化版本，清单 `version` 与面板右下角显示一致。

## 11. 安全与部署

- 模块是本地代码，不是安全沙箱；不要加载来源不明的模块；
- 宿主只允许模块目录内相对 `executable`，canonicalize 后校验前缀；
- 宿主使用 `env_clear()`，只保留 `PATH`；模块不要依赖宿主环境中的登录令牌等变量；
- 模块失败会被隔离为单个动作错误，不应影响主工作台；
- 交付时保留 release 可执行文件，避免把构建缓存打进交付包。

## 12. 相关文件

| 文件 | 作用 |
|---|---|
| `gui/src/module_host.rs` | 通用宿主：发现、懒加载、握手、invoke、超时、错误恢复 |
| `gui/src/workbench.rs` | 按清单渲染字段/动作，应用返回脚本，不含业务参数 |
| `modules/index.json` | 模块目录索引（37 个模块） |
| `modules/fly-danmaku/` | 独立乱飞模块参考实现 |
| `modules/fly-danmaku/module.json` | 参考清单：7 个数字字段、2 个动作 |
| `modules/fly-danmaku/src/fly.rs` | 乱飞业务纯函数 |
| `modules/fly-danmaku/src/lib.rs` | 模块协议实现 |
| `modules/preset-pack/` | 36 个预设模块共享的 Rust 效果引擎 |
| `modules/preset-pack/src/effects.rs` | 经典与主题共用的关键帧/效果基元（含 `scale` / `rotateX` / `rotateY`） |
| `modules/preset-pack/src/themes.rs` | 20 个主题的调色板、Glyph、风格（由目录生成） |
| `modules/preset-pack/src/themed.rs` | 20 个主题运动配方与 `·强` 变体 |
| `modules/theme-catalog.json` | 20 个主题包的源目录（20 个配方 + 20 个主题） |
| `modules/PRESETS.md` | 1040 个命名预设的模块/动作索引 |
| `tools/gen_preset_modules.py` | 生成 16 个经典 `module.json` 并复制二进制；自动调用主题生成器 |
| `tools/gen_theme_modules.py` | 生成 20 个主题 `module.json`、`themes.rs` 并登记索引 |
| `tools/check_presets.py` | 对 1040 个动作做真实 JSON Lines 协议巡检 |
| `tools/check_presets.js` | 用离线 `bas-core.js` 复核对象数/字节数/时长预算 |

## 13. 预设模块包（preset-pack）

`preset-pack` 是 36 个预设模块共用的效果引擎：16 个经典模块各 15 个命名动作
（`p01`…`p15`），20 个主题模块各 40 个命名动作（`p01`…`p40`，20 个运动配方 ×
标准 / `·强`）。每个模块目录只保留：

```text
modules/preset-enter/
├─ module.json                 # id、15 个动作、5 个数字字段
└─ target/release/preset-enter # 由 preset-pack release 二进制复制而来

modules/preset-cyber/
├─ module.json                 # id、40 个动作、5 个数字字段
└─ target/release/preset-cyber # 同一份 preset-pack 二进制复制
```

模块二进制从自身可执行文件路径推导模块目录（`target/release/<id>` → `modules/<id>`），
运行时读取同目录 `module.json` 的 `id` / `name` / `version` / `actions`，因此同一份
二进制可以安全地服务多个模块，而 `describe` 始终返回正确的 `module_id`。

主题模块的调色板、Glyph 与风格定义在 `modules/preset-pack/src/themes.rs`，由
`tools/gen_theme_modules.py` 根据 `modules/theme-catalog.json` 生成，不要手改生成文件；
20 个运动配方及 `·强` 变体在 `modules/preset-pack/src/themed.rs` 中实现。
`tools/gen_preset_modules.py` 在检测到主题目录时会自动调用主题生成器，因此一次生成
即可同时得到经典模块与主题模块，并维护 `modules/index.json`。

约定：

1. 经典模块固定 15 个动作，动作 id 为 `p01`…`p15`；`p15` 是确定性随机组合。
2. 主题模块固定 40 个动作，动作 id 为 `p01`…`p40`：`p01`…`p20` 为标准配方，
   `p21`…`p40` 为同配方 `·强` 变体；每个主题模块有独立的主题调色板与风格。
3. 所有预设模块字段固定为 `intensity`、`duration_ms`、`stagger_ms`、`count`、`seed`，
   全部为数字滑杆；动作由模块清单声明，宿主不硬编码主题名或参数。
4. 预设替换选中对象的动画链；父子对象会被明确拒绝，避免把舞台百分比写进父级局部坐标。
5. 所有输出都用 `serialize::to_source` 写回，并在模块内重新 `Parser::parse` + `load_str`
   校验；宿主不需要理解任何预设参数。
6. 预设引擎新增 `scale` / `rotateX` / `rotateY` 关键帧输出；`bas-engine` 可解析和采样
   这三个属性，Cairo 二维预览仍只渲染 `rotateZ`。
7. 修改预设或主题目录后运行：

```bash
cd modules/preset-pack
cargo test --release                   # 5 passed
cargo build --release --locked
cd ../..
python3 tools/gen_preset_modules.py    # 经典 + 主题模块
python3 tools/check_presets.py         # 36 modules / 1040 actions / 0 failures
node tools/check_presets.js            # 默认档 worst 26 / 37145 B / 3900 ms
PRESET_PROFILE=stress python3 tools/check_presets.py
node tools/check_presets.js var/preset-stress.json   # 压力档 worst 49 / 99706 B / 11760 ms
```

`tools/check_presets.py` 默认档把 1040 个动作的真实响应写入 `var/preset-check.json`，
压力档写入 `var/preset-stress.json`；`tools/check_presets.js` 用离线 `bas-core.js`
复核对象数/字节数/时长预算。
