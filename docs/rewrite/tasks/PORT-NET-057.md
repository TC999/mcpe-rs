---
id: PORT-NET-057
title: "阶段 3 接线：ServerSideNetworkHandler::onDisconnect 清理（广播断开消息 + 移除玩家）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-010, PORT-NET-054, PORT-NET-055]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：`ServerSideNetworkHandler::onDisconnect(const RakNetGUID& guid)`
（ServerSideNetworkHandler.cpp:142-169）的清理流程 + `ServerNetworkCallback::on_disconnect` 转发：

- `if (!level) return;`；
- 遍历 `level->players` 找 `player->owner == guid`；命中后
  `displayGameMessage(player->name + " disconnected from the game")`（广播 `MessagePacket`）、
  `player->reallyRemoveIfPlayer = true`、`level->removeEntity(player)`（→ `player->remove()` 置 `removed`，
  `Util::remove(players, player)`），然后 `break`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `on_disconnect(None, guid, sink)` | 无消息、无副作用（源 :144） | L1 |
| 无匹配 owner | level 中无 owner==guid 玩家 | 无消息、玩家列表不变（源 :148-168 循环不命中） | L1 |
| 命中 | level 中 owner==guid 的玩家 | `send_all(Message("<name> disconnected from the game"))`（源 :154-156 → `displayGameMessage`）；`really_remove_if_player=true`、`removed=true`（源 :160-161）；从 `level.entities` 移除（源 `Util::remove(players, player)`）；`break` | L1 |
| 仅首个匹配 | 同 owner 多个 | 只处理第一个 | L1 |
| 重复调用 | 已移除后再调 | 无新消息 | L1 |
| chunk 实体段 | 玩家所在 chunk 存在 | 从 `chunk.entities` 移除该实体（源 :1367-1377 在下一 tickEntities 做；Rust 立即做，差异登记） | L1 |
| 适配器转发 | `ServerNetworkCallback::on_disconnect(guid)` | 调 `handler.on_disconnect(level, guid, sink)` | L1 |
| 端到端 | 服务器 + client B 握手；B 不再 ACK，服务端可靠包超时 | UdpRakPeer 产生 ID_CONNECTION_LOST(2002) → `run_events` → 适配器 `on_disconnect` → sink 收到 Message；level 中玩家被移除 | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::onDisconnect(const RakNetGUID& guid)`（ServerSideNetworkHandler.cpp:142-169）：
  - :144 `if (!level) return;`
  - :147-153 `const PlayerList& players = level->players; for (...) if (player->owner == guid)`
  - :154-156 `message = player->name; message += " disconnected from the game"; displayGameMessage(message);`
  - :160-161 `player->reallyRemoveIfPlayer = true; level->removeEntity(player);`
  - :166 `break;`
- `Level::removeEntity(Entity* e)`（Level.cpp:1067-1072）：`e->remove();`（Entity.cpp:424-426：`removed = true`）；
  `if (e->isPlayer() && e->reallyRemoveIfPlayer) Util::remove(players, (Player*)e);`
- `Level::tickEntities`（Level.cpp:1367-1377）：`removed && (!isPlayer || reallyRemoveIfPlayer)` 时
  `chunk->removeEntity(e)`（若 `inChunk && hasChunk`）、`entityIdLookup.erase`、`entities.erase`、`entityRemoved(e)`。
- `displayGameMessage`（:126-135）：`MessagePacket(message)` 经 `raknetInstance->send(packet)` 广播（服务器）。

## 4. 映射设计

- `crates/mc-net/src/server_handler.rs`：
  - `on_disconnect(&mut self, level: Option<&mut Level>, guid: u64, sink: &mut dyn ServerPacketSink)`；
    - `display_game_message` 已有（`send_all(Message)`）；
    - Rust `Level.entities` 即源 `players` 列表（PORT-WORLD-044 headless 子集），移除即 `Util::remove(players, player)`；
    - 置 `player.mob.entity.really_remove_if_player = true`、`removed = true`；
    - chunk 实体段：以玩家当前坐标 `(x as i32 >> 4, z as i32 >> 4)` 定位 chunk（与 `Level::add_player` 相同），
      `y_block(y)` 后 `chunk.entities.remove_entity(entity_id, yc)`；
  - `ServerNetworkCallback` 实现 `NetEventCallback::on_disconnect` 转发。
- 差异（登记）：
  - 源在下一 tickEntities 才做 chunk 实体段移除 / entityIdLookup / entities.erase / entityRemoved 监听；
    Rust Level 无统一 entities 列表与监听器，`entities` 即 players 列表；本卡在 on_disconnect 内立即移除 chunk 实体段，
    对应源下一 tick 的结果（时序差异）；
  - 源 `Util::remove(players, e)` 只移除 players 列表，`entities` 与 chunk 的最终清理在 tickEntities；
    Rust 无法区分两者，统一即时移除（后续 tickEntities 清理卡可统一）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `on_disconnect` 覆盖 level 缺失 / 无匹配 / 命中广播+移除+break / 重复调用
- [x] chunk 实体段移除
- [x] `ServerNetworkCallback::on_disconnect` 转发
- [x] 端到端：UDP 连接超时 → `run_events` → on_disconnect → 广播 Message、玩家移除
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：服务端 onDisconnect 清理 |
| 测试 | `mc-net --lib` **182/182**（新增 3：level 缺失/未知 owner、命中广播+移除+chunk、适配器转发）；`raknet_instance_handlers` **4/4**（新增 `connection_lost_triggers_server_disconnect_cleanup`：可靠包超时→ID_CONNECTION_LOST→on_disconnect→Message+移除）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | 源 onDisconnect 只从 `players` 列表移除（`Util::remove`），`entities`/chunk 在下一 tickEntities（:1367-1377）清理；Rust Level 无统一 entities 与 tick 清理，本卡即时移除 chunk 实体段（时序差异登记） |
| 后续 | PORT-NET-058：Level tickEntities 清理（entityIdLookup/entityRemoved）或客户端 on_disconnect 扩展 |
