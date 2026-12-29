---
id: PORT-NET-136
title: "ADR-002 阶段 4c 后续-19：Level 难度四态（Difficulty 枚举替代 difficulty_peaceful；客户端 NORMAL/EASY 语义）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/explosion.rs
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-NET-136.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-135]
equivalence: L1
estimate: 0.25d
---

## 0. 范围（用户剩余差异 3 的难度部分）

`Level` 仅以 `difficulty_peaceful: bool` 近似难度；源为 `Difficulty` 四态（PEACEFUL/EASY/NORMAL/HARD），
且 `Minecraft::tick` 每 tick 写入 `level->difficulty = options.difficulty; if (level->isClientSide) level->difficulty = Difficulty::EASY;`
（Minecraft.cpp:560-561）。

## 1. 目标

1. `mc-world::Level`：`difficulty_peaceful: bool` → `pub difficulty: Difficulty`（默认 `Difficulty::Normal`，Options 默认值）；
2. `Level` 繁殖条件：`spawn_enemies && difficulty != Peaceful`（源 `MobSpawner::tick(... _spawnEnemies && difficulty > PEACEFUL ...)` Level.cpp:191）；
3. `Explosion` 玩家伤害：使用 `level.difficulty`（源 `Player::hurt` 四态）；
4. `mc-client::Game::tick_local_controls`：每 tick 写入难度——`level.is_client_side` → `Difficulty::Easy`；否则 `Difficulty::Normal`
   （Rust `Game` 未持有 Options，单机取默认值；差异登记）；
5. 测试：`level_difficulty_follows_source_rules`（单机 tick 后 Normal；联机 StartGame+tick 后 Easy）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 单机难度 | `Game::new` → tick | `level.difficulty == Difficulty::Normal` | L1 |
| 2 | 联机客户端难度 | `Game::new_remote` + StartGame → tick | `level.difficulty == Difficulty::Easy` | L1 |
| 3 | 爆炸伤害键 | `Explosion` 对玩家 `hurt` | 直接使用 `level.difficulty` | L1 |
| 4 | 刷怪条件 | `Level::tick` 内 MobSpawner 调用 | `difficulty != Peaceful`（EASY/NORMAL/HARD 均刷怪） | L1 |

## 3. 源行为笔记

- `Difficulty.h`：PEACEFUL/EASY/NORMAL/HARD；
- `Minecraft::tick`（Minecraft.cpp:560-561）：`level->difficulty = options.difficulty; if (level->isClientSide) level->difficulty = Difficulty::EASY;`；
- `Level.cpp:191`：`MobSpawner::tick(this, _spawnEnemies && difficulty > Difficulty::PEACEFUL, ...)`；
- `Player::hurt`（Player.cpp:680-682）：`PEACEFUL → dmg=0; EASY → dmg/3+1; HARD → dmg*3/2; NORMAL → dmg`；
- `Options.cpp:12`：`difficulty = Difficulty::NORMAL`（默认）。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：字段 `pub difficulty: Difficulty`（`use crate::entity::mob::player::{Difficulty, Player}`）；构造 `Difficulty::Normal`；刷怪条件改比较；
- `crates/mc-world/src/explosion.rs`：去掉 bool→Difficulty 映射，直接用 `level.difficulty`（移除未用 Difficulty 导入）；
- `crates/mc-client/src/play.rs`：tick_local_controls 开头按 is_client_side 写难度；play.rs 刷怪条件改 `!= Peaceful`；测试 `level_difficulty_follows_source_rules`；
- 差异登记：
  1. 单机难度恒 `Normal`：`Game` 未持有 `Options`（options.difficulty 的手动切换/存档未接入）；联机客户端恒 `Easy`（与源同）；
  2. `Monster::tick` 的 PEACEFUL 移除（`monster_tick_peaceful_removal(difficulty_peaceful, is_client_side)`，仅调用点未接）仍以 bool 参数存在，未接入 Level 难度；
  3. `Player::aiStep` 的 peaceful 回血（`peaceful_regen`）与 `Player::hurt` 的难度四态由 Player 调用方传入，Rust 客户端本地玩家未接（既有差异）；
  4. `difficulty_peaceful` 字段移除属 mc-world 公共 API 变更（本卡范围）。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level.difficulty` 四态替代 bool；爆炸/刷怪按源使用；
- [x] 客户端 tick 按 is_client_side 写 Normal/Easy；测试覆盖；
- [x] 全工作区编译/测试、fmt/clippy、golden 校验通过；
- [x] 证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-19：Level 难度四态 |
| 实现 | `Level.difficulty: Difficulty`（默认 Normal）；`Explosion` 直接用 `level.difficulty`；`Game::tick_local_controls` 写 Normal（单机）/Easy（clientSide）；刷怪条件 `!= Peaceful` |
| 测试 | `mc-client --lib` **75/75**（+1 `level_difficulty_follows_source_rules`）；`cargo test -j 2 -p mc-client -p mc-world`、`cargo check --workspace --all-targets` 通过 |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy` 通过；`python tools/golden/verify.py` 通过 |
| 后续 | 用户剩余差异 3 的 prepareLevel/线程化 setLevel/存档 loadedPlayerTag；差异 4/5 |
