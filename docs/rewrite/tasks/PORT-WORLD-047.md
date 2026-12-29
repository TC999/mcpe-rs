---
id: PORT-WORLD-047
title: "MobSpawner 生物生成 + HUD 2D 覆盖层（S1 遗留）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/mob_spawner.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/levelgen.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_mob_spawner.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/atlas.rs
  - crates/mc-client/tests/s1_play.rs
depends_on: [PORT-WORLD-046, PORT-WORLD-045, PORT-WORLD-044]
equivalence: L1
estimate: 2d
---

## 1. 目标

补齐 S1 最后两项遗留：

1. `MobSpawner`：生物群系刷怪表/权重随机/生成位置判定/区块 postProcess 初始生物/
   玩家周围刷怪 tick；
2. HUD 2D 覆盖层：准星、快捷栏、选中框、生命条（源 `Gui::render` 的可见子集）。

## 2. 行为规格

### 2.1 MobSpawner（MobSpawner.cpp / MobCategory.cpp / Biome.cpp）
- 类别：monster(base=BaseEnemy,max=10/level=20,非友好,air)、
  creature(base=BaseCreature,10/15,友好,air)、waterCreature(base=BaseWaterCreature,5/10,友好,water)；
- 生物群系默认表：友好 `[Sheep 12/2-3, Pig 10/1-3, Chicken 10/2-4, Cow 8/2-3]`（总权重 40），
  敌对 `[Spider 8/2-3, Zombie 12/2-4, Skeleton 6/1-3, Creeper 4/1-1]`（总权重 30）；
- desert / iceDesert `clearMobs(true,..,false)` → 友好表为空；
- `getCreatureProbability = 0.08`；
- `isSpawnPositionOk`：water 类需液体且上方不实心；其余需下方实心、自身非实心非液体、上方不实心；
- `getRandomPosWithin`：x=xo+rand(16), y=rand(128), z=zo+rand(16)；
- `postProcessSpawnMobs`：while rand<0.08 选类型 → 数量 min+rand(max-min+1) → 逐只 4 次找位；
- `tick`（简化，见差异）：玩家所在区块 ±8 区块内随机点刷怪；
- 权重随机：`nextInt(totalWeight)` 仅消耗一次。

### 2.2 HUD（Gui.cpp:61-127, 160-165, 709-734）
- `InvGuiScale = 1/3`；屏幕 GUI 尺寸 = 窗口尺寸/3；
- 准星：屏幕中心十字；
- 快捷栏：`xBase=screenWidth/2-numSlots*10`、`yBase=screenHeight-22`，底色 180×22、选中框 24×22；
- 生命条：10 颗心，每颗 8×8，位置在快捷栏上方（源 `renderHearts` 简化）。

## 3. 源行为笔记

- `WeighedRandom::getRandomItem` 只调用一次 `nextInt(totalWeight)`；
- `Biome::getCreatureProbability` 固定 0.08；
- `getSlotPos` 的 posY 是 `screenHeight - 22`（不是 ySlot 的 -19）；
- HUD 绘制在源里关闭深度测试（glDisable(GL_DEPTH_TEST)）；本实现用独立深度清除 + 
  按四边形顺序递增 z 规避 Less 比较。
- wgpu 的 NDC z 范围是 [0,1]，正交矩阵 z_ndc = -z 必须给负 z；
  且 wgpu 的 MVP uniform 写入顺序必须在主通道 submit 之后，否则覆盖 3D 透视矩阵。

## 4. 映射设计

- `mob_spawner.rs`：MobCategoryKind/MobCategory/MobSpawnerData/biome_mobs/get_random_item/
  is_spawn_position_ok/get_random_pos_within/create_mob/post_process_spawn_mobs/tick_spawner；
- Level：`mobs: Vec<Mob>`、add_mob、count_instance_of_type、get_material_at、
  is_solid_blocking_tile、get_top_solid_block、tick_mobs；
- levelgen decorate_chunk 末尾调用 post_process_spawn_mobs（源 :455-456）；
- play.rs：每 2 tick 调 tick_spawner；build_hud_vertices + ortho_matrix；
- play_window.rs：HUD 专用 pipeline（独立 MVP buffer）、独立 encoder/render pass；
- atlas.rs：保留 tile 255 为纯白（HUD 用白纹理 × 顶点色）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] MobSpawner：类别表、默认权重表、沙漠友好表为空、加权随机分布、生成位置判定
      （地面/实心/悬空/液体/水生）、区块内随机点、create_mob 类型映射、postProcess 幂等性、Level 辅助函数
- [x] HUD：顶点数（14 quads×6=84）、坐标在 GUI 屏幕范围内、正交矩阵映射
- [x] 变异测试：沙漠表、生成需上方空气、水生需液体、衰减/阈值等
- [x] 实机验收：release 窗口截图 `build/s1_hud*.png`（准星/快捷栏/生命条可见）
- [x] fmt / clippy -D warnings / golden verify 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| MobSpawner::tick 完整 cluster/缓存 | 完整移植 | 简化：玩家周围 ±8 区块随机点 + 怪物数量上限 | 范围控制 |
| 权重选择随机源 | 用 `level->random` | 用传入 `random` | 避免 Level 持随机状态 |
| Creeper 生成 | MobFactory 可创建 | 无（源 Creeper.cpp 实为 Spider，PORT-WORLD-039 已登记） | 保持既有登记 |
| 敌对/友好生物上限 | 按 `countInstanceOfBaseType` | 仅怪物 `mobs.len() >= 20` 粗上限 | 无 base 类型查询 |
| HUD 图标纹理 | `gui/gui.png`/`icons.png` 逐像素 blit | 纯色四边形占位（无图标/文字） | S1 可玩性最小集 |
| 准星尺寸 | 源 4x4 十字 | 8x8 GUI 单位十字 | 外观近似 |
| 视角/选中物品名 | 绘制 | 未绘制 | 后续 GUI 卡 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | golden_mob_spawner **12/12**；s1_play **25/25**（含 HUD 2 个新测试） |
| 回归 | golden_decorate 8/8；golden_lighting 15/15；golden_item_entity 11/11 |
| 实机 | 窗口截图：准星居中、快捷栏/生命条位于窗口底部 GUI 坐标（采集会裁剪 DPI 放大区） |
| 验证 | `cargo clippy --workspace --all-targets -- -D warnings` 全绿；`python tools/golden/verify.py` OK（168 files） |
| 已知未覆盖 | 粒子/音效、GUI 图标纹理、文字渲染 |
