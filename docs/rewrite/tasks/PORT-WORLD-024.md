---
id: PORT-WORLD-024
title: GameMode 核心语义：destroyBlock/useItemOn 判定链（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/game_mode.rs
  - crates/mc-world/tests/golden_gamemode.rs
  - tests/golden/gamemode/cases.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-WORLD-024.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gamemode/GameMode.cpp
  - cpp/handheld/src/client/gamemode/GameMode.h
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-WORLD-023]
equivalence: L0
estimate: 1d
---

# PORT-WORLD-024 · GameMode 核心语义

## 1. 目标

移植 `GameMode`（`GameMode.cpp`）中**不依赖 Minecraft/网络/声音/粒子**的判定核心：
`destroyBlock`（`:55-85`）、`useItemOn`（`:87-112`）、`getPickRange`（`:142-144`）。
Level 写入与 tile 属性经 trait 抽象（`ClipLevel` 同款模式）；**光照引擎（LevelChunk::setTile
的 updateLight 链）未移植，setTile 语义由调用方 trait 提供**——登记为光照卡依赖。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `destroyBlock`：immutableWorld 豁免（leaves/plant）、setTile(0)、changed 返回 | ✅ |
| `useItemOn`：clickX/Y/Z 计算、invisible_bedrock 短路、tile->use 优先、creative aux/count 保留 | ✅ |
| `startDestroyBlock`：bow 持有时跳过（`:48-52`） | ✅ |
| `getPickRange` = 5.0 | ✅ |
| `setTile` 的光照/邻居更新副作用 | ❌ 光照卡（LevelChunk::setTile:79-93） |
| 网络包（UseItemPacket/RemoveBlockPacket）/声音/粒子/震动 | ❌ 网络卡/客户端卡 |
| `useItem`/`handleInventoryMouseClick`（ItemInstance 深度依赖） | ❌ 物品卡 |
| `attack`/`interact`（实体） | ❌ 实体卡 |
| bow 持有判定依赖 Item::bow——trait 方法 `carried_item_is_bow` 抽象 | ✅（抽象层） |

## 3. 行为规格（Spec）

### 3.1 destroyBlock（`GameMode.cpp:55-85`）

    oldTile = tiles[getTile(x,y,z)]；空 → false
    immutableWorld 且 oldTile ≠ leaves 且 material ≠ plant → false
    data = getData；changed = setTile(x,y,z,0)   // ★ setTile 含 tileUpdated 传播
    changed 时：oldTile->destroy(...)（掉落物语义，本卡以 trait 钩子记录调用）
    return changed

### 3.2 useItemOn（`:87-112`）

    clickX/Y/Z = hit - (x,y,z)      // 源 :88-90
    item = inventory->getSelected()  // ★ 覆盖入参 item（源 :91）
    t == invisible_bedrock → false  // :97
    t > 0 && tile->use(...) → true  // :98 方块交互优先于物品
    item == NULL → false            // :101
    creative：备份 aux/count → useOn → 恢复 → return（:102-108）
    非 creative：直接 useOn（:110）

**易错点**：`:91` 的 item 重取覆盖参数；creative 模式下 aux/count **先备份后恢复**
（破坏性使用不消耗物品）。

### 3.3 startDestroyBlock（`:48-52`）

    持有 bow → 直接 return（不破坏）；否则 destroyBlock(x, y, z, face)

## 4. 接口设计

    pub trait GameModeLevel {   // Level 读侧 + 写侧抽象
        fn get_tile(&self, x, y, z) -> i32;
        fn get_data(&self, x, y, z) -> i32;
        fn set_tile(&mut self, x, y, z, tile: i32) -> bool;   // 含 tileUpdated 传播
        fn tile_use(&mut self, tile_id: i32, x, y, z) -> bool;      // tile->use
        fn tile_destroy(&mut self, tile_id: i32, x, y, z, data: i32);
        fn tile_is_invisible_bedrock(&self, tile_id: i32) -> bool;
        fn tile_material_is_plant(&self, tile_id: i32) -> bool;
        fn tile_is_leaves(&self, tile_id: i32) -> bool;
        fn tile_item_use_on(&mut self, tile_id: i32, item: &ItemRef, ...) -> bool;  // creative 分支用
    }
    pub struct GameMode { creative: bool, immutable_world: bool }
    impl GameMode {
        pub fn destroy_block(&self, level: &mut impl GameModeLevel, ...) -> bool;
        pub fn use_item_on(&self, level: &mut impl GameModeLevel, item: Option<&ItemRef>, ...) -> bool;
        pub fn start_destroy_block(&self, level, bow_held: bool, ...) -> bool;
        pub fn pick_range() -> f32 { 5.0 }
    }

## 5. 验收标准

1. golden 对拍（`gamemode/cases.json`）：destroyBlock（普通/immutable/leaves/plant/空格）+
   useItemOn（invisible_bedrock/tile use 短路/creative aux 保留/NULL item）≥16 用例，
   输出返回值 + level 差异（setTile 调用点）逐项；
2. 变异测试：≥6 个注入缺陷（creative 恢复顺序反、immutable 判断漏 leaves、
   invisible_bedrock 判断反、tile->use 优先级降级）全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 风险与开放问题

- **RISK-1**：`tileUpdated` 传播链（光照/邻居）未移植——trait 的 `set_tile` 由调用方
  提供完整语义；golden 用 mock 记录调用点。登记光照卡依赖：`LevelChunk::setTile:79-93`。
- **RISK-2**：`Item::bow`/`ItemInstance` 未移植——bow 用 bool 抽象，useOn 用 trait 钩子。
  物品卡落地后改实接。
- **OPEN-Q-1**：`isCreativeType`（CreativeMode/CreatorMode 子类）以构造参数 creative: bool 表达。