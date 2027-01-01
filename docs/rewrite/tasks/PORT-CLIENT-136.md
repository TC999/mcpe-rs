---
id: PORT-CLIENT-136
title: 单机存档内方块交互补齐（TNT / 木门 / 铁门 / 活板门 / 栅栏门 / 红石矿 + 开门声）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-CLIENT-136.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/gamemode/GameMode.cpp
  - cpp/handheld/src/world/level/tile/DoorTile.cpp
  - cpp/handheld/src/world/level/tile/TrapDoorTile.cpp
  - cpp/handheld/src/world/level/tile/FenceGateTile.h
  - cpp/handheld/src/world/level/tile/RedStoneOreTile.h
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
depends_on: [PORT-NET-137, PORT-NET-101, PORT-NET-102]
equivalence: L1
estimate: 0.5d
---

# PORT-CLIENT-136 · 单机存档内方块交互补齐

## 1. 目标

`Game::use_tile_on_client` 目前只分发床与容器；单机存档里右键木门 / 铁门 / 活板门 / 栅栏门 / 红石矿 / TNT
在源 `Tile::use` 应有可观测行为（开关、点亮、点燃）却完全没有反应。
本卡把 `Tile::use` 的已移植子集接进客户端 `GameMode::useItemOn` 路径，并补 `SOUND_OPEN_DOOR` 本地播放。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| TNT（46）打火石点燃（`TntTile::use` + `destroy` + `setTile 0`） | ✅ |
| 木门 64 / 铁门 71（`DoorTile::use`） | ✅ |
| 活板门 96 / 栅栏门 107（`Tile::use`，栅栏门用玩家 yRot） | ✅ |
| 红石矿 73/74（interact 点亮，返回 false 继续物品使用） | ✅ |
| `SOUND_OPEN_DOOR` 本地播放（random.door_open/close + pitch） | ✅ |
| 床 / 容器 / 已有放置逻辑 | ❌ 不变 |
| 红石矿 lit → 未点亮 的 30 tick 复原 | ❌ 已由 `Level::tick` 的 tile tick 提供（PORT-NET-110） |
| 联机服务器端行为 | ❌ 不变（服务器已实现） |

## 3. 行为规格（Spec）

    源 GameMode::useItemOn（GameMode.cpp:87-112）:
      isClientSide → 先发 UseItemPacket；t>0 && Tile::use(...) → return true；否则物品 useOn

    Tile::use 子集（按方块 id，均先于物品 useOn）：
      TNT 46      : 手持 flintAndSteel(259) → hurt(1) + destroy(EXPLODE_BIT) + setTile(0) → true；否则 false
      DoorTile 64 : 下格 data ^= 4 → setTilesDirty + SOUND_OPEN_DOOR → true
      DoorTile 71 : return true（不切换、不播声）
      TrapDoor 96 : data ^= 4 → SOUND_OPEN_DOOR → true
      FenceGate 107 : 已开 → data & ~4；否则按玩家 yRot 求 dir（原方向 == (dir+2)%4 时改向）| 4 → SOUND_OPEN_DOOR → true
      RedStoneOre 73/74 : interact（73 → 74）后返回基类 false（不吞物品使用）

    源 LevelRenderer::levelEvent（LevelRenderer.cpp:1285-1294）SOUND_OPEN_DOOR:
      位置 (x+0.5, y+0.5, z+0.5)，volume=1；Mth::random()<0.5 → "random.door_open" 否则 "random.door_close"；
      pitch = level->random.nextFloat()*0.1 + 0.9

**易错点**：
- 源 `GameMode::useItemOn` 在**客户端**（`level->isClientSide`）也执行 `Tile::use`（本地预测）；联机客户端也必须走本路径（服务器广播 UpdateBlock 纠正）。
- 铁门 `use` 返回 true 却无数据变化（`handled=true, changed=None, play_sound=false`）。
- 红石矿 **不吞** 物品使用（`return false`），`use_item_on` 继续 `game_mode.use_item_on` 的物品放置。
- 栅栏门 yRot 用玩家 `y_rot`（`MathHelper::floor(yRot*4/360+0.5)&3`）。
- 开门声随机源：`Mth::random()` → `random_mth`（PORT-NET-146），`level->random` → `random`；先 Mth 后 level。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：`use_tile_on_client` 增加 TNT/门/活板门/栅栏门/红石矿分支；
  新增 `play_door_sound(x,y,z)`（SOUND_OPEN_DOOR 本地播放）；
- 复用 `mc_world::tile_tnt::use_tile` / `tile_door::use_tile` / `tile_use::use_tile` / `redstone_ore_interact`；
- 脏标记：单机 `mark_local_geometry_dirty()`；联机由 `Level::set_data/...` 自动写 `client_tile_changes`；
- 无新依赖、无 unsafe。

## 5. 验收标准

1. 单机木门右键：下格 OPEN 位翻转、返回 true、播放 random.door_open/close；
2. 单机铁门右键：返回 true、data 不变、无声音；
3. 单机活板门：data ^= 4；栅栏门：打开位 + 朝向按 yRot 修正；
4. 单机红石矿：73 → 74 且 `use_item_on` 返回 false（不吞）；
5. 单机 TNT：空手/非打火石 → false；手持打火石 → true、方块清零、primed_tnts +1；
6. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 单测 | `cargo test -p mc-client --lib singleplayer_tile_use_subset_matches_source` 1/1（木门/铁门/活板门/栅栏门/红石矿/TNT + 开门声）；mc-client lib 117/117 |
| 门禁 | `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace -- --skip offscreen_`（exit 0 全绿）、`python tools/golden/verify.py`（files=205）全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 红石矿粒子 | `poofParticles` 6 颗 reddust | no-op | Level 粒子已有事件通道，但 interact 的随机粒子未移植（既有差异） |
| 联机重复声 | 客户端本地播放 + 服务器 LevelEvent 可能再播放一次 | 仅本地播放 | 服务端 LevelEvent 广播未实现 SOUND_OPEN_DOOR（既有差异） |
| TNT 引信声 | `random.fuse`（服务端 level->playSound） | 不播 | 源 destroy 仅服务端、服务端无监听者（PORT-NET-091 既有差异） |

## 8. 开放问题

- 无。
