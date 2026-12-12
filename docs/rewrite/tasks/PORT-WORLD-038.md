---
id: PORT-WORLD-038
title: "RegionFile 分区 IO + level.dat 文件轮转（L1/L0）"
status: ready
owner: ai
owned_paths:
  - crates/mc-world/src/storage/mod.rs
  - crates/mc-world/src/storage/region_file.rs
  - crates/mc-world/src/storage/level_dat.rs
  - crates/mc-world/tests/golden_storage.rs
depends_on: [PORT-WORLD-037]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

移植存档文件层：RegionFile 分区文件（chunks.dat 的 4096 扇区分配/offset 表/读写）、
level.dat 的写读（version+size+NBT payload）与三层轮转（level.dat_new → level.dat → 
level.dat_old）、readPlayerData（player.dat）。

chunk 的 LevelChunk 数据打包（blocks/data/skyLight/blockLight/updateMap 的字节序列）
与 TileEntities/Entities NBT 段属后续卡（LevelChunk 结构依赖）。

## 2. 行为规格（Spec）

### 2.1 RegionFile（源 RegionFile.cpp 全文）

| 项 | 值/语义 |
|---|---|
| SECTOR_BYTES | 4096；SECTOR_INTS=1024；SECTOR_COLS=32 |
| 文件名 | basePath + "/chunks.dat" |
| offsets[1024] | int 表：offset = (sectorNum << 8) | sectorCount |
| open | r+b 打开 → 读 1024 int offset 表；标记 sector 0 占用；各 offset 的 [base, base+count) 占用。无文件 → w+b 创建（写全零表） |
| readChunk(x,z) | offset==0 → false；seek sectorNum*4096；读 length int；length -= 4；读 data |
| writeChunk(x,z,data) | size = data.len()+4；sectorsNeeded = size/4096+1；>256 拒绝；同 slot 且 sectorCount==sectorsNeeded → 原位覆盖；否则释放旧区 → 找 runLength>=sectorsNeeded 空槽（不足则文件尾追加空扇区）→ offsets=(slot<<8)|sectorsNeeded → 占用 → 写 → 单 int 写回 offset 表 |
| write(sector, data) | seek sector*4096；写 size int；写 data |

### 2.2 level.dat 格式（源 ExternalFileLevelStorage.cpp:214-252/:151-212）

文件 = [i32 version][i32 size][size 字节 payload]。
version>=2 → payload 为 NBT CompoundTag（NbtIo 格式——mc_core::nbt 编码）；version==1 → v1 BitStream（省略）。
LevelData::setTagData 产出 NBT 键集（037 卡）。

### 2.3 三层轮转（源 :113-143）

1. levelData.setStorageVersion(SharedConstants::StorageVersion)（注入常量）
2. writeLevelData(level.dat_new)
3. remove level.dat_old；存在 level.dat → rename → level.dat_old
4. rename level.dat_new → level.dat

### 2.4 readLevelData（源 :151-212）

先 level.dat，失败回退 level.dat_old；读 version/size；size 越界/<=0 → 失败；
version>=2 → NBT → getTagData。readPlayerData：player.dat 同构（version/size/payload）。

## 3. 源行为笔记

- offset 表是 **1024 个 int**（非 MC 桌面版的 byte 三元组）：chunk 索引 x + z*32。
- sectorsNeeded = size/4096 + 1（源 :135——即使 size 恰好整除也多 1 扇区）。
- extendFile 分支：追加 (sectorsNeeded - runLength) 个空扇区（1024 int 全零写入）。
- offset 表单条写回（:199-200 只写当前 chunk 的 4 字节）。
- level.dat 的 size 检查：size > 剩余文件大小 或 <=0 → break（返回 true 但数据未载）。
- StorageVersion 注入：SharedConstants::StorageVersion（源 :120）。

## 4. 映射设计

- region_file.rs：RegionFile { file: std::fs::File, offsets: [i32; 1024], sector_free: BTreeMap<i32, bool> }——std::fs 文件 IO（无新依赖）。
- level_dat.rs：write_level_data(path, &LevelData, player_tag, storage_version, epoch) /
  read_level_data(dir, &mut LevelData) / save_level_data 三层轮转 / read_player_data。
- NBT payload 用 mc_core::nbt encode/decode（Tag::Compound）。
- unsafe：无。新依赖：无（std::fs）。

## 5. 验收标准（Acceptance）

- [ ] golden RegionFile round-trip：新文件创建（全零 header 4096 字节）→ 多 chunk 写 → 重开 → 读回一致；
- [ ] 扇区重用（同尺寸重写原位）与扩展（大 chunk 触发追加）；offset 表字节验证；
- [ ] level.dat round-trip：setTagData → 写 → 读 → getTagData 全等（含 Player compound）；
- [ ] 三层轮转（level.dat_old 存在、level.dat_new 消失）；level.dat_old 回退读取；
- [ ] size 越界/<=0 拒绝；sectorsNeeded>256 拒绝；
- [ ] 变异测试 ≥6 个（扇区数公式 +1 漏、offset 表单条写回漏、轮转顺序错、size 校验漏、
      Platform 键丢、sector 0 占用漏）
- [ ] fmt / clippy / test / verify.py 全绿。

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| v1 BitStream | version==1 旧格式 | 省略（version>=2 NBT 路径） | v1 为旧版兼容，需 Cloth 转换器 |
| chunk 的 TileEntities/Entities 段 | loadEntities/saveEntities | 后续卡 | LevelChunk 结构依赖 |
| logAssert | LOGI 日志 | assert（测试内） | 行为等价（失败即错） |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | `cargo test -p mc-world --test golden_storage`：15/15 通过（新文件 header 全零 4096 字节 + round-trip（100B/5000B 跨扇区/重开读回/未写 chunk None）+ 同尺寸原位覆盖（offset 不变）+ 增长重定位（邻居不受影响）+ 超限拒绝（sectorsNeeded>256）+ level.dat round-trip（键集全等含 Player compound）+ 三层轮转 + level.dat_old 回退 + size 越界拒绝 + player.dat round-trip + 6 变异） |
| fmt / clippy | --check / -D warnings 全绿 |
| test | mc-core / mc-world 全绿 0 失败 |
| verify.py | files=168, generator=golden@PORT-WORLD-025 |
| 变异测试 | 6/6 捕获：sectorsNeeded +1 漏（4096B 数据截断）、offset 表单条写回漏（重开丢失）、轮转顺序、size 越界守卫、Platform 键丢失、sector 0 占用漏 |
| 关键发现 | **Windows 上 File::create 的句柄无 GENERIC_READ**（os error 5 拒绝访问）——源 C++ 用 "w+b"（读写），Rust 需 OpenOptions::read(true).write(true).create(true).truncate(true) |
| 已知未覆盖 | LevelChunk 数据打包（blocks/data/light/updateMap 字节序列）、TileEntities/Entities NBT 段（LevelChunk 结构依赖）、v1 BitStream/Cloth 转换器、LevelStorageSource 目录管理 |
| 环境限制登记 | mc-client golden_button_matches_cpp 依赖 assets/font/default.png——.gitignore:28 忽略整个 assets 目录（资产从未入库），本地缺失即失败；与 038 无关（M3 渲染卡遗留环境限制，同 offscreen_ 先例） |