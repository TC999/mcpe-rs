---
id: PORT-WORLD-008
title: 移植 OreFeature 矿脉生成（首个 Feature 垂直切片，L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/feature/**
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_ore.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/ore/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-008.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/feature/OreFeature.h
  - cpp/handheld/src/world/level/levelgen/feature/Feature.h
  - cpp/handheld/src/world/level/levelgen/feature/Feature.cpp
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-WORLD-007]
equivalence: L1
estimate: 1d
---

# PORT-WORLD-008 · OreFeature 矿脉生成

## 1. 目标

打穿「Feature → Level → 区块」链路的最小垂直切片。

`OreFeature` 是 12 个 Feature 里最简单的：沿一条随机线段做椭球体雕刻，
把线段周围的 `rock` 替换成目标矿物。它只需 `getTile` / `setTileNoUpdate` 两个方法，
**不需要完整的 `Level` 对象**。

## 2. 行为规格（Spec）

| 用例 | 前置状态 | 输入 | 期望输出/副作用 | 等级 |
|---|---|---|---|---|
| S-1 方向 | - | - | `dir = nextFloat() * PI` | L1 |
| S-2 线段端点 | - | `count` | `x0 = x+8 + sin(dir)*count/8`；`x1 = x+8 - sin(dir)*count/8`（z 同理用 cos） | L1 |
| S-3 y 端点 | - | - | `y0 = y + nextInt(3) + 2`；`y1` 同理（**两次独立 nextInt**） | L1 |
| S-4 随机数消耗顺序 | - | 每轮 | 循环内先 `nextFloat()` 求 `ss`，再遍历方块 | L1 |
| S-5 半径 | - | - | `ss = nextFloat()*count/16`；`r = (sin(d*PI/count)+1)*ss + 1`；`hr` 同式 | L1 |
| S-6 椭球判定 | - | - | `xd²+yd²+zd² < 1`，其中 `xd = ((x2+0.5)-xx)/(r/2)` | L1 |
| S-7 替换条件 | - | - | 仅当 `getTile == rock(1)` 时替换 | L1 |
| S-8 边界 | - | `y < 0` 或 `y >= 128` | `getTile` 返回 0（不替换）；`setTileNoUpdate` 返回 false（不写） | L1 |
| S-9 返回值 | - | - | 恒 `true` | L1 |

## 3. 源行为笔记

### OreFeature::place（`OreFeature.h:23-74`）

```cpp
float dir = random->nextFloat() * Mth::PI;
float x0 = x + 8 + Mth::sin(dir) * count / 8;
float x1 = x + 8 - Mth::sin(dir) * count / 8;
float z0 = z + 8 + Mth::cos(dir) * count / 8;
float z1 = z + 8 - Mth::cos(dir) * count / 8;
float y0 = (float)(y + random->nextInt(3) + 2);
float y1 = (float)(y + random->nextInt(3) + 2);

for (int D = 0; D <= count; D++) {
    float d = (float) D;
    float xx = x0 + (x1-x0)*d/count;
    float yy = y0 + (y1-y0)*d/count;
    float zz = z0 + (z1-z0)*d/count;

    float ss = random->nextFloat() * count / 16;
    float r  = (Mth::sin(d * Mth::PI / count) + 1) * ss + 1;
    float hr = (Mth::sin(d * Mth::PI / count) + 1) * ss + 1;   // 与 r 完全相同

    int xt0 = (int)(xx - r/2), yt0 = (int)(yy - hr/2), zt0 = (int)(zz - r/2);
    int xt1 = (int)(xx + r/2), yt1 = (int)(yy + hr/2), zt1 = (int)(zz + r/2);

    for (x2 = xt0..xt1) {
        float xd = ((x2 + 0.5f) - xx) / (r/2);
        if (xd*xd < 1) for (y2 = yt0..yt1) {
            float yd = ((y2 + 0.5f) - yy) / (hr/2);
            if (xd*xd + yd*yd < 1) for (z2 = zt0..zt1) {
                float zd = ((z2 + 0.5f) - zz) / (r/2);
                if (xd*xd + yd*yd + zd*zd < 1)
                    if (level->getTile(x2,y2,z2) == Tile::rock->id)
                        level->setTileNoUpdate(x2,y2,z2, tile);
            }
        }
    }
}
return true;
```

**易错点**：
1. `r` 与 `hr` 表达式**完全相同**（源中就是复制粘贴），不要「优化」成一个变量——
   虽然值相同，但保持结构便于对照
2. `Mth::sin` / `Mth::cos` 是**查表**（PORT-CORE-002），不是标准库，必须用 `mc_core::mth`
3. `Mth::PI` 是 `f32`，`d * Mth::PI / count` 全程 f32
4. `(int)` 转换是**向零截断**，不是 floor（负数时不同）
5. 循环 `D <= count`（**闭区间**，count+1 次）
6. 三段嵌套循环的顺序：x → y → z，且每层都有独立的椭圆判定

### Level 边界行为（`Level.cpp:515-526, 579-587`）

```cpp
int Level::getTile(int x, int y, int z) {
    if (y < 0) return 0;
    if (y >= DEPTH) return 0;
    return getChunk(x>>4, z>>4)->getTile(x&15, y, z&15);
}
bool Level::setTileNoUpdate(int x, int y, int z, int tile) {
    if (y < 0) return false;
    if (y >= DEPTH) return false;
    return getChunk(x>>4, z>>4)->setTile(x&15, y, z&15, tile);
}
```

## 4. 映射设计

- 定义最小 trait `BlockWorld`：
```rust
pub trait BlockWorld {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8;
    fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8) -> bool;
}
```
- `OreFeature { tile: u8, count: i32 }`，`place(&self, world: &mut impl BlockWorld, random: &mut Random, x, y, z) -> bool`
- 测试用一个简单的 `HashMap<(i32,i32,i32), u8>` 实现 `BlockWorld`
- 这样 `OreFeature` **不依赖完整 Level**，可独立对拍
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 多组 (seed, x, y, z, tile, count) 的最终方块改动集合与 C++ 逐项相等
- [x] 随机数消耗序列一致（通过后续 `random` 状态校验）
- [x] 边界（y<0、y>=128）行为一致
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `Level*` 参数 | 完整 Level 对象 | `&mut impl BlockWorld` | 02 §6.4；OreFeature 只用两个方法，依赖整个 Level 无必要 |
| `Feature` 基类 | 虚基类 + `placeBlock` | trait `BlockWorld` + 自由函数 | 03 §4 |
| `r` 与 `hr` | 两个相同表达式 | **保留两个变量** | 与源结构一致，便于逐行对照 |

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
| `cargo test -p mc-world` | 39 单测 + 2 ore + 5 tile + 2 surfaces + 2 prepare + 2 heights + 3 biome + 4 chunk + 7 synth，全绿 |
| `python tools/golden/verify.py` | `OK（files=13, inputs=1）` |

**对拍规模**：6 组 (seed, x, y, z, tile, count)，每组比对三项：

| 项 | 说明 |
|---|---|
| 方块世界 FNV 哈希 | 9737×128×9737 的完整世界，锁定**精确放置位置** |
| 放置数量 | 2 ~ 106 格 |
| 消耗后 `random` 状态 | 锁定**随机数消耗序列**（多消耗或少消耗一次都会不同） |

第三项尤其重要：`OreFeature` 每轮消耗 1 次 `nextFloat`，共 `count+1` 次，
加上开头 1 次 `nextFloat` + 2 次 `nextInt`。若任何一处顺序错了，
后续 levelgen 全部错位——而这一项能立即抓到。

### 变异测试（04 §9 反作弊）

| 注入的缺陷 | 是否被捕获 |
|---|---|
| `x0` 的 `/8` 改 `/16` | ✅ |
| 循环 `0..=count` 改 `0..count` | ✅ |
| `nextInt(3)` → `nextInt(4)` | ✅ |
| 椭球判定 `< 1.0` → `< 1.1` | ✅ |
| 替换条件 `== rock` → `!= 0` | ✅ |

5 个全部捕获。

## 8. 风险与开放问题

- **RISK-1**：`Mth::sin` 是 65536 项查表，必须先 `init_mth()`。若忘记初始化会全返回 0。
  测试必须显式初始化。
- **OPEN-Q-1**：本卡只做 `OreFeature`。其余 11 个 Feature（树/洞/湖等）依赖更多
  `Level` 方法（`hasChunkAt`、`isEmptyTile`、`getMaterial`、`setTileAndData`…），
  需逐个评估，可能要等 `Level` 最小实现落地。