---
id: PORT-WORLD-020
title: 移植 Tile::clip 射线拾取（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/collision.rs
  - crates/mc-world/tests/golden_tile_clip.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/collision/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-020.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/tile/Tile.cpp
  - cpp/handheld/src/world/level/tile/Tile.h
  - cpp/handheld/src/world/phys/AABB.h
  - cpp/handheld/src/world/phys/Vec3.h
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-WORLD-019]
equivalence: L0
estimate: 1.5d
---

# PORT-WORLD-020 · `Tile::clip` 射线拾取

## 1. 目标

移植方块的**射线拾取**（raycast），即「玩家视线指向哪个方块、哪个面」。

这是渲染/交互侧逻辑，与碰撞求解（`getCubes`）是**两条独立路径**：
- `getCubes` 回答「实体能走到哪里」（AABB vs AABB）
- `clip` 回答「视线打在哪个面」（线段 vs AABB）

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `Tile::clip`（`Tile.cpp:398-452`） | ✅ |
| `Tile::containsX/Y/Z`（`Tile.cpp:704-717`） | ✅ |
| `Tile::getTileAABB`（`Tile.cpp:720-722`） | ✅ |
| `Vec3::clipX/Y/Z` | ✅ 已由 PORT-WORLD-016 完成 |
| `StairTile::clip`（8 次 clip + DEAD_SPACES） | ✅ 一并做（依赖已就绪） |
| `Level::clip`（体素遍历找最近命中） | ❌ **PORT-WORLD-021** |
| `Entity::move` 整合 | ❌ PORT-WORLD-022 |

## 3. 行为规格（Spec）

### 3.1 `Tile::clip`（`Tile.cpp:398-452`）

```cpp
HitResult Tile::clip(Level* level, int xt, int yt, int zt, const Vec3& A, const Vec3& B) {
    updateShape(level, xt, yt, zt);          // ← 设置 xx0..zz1

    Vec3 sub((float)xt, (float)yt, (float)zt);
    Vec3 a = A - sub;                         // 平移到方块局部坐标
    Vec3 b = B - sub;

    // 6 个面求交
    bool bxh0 = a.clipX(b, xx0, xh0);  bool bxh1 = a.clipX(b, xx1, xh1);
    bool byh0 = a.clipY(b, yy0, yh0);  bool byh1 = a.clipY(b, yy1, yh1);
    bool bzh0 = a.clipZ(b, zz0, zh0);  bool bzh1 = a.clipZ(b, zz1, zh1);

    // 每个交点必须落在该面的矩形内
    if (!bxh0 || !containsX(xh0)) bxh0 = false;
    ... 共 6 行 ...

    // 取离起点最近者
    Vec3* closest = NULL;
    if (bxh0 && (closest == NULL || a.distanceToSqr(xh0) < a.distanceToSqr(*closest))) closest = &xh0;
    ... 共 6 行 ...

    if (closest == NULL) return HitResult();   // NO_HIT

    int face = -1;
    if (closest == &xh0) face = 4;
    ... 共 6 行 ...                            // 后者覆盖前者

    return HitResult(xt, yt, zt, face, closest->add((float)xt, (float)yt, (float)zt));
}
```

**五个易错点**：

1. **坐标平移**：`a = A - (xt,yt,zt)`，求交在**方块局部坐标** [0,1] 内做，
   最后再 `+ (xt,yt,zt)` 还原。若不平移，`xx0..zz1`（值域 0..1）与绝对坐标无法比较。
2. **`containsX` 判的是 y/z，不是 x**（`Tile.cpp:704-707`）：
   ```cpp
   bool containsX(const Vec3& v) { return v.y >= yy0 && v.y <= yy1 && v.z >= zz0 && v.z <= zz1; }
   ```
   因为 `clipX` 求出的点**必然**在 x = xx0 或 xx1 平面上，只需检查另外两轴。
3. **`face` 的赋值顺序**：`if (closest == &xh0) face = 4;` 依次执行，
   **后面的覆盖前面的**。多面等距时最后的 `zh1`（face=3）胜出。
   这与 `AABB::clip`（PORT-WORLD-016）完全一致。
4. **`HitResult` 的 x/y/z 是方块坐标**，不是交点坐标。
5. **`updateShape` 默认空实现**（`Tile.h:251`），即默认形状就是构造器设的
   `(0,0,0)-(1,1,1)`。子类覆写会改形状。

### 3.2 `StairTile::clip`（`StairTile.cpp:198-237`）

```cpp
HitResult StairTile::clip(Level* level, int xt, int yt, int zt, const Vec3& a, const Vec3& b) {
    HitResult results[8];
    int data = level->getData(xt, yt, zt);
    int dir = data & 0x3;
    bool upsideDown = (data & UPSIDEDOWN_BIT) == UPSIDEDOWN_BIT;
    const int* deadSpaces = (const int*)&DEAD_SPACES[dir + (upsideDown ? 4 : 0)];

    isClipping = true;
    for (int i = 0; i < 8; i++) {
        clipStep = i;
        results[i] = super::clip(level, xt, yt, zt, a, b);   // 8 个子格
    }
    isClipping = false;

    results[deadSpaces[0]] = HitResult();   // 死区清零
    results[deadSpaces[1]] = HitResult();

    HitResult* closest = NULL;
    double closestDist = 0;
    for (int r = 0; r < 8; r++) {
        if (results[r].isHit()) {
            double dist = results[r].pos.distanceToSqr(b);
            if (dist > closestDist) { closest = &results[r]; closestDist = dist; }
        }
    }
    if (closest == NULL) return HitResult();
    return *closest;
}
```

**注意：取的是距离 `b`（线段终点）最远的命中点**，即离玩家最近的那个。
若全部等距（closestDist 初值 0），第一个命中的会保留——因为 `>` 而非 `>=`。

`DEAD_SPACES`（`StairTile.cpp:7-10`）：
```cpp
const int DEAD_SPACES[8][2] = {
    {2, 6}, {3, 7}, {2, 3}, {6, 7},
    {0, 4}, {1, 5}, {0, 1}, {4, 5}
};
```

**子格编号**（`StairTile::updateShape` 在 `isClipping` 时用 `clipStep`）：
```cpp
setShape(0.5f*(clipStep%2), 0.5f*(clipStep/2%2), 0.5f*(clipStep/4%2),
         0.5f+0.5f*(clipStep%2), 0.5f+0.5f*(clipStep/2%2), 0.5f+0.5f*(clipStep/4%2));
```
即 bit0 = x 半格、bit1 = y 半格、bit2 = z 半格。

## 4. 映射设计

- `collision::tile_clip(shape: &AABB, xt, yt, zt, a: &Vec3, b: &Vec3) -> HitResult`
  - `shape` 是**方块局部形状**（`xx0..zz1`），由调用方按 id/data 算出
- `collision::stair_clip(level, xt, yt, zt, a, b) -> HitResult`
- 复用 `phys::{Vec3, AABB, HitResult}`
- unsafe：**无**

## 5. 验收标准（Acceptance）

- [x] `tile_clip` 与真实 `Tile::clip` 逐位一致（6 面 × 各种射线方向）
- [x] 多面等距时 `face` 的覆盖顺序正确
- [x] `containsX/Y/Z` 的越界否决路径被覆盖
- [x] `stair_clip` 的 8 子格 + DEAD_SPACES 与源一致
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 `updateShape` 状态 | 写全局 `xx0..zz1` | 形状作为参数传入 | 值语义消除状态泄漏，可观测行为相同 |
| D-2 `StairTile::isClipping` | 全局标志 + `clipStep` 循环变量 | 循环内直接算子格形状 | 同上 |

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
| `cargo test --workspace` | 全绿（golden_tile_clip 7 个） |
| `python tools/golden/verify.py` | `OK（files=28, inputs=1, generator=golden@PORT-WORLD-020）` |

**对拍规模**：

| 类别 | 规模 | 覆盖 |
|---|---|---|
| `Tile::clip` | 7 形状 × 23 射线 × 3 坐标 = **483 组** | face 0..5 全覆盖 + 102 组未命中 |
| `StairTile::clip` | 8 data × 23 射线 = **184 组** | 8 子格 + 死区 |

face 分布：`{4:117, 5:81, 0:81, 1:27, 2:45, 3:30, -1:102}`——六个面均被覆盖。

### 7.2 变异测试（04 §9 反作弊）

`build/mutate_clip.py`（临时脚本，不入库）注入 13 个缺陷，**13 个全部被捕获**：

| 注入的缺陷 | 是否被捕获 |
|---|---|
| `containsX` 误判 x 轴（写成 v.x） | ✅ |
| `containsY` 误判 y 轴 | ✅ |
| `containsZ` 边界用开区间 | ✅ |
| `clip` 不做坐标平移 | ✅ |
| `clip` 最近点比较用 `<=` | ✅ |
| `clip` face 0/4 互换 | ✅ |
| `clip` 交点不还原世界坐标 | ✅ |
| `clip` 漏 `bxh0` 校验 | ✅ |
| `stair` 死区不清零 | ✅ |
| `stair` 取最近而非最远 | ✅ |
| `stair` 子格 bit1/bit2 互换 | ✅ |
| `stair` UPSIDEDOWN 死区表偏移反了 | ✅ |
| `stair` 子格偏移写错 | ✅ |

**首次做到 100% 捕获率**。关键是脚本加了锚点唯一性断言：

```python
cnt = original.count(old)
if cnt != 1:
    results.append((name, f'ANCHOR-COUNT={cnt}'))
    continue
```

此前（PORT-WORLD-016 / 019）两次都因为 `replace(old, new, 1)` 只改第一处而误报「未捕获」。
加上这个断言后，锚点不唯一会**显式报告**而不是静默改错位置。

### 7.3 三个关键发现

**1. `containsX` 判的是 y/z，不是 x**

```cpp
bool containsX(const Vec3& v) { return v.y >= yy0 && v.y <= yy1 && v.z >= zz0 && v.z <= zz1; }
```

因为 `clipX` 求出的点**必然**落在 x = xx0 或 xx1 平面上，只需检查另外两轴。
名字极具误导性——写成 `v.x >= xx0 && v.x <= xx1` 会让「穿面但越界」的射线被误接受。
已由变异捕获，并有专门的单测 `tile_clip_rejects_out_of_face_intersections`。

**2. 多面等距时取「第一个」而非「最后一个」**

我最初写测试时断言「对角穿过 → zh1(face=3) 胜出」，**测试失败**。
重新读源后修正：

```cpp
if (bxh0 && (closest == NULL || a.distanceToSqr(xh0) < a.distanceToSqr(*closest))) closest = &xh0;
```

`closest` 初值 NULL ⇒ 第一个候选 xh0 直接入选；后续用**严格 `<`** 才替换，
等距**不替换** ⇒ 对角等距时 xh0(face=4) 保留。

需要区分两件事：
- 「最近点」的选取用 `<`（等距取先者）
- 「face」的赋值 `if (closest == &xh0) face = 4;` 是后者覆盖前者，但只有一个下标能匹配

**3. `StairTile::clip` 取离 `b` 最远**

```cpp
double dist = result.pos.distanceToSqr(b);
if (dist > closestDist) { closest = &result; closestDist = dist; }
```

与 `Tile::clip`（取离 `a` 最近）**方向相反**。因为射线从玩家出发指向终点 b，
离 b 最远 = 离玩家最近。写成 `dist < closestDist` 会选中墙背面。

## 8. 风险与开放问题

- **RISK-1**：`containsX` 判的是 **y/z 而非 x**，名字极具误导性。
  写成 `v.x >= xx0 && v.x <= xx1` 会让「穿面但越界」的射线被误接受。
- **RISK-2**：`StairTile::clip` 取的是「离 `b` 最远」的命中，不是最近。
  这与 `Tile::clip`（取离 `a` 最近）**方向相反**，容易写反。
- **RISK-3**：`closestDist` 初值为 0 且比较用 `>`，故所有命中点距离 `b` 都为 0 时
  返回第一个——但 `distanceToSqr(b) == 0` 只在射线终点恰在交点上时发生。
- **OPEN-Q-1**：`Level::clip` 的体素遍历（`Level.cpp:849-960`）不在本卡，
  它负责在多格之间选最近命中，留 PORT-WORLD-021。
