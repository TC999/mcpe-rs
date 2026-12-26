---
id: PORT-NET-105
title: "ADR-002 阶段 4b-2：ServerPlayer 生命周期（tick 的 _sentHealth/useItemDuration + take/hurtArmor/completeUsingItem/displayClientMessage/stopSleepInBed）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_player.rs
  - crates/mc-net/src/lib.rs
  - crates/mc-server/src/net_server.rs
  - crates/mc-server/tests/net_server_loopback.rs
  - docs/rewrite/tasks/PORT-NET-105.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-104, PORT-NET-099]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

移植源 `server/ServerPlayer.cpp`（138 行）的可观测子集，并把服务端玩家状态接入 `NetServer` 主循环：

- `ServerPlayer::tick`（`_sentHealth` 差分 → `SetHealthPacket` 单播、`useItemDuration--`）；
- `ServerPlayer::take`（`TakeItemEntityPacket` 广播）、`hurtArmor`（`HurtArmorPacket` 单播）、
  `completeUsingItem`（`EntityEventPacket(USE_ITEM_COMPLETE)` 单播）、`displayClientMessage`（`ChatPacket` 单播）、
  `stopSleepInBed`（`AnimatePacket(WAKE_UP)` 单播）；
- `NetServer` 维护 per-owner `ServerPlayer` 状态（`HashMap<u64, ServerPlayer>`），登录 Ready 进世界后每 tick 驱动，
  断开时清理。

源路径：
- `cpp/handheld/src/server/ServerPlayer.cpp`（:23-31 构造、:33-41 stopSleepInBed、:50-65 tick、:68-73 take、
  `:75-79 hurtArmor、:120-125 completeUsingItem、:128-132 displayClientMessage`）；
- `cpp/handheld/src/world/entity/player/Player.cpp:649-650`（`Player::take` 空实现）、`:193-195`（isSleepingLongEnough，4b-3 用）；
- `cpp/handheld/src/network/RakNetInstance.cpp:265-278`（`send(packet)` = 服务端广播）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 构造 | `ServerPlayer::new()` | `sent_health=-999`、`container_counter=0`（源 :23-31） | L1 |
| tick 首次 | 玩家 `health=20`、`sent_health=-999` | 单播 owner `SetHealth(20)`；`sent_health=20` | L1 |
| tick 不重复 | 同 health 再 tick | 无包 | L1 |
| tick 血量变化 | `health=15` | 单播 owner `SetHealth(15)`；`sent_health=15` | L1 |
| tick 使用中 | `use_item` 非空、`use_item_duration=32` | `use_item_duration=31`（源 `useItemDuration--`） | L1 |
| take | itemEntityId=7、玩家 entityId=3 | `send_all(TakeItemEntity{7,3})`（源 `raknetInstance->send` 广播） | L1 |
| hurtArmor | `dmg=8`、头盔存在 | `Player::hurt_armor(8)`（内部 `dmg/4=2` 扣甲）+ 单播 owner `HurtArmor(8)` | L1 |
| completeUsingItem | — | 单播 owner `EntityEvent(entityId, USE_ITEM_COMPLETE=9)` + `Player::complete_using_item` | L1 |
| displayClientMessage | `"Alice joined"` | 单播 owner `Chat("Alice joined")` | L1 |
| stopSleepInBed（睡眠中） | `is_sleeping=true` | 先单播 owner `Animate(WAKE_UP, entityId)`，再 `Player::stop_sleep_in_bed`（清睡眠） | L1 |
| stopSleepInBed（非睡眠） | `is_sleeping=false` | 不发 `Animate`；`Player::stop_sleep_in_bed` 早退 | L1 |
| NetServer 集成 | 登录 + Ready 后 tick | 客户端收到 `SetHealth(20)`；把服务端 `health` 改 12 再 tick → `SetHealth(12)` | L1 |
| 断开清理 | 连接超时 | `NetServer::server_players` 不含该 owner | L1 |

## 3. 源行为笔记

- `ServerPlayer` 构造：`super(level, minecraft->isCreativeMode())`、`_sentHealth(-999)`、`_containerCounter(0)`、`hasFakeInventory=true`、`footSize=0`（后两者 PORT-NET-061 已做）；
- `tick`：`super::tick()`（4b-3）；`if (!useItem.isNull()) useItemDuration--;`；`if (containerMenu) containerMenu->broadcastChanges();`；`if (health != _sentHealth) { _sentHealth = health; SetHealthPacket(health) 单播 owner; }`；
- `take`：`TakeItemEntityPacket packet(e->entityId, entityId); _mc->raknetInstance->send(packet);`（无目标 = 广播）；`super::take` 是空实现；
- `hurtArmor`：`super::hurtArmor(dmg)` → `HurtArmorPacket(dmg)` 单播 owner；
- `completeUsingItem`：`EntityEventPacket p(entityId, USE_ITEM_COMPLETE)` 单播 owner → `super::completeUsingItem()`；
- `displayClientMessage`：`ChatPacket package(messageId)` 单播 owner；
- `stopSleepInBed`：`if (isSleeping()) { AnimatePacket packet(AnimatePacket::WAKE_UP, this); send(owner, packet); } super::stopSleepInBed(...)`；
- `Player::take` 空实现；`Player::complete_using_item`（Rust）已存在（PORT-NET-079 子集）；`Player::hurt_armor`/`stop_sleep_in_bed` 已移植。

## 4. 映射设计

- `crates/mc-net/src/server_player.rs`（新）：`ServerPlayer { sent_health, container_counter }` + `new/tick/take/hurt_armor/complete_using_item/display_client_message/stop_sleep_in_bed`；所有发包走 `ServerPacketSink`（`send_to` 单播、`send_all` 广播）；
- `crates/mc-net/src/lib.rs`：`pub mod server_player;`；
- `crates/mc-server/src/net_server.rs`：新增 `pub server_players: HashMap<u64, ServerPlayer>`；`tick` 在 `run_events` 之后、`flush_outgoing` 之前调用 `tick_server_players()`：
  - `retain` 只保留 `level.entities` 中仍存在的 owner（断开清理）；
  - 对 `level.entities` 中 `owner != 0` 的玩家取/建状态并 `tick(player, &mut sink)`；
  - 顺序与源一致：`runEvents` → 实体/玩家 tick（ServerPlayer::tick）→ 发送；
- 测试：`server_player` 模块单测 8 项；`mc-server` 集成新增 `server_player_sent_health_tracks_health`；
- 容器方法（`openContainer`/`openFurnace`/`closeContainer`/`doCloseContainer`/`hasResource`/IContainerListener 4 项/`nextContainerCounter`/`setContainerMenu`）依赖未移植的 `ContainerMenu`/`FurnaceMenu` → 本卡登记差异，`container_counter` 字段已建模以便容器卡接入；
- `ServerPlayer::aiStep`（`updateAttackAnim` + `super::aiStep`）与 `Player::tick` 主体、`isSleepingLongEnough` 属 4b-3 服务端世界 tick。

差异登记：
1. `super::tick()`（Player/Mob tick 主体）未在本卡接入（4b-3 世界 tick）；
2. `containerMenu->broadcastChanges()` 与全部容器方法未移植（ContainerMenu/FurnaceMenu 不存在）；
3. `ChatPacket` 的 `isSystem` 源默认未初始化，Rust 用 `false`（既有差异，PORT-NET-066）；
4. `ServerPlayer` 状态以 `HashMap<owner, ServerPlayer>` 而非继承 `Player`（Rust 无继承）：`sent_health`/`container_counter` 按 owner 索引；
5. `take`/`hurtArmor`/`completeUsingItem`/`displayClientMessage` 的调用方（物品拾取、护甲伤害、物品完成、GUI joined 消息）尚未接线，本卡先提供与源逐行等价的方法并有单测；`take` 的广播语义按源 `raknetInstance->send(packet)`。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `ServerPlayer` 构造/tick（sent_health 差分 + useItemDuration）/take/hurtArmor/completeUsingItem/displayClientMessage/stopSleepInBed 与源等价；
- [x] `NetServer` 集成：Ready 后每 tick 驱动 + 断开清理；客户端收到 SetHealth 差分；
- [x] `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-server --all-targets --all-features -- -D warnings`、`cargo test -p mc-net -p mc-server`、`python tools/golden/verify.py` 全绿；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 4b-2：ServerPlayer 生命周期 |
| 新模块 | `mc-net::server_player`：`ServerPlayer { sent_health, container_counter }`（源 `_sentHealth`/`_containerCounter`）+ `new/tick/take/hurt_armor/complete_using_item/display_client_message/stop_sleep_in_bed`（发包经 `ServerPacketSink`） |
| 集成 | `NetServer.server_players: HashMap<u64, ServerPlayer>`；`tick` 顺序 `run_events` → `tick_server_players`（`level.entities` 中 `owner != 0`）→ `flush_outgoing`；断开时 `retain` 清理 |
| 行为 | tick：`use_item` 非空 → `use_item_duration--`；`health != sent_health` → 单播 owner `SetHealth`；take → 广播 `TakeItemEntity(item, player)`；hurtArmor → 扣甲 + 单播 `HurtArmor`；completeUsingItem → 单播 `EntityEvent(USE_ITEM_COMPLETE=9)`；displayClientMessage → 单播 `Chat`；stopSleepInBed（睡眠中）→ 先单播 `Animate(WAKE_UP)` 再清睡眠 |
| 测试 | `mc-net --lib` **292/292**（新增 `server_player` 8 项：构造默认、sent_health 差分/不重复/变化、useItemDuration、take 广播、hurtArmor 扣甲+包、EntityEvent、Chat、WAKE_UP）；`mc-server` 集成 `net_server_loopback` **9/9**（新增 `server_player_sent_health_tracks_health`：Ready 后单播 SetHealth(20)、health→12 再发；断开测试追加 `server_players` 清理断言）；`cargo test -j 2 -p mc-net -p mc-server` 全绿 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-net -p mc-server --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；`python tools/golden/verify.py` 通过（files=203, inputs=1） |
| 关键发现 | (1) 源 `ServerPlayer` 只在 Ready 进 `level.entities` 后才被 `Level::tickEntities` 调用 → 首次 `SetHealth` 在 Ready 后（pending 阶段不发），测试按此断言；(2) `Player::take` 是空实现（Player.cpp:649-650），`ServerPlayer::take` 只有广播；(3) `hurtArmor` 的包参数是原始 `dmg`（非 `dmg/4`），扣甲在 `Player::hurt_armor` 内；(4) `AnimatePacket(WAKE_UP, this)` 的 entityId 是玩家自身（源构造函数）；(5) 容器方法依赖 ContainerMenu/FurnaceMenu 未移植（差异）；(6) Rust 无继承，状态以 owner 为键的 HashMap 承载 |
| 后续 | PORT-NET-106：阶段 4b-3 服务端世界 tick（ServerLevel/CreatorLevel/chunkSource tick、Player::tick 主体、isSleepingLongEnough/awakenAllPlayers） |

