---
id: PORT-WORLD-037
title: "LevelData 存档核心（NBT round-trip/PlayerData clamp，L1/L0）"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level_data.rs
  - crates/mc-world/tests/golden_level_data.rs
depends_on: [PORT-WORLD-036]
equivalence: L1
estimate: 1d
---

## 1. 目标

移植 `LevelData` 存档核心：构造默认值、createTag/setTagData/getTagData 的 NBT 键集
（RandomSeed/GameType/SpawnX/Y/Z/Time/SizeOnDisk/LastPlayed/LevelName/StorageVersion/Platform/Player）、
loadedPlayerTag 保留、spawnMobs 重算、PlayerData 的 loadPlayer clamp 语义。

RegionFile 文件 IO、v1_write/v1_read 的 RakNet BitStream、LevelStorageSource 目录管理属后续卡。

## 2. 行为规格（Spec）

### 2.1 构造默认值（源 LevelData.cpp:3-20）

| 项 | 值 |
|---|---|
| xSpawn/ySpawn/zSpawn | 128/64/128 |
| seed | 0 |
| lastPlayed | 0 |
| generatorVersion | SharedConstants::GeneratorVersion（注入） |
| time | 0 |
| dimension | Dimension::NORMAL = 0 |
| playerDataVersion | -1 |
| storageVersion | 0 |
| gameType | GameType::Default |
| spawnMobs | (gameType == GameType::Survival) → Default 非 Survival → false |

### 2.2 setTagData（源 :159-177）

| 键 | 类型 | 值 |
|---|---|---|
| RandomSeed | Long | seed |
| GameType | Int | gameType |
| SpawnX/Y/Z | Int | xSpawn/ySpawn/zSpawn |
| Time | Long | time |
| SizeOnDisk | Long | sizeOnDisk |
| LastPlayed | Long | getEpochTimeS()（当前时间，测试注入） |
| LevelName | String | levelName |
| StorageVersion | Int | storageVersion |
| Platform | Int | **2**（硬编码） |
| Player | Compound | playerTag（存在时） |

### 2.3 getTagData（源 :179-200）

读回上表全部键（LastPlayed→lastPlayed(int)、SizeOnDisk→(int)）；
**spawnMobs = (gameType == Survival) 重算**；Player compound → loadedPlayerTag 保留。

### 2.4 PlayerData::loadPlayer（源 PlayerData.h:21-52）

| 项 | 语义 |
|---|---|
| pos 钳 | x/z 钳 [4, 252]、y 钳 [4, 126] |
| motion | |v|>10 → 0 |
| rot 钳 | ±100000 |
| 赋值 | x/y/z + xo/xOld 快照、rot+rotO、fallDistance/onFire/airSupply/onGround、setPos(pos) |

### 2.5 GameType（GameType.h）

Default/Survival/Creative——spawnMobs 仅 Survival。GameType::Default 值查 GameType.h（本卡以常量注入，实际值 0）。

## 3. 源行为笔记

- LastPlayed 在 setTagData 时**总是写当前时间**（getEpochTimeS()）——round-trip 后 lastPlayed 字段变
  为读取时的 LastPlayed 值（写入的当前时间）。测试注入固定 epoch。
- Platform 硬编码 2（源 :172）。
- getTagData 的 SizeOnDisk cast long→int。
- PlayerData::loadPlayer 的 pos clamp 先于 setPos（x/y/z 赋值后 setPos(原始 pos)——注意源 :24-26
  先 clamp 赋值再 :47 setPos(pos.x 原值)——**AABB 用原值 pos，坐标用 clamp 值**（源不一致行为，锁定）。
- loadedPlayerTag 是深拷贝（copy()）。

## 4. 映射设计

- `pub struct LevelData { seed, x_spawn, y_spawn, z_spawn, time, size_on_disk, last_played, level_name, dimension, game_type, storage_version, spawn_mobs, generator_version, player_data_version, player_data, loaded_player_tag: Option<BTreeMap> }`。
- epoch 注入：`pub struct LevelData { ..., epoch_fn: i64 }`（测试固定）——用字段 current_epoch 替代。
- PlayerData clamp 为纯函数（可对拍）。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [ ] golden 构造默认值锚点；
- [ ] setTagData 键集全对拍（含 Platform=2 硬编码）；
- [ ] NBT round-trip L0：setTagData → encode/decode → getTagData 全等（Player compound 保留）；
- [ ] spawnMobs 重算（Survival → true）；
- [ ] PlayerData clamp（x/z 4..252、y 4..126、rot ±100000、motion >10 清零）；
- [ ] 变异测试 ≥6 个（Platform 硬编码 2 漏、spawnMobs 重算漏、Player compound 保留漏、
      PlayerData y 钳 126→128、motion 清零阈值漏、GameType 类型错）；
- [ ] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| RegionFile/v1_write | 文件 IO/BitStream | 省略 | 文件层/网络层属后续卡 |
| PlayerData.inventorySlots | 旧槽位数组（deprecated） | 省略 | 源已注释废弃 |
| epoch | getEpochTimeS() | 注入字段 | 确定性测试 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_level_data`：12/12 通过（构造默认值锚点 + setTagData 键集全对拍（含 Platform=2 硬编码/LastPlayed=epoch 注入）+ NBT round-trip L0（encode/decode/getTagData 全等 + Player compound 保留）+ spawnMobs 重算（Survival→true/Creative→false）+ PlayerData clamp（x/z 4..252、y 4..126、rot ±100000、motion >10 清零）+ 6 变异） |
| fmt / clippy | --check / -D warnings 全绿 |
| test | mc-core / mc-world / mc-client 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6 捕获：Platform 硬编码、spawnMobs 重算、Player compound 保留、PlayerData y 钳 126、motion 清零阈值、GameType 枚举序 |
| 关键发现 | friction2 类归一化类似物：**LastPlayed 在 setTagData 时总是写当前时间**（getEpochTimeS()）——round-trip 后 last_played 为读取值 |
| 关键发现 | 源 loadPlayer 的不一致：坐标用 clamp 值、setPos 用原始 pos（AABB 与坐标不同步）——锁定为 PlayerData::load_player_values 仅返回 clamp 值（登记） |
| 已知未覆盖 | RegionFile 文件 IO、v1_write/v1_read BitStream、LevelStorageSource 目录管理、inventorySlots 废弃字段 |
