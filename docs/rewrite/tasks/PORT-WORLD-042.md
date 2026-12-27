---
id: PORT-WORLD-042
title: "具体 Goal 实现（MeleeAttack/RandomStroll/HurtBy/NearestAttackable）+ canMoveDirectly DDA"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/ai.rs
  - crates/mc-world/src/entity/path_navigation.rs
  - crates/mc-world/src/entity/mob.rs
  - crates/mc-world/tests/golden_goals.rs
depends_on: [PORT-WORLD-041]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

补齐 041 登记的两个缺口：

1. 具体 Goal 实现：MeleeAttackGoal / RandomStrollGoal（含 RandomPos::getPos）/
   HurtByTargetGoal / NearestAttackableTargetGoal（含 TargetGoal 基类），
   需要 level 实体查询（getNearestPlayer / getMob / canSee / getWalkTargetValue / doHurtTarget）。
2. PathNavigation::updatePath 的 canMoveDirectly DDA 步进平滑段（含 canWalkOn / canWalkAbove）。

## 2. 行为规格（Spec 摘要）

### 2.1 canMoveDirectly（PathNavigation.h:237-287）
- dir = stop - start（仅 x/z）；distSqr < 0.00001 → false；
- 归一化后 sx+=2、sz+=2 先做一次 canWalkOn（宽安全区），随后 sx-=2、sz-=2；
- deltaX = 1/|dirX|、deltaZ = 1/|dirZ|；maxX/maxZ 起点按 dir 符号 +1 后除以 dir；
- 沿主方向步进（maxX < maxZ 走 X，否则走 Z），每步 canWalkOn；
- canWalkOn：canWalkAbove + 脚下必须非空气、水（非水生）拒、岩浆拒；
  方向过滤 `dirX*goalDirX + dirZ*goalDirZ < 0` 跳过身后格；
- canWalkAbove：区域内非空气且 blocksMotion → false。

### 2.2 MeleeAttackGoal（MeleeAttackGoal.h:14-92）
- flags = Move|Look；
- canUse：getTarget 为空 → false；attackType != 0（非玩家路径）→ false；createPath(target) 空 → false；
- canContinueToUse：同上目标校验；trackTarget=false 时额外要求 !navigation.isDone()；
- start：navigation.moveTo(path, speed, false)；
- stop：target=NULL、navigation.stop()；
- tick：trackTarget 或 sensing.canSee → moveTo(target, speed)；attackTime = max(attackTime-1,0)；
  distanceToSqr(target.x, target.bb.y0, target.z) > (bbWidth*2)² → return；attackTime > 0 → return；
  attackTime = 20；doHurtTarget(target)。

### 2.3 RandomStrollGoal（RandomStrollGoal.h:15-51 + RandomPos.h:29-68）
- flags = Move；
- canUse：noActionTime >= 20*5 → false；random.nextInt(120) != 0 → false；
  RandomPos::getPos(10, 7) 采样 10 次取 getWalkTargetValue 最大者；
- canContinueToUse：!navigation.isDone()；
- start：navigation.moveTo(wanted, speed)。

### 2.4 TargetGoal / HurtBy / NearestAttackable
- TargetGoal::canContinueToUse：目标空 / 不活 / 距离 > within² / (mustSee 且看不见) → false；
- TargetGoal::canAttack：自指拒、不活拒、垂直不相交拒（bb.y1<=mob.bb.y0 || bb.y0>=mob.bb.y1）、
  玩家且 invulnerable 且 !allowInvulnerable 拒、mustSee 且看不见拒；
- HurtByTargetGoal(16, false)：canUse = canAttack(getLastHurtByMob(), true)；start = setTarget(lastHurtByMob)；
- NearestAttackableTargetGoal(targetType=1, 16, 0, true)：randomInterval 掷骰 →
  getNearestPlayer(within) → canAttack(.., false) → start = setTarget。

## 3. 源行为笔记

- RandomPos 的 xzDist=10 采样范围是 `nextInt(20)-10`，yDist=7 是 `nextInt(14)-7`（不是 13/7）。
- MeleeAttackGoal 的近战半径是 (bbWidth*2)²，默认 bbWidth=0.6 → 1.44。
- 冷却 20 tick，且归零当 tick 会立即再次命中（先减后判）。
- TargetGoal 的 within=16 同时用于 canContinueToUse 与 NearestAttackable 的 getNearestPlayer。

## 4. 映射设计

- entity/ai.rs：新增 `GoalLevel` trait（nearest_player / mob_by_id / can_see / walk_target_value /
  hurt_target）、`GoalTarget` 快照、`GoalContext`（mob + level + navigation + path_finder）；
  Goal trait 增加 `*_ctx` 变体（默认回退无上下文方法，保持 041 用例兼容）；
  GoalSelector::tick_ctx 与 tick 调度顺序完全一致。
- entity/path_navigation.rs：updatePath 接入 can_move_directly / can_walk_on / can_walk_above；
  新增 create_path_to_target（源 createPath(Mob*) 的等价，坐标 +0.5 / bb.y0+0.5）。
- entity/mob.rs：Mob 增加 `random: Random` 字段（源 Mob::random 实体级 MT 状态）。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [x] golden MeleeAttack：无目标/attackType!=0 拒绝、有路启动、近战半径命中、20 tick 冷却、超距不命中
- [x] golden RandomStroll：noActionTime 门、nextInt(120) 门、10 次采样取最大 walkTargetValue
- [x] golden 目标 goal：HurtBy start/stop、垂直不相交拒、无敌玩家跳过、mustSee 门
- [x] canMoveDirectly：直线平滑到末节点、墙前停、水/岩浆拒、零距离拒
- [x] 变异测试 ≥4（近战半径 (bbWidth*2)²、自指排除、零距离拒、带上下文 flags 互斥）
- [x] fmt / clippy -D warnings / test / verify.py 全绿

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| Goal 的 mob/level 指针 | Goal 持 Monster*/Level* | GoalContext 借用注入 | 所有权模型 |
| 实体目标 | Mob* | GoalTarget 快照（id/坐标/血量/玩家/无敌） | 避免裸指针网（ADR-003 待决） |
| alertSameType | 源已注释掉（HurtByTargetGoal.h:27-35） | 保存字段但无效果 | 锁定源行为 |
| Sensing 缓存 | seen/unseen 集合 | 直接调 level.can_see（无缓存） | 缓存属 Sensing 卡 |
| AttackType 类型过滤 | Java 版 isAssignableFrom | 源 C++ 已是 `!mob->isPlayer()` 短路 | 按源实现 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_goals`：**20/20 通过** |
| 变异测试 | 4/4 捕获（近战半径用 bbWidth*2、自指排除、零距离拒、tick_ctx flags 互斥） |
| 回归 | `cargo test -p mc-world`：全部套件 0 失败（含 041 的 7 条 AI 用例） |
| fmt / clippy | `cargo fmt --all` / `cargo clippy -p mc-world --all-targets -- -D warnings` 全绿 |
| verify.py | files=168, inputs=1, generator=golden@PORT-WORLD-025 |
| 已知未覆盖 | Sensing 缓存、PathfinderMob::updateAi 主干（Goal 注册到 Zombie 构造）、BreakDoorGoal |
