---
id: PORT-WORLD-016
title: 移植 AABB / Vec3 / HitResult 物理几何层（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-world/src/phys/mod.rs
  - crates/mc-world/src/phys/vec3.rs
  - crates/mc-world/src/phys/aabb.rs
  - crates/mc-world/src/phys/hit_result.rs
  - crates/mc-world/src/lib.rs
  - crates/mc-world/tests/golden_aabb.rs
  - cpp/tools/golden/golden_gen.cpp
  - tests/golden/aabb/**
  - tests/golden/manifest.json
  - docs/rewrite/tasks/PORT-WORLD-016.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/world/phys/AABB.h
  - cpp/handheld/src/world/phys/Vec3.h
  - cpp/handheld/src/world/phys/HitResult.h
  - cpp/handheld/src/world/phys/HitResult.cpp
  - cpp/handheld/src/world/entity/Entity.cpp
depends_on: [PORT-WORLD-015]
equivalence: L0
estimate: 1.5d
---

# PORT-WORLD-016 · AABB / Vec3 / HitResult 物理几何层

## 1. 目标

移植碰撞检测的**纯几何**部分：轴对齐包围盒（AABB）、三维向量（Vec3）、命中结果（HitResult）。

这三者不依赖 `Level` / `Entity` / `Tile`，因此可以对拍**真实 C++ 源码**
（`golden_gen.cpp` 直接 `#include "world/phys/AABB.h"`），等价性等级为 **L0（逐位）**——
比之前所有 Feature 的「逐行复刻」强一个档次。

## 2. 范围边界（重要）

**本卡只做几何层，不做 `Entity::move` 的整合。**

`Entity::move`（`Entity.cpp:150-339`）是碰撞求解的**调用方**，它依赖
`level->getCubes`（需要 `Level` + `Tile` 的碰撞箱表）、`isSneaking`、`footSize`、
`ySlideOffset` 等实体状态。这些尚未移植。

本卡交付 `clipXCollide` / `clipYCollide` / `clipZCollide` / `expand` / `cloneMove`
等**原语**，并在 `Entity::move` 移植后由上层按 `Entity.cpp:203-229` 的顺序
（**先 y，再 x，再 z**）组合使用。

## 3. 行为规格（Spec）

### 3.1 AABB（`AABB.h`）

| 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|
| A-1 默认构造 | - | `(0,0,0)-(1,1,1)` | L0 |
| A-2 `expand` | 各分量正/负/零 | 只朝**移动方向**扩张；`xa==0` 时该轴不动 | L0 |
| A-3 `grow`/`shrink` | 标量 | 双向对称扩张/收缩 | L0 |
| A-4 `cloneMove`/`move`/`copy`/`set` | 位移 | 整体平移 | L0 |
| A-5 `clipXCollide` | 三轴都重叠 + 6 种符号组合 | 只在与 `c` 重叠时才夹取 | L0 |
| A-6 `clipYCollide` | 同上 | 同上 | L0 |
| A-7 `clipZCollide` | 同上 | 同上 | L0 |
| A-8 `intersects` | 相接/重叠/分离 | **相接（共面）算不相交**（`<=`/`>=`） | L0 |
| A-9 `intersectsInner` | 相接/重叠/分离 | **相接算相交**（`<`/`>`） | L0 |
| A-10 `intersects`(6 参) | 同上 | 同 A-8 | L0 |
| A-11 `contains(Vec3)` | 边界/内部/外部 | 边界算**不含**（`<`/`>`） | L0 |
| A-12 `getSize` | - | `(dx+dy+dz)/3.0f` | L0 |
| A-13 `clip` | 射线 6 个面 / 擦边 / 无交 | 返回最近交点与面对号 | L0 |

### 3.2 Vec3（`Vec3.h`）

| 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|
| V-1 构造器归一化 | 分量 `-0.0f` | 存为 `+0.0f` | L0 |
| V-2 `set` 不归一化 | 分量 `-0.0f` | **保留** `-0.0f`（与构造器不一致） | L0 |
| V-3 `normalized` | `dist < 0.0001` | 返回零向量 | L0 |
| V-4 `dot`/`cross`/`add`/`sub`/`negate` | - | 逐分量 | L0 |
| V-5 `distanceTo`/`distanceToSqr`/`length` | - | `sqrt` 走全局 `::sqrt(double)` | L0 |
| V-6 `lerp` | `a` ∈ [0,1] | `x + (v.x-x)*a` | L0 |
| V-7 `xRot`/`yRot`/`zRot` | 角度 | 全局 `::cos/::sin(double)` | L0 |
| V-8 `fromPolarXY` | 角度/半径 | `(r·cos, r·sin, 0)` | L0 |
| V-9 `clipX`/`clipY`/`clipZ` | 平行/越界/命中 | `d ∉ [0,1]` 或分量平方 `< 1e-7` 返回 false | L0 |

### 3.3 HitResult（`HitResult.h`）

| 用例 | 输入 | 期望 | 等级 |
|---|---|---|---|
| H-1 默认构造 | - | `type = NO_HIT`，`indirectHit = false` | L0 |
| H-2 TILE 构造 | 六参数 | 字段直赋 | L0 |
| H-3 `isHit` | - | `type != NO_HIT` | L0 |

## 4. 源行为笔记（易错点）

### 4.1 `intersects` 与 `intersectsInner` 的边界语义**相反**

```cpp
bool intersects(const AABB& c) const {        // AABB.h:115
    if (c.x1 <= x0 || c.x0 >= x1) return false;   // 相接 = 不相交
    ...
}
bool intersectsInner(const AABB& c) const {   // AABB.h:122
    if (c.x1 < x0 || c.x0 > x1) return false;     // 相接 = 相交
    ...
}
```

### 4.2 `contains` 的边界也**不含**

```cpp
bool contains(const Vec3& p) const {          // AABB.h:146
    if (p.x <= x0 || p.x >= x1) return false;   // 边界点不算在内部
    ...
}
```

### 4.3 `Vec3` 构造器归一化 `-0.0f`，`set` 不归一化

```cpp
Vec3(float x, float y, float z) {              // Vec3.h:19-26
    if (x == -0.0f) x = 0.0f;                  // 注意：-0.0f == 0.0f 为真，
    ...                                        // 所以这里实际是「所有 0 都归为 +0」
}
Vec3* set(float x, float y, float z) {         // Vec3.h:28-33
    this->x = x;                               // 不归一化
    ...
}
```

**注意**：`x == -0.0f` 在 IEEE-754 下与 `x == 0.0f` 等价（`+0.0 == -0.0` 为真），
所以这个判断对 `+0.0f` 也成立——结果是把所有零都变成 `+0.0f`。Rust 侧必须同样处理。

### 4.4 `expand` 对零位移不扩张

```cpp
if (xa < 0) _x0 += xa;
if (xa > 0) _x1 += xa;      // xa == 0 时两分支都不走
```

### 4.5 `clip` 的 `face` 编码

```
0 = y0（下）  1 = y1（上）
2 = z0（-z）  3 = z1（+z）
4 = x0（-x）  5 = x1（+x）
```

且 `face` 判定用的是**指针相等**，若多个面交点距离完全相同，**后面的覆盖前面的**
（`if (closest == &xh0) face = 4;` 依次执行，最后一个匹配的生效）。

### 4.6 `Vec3` 的 `sqrt`/`sin`/`cos` 都是全局 double 版

`Vec3.h` 只 `#include <cmath>`，无 `using namespace Mth`。所有三角函数与开方
走 `::sqrt(double)` / `::sin(double)` / `::cos(double)`，结果截断回 `float`。
与 `Mth::sin` 的查表实现**不同**（见 PORT-WORLD-009 / 014）。

## 5. 映射设计

- `phys::Vec3`：`#[derive(Clone, Copy, PartialEq)] struct Vec3 { x: f32, y: f32, z: f32 }`
- `phys::AABB`：字段 `x0,y0,z0,x1,y1,z1`，方法用 `self` 返回新值（源返回 `AABB` 值或 `AABB*`，
  对外可观测行为相同；`move`/`set` 为 `&mut self`）
- `phys::HitResult`：`type`/`x`/`y`/`z`/`f`/`pos`/`indirect_hit`；
  源里 `entity` 是指针，Rust 侧用 `Option<EntityId>` 占位（本卡不用）
- unsafe：**无**

## 6. 差异记录（Deviations）

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| D-1 `HitResult` 默认构造 | `x/y/z/f/pos` **未初始化**（UB） | 全部置 0，`f = -1` | 避免 UB；`NO_HIT` 路径下这些字段在源中也不被读取。对拍只比 `type` |
| D-2 `HitResult::entity` | `Entity*` | 本卡不提供 | 实体模块未移植 |
| D-3 `AABB::move`/`set` 返回值 | 返回 `AABB*` / `void` | `&mut self` | 链式调用在源中未被使用（`Entity.cpp:206` 忽略返回值） |

## 7. 验收标准（Acceptance）

- [x] `golden_gen.cpp` 直接 `#include` 真实 `AABB.h` / `Vec3.h`（**非**逐行复刻）
- [x] 全部方法在数十组输入下逐位一致（`f32::to_bits` 相等）
- [x] 边界语义（相接/共面/端点）单独成组
- [x] `cargo fmt --check` / `clippy -D warnings` / `cargo test` 全绿
- [x] 无新增 unsafe

## 8. 证据

```bash
cmake --build build/golden
./build/golden/golden-gen.exe --out tests/golden
cargo test -p mc-world
python tools/golden/verify.py
```

### 8.1 实测结果（2026-12-07）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0，0 warning |
| `cargo test --workspace` | 全绿（golden_aabb 11 个测试） |
| `python tools/golden/verify.py` | `OK（files=24, inputs=1, generator=golden@PORT-WORLD-016）` |

**对拍方式**：`golden_gen.cpp` 直接 `#include "world/phys/AABB.h"` 等**真实源码**，
不是逐行复刻。三份 golden：

| 文件 | 内容 | 规模 |
|---|---|---|
| `aabb/cases.json` | `predicates`（8×8 盒对）+ `ops`（8×9 位移） | 64 + 72 |
| `aabb/collide.json` | `clip`（13 组射线）+ `collide`（29 组夹取） | 13 + 29 |
| `aabb/vec3.json` | 13 个向量 × 17 项运算 | 13 |

**比较方式**：`f32::to_bits` 十六进制逐位比较（能发现 `-0.0` 与 `+0.0` 的差异，
而 `==` 发现不了）。

### 8.2 变异测试（04 §9 反作弊）

`build/mutate_phys.py`（临时脚本，不入库）注入 18 个缺陷，**17 个被捕获**：

| 注入的缺陷 | 是否被捕获 |
|---|---|
| `intersects` 相接算相交 | ✅ |
| `intersects_inner` 相接算不相交 | ✅ |
| `contains` 边界算内部 | ✅ |
| `expand` 零位移也扩张 | ❌ **等价变异** |
| `clipXCollide` 漏 z 重叠检查 | ✅ |
| `clipYCollide` 比较方向反 | ✅ |
| `clipZCollide` 负向公式错 | ✅ |
| `getSize` 除数 3→2 | ✅ |
| `clip` 漏 `contains_x` 校验 | ✅ |
| 构造器不归一化 `-0.0` | ✅ |
| `normalized` 阈值 1e-4→1e-3 | ✅ |
| `cross` 分量符号错 | ✅ |
| `clipX` 上界 `>`→`>=` | ✅ |
| `xRot` 符号错 | ✅ |
| `lerp` 公式错 | ✅ |
| `fromPolarXY` 交换 cos/sin | ✅ |
| `negate` 少取负一轴 | ✅ |
| `distanceTo` 不 sqrt | ✅ |

**唯一未捕获项是等价变异**：`xa == 0` 时 `if (xa <= 0) x0 += xa;` 执行的是
`x0 += 0.0`，结果与不执行完全相同；`xa >= 0` 分支同理。数学上不可区分。

**初版漏网的 6 项全部是「用例不足」而非「测试无效」**，补用例后逐一捕获：

| 漏网项 | 补的用例 |
|---|---|
| `clipXCollide` 漏 z 检查 | c 在 x 方向可夹取但 z 完全不重叠的 2 组 |
| `clipYCollide` 方向反 | y 轴 max 比位移大/小的 4 组 |
| `clipZCollide` 公式错 | z 轴 max 比位移大/小的 4 组 |
| `normalized` 阈值错 | 长度落在 `[1e-4, 1e-3)` 的 3 个向量 |
| `negate` 少取负一轴 | 补 `vec3_negate_in_place_keeps_negative_zero` 单测（源中 `negate()` 无调用点） |
| `clip` 漏 `contains_x` | 13 组射线，含穿面时交点越界的 5 组 |

### 8.3 两个工程教训

**教训 1**：变异脚本的 `replace(old, new, 1)` 只替换**第一处**。初版
`if c.x1 <= self.x0 || c.x0 >= self.x1 {` 在 `aabb.rs` 出现 3 次（三个 `clip*Collide`），
脚本改的是 `clip_x_collide` 却报告「`clipYCollide` 未捕获」。必须用**函数级唯一上下文**
作锚点，或断言锚点只出现一次。

**教训 2**：手写 JSON 逗号极易出错。初版三个生成器都出现「最后一行多逗号」和
「整段无逗号」，`verify.py` 立刻报 `非法 JSON`。改为「收集到 `vector<string>` +
按下标决定是否加逗号」后一次通过。

## 9. 风险与开放问题

- **RISK-1**：`-0.0f` 在 `f32::to_bits` 下与 `+0.0f` **不同**（`0x80000000` vs `0x00000000`），
  但 `==` 判定相同。对拍必须用位比较才能发现「归一化漏做」。
- **RISK-2**：`Entity::move` 的「先 y 后 x 后 z」顺序（`Entity.cpp:203-229`）不在本卡范围，
  但后续移植时必须遵守，否则落地与贴墙行为会错。
- **OPEN-Q-1**：`AABB::clip` 的 `face` 在多面等距时依赖指针比较顺序，
  Rust 侧必须复刻「后者覆盖前者」的赋值顺序，不能用 `min_by`。
