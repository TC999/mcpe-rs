---
id: PORT-RENDER-019
title: 天空与云层几何：LevelRenderer generateSky / renderClouds 顶点生成（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/sky_clouds.rs
  - crates/mc-render/tests/golden_sky_clouds.rs
  - tests/golden/render/sky_clouds.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-RENDER-019.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/LevelRenderer.cpp
  - cpp/handheld/src/client/renderer/LevelRenderer.h
depends_on: [PORT-RENDER-002]
equivalence: L0
estimate: 1d
---

# PORT-RENDER-019 · 天空与云层几何

## 1. 目标

移植 `LevelRenderer::generateSky`（`LevelRenderer.cpp:100-127`）与 `renderClouds`
（`:1021-1069`）的**顶点生成部分**：天空为 128 步长的水平网格（y=16），云层为 32 步长网格
并带滚动偏移与纹理坐标。纹理绑定/混合/GL 状态不在本卡。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `generateSky` 网格与 `skyVertexCount` | ✅ |
| `renderClouds` 的偏移/取模/UV/颜色 | ✅ |
| 纹理绑定、`glEnable(GL_BLEND)` 等状态 | ❌ wgpu/GL 后端卡 |
| `renderSky` 的天空颜色（`level->getSkyColor`） | ❌ 依赖 Level/Dimension |
| `renderClouds` 的云颜色（`level->getCloudColor`） | ❌ 作为输入参数 |

## 3. 行为规格（Spec）

    generateSky：s=128，d=(256/s)+2=4，yy=16
      for xx in [-512, 512] step 128 (含端点)：for zz 同：
        四个顶点 (xx,yy,zz)、(xx+s,yy,zz)、(xx+s,yy,zz+s)、(xx,yy,zz+s)
      skyVertexCount = 格数×4 = 81×4 = 324；四边形展开后输出 486 顶点

    renderClouds：s=32，d=256/s=8，scale=1/2048
      yOffs = lerp(player.yOld, player.y, alpha)
      time = ticks + alpha
      xo = lerp(player.xo, player.x, alpha) + time*0.03；zo = lerp(player.zo, player.z, alpha)
      xOffs = floor(xo/2048)；xo -= xOffs*2048；zo 同理
      yy = 128 - yOffs + 0.33；uo = xo*scale；vo = zo*scale
      color(cr,cg,cb,0.8)；xx,zz ∈ [-256, 256) step 32，每格 4 个 vertexUV

**易错点**：
- 天空外层循环是**闭区间** `<=`，因此最后一个四边形延伸到 +640；
- 云层 UV 用 `coord*scale + offset`，`xx*scale` 与 `+uo` 需分步求值（避免编译器 FMA/重排）；
- 云层颜色 alpha 固定 0.8，底色来自 `getCloudColor`。

## 4. 映射设计

- `generate_sky(&mut Tesselator) -> (Vec<Vertex>, usize)`：返回顶点与 skyVertexCount
- `render_clouds(&mut Tesselator, &CloudParams) -> Vec<Vertex>`：玩家位置/ticks/alpha/云色作为输入
- golden 用「顶点数 + FNV-1a64(全顶点位串) + 首尾顶点」签名，控制体积
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：天空 1 例 + 云层 3 例（含大偏移/取模、零值）签名一致；
2. 变异测试：≥6 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| golden 对拍 | `render/sky_clouds.json`：sky=324（输出 486 顶点）+ 云层 3×1536 顶点，签名逐字节一致 |
| 变异测试 | **8/8 捕获**（天空步长/高度/格数、云 UV 缩放、滚动偏移、2048 取模、云高偏移、四边形顶点序），`build/mutate_sky_clouds.py` |
| 自检 | 天空 x 范围 [-512, 640]、全部 y=16 |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 天空/云颜色 | `level->getSkyColor`/`getCloudColor`（依赖时间/生物群系） | 输入参数 | Level 未移植 |
| 纹理/混合状态 | GL 调用 | 略 | 后端卡 |

## 8. 开放问题

- **OPEN-Q-1**：`renderSky`/`renderClouds` 的完整 GL 序（雾、混合、矩阵）留 `LevelRenderer` 编排卡。
