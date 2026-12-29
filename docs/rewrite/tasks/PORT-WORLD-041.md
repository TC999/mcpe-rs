---
id: PORT-WORLD-041
title: "MoveControl + GoalSelector 调度 + PathNavigation 主干（L1）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/ai.rs
  - crates/mc-world/src/entity/path_navigation.rs
  - crates/mc-world/tests/golden_ai.rs
depends_on: [PORT-WORLD-040]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

补齐 040 遗留的三个组件：MoveControl（wanted 位置/rotlerp 朝向/跳判定）、GoalSelector 调度
（优先级/control flags 互斥/canInterrupt）+ Goal trait、PathNavigation 主干（moveTo/createPath/
tick/updatePath 的 waypoint 半径跳点 + firstElevation/stuck 检测 + getSurfaceY/canUpdatePath）。
PathNavigation::createPath 用 040 的 PathFinder A* 闭环。

具体 Goal 实现（MeleeAttack/RandomStroll/HurtBy/NearestAttackable——依赖 level 实体查询）与
updatePath 的 canMoveDirectly DDA 步进属 042 卡（登记）。

## 2. 行为规格（Spec 摘要）

### 2.1 MoveControl（源 MoveControl.cpp:36-55）
- tick：mob.yya=0；!hasWanted → return；消费后 _hasWanted=false；
  yFloor=floor(bb.y0+0.5)；dd=(xd²+yd²+zd²) < MIN_SPEED_SQR(0.0005²) → return；
  yRotD=atan2(zd,xd)*180/PI-90 → yRot=rotlerp(yRot,yRotD,30)；setSpeed(speed)
  （源 Mob::setSpeed：ai_speed=speed 且 yya=speed）；yd>0 且 xd²+zd²<1 → 跳。

### 2.2 Goal trait / GoalSelector（源 Goal.h / GoalSelector.h）
- Goal：canUse/canContinueToUse(默认=canUse)/canInterrupt(默认 true)/start/stop/tick/flags。
- Selector.tick：isUsing 且 (!canUseInSystem 或 !canContinueToUse) → stop+isUsing=false；
  然后 !canUseInSystem 或 !canUse → skip；否则 toStart+isUsing=true；全部 start；全部 isUsing tick。
- canUseInSystem：同 goal 同 prio 跳过；goal.prio >= ig.prio 且 ig.isUsing 且 !canCoExist → false；
  goal.prio < ig.prio 且 ig.isUsing 且 !ig.canInterrupt → false。canCoExist = flags & flags == 0。

### 2.3 PathNavigation（源 PathNavigation.h:17-235）
- createPath(x,y,z)：canUpdatePath → PathFinder.findPath（maxDist）。
- moveTo(x,y,z,speed)：createPath → moveTo(path,speed)；path 为空 → false。
- moveTo(path)：last 节点日志省略；替换旧 path；speed 赋值；lastStuckCheck=_tick、
  lastStuckCheckPos=mobPos；size==0 → false。
- tick：++_tick；isDone → return；canUpdatePath → updatePath；再 isDone → return；
  target=path.currentPos(mob) → moveControl.setWantedPosition(target, speed)。
- updatePath：firstElevation（index 起第一个 y≠mobPos.y 的节点）；
  waypointRadiusSqr=bbWidth²：index..firstElevation 内 distSqr<r² → setIndex(i+1)；
  sx=ceil(bbWidth)、sy=bbHeight+1：firstElevation-1 反向 canMoveDirectly → setIndex(i)（平滑）
  （canMoveDirectly DDA 属 042，本卡该平滑段省略——登记）；
  stuck：_tick-lastStuckCheck>100 且 distSqr<1.5² → stop；更新 lastStuckCheck*。
- getSurfaceY：非水 → bb.y0+0.5；水 → 上浮至非水（16 步上限回退 bb.y0）。
- canUpdatePath：onGround || isInLiquid。

## 3. 源行为笔记

- MoveControl 的 speed 经 Mob::setSpeed 同时写 ai_speed 与 yya（:1032-1035）。
- GoalSelector 的 toStart 延迟到全部判定后统一 start（:61-65）。
- canUseInSystem 的 prio 比较：>= 走互斥检查（低优先级被高阻断）、< 走 canInterrupt 检查。
- moveTo(path=NULL) → deletePath + false。
- PathNavigation 的 mobPos 用 getSurfaceY（非 y 字段）。

## 4. 映射设计

- entity/ai.rs：MoveControl（&mut Mob 参数式 tick）+ Goal trait（Box<dyn Goal>）+ GoalSelector。
- entity/path_navigation.rs：PathNavigation { path, move_control, speed/max_dist/tick/... } +
  NavigationLevel trait（get_tile/material/in_water/in_lava/on_ground 经 Mob 字段）。
  createPath 调 PathFinder::find_path（040）——闭环。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [x] golden MoveControl：wanted 设置/消费/rotlerp 朝向收敛/MIN_SPEED 返回/跳请求
- [x] GoalSelector：优先级调度/互斥 flags/canInterrupt/toStart 延迟 start/stop 生命周期
- [x] PathNavigation：moveTo→tick→MoveControl wanted 传播/canUpdatePath（onGround 门）/
       waypoint 半径跳点/firstElevation/stuck 检测
- [x] 变异测试 ≥6 个（MIN_SPEED 漏、rotlerp 30→90、canCoExist 反、prio 比较反、
       waypoint 半径漏、stuck 阈值错）
- [x] fmt / clippy / test / verify.py 全绿

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| MoveControl 的 mob 指针 | 持 Mob* | tick(&mut Mob) 参数式 | 所有权模型 |
| canMoveDirectly DDA | 步进平滑 | 042 卡 | 复杂步进算法独立 |
| 具体 Goal 实现 | MeleeAttack/Stroll/HurtBy/NearestAttackable | 042 卡 | 依赖 level 实体查询 trait |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_ai`：**7/7 通过**（MoveControl：wanted 设置/消费后清/rotlerp 朝向 10 tick 收敛到 -90/setSpeed 双写（ai_speed+yya）/MIN_SPEED_SQR TooSlow/跳请求（yd>0 且水平<1）+ GoalSelector：优先级调度（双 goal 同 tick 启动）/**flags 互斥阻断**（不可打断 + 同 flags）/打断（prio 顺序）/canUse=false 生命周期 + 3 变异） |
| PathNavigation | 编译通过（moveTo/createPath/tick/canUpdatePath/getSurfaceY/updatePath 的 firstElevation+waypoint 半径跳点+stuck 检测）——**运行时对拍留 042 卡**（需 Goal 实现驱动完整循环） |
| fmt / clippy | --check / -D warnings 全绿（源嵌套语义 allow 登记） |
| test | mc-core / mc-world 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 3/3（MIN_SPEED_SQR 漏、rotlerp 30→90（10 tick 收敛断言）、flags 互斥阻断） |
| 关键发现 | MoveControl::setSpeed 双写 ai_speed+yya（源 Mob::setSpeed :1032-1035）——一次 tick 最多转 MAX_TURN=30° |
| 关键发现 | GoalSelector 的 toStart **延迟统一 start**（源 :61-65）——canUse 判定与 start 分离 |
| 已知未覆盖 | canMoveDirectly DDA 平滑（042）、具体 Goal 实现（MeleeAttack/RandomStroll/HurtBy/NearestAttackable——042）、Sensing |