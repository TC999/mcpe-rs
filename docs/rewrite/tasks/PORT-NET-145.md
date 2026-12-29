---
id: PORT-NET-145
title: "ADR-002 阶段 4c 后续-28：子块级脏标记/重建预算（source setDirty ±1 与 1/100s 时间预算）+ LavaParticle tick smoke + 空子块跳过上传 + Crit 渲染尺寸"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - crates/mc-client/src/play_window.rs
  - crates/mc-client/src/particle.rs
  - crates/mc-client/src/particle_engine.rs
  - crates/mc-client/tests/multiplayer_loopback.rs
  - docs/rewrite/tasks/PORT-NET-145.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-144]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（PORT-NET-144 §4 登记的剩余差异）

1. 脏标记/重建预算列级 `(cx,cz)` → 源 16³ 子块级（`LevelRenderer::tileChanged` → `setDirty(x-1,y-1,z-1, x+1,y+1,z+1)`）；
2. 源 `updateDirtyChunks` 快速路径的 `chunkWatch` 1/100s 时间预算；
3. 空子块不上传 GPU 缓冲；
4. `LavaParticle::tick` 的 `level->addParticle(smoke, ...)`；
5. `CritParticle2::render` 的尺寸演化（与 Smoke/RedDust 同一公式）。

## 1. 目标

1. `ChunkSectionKey = (i32,i32,i32)`；`dirty_sections_for_tile_change(x,y,z)`（源 `tileChanged` ±1 框 + `floorDiv(16)` 子块范围；
   源 `yy = y % yChunks; if yy<0 yy+=yChunks` → `rem_euclid(CHUNK_SECTIONS)` y 环绕，如 y=127 → y+1=128 → cy=0）；
2. `Game.remote_dirty_chunks: Vec<ChunkSectionKey>`；`drain_local_tile_changes` 用 `dirty_sections_for_tile_change`；
   `take_dirty_chunks() -> Vec<ChunkSectionKey>`；`tick_network` 的网络按列脏（`ClientState.dirty_chunks` 保留列）展开为该列 8 个子块；
3. `PlayApp.rebuilt_chunks`/`pending_dirty_chunks: Vec<ChunkSectionKey>`；`build_chunk_section(level,cx,cy,cz) -> Option<ChunkMeshEntry>`；
   `rebuild_dirty_section` 仅重建该子块 mesh 并登记增量上传项；
4. `select_dirty_chunk_rebuilds(dirty, pcx,pcz, px,py,pz) -> (near, far, pending)`（`DirtyRebuildSelection`）：
   - 视野外（`|cx-pcx|>VIEW_CHUNKS || |cz-pcz|>VIEW_CHUNKS`）或非法 cy 丢弃；
   - `section_distance_sqr`（子块中心 `(cx*16+8,cy*16+8,cz*16+8)`）；`<=32²` → near 全部本轮重建（距离倒序）；
   - `>32²` → 按距离最近 3 个 far，其余 pending；
5. `PlayApp::update` 快速路径：near 全部重建；far 逐个重建并在每次前检查 `Instant::now() - start >= 10ms`（源 `MaxFrameTime = 1/100s`），
   超时则把剩余 far 放回 pending；`start` 在 near 重建前开始（源 `chunkWatch.start()` 位置）；
6. `WindowApp::upload_meshes` 增量分支改按 `(cx,cy,cz)` 子块重传（单子块替换）；全量/增量/重排均跳过 `mesh.all_empty()` 子块（源 `Chunk::isEmpty` 不绘制）；
7. 粒子：
   - `ParticleEngine::tick_with_randoms(level, shared, mth)`：逐桶推进；Lava 粒子用 `tick_lava_seeded(p, level, shared)`
     （源 `if (nextFloat() > age/lifetime) addParticle("smoke", x,y,z,xd,yd,zd)`，在 `yd -= 0.03; move` 前取值）；
     生成的 smoke 追加到 MISC 桶末尾，本 tick 不再推进；`tick(&level)` 保留兼容入口（固定种子 0）；
   - `Game::tick_local_controls` 的粒子推进改用 `tick_with_randoms`（`self.random.clone()` 作 shared/mth，写回 shared）；
   - `Particle::render` 尺寸演化加入 `Crit`（源 CritParticle2.h:38-45 与 Smoke/RedDust 同公式）；
8. 测试：
   - `dirty_sections_for_tile_change_matches_source_set_dirty`：块内单子块；边界 (16,64,16) → 8 子块；y=127 → cy {7,0} 环绕；
   - `dirty_section_rebuild_budget_selects_near_and_three_far`：player (40,70,8)，near [(2,4,0)]；far [(0,4,0),(4,4,0),(5,4,0)]；pending [(6,4,0),(0,0,0)]；视野外 (8,4,0) 丢弃；
   - `lava_particle_tick_emits_smoke_with_shared_random`：M 1 → tick → M 2（smoke 追加）；
   - 更新 `local set_tile should mark section dirty`（set_tile(1,20,1) → `(0,1,0)`）；loopback `ChunkData` 脏列展开断言 `(0,0,0)` / `(15,0,15)`。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | tileChanged 子块范围 | (5,5,5) / (16,64,16) / (0,127,0) | [(0,0,0)] / 8 子块（cy 3,4；cx,cz 跨 0..1） / 含 cy 7 与 0（y 环绕） | L1 |
| 2 | 子块预算 | player (40,70,8)，pcx=2 | near=[(2,4,0)]；far=[(0,4,0),(4,4,0),(5,4,0)]；pending=[(6,4,0),(0,0,0)] | L1 |
| 3 | 本地 set_tile 脏 | set_tile(1,20,1)（联机） | tick_network 后 take_dirty_chunks 含 (0,1,0) | L1 |
| 4 | ChunkData 脏列展开 | chunk (0,0)/(15,15) | 每列 8 子块；含 (0,0,0)/(15,0,15) | L1 |
| 5 | Lava tick smoke | LavaParticle age=0 lifetime=1000，shared=Random::new(7) | M 1 → M 2（生成 smoke） | L1 |
| 6 | 视距网格上限 | s1_play | ≤ (2*VIEW_CHUNKS+1)²×8 | L1 |

## 3. 源行为笔记

- `LevelRenderer::tileChanged`（LevelRenderer.cpp:871-874）：`setDirty(x - 1, y - 1, z - 1, x + 1, y + 1, z + 1)`；
- `LevelRenderer::setDirty`（:841-868）：`intFloorDiv(..., CHUNK_SIZE)` 得子块范围；`yy = y % yChunks; if (yy<0) yy += yChunks`（y 环绕）；
- `LevelRenderer::updateDirtyChunks`（:593-749）：快速路径 `count=3`；near `distanceToSqr <= 1024` 全重建；
  `Stopwatch chunkWatch; chunkWatch.start();` 在 near 重建前；远 3 个循环 `ttt = chunkWatch.stopContinue(); if (ttt >= MaxFrameTime) break;`
  （`MaxFrameTime = 1.0f/100.0f`；:675-703）；`visible` 提前退出（`!chunk->visible && i != count-1`）；
- `Chunk::isEmpty`：空层不渲染（`renderChunks` 跳过 `empty[layer]`）；
- `LavaParticle::tick`（LavaParticle.h:41-60）：`if (sharedRandom.nextFloat() > age/(float)lifetime) level->addParticle(PARTICLETYPE(smoke), x,y,z,xd,yd,zd)`（在 `yd -= 0.03; move` 之前）；
- `ParticleEngine::tick`（ParticleEngine.cpp:23-37）：`size = list.size()` 固定，循环中 erase 时 `--size`，追加到列表尾的新粒子本 tick 不推进；
- `CritParticle2::render`（CritParticle2.h:38-45）：`size = oSize * clamp(((age+a)/lifetime)*32, 0, 1)`。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：`ChunkSectionKey`、`dirty_sections_for_tile_change`、`section_distance_sqr`、`DirtyRebuildSelection` 三元组、`select_dirty_chunk_rebuilds` 子块版；
  `Game.remote_dirty_chunks/take_dirty_chunks`、`drain_local_tile_changes`、`tick_network` 列→8 子块展开；`build_chunk_section`、`rebuild_dirty_section`；
  `PlayApp::update` near/far/pending + 10ms 时间预算；`Game::tick_local_controls` 粒子 `tick_with_randoms`；测试更新/新增；
- `crates/mc-client/src/play_window.rs`：增量上传按 `(cx,cy,cz)`；全量/增量/重排跳过空子块；
- `crates/mc-client/src/particle_engine.rs`：`tick_with_randoms`、`tick_lava_seeded`、`tick` 兼容入口；
- `crates/mc-client/src/particle.rs`：`Crit` 加入 `oSize * clamp(...)` 渲染尺寸；
- 差异登记：
  1. 网络层 `ClientState.dirty_chunks` 仍为列级（`mark_chunk_dirty`/`mark_block_dirty` 按列），`tick_network` 展开为整列 8 子块；源网络 `LevelRenderer` 按子块 `setDirty`（网络路径粒度差异登记）；
  2. 源 `visible`（遮挡/视锥剔除标志）未建模 → `!chunk->visible && i != count-1` 提前退出不可达（Rust 渲染不做视锥/遮挡剔除，全部子块视为 visible）；
  3. 源 `chunkWatch` 计时含 near 重建 + far 逐个；Rust `Instant` 计时同范围，`1/100s`；距上次 tick 的残差/分辨率差异忽略；
  4. 源 `stopContinue()` 语义为读取并继续计时（Rust `start.elapsed()` 每轮）；时间预算在 headless 测试不可确定，测试覆盖选择逻辑与 smoke；
  5. `ParticleEngine::tick(&level)` 兼容入口用固定 `Random::new(0)` 作为 shared/mth（直接调用者/测试）；`Game` 走 `tick_with_randoms` 注入 `self.random` 克隆；
  6. `mth` 随机写回仍沿用既有模式（drain/粒子 tick 只写回 shared；差异登记）；
  7. 客户端 listener 粒子名仍仅支持 animateTick 产物（smoke/largesmoke/flame/lava/reddust）；bubble/crit/explode/iconcrack/snowballpoof 构造未实现；
  8. `animateRandom` 固定种子 0（源 `Random()` 以 `getTimeMs()` 播种，不可复现；既定差异）；
  9. 粒子渲染尺寸演化：Smoke/Flame/Lava/RedDust/Crit；Base/Terrain/Bubble/Splash 源无 render 尺寸覆写（沿用 `self.size`）；
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] 子块级脏标记（源 setDirty ±1、y 环绕）与 `take_dirty_chunks` 子块键；
- [x] 子块级重建预算（near 全/远 3/挂起/视野外丢弃）+ 1/100s 时间预算；
- [x] 窗口增量上传按子块 & 空子块跳过上传；
- [x] LavaParticle tick smoke 生成 + Crit 渲染尺寸；
- [x] 测试通过；全量回归/fmt/clippy/golden 通过；证据回填。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-28：子块级脏标记/预算/时间预算、空子块上传跳过、Lava tick smoke、Crit 渲染尺寸 |
| 实现 | `play.rs`：`dirty_sections_for_tile_change`/`section_distance_sqr`/子块 `DirtyRebuildSelection`/`select_dirty_chunk_rebuilds`、`build_chunk_section`/`rebuild_dirty_section`、子块 `remote_dirty_chunks`/`rebuilt_chunks`/`pending_dirty_chunks`、update near/far/pending+10ms、`tick_with_randoms` 调用；`play_window.rs`：按 `(cx,cy,cz)` 增量上传、空子块跳过；`particle_engine.rs`：`tick_with_randoms`/`tick_lava_seeded`；`particle.rs`：Crit 尺寸 |
| 测试 | `mc-client --lib` **90/90**（+2：dirty_sections_for_tile_change、lava_particle_tick_emits_smoke；dirty_section_rebuild_budget 替换旧列版；remote dirty/loopback 更新）；`s1_play` 25/25；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 剩余差异 | 网络层列级脏→整列 8 子块展开；visible 剔除未建模（提前退出不可达）；listener 非 animateTick 粒子名构造未实现；animateRandom 固定种子 0；mth 不写回；时间预算按 Instant 近似 |
