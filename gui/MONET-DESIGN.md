> 说明：本文是视觉设计基线，最终实现以 `gui/src/palette.rs` 为准。
> 实现为了舞台内容可读性，将 `stage_bg` 调整为 `#1B2C34`、`panel_raised` 为 `#283B43`、
> `card` 为 `#31474F`；其余主色与本文一致，仍然没有纯黑 `#000000`。

# BAS 在线工作台 · 莫奈暗色视觉规范

> 适用：Rust + GPUI Kit 0.12（GPUI 0.3.15）原生桌面应用，基准画布 1440×900。
> 本文只定义视觉与 token，不改业务逻辑。实现时以第 9 节常量与第 3 节 `Theme` 映射为准。

**一句话：深雾蓝的水面、暖米白的画布、睡莲青的交互、灰玫瑰的播放头；没有纯黑，没有重阴影，圆角只到 6px。**

| 项目 | 结论 |
|---|---|
| 主背景 | `#16242C`，深雾蓝，L\* 13.3 |
| 舞台 | `#0F1C23`，更深的雾蓝，L\* 9.4，非纯黑 |
| 面板 / 卡片 | `#1E2D36` / `#283B43` |
| 主色 | `#86BDB7` 睡莲青；文字 `#0E1A1D` |
| 正文 | `#EEE8DB` 暖米白 |
| 播放头 | 线 `#D08E92`，旗 `#E3A7A5` |
| 选中 | 描边 `#9FD3CD`，填充 `#86BDB7` 16% |
| 圆角 | 控件 4px，面板 / 窗口 6px |
| 禁用项 | `#000000` 纯黑、emoji 图标、大圆角胶囊、重阴影、玻璃拟态、霓虹 |

---

## 1. 设计原则

### 1.1 层级来自“水面的深浅”，不来自阴影

莫奈画水面，不靠一条硬边分出远近，而靠同一色相在不同深度上的明度与温度差。界面沿用同一方法：所有中性面都取自同一支雾蓝，层级越高，L\* 越高、饱和度略微下降，色相始终锁在雾蓝区间，**不用投影**。

| 层级 | token | hex | L\* | 关系 |
|---|---|---:|---:|---|
| T0 舞台 | `stage_bg` | `#0F1C23` | 9.4 | 最深，内容沉在水下 |
| T1 主背景 | `app_bg` | `#16242C` | 13.3 | 工作区 |
| T2 侧栏 | `sidebar` | `#1A2932` | 15.7 | 左栏 / 顶栏 |
| T3 面板 | `panel` | `#1E2D36` | 17.5 | 右栏 / 时间轴外框 |
| T4 抬升面 | `panel_raised` | `#24353F` | 21.1 | 菜单 / 浮层 / 按钮底 |
| T5 卡片 | `card` | `#283B43` | 23.6 | 选中分段 / 信息卡 |

相邻层级只差 2–4 个 L\*。眼睛先读到的是 1px 边界和内容，而不是一层层“浮起来”的卡片；这正是低对比、长时观看的剪辑器需要的层级。

例：时间轴不是“深灰底 + 亮色标题”，而是 `panel #1E2D36` 外框、`timeline_track #101C23` 轨道、`clip_body #22333B` 片段三层同色相叠深；用户读到的是“轨道在面板里、片段在轨道上”，而不是一排彩色装饰。

### 1.2 边界是结构，不是装饰

- 常规边界统一 1px `border #2E4148`，只在需要“可交互”时升级到 `border_strong #43575E`。
- 分隔线一律 1px，不用 2px 白线、不用发光描边、不用投影制造层级。
- 面板与面板之间依靠布局与底色差；只有输入框、focus、选中对象才允许出现高对比边界。
- 不使用 `box-shadow` 作为 elevation；`Theme.shadow = false`。舞台和弹层也不加阴影。

### 1.3 颜色只承担语义，不承担装饰

莫奈色不是“把每个标题染成不同颜色”。本系统给每种色相只分配一个稳定语义，让用户在长时间使用后形成肌肉记忆：

| 色相 | token | 唯一语义 | 出现位置 |
|---|---|---|---|
| 睡莲青 / 雾蓝 | `primary` | 交互、焦点、选中 | 主按钮、focus、选中描边、链接 |
| 灰玫瑰 | `accent_rose` | 播放头、时间位置 | 时间轴线、旗、scrub 反馈 |
| 鼠尾草绿 | `sage` | 成功、在线、音频 | 状态点、成功徽章、波形 |
| 淡紫 | `lavender` | 路径 / 运动轨迹 | PATH 类 Clip、路径 Inspector |
| 琥珀 | `amber` | 警告、关键帧、时间强调 | 警告条、关键帧菱形、时间码强调 |
| 珊瑚玫瑰 | `danger` | 错误、删除、危险确认 | 错误文字、危险按钮 |
| 暖米白 | `text` | 内容 | 标题、正文、图标 |

任何一个面板内最多同时出现 **主色 + 一个辅助色**；播放头是全局例外。装饰性渐变、彩色标题、彩虹描边一律禁止。颜色面积预算：中性面 85–92%，主色 4–8%，单一辅助色不超过 3%。

### 1.4 微圆角 + 直线 = 专业工具感

- 控件 4px，面板 / 卡片 / 窗口 6px；这是全部圆角档位。
- 禁止 8/12/16/999px 圆角；禁止胶囊按钮、胶囊 Tab、胶囊搜索框。
- 小元素（滑块轨道、播放头旗、3px 手柄）按自身高度收口，不强行套 4px；这不属于“大圆角”。
- 结构线保持直角，圆角只出现在“可点击的软边”上，形成精密仪器感。

### 1.5 为长时间剪辑而设计

- 正文对比度不低于 4.5:1；主文字 13.0:1，次级 8.1:1，辅助 6.1:1。不要用 40% 透明度叠出“灰字”。
- 不使用纯白 `#FFFFFF` 作为大面积文字或背景；暖米白 `#EEE8DB` 更耐看。
- 主色与强调色的明度集中在 60–70%，饱和度不超过 55%；不出现荧光（S>60%）。
- 动效只做 90–140ms 的底色 / 边框过渡；播放头、拖拽、缩放必须是直接跟手，不做弹性动画。
- 点击热区不小于 24×24（紧凑工具条），主操作优先 28×28 以上；图标 14×14，线宽 1.5px。

---

## 2. 完整调色板

> 所有 hex 均为 sRGB。带百分比的 token 表示在 GPUI 中使用 `alpha()`；其余为不透明色。
> `clip_text / clip_path / clip_button` 是三类 Clip 的**标识色**，不是文字颜色；Clip 文字统一用 `text`。

### 2.1 中性面与文字

| token | hex | L\* | 用途 |
|---|---|---:|---|
| `app_bg` | `#16242C` | 13.3 | 主窗口、工作区、舞台外围 |
| `stage_bg` | `#0F1C23` | 9.4 | 舞台画布底色；非纯黑深雾蓝 |
| `sidebar` | `#1A2932` | 15.7 | 左栏、顶栏 |
| `panel` | `#1E2D36` | 17.5 | 右栏 Inspector、时间轴外框 |
| `panel_raised` | `#24353F` | 21.1 | 浮层、菜单、默认按钮底 |
| `card` | `#283B43` | 23.6 | 卡片、选中分段、信息摘要 |
| `border` | `#2E4148` | — | 1px 常规边框 / 分隔线 |
| `border_strong` | `#43575E` | — | 输入 hover、强分隔、可交互边界 |
| `input_bg` | `#101C23` | — | 输入框、下拉、代码编辑区底色 |
| `hover_surface` | `#25363F` | — | 列表行 / 图标按钮 hover |
| `active_surface` | `#2C3F47` | — | 列表行 / 按钮 active |
| `text` | `#EEE8DB` | — | 主文字、标题、图标 |
| `text_muted` | `#B0BCB7` | — | 次级文字、标签、未选中项 |
| `text_faint` | `#95A4A4` | — | 辅助说明、占位符、刻度 |
| `text_disabled` | `#6F7F80` | — | 禁用文字与图标 |
| `list_head` | `#17262F` | — | 列表 / 表头底色 |
| `list_even` | `#1C2A32` | — | 极弱斑马行；与列表底只差 1 个 L\* |

### 2.2 主色

| token | hex | 用途 |
|---|---|---|
| `primary` | `#86BDB7` | 主按钮、focus、选中描边、链接、进度 |
| `primary_hover` | `#9CCFC9` | 主按钮 / 主色控件 hover |
| `primary_active` | `#6FA8A2` | 主按钮按下 |
| `primary_fg` | `#0E1A1D` | 主色底上的文字与图标；不是纯黑 |
| `primary_soft` | `#223B3B` | 主色浅底：选中导航、轻提示 |
| `selection_fill` | `#86BDB7` · 16% | 列表选中底、舞台选框填充；面板上混合后约 `#2F444B` |
| `selection_border` | `#9FD3CD` | 舞台选框、选中 Clip、强选中边界 |
| `focus_ring` | `#86BDB7` · 55% | 仅键盘 focus 的内描边；不使用外发光 |

### 2.3 强调色与语义色

| token | hex | 用途 |
|---|---|---|
| `accent_rose` | `#C9939A` | 灰玫瑰：播放头、位置标记、BUTTON 类 Clip |
| `sage` | `#93AC8C` | 鼠尾草绿：在线、成功、音频波形 |
| `lavender` | `#AA9FC4` | 淡紫：PATH 类 Clip、路径 / 运动 |
| `amber` | `#D8B27A` | 琥珀：警告、关键帧、时间码重点 |
| `danger` | `#C97B70` | 危险填充 / 危险边界；错误图标 |
| `danger_hover` | `#D79188` | 危险按钮 hover |
| `danger_active` | `#B56F68` | 危险按钮按下 |
| `danger_fg` | `#1A1113` | 危险填充上的文字；深墨，不是纯黑 |
| `danger_text` | `#D99A8E` | 深色底上的错误文字 / 图标，保证可读 |
| `success` | `#93AC8C` | 与 `sage` 同值，语义别名 |
| `warning` | `#D8B27A` | 与 `amber` 同值，语义别名 |
| `info` | `#86BDB7` | 与 `primary` 同值，语义别名 |
| `success_hover` | `#A6BDA0` | 成功态 hover |
| `success_active` | `#7F9879` | 成功态按下 |
| `warning_hover` | `#E6C48F` | 警告态 hover |
| `warning_active` | `#C09A62` | 警告态按下 |
| `danger_surface` | `#332023` | 危险 ghost hover 的暗玫瑰底 |
| `danger_surface_active` | `#3E2729` | 危险 ghost 按下 |

### 2.4 舞台、选中与时间轴

| token | hex | 用途 |
|---|---|---|
| `stage_border` | `#2E4148` | 舞台 16:9 画布 1px 边框 |
| `text_shadow` | `#0A1216` | 舞台内文字阴影底色，45% 透明度；禁止纯黑 |
| `stage_safe` | `#2E4148` · 50% | 安全框 / 对齐辅助线，仅拖拽或开启时显示 |
| `timeline_ruler` | `#0E1A20` | 时间标尺底色 |
| `timeline_track` | `#101C23` | 轨道区底色 |
| `timeline_grid` | `#223139` | 次刻度 / 秒线，低对比 |
| `timeline_grid_major` | `#2C3E45` | 5 秒主刻度 / 主网格 |
| `timeline_separator` | `#1B2A32` | 轨道之间的 1px 分隔 |
| `clip_body` | `#22333B` | Clip 默认主体底色 |
| `clip_border` | `#30444B` | Clip 1px 常规边框 |
| `clip_text` | `#7FA8C0` | TEXT 类标识色：3px 左轨 + 14% 主体混合 |
| `clip_path` | `#AA9FC4` | PATH 类标识色：3px 左轨 + 14% 主体混合 |
| `clip_button` | `#C9939A` | BUTTON 类标识色：3px 左轨 + 14% 主体混合 |
| `clip_selected` | `#2B4649` | 选中 Clip 主体底色 |
| `clip_text_bg` | `#2F434E` | TEXT 类 Clip 14% 混合后的主体实色 |
| `clip_path_bg` | `#35424E` | PATH 类 Clip 14% 混合后的主体实色 |
| `clip_button_bg` | `#394048` | BUTTON 类 Clip 14% 混合后的主体实色 |
| `playhead` | `#D08E92` | 播放头竖线，1.5px 灰玫瑰红 |
| `playhead_cap` | `#E3A7A5` | 播放头顶部 8×12 小旗 |
| `playhead_cap_hover` | `#F0B6B2` | 播放头 hover / scrub 时的小旗 |

### 2.5 滚动条与遮罩

| token | hex | 用途 |
|---|---|---|
| `scrollbar_thumb` | `#3A4E55` | 滚动条滑块 |
| `scrollbar_thumb_hover` | `#557077` | 滚动条 hover |
| `overlay` | `#0B161C` · 72% | 模态遮罩；不是纯黑，也不做毛玻璃 |

### 2.6 对比度校验

| 组合 | 对比度 | 结论 |
|---|---:|---|
| `text` / `app_bg` | 13.0:1 | 正文主级，AAA |
| `text_muted` / `app_bg` | 8.1:1 | 次级文字，AAA |
| `text_faint` / `app_bg` | 6.1:1 | 辅助文字，AA |
| `text_faint` / `card` | 4.5:1 | 卡片上辅助文字的最低边界，AA |
| `primary` / `app_bg` | 7.5:1 | 主色文字 / 图标，AA |
| `danger_text` / `card` | 5.0:1 | 错误文字，AA |
| `border` / `panel` | 1.3:1 | 非文字边界，低对比但可辨 |
| `playhead` / `timeline_track` | 6.6:1 | 位置线清晰 |
| `selection_border` / `stage_bg` | 10.5:1 | 选框清晰 |

---

## 3. GPUI 主题映射建议

### 3.1 `Theme.colors` 映射

下表字段均指 `Theme.colors.<字段>`；`Theme` 通过 `Deref` 也支持 `theme.background` 这种写法。

| 字段 | hex | 说明 |
|---|---|---|
| `background` | `#16242C` | 主背景 |
| `foreground` | `#EEE8DB` | 主文字 |
| `border` | `#2E4148` | 常规边框 |
| `primary` | `#86BDB7` | 主色 |
| `primary_hover` | `#9CCFC9` | 主色 hover |
| `primary_active` | `#6FA8A2` | 主色按下 |
| `primary_foreground` | `#0E1A1D` | 主色上文字 |
| `secondary` | `#24353F` | 次级按钮底 |
| `secondary_hover` | `#283B43` | 次级按钮 hover |
| `secondary_active` | `#2C3F47` | 次级按钮按下 |
| `secondary_foreground` | `#EEE8DB` | 次级按钮文字 |
| `muted` | `#24353F` | 弱化背景：骨架屏、Switch 槽 |
| `muted_foreground` | `#B0BCB7` | 弱化文字 |
| `accent` | `#25363F` | GPUI 语义为列表 / 菜单 hover 底，故不能填灰玫瑰 |
| `accent_foreground` | `#EEE8DB` | hover 底上的文字 |
| `danger` | `#C97B70` | 危险填充 / 边界 |
| `danger_hover` | `#D79188` | 危险 hover |
| `danger_active` | `#B56F68` | 危险按下 |
| `danger_foreground` | `#1A1113` | 危险填充上的深墨文字 |
| `success` | `#93AC8C` | 成功 |
| `success_hover` | `#A6BDA0` | 成功 hover |
| `success_active` | `#7F9879` | 成功按下 |
| `success_foreground` | `#0E1A1D` | 成功底文字 |
| `warning` | `#D8B27A` | 警告 |
| `warning_hover` | `#E6C48F` | 警告 hover |
| `warning_active` | `#C09A62` | 警告按下 |
| `warning_foreground` | `#1A1113` | 警告底文字，与 `danger_fg` 同色 |
| `info` | `#86BDB7` | 信息 |
| `info_foreground` | `#0E1A1D` | 信息底文字 |
| `popover` | `#24353F` | 浮层不透明底 |
| `popover_foreground` | `#EEE8DB` | 浮层文字 |
| `input` | `#2E4148` | 输入框**边框**色；输入框底另用 `input_bg` |
| `selection` | `#86BDB7` · 16% | 文本 / 列表选中底 |
| `list` | `#1E2D36` | 列表底 |
| `list_hover` | `#25363F` | 列表 hover |
| `list_active` | `#2C3F47` | 列表选中 |
| `list_active_border` | `#86BDB7` | 列表选中边界 |
| `list_even` | `#1C2A32` | 斑马行，仅极弱差异 |
| `list_head` | `#17262F` | 列表表头 |
| `scrollbar` | `#16242C` | 滚动条槽 |
| `scrollbar_thumb` | `#3A4E55` | 滚动条滑块 |
| `scrollbar_thumb_hover` | `#557077` | 滑块 hover |
| `sidebar` | `#1A2932` | 侧栏底 |
| `sidebar_foreground` | `#B0BCB7` | 侧栏文字 |
| `sidebar_border` | `#2E4148` | 侧栏边界 |
| `sidebar_accent` | `#24353F` | 侧栏选中底 |
| `sidebar_accent_foreground` | `#EEE8DB` | 侧栏选中文字 |
| `title_bar` | `#1A2932` | 标题栏 |
| `title_bar_border` | `#2E4148` | 标题栏下边框 |
| `status_bar` | `#101C23` | 状态栏 |
| `status_bar_border` | `#2E4148` | 状态栏上边框 |
| `tab` | `#1E2D36` | Tab 底 |
| `tab_active` | `#283B43` | 激活 Tab |
| `tab_active_foreground` | `#EEE8DB` | 激活 Tab 文字 |
| `tab_foreground` | `#B0BCB7` | 未激活 Tab |
| `tab_bar` | `#1E2D36` | Tab 容器 |
| `tab_bar_segmented` | `#101C23` | 分段控件槽 |
| `button` | `#24353F` | 默认按钮 |
| `button_hover` | `#283B43` | 默认按钮 hover |
| `button_active` | `#2C3F47` | 默认按钮按下 |
| `button_foreground` | `#EEE8DB` | 默认按钮文字 |
| `button_primary` | `#86BDB7` | 主按钮 |
| `button_primary_hover` | `#9CCFC9` | 主按钮 hover |
| `button_primary_active` | `#6FA8A2` | 主按钮按下 |
| `button_primary_foreground` | `#0E1A1D` | 主按钮文字 |
| `button_danger` | `#C97B70` | 危险按钮 |
| `button_danger_hover` | `#D79188` | 危险按钮 hover |
| `button_danger_active` | `#B56F68` | 危险按钮按下 |
| `button_danger_foreground` | `#1A1113` | 危险按钮文字 |
| `slider_bar` | `#2E4148` | 滑块未填充轨道 |
| `slider_thumb` | `#EEE8DB` | 滑块拇指 |
| `caret` | `#86BDB7` | 输入光标 |
| `ring` | `#86BDB7` · 55% | 键盘 focus 内描边 |
| `overlay` | `#0B161C` · 72% | 模态遮罩 |
| `window_border` | `#2E4148` | Linux 窗口边框 |
| `group_box` | `#24353F` | 分组框底 |
| `progress_bar` | `#86BDB7` | 进度条 |

> 注意：`accent` 在 GPUI 中不是“品牌强调色”，而是 MenuItem / ListItem 的 hover 底。灰玫瑰必须走自定义 token `accent_rose`，不要写进 `Theme.accent`，否则所有菜单 hover 都会变粉。
> `input` 同理是边框色，不是输入框底色；gpui-component 的 `input_background()` 会由它派生，若需要精确的 `#101C23`，在输入组件外层显式 `.bg(INPUT_BG)`，或覆盖该组件背景。

### 3.2 圆角、字体与开关

| `Theme` 字段 | 建议值 | 说明 |
|---|---|---|
| `radius` | `px(4.0)` | 按钮、输入框、Tab、Clip |
| `radius_lg` | `px(6.0)` | 面板、卡片、Dialog、Notification |
| `window_radius` | `px(6.0)` | 客户区窗口圆角 |
| `shadow` | `false` | 全局关闭阴影 |
| `focus_ring` | `false` | 不用外环；用 1px `primary` 边框 + 55% 内描边 |
| `font_family` | `"Noto Sans CJK SC"` | 回退 `"Source Han Sans SC"`、`"Noto Sans"` |
| `mono_font_family` | `"Noto Sans Mono"` | 回退 `"JetBrains Mono"`、`"DejaVu Sans Mono"` |
| `font_size` | `px(12.0)` | 正文基准 |
| `mono_font_size` | `px(11.0)` | 时间码基准 |
| `scrollbar_mode` | `Scrolling` | 滚动时显示，不常驻 |
| `radius_full` | 不用于矩形控件 | 只给 6px 状态点 / 圆形指示灯 |

### 3.3 安装片段

```rust
use gpui_kit::component::Theme;
use gpui_kit::*;

fn solid(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn alpha(hex: u32, a: f32) -> Hsla {
    let c: Hsla = rgb(hex).into();
    Hsla { a, ..c }
}

pub fn install(cx: &mut App) {
    // Theme 是 #[non_exhaustive]，不要构造 Theme { .. }；
    // 先 Theme::change(Dark)，再用 Theme::update 覆盖字段。
    Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx);
    // 以下只列核心字段；button_* / tab_* / list_even / list_head /
    // success_hover / warning_hover 等按 3.1 表补齐。
    Theme::update(cx, |t| {
        t.background = solid(APP_BG);
        t.foreground = solid(TEXT);
        t.border = solid(BORDER);
        t.primary = solid(PRIMARY);
        t.primary_hover = solid(PRIMARY_HOVER);
        t.primary_active = solid(PRIMARY_ACTIVE);
        t.primary_foreground = solid(PRIMARY_FG);

        t.secondary = solid(PANEL_RAISED);
        t.secondary_hover = solid(CARD);
        t.secondary_active = solid(ACTIVE_SURFACE);
        t.secondary_foreground = solid(TEXT);
        t.muted = solid(PANEL_RAISED);
        t.muted_foreground = solid(TEXT_MUTED);
        t.accent = solid(HOVER_SURFACE);
        t.accent_foreground = solid(TEXT);

        t.danger = solid(DANGER);
        t.danger_hover = solid(DANGER_HOVER);
        t.danger_active = solid(DANGER_ACTIVE);
        t.danger_foreground = solid(DANGER_FG);
        t.success = solid(SAGE);
        t.success_foreground = solid(PRIMARY_FG);
        t.warning = solid(AMBER);
        t.warning_foreground = solid(DANGER_FG);
        t.info = solid(PRIMARY);
        t.info_foreground = solid(PRIMARY_FG);

        t.popover = solid(PANEL_RAISED);
        t.popover_foreground = solid(TEXT);
        t.input = solid(BORDER);
        t.selection = alpha(PRIMARY, SELECTION_FILL_ALPHA);
        t.ring = alpha(PRIMARY, FOCUS_RING_ALPHA);
        t.caret = solid(PRIMARY);

        t.list = solid(PANEL);
        t.list_hover = solid(HOVER_SURFACE);
        t.list_active = solid(ACTIVE_SURFACE);
        t.list_active_border = solid(PRIMARY);
        t.scrollbar = solid(APP_BG);
        t.scrollbar_thumb = solid(SCROLLBAR_THUMB);
        t.scrollbar_thumb_hover = solid(SCROLLBAR_THUMB_HOVER);

        t.sidebar = solid(SIDEBAR);
        t.sidebar_foreground = solid(TEXT_MUTED);
        t.sidebar_border = solid(BORDER);
        t.sidebar_accent = solid(PANEL_RAISED);
        t.sidebar_accent_foreground = solid(TEXT);
        t.title_bar = solid(SIDEBAR);
        t.title_bar_border = solid(BORDER);
        t.status_bar = solid(TIMELINE_TRACK);
        t.status_bar_border = solid(BORDER);
        t.tab_bar_segmented = solid(INPUT_BG);
        t.slider_bar = solid(BORDER);
        t.slider_thumb = solid(TEXT);

        t.radius = px(4.0);
        t.radius_lg = px(6.0);
        t.window_radius = px(6.0);
        t.shadow = false;
        t.focus_ring = false;
        t.font_size = px(12.0);
        t.mono_font_size = px(11.0);
    });
}
```

> 若直接用 `Theme::global_mut(cx)` 改字段，改完必须调用 `Theme::sync_base(cx)`，否则 Base 组件仍持有旧投影。

---

## 4. 布局规范

### 4.1 1440×900 分区

```text
+------------------------------------------------------------------+
| 顶栏 56                                                          |
+----------+--------------------------------------+----------------+
| 左栏 248 | 中央 856                             | 右栏 336       |
|          | 舞台 800×450 + 传输条 44             | Inspector      |
+----------+--------------------------------------+----------------+
| 时间轴 168：工具条 30 / 标尺 22 / 轨道 108 / 横滚 8               |
+------------------------------------------------------------------+
| 状态栏 26                                                        |
+------------------------------------------------------------------+
```

| 区域 | 尺寸 | 背景 token | 分隔 |
|---|---:|---|---|
| 顶栏 | 56px 高，全宽 | `sidebar` | 底部 1px `border` |
| 左栏 | 248px 宽 | `sidebar` | 右侧 1px `border` |
| 中央 | 856px 宽（1440−248−336） | `app_bg` | 无边框，靠底色 |
| 右栏 | 336px 宽 | `panel` | 左侧 1px `border` |
| 时间轴 | 168px 高，全宽 | `panel` | 顶部 1px `border` |
| 状态栏 | 26px 高，全宽 | `#101C23` | 顶部 1px `border` |

校验：`56 + 650 + 168 + 26 = 900`；`248 + 856 + 336 = 1440`。最小窗口 1280×800，低于此尺寸优先压缩中央舞台，不压缩左右栏。

### 4.2 间距

只用五档：**4 / 8 / 12 / 16 / 20**。不要出现 6 / 10 / 14 / 24 的“手感值”；1px 边框不算间距。

| 值 | 用途 |
|---:|---|
| 4 | 图标与文字、Clip 内边距、徽章内边距、小控件间隔 |
| 8 | 行内元素、输入框左右内边距、按钮图标间距、列表行内 |
| 12 | 面板内边距、卡片内边距、工具条按钮组、Inspector 行内 |
| 16 | 分组间距、顶栏左右留白、面板标题下边距 |
| 20 | 工作区外边距、舞台呼吸边距、时间轴左右留白 |

### 4.3 字体层级

| 层级 | 字号 / 字重 | 行高 | 用途 |
|---|---|---|---|
| 标题 | 18px / 600 | 24px | 顶栏应用名、空状态大标题、Dialog 标题 |
| 面板标题 | 13px / 600 | 18px | 左栏 / 右栏 / 时间轴面板标题 |
| 正文 | 12px / 400 | 18px | 按钮、输入值、正文、菜单 |
| 辅助 | 11px / 400 | 16px | 说明、标签、占位符、刻度文字 |
| 时间码 | 11px / 500 mono | 14px | 播放时间、时长、数值、帧号 |

补充规则：

- 按钮文字 12/500，Clip 标题 11/500，徽章 11/500；都属于上面层级的字重变体。
- 数字统一 `font-variant-numeric: tabular-nums`；时间码固定 `00:00:00:00`，不抖动。
- 不使用 10px 以下文字；不使用全大写英文；中文不额外加字距。
- CJK 行高按 1.5 倍；代码编辑器用 mono 12/20，行号 11/20 `text_faint`。

---

## 5. 组件规范

### 5.1 按钮

| 变体 | 尺寸 | 底色 | 边框 | 文字 / 图标 | 圆角 | Hover | Active / 选中 |
|---|---|---|---|---|---|---|---|
| Primary | 高 28，水平内边距 12，图标 14，间距 4 | `primary` | 无 | `primary_fg` | 4px | 底 `primary_hover` | 底 `primary_active`，无位移 |
| Outline | 高 28，内边距 12 | 透明 | 1px `border` | `text` | 4px | 底 `panel_raised`，边 `border_strong` | 底 `card`，边 `border_strong` |
| Ghost | 高 28，内边距 8 | 透明 | 无 | `text_muted` | 4px | 底 `panel_raised`，字 `text` | 底 `card` |
| Danger | 高 28，内边距 12 | `danger` | 无 | `danger_fg` | 4px | 底 `danger_hover` | 底 `danger_active` |
| Danger ghost | 28×28 | 透明 | 无 | `danger_text` | 4px | 底 `danger_surface` | 底 `danger_surface_active` |
| Icon | 28×28（工具条 24×24） | 透明 | 无 | `text_muted`，图标 14 | 4px | 底 `panel_raised`，字 `text` | 底 `card`，字 `primary` |
| Disabled | 同尺寸 | `panel_raised` | 1px `border` | `text_disabled` | 4px | 不变 | 不变 |

- 主按钮每个视图最多一个；工具条优先 Ghost / Icon，避免整排彩色按钮。
- focus：1px `primary` 边框 + 1px 内描边 `focus_ring` 55%；`Theme.focus_ring = false`，不出现外发光。
- 不使用胶囊、渐变、投影、按下缩放。

### 5.2 输入框、文本域与分段切换

| 组件 | 尺寸 | 底色 | 边框 | 文字 | 圆角 | Hover | Focus / Active |
|---|---|---|---|---|---|---|---|
| 单行输入 | 高 28，左右内边距 8 | `input_bg` | 1px `border` | 12px `text`；占位 `text_faint` | 4px | 边 `border_strong` | 边 `primary`，caret `primary`，无外发光 |
| 数值输入 | 56×22，右对齐 | `input_bg` | 1px 透明 | mono 11 `text` | 4px | 边 `border` | 边 `primary`，底 `input_bg` |
| 搜索框 | 高 28，左图标 14 | `input_bg` | 1px `border` | 12px；占位 `text_faint` | 4px | 边 `border_strong` | 边 `primary` |
| 文本域 | 最小高 160，内边距 12 | `input_bg` | 1px `border` | mono 12/20 `text` | 4px | 边 `border_strong` | 边 `primary`；当前行底 `panel` |
| 分段控件 | 高 28，容器内边距 2 | 槽 `input_bg` | 1px `border` | 12px | 容器 4px / 段 4px | 段底 `panel_raised` | 段底 `card`，边 1px `border_strong` |

- 禁用：底 `panel`，文字 `text_disabled`，边框 `border`；不做整体 40% 透明度。
- 输入选区：`selection` = `primary` 16%；不要用系统默认蓝色。
- 下拉/弹层：底 `panel_raised`，边 1px `border_strong`，圆角 4px，无阴影；列表行高 28，hover `hover_surface`，选中 `active_surface` + 左侧 2px `primary`。
- 代码编辑区行号列宽 40，右对齐，11px `text_faint`；错误行底 `danger_surface`，行号 `danger_text`。

### 5.3 滑块

| 部件 | 规格 | 颜色 |
|---|---|---|
| 行高 | 28px，控件本身命中区 28px | — |
| 轨道 | 高 3px，圆角按高度收口 2px | 未填充 `border`，已填充 `primary` |
| 拇指 | 10×10，圆角 4px，1px 深色描边 `stage_bg` | 常态 `text`，hover `primary_hover`，拖动 `primary_active` |
| 数值 | 右侧 56px，mono 11 `text` | 单位 20px，11 `text_faint` |
| 拖动气泡 | 高 22，内边距 8，圆角 4px | 底 `panel_raised`，边 1px `border_strong`，mono 11 `text` |
| Focus | 轨道外 1px `selection_border`，不发光 | — |

- 滑块轨道不使用渐变、刻度点、发光拖尾；填充部分从左侧硬切到拇指，不做缓冲动画。
- 拖动时数值实时更新；松开才提交撤销栈。键盘左右键步进 1，Shift+左右步进 10。

### 5.4 Clip、播放头与选中框

| 组件 | 尺寸 | 常态 | Hover | 选中 / 拖动 |
|---|---|---|---|---|
| Clip | 高 22，圆角 4px，1px `clip_border` | 主体 `clip_body`，左轨 3px 类型色，文字 11/500 `text`，时长 mono 11 `text_muted` | 边 `border_strong`，显示两侧 3×14 修剪把手 `border_strong` | 主体 `clip_selected`，边 1px `selection_border`，文字 `text`；无外发光 |
| 播放头 | 线宽 1.5px，贯穿标尺到轨道底 | 线 `playhead`；顶部旗 8×12 `playhead_cap`，上方 4px 圆角、下方直角 | 旗 `playhead_cap_hover`，光标 `col-resize` | 拖动时线保持 1.5px，不做缓动、不放大 |
| 舞台选中框 | 1.5px 描边 + 四角 3×3 方块 | 描边 `selection_border`，填充 `selection_fill` 16%，方块 `selection_border` | 方块不放大；光标按方向 | 仅选中对象出现；未选中对象无任何框 |
| 多选 | 组合框 1.5px，子对象 1px 70% | 组合框 `selection_border`，子框 `selection_border` 70% | 同左 | 组合框四角 3×3；子对象不显示把手 |

Clip 类型色只用于 3px 左轨和 14% 主体混合；不要给整条 Clip 铺高饱和色。直接落地可用下列实色，避免透明叠色误差：

| 类型 | 标识色 | 主体建议实色（14% 混合） |
|---|---|---|
| TEXT | `#7FA8C0` | `#2F434E` |
| PATH | `#AA9FC4` | `#35424E` |
| BUTTON | `#C9939A` | `#394048` |

### 5.5 Inspector 分组与参数行

| 组件 | 尺寸 | 颜色 | 状态 |
|---|---|---|---|
| Inspector 面板 | 宽 336，内边距 12 | 底 `panel` | 与中央区以 1px `border` 分隔 |
| 分组标题 | 高 32，13/600 | 字 `text`；底透明 | Hover 底 `panel_raised`；展开时底部 1px `timeline_separator` |
| 分组体 | 内边距 12，行距 0 | 底 `panel` | 不与卡片嵌套；用 1px 分隔线分组 |
| 参数行 | 高 28，列：标签 96 / 滑轨自适应 / 数值 56 / 单位 20，间距 8 | 标签 11 `text_muted`，数值 mono 11 `text`，单位 11 `text_faint` | Hover 行底 `hover_surface`；聚焦数值时输入框边 `primary` |
| 关键帧按钮 | 20×20 | 菱形 6×6：未激活 1px `amber` 描边，激活填充 `amber` | Hover 底 `panel_raised`；禁用 `text_disabled` |
| 折叠箭头 | 12×12 矢量线 | `text_muted` | Hover `text`；不使用字符图标 |

- 参数行顺序固定为“标签 → 滑轨 → 数值 → 单位”，不允许数值在左、滑轨在右来回跳。
- 标签最多 8 个汉字，超出用 11px tooltip，不换行撑高行。
- 数值可点击变输入框：56×22，Enter 提交，Esc 取消，失焦提交；错误值边框 `danger`，不弹大对话框。

### 5.6 顶栏、侧栏与状态栏

| 区域 | 规格 | 细节 |
|---|---|---|
| 顶栏 | 56px，左品牌区 248px | 品牌块 20×20，圆角 4，底 `primary`，字母 12/600 `primary_fg`；应用名 18/600 `text`；副标题 11 `text_faint` |
| 顶栏右侧 | 状态点 6px + 文字 11 | 在线 `sage`；离线 `text_faint`；错误 `danger_text`；按钮高 28 |
| 左栏 | 248px，标题区 40px | 面板标题 13/600；Tab 高 28；搜索 28；列表行 28；缩略图 44×25，圆角 4 |
| 左栏选中行 | 全宽 − 8px 内缩 | 底 `selection_fill`，左侧 2px `primary`，文字 `text`；hover `hover_surface` |
| 右栏 | 336px，标题区 40px | 与左栏同一套 Tab / 分组节奏，不另做一套圆角 |
| 状态栏 | 26px，左右内边距 12 | 11px `text_faint`；分隔竖线 1px `border` 高 14；时间码 mono 11 `text_muted` |
| 状态点 | 6px 圆 | 只表示状态；旁边必须有文字，不能只靠颜色 |

---

## 6. 舞台

### 6.1 画布

| 项目 | 规格 |
|---|---|
| 舞台外围 | 中央区 856×650，底色 `app_bg`，四周呼吸边距 20 |
| 画布 | 800×450，严格 16:9；圆角 4px；1px `stage_border` |
| 画布底色 | `stage_bg #0F1C23`；不是纯黑，也不使用黑色 letterbox |
| 非 16:9 素材 | 上下 / 左右留边仍用 `stage_bg`，不出现纯黑条 |
| 阴影 | 无；画布只用 1px 边框与底色差从工作区分离 |
| 缩放 | 适应窗口 / 50% / 100% / 200%；缩放围绕画布中心，不改变选择框线宽 |

画布上方可放一条 28px 的舞台工具条（选择、文本、路径、按钮、缩放），底色 `app_bg`，控件全部 Ghost / Icon；下方传输条 44px，底色 `app_bg`，播放按钮 28×28，时间码 mono 11，音量滑块 80px。

### 6.2 选中与操作反馈

- 选中对象：1.5px `selection_border` 描边 + `selection_fill` 16% 填充 + 四角 3×3 `selection_border` 小方块；**只有四角，不做八点手柄**。
- 未选中对象：不画任何边框、不显示锚点、不显示阴影；hover 只改变光标，不出现临时框。
- 多选：每个对象 1px 70% 描边，整体 1.5px 组合框 + 四角方块；拖动时组合框跟随。
- 拖拽对齐：出现 1px 70% `selection_border` 参考线，松手即消失；不做吸附动画。
- 旋转：选中框跟随对象 OBB；旋转手柄用 1px 线 + 3×3 方块，不用圆形把手。
- 空舞台：中央 11px `text_faint` 提示“拖入素材或选中时间轴片段”；不使用大图标、不使用插画、不使用 emoji。
- 舞台内的文字阴影（引擎渲染）：使用 `#0A1216` 45%，禁止 `#000000`；阴影偏移不超过 1px，模糊不超过 2px。

---

## 7. 时间轴

### 7.1 结构与尺寸

| 区域 | 高度 / 宽度 | 说明 |
|---|---:|---|
| 时间轴总高 | 168px | 全宽，顶部 1px `border` |
| 工具条 | 30px | 左侧 248px 放“时间轴”13/600；右侧缩放、吸附、链接等 24×24 Ghost 按钮 |
| 标尺 | 22px | 底色 `timeline_ruler`，左侧 248px 为轨头角标 |
| 轨道区 | 108px | 3 条可见轨道：3×30 + 2×8 间距 + 上下合计 2px 余量 |
| 横向滚动 | 8px | 仅需要时显示；滑块 `scrollbar_thumb` |
| 轨头列 | 248px | 与左栏对齐；底色 `panel`，右边界 1px `border` |

### 7.2 轨道与 Clip

| 项目 | 规格 |
|---|---|
| 轨道高度 | 30px；`timeline_track` 底；轨道间 1px `timeline_separator` |
| Clip 高度 | 22px，垂直居中（上下各 4px） |
| Clip 圆角 | 4px |
| Clip 内边距 | 左 8（含 3px 类型左轨）/ 右 6 |
| Clip 文字 | 标题 11/500 `text`；时长 mono 11 `text_muted` |
| Clip 边框 | 1px `clip_border`；hover `border_strong`；选中 1px `selection_border` |
| Clip 选中底 | `clip_selected` |
| 修剪把手 | hover 时两侧各 3×14，`border_strong`；拖动时 `primary` |
| 重叠 | 不允许半透明叠色；同轨重叠时后层错开 3px 或移入不同轨道 |

### 7.3 标尺与网格

| 元素 | 规格 |
|---|---|
| 次刻度 | 每 1s，1px 高 4px，`timeline_grid` |
| 主刻度 | 每 5s，1px 高 7px，`timeline_grid_major` |
| 刻度文字 | mono 11 `text_faint`，每 5s 一个，不旋转 |
| 全高网格 | 默认不画；开启“网格”时 1px `timeline_grid` 30% 透明度，不喧宾夺主 |
| 轨道底纹 | 不用斑马纹；靠 1px 分隔线与轨道底色区分 |
| 音频波形 | `sage` 35% 透明度，峰值不削顶；不彩虹、不发光 |

### 7.4 播放头

- 竖线 1.5px `playhead #D08E92`，从标尺贯穿到轨道区底部。
- 顶部小旗 8×12 `playhead_cap #E3A7A5`，上方两角 4px 圆角，下方直角，精确指向时间位置。
- 拖动时线宽不放大、不加光晕、不做弹性缓动；`cursor: col-resize`。
- 播放头经过 Clip 时保持 1.5px，不改变 Clip 颜色；轨道上可有一个 8px 宽的 6% 玫瑰色“当前列”底色，但默认关闭。
- 标尺点击 / 拖动定位；按住 Shift 吸附到最近 Clip 边缘或 0.1s 网格。

---

## 8. 反例清单

| 反例 | 为什么破坏莫奈风格 | 正确做法 |
|---|---|---|
| 任何位置使用 `#000000`：舞台、letterbox、文字阴影、遮罩底 | 纯黑把“雾”抽干，变成硬边 OLED 演示，不是莫奈 | 最深用 `stage_bg #0F1C23`；文字阴影 `#0A1216` 45% |
| 12/16/24px 大圆角、胶囊按钮、胶囊 Tab | 与“精密剪辑工具”冲突，显得玩具化 | 控件 4px、面板 6px；矩形按钮 |
| `box-shadow: 0 8px 24px rgba(0,0,0,.45)` 或层层浮卡 | 投影会把低对比的水面层级压成硬纸片 | 用 L\* 阶梯 + 1px 边框；`Theme.shadow = false` |
| 玻璃拟态、backdrop blur、半透明面板叠内容 | 牺牲可读性，且与“低对比边界”原则冲突 | 面板不透明；只有模态遮罩可用 72% `overlay` |
| 霓虹青、荧光粉、发光描边、彩虹渐变 | 直接破坏莫奈的灰调与低饱和 | 主色 `#86BDB7`；强调色明度 60–70%、S≤55%，无 glow |
| 用 emoji 或 Unicode 符号当图标（播放、齿轮、关闭、勾选） | 跨平台字形不一致，风格廉价 | 统一 14×14 线性矢量图标，1.5px 描边 |
| 大面积纯白文字或纯白背景 | 刺眼，长时间剪辑疲劳 | 文字 `#EEE8DB`，最亮面 `card #283B43` |
| 每个面板标题 / 图标不同颜色 | 颜色变成装饰，语义失效 | 标题统一 `text`；颜色只给状态和交互 |
| 舞台、letterbox、导出背景用纯黑 | 直接违反硬约束，且素材边缘消失 | 舞台 `#0F1C23`；导出背景同色或用户指定 |
| 高对比斑马纹、全高亮网格、白色刻度 | 时间轴噪音大，Clip 不突出 | 次网格 1.29:1、主网格 1.55:1；刻度 `text_faint` |
| 灰玫瑰同时表示播放头和错误 | 语义冲突，用户无法区分“位置”和“故障” | 播放头 `accent_rose`；错误用 `danger_text / danger` |
| 用 40% opacity 制造灰字 | 对比度不可控，低亮度屏不可读 | 直接用 `text_muted` / `text_faint` 实色 |
| 按钮 / 面板按下缩放、弹跳、弹簧动画 | 与专业工具的“确定性”冲突 | 只做 90–140ms 底色 / 边框过渡 |
| 选中对象加 3px 白边 + 外发光 | 像游戏 UI，不像剪辑器 | 1.5px `selection_border` + 16% 填充 + 3px 方块 |
| 每个 Clip 铺满高饱和类型色 | 时间轴变成色块拼贴，失去莫奈灰调 | 3px 左轨 + 14% 主体混合；文字用暖米白 |
| 输入框 / 下拉使用系统默认蓝色高亮 | 与整套色系断裂 | 选中 `primary` 16%，caret `primary` |

---

## 9. Rust 调色板常量表

> 直接抄进 `palette.rs`。全部为 `0xRRGGBB`，不含 alpha；alpha 用单独的 `f32` 常量与 `alpha()` 组合。
> 常量名与第 2 节 token 一一对应，命名保持全大写。

```rust
// ---- 中性面 ----
pub const APP_BG: u32 = 0x16242C;
pub const STAGE_BG: u32 = 0x0F1C23;
pub const SIDEBAR: u32 = 0x1A2932;
pub const PANEL: u32 = 0x1E2D36;
pub const PANEL_RAISED: u32 = 0x24353F;
pub const CARD: u32 = 0x283B43;
pub const BORDER: u32 = 0x2E4148;
pub const BORDER_STRONG: u32 = 0x43575E;
pub const INPUT_BG: u32 = 0x101C23;
pub const HOVER_SURFACE: u32 = 0x25363F;
pub const ACTIVE_SURFACE: u32 = 0x2C3F47;
pub const LIST_HEAD: u32 = 0x17262F;
pub const LIST_EVEN: u32 = 0x1C2A32;

// ---- 文字 ----
pub const TEXT: u32 = 0xEEE8DB;
pub const TEXT_MUTED: u32 = 0xB0BCB7;
pub const TEXT_FAINT: u32 = 0x95A4A4;
pub const TEXT_DISABLED: u32 = 0x6F7F80;

// ---- 主色 ----
pub const PRIMARY: u32 = 0x86BDB7;
pub const PRIMARY_HOVER: u32 = 0x9CCFC9;
pub const PRIMARY_ACTIVE: u32 = 0x6FA8A2;
pub const PRIMARY_FG: u32 = 0x0E1A1D;
pub const PRIMARY_SOFT: u32 = 0x223B3B;

// ---- 强调 / 语义 ----
pub const ACCENT_ROSE: u32 = 0xC9939A;
pub const SAGE: u32 = 0x93AC8C;
pub const LAVENDER: u32 = 0xAA9FC4;
pub const AMBER: u32 = 0xD8B27A;
pub const DANGER: u32 = 0xC97B70;
pub const DANGER_HOVER: u32 = 0xD79188;
pub const DANGER_ACTIVE: u32 = 0xB56F68;
pub const DANGER_FG: u32 = 0x1A1113;
pub const DANGER_TEXT: u32 = 0xD99A8E;
pub const SUCCESS: u32 = 0x93AC8C;
pub const WARNING: u32 = 0xD8B27A;
pub const INFO: u32 = 0x86BDB7;
pub const SUCCESS_HOVER: u32 = 0xA6BDA0;
pub const SUCCESS_ACTIVE: u32 = 0x7F9879;
pub const WARNING_HOVER: u32 = 0xE6C48F;
pub const WARNING_ACTIVE: u32 = 0xC09A62;
pub const DANGER_SURFACE: u32 = 0x332023;
pub const DANGER_SURFACE_ACTIVE: u32 = 0x3E2729;

// ---- 选中 ----
pub const SELECTION_FILL: u32 = 0x86BDB7;
pub const SELECTION_BORDER: u32 = 0x9FD3CD;

// ---- 舞台 ----
pub const STAGE_BORDER: u32 = 0x2E4148;
pub const TEXT_SHADOW: u32 = 0x0A1216;

// ---- 时间轴 / Clip ----
pub const TIMELINE_RULER: u32 = 0x0E1A20;
pub const TIMELINE_TRACK: u32 = 0x101C23;
pub const TIMELINE_GRID: u32 = 0x223139;
pub const TIMELINE_GRID_MAJOR: u32 = 0x2C3E45;
pub const TIMELINE_SEPARATOR: u32 = 0x1B2A32;
pub const CLIP_BODY: u32 = 0x22333B;
pub const CLIP_BORDER: u32 = 0x30444B;
pub const CLIP_TEXT: u32 = 0x7FA8C0;
pub const CLIP_PATH: u32 = 0xAA9FC4;
pub const CLIP_BUTTON: u32 = 0xC9939A;
pub const CLIP_SELECTED: u32 = 0x2B4649;
pub const CLIP_TEXT_BG: u32 = 0x2F434E;
pub const CLIP_PATH_BG: u32 = 0x35424E;
pub const CLIP_BUTTON_BG: u32 = 0x394048;
pub const PLAYHEAD: u32 = 0xD08E92;
pub const PLAYHEAD_CAP: u32 = 0xE3A7A5;
pub const PLAYHEAD_CAP_HOVER: u32 = 0xF0B6B2;

// ---- 滚动条 / 遮罩 ----
pub const SCROLLBAR_THUMB: u32 = 0x3A4E55;
pub const SCROLLBAR_THUMB_HOVER: u32 = 0x557077;
pub const OVERLAY: u32 = 0x0B161C;

// ---- Alpha ----
pub const SELECTION_FILL_ALPHA: f32 = 0.16;
pub const FOCUS_RING_ALPHA: f32 = 0.55;
pub const STAGE_SAFE_ALPHA: f32 = 0.50;
pub const OVERLAY_ALPHA: f32 = 0.72;
pub const CLIP_TINT_ALPHA: f32 = 0.14;
pub const TEXT_SHADOW_ALPHA: f32 = 0.45;

// ---- 工具函数 ----
pub fn solid(hex: u32) -> Hsla {
    rgb(hex).into()
}

pub fn alpha(hex: u32, a: f32) -> Hsla {
    let c: Hsla = rgb(hex).into();
    Hsla { a, ..c }
}
```

### 9.1 使用示例

```rust
// 主按钮
div()
    .h(px(28.0))
    .px(px(12.0))
    .rounded(px(4.0))
    .bg(solid(PRIMARY))
    .text_color(solid(PRIMARY_FG))
    .hover(|s| s.bg(solid(PRIMARY_HOVER)))
    .active(|s| s.bg(solid(PRIMARY_ACTIVE)));

// 舞台选中框：1.5px 描边 + 16% 填充
div()
    .border_1()
    .border_color(solid(SELECTION_BORDER))
    .bg(alpha(SELECTION_FILL, SELECTION_FILL_ALPHA))
    .rounded(px(4.0));

// 播放头 1.5px
div()
    .w(px(1.5))
    .bg(solid(PLAYHEAD));

// 面板
div()
    .bg(solid(PANEL))
    .border_1()
    .border_color(solid(BORDER))
    .rounded(px(6.0));
```

---

## 10. 落地检查清单

- [ ] 源码中 `rg -n --glob "*.rs" "000000|0x000000|#000" .` 只出现在“禁止”说明中，没有实际颜色。
- [ ] 全仓 UI 圆角只有 4 / 6；没有 8+，没有 `rounded_full` 用在矩形控件。
- [ ] 没有 `box_shadow`、没有 `backdrop_blur`、没有玻璃半透明面板。
- [ ] 所有图标为矢量路径；文档与界面中没有 emoji。
- [ ] 舞台 / letterbox / 导出背景均为 `#0F1C23` 或用户指定，不含纯黑。
- [ ] `Theme.shadow = false`、`Theme.focus_ring = false`、`radius = 4`、`radius_lg = 6`、`window_radius = 6`。
- [ ] 文字只有 18/13/12/11 四档字号；时间码 mono 11；没有 10px 以下正文。
- [ ] 间距只用 4/8/12/16/20；1px 线段不算间距。
- [ ] 每个面板同时最多两个彩色语义；主色面积不超过 8%。
- [ ] 播放头 1.5px、8×12 旗；选中框 1.5px + 3×3 方块；未选中对象无框。
