---
id: PORT-RENDER-012
title: 视锥剔除与区块排序：Frustum + DistanceChunkSorter（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/frustum.rs
  - crates/mc-render/tests/golden_frustum.rs
  - tests/golden/render/frustum.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-RENDER-012.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/culling/Frustum.h
  - cpp/handheld/src/client/renderer/culling/FrustumData.h
  - cpp/handheld/src/client/renderer/culling/FrustumCuller.h
  - cpp/handheld/src/client/renderer/culling/Culler.h
  - cpp/handheld/src/client/renderer/culling/AllowAllCuller.h
  - cpp/handheld/src/client/renderer/DistanceChunkSorter.h
  - cpp/handheld/src/client/renderer/Chunk.cpp
depends_on: [PORT-RENDER-002, PORT-WORLD-022]
equivalence: L0
estimate: 1.5d
---

# PORT-RENDER-012 · 视锥剔除与区块排序

## 1. 目标

移植渲染循环的可见性判定：**Frustum**（proj×modl → 6 平面提取 + normalize +
点/球/立方体四种判定，`FrustumData.h:33-95`、`Frustum.h:68-160`）与
**DistanceChunkSorter**（`DistanceChunkSorter.h:18-24`：distanceToSqr + 32 格外
y<64 的 ×10 加权）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `calculateFrustum`：clip = modl×proj 矩阵乘 + 6 平面提取 + normalize（invSqrt） | ✅ |
| `pointInFrustum / sphereInFrustum / cubeInFrustum / cubeFullyInFrustum` | ✅ |
| `FrustumCuller`（prepare 偏移 + isVisible）与 `AllowAllCuller` | ✅ |
| `DistanceChunkSorter`（含 ×10 加权） | ✅ |
| `glGetFloatv` 的 GL 状态读取（proj/modl 来源） | ❌ 由调用方传入（Rust 无 GL 状态） |
| 遮挡查询（occlusion query，`LevelRenderer.cpp:337-408`） | ❌ 后续卡 |

## 3. 行为规格（Spec）

### 3.1 平面提取（`Frustum.h:81-159`）

    clip[16] = modl(4×4 行序) × proj(4×4 行序) 的 16 项组合乘
    RIGHT/LEFT/BOTTOM/TOP/BACK/FRONT = clip 第 3 行 ± 第 0/1/2 行
    normalize：invMagnitude = Mth::invSqrt(A²+B²+C²)，四分量同乘

**易错点**：normalize 用 `Mth::invSqrt`（Quake 魔数 0x5f3759df + **一次**牛顿迭代，
PORT-CORE-002 已对拍）；源 `m_Frustum[16][16]` 声明过大（应 [6][4]）但仅用 [6][4] 区域——行为无差。

### 3.2 四种判定（`FrustumData.h:33-95`）

    pointInFrustum：6 平面全 > 0
    sphereInFrustum：6 平面 > -radius
    cubeInFrustum：逐平面 8 顶点全 ≤ 0 → 剔除（任一顶点 > 0 即 continue 下一平面）
    cubeFullyInFrustum：逐平面 8 顶点全 > 0，任一不满足 → false

**易错点**：`cubeInFrustum` 与 `cubeFullyInFrustum` 的比较方向相反
（前者「全 ≤0 才剔除」后者「全 >0 才保留」），写反即剔除逻辑全错。
另：源参数命名 x1/y1/z1/x2/y2/z2 实为 min/max（语义与命名不符，按调用序复刻）。

### 3.3 排序器（`DistanceChunkSorter.h:18-24`）

    d0 = c0->distanceToSqr(player)（源 Chunk.cpp:187-193，与 M2 几何层同源）
    if (d0 > 32*32 && c0->y < 64) d0 *= 10.0f;   // y 为区块原点 y
    return d0 < d1;

## 4. 接口设计

    pub struct Frustum { pub planes: [[f32; 4]; 6] }   // [side][A,B,C,D]
    impl Frustum {
        pub fn calculate(proj: &[f32; 16], modl: &[f32; 16]) -> Frustum;
        pub fn point_in(&self, x, y, z) -> bool;
        pub fn sphere_in(&self, x, y, z, radius) -> bool;
        pub fn cube_in(&self, x0, y0, z0, x1, y1, z1) -> bool;
        pub fn cube_fully_in(&self, x0, y0, z0, x1, y1, z1) -> bool;
    }
    pub struct FrustumCuller { /* prepare 偏移 */ }
    pub fn distance_chunk_sort( /* chunks + player pos */ ) -> 顺序;

## 5. 验收标准

1. golden 对拍：6 组 proj/modl（含单位阵/正交/透视）× 平面值逐位 + 判定结果表
   （点/球/立方体边界采样，含恰在平面上的 0 值边界）；
2. 变异测试：≥8 个注入缺陷（比较方向反、invSqrt→1/sqrt、×10 加权漏、y 阈值 64→0）全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 风险与开放问题

- **RISK-1**：`Mth::invSqrt` 的 Quake 魔数路径（已在 mc-core 对拍）——此处直接复用，
  不得替换为 `1.0/sqrt`（位模式会差）。
- **OPEN-Q-1**：遮挡查询与 `renderBB` 属渲染循环优化，独立成卡。