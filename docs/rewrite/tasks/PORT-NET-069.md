---
id: PORT-NET-069
title: "阶段 3 接线：客户端 LevelEvent 处理（ALL_PLAYERS_SLEEPING → Player::set_all_players_sleeping）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/player.rs
  - crates/mc-world/tests/golden_player.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-009, PORT-WORLD-036, PORT-NET-060]
equivalence: L1
estimate: 0.25d
---

## 1. 目标

ADR-002 阶段 3：`ClientSideNetworkHandler::handle(LevelEventPacket*)`（ClientSideNetworkHandler.cpp:437-445）：

- `if (!level) return;`；
- `if (packet->eventId == LevelEvent::ALL_PLAYERS_SLEEPING /* 9800 */) minecraft->player->setAllPlayersSleeping();`；
- `else minecraft->level->levelEvent(NULL, packet->eventId, packet->x, packet->y, packet->z, packet->data);`；
- `Player::setAllPlayersSleeping()`（Player.cpp:171-174）：`sleepCounter = 0; allPlayersSleeping = true;`。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| level 缺失 | `handle_level_event(None, local, pkt)` | 无动作（源 :438） | L1 |
| ALL_PLAYERS_SLEEPING(9800) 命中 | local_player_entity_id 对应玩家存在 | `sleep_counter = 0`；`all_players_sleeping = true`（源 Player.cpp:171-174） | L1 |
| local 缺失 / 未找到 | None 或不存在 | 无动作（源 `minecraft->player` 直接解引用为 UB；Rust 安全 no-op，差异登记） | L1 |
| 其它 eventId | 如 1000 | else 分支 `level->levelEvent`：Rust 无 listener 注册（headless 无监听者）→ 无动作（差异登记） | L1 |
| Player 构造默认值 | `Player::new` | `sleep_counter = 0`、`all_players_sleeping = false`（Player.cpp:35-40） | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_level_event` | 调 handler（level/local_player_entity_id 注入） | L1 |
| 端到端 | 登录后 server 单播 LevelEvent(9800) | client level 本机玩家 `sleep_counter=0`、`all_players_sleeping=true` | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(const RakNetGUID& source, LevelEventPacket* packet)`（:437-445）：
  `if (!level) return; if (packet->eventId == LevelEvent::ALL_PLAYERS_SLEEPING) minecraft->player->setAllPlayersSleeping(); else minecraft->level->levelEvent(NULL, eventId, x, y, z, data);`
- `LevelEvent::ALL_PLAYERS_SLEEPING = 9800`（LevelEvent.h:24）。
- `Player::setAllPlayersSleeping()`（Player.cpp:171-174）：`sleepCounter = 0; allPlayersSleeping = true;`；
  Player 构造 `sleepCounter(0)`、`allPlayersSleeping(false)`（:35-40）；字段 `short sleepCounter`（Player.h:188）、`bool allPlayersSleeping`（Player.h:195）。
- `Level::levelEvent(Player* source, int type, int x, int y, int z, int data)`（Level.cpp:968-972）：遍历 `_listeners` 回调 `listener->levelEvent(...)`。

## 4. 映射设计

- `crates/mc-world/src/entity/player.rs`：
  - `Player` 增 `pub sleep_counter: i16`、`pub all_players_sleeping: bool`（`Player::new` 初始化 0/false）；
  - `Player::set_all_players_sleeping(&mut self)`：`sleep_counter = 0; all_players_sleeping = true;`。
- `crates/mc-net/src/client_handler.rs`：
  - `pub const ALL_PLAYERS_SLEEPING: i32 = 9800;`（源 LevelEvent.h:24）；
  - `ClientSideNetworkHandler::handle_level_event(&mut self, level: Option<&mut Level>, local_player_entity_id: Option<i32>, packet: &LevelEventPacket)`：
    `level?` → `event_id == 9800` → 查找本机玩家并 `set_all_players_sleeping()`；否则 else 分支无动作；
  - `ClientNetworkCallback` 实现 `handle_level_event` 转发。
- 差异（登记）：
  - Rust Level 无 `LevelListener` 注册机制（headless 无监听者），else 分支等价空操作（源无 listener 时同样空循环）；
  - 源 `minecraft->player` 无空指针守卫（直接解引用），Rust 用 `local_player_entity_id` 查找，缺失时 no-op。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Player` 新字段默认值与 `set_all_players_sleeping` 行为
- [x] `handle_level_event` 覆盖 level 缺失 / local 缺失 / 9800 命中 / 其它 eventId
- [x] 适配器转发
- [x] 端到端：登录后 server 单播 LevelEvent(9800) → client 本机玩家睡眠标志
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 LevelEvent 处理 + Player::set_all_players_sleeping |
| 测试 | `mc-net --lib` **213/213**（新增 2：`level_event_all_players_sleeping_sets_local_player_flag`、`client_network_callback_forwards_level_event`）；`raknet_instance_handlers` **16/16**（新增 `client_level_event_all_players_sleeping_after_login`）；`mc-world` golden_player **19/19**（新增 `player_set_all_players_sleeping_resets_counter_and_sets_flag`）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net -p mc-world --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | `setAllPlayersSleeping` 将 `sleepCounter` 归零并置 `allPlayersSleeping = true`；`LEVEL_SLEEPING` 事件号 9800；其它 LevelEvent 走 `Level::levelEvent` 遍历 `_listeners`（Rust 无 listener → 空操作） |
| 后续 | PORT-NET-070：服务端 RemoveBlock 或客户端 EntityEvent |
