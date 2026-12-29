---
id: PORT-NET-128
title: "ADR-002 阶段 4c 后续-11：MultiPlayerLevel::putEntity 旧实体替换（AddEntity/AddItemEntity 同 id 替换）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-net/src/client_handler.rs
  - docs/rewrite/tasks/PORT-NET-128.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-127]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-118/119 §4 差异：MultiPlayerLevel 实体覆盖）

源 `MultiPlayerLevel::putEntity`（MultiPlayerLevel.h:125-137）：旧同 id 实体先 `removeEntity(old)`、`entitiesById` 替换；
`ClientSideNetworkHandler::handle(AddEntityPacket*)`（:229）与 `handle(AddItemEntityPacket*)`（:342）使用 `mpcast(level)->putEntity(...)`。
Rust 客户端 handler 此前直接 push 分表 → 同 id 重复添加到旧实体残留/查找错乱。

## 1. 目标

1. `Level::put_entity_remove_existing(entity_id) -> bool`：按分表顺序（players → mobs → item_entities → primed_tnts → falling_tiles）
   查找并立即移除旧实体；玩家同步移除区块实体段条目；返回是否移除；
2. `ClientSideNetworkHandler`：
   - `handle_add_entity` 的 `IdPrimedTnt` / `IdFallingTile` / `IdItemEntity` 分支在 push 前调用 `put_entity_remove_existing(packet.entity_id)`；
   - `handle_add_item_entity` 在 push 前调用 `put_entity_remove_existing(packet.id)`；
   - （等价源 `putEntity` 的旧实体替换；`reEntries`/`forced` 见 §4 差异）
3. 测试：`mc-net` `client_handler` 单元 `client_put_entity_replaces_existing_same_id_entity`。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | AddEntity(ItemEntity) 同 id | id=301 两次（(1,65,2) → (5,65,6)） | `item_entities.len()==1`；id=301；x=5.0 | L1 |
| 2 | AddEntity(TNT) 同 id | id=311 两次（x=1→2） | `primed_tnts.len()==1`；id=311 | L1 |
| 3 | AddEntity(FallingTile) 同 id | id=312 两次 | `falling_tiles.len()==1`；id=312 | L1 |
| 4 | AddItemEntity 同 id | id=302 两次（x=1→9） | 仅 1 条 id=302；x=9.0 | L1 |
| 5 | 不同 id | id=303 加入（302 存在） | 两条都保留（303 不替换 302） | L1 |

## 3. 源行为笔记

- `MultiPlayerLevel::putEntity`（MultiPlayerLevel.h:125-137）：`Entity* old = getEntity(id); if (old != NULL) removeEntity(old); forced.insert(e); e->entityId = id; if (!addEntity(e)) reEntries.insert(e); entitiesById.insert(make_pair(id, e));`；
- `MultiPlayerLevel::getEntity(id)`（:139-142）：`entitiesById.find(id)`；
- `MultiPlayerLevel::addEntity`（:109-118）：`super::addEntity(e); forced.insert(e); if (!ok) reEntries.insert(e);`；
- `MultiPlayerLevel::tick`（:57-66）：`for (i<10 && !reEntries.empty())` 取首项、不在 entities 中 → `addEntity(e)`；
- `MultiPlayerLevel::entityRemoved`（:218-228）：forced 中且 alive → reEntries.insert；否则 forced.erase；
- `ClientSideNetworkHandler::handle(AddEntityPacket*)`（ClientSideNetworkHandler.cpp:188-230）：`:229 mpcast(level)->putEntity(packet->entityId, e);`；
- `handle(AddItemEntityPacket*)`（:332-343）：`:342 mpcast(level)->putEntity(packet->id, entity);`；
- `handle(AddPaintingPacket*)`（:231-237）：`putEntity`（Painting 未移植）；
- `handle(AddMobPacket*)`（:261）与 `handle(AddPlayerPacket*)`（:275）：`level->addEntity(...)`（非 putEntity）。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：`pub fn put_entity_remove_existing(&mut self, entity_id: i32) -> bool`：
  players（移除并清 chunk.entities 条目）→ mobs → item_entities → primed_tnts → falling_tiles 逐个 `position`/`remove`；
- `crates/mc-net/src/client_handler.rs`：`handle_add_entity` 的 TNT/falling/item 分支与 `handle_add_item_entity` 在 push 前调用 `level.put_entity_remove_existing(...)`；
- 测试：`client_put_entity_replaces_existing_same_id_entity`（`mc-net --lib` 305/305）；
- 差异登记：
  1. `forced`/`reEntries` 未建模：源 `addEntity` 失败才入 `reEntries`（tick 每 tick 最多重加 10）；Rust 分表 Vec 添加恒成功 → 无失败路径、`reEntries` 永不触发（可观测等价）；
  2. `entitiesById` 由既有 `get_entity_mut` 分表扫描等价；
  3. Rust `put_entity_remove_existing` 立即从表移除旧实体并清区块实体段（源 `removeEntity` 仅置 removed、旧实体在单表保留至 tickEntities 清理，但 `entitiesById` 已替换 → `getEntity` 返回新实体；Rust 立即移除等价可观测结果；差异：旧实体 removed 字段不再可被扫描到）；
  4. `AddPainting` 的 `putEntity` 未建模（Painting 未移植）；`AddMob`/`AddPlayer` 源用 `addEntity`（不替换），Rust 保持直接 push；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level::put_entity_remove_existing` 与源 `putEntity` 的旧实体替换等价（包含玩家区块实体段清理）；
- [x] `AddEntity`（TNT/FallingTile/ItemEntity）与 `AddItemEntity` 同 id 替换；不同 id 不互相影响；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings`、`cargo test -j 2 -p mc-world -p mc-net -p mc-client`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-11：MultiPlayerLevel::putEntity 旧实体替换 |
| 实现 | `mc-world::Level::put_entity_remove_existing`（分表移除 + 玩家区块实体段清理）；`mc-net::client_handler`：AddEntity(TNT/FallingTile/ItemEntity) 与 AddItemEntity push 前替换 |
| 测试 | `mc-net --lib` **305/305**（+1 `client_put_entity_replaces_existing_same_id_entity`：ItemEntity/TNT/FallingTile/AddItemEntity 同 id 替换、不同 id 保留）；`cargo test -j 2 -p mc-world -p mc-net -p mc-client` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-world -p mc-net -p mc-client --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 剩余架构性差异（JoinGame 窗口 UI、存档/预览、animateTick、网格粒度等） |
