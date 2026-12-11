---
id: PORT-WORLD-032
title: Entity 基座（字段/构造/setPos/turn/moveRelative/baseTick/旋转/距离/NBT，L1/L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/mod.rs
  - crates/mc-world/tests/golden_entity_base.rs
depends_on: [PORT-WORLD-026]
equivalence: L1
estimate: 2d
---

## 1. 目标

移植 `Entity` 基座（Entity.h 字段全集 + Entity.cpp 的纯逻辑方法）：构造默认值、setPos（AABB
重算）、turn/interpolateTurn（±90 钳制）、moveRelative（yRot 三角函数速度合成）、distanceTo/
distanceToSqr、push（实体推挤）、baseTick（onFire 计数/水状态/outOfWorld）、checkFallDamage/
causeFallDamage、lerpTo/lerpMotion、shouldRenderAtSqrDistance、saveWithoutId/load
（Pos/Motion/Rotation ListTag + FallDistance/Fire/Air/OnGround，NBT L0）。

move 碰撞主体已由 PORT-WORLD-022/023（entity_move/level_clip）覆盖；getCubes/isInWater 等
Level 查询经 trait `EntityLevel` 抽象；SynchedEntityData 基类返回 NULL（Mob 卡处理）。

## 2. 行为规格（Spec）

### 2.1 构造默认值（源 Entity.cpp:15-72）

bbWidth=0.6、bbHeight=1.8、heightOffset=0、slide=true、airCapacity=airSupply=TOTAL_AIR_SUPPLY=300
（15*20）、flameTime=1、nextStep=1、makeStepSound=true、entityId=++entityCounter、其余 false/0；
构造尾 setPos(0,0,0) + _init()（xo/yO/zo=x/y/z、rotO=rot、onFire=0、removed=false、fallDistance=0）。

### 2.2 核心方法（源 Entity.cpp）

| 方法 | 语义 | 源 |
|---|---|---|
| setPos(x,y,z) | x/y/z 赋值；bb.set(x-w/2, y-heightOffset+ySlideOffset, z-w/2, x+w/2, y-heightOffset+ySlideOffset+h, z+w/2) | :391-399 |
| setRot(yRot,xRot) | rot 与 rotO 同赋 | :435-439 |
| turn(xo,yo) | yRot += xo*0.15；xRot -= yo*0.15；钳 ±90；rotO += 差值 | :441-453 |
| interpolateTurn | 同 turn 但不更新 rotO 累加（只 yRotO/xRotO 不动） | :455-461 |
| moveRelative(xa,za,speed) | dist=sqrt(xa²+za²)；<0.01 return；<1→1；dist=speed/dist；xd += xa*dist*cos(yRot) - za*dist*sin(yRot)；zd += za*dist*cos + xa*dist*sin | :575-590 |
| distanceToSqr(x2,y2,z2) | 平方和 | :623-629 |
| push(e) | dd=absMax(xa,za)（Mth::absMax：|a|>=|b|?a:b）；>=0.01 → 归一化 ×0.05×(1-pushthrough)，双向 push | :643-669 |
| push(xa,ya,za) | xd/yd/zd += | :671-676 |
| baseTick | tickCount++；walkDistO/xo/yo/zo/rotO 快照；isInWater（level）→ 水花+fallDistance=0+wasInWater=true+onFire=0；else wasInWater=false；客户端 onFire=0；服务端 onFire>0：fireImmune→-4 钳 0，else onFire%20==0→hurt(1)，onFire--；isInLava→lavaHurt（hurt(4)+onFire=30*20）；y<-64→outOfWorld（remove）；firstTick=false | :468-534 |
| lavaHurt | fireImmune 无操作；else hurt(4) + onFire=30*20=600 | :801-807 |
| burn(dmg) | !fireImmune → hurt(dmg) | :813-817 |
| checkFallDamage(ya,onGround) | onGround：fallDistance>0 → causeFallDamage(fallDistance)、fallDistance=0；else ya<0 → fallDistance -= ya | :541-564 |
| causeFallDamage | 空实现（基类） | :566-568 |
| lerpTo | setPos+setRot | :764-768 |
| lerpMotion | xd/yd/zd 赋值 | :775-780 |
| shouldRenderAtSqrDistance(d) | size=bb.getSize()*64*viewScale；d < size² | :737-742 |
| isAlive | !removed | :754-757 |
| getShadowHeightOffs | bbHeight/2 | :749-752 |
| getHeadHeight（基类） | 0 | :570-573 |
| getPickRadius | 0.1 | :770-773 |

### 2.3 NBT（源 :823-893）

| 项 | 语义 |
|---|---|
| save | putInt("id") + saveWithoutId：Pos/Motion/Rotation 三个 Float ListTag（x,y,z / xd,yd,zd / yRot,xRot）+ FallDistance float + Fire/Air short + OnGround bool + addAdditionalSaveData（子类钩子） |
| save 前置 | removed 或 type==0 → false |
| load | Pos/Motion/Rotation List 读回；Motion 分量 |v|>10 → 0；Pos 钳 [padding, LEVEL_WIDTH-padding]（padding=bbWidth/2+0.001，LEVEL_WIDTH=128、LEVEL_DEPTH=128）；rot = fmod(v, 360)；FallDistance float、Fire/Air short、OnGround bool；setPos(x,y,z)；readAdditionalSaveData 钩子 |

## 3. 源行为笔记

- TOTAL_AIR_SUPPLY = 15 * SharedConstants::TicksPerSecond = 300。
- absMax(a,b)：源 Mth::absMax = |a|>=|b| ? a : b（**带符号**，非绝对值）。
- turn 的 xRot 钳 ±90 但 yRot 不钳。
- baseTick 的水花粒子/sound 依赖 level 客户端——经 trait 省略（对拍不含）。
- load 的 LEVEL_WIDTH/LEVEL_DEPTH = 128（SharedConstants）。
- save 的 ListTagFloatAdder 生成 Float ListTag。

## 4. 映射设计

- `pub struct Entity { 全字段 }`（与源字段一一对应）；entityId 经 AtomicI32 计数器（测试中确定性）。
- Level 查询经 trait `EntityLevel { is_in_water_at, is_in_lava_at, ... }`（baseTick 用）；
  headless 测试用记录型实现。
- NBT 经 mc-core Tag：Pos/Motion/Rotation = Tag::List{Float,Float,Float}。
- LEVEL_WIDTH/DEPTH 常量 = 128。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [ ] golden 构造默认值全字段锚点；
- [ ] setPos bb 重算（含 ySlideOffset/heightOffset）；
- [ ] moveRelative 数值用例 ≥6 组（f32 位模式 L1：0°/90°/180°/270°/斜向/低速 return）；
- [ ] turn 钳制（上/下越界）+ rotO 差值；interpolateTurn 不更新 rotO 累加；
- [ ] push 归一化/pushthrough；baseTick onFire 计数序列（燃烧/免疫/水中熄灭）；
- [ ] save→load round-trip L0（Pos/Motion/Rotation/FallDistance/Fire/Air/OnGround + Motion |v|>10 清零 + 位置钳制）；
- [ ] 变异测试 ≥6 个（turn 漏钳、moveRelative sin/cos 交叉、push 漏 pushthrough、baseTick onFire%20、
      load Motion 清零漏、save 漏 OnGround）；
- [ ] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| level 指针 | Entity 持 Level* | trait 参数传入 | 所有权模型（02 §6.1） |
| sharedRandom | 静态 Random(getEpochTimeS()) | 不移植（水花粒子才用） | 非确定性；粒子属客户端 |
| move 碰撞主体 | Entity::move | entity_move.rs（022/023 已移植） | 已有对拍覆盖 |
| Sign/nbt 截断 | — | — | — |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_entity_base`：18/18 通过（构造默认值锚点 + setPos AABB + set_size + turn/interpolateTurn 钳制与 rotO 差异 + moveRelative 4 用例 + distance/push + baseTick 火焰计数/水/岩浆/坠出世界 + fall damage + lerp + shadow/pick + NBT round-trip + Motion 清零/Rotation fmod/位置钳制 + 6 变异） |
| NBT round-trip | save→encode→decode→load：Pos/Motion/Rotation Float ListTag + FallDistance Float + Fire/Air Short + OnGround Byte + id Int；Motion |v|>10 清零；Rotation fmod 360；位置钳 [padding, 256-padding]；type==0 → save false（源 :826） |
| fmt / clippy | --check / -D warnings 全绿（x_rot ±90 钳制保留源双 if 形态，allow manual_clamp 登记） |
| test | mc-core / mc-world / mc-client 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6 捕获：turn 钳制漏、moveRelative sin/cos 交叉项反、push 漏 pushthrough、baseTick onFire%20 伤害漏、load Motion 清零漏、save 漏 OnGround |
| 关键发现 | MTH sin/cos 是查表（SIN_TABLE 需 init_mth() 初始化，app 启动调用）；测试未初始化时全 0——已加 init 调用 |
| 关键发现 | baseTick 的 hurt(NULL, 1)/lavaHurt 的 hurt(4) 是虚调用（子类处理伤害）；基座映射为 level 事件（EntityLevel::hurt） |
| 关键发现 | save 要求 getEntityTypeId() != 0（源 :826）；基座以 entity_type 字段表达（子类设置） |
| 已知未覆盖 | move 碰撞主体（022/023 已有）、sharedRandom 水花粒子（非确定性客户端）、entityInside 遍历（level 依赖）、SynchedEntityData（基类返回 NULL，Mob 卡处理） |
