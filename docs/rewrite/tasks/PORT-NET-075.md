---
id: PORT-NET-075
title: "阶段 3 接线：客户端 MovePlayer/MoveEntity 插值处理（getEntity + lerpTo + hasRot 回退）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - docs/rewrite/tasks/PORT-NET-075.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-007, PORT-NET-009, PORT-NET-064, PORT-NET-070]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：

- `ClientSideNetworkHandler::handle(MovePlayerPacket*)`（ClientSideNetworkHandler.cpp:375-386）：
  - `if (!level) return;`
  - `Entity* entity = level->getEntity(packet->entityId);`
  - `if (entity) entity->lerpTo(packet->x, packet->y, packet->z, packet->yRot, packet->xRot, 3);`
- `ClientSideNetworkHandler::handle(MoveEntityPacket*)`（:388-401）：
  - `if (!level) return;`
  - `Entity* entity = level->getEntity(packet->entityId);`
  - `if (entity) { float xRot = packet->hasRot ? packet->xRot : entity->xRot; float yRot = packet->hasRot ? packet->yRot : entity->yRot; entity->lerpTo(packet->x, packet->y, packet->z, yRot, xRot, 3); }`

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失（MovePlayer） | `handle_move_player(None, pkt)` | 无动作（源 :377-378） | L1 |
| level 缺失（MoveEntity） | `handle_move_entity(None, pkt)` | 无动作（源 :390-391） | L1 |
| MovePlayer 未命中 | entity_id 不存在 | 无动作（源 :381-385） | L1 |
| MovePlayer 命中玩家 | 玩家实体 | `lerp_to(x,y,z,y_rot,x_rot)`：位置 + 旋转采用包内值（steps 未使用） | L1 |
| MoveEntity 未命中 | entity_id 不存在 | 无动作（源 :394-400） | L1 |
| MoveEntity has_rot=false | 命中实体 | 位置更新；旋转保留目标当前 `x_rot/y_rot`（`packet.has_rot ? packet : entity`） | L1 |
| MoveEntity has_rot=true | 命中实体 | 位置 + 旋转均采用包内值 | L1 |
| 命中三类实体 | Player / Mob / ItemEntity | 经 `Level::get_entity_mut`（players→mobs→item_entities）统一查找并 lerp_to | L1 |
| 包转换 | `MoveEntityPacket_PosRot` 经 registry | 转基类 `MoveEntityPacket` 时 `has_rot=true` 进入 `handle_move_entity`（PORT-NET-007 现有） | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_move_player/handle_move_entity` | 调 handler（level 注入） | L1 |
| 端到端 | 登录后 server 单播 MovePlayer(id=50) / MoveEntity_PosRot(id=50) | client 实体位置/旋转更新 | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(MovePlayerPacket*)`（:375-386）：`Player` 包使用 `packet->yRot, packet->xRot`（注意实参顺序为 yRot 先、xRot 后）。
- `ClientSideNetworkHandler::handle(MoveEntityPacket*)`（:388-401）：`hasRot` 时用包内 `xRot/yRot`，否则用 `entity->xRot/yRot`；最终 `lerpTo(x, y, z, yRot, xRot, 3)`。
- `Entity::lerpTo(x, y, z, yRot, xRot, steps)`（Entity.cpp:764-768）：忽略 `steps`，仅 `setPos(x, y, z); setRot(yRot, xRot);`（Rust `Entity::lerp_to` 同语义，PORT-NET-064 已对拍）。
- `Level::getEntity(int entityId)`（Level.cpp:1032-1045，`entityIdLookup` 统一表）；Rust Level 分表存储 players / mobs / item_entities（PORT-NET-064 差异登记）。
- `MoveEntityPacket`（MoveEntityPacket.h:6-28）：基类 `read` 为空（源注释 PACKET_MOVEENTITY 未定义/未使用）；`MoveEntityPacket_PosRot`（:30-68）字段 entityId, x, y, z, yRot, xRot，`handle()` 继承基类按 `MoveEntityPacket*` 传给回调（hasRot=true 由基类字段默认/子类设置；Rust registry 构造 `has_rot: true`）。

## 4. 映射设计

- `crates/mc-net/src/client_handler.rs`：
  - `ClientSideNetworkHandler::handle_move_player(&mut self, level: Option<&mut Level>, packet: &MovePlayerPacket)`：`level?` → `level.get_entity_mut(packet.entity_id)?` → `entity.lerp_to(packet.x, packet.y, packet.z, packet.y_rot, packet.x_rot)`；
  - `ClientSideNetworkHandler::handle_move_entity(&mut self, level: Option<&mut Level>, packet: &MoveEntityPacket)`：`level?` → `get_entity_mut?` → `x_rot/y_rot = if packet.has_rot { 包内 } else { entity 当前 }` → `entity.lerp_to(x, y, z, y_rot, x_rot)`；
  - `ClientNetworkCallback` 实现 `NetEventCallback::handle_move_player` / `handle_move_entity` 转发（level 注入）。
- 差异（登记）：
  1. `lerpTo` 的 `steps` 参数源实现未使用 → Rust `lerp_to` 无该参数（PORT-NET-064 既有）；
  2. 源统一 `entityIdLookup`；Rust `get_entity_mut` 按 players → mobs → item_entities 查找（PORT-NET-064 既有）；
  3. 基类 `MoveEntityPacket` 线上 read 为空（源未定义/未使用）→ 网络仅 `MoveEntityPacket_PosRot` 进入（has_rot=true）；has_rot=false 分支以单测直接覆盖（无线上入口）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `handle_move_player` 覆盖 level 缺失 / 未命中 / 命中玩家 + 旋转顺序（yRot/xRot）
- [x] `handle_move_entity` 覆盖 level 缺失 / 未命中 / has_rot=true / has_rot=false
- [x] 命中 Player / Mob / ItemEntity 三类实体
- [x] `ClientNetworkCallback` 转发两个包
- [x] 端到端：登录后 server 单播 MovePlayer / MoveEntity_PosRot → client 实体更新
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异（登记）」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 MovePlayer / MoveEntity 插值处理 |
| 测试 | `mc-net --lib` **228/228**（新增 2：`handle_move_player_and_move_entity_lerp_known_entities`、`client_network_callback_forwards_move_packets`）；`raknet_instance_handlers` **22/22**（新增 `client_move_packets_update_entities_after_login`）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | `MoveEntity` 的 `hasRot=false` 必须保留目标实体当前 `y_rot/x_rot`（单测以 zombie 初始 5/6 验证）；`MovePlayer`（客户端）始终采用包内旋转且参数顺序 yRot 先于 xRot；`MoveEntityPacket_PosRot` 经 registry 转为基类且 `has_rot=true`；`lerpTo` 仅 `set_pos` + `set_rot`。 |
| 后续 | PORT-NET-076：客户端 Animate（含 WAKE_UP→stopSleepInBed 子集）或服务端 PlayerAction/Interact（待选） |