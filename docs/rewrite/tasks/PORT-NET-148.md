---
id: PORT-NET-148
title: "ADR-002 阶段 4c 后续-31：粒子 bb 尺寸/setSize 语义（bubble/scale）与 animateTick 时间种子（animate_tick_seeded）"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/particle.rs
  - crates/mc-world/src/level.rs
  - docs/rewrite/tasks/PORT-NET-148.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-147]
equivalence: L1
estimate: 0.25d
---

## 0. 范围（PORT-NET-147 §4 登记的剩余差异）

1. `bubble` 的源 `Particle::setSize(0.02,0.02)` 只改 bb 宽高，Rust Particle 无 bb 字段；
2. `animateTick` 的 `Random()` 源默认构造以 `getTimeMs()` 播种，Rust 固定种子 0。

## 1. 目标

1. `Particle` 新增 `bb_width`/`bb_height`（默认 0.2，源 `Particle::Particle` 的 `setSize(0.2f,0.2f)`）：
   - `Particle::scale(scale)` 同时 `setSize(0.2*scale, 0.2*scale)` 与 `size *= scale`（源 Particle.cpp:47-52）；
   - `move_particle` 的 AABB 改用 `bb_width/2 × bb_height/2`（原固定 0.1）；
   - `bubble` 构造设 `bb_width = bb_height = 0.02`（源 BubbleParticle.h:23）；
   - 其它粒子（smoke/flame/lava/reddust/explode/breaking item 等）保持默认 0.2（源仅 Bubble 显式 setSize；Terrain 的 `scale(0.6)` 经 `scale` 同步 bb）；
2. `Level::animate_tick` 改为时间播种：`seed = SystemTime::now().duration_since(UNIX_EPOCH).as_millis()`（源 `Random()` 以 `getTimeMs()` 播种；不可复现，PORT-NET-148）；
   新增 `Level::animate_tick_seeded(xt,yt,zt,seed)` 作为可确定版本；`animate_tick` 委托之；
   单测 `animate_tick_scans_100_random_positions...` 改用 `animate_tick_seeded(...,123)` 保持确定性；
3. 测试：
   - `particle_scale_updates_bb_and_size`（scale 0.6 → bb 0.12、size×0.6）；
   - `bubble_sets_small_bb_and_breaking_item_gravity`（bubble bb=0.02；BreakingItem tex/gravity/bb=0.2）；
   - 既有 `animate_tick` 单测改用 seeded 版本；

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | Particle::scale | scale(0.6) | `bb_width=bb_height=0.12`、`size` ×0.6 | L1 |
| 2 | Bubble setSize | `Particle::bubble(...)` | `bb_width=bb_height=0.02`、kind=Bubble | L1 |
| 3 | BreakingItem | icon=14 | kind=BreakingItem、tex=14、gravity=1.0、bb=0.2 | L1 |
| 4 | animate_tick 可确定 | `animate_tick_seeded(8,64,8,123)` | 满火把区块产生偶数 smoke/flame | L1 |
| 5 | animate_tick 时间种子 | `animate_tick` | 以 Unix 毫秒构造 animateRandom（源 `getTimeMs()` 播种语义） | L1 |

## 3. 源行为笔记

- `Particle::Particle`（Particle.cpp:15）：`setSize(0.2f, 0.2f); heightOffset = bbHeight / 2.0f;`；
- `Particle::setSize`（Entity::setSize）：设置 bb 宽高（Rust 以 AABB 直接构造，等价字段 `bb_width/bb_height`）；
- `Particle::scale`（Particle.cpp:47-52）：`setSize(0.2f*scale, 0.2f*scale); size *= scale;`；
- `Particle::move/xOff`：源走 Entity::move（bb 碰撞），Rust `move_particle` 用 AABB + entity_move；
- `BubbleParticle`（BubbleParticle.h:23）：`this->setSize(0.02f, 0.02f);`；
- `Random::Random()`（Random.h:236 区）：`setSeed(getTimeMs())`；`Level::animateTick`（Level.cpp:1886-1898）内 `Random animateRandom;`。

## 4. 映射设计

- `crates/mc-client/src/particle.rs`：`bb_width/bb_height` 字段；`Particle::new` 默认 0.2；`scale` 设置 bb；`move_particle` 用 bb；`bubble` 设 0.02；测试；
- `crates/mc-world/src/level.rs`：`animate_tick` 时间种子 + `animate_tick_seeded`；单测改用 seeded；
- 差异登记：
  1. 源 `getTimeMs()` 的基准（进程启动/平台计时）与 Rust `UNIX_EPOCH` 毫秒不同；两者都不可复现（仅“时间播种”语义一致；对拍用 `animate_tick_seeded`）；
  2. `Particle::setSize` 的 bb 与 `Entity` 的 bb 宽高联动（`heightOffset=bbHeight/2`）在 Rust 仅保留 bb 字段用于 `move_particle`；粒子 `heightOffset` 未单独建模（AABB 直接以 bb 半宽/半高构造）；
  3. 仅 Bubble 显式设 bb；其他粒子/子类未逐项 setSize（源只有 Bubble 显式调用、Terrain 经 scale）；
  4. `Particle::scale` 在测试/引擎调用处行为一致；`ParticleEngine::tick(&level)` 兼容入口仍固定种子 0（PORT-NET-146 登记）；
  5. `iconcrack` 的 TileItem icon=-1 仍回退 0；`visible` 遮挡/视锥未建模；时间预算 Instant 近似。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] Particle bb 字段与 setSize/scale 语义、bubble 0.02 bb；
- [x] animate_tick 时间播种 + 可确定 seeded 版本；
- [x] 新增/更新测试通过；全量回归/fmt/clippy/golden 通过；证据回填。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-31：粒子 bb/setSize 语义（bubble/scale）与 animateTick 时间种子 |
| 实现 | `particle.rs`：`bb_width/bb_height`、`scale`/`move_particle`/`bubble`；`level.rs`：`animate_tick` 时间种子、`animate_tick_seeded`；测试 |
| 测试 | `mc-client --lib` **94/94**（+2 `particle_scale_updates_bb_and_size`、`bubble_sets_small_bb_and_breaking_item_gravity`）；`mc-world` lib animate_tick 单测（seeded）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 剩余差异 | getTimeMs 基准 vs UNIX_EPOCH（不可复现）；粒子 heightOffset 未单独建模；TileItem icon 回退 0；`ParticleEngine::tick` 兼容入口种子 0；visible 剔除未建模；时间预算 Instant 近似 |
