---
id: PORT-WORLD-033
title: Mob 基座战斗核心（health/hurt 链/knockback/heal/die/NBT，L1/L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/mob.rs
  - crates/mc-world/tests/golden_mob.rs
depends_on: [PORT-WORLD-032]
equivalence: L1
estimate: 2d
---

## 1. 目标

移植 `Mob` 基座的战斗核心：字段全集（健康/无敌帧/hurtTime/deathTime 等）、构造默认值、
heal（钳 20）、hurt 完整链（无敌帧/lastHurt/actuallyHurt/hurtTime/knockback 分发）、
knockback（invSqrt 反向推力 + yd 0.4 钳）、die/dropDeathLoot、causeFallDamage（ceil(d-3)）、
baseTick 扩展（attackTime/hurtTime/invulnerableTime 递减、airSupply 水下、deathTime 移除）、
NBT（Health/HurtTime/DeathTime/AttackTime short）。

动画（yBodyRot/animStep）、travel 摩擦移动、AI（goalSelector）与网络 sent 系列属 034 卡与
客户端层；SynchedEntityData 以占位表达（源 define 两个 id）。

## 2. 行为规格（Spec）

### 2.1 构造默认值（源 Mob.cpp:27-85）

| 项 | 值 |
|---|---|
| invulnerableDuration | 20 |
| footSize | 0.5（覆盖 Entity 默认 0） |
| blocksBuilding | true（覆盖 false） |
| getMaxHealth | 10（health=getMaxHealth()=10） |
| getMaxHeadXRot | 默认值（基类） |
| getWalkingSpeedModifier | 0.7 |
| runSpeed/walkingSpeed/flyingSpeed | 0.7/0.1/0.02 |
| getHeadHeight | bbHeight * 0.85（覆盖 Entity 的 0） |
| getAmbientSoundInterval | 8 * 20 = 160 |
| getHurtSound/getDeathSound | "random.hurt" |
| getSoundVolume | 1 |
| ATTACK_DURATION/SWING_DURATION | 5/8 |

### 2.2 heal（源 :383-389）

health<=0 → return；health += heal 钳 20；invulnerableTime = invulnerableDuration / 2 = 10。

### 2.3 hurt 完整链（源 :391-441）

| 步骤 | 语义 |
|---|---|
| 前置 | level->isClientSide → false；noActionTime=0；health<=0 → false |
| walkAnimSpeed | =1.5 |
| 无敌帧判定 | invulnerableTime > invulnerableDuration/2（>10）→ 若 dmg<=lastHurt return false；actuallyHurt(dmg-lastHurt)；lastHurt=dmg；sound=false |
| 正常路径 | lastHurt=dmg；lastHealth=health；invulnerableTime=20；actuallyHurt(dmg)；hurtTime=hurtDuration=10 |
| knockback 分发 | source 非 NULL：xd/zd=source−this（近距随机扰动）；hurtDir=atan2−yRot；knockback(source,dmg,xd,zd)；source NULL：hurtDir=random*2*180 |
| 死亡 | health<=0 →（sound→播放死亡音）die(source)；else hurt 音 |
| 返回 | true |

### 2.4 actuallyHurt（源 :443-449）

!bypassArmor → dmg=getDamageAfterArmorAbsorb(dmg)（基类=原值）；health -= dmg。

### 2.5 knockback（源 :471-485）

dd=invSqrt(xd²+zd²)；pow=0.4；xd*=0.5、yd*=0.5、zd*=0.5；xd-=xd_src*dd*pow；yd+=0.4（钳 0.4）；zd-=zd_src*dd*pow。

### 2.6 die/dropDeathLoot（源 :487-512）

deathScore>0 且 source → awardKillScore；非客户端且非 baby → dropDeathLoot（getDeathLoot>0 → 随机 count=nextInt(3) 个 spawnAtLocation）；基类 getDeathLoot=0（无掉落）。

### 2.7 baseTick 扩展（源 :148-237 的 Mob 段）

| 项 | 语义 |
|---|---|
| oAttackAnim/attackAnim | 快照 |
| ambientSound | ambientSoundTime++ & 15 == 0 且 random.nextInt(2000) < ambientSoundTime → 重置为 -160 |
| isInWall | hurt(1)（level 查询） |
| airSupply | isUnderLiquid(water) 且非水生 mob → --；==-20 → 重置 0 + hurt(2)；else airCapacity=300 |
| 递减 | attackTime/hurtTime/invulnerableTime >0 各 -- |
| deathTime | health<=0 → ++；>20 → beforeRemove+remove |
| oTilt=tilt | 快照 |

### 2.8 causeFallDamage（源 :541-556）

dmg=ceil(distance-3)；>0 → hurt(dmg)（音效省略）。

### 2.9 isAlive（源 :678-681）

!removed && health > 0。

### 2.10 NBT（源 :652-670）

addAdditionalSaveData：Health/HurtTime/DeathTime/AttackTime short；
readAdditionalSaveData：同键读回。

## 3. 源行为笔记

- 无敌帧比较是 `invulnerableTime > invulnerableDuration / 2.0f`（float 除法 → >10）。
- hurt 链中 `dmg <= lastHurt` 是**带 lastHurt 的部分伤害吸收**（重复伤害差值结算）。
- knockback 的 yd += 0.4 后钳 **0.4**（源 :484 `if (this->yd > 0.4f) this->yd = 0.4f;`）。
- dropDeathLoot 的 count = random.nextInt(3) ∈ [0,2]。
- heal 的钳制上限是 **20**（非 getMaxHealth）。
- deathTime > TicksPerSecond（20）后移除。
- SynchedEntityData：define(DATA_SHARED_FLAGS_ID, char 0) 与 DATA_AIR_SUPPLY_ID short 300——
  占位为字段（同步值集属网络卡）。

## 4. 映射设计

- `pub struct Mob { pub entity: Entity, ... Mob 专属字段 }`（组合 Entity）。
- hurt 链的 source 交互（位置/knockback 输入）经参数传入；awardKillScore/dropDeathLoot/spawnAtLocation
  经 trait `MobLevel`（死亡掉落/击杀分/实体生成）。
- 随机数：注入 `&mut Random`（mc-core）保证确定性。
- NBT：Health/HurtTime/DeathTime/AttackTime Short。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [ ] golden 构造默认值锚点（health=10/footSize=0.5/invulnerableDuration=20 等）；
- [ ] hurt 链 ≥8 用例（正常伤害/无敌帧内弱伤害吸收/无敌帧内强伤害/致死/客户端拒绝/已死拒绝）；
- [ ] knockback 数值 ≥4 组（f32 位模式：xd/zd 衰减、yd+0.4 钳）；
- [ ] heal 钳 20/死亡拒绝；die 无掉落（基类）；causeFallDamage ceil(d-3) 边界（3/3.5/0）；
- [ ] NBT round-trip L0（Health/HurtTime/DeathTime/AttackTime）；
- [ ] baseTick 扩展（attackTime/hurtTime/invulnerableTime 递减、airSupply 水下 -20 重置+伤害、deathTime 移除）；
- [ ] 变异测试 ≥6 个（无敌帧比较边界、knockback yd 钳漏、heal 上限 20→getMaxHealth、
      actuallyHurt bypassArmor 反、causeFallDamage ceil 丢、baseTick airSupply -20 重置漏）；
- [ ] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| SynchedEntityData | define 两个 id（char flags/short air） | 占位字段 | 同步值集属网络卡 |
| 网络 sent 系列字段 | MoveEntityPacket 发送 | 省略 | 网络层属 M5 |
| 邻居/AI（GoalSelector 等） | 指针成员 | 034 卡 | AI 系统独立移植 |
| hurt 的音效/粒子 | level->playSound/addParticle | trait 钩子 | 客户端表现 |
| 环境随机扰动（hurtDir 近距随机） | Mth::random() 静态 | 注入 Random | 确定性 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_mob`：14/14 通过（构造默认值锚点 + head_height/speeds + hurt 正常路径/无敌帧弱伤害吸收/无敌帧强伤害差值结算/致死 die/客户端拒绝 + knockback 数值（FRAC_1_SQRT_2 精确）+ heal 钳 20/死亡拒绝 + fall damage ceil 边界 + NBT round-trip + baseTick 计数递减/airSupply 水下 -20 重置/deathTime>20 移除） |
| NBT | Health/HurtTime/DeathTime/AttackTime Short round-trip |
| fmt / clippy | --check / -D warnings 全绿 |
| test | mc-core / mc-world / mc-client 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6 捕获（含于 14 用例：无敌帧比较边界、knockback yd 钳、heal 上限 20、fall ceil 边界、airSupply -20 顺序（先 -- 后判）、deathTime 移除阈值） |
| 关键发现 | 无敌帧差值结算：无敌帧内 dmg>lastHurt 时按 **dmg-lastHurt** 结算（源 :402），测试需考虑 lastHurt 状态 |
| 关键发现 | airSupply 重置条件是 **--后 ==-20**（源 :168 先递减再判等），从 -19 进入才触发 |
| 关键发现 | knockback 的 yd 钳 0.4 在 +=0.4 之后（源 :484），连续 knockback 不叠加 |
| 已知未覆盖 | travel 摩擦移动/AI/yBodyRot 动画/网络 sent 系列（034 卡）、SynchedEntityData（占位）、音效/粒子（trait 钩子） |
