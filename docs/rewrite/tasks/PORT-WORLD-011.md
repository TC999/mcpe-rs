---
id: PORT-WORLD-011
title: 移植 PineFeature 与 SpruceFeature（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/feature/conifer.rs
  - crates/mc-world/src/feature/mod.rs
  - crates/mc-world/tests/golden_conifer.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/conifer/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-011.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/feature/PineFeature.h
  - cpp/handheld/src/world/level/levelgen/feature/SpruceFeature.h
  - cpp/handheld/src/world/level/tile/TreeTile.h
  - cpp/handheld/src/world/level/tile/LeafTile.h
depends_on: [PORT-WORLD-010]
equivalence: L1
estimate: 1d
---

# PORT-WORLD-011 · PineFeature 与 SpruceFeature

## 1. 目标

两种针叶树。与 Tree/Birch 的**关键区别**：树叶是**分层锥形**，不是单层椭球。

## 2. 行为规格（Spec）

### PineFeature（`PineFeature.h:22-89`）

| 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|
| P-1 高度 | - | `treeHeight = nextInt(5)+7`；`trunkHeight = treeHeight - nextInt(2) - 3`；`topHeight = treeHeight - trunkHeight`；`topRadius = 1 + nextInt(topHeight+1)` | L1 |
| P-2 空间检查 | - | 逐层 `r`：`(yy-y) < trunkHeight` 时 `r=0`，否则 `r=topRadius` | L1 |
| P-3 树叶循环 | - | `yy` 从 `y+treeHeight` **递减**到 `y+trunkHeight` | L1 |
| P-4 半径状态机 | - | 每轮后：`if (cur>=1 && yy==y+trunkHeight+1) cur-=1; else if (cur<topRadius) cur+=1` | L1 |
| P-5 角落剔除 | - | `abs(xo)==cur && abs(zo)==cur && cur > 0` → 跳过（**注意 `cur > 0` 条件**） | L1 |
| P-6 树干 | - | `hh < treeHeight - 1`（**少一格**），data = `DARK_TRUNK(1)` | L1 |

### SpruceFeature（`SpruceFeature.h:21-98`）

| 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|
| S-1 高度 | - | `treeHeight = nextInt(4)+6`；`trunkHeight = 1 + nextInt(2)`；`topHeight = treeHeight - trunkHeight`；`leafRadius = 2 + nextInt(2)` | L1 |
| S-2 空间检查 | - | 同 Pine，但 `r = leafRadius` | L1 |
| S-3 树叶循环 | - | `heightPos` 从 0 到 `topHeight`（**递增**），`yy = y + treeHeight - heightPos` | L1 |
| S-4 初始半径 | - | `currentRadius = nextInt(2)`（**消耗随机数**） | L1 |
| S-5 半径状态机 | - | `if (cur >= maxRadius) { cur = minRadius; minRadius = 1; maxRadius += 1; if (maxRadius > leafRadius) maxRadius = leafRadius; } else cur += 1` | L1 |
| S-6 树干 | - | `topOffset = nextInt(3)`（**循环后**消耗）；`hh < treeHeight - topOffset`；data = `DARK_TRUNK(1)` | L1 |

## 3. 源行为笔记

### PineFeature 的半径状态机（`PineFeature.h:78-82`）

```cpp
if (currentRadius >= 1 && yy == (y + trunkHeight + 1)) {
    currentRadius -= 1;
} else if (currentRadius < topRadius) {
    currentRadius += 1;
}
```

**注意**：`yy` 是**递减**的（从 `y+treeHeight` 到 `y+trunkHeight`），
所以半径先增后减，形成锥形。

### SpruceFeature 的半径状态机（`SpruceFeature.h:81-90`）

```cpp
if (currentRadius >= maxRadius) {
    currentRadius = minRadius;
    minRadius = 1;
    maxRadius += 1;
    if (maxRadius > leafRadius) maxRadius = leafRadius;
} else {
    currentRadius = currentRadius + 1;
}
```

这是「锯齿」模式：半径在 0/1/2 之间循环，形成分层效果。

### 两者的 `Tile::solid` 判定相同

```cpp
if (!Tile::solid[level->getTile(xx, yy, zz)])
    placeBlock(level, xx, yy, zz, leaves, LeafTile::EVERGREEN_LEAF);
```

**注意**：`Tile::solid` 查表必须包含 `solid[0] = false`（PORT-WORLD-010 的教训）。

## 4. 映射设计

- `PineFeature`、`SpruceFeature` 各一个 `struct` + `place` 方法
- 复用已有的 `BlockWorld` trait（`is_solid` 已含空气）
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 两种树的世界哈希（blocks + data）、放置数、随机消耗序列与 C++ 一致
- [x] 覆盖成功与失败路径
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `Level*` | 完整 Level | `&mut impl BlockWorld` | 02 §6.4 |
| `doUpdate` | 构造参数 | 固定 false | 调用点均为 `new PineFeature(false)` |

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
| `cargo test -p mc-world` | 56 单测 + 2 conifer + … 全绿 |
| `python tools/golden/verify.py` | `OK（files=17, inputs=1）` |

**对拍规模**：8 个用例（3 pine + 5 spruce）× 4 项校验。
放置数：松树 20~58 格，云杉 59~109 格（锥形比椭球大，符合预期）。

### 变异测试（04 §9 反作弊）

| 注入的缺陷 | 是否被捕获 |
|---|---|
| Pine 高度 `+7` → `+8` | ✅ |
| Pine 半径回缩条件 `+1` → `+2` | ✅ |
| Spruce 初始半径不消耗随机数 | ✅ |
| Spruce `topOffset` `nextInt(3)` → `(2)` | ✅ |
| **Spruce `maxRadius` 上限 `leafRadius` → `leafRadius+1`** | ✅（补用例后） |
| Pine 树干 `treeHeight-1` → `treeHeight` | ✅ |

### 一次「未捕获」的排查

初版 `maxRadius` 上限变异**未被捕获**。我没有直接放过，而是：

1. 打印三个 spruce 用例的实际参数 → 发现 `leafRadius` **全是 3**
2. 手工推演 `maxRadius` 演进 → 发现 `topHeight=6` 时循环只走 7 次，
   `maxRadius` 最多到 3，**从未触达上限分支**
3. 写脚本扫描 seed 0..5000，找到 `leafRadius=2` 且 `topHeight` 较大的 seed（9、12）
4. 加入 golden 后变异被捕获

**教训**：变异未被捕获时，可能是测试数据没覆盖到分支，而非实现正确。

## 8. 风险与开放问题

- **RISK-1**：两者的半径状态机容易混淆（Pine 递减、Spruce 递增且带 maxRadius 上限）。
  变异测试必须分别覆盖。
- **RISK-2**：Spruce 的 `currentRadius = nextInt(2)` 与 `topOffset = nextInt(3)`
  是**额外的随机消耗**，位置敏感（一个在树叶循环前，一个在循环后）。
  随机消耗序列校验能抓到顺序错误。