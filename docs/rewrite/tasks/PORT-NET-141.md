---
id: PORT-NET-141
title: "ADR-002 阶段 4c 后续-24：Level::tickEntities 单表插入序（entity_order 驱动，含 tick 内新增同轮遍历与 removed 清理）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/entity_tick_order.rs
  - docs/rewrite/tasks/PORT-NET-141.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-140]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（用户剩余差异 4 的 tickEntities 单表插入序）

源 `Level::entities` 为单表按插入序遍历（Level.cpp:1355-1379），tick 中新增实体追加到尾部并在同轮被访问（`entities.size()` 动态）；
`removed && (!isPlayer || reallyRemoveIfPlayer)` 时在该轮清除、通知 `entityRemoved`、`entities.erase(begin()+(i--))`。
Rust 实体分表存储（players/item_entities/mobs/primed_tnts/falling_tiles），原 `tick_entities` 按类型分阶段（players→items→mobs→tnts→falling→TE）。

## 1. 目标

1. `Level.entity_order: Vec<(EntityKind, i32)>`（`EntityKind::{Player,Item,Mob,PrimedTnt,FallingTile}`）：实体加入时追加、
   从表移除时删除（`remove_entity` 玩家 really / `put_entity_remove_existing` / tick 清理）；
2. `Level::tick_entities` 重写为按 `entity_order` 逐个 tick：
   - Player：`base_tick` + `tick_player_item_touch`（源 `Player::tick` 的 `getEntities(this, bb.grow(1,0,1))` 逐个 `playerTouch`，
     原在 `tick_item_entities` 的 items 之后统一执行，现按源在玩家自己的 tick 内）；
   - Item：`it.tick(self, random)`；Mob：`tick_count+=1; base_tick`；PrimedTnt：`tnt.tick(self, mob_level, random)` → ExplosionEvent；
     FallingTile：`ft.tick(self)`；每种实体在表内按 `entity_id` 定位（同种类内 id 唯一，与既有 `get_entity`/`remove_entity` 前提一致）；
   - 已 removed 的实体：轮到其顺序位时跳过 tick 并清除、`notify_entity_removed`、从顺序表移除；
   - tick 中新增的实体（爆炸引燃 TNT、掉落物等）追加到顺序表尾部 → 同轮继续访问（源 `entities.size()` 动态）；
   - 后序实体被更早实体 tick 标记 removed 时，按源语义保留到其顺序位/下一轮再清除并通知；
   - 循环结束后执行 `tick_tile_entities`（源 tileEntities 段随后）；
3. 移除旧 `before_ids`/`all_entity_ids`/`entity_present_alive` 差量通知逻辑；`entity_removed` 统一在实体的清除点通知；
4. 测试（`crates/mc-world/tests/entity_tick_order.rs`）：
   - `item_before_player_is_picked_up_in_same_tick`：item 先入序（throw_time=1）→ item.tick 使 throw_time→0 → player 同轮拾取；
     下一 tick removed item 被清理、顺序表同步移除（仅剩 Player）；
   - `player_before_item_does_not_pick_up_until_next_tick`：player 先入序 → 拾取时 throw_time 仍 1 不拾取 → item tick 后为 0；
     下一 tick player 先 tick → 拾取。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | item 先于 player | `spawn_item`(264, throw_time=1) 后 `add_player`；tick_entities | 同 tick player 拾取（inventory 含 264）；item removed 标记；下一 tick item 清表、entity_order 仅剩 Player | L1 |
| 2 | player 先于 item | `add_player` 后 `spawn_item`(throw_time=1)；tick_entities×2 | 第 1 tick 不拾取、item.throw_time=0；第 2 tick 拾取；第 3 tick 清表 | L1 |
| 3 | 既有回归 | `cargo test -p mc-world -p mc-net -p mc-client` | 全部通过 | L1 |

## 3. 源行为笔记

- `Level::tickEntities`（Level.cpp:1330-1432）：`for (i=0;i<entities.size();i++)`：`!removed` → `tick(e)`（`Level::tick(e,actual)`：旧位置同步 + `e->tick()`）；
  `removed && (!isPlayer || reallyRemoveIfPlayer)` → 区块移除 + `entityIdLookup.erase` + `entities.erase(begin()+(i--))` + `entityRemoved(e)` + pendingRemovedEntities；
- `Level::tick(Entity* e, bool actual)`（Level.cpp 前段）：`e->xOld = e->x; ...; if (actual && e->inChunk) e->tick();` + 位置/旋转 NaN 守卫 + chunkCheck；
- `Player::tick`（Player.cpp:441-449）：`getEntities(this, bb.grow(1,0,1))` 的 ItemEntity 逐个 `playerTouch(isClientSide, isAlive(), inventory->add)`；
- `Level::tickEntities` 末尾 tileEntities 段（:1405-1432）与 pendingTileEntities。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：`EntityKind` + `Level.entity_order`；`order_push/order_remove`；add_player/add_mob/add_primed_tnt/add_falling_tile/spawn_item 入序；`remove_entity`（player really）、`put_entity_remove_existing` 出序；`tick_entities` 重写；`tick_player_item_touch`；删除旧差量通知辅助；
- `crates/mc-world/tests/entity_tick_order.rs`（新）：2 项插入序测试；
- 差异登记：
  1. Rust 实体仍分表存储 + 插入顺序表（`entity_order`），非源单表容器；顺序键为 `(EntityKind, entityId)`（同种类内 id 唯一为前提，与既有 `remove_entity/get_entity` 一致）；
  2. `Level::tick(Entity*, actual)` 的旧位置同步（xOld/yOld/yRotO/xRotO）、NaN 守卫、chunkCheck/inChunk/32 格区块范围检查未建模（既有简化）；
  3. Player tick 仍只做 `base_tick` + 物品拾取（源 `Player::tick` 的移动/使用物品/睡眠等由 client 层 `tick_local_controls` 另行处理）；Mob tick 只做 `tick_count+=1 + base_tick`（既有简化）；
  4. 玩家 removed 且 `reallyRemoveIfPlayer` 时 Rust 在清除点直接 drop（源放入 `_pendingPlayerRemovals` 延迟 16 tick delete）；
  5. `Level::tick_item_entities` / `tick_mobs` / `tick_primed_tnts` / `tick_falling_tiles` 仍保留为公开的独立方法（不改其原有行为，供直接调用/测试用），但 `tick_entities` 不再调用它们；
  6. 既有 `tick_item_entities` 的“items 之后所有玩家拾取”语义保留在独立方法中；正常主循环改走源顺序（玩家 tick 内拾取）；
  7. 实体加入顺序表不包含 `entity_order` 以外的实体来源；`entity_removed` 事件仍由 tick 清理点发出（PORT-NET-139 语义不变）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `tick_entities` 按 `entity_order` 插入序遍历（含同轮新增实体与 removed 清理/通知）；
- [x] 拾取顺序测试覆盖两种插入序；全量回归（mc-world/mc-net/mc-client）通过；fmt/clippy/golden 通过；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-24：`Level::tickEntities` 单表插入序 |
| 实现 | `EntityKind`/`entity_order` + 入序/出序维护；`tick_entities` 插入序重写（同轮新增、removed 清理/通知）；`tick_player_item_touch`；旧差量通知辅助删除 |
| 测试 | `mc-world --test entity_tick_order` **2/2**；`cargo test -j 2 -p mc-world -p mc-net -p mc-client` 全绿（exit 0）；`mc-client --lib` 81/81 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 差异 4 的 MultiPlayerLevel::reEntries / 实体攻击交互；差异 5 的 animateTick / 16³ y 子块与每帧重建预算 |
