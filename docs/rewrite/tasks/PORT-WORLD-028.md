---
id: PORT-WORLD-028
title: Inventory 玩家背包（selected 链接 + 攻击/挖掘汇总 + setupDefault，L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/inventory.rs
  - crates/mc-world/tests/golden_inventory.rs
  - tests/golden/item/inventory_cases.json
  - tools/golden/extract_container.py
source_files:
  - cpp/handheld/src/world/entity/player/Inventory.h
  - cpp/handheld/src/world/entity/player/Inventory.cpp
  - cpp/handheld/src/world/level/material/Material.h
depends_on: [PORT-WORLD-027]
equivalence: L1
estimate: 1d
---

## 1. 目标

移植 `Inventory`（玩家背包）：构造布局（36+9 槽）、selected 选择槽、getSelected/selectSlot/
moveTo* 链接转发、getAttackDamage/canDestroy/getDestroySpeed 汇总、add 的 creative/fake 分支、
removeItem(samePtr) 槽移除、setupDefault（WIN32 分支物品清单 + count=5 + Sel 映射）。

Player 交互（doDrop→player->drop、stillValid 的玩家状态/距离）经 trait/字段抽象留待 Player 卡。

## 2. 行为规格（Spec）

### 2.1 构造（源 Inventory.cpp:11-21）

| 项 | 值 |
|---|---|
| super 参数 | (36 + MAX_SELECTION_SIZE, MAX_SELECTION_SIZE=9, ContainerType::INVENTORY=-1, creativeMode) |
| selected 初值 | 0 |
| 构造后 | setupDefault() + compressLinkedSlotList(0) |

### 2.2 选择槽（源 Inventory.h:26-37, .cpp:26-37, :325-331）

| 方法 | 语义 |
|---|---|
| getSelected() | getLinked(selected) |
| selectSlot(slot) | 0<=slot<9 → selected=slot（越界忽略） |
| getSelectionSize() | 9（静态） |
| moveToSelectedSlot(inv,propagate) | linkSlot(selected, inv, propagate) |
| moveToSelectionSlot(sel,inv,propagate) | linkSlot(sel, inv, propagate) |
| moveToEmptySelectionSlot(inv) | linkEmptySlot(inv) |
| POP_TIME_DURATION | 5（常量，未参与逻辑） |

### 2.3 汇总查询（源 .cpp:300-323）

| 方法 | 语义 |
|---|---|
| getAttackDamage(entity) | getSelected() 的 getAttackDamage；无选中 → **1** |
| canDestroy(tile) | tile.material.isAlwaysDestroyable → true；否则 getSelected() 的 canDestroySpecial；无选中 → false |
| getDestroySpeed(tile) | item 存在且 **id>=256** → 查表 getDestroySpeed；否则 1.0 |

canDestroy 用 Material::isAlwaysDestroyable（tile_table 的 material.always_destroyable）。

### 2.4 add / removeItem（源 .cpp:344-359）

| 方法 | 语义 |
|---|---|
| add(item) | isCreative \|\| player->hasFakeInventory → true；否则 super::add |
| removeItem(samePtr) | i∈[9, size) 中 items[i]==samePtr（指针身份）→ clearSlot(i) true；无则 false |

指针身份在 Rust 无对应；语义「移除该物品所在槽」→ 按值全等匹配（id/count/aux），差异登记。

### 2.5 setupDefault（源 :43-292，WIN32 非演示分支）

| 步骤 | 语义 |
|---|---|
| 清单 | addItem 一长串 Tile/Item 实例（WIN32 创造分支 60+ 项 / 生存分支 10 项，见源 :123-269） |
| Sel[] | Sel[i]=addItem(...) 记录选择槽映射（缺省 0） |
| 后处理 | i<9 的槽强制清空（LOGE 检查）；isCreative 时所有槽 count=5；linkedSlots[i]=Sel[i] |

clearInventoryWithDefault = clearInventory + setupDefault（:294-298）。

## 3. 源行为笔记

- 构造 45 槽 = 36 背包 + 9 选择位；linked 区是**前 9 槽**（items[0..9] 恒空，通过 linkedSlots 映射到背包）。
- setupDefault 的 addItem 先塞满 [0..)，随后前 9 槽清空、isCreative 全部 count=5——顺序不可颠倒。
- getDestroySpeed 的 id>=256 条件：方块物品（id<256）走 1.0。
- removeItem 的指针身份按值等价替代（差异登记）；调用方（菜单搬运）语义一致。

## 4. 映射设计

- `pub struct Inventory { pub base: FillingContainer, pub selected: i32, pub fake_inventory: bool }`
  （组合；player 状态在 Player 卡接入）。
- setupDefault：清单数据化（id/count/aux 三元组数组 + sel 映射），WIN32 分支。
- canDestroy 的 always_destroyable 经 tile_table.material 查询。
- golden：selectSlot/getSelected 链、getAttackDamage（剑/徒手）、canDestroy（always_destroyable
  与工具 special）、getDestroySpeed（方块物品 1.0 vs 工具）、setupDefault 结构、removeItem。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [x] setupDefault 结构测试：构造后前 9 槽全空、isCreative 槽 count=5、linked 数组与 Sel 一致（容内清单为
      平台编译数据 L3，按 04 §2「越靠近表现层越依赖单元/场景测试」采用源锚点+变异，不做 golden JSON）；
- [x] 选择槽转发链 / 汇总查询（attack/canDestroy/destroySpeed）/ removeItem 的源锚点抽查；
- [x] 变异测试 ≥5 个（getAttackDamage 无选中返回非 1、canDestroy 漏 alwaysDestroyable、
      getDestroySpeed 丢 id>=256 条件、setupDefault 顺序颠倒、removeItem 匹配错位）；
- [x] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| removeItem(samePtr) | 指针身份 | 值全等匹配 | Rust 无堆指针身份；调用方语义「清掉该物品所在槽」一致 |
| doDrop/stillValid | player->drop / removed / 距离 | trait/字段留 Player 卡 | Player 类型未移植 |
| setupDefault 平台宏 | DEMO_MODE/WIN32/RPI 条件编译 | 仅 WIN32 非演示分支 | 开发主平台；DEMO/RPI 分支登记后续按需 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_inventory`：9/9 通过（源锚点 + 选择链 + 汇总查询 + add/remove + 5 变异） |
| setupDefault 结构 | 构造后前 9 槽全空、creative 全槽 count=5、compress 后链接表紧凑化（Sel 缺省 0 的空链接被移除）、**creative 清单 63 项 > 36 空槽 → addItem 扩容 numTotalSlots 45→72**（源 :507-513 行为，锚点锁定） |
| 内容清单 | CREATIVE_WIN32 63 项 / SURVIVAL_WIN32 10 项（源 :123-269 顺序与 Sel 映射逐项对照） |
| fmt / clippy | --check / -D warnings 全绿 |
| test | mc-core / mc-world / mc-client 全绿 0 失败 |
| verify.py | files=168 |
| 变异测试 | 5/5 捕获：attack 无选中非 1、canDestroy 漏 alwaysDestroyable、destroySpeed 丢 id>=256、setupDefault 顺序颠倒、removeInstance 匹配错位 |
| 关键发现 | 构造末行 compress(0) 会把 Sel 缺省 0 的空链接移除并紧凑化——选择槽索引在压缩后与原始 Sel 索引错位（源行为，玩家 UI 的选择索引即压缩后索引） |
| 关键发现 | creative 背包被默认清单撑大至 72 槽（源 addItem 扩容分支），containerSize() 返回扩容后值 |
