---
id: PORT-WORLD-022
title: 移植 Entity::move 碰撞求解（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/entity_move.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_entity_move.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/entity/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-022.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/entity/Entity.cpp
  - cpp/handheld/src/world/entity/Entity.h
  - cpp/handheld/src/world/level/Level.cpp
depends_on: [PORT-WORLD-021]
equivalence: L0
estimate: 2.5d
---

# PORT-WORLD-022 · `Entity::move` 碰撞求解

## 1. 目标

移植实体的**碰撞求解**：给定位移 `(xa, ya, za)`，在体素碰撞箱集合中逐轴求解，
最终更新 `bb`（包围盒）与 `x/y/z`。

这是 M2 几何层的**收口**：`getCubes`（017~019）+ `clipX/Y/ZCollide`（016）
在此被组合成完整运动。

## 2. 范围边界（严格）

| 项 | 本卡 | 理由 |
|---|---|---|
| 逐轴碰撞求解（y → x → z） | ✅ | 纯几何 |
| `isSneaking` 的 0.05 步长搜索 | ✅ | 纯几何（依赖 `getCubes`） |
| `footSize` 台阶抬升（`ySlideOffset`） | ✅ | 纯几何 |
| `slide` 开关 | ✅ | 纯几何 |
| `noPhysics` 直通 | ✅ | 纯几何 |
| `isStuckInWeb` 位移衰减 | ✅ | 纯几何 |
| `onGround`/`horizontalCollision` 等标志 | ✅ | 由几何推导 |
| `checkFallDamage` | ❌ | 副作用（伤害） |
| `playStepSound` / `walkDist` | ❌ | 副作用（音频） |
| `entityInside`（火/仙人掌/水） | ❌ | 依赖 `Tile::entityInside` 表 |
| `burn` / `onFire` / `isInWater` | ❌ | 依赖流体状态机 |
| `TIMER_PUSH/POP` | ❌ | 性能统计 |

**副作用剥离**：本卡输出一个 `MoveResult` 结构，包含所有几何结果字段
（`bb`、`x/y/z`、`onGround`、`horizontal_collision`、`vertical_collision`、
`collision`、`y_slide_offset`、`xa/ya/za` 终值）。调用方（未来的实体模块）
自行处理副作用。

## 3. 行为规格（Spec）

### 3.1 输入状态

```rust
pub struct EntityState {
    pub bb: AABB,
    pub x: f32, pub y: f32, pub z: f32,
    pub height_offset: f32,   // 默认 0.0
    pub y_slide_offset: f32,  // 默认 0.0
    pub foot_size: f32,       // 默认 0.0
    pub slide: bool,          // 默认 true
    pub no_physics: bool,     // 默认 false
    pub is_stuck_in_web: bool,// 默认 false
    pub on_ground: bool,      // 默认 false
}
```

### 3.2 主流程（`Entity.cpp:137-359`）

```cpp
// (A) noPhysics 直通
if (noPhysics) {
    bb.move(xa, ya, za);
    x = (bb.x0 + bb.x1) / 2.0f;
    y = bb.y0 + heightOffset - ySlideOffset;
    z = (bb.z0 + bb.z1) / 2.0f;
    return;
}

float xo = x, zo = z;

// (B) 蛛网衰减
if (isStuckInWeb) {
    isStuckInWeb = false;
    xa *= .25f;  ya *= .05f;  za *= .25f;
    xd = yd = zd = .0f;
}

float xaOrg = xa, yaOrg = ya, zaOrg = za;
AABB bbOrg = bb;

// (C) 潜行：逐步缩小水平位移直到脚下无支撑
bool sneaking = onGround && isSneaking();
if (sneaking) {
    float d = 0.05f;
    while (xa != 0 && level->getCubes(this, bb.cloneMove(xa, -1.0, 0)).empty()) {
        if (xa < d && xa >= -d) xa = 0;
        else if (xa > 0) xa -= d;
        else xa += d;
        xaOrg = xa;
    }
    // za 同理；然后 xa 与 za 同时非零的联合循环
}

// (D) 取碰撞箱
std::vector<AABB>& aABBs = level->getCubes(this, bb.expand(xa, ya, za));

// (E) 先 y
for (...) ya = aABBs[i].clipYCollide(bb, ya);
bb.move(0, ya, 0);
if (!slide && yaOrg != ya) { xa = ya = za = 0; }

bool og = onGround || (yaOrg != ya && yaOrg < 0);

// (F) 再 x
for (...) xa = aABBs[i].clipXCollide(bb, xa);
bb.move(xa, 0, 0);
if (!slide && xaOrg != xa) { xa = ya = za = 0; }

// (G) 再 z
for (...) za = aABBs[i].clipZCollide(bb, za);
bb.move(0, 0, za);
if (!slide && zaOrg != za) { xa = ya = za = 0; }

// (H) 台阶抬升
if (footSize > 0 && og && (ySlideOffset < 0.05f) && ((xaOrg != xa) || (zaOrg != za))) {
    float xaN = xa, yaN = ya, zaN = za;
    xa = xaOrg;  ya = footSize;  za = zaOrg;
    AABB normal = bb;
    bb.set(bbOrg);
    aABBs = level->getCubes(this, bb.expand(xa, ya, za));

    // 重复 (E)(F)(G)
    ...
    if (xaN * xaN + zaN * zaN >= xa * xa + za * za) {
        xa = xaN; ya = yaN; za = zaN; bb.set(normal);
    } else {
        ySlideOffset += 0.5f;
    }
}

// (I) 收尾
x = (bb.x0 + bb.x1) / 2.0f;
y = bb.y0 + heightOffset - ySlideOffset;
z = (bb.z0 + bb.z1) / 2.0f;

horizontalCollision = (xaOrg != xa) || (zaOrg != za);
verticalCollision = (yaOrg != ya);
onGround = yaOrg != ya && yaOrg < 0;
collision = horizontalCollision || verticalCollision;

if (xaOrg != xa) xd = 0;
if (yaOrg != ya) yd = 0;
if (zaOrg != za) zd = 0;

ySlideOffset *= 0.4f;   // ← 注意在 (H) 之后
```

## 4. 六个易错点

1. **顺序必须是 y → x → z**（`Entity.cpp:203-229` 注释明写 "LAND FIRST, then x and z"）。
   先 y 是为了让实体先落到地面再水平移动，避免「贴墙悬空」。
2. **`aABBs` 只取一次**（`bb.expand(xa, ya, za)` 的原始位移），
   后续 x/z 求解**不重新取**。只有台阶抬升分支才重取。
3. **`og` 用原始 `onGround`**：`og = onGround || (yaOrg != ya && yaOrg < 0)`，
   是「原本在地面」或「本次向下被挡住」。
4. **`ySlideOffset *= 0.4f` 在最后**，不在台阶分支内。
   台阶分支内是 `ySlideOffset += 0.5f`。
5. **台阶分支的比较方向**：`xaN²+zaN² >= xa²+za²` 时**回退**（用原位移），
   否则**接受**抬升结果并 `ySlideOffset += 0.5f`。即「抬升后水平进展更少就回退」。
6. **潜行的三个 while 循环**：先独立处理 xa、za，再处理「两者都非零」的联合情形。
   且每轮都更新 `xaOrg`/`zaOrg`（因为这是「实际尝试的位移」）。

## 5. 映射设计

- 新增 `crates/mc-world/src/entity_move.rs`
- `pub struct EntityState` / `pub struct MoveResult`
- `pub trait MoveLevel: CollisionLevel`（`get_cubes` 由 `collision` 模块提供）
- `pub fn entity_move(level, state: &mut EntityState, xa, ya, za, is_sneaking) -> MoveResult`
- 复用 `phys::{AABB, Vec3}` 与 `collision::get_cubes`
- unsafe：**无**

## 6. 验收标准（Acceptance）

- [x] 与源逐位一致（bb / x / y / z / 三个碰撞标志 / ySlideOffset）
- [x] y → x → z 顺序被独立用例覆盖（换顺序会得到不同结果）
- [x] `slide=false` 的三个「归零」分支各有用例
- [x] 台阶抬升的两条路径（回退 / 接受）各有用例
- [x] `noPhysics` 直通
- [x] 蛛网衰减
- [x] 潜行三循环
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 7. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 副作用 | 直接改 `onFire`/`fallDistance`/播放音效 | 只返回几何结果 | 见 §2；副作用由调用方处理 |
| D-2 `xd/yd/zd` | 就地清零 | 返回「是否清零」标志 | 同上，速度状态由调用方持有 |
| D-3 `TIMER_*` | 计时 | 省略 | 性能统计 |
| D-4 `aABBs` 引用 | `std::vector<AABB>&`（`Level` 成员，可复用） | `Vec<AABB>` | 值语义，避免共享可变状态 |

## 8. 风险与开放问题

- **RISK-1**：y → x → z 的顺序是**行为关键**。任何「优化」成 x → y → z 都会让
  实体在贴墙时悬空或穿墙。已列为验收项。
- **RISK-2**：`aABBs` 只取一次是**性能优化也是行为约束**。若在 x/z 之间重取，
  碰撞箱集合会因 `bb` 变化而不同，结果不一致。
- **RISK-3**：台阶分支的 `>= ` 比较方向。写成 `>` 会在恰好相等时行为不同。
- **RISK-4**：`ySlideOffset *= 0.4f` 的位置。若放在台阶分支内，非台阶情形不衰减。
- **OPEN-Q-1**：`isSneaking()` 在源中是虚函数（`Entity.h:87` 返回 false，
  `Mob.h:57`/`LocalPlayer.h:49` 覆写）。本卡把它作为**参数**传入，
  避免依赖实体继承体系。
