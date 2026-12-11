---
id: PORT-WORLD-030
title: FurnaceRecipes + FurnaceTileEntity（烧炼表 + 熔炉 tick 状态机 + NBT，L1/L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/tile_entity/**
  - crates/mc-world/tests/golden_furnace.rs
  - tests/golden/item/furnace_cases.json
  - tools/golden/extract_furnace.py
source_files:
  - cpp/handheld/src/world/item/crafting/FurnaceRecipes.h
  - cpp/handheld/src/world/item/crafting/FurnaceRecipes.cpp
  - cpp/handheld/src/world/level/tile/entity/TileEntity.h
  - cpp/handheld/src/world/level/tile/entity/TileEntity.cpp
  - cpp/handheld/src/world/level/tile/entity/FurnaceTileEntity.h
  - cpp/handheld/src/world/level/tile/entity/FurnaceTileEntity.cpp
  - cpp/handheld/src/world/level/tile/FurnaceTile.h
depends_on: [PORT-WORLD-029, PORT-WORLD-026]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

移植熔炉烧炼链：`FurnaceRecipes`（13 条烧炼表）、`TileEntity` 基座（type/位置/NBT id 映射）、
`FurnaceTileEntity`（3 槽值数组、litTime/litDuration/tickCount 状态机、tick 点火/烧炼/熄灭、
canBurn/burn/getBurnDuration/isFuel、getBurnProgress/getLitProgress、save/load NBT L0）。

Level 交互（isClientSide/setLit 方块切换/setChanged）经 trait `FurnaceLevel` 抽象；
玩家距离校验（stillValid）与 NetherReactor/Chest/Sign TileEntity 属后续卡。

## 2. 行为规格（Spec）

### 2.1 TileEntity 基座（源 TileEntity.h:16-23/:74-94, .cpp:57-89）

| 项 | 值 |
|---|---|
| TileEntityType | Undefined=0 / Furnace=1 / Chest=2 / NetherReactor=3 / Sign=4 |
| 构造默认 | data=-1、remove=false、clientSideOnly=false |
| save 基础 | putString("id", 类型名) + putInt("x"/"y"/"z")；类型名映射 Furnace/Chest/NetherReactor/Sign（initTileEntities :35-50） |
| load 基础 | 读 x/y/z int |
| distanceToSqr | (x+0.5-xp)² + (y+0.5-yp)² + (z+0.5-zp)² |

### 2.2 FurnaceRecipes（源 FurnaceRecipes.cpp:36-58，13 条）

| 输入 | 输出 |
|---|---|
| ironOre(15) | ironIngot(265) |
| goldOre(14) | goldIngot(266) |
| emeraldOre(56) | emerald(264) |
| sand(12) | glass(20) |
| porkChop_raw(319) | porkChop_cooked(320) |
| beef_raw(363) | beef_cooked(364) |
| chicken_raw(365) | chicken_cooked(366) |
| stoneBrick(4) | rock(1) |
| clay(337) | brick(336) |
| cactus(81) | dye_powder GREEN(351,1,2) |
| mushroom2(40) | dye_powder RED(351,1,1) |
| treeTrunk(17) | coal aux=CHAR_COAL(263,1,1) |
| netherrack(87) | netherbrick(405) |

isFurnaceItem：表内含 id；getResult：查表或空实例；insert 语义：**同 id 重复注册不覆盖**（std::map::insert）。

### 2.3 FurnaceTileEntity 状态机（源 .cpp:13-246）

| 项 | 语义 | 源 |
|---|---|---|
| 槽位 | SLOT_INGREDIENT=0 / SLOT_FUEL=1 / SLOT_RESULT=2；items 为**值数组**（恒非空指针，空=isNull 实例） | .h:64-68 |
| BURN_INTERVAL | 200（10*20 tick） | .h:17 |
| tick | wasLit 记录 → litTime>0 则 --；非客户端：litTime==0 && canBurn → 点火（litDuration=litTime=getBurnDuration(fuel)，>0 则扣 1 燃料）；isLit&&canBurn → ++tickCount==200 → burn()；否则 tickCount=0；wasLit!=isLit → changed+setLit | :135-180 |
| burn | 结果槽空→放 result；同 id→count++；--items[0].count≤0→setNull | :188-196 |
| canBurn | 原料空→false；getResult 空→false；结果槽空→true；!sameItem(result)→false；count<64 && count<result.maxStack→true；count<burnResult.maxStack→true | :214-223 |
| getBurnDuration | 空→0；id<256 且 material==wood→300；stick(280)→100；coal(263)→1600；否则 0 | :226-241 |
| isFuel | getBurnDuration>0 | :243-246 |
| getBurnProgress(max) | tickCount*max/200 | :122-124 |
| getLitProgress(max) | litDuration==0→200；litTime*max/litDuration | :126-129 |
| shouldSave | litTime>0 或任一槽非空 | :59-64 |
| isFinished | _canBeFinished && finished（tick 无产出时 finished=true） | :182-185/:174-179 |
| save | super(id/x/y/z) + BurnTime/CookTime short + Items ListTag（Slot byte + ItemInstance save，仅非空槽） | :94-112 |
| load | Items ListTag 读回（Slot byte 定位）+ BurnTime/CookTime short + litDuration=getBurnDuration(fuel) | :66-92 |
| setItem | count 钳到 64 | :48-53 |
| removeItem | count>=slot.count→整体返回并清；否则 split 返回、count==0 清 | :33-46 |

## 3. 源行为笔记

- `items` 是值数组：空槽是 isNull 的默认实例（与 FillingContainer 的 NULL 指针语义不同）。
- tick 的点火条件是 `litTime == 0`（非 <=0）：litTime 为负时行为不同（源如此）。
- burn 的结果槽 count++ **无上限检查**（canBurn 已保证未满）。
- load 的 litDuration 来自 getBurnDuration(fuel)（重算而非 NBT）。
- shouldSave 与 partitionTileEntities 的去重语义留存档卡。
- getLitProgress 的 litDuration==0 → BURN_INTERVAL 兜底。

## 4. 映射设计

- `pub struct FurnaceRecipes { recipes: BTreeMap<i32, (i32, i32, i32)> }`（insert 不覆盖语义用 entry 判空）。
- `pub struct TileEntityBase { type_id, x, y, z, data, removed }` + `save_base/load_base`（NBT id/x/y/z）。
- `pub struct FurnaceTileEntity { base, lit_time, lit_duration, tick_count, items: [ItemInstance; 3], finished, can_be_finished }`。
- Level 交互经 trait `FurnaceLevel { is_client_side, set_lit(lit), on_changed }`；测试用记录型实现。
- NBT 经 mc-core Tag（BTreeMap Compound + List）。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [ ] golden 烧炼表 13 条全对拍；getBurnDuration ≥6 输入；
- [ ] golden tick 序列 ≥4 组（点火/烧炼完成产物/熄灭/燃料耗尽续烧）全对拍；
- [ ] NBT save→load round-trip L0（BurnTime/CookTime/Items 三槽）；
- [ ] 变异测试 ≥6 个（点火条件 <=0、burn 无 count--、getBurnDuration wood 300→200、
      canBurn 漏 sameItem、litProgress 兜底漏、save 漏 BurnTime）；
- [ ] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| stillValid | level->getTileEntity 比较 + 玩家距离 | 未实现 | Level/Player 卡依赖 |
| setLit | FurnaceTile::setLit 方块切换 | trait 钩子 | Level 写入属 level 层 |
| partitionTileEntities | 存档去重 | 留存档卡 | 存档组织属 037+ |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_furnace`：15/15 通过（烧炼表 13 条锚点 + getBurnDuration 6 输入 + tick 点火/烧炼/熄灭 3 序列 + canBurn 分支 + burn 产出 + progress + NBT round-trip + shouldSave/setItem/removeItem + 6 变异） |
| NBT round-trip | save→encode→decode→load：BurnTime/CookTime Short + Items ListTag（Slot Byte + ItemInstance 三字段）+ x/y/z Int 全等；load 后 litDuration 重算（coal→1600） |
| tick 序列 | 点火（litTime=1600、燃料-1、setLit(true)）→ 199 tick 无产出 → 第 200 tick burn（产物 ironIngot、原料-1）；熄灭（setLit(false)、tickCount=0） |
| fmt / clippy | --check / -D warnings 全绿 |
| test | mc-core / mc-world / mc-client 全绿 0 失败（furnace_debug.rs 临时诊断已删） |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6 捕获：点火 <=0、burn 漏减原料、wood 300→200、canBurn 漏 sameItem、litProgress 兜底漏、save 漏 BurnTime |
| 关键发现 | isFinished 恒 false——源 _canBeFinished 仅由 startOpen/stopOpen 置位但两者被注释（:204-212），行为锁定 |
| 关键发现 | litTime 点火 tick 内不被 --（-- 在点火前执行），点火后 litTime==litDuration |
| 已知未覆盖 | FurnaceTile::setLit 的方块切换（写入 furnace_lit id 62）经 trait 钩子，方块切换本身属 level 层 |
