---
id: PORT-CLIENT-125
title: "S1 启动标题界面 + 16³ 子块世界坐标平移（L1）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/build.rs
  - crates/mc-render/src/gpu/mod.rs
depends_on: [PORT-WORLD-044, PORT-CLIENT-119, PORT-CLIENT-124, PORT-NET-144]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

闭合 S1「Windows 单人可玩」的启动链路：程序启动后先进入**标题界面**（源
`NinecraftApp.cpp:112` 的 `screenChooser.setScreen(SCREEN_STARTMENU)`），并可点击
Start Game 经 Building terrain 进入世界；同时修复 16³ 子块渲染缺少区块原点平移、
导致进入世界后只见天空的问题。

## 2. 行为规格

### 2.1 启动标题界面（NinecraftApp.cpp:112 / Minecraft.cpp:550-602 / StartMenuScreen.cpp）

- 启动时 `level == NULL`，当前屏幕 = StartMenuScreen；窗口光标显示/不抓取（源 `releaseMouse`）。
- `Minecraft::tick` 在无 level 时只 tick 屏幕，不 tick 关卡/实体/粒子；渲染走 `GameRenderer` 无世界分支。
- StartMenuScreen::render：dirt 背景平铺（`gui/background.png`）、标题 `gui/title.png`、
  版本串（v0.6.1 alpha）、版权串、按钮 Start Game / Join Game / Options。
- 运行期资源查找优先 exe 同目录 `assets/`，因此 `build.rs` 的复制清单必须包含 `images/gui/title.png`。

### 2.2 Start Game（StartMenuScreen.cpp:112-141 / Minecraft::setLevel）

- 源进入 `SCREEN_SELECTWORLD`；窗口 SelectWorld UI 未移植 → 近似：ProgressScreen（Building terrain）
  + 后台 `prepareLevel`（PORT-NET-138），完成后 `_levelGenerated` 进入世界（差异登记）。

### 2.3 区块网格世界坐标（Chunk.cpp:66 / chunk_mesh.rs）

- `Chunk::rebuild` 用 `tess.offset(-x,-y,-z)` 输出**局部坐标**顶点（对拍语义保持不变）。
- 源 `Chunk::render` 在绘制前 `glTranslatef(x, y, z)`；Rust 共用世界 MVP，无逐区块模型矩阵，
  因此在 `upload_chunk_mesh_at` 上传前把区块原点加回顶点（等价于 GL 平移）。

## 3. 源行为笔记

- `NinecraftApp` 构造末尾设置 StartMenuScreen；`Minecraft::setScreen(NULL)` 且 `level == NULL` 时也回到 StartMenu。
- StartMenuScreen 的按钮 id：Start Game=2、Join Game=3、Options=4；`_updateLicense` 每 tick 启用/禁用按钮。
- `Chunk::render` 的平移在显示列表绘制前完成；显示列表内部顶点是 chunk 局部坐标。

## 4. 映射设计

- `WindowApp::new_title(seed)`：占位 PlayApp（`Game::new_empty`）+ StartMenuUi + `no_level = true`；
  `frame_update` 的 `no_level` 分支只按 20Hz tick 屏幕。
- `ScreenAction::StartSinglePlayer`：ProgressUi(status=1) + `LevelPrepare::start(seed, VIEW_CHUNKS)`。
- `ScreenAction::JoinServer` / 准备完成：清除 `no_level`，恢复正常游戏 tick。
- `mc-render::gpu::upload_chunk_mesh_at` + `translate_vertices`：上传前加区块原点；
  原 `upload_chunk_mesh` 保留局部语义供对拍使用。
- `build.rs` 清单增加 `images/gui/title.png`。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 启动直接进入标题界面（无世界 tick；窗口截图见证据）
- [x] 标题背景/标题贴图/版本串/三个按钮按源布局渲染
- [x] Start Game → Building terrain（ProgressScreen）→ 世界（地形可见）
- [x] 16³ 子块顶点上传前加区块原点；世界坐标下地形可见
- [x] 单元测试：标题启动状态、Start Game 进入 Progress+prepare、标题纹理非空、顶点平移
- [x] fmt / clippy -D warnings / test / verify.py 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| SelectWorldScreen | Start Game → 选世界屏 | 直接 Building terrain | 窗口 SelectWorld UI 未移植（既有登记） |
| 标题版权文本 | `\xffMojang AB` | 同源字节串渲染 | 首字节为源刻意保留的非 ASCII 引导字节 |
| 区块平移 | GL 模型矩阵 `glTranslatef` | 上传前给顶点加原点 | wgpu 共用世界 MVP，无逐区块矩阵；像素等价 |
| 渐变/淡入 | 源 `blitOffset` 动画 | 固定 0 | 不影响标题界面静态呈现（既有登记） |

## 7. 证据

| 项 | 结果 |
|---|---|
| 实机标题界面 | `build/title_screen.png`（1024×640 客户区：dirt 背景 + MINECRAFT POCKET EDITION 标题 + v0.6.1 alpha + 三按钮） |
| 实机进入世界 | `build/title_after_start.png`（点击 Start Game 后地形/方块/HUD 正常） |
| 单元 | `cargo test -p mc-client --lib` **102/102**（含本卡 4 项） |
| 渲染回归 | `cargo test -p mc-render -- --skip offscreen_` 全绿 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`python tools/golden/verify.py`（files=203）全绿 |
| 关键发现 | 此前区块网格上传的是**局部坐标**且绘制无 `glTranslatef` 等价物：M4 的整列 16×128 网格恰好覆盖相机高度；NET-144 拆成 16³ 后所有子块落到 y=0..16，表现为进入世界只见天空 |
| 已知未覆盖 | 标题版权串视觉核验、Options 屏、SelectWorld 屏、标题按钮 hover 音效 |
