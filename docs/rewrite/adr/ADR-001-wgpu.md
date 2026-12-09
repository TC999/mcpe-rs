# ADR-001 · 渲染后端选型：wgpu（补记录）

- 状态：**已接受**（选型实际由 PORT-CORE-001 期间写入的 02-architecture §7/§12 确定，本 ADR 为补记录）
- 日期：2026-12-09

## 背景

原版 Minecraft Pocket Edition（C++ 逆向）使用 **GLES 1.1 固定管线**（`glBegin/glEnd` 立即模式 + display list）。
Rust 重写需要跨 Windows / Android / iOS 的图形后端。

## 备选

| 方案 | 优点 | 缺点 |
|---|---|---|
| **wgpu** | 跨平台（Vulkan/D3D12/Metal/GLES 后端）；WebGPU 语义；Rust 原生；活跃维护 | 需自行实现固定管线语义（顶点色/纹理变换）；体积大 |
| glow（GL 绑定） | 与源 API 一一对应，移植最直接 | 现代 macOS 已弃用 OpenGL；Android GLES1 需特判；移动端驱动碎片化 |
| 软渲染（自写光栅器） | 零依赖、完全可控、CI 可复现 | 性能无法达标（M6 性能红线）|

## 决定

**wgpu**（02-architecture §12 白名单成员）。

1. 固定管线语义由「Tesselator 纯数据层（已完成，L0 逐位对拍）+ wgpu 顶点格式直传」实现；
   不追求着色器层面复刻源 GL 状态机，等价性锚点在**顶点缓冲**（04 §5.3 几何量化对拍）。
2. GLES 兼容层一期不做（02 §12 注记）；Android/iOS 走 Vulkan/Metal 原生后端。
3. CI 无 GPU 环境时适配器不可得，渲染测试按「适配器存在才执行」的约定跳过（登记为环境依赖，不视为跳过失败）。

## 后果

- `mc-render` 的 `gpu` feature（02 §5）引入 wgpu；关闭时只提供 headless 网格构建（现状）。
- L2 像素验收（04 §5.1/5.2 SSIM）推迟到 mc-platform 窗口卡落地后；本阶段以几何对拍为硬指标。