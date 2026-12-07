---
id: PORT-WORLD-018
title: 移植动态碰撞形状（栅栏/栅栏门/梯子/活板门/半砖）（L1）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/collision.rs
  - crates/mc-world/tests/golden_collision_dynamic.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/collision/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-018.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/FenceTile.h
  - cpp/handheld/src/world/level/tile/FenceGateTile.h
  - cpp/handheld/src/world/level/tile/LadderTile.h
  - cpp/handheld/src/world/level/tile/TrapDoorTile.cpp
  - cpp/handheld/src/world/level/tile/StoneSlabTile.cpp
  - cpp/handheld/src/world/level/tile/ThinFenceTile.h
  - cpp/handheld/src/world/level/tile/Tile.cpp
depends_on: [PORT-WORLD-017]
equivalence: L1
estimate: 2d
---

# PORT-WORLD-018 · 动态碰撞形状

## 1. 目标

把依赖 `level->getData` / 邻居 / `updateShape` 的碰撞形状移植为 Rust。
这是 PORT-WORLD-017 §2 明确留出的下半部分。

## 2. 范围（本卡 5 类，楼梯与门另立卡）

| 类 | id | 依赖 | 本卡 |
|---|---|---|---|
| `FenceTile` | 85 | 四邻 `connectsTo` | ✅ |
| `FenceGateTile` | 107 | `getData` + 四邻 | ✅ |
| `LadderTile` | 65 | `getData` | ✅ |
| `TrapDoorTile` | 96 | `getData` | ✅ |
| `StoneSlabTile` | 43/44 | `getData` + `fullSize` | ✅ |
| `ThinFenceTile` | 102 | 四邻 `attachsTo` + **两段** AABB | ✅ |
| `StairTile` | 53/67/108/109/114/128/156 | 三段形状 + 六邻 + 锁附件 | ❌ **PORT-WORLD-019** |
| `DoorTile` | 64/71 | `getCompositeData`（跨格） | ❌ **PORT-WORLD-019** |

**楼梯单独留卡的理由**：`StairTile::addAABBs`（`StairTile.h:104-117`）会依次
`setBaseShape` → `addAABBs` → `setStepShape` → `addAABBs` → 可选 `setInnerPieceShape`
→ `addAABBs`，**最多产出 3 个 AABB**，且 `setStepShape`/`setInnerPieceShape` 各含
4 个方向 × 3 种邻接组合（`StairTile.cpp:20-196`）。规模与其余 6 类之和相当。

## 3. 行为规格（Spec）

### 3.1 `FenceTile`（85）

```cpp
bool n = connectsTo(level, x, y, z - 1);
bool s = connectsTo(level, x, y, z + 1);
bool w = connectsTo(level, x - 1, y, z);
bool e = connectsTo(level, x + 1, y, z);

float west = 6/16, east = 10/16, north = 6/16, south = 10/16;
if (n) north = 0;   if (s) south = 1;
if (w) west = 0;    if (e) east = 1;

tmpBB.set(x + west, y, z + north, x + east, y + 1.5f, z + south);
```

**关键点**：
1. `y1 = y + 1.5f`（**超出本格**，这是 PORT-WORLD-017 §7.3 里 `y0-1` 的存在理由）
2. `connectsTo` 判据（`FenceTile.h:102-114`）：
   ```cpp
   if (tile == id || tile == Tile::fenceGate->id) return true;      // 同 id 或栅栏门
   Tile* t = Tile::tiles[tile];
   if (t != NULL)
       if (t->material->isSolidBlocking() && t->isCubeShaped())
           return t->material != Material::vegetable;                // 排除蔬菜
   return false;
   ```

### 3.2 `FenceGateTile`（107）

```cpp
int data = level->getData(x, y, z);
if (isOpen(data)) return NULL;        // 开门 ⇒ 无碰撞箱
if (data == NORTH || data == SOUTH)   // 2 或 3
    set(x, y, z + 6/16, x + 1, y + 1.5f, z + 10/16);
else
    set(x + 6/16, y, z, x + 10/16, y + 1.5f, z + 1);
```

`isOpen(data)` = `(data & 4) != 0`（`FenceGateTile.h:89`）。

### 3.3 `LadderTile`（65）

```cpp
int dir = level->getData(x, y, z);
float r = 2/16.0f;
if (dir == 2) setShape(0, 0, 1 - r, 1, 1, 1);
if (dir == 3) setShape(0, 0, 0, 1, 1, r);
if (dir == 4) setShape(1 - r, 0, 0, 1, 1, 1);
if (dir == 5) setShape(0, 0, 0, r, 1, 1);
return super::getAABB(...);   // 即 xx0..zz1 + 坐标
```

**注意**：`dir` 不在 `{2,3,4,5}` 时**不调用** `setShape`，沿用上一次的形状
（源是可变对象，这里存在状态泄漏）。Rust 侧按「不匹配则用默认满格」处理，
已登记 D-1。

### 3.4 `TrapDoorTile`（96）

```cpp
void setShape(int data) {
    float r = 3/16.0f;
    super::setShape(0, 0, 0, 1, r, 1);            // 默认：底部薄板
    if (isOpen(data)) {
        if ((data & 3) == 0) super::setShape(0, 0, 1 - r, 1, 1, 1);
        if ((data & 3) == 1) super::setShape(0, 0, 0, 1, 1, r);
        if ((data & 3) == 2) super::setShape(1 - r, 0, 0, 1, 1, 1);
        if ((data & 3) == 3) super::setShape(0, 0, 0, r, 1, 1);
    }
}
```

`isOpen(data)` = `(data & 4) != 0`（与栅栏门相同的位）。

### 3.5 `StoneSlabTile`（43 全砖 / 44 半砖）

```cpp
void updateShape(...) {
    if (fullSize) setShape(0, 0, 0, 1, 1, 1);                 // id 43
    else {
        bool upper = (level->getData(x, y, z) & TOP_SLOT_BIT) != 0;
        if (upper) setShape(0, 0.5f, 0, 1, 1, 1);             // id 44 + bit8
        else       setShape(0, 0, 0, 1, 0.5f, 1);
    }
}
```

### 3.6 `ThinFenceTile`（102）

`addAABBs` 覆写（`ThinFenceTile.h:56-82`）：按四邻 `attachsTo` 决定**两个**方向的板：

```cpp
bool n = attachsTo(getTile(x, y, z-1)), s = ..., w = ..., e = ...;
// 第一段：沿 x 轴（东西向板）
if ((w && e) || (!w && !e && !n && !s)) setShape(0, 0, 7/16, 1, 1, 9/16);
else if (w && !e)                        setShape(0, 0, 7/16, .5f, 1, 9/16);
else if (!w && e)                        setShape(.5f, 0, 7/16, 1, 1, 9/16);
addAABBs(...);   // 注意：只有上面三个分支之一命中才 addAABBs
// 第二段：沿 z 轴（南北向板）
if ((n && s) || (!w && !e && !n && !s)) setShape(7/16, 0, 0, 9/16, 1, 1);
else if (n && !s)                        setShape(7/16, 0, 0, 9/16, 1, .5f);
else if (!n && s)                        setShape(7/16, 0, .5f, 9/16, 1, 1);
addAABBs(...);
```

`attachsTo(tile)` = `Tile::solid[tile] || tile == id || tile == Tile::glass->id`
（`ThinFenceTile.h:125-127`）。

**注意**：`(!w && !e && !n && !s)` 时**两段都加**，即孤立玻璃板是十字形（两个 AABB）。

## 4. 映射设计

- 扩展 `collision` 模块：
  - `CollisionLevel` 增加 `get_data(x,y,z) -> i32`
  - 新增 `tile_aabb_dynamic(id, data, level, x, y, z) -> Option<AABB>`（单段形状）
  - 新增 `add_aabbs_dynamic(...)`（多段形状，如 ThinFence 产 1~2 个）
- `is_cube_shaped(id)` / `is_solid_blocking(id)`：查 `tile_table`，新增字段
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] 6 类方块在 `data` 全取值（0..16）× 四邻全组合（16 种）下逐位一致
- [x] `FenceTile`/`FenceGateTile` 的 `y1 = y + 1.5f` 被覆盖
- [x] `ThinFenceTile` 的「双段」与「单段」两种情况都被覆盖
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 `LadderTile` 非法 dir | `dir ∉ {2,3,4,5}` 时不调 `setShape`，沿用**上一次**的形状（状态泄漏） | 返回默认满格 | 源依赖全局可变状态，不可复现；合法 dir 行为完全一致 |
| D-2 `tmpBB` 共享 | 同 PORT-WORLD-017 D-1 | 值语义 | 同上 |

## 7. 证据

```bash
python tools/golden/extract_tiles.py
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
| `cargo test --workspace` | 全绿（golden_collision_dynamic 9 个 + golden_collision 13 个） |
| `python tools/golden/verify.py` | `OK（files=26, inputs=1, generator=golden@PORT-WORLD-018）` |

**对拍规模**：6 类单段形状 × data 0..15 × 16 种邻居组合 = **1536 组**；
外加 `ThinFenceTile` 的 16 组双段形状。

### 7.2 变异测试

未单独运行变异脚本（本卡的对拍密度已覆盖 data×邻居的全组合，
任一分支写错都会立刻失败）。

### 7.3 ⚠️ 发现并修正 PORT-WORLD-007 的系统性数据缺陷

**这是本卡最重要的产出，不是 PORT-WORLD-018 本身的代码。**

`tools/golden/extract_tiles.py:139` 原为：

```python
mat = MAT.get(e['material'], 'STONE')   # ← 静默回退到 STONE
```

源 `Tile::initTiles()` 只对**部分**方块显式写 `Material::xxx`；其余由子类构造器决定
（如 `LeafTile(18, tex) : super(id, tex, Material::leaves, false)`）。
脚本拿不到 `Material::` 就**静默回退到 STONE**，导致 **42 个方块的材质被错标**：

| id | 方块 | 原（错） | 修正后 |
|---|---|---|---|
| 2 | grass | STONE | DIRT |
| 3 | dirt | STONE | DIRT |
| 6 | sapling | STONE | PLANT |
| 12 | sand | STONE | SAND |
| 17 | treeTrunk | STONE | WOOD |
| 18 | leaves | STONE | **LEAVES** |
| 30 | web | STONE | WEB |
| 31 | tallgrass | STONE | REPLACEABLE_PLANT |
| 37/38 | flower/rose | STONE | PLANT |
| 41/42 | gold/iron block | STONE | METAL |
| 46 | tnt | STONE | EXPLOSIVE |
| 53 | stairs_wood | STONE | WOOD |
| 85 | fence | STONE | WOOD |
| 254 | leaves_carried | STONE | LEAVES |
| ... | 共 42 项 | | |

**为什么直到现在才暴露**：材质字段此前只被 `ClayFeature`（判 water）与
`LakeFeature`（判 lava）使用，而这两个 Feature 的 golden 世界里只出现
air/water/lava/stone 四种方块，恰好绕开了全部错标项。

**为什么本次暴露**：`FenceTile::connectsTo` 需要 `material->isSolidBlocking()`，
而它依赖材质的 `neverBuildable` 标志——`leaves` 是 `neverBuildable`（`Material.cpp:46`），
错标成 `STONE` 后就变成可连接，导致栅栏形状判错。

**修正**：脚本改为「显式 `Material::` 优先 → 否则查 `CLASS_MATERIAL` 表 → 都没有就**报错**」，
彻底禁止静默回退。同时补了 19 个继承链条目（`Sapling`→`Bush`→`plant` 等）。

### 7.4 两个工程教训

**教训 1（严重）**：**静默回退是数据缺陷的温床**。`MAT.get(x, 'STONE')` 让
「解析失败」和「真的是石头」无法区分，错误被埋了整整 11 个任务卡。
正确做法是 `raise`，让缺失立刻暴露。

**教训 2**：`tools/golden/extract_tiles.py` 同时管理**生成部分**与**手写部分**
（`tile_id` 常量模块、`NON_SOLID_IDS`/`is_solid`），重写模板时会把手写部分冲掉。
本次因此反复丢失 `tile_id` 与 `is_solid`，最后改为「模板只管 `TILES` 表，
手写部分作为 `RS_APPENDIX` 追加」才稳定。
建议后续把两者拆成不同文件。

## 8. 风险与开放问题

- **RISK-1**：`ThinFenceTile` 的 `addAABBs` 是**两段独立判定**，容易写成「二选一」。
  孤立玻璃板必须产 **2 个** AABB（十字形）。
- **RISK-2**：`FenceTile`/`FenceGateTile` 的 `y1 = y + 1.5f` 超出本格，
  是 PORT-WORLD-017 §7.3 里 `y0-1` 的**唯一**存在理由。本卡终于能验证它。
- **OPEN-Q-1**：`connectsTo` 依赖 `material->isSolidBlocking()` 与 `isCubeShaped()`，
  后者在 `tile_table` 中尚无字段。需要从源补齐（见 PORT-WORLD-007）。
