---
id: PORT-WORLD-003
title: 移植 Biome 分类表与 BiomeSource 温湿度/生物群系查询（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/biome.rs
  - crates/mc-world/src/biome_source.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_biome.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/biome/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-003.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/biome/Biome.h
  - cpp/handheld/src/world/level/biome/Biome.cpp
  - cpp/handheld/src/world/level/biome/BiomeSource.h
  - cpp/handheld/src/world/level/biome/BiomeSource.cpp
depends_on: [PORT-WORLD-002]
equivalence: L1
estimate: 1d
---

# PORT-WORLD-003 · Biome 分类表与 BiomeSource

## 1. 目标

逐层对拍策略的第二层。移植：

1. `Biome` 分类：`getBiome(temperature, downfall)` 的 64×64 查找表与 `_getBiome` 决策树
2. `BiomeSource`：温湿度/噪声三张 PerlinNoise 图 → 逐点温度、湿度、生物群系

这是 `RandomLevelSource::getHeights` 的直接依赖（地形高度需要 `temperatures` / `downfalls` 数组）。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| S-1 缩放常量 | - | - | `zoom = 2`；`tempScale = 2/80`；`downfallScale = 2/40`；`noiseScale = 1/4` | L1 |
| S-2 三张噪声图 | `seed` | - | `temperatureMap(&rndTemp, 4)`、`downfallMap(&rndDownfall, 4)`、`noiseMap(&rndNoise, 2)` | L1 |
| S-3 子随机种子 | `seed` | - | `rndTemperature = seed*9871`、`rndDownfall = seed*39811`、`rndNoise = seed*543321` | L1 |
| S-4 温度合成 | - | 区块坐标 | `temp = (t*0.15+0.7)*0.99 + noise*0.01`，再 `1-(1-t)²`，钳制 [0,1] | L1 |
| S-5 湿度合成 | - | 同上 | `downfall = (d*0.15+0.5)*0.998 + noise*0.002`，钳制 [0,1] | L1 |
| S-6 噪声项 | - | - | `noise = noises[pp]*1.1 + 0.5`（**不钳制**） | L1 |
| S-7 循环顺序 | - | `w × h` | 外层 `yy`（0..w），内层 `xx`（0..h）——**注意参数顺序被源写成 `w,w`** | L1 |
| S-8 区域尺度 | - | - | 温度用 `tempScale`、湿度用 `downfallScale`、噪声用 `noiseScale`；`pow` 分别 0.25 / 0.3333 / 0.588 | L1 |
| S-9 `getBiome` 索引 | - | `temp, downfall ∈ [0,1]` | `a = (int)(temp*63)`、`b = (int)(downfall*63)`，取 `map[a + b*64]` | L1 |
| S-10 `_getBiome` 决策树 | - | `temp, downfall` | 先 `downfall *= temperature`，再按 §3 的分支返回 | L1 |
| S-11 查找表 | - | - | `map[a + b*64] = _getBiome(a/63, b/63)`，a,b ∈ [0,63] | L1 |
| S-12 生物群系属性 | - | - | 11 种 biome 的 `topMaterial`/`material`/`color`/`leafColor`/`name` 与源一致 | L1 |

## 3. 源行为笔记

### Biome 分类（`Biome.cpp:161-193`）

```cpp
Biome* Biome::_getBiome(float temperature, float downfall) {
    downfall *= (temperature);              // 注意：先乘
    if (temperature < 0.10f) return tundra;
    else if (downfall < 0.20f) {
        if (temperature < 0.50f) return tundra;
        else if (temperature < 0.95f) return savanna;
        else return desert;
    } else if (downfall > 0.5f && temperature < 0.7f) return swampland;
    else if (temperature < 0.50f) return taiga;
    else if (temperature < 0.97f) {
        if (downfall < 0.35f) return shrubland;
        else return forest;
    } else {
        if (downfall < 0.45f) return plains;
        else if (downfall < 0.90f) return seasonalForest;
        else return rainForest;
    }
}
```

### 查找表（`Biome.cpp:97-107`）

```cpp
void Biome::recalc() {
    for (a = 0..63) for (b = 0..63)
        map[a + b*64] = _getBiome(a / 63.0f, b / 63.0f);
    desert->topMaterial = desert->material = sand;
    iceDesert->topMaterial = iceDesert->material = sand;
}
```

### BiomeSource 构造（`BiomeSource.cpp:28-47`）

```cpp
rndTemperature(level->getSeed() * 9871),
rndDownfall(level->getSeed() * 39811),
rndNoise(level->getSeed() * 543321),
temperatureMap = new PerlinSimplexNoise(&rndTemperature, 4);
downfallMap    = new PerlinSimplexNoise(&rndDownfall, 4);
noiseMap       = new PerlinSimplexNoise(&rndNoise, 2);
```

**注意**：`PerlinSimplexNoise` 是 `typedef PerlinNoise PerlinSimplexNoise`（`BiomeSource.h:9`）——
就是同一个类，不是另一种噪声。

### 温湿度合成（`BiomeSource.cpp:84-125`）

```cpp
temperatures = temperatureMap->getRegion(temperatures, x, z, w, w, tempScale, tempScale, 0.25f);
downfalls    = downfallMap->getRegion(downfalls, x, z, w, w, downfallScale, downfallScale, 0.3333f);
noises       = noiseMap->getRegion(noises, x, z, w, w, noiseScale, noiseScale, 0.588f);

for (yy = 0..w) for (xx = 0..h) {   // 注意：外层用 w，内层用 h
    float noise = (noises[pp] * 1.1f + 0.5f);
    float split2 = 0.01f, split1 = 1 - split2;
    float temperature = (temperatures[pp] * 0.15f + 0.7f) * split1 + noise * split2;
    split2 = 0.002f; split1 = 1 - split2;
    float downfall = (downfalls[pp] * 0.15f + 0.5f) * split1 + noise * split2;
    temperature = 1 - ((1 - temperature) * (1 - temperature));
    if (temperature < 0) temperature = 0;
    if (downfall < 0) downfall = 0;
    if (temperature > 1) temperature = 1;
    if (downfall > 1) downfall = 1;
    temperatures[pp] = temperature;
    downfalls[pp] = downfall;
    biomes[pp++] = Biome::getBiome(temperature, downfall);
}
```

**三个易错点**：
1. `getRegion` 的 `xSize` 与 `zSize` 都传 `w`（源就是 `w, w`），而循环用 `yy<w, xx<h`
2. `temperature` 的 `split1` 在第一次用 `0.99`，随后 `split2` 被**重新赋值**为 `0.002` 供 downfall 用
3. `noise` 参与两者的合成，但自身**不钳制**

## 4. 映射设计

- `Biome` → `enum BiomeKind { RainForest, Swampland, ... }` + `struct Biome { kind, name, color, top_material, material, leaf_color }`
- 查找表 → `const BIOME_MAP: [BiomeKind; 64*64]`（编译期常量，`const fn` 生成）
- `BiomeSource` → `struct BiomeSource { temperature_map: PerlinNoise, downfall_map: PerlinNoise, noise_map: PerlinNoise }`
- 循环顺序严格照抄（外层 `yy < w`，内层 `xx < h`）
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 11 种 biome 的名称/颜色/材质与源一致
- [x] `_getBiome` 的每个分支都有用例覆盖
- [x] 查找表 4096 项与 C++ 逐项相等
- [x] `BiomeSource` 在多个区块坐标上的 `temperatures`/`downfalls`/`biomes` 与 C++ 逐位相等
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `Biome` 类层次 | 基类 + `RainforestBiome`/`SwampBiome`/`ForestBiome`/`TaigaBiome`/`FlatBiome` 子类 | 单一 `Biome` 结构 + `BiomeKind` 枚举 | 本卡只移植分类与材质；子类的 `getTreeFeature`/`adjustScale` 等虚方法待特征层另立卡 |
| 生物生成表 | `MobList _enemies/_friendlies` | 不移植 | 依赖 `MobTypes`，属实体层；本卡不影响地形 |
| `BiomeSource` 全局单例 | 通过 `Level*` 持有 | 显式传入 `seed` | 02 §6.4 |
| 裸指针数组 | `float* temperatures` | `Vec<f32>` | 03 §3 |

## 7. 证据

```bash
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden
cargo test -p mc-world
python tools/golden/verify.py
```

### 实测结果（2026-12-07）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test -p mc-world` | 31 单测 + 3 Biome 对拍 + 4 区块 + 7 Synth，全绿 |
| `python tools/golden/verify.py` | `OK（files=8, inputs=1, generator=golden@PORT-WORLD-003）` |

**对拍规模**：查找表 4096 项（64×64）逐项相等；决策树 15 个分支用例。

### 对拍方式的限制（必须诚实记录）

`Biome.cpp` **无法单独编译**：它 `#include` 了 `BiomeInclude.h`，进而牵出
`Tile`（静态数组）、`Level`、`Feature`（树/草生成）等整个世界层。实测链接时
报了 8+ 个未解析符号（`Tile::tiles`、`Level::setTileAndDataNoUpdate`、`RakNet::SystemAddress` …）。

因此 golden 生成器中的 `_getBiomeReplica` 是**逐行复刻** `Biome.cpp:161-193` 的决策树，
而非直接调用源函数。这不是理想的「参考实现」，但：

1. 决策树是**纯函数**，无副作用、无状态，逐行复刻的失真风险极低；
2. 复刻内容已在 `build/probe/biome_rep.cpp` 中单独验证过（与源码并排比对）；
3. Rust 侧是**独立实现**（用 `const fn` + 编译期查找表），两者不是同一份代码。

**这一限制应在后续任务卡中消除**：当 `Tile` 层移植完成后，应改为直接调用 `Biome::getBiome`。
已登记为 OPEN-Q-3。

### 变异测试（04 §9 反作弊）

| 注入的缺陷 | 是否被捕获 |
|---|---|
| 忘记 `downfall *= temperature` | ✅ |
| swampland 阈值 `temp < 0.7` → `< 0.8` | ✅ |
| shrubland 阈值 `downfall < 0.35` → `< 0.45` | ✅ |
| 查找表 `a`/`b` 互换 | ✅ |

### 过程中被测试抓到的自身错误

1. **测试输入选错**：我写 `classify(0.60, 0.30)` 期望 Shrubland，但 `downfall *= temperature` 后是
   `0.18 < 0.20`，实际走 Savanna 分支。用复刻探针确认真值后改用 `(0.80, 0.30)`。
2. **漏了 desert 的 sand 材质**：源 `recalc()` 把 `desert`/`iceDesert` 的 `topMaterial`/`material`
   改成 sand，我最初只在注释里写了没实现。

## 8. 风险与开放问题

- **RISK-1**：`BiomeSource` 依赖 `Level::getSeed()`，本卡改为显式 `seed` 参数。
  但 `RandomLevelSource` 里的 `BiomeSource` 是由 `Level` 创建的——移植时需保证种子一致。
- **OPEN-Q-1**：`Biome` 的子类（`RainforestBiome` 等）覆写了 `adjustScale`/`adjustDepth`/`getTreeFeature`，
  本卡未移植。这些只影响特征装饰阶段，不影响地形高度。需在特征层卡中补齐。
- **OPEN-Q-2**：`BiomeSource::getBiomeBlock` 的 `w`/`h` 参数顺序在源中是 `getRegion(..., w, w, ...)` + `yy<w, xx<h`，
  若 `w != h` 行为会很奇怪。实际调用点都是 `w == h == 16`，故无实际影响。已照抄。
- **OPEN-Q-3（技术债）**：`Biome.cpp` 无法单独链接，golden 用逐行复刻代替直接调用。
  `Tile` 层移植完成后应改为直接调用 `Biome::getBiome`，消除这一失真风险。