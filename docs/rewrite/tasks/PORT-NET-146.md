---
id: PORT-NET-146
title: "ADR-002 阶段 4c 后续-29：网络层子块级脏标记、粒子 mth 随机源独立写回、Explode 粒子（listener 分发）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/multiplayer.rs
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/particle.rs
  - crates/mc-client/src/particle_engine.rs
  - docs/rewrite/tasks/PORT-NET-146.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-145]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-145 §4 登记的剩余差异）

1. 网络层 `ClientState.dirty_chunks` 列级 → 16³ 子块级（`UpdateBlock/Explode` 源 `tileChanged` ±1；`ChunkData` 3×3 邻域整列 8 子块）；
2. 粒子 `mth`（源 `Mth::_rand`）随机不写回 → 独立 `Game.random_mth` 字段并写回；
3. 客户端 listener 的 `explode` 粒子（`ParticleKind::Explode` + 构造 + tick + 分发）。

## 1. 目标

1. `ClientState.dirty_chunks: Vec<(i32,i32,i32)>`；`mark_section_dirty`（去重）；`mark_column_dirty(cx,cz)`（8 个 y 子块）；
   `mark_block_dirty(x,y,z)` 改用 `crate::play::dirty_sections_for_tile_change`（源 `setDirty(x-1,y-1,z-1, x+1,y+1,z+1)`，含 y 环绕）；
   - `handle_chunk_data`：3×3 邻域 `mark_column_dirty`（源 `setTilesDirty(x0..x1, y0..y1, z0..z1)` 覆盖整列高度）；
   - `handle_update_block`（已加载）/`handle_explode`（中心 + `to_blow`）：`mark_block_dirty(x,y,z)` 子块 ±1；
   - `Game::tick_network`：session 脏队列直接并入 `remote_dirty_chunks`（不再列→8 子块展开）；
2. `Game.random_mth: Random`（源 `Mth::_rand`）：
   - `from_level` 以 `Random::new(seed)` 初始化；占位构造以 `Random::new(0)` 初始化；
   - `spawn_destroy_particles` / `tick_local_controls` 粒子推进 / `drain_client_effects`：`mth = self.random_mth.clone()`，末尾写回 `self.random = shared; self.random_mth = mth;`；
3. `ParticleKind::Explode`；`Particle::explode(x,y,z,xa,ya,za,shared,mth)`（源 ExplodeParticle.h:15-29）；
   `particle_engine::tick_explode`（:31-48：age/tex、`yd += 0.004`、move、×0.90、地面 ×0.7）；`tick_one` 分派；
   客户端 `drain_client_effects` 名称分派新增 `"explode"`；
4. 测试：`listener_dispatches_explode_particle`（add_particle("explode") → drain → M 1 T 0）；既有 91 项全部通过。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | ChunkData 脏列展开 | chunk (0,0)/(15,15)（3×3 邻域） | 每列 8 子块入 dirty（含 (0,0,0)/(15,0,15)） | L1 |
| 2 | UpdateBlock/Explode 脏子块 | `mark_block_dirty(x,y,z)` | `dirty_sections_for_tile_change(x,y,z)` 子块集合 | L1 |
| 3 | 本地 set_tile dirty | set_tile(1,20,1) 联机 | take_dirty_chunks 含 (0,1,0) | L1 |
| 4 | mth 写回 | 粒子构造/破坏碎屑/drain 连续调用 | random_mth 状态推进（独立于 shared） | L1 |
| 5 | explode listener | add_particle("explode", ..., xa,ya,za) + drain | ParticleEngine M=1 | L1 |
| 6 | 既有回归 | mc-client/mc-world/mc-net | 全部通过 | L1 |

## 3. 源行为笔记

- `ClientSideNetworkHandler::handle(ChunkDataPacket*)`（:459-603）末尾 `level->setTilesDirty(...)`（:557-561）→ `LevelRenderer::setTilesDirty`（:877-880）`setDirty(x0-1..x1+1, y0-1..y1+1, z0-1..z1+1)` 覆盖整列高度；
- `LevelRenderer::tileChanged(x,y,z)`（:871-874）：`setDirty(x-1,y-1,z-1, x+1,y+1,z+1)`；`setDirty`（:841-868）按 `floorDiv(16)` 取子块范围；
- 源 `Mth::_rand` 与 `Entity::sharedRandom` 为两个独立随机源（Particle 构造/ParticleEngine 使用）；
- `ExplodeParticle`（ExplodeParticle.h:15-48）：构造 `xd=xa+(Mth::random()*2-1)*0.05` 等、颜色 `shared.nextFloat()*0.3+0.7`、
  `size = shared.nextFloat()*shared.nextFloat()*6+1`、`lifetime=(int)(16/(shared.nextFloat()*0.8+0.2))+2`；tick 公式见源；
- `LevelRenderer::addParticle`（:1109）：`name == "explode"` → `new ExplodeParticle(...)`。

## 4. 映射设计

- `crates/mc-client/src/multiplayer.rs`：`ClientState.dirty_chunks` 三元组；`mark_section_dirty`/`mark_column_dirty`/`mark_block_dirty`；ChunkData/UpdateBlock/Explode 调用点；
- `crates/mc-client/src/play.rs`：`tick_network` session 脏子块直接并入；`random_mth` 字段 + 两处构造初始化；三处粒子随机源改用 `random_mth` 并写回；`drain_client_effects` 新增 `"explode"`；
- `crates/mc-client/src/particle.rs`：`ParticleKind::Explode` + `Particle::explode`；
- `crates/mc-client/src/particle_engine.rs`：`tick_explode` + `tick_one` 分派；
- 差异登记：
  1. 客户端 listener 仍缺 `bubble`/`crit`/`iconcrack`/`snowballpoof` 构造（Bubble 需源 `Particle::setSize` 语义、Crit 构造内 tick 需 level、BreakingItem 需物品 icon 表）；
  2. `animateRandom` 固定种子 0（源 `Random()` 以 `getTimeMs()` 播种，不可确定性对拍；既定差异）；
  3. 源 `visible`（遮挡/视锥剔除标志）未建模 → `updateDirtyChunks` 的 `!chunk->visible && i != count-1` 提前退出不可达（既有）；
  4. `ParticleEngine::tick(&level)` 兼容入口以 `Random::new(0)` 作 shared/mth（直接调用者/测试；`Game` 走注入随机）；
  5. `mth` 与 `shared` 在 Rust 均从 `Game.random`/`random_mth` 同种子起步，写回独立（源两个全局随机为进程静态，种子差异既有）；
  6. 时间预算以 `Instant` 近似源 `Stopwatch`（PORT-NET-145 登记）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 网络层脏队列子块级（ChunkData 整列 8 子块；UpdateBlock/Explode 源 tileChanged ±1）；
- [x] `Game.random_mth` 独立随机源并被粒子路径写回；
- [x] Explode 粒子构造/tick/监听分发；
- [x] 新测试通过 + 全量回归/fmt/clippy/golden 通过；证据回填。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-29：网络子块脏标记、mth 随机写回、Explode 粒子 |
| 实现 | `multiplayer.rs`：`dirty_chunks` 三元组 + `mark_section_dirty/mark_column_dirty/mark_block_dirty` + 调用点；`play.rs`：`random_mth` + 粒子路径写回 + `"explode"` 分发 + `tick_network` 子块并入；`particle.rs`/`particle_engine.rs`：Explode kind/构造/tick |
| 测试 | `mc-client --lib` **91/91**（+1 `listener_dispatches_explode_particle`）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 剩余差异 | listener `bubble/crit/iconcrack/snowballpoof` 未实现；`animateRandom` 固定种子 0；`visible` 遮挡/视锥未建模；`ParticleEngine::tick` 兼容入口种子 0；时间预算 Instant 近似 |
