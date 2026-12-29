---
id: PORT-NET-142
title: "ADR-002 阶段 4c 后续-25：实体攻击/交互路径（pick 实体 + InteractPacket + GameMode::attack/interact + Player::attack/interact）；reEntries 不可达等价关闭"
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/play.rs
  - docs/rewrite/tasks/PORT-NET-142.md
  - docs/rewrite/adr/ADR-002-raknet-transport.md
  - docs/rewrite/progress.md
depends_on: [PORT-NET-141]
equivalence: L1
estimate: 0.5d
---

## 0. 范围（用户剩余差异 4：实体攻击/交互路径 + MultiPlayerLevel::reEntries）

源 `Minecraft::handleBuildAction`（Minecraft.cpp:953-1031）在 `hitResult.type == ENTITY` 时的 Attack/Interact 分支；
`GameRenderer::pick`（GameRenderer.cpp:648-736）的实体 AABB 拾取；`GameMode::attack/interact`（GameMode.cpp:34-45）；
`Player::attack/interact`（Player.cpp:696-731）。

## 1. 目标

1. `Game.hit_entity: Option<i32>`（与 `hit` 互斥；源 hitResult 单一类型）＋ `PickTarget` 类型别名；
2. `Game::pick_target()`（源 GameRenderer::pick）：方块采样 `pick_tile()`（含命中距离 `t`）+ 实体拾取：
   - `dist = 方块命中距离（无命中=range 5）`；`range = creative ? 12 : min(dist,3)`；`pv = look_dir*range`；
   - `aabb = player.bb.expand(pv).grow(1,1,1)`；候选除本地玩家外按 `isPickable()` 过滤（players/mobs 继承 Mob::isPickable=!removed，PrimedTnt/FallingTile 覆写，ItemEntity 不可拾取）；
   - `rr = getPickRadius()=0.1`、`bb = e.bb.grow(rr)`、`clip(from,to)`；`contains(from)` → 选中且 nearest=0（后续包含者覆盖）；
     否则 `dd = distanceTo(hit.pos)`，`dd<nearest || nearest==0` → 选中；`nearest < dist` 才覆盖（`hit=None`、`hit_entity=Some`）；
   - `Game::tick` 与 `Game::tick_remote` 均改用 `(hit, hit_entity) = pick_target()`；
3. 输入：
   - 左键：`tick_local_controls` 在 `mouse_left && hit_entity Some && miss_time==0` 时执行源 handleBuildAction 实体 ATTACK（`swing_local` → InteractPacket(Attack) → noPvP/noPvM → `player_attack`），并 `survival_stop_destroy`；按下事件命中实体时不 `start_destroy`、不设 `miss_time`；
   - 右键：命中实体 → `may_use = !interact_prevent_default`（恒 false → true）→ `interact_entity`（InteractPacket(Interact) + `player_interact`）→ `may_use` 时 `use_item`；命中方块沿用原逻辑；
4. `attack_entity`/`interact_entity`：发送 `InteractPacket{action: interact::ATTACK/INTERACT, source_id: player.entity_id, target_id}`（`send_remote` 仅联机会话）；
5. 世界侧：
   - `Game::player_attack`（源 Player::attack）：`dmg = inventory.attack_damage()`；`dmg>0` → 目标分派：Mob → `Mob::hurt_base(dmg, Some((attacker.x, attacker.z)), &mut WorldMobLevel, random)`（源 Mob::hurt；客户端早退、单机结算）；
     Player → `Player::hurt(dmg, is_hostile=false, difficulty, &mut WorldMobLevel, random)`（源 Player::hurt）；ItemEntity → `ItemEntity::hurt(dmg)`；PrimedTnt/FallingTile 无覆写（无效果）；
     `target_is_mob && !abilities.instabuild` → `item.hurt_enemy()`；count<=0 清选中槽，否则写回耐久（`set_carried_item`）；
   - `Game::player_interact`（源 Player::interact）：目标为 Mob → `Sheep::interact`（`kinds::sheep_interact`，仅羊有可观测行为；Cow/Pig/PigZombie 返回 super(false)）；
     interact 返回 false → `item->interactEnemy(mob)`（仅 `DyePowderItem`：`kinds::dye_interact_enemy`），count<=0 清选中槽否则写回；
   - `flush_mob_sounds_at(sounds, x,y,z)`：MobLevel 音效名以目标实体坐标落 `pending_sounds`（hurt/死亡音）；
6. 测试（mc-client play::remote_mesh_tests，+3 → lib 84）：
   - `pick_target_finds_entity_and_suppresses_tile_hit`：正前方 2 格的玩家被拾取（tile=None、entity=Some），视线转向后方 → 不命中；
   - `attack_entity_applies_damage_and_respects_no_pvp`：`hit_entity` + `mouse_left` + `tick()` → 目标玩家 health 20-dmg；重置目标后设 `adventure_settings.no_pvp=true` → 不再受伤；
   - `interact_entity_applies_dye_enemy`：染料（aux=1 → data=14）对 color=0 的羊 `player_interact` → 羊色 14、染料 count 5→4。

## 2. 行为规格

| # | 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|---|
| 1 | 实体拾取 | 目标玩家在正前方 2 格（y=眼高射线），yaw=0 | `pick_target` = (None, Some(tid)) | L1 |
| 2 | 转身 | yaw=180 | (None, None) | L1 |
| 3 | 单机攻击 | hit_entity=tid, mouse_left=true, tick | 目标 health = 20 - inventory.attack_damage() | L1 |
| 4 | noPvP | 重置目标 health=20, invulnerable_time=0；adventure_settings.no_pvp=true；同样输入 tick | 目标 health=20 | L1 |
| 5 | 染羊交互 | 染料 aux=1；羊 color=0；player_interact | 羊色 = !1&0xf=14；染料 count 5→4 | L1 |

## 3. 源行为笔记

- `GameRenderer::pick`（GameRenderer.cpp:648-736）：`from=getPos(a)`、`pickDirection=getViewVector(a)`、`dist = hit?hit.pos.distanceTo(from):range`；creative → range=12，否则 `if dist>3 dist=3; range=dist`；
  `pv=pickDirection*range; to=from+pv; aabb=player.bb.expand(pv).grow(1,1,1)`；`getEntities(player,aabb)`；`isPickable()` 过滤；`rr=getPickRadius(); bb=e.bb.grow(rr); p=bb.clip(from,to)`；
  `bb.contains(from)` → hovered=e, nearest=0（nearest>=0 时）；否则 `p.isHit()` → `dd=distanceTo(p.pos)`；`dd<nearest || nearest==0` → hovered；`hovered && nearest<dist` → `hitResult=HitResult(hovered)`；
- `Minecraft::handleBuildAction`（Minecraft.cpp:953-1031）：remove 且 missTime>0 → return；`player->swing()`；`isUsingItem` → return；`hitResult.type==ENTITY`：
  `isAttack` → `swing(); InteractPacket(Attack, player->entityId, target->entityId); raknetInstance->send; gameMode->attack(player, entity)`；
  `isInteract` → `if (entity->interactPreventDefault()) mayUse=false; InteractPacket(Interact,...); send; gameMode->interact(player, entity)`；
  末尾 `mayUse && isInteract` → `item && !isUsingItem` → `gameMode->useItem` + count<=0 clearSlot；
- `GameMode::attack/interact`（GameMode.cpp:34-45）：`noPvP && isPlayer → return`；`noPvM && isMob → return`；`player->attack/interact(entity)`；
- `Player::attack`（Player.cpp:719-731）：`dmg=inventory->getAttackDamage(entity)`；`dmg>0` → `entity->hurt(this,dmg)`；`item && entity->isMob() && !instabuild` → `item->hurtEnemy(mob)` + count<=0 clearSlot；
- `Player::interact`（Player.cpp:696-712）：`if (entity->interact(this)) return; item && entity->isMob()` → `item->interactEnemy(mob)` + count<=0 clearSlot；
- `Inventory::getAttackDamage`（Inventory.cpp:300-305）：`item ? item->getAttackDamage(entity) : 1`（entity 参数未用）；
- `Entity::isPickable` 默认 false；Mob/PrimedTnt/FallingTile `!removed`；`getPickRadius` 默认 0.1（无覆写）；
- `DyePowderItem::interactEnemy`（DyePowderItem.cpp:111-124）；`Sheep::interact`（Sheep.cpp:87-103）；`Cow/Pig/PigZombie::interact` 均返回 `super::interact`=false；
- `ItemInstance::hurtEnemy`（ItemInstance.cpp:142-144）→ `Item::hurtEnemy`（DiggerItem/WeaponItem/Shears 等覆写耐久消耗）；`interactEnemy`（:161-163）→ 仅 DyePowderItem 覆写。

## 4. 映射设计

- `crates/mc-client/src/play.rs`：`PickTarget` 别名；`Game.hit_entity`（两处构造初始化 + `generate` 处 `pick_target` 赋值）；
  `pick_tile`/`pick_target`/`pick`；`tick_local_controls` 左键实体攻击；右键实体交互；`attack_entity`/`interact_entity`/`interact_prevent_default`/`player_attack`/`player_interact`/`flush_mob_sounds_at`；
- 差异登记：
  1. 源 `hitResult` 为单一 struct（含 type/entity/pos/indirectHit）；Rust 用 `hit: Option<(x,y,z,face)>` 与 `hit_entity: Option<i32>` 两字段互斥表达；
     方块命中距离用现有采样 `t` 近似（源 `clip` 精确命中点 `pos`）；`indirectHit` 低头补块拾取（GameRenderer.cpp:715-735）未移植（既有差异）；
  2. 拾取每 tick（源 `GameRenderer::pick(a)` 每帧渲染；Rust 既有模型），无 `a` 插值；`aimDirection` 已在 tick 末尾按 look_dir 设置（既有）；
  3. 候选顺序 players→mobs→primed_tnts→falling_tiles，直接遍历分表（源按区块实体表顺序）；只在 bb 相交时进入（`getEntities` 用区块空间索引，语义等价）；
  4. 源按住左键每 tick 由 MouseBuildInput 触发 `handleBuildAction`：Rust 在 `tick_local_controls` 每 tick 攻击（一致）；
     但右键/使用物品仍沿用既有“按下事件触发一次”模型（源按住每 tick 重复 `useItem`/`interact`；既有输入差异）；
  5. 左键按下事件本身不直接攻击（由下一 `tick_local_controls` 执行，源同 tick 的 handleBuildAction）；命中实体时按下不设置 `miss_time`（与源 handleMouseAction isHit 分支一致）；
  6. `attack_entity` 单次 `swing_local`（源 handleBuildAction 开头 remove 分支 + 实体分支各一次 `swing()`；`Mob::swing` 在已挥动时第二次设置 swing_time=-1 无额外可观测差异）；
  7. `interactPreventDefault` 恒 false（唯一覆写 TripodCamera 未移植）；`Player::attack` 对目标 Player 用 `is_hostile=false`（攻击者为玩家，非 BaseEnemy/Arrow）；
     `Player::hurt` → `Mob::hurt_base` 经 `WorldMobLevel`（`is_client_side` 透传：联机客户端早退、单机结算）；`MobLevel::play_sound` 仅名字（既有简化）→ 以目标坐标 `(x,y,z)` 注入 `pending_sounds`（源 `y - heightOffset` 未减，差异）；
  8. `Entity::hurt` 目标：ItemEntity 仅 `hurt(dmg)`；PrimedTnt/FallingTile 未覆写 → 无效果；攻击 ItemEntity 实际不可达（isPickable=false），仅为忠实保留；
  9. `Player::interact` 只实现已移植的 `Sheep::interact`/`DyePowderItem::interactEnemy`；Cow/Pig/PigZombie 源返回 false（无副作用）；TripodCamera/HangingEntity 等 `interact` 未移植（不可拾取/未移植）；
  10. `InteractPacket` 仅在 `remote` 存在时发送（单机无 raknetserver；源 `raknetInstance->send` 单机无接收方）；未新增 loopback 包测试（`InteractPacket` 编解码/服务端 handler 已有测试覆盖）；
  11. 目标玩家索引 pi 与本地 player_index 共存时 `std::mem::replace` 占位安全（仅当 target_id 非本地时进入；同 id 不允许）；
  12. `Game::pick()` 仍返回方块部分（既有调用/测试兼容）；新路径用 `pick_target()`；
  13. 源 `Entity::getPos(a)` 为眼高参考位置（`y + heightOffset`）；Rust `camera()` 沿用既有 `y + EYE_HEIGHT`，实体拾取用同一 `from`（保持既有相机语义）。
- **reEntries 关闭（结构性等价，无代码）**：
  源 `MultiPlayerLevel::reEntries` 仅在 (a) `addEntity` 的 `super::addEntity` 返回 false，或 (b) `entityRemoved(e)` 中 `forced.contains(e) && e->isAlive()` 时入队；
  但 `Level::addEntity`（Level.cpp:1004-1029）`bool forced = true;` 恒进入该分支并 `return true`；(b) `entityRemoved` 唯一调用点是 `Level::tickEntities`（Level.cpp:1375），条件 `e->removed && (!isPlayer || reallyRemoveIfPlayer)`，且 `Entity::isAlive()`（Entity.cpp:754-757）= `!removed` → 恒 false → 仅 `forced.erase(e)`。
  故源 0.6.1 构建下 `reEntries` 恒为空、重加循环（MultiPlayerLevel.h:57-66）永无可执行项；Rust 无对应重加路径亦无可观测差异。
- unsafe：无。新依赖：无。

## 5. 验收标准

- [x] `pick_target` 实体拾取（AABB clip/contains、pickable 过滤、dist/range 判定、覆盖方块命中）；
- [x] 输入：左键实体攻击（每 tick、missTime/noPvP/noPvM/useItem 守卫）、右键实体交互 + mayUse/useItem；
- [x] `Player::attack/interact` 世界侧（Mob/Player/Item 伤害、sheep/dye 交互、item hurtEnemy/interactEnemy、清槽/写回）；
- [x] 3 项新单元测试通过；全量回归通过；fmt/clippy/golden 通过；
- [x] reEntries 不可达分析记录；证据回填本卡与 `progress.md`。

## 6. 差异记录

见 §4。

## 7. 证据

| 项 | 结果 |
|---|---|
| 范围 | 阶段 4c 后续-25：实体攻击/交互路径；reEntries 不可达等价关闭 |
| 实现 | `play.rs`：`PickTarget`、`hit_entity`、`pick_tile/pick_target`、输入分支、`attack_entity/interact_entity/player_attack/player_interact/flush_mob_sounds_at` |
| 测试 | `mc-client --lib` **84/84**（+3：pick 实体、attack/noPvP、dye 交互）；`cargo test -j 2 -p mc-client -p mc-world -p mc-net` 全绿（exit 0） |
| 构建 | `cargo fmt --all -- --check`、`cargo clippy -p mc-client -p mc-world -p mc-net --all-targets --all-features -- -D warnings` 通过；`python tools/golden/verify.py`（files=203）通过 |
| 后续 | 差异 5 的 animateTick 环境粒子/音效 / RenderChunk 16³ y 子块与每帧重建预算 |
