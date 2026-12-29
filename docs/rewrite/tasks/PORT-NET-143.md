---
id: PORT-NET-143
title: "ADR-002 阶段 4c 后续-26：animateTick 环境粒子（+RedDust 粒子/客户端 listener 接线）与脏区块重建预算/挂起队列；isChatting 与 StartGame 前渲染归档"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level.rs
  - crates/mc-client/src/particle.rs
  - crates/mc-client/src/particle_engine.rs
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-NET-143.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-142]
equivalence: L1
estimate: 0.75d
---

## 0. 范围（用户剩余差异 5）

1. `animateTick` 环境粒子/音效（`Level::animateTick` + 各 tile `animateTick`，经 `LevelListener` 接客户端 `ParticleEngine`/`SoundEngine`）；
2. RenderChunk 每帧重建预算/排序（`updateDirtyChunks` 快速路径）；
3. `isChatting`（源 Gui.cpp:113 恒 false）与 StartGame 前渲染（PORT-NET-134 已处理）归档。

## 1. 目标

1. `mc-world::Level::animate_tick(xt,yt,zt)`（源 Level.cpp:1886-1898）：100 次 `x = xt + random.nextInt(16) - random.nextInt(16)`（y/z 同，顺序 x→y→z），
   `t=getTile`，`t>0` → `animate_tile(x,y,z,t, &mut animate_random)`；`animate_random` 源默认构造（`Random()` 以 `getTimeMs()` 播种）→ Rust 固定种子 0（差异登记）；
2. `Level::animate_tile` 分派（源覆写）：
   - 火把 50（TorchTile.h:129-152）：data 1/2/3/4/5 → smoke+flame 位置（不消耗 random）；
   - 水 8/9（LiquidTile.h:98-104）：只消耗 `nextInt(64)`（源音效注释掉）；
   - 岩浆 10/11（LiquidTile.h:105-114）：上方 air 材质 && !isSolidRender && 同一条件内 `nextInt(100)==0`（折叠 if 保持短路顺序）→ `addParticle("lava", x+rand, y+yy1(=1.0), z+rand)`；
   - 点亮熔炉 62（FurnaceTile.cpp:53-80）：`fy = y + nextFloat()*6/16`、`ss = nextFloat()*0.6-0.3`，data 4/5/2/3 → smoke+flame；
   - 发光黑曜石 246 / 点亮红石矿 74（ObsidianTile.h / RedStoneOreTile.h）：`poof_particles` 使用 `level.random` 抽 6 次，源边界条件（`yy<0` 而非 `yy<y`）→ `addParticle("reddust", ...)`；
   - FireTile 51 直接 return；StairTile 转发基类空；其余基类空；
3. 客户端粒子/RedDust：
   - `ParticleKind::RedDust` + `particle_engine::tick_red_dust`（源 RedDustParticle.h:53-80）；
   - `Particle::{smoke, flame, lava, red_dust}` 构造（源 SmokeParticle.h:15-33 / FlameParticle.h:15-38 / LavaParticle.h:14-29 / RedDustParticle.h:15-43），随机注入 shared/mth；
4. 客户端效果管道（源 `LevelRenderer` 作为 LevelListener 的等价）：
   - `ClientEffect`/`ClientEffectListener`（捕获 `add_particle`/`play_sound` 到共享 `Arc<Mutex<Vec<ClientEffect>>>`）；
   - `Game.effect_queue` + `install_effect_listener()`：`from_level` / `new_placeholder_with_remote` / `tick_network` 换入会话 Level 后安装；
   - `Game::drain_client_effects()`（源 LevelRenderer.cpp:1071-1123）：粒子距离剔除 16²、声音 `dd=16`（volume>1 → dd*=volume）；
     名称分派 smoke/largesmoke/flame/lava/reddust（animateTick 实际产生的名字）；其余名字跳过（差异登记）；
   - `Game::tick`（单机）与 `tick_remote`（联机）在 Level tick 后调用 `level.animate_tick(floor(player.x), ...)` + `drain_client_effects()`（源 Minecraft.cpp:567-570）；
5. 重建预算（源 `LevelRenderer::updateDirtyChunks` 快速路径 LevelRenderer.cpp:593-749）：
   - `chunk_distance_sqr(cx,cz,px,py,pz)`（区块中心 `(cx*16+8, 64, cz*16+8)`）；
   - `select_dirty_chunk_rebuilds(dirty, pcx,pcz, px,py,pz) -> (selected, pending)`：视野外丢弃；`<=32²` 近脏区块全部重建（距离排序后逆序，源 :680-688）；
     远的按距离取最近 3 个（`count=3`，源 :623-671），其余挂起；
   - `PlayApp.pending_dirty_chunks`：每帧 `pending.extend(game.take_dirty_chunks())`，处理 `selected`，保留 `pending`；全量重建（`dirty/geometry_dirty/moved_chunk`）时清空；
6. 测试：
   - mc-world `Level` 单测 5 项：`torch_animate_tick_emits_smoke_and_flame_by_direction`、`furnace_animate_tick_uses_animate_random_and_skips_unlit`、
     `lava_animate_tick_requires_air_above_and_1_in_100_roll`（300 种子命中 1/100；上方石头不触发）、`glowing_obsidian_and_lit_redstone_ore_poof_reddust_using_level_random`（5 个 reddust、源 `yy<0` 边界）、
     `animate_tick_scans_100_random_positions_and_dispatches_tiles`（填满火把、偶数粒子 smoke+flame）；
   - mc-client `level_listener_effects_drain_with_distance_culling`（4 粒子入引擎、100 格外剔除；音效 100 格剔除）；
   - mc-client `dirty_chunk_rebuild_budget_selects_near_and_three_far`（近区块 + 最近 3 远区块、超出预算挂起、视野外丢弃）。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 火把 animateTick | data=1 | 监听者收 smoke+flame（x-0.27, y+0.7+0.22, z+0.5）；data=5 → 中心（x+.5, y+.7, z+.5） | L1 |
| 2 | 熔炉 animateTick | 61 未点亮 / 62 data=4 | 61 无粒子且不消耗 random；62 用 animateRandom 计算 fy/ss 输出 smoke+flame | L1 |
| 3 | 岩浆 animateTick | 上方 air + nextInt(100) 命中 / 上方石头 | 命中 → lava 粒子 (x+r, y+1.0, z+r)；石头 → 无粒子无随机消耗 | L1 |
| 4 | 黑曜石/红石矿 poof | 246 / 74（周围非实体） | 5 个 reddust（i=0,2,3,4,5；i=1 受源 `yy<0` 边界不影响）；49/73 无粒子 | L1 |
| 5 | animate_tick 采样 | 满火把区块 + seed 123 | 粒子非空、偶数、含 smoke/flame | L1 |
| 6 | 客户端排空 | 4 个 <=16 格粒子 + 1 个 >16 格粒子；1 近音效 + 1 远音效 | ParticleEngine M=4；pending_sounds=1 | L1 |
| 7 | 重建预算 | dirty=[(0,0),(2,0),(4,0),(5,0),(6,0),(8,0)]，pcx=2，player x=40 | selected={ (0,0),(2,0),(4,0),(5,0) }；pending=[(6,0)]；视野外丢弃 | L1 |

## 3. 源行为笔记

- `Minecraft::tick`（Minecraft.cpp:567-570）：`TIMER_PUSH("animateTick"); level->animateTick(floor(player->x), floor(player->y), floor(player->z));`；
- `Level::animateTick`（Level.cpp:1886-1898）：`r=16; Random animateRandom; for i<100: x=xt+random.nextInt(r)-random.nextInt(r); ...; t=getTile; t>0 → animateTick(this,x,y,z,&animateRandom)`；
- `Random()` 默认构造（Random.h）：`setSeed(getTimeMs())`；
- TorchTile.h:129-152；LiquidTile.h:98-115（`yy1` 为 Tile 形状默认 1.0，Tile.cpp:332/349 构造 `yy1(1)`；LiquidTile 未改）；
- FurnaceTile.cpp:53-80；ObsidianTile.h:10-38（isGlowing）；RedStoneOreTile.h:67-90（lit）；FireTile.h:186-188 `return;`；StairTile.h:136-137 base->animateTick；
- `Level::addParticle(const std::string&, ...)`（Level.cpp:994-997）→ listeners；
- `LevelRenderer::addParticle`（LevelRenderer.cpp:1081-1123）：`distanceSquared > 16²` 剔除；名字 → Particle 子类；
  `LevelRenderer::playSound`（:1071-1079）：`dd=16; if volume>1 dd*=volume; player.distanceToSqr < dd² → soundEngine->play`；
- `LevelRenderer::updateDirtyChunks`（:593-749）：`slow=false` 快速路径：`count=3`；`distanceToSqr > 1024` 的远脏区块进入 `toAdd` 最近 3 个，其余继续留 `dirtyChunks`；
  近脏区块全部进 `nearChunks`（`std::sort` + 逆序 rebuild）；远 3 个按 `chunkWatch` 1/100s 时间预算与 `visible` 条件重建；
- `SmokeParticle.h`/`FlameParticle.h`/`LavaParticle.h`/`RedDustParticle.h` 构造与 tick；
- `Gui::render`（Gui.cpp:113）：`bool isChatting = false;` 常量 → `renderChatMessages(..., isChatting, ...)`（无聊天输入状态）；
- StartGame 前渲染：`Minecraft::tick` 在 `level==NULL`/not generated 时不渲染世界（Rust PORT-NET-134 的 `level_generated()` 已按 `screen` 关闭 3D/HUD）。

## 4. 映射设计

- `crates/mc-world/src/level.rs`：`animate_tick`、`animate_tile`、`animate_poof_particles`；末尾 `#[cfg(test)] mod animate_tick_tests`（5 项）；
- `crates/mc-client/src/particle.rs`：`ParticleKind::RedDust` + 四个构造；`particle_engine.rs`：`tick_red_dust` 分派；
- `crates/mc-client/src/play.rs`：`ClientEffect`/`ClientEffectListener`；`Game.effect_queue`/`install_effect_listener`/`drain_client_effects`；
  `tick`/`tick_remote` 的 animateTick+drain；`Game` 构造包装安装监听；`tick_network` 换 Level 后安装；
  `chunk_distance_sqr`/`DirtyRebuildSelection`/`select_dirty_chunk_rebuilds`；`PlayApp.pending_dirty_chunks` 与 `update` 预算分支；
- 差异登记：
  1. `animateRandom` 源默认构造时间播种（不可复现）→ Rust 固定 `Random::new(0)`（同 Level.random 差异）；
  2. 客户端 `LevelRenderer::addParticle` 仅实现 animateTick 产生的粒子名（smoke/largesmoke/flame/lava/reddust）；
     bubble/crit/explode/iconcrack/snowballpoof 等名字未实现构造（当前无 Level::add_particle 调用者产生它们；差异登记）；
  3. `Particle` 渲染期尺寸演化（Smoke/Flame/Lava/RedDust 的 render 中 size 计算）未在 Rust `Particle::render` 中逐类实现（既有粒子渲染简化，沿用 `size` 字段）；
     粒子 tick 的 `sharedRandom`/`Mth::random` 用 `Game.random.clone()` 作为两个独立源并在 drain 末尾仅写回 shared（沿用 `ParticleEngine::destroy` 既有模式）；
  4. `ParticleEngine` 的 LavaParticle::tick 内部 `level->addParticle(smoke)` 未建模（既有，不在 animateTick 范围）；
  5. 重建预算：区块粒度为 16×128 整列（源 16³ RenderChunk 子块）→ `Chunk::distanceToSqr` 用列中心 `(cx*16+8, 64, cz*16+8)`、`visible` 字段未建模、无 1/100s 时间预算、
     `DirtyChunkSorter` 的 id 平局项以距离稳定排序近似；近/远选择集合与源快速路径一致（≤32² 全重建；>32² 每帧 3 个；其余挂起）；
  6. `isChatting`：源恒 false（Gui.cpp:113），Rust HUD `message_alpha` 始终按 ticks 渐隐（无 chatting 常量分支）→ 行为等价，无需改动（归档）；
  7. StartGame 前渲染（天空/空世界）：PORT-NET-134 已按 `level_generated()`（Progress/StartMenu/JoinGame 屏时 false）跳过 3D/HUD；本轮确认无回归（归档）；
  8. 源 `Minecraft::tick` 的 animateTick 在 `level->tick()` 后调用；Rust 在 `Game::tick`/`tick_remote` 的 Level tick 后调用（一致）；
     联机 `tick_remote` 中 Level 被 `take` 进 session 再取回，listener 仍在 Level 内（`tick_network` 首次换入会话 Level 后由 `install_effect_listener` 安装）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `Level::animate_tick` + tile 分派（火把/水随机消耗/岩浆/点亮熔炉/发光黑曜石/点亮红石矿）与 `reddust` 粒子；
- [x] 客户端 LevelListener 捕获 → ParticleEngine/SoundEngine 距离剔除排空；`tick`/`tick_remote` 接线；
- [x] 脏区块重建预算（近全量、远每帧 3 个、挂起队列、视野外丢弃）；
- [x] 5 项 mc-world 单测 + 3 项 mc-client 新测试通过；全量回归/fmt/clippy/golden 通过；
- [x] isChatting / StartGame 前渲染归档；证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4（16³ 子块与时间预算为登记的剩余差异）。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-26：animateTick 环境粒子（+RedDust/客户端 listener）+ 脏区块重建预算/挂起队列；isChatting/StartGame 前渲染归档 |
| 实现 | `level.rs`：`animate_tick/animate_tile/animate_poof_particles`；`particle.rs`：`ParticleKind::RedDust` + smoke/flame/lava/red_dust 构造；`particle_engine.rs`：`tick_red_dust`；`play.rs`：`ClientEffectListener/drain_client_effects`、`install_effect_listener`、`chunk_distance_sqr/select_dirty_chunk_rebuilds`、`PlayApp.pending_dirty_chunks`、tick 接线 |
| 测试 | `mc-client --lib` **86/86**（+2：`level_listener_effects_drain_with_distance_culling`、`dirty_chunk_rebuild_budget_selects_near_and_three_far`）；`mc-world` lib 单测 +5（animate_tick_tests）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 剩余差异 | RenderChunk 16³ y 子块粒度（未重构；列模型 + 距离公式/预算近似已登记）；重建时间预算 1/100s 与 visible 提前退出未建模；粒子渲染尺寸演化沿用既有简化；非 animateTick 粒子名未实现 |
