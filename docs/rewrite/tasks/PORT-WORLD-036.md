---
id: PORT-WORLD-036
title: "Player 核心（构造/hurt 难度调整/armor/die/travel flying/NBT/abilities，L1/L0）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity/player.rs
  - crates/mc-world/tests/golden_player.rs
depends_on: [PORT-WORLD-035, PORT-WORLD-028]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

移植 Player 核心（headless 可对拍部分）：构造默认值、Abilities（4 flag + NBT）、hurt 覆写
（invulnerable/难度调整 PEACEFUL-EASY-HARD）、armor 4 槽（hurtArmor/getArmorValue/setArmor）、
die 覆写（setSize 0.2/yd=0.1/hurtDir 速度/heightOffset 0.1）、travel 覆写（flying 0.05/yd*0.6）、
awardKillScore（score）、NBT（Inventory/Armor/Dimension/Spawn/Sleeping 简化）、aiStep 的
PEACEFUL 回血。

睡眠系统（startSleepInBed 怪物检查/床方向）、容器菜单、drop 向量的 ItemEntity 生成、
attack 的 interactEnemy 属后续卡。

## 2. 行为规格（Spec）

### 2.1 构造（源 Player.cpp:27-67）

| 项 | 值 |
|---|---|
| MAX_HEALTH | 20（health=MAX_HEALTH，覆盖 Mob 的 10） |
| heightOffset | 1.62（覆盖 0） |
| flameTime | 20（覆盖 1） |
| canRemove | false |
| invulnerableDuration 继承 20、blocksBuilding 继承 true |
| _init | oBob=bob=0、score=0、swinging/swingTime 清零（源 :483-488） |

### 2.2 Abilities（源 Abilities.h）

| 项 | 值 |
|---|---|
| 构造 | invulnerable=false、flying=false、mayfly=false、instabuild=false |
| save | putBoolean invulnerable / flying（写 invulnerable——源 :23 bug，保留登记）/ mayfly / instabuild，parentTag.put("abilities", tag) |
| load | getBoolean 四项（flying 读回正确——load 无 bug） |

### 2.3 hurt 覆写（源 :665-694）

| 步骤 | 语义 |
|---|---|
| invulnerable | abilities.invulnerable → false |
| 前置 | noActionTime=0；health<=0 → false |
| 难度调整 | PEACEFUL → dmg=0；EASY → dmg=dmg/3+1；HARD → dmg=dmg*3/2（仅敌对 source——本卡以参数 is_hostile 传入，登记） |
| dmg==0 | → false |
| 继承 | super::hurt（Mob 无敌帧链） |

### 2.4 armor（源 :881-922 + hurtArmor :889-902）

| 项 | 语义 |
|---|---|
| setArmor/getArmor | 4 槽值数组（源 [ItemInstance; NUM_ARMOR]） |
| hurtArmor(dmg) | dmg=Max(1, dmg/4)；armor item（isArmorItem）→ item.hurt(dmg)（耐久）；count==0 → setNull |
| getArmorValue | sum ArmorItem defense（material.defense_for_slot(slot)） |

### 2.5 die 覆写（源 :461-476）

super::die → setSize(0.2, 0.2) → setPos(x,y,z) → yd=0.1 → source 存在 →
xd=-cos((hurtDir+yRot)*PI/180)*0.1、zd=-sin(...)*0.1；else xd=zd=0；heightOffset=0.1。

### 2.6 travel 覆写（源 :364-375）

abilities.flying → ydo=yd、ofs=flyingSpeed → flyingSpeed=0.05 → super::travel → yd=ydo*0.6 → 恢复 flyingSpeed；else super::travel。

### 2.7 其他

| 项 | 值 | 源 |
|---|---|---|
| awardKillScore | score += score | :495-497 |
| getMaxHealth | 20 | :257-259 |
| getHeadHeight | 0.12（覆盖 Mob 0.85*bbHeight） | :652-654 |
| isHurt | health>0 && health<20 | :661-663 |
| getWalkingSpeedModifier | 1.0（覆盖 Mob 0.7） | :490-492 |
| isShootable/isCreativeModeAllowed/isPlayer | true | :499-505/:791 |
| aiStep PEACEFUL 回血 | tickCount % 240 == 0 → heal(1) | :426-428 |
| NBT | Inventory（36+9 槽 ListTag，Slot byte）+ Armor（4 槽）+ Dimension int + SpawnX/Y/Z + Sleeping/SleepTimer/BedPosition（简化：登记） | :607-631/:568-605 |

## 3. 源行为笔记

- Abilities::addSaveData 的 flying 写的是 invulnerable（源 :23 putBoolean("flying", invulnerable)）——
  保存后载回 flying=false 恒定。按等价原则保留（源行为锁定），登记为源缺陷。
- hurt 的难度调整仅对敌对 source（BaseEnemy/Arrow）；玩家摔落等不调整。
- hurtArmor 的 dmg 下限 1（Max(1, dmg/4)）。
- die 后 heightOffset=0.1、setSize(0.2,0.2)（尸体姿态）。
- getHeadHeight=0.12（玩家头部固定）。
- MAX_HEALTH=20；heal 钳 20 与之一致（Mob::heal 的 20 恰好匹配）。
- getArmorTypeHash：armor[0].id + armor[1].id<<8 + armor[2].id<<16 + armor[3].id<<24。

## 4. 映射设计

- pub struct Abilities（4 bool + nbt）。
- pub struct Player（组合 Mob + abilities + score + bob + armor 4 槽 + use_item + respawn + inventory）。
- hurt 的难度经 enum Difficulty 参数 + is_hostile 参数。
- NBT 经 mc-core Tag；Inventory 序列化走 items 数组（Slot byte + ItemInstance）。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [ ] golden 构造默认值锚点（health=20/heightOffset=1.62/flameTime=20/score=0）
- [ ] hurt 难度调整 4 组（PEACEFUL=0/EASY=/3+1/HARD=*3/2/普通敌人不调整 + invulnerable 拒绝）
- [ ] armor：getArmorValue（diamond 全套 20、iron 15）、hurtArmor 耐久/下限 1/清空
- [ ] die 覆写（setSize/yd=0.1/hurtDir 速度/heightOffset=0.1）
- [ ] travel flying（flyingSpeed=0.05 包装/yd*0.6）
- [ ] NBT round-trip L0（Inventory/Armor/Dimension/Spawn）
- [ ] Abilities NBT（flying 保存为 invulnerable 的源 bug 锁定 + load 正确）
- [ ] 变异测试 6 个（EASY /3+1 边界、HARD *3/2、armorValue material 错、hurtArmor 下限 1 漏、
      die yd 0.1、travel flyingSpeed 0.05）
- [ ] fmt / clippy / test / verify.py 全绿

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| Abilities save 的 flying | 写 invulnerable（源 :23） | 保留源行为 | 行为等价优先（登记为源缺陷） |
| sleep 系统 | startSleepInBed 怪物检查/床方向 | 省略（字段保留） | level 实体查询/BedTile 属后续卡 |
| drop 系 | ItemEntity 生成 | 省略 | 掉落物实体卡 |
| attack 的 interactEnemy | item->interactEnemy | 省略 | 物品交互卡 |
| containerMenu | 指针 | 省略 | 菜单 UI 属客户端 |
| is_hostile 参数 | source 虚调用 | 参数传入 | 实体类型分派属 Mob 子类卡 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_player`：17/17 通过（构造默认值锚点含 moveTo(spawn+0.5,+1,+0.5) + hurt 难度 5 用例（PEACEFUL=0/EASY 5→2/HARD 5→7/非敌对不调整/invulnerable 拒绝）+ armorValue（diamond 全套 20=3+8+6+3、iron 全套 15=2+6+5+2）+ hurtArmor 耐久/下限 + die 姿态（setSize 0.2/yd=0.1/heightOffset=0.1/hurtDir 三角速度）+ score/isHurt + NBT round-trip（Inventory 槽/Armor 槽/Dimension/Spawn）+ Abilities 源缺陷锁定（flying 保存为 invulnerable）+ PEACEFUL 回血 %240 + misc） |
| NBT | Inventory（Slot byte + ItemInstance 36+9 槽）+ Armor 4 槽 + Dimension + SpawnX/Y/Z round-trip 全等；Mob 层 Health/HurtTime/DeathTime/AttackTime 继承 |
| fmt / clippy | --check / -D warnings 全绿 |
| test | mc-core / mc-world / mc-client 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6 捕获：EASY 公式（5→2）、HARD 公式（5→7）、armorValue defense slot、hurtArmor 下限 Max(1,dmg/4)、die yd=0.1、travel flying 包装恢复 |
| 关键发现 | **Abilities::addSaveData 的 flying 字段保存的是 invulnerable 值**（源 Abilities.h:23）——save→load 后 flying 恒 false；load 无此缺陷。行为锁定（测试 abilities_nbt_source_bug_locked） |
| 关键发现 | armor id：iron 306-309、diamond 310-313（kind.slot 与 ArmorItem::SLOT_HEAD..FEET 对齐）；armorValue=diamond 20/iron 15 与源 PROT 表一致 |
| 已知未覆盖 | sleep 系统（怪物检查/床方向）、drop 的 ItemEntity 生成、attack 的 interactEnemy、containerMenu、travel 的 PEACEFUL 难度参数化 hurt 调用链（hurt 已参数化 difficulty） |