---
id: PORT-NET-010
title: "ServerSideNetworkHandler 广播/监听器子集（M5 部分移植）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/src/lib.rs
depends_on: [PORT-NET-009]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

移植 `ServerSideNetworkHandler` 中不依赖 `Minecraft` / `ServerPlayer` / 实体工厂 / 容器菜单的部分：
`redistributePacket`、`displayGameMessage`、`tileChanged`、`tileEvent`、`levelEvent`、
`getPlayer`、`popPendingPlayer`、`onNewClient`（仅日志）、`allowIncomingConnections` 标志。

## 2. 行为规格

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| 构造 | - | - | `allow_incoming = false`；`pending_players` 空 | L1 |
| `allow_incoming_connections` | - | true/false | 仅置位 `allow_incoming`（源另有 `announceServer`，差异登记） | L1 |
| `redistribute_packet` | - | packet + from_player | `send_except(packet, from_player)`（源 `Send(..., fromPlayer, true)`） | L1 |
| `display_game_message` | - | 字符串 | 发 `MessagePacket` 给所有客户端（服务器 `raknetInstance->send` = 广播） | L1 |
| `tile_changed` | Level 有方块 | x/y/z | `UpdateBlockPacket(x, y, z, getTile, getData)` 广播所有 | L1 |
| `level_event` | - | source 玩家 owner 或 None + type/x/y/z/data | `LevelEventPacket`；排除 `source->owner`，无 source 时排除 `rakPeer->GetMyGUID()` | L1 |
| `tile_event` | - | x/y/z/b0/b1 | `TileEventPacket` 广播所有 | L1 |
| `get_player` | Level 有玩家 | guid | `level.entities` 中 `owner == source` 的玩家 | L1 |
| `pop_pending_player` | 待加入列表 | level 存在性 + guid | level 为 None → None 且不弹出；命中则移除并返回；未知 → None | L1 |
| `on_new_client` | - | guid | 无副作用（源仅日志） | L1 |

## 3. 源行为笔记

- 构造 `ServerSideNetworkHandler.cpp:24-31`：`allowIncomingConnections(false)`。
- `:43-52` `tileChanged`：`UpdateBlockPacket(x, y, z, level->getTile, level->getData)` →
  `rakPeer->Send(&bitStream, HIGH_PRIORITY, RELIABLE_ORDERED, 0, UNASSIGNED_SYSTEM_ADDRESS, true)`
  （广播所有）。UpdateBlockPacket 构造对 y/blockId/blockData 做 `& 0xff`。
- `:118-124` `redistributePacket`：`packet->write(&bitStream); rakPeer->Send(&bitStream,
  packet->priority, packet->reliability, 0, fromPlayer, true)`。
- `:126-135` `displayGameMessage`：`MessagePacket(message)` → `raknetInstance->send(packet)`
  （服务器分支 = `Send(..., UNASSIGNED, true)` = 广播所有）。
- `:137-140` `onNewClient`：仅 `LOGI`。
- `:662-670` `allowIncomingConnections`：`announceServer(username)` / `announceServer("")` + `_allowIncoming = doAllow`。
- `:672-687` `popPendingPlayer`：`!level` → NULL；否则找 `owner == source` 的待加入玩家，
  erase 并返回。
- `:689-693` `levelEvent`：`LevelEventPacket(type, x, y, z, data)` +
  `redistributePacket(&packet, source? source->owner : rakPeer->GetMyGUID())`。
- `:695-699` `tileEvent`：`TileEventPacket(x, y, z, b0, b1)` → `raknetInstance->send(packet)`。
- `:701-705` `getPlayer`：遍历 `level->players` 比较 `owner == source`。
- `packet/UpdateBlockPacket.h` 构造：`y = _y & 0xff; blockId = _blockId & 0xff; blockData = _blockData & 0xff`。

## 4. 映射设计

- `mc-net::server_handler`（新模块）：
  - `pub trait ServerPacketSink { fn send_all(&mut self, Packet); fn send_except(&mut self, Packet, u64); }`
    （源 `RakPeerInterface::Send(..., guid, broadcast)` / `IRakNetInstance::send` 的最小等价）；
  - `pub struct ServerSideNetworkHandler { allow_incoming, server_guid, pending_players }`；
  - 方法：`new/allow_incoming_connections/redistribute_packet/display_game_message/tile_changed/
    level_event/tile_event/get_player/pop_pending_player/on_new_client`。
- 差异：
  - `allowIncomingConnections` 的 `announceServer` 依赖传输层 `IRakNetInstance`，未移植（只置标志）；
  - `popPendingPlayer` 的 `level` 判空用 `Option<&Level>` 参数表达（源为成员指针）；
  - `entityAdded/entityRemoved/getAddPacketFromEntity` 与各 `handle(Login/Ready/MovePlayer/...)`、
    `onDisconnect` 的 `level->removeEntity(player)` 流程依赖服务端实体/菜单系统（未移植）
    → 留到后续卡；
  - 未实现 `NetEventCallback` 与 `LevelListener` trait 接线（需 `Minecraft` / 监听者注册）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 广播（all / except）语义与源 `Send(broadcast)` 对应
- [x] UpdateBlock / LevelEvent / TileEvent / Message 包字段与源构造成一致
- [x] `levelEvent` 的排除项：source owner 优先，否则 server guid
- [x] `get_player` / `pop_pending_player` 语义（含 level=None 守卫）
- [x] fmt / clippy / test 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-net --lib` **36/36**（server_handler 9 项） |
| 回归 | `mc-net` 7 个既有 golden 测试全绿 |
| 后续 | PORT-NET-011 传输层（需 ADR-002）/ 服务端其余 handler |
