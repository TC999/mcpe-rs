---
id: PORT-NET-055
title: "阶段 3 接线：ServerSideNetworkHandler::handle_ready（onReady_ClientGeneration 子集）+ Player→AddPlayer/护甲包构造 + Mob/Player entityData 初始化（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/mob.rs
  - crates/mc-world/src/entity/player.rs
  - crates/mc-net/src/packet.rs
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-007, PORT-NET-008, PORT-NET-010, PORT-NET-054, PORT-WORLD-033, PORT-WORLD-036]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：`ServerSideNetworkHandler::handle(ReadyPacket*)` 接线。

- `READY_CLIENTGENERATION` → `onReady_ClientGeneration(source)`（ServerSideNetworkHandler.cpp:244-307）的 Player 子集：
  `popPendingPlayer` → 单播 `SetTimePacket(level->getTime())` → 向新玩家单播每个已存在玩家的
  `AddPlayerPacket(player)`（`getArmorTypeHash() != 0` 时追加 `PlayerArmorEquipmentPacket(player)`）→
  `level->addEntity(newPlayer)` → 向其余客户端广播 `AddPlayerPacket(newPlayer)`（`Send(..., source, true)`）。
- `READY_REQUESTEDCHUNKS` → `onReady_RequestedChunks(source)`（:312-326）：`tileEntities` 未移植 → 无包（差异登记）。
- 补齐 `AddPlayerPacket(player)`（AddPlayerPacket.h:15-32）与 `PlayerArmorEquipmentPacket(player)`
  （PlayerArmorEquipmentPacket.h:22-29 / get :61-67）的构造，要求 `Mob.entity_data`（源 Mob.h:204）与
  `Mob.cpp:70-71` / `Player.cpp:64-65` 的 `SynchedEntityData.define`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| Mob entityData | `Mob::new` | define 0=Byte(0)、1=Short(300)（源 Mob.cpp:70-71；TOTAL_AIR_SUPPLY=300） | L1 |
| Player entityData | `Player::new` | 在 Mob 基础上 define 16=Byte(0)、17=Pos(0,0,0)（源 Player.cpp:64-65） | L1 |
| AddPlayerPacket 构造 | `AddPlayerPacket::from_player(&p)` | owner/name/entity_id/x/y−heightOffset/z/yRot/xRot；选中物品 → carried 字段（空槽 0/0）；entity_data 取 `p.mob.entity_data` | L1 |
| 护甲包构造 | `PlayerArmorEquipmentPacket::from_player(&p)` | 空槽 -1；非空 `(id−256) as i8`；entity_id 取实体 ID（源 :61-67） | L1 |
| Ready 分派 | `handle_ready(level=None, ...)` | 无动作（源 :235） | L1 |
| Ready 分派 | `CLIENTGENERATION` / `REQUESTEDCHUNKS` | 两个独立 if（源 :237-241）；REQUESTEDCHUNKS 无 tileEntities → 无包 | L1 |
| onReady_ClientGeneration 无 pending | pop 失败 | 无包、level 玩家数不变（源 :246-251） | L1 |
| onReady_ClientGeneration | pending(owner=source) + 已有玩家 | SetTime 单播 source；已有玩家逐人 AddPlayer（armorTypeHash!=0 追加护甲包）；newPlayer 加入 level；AddPlayer(newPlayer) 广播给除 source 外（`send_except`） | L1 |
| 端到端 | 2 client + server：B 登录后发 Ready(CLIENTGENERATION) | B 收到 SetTime + AddPlayer(A)；A 收到 AddPlayer(B)；level 玩家数 +1 | L1 |

## 3. 源行为笔记

- `handle(ReadyPacket*)`（ServerSideNetworkHandler.cpp:233-242）：`if (!level) return;` 然后两个独立 `if`：
  `type == READY_CLIENTGENERATION` → `onReady_ClientGeneration`；`type == READY_REQUESTEDCHUNKS` → `onReady_RequestedChunks`。
- `onReady_ClientGeneration`（:244-307）：`popPendingPlayer` 为空 → 3 次 LOGE 并 return；
  `SetTimePacket(level->getTime())` → source；遍历 `level->players` → `AddPlayerPacket(player)` +
  `if (player->getArmorTypeHash()) PlayerArmorEquipmentPacket(player)`；`level->addEntity(newPlayer)`；
  `#ifdef` GUI 消息；遍历 `level->entities` → `getAddPacketFromEntity`（Player 分支返回 NULL）；
  最后 `AddPlayerPacket(newPlayer)` 广播（`Send(..., source, true)`）。
- `AddPlayerPacket(const Player* p)`（AddPlayerPacket.h:15-32）：`y = p->y - p->heightOffset`；
  `carriedItemId/aux` 取 `inventory->getSelected()`（空为 0/0）；`_entityData = p->getEntityData()`。
- `PlayerArmorEquipmentPacket(Player*)`（PlayerArmorEquipmentPacket.h:22-29）：`get(s, player->getArmor(slot))`：
  `item ? item->id - 256 : -1`（存为 signed char）。
- `Player::getArmor(slot)`（Player.cpp:871-879）：slot 越界或 `armor[slot].isNull()` → NULL。
- `Mob::Mob`（Mob.cpp:70-71）：`entityData.define(DATA_SHARED_FLAGS_ID=0, (TypeChar)0)`；
  `define(DATA_AIR_SUPPLY_ID=1, (TypeShort)TOTAL_AIR_SUPPLY)`。`Player::Player`（Player.cpp:64-65）：
  `define(DATA_PLAYER_FLAGS_ID=16, (TypeChar)0)`；`define(DATA_BED_POSITION_ID=17, Pos())`。

## 4. 映射设计

- `crates/mc-world/src/entity/mob.rs`：`Mob` 增 `pub entity_data: SynchedEntityData`；`Mob::new` 按源 define 0/1。
- `crates/mc-world/src/entity/player.rs`：常量 `DATA_PLAYER_FLAGS_ID=16` / `DATA_BED_POSITION_ID=17`；
  `Player::new` 在 `p` 构造后 define 16=Byte(0)、17=Pos(Pos::default())。
- `crates/mc-net/src/packet.rs`：`AddPlayerPacket::from_player(&Player)`、`PlayerArmorEquipmentPacket::from_player(&Player)`。
- `crates/mc-net/src/server_handler.rs`：
  - `handle_ready(&mut self, level: Option<&mut Level>, source, packet, sink)`；
  - `on_ready_client_generation(&mut self, level: &mut Level, source, sink)`（Player 子集）；
  - `on_ready_requested_chunks(&mut self, _level: &mut Level, _source, _sink)`（tileEntities 未移植；差异登记）；
  - `ServerNetworkCallback.level` 改为 `Option<&'a mut Level>`；实现 `NetEventCallback::handle_ready` 转发。
- 差异（登记）：
  - `getAddPacketFromEntity` 的非 Player 分支（Mob/ItemEntity/Painting/AddEntity）未移植：
    新玩家不会收到已有 mobs/item_entities 的加包（后续卡）；Player 本身返回 NULL 故无差异；
  - `onReady_RequestedChunks` 空的 tileEntities 循环；
  - GUI 「X joined the game」消息未移植；
  - `Mob.entity_data` 只定义 2 项（源 Mob 子类可能继续 define；本卡仅基座）；
  - `AddPlayerPacket` 的 `unpack` 写侧为空（源写侧只用 `_entityData`）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] Mob/Player entity_data 默认 define 与源一致
- [x] from_player 两个包构造覆盖空/非空选中物品与空/非空护甲
- [x] handle_ready 分派 + on_ready_client_generation 玩家子集（含失效 pending / 广播排除 source）
- [x] 端到端：B 登录 + Ready(CLIENTGENERATION) → B 收 SetTime/AddPlayer(A)，A 收 AddPlayer(B)
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：handle_ready / onReady_ClientGeneration 玩家子集 |
| 测试 | `mc-net --lib` **176/176**（新增 7：entity_data 默认 / AddPlayer from_player×2 / 护甲包 / handle_ready 分派 / onReady 广播 / 无 pending）；`raknet_instance_handlers` **3/3**（新增 `ready_client_generation_delivers_time_and_players_over_udp`）；`cargo test -p mc-net` 全绿（40 二进制）；`cargo test -p mc-world` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net -p mc-world --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | `handle_ready` 两个独立 if（非 else-if）；源 :228-229 的 SetTime 为 `level->getTime()` 的 long→32 位截断；`AddPlayerPacket` 的 y 要减 `heightOffset`；空护甲槽 id 为 -1（非 0） |
| 后续 | PORT-NET-056：getAddPacketFromEntity 的 Mob/ItemEntity 加包或 onDisconnect 服务端清理 |
