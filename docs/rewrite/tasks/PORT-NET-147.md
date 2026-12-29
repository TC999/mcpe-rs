---
id: PORT-NET-147
title: "ADR-002 阶段 4c 后续-30：客户端粒子名 bubble/crit/iconcrack/snowballpoof 与 BreakingItemParticle"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/particle.rs
  - crates/mc-client/src/particle_engine.rs
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-NET-147.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-146]
equivalence: L1
estimate: 0.25d
---

## 0. 范围（PORT-NET-146 §4 登记的客户端 listener 剩余粒子名）

源 `LevelRenderer::addParticle` 支持：bubble/crit/smoke/explode/flame/lava/largesmoke/reddust/iconcrack/snowballpoof。
PORT-NET-143/146 已实现 smoke/largesmoke/flame/lava/reddust/explode；本轮补齐 bubble/crit/iconcrack/snowballpoof。

## 1. 目标

1. `ParticleKind::BreakingItem`（ITEM_TEXTURE 桶）：`texture_slot` 映射 `ITEM_TEXTURE=2`；`Particle::render` UV 用 `terrain_uv`（源 BreakingItemParticle render 的 uo/vo/4 与 0.999/16/4 与 Terrain 同式）；
2. 构造：
   - `Particle::bubble`（源 BubbleParticle.h:15-33）：kind Bubble、r/g/b=1、tex=32、`size *= shared.nextFloat()*0.6+0.2`（源 `setSize(0.02,0.02)` 仅改 bb，Rust Particle 不存 bb 尺寸）、
     `xd = xa*0.2+(mth*2-1)*0.02`（y/z 同）、`lifetime = (int)(8/(mth*0.8+0.2))`；
   - `particle_engine::make_crit`（源 CritParticle2.h:15-36）：kind Crit、visible=true、`xd*=0.1` 后 `+= xa*0.4`、颜色 `mth*0.3+0.6`、`size*=0.75*scale`、
     `lifetime=(int)(6/(mth*0.8+0.6)*scale)`、`tex=65`、构造末尾调用 `tick_crit` 一次；
   - `Particle::breaking_item`（7 参，iconcrack；源 BreakingItemParticle.h:19-30）：kind BreakingItem、tex=icon、颜色 1、`gravity=1.0`（源 `Tile::snow->gravity`，Tile 构造默认 1.0）、
     `size /= 2`、`xd/yd/zd *=0.1` 后 `+= xa/ya/za`；
   - `Particle::breaking_item_static`（5 参，snowballpoof；源 :14-17）：同 `_init`，不加初速；
3. 客户端 `drain_client_effects` 名称分派新增：
   - `"bubble"` → `Particle::bubble`；
   - `"crit"` → `make_crit(..., 1.0, &world)`（`ParticleWorld { level: &self.level }` 提供 tick 所需 level）；
   - `"iconcrack"` → `Particle::breaking_item`，icon 取 `item_table::item(data).icon`（>=0 否则 0）；
   - `"snowballpoof"` → `Particle::breaking_item_static`，icon 取 `item_table::item(332).icon`（14）；
   - `ClientEffect::Particle` 解构 `data` 供 iconcrack 使用；
4. 测试：`listener_dispatches_bubble_crit_and_breaking_items`：bubble+crit → MISC M=2；iconcrack+snowballpoof → BreakingItem 桶为 ITEM_TEXTURE（`texture_slot` 断言）；
   既有 explode/frozen 等测试保持通过。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | bubble/crit 分发 | add_particle("bubble")、add_particle("crit") + drain | count_particles = "M 2 T 0" | L1 |
| 2 | breaking item 桶 | add_particle("iconcrack", data=332)、add_particle("snowballpoof") + drain | `texture_slot(BreakingItem) == ITEM_TEXTURE` | L1 |
| 3 | icon 来源 | item_table::item(332).icon | 14（用于 snowballpoof / iconcrack data=332） | L1 |
| 4 | 既有回归 | mc-client/world/net | 全绿 | L1 |

## 3. 源行为笔记

- `BubbleParticle`（BubbleParticle.h:15-33）：super Particle ctor；r/g/b=1、tex=32、`setSize(0.02,0.02)`、`size = size*(shared.nextFloat()*0.6+0.2)`、
  `xd = xa*0.2 + (Mth::random()*2-1)*0.02`（y/z 同）、`lifetime = (int)(8/(Mth::random()*0.8+0.2))`；tick 已由 Rust `tick_bubble` 移植；
- `CritParticle2`（CritParticle2.h:15-36）：与上同日；tex=16*4+1；构造末尾 `tick()`；
- `BreakingItemParticle`（BreakingItemParticle.h:14-56）：`_init(item)`：`tex = item->getIcon(0)`、r/g/b=1、`gravity = Tile::snow->gravity`（Tile 默认 gravity=1.0f）、`size /= 2`；
  7 参构造追加 `xd/yd/zd *= 0.1` 后 `+= xa/ya/za`；5 参构造不追加；render 同 Terrain UV 公式；`getParticleTexture` = ITEM_TEXTURE；
- `Item::getIcon(0)`（Item.h:244-246）：返回 `icon`；Snowball 物品 icon=14（Item.cpp setIcon 约定 + Rust item_table id=332 icon=14）；
- `LevelRenderer::addParticle`（LevelRenderer.cpp:1105-1116）："bubble"/"crit"/"iconcrack"(Item::items[data])/"snowballpoof"(Item::snowBall)。

## 4. 映射设计

- `crates/mc-client/src/particle.rs`：`ParticleKind::BreakingItem`；`bubble`/`breaking_item`/`breaking_item_static`/`breaking_item_init` 构造；`render` 的 UV 分派并入 BreakingItem；
- `crates/mc-client/src/particle_engine.rs`：`texture_slot` BreakingItem→ITEM_TEXTURE；`make_crit`（调用 `tick_crit`）；
- `crates/mc-client/src/play.rs`：`drain_client_effects` 名称分派新增 bubble/crit/iconcrack/snowballpoof；`data` 解构；测试；
- 差异登记：
  1. `bubble` 的源 `setSize(0.02,0.02)` 仅改 bb 宽高；Rust Particle 不存 bb 尺寸（仅 `size`/`move_particle` 固定 0.1 半宽），故不建模该 bb 变化（既有粒子 bb 简化）；
  2. `iconcrack` icon 取值：`item_table::item(data).icon`；TileItem（icon=-1）回退 0（源 TileItem::getIcon 返回 tile 纹理索引；Rust TileItem icon 记为 -1 差异见 item_table）；
  3. Crit/Bubble 构造随机消耗用注入的 shared/mth；源使用全局 `Entity::sharedRandom`/`Mth::_rand`（双随机源已在 PORT-NET-146 分离写回）；
  4. `ParticleEngine::tick(&level)` 兼容入口仍用固定种子 0 作 shared/mth（PORT-NET-146 登记）；
  5. 其余既有差异保留：`animateRandom` 固定种子 0（源时间播种）；`visible` 遮挡/视锥剔除未建模；时间预算 Instant 近似。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] bubble/crit/iconcrack/snowballpoof 构造与监听分发；BreakingItem ITEM_TEXTURE 桶与 UV；
- [x] 新增测试通过；全量回归/fmt/clippy/golden 通过；证据回填。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-30：客户端粒子名 bubble/crit/iconcrack/snowballpoof + BreakingItemParticle |
| 实现 | `particle.rs`：`ParticleKind::BreakingItem`、`bubble`/`breaking_item`/`breaking_item_static` 构造、render UV；`particle_engine.rs`：`texture_slot`/`make_crit`；`play.rs`：`drain_client_effects` 名称分派与 `data` 解构 |
| 测试 | `mc-client --lib` **92/92**（+1 `listener_dispatches_bubble_crit_and_breaking_items`）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 剩余差异 | bubble bb 尺寸简化；TileItem icon 回退 0；crit/bubble 随机源注入差异；`ParticleEngine::tick` 兼容入口种子 0；animateRandom 时间播种不可确定性对拍；visible 剔除未建模；时间预算近似 |
