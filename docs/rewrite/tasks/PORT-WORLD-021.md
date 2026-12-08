---
id: PORT-WORLD-021
title: 移植 Level::clip 体素遍历射线拾取（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/collision.rs
  - crates/mc-world/tests/golden_level_clip.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/collision/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-021.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/Level.cpp
  - cpp/handheld/src/world/level/Level.h
  - cpp/handheld/src/world/level/LevelConstants.h
  - cpp/handheld/src/world/level/tile/Tile.cpp
  - cpp/handheld/src/world/level/tile/LiquidTile.h
  - cpp/handheld/src/world/level/tile/StairTile.h
depends_on: [PORT-WORLD-020]
equivalence: L0
estimate: 2d
---

# PORT-WORLD-021 · `Level::clip` 体素遍历

## 1. 目标

移植**跨方块**的射线拾取：沿射线逐格推进（DDA），对每格调用 `Tile::clip`，
返回第一个命中。

这是玩家「准星指向哪个方块」的最终实现，也是 `Entity::move` 之外
最后一个几何前置。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `Level::clip`（`Level.cpp:849-954`） | ✅ |
| `Tile::mayPick(data, liquid)` 分派 | ✅ |
| `Tile::clip` / `StairTile::clip` | ✅ 已由 PORT-WORLD-020 完成 |
| `Tile::getAABB`（`solidOnly` 用） | ✅ 已由 PORT-WORLD-017~019 完成 |
| `Entity::move` 整合 | ❌ **PORT-WORLD-022** |

## 3. 行为规格（Spec）

### 3.1 常量

```cpp
// LevelConstants.h
const int LEVEL_HEIGHT = 128;
const int CHUNK_CACHE_WIDTH = 16;
const int CHUNK_WIDTH = 16;
const int LEVEL_WIDTH = CHUNK_CACHE_WIDTH * CHUNK_WIDTH;   // = 256
```

`Level::DEPTH = LEVEL_HEIGHT = 128`。

### 3.2 主体（`Level.cpp:849-954`）

```cpp
HitResult Level::clip(const Vec3& A, const Vec3& b, bool liquid, bool solidOnly) {
    // NaN 检查（3 处，用 x != x 检测）
    if (A.x != A.x || A.y != A.y || A.z != A.z) return HitResult();
    if (b.x != b.x || b.y != b.y || b.z != b.z) return HitResult();

    Vec3 a(A);                       // ← a 是拷贝，会被就地推进

    int xTile1 = Mth::floor(b.x);    // 终点格
    int yTile1 = Mth::floor(b.y);
    int zTile1 = Mth::floor(b.z);

    int xTile0 = Mth::floor(a.x);    // 起点格
    int yTile0 = Mth::floor(a.y);
    int zTile0 = Mth::floor(a.z);

    int maxIterations = 200;
    while (maxIterations-- >= 0) {
        if (a.x != a.x || ...) return HitResult();          // NaN 检查
        if (xTile0 == xTile1 && yTile0 == yTile1 && zTile0 == zTile1)
            return HitResult();                              // 同格即停

        float xClip = 999, yClip = 999, zClip = 999;
        if (xTile1 > xTile0) xClip = xTile0 + 1.000f;
        if (xTile1 < xTile0) xClip = xTile0 + 0.000f;
        // y/z 同理

        float xDist = 999, yDist = 999, zDist = 999;
        float xd = b.x - a.x, yd = b.y - a.y, zd = b.z - a.z;
        if (xClip != 999) xDist = (xClip - a.x) / xd;
        if (yClip != 999) yDist = (yClip - a.y) / yd;
        if (zClip != 999) zDist = (zClip - a.z) / zd;

        int face = 0;
        if (xDist < yDist && xDist < zDist) {
            if (xTile1 > xTile0) face = 4; else face = 5;
            a.x = xClip;  a.y += yd * xDist;  a.z += zd * xDist;
        } else if (yDist < zDist) {
            if (yTile1 > yTile0) face = 0; else face = 1;
            a.x += xd * yDist;  a.y = yClip;  a.z += zd * yDist;
        } else {
            if (zTile1 > zTile0) face = 2; else face = 3;
            a.x += xd * zDist;  a.y += yd * zDist;  a.z = zClip;
        }

        // 走出当前体素：先取 floor，再按 face 修正
        Vec3 tPos(a.x, a.y, a.z);
        xTile0 = (int)(tPos.x = (float)Mth::floor(a.x));
        if (face == 5) { xTile0--; tPos.x++; }
        yTile0 = (int)(tPos.y = (float)Mth::floor(a.y));
        if (face == 1) { yTile0--; tPos.y++; }
        zTile0 = (int)(tPos.z = (float)Mth::floor(a.z));
        if (face == 3) { zTile0--; tPos.z++; }

        int t = getTile(xTile0, yTile0, zTile0);
        int data = getData(xTile0, yTile0, zTile0);
        Tile* tile = Tile::tiles[t];

        if (solidOnly && tile != NULL && tile->getAABB(this, xTile0, yTile0, zTile0) == NULL) {
            // 无碰撞箱 ⇒ 跳过
        } else if (t > 0 && tile->mayPick(data, liquid)) {
            if (xTile0 >= 0 && zTile0 >= 0 && xTile0 < LEVEL_WIDTH && zTile0 < LEVEL_WIDTH) {
                HitResult r = tile->clip(this, xTile0, yTile0, zTile0, a, b);
                if (r.isHit()) return r;
            }
        }
    }
    return HitResult();
}
```

### 3.3 `mayPick` 语义

```cpp
// Tile.cpp:572-575（默认）
bool Tile::mayPick(int data, bool liquid) { return mayPick(); }   // mayPick() 默认 true

// LiquidTile.h:39-41
bool mayPick(int data, bool liquid) { return liquid && data == 0; }

// StairTile.h:192-194
bool mayPick(int data, bool liquid) { return base->mayPick(data, liquid); }
```

即：液体方块只有在 `liquid == true` 且 `data == 0` 时才可被拾取。

## 4. 八个易错点

1. **`a` 是 `A` 的拷贝**，会被就地推进。源用 `Vec3 a(A);`。
2. **`999` 哨兵**：`xClip` 保持 999 表示「该轴无需跨越」（`xTile1 == xTile0`）。
3. **同格即返回 NO_HIT**：`xTile0 == xTile1 && ...` 时**直接返回空**，
   不检查该格本身。即**起点所在方块永不被拾取**。
4. **face 判定的严格性**：`xDist < yDist && xDist < zDist`（两个都严格小于），
   但 y 轴只判 `yDist < zDist`。等距时落到 z 轴。
5. **体素坐标修正**：先 `floor(a)`，若 `face == 5/1/3`（负方向面）则**减 1**。
   这与 `tPos` 的同步自增是配套的（`tPos` 在本实现中未被使用，可省略）。
6. **`getTile` 对 `y ∉ [0,128)` 返回 0**，故越界 y 自动是空气。
7. **x/z 范围检查在 `tile->clip` 之前**：`xTile0 ∈ [0,256) && zTile0 ∈ [0,256)`。
   注意 `getTile` 本身**不检查** x/z 范围（源里被注释掉了）。
8. **`t > 0 && tile->mayPick(...)`**：若 `t > 0` 但 `tile == NULL` 会解引用空指针。
   源中 `Tile::tiles` 对已注册 id 都非空，未注册 id 的 `getTile` 也不会返回它们，
   故实际安全。Rust 侧用 `Option` 表达。

## 5. 映射设计

- `collision::ClipLevel` trait：扩展 `CollisionLevel`，增加
  - `fn tile_may_pick(&self, id: u8, data: i32, liquid: bool) -> bool`
  - `fn tile_aabb_at(&self, id: u8, data: i32, x: i32, y: i32, z: i32) -> Option<AABB>`
  - `fn tile_clip_at(&self, id: u8, data: i32, x, y, z, a, b) -> HitResult`
- `collision::level_clip(level, a, b, liquid, solid_only) -> HitResult`
- unsafe：**无**

## 6. 验收标准（Acceptance）

- [x] 与源逐位一致（face / pos / 方块坐标）
- [x] 起点格永不被拾取
- [x] `liquid` 开关对水/岩浆生效
- [x] `solidOnly` 跳过无碰撞箱方块
- [x] 200 次迭代上限被覆盖
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 7. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 `tPos` 变量 | 声明并自增但从未使用 | 省略 | 纯死代码，无副作用 |
| D-2 `tile == NULL` | 可能解引用空指针 | `Option` 表达 | 源中不可达，但 Rust 侧显式安全 |
| D-3 `Stopwatch` | 计时（`SwStartStopper`） | 省略 | 纯性能统计 |

## 8. 风险与开放问题

- **RISK-1**：`999` 哨兵与 `xTile0 + 1.000f` 的碰撞。若 `xTile0 == 998`，
  `xClip` 会等于哨兵值。`xTile0 ≤ 255`（`LEVEL_WIDTH = 256`），故实际安全，
  但这是脆弱的隐式契约。
- **RISK-2**：等距时落到 **z 轴**（因为 x 需两个严格小于、y 只需一个），
  这个不对称极易写错。
- **RISK-3**：`face == 5/1/3` 时体素坐标减 1，与 `face == 4/0/2` 不对称。
  写反会导致射线「卡住」在同一格。
- **OPEN-Q-1**：`getTile` 对 x/z 越界的行为未定义（源中越界检查被注释）。
  Rust 侧 `ClipLevel` 由调用方保证，测试世界用 `HashMap` 自然返回 0。
