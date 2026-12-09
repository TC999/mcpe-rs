---
id: PORT-WORLD-023
title: 射线拾取：Level::clip 体素 DDA + Tile::clip AABB 线相交（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/hit_result.rs
  - crates/mc-world/tests/golden_clip.rs
  - tests/golden/collision/clip_ray.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-WORLD-023.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/level/Level.cpp
  - cpp/handheld/src/world/level/tile/Tile.cpp
  - cpp/handheld/src/world/phys/Vec3.h
  - cpp/handheld/src/world/phys/HitResult.h
depends_on: [PORT-WORLD-001, PORT-WORLD-007, PORT-WORLD-022]
equivalence: L0
estimate: 1.5d
---

# PORT-WORLD-023 · 射线拾取（Level::clip）

## 1. 目标

移植「可走可放」的命中判定链：**Level::clip**（体素 DDA 遍历，`Level.cpp:849-954`）→
**Tile::clip**（tile 局部坐标 AABB 线相交，`Tile.cpp:398-452`）→ `HitResult`（`HitResult.h`）。
这是方块破坏/放置与实体拾取的公共入口。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `Vec3::clipX/clipY/clipZ`（`Vec3.h:133-173`，含 1e-7 阈值） | ✅ |
| `Level::clip`：DDA 体素步进 + face 编号 + mayPick 过滤 + 200 次迭代上限 | ✅ |
| `Tile::clip` 默认实现：tile 局部坐标 6 面 clip + closest 选择 | ✅ |
| `containsX/Y/Z`（`Tile.cpp:704-717`） | ✅ |
| `HitResult`（TILE/ENTITY/NO_HIT 三态 + indirectHit 字段） | ✅（数据部分；distanceTo(Entity) 待实体卡） |
| 实体拾取（`HitResult(Entity*)` 分支） | ❌ 实体卡 |
| 各 Tile 的 clip 覆写（Door/Stair 等，`DoorTile.cpp:52`） | ❌ 后续卡（默认 AABB 语义已覆盖普通方块） |
| `isLockAttached` 类 tile 特殊形状 | ❌ |

## 3. 行为规格（Spec）

### 3.1 Vec3::clipX（`Vec3.h:133-145`）

    xd = b.x - x（同 yd/zd）
    if (xd*xd < 1e-7) return false        // ★ 平方阈值，非 |xd| < ε
    d = (xt - x) / xd;  if (d < 0 || d > 1) return false
    result = (x + xd*d, y + yd*d, z + zd*d)

### 3.2 Level::clip DDA（`Level.cpp:849-954`）

    NaN 检查（x != x）→ NO_HIT（源 @kludge 注释）
    xTile1 = floor(b)；xTile0 = floor(a)（b 是视线终点）
    循环 ≤200 次：
      到达终点格 → NO_HIT
      xClip/yClip/zClip：按步进方向取格边界（+1.0 或 +0.0），否则 999
      xDist = (xClip - a.x) / xd（999 项跳过）
      最近轴步进：face 4/5（x−/x+）… 注意 xTile1>xTile0 → face=4（源编号），
        且步进后 a.y += yd*xDist（非步进轴线性插值）
      face 5/1/3 时对应 tile 坐标回退（xTile0--）且 tPos 越过边界（tPos.x++）
      t = getTile；solidOnly 额外要求 tile 有 AABB；mayPick(data, liquid) 过滤
      命中 → tile->clip(...)（AABB 精化）；边界内（0..LEVEL_WIDTH）才返回

**易错点**：face 编号（0=DOWN 1=UP 2=NORTH 3=SOUTH 4=WEST 5=EAST）与步进方向的
配对关系（xTile1 > xTile0 时 face=4）；face 5/1/3 的 tile 坐标回退。

### 3.3 Tile::clip（`Tile.cpp:398-452`）

    坐标平移到 tile 局部（a/A - (xt,yt,zt)）
    6 面 clipX/Y/Z → contains 过滤 → 最近面（distanceToSqr）
    face 映射：xh0→4, xh1→5, yh0→0, yh1→1, zh0→2, zh1→3
    返回 HitResult(tile 坐标, face, 全局坐标)

## 4. 接口设计

    // mc-world::hit_result
    pub enum HitType { Tile, Entity, NoHit }
    pub struct HitResult {
        pub hit_type: HitType,
        pub x: i32, pub y: i32, pub z: i32, pub face: i32,
        pub pos: Vec3,
        pub indirect_hit: bool,
    }
    pub fn vec3_clip_x(a, b: &Vec3, xt: f32) -> Option<Vec3>;   // clipY/Z 同

    pub struct ClipLevel /* trait */ { get_tile, get_data, may_pick, tile_has_aabb, tile_shape }
    pub fn level_clip<L: ClipLevel>(level, a: Vec3, b: Vec3, liquid: bool, solid_only: bool) -> HitResult;
    pub fn tile_clip(shape: &FaceParams, xt, yt, zt, a: Vec3, b: Vec3) -> HitResult;

## 5. 验收标准

1. golden 对拍（`collision/clip_ray.json`）：斜穿/正交/起终点同格/NaN/超 200 迭代/
   solidOnly 过滤/liquid 过滤等 ≥30 用例，输出 HitResult 全字段逐位；
2. Tile::clip 用例：满格/半格/跨面穿越，face 编号与命中点逐位；
3. 变异测试：≥10 个注入缺陷（face 配对反、回退方向反、1e-7 改 |ε|、
   200 迭代改 100、containsY 用 x 判断等）全部捕获；
4. fmt / clippy / test / golden verify 全绿。

## 6. 风险与开放问题

- **RISK-1**：face 编号 4=West/5=East 与 Facing 的 WEST=4/EAST=5 恰好同值，
  但语义是「进入方向」——复刻时不做语义重命名，按源编号。
- **RISK-2**：`mayPick` 是 tile 属性（LiquidTile :39-41 `liquid && data==0`）；
  本卡以 trait 方法 `may_pick(tile_id, data, liquid)` 抽象。
- **OPEN-Q-1**：实体拾取分支与 distanceTo 待实体卡。