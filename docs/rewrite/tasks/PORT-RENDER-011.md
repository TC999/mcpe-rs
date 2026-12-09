---
id: PORT-RENDER-011
title: 纹理图集：Textures 管理器 + terrain.png 加载（L0/L1）
status: review
owner: ai
owned_paths:
  - crates/mc-render/src/texture.rs
  - crates/mc-render/tests/golden_texture.rs
  - crates/mc-render/Cargo.toml
  - tests/golden/render/texture_atlas.json
  - docs/rewrite/tasks/PORT-RENDER-011.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/Textures.cpp
  - cpp/handheld/src/client/renderer/Textures.h
  - assets/terrain.png
depends_on: [PORT-RENDER-010]
equivalence: L1   # PNG 解码确定性（像素哈希）；纹理参数语义逐项
estimate: 1.5d
---

# PORT-RENDER-011 · 纹理图集

## 1. 目标

移植 `Textures` 管理器（`Textures.cpp:45-141`）：按名加载 PNG → RGBA 解码 →
纹理参数（MIPMAP=false 时 **NEAREST + REPEAT**，`:91-105`）→ 图集 UV 查询，
并接入 010 的 wgpu 纹理上传。真资产 `assets/terrain.png` 解码哈希锁定。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| `image` crate 解码 PNG（白名单 02 §12） | ✅ |
| `Textures::loadTexture` 语义：按名缓存、InvalidId 处理 | ✅ |
| 纹理参数：NEAREST + REPEAT（MIPMAP=false 默认路径） | ✅ |
| 图集 UV：16×16 tile 网格（256×256 图集）索引 → UV 四元组 | ✅ |
| GPU 绑定（010 的 texture 上传复用） | ✅（集成测试） |
| PVRTC 压缩格式（`:109-117`，仅 Apple） | ❌ 平台卡 |
| DynamicTexture（动态纹理 tick）/MIPMAP 生成 | ❌ 后续卡 |
| HttpTexture（HTTP 拉取皮肤） | ❌ |

## 3. 行为规格（Spec）

### 3.1 纹理参数（`Textures.cpp:87-105`）

    MIPMAP=false（默认）→ MIN_FILTER=NEAREST, MAG_FILTER=NEAREST
    clamp=false（默认）→ WRAP_S/T = REPEAT
    （blur/clamp 为选项覆盖，本卡暴露字段但用例只测默认）

### 3.2 加载缓存（`:60-78`）

    loadTexture(name)：idMap 命中 → 直接返回；未命中 → 解码 → assign → 缓存。
    解码失败 → 缓存 InvalidId（下次查询直接返回失败，不重复解码）。

### 3.3 图集 UV（源 Tile::getTexture 索引语义，002 卡已对拍 UV 公式）

    索引 idx：低 4 位 = 图集列，高 4 位 = 图集行（0..15）
    u0 = (idx & 0xF) * 16 / 256；v0 = (idx >> 4) * 16 / 256；u1/v1 = u0+16/256
    注意源渲染代码用 (idx & 0xf) << 4 / 256 —— 与此等价。

## 4. 接口设计

    pub struct TextureAtlas {
        pub width: u32,
        pub height: u32,
        pub rgba: Vec<u8>,        // 解码后像素
    }
    pub fn decode_png(bytes: &[u8]) -> Result<TextureAtlas, ImageError>;
    pub fn atlas_tile_uv(idx: i32) -> [f32; 4];   // [u0, v0, u1, v1]

    // gpu 侧
    impl GpuContext {
        pub fn load_texture(&self, rgba: &[u8], w: u32, h: u32) -> wgpu::TextureView;
        // 参数：NEAREST/REPEAT（源 :91-105）
    }

## 5. 验收标准

1. terrain.png 解码哈希锁定（PNG 解码确定性；L1）：
   `tests/golden/render/texture_atlas.json` 记录宽高与像素 FNV-1a64；
2. atlas_tile_uv 边界用例：idx 0 / 37 / 255 的 UV 与 002 golden 的 UV 公式一致；
3. GPU 集成：terrain.png 上传 → 离屏渲染一个 tile 采样（NEAREST）→ 像素基线；
4. 无 PNG 资产环境（文件缺失）→ 测试跳过；
5. fmt / clippy / test（双 feature 组合）/ golden verify 全绿。

## 6. 风险与开放问题

- **RISK-1**：`image` crate 版本解码差异（极低风险：PNG 无损标准）；哈希锁定兜底。
- **RISK-2**：terrain.png 实际尺寸假设 256×256——解码后校验并断言。
- **OPEN-Q-1**：GUI 纹理（gui.png 等）复用同一管理器，本卡只做 terrain.png 主链路。