---
id: PORT-WORLD-046
title: "光照 BFS + 掉落物 ItemEntity 拾取（S1 遗留）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/lighting.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/entity/item.rs
  - crates/mc-world/src/entity/mod.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_lighting.rs
  - crates/mc-world/tests/golden_item_entity.rs
  - crates/mc-client/src/worldgen.rs
  - crates/mc-client/src/play.rs
depends_on: [PORT-WORLD-045, PORT-WORLD-044, PORT-WORLD-043]
equivalence: L1
estimate: 2d
---

## 1. 目标

补齐 S1 遗留的「光照 BFS」与「ItemEntity/拾取」：

1. 天空光/方块光传播（源 LightUpdate.cpp + Level.cpp:1789-1868 + LevelChunk.cpp:154-243）
   + heightmap + lightGaps 拓扑；
2. ItemEntity 物理/拾取/存档（源 ItemEntity.cpp:10-211），破坏方块改为生成掉落物，
   玩家靠近自动入包（修正 044 的 D-5 差异）。

## 2. 行为规格

### 2.1 光照（LightUpdate.cpp:65-159）
- 区域大小 > 16*16*128 → 跳过；
- 按 (xc,zc) 缓存区块可用性（lastOk）；缺失/空区块跳过；
- block = Tile::lightBlock[tile]，为 0 时取 1；
- emit：Sky 层 isSkyLit ? 15 : 0；Block 层 lightEmission[tile]；
- block >= 15 且 emit == 0 → target 0；否则 target = max(6 邻) - block，钳 0，再 max(emit)；
- old != target → setBrightness + 邻域 updateLightIfOtherThan(t=target-1)。

### 2.2 队列（Level.cpp:1789-1868）
- updateLights 每次最多 500 条，maxRecurse>=50 中止；
- updateLight join：最近 5 条同层可 expandToContain 合并；
- maxLoop 重入守卫（=50 时返回）；空/缺失区块不入队；
- heightmap：自顶向下 `while (y>0 && lightBlock[blocks[p+y-1]]==0) y--`；
- recalcHeightmap 同时自顶向下 skyLight -= lightBlock；
- lightGaps：比较四邻列高度，排队高度差区间的天空光更新。

### 2.3 ItemEntity（ItemEntity.cpp）
- 构造：size 0.25×0.25、heightOffset=0.125、yRot=rand*360、xd/zd=rand*0.2-0.1、yd=0.2；
- tick：yd-=0.04；岩浆上浮；checkInTile 弹出；move；摩擦 0.98/0.6*0.98；onGround yd*=-0.5；
  age++，age >= lifeTime(6000) → remove；
- playerTouch：非客户端 + throwTime==0 + 玩家存活 + inventory.add 成功 → remove；
- hurt：扣血、<=0 remove；
- NBT：Health/Age/Item。

## 3. 源行为笔记

- LightUpdate 的 chunk 可用性有 (xc,zc) 缓存——不做缓存会在 debug 构建下爆炸变慢；
- 光照 BFS 不是 flood-fill 一次到位：依赖 updateLightIfOtherThan 递归入队，
  最终收敛；
- 源 LightUpdate 区域越界钳 y 0..127；
- ItemEntity 的 south 分支 closest 赋值被注释（只设 dir），本实现保留该源行为。

## 4. 映射设计

- lighting.rs：LightLayer / LightUpdate(+expand_to_contain) / tile_light_block/emission /
  brightness_ramp / LightLevel trait / apply_light_update / recalc_heightmap；
- Level：get/set_light_brightness、is_sky_lit_at、get_raw_brightness、get_brightness、
  update_light、update_light_if_other_than、update_lights、recalc_heightmap_chunk、
  queue_light_gaps、on_block_changed、tick 驱动 update_lights；
- entity/item.rs：ItemEntity + can_pickup + NBT；Level::tick_item_entities + spawn_item；
- client worldgen：recalcHeightmap + lightGaps + 发光区块方块光种子 + BFS 收敛；
- client play：破坏生成 ItemEntity，渲染亮度改走 level.get_brightness。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 光照：亮度斜坡、lightBlock 派生、高度图+天空光列、getRawBrightness、方块光 BFS、
      遮挡、挖开天空光、LightUpdate 合并、队列上限、空/缺失区块拒绝
- [x] ItemEntity：构造默认值、落地、寿命移除、受伤、拾取（客户端/throwTime 门）、AABB 拾取、NBT、
      关卡 tick 拾取闭环
- [x] 变异测试覆盖：衰减 1/格、遮挡阈值、isSkyLit、重力 0.04、寿命 6000
- [x] fmt / clippy -D warnings / test 全绿

## 6. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 掉落物摩擦 | Tile::friction 逐块 | 默认 0.6 | tile_table 未导出 friction |
| lightGaps | 每列四邻 | 每列四邻（同源） | - |
| 方块光种子 | 生成时全量 updateLight | 仅含发光方块区块排队 | 性能 |
| 玩家拾取 | Player::tick touch | Level::tick_item_entities 内做 | 无 Player 虚表 |
| 声音/粒子 | playSound/pickup 粒子 | 未接 | 音频/粒子卡 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | golden_lighting **15/15**；golden_item_entity **11/11** |
| 回归 | s1_play 23/23；golden_decorate 8/8 |
| 性能 | 81 区块世界生成（含光照）约 1s（release） |
| fmt / clippy | 全绿 |
| 已知未覆盖 | MobSpawner、HUD/GUI 绘制、粒子/音效 |
| 下一步 | MobSpawner / HUD |
