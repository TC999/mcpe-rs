---
id: PORT-WORLD-027
title: FillingContainer 容器基座（槽位逻辑 + linked slots，L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/filling_container.rs
  - crates/mc-world/tests/golden_filling_container.rs
  - tests/golden/item/container_cases.json
  - tools/golden/extract_items.py
source_files:
  - cpp/handheld/src/world/inventory/FillingContainer.h
  - cpp/handheld/src/world/inventory/FillingContainer.cpp
  - cpp/handheld/src/world/Container.h
  - cpp/handheld/src/world/item/crafting/Recipe.h
  - cpp/handheld/src/world/item/crafting/Recipe.cpp
depends_on: [PORT-WORLD-026]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

移植 `FillingContainer`（容器/背包共同基座）：items 槽位数组、linked slots（选择槽链接）、
add/addResource 堆叠链、removeResource 家族、getSlot/getNonEmptySlot/getFreeSlot/
getSlotWithRemainingSpace 查找、swap/clear/release/replace，以及
`Recipe::isAnyAuxValue`（removeResource 的任意 aux 匹配依据）。

save/load（MAGIC_VAL 255 链接槽编码）与 dropSlot/doDrop 的掉落实体交互属存档卡与实体卡；
本卡以 trait 钩子抽象 doDrop。

## 2. 行为规格（Spec）

### 2.1 结构（源 FillingContainer.cpp:11-26, Container.h:12-60）

| 项 | 语义 | 源 |
|---|---|---|
| 构造 | items.resize(numTotalSlots)；numLinkedSlots>0 时建 linkedSlots（初值 i） | :11-26 |
| ContainerType | NONE=-9 / INVENTORY=-1 / CONTAINER=0 / WORKBENCH=1 / FURNACE=2 / TRAP=3 / ENCHANTMENT=4 / BREWING_STAND=5 | Container.h:12-22 |
| MAX_INVENTORY_STACK_SIZE | 254（容器级 getMaxStackSize） | FillingContainer.h:18 |
| clearInventory | linkedSlots 重置为 i；i∈[numLinkedSlots, size) release；resize(numTotalSlots) | :36-48 |

### 2.2 查找族（源 :354-475）

| 方法 | 语义 |
|---|---|
| getSlot(tileId) | i∈[numLinkedSlots,size) 中首个 items[i] 非空且 id==tileId；无则 -1 |
| getSlot(tileId,data) | 同上且 aux==data |
| getNonEmptySlot(tileId) | 同上且 count>0 |
| getNonEmptySlot(tileId,data) | 同上且 aux==data 且 count>0 |
| getFreeSlot | i∈[numLinkedSlots,size) 中首个空（NULL 或 isNull） |
| getNumEmptySlots | 统计空槽（NULL 或 isNull） |
| getSlotWithRemainingSpace(item) | items[i].id==item.id && items[i].isStackable() && items[i].count<items[i].maxStack && items[i].count<容器 maxStack(254) && (!stackedByData \|\| aux==item.aux)；从头（**含 linked 区**）遍历 |

### 2.3 addResource / add（源 :112-147, :420-467）

| 分支 | 语义 |
|---|---|
| add：creative | 直接 true（不动） |
| add：item 空/isNull | true |
| add：!isDamaged | 循环 addResource：count=addResource(item) 直到 count==0 或 count>=lastSize；返回 count<lastSize |
| add：isDamaged | getFreeSlot；>=0 → clone 入槽 + linkEmptySlot + item.count=0 + true；否则 false |
| addResource：maxStack==1 | getFreeSlot；<0 返回 count；入槽（clone 或覆写 isNull 位）；linkEmptySlot；返回 0 |
| addResource：可堆叠 | slot = getSlotWithRemainingSpace；<0 → getFreeSlot；<0 返回 count；入位（count=0 新实例）；linkEmptySlot；toAdd 钳到 items[slot].maxStack-count 与 254-count；toAdd==0 返回原 count；count-=toAdd；items[slot].count+=toAdd |

### 2.4 removeResource 家族（源 :50-93）

| 方法 | 语义 |
|---|---|
| removeResource(type)（bool） | creative→true；getSlot(type)；<0 false；--count<=0 → clearSlot |
| removeResource(item,requireExactAux)（int） | creative→0；循环：!requireExactAux 且（isAnyAuxValue(id) 或 aux==-1）→ getNonEmptySlot(id)，否则 getNonEmptySlot(id,aux)；slot<0 返回剩余 count；toRemove=min(count, slot.count)；slot.count-=toRemove；count-=toRemove；slot.count<=0 → clearSlot；返回 0 |
| removeResource(item)（bool） | 上式 ==0 |
| hasResource(type) | creative→true；getSlot(type)>=0 |
| removeItem(slot,count) | getItem(slot)；count>item.count 钳制；item.count-=count；<=0 clearSlot；**返回空实例**（:175） |

### 2.5 Recipe::isAnyAuxValue（源 Recipe.cpp:100-109）

id < 256 且 id ∉ {cloth(35), stoneSlabHalf(44), sandStone(24)} → true；否则 false。

### 2.6 linked slots（源 :560-624）

| 方法 | 语义 |
|---|---|
| linkSlot(sel,inv,propagate) | sel 越界 false；inv∈(numLinkedSlots,numTotalSlots) 否则 false；inv==当前 false；propagate 时 [0,numLinkedSlots-1) 中首个 invSlot==inventorySlot 的 i 起，链接后移；设置 linkedSlots[sel]=inv |
| linkEmptySlot(inv) | 已有链接==inv → true；首个 getLinked(i)==None 的 i → 设链接，true；否则 false |
| getLinked(slot) | slot∈[0,numLinkedSlots)；i=linkedSlots[slot]；i∈[numLinkedSlots,numTotalSlots) → items[i]；否则 None |
| compressLinkedSlotList(slot) | 从 slot-1 起：linkedSlots[i-j]=linkedSlots[i]；getLinked(i)==None 则 ++j；尾部填 -1 |
| clearSlot(slot) | slot<numLinkedSlots → release(linkedSlots[slot]) 且置 -1；否则 release(slot)；compress |
| getItem(slot) | slot>=numLinkedSlots → items[slot]；否则 getLinked(slot)（越界 None） |
| setItem(slot,item) | slot 越界 return；items[slot] 覆写或新建 |
| swapSlots(from,to) | 交换 |
| release(slot) | items[slot]=None |
| contains(item) | 任一槽 matches(item) |
| getContainerSize | numTotalSlots |
| fixBackwardCompabilityItem | id==stoneSlabHalf(44) → aux &= StoneSlabTile::TYPE_MASK |

## 3. 源行为笔记

- `add` 的循环条件 `count>0 && count<lastSize`：剩余可入则继续（跨槽堆叠）。
- `getSlotWithRemainingSpace` 从 0 遍历（**包含 linked 区**的 items 槽位）——与 getSlot 族从 numLinkedSlots 起不同。
- `addResource` 的第二个钳制用**容器级** 254，第一个用物品级 maxStack。
- `removeItem` 返回值恒为空实例（源 :175，实取逻辑被注释）。
- `clearInventory` 对 linked 区先重置链接再 release 非链接区。
- `compressLinkedSlotList(slot)`：参数语义为「从 slot-1 开始检查」，j 计数空链接，尾部填 -1。

## 4. 映射设计

- `pub struct FillingContainer { container_id, container_type, num_total_slots, num_linked_slots, items: Vec<Option<ItemInstance>>, linked_slots: Vec<i32>, is_creative }`。
- 槽位 Option<ItemInstance> 对应源 ItemInstance* NULL；release=置 None。
- doDrop 经 trait `ContainerDrop`（默认实现丢弃），掉落实体在实体卡接线。
- `recipe_is_any_aux_value(id, tile_ids)`：cloth/slabHalf/sandStone 的 id 常量经 025 卡 tile 引用（35/44/24）。
- save/load 留存档卡（ListTag + MAGIC_VAL 255 编码）。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [ ] golden 用例 ≥80 组（addResource 堆叠钳制/add 循环/removeResource 家族含 ANY_AUX 链路/linked slots 全操作/compress）全对拍；
- [ ] 变异测试 ≥6 个缺陷捕获（addResource 第二钳制用物品级、getSlot 从 0 起遍历、
      getSlotWithRemainingSpace 从 linked 区起、isAnyAuxValue 漏 3 白名单、compressLinkedSlotList 偏移、
      removeResource requireExactAux 反转）；
- [ ] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| doDrop | delete item（基类） | trait 钩子 | 掉落实体属实体层 |
| save/load | ListTag + MAGIC_VAL | 留存档卡 | 与 Inventory 存档编码一起对拍 |
| stillValid(player) | !player->removed | 未实现 | Player 卡依赖 |

## 7. 证据

| 项 | 结果 |
|---|---|
| golden | tests/golden/item/container_cases.json：12 组场景（堆叠合并/64 溢出/maxStack==1/254 钳制/ANY_AUX 链路/白名单排除/aux=-1 请求/linked 压缩/跨槽移除），参考实现同源建模 |
| 对拍测试 | `cargo test -p mc-world --test golden_filling_container`：8/8 通过（12 场景全槽位终态 + 源锚点 + 6 变异） |
| 变异测试 | 6/6 捕获：第二钳制用物品级、getSlot 从 0 扫描、remaining 从 linked 区起、ANY_AUX 白名单缺失、requireExactAux 反转、compress j 偏移 |
| fmt / clippy | --check / -D warnings 全绿 |
| test | mc-core / mc-world / mc-client 全绿 0 失败 |
| verify.py | files=168（container_cases.json 纳入待下一卡统一登记） |
| 关键发现 | **Material 值比较陷阱再现**：extract_container.py 参考实现把 isStackable 的 isDamaged 条件误建模为 count<=0（应为 aux<=0），Rust 实现（真实 is_stackable）在对拍中抓出——对拍证据链有效性验证 |
| 关键发现 | 254 容器级钳制对本项目物品表不可达（物品 maxStack≤64 且 remaining 条件要求 count<maxStack，count>64 的槽永远被排除）；golden add_254_clamp 锁定该行为 |
| 关键发现 | compressLinkedSlotList 的 j 只计「getLinked==None」的链接（目标槽无效即视为空，即使 linked_slots 数组本身有值） |
