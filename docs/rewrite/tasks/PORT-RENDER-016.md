---
id: PORT-RENDER-016
title: 遮挡查询与区块渲染统计：LevelRenderer render 区块段 + renderChunks（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/occlusion.rs
  - crates/mc-render/tests/golden_occlusion.rs
  - tests/golden/render/occlusion.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-RENDER-016.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
  - cpp/handheld/src/client/renderer/LevelRenderer.h
  - cpp/handheld/src/client/renderer/Chunk.h
  - cpp/handheld/src/client/renderer/Chunk.cpp
depends_on: [PORT-RENDER-012]
equivalence: L0
estimate: 1.5d
---

# PORT-RENDER-016 · 遮挡查询与区块渲染统计

## 1. 目标

移植 `LevelRenderer::render` 的区块渲染段（`LevelRenderer.cpp:311-417`）与 `renderChunks`
（`:537-580`）：遮挡查询的**选择逻辑**（首 16 块先行、倍增批次、`ticks % frequency` 节流）、
状态迁移（`empty → visible=false`、`!visible → occlusion_visible=true`、`occlusion_querying=true`），
以及 5 类渲染统计与提交列表。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| 首帧固定前 16 块 `occlusion_visible=true`（`:341-343`） | ✅ |
| 倍增批次循环 `from=to; to*=2`（`:347-408`） | ✅ |
| `ticks % frequency == i % frequency` 节流、`frequency=(int)(1+dist/128)` | ✅ |
| `renderBB()` 调用事件与相对平移增量 | ✅（源 `Chunk::renderBB` 为**空实现**，仅记录） |
| `renderChunks` 的 total/offscreen/occluded/rendered/empty 计数与提交列表 | ✅ |
| `getList(layer) >= 0` 的等义化简（`visible && !empty[layer]`） | ✅（`Chunk.cpp:213-218`） |
| 距离排序 `DistanceChunkSorter` | ❌ 输入即已排序（PORT-RENDER-012） |
| `glGetQueryObject` 异步回读 | ❌ 源 `checkQueryResults` 已注释掉（`:528-535`） |
| 真实 GPU 查询对象 / `glColorMask/glDepthMask` 状态切换 | ❌ wgpu 后端卡 |

## 3. 行为规格（Spec）

    if (occlusionCheck && !anaglyph3d && layer == 0):
        to = min(16, n); 前 to 块 occlusion_visible = true
        count = renderChunks(0, to)
        do {
            from = to; to *= 2; if (to > n) to = n
            xo = yo = zo = 0
            for i in [from, to):
                if isEmpty(): visible = false; continue
                if !visible: occlusion_visible = true
                if visible && !occlusion_querying:
                    dist = sqrt(distanceToSqr); frequency = (int)(1 + dist/128)
                    if ticks % frequency == i % frequency:
                        dx = (chunk.x - xOff) - xo …; applied = any(d != 0)
                        if applied: xo += dx …
                        记录事件; occlusion_querying = true
            count += renderChunks(from, to)
        } while (to < n)
    else:
        count = renderChunks(0, n)

    renderChunks(from, to) 对 layer==0 累计：
        total++；empty[layer]→empty++；!visible→offscreen++；
        occlusionCheck && !occlusion_visible→occluded++；否则 rendered++
        提交条件：!empty[layer] && visible && occlusion_visible（⟺ getList(layer) ≥ 0）

**易错点**：
- 首 16 块的 `occlusion_visible=true` 在**查询循环之前**，不参与本帧后续判断；
- `empty` 的块在批次里被置 `visible=false`，**之后批次不再发查询**；
- `!visible` 的块被恢复 `occlusion_visible=true`（避免被统计为 occluded）；
- 平移增量以**上一个事件**为基准（`xo/yo/zo` 初始化于每个批次开头）。

## 4. 映射设计

- `OqChunk` 只承载状态；`distance_sqr` 由调用方按 PORT-RENDER-012 公式预计算（隔离实体坐标类型）
- `render_frame(&mut [OqChunk], &FrameParams) -> FrameTrace` 纯函数，无 GPU/无全局状态
- 边界：源 `to = 16` 在 `n < 16` 时越界（UB），本实现 clamp 为 `min(16, n)`（已登记差异）
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：40 区块 × 5 帧（含查询关闭 / anaglyph / layer=1），统计、批次、事件、逐块状态全部逐位/逐值一致；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| golden 对拍 | `render/occlusion.json`（229 行，20 KB）：5 帧 × (1 统计 + 4 批次 + N 事件 + 40 区块状态)，检查点 >200 全部一致 |
| 变异测试 | **8/8 捕获**（首帧未置 occl、不可见未恢复、空块未置不可见、频率分母、节流失效、批次步进、统计忽略 occlusion_check、提交忽略 occl_visible），`build/mutate_occlusion.py` |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| `to = 16` 且 `n < 16` | 越界读取（UB） | clamp 到 `min(16, n)` | 不可能出现在真实场景（区块数远大于 16） |
| `renderBB()` | 空实现（`glCallList` 已注释） | 记录事件与平移增量 | 保持可对拍的调用轨迹 |
| `glGetQueryObject` | 已注释 | 不实现 | 源无行为 |

## 8. 开放问题

- **OPEN-Q-1**：实体渲染调度（`EntityRenderDispatcher`/`*Renderer`）与 GPU 查询对象留给后续卡。
