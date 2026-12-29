---
id: PORT-WORLD-044
title: "S1 实机验收：Level 主循环集成 + Windows 单人可玩"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/travel_support.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_level.rs
  - crates/mc-platform/src/window.rs
  - crates/mc-platform/src/lib.rs
  - crates/mc-platform/Cargo.toml
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/worldgen.rs
  - crates/mc-client/src/atlas.rs
  - crates/mc-client/src/tile_texture.rs
  - crates/mc-client/src/main.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/s1_play.rs
  - crates/mc-render/src/gpu/mod.rs
depends_on: [PORT-WORLD-043, PORT-WORLD-042, PORT-RENDER-011, PORT-CLIENT-025]
equivalence: L1
estimate: 3d
---

## 1. 目标

章程 S1「Windows 单人可玩（创造+生存核心循环）」的实机验收关卡：把已有模块串成
真正能跑的程序——winit 窗口 + wgpu 交换链 + Level 主循环 + 玩家移动/破坏/放置 + 区块网格上传。

## 2. 行为规格（Spec 摘要）

### 2.1 Level 主循环（Level.cpp:184-232 / 1330-1380 / 515-559 / 643-670）
- tick：time += 1 → updateSkyDarken；
- tickEntities：逐实体 tick（removed 跳过），移除 removed；
- getTile/hasChunkAt：y 越界返回 0/false，未加载区块返回 0；
- setTile：setTileNoUpdate + tileUpdated（网络/邻居属后续卡）；
- getSkyDarken：td = getTimeOfDay → br = 1-(cos(td*2PI)*2+0.5) 钳 [0,0.8] → *11 取整。

### 2.2 天空暗化（NormalDayCycleDimension.h:12-20 + Level.cpp:1163-1170）
- td = (dayStep + a)/TICKS_PER_DAY - 0.25（负加 1、超减 1）；
- td = 1 - (cos(td*PI)+1)*0.5，返回 tdo + (td-tdo)/3；
- TICKS_PER_DAY = 20*60*16 = 19200（Level.h:74，注意不是 24000）。

### 2.3 破坏（SurvivalMode.cpp:19-98）
- destroyDelay > 0 → 递减并 return；
- 同目标：destroyProgress += speed，>= 1 时 destroyBlock + 进度清零 + delay=5；
- 换目标：进度/ticks 清零，只记录新目标（**首 tick 不累积**）。

### 2.4 输入（KeyboardInput.cpp:43-70 + LocalPlayer.cpp:274-279）
- 前进 → ya++、后退 → ya--、左移 → xa++、右移 → xa--；
- xxa = xa、yya = ya，随后 aiStep/travel 做碰撞求解；
- 鼠标增量（源 Mouse.getDX/DY）经灵敏度曲线 `ss=0.5*0.6+0.2; sens=ss³*8`。

### 2.5 渲染（GameRenderer.cpp:124-222）
- 相机 eye = pos + 1.62；视图 = RotX * RotY(+180) * Translate(-eye)；
- 透视：fov 70、near 0.05、far 1000；
- 三层顺序 OPAQUE → ALPHATEST → BLEND。

## 3. 源行为笔记

- Level::TICKS_PER_DAY 是 19200（源把 12 改成 16），用 24000 会让昼夜错位。
- 源 SurvivalMode::continueDestroyBlock 的**首 tick 只设目标**，从第 2 tick 才累积进度。
- 源 Inventory::setupDefault 会把选择区前 9 槽**清空**（linkedSlots 指向背包区），
  所以新玩家默认空手；创造模式的 63 项物品都在背包区。
- wgpu 的 RenderPipeline 颜色附件格式必须与 SurfaceConfiguration.format 一致，
  否则 RenderPass 校验失败（实机验收发现，已把 create_pipeline 参数化）。
- 窗口鼠标事件是**绝对坐标**，源 Mouse.getDX/DY 是**增量**，必须自行做差。

## 4. 映射设计

- mc-world/src/level.rs：Level（chunks + entities + time + skyDarken）、CollisionLevel/
  GameModeLevel 实现、survival_continue_destroy、clip_hit/can_see、getSkyDarken。
- mc-world/src/travel_support.rs：TravelLevel/EntityLevel 的 Level 适配（水/岩浆/梯子/摩擦/碰撞）。
- mc-platform/src/window.rs：winit 事件循环适配（PlatformApp trait + 键码映射 + 鼠标增量）。
- mc-client/src/play.rs：Game（tick 编排 + 输入 + 破坏/放置 + pick + 网格构建）+ PlayApp + Renderer。
- mc-client/src/play_window.rs：wgpu surface 初始化、交换链、三层绘制。
- mc-client/src/worldgen.rs：TerrainGenerator + BiomeSource → 区块方块。
- mc-client/src/atlas.rs：程序化 256x256 图集（源 terrain.png 未入库）。
- mc-client/src/tile_texture.rs：方块 → 图集索引 / 渲染层 / 实心判定。
- unsafe：无。新依赖：winit 0.30（02-architecture §12 白名单）、wgpu（已有）、pollster（dev 级运行时依赖）。

## 5. 验收标准（Acceptance）

- [x] Level 主循环：getTile 越界/未加载、setTile 清 data、时间推进、天空暗化、实体 tick 跳过 removed
- [x] 破坏闭环：生存多 tick 累积 + 5 tick 冷却、换目标清零、创造一次破坏
- [x] 玩家操作：WASD 移动、松键停止、鼠标转头（±90 夹紧）、滚轮切槽、F 飞行
- [x] 交互：视线 pick、右键放置、左键破坏
- [x] 渲染：区块网格构建（81 区块 / 1.56M 顶点）、相机/投影/视线方向、三层绘制
- [x] 窗口：winit 事件泵 + wgpu 交换链 + PrintWindow 截图验证画面正确
- [x] 变异测试 ≥5（tick 顺序、创造短路、槽位回绕、眼高、视距边界）
- [x] fmt / clippy -D warnings / test / verify.py 全绿

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 实体网络同步 | SynchedEntityData + 包 | 单机直改字段 | M5 联机卡 |
| D-2 天光暗化 | 维度亮度曲线 + 光照传播 | 源公式（getTimeOfDay + getSkyDarken）但无光照传播 | 光照 BFS 属后续卡 |
| D-3 纹理图集 | assets/images/terrain.png | 程序化 256x256 占位（UV 索引与源一致） | 资产未入库（.gitignore:28） |
| D-4 出生点 | 世界中心 (128,128) | 已生成区块内 (8,8) | headless 只生成视距半径 |
| D-5 掉落物 | ItemEntity + 拾取 | 破坏后直接入包 | ItemEntity 属后续卡 |
| D-6 网格重建时机 | 脏区块 + 视距变化 | 同（几何脏/跨区块） | 每帧重建会耗尽显存（实测黑屏） |
| D-7 指针锁定 | 源 GrabMouse | 窗口模式不锁定 | winit 需 raw input，后续卡 |
| D-8 光照亮度 | getBrightness 传播 | 白天 1.0 / 夜晚 0.35 常数 | 光照 BFS 属后续卡 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | cargo test -p mc-world --test golden_level：**17/17 通过**；cargo test -p mc-client --test s1_play：**23/23 通过** |
| 实机截图 | build/s1_printwindow.png（PrintWindow 捕获，release 版：地形/草方块/石头/天空正确） |
| headless 冒烟 | mcpe-rs --headless 1200：pos=(8.50,71.62,8.50)、day=true、chunks=81、无 panic |
| 变异测试 | golden_level 5/5 + s1_play 5/5 捕获 |
| 回归 | cargo test --workspace：除 12 个字体资源缺失用例（M3 遗留环境限制，progress.md:1012）外全绿 |
| fmt / clippy | cargo fmt --all / cargo clippy --workspace --all-targets -- -D warnings 全绿 |
| verify.py | files=168, inputs=1, generator=golden@PORT-WORLD-025 |
| 已知未覆盖 | 光照 BFS、ItemEntity/拾取、MobSpawner、HUD/GUI 绘制、指针锁定、Feature 装饰 |
| 下一步 | M4 里程碑验收 → M5 联机 |
