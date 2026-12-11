---
id: PORT-WORLD-035
title: Mob travel 摩擦移动 + aiStep 骨架（水/岩浆/地面摩擦/跳跃，L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/travel.rs
  - crates/mc-world/tests/golden_mob_travel.rs
depends_on: [PORT-WORLD-034]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

移植 `Mob::travel(xa, ya)`（水/岩浆/地面三分支摩擦与重力）与 `Mob::aiStep()` 骨架
（isImmobile 清零/jumping 分支/输入衰减/walkingSpeed modifier 包装/travel 调用）。
move 碰撞几何复用 entity_move.rs（022/023）的 CollisionLevel 抽象。

## 2. 行为规格（Spec）

### 2.1 travel(xa, ya)（源 Mob.cpp:558-626）

| 分支 | 语义 |
|---|---|
| 水 | yo=y；moveRelative(xa, ya, 0.02)；move(xd,yd,zd)；xd/yd/zd *= 0.80；yd -= 0.02；horizontalCollision && isFree(xd, yd+0.6-y+yo, zd) → yd=0.3 |
| 岩浆 | 同水但 *= 0.50、yd -= 0.02 |
| 地面/空气 | friction=0.91；onGround → friction=0.6*0.91（脚下 tile friction*0.91 覆盖，本卡默认 tile 无摩擦数据 → 0.546）；friction2=(0.6²·0.91²·0.6·0.91)/(friction³)；moveRelative(xa, ya, onGround ? walkingSpeed*friction2 : flyingSpeed)；friction 重取 0.91/0.546；onLadder → fallDistance=0、yd<-0.15 钳、sneaking&&yd<0 → 0；move(...)；水平碰撞+梯子 → yd=0.2；yd -= 0.08；yd *= 0.98；xd/zd *= friction |

### 2.2 aiStep 骨架（源 :688-757 的可 headless 部分）

| 项 | 语义 |
|---|---|
| isImmobile（health<=0） | jumping=false、xxa=0、yya=0、yRotA=0 |
| jumping | inWater → yd+=0.04；inLava → yd+=0.04；onGround → jumpFromGround()（yd=0.42） |
| 输入衰减 | xxa *= 0.98；yya *= 0.98；yRotA *= 0.9 |
| 速度包装 | normalSpeed 暂存 → walkingSpeed *= getWalkingSpeedModifier()(0.7) → travel(xxa, yya) → 恢复 |
| 推挤 | level->getEntities（依赖实体列表）→ 035 省略（登记） |

### 2.3 依赖

- isInWater/isInLava/onLadder/isFree：level 查询经 trait `TravelLevel`
  （check_in_water/check_in_lava/on_ladder/is_free/get_tile_friction）。
- move：entity_move::entity_move（EntityState 几何）。

## 3. 源行为笔记

- 地面默认摩擦 0.546（0.6*0.91）；friction2 在默认摩擦下 = (0.6³·0.91⁵)/(0.546³) ≈ 0.9898（归一化使默认地面速度≈空中速度×walkingSpeed）。
- 水分支 moveRelative 速度固定 0.02（与 onGround 无关）。
- yd 重力 -0.08 只在地面/空气分支；水/岩浆是 -0.02 浮力反向。
- yd *= 0.98 只在地面/空气分支。
- travel 的 move 传入的是**当前 xd/yd/zd**（moveRelative 已叠加）。
- aiStep 的 xxa/yya 是**移动输入**（AI 每帧设置后衰减）。

## 4. 映射设计

- `pub struct MobTravelState`（复用 EntityState 字段 + friction 环境值）——直接以 Mob 的 entity 字段构造 EntityState。
- `impl Mob { fn travel(&mut self, level: &impl TravelLevel, xa, ya) }` 与
  `fn ai_step(&mut self, level, jumping_env)`。
- 摩擦系数计算抽纯函数 `fn ground_friction2(friction: f32) -> f32`（可 L1 对拍）。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [ ] golden ground_friction2 数值（默认 0.546 → friction2 精确 f32 位模式）；
- [ ] travel 水分支（0.80 衰减/yd-0.02、moveRelative 0.02）；
- [ ] travel 岩浆分支（0.50 衰减）；
- [ ] travel 地面分支（yd -= 0.08 → *= 0.98、xd *= friction、moveRelative 速度=walkingSpeed*friction2）；
- [ ] aiStep（isImmobile 清零/jumping 水中+0.04/地面 yd=0.42/输入衰减 0.98·0.9/速度包装恢复）；
- [ ] 变异测试 ≥6 个（水衰减 0.80→0.90、岩浆 0.50→0.80、重力 0.08→0.09、friction2 公式错、
      jumpFromGround 0.42→0.4、aiStep 恢复 walkingSpeed 漏）；
- [ ] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 脚下 tile friction | Tile::tiles[t]->friction | trait 返回默认 0.6 | tile friction 表属 tile 卡（默认值锁定基岩 0.6） |
| onLadder | level->getTile == ladder | trait | ladder tile id 属 tile 表（已有） |
| aiStep 推挤 | level->getEntities | 省略 | 实体列表属 level 层 |
| move 副作用 | checkFallDamage/音效/entityInside | MoveResult 由调用方处理（022 设计） | 副作用剥离 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_mob_travel`：15/15 通过（ground_friction2=1.0 归一化（默认摩擦下分子=分母）+ 水分支 0.80 衰减/yd-0.02 + 岩浆 0.50 + 地面重力 -0.08*0.98 + 地面输入速度 walkingSpeed*f2*friction + aiStep isImmobile 清零/跳跃（地面 0.42/水中 +0.04）/输入衰减 0.98/walkingSpeed 恢复 + 6 变异） |
| fmt / clippy | --check / -D warnings 全绿（jumping 水/岩浆同体合并，与源 :718-721 一致） |
| test | mc-core / mc-world / mc-client 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6 捕获：水衰减 0.80、岩浆 0.50、重力 0.08、jumpFromGround 0.42、friction2 公式、walkingSpeed 恢复 |
| 关键发现 | friction2 在默认地面摩擦下 **恒等于 1.0**：分子 (0.6³·0.91³) = friction³（0.546³）——源设计使默认地面速度=空中速度×walkingSpeed；仅特殊 tile 摩擦（冰 0.6→0.98 等）时偏离 |
| 关键发现 | Mob::new 的 yRot = random*2π（源 :82）——travel 测试需固定朝向（move_relative 的三角依赖 yRot） |
| 已知未覆盖 | aiStep 推挤（level->getEntities 实体列表）、updateAi 的注视（level 查询）、脚下 tile friction 表（trait 默认 0.6）、tile friction 特殊值（冰/灵魂沙）属 tile 卡 |
