---
id: PORT-NET-061
title: "阶段 3 接线：服务端 handle_login Success 分支（ServerPlayer/pending/StartGame）+ GameMode::init_abilities + Level seed/generator_version（M5，L1 集成测试）"
status: review
owner: ai
owned_paths:
  - crates/mc-net/src/server_handler.rs
  - crates/mc-net/tests/raknet_instance_handlers.rs
  - crates/mc-world/src/game_mode.rs
  - crates/mc-world/src/level_data.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/tests/golden_level.rs
depends_on: [PORT-NET-010, PORT-NET-054, PORT-WORLD-036, PORT-WORLD-037, PORT-NET-060]
equivalence: L1
estimate: 0.75d
---

## 1. 目标

ADR-002 阶段 3：补全 `ServerSideNetworkHandler::handle(LoginPacket*)` 的 Success 分支
（ServerSideNetworkHandler.cpp:194-231），并补齐其依赖：

- `new ServerPlayer(minecraft, level)`（ServerPlayer.cpp:23-31）：`hasFakeInventory=true; footSize=0;` +
  `Player` 构造（spawnPos = `level->getSharedSpawnPos()`）；
- `minecraft->gameMode->initAbilities(newPlayer->abilities)`（SurvivalMode.cpp:83-88 / CreativeMode.cpp:51-55）；
- `owner = source`、`name = clientName`、`_pendingPlayers.push_back(newPlayer)`；
- 抬升循环 `while (y > 0) { setPos(x,y,z); if (level->getCubes(newPlayer, bb).size() == 0) break; y += 1; }`（:205-209）；
- `moveTo(x, y - heightOffset, z, yRot, xRot)`（:210）；
- 单播 `StartGamePacket(level->getSeed(), generatorVersion, gameType, entityId, x, y - heightOffset, z)`（:212-230）。

## 2. 行为规格

| 用例 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|
| 版本失败 | 现 LoginStatus 失败分支 | 不创建 pending、不发送 StartGame（仅 LoginStatus） | L1 |
| 成功：LoginStatus | 有效版本 + allow_incoming | `sink.send_to(source, LoginStatus(SUCCESS))` 后追加 `StartGame` 单播 | L1 |
| ServerPlayer 构造 | 成功 | `pending_players` 增 1：owner=source、name=client_name、`inventory.fake_inventory=true`、`foot_size=0`；位置基于 `level.shared_spawn_pos()`（Player::new 的 +0.5/+1/+0.5） | L1 |
| abilities（生存） | is_creative=false | flying/mayfly/instabuild/invulnerable 全 false（源 SurvivalMode.cpp:83-88） | L1 |
| abilities（创造） | is_creative=true | mayfly/instabuild/invulnerable=true，flying 不被触碰（false）（源 CreativeMode.cpp:51-55） | L1 |
| 抬升循环 | spawn 处有实心方块（如 (128,64,128) stone） | y 65→66→67，到 bb 不再碰撞时停止；空区块直接 break（y 不变）（源 :205-209） | L1 |
| moveTo | 抬升后 | `entity.y = y_pre - heightOffset`（1.62）；x/z/yRot/xRot 保持（源 :210） | L1 |
| StartGamePacket | 成功 | `level_seed = level.seed as i32`、`level_generator_version = level.generator_version`、`game_type = 1(生存)/2(创造)`、`entity_id = 新玩家 entity_id`、`x`、`y = entity.y - heightOffset`（moveTo 之后再次减 heightOffset，源缺陷锁定）、`z`；单播给 source | L1 |
| Level 新字段 | `Level::new()` | `seed = 0`、`generator_version = GENERATOR_VERSION(0)` | L1 |
| GameType 枚举值 | `GameType::as_int()` | Default=0、Survival=1、Creative=2 | L1 |
| 端到端 | 握手 + 登录（ServerNetworkCallback is_creative=false） | 客户端收到 `StartGamePacket` 且字段与 server pending 玩家一致；`pending_players` 含 owner=2002 的 Steve | L1 |

## 3. 源行为笔记

- `ServerSideNetworkHandler::handle(LoginPacket*)`（:194-231）：
  ```
  Player* newPlayer = new ServerPlayer(minecraft, level);
  minecraft->gameMode->initAbilities(newPlayer->abilities);
  newPlayer->owner = source; newPlayer->name = packet->clientName.C_String();
  _pendingPlayers.push_back(newPlayer);
  while (newPlayer->y > 0) {
      newPlayer->setPos(newPlayer->x, newPlayer->y, newPlayer->z);
      if (level->getCubes(newPlayer, newPlayer->bb).size() == 0) break;
      newPlayer->y += 1;
  }
  newPlayer->moveTo(newPlayer->x, newPlayer->y - newPlayer->heightOffset, newPlayer->z, newPlayer->yRot, newPlayer->xRot);
  int gameType = minecraft->isCreativeMode() ? GameType::Creative : GameType::Survival;
  StartGamePacket(level->getSeed(), level->getLevelData()->getGeneratorVersion(), gameType,
      newPlayer->entityId, newPlayer->x, newPlayer->y - newPlayer->heightOffset, newPlayer->z).write(&bitStream);
  rakPeer->Send(..., source, false);
  ```
- `ServerPlayer::ServerPlayer`（ServerPlayer.cpp:23-31）：`super(level, minecraft->isCreativeMode())`（Player 构造用 level->getSharedSpawnPos）、
  `hasFakeInventory = true; footSize = 0; _sentHealth = -999; _containerCounter = 0;`。
- `Player::Player`（Player.cpp:27-67）：`moveTo(spawnPos.x+0.5, spawnPos.y+1, spawnPos.z+0.5, 0, 0)`、`health = MAX_HEALTH`、`flameTime = 20`、`heightOffset = 1.62`。
- `SurvivalMode::initAbilities`（SurvivalMode.cpp:83-88）/`CreativeMode::initAbilities`（CreativeMode.cpp:51-55）。
- `Mob::Mob`（Mob.cpp:82）：`yRot = (float)(Mth::random() * PI * 2)`（全局随机）。
- `Level::getSeed()`（Level.cpp:2027-2029）→ `levelData.getSeed()`；`getGeneratorVersion()` 来自 LevelData。
- `GameType` int：Default=0、Survival=1、Creative=2（LevelData.cpp / GameType.h）。
- `Entity::moveTo`（Entity.cpp:597-605）设置 x/y/z/rot 并 `setPos`。

## 4. 映射设计

- `crates/mc-world/src/game_mode.rs`：`GameMode::init_abilities(&self, abilities: &mut Abilities)`（creative 三 true；survival 四 false）。
- `crates/mc-world/src/level_data.rs`：`GameType::as_int(self)`；`LevelData::game_type_int` 改为委托。
- `crates/mc-world/src/level.rs`：`Level` 增 `pub seed: i64`（默认 0）、`pub generator_version: i32`（默认 `GENERATOR_VERSION`）。
- `crates/mc-net/src/server_handler.rs`：
  - `handle_login(&mut self, level: Option<&Level>, source, packet, sink, is_creative: bool, random: &mut Random)`：
    Success 分支按源 :194-231 构造 `Player`（`Player::new(&level.counter, random, is_creative, level.shared_spawn_pos())`）、
    `inventory.fake_inventory = true`、`foot_size = 0`、`GameMode{creative:is_creative}.init_abilities`、owner/name、
    抬升循环（`travel_support::cubes_at(level, &bb)`，空则 break 否则 `entity.y += 1.0`）、`move_to(x, y - height_offset, ...)`、
    `pending_players.push`、单播 `StartGamePacket`；
  - `ServerNetworkCallback` 增字段 `pub is_creative: bool`（默认 false）与 `pub login_random: Random`（默认 `Random::new(0)`），
    `handle_login` 透传；
  - 差异：`Mth::random()` 全局随机改为回调注入的 `login_random`；`_sentHealth` / `_containerCounter` 未移植（ServerPlayer 专属字段）；
    `setPos` 使用 Rust `Entity::set_pos`（同源语义）；Loop 先于 pending 入列次序等价（无中间发包）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `GameMode::init_abilities` 与 `GameType::as_int` 覆盖生存/创造
- [x] `Level.seed` / `generator_version` 默认值
- [x] `handle_login` Success：pending player 字段、abilities、抬升循环、moveTo、StartGame 字段与顺序
- [x] 版本失败不产生 pending / StartGame
- [x] 端到端：登录后客户端收到 StartGame 且与 pending 玩家一致；055 Ready 流程改用真实 pending
- [x] fmt / clippy / test / verify 全绿

## 6. 差异记录

见 §4「差异」。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | ADR-002 阶段 3：handle_login Success 分支（ServerPlayer/pending/StartGame） |
| 测试 | `mc-net --lib` **193/193**（新增 3：success pending+StartGame / creative abilities+game_type / 实心方块抬升；更新前置测试与版本矩阵的 StartGame+pending 断言）；`raknet_instance_handlers` **8/8**（新增 `login_success_sends_start_game_and_pends_player`；055 流程改用登录 Success 真实 pending）；`mc-world` golden_level **21/21**（新增 `game_mode_init_abilities_survival_and_creative`、`level_seed_and_generator_version_defaults`）；`cargo test -p mc-net`、`cargo test -p mc-world` 全绿 |
| 构建 | `cargo fmt --all -- --check` 通过；`cargo clippy -p mc-net -p mc-world --all-targets --all-features -- -D warnings` 通过 |
| golden | 无新增；既有 34 个 golden 二进制全绿，verify files=203 |
| 关键发现 | 源 :226 StartGame 的 y 是 moveTo 之后再次 `y - heightOffset`（双重减 1.62，按源锁定）；抬升循环对空区块直接 break；CreativeMode::initAbilities 不触碰 flying（只设 mayfly/instabuild/invulnerable） |
| 后续 | PORT-NET-062：StartGame 客户端处理或客户端其余包（Message/LevelEvent 等） |
