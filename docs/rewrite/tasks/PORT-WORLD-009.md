---
id: PORT-WORLD-009
title: 移植 Clay / Cactus / Flower 三个简单 Feature（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/feature/**
  - crates/mc-world/tests/golden_simple_features.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/simple_features/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-009.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/feature/ClayFeature.h
  - cpp/handheld/src/world/level/levelgen/feature/CactusFeature.h
  - cpp/handheld/src/world/level/levelgen/feature/FlowerFeature.h
  - cpp/handheld/src/world/level/tile/Bush.h
  - cpp/handheld/src/world/level/tile/CactusTile.h
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-WORLD-008]
equivalence: L1
estimate: 1d
---

# PORT-WORLD-009 · Clay / Cactus / Flower

## 1. 目标

三个结构相似、依赖较少的 Feature，同时把 `BlockWorld` trait 扩展到
`get_material` / `is_empty_tile` / `get_raw_brightness` / `can_see_sky`。

## 2. 行为规格（Spec）

### ClayFeature（`ClayFeature.h:24-60`）

| 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|
| C-1 前置 | `getMaterial(x,y,z) != water` | 返回 **false**，不消耗任何随机数 | L1 |
| C-2 方向 | - | `dir = nextFloat() * PI` | L1 |
| C-3 半径 | - | `ss = nextFloat() * (count >> 4)`（**整数右移后再转 float**） | L1 |
| C-4 三角函数 | - | 源写 `sin(dir)` **无 `Mth::` 前缀** → 解析为 **`::sin(double)`** | L1 |
| C-5 循环边界 | - | `(int)(xx - r/2)` 到 `(int)(xx + r*0.5f)`，**两个不同的表达式** | L1 |
| C-6 替换条件 | - | 仅当 `getTile == sand(12)` 时换成 clay(82) | L1 |

### CactusFeature（`CactusFeature.h:15-32`）

| 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|
| K-1 循环 | - | 固定 10 次 | L1 |
| K-2 坐标 | - | `x + nextInt(8) - nextInt(8)`（**两次独立调用**，可能抵消） | L1 |
| K-3 高度 | - | `h = 1 + nextInt(nextInt(3) + 1)`（**嵌套**，内层先算） | L1 |
| K-4 放置条件 | - | `isEmptyTile` 且每格 `canSurvive` | L1 |
| K-5 canSurvive | - | 四邻不得为 solid 材质；下方须是 cactus 或 sand | L1 |

### FlowerFeature（`FlowerFeature.h:20-32`）

| 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|
| F-1 循环 | - | 固定 **64** 次 | L1 |
| F-2 坐标 | - | 同 Cactus | L1 |
| F-3 放置条件 | - | `isEmptyTile` 且 `Bush::canSurvive` | L1 |
| F-4 Bush::canSurvive | - | `(getRawBrightness >= 8 \|\| canSeeSky) && mayPlaceOn(getTile(x,y-1,z))` | L1 |

## 3. 源行为笔记

### ⚠️ 关键发现：ClayFeature 用的是 `::sin` 而非 `Mth::sin`

`ClayFeature.h:29-30, 43-44` 写的是 `sin(dir)` / `cos(dir)`，**没有 `Mth::` 前缀**，
且文件内无 `using namespace Mth`。C++ 名称查找解析到 `<cmath>` 的 **`::sin(double)`**。

而 `OreFeature` 用的是 `Mth::sin`（65536 项查表）。

**实测差异**（`build/probe/sin_path.cpp`）：

```
1000 个采样点中 998 个不同
dir=0.003140  ::sin=3b4dc85f  Mth::sin=3b490fc6  DIFF
```

若 ClayFeature 误用查表，生成的地形会完全不同。**必须用 `f64::sin` 后截断。**

### ClayFeature 的其他陷阱

1. `ss = nextFloat() * (float)(count >> 4)` —— 先整数右移，再转 float。`count=32` 时是 2.0
2. 循环上界两处表达式不同：`(int)(xx - r/2)` vs `(int)(xx + r*0.5f)`（数学等价但写法不同）
3. 前置检查失败时**立即返回 false**，不消耗随机数

### CactusFeature 的嵌套 nextInt

```cpp
int h = 1 + random->nextInt(random->nextInt(3) + 1);
```

C++ 实参求值顺序未定义，但**这里内层必须先算**（作为外层的参数）。
Rust 必须显式写：`let inner = next_int_bounded(3) + 1; let h = 1 + next_int_bounded(inner);`

### canSurvive 依赖

- `CactusTile::canSurvive`（`CactusTile.h:97-104`）：四邻 `getMaterial(...)->isSolid()` 均须 false；
  下方方块须为 `cactus` 或 `sand`
- `Bush::canSurvive`（`Bush.h:41-43`）：`(getRawBrightness >= 8 || canSeeSky) && mayPlaceOn(below)`
  - `mayPlaceOn` 需查 `Bush` 的实现（本卡必须确认，不能猜）

## 4. 映射设计

扩展 `BlockWorld`：
```rust
pub trait BlockWorld {
    fn get_tile(&self, x: i32, y: i32, z: i32) -> u8;
    fn set_tile_no_update(&mut self, x: i32, y: i32, z: i32, tile: u8) -> bool;
    fn is_empty_tile(&self, x: i32, y: i32, z: i32) -> bool;
    fn get_material(&self, x: i32, y: i32, z: i32) -> Material;
    fn get_raw_brightness(&self, x: i32, y: i32, z: i32) -> i32;
    fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool;
}
```

- `ClayFeature::place` 用 `(f64).sin() as f32`（对应源 `::sin`）
- `CactusFeature` / `FlowerFeature` 的嵌套 `nextInt` 显式拆成两步
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 三个 Feature 各自的方块世界哈希、放置数、随机消耗序列与 C++ 一致
- [x] ClayFeature 用 `::sin` 路径（与 OreFeature 的 `Mth::sin` 不同）
- [x] CactusFeature 的嵌套 nextInt 顺序正确
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `Level*` | 完整 Level | `&mut impl BlockWorld` | 02 §6.4 |
| `ClayFeature` 构造 | 内部取 `Tile::clay->id` | 显式传 tile | 避免依赖全局静态表；调用方传 82 |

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
| `cargo test -p mc-world` | 52 单测 + 2 simple + 2 ore + 5 tile + … 全绿 |
| `python tools/golden/verify.py` | `OK（files=14, inputs=1）` |

**对拍规模**：7 个用例（3 clay / 2 cactus / 2 flower）× 3 项校验。

### 关键发现：ClayFeature 用的是 `::sin` 而非 `Mth::sin`

`ClayFeature.h:29-30, 43-44` 写的是 `sin(dir)` / `cos(dir)`，**无 `Mth::` 前缀**，
文件内也无 `using namespace Mth`。C++ 解析到 `<cmath>` 的 `::sin(double)`。

实测（`build/probe/sin_path.cpp`）：**1000 个采样点中 998 个不同**。
若误用查表，黏土矿脉的形状会完全走样。

这与 `OreFeature` 形成鲜明对比——后者明确写 `Mth::sin`。同一代码库内两种写法并存。

### 过程中被测试抓到的问题

1. **Clay 的 `placed` 全为 0**：初版测试世界 y≤30 填沙、y≥31 填水，
   椭球中心在 y≈32（水），范围内没有沙子可替换。这是**正确行为**，
   是测试世界构造不当。改为 y≤33 沙、y≥34 水，并在前置检查点单独设水。
2. **`placed` 统计口径错误**：初版统计「非初始材质」，把整个初始填充也算进去
   （818583 格）。改为只统计 clay(82)/cactus(81)/flower(37,38)。

## 8. 风险与开放问题

- **RISK-1**：`ClayFeature` 的 `::sin` vs `Mth::sin` 差异已实测（998/1000）。
  若实现误用查表，地形完全不同。测试必须能区分——需构造对三角函数敏感的参数。
- **OPEN-Q-1**：`Bush::mayPlaceOn` 已查清（`Bush.h:69-71`）：`grass(2) || dirt(3) || farmland(60)`。
- **OPEN-Q-2**：`getRawBrightness` / `canSeeSky` 依赖光照系统，尚未移植。
  本卡测试世界需给出确定值，实际光照留待光照卡。