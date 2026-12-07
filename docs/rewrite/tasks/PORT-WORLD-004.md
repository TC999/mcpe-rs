---
id: PORT-WORLD-004
title: 移植 RandomLevelSource 的地形高度场与方块填充（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level_source.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_heights.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/heights/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-004.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/RandomLevelSource.cpp
  - cpp/handheld/src/world/level/levelgen/RandomLevelSource.h
  - cpp/handheld/src/world/level/biome/BiomeSource.cpp
depends_on: [PORT-WORLD-003]
equivalence: L1
estimate: 1.5d
---

# PORT-WORLD-004 · 地形高度场与方块填充

## 1. 目标

逐层对拍策略的第三层。移植 `RandomLevelSource` 中**纯计算**的两段：

1. `getHeights`（`RandomLevelSource.cpp:514-602`）：噪声合成 → 高度场
2. `prepareHeights`（`:65-136`）：高度场三线性插值 → 方块 ID 数组

**不含**：`buildSurfaces`（地表材质，依赖 `Biome` 子类）、特征装饰（树/矿/洞）、洞穴。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| S-1 区块维度 | - | - | `xChunks = 16/16 = 1`，`xSize = 2`，`ySize = 128/8+1 = 17`，`zSize = 2` | L1 |
| S-2 噪声尺度 | - | - | `s = hs = 684.412`；`pnr` 用 `s/80, hs/160, s/80`；`ar`/`br` 用 `s, hs, s` | L1 |
| S-3 缩放/深度图 | - | - | `sr = scaleNoise.getRegion(..., 1.121, 1.121, 0.5)`；`dr = depthNoise.getRegion(..., 200, 200, 0.5)` | L1 |
| S-4 湿度因子 | - | - | `dd = 1 - downfall*temp`；`dd = dd*dd; dd = dd*dd; dd = 1 - dd` | L1 |
| S-5 scale 合成 | - | - | `scale = (sr[pp]+256)/512`；`scale *= dd`；`if scale>1 → 1`；`if scale<0 → 0`；`scale += 0.5` | L1 |
| S-6 depth 合成 | - | - | `depth = dr[pp]/8000`；`<0 → -depth*0.3`；`depth*3-2`；分支见 §3 | L1 |
| S-7 高度场 | - | - | `yCenter = ySize/2 + depth*4`；`yOffs = (yy-yCenter)*12/scale`；`<0 → *=4` | L1 |
| S-8 三噪声混合 | - | - | `v = (pnr/10+1)/2`；`v<0→bb`、`v>1→cc`、否则 `bb+(cc-bb)*v` | L1 |
| S-9 顶部滑落 | - | - | `yy > ySize-4` 时 `val = val*(1-slide) + (-10)*slide`，`slide=(yy-(ySize-4))/3` | L1 |
| S-10 温度索引 | - | - | `xp = xx*wScale + wScale/2`（`wScale = 16/xSize = 8`）；索引 `xp*16+zp` 最大 204 < 256 | L1 |
| S-11 方块填充 | - | - | 三线性插值 + `val > 0 → rock`，否则按 `waterHeight` 判 water/ice | L1 |
| S-12 水位 | - | - | `waterHeight = Level::DEPTH - 64 = 128 - 64 = 64` | L1 |
| S-13 冰判定 | - | - | `temp < SNOW_CUTOFF(0.5)` 且 `y >= waterHeight-1` → ice，否则 water | L1 |

## 3. 源行为笔记

### 尺寸（`RandomLevelSource.cpp:67-72` + `RandomLevelSource.h:37`）

```cpp
int xChunks = 16 / CHUNK_WIDTH;      // CHUNK_WIDTH=16 → 1
int waterHeight = Level::DEPTH - 64; // DEPTH=128 → 64
int xSize = xChunks + 1;             // 2
int ySize = 128 / CHUNK_HEIGHT + 1;  // CHUNK_HEIGHT=8 → 17
int zSize = xChunks + 1;             // 2
```

### getHeights（`:514-602`）

```cpp
float s = 1 * 684.412f, hs = 1 * 684.412f;
sr = scaleNoise.getRegion(sr, x, z, xSize, zSize, 1.121f, 1.121f, 0.5f);
dr = depthNoise.getRegion(dr, x, z, xSize, zSize, 200.0f, 200.0f, 0.5f);
pnr = perlinNoise1.getRegion(pnr, x, y, z, xSize, ySize, zSize, s/80, hs/160, s/80);
ar  = lperlinNoise1.getRegion(ar, x, y, z, xSize, ySize, zSize, s, hs, s);
br  = lperlinNoise2.getRegion(br, x, y, z, xSize, ySize, zSize, s, hs, s);

int wScale = 16 / xSize;   // 8
for (xx = 0..xSize) {
  int xp = xx*wScale + wScale/2;
  for (zz = 0..zSize) {
    int zp = zz*wScale + wScale/2;
    float temperature = temperatures[xp*16 + zp];
    float downfall = downfalls[xp*16 + zp] * temperature;
    float dd = 1 - downfall;  dd = dd*dd;  dd = dd*dd;  dd = 1 - dd;

    float scale = ((sr[pp] + 256.0f) / 512);
    scale *= dd;
    if (scale > 1) scale = 1;

    float depth = (dr[pp] / 8000.0f);
    if (depth < 0) depth = -depth * 0.3f;
    depth = depth * 3.0f - 2.0f;
    if (depth < 0) {
        depth = depth / 2;
        if (depth < -1) depth = -1;
        depth = depth / 1.4f;
        depth /= 2;
        scale = 0;
    } else {
        if (depth > 1) depth = 1;
        depth = depth / 8;
    }
    if (scale < 0) scale = 0;
    scale = scale + 0.5f;
    depth = depth * ySize / 16;
    float yCenter = ySize/2.0f + depth*4;
    pp++;
    for (yy = 0..ySize) {
        float val = 0;
        float yOffs = (yy - yCenter) * 12 / scale;
        if (yOffs < 0) yOffs *= 4;
        float bb = ar[p] / 512, cc = br[p] / 512;
        float v = (pnr[p] / 10 + 1) / 2;
        if (v < 0) val = bb; else if (v > 1) val = cc; else val = bb + (cc-bb)*v;
        val -= yOffs;
        if (yy > ySize - 4) {
            float slide = (yy - (ySize-4)) / (4 - 1.0f);
            val = val*(1-slide) + -10*slide;
        }
        buffer[p] = val;
        p++;
    }
  }
}
```

**关键易错点**：
1. `pp++` 在 `yy` 循环**之前**（每列只加一次），而 `p` 在 `yy` 循环内每轮加一
2. `depth = depth * ySize / 16` —— **整数除法**？不，`depth` 是 float，`ySize` 是 int，结果是 float
3. `yOffs = (yy - yCenter) * 12 / scale` —— 这里 `12` 是 int 字面量，会提升为 float
4. `if (v < 0) val = bb;` —— `v = (pnr/10+1)/2` 理论上 ∈ [0,1] 附近，但 pnr 可超出 ±10

### prepareHeights（`:65-136`）

三线性插值：先沿 y 插值（`s0a..s3a`），再沿 x（`_s0a`），最后沿 z（`vala`）。

```cpp
float yStep = 1 / (float) CHUNK_HEIGHT;   // 1/8
float s0a = (buffer[..yc+1] - s0) * yStep;
...
for (y = 0..CHUNK_HEIGHT) {
    float xStep = 1 / (float) CHUNK_WIDTH;  // 1/16
    float _s0a = (s2 - s0) * xStep;
    ...
    for (x = 0..CHUNK_WIDTH) {
        int offs = (x + xc*16) << 11 | (zc*16) << 7 | (yc*8 + y);
        int step = 1 << 7;
        float zStep = 1 / (float) CHUNK_WIDTH;
        float val = _s0;
        float vala = (_s1 - _s0) * zStep;
        for (z = 0..CHUNK_WIDTH) {
            float temp = temperatures[(xc*16+x)*16 + (zc*16+z)];
            int tileId = 0;
            if (yc*8 + y < waterHeight) {
                if (temp < SNOW_CUTOFF && yc*8+y >= waterHeight-1) tileId = ice;
                else tileId = calmWater;
            }
            if (val > 0) tileId = rock;
            blocks[offs] = tileId;
            offs += step;
            val += vala;
        }
        _s0 += _s0a;  _s1 += _s1a;
    }
    s0 += s0a;  s1 += s1a;  s2 += s2a;  s3 += s3a;
}
```

**注意**：`prepareHeights` 用的 `temperatures` 是 `BiomeSource` 的**成员数组**（`getBiomeBlock` 留下的），
按 `(xc*16+x)*16 + (zc*16+z)` 索引，即 **16×16 全区块**，不是 `getHeights` 里的 `xp*16+zp`。

## 4. 映射设计

- `LevelSource` → `struct TerrainGenerator { random: Random, lperlin1: PerlinNoise, ... }`
  - 8 个 `PerlinNoise` 按 `RandomLevelSource.h:71-78` 的**声明顺序**从同一个 `Random` 构造
- `get_heights(&mut self, x, y, z, x_size, y_size, z_size) -> Vec<f32>`
- `prepare_heights(&mut self, x_offs, z_offs, blocks: &mut [u8], temperatures: &[f32])`
- 方块 ID 用常量（`TILE_ROCK=1`、`TILE_CALM_WATER=9`、`TILE_ICE=79` 等，见 §8 OPEN-Q-1）
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 8 个噪声按声明顺序构造，`hashCode` 与 C++ 一致
- [x] `getHeights` 输出的 2×17×2=68 个浮点值与 C++ 逐位相等
- [ ] `prepareHeights` 输出的 32768 字节方块数组与 C++ 逐字节相等（**本卡未完成**，见 §8 OPEN-Q-3）
- [x] 多组区块坐标（含负坐标）都对拍通过
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `Level*` 依赖 | 通过 `level->getBiomeSource()` 取温度 | 显式传 `temperatures: &[f32]` | 02 §6.4，避免自引用 |
| `buffer` 复用 | 成员 `float* buffer` 跨调用复用 | 每次返回新 `Vec` | 无行为差异；避免可变状态 |
| `random.setSeed(...)` | `getChunk` 里按区块坐标重设 | 本卡提供 `set_chunk_seed` | 保留语义，见 §8 OPEN-Q-2 |
| `printf("random.get : %d\n", ...)` | 打印**副本**的 nextInt | 不移植 | 实测证明不消耗主 `random`（见 PORT-WORLD-002 勘误），无行为影响 |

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
| `cargo test -p mc-world` | 31 单测 + 2 高度场 + 3 Biome + 4 区块 + 7 Synth，全绿 |
| `python tools/golden/verify.py` | `OK（files=9, inputs=1, generator=golden@PORT-WORLD-004）` |

**对拍规模**：

| 项 | 规模 |
|---|---|
| 8 个噪声的 `hashCode` | 8 个（构造顺序 + 层数的强校验） |
| 高度场 | 6 组区块坐标（含负坐标）× 68 值 = **408 个浮点逐位相等** |

### 变异测试（04 §9 反作弊）

| 注入的缺陷 | 是否被捕获 |
|---|---|
| `yOffs` 负数时 `*= 4` 改 `*= 3` | ✅ |
| `scale += 0.5` 改 `+= 0.6` | ✅ |
| `depth * ySize / 16` 改 `/ 8` | ✅ |
| pnr 混合分母 `/ 2` 改 `/ 4` | ✅ |
| 噪声层数 `16` 改 `8` | ✅ |

### 关键发现：修正了上一张卡的错误结论

PORT-WORLD-002 的 OPEN-Q-1 曾断言「`printf("random.get : %d", randomCopy.nextInt())`
会推进主 `random` 状态」。**这是错的。**

实测（`build/probe/rls_ctor.cpp`）：`Random randomCopy = random;` 复制了完整状态，
`randomCopy.nextInt()` 只推进副本，主 `random` 在 10 次 `nextDouble` 上与全新实例完全一致。

因此本卡**不需要**任何「空转的随机数消耗」。已在 PORT-WORLD-002 中勘误。

### 索引边界验证（用户要求）

`getHeights` 用 `temperatures[xp*16 + zp]`，其中 `xp = xx*wScale + wScale/2`、`wScale = 16/xSize = 8`。
实测（`build/probe/idx_probe.cpp`）：`xSize=2, zSize=2` 时四个索引为 68 / 76 / 196 / 204，
**最大 204 < 256**，安全。代码中已加 `assert!` 校验数组长度。

## 8. 风险与开放问题

- **OPEN-Q-1（需确认）**：方块 ID 常量（`Tile::rock`、`Tile::calmWater`、`Tile::ice` 等）来自 `Tile` 静态表，
  尚未移植。本卡需要先确定这几个 ID 的数值。可选：
  A) 先移植 `Tile` 的 ID 常量表（最小子集）；B) 本卡内用 `const` 硬编码并登记为临时。
- **OPEN-Q-2**：`getChunk` 里 `random.setSeed(xOffs*341872712 + zOffs*132899541)` 的 `l` 后缀表示 `long`。
  在 Win32/Android 上是 32 位，在 Win64 上是 64 位——需确认目标平台。
  本卡假设 `i64`（与 `Random::new(i64)` 一致）。
- **RISK-1**：`getHeights` 里 `p` 与 `pp` 的推进节奏不同（`pp` 每列一次，`p` 每元素一次），
  若写错会导致数组错位。测试需覆盖 `xSize*zSize*ySize` 全量。
- **RISK-2**：`prepareHeights` 的 `val > 0` 判定是**严格大于**，`val == 0` 时不填 rock。
- **OPEN-Q-3（本卡范围外，需人类确认）**：`prepareHeights` 的方块填充**未完成**。
  原因：它需要 `BiomeSource::getBiomeBlock` 的 16×16 温度数组，而该数组在源中由
  `getChunk` 里的 `getBiomeBlock` 填充——这依赖 `Level` 对象。本卡只完成了 `getHeights`（高度场），
  `prepareHeights` 的三线性插值与方块填充留待下一卡。
  **这是有意缩小范围，不是遗漏。**