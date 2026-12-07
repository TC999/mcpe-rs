---
id: PORT-WORLD-019
title: 移植 StairTile 阶梯形状与 DoorTile 门形状（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/collision.rs
  - crates/mc-world/tests/golden_collision_stairs.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/collision/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-019.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/StairTile.h
  - cpp/handheld/src/world/level/tile/StairTile.cpp
  - cpp/handheld/src/world/level/tile/DoorTile.h
  - cpp/handheld/src/world/level/tile/DoorTile.cpp
  - cpp/handheld/src/world/level/tile/Tile.cpp
depends_on: [PORT-WORLD-018]
equivalence: L1
estimate: 2d
---

# PORT-WORLD-019 · 阶梯与门形状

## 1. 目标

把 `StairTile`（7 个 id）与 `DoorTile`（2 个 id）的碰撞形状移植为 Rust，
补齐 PORT-WORLD-018 §2 明确留出的最后两类动态形状。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `StairTile::addAABBs`（最多 3 段） | ✅ |
| `StairTile::setBaseShape` / `setStepShape` / `setInnerPieceShape` | ✅ |
| `DoorTile::updateShape` / `setShape` / `getCompositeData` | ✅ |
| `StairTile::clip`（8 次 `Tile::clip` + DEAD_SPACES 筛选） | ❌ **PORT-WORLD-020** |
| `Tile::clip`（射线与方块形状求交） | ❌ PORT-WORLD-020 |
| `Entity::move` 整合 | ❌ PORT-WORLD-021 |

**`StairTile::clip` 单独立卡的理由**：它需要 `Tile::clip`（`Tile.cpp:398-460`，约 60 行）
逐面求交 + `DEAD_SPACES` 死区筛选 + `HitResult` 距离比较，且是**渲染侧拾取**逻辑，
与碰撞求解（`getCubes`）是两条独立路径。混在一卡会超出 400 行上限。

## 3. 行为规格（Spec）

### 3.1 `StairTile::addAABBs`（`StairTile.h:104-117`）

```cpp
void addAABBs(...) {
    setBaseShape(level, x, y, z);
    super::addAABBs(...);            // 第 1 段：底座

    bool checkInnerPiece = setStepShape(level, x, y, z);
    super::addAABBs(...);            // 第 2 段：台阶

    if (checkInnerPiece) {
        if (setInnerPieceShape(level, x, y, z)) {
            super::addAABBs(...);    // 第 3 段：内角（可选）
        }
    }
    setShape(0, 0, 0, 1, 1, 1);      // 源会复位形状（状态泄漏，见 D-1）
}
```

**关键点**：每段都调用 `super::addAABBs`，即用**当前形状**与查询盒做 `intersects`，
命中才 push。所以最多产 3 个 AABB，且**每段独立判定**。

### 3.2 `setBaseShape`（`StairTile.h:57-65`）

```cpp
int data = level->getData(x, y, z);
if ((data & UPSIDEDOWN_BIT) != 0) setShape(0, .5f, 0, 1, 1, 1);   // bit4 ⇒ 上半
else                              setShape(0, 0, 0, 1, .5f, 1);  // 默认 ⇒ 下半
```

### 3.3 `setStepShape`（`StairTile.cpp:20-104`）

按 `dir = data & 3` 分四支，每支默认形状 + 与**背后**邻接楼梯的合并判定：

| dir | 常量 | 默认 (west,east,north,south) | 背后邻居 | 合并后 |
|---|---|---|---|---|
| 0 | EAST | (0, 1, 0, .5) | `x+1` | 见下 |
| 1 | WEST | (0, .5, 0, 1) | `x-1` | |
| 2 | SOUTH | (.5, 1, 0, 1) | `z+1` | |
| 3 | NORTH | (0, 1, 0, 1) | `z-1` | |

**注意 dir=3(NORTH) 的默认值**：源 `StairTile.cpp:87-100` **没有**设置
`west/east/north/south` 的初值覆盖，沿用函数开头 `west=0, east=1, north=0, south=.5`。
即 NORTH 的默认 south = .5，与 EAST 相同。

背后的楼梯若 `UPSIDEDOWN_BIT` 与本方块相同，且其 `dir` 指向特定方向，
则把对应边扩到 0 或 1，并令 `checkInnerPiece = false`。

**`isLockAttached`**（`StairTile.h:71-78`）：邻格是同 `data` 的楼梯时为真（阻止合并）。

### 3.4 `setInnerPieceShape`（`StairTile.cpp:110-196`）

初值 `(west, east, north, south) = (0, .5, .5, 1)`，看**前方**邻接楼梯，
命中则收窄形状并置 `hasInnerPiece`。不同 dir 分支里还有对 `west/east` 的额外覆盖。

### 3.5 `DoorTile::setShape`（`DoorTile.cpp:77-104`）

```cpp
float r = 3/16.0f;
super::setShape(0, 0, 0, 1, 2, 1);       // 默认：占据 2 格高
int dir = compositeData & 3;
bool open = (compositeData & 4) != 0;
bool hasRightHinge = (compositeData & 16) != 0;
// dir=0..3 × open × hinge 共 12 种分支，见源
```

### 3.6 `DoorTile::getCompositeData`（`DoorTile.cpp:214-230`）

**跨格读取**：门占 2 格，上下格的 data 组合出"复合 data"：

```cpp
int data = level->getData(x, y, z);
bool isUpper = (data & 8) != 0;
int lowerData = isUpper ? level->getData(x, y-1, z) : data;
int upperData = isUpper ? data : level->getData(x, y+1, z);
bool isRightHinge = (upperData & 1) != 0;
return lowerData & 7 | (isUpper ? 8 : 0) | (isRightHinge ? 16 : 0);
```

**注意**：`isRightHinge` 取自 **upperData 的 bit0**，而 `dir/open` 取自 lowerData。
上下格的 data 语义不同——上格 bit0 是铰链，下格 bit0 是方向。

## 4. 映射设计

- `collision::stair_aabbs(level, x, y, z, query, out)`：最多 push 3 段
- `collision::door_aabb(level, x, y, z) -> Option<AABB>`：单段
- `add_aabbs_dynamic` 分派 id 53/67/108/109/114/128/156 → `stair_aabbs`；64/71 → `door_aabb`
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 楼梯：7 个 id × data 0..8 × 六邻组合，段数与形状全部一致
- [x] 门：2 个 id × 上下格 data 组合（16×16），形状全部一致
- [x] `StairTile` 最多 3 段的路径被覆盖（base + step + inner）
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 形状状态泄漏 | `setShape` 写全局 `xx0..zz1`，`addAABBs` 末尾复位成满格 | 每段形状用局部变量 | 源靠全局可变状态传递形状；值语义消除隐患，可观测行为相同 |
| D-2 `tmpBB` 共享 | 同 PORT-WORLD-017 D-1 | 值语义 | 同上 |
| D-3 `StairTile::clip` | 需要 `Tile::clip` | 不在本卡 | 见 §2，留 PORT-WORLD-020 |

## 7. 证据

```bash
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden
cargo test -p mc-world
python tools/golden/verify.py
```

### 7.1 实测结果（2026-12-08）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test --workspace` | 全绿（golden_collision_stairs 2 个） |
| `python tools/golden/verify.py` | `OK（files=27, inputs=1, generator=golden@PORT-WORLD-019）` |

**对拍规模**：

| 类别 | 规模 | 分布 |
|---|---|---|
| 楼梯 | 7 id × 9 data × 7×7 邻居组合 = **3087 组** | 2 段 2681、**3 段 406** |
| 门 | 2 id × 16 下格 data × 16 上格 data = **512 组** | 上下格各校验 composite + 形状 |

### 7.2 变异测试（04 §9 反作弊）

`build/mutate_stair.py`（临时脚本，不入库）注入 13 个缺陷，**12 个被捕获**：

| 注入的缺陷 | 是否被捕获 |
|---|---|
| 楼梯底座上下颠倒 | ✅ |
| `setStepShape` EAST 默认 west 错 | ✅ |
| `setStepShape` NORTH 误覆盖初值 | ✅ |
| `setStepShape` 忽略 `UPSIDEDOWN_BIT` 比较 | ✅ |
| `isLockAttached` 恒假 | ✅ |
| `setInnerPieceShape` EAST 初值 east 错 | ✅ |
| 楼梯永远只产 2 段（禁用内角） | ✅ |
| 门 `getCompositeData` 的 isUpper 反了 | ✅ |
| 门 hinge 取 lowerData（应为 upper） | ✅ |
| 门 `r` 写成 2/16 | ✅ |
| 门 dir0 open 分支交叉 | ✅ |
| **门默认高度 y1 从 2 改 5** | ❌ **等价变异** |
| 门 dir3 closed 分支错 | ✅ |

**未捕获项分析**：`door_shape` 的 `y1` 初值（`2.0`）在 **12 个分支中全部被覆盖**
（`dir` 只能是 0..3，每个分支都显式赋 `y1 = 1.0`），初值永远不被使用 ⇒
改成任何值都不可区分，属**等价变异**。

### 7.3 三个关键发现

**1. `setStepShape` 的 dir=3(NORTH) 分支不重置初值**

其余三个分支都先赋 `west/east/north/south` 初值，只有 NORTH 分支直接读邻居：

```cpp
} else if (dir == DIR_NORTH) {
    // ← 没有 west=/east=/north=/south= 的初值赋值
    int backTile = level->getTile(x, y, z - 1);
```

故 NORTH 沿用函数开头的 `(0, 1, 0, .5)`——与 EAST 的默认 `south` 相同，
但 `west` 不同（EAST 是 .5，NORTH 是 0）。已由「step NORTH 误覆盖初值」变异捕获。

**2. `setInnerPieceShape` 的 EAST 分支同样不覆盖 west/east**

初值是 `(0, .5, .5, 1)`，WEST 分支会改成 `(.5, 1, ...)`，EAST 分支不改。
我初版**凭空加了** `east = 0.5; west = 0.0;`——这是幻觉，对照源 `StairTile.cpp:129-143`
后删除。这类「看起来对称所以应该有」的补全是最危险的一类错误。

**3. 门的上下格 data 位语义不同**

```cpp
bool isRightHinge = (upperData & 1) != 0;   // 上格 bit0 = 铰链
return lowerData & 7 | ...                  // 下格 bit0-2 = 方向 + 开关
```

同一个 bit0 在上下格含义完全不同。已由「hinge 取 lowerData」变异捕获。

### 7.4 工程教训（第三次踩同一个坑）

`replace(old, new, 1)` 只替换**第一处**。`let r = 3.0f32 / 16.0;` 在 `collision.rs`
里出现 2 次（梯子 :322、门 :849），脚本改的是梯子，却报告「门的 r 未捕获」。

这与 PORT-WORLD-016 的 `clipXCollide` 完全同一个 bug。**结论**：变异脚本必须
用函数级唯一上下文作锚点，或在替换前断言 `original.count(old) == 1`。
本次已改为前者。

## 8. 风险与开放问题

- **RISK-1**：`setStepShape` 的 dir=3(NORTH) 分支**不重置** `west/east/north/south`，
  沿用函数开头的 `(0, 1, 0, .5)`。容易误以为它会像其他分支一样先赋初值。
- **RISK-2**：`getCompositeData` 的上下格 data 位语义不同（上格 bit0=铰链，下格 bit0=方向），
  这是门这个 2 格方块特有的陷阱。
- **RISK-3**：`setStepShape` 返回 `checkInnerPiece`，只有它为 true 才尝试第三段。
  而它被置 false 有 3 处（dir 0/1/2 的合并分支），dir=3 永不置 false。
- **OPEN-Q-1**：`StairTile` 的 7 个 id 共用同一份代码，但 `base` tile 不同（材质/纹理）。
  形状是否也依赖 `base`？——读源确认**不依赖**，形状只由 `data` 与邻居决定。
