---
id: PORT-NET-060
title: "阶段 3 接线：客户端 SetSpawnPosition 包处理 + Level inRange/getSharedSpawnPos/setSpawnPos（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_level.rs
  - crates/mc-net/src/client_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
depends_on: [PORT-NET-009, PORT-WORLD-044, PORT-NET-059]
equivalence: L1
estimate: 0.5d
---

## 1. 目标

ADR-002 阶段 3：`ClientSideNetworkHandler::handle(SetSpawnPositionPacket*)`（ClientSideNetworkHandler.cpp:796-802）
及所需 Level API：

- `if (!level || !minecraft || !minecraft->player) return;`；
- `if (!level->inRange(packet->x, packet->y, packet->z)) return;`（Level.cpp:2224-2227）；
- `minecraft->player->setRespawnPosition(Pos(x, y, z));`；
- `level->getLevelData()->setSpawn(x, y, z);`（LevelData.cpp:304-309；`Level::getSharedSpawnPos` :2035-2037 / `setSpawnPos` :2039-2041）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| `in_range` | x∈[0,256), y∈[0,128), z∈[0,256) | true；边界 (0,0,0)/(255,127,255) true；(256,0,0)/(0,128,0)/(0,0,-1) false（源 :2224-2227） | L1 |
| `shared_spawn_pos` 默认 | `Level::new()` | (128, 64, 128)（与 `LevelData::new` 默认 x/y/zSpawn 一致） | L1 |
| `set_spawn_pos` | (10, 70, 20) | 三字段写入；`shared_spawn_pos()` 返回该值 | L1 |
| SetSpawnPosition 前置 | level=None / local=None / local 不在 level.entities | 无动作（源 :797 `!level || !minecraft || !minecraft->player`） | L1 |
| SetSpawnPosition 越界 | x=-1 / y=200（u8≥128）/ z=256 | 无动作（源 :798 inRange 失败）；respawn 与 level spawn 不变 | L1 |
| SetSpawnPosition 命中 | (10, 70, 20), local=Some(50) | `player.set_respawn_position((10,70,20))`（has_respawn_position=true）；`level.set_spawn_pos(10,70,20)` | L1 |
| SetSpawnPosition y=0 | (0, 0, 0) | 合法（inRange true）；`set_respawn_position`：`has_respawn_position = y >= 0` → true（Player.cpp:781-789） | L1 |
| 适配器转发 | `ClientNetworkCallback::handle_set_spawn_position` | 调 handler 方法（level/local_player_entity_id 注入） | L1 |
| 端到端 | 登录后 server 单播 SetSpawnPosition | client 玩家 respawn 与 level spawn 更新；越界包不生效 | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(SetSpawnPositionPacket*)`（ClientSideNetworkHandler.cpp:796-802）：
  ```
  if (!level || !minecraft || !minecraft->player) return;
  if (!level->inRange(packet->x, packet->y, packet->z)) return;
  minecraft->player->setRespawnPosition(Pos(packet->x, packet->y, packet->z));
  level->getLevelData()->setSpawn(packet->x, packet->y, packet->z);
  ```
- `SetSpawnPositionPacket`（SetSpawnPositionPacket.h:9-44）：`int x, z; unsigned char y`；线上顺序 x, z, y。
- `Level::inRange`（Level.cpp:2224-2227）：`x >= 0 && x < LEVEL_WIDTH && y >= 0 && y < LEVEL_HEIGHT && z >= 0 && z < LEVEL_DEPTH`；
  `LEVEL_WIDTH = CHUNK_CACHE_WIDTH * CHUNK_WIDTH = 256`、`LEVEL_HEIGHT = 128`、`LEVEL_DEPTH = 256`（LevelConstants.h:5-12）。
- `Level::getSharedSpawnPos`（:2035-2037）：`Pos(levelData.getXSpawn(), getYSpawn(), getZSpawn())`；
  `Level::setSpawnPos`（:2039-2041）→ `levelData.setSpawn(x, y, z)`（LevelData.cpp:304-309 直赋）。
- `LevelData::LevelData` 默认 spawn（LevelData.cpp:3-20）：xSpawn=128、ySpawn=64、zSpawn=128。
- `Player::setRespawnPosition`（Player.cpp:777-789）：`hasRespawnPosition = y >= 0`；`respawnPos = Pos`。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：
  - `Level` 增 `pub spawn_x: i32, pub spawn_y: i32, pub spawn_z: i32`（镜像源 `levelData` 的 spawn 字段；
    `Level::new` 初始化 128/64/128，与 `LevelData::new` 默认一致）；
  - `pub fn in_range(&self, x: i32, y: i32, z: i32) -> bool`；
  - `pub fn shared_spawn_pos(&self) -> (i32, i32, i32)`；
  - `pub fn set_spawn_pos(&mut self, x: i32, y: i32, z: i32)`。
- `crates/mc-net/src/client_handler.rs`：
  - `handle_set_spawn_position(&mut self, level: Option<&mut Level>, local_player_entity_id: Option<i32>, packet: &SetSpawnPositionPacket)`：
    `local_player_entity_id?`、`in_range` 检查后 `player.set_respawn_position` + `level.set_spawn_pos`；
  - `ClientNetworkCallback` 实现 `handle_set_spawn_position` 转发。
- 差异（登记）：
  - 源 spawn 存于 `level.levelData`（LevelData 结构）；Rust `Level` 以 `spawn_x/y/z` 字段镜像
    （与既有 `Level.time` / `spawn_mobs` 同模式）；`LevelData` 独立结构仍用于 NBT 存档；
  - `minecraft` 指针与 `minecraft->player` 以 `local_player_entity_id` 表达（None 或未找到 → 无动作）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level::in_range` / `shared_spawn_pos` / `set_spawn_pos` 覆盖边界
- [x] `handle_set_spawn_position` 覆盖前置 / 越界 / 命中 / y=0
- [x] `ClientNetworkCallback` 转发
- [x] 端到端：登录后 server 单播 SetSpawnPosition → respawn 与 level spawn 更新
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：客户端 SetSpawnPosition + Level spawn/inRange |
| 测试 | `mc-net --lib` **190/190**（新增 2：set_spawn_position 前置/越界/命中/y=0、适配器转发）；`raknet_instance_handlers` **7/7**（新增 `client_set_spawn_position_after_login`：登录后越界包不生效、合法包更新 spawn+respawn）；`mc-world` golden_level **19/19**（新增 `level_in_range_boundaries`、`level_shared_spawn_pos_default_and_set`）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net -p mc-world --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | `Level::inRange` 用 `LEVEL_WIDTH=256 / LEVEL_HEIGHT=128 / LEVEL_DEPTH=256`；`SetSpawnPositionPacket.y` 为 u8（线上顺序 x,z,y）；`Player::setRespawnPosition` 的 `hasRespawnPosition = y >= 0`（y=0 为 true） |
| 后续 | PORT-NET-061：服务端 handle_login Success 分支（ServerPlayer/pending/StartGame） |
