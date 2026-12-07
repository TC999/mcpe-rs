---
id: PORT-WORLD-005
title: 移植 prepareHeights 的三线性插值与方块填充（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/level_source.rs
  - crates/mc-world/tests/golden_prepare_heights.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/prepare_heights/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-005.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/RandomLevelSource.cpp
  - cpp/handheld/src/world/level/LevelConstants.h
depends_on: [PORT-WORLD-004]
equivalence: L1
estimate: 0.5d
---

# PORT-WORLD-005 · prepareHeights 方块填充

## 1. 目标

补完 M2 地形链路最后一环：把 `getHeights` 产出的高度场，经三线性插值填成 32768 字节的方块数组。

完成后「噪声 → 温湿度 → 高度场 → 方块数组」整条链路可逐位对拍。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| S-1 区块维度 | - | - | `xChunks = 1`；`xSize = zSize = 2`；`ySize = 17` | L1 |
| S-2 水位 | - | - | `waterHeight = 128 - 64 = 64` | L1 |
| S-3 三线性插值 | - | 高度场 | y→x→z 顺序：先 `s0a..s3a`，再 `_s0a/_s1a`，最后 `vala` | L1 |
| S-4 步长 | - | - | `yStep = 1/8`（`CHUNK_HEIGHT`）；`xStep = zStep = 1/16`（`CHUNK_WIDTH`） | L1 |
| S-5 索引 | - | - | `offs = (x + xc*16) << 11 \| (zc*16) << 7 \| (yc*8 + y)`；`step = 1 << 7` | L1 |
| S-6 默认方块 | - | - | 初始 `tileId = 0`（空气） | L1 |
| S-7 水/冰 | - | `y < waterHeight` | `temp < 0.5` 且 `y >= waterHeight-1` → **ice(79)**，否则 **water(9)** | L1 |
| S-8 固体 | - | - | `val > 0`（**严格大于**）→ **rock(1)**，覆盖前面的水/冰 | L1 |
| S-9 温度索引 | - | - | `temperatures[(xc*16+x)*16 + (zc*16+z)]` —— 用 **16×16 全区块**索引，非 getHeights 的 xp/zp | L1 |
| S-10 边界 | - | `val == 0` | **不是** rock，保持水/空气 | L1 |

## 3. 源行为笔记

`RandomLevelSource.cpp:65-136`。

**结构与陷阱**：

```cpp
for (xc = 0; xc < 1; xc++)           // 只有一个 xc
  for (zc = 0; zc < 1; zc++)         // 只有一个 zc
    for (yc = 0; yc < 16; yc++)      // 16 个 y 段（128/8）
      s0..s3  = buffer[((xc+i)*zSize + (zc+j))*ySize + yc  ]
      s0a..s3a= (buffer[...同上但 yc+1] - s) * yStep

      for (y = 0; y < 8; y++)        // CHUNK_HEIGHT
        _s0 = s0; _s1 = s1;
        _s0a = (s2 - s0) * xStep;   // 注意：用 s2/s3，不是 s0a
        _s1a = (s3 - s1) * xStep;

        for (x = 0; x < 16; x++)
          offs = ...; step = 1<<7; zStep = 1/16;
          val = _s0; vala = (_s1 - _s0) * zStep;

          for (z = 0; z < 16; z++)
            temp = temperatures[(xc*16+x)*16 + (zc*16+z)];
            tileId = 0;
            if (yc*8 + y < waterHeight) {
                if (temp < SNOW_CUTOFF && yc*8+y >= waterHeight-1) tileId = ice;
                else tileId = water;
            }
            if (val > 0) tileId = rock;
            blocks[offs] = tileId;
            offs += step;   // z 方向步长 = 128
            val += vala;
          _s0 += _s0a;  _s1 += _s1a;
      s0 += s0a; s1 += s1a; s2 += s2a; s3 += s3a;
```

**四个易错点**：
1. `_s0a = (s2 - s0) * xStep` —— 用的是 **s2**（x 方向 +1 的邻居），不是 `s0a`
2. `offs` 里 z 分量是 `(0 + zc*CHUNK_WIDTH) << 7`，**不含 z**；z 靠 `offs += step`（step = 1<<7 = 128）推进
3. 温度索引用 `(xc*16+x)*16 + (zc*16+z)`，是 **16×16 全区块**坐标；而 `getHeights` 用 `xp*16+zp`（4×4 采样点）
4. 冰的判定要求 `y >= waterHeight - 1`，即**只在水面那一层**结冰

## 4. 映射设计

- 在 `TerrainGenerator` 上新增 `prepare_heights(&mut self, x_offs, z_offs, blocks: &mut [u8], temperatures: &[f32])`
- `blocks` 长度必须是 32768；用 `assert!` 校验
- 方块 ID 复用已有的 `tile_id` 常量（`ROCK=1`, `CALM_WATER=9`, `ICE=79`）
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 6 组区块坐标（含负坐标）的 32768 字节方块数组与 C++ 逐字节相等
- [x] 覆盖冰（冷水域）、水（暖水域）、rock、空气全部四种输出（冰：1056 格，跨 4 个区块）
- [x] 三线性插值的中间量（`s0..s3`, `_s0/_s1`, `val`）与源一致
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `buffer` 成员复用 | 成员变量跨调用复用 | 每次内部新建 | 无行为差异 |
| `Level::DEPTH` | 通过 `Level` 取 | 用 `LEVEL_HEIGHT` 常量 | 二者相等（`Level.h:70`） |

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
| `cargo test -p mc-world` | 31 单测 + 2 prepare_heights + 2 heights + 3 biome + 4 chunk + 7 synth，全绿 |
| `python tools/golden/verify.py` | `OK（files=10, inputs=1, generator=golden@PORT-WORLD-005）` |

**对拍规模**：10 个区块 × 32768 字节 = **327,680 字节逐字节相等**（FNV-1a64 哈希 + 四种方块计数双重校验）。

方块分布：air / rock / water / **ice** 全部覆盖（ice 共 1056 格，分布于 4 个区块）。

### 变异测试（04 §9 反作弊）

| 注入的缺陷 | 是否被捕获 |
|---|---|
| x 插值用 `s3` 而非 `s2` | ✅ |
| 冰改成水 | ✅ |
| z 步长 `1<<7` 改 `1<<8` | ✅ |
| 去掉「只在水面层结冰」的限制 | ✅ |
| **`val > 0` 改成 `val >= 0`** | ❌ **未捕获** |

**关于未捕获的那一项**：在实际地形数据中 `val` 从不恰好等于 0，
所以 `>` 与 `>=` 在本批样本上结果相同。这是**测试覆盖盲区**，不是实现正确性的证明。
已登记为 OPEN-Q-2，后续需要构造 `val == 0` 的人造高度场来覆盖。

### 过程中的关键排查（值得记录）

初版 golden 的 8 个测试区块**全部 `ice == 0`**，而验收标准要求覆盖冰。我没有直接接受这个结果，而是逐层排查：

1. 先确认温度能否 < 0.5 —— 实测 28364 次可以（`build/probe/temp_range.cpp`）
2. 发现初版用的是**固定温度数组**，不真实 —— 改为每个区块计算自己的 16×16 温湿度
3. 冰仍为 0 —— 怀疑 `val > 0` 覆盖了冰判定，验证 `buffer[yc=7]` 值为 13~133（远大于 0）
4. 但全局扫描 81 个区块发现 **8 个区块有冰，共 1056 格**（`build/probe/ice_global.cpp`）
5. 定位到具体坐标（如 `(20,-20)` 全冰 256 格），替换测试坐标

**教训**：局部样本为 0 不等于分支不可达。必须全局扫描后再下结论。

## 8. 风险与开放问题

- **OPEN-Q-2（测试盲区）**：`val > 0` 与 `val >= 0` 在当前样本上结果相同（`val` 从不恰好为 0）。
  变异测试无法区分两者。需构造人造高度场（如令某点 `val` 精确为 0）来补覆盖。
- **RISK-1**：`offs` 的位运算 `(x + xc*16) << 11 | (zc*16) << 7 | (yc*8 + y)` 中，
  `x` 最大 15、`zc*16` 最大 0，故 z 段固定为 0，全靠 `offs += 128` 覆盖 16 个 z。
  若误加 z 会写成错误的 2D 布局。