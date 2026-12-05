# GPUI 0.12 交互 API 核验（拖拽 / 键盘 / 定位 / 输入）

只读核验真实源码，行号均指：`PRE=/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-pre-0.3.15`、`KIT=/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-kit-0.12.0`、`COMP=/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-component-0.12.0`、`BASE=/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-base-0.12.0`、`MAC=/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-pre-macros-0.3.15`、`LINUX=/root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-pre-linux-0.3.15`。本项目 `use gpui_kit::*;`；`KIT/src/lib.rs:101` 是 `pub use ::gpui::*;`，故 GPUI 类型都在 `gpui_kit::` 根下。

## 1. 鼠标事件、MouseButton、字段
`Div` 的公开方法是 `InteractiveElement` trait 的 fluent 方法，返回 `Self`：
```rust
// PRE/src/elements/div.rs:888-900 / 950-961 / 1026-1036 / 1012-1024
pub fn on_mouse_down(self, button: MouseButton,
    listener: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> Self;
pub fn on_mouse_up(self, button: MouseButton,
    listener: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static) -> Self;
pub fn on_mouse_move(self,
    listener: impl Fn(&MouseMoveEvent, &mut Window, &mut App) + 'static) -> Self;
pub fn on_mouse_up_out(self, button: MouseButton, // capture 阶段，元素外抬起
    listener: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static) -> Self;
```
内部过滤条件（决定拖出行为）：`on_mouse_down` 要 `Bubble && event.button==button && hitbox.is_hovered(window)`（`div.rs:126-140`）；`on_mouse_up` 同样 hovered（`div.rs:210-224`）；`on_mouse_move` 要 `Bubble && hitbox.is_hovered`（`div.rs:303-313`）。
- **MouseButton 路径：`gpui_kit::MouseButton`**（定义 `PRE/src/interactive.rs:453-486`：`Left/Right/Middle/Navigate(..)`）。
- 事件字段（`position` 均为窗口坐标）：

| 事件 | 字段 | 源码 |
|---|---|---|
| `MouseDownEvent` | `button`, `position`, `modifiers`, `click_count`, `first_mouse` | `interactive.rs:148-163` |
| `MouseMoveEvent` | `position`, `pressed_button: Option<MouseButton>`, `modifiers` | `interactive.rs:494-503` |
| `MouseUpEvent` | `button`, `position`, `modifiers`, `click_count` | `interactive.rs:185-197` |

`cx.listener` 签名：`Fn(&mut T, &E, &mut Window, &mut Context<T>)`（`PRE/src/app/context.rs:241-248`），用于捕获 view：
```rust
.on_mouse_down(MouseButton::Left, cx.listener(
    |this: &mut Self, ev: &MouseDownEvent, window, cx| {
        window.focus(&this.stage_focus, cx);
        this.drag_from = Some(ev.position);
    }))
```
## 2. 绝对 Bounds 与本地坐标
### `on_children_prepainted`
```rust
// PRE/src/elements/div.rs:1915-1925
pub fn on_children_prepainted(mut self,
    listener: impl Fn(Vec<Bounds<Pixels>>, &mut Window, &mut App) + 'static) -> Self;
```
- `Vec` 只含**直接子元素**，顺序同 `.children()`：`request_layout` 按 children 顺序收集 `child_layout_ids`（`div.rs:2049-2056`），prepaint 对每个 `window.layout_bounds(id)` 后 push（`div.rs:2094-2113`）。
- **是窗口绝对坐标，不是父相对**：`window.layout_bounds` 文档明确 “relative to the window” 且加 `window.element_offset()`（滚动偏移，`PRE/src/window.rs:5876-5892`）；`Element::prepaint` 收到的 `bounds` 就是它（`PRE/src/element.rs:440`、`480-487`）。
- **例外 1**：该 Div 自己 `.track_scroll(&handle)` 时，只写入 `ScrollHandleState.child_bounds`，没有 push 到传给 listener 的 `children_bounds`（`div.rs:2094-2103` 对比 `2146-2147`）→ listener 收到**空 Vec**。
- **例外 2**：该 Div 自己 `overflow_y_scroll` 但无 `track_scroll` 时，子 bounds 在本元素 `scroll_offset` 应用前计算（`div.rs:2104-2113`、`2131`），是内容坐标；要加 `ScrollHandle::offset()` 才是当前窗口坐标。普通非滚动容器无此问题。
- listener 是 `Fn` 且没有事件参数，**不能直接传 `cx.listener`**；用 `Rc<Cell<Option<Bounds<Pixels>>>>` 或 `cx.entity().update`。
### `canvas(prepaint, paint)`
```rust
// PRE/src/elements/canvas.rs:10-19
pub fn canvas<T>(
    prepaint: impl 'static + FnOnce(Bounds<Pixels>, &mut Window, &mut App) -> T,
    paint: impl 'static + FnOnce(Bounds<Pixels>, T, &mut Window, &mut App),
) -> Canvas<T>;
```
`prepaint` 的 bounds 是该 canvas 自身最终布局框，窗口绝对坐标（同样来自 `window.layout_bounds`：`element.rs:440,480-487`；`canvas.rs:63`）；`paint` 收到同一 bounds（`canvas.rs:66-79`）。回调是 `'static`，存 view 仍需 `Rc<Cell<..>>`。
### 本地坐标换算
`Bounds.origin/size` 公开（`PRE/src/geometry.rs:724-729`），`Point.x/y` 公开（`geometry.rs:86-90`），`Pixels::as_f32`（`geometry.rs:2881-2883`）：
```rust
let local = event.position - bounds.origin; // Point<Pixels>，窗口 -> 本地
let (x, y) = (local.x.as_f32(), local.y.as_f32());
let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
```
`bounds.localize(&event.position)` 也可，但元素外返回 `None`（`geometry.rs:1638-1642`）；拖拽越界用直接相减再 `clamp`。
## 3. 点击拖拽最小骨架
```rust
use std::cell::Cell;
use std::rc::Rc;
use gpui_kit::*;
struct Stage {
    stage_focus: FocusHandle,
    canvas_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    drag_from: Option<Point<Pixels>>,
    playhead: f32,
}
impl Stage {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            stage_focus: cx.focus_handle(), // App::focus_handle, PRE/src/app.rs:3315-3320
            canvas_bounds: Rc::new(Cell::new(None)),
            drag_from: None,
            playhead: 0.0,
        }
    }
}
impl Render for Stage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let canvas_bounds = self.canvas_bounds.clone();
        div()
            .relative().size_full()
            .on_children_prepainted(move |children, _, _| {
                canvas_bounds.set(children.first().copied());
            })
            .track_focus(&self.stage_focus)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                window.focus(&this.stage_focus, cx);
                if let Some(b) = this.canvas_bounds.get() {
                    this.drag_from = Some(ev.position - b.origin);
                }
            }))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, _cx| {
                if this.drag_from.is_none() { return; }
                let Some(b) = this.canvas_bounds.get() else { return; };
                let local = ev.position - b.origin;
                this.playhead = local.x.as_f32().clamp(0.0, b.size.width.as_f32());
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.drag_from = None))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.drag_from = None))
            .child(div().size_full())
            .id("stage")
    }
}
```
**拖出元素会怎样**：`on_mouse_move`/`on_mouse_up` 都要求 `hitbox.is_hovered(window)`（`div.rs:303-313`、`210-224`）；`HitboxId::is_hovered` 未捕获指针时做 hit-test，离开即 false（`window.rs:799-807`）。因此移动/抬起在元素外都不触发；不加处理时 `drag_from` 会一直保留。
替代方案（按推荐次序）：
1. `on_drag` + `on_drag_move`：`on_drag_move` 在 **Capture** 阶段只检查 `cx.active_drag` 类型、**不做 hover 检查**（`div.rs:360-383`，公开方法 `1072-1078`），拖出元素仍收到移动。`on_drag` 需 `.id()`，按住后移动超过 2px 才启动（阈值 `div.rs:52`、`3091`）。
```rust
#[derive(Clone)] struct Scrub;
div().id("stage").on_drag(Scrub, |_, _, _, cx| cx.new(|_| Empty)) // Empty: Render, element.rs:177
    .on_drag_move::<Scrub>(cx.listener(|this: &mut Stage, ev: &DragMoveEvent<Scrub>, _, _| {
        let Some(b) = this.canvas_bounds.get() else { return; };
        let local = ev.event.position - b.origin; // ev.bounds 也是本元素窗口 bounds
        this.playhead = local.x.as_f32().clamp(0.0, b.size.width.as_f32());
    }))
```
2. `window.capture_pointer(hitbox_id)` 存在（`window.rs:3797-3805`；鼠标抬起自动释放 `6617-6620`），但 `Div` 的 `on_mouse_down` **拿不到 `HitboxId`**，普通 Div listener 里无法直接捕获；需自定义 `Element` 在 prepaint 里 `window.insert_hitbox(...)` 保存 id（`window.rs:5900`）。
3. 把 `on_mouse_move` 挂到始终 hovered 的外层容器，用舞台 bounds 换算；指针离开窗口仍收不到。
## 4. 键盘与焦点
- 创建：`cx.focus_handle()`。它是 `App::focus_handle`（`PRE/src/app.rs:3315-3320`），`Context` 通过 Deref 到 App（`PRE/src/app/context.rs:25-33`）；`FocusHandle::new` 是 `pub(crate)`（`window.rs:557`），外部不可直接构造。
- 绑定：`div().track_focus(&handle)`（`InteractiveElement::track_focus`，`div.rs:809-816`，同时置 `focusable=true`）。必须随元素渲染，`window.focus` 才有可用的 focus node。
- 点击取得焦点：`window.focus(&handle, cx)`（`window.rs:2770-2774`）或 `handle.focus(window, cx)`（`615-618`），放在 `on_mouse_down` 里。
- `on_key_down` 公开签名（`div.rs:1176-1186`；内部只处理 Bubble，`520-530`）：
```rust
pub fn on_key_down(self,
    listener: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static) -> Self;
// KeyDownEvent { keystroke: Keystroke, is_held: bool, prefer_character_input: bool }  interactive.rs:23-35
// Keystroke { modifiers: Modifiers, key: String, key_char: Option<String> }  platform/keystroke.rs:18-33
```
**Space 用 `key == "space"`，不要用 `" "`**：Linux 映射 `Keysym::space => "space"`（`LINUX/src/linux/platform.rs:1533`）；`with_simulated_ime` 只对 `key=="space"` 填 `key_char=Some(" ")`（`platform/keystroke.rs:274-277`）；Div 自身激活也用 `stroke.key.eq("space")`（`div.rs:3141,3158`），测试用 `key_down(...,"space")`（`div.rs:5630`）。
```rust
.on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
    // 只有舞台自身聚焦才处理；Textarea 聚焦时 is_focused == false
    if !this.stage_focus.is_focused(window) { return; } // window.rs:620-623
    if event.keystroke.key == "space" && !event.keystroke.modifiers.modified() {
        this.playhead = 0.0; // 换成你的播放/暂停动作
        cx.notify();
        cx.stop_propagation();
    }
}))
```
舞台若是包含 Textarea 的祖先，Textarea 聚焦时 key 事件会 Bubble 到舞台（`div.rs:526`），所以 **`is_focused` 守卫必需**；也可用 `window.has_focused_input(cx)`（`COMP/src/window_ext.rs:139-141,266-280`）排除所有输入框。不要无条件 `stop_propagation`，否则 Textarea 的空格被全局吞掉。
## 5. 绝对定位覆盖层
`.absolute()`/`.relative()` 是 `Styled` 的链式方法（`PRE/src/styled.rs:26-32`；生成器 `MAC/src/styles.rs:108-121`），`.top/.left/.w/.h/.inset_0/.rounded/.overflow_hidden` 均由 macro 生成（`styles.rs:531-617,803-856,926-932,1161-1170`）：
```rust
div().relative().size_full().child(
    div().absolute()
        .top(px(8.0)).left(px(8.0))       // 取 impl Into<Length>，Pixels->Length: geometry.rs:3866
        .w(px(240.0)).h(px(120.0))
        .inset_0()                        // 预生成零参方法；也可 .inset(px(0.))
        .rounded(px(4.0))                 // 取 impl Into<AbsoluteLength>，geometry.rs:3426
        .overflow_hidden()                // styles.rs:129-139
        .child("overlay"))
```
以上全部真实存在；绝对定位子元素的包含块是最近的 non-static 祖先（这里 `.relative()`）。
## 6. 光标样式
`CursorStyle` 路径 **`gpui_kit::CursorStyle`**（定义 `PRE/src/platform.rs:3113-3197`；根重导出 `PRE/src/gpui.rs:139`）。Div 可直接用生成的 `.cursor(...)`（`PRE/src/styled.rs:32`；签名 `MAC/src/styles.rs:164-166`）：
```rust
div().cursor(CursorStyle::PointingHand) // 或 .cursor_pointer()/.cursor_move()/.cursor_text()
```
若手写字段：`StyleRefinement::mouse_cursor` 公开（`PRE/src/style.rs:299`），但 `Styled::style(&mut self)` 返回 `&mut StyleRefinement`，不能直接链式：
```rust
let mut el = div().child("x");
el.style().mouse_cursor = Some(CursorStyle::OpenHand);
el
```
## 7. Textarea 只读 / InputState 数值输入
- `TextareaState = InputBaseState<TextareaMode>`（`BASE/src/input/textarea/mod.rs:10`）。`Textarea` 元素有公开 `.disabled(bool)` / `.readonly(bool)`（`COMP/src/input/textarea.rs:107-120`）；readonly 仍可聚焦、选中、复制，只拒绝用户修改（`112-116`）。
- `InputBaseState` 公开 `set_disabled(&mut self, bool, &mut Context<Self>)`（`BASE/src/input/base/state.rs:1506-1518`）、`set_readonly(...)`（`1532-1543`）、`is_editable()`（`1550-1552`）。**state 上的 `readonly()`/`disabled()` 是 `pub(crate)`**（`1501,1527`），外部不能用；`Textarea` 每次 prepaint 会把元素标志写回 state（`COMP/src/input/input.rs:764-765`），不要同时用“元素固定 false + state 手动 true”，后者会被覆盖。
```rust
Textarea::new(&self.editor).readonly(self.is_readonly).disabled(false) // 元素级
self.editor.update(cx, |state, cx| state.set_readonly(true, cx));      // 或状态级
```
- `InputState = InputBaseState<InputMode>`（`BASE/src/input/input/mod.rs:10`），构造 `InputState::new(window, cx)`（`state.rs:13858`）。`value()` 返回 **`SharedString`**（`state.rs:1729`）；`set_value(impl Into<InputContent>, &mut Window, &mut Context<Self>)` 不触发 Change（`state.rs:1344-1368`）。
- 订阅 `InputEvent::Change`（`state.rs:144-151`）：
```rust
let input = cx.new(|cx| InputState::new(window, cx).default_value("0"));
let _sub = cx.subscribe(&input, |this: &mut Self, input, event: &InputEvent, cx| {
    if matches!(event, InputEvent::Change) {
        if let Ok(v) = input.read(cx).value().parse::<f32>() { this.value = v; }
    }
});
```
`Subscription` 必须保存（drop 即取消订阅）。
## 8. Slider
`SliderState/SliderEvent/SliderValue` 组件重导出（`COMP/src/slider.rs:6`），定义在 `BASE/src/slider.rs`：
```rust
pub enum SliderEvent { Change(SliderValue), Release(SliderValue) } // 20-28
pub enum SliderValue { Single(f32), Range(f32, f32) }              // 35-38
pub fn new() -> Self;                                             // 191
pub fn min(mut self, min: f32) -> Self;                           // 206
pub fn max(mut self, max: f32) -> Self;                           // 223
pub fn step(mut self, step: f32) -> Self;                         // 236
pub fn default_value(mut self, value: impl Into<SliderValue>) -> Self; // 287
pub fn set_value(&mut self, value: impl Into<SliderValue>, _: &mut Window, cx: &mut Context<Self>); // 294-300
pub fn value(&self) -> SliderValue;                               // 306
```
`min/max/step/default_value` 消费 `self`，在 `cx.new` 里链式构造；`set_value` 需要 `&mut Window`。订阅（**没有 `Slider::on_change`**，唯一入口 `EventEmitter<SliderEvent>`，`BASE/src/slider.rs:1128`）：
```rust
let slider = cx.new(|_| SliderState::new().min(0.0).max(100.0).step(0.5).default_value(50.0));
let _sub = cx.subscribe(&slider, |this: &mut Self, _state, event: &SliderEvent, cx| {
    if let SliderEvent::Change(SliderValue::Single(v)) = event { // v: &f32
        this.value = *v; cx.notify();
    }
});
Slider::new(&self.slider) // 渲染
self.slider.update(cx, |state, cx| state.set_value(v, window, cx)); // 程序化 seek
```
`Range` 需另分支或用 `value.end()`。
## 9. 滚动容器
```rust
let scroll = ScrollHandle::new(); // PRE/src/elements/div.rs:4343-4362；请存入 view 字段
div().id("log").size_full()
    .overflow_y_scroll()     // div.rs:1581-1585
    .track_scroll(&scroll)   // div.rs:1595-1599
    .child(div().children(rows))
```
`overflow_y_scroll`/`track_scroll` 是 `StatefulInteractiveElement`，只实现给 `Stateful<E>`（`div.rs:4189-4194`），所以**必须先 `.id(...)`**；裸 `Div` 上编译失败。`ScrollHandle` 不是必需：overflow 会在 element state 建内部 `scroll_offset`（`div.rs:2353-2378`），但只有 `track_scroll` 才能外部 `offset()`（`4361-4364`）/程序化滚动。注意 `.track_scroll` 的 Div 上 `on_children_prepainted` 收到空 Vec（`div.rs:2094-2103`），不要在同一 Div 上依赖两者。
## 10. 不存在 / 易误用 API

| 写法 | 结论与依据 |
|---|---|
| `Div::bounds()` | 不存在；`div.rs` 只有 `ScrollHandle::bounds`（`4410`）。bounds 靠 prepaint 回调或 `ScrollHandle::bounds()`。 |
| `capture_mouse_move` / `capture_any_mouse_move` | 不存在；只有 `capture_any_mouse_down/up`（`146,230`）、`on_mouse_move`（`303`）、`on_drag_move`（`360`）。 |
| `on_mouse_move` 拖出仍触发 | 错；要求 hovered（`div.rs:303-313`、`window.rs:799-807`）。用 `on_drag_move` 或外层容器。 |
| `on_mouse_up` 接住元素外抬起 | 错；要求 hovered（`div.rs:210-224`）。用 `on_mouse_up_out`（`1012-1024`，定义 `283-297`）。 |
| 事件含 `bounds`/本地坐标字段 | 不存在；只有 `position` 等（`interactive.rs:148-163,494-503`）。bounds 自己存。 |
| `Div::focus()` builder | 不存在；用 `track_focus`（`div.rs:809-816`）+ `window.focus(&handle,cx)`（`window.rs:2770-2774`）。 |
| `FocusHandle::new()` | 外部不可用：`pub(crate)`（`window.rs:557`）；用 `cx.focus_handle()`（`app.rs:3318`）。 |
| `KeyDownEvent.key` | 不存在；字段是 `.keystroke`（`interactive.rs:25-35`），再取 `.keystroke.key`（`keystroke.rs:27`）。 |
| `keystroke.key == " "` 判 Space | 错；平台值是 `"space"`（`LINUX/src/linux/platform.rs:1533`），`" "` 是 `key_char`（`keystroke.rs:274-277`）。 |
| `TextArea` / `TextAreaState` | 拼写不存在；是 `Textarea` / `TextareaState`（`COMP/src/input/textarea.rs:14`、`BASE/src/input/textarea/mod.rs:10`）。 |
| `TextareaState::readonly()` / `disabled()` 作 builder | 外部不可用：`pub(crate)`（`BASE/src/input/base/state.rs:1501,1527`）；用 setter 或元素方法。 |
| `Slider::on_change` / `SliderState::on_change` | 不存在；只能 `cx.subscribe` 到 `EventEmitter<SliderEvent>`（`BASE/src/slider.rs:1128`）。 |
| `SliderState::min/max/step/default_value` 用 `&mut self` | 错；消费 `self` 返回 `Self`（`slider.rs:206,223,236,287`）；`set_value` 才是 `&mut self`（`294-300`）。 |
| `InputState::new(cx, ...)` | 错；签名 `new(window: &mut Window, cx: &mut Context<Self>)`（`BASE/src/input/base/state.rs:13858`）。 |
| `InputState::value() -> String` | 错；返回 `SharedString`（`state.rs:1729`）。 |
| `overflow_y_scroll()`/`track_scroll()` 直接接裸 `Div` | 错；只实现给 `Stateful<E>`（`div.rs:4189-4194`），先 `.id(...)`。 |
| `on_children_prepainted` 传 `cx.listener` | 签名不匹配（无 `&E` 参数，`div.rs:1918-1921`）；用 `Rc<Cell<..>>`/`entity.update`。 |
| `.track_scroll` 的 Div 期待 prepaint bounds | 当前实现返回空 Vec（`div.rs:2094-2103` vs `2146-2147`）。 |
| `.style().mouse_cursor = ...` 直接链式 | 不能；`style(&mut self)` 返回 `&mut StyleRefinement`，先 `let mut el`（`style.rs:299`）。优先 `.cursor(...)`（`MAC/src/styles.rs:164-166`）。 |
