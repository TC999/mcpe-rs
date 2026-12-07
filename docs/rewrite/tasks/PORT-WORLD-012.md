---
id: PORT-WORLD-012
title: 移植 SpringFeature 涌泉（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/feature/spring.rs
  - crates/mc-world/src/feature/mod.rs
  - crates/mc-world/tests/golden_spring.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/spring/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-012.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/feature/SpringFeature.h
  - cpp/handheld/src/world/level/tile/LiquidTile.h
  - cpp/handheld/src/world/level/tile/Tile.h
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-WORLD-011]
equivalence: L1
estimate: 0.5d
---

# PORT-WORLD-012 · SpringFeature 涌泉

## 1. 目标

在岩石包围的洞穴中生成涌泉（水或岩浆源）。判定条件是**纯几何**的：

- 上下必须是 rock
- 自身必须是空或 rock
- 四邻中 **恰好 3 个 rock** 且 **恰好 1 个空**

## 2. 行为规格（Spec）

| 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|
| S-1 上下检查 | - | `getTile(x,y+1,z) != rock` 或 `getTile(x,y-1,z) != rock` → 返回 false | L1 |
| S-2 自身检查 | - | `getTile(x,y,z)` 既非 0 也非 rock → 返回 false | L1 |
| S-3 四邻计数 | - | `rockCount` = 四邻中 rock 的数量；`holeCount` = 四邻中空的数量 | L1 |
| S-4 生成条件 | - | `rockCount == 3 && holeCount == 1` 才放置 | L1 |
| S-5 返回值 | - | **恒返回 true**（即使不生成） | L1 |
| S-6 tick 调用 | - | 放置后调 `Tile::tiles[tile]->tick(...)` | L1 |
| S-7 不消耗随机数 | - | 整个 `place` 不调用 `random`（tick 也是空实现） | L1 |

## 3. 源行为笔记

### SpringFeature::place（`SpringFeature.h:21-47`）

```cpp
bool place(Level* level, Random* random, int x, int y, int z) {
    if (level->getTile(x, y + 1, z) != Tile::rock->id) return false;
    if (level->getTile(x, y - 1, z) != Tile::rock->id) return false;

    if (level->getTile(x, y, z) != 0 && level->getTile(x, y, z) != Tile::rock->id) return false;

    int rockCount = 0;
    if (getTile(x-1,y,z) == rock) rockCount++;
    if (getTile(x+1,y,z) == rock) rockCount++;
    if (getTile(x,y,z-1) == rock) rockCount++;
    if (getTile(x,y,z+1) == rock) rockCount++;

    int holeCount = 0;
    if (isEmptyTile(x-1,y,z)) holeCount++;
    if (isEmptyTile(x+1,y,z)) holeCount++;
    if (isEmptyTile(x,y,z-1)) holeCount++;
    if (isEmptyTile(x,y,z+1)) holeCount++;

    if (rockCount == 3 && holeCount == 1) {
        level->setTile(x, y, z, tile);
        level->instaTick = true;
        Tile::tiles[tile]->tick(level, x, y, z, random);
        level->instaTick = false;
    }

    return true;
}
```

**关键点**：
1. **`place` 恒返回 true**，即使没有生成涌泉
2. **不消耗任何随机数**（`random` 参数只传给 `tick`，而 `LiquidTile::tick` 转调 `Tile::tick` 空实现）
3. `setTile` 与 `setTileNoUpdate` 的差别只在通知监听器（`Level.cpp:643-650`），
   对地形数据无影响
4. `instaTick` 标志位在测试世界中无意义（源中控制 tick 是否立即执行）

### LiquidTile::tick（`LiquidTile.h:90-92`）

```cpp
virtual void tick(Level* level, int x, int y, int z, Random* random) {
    Tile::tick(level, x, y, z, random);   // 基类空实现（Tile.h:279）
}
```

因此 **tick 无任何副作用**，本卡不需要移植流体流动逻辑。

## 4. 映射设计

- `SpringFeature { tile: u8 }` + `place` 方法
- 复用 `BlockWorld`（`is_empty_tile` 已有）
- 不需要 `set_tile`（用 `set_tile_no_update` 等价，因为无监听器）
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 多组场景（岩石包裹、部分岩石、无空位）的最终世界哈希与 C++ 一致
- [x] 返回值恒 true
- [x] 随机数消耗为 0（通过消耗后 random 状态校验）
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `setTile` | 通知监听器 | `set_tile_no_update` | 无监听器的世界中二者等价 |
| `instaTick` | 全局标志 | 不移植 | 仅影响 tick 调度，不影响方块数据 |
| `Tile::tiles[tile]->tick(...)` | 调用虚函数 | 不移植 | `LiquidTile::tick` 转调空基类，无副作用 |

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
| `cargo test -p mc-world` | 57 单测 + 2 spring + … 全绿 |
| `python tools/golden/verify.py` | `OK（files=18, inputs=1）` |

**对拍规模**：10 个场景 × 4 项校验（返回值 / 放置数 / 世界哈希 / 随机消耗）。

覆盖的场景：`place`、`two_holes`、`no_top`、`no_bottom`、`self_grass`、
`self_rock`、`all_rock`、`grass_neighbor`、`asym_hole`。

### 变异测试（04 §9 反作弊）

| 注入的缺陷 | 是否被捕获 |
|---|---|
| 自身 rock 不再允许 | ✅ |
| 上方非 rock 返回 true | ✅ |
| 删除下方 rock 检查 | ✅ |
| 返回值改为生成条件（源恒 true） | ✅ |
| `rockCount` 条件放宽（`== ROCK` → `!= 0`） | ✅ |
| `holeCount` 方向错（`x-1` → `x+1`） | ✅ |
| 漏掉 `x+1` / `z-1` 方向 | ✅ |
| 生成条件放宽 | ✅ |

**初版报的「未捕获」是变异脚本的多行字符串匹配失败**（替换未生效），
不是测试缺陷。改用单行精确替换并验证替换生效后，全部捕获。

**教训**：变异测试脚本本身需要校验「替换是否真的发生了」，
否则会把「变异未生效」误报为「测试覆盖不足」。

### 两个数学上不可区分的变异

`holeCount == 1` → `>= 1` 与 `rockCount == 3` → `>= 3` 这两项**无法被任何测试区分**：
四邻只有 4 个位置，`rockCount + holeCount <= 4`，
故 `rockCount == 3` 时 `holeCount` 最多为 1；`holeCount == 1` 时 `rockCount` 最多为 3。
这是**等价变异**，不影响实现正确性。

## 8. 风险与开放问题

- **RISK-1**：`place` 恒返回 true 容易误写成「生成才返回 true」。测试必须覆盖「不生成」场景。
- **OPEN-Q-1**：`Tile::tiles[tile]->tick` 的省略是否安全？
  已确认 `LiquidTile::tick` 只转调 `Tile::tick`（空实现），故安全。
  但若将来液体逻辑移植后 `tick` 有副作用，本卡需重新评估。