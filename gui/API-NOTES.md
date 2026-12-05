# GPUI Kit 0.12.0 / gpui-pre 0.3.15 / gpui-component 0.12.0 — exact API notes

Researched by reading the **actual downloaded crate sources**, not docs or memory.

Versions in `Cargo.lock` of this crate (verified):

| crate | version | note |
|---|---|---|
| `gpui-kit` | 0.12.0 | facade: `gpui` + `gpui-base` + `gpui-component` + `gpui-kit-assets` |
| `gpui-pre` | 0.3.15 | Zed GPUI snapshot `zed@a36d485` (`gpui-pre-0.3.15/Cargo.toml:23,49-50`) |
| `gpui-component` | 0.12.0 | styled components; editing engine lives in `gpui-base` |
| `gpui-base` | 0.12.0 | `InputState`/`TextareaState`/`EditorState`, `SliderState`, `Theme` |
| `image` | 0.25.9 (transitive) | needed directly to build a `RenderImage` |

Paths below are abbreviated:

```
PRE   = /root/.cargo/registry/src/rsproxy.cn-e3de039b2554c837/gpui-pre-0.3.15
KIT   = /root/.cargo/registry/src/rsproxy.cn-e3de039b2554c837/gpui-kit-0.12.0
COMP  = /root/.cargo/registry/src/rsproxy.cn-e3de039b2554c837/gpui-component-0.12.0
BASE  = /root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-base-0.12.0
LINUX = /root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-pre-linux-0.3.15
WGPU  = /root/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-pre-wgpu-0.3.15
```

---

## 0. TL;DR — what is true and what is false for these exact versions

| Question | Answer |
|---|---|
| `RenderImage { image, frame, .. }` struct literal | **Does not exist.** `RenderImage` has only one public field (`id`); the frame data is private. Construct with `RenderImage::new(...)`. |
| `Image::from_bytes(ImageFormat::Rgba8, …)` | **Does not exist.** `ImageFormat` is the *clipboard* format enum (`Png/Jpeg/Webp/Gif/Svg/Bmp/Tiff/Ico/Pnm`); there is no `Rgba8`. |
| `ImageFrame`, `FrameId` | **Do not exist** anywhere in `PRE/src`. |
| `img(...)` element | Exists: `pub fn img(source: impl Into<ImageSource>) -> Img` (`PRE/src/elements/img.rs:197`). `Arc<RenderImage>` converts into `ImageSource`. |
| Raw RGBA support | Only via `RenderImage`, and the bytes must be **BGRA**, not RGBA (`PRE/src/assets.rs:42-43`). |
| `TextArea` / `TextAreaState` | **Wrong spelling.** It is `Textarea` / `TextareaState`. |
| `InputState::new(cx, …)` | Wrong arity: `InputState::new(window, cx)` (`BASE/src/input/base/state.rs:13858`). |
| `Slider::on_change` | **Does not exist.** Subscribe to `SliderEvent` on the state entity (`BASE/src/slider.rs:20-28,1128`). |
| `Button::primary()` | Exists, but comes from trait `ButtonVariants` (must be imported). |
| `cx.spawn(async move \|this, cx\| …)` | Correct, and the closure must be an **async closure** (`AsyncFnOnce`), not `move \|..\| async move { .. }`. |
| `WindowOptions::title(..)` builder | **Does not exist.** Struct literal; title is `titlebar: Some(TitlebarOptions { title: … })`. |
| `gpui_kit::gpui::*` is the upstream `gpui` crate | No — `gpui_kit::gpui` is a hidden alias of **`gpui_kit` itself** (`KIT/src/lib.rs:117`); the GPUI items come from `pub use ::gpui::*` at the kit root (`KIT/src/lib.rs:101`). Use `use gpui_kit::*;`. |
| Xvfb needs `WINIT_UNIX_BACKEND` | **No.** GPUI 0.3.15 does not use winit at all; the string appears nowhere in the dependency sources. See §10. |

---

## 1. Crate map and the imports you actually need

`KIT/src/lib.rs`:

```rust
101: pub use ::gpui::*;                     // GPUI itself, at the kit root
117: pub use crate as gpui;                 // #[doc(hidden)] alias to the KIT, not to ::gpui
142: pub use ::gpui_platform as platform;   // desktop/web platform entry points
158: pub use ::gpui_base as base;           // gpui-base (editing engine, base widgets)
170: pub use ::gpui_component as component; // styled component library (feature "component", default on)
173: pub use ::gpui_kit_assets as assets;   // bundled Lucide icons (feature "assets", default on)
207: pub fn init(cx: &mut App)              // -> gpui_component::init(cx)
181: pub fn open_window<V: Render>(...)     // mounts base::Root around your view
```

Consequences:

* `use gpui_kit::*;` gives you **all of GPUI** (`div`, `px`, `img`, `RenderImage`, `Window`, `WindowOptions`, `prelude`, …).
* `use gpui_kit::component::*;` gives you `gpui_component`'s root re-exports (`Button`, `Slider`, `h_flex`, `v_flex`, `StyledExt`, `ActiveTheme`, `Theme`, `ThemeMode`, …).
* `use gpui_kit::component::input::…` and `::slider::…`, `::button::…` are the precise module paths.
* `gpui_kit::gpui::*` works, but it is the *kit* re-exported as `gpui` (so the items are identical to `gpui_kit::*`). Do not also `extern crate gpui`; the project has no `gpui` dependency.

Recommended import block for this project (avoids glob ambiguities, e.g. `gpui::Size<T>` vs `gpui_component::Size`):

```rust
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState, Input, InputEvent, InputState,
                                 Textarea, TextareaState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState, SliderValue};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, Theme, ThemeMode};
use gpui_kit::*; // GPUI: div, px, size, point, Bounds, img, RenderImage, prelude::*, ...
```

`prelude::*` (re-exported through `gpui_kit::*`) is required for `.child()`, `.into_any_element()`,
`Render`, `Styled`, `StyledImage`, `AppContext`, `FluentBuilder` (`PRE/src/prelude.rs`).

---

## 2. Root / init / application / theme (question 7)

### 2.1 `gpui_kit::init`

```rust
// KIT/src/lib.rs:207
pub fn init(cx: &mut App) {
    #[cfg(feature = "component")]
    gpui_component::init(cx);      // theme::init, global_state, inspector, root, gpui_base::init,
                                   // input::init, diff, date_picker, dock, sheet, list, command,
                                   // carousel, notification, popover, questionnaire, menu, table,
                                   // tooltip  (COMP/src/lib.rs:132-153)
    #[cfg(not(feature = "component"))]
    gpui_base::init(cx);
}
```

Call it **once, first**, inside `run`.

### 2.2 `application()` and `with_assets`

```rust
// PRE/src/app.rs:266
pub fn with_assets(self, asset_source: impl AssetSource) -> Self
// PRE/src/app.rs:312
pub fn run<F>(self, on_finish_launching: F) where F: 'static + FnOnce(&mut App)
```

`gpui_kit::application()` = `platform::application()`:

```rust
// gpui-pre-platform-0.3.15/src/gpui_platform.rs:16
pub fn application() -> gpui::Application {
    gpui::Application::with_platform(current_platform(false))
}
```

`gpui_kit::assets::Assets` is a unit struct implementing `AssetSource`
(`gpui-kit-assets-0.12.0/src/native_assets.rs`), i.e. `with_assets(gpui_kit::assets::Assets)`.

### 2.3 Theme

```rust
// COMP/src/theme/mod.rs:44
pub trait ActiveTheme { fn theme(&self) -> &Theme; }
// COMP/src/theme/mod.rs:419
pub fn change(mode: impl Into<ThemeMode>, _window: Option<&mut Window>, cx: &mut App)
// COMP/src/theme/mod.rs:846
pub enum ThemeMode { #[default] Light, Dark }
```

`Theme` derefs to `ThemeColor` (`COMP/src/theme/mod.rs:240`), so `cx.theme().background` works.
`Theme: Clone` (`COMP/src/theme/mod.rs:161`), `#[non_exhaustive]` — use `Theme::default()`, never a struct literal.

Boot:

```rust
fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx);
            // ... open_window here (see §3)
        });
}
```

There is **no** `gpui_kit::application().with_theme(...)`. Theme is global state mutated through `Theme::change`.

---

## 3. Window options and `open_window` (question 6)

### 3.1 `WindowOptions` — plain struct, **no builder methods**

```rust
// PRE/src/platform.rs:2698
pub struct WindowOptions {
    pub window_bounds: Option<WindowBounds>,        // 2702
    pub titlebar: Option<TitlebarOptions>,          // 2705
    pub focus: bool,                                // 2708
    pub show: bool,                                 // 2711
    pub kind: WindowKind,                           // 2714
    pub is_movable: bool,                           // 2719
    pub is_resizable: bool,                         // 2753
    pub is_minimizable: bool,                       // 2756
    pub display_id: Option<DisplayId>,              // 2760
    pub window_background: WindowBackgroundAppearance,
    pub app_id: Option<String>,
    pub window_min_size: Option<Size<Pixels>>,      // 2769
    pub window_decorations: Option<WindowDecorations>, // 2773
    pub icon: Option<Arc<image::RgbaImage>>,        // 2776 (X11 only)
    pub inactive_frame_interval: Option<Duration>,  // 2738, default ≈30 fps
    // ... (see source for the full list)
}
```

`impl WindowOptions` does **not** exist (grep across `PRE/src` and `COMP/src`: no hits).
Build with a struct literal + `..Default::default()`; `Default` is hand-written at `PRE/src/platform.rs:2889`.

```rust
// PRE/src/platform.rs:2855
pub enum WindowBounds {
    Windowed(Bounds<Pixels>),
    Maximized(Bounds<Pixels>),
    Fullscreen(Bounds<Pixels>),
}
// PRE/src/platform.rs:2884
pub fn centered(display_id: Option<DisplayId>, size: Size<Pixels>, cx: &App) -> Self
// PRE/src/platform.rs:2922
pub struct TitlebarOptions {          // #[derive(Debug, Default)]
    pub title: Option<SharedString>,
    pub appears_transparent: bool,
    pub traffic_light_position: Option<Point<Pixels>>,
}
```

### 3.2 `gpui_kit::open_window`

```rust
// KIT/src/lib.rs:181
pub fn open_window<V: Render>(
    options: WindowOptions,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> Result<(AnyWindowHandle, Entity<V>)>
```

It wraps your view in `gpui_base::Root` (`KIT/src/lib.rs:181-196`, Root created at line 191) — that Root is what dialogs,
notifications and popovers need; do not build your own Root.

Compile-ready:

```rust
let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx); // or Bounds::new(point(..), size(..))
let options = WindowOptions {
    titlebar: Some(TitlebarOptions {
        title: Some("BAS 在线工作台".into()),
        ..Default::default()
    }),
    window_bounds: Some(WindowBounds::Windowed(bounds)),
    window_min_size: Some(size(px(1120.), px(720.))),
    ..Default::default()
};

let (_handle, view) = gpui_kit::open_window(options, cx, |window, cx| {
    cx.new(|cx| Workbench::new(window, cx))
})?;
```

`Window::set_window_title(&mut self, title: &str)` exists for runtime retitling (`PRE/src/window.rs:3452`).

---

## 4. Raw RGBA bytes → pixels in the window (question 1)

### 4.1 The data type is `RenderImage`, and it is **BGRA**

```rust
// PRE/src/assets.rs:42
/// A cached and processed image, in BGRA format
pub struct RenderImage {
45:    pub id: ImageId,
47:    pub(crate) scale_factor: f32,   // private
48:    data: SmallVec<[Frame; 1]>,     // private
49: }
```

> There is no `gpui-pre-0.3.15/src/rendering.rs`: the scene graph is `PRE/src/scene.rs`, and the
> GPU backend is the separate `gpui-pre-wgpu` crate (`WGPU/src/wgpu_renderer.rs`, `wgpu_atlas.rs`).

```rust
// PRE/src/assets.rs:61
pub fn new(data: impl Into<SmallVec<[Frame; 1]>>) -> Self
// PRE/src/assets.rs:72  pub fn as_bytes(&self, frame_index: usize) -> Option<&[u8]>
// PRE/src/assets.rs:79  pub fn size(&self, frame_index: usize) -> Size<DevicePixels>
// PRE/src/assets.rs:104 pub fn frame_count(&self) -> usize
```

Facts:

* `RenderImage` is **not** `Clone` and has **no public frame/image fields**; the only way to build one
  is `RenderImage::new(..)`, then wrap it in `Arc`.
* `Frame` is `image::Frame` (the `image` crate), and `Frame::new(buffer: RgbaImage)` takes
  `image::RgbaImage = ImageBuffer<Rgba<u8>, Vec<u8>>` (`image-0.25.9/src/animation.rs:88`).
  GPUI only *interprets the bytes* as BGRA; the `Rgba<u8>` pixel type is just a byte container.
* `RenderImage::new` accepts `Vec<Frame>`, `[Frame; 1]`, or `SmallVec<[Frame; 1]>`
  (smallvec: `impl<A: Array> From<Vec<A::Item>> for SmallVec<A>` and `impl<A: Array> From<A> for SmallVec<A>`).
  So **no direct `smallvec` dependency is needed** — `RenderImage::new(vec![frame])` compiles
  (verified with a standalone `smallvec 1.16` build).
* The crate itself proves the channel order: every decode path swaps R and B before constructing:

```rust
// PRE/src/platform.rs:3481-3486
let mut data = image.into_rgba8();
for pixel in data.chunks_exact_mut(4) {
    pixel.swap(0, 2);              // RGBA -> BGRA
}
Ok(SmallVec::from_elem(Frame::new(data), 1))
```

…and the WGPU image atlas is created as `wgpu::TextureFormat::Bgra8Unorm`
(`WGPU/src/wgpu_atlas.rs:441`), which confirms the expected byte layout.

### 4.2 Converting an RGBA8 buffer (Cairo readback) into `Arc<RenderImage>`

Add to `gui/Cargo.toml` (**`image` is not currently a direct dependency; `gpui` does not re-export it**):

```toml
[dependencies]
gpui-kit = "0.12"
bas-engine = { path = "../rust" }
image = "0.25"        # 0.25.9 is already in Cargo.lock; same version gpui-pre uses
```

```rust
use std::sync::Arc;
use gpui_kit::{RenderImage, img, px};   // or `use gpui_kit::*;`
use image::{Frame, RgbaImage};

/// `rgba` must be tightly packed RGBA8: width * height * 4 bytes.
/// (bas-engine::cairo::CairoRenderer::rgba() returns exactly this order —
///  it un-premultiplies and writes R,G,B,A; see rust/cairo.rs:612-647.)
pub fn render_image_from_rgba(rgba: &[u8], width: u32, height: u32) -> Arc<RenderImage> {
    assert_eq!(rgba.len(), width as usize * height as usize * 4, "bad rgba buffer");

    let mut bgra = rgba.to_vec();
    for pixel in bgra.chunks_exact_mut(4) {
        pixel.swap(0, 2); // R<->B  => BGRA, the layout RenderImage/GPUI expects
    }

    let buffer: RgbaImage = RgbaImage::from_raw(width, height, bgra)
        .expect("RgbaImage::from_raw: width*height*4 mismatch");

    // Frame::new sets a zero delay; a single frame means "static image".
    Arc::new(RenderImage::new(vec![Frame::new(buffer)]))
}
```

> If your readback is native Cairo `ARGB32` words instead of RGBA (little-endian memory order is
> B,G,R,A), **do not** swap. Check one known pixel; there is no runtime flag in GPUI.

### 4.3 The `img()` element

```rust
// PRE/src/elements/img.rs:196
#[track_caller]
pub fn img(source: impl Into<ImageSource>) -> Img

// PRE/src/elements/img.rs:37
#[derive(Clone)]
pub enum ImageSource {
    Resource(Resource),
    Render(Arc<RenderImage>),   // <- our case
    Image(Arc<Image>),
    Custom(Arc<dyn Fn(&mut Window, &mut App) -> Option<Result<Arc<RenderImage>, ImageCacheError>>>),
}

// PRE/src/elements/img.rs:103
impl From<Arc<RenderImage>> for ImageSource { fn from(value: Arc<RenderImage>) -> Self { Self::Render(value) } }
```

So both of these compile:

```rust
img(render_image.clone())                       // Arc<RenderImage>: Into<ImageSource>
img(ImageSource::Render(render_image.clone()))  // explicit variant
```

`img(RenderImage)` **by value does not** compile — only `Arc<RenderImage>` is accepted.

`Img` implements `Styled` (`PRE/src/elements/img.rs:509`), so `.w()/.h()/.bg()/.rounded_*()` work, and
`StyledImage` (`PRE/src/elements/img.rs:144`) adds `.object_fit(..)` / `.grayscale(..)`.

Sizing: if you leave width/height `Auto`, the element uses the image's intrinsic pixel size
(`PRE/src/elements/img.rs:346-376`), and it sets an aspect ratio if none is set. Explicit is better:

```rust
use gpui_kit::{ObjectFit, StyledImage as _, img, px}; // prelude::* also brings StyledImage

div()
    .w(px(960.))
    .h(px(540.))
    .overflow_hidden()
    .child(
        img(image.clone())
            .w(px(960.))
            .h(px(540.))
            .object_fit(ObjectFit::Contain),
    )
```

To fill a flexible parent instead, use `.size_full()` on the `img` (it has `Styled`).

### 4.4 Repainting with a new frame

Each `RenderImage::new` allocates a fresh `ImageId` (`PRE/src/assets.rs:62-68`, global `AtomicUsize`).
The `img` element calls `ImageSource::use_data` on every layout (`PRE/src/elements/img.rs:304`), and for
`ImageSource::Render` that simply clones the `Arc` (`PRE/src/elements/img.rs:539`), so replacing the
`Arc` in your entity and calling `cx.notify()` displays the new frame. `RenderImage` has no
`set_data`/in-place update in 0.3.15.

Because every frame is a new atlas key, release the previous one when you swap:

```rust
// signature: PRE/src/app.rs:3374
// pub fn drop_image(&mut self, image: Arc<RenderImage>, current_window: Option<&mut Window>)
if let Some(old) = self.preview.replace(new_image) {
    cx.drop_image(old, None); // None = drop from every window; `Some(window)` also works
}
```

(Optional but recommended at 30–60 fps; otherwise atlas pages accumulate.)

### 4.5 `Image` / `ImageFormat` — why `ImageFormat::Rgba8` does not exist

```rust
// PRE/src/platform.rs:3453
pub struct Image { pub format: ImageFormat, pub bytes: Vec<u8>, pub id: u64 }
// PRE/src/platform.rs:3546
pub fn from_bytes(format: ImageFormat, bytes: Vec<u8>) -> Self
// PRE/src/platform.rs:3376
pub enum ImageFormat { Png, Jpeg, Webp, Gif, Svg, Bmp, Tiff, Ico, Pnm }
```

`Image` holds **encoded** image bytes (PNG/JPEG/…), which are decoded later through the `image` crate
(`to_image_data`, `PRE/src/platform.rs:3594-3620`). There is no raw-RGBA variant, no
`Image::from_rgba`, and no `ImageData` type in this version. Use `RenderImage` for raw pixels.

Alternative lazy constructor (`ImageSource::Custom`, `PRE/src/elements/img.rs:115-122`) exists but is
called on every layout; do not allocate a 960×540 texture inside it unless you cache yourself.

### 4.6 Low-level alternative: `canvas` + `Window::paint_image`

```rust
// PRE/src/window.rs:5575
pub fn paint_image(
    &mut self,
    bounds: Bounds<Pixels>,        // clip / hit area
    image_bounds: Bounds<Pixels>,  // where the image is drawn (object-fit math)
    corner_radii: Corners<Pixels>,
    data: Arc<RenderImage>,
    frame_index: usize,
    grayscale: bool,
) -> Result<()>
```

`canvas(prepaint, paint)` (`PRE/src/elements/canvas.rs:11`) gives you `&mut Window` in the paint
closure. This is exactly what `img` does internally (`PRE/src/elements/img.rs:492-500`). It buys you
nothing over `img` unless you need custom clipping/compositing — and it uses the same `RenderImage`.

---

## 5. Multi-line text editor (question 2)

### 5.1 Real names

| You asked for | Actual name | Where |
|---|---|---|
| `TextArea` | **`Textarea`** (styled element) | `COMP/src/input/textarea.rs:14` |
| `TextAreaState` | **`TextareaState`** | alias `BASE/src/input/textarea/mod.rs:10` |
| `InputState` | `InputState` (single-line) | alias `BASE/src/input/input/mod.rs:10` |
| `InputEvent` | `InputEvent` | `BASE/src/input/base/state.rs:144` |
| `Editor` | `Editor` + `EditorState` (code editor) | `COMP/src/input/editor.rs:18`, `BASE/src/input/editor/mod.rs:105` |

```rust
// BASE/src/input/textarea/mod.rs:10
pub type TextareaState = InputBaseState<TextareaMode>;
// BASE/src/input/input/mod.rs:10
pub type InputState = InputBaseState<InputMode>;
// BASE/src/input/editor/mod.rs:105
pub type EditorState = InputBaseState<EditorMode>;
```

```rust
// BASE/src/input/base/state.rs:144
#[derive(Clone)]
pub enum InputEvent {
    Change,
    PressEnter { secondary: bool, shift: bool },
    Focus,
    Blur,
}
```

### 5.2 Constructors and value API

```rust
// BASE/src/input/base/state.rs:14143-14149  (multi-line only)
impl InputBaseState<TextareaMode> {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self
}
// BASE/src/input/base/state.rs:1713
pub fn default_value(mut self, value: impl Into<SharedString>) -> Self
// BASE/src/input/base/state.rs:1154
pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self
// BASE/src/input/base/state.rs:1353
pub fn set_value(&mut self, value: impl Into<InputContent>, window: &mut Window, cx: &mut Context<Self>)
// BASE/src/input/base/state.rs:1729
pub fn value(&self) -> SharedString          // owned copy
// BASE/src/input/base/state.rs:1759
pub fn text(&self) -> &ropey::Rope           // borrowed, zero-copy
```

> `set_value` documentedly does **not** emit `InputEvent::Change` (`BASE/src/input/base/state.rs:1344-1347`).
> Use it for programmatic loads without feedback loops.

```rust
// COMP/src/input/textarea.rs:70,92,172,179
pub fn new(state: &Entity<TextareaState>) -> Self
pub fn h(mut self, height: impl Into<DefiniteLength>) -> Self   // px(300.) works: From<Pixels>
impl Sizable for Textarea                                        // .small()/.large()
impl Styled for Textarea                                         // .w_full()/.h_full()/.bg()/...
impl RenderOnce for Textarea
```

### 5.3 Compile-ready multiline editor

```rust
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::*;

struct ScriptPane {
    editor: Entity<TextareaState>,
    _sub: Subscription,          // must be kept alive
}

impl ScriptPane {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("BAS script…")
                .default_value("def text hello { content = \"BAS\" }\n")
        });

        // Context::subscribe: COMP-style closure (this, emitting_entity, event, cx)
        let sub = cx.subscribe(&editor, |this: &mut Self, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let text: String = state.read(cx).value().to_string();
                let _ = (this, text);       // recompile / mark dirty here
                cx.notify();
            }
        });

        Self { editor, _sub: sub }
    }
}

impl Render for ScriptPane {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(Textarea::new(&self.editor).w_full().h_full())
    }
}
```

Notes:

* `Context::subscribe` signature (`PRE/src/app/context.rs:93-101`):
  `fn subscribe<T2, Evt>(&mut self, entity: &Entity<T2>, impl FnMut(&mut T, Entity<T2>, &Evt, &mut Context<T>)) -> Subscription`
  — the `Subscription` **must be stored**, dropping it unsubscribes.
* `Textarea` (element) has **no** `value()`; read from the `TextareaState` entity.
* For a code editor with line numbers / highlighting use `EditorState::new(window, cx)` +
  `Editor::new(&state).h(px(..))` (`COMP/src/input/editor.rs:41`); `.language("bas")` sets a
  tree-sitter language name and requires the matching `tree-sitter-*` feature to actually highlight.
* Single-line fields: `InputState::new(window, cx).default_value(..)` + `Input::new(&state)`.

---

## 6. Slider (question 3)

Re-exported by the component crate (`COMP/src/slider.rs:4-7`):

```rust
pub use gpui_base::slider::{SliderEvent, SliderScale, SliderState, SliderValue}; // SliderScale deprecated
```

### 6.1 `SliderState` (`BASE/src/slider.rs`)

```rust
163: pub struct SliderState { /* private fields */ }
191: pub fn new() -> Self                                   // min 0.0, max 100.0, step 1.0
206: pub fn min(mut self, min: f32) -> Self
223: pub fn max(mut self, max: f32) -> Self
236: pub fn step(mut self, step: f32) -> Self
262: pub fn mapping(mut self, mapping: impl Into<ValueMapping>) -> Self
287: pub fn default_value(mut self, value: impl Into<SliderValue>) -> Self
294: pub fn set_value(&mut self, value: impl Into<SliderValue>, _: &mut Window, cx: &mut Context<Self>)
306: pub fn value(&self) -> SliderValue
```

```rust
// BASE/src/slider.rs:20
pub enum SliderEvent {
    Change(SliderValue),   // continuously while dragging
    Release(SliderValue),  // once, on release / per keyboard step
}
// BASE/src/slider.rs:35
pub enum SliderValue { Single(f32), Range(f32, f32) }
// BASE/src/slider.rs:73-108
impl SliderValue { fn clamp(..); fn is_single(..); fn is_range(..); fn start(&self)->f32; fn end(&self)->f32 }
// BASE/src/slider.rs:1128
impl EventEmitter<SliderEvent> for SliderState {}
```

### 6.2 `Slider` element (`COMP/src/slider.rs`)

```rust
98:  pub struct Slider { .. }
111: pub fn new(state: &Entity<SliderState>) -> Self
      pub fn horizontal(self) -> Self
      pub fn vertical(self) -> Self
      pub fn disabled(mut self, disabled: bool) -> Self
      pub fn reverse(mut self) -> Self
      pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self
175: impl Styled for Slider         // .w(...)/.flex_1()/...
181: impl RenderOnce for Slider
```

**There is no `.on_change(..)`** (verified by grep over both slider files). The only way is to subscribe
to the state entity:

```rust
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState, SliderValue};
use gpui_kit::*;

let timeline = cx.new(|_| {
    SliderState::new().min(0.0).max(13_000.0).step(1.0).default_value(0.0)
});

let sub = cx.subscribe(&timeline, |this: &mut Self, _state, event: &SliderEvent, cx| {
    let value: SliderValue = match event {
        SliderEvent::Change(v) | SliderEvent::Release(v) => *v,
    };
    this.time_ms = value.end() as f64;   // Single: end() == the single value
    this.refresh_preview();
    cx.notify();
});

// render:
div().w(px(480.)).child(Slider::new(&self.timeline))
```

Programmatic seek (e.g. during playback) needs a `Window` because `set_value` takes one:

```rust
self.timeline.update(cx, |state, cx| {
    state.set_value(self.time_ms as f32, window, cx);
});
```

`Slider` renders `w_full()` by default (`COMP/src/slider.rs:324`), so give it a sized parent or
apply `.w(...)`/`.flex_1()`. The thumb is positioned 5px outside its track (`COMP/src/slider.rs:250`) and the focus ring is
painted outside the element, so an ancestor with `overflow_hidden()` clips it
(`COMP/src/theme/mod.rs:208-212`).

---

## 7. Buttons (question 4)

```rust
// COMP/src/button/button.rs
205: pub struct Button { .. }
259: pub fn new(id: impl Into<ElementId>) -> Self
392: pub fn label(mut self, label: impl Into<SharedString>) -> Self
418: pub fn icon(mut self, icon: impl Into<ButtonIcon>) -> Self     // IconName/Icon/Spinner/ProgressCircle
424: pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self
464: pub fn loading(mut self, loading: bool) -> Self
476: pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self
      pub fn compact(mut self) -> Self
      pub fn outline(mut self) -> Self
629: impl Styled for Button
// COMP/src/button/button.rs:51  trait ButtonVariants
55:  fn primary(self) -> Self
      secondary() / danger() / warning() / success() / info() / ghost() / link() / text() / custom(..)
```

`primary()` etc. are **trait methods** — import `ButtonVariants as _` or you get
“no method named `primary`”.

```rust
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::Disableable as _;   // .disabled(bool)
use gpui_kit::*;

Button::new("play")
    .label(if self.playing { "Pause" } else { "Play" })
    .primary()
    .icon(IconName::Play)                     // gpui_kit::component::IconName (generated Lucide set)
    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
        this.toggle_play(window, cx);
    }))
```

`IconName::Play` / `IconName::Pause` do exist (checked in the generated
`target/debug/build/gpui-kit-assets/*/out/icon_name.rs`). Icon names are generated at build time from
the bundled Lucide catalog; if a name is missing, `Icon::new(...).path("icons/<file>.svg")` is the
escape hatch.

---

## 8. Timer / repaint loop and frame scheduling (question 5)

### 8.1 Exact `spawn` signatures

```rust
// PRE/src/app/context.rs:216
pub fn notify(&mut self)

// PRE/src/app/context.rs:225
#[track_caller]
pub fn spawn<AsyncFn, R>(&self, f: AsyncFn) -> Task<R>
where
    T: 'static,
    AsyncFn: AsyncFnOnce(WeakEntity<T>, &mut AsyncApp) -> R + 'static,
    R: 'static

// PRE/src/app/context.rs:649
pub fn spawn_in<AsyncFn, R>(&self, window: &Window, f: AsyncFn) -> Task<R>
where
    R: 'static,
    AsyncFn: AsyncFnOnce(WeakEntity<T>, &mut AsyncWindowContext) -> R + 'static

// PRE/src/app/async_context.rs:218
pub fn spawn<AsyncFn, R>(&self, f: AsyncFn) -> Task<R>
where AsyncFn: AsyncFnOnce(&mut AsyncApp) -> R + 'static, R: 'static

// PRE/src/app/entity_map.rs:883
pub fn update<C, R>(&self, cx: &mut C, update: impl FnOnce(&mut T, &mut Context<T>) -> R) -> Result<R>
where C: AppContext
// PRE/src/app/entity_map.rs:899
pub fn update_in<C, R>(&self, cx: &mut C, update: impl FnOnce(&mut T, &mut Window, &mut Context<T>) -> R) -> Result<R>
```

Key points:

* The closure parameter is **`AsyncFnOnce`**, i.e. you must write an **async closure**:
  `cx.spawn(async move |this, cx| { … })`. A plain `move |this, cx| async move { … }` does **not**
  satisfy the bound.
* `Context::spawn` gives `WeakEntity<T>` + `&mut AsyncApp`; `Context::spawn_in` gives
  `WeakEntity<T>` + `&mut AsyncWindowContext` (which can produce a `&mut Window` via `update_in`).
* `Task<R>` **must be stored or detached**. Doc comment on `spawn`: *“The returned task must be held
  or detached.”* Dropping a `Task` cancels the future (`scheduler` crate `Task` = `async_task::Task`).
  Store it as `Option<Task<()>>` / `Task<()>` in the entity, or call `.detach()` for fire-and-forget.
* `WeakEntity::update` returns `anyhow::Result<R>` — break the loop on `Err` (entity released).
* `timing`: `cx.background_executor().timer(Duration)` returns `Task<()>` and is the documented sleep
  (`PRE/src/executor.rs:200`); used this way throughout the crates, e.g.
  `PRE/examples/move_entity_between_windows.rs:38-47`.

### 8.2 The loop (window-free variant)

```rust
use std::time::Duration;
use gpui_kit::*;

const FRAME: Duration = Duration::from_millis(33); // ~30 fps; 16 ms for ~60 fps

struct Workbench {
    ticker: Option<Task<()>>,   // keep alive!
    // ...
}

impl Workbench {
    fn start_ticker(&mut self, cx: &mut Context<Self>) {
        self.ticker = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(FRAME).await;
                let updated = this.update(cx, |this, cx| {
                    this.advance_frame(FRAME);
                    this.refresh_preview();   // rebuild Arc<RenderImage>
                    cx.notify();              // schedule a repaint
                });
                if updated.is_err() {
                    break; // entity released
                }
            }
        }));
    }
}
```

### 8.3 The loop when you need `&mut Window` (e.g. `SliderState::set_value`)

```rust
let task = cx.spawn_in(window, async move |this, cx| {
    loop {
        cx.background_executor().timer(FRAME).await;
        let step = this.update_in(cx, |this, window, cx| {
            this.time_ms += 33.0;
            this.timeline.update(cx, |s, cx| s.set_value(this.time_ms as f32, window, cx));
            this.refresh_preview();
            cx.notify();
        });
        if step.is_err() { break; }
    }
});
```

Caveat from the source: `WeakEntity::update_in` resolves “the entity's *current* window”
(`PRE/src/app/entity_map.rs:899-906` → `AppContext::with_window`), so the entity must have rendered
in a window at least once. Starting the task in `new()` is fine in practice (first tick is ≥16 ms
after the first frame), but if you want to be strict, start it from the first `render`/`on_next_frame`.

### 8.4 Alternatives

```rust
// PRE/src/window.rs:3083 — one-shot, after the current frame
pub fn on_next_frame(&self, callback: impl FnOnce(&mut Window, &mut App) + 'static)

// PRE/src/app/context.rs:283 — same, bound to an entity
pub fn on_next_frame(&self, window: &mut Window, f: impl FnOnce(&mut T, &mut Window, &mut Context<T>) + 'static)

// PRE/src/window.rs:3103 — request one more frame and notify the current view
pub fn request_animation_frame(&self)
```

Self-re-arming pattern (only re-arm **inside** the callback, never in `render`, or you queue
duplicates):

```rust
fn next_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
    self.advance_frame(Duration::from_millis(16));
    cx.notify();
    cx.on_next_frame(window, |this, window, cx| this.next_frame(window, cx));
}
```

`request_animation_frame` is what the `img` element uses only for multi-frame GIFs
(`PRE/src/elements/img.rs:383`); it is frame-driven (vsync, ~60 fps), not throttleable to 30 fps.
For a 30/60 FPS engine preview the timer loop is the right tool.

Note: `WindowOptions::inactive_frame_interval` defaults to 33_333 µs (~30 fps) and
`low_power_frame_interval` too (`PRE/src/platform.rs:2903-2905`) — when the window loses focus, GPUI
may throttle you to 30 fps regardless of your timer.

---

## 9. Layout APIs and theme colours (question 8)

### 9.1 Methods and where they come from

| Method | Defined in | Trait |
|---|---|---|
| `.v_flex()` | `BASE/src/styled.rs:113` (`self.flex().flex_col()`) | `gpui_base::StyledExt` |
| `.h_flex()` | `BASE/src/styled.rs:105` (`self.flex().flex_row().items_center()`) | `gpui_base::StyledExt` |
| `.flex_1()` | `PRE/src/styled.rs:181` | `gpui::Styled` |
| `.min_w_0()` | generated by `gpui_macros::style_helpers!()` (`gpui-pre-macros-0.3.15/src/styles.rs:870-876`) | `gpui::Styled` |
| `.overflow_hidden()` | generated by `overflow_style_methods!()` (`styles.rs:129-139`) | `gpui::Styled` |
| `.border_1()` / `.border_color(..)` | `border_style_methods!()` (`styles.rs:335-379`) | `gpui::Styled` |
| `.rounded_lg()` | `style_helpers!()` corner prefix `rounded` + suffix `lg` = 8px (`styles.rs:1161-1175,1251-1253`) | `gpui::Styled` |
| `.bg(fill)` | `PRE/src/styled.rs:490` (`F: Into<Fill>`, `Hsla: Into<Fill>`) | `gpui::Styled` |
| `.text_color(hsla)` | `PRE/src/styled.rs:514` | `gpui::Styled` |
| `.gap_2()` / `.p_4()` | `style_helpers!()` (`styles.rs:906-911`, `styles.rs:754-762` + suffix 4) | `gpui::Styled` |
| `.size_full()` / `.w_full()` / `.h_full()` | `style_helpers!()` suffixes `full` = `relative(1.)` (`styles.rs:1088-1092`) | `gpui::Styled` |
| `.child(..)` | `PRE/src/element.rs` `ParentElement` | `gpui::ParentElement` |

`StyledExt`, `h_flex`, `v_flex`, `box_shadow` are re-exported from `gpui_component`
(`COMP/src/styled.rs:7` → `pub use gpui_base::{… StyledExt, box_shadow, h_flex, v_flex}`), and also
exist as free functions `gpui_kit::component::{h_flex, v_flex}()`.

`h_flex()` centres on the cross axis; `v_flex()` does **not** (children stretch). Give full-height
columns `h_full()` explicitly (`BASE/src/styled.rs:84-118` documents this asymmetry).

### 9.2 Theme colours

`cx.theme()` needs `use gpui_component::ActiveTheme as _;` (or `use gpui_kit::component::*;`).
`Theme` derefs to `ThemeColor`, so fields are direct:

```rust
// COMP/src/theme/theme_color.rs (selection of verified fields)
69:  pub background: Hsla
71:  pub border: Hsla
167: pub foreground: Hsla
199: pub muted: Hsla
201: pub muted_foreground: Hsla
203: pub popover: Hsla
207: pub primary: Hsla
211: pub primary_foreground: Hsla
225: pub secondary: Hsla
151: pub danger: Hsla
169: pub info: Hsla
215: pub progress_bar: Hsla
217: pub ring: Hsla
```

There is **no** `Theme::card`. `Theme` also has `radius`, `radius_lg`, `font_family`, `font_size`,
`mono_font_family`, `mono_font_size`, `shadow`, `transparent` (`COMP/src/theme/mod.rs:162-232`).

```rust
fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    let theme = cx.theme().clone(); // Theme: Clone; avoids borrowing cx across calls

    div()
        .v_flex()
        .size_full()
        .gap_2()
        .p_4()
        .bg(theme.background)
        .text_color(theme.foreground)
        .child(
            div()
                .h_flex()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .border_1()
                .border_color(theme.border)
                .rounded_lg()
                .child("…"),
        )
}
```

---

## 10. Examples inside the crates (question 9)

`gpui-component-0.12.0` ships **no** `examples/` directory (published crate contains only `src/`,
`tests/`, `locales/`). Use these:

### 10.1 Image element — `PRE/examples/gif_viewer.rs:20-28`

```rust
impl Render for GifViewer {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(
            img(self.gif_path.clone())
                .size_full()
                .object_fit(gpui::ObjectFit::Contain)
                .id("gif"),
        )
    }
}
```

### 10.2 Custom image source with caching — `PRE/examples/image_gallery.rs:194-227`

Implements `gpui::ImageCache` and returns `Option<Result<Arc<gpui::RenderImage>, gpui::ImageCacheError>>`
from `load(..)`. Only needed if you want an LRU of many images; not needed for one preview.

### 10.3 `canvas` custom painting — `PRE/examples/painting.rs:414-430`

```rust
canvas(
    move |_, _, _| {},
    move |_, _, window, _| {
        for (bounds, color) in background_quads.iter() {
            window.paint_quad(quad(*bounds, px(0.), *color, px(0.), gpui::transparent_black(), Default::default()));
        }
        for (path, color) in default_lines { window.paint_path(path, color); }
        // ...
    },
)
```

`gpui-component`'s own canvas uses: `COMP/src/progress/progress_circle.rs:83` and
`COMP/src/separator.rs:92` (dashed separator drawn with `PathBuilder`).

### 10.4 Image inside a component — `COMP/src/attachment.rs:855-870`

```rust
.when_some(source, |this, source| {
    // gpui clips rectangularly, so the slot's `overflow_hidden` cannot
    // round the image: it carries the slot's radius itself ...
    let mut image = img(source)
        .id(image_id)
        .absolute()
        .inset_0()
        .size_full()
        .rounded(radius)
        .object_fit(ObjectFit::Cover);
    image.style().corner_radii.refine(&corner_radii);
    this.child(image)
})
```

### 10.5 `Textarea` — `KIT/tests/integration/input/textarea.rs:41-56` (compile-checked by CI)

```rust
struct Composer { text: Entity<TextareaState>, height: Option<Pixels>, enters: Vec<(bool, bool, String)>, _subscription: Subscription }

impl Render for Composer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(
            Textarea::new(&self.text)
                .w_full()
                .when_some(self.height, |input, height| input.h(height)),
        )
    }
}
```

and the subscription (`KIT/tests/integration/input/textarea.rs:67-74`):

```rust
let text = cx.new(|cx| configure(TextareaState::new(window, cx)));
let subscription = cx.subscribe(&text, |this: &mut Composer, text, event, cx| {
    if let InputEvent::PressEnter { secondary, shift } = event {
        this.enters.push((*secondary, *shift, text.read(cx).value().to_string()));
    }
});
```

`KIT/tests/integration/components.rs:100-125` shows `Textarea::new(&draft).aria_label("Draft").h(px(100.))`
inside a popover.

### 10.6 `Slider` — `KIT/tests/integration/slider_steps.rs:9-45` (compile-checked by CI)

```rust
struct Volume { state: Entity<SliderState>, disabled: bool }

impl Render for Volume {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p_8().w(px(264.)).child(Slider::new(&self.state).disabled(self.disabled))
    }
}

let subscription = cx.update(|cx| {
    cx.subscribe(state, move |_, event: &SliderEvent, _| {
        recorded.borrow_mut().push(match event {
            SliderEvent::Change(value) => ("change", *value),
            SliderEvent::Release(value) => ("release", *value),
        });
    })
});
```

---

## 11. Headless / Xvfb screenshots and backend selection (question 10)

Everything below is **from the source**; guesses are marked.

### 11.1 What GPUI itself reads (Linux)

| Env var | Effect | Source |
|---|---|---|
| `ZED_HEADLESS` | If **set at all**, `current_platform(false)` starts the **headless** platform: windows lay out and handle input but **draw nothing**. Must be **unset** for screenshots. | `LINUX/src/linux.rs:39-45` |
| `WAYLAND_DISPLAY` | If non-empty **and** the `wayland` feature is on, Wayland backend wins (checked first). Both backends are compiled in this project: `gpui-kit` enables `gpui_platform/wayland` unconditionally and `x11` via its default feature (`KIT/Cargo.toml:253-256,354-362`). | `LINUX/src/linux/display_connection.rs:29-33`, `PRE/src/platform.rs:325` |
| `DISPLAY` | If `WAYLAND_DISPLAY` is unset/empty, X11 backend is chosen. Xvfb sets this. | `LINUX/src/linux/display_connection.rs:34-37`, `PRE/src/platform.rs:326` |
| `XDG_RUNTIME_DIR` | Read for Wayland socket resolution. | `PRE/src/platform.rs:327` |
| `XDG_CURRENT_DESKTOP` | Informational (desktop environment). | `PRE/src/platform.rs:328` |
| `GPUI_X11_SCALE_FACTOR` | X11 DPI override (expects a number; invalid values are logged and ignored). | `LINUX/src/linux/x11/client.rs:80,2629-2667` |
| `ZED_DEVICE_ID` | Forces a PCI device id when picking the WGPU adapter (`parse_pci_id`, e.g. `0x1234`). | `WGPU/src/wgpu_context.rs:328-340` |
| `ZED_FONTS_GAMMA`, `ZED_FONTS_GRAYSCALE_ENHANCED_CONTRAST`, `ZED_FONTS_SUBPIXEL_ENHANCED_CONTRAST` | Font rendering tweaks only. | `WGPU/src/wgpu_renderer.rs:2548-2561` |
| `GPUI_LINUX_DISPLAY_MODE_SCENARIO` | Test-only scenario switch (used to spawn itself in another mode). | `LINUX/src/linux/platform.rs:2044,2171` |

**Not present anywhere in the dependency sources** (grep over `gpui-pre*`, `gpui-base`, `gpui-component`):

* `WINIT_UNIX_BACKEND` — GPUI 0.3.15 does not use winit; Linux uses raw `xcb` + `wayland-client`.
* `LIBGL_ALWAYS_SOFTWARE`, `WGPU_BACKEND`, `VK_ICD_FILENAMES`, `VK_DRIVER_FILES` — not read by GPUI.
  These are Mesa/wgpu/driver-level variables; whether they help depends on the installed Mesa, which
  is **outside** the crate sources. Treat any advice about them as environment-level, not GPUI API.

### 11.2 Renderer selection

```rust
// WGPU/src/wgpu_context.rs:487-494
wgpu::Instance::new(wgpu::InstanceDescriptor {
    backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,   // hard-coded; no env override
    flags: wgpu::InstanceFlags::default(),
    backend_options: wgpu::BackendOptions::default(),
    memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
    display,
})
```

* Software adapters (lavapipe / llvmpipe) **are accepted at startup**: the X11 window path calls
  `WgpuRenderer::new(gpu_context, …)` (`LINUX/src/linux/x11/window.rs:784`), which uses
  `WgpuContext::new` (`reject_software = false`). Rejection only happens when recovering from a lost
  device (`WGPU/src/wgpu_renderer.rs:2205-2220` → `new_rejecting_software`).
* So under Xvfb: make sure a Vulkan ICD (e.g. lavapipe) or a GL driver (llvmpipe) is visible to the
  process. That is a Mesa installation concern; GPUI has no switch for it.

### 11.3 Startup behaviour when no display is present

`gpui_kit::application()` → `current_platform(false)` → `linux_platform(WindowingModes::all())`.
If neither `WAYLAND_DISPLAY` nor `DISPLAY` is set, the platform **starts headless** rather than
failing (`LINUX/src/linux/platform.rs:366-390`: `select_backend` returns `None` → headless assertion).
Headless mode is documented as “Windows lay out and handle input but draw nothing”
(`PRE/src/platform.rs:310-316`), so `open_window` succeeds but nothing is presented. Symptom to remember: “app runs, screenshot is
black / window never appears”.

### 11.4 How to run under Xvfb (what is known vs. inferred)

The GPUI-relevant facts are the env var table above. The shell recipe below is ordinary Xvfb
usage, **not** GPUI API (marked as inference):

```sh
# 1. Xvfb sets DISPLAY; WAYLAND_DISPLAY and ZED_HEADLESS must be absent.
unset WAYLAND_DISPLAY
unset ZED_HEADLESS
Xvfb :99 -screen 0 1440x900x24 &
export DISPLAY=:99

# 2. Run the app; it selects X11 (display_connection.rs:34) and wgpu Vulkan|GL.
./target/debug/bas-workbench
```

* There is **no** GPUI-side “screenshot” command for a real window. `Window::render_to_image()`
  (`PRE/src/window.rs:3269`) delegates to the platform window, whose default implementation
  `bail!("render_to_image not implemented for this platform")` (`PRE/src/platform.rs:1548-1550`).
  On a real X11 window it is **not** implemented — capture with X tools instead (`import -window`,
  `xwd`, `scrot`, or `ffmpeg -f x11grab`). **Inference, not source**: any of those tools work as long
  as they can see `$DISPLAY`; none are required or referenced by GPUI.
* `WINIT_UNIX_BACKEND`, `LIBGL_ALWAYS_SOFTWARE` etc. are **not needed by GPUI**; setting them is at
  most a driver workaround. `LIBGL_ALWAYS_SOFTWARE=1` only affects Mesa's GL, and GPUI prefers Vulkan,
  so it may have no effect if a Vulkan ICD is present.

### 11.5 The supported headless path for programmatic screenshots (tests)

If you need deterministic screenshots without Xvfb, GPUI has a real offscreen renderer behind the
`test-support` feature (`PRE/src/app/headless_app_context.rs`), used by `KIT/tests/rendering.rs`:

```rust
// KIT/tests/rendering.rs:55-62
let mut cx = HeadlessAppContext::with_platform(
    gpui_kit::platform::current_platform(true).text_system(),
    assets,
    gpui_kit::platform::current_headless_renderer,   // WgpuHeadlessRenderer on Linux
);
cx.update(gpui_kit::init);

// ... open_window(...) ...
cx.update_window(handle, |_, window, cx| { window.render_frame(cx); }).unwrap();
let rgba: image::RgbaImage = cx.capture_screenshot(handle).unwrap();
std::fs::write("shot.png", /* encode */).unwrap();
```

* `HeadlessAppContext` and `capture_screenshot` require gpui's `test-support` feature, which
  `gpui-kit/test-support` enables (`KIT/Cargo.toml` feature list; `PRE/src/app.rs:32-33`).
* `current_headless_renderer()` returns `Some(WgpuHeadlessRenderer)` on Linux
  (`gpui-pre-platform-0.3.15/src/gpui_platform.rs:102-115`) — uses wgpu, no X server.
* `capture_screenshot` returns `image::RgbaImage` (RGBA order), so it can be compared to the engine's
  RGBA output directly.
* This is a test/bench API (`#[cfg(any(test, feature = "test-support"))]`), not a runtime feature of a
  normal `application().run(...)` binary.

---

## 12. Explicit “does not exist” list (don’t waste a compile cycle)

| Symbol / API | Status in these versions | Closest alternative |
|---|---|---|
| `RenderImage { image, frame, .. }` | no such fields | `RenderImage::new(vec![image::Frame::new(rgba_image)])` |
| `gpui::ImageFrame`, `gpui::FrameId` | absent | `image::Frame`, `frame_index: usize` |
| `ImageFormat::Rgba8`, `Image::from_rgba` | absent | `RenderImage` + BGRA bytes |
| `TextArea`, `TextAreaState` | absent (case) | `Textarea`, `TextareaState` |
| `Slider::on_change(..)` | absent | `cx.subscribe(&slider_state, … SliderEvent …)` |
| `WindowOptions::title(..)` / `::size(..)` | absent (no `impl WindowOptions`) | struct literal + `TitlebarOptions` + `WindowBounds` |
| `gpui::Application::new()` | absent | `gpui_kit::application()` / `Application::with_platform(..)` |
| `Window::render_to_image()` on real X11 | trait default bails | external X11 capture, or `HeadlessAppContext::capture_screenshot` |
| `img(RenderImage)` by value | absent | `img(Arc<RenderImage>)` |

---

## 13. Full compile-ready skeleton (all of the above together)

```rust
// gui/src/main.rs (skeleton; keep your existing modules)
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState, SliderValue};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, Theme, ThemeMode};
use gpui_kit::*;
use image::{Frame, RgbaImage};

const FRAME: Duration = Duration::from_millis(33); // 30 fps; 16 ms ≈ 60 fps

fn render_image_from_rgba(rgba: &[u8], width: u32, height: u32) -> Arc<RenderImage> {
    assert_eq!(rgba.len(), width as usize * height as usize * 4);
    let mut bgra = rgba.to_vec();
    for p in bgra.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    let buffer: RgbaImage = RgbaImage::from_raw(width, height, bgra).expect("bad rgba buffer");
    Arc::new(RenderImage::new(vec![Frame::new(buffer)]))
}

struct Workbench {
    editor: Entity<TextareaState>,
    timeline: Entity<SliderState>,
    preview: Option<Arc<RenderImage>>,
    time_ms: f32,
    playing: bool,
    subs: Vec<Subscription>,
    ticker: Option<Task<()>>,
}

impl Workbench {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| TextareaState::new(window, cx).default_value("def text hello { }\n"));
        let timeline = cx.new(|_| {
            SliderState::new().min(0.0).max(13_000.0).step(1.0).default_value(0.0)
        });

        let mut this = Self {
            editor,
            timeline,
            preview: None,
            time_ms: 0.0,
            playing: false,
            subs: Vec::new(),
            ticker: None,
        };

        let editor_sub = cx.subscribe(&this.editor, |this: &mut Self, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let _text = state.read(cx).value(); // recompile with this
                cx.notify();
            }
        });
        let slider_sub = cx.subscribe(&this.timeline, |this: &mut Self, _s, event: &SliderEvent, cx| {
            let SliderValue::Single(v) = (match event {
                SliderEvent::Change(v) | SliderEvent::Release(v) => *v,
            }) else { return };
            this.time_ms = v;
            cx.notify();
        });
        this.subs.push(editor_sub);
        this.subs.push(slider_sub);
        this
    }

    fn start_ticker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ticker = Some(cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(FRAME).await;
            let step = this.update_in(cx, |this, window, cx| {
                if this.playing {
                    this.time_ms = (this.time_ms + 33.0).min(13_000.0);
                    this.timeline.update(cx, |s, cx| s.set_value(this.time_ms, window, cx));
                }
                cx.notify();
            });
            if step.is_err() {
                break;
            }
        }));
    }
}

impl Render for Workbench {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();

        div()
            .v_flex()
            .size_full()
            .gap_2()
            .p_4()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                div()
                    .h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .overflow_hidden()
                            .child(Textarea::new(&self.editor).w_full().h_full()),
                    )
                    .child(
                        div()
                            .w(px(960.))
                            .h(px(540.))
                            .overflow_hidden()
                            .border_1()
                            .border_color(theme.border)
                            .rounded_lg()
                            .child(match &self.preview {
                                Some(image) => img(image.clone())
                                    .w_full()
                                    .h_full()
                                    .object_fit(ObjectFit::Contain)
                                    .into_any_element(),
                                None => div()
                                    .size_full()
                                    .h_flex()
                                    .justify_center()
                                    .text_color(theme.muted_foreground)
                                    .child("waiting for engine…")
                                    .into_any_element(),
                            }),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .gap_3()
                    .child(
                        Button::new("play")
                            .label(if self.playing { "Pause" } else { "Play" })
                            .primary()
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.playing = !this.playing;
                                if this.ticker.is_none() {
                                    this.start_ticker(window, cx);
                                }
                                cx.notify();
                            })),
                    )
                    .child(Slider::new(&self.timeline).flex_1()),
            )
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);

            let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    titlebar: Some(TitlebarOptions {
                        title: Some("BAS 在线工作台".into()),
                        ..Default::default()
                    }),
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(1120.), px(720.))),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Workbench::new(window, cx)),
            )
            .expect("failed to open window");
        });
}
```

---

## 14. Notes specific to this repository (`gui/`)

1. **`gui/Cargo.toml` is missing `image`.** `src/engine.rs` uses `image::RgbaImage` / `image::Frame`;
   `gpui-kit` does not re-export the `image` crate (`PRE/src/gpui.rs` has no `pub extern crate image`).
   Add `image = "0.25"` (0.25.9 is already locked).
2. **`src/engine.rs` currently feeds RGBA bytes into a BGRA texture.** `CairoRenderer::rgba()`
   (`../rust/cairo.rs:612-647`) explicitly writes R,G,B,A (and un-premultiplies). `RenderImage` expects
   BGRA, and WGPU's image atlas is `Bgra8Unorm`. Without `pixel.swap(0, 2)` the preview will show
   red/blue swapped. (A quick visual check: a pure-red test frame must not look blue.)
3. Every `refresh_preview()` creates a new `RenderImage` id; call `cx.drop_image(old, None)` on the
   replaced `Arc` to release the previous atlas tile (see §4.4).
4. `Textarea::new(&state).h_full()` needs the parent to have a definite height (the `flex_1()` column
   in the skeleton does); otherwise it collapses.
5. `use gpui_kit::component::*;` together with `use gpui_kit::*;` makes `Size` ambiguous
   (`gpui::Size<T>` vs `gpui_component::Size`). Prefer the explicit imports in §1.
6. The existing `Theme::change(ThemeMode::Dark, None, cx)` and
   `gpui_kit::open_window(WindowOptions { titlebar: Some(TitlebarOptions { .. }), .. }, …)` in
   `src/main.rs` match the real APIs — no change needed there.
