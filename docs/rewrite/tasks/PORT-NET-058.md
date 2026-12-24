---
id: PORT-NET-058
title: "阶段 3 接线：客户端 onDisconnect 清理（level.isClientSide=false + 移除其它玩家）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-009, PORT-NET-053, PORT-NET-057]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：`ClientSideNetworkHandler::onDisconnect`（ClientSideNetworkHandler.cpp:97-114）的清理流程 +
`ClientNetworkCallback::on_disconnect` 转发：

- `if (level) { level->isClientSide = false; for (i = players.size()-1; i >= 0; --i) { p = players[i];
  if (p != minecraft->player) { p->reallyRemoveIfPlayer = true; level->removeEntity(p); } } }`；
- `#ifndef STANDALONE_SERVER` 的 GUI `addMessage("Disconnected from server")`：GUI 未移植，差异登记。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `on_disconnect(None, local)` | 无副作用 | L1 |
| 非本机玩家清理 | level.is_client_side=true；players=[Me(50),Alex(51),Bob(52)]；local=Some(50) | `is_client_side=false`；仅 Me 保留；其它玩家 `really_remove_if_player`/`removed` 置位后从 entities 及 chunk 实体段移除 | L1 |
| 本机为 None（源 minecraft->player == NULL） | local=None | 清空所有玩家（逆向遍历安全）；chunk 实体段为空 | L1 |
| 逆序遍历 | 3 个以上玩家 | 全部非本机移除且不越界 | L1 |
| 适配器转发 | `ClientNetworkCallback.on_disconnect(1001)`（cb.level=Some） | `cb.disconnected=true`；调 handler.on_disconnect（level.is_client_side=false、清理） | L1 |
| 端到端 | client 与 server 握手，server 停止响应，client 可靠包超时 | client peer `ID_CONNECTION_LOST(1001)` → `run_events` → 适配器 on_disconnect → level 清理 + 本机保留 + is_client_side=false | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::onDisconnect(guid)`（ClientSideNetworkHandler.cpp:97-114）：
  - :100 `if (level)` → :102 `level->isClientSide = false;`
  - :103-109 逆序遍历 `level->players`，`p != minecraft->player` → `p->reallyRemoveIfPlayer = true; level->removeEntity(p);`
  - :112 GUI `addMessage("Disconnected from server")`（非 STANDALONE_SERVER）。
- `Level::removeEntity(Entity* e)`（Level.cpp:1067-1072）：`e->remove()`（removed=true）；
  `if (isPlayer && reallyRemoveIfPlayer) Util::remove(players, p)`。
- `Level::tickEntities`（:1367-1377）：chunk 实体段/entities/entityIdLookup 在下一 tick 清理。
- `RakNetInstance::runEvents`（RakNetInstance.cpp:200-203）：`ID_DISCONNECTION_NOTIFICATION`/`ID_CONNECTION_LOST` →
  `callback->onDisconnect(currentEvent->guid)`。

## 4. 映射设计

- `crates/mc-net/src/client_handler.rs`：
  - `ClientSideNetworkHandler::on_disconnect(&mut self, level: Option<&mut Level>, local_player_entity_id: Option<i32>)`：
    - `level.is_client_side = false`；
    - 逆序遍历 `level.entities`（源 players 列表），`Some(entity_id) != local_player_entity_id` →
      `really_remove_if_player = true`、`removed = true`、`level.entities.remove(i)`、chunk 实体段移除（与 PORT-NET-057 一致，源下一 tick 的差异）；
  - `ClientNetworkCallback` 增字段 `pub level: Option<&'a mut Level>`、`pub local_player_entity_id: Option<i32>`，
    `new` 默认 `None`；`NetEventCallback::on_disconnect` → `disconnected = true` + `handler.on_disconnect(level, local_player_entity_id)`。
- 差异（登记）：
  - GUI `addMessage("Disconnected from server")` 未移植（仅记录于后续 GUI 卡）；
  - `minecraft->player` 指针比较以 `local_player_entity_id` 表达（`None` = NULL，等价于移除所有玩家）；
  - chunk 实体段即时移除（源在下一 tickEntities，同 PORT-NET-057）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `on_disconnect` 覆盖 level 缺失 / 本机保留 / 非本机移除 / local=None / 逆序
- [x] 适配器转发并置 `disconnected`
- [x] 端到端：client 连接丢失 → run_events → on_disconnect 清理
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 onDisconnect 清理 |
| 测试 | `mc-net --lib` **184/184**（新增 2：`client_on_disconnect_requires_level_and_keeps_local_player`、`client_network_callback_forwards_on_disconnect_and_clears_players`）；`raknet_instance_handlers` **5/5**（新增 `client_connection_lost_clears_remote_players_and_flags`：client 可靠包超时 → ID_CONNECTION_LOST(1001) → on_disconnect 清理）；`cargo test -p mc-net` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | 源 onDisconnect 逆序遍历 players，p != minecraft->player 才移除；`minecraft->player` 以 `local_player_entity_id` 表达（None 时全移除）；chunk 实体段源在下一次 tickEntities 清理（Rust 即时，同 057） |
| 后续 | PORT-NET-059：客户端其余包处理（SetTime/HurtArmor 等）或服务端 handle_login Success 分支（ServerPlayer/pending/StartGame） |
