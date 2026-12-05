# fly-danmaku 模块

独立进程模块。工作台不编译、不链接它的实现，只在启动时读取
`module.json`；首次调用动作时启动进程，通过 JSON Lines 模块协议握手和调用。

```text
module.json     模块清单：能力、面板字段、动作、可执行文件
src/fly.rs      乱飞业务逻辑（纯函数，直接操作 bas-engine AST）
src/lib.rs      模块协议：describe / invoke(apply / reroll)
src/main.rs     stdin/stdout JSON Lines 服务进程
tests/fly.rs    8 项测试：轨迹、确定性、协议、父级对象拒绝
```

## 构建

```bash
cd modules/fly-danmaku
cargo build --release --locked
```

产物：

```text
target/release/bas-module-fly-danmaku
```

## 协议

完整接口规范（清单 schema、describe/invoke、超时、错误处理、最小骨架）见
[`../README.md`](../README.md)。本模块的约定：

```json
{"id":1,"method":"describe"}
{"id":2,"method":"invoke","action":"apply","context":{"script":"...","selected":"a","stage_w":960,"stage_h":540,"params":{"min_angle_deg":15,"max_angle_deg":165,"distance":320,"duration_ms":1200,"rotate_speed":90,"count":3,"seed":2026}}}
```

- `apply`：单条或 burst，返回新 BAS 源码、选中的对象、预览时间点、状态文本；
- `reroll`：返回 `params.seed`，工作台只把这个值写回随机种子字段；
- 7 个字段全部为数字字段：角度、距离、持续时间、自旋、份数、种子；
- 父级子对象（`parent` 非空）返回明确错误，避免把舞台百分比写进父级局部坐标。

`module.json` 的 `panel.actions`：

```json
{"id":"apply","label":"应用乱飞效果","kind":"primary"}
{"id":"reroll","label":"换一个方向","kind":"secondary"}
```

## 新增模块

通用步骤见 [`../README.md`](../README.md)。本模块的构建与验证：

```bash
cd modules/fly-danmaku
cargo test --locked
cargo build --release --locked
printf '{"id":1,"method":"describe"}\n' | ./target/release/bas-module-fly-danmaku
```

模块实现只放在 `src/fly.rs`（业务）与 `src/lib.rs`（JSON 协议），
不要修改 `gui/src/workbench.rs` 来接入新参数。
