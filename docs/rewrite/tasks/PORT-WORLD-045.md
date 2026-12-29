---
id: PORT-WORLD-045
title: "区块 Feature 装饰集成（postProcess）+ 字体资产恢复"
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/levelgen.rs
  - crates/mc-world/src/level.rs
  - crates/mc-world/src/biome.rs
  - crates/mc-world/src/level_source.rs
  - crates/mc-world/src/feature/plant.rs
  - crates/mc-world/src/feature/mod.rs
  - crates/mc-world/tests/golden_decorate.rs
  - crates/mc-client/src/worldgen.rs
depends_on: [PORT-WORLD-044, PORT-WORLD-009, PORT-WORLD-010]
equivalence: L1
estimate: 1.5d
---

## 1. 目标

补齐 S1 遗留项「Feature 装饰」：把已移植的 Feature 按源 RandomLevelSource::postProcess
的顺序与随机数消耗串进区块生成；同时恢复 M3 遗留的字体资产（本地从只读源复制）。

## 2. 行为规格（Spec 摘要）

### 2.1 postProcess 随机种子（RandomLevelSource.cpp:230-233）
- random.setSeed(seed)；xScale = nextInt()/2*2+1；zScale = nextInt()/2*2+1；
- random.setSeed(((xt*xScale)+(zt*zScale)) ^ seed)。

### 2.2 装饰顺序与次数（:266-453）
- 黏土 10（y 0..128）；
- 土 20×32、砂砾 10×32、煤 20×16、铁 20×8（y<64）、金 2×8（y<32）、
  红石 8×7（y<16）、绿宝石 1×7（y<16）、青金石 1×6（y=nextInt(16)+nextInt(16)）；
- 树：oFor=(forestNoise/8+nextFloat*4+4)/3；random.nextInt(10)==0 → +1；
  按生物群系加/减（forest/rainforest +oFor+2、seasonalForest/taiga +oFor+1、
  desert/tundra/plains -20）；每棵用 biome.getTreeFeature(&random)；
- 花 2、玫瑰 1/2、蘑菇1 1/4、蘑菇2 1/8；
- 甘蔗 10；仙人掌（沙漠 +5）；
- 水涌泉 50（y=nextInt(nextInt(120)+8)）、岩浆涌泉 20（三层 nextInt）；
- MobSpawner::postProcessSpawnMobs（后续卡）；
- 顶层雪：temp<0.5 且地表上空且下方 blocksMotion 且非冰 → topSnow。

### 2.3 树特征选择（Biome.cpp:140 + 子类覆写）
- Forest：nextInt(5)==0 → Birch，否则 nextInt(3)（空分支但消耗）→ Tree；
- RainForest：nextInt(3) → Tree；
- Taiga：nextInt(3)==0 → Pine，否则 Spruce；
- 其它：base nextInt(10) → Tree。

### 2.4 甘蔗规则（ReedTile.h:41-55）
- 下方同 id 或 grass/dirt/sand，且四邻下方材质为 water。

## 3. 源行为笔记

- getTreeFeature 在非覆盖生物群系会先消耗 nextInt(10)，即使结果不用——随机序列不能省。
- postProcess 的 biome 取的是 xo+16/zo+16（区块外 1 格），不是区块中心。
- 顶层雪用 getBiomeBlock(xo+8, zo+8, 16, 16) 的温度，不是区块原点的温湿度。
- ClayFeature::place 的 sin/cos 是 C 库不是 Mth 查表（PORT-WORLD-009 已锁定）。
- 本地 assets/font/default.png 需从 cpp/handheld/project/android/assets/font/default.png 复制
  （与 golden font_default.rgba 逐字节一致）；assets/images/font/default8.png 不匹配。

## 4. 映射设计

- mc-world/src/levelgen.rs：post_process_random / decorate_chunk / place_top_snow。
- mc-world/src/level.rs：Level 的 BlockWorld 实现（tile/material/rawBrightness/canSeeSky/heightmap）。
- mc-world/src/biome.rs：choose_tree（含随机消耗）。
- mc-world/src/feature/plant.rs：ReedsFeature + TallgrassFeature + reed_may_place。
- mc-world/src/level_source.rs：TerrainGenerator::forest_noise_value。
- mc-client/src/worldgen.rs：生成后调用装饰 + 顶层雪。
- unsafe：无。新依赖：无。

## 5. 验收标准（Acceptance）

- [x] postProcess 种子公式与源一致
- [x] 装饰确定性：同种子两次生成逐格一致
- [x] 森林生成原木 + 矿脉；沙漠不生成树
- [x] 顶层雪：冷区覆盖、热区不覆盖
- [x] Level 的 BlockWorld 适配读写/材质
- [x] 字体资产恢复后 12 个字体相关用例可运行（golden_font 4/4）
- [x] fmt / clippy / test 全绿

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| MobSpawner postProcess | 生成初始生物 | 未接（后续卡） | 依赖 MobSpawner 卡 |
| 光照相关判定 | 完整光照 BFS | heightmap 近似 | 光照 BFS 属后续卡 |
| HeavyTile::instaFall | 生成期全局开关 | 未接 | 砂砾下落逻辑属后续卡 |
| 洞穴（LargeCaveFeature） | getChunk 中注释掉 | 不调用 | 源已注释 |

## 7. 证据

| 项 | 结果 |
|---|---|
| 测试 | cargo test -p mc-world --test golden_decorate：**8/8 通过** |
| 回归 | mc-client s1_play 23/23；golden_font 4/4 |
| 字体资产 | assets/font/default.png（从 android/assets 复制，与 golden rgba 完全一致） |
| fmt / clippy | cargo fmt --all / cargo clippy -p mc-world -p mc-client --all-targets -- -D warnings 全绿 |
| 已知未覆盖 | MobSpawner 初始生成、光照 BFS、高度图对光照的精确语义 |
| 下一步 | 光照 BFS / ItemEntity 拾取 / MobSpawner / HUD / 指针锁定 |
