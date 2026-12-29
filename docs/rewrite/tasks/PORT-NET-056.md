---
id: PORT-NET-056
title: "阶段 3 接线：getAddPacketFromEntity 的 Mob/ItemEntity 子集 + onReady_ClientGeneration 实体加包（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/packet.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-007, PORT-NET-010, PORT-NET-055, PORT-WORLD-039, PORT-WORLD-046]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：补全 PORT-NET-055 登记的差异——`getAddPacketFromEntity(Entity*)`
（ServerSideNetworkHandler.cpp:54-92）的 Mob / ItemEntity 分支，并接入 `onReady_ClientGeneration`
的 "Send all Entities to the new player" 循环（:282-292）。

- Mob（非 Player）→ `AddMobPacket(mob)`：仅当源 `minecraft->player` 非空（:56-60）；
- ItemEntity → `AddItemEntityPacket(itemEntity)`，随后把 `entity->xd/yd/zd` 回写为 `packet->xa()/ya()/za()`（:65-68）；
- Player → NULL（:62-63 空分支）；
- Painting / 通用 AddEntity 分支未移植（Rust Level 无 Painting/FallingTile 等实体，差异登记）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `AddMobPacket::from_mob` | Zombie mob | entity_id/type(entity_type)/x/y/z/xRot/yRot；entity_data 取 `mob.entity_data`；unpack 空 | L1 |
| `AddItemEntityPacket::from_item_entity` | ItemEntity | id；item_id/item_count/aux 来自 item（short/uchar/short 截断）；x/y/z；xa/ya/za = `(xd*128.0) as i8` 等 | L1 |
| `get_add_packet_from_entity(Player)` | - | None（源 :62-63） | L1 |
| `get_add_packet_from_entity(Mob)` | `minecraft_has_player=false` / `true` | None / Some(AddMob)（源 :56-60） | L1 |
| `get_add_packet_from_entity(ItemEntity)` | - | Some(AddItemEntity) | L1 |
| onReady 实体循环 | level 含 mob + item_entity | add_player 之后向 source 发送 AddMob / AddItemEntity；item velocity 被回写为量化值；Player 不发 | L1 |
| onReady 顺序 | - | SetTime → 已存在玩家 AddPlayer(+护甲) → add_player → 实体加包 → 广播 AddPlayer(new) 排除 source | L1 |
| 端到端 | 2 client + server，level 含 Zombie + 掉落物 | B 收 SetTime/AddPlayer(A)/AddMob/AddItemEntity；A 收 AddPlayer(Steve)；item velocity 量化 | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::getAddPacketFromEntity(Entity*)`（:54-92）：
  - `if (entity->isMob() && !entity->isPlayer()) { if (minecraft->player) return new AddMobPacket((Mob*)entity); }`；
  - `else if (entity->isPlayer()) {}`（空分支 → 末尾 return NULL）；
  - `else if (entity->isItemEntity()) { AddItemEntityPacket* p = new AddItemEntityPacket((ItemEntity*)entity);
    entity->xd = p->xa(); entity->yd = p->ya(); entity->zd = p->za(); return p; }`；
  - Painting → AddPaintingPacket；否则 AddEntityPacket。
- `AddMobPacket(const Mob*)`（AddMobPacket.h:21-31）：entityId、type=getEntityTypeId()、x/y/z、xRot/yRot、`_entityData`。
- `AddItemEntityPacket(const ItemEntity*)`（AddItemEntityPacket.h:16-28）：item.id/count/aux、位置、
  `_xa=(signed char)(xd*128.0)` 等；`xa()` = `_xa / 128.0f`。
- `onReady_ClientGeneration`（:282-292）：在 `level->addEntity(newPlayer)` 后遍历 `level->entities`，
  `getAddPacketFromEntity(e)` 非 NULL 则单播给 source。

## 4. 映射设计

- `crates/mc-net/src/packet.rs`：
  - `AddMobPacket::from_mob(&Mob)`；
  - `AddItemEntityPacket::from_item_entity(&ItemEntity)`。
- `crates/mc-net/src/server_handler.rs`：
  - `pub enum LevelEntity<'a> { Player(&'a Player), Mob(&'a Mob), ItemEntity(&'a ItemEntity) }`（源统一 Entity 的等价输入）；
  - `get_add_packet_from_entity(&self, entity: LevelEntity<'_>, minecraft_has_player: bool) -> Option<Packet>`；
  - `handle_ready` / `on_ready_client_generation` 增 `minecraft_has_player: bool`（源 `minecraft->player != NULL`）；
  - `ServerNetworkCallback` 增 `pub minecraft_has_player: bool`（`new` 默认 false）；
  - `on_ready_client_generation`：add_player 后遍历 `level.mobs`（`has_player` 门控）与 `level.item_entities`
    （回写速度量化值），再广播 AddPlayer(new)。
- 差异（登记）：
  - Painting / AddEntity（FallingTile 等）分支未移植（Rust Level 无对应实体集合）；
  - Rust Level 按 players/mobs/item_entities 分开存储，实体遍历顺序与源统一 `level->entities` 不同；
  - `minecraft->player != NULL` 以调用方传入的 `minecraft_has_player` 表达（默认 false，对应无客户端玩家的服务端）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `AddMobPacket::from_mob` / `AddItemEntityPacket::from_item_entity` 与源构造一致（含速度量化）
- [x] `get_add_packet_from_entity` 覆盖 Player/Mob(has_player 两态)/ItemEntity
- [x] onReady 实体循环发送 AddMob/AddItemEntity 并回写 item velocity，顺序在广播 AddPlayer 之前
- [x] 端到端：B 收到 Zombie AddMob 与 AddItemEntity；A 收到 AddPlayer(Steve)
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：getAddPacketFromEntity（Mob/ItemEntity）+ onReady 实体加包 |
| 测试 | `mc-net --lib` **179/179**（新增 3：from_mob / from_item_entity / get_add_packet_from_entity 分支）；`raknet_instance_handlers` **3/3**（Ready 端到端扩展 Zombie + AddItemEntity + 速度量化断言）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | 源 ItemEntity 加包后会把实体速度回写为 `(int8)/128.0` 量化值（ServerSideNetworkHandler.cpp:65-68）；Mob 加包受 `minecraft->player` 非空门控（:56-60） |
| 后续 | PORT-NET-057：Painting/AddEntity 分支或 onDisconnect 服务端清理 |
