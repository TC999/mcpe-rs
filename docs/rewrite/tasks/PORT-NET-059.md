---
id: PORT-NET-059
title: "阶段 3 接线：客户端 SetTime/HurtArmor/SetHealth 包处理 + Player::hurt_to（LocalPlayer 子集）（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - crates/mc-world/src/entity/player.rs
  - crates/mc-world/tests/golden_player.rs
depends_on: [PORT-NET-009, PORT-WORLD-036, PORT-NET-058]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：客户端三个最小包处理并接入 `ClientNetworkCallback`：

- `handle(SetTimePacket*)`（ClientSideNetworkHandler.cpp:179-186）：`if (!level) return; level->setTime(packet->time);`
  （`Level::setTime` Level.cpp:2023-2025 → `LevelData::setTime` LevelData.cpp:279-282 直接赋值）；
- `handle(HurtArmorPacket*)`（:804-810）：`if (!level || !minecraft->player) return; minecraft->player->hurtArmor(packet->dmg);`；
- `handle(SetHealthPacket*)`（:788-794）：`if (!level || !minecraft->player) return; minecraft->player->hurtTo(packet->health);`
  —— `hurtTo` 在 `LocalPlayer.cpp:334-350`（Rust 尚无 LocalPlayer，以 `Player::hurt_to` 承接，差异登记）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| SetTime | level=None | level.time 不变（源 :181） | L1 |
| SetTime | level=Some, time=4321 | `level.time == 4321`（源 LevelData::setTime 直赋；i32→i64） | L1 |
| HurtArmor 前置 | level=None 或 local=None 或 local 不在 level.entities | 无变化（源 :805-807 `!level || !minecraft->player`） | L1 |
| HurtArmor | local 有护甲 | 调 `Player::hurt_armor(dmg as i32)`：每件护甲 `hurt(max(1,dmg/4))`，count==0 置空（源 Player.cpp:889-902） | L1 |
| HurtArmor 无护甲 | local 无护甲 | 无副作用 | L1 |
| SetHealth 前置 | 同 HurtArmor 前置 | 无变化（源 :790-792） | L1 |
| SetHealth 回血/不变 | health=10, new=15（dmg=-5<=0） | health=15；其它字段不变（源 hurtTo `if (dmg <= 0) this->health = newHealth;`） | L1 |
| SetHealth 受伤 | health=20, new=5（dmg=15） | `last_hurt=15`、`last_health=20`、`invulnerable_time=invulnerable_duration`、`bypass_armor=true` → `actually_hurt(15)`（跳护甲减伤，health=5）→ `bypass_armor=false`、`hurt_time=hurt_duration=10`（源 LocalPlayer.cpp:334-350） | L1 |
| 适配器转发 | `ClientNetworkCallback` 收到 SetTime/HurtArmor/SetHealth | 调 handler 对应方法（level / local_player_entity_id 注入） | L1 |
| 端到端 | 登录后 server 单播三包给 client | client `level.time` 更新、护甲耐久下降、health 更新（非状态包需 is_logged_in 放行） | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(SetTimePacket*)`（ClientSideNetworkHandler.cpp:179-186）：
  `if (!level) return; LOGI(...); level->setTime(packet->time);`
- `Level::setTime(long time)`（Level.cpp:2023-2025）：`this->levelData.setTime(time);`；
  `LevelData::setTime(long time)`（LevelData.cpp:279-282）：`this->time = time;`。
- `ClientSideNetworkHandler::handle(HurtArmorPacket*)`（:804-810）：`if (!level || !minecraft->player) return; minecraft->player->hurtArmor(packet->dmg);`
- `ClientSideNetworkHandler::handle(SetHealthPacket*)`（:788-794）：`if (!level || !minecraft->player) return; minecraft->player->hurtTo(packet->health);`
- `LocalPlayer::hurtTo(int newHealth)`（LocalPlayer.cpp:334-350）：
  ```
  int dmg = health - newHealth;
  if (dmg <= 0) { this->health = newHealth; }
  else {
      lastHurt = dmg; lastHealth = health; invulnerableTime = invulnerableDuration;
      minecraft->player->bypassArmor = true; actuallyHurt(dmg); minecraft->player->bypassArmor = false;
      hurtTime = hurtDuration = 10;
  }
  ```
  `LocalPlayer::actuallyHurt`（:352-361）：GUI `closeOnPlayerHurt` 关屏分支后 `super::actuallyHurt(dmg)`（Mob::actuallyHurt）。
- `Player::hurtArmor(int dmg)`（Player.cpp:889-902）：`dmg = Mth::Max(1, dmg / 4)`；遍历 `isArmorItem` 的护甲 `hurt(dmg)`，`count==0 → setNull`。
- `ServerSideNetworkHandler` / `ClientSideNetworkHandler` 包派发路径见 `NetEventCallback::handle_set_time/handle_hurt_armor/handle_set_health`（PORT-NET-008）。

## 4. 映射设计

- `crates/mc-net/src/client_handler.rs`：
  - `ClientSideNetworkHandler::handle_set_time(&mut self, level: Option<&mut Level>, packet: &SetTimePacket)`：
    `if let Some(level) = level { level.time = packet.time as i64; }`；
  - `handle_hurt_armor(&mut self, level: Option<&mut Level>, local_player_entity_id: Option<i32>, packet: &HurtArmorPacket)`：
    在 `level.entities` 查找 `entity_id == local_player_entity_id` 的玩家 → `hurt_armor(packet.dmg as i32)`；
  - `handle_set_health(&mut self, level: Option<&mut Level>, local_player_entity_id: Option<i32>, packet: &SetHealthPacket)`：
    同上查找 → `hurt_to(packet.health)`；
  - `ClientNetworkCallback` 实现 `handle_set_time` / `handle_hurt_armor` / `handle_set_health` 转发（`level` / `local_player_entity_id` 字段）。
- `crates/mc-world/src/entity/player.rs`：`Player::hurt_to(&mut self, new_health: i32)`（源 LocalPlayer::hurtTo 逻辑；
  `Mob::actually_hurt` 在 `bypass_armor=true` 时不做护甲减伤，与源 `Mob::actuallyHurt` 等价）。
- 差异（登记）：
  - `LocalPlayer::hurtTo` 暂以 `Player` 方法承接（Rust 尚无 LocalPlayer 类型）；
  - `LocalPlayer::actuallyHurt` 的 `minecraft->screen->closeOnPlayerHurt()` GUI 关屏分支未移植；
  - `minecraft->player` 以 `local_player_entity_id` 在 `level.entities` 中查找表达（`None` 或未找到 → 无动作）；
  - 日志输出不建模。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `handle_set_time` / `handle_hurt_armor` / `handle_set_health` 覆盖前置检查与效果
- [x] `Player::hurt_to` 覆盖回血与受伤分支（含 bypass_armor 字段开关与 hurt_time/hurt_duration=10）
- [x] `ClientNetworkCallback` 转发三包
- [x] 端到端：登录后 server 单播 SetTime/HurtArmor/SetHealth → client 状态变更
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 SetTime/HurtArmor/SetHealth + Player::hurt_to |
| 测试 | `mc-net --lib` **188/188**（新增 4：set_time / hurt_armor 前置+效果 / set_health 前置+hurt_to / 适配器三包转发）；`raknet_instance_handlers` **6/6**（新增 `client_applies_time_armor_health_packets_after_login`）；`mc-world` golden_player **18/18**（新增 `hurt_to_matches_local_player`）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net -p mc-world --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | `LocalPlayer::hurtTo` 受伤分支通过 `bypassArmor=true` 走 `actuallyHurt` 跳过护甲吸收（LocalPlayer.cpp:344-346）；`hurtArmor(dmg)` 取 `max(1, dmg/4)`；SetHealth 包 health 为 i8 符号扩展 |
| 后续 | PORT-NET-060：SetSpawnPosition（inRange/LevelData spawn）或服务端 handle_login Success 分支 |
