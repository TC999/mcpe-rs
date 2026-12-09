---
id: PORT-RENDER-010
title: wgpu 渲染管线：shader + pipeline + headless 离屏渲染（L2 几何对拍）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/gpu/mod.rs
  - crates/mc-render/src/gpu/shader.wgsl
  - crates/mc-render/tests/gpu_render.rs
  - docs/rewrite/tasks/PORT-RENDER-010.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/gles.cpp
  - cpp/handheld/src/client/renderer/GameRenderer.cpp
  - cpp/handheld/src/client/renderer/gles.h
depends_on: [PORT-RENDER-009]
equivalence: L2   # 像素级（离屏渲染，固定场景）
estimate: 2.5d
---

# PORT-RENDER-010 · wgpu 渲染管线（headless 离屏）

## 1. 目标

把 009 的顶点缓冲真正画出来：WGSL shader（复刻 GLES1.1 固定管线的顶点色 × 纹理语义）+
render pipeline + **headless 离屏渲染**（无窗口，渲染到 offscreen texture），
产出固定场景的像素输出供 L2 验收（04-verification §5）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| WGSL shader：顶点变换（MVP 矩阵）+ 顶点色调制 + 纹理采样 | ✅ |
| render pipeline：三层配置（OPAQUE 无混合 / ALPHATEST discard 0.1 / BLEND 源α混合） | ✅ |
| headless 离屏渲染目标（texture + render pass） | ✅ |
| 像素读回 + SSIM/像素级对拍基线 | ✅（生成基线图与量化哈希） |
| 纹理图集上传（terrain.png 内容） | ❌ 纹理卡（本卡用程序生成的 4×4 测试图集） |
| 相机/视锥/雾/实体渲染 | ❌ 后续卡 |
| 窗口表面（swapchain） | ❌ mc-platform 卡 |

## 3. 行为规格（Spec）

### 3.1 固定管线语义（源 gles.cpp drawArrayVTC + GameRenderer 层状态）

    // 顶点：pos(3f) + uv(2f) + color(4UB ABGR)，stride 24
    // 片元 = tex_color * vertex_color（GLES1.1 GL_MODULATE 默认）
    // 层状态：
    //   OPAQUE(0):    alpha_test=off, blend=off, cull=on
    //   ALPHATEST(1): alpha_test=on（GLES 默认 GREATER ref=0；GameRenderer :310）
    //   BLEND(2):     alpha_test=off, blend=SRC_ALPHA/ONE_MINUS_SRC_ALPHA（:321），cull=off，depth_mask=false

### 3.2 WGSL shader

    // vertex: out = mvp * vec4(pos, 1.0); 传 uv + color
    // fragment: tex_sample * color（color 的 ABGR 打包在 shader 内解包为 RGBA 归一化）
    // ALPHATEST 层：color.a < 0.1 → discard

### 3.3 离屏渲染

    // 渲染目标：rgba8unorm 纹理（如 64×64）
    // render pass：clear color 固定（如全黑）→ draw → copy texture to buffer → 读回
    // 对拍：固定场景（固定顶点 + 程序测试图集 + 固定 MVP）→ 首次生成基线 PNG/哈希；
    //       之后运行比对。驱动差异风险：本卡用 L0 位模式锁定同机输出 + 04 §5.3 量化哈希。

## 4. 接口设计

    pub struct RenderPipeline {
        pub opaque: wgpu::RenderPipeline,
        pub alpha_test: wgpu::RenderPipeline,
        pub blend: wgpu::RenderPipeline,
        pub mvp_buffer: wgpu::Buffer,      // 4x4 f32
        pub texture_view: wgpu::TextureView, // 测试图集
        pub sampler: wgpu::Sampler,
    }
    impl GpuContext {
        pub fn create_pipeline(&self, texture_view, sampler) -> RenderPipeline;
        pub fn render_offscreen(
            &self, pipeline: &RenderPipeline,
            buffers: &MeshBuffers, width: u32, height: u32,
        ) -> Vec<u8>;   // rgba8 像素
    }

## 5. 验收标准

1. headless 离屏渲染：固定场景（1 个满格方块 + 测试图集 + 正交 MVP）像素读回，
   首次生成基线 `tests/golden/render/offscreen_baseline.bin`（PNG 供人工抽检 + 位哈希）；
2. ALPHATEST 层 discard 语义验证：alpha=0 部分不写入像素；
3. BLEND 层混合语义验证：50% 透明色与背景合成值正确（同机位模式锁定）；
4. 无 GPU 环境 SKIP；`--no-default-features` 不受影响；
5. fmt / clippy / test / golden verify 全绿；progress.md 回填。

## 6. 风险与开放问题

- **RISK-1**：像素输出跨 GPU/驱动可能有微小差异（精度、混合顺序）——基线绑定本机驱动，
  跨驱动场景以量化哈希（04 §5.3）比较；同机驱动不变时位锁定。
- **RISK-2**：alpha test ref 值已确认——源**无显式 glAlphaFunc 调用**，GLES 默认
  `GL_GREATER, ref=0.0`（alpha > 0 保留）；实现按此。
- **OPEN-Q-1**：纹理 mipmap/filter 模式待纹理卡定；本卡 sampler 用 NEAREST（贴图最常见）。