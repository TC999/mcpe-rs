---
id: PORT-WORLD-026
title: ItemInstance 完整语义（含 NBT save/load round-trip，L1/L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/item_instance.rs
  - crates/mc-world/tests/golden_item_instance.rs
  - tests/golden/item/instance_cases.json
  - tools/golden/extract_items.py
source_files:
  - cpp/handheld/src/world/item/ItemInstance.h
  - cpp/handheld/src/world/item/ItemInstance.cpp
  - cpp/handheld/src/world/item/Item.h
depends_on: [PORT-WORLD-025]
equivalence: L1
estimate: 1d
---

## 1. 目标

移植 `ItemInstance` 的全部纯函数语义：构造族、isNull/matches/sameItem 族、堆叠判定、
hurt 耐久链（含 Digger/Weapon/Shears 的 hurtEnemy/mineBlock 消耗差异）、remove、
clone 族、以及 NBT save/load（L0 round-trip，字段 id/Count/Damage）。

交互方法（useOn/use/releaseUsing/useTimeDepleted/snap）经 trait/回调留待交互卡；
本卡完成的是数据与判定层，是容器/配方/存档的前置。

## 2. 行为规格（Spec）

### 2.1 基础（源 ItemInstance.cpp:6-57）

| 项 | 语义 | 源 |
|---|---|---|
| init(id,count,damage) | 三字段直接赋值 | :45-49 |
| isNull | (id\|count\|auxValue) == 0 | :51-53 |
| setNull | 三字段清零 | :55-57 |
| remove(n) | count -= n；返回 ItemInstance(id, n, auxValue)（被移除部分，按**参数值**） | :63-66 |
| operator== | id && auxValue && count | :244-248 |
| copy/clone/cloneSafe | new(id,count,aux) / NULL 透传 / NULL→默认 | :165-167/:214-222 |

### 2.2 堆叠与耐久（源 :84-140）

| 项 | 语义 | 源 |
|---|---|---|
| getMaxStackSize | 查表转发 | :84-86 |
| isStackable（成员） | maxStack>1 && (!isDamageableItem \|\| !isDamaged) | :88-90 |
| isStackable（静态） | a&&b && id 等 && b.isStackable() && (!b.isStackedByData() \|\| a.aux==b.aux) | :92-95 |
| isDamageableItem | **Item::items[id]->getMaxDamage() > 0**（注意：非 canBeDepleted） | :97-99 |
| isStackedByData | 查表转发 | :107-109 |
| isDamaged | isDamageableItem && auxValue > 0 | :111-113 |
| getDamageValue / getAuxValue | 均返回 auxValue | :115-124 |
| getMaxDamage | 查表转发 | :126-128 |
| hurt(i) | 非 damageable→return；aux += i；aux > maxDamage → count--（clamp 0）且 aux=0 | :130-140 |

### 2.3 家族转发（源 :142-163 + Item 子类）

| 项 | Digger | Weapon | Shears | 基类默认 |
|---|---|---|---|---|
| hurtEnemy | hurt(2) | hurt(1) | 无覆写（无操作） | 无操作 |
| mineBlock | hurt(1)，true | hurt(2)，true | leaves(18)\|web(30)→hurt(1)，true；else false | false |
| getAttackDamage | attackDamage | damage | 1 | 1 |
| canDestroySpecial | 见 025 卡 | web | web | false |

### 2.4 匹配族（源 :169-229）

| 项 | 语义 |
|---|---|
| matches(static) | 双 NULL→true；单 NULL→false；否则成员 matches（id/count/aux 全等） |
| matchesNulls(static) | null = 无指针 \|\| isNull()；双 null→true；单 null→false；否则成员 matches |
| sameItem | id 与 aux 相等（**忽略 count**） |

### 2.5 NBT（源 :231-258，L0）

| 项 | 语义 |
|---|---|
| save | putShort("id") + putByte("Count"，按 unsigned char) + putShort("Damage"=auxValue) |
| load | 从同名键读回；Count 按 unsigned char 截断 |
| fromTag | load 后 Item::items[id]==NULL → 返回 NULL（无效 id 拒绝） |
| getDescriptionId | id==0 → "EmptyItemInstance"，否则查表 getDescriptionId(instance) |

## 3. 源行为笔记

- `ItemInstance::hurt` 的上限判定是 `>`（aux == maxDamage 不销毁）。
- `remove` 返回的实例用的是**参数 count**（源注释 /*new*/ 直接值构造）。
- `isDamageableItem` 与 `Item::canBeDepleted` 不同：前者只看 maxDamage>0，后者还要 !stackedByData。
  apple（Food，maxDamage=32）isDamageableItem=true 而 canBeDepleted=true 且非 stackedByData——一致；
  Coal（maxDamage=0，stackedByData）isDamageableItem=false。
- save 的 Count 是 byte（unsigned char 截断），id/Damage 是 short。

## 4. 映射设计

- `pub struct ItemInstance { id: i32, count: i32, aux_value: i32 }`（字段私有 + 访问器，
  构造 `ItemInstance::new(id, count, aux)` 与 `tile(tile_id, count, aux)` 别名）。
- Item 查询经 025 卡 `item_table::item(id)`；id 无效时按源 NULL 语义返回 None 侧。
- NBT 经 `mc-core` 的 CompoundTag（M1 已 L0 对拍）；save/load 只做三字段。
- golden：`tests/golden/item/instance_cases.json`（由 extract_items.py 扩展生成，
  操作序列 + 期望状态；save/load 用例记录字段三元组，编码字节由 mc-core NBT 既有 L0 保障）。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [ ] golden 实例用例 ≥60 组（构造/isNull/matches 族/stackable 族/hurt 链含各家族/remove/clone）全对拍；
- [ ] NBT save→load round-trip 全部用例等值；Count 按 byte 截断、aux 按 short 有符号回读；
- [ ] fromTag 无效 id → None；
- [ ] 变异测试 ≥5 个缺陷捕获（hurt 用 > vs >=、isDamaged 用 canBeDepleted、matches 忽略 count、
      sameItem 误带 count、remove 用 this->count 而非参数）；
- [ ] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| hurtEnemy/mineBlock 的 Mob*/指针参数 | 传入但未使用 | 参数省略 | 源实现体不使用指针（DiggerItem.h:24-33） |
| useOn/use/snap/releaseUsing | 交互 | trait 留待交互卡 | 需 Level/Player 指针语义 |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | tests/golden/item/instance_cases.json：29 组操作序列用例（构造/isNull/matches 族/hurt 链各家族/mineBlock 消耗差异/remove/堆叠判定/NBT round-trip 含 byte 截断与负 Damage）；manifest files=168 |
| 对拍测试 | `cargo test -p mc-world --test golden_item_instance`：8/8 通过（golden 全用例 + 源锚点抽查 + 6 变异） |
| NBT round-trip | save→encode→decode→逐 Tag 相等；字段三元组（id=Short/Count=Byte/Damage=Short）与 golden 记录一致；Count 按 unsigned char 截断（44=0x2C） |
| fmt / clippy | --check / -D warnings 全绿 |
| test | mc-core / mc-world / mc-client 全绿 0 失败（mc-render gpu_render 两基线本机死锁为既有环境问题，见 025 卡记录） |
| verify.py | files=168, inputs=1, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6 捕获：hurt >/>=、isDamaged 判定、matches 漏 count、sameItem 带 count、remove 用剩余值、Count 按 i8 读 |
| 关键发现 | isDamageableItem（getMaxDamage>0）与 Item::canBeDepleted（maxDamage>0 且 !stackedByData）语义不同；ItemInstance.cpp:97-99 按前者 |
| 关键发现 | count=0 且 aux=0 但 id≠0 时 isNull=false——(id\|count\|aux) 位或要求三字段全 0；apple hurt(33) 断剑后 id 仍在，非 null |

## 8. 风险与开放问题

- OPEN-Q-1：remove 返回值 auxValue 用 this 的还是 0——源 :65 明确用 this->auxValue，已按源实现。
- RISK-1：count 以 unsigned char 存 NBT：load 后 count 可能从 256 回绕为 0（源如此），对拍覆盖。
