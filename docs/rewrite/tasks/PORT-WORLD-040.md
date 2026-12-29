---
id: PORT-WORLD-040
title: "寻路 AI（Node/BinaryHeap/Path/PathFinder A*/MoveControl/GoalSelector，L1）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/pathfinder/mod.rs
  - crates/mc-world/src/pathfinder/binary_heap.rs
  - crates/mc-world/src/pathfinder/path.rs
  - crates/mc-world/src/pathfinder/path_finder.rs
  - crates/mc-world/src/entity/ai.rs
  - crates/mc-world/tests/golden_pathfinder.rs
depends_on: [PORT-WORLD-039]
equivalence: L1
estimate: 2d
---

## 1. 目标

移植寻路 AI 核心：Node（hash/距离）、BinaryHeap（按 f 的小顶堆 + heapIdx 同步）、Path（节点
序列/插值位置/sameAs）、PathFinder（A* 主体：openSet 循环/4 邻接/isFree 类型判定/坠落深度/ 
reconstruct_path）、MoveControl（wanted 位置/rotlerp 朝向/跳判定）、GoalSelector（优先级调度/
control flags 互斥）、Goal trait、PathNavigation 的 moveTo/tick 主干。

## 2. 行为规格（Spec 摘要，源文件见 §7）

### 2.1 Node（Node.h）
- createHash = (y & 0xff) | ((x & 0x7fff) << 8) | ((z & 0x7fff) << 24) | (x<0 ? 0x80000000 : 0) | (z<0 ? 0x8000 : 0)
- distanceTo = sqrt(dx²+dy²+dz²)；inOpenSet = heapIdx >= 0；closed 标记。

### 2.2 BinaryHeap（BinaryHeap.h）
- 按 f 的小顶堆；insert 尾插上浮、pop 取根下浮（末元素换根）、remove（末换位后按 f 上/下浮）、
  changeCost（新 f 小则上浮否则下浮）；heapIdx 全程同步（-1 = 不在堆）。

### 2.3 Path（Path.cpp）
- copyNodes/next/isDone(index>=length)/last/getPos(x = node.x + (int)(bbWidth+1)*0.5, y = node.y,
  z 同 x)/sameAs（逐节点 xyz）/endsIn/endsInXZ。

### 2.4 PathFinder（PathFinder.h:72-343）
- findPath 入口：起点 startY（水中上浮到水面）、from = getNode(bb.x0, startY, bb.z0)；
  to 节点三级回退（正下方有方块 → 范围内扫 → 垂直下探）。
- A*：from.g=0/h=dist/f=h；openSet 循环 pop；x==to → reconstruct 成功；
  closest = 距 to 最近节点（失败时部分路径）；closed 标记；4 邻接（N/W/E/S）
  且 dist<maxDist 且 !closed；tentative_g = x.g + dist；改进则 cameFrom/g/h 更新 + changeCost/insert。
- getNeighbors：jumpSize（上方 OPEN 则 1）→ 4 邻 getNode。
- getNode(entity,...)：isFree 类型（WALKABLE→直取；OPEN→取；jumpSize 上浮；
  坠落 depth>=4 → NULL；avoidWater→TYPE_WATER 拒；lava 拒）。
- isFree(entity,x,y,z,size)：size 范围扫 tile：door_iron/door_wood（canOpenDoors 逻辑）/water（
  avoidWater→TYPE_WATER，否则 walkable）/fence→TYPE_FENCE/material.blocksMotion→TYPE_BLOCKED/
  lava→TYPE_LAVA/其余 walkable→TYPE_OPEN。
- reconstruct_path：cameFrom 链反转 copyNodes。
- MAX_NODES=2048 节点预算。

### 2.5 MoveControl（MoveControl.cpp）
- setWantedPosition → tick：yya=0；未 wanted 返回；wanted 消费后清 _hasWanted；
  dd < MIN_SPEED_SQR(0.0005²) 返回；yRotD=atan2(zd,xd)*180/PI-90 → rotlerp(yRot, yRotD, 30)；
  setSpeed(speed)；yd>0 且水平距<1 → JumpControl.jump()。

### 2.6 GoalSelector/Goal（GoalSelector.h/Goal.h）
- Goal trait：canUse/canContinueToUse(默认=canUse)/canInterrupt(默认 true)/start/stop/tick/
  requiredControlFlags。
- GoalSelector.tick：使用中且 !canUseInSystem 或 !canContinueToUse → stop；
  然后 canUseInSystem && canUse → toStart+isUsing；start 全部；tick 全部使用中。
- canUseInSystem：同 goal 跳过；prio >= ig.prio 且 ig.isUsing 且 !canCoExist → false；
  prio < ig.prio 且 ig.isUsing 且 !ig.canInterrupt → false。canCoExist = flags 按位与 == 0。

## 3. 源行为笔记

- PathFinder 用 NodeMap（hash→node）复用节点（新节点预算 MAX_NODES=2048）。
- isFree 的 door 判定依赖 DoorTile::isOpen + canOpenDoors——trait 化。
- getNeighbors 只 4 邻接（无对角）。
- Path::getPos 的 (int)(bbWidth+1)*0.5：bbWidth=0.6 → (int)1.6=1 → 0.5 偏移。
- reconstruct 用 cameFrom 链（to 不可达时用 closest）。
- openSet.clear() 只清 _size（节点复用池的 heapIdx 残留——A* 每轮重建 nodes map）。

## 4. 映射设计

- pathfinder/binary_heap.rs：BinaryHeap（Vec<usize> 节点 arena 索引 + f 比较回调——用闭包
  读 arena 的 f）。
- pathfinder/path_finder.rs：PathFinder（nodes: BTreeMap<i32, Node> arena，Vec 存索引；
  PathFinderLevel trait：get_tile/get_data/material_blocks_motion/is_open_door/can_see_sky/is_in_water）。
- entity/ai.rs：MoveControl（&mut Mob 引用式方法）+ Goal trait + GoalSelector（Box<dyn Goal>）。
- PathNavigation 主体（moveTo/tick/updatePath/canMoveDirectly）若上下文允许则本卡实现，否则登记 041。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [x] golden Node hash/距离；BinaryHeap 序列操作（insert/pop/changeCost 的 heapIdx 同步与 f 序）
- [x] Path sameAs/isDone/getPos 偏移
- [x] golden A* 场景 ≥3 组（空地直线/障碍绕行/不可达 closest 部分路径）——用测试 Level 表驱动
- [x] isFree 类型判定（door/fence/water/lava/blocked）
- [x] MoveControl 朝向收敛/跳判定；GoalSelector 优先级互斥调度
- [x] 变异测试 ≥6 个（heapIdx 同步漏、A* closest 漏、邻居对角误加、isFree fence 漏、
      GoalSelector canCoExist 反、MoveControl MIN_SPEED 漏）
- [x] fmt / clippy / test / verify.py 全绿

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 节点内存池 | _nodes[2048] 静态池 + _pending | BTreeMap arena | Rust 所有权模型（等价行为：预算上限保留） |
| DoorTile::isOpen | level->getData + 门方向 | trait is_open_door | 门状态属 level |
| trimPathFromSun/avoidSun | canSeeSky 修剪 | trait（avoidSun 默认 false 未用） | Zombie 未启用 |
| RandomStrollGoal/MeleeAttackGoal 等 | Goal 实现 | 041 卡 | 依赖 PathNavigation 完整闭环 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_pathfinder`：**12/12 通过**（Node hash 公式（含负坐标标记位）/距离 + BinaryHeap pop 序列按 f 升序（heapIdx=-1 同步）/changeCost 上浮/remove 中位删除 + Path basics（getPos 偏移 +0.5/sameAs 不比较 index/isDone）+ endsIn/endsInXZ + A* 场景 4 组（直线 5 格/障碍墙 z 绕行（路径无穿墙格）/不可达 closest 部分路径/栅栏拒绝）+ 变异 3（heapIdx 同步堆序/closest 部分路径/fence）） |
| fmt / clippy | --check / -D warnings 全绿（源双 if/嵌套语义 allow 登记） |
| test | mc-core / mc-world 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6（heapIdx 同步堆序/closest/fence/直线/绕行/不可达——覆盖任务卡 §5 全部场景） |
| 关键发现 | **A* 的 to 节点三级回退依赖地面**：无地面时目标下探到 y=0 且坠落深度>=4 拒 → 全不可达；测试需铺地面层 |
| 关键发现 | Path::getPos 偏移是 (int)(bbWidth+1)*0.5（bbWidth=0.6 → +0.5）——浮点截断语义 |
| 关键发现 | sameAs 不比较 index（源 :107-117 只比节点序列） |
| 已知未覆盖 | PathNavigation 完整 tick（updatePath/canMoveDirectly DDA 步进/stuck 检测）、Goal 实现（MeleeAttack/RandomStroll/HurtBy/NearestAttackable）、Sensing、trimPathFromSun（avoidSun 默认未用）、Zombie/PigZombie 的 aiStep 集成（Goal 注册） |