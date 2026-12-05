# BAS Studio 离线合同 · 1.0

核心：文字条目和时间轴、视频/字幕/BAS 本地导入、生成、官方 BAS 渲染器、单段 BAS 与分享包导出。独立 HTML 是编辑器入口，不依赖插件、服务、CDN 或登录。作品是明文。

用户明确要求恢复旧版扫码与一键发送。发布是显式联网操作，复用既有发送助手的 `/login`、`/ping`、`/resolve`、`/send`、`/progress`、`/stop`，不改助手。只有发布弹窗才创建单独的本地隔离连接；普通编辑器和插件仍禁联网。提交前验证账号、稿件、分 P 与段播放时刻。账号凭证留在助手侧；发送回执不写入项目。发布接口测试使用隔离环境和合成响应，不操作真实账号。

## 三份声明与运行接口

| 声明 | 版本与字段 |
| --- | --- |
| `plugin.json` | `schema: 1`, `id`, `name`, `category`, `version`, `engine: {min,maxExclusive}`, `entry: "entry.js"`, `fields`；字段类型 text/textarea/number/color/select/boolean/file，非素材字段给默认值。宿主 API `1.0.0`，整数三段版本。 |
| `project.json` | `schema: 1`, `video: {id,part,title}`, `generatedAt` (RFC 3339 含偏移), `editorVersion`, `plugins`（每次生成记录 ID、版本、参数、素材引用、种子与播放时刻）, `materials`（本地文件引用，含名、尺寸与可用 SHA-256），`randomSeed`, `tier`。 |
| `publish-plan.json` | `schema: 1`, `entries: [{sendOrder,playAtMs,path,utf8Bytes,objectCount,durationMs,sha256,status:"pending"}]`。发送序是 1 起始的整数；播放时刻是 0 起始视频毫秒，可重复，也可与发送顺序非单调。无发送回执。 |

每包 `.basplugin` 是 ZIP，只含 `plugin.json` 和 `entry.js`。基础 HTML 内嵌发行清单中的包 SHA-256、声明和版本，不内嵌任何高级生成代码。对包进行边界检查、完整身份校验、声明比对及 API 范围检查，成功前不创建 Worker。Worker 的入口是 `async function generate({params, files, seed})`；`files` 仅为用户本次选择的 `File`，`generate` 返回 `[{offsetMs,bas,label?}]`，每个单元原子。Worker 无 DOM、账号或发布功能；文档 CSP 禁止网络，禁用/卸载也终止正在运行的 Worker。禁用不删除配置；卸载默认留设置，显式勾选才能清除。浏览器只在本页存储分区中保存受信任包、启用状态和参数，并可显式导入/导出 JSON。导入清单不自动安装包。

项目 ZIP 解压为 `生成时间 + 空格 + 安全视频名/`，至少含上述 JSON 和 `bas/001.bas`。根名去除 Windows 非法字符、尾点空格和设备名风险。最终 BAS 永远随包，插件、入口、视频与图片素材不打包，仅记录再现引用。导入项目逐文件检查结构、路径、CRC、哈希、BAS 统计和预算，只打开数据；没有原插件也可预览。再次生成必须重装记录的插件版本并重选原素材。导出与读回不依赖浏览器自动修改 HTML 旁的文件。

## 分段和预览

以旧 `RULES.md` 与实现为准：现代 512 对象 / 108000 UTF-8 字节 / 13000 ms；保守 384 / 100000 / 13000；兼容 24 / 7200 / 13000。时长取 BAS 实际最长动画链（无链对象用定义时长）。可将同播放时刻的独立单元按对象/字节装箱；跨时刻保留各自播放锚点。原始 BAS 被拆时，按完整父子连通组拆；插件可声明多对象同条（同一返回单元）。独组超限报出组与超限维度。长基础文字按最长 13 秒切片，保持绝对时间。预览用既有 `bas.js`，播放/跳转以视频内绝对时间为准；BAS 文本不是 HTML，交互式发布链接不在离线语法内。

## 旧特效迁移

| 旧入口 | 独立插件 | 验收输入 |
| --- | --- | --- |
| 公式排版（分式、根号、上下标、逐字） | `formula` | 默认公式、逐字模式 |
| 函数绘图 | `function-plot` | `sin(x)`、`1/x`、语法拒绝；只解析数学语法 |
| 傅里叶本轮 | `epicycles` | 7 种轮廓，级联父子和笔迹 |
| 粒子和字幕联动 | `particles` | 雪、樱、星尘、大风和字幕单字 |
| 场景工坊 | `scenes` | 流星、流体、双摆、4D、SNN、黑洞、泰勒、黎曼、向量、矩阵、Hopf、悬链面、庞加莱、注意力、损失地形 |
| STG / 高阶曲线 | `stg` | 扇、螺旋、玫瑰、时停、折返、扫射、花火、利萨如、内/外摆线、黄金角、心形、蝴蝶、Lorenz |
| 图片/GIF | `image-gif` | 合成 PNG 与双帧 GIF，方块/半调/半块；适配、裁剪、移动 |
| 终端打字机 | `terminal` | 回显、系统信息、列表、终端图标文本与未知命令；仅模拟 |
| 运动轨道 | `motion` | 正弦、螺旋、弹跳、贝塞尔、3D 翻转、直线/旋转/渐变 |
| 字幕特效 | `subtitle-fx` | 彩虹、行波、翻转、影分身、风吹、物理轨迹复制 |

## 验收

复用已完成的 Linux Chrome 159 `file://` 预检，不单独重复。`tests/offline/run.py --self-check` 独立验证驱动；`--all` 用断网的新 profile、中文与空格目录和第二份无插件页面测试真实渲染、加载/启停/设置恢复、项目预算与往返、拒绝损坏包及请求记录。`tools/build.py --check` 核对明列的发行输入和各产物。Windows 仅在 Edge/Chrome 实跑后标通过。
