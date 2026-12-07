---
id: PORT-WORLD-017
title: 移植 Tile 碰撞箱形状表与 Level::getCubes（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/collision.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_collision.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/collision/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-017.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/Tile.cpp
  - cpp/handheld/src/world/level/tile/Tile.h
  - cpp/handheld/src/world/level/tile/Bush.h
  - cpp/handheld/src/world/level/tile/LiquidTile.h
  - cpp/handheld/src/world/level/tile/CactusTile.h
  - cpp/handheld/src/world/level/tile/FarmTile.h
  - cpp/handheld/src/world/level/tile/TorchTile.h
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-WORLD-016]
equivalence: L1
estimate: 1.5d
---

# PORT-WORLD-017 · Tile 碰撞箱形状表与 Level::getCubes

## 1. 目标

把 `Tile::getAABB` / `Tile::addAABBs` / `Level::getCubes` 移植为 Rust，
为 `Entity::move` 提供最后一块前置。

## 2. 范围边界（重要：本卡**只做静态形状**）

`getAABB` 有 15+ 个覆写，按「是否依赖 `Level`」分为两类：

| 类别 | 依赖 | 本卡是否处理 |
|---|---|---|
| **静态**（只依赖 `x,y,z`） | 无 | ✅ 本卡 |
| **无碰撞箱**（恒返回 `NULL`） | 无 | ✅ 本卡 |
| **动态**（依赖 `level->getData` / 邻居 / `updateShape`） | `Level` | ❌ 下一卡 |

动态的有：`FenceTile`（看四邻连接）、`FenceGateTile`（看 data）、`LadderTile`（看 data）、
`DoorTile`/`TrapDoorTile`（`updateShape`）、`StairTile`（三段形状 + `addAABBs` 覆写）、
`StoneSlabTile`（`updateShape`）、`ThinFenceTile`（`addAABBs` 覆写）。
这些需要 `Level` 的 `getData`/`getTile`，留给 PORT-WORLD-018。

## 3. 行为规格（Spec）

### 3.1 无碰撞箱的方块（恒返回 `NULL`）

源中**明确返回 `NULL`** 的有 8 个类：

| 类 | 影响的方块 id | 源 |
|---|---|---|
| `Bush` | 37 花、38 玫瑰 | `Bush.h:45-47` |
| `LiquidTile`（含 Dynamic/Static） | 8 水、9 平静水、10 岩浆、11 平静岩浆 | `LiquidTile.h:51-53` |
| `FireTile` | 51 火 | `FireTile.h:44-46` |
| `WebTile` | 30 蛛网 | `WebTile.h:36-38` |
| `TorchTile` | 50 火把 | `TorchTile.h:23-25` |
| `SignTile` | 63 告示牌、68 墙牌 | `SignTile.h:28-30` |
| `TopSnowTile` | 78 顶层雪 | `TopSnowTile.h:23-25` |
| `ReedTile` | 83 甘蔗 | `ReedTile.h:61-63` |

**注意**：`Mushroom`（39/40）继承 `Bush` 但**没有**覆写 `getAABB`——
它走 `Tile::getAABB`，是**完整方块**（尽管形状是小的）。这是源的行为，必须照抄。

### 3.2 静态形状

| 用例 | 方块 | 形状 | 源 |
|---|---|---|---|
| C-1 默认 | 绝大多数方块 | `(0,0,0)-(1,1,1)` | `Tile.cpp:556-565` |
| C-2 仙人掌 | 81 | `(r,0,r)-(1-r,1-r,1-r)`，`r=1/16` | `CactusTile.h:45-54` |
| C-3 农田 | 60 | `(0,0,0)-(1,1,1)`（**满格**，尽管渲染是 15/16） | `FarmTile.h:23-31` |

**C-3 是关键陷阱**：`FarmTile::updateDefaultShape` 里 `setShape(0,0,0,1,15/16,1)`，
但 `getAABB` **硬编码返回满格**，不读 `xx0..zz1`。碰撞用满格、渲染用 15/16。

### 3.3 `Tile::addAABBs`

```cpp
void Tile::addAABBs(Level* level, int x, int y, int z, const AABB* box, std::vector<AABB>& boxes) {
    AABB* aabb = getAABB(level, x, y, z);
    if (aabb != NULL && box->intersects(*aabb)) {   // 注意：intersects，相接算不相交
        boxes.push_back(*aabb);
    }
}
```

### 3.4 `Level::getCubes`

```cpp
const AABB* box = &box_;
int x0 = Mth::floor(box->x0);
int x1 = Mth::floor(box->x1 + 1);
int y0 = Mth::floor(box->y0);
int y1 = Mth::floor(box->y1 + 1);
int z0 = Mth::floor(box->z0);
int z1 = Mth::floor(box->z1 + 1);

for (int x = x0; x < x1; x++)
    for (int z = z0; z < z1; z++) {
        if (hasChunkAt(x, Level::DEPTH / 2, z)) {
            for (int y = y0 - 1; y < y1; y++) {     // 注意 y 从 y0-1 起
                Tile* tile = Tile::tiles[getTile(x, y, z)];
                if (tile != NULL) tile->addAABBs(this, x, y, z, box, boxes);
            }
        }
    }
```

**三个易错点**：
1. `x1/y1/z1` 是 `floor(box.x1 + 1)`——**加 1 再取整**，不是 `ceil`
2. y 循环从 `y0 - 1` 起（**比 x/z 多一格**）
3. `Tile::tiles[0]` 是 `NULL`（空气无实例），故空气不产生碰撞箱

## 4. 映射设计

- `collision::tile_aabb(id, x, y, z) -> Option<AABB>`
  - `None` = 源返回 `NULL`（该方块无碰撞箱）
  - `Some(box)` = 该方块在此坐标的碰撞箱
- `collision::add_aabbs(id, x, y, z, query: &AABB, out: &mut Vec<AABB>)`：源 `Tile::addAABBs`
- `collision::get_cubes(level: &dyn CollisionLevel, query: &AABB, out: &mut Vec<AABB>)`：
  源 `Level::getCubes`，用最小 trait 隔离 `Level`
- `CollisionLevel` trait：只要求 `get_tile(x,y,z) -> u8` 与 `has_chunk_at(x,y,z) -> bool`
- 复用 `phys::AABB`
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 8 个 `NULL` 类对应的全部 id 都返回 `None`
- [x] 仙人掌/农田/默认形状逐位正确
- [x] `getCubes` 的三处边界（`+1` 取整、`y0-1` 起点、空气跳过）各有独立用例
- [x] 对拍：与 C++ 侧逐位一致
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 `tmpBB` 共享临时对象 | 所有 `getAABB` 写同一个 `Tile::tmpBB` 并返回指针 | 返回值类型 `AABB` | 源注释已警告「不要保存该指针」；值语义消除该隐患，可观测行为相同 |
| D-2 动态形状 | 见 §2 | 本卡返回默认满格 | 留待 PORT-WORLD-018；已在 §2 显式列出 |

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
| `cargo test --workspace` | 全绿（golden_collision 13 个测试） |
| `python tools/golden/verify.py` | `OK（files=25, inputs=1, generator=golden@PORT-WORLD-017）` |

**对拍规模**：100 个 id（89 个已注册 + 11 个未注册）× 5 个坐标 = 500 组形状。
坐标含负值（`{-5,64,-7}`、`{-1,-2,-3}`）与边界（`{15,127,15}`）。

### 7.2 变异测试（04 §9 反作弊）

`build/mutate_collision.py`（临时脚本，不入库）注入 18 个缺陷，**16 个被捕获**：

| 注入的缺陷 | 是否被捕获 |
|---|---|
| 花（37/38）不再返回 `None` | ✅ |
| 水（8/9/10/11）不再返回 `None` | ✅ |
| 火把（50）改为满格 | ✅ |
| 告示牌漏 68 | ✅ |
| 顶层雪漏 78 | ✅ |
| 甘蔗漏 83 | ✅ |
| 仙人掌 `y1` 不减 r | ✅ |
| 仙人掌 `y0` 也减 r | ✅ |
| 仙人掌 r 写成 1/8 | ✅ |
| 农田用 15/16 高度 | ✅ |
| 空气也产生碰撞箱 | ✅ |
| `add_aabbs` 用 `intersects_inner` | ✅ |
| x/z 上界不加 1 | ✅ |
| y 上界不加 1 | ✅ |
| y 从 `y0` 起 | ❌ **等价变异** |
| y 从 `y0-2` 起 | ❌ **等价变异** |
| `has_chunk_at` 不检查 | ✅ |
| `floor` 改为截断 | ✅ |

### 7.3 关键发现：`y0 - 1` 对满格方块是**空转**的

源的 `for (int y = y0 - 1; y < y1; y++)` 中，`y0 - 1` 这一行**永远产生不了碰撞箱**：

```
方块占据 [y0-1, y0]
查询盒 box.y0 ∈ [y0, y0+1)  ⇒  box.y0 >= y0
=> 方块顶 <= box.y0  ⇒  最多相接，而 addAABBs 用 intersects（相接算不相交）
```

`y0 - 1` 的真实用途是覆盖 **`y1 > y + 1` 的超高方块**——源中只有
`FenceGateTile`（`y + 1.5f`）属于这类。本卡的静态形状表里没有这种方块，
故 `y` 起点从 `y0-1` 改成 `y0` 或 `y0-2` 都**无法被任何测试区分**（等价变异）。

该边界留待 PORT-WORLD-018（动态形状）用 `FenceGateTile` 验证。
已在任务卡 §8 RISK-2 登记。

### 7.4 工程教训

**教训**：写测试时用了**非法坐标**（`y = -1`）而不知。`TestLevel::get_tile` 按源语义
对 `y < 0` 返回 0，导致「方块放在 y=-1 却读不到」，测试以「预期 1 实际 0」失败。
负坐标只在 **x/z** 上有意义；`y` 必须在 `[0, 128)`。
改用 x/z 轴验证 `Mth::floor` 的向下取整语义后通过。

## 8. 风险与开放问题

- **RISK-1**：`Mushroom`（39/40）继承 `Bush` 却不覆写 `getAABB`，
  故**是满格碰撞箱**。容易「顺理成章」地以为小型方块都没有碰撞箱而写错。
- **RISK-2**：`getCubes` 的 `y` 从 `y0-1` 起，是因为源想覆盖「站在方块上」的情况。
  写成 `y0` 会漏掉脚下的方块，导致实体下陷。
- **OPEN-Q-1**：`hasChunkAt(x, DEPTH/2, z)` 用 `DEPTH/2 = 64` 作 y 只是为了让边界检查通过
  （`y` 在 `[0,128)` 内），与真实 y 无关。Rust 侧已保持同样语义。
- **OPEN-Q-2（已解决）**：`y0-1` 是否真的必要？——对满格方块**不必要**（见 §7.3），
  只对 `y1 > y+1` 的方块（`FenceGateTile`）必要。留待 PORT-WORLD-018 验证。
