---
id: PORT-WORLD-010
title: 移植 TreeFeature 与 BirchFeature（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/feature/tree.rs
  - crates/mc-world/src/feature/mod.rs
  - crates/mc-world/src/tile_table.rs
  - crates/mc-world/tests/golden_tree.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/tree/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-010.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/levelgen/feature/TreeFeature.h
  - cpp/handheld/src/world/level/levelgen/feature/BirchFeature.h
  - cpp/handheld/src/world/level/tile/TreeTile.h
  - cpp/handheld/src/world/level/tile/LeafTile.h
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-WORLD-009]
equivalence: L1
estimate: 1d
---

# PORT-WORLD-010 · TreeFeature 与 BirchFeature

## 1. 目标

两种结构相同的树（普通树、白桦树）。差异仅在：

| 项 | TreeFeature | BirchFeature |
|---|---|---|
| 高度 | `nextInt(3) + 4` | `nextInt(3) + 5` |
| 树干 data | `trunkType`（默认 0） | `BIRCH_TRUNK`（2） |
| 树叶 data | 无（默认 0） | `BIRCH_LEAF`（2） |

`PineFeature` / `SpruceFeature` 结构差异大（分层树冠），另立卡。

## 2. 行为规格（Spec）

| 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|
| T-1 高度 | - | `nextInt(3) + 4`（Birch: `+5`） | L1 |
| T-2 空间检查 | - | 逐层扫描 `r = 0/1/2` 的方框，非空且非树叶则失败 | L1 |
| T-3 失败不消耗 | 空间不足 | 返回 false，**随机数已消耗**（高度那次） | L1 |
| T-4 地面检查 | - | 下方须是 grass(2) 或 dirt(3)；`y >= DEPTH - treeHeight - 1` 则失败 | L1 |
| T-5 树冠 | - | `yy ∈ [y-3+h, y+h]`；`offs = 1 - yo/2`（**整数除法**） | L1 |
| T-6 角落剔除 | - | `abs(xo)==offs && abs(zo)==offs` 且 `(nextInt(2)==0 \|\| yo==0)` → 跳过 | L1 |
| T-7 只覆盖非实心 | - | `!Tile::solid[getTile]` 才放树叶 | L1 |
| T-8 树干 | - | `h` 次，`getTile` 为 0 或 leaves 才放 | L1 |
| T-9 树根 | - | `placeBlock(x, y-1, z, dirt)` | L1 |

## 3. 源行为笔记

### TreeFeature::place（`TreeFeature.h:23-69`）

```cpp
int treeHeight = random->nextInt(3) + 4;
bool free = true;
if (y < 1 || y + treeHeight + 1 > Level::DEPTH) return false;

// 空间检查：逐层方框
for (int yy = y; yy <= y + 1 + treeHeight; yy++) {
    int r = 1;
    if (yy == y) r = 0;
    if (yy >= y + 1 + treeHeight - 2) r = 2;
    for (xx = x-r .. x+r && free)
        for (zz = z-r .. z+r && free)
            if (yy in [0, DEPTH)) {
                int tt = getTile(xx, yy, zz);
                if (tt != 0 && tt != leaves) free = false;
            } else free = false;
}
if (!free) return false;

int belowTile = getTile(x, y-1, z);
if ((belowTile != grass && belowTile != dirt) || y >= DEPTH - treeHeight - 1) return false;

placeBlock(x, y-1, z, dirt);

// 树冠
for (yy = y - 3 + treeHeight; yy <= y + treeHeight; yy++) {
    int yo = yy - (y + treeHeight);
    int offs = 1 - yo / 2;          // 注意整数除法，yo 为负
    for (xx = x-offs .. x+offs) {
        int xo = xx - x;
        for (zz = z-offs .. z+offs) {
            int zo = zz - z;
            if (abs(xo) == offs && abs(zo) == offs
                && (random->nextInt(2) == 0 || yo == 0)) continue;
            if (!Tile::solid[getTile(xx, yy, zz)])
                placeBlock(xx, yy, zz, leaves);
        }
    }
}

// 树干
for (hh = 0; hh < treeHeight; hh++) {
    int t = getTile(x, y+hh, z);
    if (t == 0 || t == leaves) placeBlock(x, y+hh, z, treeTrunk, trunkType);
}
```

**五个易错点**：
1. `offs = 1 - yo / 2` —— **整数除法**，`yo` 为负时向零截断（不是向下取整）。
   例如 `yo = -3` → `yo/2 = -1`（C++ 向零）→ `offs = 2`
2. 角落剔除里 `random->nextInt(2)` **只在两个 abs 都等于 offs 时才调用**（短路求值）
3. `Tile::solid[...]` 是**查表**，不是函数调用（`solid[id]` 由 `Tile::init()` 派生）
4. 空间检查的 `&& free` 在循环条件里，一旦 false 立即跳出
5. 树干循环用 `treeHeight`，树冠循环到 `y + treeHeight`（含）

### placeBlock（`Feature.cpp:13-26`）

```cpp
void Feature::placeBlock(Level* level, int x, int y, int z, int tile, int data) {
    if (doUpdate) level->setTileAndData(x, y, z, tile, data);
    else level->setTileAndDataNoUpdate(x, y, z, tile, data);
}
```

`doUpdate` 由构造参数决定。`TreeFeature` 的 `super(doUpdate)` 默认来自 `Feature(bool doUpdate = false)`，
而 `Biome::getTreeFeature` 返回 `new TreeFeature(false)` → `doUpdate = false`。
本卡统一用 `setTileAndDataNoUpdate`。

## 4. 映射设计

- `BlockWorld` 增加 `set_tile_and_data_no_update(x, y, z, tile, data) -> bool`
- 增加 `is_solid(id: u8) -> bool`（查 `Tile::solid` 表）
  - 源的 `solid[id] = isSolidRender()`，而基类 `isSolidRender()` 返回 true，
    子类覆写（如 `Bush::isSolidRender` 返回 false）
  - 本卡先按「已知非实心方块列表」实现，见 §8 OPEN-Q-1
- `TreeFeature { trunk_type: i32 }`、`BirchFeature`
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 两种树的世界哈希、放置数、随机消耗序列与 C++ 一致
- [x] 覆盖成功与失败（空间不足）两种路径
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `Level*` | 完整 Level | `&mut impl BlockWorld` | 02 §6.4 |
| `doUpdate` | 构造参数 | 固定 `false` | 所有调用点都是 `new TreeFeature(false)` |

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
| `cargo test -p mc-world` | 56 单测 + 3 tree + … 全绿 |
| `python tools/golden/verify.py` | `OK（files=16, inputs=1）` |

**对拍规模**：5 个常规用例 + 2 个「已有树叶」用例，每例比对 4 项：
blocks 哈希、**data 哈希**、放置数、随机消耗序列。

### 🐛 关键 bug：`solid[0]`（空气）漏在非实心表外

**这是本卡最重要的发现。** 初版 `NON_SOLID_IDS` 只列了 26 个 ID，**漏掉了 0（空气）**。

后果：树叶放置条件 `!is_solid(getTile(...))` 对空气返回 `!true = false`，
**导致树叶永远无法放置**。golden 中 `placed` 只有 4~6（等于树干数），
而正常的树应该有 50+ 个方块。

根因：源 `Tile.cpp:52` 的 `bool Tile::solid[] = {false};` 让整个数组零初始化，
而 `initTiles` 中 id=0 没有方块实例，故 `solid[0]` **保持 false**。

修复后 `placed` 从 4~6 变为 56~64。

**这个 bug 只有通过变异测试才暴露**——golden 与实现「错得一致」，对拍本身不会报警。

### 变异测试（04 §9 反作弊）

| 注入的缺陷 | 是否被捕获 |
|---|---|
| 树高 `+height_base` 改 `+height_base+1` | ✅ |
| 树冠 `offs = 1 - yo/2` 改 `/3` | ✅ |
| 去掉 `\|\| yo == 0` | ✅ |
| 空间检查放行树叶（`tt != 0` 去掉 `&& tt != LEAVES`） | ✅（补 dense 用例后） |
| 树干不覆盖树叶 | ✅ |
| 树根 data `0` 改 `1` | ✅ |
| 树叶不检查实心 | ✅（补 dense 用例后） |

**初版有 4 项未捕获**，原因：初始世界没有树叶，覆盖不到相关分支。
补了 `tree_dense` 用例（树干周围预置树叶）后全部捕获。

### 工程问题（诚实记录）

本卡在编辑 `golden_gen.cpp` 时**连续 6 次**因字符串替换导致文件被截断，
每次都靠编译报错才发现。最终改用 Python + base64 传递内容才稳定。
这是操作方式的问题，应在后续任务中避免对大文件做字符串替换。

## 8. 风险与开放问题

- **OPEN-Q-1（已解决）**：`Tile::solid[]` 的完整值已由 24 个 `isSolidRender()` 覆写推导，
  得到 27 个非实心 ID（含 **0=空气**，见上方 bug 记录）。
  `LeafTile::isSolidRender()` 返回 `!allowSame`，而 `allowSame` 由构造参数 `false` 初始化
  （`LeafTile.h:32`），故树叶**是实心的**。
- **OPEN-Q-2**：`PineFeature` / `SpruceFeature` 结构不同（分层树冠、`EVERGREEN_LEAF`、
  `DARK_TRUNK`），另立 PORT-WORLD-011。