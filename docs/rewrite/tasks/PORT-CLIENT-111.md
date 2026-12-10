---
id: PORT-CLIENT-111
title: 纹理混合（L0）
status: review
owner: ai
owned_paths:
  - crates/mc-client/src/texture_blend.rs
  - crates/mc-client/src/lib.rs
  - crates/mc-client/tests/golden_texture_blend.rs
  - tests/golden/client/texture_blend.json
  - cpp/tools/golden/golden_gen.cpp
  - docs/rewrite/tasks/PORT-CLIENT-111.md
  - docs/rewrite/progress.md
source_files:   # 只读
  - cpp/handheld/src/client/renderer/Textures.cpp
depends_on: [PORT-CLIENT-110]
equivalence: L0
estimate: 0.5d
---

# PORT-CLIENT-111 · 纹理混合

## 1. 目标

移植 Textures 的 smoothBlend / crispBlend 与动态纹理子块坐标。

## 2. 范围边界

| 项 | 本卡 |
|---|---|
| smoothBlend：平均 alpha << 24 + `((c0&0xfefefe)+(c1&0xfefefe))>>1` | ✅ |
| crispBlend：alpha 加权 RGB，双零 alpha 退化 | ✅ |
| 动态纹理子块坐标 `(tex%16*16 + sx*16, tex/16*16 + sy*16)` | ✅ |
| 实际纹理上传 | ❌ 后端未接线 |

## 3. 行为规格（Spec）

    smoothBlend = ((a0+a1)>>1)<<24 + (((c0 & 0x00fefefe) + (c1 & 0x00fefefe)) >> 1)
    crispBlend：a0/a1 取 alpha；若 a0+a1==0 → a0=a1=1、a=0；
      各通道 = (ch0*a0 + ch1*a1)/(a0+a1)；返回 (a<<24)|(r<<16)|(g<<8)|b
    动态坐标：x = tex%16*16 + sx*16；y = tex/16*16 + sy*16

**易错点**：掩码是 **0x00fefefe** 而非 0x00ffffff——每通道最低位清零，使两数相加不会产生跨通道进位；
双零 alpha 的退化把 a0/a1 置 1（避免除零）且**输出 alpha=0**。

## 4. 映射设计

- smooth_blend + crisp_blend + dynamic_tex_offset
- 新增依赖：无；unsafe：无

## 5. 验收标准

1. golden 对拍：4 组 smooth + 4 组 crisp + 4 组动态坐标；
2. 变异测试：≥10 个注入缺陷全部捕获；
3. fmt / clippy / test / golden verify 全绿。

## 6. 证据

| 项 | 结果 |
|---|---|
| 对拍 | client/texture_blend.json：12 组混合/坐标全部一致 |
| 变异测试 | **13/13 捕获**（掩码两处、alpha 三处、零 alpha 两处、加权两处、拼装两处、动态两处） |
| 门禁 | fmt / clippy -D warnings / cargo test --workspace / golden verify 全绿 |

## 7. 差异记录

| 项 | 原版行为 | 本实现 | 理由 |
|---|---|---|---|
| 纹理上传 | glTexSubImage2D | 未实现 | 后端未接线 |

## 8. 开放问题

- **OPEN-Q-1**：MIPMAP 变体（MIPMAP 静态开关）。
