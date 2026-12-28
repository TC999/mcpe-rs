---
id: PORT-RENDER-021
title: 模型几何烘焙：变换栈 × ModelPart 顶点 → 世界空间顶点数组（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/model_bake.rs
  - crates/mc-render/src/model.rs
  - crates/mc-render/src/lib.rs
  - crates/mc-render/tests/golden_model_bake.rs
  - tests/golden/render/model_bake.json
  - cpp/tools/golden/golden_gen.cpp
  - build/mutate_model_bake.py
  - docs/rewrite/tasks/PORT-RENDER-021.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/model/geom/ModelPart.cpp
  - cpp/handheld/src/client/model/geom/Polygon.cpp
  - cpp/handheld/src/client/renderer/Tesselator.cpp
depends_on: [PORT-RENDER-013, PORT-RENDER-017, PORT-RENDER-018]
equivalence: L0
estimate: 0.5d
---

# PORT-RENDER-021 · 模型几何烘焙

## 1. 目标

把「模型几何层（013）」与「变换栈（017）」合成一条可上传 GPU 的通道：
给定已就位的 `TransformStack`（模型视图矩阵）与模型部件，输出**世界空间顶点数组**
（位置经 MV 变换、UV 与顶点色原样），使实体绘制不再依赖固定管线。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `ModelPart` 递归遍历的 draw 回调钩子（`render_with_hook`） | ✅ |
| `bake_parts` / `bake_part`：draw 点编译几何 + MV 变换顶点 | ✅ |
| 三种遍历分支（旋转 / 仅平移 / 无变换）与不可见跳过 | ✅ |
| 顶点色、UV 原样透传（ABGR 打包不变） | ✅ |
| 受伤 overlay / 亮度调制的 `glColor` 语义 | ❌ 后续卡（需 GPU 混合状态） |
| 投影矩阵（MVP 的 P 部分）与 wgpu 上传 | ❌ MVP 由调用方提供 |

## 3. 行为规格（Spec）

    bake_parts(parts, scale, stack, out):
      for (id, part) in parts:
        render_with_hook(id, scale, stack, on_draw = (p, m) =>
          for v in p.compile(t, scale):
            out.push(Vertex {
              x: m[0]*x + m[4]*y + m[8]*z  + m[12],
              y: m[1]*x + m[5]*y + m[9]*z  + m[13],
              z: m[2]*x + m[6]*y + m[10]*z + m[14],
              u, v, color  // 原样
            }))

**易错点**：
- 矩阵列主序 `m[col*4+row]`，平移在 `m[12..14]`，**不能**按行主序取；
- draw 点取的是**当前**栈顶矩阵（`stack.current()`），不是入栈前；
- `render` 的「仅平移」分支在子树之后**反向平移**，烘焙必须复用同一分支结构，否则兄弟部件错位；
- `ModelPart::compile` 每次调用会 `begin_quads` 清空累积器，因此每个 draw 点独立编译。

## 4. 映射设计

- `ModelPart::render_traced_id` 抽出内部 `render_with_hook(id, scale, stack, on_draw)`，
  原轨迹路径传空闭包，保证 017 已对拍的 Op 序列**逐位不变**；
- `model_bake.rs`：`bake_parts`（批量）+ `bake_part`（单部件便捷）；
- 新增依赖：无；unsafe：无。

## 5. 验收标准

1. golden 对拍：3 个场景（humanoid 全 6 部件 + 渲染前置变换 / 含子树与不可见部件的树 / mirror+g+非均匀缩放的单部件）逐顶点位串一致；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| golden 对拍 | `tests/golden/render/model_bake.json`（3 用例：`humanoid` 216 顶点 / `tree` 216 / `mirror_g` 36）；`cargo test -p mc-render --test golden_model_bake` 2/2 通过 |
| 变异测试 | `python build/mutate_model_bake.py` → **8/8 全部捕获**（行/列主序、x/z 平移分量、UV 透传、compile scale、旋转分支 pop 次序、反向平移轴、x 旋转角） |
| 门禁 | `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` 通过；`cargo test --workspace -- --skip offscreen_` 全绿；`python tools/golden/verify.py` 通过（files=204） |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 颜色调制 | `glColor4f` 在启用颜色数组时被顶点色取代（固定管线语义） | 顶点色原样透传，不施加 `glColor` | 受伤/亮度 overlay 需 GPU 混合状态，另卡处理 |
| 绘制方式 | `drawArrayVT_NoState`（VBO + 固定管线） | 返回顶点数组交调用方上传 | headless 可对拍 |
| 三角函数来源 | `Mth::_sin` 65536 项查表 | 同（`mc_core::mth`），但**必须先 `init_mth()`**；未建表时 `sin/cos` 返回 0、旋转矩阵全零 | 对拍测试用 `Once` 一次性建表；窗口侧由启动链调用 |

## 8. 开放问题

- **OPEN-Q-1**：受伤 overlay 的第二次绘制（`glColor4f(br,0,0,0.4)` + `GL_EQUAL` 深度）需 GPU 混合状态卡。
- **OPEN-Q-2**：`renderRollable` / `renderHorrible` 的烘焙入口按需扩展（当前建模只走 `render`）。
- **OPEN-Q-3**：`bake_parts` 每次 draw 点都 `Tesselator::new()` + `compile`，无编译缓存；源的 `compile` 有 `compiled` 缓存。量级小（每部件 36 顶点），暂不优化，若实体多再另卡加缓存。
