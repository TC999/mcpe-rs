---
id: PORT-RENDER-009
title: wgpu 后端：headless 设备初始化 + 顶点缓冲上传（L0 几何量化对拍）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/gpu/mod.rs
  - crates/mc-render/src/gpu/wgpu_backend.rs
  - crates/mc-render/tests/gpu_upload.rs
  - crates/mc-render/Cargo.toml
  - Cargo.toml
  - docs/rewrite/adr/ADR-001-wgpu.md
  - docs/rewrite/tasks/PORT-RENDER-009.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/Tesselator.cpp
  - cpp/handheld/src/client/renderer/VertecDecl.h
depends_on: [PORT-RENDER-001, PORT-RENDER-003]
equivalence: L0   # 顶点缓冲逐位；L2 像素验收推迟（ADR-001 §后果）
estimate: 2d
---

# PORT-RENDER-009 · wgpu 后端（第一阶段：headless 上传链路）

## 1. 目标

把 Tesselator/ChunkMesh 产出的 `Vec<Vertex>`（`VertexDeclPTC`：x/y/z/u/v/color ABGR，
`VertecDecl.h:4-10`）接入 **wgpu 顶点缓冲**：headless 初始化设备 → 上传 → 读回，
验证「CPU 顶点 → GPU 缓冲」链路**无损**（位模式级）。
这是「真正画到屏幕」的前置：像素合成（L2 SSIM）待 mc-platform 窗口卡（ADR-001 §后果）。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| wgpu 依赖引入（workspace + mc-render `gpu` feature） | ✅ |
| headless Adapter/Device/Queue（无 surface） | ✅ |
| `Vertex` → `wgpu::VertexBufferLayout` 映射（6×f32，ABGR 色入 shader 端 unpack） | ✅ |
| 顶点缓冲上传 + MAP_READ 读回逐位比对 | ✅ |
| ChunkMesh 三层 → 三个缓冲的批量上传 | ✅ |
| 渲染管线（pipeline/shader/纹理）/表面呈现 | ❌ 后续卡 |
| 纹理图集上传 | ❌ 纹理卡 |
| 窗口表面（mc-platform） | ❌ 平台卡 |

## 3. 行为规格（Spec）

### 3.1 顶点格式（源 `VertecDecl.h:4-10`）

    struct VertexDeclPTC { float x, y, z, u, v; unsigned int color; }
    // 6 × 4 = 24 字节；color 为 ABGR 打包（源 Tesselator.cpp:208）

wgpu 映射：

- `vertex_format: [Float32x3, Float32x2, Uint32]`（stride 24）
- `color` 以 `Uint32` 直传（ABGR 打包语义保留，unpack 在 shader 阶段——后续卡）

### 3.2 顶点上传（GPU buffer）

    queue.write_buffer(&buf, 0, bytemuck/bytes_of(vertices));   // 24B × n
    // 读回：MAP_READ stage buffer + copy_buffer_to_buffer
    // 断言：读回字节 == 输入字节（逐位）

### 3.3 ChunkMesh 批量上传

    // 源 Chunk::renderChunk[NumLayers]（OPAQUE/ALPHATEST/BLEND 各一 buffer）
    // mc-render::chunk_mesh::ChunkMesh.layers → 3 个 wgpu::Buffer + 顶点数

### 3.4 适配器策略

    // headless：PowerPreference::HighPerformance（跟随系统）→ request_adapter
    // 适配器不可得（CI 无 GPU）→ 返回 None，测试打印并跳过（ADR-001 §3.3）

## 4. 接口设计

    // crates/mc-render/src/gpu/mod.rs（gpu feature 门控）
    pub struct GpuContext {
        pub device: wgpu::Device,
        pub queue: wgpu::Queue,
    }
    impl GpuContext {
        pub fn new_headless() -> Option<Self>;
        pub fn upload_vertices(&self, verts: &[Vertex]) -> (wgpu::Buffer, u64);
        pub fn read_back(&self, buf: &wgpu::Buffer, len: u64) -> Vec<u8>;
    }

    pub struct MeshBuffers { /* 三层 Buffer + 顶点数 */ }
    pub fn upload_chunk_mesh(ctx: &GpuContext, mesh: &ChunkMesh) -> MeshBuffers;

## 5. 验收标准

1. 对拍：随机 1000 顶点 + ChunkMesh 场景（9 场景之一）上传→读回**逐位相等**；
   CPU 侧量化哈希（位置 1/256、UV 1/4096，04 §5.3）作为附加断言；
2. 无 GPU 环境测试自动跳过（打印原因），不判失败；
3. `cargo test --workspace --no-default-features`（headless 构建）全绿——gpu feature 关闭不破坏既有对拍；
4. `cargo fmt --check` / `clippy -D warnings` / `cargo test --workspace` / golden verify 全绿；
5. 无新增未登记 unsafe（wgpu 无 unsafe 路径）；progress.md 回填证据。

## 6. 风险与开放问题

- **RISK-1**：wgpu 编译时间长（约 300+ crates），CI 时长需观察；`gpu` feature 允许关闭缓解。
- **RISK-2**：wgpu 版本演进快，选 **wgpu 22.x**（API 稳定、文档充足；24.x 刚发布风险高）。
- **RISK-3**：`Vertex` 含 `u32 color`，`bytemuck::Pod` 需 `#[repr(C)]`（已满足，tesselator.rs:18）。
- **OPEN-Q-1**：像素级管线（pipeline/shader）按用户路线在下一卡；本卡只锁定上传链路。