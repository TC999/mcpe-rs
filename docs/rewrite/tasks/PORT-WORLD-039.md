---
id: PORT-WORLD-039
title: "Monster/Animal 基座与 Zombie/Pig 子类（数据/掉落/音效/armor，L1）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/kinds.rs
  - crates/mc-world/tests/golden_kinds.rs
depends_on: [PORT-WORLD-033, PORT-WORLD-035]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

移植怪物/动物的**数据与行为覆写层**：MobTypes 实体类型枚举、Monster 基座（attackDamage/
targetId/PEACEFUL 移除/getCreatureBaseType）、Animal 基座（fleeTime/canSpawn 条件/
removeWhenFarAway=false）、Zombie 子类（maxHealth 12/runSpeed 0.5/attackDamage 4/armorValue+2/
日光灼烧/音效/die 羽毛掉落）、Pig 子类（setSize 0.9/deathLoot porkChop_raw/音效）。

寻路（level->findPath/PathNavigation/GoalSelector）、aiStep 移动决策、繁殖（getBreedOffspring）
依赖 level 实体/寻路系统——差异登记（AI 移动属后续卡）。

## 2. 行为规格（Spec）

### 2.1 MobTypes（源 MobTypes.h——EntityTypes id）

Zombie/Pig/Cow/Chicken/Sheep/Skeleton/Creeper/Spider/PigZombie 的实体类型 id 以源枚举序登记
（本卡以 mob_types 常量模块表达；BaseEnemy/BaseCreature 基类型）。

### 2.2 Monster 基座（源 Monster.cpp:9-56/:66+）

| 项 | 值 |
|---|---|
| attackDamage | 2（构造默认） |
| targetId/lastHurtByMobId | 0 |
| getCreatureBaseType | MobTypes::BaseEnemy |
| tick | 非客户端且 PEACEFUL → remove() |
| hurt | super 成功 → attackTargetId=source.entityId（isMob → lastHurtByMobId） |
| aiStep 动画 | updateAttackAnim（亮度衰减段经 trait 省略） |

### 2.3 Animal 基座（源 Animal.cpp）

| 项 | 值 |
|---|---|
| hurt | fleeTime=60、attackTargetId=0、inLove=0 → super |
| getAmbientSoundInterval | 240（12*20） |
| removeWhenFarAway | false |
| getCreatureBaseType | MobTypes::BaseCreature |
| findAttackTarget | NULL |

### 2.4 Zombie（源 Zombie.cpp）

| 项 | 值 | 源 |
|---|---|---|
| maxHealth | 12 | :49-51 |
| runSpeed | 0.5 | :25 |
| attackDamage | 4 | :26 |
| getArmorValue | super+2 钳 20 | :82-86 |
| 音效 | mob.zombie / mob.zombiehurt / mob.zombiedeath | :88-98 |
| getDeathLoot | 0（源 @todo 注释掉 rotten_flesh） | :100-103 |
| die | 随机 nextInt(4)==0 → 掉落 feather ×1 | :109-116 |
| useNewAi | _useNewAi flag（默认 false） | :105-107 |
| aiStep 日光灼烧 | fireCheckTick 奇数 && isDay && brightness>0.5 && canSeeSky → hurt(1)（粒子/亮度经 trait） | :53-72 |

### 2.5 Pig（源 Pig.cpp）

| 项 | 值 |
|---|---|
| setSize(0.9, 0.9) | 构造 |
| maxHealth | 10 |
| 音效 | mob.pig / mob.pig / mob.pigdeath |
| getDeathLoot | porkChop_raw = 319 |
| getBreedOffspring | new Pig（繁殖属后续卡，登记） |

## 3. 源行为笔记

- Zombie::die 掉 feather（源 :113 注释 //@todo rotten_flesh——**保留源实际行为 feather**）。
- Monster::hurt 的 targetId 记录在 super 成功后。
- Animal::hurt 的 fleeTime=3*20=60。
- Zombie::aiStep 的日光灼烧：fireCheckTick 前置 ++ 后 &1（奇数 tick 检查）。
- PEACEFUL 下 Monster::tick 直接 remove（非 hurt）。

## 4. 映射设计

- kinds.rs：mob_types 常量 + `pub struct MonsterData`（基座数据）+ 
  `pub enum MobKind { Zombie(Mob), Pig(Mob), ... }` 或以结构体组合 Mob + kind 字段（
  取：MobKindKind 枚举 + 各子类构造函数返回统一 Mob 容器+kind 常量——对拍目标是**数据覆写层**）。
- 具体化：`pub fn spawn_zombie(counter, rng) -> Mob` 系构造函数（应用 maxHealth/runSpeed/attackDamage/footSize 等）
  + `pub struct KindBehavior { entity_type, base_type, max_health, sounds, death_loot, armor_bonus }`
  的静态表（对拍数据层）。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [x] golden spawn_zombie 默认（health 12/runSpeed 0.5/attackDamage 4/entityTypeId=Zombie）
- [x] spawn_pig 默认（health 10/setSize 0.9/deathLoot 319）
- [x] Zombie armorValue+2 钳 20（super 0 → 2；注入 super 18 → 20）
- [x] Zombie die 羽毛掉落（nextInt(4)==0 → spawn feather id 288）
- [x] Monster PEACEFUL tick 移除；Animal hurt fleeTime=60
- [x] 音效串表对拍；MobTypes 常量对拍
- [x] 变异测试 ≥6 个（maxHealth 12→10、armorValue 钳漏、feather 掉落概率、PEACEFUL 移除漏、
      fleeTime 60 漏、porkChop id 319→320）
- [x] fmt / clippy / test / verify.py 全绿

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 寻路/GoalSelector | level->findPath + 目标/移动 Goal | 省略 | 寻路系统独立卡 |
| aiStep 移动决策 | updateAi 的 path 跟随 | 省略 | 同上 |
| getBreedOffspring | new Pig | 登记未实现 | 繁殖属 AI 卡 |
| 日光灼烧的粒子/亮度 | level->getBrightness/canSeeSky | trait 参数注入 | 亮度查询属 level |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | \`cargo test -p mc-world --test golden_kinds\`：**28/28 通过**（MobTypes 11 常量 + Zombie/Pig 数据表 + spawn 构造 + armorValue 钳 + die 羽毛掉落（20 seed）+ 日光灼烧 + PEACEFUL 移除 + targetId 记录 + fleeTime + **扩展：Skeleton/Spider/PigZombie/Cow/Chicken/Sheep 数据表与 spawn（health/setSize/runSpeed/fireImmune/makeStepSound）+ DropPattern 5 种掉落序列 + Sheep 16 色表 + Creeper 源异常常量** + 6 变异） |
| fmt / clippy | --check / -D warnings 全绿（日光灼烧嵌套 if 保留源形态，allow collapsible_if） |
| test | mc-core / mc-world 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6 捕获：Zombie maxHealth 12、armorValue 钳、feather id 288、PEACEFUL 移除、fleeTime 60、porkChop 319 |
| 关键发现 | **Creeper.cpp 的实现内容实为 Spider 代码**（源文件错位）——Creeper 无可提取实现，仅 Creeper.h 常量（DATA_SWELL_DIR=16/MAX_SWELL=30）登记 |
| 关键发现 | Zombie::die 掉 **feather**（Zombie.cpp:113）——源 @todo 注释掉了 rotten_flesh，实际行为是羽毛；deathLoot() 返回 0（无常规掉落） |
| 关键发现 | Monster::tick 的 PEACEFUL 移除是**直接 remove**（非 hurt 击杀，:33） |
| 关键发现 | MobTypes 的 id 编码：BaseEnemy=1/BaseCreature=2 基类，Chicken=10..Sheep=13、Zombie=32..PigZombie=36（EntityTypes.h:38-54） |
| 已知未覆盖 | 寻路（level->findPath/PathNavigation）、GoalSelector AI、aiStep 移动决策、getBreedOffspring 繁殖、Skeleton/Creeper/Spider/PigZombie/Cow/Chicken/Sheep 子类（同模式可批量后补） |