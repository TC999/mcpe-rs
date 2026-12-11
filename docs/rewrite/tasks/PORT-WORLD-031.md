---
id: PORT-WORLD-031
title: Chest/Sign TileEntity（27 槽箱子 + 告示牌文本 + NBT，L1/L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_entity/chest.rs
  - crates/mc-world/src/tile_entity/sign.rs
  - crates/mc-world/tests/golden_chest_sign.rs
depends_on: [PORT-WORLD-030, PORT-WORLD-027]
equivalence: L1
estimate: 1d
---

## 1. 目标

移植 `ChestTileEntity`（27 槽箱子：FillingContainer 组合 + shouldSave/save/load NBT +
openness 开合动画状态机）与 `SignTileEntity`（4 行文本、MAX_LINE_LENGTH=15 字节截断、
save/load NBT、load 后 editable=false）。

邻居指针联网（checkNeighbors 的 n/e/w/s）、tileEvent/playSound 经 trait 钩子抽象；
NetherReactorTileEntity 属后续卡。

## 2. 行为规格（Spec）

### 2.1 ChestTileEntity（源 ChestTileEntity.h/.cpp）

| 项 | 语义 | 源 |
|---|---|---|
| 构造 | super(Chest) + FillingContainer(27, 0, CONTAINER, false)；openCount=0、openness=0、hasCheckedNeighbors=false | .cpp:7-17 |
| ItemsSize | 27（9*3） | .h:62 |
| getContainerSize | 27 | .cpp:19-22 |
| getMaxStackSize | 64 | :118-121 |
| getName | "container.chest" | :66-69 |
| shouldSave | 任一槽非空非 isNull → true | :71-75 |
| save | super(id/x/y/z) + Items ListTag（Slot byte + ItemInstance save，仅非空非 isNull 槽） | :99-116 |
| load | super + Items ListTag 读回（Slot byte & 0xff 定位；items[slot] 为 NULL 时先 new）；**无 "Items" 键时直接 return（保留清空态）** | :77-97 |
| startOpen/stopOpen | openCount++/--（tileEvent 经 trait） | :222-232 |
| triggerEvent(b0=EVENT_SET_OPEN_COUNT) | openCount=b1 | :215-220 |
| tick | ++tickInterval>=4*20 → tileEvent（节流）；oOpenness=openness；openCount>0&&openness==0 → 音效（邻居判断省略）；开合步进 ±0.10 钳 [0,1]；跨越 0.5 阈值 → 音效 | :168-213 |

### 2.2 SignTileEntity（源 SignTileEntity.h/.cpp）

| 项 | 语义 | 源 |
|---|---|---|
| 常量 | MAX_LINE_LENGTH=15、NUM_LINES=4 | .h:16-17 |
| 构造 | selectedLine=-1、editable=true | .cpp:4-10 |
| save | Text1..4 String（super id/x/y/z） | :12-21 |
| load | **editable=false 先置** + 读 Text1..4 + **字节截断到 15** | :23-35 |
| shouldSave | 恒 true | :37-39 |
| setEditable | editable=b | :45-47 |

## 3. 源行为笔记

- Chest 的 items 是 FillingContainer（指针数组）：空槽 NULL；load 时 NULL 槽先 new 再 load。
- load 无 "Items" 键 → 直接 return（**不**清空现有物品）——与 Furnace 不同。
- Sign load 的 editable=false 先于 super::load——任何加载都使告示牌只读。
- MAX_LINE_LENGTH 截断是 std::string::resize 字节截断（Rust 需等价字节截断，UTF-8 边界行为一致按字节）。
- Chest tick 的 openness 步进 0.10、上限 1、下限 0、音效阈值 0.5（邻居 n/w 判断省略——见差异）。

## 4. 映射设计

- `pub struct ChestTileEntity { base, container: FillingContainer, openness/o_openness: f32, open_count, tick_interval, has_checked_neighbors }`。
- 邻居/tileEvent/playSound 经 trait `ChestLevel`（默认空实现）；邻居指针 n/e/w/s 省略（登记差异）。
- `pub struct SignTileEntity { base, messages: [String; 4], selected_line, editable }`；
  字节截断按源 resize 语义（UTF-8 边界截断与 C++ 字节截断等价性登记——源为字节截断，Rust 用
  同样字节截断（截到 ≤15 字节且不切多字节字符中间→按 UTF-8 边界回退，登记差异））。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [ ] Chest：save→load round-trip L0（27 槽 Items ListTag）；无 Items 键 load 保留清空态；
      shouldSave 各分支；openness 动画序列（open/关闭/钳制）；
- [ ] Sign：save→load round-trip L0（Text1..4）；15 字节截断（ASCII 15/16、UTF-8 多字节）；
      load 后 editable=false；
- [ ] 变异测试 ≥6 个（Chest shouldSave 漏 isNull、load 无 Items 键误清空、Sign 截断漏、
      Sign load 后 editable=true、openness 步进方向反、openCount 钳制漏）；
- [ ] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 邻居指针 n/e/w/s | Level 查询（大箱子联动） | trait 钩子省略 | Level/实体系统未移植；单箱逻辑不受影响 |
| 音效 playSound | random.chestopen/chestclosed | trait 钩子省略 | 声音属客户端层 |
| Sign 截断 | std::string::resize 字节截断 | UTF-8 边界安全截断 | Rust String 必须合法 UTF-8；多字节字符不切半（中文 5 字符=15 字节内不受影响） |
| MAX_LINE_LENGTH 语义 | 15 字节 | 同（15 字节） | ASCII 文本一致 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_chest_sign`：15/15 通过（Chest NBT round-trip 27 槽 + 无 Items 键保留 + shouldSave 分支 + openness 动画（开/关/钳制/音效）+ triggerEvent + Sign round-trip + 截断（ASCII/UTF-8）+ load 后 editable=false + 6 变异） |
| NBT round-trip | Chest Items ListTag（Slot Byte + ItemInstance 三字段）27 槽全等；Sign Text1..4 String 全等 |
| openness 动画 | startOpen→10 tick 步进 0.10→钳 1.0；stopOpen→回落→钳 0；音效触发（chestopen/chestclosed 跨 0.5） |
| fmt / clippy | --check / -D warnings 全绿 |
| test | mc-core / mc-world / mc-client 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6 捕获：shouldSave 漏 isNull、load 无 Items 键误清空、Sign 截断漏、load 后 editable、openness 方向反、钳制漏 |
| 关键发现 | Sign 截断的 UTF-8 边界回退：15 字节边界恰为 5 个完整中文字符；多字节字符不切半（与源字节截断的等价性差异已登记） |
| 已知未覆盖 | 邻居指针联网（大箱子双格联动）、tileEvent/playSound 的实际音效、NetherReactorTileEntity |
