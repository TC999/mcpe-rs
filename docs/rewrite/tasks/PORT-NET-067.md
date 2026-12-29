---
id: PORT-NET-067
title: "阶段 3 接线：客户端 SetEntityData 包处理（Level::get_entity_data_mut + SynchedEntityData::assignValues）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_level.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-009, PORT-NET-005, PORT-WORLD-032, PORT-NET-064]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：`ClientSideNetworkHandler::handle(SetEntityDataPacket*)`（ClientSideNetworkHandler.cpp:725-738）：

- `if (!level) return;`；
- `Entity* e = level->getEntity(packet->id);`
- `if (e) { SynchedEntityData* data = e->getEntityData(); if (data) data->assignValues(packet->getUnpackedData()); }`
- 依赖 `Entity::getEntityData()`：基类返回 NULL（Entity.cpp:79-84），Mob（含 Player）返回 `&entityData`（Mob.cpp:1007-1012）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `get_entity_data_mut` | Player / Mob / ItemEntity / 未命中 | Player/Mob → Some(&mut entity_data)；ItemEntity（基类 getEntityData NULL）与未命中 → None | L1 |
| `assign_values` | packed_items 含已定义 id | 对应项更新为新值；未定义 id 被忽略（SynchedEntityData.cpp:106-130） | L1 |
| SetEntityData 前置 | level=None | 无动作（源 :727-728） | L1 |
| 实体不命中 | packet.id 不存在 | 无动作（源 :732-733） | L1 |
| 非 Mob 实体 | packet.id 为 ItemEntity | `getEntityData()` 为 NULL → 无动作（源 :734-736） | L1 |
| 命中 Player | id 已定义（如 1=Short 300 / 16=Byte 0） | `entity_data` 对应 id 更新；未定义 id（如 99）忽略 | L1 |
| 命中 Mob | 如 zombie id 0/1 | entity_data 更新 | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_set_entity_data` | 调 handler（level 注入） | L1 |
| 端到端 | 登录后 server 单播 SetEntityData(id=client 玩家实体 id) | client level 玩家 entity_data 更新（未定义 id 忽略） | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(const RakNetGUID& source, SetEntityDataPacket* packet)`（:725-738）：
  `if (!level) return; LOGI(...); Entity* e = level->getEntity(packet->id); if (e) { SynchedEntityData* data = e->getEntityData(); if (data) data->assignValues(&packet->getUnpackedData()); }`
- `Entity::getEntityData()`（Entity.cpp:79-84）：基类返回 NULL；`Mob::getEntityData()`（Mob.cpp:1007-1012）：`return &entityData;`（Player 继承 Mob）。
- `SynchedEntityData::assignValues(DataList* items)`（SynchedEntityData.cpp:106-130）：逐项 `set(id, data)`（仅已定义 id）。
- `SetEntityDataPacket`（SetEntityDataPacket.h:10-54）：id + packedItems（write：pack）→ read：unpack 到 packed_items。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：`get_entity_data_mut(&mut self, entity_id: i32) -> Option<&mut SynchedEntityData>`：
  players（`p.mob.entity_data`）→ mobs（`m.entity_data`）；ItemEntity / 未命中 → None（等价源 getEntityData NULL）。
- `crates/mc-net/src/client_handler.rs`：
  - `handle_set_entity_data(&mut self, level: Option<&mut Level>, packet: &SetEntityDataPacket)`：
    `level?` → `level.get_entity_data_mut(packet.id)` 命中则 `data.assign_values(&packet.packed_items)`；
  - `ClientNetworkCallback` 实现 `handle_set_entity_data` 转发。
- 差异（登记）：Rust `Entity` 无 `getEntityData` 虚方法，`get_entity_data_mut` 仅覆盖拥有 `SynchedEntityData` 的 Player/Mob（与源基类 NULL 等价）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level::get_entity_data_mut` 覆盖 Player/Mob/ItemEntity/未命中
- [x] `handle_set_entity_data` 覆盖 level 缺失/不命中/ItemEntity/Player/Mob（已定义 vs 未定义 id）
- [x] 适配器转发
- [x] 端到端：登录后 server 单播 SetEntityData → client level 实体同步数据更新
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 SetEntityData 包处理 |
| 测试 | `mc-net --lib` **209/209**（新增 2：`handle_set_entity_data_updates_player_and_mob_only`、`client_network_callback_forwards_set_entity_data`）；`raknet_instance_handlers` **14/14**（新增 `client_set_entity_data_after_login`）；`mc-world` golden_level **24/24**（新增 `level_get_entity_data_mut_finds_players_and_mobs_only`）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net -p mc-world --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | `assignValues` 只更新已定义 id（未定义忽略）；ItemEntity 等基类 `getEntityData()` 返回 NULL → 无动作 |
| 后续 | PORT-NET-068：服务端 RemoveBlock 或客户端 EntityEvent/SetEntityMotion |
